//! In-game mailbox (`KUiPostOfficeFrame` / `InBox` / `OutBox` / `MailList` / `Mail`) UI state (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;

use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode;
use jx2_app::{GameSession, GameSessionParityExt};
use jx2_social::{
    visible_window_range, MailActionRequest, MailBoxKind, MailStore, MailSummaryView,
};
use jx2_ui::render::{append_solid_box, PakSpriteSource};
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawList, LayoutDoc, OpenScreen, PointI, RectI, ShellResult,
    UiAction,
};
use jx2_vfs::PakArchive;

use crate::host::enhance::prepare_legacy_parity_doc;
use crate::host::meridian::push_overlay_text;
use crate::host::trade::set_text_prop;
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::{set_widget_button, strip_missing_sprites};
use crate::role_select::{panel_clip_rect, prepend_panel_background};
use crate::script_bridge::OpenTarget;

pub const LEGACY_POST_OFFICE_FRAME_HASH: u32 = 0xde6a_8fb0; // KUiPostOfficeFrame
pub const LEGACY_POST_OFFICE_INBOX_HASH: u32 = 0x4e33_16fa; // KUiPostOfficeInBox
pub const LEGACY_POST_OFFICE_OUTBOX_HASH: u32 = 0x8815_6f48; // KUiPostOfficeOutBox
pub const LEGACY_POST_OFFICE_MAIL_LIST_HASH: u32 = 0xe996_ef01; // KUiPostOfficeMailList
pub const LEGACY_POST_OFFICE_MAIL_HASH: u32 = 0x04fe_6191; // KUiPostOfficeMail
pub(crate) const MAIL_PANEL_HASH: u32 = 0x4A58_3711;

const SCRIPT_MAIL_CLOSE: &str = "__jx2_mail_close()";
const SCRIPT_MAIL_TAB_PREFIX: &str = "__jx2_mail_tab:";
const SCRIPT_MAIL_REFRESH: &str = "__jx2_mail_refresh()";
const SCRIPT_MAIL_READ: &str = "__jx2_mail_read()";
const SCRIPT_MAIL_TAKE_ATTACHMENT: &str = "__jx2_mail_take_attachment()";
const SCRIPT_MAIL_DELETE: &str = "__jx2_mail_delete()";
const SCRIPT_MAIL_SEND: &str = "__jx2_mail_send()";
const SCRIPT_MAIL_REPLY: &str = "__jx2_mail_reply()";
const SCRIPT_MAIL_PREV: &str = "__jx2_mail_prev()";
const SCRIPT_MAIL_NEXT: &str = "__jx2_mail_next()";

const MAIL_PANEL_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=140\nTop=48\nWidth=520\nHeight=440\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=260\nHeight=22\nFont=14\nColor=255,232,160\n$Text=POST OFFICE MAILBOX\n\
[BtnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=452\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[InBox]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=14\nTop=40\nWidth=84\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=InBox\n\
[OutBox]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=104\nTop=40\nWidth=84\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=OutBox\n\
[btnClearMail]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=194\nTop=40\nWidth=84\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Refresh\n\
[txtMailCount]\n._WndType=WndText\n._Parent=Main\nLeft=290\nTop=44\nWidth=216\nHeight=18\nFont=12\nColor=215,225,240\n$Text=0 unread\n\
[btnUp]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=14\nTop=362\nWidth=64\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Prev\n\
[btnDown]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=84\nTop=362\nWidth=64\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next\n\
[btnReplay]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=154\nTop=362\nWidth=76\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Read\n\
[btnTakeOutAttachment]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=236\nTop=362\nWidth=112\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Take Attach\n\
[btnDelete]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=354\nTop=362\nWidth=74\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Delete\n\
[btnBounce]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=434\nTop=362\nWidth=72\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Reply\n\
[btnSend]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=410\nTop=398\nWidth=96\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Send Mail\n";

#[derive(Debug)]
pub(crate) struct MailUiState {
    store: MailStore,
    active_box: MailBoxKind,
    selected_index: usize,
    compose_recipient: String,
    compose_title: String,
    compose_content: String,
    compose_copper: u64,
    list_requested: bool,
    status_banner: Option<String>,
}

impl Default for MailUiState {
    fn default() -> Self {
        Self {
            store: MailStore::default(),
            active_box: MailBoxKind::Inbox,
            selected_index: 0,
            compose_recipient: String::new(),
            compose_title: String::new(),
            compose_content: String::new(),
            compose_copper: 0,
            list_requested: false,
            status_banner: None,
        }
    }
}

impl MailUiState {
    #[cfg(test)]
    pub(crate) fn store(&self) -> &MailStore {
        &self.store
    }

    #[cfg(test)]
    pub(crate) fn store_mut(&mut self) -> &mut MailStore {
        &mut self.store
    }

    #[cfg(test)]
    pub(crate) fn set_compose_draft(
        &mut self,
        recipient: impl Into<String>,
        title: impl Into<String>,
        content: impl Into<String>,
        copper: u64,
    ) {
        self.compose_recipient = recipient.into();
        self.compose_title = title.into();
        self.compose_content = content.into();
        self.compose_copper = copper;
    }

    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(
            hash,
            LEGACY_POST_OFFICE_FRAME_HASH
                | LEGACY_POST_OFFICE_INBOX_HASH
                | LEGACY_POST_OFFICE_OUTBOX_HASH
                | LEGACY_POST_OFFICE_MAIL_LIST_HASH
                | LEGACY_POST_OFFICE_MAIL_HASH
                | MAIL_PANEL_HASH
        )
    }

    fn close_screens(&self, shell: &mut DawnUiShell) {
        let ids: Vec<_> = shell
            .screens()
            .iter()
            .filter(|s| Self::is_own_screen_hash(s.hash))
            .map(|s| s.id)
            .collect();
        for id in ids {
            let _ = shell.close(id);
        }
    }

    fn local_actor_name(session: &GameSession) -> String {
        session
            .sim
            .world
            .local_player
            .and_then(|key| session.sim.world.get(key))
            .map(|entity| entity.name.clone())
            .unwrap_or_default()
    }

    fn active_entries(&self) -> Vec<MailSummaryView> {
        let view = self.store.view();
        match self.active_box {
            MailBoxKind::Inbox => view.inbox,
            MailBoxKind::Outbox => view.outbox,
        }
    }

    fn selected_entry(&self) -> Option<MailSummaryView> {
        let entries = self.active_entries();
        if entries.is_empty() {
            None
        } else {
            let idx = self.selected_index.min(entries.len() - 1);
            entries.into_iter().nth(idx)
        }
    }

    fn dispatch_mail_action(&mut self, req: MailActionRequest, session: &mut GameSession) -> bool {
        // TODO(FEAT-23-STAGE2): feed live S2C 0xa6 mail events from GameSession into MailStore.
        let actor_name = Self::local_actor_name(session);
        match self.store.prepare_action(&req, &actor_name) {
            Ok(op) => {
                session.send_mail_operation(op);
                self.status_banner = self.store.view().last_notice;
                true
            }
            Err(err) => {
                self.status_banner = Some(format!("Mail error: {err:?}"));
                false
            }
        }
    }

    fn bind_mail_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        for close_name in ["CloseBtn", "BtnClose", "btnClose", "Close"] {
            if screen.tree.find(close_name).is_some() {
                set_widget_button(screen, close_name, Some(SCRIPT_MAIL_CLOSE));
            }
        }
        for inbox_name in ["InBox", "BtnInBox", "btnInBox"] {
            if screen.tree.find(inbox_name).is_some() {
                set_widget_button(
                    screen,
                    inbox_name,
                    Some(&format!("{SCRIPT_MAIL_TAB_PREFIX}0")),
                );
            }
        }
        for outbox_name in ["OutBox", "BtnOutBox", "btnOutBox"] {
            if screen.tree.find(outbox_name).is_some() {
                set_widget_button(
                    screen,
                    outbox_name,
                    Some(&format!("{SCRIPT_MAIL_TAB_PREFIX}1")),
                );
            }
        }
        if screen.tree.find("btnClearMail").is_some() {
            set_widget_button(screen, "btnClearMail", Some(SCRIPT_MAIL_REFRESH));
        }
        if screen.tree.find("btnReplay").is_some() {
            set_widget_button(screen, "btnReplay", Some(SCRIPT_MAIL_READ));
        }
        if screen.tree.find("btnTakeOutAttachment").is_some() {
            set_widget_button(
                screen,
                "btnTakeOutAttachment",
                Some(SCRIPT_MAIL_TAKE_ATTACHMENT),
            );
        }
        if screen.tree.find("btnDelete").is_some() {
            set_widget_button(screen, "btnDelete", Some(SCRIPT_MAIL_DELETE));
        }
        if screen.tree.find("btnSend").is_some() {
            set_widget_button(screen, "btnSend", Some(SCRIPT_MAIL_SEND));
        }
        if screen.tree.find("btnBounce").is_some() {
            set_widget_button(screen, "btnBounce", Some(SCRIPT_MAIL_REPLY));
        }
        if screen.tree.find("btnUp").is_some() {
            set_widget_button(screen, "btnUp", Some(SCRIPT_MAIL_PREV));
        }
        if screen.tree.find("btnDown").is_some() {
            set_widget_button(screen, "btnDown", Some(SCRIPT_MAIL_NEXT));
        }
        strip_missing_sprites(screen, |hash| {
            crate::host::sprite_exists_in_pak(pak_source, hash)
        });
    }

    fn sync_widget_labels(&self, screen: &mut OpenScreen) {
        let count_text = format!("{} unread", self.store.unread_count());
        set_text_prop(screen, "txtMailCount", &count_text);
        if let Some(body) = self.store.view().open_body {
            set_text_prop(screen, "txtFrom", &body.sender);
            set_text_prop(screen, "txtCost", &body.cost_copper.to_string());
        }
    }
}

impl ParityScreenModule for MailUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(MAIL_PANEL_INI, MAIL_PANEL_HASH));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        for hash in [
            LEGACY_POST_OFFICE_FRAME_HASH,
            LEGACY_POST_OFFICE_INBOX_HASH,
            LEGACY_POST_OFFICE_OUTBOX_HASH,
            LEGACY_POST_OFFICE_MAIL_LIST_HASH,
            LEGACY_POST_OFFICE_MAIL_HASH,
        ] {
            if let Some(archive) = archives.iter().find(|pak| pak.contains_hash(hash)) {
                if let Ok(doc) = jx2_ui::load_layout_from_pak(archive, hash) {
                    docs.push(prepare_legacy_parity_doc(&doc, hash));
                }
            }
        }
    }

    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        if Self::is_own_screen_hash(screen.hash) {
            self.bind_mail_widgets(screen, pak_source);
        }
    }

    fn hides_party_hud(&self, screen: &OpenScreen) -> bool {
        Self::is_own_screen_hash(screen.hash)
    }

    fn handle_open_target(
        &mut self,
        target: OpenTarget,
        _raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        if target != OpenTarget::Mail {
            return false;
        }
        if ctx
            .shell
            .screens()
            .iter()
            .any(|s| Self::is_own_screen_hash(s.hash))
        {
            self.close_screens(ctx.shell);
            return true;
        }
        if !self.list_requested {
            let last_guid = self
                .store
                .view()
                .inbox
                .last()
                .map_or(0, |summary| summary.guid);
            let _ = self
                .dispatch_mail_action(MailActionRequest::RequestList { last_guid }, ctx.session);
            self.list_requested = true;
        }
        if let Some(open_hash) = crate::host::open_preferred_world_screen(
            ctx.shell,
            ctx.pak_source,
            ctx.audio,
            LEGACY_POST_OFFICE_FRAME_HASH,
            MAIL_PANEL_HASH,
            false,
        ) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == open_hash)
            {
                self.bind_mail_widgets(screen, ctx.pak_source);
                self.sync_widget_labels(screen);
            }
        }
        true
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let UiAction::RunScript(script) = action else {
            return false;
        };
        if let Some(idx_str) = script.strip_prefix(SCRIPT_MAIL_TAB_PREFIX) {
            if let Ok(idx) = idx_str.trim().parse::<usize>() {
                self.active_box = if idx == 1 {
                    MailBoxKind::Outbox
                } else {
                    MailBoxKind::Inbox
                };
                self.selected_index = 0;
                return true;
            }
        }
        match script.as_str() {
            SCRIPT_MAIL_CLOSE => {
                self.close_screens(ctx.shell);
                true
            }
            SCRIPT_MAIL_REFRESH => {
                let last_guid = self.active_entries().last().map_or(0, |m| m.guid);
                let _ = self.dispatch_mail_action(
                    MailActionRequest::RequestList { last_guid },
                    ctx.session,
                );
                true
            }
            SCRIPT_MAIL_READ => {
                if let Some(entry) = self.selected_entry() {
                    let _ = self.dispatch_mail_action(
                        MailActionRequest::ReadMail { guid: entry.guid },
                        ctx.session,
                    );
                } else {
                    self.status_banner = Some("No mail selected".to_owned());
                }
                true
            }
            SCRIPT_MAIL_TAKE_ATTACHMENT => {
                if let Some(entry) = self.selected_entry() {
                    let _ = self.dispatch_mail_action(
                        MailActionRequest::TakeOutAttachment { guid: entry.guid },
                        ctx.session,
                    );
                } else {
                    self.status_banner = Some("No mail selected".to_owned());
                }
                true
            }
            SCRIPT_MAIL_DELETE => {
                if let Some(entry) = self.selected_entry() {
                    let _ = self.dispatch_mail_action(
                        MailActionRequest::DeleteMail { guid: entry.guid },
                        ctx.session,
                    );
                } else {
                    self.status_banner = Some("No mail selected".to_owned());
                }
                true
            }
            SCRIPT_MAIL_REPLY => {
                if let Some(entry) = self.selected_entry() {
                    self.compose_recipient = entry.sender;
                    self.compose_title = format!("Re: {}", entry.title);
                    self.status_banner = Some(format!("Replying to {}", self.compose_recipient));
                }
                true
            }
            SCRIPT_MAIL_SEND => {
                let req = MailActionRequest::SendMail {
                    recipient: self.compose_recipient.clone(),
                    title: self.compose_title.clone(),
                    content: self.compose_content.clone(),
                    copper: self.compose_copper,
                };
                let _ = self.dispatch_mail_action(req, ctx.session);
                true
            }
            SCRIPT_MAIL_PREV => {
                self.selected_index = self.selected_index.saturating_sub(1);
                true
            }
            SCRIPT_MAIL_NEXT => {
                let len = self.active_entries().len();
                if len > 0 {
                    self.selected_index = (self.selected_index + 1).min(len - 1);
                }
                true
            }
            _ => false,
        }
    }

    fn on_input(
        &mut self,
        event: &InputEvent,
        ctx: &mut ParityModuleCtx<'_>,
        result: &mut ShellResult,
    ) -> bool {
        let Some(top) = ctx.shell.screens().last() else {
            return false;
        };
        if !Self::is_own_screen_hash(top.hash) {
            return false;
        }
        let InputEvent::KeyDown { code, .. } = event else {
            return false;
        };
        match code {
            KeyCode::ArrowUp => {
                self.selected_index = self.selected_index.saturating_sub(1);
                result.consumed = true;
                result.redraw = true;
                true
            }
            KeyCode::ArrowDown => {
                let len = self.active_entries().len();
                if len > 0 {
                    self.selected_index = (self.selected_index + 1).min(len - 1);
                }
                result.consumed = true;
                result.redraw = true;
                true
            }
            _ => false,
        }
    }

    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        if let Some(screen) = ctx
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| Self::is_own_screen_hash(s.hash))
        {
            self.sync_widget_labels(screen);
        }
    }

    fn draw_screen_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        viewport: (i32, i32),
        _session: &GameSession,
        _last_cursor: PointI,
        _metrics: &dyn TextMetrics,
    ) {
        if !Self::is_own_screen_hash(screen.hash) {
            return;
        }
        prepend_panel_background(
            screen,
            part,
            viewport,
            [22, 24, 34, 240],
            [156, 140, 102, 255],
        );
        let Some((panel_rect, clip)) = panel_clip_rect(screen, viewport) else {
            return;
        };
        let x = (panel_rect.x + 14).min(panel_rect.x + panel_rect.width);
        let max_w = (panel_rect.x + panel_rect.width - x).max(0);
        let w = (panel_rect.width - 28).max(0).min(max_w);
        let list_y = (panel_rect.y + 72).min(panel_rect.y + panel_rect.height);
        let avail_total_h = (panel_rect.y + panel_rect.height - list_y).max(0);
        let list_h = 164.min(avail_total_h);
        let list_rect = RectI::new(x, list_y, w, list_h);
        let list_clip = list_rect.intersect(&clip);
        if !list_clip.is_empty() {
            append_solid_box(
                part,
                screen.root,
                list_rect,
                [28, 32, 44, 220],
                [92, 106, 130, 255],
                list_clip,
            );
        }

        let body_y = (list_rect.y + list_rect.height + 10).min(panel_rect.y + panel_rect.height);
        let max_body_h = (panel_rect.y + panel_rect.height - body_y).max(0);
        let body_h = 106.min(max_body_h);
        let body_rect = RectI::new(x, body_y, w, body_h);
        let body_clip = body_rect.intersect(&clip);
        if !body_clip.is_empty() {
            append_solid_box(
                part,
                screen.root,
                body_rect,
                [24, 28, 38, 220],
                [82, 96, 120, 255],
                body_clip,
            );
        }

        let entries = self.active_entries();
        let box_name = match self.active_box {
            MailBoxKind::Inbox => "InBox",
            MailBoxKind::Outbox => "OutBox",
        };
        if !list_clip.is_empty() {
            let text_pad_x = 8.min(list_rect.width / 4);
            let text_w = (list_rect.width - text_pad_x * 2).max(1);
            let header = format!(
                "[{box_name}] {} mails ({} unread)",
                entries.len(),
                self.store.unread_count()
            );
            push_overlay_text(
                part,
                screen,
                list_clip,
                RectI::new(list_rect.x + text_pad_x, list_rect.y + 6, text_w, 18),
                &header,
                [255, 226, 156],
            );

            let rows_top = list_rect.y + 28;
            let avail_rows_h = (list_rect.y + list_rect.height - 4 - rows_top).max(0);
            let max_visible = (avail_rows_h / 20) as usize;
            let selected_idx = self.selected_index.min(entries.len().saturating_sub(1));
            let window = visible_window_range(entries.len(), selected_idx, max_visible);
            for (vis_idx, entry_idx) in window.enumerate() {
                let mail = &entries[entry_idx];
                let selected = entry_idx == selected_idx;
                let prefix = if selected { ">" } else { " " };
                let read_tag = if mail.read { "Read" } else { "NEW" };
                let attach_tag = if mail.has_attachment && !mail.attachment_taken {
                    " [Attach]"
                } else {
                    ""
                };
                let peer = match self.active_box {
                    MailBoxKind::Inbox => &mail.sender,
                    MailBoxKind::Outbox => &mail.recipient,
                };
                let line = format!("{prefix} [{read_tag}] {peer}: {}{attach_tag}", mail.title);
                push_overlay_text(
                    part,
                    screen,
                    list_clip,
                    RectI::new(
                        list_rect.x + text_pad_x,
                        rows_top + (vis_idx as i32) * 20,
                        text_w,
                        18,
                    ),
                    &line,
                    if selected {
                        [255, 232, 160]
                    } else {
                        [220, 228, 240]
                    },
                );
            }
        }

        if !body_clip.is_empty() {
            let text_pad_x = 8.min(body_rect.width / 4);
            let text_w = (body_rect.width - text_pad_x * 2).max(1);
            let body_view = self.store.view().open_body;
            let body_lines = match body_view {
                Some(body) => vec![
                    format!("From: {} | Title: {}", body.sender, body.title),
                    format!("Body: {}", body.content),
                    format!(
                        "Attachments: {} | Silver: {} | Taken: {}",
                        body.attachments.len(),
                        body.silver_copper,
                        body.attachment_taken
                    ),
                ],
                None => vec![
                    format!(
                        "Draft To: {} | Title: {}",
                        self.compose_recipient, self.compose_title
                    ),
                    self.status_banner
                        .clone()
                        .unwrap_or_else(|| "Select a mail and click Read".to_owned()),
                ],
            };
            for (idx, line) in body_lines.iter().enumerate() {
                let line_y = body_rect.y + 8 + (idx as i32) * 22;
                if line_y + 18 > body_rect.y + body_rect.height {
                    break;
                }
                push_overlay_text(
                    part,
                    screen,
                    body_clip,
                    RectI::new(body_rect.x + text_pad_x, line_y, text_w, 18),
                    line,
                    [214, 226, 242],
                );
            }
        }
    }

    fn reset(&mut self) {
        self.store.clear();
        self.active_box = MailBoxKind::Inbox;
        self.selected_index = 0;
        self.compose_recipient.clear();
        self.compose_title.clear();
        self.compose_content.clear();
        self.compose_copper = 0;
        self.list_requested = false;
        self.status_banner = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_protocol::{C2sMailOperation, ClientPacket};
    use jx2_social::{
        MailAttachmentItemView, S2cDeleteMailResult, S2cMailBody, S2cMailList, S2cMailListEntry,
        S2cTakeOutAttachmentResult,
    };
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::LayoutLoader;
    use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
    use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
    use std::path::PathBuf;
    use std::sync::Arc;

    fn test_session() -> Option<GameSession> {
        let client_dir = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
        if !client_dir.exists() {
            return None;
        }
        let data_dir = client_dir.join("data");
        let mut vfs = VirtualFileSystem::new(&client_dir, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = data_dir.join(pak_name);
            if !pak_path.exists() {
                return None;
            }
            vfs.add_package(PakArchive::open(pak_path).ok()?);
        }
        let sim = WorldSimulation::new(Arc::new(vfs)).ok()?;
        Some(GameSession::new(sim))
    }

    #[test]
    fn open_mail_panel_and_drive_c2s_0x69_operations() {
        let Some(mut session) = test_session() else {
            eprintln!("Skipping mail host test: client data dir missing");
            return;
        };
        let mut state = MailUiState::default();
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: None,
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };

        assert!(state.handle_open_target(OpenTarget::Mail, "mail", &mut ctx));
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == MAIL_PANEL_HASH));
        let packets = ctx.session.drain_outbound_packets();
        assert_eq!(
            packets,
            vec![ClientPacket::MailOperation(Box::new(
                C2sMailOperation::Action {
                    sub_cmd: 4,
                    target_name: String::new(),
                    param1: 0,
                    param2: 0,
                }
            ))]
        );

        let mail_guid = 0x0000_0002_0000_002au64;
        state.store_mut().apply_mail_list(&S2cMailList {
            replace_mailbox: Some(MailBoxKind::Inbox),
            entries: vec![S2cMailListEntry {
                guid: mail_guid,
                mailbox: MailBoxKind::Inbox,
                sender: "BangChu".to_owned(),
                recipient: "Hero".to_owned(),
                title: "Gift".to_owned(),
                read: false,
                has_attachment: true,
                attachment_taken: false,
                silver_copper: 500,
                left_seconds: 3600,
                mail_type: 1,
            }],
        });

        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_MAIL_READ.into()), &mut ctx));
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_MAIL_TAKE_ATTACHMENT.into()),
            &mut ctx
        ));
        state.store_mut().apply_mail_body(&S2cMailBody {
            guid: mail_guid,
            sender: "BangChu".to_owned(),
            recipient: "Hero".to_owned(),
            title: "Gift".to_owned(),
            content: "Take this".to_owned(),
            silver_copper: 500,
            attachment_taken: false,
            attachments: vec![MailAttachmentItemView {
                item_name: "GoldBox".to_owned(),
                item_genre: 2,
                item_detail: 1,
                item_particular: 10,
                count: 1,
            }],
            cost_copper: 0,
        });
        state
            .store_mut()
            .apply_take_out_attachment_result(&S2cTakeOutAttachmentResult {
                item_or_sender: "GoldBox".to_owned(),
                result: 0,
                mail_guid_lo: 0x2a,
                mail_guid_hi: 2,
            });
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_MAIL_DELETE.into()), &mut ctx));
        state
            .store_mut()
            .apply_delete_mail_result(&S2cDeleteMailResult {
                info: "ok".to_owned(),
                result: 0,
                mail_guid_lo: 0x2a,
                mail_guid_hi: 2,
            });
        assert!(state.store().view().inbox.is_empty());

        state.set_compose_draft("KiemKhach", "Hello", "Test body", 100);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_MAIL_SEND.into()), &mut ctx));

        let ops = ctx.session.drain_outbound_packets();
        assert_eq!(ops.len(), 4);
    }

    #[test]
    fn real_pak_post_office_layout_clamps_overlay_and_scrolls_selected_window() {
        let Some(mut session) = test_session() else {
            eprintln!("Skipping real PAK mail layout test: client data dir missing");
            return;
        };
        let data_dir = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data");
        let Ok(Some(pak_source)) = crate::host::open_legacy_sprite_source(&data_dir) else {
            eprintln!("Skipping real PAK mail layout test: PAKs missing");
            return;
        };

        let state_mod = MailUiState::default();
        let mut docs = Vec::new();
        state_mod.default_layouts(&mut docs);
        {
            let borrowed = pak_source.borrow();
            state_mod.load_layouts(borrowed.archives(), &mut docs);
        }
        assert!(
            docs.iter().any(|d| d.hash == LEGACY_POST_OFFICE_FRAME_HASH),
            "load_layouts must load 0xde6a_8fb0 from real PAKs"
        );

        let mut state = MailUiState::default();
        let entries: Vec<S2cMailListEntry> = (0..12)
            .map(|i| S2cMailListEntry {
                guid: (i as u64) + 1,
                mailbox: MailBoxKind::Inbox,
                sender: format!("Sender{i:02}"),
                recipient: "Hero".to_owned(),
                title: format!("Title{i:02}"),
                read: i % 2 == 0,
                has_attachment: false,
                attachment_taken: true,
                silver_copper: 0,
                left_seconds: 3600,
                mail_type: 1,
            })
            .collect();
        state.store_mut().apply_mail_list(&S2cMailList {
            replace_mailbox: Some(MailBoxKind::Inbox),
            entries,
        });

        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: Some(&pak_source),
            vfs: None,
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };

        assert!(state.handle_open_target(OpenTarget::Mail, "mail", &mut ctx));
        let screen = ctx
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_POST_OFFICE_FRAME_HASH)
            .expect("0xde6a_8fb0 must open as preferred layout");
        let (panel_rect, _) = panel_clip_rect(screen, (800, 600)).expect("panel rect");

        for _ in 0..10 {
            assert!(state
                .handle_ui_action(&UiAction::RunScript(SCRIPT_MAIL_NEXT.to_owned()), &mut ctx,));
        }

        let screen = ctx
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_POST_OFFICE_FRAME_HASH)
            .unwrap();
        let mut dl = DrawList::default();
        let metrics = jx2_ui::widgets::FixedMetrics { per_char: 7 };
        state.draw_screen_overlay(
            screen,
            &mut dl,
            (800, 600),
            ctx.session,
            ctx.last_cursor,
            &metrics,
        );

        for quad in dl.quads() {
            assert_eq!(
                quad.dst.intersect(&panel_rect),
                quad.dst,
                "quad {:?} overflowed 0xde6a_8fb0 panel {:?}",
                quad.dst,
                panel_rect
            );
        }
        for cmd in dl.texts() {
            assert_eq!(
                cmd.rect.intersect(&panel_rect),
                cmd.rect,
                "text {:?} ({}) overflowed 0xde6a_8fb0 panel {:?}",
                cmd.rect,
                cmd.text,
                panel_rect
            );
            assert_eq!(cmd.scissor.intersect(&panel_rect), cmd.scissor);
        }
        assert!(
            dl.texts()
                .any(|t| t.text.contains("> [") && t.text.contains("Title10")),
            "scroll window must track selected mail Title10"
        );
    }
}
