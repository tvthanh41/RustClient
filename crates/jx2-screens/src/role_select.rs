use std::sync::Arc;

use jx2_protocol::bishop::{BishopRoleEntry, BISHOP_MAX_ROLES};
use jx2_ui::layout::RawValue;
use jx2_ui::render::append_solid_box;
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{parse_layout, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RectI, UiTextCmd};

pub const ROLE_SELECT_HASH: u32 = 0x4A58_3508;

pub(crate) const SCRIPT_ROLE_ENTER: &str = "RoleEnter()";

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

    pub fn status(&self) -> &str {
        &self.status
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
    }

    pub(crate) fn draw_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        viewport: (i32, i32),
    ) {
        let Some(root) = screen.tree.widget(screen.root) else {
            return;
        };
        if root.flags.contains(WidgetFlags::HIDDEN) {
            return;
        }

        let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
        let panel_clip = root
            .absolute
            .intersect(&root.clip)
            .intersect(&viewport_rect);
        if !panel_clip.is_empty() {
            let mut bg = DrawList::default();
            append_solid_box(
                &mut bg,
                screen.root,
                root.absolute,
                [20, 24, 34, 224],
                [120, 130, 150, 255],
                panel_clip,
            );
            // DawnUiShell emits widget text before calling screen overlays, so prepend the background.
            part.items.splice(0..0, bg.items);
            part.stats.quads += bg.stats.quads;
        }

        for (role, rect) in self
            .roles
            .iter()
            .zip(row_rects(root.absolute, self.roles.len()))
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
