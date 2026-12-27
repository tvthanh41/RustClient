//! PvP / 3v3 / NvN / FightTeam / GestConvention arena UI state (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;

use bytes::Bytes;
use jx2_app::{GameSession, GameSessionParityExt, ParityS2cEvent};
use jx2_protocol::{
    C2sGestConventionOperation, C2sGestConventionRankOp, ClientPacket, S2cOpenUiSync,
};
use jx2_script::ScriptHostCommand;
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{parse_layout, DrawList, LayoutDoc, OpenScreen, PointI, UiAction};
use jx2_vfs::PakArchive;

use crate::host::enhance::prepare_legacy_parity_doc;
use crate::host::meridian::push_overlay_text;
use crate::host::trade::set_text_prop;
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::{set_widget_button, strip_missing_sprites};
use crate::role_select::{panel_clip_rect, prepend_panel_background};
use crate::script_bridge::OpenTarget;

pub const LEGACY_XVX_FRAME_HASH: u32 = 0x7e61_61ea; // \ui\第三版\XvX-公用底图.ini
pub const LEGACY_XVX_3V3_HASH: u32 = 0x9f39_55e3; // \ui\第三版\3v3.ini
pub const LEGACY_XVX_RANK_HASH: u32 = 0x23ea_02ba; // \ui\第三版\XvX-各种排名.ini
pub const LEGACY_NVN_HALL_HASH: u32 = 0x0ac7_fe49; // \ui\第三版\nvnhall.ini
pub const LEGACY_NVN_CREATE_ROOM_HASH: u32 = 0x90c7_9dbc; // \ui\第三版\nvncreateroom.ini
pub const LEGACY_NVN_INPUT_ROOM_HASH: u32 = 0x49f4_c93f; // \ui\第三版\nvninputroom.ini
pub const LEGACY_NVN_ROOM_HASH: u32 = 0x8866_39f0; // \ui\第三版\nvnroom.ini
pub const LEGACY_FIGHT_TEAM_FRAME_HASH: u32 = 0xff13_258c; // \ui\第三版\z战队-框架.ini
pub const LEGACY_FIGHT_TEAM_MAIN_HASH: u32 = 0xb782_b26f; // \ui\第三版\z战队-总览.ini
pub const LEGACY_FIGHT_TEAM_CREATE_HASH: u32 = 0xce3e_f0fd; // \ui\第三版\z战队-创建.ini
pub const LEGACY_FIGHT_TEAM_JOIN_HASH: u32 = 0xaf27_57a2; // \ui\第三版\z战队-加入.ini
pub const LEGACY_FIGHT_TEAM_RANK_HASH: u32 = 0x8a07_f0ca; // \ui\第三版\z战队-排名.ini
pub const LEGACY_FIGHT_TEAM_SEARCH_HASH: u32 = 0x3429_36ac; // \ui\第三版\z战队-搜索.ini
pub const LEGACY_GEST_FRAME_HASH: u32 = 0x84f2_0062; // \ui\第三版\比武大会-公用底图.ini
pub const LEGACY_GEST_REG_HASH: u32 = 0x6f7a_ea99; // \ui\第三版\比武大会-报名界面.ini
pub const LEGACY_GEST_RANK_CROSS_HASH: u32 = 0x9f86_0539; // \ui\第三版\比武大会-跨服排名.ini
pub const LEGACY_GEST_RANK_SCORE_HASH: u32 = 0x2c2c_bf16; // \ui\第三版\比武大会-积分排名.ini
pub const LEGACY_GEST_RANK_QUAL_HASH: u32 = 0x799e_63c3; // \ui\第三版\比武大会-资格排名.ini

pub(crate) const ARENA_PANEL_HASH: u32 = 0x4A58_3721;

const SCRIPT_ARENA_CLOSE: &str = "__jx2_arena_close()";
const SCRIPT_ARENA_TAB_PREFIX: &str = "__jx2_arena_tab:";
const SCRIPT_ARENA_GEST_SIGNUP: &str = "__jx2_arena_gest_signup()";
const SCRIPT_ARENA_GEST_RANK: &str = "__jx2_arena_gest_rank()";
const SCRIPT_ARENA_TEAM_CREATE: &str = "__jx2_arena_team_create()";
const SCRIPT_ARENA_TEAM_JOIN: &str = "__jx2_arena_team_join()";

const ARENA_PANEL_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=130\nTop=48\nWidth=540\nHeight=430\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=280\nHeight=22\nFont=14\nColor=255,232,160\n$Text=ARENA / 3V3 / GEST\n\
[BtnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=472\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[Btn3v3]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=40\nWidth=76\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=3v3\n\
[BtnXvXRank]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=98\nTop=40\nWidth=84\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=XvX Rank\n\
[BtnNvn]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=188\nTop=40\nWidth=84\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=NvN Hall\n\
[BtnFightTeam]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=278\nTop=40\nWidth=94\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=FightTeam\n\
[BtnGest]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=378\nTop=40\nWidth=104\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Gest Arena\n\
[BtnSignup]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=390\nWidth=112\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Gest Signup\n\
[BtnQueryRank]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=136\nTop=390\nWidth=112\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Query Rank\n\
[BtnCreateTeam]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=256\nTop=390\nWidth=124\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Create Team\n\
[BtnJoinTeam]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=388\nTop=390\nWidth=124\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Join Team\n";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ArenaTab {
    #[default]
    GestConvention,
    XvX3v3,
    XvXRank,
    NvnHall,
    NvnRoom,
    FightTeam,
    GestRank,
}

impl ArenaTab {
    fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::XvX3v3,
            2 => Self::XvXRank,
            3 => Self::NvnHall,
            4 => Self::FightTeam,
            5 => Self::GestRank,
            6 => Self::NvnRoom,
            _ => Self::GestConvention,
        }
    }

    fn from_raw_target(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "3v3" => Self::XvX3v3,
            "xvxrank" | "rank" => Self::XvXRank,
            "nvnhall" => Self::NvnHall,
            "nvnroom" => Self::NvnRoom,
            "fightteam" => Self::FightTeam,
            _ => Self::GestConvention,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::GestConvention => "Gest Convention",
            Self::XvX3v3 => "3v3 Arena",
            Self::XvXRank => "XvX Rankings",
            Self::NvnHall => "NvN Hall",
            Self::NvnRoom => "NvN Room",
            Self::FightTeam => "Fight Team",
            Self::GestRank => "Gest Rankings",
        }
    }

    fn legacy_hash(self) -> u32 {
        match self {
            Self::GestConvention => LEGACY_GEST_REG_HASH,
            Self::XvX3v3 => LEGACY_XVX_3V3_HASH,
            Self::XvXRank => LEGACY_XVX_RANK_HASH,
            Self::NvnHall => LEGACY_NVN_HALL_HASH,
            Self::NvnRoom => LEGACY_NVN_ROOM_HASH,
            Self::FightTeam => LEGACY_FIGHT_TEAM_MAIN_HASH,
            Self::GestRank => LEGACY_GEST_RANK_SCORE_HASH,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct ArenaUiState {
    active_tab: ArenaTab,
    active_team_id: u64,
    rank_page: u16,
    last_gest_op: Option<u8>,
    status_banner: Option<String>,
    // Client preference state updated by script commands outside ParityModuleCtx.
    full_window: bool,
    mode_3d: bool,
    screen_mode_toggles: u32,
    hold_cursor: bool,
    print_screen_requests: u32,
    pending_fullscreen: Option<bool>,
    pending_cursor_grab: Option<bool>,
    screenshot_requested: bool,
}

impl ArenaUiState {
    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(
            hash,
            LEGACY_XVX_FRAME_HASH
                | LEGACY_XVX_3V3_HASH
                | LEGACY_XVX_RANK_HASH
                | LEGACY_NVN_HALL_HASH
                | LEGACY_NVN_CREATE_ROOM_HASH
                | LEGACY_NVN_INPUT_ROOM_HASH
                | LEGACY_NVN_ROOM_HASH
                | LEGACY_FIGHT_TEAM_FRAME_HASH
                | LEGACY_FIGHT_TEAM_MAIN_HASH
                | LEGACY_FIGHT_TEAM_CREATE_HASH
                | LEGACY_FIGHT_TEAM_JOIN_HASH
                | LEGACY_FIGHT_TEAM_RANK_HASH
                | LEGACY_FIGHT_TEAM_SEARCH_HASH
                | LEGACY_GEST_FRAME_HASH
                | LEGACY_GEST_REG_HASH
                | LEGACY_GEST_RANK_CROSS_HASH
                | LEGACY_GEST_RANK_SCORE_HASH
                | LEGACY_GEST_RANK_QUAL_HASH
                | ARENA_PANEL_HASH
        )
    }

    fn close_screens(&self, shell: &mut jx2_ui::DawnUiShell) {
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

    fn open_active_tab(&mut self, ctx: &mut ParityModuleCtx<'_>) {
        self.close_screens(ctx.shell);
        if let Some(open_hash) = crate::host::open_preferred_world_screen(
            ctx.shell,
            ctx.pak_source,
            ctx.audio,
            self.active_tab.legacy_hash(),
            ARENA_PANEL_HASH,
            false,
        ) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == open_hash)
            {
                self.bind_arena_widgets(screen, ctx.pak_source);
                self.sync_widget_labels(screen);
            }
        }
    }

    fn bind_arena_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        for close_name in ["BtnClose", "btnClose", "Close", "CloseBtn"] {
            if screen.tree.find(close_name).is_some() {
                set_widget_button(screen, close_name, Some(SCRIPT_ARENA_CLOSE));
            }
        }
        for (name, idx) in [
            ("BtnGest", 0),
            ("Btn3v3", 1),
            ("BtnXvXRank", 2),
            ("BtnNvn", 3),
            ("BtnFightTeam", 4),
        ] {
            if screen.tree.find(name).is_some() {
                set_widget_button(
                    screen,
                    name,
                    Some(&format!("{SCRIPT_ARENA_TAB_PREFIX}{idx}")),
                );
            }
        }
        if screen.tree.find("BtnSignup").is_some() {
            set_widget_button(screen, "BtnSignup", Some(SCRIPT_ARENA_GEST_SIGNUP));
        }
        if screen.tree.find("BtnQueryRank").is_some() {
            set_widget_button(screen, "BtnQueryRank", Some(SCRIPT_ARENA_GEST_RANK));
        }
        if screen.tree.find("BtnCreateTeam").is_some() {
            set_widget_button(screen, "BtnCreateTeam", Some(SCRIPT_ARENA_TEAM_CREATE));
        }
        if screen.tree.find("BtnJoinTeam").is_some() {
            set_widget_button(screen, "BtnJoinTeam", Some(SCRIPT_ARENA_TEAM_JOIN));
        }
        strip_missing_sprites(screen, |hash| {
            crate::host::sprite_exists_in_pak(pak_source, hash)
        });
    }

    fn sync_widget_labels(&self, screen: &mut OpenScreen) {
        set_text_prop(screen, "WndTitle", self.active_tab.label());
    }

    /// Exact `body_len` (bytes after opcode `0x68`) per `FightTeamNotify` subcommand (`z_unpacked.exe 0x0043df00..0x0043eb65`).
    pub(crate) const fn fight_team_notify_payload_len(sub_cmd: u8) -> Option<usize> {
        match sub_cmd {
            0x00 | 0x04 => Some(0x17),
            0x01 | 0x07 | 0x08 => Some(0x2f),
            0x02 => Some(0x31),
            0x03 | 0x09 => Some(0x0f),
            0x05 => Some(0x1b),
            0x06 => Some(0x30),
            0x10 => Some(0x37),
            _ => None,
        }
    }

    // TODO(FEAT-23-STAGE2): replace RawUnknown with typed C2sFightTeamNotify once server-side C2S 0x68 is verified.
    pub(crate) fn build_fight_team_notify_payload(
        sub_cmd: u8,
        team_id: u64,
        body: &[u8],
    ) -> Vec<u8> {
        const HDR_LEN: usize = 4 + 1 + 8;
        let total_len =
            Self::fight_team_notify_payload_len(sub_cmd).unwrap_or(HDR_LEN + body.len());
        let body_len = u32::try_from(total_len).unwrap_or(u32::MAX);
        let mut payload = vec![0u8; total_len];
        payload[0..4].copy_from_slice(&body_len.to_le_bytes());
        payload[4] = sub_cmd;
        payload[5..13].copy_from_slice(&team_id.to_le_bytes());
        let copy_len = body.len().min(total_len.saturating_sub(HDR_LEN));
        payload[HDR_LEN..HDR_LEN + copy_len].copy_from_slice(&body[..copy_len]);
        payload
    }

    fn emit_fight_team_notify(
        &mut self,
        session: &mut GameSession,
        sub_cmd: u8,
        team_id: u64,
        body: &[u8],
    ) {
        let payload = Self::build_fight_team_notify_payload(sub_cmd, team_id, body);
        session.queue_client_packet(ClientPacket::RawUnknown {
            opcode: 0x68,
            payload: Bytes::from(payload),
        });
    }

    #[cfg(test)]
    pub(crate) fn active_tab(&self) -> ArenaTab {
        self.active_tab
    }

    pub(crate) fn take_pending_fullscreen(&mut self) -> Option<bool> {
        self.pending_fullscreen.take()
    }

    pub(crate) fn take_pending_cursor_grab(&mut self) -> Option<bool> {
        self.pending_cursor_grab.take()
    }

    pub(crate) fn take_screenshot_request(&mut self) -> bool {
        std::mem::take(&mut self.screenshot_requested)
    }

    #[cfg(test)]
    pub(crate) fn client_prefs(&self) -> (bool, bool, u32, bool, u32) {
        (
            self.full_window,
            self.mode_3d,
            self.screen_mode_toggles,
            self.hold_cursor,
            self.print_screen_requests,
        )
    }
}

impl ParityScreenModule for ArenaUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(ARENA_PANEL_INI, ARENA_PANEL_HASH));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        for hash in [
            LEGACY_XVX_FRAME_HASH,
            LEGACY_XVX_3V3_HASH,
            LEGACY_XVX_RANK_HASH,
            LEGACY_NVN_HALL_HASH,
            LEGACY_NVN_CREATE_ROOM_HASH,
            LEGACY_NVN_INPUT_ROOM_HASH,
            LEGACY_NVN_ROOM_HASH,
            LEGACY_FIGHT_TEAM_FRAME_HASH,
            LEGACY_FIGHT_TEAM_MAIN_HASH,
            LEGACY_FIGHT_TEAM_CREATE_HASH,
            LEGACY_FIGHT_TEAM_JOIN_HASH,
            LEGACY_FIGHT_TEAM_RANK_HASH,
            LEGACY_FIGHT_TEAM_SEARCH_HASH,
            LEGACY_GEST_FRAME_HASH,
            LEGACY_GEST_REG_HASH,
            LEGACY_GEST_RANK_CROSS_HASH,
            LEGACY_GEST_RANK_SCORE_HASH,
            LEGACY_GEST_RANK_QUAL_HASH,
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
            self.bind_arena_widgets(screen, pak_source);
        }
    }

    fn hides_party_hud(&self, screen: &OpenScreen) -> bool {
        Self::is_own_screen_hash(screen.hash)
    }

    fn handle_open_target(
        &mut self,
        target: OpenTarget,
        raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        if target != OpenTarget::Arena {
            return false;
        }
        let requested_tab = ArenaTab::from_raw_target(raw_target);
        let already_open = ctx
            .shell
            .screens()
            .iter()
            .any(|s| Self::is_own_screen_hash(s.hash));
        if already_open && self.active_tab == requested_tab {
            self.close_screens(ctx.shell);
            return true;
        }
        self.active_tab = requested_tab;
        self.open_active_tab(ctx);
        true
    }

    fn handle_script_command(
        &mut self,
        cmd: &ScriptHostCommand,
        _ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        match cmd {
            ScriptHostCommand::SetFullWindow(enabled) => {
                self.full_window = *enabled;
                self.pending_fullscreen = Some(*enabled);
                true
            }
            ScriptHostCommand::Set3D(enabled) => {
                // Set3D has 0 hits in z_unpacked.exe:0x008fbce8 (non-legacy JX1 leftover).
                tracing::debug!(enabled, "ignoring non-legacy Set3D command");
                true
            }
            ScriptHostCommand::SwitchScreen => {
                self.full_window = !self.full_window;
                self.screen_mode_toggles = self.screen_mode_toggles.saturating_add(1);
                self.pending_fullscreen = Some(self.full_window);
                true
            }
            ScriptHostCommand::HoldCursor => {
                self.hold_cursor = !self.hold_cursor;
                self.pending_cursor_grab = Some(self.hold_cursor);
                true
            }
            ScriptHostCommand::PrintScreen => {
                self.print_screen_requests = self.print_screen_requests.saturating_add(1);
                self.screenshot_requested = true;
                true
            }
            _ => false,
        }
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let UiAction::RunScript(script) = action else {
            return false;
        };
        if let Some(idx_str) = script.strip_prefix(SCRIPT_ARENA_TAB_PREFIX) {
            if let Ok(idx) = idx_str.trim().parse::<usize>() {
                self.active_tab = ArenaTab::from_index(idx);
                self.open_active_tab(ctx);
                return true;
            }
        }
        match script.as_str() {
            SCRIPT_ARENA_CLOSE => {
                self.close_screens(ctx.shell);
                true
            }
            SCRIPT_ARENA_GEST_SIGNUP => {
                self.last_gest_op = Some(1);
                ctx.session
                    .send_gest_convention_operation(C2sGestConventionOperation { op: 1, param: 0 });
                self.status_banner = Some("Sent GestConvention signup (0x5b)".to_owned());
                true
            }
            SCRIPT_ARENA_GEST_RANK => {
                self.rank_page = self.rank_page.saturating_add(1);
                ctx.session
                    .send_gest_convention_rank_op(C2sGestConventionRankOp {
                        op: 1,
                        param1: self.rank_page,
                        param2: 0,
                        param3: 0,
                    });
                self.status_banner = Some("Requested GestConvention rank (0x5c)".to_owned());
                true
            }
            SCRIPT_ARENA_TEAM_CREATE => {
                let body = [0u8; 34];
                self.emit_fight_team_notify(ctx.session, 0x01, self.active_team_id, &body);
                self.status_banner = Some("Sent FightTeam create (0x68/0x01)".to_owned());
                true
            }
            SCRIPT_ARENA_TEAM_JOIN => {
                let body = [0u8; 36];
                self.emit_fight_team_notify(ctx.session, 0x02, self.active_team_id, &body);
                self.status_banner = Some("Sent FightTeam join (0x68/0x02)".to_owned());
                true
            }
            _ => false,
        }
    }

    fn on_open_ui(&mut self, event: S2cOpenUiSync, ctx: &mut ParityModuleCtx<'_>) -> bool {
        // Authoritative OpenUiSync 0x0a (`CDC 0x83`, `比武大会-公用底图.ini`); see docs/evidence/server-driven-ui-and-s2c-multiplexers.md §3.
        if event.ui_id == S2cOpenUiSync::UI_ID_ARENA {
            self.active_tab = ArenaTab::GestConvention;
            self.open_active_tab(ctx);
            return true;
        }
        false
    }

    fn on_parity_s2c(&mut self, event: &ParityS2cEvent, _ctx: &mut ParityModuleCtx<'_>) -> bool {
        if let ParityS2cEvent::SubsystemDataSync(pkt) = event {
            if pkt.subsystem_id == 0x06 {
                if let Some(entry) = pkt.entries.first() {
                    let team_id = u64::from_le_bytes([
                        entry[0], entry[1], entry[2], entry[3], entry[4], entry[5], entry[6],
                        entry[7],
                    ]);
                    if team_id > 0 {
                        self.active_team_id = team_id;
                    }
                } else if pkt.tail.len() >= 8 {
                    let team_id = u64::from_le_bytes([
                        pkt.tail[0],
                        pkt.tail[1],
                        pkt.tail[2],
                        pkt.tail[3],
                        pkt.tail[4],
                        pkt.tail[5],
                        pkt.tail[6],
                        pkt.tail[7],
                    ]);
                    if team_id > 0 {
                        self.active_team_id = team_id;
                    }
                }
                self.status_banner = Some(format!(
                    "Arena subsystem update ({} entries)",
                    pkt.entry_count
                ));
                return true;
            }
        }
        false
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
            [140, 170, 220, 255],
        );
        let Some((panel_rect, clip)) = panel_clip_rect(screen, viewport) else {
            return;
        };
        let x = panel_rect.x + 18;
        let w = (panel_rect.width - 36).max(120);
        let gest_op = self
            .last_gest_op
            .map_or_else(|| "-".to_owned(), |op| op.to_string());
        let mode_3d = self.mode_3d;
        push_overlay_text(
            part,
            screen,
            clip,
            jx2_ui::RectI::new(x, panel_rect.y + 74, w, 20),
            &format!(
                "Arena View: {} | Team ID: {} | Rank Page: {} | Gest Op: {gest_op} | 3D: {mode_3d}",
                self.active_tab.label(),
                self.active_team_id,
                self.rank_page
            ),
            [255, 226, 150],
        );
        if let Some(banner) = self.status_banner.as_deref() {
            push_overlay_text(
                part,
                screen,
                clip,
                jx2_ui::RectI::new(x, panel_rect.y + panel_rect.height - 62, w, 18),
                banner,
                [180, 240, 190],
            );
        }
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
    use jx2_ui::{DawnUiShell, LayoutLoader};
    use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
    use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
    use std::path::PathBuf;
    use std::sync::Arc;

    fn test_session() -> Option<GameSession> {
        let client_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
        if !client_path.is_dir() {
            return None;
        }
        let data_dir = client_path.join("data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = data_dir.join(pak_name);
            vfs.add_package(PakArchive::open(pak_path).ok()?);
        }
        let sim = WorldSimulation::new(Arc::new(vfs)).ok()?;
        Some(GameSession::new(sim))
    }

    #[test]
    fn fight_team_notify_wire_payload_matches_spec() {
        let cases: &[(u8, usize)] = &[
            (0x00, 0x17),
            (0x01, 0x2f),
            (0x02, 0x31),
            (0x03, 0x0f),
            (0x04, 0x17),
            (0x05, 0x1b),
            (0x06, 0x30),
            (0x07, 0x2f),
            (0x08, 0x2f),
            (0x09, 0x0f),
            (0x10, 0x37),
        ];
        for &(sub_cmd, expected_len) in cases {
            let payload = ArenaUiState::build_fight_team_notify_payload(
                sub_cmd,
                0x1122_3344_5566_7788,
                &[0xAA, 0xBB],
            );
            assert_eq!(payload.len(), expected_len, "sub_cmd 0x{sub_cmd:02x}");
            assert_eq!(
                &payload[0..4],
                &(expected_len as u32).to_le_bytes(),
                "body_len for sub_cmd 0x{sub_cmd:02x}"
            );
            assert_eq!(payload[4], sub_cmd);
            assert_eq!(&payload[5..13], &0x1122_3344_5566_7788u64.to_le_bytes());
            assert_eq!(&payload[13..15], &[0xAA, 0xBB]);
            assert!(payload[15..].iter().all(|&b| b == 0));
        }
    }

    #[test]
    fn arena_screens_emit_0x5b_0x5c_0x68_and_handle_display_commands() {
        let Some(mut session) = test_session() else {
            return;
        };
        let mut state = ArenaUiState::default();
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
            last_cursor: PointI::default(),
            now_ms: 10,
        };

        assert!(state.handle_open_target(OpenTarget::Arena, "3v3", &mut ctx));
        assert_eq!(state.active_tab(), ArenaTab::XvX3v3);
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == ARENA_PANEL_HASH));

        let mut team_entry = [0u8; 68];
        team_entry[0..8].copy_from_slice(&0xDEAD_BEEF_CAFE_0001u64.to_le_bytes());
        assert!(state.on_parity_s2c(
            &ParityS2cEvent::SubsystemDataSync(jx2_protocol::S2cSubsystemDataSync {
                subsystem_id: 0x06,
                entry_count: 1,
                entries: vec![team_entry],
                tail: Vec::new(),
            }),
            &mut ctx
        ));

        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_ARENA_GEST_SIGNUP.to_owned()),
            &mut ctx
        ));
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_ARENA_GEST_RANK.to_owned()),
            &mut ctx
        ));
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_ARENA_TEAM_CREATE.to_owned()),
            &mut ctx
        ));
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_ARENA_TEAM_JOIN.to_owned()),
            &mut ctx
        ));

        let pkts = ctx.session.drain_outbound_packets();
        assert!(pkts
            .iter()
            .any(|p| matches!(p, ClientPacket::GestConventionOperation(_))));
        assert!(pkts
            .iter()
            .any(|p| matches!(p, ClientPacket::GestConventionRankOp(_))));
        let create_0x68 = pkts
            .iter()
            .find_map(|p| match p {
                ClientPacket::RawUnknown {
                    opcode: 0x68,
                    payload,
                } if payload.get(4) == Some(&0x01) => Some(payload),
                _ => None,
            })
            .expect("FightTeam create (0x68/0x01) must be emitted");
        assert_eq!(create_0x68.len(), 0x2f);
        assert_eq!(&create_0x68[0..4], &0x2fu32.to_le_bytes());
        assert_eq!(&create_0x68[5..13], &0xDEAD_BEEF_CAFE_0001u64.to_le_bytes());

        let join_0x68 = pkts
            .iter()
            .find_map(|p| match p {
                ClientPacket::RawUnknown {
                    opcode: 0x68,
                    payload,
                } if payload.get(4) == Some(&0x02) => Some(payload),
                _ => None,
            })
            .expect("FightTeam join (0x68/0x02) must be emitted");
        assert_eq!(join_0x68.len(), 0x31);
        assert_eq!(&join_0x68[0..4], &0x31u32.to_le_bytes());

        assert!(state.handle_script_command(&ScriptHostCommand::SetFullWindow(true), &mut ctx));
        assert!(state.handle_script_command(&ScriptHostCommand::Set3D(true), &mut ctx));
        assert!(state.handle_script_command(&ScriptHostCommand::SwitchScreen, &mut ctx));
        assert!(state.handle_script_command(&ScriptHostCommand::HoldCursor, &mut ctx));
        assert!(state.handle_script_command(&ScriptHostCommand::PrintScreen, &mut ctx));
        assert_eq!(state.client_prefs(), (false, false, 1, true, 1));

        let metrics = FixedMetrics { per_char: 7 };
        let mut draw_list = DrawList::default();
        if let Some(screen) = ctx.shell.screens().first() {
            state.draw_screen_overlay(
                screen,
                &mut draw_list,
                (800, 600),
                ctx.session,
                PointI::default(),
                &metrics,
            );
        }
        assert!(draw_list.stats.texts > 0);
    }
}
