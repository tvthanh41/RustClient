use std::sync::Arc;

use jx2_social::{GuildActionError, GuildActionRequest, GuildNoticeKind, GuildPanelView};
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RectI, UiTextCmd,
    WidgetFlags, WidgetId,
};

pub(crate) const GUILD_PANEL_HASH: u32 = 0x4A58_350E;
pub(crate) const GUILD_KICK_INPUT: &str = "InputKickTarget";
pub(crate) const GUILD_RULE_INPUT: &str = "InputRule";
pub(crate) const GUILD_NOTICE_INPUT: &str = "InputNotice";

const MAX_VISIBLE_EVENTS: usize = 4;
const ROW_HEIGHT: i32 = 16;

const HEADER_Y_OFFSET: i32 = 8;
const IDENTITY_Y_OFFSET: i32 = 32;
const TELEMETRY_Y_OFFSET: i32 = 50;
const EVENTS_HDR_Y_OFFSET: i32 = 70;
const EVENTS_Y_OFFSET: i32 = 86;

const KICK_ROW_Y_OFFSET: i32 = 156;
const RULE_ROW_Y_OFFSET: i32 = 182;
const NOTICE_ROW_Y_OFFSET: i32 = 208;
const INPUT_X_OFFSET: i32 = 84;
const INPUT_WIDTH: i32 = 274;
const INPUT_HEIGHT: i32 = 20;
const ROW_BTN_X_OFFSET: i32 = 366;
const ROW_BTN_WIDTH: i32 = 102;
const BTN_HEIGHT: i32 = 22;

const BTN_ROW1_Y_OFFSET: i32 = 238;
const BTN_ROW2_Y_OFFSET: i32 = 264;
const NOTICE_Y_OFFSET: i32 = 294;
const BANNER_Y_OFFSET: i32 = 318;

const GUILD_PANEL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=150\n\
Top=54\n\
Width=480\n\
Height=360\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=12\n\
Top=8\n\
Width=100\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=GUILD\n\
\n\
[InputKickTarget]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=84\n\
Top=157\n\
Width=274\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
MaxLen=31\n\
$Text=\n\
\n\
[InputRule]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=84\n\
Top=183\n\
Width=274\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
MaxLen=128\n\
$Text=\n\
\n\
[InputNotice]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=84\n\
Top=209\n\
Width=274\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
MaxLen=128\n\
$Text=\n";

/// Builds the layout document for the Guild overview panel (`GUILD_PANEL_HASH`).
pub(crate) fn guild_panel_layout() -> LayoutDoc {
    parse_layout(GUILD_PANEL_INI, GUILD_PANEL_HASH)
}

/// Synchronizes visibility, focus, and draft text of the guild edit widgets with membership state.
pub(crate) fn sync_guild_edit_visibility(shell: &mut DawnUiShell, in_guild: bool) {
    let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == GUILD_PANEL_HASH)
    else {
        return;
    };

    for name in [GUILD_KICK_INPUT, GUILD_RULE_INPUT, GUILD_NOTICE_INPUT] {
        let Some(id) = screen.tree.find(name) else {
            continue;
        };
        if !in_guild {
            if screen.edits().focused() == Some(id) {
                let _ = screen.blur_edit();
            }
            screen.clear_edit(id);
        }
        if let Some(widget) = screen.tree.widget_mut(id) {
            widget.flags.set(WidgetFlags::HIDDEN, !in_guild);
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct GuildUiState {
    pub status_banner: Option<String>,
}

enum GuildButtonTarget {
    Refresh,
    Leave,
    Kick,
    UpdateRule,
    PostNotice,
    Disabled(&'static str),
}

struct GuildButton {
    label: &'static str,
    target: GuildButtonTarget,
    rect: RectI,
    scissor: RectI,
}

/// Formats a client-side guild action error into a user-visible status banner.
pub(crate) fn format_guild_error(err: GuildActionError) -> String {
    match err {
        GuildActionError::Disconnected => "Disconnected: cannot send guild command".to_owned(),
        GuildActionError::NotInGuild => "Not currently in a guild".to_owned(),
        GuildActionError::EmptyInput => "Input cannot be empty".to_owned(),
        GuildActionError::InputTooLong => "Input exceeds maximum guild text length".to_owned(),
        GuildActionError::Unsupported(label) => format!("Unsupported action: {label}"),
    }
}

fn clipped_rect(root: RectI, panel_clip: RectI, x: i32, y: i32, w: i32, h: i32) -> (RectI, RectI) {
    let rect = RectI::new(root.x + x, root.y + y, w, h);
    let scissor = rect.intersect(&panel_clip);
    (rect, scissor)
}

fn push_text(
    part: &mut DrawList,
    widget: WidgetId,
    text: Arc<str>,
    color: [u8; 3],
    rect: RectI,
    scissor: RectI,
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
        multiline: false,
        row_space: 0,
        scissor,
    }));
    part.stats.texts += 1;
}

fn push_button(
    out: &mut Vec<GuildButton>,
    root: RectI,
    panel_clip: RectI,
    geom: (i32, i32, i32, i32),
    label: &'static str,
    target: GuildButtonTarget,
) {
    let (rect, scissor) = clipped_rect(root, panel_clip, geom.0, geom.1, geom.2, geom.3);
    if !scissor.is_empty() {
        out.push(GuildButton {
            label,
            target,
            rect,
            scissor,
        });
    }
}

fn guild_buttons(root: RectI, panel_clip: RectI, view: &GuildPanelView) -> Vec<GuildButton> {
    let mut buttons = Vec::new();
    push_button(
        &mut buttons,
        root,
        panel_clip,
        (378, HEADER_Y_OFFSET, 90, 20),
        "Refresh",
        GuildButtonTarget::Refresh,
    );

    match view {
        GuildPanelView::NotInGuild { .. } => {
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (198, BTN_ROW1_Y_OFFSET, 86, BTN_HEIGHT),
                "Create",
                GuildButtonTarget::Disabled("Create"),
            );
        }
        GuildPanelView::MemberSummary { .. } => {
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (
                    ROW_BTN_X_OFFSET,
                    KICK_ROW_Y_OFFSET,
                    ROW_BTN_WIDTH,
                    BTN_HEIGHT,
                ),
                "Kick",
                GuildButtonTarget::Kick,
            );
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (
                    ROW_BTN_X_OFFSET,
                    RULE_ROW_Y_OFFSET,
                    ROW_BTN_WIDTH,
                    BTN_HEIGHT,
                ),
                "Update Rule",
                GuildButtonTarget::UpdateRule,
            );
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (
                    ROW_BTN_X_OFFSET,
                    NOTICE_ROW_Y_OFFSET,
                    ROW_BTN_WIDTH,
                    BTN_HEIGHT,
                ),
                "Post Notice",
                GuildButtonTarget::PostNotice,
            );
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (12, BTN_ROW1_Y_OFFSET, 88, BTN_HEIGHT),
                "Leave",
                GuildButtonTarget::Leave,
            );
            for (x, label) in [
                (106, "Dismiss"),
                (198, "Create"),
                (290, "Appoint"),
                (382, "Treasury"),
            ] {
                push_button(
                    &mut buttons,
                    root,
                    panel_clip,
                    (x, BTN_ROW1_Y_OFFSET, 86, BTN_HEIGHT),
                    label,
                    GuildButtonTarget::Disabled(label),
                );
            }
            for (x, label) in [(12, "Totem"), (136, "MemberList"), (260, "EventHistory")] {
                push_button(
                    &mut buttons,
                    root,
                    panel_clip,
                    (x, BTN_ROW2_Y_OFFSET, 118, BTN_HEIGHT),
                    label,
                    GuildButtonTarget::Disabled(label),
                );
            }
        }
    }
    buttons
}

fn draw_edit_backdrop(
    bg: &mut DrawList,
    screen: &OpenScreen,
    name: &str,
    fallback_y: i32,
    root: RectI,
    panel_clip: RectI,
) {
    let edit_id = screen.tree.find(name);
    let rect = edit_id
        .and_then(|id| screen.tree.widget(id))
        .map(|w| w.absolute)
        .unwrap_or_else(|| {
            RectI::new(
                root.x + INPUT_X_OFFSET,
                root.y + fallback_y,
                INPUT_WIDTH,
                INPUT_HEIGHT,
            )
        });
    let clip = rect.intersect(&panel_clip);
    if clip.is_empty() {
        return;
    }
    let focused = edit_id.is_some() && screen.edits().focused() == edit_id;
    let (fill, border) = if focused {
        ([20, 26, 36, 235], [140, 180, 240, 255])
    } else {
        ([14, 18, 26, 210], [88, 100, 120, 255])
    };
    append_solid_box(bg, edit_id.unwrap_or(screen.root), rect, fill, border, clip);
}

fn format_opt<T: std::fmt::Display>(val: Option<T>) -> String {
    val.map_or_else(|| "-".to_owned(), |v| v.to_string())
}

/// Draws the Guild overview panel backdrop, identity/telemetry fields, events, controls, and feedback.
pub(crate) fn draw_guild_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &GuildPanelView,
    ui: &GuildUiState,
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
    if panel_clip.is_empty() {
        return;
    }

    let mut bg = DrawList::default();
    append_solid_box(
        &mut bg,
        screen.root,
        root.absolute,
        [20, 24, 34, 224],
        [120, 130, 150, 255],
        panel_clip,
    );
    if matches!(view, GuildPanelView::MemberSummary { .. }) {
        for (name, y) in [
            (GUILD_KICK_INPUT, KICK_ROW_Y_OFFSET + 1),
            (GUILD_RULE_INPUT, RULE_ROW_Y_OFFSET + 1),
            (GUILD_NOTICE_INPUT, NOTICE_ROW_Y_OFFSET + 1),
        ] {
            draw_edit_backdrop(&mut bg, screen, name, y, root.absolute, panel_clip);
        }
    } else {
        let edit_ids: [Option<WidgetId>; 3] = [
            screen.tree.find(GUILD_KICK_INPUT),
            screen.tree.find(GUILD_RULE_INPUT),
            screen.tree.find(GUILD_NOTICE_INPUT),
        ];
        part.items.retain(|item| {
            let widget = match item {
                DrawItem::Quad(q) => q.widget,
                DrawItem::Text(t) => t.widget,
            };
            !edit_ids.contains(&Some(widget))
        });
    }
    // DawnUiShell emits widget text and caret overlays before calling screen overlays, so prepend.
    part.items.splice(0..0, bg.items);
    part.stats.quads += bg.stats.quads;

    let last_notice = match view {
        GuildPanelView::NotInGuild { last_notice } => {
            let (rect, scissor) = clipped_rect(root.absolute, panel_clip, 12, 52, 456, 20);
            if !scissor.is_empty() {
                push_text(
                    part,
                    screen.root,
                    Arc::from("Not in a guild"),
                    [200, 208, 220],
                    rect,
                    scissor,
                );
            }
            last_notice.as_ref()
        }
        GuildPanelView::MemberSummary {
            tong_name,
            tong_title,
            tong_name_id,
            tong_figure,
            tong_flag,
            level,
            population,
            rank,
            cash,
            recent_events,
            last_notice,
        } => {
            let (name_rect, name_clip) =
                clipped_rect(root.absolute, panel_clip, 120, HEADER_Y_OFFSET, 250, 20);
            if !name_clip.is_empty() {
                let text = format!("{tong_name} (ID: 0x{tong_name_id:08x})");
                push_text(
                    part,
                    screen.root,
                    Arc::from(text.as_str()),
                    [255, 224, 140],
                    name_rect,
                    name_clip,
                );
            }

            let (title_rect, title_clip) = clipped_rect(
                root.absolute,
                panel_clip,
                12,
                IDENTITY_Y_OFFSET,
                224,
                ROW_HEIGHT,
            );
            if !title_clip.is_empty() {
                let text = format!("Title: {tong_title}");
                push_text(
                    part,
                    screen.root,
                    Arc::from(text.as_str()),
                    [220, 228, 240],
                    title_rect,
                    title_clip,
                );
            }

            let (fig_rect, fig_clip) = clipped_rect(
                root.absolute,
                panel_clip,
                244,
                IDENTITY_Y_OFFSET,
                224,
                ROW_HEIGHT,
            );
            if !fig_clip.is_empty() {
                let text = format!("Figure: {tong_figure}  Flag: {tong_flag}");
                push_text(
                    part,
                    screen.root,
                    Arc::from(text.as_str()),
                    [200, 220, 245],
                    fig_rect,
                    fig_clip,
                );
            }

            for (x, w, text) in [
                (12, 108, format!("Level: {}", format_opt(*level))),
                (124, 112, format!("Pop: {}", format_opt(*population))),
                (244, 100, format!("Rank: {}", format_opt(*rank))),
                (348, 120, format!("Cash: {}", format_opt(*cash))),
            ] {
                let (rect, scissor) = clipped_rect(
                    root.absolute,
                    panel_clip,
                    x,
                    TELEMETRY_Y_OFFSET,
                    w,
                    ROW_HEIGHT,
                );
                if !scissor.is_empty() {
                    push_text(
                        part,
                        screen.root,
                        Arc::from(text.as_str()),
                        [220, 232, 240],
                        rect,
                        scissor,
                    );
                }
            }

            let (ev_hdr_rect, ev_hdr_clip) = clipped_rect(
                root.absolute,
                panel_clip,
                12,
                EVENTS_HDR_Y_OFFSET,
                456,
                ROW_HEIGHT,
            );
            if !ev_hdr_clip.is_empty() {
                push_text(
                    part,
                    screen.root,
                    Arc::from("RECENT EVENTS"),
                    [255, 216, 128],
                    ev_hdr_rect,
                    ev_hdr_clip,
                );
            }

            if recent_events.is_empty() {
                let (rect, scissor) = clipped_rect(
                    root.absolute,
                    panel_clip,
                    12,
                    EVENTS_Y_OFFSET,
                    456,
                    ROW_HEIGHT,
                );
                if !scissor.is_empty() {
                    push_text(
                        part,
                        screen.root,
                        Arc::from("No recent guild events"),
                        [170, 180, 196],
                        rect,
                        scissor,
                    );
                }
            } else {
                let skip = recent_events.len().saturating_sub(MAX_VISIBLE_EVENTS);
                for (row_idx, ev) in recent_events.iter().skip(skip).enumerate() {
                    let (rect, scissor) = clipped_rect(
                        root.absolute,
                        panel_clip,
                        12,
                        EVENTS_Y_OFFSET + (row_idx as i32) * ROW_HEIGHT,
                        456,
                        ROW_HEIGHT,
                    );
                    if !scissor.is_empty() {
                        let line = format!("[{}] {}", ev.timestamp_or_id, ev.message);
                        push_text(
                            part,
                            screen.root,
                            Arc::from(line.as_str()),
                            [228, 234, 242],
                            rect,
                            scissor,
                        );
                    }
                }
            }

            for (y, label) in [
                (KICK_ROW_Y_OFFSET, "Kick:"),
                (RULE_ROW_Y_OFFSET, "Rule:"),
                (NOTICE_ROW_Y_OFFSET, "Notice:"),
            ] {
                let (rect, scissor) =
                    clipped_rect(root.absolute, panel_clip, 12, y, 68, BTN_HEIGHT);
                if !scissor.is_empty() {
                    push_text(
                        part,
                        screen.root,
                        Arc::from(label),
                        [200, 208, 220],
                        rect,
                        scissor,
                    );
                }
            }

            last_notice.as_ref()
        }
    };

    for btn in guild_buttons(root.absolute, panel_clip, view) {
        let is_disabled = matches!(btn.target, GuildButtonTarget::Disabled(_));
        let (fill, border, text_color) = if is_disabled {
            ([26, 30, 38, 200], [64, 70, 82, 220], [130, 138, 150])
        } else {
            ([32, 42, 58, 230], [100, 114, 136, 255], [236, 240, 244])
        };
        append_solid_box(part, screen.root, btn.rect, fill, border, btn.scissor);
        push_text(
            part,
            screen.root,
            Arc::from(btn.label),
            text_color,
            btn.rect,
            btn.scissor,
        );
    }

    if let Some(notice) = last_notice {
        let (rect, scissor) = clipped_rect(root.absolute, panel_clip, 12, NOTICE_Y_OFFSET, 456, 18);
        if !scissor.is_empty() {
            let color = match notice.kind {
                GuildNoticeKind::Error => [255, 140, 120],
                GuildNoticeKind::Ack => [160, 236, 176],
                GuildNoticeKind::MembershipCleared => [255, 224, 128],
            };
            push_text(
                part,
                screen.root,
                Arc::from(notice.text.as_str()),
                color,
                rect,
                scissor,
            );
        }
    }

    if let Some(banner) = ui.status_banner.as_deref() {
        let (rect, scissor) = clipped_rect(root.absolute, panel_clip, 12, BANNER_Y_OFFSET, 456, 22);
        if !scissor.is_empty() {
            append_solid_box(
                part,
                screen.root,
                rect,
                [44, 22, 26, 235],
                [160, 72, 72, 255],
                scissor,
            );
            push_text(
                part,
                screen.root,
                Arc::from(banner),
                [255, 140, 120],
                rect,
                scissor,
            );
        }
    }
}

fn read_trimmed_edit(screen: &OpenScreen, widget_name: &str) -> String {
    screen
        .tree
        .find(widget_name)
        .map(|id| screen.edit_value(id).trim().to_owned())
        .unwrap_or_default()
}

/// Handles a left mouse click on the top-most unblocked Guild panel, returning the requested action.
pub(crate) fn handle_guild_click(
    shell: &DawnUiShell,
    view: &GuildPanelView,
    cursor: PointI,
) -> Option<GuildActionRequest> {
    if shell.has_modal() {
        return None;
    }
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|screen| screen.tree.hit_test(cursor).is_some())?;
    if screen.hash != GUILD_PANEL_HASH || !shell.accepts_input(screen.id) {
        return None;
    }
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }

    let (w, h) = shell.viewport();
    let viewport_rect = RectI::new(0, 0, w.max(1), h.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if panel_clip.is_empty() {
        return None;
    }

    let btn = guild_buttons(root.absolute, panel_clip, view)
        .into_iter()
        .find(|b| b.scissor.contains(cursor))?;

    let req = match btn.target {
        GuildButtonTarget::Refresh => GuildActionRequest::RefreshBaseInfo,
        GuildButtonTarget::Leave => GuildActionRequest::LeaveGuild,
        GuildButtonTarget::Kick => GuildActionRequest::KickMember {
            member_name: read_trimmed_edit(screen, GUILD_KICK_INPUT),
        },
        GuildButtonTarget::UpdateRule => GuildActionRequest::UpdateRule {
            text: read_trimmed_edit(screen, GUILD_RULE_INPUT),
        },
        GuildButtonTarget::PostNotice => GuildActionRequest::PostNotice {
            text: read_trimmed_edit(screen, GUILD_NOTICE_INPUT),
        },
        GuildButtonTarget::Disabled(label) => GuildActionRequest::Unsupported { label },
    };
    Some(req)
}
