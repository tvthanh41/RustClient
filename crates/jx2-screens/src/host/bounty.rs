//! Bounty/Killer, DailyGuide, MonthlyGoals, and Dice UI state (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;

use bytes::Bytes;
use jx2_app::{GameSession, GameSessionParityExt, ParityS2cEvent};
use jx2_protocol::{C2sRandomTaskCallBack, ClientPacket, S2cOpenUiSync};
use jx2_script::ScriptHostCommand;
use jx2_social::ChatSendRequest;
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

pub const LEGACY_KILLER_ALL_TASK_HASH: u32 = 0x347a_d87a;
pub const LEGACY_KILLER_CREATE_TASK_HASH: u32 = 0x83b1_ce10;
pub const LEGACY_KILLER_OWN_TASK_HASH: u32 = 0x3b32_1436;
pub const LEGACY_DAILY_GUIDE_HASH: u32 = 0xe925_94e2; // \ui\第三版\每日指引.ini
pub const LEGACY_MONTHLY_GOALS_HASH: u32 = 0x10cf_3152; // \ui\第三版\monthly_goals.ini
pub const LEGACY_DICE_FRAME_HASH: u32 = 0x3d74_8f3b; // \ui\第三版\投色子-公用.ini
pub const LEGACY_DICE_HASH: u32 = 0x8679_bd61; // \ui\第三版\投色子.ini
pub const LEGACY_DICE_WEAVE_BINGO_HASH: u32 = 0xc887_4358;

pub(crate) const BOUNTY_PANEL_HASH: u32 = 0x4A58_3722;

const SCRIPT_BOUNTY_CLOSE: &str = "__jx2_bounty_close()";
const SCRIPT_BOUNTY_TAB_PREFIX: &str = "__jx2_bounty_tab:";
const SCRIPT_BOUNTY_WANTED_QUERY: &str = "__jx2_bounty_wanted_query()";
const SCRIPT_BOUNTY_WANTED_ACCEPT: &str = "__jx2_bounty_wanted_accept()";
const SCRIPT_BOUNTY_DICE_ROLL: &str = "__jx2_bounty_dice_roll()";
const SCRIPT_BOUNTY_DICE_PASS: &str = "__jx2_bounty_dice_pass()";

const BOUNTY_PANEL_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=140\nTop=48\nWidth=520\nHeight=420\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=280\nHeight=22\nFont=14\nColor=255,232,160\n$Text=BOUNTY / DAILY / DICE\n\
[BtnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=452\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[BtnKillerAll]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=40\nWidth=90\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=All Tasks\n\
[BtnKillerOwn]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=112\nTop=40\nWidth=90\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Own Task\n\
[BtnDailyGuide]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=208\nTop=40\nWidth=96\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=DailyGuide\n\
[BtnMonthlyGoals]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=310\nTop=40\nWidth=104\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Monthly\n\
[BtnDiceTab]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=420\nTop=40\nWidth=84\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Dice\n\
[BtnQueryWanted]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=382\nWidth=112\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Query Bounty\n\
[AcceptBtn]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=136\nTop=382\nWidth=112\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Accept\n\
[BtnRoll]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=256\nTop=382\nWidth=112\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Roll Dice\n\
[BtnPass]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=376\nTop=382\nWidth=112\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Pass Dice\n";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum BountyTab {
    #[default]
    KillerAll,
    KillerCreate,
    KillerOwn,
    DailyGuide,
    MonthlyGoals,
    Dice,
}

impl BountyTab {
    fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::KillerOwn,
            2 => Self::DailyGuide,
            3 => Self::MonthlyGoals,
            4 => Self::Dice,
            5 => Self::KillerCreate,
            _ => Self::KillerAll,
        }
    }

    fn from_raw_target(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "dailyguide" => Self::DailyGuide,
            "monthlygoals" => Self::MonthlyGoals,
            "dice" => Self::Dice,
            "newtaskinfo" | "taskface" => Self::KillerOwn,
            "taskcancel" => Self::KillerCreate,
            _ => Self::KillerAll,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::KillerAll => "Wanted Bounty Tasks",
            Self::KillerCreate => "Create Bounty Task",
            Self::KillerOwn => "My Bounty Tasks",
            Self::DailyGuide => "Daily Guide",
            Self::MonthlyGoals => "Monthly Goals",
            Self::Dice => "Roll Item Dice",
        }
    }

    fn legacy_hash(self) -> u32 {
        match self {
            Self::KillerAll => LEGACY_KILLER_ALL_TASK_HASH,
            Self::KillerCreate => LEGACY_KILLER_CREATE_TASK_HASH,
            Self::KillerOwn => LEGACY_KILLER_OWN_TASK_HASH,
            Self::DailyGuide => LEGACY_DAILY_GUIDE_HASH,
            Self::MonthlyGoals => LEGACY_MONTHLY_GOALS_HASH,
            Self::Dice => LEGACY_DICE_HASH,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct BountyUiState {
    active_tab: BountyTab,
    active_bounty_id: u32,
    active_roll_id: u32,
    active_roll_item_id: u32,
    gtask_notify_count: u32,
    status_banner: Option<String>,
    // Client state updated by SayEmote & SwitchPrivateMsgMode script commands.
    last_emote: Option<(String, String, i32)>,
    private_msg_mode: bool,
    pub(crate) emote_templates: std::collections::BTreeMap<String, String>,
}

impl BountyUiState {
    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(
            hash,
            LEGACY_KILLER_ALL_TASK_HASH
                | LEGACY_KILLER_CREATE_TASK_HASH
                | LEGACY_KILLER_OWN_TASK_HASH
                | LEGACY_DAILY_GUIDE_HASH
                | LEGACY_MONTHLY_GOALS_HASH
                | LEGACY_DICE_FRAME_HASH
                | LEGACY_DICE_HASH
                | LEGACY_DICE_WEAVE_BINGO_HASH
                | BOUNTY_PANEL_HASH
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
            BOUNTY_PANEL_HASH,
            false,
        ) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == open_hash)
            {
                self.bind_bounty_widgets(screen, ctx.pak_source);
                self.sync_widget_labels(screen);
            }
        }
    }

    fn bind_bounty_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        for close_name in ["BtnClose", "btnClose", "Close", "LeaveBtn"] {
            if screen.tree.find(close_name).is_some() {
                set_widget_button(screen, close_name, Some(SCRIPT_BOUNTY_CLOSE));
            }
        }
        for (name, idx) in [
            ("BtnKillerAll", 0),
            ("BtnKillerOwn", 1),
            ("BtnDailyGuide", 2),
            ("BtnMonthlyGoals", 3),
            ("BtnDiceTab", 4),
        ] {
            if screen.tree.find(name).is_some() {
                set_widget_button(
                    screen,
                    name,
                    Some(&format!("{SCRIPT_BOUNTY_TAB_PREFIX}{idx}")),
                );
            }
        }
        if screen.tree.find("BtnQueryWanted").is_some() {
            set_widget_button(screen, "BtnQueryWanted", Some(SCRIPT_BOUNTY_WANTED_QUERY));
        }
        if screen.tree.find("AcceptBtn").is_some() {
            set_widget_button(screen, "AcceptBtn", Some(SCRIPT_BOUNTY_WANTED_ACCEPT));
        }
        if screen.tree.find("BtnRoll").is_some() {
            set_widget_button(screen, "BtnRoll", Some(SCRIPT_BOUNTY_DICE_ROLL));
        }
        if screen.tree.find("BtnPass").is_some() {
            set_widget_button(screen, "BtnPass", Some(SCRIPT_BOUNTY_DICE_PASS));
        }
        strip_missing_sprites(screen, |hash| {
            crate::host::sprite_exists_in_pak(pak_source, hash)
        });
    }

    fn sync_widget_labels(&self, screen: &mut OpenScreen) {
        set_text_prop(screen, "WndTitle", self.active_tab.label());
    }

    // TODO(FEAT-23-STAGE2): replace RawUnknown with typed C2sWantedBossHandler once server-side C2S 0x6a is verified.
    pub(crate) fn build_wanted_boss_payload(
        sub_cmd: u8,
        param1: u32,
        param2: u32,
        param3: u32,
    ) -> [u8; 19] {
        let mut payload = [0u8; 19];
        payload[0..4].copy_from_slice(&0x13u32.to_le_bytes());
        payload[4] = sub_cmd;
        // payload[5..7] = 0u16 pad
        payload[7..11].copy_from_slice(&param1.to_le_bytes());
        payload[11..15].copy_from_slice(&param2.to_le_bytes());
        payload[15..19].copy_from_slice(&param3.to_le_bytes());
        payload
    }

    // TODO(FEAT-23-STAGE2): replace RawUnknown with typed C2sRollAItem once server-side C2S 0x52 is verified.
    pub(crate) fn build_roll_a_item_payload(action: u8, roll_id: u32, item_id: u32) -> [u8; 9] {
        let mut payload = [0u8; 9];
        payload[0] = action;
        payload[1..5].copy_from_slice(&roll_id.to_le_bytes());
        payload[5..9].copy_from_slice(&item_id.to_le_bytes());
        payload
    }

    fn emit_wanted_boss(
        &self,
        session: &mut GameSession,
        sub_cmd: u8,
        param1: u32,
        param2: u32,
        param3: u32,
    ) {
        let payload = Self::build_wanted_boss_payload(sub_cmd, param1, param2, param3);
        session.queue_client_packet(ClientPacket::RawUnknown {
            opcode: 0x6a,
            payload: Bytes::copy_from_slice(&payload),
        });
    }

    fn emit_roll_a_item(&self, session: &mut GameSession, action: u8, roll_id: u32, item_id: u32) {
        let payload = Self::build_roll_a_item_payload(action, roll_id, item_id);
        session.queue_client_packet(ClientPacket::RawUnknown {
            opcode: 0x52,
            payload: Bytes::copy_from_slice(&payload),
        });
    }

    fn execute_say_emote(
        &mut self,
        target: &str,
        channel: &str,
        emote_id: i32,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        self.last_emote = Some((target.to_owned(), channel.to_owned(), emote_id));
        let text = self
            .emote_templates
            .get(&emote_id.to_string())
            .cloned()
            .unwrap_or_else(|| format!("/emote:{emote_id}"));
        if !target.trim().is_empty() {
            let _ = ctx.session.request_chat_send(
                &ChatSendRequest::Whisper {
                    target: target.to_owned(),
                    text,
                },
                ctx.now_ms,
            );
            return true;
        }
        let chat_view = ctx.session.chat_view();
        let channel_id = chat_view
            .channels
            .iter()
            .find(|c| channel.trim().is_empty() || c.name.eq_ignore_ascii_case(channel.trim()))
            .or_else(|| chat_view.channels.first())
            .map(|c| c.channel_id);
        if let Some(channel_id) = channel_id {
            let _ = ctx
                .session
                .request_chat_send(&ChatSendRequest::Channel { channel_id, text }, ctx.now_ms);
        }
        true
    }

    #[cfg(test)]
    pub(crate) fn set_roll_context(&mut self, roll_id: u32, item_id: u32) {
        self.active_roll_id = roll_id;
        self.active_roll_item_id = item_id;
    }

    #[cfg(test)]
    pub(crate) fn set_active_bounty_id(&mut self, bounty_id: u32) {
        self.active_bounty_id = bounty_id;
    }

    #[cfg(test)]
    pub(crate) fn active_tab(&self) -> BountyTab {
        self.active_tab
    }

    #[cfg(test)]
    pub(crate) fn last_emote(&self) -> Option<&(String, String, i32)> {
        self.last_emote.as_ref()
    }

    #[cfg(test)]
    pub(crate) fn private_msg_mode(&self) -> bool {
        self.private_msg_mode
    }
}

impl ParityScreenModule for BountyUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(BOUNTY_PANEL_INI, BOUNTY_PANEL_HASH));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        for hash in [
            LEGACY_KILLER_ALL_TASK_HASH,
            LEGACY_KILLER_CREATE_TASK_HASH,
            LEGACY_KILLER_OWN_TASK_HASH,
            LEGACY_DAILY_GUIDE_HASH,
            LEGACY_MONTHLY_GOALS_HASH,
            LEGACY_DICE_FRAME_HASH,
            LEGACY_DICE_HASH,
            LEGACY_DICE_WEAVE_BINGO_HASH,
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
            self.bind_bounty_widgets(screen, pak_source);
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
        if target != OpenTarget::Bounty {
            return false;
        }
        let requested_tab = BountyTab::from_raw_target(raw_target);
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
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        match cmd {
            ScriptHostCommand::SayEmote {
                target,
                channel,
                emote_id,
            } => self.execute_say_emote(target, channel, *emote_id, ctx),
            ScriptHostCommand::SwitchPrivateMsgMode => {
                // TODO(FEAT-23-STAGE2): forward private-message isolation mode to ChatStore filter.
                self.private_msg_mode = !self.private_msg_mode;
                true
            }
            _ => false,
        }
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let UiAction::RunScript(script) = action else {
            return false;
        };
        if let Some(idx_str) = script.strip_prefix(SCRIPT_BOUNTY_TAB_PREFIX) {
            if let Ok(idx) = idx_str.trim().parse::<usize>() {
                self.active_tab = BountyTab::from_index(idx);
                self.open_active_tab(ctx);
                return true;
            }
        }
        match script.as_str() {
            SCRIPT_BOUNTY_CLOSE => {
                self.close_screens(ctx.shell);
                true
            }
            SCRIPT_BOUNTY_WANTED_QUERY => {
                self.emit_wanted_boss(ctx.session, 0x00, self.active_bounty_id, 0, 0);
                self.status_banner = Some("Requested WantedBoss list (0x6a/0x00)".to_owned());
                true
            }
            SCRIPT_BOUNTY_WANTED_ACCEPT => {
                self.emit_wanted_boss(ctx.session, 0x01, self.active_bounty_id, 0, 0);
                ctx.session
                    .send_random_task_callback(C2sRandomTaskCallBack {
                        task_id: self.active_bounty_id,
                        param1: 1,
                    });
                self.status_banner = Some(format!(
                    "Accepted bounty task {} (0x6a/0x01 + 0x4a)",
                    self.active_bounty_id
                ));
                true
            }
            SCRIPT_BOUNTY_DICE_ROLL => {
                self.emit_roll_a_item(
                    ctx.session,
                    1,
                    self.active_roll_id,
                    self.active_roll_item_id,
                );
                self.status_banner = Some("Rolled dice for item (0x52/1)".to_owned());
                true
            }
            SCRIPT_BOUNTY_DICE_PASS => {
                self.emit_roll_a_item(
                    ctx.session,
                    0,
                    self.active_roll_id,
                    self.active_roll_item_id,
                );
                self.status_banner = Some("Passed dice roll (0x52/0)".to_owned());
                true
            }
            _ => false,
        }
    }

    fn on_open_ui(&mut self, event: S2cOpenUiSync, ctx: &mut ParityModuleCtx<'_>) -> bool {
        if event.ui_id == 0x001a {
            self.active_tab = BountyTab::DailyGuide;
            self.open_active_tab(ctx);
            return true;
        }
        false
    }

    fn on_parity_s2c(&mut self, event: &ParityS2cEvent, _ctx: &mut ParityModuleCtx<'_>) -> bool {
        if let ParityS2cEvent::GTaskNotify(pkt) = event {
            self.gtask_notify_count = self.gtask_notify_count.saturating_add(1);
            self.active_bounty_id = u32::from(pkt.param_c);
            self.status_banner = Some(format!(
                "GTask notify: task={} state={}",
                pkt.param_c, pkt.param_b
            ));
            return true;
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
            [24, 22, 20, 240],
            [184, 158, 110, 255],
        );
        let Some((panel_rect, clip)) = panel_clip_rect(screen, viewport) else {
            return;
        };
        let x = panel_rect.x + 18;
        let w = (panel_rect.width - 36).max(120);
        push_overlay_text(
            part,
            screen,
            clip,
            jx2_ui::RectI::new(x, panel_rect.y + 74, w, 20),
            &format!(
                "View: {} | Active Task: {} | Roll ID: {} | GTask Events: {}",
                self.active_tab.label(),
                self.active_bounty_id,
                self.active_roll_id,
                self.gtask_notify_count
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
    use jx2_protocol::S2cGTaskNotify;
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
    fn wanted_boss_and_roll_item_wire_payloads_match_spec() {
        let wanted = BountyUiState::build_wanted_boss_payload(0x03, 11, 22, 33);
        assert_eq!(wanted.len(), 19);
        assert_eq!(&wanted[0..4], &0x13u32.to_le_bytes());
        assert_eq!(wanted[4], 0x03);
        assert_eq!(&wanted[5..7], &[0, 0]);
        assert_eq!(&wanted[7..11], &11u32.to_le_bytes());
        assert_eq!(&wanted[11..15], &22u32.to_le_bytes());
        assert_eq!(&wanted[15..19], &33u32.to_le_bytes());

        let roll = BountyUiState::build_roll_a_item_payload(1, 777, 888);
        assert_eq!(roll.len(), 9);
        assert_eq!(roll[0], 1);
        assert_eq!(&roll[1..5], &777u32.to_le_bytes());
        assert_eq!(&roll[5..9], &888u32.to_le_bytes());
    }

    #[test]
    fn bounty_screens_emit_0x6a_0x52_0x4a_and_handle_emote_commands() {
        let Some(mut session) = test_session() else {
            return;
        };
        let mut state = BountyUiState::default();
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

        assert!(state.handle_open_target(OpenTarget::Bounty, "dailyguide", &mut ctx));
        assert_eq!(state.active_tab(), BountyTab::DailyGuide);
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == BOUNTY_PANEL_HASH));

        state.set_active_bounty_id(404);
        state.set_roll_context(77, 909);

        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_BOUNTY_WANTED_ACCEPT.to_owned()),
            &mut ctx
        ));
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_BOUNTY_DICE_ROLL.to_owned()),
            &mut ctx
        ));
        let pkts = ctx.session.drain_outbound_packets();
        assert!(pkts
            .iter()
            .any(|p| matches!(p, ClientPacket::RawUnknown { opcode: 0x6a, .. })));
        assert!(pkts
            .iter()
            .any(|p| matches!(p, ClientPacket::RandomTaskCallBack(_))));
        assert!(pkts
            .iter()
            .any(|p| matches!(p, ClientPacket::RawUnknown { opcode: 0x52, .. })));

        assert!(state.on_parity_s2c(
            &ParityS2cEvent::GTaskNotify(S2cGTaskNotify {
                param_a: 1,
                param_b: 2,
                param_c: 555,
                param_d: 0,
            }),
            &mut ctx
        ));

        assert!(state.handle_script_command(
            &ScriptHostCommand::SayEmote {
                target: "Alice".to_owned(),
                channel: "World".to_owned(),
                emote_id: 7,
            },
            &mut ctx
        ));
        assert_eq!(
            state.last_emote(),
            Some(&("Alice".to_owned(), "World".to_owned(), 7))
        );
        assert!(state.handle_script_command(&ScriptHostCommand::SwitchPrivateMsgMode, &mut ctx));
        assert!(state.private_msg_mode());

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
