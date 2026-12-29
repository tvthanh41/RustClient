//! Extended friends, social relation (`KUiChatCentre`, `F6`), and blacklist UI state (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;

use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode;
use jx2_app::{GameSession, ParityS2cEvent};
use jx2_social::{FriendActionRequest, FriendPanelView, RelationKind, SPOUSE_GROUP_NAME};
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::{list_spec, ListModel, TextMetrics};
use jx2_ui::{
    parse_layout, DawnUiShell, LayoutDoc, OpenScreen, RawValue, ShellResult, UiAction, WidgetFlags,
    WndClass,
};
use jx2_vfs::PakArchive;

use super::ui_helpers::set_text_prop;
use crate::host::ui_helpers::prepare_legacy_parity_doc;
use crate::host::world_huds::SCRIPT_INTERACTIVE_ADD_FRIEND;
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::{set_widget_button, strip_missing_sprites};
use crate::script_bridge::OpenTarget;

pub const LEGACY_CHAT_CENTRE_HASH: u32 = 0x701d_2957; // \ui\第三版\好友界面.ini (KUiChatCentre)
pub(crate) const FRIENDS_PANEL_HASH: u32 = 0x4A58_3710;

const SCRIPT_FRIENDS_CLOSE: &str = "__jx2_friends_close()";
const SCRIPT_FRIENDS_TAB_PREFIX: &str = "__jx2_friends_tab:";
const SCRIPT_FRIENDS_SYNC: &str = "__jx2_friends_sync()";
const SCRIPT_FRIENDS_ADD_NEAREST: &str = "__jx2_friends_add_nearest()";
const SCRIPT_FRIENDS_WHISPER: &str = "__jx2_friends_whisper()";
const SCRIPT_FRIENDS_TOGGLE_INVIS: &str = "__jx2_friends_toggle_invis()";
const SCRIPT_FRIENDS_BLACKLIST_SELECTED: &str = "__jx2_friends_blacklist_selected()";
const SCRIPT_FRIENDS_REMOVE_SELECTED: &str = "__jx2_friends_remove_selected()";
const SCRIPT_FRIENDS_PREV: &str = "__jx2_friends_prev()";
const SCRIPT_FRIENDS_NEXT: &str = "__jx2_friends_next()";

const FRIENDS_PANEL_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=160\nTop=60\nWidth=360\nHeight=420\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=220\nHeight=22\nFont=14\nColor=255,232,160\n$Text=FRIENDS (F6)\n\
[CloseBtn]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=292\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[BtnFriend]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=12\nTop=40\nWidth=76\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Friends\n\
[UnitBtnBrother]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=94\nTop=40\nWidth=84\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Family/Spouse\n\
[BtnEnemy]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=184\nTop=40\nWidth=76\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Enemies\n\
[BtnReject]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=266\nTop=40\nWidth=82\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Blacklist\n\
[FindBtn]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=12\nTop=348\nWidth=78\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Sync\n\
[CardBtn]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=96\nTop=348\nWidth=82\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Add Target\n\
[SendBtn]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=184\nTop=348\nWidth=78\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Whisper\n\
[BtnCheckInvisible]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=268\nTop=348\nWidth=80\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Invisible\n\
[BtnRemove]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=12\nTop=380\nWidth=104\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Remove\n\
[BtnBlacklist]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=124\nTop=380\nWidth=104\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Block\n\
[TxtInvisible]\n._WndType=WndText\n._Parent=Main\nLeft=236\nTop=384\nWidth=112\nHeight=18\nFont=12\nColor=200,210,225\n$Text=Visible\n\
[MemberList]\n._WndType=WndList\n._Parent=Main\nLeft=12\nTop=70\nWidth=320\nHeight=270\nFont=12\nRowSpace=2\nColor=220,228,240\nSelColor=255,232,160\n\
[FriendScroll]\n._WndType=WndScrollBar\n._Parent=Main\nLeft=334\nTop=70\nWidth=16\nHeight=270\n";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum FriendTab {
    #[default]
    Friends,
    FamilyAndSpouse,
    Enemies,
    Blacklist,
}

impl FriendTab {
    fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::FamilyAndSpouse,
            2 => Self::Enemies,
            3 => Self::Blacklist,
            _ => Self::Friends,
        }
    }
}

struct VisibleFriendRow {
    name: String,
    online: bool,
    friendliness: u32,
    raw_group: String,
}

#[derive(Debug, Default)]
pub(crate) struct FriendsUiState {
    active_tab: FriendTab,
    selected_index: usize,
    sync_requested: bool,
    status_banner: Option<String>,
    last_synced_selected: Option<usize>,
    last_synced_scroll: i32,
}

impl FriendsUiState {
    #[cfg(test)]
    pub(crate) fn status_banner(&self) -> Option<&str> {
        self.status_banner.as_deref()
    }

    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(hash, LEGACY_CHAT_CENTRE_HASH | FRIENDS_PANEL_HASH)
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

    fn visible_rows(&self, view: &FriendPanelView) -> Vec<VisibleFriendRow> {
        let unit_matches = |g: &jx2_social::FriendGroupView, unit: &str| -> bool {
            if g.unit.is_empty() {
                g.group == unit
            } else {
                g.unit == unit
            }
        };
        let push_group = |rows: &mut Vec<VisibleFriendRow>, g: &jx2_social::FriendGroupView| {
            for m in &g.members {
                rows.push(VisibleFriendRow {
                    name: m.name.clone(),
                    online: m.online,
                    friendliness: m.friendliness,
                    raw_group: g.group.clone(),
                });
            }
        };

        let mut rows = Vec::new();
        match self.active_tab {
            FriendTab::Friends => {
                let friend_unit = RelationKind::Friend.default_group_name();
                for g in &view.groups {
                    if unit_matches(g, friend_unit) {
                        push_group(&mut rows, g);
                    }
                }
            }
            FriendTab::FamilyAndSpouse => {
                for g in &view.groups {
                    if unit_matches(g, SPOUSE_GROUP_NAME) {
                        push_group(&mut rows, g);
                    }
                }
                let family_unit = RelationKind::Family.default_group_name();
                for g in &view.groups {
                    if unit_matches(g, family_unit) {
                        push_group(&mut rows, g);
                    }
                }
            }
            FriendTab::Enemies => {
                let enemy_unit = RelationKind::Enemy.default_group_name();
                for g in &view.groups {
                    if unit_matches(g, enemy_unit) {
                        push_group(&mut rows, g);
                    }
                }
            }
            FriendTab::Blacklist => {
                for name in &view.blacklist {
                    rows.push(VisibleFriendRow {
                        name: name.clone(),
                        online: false,
                        friendliness: 0,
                        raw_group: String::new(),
                    });
                }
            }
        }
        rows
    }

    fn selected_row(&self, view: &FriendPanelView) -> Option<VisibleFriendRow> {
        let mut rows = self.visible_rows(view);
        if rows.is_empty() {
            None
        } else {
            let idx = self.selected_index.min(rows.len() - 1);
            Some(rows.swap_remove(idx))
        }
    }

    fn selected_member_name(&self, view: &FriendPanelView) -> Option<String> {
        self.selected_row(view).map(|row| row.name)
    }

    fn selected_world_player_name(session: &GameSession) -> Option<String> {
        let world = &session.sim.world;
        let selected = world.selected_entity()?;
        if Some(selected) == world.local_player {
            return None;
        }
        world
            .get(selected)
            .filter(|ent| ent.kind == jx2_world::NpcKind::Player)
            .map(|ent| ent.name.clone())
    }

    /// Dispatches a `C2S 0x72` or local blacklist action through `GameSession`'s authoritative friend store (§1).
    fn dispatch_friend_action(
        &mut self,
        req: FriendActionRequest,
        session: &mut GameSession,
    ) -> bool {
        match session.prepare_friend_action(&req) {
            Ok(_) => {
                self.status_banner = session.friend_view().last_notice;
                true
            }
            Err(err) => {
                self.status_banner = Some(format!("Friend error: {err:?}"));
                false
            }
        }
    }

    fn bind_friend_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        for close_name in ["CloseBtn", "BtnClose", "btnClose", "Close"] {
            if screen.tree.find(close_name).is_some() {
                set_widget_button(screen, close_name, Some(SCRIPT_FRIENDS_CLOSE));
            }
        }
        if screen.tree.find("BtnFriend").is_some() {
            set_widget_button(
                screen,
                "BtnFriend",
                Some(&format!("{SCRIPT_FRIENDS_TAB_PREFIX}0")),
            );
        }
        if screen.tree.find("UnitBtnBrother").is_some() {
            set_widget_button(
                screen,
                "UnitBtnBrother",
                Some(&format!("{SCRIPT_FRIENDS_TAB_PREFIX}1")),
            );
        }
        if screen.tree.find("BtnEnemy").is_some() {
            set_widget_button(
                screen,
                "BtnEnemy",
                Some(&format!("{SCRIPT_FRIENDS_TAB_PREFIX}2")),
            );
        }
        if screen.tree.find("BtnReject").is_some() {
            set_widget_button(
                screen,
                "BtnReject",
                Some(&format!("{SCRIPT_FRIENDS_TAB_PREFIX}3")),
            );
        }
        if screen.tree.find("FindBtn").is_some() {
            set_widget_button(screen, "FindBtn", Some(SCRIPT_FRIENDS_SYNC));
        }
        if screen.tree.find("CardBtn").is_some() {
            set_widget_button(screen, "CardBtn", Some(SCRIPT_FRIENDS_ADD_NEAREST));
        }
        if screen.tree.find("SendBtn").is_some() {
            set_widget_button(screen, "SendBtn", Some(SCRIPT_FRIENDS_WHISPER));
        }
        if screen.tree.find("BtnCheckInvisible").is_some() {
            set_widget_button(
                screen,
                "BtnCheckInvisible",
                Some(SCRIPT_FRIENDS_TOGGLE_INVIS),
            );
        }
        if screen.tree.find("BtnRemove").is_some() {
            set_widget_button(screen, "BtnRemove", Some(SCRIPT_FRIENDS_REMOVE_SELECTED));
        }
        if screen.tree.find("BtnBlacklist").is_some() {
            set_widget_button(
                screen,
                "BtnBlacklist",
                Some(SCRIPT_FRIENDS_BLACKLIST_SELECTED),
            );
        }
        if screen.tree.find("ScrollUp").is_some() {
            set_widget_button(screen, "ScrollUp", Some(SCRIPT_FRIENDS_PREV));
        }
        if screen.tree.find("ScrollDown").is_some() {
            set_widget_button(screen, "ScrollDown", Some(SCRIPT_FRIENDS_NEXT));
        }
        if let Some(id) = screen.tree.find("Main") {
            if let Some(w) = screen.tree.widget_mut(id) {
                if w.props.get_bytes("Image").is_some_and(|b| !b.is_empty()) {
                    w.class = WndClass::WndImage;
                }
            }
        }
        if let Some(id) = screen.tree.find("MemberList") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndList;
                w.flags.insert(WidgetFlags::INTERACTIVE);
                w.flags.remove(WidgetFlags::DUMMY);
                if w.props.get_text("Color").is_none() {
                    w.props.insert("Color", RawValue::text("220,228,240"));
                }
                if w.props.get_text("SelColor").is_none() {
                    w.props.insert("SelColor", RawValue::text("255,232,160"));
                }
            }
        }
        if let Some(id) = screen.tree.find("FriendScroll") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndScrollBar;
                w.flags.insert(WidgetFlags::INTERACTIVE);
                w.flags.remove(WidgetFlags::DUMMY);
            }
        }
        if let Some(id) = screen.tree.find("FriendScroll_Btn") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndButton;
                w.flags.insert(WidgetFlags::INTERACTIVE);
                w.flags.remove(WidgetFlags::DUMMY);
            }
        }
        strip_missing_sprites(screen, |hash| {
            crate::host::sprite_exists_in_pak(pak_source, hash)
        });
    }

    fn sync_widget_labels(&self, screen: &mut OpenScreen, view: &FriendPanelView) {
        let invis_label = if view.check_invisible {
            "Invisible: ON"
        } else {
            "Invisible: OFF"
        };
        set_text_prop(screen, "TxtInvisible", invis_label);
        let tip = self.status_banner.as_deref().unwrap_or("");
        for name in ["Title", "WndTitle"] {
            if let Some(id) = screen.tree.find(name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.props.insert("$Tip", RawValue::text(tip));
                }
            }
        }
    }

    /// Synchronizes `MemberList` (`WndList`) and `FriendScroll` (`WndScrollBar`) with `visible_rows()`.
    fn sync_member_list(&mut self, screen: &mut OpenScreen, view: &FriendPanelView) {
        let Some(list_id) = screen.tree.find("MemberList") else {
            return;
        };
        let bar_id = screen.tree.find("FriendScroll");
        let bar_pos = bar_id
            .and_then(|id| screen.scrolls().model(id))
            .map(|m| m.pos);
        let mut existing_pos = 0;
        if let Some(existing) = screen.tree.list_model(list_id) {
            existing_pos = existing.scroll.pos;
            if existing.selected != self.last_synced_selected {
                if let Some(sel) = existing.selected {
                    self.selected_index = sel;
                }
            }
        }
        let rows = self.visible_rows(view);
        let items: Vec<String> = rows
            .iter()
            .map(|r| {
                let tag = if self.active_tab == FriendTab::Blacklist {
                    "Blocked"
                } else if r.online {
                    "Online"
                } else {
                    "Offline"
                };
                if r.friendliness > 0 {
                    format!("{} [{tag}] (+{})", r.name, r.friendliness)
                } else {
                    format!("{} [{tag}]", r.name)
                }
            })
            .collect();
        let (spec, height) = screen
            .tree
            .widget(list_id)
            .map(|w| (list_spec(w).unwrap_or_default(), w.absolute.height.max(1)))
            .unwrap_or_default();
        let mut model = ListModel::new(spec, items, height);
        let selected = (!model.is_empty()).then(|| self.selected_index.min(model.len() - 1));
        model.selected = selected;
        if let Some(sel) = selected {
            self.selected_index = sel;
        }
        if let Some(bp) = bar_pos.filter(|&p| p != self.last_synced_scroll) {
            model.scroll.set_pos(bp);
        } else {
            model.scroll.set_pos(existing_pos);
            if selected != self.last_synced_selected {
                if let Some(sel) = selected {
                    model.scroll_to(sel);
                }
            }
        }
        let (max_scroll, page, pos) = (model.scroll.max, model.scroll.page, model.scroll.pos);
        screen.set_list_model(list_id, model);
        self.last_synced_selected = selected;
        self.last_synced_scroll = pos;
        if let Some(bar_id) = bar_id {
            screen.set_scroll_range(bar_id, 0, max_scroll, page, pos, None);
        }
    }

    fn sync_open_member_lists(&mut self, shell: &mut DawnUiShell, view: &FriendPanelView) {
        for screen in shell
            .screens_mut()
            .iter_mut()
            .filter(|s| Self::is_own_screen_hash(s.hash))
        {
            self.sync_member_list(screen, view);
        }
    }
}

impl ParityScreenModule for FriendsUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(FRIENDS_PANEL_INI, FRIENDS_PANEL_HASH));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        if let Some(archive) = archives
            .iter()
            .find(|pak| pak.contains_hash(LEGACY_CHAT_CENTRE_HASH))
        {
            if let Ok(doc) = jx2_ui::load_layout_from_pak(archive, LEGACY_CHAT_CENTRE_HASH) {
                docs.push(prepare_legacy_parity_doc(&doc, LEGACY_CHAT_CENTRE_HASH));
            }
        }
    }

    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        if Self::is_own_screen_hash(screen.hash) {
            self.bind_friend_widgets(screen, pak_source);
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
        if target != OpenTarget::Friends {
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
        if !self.sync_requested {
            let _ = self.dispatch_friend_action(FriendActionRequest::RequestSync, ctx.session);
            self.sync_requested = true;
        }
        if let Some(open_hash) = crate::host::open_preferred_world_screen(
            ctx.shell,
            ctx.pak_source,
            ctx.audio,
            LEGACY_CHAT_CENTRE_HASH,
            FRIENDS_PANEL_HASH,
            false,
        ) {
            let view = ctx.session.friend_view();
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == open_hash)
            {
                self.bind_friend_widgets(screen, ctx.pak_source);
                self.sync_widget_labels(screen, &view);
                self.sync_member_list(screen, &view);
            }
        }
        true
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let UiAction::RunScript(script) = action else {
            return false;
        };
        if let Some(idx_str) = script.strip_prefix(SCRIPT_FRIENDS_TAB_PREFIX) {
            if let Ok(idx) = idx_str.trim().parse::<usize>() {
                self.active_tab = FriendTab::from_index(idx);
                self.selected_index = 0;
                let view = ctx.session.friend_view();
                self.sync_open_member_lists(ctx.shell, &view);
                return true;
            }
        }
        match script.as_str() {
            SCRIPT_FRIENDS_CLOSE => {
                self.close_screens(ctx.shell);
                true
            }
            SCRIPT_FRIENDS_SYNC => {
                let _ = self.dispatch_friend_action(FriendActionRequest::RequestSync, ctx.session);
                self.sync_requested = true;
                true
            }
            SCRIPT_INTERACTIVE_ADD_FRIEND => {
                if let Some(target_name) = Self::selected_world_player_name(ctx.session) {
                    let _ = self.dispatch_friend_action(
                        FriendActionRequest::AddRelation {
                            rel_type: RelationKind::Friend,
                            name: target_name,
                        },
                        ctx.session,
                    );
                } else {
                    self.status_banner = Some("Select a nearby player first".to_owned());
                }
                true
            }
            SCRIPT_FRIENDS_ADD_NEAREST => {
                if let Some(target_name) = Self::selected_world_player_name(ctx.session) {
                    let rel_type = match self.active_tab {
                        FriendTab::Enemies => RelationKind::Enemy,
                        FriendTab::FamilyAndSpouse => RelationKind::Family,
                        FriendTab::Friends | FriendTab::Blacklist => RelationKind::Friend,
                    };
                    if self.active_tab == FriendTab::Blacklist {
                        let _ = self.dispatch_friend_action(
                            FriendActionRequest::AddBlackList { name: target_name },
                            ctx.session,
                        );
                    } else {
                        let _ = self.dispatch_friend_action(
                            FriendActionRequest::AddRelation {
                                rel_type,
                                name: target_name,
                            },
                            ctx.session,
                        );
                    }
                } else {
                    self.status_banner = Some("Select a nearby player first".to_owned());
                }
                true
            }
            SCRIPT_FRIENDS_WHISPER => {
                if let Some(name) = self.selected_member_name(&ctx.session.friend_view()) {
                    let _ = crate::host::prefill_chat_input(
                        ctx.shell,
                        ctx.pak_source,
                        ctx.now_ms,
                        &format!("/{name} "),
                    );
                    self.status_banner = Some(format!("Whisper target: /{name} "));
                } else {
                    self.status_banner = Some("No friend selected".to_owned());
                }
                true
            }
            SCRIPT_FRIENDS_TOGGLE_INVIS => {
                let next = !ctx.session.friend_view().check_invisible;
                let _ = self.dispatch_friend_action(
                    FriendActionRequest::SetCheckInvisible(next),
                    ctx.session,
                );
                true
            }
            SCRIPT_FRIENDS_BLACKLIST_SELECTED => {
                if let Some(name) = self.selected_member_name(&ctx.session.friend_view()) {
                    let _ = self.dispatch_friend_action(
                        FriendActionRequest::AddBlackList { name },
                        ctx.session,
                    );
                }
                true
            }
            SCRIPT_FRIENDS_REMOVE_SELECTED => {
                let view = ctx.session.friend_view();
                if let Some(row) = self.selected_row(&view) {
                    match self.active_tab {
                        FriendTab::Blacklist => {
                            let _ = self.dispatch_friend_action(
                                FriendActionRequest::RemoveBlackList { name: row.name },
                                ctx.session,
                            );
                        }
                        FriendTab::Friends | FriendTab::FamilyAndSpouse | FriendTab::Enemies => {
                            let remaining: Vec<String> = view
                                .groups
                                .into_iter()
                                .filter(|g| g.group == row.raw_group)
                                .flat_map(|g| g.members)
                                .filter(|m| m.name != row.name)
                                .map(|m| m.name)
                                .collect();
                            let _ = self.dispatch_friend_action(
                                FriendActionRequest::SyncGroupBatch {
                                    unit_group: row.raw_group,
                                    members: remaining,
                                },
                                ctx.session,
                            );
                        }
                    }
                }
                true
            }
            SCRIPT_FRIENDS_PREV => {
                self.selected_index = self.selected_index.saturating_sub(1);
                let view = ctx.session.friend_view();
                self.sync_open_member_lists(ctx.shell, &view);
                true
            }
            SCRIPT_FRIENDS_NEXT => {
                let view = ctx.session.friend_view();
                let len = self.visible_rows(&view).len();
                if len > 0 {
                    self.selected_index = (self.selected_index + 1).min(len - 1);
                }
                self.sync_open_member_lists(ctx.shell, &view);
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
                let view = ctx.session.friend_view();
                self.sync_open_member_lists(ctx.shell, &view);
                result.consumed = true;
                result.redraw = true;
                true
            }
            KeyCode::ArrowDown => {
                let view = ctx.session.friend_view();
                let len = self.visible_rows(&view).len();
                if len > 0 {
                    self.selected_index = (self.selected_index + 1).min(len - 1);
                }
                self.sync_open_member_lists(ctx.shell, &view);
                result.consumed = true;
                result.redraw = true;
                true
            }
            _ => false,
        }
    }

    fn on_parity_s2c(&mut self, event: &ParityS2cEvent, ctx: &mut ParityModuleCtx<'_>) -> bool {
        if let ParityS2cEvent::FriendRelationSync(_) = event {
            let view = ctx.session.friend_view();
            self.status_banner = view.last_notice.clone();
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| Self::is_own_screen_hash(s.hash))
            {
                self.sync_widget_labels(screen, &view);
                self.sync_member_list(screen, &view);
            }
            return true;
        }
        false
    }

    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        let view = ctx.session.friend_view();
        if let Some(screen) = ctx
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| Self::is_own_screen_hash(s.hash))
        {
            self.sync_widget_labels(screen, &view);
            self.sync_member_list(screen, &view);
        }
    }

    fn reset(&mut self) {
        self.active_tab = FriendTab::Friends;
        self.selected_index = 0;
        self.sync_requested = false;
        self.status_banner = None;
        self.last_synced_selected = None;
        self.last_synced_scroll = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::role_select::panel_clip_rect;
    use jx2_protocol::{
        ClientPacket, ProtocolDispatcher, S2cFriendRelationGroup, S2cFriendRelationMember,
        S2cFriendRelationSync, ServerPacket,
    };
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::{DrawList, LayoutLoader, PointI};
    use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
    use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
    use std::path::PathBuf;
    use std::sync::Arc;

    fn feed_friend_sync(session: &mut GameSession, sync: S2cFriendRelationSync) {
        let bytes = ProtocolDispatcher::new()
            .encode_s2c(&ServerPacket::FriendRelationSync(Box::new(sync)))
            .expect("encode S2C 0x3e");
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
    fn open_friends_panel_queues_c2s_0x72_sync_and_renders_synced_members() {
        let Some(mut session) = test_session() else {
            eprintln!("Skipping friends host test: client data dir missing");
            return;
        };
        let state = FriendsUiState::default();
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        docs.push(crate::host::chat::chat_panel_layout());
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

        let mut state = FriendsUiState::default();
        assert!(state.handle_open_target(OpenTarget::Friends, "friend", &mut ctx));
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == FRIENDS_PANEL_HASH));
        let sent = ctx.session.drain_outbound_packets();
        assert_eq!(
            sent,
            vec![ClientPacket::FriendRelation(Box::new(
                jx2_protocol::C2sFriendRelation::SyncRequest {
                    flags: [0xff, 0x01],
                },
            ))]
        );

        feed_friend_sync(
            ctx.session,
            S2cFriendRelationSync::Snapshot {
                header_byte: 0,
                groups: vec![S2cFriendRelationGroup {
                    group: "Hảo hữu".to_owned(),
                    members: vec![S2cFriendRelationMember {
                        online: true,
                        name: "KiemKhach".to_owned(),
                        friendliness: 55,
                    }],
                }],
            },
        );

        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_FRIENDS_WHISPER.to_owned()),
            &mut ctx,
        ));
        assert_eq!(state.status_banner(), Some("Whisper target: /KiemKhach "));
        let chat_screen = ctx
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == crate::host::chat::CHAT_PANEL_HASH)
            .expect("chat panel opened for whisper");
        assert_eq!(
            chat_screen
                .edits()
                .focused()
                .map(|id| chat_screen.edit_value(id)),
            Some("/KiemKhach ".to_owned())
        );

        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_FRIENDS_BLACKLIST_SELECTED.to_owned()),
            &mut ctx,
        ));
        assert!(ctx
            .session
            .friend_view()
            .blacklist
            .iter()
            .any(|name| name == "KiemKhach"));
        assert!(ctx.session.drain_outbound_packets().is_empty());
    }

    #[test]
    fn remove_selected_targets_exact_spouse_or_subgroup_batch() {
        let Some(mut session) = test_session() else {
            eprintln!("Skipping friends subgroup remove test: client data dir missing");
            return;
        };
        let mut state = FriendsUiState::default();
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

        feed_friend_sync(
            ctx.session,
            S2cFriendRelationSync::Snapshot {
                header_byte: 0,
                groups: vec![
                    S2cFriendRelationGroup {
                        group: "Hảo hữu\nNhóm 1".to_owned(),
                        members: vec![
                            S2cFriendRelationMember {
                                online: true,
                                name: "Ban1A".to_owned(),
                                friendliness: 10,
                            },
                            S2cFriendRelationMember {
                                online: true,
                                name: "Ban1B".to_owned(),
                                friendliness: 20,
                            },
                        ],
                    },
                    S2cFriendRelationGroup {
                        group: "Hảo hữu\nNhóm 2".to_owned(),
                        members: vec![S2cFriendRelationMember {
                            online: true,
                            name: "Ban2A".to_owned(),
                            friendliness: 30,
                        }],
                    },
                    S2cFriendRelationGroup {
                        group: SPOUSE_GROUP_NAME.to_owned(),
                        members: vec![S2cFriendRelationMember {
                            online: true,
                            name: "VoHien".to_owned(),
                            friendliness: 99,
                        }],
                    },
                    S2cFriendRelationGroup {
                        group: "Thân nhân".to_owned(),
                        members: vec![S2cFriendRelationMember {
                            online: true,
                            name: "HuynhDe".to_owned(),
                            friendliness: 50,
                        }],
                    },
                ],
            },
        );

        // Selecting Ban1A in "Hảo hữu\nNhóm 1" must send batch for "Hảo hữu\nNhóm 1" with ONLY Ban1B remaining.
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_FRIENDS_REMOVE_SELECTED.to_owned()),
            &mut ctx,
        ));
        let friend_pkts = ctx.session.drain_outbound_packets();
        assert_eq!(
            friend_pkts,
            vec![jx2_social::build_friend_group_batch_packet(
                "Hảo hữu\nNhóm 1",
                &["Ban1B".to_owned()],
            )
            .unwrap()]
        );

        // Switching to FamilyAndSpouse tab and removing index 0 (VoHien) must send batch for "Phối ngẫu".
        assert!(state.handle_ui_action(
            &UiAction::RunScript(format!("{SCRIPT_FRIENDS_TAB_PREFIX}1")),
            &mut ctx,
        ));
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_FRIENDS_REMOVE_SELECTED.to_owned()),
            &mut ctx,
        ));
        let spouse_pkts = ctx.session.drain_outbound_packets();
        assert_eq!(
            spouse_pkts,
            vec![jx2_social::build_friend_group_batch_packet(SPOUSE_GROUP_NAME, &[]).unwrap()]
        );
    }

    #[test]
    fn real_pak_chat_centre_layout_clamps_overlay_and_scrolls_selected_window() {
        let Some(mut session) = test_session() else {
            eprintln!("Skipping real PAK friends layout test: client data dir missing");
            return;
        };
        let data_dir = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data");
        let Ok(Some(pak_source)) = crate::host::open_legacy_sprite_source(&data_dir) else {
            eprintln!("Skipping real PAK friends layout test: PAKs missing");
            return;
        };

        let state_mod = FriendsUiState::default();
        let mut docs = Vec::new();
        state_mod.default_layouts(&mut docs);
        {
            let borrowed = pak_source.borrow();
            state_mod.load_layouts(borrowed.archives(), &mut docs);
        }
        assert!(
            docs.iter().any(|d| d.hash == LEGACY_CHAT_CENTRE_HASH),
            "load_layouts must load 0x701d_2957 from real PAKs"
        );

        let members: Vec<S2cFriendRelationMember> = (0..25)
            .map(|i| S2cFriendRelationMember {
                online: i % 2 == 0,
                name: format!("Friend{i:02}"),
                friendliness: i as u32,
            })
            .collect();
        feed_friend_sync(
            &mut session,
            S2cFriendRelationSync::Snapshot {
                header_byte: 0,
                groups: vec![S2cFriendRelationGroup {
                    group: "Hảo hữu".to_owned(),
                    members,
                }],
            },
        );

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

        let mut state = FriendsUiState::default();
        assert!(state.handle_open_target(OpenTarget::Friends, "friend", &mut ctx));
        let screen = ctx
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CHAT_CENTRE_HASH)
            .expect("0x701d_2957 must open as preferred layout");
        let (panel_rect, _) = panel_clip_rect(screen, (800, 600)).expect("panel rect");
        assert_eq!((panel_rect.width, panel_rect.height), (145, 361));

        // Navigate past the first page so Friend24 is selected.
        for _ in 0..24 {
            assert!(state.handle_ui_action(
                &UiAction::RunScript(SCRIPT_FRIENDS_NEXT.to_owned()),
                &mut ctx,
            ));
        }

        let metrics = jx2_ui::widgets::FixedMetrics { per_char: 7 };
        {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_CHAT_CENTRE_HASH)
                .unwrap();
            let mut dl = DrawList::default();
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

            let list_id = screen.tree.find("MemberList").expect("MemberList widget");
            let bar_id = screen
                .tree
                .find("FriendScroll")
                .expect("FriendScroll widget");
            assert_eq!(
                screen.tree.widget(list_id).unwrap().class,
                WndClass::WndList
            );
            assert_eq!(
                screen.tree.widget(bar_id).unwrap().class,
                WndClass::WndScrollBar
            );

            let model = screen.tree.list_model(list_id).expect("MemberList model");
            assert_eq!(model.items.len(), 25);
            assert_eq!(model.selected, Some(24));
            assert!(model.items[24].contains("Friend24"));
            assert!(model.scroll.pos > 0);
            assert_eq!(model.scroll.pos, 6);
            assert_eq!(
                screen.scrolls().model(bar_id).unwrap().pos,
                model.scroll.pos
            );
        }

        {
            let screen = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == LEGACY_CHAT_CENTRE_HASH)
                .unwrap();
            let bar_id = screen.tree.find("FriendScroll").unwrap();
            screen.set_scroll_pos(bar_id, 3, None);
        }
        state.tick(&mut ctx, &metrics);
        {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_CHAT_CENTRE_HASH)
                .unwrap();
            let list_id = screen.tree.find("MemberList").unwrap();
            assert_eq!(screen.tree.list_model(list_id).unwrap().scroll.pos, 3);
        }

        {
            let screen = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == LEGACY_CHAT_CENTRE_HASH)
                .unwrap();
            let list_id = screen.tree.find("MemberList").unwrap();
            screen.tree.list_model_mut(list_id).unwrap().selected = Some(2);
        }
        state.tick(&mut ctx, &metrics);
        assert_eq!(
            state
                .selected_member_name(&ctx.session.friend_view())
                .as_deref(),
            Some("Friend02")
        );
    }
}
