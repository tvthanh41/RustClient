//! Nạp layout từ gói PAK / VFS.

use jx2_vfs::{PakArchive, VirtualFileSystem};

use super::ini::parse_layout;
use super::model::LayoutDoc;
use crate::error::UiError;

/// Đọc một entry theo mã băm từ gói PAK và parse thành layout.
///
/// # Lỗi
/// Trả [`UiError::Vfs`] khi entry không tồn tại hoặc giải nén thất bại.
pub fn load_layout_from_pak(archive: &PakArchive, hash: u32) -> Result<LayoutDoc, UiError> {
    let bytes = archive.read_file_by_hash(hash)?;
    Ok(parse_layout(&bytes, hash))
}

/// Đọc một layout theo mã băm qua VFS (tự tìm trong các gói đã nạp).
pub fn load_layout(vfs: &VirtualFileSystem, hash: u32) -> Result<LayoutDoc, UiError> {
    let bytes = vfs.read_file_by_hash(hash)?;
    Ok(parse_layout(&bytes, hash))
}

/// Returns `true` when `doc` has no `._WndType` sections but is a layout (`[Main]`
/// plus layout geometry/text keys), excluding config-only INI files.
/// See docs/evidence/kwnd-widget-framework-and-layout-parity.md (§5.2, U-10-18-1).
pub fn is_untyped_layout(doc: &LayoutDoc) -> bool {
    if doc.sections.is_empty() || doc.stats().typed > 0 {
        return false;
    }
    let has_main = doc.index_of("Main").is_some();
    let has_layout_keys = doc.sections.iter().any(|section| {
        let props = section.props();
        [
            "Left",
            "Top",
            "Width",
            "Height",
            "Heigh",
            "Pos",
            "Size",
            "LayOut_Type",
            "$Text",
            "$PrefixText",
        ]
        .iter()
        .any(|key| props.contains(key))
    });
    has_main && has_layout_keys
}

/// Parses all entries in `archive` and keeps typed layouts (`typed > 0`) plus
/// untyped `[Main]` layouts accepted by [`is_untyped_layout`].
pub fn load_all_layouts_from_pak(archive: &PakArchive) -> Vec<LayoutDoc> {
    let mut layouts = Vec::new();
    for entry in archive.entries() {
        let Ok(bytes) = archive.read_entry(entry) else {
            tracing::warn!(
                hash = format_args!("0x{:08X}", entry.hash),
                "không giải nén được entry ui.pak"
            );
            continue;
        };
        let doc = parse_layout(&bytes, entry.hash);
        if doc.stats().typed > 0 || is_untyped_layout(&doc) {
            layouts.push(doc);
        }
    }
    layouts
}

/// Tổng hợp thống kê của nhiều layout (dùng cho test/đối soát dữ liệu thật).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LayoutSetStats {
    /// Số layout.
    pub layouts: usize,
    /// Tổng số section.
    pub sections: usize,
    /// Tổng số section khai báo `._WndType`.
    pub typed: usize,
    /// Tổng số section có `._prototype`.
    pub prototypes: usize,
    /// Tổng số section nối được cha.
    pub linked_parents: usize,
    /// Tổng số section được suy ra cha là `[Main]`.
    pub implicit_parents: usize,
    /// Tổng số cảnh báo.
    pub warnings: usize,
    /// Số cảnh báo nghiêm trọng.
    pub severe_warnings: usize,
    /// Độ sâu cây lớn nhất.
    pub max_depth: usize,
}

/// Tính thống kê tổng hợp cho một tập layout.
pub fn summarize(layouts: &[LayoutDoc]) -> LayoutSetStats {
    let mut out = LayoutSetStats {
        layouts: layouts.len(),
        ..LayoutSetStats::default()
    };
    for doc in layouts {
        let stats = doc.stats();
        out.sections += stats.sections;
        out.typed += stats.typed;
        out.prototypes += stats.prototypes;
        out.linked_parents += stats.linked_parents;
        out.implicit_parents += stats.implicit_parents;
        out.warnings += doc.warnings.len();
        out.severe_warnings += doc.warnings.iter().filter(|w| w.is_severe()).count();
        out.max_depth = out.max_depth.max(stats.max_depth);
    }
    out
}
