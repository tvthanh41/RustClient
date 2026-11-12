//! Module phân tích cấu trúc và đọc tệp gói lưu trữ `.pak` của Kingsoft JX2.
//!
//! Hỗ trợ:
//! - Nhận diện cả hai chữ ký Magic: `"PACK"` (`0x4B434150`) và `"EOPI"` (`0x49504F45`).
//! - Ánh xạ bộ nhớ ảo zero-copy tốc độ cao thông qua crate `memmap2`.
//! - Tìm kiếm nhị phân $O(\log N)$ trên Bảng chỉ mục đã sắp xếp.
//! - Tự động trích xuất và giải nén dữ liệu theo phương thức nén tương ứng.

use std::fs::File;
use std::ops::Deref;
use std::path::Path;

use crate::decompress::{
    decompress_entry, CompressionMethod, COMPRESSED_SIZE_MASK,
};
use crate::error::VfsError;
use crate::hash::hash_virtual_path;

/// Kích thước Header cố định của file PAK: 32 bytes (0x20).
pub const PAK_HEADER_SIZE: usize = 32;

/// Kích thước một bản ghi trong Bảng chỉ mục: 16 bytes (0x10).
pub const PAK_INDEX_ENTRY_SIZE: usize = 16;

/// Chữ ký Magic chuẩn Kingsoft: ASCII `"PACK"` (`0x4B43_4150`).
pub const MAGIC_PACK: u32 = 0x4B43_4150;

/// Chữ ký Magic bản Server Kingsoft 2021: ASCII `"KAPK"` (`0x4B50_414B`).
pub const MAGIC_KAPK: u32 = 0x4B50_414B;

/// Chữ ký Magic bản mod / Private client 2021: ASCII `"EOPI"` (`0x4950_4F45`).
pub const MAGIC_EOPI: u32 = 0x4950_4F45;

/// Cấu trúc Header 32 bytes của tệp PAK.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PakHeader {
    /// Chữ ký nhận dạng tệp (0x4B434150 hoặc 0x49504F45).
    pub magic: u32,
    /// Tổng số lượng tệp con được lưu trong gói.
    pub file_count: u32,
    /// Vị trí byte tuyệt đối bắt đầu Bảng chỉ mục.
    pub index_offset: u32,
    /// Vị trí byte tuyệt đối bắt đầu vùng dữ liệu (thường là 0x20).
    pub data_offset: u32,
    /// Mã CRC32 kiểm tra toàn vẹn hoặc trường dự phòng.
    pub crc32: u32,
}

/// Bản ghi mô tả một tệp con trong Bảng chỉ mục của gói PAK.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PakEntry {
    /// Mã băm 32-bit của đường dẫn tệp ảo (`g_FileNameHash`).
    pub hash: u32,
    /// Vị trí byte tuyệt đối của khối dữ liệu trong file .pak.
    pub offset: u32,
    /// Kích thước thực của tệp sau khi giải nén (bytes).
    pub uncompressed_size: u32,
    /// Kích thước dữ liệu nén lưu trữ trên đĩa (bytes, 27 bit thấp).
    pub compressed_size: u32,
    /// Phương thức nén (None, Nrv2b, MultiFrame).
    pub compression_method: CompressionMethod,
}

/// Nguồn lưu trữ dữ liệu của gói PAK: ánh xạ bộ nhớ `Mmap` hoặc bộ đệm `Memory`.
pub enum PakStorage {
    /// Dữ liệu được ánh xạ bộ nhớ trực tiếp từ đĩa (Zero-allocation demand paging).
    Mmap(memmap2::Mmap),
    /// Dữ liệu nằm trong bộ nhớ RAM (dùng cho unit test và dữ liệu động).
    Memory(Vec<u8>),
}

impl Deref for PakStorage {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &Self::Target {
        match self {
            PakStorage::Mmap(mmap) => mmap,
            PakStorage::Memory(vec) => vec.as_slice(),
        }
    }
}

impl std::fmt::Debug for PakStorage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PakStorage::Mmap(m) => write!(f, "PakStorage::Mmap({} bytes)", m.len()),
            PakStorage::Memory(v) => write!(f, "PakStorage::Memory({} bytes)", v.len()),
        }
    }
}

/// Đối tượng quản lý và truy vấn một tệp gói lưu trữ `.pak`.
#[derive(Debug)]
pub struct PakArchive {
    storage: PakStorage,
    header: PakHeader,
    entries: Vec<PakEntry>,
    /// File name this archive was opened from, if known.
    source_name: Option<String>,
}

impl PakArchive {
    /// Mở một tệp `.pak` từ đường dẫn trên đĩa thông qua ánh xạ bộ nhớ `memmap2`.
    ///
    /// # Lỗi
    /// Trả về `VfsError` nếu file không tồn tại, kích thước < 32 bytes, magic không hợp lệ
    /// hoặc bảng chỉ mục nằm ngoài phạm vi tệp.
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self, VfsError> {
        let source_name = path
            .as_ref()
            .file_name()
            .map(|s| s.to_string_lossy().into_owned());
        let file = File::open(path)?;
        // AN TOÀN: Mở file chỉ đọc (read-only mapping)
        let mmap = unsafe { memmap2::Mmap::map(&file)? };
        Self::from_storage(PakStorage::Mmap(mmap), source_name)
    }

    /// Khởi tạo gói PAK từ bộ đệm byte trong bộ nhớ RAM.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, VfsError> {
        Self::from_storage(PakStorage::Memory(bytes), None)
    }

    /// Phân tích cấu trúc dữ liệu từ storage và nạp Bảng chỉ mục.
    fn from_storage(storage: PakStorage, source_name: Option<String>) -> Result<Self, VfsError> {
        let data = storage.deref();
        if data.len() < PAK_HEADER_SIZE {
            return Err(VfsError::HeaderTooSmall(data.len()));
        }

        // 1. Phân tích Header 32 bytes
        let magic = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        if magic != MAGIC_PACK && magic != MAGIC_EOPI && magic != MAGIC_KAPK {
            return Err(VfsError::UnsupportedMagic(magic));
        }

        let file_count = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
        let index_offset = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
        let data_offset = u32::from_le_bytes([data[12], data[13], data[14], data[15]]);
        let crc32 = u32::from_le_bytes([data[16], data[17], data[18], data[19]]);

        let header = PakHeader {
            magic,
            file_count,
            index_offset,
            data_offset,
            crc32,
        };

        // 2. Ràng buộc an toàn: Bảng chỉ mục phải nằm trọn trong tệp
        let idx_start = index_offset as usize;
        let idx_bytes = (file_count as usize)
            .checked_mul(PAK_INDEX_ENTRY_SIZE)
            .ok_or(VfsError::IndexOutOfBounds {
                offset: index_offset as u64,
                count: file_count,
            })?;
        let idx_end = idx_start
            .checked_add(idx_bytes)
            .ok_or(VfsError::IndexOutOfBounds {
                offset: index_offset as u64,
                count: file_count,
            })?;

        if idx_start < PAK_HEADER_SIZE || idx_end > data.len() {
            return Err(VfsError::IndexOutOfBounds {
                offset: index_offset as u64,
                count: file_count,
            });
        }

        // 3. Phân tích danh sách các bản ghi trong Bảng chỉ mục
        let mut entries = Vec::with_capacity(file_count as usize);
        for i in 0..(file_count as usize) {
            let off = idx_start + i * PAK_INDEX_ENTRY_SIZE;
            let hash = u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]);
            let entry_offset = u32::from_le_bytes([
                data[off + 4],
                data[off + 5],
                data[off + 6],
                data[off + 7],
            ]);
            let uncompressed_size = u32::from_le_bytes([
                data[off + 8],
                data[off + 9],
                data[off + 10],
                data[off + 11],
            ]);
            let compress_size_flag = u32::from_le_bytes([
                data[off + 12],
                data[off + 13],
                data[off + 14],
                data[off + 15],
            ]);

            let compressed_size = compress_size_flag & COMPRESSED_SIZE_MASK;
            let compression_method = CompressionMethod::from_flag(compress_size_flag);

            // Kiểm tra khối dữ liệu con không vượt quá kích thước tệp
            let data_end = (entry_offset as usize)
                .checked_add(compressed_size as usize)
                .ok_or(VfsError::DataOutOfBounds {
                    offset: entry_offset as u64,
                    size: compressed_size,
                })?;

            if data_end > data.len() {
                return Err(VfsError::DataOutOfBounds {
                    offset: entry_offset as u64,
                    size: compressed_size,
                });
            }

            entries.push(PakEntry {
                hash,
                offset: entry_offset,
                uncompressed_size,
                compressed_size,
                compression_method,
            });
        }

        Ok(Self {
            storage,
            header,
            entries,
            source_name,
        })
    }

    /// File name this archive was opened from, if known.
    ///
    /// Memory-backed archives report `None`.
    pub fn source_name(&self) -> Option<&str> {
        self.source_name.as_deref()
    }

    /// Lấy thông tin Header của tệp PAK.
    #[inline]
    pub fn header(&self) -> &PakHeader {
        &self.header
    }

    /// Lấy danh sách tất cả các bản ghi tệp trong gói PAK.
    #[inline]
    pub fn entries(&self) -> &[PakEntry] {
        &self.entries
    }

    /// Số lượng tệp con lưu trữ trong gói.
    #[inline]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Kiểm tra gói PAK có rỗng không.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Tìm kiếm một bản ghi tệp trong gói bằng mã băm 32-bit theo thuật toán nhị phân $O(\log N)$.
    #[inline]
    pub fn find_entry(&self, hash: u32) -> Option<&PakEntry> {
        match self.entries.binary_search_by_key(&hash, |e| e.hash) {
            Ok(idx) => Some(&self.entries[idx]),
            Err(_) => None,
        }
    }

    /// Kiểm tra xem một mã băm có tồn tại trong gói PAK hay không.
    #[inline]
    pub fn contains_hash(&self, hash: u32) -> bool {
        self.find_entry(hash).is_some()
    }

    /// Kiểm tra xem một đường dẫn ảo có tồn tại trong gói PAK hay không.
    #[inline]
    pub fn contains_file(&self, virtual_path: &str) -> bool {
        let hash = hash_virtual_path(virtual_path);
        self.contains_hash(hash)
    }

    /// Đọc và tự động giải nén dữ liệu của một mục tệp `PakEntry`.
    pub fn read_entry(&self, entry: &PakEntry) -> Result<Vec<u8>, VfsError> {
        let start = entry.offset as usize;
        let end = start + entry.compressed_size as usize;
        let chunk = &self.storage[start..end];
        decompress_entry(
            chunk,
            entry.uncompressed_size as usize,
            entry.compression_method,
        )
    }

    /// Đọc và tự động giải nén tệp theo mã băm `uHash`.
    pub fn read_file_by_hash(&self, hash: u32) -> Result<Vec<u8>, VfsError> {
        match self.find_entry(hash) {
            Some(entry) => self.read_entry(entry),
            None => Err(VfsError::FileNotFound(format!("Mã băm: 0x{:08X}", hash))),
        }
    }

    /// Đọc và tự động giải nén tệp theo đường dẫn ảo dạng chuỗi (ví dụ: `\settings\serverlist.ini`).
    pub fn read_file(&self, virtual_path: &str) -> Result<Vec<u8>, VfsError> {
        let hash = hash_virtual_path(virtual_path);
        match self.find_entry(hash) {
            Some(entry) => self.read_entry(entry),
            None => Err(VfsError::FileNotFound(virtual_path.to_string())),
        }
    }
}
