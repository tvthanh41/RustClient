use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jx2_app::{GameSession, MIN_POTION_COOLDOWN_MS};
use jx2_combat::{CastDecision, CastRejection, CastTarget};
use jx2_item::{default_profile_rooms, EquipmentSlot, ItemKey, ROOM_BAG, ROOM_EQUIP};
use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcDeathSync, S2cNpcNormalSync, S2cNpcTagValueSync,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNotifyEnvelope, C2sObjStateRequest, C2sUseItem, ClientPacket, ItemGridCoord,
    ProtocolDispatcher, S2cItemSync, S2cObjAddSync, S2cObjRemove, S2cObjSyncPayload,
    S2cObjSyncState, S2cQuickBarSync, S2cSyncWorld, ServerPacket,
};
use jx2_render::{IsometricCamera, RegionCoord, WorldMpsCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{LocalVitalSync, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const LOCAL_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;

const ITEM_DATA_ID: i32 = 1001;
const MONEY_DATA_ID: i32 = 1002;
const MAP_OBJ_DATA_ID: i32 = 1003;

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

fn feed_s2c(session: &mut GameSession, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly: {packet:?}"
    );
}

fn local_player_sync_packet(life: u32, max_life: u32, mana: u32, max_mana: u32) -> ServerPacket {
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
        field_1f: max_life,
        life,
        field_27: max_mana,
        mana,
        field_2f: 0,
        attr_11_raw: 250,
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
        name: "HeroLocal".to_string(),
        secondary_name: String::new(),
        feature_flags: 0,
        anti_addiction: AntiAddictionState::default(),
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        player_word_ee: 0,
        stat_f9: 0,
        stat_fd: 0,
        tong_name_id: 0,
    }))
}

fn setup_session(mana: u32, max_mana: u32) -> GameSession {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);
    let rooms = default_profile_rooms();
    let slots = vec![EquipmentSlot::new(0), EquipmentSlot::new(2)];
    session
        .configure_items(&vfs, &rooms, &slots)
        .expect("configure_items should succeed");

    session
        .sim
        .world
        .ground_objects
        .register_data_kind(ITEM_DATA_ID, 2);
    session
        .sim
        .world
        .ground_objects
        .register_data_kind(MONEY_DATA_ID, 3);
    session
        .sim
        .world
        .ground_objects
        .register_data_kind(MAP_OBJ_DATA_ID, 0);

    feed_s2c(
        &mut session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: ACTIVE_CENTER.region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        &mut session,
        &local_player_sync_packet(100, 100, mana, max_mana),
    );
    let _ = session.drain_outbound_packets();
    session
}

fn obj_add_packet(obj_id: u32, data_id: i32, map_x: i32, map_y: i32) -> ServerPacket {
    ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(S2cObjSyncPayload {
        dir: 0,
        obj_id,
        data_id,
        map_x,
        map_y,
        param1: 0,
        param0: 1,
        state: 0,
        color_or_flag: 0,
        sound_flag: true,
        have_name: true,
        raw_name: b"DropItem".to_vec(),
    })))
}

fn add_bag_item(session: &mut GameSession, item_id: u32, key: ItemKey, x: u8, y: u8) {
    let pkt = S2cItemSync::new(
        item_id,
        key.genre,
        key.detail,
        key.particular,
        1,
        0,
        ItemGridCoord::new(ROOM_BAG, x, y),
    );
    feed_s2c(session, &ServerPacket::ItemSync(Box::new(pkt)));
}

fn pack_quickbar_slot(col: u8, page: u8, entry_type: u8, param: u8) -> u32 {
    u32::from(col & 0x07)
        | (u32::from(page & 0x03) << 3)
        | (u32::from(entry_type & 0x07) << 5)
        | (u32::from(param & 0x3f) << 8)
}

fn test_camera() -> IsometricCamera {
    IsometricCamera::with_focus(LOCAL_MPS.0, LOCAL_MPS.1, 1280, 720)
}

fn dialog_npc_packet(id: u32, mps: (i32, i32)) -> ServerPacket {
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
        kind: 6,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_flags: 0,
        state_byte: 0,
        stats_3d_41: [0; 5],
        camp: 1,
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

#[test]
fn pick_nearest_in_range_150_mps_emits_pick_obj_immediately() {
    let mut session = setup_session(100, 100);

    // Non-pickable MapObj closer (50 MPS) must be ignored by request_pick_nearest_obj.
    feed_s2c(
        &mut session,
        &obj_add_packet(10, MAP_OBJ_DATA_ID, LOCAL_MPS.0 + 50, LOCAL_MPS.1),
    );
    // Pickable Item at 150 MPS (<= 200 MPS pickup threshold).
    feed_s2c(
        &mut session,
        &obj_add_packet(42, ITEM_DATA_ID, LOCAL_MPS.0 + 150, LOCAL_MPS.1),
    );

    assert!(session.request_pick_nearest_obj());
    assert_eq!(session.pending_pickup_obj_id(), None);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::pick_obj(42))]
    );
}

#[test]
fn pick_obj_at_450_mps_approaches_via_c2s_0x24_then_emits_pick_obj_at_200_mps() {
    let mut session = setup_session(100, 100);
    let camera = test_camera();
    let mut now = Instant::now();

    feed_s2c(
        &mut session,
        &obj_add_packet(77, MONEY_DATA_ID, LOCAL_MPS.0 + 450, LOCAL_MPS.1),
    );

    assert!(session.request_pick_nearest_obj());
    assert_eq!(session.pending_pickup_obj_id(), Some(77));

    let initial_pkts = session.drain_outbound_packets();
    assert!(
        initial_pkts
            .iter()
            .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))),
        "expected C2S 0x23 approach move command, got {initial_pkts:?}"
    );
    assert!(
        !initial_pkts
            .iter()
            .any(|p| matches!(p, ClientPacket::Notify(_))),
        "must not emit C2S 0x26/0x03 while > 200 MPS away"
    );

    let mut picked = false;
    let tick_dt = Duration::from_millis(56);
    for _ in 0..80 {
        now += tick_dt;
        let _ = session.update_simulated(tick_dt, now, &camera);
        let pkts = session.drain_outbound_packets();
        if pkts
            .iter()
            .any(|p| *p == ClientPacket::Notify(C2sNotifyEnvelope::pick_obj(77)))
        {
            picked = true;
            break;
        }
    }

    assert!(
        picked,
        "local player should approach within <= 200 MPS and emit C2S 0x26/0x03"
    );
    assert_eq!(session.pending_pickup_obj_id(), None);
}

#[test]
fn pending_pickup_cancels_on_obj_remove_click_move_sync_world_and_death() {
    let camera = test_camera();

    // 1. S2C 0x2f ObjRemove (non-matching preserves, matching clears)
    let mut session = setup_session(100, 100);
    feed_s2c(
        &mut session,
        &obj_add_packet(81, ITEM_DATA_ID, LOCAL_MPS.0 + 450, LOCAL_MPS.1),
    );
    assert!(session.request_pick_obj(81));
    assert_eq!(session.pending_pickup_obj_id(), Some(81));

    feed_s2c(
        &mut session,
        &ServerPacket::ObjRemove(S2cObjRemove {
            obj_id: 999,
            pad: 1,
        }),
    );
    assert_eq!(session.pending_pickup_obj_id(), Some(81));

    feed_s2c(
        &mut session,
        &ServerPacket::ObjRemove(S2cObjRemove { obj_id: 81, pad: 1 }),
    );
    assert_eq!(session.pending_pickup_obj_id(), None);

    // 2. request_click_move cancels pending pickup
    feed_s2c(
        &mut session,
        &obj_add_packet(82, ITEM_DATA_ID, LOCAL_MPS.0 + 450, LOCAL_MPS.1),
    );
    assert!(session.request_pick_obj(82));
    assert_eq!(session.pending_pickup_obj_id(), Some(82));
    let click_screen =
        camera.world_to_screen(WorldMpsCoord::new_2d(LOCAL_MPS.0 - 200, LOCAL_MPS.1));
    let _ = session.request_click_move(&camera, click_screen);
    assert_eq!(session.pending_pickup_obj_id(), None);

    // 3. SyncWorld cancels pending pickup
    feed_s2c(
        &mut session,
        &obj_add_packet(83, ITEM_DATA_ID, LOCAL_MPS.0 + 450, LOCAL_MPS.1),
    );
    assert!(session.request_pick_obj(83));
    assert_eq!(session.pending_pickup_obj_id(), Some(83));
    feed_s2c(
        &mut session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 101,
            region_id: ACTIVE_CENTER.region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    assert_eq!(session.pending_pickup_obj_id(), None);

    // 4. request_talk_to_npc cancels pending pickup (in-range and out-of-range no-grid branches)
    let mut session = setup_session(100, 100);
    feed_s2c(
        &mut session,
        &obj_add_packet(84, ITEM_DATA_ID, LOCAL_MPS.0 + 450, LOCAL_MPS.1),
    );
    feed_s2c(
        &mut session,
        &dialog_npc_packet(0x2001, (LOCAL_MPS.0 + 200, LOCAL_MPS.1)),
    );
    feed_s2c(
        &mut session,
        &dialog_npc_packet(0x2002, (LOCAL_MPS.0 + 1500, LOCAL_MPS.1)),
    );
    assert!(session.request_pick_obj(84));
    assert_eq!(session.pending_pickup_obj_id(), Some(84));
    assert!(session
        .request_talk_to_npc(0x2001)
        .expect("in-range talk succeeds"));
    assert_eq!(session.pending_pickup_obj_id(), None);

    assert!(session.request_pick_obj(84));
    assert_eq!(session.pending_pickup_obj_id(), Some(84));
    let mut now = Instant::now();
    let tick_dt = Duration::from_millis(56);
    for _ in 0..2 {
        now += tick_dt;
        let _ = session.update_simulated(tick_dt, now, &camera);
    }
    assert_eq!(session.pending_pickup_obj_id(), Some(84));
    assert!(!session
        .request_talk_to_npc(0x2002)
        .expect("out-of-range talk approach starts"));
    assert_eq!(session.pending_pickup_obj_id(), None);
    assert_eq!(session.pending_talk_npc_id(), Some(0x2002));

    // 5. Local death cancels pending pickup
    let mut session = setup_session(100, 100);
    feed_s2c(
        &mut session,
        &obj_add_packet(85, ITEM_DATA_ID, LOCAL_MPS.0 + 450, LOCAL_MPS.1),
    );
    assert!(session.request_pick_obj(85));
    assert_eq!(session.pending_pickup_obj_id(), Some(85));
    feed_s2c(
        &mut session,
        &ServerPacket::NpcDeathSync(S2cNpcDeathSync {
            id: LOCAL_PLAYER_ID,
            param: 0,
        }),
    );
    assert_eq!(session.pending_pickup_obj_id(), None);
}

#[test]
fn s2c_0x23_and_0x34_mana_tags_drive_local_vitals_and_check_cast() {
    let mut session = setup_session(200, 300);

    assert_eq!(
        session.local_vitals(),
        Some(LocalVitalSync {
            life: Some(100),
            max_life: Some(100),
            mana: Some(200),
            max_mana: Some(300),
            stamina: Some(250),
            max_stamina: None,
        })
    );
    assert_eq!(session.local_mana_values(), Some((200, 300)));

    // Find a real supported active skill with a positive mana cost at level 1.
    let (skill_id, mana_cost, weapon_limit) = (1u16..=400)
        .find_map(|id| {
            let def = session.sim.world.skills.get(id)?;
            let row = session.sim.world.skills.combat_row(id)?;
            if !matches!(def.skill_type % 100, -1..=2)
                || !session.sim.world.skills.is_valid_skill_level(id, 1)
                || row.horse_limit == 2
            {
                return None;
            }
            let data = session.sim.resolve_skill_level(id, 1)?.ok()?;
            let cost = data.cost_mana();
            (cost > 0
                && data.attr_value("cost_mana_percent").unwrap_or(0) == 0
                && data.attr_value("cost_life_point").unwrap_or(0) == 0
                && data.attr_value("cost_life_percent").unwrap_or(0) == 0
                && data.attr_value("cost_stamina_point").unwrap_or(0) == 0)
                .then_some((id, cost, row.weapon_limit))
        })
        .expect("real skills.txt must contain at least one supported skill with cost_mana > 0");
    if weapon_limit != -1 && (weapon_limit & 0x8000) == 0 {
        let detail = (0u8..15)
            .find(|&dt| (weapon_limit & (1i32 << dt)) != 0)
            .expect("weapon_limit must allow at least one weapon detail type");
        feed_s2c(
            &mut session,
            &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
                9002,
                0,
                detail,
                1,
                1,
                0,
                ItemGridCoord::new(ROOM_EQUIP, 0, 2),
            ))),
        );
    }
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(skill_id, 1);

    let target = CastTarget::GroundMps {
        x: LOCAL_MPS.0,
        y: LOCAL_MPS.1,
    };

    // Update max_mana = 0x0001_0064 (65_636) and mana = mana_cost - 1 via S2C 0x34 tags 0x14..=0x17.
    let low_mana = (mana_cost - 1).max(0) as u32;
    feed_s2c(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![
                (0x14, 0x0001),
                (0x15, 0x0064),
                (0x16, (low_mana >> 16) as u16),
                (0x17, (low_mana & 0xffff) as u16),
            ],
        }),
    );
    assert_eq!(session.local_mana_values(), Some((low_mana as i32, 65_636)));
    assert_eq!(
        session.check_cast(skill_id, target),
        CastDecision::Rejected(CastRejection::InsufficientMana {
            required: mana_cost,
            available: low_mana as i32,
        })
    );

    // Restore mana above cost via S2C 0x34 tags 0x16/0x17 -> check_cast admits.
    let enough_mana = (mana_cost + 50) as u32;
    feed_s2c(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![
                (0x16, (enough_mana >> 16) as u16),
                (0x17, (enough_mana & 0xffff) as u16),
            ],
        }),
    );
    assert_eq!(
        session.local_mana_values(),
        Some((enough_mana as i32, 65_636))
    );
    assert!(
        matches!(
            session.check_cast(skill_id, target),
            CastDecision::Admitted(_)
        ),
        "expected Admitted once mana >= cost_mana"
    );
}

#[test]
fn auto_mp_triggers_only_when_opted_in_and_below_threshold_respecting_shared_cooldown() {
    let mut session = setup_session(100, 100);

    let hp_key = ItemKey {
        genre: 1,
        detail: 0,
        particular: 1,
    };
    let antidote_key = ItemKey {
        genre: 1,
        detail: 0,
        particular: 27,
    };
    let mp_key = ItemKey {
        genre: 1,
        detail: 0,
        particular: 7,
    };

    // Place HP potion at (0, 0), antidote at (1, 0), and MP potion at (2, 0) linked to QuickBar (0, 1).
    add_bag_item(&mut session, 901, hp_key, 0, 0);
    add_bag_item(&mut session, 902, antidote_key, 1, 0);
    add_bag_item(&mut session, 903, mp_key, 2, 0);
    feed_s2c(
        &mut session,
        &ServerPacket::QuickBarSync(S2cQuickBarSync::new(pack_quickbar_slot(1, 0, 5, 0), 903)),
    );
    let _ = session.drain_outbound_packets();

    // Drop mana to 30 / 100 via S2C 0x34 tags 0x16/0x17.
    feed_s2c(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x16, 0), (0x17, 30)],
        }),
    );
    assert_eq!(session.local_mana_values(), Some((30, 100)));

    // Enabled automation with default mp_threshold_pct == 0 must emit 0 packets.
    session.automation_config_mut().enabled = true;
    session.advance_clock_ms(MIN_POTION_COOLDOWN_MS);
    assert!(session.drain_outbound_packets().is_empty());
    assert!(session.take_automation_outcome().is_empty());

    // Opt in to auto-MP at 50% threshold using QuickBar (0, 1).
    {
        let cfg = session.automation_config_mut();
        cfg.mp_threshold_pct = 50;
        cfg.mp_quickbar_page = 0;
        cfg.mp_quickbar_slot = 1;
    }

    session.advance_clock_ms(MIN_POTION_COOLDOWN_MS);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::UseItem(
            C2sUseItem::new(ROOM_BAG, 2, 0).expect("valid UseItem")
        )]
    );
    assert_eq!(
        session.take_automation_outcome().used_potion_item_id,
        Some(903)
    );

    // Immediate retry before shared MIN_POTION_COOLDOWN_MS elapses is suppressed.
    session.advance_clock_ms(MIN_POTION_COOLDOWN_MS - 1);
    assert!(session.drain_outbound_packets().is_empty());
    assert!(session.take_automation_outcome().is_empty());

    // Once cooldown elapses, auto-MP can fire again.
    session.advance_clock_ms(1);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::UseItem(
            C2sUseItem::new(ROOM_BAG, 2, 0).expect("valid UseItem")
        )]
    );
    assert_eq!(
        session.take_automation_outcome().used_potion_item_id,
        Some(903)
    );

    // HP->MP shared cooldown: when both HP and MP are below threshold, HP fires first and
    // suppresses MP on the same tick and within MIN_POTION_COOLDOWN_MS, then MP fires once elapsed.
    feed_s2c(
        &mut session,
        &ServerPacket::QuickBarSync(S2cQuickBarSync::new(pack_quickbar_slot(0, 0, 5, 0), 901)),
    );
    session.automation_config_mut().hp_threshold_pct = 50;
    feed_s2c(&mut session, &local_player_sync_packet(30, 100, 30, 100));
    let _ = session.drain_outbound_packets();

    session.advance_clock_ms(MIN_POTION_COOLDOWN_MS);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::UseItem(
            C2sUseItem::new(ROOM_BAG, 0, 0).expect("valid UseItem")
        )]
    );
    assert_eq!(
        session.take_automation_outcome().used_potion_item_id,
        Some(901)
    );

    feed_s2c(&mut session, &local_player_sync_packet(100, 100, 30, 100));
    let _ = session.drain_outbound_packets();
    session.advance_clock_ms(MIN_POTION_COOLDOWN_MS - 1);
    assert!(session.drain_outbound_packets().is_empty());
    assert!(session.take_automation_outcome().is_empty());

    session.advance_clock_ms(1);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::UseItem(
            C2sUseItem::new(ROOM_BAG, 2, 0).expect("valid UseItem")
        )]
    );
    assert_eq!(
        session.take_automation_outcome().used_potion_item_id,
        Some(903)
    );
}

#[test]
fn request_pick_obj_enforces_selectable_kinds() {
    let mut session = setup_session(100, 100);
    let rand_sound_data_id = 1005;
    session
        .sim
        .world
        .ground_objects
        .register_data_kind(rand_sound_data_id, 5);

    // Non-selectable MapObj (kind = 0), RandSound (kind = 5), and provisional 0x2d stub (kind = 0).
    feed_s2c(
        &mut session,
        &obj_add_packet(300, MAP_OBJ_DATA_ID, LOCAL_MPS.0 + 40, LOCAL_MPS.1),
    );
    feed_s2c(
        &mut session,
        &obj_add_packet(305, rand_sound_data_id, LOCAL_MPS.0 + 50, LOCAL_MPS.1),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::ObjSyncState(S2cObjSyncState {
            state: 1,
            obj_id: 309,
        }),
    );
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::ObjStateRequest(C2sObjStateRequest {
            obj_id: 309
        })]
    );

    for non_selectable_id in [300, 305, 309] {
        assert!(
            !session.request_pick_obj(non_selectable_id),
            "non-selectable obj {non_selectable_id} must be rejected"
        );
        assert_eq!(session.pending_pickup_obj_id(), None);
        assert!(session.drain_outbound_packets().is_empty());
    }

    // Rejecting a non-selectable object must not cancel an existing pending pickup.
    feed_s2c(
        &mut session,
        &obj_add_packet(399, ITEM_DATA_ID, LOCAL_MPS.0 + 450, LOCAL_MPS.1),
    );
    assert!(session.request_pick_obj(399));
    assert_eq!(session.pending_pickup_obj_id(), Some(399));
    let _ = session.drain_outbound_packets();

    assert!(!session.request_pick_obj(300));
    assert_eq!(session.pending_pickup_obj_id(), Some(399));
    assert!(session.drain_outbound_packets().is_empty());

    // Selectable kinds {1 (Box), 2 (Item), 3 (Money), 7 (Door), 9 (Prop)} must succeed.
    for (idx, kind) in [1u8, 2, 3, 7, 9].into_iter().enumerate() {
        let data_id = 2000 + i32::from(kind);
        let obj_id = 400 + idx as u32;
        session
            .sim
            .world
            .ground_objects
            .register_data_kind(data_id, kind);
        feed_s2c(
            &mut session,
            &obj_add_packet(
                obj_id,
                data_id,
                LOCAL_MPS.0 + 60 + idx as i32 * 5,
                LOCAL_MPS.1,
            ),
        );
        assert!(
            session.request_pick_obj(obj_id),
            "selectable kind {kind} (obj {obj_id}) must succeed"
        );
        assert_eq!(session.pending_pickup_obj_id(), None);
        assert_eq!(
            session.drain_outbound_packets(),
            vec![ClientPacket::Notify(C2sNotifyEnvelope::pick_obj(obj_id))]
        );
    }
}

#[test]
fn unknown_s2c_0x2d_emits_c2s_0x26_0x08_recovery_frame() {
    let mut session = setup_session(100, 100);
    feed_s2c(
        &mut session,
        &ServerPacket::ObjSyncState(S2cObjSyncState {
            state: 1,
            obj_id: 0x0102_0304,
        }),
    );

    let outbound = session.drain_outbound_packets();
    assert_eq!(
        outbound,
        vec![ClientPacket::ObjStateRequest(C2sObjStateRequest {
            obj_id: 0x0102_0304
        })]
    );

    let mut dispatcher = ProtocolDispatcher::new();
    let encoded = dispatcher
        .encode_c2s(&outbound[0])
        .expect("encode C2sObjStateRequest");
    assert_eq!(encoded.as_ref(), &[0x26, 0x08, 0x04, 0x03, 0x02, 0x01]);
}
