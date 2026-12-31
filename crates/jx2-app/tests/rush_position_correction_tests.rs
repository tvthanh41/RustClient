use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use jx2_app::game_loop::TICK_DURATION;
use jx2_app::GameSession;
use jx2_combat::{CastDecision, CastTarget};
use jx2_item::{default_profile_rooms, EquipmentSlot, ItemKey, ROOM_EQUIP};
use jx2_protocol::npc::{
    C2sNpcCommandSync, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcPosMinSync,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{
    ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cItemSync, S2cSyncWorld, ServerPacket,
    WireAttackTarget,
};
use jx2_render::{IsometricCamera, RegionCoord, WorldMpsCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcDoing, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const TARGET_MPS: (i32, i32) = (ACTIVE_MPS.0 + 360, ACTIVE_MPS.1);
const LOCAL_PLAYER_ID: u32 = 0x1001;
const TARGET_ID: u32 = 0x2001;
const RUSH_SKILL_ID: u16 = 30235;
const FOLLOWUP_SKILL_ID: u16 = 993;

fn feed_packet(session: &mut GameSession, packet: ServerPacket) {
    let mut encoder = ProtocolDispatcher::new();
    let bytes = encoder.encode_s2c(&packet).expect("S2C packet must encode");
    assert!(session.feed_network_frame(&bytes));
}

fn local_player_sync_packet() -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id: LOCAL_PLAYER_ID,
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
        map_x: ACTIVE_MPS.0,
        map_y: ACTIVE_MPS.1,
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

fn target_sync_packet() -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id: TARGET_ID,
        position: PackedNpcPosition {
            mps_x: TARGET_MPS.0 as u32,
            mps_y: TARGET_MPS.1 as u32,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: 1,
        kind: 0,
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
        name: "RushTarget".to_string(),
    }))
}

fn setup_rush_session() -> GameSession {
    let client_path = Path::new(REAL_CLIENT_DIR);
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        .chain(["script.pak"])
    {
        let archive = PakArchive::open(data_dir.join(pak_name))
            .unwrap_or_else(|error| panic!("failed to open {pak_name}: {error}"));
        vfs.add_package(archive);
    }
    let vfs = Arc::new(vfs);
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("load real world fixtures");
    let mut session = GameSession::new(sim);
    session
        .configure_items(&vfs, &default_profile_rooms(), &[EquipmentSlot::new(2)])
        .expect("configure real item catalog");
    feed_packet(
        &mut session,
        ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: ACTIVE_CENTER.region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_packet(&mut session, local_player_sync_packet());
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(RUSH_SKILL_ID, 1);

    let catalog = session.item_catalog().expect("configured item catalog");
    let gloves = (1..=100u16)
        .map(|particular| ItemKey {
            genre: 0,
            detail: 0,
            particular,
        })
        .find(|&key| catalog.get(key).is_some())
        .expect("real item catalog must contain gloves");
    let mut weapon = S2cItemSync::new(
        9300,
        gloves.genre,
        gloves.detail,
        gloves.particular,
        1,
        0,
        ItemGridCoord::new(ROOM_EQUIP, 0, 2),
    );
    weapon.max_durability = 100;
    weapon.cur_durability = 100;
    feed_packet(&mut session, ServerPacket::ItemSync(Box::new(weapon)));
    feed_packet(&mut session, target_sync_packet());
    let _ = session.drain_outbound_packets();
    session
}

fn assert_rush_chains_after_position_sync(sync_x: i32, forced_snap: bool) {
    let mut session = setup_rush_session();
    let local_key = session.sim.world.local_player.expect("local player");
    let target = WireAttackTarget::EntityId(TARGET_ID);
    let decision = session.request_cast(RUSH_SKILL_ID, CastTarget::Entity(TARGET_ID));
    assert!(
        matches!(decision, CastDecision::Admitted(_)),
        "{decision:?}"
    );
    assert_eq!(
        session.drain_outbound_packets(),
        [ClientPacket::NpcCommandSync(C2sNpcCommandSync::attack(
            RUSH_SKILL_ID,
            1,
            target,
            0,
            0,
        ))]
    );

    let local = session.sim.world.get(local_key).expect("local player");
    let life_before_sync = local.life_percent;
    assert_eq!(
        local.mps_pos(),
        WorldMpsCoord::new_2d(ACTIVE_MPS.0, ACTIVE_MPS.1)
    );
    assert_eq!(local.doing, NpcDoing::Attack);
    assert!(local.rush.is_some());
    feed_packet(
        &mut session,
        ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: LOCAL_PLAYER_ID,
            position: PackedNpcPosition {
                mps_x: sync_x as u32,
                mps_y: ACTIVE_MPS.1 as u32,
                life_percent: 100,
                dir: 0,
                flag_bit30: forced_snap,
            },
            flags1: (1 << 4) | 1,
            flags2: 0,
        }),
    );
    let local = session.sim.world.get(local_key).expect("local player");
    assert_eq!(local.mps_pos(), WorldMpsCoord::new_2d(sync_x, ACTIVE_MPS.1));
    assert_eq!(local.life_percent, life_before_sync);
    assert_eq!(local.doing, NpcDoing::Attack);
    assert!(
        local.rush.is_some(),
        "position sync cleared the active rush (forced_snap={forced_snap})"
    );

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let mut now = Instant::now();
    let mut previous_x = sync_x;
    for tick in 1..=6 {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
        assert!(
            session.drain_outbound_packets().is_empty(),
            "extra C2S packet at tick {tick} (forced_snap={forced_snap})"
        );

        let releases = session.sim.world.drain_cast_release_events();
        let local = session.sim.world.get(local_key).expect("local player");
        let position = local.mps_pos();
        if releases.is_empty() {
            assert!(
                position.x > previous_x,
                "rush stalled at tick {tick} (forced_snap={forced_snap})"
            );
            previous_x = position.x;
            continue;
        }
        assert_eq!(releases.len(), 1);
        assert_eq!(releases[0].caster_dw_id, LOCAL_PLAYER_ID);
        assert_eq!(releases[0].skill_id, RUSH_SKILL_ID);
        let distance =
            f64::from(TARGET_MPS.0 - position.x).hypot(f64::from(TARGET_MPS.1 - position.y));
        assert!(
            distance < 64.0,
            "rush released {distance} MPS from its target"
        );
        assert_eq!(local.doing, NpcDoing::Attack);
        assert_eq!(
            local.active_cast.expect("active follow-up cast").skill_id,
            FOLLOWUP_SKILL_ID
        );
        return;
    }
    panic!("rush must chain {FOLLOWUP_SKILL_ID} within six ticks (forced_snap={forced_snap})");
}

#[test]
fn local_type20_rush_keeps_followup_after_position_snap() {
    assert_rush_chains_after_position_sync(ACTIVE_MPS.0 + 16, true);
    assert_rush_chains_after_position_sync(ACTIVE_MPS.0, false);
}
