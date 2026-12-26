//! `TASK-13-22-02`: Integration tests verifying `GameSession::check_cast` routes through
//! `validate_cast_extended` without double-counting `cost_mana_percent`.

use std::path::Path;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_combat::{CastDecision, CastRejection, CastTarget, SkillTable};
use jx2_item::{default_profile_rooms, EquipmentSlot, ROOM_BAG, ROOM_EQUIP};
use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcTagValueSync,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{
    ItemGridCoord, ProtocolDispatcher, S2cItemRemove, S2cItemSync, S2cSyncWorld, ServerPacket,
};
use jx2_render::RegionCoord;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcKind, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;
const OTHER_PLAYER_ID: u32 = 0x1002;

fn real_vfs() -> Arc<VirtualFileSystem> {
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
        .chain(["script.pak"])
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

fn feed_session_packet(session: &mut GameSession, packet: &ServerPacket) {
    let mut encoder = ProtocolDispatcher::new();
    let bytes = encoder
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    assert!(session.feed_network_frame(&bytes));
}

fn sync_world_packet(subworld_id: u32, center: RegionCoord) -> ServerPacket {
    ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id,
        region_id: center.region_id(),
        weather: 0,
        reserved: [0; 4],
    })
}

fn local_player_sync_packet(player_id: u32, mps: (i32, i32), camp: u8) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
        sex: 1,
        figure: 0,
        level: 30,
        camp,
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

fn setup_session_with_items() -> GameSession {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    session
        .configure_items(
            &vfs,
            &default_profile_rooms(),
            &[
                EquipmentSlot::new(2),
                EquipmentSlot::new(0xa),
                EquipmentSlot::new(12),
            ],
        )
        .expect("configure_items must succeed");
    feed_session_packet(&mut session, &sync_world_packet(100, ACTIVE_CENTER));
    feed_session_packet(
        &mut session,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS, 1),
    );
    let _ = session.drain_outbound_packets();
    session
}

fn set_mana(session: &mut GameSession, current: u16, max: u16) {
    feed_session_packet(
        session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x14, 0), (0x15, max), (0x16, 0), (0x17, current)],
        }),
    );
}

#[test]
fn extended_cast_enforces_mana_percent_once_and_pk_override() {
    let mut session = setup_session_with_items();
    let tsv = concat!(
        "ID\tName\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tTargetType\tWeaponLimit\tHorseLimit\tCastInCity\tLvlSetScript\tDefaultAttrib1\tDefaultValue1\tDefaultAttrib2\tDefaultValue2\tDefaultAttrib3\tDefaultValue3\n",
        "601\tManaPctSkill\t1\t1\t1\t200\t2\t-1\t0\t1\t\tcost_mana_point\t20\tcost_mana_percent\t10\tcost_mana_percent_pk\t25\n",
    );
    session.sim.world.skills = SkillTable::parse(tsv.as_bytes());
    session.sim.world.local_skills.apply_learned_level(601, 1);

    let ground_self = CastTarget::GroundMps {
        x: ACTIVE_MPS.0,
        y: ACTIVE_MPS.1,
    };

    // Non-PK: 20 flat + 10% of 1000 = 120 (must not double-count cost_mana_percent to 220).
    set_mana(&mut session, 119, 1_000);
    assert_eq!(
        session.check_cast(601, ground_self),
        CastDecision::Rejected(CastRejection::InsufficientMana {
            required: 120,
            available: 119,
        })
    );
    set_mana(&mut session, 120, 1_000);
    assert!(matches!(
        session.check_cast(601, ground_self),
        CastDecision::Admitted(_)
    ));

    // PK target (NpcKind::Player, hostile camp): 20 flat + 25% of 1000 = 270.
    feed_session_packet(
        &mut session,
        &npc_sync_packet(OTHER_PLAYER_ID, (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1), 5, 2),
    );
    let target_key = session
        .sim
        .world
        .get_by_dw_id(OTHER_PLAYER_ID)
        .expect("other player must exist");
    assert_eq!(
        session.sim.world.get(target_key).expect("entity").kind,
        NpcKind::Player
    );

    set_mana(&mut session, 269, 1_000);
    assert_eq!(
        session.check_cast(601, CastTarget::Entity(OTHER_PLAYER_ID)),
        CastDecision::Rejected(CastRejection::InsufficientMana {
            required: 270,
            available: 269,
        })
    );
    // Mark other player as Row-9 PK target (`0x0800_0000`, relation.rs:720) so relation allows attack.
    session
        .sim
        .world
        .get_mut(target_key)
        .expect("other player must exist")
        .entity_flags |= 0x0800_0000;
    set_mana(&mut session, 270, 1_000);
    let pk_decision = session.check_cast(601, CastTarget::Entity(OTHER_PLAYER_ID));
    assert!(
        matches!(pk_decision, CastDecision::Admitted(_)),
        "expected Admitted for PK target at 270 mana, got {pk_decision:?}"
    );
}

#[test]
fn extended_cast_enforces_momentum_from_world_state() {
    let mut session = setup_session_with_items();
    let tsv = concat!(
        "ID\tName\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tTargetType\tWeaponLimit\tHorseLimit\tCastInCity\tLvlSetScript\tDefaultAttrib1\tDefaultValue1\n",
        "602\tMomentumSkill\t1\t1\t1\t200\t2\t-1\t0\t1\t\tcost_momentum\t50\n",
    );
    session.sim.world.skills = SkillTable::parse(tsv.as_bytes());
    session.sim.world.local_skills.apply_learned_level(602, 1);

    let ground_self = CastTarget::GroundMps {
        x: ACTIVE_MPS.0,
        y: ACTIVE_MPS.1,
    };

    session.sim.world.set_local_momentum(49);
    assert_eq!(
        session.check_cast(602, ground_self),
        CastDecision::Rejected(CastRejection::InsufficientMomentum {
            required: 50,
            available: 49,
        })
    );

    session.sim.world.set_local_momentum(50);
    assert!(matches!(
        session.check_cast(602, ground_self),
        CastDecision::Admitted(_)
    ));
}

#[test]
fn extended_cast_enforces_bag_reagents_and_slot12_thrown_and_ammo() {
    let mut session = setup_session_with_items();
    let reagent_id: u32 = (2u32 << 16) | 5u32;
    let tsv = format!(
        concat!(
            "ID\tName\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tTargetType\tWeaponLimit\tHorseLimit\tCastInCity\tLvlSetScript\tDefaultAttrib1\tDefaultValue1\tDefaultAttrib2\tDefaultValue2\n",
            "603\tReagentSkill\t1\t1\t1\t200\t2\t-1\t0\t1\t\tcost_goods_id\t{reagent_id}\tcost_goods_num\t3\n",
            "604\tThrownSkill\t1\t1\t1\t200\t2\t-1\t0\t1\t\tcost_usable_id_1\t11\tcost_usable_num_1\t1\n",
            "605\tAmmoSkill\t1\t1\t1\t200\t2\t-1\t0\t1\t\tcost_usable_id_1\t15\tcost_usable_num_1\t1\n",
        ),
        reagent_id = reagent_id,
    );
    session.sim.world.skills = SkillTable::parse(tsv.as_bytes());
    for skill_id in [603, 604, 605] {
        session
            .sim
            .world
            .local_skills
            .apply_learned_level(skill_id, 1);
    }

    let ground_self = CastTarget::GroundMps {
        x: ACTIVE_MPS.0,
        y: ACTIVE_MPS.1,
    };

    assert_eq!(
        session.check_cast(603, ground_self),
        CastDecision::Rejected(CastRejection::InsufficientReagent {
            item_id: reagent_id,
            required: 3,
            available: 0,
        })
    );
    assert_eq!(
        session.check_cast(604, ground_self),
        CastDecision::Rejected(CastRejection::MissingThrownWeapon)
    );
    assert_eq!(
        session.check_cast(605, ground_self),
        CastDecision::Rejected(CastRejection::MissingAmmo)
    );

    // Populate bag with 3 units of genre=2, detail=5 reagent (`cur_durability` is stack count for genre != 0).
    for (idx, item_id) in [9011u32, 9012, 9013].into_iter().enumerate() {
        let mut reagent_pkt = S2cItemSync::new(
            item_id,
            2,
            5,
            1,
            1,
            0,
            ItemGridCoord::new(ROOM_BAG, idx as u8, 0),
        );
        reagent_pkt.cur_durability = 1;
        feed_session_packet(&mut session, &ServerPacket::ItemSync(Box::new(reagent_pkt)));
    }
    let reagent_decision = session.check_cast(603, ground_self);
    assert!(
        matches!(reagent_decision, CastDecision::Admitted(_)),
        "expected Admitted with 3 reagent units, got {reagent_decision:?}"
    );

    // Equip thrown weapon (detail 11) in slot 12.
    let thrown_pkt = S2cItemSync::new(9002, 2, 11, 1, 1, 0, ItemGridCoord::new(ROOM_EQUIP, 0, 12));
    feed_session_packet(&mut session, &ServerPacket::ItemSync(Box::new(thrown_pkt)));
    assert!(matches!(
        session.check_cast(604, ground_self),
        CastDecision::Admitted(_)
    ));
    assert_eq!(
        session.check_cast(605, ground_self),
        CastDecision::Rejected(CastRejection::MissingAmmo)
    );

    // Swap slot 12 to ammo (detail 15).
    feed_session_packet(
        &mut session,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 9002 }),
    );
    let ammo_pkt = S2cItemSync::new(9003, 2, 15, 1, 1, 0, ItemGridCoord::new(ROOM_EQUIP, 0, 12));
    feed_session_packet(&mut session, &ServerPacket::ItemSync(Box::new(ammo_pkt)));
    assert_eq!(
        session.check_cast(604, ground_self),
        CastDecision::Rejected(CastRejection::MissingThrownWeapon)
    );
    assert!(matches!(
        session.check_cast(605, ground_self),
        CastDecision::Admitted(_)
    ));
}
