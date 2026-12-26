//! Extended friends, social relation (`KUiChatCentre`, `F6`), and blacklist UI state (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;

use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode;
use jx2_app::{GameSession, GameSessionParityExt};
use jx2_social::{
    visible_window_range, FriendActionRequest, FriendListStore, RelationKind, SPOUSE_GROUP_NAME,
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
use crate::host::world_huds::SCRIPT_INTERACTIVE_ADD_FRIEND;
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::{set_widget_button, strip_missing_sprites};
use crate::role_select::{panel_clip_rect, prepend_panel_background};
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
[TxtInvisible]\n._WndType=WndText\n._Parent=Main\nLeft=236\nTop=384\nWidth=112\nHeight=18\nFont=12\nColor=200,210,225\n$Text=Visible\n";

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

    fn label(self) -> &'static str {
        match self {
            Self::Friends => "Friends",
            Self::FamilyAndSpouse => "Family/Spouse",
            Self::Enemies => "Enemies",
            Self::Blacklist => "Blacklist",
        }
    }
}

struct VisibleFriendRow {
    name: String,
    online: bool,
    friendliness: u32,
    display_group: String,
    raw_group: String,
}

#[derive(Debug, Default)]
pub(crate) struct FriendsUiState {
    store: FriendListStore,
    active_tab: FriendTab,
    selected_index: usize,
    sync_requested: bool,
    status_banner: Option<String>,
}

impl FriendsUiState {
    #[cfg(test)]
    pub(crate) fn store(&self) -> &FriendListStore {
        &self.store
    }

    #[cfg(test)]
    pub(crate) fn store_mut(&mut self) -> &mut FriendListStore {
        &mut self.store
    }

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

    fn visible_rows(&self) -> Vec<VisibleFriendRow> {
        let view = self.store.view();
        let unit_matches = |g: &jx2_social::FriendGroupView, unit: &str| -> bool {
            if g.unit.is_empty() {
                g.group == unit
            } else {
                g.unit == unit
            }
        };
        let push_group = |rows: &mut Vec<VisibleFriendRow>,
                          g: &jx2_social::FriendGroupView,
                          base_label: &str| {
            let display_group = if g.subgroup.is_empty() {
                base_label.to_owned()
            } else {
                format!("{base_label}/{}", g.subgroup)
            };
            for m in &g.members {
                rows.push(VisibleFriendRow {
                    name: m.name.clone(),
                    online: m.online,
                    friendliness: m.friendliness,
                    display_group: display_group.clone(),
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
                        push_group(&mut rows, g, "Friend");
                    }
                }
            }
            FriendTab::FamilyAndSpouse => {
                for g in &view.groups {
                    if unit_matches(g, SPOUSE_GROUP_NAME) {
                        push_group(&mut rows, g, SPOUSE_GROUP_NAME);
                    }
                }
                let family_unit = RelationKind::Family.default_group_name();
                for g in &view.groups {
                    if unit_matches(g, family_unit) {
                        push_group(&mut rows, g, family_unit);
                    }
                }
            }
            FriendTab::Enemies => {
                let enemy_unit = RelationKind::Enemy.default_group_name();
                for g in &view.groups {
                    if unit_matches(g, enemy_unit) {
                        push_group(&mut rows, g, "Enemy");
                    }
                }
            }
            FriendTab::Blacklist => {
                for name in &view.blacklist {
                    rows.push(VisibleFriendRow {
                        name: name.clone(),
                        online: false,
                        friendliness: 0,
                        display_group: "Blocked".to_owned(),
                        raw_group: String::new(),
                    });
                }
            }
        }
        rows
    }

    fn selected_row(&self) -> Option<VisibleFriendRow> {
        let mut rows = self.visible_rows();
        if rows.is_empty() {
            None
        } else {
            let idx = self.selected_index.min(rows.len() - 1);
            Some(rows.swap_remove(idx))
        }
    }

    fn selected_member_name(&self) -> Option<String> {
        self.selected_row().map(|row| row.name)
    }

    fn sync_local_player_name(&mut self, session: &GameSession) {
        let local_name = session
            .sim
            .world
            .local_player
            .and_then(|key| session.sim.world.get(key))
            .map(|entity| entity.name.clone());
        self.store.set_local_player_name(local_name);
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

    fn dispatch_friend_action(
        &mut self,
        req: FriendActionRequest,
        session: &mut GameSession,
    ) -> bool {
        // TODO(FEAT-23-STAGE2): route S2C 0x3e updates from GameSession into FriendListStore.
        match self.store.prepare_action(&req) {
            Ok(Some(pkt)) => {
                session.queue_client_packet(pkt);
                self.status_banner = self.store.view().last_notice;
                true
            }
            Ok(None) => {
                self.status_banner = self.store.view().last_notice;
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
        strip_missing_sprites(screen, |hash| {
            crate::host::sprite_exists_in_pak(pak_source, hash)
        });
    }

    fn sync_widget_labels(&self, screen: &mut OpenScreen) {
        let invis_label = if self.store.check_invisible() {
            "Invisible: ON"
        } else {
            "Invisible: OFF"
        };
        set_text_prop(screen, "TxtInvisible", invis_label);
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
        self.sync_local_player_name(ctx.session);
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
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == open_hash)
            {
                self.bind_friend_widgets(screen, ctx.pak_source);
                self.sync_widget_labels(screen);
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
                self.sync_local_player_name(ctx.session);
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
                self.sync_local_player_name(ctx.session);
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
                if let Some(name) = self.selected_member_name() {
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
                let next = !self.store.check_invisible();
                let _ = self.dispatch_friend_action(
                    FriendActionRequest::SetCheckInvisible(next),
                    ctx.session,
                );
                true
            }
            SCRIPT_FRIENDS_BLACKLIST_SELECTED => {
                if let Some(name) = self.selected_member_name() {
                    let _ = self.dispatch_friend_action(
                        FriendActionRequest::AddBlackList { name },
                        ctx.session,
                    );
                }
                true
            }
            SCRIPT_FRIENDS_REMOVE_SELECTED => {
                if let Some(row) = self.selected_row() {
                    match self.active_tab {
                        FriendTab::Blacklist => {
                            let _ = self.dispatch_friend_action(
                                FriendActionRequest::RemoveBlackList { name: row.name },
                                ctx.session,
                            );
                        }
                        FriendTab::Friends | FriendTab::FamilyAndSpouse | FriendTab::Enemies => {
                            let remaining: Vec<String> = self
                                .store
                                .view()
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
                true
            }
            SCRIPT_FRIENDS_NEXT => {
                let len = self.visible_rows().len();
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
                let len = self.visible_rows().len();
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
            [20, 24, 34, 240],
            [136, 154, 184, 255],
        );
        let Some((panel_rect, clip)) = panel_clip_rect(screen, viewport) else {
            return;
        };
        let list_rect = screen
            .tree
            .find("MemberList")
            .and_then(|id| screen.tree.widget(id))
            .map(|w| w.absolute.intersect(&panel_rect))
            .filter(|r| !r.is_empty())
            .unwrap_or_else(|| {
                let x = (panel_rect.x + 12).min(panel_rect.x + panel_rect.width);
                let y = (panel_rect.y + 72).min(panel_rect.y + panel_rect.height);
                let max_w = (panel_rect.x + panel_rect.width - x).max(0);
                let max_h = (panel_rect.y + panel_rect.height - y).max(0);
                let w = (panel_rect.width - 24).max(0).min(max_w);
                let h = (panel_rect.height - 150).max(0).min(max_h);
                RectI::new(x, y, w, h)
            });
        let list_clip = list_rect.intersect(&clip);
        if list_clip.is_empty() {
            return;
        }
        append_solid_box(
            part,
            screen.root,
            list_rect,
            [26, 32, 44, 220],
            [86, 102, 128, 255],
            list_clip,
        );

        let text_pad_x = 6.min(list_rect.width / 4);
        let text_w = (list_rect.width - text_pad_x * 2).max(1);
        let rows = self.visible_rows();
        let header = format!(
            "[{}] {} entries | online {}",
            self.active_tab.label(),
            rows.len(),
            self.store.online_count()
        );
        push_overlay_text(
            part,
            screen,
            list_clip,
            RectI::new(list_rect.x + text_pad_x, list_rect.y + 6, text_w, 18),
            &header,
            [255, 226, 156],
        );

        let rows_top = list_rect.y + 30;
        let bottom_limit = if self.status_banner.is_some() {
            list_rect.y + list_rect.height - 24
        } else {
            list_rect.y + list_rect.height - 4
        };
        let avail_h = (bottom_limit - rows_top).max(0);
        let max_visible = if avail_h >= 20 {
            (avail_h / 20) as usize
        } else if avail_h >= 18 {
            1
        } else {
            0
        };
        let selected_idx = self.selected_index.min(rows.len().saturating_sub(1));
        let window = visible_window_range(rows.len(), selected_idx, max_visible);
        for (vis_idx, row_idx) in window.enumerate() {
            let row = &rows[row_idx];
            let selected = row_idx == selected_idx;
            let prefix = if selected { ">" } else { " " };
            let status = if self.active_tab == FriendTab::Blacklist {
                "Blocked"
            } else if row.online {
                "Online"
            } else {
                "Offline"
            };
            let line = if row.friendliness > 0 {
                format!(
                    "{prefix} {} [{status}] ({}, +{})",
                    row.name, row.display_group, row.friendliness
                )
            } else {
                format!("{prefix} {} [{status}] ({})", row.name, row.display_group)
            };
            let color = if selected {
                [255, 232, 160]
            } else if row.online {
                [148, 236, 168]
            } else {
                [192, 200, 214]
            };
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
                color,
            );
        }

        if let Some(banner) = &self.status_banner {
            push_overlay_text(
                part,
                screen,
                list_clip,
                RectI::new(
                    list_rect.x + text_pad_x,
                    list_rect.y + list_rect.height - 22,
                    text_w,
                    18,
                ),
                banner,
                [188, 214, 248],
            );
        }
    }

    fn reset(&mut self) {
        self.store.clear();
        self.active_tab = FriendTab::Friends;
        self.selected_index = 0;
        self.sync_requested = false;
        self.status_banner = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_protocol::{ClientPacket, S2cFriendRelationGroup, S2cFriendRelationMember};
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
    fn open_friends_panel_queues_c2s_0x72_sync_and_renders_synced_members() {
        let Some(mut session) = test_session() else {
            eprintln!("Skipping friends host test: client data dir missing");
            return;
        };
        let mut state = FriendsUiState::default();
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

        assert!(state.handle_open_target(OpenTarget::Friends, "friend", &mut ctx));
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == FRIENDS_PANEL_HASH));
        let sent = ctx.session.drain_outbound_packets();
        assert_eq!(
            sent,
            vec![ClientPacket::RawUnknown {
                opcode: 0x72,
                payload: vec![0x07, 0x00, 0x00, 0x00, 0x03, 0xff, 0x01].into(),
            }]
        );

        state.store_mut().apply_friend_relation_sync(
            &jx2_protocol::S2cFriendRelationSync::Snapshot {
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
        assert!(state.store().is_blacklisted("KiemKhach"));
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

        state.store_mut().apply_friend_relation_sync(
            &jx2_protocol::S2cFriendRelationSync::Snapshot {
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

        let mut state = FriendsUiState::default();
        let members: Vec<S2cFriendRelationMember> = (0..15)
            .map(|i| S2cFriendRelationMember {
                online: i % 2 == 0,
                name: format!("Friend{i:02}"),
                friendliness: i as u32,
            })
            .collect();
        state.store_mut().apply_friend_relation_sync(
            &jx2_protocol::S2cFriendRelationSync::Snapshot {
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

        assert!(state.handle_open_target(OpenTarget::Friends, "friend", &mut ctx));
        let screen = ctx
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CHAT_CENTRE_HASH)
            .expect("0x701d_2957 must open as preferred layout");
        let (panel_rect, _) = panel_clip_rect(screen, (800, 600)).expect("panel rect");
        assert_eq!((panel_rect.width, panel_rect.height), (145, 361));

        // Navigate past the first page so Friend14 is selected.
        for _ in 0..14 {
            assert!(state.handle_ui_action(
                &UiAction::RunScript(SCRIPT_FRIENDS_NEXT.to_owned()),
                &mut ctx,
            ));
        }

        let screen = ctx
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CHAT_CENTRE_HASH)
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
                "quad {:?} overflowed 0x701d_2957 panel {:?}",
                quad.dst,
                panel_rect
            );
        }
        for cmd in dl.texts() {
            assert_eq!(
                cmd.rect.intersect(&panel_rect),
                cmd.rect,
                "text {:?} ({}) overflowed 0x701d_2957 panel {:?}",
                cmd.rect,
                cmd.text,
                panel_rect
            );
            assert_eq!(cmd.scissor.intersect(&panel_rect), cmd.scissor);
        }
        assert!(
            dl.texts().any(|t| t.text.contains("> Friend14")),
            "scroll window must track selected Friend14"
        );
    }
}
