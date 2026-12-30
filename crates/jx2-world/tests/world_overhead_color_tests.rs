//! Integration tests for `character_name_color.ini` parsing and overhead name/HP-bar
//! color resolution (`TASK-11-06-64`).
//!
//! Evidence: `docs/evidence/overhead-nameplate-and-stall-draw.md` claims 6–9.

use std::path::Path;

use jx2_protocol::dispatcher::{ProtocolDispatcher, ServerPacket};
use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cSyncWorld};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::social::S2cTeamSync;
use jx2_protocol::{EncodePacket, PacketWriter};
use jx2_render::read_vfs_gbk;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    resolve_hp_bar_colors, EntityEquipment, EntityKey, FiveElementSeries, HpBarColors,
    MapCellCoord, NameColorPalette, NpcDoing, NpcKind, NpcTemplateTable, PlayerNormalSyncMirror,
    WorldEntity, WorldState, WorldSyncHandler, CHARACTER_NAME_COLOR_INI_PATH, HP_BAR_EMPTY_ARGB,
    HP_BAR_GREEN_ARGB, HP_BAR_PLAYER_MODE2_ARGB, HP_BAR_PLAYER_MODE3_ARGB, HP_BAR_RED_ARGB,
    HP_BAR_YELLOW_ARGB, KIND13_FLAG_40000000_COLOR_ARGB, PLAYER_FLAG_8000_COLOR_ARGB,
    TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN, TEAM_SNAPSHOT_NAME_STRIDE,
};

const REAL_SETTINGS_PAK: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data\settings.pak";
const EXPECTED_INI_SHA256: &str =
    "dee52e7c49352c61d7cacd645f5440b2e389d97f4c24f5c1e5bf4f57cae68966";

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a_2f98,
        0x7137_4491,
        0xb5c0_fbcf,
        0xe9b5_dba5,
        0x3956_c25b,
        0x59f1_11f1,
        0x923f_82a4,
        0xab1c_5ed5,
        0xd807_aa98,
        0x1283_5b01,
        0x2431_85be,
        0x550c_7dc3,
        0x72be_5d74,
        0x80de_b1fe,
        0x9bdc_06a7,
        0xc19b_f174,
        0xe49b_69c1,
        0xefbe_4786,
        0x0fc1_9dc6,
        0x240c_a1cc,
        0x2de9_2c6f,
        0x4a74_84aa,
        0x5cb0_a9dc,
        0x76f9_88da,
        0x983e_5152,
        0xa831_c66d,
        0xb003_27c8,
        0xbf59_7fc7,
        0xc6e0_0bf3,
        0xd5a7_9147,
        0x06ca_6351,
        0x1429_2967,
        0x27b7_0a85,
        0x2e1b_2138,
        0x4d2c_6dfc,
        0x5338_0d13,
        0x650a_7354,
        0x766a_0abb,
        0x81c2_c92e,
        0x9272_2c85,
        0xa2bf_e8a1,
        0xa81a_664b,
        0xc24b_8b70,
        0xc76c_51a3,
        0xd192_e819,
        0xd699_0624,
        0xf40e_3585,
        0x106a_a070,
        0x19a4_c116,
        0x1e37_6c08,
        0x2748_774c,
        0x34b0_bcb5,
        0x391c_0cb3,
        0x4ed8_aa4a,
        0x5b9c_ca4f,
        0x682e_6ff3,
        0x748f_82ee,
        0x78a5_636f,
        0x84c8_7814,
        0x8cc7_0208,
        0x90be_fffa,
        0xa450_6ceb,
        0xbef9_a3f7,
        0xc671_78f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    }
    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}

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

fn team_snapshot_payload(leader_id: u32, members: &[u32]) -> Vec<u8> {
    let count = members.len() as u32;
    let mut payload =
        vec![0u8; TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN + members.len() * TEAM_SNAPSHOT_NAME_STRIDE];
    payload[0..4].copy_from_slice(&leader_id.to_le_bytes());
    payload[4..8].copy_from_slice(&count.to_le_bytes());
    for (i, &member_id) in members.iter().enumerate() {
        let id_off = 9 + i * 4;
        payload[id_off..id_off + 4].copy_from_slice(&member_id.to_le_bytes());
        let name_off = TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN + i * TEAM_SNAPSHOT_NAME_STRIDE;
        let label = format!("M{member_id}");
        let bytes = label.as_bytes();
        let copy_len = bytes.len().min(TEAM_SNAPSHOT_NAME_STRIDE - 1);
        payload[name_off..name_off + copy_len].copy_from_slice(&bytes[..copy_len]);
    }
    payload
}

fn base_entity(dw_id: u32, kind: NpcKind, level: u16) -> WorldEntity {
    WorldEntity {
        key: EntityKey::default(),
        dw_id,
        template_id: 1,
        level,
        sex: 0,
        figure: 0,
        kind,
        series: FiveElementSeries::Metal,
        camp: 1,
        route: 0,
        current_camp: 1,
        name: "TestEntity".into(),
        title: String::new(),
        tong_name: String::new(),
        tong_title: String::new(),
        tong_figure: 0,
        tong_flag: 0,
        stall_name: String::new(),
        secondary_name: String::new(),
        stall_state: 0,
        custom_text_title_enabled: false,
        npc_res_type: String::new(),
        walk_speed: 8,
        run_speed: 12,
        jump_speed: 20,
        life_percent: 100,
        equipment: EntityEquipment::default(),
        dir: 0,
        knockback_speed: 0,
        map_z: 0,
        stature_offset: 0,
        doing: NpcDoing::Stand,
        cur_frame: 0,
        total_frames: 0,
        action_durations: Default::default(),
        duration_fallbacks: 0,
        target_mps: None,
        spatial: MapCellCoord::default(),
        region_slot: None,
        last_active_tick: None,
        entity_flags: 0,
        hidden_by_state_flag: false,
        attr_c1: 0,
        attr_c2: 0,
        misc_flags_f0: 0,
        duration_ticks: 0,
        min_flags: Default::default(),
        subworld_index: 0,
        mode_val: 0,
        doing_hint: 0,
        hint_value: 0,
        aux_33dc: 0,
        initial_command_id: 0,
        initial_command_params: [0; 5],
        last_skill_id: 0,
        last_skill_level: 0,
        last_attack_target: None,
        player_normal_sync_mirror: PlayerNormalSyncMirror::default(),
        master: Default::default(),
        linked: Default::default(),
        custom_camp: None,
        relation_byte_210: None,
        relation_mode_211: None,
        relation_submode_212: None,
        tong_name_id: None,
        local_path_finder: Default::default(),
        run_mode: false,
        immobilize_root: false,
        allow_high_speed: false,
        active_cast: None,
        leap: None,
        rush: None,
        cast_seq_counter: 0,
        overhead_feedback: Default::default(),
        effective_damage: Default::default(),
        stat_sync: Default::default(),
        vital_sync: Default::default(),
        quest_marker: None,
        chat_bubble: None,
        reputation: 0,
        charm: 0,
        reborn_hi: 0,
        cultural_hi: 0,
        owned_titles: Vec::new(),
        active_title: None,
        burst_speed_rate: 100,
        ib_gold_coin: 0,
        collection_coin: 0,
        npc_35e0_params: (0, 0, 0),
        player_data_1519c: 0,
        player_data_6668: 0,
        player_data_6674: 0,
        player_field_200: 0,
        npc_flag_3a1c: false,
        npc_field_3a20: 0,
    }
}

fn spawn_test_entity(world: &mut WorldState, dw_id: u32, kind: NpcKind, level: u16) -> EntityKey {
    let mut entity = base_entity(dw_id, kind, level);
    entity.spatial = jx2_render::coords::mps_to_map(jx2_render::coords::WorldMpsCoord::new_2d(
        100 * 32,
        100 * 32,
    ));
    world.spawn_entity(entity).expect("spawn test entity")
}

#[test]
fn real_settings_pak_character_name_color_ini_parses_exact_values() {
    let pak_path = Path::new(REAL_SETTINGS_PAK);
    assert!(
        pak_path.exists(),
        "TASK-11-06-64: required real archive missing: {REAL_SETTINGS_PAK}"
    );
    let client_root = pak_path.parent().and_then(|p| p.parent()).unwrap();
    let mut vfs = VirtualFileSystem::new(client_root, FindFileMode::PakFirst);
    let archive = PakArchive::open(pak_path)
        .unwrap_or_else(|e| panic!("TASK-11-06-64: cannot open settings.pak: {e}"));
    vfs.add_package(archive);

    let raw_bytes = read_vfs_gbk(&vfs, CHARACTER_NAME_COLOR_INI_PATH)
        .expect("character_name_color.ini must exist in settings.pak");
    assert_eq!(
        sha256_hex(&raw_bytes),
        EXPECTED_INI_SHA256,
        "character_name_color.ini SHA-256 mismatch"
    );

    let palette = NameColorPalette::from_vfs(&vfs)
        .expect("character_name_color.ini must parse cleanly from settings.pak");
    assert_eq!(palette.npc_default, 0xFF00_FF00);
    assert_eq!(palette.npc_target, 0xFF00_FF00);
    assert_eq!(palette.npc_boss_normal, 0xFF5E_88FF);
    assert_eq!(palette.npc_boss_powerful, 0xFFFF_EE00);
    assert_eq!(
        palette.level_diff_colors,
        vec![
            (-9_999_999, 0xFFC8_C8C8),
            (-8, 0xFFFF_FFFF),
            (5, 0xFFF2_2123),
        ]
    );
    assert_eq!(palette.player_faction_none, 0xFFFF_FFFF);
    assert_eq!(palette.player_faction_belong, 0xFF95_FF95);
    assert_eq!(palette.player_team_member, 0xFF71_97FF);
    assert_eq!(palette.player_pk_fight_1, 0xFFFF_CE15);
    assert_eq!(palette.player_pk_fight_2, 0xFFFF_82FF);
    assert_eq!(palette.player_pk_fight_3, 0xFF00_E4FF);
    assert_eq!(palette.player_tong_fight, 0xFF94_00D3);
    assert_eq!(palette.player_friend, 0xFF71_97FF);
    assert_eq!(palette.player_enemy, 0xFFFF_0000);
    assert_eq!(palette.player_friend_teammate, 0xFFFF_CE15);
    assert_eq!(palette, NameColorPalette::default());

    // First-key-wins on duplicate `FRIEND` (matching `shiina.pak` / `KIniFile::GetString`).
    let shiina_style_ini = "\
[NPC]
DEFAULT=0xFF00FF00
LEVEL_DIFF_1=-9999999,0xFFC8C8C8
[PLAYER]
FRIEND=0xFF7197FF ; first key wins
FRIEND=0xFF95FF95
";
    let dup_parsed = NameColorPalette::parse_ini(shiina_style_ini)
        .expect("duplicate FRIEND INI should parse with first-key-wins");
    assert_eq!(dup_parsed.player_friend, 0xFF71_97FF);
    // Omitted keys use exact binary fallbacks (`0x0047e425..0x0047ea95`).
    assert_eq!(dup_parsed.player_pk_fight_1, 0xFFFF_0000);
    assert_eq!(dup_parsed.player_pk_fight_2, 0xFFFF_00FF);
    assert_eq!(dup_parsed.player_pk_fight_3, 0xFF00_00FF);
    assert_eq!(dup_parsed.player_tong_fight, 0xFF00_00FF);
    assert_eq!(dup_parsed.player_enemy, 0xFFFF_0000);
    assert_eq!(dup_parsed.player_friend_teammate, 0xFFFF_6103);

    // Missing `LEVEL_DIFF_1` or zero/malformed `LEVEL_DIFF_N` must error.
    let missing_level_diff_1 = "[NPC]\nDEFAULT=0xFF00FF00\n[PLAYER]\n";
    assert!(NameColorPalette::parse_ini(missing_level_diff_1).is_err());

    let zero_level_diff = "[NPC]\nLEVEL_DIFF_1=-9999999,0\n";
    assert!(NameColorPalette::parse_ini(zero_level_diff).is_err());

    let malformed_level_diff = "[NPC]\nLEVEL_DIFF_1=not_an_int,0xFFFFFFFF\n";
    assert!(NameColorPalette::parse_ini(malformed_level_diff).is_err());
}

#[test]
fn name_color_resolver_matches_binary_precedence() {
    let palette = NameColorPalette::default();
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cSyncWorld {
            subworld_id: 100,
            region_id: 0x0003_0003,
            weather: 0,
            reserved: [0; 4],
        },
        1,
    );

    // Local slot-1 player via `0x23` (level 50).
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
            map_x: 100 * 32,
            map_y: 100 * 32,
            state_flags: 0,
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
        2,
    );
    let viewer_key = world.get_by_dw_id(1001).expect("local player key");

    // 1. Combat NPC (`kind in 0..=4`) level diff: -9, -8, 0, 4, 5, 20.
    let npc_key = spawn_test_entity(&mut world, 2001, NpcKind::Monster, 50);
    for (target_level, expected_color) in [
        (41, 0xFFC8_C8C8), // diff -9
        (42, 0xFFFF_FFFF), // diff -8
        (50, 0xFFFF_FFFF), // diff 0
        (54, 0xFFFF_FFFF), // diff 4
        (55, 0xFFF2_2123), // diff 5
        (70, 0xFFF2_2123), // diff 20
    ] {
        world.get_mut(npc_key).unwrap().level = target_level;
        assert_eq!(
            palette.resolve_name_color(&world, Some(viewer_key), npc_key),
            expected_color,
            "level={target_level}"
        );
    }
    assert_eq!(
        palette.resolve_name_color(&world, None, npc_key),
        palette.npc_default
    );

    // 2. Boss normal (`series = Metal`) vs boss powerful (`series = Water`), flags `0x4000` / `0x200000`.
    {
        let boss = world.get_mut(npc_key).unwrap();
        boss.entity_flags = 0x4000;
        boss.series = FiveElementSeries::Metal;
    }
    assert_eq!(
        palette.resolve_name_color(&world, Some(viewer_key), npc_key),
        palette.npc_boss_normal
    );
    {
        let boss = world.get_mut(npc_key).unwrap();
        boss.entity_flags = 0x20_0000;
        boss.series = FiveElementSeries::Water;
    }
    assert_eq!(
        palette.resolve_name_color(&world, Some(viewer_key), npc_key),
        palette.npc_boss_powerful
    );

    // 3. Remote players (`kind == 5`) via `0x24` + `0x39` team snapshot.
    let remote_pkt = |id: u32, camp: u8| S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: 100 * 32,
            mps_y: 100 * 32,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: 0,
        kind: 5,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_byte: 0,
        camp,
        name: format!("Player{id}"),
        ..Default::default()
    };
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &remote_pkt(3001, 1),
        3,
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &remote_pkt(3002, 1),
        3,
    );
    // Apply real `0x39` subtype 5 snapshot marking 3001 as teammate (`1001` + `3001`).
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cTeamSync::new(5, team_snapshot_payload(1001, &[1001, 3001])),
        4,
    );

    let teammate_key = world.get_by_dw_id(3001).expect("teammate player");
    let other_key = world.get_by_dw_id(3002).expect("non-teammate player");

    // `0x8000` white override takes top precedence on players.
    world.get_mut(other_key).unwrap().entity_flags = 0x8000;
    assert_eq!(
        palette.resolve_name_color(&world, Some(viewer_key), other_key),
        PLAYER_FLAG_8000_COLOR_ARGB
    );

    // Clear `0x8000`, set both `0x0800_0000` and `0x0004_0000` -> `0x0800_0000` (`ENEMY`) wins.
    {
        let p = world.get_mut(other_key).unwrap();
        p.entity_flags = 0x0800_0000 | 0x0004_0000;
        p.current_camp = 0;
        p.relation_mode_211 = Some(3);
    }
    assert_eq!(
        palette.resolve_name_color(&world, Some(viewer_key), other_key),
        palette.player_enemy
    );

    // `0x40000` beats `current_camp == 0` and `mode`: `FRIEND` vs `FRIENDTEAMMATE`.
    {
        let p = world.get_mut(other_key).unwrap();
        p.entity_flags = 0x0004_0000;
    }
    assert_eq!(
        palette.resolve_name_color(&world, Some(viewer_key), other_key),
        palette.player_friend
    );
    {
        let tm = world.get_mut(teammate_key).unwrap();
        tm.entity_flags = 0x0004_0000;
        tm.current_camp = 0;
        tm.relation_mode_211 = Some(2);
    }
    assert_eq!(
        palette.resolve_name_color(&world, Some(viewer_key), teammate_key),
        palette.player_friend_teammate
    );

    // Clear `0x40000`, `current_camp == 0` beats `mode`: `FACTION_NONE` vs `TEAM_MEMBER`.
    world.get_mut(other_key).unwrap().entity_flags = 0;
    world.get_mut(teammate_key).unwrap().entity_flags = 0;
    assert_eq!(
        palette.resolve_name_color(&world, Some(viewer_key), other_key),
        palette.player_faction_none
    );
    assert_eq!(
        palette.resolve_name_color(&world, Some(viewer_key), teammate_key),
        palette.player_team_member
    );

    // Non-zero `current_camp`: `mode 1` (`submode 0/1/2/3`), `mode 2`, `mode 3`, default (`FACTION_BELONG` vs `TEAM_MEMBER`).
    world.get_mut(other_key).unwrap().current_camp = 1;
    world.get_mut(teammate_key).unwrap().current_camp = 1;
    for (submode, expected) in [
        (0, palette.player_pk_fight_1),
        (1, palette.player_pk_fight_2),
        (2, palette.player_pk_fight_3),
        (3, 0),
    ] {
        let p = world.get_mut(other_key).unwrap();
        p.relation_mode_211 = Some(1);
        p.relation_submode_212 = Some(submode);
        assert_eq!(
            palette.resolve_name_color(&world, Some(viewer_key), other_key),
            expected
        );
    }
    world.get_mut(other_key).unwrap().relation_mode_211 = Some(2);
    assert_eq!(
        palette.resolve_name_color(&world, Some(viewer_key), other_key),
        palette.player_enemy
    );
    world.get_mut(other_key).unwrap().relation_mode_211 = Some(3);
    assert_eq!(
        palette.resolve_name_color(&world, Some(viewer_key), other_key),
        palette.player_tong_fight
    );

    // Default player branch (`mode` not in 1..=3): `FACTION_BELONG` vs `TEAM_MEMBER`.
    world.get_mut(other_key).unwrap().relation_mode_211 = Some(0);
    world.get_mut(teammate_key).unwrap().relation_mode_211 = Some(0);
    assert_eq!(
        palette.resolve_name_color(&world, Some(viewer_key), other_key),
        palette.player_faction_belong
    );
    assert_eq!(
        palette.resolve_name_color(&world, Some(viewer_key), teammate_key),
        palette.player_team_member
    );

    // 4. Dialoger -> `npc_default`; Kind13 without/with `0x4000_0000`.
    let dialoger_key = spawn_test_entity(&mut world, 4001, NpcKind::Dialoger, 1);
    assert_eq!(
        palette.resolve_name_color(&world, Some(viewer_key), dialoger_key),
        palette.npc_default
    );
    let kind13_key = spawn_test_entity(&mut world, 4002, NpcKind::Kind13, 1);
    assert_eq!(
        palette.resolve_name_color(&world, Some(viewer_key), kind13_key),
        palette.npc_default
    );
    world.get_mut(kind13_key).unwrap().entity_flags = 0x4000_0000;
    assert_eq!(
        palette.resolve_name_color(&world, Some(viewer_key), kind13_key),
        KIND13_FLAG_40000000_COLOR_ARGB
    );
}

#[test]
fn hp_bar_colors_match_binary_thresholds_and_overrides() {
    let mut normal = base_entity(1, NpcKind::Monster, 10);
    let mut boss = base_entity(2, NpcKind::Monster, 10);
    boss.entity_flags = 0x4000;

    // Integer fill_width quantization for both 50px normal and 60px boss (`(pct * width) / 100`).
    for (life_pct, expected_fill) in [
        (0, HP_BAR_RED_ARGB),
        (20, HP_BAR_RED_ARGB),
        (21, HP_BAR_RED_ARGB), // 50px: 10*5==50; 60px: 12*5==60 (not > width)
        (22, HP_BAR_YELLOW_ARGB), // 50px: 11*5==55; 60px: 13*5==65 (> width)
        (50, HP_BAR_YELLOW_ARGB),
        (51, HP_BAR_YELLOW_ARGB), // 50px: 25*2==50; 60px: 30*2==60 (not > width)
        (52, HP_BAR_GREEN_ARGB),  // 50px: 26*2==52; 60px: 31*2==62 (> width)
        (100, HP_BAR_GREEN_ARGB),
        (150, HP_BAR_GREEN_ARGB),
    ] {
        assert_eq!(
            resolve_hp_bar_colors(&normal, life_pct),
            HpBarColors {
                fill_argb: expected_fill,
                empty_argb: HP_BAR_EMPTY_ARGB,
            },
            "normal life_pct={life_pct}"
        );
        assert_eq!(
            resolve_hp_bar_colors(&boss, life_pct),
            HpBarColors {
                fill_argb: expected_fill,
                empty_argb: HP_BAR_EMPTY_ARGB,
            },
            "boss life_pct={life_pct}"
        );
    }

    // Signed `relation_byte_210 >= 4` overrides green to red; `-128` (signed < 4) does not.
    normal.relation_byte_210 = Some(4);
    assert_eq!(
        resolve_hp_bar_colors(&normal, 100).fill_argb,
        HP_BAR_RED_ARGB
    );
    normal.relation_byte_210 = Some(-128);
    assert_eq!(
        resolve_hp_bar_colors(&normal, 100).fill_argb,
        HP_BAR_GREEN_ARGB
    );

    // Non-player does not apply kind-5 mode 2/3 HP bar override.
    normal.relation_mode_211 = Some(2);
    assert_eq!(
        resolve_hp_bar_colors(&normal, 100).fill_argb,
        HP_BAR_GREEN_ARGB
    );

    // Kind-5 player `relation_mode_211 == Some(2) / Some(3)` overrides even over `relation_byte_210 >= 4`.
    let mut player = base_entity(3, NpcKind::Player, 10);
    player.relation_byte_210 = Some(4);
    player.relation_mode_211 = Some(2);
    assert_eq!(
        resolve_hp_bar_colors(&player, 100),
        HpBarColors {
            fill_argb: HP_BAR_PLAYER_MODE2_ARGB,
            empty_argb: HP_BAR_EMPTY_ARGB,
        }
    );
    player.relation_mode_211 = Some(3);
    assert_eq!(
        resolve_hp_bar_colors(&player, 100),
        HpBarColors {
            fill_argb: HP_BAR_PLAYER_MODE3_ARGB,
            empty_argb: HP_BAR_EMPTY_ARGB,
        }
    );
}

#[test]
fn npc_target_applies_to_selected_non_combat_npc() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.recenter_region_window(jx2_render::coords::RegionCoord::new(3, 3));
    let key = spawn_test_entity(&mut world, 4099, NpcKind::Dialoger, 1);

    let palette = NameColorPalette {
        npc_default: 0xFF00_FF00,
        npc_target: 0xFFAA_BBCC,
        ..NameColorPalette::default()
    };
    assert_eq!(palette.npc_target_color(), 0xFFAA_BBCC);
    assert_eq!(palette.resolve_name_color(&world, None, key), 0xFF00_FF00);

    assert!(world.select_entity_by_dw_id(4099));
    assert_eq!(palette.resolve_name_color(&world, None, key), 0xFFAA_BBCC);
}
