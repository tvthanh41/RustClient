//! Ánh xạ lớp widget (`._WndType`) sang hành vi và các nhóm chức năng.
//!
//! Danh sách dưới đây dựa trên **23 giá trị `._WndType` đo được** trong `ui.pak`
//! (RE-FINDINGS §6.5) cộng các lớp chỉ có trong RTTI mà FEAT-15 có thể cần.

use crate::layout::WndClass;

/// Hành vi chính của một widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Behavior {
    /// Ảnh tĩnh: vẽ 1 khung sprite.
    Image,
    /// Ảnh hoạt hình: chuỗi `_Image00..` + `_ImageSpeed`.
    MovingImage,
    /// Nhãn chữ một kiểu duy nhất.
    Text,
    /// Chữ giàu định dạng (có tag `<color>`, `<enter/>`…).
    RichText,
    /// Nhãn có tiền tố (`$PrefixText` + `$Text`).
    PrefixText,
    /// Nút có nhãn / nút thường (4 trạng thái).
    Button,
    /// Ô nhập liệu.
    Edit,
    /// Thanh cuộn.
    ScrollBar,
    /// Khung cuộn nội dung.
    ScrollPanel,
    /// Danh sách.
    List,
    /// Lưới ô vật phẩm / ô chứa vật phẩm.
    ObjectGrid,
    /// Bộ trang (tab).
    PageSet,
    /// Trang trong bộ trang.
    Page,
    /// Mảnh ghép.
    Jigsaw,
    /// Cửa sổ/khung chứa (không tự vẽ nội dung ngoài `Image` nếu có).
    Window,
    /// Thanh tiến trình.
    Progress,
    /// Khung xoay mô hình NPC.
    ModelView,
    EffectView,
}

/// Hành vi của một lớp widget.
pub fn behavior_for(class: &WndClass) -> Behavior {
    match class {
        WndClass::WndImage
        | WndClass::WndImageBg
        | WndClass::WndImageEffect
        | WndClass::WndValueImage
        | WndClass::WndShadow
        | WndClass::WndShadowMaskValueImage
        | WndClass::WndPicFrameShadow
        | WndClass::WndImagePiece
        | WndClass::WndInvisibleBoundaryImage => Behavior::Image,
        WndClass::WndMovingImage | WndClass::WndShowAnimate => Behavior::MovingImage,
        WndClass::WndText | WndClass::WndFadeOutText => Behavior::Text,
        WndClass::WndRichText | WndClass::RichTextBox => Behavior::RichText,
        WndClass::WndPrefixText | WndClass::WndPrefixText32 => Behavior::PrefixText,
        WndClass::WndButton
        | WndClass::WndLabeledBtn
        | WndClass::WndLabeledButton
        | WndClass::WndPureTextBtn
        | WndClass::WndHelpButton
        | WndClass::WndFlashLabeledButton => Behavior::Button,
        WndClass::WndEdit => Behavior::Edit,
        WndClass::WndScrollBar => Behavior::ScrollBar,
        WndClass::WndScrollPanel => Behavior::ScrollPanel,
        WndClass::WndList
        | WndClass::WndList2
        | WndClass::WndList3
        | WndClass::WndDropDownList
        | WndClass::WndPopupButtonList
        | WndClass::WndPopupButtonMenu
        | WndClass::WndTreeList
        | WndClass::WndTreeItem
        | WndClass::WndScrollTreeList
        | WndClass::WndButtonList
        | WndClass::WndStackList
        | WndClass::WndListTong
        | WndClass::WndMessageListBox => Behavior::List,
        WndClass::WndObjectBox | WndClass::WndObjectMatrix | WndClass::WndRoomMatrix => {
            Behavior::ObjectGrid
        }
        WndClass::WndPageSet => Behavior::PageSet,
        WndClass::WndPage => Behavior::Page,
        WndClass::Jigsaw | WndClass::Jigsaw2 | WndClass::WndJigsawSingle => Behavior::Jigsaw,
        WndClass::WndProcess | WndClass::WndProcessShadowMask => Behavior::Progress,
        WndClass::WndNpcView | WndClass::WndModel | WndClass::WndModelDice => Behavior::ModelView,
        WndClass::WndEffect => Behavior::EffectView,
        WndClass::WndWindow
        | WndClass::WndChessBoard
        | WndClass::WndChessInfo
        | WndClass::Unknown(_) => Behavior::Window,
    }
}

/// Lớp có vẽ sprite từ `Image=` (hoặc `_ImageNN`).
pub fn is_sprite_class(class: &WndClass) -> bool {
    matches!(
        behavior_for(class),
        Behavior::Image
            | Behavior::MovingImage
            | Behavior::Button
            | Behavior::Window
            | Behavior::ObjectGrid
            | Behavior::ScrollBar
            | Behavior::Page
            | Behavior::Jigsaw
            | Behavior::Progress
            | Behavior::ModelView
            | Behavior::EffectView
    ) || matches!(class, WndClass::WndDropDownList)
}

/// Lớp nút (dùng khung theo trạng thái `Up`/`Over`/`Down`/`DisableFrame`).
pub fn is_button_class(class: &WndClass) -> bool {
    behavior_for(class) == Behavior::Button
}

/// Lớp có tương tác với chuột (dùng để phân biệt "nhấn nền để kéo cửa sổ").
///
/// **Đây là nguồn sự thật duy nhất** (Task-10-12 B7a): `UiTree::from_layout` đọc hàm
/// này để gắn cờ `INTERACTIVE`, tầng shell/hit-test cũng đọc nó — không copy bảng.
///
/// `Jigsaw`/`Jigsaw2` **không** nằm trong tập này: chúng là khung nền ghép mảnh
/// (nhánh `KWndWindow`/`KWndImage`), không phải điều khiển. Trước đây gắn nhầm
/// `INTERACTIVE` làm **mọi cửa sổ `Moveable=1` dùng `Jigsaw2` không kéo được** và con
/// trỏ hiện `Hand` trên nền trống (Task-10-12 B2a).
pub fn is_interactive_class(class: &WndClass) -> bool {
    matches!(
        behavior_for(class),
        Behavior::Button
            | Behavior::Edit
            | Behavior::ScrollBar
            | Behavior::ScrollPanel
            | Behavior::List
            | Behavior::ObjectGrid
            | Behavior::PageSet
            | Behavior::Page
            | Behavior::ModelView
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn behaviour_matrix_covers_measured_classes() {
        assert_eq!(behavior_for(&WndClass::WndImage), Behavior::Image);
        assert_eq!(behavior_for(&WndClass::WndImageBg), Behavior::Image);
        assert_eq!(behavior_for(&WndClass::WndImageEffect), Behavior::Image);
        assert_eq!(
            behavior_for(&WndClass::WndMovingImage),
            Behavior::MovingImage
        );
        assert_eq!(behavior_for(&WndClass::WndText), Behavior::Text);
        assert_eq!(behavior_for(&WndClass::WndRichText), Behavior::RichText);
        assert_eq!(behavior_for(&WndClass::RichTextBox), Behavior::RichText);
        assert_eq!(behavior_for(&WndClass::WndPrefixText), Behavior::PrefixText);
        assert_eq!(behavior_for(&WndClass::WndButton), Behavior::Button);
        assert_eq!(behavior_for(&WndClass::WndLabeledBtn), Behavior::Button);
        assert_eq!(behavior_for(&WndClass::WndLabeledButton), Behavior::Button);
        assert_eq!(behavior_for(&WndClass::WndHelpButton), Behavior::Button);
        assert_eq!(behavior_for(&WndClass::WndEdit), Behavior::Edit);
        assert_eq!(behavior_for(&WndClass::WndScrollBar), Behavior::ScrollBar);
        assert_eq!(
            behavior_for(&WndClass::WndScrollPanel),
            Behavior::ScrollPanel
        );
        assert_eq!(behavior_for(&WndClass::WndList), Behavior::List);
        assert_eq!(behavior_for(&WndClass::WndObjectBox), Behavior::ObjectGrid);
        assert_eq!(
            behavior_for(&WndClass::WndObjectMatrix),
            Behavior::ObjectGrid
        );
        assert_eq!(behavior_for(&WndClass::WndRoomMatrix), Behavior::ObjectGrid);
        assert_eq!(behavior_for(&WndClass::WndPageSet), Behavior::PageSet);
        assert_eq!(behavior_for(&WndClass::WndPage), Behavior::Page);
        assert_eq!(behavior_for(&WndClass::Jigsaw), Behavior::Jigsaw);
        assert_eq!(behavior_for(&WndClass::Jigsaw2), Behavior::Jigsaw);
        assert_eq!(behavior_for(&WndClass::WndProcess), Behavior::Progress);
        assert_eq!(behavior_for(&WndClass::WndNpcView), Behavior::ModelView);
        assert_eq!(behavior_for(&WndClass::WndWindow), Behavior::Window);
    }

    #[test]
    fn sprite_and_interactive_sets() {
        assert!(is_sprite_class(&WndClass::WndImage));
        assert!(is_sprite_class(&WndClass::WndButton));
        assert!(!is_sprite_class(&WndClass::WndText));
        assert!(!is_sprite_class(&WndClass::WndScrollPanel));

        assert!(is_interactive_class(&WndClass::WndButton));
        assert!(is_interactive_class(&WndClass::WndEdit));
        assert!(is_interactive_class(&WndClass::WndObjectMatrix));
        assert!(!is_interactive_class(&WndClass::WndImage));
        assert!(!is_interactive_class(&WndClass::WndWindow));
        // Jigsaw là khung nền ghép mảnh, không phải control: gắn INTERACTIVE sẽ làm
        // mọi cửa sổ `Moveable=1` dùng `Jigsaw2` không kéo được (Task-10-12 B2a).
        assert!(!is_interactive_class(&WndClass::Jigsaw));
        assert!(!is_interactive_class(&WndClass::Jigsaw2));
    }
}
