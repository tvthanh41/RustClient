use std::collections::HashMap;
use std::sync::Arc;

use jx2_text::tcvn3_to_utf8;
use jx2_ui::layout::{LayoutDoc, PropertyBag, RawValue, WndClass};
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{DrawItem, DrawList, OpenScreen, RectI, UiTextCmd};
use jx2_vfs::PakArchive;

use crate::login::bind_legacy_widget;

pub const LEGACY_CONNECT_INFO_HASH: u32 = 0x83a1_ad7d;
pub const LEGACY_UI_SETTING_INI_HASH: u32 = 0x6fca_a162;
pub const SCRIPT_CONNECT_INFO_CONFIRM: &str = "__jx2_connect_info_confirm";
pub const SCRIPT_CONNECT_INFO_CANCEL: &str = "__jx2_connect_info_cancel";
pub const SCRIPT_CONNECT_INFO_DEL_ROLE: &str = "__jx2_connect_info_del_role";
pub const SCRIPT_CONNECT_INFO_CANCEL_DEL_ROLE: &str = "__jx2_connect_info_cancel_del_role";
pub const SCRIPT_CONNECT_INFO_UNLOCK: &str = "__jx2_connect_info_unlock";
pub const SCRIPT_CONNECT_INFO_ACTIVE: &str = "__jx2_connect_info_active";
pub const SCRIPT_CONNECT_INFO_CONTINUE: &str = "__jx2_connect_info_continue";
pub const SCRIPT_CONNECT_INFO_WEB: &str = "__jx2_connect_info_web";

const DEFAULT_MESSAGE_RECT: RectI = RectI::new(234, 293, 338, 18);
const DEFAULT_MESSAGE_FONT: u16 = 14;
const DEFAULT_MSG_COLOR: [u8; 3] = [0, 0, 0];
const DEFAULT_MSG_BORDER_COLOR: [u8; 3] = [202, 230, 171];
const DEFAULT_MSG_RED_COLOR: [u8; 3] = [255, 0, 0];
const DEFAULT_MSG_RED_BORDER_COLOR: [u8; 3] = [0, 0, 0];
const UNKNOWN_INFO_STRING: &str = "...";

/// Built-in fallback `[InfoString]` table from `\ui\Setting.ini` (`0x6fcaa162`).
/// See `docs/evidence/login-server-select-and-connect-info.md` Addendum §2.
const FALLBACK_INFO_STRINGS: &[(u32, &str)] = &[
    (1, "Đang liên kết server!..."),
    (
        2,
        "Liên kết máy chủ thất bại, xin kiểm tra lại đường truyền!",
    ),
    (3, "Server đã đầy, xin đợi giây lát!..."),
    (4, "Liên kết máy chủ thất bại!"),
    (5, "Lỗi nhập tài khoản hoặc mật mã!"),
    (6, "Tài khoản hiện đang sử dụng!"),
    (7, "Tên nhân vật đã có hoặc không đúng quy tắc!"),
    (8, "Đang tạo nhân vật, xin đợi..."),
    (9, "Đang xóa nhân vật, xin đợi..."),
    (10, "Đang lấy thông tin nhân vật..."),
    (11, "Đang đăng nhập vào trò chơi..."),
    (12, "Server đang bảo trì!"),
    (13, "Xin nhập mật mã cấp 2 để xóa nhân vật"),
    (
        14,
        "Client cần phải update, nhấn *Đồng ý* để tiến hành update",
    ),
    (15, "Xin nhập tài khoản và mật mã!"),
    (20, "Mật mã không đúng!"),
    (30, "Tài khoản đã bị khóa!"),
    (31, "Không thể xóa nhân vật này!"),
    (41, "Nhân vật này hiện đang bị đóng băng!"),
    (42, "Đăng nhập thất bại, xin liên hệ nhà phân phối!"),
];

const ALWAYS_HIDDEN_WIDGETS: &[&str] = &[
    "ActiveCountUrl",
    "BtnUnlock",
    "BtnActive",
    "ContinueBtn",
    "WebBtn",
];

#[derive(Debug, Clone)]
pub struct InfoStringTable {
    entries: HashMap<u32, String>,
}

impl Default for InfoStringTable {
    fn default() -> Self {
        let entries = FALLBACK_INFO_STRINGS
            .iter()
            .map(|&(id, text)| (id, text.to_string()))
            .collect();
        Self { entries }
    }
}

impl InfoStringTable {
    pub fn from_archives(archives: &[PakArchive]) -> Self {
        for archive in archives {
            if let Ok(bytes) = archive.read_file_by_hash(LEGACY_UI_SETTING_INI_HASH) {
                return Self::from_ini_bytes(&bytes);
            }
        }
        Self::default()
    }

    pub fn from_ini_bytes(bytes: &[u8]) -> Self {
        let mut table = Self::default();
        let mut in_info_string = false;

        for raw_line in bytes.split(|&b| b == b'\n') {
            let line = trim_ascii_whitespace(raw_line);
            if line.is_empty() || line[0] == b';' || line.starts_with(b"//") {
                continue;
            }
            if line[0] == b'[' && line[line.len() - 1] == b']' {
                let section = trim_ascii_whitespace(&line[1..line.len() - 1]);
                in_info_string = section.eq_ignore_ascii_case(b"InfoString");
                continue;
            }
            if !in_info_string {
                continue;
            }
            let Some(eq_pos) = line.iter().position(|&b| b == b'=') else {
                continue;
            };
            let key_bytes = trim_ascii_whitespace(&line[..eq_pos]);
            let Ok(key_str) = std::str::from_utf8(key_bytes) else {
                continue;
            };
            let Ok(id) = key_str.parse::<u32>() else {
                continue;
            };
            let value_bytes = trim_trailing_cr(&line[eq_pos + 1..]);
            let normalized = normalize_win1252_ellipsis(value_bytes);
            let decoded = tcvn3_to_utf8(&normalized);
            table.entries.insert(id, decoded.into_owned());
        }

        table
    }

    pub fn get(&self, id: u32) -> &str {
        self.entries
            .get(&id)
            .map(String::as_str)
            .unwrap_or(UNKNOWN_INFO_STRING)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectReturnTarget {
    Login,
    RoleSelect,
    ConfirmDeleteRole { role_name: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectInfoStage {
    Hidden,
    ConnectingAccount,
    FetchingRoles,
    CreatingRole,
    EnteringWorld,
    ConfirmDeleteRole {
        role_name: String,
    },
    DeletingRole {
        role_name: String,
    },
    Error {
        message: String,
        return_to: ConnectReturnTarget,
    },
    AccountAction {
        message: String,
        url: String,
    },
}

#[derive(Debug, Clone)]
pub struct ConnectInfoModal {
    stage: ConnectInfoStage,
    strings: InfoStringTable,
}

impl Default for ConnectInfoModal {
    fn default() -> Self {
        Self::new(InfoStringTable::default())
    }
}

impl ConnectInfoModal {
    pub fn new(strings: InfoStringTable) -> Self {
        Self {
            stage: ConnectInfoStage::Hidden,
            strings,
        }
    }

    pub fn strings(&self) -> &InfoStringTable {
        &self.strings
    }

    pub fn show_progress(&mut self, stage: ConnectInfoStage) {
        self.stage = stage;
    }

    pub fn show_error(&mut self, message: impl Into<String>, return_to: ConnectReturnTarget) {
        self.stage = ConnectInfoStage::Error {
            message: message.into(),
            return_to,
        };
    }

    /// Legacy `KUiConnectInfo` account-lock / activation state (`0x00659a40..0x0065b2b0`).
    pub fn show_account_action(&mut self, message: impl Into<String>, url: impl Into<String>) {
        self.stage = ConnectInfoStage::AccountAction {
            message: message.into(),
            url: url.into(),
        };
    }

    pub fn hide(&mut self) {
        self.stage = ConnectInfoStage::Hidden;
    }

    pub fn stage(&self) -> &ConnectInfoStage {
        &self.stage
    }

    pub fn is_visible(&self) -> bool {
        !matches!(self.stage, ConnectInfoStage::Hidden)
    }

    pub fn is_error(&self) -> bool {
        matches!(self.stage, ConnectInfoStage::Error { .. })
    }

    pub fn pending_delete_role_name(&self) -> Option<&str> {
        match &self.stage {
            ConnectInfoStage::ConfirmDeleteRole { role_name }
            | ConnectInfoStage::DeletingRole { role_name } => Some(role_name.as_str()),
            _ => None,
        }
    }

    pub fn active_message(&self) -> &str {
        match &self.stage {
            ConnectInfoStage::Hidden => "",
            ConnectInfoStage::ConnectingAccount => self.strings.get(1),
            ConnectInfoStage::FetchingRoles => self.strings.get(10),
            ConnectInfoStage::CreatingRole => self.strings.get(8),
            ConnectInfoStage::EnteringWorld => self.strings.get(11),
            ConnectInfoStage::ConfirmDeleteRole { .. } => self.strings.get(13),
            ConnectInfoStage::DeletingRole { .. } => self.strings.get(9),
            ConnectInfoStage::Error { message, .. }
            | ConnectInfoStage::AccountAction { message, .. } => message.as_str(),
        }
    }

    pub fn draw_overlay(&self, screen: &OpenScreen, draw: &mut DrawList) {
        if !self.is_visible() || screen.hash != LEGACY_CONNECT_INFO_HASH {
            return;
        }
        let message = self.active_message();
        if message.is_empty() {
            return;
        }
        let Some(root) = screen.tree.widget(screen.root) else {
            return;
        };
        if root.flags.contains(WidgetFlags::HIDDEN) {
            return;
        }

        let message_id = screen.tree.find("Message");
        let message_widget = message_id.and_then(|id| screen.tree.widget(id));

        // `[Message]` uses `Pos`/`Size` CSV keys instead of `Left`/`Top`/`Width`/`Height`.
        // See `docs/evidence/login-server-select-and-connect-info.md` Addendum §3.
        let local_rect = message_widget
            .map(|widget| {
                let (x, y) = match widget.props.get_csv("Pos") {
                    Some(pos) if pos.len() >= 2 => (pos[0], pos[1]),
                    _ => (DEFAULT_MESSAGE_RECT.x, DEFAULT_MESSAGE_RECT.y),
                };
                let (w, h) = match widget.props.get_csv("Size") {
                    Some(size) if size.len() >= 2 && size[0] > 0 && size[1] > 0 => {
                        (size[0], size[1])
                    }
                    _ => (DEFAULT_MESSAGE_RECT.width, DEFAULT_MESSAGE_RECT.height),
                };
                RectI::new(x, y, w, h)
            })
            .unwrap_or(DEFAULT_MESSAGE_RECT);

        let rect = RectI::new(
            root.absolute.x + local_rect.x,
            root.absolute.y + local_rect.y,
            local_rect.width,
            local_rect.height,
        );

        let font = message_widget
            .and_then(|w| w.props.get_i32("Font"))
            .filter(|&f| f > 0)
            .map(|f| f as u16)
            .unwrap_or(DEFAULT_MESSAGE_FONT);
        let h_align = message_widget
            .and_then(|w| w.props.get_i32("HAlign"))
            .filter(|&a| (0..=2).contains(&a))
            .map(|a| a as u8)
            .unwrap_or(1);
        let v_align = message_widget
            .and_then(|w| w.props.get_i32("VAlign"))
            .filter(|&a| (0..=2).contains(&a))
            .map(|a| a as u8)
            .unwrap_or(1);

        let (color, border) = if self.is_error() {
            let color = message_widget
                .and_then(|w| w.props.get_color("MsgRedColor"))
                .unwrap_or(DEFAULT_MSG_RED_COLOR);
            let border = message_widget
                .and_then(|w| w.props.get_color("MsgRedBorderColor"))
                .unwrap_or(DEFAULT_MSG_RED_BORDER_COLOR);
            (color, Some(border))
        } else {
            let color = message_widget
                .and_then(|w| w.props.get_color("MsgColor"))
                .unwrap_or(DEFAULT_MSG_COLOR);
            let border = message_widget
                .and_then(|w| w.props.get_color("MsgBorderColor"))
                .unwrap_or(DEFAULT_MSG_BORDER_COLOR);
            (color, Some(border))
        };

        let scissor = if root.clip.is_empty() {
            root.absolute
        } else {
            root.clip
        };

        draw.items.push(DrawItem::Text(UiTextCmd {
            widget: message_id.unwrap_or(screen.root),
            text: Arc::from(message),
            font,
            color,
            border,
            rect,
            h_align,
            v_align,
            multiline: false,
            row_space: 0,
            scissor,
        }));
        draw.stats.texts += 1;
    }
}

/// Legacy `KUiConnectInfo::LoadScheme` (`0x0065a7f3`) initializes `this` from `[RuningImgBg]`; see docs/evidence/login-server-select-and-connect-info.md.
pub fn prepare_legacy_connect_info_layout(doc: &LayoutDoc) -> LayoutDoc {
    let mut normalized = doc.clone();
    let Some(runing_idx) = normalized.index_of("RuningImgBg") else {
        return normalized;
    };
    let Some(main_idx) = normalized.index_of("Main") else {
        return normalized;
    };
    if normalized.sections[runing_idx].get_bool("AutoAglin") != Some(true) {
        return normalized;
    }

    let auto_aglin = normalized.sections[runing_idx]
        .props()
        .get("AutoAglin")
        .cloned()
        .unwrap_or_else(|| RawValue::raw(*b"1"));
    let x_aglin = normalized.sections[runing_idx]
        .props()
        .get("XAglinType")
        .cloned()
        .unwrap_or_else(|| RawValue::raw(*b"3"));
    let y_aglin = normalized.sections[runing_idx]
        .props()
        .get("YAglinType")
        .cloned()
        .unwrap_or_else(|| RawValue::raw(*b"3"));

    for (key, value) in [
        ("AutoAglin", auto_aglin),
        ("XAglinType", x_aglin),
        ("YAglinType", y_aglin),
    ] {
        normalized.sections[main_idx]
            .explicit
            .insert(key, value.clone());
        if let Some(resolved) = normalized.sections[main_idx].resolved.as_mut() {
            resolved.insert(key, value);
        }
    }

    normalized.sections[runing_idx].explicit =
        strip_auto_align_props(&normalized.sections[runing_idx].explicit);
    if let Some(resolved) = normalized.sections[runing_idx].resolved.as_mut() {
        *resolved = strip_auto_align_props(resolved);
    }

    normalized
}

fn strip_auto_align_props(bag: &PropertyBag) -> PropertyBag {
    let mut out = PropertyBag::new();
    for entry in bag.iter() {
        let lower = entry.key.to_ascii_lowercase();
        if matches!(lower.as_str(), "autoaglin" | "xaglintype" | "yaglintype") {
            continue;
        }
        out.insert(entry.key.clone(), entry.value.clone());
    }
    out
}

pub fn bind_legacy_connect_info_widgets(screen: &mut OpenScreen, stage: &ConnectInfoStage) {
    if screen.hash != LEGACY_CONNECT_INFO_HASH {
        return;
    }
    let account_action_url = match stage {
        ConnectInfoStage::AccountAction { url, .. } => Some(url.as_str()),
        _ => None,
    };
    let show_account_actions = account_action_url.is_some();
    bind_legacy_widget(screen, "ActiveCountUrl", WndClass::WndText, None);
    bind_legacy_widget(
        screen,
        "BtnUnlock",
        WndClass::WndButton,
        Some(SCRIPT_CONNECT_INFO_UNLOCK),
    );
    bind_legacy_widget(
        screen,
        "BtnActive",
        WndClass::WndButton,
        Some(SCRIPT_CONNECT_INFO_ACTIVE),
    );
    bind_legacy_widget(
        screen,
        "ContinueBtn",
        WndClass::WndButton,
        Some(SCRIPT_CONNECT_INFO_CONTINUE),
    );
    bind_legacy_widget(
        screen,
        "WebBtn",
        WndClass::WndButton,
        Some(SCRIPT_CONNECT_INFO_WEB),
    );
    for name in ALWAYS_HIDDEN_WIDGETS {
        let interactive = *name != "ActiveCountUrl";
        set_legacy_widget_visible(screen, name, show_account_actions, interactive);
    }
    if let Some(id) = screen.tree.find("ActiveCountUrl") {
        if let Some(widget) = screen.tree.widget_mut(id) {
            widget.props.insert(
                "$Text",
                RawValue::text(account_action_url.unwrap_or_default()),
            );
        }
    }

    bind_legacy_widget(
        screen,
        "ConfirmBtn",
        WndClass::WndButton,
        Some(SCRIPT_CONNECT_INFO_CONFIRM),
    );
    bind_legacy_widget(
        screen,
        "CancelBtn",
        WndClass::WndButton,
        Some(SCRIPT_CONNECT_INFO_CANCEL),
    );
    bind_legacy_widget(screen, "DelRoleBgImg", WndClass::WndImage, None);
    bind_legacy_widget(
        screen,
        "DelRole",
        WndClass::WndButton,
        Some(SCRIPT_CONNECT_INFO_DEL_ROLE),
    );
    bind_legacy_widget(
        screen,
        "CancelDelRole",
        WndClass::WndButton,
        Some(SCRIPT_CONNECT_INFO_CANCEL_DEL_ROLE),
    );
    bind_legacy_widget(screen, "Password", WndClass::WndEdit, None);
    if let Some(id) = screen.tree.find("Password") {
        if let Some(widget) = screen.tree.widget_mut(id) {
            widget.props.insert("Password", RawValue::text("1"));
            widget.props.insert("Type", RawValue::text("0"));
        }
    }
    bind_legacy_widget(screen, "RoleName", WndClass::WndText, None);

    let confirm_delete_role = match stage {
        ConnectInfoStage::ConfirmDeleteRole { role_name } => Some(role_name.as_str()),
        _ => None,
    };
    let show_delete_confirm = confirm_delete_role.is_some();
    set_legacy_widget_visible(screen, "DelRoleBgImg", show_delete_confirm, false);
    set_legacy_widget_visible(screen, "DelRole", show_delete_confirm, true);
    set_legacy_widget_visible(screen, "CancelDelRole", show_delete_confirm, true);
    set_legacy_widget_visible(screen, "Password", show_delete_confirm, true);
    set_legacy_widget_visible(screen, "RoleName", show_delete_confirm, false);
    if let Some(id) = screen.tree.find("RoleName") {
        if let Some(widget) = screen.tree.widget_mut(id) {
            widget.props.insert(
                "$Text",
                RawValue::text(confirm_delete_role.unwrap_or_default()),
            );
        }
    }

    let (show_confirm, show_cancel) = match stage {
        ConnectInfoStage::ConnectingAccount
        | ConnectInfoStage::FetchingRoles
        | ConnectInfoStage::CreatingRole => (false, true),
        ConnectInfoStage::EnteringWorld
        | ConnectInfoStage::ConfirmDeleteRole { .. }
        | ConnectInfoStage::DeletingRole { .. }
        | ConnectInfoStage::Hidden => (false, false),
        ConnectInfoStage::Error { .. } => (true, false),
        ConnectInfoStage::AccountAction { .. } => (false, false),
    };
    set_legacy_widget_visible(screen, "ConfirmBtn", show_confirm, true);
    set_legacy_widget_visible(screen, "CancelBtn", show_cancel, true);

    if let Some(cancel_id) = screen.tree.find("CancelBtn") {
        let solo_cancel = show_cancel && !show_confirm;
        let target_pos = if solo_cancel {
            screen
                .tree
                .find("ConfirmBtn")
                .and_then(|id| screen.tree.widget(id))
                .map(|w| {
                    (
                        w.props.get_i32("Left").unwrap_or(340),
                        w.props.get_i32("Top").unwrap_or(344),
                    )
                })
                .or(Some((340, 344)))
        } else {
            screen.tree.widget(cancel_id).map(|w| {
                (
                    w.props.get_i32("Left").unwrap_or(w.local.x),
                    w.props.get_i32("Top").unwrap_or(w.local.y),
                )
            })
        };
        if let (Some((target_x, target_y)), Some(cancel)) =
            (target_pos, screen.tree.widget(cancel_id))
        {
            let rect = cancel.local;
            if rect.x != target_x || rect.y != target_y {
                screen.tree.set_local_rect(
                    cancel_id,
                    RectI::new(target_x, target_y, rect.width, rect.height),
                );
            }
        }
    }
}

fn set_legacy_widget_visible(
    screen: &mut OpenScreen,
    name: &str,
    visible: bool,
    interactive: bool,
) {
    if let Some(id) = screen.tree.find(name) {
        if let Some(widget) = screen.tree.widget_mut(id) {
            widget.flags.set(WidgetFlags::HIDDEN, !visible);
            widget
                .flags
                .set(WidgetFlags::INTERACTIVE, visible && interactive);
        }
    }
}

fn trim_trailing_cr(bytes: &[u8]) -> &[u8] {
    bytes.strip_suffix(b"\r").unwrap_or(bytes)
}

fn trim_ascii_whitespace(bytes: &[u8]) -> &[u8] {
    let start = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !b.is_ascii_whitespace())
        .map(|i| i + 1)
        .unwrap_or(start);
    &bytes[start..end]
}

/// Legacy `\ui\Setting.ini` entries 8/9 contain raw Win-1252 `0x85` ellipsis before `...`,
/// which TCVN3 would otherwise decode as `Ặ`.
fn normalize_win1252_ellipsis(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x85 {
            if bytes[i + 1..].starts_with(b"...") {
                i += 1;
            } else {
                out.extend_from_slice(b"...");
                i += 1;
            }
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::{parse_layout, DawnUiShell, LayoutLoader};

    const MOCK_CONNECT_INFO_INI: &[u8] = b"\
[Main]\n\
Left=100\n\
Top=50\n\
Width=800\n\
Height=600\n\
\n\
[Message]\n\
Pos=234,293\n\
Size=338,18\n\
Font=14\n\
HAlign=1\n\
VAlign=1\n\
MsgColor=0,0,0\n\
MsgBorderColor=202,230,171\n\
MsgRedColor=255,0,0\n\
MsgRedBorderColor=0,0,0\n\
\n\
[ConfirmBtn]\n\
._Parent=Main\n\
Left=340\n\
Top=344\n\
Width=119\n\
Height=21\n\
\n\
[CancelBtn]\n\
._Parent=Main\n\
Left=420\n\
Top=344\n\
Width=119\n\
Height=26\n\
\n\
[DelRoleBgImg]\n\
._Parent=Main\n\
Left=0\n\
Top=0\n\
Width=100\n\
Height=100\n\
\n\
[DelRole]\n\
._Parent=Main\n\
Left=0\n\
Top=0\n\
Width=80\n\
Height=20\n\
\n\
[CancelDelRole]\n\
._Parent=Main\n\
Left=0\n\
Top=0\n\
Width=80\n\
Height=20\n\
\n\
[Password]\n\
._Parent=Main\n\
Left=0\n\
Top=0\n\
Width=80\n\
Height=20\n\
\n\
[RoleName]\n\
._Parent=Main\n\
Left=0\n\
Top=0\n\
Width=80\n\
Height=20\n\
\n\
[ActiveCountUrl]\n\
._Parent=Main\n\
Left=0\n\
Top=0\n\
Width=80\n\
Height=20\n\
\n\
[BtnUnlock]\n\
._Parent=Main\n\
Left=0\n\
Top=0\n\
Width=80\n\
Height=20\n\
\n\
[ContinueBtn]\n\
._Parent=Main\n\
Left=261\n\
Top=344\n\
Width=119\n\
Height=26\n\
\n\
[WebBtn]\n\
._Parent=Main\n\
Left=0\n\
Top=0\n\
Width=80\n\
Height=20\n";

    fn open_mock_connect_info_shell() -> DawnUiShell {
        let doc = parse_layout(MOCK_CONNECT_INFO_INI, LEGACY_CONNECT_INFO_HASH);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![doc]),
            (1024, 768),
            Box::new(MemoryClipboard::default()),
        );
        assert!(
            shell.open(LEGACY_CONNECT_INFO_HASH),
            "open mock connect info screen"
        );
        shell
    }

    fn is_hidden(screen: &OpenScreen, name: &str) -> bool {
        let id = screen
            .tree
            .find(name)
            .unwrap_or_else(|| panic!("missing widget {name}"));
        screen
            .tree
            .widget(id)
            .expect("widget exists")
            .flags
            .contains(WidgetFlags::HIDDEN)
    }

    #[test]
    fn default_info_string_table_covers_all_required_ids() {
        let table = InfoStringTable::default();
        let required_ids: Vec<u32> = (1..=15).chain([20, 30, 31, 42]).collect();
        for id in required_ids {
            let msg = table.get(id);
            assert!(
                !msg.is_empty() && msg != UNKNOWN_INFO_STRING,
                "expected non-empty Vietnamese string for InfoString ID {id}, got {msg:?}"
            );
        }
        assert_eq!(table.get(1), "Đang liên kết server!...");
        assert_eq!(table.get(11), "Đang đăng nhập vào trò chơi...");
        assert_eq!(table.get(15), "Xin nhập tài khoản và mật mã!");
        assert_eq!(
            table.get(42),
            "Đăng nhập thất bại, xin liên hệ nhà phân phối!"
        );
        assert_eq!(table.get(9999), UNKNOWN_INFO_STRING);
    }

    #[test]
    fn from_ini_bytes_parses_info_strings_and_normalizes_ellipsis() {
        let ini = b"[Other]\r\n1=ignored\r\n[InfoString]\r\n1=Custom 1\r\n8=Test\x85...\r\n";
        let table = InfoStringTable::from_ini_bytes(ini);
        assert_eq!(table.get(1), "Custom 1");
        assert_eq!(table.get(8), "Test...");
        assert_eq!(table.get(11), "Đang đăng nhập vào trò chơi...");
    }

    #[test]
    fn bind_legacy_widgets_hides_aux_and_toggles_buttons_per_stage() {
        let mut shell = open_mock_connect_info_shell();
        let screen = shell.screens_mut().first_mut().expect("screen");

        bind_legacy_connect_info_widgets(screen, &ConnectInfoStage::ConnectingAccount);
        for hidden_name in [
            "DelRoleBgImg",
            "DelRole",
            "CancelDelRole",
            "Password",
            "RoleName",
            "ActiveCountUrl",
            "BtnUnlock",
            "ContinueBtn",
            "WebBtn",
        ] {
            assert!(
                is_hidden(screen, hidden_name),
                "{hidden_name} must stay hidden"
            );
        }
        assert!(is_hidden(screen, "ConfirmBtn"));
        assert!(!is_hidden(screen, "CancelBtn"));
        assert_eq!(
            screen
                .tree
                .widget(screen.tree.find("ConfirmBtn").unwrap())
                .unwrap()
                .props
                .get_text("Script")
                .as_deref(),
            Some(SCRIPT_CONNECT_INFO_CONFIRM)
        );
        assert_eq!(
            screen
                .tree
                .widget(screen.tree.find("CancelBtn").unwrap())
                .unwrap()
                .props
                .get_text("Script")
                .as_deref(),
            Some(SCRIPT_CONNECT_INFO_CANCEL)
        );

        bind_legacy_connect_info_widgets(screen, &ConnectInfoStage::EnteringWorld);
        assert!(is_hidden(screen, "ConfirmBtn"));
        assert!(is_hidden(screen, "CancelBtn"));

        bind_legacy_connect_info_widgets(
            screen,
            &ConnectInfoStage::Error {
                message: "Lỗi".into(),
                return_to: ConnectReturnTarget::Login,
            },
        );
        assert!(!is_hidden(screen, "ConfirmBtn"));
        assert!(is_hidden(screen, "CancelBtn"));

        bind_legacy_connect_info_widgets(
            screen,
            &ConnectInfoStage::ConfirmDeleteRole {
                role_name: "ThanhLong".into(),
            },
        );
        for shown_name in [
            "DelRoleBgImg",
            "DelRole",
            "CancelDelRole",
            "Password",
            "RoleName",
        ] {
            assert!(
                !is_hidden(screen, shown_name),
                "{shown_name} must be visible in ConfirmDeleteRole"
            );
        }
        assert!(is_hidden(screen, "ConfirmBtn"));
        assert!(is_hidden(screen, "CancelBtn"));
        assert_eq!(
            screen
                .tree
                .widget(screen.tree.find("RoleName").unwrap())
                .unwrap()
                .props
                .get_text("$Text")
                .as_deref(),
            Some("ThanhLong")
        );
        assert_eq!(
            screen
                .tree
                .widget(screen.tree.find("DelRole").unwrap())
                .unwrap()
                .props
                .get_text("Script")
                .as_deref(),
            Some(SCRIPT_CONNECT_INFO_DEL_ROLE)
        );
        assert_eq!(
            screen
                .tree
                .widget(screen.tree.find("CancelDelRole").unwrap())
                .unwrap()
                .props
                .get_text("Script")
                .as_deref(),
            Some(SCRIPT_CONNECT_INFO_CANCEL_DEL_ROLE)
        );

        bind_legacy_connect_info_widgets(
            screen,
            &ConnectInfoStage::DeletingRole {
                role_name: "ThanhLong".into(),
            },
        );
        for hidden_name in [
            "DelRoleBgImg",
            "DelRole",
            "CancelDelRole",
            "Password",
            "RoleName",
            "ConfirmBtn",
            "CancelBtn",
        ] {
            assert!(
                is_hidden(screen, hidden_name),
                "{hidden_name} must be hidden in DeletingRole"
            );
        }
    }

    #[test]
    fn draw_overlay_emits_centered_text_with_root_offset_and_stage_colors() {
        let shell = open_mock_connect_info_shell();
        let screen = shell.screens().first().expect("screen");
        let root_rect = screen.tree.widget(screen.root).unwrap().absolute;
        let expected_rect = RectI::new(root_rect.x + 234, root_rect.y + 293, 338, 18);

        let mut modal = ConnectInfoModal::default();
        let mut hidden_draw = DrawList::default();
        modal.draw_overlay(screen, &mut hidden_draw);
        assert!(hidden_draw.is_empty());

        modal.show_progress(ConnectInfoStage::ConnectingAccount);
        assert!(modal.is_visible());
        assert!(!modal.is_error());
        let mut progress_draw = DrawList::default();
        modal.draw_overlay(screen, &mut progress_draw);
        let progress_texts: Vec<_> = progress_draw.texts().collect();
        assert_eq!(progress_texts.len(), 1);
        assert_eq!(progress_texts[0].text.as_ref(), "Đang liên kết server!...");
        assert_eq!(progress_texts[0].rect, expected_rect);
        assert_eq!(progress_texts[0].font, 14);
        assert_eq!(progress_texts[0].h_align, 1);
        assert_eq!(progress_texts[0].v_align, 1);
        assert_eq!(progress_texts[0].color, [0, 0, 0]);
        assert_eq!(progress_texts[0].border, Some([202, 230, 171]));

        modal.show_error(
            modal.strings().get(5).to_string(),
            ConnectReturnTarget::Login,
        );
        assert!(modal.is_visible());
        assert!(modal.is_error());
        let mut error_draw = DrawList::default();
        modal.draw_overlay(screen, &mut error_draw);
        let error_texts: Vec<_> = error_draw.texts().collect();
        assert_eq!(error_texts.len(), 1);
        assert_eq!(
            error_texts[0].text.as_ref(),
            "Lỗi nhập tài khoản hoặc mật mã!"
        );
        assert_eq!(error_texts[0].rect, expected_rect);
        assert_eq!(error_texts[0].font, 14);
        assert_eq!(error_texts[0].h_align, 1);
        assert_eq!(error_texts[0].v_align, 1);
        assert_eq!(error_texts[0].color, [255, 0, 0]);
        assert_eq!(error_texts[0].border, Some([0, 0, 0]));

        modal.hide();
        assert!(!modal.is_visible());
        assert_eq!(modal.stage(), &ConnectInfoStage::Hidden);
    }

    fn build_shaped_connect_info_ini(main_auto_align: bool) -> Vec<u8> {
        let main_align = if main_auto_align {
            "AutoAglin=1\nXAglinType=3\nYAglinType=3\n"
        } else {
            ""
        };
        format!(
            "[Main]\n\
Left=0\n\
Top=0\n\
Width=800\n\
Height=600\n\
{main_align}\n\
[RuningImgBg]\n\
._Parent=Main\n\
._WndType=WndImage\n\
Left=0\n\
Top=0\n\
Width=800\n\
Height=600\n\
AutoAglin=1\n\
XAglinType=3\n\
YAglinType=3\n\
\n\
[Message]\n\
._Parent=Main\n\
Pos=234,293\n\
Size=338,18\n\
Font=14\n\
HAlign=1\n\
VAlign=1\n\
\n\
[ConfirmBtn]\n\
._Parent=Main\n\
._WndType=WndButton\n\
Left=340\n\
Top=344\n\
Width=119\n\
Height=21\n\
\n\
[CancelBtn]\n\
._Parent=Main\n\
._WndType=WndButton\n\
Left=420\n\
Top=344\n\
Width=119\n\
Height=26\n"
        )
        .into_bytes()
    }

    fn assert_connect_info_geometry(
        shell: &DawnUiShell,
        modal: &ConnectInfoModal,
        viewport: (i32, i32),
    ) {
        let screen = shell.screens().first().expect("connect info screen");
        let expected_x = (viewport.0 - 800) / 2;
        let expected_y = (viewport.1 - 600) / 2;
        let expected_root = RectI::new(expected_x, expected_y, 800, 600);

        let main_abs = screen.tree.widget(screen.root).unwrap().absolute;
        let runing_id = screen.tree.find("RuningImgBg").expect("RuningImgBg");
        let runing_abs = screen.tree.widget(runing_id).unwrap().absolute;
        assert_eq!(main_abs, expected_root, "Main at {viewport:?}");
        assert_eq!(runing_abs, expected_root, "RuningImgBg at {viewport:?}");

        let cancel_id = screen.tree.find("CancelBtn").expect("CancelBtn");
        let cancel_abs = screen.tree.widget(cancel_id).unwrap().absolute;
        assert_eq!(
            cancel_abs.x,
            main_abs.x + 340,
            "solo CancelBtn x at {viewport:?}"
        );
        assert_eq!(
            cancel_abs.y,
            main_abs.y + 344,
            "solo CancelBtn y at {viewport:?}"
        );

        let mut draw = DrawList::default();
        modal.draw_overlay(screen, &mut draw);
        let texts: Vec<_> = draw.texts().collect();
        assert_eq!(texts.len(), 1);
        let text_rect = texts[0].rect;
        assert!(
            text_rect.x >= main_abs.x + 223
                && text_rect.x + text_rect.width <= main_abs.x + 577
                && text_rect.y >= main_abs.y + 215
                && text_rect.y + text_rect.height <= main_abs.y + 384,
            "text rect {text_rect:?} outside dialog box for Main {main_abs:?} at {viewport:?}"
        );
    }

    #[test]
    fn prepare_layout_centers_shiina_and_update_c_shapes_across_viewports_and_resize() {
        let viewports = [(800, 600), (1024, 768), (1280, 720), (1920, 1080)];
        let mut modal = ConnectInfoModal::default();
        modal.show_progress(ConnectInfoStage::ConnectingAccount);

        for main_auto_align in [false, true] {
            let raw_ini = build_shaped_connect_info_ini(main_auto_align);
            let parsed = parse_layout(&raw_ini, LEGACY_CONNECT_INFO_HASH);
            let prepared = prepare_legacy_connect_info_layout(&parsed);

            let runing = prepared.section("RuningImgBg").expect("RuningImgBg");
            assert!(!runing.explicit.contains("AutoAglin"));
            assert!(!runing.explicit.contains("XAglinType"));
            assert!(!runing.explicit.contains("YAglinType"));

            let main = prepared.section("Main").expect("Main");
            assert_eq!(main.get_bool("AutoAglin"), Some(true));
            assert_eq!(main.get_i32("XAglinType"), Some(3));
            assert_eq!(main.get_i32("YAglinType"), Some(3));

            for &viewport in &viewports {
                let mut shell = DawnUiShell::new(
                    LayoutLoader::from_docs(vec![prepared.clone()]),
                    viewport,
                    Box::new(MemoryClipboard::default()),
                );
                assert!(shell.open(LEGACY_CONNECT_INFO_HASH));
                {
                    let screen = shell.screens_mut().first_mut().expect("screen");
                    bind_legacy_connect_info_widgets(screen, &ConnectInfoStage::ConnectingAccount);
                }
                assert_connect_info_geometry(&shell, &modal, viewport);
            }

            let mut shell = DawnUiShell::new(
                LayoutLoader::from_docs(vec![prepared]),
                (800, 600),
                Box::new(MemoryClipboard::default()),
            );
            assert!(shell.open(LEGACY_CONNECT_INFO_HASH));
            {
                let screen = shell.screens_mut().first_mut().expect("screen");
                bind_legacy_connect_info_widgets(screen, &ConnectInfoStage::ConnectingAccount);
            }
            for &viewport in &viewports {
                shell.resize(viewport);
                shell.resize(viewport);
                assert_connect_info_geometry(&shell, &modal, viewport);
            }

            {
                let screen = shell.screens_mut().first_mut().expect("screen");
                bind_legacy_connect_info_widgets(
                    screen,
                    &ConnectInfoStage::Error {
                        message: "Lỗi".into(),
                        return_to: ConnectReturnTarget::Login,
                    },
                );
                let cancel_id = screen.tree.find("CancelBtn").expect("CancelBtn");
                assert_eq!(screen.tree.widget(cancel_id).unwrap().local.x, 420);
            }
        }
    }
}
