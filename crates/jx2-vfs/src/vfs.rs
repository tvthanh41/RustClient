//! Module điều phối Hệ thống Tệp Ảo (Virtual File System - VFS).
//!
//! Tái hiện lại tầng VFS cốt lõi từ `Engine.dll` (`0x10002260` `g_LoadPackageFiles`,
//! `0x10002340` `g_OpenFile`, `0x1000CA30`, và biến `g_nFindFileMode` tại `0x10037030`):
//! - Đọc và phân tích tệp cấu hình `package.ini`.
//! - Quản lý chuỗi ưu tiên gói PAK (slot nhỏ hơn ưu tiên cao hơn, từ 0 đến 31).
//! - Cơ chế tìm kiếm ưu tiên đĩa `DiskFirst` hoặc ưu tiên gói `PakFirst`.
//! - Ánh xạ đường dẫn đa nền tảng (Windows, Linux, macOS) và an toàn đa luồng (`Send + Sync`).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::error::VfsError;
use crate::hash::{hash_bytes, hash_virtual_path, normalize_virtual_path};
use crate::pak::PakArchive;

/// Chế độ tìm kiếm tệp ảo của VFS (tương đương `g_nFindFileMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FindFileMode {
    /// Mặc định (Kingsoft `g_nFindFileMode == 0`): Kiểm tra tệp rời ngoài đĩa trước.
    /// Nếu không có mới quét vào các gói PAK theo thứ tự ưu tiên.
    #[default]
    DiskFirst,

    /// Ưu tiên tìm kiếm trong các gói PAK trước.
    /// Nếu không có mới tìm tệp ngoài đĩa.
    PakFirst,
}

/// Cấu hình khởi tạo Virtual File System.
#[derive(Debug, Clone)]
pub struct VfsConfig {
    /// Thư mục gốc của game client (chứa thư mục `data`, `package.ini`, `settings`...).
    pub root_dir: PathBuf,
    /// Tên tệp cấu hình gói (mặc định là `"package.ini"`).
    pub package_ini_name: String,
    /// Chế độ tìm kiếm tệp (DiskFirst hoặc PakFirst).
    pub find_mode: FindFileMode,
}

impl Default for VfsConfig {
    fn default() -> Self {
        Self {
            root_dir: PathBuf::from("."),
            package_ini_name: String::from("package.ini"),
            find_mode: FindFileMode::DiskFirst,
        }
    }
}

/// Hệ thống tệp ảo hoàn chỉnh của Game Client Võ Lâm Truyền Kỳ 2.
#[derive(Debug)]
pub struct VirtualFileSystem {
    root_dir: PathBuf,
    packages: Vec<PakArchive>,
    find_mode: FindFileMode,
    disk_hash_index: OnceLock<HashMap<u32, PathBuf>>,
}

impl Default for VirtualFileSystem {
    fn default() -> Self {
        Self::new(".", FindFileMode::DiskFirst)
    }
}

impl VirtualFileSystem {
    /// Khởi tạo VFS từ cấu hình và tự động nạp `package.ini`.
    pub fn init(config: VfsConfig) -> Result<Self, VfsError> {
        Self::init_with_mode(config, false)
    }

    /// Initializes VFS like [`Self::init`], returning `Err` if any listed existing PAK fails to open.
    pub fn init_strict(config: VfsConfig) -> Result<Self, VfsError> {
        Self::init_with_mode(config, true)
    }

    fn init_with_mode(config: VfsConfig, strict: bool) -> Result<Self, VfsError> {
        let mut vfs = Self {
            root_dir: config.root_dir.clone(),
            packages: Vec::new(),
            find_mode: config.find_mode,
            disk_hash_index: OnceLock::new(),
        };

        if let Some(ini_path) =
            resolve_case_insensitive_rel_path(&vfs.root_dir, &config.package_ini_name)
                .filter(|p| p.is_file())
        {
            if strict {
                vfs.load_package_ini_strict(&ini_path)?;
            } else {
                vfs.load_package_ini(&ini_path)?;
            }
        }

        Ok(vfs)
    }

    /// Khởi tạo VFS trống chỉ với thư mục gốc và chế độ tìm kiếm.
    pub fn new<P: AsRef<Path>>(root_dir: P, find_mode: FindFileMode) -> Self {
        Self {
            root_dir: root_dir.as_ref().to_path_buf(),
            packages: Vec::new(),
            find_mode,
            disk_hash_index: OnceLock::new(),
        }
    }

    /// Thiết lập thư mục gốc của VFS.
    pub fn set_root_dir<P: AsRef<Path>>(&mut self, root_dir: P) {
        self.root_dir = root_dir.as_ref().to_path_buf();
        self.disk_hash_index = OnceLock::new();
    }

    /// Đọc và nạp danh sách các file PAK từ `package.ini`.
    pub fn load_package_ini<P: AsRef<Path>>(&mut self, ini_path: P) -> Result<(), VfsError> {
        self.load_package_ini_with_mode(ini_path.as_ref(), false)
    }

    /// Loads PAK archives listed in `ini_path`, returning `Err` if any existing listed PAK fails to open.
    pub fn load_package_ini_strict<P: AsRef<Path>>(&mut self, ini_path: P) -> Result<(), VfsError> {
        self.load_package_ini_with_mode(ini_path.as_ref(), true)
    }

    fn load_package_ini_with_mode(
        &mut self,
        ini_path: &Path,
        strict: bool,
    ) -> Result<(), VfsError> {
        let content = fs::read_to_string(ini_path)?;
        let (data_dir_rel, pak_files) = parse_package_ini_content(&content);

        let data_dir = if data_dir_rel.trim().is_empty() {
            self.root_dir.clone()
        } else {
            let Some(resolved) = resolve_case_insensitive_rel_path(&self.root_dir, &data_dir_rel)
                .filter(|p| p.is_dir())
            else {
                return Ok(());
            };
            resolved
        };

        for pak_name in pak_files {
            let Some(pak_full_path) =
                resolve_case_insensitive_rel_path(&data_dir, &pak_name).filter(|p| p.is_file())
            else {
                continue;
            };
            match PakArchive::open(&pak_full_path) {
                Ok(archive) => self.packages.push(archive),
                Err(e) if strict => return Err(e),
                Err(e) => {
                    eprintln!(
                        "[VFS Warning] Không thể mở gói PAK '{}': {:?}",
                        pak_full_path.display(),
                        e
                    );
                }
            }
        }

        Ok(())
    }

    /// Thêm một gói PAK vào chuỗi ưu tiên (gói thêm trước có độ ưu tiên cao hơn).
    pub fn add_package(&mut self, archive: PakArchive) {
        self.packages.push(archive);
    }

    /// Nạp một file PAK từ đĩa và thêm vào cuối chuỗi ưu tiên.
    pub fn load_package<P: AsRef<Path>>(&mut self, path: P) -> Result<(), VfsError> {
        let archive = PakArchive::open(path)?;
        self.packages.push(archive);
        Ok(())
    }

    /// Lấy danh sách các gói PAK hiện đang quản lý.
    #[inline]
    pub fn packages(&self) -> &[PakArchive] {
        &self.packages
    }

    /// Số lượng gói PAK đã nạp.
    #[inline]
    pub fn package_count(&self) -> usize {
        self.packages.len()
    }

    /// File names of the loaded packages in priority order.
    ///
    /// Memory-backed archives without a source file report `"<memory>"`.
    pub fn package_names(&self) -> Vec<String> {
        self.packages
            .iter()
            .map(|a| a.source_name().unwrap_or("<memory>").to_string())
            .collect()
    }

    /// Lấy chế độ tìm kiếm hiện tại.
    #[inline]
    pub fn find_mode(&self) -> FindFileMode {
        self.find_mode
    }

    /// Thiết lập chế độ tìm kiếm.
    #[inline]
    pub fn set_find_mode(&mut self, mode: FindFileMode) {
        self.find_mode = mode;
    }

    /// Đọc toàn bộ nội dung tệp ảo ra byte buffer (bí danh ngắn gọn của `read_file`).
    #[inline]
    pub fn read(&self, virtual_path: &str) -> Result<Vec<u8>, VfsError> {
        self.read_file(virtual_path)
    }

    /// Đọc toàn bộ nội dung tệp ảo ra byte buffer.
    ///
    /// Tuân thủ quy tắc ưu tiên `DiskFirst` hoặc `PakFirst`.
    pub fn read_file(&self, virtual_path: &str) -> Result<Vec<u8>, VfsError> {
        match self.find_mode {
            FindFileMode::DiskFirst => {
                if let Some(data) = self.try_read_from_disk(virtual_path) {
                    return Ok(data);
                }
                self.read_from_packages(virtual_path)
            }
            FindFileMode::PakFirst => match self.read_from_packages(virtual_path) {
                Ok(data) => Ok(data),
                Err(_) => {
                    if let Some(data) = self.try_read_from_disk(virtual_path) {
                        Ok(data)
                    } else {
                        Err(VfsError::FileNotFound(virtual_path.to_string()))
                    }
                }
            },
        }
    }

    /// Đọc toàn bộ nội dung tệp ảo và chuyển thành chuỗi `String`.
    ///
    /// Tự động loại bỏ UTF-8 BOM nếu có. Nếu chuỗi không phải UTF-8 hợp lệ
    /// (ví dụ mã ANSI/TCVN3/GBK trong game cổ), tự động giải mã bảo toàn từng byte.
    pub fn read_to_string(&self, virtual_path: &str) -> Result<String, VfsError> {
        let bytes = self.read_file(virtual_path)?;
        let slice = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            &bytes[3..]
        } else {
            &bytes[..]
        };

        match String::from_utf8(slice.to_vec()) {
            Ok(s) => Ok(s),
            Err(_) => {
                // Fallback: giải mã bảo toàn byte-to-char (Latin1 / ANSI) không làm mất mát byte
                Ok(slice.iter().map(|&b| b as char).collect())
            }
        }
    }

    /// Kiểm tra xem một tệp ảo có tồn tại trên đĩa hoặc trong các gói PAK hay không.
    pub fn exists(&self, virtual_path: &str) -> bool {
        match self.find_mode {
            FindFileMode::DiskFirst => {
                self.resolve_disk_path(virtual_path).is_some()
                    || self.exists_in_packages(virtual_path)
            }
            FindFileMode::PakFirst => {
                self.exists_in_packages(virtual_path)
                    || self.resolve_disk_path(virtual_path).is_some()
            }
        }
    }

    /// Lấy kích thước tệp thật (bytes) của tệp ảo.
    pub fn get_file_size(&self, virtual_path: &str) -> Result<usize, VfsError> {
        match self.find_mode {
            FindFileMode::DiskFirst => {
                if let Some(disk_path) = self.resolve_disk_path(virtual_path) {
                    let meta = fs::metadata(disk_path)?;
                    return Ok(meta.len() as usize);
                }
                self.get_pak_file_size(virtual_path)
            }
            FindFileMode::PakFirst => match self.get_pak_file_size(virtual_path) {
                Ok(size) => Ok(size),
                Err(_) => {
                    if let Some(disk_path) = self.resolve_disk_path(virtual_path) {
                        let meta = fs::metadata(disk_path)?;
                        Ok(meta.len() as usize)
                    } else {
                        Err(VfsError::FileNotFound(virtual_path.to_string()))
                    }
                }
            },
        }
    }

    /// Đọc trực tiếp từ tệp rời trên ổ đĩa nếu tồn tại.
    fn try_read_from_disk(&self, virtual_path: &str) -> Option<Vec<u8>> {
        let disk_path = self.resolve_disk_path(virtual_path)?;
        fs::read(disk_path).ok()
    }

    /// Tìm kiếm và đọc tệp trong chuỗi các gói PAK theo thứ tự ưu tiên (slot nhỏ trước).
    fn read_from_packages(&self, virtual_path: &str) -> Result<Vec<u8>, VfsError> {
        let hash = hash_virtual_path(virtual_path);
        for archive in &self.packages {
            if let Some(entry) = archive.find_entry(hash) {
                return archive.read_entry(entry);
            }
        }
        Err(VfsError::FileNotFound(virtual_path.to_string()))
    }

    /// Kiểm tra sự tồn tại trong các gói PAK.
    fn exists_in_packages(&self, virtual_path: &str) -> bool {
        let hash = hash_virtual_path(virtual_path);
        for archive in &self.packages {
            if archive.contains_hash(hash) {
                return true;
            }
        }
        false
    }

    /// Reads a virtual file by 32-bit Kingsoft path hash, honoring `DiskFirst`/`PakFirst`.
    /// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §3.1.
    pub fn read_file_by_hash(&self, hash: u32) -> Result<Vec<u8>, VfsError> {
        match self.find_mode {
            FindFileMode::DiskFirst => self
                .try_read_hash_from_disk(hash)
                .map_or_else(|| self.read_hash_from_packages(hash), Ok),
            FindFileMode::PakFirst => self.read_hash_from_packages(hash).or_else(|_| {
                self.try_read_hash_from_disk(hash)
                    .ok_or_else(|| VfsError::FileNotFound(format!("Mã băm: 0x{:08X}", hash)))
            }),
        }
    }

    /// Checks whether a 32-bit virtual path hash exists on disk or in loaded PAK archives.
    /// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §3.1.
    pub fn contains_hash(&self, hash: u32) -> bool {
        match self.find_mode {
            FindFileMode::DiskFirst => {
                self.disk_hash_index().contains_key(&hash)
                    || self.packages.iter().any(|a| a.contains_hash(hash))
            }
            FindFileMode::PakFirst => {
                self.packages.iter().any(|a| a.contains_hash(hash))
                    || self.disk_hash_index().contains_key(&hash)
            }
        }
    }

    fn disk_hash_index(&self) -> &HashMap<u32, PathBuf> {
        self.disk_hash_index.get_or_init(|| {
            let mut index = HashMap::new();
            walk_disk_hash_index(&self.root_dir, "", &mut index);
            index
        })
    }

    fn try_read_hash_from_disk(&self, hash: u32) -> Option<Vec<u8>> {
        fs::read(self.disk_hash_index().get(&hash)?).ok()
    }

    fn read_hash_from_packages(&self, hash: u32) -> Result<Vec<u8>, VfsError> {
        for archive in &self.packages {
            if let Some(entry) = archive.find_entry(hash) {
                return archive.read_entry(entry);
            }
        }
        Err(VfsError::FileNotFound(format!("Mã băm: 0x{:08X}", hash)))
    }

    /// Lấy kích thước tệp thật trong các gói PAK.
    fn get_pak_file_size(&self, virtual_path: &str) -> Result<usize, VfsError> {
        let hash = hash_virtual_path(virtual_path);
        for archive in &self.packages {
            if let Some(entry) = archive.find_entry(hash) {
                return Ok(entry.uncompressed_size as usize);
            }
        }
        Err(VfsError::FileNotFound(virtual_path.to_string()))
    }

    /// Phân giải đường dẫn tệp rời trên đĩa hỗ trợ đa nền tảng.
    fn resolve_disk_path(&self, virtual_path: &str) -> Option<PathBuf> {
        let clean_path = virtual_path.trim().trim_start_matches(['/', '\\']);
        if clean_path.is_empty() {
            return None;
        }
        resolve_case_insensitive_rel_path(&self.root_dir, clean_path).filter(|p| p.is_file())
    }
}

fn is_skipped_index_dir(name: &str) -> bool {
    ["data", "userdata", "logs"]
        .iter()
        .any(|d| name.eq_ignore_ascii_case(d))
}

fn is_skipped_index_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("pak") || e.eq_ignore_ascii_case("tmp"))
}

fn walk_disk_hash_index(dir: &Path, rel_prefix: &str, index: &mut HashMap<u32, PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        let Some(name) = decode_entry_name(&entry.file_name()) else {
            continue;
        };
        let rel = if rel_prefix.is_empty() {
            name
        } else {
            format!("{rel_prefix}/{name}")
        };
        let path = entry.path();
        if ft.is_dir() {
            if rel_prefix.is_empty() && is_skipped_index_dir(&rel) {
                continue;
            }
            walk_disk_hash_index(&path, &rel, index);
        } else if ft.is_file() && !is_skipped_index_file(&path) {
            let norm = normalize_virtual_path(&rel);
            index
                .entry(hash_virtual_path(&rel))
                .or_insert_with(|| path.clone());
            if !norm.is_ascii() {
                let (gbk, _, _) = encoding_rs::GBK.encode(&norm);
                index.entry(hash_bytes(&gbk)).or_insert(path);
            }
        }
    }
}

pub const PACKAGE_INI_CANDIDATES: [&str; 3] = ["EopiVip.ini", "EoPiVIP.ini", "package.ini"];

fn decode_entry_name(os_name: &std::ffi::OsStr) -> Option<String> {
    if let Some(s) = os_name.to_str() {
        return Some(s.to_string());
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let (cow, _, _) = encoding_rs::GBK.decode(os_name.as_bytes());
        Some(cow.into_owned())
    }
    #[cfg(not(unix))]
    {
        None
    }
}

/// Resolves a single child entry under `dir` matching `name` ASCII-case-insensitively,
/// preferring an exact-case match and returning the true on-disk entry casing.
/// Decodes non-UTF-8 GBK directory entries on Unix.
/// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §3.2.
pub fn resolve_case_insensitive_child(dir: &Path, name: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    let mut ci_match = None;
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(entry_name) = decode_entry_name(&file_name) else {
            continue;
        };
        if entry_name == name {
            return Some(entry.path());
        }
        if ci_match.is_none() && entry_name.eq_ignore_ascii_case(name) {
            ci_match = Some(entry.path());
        }
    }
    ci_match
}

/// Resolves an existing case-insensitive child (preserving on-disk casing) or falls back to `dir.join(canonical_name)` for writes.
pub fn resolve_or_default_child(dir: &Path, canonical_name: &str) -> PathBuf {
    resolve_case_insensitive_child(dir, canonical_name).unwrap_or_else(|| dir.join(canonical_name))
}

/// Resolves a relative path containing `/` or `\` separators segment-by-segment case-insensitively.
pub fn resolve_case_insensitive_rel_path(base: &Path, rel: &str) -> Option<PathBuf> {
    let mut current = base.to_path_buf();
    for segment in rel.trim().split(['/', '\\']) {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            current.pop();
            continue;
        }
        current = resolve_case_insensitive_child(&current, segment)?;
    }
    Some(current)
}

/// Resolves the highest-precedence package INI in `root_dir`, returning `(full_path, actual_on_disk_filename)`.
pub fn resolve_package_ini(root_dir: &Path) -> Option<(PathBuf, String)> {
    for candidate in PACKAGE_INI_CANDIDATES {
        if let Some(path) =
            resolve_case_insensitive_child(root_dir, candidate).filter(|p| p.is_file())
        {
            let actual = path.file_name()?.to_str()?.to_string();
            return Some((path, actual));
        }
    }
    None
}

/// Resolves existing PAK archive paths listed in the highest-precedence package INI
/// (`EopiVip.ini` / `package.ini`) under `root_dir`, sorted in numeric slot order.
/// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §2.2.
pub fn resolve_pak_paths_from_ini(root_dir: &Path) -> Vec<PathBuf> {
    let Some((ini_path, _)) = resolve_package_ini(root_dir) else {
        return Vec::new();
    };
    let Ok(content) = fs::read_to_string(&ini_path) else {
        return Vec::new();
    };
    let (data_path, pak_files) = parse_package_ini_content(&content);
    let data_dir = if data_path.trim().is_empty() {
        root_dir.to_path_buf()
    } else {
        match resolve_case_insensitive_rel_path(root_dir, &data_path).filter(|p| p.is_dir()) {
            Some(dir) => dir,
            None => return Vec::new(),
        }
    };
    pak_files
        .into_iter()
        .filter_map(|name| resolve_case_insensitive_rel_path(&data_dir, &name))
        .filter(|path| path.is_file())
        .collect()
}

/// Phân tích nội dung tệp `package.ini`.
///
/// Trả về `(data_path_relative, sorted_pak_filenames)`.
pub fn parse_package_ini_content(content: &str) -> (String, Vec<String>) {
    let mut data_path = String::new();
    let mut slots: Vec<(u32, String)> = Vec::new();
    let mut in_package_section = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
            continue;
        }

        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let section = &trimmed[1..trimmed.len() - 1].trim();
            in_package_section = section.eq_ignore_ascii_case("Package");
            continue;
        }

        if in_package_section {
            if let Some((key, val)) = trimmed.split_once('=') {
                let k = key.trim();
                let v = val.trim();
                if k.eq_ignore_ascii_case("Path") {
                    data_path = v.to_string();
                } else if let Ok(slot_idx) = k.parse::<u32>() {
                    slots.push((slot_idx, v.to_string()));
                }
            }
        }
    }

    // Sắp xếp theo slot_idx tăng dần (slot 0 ưu tiên cao nhất)
    slots.sort_by_key(|&(idx, _)| idx);

    let pak_files = slots.into_iter().map(|(_, name)| name).collect();
    (data_path, pak_files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_package_ini() {
        let ini = r#"
[Package]
Path=\data

0=serverlist.pak
1=eopi.pak
13=font.pak
2=update_c.pak
"#;
        let (path, files) = parse_package_ini_content(ini);
        assert_eq!(path, r"\data");
        // Kiểm tra thứ tự sắp xếp theo slot: 0, 1, 2, 13
        assert_eq!(
            files,
            vec!["serverlist.pak", "eopi.pak", "update_c.pak", "font.pak"]
        );
    }
}
