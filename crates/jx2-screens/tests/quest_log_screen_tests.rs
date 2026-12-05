use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_nav::{MapRegionRect, ObstacleGrid, WorldPathGraph};
use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cSyncWorld};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNotify, C2sNotifyEnvelope, ClientPacket, ProtocolDispatcher, S2cSyncTaskValue,
    S2cTaskProgressPacked, S2cTaskProgressText, ServerPacket,
};
use jx2_quest::MainEventDef;
use jx2_screens::host::{
    compose_legacy_quest_log_layout, open_legacy_sprite_source, prepare_legacy_task_cancel_layout,
    world_item_layouts, ScreenHost, LEGACY_F11_QUEST_FRAME_HASH, LEGACY_F11_QUEST_PAGE_HASH,
    LEGACY_TASK_CANCEL_HASH, QUEST_MARKER_DRAW_TAG,
};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{load_layout_from_pak, DawnUiShell, LayoutLoader};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const F11_QUEST_LOG_HASH: u32 = 0x4A58_350B;
const SYSTEM_MENU_HASH: u32 = 0x4A58_3502;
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

fn world_host(vfs: &Arc<VirtualFileSystem>, shell: DawnUiShell) -> ScreenHost {
    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, vfs, None)
        .expect("attach_world_items should succeed");
    host
}

fn make_shell() -> DawnUiShell {
    DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    )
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

fn bind_local_player(host: &mut ScreenHost) {
    feed_s2c(
        host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 42,
            camp: 2,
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
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 0,
            map_y: 0,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Hero".to_string(),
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
        })),
    );
    let _ = host
        .world_session_mut()
        .expect("world session")
        .drain_outbound_packets();
}

fn key_down(code: KeyCode, is_repeat: bool) -> InputEvent {
    InputEvent::KeyDown { code, is_repeat }
}

fn mouse_down(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseDown {
        button: MouseButton::Left,
        logical: pos,
    }
}

fn mouse_up(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseUp {
        button: MouseButton::Left,
        logical: pos,
    }
}

#[test]
fn f11_toggles_quest_log_and_ignores_repeat() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, make_shell());

    let open_res = host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(F11_QUEST_LOG_HASH));
    assert!(open_res.consumed);
    assert!(open_res.redraw);

    let draw = host.draw_list(10, &metrics);
    assert!(draw.texts().any(|t| t.text.as_ref() == "QUEST LOG"));
    assert!(draw.texts().any(|t| t.text.as_ref() == "NO QUESTS"));

    let repeat_res = host.handle_input(&key_down(KeyCode::F11, true), 20, &metrics);
    assert_eq!(repeat_res.opened, None);
    assert_eq!(repeat_res.closed, None);

    let close_res = host.handle_input(&key_down(KeyCode::F11, false), 30, &metrics);
    assert_eq!(close_res.closed, Some(F11_QUEST_LOG_HASH));
    assert!(close_res.consumed);
    assert!(close_res.redraw);
    assert!(host.shell().screens().is_empty());
}

#[test]
fn esc_closes_quest_log_before_system_menu() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, make_shell());

    let open_res = host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(F11_QUEST_LOG_HASH));

    let first_esc = host.handle_input(&key_down(KeyCode::Escape, false), 20, &metrics);
    assert_eq!(first_esc.closed, Some(F11_QUEST_LOG_HASH));
    assert_eq!(first_esc.opened, None);
    assert!(host.shell().screens().is_empty());

    let second_esc = host.handle_input(&key_down(KeyCode::Escape, false), 30, &metrics);
    assert_eq!(second_esc.opened, Some(SYSTEM_MENU_HASH));
}

#[test]
fn modal_blocks_f11() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut shell = make_shell();
    assert!(shell.open_modal(SYSTEM_MENU_HASH));
    let mut host = world_host(&vfs, shell);

    let res = host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics);
    assert_eq!(res.opened, None);
    assert_eq!(res.closed, None);
    let hashes: Vec<u32> = host.shell().screens().iter().map(|s| s.hash).collect();
    assert_eq!(hashes, vec![SYSTEM_MENU_HASH]);
}

#[test]
fn quest_log_renders_live_states_and_selection() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, make_shell());
    bind_local_player(&mut host);

    let gtask_title = {
        let session = host.world_session_mut().unwrap();
        assert!(session.feed_network_frame(&[0x33, 0x18, 2, 0, 1, 0, 5, 0, 0, 0]));
        session.quest_catalog_mut().insert_main_event(
            7,
            MainEventDef {
                title: "MAIN 7".into(),
                finish_step: 3,
            },
        );
        assert!(session.feed_network_frame(&[0x50, 7, 0, 0, 0, 1, 0, 0, 0]));
        assert!(session.drain_outbound_packets().is_empty());
        session.quest_log_view().entries[0].title.clone()
    };

    let open_res = host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(F11_QUEST_LOG_HASH));

    let gtask_row_label = format!("{gtask_title} - ACTIVE");
    let draw_open = host.draw_list(10, &metrics);
    for expected in [
        "TASKS",
        gtask_row_label.as_str(),
        "WORLD QUESTS",
        "MAIN 7 - IN PROGRESS",
    ] {
        assert!(
            draw_open.texts().any(|t| t.text.as_ref() == expected),
            "expected text {expected:?}"
        );
    }
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    let main_quest = draw_open
        .texts()
        .find(|text| text.text.as_ref() == "MAIN 7 - IN PROGRESS")
        .unwrap()
        .rect
        .center();
    let click_res = host.handle_input(
        &mouse_down((main_quest.x as f32, main_quest.y as f32)),
        20,
        &metrics,
    );
    assert!(click_res.consumed);
    assert!(click_res.redraw);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    let draw_selected = host.draw_list(20, &metrics);
    let step_in_progress = draw_selected
        .texts()
        .find(|t| t.text.as_ref() == "STEP 1/3")
        .expect("STEP 1/3 must be drawn");
    assert_eq!(step_in_progress.color, [255, 255, 0]);

    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x50, 7, 0, 0, 0, 3, 0, 0, 0]));
    let draw_completed = host.draw_list(30, &metrics);
    assert!(draw_completed
        .texts()
        .any(|t| t.text.as_ref() == "MAIN 7 - COMPLETED"));
    let step_completed = draw_completed
        .texts()
        .find(|t| t.text.as_ref() == "STEP 3/3")
        .expect("STEP 3/3 must be drawn");
    assert_eq!(step_completed.color, [240, 240, 240]);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}

fn spawn_named_npc(host: &mut ScreenHost, id: u32, name: &str, mps: (i32, i32)) {
    feed_s2c(
        host,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id,
            position: PackedNpcPosition {
                mps_x: mps.0 as u32,
                mps_y: mps.1 as u32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: 1,
            kind: 6,
            series: 0,
            equipment: NpcNormalEquipRaw::default(),
            state_flags: 0,
            state_byte: 0,
            stats_3d_41: [0; 5],
            camp: 2,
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
            name: name.to_string(),
        })),
    );
}

#[test]
fn f11_renders_live_progress_and_wires_task_cancel_modal_0x425c3f5d() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, make_shell());
    bind_local_player(&mut host);

    {
        let session = host.world_session_mut().unwrap();
        session.quest_catalog_mut().parse_gtask_main_bytes(
            b"Task_Name\tTask_ID\tTask_Flag\tFrom_NPC\tTo_NPC\tEx_Condition\tFinish_Condition\tTask_Action\tTask_Prize\tCancel_Task\tSkip_Task\r\n\
              Comment\tComment\tComment\t\t\t\t\t\t\t\t\r\n\
              Wolf Hunt\t900\t0\tElder\tElder\t\t40900\t\t30020\t1\t-1\r\n",
        );
        session.quest_catalog_mut().parse_gtask_condition_bytes(
            b"Condition_ID\tType\tValue_1\tValue_2\tValue_3\tValue_4\tValue_5\tValue_6\r\n\
              40900\tKiller\tGrey Wolf\t5\t\t\t\tDefeat %d/5 Grey Wolf\r\n",
        );
        session.quest_catalog_mut().parse_f11_right_bytes(
            b"Task_ID\tMotherID\tTask_Target\tTask_Describe\tPrize_ID\tLevel\tTop\tValue2\tRemark\r\n\
              900\t0\tDefeat Grey Wolves\tProtect the village from wolves.\t30020\t10\t0\t\t\r\n",
        );
        session.quest_catalog_mut().parse_gtask_prize_bytes(
            b"Prize_ID\tType\tValue_1\tValue_2\tValue_3\tValue_4\tValue_5\tValue_6\tRemark\r\n\
              30020\tExp\t5000\t\t\t\t\t\t\r\n",
        );
        assert!(session.feed_network_frame(&[0x33, 0x18, 0, 0, 1, 0, 0x84, 0x03, 0, 0]));
    }
    feed_s2c(
        &mut host,
        &ServerPacket::TaskProgressText(S2cTaskProgressText::new(0x0021, "Grey Wolf 2/5")),
    );

    assert_eq!(
        host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics)
            .opened,
        Some(F11_QUEST_LOG_HASH)
    );
    let draw_open = host.draw_list(10, &metrics);
    let row_pos = draw_open
        .texts()
        .find(|t| t.text.as_ref() == "Wolf Hunt - IN PROGRESS")
        .expect("Wolf Hunt row must be drawn")
        .rect
        .center();
    host.handle_input(
        &mouse_down((row_pos.x as f32, row_pos.y as f32)),
        20,
        &metrics,
    );

    let draw_detail = host.draw_list(20, &metrics);
    assert!(draw_detail
        .texts()
        .any(|t| t.text.as_ref() == "Protect the village from wolves."));
    assert!(draw_detail
        .texts()
        .any(|t| t.text.as_ref() == "HINT: Defeat Grey Wolves"));
    assert!(draw_detail
        .texts()
        .any(|t| t.text.as_ref() == "PRIZE: Exp 5000"));
    assert!(draw_detail
        .texts()
        .any(|t| t.text.as_ref() == "Grey Wolf (2/5)"));

    // Update via S2C 0x98 to completion.
    feed_s2c(
        &mut host,
        &ServerPacket::TaskProgressPacked(S2cTaskProgressPacked::new(0x0021, 5, 5, "Grey Wolf")),
    );
    let draw_done = host.draw_list(25, &metrics);
    let prog_done = draw_done
        .texts()
        .find(|t| t.text.as_ref() == "Grey Wolf (5/5)")
        .expect("updated 5/5 progress must be drawn");
    assert_eq!(prog_done.color, [120, 255, 120]);

    // Click CANCEL QUEST -> opens KUiTaskCancel modal (0x425c3f5d) with 0 outbound packets.
    let cancel_btn = draw_done
        .texts()
        .find(|t| t.text.as_ref() == "CANCEL QUEST")
        .expect("CANCEL QUEST button must be drawn")
        .rect
        .center();
    let open_modal = host.handle_input(
        &mouse_down((cancel_btn.x as f32, cancel_btn.y as f32)),
        30,
        &metrics,
    );
    assert_eq!(open_modal.opened, Some(LEGACY_TASK_CANCEL_HASH));
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    // Click CANCEL on modal -> closes with 0 C2S bytes, and [Info] formats the title with no %s.
    let draw_modal = host.draw_list(30, &metrics);
    assert!(
        draw_modal
            .texts()
            .any(|t| t.text.as_ref() == "ABANDON QUEST [Wolf Hunt]?"),
        "fallback [Info] must format quest title into template"
    );
    assert!(
        !draw_modal.texts().any(|t| t.text.contains("%s")),
        "modal must not render literal %s"
    );
    assert!(
        !draw_modal.texts().any(|t| t.text.starts_with("CANCEL:")),
        "modal must not draw overlapping CANCEL: line"
    );
    let dismiss_btn = draw_modal
        .texts()
        .find(|t| t.text.as_ref() == "CANCEL")
        .expect("BtnCancel must be drawn")
        .rect
        .center();
    let dismiss_pt = (dismiss_btn.x as f32, dismiss_btn.y as f32);
    let _ = host.handle_input(&mouse_down(dismiss_pt), 40, &metrics);
    let dismiss_res = host.handle_input(&mouse_up(dismiss_pt), 45, &metrics);
    assert_eq!(dismiss_res.closed, Some(LEGACY_TASK_CANCEL_HASH));
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    // Reopen modal and click CONFIRM -> emits 6-byte C2S 0x26 sub 0x33 (NEVER 0x4a).
    let reopen = host.handle_input(
        &mouse_down((cancel_btn.x as f32, cancel_btn.y as f32)),
        50,
        &metrics,
    );
    assert_eq!(reopen.opened, Some(LEGACY_TASK_CANCEL_HASH));
    let draw_modal2 = host.draw_list(50, &metrics);
    let confirm_btn = draw_modal2
        .texts()
        .find(|t| t.text.as_ref() == "CONFIRM")
        .expect("BtnConfirm must be drawn")
        .rect
        .center();
    let confirm_pt = (confirm_btn.x as f32, confirm_btn.y as f32);
    let _ = host.handle_input(&mouse_down(confirm_pt), 60, &metrics);
    let confirm_res = host.handle_input(&mouse_up(confirm_pt), 65, &metrics);
    assert_eq!(confirm_res.closed, Some(LEGACY_TASK_CANCEL_HASH));
    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(
            C2sNotify::cancel_gtask(900)
        ))]
    );
}

#[test]
fn f11_action_point_click_starts_same_map_automove() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, make_shell());
    bind_local_player(&mut host);
    spawn_named_npc(&mut host, 3001, "Yue Buqun", (1000, 1950));

    {
        let session = host.world_session_mut().unwrap();
        session.quest_catalog_mut().parse_gtask_main_bytes(
            b"Task_Name\tTask_ID\tCancel_Task\r\n\
              Comment\tComment\t\r\n\
              Meet Yue\t901\t-1\r\n",
        );
        session.quest_catalog_mut().parse_f11_right_bytes(
            b"Task_ID\tMotherID\tTask_Target\tTask_Describe\r\n\
              901\t0\tTalk to <ActionPoint=Yue Buqun,talk>Yue Buqun</ActionPoint>\tFind Yue Buqun.\r\n",
        );
        assert!(session.feed_network_frame(&[0x33, 0x18, 0, 0, 1, 0, 0x85, 0x03, 0, 0]));
        let _ = session.drain_outbound_packets();
    }

    assert_eq!(
        host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics)
            .opened,
        Some(F11_QUEST_LOG_HASH)
    );
    let draw_open = host.draw_list(10, &metrics);
    let row_pos = draw_open
        .texts()
        .find(|t| t.text.as_ref() == "Meet Yue - ACTIVE")
        .expect("Meet Yue row must be drawn")
        .rect
        .center();
    host.handle_input(
        &mouse_down((row_pos.x as f32, row_pos.y as f32)),
        20,
        &metrics,
    );

    let draw_detail = host.draw_list(20, &metrics);
    let go_btn = draw_detail
        .texts()
        .find(|t| t.text.as_ref() == "GO TO: Yue Buqun")
        .expect("ActionPoint link button must be drawn")
        .rect
        .center();
    let click_res = host.handle_input(
        &mouse_down((go_btn.x as f32, go_btn.y as f32)),
        30,
        &metrics,
    );
    assert!(click_res.consumed);
    let session = host.world_session_mut().unwrap();
    assert_eq!(session.pending_talk_npc_id(), Some(3001));
    assert!(
        !session.drain_outbound_packets().is_empty(),
        "ActionPoint click must queue same-map movement"
    );
}

fn legacy_pak_host(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let mut docs = world_item_layouts();
    {
        let borrowed = source.borrow();
        let archives = borrowed.archives();
        let qframe_pak = archives
            .iter()
            .find(|p| p.contains_hash(LEGACY_F11_QUEST_FRAME_HASH))
            .expect("0x30cd8627 must exist in ui.pak");
        let qpage_pak = archives
            .iter()
            .find(|p| p.contains_hash(LEGACY_F11_QUEST_PAGE_HASH))
            .expect("0x617a4d01 must exist in ui.pak");
        let qframe =
            load_layout_from_pak(qframe_pak, LEGACY_F11_QUEST_FRAME_HASH).expect("load 0x30cd8627");
        let qpage =
            load_layout_from_pak(qpage_pak, LEGACY_F11_QUEST_PAGE_HASH).expect("load 0x617a4d01");
        docs.push(compose_legacy_quest_log_layout(&qframe, &qpage));

        let qcancel_pak = archives
            .iter()
            .find(|p| p.contains_hash(LEGACY_TASK_CANCEL_HASH))
            .expect("0x425c3f5d must exist in ui.pak");
        let qcancel =
            load_layout_from_pak(qcancel_pak, LEGACY_TASK_CANCEL_HASH).expect("load 0x425c3f5d");
        docs.push(prepare_legacy_task_cancel_layout(&qcancel));
    }
    let mut loader = LayoutLoader::from_docs(docs);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(
        loader,
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    shell.set_sprite_dimensions(Box::new(source));
    let mut host = world_host(vfs, shell);
    bind_local_player(&mut host);
    host
}

#[test]
fn legacy_pak_f11_and_task_cancel_0x425c3f5d_format_info_and_release_drag() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = legacy_pak_host(&vfs);
    spawn_named_npc(&mut host, 3009, "Elder Lin", (1000, 1950));

    {
        let session = host.world_session_mut().unwrap();
        session.quest_catalog_mut().parse_gtask_main_bytes(
            b"Task_Name\tTask_ID\tCancel_Task\r\n\
              Comment\tComment\t\r\n\
              Wolf Hunt\t902\t1\r\n",
        );
        session.quest_catalog_mut().parse_f11_right_bytes(
            b"Task_ID\tMotherID\tTask_Target\tTask_Describe\r\n\
              902\t0\tTalk to <ActionPoint=Elder Lin,talk>Elder Lin</ActionPoint>\tProtect the village.\r\n",
        );
        assert!(session.feed_network_frame(&[0x33, 0x18, 0, 0, 1, 0, 0x86, 0x03, 0, 0]));
        let _ = session.drain_outbound_packets();
    }

    // F11 opens legacy 0x30cd8627 frame ([ImgMain] Moveable=1).
    assert_eq!(
        host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics)
            .opened,
        Some(LEGACY_F11_QUEST_FRAME_HASH)
    );
    let draw_open = host.draw_list(10, &metrics);
    let row_pos = draw_open
        .texts()
        .find(|t| t.text.as_ref() == "Wolf Hunt - ACTIVE")
        .expect("Wolf Hunt row must be drawn on legacy F11")
        .rect
        .center();
    host.handle_input(
        &mouse_down((row_pos.x as f32, row_pos.y as f32)),
        20,
        &metrics,
    );
    host.handle_input(
        &mouse_up((row_pos.x as f32, row_pos.y as f32)),
        22,
        &metrics,
    );

    // Click GO TO: button on legacy Moveable F11 -> cancels F11 drag and starts auto-move.
    let draw_detail = host.draw_list(25, &metrics);
    let go_btn = draw_detail
        .texts()
        .find(|t| t.text.starts_with("GO TO:"))
        .expect("GO TO: button must be drawn on legacy F11")
        .rect
        .center();
    let go_res = host.handle_input(
        &mouse_down((go_btn.x as f32, go_btn.y as f32)),
        30,
        &metrics,
    );
    assert!(go_res.consumed);
    let f11_screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F11_QUEST_FRAME_HASH)
        .expect("legacy F11 screen must be open");
    assert!(
        !f11_screen.tree.is_dragging() && f11_screen.tree.captured().is_none(),
        "clicking GO TO: must cancel F11 drag and capture"
    );
    let _ = host.handle_input(&mouse_up((go_btn.x as f32, go_btn.y as f32)), 32, &metrics);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();

    // Click CANCEL QUEST on legacy Moveable F11 -> cancels F11 drag and opens real ui.pak 0x425c3f5d.
    let cancel_btn = draw_detail
        .texts()
        .find(|t| t.text.as_ref() == "CANCEL QUEST")
        .expect("CANCEL QUEST button must be drawn on legacy F11")
        .rect
        .center();
    let open_modal = host.handle_input(
        &mouse_down((cancel_btn.x as f32, cancel_btn.y as f32)),
        40,
        &metrics,
    );
    assert_eq!(open_modal.opened, Some(LEGACY_TASK_CANCEL_HASH));
    let f11_screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F11_QUEST_FRAME_HASH)
        .expect("legacy F11 screen must still be open behind modal");
    assert!(
        !f11_screen.tree.is_dragging() && f11_screen.tree.captured().is_none(),
        "clicking CANCEL QUEST must cancel F11 drag and capture so modal receives mouse events"
    );
    let _ = host.handle_input(
        &mouse_up((cancel_btn.x as f32, cancel_btn.y as f32)),
        42,
        &metrics,
    );

    // Real ui.pak 0x425c3f5d [Info] formats the quest title with NO literal %s and NO overlapping CANCEL: text.
    let draw_modal = host.draw_list(45, &metrics);
    let info_cmd = draw_modal
        .texts()
        .find(|t| t.text.contains("[Wolf Hunt]"))
        .expect("real ui.pak 0x425c3f5d [Info] must render formatted quest title");
    assert!(
        !draw_modal.texts().any(|t| t.text.contains("%s")),
        "real ui.pak 0x425c3f5d must not render literal %s"
    );
    assert!(
        !draw_modal.texts().any(|t| t.text.starts_with("CANCEL:")),
        "real ui.pak 0x425c3f5d must not draw overlapping CANCEL: line"
    );

    let modal_screen = host
        .shell()
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == LEGACY_TASK_CANCEL_HASH)
        .expect("0x425c3f5d modal must be open");
    let btn_confirm_rect = modal_screen
        .tree
        .find("BtnConfirm")
        .and_then(|id| modal_screen.tree.widget(id))
        .expect("BtnConfirm widget")
        .absolute;
    let btn_cancel_rect = modal_screen
        .tree
        .find("BtnCancel")
        .and_then(|id| modal_screen.tree.widget(id))
        .expect("BtnCancel widget")
        .absolute;
    assert!(
        info_cmd.rect.intersect(&btn_confirm_rect).is_empty()
            && info_cmd.rect.intersect(&btn_cancel_rect).is_empty(),
        "[Info] text {:?} must not overlap BtnConfirm {:?} or BtnCancel {:?}",
        info_cmd.rect,
        btn_confirm_rect,
        btn_cancel_rect
    );

    // Click BtnCancel on real 0x425c3f5d -> closes modal with 0 C2S bytes.
    let dismiss_pt = (
        btn_cancel_rect.center().x as f32,
        btn_cancel_rect.center().y as f32,
    );
    let _ = host.handle_input(&mouse_down(dismiss_pt), 50, &metrics);
    let dismiss_res = host.handle_input(&mouse_up(dismiss_pt), 55, &metrics);
    assert_eq!(dismiss_res.closed, Some(LEGACY_TASK_CANCEL_HASH));
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    // Reopen and click BtnConfirm -> emits C2S 0x26 sub 0x33 (C2sNotify::cancel_gtask(902)).
    let reopen = host.handle_input(
        &mouse_down((cancel_btn.x as f32, cancel_btn.y as f32)),
        60,
        &metrics,
    );
    assert_eq!(reopen.opened, Some(LEGACY_TASK_CANCEL_HASH));
    let _ = host.handle_input(
        &mouse_up((cancel_btn.x as f32, cancel_btn.y as f32)),
        62,
        &metrics,
    );
    let confirm_pt = (
        btn_confirm_rect.center().x as f32,
        btn_confirm_rect.center().y as f32,
    );
    let _ = host.handle_input(&mouse_down(confirm_pt), 70, &metrics);
    let confirm_res = host.handle_input(&mouse_up(confirm_pt), 75, &metrics);
    assert_eq!(confirm_res.closed, Some(LEGACY_TASK_CANCEL_HASH));
    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(
            C2sNotify::cancel_gtask(902)
        ))]
    );
}

#[test]
fn screen_host_draws_and_clears_overhead_npc_quest_markers() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs, make_shell());
    bind_local_player(&mut host);

    feed_s2c(
        &mut host,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id: 2001,
            position: PackedNpcPosition {
                mps_x: 64,
                mps_y: 64,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: 1,
            kind: 6,
            series: 0,
            equipment: NpcNormalEquipRaw::default(),
            state_flags: 0,
            state_byte: 0,
            stats_3d_41: [0; 5],
            camp: 2,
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
            name: "Dã Tẩu".to_string(),
        })),
    );

    let metrics = FixedMetrics { per_char: 7 };
    let marker_labels = |h: &ScreenHost| -> Vec<String> {
        h.draw_list(0, &metrics)
            .texts()
            .filter(|cmd| cmd.widget == QUEST_MARKER_DRAW_TAG)
            .map(|cmd| cmd.text.to_string())
            .collect()
    };

    assert!(marker_labels(&host).is_empty());

    feed_s2c(
        &mut host,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 1,
            value: 100,
        }),
    );
    assert_eq!(marker_labels(&host), vec!["!".to_string()]);

    feed_s2c(
        &mut host,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 1,
            value: 6,
        }),
    );
    assert_eq!(marker_labels(&host), vec!["?".to_string()]);

    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 2,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    assert!(marker_labels(&host).is_empty());
}

#[test]
fn f11_cross_map_action_point_click_starts_cross_map_auto_move() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, make_shell());
    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    {
        let session = host.world_session_mut().unwrap();
        let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 2, 2));
        for ry in 0..=2 {
            for rx in 0..=2 {
                grid.insert_raw_region(RegionCoord::new(rx, ry), [[0u8; 32]; 16]);
            }
        }
        session.sim.world.obstacle_grid = Some(grid);
        let graph = WorldPathGraph::parse(
            "SourceMapId\tTargetMapId\tType\tSourceScriptFile\tPosition_0\n\
             100\t200\t3\t\\script\\trap\\100_200.lua\t10;10\n",
            None,
        )
        .expect("parse fixture graph");
        session.attach_world_path(graph);
    }
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 42,
            camp: 2,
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
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 64,
            map_y: 64,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Hero".to_string(),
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
        })),
    );
    {
        let session = host.world_session_mut().unwrap();
        session.quest_catalog_mut().parse_gtask_main_bytes(
            b"Task_Name\tTask_ID\tCancel_Task\r\n\
              Comment\tComment\t\r\n\
              CrossMap Quest\t910\t-1\r\n",
        );
        session.quest_catalog_mut().parse_f11_right_bytes(
            b"Task_ID\tMotherID\tTask_Target\tTask_Describe\r\n\
              910\t0\tVisit <ActionPoint=Bianjing Elder,talk,200,512,512>Bianjing Elder</ActionPoint>\tTravel to Bianjing.\r\n",
        );
        assert!(session.feed_network_frame(&[0x33, 0x18, 0, 0, 1, 0, 0x8e, 0x03, 0, 0]));
        let _ = session.drain_outbound_packets();
    }

    assert_eq!(
        host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics)
            .opened,
        Some(F11_QUEST_LOG_HASH)
    );
    let draw_open = host.draw_list(10, &metrics);
    let row_pos = draw_open
        .texts()
        .find(|t| t.text.as_ref() == "CrossMap Quest - ACTIVE")
        .expect("CrossMap Quest row must be drawn")
        .rect
        .center();
    host.handle_input(
        &mouse_down((row_pos.x as f32, row_pos.y as f32)),
        20,
        &metrics,
    );

    let draw_detail = host.draw_list(20, &metrics);
    let go_btn = draw_detail
        .texts()
        .find(|t| t.text.as_ref() == "GO TO: Bianjing Elder")
        .expect("ActionPoint link button must be drawn")
        .rect
        .center();
    let click_res = host.handle_input(
        &mouse_down((go_btn.x as f32, go_btn.y as f32)),
        30,
        &metrics,
    );
    assert!(click_res.consumed);
    let session = host.world_session_mut().unwrap();
    assert!(
        session.has_active_cross_map_plan(),
        "F11 cross-map ActionPoint click must activate CrossMapPlan"
    );
    assert_eq!(
        session
            .auto_move
            .cross_map_plan()
            .unwrap()
            .expected_next_map_id(),
        Some(200)
    );
    assert!(
        !session.drain_outbound_packets().is_empty(),
        "cross-map ActionPoint click must queue hop-0 movement"
    );
}
