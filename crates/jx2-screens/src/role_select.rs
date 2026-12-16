use std::sync::Arc;

use jx2_protocol::bishop::{
    route_name, route_to_faction, BishopCreateRoleRequest, BishopRoleEntry, BISHOP_MAX_ROLES,
    BISHOP_ROLE_ENTRY_SIZE, BISHOP_ROLE_NAME_SIZE,
};
use jx2_ui::layout::{RawValue, WndClass};
use jx2_ui::render::append_solid_box;
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{
    parse_layout, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RectI, ReparentFrame,
    UiTextCmd,
};

use crate::login::{bind_legacy_widget, hide_legacy_widget};

pub const ROLE_SELECT_HASH: u32 = 0x4A58_3508;
pub const CREATE_ROLE_HASH: u32 = 0x4A58_3509;
pub const LEGACY_ROLE_SELECT_HASH: u32 = 0xfb1b_47c4;
pub const LEGACY_CREATE_ROLE_HASH: u32 = 0xa883_48cf;

pub const fn is_role_select_hash(hash: u32) -> bool {
    hash == ROLE_SELECT_HASH || hash == LEGACY_ROLE_SELECT_HASH
}

pub const fn is_create_role_hash(hash: u32) -> bool {
    hash == CREATE_ROLE_HASH || hash == LEGACY_CREATE_ROLE_HASH
}

pub(crate) const SCRIPT_ROLE_ENTER: &str = "RoleEnter()";
pub(crate) const SCRIPT_ROLE_CREATE_OPEN: &str = "RoleCreateOpen()";
pub(crate) const SCRIPT_ROLE_CREATE_BACK: &str = "RoleCreateBack()";
pub(crate) const SCRIPT_ROLE_CREATE_SUBMIT: &str = "RoleCreateSubmit()";
pub(crate) const SCRIPT_ROLE_SLOT_0: &str = "RoleSlot0()";
pub(crate) const SCRIPT_ROLE_SLOT_1: &str = "RoleSlot1()";
pub(crate) const SCRIPT_ROLE_SLOT_2: &str = "RoleSlot2()";
pub(crate) const SCRIPT_ROLE_SCROLL_UP: &str = "RoleScrollUp()";
pub(crate) const SCRIPT_ROLE_SCROLL_DOWN: &str = "RoleScrollDown()";
pub(crate) const SCRIPT_ROLE_SELECT_CANCEL: &str = "RoleSelectCancel()";
pub(crate) const SCRIPT_ROLE_DELETE: &str = "RoleDelete()";
pub(crate) const SCRIPT_ROLE_BODY_0: &str = "RoleBody0()";
pub(crate) const SCRIPT_ROLE_BODY_1: &str = "RoleBody1()";
pub(crate) const SCRIPT_ROLE_BODY_2: &str = "RoleBody2()";
pub(crate) const SCRIPT_ROLE_BODY_3: &str = "RoleBody3()";
pub(crate) const SCRIPT_ROLE_TURN_LEFT: &str = "RoleTurnLeft()";
pub(crate) const SCRIPT_ROLE_TURN_RIGHT: &str = "RoleTurnRight()";
pub(crate) const SCRIPT_ROLE_TRANSFER: &str = "RoleTransfer()";
pub(crate) const SCRIPT_ROLE_VIRTUAL_CLICK: &str = "RoleVirtualClick()";

/// Computes an aspect-preserving cover rect centered inside `viewport` (`m_ImgBg::PaintWindow`, `0x0074bfe0`).
pub(crate) fn compute_cover_rect(viewport: (i32, i32), img_w: i32, img_h: i32) -> RectI {
    let vw = viewport.0.max(1);
    let vh = viewport.1.max(1);
    let iw = img_w.max(1) as f32;
    let ih = img_h.max(1) as f32;
    let scale = (vw as f32 / iw).max(vh as f32 / ih);
    let draw_w = (iw * scale).round().max(1.0) as i32;
    let draw_h = (ih * scale).round().max(1.0) as i32;
    let draw_x = (vw - draw_w) / 2;
    let draw_y = (vh - draw_h) / 2;
    RectI::new(draw_x, draw_y, draw_w, draw_h)
}

const DOUBLE_CLICK_MS: u32 = 400;

const FACTION_BG_PATHS: [&str; 11] = [
    r"\UImage\门派背景图\小白.jpg",
    r"\UImage\门派背景图\少林.jpg",
    r"\UImage\门派背景图\武当.jpg",
    r"\UImage\门派背景图\峨嵋.jpg",
    r"\UImage\门派背景图\丐帮.jpg",
    r"\UImage\门派背景图\唐门.jpg",
    r"\UImage\门派背景图\杨门.jpg",
    r"\UImage\门派背景图\五毒.jpg",
    r"\UImage\门派背景图\昆仑.jpg",
    r"\UImage\门派背景图\明教.jpg",
    r"\UImage\门派背景图\翠烟.jpg",
];

const BODY_TYPE_TOOLTIPS: [&str; 4] = [
    "Nam tiêu chuẩn: Thân hình cân đối, phù hợp mọi môn phái.",
    "Nam khôi ngô: Thể chất cường tráng, uy mãnh oai phong.",
    "Nữ kiều diễm: Dáng vẻ thanh tú, linh hoạt uyển chuyển.",
    "Nữ khả ái: Dáng người nhỏ nhắn, nhanh nhẹn đáng yêu.",
];

/// Returns the legacy `.jpg` faction background path for `route`.
/// Maps `route` via canonical `jx2_protocol::bishop::route_to_faction` (`z_unpacked.exe 0x008fc978`).
#[must_use]
pub const fn faction_bg_path(route: u8) -> &'static str {
    let faction = route_to_faction(route) as usize;
    if faction < FACTION_BG_PATHS.len() {
        FACTION_BG_PATHS[faction]
    } else {
        FACTION_BG_PATHS[0]
    }
}

const ROW_OFFSET_X: i32 = 16;
const ROW_OFFSET_Y: i32 = 44;
const ROW_WIDTH: i32 = 160;
const ROW_HEIGHT: i32 = 24;
const ROW_STEP_X: i32 = 168;
const ROW_STEP_Y: i32 = 26;
const ROWS_PER_COLUMN: usize = 6;
const ROW_COLUMNS: usize = 2;
const ROLE_PAGE_SIZE: usize = 3;
const MAX_CREATE_ROLES: usize = 3;
const _: () = assert!(ROWS_PER_COLUMN * ROW_COLUMNS >= BISHOP_MAX_ROLES);

/// Formats a UNIX timestamp (seconds) as deterministic UTC `YYYY-M-D HH:MM`, or `""` when `0`.
pub fn format_role_timestamp(unix_secs: u32) -> String {
    if unix_secs == 0 {
        return String::new();
    }
    let secs = i64::from(unix_secs);
    let days = secs.div_euclid(86_400);
    let sec_of_day = secs.rem_euclid(86_400);
    let hour = sec_of_day / 3_600;
    let minute = (sec_of_day % 3_600) / 60;

    // Howard Hinnant's civil-from-days algorithm (UTC, proleptic Gregorian).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    format!("{year}-{month}-{day} {hour:02}:{minute:02}")
}

const ROLE_SELECT_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=220\n\
Top=140\n\
Width=360\n\
Height=280\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=16\n\
Top=12\n\
Width=328\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=SELECT ROLE\n\
\n\
[EnterBtn]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=16\n\
Top=200\n\
Width=140\n\
Height=32\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=ENTER WORLD\n\
Script=RoleEnter()\n\
\n\
[OpenCreateBtn]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=172\n\
Top=200\n\
Width=172\n\
Height=32\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=CREATE ROLE\n\
Script=RoleCreateOpen()\n\
\n\
[StatusText]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=16\n\
Top=242\n\
Width=328\n\
Height=24\n\
Font=12\n\
Color=255,255,255\n\
$Text=\n";

pub(crate) fn role_select_layout() -> LayoutDoc {
    parse_layout(ROLE_SELECT_INI, ROLE_SELECT_HASH)
}

const CREATE_ROLE_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=220\n\
Top=140\n\
Width=360\n\
Height=280\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=16\n\
Top=12\n\
Width=328\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=CREATE ROLE\n\
\n\
[RoleNameEdit]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=16\n\
Top=52\n\
Width=328\n\
Height=26\n\
Font=12\n\
Color=255,255,255\n\
MaxLen=31\n\
$Text=\n\
\n\
[CreateBtn]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=16\n\
Top=98\n\
Width=140\n\
Height=32\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=CREATE\n\
Script=RoleCreateSubmit()\n\
\n\
[BackBtn]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=172\n\
Top=98\n\
Width=120\n\
Height=32\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=BACK\n\
Script=RoleCreateBack()\n\
\n\
[StatusText]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=16\n\
Top=150\n\
Width=328\n\
Height=24\n\
Font=12\n\
Color=255,255,255\n\
$Text=\n";

pub(crate) fn create_role_layout() -> LayoutDoc {
    parse_layout(CREATE_ROLE_INI, CREATE_ROLE_HASH)
}

/// Shared row geometry used by both rendering and pointer left-click hit-testing.
pub fn row_rects(root_rect: RectI, count: usize) -> Vec<RectI> {
    (0..count)
        .map(|idx| {
            let column = (idx / ROWS_PER_COLUMN) as i32;
            let row = (idx % ROWS_PER_COLUMN) as i32;
            RectI::new(
                root_rect.x + ROW_OFFSET_X + column * ROW_STEP_X,
                root_rect.y + ROW_OFFSET_Y + row * ROW_STEP_Y,
                ROW_WIDTH,
                ROW_HEIGHT,
            )
        })
        .collect()
}

/// Decoded Bishop role-list selection and enter-world state paired with `ROLE_SELECT_HASH`.
#[derive(Debug, Default)]
pub struct RoleSelectScreen {
    roles: Vec<BishopRoleEntry>,
    selected_name: Option<String>,
    scroll_offset: usize,
    hovered_slot: Option<usize>,
    last_virtual_click_ms: Option<u32>,
    body_type: usize,
    selected_city: u8,
    selected_appearance: u8,
    pending_enter: bool,
    pending_delete: bool,
    status: String,
    pending_create: bool,
    create_status: String,
}

impl RoleSelectScreen {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn roles(&self) -> &[BishopRoleEntry] {
        &self.roles
    }

    pub fn selected_name(&self) -> Option<&str> {
        self.selected_name.as_deref()
    }

    pub fn selected_role(&self) -> Option<&BishopRoleEntry> {
        let name = self.selected_name.as_deref()?;
        self.roles.iter().find(|r| r.name_str() == Some(name))
    }

    pub fn is_pending_enter(&self) -> bool {
        self.pending_enter
    }

    pub fn is_pending_create(&self) -> bool {
        self.pending_create
    }

    pub fn is_pending_delete(&self) -> bool {
        self.pending_delete
    }

    pub fn can_open_create(&self) -> bool {
        self.roles.len() < MAX_CREATE_ROLES
            && !self.pending_enter
            && !self.pending_create
            && !self.pending_delete
    }

    pub fn body_type(&self) -> u8 {
        self.body_type as u8
    }

    pub fn scroll_offset(&self) -> usize {
        self.scroll_offset
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn create_status(&self) -> &str {
        &self.create_status
    }

    pub fn set_roles(&mut self, roles: Vec<BishopRoleEntry>) {
        self.roles = roles;
        self.scroll_offset = 0;
        let still_present = self.selected_name.as_deref().is_some_and(|selected| {
            self.roles
                .iter()
                .any(|role| role.name_str() == Some(selected))
        });
        if !still_present {
            self.selected_name = self
                .roles
                .first()
                .and_then(|role| role.name_str())
                .map(str::to_string);
        }
    }

    pub fn select_slot(&mut self, slot: usize) -> bool {
        if self.pending_enter || self.pending_delete {
            return false;
        }
        let Some(role) = self.roles.get(self.scroll_offset + slot) else {
            return false;
        };
        let Some(name) = role.name_str() else {
            return false;
        };
        self.selected_name = Some(name.to_string());
        true
    }

    pub fn scroll(&mut self, delta_pages: isize) {
        if self.roles.len() <= ROLE_PAGE_SIZE {
            self.scroll_offset = 0;
            return;
        }
        let max_offset = ((self.roles.len().saturating_sub(1)) / ROLE_PAGE_SIZE) * ROLE_PAGE_SIZE;
        let step = delta_pages.saturating_mul(ROLE_PAGE_SIZE as isize);
        self.scroll_offset =
            (self.scroll_offset as isize + step).clamp(0, max_offset as isize) as usize;
    }

    pub fn set_body_type(&mut self, body_type: usize) {
        self.body_type = body_type.min(3);
    }

    // TODO(FEAT-23-STAGE2): wire city/appearance buttons in host.rs to RoleSelectScreen::set_create_city/set_create_appearance.
    pub fn set_create_city(&mut self, city: u8) {
        self.selected_city = city;
    }

    // TODO(FEAT-23-STAGE2): wire appearance selector in host.rs.
    pub fn set_create_appearance(&mut self, appearance: u8) {
        self.selected_appearance = appearance;
    }

    pub fn create_params(&self) -> [u8; 3] {
        [
            self.body_type(),
            self.selected_city,
            self.selected_appearance,
        ]
    }

    /// Records a click on `VirtualBtn`; returns `true` on double-click within `DOUBLE_CLICK_MS`.
    pub fn handle_virtual_btn_click(&mut self, now_ms: u32) -> bool {
        if let Some(prev_ms) = self.last_virtual_click_ms {
            if now_ms.wrapping_sub(prev_ms) <= DOUBLE_CLICK_MS {
                self.last_virtual_click_ms = None;
                return true;
            }
        }
        self.last_virtual_click_ms = Some(now_ms);
        false
    }

    // TODO(FEAT-23-STAGE2): invoke update_hover from host.rs MouseMove handling on role select.
    /// Updates `ImgHover` position over `Player0..2` for `pos`.
    pub fn update_hover(&mut self, screen: &mut OpenScreen, pos: PointI) -> Option<usize> {
        let mut hovered = None;
        for slot in 0..ROLE_PAGE_SIZE {
            if self.roles.get(self.scroll_offset + slot).is_none() {
                continue;
            }
            if let Some(pid) = screen.tree.find(&format!("Player{slot}")) {
                if let Some(w) = screen.tree.widget(pid) {
                    if w.absolute.contains(pos) {
                        hovered = Some(slot);
                        break;
                    }
                }
            }
        }
        self.hovered_slot = hovered;
        if let Some(hover_id) = screen.tree.find("ImgHover") {
            let player_rect = hovered
                .and_then(|slot| screen.tree.find(&format!("Player{slot}")))
                .and_then(|pid| screen.tree.widget(pid))
                .map(|w| w.local);
            let mut moved = false;
            if let Some(widget) = screen.tree.widget_mut(hover_id) {
                match player_rect {
                    Some(rect) => {
                        widget.local = rect;
                        widget.flags.set(WidgetFlags::HIDDEN, false);
                        moved = true;
                    }
                    None => widget.flags.set(WidgetFlags::HIDDEN, true),
                }
            }
            if moved {
                screen.tree.reflow();
            }
        }
        hovered
    }

    // TODO(FEAT-23-STAGE2): wire SCRIPT_ROLE_TRANSFER in host.rs to RoleSelectScreen::request_transfer.
    pub fn request_transfer(&mut self) -> bool {
        if self.selected_role().is_none() || self.pending_enter || self.pending_delete {
            return false;
        }
        self.status = "ROLE TRANSFER NOT AVAILABLE".into();
        true
    }

    pub fn selected_deletable_role(&self) -> Option<String> {
        if self.pending_enter || self.pending_create || self.pending_delete {
            return None;
        }
        let selected = self.selected_name.as_deref()?;
        self.roles
            .iter()
            .any(|role| role.name_str() == Some(selected))
            .then(|| selected.to_string())
    }

    pub fn begin_delete(&mut self, role_name: &str) -> bool {
        if self.pending_enter || self.pending_create || self.pending_delete {
            return false;
        }
        if !self
            .roles
            .iter()
            .any(|role| role.name_str() == Some(role_name))
        {
            return false;
        }
        self.pending_delete = true;
        self.status = "DELETING ROLE...".into();
        true
    }

    pub fn on_role_deleted(&mut self, role_name: &str) -> bool {
        self.pending_delete = false;
        self.status.clear();
        let Some(pos) = self
            .roles
            .iter()
            .position(|role| role.name_str() == Some(role_name))
        else {
            return false;
        };
        self.roles.remove(pos);
        self.scroll_offset = 0;
        self.selected_name = self
            .roles
            .first()
            .and_then(|role| role.name_str())
            .map(str::to_string);
        true
    }

    pub fn on_delete_failed(&mut self, message: &str) {
        self.pending_delete = false;
        self.status = message.to_string();
    }

    pub fn select_at(&mut self, root_rect: RectI, pos: PointI) -> bool {
        if self.pending_enter || self.pending_delete {
            return false;
        }
        for (role, rect) in self
            .roles
            .iter()
            .zip(row_rects(root_rect, self.roles.len()))
        {
            if rect.contains(pos) {
                let Some(name) = role.name_str() else {
                    return false;
                };
                self.selected_name = Some(name.to_string());
                return true;
            }
        }
        false
    }

    pub fn try_begin_enter(&mut self) -> Option<String> {
        if self.pending_enter || self.pending_delete || self.roles.is_empty() {
            return None;
        }
        let selected = self.selected_name.as_deref()?;
        let Some(role) = self
            .roles
            .iter()
            .find(|role| role.name_str() == Some(selected))
        else {
            self.selected_name = None;
            return None;
        };
        if role.is_frozen() {
            self.status = "ROLE IS FROZEN".into();
            return None;
        }
        let name = selected.to_string();
        self.pending_enter = true;
        self.status = "ENTERING WORLD...".into();
        Some(name)
    }

    pub fn on_enter_failed(&mut self, message: &str) {
        self.pending_enter = false;
        self.status = message.to_string();
    }

    pub fn on_enter_succeeded(&mut self) {
        self.pending_enter = false;
        self.status = "ENTER WORLD READY".into();
    }

    pub fn on_create_open(&mut self) {
        self.pending_create = false;
        self.create_status.clear();
    }

    pub fn try_begin_create(&mut self, name: &str) -> Result<String, String> {
        if self.roles.len() >= MAX_CREATE_ROLES
            || self.pending_enter
            || self.pending_create
            || self.pending_delete
        {
            return Err(self.create_status.clone());
        }
        if let Err(err) = BishopCreateRoleRequest::with_params(name, self.create_params()) {
            let msg = err.to_string();
            self.create_status = msg.clone();
            return Err(msg);
        }
        self.pending_create = true;
        self.create_status = "CREATING ROLE...".into();
        Ok(name.to_string())
    }

    pub fn on_create_failed(&mut self, message: &str) {
        self.pending_create = false;
        self.create_status = message.to_string();
    }

    pub fn on_role_created(&mut self, name: &str) {
        self.pending_create = false;
        self.create_status.clear();
        let mut entry_name = [0u8; BISHOP_ROLE_NAME_SIZE];
        let bytes = name.as_bytes();
        let len = bytes.len().min(BISHOP_ROLE_NAME_SIZE - 1);
        entry_name[..len].copy_from_slice(&bytes[..len]);
        let mut raw = [0u8; BISHOP_ROLE_ENTRY_SIZE];
        raw[..BISHOP_ROLE_NAME_SIZE].copy_from_slice(&entry_name);
        raw[0x20] = self.body_type();
        self.roles.push(BishopRoleEntry {
            name: entry_name,
            raw,
        });
        self.selected_name = Some(name.to_string());
    }

    pub fn sync_widgets(&self, screen: &mut OpenScreen) {
        for status_name in ["StatusText", "LifeTime"] {
            if let Some(id) = screen.tree.find(status_name) {
                if let Some(widget) = screen.tree.widget_mut(id) {
                    widget
                        .props
                        .insert("$Text", RawValue::text(self.status.as_str()));
                }
            }
        }
        let enter_disabled = self.roles.is_empty()
            || self.selected_name.is_none()
            || self.pending_enter
            || self.pending_delete;
        for name in ["EnterBtn", "Ok"] {
            if let Some(id) = screen.tree.find(name) {
                if let Some(widget) = screen.tree.widget_mut(id) {
                    widget.flags.set(WidgetFlags::DISABLED, enter_disabled);
                }
            }
        }
        if let Some(id) = screen.tree.find("Del") {
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget.flags.set(WidgetFlags::DISABLED, enter_disabled);
            }
        }
        for name in ["OpenCreateBtn", "New"] {
            if let Some(id) = screen.tree.find(name) {
                if let Some(widget) = screen.tree.widget_mut(id) {
                    widget.flags.set(
                        WidgetFlags::DISABLED,
                        self.roles.len() >= MAX_CREATE_ROLES
                            || self.pending_enter
                            || self.pending_create
                            || self.pending_delete,
                    );
                }
            }
        }
        let hide_scroll = self.roles.len() <= ROLE_PAGE_SIZE;
        for name in ["ScrollUp", "ScrollDown"] {
            if let Some(id) = screen.tree.find(name) {
                if let Some(widget) = screen.tree.widget_mut(id) {
                    widget.flags.set(WidgetFlags::HIDDEN, hide_scroll);
                }
            }
        }
        let mut selected_slot: Option<usize> = None;
        for slot in 0..ROLE_PAGE_SIZE {
            let role = self.roles.get(self.scroll_offset + slot);
            let name_text = role.and_then(|r| r.name_str()).unwrap_or("");
            let is_selected = role
                .and_then(|r| r.name_str())
                .is_some_and(|n| self.selected_name.as_deref() == Some(n));
            if is_selected {
                selected_slot = Some(slot);
            }
            if let Some(id) = screen.tree.find(&format!("RoleIndex{slot}")) {
                screen.set_button_checked(id, is_selected);
                if let Some(widget) = screen.tree.widget_mut(id) {
                    widget.props.insert(
                        "$Label",
                        RawValue::text((self.scroll_offset + slot + 1).to_string()),
                    );
                }
            }
            if let Some(id) = screen.tree.find(&format!("Name{slot}")) {
                if let Some(widget) = screen.tree.widget_mut(id) {
                    widget.props.insert("$Text", RawValue::text(name_text));
                    widget.flags.set(WidgetFlags::HIDDEN, role.is_none());
                }
            }
            if let Some(id) = screen.tree.find(&format!("Level{slot}")) {
                if let Some(widget) = screen.tree.widget_mut(id) {
                    let level_text = role
                        .map(|r| format!("{}\ncấp {}", route_name(r.route()), r.level()))
                        .unwrap_or_default();
                    widget.props.insert("$Text", RawValue::text(level_text));
                    widget.flags.set(WidgetFlags::HIDDEN, role.is_none());
                }
            }
            if let Some(id) = screen.tree.find(&format!("LoginOrDeleteTime{slot}")) {
                if let Some(widget) = screen.tree.widget_mut(id) {
                    let time_text = role
                        .map(|r| format_role_timestamp(r.last_login_time()))
                        .unwrap_or_default();
                    widget.props.insert("$Text", RawValue::text(time_text));
                    widget.flags.set(WidgetFlags::HIDDEN, role.is_none());
                }
            }
            if let Some(id) = screen.tree.find(&format!("Freeze{slot}")) {
                if let Some(widget) = screen.tree.widget_mut(id) {
                    widget.flags.set(
                        WidgetFlags::HIDDEN,
                        !role.is_some_and(BishopRoleEntry::is_frozen),
                    );
                }
            }
        }
        let selected_pending_delete = self
            .selected_role()
            .is_some_and(BishopRoleEntry::is_pending_delete);
        if let Some(id) = screen.tree.find("SelDeleteRoleTip") {
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget
                    .flags
                    .set(WidgetFlags::HIDDEN, !selected_pending_delete);
            }
        }
        if let Some(id) = screen.tree.find("ImgBg") {
            let role_route = self.selected_role().map(|role| role.route());
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget.flags.set(WidgetFlags::PENETRABLE, true);
                widget.flags.set(WidgetFlags::INTERACTIVE, false);
                match role_route {
                    Some(route) => {
                        let path = faction_bg_path(route);
                        let value = match jx2_text::utf8_to_gbk(path) {
                            Some(gbk) => RawValue::raw(gbk),
                            None => RawValue::text(path),
                        };
                        widget.props.insert("Image", value);
                        widget.props.insert("Stretch", RawValue::text("1"));
                        widget.flags.set(WidgetFlags::HIDDEN, false);
                    }
                    None => {
                        widget.flags.set(WidgetFlags::HIDDEN, true);
                    }
                }
            }
        }
        if let Some(id) = screen.tree.find("Transfer") {
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget.flags.set(WidgetFlags::DISABLED, enter_disabled);
            }
        }
        if let Some(sel_id) = screen.tree.find("ImgSelected") {
            let player_rect = selected_slot
                .and_then(|slot| screen.tree.find(&format!("Player{slot}")))
                .and_then(|pid| screen.tree.widget(pid))
                .map(|w| w.local);
            let mut moved = false;
            if let Some(widget) = screen.tree.widget_mut(sel_id) {
                match player_rect {
                    Some(rect) => {
                        widget.local = rect;
                        widget.flags.set(WidgetFlags::HIDDEN, false);
                        moved = true;
                    }
                    None => {
                        widget.flags.set(WidgetFlags::HIDDEN, true);
                    }
                }
            }
            if moved {
                screen.tree.reflow();
            }
        }
    }

    pub fn sync_create_widgets(&self, screen: &mut OpenScreen) {
        for status_name in ["StatusText", "LifeTime"] {
            if let Some(id) = screen.tree.find(status_name) {
                if let Some(widget) = screen.tree.widget_mut(id) {
                    widget
                        .props
                        .insert("$Text", RawValue::text(self.create_status.as_str()));
                }
            }
        }
        for (idx, name) in ["ManNormal", "ManStrong", "WomanSexy", "WomanAmoretto"]
            .iter()
            .enumerate()
        {
            if let Some(id) = screen.tree.find(name) {
                screen.set_button_checked(id, self.body_type == idx);
                if let Some(widget) = screen.tree.widget_mut(id) {
                    widget
                        .props
                        .insert("$Tip", RawValue::text(BODY_TYPE_TOOLTIPS[idx]));
                }
            }
        }
        if let Some(id) = screen.tree.find("OnSelBgImg") {
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget.props.insert(
                    "$Tip",
                    RawValue::text(BODY_TYPE_TOOLTIPS[self.body_type.min(3)]),
                );
            }
        }
        for name in ["CreateBtn", "BackBtn", "OK", "Cancel"] {
            if let Some(id) = screen.tree.find(name) {
                if let Some(widget) = screen.tree.widget_mut(id) {
                    widget.flags.set(WidgetFlags::DISABLED, self.pending_create);
                }
            }
        }
        screen.closable = !self.pending_create;
    }

    pub(crate) fn draw_create_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        viewport: (i32, i32),
    ) {
        if has_legacy_sprite(screen) {
            return;
        }
        let _ = prepend_panel_background(
            screen,
            part,
            viewport,
            [20, 24, 34, 255],
            [120, 130, 150, 255],
        );
    }

    pub(crate) fn draw_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        viewport: (i32, i32),
    ) {
        if has_legacy_sprite(screen) {
            return;
        }
        let Some((root_rect, panel_clip)) = prepend_panel_background(
            screen,
            part,
            viewport,
            [20, 24, 34, 224],
            [120, 130, 150, 255],
        ) else {
            return;
        };

        for (role, rect) in self
            .roles
            .iter()
            .zip(row_rects(root_rect, self.roles.len()))
        {
            let scissor = rect.intersect(&panel_clip);
            if scissor.is_empty() {
                continue;
            }
            let name = role.name_str();
            let is_selected = self.selected_name.is_some() && self.selected_name.as_deref() == name;
            let (fill, border) = if is_selected {
                ([56, 86, 132, 235], [255, 216, 128, 255])
            } else {
                ([30, 36, 48, 220], [82, 92, 112, 255])
            };
            append_solid_box(part, screen.root, rect, fill, border, scissor);
            part.items.push(DrawItem::Text(UiTextCmd {
                widget: screen.root,
                text: Arc::from(name.unwrap_or("<binary>")),
                font: 12,
                color: if is_selected {
                    [255, 240, 192]
                } else {
                    [240, 240, 240]
                },
                border: None,
                rect,
                h_align: 0,
                v_align: 1,
                multiline: false,
                row_space: 0,
                scissor,
            }));
            part.stats.texts += 1;
        }
    }
}

pub(crate) fn prepend_panel_background(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    fill: [u8; 4],
    border: [u8; 4],
) -> Option<(RectI, RectI)> {
    prepend_panel_and_edit_backgrounds(screen, part, viewport, fill, border, &[])
}

pub(crate) fn panel_clip_rect(screen: &OpenScreen, viewport: (i32, i32)) -> Option<(RectI, RectI)> {
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }

    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    (!panel_clip.is_empty()).then_some((root.absolute, panel_clip))
}

pub(crate) fn prepend_panel_and_edit_backgrounds(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    fill: [u8; 4],
    border: [u8; 4],
    edit_names: &[&str],
) -> Option<(RectI, RectI)> {
    let (root, panel_clip) = panel_clip_rect(screen, viewport)?;
    let mut bg = DrawList::default();
    append_solid_box(&mut bg, screen.root, root, fill, border, panel_clip);
    for name in edit_names {
        let Some(widget) = screen.tree.find(name).and_then(|id| screen.tree.widget(id)) else {
            continue;
        };
        let clip = widget
            .absolute
            .intersect(&widget.clip)
            .intersect(&panel_clip);
        if clip.is_empty() || widget.flags.contains(WidgetFlags::HIDDEN) {
            continue;
        }
        append_solid_box(
            &mut bg,
            widget.id,
            widget.absolute,
            [12, 16, 24, 255],
            [96, 112, 140, 255],
            clip,
        );
    }
    // The shell has already emitted widget text and carets.
    part.items.splice(0..0, bg.items);
    part.stats.quads += bg.stats.quads;
    Some((root, panel_clip))
}

pub(crate) fn has_legacy_sprite(screen: &OpenScreen) -> bool {
    screen.tree.arena().iter().any(|widget| {
        widget
            .props
            .get_text("Image")
            .is_some_and(|path| !path.trim().is_empty())
    })
}

fn reparent_roots_under(screen: &mut OpenScreen, root_name: &str) {
    reparent_roots_under_except(screen, root_name, &[]);
}

fn reparent_roots_under_except(screen: &mut OpenScreen, root_name: &str, exclude: &[&str]) {
    let Some(root_id) = screen.tree.find(root_name) else {
        return;
    };
    let siblings: Vec<_> = screen
        .tree
        .roots()
        .iter()
        .copied()
        .filter(|&id| {
            id != root_id
                && !screen
                    .tree
                    .widget(id)
                    .is_some_and(|w| exclude.iter().any(|name| w.name.eq_ignore_ascii_case(name)))
        })
        .collect();
    let mut changed = false;
    for child in siblings {
        if screen
            .tree
            .reparent(child, root_id, ReparentFrame::ParentCoordinates)
        {
            changed = true;
        }
    }
    if changed {
        screen.tree.reflow();
    }
}

pub(crate) fn bind_legacy_role_select_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_ROLE_SELECT_HASH {
        return;
    }
    reparent_roots_under_except(screen, "SelRole", &["ImgBg"]);
    for (slot, script) in [
        (0, SCRIPT_ROLE_SLOT_0),
        (1, SCRIPT_ROLE_SLOT_1),
        (2, SCRIPT_ROLE_SLOT_2),
    ] {
        bind_legacy_widget(
            screen,
            &format!("Player{slot}"),
            WndClass::WndButton,
            Some(script),
        );
        bind_legacy_widget(
            screen,
            &format!("RoleIndex{slot}"),
            WndClass::WndLabeledBtn,
            Some(script),
        );
        for prefix in ["Name", "Level", "LoginOrDeleteTime", "Freeze"] {
            let name = format!("{prefix}{slot}");
            bind_legacy_widget(screen, &name, WndClass::WndText, None);
            hide_legacy_widget(screen, &name);
        }
        // Keep Level0..2 to two lines above LoginOrDeleteTime; see docs/evidence/role-select-wire-and-3d-preview.md.
        let level_name = format!("Level{slot}");
        let login_name = format!("LoginOrDeleteTime{slot}");
        if let (Some(level_id), Some(login_id)) =
            (screen.tree.find(&level_name), screen.tree.find(&login_name))
        {
            let login_y = screen.tree.widget(login_id).map(|w| w.local.y);
            if let Some(w) = screen.tree.widget_mut(level_id) {
                w.props.insert("MultiLine", RawValue::text("0"));
                if let Some(login_y) = login_y {
                    let room = (login_y - w.local.y).max(1);
                    w.local.height = w.local.height.min(room);
                }
            }
        }
        hide_legacy_widget(screen, &format!("RoleTransfer{slot}"));
    }
    for name in [
        "LifeTime",
        "SelDeleteRoleTip",
        "RefuseLogin",
        "RefuseRole0",
        "RefuseRole1",
        "RefuseRole2",
    ] {
        bind_legacy_widget(screen, name, WndClass::WndText, None);
    }
    bind_legacy_widget(
        screen,
        "ScrollUp",
        WndClass::WndButton,
        Some(SCRIPT_ROLE_SCROLL_UP),
    );
    bind_legacy_widget(
        screen,
        "ScrollDown",
        WndClass::WndButton,
        Some(SCRIPT_ROLE_SCROLL_DOWN),
    );
    bind_legacy_widget(screen, "Ok", WndClass::WndButton, Some(SCRIPT_ROLE_ENTER));
    bind_legacy_widget(
        screen,
        "Cancel",
        WndClass::WndButton,
        Some(SCRIPT_ROLE_SELECT_CANCEL),
    );
    bind_legacy_widget(
        screen,
        "New",
        WndClass::WndButton,
        Some(SCRIPT_ROLE_CREATE_OPEN),
    );
    bind_legacy_widget(screen, "Del", WndClass::WndButton, Some(SCRIPT_ROLE_DELETE));
    bind_legacy_widget(
        screen,
        "Transfer",
        WndClass::WndButton,
        Some(SCRIPT_ROLE_TRANSFER),
    );
    // Bind VirtualBtn to double-click tracking token instead of SCRIPT_ROLE_ENTER so a single click never enters the world.
    bind_legacy_widget(
        screen,
        "VirtualBtn",
        WndClass::WndButton,
        Some(SCRIPT_ROLE_VIRTUAL_CLICK),
    );
    bind_legacy_widget(screen, "ImgBg", WndClass::WndImage, None);
    if let Some(id) = screen.tree.find("ImgBg") {
        if let Some(widget) = screen.tree.widget_mut(id) {
            widget.flags.set(WidgetFlags::PENETRABLE, true);
            widget.flags.set(WidgetFlags::INTERACTIVE, false);
            widget.flags.set(WidgetFlags::HIDDEN, true);
            widget.props.insert("Stretch", RawValue::text("1"));
        }
    }
    bind_legacy_widget(
        screen,
        "btnTurnLeft",
        WndClass::WndButton,
        Some(SCRIPT_ROLE_TURN_LEFT),
    );
    bind_legacy_widget(
        screen,
        "btnTurnRight",
        WndClass::WndButton,
        Some(SCRIPT_ROLE_TURN_RIGHT),
    );
    for hidden_name in ["ImgHover", "ImgSelected", "PicFrame", "SelDeleteRoleTip"] {
        hide_legacy_widget(screen, hidden_name);
    }
    screen.tree.reflow();
}

pub(crate) fn bind_legacy_create_role_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_CREATE_ROLE_HASH {
        return;
    }
    reparent_roots_under(screen, "NewPlayer");
    bind_legacy_widget(screen, "Name", WndClass::WndEdit, None);
    if let Some(id) = screen.tree.find("Name") {
        screen.clear_edit(id);
    }
    bind_legacy_widget(screen, "LifeTime", WndClass::WndText, None);
    bind_legacy_widget(
        screen,
        "OK",
        WndClass::WndButton,
        Some(SCRIPT_ROLE_CREATE_SUBMIT),
    );
    bind_legacy_widget(
        screen,
        "Cancel",
        WndClass::WndButton,
        Some(SCRIPT_ROLE_CREATE_BACK),
    );
    for (name, script) in [
        ("ManNormal", SCRIPT_ROLE_BODY_0),
        ("ManStrong", SCRIPT_ROLE_BODY_1),
        ("WomanSexy", SCRIPT_ROLE_BODY_2),
        ("WomanAmoretto", SCRIPT_ROLE_BODY_3),
        ("btnTurnLeft", SCRIPT_ROLE_TURN_LEFT),
        ("btnTurnRight", SCRIPT_ROLE_TURN_RIGHT),
    ] {
        bind_legacy_widget(screen, name, WndClass::WndButton, Some(script));
    }
    for hidden_name in [
        "PicFrame",
        "OnSelBgImg",
        "btnAgreeMent",
        "txtAgreeMent",
        "btnYHXY",
    ] {
        hide_legacy_widget(screen, hidden_name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::{DawnUiShell, LayoutLoader};

    #[test]
    fn virtual_btn_binds_double_click_script_and_img_bg_uses_gbk() {
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![parse_layout(
                b"[SelRole]\n._WndType=WndWindow\nLeft=224\nTop=166\nWidth=800\nHeight=1024\n\
                  [ImgBg]\n._WndType=WndImage\nLeft=0\nTop=0\nWidth=1280\nHeight=800\nImageWidth=1280\nImageHeight=800\n\
                  [VirtualBtn]\n._WndType=WndButton\n._Parent=SelRole\nLeft=10\nTop=10\nWidth=100\nHeight=100\n",
                LEGACY_ROLE_SELECT_HASH,
            )]),
            (1024, 768),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_ROLE_SELECT_HASH));
        let screen = &mut shell.screens_mut()[0];
        bind_legacy_role_select_widgets(screen);
        let vbtn_id = screen.tree.find("VirtualBtn").expect("VirtualBtn");
        assert_eq!(
            screen
                .tree
                .widget(vbtn_id)
                .unwrap()
                .props
                .get_text("Script")
                .as_deref(),
            Some(SCRIPT_ROLE_VIRTUAL_CLICK)
        );
        assert_ne!(SCRIPT_ROLE_VIRTUAL_CLICK, SCRIPT_ROLE_ENTER);

        let bg_id = screen.tree.find("ImgBg").expect("ImgBg");
        let bg_before = screen.tree.widget(bg_id).unwrap();
        assert_eq!(
            bg_before.parent, None,
            "ImgBg must stay independent of SelRole"
        );
        assert!(bg_before.flags.contains(WidgetFlags::PENETRABLE));
        assert!(bg_before.flags.contains(WidgetFlags::HIDDEN));

        let mut role_sel = RoleSelectScreen::new();
        role_sel.sync_widgets(screen);
        assert!(screen
            .tree
            .widget(bg_id)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));

        let mut raw = [0u8; BISHOP_ROLE_ENTRY_SIZE];
        raw[..4].copy_from_slice(b"Hero");
        raw[0x22] = 5;
        role_sel.set_roles(vec![BishopRoleEntry {
            name: *b"Hero\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
            raw,
        }]);
        role_sel.sync_widgets(screen);
        let bg_after = screen.tree.widget(bg_id).unwrap();
        let expected_gbk = jx2_text::utf8_to_gbk(faction_bg_path(5)).expect("gbk");
        assert!(!bg_after.flags.contains(WidgetFlags::HIDDEN));
        assert_eq!(
            bg_after.props.get("Image"),
            Some(&RawValue::raw(expected_gbk))
        );
        assert_eq!(bg_after.props.get_text("Stretch").as_deref(), Some("1"));
        assert_eq!(bg_after.absolute, RectI::new(0, 0, 1280, 800));
    }

    #[test]
    fn compute_cover_rect_scales_and_centers_aspect_preserving() {
        assert_eq!(
            compute_cover_rect((1024, 768), 1280, 800),
            RectI::new(-102, 0, 1229, 768)
        );
        assert_eq!(
            compute_cover_rect((1920, 1080), 1280, 800),
            RectI::new(0, -60, 1920, 1200)
        );
    }
}
