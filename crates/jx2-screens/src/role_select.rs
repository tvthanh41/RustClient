use std::sync::Arc;

use jx2_protocol::bishop::{
    BishopCreateRoleRequest, BishopRoleEntry, BISHOP_MAX_ROLES, BISHOP_ROLE_ENTRY_SIZE,
    BISHOP_ROLE_NAME_SIZE,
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

const ROW_OFFSET_X: i32 = 16;
const ROW_OFFSET_Y: i32 = 44;
const ROW_WIDTH: i32 = 160;
const ROW_HEIGHT: i32 = 24;
const ROW_STEP_X: i32 = 168;
const ROW_STEP_Y: i32 = 26;
const ROWS_PER_COLUMN: usize = 6;
const ROW_COLUMNS: usize = 2;
const _: () = assert!(ROWS_PER_COLUMN * ROW_COLUMNS >= BISHOP_MAX_ROLES);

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
    body_type: usize,
    pending_enter: bool,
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

    pub fn is_pending_enter(&self) -> bool {
        self.pending_enter
    }

    pub fn is_pending_create(&self) -> bool {
        self.pending_create
    }

    pub fn can_open_create(&self) -> bool {
        self.roles.is_empty() && !self.pending_enter && !self.pending_create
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
        if let Some(selected) = self.selected_name.as_deref() {
            let still_present = self
                .roles
                .iter()
                .any(|role| role.name_str() == Some(selected));
            if !still_present {
                self.selected_name = None;
            }
        }
    }

    pub fn select_slot(&mut self, slot: usize) -> bool {
        if self.pending_enter {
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

    pub fn scroll(&mut self, delta: isize) {
        if self.roles.len() <= 3 {
            self.scroll_offset = 0;
            return;
        }
        let max_offset = self.roles.len() - 3;
        self.scroll_offset =
            (self.scroll_offset as isize + delta).clamp(0, max_offset as isize) as usize;
    }

    pub fn set_body_type(&mut self, body_type: usize) {
        self.body_type = body_type.min(3);
    }

    pub fn on_delete_requested(&mut self) {
        self.status = "DELETE ROLE NOT SUPPORTED".into();
    }

    pub fn select_at(&mut self, root_rect: RectI, pos: PointI) -> bool {
        if self.pending_enter {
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
        if self.pending_enter || self.roles.is_empty() {
            return None;
        }
        let selected = self.selected_name.as_deref()?;
        if !self
            .roles
            .iter()
            .any(|role| role.name_str() == Some(selected))
        {
            self.selected_name = None;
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
        if !self.roles.is_empty() || self.pending_enter || self.pending_create {
            return Err(self.create_status.clone());
        }
        if let Err(err) = BishopCreateRoleRequest::new(name) {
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
        self.roles.push(BishopRoleEntry {
            name: entry_name,
            raw: [0u8; BISHOP_ROLE_ENTRY_SIZE],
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
        for name in ["EnterBtn", "Ok"] {
            if let Some(id) = screen.tree.find(name) {
                if let Some(widget) = screen.tree.widget_mut(id) {
                    widget.flags.set(WidgetFlags::DISABLED, self.pending_enter);
                }
            }
        }
        if let Some(id) = screen.tree.find("Del") {
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget.flags.set(
                    WidgetFlags::DISABLED,
                    self.roles.is_empty() || self.selected_name.is_none() || self.pending_enter,
                );
            }
        }
        for name in ["OpenCreateBtn", "New"] {
            if let Some(id) = screen.tree.find(name) {
                if let Some(widget) = screen.tree.widget_mut(id) {
                    widget.flags.set(
                        WidgetFlags::DISABLED,
                        !self.roles.is_empty() || self.pending_enter || self.pending_create,
                    );
                }
            }
        }
        let mut selected_slot: Option<usize> = None;
        for slot in 0..3 {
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
            }
            if let Some(id) = screen.tree.find(&format!("Name{slot}")) {
                if let Some(widget) = screen.tree.widget_mut(id) {
                    widget.props.insert("$Text", RawValue::text(name_text));
                    widget.flags.set(WidgetFlags::HIDDEN, role.is_none());
                }
            }
            for prefix in ["Level", "LoginOrDeleteTime"] {
                if let Some(id) = screen.tree.find(&format!("{prefix}{slot}")) {
                    if let Some(widget) = screen.tree.widget_mut(id) {
                        if role.is_none() {
                            widget.props.insert("$Text", RawValue::text(""));
                        }
                        widget.flags.set(WidgetFlags::HIDDEN, role.is_none());
                    }
                }
            }
            if let Some(id) = screen.tree.find(&format!("Freeze{slot}")) {
                if let Some(widget) = screen.tree.widget_mut(id) {
                    widget.flags.set(WidgetFlags::HIDDEN, true);
                }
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
    let Some(root_id) = screen.tree.find(root_name) else {
        return;
    };
    let siblings: Vec<_> = screen
        .tree
        .roots()
        .iter()
        .copied()
        .filter(|&id| id != root_id)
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
    reparent_roots_under(screen, "SelRole");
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
    bind_legacy_widget(screen, "Transfer", WndClass::WndButton, None);
    for hidden_name in ["ImgHover", "ImgSelected", "PicFrame", "SelDeleteRoleTip"] {
        hide_legacy_widget(screen, hidden_name);
    }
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
