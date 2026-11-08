//! Tiện ích dùng chung cho các test tích hợp của `jx2-ui`.

#![allow(dead_code)]

use std::path::Path;

use jx2_ui::{parse_layout, UiTree};
use jx2_vfs::PakArchive;

/// Đường dẫn thư mục `data` của client 2021 (chỉ đọc).
pub const CLIENT_DATA_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data";

/// Dựng cây từ chuỗi INI tổng hợp.
pub fn tree_from(ini: &str) -> UiTree {
    UiTree::from_layout(&parse_layout(ini.as_bytes(), 0xAABB_CCDD))
}

/// Mở `ui.pak` thật nếu có (test tự bỏ qua khi máy không có dữ liệu client).
pub fn open_ui_pak() -> Option<PakArchive> {
    let path = Path::new(CLIENT_DATA_DIR).join("ui.pak");
    if !path.exists() {
        eprintln!("Bỏ qua test vì không thấy {}", path.display());
        return None;
    }
    Some(PakArchive::open(&path).expect("phải mở được ui.pak"))
}
