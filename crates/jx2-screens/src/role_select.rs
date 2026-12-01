use std::sync::Arc;

use jx2_protocol::bishop::{
    BishopCreateRoleRequest, BishopRoleEntry, BISHOP_MAX_ROLES, BISHOP_ROLE_ENTRY_SIZE,
    BISHOP_ROLE_NAME_SIZE,
};
use jx2_ui::layout::RawValue;
use jx2_ui::render::append_solid_box;
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{parse_layout, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RectI, UiTextCmd};

pub const ROLE_SELECT_HASH: u32 = 0x4A58_3508;
pub const CREATE_ROLE_HASH: u32 = 0x4A58_3509;

pub(crate) const SCRIPT_ROLE_ENTER: &str = "RoleEnter()";
pub(crate) const SCRIPT_ROLE_CREATE_OPEN: &str = "RoleCreateOpen()";
pub(crate) const SCRIPT_ROLE_CREATE_BACK: &str = "RoleCreateBack()";
pub(crate) const SCRIPT_ROLE_CREATE_SUBMIT: &str = "RoleCreateSubmit()";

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
        if let Some(id) = screen.tree.find("StatusText") {
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget
                    .props
                    .insert("$Text", RawValue::text(self.status.as_str()));
            }
        }
        if let Some(id) = screen.tree.find("EnterBtn") {
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget.flags.set(WidgetFlags::DISABLED, self.pending_enter);
            }
        }
        if let Some(id) = screen.tree.find("OpenCreateBtn") {
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget.flags.set(
                    WidgetFlags::DISABLED,
                    !self.roles.is_empty() || self.pending_enter || self.pending_create,
                );
            }
        }
    }

    pub fn sync_create_widgets(&self, screen: &mut OpenScreen) {
        if let Some(id) = screen.tree.find("StatusText") {
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget
                    .props
                    .insert("$Text", RawValue::text(self.create_status.as_str()));
            }
        }
        for name in ["CreateBtn", "BackBtn"] {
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
