//! `TASK-16-01-02`: Integration tests for NPC talk range/auto-approach (`< 1024` MPS),
//! `S2C 0x28` (`Talk`/`Say`), `S2C 0x7c` (`CountDownDialog`), `SayReplyMode::Extended` (`C2S 0x65`),
//! `S2C 0x6c` -> `C2S 0x4c`/`0x4d` common input, and zero-packet local close in `GameSession`.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jx2_app::{
    is_within_npc_talk_range, ActiveNpcDialogView, CommonInputView, GameSession,
    StringResourceTable, NPC_TALK_RANGE_MPS,
};
use jx2_nav::{AutoMoveState, MapRegionRect, ObstacleGrid};
use jx2_protocol::npc::{
    C2sNpcCommandSync, NpcCommandKind, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcDeathSync,
    S2cNpcNormalSync,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sCommonInputNumber, C2sCommonInputString, C2sCountDownChoice, C2sNotifyBig,
    C2sNotifyEnvelope, C2sPlayerSelectResult, ClientPacket, ProtocolDispatcher,
    S2cCommonInputPrompt, S2cCountDownDialog, S2cPlayerShowChat, S2cSyncWorld, ServerPacket,
};
use jx2_render::{IsometricCamera, RegionCoord, WorldMpsCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;
const DIALOG_NPC_ID: u32 = 0x2001;
const HOSTILE_NPC_ID: u32 = 0x2002;
const TICK_STEP: Duration = Duration::from_millis(56);

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-16-01-02: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-16-01-02: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-16-01-02: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn encode_s2c(packet: &ServerPacket) -> Vec<u8> {
    let mut encoder = ProtocolDispatcher::new();
    encoder
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec()
}

fn encode_c2s(packet: &ClientPacket) -> Vec<u8> {
    let mut encoder = ProtocolDispatcher::new();
    encoder
        .encode_c2s(packet)
        .expect("C2S packet must encode cleanly")
        .to_vec()
}

fn feed_session_packet(session: &mut GameSession, packet: &ServerPacket) -> bool {
    let bytes = encode_s2c(packet);
    session.feed_network_frame(&bytes)
}

fn sync_world_packet(subworld_id: u32, center: RegionCoord) -> ServerPacket {
    ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id,
        region_id: center.region_id(),
        weather: 0,
        reserved: [0; 4],
    })
}

fn local_player_sync_packet(player_id: u32, mps: (i32, i32)) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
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
        name: "HeroLocal".to_string(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    }))
}

fn npc_sync_packet(id: u32, mps: (i32, i32), kind: u8, camp: u8) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: mps.0 as u32,
            mps_y: mps.1 as u32,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: 1,
        kind,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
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
        aux_c7: 0,
        secondary_name: String::new(),
        stall_name: String::new(),
        title: String::new(),
        name: format!("Npc{id}"),
    }))
}

fn build_open_grid_3x3() -> ObstacleGrid {
    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(
        ACTIVE_CENTER.rx - 1,
        ACTIVE_CENTER.ry - 1,
        ACTIVE_CENTER.rx + 1,
        ACTIVE_CENTER.ry + 1,
    ));
    for rx in (ACTIVE_CENTER.rx - 1)..=(ACTIVE_CENTER.rx + 1) {
        for ry in (ACTIVE_CENTER.ry - 1)..=(ACTIVE_CENTER.ry + 1) {
            grid.insert_raw_region(RegionCoord::new(rx, ry), [[0u8; 32]; 16]);
        }
    }
    grid
}

fn setup_session() -> (GameSession, IsometricCamera) {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    assert!(feed_session_packet(
        &mut session,
        &sync_world_packet(100, ACTIVE_CENTER)
    ));
    assert!(feed_session_packet(
        &mut session,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));
    // Drain initial BoxOperation::query() emitted on PlayerNormalSync.
    let _ = session.drain_outbound_packets();
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    (session, camera)
}

#[test]
fn scenario_1_within_talk_range_emits_18_byte_0x23_immediately() {
    assert_eq!(NPC_TALK_RANGE_MPS, 1024);
    assert!(is_within_npc_talk_range((0, 0), (1023, 0)));
    assert!(!is_within_npc_talk_range((0, 0), (1024, 0)));

    let (mut session, _camera) = setup_session();
    let near_pos = (ACTIVE_MPS.0 + 300, ACTIVE_MPS.1 + 200);
    assert!(feed_session_packet(
        &mut session,
        &npc_sync_packet(DIALOG_NPC_ID, near_pos, 6, 1)
    ));
    assert!(feed_session_packet(
        &mut session,
        &npc_sync_packet(HOSTILE_NPC_ID, (ACTIVE_MPS.0 + 128, ACTIVE_MPS.1), 4, 2)
    ));
    let _ = session.drain_outbound_packets();

    // Hostile monster must be rejected.
    assert!(session.request_talk_to_npc(HOSTILE_NPC_ID).is_err());
    assert!(session.drain_outbound_packets().is_empty());

    // Dialoger within < 1024 MPS emits 18-byte C2S 0x23 immediately.
    let immediate = session
        .request_talk_to_npc(DIALOG_NPC_ID)
        .expect("friendly dialog NPC within range must succeed");
    assert!(immediate);
    assert_eq!(session.pending_talk_npc_id(), None);

    let packets = session.drain_outbound_packets();
    assert_eq!(packets.len(), 1);
    assert_eq!(
        packets[0],
        ClientPacket::NpcCommandSync(C2sNpcCommandSync::talk(DIALOG_NPC_ID))
    );
    let wire = encode_c2s(&packets[0]);
    assert_eq!(wire.len(), 18);
    assert_eq!(wire[0], 0x23);
    assert_eq!(wire[5], u8::from(NpcCommandKind::Target));
    assert_eq!(
        u32::from_le_bytes([wire[6], wire[7], wire[8], wire[9]]),
        DIALOG_NPC_ID
    );
}

#[test]
fn scenario_2_out_of_range_auto_approaches_and_emits_0x23_once_on_arrival() {
    let (mut session, camera) = setup_session();
    session.sim.world.obstacle_grid = Some(build_open_grid_3x3());
    assert!(session.set_run_mode(true));

    // Distance 1200 MPS along +Y (>= 1024 MPS) stays within loaded 3x3 region grid.
    let far_pos = (ACTIVE_MPS.0, ACTIVE_MPS.1 + 1200);
    assert!(feed_session_packet(
        &mut session,
        &npc_sync_packet(DIALOG_NPC_ID, far_pos, 6, 1)
    ));
    let _ = session.drain_outbound_packets();

    let immediate = session
        .request_talk_to_npc(DIALOG_NPC_ID)
        .expect("out-of-range dialog NPC should begin auto-approach");
    assert!(!immediate);
    assert_eq!(session.pending_talk_npc_id(), Some(DIALOG_NPC_ID));
    assert!(session.auto_move.is_active());

    let mut talk_packets = Vec::new();
    let initial = session.drain_outbound_packets();
    assert!(
        initial
            .iter()
            .all(|pkt| !matches!(pkt, ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::Target)),
        "must not emit C2S 0x23 talk while >= 1024 MPS away"
    );

    let base = Instant::now();
    let mut now = base;
    for _ in 0..80 {
        now += TICK_STEP;
        session.update_simulated(TICK_STEP, now, &camera);
        for pkt in session.drain_outbound_packets() {
            if matches!(pkt, ClientPacket::NpcCommandSync(ref cmd) if cmd.cmd_kind == NpcCommandKind::Target)
            {
                talk_packets.push(pkt);
            }
        }
        if !talk_packets.is_empty() {
            break;
        }
    }

    assert_eq!(
        talk_packets.len(),
        1,
        "must emit C2S 0x23 exactly once upon entering < 1024 MPS"
    );
    assert_eq!(
        talk_packets[0],
        ClientPacket::NpcCommandSync(C2sNpcCommandSync::talk(DIALOG_NPC_ID))
    );
    assert_eq!(encode_c2s(&talk_packets[0]).len(), 18);
    assert_eq!(session.pending_talk_npc_id(), None);
    assert!(!session.auto_move.is_active());

    // Subsequent ticks must not re-emit C2S 0x23.
    for _ in 0..5 {
        now += TICK_STEP;
        session.update_simulated(TICK_STEP, now, &camera);
        assert!(session.drain_outbound_packets().is_empty());
    }

    // Manual ground click cancels a newly armed pending_talk_npc_id.
    let very_far_pos = (ACTIVE_MPS.0, ACTIVE_MPS.1 - 1100);
    let npc2_id = DIALOG_NPC_ID + 10;
    assert!(feed_session_packet(
        &mut session,
        &npc_sync_packet(npc2_id, very_far_pos, 6, 1)
    ));
    let _ = session.drain_outbound_packets();
    now += TICK_STEP * 3;
    session.update_simulated(TICK_STEP * 3, now, &camera);
    assert!(!session.request_talk_to_npc(npc2_id).unwrap());
    assert_eq!(session.pending_talk_npc_id(), Some(npc2_id));

    now += TICK_STEP * 3;
    session.update_simulated(TICK_STEP * 3, now, &camera);
    let click_screen =
        camera.world_to_screen(WorldMpsCoord::new_2d(ACTIVE_MPS.0 + 64, ACTIVE_MPS.1));
    assert!(session.request_click_move(&camera, click_screen));
    assert_eq!(session.pending_talk_npc_id(), None);
    assert_eq!(session.auto_move.state(), AutoMoveState::Cancelled);

    // Explicit cancel_automove() also clears pending_talk_npc_id.
    now += TICK_STEP * 3;
    session.update_simulated(TICK_STEP * 3, now, &camera);
    assert!(!session.request_talk_to_npc(npc2_id).unwrap());
    assert_eq!(session.pending_talk_npc_id(), Some(npc2_id));
    assert!(session.auto_move.is_active());
    session.cancel_automove();
    assert_eq!(session.pending_talk_npc_id(), None);
    assert_eq!(session.auto_move.state(), AutoMoveState::Cancelled);

    // Failed out-of-range request_talk_to_npc() must not close an already-open dialog.
    let say_pkt = S2cPlayerShowChat {
        msg_type: 1,
        color: 7,
        flag1: 0,
        flag2: 1,
        reserved: 0,
        msg: "Keep open|Ok".to_owned(),
        raw_msg_bytes: Box::default(),
    };
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::PlayerShowChat(say_pkt)
    ));
    assert!(session.npc_dialog_view().is_some());
    let out_of_bounds_npc_id = DIALOG_NPC_ID + 11;
    let out_of_bounds_pos = (ACTIVE_MPS.0 + 10_000, ACTIVE_MPS.1 + 10_000);
    assert!(feed_session_packet(
        &mut session,
        &npc_sync_packet(out_of_bounds_npc_id, out_of_bounds_pos, 6, 1)
    ));
    assert!(session.request_talk_to_npc(out_of_bounds_npc_id).is_err());
    assert!(session.npc_dialog_view().is_some());
    assert_eq!(session.pending_talk_npc_id(), None);
}

#[test]
fn scenario_3_s2c_0x28_say_confirm_option_emits_c2s_0x55_sub_0x01() {
    let (mut session, _camera) = setup_session();
    let near_pos = (ACTIVE_MPS.0 + 128, ACTIVE_MPS.1);
    assert!(feed_session_packet(
        &mut session,
        &npc_sync_packet(DIALOG_NPC_ID, near_pos, 6, 1)
    ));
    assert!(session.request_talk_to_npc(DIALOG_NPC_ID).unwrap());
    let _ = session.drain_outbound_packets();

    let chat_before = session.chat_view().messages.len();
    let say_pkt = S2cPlayerShowChat {
        msg_type: 1,
        color: 0xdead_beef,
        flag1: 0,
        flag2: 2,
        reserved: 0,
        msg: "Welcome traveler!|Open Shop|Leave|IgnoredExtra".to_owned(),
        raw_msg_bytes: Box::default(),
    };
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::PlayerShowChat(say_pkt)
    ));
    assert_eq!(
        session.chat_view().messages.len(),
        chat_before,
        "S2C 0x28 msg_type=1 must route to npc_dialog rather than chat log"
    );

    assert_eq!(
        session.npc_dialog_view(),
        Some(ActiveNpcDialogView::Say {
            speaker_npc_id: Some(DIALOG_NPC_ID),
            portrait_spr: None,
            question: "Welcome traveler!".to_owned(),
            options: vec!["Open Shop".to_owned(), "Leave".to_owned()],
            selected_index: 0,
            scroll_row: 0,
        })
    );

    assert_eq!(session.npc_dialog_move_selection(1), Some(1));
    assert_eq!(session.npc_dialog_move_selection(5), Some(1));
    assert_eq!(session.npc_dialog_move_selection(-5), Some(0));

    let reply = session
        .npc_dialog_confirm_option(1)
        .expect("confirming valid option must return C2S 0x55/0x01");
    assert_eq!(session.npc_dialog_view(), None);

    let expected = ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig::say_select(
        1,
        0xdead_beef,
    )));
    assert_eq!(reply, expected);
    let drained = session.drain_outbound_packets();
    assert_eq!(drained, vec![expected]);
    let wire = encode_c2s(&drained[0]);
    assert_eq!(wire.len(), 10);
    assert_eq!(wire[0], 0x55);
    assert_eq!(wire[1], 0x01);
}

#[test]
fn scenario_4_extended_say_emits_c2s_0x65_and_s2c_0x7c_countdown_decodes_cleanly() {
    let (mut session, _camera) = setup_session();

    // S2C 0x7c CountDownDialog decodes cleanly into countdown_dialog_view without misrouting to Say/0x65.
    let countdown = S2cCountDownDialog::new(
        15,
        0x1122_3344,
        "Confirm duel?",
        vec!["Accept".to_owned(), "Decline".to_owned()],
    );
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::CountDownDialog(countdown)
    ));
    let cd_view = session
        .countdown_dialog_view()
        .expect("CountDownDialog view must be populated");
    assert_eq!(cd_view.duration_or_flag, 15);
    assert_eq!(cd_view.callback_id, 0x1122_3344);
    assert_eq!(cd_view.question, "Confirm duel?");
    assert_eq!(cd_view.options, vec!["Accept", "Decline"]);
    assert_eq!(session.npc_dialog_view(), None);
    assert!(session.npc_dialog_confirm_option(0).is_none());
    assert!(session.drain_outbound_packets().is_empty());

    // Extended Say (is_ext = 1 client callback) emits C2S 0x65 with TCVN3 + NUL payload.
    session.open_extended_say_dialog(
        Some(DIALOG_NPC_ID),
        None,
        0x1111_2222,
        0x3333_4444,
        0x5555_6666,
        "Choose faction",
        vec!["Shaolin".to_owned(), "Wudang".to_owned()],
    );
    let reply = session
        .npc_dialog_confirm_option(0)
        .expect("extended Say confirm_option(0) must return C2S 0x65");
    assert_eq!(session.npc_dialog_view(), None);

    let expected = ClientPacket::PlayerSelectResult(C2sPlayerSelectResult::new(
        0,
        0x1111_2222,
        0x3333_4444,
        0x5555_6666,
        b"Shaolin\0".to_vec(),
    ));
    assert_eq!(reply, expected);
    let drained = session.drain_outbound_packets();
    assert_eq!(drained, vec![expected]);
    let wire = encode_c2s(&drained[0]);
    assert_eq!(wire[0], 0x65);
    assert_eq!(wire[17], 0);
    assert_eq!(&wire[18..], b"Shaolin\0");
}

#[test]
fn scenario_5_s2c_0x28_multipage_talk_steps_pages_and_closes_silently() {
    let (mut session, _camera) = setup_session();
    let chat_before = session.chat_view().messages.len();

    let talk_pkt = S2cPlayerShowChat {
        msg_type: 0,
        color: 0,
        flag1: 0,
        flag2: 3,
        reserved: 0,
        msg: "Page 1|Page 2|Page 3|ExtraIgnored".to_owned(),
        raw_msg_bytes: Box::default(),
    };
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::PlayerShowChat(talk_pkt)
    ));
    assert_eq!(
        session.chat_view().messages.len(),
        chat_before,
        "S2C 0x28 msg_type=0 must route to npc_dialog rather than chat log"
    );

    assert_eq!(
        session.npc_dialog_view(),
        Some(ActiveNpcDialogView::Talk {
            pages: vec![
                "Page 1".to_owned(),
                "Page 2".to_owned(),
                "Page 3".to_owned(),
            ],
            page_index: 0,
        })
    );

    assert!(session.npc_dialog_advance_talk());
    assert_eq!(
        session.npc_dialog_view(),
        Some(ActiveNpcDialogView::Talk {
            pages: vec![
                "Page 1".to_owned(),
                "Page 2".to_owned(),
                "Page 3".to_owned(),
            ],
            page_index: 1,
        })
    );

    assert!(session.npc_dialog_advance_talk());
    assert_eq!(
        session.npc_dialog_view(),
        Some(ActiveNpcDialogView::Talk {
            pages: vec![
                "Page 1".to_owned(),
                "Page 2".to_owned(),
                "Page 3".to_owned(),
            ],
            page_index: 2,
        })
    );

    // Advancing past the final page closes silently with 0 C2S bytes.
    assert!(!session.npc_dialog_advance_talk());
    assert_eq!(session.npc_dialog_view(), None);
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn scenario_6_s2c_0x6c_common_input_string_and_number_validation() {
    let (mut session, _camera) = setup_session();

    // String prompt: validate min_len..=max_len and emit C2S 0x4c.
    let str_prompt = S2cCommonInputPrompt::new(0, 0x0102_0304, "Enter name", 3, 8);
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::CommonInputPrompt(Box::new(str_prompt))
    ));
    assert_eq!(
        session.common_input_view(),
        Some(&CommonInputView::StringPrompt {
            title: "Enter name".to_owned(),
            min_len: 3,
            max_len: 8,
            callback_id: 0x0102_0304,
        })
    );

    assert!(session.submit_common_input_string("ab").is_err());
    assert!(session.submit_common_input_string("123456789").is_err());
    assert!(session.submit_common_input_number(5).is_err());
    assert!(session.drain_outbound_packets().is_empty());
    assert!(session.common_input_view().is_some());

    let str_pkt = session
        .submit_common_input_string("Hero")
        .expect("valid string length must emit C2S 0x4c");
    assert_eq!(str_pkt, C2sCommonInputString::new(0x0102_0304, "Hero"));
    assert_eq!(session.common_input_view(), None);
    let drained = session.drain_outbound_packets();
    assert_eq!(drained, vec![ClientPacket::CommonInputString(str_pkt)]);
    assert_eq!(encode_c2s(&drained[0])[0], 0x4c);

    // Number prompt: clamp to [min_val, max_val] and emit 9-byte C2S 0x4d.
    let num_prompt = S2cCommonInputPrompt::new(1, 0xaabb_ccdd, "Amount", 10, 50);
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::CommonInputPrompt(Box::new(num_prompt))
    ));
    assert_eq!(
        session.common_input_view(),
        Some(&CommonInputView::NumberPrompt {
            title: "Amount".to_owned(),
            min_val: 10,
            max_val: 50,
            callback_id: 0xaabb_ccdd,
        })
    );

    let num_pkt = session
        .submit_common_input_number(999)
        .expect("number submission must clamp to max_val");
    assert_eq!(num_pkt, C2sCommonInputNumber::new(0xaabb_ccdd, 50));
    assert_eq!(session.common_input_view(), None);
    let drained = session.drain_outbound_packets();
    assert_eq!(drained, vec![ClientPacket::CommonInputNumber(num_pkt)]);
    let wire = encode_c2s(&drained[0]);
    assert_eq!(wire.len(), 9);
    assert_eq!(wire[0], 0x4d);

    // Cancel locally emits 0 C2S bytes.
    let cancel_prompt = S2cCommonInputPrompt::new(0, 77, "Cancel me", 1, 16);
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::CommonInputPrompt(Box::new(cancel_prompt))
    ));
    assert!(session.common_input_view().is_some());
    session.cancel_common_input_local();
    assert_eq!(session.common_input_view(), None);
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn scenario_7_local_close_manual_move_sync_world_and_death_emit_zero_dialog_packets() {
    let (mut session, camera) = setup_session();

    // 7a: close_npc_dialog_local() emits 0 C2S bytes.
    let say_pkt = S2cPlayerShowChat {
        msg_type: 1,
        color: 42,
        flag1: 0,
        flag2: 2,
        reserved: 0,
        msg: "Pick one|A|B".to_owned(),
        raw_msg_bytes: Box::default(),
    };
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::PlayerShowChat(say_pkt.clone())
    ));
    assert!(session.npc_dialog_view().is_some());
    session.close_npc_dialog_local();
    assert_eq!(session.npc_dialog_view(), None);
    assert!(session.drain_outbound_packets().is_empty());

    // 7b: Manual movement closes active Say dialog locally with 0 dialog C2S packets (only C2S 0x23 move).
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::PlayerShowChat(say_pkt.clone())
    ));
    assert!(session.npc_dialog_view().is_some());
    let move_screen =
        camera.world_to_screen(WorldMpsCoord::new_2d(ACTIVE_MPS.0 + 64, ACTIVE_MPS.1));
    assert!(session.request_click_move(&camera, move_screen));
    assert_eq!(session.npc_dialog_view(), None);
    let move_pkts = session.drain_outbound_packets();
    assert_eq!(move_pkts.len(), 1);
    assert!(matches!(move_pkts[0], ClientPacket::NpcCommandSync(_)));

    // 7c: SyncWorld (0x22) clears npc_dialog and common_input with 0 C2S bytes.
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::PlayerShowChat(say_pkt.clone())
    ));
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::CommonInputPrompt(Box::new(S2cCommonInputPrompt::new(0, 1, "T", 1, 10)))
    ));
    assert!(session.npc_dialog_view().is_some());
    assert!(session.common_input_view().is_some());
    assert!(feed_session_packet(
        &mut session,
        &sync_world_packet(101, ACTIVE_CENTER)
    ));
    assert_eq!(session.npc_dialog_view(), None);
    assert_eq!(session.common_input_view(), None);
    assert!(session.drain_outbound_packets().is_empty());

    // 7d: Local player death clears npc_dialog and common_input with 0 C2S bytes.
    assert!(feed_session_packet(
        &mut session,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));
    let _ = session.drain_outbound_packets();
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::PlayerShowChat(say_pkt)
    ));
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::CommonInputPrompt(Box::new(S2cCommonInputPrompt::new(1, 2, "N", 0, 10)))
    ));
    assert!(session.npc_dialog_view().is_some());
    assert!(session.common_input_view().is_some());

    let death_pkt = ServerPacket::NpcDeathSync(S2cNpcDeathSync {
        id: LOCAL_PLAYER_ID,
        param: 0,
    });
    assert!(feed_session_packet(&mut session, &death_pkt));
    assert_eq!(session.npc_dialog_view(), None);
    assert_eq!(session.common_input_view(), None);
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn show_chat_type_8_is_consumed_without_opening_a_dialog() {
    let (mut session, _camera) = setup_session();
    let chat_before = session.chat_view().messages.len();
    let type_8_pkt = S2cPlayerShowChat {
        msg_type: 8,
        color: 0xdead_beef,
        flag1: 0,
        flag2: 0,
        reserved: 0,
        msg: "Open('nvnHall', 0)".to_owned(),
        raw_msg_bytes: Box::default(),
    };
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::PlayerShowChat(type_8_pkt)
    ));
    assert_eq!(session.npc_dialog_view(), None);
    assert_eq!(session.chat_view().messages.len(), chat_before);
}

#[test]
fn say_scroll_row_clamps_and_resets_on_new_dialog() {
    let (mut session, _camera) = setup_session();
    session.open_extended_say_dialog(
        None,
        None,
        1,
        2,
        3,
        "Q",
        vec!["a".into(), "b".into(), "c".into()],
    );
    assert_eq!(session.npc_dialog_set_scroll_row(9), Some(2));
    assert!(matches!(
        session.npc_dialog_view(),
        Some(ActiveNpcDialogView::Say { scroll_row: 2, .. })
    ));

    session.open_extended_say_dialog(
        None,
        None,
        1,
        2,
        3,
        "Q",
        vec!["a".into(), "b".into(), "c".into()],
    );
    assert!(matches!(
        session.npc_dialog_view(),
        Some(ActiveNpcDialogView::Say { scroll_row: 0, .. })
    ));
}

#[test]
fn scenario_11_s2c_0x28_talk_b_callback_emits_c2s_0x55_0x01_once() {
    let (mut session, _camera) = setup_session();
    let talk_cb = S2cPlayerShowChat::with_raw_bytes(0, 0x1122_3344, 0, 2, 1, b"P1|P2\0".to_vec());
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::PlayerShowChat(talk_cb)
    ));

    // Advancing off page 1 keeps dialog open with zero outbound packets.
    assert!(session.npc_dialog_advance_talk());
    assert!(session.drain_outbound_packets().is_empty());

    // Closing final page emits one 10-byte C2S 0x55/0x01 (param1 = 0, param2 = dw_param).
    assert!(!session.npc_dialog_advance_talk());
    assert_eq!(session.npc_dialog_view(), None);
    let pkts = session.drain_outbound_packets();
    assert_eq!(pkts.len(), 1);
    let wire = encode_c2s(&pkts[0]);
    assert_eq!(wire, [0x55, 0x01, 0, 0, 0, 0, 0x44, 0x33, 0x22, 0x11]);

    // Calling advance again emits zero packets.
    assert!(!session.npc_dialog_advance_talk());
    assert!(session.drain_outbound_packets().is_empty());

    // Talk with b_callback == 0 emits zero packets on final-page close.
    let talk_no_cb = S2cPlayerShowChat::with_raw_bytes(0, 0x5566_7788, 0, 1, 0, b"Only\0".to_vec());
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::PlayerShowChat(talk_no_cb)
    ));
    assert!(!session.npc_dialog_advance_talk());
    assert_eq!(session.npc_dialog_view(), None);
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn scenario_12_s2c_0x28_say_and_talk_b_str_id_resolve_string_resources() {
    let (mut session, _camera) = setup_session();
    let table = StringResourceTable::from_tsv_bytes(
        b"42\t0\tChoose path\n100\t0\tLine one\n200\t0\tLine two\n",
    );
    session.set_string_resources(table);

    let talk_pkt = S2cPlayerShowChat::with_raw_bytes(0, 0, 1, 2, 0, b"100|200\0".to_vec());
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::PlayerShowChat(talk_pkt)
    ));
    assert_eq!(
        session.npc_dialog_view(),
        Some(ActiveNpcDialogView::Talk {
            pages: vec!["Line one".to_owned(), "Line two".to_owned()],
            page_index: 0,
        })
    );

    let say_payload = [42u32.to_le_bytes().as_slice(), b"Opt A|Opt B\0"].concat();
    let say_pkt = S2cPlayerShowChat::with_raw_bytes(1, 0x99, 1, 2, 0, say_payload);
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::PlayerShowChat(say_pkt)
    ));
    assert_eq!(
        session.npc_dialog_view(),
        Some(ActiveNpcDialogView::Say {
            speaker_npc_id: None,
            portrait_spr: None,
            question: "Choose path".to_owned(),
            options: vec!["Opt A".to_owned(), "Opt B".to_owned()],
            selected_index: 0,
            scroll_row: 0,
        })
    );
}

#[test]
fn countdown_step_ticks_silent_expiry_and_one_shot_choices() {
    let (mut session, _camera) = setup_session();

    // Silent local expiry after 5s (90 ticks at 18 TPS) emits 0 C2S packets.
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::CountDownDialog(S2cCountDownDialog::new(
            5,
            0x55AA_0001,
            "Duel?",
            vec!["Yes".into(), "No".into()],
        ))
    ));
    assert_eq!(session.countdown_dialog_remaining_ms(), Some(5_000));
    session.step_ticks(18);
    assert_eq!(session.countdown_dialog_remaining_ms(), Some(4_000));
    session.step_ticks(72);
    assert!(session.countdown_dialog_view().is_none());
    assert_eq!(session.countdown_dialog_remaining_ms(), None);
    assert!(session.drain_outbound_packets().is_empty());

    // FirstBtn (choice = 1) emits C2S 0x53 once.
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::CountDownDialog(S2cCountDownDialog::new(
            5,
            0x55AA_0002,
            "Duel?",
            vec!["Yes".into(), "No".into()],
        ))
    ));
    assert!(session.confirm_countdown_choice(1));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::CountDownChoice(C2sCountDownChoice {
            choice: 1,
            param: 0x55AA_0002,
        })]
    );
    assert!(!session.confirm_countdown_choice(0));
    assert!(session.drain_outbound_packets().is_empty());

    // BtnClose (choice = 0) emits C2S 0x53 once.
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::CountDownDialog(S2cCountDownDialog::new(
            5,
            0x55AA_0003,
            "Duel?",
            vec!["Yes".into(), "No".into()],
        ))
    ));
    assert!(session.confirm_countdown_choice(0));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::CountDownChoice(C2sCountDownChoice {
            choice: 0,
            param: 0x55AA_0003,
        })]
    );

    // Local cancel emits 0 C2S bytes.
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::CountDownDialog(S2cCountDownDialog::new(
            5,
            0x55AA_0004,
            "Duel?",
            vec!["Yes".into(), "No".into()],
        ))
    ));
    session.cancel_countdown_dialog();
    assert!(session.countdown_dialog_view().is_none());
    assert!(session.drain_outbound_packets().is_empty());
}
