//! Module giải nén dữ liệu từ các gói PAK của Kingsoft JX2.
//!
//! Tái hiện lại 100% thuật toán giải nén từ `Engine.dll` (VA `0x1001BD20` và `0x100DBF50`):
//! - `TYPE_NONE` (`0x0000_0000`): Dữ liệu thô không nén.
//! - `TYPE_UCL` (`0x2000_0000`): Biến thể bitstream NRV2B-8 (aPLib) của Kingsoft.
//! - `TYPE_FRAME` (`0x1000_0000`): Container phân mảnh dành riêng cho file sprite hoạt cảnh `.spr`.

use crate::error::VfsError;

/// Cờ phương thức nén: Dữ liệu thô không nén (`0x0000_0000`).
pub const FLAG_TYPE_NONE: u32 = 0x0000_0000;

/// Cờ phương thức nén: Container đa phân mảnh `.spr` (`0x1000_0000`).
pub const FLAG_TYPE_FRAME: u32 = 0x1000_0000;

/// Cờ phương thức nén: Bitstream UCL NRV2B-8 / aPLib (`0x2000_0000`).
pub const FLAG_TYPE_UCL: u32 = 0x2000_0000;

/// Mặt nạ lấy cờ phương thức nén (4 bits cao của `uCompressSizeFlag`).
pub const COMPRESSION_FLAG_MASK: u32 = 0xF000_0000;

/// Mặt nạ lấy độ dài dữ liệu nén thực tế (27 bits thấp của `uCompressSizeFlag`).
pub const COMPRESSED_SIZE_MASK: u32 = 0x07FF_FFFF;

/// Phương thức nén của một mục dữ liệu trong gói PAK.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionMethod {
    /// Không nén (dữ liệu thô).
    None,
    /// Nén đơn bitstream UCL NRV2B-8 / aPLib.
    Nrv2b,
    /// Container đa phân mảnh của file Sprite (.spr).
    MultiFrame,
    /// Cờ phương thức nén lạ chưa được hỗ trợ.
    Unknown(u32),
}

impl CompressionMethod {
    /// Trích xuất phương thức nén từ trường `uCompressSizeFlag`.
    #[inline]
    pub fn from_flag(flag: u32) -> Self {
        match flag & COMPRESSION_FLAG_MASK {
            FLAG_TYPE_NONE => CompressionMethod::None,
            FLAG_TYPE_UCL => CompressionMethod::Nrv2b,
            FLAG_TYPE_FRAME => CompressionMethod::MultiFrame,
            other => CompressionMethod::Unknown(other),
        }
    }

    /// Chuyển phương thức nén thành giá trị cờ 32-bit tương ứng.
    #[inline]
    pub fn to_flag(&self) -> u32 {
        match self {
            CompressionMethod::None => FLAG_TYPE_NONE,
            CompressionMethod::Nrv2b => FLAG_TYPE_UCL,
            CompressionMethod::MultiFrame => FLAG_TYPE_FRAME,
            CompressionMethod::Unknown(v) => *v,
        }
    }
}

/// Trình quản lý luồng đọc bitstream NRV2B.
struct BitStream<'a> {
    src: &'a [u8],
    pos: usize,
    buf: u32,
}

impl<'a> BitStream<'a> {
    #[inline]
    fn new(src: &'a [u8]) -> Self {
        Self {
            src,
            pos: 0,
            buf: 0,
        }
    }

    #[inline]
    fn next_bit(&mut self) -> Result<u32, VfsError> {
        if (self.buf & 0x7F) != 0 {
            self.buf = self.buf.wrapping_shl(1);
        } else {
            if self.pos >= self.src.len() {
                return Err(VfsError::CorruptedBitstream);
            }
            let b = self.src[self.pos] as u32;
            self.pos += 1;
            self.buf = (b << 1) | 1;
        }
        Ok((self.buf >> 8) & 1)
    }

    #[inline]
    fn next_byte(&mut self) -> Result<u8, VfsError> {
        if self.pos >= self.src.len() {
            return Err(VfsError::CorruptedBitstream);
        }
        let b = self.src[self.pos];
        self.pos += 1;
        Ok(b)
    }
}

/// Giải nén khối dữ liệu nén bitstream NRV2B-8 / aPLib của Kingsoft JX2.
///
/// # Tham số
/// - `src`: Khối byte dữ liệu nén đọc từ gói PAK.
/// - `expected_len`: Kích thước tệp thật sau khi giải nén (`uUncompressedSize`).
///
/// # Trả về
/// `Ok(Vec<u8>)` chứa toàn bộ byte sau giải nén, hoặc `Err(VfsError)` nếu dữ liệu hỏng.
pub fn decompress_nrv2b(src: &[u8], expected_len: usize) -> Result<Vec<u8>, VfsError> {
    if expected_len == 0 {
        return Ok(Vec::new());
    }

    let mut dst = vec![0u8; expected_len];
    let mut dst_pos = 0usize;
    let mut stream = BitStream::new(src);
    let mut last_offset = 1usize;

    while dst_pos < expected_len {
        let bit = match stream.next_bit() {
            Ok(b) => b,
            Err(_) => {
                // Hết bitstream
                break;
            }
        };

        if bit == 1 {
            // Nhánh Literal: nạp 1 byte thô ghi vào buffer đích
            let byte = stream.next_byte()?;
            dst[dst_pos] = byte;
            dst_pos += 1;
            continue;
        }

        // Nhánh Match Run: đọc chuỗi Elias Gamma tính offset
        let mut edx = 1u32;
        loop {
            let b = stream.next_bit()?;
            edx = (edx << 1) | b;
            if stream.next_bit()? == 1 {
                break;
            }
        }

        let ebx = if edx == 2 {
            last_offset
        } else {
            let next_b = stream.next_byte()? as u32;
            let raw_off = next_b.wrapping_add((edx.wrapping_sub(3)) << 8);
            if raw_off == 0xFFFF_FFFF {
                // Ký hiệu kết thúc luồng dữ liệu (EOF Marker)
                break;
            }
            let off = (raw_off as usize).wrapping_add(1);
            last_offset = off;
            off
        };

        // Đọc 2 bit đầu của độ dài lặp
        let bit1 = stream.next_bit()?;
        let bit2 = stream.next_bit()?;
        let mut edi = (bit1 << 1) | bit2;
        if edi == 0 {
            edi = 1;
            loop {
                let b = stream.next_bit()?;
                edi = (edi << 1) | b;
                if stream.next_bit()? == 1 {
                    break;
                }
            }
            edi = edi.wrapping_add(2);
        }

        if ebx > 0x0D00 {
            edi = edi.wrapping_add(1);
        }

        // Kiểm tra khoảng cách lùi hợp lệ
        if ebx == 0 || dst_pos < ebx {
            return Err(VfsError::InvalidMatchOffset {
                offset: ebx,
                current: dst_pos,
            });
        }

        let copy_len = (edi as usize) + 1;
        if dst_pos + copy_len > expected_len {
            return Err(VfsError::DecompressSizeMismatch {
                actual: dst_pos + copy_len,
                expected: expected_len,
            });
        }

        // Sao chép từng byte từ lịch sử giải nén (hỗ trợ cả RLE overlap)
        for _ in 0..copy_len {
            let byte = dst[dst_pos - ebx];
            dst[dst_pos] = byte;
            dst_pos += 1;
        }
    }

    if dst_pos != expected_len {
        return Err(VfsError::DecompressSizeMismatch {
            actual: dst_pos,
            expected: expected_len,
        });
    }

    Ok(dst)
}

/// Giải nén định dạng phân mảnh đa khung `TYPE_FRAME` (`0x1000_0000`).
pub fn decompress_frame(src: &[u8], expected_len: usize) -> Result<Vec<u8>, VfsError> {
    if src.len() < 8 {
        return Err(VfsError::CorruptedBitstream);
    }

    let num_fragments = u32::from_le_bytes([src[0], src[1], src[2], src[3]]) as usize;
    let info_offset = u32::from_le_bytes([src[4], src[5], src[6], src[7]]) as usize;

    let info_bytes = num_fragments
        .checked_mul(12)
        .ok_or(VfsError::CorruptedBitstream)?;
    let info_end = info_offset
        .checked_add(info_bytes)
        .ok_or(VfsError::CorruptedBitstream)?;

    if info_end > src.len() {
        return Err(VfsError::DataOutOfBounds {
            offset: info_offset as u64,
            size: info_bytes as u32,
        });
    }

    let mut result = Vec::with_capacity(expected_len);

    for i in 0..num_fragments {
        let entry_off = info_offset + i * 12;
        let frag_offset = u32::from_le_bytes([
            src[entry_off],
            src[entry_off + 1],
            src[entry_off + 2],
            src[entry_off + 3],
        ]) as usize;
        let frag_usize = u32::from_le_bytes([
            src[entry_off + 4],
            src[entry_off + 5],
            src[entry_off + 6],
            src[entry_off + 7],
        ]) as usize;
        let frag_csize_flag = u32::from_le_bytes([
            src[entry_off + 8],
            src[entry_off + 9],
            src[entry_off + 10],
            src[entry_off + 11],
        ]);

        let comp_len = (frag_csize_flag & COMPRESSED_SIZE_MASK) as usize;
        let method = CompressionMethod::from_flag(frag_csize_flag);

        let frag_data_end = frag_offset
            .checked_add(comp_len)
            .ok_or(VfsError::CorruptedBitstream)?;

        if frag_data_end > src.len() {
            return Err(VfsError::DataOutOfBounds {
                offset: frag_offset as u64,
                size: comp_len as u32,
            });
        }

        let chunk = &src[frag_offset..frag_data_end];
        let decompressed_chunk = match method {
            CompressionMethod::None => {
                if chunk.len() < frag_usize {
                    return Err(VfsError::CorruptedBitstream);
                }
                chunk[..frag_usize].to_vec()
            }
            CompressionMethod::Nrv2b => decompress_nrv2b(chunk, frag_usize)?,
            other => return Err(VfsError::UnsupportedCompression(other.to_flag())),
        };

        result.extend_from_slice(&decompressed_chunk);
    }

    if result.len() != expected_len {
        return Err(VfsError::DecompressSizeMismatch {
            actual: result.len(),
            expected: expected_len,
        });
    }

    Ok(result)
}

/// Giải nén dữ liệu tổng quát theo phương thức nén và kích thước kỳ vọng.
pub fn decompress_entry(
    src: &[u8],
    expected_len: usize,
    method: CompressionMethod,
) -> Result<Vec<u8>, VfsError> {
    match method {
        CompressionMethod::None => {
            if src.len() < expected_len {
                return Err(VfsError::DecompressSizeMismatch {
                    actual: src.len(),
                    expected: expected_len,
                });
            }
            Ok(src[..expected_len].to_vec())
        }
        CompressionMethod::Nrv2b => decompress_nrv2b(src, expected_len),
        CompressionMethod::MultiFrame => decompress_frame(src, expected_len),
        CompressionMethod::Unknown(flag) => Err(VfsError::UnsupportedCompression(flag)),
    }
}

