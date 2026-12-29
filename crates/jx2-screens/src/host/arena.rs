//! PvP / 3v3 / NvN / FightTeam / GestConvention arena UI state (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::{GameSession, GameSessionParityExt, ParityS2cEvent};
use jx2_protocol::{
    C2sFightTeamNotify, C2sGestConventionOperation, C2sGestConventionRankOp, ClientPacket,
    S2cOpenUiSync,
};
use jx2_script::ScriptHostCommand;
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    parse_layout, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, UiAction, WidgetDef,
    WidgetFlags, WndClass,
};
use jx2_vfs::PakArchive;

use super::ui_helpers::set_text_prop;
use crate::host::ui_helpers::prepare_legacy_parity_doc;
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::strip_missing_sprites;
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

/// Verified absent from all 15 shipped PAKs (RE Rule 8 double-negation; see
/// `docs/evidence/legacy-pak-ui-replacement-and-hash-recovery.md` §1.2).
const ABSENT_NVN_HASHES: [u32; 4] = [
    LEGACY_NVN_HALL_HASH,
    LEGACY_NVN_CREATE_ROOM_HASH,
    LEGACY_NVN_INPUT_ROOM_HASH,
    LEGACY_NVN_ROOM_HASH,
];

const PRESENT_ARENA_HASHES: [u32; 14] = [
    LEGACY_XVX_FRAME_HASH,
    LEGACY_XVX_3V3_HASH,
    LEGACY_XVX_RANK_HASH,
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
];

// Minimal no-overlay fallback retained exclusively for `ABSENT_NVN_HASHES`.
const ARENA_PANEL_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=130\nTop=48\nWidth=540\nHeight=220\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=360\nHeight=22\nFont=14\nColor=255,232,160\n$Text=NvN Arena\n\
[WndStatus]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=44\nWidth=508\nHeight=120\nFont=12\nColor=230,235,245\n$Text=\n\
[BtnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=472\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ArenaTab {
    #[default]
    GestConvention,
    GestRankCross,
    GestRank,
    GestRankQual,
    XvX3v3,
    XvXRank,
    NvnHall,
    NvnRoom,
    FightTeam,
    FightTeamCreate,
    FightTeamJoin,
    FightTeamRank,
    FightTeamSearch,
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
            7 => Self::GestRankCross,
            8 => Self::GestRankQual,
            9 => Self::FightTeamCreate,
            10 => Self::FightTeamJoin,
            11 => Self::FightTeamRank,
            12 => Self::FightTeamSearch,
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
            "gest_rank_cross" => Self::GestRankCross,
            "gest_rank_qual" => Self::GestRankQual,
            "fightteam_create" => Self::FightTeamCreate,
            "fightteam_join" => Self::FightTeamJoin,
            "fightteam_rank" => Self::FightTeamRank,
            "fightteam_search" => Self::FightTeamSearch,
            _ => Self::GestConvention,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::GestConvention => "Gest Convention",
            Self::GestRankCross => "Gest Cross Rank",
            Self::GestRank => "Gest Rankings",
            Self::GestRankQual => "Gest Qual Rank",
            Self::XvX3v3 => "3v3 Arena",
            Self::XvXRank => "XvX Rankings",
            Self::NvnHall => "NvN Hall",
            Self::NvnRoom => "NvN Room",
            Self::FightTeam => "Fight Team",
            Self::FightTeamCreate => "Create Fight Team",
            Self::FightTeamJoin => "Join Fight Team",
            Self::FightTeamRank => "Fight Team Rank",
            Self::FightTeamSearch => "Search Fight Team",
        }
    }

    fn parent_frame_hash(self) -> Option<u32> {
        match self {
            Self::GestConvention | Self::GestRankCross | Self::GestRank | Self::GestRankQual => {
                Some(LEGACY_GEST_FRAME_HASH)
            }
            Self::XvXRank => Some(LEGACY_XVX_FRAME_HASH),
            Self::FightTeam
            | Self::FightTeamCreate
            | Self::FightTeamJoin
            | Self::FightTeamRank
            | Self::FightTeamSearch => Some(LEGACY_FIGHT_TEAM_FRAME_HASH),
            Self::XvX3v3 | Self::NvnHall | Self::NvnRoom => None,
        }
    }

    fn legacy_hash(self) -> u32 {
        match self {
            Self::GestConvention => LEGACY_GEST_REG_HASH,
            Self::GestRankCross => LEGACY_GEST_RANK_CROSS_HASH,
            Self::GestRank => LEGACY_GEST_RANK_SCORE_HASH,
            Self::GestRankQual => LEGACY_GEST_RANK_QUAL_HASH,
            Self::XvX3v3 => LEGACY_XVX_3V3_HASH,
            Self::XvXRank => LEGACY_XVX_RANK_HASH,
            Self::NvnHall => LEGACY_NVN_HALL_HASH,
            Self::NvnRoom => LEGACY_NVN_ROOM_HASH,
            Self::FightTeam => LEGACY_FIGHT_TEAM_MAIN_HASH,
            Self::FightTeamCreate => LEGACY_FIGHT_TEAM_CREATE_HASH,
            Self::FightTeamJoin => LEGACY_FIGHT_TEAM_JOIN_HASH,
            Self::FightTeamRank => LEGACY_FIGHT_TEAM_RANK_HASH,
            Self::FightTeamSearch => LEGACY_FIGHT_TEAM_SEARCH_HASH,
        }
    }
}

fn bind_button_script(screen: &mut OpenScreen, name: &str, script: &str) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    let Some(w) = screen.tree.widget_mut(id) else {
        return;
    };
    if !matches!(
        w.class,
        WndClass::WndLabeledBtn | WndClass::WndLabeledButton
    ) {
        w.class = WndClass::WndButton;
    }
    w.flags.insert(WidgetFlags::INTERACTIVE);
    w.flags.remove(WidgetFlags::DUMMY);
    w.props.insert("Script", RawValue::text(script));
}

fn set_section_prop(sec: &mut WidgetDef, key: &str, value: &str) {
    sec.explicit.insert(key, RawValue::text(value));
    if let Some(resolved) = sec.resolved.as_mut() {
        resolved.insert(key, RawValue::text(value));
    }
}

fn normalize_arena_layout_doc(doc: &mut LayoutDoc, hash: u32) {
    if hash == LEGACY_XVX_3V3_HASH {
        if let Some(head_idx) = doc.index_of("HeadPart") {
            for sec in &mut doc.sections {
                if sec.parent.as_deref() == Some("HeadPart_") {
                    sec.parent = Some(Arc::from("HeadPart"));
                    sec.parent_index = Some(head_idx);
                }
            }
        }
    }
    for sec in &mut doc.sections {
        if sec.class == WndClass::WndWindow
            && (!sec.type_declared || sec.name.eq_ignore_ascii_case("txt_name"))
        {
            let lower = sec.name.to_ascii_lowercase();
            let has_rect =
                sec.get_i32("Width").unwrap_or(0) > 0 && sec.get_i32("Height").unwrap_or(0) > 0;
            if lower.ends_with("scroll") {
                sec.class = WndClass::WndScrollBar;
            } else if lower == "ranklist" {
                sec.class = WndClass::WndList;
            } else if sec.explicit.contains("$Label")
                || (lower.starts_with("btn") && (has_rect || sec.explicit.contains("$Tip")))
            {
                sec.class = WndClass::WndLabeledBtn;
            } else if sec.explicit.contains("$Text")
                || lower == "txt_name"
                || lower == "description_richtext"
            {
                sec.class = WndClass::WndText;
            }
        }
    }
    match hash {
        LEGACY_GEST_REG_HASH
        | LEGACY_GEST_RANK_CROSS_HASH
        | LEGACY_GEST_RANK_SCORE_HASH
        | LEGACY_GEST_RANK_QUAL_HASH => {
            if let Some(r) = doc.sections.first_mut() {
                for (k, v) in [
                    ("Left", "8"),
                    ("Top", "145"),
                    ("Width", "325"),
                    ("Height", "348"),
                ] {
                    set_section_prop(r, k, v);
                }
            }
        }
        LEGACY_XVX_RANK_HASH => {
            if let Some(r) = doc.sections.first_mut() {
                for (k, v) in [("Left", "31"), ("Top", "126")] {
                    set_section_prop(r, k, v);
                }
            }
        }
        LEGACY_FIGHT_TEAM_FRAME_HASH => {
            if let Some(r) = doc.sections.first_mut() {
                set_section_prop(r, "LayOut_Type", "Absolute");
                // Shipped AutoAglin=1 + Left_1024=250/Top_1024=80 shifts root to (250,80),
                // pushing btnPageTab_0..4 bottom to 135 over child pads at y=120.
                for (k, v) in [
                    ("AutoAglin", "0"),
                    ("Left_1024", "200"),
                    ("Top_1024", "60"),
                    ("Left_1280", "200"),
                    ("Top_1280", "60"),
                ] {
                    set_section_prop(r, k, v);
                }
            }
            for &(name, l, t, w, h) in &[
                ("txtTitle", "12", "4", "300", "20"),
                ("btnHelp", "326", "4", "24", "24"),
                ("btnClose", "352", "4", "24", "24"),
                ("wndPage", "8", "60", "366", "376"),
                ("btnPageTab_0", "8", "30", "72", "25"),
                ("btnPageTab_1", "82", "30", "72", "25"),
                ("btnPageTab_2", "156", "30", "72", "25"),
                ("btnPageTab_3", "230", "30", "72", "25"),
                ("btnPageTab_4", "304", "30", "72", "25"),
            ] {
                if let Some(idx) = doc.index_of(name) {
                    for (k, v) in [("Left", l), ("Top", t), ("Width", w), ("Height", h)] {
                        set_section_prop(&mut doc.sections[idx], k, v);
                    }
                }
            }
        }
        LEGACY_FIGHT_TEAM_MAIN_HASH
        | LEGACY_FIGHT_TEAM_CREATE_HASH
        | LEGACY_FIGHT_TEAM_JOIN_HASH
        | LEGACY_FIGHT_TEAM_RANK_HASH
        | LEGACY_FIGHT_TEAM_SEARCH_HASH => {
            if let Some(r) = doc.sections.first_mut() {
                for (k, v) in [
                    ("Left", "208"),
                    ("Top", "120"),
                    ("Width", "366"),
                    ("Height", "376"),
                ] {
                    set_section_prop(r, k, v);
                }
            }
            let mut y = 12i32;
            for sec in doc.sections.iter_mut().skip(1) {
                if sec.name.eq_ignore_ascii_case("RankFilter_listFilter_List") {
                    set_section_prop(sec, "Height", "90");
                }
                if sec.get_i32("Left").is_none()
                    && sec.get_i32("Top").is_none()
                    && sec.class != WndClass::WndWindow
                {
                    let (w, h) = (
                        sec.get_i32("Width").filter(|&v| v > 0).unwrap_or(140),
                        sec.get_i32("Height").filter(|&v| v > 0).unwrap_or(24),
                    );
                    for (k, v) in [
                        ("Left", "12".to_owned()),
                        ("Top", y.to_string()),
                        ("Width", w.to_string()),
                        ("Height", h.to_string()),
                    ] {
                        set_section_prop(sec, k, &v);
                    }
                    y += h + 6;
                }
            }
        }
        _ => {}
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
        if let Some(frame_hash) = self.active_tab.parent_frame_hash() {
            if ctx.shell.loader().by_hash(frame_hash).is_some() && ctx.shell.open(frame_hash) {
                if let Some(screen) = ctx
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| s.hash == frame_hash)
                {
                    self.bind_arena_widgets(screen, ctx.pak_source);
                    self.sync_widget_labels(screen);
                }
            }
        }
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
        for name in ["BtnClose", "btnClose"] {
            bind_button_script(screen, name, SCRIPT_ARENA_CLOSE);
        }
        for (name, idx) in [
            ("BtnInfoPad_0", 0),
            ("BtnInfoPad_1", 7),
            ("BtnInfoPad_2", 5),
            ("BtnInfoPad_3", 8),
            ("btnPage_0", 2),
            ("btnPage_1", 1),
            ("btnPage_2", 0),
            ("btnPageTab_0", 4),
            ("btnPageTab_1", 9),
            ("btnPageTab_2", 10),
            ("btnPageTab_3", 11),
            ("btnPageTab_4", 12),
        ] {
            bind_button_script(screen, name, &format!("{SCRIPT_ARENA_TAB_PREFIX}{idx}"));
        }
        for name in ["BtnOpenGest", "BtnGetPrize", "Btn_Play"] {
            bind_button_script(screen, name, SCRIPT_ARENA_GEST_SIGNUP);
        }
        for name in ["BtnLookGest", "RankElem_btnDetail", "BtnLastWeekAward"] {
            bind_button_script(screen, name, SCRIPT_ARENA_GEST_RANK);
        }
        bind_button_script(screen, "CreateTeam_btnCreate", SCRIPT_ARENA_TEAM_CREATE);
        for name in ["Applicant_btnConfirm", "Toolbar_btnApplyJoin"] {
            bind_button_script(screen, name, SCRIPT_ARENA_TEAM_JOIN);
        }
        strip_missing_sprites(screen, |hash| {
            crate::host::sprite_exists_in_pak(pak_source, hash)
        });
    }

    fn sync_widget_labels(&self, screen: &mut OpenScreen) {
        let label = self.active_tab.label();
        set_text_prop(screen, "WndTitle", label);
        set_text_prop(screen, "txtTitle", label);
        let op = self
            .last_gest_op
            .map_or_else(|| "-".to_owned(), |op| op.to_string());
        let mut status = format!(
            "{label} | Team {} | Page {} | Op {op}",
            self.active_team_id, self.rank_page
        );
        if let Some(banner) = self.status_banner.as_deref() {
            status.push_str(" | ");
            status.push_str(banner);
        }
        for name in [
            "WndSubTitle",
            "txtMsg",
            "Tip_txtResult",
            "Description_richText",
            "WndStatus",
        ] {
            set_text_prop(screen, name, &status);
        }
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

    #[cfg(test)]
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

    /// Create and Join use zero-filled legacy bodies pending UI payload mapping (`R-06B`).
    fn emit_fight_team_notify(
        &mut self,
        session: &mut GameSession,
        sub_cmd: u8,
        team_id: u64,
        body: &[u8],
    ) {
        const HDR_LEN: usize = 4 + 1 + 8;
        let total_len =
            Self::fight_team_notify_payload_len(sub_cmd).unwrap_or(HDR_LEN + body.len());
        let body_cap = total_len.saturating_sub(HDR_LEN);
        let mut padded = vec![0u8; body_cap];
        let copy_len = body.len().min(body_cap);
        padded[..copy_len].copy_from_slice(&body[..copy_len]);
        session.queue_client_packet(ClientPacket::FightTeamNotify(C2sFightTeamNotify {
            sub_cmd,
            team_id,
            body: padded,
        }));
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
    pub(crate) fn client_prefs(&self) -> (bool, u32, bool, u32) {
        (
            self.full_window,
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
        for hash in PRESENT_ARENA_HASHES {
            if ABSENT_NVN_HASHES.contains(&hash) {
                continue;
            }
            if let Some(archive) = archives.iter().find(|pak| pak.contains_hash(hash)) {
                if let Ok(doc) = jx2_ui::load_layout_from_pak(archive, hash) {
                    let mut doc = prepare_legacy_parity_doc(&doc, hash);
                    normalize_arena_layout_doc(&mut doc, hash);
                    docs.push(doc);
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
        for screen in ctx
            .shell
            .screens_mut()
            .iter_mut()
            .filter(|s| Self::is_own_screen_hash(s.hash))
        {
            self.sync_widget_labels(screen);
        }
    }

    /// No-op: arena screens render exclusively via DawnUI widgets without synthetic overlays.
    fn draw_screen_overlay(
        &self,
        _screen: &OpenScreen,
        _part: &mut DrawList,
        _viewport: (i32, i32),
        _session: &GameSession,
        _last_cursor: PointI,
        _metrics: &dyn TextMetrics,
    ) {
        // All 14 present PAK layouts and the ABSENT_NVN_HASHES fallback render via DawnUI widgets; zero synthetic overlays.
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
                ClientPacket::FightTeamNotify(p) if p.sub_cmd == 0x01 => Some(p),
                _ => None,
            })
            .expect("FightTeam create (0x68/0x01) must be emitted");
        assert_eq!(13 + create_0x68.body.len(), 0x2f);
        assert_eq!(create_0x68.team_id, 0xDEAD_BEEF_CAFE_0001);

        let join_0x68 = pkts
            .iter()
            .find_map(|p| match p {
                ClientPacket::FightTeamNotify(p) if p.sub_cmd == 0x02 => Some(p),
                _ => None,
            })
            .expect("FightTeam join (0x68/0x02) must be emitted");
        assert_eq!(13 + join_0x68.body.len(), 0x31);

        assert!(state.handle_script_command(&ScriptHostCommand::SetFullWindow(true), &mut ctx));
        assert!(state.handle_script_command(&ScriptHostCommand::Set3D(true), &mut ctx));
        assert!(state.handle_script_command(&ScriptHostCommand::SwitchScreen, &mut ctx));
        assert!(state.handle_script_command(&ScriptHostCommand::HoldCursor, &mut ctx));
        assert!(state.handle_script_command(&ScriptHostCommand::PrintScreen, &mut ctx));
        assert_eq!(state.client_prefs(), (false, 1, true, 1));

        let metrics = FixedMetrics { per_char: 7 };
        state.tick(&mut ctx, &metrics);
        let mut draw_list = DrawList::default();
        for screen in ctx.shell.screens() {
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
        assert_eq!(draw_list.stats.texts, 0);

        let fallback = ctx
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == ARENA_PANEL_HASH)
            .expect("ARENA_PANEL_HASH fallback open for 3v3 without PAK docs");
        let status_id = fallback.tree.find("WndStatus").expect("WndStatus widget");
        let status_text = fallback
            .tree
            .widget(status_id)
            .unwrap()
            .props
            .get_text("$Text")
            .unwrap()
            .into_owned();
        assert!(status_text.contains("3v3 Arena"), "{status_text}");
        assert!(
            status_text.contains("16045690984503050241"),
            "{status_text}"
        );
    }

    #[test]
    fn arena_present_paks_bind_real_widgets_and_skip_absent_nvn_hashes() {
        let pak_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data\ui.pak");
        let ui_pak = PakArchive::open(&pak_path).expect("open ui.pak");
        for hash in PRESENT_ARENA_HASHES {
            assert!(ui_pak.contains_hash(hash), "present hash 0x{hash:08x}");
            assert!(jx2_ui::load_layout_from_pak(&ui_pak, hash).is_ok());
        }

        let state = ArenaUiState::default();
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        state.load_layouts(&[ui_pak], &mut docs);

        for hash in PRESENT_ARENA_HASHES {
            assert!(
                docs.iter().any(|d| d.hash == hash),
                "PRESENT_ARENA_HASHES entry 0x{hash:08x} must load"
            );
        }
        for hash in ABSENT_NVN_HASHES {
            assert!(
                !docs.iter().any(|d| d.hash == hash),
                "ABSENT_NVN_HASHES entry 0x{hash:08x} must not be loaded"
            );
        }

        let doc_3v3 = docs.iter().find(|d| d.hash == 0x9f39_55e3).unwrap();
        for btn in ["Btn_Status", "Btn_Room"] {
            let sec = doc_3v3.section(btn).expect(btn);
            assert_eq!(sec.parent.as_deref(), Some("HeadPart"), "{btn} parent");
        }
        assert_eq!(
            doc_3v3.section("txt_name").unwrap().class,
            WndClass::WndText
        );

        let doc_xvx_rank = docs.iter().find(|d| d.hash == 0x23ea_02ba).unwrap();
        assert_eq!(
            doc_xvx_rank.section("RankList").unwrap().class,
            WndClass::WndList
        );
        assert_eq!(
            doc_xvx_rank.section("RankScroll").unwrap().class,
            WndClass::WndScrollBar
        );
        assert_eq!(
            doc_xvx_rank.section("txtTitle").unwrap().class,
            WndClass::WndText
        );

        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut session = test_session().expect("test session for PAK client dir");
        let mut state = ArenaUiState::default();
        let metrics = FixedMetrics { per_char: 7 };

        let all_tabs = [
            ArenaTab::GestConvention,
            ArenaTab::GestRankCross,
            ArenaTab::GestRank,
            ArenaTab::GestRankQual,
            ArenaTab::XvX3v3,
            ArenaTab::XvXRank,
            ArenaTab::NvnHall,
            ArenaTab::NvnRoom,
            ArenaTab::FightTeam,
            ArenaTab::FightTeamCreate,
            ArenaTab::FightTeamJoin,
            ArenaTab::FightTeamRank,
            ArenaTab::FightTeamSearch,
        ];

        let script_on =
            |shell: &DawnUiShell, screen_hash: u32, widget_name: &str| -> Option<String> {
                let screen = shell.screens().iter().find(|s| s.hash == screen_hash)?;
                let id = screen.tree.find(widget_name)?;
                screen
                    .tree
                    .widget(id)?
                    .props
                    .get_text("Script")
                    .map(|s| s.into_owned())
            };

        for tab in all_tabs {
            state.active_tab = tab;
            let mut ctx = ParityModuleCtx {
                shell: &mut shell,
                session: &mut session,
                pak_source: None,
                vfs: None,
                audio: None,
                last_cursor: PointI::default(),
                now_ms: 10,
            };
            state.open_active_tab(&mut ctx);
            state.tick(&mut ctx, &metrics);

            let screens = ctx.shell.screens();
            if let Some(parent_hash) = tab.parent_frame_hash() {
                assert!(
                    screens.iter().any(|s| s.hash == parent_hash),
                    "tab {tab:?} must mount parent frame 0x{parent_hash:08x}"
                );
                assert_eq!(screens.len(), 2, "tab {tab:?} parent+child screen count");
            } else {
                assert_eq!(screens.len(), 1, "tab {tab:?} single screen count");
            }

            if matches!(tab, ArenaTab::NvnHall | ArenaTab::NvnRoom) {
                assert!(screens.iter().any(|s| s.hash == ARENA_PANEL_HASH));
                assert!(!screens.iter().any(|s| ABSENT_NVN_HASHES.contains(&s.hash)));
                let fallback = screens.iter().find(|s| s.hash == ARENA_PANEL_HASH).unwrap();
                let mut button_count = 0;
                for w in fallback.tree.arena().iter() {
                    assert!(fallback.tree.find("WndTitle").is_some());
                    assert!(fallback.tree.find("WndStatus").is_some());
                    if matches!(w.class, WndClass::WndLabeledBtn | WndClass::WndButton) {
                        button_count += 1;
                        assert_eq!(w.name.as_ref(), "BtnClose");
                    }
                }
                assert_eq!(button_count, 1);
            } else {
                assert!(
                    screens.iter().any(|s| s.hash == tab.legacy_hash()),
                    "tab {tab:?} must open child layout 0x{:08x}",
                    tab.legacy_hash()
                );
            }

            let mut draw_list = DrawList::default();
            for screen in screens {
                state.draw_screen_overlay(
                    screen,
                    &mut draw_list,
                    (800, 600),
                    ctx.session,
                    PointI::default(),
                    &metrics,
                );
            }
            assert!(
                draw_list.items.is_empty(),
                "tab {tab:?} overlay must be empty"
            );

            match tab {
                ArenaTab::GestConvention => {
                    assert_eq!(
                        script_on(ctx.shell, LEGACY_GEST_FRAME_HASH, "BtnInfoPad_0").as_deref(),
                        Some(format!("{SCRIPT_ARENA_TAB_PREFIX}0").as_str())
                    );
                }
                ArenaTab::XvXRank => {
                    assert_eq!(
                        script_on(ctx.shell, LEGACY_XVX_FRAME_HASH, "btnPage_0").as_deref(),
                        Some(format!("{SCRIPT_ARENA_TAB_PREFIX}2").as_str())
                    );
                }
                ArenaTab::FightTeam => {
                    assert_eq!(
                        script_on(ctx.shell, LEGACY_FIGHT_TEAM_FRAME_HASH, "btnPageTab_1")
                            .as_deref(),
                        Some(format!("{SCRIPT_ARENA_TAB_PREFIX}9").as_str())
                    );
                    let frame = ctx
                        .shell
                        .screens()
                        .iter()
                        .find(|s| s.hash == LEGACY_FIGHT_TEAM_FRAME_HASH)
                        .unwrap();
                    let child_screen = ctx
                        .shell
                        .screens()
                        .iter()
                        .find(|s| s.hash == tab.legacy_hash())
                        .unwrap();
                    let child_root = child_screen
                        .tree
                        .widget(child_screen.root)
                        .unwrap()
                        .absolute;
                    let mut prev_right = i32::MIN;
                    for i in 0..5 {
                        let name = format!("btnPageTab_{i}");
                        let id = frame.tree.find(&name).expect("btnPageTab widget");
                        let rect = frame.tree.widget(id).unwrap().absolute;
                        assert!(
                            rect.x > prev_right,
                            "{name} x={} prev_right={prev_right}",
                            rect.x
                        );
                        prev_right = rect.right();
                    }
                    let last_tab_id = frame.tree.find("btnPageTab_4").unwrap();
                    let last_tab_rect = frame.tree.widget(last_tab_id).unwrap().absolute;
                    assert!(
                        last_tab_rect.bottom() <= child_root.y,
                        "last_tab_rect={last_tab_rect:?} child_root={child_root:?}"
                    );
                }
                ArenaTab::FightTeamCreate => {
                    assert_eq!(
                        script_on(
                            ctx.shell,
                            LEGACY_FIGHT_TEAM_CREATE_HASH,
                            "CreateTeam_btnCreate"
                        )
                        .as_deref(),
                        Some(SCRIPT_ARENA_TEAM_CREATE)
                    );
                }
                ArenaTab::FightTeamJoin => {
                    assert_eq!(
                        script_on(
                            ctx.shell,
                            LEGACY_FIGHT_TEAM_JOIN_HASH,
                            "Applicant_btnConfirm"
                        )
                        .as_deref(),
                        Some(SCRIPT_ARENA_TEAM_JOIN)
                    );
                }
                _ => {}
            }
        }
    }
}
