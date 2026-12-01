use std::sync::Arc;

use jx2_quest::{QuestEntryView, QuestFamily, QuestLogView, QuestStatus};
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RectI, UiTextCmd,
    WidgetFlags, WidgetId,
};

pub(crate) const F11_QUEST_LOG_HASH: u32 = 0x4A58_350B;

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

fn list_row_rect(root: RectI, idx: usize) -> RectI {
    RectI::new(
        root.x + LIST_X_OFFSET,
        root.y + LIST_Y_OFFSET + (idx as i32) * LIST_ROW_HEIGHT,
        LIST_WIDTH,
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
    root: RectI,
    viewport: (i32, i32),
    scroll_offset: usize,
) -> Vec<VisibleRow<'a>> {
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let max_scroll = rows.len().saturating_sub(MAX_VISIBLE_ROWS);
    let start = scroll_offset.min(max_scroll);

    rows.iter()
        .skip(start)
        .take(MAX_VISIBLE_ROWS)
        .enumerate()
        .filter_map(|(idx, row)| {
            let rect = list_row_rect(root, idx);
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

    let rows = build_rows(view);
    if rows.is_empty() {
        let rect = list_row_rect(root.absolute, 0);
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

    for visible in visible_rows(&rows, root.absolute, viewport, ui.scroll_offset) {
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

    let mut y = root.absolute.y + DETAIL_Y_OFFSET;
    for (line_idx, (text, color)) in detail_lines.into_iter().enumerate() {
        let is_title = line_idx == 0;
        let height = if is_title {
            DETAIL_TITLE_HEIGHT
        } else {
            DETAIL_ROW_HEIGHT
        };
        let rect = RectI::new(root.absolute.x + DETAIL_X_OFFSET, y, DETAIL_WIDTH, height);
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
    if screen.hash != F11_QUEST_LOG_HASH || !shell.accepts_input(screen.id) {
        return None;
    }
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }

    let rows = build_rows(view);
    let hit = visible_rows(&rows, root.absolute, shell.viewport(), scroll_offset)
        .into_iter()
        .find(|visible| visible.scissor.contains(cursor))?;
    match hit.row {
        QuestRow::Header(_) => None,
        QuestRow::Entry(entry) => Some((entry.family, entry.quest_id)),
    }
}

fn is_quest_log_scroll_target(shell: &DawnUiShell, cursor: PointI) -> bool {
    for screen in shell.screens().iter().rev() {
        if !shell.accepts_input(screen.id) {
            break;
        }
        if screen.tree.hit_test(cursor).is_some() {
            return screen.hash == F11_QUEST_LOG_HASH;
        }
    }
    false
}

fn apply_scroll_delta(scroll_offset: &mut usize, total_rows: usize, delta_y: f32) -> bool {
    if !delta_y.is_finite() {
        return false;
    }
    let max_scroll = total_rows.saturating_sub(MAX_VISIBLE_ROWS);
    let current = (*scroll_offset).min(max_scroll);
    let steps = delta_y.round() as i32;
    let delta = steps.unsigned_abs() as usize;
    *scroll_offset = if steps < 0 {
        current.saturating_add(delta).min(max_scroll)
    } else if steps > 0 {
        current.saturating_sub(delta)
    } else {
        current
    };
    true
}

/// Applies mouse-wheel scrolling when the F11 quest log panel is the top hit-tested target.
pub(crate) fn handle_quest_log_scroll(
    shell: &DawnUiShell,
    view: &QuestLogView,
    cursor: PointI,
    delta_y: f32,
    scroll_offset: &mut usize,
) -> bool {
    if !is_quest_log_scroll_target(shell, cursor) {
        return false;
    }
    let total = build_rows(view).len();
    apply_scroll_delta(scroll_offset, total, delta_y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quest_log_scroll_delta_clamps_and_rejects_non_finite() {
        let mut offset = 4;
        assert!(apply_scroll_delta(&mut offset, 11, 1.0));
        assert_eq!(offset, 0);

        let mut offset = 0;
        assert!(apply_scroll_delta(&mut offset, 14, -1e12));
        assert_eq!(offset, 4);

        assert!(!apply_scroll_delta(&mut offset, 14, f32::NAN));
        assert_eq!(offset, 4);
    }
}
