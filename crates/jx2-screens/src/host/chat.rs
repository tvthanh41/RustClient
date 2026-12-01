use std::collections::VecDeque;
use std::sync::Arc;

use jx2_social::{
    ChatChannelInfo, ChatMessageSource, ChatPanelView, ChatSendError, DeliveredChatMessage,
};
use jx2_ui::render::append_solid_box;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RectI, UiTextCmd,
    WidgetFlags, WidgetId,
};

pub(crate) const CHAT_PANEL_HASH: u32 = 0x4A58_350C;
pub(crate) const CHAT_INPUT_NAME: &str = "ChatInputEdit";
const RECALL_CAPACITY: usize = 8;
const MAX_VISIBLE_LINES: usize = 6;
const LINE_HEIGHT: i32 = 16;

const TAB_BAR_Y_OFFSET: i32 = 6;
const TAB_BAR_HEIGHT: i32 = 20;
const TAB_GAP: i32 = 4;
const GUILD_CHIP_WIDTH: i32 = 64;
const GUILD_CHIP_RIGHT_MARGIN: i32 = 8;
const LOG_Y_OFFSET: i32 = 30;
const BANNER_Y_OFFSET: i32 = 112;
const CHIP_X_OFFSET: i32 = 8;
const CHIP_Y_OFFSET: i32 = 132;
const CHIP_WIDTH: i32 = 66;
const CHIP_HEIGHT: i32 = 20;
const INPUT_X_OFFSET: i32 = 78;
const INPUT_Y_OFFSET: i32 = 132;
const INPUT_WIDTH: i32 = 272;
const INPUT_HEIGHT: i32 = 20;

const CHAT_PANEL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=440\n\
Top=430\n\
Width=360\n\
Height=160\n\
\n\
[ChatInputEdit]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=78\n\
Top=132\n\
Width=272\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
MaxLen=128\n\
$Text=\n";

/// Builds the layout document for the persistent world chat panel.
pub(crate) fn chat_panel_layout() -> LayoutDoc {
    parse_layout(CHAT_PANEL_INI, CHAT_PANEL_HASH)
}

/// UI-local state for the chat panel (active channel selection, scrollback, recall ring, error banner).
#[derive(Debug, Default)]
pub(crate) struct ChatUiState {
    pub active_channel_id: Option<u32>,
    pub scroll_offset: usize,
    pub recall: VecDeque<String>,
    pub recall_cursor: Option<usize>,
    pub status_banner: Option<String>,
}

impl ChatUiState {
    /// Appends a successfully queued raw message to the 8-slot recall ring and resets the cursor.
    pub(crate) fn push_recall(&mut self, text: String) {
        self.recall_cursor = None;
        if self.recall.len() >= RECALL_CAPACITY {
            self.recall.pop_front();
        }
        self.recall.push_back(text);
    }

    /// Steps through the input recall ring (`delta < 0` for older, `delta > 0` for newer).
    pub(crate) fn step_recall(&mut self, delta: isize) -> Option<&str> {
        if self.recall.is_empty() || delta == 0 {
            return None;
        }
        match self.recall_cursor {
            None => {
                if delta < 0 {
                    let idx = self.recall.len() - 1;
                    self.recall_cursor = Some(idx);
                    self.recall.get(idx).map(String::as_str)
                } else {
                    None
                }
            }
            Some(cur) => {
                if delta < 0 {
                    let next = cur.saturating_sub(delta.unsigned_abs());
                    self.recall_cursor = Some(next);
                    self.recall.get(next).map(String::as_str)
                } else {
                    let next = cur.saturating_add(delta as usize);
                    if next >= self.recall.len() {
                        self.recall_cursor = None;
                        Some("")
                    } else {
                        self.recall_cursor = Some(next);
                        self.recall.get(next).map(String::as_str)
                    }
                }
            }
        }
    }

    /// Resolves the active channel against the authoritative subscribed channel list.
    pub(crate) fn resolved_channel<'a>(
        &self,
        view: &'a ChatPanelView,
    ) -> Option<&'a ChatChannelInfo> {
        self.active_channel_id
            .and_then(|id| view.channels.iter().find(|ch| ch.channel_id == id))
            .or_else(|| view.channels.first())
    }

    /// Cycles the active channel selection by `delta`; returns `true` if selection changed.
    pub(crate) fn cycle_channel(&mut self, view: &ChatPanelView, delta: isize) -> bool {
        let len = view.channels.len();
        if len == 0 {
            let had = self.active_channel_id.is_some();
            self.active_channel_id = None;
            return had;
        }
        let current_idx = self
            .resolved_channel(view)
            .and_then(|active| {
                view.channels
                    .iter()
                    .position(|ch| ch.channel_id == active.channel_id)
            })
            .unwrap_or(0);
        let next_idx = (current_idx as isize + delta).rem_euclid(len as isize) as usize;
        let next_id = view.channels[next_idx].channel_id;
        let changed = self.active_channel_id != Some(next_id);
        self.active_channel_id = Some(next_id);
        changed
    }

    /// Formats a local send failure into a short transient banner string.
    pub(crate) fn format_error(err: ChatSendError) -> String {
        match err {
            ChatSendError::Disconnected => "SEND FAILED: NOT CONNECTED".to_string(),
            ChatSendError::EmptyMessage => "SEND FAILED: EMPTY MESSAGE".to_string(),
            ChatSendError::ChannelNotSubscribed => "SEND FAILED: NO SUBSCRIBED CHANNEL".to_string(),
            ChatSendError::MessageTooLong { max_bytes } => {
                format!("SEND FAILED: MESSAGE TOO LONG (MAX {max_bytes}B)")
            }
            ChatSendError::RateLimited { retry_after_ms } => {
                format!("SEND FAILED: RATE LIMITED ({retry_after_ms}MS)")
            }
            ChatSendError::SelfWhisper => "SEND FAILED: CANNOT WHISPER SELF".to_string(),
            ChatSendError::InvalidTarget => "SEND FAILED: INVALID TARGET".to_string(),
        }
    }
}

struct ChannelTabRect<'a> {
    channel: &'a ChatChannelInfo,
    label: &'a str,
    rect: RectI,
    scissor: RectI,
}

fn channel_tab_rects<'a>(
    root: RectI,
    viewport: (i32, i32),
    view: &'a ChatPanelView,
    metrics: &dyn TextMetrics,
) -> Vec<ChannelTabRect<'a>> {
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let mut x = root.x + 8;
    let y = root.y + TAB_BAR_Y_OFFSET;
    let max_right = root.x + root.width - GUILD_CHIP_RIGHT_MARGIN - GUILD_CHIP_WIDTH - TAB_GAP;
    let mut tabs = Vec::with_capacity(view.channels.len());
    let width_for = |label: &str| (metrics.advance(label, 12) + 8).clamp(38, 76);
    let full_width = view
        .channels
        .iter()
        .map(|channel| width_for(&channel.name) + TAB_GAP)
        .sum::<i32>()
        - TAB_GAP;
    let compact = view.channels.len() > 4 && x + full_width > max_right;

    for channel in &view.channels {
        let label = if compact {
            let end = channel
                .name
                .char_indices()
                .nth(2)
                .map_or(channel.name.len(), |(i, _)| i);
            &channel.name[..end]
        } else {
            &channel.name
        };
        let width = width_for(label);
        if x + width > max_right {
            break;
        }
        let rect = RectI::new(x, y, width, TAB_BAR_HEIGHT);
        let scissor = rect.intersect(&root).intersect(&viewport_rect);
        if !scissor.is_empty() {
            tabs.push(ChannelTabRect {
                channel,
                label,
                rect,
                scissor,
            });
        }
        x += width + TAB_GAP;
    }
    tabs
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

fn format_message_line(view: &ChatPanelView, msg: &DeliveredChatMessage) -> (String, [u8; 3]) {
    match &msg.source {
        ChatMessageSource::System => (format!("[SYSTEM] {}", msg.text), [255, 224, 128]),
        ChatMessageSource::Whisper {
            source,
            sender,
            status,
        } => {
            let color = if *status == 2 {
                [220, 120, 120]
            } else {
                [255, 168, 232]
            };
            let line = if sender.is_empty() {
                format!("[TO {source}] {}", msg.text)
            } else {
                format!("[WHISPER {source}] {sender}: {}", msg.text)
            };
            (line, color)
        }
        ChatMessageSource::Channel {
            channel_id,
            sender,
            succeeded,
        } => {
            let channel_name = view
                .channels
                .iter()
                .find(|c| c.channel_id == *channel_id)
                .map(|c| c.name.as_str())
                .unwrap_or("CH");
            let color = if *succeeded {
                [236, 240, 244]
            } else {
                [220, 120, 120]
            };
            let line = if sender.is_empty() {
                format!("[{channel_name}] {}", msg.text)
            } else {
                format!("[{channel_name}] {sender}: {}", msg.text)
            };
            (line, color)
        }
    }
}

/// Draws the chat panel backdrop, input frame, channel tabs, delivered log, selector chip, and error banner.
pub(crate) fn draw_chat_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &ChatPanelView,
    ui: &ChatUiState,
    metrics: &dyn TextMetrics,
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

    let edit_id = screen.tree.find(CHAT_INPUT_NAME);
    let input_rect = edit_id
        .and_then(|id| screen.tree.widget(id))
        .map(|w| w.absolute)
        .unwrap_or_else(|| {
            RectI::new(
                root.absolute.x + INPUT_X_OFFSET,
                root.absolute.y + INPUT_Y_OFFSET,
                INPUT_WIDTH,
                INPUT_HEIGHT,
            )
        });
    let input_clip = input_rect.intersect(&panel_clip);

    // Prepend backgrounds so DawnUiShell's ChatInputEdit text and caret/preedit draw on top.
    let mut bg = DrawList::default();
    append_solid_box(
        &mut bg,
        screen.root,
        root.absolute,
        [16, 20, 28, 210],
        [100, 114, 136, 255],
        panel_clip,
    );
    if !input_clip.is_empty() {
        let focused = edit_id.is_some() && screen.edits().focused() == edit_id;
        let (fill, border) = if focused {
            ([20, 26, 36, 235], [140, 180, 240, 255])
        } else {
            ([14, 18, 26, 210], [88, 100, 120, 255])
        };
        append_solid_box(
            &mut bg,
            edit_id.unwrap_or(screen.root),
            input_rect,
            fill,
            border,
            input_clip,
        );
    }
    part.items.splice(0..0, bg.items);
    part.stats.quads += bg.stats.quads;

    let active_id = ui.resolved_channel(view).map(|c| c.channel_id);
    for tab in channel_tab_rects(root.absolute, viewport, view, metrics) {
        let is_active = active_id == Some(tab.channel.channel_id);
        let (fill, border, text_color) = if is_active {
            ([56, 72, 98, 235], [140, 168, 210, 255], [255, 255, 255])
        } else {
            ([28, 34, 46, 220], [82, 92, 112, 255], [200, 208, 220])
        };
        append_solid_box(part, screen.root, tab.rect, fill, border, tab.scissor);
        push_text(
            part,
            screen.root,
            Arc::from(tab.label),
            text_color,
            tab.rect,
            tab.scissor,
        );
    }

    let visible_limit = visible_line_limit(ui.status_banner.is_some());
    let total = view.messages.len();
    let max_scroll = total.saturating_sub(visible_limit);
    let clamped_scroll = ui.scroll_offset.min(max_scroll);
    let end = total.saturating_sub(clamped_scroll);
    let start = end.saturating_sub(visible_limit);

    for (row_idx, msg) in view.messages[start..end].iter().enumerate() {
        let rect = RectI::new(
            root.absolute.x + 8,
            root.absolute.y + LOG_Y_OFFSET + (row_idx as i32) * LINE_HEIGHT,
            root.absolute.width - 16,
            LINE_HEIGHT,
        );
        let scissor = rect.intersect(&panel_clip);
        if scissor.is_empty() {
            continue;
        }
        let (line, color) = format_message_line(view, msg);
        push_text(
            part,
            screen.root,
            Arc::from(line.as_str()),
            color,
            rect,
            scissor,
        );
    }

    if let Some(banner) = ui.status_banner.as_deref() {
        let banner_rect = RectI::new(
            root.absolute.x + 8,
            root.absolute.y + BANNER_Y_OFFSET,
            root.absolute.width - 16,
            LINE_HEIGHT,
        );
        let banner_clip = banner_rect.intersect(&panel_clip);
        if !banner_clip.is_empty() {
            append_solid_box(
                part,
                screen.root,
                banner_rect,
                [44, 22, 26, 235],
                [160, 72, 72, 255],
                banner_clip,
            );
            push_text(
                part,
                screen.root,
                Arc::from(banner),
                [255, 140, 120],
                banner_rect,
                banner_clip,
            );
        }
    }

    let chip_rect = RectI::new(
        root.absolute.x + CHIP_X_OFFSET,
        root.absolute.y + CHIP_Y_OFFSET,
        CHIP_WIDTH,
        CHIP_HEIGHT,
    );
    let chip_clip = chip_rect.intersect(&panel_clip);
    if !chip_clip.is_empty() {
        append_solid_box(
            part,
            screen.root,
            chip_rect,
            [32, 42, 58, 230],
            [100, 114, 136, 255],
            chip_clip,
        );
        let chip_label = ui
            .resolved_channel(view)
            .map(|c| c.name.as_str())
            .unwrap_or("NONE");
        push_text(
            part,
            screen.root,
            Arc::from(chip_label),
            [240, 240, 240],
            chip_rect,
            chip_clip,
        );
    }

    if let Some((guild_rect, guild_clip)) = guild_toggle_chip_rect(root.absolute, viewport) {
        let guild_clip = guild_clip.intersect(&panel_clip);
        if !guild_clip.is_empty() {
            append_solid_box(
                part,
                screen.root,
                guild_rect,
                [36, 48, 66, 230],
                [110, 128, 154, 255],
                guild_clip,
            );
            push_text(
                part,
                screen.root,
                Arc::from("[GUILD]"),
                [240, 240, 240],
                guild_rect,
                guild_clip,
            );
        }
    }
}

fn guild_toggle_chip_rect(root: RectI, viewport: (i32, i32)) -> Option<(RectI, RectI)> {
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let rect = RectI::new(
        root.x + root.width - GUILD_CHIP_RIGHT_MARGIN - GUILD_CHIP_WIDTH,
        root.y + TAB_BAR_Y_OFFSET,
        GUILD_CHIP_WIDTH,
        TAB_BAR_HEIGHT,
    );
    let scissor = rect.intersect(&root).intersect(&viewport_rect);
    (!scissor.is_empty()).then_some((rect, scissor))
}

/// Returns `true` when `cursor` hits the `[GUILD]` toggle chip on the top-most unblocked chat panel.
pub(crate) fn hit_guild_toggle_chip(shell: &DawnUiShell, cursor: PointI) -> bool {
    let Some(screen) = shell
        .screens()
        .iter()
        .rev()
        .find(|screen| screen.tree.hit_test(cursor).is_some())
    else {
        return false;
    };
    if screen.hash != CHAT_PANEL_HASH || !shell.accepts_input(screen.id) {
        return false;
    }
    let Some(root) = screen.tree.widget(screen.root) else {
        return false;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return false;
    }
    guild_toggle_chip_rect(root.absolute, shell.viewport())
        .is_some_and(|(_, scissor)| scissor.contains(cursor))
}

/// Returns `Some(channel_id)` when `cursor` hits a channel tab on the top-most unblocked chat panel.
pub(crate) fn hit_channel_tab(
    shell: &DawnUiShell,
    view: &ChatPanelView,
    cursor: PointI,
    metrics: &dyn TextMetrics,
) -> Option<u32> {
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|screen| screen.tree.hit_test(cursor).is_some())?;
    if screen.hash != CHAT_PANEL_HASH || !shell.accepts_input(screen.id) {
        return None;
    }
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    channel_tab_rects(root.absolute, shell.viewport(), view, metrics)
        .into_iter()
        .find(|tab| tab.scissor.contains(cursor))
        .map(|tab| tab.channel.channel_id)
}

fn is_chat_scroll_target(shell: &DawnUiShell, cursor: PointI) -> bool {
    for screen in shell.screens().iter().rev() {
        if !shell.accepts_input(screen.id) {
            break;
        }
        if screen.tree.hit_test(cursor).is_some() {
            return screen.hash == CHAT_PANEL_HASH;
        }
    }
    false
}

fn visible_line_limit(has_banner: bool) -> usize {
    if has_banner {
        MAX_VISIBLE_LINES - 1
    } else {
        MAX_VISIBLE_LINES
    }
}

fn apply_scroll_delta(
    scroll_offset: &mut usize,
    total_messages: usize,
    delta_y: f32,
    has_banner: bool,
) -> bool {
    if !delta_y.is_finite() {
        return false;
    }
    let max_scroll = total_messages.saturating_sub(visible_line_limit(has_banner));
    let current = (*scroll_offset).min(max_scroll);
    let steps = delta_y.round() as i32;
    let delta = steps.unsigned_abs() as usize;
    *scroll_offset = if steps > 0 {
        current.saturating_add(delta).min(max_scroll)
    } else if steps < 0 {
        current.saturating_sub(delta)
    } else {
        current
    };
    true
}

/// Applies mouse-wheel scrollback when the chat panel is the top hit-tested unblocked target.
pub(crate) fn handle_chat_scroll(
    shell: &DawnUiShell,
    view: &ChatPanelView,
    cursor: PointI,
    delta_y: f32,
    scroll_offset: &mut usize,
    has_banner: bool,
) -> bool {
    if !is_chat_scroll_target(shell, cursor) {
        return false;
    }
    apply_scroll_delta(scroll_offset, view.messages.len(), delta_y, has_banner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::LayoutLoader;

    #[test]
    fn banner_reduces_visible_limit_and_allows_scrolling_to_first_message() {
        assert_eq!(visible_line_limit(false), MAX_VISIBLE_LINES);
        assert_eq!(visible_line_limit(true), MAX_VISIBLE_LINES - 1);

        let mut offset = 0;
        assert!(apply_scroll_delta(&mut offset, 6, 1.0, false));
        assert_eq!(offset, 0);

        assert!(apply_scroll_delta(&mut offset, 6, 1.0, true));
        assert_eq!(offset, 1);

        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![chat_panel_layout()]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(CHAT_PANEL_HASH));
        let screen = shell
            .screens()
            .iter()
            .find(|s| s.hash == CHAT_PANEL_HASH)
            .expect("chat screen");
        let view = ChatPanelView {
            channels: Vec::new(),
            messages: (0..6)
                .map(|idx| DeliveredChatMessage {
                    seq: idx as u64,
                    source: ChatMessageSource::System,
                    text: format!("msg-{idx}"),
                })
                .collect(),
        };
        let ui = ChatUiState {
            scroll_offset: offset,
            status_banner: Some("SEND FAILED: NOT CONNECTED".to_string()),
            ..Default::default()
        };
        let mut draw = DrawList::default();
        draw_chat_overlay(
            screen,
            &mut draw,
            (800, 600),
            &view,
            &ui,
            &jx2_ui::widgets::FixedMetrics { per_char: 8 },
        );
        let drawn: Vec<&str> = draw.texts().map(|t| t.text.as_ref()).collect();
        assert!(drawn.iter().any(|t| t.contains("msg-0")));
        assert!(!drawn.iter().any(|t| t.contains("msg-5")));
    }
}
