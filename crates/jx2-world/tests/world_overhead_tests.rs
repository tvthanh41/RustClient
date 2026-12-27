//! Assembly integration tests for overhead projection, text stack, and health bar descriptors
//! (`TASK-11-06-07`).
//!
//! Exercises `ProtocolDispatcher::decode_s2c -> WorldSyncHandler::handle_packet -> build_overhead`.

use jx2_protocol::dispatcher::{ProtocolDispatcher, ServerPacket};
use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcPosMinSync, S2cNpcTongSync,
    S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{EncodePacket, PacketWriter};
use jx2_render::coords::{IsometricCamera, ScreenCoord};
use jx2_world::{
    build_overhead, HealthBarDescriptor, NameColorPalette, NpcTemplateTable,
    OverheadDisplayOptions, OverheadOverlayDescriptor, OverheadTextKind, WorldState,
    WorldSyncHandler, HP_BAR_BOSS_HEIGHT, HP_BAR_BOSS_WIDTH, HP_BAR_EMPTY_ARGB, HP_BAR_GREEN_ARGB,
    HP_BAR_NORMAL_HEIGHT, HP_BAR_NORMAL_WIDTH, HP_BAR_PLAYER_MODE2_ARGB, HP_BAR_PLAYER_MODE3_ARGB,
    HP_BAR_RED_ARGB, HP_BAR_YELLOW_ARGB, OVERHEAD_FONT_SIZE_PX, STALL_TEXT_COLOR_ARGB,
};

fn decode_wire<P: EncodePacket>(dispatcher: &mut ProtocolDispatcher, packet: &P) -> ServerPacket {
    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).expect("encode S2C packet");
    dispatcher
        .decode_s2c(writer.as_slice())
        .expect("decode S2C packet")
}

fn deliver_wire<P: EncodePacket>(
    dispatcher: &mut ProtocolDispatcher,
    sync: &mut WorldSyncHandler,
    world: &mut WorldState,
    packet: &P,
    tick: u64,
) {
    let decoded = decode_wire(dispatcher, packet);
    sync.handle_packet(world, &decoded, tick);
}

fn sync_world(
    dispatcher: &mut ProtocolDispatcher,
    sync: &mut WorldSyncHandler,
    world: &mut WorldState,
) {
    deliver_wire(
        dispatcher,
        sync,
        world,
        &S2cSyncWorld {
            subworld_id: 100,
            region_id: 0x0003_0003,
            weather: 0,
            reserved: [0; 4],
        },
        1,
    );
}

fn spawn_local_player(
    dispatcher: &mut ProtocolDispatcher,
    sync: &mut WorldSyncHandler,
    world: &mut WorldState,
    player_id: u32,
    mps_x: i32,
    mps_y: i32,
    tick: u64,
) {
    deliver_wire(
        dispatcher,
        sync,
        world,
        &S2cPlayerNormalSync {
            player_id,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 50,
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
            field_27: 0,
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: mps_x,
            map_y: mps_y,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "LocalHero".to_string(),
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
        },
        tick,
    );
}

#[allow(clippy::too_many_arguments)]
fn send_npc_normal(
    dispatcher: &mut ProtocolDispatcher,
    sync: &mut WorldSyncHandler,
    world: &mut WorldState,
    id: u32,
    kind: u8,
    mps_x: u32,
    mps_y: u32,
    life_percent: u8,
    state_flags: u16,
    state_byte: u8,
    master_id: u32,
    tong_banner_raw: u32,
    aux_flags_57_5d: [u8; 7],
    name: &str,
    tong_name: &str,
    tong_title: &str,
    stall_name: &str,
    secondary_name: &str,
    title: &str,
    tick: u64,
) {
    deliver_wire(
        dispatcher,
        sync,
        world,
        &S2cNpcNormalSync {
            id,
            position: PackedNpcPosition {
                mps_x,
                mps_y,
                life_percent,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: 1,
            kind,
            series: 0,
            equipment: NpcNormalEquipRaw::default(),
            state_flags,
            state_byte,
            stats_3d_41: [0; 5],
            camp: 1,
            command_params: [0; 5],
            aux_flags_57_5d,
            linked_npc_ids: [0; 5],
            master_id,
            tong_banner_raw,
            tong_name_id: 0,
            tong_name: tong_name.to_string(),
            tong_title: tong_title.to_string(),
            tong_figure: 0,
            tong_flag: 0,
            mount_aura_byte_c3: 0,
            mount_aura_flag_c4: 0,
            mount_aura_word_c5: 0,
            aux_c7: 0,
            secondary_name: secondary_name.to_string(),
            stall_name: stall_name.to_string(),
            title: title.to_string(),
            name: name.to_string(),
        },
        tick,
    );
}

#[allow(clippy::too_many_arguments)]
fn send_pos_min(
    dispatcher: &mut ProtocolDispatcher,
    sync: &mut WorldSyncHandler,
    world: &mut WorldState,
    id: u32,
    mps_x: u32,
    mps_y: u32,
    life_percent: u8,
    flags1: u16,
    flags2: u16,
    tick: u64,
) {
    deliver_wire(
        dispatcher,
        sync,
        world,
        &S2cNpcPosMinSync {
            id,
            position: PackedNpcPosition {
                mps_x,
                mps_y,
                life_percent,
                dir: 0,
                flag_bit30: false,
            },
            flags1,
            flags2,
        },
        tick,
    );
}

fn expected_iso_screen(cam: &IsometricCamera, mps_x: i32, mps_y: i32, total_z: i32) -> ScreenCoord {
    const LOOKAT_Y_OFFSET: i32 = 80;
    let cam_x = cam.focus_x;
    let cam_y = cam.focus_y - LOOKAT_Y_OFFSET;
    let dx = (mps_x - cam_x) as f32;
    let dy = (mps_y - cam_y) as f32;
    let delta_z = total_z - cam.focus_z;
    let elev_world_y = ((delta_z * 887) >> 9) as f32;
    let scale = (cam.zoom - 1000) as f32 / 4500.0;
    let cx = cam.viewport_width as f32 * 0.5;
    let cy = cam.viewport_height as f32 * 0.5;
    ScreenCoord::new(cx + dx * scale, cy + ((dy - elev_world_y) * 0.5) * scale)
}

#[test]
fn overhead_projection_tracks_camera_and_model_anchor() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    sync_world(&mut dispatcher, &mut sync, &mut world);
    spawn_local_player(&mut dispatcher, &mut sync, &mut world, 1001, 3200, 6400, 2);
    send_npc_normal(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2001,
        5,
        3512,
        7024,
        100,
        0,
        0,
        0,
        0x00ff_ffff,
        [0; 7],
        "TargetHero",
        "Guild",
        "Elder",
        "CustomTitle",
        "StallText",
        "",
        3,
    );
    send_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2001,
        3512,
        7024,
        100,
        (1 << 12) | (1 << 8) | (1 << 4),
        0,
        4,
    );

    let target_key = world.get_by_dw_id(2001).expect("remote target spawned");
    let palette = NameColorPalette::default();
    let options = OverheadDisplayOptions::default();

    for (focus_x, focus_y, zoom, map_z, stature_offset) in [
        (3200, 6400, 5500, 0, 72),
        (3350, 6620, 6000, 64, 95),
        (3100, 6100, 10000, -32, 110),
    ] {
        {
            let entity = world.get_mut(target_key).unwrap();
            entity.map_z = map_z;
            entity.stature_offset = stature_offset;
        }
        let mut cam = IsometricCamera::with_focus(focus_x, focus_y, 1280, 720);
        cam.set_zoom(zoom);

        let desc: OverheadOverlayDescriptor =
            build_overhead(&world, target_key, &cam, &palette, &options)
                .expect("overhead descriptor built");

        let base_z = map_z + stature_offset;
        assert_eq!(desc.base_world.x, 3512);
        assert_eq!(desc.base_world.y, 7024);
        assert_eq!(desc.base_world.z, base_z);

        let exp_anchor = expected_iso_screen(&cam, 3512, 7024, base_z);
        assert!((desc.anchor.x - exp_anchor.x).abs() < 1e-4);
        assert!((desc.anchor.y - exp_anchor.y).abs() < 1e-4);

        // Explicitly reject legacy diamond projection `(mps_x - mps_y)`.
        let legacy_diamond_x = (3512 - 7024) as f32;
        assert!((desc.anchor.x - legacy_diamond_x).abs() > 100.0);

        let hp = desc.health_bar.expect("HP bar drawn");
        let exp_hp = expected_iso_screen(&cam, 3512, 7024, base_z + hp.z_offset);
        assert!((hp.screen.x - exp_hp.x).abs() < 1e-4);
        assert!((hp.screen.y - exp_hp.y).abs() < 1e-4);

        assert_eq!(desc.lines.len(), 4);
        for line in &desc.lines {
            let exp_line = expected_iso_screen(&cam, 3512, 7024, base_z + line.z_offset);
            assert!((line.screen.x - exp_line.x).abs() < 1e-4);
            assert!((line.screen.y - exp_line.y).abs() < 1e-4);
            assert_eq!(line.font_size, OVERHEAD_FONT_SIZE_PX);
        }
    }
}

#[test]
fn overhead_text_stack_preserves_verified_slots() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    sync_world(&mut dispatcher, &mut sync, &mut world);
    spawn_local_player(&mut dispatcher, &mut sync, &mut world, 1001, 3200, 6400, 2);
    let local_key = world.get_by_dw_id(1001).expect("local player");

    // Remote player with `name`, `tong_name`, `tong_title`, `stall_name` (+0x1ec),
    // `secondary_name` (+0x2ac), `title` (+0x33f4, must NEVER render), and
    // `tong_banner_raw = 0x00ff_ffff`.
    send_npc_normal(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2001,
        5,
        3264,
        6464,
        85,
        0,
        0,
        0,
        0x00ff_ffff,
        [0; 7],
        "RemoteHero",
        "InitialTong",
        "Member",
        "Sword Saint",
        "Best Potions",
        "MODEL_OVERRIDE_NEVER_OVERHEAD",
        3,
    );
    // `0x25` hint = 1, val8 = 1 enables stall banner.
    send_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2001,
        3264,
        6464,
        85,
        (1 << 12) | (1 << 8) | (1 << 4),
        0,
        4,
    );
    // `0x65` updates tong_name and tong_title.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTongSync {
            npc_id: 2001,
            tong_figure: 0,
            tong_name_id: 77,
            tong_flag: 0,
            tong_name: "Guild".to_string(),
            tong_title: "Elder".to_string(),
        },
        5,
    );

    let remote_key = world.get_by_dw_id(2001).expect("remote player");
    let cam = IsometricCamera::with_focus(3200, 6400, 1024, 768);
    let palette = NameColorPalette::default();
    let options = OverheadDisplayOptions::default();

    let desc =
        build_overhead(&world, remote_key, &cam, &palette, &options).expect("full stack overhead");
    let summary: Vec<(OverheadTextKind, &str, i32)> = desc
        .lines
        .iter()
        .map(|l| (l.kind, l.text.as_str(), l.z_offset))
        .collect();
    assert_eq!(
        summary,
        vec![
            (OverheadTextKind::PrimaryName, "RemoteHero", 20),
            (OverheadTextKind::Tong, "Guild-Elder", 40),
            (OverheadTextKind::CustomTitle, "Sword Saint", 60),
            (OverheadTextKind::StallBanner, "Best Potions", 88),
        ]
    );
    assert_eq!(desc.lines[3].color_argb, STALL_TEXT_COLOR_ARGB);
    assert!(desc
        .lines
        .iter()
        .all(|l| !l.text.contains("MODEL_OVERRIDE_NEVER_OVERHEAD")));

    // Clearing `tong_banner_raw` drops `CustomTitle` while keeping `StallBanner`.
    send_npc_normal(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2001,
        5,
        3264,
        6464,
        85,
        0,
        0,
        0,
        0x0001_0002,
        [0; 7],
        "RemoteHero",
        "Guild",
        "Elder",
        "Sword Saint",
        "Best Potions",
        "MODEL_OVERRIDE_NEVER_OVERHEAD",
        6,
    );
    let no_custom = build_overhead(&world, remote_key, &cam, &palette, &options)
        .expect("overhead without custom title");
    let kinds_no_custom: Vec<(OverheadTextKind, i32)> = no_custom
        .lines
        .iter()
        .map(|l| (l.kind, l.z_offset))
        .collect();
    assert_eq!(
        kinds_no_custom,
        vec![
            (OverheadTextKind::PrimaryName, 20),
            (OverheadTextKind::Tong, 40),
            (OverheadTextKind::StallBanner, 68),
        ]
    );

    // `0x25` hint = 1, val8 = 0 drops `StallBanner`.
    send_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2001,
        3264,
        6464,
        85,
        (1 << 12) | (1 << 4),
        0,
        7,
    );
    let no_stall = build_overhead(&world, remote_key, &cam, &palette, &options)
        .expect("overhead without stall");
    assert_eq!(no_stall.lines.len(), 2);
    assert_eq!(no_stall.lines[0].kind, OverheadTextKind::PrimaryName);
    assert_eq!(no_stall.lines[1].kind, OverheadTextKind::Tong);

    // `entity_flags & 0x2000_0000` masks all identity lines (via `0x23` `state_flags & 0x4000`
    // on local player and `entity_flags |= 0x2000_0000` on remote player).
    world.get_mut(remote_key).unwrap().entity_flags |= 0x2000_0000;
    let masked = build_overhead(&world, remote_key, &cam, &palette, &options)
        .expect("masked player still has HP bar");
    assert!(masked.lines.is_empty());
    world.get_mut(remote_key).unwrap().entity_flags &= !0x2000_0000;

    // Also prove decoded `0x23` with `state_flags & 0x4000` sets `0x2000_0000` and masks local identity.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 50,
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
            field_27: 0,
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 3200,
            map_y: 6400,
            state_flags: 0x4001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: "LocalTong".to_string(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "LocalHero".to_string(),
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
        },
        8,
    );
    let local_masked = build_overhead(&world, local_key, &cam, &palette, &options)
        .expect("masked local player retains HP bar");
    assert!(local_masked.lines.is_empty());
    // Restore unmasked local player for Kind13 master test below.
    spawn_local_player(&mut dispatcher, &mut sync, &mut world, 1001, 3200, 6400, 9);

    // Kind13 emits `Kind13Master("(<owner>)")` when owner is live and unmasked.
    send_npc_normal(
        &mut dispatcher,
        &mut sync,
        &mut world,
        3001,
        13,
        3300,
        6500,
        100,
        0,
        0,
        1001,
        0,
        [0; 7],
        "GuardianPet",
        "",
        "",
        "",
        "",
        "",
        9,
    );
    let kind13_key = world.get_by_dw_id(3001).expect("kind13 spawned");
    let kind13_desc =
        build_overhead(&world, kind13_key, &cam, &palette, &options).expect("kind13 overhead");
    let kind13_lines: Vec<(OverheadTextKind, &str, i32)> = kind13_desc
        .lines
        .iter()
        .map(|l| (l.kind, l.text.as_str(), l.z_offset))
        .collect();
    assert_eq!(
        kind13_lines,
        vec![
            (OverheadTextKind::PrimaryName, "GuardianPet", 20),
            (OverheadTextKind::Kind13Master, "(LocalHero)", 40),
        ]
    );

    // Kind11 suppresses overhead via `evaluate_visibility`.
    send_npc_normal(
        &mut dispatcher,
        &mut sync,
        &mut world,
        3002,
        11,
        3320,
        6520,
        100,
        0,
        0,
        0,
        0,
        [0; 7],
        "HiddenKind11",
        "",
        "",
        "",
        "",
        "",
        10,
    );
    let kind11_key = world.get_by_dw_id(3002).expect("kind11 spawned");
    assert!(build_overhead(&world, kind11_key, &cam, &palette, &options).is_none());

    // Concealed / non-local `attr_c2 & 1` suppresses overhead, while local slot-1 `attr_c2 & 1`
    // retains overhead.
    send_npc_normal(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2002,
        5,
        3340,
        6540,
        100,
        0,
        0,
        0,
        0,
        [0; 7],
        "StealthPlayer",
        "",
        "",
        "",
        "",
        "",
        11,
    );
    let stealth_key = world.get_by_dw_id(2002).expect("stealth player");
    world.get_mut(stealth_key).unwrap().attr_c2 |= 0x0001;
    assert!(build_overhead(&world, stealth_key, &cam, &palette, &options).is_none());

    world.get_mut(local_key).unwrap().attr_c2 |= 0x0001;
    let local_overhead = build_overhead(&world, local_key, &cam, &palette, &options)
        .expect("local slot-1 attr_c2 & 1 retains overhead");
    assert_eq!(local_overhead.lines[0].text, "LocalHero");
}

#[test]
fn health_descriptor_clamps_and_styles_boundaries() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    sync_world(&mut dispatcher, &mut sync, &mut world);
    spawn_local_player(&mut dispatcher, &mut sync, &mut world, 1001, 3200, 6400, 2);

    let cam = IsometricCamera::with_focus(3200, 6400, 1024, 768);
    let palette = NameColorPalette::default();
    let base_options = OverheadDisplayOptions::default();

    // Test life_percent boundaries on normal combat NPC (50x3) and boss (60x7, 0x4000).
    let expected_normal = [
        (0u8, 0u8, 0u32, HP_BAR_RED_ARGB),
        (20, 20, 10, HP_BAR_RED_ARGB),
        (21, 21, 10, HP_BAR_RED_ARGB),
        (22, 22, 11, HP_BAR_YELLOW_ARGB),
        (50, 50, 25, HP_BAR_YELLOW_ARGB),
        (51, 51, 25, HP_BAR_YELLOW_ARGB),
        (52, 52, 26, HP_BAR_GREEN_ARGB),
        (100, 100, 50, HP_BAR_GREEN_ARGB),
        (150, 100, 50, HP_BAR_GREEN_ARGB),
    ];

    for (idx, &(raw_life, clamped, fill_w, fill_argb)) in expected_normal.iter().enumerate() {
        let npc_id = 4000 + idx as u32;
        send_npc_normal(
            &mut dispatcher,
            &mut sync,
            &mut world,
            npc_id,
            4,
            3250,
            6450,
            raw_life,
            0,
            0,
            0,
            0,
            [0; 7],
            "Monster",
            "",
            "",
            "",
            "",
            "",
            10 + (idx as u64) * 2,
        );
        send_pos_min(
            &mut dispatcher,
            &mut sync,
            &mut world,
            npc_id,
            3250,
            6450,
            raw_life,
            1 << 4,
            0,
            11 + (idx as u64) * 2,
        );
        let key = world.get_by_dw_id(npc_id).unwrap();
        let desc = build_overhead(
            &world,
            key,
            &cam,
            &palette,
            &OverheadDisplayOptions {
                show_non_boss_life_percent: true,
                ..base_options
            },
        )
        .expect("normal combat NPC overhead");
        let hp: HealthBarDescriptor = desc.health_bar.expect("normal HP bar");
        assert_eq!(hp.width, HP_BAR_NORMAL_WIDTH);
        assert_eq!(hp.height, HP_BAR_NORMAL_HEIGHT);
        assert_eq!(hp.life_percent, clamped);
        assert_eq!(hp.fill_width, fill_w);
        assert_eq!(hp.colors.fill_argb, fill_argb);
        assert_eq!(hp.colors.empty_argb, HP_BAR_EMPTY_ARGB);
        assert_eq!(desc.lines[0].text, format!("Monster({clamped}%)"));
    }

    // Boss (`entity_flags & 0x4000`) uses 60x7 and `"  {life}%"` suffix.
    send_npc_normal(
        &mut dispatcher,
        &mut sync,
        &mut world,
        4100,
        4,
        3250,
        6450,
        150,
        0x0040,
        0,
        0,
        0,
        [0; 7],
        "WorldBoss",
        "",
        "",
        "",
        "",
        "",
        30,
    );
    send_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        4100,
        3250,
        6450,
        150,
        1 << 4,
        0,
        31,
    );
    let boss_key = world.get_by_dw_id(4100).unwrap();
    world.get_mut(boss_key).unwrap().entity_flags |= 0x4000;
    let boss_desc =
        build_overhead(&world, boss_key, &cam, &palette, &base_options).expect("boss overhead");
    let boss_hp = boss_desc.health_bar.expect("boss HP bar");
    assert_eq!(boss_hp.width, HP_BAR_BOSS_WIDTH);
    assert_eq!(boss_hp.height, HP_BAR_BOSS_HEIGHT);
    assert_eq!(boss_hp.life_percent, 100);
    assert_eq!(boss_hp.fill_width, 60);
    assert_eq!(boss_hp.z_offset, 0);
    assert_eq!(boss_desc.lines[0].text, "WorldBoss  100%");
    assert_eq!(boss_desc.lines[0].z_offset, 25);

    // Dead combat NPC (`state_byte = 5` -> cmd 8 -> `NpcDoing::Death`) suppresses both HP bar and nameplate.
    send_npc_normal(
        &mut dispatcher,
        &mut sync,
        &mut world,
        4101,
        4,
        3250,
        6450,
        50,
        0,
        5,
        0,
        0,
        [0; 7],
        "DeadMob",
        "",
        "",
        "",
        "",
        "",
        31,
    );
    let dead_mob_key = world.get_by_dw_id(4101).unwrap();
    assert!(build_overhead(&world, dead_mob_key, &cam, &palette, &base_options).is_none());

    // Dead player (`state_byte = 5` -> cmd 8 -> `NpcDoing::Death`) still respects `show_player_life` and `show_player_name`.
    send_npc_normal(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2010,
        5,
        3250,
        6450,
        0,
        0,
        5,
        0,
        0,
        [0; 7],
        "DeadPlayer",
        "",
        "",
        "",
        "",
        "",
        32,
    );
    send_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2010,
        3250,
        6450,
        0,
        0,
        0,
        33,
    );
    let dead_player_key = world.get_by_dw_id(2010).unwrap();
    let dead_player_desc = build_overhead(&world, dead_player_key, &cam, &palette, &base_options)
        .expect("dead player retains overhead when player toggles enabled");
    assert!(dead_player_desc.health_bar.is_some());
    assert_eq!(dead_player_desc.lines[0].text, "DeadPlayer");

    let no_player_toggles = OverheadDisplayOptions {
        show_player_life: false,
        show_player_name: false,
        show_all_life: false,
        show_all_name: false,
        selected_target: None,
        show_non_boss_life_percent: false,
        ..OverheadDisplayOptions::default()
    };
    assert!(build_overhead(&world, dead_player_key, &cam, &palette, &no_player_toggles).is_none());

    // `relation_byte_210 >= 4` forces red; player `mode 2` & `mode 3` override HP fill color.
    let mut aux_red = [0u8; 7];
    aux_red[0] = 4;
    aux_red[1] = 0;
    send_npc_normal(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2011,
        5,
        3250,
        6450,
        100,
        0,
        0,
        0,
        0,
        aux_red,
        "HostileByte4",
        "",
        "",
        "",
        "",
        "",
        33,
    );
    let hostile_key = world.get_by_dw_id(2011).unwrap();
    let hostile_hp = build_overhead(&world, hostile_key, &cam, &palette, &base_options)
        .unwrap()
        .health_bar
        .unwrap();
    assert_eq!(hostile_hp.colors.fill_argb, HP_BAR_RED_ARGB);

    let mut aux_mode2 = [0u8; 7];
    aux_mode2[1] = 2;
    send_npc_normal(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2012,
        5,
        3250,
        6450,
        100,
        0,
        0,
        0,
        0,
        aux_mode2,
        "Mode2Player",
        "",
        "",
        "",
        "",
        "",
        34,
    );
    let mode2_key = world.get_by_dw_id(2012).unwrap();
    let mode2_hp = build_overhead(&world, mode2_key, &cam, &palette, &base_options)
        .unwrap()
        .health_bar
        .unwrap();
    assert_eq!(mode2_hp.colors.fill_argb, HP_BAR_PLAYER_MODE2_ARGB);

    let mut aux_mode3 = [0u8; 7];
    aux_mode3[1] = 3;
    send_npc_normal(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2013,
        5,
        3250,
        6450,
        100,
        0,
        0,
        0,
        0,
        aux_mode3,
        "Mode3Player",
        "",
        "",
        "",
        "",
        "",
        35,
    );
    let mode3_key = world.get_by_dw_id(2013).unwrap();
    let mode3_hp = build_overhead(&world, mode3_key, &cam, &palette, &base_options)
        .unwrap()
        .health_bar
        .unwrap();
    assert_eq!(mode3_hp.colors.fill_argb, HP_BAR_PLAYER_MODE3_ARGB);

    // `show_all_life = false` with `selected_target = Some(key)` still draws combat NPC HP bar.
    let normal_mob_key = world.get_by_dw_id(4007).unwrap();
    let unselected_opts = OverheadDisplayOptions {
        show_all_life: false,
        show_all_name: false,
        selected_target: None,
        ..base_options
    };
    assert!(build_overhead(&world, normal_mob_key, &cam, &palette, &unselected_opts).is_none());

    let selected_opts = OverheadDisplayOptions {
        selected_target: Some(normal_mob_key),
        ..unselected_opts
    };
    let selected_desc = build_overhead(&world, normal_mob_key, &cam, &palette, &selected_opts)
        .expect("selected combat NPC draws HP bar and name");
    assert!(selected_desc.health_bar.is_some());
    assert_eq!(selected_desc.lines.len(), 1);
}
