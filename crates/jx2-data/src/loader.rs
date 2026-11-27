use crate::aes_tab::{decode_hex_aes256_cbc, default_client_tab_aes_key, XxConfig};
use crate::encoding::decode_text;
use crate::error::DataError;
use crate::ini::IniDocument;
use crate::tab::TabDocument;
use jx2_vfs::{Vfs, VfsError};
use std::path::Path;

/// Nạp và phân tích tệp INI trực tiếp từ Virtual File System (VFS)
pub fn load_ini_from_vfs(vfs: &Vfs, path: &str) -> Result<IniDocument, DataError> {
    let bytes = vfs
        .read(path)
        .map_err(|e| DataError::FileNotFound(format!("{path}: {e}")))?;

    let text = decode_text(&bytes);
    IniDocument::parse(&text)
}

/// Loads raw tab-file bytes from the VFS, applying `xx_config.ini` AES-256-CBC
/// decryption when enabled and configured for `path`. Legacy anchor: 0x100c8d5a.
pub fn load_tab_bytes_from_vfs(vfs: &Vfs, path: &str) -> Result<Vec<u8>, DataError> {
    let bytes = match vfs.read(path) {
        Ok(raw) => raw,
        Err(VfsError::FileNotFound(_)) => {
            let slash_path = path.trim_start_matches(['/', '\\']).replace('\\', "/");
            if slash_path != path {
                vfs.read(&slash_path)
                    .map_err(|e| DataError::FileNotFound(format!("{path}: {e}")))?
            } else {
                return Err(DataError::FileNotFound(path.to_string()));
            }
        }
        Err(VfsError::Io(err)) => return Err(DataError::Io(err)),
        Err(err) => return Err(DataError::FileNotFound(format!("{path}: {err}"))),
    };

    if let Some(cfg) = XxConfig::load_from_vfs(vfs)? {
        if cfg.requires_decode(path) {
            return decode_hex_aes256_cbc(&bytes, &default_client_tab_aes_key());
        }
    }

    Ok(bytes)
}

/// Loads the selected path through its configured transformation before parsing TSV. Legacy anchor: 0x100c8d5a.
pub fn load_tab_from_vfs(vfs: &Vfs, path: &str) -> Result<TabDocument, DataError> {
    let bytes = load_tab_bytes_from_vfs(vfs, path)?;
    let text = decode_text(&bytes);
    TabDocument::parse(&text)
}

/// Nạp và phân tích tệp INI từ hệ thống tệp vật lý trên đĩa
pub fn load_ini_from_file(path: impl AsRef<Path>) -> Result<IniDocument, DataError> {
    let path_ref = path.as_ref();
    let bytes = std::fs::read(path_ref)
        .map_err(|e| DataError::FileNotFound(format!("{}: {e}", path_ref.display())))?;

    let text = decode_text(&bytes);
    IniDocument::parse(&text)
}

/// Nạp và phân tích bảng dữ liệu TSV từ hệ thống tệp vật lý trên đĩa
pub fn load_tab_from_file(path: impl AsRef<Path>) -> Result<TabDocument, DataError> {
    let path_ref = path.as_ref();
    let bytes = std::fs::read(path_ref)
        .map_err(|e| DataError::FileNotFound(format!("{}: {e}", path_ref.display())))?;

    let text = decode_text(&bytes);
    TabDocument::parse(&text)
}
