use jx2_protocol::combat::S2cPlayerPkSync;
use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcTagValueSync,
};
use jx2_protocol::player::{
    AntiAddictionState, RoleSex, S2cNpcNicknameSync, S2cPlayerAttr2Sync, S2cPlayerAttrSync,
    S2cPlayerCharmSync, S2cPlayerNormalSync, S2cPlayerRebornSync,
};
use jx2_protocol::{ProtocolDispatcher, S2cSyncTaskValue, ServerPacket};
use jx2_world::{
    LocalPkRelationView, LocalVitalSync, NpcTemplateTable, PlayerTitleTable, RegionCoord,
    WorldState, WorldSyncHandler, SHOW_NICKNAME_TITLE_KEY,
};

fn setup_world() -> (WorldState, WorldSyncHandler) {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(0, RegionCoord::new(0, 0).region_id(), 0);
    (world, WorldSyncHandler::new())
}

fn deliver_wire(
    world: &mut WorldState,
    sync: &mut WorldSyncHandler,
    packet: ServerPacket,
    tick: u64,
) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(&packet)
        .expect("S2C packet should encode");
    let decoded = dispatcher
        .decode_s2c(&bytes)
        .expect("S2C packet should decode");
    sync.handle_packet(world, &decoded, tick);
}

#[allow(clippy::too_many_arguments)]
fn player_normal_packet(
    player_id: u32,
    aux_0c: u8,
    max_life: u32,
    life: u32,
    max_mana: u32,
    mana: u32,
    stamina_raw: u16,
) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
        sex: u8::from(RoleSex::Male),
        figure: 1,
        level: 55,
        camp: 2,
        raw_0b: 0,
        aux_0c,
        exp_low: 0,
        exp_high: 0,
        stat_15: 20,
        stat_17: 20,
        stat_19: 20,
        stat_1b: 20,
        stat_1d: 20,
        field_1f: max_life,
        life,
        field_27: max_mana,
        mana,
        field_2f: 0,
        attr_11_raw: stamina_raw,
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
        name: format!("Player{player_id}"),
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

fn remote_player_0x24(id: u32) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: 128,
            mps_y: 128,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: 0,
        kind: 5,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_byte: 0,
        camp: 2,
        name: format!("Player{id}"),
        ..Default::default()
    }))
}

#[test]
fn vital_sync_tracks_0x23_snapshot_and_0x34_hi_lo_tags_with_life_percent() {
    let (mut world, mut sync) = setup_world();

    deliver_wire(
        &mut world,
        &mut sync,
        player_normal_packet(1001, 0, 2000, 1500, 800, 450, 320),
        1,
    );

    let local_key = world.local_player.expect("local player bound");
    let local = world.get(local_key).expect("local entity exists");
    assert_eq!(
        local.vital_sync,
        LocalVitalSync {
            life: Some(1500),
            max_life: Some(2000),
            mana: Some(450),
            max_mana: Some(800),
            stamina: Some(320),
            max_stamina: None,
        }
    );
    assert_eq!(local.life_percent, 75);

    // Non-local entity must ignore vital tags 0x10..=0x19.
    deliver_wire(&mut world, &mut sync, remote_player_0x24(2002), 2);
    let remote_key = world.get_by_dw_id(2002).expect("remote entity exists");
    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 2002,
            pairs: vec![
                (0x10, 0x0002),
                (0x11, 0x0000),
                (0x12, 0x0001),
                (0x13, 0x0000),
                (0x14, 0x0001),
                (0x15, 0x0000),
                (0x16, 0x0000),
                (0x17, 0x0500),
                (0x18, 999),
                (0x19, 888),
            ],
        }),
        3,
    );
    let remote = world.get(remote_key).expect("remote entity exists");
    assert_eq!(remote.vital_sync, LocalVitalSync::default());
    assert_eq!(remote.life_percent, 100);

    // Local S2C 0x34 tags 0x10..=0x19 merge 32-bit hi/lo words and recompute life_percent.
    // max_life = 0x0002_A000 (172_032), life = 0x0001_5000 (86_016) -> 50%
    // max_mana = 0x0002_2000 (139_264), mana = 0x0001_1000 (69_632)
    // max_stamina = 420, stamina = 315
    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1001,
            pairs: vec![
                (0x10, 0x0002),
                (0x11, 0xa000),
                (0x12, 0x0001),
                (0x13, 0x5000),
                (0x14, 0x0002),
                (0x15, 0x2000),
                (0x16, 0x0001),
                (0x17, 0x1000),
                (0x18, 420),
                (0x19, 315),
            ],
        }),
        4,
    );

    let local = world.get(local_key).expect("local entity exists");
    assert_eq!(
        local.vital_sync,
        LocalVitalSync {
            life: Some(0x0001_5000),
            max_life: Some(0x0002_a000),
            mana: Some(0x0001_1000),
            max_mana: Some(0x0002_2000),
            stamina: Some(315),
            max_stamina: Some(420),
        }
    );
    assert_eq!(local.life_percent, 50);

    // Same-ID 0x23 re-sync updates vital_sync fields (preserving max_stamina from 0x34).
    deliver_wire(
        &mut world,
        &mut sync,
        player_normal_packet(1001, 2, 3000, 900, 1200, 600, (-5_i16) as u16),
        5,
    );
    let local = world.get(local_key).expect("local entity exists");
    assert_eq!(
        local.vital_sync,
        LocalVitalSync {
            life: Some(900),
            max_life: Some(3000),
            mana: Some(600),
            max_mana: Some(1200),
            stamina: Some(-5),
            max_stamina: Some(420),
        }
    );
    assert_eq!(local.life_percent, 30);
}

#[test]
fn pk_sync_0x3a_and_0x23_aux_0c_update_modes_clamped_value_and_equip_context() {
    let (mut world, mut sync) = setup_world();

    assert_eq!(world.local_pk_state().normal_pk_mode(), None);
    assert_eq!(world.local_pk_state().normal_pk_submode(), None);
    assert_eq!(world.local_pk_state().pk_value(), None);

    // 1. Fresh 0x23 spawn with aux_0c = 15 (clamped to 10).
    deliver_wire(
        &mut world,
        &mut sync,
        player_normal_packet(1001, 15, 1000, 1000, 500, 500, 100),
        1,
    );
    assert_eq!(world.local_pk_state().normal_pk_mode(), Some(0));
    assert_eq!(world.local_pk_state().normal_pk_submode(), Some(0));
    assert_eq!(world.local_pk_state().pk_value(), Some(10));
    assert_eq!(
        world.local_equip_context().expect("equip context").pk_mode,
        Some(0)
    );

    // 2. S2C 0x3A sub-cmd 1 with 0x21 -> mode 1, submode 2 -> feeds local_equip_context().pk_mode.
    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::PlayerPkSync(S2cPlayerPkSync::new(1, vec![0x21])),
        2,
    );
    assert_eq!(world.local_pk_state().normal_pk_mode(), Some(1));
    assert_eq!(world.local_pk_state().normal_pk_submode(), Some(2));
    assert_eq!(
        world.local_equip_context().expect("equip context").pk_mode,
        Some(1)
    );

    // 3. S2C 0x3A sub-cmd 5 clamping (-3 -> 0, 15 -> 10, 4 -> 4).
    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::PlayerPkSync(S2cPlayerPkSync::new(5, vec![(-3_i8) as u8])),
        3,
    );
    assert_eq!(world.local_pk_state().pk_value(), Some(0));

    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::PlayerPkSync(S2cPlayerPkSync::new(5, vec![15])),
        4,
    );
    assert_eq!(world.local_pk_state().pk_value(), Some(10));

    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::PlayerPkSync(S2cPlayerPkSync::new(5, vec![4])),
        5,
    );
    assert_eq!(world.local_pk_state().pk_value(), Some(4));

    // Empty payloads for sub-cmd 1 / 5 must be ignored without changing state.
    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::PlayerPkSync(S2cPlayerPkSync::new(1, vec![])),
        6,
    );
    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::PlayerPkSync(S2cPlayerPkSync::new(5, vec![])),
        7,
    );
    assert_eq!(world.local_pk_state().normal_pk_mode(), Some(1));
    assert_eq!(world.local_pk_state().normal_pk_submode(), Some(2));
    assert_eq!(world.local_pk_state().pk_value(), Some(4));

    // Row-9 fields remain untouched and authoritative.
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Authoritative {
            enmity_state: 0,
            enmity_target_id: 0,
            exercise_active: false,
        }
    );

    // 4. Same-ID 0x23 branch refreshes pk_value from aux_0c (-3 -> 0).
    deliver_wire(
        &mut world,
        &mut sync,
        player_normal_packet(1001, (-3_i8) as u8, 1000, 1000, 500, 500, 100),
        8,
    );
    assert_eq!(world.local_pk_state().pk_value(), Some(0));

    // 5. Pre-existing 0x24 entity rebind branch sets vital_sync and clamps aux_0c (7 -> 7).
    deliver_wire(&mut world, &mut sync, remote_player_0x24(3003), 9);
    deliver_wire(
        &mut world,
        &mut sync,
        player_normal_packet(3003, 7, 2500, 1250, 900, 450, 210),
        10,
    );
    assert_eq!(world.local_pk_state().owner_dw_id(), Some(3003));
    assert_eq!(world.local_pk_state().normal_pk_mode(), Some(0));
    assert_eq!(world.local_pk_state().pk_value(), Some(7));
    let rebound_key = world.local_player.expect("rebound local player");
    assert_eq!(
        world.get(rebound_key).expect("rebound entity").vital_sync,
        LocalVitalSync {
            life: Some(1250),
            max_life: Some(2500),
            mana: Some(450),
            max_mana: Some(900),
            stamina: Some(210),
            max_stamina: None,
        }
    );
}

#[test]
fn f3_tab1_sync_updates_reputation_charm_nickname_titles_and_reborn() {
    let (mut world, mut sync) = setup_world();

    deliver_wire(
        &mut world,
        &mut sync,
        player_normal_packet(1001, 0, 1000, 1000, 500, 500, 100),
        1,
    );
    deliver_wire(&mut world, &mut sync, remote_player_0x24(2002), 2);
    let local_key = world.local_player.expect("local player");
    let remote_key = world.get_by_dw_id(2002).expect("remote player");

    // 1. S2C 0x34 tags 0x1c (lo16) / 0x1d (hi16) -> reputation (including signed hi16)
    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1001,
            pairs: vec![(0x1c, 0x5678), (0x1d, 0x1234)],
        }),
        3,
    );
    assert_eq!(world.get(local_key).unwrap().reputation, 0x1234_5678);

    // 2. S2C 0x5e -> updates stall_name on Player entities only
    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::NpcNicknameSync(S2cNpcNicknameSync::new(2002, "Biệt Hiệu Mới")),
        4,
    );
    assert_eq!(world.get(remote_key).unwrap().stall_name, "Biệt Hiệu Mới");

    // 3. S2C 0xa4 -> updates charm on local player
    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::PlayerCharmSync(S2cPlayerCharmSync::new(2500)),
        5,
    );
    assert_eq!(world.get(local_key).unwrap().charm, 2500);

    // 4. S2C 0x32 sub=0x0f/0x10 -> add (dedup) & remove owned_titles
    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::PlayerAttrSync(S2cPlayerAttrSync::add_title(1, 10)),
        6,
    );
    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::PlayerAttrSync(S2cPlayerAttrSync::add_title(1, 10)),
        7,
    );
    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::PlayerAttrSync(S2cPlayerAttrSync::add_title(2, 20)),
        8,
    );
    assert_eq!(
        world.get(local_key).unwrap().owned_titles,
        vec![(1, 10), (2, 20)]
    );
    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::PlayerAttrSync(S2cPlayerAttrSync::remove_title(1, 10)),
        9,
    );
    assert_eq!(world.get(local_key).unwrap().owned_titles, vec![(2, 20)]);

    // 5. S2C 0x33 sub=0x00 -> active_title & (0xff, 0xffff) custom_text_title_enabled
    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::PlayerAttr2Sync(S2cPlayerAttr2Sync::active_title(
            1001,
            SHOW_NICKNAME_TITLE_KEY.0,
            SHOW_NICKNAME_TITLE_KEY.1,
        )),
        10,
    );
    assert_eq!(
        world.get(local_key).unwrap().active_title,
        Some(SHOW_NICKNAME_TITLE_KEY)
    );
    assert!(world.get(local_key).unwrap().custom_text_title_enabled);

    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::PlayerAttr2Sync(S2cPlayerAttr2Sync::active_title(1001, 2, 20)),
        11,
    );
    assert_eq!(world.get(local_key).unwrap().active_title, Some((2, 20)));
    assert!(!world.get(local_key).unwrap().custom_text_title_enabled);

    // 6. Reborn 0..=5 via task 0x602, then 6..=10 via S2C 0x87 -> wired into Dodge/Accuracy & equip ctx
    let before_reborn = world.local_combat_attributes().unwrap();
    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 0x602,
            value: (3 << 8) | 4,
        }),
        12,
    );
    assert_eq!(world.local_effective_reborn(), Some(4));
    assert_eq!(world.local_effective_cultural(), Some(3));
    assert_eq!(world.local_equip_context().unwrap().reborn_count, Some(4));
    let after_task_reborn = world.local_combat_attributes().unwrap();
    assert!(after_task_reborn.dodge > before_reborn.dodge);
    assert!(after_task_reborn.accuracy > before_reborn.accuracy);

    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::PlayerRebornSync(Box::new(S2cPlayerRebornSync::new(3, 2))),
        13,
    );
    assert_eq!(world.local_effective_reborn(), Some(8));
    assert_eq!(world.local_effective_cultural(), Some(2));
    assert_eq!(world.local_equip_context().unwrap().reborn_count, Some(8));
    let after_hi_reborn = world.local_combat_attributes().unwrap();
    assert!(after_hi_reborn.dodge > after_task_reborn.dodge);
    assert!(after_hi_reborn.accuracy > after_task_reborn.accuracy);

    // 7. PlayerTitleTable resolves (GENRE, DETAIL_TYPE) -> CONTENT (and None for 0xff/0xffff)
    let mut tsv = Vec::new();
    tsv.extend_from_slice(b"GENRE\tDETAIL_TYPE\tCONTENT\tTYPE\r\n");
    tsv.extend_from_slice(b"2\t20\t");
    tsv.extend_from_slice(&jx2_data::utf8_to_tcvn3("Võ Lâm Minh Chủ"));
    tsv.extend_from_slice(b"\t1\r\n");
    let table = PlayerTitleTable::parse_raw_bytes(&tsv);
    assert_eq!(table.get(2, 20), Some("Võ Lâm Minh Chủ"));
    assert_eq!(
        table.get(SHOW_NICKNAME_TITLE_KEY.0, SHOW_NICKNAME_TITLE_KEY.1),
        None
    );
}

#[test]
fn reborn_hi_ownership_pre_bind_sync_world_and_cultural_zero_fallback() {
    let (mut world, mut sync) = setup_world();

    // S2C 0x87 before S2C 0x23 must be retained and mirrored on bind;
    // when reborn_hi == 0 and task 0x602 is unsynced, cultural falls back to Some(0), never cultural_hi.
    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::PlayerRebornSync(Box::new(S2cPlayerRebornSync::new(0, 7))),
        1,
    );
    deliver_wire(
        &mut world,
        &mut sync,
        player_normal_packet(1001, 0, 1000, 1000, 500, 500, 100),
        2,
    );
    let local_key = world.local_player.expect("local player");
    assert_eq!(world.get(local_key).unwrap().reborn_hi, 0);
    assert_eq!(world.get(local_key).unwrap().cultural_hi, 7);
    assert_eq!(world.local_effective_reborn(), Some(0));
    assert_eq!(world.local_effective_cultural(), Some(0));

    // S2C 0x87 (4, 3) survives sync_world() (map transition) and re-mirrors on same-ID S2C 0x23.
    deliver_wire(
        &mut world,
        &mut sync,
        ServerPacket::PlayerRebornSync(Box::new(S2cPlayerRebornSync::new(4, 3))),
        3,
    );
    world.sync_world(2, 0, 0);
    deliver_wire(
        &mut world,
        &mut sync,
        player_normal_packet(1001, 0, 1000, 1000, 500, 500, 100),
        4,
    );
    let rebound_key = world.local_player.expect("rebound local player");
    assert_eq!(world.get(rebound_key).unwrap().reborn_hi, 4);
    assert_eq!(world.get(rebound_key).unwrap().cultural_hi, 3);
    assert_eq!(world.local_effective_reborn(), Some(9));
    assert_eq!(world.local_effective_cultural(), Some(3));

    // Full unbind clears local_reborn_hi and local_task_0x602.
    world.unbind_local_player_counterpart(true);
    deliver_wire(
        &mut world,
        &mut sync,
        player_normal_packet(1001, 0, 1000, 1000, 500, 500, 100),
        5,
    );
    let fresh_key = world.local_player.expect("fresh local player");
    assert_eq!(world.get(fresh_key).unwrap().reborn_hi, 0);
    assert_eq!(world.local_effective_reborn(), None);
    assert_eq!(world.local_effective_cultural(), None);
}
