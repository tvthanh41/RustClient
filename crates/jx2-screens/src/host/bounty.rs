//! Bounty/Killer, DailyGuide, MonthlyGoals, and Dice UI state (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;

use jx2_app::{GameSession, GameSessionParityExt, ParityS2cEvent};
use jx2_protocol::{
    C2sNotifyBig, C2sNotifyEnvelope, C2sRandomTaskCallBack, C2sRollAItem, C2sWantedBossHandler,
    ClientPacket,
};
use jx2_script::ScriptHostCommand;
use jx2_social::ChatSendRequest;
use jx2_ui::layout::{RawValue, WndClass};
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{parse_layout, LayoutDoc, OpenScreen, UiAction};
use jx2_vfs::PakArchive;

use super::ui_helpers::{set_text_prop, set_widget_visible};
use crate::host::ui_helpers::prepare_legacy_parity_doc;
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::{set_widget_button, strip_missing_sprites};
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

/// Verified absent from all 15 shipped PAKs (RE Rule 8; see
/// `docs/evidence/legacy-pak-ui-replacement-and-hash-recovery.md` §1.2).
const ABSENT_KILLER_DICE_HASHES: [u32; 4] = [
    LEGACY_KILLER_ALL_TASK_HASH,
    LEGACY_KILLER_CREATE_TASK_HASH,
    LEGACY_KILLER_OWN_TASK_HASH,
    LEGACY_DICE_WEAVE_BINGO_HASH,
];

const SCRIPT_BOUNTY_CLOSE: &str = "__jx2_bounty_close()";
const SCRIPT_BOUNTY_TAB_PREFIX: &str = "__jx2_bounty_tab:";
const SCRIPT_BOUNTY_WANTED_QUERY: &str = "__jx2_bounty_wanted_query()";
const SCRIPT_BOUNTY_WANTED_ACCEPT: &str = "__jx2_bounty_wanted_accept()";
const SCRIPT_BOUNTY_DICE_ROLL: &str = "__jx2_bounty_dice_roll()";
const SCRIPT_BOUNTY_DICE_PASS: &str = "__jx2_bounty_dice_pass()";
const SCRIPT_BOUNTY_WANTED_SUB_PREFIX: &str = "__jx2_bounty_wanted_sub:";
const SCRIPT_BOUNTY_DICE_GREED: &str = "__jx2_bounty_dice_greed()";
const SCRIPT_BOUNTY_MONTHLY_AWARD: &str = "__jx2_bounty_monthly_award()";
const ROLL_ACTION_PASS: u8 = 0;
const ROLL_ACTION_NEED: u8 = 1;
const ROLL_ACTION_GREED: u8 = 2;
const SCRIPT_BOUNTY_DAILY_TAB_PREFIX: &str = "__jx2_bounty_daily_tab:";
const SCRIPT_BOUNTY_MONTHLY_TAB_PREFIX: &str = "__jx2_bounty_monthly_tab:";
const SCRIPT_BOUNTY_MONTHLY_PAGE_PREV: &str = "__jx2_bounty_monthly_page:prev";
const SCRIPT_BOUNTY_MONTHLY_PAGE_NEXT: &str = "__jx2_bounty_monthly_page:next";

const BOUNTY_PANEL_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=140\nTop=48\nWidth=460\nHeight=220\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=360\nHeight=22\nFont=14\nColor=255,232,160\n$Text=BOUNTY TASKS\n\
[TxtStatus]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=48\nWidth=428\nHeight=120\nFont=12\nColor=224,224,224\n$Text=\n\
[BtnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=392\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n";

fn ensure_min_size(sec: &mut jx2_ui::layout::WidgetDef, w: &str, h: &str) {
    for (k, v) in [("Width", w), ("Height", h)] {
        if sec.get_i32(k).unwrap_or(0) <= 0 {
            sec.explicit.insert(k, RawValue::text(v));
            if let Some(res) = sec.resolved.as_mut() {
                res.insert(k, RawValue::text(v));
            }
        }
    }
}

fn normalize_daily_guide_doc(doc: &mut LayoutDoc) {
    let (list_idx, award_idx, reg_idx) = (
        doc.index_of("listData"),
        doc.index_of("Award"),
        doc.index_of("RegDialog"),
    );
    for idx in 0..doc.sections.len() {
        let name = doc.sections[idx].name.as_ref();
        let target = if !name.eq_ignore_ascii_case("listData") && name.starts_with("listData_") {
            list_idx
        } else if !name.eq_ignore_ascii_case("Award") && name.starts_with("Award_") {
            award_idx
        } else if !name.eq_ignore_ascii_case("RegDialog") && name.starts_with("RegDialog_") {
            reg_idx
        } else {
            None
        };
        if let Some(p) = target.filter(|_| doc.sections[idx].parent.is_none()) {
            let pname = doc.sections[p].name.clone();
            let sec = &mut doc.sections[idx];
            (sec.parent_index, sec.parent, sec.implicit_parent) = (Some(p), Some(pname), false);
        }
    }
    if let Some(i) = doc.index_of("txtTitle") {
        ensure_min_size(&mut doc.sections[i], "160", "20");
    }
}

fn normalize_dice_row_doc(doc: &mut LayoutDoc) {
    if let Some(i) = doc.index_of("TimeInfo") {
        doc.sections[i].class = WndClass::WndText;
        ensure_min_size(&mut doc.sections[i], "180", "18");
    }
    if let Some(i) = doc.index_of("objItem") {
        doc.sections[i].class = WndClass::WndObjectBox;
    }
}

fn compose_dice_frame_doc(frame: &LayoutDoc, row: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(frame, LEGACY_DICE_FRAME_HASH);
    let Some(slot) = doc
        .index_of("Img3")
        .or_else(|| doc.index_of("Img0"))
        .or(doc.root)
    else {
        return doc;
    };
    let (slot_name, row_root, offset) = (
        doc.sections[slot].name.clone(),
        row.index_of("Main").or(row.root),
        doc.sections.len(),
    );
    for (i, sec) in row.sections.iter().enumerate() {
        let mut c = sec.clone();
        if Some(i) == row_root {
            (c.name, c.parent, c.parent_index) =
                ("DiceRow0".into(), Some(slot_name.clone()), Some(slot));
        } else {
            let p = c
                .parent_index
                .map(|p| offset + p)
                .or_else(|| row_root.map(|r| offset + r))
                .unwrap_or(slot);
            c.parent_index = Some(p);
            c.parent = Some(if Some(p) == row_root.map(|r| offset + r) {
                "DiceRow0".into()
            } else {
                slot_name.clone()
            });
        }
        c.implicit_parent = false;
        doc.sections.push(c);
    }
    doc
}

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
            "dailyguide" | "yunbiao" => Self::DailyGuide,
            "monthlygoals" => Self::MonthlyGoals,
            "dice" | "diceweave" => Self::Dice,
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
            Self::Dice => LEGACY_DICE_FRAME_HASH,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct BountyUiState {
    active_tab: BountyTab,
    active_bounty_id: u32,
    active_roll_id: u32,
    active_roll_item_id: u32,
    daily_sub_tab: u8,
    monthly_sub_tab: u8,
    monthly_page: u8,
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
        let preferred = if self.active_tab == BountyTab::Dice
            && ctx.shell.loader().by_hash(LEGACY_DICE_FRAME_HASH).is_none()
            && ctx.shell.loader().by_hash(LEGACY_DICE_HASH).is_some()
        {
            LEGACY_DICE_HASH
        } else {
            self.active_tab.legacy_hash()
        };
        if let Some(open_hash) = crate::host::open_preferred_world_screen(
            ctx.shell,
            ctx.pak_source,
            ctx.audio,
            preferred,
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
                self.sync_widget_labels(screen, ctx.session);
            }
        }
    }

    fn bind_bounty_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        for (name, script) in [
            ("BtnClose", SCRIPT_BOUNTY_CLOSE),
            ("btnClose", SCRIPT_BOUNTY_CLOSE),
            ("closeBtn", SCRIPT_BOUNTY_CLOSE),
            ("Close", SCRIPT_BOUNTY_CLOSE),
            ("LeaveBtn", SCRIPT_BOUNTY_CLOSE),
            ("Award_btnCanGet", SCRIPT_BOUNTY_WANTED_ACCEPT),
            ("pageUp", SCRIPT_BOUNTY_MONTHLY_PAGE_PREV),
            ("pageDown", SCRIPT_BOUNTY_MONTHLY_PAGE_NEXT),
            ("BtnNeed", SCRIPT_BOUNTY_DICE_ROLL),
            ("BtnGreed", SCRIPT_BOUNTY_DICE_GREED),
        ] {
            if screen.tree.find(name).is_some() {
                set_widget_button(screen, name, Some(script));
            }
        }
        if matches!(screen.hash, LEGACY_DICE_FRAME_HASH | LEGACY_DICE_HASH) {
            set_widget_button(screen, "BtnClose", Some(SCRIPT_BOUNTY_DICE_PASS));
        }
        if screen.hash == LEGACY_DAILY_GUIDE_HASH {
            set_widget_button(
                screen,
                "listData_btnShow",
                Some(&format!("{SCRIPT_BOUNTY_WANTED_SUB_PREFIX}0")),
            );
            set_widget_button(
                screen,
                "listData_btnGoto",
                Some(&format!("{SCRIPT_BOUNTY_WANTED_SUB_PREFIX}2")),
            );
        }
        if screen.hash == LEGACY_MONTHLY_GOALS_HASH {
            for idx in 0..3 {
                let name = format!("WndButton{idx}");
                if screen.tree.find(&name).is_some() {
                    set_widget_button(screen, &name, Some(SCRIPT_BOUNTY_MONTHLY_AWARD));
                    if let Some(id) = screen.tree.find(&name) {
                        if let Some(w) = screen.tree.widget_mut(id) {
                            w.class = WndClass::WndLabeledBtn;
                        }
                    }
                }
            }
        }
        for (name, idx) in [("btnRegistration", 0), ("btnAward", 1), ("btnPage", 2)] {
            if screen.tree.find(name).is_some() {
                set_widget_button(
                    screen,
                    name,
                    Some(&format!("{SCRIPT_BOUNTY_DAILY_TAB_PREFIX}{idx}")),
                );
            }
        }
        for idx in 0..4 {
            let name = format!("WndLabeledBtn{idx}");
            if screen.tree.find(&name).is_some() {
                set_widget_button(
                    screen,
                    &name,
                    Some(&format!("{SCRIPT_BOUNTY_MONTHLY_TAB_PREFIX}{idx}")),
                );
            }
        }
        strip_missing_sprites(screen, |hash| {
            crate::host::sprite_exists_in_pak(pak_source, hash)
        });
    }

    fn sync_widget_labels(&self, screen: &mut OpenScreen, session: &GameSession) {
        let summary = self.status_banner.clone().unwrap_or_else(|| {
            format!(
                "{} | Task: {} | Roll: {} | GTask: {}",
                self.active_tab.label(),
                self.active_bounty_id,
                self.active_roll_id,
                self.gtask_notify_count
            )
        });
        match screen.hash {
            LEGACY_DAILY_GUIDE_HASH => {
                let cond_count = session.activity_interface_conditions().len();
                let title = if cond_count > 0 {
                    format!("{summary} | Conditions: {cond_count}")
                } else {
                    summary
                };
                set_text_prop(screen, "txtTitle", &title);
                set_widget_visible(screen, "RegDialog", self.daily_sub_tab == 0);
                set_widget_visible(screen, "Award", self.daily_sub_tab == 1);
                set_widget_visible(screen, "listData", self.daily_sub_tab != 1);
                set_widget_visible(screen, "Award_btnCant", false);
                set_widget_visible(screen, "Award_btnNotGet", false);
            }
            LEGACY_MONTHLY_GOALS_HASH => {
                let base = format!(
                    "{} [Tab {} / Page {}]",
                    self.active_tab.label(),
                    self.monthly_sub_tab + 1,
                    self.monthly_page + 1
                );
                let goals = session.monthly_goals();
                let head_text = if goals.is_empty() {
                    base
                } else if let Some(e) = self.selected_monthly_goal_entry(session) {
                    format!(
                        "{base} ({} goals: #{} {})",
                        goals.len(),
                        e.task_index,
                        e.title
                    )
                } else {
                    format!("{base} ({} goals)", goals.len())
                };
                set_text_prop(screen, "head", &head_text);
                set_widget_visible(screen, "awardSquare0", !goals.is_empty());
            }
            LEGACY_DICE_FRAME_HASH | LEGACY_DICE_HASH => set_text_prop(
                screen,
                "TimeInfo",
                &format!(
                    "Roll #{} (Item {})",
                    self.active_roll_id, self.active_roll_item_id
                ),
            ),
            _ => {
                set_text_prop(screen, "WndTitle", self.active_tab.label());
                set_text_prop(screen, "TxtStatus", &summary);
            }
        }
    }

    #[cfg(test)]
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

    #[cfg(test)]
    pub(crate) fn build_roll_a_item_payload(action: u8, roll_id: u32, item_id: u32) -> [u8; 9] {
        let mut payload = [0u8; 9];
        payload[0] = action;
        payload[1..5].copy_from_slice(&roll_id.to_le_bytes());
        payload[5..9].copy_from_slice(&item_id.to_le_bytes());
        payload
    }

    /// Emits `C2S 0x6a` WantedBoss handler (`z_unpacked.exe 0x00559360`, sub-opcodes `0x00..=0x05`).
    fn emit_wanted_boss(
        &self,
        session: &mut GameSession,
        sub_cmd: u8,
        param1: u32,
        param2: u32,
        param3: u32,
    ) {
        session.queue_client_packet(ClientPacket::WantedBossHandler(C2sWantedBossHandler {
            sub_cmd,
            reserved: 0,
            param1,
            param2,
            param3,
        }));
    }

    /// Emits `C2S 0x52` RollAItem (`SO2GameSvrD 0x0066a5f4`, Need `1` / Greed `2` / Pass `0`).
    fn emit_roll_a_item(&self, session: &mut GameSession, action: u8, roll_id: u32, item_id: u32) {
        session.queue_client_packet(ClientPacket::RollAItem(C2sRollAItem {
            action,
            roll_id,
            item_id,
        }));
    }

    /// Emits `C2S 0x55/0x09` (`mg_GetTaskAward`, `SO2GameSvrD 0x006647cb`).
    fn emit_monthly_goals_award(&self, session: &mut GameSession, task_index: u32, param2: u32) {
        session.queue_client_packet(ClientPacket::Notify(C2sNotifyEnvelope::Big(
            C2sNotifyBig::monthly_goals_task_award(task_index, param2),
        )));
    }

    fn selected_monthly_goal_entry<'a>(
        &self,
        session: &'a GameSession,
    ) -> Option<&'a jx2_quest::MonthlyGoalEntry> {
        let entries = session.monthly_goals().entries();
        let target_type = i32::from(self.monthly_sub_tab) + 1;
        let idx = usize::from(self.monthly_page);
        entries
            .values()
            .filter(|e| e.task_type == target_type)
            .nth(idx)
            .or_else(|| entries.values().nth(idx))
            .or_else(|| entries.values().next())
    }

    fn selected_monthly_goal_index(&self, session: &GameSession) -> u32 {
        self.selected_monthly_goal_entry(session)
            .map_or(self.active_bounty_id, |e| e.task_index)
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

    /// Updates active dice-roll identifiers from live S2C context.
    pub(crate) fn set_roll_context(&mut self, roll_id: u32, item_id: u32) {
        self.active_roll_id = roll_id;
        self.active_roll_item_id = item_id;
    }

    /// Updates the active bounty/wanted task ID from live S2C context.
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
        let load = |hash: u32| -> Option<LayoutDoc> {
            if ABSENT_KILLER_DICE_HASHES.contains(&hash) {
                return None;
            }
            let raw = jx2_ui::load_layout_from_pak(
                archives.iter().find(|p| p.contains_hash(hash))?,
                hash,
            )
            .ok()?;
            Some(prepare_legacy_parity_doc(&raw, hash))
        };
        if let Some(mut d) = load(LEGACY_DAILY_GUIDE_HASH) {
            normalize_daily_guide_doc(&mut d);
            docs.push(d);
        }
        if let Some(mut m) = load(LEGACY_MONTHLY_GOALS_HASH) {
            if let Some(i) = m.index_of("head") {
                ensure_min_size(&mut m.sections[i], "240", "20");
            }
            docs.push(m);
        }
        let row = load(LEGACY_DICE_HASH).map(|mut r| {
            normalize_dice_row_doc(&mut r);
            r
        });
        if let Some(f) = load(LEGACY_DICE_FRAME_HASH) {
            docs.push(match row.as_ref() {
                Some(r) => compose_dice_frame_doc(&f, r),
                None => f,
            });
        }
        if let Some(r) = row {
            docs.push(r);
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
                self.private_msg_mode = ctx.session.toggle_private_msg_mode();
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
        if let Some(idx_str) = script.strip_prefix(SCRIPT_BOUNTY_DAILY_TAB_PREFIX) {
            if let Ok(idx) = idx_str.trim().parse::<u8>() {
                self.daily_sub_tab = idx;
                if let Some(screen) = ctx
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| Self::is_own_screen_hash(s.hash))
                {
                    self.sync_widget_labels(screen, ctx.session);
                }
                return true;
            }
        }
        if let Some(idx_str) = script.strip_prefix(SCRIPT_BOUNTY_MONTHLY_TAB_PREFIX) {
            if let Ok(idx) = idx_str.trim().parse::<u8>() {
                self.monthly_sub_tab = idx;
                if let Some(screen) = ctx
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| Self::is_own_screen_hash(s.hash))
                {
                    self.sync_widget_labels(screen, ctx.session);
                }
                return true;
            }
        }
        if let Some(sub_str) = script.strip_prefix(SCRIPT_BOUNTY_WANTED_SUB_PREFIX) {
            if let Ok(sub_cmd) = sub_str.trim().parse::<u8>() {
                if sub_cmd <= 0x05 {
                    self.emit_wanted_boss(
                        ctx.session,
                        sub_cmd,
                        self.active_bounty_id,
                        u32::from(self.daily_sub_tab),
                        0,
                    );
                    self.status_banner = Some(format!(
                        "Requested WantedBoss sub 0x{sub_cmd:02x} (0x6a/{sub_cmd:#04x})"
                    ));
                    return true;
                }
            }
        }
        match script.as_str() {
            SCRIPT_BOUNTY_MONTHLY_PAGE_PREV => {
                self.monthly_page = self.monthly_page.saturating_sub(1);
                if let Some(screen) = ctx
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| Self::is_own_screen_hash(s.hash))
                {
                    self.sync_widget_labels(screen, ctx.session);
                }
                true
            }
            SCRIPT_BOUNTY_MONTHLY_PAGE_NEXT => {
                self.monthly_page = self.monthly_page.saturating_add(1);
                if let Some(screen) = ctx
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| Self::is_own_screen_hash(s.hash))
                {
                    self.sync_widget_labels(screen, ctx.session);
                }
                true
            }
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
                    ROLL_ACTION_NEED,
                    self.active_roll_id,
                    self.active_roll_item_id,
                );
                self.status_banner = Some("Rolled dice for item (0x52/1)".to_owned());
                true
            }
            SCRIPT_BOUNTY_DICE_GREED => {
                self.emit_roll_a_item(
                    ctx.session,
                    ROLL_ACTION_GREED,
                    self.active_roll_id,
                    self.active_roll_item_id,
                );
                self.status_banner = Some("Greed-rolled dice for item (0x52/2)".to_owned());
                true
            }
            SCRIPT_BOUNTY_DICE_PASS => {
                self.emit_roll_a_item(
                    ctx.session,
                    ROLL_ACTION_PASS,
                    self.active_roll_id,
                    self.active_roll_item_id,
                );
                self.status_banner = Some("Passed dice roll (0x52/0)".to_owned());
                self.close_screens(ctx.shell);
                true
            }
            SCRIPT_BOUNTY_MONTHLY_AWARD => {
                let task_index = self.selected_monthly_goal_index(ctx.session);
                self.emit_monthly_goals_award(
                    ctx.session,
                    task_index,
                    u32::from(self.monthly_sub_tab),
                );
                self.status_banner = Some(format!(
                    "Claimed monthly goal award #{task_index} (0x55/0x09)"
                ));
                true
            }
            _ => false,
        }
    }

    fn on_parity_s2c(&mut self, event: &ParityS2cEvent, ctx: &mut ParityModuleCtx<'_>) -> bool {
        if let ParityS2cEvent::GTaskNotify(pkt) = event {
            self.gtask_notify_count = self.gtask_notify_count.saturating_add(1);
            self.set_active_bounty_id(u32::from(pkt.param_c));
            // Populate roll context only when `param_d` carries a non-zero item ID.
            if pkt.param_d != 0 {
                self.set_roll_context(u32::from(pkt.param_c), pkt.param_d);
            }
            self.status_banner = Some(format!(
                "GTask notify: task={} state={}",
                pkt.param_c, pkt.param_b
            ));
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| Self::is_own_screen_hash(s.hash))
            {
                self.sync_widget_labels(screen, ctx.session);
            } else {
                self.active_tab = BountyTab::DailyGuide;
                self.open_active_tab(ctx);
            }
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
            self.sync_widget_labels(screen, ctx.session);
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
    use jx2_ui::layout::WndClass;
    use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
    use jx2_ui::{DawnUiShell, DrawList, LayoutLoader, PointI};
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
            .any(|p| matches!(p, ClientPacket::WantedBossHandler(_))));
        assert!(pkts
            .iter()
            .any(|p| matches!(p, ClientPacket::RandomTaskCallBack(_))));
        assert!(pkts.iter().any(|p| matches!(p, ClientPacket::RollAItem(_))));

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
        state.tick(&mut ctx, &metrics);
        assert_eq!(draw_list.stats.quads, 0);
        assert_eq!(draw_list.stats.texts, 0);
        if let Some(screen) = ctx.shell.screens().first() {
            let status = screen
                .tree
                .find("TxtStatus")
                .and_then(|id| screen.tree.widget(id))
                .and_then(|w| w.props.get_text("$Text"))
                .map(|t| t.into_owned())
                .unwrap_or_default();
            assert!(
                status.contains("GTask notify: task=555 state=2"),
                "{status}"
            );
        } else {
            panic!("expected an open bounty screen");
        }
    }

    fn open_bounty_pak_archives() -> Option<Vec<PakArchive>> {
        let data_dir = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data");
        if !data_dir.is_dir() {
            return None;
        }
        let mut archives = Vec::new();
        for name in ["update_c.pak", "ui.pak"] {
            archives.push(PakArchive::open(data_dir.join(name)).ok()?);
        }
        Some(archives)
    }

    fn widget_script_of(screen: &OpenScreen, name: &str) -> Option<String> {
        screen
            .tree
            .find(name)
            .and_then(|id| screen.tree.widget(id))
            .and_then(|w| w.props.get_text("Script"))
            .map(|t| t.into_owned())
    }

    fn widget_text_of(screen: &OpenScreen, name: &str) -> Option<String> {
        screen
            .tree
            .find(name)
            .and_then(|id| screen.tree.widget(id))
            .and_then(|w| w.props.get_text("$Text"))
            .map(|t| t.into_owned())
    }

    #[test]
    fn present_bounty_pak_layouts_bind_real_widgets_without_overlays() {
        let Some(archives) = open_bounty_pak_archives() else {
            return;
        };
        let mut state = BountyUiState::default();
        let mut docs = Vec::new();
        state.load_layouts(&archives, &mut docs);

        for hash in [
            LEGACY_DAILY_GUIDE_HASH,
            LEGACY_MONTHLY_GOALS_HASH,
            LEGACY_DICE_FRAME_HASH,
            LEGACY_DICE_HASH,
        ] {
            assert!(
                docs.iter().any(|d| d.hash == hash),
                "missing PAK doc 0x{hash:08x}"
            );
        }
        for hash in ABSENT_KILLER_DICE_HASHES {
            assert!(
                !docs.iter().any(|d| d.hash == hash),
                "absent hash 0x{hash:08x} loaded"
            );
        }

        let Some(mut session) = test_session() else {
            return;
        };
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let metrics = FixedMetrics { per_char: 7 };
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: None,
            audio: None,
            last_cursor: PointI::default(),
            now_ms: 10,
        };

        // DailyGuide (0xe925_94e2)
        assert!(state.handle_open_target(OpenTarget::Bounty, "dailyguide", &mut ctx));
        let btn_award_script = {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_DAILY_GUIDE_HASH)
                .expect("dailyguide PAK screen open");
            let list_scroll = screen
                .tree
                .find("listData_scrollList")
                .expect("listData_scrollList");
            let list_root = screen.tree.find("listData").expect("listData");
            let list_w = screen
                .tree
                .widget(list_scroll)
                .expect("listData_scrollList widget");
            assert_eq!(list_w.class, WndClass::WndScrollBar);
            assert_eq!(list_w.parent, Some(list_root));

            let reg_img = screen
                .tree
                .find("RegDialog_imgHead")
                .expect("RegDialog_imgHead");
            let reg_root = screen.tree.find("RegDialog").expect("RegDialog");
            assert_eq!(screen.tree.widget(reg_img).unwrap().parent, Some(reg_root));

            let title_id = screen.tree.find("txtTitle").expect("txtTitle");
            assert!(screen.tree.widget(title_id).unwrap().absolute.width > 0);
            assert!(widget_script_of(screen, "btnClose").is_some());
            let btn_award_script = widget_script_of(screen, "btnAward").expect("btnAward script");

            let mut draw_list = DrawList::default();
            state.draw_screen_overlay(
                screen,
                &mut draw_list,
                (800, 600),
                ctx.session,
                PointI::default(),
                &metrics,
            );
            assert_eq!(draw_list.stats.quads, 0);
            assert_eq!(draw_list.stats.texts, 0);
            btn_award_script
        };
        assert!(state.handle_ui_action(&UiAction::RunScript(btn_award_script), &mut ctx));
        {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_DAILY_GUIDE_HASH)
                .expect("dailyguide still open");
            let reg_id = screen.tree.find("RegDialog").unwrap();
            let award_root = screen.tree.find("Award").unwrap();
            assert!(
                screen.tree.widget(reg_id).unwrap().is_hidden(),
                "RegDialog must be hidden"
            );
            assert!(
                !screen.tree.widget(award_root).unwrap().is_hidden(),
                "Award must be visible"
            );
            let award_btn_can_get_id = screen
                .tree
                .find("Award_btnCanGet")
                .expect("Award_btnCanGet");
            let award_btn_can_get = screen.tree.widget(award_btn_can_get_id).unwrap();
            assert_eq!(
                screen
                    .tree
                    .hit_test_interactive(award_btn_can_get.absolute.center()),
                Some(award_btn_can_get_id)
            );
        }

        // MonthlyGoals (0x10cf_3152)
        assert!(state.handle_open_target(OpenTarget::Bounty, "monthlygoals", &mut ctx));
        {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_MONTHLY_GOALS_HASH)
                .expect("monthlygoals PAK screen open");
            assert_eq!(
                widget_script_of(screen, "closeBtn").as_deref(),
                Some(SCRIPT_BOUNTY_CLOSE)
            );
            let head_id = screen.tree.find("head").expect("head");
            let head_w = screen.tree.widget(head_id).unwrap();
            assert!(head_w.absolute.width > 0 && head_w.absolute.height > 0);
            let head_text = widget_text_of(screen, "head").unwrap_or_default();
            assert!(
                head_text.contains("Monthly Goals [Tab 1 / Page 1]"),
                "{head_text}"
            );

            let mut draw_list = DrawList::default();
            state.draw_screen_overlay(
                screen,
                &mut draw_list,
                (800, 600),
                ctx.session,
                PointI::default(),
                &metrics,
            );
            assert_eq!(draw_list.stats.quads, 0);
            assert_eq!(draw_list.stats.texts, 0);
        }

        // Dice frame composed with row (0x3d74_8f3b)
        state.set_roll_context(77, 909);
        assert!(state.handle_open_target(OpenTarget::Bounty, "dice", &mut ctx));
        {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_DICE_FRAME_HASH)
                .expect("dice PAK screen open");
            assert!(widget_script_of(screen, "BtnNeed").is_some());
            assert!(widget_script_of(screen, "BtnGreed").is_some());
            assert!(widget_script_of(screen, "BtnClose").is_some());
            let time_id = screen.tree.find("TimeInfo").expect("TimeInfo");
            assert_eq!(
                screen.tree.widget(time_id).unwrap().class,
                WndClass::WndText
            );
            let time_text = widget_text_of(screen, "TimeInfo").unwrap_or_default();
            assert!(time_text.contains("Roll #77 (Item 909)"), "{time_text}");

            let mut draw_list = DrawList::default();
            state.draw_screen_overlay(
                screen,
                &mut draw_list,
                (800, 600),
                ctx.session,
                PointI::default(),
                &metrics,
            );
            assert_eq!(draw_list.stats.quads, 0);
            assert_eq!(draw_list.stats.texts, 0);
        }
    }

    #[test]
    fn diceweave_wanted_boss_subs_roll_actions_and_monthly_goals_award() {
        let client_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
        if !client_path.is_dir() {
            return;
        }
        let data_dir = client_path.join("data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = data_dir.join(pak_name);
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);
        let mut archives = Vec::new();
        for pak_name in ["update_c.pak", "ui.pak"] {
            archives.push(PakArchive::open(data_dir.join(pak_name)).expect("open update_c/ui pak"));
        }

        let mut session =
            GameSession::new(WorldSimulation::new(vfs.clone()).expect("WorldSimulation::new"));
        session
            .attach_quest_catalog_from_vfs(vfs.as_ref())
            .expect("attach_quest_catalog_from_vfs");
        assert_eq!(session.monthly_goals().len(), 120);
        assert_eq!(session.activity_interface_conditions().len(), 537);

        let mut state = BountyUiState::default();
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        state.load_layouts(&archives, &mut docs);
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

        assert!(state.handle_open_target(OpenTarget::Bounty, "DiceWeave", &mut ctx));
        assert_eq!(state.active_tab(), BountyTab::Dice);
        {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_DICE_FRAME_HASH)
                .expect("LEGACY_DICE_FRAME_HASH open");
            assert_eq!(
                widget_script_of(screen, "BtnClose").as_deref(),
                Some(SCRIPT_BOUNTY_DICE_PASS)
            );
            assert_eq!(
                widget_script_of(screen, "BtnNeed").as_deref(),
                Some(SCRIPT_BOUNTY_DICE_ROLL)
            );
            assert_eq!(
                widget_script_of(screen, "BtnGreed").as_deref(),
                Some(SCRIPT_BOUNTY_DICE_GREED)
            );
        }

        assert!(state.on_parity_s2c(
            &ParityS2cEvent::GTaskNotify(S2cGTaskNotify {
                param_a: 1,
                param_b: 3,
                param_c: 404,
                param_d: 909,
            }),
            &mut ctx
        ));
        {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_DICE_FRAME_HASH)
                .expect("dice screen still open after GTaskNotify");
            let time_text = widget_text_of(screen, "TimeInfo").unwrap_or_default();
            assert!(time_text.contains("Roll #404 (Item 909)"), "{time_text}");
        }

        ctx.session.drain_outbound_packets();
        for sub in 0..=5u8 {
            assert!(state.handle_ui_action(
                &UiAction::RunScript(format!("{SCRIPT_BOUNTY_WANTED_SUB_PREFIX}{sub}")),
                &mut ctx
            ));
        }
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_BOUNTY_DICE_ROLL.to_owned()),
            &mut ctx
        ));
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_BOUNTY_DICE_GREED.to_owned()),
            &mut ctx
        ));
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_BOUNTY_DICE_PASS.to_owned()),
            &mut ctx
        ));
        let pkts = ctx.session.drain_outbound_packets();
        let wanted: Vec<_> = pkts
            .iter()
            .filter_map(|p| match p {
                ClientPacket::WantedBossHandler(w) => Some(w),
                _ => None,
            })
            .collect();
        assert_eq!(wanted.len(), 6);
        for (sub, w) in (0..=5u8).zip(wanted.iter()) {
            assert_eq!(w.sub_cmd, sub);
            assert_eq!(w.param1, 404);
        }
        let rolls: Vec<_> = pkts
            .iter()
            .filter_map(|p| match p {
                ClientPacket::RollAItem(r) => Some(r),
                _ => None,
            })
            .collect();
        assert_eq!(rolls.len(), 3);
        for (action, r) in [1u8, 2, 0].into_iter().zip(rolls.iter()) {
            assert_eq!(r.action, action);
            assert_eq!(r.roll_id, 404);
            assert_eq!(r.item_id, 909);
        }
        assert_eq!(pkts.len(), 9);
        assert!(pkts.iter().all(|p| matches!(
            p,
            ClientPacket::WantedBossHandler(_) | ClientPacket::RollAItem(_)
        )));

        assert!(state.handle_open_target(OpenTarget::Bounty, "monthlygoals", &mut ctx));
        {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_MONTHLY_GOALS_HASH)
                .expect("LEGACY_MONTHLY_GOALS_HASH open");
            let head_text = widget_text_of(screen, "head").unwrap_or_default();
            assert!(
                head_text.contains("Monthly Goals [Tab 1 / Page 1]")
                    && head_text.contains("(120 goals:"),
                "{head_text}"
            );
            let award_id = screen.tree.find("awardSquare0").expect("awardSquare0");
            assert!(screen.tree.is_visible(award_id));
            assert_eq!(
                widget_script_of(screen, "WndButton0").as_deref(),
                Some(SCRIPT_BOUNTY_MONTHLY_AWARD)
            );
            let btn0_id = screen.tree.find("WndButton0").expect("WndButton0");
            assert_eq!(
                screen.tree.widget(btn0_id).unwrap().class,
                WndClass::WndLabeledBtn
            );
        }
        let expected_task_index = state.selected_monthly_goal_index(ctx.session);
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_BOUNTY_MONTHLY_AWARD.to_owned()),
            &mut ctx
        ));
        let pkts = ctx.session.drain_outbound_packets();
        assert!(pkts.iter().any(|p| matches!(
            p,
            ClientPacket::Notify(C2sNotifyEnvelope::Big(b))
                if b.sub_opcode == C2sNotifyBig::SUB_MONTHLY_GOALS_TASK_AWARD
                    && b.param1 == state.selected_monthly_goal_index(ctx.session)
                    && b.param1 == expected_task_index
        )));

        assert!(state.handle_open_target(OpenTarget::Bounty, "dailyguide", &mut ctx));
        {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_DAILY_GUIDE_HASH)
                .expect("LEGACY_DAILY_GUIDE_HASH open");
            let title = widget_text_of(screen, "txtTitle").unwrap_or_default();
            assert!(title.contains("Conditions: 537"), "{title}");
            assert_eq!(
                widget_script_of(screen, "listData_btnShow").as_deref(),
                Some("__jx2_bounty_wanted_sub:0")
            );
            assert_eq!(
                widget_script_of(screen, "listData_btnGoto").as_deref(),
                Some("__jx2_bounty_wanted_sub:2")
            );
        }
    }

    #[test]
    fn absent_killer_dice_hashes_skip_pak_and_use_minimal_fallback() {
        let Some(archives) = open_bounty_pak_archives() else {
            return;
        };
        let mut state = BountyUiState::default();
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        state.load_layouts(&archives, &mut docs);
        for hash in ABSENT_KILLER_DICE_HASHES {
            assert!(!docs.iter().any(|d| d.hash == hash));
        }

        let Some(mut session) = test_session() else {
            return;
        };
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let metrics = FixedMetrics { per_char: 7 };
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: None,
            audio: None,
            last_cursor: PointI::default(),
            now_ms: 10,
        };

        assert!(state.handle_open_target(OpenTarget::Bounty, "", &mut ctx));
        let screen = ctx
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == BOUNTY_PANEL_HASH)
            .expect("fallback BOUNTY_PANEL_HASH open");
        assert!(screen.tree.find("BtnClose").is_some());
        assert!(screen.tree.find("WndTitle").is_some());
        assert!(screen.tree.find("TxtStatus").is_some());
        assert!(screen.tree.find("BtnKillerAll").is_none());
        assert!(screen.tree.find("BtnQueryWanted").is_none());
        assert!(screen.tree.find("BtnRoll").is_none());

        let mut draw_list = DrawList::default();
        state.draw_screen_overlay(
            screen,
            &mut draw_list,
            (800, 600),
            ctx.session,
            PointI::default(),
            &metrics,
        );
        assert_eq!(draw_list.stats.quads, 0);
        assert_eq!(draw_list.stats.texts, 0);
    }
}
