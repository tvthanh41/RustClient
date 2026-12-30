//! Dựng **draw list** thuần CPU từ cây widget.
//!
//! Draw list là dữ liệu thuần (không GPU, không decode ảnh) nên kiểm thử được 100%
//! không cần adapter WGPU. Renderer ([`super::renderer::UiRenderer`]) chỉ việc:
//! 1. đổi [`SpriteKey`] thành UV trong atlas sprite,
//! 2. đổi [`UiTextCmd`] thành vertex glyph,
//! 3. phát `draw` theo đúng thứ tự và cắt theo `scissor`.
//!
//! ## Thứ tự vẽ
//! Duyệt **xuôi** theo thứ tự khai báo (cha trước, con sau; anh em trước sau đúng
//! thứ tự file) — widget khai báo sau nằm trên. Đây là nghịch đảo của `hit_test`
//! (duyệt ngược), đúng quy ước z-order của Task-10-02 (U1 — vẫn là suy luận).
//!
//! ## Nguồn dữ liệu cho từng lớp
//! | Lớp | Vẽ gì |
//! | :--- | :--- |
//! | `WndImage`, `WndImageBg`, `WndImageEffect`, `WndMovingImage`, `Jigsaw*` | quad sprite (`Image` + `Frame`) |
//! | `WndWindow` | quad sprite nếu có `Image` (một số cửa sổ vẽ nền trực tiếp) |
//! | `WndButton`, `WndLabeledBtn/Button`, `WndPureTextBtn`, `WndHelpButton` | quad sprite + nhãn chữ (`$Label`/`$Text`) |
//! | `WndText`, `WndRichText`, `WndPrefixText`, `WndEdit` | text command (`$Text`; `$PrefixText` prepended only for `WndPrefixText`) |
//! | `WndObjectBox` | quad nền theo `BorderColor` (nếu có) |
//! | còn lại | không vẽ trực tiếp |

use std::sync::Arc;

use jx2_text::{HAlign, InlinePicMetrics, LayoutOptions, TextMeasurer, VAlign, WrapMode};
use jx2_vfs::hash_bytes;

use crate::geometry::RectI;
use crate::render::inline_pics::InlinePicAtlas;
use crate::tree::{UiTree, WidgetFlags, WidgetId};
use crate::widgets::edit::TextMetrics;
use crate::widgets::image::{self, moving_image_spec};
use crate::widgets::registry::is_sprite_class;

mod emit;
mod overlays;

pub use overlays::{
    append_edit_overlay, append_list_rows, append_matrix_cells, append_open_popups,
    append_scroll_thumb, append_solid_box, append_tooltip,
};

use emit::emit_widget;

/// Khoá một khung sprite: mã băm đường dẫn + chỉ số khung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SpriteKey {
    /// Mã băm đường dẫn tài nguyên (`g_FileNameHash` của byte GBK gốc).
    pub hash: u32,
    /// Chỉ số khung trong file `.spr`.
    pub frame: u16,
}

impl SpriteKey {
    /// Khoá "pixel trắng" 1×1 dùng cho quad đặc (caret, nền vùng chọn, viền…).
    ///
    /// Atlas luôn đóng gói sẵn một pixel trắng dưới khoá này (xem
    /// [`crate::render::atlas::UiSpriteAtlas::new`]) nên mọi quad đặc đều đi chung
    /// một texture với sprite — không cần pipeline thứ hai.
    pub const SOLID: Self = Self { hash: 0, frame: 0 };

    /// Tạo khoá.
    pub const fn new(hash: u32, frame: u16) -> Self {
        Self { hash, frame }
    }

    /// Tạo khoá từ byte đường dẫn và chỉ số khung.
    pub fn from_path_bytes(path: &[u8], frame: u16) -> Self {
        Self {
            hash: hash_bytes(path),
            frame,
        }
    }

    /// Tạo khoá từ chuỗi đường dẫn (UTF-8) — dùng cho test; dữ liệu thật phải dùng
    /// byte GBK gốc qua [`SpriteKey::from_path_bytes`].
    pub fn from_path(path: &str, frame: u16) -> Self {
        Self::from_path_bytes(path.as_bytes(), frame)
    }
}

/// Một quad sprite cần vẽ.
#[derive(Debug, Clone, PartialEq)]
pub struct UiQuad {
    /// Widget nguồn.
    pub widget: WidgetId,
    /// Khung sprite.
    pub key: SpriteKey,
    /// Đích trên màn hình (pixel).
    pub dst: RectI,
    /// Màu nhân (RGBA); trắng đục = giữ nguyên ảnh gốc.
    pub tint: [u8; 4],
    /// Vùng cắt hiệu lực.
    pub scissor: RectI,
    /// `Strentch=1` — kéo giãn sprite theo `dst` (nếu `false`, dùng kích thước gốc
    /// của khung và canh theo `dst`).
    pub stretch: bool,
    /// Vùng nguồn con trong sprite (`Segment` của `Jigsaw2`).
    ///
    /// `None` = dùng toàn bộ khung. Khi có, renderer co UV theo tỉ lệ vùng này.
    pub src: Option<RectI>,
}

/// Một lệnh vẽ chữ.
#[derive(Debug, Clone, PartialEq)]
pub struct UiTextCmd {
    /// Widget nguồn.
    pub widget: WidgetId,
    /// Nội dung hiển thị (đã giải mã TCVN3/GBK).
    pub text: Arc<str>,
    /// Cỡ font (chiều cao ô, 12/13/14/15/16).
    pub font: u16,
    /// Màu chữ RGB.
    pub color: [u8; 3],
    /// Màu viền (nếu có).
    pub border: Option<[u8; 3]>,
    /// Khung chứa.
    pub rect: RectI,
    /// Căn ngang: 0=trái, 1=giữa, 2=phải.
    pub h_align: u8,
    /// Căn dọc: 0=trên, 1=giữa, 2=dưới.
    pub v_align: u8,
    /// Cho phép nhiều dòng.
    pub multiline: bool,
    /// Khoảng cách dòng thêm (px).
    pub row_space: i32,
    /// Vùng cắt hiệu lực.
    pub scissor: RectI,
}

/// A clockwise 12-o'clock radial cooldown clock-sweep primitive (`KRUShadowClock`).
#[derive(Debug, Clone, PartialEq)]
pub struct UiCooldownSweep {
    /// Owning widget.
    pub widget: WidgetId,
    /// Destination rectangle in screen pixels.
    pub dst: RectI,
    /// Elapsed cooldown progress in `[0.0, 1.0)` (0 = full dark, 1 = clear).
    pub progress: f32,
    /// Multiplicative RGBA tint (legacy `0x80000000` = `[0, 0, 0, 128]`).
    pub tint: [u8; 4],
    /// Effective scissor rectangle.
    pub scissor: RectI,
}

/// Computes the `D3DPT_TRIANGLEFAN` vertices for a clockwise 12-o'clock radial
/// cooldown sweep matching `represent3.dll 0x10024040..0x100246ee`.
pub fn cooldown_sweep_fan_points(dst: RectI, progress: f32) -> Vec<[f32; 2]> {
    if !progress.is_finite() || progress >= 1.0 || dst.is_empty() {
        return Vec::new();
    }
    let p = progress.max(0.0);
    let x1 = dst.x as f32;
    let y1 = dst.y as f32;
    let x2 = (dst.x + dst.width) as f32;
    let y2 = (dst.y + dst.height) as f32;
    let cx = (x1 + x2) * 0.5;
    let cy = (y1 + y2) * 0.5;

    let pts = [[cx, cy], [cx, y1], [x1, y1], [x1, y2], [x2, y2], [x2, y1]];
    let mid = [[cx, y1], [x2, cy], [cx, y2], [x1, cy]];

    let n_base = ((5.5_f32 - 4.0 * p).ceil() as usize).clamp(2, 6);
    let edge_idx = ((4.0 * p + 0.5) as i32) % 4;
    let theta = p * std::f32::consts::TAU;
    let half_w = (x2 - x1) * 0.5;
    let half_h = (y2 - y1) * 0.5;

    let raw_sweep = match edge_idx {
        0 => [mid[0][0] + theta.tan() * half_h, mid[0][1]],
        1 => [
            mid[1][0],
            mid[1][1] - (std::f32::consts::FRAC_PI_2 - theta).tan() * half_w,
        ],
        2 => [mid[2][0] - theta.tan() * half_h, mid[2][1]],
        _ => [
            mid[3][0],
            mid[3][1] + (std::f32::consts::FRAC_PI_2 - theta).tan() * half_w,
        ],
    };
    let sweep_pt = [raw_sweep[0].clamp(x1, x2), raw_sweep[1].clamp(y1, y2)];

    let mut fan = Vec::with_capacity(n_base + 1);
    fan.extend_from_slice(&pts[..n_base]);
    fan.push(sweep_pt);
    fan
}

/// Identifier for an externally rendered texture bound into [`super::renderer::UiRenderer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExternalTextureId(pub u32);

/// Reserved external texture slot for the F3 3D character paperdoll preview.
pub const F3_PAPERDOLL_TEXTURE_ID: ExternalTextureId = ExternalTextureId(1);
/// Reserved external texture slot for F3 Tab 2 `TabPage_2_PetView` 3D pet preview.
pub const F3_PET_VIEW_TEXTURE_ID: ExternalTextureId = ExternalTextureId(2);
/// Reserved external texture slot for `KUiIbPreview` (`0xe497f5d8`) 3D try-on.
// TODO(FEAT-15-46-03): bound by KUiIbPreview in host/ib_shop.rs and main.rs.
pub const IB_PREVIEW_TEXTURE_ID: ExternalTextureId = ExternalTextureId(3);
/// Base ID for dynamic `WndModel`/`WndModelDice`/`WndEffect` external view slots.
// TODO(FEAT-15-46-03): allocated per active generic 3D widget in host.rs and main.rs.
pub const DYNAMIC_VIEW_TEXTURE_ID_BASE: u32 = 16;

/// Một mục trong draw list, giữ đúng thứ tự vẽ.
#[derive(Debug, Clone, PartialEq)]
pub enum DrawItem {
    /// Quad sprite.
    Quad(UiQuad),
    /// Lệnh chữ.
    Text(UiTextCmd),
    /// Quad sampling an externally rendered GPU texture bound in [`super::renderer::UiRenderer`].
    ExternalQuad {
        widget: WidgetId,
        texture: ExternalTextureId,
        dst: RectI,
        uv: [f32; 4],
        tint: [u8; 4],
        scissor: RectI,
    },
    /// Clockwise 12-o'clock radial cooldown sweep.
    CooldownSweep(UiCooldownSweep),
}

impl DrawItem {
    /// Returns the owning widget ID for this draw item.
    #[must_use]
    pub const fn widget(&self) -> WidgetId {
        match self {
            DrawItem::Quad(quad) => quad.widget,
            DrawItem::Text(text) => text.widget,
            DrawItem::ExternalQuad { widget, .. } => *widget,
            DrawItem::CooldownSweep(sweep) => sweep.widget,
        }
    }
}

/// Thống kê một lượt dựng draw list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DrawStats {
    /// Số quad sprite.
    pub quads: usize,
    /// Số lệnh chữ.
    pub texts: usize,
    /// Số widget bị bỏ vì ẩn/giữ chỗ.
    pub skipped_hidden: usize,
    /// Số widget bị bỏ vì vùng cắt rỗng.
    pub skipped_clipped: usize,
    /// Số widget bị bỏ vì không có gì để vẽ.
    pub skipped_empty: usize,
    /// Số widget đã duyệt.
    pub visited: usize,
}

/// Danh sách vẽ của một màn hình.
#[derive(Debug, Clone, Default)]
pub struct DrawList {
    /// Các mục theo thứ tự vẽ.
    pub items: Vec<DrawItem>,
    /// Thống kê.
    pub stats: DrawStats,
}

impl DrawList {
    /// Số mục.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Không có mục nào.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Duyệt các quad sprite (bỏ qua chữ).
    pub fn quads(&self) -> impl Iterator<Item = &UiQuad> {
        self.items.iter().filter_map(|item| match item {
            DrawItem::Quad(quad) => Some(quad),
            DrawItem::Text(_) | DrawItem::ExternalQuad { .. } | DrawItem::CooldownSweep(_) => None,
        })
    }

    /// Duyệt các lệnh chữ.
    pub fn texts(&self) -> impl Iterator<Item = &UiTextCmd> {
        self.items.iter().filter_map(|item| match item {
            DrawItem::Text(text) => Some(text),
            DrawItem::Quad(_) | DrawItem::ExternalQuad { .. } | DrawItem::CooldownSweep(_) => None,
        })
    }

    /// Iterates over cooldown sweep items.
    pub fn cooldown_sweeps(&self) -> impl Iterator<Item = &UiCooldownSweep> {
        self.items.iter().filter_map(|item| match item {
            DrawItem::CooldownSweep(sweep) => Some(sweep),
            DrawItem::Quad(_) | DrawItem::Text(_) | DrawItem::ExternalQuad { .. } => None,
        })
    }

    /// Tập khoá sprite cần nạp (không trùng).
    pub fn sprite_keys(&self) -> Vec<SpriteKey> {
        let mut keys: Vec<SpriteKey> = self.quads().map(|quad| quad.key).collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// Nối một draw list khác vào **sau** (giữ nguyên thứ tự z-order) và cộng dồn
    /// thống kê. Dùng cho shell đa màn hình: vẽ từ đáy lên đỉnh.
    pub fn extend(&mut self, other: DrawList) {
        self.items.extend(other.items);
        let a = &mut self.stats;
        let b = other.stats;
        a.quads += b.quads;
        a.texts += b.texts;
        a.skipped_hidden += b.skipped_hidden;
        a.skipped_clipped += b.skipped_clipped;
        a.skipped_empty += b.skipped_empty;
        a.visited += b.visited;
    }
}

pub(crate) struct TextMetricsMeasurer<'a> {
    metrics: &'a dyn TextMetrics,
    font: u16,
}

impl<'a> TextMetricsMeasurer<'a> {
    pub(crate) fn new(metrics: &'a dyn TextMetrics, font: u16) -> Self {
        Self { metrics, font }
    }
}

impl TextMeasurer for TextMetricsMeasurer<'_> {
    fn advance(&self, code: u32) -> f32 {
        let Some(ch) = char::from_u32(code) else {
            return 0.0;
        };
        let mut buffer = [0; 4];
        self.metrics
            .advance(ch.encode_utf8(&mut buffer), self.font)
            .max(0) as f32
    }

    fn line_height(&self) -> f32 {
        f32::from(self.font.max(1))
    }

    fn glyph_present(&self, _code: u32) -> bool {
        true
    }
}

pub(crate) fn rich_text_layout_options(
    bounds: RectI,
    h_align: u8,
    multiline: bool,
    row_space: i32,
) -> LayoutOptions {
    LayoutOptions {
        max_width: (multiline || bounds.width > 0).then(|| bounds.width.max(1) as f32),
        word_wrap: multiline,
        h_align: match h_align {
            1 => HAlign::Center,
            2 => HAlign::Right,
            _ => HAlign::Left,
        },
        v_align: VAlign::Top,
        box_height: Some(bounds.height.max(0) as f32),
        row_space: row_space as f32,
        ellipsis: true,
        wrap_mode: WrapMode::Pixels,
        ..LayoutOptions::default()
    }
}

pub(crate) fn rich_text_vertical_offset(bounds: RectI, v_align: u8, layout_height: f32) -> f32 {
    let spare_height = (bounds.height as f32 - layout_height).max(0.0);
    match v_align {
        1 => spare_height / 2.0,
        2 => spare_height,
        _ => 0.0,
    }
}

type InlinePicDrawCtx<'a> = (
    &'a InlinePicAtlas,
    &'a dyn InlinePicMetrics,
    &'a dyn TextMetrics,
);

/// Dựng draw list cho toàn bộ cây tại thời điểm `elapsed_ms` (dùng cho ảnh động).
pub fn build_draw_list_at(tree: &UiTree, elapsed_ms: u32) -> DrawList {
    build_draw_list_inner(tree, elapsed_ms, None)
}

/// Uses the supplied atlas and picture metrics for rich-text sprite quads.
pub fn build_draw_list_with_inline_pics(
    tree: &UiTree,
    elapsed_ms: u32,
    metrics: &dyn TextMetrics,
    inline_pics: Option<(&InlinePicAtlas, &dyn InlinePicMetrics)>,
) -> DrawList {
    build_draw_list_inner(
        tree,
        elapsed_ms,
        inline_pics.map(|(atlas, sizes)| (atlas, sizes, metrics)),
    )
}

fn build_draw_list_inner(
    tree: &UiTree,
    elapsed_ms: u32,
    inline_pics: Option<InlinePicDrawCtx<'_>>,
) -> DrawList {
    let mut list = DrawList::default();
    for root in tree.roots() {
        visit(tree, *root, &mut list, 0, elapsed_ms, inline_pics);
    }
    list
}

/// Dựng draw list ở thời điểm 0 (khung hình đầu của ảnh động).
pub fn build_draw_list(tree: &UiTree) -> DrawList {
    build_draw_list_at(tree, 0)
}

/// Kiểm tra một widget có bị bỏ qua không vẽ do cờ `DummyWnd` hay không.
///
/// BẤT BIẾN: Root `[Main]` không bao giờ bị bỏ qua (layout F3 `0x3C652479` khai báo
/// `DummyWnd=1` trên `[Main]` để báo hiệu cửa sổ gắn cố định không trôi nổi, nhưng
/// ảnh nền và toàn bộ con của nó vẫn phải được vẽ đầy đủ).
fn is_dummy_skipped(tree: &UiTree, id: WidgetId) -> bool {
    let Some(w) = tree.widget(id) else {
        return false;
    };
    if !w.flags.contains(WidgetFlags::DUMMY) {
        return false;
    }
    w.parent.is_some()
}

/// Thu **mọi** khung sprite mà cây có thể cần vẽ, gồm mọi trạng thái nút.
///
/// Dùng để nạp sẵn atlas: khi người dùng hover/bấm, `frame_for_state` đổi sang
/// `Over`/`Down`/`DisableFrame`; nếu chỉ nạp khung hiện tại thì atlas sẽ thiếu.
pub fn collect_sprite_keys(tree: &UiTree) -> Vec<SpriteKey> {
    let mut keys = Vec::new();
    for widget in tree.arena().iter() {
        if widget.flags.contains(WidgetFlags::HIDDEN) || is_dummy_skipped(tree, widget.id) {
            continue;
        }
        if !is_sprite_class(&widget.class) {
            continue;
        }

        // Ảnh động: nạp toàn bộ khung `_ImageNN`.
        if let Some(spec) = moving_image_spec(widget) {
            keys.extend(spec.frames.iter().copied());
        }

        let Some(path) = widget.image_path() else {
            continue;
        };
        if path.is_empty() {
            continue;
        }
        keys.push(SpriteKey::from_path_bytes(path, 0));
        for key in [
            "Frame",
            "Value",
            "Up",
            "Down",
            "Over",
            "OverFrame",
            "DisableFrame",
        ] {
            if let Some(frame) = widget.props.get_i32(key) {
                if frame >= 0 {
                    keys.push(SpriteKey::from_path_bytes(path, image::clamp_frame(frame)));
                }
            }
        }
    }
    keys.sort_unstable();
    keys.dedup();
    keys
}

fn visit(
    tree: &UiTree,
    id: WidgetId,
    list: &mut DrawList,
    depth: usize,
    elapsed_ms: u32,
    inline_pics: Option<InlinePicDrawCtx<'_>>,
) {
    if depth > 128 {
        return;
    }
    list.stats.visited += 1;
    let Some(widget) = tree.widget(id) else {
        return;
    };

    if widget.flags.contains(WidgetFlags::HIDDEN) {
        list.stats.skipped_hidden += 1;
        return;
    }
    if widget.clip.is_empty() {
        list.stats.skipped_clipped += 1;
        return;
    }
    // Widget `Width=0 / Height=0` **không** bị loại: `KWndImage::Init` tự lấy kích
    // thước gốc của `.spr` khi một trục bằng 0 (64 widget thật trong `ui.pak`), và
    // renderer dùng `entry.width/height` cho sprite không co giãn.

    let before = list.items.len();
    emit_widget(
        tree,
        id,
        &mut list.items,
        &mut list.stats,
        elapsed_ms,
        inline_pics,
    );
    let emitted = list.items.len() > before;

    if !emitted {
        list.stats.skipped_empty += 1;
    }

    let mut child = widget.first_child;
    while let Some(child_id) = child {
        visit(tree, child_id, list, depth + 1, elapsed_ms, inline_pics);
        child = tree.widget(child_id).and_then(|w| w.next_sibling);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::WndClass;
    use crate::widgets::registry::is_button_class;

    #[test]
    fn sprite_key_hashes_raw_bytes() {
        let key = SpriteKey::from_path_bytes(b"\\UImage\\abc\\x.spr", 3);
        assert_eq!(key.frame, 3);
        assert_eq!(key.hash, hash_bytes(b"\\UImage\\abc\\x.spr"));
    }

    #[test]
    fn sprite_class_matrix_comes_from_registry() {
        assert!(is_sprite_class(&WndClass::WndImage));
        assert!(is_sprite_class(&WndClass::WndButton));
        assert!(!is_sprite_class(&WndClass::WndText));
        assert!(!is_sprite_class(&WndClass::WndScrollPanel));
    }

    #[test]
    fn button_classes_are_recognised() {
        assert!(is_button_class(&WndClass::WndLabeledButton));
        assert!(!is_button_class(&WndClass::WndImage));
    }
}
