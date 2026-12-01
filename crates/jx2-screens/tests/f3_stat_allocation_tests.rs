use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_protocol::npc::{S2cNpcDeathSync, S2cNpcTagValueSync};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ClientPacket, EncodePacket, PacketWriter, ProtocolDispatcher, ServerPacket};
use jx2_screens::host::{world_item_layouts, ScreenHost};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    DawnUiShell, DrawList, LayoutLoader, RectI, StatAllocationAction, StatAllocationDraft,
    F3_EQUIPMENT_HASH, FATIGUE_LOCK_SECS,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    LocalStatAllocationState, NpcDoing, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};
use winit::event::ElementState;
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const LOCAL_PLAYER_ID: u32 = 1001;
const VIEWPORT: (u32, u32) = (800, 600);

fn item_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "required pak missing: {}",
            pak_path.display()
        );
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn world_host(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, vfs, None)
        .expect("attach_world_items should succeed");
    host
}

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    let session = host
        .world_session_mut()
        .expect("world session must be attached");
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly"
    );
}

fn encode_c2s(pkt: &ClientPacket) -> Vec<u8> {
    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer)
        .expect("C2S packet must encode cleanly");
    writer.freeze().to_vec()
}

fn drain_encoded_outbound(host: &mut ScreenHost) -> Vec<Vec<u8>> {
    host.world_session_mut()
        .expect("world session must be attached")
        .drain_outbound_packets()
        .iter()
        .map(encode_c2s)
        .collect()
}

fn setup_f3_player(
    base_stats: [u16; 5],
    effective_stats: [i16; 5],
    remain_points: i16,
    anti_addiction: AntiAddictionState,
) -> ScreenHost {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);

    feed_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_PLAYER_ID,
            sex: u8::from(RoleSex::Male),
            figure: 0,
            level: 50,
            camp: 2,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: base_stats[0],
            stat_17: base_stats[1],
            stat_19: base_stats[2],
            stat_1b: base_stats[3],
            stat_1d: base_stats[4],
            field_1f: 500,
            life: 500,
            field_27: 300,
            mana: 300,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 128,
            map_y: 128,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "F3StatTester".to_string(),
            secondary_name: String::new(),
            feature_flags: 0,
            player_word_ee: 0,
            anti_addiction,
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        })),
    );

    let mut pairs = vec![(0x1a, remain_points as u16)];
    for (idx, &val) in effective_stats.iter().enumerate() {
        pairs.push((0x34 + idx as u16, val as u16));
    }
    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs,
        }),
    );
    let _ = drain_encoded_outbound(&mut host);

    let metrics = FixedMetrics { per_char: 7 };
    let res = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        10,
        &metrics,
    );
    assert_eq!(res.opened, Some(F3_EQUIPMENT_HASH));
    host
}

fn stat_alloc_widget_id(host: &ScreenHost) -> jx2_ui::WidgetId {
    host.shell()
        .screens()
        .iter()
        .find(|s| s.hash == F3_EQUIPMENT_HASH)
        .and_then(|s| s.tree.find("StatAllocation"))
        .expect("F3 StatAllocation widget must exist")
}

fn stat_alloc_texts(host: &ScreenHost, draw: &DrawList) -> Vec<String> {
    let id = stat_alloc_widget_id(host);
    draw.texts()
        .filter(|cmd| cmd.widget == id)
        .map(|cmd| cmd.text.to_string())
        .collect()
}

fn button_rects_with_label(host: &ScreenHost, draw: &DrawList, label: &str) -> Vec<RectI> {
    let id = stat_alloc_widget_id(host);
    draw.texts()
        .filter(|cmd| cmd.widget == id && cmd.text.as_ref() == label)
        .map(|cmd| cmd.rect)
        .collect()
}

fn click_rect(host: &mut ScreenHost, rect: RectI, now_ms: u32, metrics: &FixedMetrics) {
    let center = rect.center();
    let logical = (center.x as f32, center.y as f32);
    let down = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical,
        },
        now_ms,
        metrics,
    );
    assert!(down.consumed, "stat button click must be consumed");
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical,
        },
        now_ms + 1,
        metrics,
    );
}

#[test]
fn sp1_two_add_clicks_stage_locally_and_confirm_dispatches_0x28_plus_0x26_0x0e() {
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = setup_f3_player(
        [20, 15, 10, 12, 8],
        [25, 15, 10, 12, 8],
        5,
        AntiAddictionState::default(),
    );

    let initial_draw = host.draw_list(20, &metrics);
    let initial_texts = stat_alloc_texts(&host, &initial_draw);
    assert!(initial_texts.iter().any(|t| t == "Remain: 5"));
    assert!(initial_texts.iter().any(|t| t == "Str: 25"));

    let add_buttons = button_rects_with_label(&host, &initial_draw, "+");
    assert_eq!(add_buttons.len(), 5);
    click_rect(&mut host, add_buttons[0], 30, &metrics);
    click_rect(&mut host, add_buttons[0], 40, &metrics);

    assert!(
        drain_encoded_outbound(&mut host).is_empty(),
        "+ clicks must not emit packets before Confirm"
    );
    let confirmed_before = host
        .world_session_mut()
        .unwrap()
        .local_stat_allocation_state()
        .unwrap();
    assert_eq!(confirmed_before.confirmed_remain_points, Some(5));
    assert_eq!(confirmed_before.confirmed_base_stats[0], 20);

    let draft_draw = host.draw_list(50, &metrics);
    let draft_texts = stat_alloc_texts(&host, &draft_draw);
    assert!(draft_texts.iter().any(|t| t == "Remain: 3"));
    assert!(draft_texts.iter().any(|t| t == "Str: 22"));

    let confirm_rect = button_rects_with_label(&host, &draft_draw, "Confirm")[0];
    click_rect(&mut host, confirm_rect, 60, &metrics);
    assert_eq!(
        drain_encoded_outbound(&mut host),
        vec![
            vec![0x28, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            vec![0x26, 0x0e, 0x00, 0x00, 0x00, 0x00],
        ]
    );

    // Draft cleared; confirmed display reverts to server-confirmed values until S2C 0x34 arrives.
    let pending_draw = host.draw_list(70, &metrics);
    let pending_texts = stat_alloc_texts(&host, &pending_draw);
    assert!(pending_texts.iter().any(|t| t == "Remain: 5"));
    assert!(pending_texts.iter().any(|t| t == "Str: 25"));

    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x1a, 3), (0x2f, 22), (0x34, 27)],
        }),
    );
    let synced_draw = host.draw_list(80, &metrics);
    let synced_texts = stat_alloc_texts(&host, &synced_draw);
    assert!(synced_texts.iter().any(|t| t == "Remain: 3"));
    assert!(synced_texts.iter().any(|t| t == "Str: 27"));
}

#[test]
fn sp2_shift_bulk_plus_sub_undo_and_confirm_dispatches_net_deltas() {
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = setup_f3_player(
        [20, 20, 10, 12, 8],
        [20, 20, 10, 12, 8],
        15,
        AntiAddictionState::default(),
    );

    let initial_draw = host.draw_list(20, &metrics);
    let add_buttons = button_rects_with_label(&host, &initial_draw, "+");
    let sub_buttons = button_rects_with_label(&host, &initial_draw, "-");

    // Hold Shift and click +Vit (index 1) to enter Shift-bulk mode.
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ShiftLeft),
        ElementState::Pressed,
        false,
        None,
        25,
        &metrics,
    );
    click_rect(&mut host, add_buttons[1], 30, &metrics);
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ShiftLeft),
        ElementState::Released,
        false,
        None,
        35,
        &metrics,
    );

    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::Digit1),
        ElementState::Pressed,
        false,
        Some("1"),
        40,
        &metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::Digit0),
        ElementState::Pressed,
        false,
        Some("0"),
        42,
        &metrics,
    );
    let bulk_prompt_draw = host.draw_list(43, &metrics);
    assert!(stat_alloc_texts(&host, &bulk_prompt_draw)
        .iter()
        .any(|t| t == "Bulk Vit: 10_"));

    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::Enter),
        ElementState::Pressed,
        false,
        Some("\r"),
        45,
        &metrics,
    );
    assert!(drain_encoded_outbound(&mut host).is_empty());

    // Three -Vit clicks bring Vit delta from +10 to +7.
    for t in [50, 55, 60] {
        click_rect(&mut host, sub_buttons[1], t, &metrics);
    }
    assert!(drain_encoded_outbound(&mut host).is_empty());

    let draft_draw = host.draw_list(65, &metrics);
    let draft_texts = stat_alloc_texts(&host, &draft_draw);
    assert!(draft_texts.iter().any(|t| t == "Remain: 8"));
    assert!(draft_texts.iter().any(|t| t == "Vit: 27"));

    let confirm_rect = button_rects_with_label(&host, &draft_draw, "Confirm")[0];
    click_rect(&mut host, confirm_rect, 70, &metrics);
    assert_eq!(
        drain_encoded_outbound(&mut host),
        vec![
            vec![0x28, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0],
            vec![0x26, 0x0e, 0x00, 0x00, 0x00, 0x00],
        ]
    );
}

#[test]
fn sp3_undo_all_or_cancel_resets_draft_and_emits_only_resync() {
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = setup_f3_player(
        [20, 15, 10, 12, 8],
        [20, 15, 10, 12, 8],
        5,
        AntiAddictionState::default(),
    );

    let initial_draw = host.draw_list(20, &metrics);
    let add_buttons = button_rects_with_label(&host, &initial_draw, "+");
    let sub_buttons = button_rects_with_label(&host, &initial_draw, "-");
    let cancel_rect = button_rects_with_label(&host, &initial_draw, "Cancel")[0];

    // Path A: +Str twice then -Str twice auto-cancels on second -.
    click_rect(&mut host, add_buttons[0], 30, &metrics);
    click_rect(&mut host, add_buttons[0], 35, &metrics);
    click_rect(&mut host, sub_buttons[0], 40, &metrics);
    assert!(drain_encoded_outbound(&mut host).is_empty());
    click_rect(&mut host, sub_buttons[0], 45, &metrics);
    assert_eq!(
        drain_encoded_outbound(&mut host),
        vec![vec![0x26, 0x0e, 0x00, 0x00, 0x00, 0x00]]
    );

    // Path B: +Dex twice then click Cancel.
    click_rect(&mut host, add_buttons[2], 50, &metrics);
    click_rect(&mut host, add_buttons[2], 55, &metrics);
    assert!(drain_encoded_outbound(&mut host).is_empty());
    click_rect(&mut host, cancel_rect, 60, &metrics);
    assert_eq!(
        drain_encoded_outbound(&mut host),
        vec![vec![0x26, 0x0e, 0x00, 0x00, 0x00, 0x00]]
    );

    let after_draw = host.draw_list(65, &metrics);
    let after_texts = stat_alloc_texts(&host, &after_draw);
    assert!(after_texts.iter().any(|t| t == "Remain: 5"));
    assert!(after_texts.iter().any(|t| t == "Dex: 10"));
}

#[test]
fn sr1_stat_cap_350_blocks_add() {
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = setup_f3_player(
        [349, 350, 10, 12, 8],
        [349, 350, 10, 12, 8],
        5,
        AntiAddictionState::default(),
    );

    let initial_draw = host.draw_list(20, &metrics);
    let add_buttons = button_rects_with_label(&host, &initial_draw, "+");
    let confirm_rect = button_rects_with_label(&host, &initial_draw, "Confirm")[0];

    // Vit is already at 350: +Vit is a no-op locally and Confirm emits nothing.
    click_rect(&mut host, add_buttons[1], 30, &metrics);
    click_rect(&mut host, confirm_rect, 35, &metrics);
    assert!(drain_encoded_outbound(&mut host).is_empty());

    // Str is at 349: first +Str reaches 350, second +Str is blocked at cap.
    click_rect(&mut host, add_buttons[0], 40, &metrics);
    click_rect(&mut host, add_buttons[0], 45, &metrics);
    let capped_draw = host.draw_list(50, &metrics);
    let capped_texts = stat_alloc_texts(&host, &capped_draw);
    assert!(capped_texts.iter().any(|t| t == "Remain: 4"));
    assert!(capped_texts.iter().any(|t| t == "Str: 350"));

    click_rect(&mut host, confirm_rect, 55, &metrics);
    assert_eq!(
        drain_encoded_outbound(&mut host),
        vec![
            vec![0x28, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            vec![0x26, 0x0e, 0x00, 0x00, 0x00, 0x00],
        ]
    );
}

#[test]
fn sr2_fatigue_blocks_add_and_sub_with_warning() {
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = setup_f3_player(
        [20, 15, 10, 12, 8],
        [20, 15, 10, 12, 8],
        5,
        AntiAddictionState {
            kind: 1,
            value_lo: FATIGUE_LOCK_SECS,
            value_hi: 0,
        },
    );

    let initial_draw = host.draw_list(20, &metrics);
    let add_buttons = button_rects_with_label(&host, &initial_draw, "+");
    let sub_buttons = button_rects_with_label(&host, &initial_draw, "-");

    click_rect(&mut host, add_buttons[0], 30, &metrics);
    assert!(drain_encoded_outbound(&mut host).is_empty());
    let warn_draw = host.draw_list(35, &metrics);
    let warn_texts = stat_alloc_texts(&host, &warn_draw);
    assert!(warn_texts.iter().any(|t| t == "Fatigue lock"));
    assert!(warn_texts.iter().any(|t| t == "Remain: 5"));

    click_rect(&mut host, sub_buttons[0], 40, &metrics);
    assert!(drain_encoded_outbound(&mut host).is_empty());
    let warn_sub_draw = host.draw_list(45, &metrics);
    assert!(stat_alloc_texts(&host, &warn_sub_draw)
        .iter()
        .any(|t| t == "Fatigue lock"));
}

#[test]
fn sr3_injury_hides_add_and_sub_buttons() {
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = setup_f3_player(
        [20, 15, 10, 12, 8],
        [20, 15, 10, 12, 8],
        5,
        AntiAddictionState::default(),
    );

    let healthy_draw = host.draw_list(20, &metrics);
    let add_buttons = button_rects_with_label(&host, &healthy_draw, "+");
    assert_eq!(add_buttons.len(), 5);
    assert_eq!(button_rects_with_label(&host, &healthy_draw, "-").len(), 5);

    {
        let session = host.world_session_mut().unwrap();
        let local_key = session.sim.world.local_player.unwrap();
        session
            .sim
            .world
            .get_mut(local_key)
            .unwrap()
            .stat_sync
            .external_injury = 1;
    }

    let injured_draw = host.draw_list(30, &metrics);
    assert!(button_rects_with_label(&host, &injured_draw, "+").is_empty());
    assert!(button_rects_with_label(&host, &injured_draw, "-").is_empty());

    // Clicking the old +Str coordinate while injured stages nothing and sends zero packets.
    click_rect(&mut host, add_buttons[0], 40, &metrics);
    assert!(drain_encoded_outbound(&mut host).is_empty());
    assert!(stat_alloc_texts(&host, &host.draw_list(45, &metrics))
        .iter()
        .any(|t| t == "Remain: 5"));
}

#[test]
fn sr4_death_and_corpse_clear_local_draft_on_confirm_with_zero_packets() {
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = setup_f3_player(
        [20, 15, 10, 12, 8],
        [20, 15, 10, 12, 8],
        5,
        AntiAddictionState::default(),
    );

    let initial_draw = host.draw_list(20, &metrics);
    let add_buttons = button_rects_with_label(&host, &initial_draw, "+");
    let confirm_rect = button_rects_with_label(&host, &initial_draw, "Confirm")[0];

    // Stage +Str while alive, then transition to Death (S2C 0x2a -> NpcDoing::Death).
    click_rect(&mut host, add_buttons[0], 30, &metrics);
    assert!(stat_alloc_texts(&host, &host.draw_list(35, &metrics))
        .iter()
        .any(|t| t == "Remain: 4"));

    feed_s2c(
        &mut host,
        &ServerPacket::NpcDeathSync(S2cNpcDeathSync {
            id: LOCAL_PLAYER_ID,
            param: 0,
        }),
    );
    assert_eq!(
        host.world_session_mut()
            .unwrap()
            .local_stat_allocation_state()
            .unwrap()
            .doing,
        NpcDoing::Death
    );

    click_rect(&mut host, confirm_rect, 40, &metrics);
    assert!(
        drain_encoded_outbound(&mut host).is_empty(),
        "Confirm during Death must emit zero packets"
    );
    let after_death_texts = stat_alloc_texts(&host, &host.draw_list(45, &metrics));
    assert!(after_death_texts.iter().any(|t| t == "Remain: 5"));
    assert!(after_death_texts.iter().any(|t| t == "Str: 20"));

    // Repeat while Corpse.
    click_rect(&mut host, add_buttons[0], 50, &metrics);
    {
        let session = host.world_session_mut().unwrap();
        let local_key = session.sim.world.local_player.unwrap();
        session.sim.world.get_mut(local_key).unwrap().doing = NpcDoing::Corpse;
    }
    click_rect(&mut host, confirm_rect, 55, &metrics);
    assert!(
        drain_encoded_outbound(&mut host).is_empty(),
        "Confirm during Corpse must emit zero packets"
    );
    let after_corpse_texts = stat_alloc_texts(&host, &host.draw_list(60, &metrics));
    assert!(after_corpse_texts.iter().any(|t| t == "Remain: 5"));
    assert!(after_corpse_texts.iter().any(|t| t == "Str: 20"));
}

#[test]
fn reborn_stat_cap_overrides_default_350_and_all_texts_fit_panel_in_800x600() {
    let metrics = FixedMetrics { per_char: 7 };
    let host = setup_f3_player(
        [355, 15, 10, 12, 8],
        [355, 15, 10, 12, 8],
        5,
        AntiAddictionState::default(),
    );
    let draw = host.draw_list(20, &metrics);
    let alloc_id = stat_alloc_widget_id(&host);
    let f3 = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == F3_EQUIPMENT_HASH)
        .unwrap();
    let alloc_rect = f3.tree.widget(alloc_id).unwrap().absolute;
    assert!(alloc_rect.bottom() <= 600 && alloc_rect.right() <= 440);
    for cmd in draw.texts().filter(|cmd| cmd.widget == alloc_id) {
        assert_eq!(cmd.rect.intersect(&alloc_rect), cmd.rect);
        assert_eq!(cmd.scissor, cmd.rect);
    }

    let state = LocalStatAllocationState {
        confirmed_remain_points: Some(5),
        confirmed_base_stats: [355, 15, 10, 12, 8],
        effective_stats: [355, 15, 10, 12, 8],
        anti_addiction: AntiAddictionState::default(),
        external_injury: 0,
        internal_injury: 0,
        reborn_stat_cap: Some(400),
        doing: NpcDoing::Stand,
    };
    let mut draft = StatAllocationDraft::default();
    assert_eq!(draft.on_add(&state, 0, 10), StatAllocationAction::None);
    assert_eq!(draft.draft_base[0], 360);
    assert_eq!(draft.draft_remain, Some(0));
    assert_eq!(
        draft.on_confirm(&state),
        StatAllocationAction::Confirm {
            deltas: [5, 0, 0, 0, 0]
        }
    );
}

#[test]
fn escape_during_shift_bulk_cancels_prompt_without_closing_f3() {
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = setup_f3_player(
        [20, 20, 10, 12, 8],
        [20, 20, 10, 12, 8],
        15,
        AntiAddictionState::default(),
    );

    let initial_draw = host.draw_list(20, &metrics);
    let add_buttons = button_rects_with_label(&host, &initial_draw, "+");

    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ShiftLeft),
        ElementState::Pressed,
        false,
        None,
        25,
        &metrics,
    );
    click_rect(&mut host, add_buttons[1], 30, &metrics);
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ShiftLeft),
        ElementState::Released,
        false,
        None,
        35,
        &metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::Digit1),
        ElementState::Pressed,
        false,
        Some("1"),
        40,
        &metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::Digit0),
        ElementState::Pressed,
        false,
        Some("0"),
        42,
        &metrics,
    );
    assert!(stat_alloc_texts(&host, &host.draw_list(43, &metrics))
        .iter()
        .any(|t| t == "Bulk Vit: 10_"));

    let esc_res = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::Escape),
        ElementState::Pressed,
        false,
        None,
        45,
        &metrics,
    );
    assert!(esc_res.consumed);
    assert_eq!(esc_res.closed, None);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == F3_EQUIPMENT_HASH),
        "Escape during Shift-bulk must keep F3 open"
    );
    assert!(drain_encoded_outbound(&mut host).is_empty());

    let after_esc_texts = stat_alloc_texts(&host, &host.draw_list(50, &metrics));
    assert!(!after_esc_texts.iter().any(|t| t.starts_with("Bulk ")));
    assert!(after_esc_texts.iter().any(|t| t == "Remain: 15"));
    assert!(after_esc_texts.iter().any(|t| t == "Vit: 20"));

    // Next Escape with no active bulk prompt closes F3 normally via SmartEsc.
    let close_res = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::Escape),
        ElementState::Pressed,
        false,
        None,
        55,
        &metrics,
    );
    assert_eq!(close_res.closed, Some(F3_EQUIPMENT_HASH));
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == F3_EQUIPMENT_HASH));
}

#[test]
fn on_confirm_clears_stale_draft_when_confirmed_remain_drops() {
    let mut state = LocalStatAllocationState {
        confirmed_remain_points: Some(5),
        confirmed_base_stats: [20, 15, 10, 12, 8],
        effective_stats: [20, 15, 10, 12, 8],
        anti_addiction: AntiAddictionState::default(),
        external_injury: 0,
        internal_injury: 0,
        reborn_stat_cap: None,
        doing: NpcDoing::Stand,
    };
    let mut draft = StatAllocationDraft::default();
    assert_eq!(draft.on_add(&state, 0, 2), StatAllocationAction::None);
    assert_eq!(draft.draft_remain, Some(3));

    // Confirmed remain dropped to <= draft_remain: on_confirm must clear the stale draft.
    state.confirmed_remain_points = Some(3);
    assert_eq!(draft.on_confirm(&state), StatAllocationAction::None);
    assert_eq!(draft.draft_remain, None);
    assert_eq!(draft.draft_base, [0; 5]);

    // Confirmed remain dropped to <= 0: on_confirm must also clear the stale draft.
    state.confirmed_remain_points = Some(5);
    assert_eq!(draft.on_add(&state, 1, 2), StatAllocationAction::None);
    assert_eq!(draft.draft_remain, Some(3));
    state.confirmed_remain_points = Some(0);
    assert_eq!(draft.on_confirm(&state), StatAllocationAction::None);
    assert_eq!(draft.draft_remain, None);
    assert_eq!(draft.draft_base, [0; 5]);
}
