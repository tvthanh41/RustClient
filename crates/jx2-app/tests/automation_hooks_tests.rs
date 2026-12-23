use std::path::Path;
use std::sync::Arc;

use jx2_app::{
    AutomationConfig, GameSession, TradeStage, MIN_BUFF_COOLDOWN_MS, MIN_PICKUP_COOLDOWN_MS,
    MIN_POTION_COOLDOWN_MS,
};
use jx2_combat::{CastDecision, CastTarget};
use jx2_item::{default_profile_rooms, EquipmentSlot, ItemKey, ROOM_BAG, ROOM_EQUIP};
use jx2_protocol::npc::{
    NpcMinFlags, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcDeathSync, S2cNpcMinSync,
    S2cNpcNormalSync,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNotifyEnvelope, C2sUseItem, ClientPacket, CombatStatusPayload, ItemGridCoord,
    ProtocolDispatcher, S2cCombatStatus, S2cItemRemove, S2cItemSync, S2cObjAddSync,
    S2cObjSyncPayload, S2cQuickBarSync, S2cStallAdvSync, S2cSyncWorld, S2cTradeStartSync,
    ServerPacket,
};
use jx2_render::RegionCoord;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcDoing, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const LOCAL_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;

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

fn local_player_sync_packet(life: u32, max_life: u32) -> ServerPacket {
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
        field_27: 0,
        mana: 100,
        field_2f: 0,
        attr_11_raw: 0,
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

fn setup_session() -> GameSession {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);
    let rooms = default_profile_rooms();
    let slots = vec![EquipmentSlot::new(0), EquipmentSlot::new(2)];
    session
        .configure_items(&vfs, &rooms, &slots)
        .expect("configure_items should succeed");

    feed_s2c(
        &mut session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: ACTIVE_CENTER.region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(&mut session, &local_player_sync_packet(100, 100));
    let _ = session.drain_outbound_packets();
    session
}

fn npc_sync_packet(id: u32, kind: u8, camp: u8, mps: (i32, i32), life_percent: u8) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: mps.0 as u32,
            mps_y: mps.1 as u32,
            life_percent,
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

fn set_local_life_and_stall(session: &mut GameSession, life_percent: u8, stall_state: u8) {
    feed_s2c(
        session,
        &local_player_sync_packet(u32::from(life_percent), 100),
    );
    let flag2 = (stall_state & 1) << 1;
    feed_s2c(
        session,
        &ServerPacket::NpcMinSync(S2cNpcMinSync {
            id: LOCAL_PLAYER_ID,
            life_percent,
            dir: 0,
            flags: NpcMinFlags {
                bit14: false,
                bit15: true,
                value3: 1,
                flag2,
                camp_raw: stall_state,
                bit28: false,
                bit29: false,
                bit30: false,
            },
        }),
    );
}

fn add_bag_item_with_series(
    session: &mut GameSession,
    item_id: u32,
    key: ItemKey,
    x: u8,
    y: u8,
    series: u8,
) {
    let pkt = S2cItemSync::new(
        item_id,
        key.genre,
        key.detail,
        key.particular,
        1,
        series,
        ItemGridCoord::new(ROOM_BAG, x, y),
    );
    feed_s2c(session, &ServerPacket::ItemSync(Box::new(pkt)));
}

fn add_bag_item(session: &mut GameSession, item_id: u32, key: ItemKey, x: u8, y: u8) {
    add_bag_item_with_series(session, item_id, key, x, y, 0);
}

fn pack_quickbar_slot(col: u8, page: u8, entry_type: u8, param: u8) -> u32 {
    u32::from(col & 0x07)
        | (u32::from(page & 0x03) << 3)
        | (u32::from(entry_type & 0x07) << 5)
        | (u32::from(param & 0x3f) << 8)
}

#[test]
fn default_automation_config_is_disabled_and_emits_nothing() {
    let mut session = setup_session();
    assert!(!session.automation_config().enabled);
    assert_eq!(*session.automation_config(), AutomationConfig::default());

    set_local_life_and_stall(&mut session, 20, 0);
    add_bag_item(
        &mut session,
        501,
        ItemKey {
            genre: 1,
            detail: 0,
            particular: 1,
        },
        0,
        0,
    );
    feed_s2c(
        &mut session,
        &npc_sync_packet(0x2001, 4, 2, (LOCAL_MPS.0 + 100, LOCAL_MPS.1), 100),
    );
    let _ = session.drain_outbound_packets();

    session.advance_clock_ms(1_000);
    assert!(session.drain_outbound_packets().is_empty());
    assert_eq!(session.sim.world.selected_entity(), None);
    assert!(session.take_automation_outcome().is_empty());
}

#[test]
fn hp_potion_prefers_quickbar_enforces_500ms_cooldown_and_falls_back_to_bag() {
    let mut session = setup_session();
    set_local_life_and_stall(&mut session, 30, 0);

    let hp_key = ItemKey {
        genre: 1,
        detail: 0,
        particular: 1,
    };
    add_bag_item(&mut session, 501, hp_key, 0, 0);
    add_bag_item(&mut session, 502, hp_key, 1, 0);
    feed_s2c(
        &mut session,
        &ServerPacket::QuickBarSync(S2cQuickBarSync::new(pack_quickbar_slot(0, 0, 5, 0), 502)),
    );
    let _ = session.drain_outbound_packets();

    {
        let cfg = session.automation_config_mut();
        cfg.enabled = true;
        cfg.hp_threshold_pct = 50;
        cfg.hp_quickbar_page = 0;
        cfg.hp_quickbar_slot = 0;
        // Intentionally below MIN_POTION_COOLDOWN_MS to verify clamping.
        cfg.potion_cooldown_ms = 100;
    }

    session.advance_clock_ms(MIN_POTION_COOLDOWN_MS);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::UseItem(
            C2sUseItem::new(ROOM_BAG, 1, 0).expect("valid UseItem")
        )]
    );
    assert_eq!(
        session.take_automation_outcome().used_potion_item_id,
        Some(502)
    );

    // +200 ms is below the 500 ms minimum cooldown -> suppressed.
    session.advance_clock_ms(200);
    assert!(session.drain_outbound_packets().is_empty());
    assert!(session.take_automation_outcome().is_empty());

    // Remove QuickBar item 502 so fallback picks deterministic bag item 501 at (0, 0).
    feed_s2c(
        &mut session,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 502 }),
    );
    session.advance_clock_ms(300);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::UseItem(
            C2sUseItem::new(ROOM_BAG, 0, 0).expect("valid UseItem")
        )]
    );
    assert_eq!(
        session.take_automation_outcome().used_potion_item_id,
        Some(501)
    );
}

#[test]
fn busy_states_suppress_auto_potion() {
    let hp_key = ItemKey {
        genre: 1,
        detail: 0,
        particular: 1,
    };

    // 1. Dead local player suppresses UseItem.
    let mut dead_session = setup_session();
    set_local_life_and_stall(&mut dead_session, 20, 0);
    add_bag_item(&mut dead_session, 601, hp_key, 0, 0);
    feed_s2c(
        &mut dead_session,
        &ServerPacket::NpcDeathSync(S2cNpcDeathSync {
            id: LOCAL_PLAYER_ID,
            param: 0,
        }),
    );
    let local_key = dead_session.sim.world.local_player.expect("local player");
    assert_eq!(
        dead_session.sim.world.get(local_key).expect("local").doing,
        NpcDoing::Death
    );
    dead_session.automation_config_mut().enabled = true;
    dead_session.automation_config_mut().hp_threshold_pct = 50;
    let _ = dead_session.drain_outbound_packets();
    dead_session.advance_clock_ms(500);
    assert!(dead_session.drain_outbound_packets().is_empty());

    // 2. Active stall (stall_state != 0 and seller_stall.is_stalling()) suppresses UseItem.
    let mut stall_session = setup_session();
    add_bag_item(&mut stall_session, 602, hp_key, 0, 0);
    stall_session.stall_open_manage();
    let _ = stall_session.stall_set_banner("Shop");
    feed_s2c(
        &mut stall_session,
        &ServerPacket::StallAdvSync(S2cStallAdvSync::new(LOCAL_PLAYER_ID, "Shop")),
    );
    set_local_life_and_stall(&mut stall_session, 20, 1);
    stall_session.automation_config_mut().enabled = true;
    stall_session.automation_config_mut().hp_threshold_pct = 50;
    let _ = stall_session.drain_outbound_packets();
    stall_session.advance_clock_ms(500);
    assert!(stall_session.drain_outbound_packets().is_empty());

    // 3. Active trade (TradeStage::Active) suppresses UseItem.
    let mut trade_session = setup_session();
    set_local_life_and_stall(&mut trade_session, 20, 0);
    add_bag_item(&mut trade_session, 603, hp_key, 0, 0);
    feed_s2c(
        &mut trade_session,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(40, 0x2002)),
    );
    assert!(matches!(
        trade_session.trade_view().stage,
        TradeStage::Active { .. }
    ));
    trade_session.automation_config_mut().enabled = true;
    trade_session.automation_config_mut().hp_threshold_pct = 50;
    let _ = trade_session.drain_outbound_packets();
    trade_session.advance_clock_ms(500);
    assert!(trade_session.drain_outbound_packets().is_empty());

    // 4. Active bag sort suppresses UseItem.
    let mut sort_session = setup_session();
    set_local_life_and_stall(&mut sort_session, 20, 0);
    // Place an item away from (0, 0) so plan_bag_sort() produces a move.
    add_bag_item(&mut sort_session, 604, hp_key, 2, 2);
    assert!(sort_session.request_bag_sort());
    assert!(sort_session.is_bag_sort_active());
    sort_session.automation_config_mut().enabled = true;
    sort_session.automation_config_mut().hp_threshold_pct = 50;
    let _ = sort_session.drain_outbound_packets();
    sort_session.advance_clock_ms(500);
    assert!(sort_session.drain_outbound_packets().is_empty());
}

#[test]
fn auto_target_hostile_selects_nearest_live_hostile_monster_with_zero_packets() {
    let mut session = setup_session();

    // Closer Dialoger (kind 6) -> ignored.
    feed_s2c(
        &mut session,
        &npc_sync_packet(0x3001, 6, 2, (LOCAL_MPS.0 + 40, LOCAL_MPS.1), 100),
    );
    // Closer dead Monster (kind 4) -> ignored.
    feed_s2c(
        &mut session,
        &npc_sync_packet(0x3002, 4, 2, (LOCAL_MPS.0 + 60, LOCAL_MPS.1), 100),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::NpcDeathSync(S2cNpcDeathSync {
            id: 0x3002,
            param: 0,
        }),
    );
    // Out-of-range Monster (kind 4, dist 600 > radius 500) -> ignored.
    feed_s2c(
        &mut session,
        &npc_sync_packet(0x3003, 4, 2, (LOCAL_MPS.0 + 600, LOCAL_MPS.1), 100),
    );
    // Farther live MonsterLow (kind 3, dist 300) -> valid, not nearest.
    feed_s2c(
        &mut session,
        &npc_sync_packet(0x3004, 3, 2, (LOCAL_MPS.0 + 300, LOCAL_MPS.1), 100),
    );
    // Nearest live MonsterLow (kind 3, dist 120) -> selected.
    feed_s2c(
        &mut session,
        &npc_sync_packet(0x3005, 3, 2, (LOCAL_MPS.0 + 120, LOCAL_MPS.1), 100),
    );
    let _ = session.drain_outbound_packets();

    {
        let cfg = session.automation_config_mut();
        cfg.enabled = true;
        cfg.auto_target_hostile = true;
        cfg.auto_target_radius_mps = 500;
    }

    session.advance_clock_ms(100);
    assert!(session.drain_outbound_packets().is_empty());
    let expected_key = session.sim.world.get_by_dw_id(0x3005).expect("nearest");
    assert_eq!(session.sim.world.selected_entity(), Some(expected_key));
    assert_eq!(
        session.take_automation_outcome().selected_target_dw_id,
        Some(0x3005)
    );
}

#[test]
fn hp_potion_skips_disabled_quickbar_and_earlier_bag_items() {
    let mut session = setup_session();
    set_local_life_and_stall(&mut session, 30, 0);

    let hp_key = ItemKey {
        genre: 1,
        detail: 0,
        particular: 1,
    };
    // Disabled HP potion (series bit 0x80) at earlier bag cell (0, 0) and on QuickBar (0, 0).
    add_bag_item_with_series(&mut session, 701, hp_key, 0, 0, 0x80);
    add_bag_item_with_series(&mut session, 702, hp_key, 1, 0, 0x80);
    add_bag_item_with_series(&mut session, 703, hp_key, 2, 0, 0);
    feed_s2c(
        &mut session,
        &ServerPacket::QuickBarSync(S2cQuickBarSync::new(pack_quickbar_slot(0, 0, 5, 0), 702)),
    );
    let _ = session.drain_outbound_packets();

    {
        let cfg = session.automation_config_mut();
        cfg.enabled = true;
        cfg.hp_threshold_pct = 50;
        cfg.hp_quickbar_page = 0;
        cfg.hp_quickbar_slot = 0;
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
        Some(703)
    );
}

#[test]
fn auto_hp_skips_mp_potion_and_antidote_on_quickbar_and_bag() {
    let mut session = setup_session();
    set_local_life_and_stall(&mut session, 30, 0);

    let mp_key = ItemKey {
        genre: 1,
        detail: 0,
        particular: 7,
    };
    let antidote_key = ItemKey {
        genre: 1,
        detail: 0,
        particular: 27,
    };
    let hp_key = ItemKey {
        genre: 1,
        detail: 0,
        particular: 1,
    };

    // Place MP potion (1, 0, 7) on QuickBar (0, 0) + bag (0, 0) and antidote (1, 0, 27) at bag (1, 0).
    add_bag_item(&mut session, 801, mp_key, 0, 0);
    add_bag_item(&mut session, 802, antidote_key, 1, 0);
    feed_s2c(
        &mut session,
        &ServerPacket::QuickBarSync(S2cQuickBarSync::new(pack_quickbar_slot(0, 0, 5, 0), 801)),
    );
    let _ = session.drain_outbound_packets();

    {
        let cfg = session.automation_config_mut();
        cfg.enabled = true;
        cfg.hp_threshold_pct = 50;
        cfg.hp_quickbar_page = 0;
        cfg.hp_quickbar_slot = 0;
    }

    // Without any life-restoring potion in bag, emits 0 packets.
    session.advance_clock_ms(MIN_POTION_COOLDOWN_MS);
    assert!(session.drain_outbound_packets().is_empty());
    assert!(session.take_automation_outcome().is_empty());

    // Add real HP potion (1, 0, 1) at bag (2, 0); QuickBar MP potion and bag MP/antidote are skipped.
    add_bag_item(&mut session, 803, hp_key, 2, 0);
    let _ = session.drain_outbound_packets();

    session.advance_clock_ms(MIN_POTION_COOLDOWN_MS);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::UseItem(
            C2sUseItem::new(ROOM_BAG, 2, 0).expect("valid UseItem")
        )]
    );
    assert_eq!(
        session.take_automation_outcome().used_potion_item_id,
        Some(803)
    );
}

#[test]
fn request_pick_nearest_obj_fails_closed_with_zero_packets() {
    let mut session = setup_session();
    session.automation_config_mut().enabled = true;
    assert!(!session.request_pick_nearest_obj());
    assert!(session.drain_outbound_packets().is_empty());
}

fn equip_weapon(session: &mut GameSession, item_id: u32) {
    let pkt = S2cItemSync::new(item_id, 0, 0, 1, 1, 0, ItemGridCoord::new(ROOM_EQUIP, 0, 2));
    feed_s2c(session, &ServerPacket::ItemSync(Box::new(pkt)));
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

#[test]
fn auto_buff_casts_when_inactive_respects_status_and_cooldown() {
    let mut session = setup_session();
    equip_weapon(&mut session, 9001);
    session.sim.world.local_skills.apply_learned_level(105, 1);
    session.sim.world.local_skills.apply_learned_level(44, 1);
    let _ = session.drain_outbound_packets();

    // (a) auto_buff_enabled == false blocks casting even when auto_buff_skill_id is set.
    {
        let cfg = session.automation_config_mut();
        cfg.enabled = true;
        cfg.auto_buff_enabled = false;
        cfg.auto_buff_skill_id = 105;
    }
    session.advance_clock_ms(MIN_BUFF_COOLDOWN_MS);
    assert!(session.drain_outbound_packets().is_empty());
    assert!(session.take_automation_outcome().is_empty());

    // (b) Hostile TargetType == 1 skill 44 is blocked by self-buff guard.
    {
        let cfg = session.automation_config_mut();
        cfg.auto_buff_enabled = true;
        cfg.auto_buff_skill_id = 44;
    }
    session.advance_clock_ms(MIN_BUFF_COOLDOWN_MS);
    assert!(session.drain_outbound_packets().is_empty());
    assert!(session.take_automation_outcome().is_empty());

    // (c) Self-buff 105 casts once with cooldown clamped to MIN_BUFF_COOLDOWN_MS.
    {
        let cfg = session.automation_config_mut();
        cfg.auto_buff_skill_id = 105;
        cfg.auto_buff_cooldown_ms = 100;
    }
    session.advance_clock_ms(MIN_BUFF_COOLDOWN_MS);
    let pkts = session.drain_outbound_packets();
    assert_eq!(pkts.len(), 1);
    assert!(matches!(pkts[0], ClientPacket::NpcCommandSync(_)));
    assert_eq!(
        session.take_automation_outcome().cast_buff_skill_id,
        Some(105)
    );

    // (d) Clear attack doing & skill cooldown without advancing session_clock_ms;
    // +500 ms (< MIN_BUFF_COOLDOWN_MS) is still suppressed by the automation cooldown guard.
    session.step_ticks(1_200);
    assert_eq!(
        session.sim.world.cooldowns.remaining_ticks(
            105,
            session.sim.loop_rate,
            &session.sim.world.skill_mutex
        ),
        0
    );
    assert!(matches!(
        session.check_cast(105, CastTarget::Entity(LOCAL_PLAYER_ID)),
        CastDecision::Admitted(_)
    ));
    session.advance_clock_ms(500);
    assert!(session.drain_outbound_packets().is_empty());
    assert!(session.take_automation_outcome().is_empty());

    // (e) Active buff status suppresses casting even after cooldown elapses.
    feed_s2c(
        &mut session,
        &ServerPacket::CombatStatus(S2cCombatStatus {
            status_id: 105,
            active: true,
            duration_ticks: 180,
            payload: CombatStatusPayload::None,
        }),
    );
    session.advance_clock_ms(MIN_BUFF_COOLDOWN_MS);
    assert!(session.drain_outbound_packets().is_empty());
    assert!(session.take_automation_outcome().is_empty());

    // (f) Clearing active buff status allows recasting 105.
    feed_s2c(
        &mut session,
        &ServerPacket::CombatStatus(S2cCombatStatus {
            status_id: 105,
            active: false,
            duration_ticks: 0,
            payload: CombatStatusPayload::None,
        }),
    );
    session.advance_clock_ms(MIN_BUFF_COOLDOWN_MS);
    let pkts = session.drain_outbound_packets();
    assert_eq!(pkts.len(), 1);
    assert!(matches!(pkts[0], ClientPacket::NpcCommandSync(_)));
    assert_eq!(
        session.take_automation_outcome().cast_buff_skill_id,
        Some(105)
    );
}

#[test]
fn auto_pickup_picks_nearest_drop_respects_cooldown_and_filters_non_pickable() {
    let mut session = setup_session();
    session.sim.world.ground_objects.register_data_kind(1001, 2);
    session.sim.world.ground_objects.register_data_kind(1002, 0);

    // Closer non-pickable object -> filtered out.
    feed_s2c(
        &mut session,
        &obj_add_packet(10, 1002, LOCAL_MPS.0 + 10, LOCAL_MPS.1),
    );
    // Out-of-radius pickable object -> filtered out (radius = 400).
    feed_s2c(
        &mut session,
        &obj_add_packet(20, 1001, LOCAL_MPS.0 + 500, LOCAL_MPS.1),
    );
    // Two pickable drops within radius and <= 200 MPS.
    feed_s2c(
        &mut session,
        &obj_add_packet(30, 1001, LOCAL_MPS.0 + 150, LOCAL_MPS.1),
    );
    feed_s2c(
        &mut session,
        &obj_add_packet(40, 1001, LOCAL_MPS.0 + 60, LOCAL_MPS.1),
    );
    let _ = session.drain_outbound_packets();

    // (a) Disabled auto_pickup_enabled emits 0 packets.
    {
        let cfg = session.automation_config_mut();
        cfg.enabled = true;
        cfg.auto_pickup_enabled = false;
    }
    session.advance_clock_ms(MIN_PICKUP_COOLDOWN_MS);
    assert!(session.drain_outbound_packets().is_empty());
    assert!(session.take_automation_outcome().is_empty());

    // (b) Picks nearest pickable drop (40), clamping cooldown to MIN_PICKUP_COOLDOWN_MS.
    {
        let cfg = session.automation_config_mut();
        cfg.auto_pickup_enabled = true;
        cfg.auto_pickup_cooldown_ms = 100;
    }
    session.advance_clock_ms(MIN_PICKUP_COOLDOWN_MS);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::pick_obj(40))]
    );
    assert_eq!(session.take_automation_outcome().picked_obj_id, Some(40));

    // (c) +200 ms (< MIN_PICKUP_COOLDOWN_MS) -> suppressed.
    session.advance_clock_ms(200);
    assert!(session.drain_outbound_packets().is_empty());
    assert!(session.take_automation_outcome().is_empty());

    // (d) +300 ms (total 500 ms) -> picks again.
    session.advance_clock_ms(300);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::pick_obj(40))]
    );
    assert_eq!(session.take_automation_outcome().picked_obj_id, Some(40));

    // (e) Busy guard: pending approach pickup blocks retargeting to a closer drop.
    session.sim.world.ground_objects.clear();
    feed_s2c(
        &mut session,
        &obj_add_packet(50, 1001, LOCAL_MPS.0 + 300, LOCAL_MPS.1),
    );
    session.advance_clock_ms(MIN_PICKUP_COOLDOWN_MS);
    assert_eq!(session.take_automation_outcome().picked_obj_id, Some(50));
    assert_eq!(session.pending_pickup_obj_id(), Some(50));
    let _ = session.drain_outbound_packets();

    feed_s2c(
        &mut session,
        &obj_add_packet(60, 1001, LOCAL_MPS.0, LOCAL_MPS.1),
    );
    session.advance_clock_ms(MIN_PICKUP_COOLDOWN_MS);
    assert!(session.drain_outbound_packets().is_empty());
    assert!(session.take_automation_outcome().is_empty());
    assert_eq!(session.pending_pickup_obj_id(), Some(50));
}

#[test]
fn auto_buff_and_pickup_suppressed_when_dead_stalling_trading_or_sorting() {
    let seed = |session: &mut GameSession| {
        equip_weapon(session, 9001);
        session.sim.world.local_skills.apply_learned_level(105, 1);
        session.sim.world.ground_objects.register_data_kind(1001, 2);
        feed_s2c(session, &obj_add_packet(70, 1001, LOCAL_MPS.0, LOCAL_MPS.1));
        let cfg = session.automation_config_mut();
        cfg.enabled = true;
        cfg.auto_buff_enabled = true;
        cfg.auto_buff_skill_id = 105;
        cfg.auto_pickup_enabled = true;
    };

    // 1. Dead local player.
    let mut dead_session = setup_session();
    seed(&mut dead_session);
    set_local_life_and_stall(&mut dead_session, 20, 0);
    feed_s2c(
        &mut dead_session,
        &ServerPacket::NpcDeathSync(S2cNpcDeathSync {
            id: LOCAL_PLAYER_ID,
            param: 0,
        }),
    );
    let _ = dead_session.drain_outbound_packets();
    dead_session.advance_clock_ms(MIN_BUFF_COOLDOWN_MS);
    assert!(dead_session.drain_outbound_packets().is_empty());
    assert!(dead_session.take_automation_outcome().is_empty());

    // 2. Active stall.
    let mut stall_session = setup_session();
    seed(&mut stall_session);
    stall_session.stall_open_manage();
    let _ = stall_session.stall_set_banner("Shop");
    feed_s2c(
        &mut stall_session,
        &ServerPacket::StallAdvSync(S2cStallAdvSync::new(LOCAL_PLAYER_ID, "Shop")),
    );
    set_local_life_and_stall(&mut stall_session, 20, 1);
    let _ = stall_session.drain_outbound_packets();
    stall_session.advance_clock_ms(MIN_BUFF_COOLDOWN_MS);
    assert!(stall_session.drain_outbound_packets().is_empty());
    assert!(stall_session.take_automation_outcome().is_empty());

    // 3. Active trade.
    let mut trade_session = setup_session();
    seed(&mut trade_session);
    set_local_life_and_stall(&mut trade_session, 20, 0);
    feed_s2c(
        &mut trade_session,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(40, 0x2002)),
    );
    let _ = trade_session.drain_outbound_packets();
    trade_session.advance_clock_ms(MIN_BUFF_COOLDOWN_MS);
    assert!(trade_session.drain_outbound_packets().is_empty());
    assert!(trade_session.take_automation_outcome().is_empty());

    // 4. Active bag sort.
    let mut sort_session = setup_session();
    seed(&mut sort_session);
    set_local_life_and_stall(&mut sort_session, 20, 0);
    add_bag_item(
        &mut sort_session,
        604,
        ItemKey {
            genre: 1,
            detail: 0,
            particular: 1,
        },
        2,
        2,
    );
    assert!(sort_session.request_bag_sort());
    assert!(sort_session.is_bag_sort_active());
    let _ = sort_session.drain_outbound_packets();
    sort_session.advance_clock_ms(MIN_BUFF_COOLDOWN_MS);
    assert!(sort_session.drain_outbound_packets().is_empty());
    assert!(sort_session.take_automation_outcome().is_empty());
}
