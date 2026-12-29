//! In-game mailbox (`KUiPostOfficeFrame` / `InBox` / `OutBox` / `MailList` / `Mail`) UI state (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;

use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode;
use jx2_app::{GameSession, ParityS2cEvent};
use jx2_social::{MailActionRequest, MailBoxKind, MailPanelView, MailSummaryView};
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    parse_layout, DawnUiShell, LayoutDoc, OpenScreen, RawValue, ShellResult, UiAction, WidgetFlags,
    WndClass,
};
#[cfg(test)]
use jx2_ui::{DrawList, PointI};
use jx2_vfs::PakArchive;

use crate::host::enhance::prepare_legacy_parity_doc;
use crate::host::trade::set_text_prop;
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::{
    hide_widget, reparent_unlinked_to_root, set_widget_button, strip_missing_sprites,
};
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

fn find_section_ci(doc: &LayoutDoc, name: &str) -> Option<usize> {
    doc.sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(name))
}

fn offset_section_origin(sec: &mut jx2_ui::WidgetDef, dx: i32, dy: i32) {
    let left = sec.get_i32("Left").unwrap_or(0) + dx;
    let top = sec.get_i32("Top").unwrap_or(0) + dy;
    for bag in std::iter::once(&mut sec.explicit).chain(sec.resolved.as_mut()) {
        bag.insert("Left", RawValue::text(left.to_string()));
        bag.insert("Top", RawValue::text(top.to_string()));
    }
}

/// Composes `0xde6a_8fb0` (`KUiPostOfficeFrame`) with `InBox`, `OutBox`, `MailList`, and `Mail` sub-layouts.
pub(crate) fn compose_legacy_post_office_layout(
    frame: &LayoutDoc,
    children: [(&str, Option<&LayoutDoc>); 4],
) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(frame, LEGACY_POST_OFFICE_FRAME_HASH);
    reparent_unlinked_to_root(&mut doc, "Main");
    let Some(frame_main) = find_section_ci(&doc, "Main").or(doc.root) else {
        return doc;
    };
    for (prefix, sub_opt) in children {
        let Some(sub_doc) = sub_opt else {
            continue;
        };
        let offset = doc.sections.len();
        let sub_main = find_section_ci(sub_doc, "Main").or(sub_doc.root);
        let inbox_main = find_section_ci(&doc, "InBox/Main");
        let pane_origin = inbox_main
            .or_else(|| find_section_ci(&doc, "imgBkg"))
            .map(|idx| {
                let s = &doc.sections[idx];
                (
                    s.get_i32("Left").unwrap_or(0),
                    s.get_i32("Top").unwrap_or(0),
                )
            })
            .unwrap_or((0, 0));
        let mail_img_att = (prefix == "Mail")
            .then(|| find_section_ci(sub_doc, "imgAttachment").map(|p| offset + p))
            .flatten();
        for (i, sec) in sub_doc.sections.iter().enumerate() {
            let mut cloned = sec.clone();
            cloned.name = format!("{prefix}/{}", cloned.name).into();
            cloned.parent_index = if Some(i) == sub_main {
                if prefix == "MailList" {
                    inbox_main.or(Some(frame_main))
                } else {
                    if prefix == "Mail" {
                        offset_section_origin(&mut cloned, pane_origin.0, pane_origin.1);
                    }
                    Some(frame_main)
                }
            } else if prefix == "Mail" && sec.name.eq_ignore_ascii_case("objAttachment") {
                mail_img_att
                    .or_else(|| sub_main.map(|p| offset + p))
                    .or(Some(frame_main))
            } else {
                cloned
                    .parent_index
                    .or(sub_main)
                    .map(|p| offset + p)
                    .or(Some(frame_main))
            };
            cloned.implicit_parent = false;
            doc.sections.push(cloned);
        }
    }
    doc.root = Some(frame_main);
    doc
}

fn set_widget_edit(screen: &mut OpenScreen, name: &str, max_len: &str, numeric: bool) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    if let Some(w) = screen.tree.widget_mut(id) {
        w.class = WndClass::WndEdit;
        w.flags.insert(WidgetFlags::INTERACTIVE);
        w.flags.remove(WidgetFlags::DUMMY);
        w.props.insert("Font", RawValue::text("12"));
        w.props.insert("Color", RawValue::text("255,255,255"));
        w.props.insert("MaxLen", RawValue::text(max_len));
        if numeric {
            w.props.insert("Type", RawValue::text("1"));
        }
    }
    screen.clear_edit(id);
}

impl MailUiState {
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

    fn active_entries<'a>(&self, view: &'a MailPanelView) -> &'a [MailSummaryView] {
        match self.active_box {
            MailBoxKind::Inbox => &view.inbox,
            MailBoxKind::Outbox => &view.outbox,
        }
    }

    fn selected_entry<'a>(&self, view: &'a MailPanelView) -> Option<&'a MailSummaryView> {
        let entries = self.active_entries(view);
        (!entries.is_empty()).then(|| &entries[self.selected_index.min(entries.len() - 1)])
    }

    /// Dispatches a `C2S 0x69` mail operation through `GameSession`'s authoritative mail store (§2.2).
    fn dispatch_mail_action(&mut self, req: MailActionRequest, session: &mut GameSession) -> bool {
        match session.prepare_mail_action(&req) {
            Ok(()) => {
                self.status_banner = session.mail_view().last_notice;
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
        for close_name in [
            "InBox/btnClose",
            "OutBox/btnClose",
            "CloseBtn",
            "BtnClose",
            "btnClose",
            "Close",
        ] {
            if screen.tree.find(close_name).is_some() {
                set_widget_button(screen, close_name, Some(SCRIPT_MAIL_CLOSE));
            }
        }
        for inbox_name in ["btnPage_0", "InBox", "BtnInBox", "btnInBox"] {
            if screen.tree.find(inbox_name).is_some() {
                set_widget_button(
                    screen,
                    inbox_name,
                    Some(&format!("{SCRIPT_MAIL_TAB_PREFIX}0")),
                );
            }
        }
        for outbox_name in ["btnPage_1", "OutBox", "BtnOutBox", "btnOutBox"] {
            if screen.tree.find(outbox_name).is_some() {
                set_widget_button(
                    screen,
                    outbox_name,
                    Some(&format!("{SCRIPT_MAIL_TAB_PREFIX}1")),
                );
            }
        }
        for (names, script) in [
            (
                &["InBox/btnClearMail", "btnClearMail"][..],
                SCRIPT_MAIL_REFRESH,
            ),
            (&["InBox/btnReplay", "btnReplay"][..], SCRIPT_MAIL_READ),
            (
                &["Mail/btnTakeOutAttachment", "btnTakeOutAttachment"][..],
                SCRIPT_MAIL_TAKE_ATTACHMENT,
            ),
            (&["InBox/btnDelete", "btnDelete"][..], SCRIPT_MAIL_DELETE),
            (&["OutBox/btnSend", "btnSend"][..], SCRIPT_MAIL_SEND),
            (&["InBox/btnBounce", "btnBounce"][..], SCRIPT_MAIL_REPLY),
            (&["MailList/btnUp", "btnUp"][..], SCRIPT_MAIL_PREV),
            (&["MailList/btnDown", "btnDown"][..], SCRIPT_MAIL_NEXT),
        ] {
            for name in names {
                if screen.tree.find(name).is_some() {
                    set_widget_button(screen, name, Some(script));
                }
            }
        }
        for (name, max_len, numeric) in [
            ("Mail/editName", "32", false),
            ("Mail/editTitle", "64", false),
            ("Mail/editContent", "500", false),
            ("Mail/editGold", "4", true),
            ("Mail/editSilver", "2", true),
            ("Mail/editCopper", "2", true),
        ] {
            set_widget_edit(screen, name, max_len, numeric);
        }
        for (name, class) in [
            ("Mail/objAttachment", WndClass::WndObjectBox),
            ("OutBox/PlayerList", WndClass::WndList),
        ] {
            if let Some(id) = screen.tree.find(name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.class = class;
                    w.flags.insert(WidgetFlags::INTERACTIVE);
                    w.flags.remove(WidgetFlags::DUMMY);
                }
            }
        }
        for prefix in ["InBox/ListBK", "OutBox/ListBK", "Mail/BK"] {
            for suffix in [
                "Content",
                "LineTop",
                "LineBottom",
                "LineLeft",
                "LineRight",
                "CornerLeftTop",
                "CornerLeftBottom",
                "CornerRightTop",
                "CornerRightBottom",
            ] {
                hide_widget(screen, &format!("{prefix}_{suffix}"));
            }
        }
        for prefix in ["InBox/FilterList", "OutBox/FilterList"] {
            for suffix in ["Edit", "List", "Scroll", "Scroll_Btn"] {
                hide_widget(screen, &format!("{prefix}_{suffix}"));
            }
        }
        for (name, width, height) in [
            ("txtTitle", 160, 18),
            ("InBox/txtMailCount", 160, 16),
            ("Mail/txtCost", 48, 16),
        ] {
            if let Some(id) = screen.tree.find(name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    if w.local.width == 0 || w.local.height == 0 {
                        w.local.width = width;
                        w.local.height = height;
                    }
                }
            }
        }
        screen.tree.reflow();
        strip_missing_sprites(screen, |hash| {
            crate::host::sprite_exists_in_pak(pak_source, hash)
        });
    }

    fn sync_widget_labels(&self, screen: &mut OpenScreen, view: &MailPanelView) {
        for name in ["InBox/Main", "MailList/Main"] {
            if let Some(id) = screen.tree.find(name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.flags
                        .set(WidgetFlags::HIDDEN, self.active_box != MailBoxKind::Inbox);
                }
            }
        }
        if let Some(id) = screen.tree.find("OutBox/Main") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags
                    .set(WidgetFlags::HIDDEN, self.active_box != MailBoxKind::Outbox);
            }
        }
        if let Some(id) = screen.tree.find("Mail/Main") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::HIDDEN);
            }
        }
        let count_text = format!("{} unread", view.unread_count);
        for name in ["InBox/txtMailCount", "txtMailCount"] {
            set_text_prop(screen, name, &count_text);
        }
        if let Some(body) = view.open_body.as_ref() {
            for name in ["MailList/txtFrom", "txtFrom"] {
                set_text_prop(screen, name, &body.sender);
            }
            for name in ["Mail/txtCost", "txtCost"] {
                set_text_prop(screen, name, &body.cost_copper.to_string());
            }
            set_text_prop(screen, "MailList/txtTitle", &body.title);
            let attach_tip = if body.attachments.is_empty() {
                String::new()
            } else {
                body.attachments
                    .iter()
                    .map(|item| format!("{} x{}", item.item_name, item.count))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            if let Some(id) = screen.tree.find("Mail/objAttachment") {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.props.insert("$Tip", RawValue::text(attach_tip));
                }
            }
        }
        let tip = self.status_banner.as_deref().unwrap_or("");
        for name in ["InBox/txtMailCount", "txtMailCount", "txtTitle"] {
            if let Some(id) = screen.tree.find(name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.props.insert("$Tip", RawValue::text(tip));
                }
            }
        }
    }
}

impl ParityScreenModule for MailUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(MAIL_PANEL_INI, MAIL_PANEL_HASH));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        let load = |hash: u32| {
            archives
                .iter()
                .find(|pak| pak.contains_hash(hash))
                .and_then(|pak| jx2_ui::load_layout_from_pak(pak, hash).ok())
        };
        let frame = load(LEGACY_POST_OFFICE_FRAME_HASH);
        let inbox = load(LEGACY_POST_OFFICE_INBOX_HASH);
        let outbox = load(LEGACY_POST_OFFICE_OUTBOX_HASH);
        let mail_list = load(LEGACY_POST_OFFICE_MAIL_LIST_HASH);
        let mail = load(LEGACY_POST_OFFICE_MAIL_HASH);
        if let Some(frame) = frame {
            docs.push(compose_legacy_post_office_layout(
                &frame,
                [
                    ("InBox", inbox.as_ref()),
                    ("OutBox", outbox.as_ref()),
                    ("MailList", mail_list.as_ref()),
                    ("Mail", mail.as_ref()),
                ],
            ));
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
            let last_guid = ctx
                .session
                .mail_view()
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
            let view = ctx.session.mail_view();
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == open_hash)
            {
                self.bind_mail_widgets(screen, ctx.pak_source);
                self.sync_widget_labels(screen, &view);
            }
        }
        true
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        if let UiAction::TextCommitted { widget, text } = action {
            if let Some(screen) = ctx
                .shell
                .screens()
                .iter()
                .find(|s| Self::is_own_screen_hash(s.hash))
            {
                let find = |n| screen.tree.find(n) == Some(*widget);
                if find("Mail/editName") {
                    self.compose_recipient = text.trim().to_owned();
                    return true;
                } else if find("Mail/editTitle") {
                    self.compose_title = text.trim().to_owned();
                    return true;
                } else if find("Mail/editContent") {
                    self.compose_content = text.clone();
                    return true;
                } else if find("Mail/editGold")
                    || find("Mail/editSilver")
                    || find("Mail/editCopper")
                {
                    let parse = |n| {
                        let raw = if find(n) {
                            text.clone()
                        } else {
                            screen
                                .tree
                                .find(n)
                                .map(|id| screen.edit_value(id))
                                .unwrap_or_default()
                        };
                        raw.trim().parse::<u64>().unwrap_or(0)
                    };
                    self.compose_copper = parse("Mail/editGold")
                        .saturating_mul(10_000)
                        .saturating_add(parse("Mail/editSilver").saturating_mul(100))
                        .saturating_add(parse("Mail/editCopper"));
                    return true;
                }
            }
            return false;
        }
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
                if let Some(screen) = ctx
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| Self::is_own_screen_hash(s.hash))
                {
                    let view = ctx.session.mail_view();
                    self.sync_widget_labels(screen, &view);
                }
                return true;
            }
        }
        match script.as_str() {
            SCRIPT_MAIL_CLOSE => {
                self.close_screens(ctx.shell);
                true
            }
            SCRIPT_MAIL_REFRESH => {
                let view = ctx.session.mail_view();
                let last_guid = self.active_entries(&view).last().map_or(0, |m| m.guid);
                let _ = self.dispatch_mail_action(
                    MailActionRequest::RequestList { last_guid },
                    ctx.session,
                );
                true
            }
            SCRIPT_MAIL_READ => {
                let view = ctx.session.mail_view();
                if let Some(entry) = self.selected_entry(&view) {
                    let guid = entry.guid;
                    let _ = self
                        .dispatch_mail_action(MailActionRequest::ReadMail { guid }, ctx.session);
                } else {
                    self.status_banner = Some("No mail selected".to_owned());
                }
                true
            }
            SCRIPT_MAIL_TAKE_ATTACHMENT => {
                let view = ctx.session.mail_view();
                if let Some(entry) = self.selected_entry(&view) {
                    let guid = entry.guid;
                    let _ = self.dispatch_mail_action(
                        MailActionRequest::TakeOutAttachment { guid },
                        ctx.session,
                    );
                } else {
                    self.status_banner = Some("No mail selected".to_owned());
                }
                true
            }
            SCRIPT_MAIL_DELETE => {
                let view = ctx.session.mail_view();
                if let Some(entry) = self.selected_entry(&view) {
                    let guid = entry.guid;
                    let _ = self
                        .dispatch_mail_action(MailActionRequest::DeleteMail { guid }, ctx.session);
                } else {
                    self.status_banner = Some("No mail selected".to_owned());
                }
                true
            }
            SCRIPT_MAIL_REPLY => {
                let view = ctx.session.mail_view();
                if let Some(entry) = self.selected_entry(&view) {
                    let sender = entry.sender.clone();
                    let title = entry.title.clone();
                    self.set_compose_draft(sender, format!("Re: {title}"), "", 0);
                    self.status_banner = Some(format!("Replying to {}", self.compose_recipient));
                    if let Some(screen) = ctx
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| Self::is_own_screen_hash(s.hash))
                    {
                        if let Some(id) = screen.tree.find("Mail/editName") {
                            screen.set_edit_text(id, &self.compose_recipient);
                        }
                        if let Some(id) = screen.tree.find("Mail/editTitle") {
                            screen.set_edit_text(id, &self.compose_title);
                        }
                    }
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
                let view = ctx.session.mail_view();
                let len = self.active_entries(&view).len();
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
                let view = ctx.session.mail_view();
                let len = self.active_entries(&view).len();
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

    fn on_parity_s2c(&mut self, event: &ParityS2cEvent, ctx: &mut ParityModuleCtx<'_>) -> bool {
        if let ParityS2cEvent::MailOperation(_) = event {
            let view = ctx.session.mail_view();
            self.status_banner = view.last_notice.clone();
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| Self::is_own_screen_hash(s.hash))
            {
                self.sync_widget_labels(screen, &view);
            }
            return true;
        }
        false
    }

    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        let view = ctx.session.mail_view();
        if let Some(screen) = ctx
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| Self::is_own_screen_hash(s.hash))
        {
            self.sync_widget_labels(screen, &view);
        }
    }

    fn reset(&mut self) {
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
    use jx2_protocol::{
        C2sMailOperation, ClientPacket, ProtocolDispatcher, S2cMailOperation, ServerPacket,
    };
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::LayoutLoader;
    use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
    use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
    use std::path::PathBuf;
    use std::sync::Arc;

    fn feed_mail_s2c(session: &mut GameSession, op: S2cMailOperation) {
        let bytes = ProtocolDispatcher::new()
            .encode_s2c(&ServerPacket::MailOperation(Box::new(op)))
            .expect("encode S2C 0xa6");
        assert!(session.feed_network_frame(&bytes));
    }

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

        let mail_guid_lo = 0x2a;
        let mail_guid_hi = 2;
        let seed_outbox = S2cMailOperation::SendResult {
            recipient: "BangChu".to_owned(),
            result: 0,
            mail_guid_lo,
            mail_guid_hi,
        };
        feed_mail_s2c(ctx.session, seed_outbox.clone());
        assert!(state.on_parity_s2c(
            &ParityS2cEvent::MailOperation(Box::new(seed_outbox)),
            &mut ctx,
        ));
        assert_eq!(ctx.session.mail_view().outbox.len(), 1);

        assert!(state.handle_ui_action(
            &UiAction::RunScript(format!("{SCRIPT_MAIL_TAB_PREFIX}1")),
            &mut ctx,
        ));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_MAIL_READ.into()), &mut ctx));

        let announce = S2cMailOperation::NewMailAnnounce {
            sender: "BangChu".to_owned(),
        };
        feed_mail_s2c(ctx.session, announce.clone());
        assert!(state.on_parity_s2c(&ParityS2cEvent::MailOperation(Box::new(announce)), &mut ctx,));
        assert!(ctx.session.mail_view().new_mail_announced);

        state.set_compose_draft("KiemKhach", "Hello", "Test body", 100);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_MAIL_SEND.into()), &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_MAIL_DELETE.into()), &mut ctx));

        let ops = ctx.session.drain_outbound_packets();
        assert_eq!(ops.len(), 3, "expected sub 6, sub 0, sub 9: {ops:?}");
        assert!(matches!(
            &ops[0],
            ClientPacket::MailOperation(op)
                if matches!(op.as_ref(), C2sMailOperation::Action { sub_cmd: 6, .. })
        ));
        assert!(matches!(
            &ops[1],
            ClientPacket::MailOperation(op)
                if matches!(op.as_ref(), C2sMailOperation::SendRaw { data } if !data.is_empty())
        ));
        assert!(matches!(
            &ops[2],
            ClientPacket::MailOperation(op)
                if matches!(op.as_ref(), C2sMailOperation::Action { sub_cmd: 9, .. })
        ));

        let del_res = S2cMailOperation::DeleteMailResult {
            info: "ok".to_owned(),
            result: 0,
            mail_guid_lo,
            mail_guid_hi,
        };
        feed_mail_s2c(ctx.session, del_res.clone());
        assert!(state.on_parity_s2c(&ParityS2cEvent::MailOperation(Box::new(del_res)), &mut ctx,));
        assert!(ctx.session.mail_view().outbox.is_empty());
        assert!(!ctx.session.mail_view().new_mail_announced);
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
        {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_POST_OFFICE_FRAME_HASH)
                .expect("0xde6a_8fb0 must open as preferred layout");
            let abs_of = |name: &str| {
                let id = screen
                    .tree
                    .find(name)
                    .unwrap_or_else(|| panic!("missing {name}"));
                screen.tree.widget(id).unwrap().absolute
            };
            let find_id = |name: &str| screen.tree.find(name).expect(name);
            let is_visible = |name: &str| screen.tree.is_visible(find_id(name));

            assert!(screen.tree.find("InBox/Main").is_some());
            assert!(screen.tree.find("OutBox/Main").is_some());
            assert!(screen.tree.find("MailList/Main").is_some());
            assert!(screen.tree.find("Mail/Main").is_some());
            assert!(is_visible("InBox/Main"));
            assert!(!is_visible("OutBox/Main"));

            let frame_main = abs_of("Main");
            let mail_list = abs_of("MailList/Main");
            let list_bk = abs_of("InBox/ListBK");
            assert_eq!(
                (mail_list.x - frame_main.x, mail_list.y - frame_main.y),
                (19, 108)
            );
            assert_eq!((mail_list.x, mail_list.y), (list_bk.x, list_bk.y));

            let mail_main = abs_of("Mail/Main");
            let img_bkg = abs_of("imgBkg");
            assert_eq!(mail_main.y, img_bkg.y);
            assert_eq!(mail_main.y - frame_main.y, 68);

            let obj_att = abs_of("Mail/objAttachment");
            let img_att = abs_of("Mail/imgAttachment");
            assert_eq!((obj_att.x - img_att.x, obj_att.y - img_att.y), (3, 3));

            for name in [
                "Mail/editName",
                "Mail/editTitle",
                "Mail/editContent",
                "Mail/editGold",
                "Mail/editSilver",
                "Mail/editCopper",
            ] {
                let w = screen.tree.widget(find_id(name)).unwrap();
                assert_eq!(w.class, WndClass::WndEdit, "{name} must be WndEdit");
            }
            assert_eq!(
                screen
                    .tree
                    .widget(find_id("Mail/objAttachment"))
                    .unwrap()
                    .class,
                WndClass::WndObjectBox
            );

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
            assert_eq!(dl.quads().count(), 0);
            assert_eq!(dl.texts().count(), 0);
        }

        assert!(state.handle_ui_action(
            &UiAction::RunScript(format!("{SCRIPT_MAIL_TAB_PREFIX}1")),
            &mut ctx,
        ));
        {
            let metrics = jx2_ui::widgets::FixedMetrics { per_char: 7 };
            state.tick(&mut ctx, &metrics);
        }
        {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_POST_OFFICE_FRAME_HASH)
                .unwrap();
            assert!(screen
                .tree
                .is_visible(screen.tree.find("OutBox/Main").unwrap()));
            assert!(!screen
                .tree
                .is_visible(screen.tree.find("InBox/Main").unwrap()));
        }

        let edits: Vec<_> = [
            ("Mail/editName", "Ally"),
            ("Mail/editTitle", "Hi"),
            ("Mail/editContent", "Body"),
        ]
        .into_iter()
        .map(|(name, value)| {
            let widget = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_POST_OFFICE_FRAME_HASH)
                .unwrap()
                .tree
                .find(name)
                .unwrap();
            (widget, value)
        })
        .collect();
        ctx.session.drain_outbound_packets();
        for (widget, value) in edits {
            assert!(state.handle_ui_action(
                &UiAction::TextCommitted {
                    widget,
                    text: value.to_owned(),
                },
                &mut ctx,
            ));
        }
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_MAIL_SEND.into()), &mut ctx));
        assert!(ctx.session.drain_outbound_packets().iter().any(|p| matches!(
            p,
            ClientPacket::MailOperation(op) if matches!(op.as_ref(), C2sMailOperation::SendRaw { data } if !data.is_empty())
        )));
    }
}
