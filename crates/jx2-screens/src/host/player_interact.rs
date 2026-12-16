use std::sync::Arc;

use jx2_app::GameSession;
use jx2_render::{IsometricCamera, WorldMpsCoord};
pub(crate) use jx2_social::party_action_for_target;
#[allow(unused_imports)]
use jx2_social::{
    build_extended_player_social_packet, extended_player_social_actions,
    ExtendedPlayerSocialAction, PartyActionRequest, LABEL_INSPECT_STALL, LABEL_PARTY, LABEL_TRADE,
    LABEL_WHISPER,
};
use jx2_ui::render::append_solid_box;
use jx2_ui::{DrawItem, DrawList, PointI, RectI, SpriteKey, UiQuad, UiTextCmd, WidgetId};
use jx2_world::{
    build_overhead_with_offset, EntityVisibility, NpcDoing, NpcKind, VisibilityOutcome,
};

pub const PLAYER_SOCIAL_MENU_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 10);

const PLAYER_BODY_HIT_WIDTH: i32 = 24;
const PLAYER_BODY_HIT_HEIGHT: i32 = 56;
const PLAYER_BODY_HIT_FOOT_MARGIN: i32 = 8;

const MENU_WIDTH: i32 = 128;
const MENU_PADDING: i32 = 4;
const MENU_HEADER_HEIGHT: i32 = 20;
const MENU_ROW_HEIGHT: i32 = 22;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PlayerSocialMenuState {
    pub target_dw_id: u32,
    pub target_name: String,
    pub anchor: PointI,
    pub can_inspect_stall: bool,
    pub party_action: Option<PartyActionRequest>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PlayerSocialAction {
    Whisper(String),
    Party(PartyActionRequest),
    InviteTrade(u32),
    InspectStall(u32),
}

/// Extended 11-action right-click player context menu state (`KUiPlayerBar` / `Mouse_Menu`).
// TODO(FEAT-23-STAGE2): merge into `host.rs` (`4786`, `8749`) once `PlayerSocialMenuState` cutover is approved.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExtendedPlayerSocialMenuState {
    pub target_dw_id: u32,
    pub target_name: String,
    pub anchor: PointI,
    pub can_inspect_stall: bool,
    pub party_action: Option<PartyActionRequest>,
}

#[allow(dead_code)]
impl ExtendedPlayerSocialMenuState {
    #[must_use]
    pub(crate) fn from_base(base: &PlayerSocialMenuState) -> Self {
        Self {
            target_dw_id: base.target_dw_id,
            target_name: base.target_name.clone(),
            anchor: base.anchor,
            can_inspect_stall: base.can_inspect_stall,
            party_action: base.party_action,
        }
    }
}

/// Picks a non-local stalling player's overhead banner hit-box at `cursor` (`0x0067681e..0x0067687c`).
#[must_use]
pub(crate) fn pick_world_stall_banner(
    session: &GameSession,
    camera: &IsometricCamera,
    cursor: PointI,
) -> Option<u32> {
    let mut best: Option<(u32, i64)> = None;
    for (key, entity) in session.sim.world.active_entities() {
        let offset = session.reconciler.offset(entity.dw_id);
        let Some(overlay) = build_overhead_with_offset(
            &session.sim.world,
            key,
            camera,
            &session.sim.palette,
            &session.sim.overhead_options,
            offset,
        ) else {
            continue;
        };
        let Some(hit) = overlay.stall_banner_hit else {
            continue;
        };
        if !hit.contains(cursor.x, cursor.y) {
            continue;
        }
        let cx = i64::from(hit.left + hit.right) / 2;
        let cy = i64::from(hit.top + hit.bottom) / 2;
        let dx = i64::from(cursor.x) - cx;
        let dy = i64::from(cursor.y) - cy;
        let dist_sq = dx * dx + dy * dy;
        let is_better = match best {
            None => true,
            Some((best_id, best_dist)) => {
                dist_sq < best_dist || (dist_sq == best_dist && hit.seller_dw_id < best_id)
            }
        };
        if is_better {
            best = Some((hit.seller_dw_id, dist_sq));
        }
    }
    best.map(|(seller_dw_id, _)| seller_dw_id)
}

/// Picks a live, visible, non-local `NpcKind::Player` using a `24x56` px body hit rect (`0x00676760`).
#[must_use]
pub(crate) fn pick_world_other_player(
    session: &GameSession,
    camera: &IsometricCamera,
    cursor: PointI,
) -> Option<(u32, String, bool)> {
    let world = &session.sim.world;
    let local_key = world.local_player;
    let mut best: Option<(u32, String, bool, i64)> = None;
    for (key, entity) in world.active_entities() {
        if Some(key) == local_key
            || entity.kind != NpcKind::Player
            || matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse)
        {
            continue;
        }
        if !matches!(
            world.evaluate_visibility(key),
            VisibilityOutcome::Decided(EntityVisibility { model: true, .. })
        ) {
            continue;
        }
        let pos = entity.mps_pos();
        let offset = session.reconciler.offset(entity.dw_id);
        let dx = if offset.0.is_finite() {
            offset.0.round() as i32
        } else {
            0
        };
        let dy = if offset.1.is_finite() {
            offset.1.round() as i32
        } else {
            0
        };
        let screen = camera.world_to_screen(WorldMpsCoord::new(
            pos.x.saturating_add(dx),
            pos.y.saturating_add(dy),
            entity.map_z,
        ));
        let cx = screen.x.round() as i32;
        let cy = screen.y.round() as i32;
        let rect = RectI::new(
            cx - PLAYER_BODY_HIT_WIDTH / 2,
            cy - (PLAYER_BODY_HIT_HEIGHT - PLAYER_BODY_HIT_FOOT_MARGIN),
            PLAYER_BODY_HIT_WIDTH,
            PLAYER_BODY_HIT_HEIGHT,
        );
        if !rect.contains(cursor) {
            continue;
        }
        let center = rect.center();
        let dx = i64::from(cursor.x - center.x);
        let dy = i64::from(cursor.y - center.y);
        let dist_sq = dx * dx + dy * dy;
        let is_better = match &best {
            None => true,
            Some((best_id, _, _, best_dist)) => {
                dist_sq < *best_dist || (dist_sq == *best_dist && entity.dw_id < *best_id)
            }
        };
        if is_better {
            best = Some((
                entity.dw_id,
                entity.name.clone(),
                entity.stall_state != 0,
                dist_sq,
            ));
        }
    }
    best.map(|(dw_id, name, can_inspect_stall, _)| (dw_id, name, can_inspect_stall))
}

struct MenuLayout<A> {
    panel: RectI,
    header: RectI,
    rows: Vec<(&'static str, A, RectI)>,
}

fn build_menu_layout<A>(
    anchor: PointI,
    viewport: (i32, i32),
    actions: Vec<(&'static str, A)>,
) -> MenuLayout<A> {
    let total_height =
        MENU_PADDING * 2 + MENU_HEADER_HEIGHT + (actions.len() as i32) * MENU_ROW_HEIGHT;
    let vw = viewport.0.max(1);
    let vh = viewport.1.max(1);
    let x = anchor.x.clamp(0, (vw - MENU_WIDTH).max(0));
    let y = anchor.y.clamp(0, (vh - total_height).max(0));
    let panel = RectI::new(x, y, MENU_WIDTH, total_height);
    let inner_x = panel.x + MENU_PADDING;
    let inner_w = panel.width - MENU_PADDING * 2;
    let header = RectI::new(inner_x, panel.y + MENU_PADDING, inner_w, MENU_HEADER_HEIGHT);
    let rows = actions
        .into_iter()
        .enumerate()
        .map(|(idx, (label, action))| {
            let row_y = header.y + header.height + (idx as i32) * MENU_ROW_HEIGHT;
            (
                label,
                action,
                RectI::new(inner_x, row_y, inner_w, MENU_ROW_HEIGHT),
            )
        })
        .collect();
    MenuLayout {
        panel,
        header,
        rows,
    }
}

fn menu_layout(
    state: &PlayerSocialMenuState,
    viewport: (i32, i32),
) -> MenuLayout<PlayerSocialAction> {
    let mut actions: Vec<(&'static str, PlayerSocialAction)> = Vec::with_capacity(4);
    actions.push((
        LABEL_WHISPER,
        PlayerSocialAction::Whisper(state.target_name.clone()),
    ));
    if let Some(req) = state.party_action {
        actions.push((LABEL_PARTY, PlayerSocialAction::Party(req)));
    }
    actions.push((
        LABEL_TRADE,
        PlayerSocialAction::InviteTrade(state.target_dw_id),
    ));
    if state.can_inspect_stall {
        actions.push((
            LABEL_INSPECT_STALL,
            PlayerSocialAction::InspectStall(state.target_dw_id),
        ));
    }
    build_menu_layout(state.anchor, viewport, actions)
}

#[allow(dead_code)]
fn extended_menu_layout(
    state: &ExtendedPlayerSocialMenuState,
    viewport: (i32, i32),
) -> MenuLayout<ExtendedPlayerSocialAction> {
    let actions = extended_player_social_actions(
        state.target_dw_id,
        &state.target_name,
        state.party_action,
        state.can_inspect_stall,
    );
    build_menu_layout(state.anchor, viewport, actions)
}

fn draw_menu_layout<A>(
    list: &mut DrawList,
    viewport: (i32, i32),
    target_name: &str,
    layout: MenuLayout<A>,
) {
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let panel_clip = layout.panel.intersect(&viewport_rect);
    if panel_clip.is_empty() {
        return;
    }

    append_solid_box(
        list,
        PLAYER_SOCIAL_MENU_DRAW_TAG,
        layout.panel,
        [18, 22, 28, 236],
        [184, 152, 92, 240],
        panel_clip,
    );

    let header_clip = layout.header.intersect(&panel_clip);
    if !header_clip.is_empty() && !target_name.is_empty() {
        list.items.push(DrawItem::Text(UiTextCmd {
            widget: PLAYER_SOCIAL_MENU_DRAW_TAG,
            text: Arc::from(target_name),
            font: 12,
            color: [255, 224, 128],
            border: Some([16, 12, 8]),
            rect: layout.header,
            h_align: 1,
            v_align: 1,
            multiline: false,
            row_space: 0,
            scissor: header_clip,
        }));
        list.stats.texts += 1;
    }

    for (label, _, row_rect) in layout.rows {
        let row_clip = row_rect.intersect(&panel_clip);
        if row_clip.is_empty() {
            continue;
        }
        list.items.push(DrawItem::Quad(UiQuad {
            widget: PLAYER_SOCIAL_MENU_DRAW_TAG,
            key: SpriteKey::SOLID,
            dst: RectI::new(
                row_rect.x,
                row_rect.y + 1,
                row_rect.width,
                (row_rect.height - 2).max(1),
            ),
            tint: [34, 40, 50, 220],
            scissor: row_clip,
            stretch: true,
            src: None,
        }));
        list.stats.quads += 1;
        list.items.push(DrawItem::Text(UiTextCmd {
            widget: PLAYER_SOCIAL_MENU_DRAW_TAG,
            text: Arc::from(label),
            font: 12,
            color: [238, 238, 238],
            border: None,
            rect: row_rect,
            h_align: 1,
            v_align: 1,
            multiline: false,
            row_space: 0,
            scissor: row_clip,
        }));
        list.stats.texts += 1;
    }
}

pub(crate) fn draw_player_social_menu(
    list: &mut DrawList,
    viewport: (i32, i32),
    state: &PlayerSocialMenuState,
) {
    draw_menu_layout(
        list,
        viewport,
        &state.target_name,
        menu_layout(state, viewport),
    );
}

#[must_use]
pub(crate) fn hit_player_social_menu(
    state: &PlayerSocialMenuState,
    viewport: (i32, i32),
    cursor: PointI,
) -> Option<PlayerSocialAction> {
    let layout = menu_layout(state, viewport);
    layout
        .rows
        .into_iter()
        .find_map(|(_, action, row_rect)| row_rect.contains(cursor).then_some(action))
}

// TODO(FEAT-23-STAGE2): wire extended 11-action menu into `host.rs`.
#[allow(dead_code)]
pub(crate) fn draw_extended_player_social_menu(
    list: &mut DrawList,
    viewport: (i32, i32),
    state: &ExtendedPlayerSocialMenuState,
) {
    draw_menu_layout(
        list,
        viewport,
        &state.target_name,
        extended_menu_layout(state, viewport),
    );
}

// TODO(FEAT-23-STAGE2): wire extended 11-action menu hit-test into `host.rs`.
#[allow(dead_code)]
#[must_use]
pub(crate) fn hit_extended_player_social_menu(
    state: &ExtendedPlayerSocialMenuState,
    viewport: (i32, i32),
    cursor: PointI,
) -> Option<ExtendedPlayerSocialAction> {
    let layout = extended_menu_layout(state, viewport);
    layout
        .rows
        .into_iter()
        .find_map(|(_, action, row_rect)| row_rect.contains(cursor).then_some(action))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_protocol::{C2sNewTongHandler, C2sPkCommand, C2sViewEquip, ClientPacket};
    use jx2_social::{
        PartyRoleState, LABEL_ADD_FRIEND, LABEL_BLACKLIST, LABEL_CANCEL, LABEL_COPY_NAME,
        LABEL_DUEL, LABEL_FOLLOW, LABEL_GUILD_INVITE, LABEL_VIEW_EQUIP,
    };

    #[test]
    fn party_action_follows_role_contract() {
        assert_eq!(
            party_action_for_target(PartyRoleState::Leader, 202),
            Some(PartyActionRequest::InvitePlayer { target_dw_id: 202 })
        );
        assert_eq!(
            party_action_for_target(PartyRoleState::Closed, 202),
            Some(PartyActionRequest::ApplyJoin { leader_dw_id: 202 })
        );
        assert_eq!(party_action_for_target(PartyRoleState::Member, 202), None);
        assert_eq!(
            party_action_for_target(PartyRoleState::Unavailable, 202),
            None
        );
    }

    #[test]
    fn draw_and_hit_share_single_geometry_including_optional_rows_and_clamping() {
        let full_menu = PlayerSocialMenuState {
            target_dw_id: 202,
            target_name: "SellerB".to_string(),
            anchor: PointI::new(790, 590),
            can_inspect_stall: true,
            party_action: Some(PartyActionRequest::InvitePlayer { target_dw_id: 202 }),
        };
        let mut dl = DrawList::default();
        draw_player_social_menu(&mut dl, (800, 600), &full_menu);

        let expected = [
            (LABEL_WHISPER, PlayerSocialAction::Whisper("SellerB".into())),
            (
                LABEL_PARTY,
                PlayerSocialAction::Party(PartyActionRequest::InvitePlayer { target_dw_id: 202 }),
            ),
            (LABEL_TRADE, PlayerSocialAction::InviteTrade(202)),
            (LABEL_INSPECT_STALL, PlayerSocialAction::InspectStall(202)),
        ];
        for (label, expected_action) in expected {
            let cmd = dl
                .texts()
                .find(|t| t.widget == PLAYER_SOCIAL_MENU_DRAW_TAG && t.text.as_ref() == label)
                .unwrap_or_else(|| panic!("missing menu label {label}"));
            assert_eq!(
                hit_player_social_menu(&full_menu, (800, 600), cmd.rect.center()),
                Some(expected_action)
            );
        }
        assert_eq!(
            hit_player_social_menu(&full_menu, (800, 600), PointI::new(0, 0)),
            None
        );

        let reduced_menu = PlayerSocialMenuState {
            target_dw_id: 202,
            target_name: "MemberB".to_string(),
            anchor: PointI::new(100, 100),
            can_inspect_stall: false,
            party_action: None,
        };
        let mut reduced_dl = DrawList::default();
        draw_player_social_menu(&mut reduced_dl, (800, 600), &reduced_menu);
        let labels: Vec<&str> = reduced_dl
            .texts()
            .filter(|t| t.widget == PLAYER_SOCIAL_MENU_DRAW_TAG)
            .map(|t| t.text.as_ref())
            .collect();
        assert!(labels.contains(&LABEL_WHISPER));
        assert!(labels.contains(&LABEL_TRADE));
        assert!(!labels.contains(&LABEL_PARTY));
        assert!(!labels.contains(&LABEL_INSPECT_STALL));
    }

    #[test]
    fn extended_11_action_menu_draws_hits_and_builds_packets() {
        let base = PlayerSocialMenuState {
            target_dw_id: 777,
            target_name: "KiemKhach".to_owned(),
            anchor: PointI::new(790, 590),
            can_inspect_stall: false,
            party_action: Some(PartyActionRequest::InvitePlayer { target_dw_id: 777 }),
        };
        let ext = ExtendedPlayerSocialMenuState::from_base(&base);
        let mut dl = DrawList::default();
        draw_extended_player_social_menu(&mut dl, (800, 600), &ext);

        let expected = [
            (
                LABEL_WHISPER,
                ExtendedPlayerSocialAction::Whisper("KiemKhach".into()),
            ),
            (
                LABEL_PARTY,
                ExtendedPlayerSocialAction::InviteParty(PartyActionRequest::InvitePlayer {
                    target_dw_id: 777,
                }),
            ),
            (LABEL_TRADE, ExtendedPlayerSocialAction::Trade(777)),
            (LABEL_FOLLOW, ExtendedPlayerSocialAction::Follow(777)),
            (
                LABEL_ADD_FRIEND,
                ExtendedPlayerSocialAction::AddFriend("KiemKhach".into()),
            ),
            (LABEL_VIEW_EQUIP, ExtendedPlayerSocialAction::ViewEquip(777)),
            (
                LABEL_GUILD_INVITE,
                ExtendedPlayerSocialAction::GuildInvite(777),
            ),
            (LABEL_DUEL, ExtendedPlayerSocialAction::Duel(777)),
            (
                LABEL_BLACKLIST,
                ExtendedPlayerSocialAction::Blacklist("KiemKhach".into()),
            ),
            (
                LABEL_COPY_NAME,
                ExtendedPlayerSocialAction::CopyName("KiemKhach".into()),
            ),
            (LABEL_CANCEL, ExtendedPlayerSocialAction::Cancel),
        ];
        assert_eq!(expected.len(), 11);
        for (label, expected_action) in expected {
            let cmd = dl
                .texts()
                .find(|t| t.widget == PLAYER_SOCIAL_MENU_DRAW_TAG && t.text.as_ref() == label)
                .unwrap_or_else(|| panic!("missing extended menu label {label}"));
            assert_eq!(
                hit_extended_player_social_menu(&ext, (800, 600), cmd.rect.center()),
                Some(expected_action)
            );
        }

        let friend_pkt = build_extended_player_social_packet(
            &ExtendedPlayerSocialAction::AddFriend("KiemKhach".into()),
        )
        .unwrap()
        .unwrap();
        assert!(matches!(
            friend_pkt,
            ClientPacket::RawUnknown { opcode: 0x72, .. }
        ));

        let equip_pkt =
            build_extended_player_social_packet(&ExtendedPlayerSocialAction::ViewEquip(777))
                .unwrap()
                .unwrap();
        assert_eq!(
            equip_pkt,
            ClientPacket::ViewEquip(C2sViewEquip { target_npc_id: 777 })
        );

        let guild_pkt =
            build_extended_player_social_packet(&ExtendedPlayerSocialAction::GuildInvite(777))
                .unwrap()
                .unwrap();
        assert_eq!(
            guild_pkt,
            ClientPacket::NewTongHandler(C2sNewTongHandler::Sub07 { param: 777 })
        );

        let duel_pkt = build_extended_player_social_packet(&ExtendedPlayerSocialAction::Duel(777))
            .unwrap()
            .unwrap();
        assert_eq!(
            duel_pkt,
            ClientPacket::Pk(C2sPkCommand::apply_enmity(777, true))
        );

        assert_eq!(
            build_extended_player_social_packet(&ExtendedPlayerSocialAction::Cancel).unwrap(),
            None
        );

        // Member / Unavailable (`party_action: None`) must not fabricate InviteParty.
        let non_leader = ExtendedPlayerSocialMenuState {
            party_action: None,
            ..ext
        };
        let mut non_leader_dl = DrawList::default();
        draw_extended_player_social_menu(&mut non_leader_dl, (800, 600), &non_leader);
        assert!(!non_leader_dl
            .texts()
            .any(|t| t.widget == PLAYER_SOCIAL_MENU_DRAW_TAG && t.text.as_ref() == LABEL_PARTY));
    }
}
