use super::*;
use jx2_item::{default_profile_rooms, EQUIP_SLOT_COUNT};
use jx2_protocol::{
    EncodePacket, PacketWriter, S2cBookPracticeSync, S2cLifeSkillLearnSync, S2cLifeSkillNotifySync,
    S2cLifeSkillRecipeAdd, S2cLifeSkillRecipeRemove, S2cLifeSkillUpdateSync,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;
use std::path::Path;
use std::sync::Arc;

fn feed_pkt(session: &mut GameSession, pkt: &impl EncodePacket) {
    let mut w = PacketWriter::new();
    pkt.encode(&mut w).expect("encode");
    assert!(session.feed_network_frame(&w.into_bytes_mut()));
}

fn setup_session() -> GameSession {
    let client_path = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let archive = PakArchive::open(data_dir.join(pak_name)).expect("open pak");
        vfs.add_package(archive);
    }
    let vfs = Arc::new(vfs);
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new");
    let mut session = GameSession::new(sim);
    let slots: Vec<EquipmentSlot> = (0..EQUIP_SLOT_COUNT as u8)
        .map(EquipmentSlot::new)
        .collect();
    session
        .configure_items(&vfs, &default_profile_rooms(), &slots)
        .expect("configure_items");
    session
}

#[test]
fn life_skill_sync_learn_exp_remove_and_recipes() {
    let mut session = setup_session();

    feed_pkt(&mut session, &S2cLifeSkillLearnSync::new(0, 3));
    assert_eq!(
        session.life_skills(),
        &[LifeSkillEntry {
            skill_type: 0,
            skill_id: 3,
            level: 1,
            max_level: 0,
            exp: 0,
            flag: 0,
        }]
    );

    feed_pkt(&mut session, &S2cLifeSkillUpdateSync::new(3, 0, 45));
    assert_eq!(session.life_skills()[0].exp, 45);

    feed_pkt(&mut session, &S2cLifeSkillSync::new(0, 3, 4, 80, 120, 1));
    assert_eq!(
        session.life_skills(),
        &[LifeSkillEntry {
            skill_type: 0,
            skill_id: 3,
            level: 4,
            max_level: 80,
            exp: 120,
            flag: 1,
        }]
    );

    feed_pkt(&mut session, &S2cLifeSkillLearnSync::new(0, 3));
    assert_eq!(
        session.life_skills(),
        &[LifeSkillEntry {
            skill_type: 0,
            skill_id: 3,
            level: 5,
            max_level: 80,
            exp: 0,
            flag: 1,
        }]
    );

    feed_pkt(&mut session, &S2cLifeSkillNotifySync::new(2, 99));
    assert_eq!(session.life_skill_store().last_notify(), Some((2, 99)));

    feed_pkt(&mut session, &S2cLifeSkillRecipeAdd::new(101));
    feed_pkt(&mut session, &S2cLifeSkillRecipeAdd::new(101));
    feed_pkt(&mut session, &S2cLifeSkillRecipeAdd::new(202));
    assert_eq!(session.life_skill_recipes(), &[101, 202]);

    feed_pkt(&mut session, &S2cLifeSkillRecipeRemove::new(101));
    assert_eq!(session.life_skill_recipes(), &[202]);

    // max_level == 0 removes the life skill entry
    feed_pkt(&mut session, &S2cLifeSkillSync::new(0, 3, 0, 0, 0, 0));
    assert!(session.life_skills().is_empty());

    session.send_catch_life_skill(C2sCatchLifeSkill::catch(7));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::CatchLifeSkill(C2sCatchLifeSkill::catch(7))]
    );
}

#[test]
fn book_practice_increment_and_add_point_request() {
    let mut session = setup_session();

    let book = S2cItemSync::new(
        7701,
        0,
        0x6b,
        1,
        50,
        4,
        ItemGridCoord::new(ROOM_EQUIP, 0, 11),
    );
    feed_pkt(&mut session, &book);
    feed_pkt(&mut session, &S2cBookPracticeSync::new(7701));

    let eq = session.equipment_view().expect("eq view");
    let placed = eq.equipped(EquipmentSlot::new(11)).expect("book equipped");
    let details = placed.item.details.as_ref().expect("book details");
    assert_eq!(
        u32::from_le_bytes([
            details.fields[0],
            details.fields[1],
            details.fields[2],
            details.fields[3]
        ]),
        51
    );
    assert_eq!(details.fields[4] & 0x7f, 4);

    let pkt = session
        .request_book_add_point(0x0b, 0, 1)
        .expect("book add point");
    assert_eq!(pkt, C2sNotify::book_add_point(0x0b, 0, 1));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt))]
    );
    assert!(session.request_book_add_point(0x09, 0, 1).is_err());
}

#[test]
fn local_player_base_info_reads_world_and_pk_with_chua_fallback() {
    use jx2_protocol::{AntiAddictionState, S2cPlayerNormalSync};

    let mut session = setup_session();
    assert_eq!(session.local_player_base_info(), None);

    let mut sync = S2cPlayerNormalSync {
        player_id: 2001,
        sex: 1,
        figure: 1,
        level: 96,
        camp: 11, // Cái Bang Quyền -> route_to_faction(11) == 4 ("Cái Bang")
        raw_0b: 0,
        aux_0c: 5, // PK value 5
        exp_low: 0,
        exp_high: 0,
        stat_15: 20,
        stat_17: 20,
        stat_19: 20,
        stat_1b: 20,
        stat_1d: 20,
        field_1f: 0,
        life: 1000,
        field_27: 1000,
        mana: 500,
        field_2f: 500,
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
        name: "cbtest".to_string(),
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
    };
    feed_pkt(&mut session, &sync);
    assert_eq!(
        session.local_player_base_info(),
        Some(LocalPlayerBaseInfo {
            name: "cbtest".to_string(),
            school_points: 0,
            cultural: "Không".to_string(),
            reborn: 0,
            level: 96,
            realm_stars: 0,
            military_rank: "Chưa".to_string(),
            merit: 0,
            true_qi: 0,
            school_prestige: 0,
            charm: 0,
            faction: "Cái Bang".to_string(),
            tong_name: "Chưa".to_string(),
            tong_title: "Chưa".to_string(),
            pk_value: 5,
            reputation: 0,
            nickname: String::new(),
            titles: vec![(0x00ff_ffff, "<Hiển thị biệt hiệu>".to_string())],
            active_title_id: 0,
        })
    );

    sync.camp = 14; // Võ Đang Kiếm -> faction "Võ Đang"
    sync.aux_0c = 2;
    sync.tong_name = "Thiên Hạ".to_string();
    sync.tong_title = "Bang Chủ".to_string();
    feed_pkt(&mut session, &sync);
    assert_eq!(
        session.local_player_base_info(),
        Some(LocalPlayerBaseInfo {
            name: "cbtest".to_string(),
            school_points: 0,
            cultural: "Không".to_string(),
            reborn: 0,
            level: 96,
            realm_stars: 0,
            military_rank: "Chưa".to_string(),
            merit: 0,
            true_qi: 0,
            school_prestige: 0,
            charm: 0,
            faction: "Võ Đang".to_string(),
            tong_name: "Thiên Hạ".to_string(),
            tong_title: "Bang Chủ".to_string(),
            pk_value: 2,
            reputation: 0,
            nickname: String::new(),
            titles: vec![(0x00ff_ffff, "<Hiển thị biệt hiệu>".to_string())],
            active_title_id: 0,
        })
    );
}

#[test]
fn master_prentice_sync_gating_and_incremental_updates() {
    use jx2_protocol::MasterPrenticeChild;

    let mut session = setup_session();
    assert!(!session.is_master_prentice_enabled());
    assert!(session.master_prentice_view().is_none());

    // Requesting while unsynced emits C2S 0x57 sub=0x0e once.
    session.request_master_prentice_sync();
    session.request_master_prentice_sync();
    let out = session.drain_outbound_packets();
    assert_eq!(
        out,
        vec![ClientPacket::MasterPrentice(C2sMasterPrentice::query_tree())]
    );

    let mut root = MasterPrenticeNode::new(MasterPrenticeNode::FLAG_ENABLED, true);
    root.set_role_name("SuPhu");
    root.raw_head[0x28..0x2a].copy_from_slice(&95u16.to_le_bytes());
    root.raw_head[0x0c..0x0e].copy_from_slice(&120i16.to_le_bytes());
    root.raw_head[0x16..0x1a].copy_from_slice(&350i32.to_le_bytes());
    root.raw_head[0x08..0x0a].copy_from_slice(&42i16.to_le_bytes());
    root.raw_head[0x0e..0x10].copy_from_slice(&3i16.to_le_bytes());

    let mut child_node = MasterPrenticeNode::new(MasterPrenticeNode::FLAG_ENABLED, false);
    child_node.set_role_name("DoDe");
    child_node.raw_head[0x28..0x2a].copy_from_slice(&68u16.to_le_bytes());
    root.children.push(MasterPrenticeChild {
        name: "DoDe".to_string(),
        node: child_node,
    });

    let full_tree = S2cMasterPrenticeSync::FullTree {
        words: "Ton su trong dao".to_string(),
        root_name: "SuPhu".to_string(),
        root: Box::new(root),
    };
    feed_pkt(&mut session, &full_tree);

    assert!(session.is_master_prentice_enabled());
    let view = session.master_prentice_view().expect("view enabled");
    assert_eq!(view.words, "Ton su trong dao");
    assert_eq!(view.root_name, "SuPhu");
    assert_eq!(view.master_points, 120);
    assert_eq!(view.moral_points, 350);
    assert_eq!(view.task_id, 42);
    assert_eq!(view.task_progress, 3);
    assert_eq!(view.members.len(), 2);
    assert_eq!(view.members[0].name, "SuPhu");
    assert!(view.members[0].is_master);
    assert_eq!(view.members[1].name, "DoDe");
    assert!(!view.members[1].is_master);

    // Incremental sub 0x17 0x08 updates words; 0x09 is a no-op.
    feed_pkt(
        &mut session,
        &S2cMasterPrenticeSync::IncrementalUpdate {
            update_kind: 0x08,
            payload: b"Kho luyen thanh tai\0".to_vec(),
        },
    );
    assert_eq!(
        session.master_prentice_view().unwrap().words,
        "Kho luyen thanh tai"
    );
    feed_pkt(
        &mut session,
        &S2cMasterPrenticeSync::IncrementalUpdate {
            update_kind: 0x09,
            payload: b"DoDe\0".to_vec(),
        },
    );
    assert!(!session.master_prentice_view().unwrap().members[1].online);

    // Incremental sub 0x17 0x00 marks member online and updates stats + role_name;
    // sub 0x17 0x01 updates stats + role_name without touching online;
    // sub 0x17 0x03 marks offline.
    let mut stats_00 = vec![0u8; 0x48];
    stats_00[..4].copy_from_slice(b"DoDe");
    stats_00[0x20..0x29].copy_from_slice(b"DoDeMoi00");
    stats_00[0x40..0x42].copy_from_slice(&72u16.to_le_bytes());
    feed_pkt(
        &mut session,
        &S2cMasterPrenticeSync::IncrementalUpdate {
            update_kind: 0x00,
            payload: stats_00,
        },
    );
    let view = session.master_prentice_view().unwrap();
    assert!(view.members[1].online);
    assert_eq!(view.members[1].level, 72);
    assert_eq!(view.members[1].name, "DoDeMoi00");

    let mut stats_03 = vec![0u8; 0x20];
    stats_03[..4].copy_from_slice(b"DoDe");
    feed_pkt(
        &mut session,
        &S2cMasterPrenticeSync::IncrementalUpdate {
            update_kind: 0x03,
            payload: stats_03,
        },
    );
    assert!(!session.master_prentice_view().unwrap().members[1].online);

    let mut stats_01 = vec![0u8; 0x48];
    stats_01[..4].copy_from_slice(b"DoDe");
    stats_01[0x20..0x29].copy_from_slice(b"DoDeMoi01");
    stats_01[0x40..0x42].copy_from_slice(&75u16.to_le_bytes());
    feed_pkt(
        &mut session,
        &S2cMasterPrenticeSync::IncrementalUpdate {
            update_kind: 0x01,
            payload: stats_01,
        },
    );
    let view = session.master_prentice_view().unwrap();
    assert!(!view.members[1].online);
    assert_eq!(view.members[1].level, 75);
    assert_eq!(view.members[1].name, "DoDeMoi01");

    // Incremental sub 0x17 0x0b removes prentice child when target != local_player.
    let mut grad_child = vec![0u8; 0x40];
    grad_child[..5].copy_from_slice(b"SuPhu");
    grad_child[0x20..0x24].copy_from_slice(b"DoDe");
    feed_pkt(
        &mut session,
        &S2cMasterPrenticeSync::IncrementalUpdate {
            update_kind: 0x0b,
            payload: grad_child,
        },
    );
    assert_eq!(session.master_prentice_view().unwrap().members.len(), 1);

    // clear_master_prentice resets state and allows re-requesting C2S 0x57 sub=0x0e.
    let epoch_before_clear = session.master_prentice_epoch();
    session.clear_master_prentice();
    assert!(!session.has_master_prentice_sync());
    assert!(!session.is_master_prentice_enabled());
    assert!(session.master_prentice_view().is_none());
    assert!(session.master_prentice_epoch() > epoch_before_clear);
    session.request_master_prentice_sync();
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::MasterPrentice(C2sMasterPrentice::query_tree())]
    );

    // Re-sync tree and test sub 0x17 0x0a clears FLAG_ENABLED.
    feed_pkt(&mut session, &full_tree);
    assert!(session.is_master_prentice_enabled());
    feed_pkt(
        &mut session,
        &S2cMasterPrenticeSync::IncrementalUpdate {
            update_kind: 0x0a,
            payload: b"SuPhu\0".to_vec(),
        },
    );
    assert!(!session.is_master_prentice_enabled());
    assert!(session.master_prentice_view().is_none());

    // Incremental sub 0x17 0x0b clears the entire tree if target == local player.
    feed_pkt(&mut session, &full_tree);
    assert!(session.is_master_prentice_enabled());
    let local_sync = jx2_protocol::S2cPlayerNormalSync {
        player_id: 5001,
        sex: 1,
        figure: 1,
        level: 68,
        camp: 11,
        raw_0b: 0,
        aux_0c: 0,
        exp_low: 0,
        exp_high: 0,
        stat_15: 20,
        stat_17: 20,
        stat_19: 20,
        stat_1b: 20,
        stat_1d: 20,
        field_1f: 0,
        life: 1000,
        field_27: 1000,
        mana: 500,
        field_2f: 500,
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
        name: "DoDe".to_string(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: jx2_protocol::AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    };
    feed_pkt(&mut session, &local_sync);
    let mut grad_self = vec![0u8; 0x40];
    grad_self[..5].copy_from_slice(b"SuPhu");
    grad_self[0x20..0x24].copy_from_slice(b"DoDe");
    feed_pkt(
        &mut session,
        &S2cMasterPrenticeSync::IncrementalUpdate {
            update_kind: 0x0b,
            payload: grad_self,
        },
    );
    assert!(!session.is_master_prentice_enabled());
    assert!(session.master_prentice_view().is_none());
}

#[test]
fn equipped_book_missing_raw_details_grants_nothing() {
    let mut session = setup_session();
    let local_sync = jx2_protocol::S2cPlayerNormalSync {
        player_id: 5002,
        sex: 1,
        figure: 1,
        level: 90,
        camp: 11,
        raw_0b: 0,
        aux_0c: 0,
        exp_low: 0,
        exp_high: 0,
        stat_15: 20,
        stat_17: 20,
        stat_19: 20,
        stat_1b: 20,
        stat_1d: 20,
        field_1f: 0,
        life: 1000,
        field_27: 1000,
        mana: 500,
        field_2f: 500,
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
        name: "BookTester".to_string(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: jx2_protocol::AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    };
    feed_pkt(&mut session, &local_sync);

    let book_no_details = ItemInstance::new(
        9901,
        ItemKey {
            genre: 0,
            detail: 0x6b,
            particular: 30051,
        },
        None,
        None,
        None,
    )
    .expect("book instance without details");
    session
        .items
        .as_mut()
        .expect("items")
        .inventory
        .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
            item: book_no_details,
            target: PlacementTarget::Exact(InventoryLocation {
                room: ROOM_EQUIP,
                x: 0,
                y: 0x0b,
            }),
        }])
        .expect("equip book without RawItemDetails");

    assert_eq!(session.effective_skill_level(30235), None);
    assert_eq!(session.effective_skill_level(30236), None);
}

#[test]
fn step_simulated_then_collect_render_frame_uses_post_tick_camera_focus() {
    let mut session = setup_session();
    let local_sync = jx2_protocol::S2cPlayerNormalSync {
        player_id: 5003,
        sex: 1,
        figure: 1,
        level: 40,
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
        map_x: 512,
        map_y: 512,
        state_flags: 0x0001,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: "CamSyncHero".to_string(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: jx2_protocol::AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    };
    feed_pkt(&mut session, &local_sync);
    session
        .reconciler
        .apply_event(jx2_nav::ReconcileEvent::smooth_drift(
            5003,
            (512, 512),
            (552, 488),
        ));

    let now = Instant::now();
    let frame_dt_ms = session.step_simulated(Duration::from_millis(16), now);
    assert!((frame_dt_ms - 16.0).abs() < 1e-3);

    let visual_mps = session
        .visual_entity_mps(5003)
        .expect("visual_entity_mps after step_simulated");
    let post_cam = IsometricCamera::with_focus(
        visual_mps.0.round() as i32,
        visual_mps.1.round() as i32,
        800,
        600,
    );
    let stale_cam = IsometricCamera::with_focus(512, 512, 800, 600);
    assert_ne!(
        (post_cam.focus_x, post_cam.focus_y),
        (stale_cam.focus_x, stale_cam.focus_y)
    );

    let frame = session.collect_render_frame(&post_cam, frame_dt_ms);
    let local_key = session.sim.world.local_player.expect("local player");
    let expected = jx2_world::build_overhead_with_offset(
        &session.sim.world,
        local_key,
        &post_cam,
        &session.sim.palette,
        &session.sim.overhead_options,
        session.reconciler.offset(5003),
    )
    .expect("expected post-tick overhead");
    let actual = frame
        .overlays
        .iter()
        .find(|ov| ov.entity_id == 5003)
        .expect("collected overlay");
    assert_eq!(actual, &expected);
}

#[test]
fn panel_state_predicates_match_open_and_closed_views() {
    let mut session = setup_session();
    assert!(!session.is_in_guild());
    assert!(!session.is_merchant_shop_open());
    assert!(!session.is_equip_shop_open());

    let local_sync = jx2_protocol::S2cPlayerNormalSync {
        player_id: 5004,
        sex: 1,
        figure: 1,
        level: 40,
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
        map_x: 512,
        map_y: 512,
        state_flags: 0x0001,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: "HoaSon".to_string(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: "GuildTester".to_string(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: jx2_protocol::AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    };
    feed_pkt(&mut session, &local_sync);
    assert!(session.is_in_guild());
    assert!(matches!(
        session.guild_view(),
        jx2_social::GuildPanelView::MemberSummary { .. }
    ));

    session.shops.shop.on_open_sale(12, 100);
    assert!(session.is_merchant_shop_open());
    assert!(session.merchant_shop_view().is_open);
    session.close_shop_local();
    assert!(!session.is_merchant_shop_open());
    assert!(!session.merchant_shop_view().is_open);

    session.shops.equip_shop.open(7, "EquipShop".to_string());
    assert!(session.is_equip_shop_open());
    assert!(session.equip_shop_view().is_open);
    session.close_equip_shop_local();
    assert!(!session.is_equip_shop_open());
    assert!(!session.equip_shop_view().is_open);
}
