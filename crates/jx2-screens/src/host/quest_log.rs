use std::sync::Arc;

use crate::minimap::{hide_widget, set_widget_button, strip_missing_sprites};
use jx2_quest::{QuestEntryView, QuestFamily, QuestLogView, QuestStatus};
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RectI, UiTextCmd,
    WidgetFlags, WidgetId, WndClass,
};

pub(crate) const F11_QUEST_LOG_HASH: u32 = 0x4A58_350B;
pub const LEGACY_F11_QUEST_FRAME_HASH: u32 = 0x30cd_8627;
pub(crate) const LEGACY_F11_QUEST_PAGE_HASH: u32 = 0x617a_4d01;

pub(crate) const SCRIPT_QUEST_CLOSE: &str = "QuestLogClose()";
pub(crate) const SCRIPT_QUEST_SCROLL_UP: &str = "QuestLogScrollUp()";
pub(crate) const SCRIPT_QUEST_SCROLL_DOWN: &str = "QuestLogScrollDown()";

pub(crate) const fn is_quest_log_hash(hash: u32) -> bool {
    matches!(hash, F11_QUEST_LOG_HASH | LEGACY_F11_QUEST_FRAME_HASH)
}

const MAX_VISIBLE_ROWS: usize = 10;
const LIST_ROW_HEIGHT: i32 = 28;
const DETAIL_TITLE_HEIGHT: i32 = 28;
const DETAIL_ROW_HEIGHT: i32 = 20;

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

fn find_section_ci(doc: &LayoutDoc, name: &str) -> Option<usize> {
    doc.sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(name))
}

/// Composes the legacy F11 quest log frame (`0x30cd8627`) with its embedded page (`0x617a4d01`).
pub(crate) fn compose_legacy_quest_log_layout(frame: &LayoutDoc, page: &LayoutDoc) -> LayoutDoc {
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
    for btn in [
        "BtnHelp",
        "BtnScrollUp2",
        "BtnScrollDown2",
        "ListIndex_Scroll_Btn",
        "ListTaskStep_Scroll_Btn",
        "ScrollIndex_Btn",
    ] {
        set_widget_button(screen, btn, None);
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
    for hidden in [
        "TxtCanBeReceivedTip",
        "TxtNoCanBeReceivedTask",
        "TxtCanNotBeReceivedTip",
        "TxtNoCanNotBeReceivedTask",
        "TxtLevelLimitTip",
        "ScrollIndex",
    ] {
        hide_widget(screen, hidden);
    }
    strip_missing_sprites(screen, sprite_exists);
}

#[derive(Debug, Default)]
pub(crate) struct QuestLogUiState {
    pub scroll_offset: usize,
    pub selected: Option<(QuestFamily, u32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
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

fn step_scroll(
    scroll_offset: &mut usize,
    total_rows: usize,
    max_visible_rows: usize,
    down: bool,
    steps: usize,
) {
    let max_scroll = max_scroll_for(total_rows, max_visible_rows);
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

fn push_text(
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
        font: 12,
        color,
        border: None,
        rect,
        h_align: 0,
        v_align: 1,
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
    ui: &QuestLogUiState,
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

    let (list_area, detail_area) = quest_log_areas(screen, root.absolute);
    let rows = build_rows(view);
    if rows.is_empty() {
        let rect = list_row_rect(list_area, 0);
        let scissor = rect.intersect(&root.absolute).intersect(&viewport_rect);
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from("NO QUESTS"),
                [240, 240, 240],
                rect,
                scissor,
                false,
            );
        }
        return;
    }

    for visible in visible_rows(&rows, list_area, root.absolute, viewport, ui.scroll_offset) {
        match visible.row {
            QuestRow::Header(title) => {
                push_text(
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
                let is_selected = ui.selected == Some((entry.family, entry.quest_id));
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
                push_text(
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

    let Some((sel_family, sel_id)) = ui.selected else {
        return;
    };
    let Some(entry) = view
        .entries
        .iter()
        .find(|e| e.family == sel_family && e.quest_id == sel_id)
    else {
        return;
    };

    let mut detail_lines: Vec<(String, [u8; 3])> = Vec::with_capacity(4);
    detail_lines.push((entry.title.clone(), [240, 240, 240]));
    detail_lines.push((
        format!("STATUS: {}", status_label(entry.status)),
        [240, 240, 240],
    ));
    if let Some(step) = entry.step {
        // Legacy <color=yellow> highlight for the active step; see docs/evidence/quest-log-screen-contract.md §4.
        let step_color = if entry.status == QuestStatus::InProgress {
            [255, 255, 0]
        } else {
            [240, 240, 240]
        };
        detail_lines.push((format!("STEP {}/{}", step.current, step.finish), step_color));
    }
    detail_lines.push((format!("ID: {}", entry.quest_id), [240, 240, 240]));

    let mut y = detail_area.y;
    for (line_idx, (text, color)) in detail_lines.into_iter().enumerate() {
        let is_title = line_idx == 0;
        let height = if is_title {
            DETAIL_TITLE_HEIGHT
        } else {
            DETAIL_ROW_HEIGHT
        };
        let rect = RectI::new(detail_area.x, y, detail_area.width, height);
        y += height;
        let scissor = rect.intersect(&root.absolute).intersect(&viewport_rect);
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(text.as_str()),
                color,
                rect,
                scissor,
                is_title,
            );
        }
    }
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

fn apply_scroll_delta(
    scroll_offset: &mut usize,
    total_rows: usize,
    max_visible_rows: usize,
    delta_y: f32,
) -> bool {
    if !delta_y.is_finite() {
        return false;
    }
    let steps = delta_y.round() as i32;
    step_scroll(
        scroll_offset,
        total_rows,
        max_visible_rows,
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
    step_scroll(scroll_offset, total, max_rows, down, 1);
}

/// Applies mouse-wheel scrolling when the F11 quest log panel is the top hit-tested target.
pub(crate) fn handle_quest_log_scroll(
    shell: &DawnUiShell,
    view: &QuestLogView,
    cursor: PointI,
    delta_y: f32,
    scroll_offset: &mut usize,
) -> bool {
    let Some(screen) = quest_log_scroll_target_screen(shell, cursor) else {
        return false;
    };
    let max_rows = quest_log_max_visible_rows(screen);
    let total = build_rows(view).len();
    apply_scroll_delta(scroll_offset, total, max_rows, delta_y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quest_log_scroll_delta_clamps_and_rejects_non_finite() {
        let mut offset = 4;
        assert!(apply_scroll_delta(&mut offset, 11, MAX_VISIBLE_ROWS, 1.0));
        assert_eq!(offset, 0);

        let mut offset = 0;
        assert!(apply_scroll_delta(&mut offset, 14, MAX_VISIBLE_ROWS, -1e12));
        assert_eq!(offset, 4);

        assert!(!apply_scroll_delta(
            &mut offset,
            14,
            MAX_VISIBLE_ROWS,
            f32::NAN
        ));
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
        step_scroll(&mut offset, 10, max_rows, true, 1);
        assert_eq!(offset, 1);
        // Stepping past bottom does not accumulate dead offset.
        step_scroll(&mut offset, 10, max_rows, true, 1);
        assert_eq!(offset, 1);
        step_scroll(&mut offset, 10, max_rows, false, 1);
        assert_eq!(offset, 0);
    }
}
