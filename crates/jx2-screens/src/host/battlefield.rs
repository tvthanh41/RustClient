//! Song-Jin battlefield scoreboard, PvP, and TopScore UI state (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;

use jx2_app::{GameSession, GameSessionParityExt, ParityS2cEvent};
use jx2_combat::CastTarget;
use jx2_protocol::{
    C2sNotify, C2sNotifyEnvelope, C2sNpcCommandSync, ClientPacket, NpcCommandKind, S2cOpenUiSync,
};
use jx2_script::{MouseBindingKind, ScriptHostCommand};
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    list_spec, parse_layout, DrawList, LayoutDoc, ListModel, OpenScreen, PointI, RawValue,
    UiAction, WidgetDef, WidgetFlags, WndClass,
};
use jx2_vfs::PakArchive;
use jx2_world::{
    dir64_cos_q10, dir64_sin_q10, NpcCommand, RelationContext, RelationOutcome, RelationRaw,
};

use super::ui_helpers::set_text_prop;
use crate::host::ui_helpers::prepare_legacy_parity_doc;
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::{set_widget_button, strip_missing_sprites};
use crate::script_bridge::OpenTarget;

pub const LEGACY_BATTLE_INFO_FRAME_HASH: u32 = 0x9e10_4c32; // \ui\第三版\主界面-战场-公用底图.ini
pub const LEGACY_BATTLE_RANK_INFO_HASH: u32 = 0xb549_79da; // \ui\第三版\战场排名.ini
pub const LEGACY_BATTLE_PLAYER_INFO_HASH: u32 = 0xfa9f_9d33; // \ui\第三版\战场个人信息.ini
pub const LEGACY_TOP_SCORE_HASH: u32 = 0x7866_f90c; // \ui\第三版\topscore.ini
pub const LEGACY_PVP_HASH: u32 = 0x4740_1c31; // \ui\第三版\pvp.ini

pub(crate) const BATTLEFIELD_PANEL_HASH: u32 = 0x4A58_3720;

const SCRIPT_BATTLE_CLOSE: &str = "__jx2_battle_close()";
const SCRIPT_BATTLE_TAB_PREFIX: &str = "__jx2_battle_tab:";
const SCRIPT_BATTLE_REFRESH: &str = "__jx2_battle_refresh()";
const SCRIPT_BATTLE_TOGGLE_PK: &str = "__jx2_battle_toggle_pk()";

const BATTLEFIELD_PANEL_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=140\nTop=48\nWidth=520\nHeight=420\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=260\nHeight=22\nFont=14\nColor=255,232,160\n$Text=BATTLEFIELD & TOP SCORE\n";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum BattlefieldTab {
    #[default]
    Info,
    Rank,
    Player,
    TopScore,
    Pvp,
}

impl BattlefieldTab {
    fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::Rank,
            2 => Self::Player,
            3 => Self::TopScore,
            4 => Self::Pvp,
            _ => Self::Info,
        }
    }

    fn from_raw_target(raw: &str) -> Self {
        let lower = raw.trim().to_ascii_lowercase();
        match lower.as_str() {
            "topscore" => Self::TopScore,
            "pvp" => Self::Pvp,
            "wlzb" | "chess" => Self::Rank,
            _ => Self::Info,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Info => "Battlefield Info",
            Self::Rank => "Battlefield Rank",
            Self::Player => "Player Battle Stats",
            Self::TopScore => "Top Score",
            Self::Pvp => "PvP Status",
        }
    }

    fn legacy_hash(self) -> u32 {
        match self {
            Self::Info => LEGACY_BATTLE_INFO_FRAME_HASH,
            Self::Rank => LEGACY_BATTLE_RANK_INFO_HASH,
            Self::Player => LEGACY_BATTLE_PLAYER_INFO_HASH,
            Self::TopScore => LEGACY_TOP_SCORE_HASH,
            Self::Pvp => LEGACY_PVP_HASH,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BattleRankRow {
    pub rank: u16,
    pub name: String,
    pub faction: String,
    pub kills: u32,
    pub score: u32,
}

#[derive(Debug, Default)]
pub(crate) struct BattlefieldUiState {
    active_tab: BattlefieldTab,
    faction_id: u8,
    battle_state: u8,
    battle_npc_id: u32,
    our_camp_score: u32,
    enemy_camp_score: u32,
    player_score: i32,
    player_kills: u32,
    pk_mode: u8,
    ranks: Vec<BattleRankRow>,
    status_banner: Option<String>,
    // Client-local state for script commands handled here.
    last_move_dir64: Option<u8>,
    last_turn_dir64: Option<u8>,
    active_mouse_binding: Option<MouseBindingKind>,
    pub(crate) last_mouse_action_outcome: Option<&'static str>,
    // TODO(FEAT-15-38-04): replace local bool with server-acked state once U-1 wire opcodes exist.
    weapon_effect_active: bool,
}

fn is_entity_hostile(session: &GameSession, target_key: jx2_world::EntityKey) -> bool {
    let relation_ctx = RelationContext {
        viewer_peace: Some(false),
        target_peace: Some(false),
        team_shortcut: None,
    };
    matches!(
        session.sim.world.evaluate_relation(
            session.sim.world.local_player,
            Some(target_key),
            &relation_ctx
        ),
        RelationOutcome::Raw(RelationRaw(0x8))
    )
}

impl BattlefieldUiState {
    pub(crate) fn is_battlefield_active(&self) -> bool {
        self.battle_state != 0
    }

    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(
            hash,
            LEGACY_BATTLE_INFO_FRAME_HASH
                | LEGACY_BATTLE_RANK_INFO_HASH
                | LEGACY_BATTLE_PLAYER_INFO_HASH
                | LEGACY_TOP_SCORE_HASH
                | LEGACY_PVP_HASH
                | BATTLEFIELD_PANEL_HASH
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
            BATTLEFIELD_PANEL_HASH,
            false,
        ) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == open_hash)
            {
                self.bind_battlefield_widgets(screen, ctx.pak_source);
                self.sync_widget_labels(screen);
            }
        }
    }

    fn bind_battlefield_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        for close_name in ["BtnClose", "CloseBtn"] {
            if screen.tree.find(close_name).is_some() {
                set_widget_button(screen, close_name, Some(SCRIPT_BATTLE_CLOSE));
            }
        }
        for (name, tab_idx) in [
            ("BtnInfoPad_0", 0),
            ("BtnInfoPad_1", 1),
            ("BtnInfoPad_2", 2),
        ] {
            if screen.tree.find(name).is_some() {
                set_widget_button(
                    screen,
                    name,
                    Some(&format!("{SCRIPT_BATTLE_TAB_PREFIX}{tab_idx}")),
                );
            }
        }
        if screen.tree.find("BtnInfoCamp").is_some() {
            set_widget_button(screen, "BtnInfoCamp", Some(SCRIPT_BATTLE_REFRESH));
        }
        if screen.tree.find("BtnFyjh").is_some() {
            set_widget_button(screen, "BtnFyjh", Some(SCRIPT_BATTLE_TOGGLE_PK));
        }
        for list_name in ["Pad/RankList", "TopScore_MsgListBox"] {
            if let Some(w) = screen
                .tree
                .find(list_name)
                .and_then(|id| screen.tree.widget_mut(id))
            {
                w.class = WndClass::WndList;
                w.flags.insert(WidgetFlags::INTERACTIVE);
                w.flags.remove(WidgetFlags::DUMMY);
            }
        }
        strip_missing_sprites(screen, |hash| {
            crate::host::sprite_exists_in_pak(pak_source, hash)
        });
    }

    fn sync_widget_labels(&self, screen: &mut OpenScreen) {
        set_text_prop(screen, "WndTitle", self.active_tab.label());
        set_text_prop(
            screen,
            "WndSubTitle",
            &format!(
                "Faction: {} | State: {} (NPC: {}) | Camp: {}-{}",
                self.faction_id,
                self.battle_state,
                self.battle_npc_id,
                self.our_camp_score,
                self.enemy_camp_score
            ),
        );
        let active_pad = match self.active_tab {
            BattlefieldTab::Info => Some(0),
            BattlefieldTab::Rank => Some(1),
            BattlefieldTab::Player => Some(2),
            _ => None,
        };
        for (idx, name) in ["BtnInfoPad_0", "BtnInfoPad_1", "BtnInfoPad_2"]
            .iter()
            .enumerate()
        {
            if let Some(id) = screen.tree.find(name) {
                screen.set_button_checked(id, active_pad == Some(idx));
            }
        }
        let rows: Vec<String> = self
            .ranks
            .iter()
            .map(|r| {
                format!(
                    "#{} {} [{}] K:{} S:{}",
                    r.rank, r.name, r.faction, r.kills, r.score
                )
            })
            .collect();
        for list_name in ["Pad/RankList", "TopScore_MsgListBox"] {
            if let Some(id) = screen.tree.find(list_name) {
                if let Some((spec, h)) = screen
                    .tree
                    .widget(id)
                    .and_then(|w| list_spec(w).map(|s| (s, w.local.height.max(1))))
                {
                    screen.set_list_model(id, ListModel::new(spec, rows.clone(), h));
                }
            }
        }
        set_text_prop(
            screen,
            "Title_MsgListBox",
            &format!(
                "Camp {} vs {} | Score {} | Kills {}",
                self.our_camp_score, self.enemy_camp_score, self.player_score, self.player_kills
            ),
        );
        set_text_prop(
            screen,
            "Msg_MsgListBox",
            self.status_banner.as_deref().unwrap_or(""),
        );
        set_text_prop(screen, "Pad/TaskValue_1", &self.player_score.to_string());
        set_text_prop(screen, "Pad/TaskValue_2", &self.player_kills.to_string());
        set_text_prop(screen, "Pad/TaskValue_3", &self.our_camp_score.to_string());
        set_text_prop(
            screen,
            "Pad/TaskValue_4",
            &self.enemy_camp_score.to_string(),
        );
        set_text_prop(
            screen,
            "txtGuide",
            &format!(
                "PK: {} | Faction: {} | Score: {}",
                self.pk_mode, self.faction_id, self.player_score
            ),
        );
    }

    fn execute_move_to(&mut self, dir64: u8, mode: i32, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let d = dir64 & 63;
        let Some(local_key) = ctx.session.sim.world.local_player else {
            self.last_move_dir64 = Some(d);
            return true;
        };
        let Some(ent) = ctx.session.sim.world.get(local_key) else {
            self.last_move_dir64 = Some(d);
            return true;
        };
        if ent.doing.blocks_client_move() || ent.immobilize_root || (ent.attr_c2 & 1) != 0 {
            return true;
        }
        self.last_move_dir64 = Some(d);
        let cur = ent.mps_pos();
        let step_mps = if mode == 0 { 128 } else { 64 };
        let dx = (dir64_cos_q10(d) * step_mps) >> 10;
        let dy = (dir64_sin_q10(d) * step_mps) >> 10;
        let target_x = cur.x.saturating_add(dx);
        let target_y = cur.y.saturating_add(dy);
        let run_mode = ent.run_mode;
        let cmd = if run_mode {
            NpcCommand::Run {
                target_mps_x: target_x,
                target_mps_y: target_y,
            }
        } else {
            NpcCommand::Walk {
                target_mps_x: target_x,
                target_mps_y: target_y,
            }
        };
        let _ = ctx.session.sim.world.send_command(local_key, cmd);
        let subworld_id = (ctx.session.sim.world.subworld.subworld_id & 0xFFFF) as i32;
        ctx.session
            .queue_client_packet(ClientPacket::NpcCommandSync(C2sNpcCommandSync::new(
                NpcCommandKind::MoveTo,
                target_x,
                target_y,
                subworld_id,
                0,
                0,
            )));
        true
    }

    fn execute_turn_to(&mut self, dir64: u8, ctx: &mut ParityModuleCtx<'_>) -> bool {
        if let Some(local_key) = ctx.session.sim.world.local_player {
            if let Some(ent) = ctx.session.sim.world.get_mut(local_key) {
                // Legacy TurnTo(0)/TurnTo(1) steps CCW/CW (`z_unpacked.exe 0x00642b20`).
                let next_dir = match dir64 {
                    0 => ent.dir.wrapping_sub(2) & 63,
                    1 => ent.dir.wrapping_add(2) & 63,
                    other => other & 63,
                };
                ent.dir = next_dir;
                self.last_turn_dir64 = Some(next_dir);
                return true;
            }
        }
        self.last_turn_dir64 = Some(dir64 & 63);
        true
    }

    fn execute_mouse_action(
        &mut self,
        kind: MouseBindingKind,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        self.active_mouse_binding = Some(kind);
        let selected = ctx
            .session
            .sim
            .world
            .selected_entity()
            .and_then(|key| ctx.session.sim.world.get(key));
        let left_skill = || {
            ctx.session
                .selected_left_skill()
                .map(|(id, _)| id)
                .unwrap_or_else(|| ctx.session.default_normal_attack_skill())
        };
        let outcome = match kind {
            MouseBindingKind::Action => {
                if let Some(e) = selected {
                    let hostile = is_entity_hostile(ctx.session, e.key);
                    if hostile {
                        let skill_id = left_skill();
                        let _ = ctx
                            .session
                            .request_cast(skill_id, CastTarget::Entity(e.dw_id));
                        "action_attack"
                    } else {
                        let _ = ctx.session.request_talk_to_npc(e.dw_id);
                        "action_interact"
                    }
                } else {
                    "action_empty"
                }
            }
            MouseBindingKind::Force0 => {
                if let Some(e) = selected {
                    let skill_id = left_skill();
                    let _ = ctx
                        .session
                        .request_cast(skill_id, CastTarget::Entity(e.dw_id));
                    "force0"
                } else {
                    "force0_empty"
                }
            }
            MouseBindingKind::Force1 => {
                if let Some(e) = selected {
                    if let Some((skill_id, _)) = ctx.session.selected_right_skill() {
                        let _ = ctx
                            .session
                            .request_cast(skill_id, CastTarget::Entity(e.dw_id));
                    }
                    "force1"
                } else {
                    "force1_empty"
                }
            }
            MouseBindingKind::MoveTo => {
                let dir = ctx
                    .session
                    .sim
                    .world
                    .local_player
                    .and_then(|key| ctx.session.sim.world.get(key))
                    .map_or(0, |ent| ent.dir);
                self.execute_move_to(dir, 0, ctx);
                "move_to"
            }
            MouseBindingKind::Menu => {
                if selected.is_some() {
                    "menu_target"
                } else {
                    "menu_empty"
                }
            }
            MouseBindingKind::EmoteMenu => "emote_menu",
            MouseBindingKind::Say => {
                if let Some(name) = selected.map(|e| e.name.as_str()).filter(|n| !n.is_empty()) {
                    crate::host::prefill_chat_input(
                        ctx.shell,
                        ctx.pak_source,
                        ctx.now_ms,
                        &format!("/{name} "),
                    );
                    "say_whisper"
                } else {
                    "say_empty"
                }
            }
        };
        self.last_mouse_action_outcome = Some(outcome);
        true
    }

    #[cfg(test)]
    pub(crate) fn active_tab(&self) -> BattlefieldTab {
        self.active_tab
    }

    #[cfg(test)]
    pub(crate) fn weapon_effect_active(&self) -> bool {
        self.weapon_effect_active
    }

    #[cfg(test)]
    pub(crate) fn last_move_dir64(&self) -> Option<u8> {
        self.last_move_dir64
    }

    #[cfg(test)]
    pub(crate) fn last_turn_dir64(&self) -> Option<u8> {
        self.last_turn_dir64
    }

    #[cfg(test)]
    pub(crate) fn active_mouse_binding(&self) -> Option<MouseBindingKind> {
        self.active_mouse_binding
    }
}

fn load_pak_doc(archives: &[PakArchive], hash: u32) -> Option<LayoutDoc> {
    let archive = archives.iter().find(|pak| pak.contains_hash(hash))?;
    jx2_ui::load_layout_from_pak(archive, hash).ok()
}

fn set_sec_class(sec: &mut WidgetDef, class: WndClass, tag: &str) {
    sec.class = class;
    sec.explicit.insert("._WndType", RawValue::text(tag));
}

fn normalize_battlefield_doc(doc: &mut LayoutDoc, hash: u32) {
    for sec in &mut doc.sections {
        let name = sec.name.to_ascii_lowercase();
        match hash {
            LEGACY_BATTLE_RANK_INFO_HASH => match name.as_str() {
                "ranklist" => set_sec_class(sec, WndClass::WndList, "WndList"),
                "rankscroll" | "indexscroll" => {
                    set_sec_class(sec, WndClass::WndScrollBar, "WndScrollBar")
                }
                "btnscrollup" | "btnscrolldown" => {
                    set_sec_class(sec, WndClass::WndButton, "WndButton")
                }
                _ if !sec.type_declared
                    && sec.class == WndClass::WndWindow
                    && sec.props().get_text("$Text").is_some() =>
                {
                    set_sec_class(sec, WndClass::WndText, "WndText")
                }
                _ => {}
            },
            LEGACY_TOP_SCORE_HASH => match name.as_str() {
                "mainhead" => set_sec_class(sec, WndClass::WndImage, "WndImage"),
                "closebtn" | "btnhelp" => set_sec_class(sec, WndClass::WndButton, "WndButton"),
                "topscore_msglistbox" => set_sec_class(sec, WndClass::WndList, "WndList"),
                "wndtitle" | "title_msglistbox" | "msg_msglistbox" => {
                    set_sec_class(sec, WndClass::WndText, "WndText")
                }
                _ => {}
            },
            LEGACY_PVP_HASH if !sec.type_declared && sec.class == WndClass::WndWindow => {
                if name == "imggb" {
                    set_sec_class(sec, WndClass::WndImage, "WndImage");
                } else if sec.props().get_text("$Label").is_some() {
                    set_sec_class(sec, WndClass::WndLabeledBtn, "WndLabeledBtn");
                } else if sec.props().get_text("$Text").is_some() {
                    set_sec_class(sec, WndClass::WndText, "WndText");
                }
            }
            _ => {}
        }
    }
}

fn mount_battlefield_pad(frame: &LayoutDoc, pad: &LayoutDoc, hash: u32) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(frame, hash);
    let frame_root = doc.index_of("MainHead").or(doc.root).unwrap_or(0);
    let (offset, pad_main) = (doc.sections.len(), pad.index_of("Main").or(pad.root));
    for (i, sec) in pad.sections.iter().enumerate() {
        let mut cloned = sec.clone();
        cloned.name = format!("Pad/{}", sec.name).into();
        cloned.parent_index = if Some(i) == pad_main {
            Some(frame_root)
        } else {
            cloned
                .parent_index
                .or(pad_main)
                .map(|p| offset + p)
                .or(Some(frame_root))
        };
        cloned.implicit_parent = false;
        doc.sections.push(cloned);
    }
    doc.root = Some(frame_root);
    doc
}

impl ParityScreenModule for BattlefieldUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(BATTLEFIELD_PANEL_INI, BATTLEFIELD_PANEL_HASH));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        let frame_doc = load_pak_doc(archives, LEGACY_BATTLE_INFO_FRAME_HASH);
        if let Some(ref frame) = frame_doc {
            docs.push(prepare_legacy_parity_doc(
                frame,
                LEGACY_BATTLE_INFO_FRAME_HASH,
            ));
        }
        for pad_hash in [LEGACY_BATTLE_RANK_INFO_HASH, LEGACY_BATTLE_PLAYER_INFO_HASH] {
            if let Some(mut pad) = load_pak_doc(archives, pad_hash) {
                normalize_battlefield_doc(&mut pad, pad_hash);
                let mounted = frame_doc.as_ref().map_or_else(
                    || prepare_legacy_parity_doc(&pad, pad_hash),
                    |f| mount_battlefield_pad(f, &pad, pad_hash),
                );
                docs.push(mounted);
            }
        }
        for hash in [LEGACY_TOP_SCORE_HASH, LEGACY_PVP_HASH] {
            if let Some(raw) = load_pak_doc(archives, hash) {
                let mut doc = prepare_legacy_parity_doc(&raw, hash);
                normalize_battlefield_doc(&mut doc, hash);
                docs.push(doc);
            }
        }
    }

    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        if Self::is_own_screen_hash(screen.hash) {
            self.bind_battlefield_widgets(screen, pak_source);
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
        if target != OpenTarget::Battlefield {
            return false;
        }
        let requested_tab = BattlefieldTab::from_raw_target(raw_target);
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
            ScriptHostCommand::MoveTo { dir64, mode } => self.execute_move_to(*dir64, *mode, ctx),
            ScriptHostCommand::TurnTo(dir64) => self.execute_turn_to(*dir64, ctx),
            ScriptHostCommand::MouseAction(kind) => self.execute_mouse_action(*kind, ctx),
            ScriptHostCommand::WeaponEffectActive => {
                // TODO(FEAT-15-38-04): blocked on U-1 (OperationRequest 0x37/0x39/0x3a wire opcodes & S2C ack); 3D glow owned by R-15A.
                self.weapon_effect_active = !self.weapon_effect_active;
                true
            }
            _ => false,
        }
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let UiAction::RunScript(script) = action else {
            return false;
        };
        if let Some(idx_str) = script.strip_prefix(SCRIPT_BATTLE_TAB_PREFIX) {
            if let Ok(idx) = idx_str.trim().parse::<usize>() {
                self.active_tab = BattlefieldTab::from_index(idx);
                self.open_active_tab(ctx);
                return true;
            }
        }
        match script.as_str() {
            SCRIPT_BATTLE_CLOSE => {
                self.close_screens(ctx.shell);
                true
            }
            SCRIPT_BATTLE_REFRESH => {
                ctx.session
                    .send_notify_envelope(C2sNotifyEnvelope::Standard(
                        C2sNotify::battlefield_score_refresh(),
                    ));
                self.status_banner = Some("Requested battlefield score refresh".to_owned());
                true
            }
            SCRIPT_BATTLE_TOGGLE_PK => {
                // Route through jx2_world::build_pk_mode_packet and read authoritative LocalPkState when bound.
                // See docs/evidence/combat-modifiers-chaining-pk-and-proc-lua-parity.md.
                let cur = ctx
                    .session
                    .sim
                    .world
                    .local_pk_state()
                    .normal_pk_mode()
                    .unwrap_or(self.pk_mode);
                self.pk_mode = (cur + 1) % 3;
                ctx.session
                    .send_pk_command(jx2_world::build_pk_mode_packet(self.pk_mode, 0));
                self.status_banner = Some(format!("PK mode switched to {}", self.pk_mode));
                true
            }
            _ => false,
        }
    }

    fn on_open_ui(&mut self, event: S2cOpenUiSync, ctx: &mut ParityModuleCtx<'_>) -> bool {
        // Authoritative OpenUiSync 0x06 (`CDC 0x7a`, `主界面-战场-公用底图.ini`); see docs/evidence/server-driven-ui-and-s2c-multiplexers.md §3.
        if event.ui_id == S2cOpenUiSync::UI_ID_BATTLEFIELD {
            self.active_tab = BattlefieldTab::Info;
            self.open_active_tab(ctx);
            return true;
        }
        false
    }

    fn on_parity_s2c(&mut self, event: &ParityS2cEvent, _ctx: &mut ParityModuleCtx<'_>) -> bool {
        match event {
            ParityS2cEvent::NpcBattleStateSync(pkt) => {
                self.battle_npc_id = pkt.npc_id;
                self.battle_state = pkt.state;
                self.status_banner =
                    Some(format!("Battle state={} (npc={})", pkt.state, pkt.npc_id));
                true
            }
            ParityS2cEvent::PlayerFactionSync(pkt) => {
                self.faction_id = pkt.faction;
                true
            }
            ParityS2cEvent::AttributeSetSync(pkt) if pkt.attr_id == 0x62 => {
                self.player_score = pkt.value;
                true
            }
            ParityS2cEvent::SubsystemDataSync(pkt) if pkt.subsystem_id == 0x05 => {
                if pkt.tail.len() >= 8 {
                    self.our_camp_score =
                        u32::from_le_bytes([pkt.tail[0], pkt.tail[1], pkt.tail[2], pkt.tail[3]]);
                    self.enemy_camp_score =
                        u32::from_le_bytes([pkt.tail[4], pkt.tail[5], pkt.tail[6], pkt.tail[7]]);
                    if pkt.tail.len() >= 12 {
                        self.player_kills = u32::from_le_bytes([
                            pkt.tail[8],
                            pkt.tail[9],
                            pkt.tail[10],
                            pkt.tail[11],
                        ]);
                    }
                } else {
                    self.our_camp_score = u32::from(pkt.entry_count);
                }
                if !pkt.entries.is_empty() {
                    self.ranks = pkt
                        .entries
                        .iter()
                        .enumerate()
                        .map(|(idx, entry)| {
                            let name_end = entry[0..32].iter().position(|&b| b == 0).unwrap_or(32);
                            let faction_end =
                                entry[32..48].iter().position(|&b| b == 0).unwrap_or(16);
                            BattleRankRow {
                                rank: (idx + 1) as u16,
                                name: String::from_utf8_lossy(&entry[0..name_end]).into_owned(),
                                faction: String::from_utf8_lossy(&entry[32..32 + faction_end])
                                    .into_owned(),
                                kills: u32::from_le_bytes([
                                    entry[48], entry[49], entry[50], entry[51],
                                ]),
                                score: u32::from_le_bytes([
                                    entry[52], entry[53], entry[54], entry[55],
                                ]),
                            }
                        })
                        .collect();
                }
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
        _s: &OpenScreen,
        _p: &mut DrawList,
        _v: (i32, i32),
        _g: &GameSession,
        _c: PointI,
        _m: &dyn TextMetrics,
    ) {
        // Rendered purely via native DawnUI PAK widgets; no synthetic overlay painting.
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_protocol::{
        C2sPkCommand, ProtocolDispatcher, S2cAttributeSetSync, S2cNpcBattleStateSync,
        S2cPlayerFactionSync, S2cPlayerPkSync, S2cSyncWorld, ServerPacket,
    };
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
    fn target_tab_mapping_and_layout_parsing_work() {
        assert_eq!(
            BattlefieldTab::from_raw_target("topscore"),
            BattlefieldTab::TopScore
        );
        assert_eq!(BattlefieldTab::from_raw_target("pvp"), BattlefieldTab::Pvp);
        assert_eq!(
            BattlefieldTab::from_raw_target("wlzb"),
            BattlefieldTab::Rank
        );
        assert_eq!(
            BattlefieldTab::from_raw_target("battlefield"),
            BattlefieldTab::Info
        );

        let mut docs = Vec::new();
        BattlefieldUiState::default().default_layouts(&mut docs);
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].hash, BATTLEFIELD_PANEL_HASH);
        for btn in [
            "BtnClose",
            "BtnInfo",
            "BtnRank",
            "BtnPlayer",
            "BtnTopScore",
            "BtnPvp",
            "BtnRefresh",
            "BtnTogglePk",
        ] {
            assert!(
                !docs[0].sections.iter().any(|s| s.name.as_ref() == btn),
                "synthetic button {btn} must not exist in fallback layout"
            );
        }
    }

    #[test]
    fn battlefield_screen_actions_s2c_and_script_commands_work() {
        let Some(mut session) = test_session() else {
            return;
        };
        let mut state = BattlefieldUiState::default();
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

        assert!(state.handle_open_target(OpenTarget::Battlefield, "topscore", &mut ctx));
        assert_eq!(state.active_tab(), BattlefieldTab::TopScore);
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == BATTLEFIELD_PANEL_HASH));

        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_BATTLE_TOGGLE_PK.to_owned()),
            &mut ctx
        ));
        let pkts = ctx.session.drain_outbound_packets();
        assert!(pkts.iter().any(|p| matches!(p, ClientPacket::Pk(_))));

        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_BATTLE_REFRESH.to_owned()),
            &mut ctx
        ));
        let refresh_pkts = ctx.session.drain_outbound_packets();
        assert_eq!(
            refresh_pkts,
            vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(
                C2sNotify::battlefield_score_refresh()
            ))]
        );

        assert!(state.on_parity_s2c(
            &ParityS2cEvent::NpcBattleStateSync(S2cNpcBattleStateSync::new(700, 2)),
            &mut ctx
        ));
        assert!(state.on_parity_s2c(
            &ParityS2cEvent::PlayerFactionSync(S2cPlayerFactionSync::new(3)),
            &mut ctx
        ));
        assert!(state.on_parity_s2c(
            &ParityS2cEvent::AttributeSetSync(S2cAttributeSetSync::new(1, 0x62, 1500)),
            &mut ctx
        ));
        let mut rank_entry = [0u8; 68];
        rank_entry[0..5].copy_from_slice(b"HeroA");
        rank_entry[32..36].copy_from_slice(b"Song");
        rank_entry[48..52].copy_from_slice(&12u32.to_le_bytes());
        rank_entry[52..56].copy_from_slice(&2400u32.to_le_bytes());
        let mut tail = Vec::new();
        tail.extend_from_slice(&500u32.to_le_bytes());
        tail.extend_from_slice(&350u32.to_le_bytes());
        tail.extend_from_slice(&12u32.to_le_bytes());
        assert!(state.on_parity_s2c(
            &ParityS2cEvent::SubsystemDataSync(jx2_protocol::S2cSubsystemDataSync {
                subsystem_id: 0x05,
                entry_count: 1,
                entries: vec![rank_entry],
                tail,
            }),
            &mut ctx
        ));
        assert_eq!(state.our_camp_score, 500);
        assert_eq!(state.enemy_camp_score, 350);
        assert_eq!(state.player_kills, 12);
        assert_eq!(state.ranks.len(), 1);
        assert_eq!(state.ranks[0].name, "HeroA");

        assert!(state
            .handle_script_command(&ScriptHostCommand::MoveTo { dir64: 16, mode: 0 }, &mut ctx));
        assert_eq!(state.last_move_dir64(), Some(16));
        assert!(state.handle_script_command(&ScriptHostCommand::TurnTo(1), &mut ctx));
        assert_eq!(state.last_turn_dir64(), Some(1));
        assert!(state.handle_script_command(
            &ScriptHostCommand::MouseAction(MouseBindingKind::Force1),
            &mut ctx
        ));
        assert_eq!(state.active_mouse_binding(), Some(MouseBindingKind::Force1));
        assert!(state.handle_script_command(&ScriptHostCommand::WeaponEffectActive, &mut ctx));
        assert!(state.weapon_effect_active());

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
        assert!(draw_list.items.is_empty());
    }

    #[test]
    fn execute_move_to_blocks_death_and_immobilized_local_player() {
        let Some(mut session) = test_session() else {
            return;
        };
        let mut dispatcher = jx2_protocol::ProtocolDispatcher::new();
        let region = jx2_render::RegionCoord::new(67, 77);
        let sync_world = dispatcher
            .encode_s2c(&jx2_protocol::ServerPacket::SyncWorld(
                jx2_protocol::S2cSyncWorld {
                    subworld_id: 200,
                    region_id: region.region_id(),
                    weather: 0,
                    reserved: [0; 4],
                },
            ))
            .unwrap()
            .to_vec();
        assert!(session.feed_network_frame(&sync_world));
        let player_sync = dispatcher
            .encode_s2c(&jx2_protocol::ServerPacket::PlayerNormalSync(Box::new(
                jx2_protocol::player::S2cPlayerNormalSync {
                    player_id: 42,
                    sex: 0,
                    figure: 1,
                    level: 20,
                    camp: 1,
                    raw_0b: 0,
                    aux_0c: 0,
                    exp_low: 0,
                    exp_high: 0,
                    stat_15: 0,
                    stat_17: 0,
                    stat_19: 0,
                    stat_1b: 0,
                    stat_1d: 0,
                    field_1f: 100,
                    life: 100,
                    field_27: 100,
                    mana: 100,
                    field_2f: 0,
                    attr_11_raw: 0,
                    field_33: 0,
                    map_x: region.rx * 512 + 256,
                    map_y: region.ry * 1024 + 512,
                    state_flags: 0x0001,
                    bag_silver: 0,
                    storage_silver: 0,
                    tong_name: String::new(),
                    tong_title: String::new(),
                    tong_field: 0,
                    tong_flag: 0,
                    stall_name: String::new(),
                    name: "Mover".to_owned(),
                    secondary_name: String::new(),
                    feature_flags: 0,
                    anti_addiction: jx2_protocol::player::AntiAddictionState::default(),
                    stat_101: 0,
                    stat_105: 0,
                    stat_109: 0,
                    player_word_ee: 0,
                    stat_f9: 0,
                    stat_fd: 0,
                    tong_name_id: 0,
                },
            )))
            .unwrap()
            .to_vec();
        assert!(session.feed_network_frame(&player_sync));
        let _ = session.drain_outbound_packets();

        let mut state = BattlefieldUiState::default();
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(Vec::new()),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );

        let local_key = session
            .sim
            .world
            .local_player
            .expect("local player spawned");
        {
            let ent = session.sim.world.get_mut(local_key).unwrap();
            ent.doing = jx2_world::NpcDoing::Death;
        }
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: None,
            audio: None,
            last_cursor: PointI::default(),
            now_ms: 20,
        };
        assert!(
            state.handle_script_command(&ScriptHostCommand::MoveTo { dir64: 8, mode: 0 }, &mut ctx)
        );
        assert_eq!(state.last_move_dir64(), None);
        assert!(ctx.session.drain_outbound_packets().is_empty());

        {
            let ent = ctx.session.sim.world.get_mut(local_key).unwrap();
            ent.doing = jx2_world::NpcDoing::Stand;
            ent.immobilize_root = true;
        }
        assert!(state
            .handle_script_command(&ScriptHostCommand::MoveTo { dir64: 10, mode: 0 }, &mut ctx));
        assert_eq!(state.last_move_dir64(), None);
        assert!(ctx.session.drain_outbound_packets().is_empty());

        {
            let ent = ctx.session.sim.world.get_mut(local_key).unwrap();
            ent.immobilize_root = false;
            ent.attr_c2 = 1;
        }
        assert!(state
            .handle_script_command(&ScriptHostCommand::MoveTo { dir64: 12, mode: 0 }, &mut ctx));
        assert_eq!(state.last_move_dir64(), None);
        assert!(ctx.session.drain_outbound_packets().is_empty());

        {
            let ent = ctx.session.sim.world.get_mut(local_key).unwrap();
            ent.attr_c2 = 0;
        }
        assert!(state
            .handle_script_command(&ScriptHostCommand::MoveTo { dir64: 14, mode: 0 }, &mut ctx));
        assert_eq!(state.last_move_dir64(), Some(14));
        assert!(ctx
            .session
            .drain_outbound_packets()
            .iter()
            .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))));
    }

    #[test]
    fn battlefield_pk_toggle_uses_pk_builder_and_reads_local_pk_state() {
        let Some(mut session) = test_session() else {
            return;
        };
        let mut dispatcher = ProtocolDispatcher::new();
        let region = jx2_render::RegionCoord::new(67, 77);
        let sync_world = dispatcher
            .encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
                subworld_id: 200,
                region_id: region.region_id(),
                weather: 0,
                reserved: [0; 4],
            }))
            .unwrap()
            .to_vec();
        assert!(session.feed_network_frame(&sync_world));
        let player_sync = dispatcher
            .encode_s2c(&ServerPacket::PlayerNormalSync(Box::new(
                jx2_protocol::player::S2cPlayerNormalSync {
                    player_id: 42,
                    sex: 0,
                    figure: 1,
                    level: 20,
                    camp: 1,
                    raw_0b: 0,
                    aux_0c: 0,
                    exp_low: 0,
                    exp_high: 0,
                    stat_15: 0,
                    stat_17: 0,
                    stat_19: 0,
                    stat_1b: 0,
                    stat_1d: 0,
                    field_1f: 100,
                    life: 100,
                    field_27: 100,
                    mana: 100,
                    field_2f: 0,
                    attr_11_raw: 0,
                    field_33: 0,
                    map_x: region.rx * 512 + 256,
                    map_y: region.ry * 1024 + 512,
                    state_flags: 0x0001,
                    bag_silver: 0,
                    storage_silver: 0,
                    tong_name: String::new(),
                    tong_title: String::new(),
                    tong_field: 0,
                    tong_flag: 0,
                    stall_name: String::new(),
                    name: "BattlePk".to_owned(),
                    secondary_name: String::new(),
                    feature_flags: 0,
                    anti_addiction: jx2_protocol::player::AntiAddictionState::default(),
                    stat_101: 0,
                    stat_105: 0,
                    stat_109: 0,
                    player_word_ee: 0,
                    stat_f9: 0,
                    stat_fd: 0,
                    tong_name_id: 0,
                },
            )))
            .unwrap()
            .to_vec();
        assert!(session.feed_network_frame(&player_sync));
        let pk_sync = dispatcher
            .encode_s2c(&ServerPacket::PlayerPkSync(S2cPlayerPkSync::normal_mode(
                1, 0,
            )))
            .unwrap()
            .to_vec();
        assert!(session.feed_network_frame(&pk_sync));
        let _ = session.drain_outbound_packets();

        let mut state = BattlefieldUiState::default();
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
        assert!(state.handle_open_target(OpenTarget::Battlefield, "battlefield", &mut ctx));

        let metrics = FixedMetrics { per_char: 7 };
        let mut draw_list = DrawList::default();
        let screen = ctx
            .shell
            .screens()
            .first()
            .expect("battlefield screen open");
        state.draw_screen_overlay(
            screen,
            &mut draw_list,
            (800, 600),
            ctx.session,
            PointI::default(),
            &metrics,
        );
        assert!(draw_list.items.is_empty());

        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_BATTLE_TOGGLE_PK.to_owned()),
            &mut ctx
        ));
        let pkts = ctx.session.drain_outbound_packets();
        let expected = ClientPacket::Pk(C2sPkCommand::SwitchMode {
            reserved: 0,
            pk_state: 2,
            sub_flag: 0,
        });
        assert_eq!(pkts, vec![expected.clone()]);
        assert_eq!(
            dispatcher.encode_c2s(&expected).unwrap().as_ref(),
            [0x2b, 0x06, 0x00, 0x00, 0x00, 0x00, 0x02]
        );
    }

    #[test]
    fn execute_mouse_action_distinguishes_all_seven_variants() {
        let Some(mut session) = test_session() else {
            return;
        };
        let mut dispatcher = ProtocolDispatcher::new();
        let region = jx2_render::RegionCoord::new(3, 3);
        let mps = (3 * 512 + 128, 3 * 1024 + 128);
        let sync_world = dispatcher
            .encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
                subworld_id: 100,
                region_id: region.region_id(),
                weather: 0,
                reserved: [0; 4],
            }))
            .unwrap()
            .to_vec();
        assert!(session.feed_network_frame(&sync_world));
        let player_sync = dispatcher
            .encode_s2c(&ServerPacket::PlayerNormalSync(Box::new(
                jx2_protocol::player::S2cPlayerNormalSync {
                    player_id: 42,
                    sex: 1,
                    figure: 0,
                    level: 30,
                    camp: 1,
                    raw_0b: 0,
                    aux_0c: 0,
                    exp_low: 0,
                    exp_high: 0,
                    stat_15: 0,
                    stat_17: 0,
                    stat_19: 0,
                    stat_1b: 0,
                    stat_1d: 0,
                    field_1f: 0,
                    life: 100,
                    field_27: 0,
                    mana: 100,
                    field_2f: 0,
                    attr_11_raw: 0,
                    field_33: 0,
                    map_x: mps.0,
                    map_y: mps.1,
                    state_flags: 0x0001,
                    bag_silver: 0,
                    storage_silver: 0,
                    tong_name: String::new(),
                    tong_title: String::new(),
                    tong_field: 0,
                    tong_flag: 0,
                    stall_name: String::new(),
                    name: "LocalHero".to_owned(),
                    secondary_name: String::new(),
                    feature_flags: 0,
                    anti_addiction: jx2_protocol::player::AntiAddictionState::default(),
                    stat_101: 0,
                    stat_105: 0,
                    stat_109: 0,
                    player_word_ee: 0,
                    stat_f9: 0,
                    stat_fd: 0,
                    tong_name_id: 0,
                },
            )))
            .unwrap()
            .to_vec();
        assert!(session.feed_network_frame(&player_sync));

        let mut spawn_npc =
            |session: &mut GameSession, id: u32, kind: u8, camp: u8, aux_c7: u32, name: &str| {
                let pkt =
                    ServerPacket::NpcNormalSync(Box::new(jx2_protocol::npc::S2cNpcNormalSync {
                        id,
                        position: jx2_protocol::npc::PackedNpcPosition {
                            mps_x: (mps.0 + 32) as u32,
                            mps_y: mps.1 as u32,
                            life_percent: 100,
                            dir: 0,
                            flag_bit30: false,
                        },
                        npc_setting_idx: 1,
                        kind,
                        series: 0,
                        equipment: jx2_protocol::npc::NpcNormalEquipRaw::default(),
                        state_flags: 0,
                        state_byte: 0,
                        stats_3d_41: [0; 5],
                        camp,
                        command_params: [0; 5],
                        aux_flags_57_5d: [0; 7],
                        linked_npc_ids: [0; 5],
                        master_id: 0,
                        tong_banner_raw: 0,
                        tong_name_id: 0,
                        tong_name: String::new(),
                        tong_title: String::new(),
                        tong_figure: 0,
                        tong_flag: 0,
                        mount_aura_byte_c3: 0,
                        mount_aura_flag_c4: 0,
                        mount_aura_word_c5: 0,
                        aux_c7,
                        secondary_name: String::new(),
                        stall_name: String::new(),
                        title: String::new(),
                        name: name.to_owned(),
                    }));
                let bytes = dispatcher.encode_s2c(&pkt).unwrap().to_vec();
                assert!(session.feed_network_frame(&bytes));
            };
        spawn_npc(&mut session, 2001, 0, 2, 0, "HostileNpc");
        spawn_npc(&mut session, 2002, 6, 0, 0, "FriendlyNpc");

        {
            let world = &mut session.sim.world;
            let _ = world.set_custom_camp_by_dw_id(42, 111);
            let hostile_key = world.get_by_dw_id(2001).unwrap();
            let friendly_key = world.get_by_dw_id(2002).unwrap();
            world.get_mut(friendly_key).unwrap().custom_camp = Some(0);
            world.mark_counterpart_verified_absent(hostile_key);
            world.mark_counterpart_verified_absent(friendly_key);
            world.update_custom_camp_entry(111, 222, 8);
            world.get_mut(hostile_key).unwrap().custom_camp = Some(222);
        }
        session.sim.world.local_skills.apply_learned_level(1, 1);
        assert!(session.select_left_skill(1, Some(1)));
        assert!(session.select_right_skill(1, Some(1)));
        let _ = session.drain_outbound_packets();

        let mut state = BattlefieldUiState::default();
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        docs.push(crate::host::chat::chat_panel_layout());
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );

        let run_action = |state: &mut BattlefieldUiState,
                          session: &mut GameSession,
                          shell: &mut DawnUiShell,
                          kind: MouseBindingKind| {
            session.sim.world.cooldowns.clear();
            if let Some(local_key) = session.sim.world.local_player {
                if let Some(ent) = session.sim.world.get_mut(local_key) {
                    ent.doing = jx2_world::NpcDoing::Stand;
                }
            }
            let mut ctx = ParityModuleCtx {
                shell,
                session,
                pak_source: None,
                vfs: None,
                audio: None,
                last_cursor: PointI::default(),
                now_ms: 50,
            };
            assert!(state.handle_script_command(&ScriptHostCommand::MouseAction(kind), &mut ctx));
            state.last_mouse_action_outcome.unwrap()
        };

        assert!(session.sim.world.select_entity_by_dw_id(2001));
        assert_eq!(
            run_action(
                &mut state,
                &mut session,
                &mut shell,
                MouseBindingKind::Action
            ),
            "action_attack"
        );
        let pkts = session.drain_outbound_packets();
        assert!(pkts.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::Attack
        )));

        assert!(session.sim.world.select_entity_by_dw_id(2002));
        assert_eq!(
            run_action(
                &mut state,
                &mut session,
                &mut shell,
                MouseBindingKind::Action
            ),
            "action_interact"
        );

        assert!(session.sim.world.select_entity_by_dw_id(2001));
        assert_eq!(
            run_action(
                &mut state,
                &mut session,
                &mut shell,
                MouseBindingKind::Force0
            ),
            "force0"
        );
        let pkts = session.drain_outbound_packets();
        assert!(pkts.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::Attack
        )));

        assert_eq!(
            run_action(
                &mut state,
                &mut session,
                &mut shell,
                MouseBindingKind::Force1
            ),
            "force1"
        );
        let pkts = session.drain_outbound_packets();
        assert!(pkts.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::Attack
        )));

        assert_eq!(
            run_action(
                &mut state,
                &mut session,
                &mut shell,
                MouseBindingKind::MoveTo
            ),
            "move_to"
        );
        let pkts = session.drain_outbound_packets();
        assert!(pkts.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::MoveTo
        )));

        assert_eq!(
            run_action(&mut state, &mut session, &mut shell, MouseBindingKind::Menu),
            "menu_target"
        );
        assert_eq!(
            run_action(
                &mut state,
                &mut session,
                &mut shell,
                MouseBindingKind::EmoteMenu
            ),
            "emote_menu"
        );
        assert_eq!(
            run_action(&mut state, &mut session, &mut shell, MouseBindingKind::Say),
            "say_whisper"
        );
        assert!(shell.screens().iter().any(|s| {
            s.tree
                .find("InputEdit")
                .or_else(|| s.tree.find("ChatInputEdit"))
                .is_some_and(|id| s.edit_value(id) == "/HostileNpc ")
        }));

        session.sim.world.cooldowns.clear();
        assert!(state.handle_script_command(
            &ScriptHostCommand::WeaponEffectActive,
            &mut ParityModuleCtx {
                shell: &mut shell,
                session: &mut session,
                pak_source: None,
                vfs: None,
                audio: None,
                last_cursor: PointI::default(),
                now_ms: 60,
            },
        ));
        assert!(state.weapon_effect_active());

        assert!(state.handle_open_target(
            OpenTarget::Battlefield,
            "battlefield",
            &mut ParityModuleCtx {
                shell: &mut shell,
                session: &mut session,
                pak_source: None,
                vfs: None,
                audio: None,
                last_cursor: PointI::default(),
                now_ms: 60,
            },
        ));
        assert_eq!(state.last_mouse_action_outcome, Some("say_whisper"));
        let metrics = FixedMetrics { per_char: 7 };
        let screen = shell
            .screens()
            .iter()
            .find(|s| s.hash == BATTLEFIELD_PANEL_HASH)
            .expect("battlefield screen open");
        let mut draw_list = DrawList::default();
        state.draw_screen_overlay(
            screen,
            &mut draw_list,
            (800, 600),
            &session,
            PointI::default(),
            &metrics,
        );
        assert!(draw_list.items.is_empty());
    }

    #[test]
    fn battlefield_all_five_pak_layouts_mount_bind_and_emit_zero_overlay_items() {
        let pak_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data\ui.pak");
        if !pak_path.exists() {
            return;
        }
        let ui_pak = PakArchive::open(&pak_path).expect("open ui.pak");
        for hash in [
            0x9e10_4c32,
            0xb549_79da,
            0xfa9f_9d33,
            0x7866_f90c,
            0x4740_1c31,
        ] {
            assert!(
                ui_pak.contains_hash(hash),
                "ui.pak must contain 0x{hash:08x}"
            );
        }

        let mut state = BattlefieldUiState::default();
        let mut docs = Vec::new();
        state.load_layouts(&[ui_pak], &mut docs);
        for hash in [
            0x9e10_4c32,
            0xb549_79da,
            0xfa9f_9d33,
            0x7866_f90c,
            0x4740_1c31,
        ] {
            assert!(
                docs.iter().any(|d| d.hash == hash),
                "loaded docs must contain 0x{hash:08x}"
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

        {
            let mut ctx = ParityModuleCtx {
                shell: &mut shell,
                session: &mut session,
                pak_source: None,
                vfs: None,
                audio: None,
                last_cursor: PointI::default(),
                now_ms: 10,
            };
            assert!(state.on_parity_s2c(
                &ParityS2cEvent::NpcBattleStateSync(S2cNpcBattleStateSync::new(700, 2)),
                &mut ctx
            ));
            assert!(state.on_parity_s2c(
                &ParityS2cEvent::PlayerFactionSync(S2cPlayerFactionSync::new(3)),
                &mut ctx
            ));
            assert!(state.on_parity_s2c(
                &ParityS2cEvent::AttributeSetSync(S2cAttributeSetSync::new(1, 0x62, 1500)),
                &mut ctx
            ));
            let mut rank_entry = [0u8; 68];
            rank_entry[0..5].copy_from_slice(b"HeroA");
            rank_entry[32..36].copy_from_slice(b"Song");
            rank_entry[48..52].copy_from_slice(&12u32.to_le_bytes());
            rank_entry[52..56].copy_from_slice(&2400u32.to_le_bytes());
            let mut tail = Vec::new();
            tail.extend_from_slice(&500u32.to_le_bytes());
            tail.extend_from_slice(&350u32.to_le_bytes());
            tail.extend_from_slice(&12u32.to_le_bytes());
            assert!(state.on_parity_s2c(
                &ParityS2cEvent::SubsystemDataSync(jx2_protocol::S2cSubsystemDataSync {
                    subsystem_id: 0x05,
                    entry_count: 1,
                    entries: vec![rank_entry],
                    tail,
                }),
                &mut ctx
            ));
        }

        let widget_class = |s: &OpenScreen, name: &str| -> Option<WndClass> {
            s.tree
                .find(name)
                .and_then(|id| s.tree.widget(id))
                .map(|w| w.class.clone())
        };
        let widget_text = |s: &OpenScreen, name: &str| -> Option<String> {
            s.tree
                .find(name)
                .and_then(|id| s.tree.widget(id))
                .and_then(|w| w.props.get_text("$Text"))
                .map(|t| t.into_owned())
        };
        let widget_script = |s: &OpenScreen, name: &str| -> Option<String> {
            s.tree
                .find(name)
                .and_then(|id| s.tree.widget(id))
                .and_then(|w| w.props.get_text("Script"))
                .map(|t| t.into_owned())
        };

        for tab in [
            BattlefieldTab::Info,
            BattlefieldTab::Rank,
            BattlefieldTab::Player,
            BattlefieldTab::TopScore,
            BattlefieldTab::Pvp,
        ] {
            state.active_tab = tab;
            let mut ctx = ParityModuleCtx {
                shell: &mut shell,
                session: &mut session,
                pak_source: None,
                vfs: None,
                audio: None,
                last_cursor: PointI::default(),
                now_ms: 20,
            };
            state.open_active_tab(&mut ctx);
            state.tick(&mut ctx, &metrics);

            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == tab.legacy_hash())
                .unwrap_or_else(|| panic!("tab {tab:?} must open screen {}", tab.legacy_hash()));
            assert_eq!(screen.hash, tab.legacy_hash());

            let mut draw_list = DrawList::default();
            state.draw_screen_overlay(
                screen,
                &mut draw_list,
                (800, 600),
                ctx.session,
                PointI::default(),
                &metrics,
            );
            assert!(
                draw_list.items.is_empty(),
                "tab {tab:?} must emit zero overlay draw items"
            );

            match tab {
                BattlefieldTab::Info => {
                    assert!(screen.tree.find("BtnClose").is_some());
                    assert_eq!(
                        widget_script(screen, "BtnClose").as_deref(),
                        Some(SCRIPT_BATTLE_CLOSE)
                    );
                    for pad in ["BtnInfoPad_0", "BtnInfoPad_1", "BtnInfoPad_2"] {
                        assert!(screen.tree.find(pad).is_some(), "missing {pad}");
                    }
                    let sub = widget_text(screen, "WndSubTitle").expect("WndSubTitle");
                    assert!(sub.contains("Camp: 500-350"), "{sub}");
                }
                BattlefieldTab::Rank => {
                    assert!(screen.tree.find("BtnClose").is_some());
                    for pad in ["BtnInfoPad_0", "BtnInfoPad_1", "BtnInfoPad_2"] {
                        assert!(screen.tree.find(pad).is_some(), "missing {pad}");
                    }
                    let list_id = screen
                        .tree
                        .find("Pad/RankList")
                        .expect("Pad/RankList mounted");
                    assert_eq!(
                        widget_class(screen, "Pad/RankList"),
                        Some(WndClass::WndList)
                    );
                    let model = screen.tree.list_model(list_id).expect("Pad/RankList model");
                    assert_eq!(model.items.len(), 1);
                    assert!(model.items[0].contains("HeroA"), "{}", model.items[0]);
                    assert_eq!(
                        widget_class(screen, "Pad/OrderTxt"),
                        Some(WndClass::WndText)
                    );
                }
                BattlefieldTab::Player => {
                    assert!(screen.tree.find("BtnClose").is_some());
                    for pad in ["BtnInfoPad_0", "BtnInfoPad_1", "BtnInfoPad_2"] {
                        assert!(screen.tree.find(pad).is_some(), "missing {pad}");
                    }
                    assert_eq!(
                        widget_text(screen, "Pad/TaskValue_1").as_deref(),
                        Some("1500")
                    );
                    assert_eq!(
                        widget_text(screen, "Pad/TaskValue_2").as_deref(),
                        Some("12")
                    );
                    assert_eq!(
                        widget_text(screen, "Pad/TaskValue_3").as_deref(),
                        Some("500")
                    );
                    assert_eq!(
                        widget_text(screen, "Pad/TaskValue_4").as_deref(),
                        Some("350")
                    );
                }
                BattlefieldTab::TopScore => {
                    assert_eq!(widget_class(screen, "MainHead"), Some(WndClass::WndImage));
                    assert!(screen.tree.find("CloseBtn").is_some());
                    assert_eq!(
                        widget_script(screen, "CloseBtn").as_deref(),
                        Some(SCRIPT_BATTLE_CLOSE)
                    );
                    let list_id = screen
                        .tree
                        .find("TopScore_MsgListBox")
                        .expect("TopScore_MsgListBox");
                    assert_eq!(
                        widget_class(screen, "TopScore_MsgListBox"),
                        Some(WndClass::WndList)
                    );
                    let model = screen
                        .tree
                        .list_model(list_id)
                        .expect("TopScore_MsgListBox model");
                    assert_eq!(model.items.len(), 1);
                    assert!(model.items[0].contains("HeroA"), "{}", model.items[0]);
                    let msg = widget_text(screen, "Msg_MsgListBox").expect("Msg_MsgListBox");
                    assert!(msg.contains("Battle state=2"), "{msg}");
                }
                BattlefieldTab::Pvp => {
                    assert!(screen.tree.find("BtnClose").is_some());
                    assert_eq!(
                        widget_script(screen, "BtnInfoCamp").as_deref(),
                        Some(SCRIPT_BATTLE_REFRESH)
                    );
                    assert_eq!(
                        widget_script(screen, "BtnFyjh").as_deref(),
                        Some(SCRIPT_BATTLE_TOGGLE_PK)
                    );
                    assert_eq!(widget_class(screen, "txtGuide"), Some(WndClass::WndText));
                    let guide = widget_text(screen, "txtGuide").expect("txtGuide");
                    assert!(guide.contains("Faction: 3"), "{guide}");
                }
            }
        }
    }

    #[test]
    fn weapon_effect_active_stop_deferred_guard_emits_no_unverified_packets() {
        let Some(mut session) = test_session() else {
            return;
        };
        let mut state = BattlefieldUiState::default();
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

        assert!(!state.weapon_effect_active());
        assert!(state.handle_script_command(&ScriptHostCommand::WeaponEffectActive, &mut ctx));
        assert!(state.weapon_effect_active());
        assert!(ctx.session.drain_outbound_packets().is_empty());

        assert!(state.handle_script_command(&ScriptHostCommand::WeaponEffectActive, &mut ctx));
        assert!(!state.weapon_effect_active());
        assert!(ctx.session.drain_outbound_packets().is_empty());
    }
}
