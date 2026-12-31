use super::ui_helpers::find_section_ci;
use jx2_app::GameSession;
use jx2_ui::{
    DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI, ScreenId, UiCooldownSweep,
    UiTree, WidgetFlags, WidgetId, WndClass,
};

mod book_appendix;
mod f5_book;
mod f5_hit;
mod f5_layout;
mod f5_panel;
mod quickbar;
mod skill_bar;
#[cfg(test)]
mod tests;
mod tooltips;

pub use book_appendix::prepare_legacy_book_appendix_layout;
pub use f5_book::resolve_live_skill_recipe_open;
pub use f5_layout::{
    compose_legacy_f5_layout, compose_legacy_f5_layout_with_tabs,
    prepare_legacy_select_skill_level_layout,
};
pub use quickbar::{
    bind_legacy_quickbar_widgets, legacy_quickbar_slot_target_at, prepare_legacy_quickbar_layout,
};
pub use skill_bar::{
    bind_legacy_skill_bar_widgets, draw_legacy_skill_bar_overlay, draw_skill_tree_popup_overlay,
    prepare_legacy_skill_bar_layout, skill_tree_popup_skill_at,
};

pub(crate) use book_appendix::{
    bind_legacy_book_appendix_widgets, draw_legacy_book_appendix_overlay,
    handle_book_appendix_script, resolve_hovered_book_appendix, sync_book_appendix_button_states,
};
pub(crate) use f5_book::{
    partition_live_skills, resolve_live_skill_recipe_open_with_catalog, step_book_scroll,
    sync_book_scroll_from_scrollbar, sync_legacy_f5_book_widgets,
};
pub(crate) use f5_hit::{
    handle_f5_scroll, hit_f5_info, hit_f5_learn, hit_f5_skill_row, hit_legacy_f5_active_skill,
    hit_level_picker_slot,
};
pub(crate) use f5_layout::{
    bind_legacy_select_skill_level_widgets, set_f5_tab, skill_info_layout, skill_layout,
};
pub(crate) use f5_panel::{
    bind_legacy_f5_widgets, draw_f5_info_overlay, draw_f5_overlay, resolve_f5_bg_btn_info,
};
pub(crate) use quickbar::{
    draw_legacy_quickbar_overlay, draw_pending_skill_drag_cursor, draw_quickbar_hud,
    hovered_quickbar_item, quickbar_slot_at, set_legacy_quickbar_locked,
    sync_legacy_quickbar_state, toggle_legacy_quickbar_expand,
};
pub(crate) use skill_bar::draw_f5_level_picker_overlay;
pub(crate) use tooltips::{
    draw_book_appendix_tooltip_overlay, draw_skill_tooltip_overlay, resolve_hovered_skill,
};

pub(crate) const F5_SKILLS_HASH: u32 = 0x4A58_3505;
pub const F5_INFO_HASH: u32 = 0x4A58_3524;

pub const LEGACY_F5_FRAME_HASH: u32 = 0xc6f2_4499;
pub const LEGACY_F5_LIVE_SKILL_HASH: u32 = 0x2af9_7e06;
pub const LEGACY_F5_BOOK_HASH: u32 = 0xe615_0d9f;
pub(crate) const LEGACY_F5_NO_ROUTE_HASH: u32 = 0xdb79_3830;
pub const LEGACY_QUICKBAR_HASH: u32 = 0xf6ac_8088;
pub const LEGACY_SKILL_BAR_HASH: u32 = 0xbf32_c1af;
pub const LEGACY_SKILL_TREE_POPUP_HASH: u32 = 0x49ed_0636;
pub const LEGACY_SELECT_SKILL_LEVEL_HASH: u32 = 0xbf24_03f6;
/// Hash of `\ui\第三版\m秘笈附页.ini` (`KUiBookAppendix`).
pub const LEGACY_BOOK_APPENDIX_HASH: u32 = 0xe462_7a9b;

pub(crate) const SCRIPT_F5_CLOSE: &str = "SkillF5Close()";
pub(crate) const SCRIPT_F5_HELP: &str = "Open(\"help\")";
pub(crate) const SCRIPT_F5_BGBTN_10: &str = "SkillF5BgBtn10()";
pub(crate) const SCRIPT_F5_BGBTN_11: &str = "SkillF5BgBtn11()";
pub const SCRIPT_F5_LIVE_CRAFT_BASE: &str = "SkillF5LiveCraftBase()";
pub const SCRIPT_F5_LIVE_CRAFT_SLOTS: [&str; 4] = [
    "SkillF5LiveCraft1()",
    "SkillF5LiveCraft2()",
    "SkillF5LiveCraft3()",
    "SkillF5LiveCraft4()",
];
pub const SCRIPT_F5_TABS: [&str; 4] = ["SkillF5Tab0", "SkillF5Tab1", "SkillF5Tab2", "SkillF5Tab3"];
pub const SCRIPT_F5_LIVE_FORWARD: &str = "SkillF5LiveForward()";
pub const SCRIPT_F5_LIVE_BACK: &str = "SkillF5LiveBack()";
pub const SCRIPT_F5_BOOK_ADD_POINT: &str = "SkillF5BookAddPoint()";
pub const SCRIPT_F5_SUB_BOOK_ADD_POINT: &str = "SkillF5SubBookAddPoint()";
pub const SCRIPT_F5_BOOK_UP: &str = "SkillF5BookUp()";
pub const SCRIPT_F5_BOOK_DOWN: &str = "SkillF5BookDown()";
pub const SCRIPT_F5_SUB_BOOK_UP: &str = "SkillF5SubBookUp()";
pub const SCRIPT_F5_SUB_BOOK_DOWN: &str = "SkillF5SubBookDown()";
pub(super) const F5_TAB_TITLES: [&str; 4] = ["Võ công", "Kỹ năng sống", "Mật tịch", "Phó Mật tịch"];
pub(crate) const SCRIPT_LEVEL_PICKER_CLOSE: &str = "SkillLevelPickerClose()";
pub(crate) const SCRIPT_QB_PREV_PAGE: &str = "QuickBarPrevPage()";
pub(crate) const SCRIPT_QB_NEXT_PAGE: &str = "QuickBarNextPage()";
pub(crate) const SCRIPT_QB_EXPAND: &str = "QuickBarToggleExpand()";
pub(crate) const SCRIPT_QB_LOCK: &str = "QuickBarLock()";
pub(crate) const SCRIPT_QB_UNLOCK: &str = "QuickBarUnlock()";
pub(crate) const SCRIPT_SKILLBAR_LEFT: &str = "Open([[leftskill]])";
pub(crate) const SCRIPT_SKILLBAR_RIGHT: &str = "Open([[rightskill]])";
pub(crate) const SCRIPT_BOOK_APPENDIX_CLOSE: &str = "BookAppendixClose()";
pub(crate) const SCRIPT_BOOK_APPENDIX_ADD_POINT: &str = "BookAppendixAddPoint()";
pub(crate) const SCRIPT_BOOK_APPENDIX_EXCHANGE_POINT: &str = "BookAppendixExchangePoint()";
pub(crate) const SCRIPT_BOOK_APPENDIX_AUTO_READ: &str = "BookAppendixAutoRead()";
pub(crate) const SCRIPT_BOOK_APPENDIX_SPEED_PREFIX: &str = "BookAppendixSpeed";
pub(crate) const SCRIPT_BOOK_APPENDIX_SELECT_PREFIX: &str = "BookAppendixSelectSlot";
pub(crate) const SCRIPT_BOOK_APPENDIX_SELECT_NEW: &str = "BookAppendixSelectNew()";

const SKILL_TREE_COLS_PER_ROW: usize = 6;
const DEFAULT_SKILL_TREE_LEFT_POS: (i32, i32) = (740, 400);
const DEFAULT_SKILL_TREE_RIGHT_POS: (i32, i32) = (740, 400);
const DEFAULT_SKILL_TREE_BTN_SIZE: (i32, i32) = (40, 40);

pub(super) const MAX_VISIBLE_ROWS: usize = 8;
pub(super) const HUD_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 0);

pub(super) fn set_widget_class_and_script(
    screen: &mut OpenScreen,
    name: &str,
    class: WndClass,
    script: Option<&str>,
) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    let Some(w) = screen.tree.widget_mut(id) else {
        return;
    };
    w.class = class;
    let interactive = matches!(
        w.class,
        WndClass::WndButton
            | WndClass::WndLabeledBtn
            | WndClass::WndLabeledButton
            | WndClass::WndPureTextBtn
            | WndClass::WndHelpButton
            | WndClass::WndObjectBox
    );
    w.flags.set(WidgetFlags::INTERACTIVE, interactive);
    if matches!(
        w.class,
        WndClass::WndButton | WndClass::WndLabeledBtn | WndClass::WndLabeledButton
    ) && w.props.get_i32("Up").is_none()
    {
        w.props.insert("Up", RawValue::text("0"));
    }
    if let Some(s) = script {
        w.props.insert("Script", RawValue::text(s));
    }
}

pub(super) fn hide_widget_by_name(screen: &mut OpenScreen, name: &str) {
    if let Some(id) = screen.tree.find(name) {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.insert(WidgetFlags::HIDDEN);
            w.flags.remove(WidgetFlags::INTERACTIVE);
        }
    }
}

pub(super) fn strip_missing_sprites(
    screen: &mut OpenScreen,
    mut sprite_exists: impl FnMut(u32) -> bool,
) {
    let missing: Vec<(WidgetId, bool)> = screen
        .tree
        .arena()
        .iter()
        .filter_map(|w| {
            let path = w.props.get_bytes("Image")?;
            if path.is_empty() {
                return None;
            }
            let hash = jx2_vfs::hash_bytes(path);
            (!sprite_exists(hash)).then(|| (w.id, screen.tree.children(w.id).next().is_none()))
        })
        .collect();
    for (id, is_leaf) in missing {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.props.insert("Image", RawValue::text(""));
            if is_leaf {
                w.flags.insert(WidgetFlags::HIDDEN);
                w.flags.remove(WidgetFlags::INTERACTIVE);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PendingSkillDrag {
    pub screen_id: ScreenId,
    pub local_dw_id: u32,
    pub skill_id: u16,
    pub chosen_level: u8,
    pub start: PointI,
    pub sticky: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SkillLevelPickerState {
    pub skill_id: u16,
    pub max_level: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillBarSelectorMode {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillBarSelectorCell {
    pub skill_id: u16,
    pub level: u8,
    pub rect: RectI,
}

/// State and layout metrics for `KUiSkillTree` (`0x49ed0636`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillBarSelectorState {
    pub left_btn_pos: (i32, i32),
    pub right_btn_pos: (i32, i32),
    pub btn_size: (i32, i32),
    pub active: Option<SkillBarSelectorMode>,
}

impl Default for SkillBarSelectorState {
    fn default() -> Self {
        Self {
            left_btn_pos: DEFAULT_SKILL_TREE_LEFT_POS,
            right_btn_pos: DEFAULT_SKILL_TREE_RIGHT_POS,
            btn_size: DEFAULT_SKILL_TREE_BTN_SIZE,
            active: None,
        }
    }
}

impl SkillBarSelectorState {
    /// Parses `LeftBtnPos`, `RightBtnPos`, and `BtnSize` from `0x49ed0636`.
    pub fn from_layout(doc: &LayoutDoc) -> Self {
        let mut state = Self::default();
        state.apply_layout(doc);
        state
    }

    /// Updates layout metrics from `0x49ed0636` while preserving `active`.
    pub fn apply_layout(&mut self, doc: &LayoutDoc) {
        let Some(sec_idx) = find_section_ci(doc, "Main").or(doc.root) else {
            return;
        };
        let sec = &doc.sections[sec_idx];
        if let Some(vals) = sec.get_csv("LeftBtnPos").filter(|v| v.len() >= 2) {
            self.left_btn_pos = (vals[0], vals[1]);
        }
        if let Some(vals) = sec.get_csv("RightBtnPos").filter(|v| v.len() >= 2) {
            self.right_btn_pos = (vals[0], vals[1]);
        }
        if let Some(vals) = sec.get_csv("BtnSize").filter(|v| v.len() >= 2) {
            self.btn_size = (vals[0].max(1), vals[1].max(1));
        }
    }

    /// Returns whether `mode` currently has at least one selectable skill candidate.
    #[must_use]
    pub fn has_candidates(session: &GameSession, mode: SkillBarSelectorMode) -> bool {
        match mode {
            SkillBarSelectorMode::Left => !session.left_skill_candidates().is_empty(),
            SkillBarSelectorMode::Right => !session.right_skill_candidates().is_empty(),
        }
    }

    /// Computes popup bounding rect and 6-per-row above-left skill cells (`0x00703b00..0x007044a0`).
    #[must_use]
    pub fn layout_cells(
        &self,
        session: &GameSession,
        viewport: (i32, i32),
    ) -> Option<(RectI, Vec<SkillBarSelectorCell>)> {
        let mode = self.active?;
        let candidates = match mode {
            SkillBarSelectorMode::Left => session.left_skill_candidates(),
            SkillBarSelectorMode::Right => session.right_skill_candidates(),
        };
        if candidates.is_empty() {
            return None;
        }
        let (base_x, base_y) = match mode {
            SkillBarSelectorMode::Left => self.left_btn_pos,
            SkillBarSelectorMode::Right => self.right_btn_pos,
        };
        let anchor_x = base_x + (viewport.0 - 800);
        let anchor_y = base_y + (viewport.1 - 600);
        let btn_w = self.btn_size.0.max(1);
        let btn_h = self.btn_size.1.max(1);
        let cols = candidates.len().min(SKILL_TREE_COLS_PER_ROW);
        let rows = candidates.len().div_ceil(SKILL_TREE_COLS_PER_ROW);
        let width = (cols as i32) * btn_w;
        let height = (rows as i32) * btn_h;
        let win_left = anchor_x - width + btn_w;
        let win_top = anchor_y - height + btn_h;
        let window_rect = RectI::new(win_left, win_top, width, height);
        let cells = candidates
            .into_iter()
            .enumerate()
            .map(|(idx, (skill_id, level))| {
                let row = idx / SKILL_TREE_COLS_PER_ROW;
                let col = idx % SKILL_TREE_COLS_PER_ROW;
                let x = anchor_x - (col as i32) * btn_w;
                let y = win_top + (row as i32) * btn_h;
                SkillBarSelectorCell {
                    skill_id,
                    level,
                    rect: RectI::new(x, y, btn_w, btn_h),
                }
            })
            .collect();
        Some((window_rect, cells))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SkillHoverTarget {
    pub skill_id: u16,
    pub level: u8,
    pub show_next_level: bool,
    pub anchor_rect: RectI,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BookAppendixHoverTarget {
    pub slot_index: usize,
    pub description: String,
}

#[derive(Debug, Default)]
pub(crate) struct SkillUiState {
    pub scroll_offset: usize,
    pub pending_drag: Option<PendingSkillDrag>,
    pub pending_drag_right_cancel: bool,
    pub level_picker: Option<SkillLevelPickerState>,
    pub info_target: Option<(u32, u16)>,
    pub quickbar_page: u8,
    pub quickbar_expanded: bool,
    pub quickbar_locked: bool,
    pub active_f5_route: Option<u8>,
    pub active_tab: u8,
    pub live_skill_page: usize,
    pub book_scroll_offset: [usize; 2],
    pub selector: SkillBarSelectorState,
    pub learn_mode: bool,
    pub hovered_skill: Option<SkillHoverTarget>,
    pub hovered_book_appendix: Option<BookAppendixHoverTarget>,
}

/// Resolved owning skill and `0x4A58_3524` (`F5_INFO_HASH`) learning details for `BGBtn_10` / `BGBtn_11`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct F5BgBtnInfo {
    pub btn_name: String,
    pub skill_id: u16,
    pub owner_skill_ids: Vec<u16>,
    pub title: String,
    pub details: Option<String>,
}

/// Resolved crafting screen target and live-skill entry for F5 Tab 1 recipe buttons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveSkillRecipeOpen {
    pub widget_name: String,
    pub target_screen: &'static str,
    pub skill_type: Option<u8>,
    pub skill_id: Option<u8>,
    pub level: Option<u8>,
}

pub(super) fn is_widget_tree_visible(tree: &UiTree, id: WidgetId) -> bool {
    let mut cur = Some(id);
    let mut guard = 0usize;
    while let Some(wid) = cur {
        let Some(w) = tree.widget(wid) else {
            return false;
        };
        if w.flags.intersects(WidgetFlags::HIDDEN | WidgetFlags::DUMMY) {
            return false;
        }
        cur = w.parent;
        guard += 1;
        if guard > 4096 {
            return false;
        }
    }
    true
}

pub(crate) fn local_player_dw_id(session: &GameSession) -> Option<u32> {
    let key = session.sim.world.local_player?;
    session.sim.world.get(key).map(|entity| entity.dw_id)
}

/// Interactive UI state for standalone `KUiBookAppendix` (`0xe462_7a9b`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct BookAppendixUiState {
    pub selected_slot: Option<usize>,
    pub selected_speed: u8,
    pub auto_read_enabled: bool,
    pub practice_points: u16,
    pub max_practice_points: u16,
    pub jingli: u32,
    pub max_jingli: u32,
}

pub(crate) const fn is_f5_skills_hash(hash: u32) -> bool {
    matches!(hash, F5_SKILLS_HASH | LEGACY_F5_FRAME_HASH)
}

pub(super) fn push_skill_cooldown_sweep(
    part: &mut DrawList,
    widget: WidgetId,
    dst: RectI,
    scissor: RectI,
    session: &GameSession,
    skill_id: u16,
) {
    let progress = session.skill_cooldown_progress(skill_id);
    if progress.is_finite() && progress < 1.0 && !dst.is_empty() && !scissor.is_empty() {
        part.items.push(DrawItem::CooldownSweep(UiCooldownSweep {
            widget,
            dst,
            progress: progress.max(0.0),
            tint: [0, 0, 0, 128],
            scissor,
        }));
    }
}
