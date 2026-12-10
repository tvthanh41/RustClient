#[allow(dead_code)]
mod economy_legacy_common;

use economy_legacy_common::{
    click_point_no_tick, click_widget, enter_legacy_economy_world, legacy_data_dir, press_key,
};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_screens::host::{
    ScreenHost, LEGACY_CHAT_PANEL_HASH, LEGACY_F11_QUEST_FRAME_HASH, LEGACY_F5_FRAME_HASH,
    LEGACY_GATHER_PROGRESS_HASH, LEGACY_INTERACTIVE_BAR_HASH, LEGACY_MINIMAP_HASH,
    LEGACY_PARTY_HUD_HASH, LEGACY_QUICKBAR_HASH, LEGACY_ROLE_STATUS_HASH, LEGACY_SKILL_BAR_HASH,
    LEGACY_SYSTEM_STATUS_HASH,
};
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{
    parse_layout, DawnUiShell, LayoutLoader, MouseButton, PointI, ScreenLayer, UiEvent,
    LEGACY_F3_FRAME_HASH, LEGACY_F4_INVENTORY_HASH,
};

fn z_order(host: &ScreenHost, hash: u32) -> usize {
    host.shell()
        .screens()
        .iter()
        .position(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("expected screen 0x{hash:08x} to be open"))
}

fn assert_hud_partition_invariant(shell: &DawnUiShell) {
    let mut seen_non_hud = false;
    for screen in shell.screens() {
        assert_eq!(
            screen.modal,
            screen.layer == ScreenLayer::Modal,
            "OpenScreen.modal must stay synced with OpenScreen.layer for 0x{:08x}",
            screen.hash
        );
        if screen.layer == ScreenLayer::Hud {
            assert!(
                !seen_non_hud,
                "Hud screen 0x{:08x} found above a non-Hud screen",
                screen.hash
            );
        } else {
            seen_non_hud = true;
        }
    }
}

fn find_unobstructed_point(
    host: &ScreenHost,
    hud_hash: u32,
    widget_candidates: &[&str],
    blocking_hash: u32,
) -> Option<PointI> {
    let hud = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hud_hash)
        .unwrap_or_else(|| panic!("HUD 0x{hud_hash:08x} not open"));
    let blocker = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == blocking_hash)
        .unwrap_or_else(|| panic!("window 0x{blocking_hash:08x} not open"));
    let mut ids = Vec::new();
    for name in widget_candidates {
        if let Some(id) = hud.tree.find(name) {
            ids.push(id);
        }
    }
    ids.push(hud.root);
    for widget in hud.tree.arena().iter() {
        if !ids.contains(&widget.id) {
            ids.push(widget.id);
        }
    }
    for id in ids {
        let Some(rect) = hud.tree.widget(id).map(|w| w.absolute) else {
            continue;
        };
        if rect.is_empty() {
            continue;
        }
        let candidates = [
            rect.center(),
            PointI::new(rect.right() - 4, rect.bottom() - 4),
            PointI::new(rect.x + 4, rect.y + 4),
            PointI::new(rect.right() - 4, rect.y + 4),
            PointI::new(rect.x + 4, rect.bottom() - 4),
        ];
        if let Some(pt) = candidates
            .into_iter()
            .find(|&pt| hud.tree.hit_test(pt).is_some() && blocker.tree.hit_test(pt).is_none())
        {
            return Some(pt);
        }
    }
    None
}

#[test]
fn persistent_huds_open_in_hud_layer_strictly_below_f3_f4_f5_f11() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping HUD z-order layering test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    let expected_huds = [
        LEGACY_MINIMAP_HASH,
        LEGACY_CHAT_PANEL_HASH,
        LEGACY_ROLE_STATUS_HASH,
        LEGACY_SKILL_BAR_HASH,
        LEGACY_INTERACTIVE_BAR_HASH,
        LEGACY_SYSTEM_STATUS_HASH,
        LEGACY_QUICKBAR_HASH,
        LEGACY_GATHER_PROGRESS_HASH,
        LEGACY_PARTY_HUD_HASH,
    ];
    for hash in expected_huds {
        let screen = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .unwrap_or_else(|| panic!("persistent HUD 0x{hash:08x} should be open"));
        assert_eq!(
            screen.layer,
            ScreenLayer::Hud,
            "HUD 0x{hash:08x} must open in ScreenLayer::Hud"
        );
        assert!(!screen.modal);
        assert!(!screen.closable);
    }

    press_key(&mut h.host, AppKeyCode::F3, &mut h.now_ms, &metrics);
    press_key(&mut h.host, AppKeyCode::F4, &mut h.now_ms, &metrics);
    press_key(&mut h.host, AppKeyCode::F5, &mut h.now_ms, &metrics);
    press_key(&mut h.host, AppKeyCode::F11, &mut h.now_ms, &metrics);

    assert_hud_partition_invariant(h.host.shell());
    for win_hash in [
        LEGACY_F3_FRAME_HASH,
        LEGACY_F4_INVENTORY_HASH,
        LEGACY_F5_FRAME_HASH,
        LEGACY_F11_QUEST_FRAME_HASH,
    ] {
        let win_z = z_order(&h.host, win_hash);
        assert_eq!(h.host.shell().screens()[win_z].layer, ScreenLayer::Normal);
        for hud_hash in expected_huds {
            assert!(
                z_order(&h.host, hud_hash) < win_z,
                "HUD 0x{hud_hash:08x} must stay below window 0x{win_hash:08x}"
            );
        }
    }
}

#[test]
fn clicking_player_bar_chat_minimap_and_role_status_never_raises_above_f3_f4_f5_f11() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping HUD click layering test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    let hud_targets: &[(&str, u32, &[&str], bool)] = &[
        (
            "PlayerBar",
            LEGACY_CHAT_PANEL_HASH,
            &[
                "BtnMotionState_Run",
                "BtnFightMode_Normal",
                "BtnBiaoQing",
                "BtnZhiTiDongZhuo",
            ],
            true,
        ),
        (
            "Chat",
            LEGACY_CHAT_PANEL_HASH,
            &["InputEdit", "ChatRoom_List"],
            true,
        ),
        ("Minimap", LEGACY_MINIMAP_HASH, &[], true),
        // RoleStatus `[Main]` is `DummyWnd=1` in the legacy PAK, so clicks at its area pass
        // through without hitting widgets; clicking it still must never raise it above windows.
        ("RoleStatus", LEGACY_ROLE_STATUS_HASH, &["BtnLevel"], false),
    ];

    let mut unobstructed_hits = [0usize; 4];

    for (key, window_hash) in [
        (AppKeyCode::F3, LEGACY_F3_FRAME_HASH),
        (AppKeyCode::F4, LEGACY_F4_INVENTORY_HASH),
        (AppKeyCode::F5, LEGACY_F5_FRAME_HASH),
        (AppKeyCode::F11, LEGACY_F11_QUEST_FRAME_HASH),
    ] {
        press_key(&mut h.host, key, &mut h.now_ms, &metrics);
        assert_hud_partition_invariant(h.host.shell());

        for (idx, &(label, hud_hash, widgets, _)) in hud_targets.iter().enumerate() {
            let pt = match find_unobstructed_point(&h.host, hud_hash, widgets, window_hash) {
                Some(unobstructed) => {
                    unobstructed_hits[idx] += 1;
                    unobstructed
                }
                None => {
                    let hud = h
                        .host
                        .shell()
                        .screens()
                        .iter()
                        .find(|s| s.hash == hud_hash)
                        .expect("HUD open");
                    let rect = hud.tree.widget(hud.root).expect("HUD root").absolute;
                    assert!(!rect.is_empty(), "{label} root rect must be non-empty");
                    rect.center()
                }
            };
            click_point_no_tick(&mut h.host, pt.x, pt.y, &mut h.now_ms, &metrics);
            assert_hud_partition_invariant(h.host.shell());
            assert!(
                z_order(&h.host, hud_hash) < z_order(&h.host, window_hash),
                "Clicking {label} (0x{hud_hash:08x}) must NEVER raise it above 0x{window_hash:08x}"
            );
        }

        // Blur focused chat edit (if focused by the Chat click) via Esc, then close the window cleanly.
        if h.host.shell().has_focused_edit() {
            press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);
        }
        press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);
        assert!(
            !h.host
                .shell()
                .screens()
                .iter()
                .any(|s| s.hash == window_hash),
            "Esc must close 0x{window_hash:08x} cleanly when HUDs stay below it"
        );
    }

    for (idx, &(label, _, _, expect_hit)) in hud_targets.iter().enumerate() {
        if expect_hit {
            assert!(
                unobstructed_hits[idx] > 0,
                "Expected at least one unobstructed click hit on {label} across F3/F4/F5/F11"
            );
        }
    }
}

#[test]
fn clicking_btn_role_info_and_btn_dao_ju_opens_f3_and_f4_above_all_huds() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping PlayerBar button z-order test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    // Click BtnRoleInfo on KUiPlayerBar (reparented inside LEGACY_CHAT_PANEL_HASH).
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnRoleInfo",
        &mut h.now_ms,
        &metrics,
    );
    assert_hud_partition_invariant(h.host.shell());
    let f3_z = z_order(&h.host, LEGACY_F3_FRAME_HASH);
    assert_eq!(h.host.shell().screens()[f3_z].layer, ScreenLayer::Normal);
    for screen in h
        .host
        .shell()
        .screens()
        .iter()
        .filter(|s| s.layer == ScreenLayer::Hud)
    {
        assert!(
            z_order(&h.host, screen.hash) < f3_z,
            "HUD 0x{:08x} must stay below F3 opened via BtnRoleInfo",
            screen.hash
        );
    }

    // With F3 already open, click BtnDaoJu on KUiPlayerBar to open F4.
    // Neither Chat+PlayerBar nor any other HUD may rise above F3 or F4.
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnDaoJu",
        &mut h.now_ms,
        &metrics,
    );
    assert_hud_partition_invariant(h.host.shell());
    let f3_z_after = z_order(&h.host, LEGACY_F3_FRAME_HASH);
    let f4_z = z_order(&h.host, LEGACY_F4_INVENTORY_HASH);
    assert_eq!(h.host.shell().screens()[f4_z].layer, ScreenLayer::Normal);
    for screen in h
        .host
        .shell()
        .screens()
        .iter()
        .filter(|s| s.layer == ScreenLayer::Hud)
    {
        let hud_z = z_order(&h.host, screen.hash);
        assert!(
            hud_z < f3_z_after && hud_z < f4_z,
            "HUD 0x{:08x} must stay below both F3 and F4 after clicking BtnDaoJu",
            screen.hash
        );
    }
}

#[test]
fn synthetic_hud_normal_modal_partition_survives_clicks() {
    let hud_a = parse_layout(b"[Main]\nLeft=0\nTop=0\nWidth=200\nHeight=100\n", 0x1001);
    let hud_b = parse_layout(b"[Main]\nLeft=220\nTop=0\nWidth=200\nHeight=100\n", 0x1002);
    let normal = parse_layout(
        b"[Main]\nLeft=100\nTop=120\nWidth=200\nHeight=100\n",
        0x2001,
    );
    let modal = parse_layout(
        b"[Main]\nLeft=350\nTop=120\nWidth=200\nHeight=100\n",
        0x3001,
    );
    let help = parse_layout(
        b"[Main]\nLeft=100\nTop=250\nWidth=200\nHeight=100\n",
        0x2002,
    );

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![hud_a, hud_b, normal, modal, help]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open_in_layer(0x1001, ScreenLayer::Hud, false).is_ok());
    assert!(shell.open_in_layer(0x1002, ScreenLayer::Hud, false).is_ok());
    assert!(shell.open(0x2001));

    // Clicking HUD A reorders HUD A above HUD B within the HUD prefix, never above Normal.
    let _ = shell.handle(
        &UiEvent::MouseDown {
            pos: PointI::new(20, 20),
            button: MouseButton::Left,
        },
        10,
    );
    let _ = shell.handle(
        &UiEvent::MouseUp {
            pos: PointI::new(20, 20),
            button: MouseButton::Left,
        },
        20,
    );
    assert_hud_partition_invariant(&shell);
    let hashes: Vec<u32> = shell.screens().iter().map(|s| s.hash).collect();
    assert_eq!(hashes, vec![0x1002, 0x1001, 0x2001]);

    // Open a Modal, then Help above Modal: clicking Modal keeps Help on top (Invariant 3).
    assert!(shell.open_modal(0x3001));
    assert!(shell.open(0x2002));
    let _ = shell.handle(
        &UiEvent::MouseDown {
            pos: PointI::new(400, 150),
            button: MouseButton::Left,
        },
        30,
    );
    let _ = shell.handle(
        &UiEvent::MouseUp {
            pos: PointI::new(400, 150),
            button: MouseButton::Left,
        },
        40,
    );
    assert_hud_partition_invariant(&shell);
    let hashes_after: Vec<u32> = shell.screens().iter().map(|s| s.hash).collect();
    assert_eq!(hashes_after, vec![0x1002, 0x1001, 0x2001, 0x3001, 0x2002]);
}

#[test]
fn clicking_player_bar_never_blocks_skill_bar_slots() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping PlayerBar/SkillBar pass-through test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    // Click a non-opening PlayerBar button to raise 0x181bce67 above 0xbf32c1af in ScreenLayer::Hud.
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnMotionState_Run",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        z_order(&h.host, LEGACY_SKILL_BAR_HASH) < z_order(&h.host, LEGACY_CHAT_PANEL_HASH),
        "PlayerBar/Chat HUD should now sit above SkillBar inside ScreenLayer::Hud"
    );

    // Clicking ImediaLeftSkill must still pass through WndMain (Penetrable=1) and open KUiSkillTree.
    click_widget(
        &mut h.host,
        LEGACY_SKILL_BAR_HASH,
        "ImediaLeftSkill",
        &mut h.now_ms,
        &metrics,
    );
    let dl = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        dl.texts().any(|t| t.text.as_ref() == "1"),
        "KUiSkillTree selector popup must open with default normal attack level '1' even when PlayerBar is above SkillBar"
    );
}
