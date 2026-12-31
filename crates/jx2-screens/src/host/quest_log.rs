use std::sync::Arc;

use super::ui_helpers::{find_section_ci, set_text_prop, set_widget_visible};
use crate::minimap::{reparent_unlinked_to_root, set_widget_button, strip_missing_sprites};
use jx2_quest::{
    AcceptableQuestView, QuestActionPoint, QuestEntryView, QuestFamily, QuestLogView, QuestStatus,
    QuestTaskCanView,
};
use jx2_text::layout::{layout, LayoutOptions, TextMeasurer};
use jx2_text::rich_text::{RichText, TextContext};
use jx2_ui::render::append_solid_box;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI,
    ScreenId, UiTextCmd, WidgetFlags, WidgetId, WndClass,
};

pub(crate) const F11_QUEST_LOG_HASH: u32 = 0x4A58_350B;
pub const LEGACY_F11_QUEST_FRAME_HASH: u32 = 0x30cd_8627;
pub const LEGACY_F11_QUEST_PAGE_HASH: u32 = 0x617a_4d01;
/// Legacy `KUiTaskCancel` (`\ui\第三版\cancel_task.ini`, `ui.pak`).
pub const LEGACY_TASK_CANCEL_HASH: u32 = 0x425c_3f5d;

pub(crate) const SCRIPT_QUEST_CLOSE: &str = "QuestLogClose()";
pub(crate) const SCRIPT_QUEST_SCROLL_UP: &str = "QuestLogScrollUp()";
pub(crate) const SCRIPT_QUEST_SCROLL_DOWN: &str = "QuestLogScrollDown()";
pub(crate) const SCRIPT_QUEST_HELP: &str = "QuestLogHelp()";
pub(crate) const SCRIPT_QUEST_DETAIL_SCROLL_UP: &str = "QuestDetailScrollUp()";
pub(crate) const SCRIPT_QUEST_DETAIL_SCROLL_DOWN: &str = "QuestDetailScrollDown()";
pub(crate) const SCRIPT_QUEST_SCROLL_INDEX: &str = "QuestScrollIndex()";
pub(crate) const SCRIPT_QUEST_LIST_SCROLL: &str = "QuestListScroll()";
pub(crate) const SCRIPT_QUEST_STEP_SCROLL: &str = "QuestStepScroll()";
pub(crate) const SCRIPT_QUEST_CANCEL_CONFIRM: &str = "QuestCancelConfirm()";
pub(crate) const SCRIPT_QUEST_CANCEL_DISMISS: &str = "QuestCancelDismiss()";

pub(crate) const fn is_quest_log_hash(hash: u32) -> bool {
    matches!(hash, F11_QUEST_LOG_HASH | LEGACY_F11_QUEST_FRAME_HASH)
}

const MAX_VISIBLE_ROWS: usize = 10;
const LIST_ROW_HEIGHT: i32 = 28;
const DETAIL_TITLE_HEIGHT: i32 = 28;
const DETAIL_ROW_HEIGHT: i32 = 20;
const DETAIL_LINE_HEIGHT: i32 = 16;
const QUEST_FONT: u16 = 12;
const DETAIL_BUTTON_HEIGHT: i32 = 24;

const TASK_CANCEL_MODAL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=240\n\
Top=210\n\
Width=320\n\
Height=140\n\
\n\
[Info]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=16\n\
Top=16\n\
Width=288\n\
Height=48\n\
Font=12\n\
Color=255,255,255\n\
$Text=ABANDON QUEST [%s]?\n\
\n\
[BtnConfirm]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=36\n\
Top=88\n\
Width=104\n\
Height=28\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=CONFIRM\n\
Script=QuestCancelConfirm()\n\
\n\
[BtnCancel]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=180\n\
Top=88\n\
Width=104\n\
Height=28\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=CANCEL\n\
Script=QuestCancelDismiss()\n";

const LIST_X_OFFSET: i32 = 12;
const LIST_Y_OFFSET: i32 = 36;
const LIST_WIDTH: i32 = 236;
const DETAIL_X_OFFSET: i32 = 256;
const DETAIL_Y_OFFSET: i32 = 36;
const DETAIL_WIDTH: i32 = 212;

const F11_QUEST_LOG_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=240\n\
Top=48\n\
Width=480\n\
Height=320\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=12\n\
Top=8\n\
Width=456\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=QUEST LOG\n";

/// Builds the layout document for the read-only F11 quest log panel.
pub(crate) fn quest_log_layout() -> LayoutDoc {
    parse_layout(F11_QUEST_LOG_INI, F11_QUEST_LOG_HASH)
}

/// Builds the fallback `KUiTaskCancel` confirmation modal layout (`0x425c3f5d`).
pub(crate) fn task_cancel_modal_layout() -> LayoutDoc {
    parse_layout(TASK_CANCEL_MODAL_INI, LEGACY_TASK_CANCEL_HASH)
}

/// Normalizes legacy `KUiTaskCancel` (`0x425c3f5d`, `\ui\第三版\cancel_task.ini`) for PAK skinning.
pub fn prepare_legacy_task_cancel_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_TASK_CANCEL_HASH;
    reparent_unlinked_to_root(&mut doc, "Main");
    for sec in &mut doc.sections {
        if sec.name.eq_ignore_ascii_case("Info") {
            sec.class = WndClass::WndText;
            sec.explicit.insert("._WndType", RawValue::text("WndText"));
        }
    }
    doc
}

fn format_task_cancel_prompt(template: Option<&str>, task_title: Option<&str>) -> String {
    let title = task_title
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("QUEST");
    if let Some(tpl) = template.map(str::trim).filter(|s| !s.is_empty()) {
        if tpl.contains("%s") {
            return tpl.replacen("%s", title, 1);
        }
        if task_title.is_some() {
            return format!("{tpl} [{title}]");
        }
        return tpl.to_string();
    }
    format!("ABANDON QUEST [{title}]?")
}

/// Binds `Info`, `BtnConfirm`, and `BtnCancel` on `KUiTaskCancel` (`0x425c3f5d`).
/// Formats `[Info]` `$Text` with the quest title (`z_unpacked.exe` `0x0073cc1e..0x0073cc89`).
pub(crate) fn bind_legacy_task_cancel_widgets(
    screen: &mut OpenScreen,
    task_title: Option<&str>,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash != LEGACY_TASK_CANCEL_HASH {
        return;
    }
    if let Some(root) = screen.tree.widget_mut(screen.root) {
        if root.class == WndClass::WndWindow
            && root.props.get_bytes("Image").is_some_and(|b| !b.is_empty())
        {
            root.class = WndClass::WndImage;
            root.flags.remove(WidgetFlags::DUMMY);
        }
    }
    if let Some(info_id) = screen.tree.find("Info") {
        if let Some(w) = screen.tree.widget_mut(info_id) {
            w.class = WndClass::WndText;
            w.flags.remove(WidgetFlags::DUMMY);
            let existing = w.props.get_text("$Text");
            let formatted = format_task_cancel_prompt(existing.as_deref(), task_title);
            w.props.insert("$Text", RawValue::text(formatted));
        }
    }
    set_widget_button(screen, "BtnConfirm", Some(SCRIPT_QUEST_CANCEL_CONFIRM));
    set_widget_button(screen, "BtnCancel", Some(SCRIPT_QUEST_CANCEL_DISMISS));
    strip_missing_sprites(screen, sprite_exists);
}

/// Composes the legacy F11 quest log frame (`0x30cd8627`) with its embedded page (`0x617a4d01`).
pub fn compose_legacy_quest_log_layout(frame: &LayoutDoc, page: &LayoutDoc) -> LayoutDoc {
    let mut doc = frame.clone();
    doc.hash = LEGACY_F11_QUEST_FRAME_HASH;
    let Some(img_main) = find_section_ci(&doc, "ImgMain").or(doc.root) else {
        return doc;
    };
    for (idx, sec) in doc.sections.iter_mut().enumerate() {
        if idx == img_main || sec.parent_index.is_some() {
            continue;
        }
        sec.parent_index = Some(img_main);
        sec.implicit_parent = false;
    }

    let offset = doc.sections.len();
    let page_root = find_section_ci(page, "ImgMain_Page").or(page.root);
    let list_index = find_section_ci(page, "ListIndex");
    let list_index_scroll = find_section_ci(page, "ListIndex_Scroll");
    let scroll_index = find_section_ci(page, "ScrollIndex");
    let list_step = find_section_ci(page, "ListTaskStep");
    let list_step_scroll = find_section_ci(page, "ListTaskStep_Scroll");

    for (i, sec) in page.sections.iter().enumerate() {
        let mut cloned = sec.clone();
        let parent = if Some(i) == page_root {
            Some(img_main)
        } else if cloned.name.eq_ignore_ascii_case("ListIndex_List")
            || cloned.name.eq_ignore_ascii_case("ListIndex_Scroll")
        {
            list_index.or(page_root).map(|p| offset + p)
        } else if cloned.name.eq_ignore_ascii_case("ListIndex_Scroll_Btn") {
            list_index_scroll
                .or(list_index)
                .or(page_root)
                .map(|p| offset + p)
        } else if cloned.name.eq_ignore_ascii_case("ScrollIndex_Btn") {
            scroll_index.or(page_root).map(|p| offset + p)
        } else if cloned.name.eq_ignore_ascii_case("ListTaskStep_List")
            || cloned.name.eq_ignore_ascii_case("ListTaskStep_Scroll")
        {
            list_step.or(page_root).map(|p| offset + p)
        } else if cloned.name.eq_ignore_ascii_case("ListTaskStep_Scroll_Btn") {
            list_step_scroll
                .or(list_step)
                .or(page_root)
                .map(|p| offset + p)
        } else {
            page_root.map(|p| offset + p).or(Some(img_main))
        };
        cloned.parent_index = parent;
        cloned.implicit_parent = false;
        doc.sections.push(cloned);
    }

    doc.root = Some(img_main);
    doc
}

/// Binds interactive buttons and hides overlapping template labels on `0x30cd8627`.
pub(crate) fn bind_legacy_quest_log_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash != LEGACY_F11_QUEST_FRAME_HASH {
        return;
    }
    set_widget_button(screen, "BtnClose", Some(SCRIPT_QUEST_CLOSE));
    set_widget_button(screen, "BtnScrollUp1", Some(SCRIPT_QUEST_SCROLL_UP));
    set_widget_button(screen, "BtnScrollDown1", Some(SCRIPT_QUEST_SCROLL_DOWN));
    for (btn, script) in [
        ("BtnHelp", SCRIPT_QUEST_HELP),
        ("BtnScrollUp2", SCRIPT_QUEST_DETAIL_SCROLL_UP),
        ("BtnScrollDown2", SCRIPT_QUEST_DETAIL_SCROLL_DOWN),
        ("ListIndex_Scroll_Btn", SCRIPT_QUEST_LIST_SCROLL),
        ("ListTaskStep_Scroll_Btn", SCRIPT_QUEST_STEP_SCROLL),
        ("ScrollIndex_Btn", SCRIPT_QUEST_SCROLL_INDEX),
    ] {
        set_widget_button(screen, btn, Some(script));
    }
    if let Some(id) = screen.tree.find("TxtTitle") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.class = WndClass::WndText;
            w.flags.remove(WidgetFlags::DUMMY);
        }
    }
    for list in ["ListIndex", "ListIndex_List"] {
        if let Some(id) = screen.tree.find(list) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndList;
                w.flags.insert(WidgetFlags::INTERACTIVE);
                w.flags.remove(WidgetFlags::DUMMY);
            }
        }
    }
    for (name, rect) in TASK_CAN_TIP_LAYOUTS {
        set_widget_local_rect(screen, name, rect);
        set_widget_visible(screen, name, false);
    }
    set_widget_local_rect(screen, "ScrollIndex", RectI::new(196, 56, 15, 260));
    set_widget_local_rect(screen, "ScrollIndex_Btn", RectI::new(0, 0, 15, 15));
    set_widget_visible(screen, "ScrollIndex", true);
    set_widget_local_rect(screen, "ListIndex_Scroll", RectI::new(227, 20, 17, 240));
    set_widget_local_rect(screen, "ListTaskStep_Scroll", RectI::new(259, 20, 17, 240));
    screen.tree.reflow();
    strip_missing_sprites(screen, sprite_exists);
}

const TASK_CAN_TIP_LAYOUTS: [(&str, RectI); 5] = [
    ("TxtCanBeReceivedTip", RectI::new(12, 56, 180, 14)),
    ("TxtNoCanBeReceivedTask", RectI::new(12, 74, 180, 14)),
    ("TxtCanNotBeReceivedTip", RectI::new(12, 196, 180, 14)),
    ("TxtNoCanNotBeReceivedTask", RectI::new(12, 214, 180, 14)),
    ("TxtLevelLimitTip", RectI::new(12, 310, 180, 14)),
];

fn set_widget_local_rect(screen: &mut OpenScreen, name: &str, rect: RectI) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    if let Some(w) = screen.tree.widget_mut(id) {
        w.local = rect;
    }
}

#[derive(Debug, Default)]
pub(crate) struct QuestLogUiState {
    pub scroll_offset: usize,
    pub selected: Option<(QuestFamily, u32)>,
    pub pending_cancel_task_id: Option<u16>,
    pub detail_scroll_offset: usize,
    pub show_help: bool,
    pub show_acceptable_tab: bool,
}

impl QuestLogUiState {
    pub(crate) fn ensure_selection(&mut self, view: &QuestLogView) {
        let selected =
            resolve_selected_entry(view, self).map(|entry| (entry.family, entry.quest_id));
        if self.selected != selected || selected.is_none() {
            self.selected = selected;
            self.reset_detail_scroll();
        }
    }

    pub(crate) fn toggle_help(&mut self) {
        self.show_help = !self.show_help;
    }

    pub(crate) fn toggle_acceptable_tab(&mut self) {
        self.show_acceptable_tab = !self.show_acceptable_tab;
    }

    pub(crate) fn step_detail_scroll(&mut self, down: bool, max_offset: usize) {
        step_scroll(&mut self.detail_scroll_offset, max_offset, down, 1);
    }

    pub(crate) fn reset_detail_scroll(&mut self) {
        self.detail_scroll_offset = 0;
    }
}

/// Synchronizes `KUiTaskCan` (`0x617a4d01`) tip visibility and counts for the acceptable-quests tab.
pub(crate) fn sync_task_can_widgets(
    screen: &mut OpenScreen,
    can_view: &QuestTaskCanView,
    show_acceptable_tab: bool,
) {
    if screen.hash != LEGACY_F11_QUEST_FRAME_HASH {
        return;
    }
    set_widget_visible(screen, "ScrollIndex", true);
    if !show_acceptable_tab {
        for (name, _) in TASK_CAN_TIP_LAYOUTS {
            set_widget_visible(screen, name, false);
        }
        return;
    }
    let has_acceptable = !can_view.can_receive.is_empty();
    let has_unacceptable = !can_view.cannot_receive.is_empty();
    set_widget_visible(screen, "TxtCanBeReceivedTip", true);
    set_widget_visible(screen, "TxtNoCanBeReceivedTask", !has_acceptable);
    set_widget_visible(screen, "TxtCanNotBeReceivedTip", true);
    set_widget_visible(screen, "TxtNoCanNotBeReceivedTask", !has_unacceptable);
    set_widget_visible(screen, "TxtLevelLimitTip", true);
    set_text_prop(
        screen,
        "TxtCanBeReceivedTip",
        &format!("Acceptable ({})", can_view.can_receive.len()),
    );
    set_text_prop(
        screen,
        "TxtCanNotBeReceivedTip",
        &format!("Unavailable ({})", can_view.cannot_receive.len()),
    );
    if !has_acceptable {
        set_text_prop(screen, "TxtNoCanBeReceivedTask", "No acceptable quests");
    }
    if !has_unacceptable {
        set_text_prop(
            screen,
            "TxtNoCanNotBeReceivedTask",
            "No level-locked quests",
        );
    }
}

pub(crate) fn build_task_can_rows(can_view: &QuestTaskCanView) -> Vec<AcceptableQuestView> {
    let mut rows = Vec::with_capacity(can_view.can_receive.len() + can_view.cannot_receive.len());
    rows.extend(can_view.can_receive.iter().cloned());
    rows.extend(can_view.cannot_receive.iter().cloned());
    rows
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum QuestDetailAction {
    NavigateActionPoint(QuestActionPoint),
    OpenCancelModal(u16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)]
pub(crate) enum QuestRow {
    Header(&'static str),
    Entry(QuestEntryView),
}

fn push_group(
    rows: &mut Vec<QuestRow>,
    header: &'static str,
    entries: &[QuestEntryView],
    matches: fn(QuestFamily) -> bool,
) {
    let mut any = false;
    for entry in entries {
        if !matches(entry.family) {
            continue;
        }
        if !any {
            rows.push(QuestRow::Header(header));
            any = true;
        }
        rows.push(QuestRow::Entry(entry.clone()));
    }
}

/// Groups quest log entries under section headers; omits headers for empty groups.
pub(crate) fn build_rows(view: &QuestLogView) -> Vec<QuestRow> {
    let mut rows = Vec::new();
    push_group(&mut rows, "TASKS", &view.entries, |f| {
        f == QuestFamily::GTask
    });
    push_group(&mut rows, "WORLD QUESTS", &view.entries, |f| {
        matches!(f, QuestFamily::MainEvent | QuestFamily::SubEvent)
    });
    push_group(&mut rows, "REPEATABLE QUESTS", &view.entries, |f| {
        f == QuestFamily::Repeatable
    });
    rows
}

fn resolve_selected_entry<'a>(
    view: &'a QuestLogView,
    ui: &QuestLogUiState,
) -> Option<&'a QuestEntryView> {
    let find_entry = |family, quest_id| {
        view.entries
            .iter()
            .find(|entry| entry.family == family && entry.quest_id == quest_id)
    };
    ui.selected
        .and_then(|(family, quest_id)| find_entry(family, quest_id))
        .or_else(|| {
            build_rows(view).into_iter().find_map(|row| match row {
                QuestRow::Entry(entry) => find_entry(entry.family, entry.quest_id),
                QuestRow::Header(_) => None,
            })
        })
}

fn status_label(status: QuestStatus) -> &'static str {
    match status {
        QuestStatus::Active => "ACTIVE",
        QuestStatus::InProgress => "IN PROGRESS",
        QuestStatus::Completed => "COMPLETED",
    }
}

fn quest_log_areas(screen: &OpenScreen, root: RectI) -> (RectI, RectI) {
    if screen.hash == LEGACY_F11_QUEST_FRAME_HASH {
        let list_area = screen
            .tree
            .find("ListIndex")
            .and_then(|id| screen.tree.widget(id))
            .map(|w| w.absolute)
            .unwrap_or_else(|| {
                RectI::new(
                    root.x + LIST_X_OFFSET,
                    root.y + LIST_Y_OFFSET,
                    LIST_WIDTH,
                    (MAX_VISIBLE_ROWS as i32) * LIST_ROW_HEIGHT,
                )
            });
        let detail_area = screen
            .tree
            .find("MsgBox_TaskStep")
            .and_then(|id| screen.tree.widget(id))
            .map(|w| w.absolute)
            .unwrap_or_else(|| {
                RectI::new(
                    root.x + DETAIL_X_OFFSET,
                    root.y + DETAIL_Y_OFFSET,
                    DETAIL_WIDTH,
                    root.height - DETAIL_Y_OFFSET,
                )
            });
        return (list_area, detail_area);
    }
    (
        RectI::new(
            root.x + LIST_X_OFFSET,
            root.y + LIST_Y_OFFSET,
            LIST_WIDTH,
            (MAX_VISIBLE_ROWS as i32) * LIST_ROW_HEIGHT,
        ),
        RectI::new(
            root.x + DETAIL_X_OFFSET,
            root.y + DETAIL_Y_OFFSET,
            DETAIL_WIDTH,
            root.height - DETAIL_Y_OFFSET,
        ),
    )
}

fn detail_content_area(detail_area: RectI, show_help: bool) -> RectI {
    if !show_help {
        return detail_area;
    }
    RectI::new(
        detail_area.x,
        detail_area.y + DETAIL_ROW_HEIGHT,
        detail_area.width,
        (detail_area.height - DETAIL_ROW_HEIGHT).max(0),
    )
}

fn max_visible_rows_for_area(list_area: RectI) -> usize {
    (list_area.height / LIST_ROW_HEIGHT)
        .max(1)
        .min(MAX_VISIBLE_ROWS as i32) as usize
}

fn max_scroll_for(total_rows: usize, max_visible_rows: usize) -> usize {
    total_rows.saturating_sub(max_visible_rows)
}

fn quest_log_max_visible_rows(screen: &OpenScreen) -> usize {
    let Some(root) = screen.tree.widget(screen.root) else {
        return MAX_VISIBLE_ROWS;
    };
    let (list_area, _) = quest_log_areas(screen, root.absolute);
    max_visible_rows_for_area(list_area)
}

fn active_quest_log_max_visible_rows(shell: &DawnUiShell) -> usize {
    shell
        .screens()
        .iter()
        .rev()
        .find(|s| is_quest_log_hash(s.hash))
        .map(quest_log_max_visible_rows)
        .unwrap_or(MAX_VISIBLE_ROWS)
}

fn step_scroll(scroll_offset: &mut usize, max_scroll: usize, down: bool, steps: usize) {
    let current = (*scroll_offset).min(max_scroll);
    *scroll_offset = if down {
        current.saturating_add(steps).min(max_scroll)
    } else {
        current.saturating_sub(steps)
    };
}

fn list_row_rect(list_area: RectI, idx: usize) -> RectI {
    RectI::new(
        list_area.x,
        list_area.y + (idx as i32) * LIST_ROW_HEIGHT,
        list_area.width,
        LIST_ROW_HEIGHT,
    )
}

struct VisibleRow<'a> {
    row: &'a QuestRow,
    rect: RectI,
    scissor: RectI,
}

fn visible_rows<'a>(
    rows: &'a [QuestRow],
    list_area: RectI,
    root: RectI,
    viewport: (i32, i32),
    scroll_offset: usize,
) -> Vec<VisibleRow<'a>> {
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let max_rows = max_visible_rows_for_area(list_area);
    let max_scroll = max_scroll_for(rows.len(), max_rows);
    let start = scroll_offset.min(max_scroll);

    rows.iter()
        .skip(start)
        .take(max_rows)
        .enumerate()
        .filter_map(|(idx, row)| {
            let rect = list_row_rect(list_area, idx);
            let scissor = rect.intersect(&root).intersect(&viewport_rect);
            if scissor.is_empty() {
                return None;
            }
            Some(VisibleRow { row, rect, scissor })
        })
        .collect()
}

fn push_multiline_text(
    part: &mut DrawList,
    widget: WidgetId,
    text: Arc<str>,
    color: [u8; 3],
    rect: RectI,
    scissor: RectI,
    multiline: bool,
) {
    part.items.push(DrawItem::Text(UiTextCmd {
        widget,
        text,
        font: QUEST_FONT,
        color,
        border: None,
        rect,
        h_align: 0,
        v_align: if multiline { 0 } else { 1 },
        multiline,
        row_space: 0,
        scissor,
    }));
    part.stats.texts += 1;
}

/// Draws the F11 quest log backdrop, grouped quest rows, and selected quest detail pane.
pub(crate) fn draw_quest_log_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &QuestLogView,
    can_view: Option<&QuestTaskCanView>,
    ui: &QuestLogUiState,
    metrics: &dyn TextMetrics,
) {
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }

    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let has_legacy_image = root.props.get_bytes("Image").is_some_and(|b| !b.is_empty());
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if !has_legacy_image && !panel_clip.is_empty() {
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

    let (list_area, base_detail_area) = quest_log_areas(screen, root.absolute);
    let detail_area = detail_content_area(base_detail_area, ui.show_help);
    let rows = build_rows(view);
    let selected_entry = resolve_selected_entry(view, ui);
    if !ui.show_acceptable_tab {
        if rows.is_empty() {
            let rect = list_row_rect(list_area, 0);
            let scissor = rect.intersect(&root.absolute).intersect(&viewport_rect);
            if !scissor.is_empty() {
                push_multiline_text(
                    part,
                    screen.root,
                    Arc::from("NO QUESTS"),
                    [240, 240, 240],
                    rect,
                    scissor,
                    false,
                );
            }
        } else {
            for visible in visible_rows(&rows, list_area, root.absolute, viewport, ui.scroll_offset)
            {
                match visible.row {
                    QuestRow::Header(title) => {
                        push_multiline_text(
                            part,
                            screen.root,
                            Arc::from(*title),
                            [255, 216, 128],
                            visible.rect,
                            visible.scissor,
                            false,
                        );
                    }
                    QuestRow::Entry(entry) => {
                        let is_selected = selected_entry.is_some_and(|selected| {
                            selected.family == entry.family && selected.quest_id == entry.quest_id
                        });
                        let fill = if is_selected {
                            [60, 72, 96, 230]
                        } else {
                            [30, 36, 48, 220]
                        };
                        append_solid_box(
                            part,
                            screen.root,
                            visible.rect,
                            fill,
                            [82, 92, 112, 255],
                            visible.scissor,
                        );
                        let label = format!("{} - {}", entry.title, status_label(entry.status));
                        push_multiline_text(
                            part,
                            screen.root,
                            Arc::from(label.as_str()),
                            [240, 240, 240],
                            visible.rect,
                            visible.scissor,
                            true,
                        );
                    }
                }
            }
        }
    }

    if ui.show_help {
        let rect = RectI::new(
            base_detail_area.x,
            base_detail_area.y,
            base_detail_area.width,
            DETAIL_ROW_HEIGHT,
        );
        let scissor = rect.intersect(&root.absolute).intersect(&viewport_rect);
        if !scissor.is_empty() {
            push_multiline_text(
                part,
                screen.root,
                Arc::from(
                    "F11 HELP: Click ScrollIndex for Acceptable Quests; use Up/Down to scroll.",
                ),
                [200, 225, 255],
                rect,
                scissor,
                true,
            );
        }
    }

    if ui.show_acceptable_tab {
        if let Some(can_view) = can_view {
            let rows = build_task_can_rows(can_view);
            let clip_bounds = detail_area
                .intersect(&root.absolute)
                .intersect(&viewport_rect);
            if rows.is_empty() {
                let rect = RectI::new(
                    detail_area.x,
                    detail_area.y,
                    detail_area.width,
                    DETAIL_ROW_HEIGHT,
                );
                let scissor = rect.intersect(&clip_bounds);
                if !scissor.is_empty() {
                    push_multiline_text(
                        part,
                        screen.root,
                        Arc::from("NO ACCEPTABLE QUESTS"),
                        [240, 240, 240],
                        rect,
                        scissor,
                        false,
                    );
                }
            } else {
                let offset = ui
                    .detail_scroll_offset
                    .min(task_can_max_scroll(rows.len(), detail_area));
                for (idx, q) in rows.iter().skip(offset).enumerate() {
                    let y = detail_area.y + idx as i32 * DETAIL_ROW_HEIGHT;
                    let rect = RectI::new(detail_area.x, y, detail_area.width, DETAIL_ROW_HEIGHT);
                    let scissor = rect.intersect(&clip_bounds);
                    if !scissor.is_empty() {
                        let label = format!(
                            "{} (Lv.{}) [{}]",
                            q.name,
                            q.level,
                            if q.can_accept { "ACCEPT" } else { "LOCKED" }
                        );
                        push_multiline_text(
                            part,
                            screen.root,
                            Arc::from(label.as_str()),
                            [240, 240, 240],
                            rect,
                            scissor,
                            false,
                        );
                    }
                }
            }
        }
        return;
    }

    let Some(entry) = selected_entry else {
        return;
    };

    let layout = build_detail_layout_with_scroll(
        entry,
        detail_area,
        root.absolute,
        viewport_rect,
        ui.detail_scroll_offset,
        metrics,
    );
    for line in layout.lines {
        if !line.scissor.is_empty() {
            push_multiline_text(
                part,
                screen.root,
                Arc::from(line.text.as_str()),
                line.color,
                line.rect,
                line.scissor,
                line.multiline,
            );
        }
    }
    if let Some((rect, scissor, label, _)) = layout.action_point_button {
        if !scissor.is_empty() {
            append_solid_box(
                part,
                screen.root,
                rect,
                [34, 62, 92, 235],
                [110, 210, 255, 255],
                scissor,
            );
            push_multiline_text(
                part,
                screen.root,
                Arc::from(label.as_str()),
                [130, 225, 255],
                rect,
                scissor,
                false,
            );
        }
    }
    if let Some((rect, scissor, _)) = layout.cancel_button {
        if !scissor.is_empty() {
            append_solid_box(
                part,
                screen.root,
                rect,
                [96, 36, 36, 235],
                [220, 120, 120, 255],
                scissor,
            );
            push_multiline_text(
                part,
                screen.root,
                Arc::from("CANCEL QUEST"),
                [255, 220, 220],
                rect,
                scissor,
                false,
            );
        }
    }
}

struct DetailLine {
    text: String,
    color: [u8; 3],
    rect: RectI,
    scissor: RectI,
    multiline: bool,
}

struct DetailLayout {
    lines: Vec<DetailLine>,
    content_height: i32,
    action_point_button: Option<(RectI, RectI, String, QuestActionPoint)>,
    cancel_button: Option<(RectI, RectI, u16)>,
}

struct QuestTextMeasurer<'a>(&'a dyn TextMetrics);

impl TextMeasurer for QuestTextMeasurer<'_> {
    fn advance(&self, code: u32) -> f32 {
        char::from_u32(code).map_or(0.0, |ch| {
            self.0
                .advance(ch.encode_utf8(&mut [0; 4]), QUEST_FONT)
                .max(0) as f32
        })
    }

    fn line_height(&self) -> f32 {
        DETAIL_LINE_HEIGHT as f32
    }

    fn glyph_present(&self, _code: u32) -> bool {
        true
    }
}

fn wrapped_line_count(text: &str, width: i32, metrics: &dyn TextMetrics) -> i32 {
    let rich = RichText::parse(text, &TextContext::default());
    let options = LayoutOptions {
        max_width: Some(width.max(1) as f32),
        ..LayoutOptions::default()
    };
    layout(&rich, &QuestTextMeasurer(metrics), &options)
        .lines
        .len() as i32
}

fn build_detail_layout_with_scroll(
    entry: &QuestEntryView,
    detail_area: RectI,
    root_abs: RectI,
    viewport_rect: RectI,
    detail_scroll_offset: usize,
    metrics: &dyn TextMetrics,
) -> DetailLayout {
    let mut lines = Vec::with_capacity(8 + entry.steps.len());
    let mut y = detail_area.y;

    let mut push_line =
        |text: String, color: [u8; 3], min_height: i32, wrap_padding: Option<i32>| {
            let height = wrap_padding.map_or(min_height, |padding| {
                let lines = wrapped_line_count(&text, detail_area.width, metrics);
                (lines * DETAIL_LINE_HEIGHT + padding).max(min_height)
            });
            let rect = RectI::new(detail_area.x, y, detail_area.width, height);
            y += height;
            lines.push(DetailLine {
                text,
                color,
                rect,
                scissor: RectI::default(),
                multiline: wrap_padding.is_some(),
            });
        };

    push_line(
        entry.title.clone(),
        [240, 240, 240],
        DETAIL_TITLE_HEIGHT,
        Some(8),
    );
    push_line(
        format!("STATUS: {}", status_label(entry.status)),
        [240, 240, 240],
        DETAIL_ROW_HEIGHT,
        None,
    );
    if let Some(step) = entry.step {
        // Legacy <color=yellow> highlight for the active step; see docs/evidence/quest-log-screen-contract.md §4.
        let step_color = if entry.status == QuestStatus::InProgress {
            [255, 255, 0]
        } else {
            [240, 240, 240]
        };
        push_line(
            format!("STEP {}/{}", step.current, step.finish),
            step_color,
            DETAIL_ROW_HEIGHT,
            None,
        );
    }
    if !entry.description.is_empty() {
        push_line(
            entry.description.clone(),
            [220, 224, 232],
            DETAIL_ROW_HEIGHT,
            Some(4),
        );
    }
    for step in &entry.steps {
        let color = if step.is_current {
            [255, 255, 0]
        } else {
            [220, 224, 232]
        };
        push_line(step.text.clone(), color, DETAIL_ROW_HEIGHT, Some(4));
    }
    if !entry.hint.is_empty() {
        push_line(
            format!("HINT: {}", entry.hint),
            [200, 220, 255],
            DETAIL_ROW_HEIGHT,
            Some(4),
        );
    }
    if !entry.prize_text.is_empty() {
        push_line(
            format!("PRIZE: {}", entry.prize_text),
            [255, 216, 128],
            DETAIL_ROW_HEIGHT,
            None,
        );
    }
    for prog in &entry.live_progress {
        let color = if prog.completed {
            [120, 255, 120]
        } else {
            [255, 255, 0]
        };
        push_line(
            format!("{} ({}/{})", prog.label, prog.current, prog.target),
            color,
            DETAIL_ROW_HEIGHT,
            None,
        );
    }

    push_line(
        format!("ID: {}", entry.quest_id),
        [240, 240, 240],
        DETAIL_ROW_HEIGHT,
        None,
    );

    let action_point_y = y;
    if entry.action_point.is_some() {
        y += DETAIL_BUTTON_HEIGHT;
    }
    let can_cancel = entry.family == QuestFamily::GTask && entry.can_cancel;
    if can_cancel && entry.action_point.is_some() {
        y += 4;
    }
    let cancel_y = y;
    if can_cancel {
        y += DETAIL_BUTTON_HEIGHT;
    }
    let content_height = y - detail_area.y;
    let scroll_rows =
        detail_scroll_offset.min(detail_overflow_rows(content_height, detail_area.height));
    let scroll_px = (scroll_rows as i32).saturating_mul(DETAIL_ROW_HEIGHT);
    let clip_bounds = detail_area.intersect(&root_abs).intersect(&viewport_rect);
    let place = |mut rect: RectI| {
        rect.y = rect.y.saturating_sub(scroll_px);
        (rect, rect.intersect(&clip_bounds))
    };
    for line in &mut lines {
        (line.rect, line.scissor) = place(line.rect);
    }
    let place_button = |y| {
        place(RectI::new(
            detail_area.x,
            y,
            detail_area.width,
            DETAIL_BUTTON_HEIGHT,
        ))
    };
    let action_point_button = entry.action_point.as_ref().map(|ap| {
        let (rect, scissor) = place_button(action_point_y);
        (
            rect,
            scissor,
            format!("GO TO: {}", ap.display_text),
            ap.clone(),
        )
    });
    let cancel_button = can_cancel.then(|| {
        let (rect, scissor) = place_button(cancel_y);
        (rect, scissor, (entry.quest_id & 0x3ff) as u16)
    });

    DetailLayout {
        lines,
        content_height,
        action_point_button,
        cancel_button,
    }
}

fn detail_overflow_rows(content_height: i32, area_height: i32) -> usize {
    let overflow = content_height.saturating_sub(area_height).max(0) as usize;
    overflow.div_ceil(DETAIL_ROW_HEIGHT as usize)
}

fn task_can_max_scroll(row_count: usize, detail_area: RectI) -> usize {
    row_count.saturating_sub((detail_area.height / DETAIL_ROW_HEIGHT).max(1) as usize)
}

pub(crate) fn detail_max_scroll(
    shell: &DawnUiShell,
    view: &QuestLogView,
    can_view: Option<&QuestTaskCanView>,
    ui: &QuestLogUiState,
    metrics: &dyn TextMetrics,
) -> usize {
    let Some(screen) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| is_quest_log_hash(s.hash))
    else {
        return 0;
    };
    detail_max_scroll_for_screen(screen, view, can_view, ui, metrics)
}

fn detail_max_scroll_for_screen(
    screen: &OpenScreen,
    view: &QuestLogView,
    can_view: Option<&QuestTaskCanView>,
    ui: &QuestLogUiState,
    metrics: &dyn TextMetrics,
) -> usize {
    let Some(root) = screen.tree.widget(screen.root) else {
        return 0;
    };
    let (_, detail_area) = quest_log_areas(screen, root.absolute);
    let detail_area = detail_content_area(detail_area, ui.show_help);
    if ui.show_acceptable_tab {
        let row_count =
            can_view.map_or(0, |view| view.can_receive.len() + view.cannot_receive.len());
        return task_can_max_scroll(row_count, detail_area);
    }
    let Some(entry) = resolve_selected_entry(view, ui) else {
        return 0;
    };
    let layout =
        build_detail_layout_with_scroll(entry, detail_area, root.absolute, detail_area, 0, metrics);
    detail_overflow_rows(layout.content_height, detail_area.height)
}

/// Draws the backdrop for `KUiTaskCancel` (`0x425c3f5d`) when no legacy sprite image is present.
pub(crate) fn draw_task_cancel_modal_overlay(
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
    let has_legacy_image = root.props.get_bytes("Image").is_some_and(|b| !b.is_empty());
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if !has_legacy_image && !panel_clip.is_empty() {
        let mut bg = DrawList::default();
        append_solid_box(
            &mut bg,
            screen.root,
            root.absolute,
            [24, 20, 28, 236],
            [180, 120, 120, 255],
            panel_clip,
        );
        part.items.splice(0..0, bg.items);
        part.stats.quads += bg.stats.quads;
    }
}

/// Hit-tests interactive ActionPoint link and Cancel Quest button in the selected detail pane.
pub(crate) fn hit_quest_detail_action(
    shell: &DawnUiShell,
    view: &QuestLogView,
    ui: &QuestLogUiState,
    cursor: PointI,
    metrics: &dyn TextMetrics,
) -> Option<(ScreenId, QuestDetailAction)> {
    if ui.show_acceptable_tab {
        return None;
    }
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|screen| screen.tree.hit_test(cursor).is_some())?;
    if !is_quest_log_hash(screen.hash) || !shell.accepts_input(screen.id) {
        return None;
    }
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let entry = resolve_selected_entry(view, ui)?;
    let (_, base_detail_area) = quest_log_areas(screen, root.absolute);
    let detail_area = detail_content_area(base_detail_area, ui.show_help);
    let viewport = shell.viewport();
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let layout = build_detail_layout_with_scroll(
        entry,
        detail_area,
        root.absolute,
        viewport_rect,
        ui.detail_scroll_offset,
        metrics,
    );
    if let Some((_, scissor, _, ap)) = layout.action_point_button {
        if scissor.contains(cursor) {
            return Some((screen.id, QuestDetailAction::NavigateActionPoint(ap)));
        }
    }
    if let Some((_, scissor, task_id)) = layout.cancel_button {
        if scissor.contains(cursor) {
            return Some((screen.id, QuestDetailAction::OpenCancelModal(task_id)));
        }
    }
    None
}

/// Returns `(QuestFamily, quest_id)` if `cursor` hits a visible entry row on the top-most F11 panel.
pub(crate) fn hit_quest_row(
    shell: &DawnUiShell,
    view: &QuestLogView,
    cursor: PointI,
    scroll_offset: usize,
) -> Option<(QuestFamily, u32)> {
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|screen| screen.tree.hit_test(cursor).is_some())?;
    if !is_quest_log_hash(screen.hash) || !shell.accepts_input(screen.id) {
        return None;
    }
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }

    let (list_area, _) = quest_log_areas(screen, root.absolute);
    let rows = build_rows(view);
    let hit = visible_rows(
        &rows,
        list_area,
        root.absolute,
        shell.viewport(),
        scroll_offset,
    )
    .into_iter()
    .find(|visible| visible.scissor.contains(cursor))?;
    match hit.row {
        QuestRow::Header(_) => None,
        QuestRow::Entry(entry) => Some((entry.family, entry.quest_id)),
    }
}

fn quest_log_scroll_target_screen(shell: &DawnUiShell, cursor: PointI) -> Option<&OpenScreen> {
    for screen in shell.screens().iter().rev() {
        if !shell.accepts_input(screen.id) {
            break;
        }
        if screen.tree.hit_test(cursor).is_some() {
            return is_quest_log_hash(screen.hash).then_some(screen);
        }
    }
    None
}

fn apply_scroll_delta(scroll_offset: &mut usize, max_scroll: usize, delta_y: f32) -> bool {
    if !delta_y.is_finite() {
        return false;
    }
    let steps = delta_y.round() as i32;
    step_scroll(
        scroll_offset,
        max_scroll,
        steps < 0,
        steps.unsigned_abs() as usize,
    );
    true
}

/// Steps the active F11 quest log scroll offset by 1 row up or down, clamped to the active `list_area`.
pub(crate) fn step_quest_log_scroll(
    shell: &DawnUiShell,
    view: &QuestLogView,
    scroll_offset: &mut usize,
    down: bool,
) {
    let max_rows = active_quest_log_max_visible_rows(shell);
    let total = build_rows(view).len();
    step_scroll(scroll_offset, max_scroll_for(total, max_rows), down, 1);
}

/// Applies mouse-wheel scrolling when the F11 quest log panel is the top hit-tested target.
pub(crate) fn handle_quest_log_scroll(
    shell: &DawnUiShell,
    view: &QuestLogView,
    can_view: Option<&QuestTaskCanView>,
    cursor: PointI,
    delta_y: f32,
    ui: &mut QuestLogUiState,
    metrics: &dyn TextMetrics,
) -> bool {
    let Some(screen) = quest_log_scroll_target_screen(shell, cursor) else {
        return false;
    };
    let Some(root) = screen.tree.widget(screen.root) else {
        return false;
    };
    let (list_area, detail_area) = quest_log_areas(screen, root.absolute);
    if detail_area.contains(cursor) {
        let max_scroll = detail_max_scroll_for_screen(screen, view, can_view, ui, metrics);
        return apply_scroll_delta(&mut ui.detail_scroll_offset, max_scroll, delta_y);
    }
    if !ui.show_acceptable_tab {
        let max_rows = max_visible_rows_for_area(list_area);
        let max_scroll = max_scroll_for(build_rows(view).len(), max_rows);
        return apply_scroll_delta(&mut ui.scroll_offset, max_scroll, delta_y);
    }
    delta_y.is_finite()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quest_log_scroll_delta_clamps_and_rejects_non_finite() {
        let mut offset = 4;
        assert!(apply_scroll_delta(&mut offset, 1, 1.0));
        assert_eq!(offset, 0);

        let mut offset = 0;
        assert!(apply_scroll_delta(&mut offset, 4, -1e12));
        assert_eq!(offset, 4);

        assert!(!apply_scroll_delta(&mut offset, 4, f32::NAN));
        assert_eq!(offset, 4);
    }

    #[test]
    fn quest_log_scroll_limits_follow_list_area_height() {
        // Legacy ListIndex height = 270 -> 270 / 28 = 9 visible rows.
        let legacy_area = RectI::new(0, 0, 200, 270);
        let max_rows = max_visible_rows_for_area(legacy_area);
        assert_eq!(max_rows, 9);

        let mut offset = 0;
        // With 10 rows and 9 visible rows, max_scroll must be 1 so row 9 is reachable.
        step_scroll(&mut offset, max_scroll_for(10, max_rows), true, 1);
        assert_eq!(offset, 1);
        // Stepping past bottom does not accumulate dead offset.
        step_scroll(&mut offset, max_scroll_for(10, max_rows), true, 1);
        assert_eq!(offset, 1);
        step_scroll(&mut offset, max_scroll_for(10, max_rows), false, 1);
        assert_eq!(offset, 0);
    }

    #[test]
    fn detail_layout_clips_lines_and_buttons_to_detail_area() {
        let entry = QuestEntryView {
            steps: Vec::new(),
            family: QuestFamily::GTask,
            quest_id: 2,
            task_value_id: None,
            title: "Long Quest".to_string(),
            description: "Description text".to_string(),
            hint: "Hint text".to_string(),
            prize_text: "Exp 5000".to_string(),
            action_point: Some(QuestActionPoint {
                npc_name: "Elder".to_string(),
                action: "talk".to_string(),
                display_text: "Elder".to_string(),
            }),
            can_cancel: true,
            live_progress: (0..10)
                .map(|idx| jx2_quest::QuestTargetProgress {
                    label: format!("Target {idx}"),
                    current: 1,
                    target: 5,
                    completed: false,
                })
                .collect(),
            status: QuestStatus::InProgress,
            step: None,
        };
        let root_abs = RectI::new(100, 50, 500, 420);
        let detail_area = RectI::new(320, 90, 240, 272);
        let viewport = RectI::new(0, 0, 800, 600);
        let detail_bottom = detail_area.y + detail_area.height;

        let metrics = jx2_ui::widgets::FixedMetrics { per_char: 7 };
        let layout =
            build_detail_layout_with_scroll(&entry, detail_area, root_abs, viewport, 0, &metrics);
        for line in &layout.lines {
            if !line.scissor.is_empty() {
                assert!(
                    line.scissor.y + line.scissor.height <= detail_bottom,
                    "line {:?} overflowed detail_area bottom ({detail_bottom}): {:?}",
                    line.text,
                    line.scissor
                );
            }
        }
        assert!(
            layout
                .lines
                .iter()
                .any(|line| line.scissor.is_empty() && line.rect.y >= detail_bottom),
            "overflowing lines past detail_area bottom must be clipped empty"
        );
        if let Some((_, scissor, _, _)) = layout.action_point_button {
            assert!(
                scissor.is_empty(),
                "action button below detail_area must be clipped empty: {scissor:?}"
            );
        }
        if let Some((_, scissor, _)) = layout.cancel_button {
            assert!(
                scissor.is_empty(),
                "cancel button below detail_area must be clipped empty: {scissor:?}"
            );
        }
    }

    #[test]
    fn format_task_cancel_prompt_replaces_placeholder() {
        assert_eq!(
            format_task_cancel_prompt(
                Some("Xác định hủy bỏ nhiệm vụ [%s] chứ?"),
                Some("Thu thập nguyên liệu chế dược"),
            ),
            "Xác định hủy bỏ nhiệm vụ [Thu thập nguyên liệu chế dược] chứ?"
        );
        assert_eq!(
            format_task_cancel_prompt(Some("ABANDON QUEST [%s]?"), Some("Wolf Hunt")),
            "ABANDON QUEST [Wolf Hunt]?"
        );
        assert_eq!(
            format_task_cancel_prompt(Some("Xác định hủy bỏ nhiệm vụ [%s] chứ?"), None),
            "Xác định hủy bỏ nhiệm vụ [QUEST] chứ?"
        );
    }

    #[test]
    fn legacy_quest_log_binds_help_detail_scroll_and_task_can_controls() {
        let mut frame = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=500\nHeight=400\n\
              [TxtTitle]\n._WndType=WndText\n._Parent=Main\n\
              [ListIndex]\n._WndType=WndList\n._Parent=Main\n\
              [BtnClose]\n._WndType=WndButton\n._Parent=Main\n\
              [BtnScrollUp1]\n._WndType=WndButton\n._Parent=Main\n\
              [BtnScrollDown1]\n._WndType=WndButton\n._Parent=Main\n\
              [BtnHelp]\n._WndType=WndButton\n._Parent=Main\n\
              [BtnScrollUp2]\n._WndType=WndButton\n._Parent=Main\n\
              [BtnScrollDown2]\n._WndType=WndButton\n._Parent=Main\n\
              [ScrollIndex_Btn]\n._WndType=WndButton\n._Parent=Main\n\
              [TxtCanBeReceivedTip]\n._WndType=WndText\n._Parent=Main\n\
              [TxtNoCanBeReceivedTask]\n._WndType=WndText\n._Parent=Main\n\
              [TxtCanNotBeReceivedTip]\n._WndType=WndText\n._Parent=Main\n\
              [TxtNoCanNotBeReceivedTask]\n._WndType=WndText\n._Parent=Main\n\
              [TxtLevelLimitTip]\n._WndType=WndText\n._Parent=Main\n\
              [ScrollIndex]\n._WndType=WndScrollBar\n._Parent=Main\n",
            LEGACY_F11_QUEST_FRAME_HASH,
        );
        frame.hash = LEGACY_F11_QUEST_FRAME_HASH;
        let mut shell = DawnUiShell::new(
            jx2_ui::LayoutLoader::from_docs(vec![frame]),
            (800, 600),
            Box::new(jx2_ui::widgets::MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_F11_QUEST_FRAME_HASH));
        let screen = &mut shell.screens_mut()[0];
        bind_legacy_quest_log_widgets(screen, |_| true);

        for (name, expected_script) in [
            ("BtnHelp", SCRIPT_QUEST_HELP),
            ("BtnScrollUp2", SCRIPT_QUEST_DETAIL_SCROLL_UP),
            ("BtnScrollDown2", SCRIPT_QUEST_DETAIL_SCROLL_DOWN),
            ("ScrollIndex_Btn", SCRIPT_QUEST_SCROLL_INDEX),
        ] {
            let id = screen.tree.find(name).unwrap();
            assert_eq!(
                screen
                    .tree
                    .widget(id)
                    .and_then(|w| w.props.get_text("Script"))
                    .as_deref(),
                Some(expected_script)
            );
        }

        let can_view = QuestTaskCanView {
            categories: vec![],
            can_receive: vec![AcceptableQuestView {
                task_id: 10,
                mother_id: 1,
                name: "Starter Task".to_string(),
                from_npc: "Village Elder".to_string(),
                to_npc: "Village Elder".to_string(),
                level: 1,
                target: "Speak with Elder".to_string(),
                description: "Starter task description".to_string(),
                prize_text: "100 EXP".to_string(),
                action_point: None,
                can_accept: true,
                level_blocked: false,
            }],
            cannot_receive: vec![],
        };
        sync_task_can_widgets(screen, &can_view, true);
        assert_eq!(build_task_can_rows(&can_view).len(), 1);
        let tip_id = screen.tree.find("TxtCanBeReceivedTip").unwrap();
        let tip = screen.tree.widget(tip_id).unwrap();
        assert!(!tip.flags.contains(WidgetFlags::HIDDEN));
        assert_eq!(
            tip.props.get_text("$Text").as_deref(),
            Some("Acceptable (1)")
        );

        let mut non_overlap_rects: Vec<RectI> = TASK_CAN_TIP_LAYOUTS
            .iter()
            .map(|(name, _)| {
                screen
                    .tree
                    .widget(screen.tree.find(name).unwrap())
                    .unwrap()
                    .local
            })
            .collect();
        non_overlap_rects.push(
            screen
                .tree
                .widget(screen.tree.find("ScrollIndex").unwrap())
                .unwrap()
                .local,
        );
        for i in 0..non_overlap_rects.len() {
            for j in (i + 1)..non_overlap_rects.len() {
                assert!(
                    non_overlap_rects[i]
                        .intersect(&non_overlap_rects[j])
                        .is_empty(),
                    "rects {i} and {j} must not overlap: {:?} vs {:?}",
                    non_overlap_rects[i],
                    non_overlap_rects[j]
                );
            }
        }

        sync_task_can_widgets(screen, &can_view, false);
        let tip = screen.tree.widget(tip_id).unwrap();
        assert!(tip.flags.contains(WidgetFlags::HIDDEN));
        assert!(!screen
            .tree
            .widget(screen.tree.find("ScrollIndex").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));

        let mut ui = QuestLogUiState::default();
        ui.toggle_help();
        assert!(ui.show_help);
        ui.step_detail_scroll(true, 3);
        assert_eq!(ui.detail_scroll_offset, 1);
        ui.reset_detail_scroll();
        assert_eq!(ui.detail_scroll_offset, 0);
    }
}
