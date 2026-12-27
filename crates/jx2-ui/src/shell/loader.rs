//! Bộ nạp màn hình (`LayoutLoader`): tra layout theo **hash**, kèm bảng **bí danh**
//! (tên → hash) do shell/tầng game đăng ký.
//!
//! Lưu ý dữ liệu: PAK **không lưu tên tệp** (chỉ hash), nên không thể tra layout theo
//! tên file nếu không có bảng bí danh. `Script=Open("help", …)` vì vậy cần bảng này
//! (xem `RE-FINDINGS.md` — 58/64 lệnh script là `OpenScreen`).

use std::collections::HashMap;

use crate::layout::{parse_layout, LayoutDoc, LayoutSetStats};
use crate::UiError;
use jx2_vfs::PakArchive;

/// Chỉ mục layout của `ui.pak` + bí danh tên.
#[derive(Debug, Default)]
pub struct LayoutLoader {
    layouts: Vec<LayoutDoc>,
    by_hash: HashMap<u32, usize>,
    aliases: HashMap<String, u32>,
    skipped: usize,
    pub(crate) exact_width_overrides: bool,
}

impl LayoutLoader {
    /// Load explicitly selected layouts from archives ordered highest priority first.
    pub fn from_archive_hashes<'a>(
        hashes: &[u32],
        archives: impl IntoIterator<Item = &'a PakArchive>,
    ) -> Result<Self, UiError> {
        let archives: Vec<_> = archives.into_iter().collect();
        let mut layouts = Vec::with_capacity(hashes.len());
        for &hash in hashes {
            let archive = archives
                .iter()
                .find(|archive| archive.contains_hash(hash))
                .ok_or(UiError::EntryNotFound { hash })?;
            let doc = crate::layout::load_layout_from_pak(archive, hash)?;
            if doc.sections.is_empty() {
                return Err(UiError::EmptyLayout { hash });
            }
            layouts.push(doc);
        }
        Ok(Self {
            exact_width_overrides: true,
            ..Self::from_docs(layouts)
        })
    }

    /// Loads typed layouts (`typed > 0`) and untyped `[Main]` layouts matching
    /// [`crate::layout::is_untyped_layout`] from `ui.pak`.
    pub fn from_pak(pak: &PakArchive) -> Self {
        Self::from_pak_filtered(pak, false)
    }

    /// Loads all INI layout entries from `pak`, including untyped (`typed == 0`) layouts
    /// whose section list is non-empty.
    pub fn from_pak_with_untyped(pak: &PakArchive) -> Self {
        Self::from_pak_filtered(pak, true)
    }

    fn from_pak_filtered(pak: &PakArchive, include_untyped: bool) -> Self {
        let mut loader = Self::default();
        for entry in pak.entries() {
            let Ok(bytes) = pak.read_entry(entry) else {
                loader.skipped += 1;
                continue;
            };
            let doc = parse_layout(&bytes, entry.hash);
            let keep = doc.stats().typed > 0
                || if include_untyped {
                    !doc.sections.is_empty()
                } else {
                    crate::layout::is_untyped_layout(&doc)
                };
            if !keep {
                loader.skipped += 1;
                continue;
            }
            loader.by_hash.insert(doc.hash, loader.layouts.len());
            loader.layouts.push(doc);
        }
        loader
    }

    /// Nạp từ danh sách đã parse sẵn (dùng trong test).
    pub fn from_docs(layouts: Vec<LayoutDoc>) -> Self {
        let mut loader = Self {
            layouts,
            ..Self::default()
        };
        for (index, doc) in loader.layouts.iter().enumerate() {
            loader.by_hash.insert(doc.hash, index);
        }
        loader
    }

    /// Enables exact-width (`_1024`/`_1280`/`_1920`) and `_01..03` section overrides on `UiTree` build.
    pub fn set_exact_width_overrides(&mut self, enabled: bool) {
        self.exact_width_overrides = enabled;
    }

    /// Số layout.
    pub fn len(&self) -> usize {
        self.layouts.len()
    }

    /// Không có layout.
    pub fn is_empty(&self) -> bool {
        self.layouts.is_empty()
    }

    /// Số entry bị bỏ (không giải nén được / không có widget nào).
    pub fn skipped(&self) -> usize {
        self.skipped
    }

    /// Thống kê tổng hợp.
    pub fn stats(&self) -> LayoutSetStats {
        self.layouts
            .iter()
            .fold(LayoutSetStats::default(), |mut acc, doc| {
                let stats = doc.stats();
                acc.layouts += 1;
                acc.sections += stats.sections;
                acc.typed += stats.typed;
                acc.prototypes += stats.prototypes;
                acc.linked_parents += stats.linked_parents;
                acc.implicit_parents += stats.implicit_parents;
                acc.warnings += doc.warnings.len();
                acc
            })
    }

    /// Tìm theo hash.
    pub fn by_hash(&self, hash: u32) -> Option<&LayoutDoc> {
        self.by_hash.get(&hash).map(|index| &self.layouts[*index])
    }

    /// Đăng ký bí danh `tên → hash` (ví dụ `"help"`).
    pub fn register_alias(&mut self, name: impl Into<String>, hash: u32) {
        self.aliases.insert(name.into().to_ascii_lowercase(), hash);
    }

    /// Tìm theo bí danh.
    pub fn by_alias(&self, name: &str) -> Option<&LayoutDoc> {
        let hash = *self.aliases.get(&name.to_ascii_lowercase())?;
        self.by_hash(hash)
    }

    /// Tìm theo hash hoặc bí danh — dùng cho `UiAction::OpenScreen{name}`.
    pub fn find(&self, hash: Option<u32>, name: &str) -> Option<&LayoutDoc> {
        hash.and_then(|hash| self.by_hash(hash))
            .or_else(|| self.by_alias(name))
    }

    /// Toàn bộ layout.
    pub fn layouts(&self) -> &[LayoutDoc] {
        &self.layouts
    }

    /// Inserts or replaces a layout document by its hash.
    pub fn upsert(&mut self, doc: LayoutDoc) {
        if let Some(&idx) = self.by_hash.get(&doc.hash) {
            self.layouts[idx] = doc;
        } else {
            let idx = self.layouts.len();
            self.by_hash.insert(doc.hash, idx);
            self.layouts.push(doc);
        }
    }
}
