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
//! | `WndText`, `WndRichText`, `WndPrefixText`, `WndEdit` | lệnh chữ (`$Text`, có `$PrefixText` ghép trước) |
//! | `WndObjectBox` | quad nền theo `BorderColor` (nếu có) |
//! | còn lại | không vẽ trực tiếp |

use std::sync::Arc;

use jx2_vfs::hash_bytes;

use crate::geometry::RectI;
use crate::layout::WndClass;
use crate::tree::{UiTree, WidgetFlags, WidgetId, WidgetState};

/// Khoá một khung sprite: mã băm đường dẫn + chỉ số khung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SpriteKey {
    /// Mã băm đường dẫn tài nguyên (`g_FileNameHash` của byte GBK gốc).
    pub hash: u32,
    /// Chỉ số khung trong file `.spr`.
    pub frame: u16,
}

impl SpriteKey {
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

/// Một mục trong draw list, giữ đúng thứ tự vẽ.
#[derive(Debug, Clone, PartialEq)]
pub enum DrawItem {
    /// Quad sprite.
    Quad(UiQuad),
    /// Lệnh chữ.
    Text(UiTextCmd),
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
            DrawItem::Text(_) => None,
        })
    }

    /// Duyệt các lệnh chữ.
    pub fn texts(&self) -> impl Iterator<Item = &UiTextCmd> {
        self.items.iter().filter_map(|item| match item {
            DrawItem::Text(text) => Some(text),
            DrawItem::Quad(_) => None,
        })
    }

    /// Tập khoá sprite cần nạp (không trùng).
    pub fn sprite_keys(&self) -> Vec<SpriteKey> {
        let mut keys: Vec<SpriteKey> = self.quads().map(|quad| quad.key).collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    }
}

/// Dựng draw list cho toàn bộ cây.
pub fn build_draw_list(tree: &UiTree) -> DrawList {
    let mut list = DrawList::default();
    for root in tree.roots() {
        visit(tree, *root, &mut list, 0);
    }
    list
}

/// Thu **mọi** khung sprite mà cây có thể cần vẽ, gồm mọi trạng thái nút.
///
/// Dùng để nạp sẵn atlas: khi người dùng hover/bấm, `frame_for_state` đổi sang
/// `Over`/`Down`/`DisableFrame`; nếu chỉ nạp khung hiện tại thì atlas sẽ thiếu.
pub fn collect_sprite_keys(tree: &UiTree) -> Vec<SpriteKey> {
    let mut keys = Vec::new();
    for widget in tree.arena().iter() {
        if widget
            .flags
            .intersects(WidgetFlags::HIDDEN | WidgetFlags::DUMMY)
        {
            continue;
        }
        if !class_draws_sprite(&widget.class) {
            continue;
        }
        let Some(path) = widget.props.get_bytes("Image") else {
            continue;
        };
        if path.is_empty() {
            continue;
        }
        keys.push(SpriteKey::from_path_bytes(path, 0));
        for key in ["Frame", "Up", "Down", "Over", "OverFrame", "DisableFrame"] {
            if let Some(frame) = widget.props.get_i32(key) {
                if frame >= 0 {
                    keys.push(SpriteKey::from_path_bytes(path, clamp_frame(frame)));
                }
            }
        }
    }
    keys.sort_unstable();
    keys.dedup();
    keys
}

fn visit(tree: &UiTree, id: WidgetId, list: &mut DrawList, depth: usize) {
    if depth > 128 {
        return;
    }
    list.stats.visited += 1;
    let Some(widget) = tree.widget(id) else {
        return;
    };

    if widget
        .flags
        .intersects(WidgetFlags::HIDDEN | WidgetFlags::DUMMY)
    {
        list.stats.skipped_hidden += 1;
        return;
    }
    if widget.absolute.is_empty() || widget.clip.is_empty() {
        list.stats.skipped_clipped += 1;
        return;
    }

    let before = list.items.len();
    emit_widget(tree, id, &mut list.items, &mut list.stats);
    let emitted = list.items.len() > before;

    if !emitted {
        list.stats.skipped_empty += 1;
    }

    let children: Vec<WidgetId> = tree.children(id).map(|child| child.id).collect();
    for child in children {
        visit(tree, child, list, depth + 1);
    }
}

fn emit_widget(tree: &UiTree, id: WidgetId, items: &mut Vec<DrawItem>, stats: &mut DrawStats) {
    let Some(widget) = tree.widget(id) else {
        return;
    };
    let scissor = widget.clip;

    // 1. Sprite (nếu lớp này có ảnh).
    if class_draws_sprite(&widget.class) {
        if let Some(key) = sprite_key(widget, &widget.class) {
            items.push(DrawItem::Quad(UiQuad {
                widget: id,
                key,
                dst: widget.absolute,
                tint: tint_of(widget),
                scissor,
                stretch: widget.props.get_bool("Strentch").unwrap_or(false),
            }));
            stats.quads += 1;
        }
    }

    // 2. Chữ (nếu lớp này có nội dung).
    if let Some(text) = text_of(widget) {
        if !text.trim().is_empty() {
            let (color, border) = colors_of(widget);
            items.push(DrawItem::Text(UiTextCmd {
                widget: id,
                text: Arc::from(text.as_ref()),
                font: font_of(widget),
                color,
                border,
                rect: widget.absolute,
                h_align: widget
                    .props
                    .get_i32("HAlign")
                    .map(|value| value.clamp(0, 2) as u8)
                    .unwrap_or(0),
                v_align: widget
                    .props
                    .get_i32("VAlign")
                    .map(|value| value.clamp(0, 2) as u8)
                    .unwrap_or(0),
                multiline: widget.props.get_bool("MultiLine").unwrap_or(false),
                row_space: widget
                    .props
                    .get_i32("RowSpace")
                    .or_else(|| widget.props.get_i32("RowSpacing"))
                    .unwrap_or(0),
                scissor,
            }));
            stats.texts += 1;
        }
    }
}

/// Lớp có vẽ sprite từ `Image=` hay không.
fn class_draws_sprite(class: &WndClass) -> bool {
    matches!(
        class,
        WndClass::WndImage
            | WndClass::WndImageBg
            | WndClass::WndImageEffect
            | WndClass::WndMovingImage
            | WndClass::WndButton
            | WndClass::WndLabeledBtn
            | WndClass::WndLabeledButton
            | WndClass::WndPureTextBtn
            | WndClass::WndHelpButton
            | WndClass::WndFlashLabeledButton
            | WndClass::WndWindow
            | WndClass::WndObjectBox
            | WndClass::WndScrollBar
            | WndClass::WndPage
            | WndClass::Jigsaw
            | WndClass::Jigsaw2
    )
}

fn sprite_key(widget: &crate::tree::Widget, class: &WndClass) -> Option<SpriteKey> {
    // `Image` phải đọc dạng **byte gốc** — dữ liệu thật là đường dẫn GBK.
    let path = widget.props.get_bytes("Image")?;
    if path.is_empty() {
        return None;
    }
    let frame = frame_for_state(widget, class);
    Some(SpriteKey::from_path_bytes(path, frame))
}

/// Chọn chỉ số khung theo trạng thái (đầy đủ ở Task-10-06; ở đây chỉ `Frame`/`Up`).
fn frame_for_state(widget: &crate::tree::Widget, class: &WndClass) -> u16 {
    let disabled =
        widget.flags.contains(WidgetFlags::DISABLED) || widget.state == WidgetState::Disabled;

    if is_button_class(class) {
        if disabled {
            // `DisableFrame=-1` (rất phổ biến trong dữ liệu thật) nghĩa là "không có
            // khung disable" ⇒ dùng khung thường, không rơi xuống Down/Over.
            return widget
                .props
                .get_i32("DisableFrame")
                .filter(|frame| *frame >= 0)
                .map(clamp_frame)
                .or_else(|| widget.props.get_i32("Up").map(clamp_frame))
                .or_else(|| widget.props.get_i32("Frame").map(clamp_frame))
                .unwrap_or(0);
        }
        let pressed = widget.state == WidgetState::Pressed;
        if pressed {
            if let Some(frame) = widget.props.get_i32("Down") {
                return clamp_frame(frame);
            }
        }
        let hovered = widget.state == WidgetState::Hover;
        if hovered {
            if let Some(frame) = widget
                .props
                .get_i32("Over")
                .or_else(|| widget.props.get_i32("OverFrame"))
            {
                return clamp_frame(frame);
            }
        }
        if let Some(frame) = widget.props.get_i32("Up") {
            return clamp_frame(frame);
        }
    }

    widget.props.get_i32("Frame").map(clamp_frame).unwrap_or(0)
}

fn is_button_class(class: &WndClass) -> bool {
    matches!(
        class,
        WndClass::WndButton
            | WndClass::WndLabeledBtn
            | WndClass::WndLabeledButton
            | WndClass::WndPureTextBtn
            | WndClass::WndHelpButton
            | WndClass::WndFlashLabeledButton
    )
}

fn clamp_frame(value: i32) -> u16 {
    value.clamp(0, u16::MAX as i32) as u16
}

fn tint_of(widget: &crate::tree::Widget) -> [u8; 4] {
    // NGỮ NGHĨA `Trans` CHƯA CHỐT (U12, RE-FINDINGS §10): tạm giữ trắng đục để
    // không làm sai màu; Task-10-10 sẽ đối soát bằng ảnh chụp.
    let _ = widget.props.get_i32("Trans");
    [255, 255, 255, 255]
}

fn colors_of(widget: &crate::tree::Widget) -> ([u8; 3], Option<[u8; 3]>) {
    let color = widget.props.get_color("Color").unwrap_or([255, 255, 255]);
    let border = widget.props.get_color("BorderColor");
    (color, border)
}

fn font_of(widget: &crate::tree::Widget) -> u16 {
    widget
        .props
        .get_i32("Font")
        .map(|value| value.clamp(1, 200) as u16)
        .unwrap_or(12)
}

/// Nội dung chữ của widget (ghép `$PrefixText` nếu có).
fn text_of(widget: &crate::tree::Widget) -> Option<Arc<str>> {
    let class = &widget.class;
    let main_key: &str = match class {
        WndClass::WndText | WndClass::WndRichText | WndClass::WndEdit => "$Text",
        WndClass::WndPrefixText => "$Text",
        WndClass::WndLabeledBtn
        | WndClass::WndLabeledButton
        | WndClass::WndPureTextBtn
        | WndClass::WndFlashLabeledButton => "$Label",
        WndClass::WndButton | WndClass::WndHelpButton => "$Label",
        _ => return None,
    };

    let main = widget.props.get_text(main_key);
    let prefix = widget.props.get_text("$PrefixText");

    match (prefix, main) {
        (Some(prefix), Some(main)) if !prefix.trim().is_empty() => {
            Some(Arc::from(format!("{prefix}{main}")))
        }
        (_, Some(main)) => Some(Arc::from(main.as_ref())),
        (Some(prefix), None) if !prefix.trim().is_empty() => Some(Arc::from(prefix.as_ref())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprite_key_hashes_raw_bytes() {
        let key = SpriteKey::from_path_bytes(b"\\UImage\\abc\\x.spr", 3);
        assert_eq!(key.frame, 3);
        assert_eq!(key.hash, hash_bytes(b"\\UImage\\abc\\x.spr"));
    }

    #[test]
    fn class_sprite_matrix() {
        assert!(class_draws_sprite(&WndClass::WndImage));
        assert!(class_draws_sprite(&WndClass::WndButton));
        assert!(!class_draws_sprite(&WndClass::WndText));
        assert!(!class_draws_sprite(&WndClass::WndScrollPanel));
    }

    #[test]
    fn button_classes_are_recognised() {
        assert!(is_button_class(&WndClass::WndLabeledButton));
        assert!(!is_button_class(&WndClass::WndImage));
    }
}
