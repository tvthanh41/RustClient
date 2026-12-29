use super::*;
use jx2_social::{PartyMemberView, PartyPanelView, PartyRoleState};
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{parse_layout, DawnUiShell, DrawList, LayoutLoader, PointI};

#[test]
fn team_vital_fill_width_matches_legacy_paint_bar_math() {
    assert_eq!(team_vital_fill_width(0, 58), 0);
    assert_eq!(team_vital_fill_width(5, 58), 19);
    assert_eq!(team_vital_fill_width(10, 58), 38);
    assert_eq!(team_vital_fill_width(15, 58), 58);
    assert_eq!(team_vital_fill_width(99, 58), 58);
}

#[test]
fn party_hud_menu_opens_draws_and_dispatches_leader_actions() {
    let hud_doc = prepare_legacy_party_hud_layout(&parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=5\nTop=36\nWidth=126\nHeight=228\n[imgRole1]\n._WndType=WndImage\n._Parent=Main\nLeft=0\nTop=6\nWidth=97\nHeight=26\n",
        LEGACY_PARTY_HUD_HASH,
    ));
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![hud_doc]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open_full(LEGACY_PARTY_HUD_HASH, false, false));

    let member = PartyMemberView {
        slot: 1,
        dw_id: 2002,
        name: "MateTwo".to_owned(),
        is_leader: false,
        online: true,
        camp: 1,
        attr: 0,
        route: 3,
        blood_step: 10,
        mana_step: 8,
        level: Some(60),
        map_id: 100,
        pos_x: 10,
        pos_y: 20,
    };
    let view = PartyPanelView {
        role: PartyRoleState::Leader,
        leader_id: 1001,
        loot_mode: 0,
        members: vec![member.clone()],
        nearby_players: Vec::new(),
        pending_invites: Vec::new(),
        pending_applies: Vec::new(),
        reject_invites: false,
        team_flag_0x40: false,
        last_notice: None,
    };
    let mut ui = PartyUiState::default();
    assert_eq!(
        handle_party_hud_menu_click(
            &shell,
            &view,
            &view.members,
            Some(1001),
            PointI::new(20, 50),
            &mut ui,
        ),
        Some(PartyHudMenuAction::Opened)
    );
    assert_eq!(ui.hud_menu_member_dw_id, Some(2002));

    let mut list = DrawList::default();
    draw_party_hud_menu_overlay(&shell, &mut list, (800, 600), &view, &ui);
    let kick_cmd = list
        .texts()
        .find(|t| t.text.as_ref() == "Kick")
        .expect("Leader menu must show Kick");
    assert_eq!(
        handle_party_hud_menu_click(
            &shell,
            &view,
            &view.members,
            Some(1001),
            kick_cmd.rect.center(),
            &mut ui,
        ),
        Some(PartyHudMenuAction::KickMember(2002))
    );
    assert_eq!(ui.hud_menu_member_dw_id, None);
}

#[test]
fn legacy_party_scroll_buttons_and_btn_help_update_state() {
    let party_doc = prepare_legacy_party_layout(&parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=1\nTop=55\nWidth=285\nHeight=386\n\
[ListNearby]\n._WndType=WndText\n._Parent=Main\nLeft=23\nTop=58\nWidth=98\nHeight=222\n\
[ScrollUp]\n._WndType=WndButton\n._Parent=Main\nLeft=125\nTop=58\nWidth=16\nHeight=16\n\
[ScrollDown]\n._WndType=WndButton\n._Parent=Main\nLeft=125\nTop=264\nWidth=16\nHeight=16\n\
[ScrollNearby_Btn]\n._WndType=WndButton\n._Parent=Main\nLeft=125\nTop=80\nWidth=16\nHeight=40\n\
[BtnHelp]\n._WndType=WndButton\n._Parent=Main\nLeft=250\nTop=8\nWidth=20\nHeight=20\n",
        LEGACY_PARTY_PANEL_HASH,
    ));
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![party_doc]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_PARTY_PANEL_HASH));
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_PARTY_PANEL_HASH)
    {
        bind_legacy_party_widgets(screen, |_| true);
    }

    let nearby_players = (0..12)
        .map(|i| jx2_social::NearbyPlayerView {
            dw_id: 500 + i,
            name: format!("Nearby{i:02}"),
        })
        .collect();
    let view = PartyPanelView {
        role: PartyRoleState::Closed,
        nearby_players,
        ..Default::default()
    };
    let mut ui = PartyUiState::default();

    // ScrollDown increments nearby_scroll and scrolls ListNearby window.
    assert_eq!(
        handle_party_click(&shell, &view, PointI::new(134, 327), &mut ui),
        Some(PartyClickOutcome::Consumed)
    );
    assert_eq!(ui.nearby_scroll, 1);

    // ScrollUp decrements nearby_scroll back to 0.
    assert_eq!(
        handle_party_click(&shell, &view, PointI::new(134, 121), &mut ui),
        Some(PartyClickOutcome::Consumed)
    );
    assert_eq!(ui.nearby_scroll, 0);

    // Clicking lower half of ScrollNearby_Btn advances scroll.
    assert_eq!(
        handle_party_click(&shell, &view, PointI::new(134, 165), &mut ui),
        Some(PartyClickOutcome::Consumed)
    );
    assert_eq!(ui.nearby_scroll, 1);

    // BtnHelp toggles help_open.
    assert_eq!(
        handle_party_click(&shell, &view, PointI::new(261, 73), &mut ui),
        Some(PartyClickOutcome::Consumed)
    );
    assert!(ui.help_open);

    // Clamped ScrollUp when ui.nearby_scroll > max_nearby_scroll steps down from max_nearby_scroll.
    ui.nearby_scroll = 99;
    assert_eq!(
        handle_party_click(&shell, &view, PointI::new(134, 121), &mut ui),
        Some(PartyClickOutcome::Consumed)
    );
    assert_eq!(
        ui.nearby_scroll,
        view.nearby_players
            .len()
            .saturating_sub(MAX_VISIBLE_NEARBY)
            .saturating_sub(1)
    );
}

#[test]
fn synthetic_party_nearby_scroll_clamps_draw_and_click_selection() {
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![party_panel_layout()]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(PARTY_PANEL_HASH));
    let nearby_players = (0..10)
        .map(|i| jx2_social::NearbyPlayerView {
            dw_id: 700 + i,
            name: format!("SynNearby{i:02}"),
        })
        .collect();
    let view = PartyPanelView {
        role: PartyRoleState::Closed,
        nearby_players,
        ..Default::default()
    };
    let mut ui = PartyUiState {
        nearby_scroll: 99,
        ..Default::default()
    };
    let screen = shell
        .screens()
        .iter()
        .find(|s| s.hash == PARTY_PANEL_HASH)
        .unwrap();
    let mut list = DrawList::default();
    draw_party_overlay(screen, &mut list, (800, 600), &view, &ui);
    let expected_first = &view.nearby_players[10 - MAX_VISIBLE_NEARBY];
    let first_row = list
        .texts()
        .find(|t| t.text.as_ref() == expected_first.name)
        .expect("clamped nearby scroll must render shifted first visible row");
    assert_eq!(
        handle_party_click(&shell, &view, first_row.rect.center(), &mut ui),
        Some(PartyClickOutcome::Consumed)
    );
    assert_eq!(ui.selected_nearby_dw_id, Some(expected_first.dw_id));
}
