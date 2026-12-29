use jx2_social::{PartyActionError, PartyActionRequest};
use jx2_ui::{PointI, RectI, WidgetId};

mod hud;
mod hud_menu;
mod layout;
mod panel_legacy;
mod panel_synthetic;
#[cfg(test)]
mod tests;

#[allow(unused_imports)]
pub(crate) use hud::team_vital_fill_width;
pub(crate) use hud::{
    draw_legacy_party_hud_overlay, draw_party_hud, draw_party_hud_tooltip_overlay,
    hit_party_hud_member,
};
#[allow(unused_imports)]
// U-24-1 orphaned re-exports retained for pre-split `host::party` surface parity.
pub(crate) use hud_menu::{
    draw_party_hud_menu_overlay, handle_party_hud_menu_click, open_party_hud_menu,
    PartyHudMenuAction,
};
pub(crate) use layout::{
    bind_legacy_party_widgets, party_panel_layout, prepare_legacy_party_hud_layout,
    prepare_legacy_party_layout, sync_legacy_party_widgets,
};
pub(crate) use panel_synthetic::{draw_party_overlay, handle_party_click, handle_party_scroll};

pub(crate) const PARTY_PANEL_HASH: u32 = 0x4A58_350D;
pub const LEGACY_PARTY_PANEL_HASH: u32 = 0xff78_f807;
pub const LEGACY_PARTY_HUD_HASH: u32 = 0x0fd3_76e4;
pub(crate) const SCRIPT_PARTY_CLOSE: &str = "PartyClose()";

pub(crate) const fn is_party_panel_hash(hash: u32) -> bool {
    matches!(hash, PARTY_PANEL_HASH | LEGACY_PARTY_PANEL_HASH)
}

pub const PARTY_HUD_TOOLTIP_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 9);

const MAX_VISIBLE_MEMBERS: usize = 8;
const MAX_VISIBLE_NEARBY: usize = 8;
const ROW_HEIGHT: i32 = 16;

const HEADER_Y_OFFSET: i32 = 34;
const LIST_Y_OFFSET: i32 = 52;
const MEMBER_X_OFFSET: i32 = 12;
const MEMBER_WIDTH: i32 = 216;
const NEARBY_X_OFFSET: i32 = 240;
const NEARBY_WIDTH: i32 = 208;

const PROMPT_Y_OFFSET: i32 = 184;
const PROMPT_HEIGHT: i32 = 22;
const PROMPT_ACCEPT_X: i32 = 312;
const PROMPT_ACCEPT_W: i32 = 64;
const PROMPT_DECLINE_X: i32 = 382;
const PROMPT_DECLINE_W: i32 = 66;

const LOOT_Y_OFFSET: i32 = 214;
const LOOT_HEIGHT: i32 = 22;

const BTN_ROW1_Y_OFFSET: i32 = 242;
const BTN_ROW2_Y_OFFSET: i32 = 272;
const BTN_HEIGHT: i32 = 24;

const NOTICE_Y_OFFSET: i32 = 302;
const BANNER_Y_OFFSET: i32 = 318;
#[derive(Debug, Default)]
pub(crate) struct PartyUiState {
    pub selected_member_dw_id: Option<u32>,
    pub selected_nearby_dw_id: Option<u32>,
    pub status_banner: Option<String>,
    // TODO(FEAT-23-STAGE2): wire KUiTeamOverview click-menu into host.rs.
    pub nearby_scroll: usize,
    pub help_open: bool,
    #[allow(dead_code)]
    pub hud_menu_member_dw_id: Option<u32>,
    #[allow(dead_code)]
    pub hud_menu_member_name: Option<String>,
    #[allow(dead_code)]
    pub hud_menu_anchor: Option<PointI>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PartyClickOutcome {
    Consumed,
    Action(PartyActionRequest),
    InviteTrade(u32),
    InspectStall(u32),
}

pub(super) enum ButtonTarget {
    Action(PartyActionRequest),
    InviteTrade(u32),
    InspectStall(u32),
    MissingMember,
    MissingNearby,
}

pub(super) struct PartyButton {
    pub(super) label: String,
    pub(super) target: ButtonTarget,
    pub(super) active: bool,
    pub(super) rect: RectI,
    pub(super) scissor: RectI,
}

pub(super) struct RowRect<'a, T> {
    pub(super) item: &'a T,
    pub(super) rect: RectI,
    pub(super) scissor: RectI,
}

pub(super) enum PromptKind {
    Invite(u32),
    Apply(u32),
}

pub(super) struct ActivePrompt {
    pub(super) kind: PromptKind,
    pub(super) label: String,
    pub(super) text_rect: RectI,
    pub(super) text_clip: RectI,
    pub(super) accept_rect: RectI,
    pub(super) accept_clip: RectI,
    pub(super) decline_rect: RectI,
    pub(super) decline_clip: RectI,
}

pub(crate) fn format_party_error(err: PartyActionError) -> String {
    match err {
        PartyActionError::Disconnected => "Disconnected: cannot send party command".to_owned(),
        PartyActionError::RosterUnavailable => "Party roster unavailable".to_owned(),
        PartyActionError::CreateBlocked => "Cannot create party here".to_owned(),
        PartyActionError::NotLeader => "Only the party leader can do that".to_owned(),
        PartyActionError::NotInParty => "Not currently in a party".to_owned(),
        PartyActionError::AlreadyInParty => "Already in a party".to_owned(),
        PartyActionError::InvalidTarget => "Invalid party target".to_owned(),
        PartyActionError::InvalidLootMode => "Invalid loot mode".to_owned(),
    }
}
