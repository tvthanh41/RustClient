//! Mô hình dữ liệu layout DawnUI (kết quả parse file INI trong `data\ui.pak`).
//!
//! Tất cả số đo trong tài liệu này lấy từ nghiên cứu thật trên `ui.pak` (491 entry,
//! 221 entry chứa `._WndType`) — xem `docs/tasks/FEAT-10/RE-FINDINGS.md` §6.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use jx2_text::{decode_mixed, MixedPolicy};

use super::warning::LayoutWarning;

/// Một giá trị thô trong file INI.
///
/// Giữ **byte gốc** cho mọi khoá không phải chuỗi hiển thị (đặc biệt là `Image=`
/// chứa đường dẫn GBK — phải băm đúng byte gốc để tìm được sprite trong PAK).
/// Chỉ các khoá bắt đầu bằng `$` (chuỗi hiển thị/bản địa hoá) mới được giải mã
/// ngay khi parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RawValue {
    /// Byte gốc sau khi cắt khoảng trắng hai đầu (dùng cho số/đường dẫn/script).
    Raw(Box<[u8]>),
    /// Chuỗi đã giải mã (dùng cho khoá `$…`).
    Text(Arc<str>),
}

impl RawValue {
    /// Tạo giá trị thô từ byte.
    pub fn raw(bytes: impl Into<Box<[u8]>>) -> Self {
        Self::Raw(bytes.into())
    }

    /// Tạo giá trị văn bản đã giải mã.
    pub fn text(text: impl Into<Arc<str>>) -> Self {
        Self::Text(text.into())
    }

    /// Byte biểu diễn của giá trị (với `Text` là UTF-8 của chuỗi).
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Raw(bytes) => bytes,
            Self::Text(text) => text.as_bytes(),
        }
    }

    /// Chuỗi đọc được. Với `Raw`, giải mã theo `decode_mixed` (GBK + TCVN3).
    pub fn as_text(&self) -> Cow<'_, str> {
        match self {
            Self::Text(text) => Cow::Borrowed(text.as_ref()),
            Self::Raw(bytes) => {
                let decoded = decode_mixed(bytes, MixedPolicy::LineLevel);
                Cow::Owned(decoded.text)
            }
        }
    }

    /// Đọc số nguyên `i32` (dữ liệu có giá trị âm như `Left=-3`).
    pub fn as_i32(&self) -> Option<i32> {
        let text = self.as_text();
        text.trim().parse::<i32>().ok()
    }

    /// Đọc boolean: `1/0`, `true/false` (không phân biệt hoa thường).
    pub fn as_bool(&self) -> Option<bool> {
        let text = self.as_text();
        match text.trim().to_ascii_lowercase().as_str() {
            "1" | "true" => Some(true),
            "0" | "false" => Some(false),
            _ => None,
        }
    }

    /// Đọc danh sách số cách nhau bởi dấu phẩy (ví dụ `1,1,1,1`).
    ///
    /// Phần tử không hợp lệ bị bỏ qua; giá trị rỗng trả về `Vec` rỗng.
    pub fn as_csv(&self) -> Vec<i32> {
        let text = self.as_text();
        text.split(',')
            .filter_map(|part| part.trim().parse::<i32>().ok())
            .collect()
    }

    /// Đọc màu `r,g,b`. Một số đơn lẻ được hiểu là xám `(v, v, v)` (dữ liệu có
    /// `OverColor=255`), giá trị ngoài 0..255 bị kẹp.
    pub fn as_color(&self) -> Option<[u8; 3]> {
        let values = self.as_csv();
        match values.as_slice() {
            [gray] => {
                let v = clamp_u8(*gray);
                Some([v, v, v])
            }
            [r, g, b, ..] => Some([clamp_u8(*r), clamp_u8(*g), clamp_u8(*b)]),
            _ => None,
        }
    }
}

fn clamp_u8(value: i32) -> u8 {
    value.clamp(0, 255) as u8
}

/// Một thuộc tính (khoá + giá trị) đã parse.
#[derive(Debug, Clone)]
pub struct PropEntry {
    /// Khoá nguyên văn (giữ đúng chữ hoa/thường như file gốc).
    pub key: Arc<str>,
    /// Giá trị thô.
    pub value: RawValue,
}

/// Runs `f` with the ASCII-lowercased form of `key`, using a 64-byte stack buffer
/// for short keys to avoid per-lookup heap allocation on hot UI paths.
pub(crate) fn with_ascii_lowercase<R>(key: &str, f: impl FnOnce(&str) -> R) -> R {
    if !key.bytes().any(|b| b.is_ascii_uppercase()) {
        return f(key);
    }
    if key.len() <= 64 {
        let mut buf = [0u8; 64];
        let slice = &mut buf[..key.len()];
        slice.copy_from_slice(key.as_bytes());
        slice.make_ascii_lowercase();
        let lowered = std::str::from_utf8(slice).expect("ASCII lowercasing preserves UTF-8");
        f(lowered)
    } else {
        let lowered = key.to_ascii_lowercase();
        f(&lowered)
    }
}

/// Parses the frame index from a `_ImageNN` moving-image property key without allocating.
pub(crate) fn parse_moving_image_index(key: &str) -> Option<u32> {
    let bytes = key.as_bytes();
    if bytes.len() <= 6 || !bytes[..6].eq_ignore_ascii_case(b"_image") {
        return None;
    }
    key[6..].parse::<u32>().ok()
}

/// Tập thuộc tính có thứ tự + chỉ mục tra cứu **không phân biệt hoa thường**.
///
/// - Giữ thứ tự xuất hiện trong file (phục vụ debug và tái tạo layout).
/// - Khoá trùng: giữ vị trí lần đầu, **giá trị lấy lần cuối** (dữ liệu thật có
///   khoá khai báo lại, ví dụ `Heigh` cạnh `Height`).
#[derive(Debug, Clone, Default)]
pub struct PropertyBag {
    entries: Vec<PropEntry>,
    index: HashMap<Box<str>, usize>,
    has_moving_image: bool,
}

impl PropertyBag {
    /// Tạo tập rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Số thuộc tính.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Không có thuộc tính nào.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Duyệt thuộc tính theo thứ tự xuất hiện.
    pub fn iter(&self) -> impl Iterator<Item = &PropEntry> {
        self.entries.iter()
    }

    /// Chèn/cập nhật thuộc tính.
    pub fn insert(&mut self, key: impl Into<Arc<str>>, value: RawValue) {
        let key = key.into();
        let is_moving_frame = parse_moving_image_index(&key).is_some();
        let non_empty_moving_frame = is_moving_frame && !value.as_bytes().is_empty();
        let lowered = key.to_ascii_lowercase().into_boxed_str();
        if let Some(&position) = self.index.get(&lowered) {
            self.entries[position].value = value;
            if non_empty_moving_frame {
                self.has_moving_image = true;
            } else if is_moving_frame && self.has_moving_image {
                self.has_moving_image = self.entries.iter().any(|entry| {
                    parse_moving_image_index(&entry.key).is_some()
                        && !entry.value.as_bytes().is_empty()
                });
            }
            return;
        }
        if non_empty_moving_frame {
            self.has_moving_image = true;
        }
        let position = self.entries.len();
        self.index.insert(lowered, position);
        self.entries.push(PropEntry { key, value });
    }

    /// Returns `true` when at least one non-empty `_ImageNN` moving-image frame key is present.
    pub(crate) fn has_moving_image(&self) -> bool {
        self.has_moving_image
    }

    /// Tra cứu giá trị (không phân biệt hoa thường).
    pub fn get(&self, key: &str) -> Option<&RawValue> {
        with_ascii_lowercase(key, |lowered| {
            self.index
                .get(lowered)
                .map(|&position| &self.entries[position].value)
        })
    }

    /// Khoá có tồn tại hay không.
    pub fn contains(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// Đọc chuỗi đã giải mã.
    pub fn get_text(&self, key: &str) -> Option<Cow<'_, str>> {
        self.get(key).map(RawValue::as_text)
    }

    /// Đọc byte gốc (dùng cho đường dẫn tài nguyên: phải băm đúng byte GBK).
    pub fn get_bytes(&self, key: &str) -> Option<&[u8]> {
        self.get(key).map(RawValue::as_bytes)
    }

    /// Đọc số nguyên.
    pub fn get_i32(&self, key: &str) -> Option<i32> {
        self.get(key).and_then(RawValue::as_i32)
    }

    /// Đọc boolean.
    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(RawValue::as_bool)
    }

    /// Đọc danh sách số CSV.
    pub fn get_csv(&self, key: &str) -> Option<Vec<i32>> {
        self.get(key).map(RawValue::as_csv)
    }

    /// Đọc màu RGB.
    pub fn get_color(&self, key: &str) -> Option<[u8; 3]> {
        self.get(key).and_then(RawValue::as_color)
    }
}

/// Lớp điều khiển DawnUI (`._WndType`).
///
/// Danh sách biến thể dưới đây gồm **23 giá trị thật** đo được trong `ui.pak`
/// (RE-FINDINGS §6.5) cộng các lớp có trong RTTI của client mà FEAT-10 sẽ cài.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum WndClass {
    /// Cửa sổ cơ sở — lớp mặc định khi section không khai báo `._WndType`
    /// (dữ liệu thật: 202 file có `[Main]`, 175 file có cả `._WndType`).
    WndWindow,
    /// Ảnh tĩnh (1.064 lần trong dữ liệu).
    WndImage,
    /// Ảnh nền.
    WndImageBg,
    /// Ảnh + hiệu ứng, có thể `Penetrable`.
    WndImageEffect,
    /// Ảnh hoạt hình.
    WndMovingImage,
    /// Nhãn chữ (956 lần).
    WndText,
    /// Chữ giàu định dạng (rich-text).
    WndRichText,
    /// Nhãn có tiền tố.
    WndPrefixText,
    /// Nút bấm (464 lần).
    WndButton,
    /// Nút có nhãn (479 lần).
    WndLabeledBtn,
    /// Bí danh của `WndLabeledBtn` (24 lần — cả hai tên cùng tồn tại trong dữ liệu).
    WndLabeledButton,
    /// Nút chỉ có chữ.
    WndPureTextBtn,
    /// Nút trợ giúp.
    WndHelpButton,
    /// Nút nhãn nhấp nháy.
    WndFlashLabeledButton,
    /// Ô nhập liệu.
    WndEdit,
    /// Thanh cuộn.
    WndScrollBar,
    /// Khung cuộn nội dung.
    WndScrollPanel,
    /// Danh sách.
    WndList,
    /// Danh sách biến thể 2.
    WndList2,
    /// Danh sách biến thể 3.
    WndList3,
    /// Ô chứa vật phẩm.
    WndObjectBox,
    /// Lưới ô vật phẩm.
    WndObjectMatrix,
    /// Lưới phòng.
    WndRoomMatrix,
    /// Trang.
    WndPage,
    /// Bộ trang/tab.
    WndPageSet,
    /// Thanh tiến trình.
    WndProcess,
    /// Khung xoay mô hình NPC.
    WndNpcView,
    /// Danh sách thả xuống.
    WndDropDownList,
    /// Danh sách nút popup.
    WndPopupButtonList,
    /// Menu nút popup.
    WndPopupButtonMenu,
    /// Danh sách dạng cây.
    WndTreeList,
    /// Mục trong danh sách cây.
    WndTreeItem,
    /// Danh sách dạng cây có cuộn.
    WndScrollTreeList,
    /// Mặt nạ bóng thanh tiến trình.
    WndProcessShadowMask,
    /// Ảnh theo giá trị khung.
    WndValueImage,
    /// Bóng đổ.
    WndShadow,
    /// Chữ mờ dần.
    WndFadeOutText,
    /// Mảnh ghép.
    Jigsaw,
    /// Mảnh ghép biến thể 2 (có `Segment`).
    Jigsaw2,
    /// Hộp chữ giàu định dạng (biến thể dữ liệu).
    RichTextBox,
    /// Single-piece jigsaw widget (`KWndJigsawSingle`). See docs/evidence/kwnd-widget-framework-and-layout-parity.md (§1.1).
    WndJigsawSingle,
    /// Pure-2D button list (`KWndButtonList`).
    WndButtonList,
    /// Pure-2D stacked list (`KWndStackList`).
    WndStackList,
    /// Pure-2D tong/guild list (`KWndListTong`).
    WndListTong,
    /// Pure-2D message list box (`KWndMessageListBox`).
    WndMessageListBox,
    /// Pure-2D shadow-masked value image (`KWndShadowMaskValueImage`).
    WndShadowMaskValueImage,
    /// Pure-2D picture frame shadow (`KWndPicFrameShadow`).
    WndPicFrameShadow,
    /// Pure-2D animated sprite showcase (`KWndShowAnimate`).
    WndShowAnimate,
    /// Pure-2D 32-char prefix text (`KWndPrefixText32`).
    WndPrefixText32,
    /// Pure-2D sliced image piece (`KWndImage_Piece`).
    WndImagePiece,
    /// Pure-2D invisible boundary image (`KWndInvisibleBoundaryImage`).
    WndInvisibleBoundaryImage,
    /// Pure-2D chess board container (`KWndChessBoard`).
    WndChessBoard,
    /// Pure-2D chess info container (`KWndChessInfo`).
    WndChessInfo,
    /// 3D UI preview widgets (`KWndModel`, `KWndModel_Dice`, `KWndEffect`). See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md (§6).
    WndModel,
    WndModelDice,
    WndEffect,
    /// Lớp không nhận diện được — giữ nguyên tên gốc để không mất dữ liệu.
    Unknown(Arc<str>),
}

impl WndClass {
    /// Phân loại từ chuỗi `._WndType` (không phân biệt hoa thường, tự trim).
    pub fn from_name(name: &str) -> Self {
        let trimmed = name.trim();
        match trimmed.to_ascii_lowercase().as_str() {
            "wndwindow" => Self::WndWindow,
            "wndimage" => Self::WndImage,
            "wndimagebg" => Self::WndImageBg,
            "wndimageeffect" => Self::WndImageEffect,
            "wndmovingimage" => Self::WndMovingImage,
            "wndtext" => Self::WndText,
            "wndrichtext" => Self::WndRichText,
            "wndprefixtext" => Self::WndPrefixText,
            "wndbutton" => Self::WndButton,
            "wndlabeledbtn" => Self::WndLabeledBtn,
            "wndlabeledbutton" => Self::WndLabeledButton,
            "wndpuretextbtn" => Self::WndPureTextBtn,
            "wndhelpbutton" => Self::WndHelpButton,
            "wndflashlabeledbutton" => Self::WndFlashLabeledButton,
            "wndedit" => Self::WndEdit,
            "wndscrollbar" => Self::WndScrollBar,
            "wndscrollpanel" => Self::WndScrollPanel,
            "wndlist" => Self::WndList,
            "wndlist2" => Self::WndList2,
            "wndlist3" => Self::WndList3,
            "wndobjectbox" => Self::WndObjectBox,
            "wndobjectmatrix" => Self::WndObjectMatrix,
            "wndroommatrix" => Self::WndRoomMatrix,
            "wndpage" => Self::WndPage,
            "wndpageset" => Self::WndPageSet,
            "wndprocess" => Self::WndProcess,
            "wndnpcview" => Self::WndNpcView,
            "wnddropdownlist" => Self::WndDropDownList,
            "wndpopupbuttonlist" => Self::WndPopupButtonList,
            "wndpopupbuttonmenu" => Self::WndPopupButtonMenu,
            "wndtreelist" => Self::WndTreeList,
            "wndtreeitem" => Self::WndTreeItem,
            "wndscrolltreelist" => Self::WndScrollTreeList,
            "wndprocessshadowmask" => Self::WndProcessShadowMask,
            "wndvalueimage" => Self::WndValueImage,
            "wndshadow" => Self::WndShadow,
            "wndfadeouttext" => Self::WndFadeOutText,
            "jigsaw" | "wndjigsaw" => Self::Jigsaw,
            "jigsaw2" => Self::Jigsaw2,
            "richtextbox" => Self::RichTextBox,
            "wndjigsawsingle" | "jigsawsingle" => Self::WndJigsawSingle,
            "wndbuttonlist" => Self::WndButtonList,
            "wndstacklist" => Self::WndStackList,
            "wndlisttong" => Self::WndListTong,
            "wndmessagelistbox" => Self::WndMessageListBox,
            "wndshadowmaskvalueimage" => Self::WndShadowMaskValueImage,
            "wndpicframeshadow" => Self::WndPicFrameShadow,
            "wndshowanimate" => Self::WndShowAnimate,
            "wndprefixtext32" => Self::WndPrefixText32,
            "wndimage_piece" => Self::WndImagePiece,
            "wndinvisibleboundaryimage" => Self::WndInvisibleBoundaryImage,
            "wndchessboard" => Self::WndChessBoard,
            "wndchessinfo" => Self::WndChessInfo,
            "wndmodel" => Self::WndModel,
            "wndmodel_dice" => Self::WndModelDice,
            "wndeffect" => Self::WndEffect,
            _ => Self::Unknown(Arc::from(trimmed)),
        }
    }

    /// Tên lớp nguyên văn (dùng để ghi log/so khớp lại).
    pub fn name(&self) -> &str {
        match self {
            Self::WndWindow => "WndWindow",
            Self::WndImage => "WndImage",
            Self::WndImageBg => "WndImageBg",
            Self::WndImageEffect => "WndImageEffect",
            Self::WndMovingImage => "WndMovingImage",
            Self::WndText => "WndText",
            Self::WndRichText => "WndRichText",
            Self::WndPrefixText => "WndPrefixText",
            Self::WndButton => "WndButton",
            Self::WndLabeledBtn => "WndLabeledBtn",
            Self::WndLabeledButton => "WndLabeledButton",
            Self::WndPureTextBtn => "WndPureTextBtn",
            Self::WndHelpButton => "WndHelpButton",
            Self::WndFlashLabeledButton => "WndFlashLabeledButton",
            Self::WndEdit => "WndEdit",
            Self::WndScrollBar => "WndScrollBar",
            Self::WndScrollPanel => "WndScrollPanel",
            Self::WndList => "WndList",
            Self::WndList2 => "WndList2",
            Self::WndList3 => "WndList3",
            Self::WndObjectBox => "WndObjectBox",
            Self::WndObjectMatrix => "WndObjectMatrix",
            Self::WndRoomMatrix => "WndRoomMatrix",
            Self::WndPage => "WndPage",
            Self::WndPageSet => "WndPageSet",
            Self::WndProcess => "WndProcess",
            Self::WndNpcView => "WndNpcView",
            Self::WndDropDownList => "WndDropDownList",
            Self::WndPopupButtonList => "WndPopupButtonList",
            Self::WndPopupButtonMenu => "WndPopupButtonMenu",
            Self::WndTreeList => "WndTreeList",
            Self::WndTreeItem => "WndTreeItem",
            Self::WndScrollTreeList => "WndScrollTreeList",
            Self::WndProcessShadowMask => "WndProcessShadowMask",
            Self::WndValueImage => "WndValueImage",
            Self::WndShadow => "WndShadow",
            Self::WndFadeOutText => "WndFadeOutText",
            Self::Jigsaw => "Jigsaw",
            Self::Jigsaw2 => "Jigsaw2",
            Self::RichTextBox => "RichTextBox",
            Self::WndJigsawSingle => "WndJigsawSingle",
            Self::WndButtonList => "WndButtonList",
            Self::WndStackList => "WndStackList",
            Self::WndListTong => "WndListTong",
            Self::WndMessageListBox => "WndMessageListBox",
            Self::WndShadowMaskValueImage => "WndShadowMaskValueImage",
            Self::WndPicFrameShadow => "WndPicFrameShadow",
            Self::WndShowAnimate => "WndShowAnimate",
            Self::WndPrefixText32 => "WndPrefixText32",
            Self::WndImagePiece => "WndImage_Piece",
            Self::WndInvisibleBoundaryImage => "WndInvisibleBoundaryImage",
            Self::WndChessBoard => "WndChessBoard",
            Self::WndChessInfo => "WndChessInfo",
            Self::WndModel => "WndModel",
            Self::WndModelDice => "WndModel_Dice",
            Self::WndEffect => "WndEffect",
            Self::Unknown(name) => name,
        }
    }

    /// Lớp thuộc danh sách đã biết (không phải `Unknown`).
    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Unknown(_))
    }
}

impl fmt::Display for WndClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Một section `[Ten]` của file layout = một widget.
#[derive(Debug, Clone)]
pub struct WidgetDef {
    /// Tên section (định danh trong phạm vi file).
    pub name: Arc<str>,
    /// Lớp điều khiển.
    pub class: WndClass,
    /// Section có khai báo `._WndType` hay không (root `[Main]` thường không).
    pub type_declared: bool,
    /// Giá trị `._Parent` nguyên văn (nếu có).
    pub parent: Option<Arc<str>>,
    /// Giá trị `._prototype` nguyên văn (nếu có).
    pub prototype: Option<Arc<str>>,
    /// Thuộc tính khai báo trực tiếp trong section.
    pub explicit: PropertyBag,
    /// Thuộc tính sau khi áp `._prototype` (chỉ có khi có prototype).
    pub resolved: Option<PropertyBag>,
    /// Chỉ mục section cha sau khi resolve.
    pub parent_index: Option<usize>,
    /// `true` nếu quan hệ cha được **suy ra** (section không khai báo `._Parent`
    /// nhưng file có `[Main]`), không phải do dữ liệu chỉ định.
    ///
    /// Ghi chú: đây là hành vi **suy luận** (RE-FINDINGS §10-U1) — dữ liệu thật có
    /// 27 file `[Main]` không kèm `._Parent` cho các control con, engine phải gắn
    /// chúng vào cửa sổ chính thì mới hiển thị được.
    pub implicit_parent: bool,
}

impl WidgetDef {
    /// Tập thuộc tính hiệu lực (đã áp prototype nếu có).
    pub fn props(&self) -> &PropertyBag {
        self.resolved.as_ref().unwrap_or(&self.explicit)
    }

    /// Thuộc tính có được khai báo trực tiếp trong section này hay không.
    pub fn is_explicit(&self, key: &str) -> bool {
        self.explicit.contains(key)
    }

    /// Giá trị số nguyên (đã áp prototype).
    pub fn get_i32(&self, key: &str) -> Option<i32> {
        self.props().get_i32(key)
    }

    /// Giá trị boolean (đã áp prototype).
    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.props().get_bool(key)
    }

    /// Chuỗi đã giải mã (đã áp prototype).
    pub fn get_text(&self, key: &str) -> Option<Cow<'_, str>> {
        self.props().get_text(key)
    }

    /// Byte gốc (đã áp prototype) — dùng cho đường dẫn tài nguyên.
    pub fn get_bytes(&self, key: &str) -> Option<&[u8]> {
        self.props().get_bytes(key)
    }

    /// Màu RGB (đã áp prototype).
    pub fn get_color(&self, key: &str) -> Option<[u8; 3]> {
        self.props().get_color(key)
    }

    /// Danh sách số CSV (đã áp prototype).
    pub fn get_csv(&self, key: &str) -> Option<Vec<i32>> {
        self.props().get_csv(key)
    }
}

/// Thống kê một layout (phục vụ kiểm thử/đối soát dữ liệu thật).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LayoutStats {
    /// Tổng số section.
    pub sections: usize,
    /// Số section khai báo `._WndType`.
    pub typed: usize,
    /// Số section có `._prototype`.
    pub prototypes: usize,
    /// Số section gốc (không có cha).
    pub roots: usize,
    /// Độ sâu cây tối đa.
    pub max_depth: usize,
    /// Số section nối cha **do dữ liệu chỉ định** (`._Parent` resolve được).
    pub linked_parents: usize,
    /// Số section được **suy ra** cha là `[Main]` (không khai báo `._Parent`).
    pub implicit_parents: usize,
}

/// Toàn bộ một file layout DawnUI.
#[derive(Debug, Clone)]
pub struct LayoutDoc {
    /// Mã băm của entry trong `ui.pak` — định danh duy nhất (PAK không lưu tên tệp).
    pub hash: u32,
    /// Các section theo thứ tự xuất hiện.
    pub sections: Vec<WidgetDef>,
    /// Chỉ mục section gốc (thường là `[Main]`).
    pub root: Option<usize>,
    /// Cảnh báo dữ liệu (không làm hỏng khả năng sử dụng).
    pub warnings: Vec<LayoutWarning>,
}

impl LayoutDoc {
    /// Tạo layout rỗng.
    pub fn new(hash: u32) -> Self {
        Self {
            hash,
            sections: Vec::new(),
            root: None,
            warnings: Vec::new(),
        }
    }

    /// Tìm section theo tên (không phân biệt hoa thường, lấy lần xuất hiện đầu).
    pub fn index_of(&self, name: &str) -> Option<usize> {
        let lowered = name.trim().to_ascii_lowercase();
        self.sections
            .iter()
            .position(|section| section.name.to_ascii_lowercase() == lowered)
    }

    /// Lấy section theo tên.
    pub fn section(&self, name: &str) -> Option<&WidgetDef> {
        self.index_of(name).map(|index| &self.sections[index])
    }

    /// Danh sách chỉ mục section con trực tiếp của một section.
    pub fn children_of(&self, index: usize) -> impl Iterator<Item = usize> + '_ {
        self.sections
            .iter()
            .enumerate()
            .filter(move |(_, section)| section.parent_index == Some(index))
            .map(|(child, _)| child)
    }

    /// Các section gốc.
    pub fn roots(&self) -> impl Iterator<Item = usize> + '_ {
        self.sections
            .iter()
            .enumerate()
            .filter(|(_, section)| section.parent_index.is_none())
            .map(|(index, _)| index)
    }

    /// Thống kê nhanh.
    pub fn stats(&self) -> LayoutStats {
        let sections = self.sections.len();
        let typed = self
            .sections
            .iter()
            .filter(|section| section.type_declared)
            .count();
        let prototypes = self
            .sections
            .iter()
            .filter(|section| section.prototype.is_some())
            .count();
        let roots = self.roots().count();
        let linked_parents = self
            .sections
            .iter()
            .filter(|section| section.parent_index.is_some() && !section.implicit_parent)
            .count();
        let implicit_parents = self
            .sections
            .iter()
            .filter(|section| section.implicit_parent)
            .count();

        let mut max_depth = 0usize;
        for index in 0..sections {
            let mut depth = 1usize;
            let mut current = self.sections[index].parent_index;
            let mut guard = 0usize;
            while let Some(parent) = current {
                depth += 1;
                guard += 1;
                if guard > sections {
                    break;
                }
                current = self.sections[parent].parent_index;
            }
            max_depth = max_depth.max(depth);
        }

        LayoutStats {
            sections,
            typed,
            prototypes,
            roots,
            max_depth,
            linked_parents,
            implicit_parents,
        }
    }
}
