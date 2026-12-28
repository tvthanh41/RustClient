use jx2_protocol::{C2sNewTongHandler, C2sPkCommand, C2sViewEquip, ClientPacket};

use crate::friends::build_add_friend_relation_packet;
use crate::party::{PartyActionRequest, PartyRoleState};
use crate::view::{FriendActionError, RelationKind};

pub const LABEL_WHISPER: &str = "Mật";
pub const LABEL_PARTY: &str = "Tổ đội";
pub const LABEL_TRADE: &str = "Giao dịch";
pub const LABEL_FOLLOW: &str = "Đi theo";
pub const LABEL_ADD_FRIEND: &str = "Kết bạn";
pub const LABEL_VIEW_EQUIP: &str = "Xem trang bị";
pub const LABEL_GUILD_INVITE: &str = "Mời bang hội";
pub const LABEL_DUEL: &str = "Tỷ võ";
pub const LABEL_BLACKLIST: &str = "Chặn";
pub const LABEL_COPY_NAME: &str = "Sao chép tên";
pub const LABEL_INSPECT_STALL: &str = "Xem sạp";
pub const LABEL_CANCEL: &str = "Hủy";

/// All 11 legacy player context menu actions (`KUiPlayerBar` / `Mouse_Menu`), plus optional stall inspection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtendedPlayerSocialAction {
    Whisper(String),
    InviteParty(PartyActionRequest),
    Trade(u32),
    Follow(u32),
    AddFriend(String),
    ViewEquip(u32),
    GuildInvite(u32),
    Duel(u32),
    Blacklist(String),
    CopyName(String),
    Cancel,
    InspectStall(u32),
}

impl ExtendedPlayerSocialAction {
    #[must_use]
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Whisper(_) => LABEL_WHISPER,
            Self::InviteParty(_) => LABEL_PARTY,
            Self::Trade(_) => LABEL_TRADE,
            Self::Follow(_) => LABEL_FOLLOW,
            Self::AddFriend(_) => LABEL_ADD_FRIEND,
            Self::ViewEquip(_) => LABEL_VIEW_EQUIP,
            Self::GuildInvite(_) => LABEL_GUILD_INVITE,
            Self::Duel(_) => LABEL_DUEL,
            Self::Blacklist(_) => LABEL_BLACKLIST,
            Self::CopyName(_) => LABEL_COPY_NAME,
            Self::Cancel => LABEL_CANCEL,
            Self::InspectStall(_) => LABEL_INSPECT_STALL,
        }
    }
}

#[must_use]
pub fn party_action_for_target(
    role: PartyRoleState,
    target_dw_id: u32,
) -> Option<PartyActionRequest> {
    match role {
        PartyRoleState::Leader => Some(PartyActionRequest::InvitePlayer { target_dw_id }),
        PartyRoleState::Closed => Some(PartyActionRequest::ApplyJoin {
            leader_dw_id: target_dw_id,
        }),
        PartyRoleState::Member | PartyRoleState::Unavailable => None,
    }
}

/// Builds the ordered 11-action player context menu rows, omitting `InviteParty` when `party_action` is `None`.
#[must_use]
pub fn extended_player_social_actions(
    target_dw_id: u32,
    target_name: &str,
    party_action: Option<PartyActionRequest>,
    can_inspect_stall: bool,
) -> Vec<(&'static str, ExtendedPlayerSocialAction)> {
    let mut actions = Vec::with_capacity(12);
    actions.push((
        LABEL_WHISPER,
        ExtendedPlayerSocialAction::Whisper(target_name.to_owned()),
    ));
    if let Some(party_req) = party_action {
        actions.push((
            LABEL_PARTY,
            ExtendedPlayerSocialAction::InviteParty(party_req),
        ));
    }
    actions.push((LABEL_TRADE, ExtendedPlayerSocialAction::Trade(target_dw_id)));
    actions.push((
        LABEL_FOLLOW,
        ExtendedPlayerSocialAction::Follow(target_dw_id),
    ));
    actions.push((
        LABEL_ADD_FRIEND,
        ExtendedPlayerSocialAction::AddFriend(target_name.to_owned()),
    ));
    actions.push((
        LABEL_VIEW_EQUIP,
        ExtendedPlayerSocialAction::ViewEquip(target_dw_id),
    ));
    actions.push((
        LABEL_GUILD_INVITE,
        ExtendedPlayerSocialAction::GuildInvite(target_dw_id),
    ));
    actions.push((LABEL_DUEL, ExtendedPlayerSocialAction::Duel(target_dw_id)));
    actions.push((
        LABEL_BLACKLIST,
        ExtendedPlayerSocialAction::Blacklist(target_name.to_owned()),
    ));
    actions.push((
        LABEL_COPY_NAME,
        ExtendedPlayerSocialAction::CopyName(target_name.to_owned()),
    ));
    if can_inspect_stall {
        actions.push((
            LABEL_INSPECT_STALL,
            ExtendedPlayerSocialAction::InspectStall(target_dw_id),
        ));
    }
    actions.push((LABEL_CANCEL, ExtendedPlayerSocialAction::Cancel));
    actions
}

/// Builds the outbound C2S packet for directly packet-backed [`ExtendedPlayerSocialAction`] variants.
pub fn build_extended_player_social_packet(
    action: &ExtendedPlayerSocialAction,
) -> Result<Option<ClientPacket>, FriendActionError> {
    match action {
        ExtendedPlayerSocialAction::AddFriend(name) => {
            build_add_friend_relation_packet(RelationKind::Friend, name).map(Some)
        }
        ExtendedPlayerSocialAction::ViewEquip(target_npc_id) => {
            Ok(Some(ClientPacket::ViewEquip(C2sViewEquip {
                target_npc_id: *target_npc_id,
            })))
        }
        ExtendedPlayerSocialAction::GuildInvite(target_dw_id) => Ok(Some(
            ClientPacket::NewTongHandler(C2sNewTongHandler::ApplyAddTong {
                param: *target_dw_id,
            }),
        )),
        ExtendedPlayerSocialAction::Duel(target_id) => Ok(Some(ClientPacket::Pk(
            C2sPkCommand::apply_enmity(*target_id as i32, true),
        ))),
        _ => Ok(None),
    }
}

/// Computes a bounded scroll window `start..end` that keeps `selected_index` visible.
#[must_use]
pub fn visible_window_range(
    total: usize,
    selected_index: usize,
    max_visible: usize,
) -> std::ops::Range<usize> {
    if total == 0 || max_visible == 0 {
        return 0..0;
    }
    let count = max_visible.min(total);
    let selected = selected_index.min(total - 1);
    let start = if selected < count {
        0
    } else {
        selected + 1 - count
    };
    start..(start + count)
}
