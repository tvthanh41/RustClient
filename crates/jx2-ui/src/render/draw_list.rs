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

use jx2_text::{
    layout_with_inline_pics, HAlign, InlinePicMetrics, LayoutOptions, SpanKind, TextMeasurer,
    VAlign, WrapMode, ELLIPSIS_TEXT,
};
use jx2_vfs::hash_bytes;

use crate::geometry::RectI;
use crate::layout::WndClass;
use crate::render::inline_pics::InlinePicAtlas;
use crate::tree::{UiTree, WidgetFlags, WidgetId, WidgetState};
use crate::widgets::button::button_spec;
use crate::widgets::edit::{EditOverlay, TextMetrics};
use crate::widgets::image::{self, image_spec, moving_frame_at, moving_image_spec, tint_of};
use crate::widgets::jigsaw::jigsaw_spec;
use crate::widgets::menus::tree_list_spec;
use crate::widgets::progress::{progress_spec, progress_state_from_props};
use crate::widgets::registry::{behavior_for, is_button_class, is_sprite_class, Behavior};
use crate::widgets::rich_text::rich_text_spec;
use crate::widgets::text::text_spec;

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

/// Thêm nền + viền các ô của `WndObjectMatrix`/`WndRoomMatrix`.
///
/// Ô có nền `HaveBgColor` vẽ quad đặc; viền vẽ 1 px mỗi cạnh bằng cùng pixel `SOLID`.
pub fn append_matrix_cells(
    list: &mut DrawList,
    widget: WidgetId,
    cells: &[crate::widgets::object_matrix::MatrixCell],
    background: Option<[u8; 3]>,
    border: [u8; 4],
    scissor: RectI,
) {
    for cell in cells {
        if let Some(color) = background {
            list.items.push(DrawItem::Quad(UiQuad {
                widget,
                key: SpriteKey::SOLID,
                dst: cell.rect,
                tint: [color[0], color[1], color[2], 255],
                scissor,
                stretch: true,
                src: None,
            }));
            list.stats.quads += 1;
        }
        let edges = [
            RectI::new(cell.rect.x, cell.rect.y, cell.rect.width, 1),
            RectI::new(
                cell.rect.x,
                cell.rect.y + cell.rect.height - 1,
                cell.rect.width,
                1,
            ),
            RectI::new(cell.rect.x, cell.rect.y, 1, cell.rect.height),
            RectI::new(
                cell.rect.x + cell.rect.width - 1,
                cell.rect.y,
                1,
                cell.rect.height,
            ),
        ];
        for edge in edges {
            list.items.push(DrawItem::Quad(UiQuad {
                widget,
                key: SpriteKey::SOLID,
                dst: edge,
                tint: border,
                scissor,
                stretch: true,
                src: None,
            }));
            list.stats.quads += 1;
        }
    }
}

/// Thêm thumb của thanh cuộn (quad đặc) vào draw list.
///
/// `range` là `(begin, end)` **tương đối so với gốc `rect`** — vì `SlideBegin/SlideEnd`
/// trong dữ liệu là toạ độ trong phạm vi widget thanh cuộn (`0..height`), không phải
/// toạ độ màn hình.
pub fn append_scroll_thumb(
    list: &mut DrawList,
    widget: WidgetId,
    rect: RectI,
    axis: crate::widgets::scroll::ScrollAxis,
    range: (i32, i32),
    color: [u8; 4],
    scissor: RectI,
) {
    let (begin, end) = (range.0.min(range.1), range.0.max(range.1));
    let length = (end - begin).max(1);
    let dst = match axis {
        crate::widgets::scroll::ScrollAxis::Vertical => {
            RectI::new(rect.x, rect.y + begin, rect.width.max(1), length)
        }
        crate::widgets::scroll::ScrollAxis::Horizontal => {
            RectI::new(rect.x + begin, rect.y, length, rect.height.max(1))
        }
    };
    list.items.push(DrawItem::Quad(UiQuad {
        widget,
        key: SpriteKey::SOLID,
        dst,
        tint: color,
        scissor,
        stretch: true,
        src: None,
    }));
    list.stats.quads += 1;
}

/// Thêm các dòng danh sách (nền chọn + chữ) vào draw list.
pub fn append_list_rows(
    list: &mut DrawList,
    widget: WidgetId,
    rows: &[crate::widgets::list::ListRow],
    font: u16,
    h_align: u8,
    v_align: u8,
    scissor: RectI,
) {
    append_list_rows_into(
        &mut list.items,
        &mut list.stats,
        widget,
        rows,
        font,
        h_align,
        v_align,
        scissor,
    );
}

#[allow(clippy::too_many_arguments)]
fn append_list_rows_into(
    items: &mut Vec<DrawItem>,
    stats: &mut DrawStats,
    widget: WidgetId,
    rows: &[crate::widgets::list::ListRow],
    font: u16,
    h_align: u8,
    v_align: u8,
    scissor: RectI,
) {
    for row in rows {
        if let Some(background) = row.background {
            items.push(DrawItem::Quad(UiQuad {
                widget,
                key: SpriteKey::SOLID,
                dst: row.rect,
                tint: [background[0], background[1], background[2], 200],
                scissor,
                stretch: true,
                src: None,
            }));
            stats.quads += 1;
        }
        items.push(DrawItem::Text(UiTextCmd {
            widget,
            text: std::sync::Arc::from(row.text.as_str()),
            font,
            color: row.color,
            border: row.border,
            rect: row.rect,
            h_align,
            v_align,
            multiline: false,
            row_space: 0,
            scissor,
        }));
        stats.texts += 1;
    }
}

/// Thêm lớp phủ của ô nhập (nền vùng chọn + caret) vào cuối draw list.
///
/// Dùng pixel trắng [`SpriteKey::SOLID`] nên đi chung atlas với sprite — không cần
/// pipeline riêng cho hình chữ nhật đặc.
pub fn append_edit_overlay(list: &mut DrawList, widget: WidgetId, overlay: &EditOverlay) {
    let rect = overlay.rect;
    // Nền vùng chọn (nếu có chọn khối).
    if let Some((x0, x1)) = overlay.selection {
        let left = x0.min(x1);
        let width = (x1 - x0).abs().max(1);
        list.items.push(DrawItem::Quad(UiQuad {
            widget,
            key: SpriteKey::SOLID,
            dst: RectI::new(left, rect.y + 2, width, (rect.height - 4).max(1)),
            tint: overlay.selection_color,
            scissor: overlay.scissor,
            stretch: true,
            src: None,
        }));
        list.stats.quads += 1;
    }
    // Caret 1 px.
    if overlay.caret_visible {
        list.items.push(DrawItem::Quad(UiQuad {
            widget,
            key: SpriteKey::SOLID,
            dst: RectI::new(overlay.caret_x, rect.y + 2, 1, (rect.height - 4).max(1)),
            tint: overlay.caret_color,
            scissor: overlay.scissor,
            stretch: true,
            src: None,
        }));
        list.stats.quads += 1;
    }
    // Active IME preedit text + 1 px underline.
    if let Some(pre) = &overlay.preedit {
        let width = pre.width.max(1);
        list.items.push(DrawItem::Text(UiTextCmd {
            widget,
            text: Arc::from(pre.text.as_str()),
            font: pre.font,
            color: [pre.color[0], pre.color[1], pre.color[2]],
            border: None,
            rect: RectI::new(pre.x, rect.y, width, rect.height),
            h_align: 0,
            v_align: 0,
            multiline: false,
            row_space: 0,
            scissor: overlay.scissor,
        }));
        list.stats.texts += 1;

        let underline_y = rect.y + (rect.height - 2).max(0);
        list.items.push(DrawItem::Quad(UiQuad {
            widget,
            key: SpriteKey::SOLID,
            dst: RectI::new(pre.x, underline_y, width, 1),
            tint: pre.color,
            scissor: overlay.scissor,
            stretch: true,
            src: None,
        }));
        list.stats.quads += 1;
    }
}

/// Vẽ một hộp chữ nhật đặc 1 px viền quanh `rect` (nền + viền) — dùng cho tooltip.
///
/// Đi chung atlas sprite qua [`SpriteKey::SOLID`] nên không cần pipeline riêng.
pub fn append_solid_box(
    list: &mut DrawList,
    widget: WidgetId,
    rect: RectI,
    background: [u8; 4],
    border: [u8; 4],
    scissor: RectI,
) {
    append_solid_box_into(
        &mut list.items,
        &mut list.stats,
        widget,
        rect,
        background,
        border,
        scissor,
    );
}

fn append_solid_box_into(
    items: &mut Vec<DrawItem>,
    stats: &mut DrawStats,
    widget: WidgetId,
    rect: RectI,
    background: [u8; 4],
    border: [u8; 4],
    scissor: RectI,
) {
    if rect.is_empty() {
        return;
    }
    let mut push = |dst: RectI, tint: [u8; 4]| {
        items.push(DrawItem::Quad(UiQuad {
            widget,
            key: SpriteKey::SOLID,
            dst,
            tint,
            scissor,
            stretch: true,
            src: None,
        }));
        stats.quads += 1;
    };
    // Nền.
    push(rect, background);
    // Viền 1 px (4 cạnh) — vẽ sau nền nên nằm trên.
    push(RectI::new(rect.x, rect.y, rect.width, 1), border);
    push(
        RectI::new(rect.x, rect.y + rect.height - 1, rect.width, 1),
        border,
    );
    push(RectI::new(rect.x, rect.y, 1, rect.height), border);
    push(
        RectI::new(rect.x + rect.width - 1, rect.y, 1, rect.height),
        border,
    );
}

/// Thêm hộp tooltip (nền + viền + chữ) vào **cuối** draw list.
///
/// Trả `true` nếu đã thêm. Chữ được cắt trong hộp nên tooltip dài không tràn ra
/// ngoài khung.
pub fn append_tooltip(
    list: &mut DrawList,
    widget: WidgetId,
    rect: RectI,
    text: Arc<str>,
    font: u16,
    color: [u8; 3],
) -> bool {
    if rect.is_empty() || text.is_empty() {
        return false;
    }
    let plain = crate::widgets::tooltip::plain_tip_text(&text);
    if plain.trim().is_empty() {
        return false;
    }
    append_solid_box(
        list,
        widget,
        rect,
        [18, 20, 28, 235],
        [130, 140, 160, 255],
        rect,
    );
    list.items.push(DrawItem::Text(UiTextCmd {
        widget,
        text,
        font,
        color,
        border: None,
        rect: rect.deflate(
            crate::widgets::tooltip::TOOLTIP_PADDING_X,
            crate::widgets::tooltip::TOOLTIP_PADDING_Y,
            crate::widgets::tooltip::TOOLTIP_PADDING_X,
            crate::widgets::tooltip::TOOLTIP_PADDING_Y,
        ),
        h_align: 0,
        v_align: 0,
        multiline: true,
        row_space: crate::widgets::tooltip::TOOLTIP_ROW_SPACE,
        scissor: rect,
    }));
    list.stats.texts += 1;
    true
}

/// Emits open dropdown and popup-menu overlays clamped to `viewport` above tree/overlays.
/// See docs/evidence/kwnd-widget-framework-and-layout-parity.md (§3: KWndDropDownList 0x007880f0, KWndPopupButtonMenu 0x0075a4c0).
pub fn append_open_popups(tree: &UiTree, viewport: RectI, list: &mut DrawList) {
    for widget in tree.arena().iter() {
        let id = widget.id;
        // Intentionally ignore `widget.clip.is_empty()` so clipped/collapsed parents do not suppress open popups.
        if !tree.is_visible(id) {
            continue;
        }
        match widget.class {
            WndClass::WndDropDownList => {
                let Some(model) = tree.drop_down_list(id) else {
                    continue;
                };
                let popup = model.popup_rect_in(widget.absolute, viewport);
                let scissor = popup.intersect(&viewport);
                if popup.is_empty() || scissor.is_empty() {
                    continue;
                }
                append_solid_box_into(
                    &mut list.items,
                    &mut list.stats,
                    id,
                    popup,
                    model.spec.bg_color,
                    [130, 140, 160, 255],
                    scissor,
                );
                let row_h = model.spec.row_height.max(1);
                for (idx, item) in model.items.iter().enumerate() {
                    let row_rect =
                        RectI::new(popup.x, popup.y + (idx as i32) * row_h, popup.width, row_h);
                    let selected = model.selected == Some(idx);
                    if selected {
                        if let Some(bg) = model.spec.sel_bg {
                            list.items.push(DrawItem::Quad(UiQuad {
                                widget: id,
                                key: SpriteKey::SOLID,
                                dst: row_rect,
                                tint: [bg[0], bg[1], bg[2], 210],
                                scissor,
                                stretch: true,
                                src: None,
                            }));
                            list.stats.quads += 1;
                        }
                    }
                    list.items.push(DrawItem::Text(UiTextCmd {
                        widget: id,
                        text: Arc::from(item.as_str()),
                        font: model.spec.font,
                        color: if selected {
                            model.spec.sel_color
                        } else {
                            model.spec.color
                        },
                        border: model.spec.border,
                        rect: row_rect,
                        h_align: 0,
                        v_align: 1,
                        multiline: false,
                        row_space: 0,
                        scissor,
                    }));
                    list.stats.texts += 1;
                }
            }
            WndClass::WndPopupButtonMenu | WndClass::WndPopupButtonList => {
                let Some(model) = tree.popup_button_menu(id) else {
                    continue;
                };
                let menu_rect = model.menu_rect_in(widget.absolute, viewport);
                let scissor = menu_rect.intersect(&viewport);
                if menu_rect.is_empty() || scissor.is_empty() {
                    continue;
                }
                append_solid_box_into(
                    &mut list.items,
                    &mut list.stats,
                    id,
                    menu_rect,
                    model.spec.bg_color,
                    model.spec.border_color,
                    scissor,
                );
                let row_h = model.spec.item_height.max(1);
                for (idx, item) in model.items.iter().enumerate() {
                    let row_rect = RectI::new(
                        menu_rect.x,
                        menu_rect.y + (idx as i32) * row_h,
                        menu_rect.width,
                        row_h,
                    );
                    let color = if !item.enabled {
                        model.spec.disabled_color
                    } else if model.hovered == Some(idx) {
                        model.spec.hover_color
                    } else {
                        model.spec.color
                    };
                    list.items.push(DrawItem::Text(UiTextCmd {
                        widget: id,
                        text: Arc::from(item.label.as_str()),
                        font: model.spec.font,
                        color,
                        border: model.spec.text_border,
                        rect: row_rect,
                        h_align: 0,
                        v_align: 1,
                        multiline: false,
                        row_space: 0,
                        scissor,
                    }));
                    list.stats.texts += 1;
                }
            }
            _ => {}
        }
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

// Kingsoft half-width cells with `..` suffix of `TGetLimitLenEncodedString`; see docs/evidence/f5-route-sync-and-chat-sysmsg.md §2.
fn fit_label_text(text: Arc<str>, limit: usize) -> Arc<str> {
    let units = |c: char| if u32::from(c) < 0x2E80 { 1 } else { 2 };
    if text.contains('<') || text.chars().map(units).sum::<usize>() <= limit {
        return text;
    }
    let budget = limit.saturating_sub(ELLIPSIS_TEXT.len());
    let (mut used, mut fitted) = (0, String::new());
    for c in text.chars() {
        used += units(c);
        if used > budget {
            break;
        }
        fitted.push(c);
    }
    fitted.push_str(ELLIPSIS_TEXT);
    fitted.into()
}

fn emit_widget(
    tree: &UiTree,
    id: WidgetId,
    items: &mut Vec<DrawItem>,
    stats: &mut DrawStats,
    elapsed_ms: u32,
    inline_pics: Option<InlinePicDrawCtx<'_>>,
) {
    if is_dummy_skipped(tree, id) {
        stats.skipped_hidden += 1;
        return;
    }
    let Some(widget) = tree.widget(id) else {
        return;
    };
    let scissor = widget.clip;
    let behavior = behavior_for(&widget.class);

    // 1. Behavior::Progress (`WndProcess`, `WndProcessShadowMask`)
    if behavior == Behavior::Progress {
        if let Some(spec) = progress_spec(widget) {
            if !widget.absolute.is_empty() {
                let state = tree
                    .progress_state(id)
                    .cloned()
                    .unwrap_or_else(|| progress_state_from_props(widget));
                let ratio = state.ratio();
                let fill_w = ((widget.absolute.width as f32) * ratio).round() as i32;
                if fill_w > 0 {
                    let fill_rect = RectI::new(
                        widget.absolute.x,
                        widget.absolute.y,
                        fill_w,
                        widget.absolute.height,
                    );
                    let fill_scissor = scissor.intersect(&fill_rect);
                    if let Some(img) = spec.image {
                        items.push(DrawItem::Quad(UiQuad {
                            widget: id,
                            key: img.key,
                            dst: widget.absolute,
                            tint: img.tint,
                            scissor: fill_scissor,
                            stretch: img.stretch,
                            src: None,
                        }));
                        stats.quads += 1;
                    } else {
                        items.push(DrawItem::Quad(UiQuad {
                            widget: id,
                            key: SpriteKey::SOLID,
                            dst: fill_rect,
                            tint: state.color.unwrap_or(spec.color),
                            scissor: fill_scissor,
                            stretch: true,
                            src: None,
                        }));
                        stats.quads += 1;
                    }
                }
                if spec.shadow_mask && ratio < 1.0 {
                    let rem_w = (widget.absolute.width - fill_w).max(0);
                    if rem_w > 0 {
                        let rem_rect = RectI::new(
                            widget.absolute.x + fill_w,
                            widget.absolute.y,
                            rem_w,
                            widget.absolute.height,
                        );
                        items.push(DrawItem::Quad(UiQuad {
                            widget: id,
                            key: SpriteKey::SOLID,
                            dst: rem_rect,
                            tint: [0, 0, 0, 140],
                            scissor: scissor.intersect(&rem_rect),
                            stretch: true,
                            src: None,
                        }));
                        stats.quads += 1;
                    }
                }
                if spec.show_label {
                    if let Some(label) = state.label.as_deref().filter(|s| !s.trim().is_empty()) {
                        items.push(DrawItem::Text(UiTextCmd {
                            widget: id,
                            text: Arc::from(label),
                            font: spec.font,
                            color: spec.text_color,
                            border: None,
                            rect: widget.absolute,
                            h_align: 1,
                            v_align: 1,
                            multiline: false,
                            row_space: 0,
                            scissor,
                        }));
                        stats.texts += 1;
                    }
                }
            }
        }
        return;
    }

    // 2. Sprite: ưu tiên chuỗi động `_ImageNN`, rồi `Jigsaw`/`Jigsaw2` (9-slice hoặc Segment),
    //    cuối cùng là ảnh tĩnh `Image` (và `WndShadow` fallback).
    if is_sprite_class(&widget.class) {
        if let Some(spec) = moving_image_spec(widget) {
            if let Some(key) = moving_frame_at(&spec, elapsed_ms) {
                let dst = widget.absolute.translate(spec.offset.0, spec.offset.1);
                items.push(DrawItem::Quad(UiQuad {
                    widget: id,
                    key,
                    dst,
                    tint: tint_of(widget),
                    scissor,
                    stretch: spec.stretch,
                    src: None,
                }));
                stats.quads += 1;
            }
        } else if let Some(spec) = jigsaw_spec(widget) {
            let tint = tint_of(widget);
            let resolved = tree
                .sprite_size(spec.key.hash)
                .map(|(w, h)| (u32::from(w), u32::from(h)));
            let slices = if let Some(img_size) = resolved {
                spec.nine_slice_quads(widget.absolute, img_size)
            } else if spec.anchor.0 > 0 || spec.anchor.1 > 0 {
                let inferred = match spec.segment {
                    Some(seg) => (
                        (seg.x + seg.width + spec.anchor.0.max(0)).max(1) as u32,
                        (seg.y + seg.height + spec.anchor.1.max(0)).max(1) as u32,
                    ),
                    None => (
                        widget.absolute.width.max(spec.anchor.0 * 2 + 1) as u32,
                        widget.absolute.height.max(spec.anchor.1 * 2 + 1) as u32,
                    ),
                };
                spec.nine_slice_quads(widget.absolute, inferred)
            } else {
                Vec::new()
            };

            if !slices.is_empty() {
                for (dst, src) in slices {
                    items.push(DrawItem::Quad(UiQuad {
                        widget: id,
                        key: spec.key,
                        dst,
                        tint,
                        scissor,
                        stretch: true,
                        src: Some(src),
                    }));
                    stats.quads += 1;
                }
            } else {
                items.push(DrawItem::Quad(UiQuad {
                    widget: id,
                    key: spec.key,
                    dst: widget.absolute,
                    tint,
                    scissor,
                    stretch: spec.stretch,
                    src: spec.segment,
                }));
                stats.quads += 1;
            }
        } else if let Some(mut spec) = image_spec(widget) {
            if matches!(widget.class, WndClass::WndFlashLabeledButton)
                && (widget.props.get_bool("Flash").unwrap_or(false)
                    || widget.props.get_i32("_FlashSpeed").is_some())
                && widget.state == WidgetState::Normal
                && !widget.flags.contains(WidgetFlags::DISABLED)
            {
                let speed = widget
                    .props
                    .get_i32("_FlashSpeed")
                    .filter(|v| *v > 0)
                    .unwrap_or(500) as u32;
                if (elapsed_ms / speed) % 2 == 1 {
                    if let Some(over) = widget
                        .props
                        .get_i32("Over")
                        .or_else(|| widget.props.get_i32("OverFrame"))
                        .filter(|f| *f >= 0)
                    {
                        spec.key.frame = image::clamp_frame(over);
                    }
                }
            }
            items.push(DrawItem::Quad(UiQuad {
                widget: id,
                key: spec.key,
                dst: widget.absolute,
                tint: spec.tint,
                scissor,
                stretch: spec.stretch,
                src: None,
            }));
            stats.quads += 1;
        } else if matches!(widget.class, WndClass::WndShadow) && !widget.absolute.is_empty() {
            let rgb = widget.props.get_color("Color").unwrap_or([0, 0, 0]);
            let alpha = widget
                .props
                .get_i32("Alpha")
                .or_else(|| {
                    widget
                        .props
                        .get_i32("Trans")
                        .filter(|t| (2..=255).contains(t))
                })
                .map(|a| a.clamp(0, 255) as u8)
                .unwrap_or(128);
            items.push(DrawItem::Quad(UiQuad {
                widget: id,
                key: SpriteKey::SOLID,
                dst: widget.absolute,
                tint: [rgb[0], rgb[1], rgb[2], alpha],
                scissor,
                stretch: true,
                src: None,
            }));
            stats.quads += 1;
        }
    }

    // 3. Behavior::ModelView (WndNpcView, WndModel, WndModelDice)
    if behavior == Behavior::ModelView && !widget.absolute.is_empty() {
        if let Some(state) = tree.model_view_state(id) {
            if let Some(tex) = state.texture {
                items.push(DrawItem::ExternalQuad {
                    widget: id,
                    texture: tex,
                    dst: widget.absolute,
                    uv: [0.0, 0.0, 1.0, 1.0],
                    tint: [255, 255, 255, 255],
                    scissor,
                });
                stats.quads += 1;
            } else if image_spec(widget).is_none() {
                items.push(DrawItem::Quad(UiQuad {
                    widget: id,
                    key: SpriteKey::SOLID,
                    dst: widget.absolute,
                    tint: [24, 28, 36, 180],
                    scissor,
                    stretch: true,
                    src: None,
                }));
                stats.quads += 1;
            }
        }
        return;
    }

    // 3b. Behavior::EffectView (`WndEffect`). See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md (§6).
    if behavior == Behavior::EffectView && !widget.absolute.is_empty() {
        if let Some(state) = tree.effect_view_state(id) {
            if let Some(tex) = state.texture {
                items.push(DrawItem::ExternalQuad {
                    widget: id,
                    texture: tex,
                    dst: widget.absolute,
                    uv: [0.0, 0.0, 1.0, 1.0],
                    tint: [255, 255, 255, 255],
                    scissor,
                });
                stats.quads += 1;
            }
        }
        return;
    }

    // 4. List / DropDownList / PopupButtonMenu / TreeList runtime models
    if matches!(
        widget.class,
        WndClass::WndList | WndClass::WndList2 | WndClass::WndList3
    ) && !widget.absolute.is_empty()
    {
        if let Some(model) = tree.list_model(id) {
            let rows = model.visible_rows(widget.absolute);
            append_list_rows_into(
                items,
                stats,
                id,
                &rows,
                model.spec.font,
                0,
                0,
                scissor.intersect(&widget.absolute),
            );
        }
        return;
    }

    if matches!(widget.class, WndClass::WndDropDownList) && !widget.absolute.is_empty() {
        if let Some(model) = tree.drop_down_list(id) {
            if image_spec(widget).is_none() {
                items.push(DrawItem::Quad(UiQuad {
                    widget: id,
                    key: SpriteKey::SOLID,
                    dst: widget.absolute,
                    tint: model.spec.bg_color,
                    scissor,
                    stretch: true,
                    src: None,
                }));
                stats.quads += 1;
            }
            if let Some(label) = model.selected_text() {
                items.push(DrawItem::Text(UiTextCmd {
                    widget: id,
                    text: Arc::from(label),
                    font: model.spec.font,
                    color: model.spec.color,
                    border: model.spec.border,
                    rect: widget.absolute,
                    h_align: 0,
                    v_align: 1,
                    multiline: false,
                    row_space: 0,
                    scissor: scissor.intersect(&widget.absolute),
                }));
                stats.texts += 1;
            }
        }
        return;
    }

    if matches!(
        widget.class,
        WndClass::WndPopupButtonMenu | WndClass::WndPopupButtonList
    ) {
        return;
    }

    if matches!(
        widget.class,
        WndClass::WndTreeList | WndClass::WndScrollTreeList | WndClass::WndTreeItem
    ) && !widget.absolute.is_empty()
    {
        if let Some(model) = tree.tree_list(id) {
            let rows = model.visible_rows(widget.absolute);
            append_list_rows_into(
                items,
                stats,
                id,
                &rows,
                model.spec.font,
                0,
                0,
                scissor.intersect(&widget.absolute),
            );
            return;
        }
        if matches!(widget.class, WndClass::WndTreeItem) {
            if let (Some(spec), Some(text)) =
                (tree_list_spec(widget), widget.props.get_text("$Text"))
            {
                if !text.trim().is_empty() {
                    items.push(DrawItem::Text(UiTextCmd {
                        widget: id,
                        text: Arc::from(text.as_ref()),
                        font: spec.font,
                        color: spec.color,
                        border: spec.border,
                        rect: widget.absolute,
                        h_align: 0,
                        v_align: 1,
                        multiline: false,
                        row_space: 0,
                        scissor,
                    }));
                    stats.texts += 1;
                }
            }
        }
        return;
    }

    // 5. Chữ: nút dùng `button_spec`, rich-text dùng `rich_text_spec`, còn lại dùng `text_spec`.
    if is_button_class(&widget.class) {
        if let Some(button) = button_spec(widget) {
            if let Some(label) = button.label {
                // `LabelYOffset` = khoảng chèn từ mép TRÊN của nút (đo: 76% mẫu có
                // `offset ≈ (Height − Font)/2`, tức chính là vị trí căn giữa). Vì thế
                // khi khoá có mặt thì neo trên + offset, khi thiếu mới căn giữa.
                let (rect, v_align) = match label.y_offset {
                    Some(offset) => (widget.absolute.translate(0, offset), 0),
                    None => (widget.absolute, label.v_align),
                };
                if !rect.is_empty() {
                    let (text, label_scissor) = if matches!(
                        widget.class,
                        WndClass::WndLabeledBtn
                            | WndClass::WndLabeledButton
                            | WndClass::WndFlashLabeledButton
                    ) {
                        let cell = usize::from(label.font / 2).max(1);
                        let limit = usize::try_from(widget.absolute.width).unwrap_or(0) / cell;
                        let bounds = RectI::new(
                            widget.absolute.x,
                            scissor.y,
                            widget.absolute.width,
                            scissor.height,
                        );
                        (
                            fit_label_text(label.text, limit),
                            bounds.intersect(&scissor),
                        )
                    } else {
                        (label.text, scissor)
                    };
                    items.push(DrawItem::Text(UiTextCmd {
                        widget: id,
                        text,
                        font: label.font,
                        color: label.color,
                        border: label.border,
                        rect,
                        h_align: label.h_align,
                        v_align,
                        multiline: false,
                        row_space: 0,
                        scissor: label_scissor,
                    }));
                    stats.texts += 1;
                }
            }
        }
    } else if behavior == Behavior::RichText {
        if let (Some(rich), Some(style)) = (rich_text_spec(widget), text_spec(widget)) {
            if !widget.absolute.is_empty() {
                let rect = widget.absolute.translate(-rich.scroll.0, -rich.scroll.1);
                let scissor = scissor.intersect(&widget.absolute);
                items.push(DrawItem::Text(UiTextCmd {
                    widget: id,
                    text: Arc::clone(&rich.raw),
                    font: style.font,
                    color: style.color,
                    border: style.border,
                    rect,
                    h_align: style.h_align,
                    v_align: style.v_align,
                    multiline: style.multiline,
                    row_space: style.row_space,
                    scissor,
                }));
                stats.texts += 1;

                if let Some((atlas, sizes, metrics)) = inline_pics {
                    if rich
                        .parsed
                        .spans
                        .iter()
                        .any(|span| matches!(span.kind, SpanKind::EmbeddedPic { .. }))
                    {
                        let measurer = TextMetricsMeasurer::new(metrics, style.font);
                        let options = rich_text_layout_options(
                            rect,
                            style.h_align,
                            style.multiline,
                            style.row_space,
                        );
                        let layout =
                            layout_with_inline_pics(&rich.parsed, &measurer, &options, sizes);
                        let dy = rich_text_vertical_offset(rect, style.v_align, layout.height);
                        for pic in layout.lines.iter().flat_map(|line| &line.inline_pics) {
                            if let Some((entry, _)) = atlas.resolve(pic.index) {
                                items.push(DrawItem::Quad(UiQuad {
                                    widget: id,
                                    key: entry.sprite_key(),
                                    dst: RectI::new(
                                        rect.x + pic.x.round() as i32,
                                        rect.y + (dy + pic.y).round() as i32,
                                        pic.width.round() as i32,
                                        pic.height.round() as i32,
                                    ),
                                    tint: [255; 4],
                                    scissor,
                                    stretch: false,
                                    src: None,
                                }));
                                stats.quads += 1;
                            }
                        }
                    }
                }
            }
        }
    } else if let Some(spec) = text_spec(widget) {
        if !widget.absolute.is_empty() {
            items.push(DrawItem::Text(UiTextCmd {
                widget: id,
                text: spec.text,
                font: spec.font,
                color: spec.color,
                border: spec.border,
                rect: widget.absolute,
                h_align: spec.h_align,
                v_align: spec.v_align,
                multiline: spec.multiline,
                row_space: spec.row_space,
                scissor,
            }));
            stats.texts += 1;
        }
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
