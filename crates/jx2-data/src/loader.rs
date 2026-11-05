use std::path::Path;
use jx2_vfs::Vfs;
use crate::encoding::decode_text;
use crate::error::DataError;
use crate::ini::IniDocument;
use crate::tab::TabDocument;

/// Nạp và phân tích tệp INI trực tiếp từ Virtual File System (VFS)
pub fn load_ini_from_vfs(vfs: &Vfs, path: &str) -> Result<IniDocument, DataError> {
    let bytes = vfs
        .read(path)
        .map_err(|e| DataError::FileNotFound(format!("{path}: {e}")))?;

    let text = decode_text(&bytes);
    IniDocument::parse(&text)
}

/// Nạp và phân tích bảng dữ liệu TSV trực tiếp từ Virtual File System (VFS)
pub fn load_tab_from_vfs(vfs: &Vfs, path: &str) -> Result<TabDocument, DataError> {
    let bytes = vfs
        .read(path)
        .map_err(|e| DataError::FileNotFound(format!("{path}: {e}")))?;

    let text = decode_text(&bytes);
    TabDocument::parse(&text)
}

/// Nạp và phân tích tệp INI từ hệ thống tệp vật lý trên đĩa
pub fn load_ini_from_file(path: impl AsRef<Path>) -> Result<IniDocument, DataError> {
    let path_ref = path.as_ref();
    let bytes = std::fs::read(path_ref).map_err(|e| {
        DataError::FileNotFound(format!("{}: {e}", path_ref.display()))
    })?;

    let text = decode_text(&bytes);
    IniDocument::parse(&text)
}

/// Nạp và phân tích bảng dữ liệu TSV từ hệ thống tệp vật lý trên đĩa
pub fn load_tab_from_file(path: impl AsRef<Path>) -> Result<TabDocument, DataError> {
    let path_ref = path.as_ref();
    let bytes = std::fs::read(path_ref).map_err(|e| {
        DataError::FileNotFound(format!("{}: {e}", path_ref.display()))
    })?;

    let text = decode_text(&bytes);
    TabDocument::parse(&text)
}

