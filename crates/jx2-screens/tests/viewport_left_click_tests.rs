use std::path::Path;
use std::sync::{Arc, OnceLock};

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_protocol::npc::{
    C2sNpcCommandSync, NpcCommandKind, NpcMinFlags, NpcNormalEquipRaw, PackedNpcPosition,
    S2cNpcMinSync, S2cNpcNormalSync,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNotifyEnvelope, ClientPacket, ProtocolDispatcher, S2cCommonInputPrompt, S2cObjAddSync,
    S2cObjSyncPayload, S2cStallAdvSync, S2cSyncWorld, ServerPacket,
};
use jx2_render::{IsometricCamera, WorldMpsCoord};
use jx2_screens::host::{world_item_layouts, ScreenHost};
use jx2_screens::{pick_ground_object, pick_world_entity, WorldHoverTarget};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{parse_layout, DawnUiShell, LayoutLoader, PointI};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    build_overhead_with_offset, NpcDoing, RegionCoord, WorldSimulation,
    NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const LOCAL_PLAYER_ID: u32 = 1001;
const LOCAL_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const SKILL_NORMAL_ATTACK: u16 = 1;
const TEST_UI_HASH: u32 = 0x5A58_9001;

fn real_vfs() -> Arc<VirtualFileSystem> {
    static CACHED_VFS: OnceLock<Arc<VirtualFileSystem>> = OnceLock::new();
    Arc::clone(CACHED_VFS.get_or_init(|| {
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
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
        Arc::new(vfs)
    }))
}

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    let session = host.world_session_mut().expect("world session");
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly: {packet:?}"
    );
}

fn world_host(extra_window: Option<&[u8]>) -> ScreenHost {
    world_host_with_viewport(VIEWPORT, extra_window)
}

fn world_host_with_viewport(viewport: (u32, u32), extra_window: Option<&[u8]>) -> ScreenHost {
    let vfs = real_vfs();
    let mut docs = world_item_layouts();
    if let Some(ini) = extra_window {
        docs.push(parse_layout(ini, TEST_UI_HASH));
    }
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (viewport.0 as i32, viewport.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    if extra_window.is_some() {
        assert!(shell.open(TEST_UI_HASH));
    }
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new(viewport, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");

    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(3, 3).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_PLAYER_ID,
            sex: u8::from(RoleSex::Male),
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
            field_1f: 100,
            life: 100,
            field_27: 100,
            mana: 100,
            field_2f: 0,
            attr_11_raw: 100,
            field_33: 0,
            map_x: LOCAL_MPS.0,
            map_y: LOCAL_MPS.1,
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
        let session = host.world_session_mut().expect("world session");
        session
            .sim
            .world
            .local_skills
            .apply_learned_level(SKILL_NORMAL_ATTACK, 1);
        assert!(session.select_left_skill(SKILL_NORMAL_ATTACK, None));
        let _ = session.drain_outbound_packets();
    }
    host.tick(10);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();
    host
}

fn spawn_npc(host: &mut ScreenHost, dw_id: u32, kind: u8, camp: u8, name: &str, mps: (i32, i32)) {
    feed_s2c(
        host,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id: dw_id,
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
            name: name.to_owned(),
        })),
    );
}

fn spawn_ground_obj_with_kind(
    host: &mut ScreenHost,
    obj_id: u32,
    data_id: i32,
    kind: u8,
    mps: (i32, i32),
    raw_name: &[u8],
) {
    host.world_session_mut()
        .unwrap()
        .sim
        .world
        .ground_objects
        .register_data_kind(data_id, kind);
    feed_s2c(
        host,
        &ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(S2cObjSyncPayload {
            dir: 0,
            obj_id,
            data_id,
            map_x: mps.0,
            map_y: mps.1,
            param1: 0,
            param0: 0,
            state: 0,
            color_or_flag: 0,
            sound_flag: false,
            have_name: true,
            raw_name: raw_name.to_vec(),
        }))),
    );
}

fn spawn_ground_obj(host: &mut ScreenHost, obj_id: u32, mps: (i32, i32)) {
    spawn_ground_obj_with_kind(host, obj_id, 1, 3, mps, b"SilverDrop");
}

fn camera_at_local() -> IsometricCamera {
    IsometricCamera::with_focus(LOCAL_MPS.0, LOCAL_MPS.1, VIEWPORT.0, VIEWPORT.1)
}

fn left_down(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseDown {
        button: MouseButton::Left,
        logical: pos,
    }
}

fn left_up(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseUp {
        button: MouseButton::Left,
        logical: pos,
    }
}

fn mouse_move(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseMove {
        logical: pos,
        physical: (f64::from(pos.0), f64::from(pos.1)),
    }
}

fn selected_dw_id(host: &ScreenHost) -> Option<u32> {
    let world = &host.world_session()?.sim.world;
    let key = world.selected_entity()?;
    world.get(key).map(|e| e.dw_id)
}

#[test]
fn ui_click_does_not_emit_world_move_or_engage_hold() {
    let panel = b"[Main]\n._WndType=WndWindow\nLeft=40\nTop=40\nWidth=160\nHeight=120\n\n\
                  [Btn]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=30\n$Label=OK\n";
    let mut host = world_host(Some(panel));
    let metrics = FixedMetrics { per_char: 7 };

    let res = host.handle_input(&left_down((90.0, 65.0)), 100, &metrics);
    assert!(res.consumed);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    // Dragging after clicking UI must NOT re-issue movement.
    let _ = host.handle_input(&mouse_move((420.0, 320.0)), 250, &metrics);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}

#[test]
fn stall_banner_click_prioritizes_stall_over_npc_and_ground_move() {
    let mut host = world_host(None);
    let metrics = FixedMetrics { per_char: 7 };
    let seller_mps = (LOCAL_MPS.0 + 96, LOCAL_MPS.1 + 32);

    spawn_npc(&mut host, 2101, 5, 1, "SellerA", seller_mps);
    // Also spawn a friendly Dialoger NPC at the exact same position to prove stall banner wins priority.
    spawn_npc(&mut host, 2102, 6, 1, "BehindNpc", seller_mps);
    feed_s2c(
        &mut host,
        &ServerPacket::NpcMinSync(S2cNpcMinSync {
            id: 2101,
            life_percent: 100,
            dir: 0,
            flags: NpcMinFlags {
                bit14: false,
                bit15: true,
                value3: 1,
                flag2: 2,
                camp_raw: 1,
                bit28: false,
                bit29: false,
                bit30: false,
            },
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::StallAdvSync(S2cStallAdvSync::new(2101, "Tiem Thuoc")),
    );
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();

    let hit = {
        let camera = camera_at_local();
        let session = host.world_session().unwrap();
        let key = session.sim.world.get_by_dw_id(2101).unwrap();
        let overlay = build_overhead_with_offset(
            &session.sim.world,
            key,
            &camera,
            &session.sim.palette,
            &session.sim.overhead_options,
            (0.0, 0.0),
        )
        .unwrap();
        overlay.stall_banner_hit.expect("stall banner hit box")
    };
    let click_x = ((hit.left + hit.right) / 2) as f32;
    let click_y = ((hit.top + hit.bottom) / 2) as f32;

    let res = host.handle_input(&left_down((click_x, click_y)), 100, &metrics);
    assert!(res.consumed);
    // Neither NPC talk nor walkable ground move may fire on stall banner click.
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
    // Dragging after clicking a stall banner must not engage left-hold move.
    host.tick(250);
    let _ = host.handle_input(&mouse_move((click_x + 40.0, click_y + 20.0)), 250, &metrics);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}

#[test]
fn friendly_npc_click_emits_talk_in_range_and_approach_when_far() {
    let metrics = FixedMetrics { per_char: 7 };

    // Near Dialoger NPC (< 1024 MPS) -> immediate C2S 0x23 cmd=4 (talk).
    let mut host = world_host(None);
    let cam = camera_at_local();
    let near_mps = (LOCAL_MPS.0 + 96, LOCAL_MPS.1 + 32);
    spawn_npc(&mut host, 2201, 6, 1, "NearDialoger", near_mps);
    let near_pt = cam.world_to_screen(WorldMpsCoord::new(near_mps.0, near_mps.1, 0));

    let res = host.handle_input(&left_down((near_pt.x, near_pt.y - 20.0)), 100, &metrics);
    assert!(res.consumed);
    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::NpcCommandSync(C2sNpcCommandSync::talk(2201))]
    );

    // Far Dialoger NPC (> 1024 MPS) projected inside a wide viewport -> queues pending_talk_npc_id + approach move.
    let wide_viewport = (1600, 1000);
    let mut far_host = world_host_with_viewport(wide_viewport, None);
    let wide_cam =
        IsometricCamera::with_focus(LOCAL_MPS.0, LOCAL_MPS.1, wide_viewport.0, wide_viewport.1);
    let far_mps = (LOCAL_MPS.0 + 600, LOCAL_MPS.1 - 850);
    spawn_npc(&mut far_host, 2202, 6, 1, "FarDialoger", far_mps);
    let far_pt = wide_cam.world_to_screen(WorldMpsCoord::new(far_mps.0, far_mps.1, 0));
    assert!(
        (0.0..wide_viewport.0 as f32).contains(&far_pt.x)
            && (0.0..wide_viewport.1 as f32).contains(&far_pt.y),
        "far NPC must project inside viewport, got {far_pt:?}"
    );

    let res_far = far_host.handle_input(&left_down((far_pt.x, far_pt.y - 20.0)), 200, &metrics);
    assert!(res_far.consumed);
    assert_eq!(
        far_host.world_session().unwrap().pending_talk_npc_id(),
        Some(2202)
    );
    let outbound = far_host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets();
    assert!(
        outbound.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::MoveTo
        )),
        "far NPC click must emit approach MoveTo, got {outbound:?}"
    );
    assert!(
        !outbound.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::Target
        )),
        "far NPC click must not emit immediate Target (talk), got {outbound:?}"
    );
}

#[test]
fn ground_object_click_emits_pick_obj_in_range_and_approach_when_far() {
    let mut host = world_host(None);
    let metrics = FixedMetrics { per_char: 7 };
    let cam = camera_at_local();

    // Near KObj (<= 200 MPS) -> immediate C2S 0x26/0x03 pick_obj.
    let near_mps = (LOCAL_MPS.0 + 64, LOCAL_MPS.1 + 32);
    spawn_ground_obj(&mut host, 5001, near_mps);
    let near_pt = cam.world_to_screen(WorldMpsCoord::new(near_mps.0, near_mps.1, 0));

    let res = host.handle_input(&left_down((near_pt.x, near_pt.y)), 100, &metrics);
    assert!(res.consumed);
    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::pick_obj(5001))]
    );

    // Far KObj (> 200 MPS) -> queues pending_pickup_obj_id and emits approach move.
    let far_mps = (LOCAL_MPS.0 + 260, LOCAL_MPS.1 + 64);
    spawn_ground_obj(&mut host, 5002, far_mps);
    let far_pt = cam.world_to_screen(WorldMpsCoord::new(far_mps.0, far_mps.1, 0));

    let res_far = host.handle_input(&left_down((far_pt.x, far_pt.y)), 200, &metrics);
    assert!(res_far.consumed);
    assert_eq!(
        host.world_session().unwrap().pending_pickup_obj_id(),
        Some(5002)
    );
    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        outbound
            .iter()
            .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))),
        "far KObj click must emit approach move, got {outbound:?}"
    );
}

#[test]
fn hostile_mob_click_selects_and_attacks_in_range_or_chases_out_of_range() {
    let metrics = FixedMetrics { per_char: 7 };
    let cam = camera_at_local();

    // Near hostile mob -> selects target and emits C2S 0x23 Attack command.
    let mut near_host = world_host(None);
    let near_mps = (LOCAL_MPS.0 + 40, LOCAL_MPS.1 + 20);
    spawn_npc(&mut near_host, 3101, 0, 2, "NearMob", near_mps);
    let near_pt = cam.world_to_screen(WorldMpsCoord::new(near_mps.0, near_mps.1, 0));

    let res = near_host.handle_input(&left_down((near_pt.x, near_pt.y - 20.0)), 100, &metrics);
    assert!(res.consumed);
    assert_eq!(selected_dw_id(&near_host), Some(3101));
    let outbound = near_host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets();
    assert!(
        outbound.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(C2sNpcCommandSync {
                cmd_kind: NpcCommandKind::Attack,
                ..
            })
        )),
        "in-range hostile mob click must emit Attack command, got {outbound:?}"
    );

    // Out-of-range hostile mob -> selects target and emits chase move (C2S 0x23).
    let mut far_host = world_host(None);
    let far_mps = (LOCAL_MPS.0 + 280, LOCAL_MPS.1 + 120);
    spawn_npc(&mut far_host, 3102, 0, 2, "FarMob", far_mps);
    let far_pt = cam.world_to_screen(WorldMpsCoord::new(far_mps.0, far_mps.1, 0));

    let res_far = far_host.handle_input(&left_down((far_pt.x, far_pt.y - 20.0)), 200, &metrics);
    assert!(res_far.consumed);
    assert_eq!(selected_dw_id(&far_host), Some(3102));
    let outbound_far = far_host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets();
    assert!(
        outbound_far.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::MoveTo
        )),
        "out-of-range hostile mob click must emit chase MoveTo, got {outbound_far:?}"
    );
    assert!(
        !outbound_far.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::Attack
        )),
        "out-of-range hostile mob click must not emit immediate Attack, got {outbound_far:?}"
    );
}

#[test]
fn empty_ground_click_and_left_hold_move_reissue_until_mouse_up() {
    let mut host = world_host(None);
    let metrics = FixedMetrics { per_char: 7 };

    // Initial Left-click on empty ground emits C2S 0x23.
    let res = host.handle_input(&left_down((480.0, 340.0)), 100, &metrics);
    assert!(res.redraw);
    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        matches!(
            outbound.as_slice(),
            [ClientPacket::NpcCommandSync(C2sNpcCommandSync { .. })]
        ),
        "empty ground click must emit C2S 0x23, got {outbound:?}"
    );

    // MouseMove within 100ms debounce (< 100ms) does NOT re-issue move even after a tick.
    host.tick(160);
    let _ = host.handle_input(&mouse_move((520.0, 360.0)), 160, &metrics);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    // Advance simulation clock within debounce (< 100ms after 100) so cmd_emitter loop_rate
    // advances without tick() emitting C2S 0x23.
    host.tick(190);
    assert!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "tick within 100ms debounce must not emit C2S 0x23"
    );

    // MouseMove at >= 100ms after last_hold_move_ms (280 - 100 = 180ms) directly emits C2S 0x23.
    let _ = host.handle_input(&mouse_move((540.0, 380.0)), 280, &metrics);
    let outbound_hold = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        matches!(
            outbound_hold.as_slice(),
            [ClientPacket::NpcCommandSync(C2sNpcCommandSync { .. })]
        ),
        "left-hold MouseMove after 100ms must re-issue C2S 0x23, got {outbound_hold:?}"
    );

    // MouseUp Left clears left_world_move_held; subsequent MouseMove emits nothing.
    let _ = host.handle_input(&left_up((540.0, 380.0)), 290, &metrics);
    host.tick(410);
    host.tick(470);
    let _ = host.handle_input(&mouse_move((580.0, 400.0)), 470, &metrics);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    // Focus loss also clears left_world_move_held.
    let _ = host.handle_input(&left_down((480.0, 340.0)), 500, &metrics);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();
    let _ = host.handle_input(&InputEvent::WindowFocusChanged(false), 550, &metrics);
    host.tick(650);
    host.tick(710);
    let _ = host.handle_input(&mouse_move((520.0, 360.0)), 710, &metrics);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}

#[test]
fn mouse_move_updates_hovered_world_target_and_pickers_break_ties_correctly() {
    let mut host = world_host(None);
    let metrics = FixedMetrics { per_char: 7 };
    let cam = camera_at_local();

    // Two overlapping mobs: back mob (smaller Y) and front mob (larger Y -> larger screen s.y).
    let back_mps = (LOCAL_MPS.0 + 120, LOCAL_MPS.1 - 20);
    let front_mps = (LOCAL_MPS.0 + 120, LOCAL_MPS.1 + 10);
    spawn_npc(&mut host, 4101, 0, 2, "BackMob", back_mps);
    spawn_npc(&mut host, 4102, 0, 2, "FrontMob", front_mps);

    // Dead mob even further in front must be skipped by pick_world_entity.
    let dead_mps = (LOCAL_MPS.0 + 120, LOCAL_MPS.1 + 20);
    spawn_npc(&mut host, 4103, 0, 2, "DeadMob", dead_mps);
    {
        let session = host.world_session_mut().unwrap();
        let key = session.sim.world.get_by_dw_id(4103).unwrap();
        session.sim.world.get_mut(key).unwrap().doing = NpcDoing::Death;
    }

    // Two overlapping ground objects: pick_ground_object selects closest squared distance.
    let obj_a_mps = (LOCAL_MPS.0 - 120, LOCAL_MPS.1 + 40);
    let obj_b_mps = (LOCAL_MPS.0 - 110, LOCAL_MPS.1 + 40);
    spawn_ground_obj(&mut host, 6001, obj_a_mps);
    spawn_ground_obj(&mut host, 6002, obj_b_mps);

    // Direct picker assertions:
    let front_pt = cam.world_to_screen(WorldMpsCoord::new(front_mps.0, front_mps.1, 0));
    let hover_ent_pt = PointI::new(
        front_pt.x.round() as i32,
        (front_pt.y - 20.0).round() as i32,
    );
    assert_eq!(
        pick_world_entity(host.world_session().unwrap(), &cam, hover_ent_pt),
        Some(4102),
        "pick_world_entity must pick front-most live entity (largest s.y) and skip Death"
    );

    let obj_b_pt = cam.world_to_screen(WorldMpsCoord::new(obj_b_mps.0, obj_b_mps.1, 0));
    let hover_obj_pt = PointI::new(obj_b_pt.x.round() as i32, obj_b_pt.y.round() as i32);
    assert_eq!(
        pick_ground_object(host.world_session().unwrap(), &cam, hover_obj_pt),
        Some(6002),
        "pick_ground_object must pick closest squared cursor distance"
    );

    // Local player at center must NOT be picked.
    let local_pt = cam.world_to_screen(WorldMpsCoord::new(LOCAL_MPS.0, LOCAL_MPS.1, 0));
    assert_eq!(
        pick_world_entity(
            host.world_session().unwrap(),
            &cam,
            PointI::new(
                local_pt.x.round() as i32,
                (local_pt.y - 20.0).round() as i32
            ),
        ),
        None
    );

    // MouseMove over entity -> hovered_world_target == Some(Entity(4102)).
    let _ = host.handle_input(
        &mouse_move((hover_ent_pt.x as f32, hover_ent_pt.y as f32)),
        100,
        &metrics,
    );
    assert_eq!(
        host.hovered_world_target(),
        Some(WorldHoverTarget::Entity(4102))
    );

    // MouseMove over ground object -> hovered_world_target == Some(GroundObject(6002)).
    let _ = host.handle_input(
        &mouse_move((hover_obj_pt.x as f32, hover_obj_pt.y as f32)),
        120,
        &metrics,
    );
    assert_eq!(
        host.hovered_world_target(),
        Some(WorldHoverTarget::GroundObject(6002))
    );

    // MouseMove over empty ground -> hovered_world_target == None.
    let _ = host.handle_input(&mouse_move((10.0, 10.0)), 140, &metrics);
    assert_eq!(host.hovered_world_target(), None);

    // Friendly non-stalling player click selects entity without emitting combat/move packets.
    let friend_mps = (LOCAL_MPS.0 - 160, LOCAL_MPS.1 - 40);
    spawn_npc(&mut host, 4201, 5, 1, "FriendPlayer", friend_mps);
    let friend_pt = cam.world_to_screen(WorldMpsCoord::new(friend_mps.0, friend_mps.1, 0));
    let _ = host.handle_input(&left_down((friend_pt.x, friend_pt.y - 20.0)), 160, &metrics);
    assert_eq!(selected_dw_id(&host), Some(4201));
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}

#[test]
fn mouse_move_over_ui_and_modal_open_clear_hover_and_left_hold() {
    let panel = b"[Main]\n._WndType=WndWindow\nLeft=40\nTop=40\nWidth=160\nHeight=120\n\n\
                  [Btn]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=30\n$Label=OK\n";
    let mut host = world_host(Some(panel));
    let metrics = FixedMetrics { per_char: 7 };
    let cam = camera_at_local();

    let npc_mps = (LOCAL_MPS.0 + 120, LOCAL_MPS.1 + 10);
    spawn_npc(&mut host, 7101, 6, 1, "HoverNpc", npc_mps);
    let npc_pt = cam.world_to_screen(WorldMpsCoord::new(npc_mps.0, npc_mps.1, 0));
    let hover_pos = (npc_pt.x, npc_pt.y - 20.0);

    // Hover entity -> hovered_world_target becomes Entity(7101).
    let _ = host.handle_input(&mouse_move(hover_pos), 100, &metrics);
    assert_eq!(
        host.hovered_world_target(),
        Some(WorldHoverTarget::Entity(7101))
    );

    // MouseMove over the UI panel clears hovered_world_target.
    let _ = host.handle_input(&mouse_move((90.0, 65.0)), 120, &metrics);
    assert_eq!(host.hovered_world_target(), None);

    // Engage left-hold move on empty ground, then hover the entity again while held.
    let _ = host.handle_input(&left_down((520.0, 360.0)), 140, &metrics);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();
    let _ = host.handle_input(&mouse_move(hover_pos), 150, &metrics);
    assert_eq!(
        host.hovered_world_target(),
        Some(WorldHoverTarget::Entity(7101))
    );

    // Opening a modal (KUiGetString via S2C 0x6c) clears both hovered_world_target and left_world_move_held.
    feed_s2c(
        &mut host,
        &ServerPacket::CommonInputPrompt(Box::new(S2cCommonInputPrompt::new(
            0,
            0x1234_5678,
            "Modal Test",
            1,
            16,
        ))),
    );
    host.tick(170);
    assert!(host.shell().has_modal());
    assert_eq!(host.hovered_world_target(), None);

    // Dismiss the modal via Esc, advance past the 100ms hold debounce, and move cursor:
    // left_world_move_held must remain cleared so no move packet is emitted.
    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        180,
        &metrics,
    );
    assert!(!host.shell().has_modal());
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();
    host.tick(260);
    host.tick(340);
    let _ = host.handle_input(&mouse_move((560.0, 380.0)), 340, &metrics);
    assert!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "modal open must have cleared left_world_move_held"
    );
}

#[test]
fn hostile_mob_in_front_of_friendly_npc_is_selected_and_attacked_not_talked() {
    let mut host = world_host(None);
    let metrics = FixedMetrics { per_char: 7 };
    let cam = camera_at_local();

    let npc_mps = (LOCAL_MPS.0 + 40, LOCAL_MPS.1 + 10);
    let mob_mps = (LOCAL_MPS.0 + 40, LOCAL_MPS.1 + 26);
    spawn_npc(&mut host, 7201, 6, 1, "BackDialoger", npc_mps);
    spawn_npc(&mut host, 7202, 0, 2, "FrontMob", mob_mps);

    let npc_pt = cam.world_to_screen(WorldMpsCoord::new(npc_mps.0, npc_mps.1, 0));
    let mob_pt = cam.world_to_screen(WorldMpsCoord::new(mob_mps.0, mob_mps.1, 0));
    assert!(
        mob_pt.y > npc_pt.y,
        "hostile mob must project in front of friendly NPC: mob={mob_pt:?}, npc={npc_pt:?}"
    );

    let click_pos = (mob_pt.x, mob_pt.y - 20.0);
    let _ = host.handle_input(&mouse_move(click_pos), 100, &metrics);
    assert_eq!(
        host.hovered_world_target(),
        Some(WorldHoverTarget::Entity(7202))
    );

    let res = host.handle_input(&left_down(click_pos), 110, &metrics);
    assert!(res.consumed);
    assert_eq!(selected_dw_id(&host), Some(7202));
    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        outbound.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(C2sNpcCommandSync {
                cmd_kind: NpcCommandKind::Attack,
                ..
            })
        )),
        "clicking front hostile mob must emit Attack command, got {outbound:?}"
    );
    assert!(
        !outbound
            .iter()
            .any(|p| *p == ClientPacket::NpcCommandSync(C2sNpcCommandSync::talk(7201))),
        "must not talk to friendly NPC standing behind hostile mob, got {outbound:?}"
    );

    // Deterministic equal-s.y tie-break: lower dw_id wins regardless of spawn order.
    let tie_mps = (LOCAL_MPS.0 - 100, LOCAL_MPS.1 + 40);
    spawn_npc(&mut host, 7215, 0, 2, "TieHighId", tie_mps);
    spawn_npc(&mut host, 7210, 0, 2, "TieLowId", tie_mps);
    let tie_pt = cam.world_to_screen(WorldMpsCoord::new(tie_mps.0, tie_mps.1, 0));
    assert_eq!(
        pick_world_entity(
            host.world_session().unwrap(),
            &cam,
            PointI::new(tie_pt.x.round() as i32, (tie_pt.y - 20.0).round() as i32),
        ),
        Some(7210),
        "equal-s.y tie must deterministically select lower dw_id"
    );
}

#[test]
fn concealed_friendly_npc_is_not_picked_and_entering_concealment_clears_hover() {
    let mut host = world_host(None);
    let metrics = FixedMetrics { per_char: 7 };
    let cam = camera_at_local();

    let npc_mps = (LOCAL_MPS.0 + 80, LOCAL_MPS.1 + 20);
    spawn_npc(&mut host, 7301, 6, 1, "HiddenDialoger", npc_mps);
    let npc_pt = cam.world_to_screen(WorldMpsCoord::new(npc_mps.0, npc_mps.1, 0));
    let pointer_f = (npc_pt.x, npc_pt.y - 20.0);
    let pointer_i = PointI::new(pointer_f.0.round() as i32, pointer_f.1.round() as i32);

    // Visible NPC can be hovered initially.
    let _ = host.handle_input(&mouse_move(pointer_f), 100, &metrics);
    assert_eq!(
        host.hovered_world_target(),
        Some(WorldHoverTarget::Entity(7301))
    );

    // Conceal the NPC (`attr_c1 & 0x0002`): tick() must clear stale hover.
    {
        let session = host.world_session_mut().unwrap();
        let key = session.sim.world.get_by_dw_id(7301).unwrap();
        session.sim.world.get_mut(key).unwrap().attr_c1 |= 0x0002;
    }
    host.tick(120);
    assert_eq!(
        host.hovered_world_target(),
        None,
        "hovered entity entering concealment must be cleared by tick()"
    );
    assert_eq!(
        pick_world_entity(host.world_session().unwrap(), &cam, pointer_i),
        None,
        "concealed friendly NPC must not be picked"
    );

    // Hover and left-click at concealed NPC position must neither hover nor talk to it.
    let _ = host.handle_input(&mouse_move(pointer_f), 140, &metrics);
    assert_eq!(host.hovered_world_target(), None);

    let _ = host.handle_input(&left_down(pointer_f), 160, &metrics);
    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        !outbound
            .iter()
            .any(|p| *p == ClientPacket::NpcCommandSync(C2sNpcCommandSync::talk(7301))),
        "left-clicking concealed friendly NPC must not emit talk, got {outbound:?}"
    );
    assert!(
        outbound.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::MoveTo
        )),
        "left-clicking over concealed NPC should fall through to ground MoveTo, got {outbound:?}"
    );
}

#[test]
fn pick_ground_object_ignores_non_selectable_kinds_and_falls_through_to_move() {
    let mut host = world_host(None);
    let metrics = FixedMetrics { per_char: 7 };
    let cam = camera_at_local();

    // Non-selectable kinds: MapObj (0), RandSound (5), Trap (8).
    let non_selectable = [
        (8000u32, 9000i32, 0u8, (LOCAL_MPS.0 + 70, LOCAL_MPS.1)),
        (8005u32, 9005i32, 5u8, (LOCAL_MPS.0 + 110, LOCAL_MPS.1 + 30)),
        (8008u32, 9008i32, 8u8, (LOCAL_MPS.0 - 90, LOCAL_MPS.1 + 40)),
    ];
    for (idx, &(obj_id, data_id, kind, mps)) in non_selectable.iter().enumerate() {
        spawn_ground_obj_with_kind(&mut host, obj_id, data_id, kind, mps, b"DecorObj");
        let pt = cam.world_to_screen(WorldMpsCoord::new(mps.0, mps.1, 0));
        let ptr_i = PointI::new(pt.x.round() as i32, pt.y.round() as i32);
        let ptr_f = (pt.x, pt.y);

        assert_eq!(
            pick_ground_object(host.world_session().unwrap(), &cam, ptr_i),
            None,
            "non-selectable kind {kind} must not be picked"
        );
        let t = 100 + (idx as u32) * 200;
        host.world_session_mut().unwrap().sim.loop_rate += 10;
        let _ = host.handle_input(&mouse_move(ptr_f), t, &metrics);
        assert_eq!(
            host.hovered_world_target(),
            None,
            "non-selectable kind {kind} must not set hovered_world_target"
        );

        let _ = host.handle_input(&left_down(ptr_f), t + 10, &metrics);
        let _ = host.handle_input(&left_up(ptr_f), t + 20, &metrics);
        let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
        assert!(
            !outbound
                .iter()
                .any(|p| *p == ClientPacket::Notify(C2sNotifyEnvelope::pick_obj(obj_id))),
            "left-clicking non-selectable kind {kind} must not emit pick_obj, got {outbound:?}"
        );
        assert!(
            outbound
                .iter()
                .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))),
            "left-clicking non-selectable kind {kind} must fall through to C2S 0x23 ground move, got {outbound:?}"
        );
    }

    // Selectable kinds: Box (1), Item (2), Money (3), Door (7), Prop (9).
    let selectable = [
        (8101u32, 9101i32, 1u8, (LOCAL_MPS.0 + 40, LOCAL_MPS.1 - 60)),
        (8102u32, 9102i32, 2u8, (LOCAL_MPS.0 - 40, LOCAL_MPS.1 - 60)),
        (8103u32, 9103i32, 3u8, (LOCAL_MPS.0 + 40, LOCAL_MPS.1 + 70)),
        (8107u32, 9107i32, 7u8, (LOCAL_MPS.0 - 40, LOCAL_MPS.1 + 70)),
        (8109u32, 9109i32, 9u8, (LOCAL_MPS.0 + 120, LOCAL_MPS.1 - 20)),
    ];
    for (idx, &(obj_id, data_id, kind, mps)) in selectable.iter().enumerate() {
        spawn_ground_obj_with_kind(&mut host, obj_id, data_id, kind, mps, b"InteractiveObj");
        let pt = cam.world_to_screen(WorldMpsCoord::new(mps.0, mps.1, 0));
        let ptr_i = PointI::new(pt.x.round() as i32, pt.y.round() as i32);
        let ptr_f = (pt.x, pt.y);

        assert_eq!(
            pick_ground_object(host.world_session().unwrap(), &cam, ptr_i),
            Some(obj_id),
            "selectable kind {kind} must be picked"
        );
        let t = 300 + (idx as u32) * 30;
        let _ = host.handle_input(&mouse_move(ptr_f), t, &metrics);
        assert_eq!(
            host.hovered_world_target(),
            Some(WorldHoverTarget::GroundObject(obj_id)),
            "selectable kind {kind} must set hovered_world_target"
        );

        let _ = host.handle_input(&left_down(ptr_f), t + 10, &metrics);
        let _ = host.handle_input(&left_up(ptr_f), t + 20, &metrics);
        let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
        assert!(
            outbound
                .iter()
                .any(|p| *p == ClientPacket::Notify(C2sNotifyEnvelope::pick_obj(obj_id))),
            "left-clicking selectable kind {kind} must emit pick_obj({obj_id}), got {outbound:?}"
        );
    }
}

#[test]
fn left_hold_with_stationary_cursor_continues_moving_on_tick_until_released_or_blocked() {
    let panel = b"[Main]\n._WndType=WndWindow\nLeft=40\nTop=40\nWidth=160\nHeight=120\n\n\
                  [Btn]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=30\n$Label=OK\n";
    let mut host = world_host(Some(panel));
    let metrics = FixedMetrics { per_char: 7 };
    let hold_cursor = (520.0_f32, 360.0_f32);

    // 1. Pressing Left on walkable ground sets left_world_move_held and emits initial C2S 0x23.
    let _ = host.handle_input(&left_down(hold_cursor), 100, &metrics);
    let initial = host.world_session_mut().unwrap().drain_outbound_packets();
    let initial_target = match initial.as_slice() {
        [ClientPacket::NpcCommandSync(cmd)] => (cmd.param_x, cmd.param_y),
        other => panic!("initial left-down on ground must emit C2S 0x23, got {other:?}"),
    };

    // Within 100ms debounce, tick must NOT re-issue C2S 0x23.
    host.tick(160);
    assert!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "tick within 100ms debounce must not re-issue C2S 0x23"
    );

    // 2. Advancing tick past 100ms with ZERO MouseMove events re-issues C2S 0x23 toward
    // the updated world projection of last_cursor as the player advances.
    host.tick(220);
    let tick_outbound_1 = host.world_session_mut().unwrap().drain_outbound_packets();
    let tick_target_1 = match tick_outbound_1.as_slice() {
        [ClientPacket::NpcCommandSync(cmd)] => (cmd.param_x, cmd.param_y),
        other => panic!("stationary left-hold tick >= 100ms must emit C2S 0x23, got {other:?}"),
    };
    assert_ne!(
        tick_target_1, initial_target,
        "re-issued C2S 0x23 target must track the player's advancing camera projection"
    );

    // A second tick cycle past another 100ms with zero MouseMove continues steering.
    host.tick(280);
    host.tick(340);
    let tick_outbound_2 = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        matches!(
            tick_outbound_2.as_slice(),
            [ClientPacket::NpcCommandSync(
                C2sNpcCommandSync { .. }
            )]
        ),
        "subsequent stationary left-hold tick >= 100ms must continue emitting C2S 0x23, got {tick_outbound_2:?}"
    );

    // 3a. Moving last_cursor over a UI panel stops tick from emitting C2S 0x23.
    let _ = host.handle_input(&mouse_move((90.0, 65.0)), 350, &metrics);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();
    host.tick(470);
    host.tick(590);
    assert!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "tick must not emit C2S 0x23 while last_cursor is over a UI panel"
    );

    // 3b. Releasing Left (MouseUp Left) stops tick from emitting C2S 0x23.
    let _ = host.handle_input(&left_up((90.0, 65.0)), 600, &metrics);
    let _ = host.handle_input(&left_down(hold_cursor), 610, &metrics);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();
    let _ = host.handle_input(&left_up(hold_cursor), 620, &metrics);
    host.tick(750);
    host.tick(870);
    assert!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "tick must not emit C2S 0x23 after MouseUp Left"
    );

    // 3c. Opening a modal stops tick from emitting C2S 0x23.
    let _ = host.handle_input(&left_down(hold_cursor), 900, &metrics);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();
    feed_s2c(
        &mut host,
        &ServerPacket::CommonInputPrompt(Box::new(S2cCommonInputPrompt::new(
            0,
            0x2233_4455,
            "Block Hold Modal",
            1,
            16,
        ))),
    );
    host.tick(1050);
    host.tick(1170);
    assert!(host.shell().has_modal());
    assert!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "tick must not emit C2S 0x23 while a modal is open"
    );
}
