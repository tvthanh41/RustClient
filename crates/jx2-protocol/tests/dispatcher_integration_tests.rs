use jx2_protocol::{
    inspect_s2c_frame_len, AntiAddictionState, C2sBoxOperation, C2sNotifyEnvelope,
    C2sNpcCommandSync, C2sNpcImmedCommandSync, C2sNpcRequest, C2sPkCommand, C2sPlayerAddProperty,
    C2sPlayerBuyCmd, C2sPlayerMoveItem, C2sPlayerSelectResult, C2sRepairItem, C2sSellItem,
    C2sSeparateItem, C2sSetQuickBar, C2sTeamCmd, C2sTradeApplyStart, C2sTradeCmd, C2sUseItem,
    ClientPacket, ItemGridCoord, NpcCommandKind, NpcMinFlags, PackedNpcPosition,
    ProtocolDispatcher, ProtocolError, RoleSex, S2cActiveOpaquePacket, S2cBoxOperationSync,
    S2cCustomCampPairSync, S2cIdentifyItemSync, S2cItemCountSync, S2cItemDurabilitySync,
    S2cItemMoveRejected, S2cItemMoved, S2cItemRemove, S2cItemSessionReset, S2cItemSync,
    S2cNpcCommandSync, S2cNpcCustomCampSync, S2cNpcDeathSync, S2cNpcMedSync, S2cNpcMinSync,
    S2cNpcNormalSync, S2cNpcPosMinSync, S2cNpcRemoveSync, S2cNpcSecondarySync,
    S2cNpcSyncWithoutPos, S2cNpcTagValueSync, S2cNpcTongSync, S2cOpenSaleSync, S2cOpenStoreBoxSync,
    S2cPlayerAttr2Sync, S2cPlayerAttrSync, S2cPlayerNormalSync, S2cPlayerPkSync, S2cPlayerShowChat,
    S2cQuickBarSync, S2cSyncWorld, S2cTeamSync, ServerPacket,
};

#[test]
fn test_packet_sizes_on_stack() {
    let s2c_size = std::mem::size_of::<ServerPacket>();
    let c2s_size = std::mem::size_of::<ClientPacket>();

    println!("Size of ServerPacket: {} bytes", s2c_size);
    println!("Size of ClientPacket: {} bytes", c2s_size);

    // AC-2: std::mem::size_of::<ServerPacket>() <= 64 bytes
    assert!(
        s2c_size <= 64,
        "ServerPacket stack size {} exceeds 64 bytes",
        s2c_size
    );
    assert!(
        c2s_size <= 64,
        "ClientPacket stack size {} exceeds 64 bytes",
        c2s_size
    );
}

#[test]
fn test_dispatcher_dispatch_all_s2c_types() {
    let mut dispatcher = ProtocolDispatcher::new();

    // 1. SyncWorld (0x22, 14B)
    let p1 = ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id: 200,
        region_id: 0x000D_000A,
        weather: 1,
        reserved: [1, 2, 3, 4],
    });
    let b1 = dispatcher.encode_s2c(&p1).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b1).unwrap(), p1);

    // 2. PlayerNormalSync (0x23, 273B) — identity header: sex/figure/level are
    // three distinct bytes; no series field exists on the packet.
    let p2 = ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id: 778899,
        sex: u8::from(RoleSex::Male),
        figure: 0,
        level: 99,
        camp: 0x22,
        raw_0b: 0x33,
        aux_0c: 0x44,
        exp_low: 0x30F6_FE79,  // low dword of legacy 987_654_321_012_345
        exp_high: 0x0003_8244, // high dword of legacy 987_654_321_012_345
        stat_15: 45,
        stat_17: 150,
        stat_19: 120,
        stat_1b: 180,
        stat_1d: 200,
        field_1f: 110,
        life: 250,
        field_27: 220,
        mana: 280,
        field_2f: 300,
        attr_11_raw: 210,
        field_33: 42,
        map_x: 1580,
        map_y: 3240,
        state_flags: 101,
        bag_silver: 5_000_000,
        storage_silver: 10_000_000,
        tong_name: "Thiếu Lâm Tự".to_string(),
        tong_title: "Phương Trượng".to_string(),
        tong_field: 99999,
        tong_flag: 1,
        stall_name: "Sạp hàng".to_string(),
        name: "Tiêu Phong".to_string(),
        secondary_name: "Kiều Phong".to_string(),
        feature_flags: 0x55,
        player_word_ee: 0x2021,
        anti_addiction: AntiAddictionState {
            kind: 1,
            value_lo: 1_000_000,
            value_hi: 2_000_000,
        },
        stat_f9: 11,
        stat_fd: 22,
        stat_101: 33,
        stat_105: 44,
        stat_109: 55,
        tong_name_id: 66,
    }));
    let b2 = dispatcher.encode_s2c(&p2).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b2).unwrap(), p2);

    // 3. PlayerAttrSync (0x32, 6B)
    let p3 = ServerPacket::PlayerAttrSync(S2cPlayerAttrSync {
        attr_id: 0x05,
        value: 12500,
    });
    let b3 = dispatcher.encode_s2c(&p3).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b3).unwrap(), p3);

    // 4. PlayerAttr2Sync (0x33, 10B)
    let p4 = ServerPacket::PlayerAttr2Sync(S2cPlayerAttr2Sync {
        sub_type: 1,
        val1: 8500,
        val2: 12500,
    });
    let b4 = dispatcher.encode_s2c(&p4).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b4).unwrap(), p4);

    // 5. NpcCommandSync (0x26, 23B)
    let p5 = ServerPacket::NpcCommandSync(S2cNpcCommandSync {
        npc_id: 2001,
        cmd_kind: NpcCommandKind::MoveTo,
        param_x: 100,
        param_y: 200,
        param_z: 0,
        extra: 0,
        skill_params: None,
    });
    let b5 = dispatcher.encode_s2c(&p5).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b5).unwrap(), p5);

    // 6. NpcNormalSync (0x24, 300+B)
    let normal_npc = S2cNpcNormalSync {
        id: 3001,
        position: PackedNpcPosition {
            mps_x: 150_000,
            mps_y: 250_000,
            life_percent: 100,
            dir: 4,
            flag_bit30: false,
        },
        npc_setting_idx: 0x0050_0010,
        kind: 1,
        series: 3,
        state_flags: 0x1000,
        state_byte: 1,
        camp: 2,
        tong_name: "Thiếu Lâm".to_string(),
        stall_name: "Lò Rèn".to_string(),
        title: "Võ Lâm Cao Thủ".to_string(),
        name: "Luyện Công Sư".to_string(),
        ..S2cNpcNormalSync::default()
    };
    let p6 = ServerPacket::NpcNormalSync(Box::new(normal_npc));
    let b6 = dispatcher.encode_s2c(&p6).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b6).unwrap(), p6);

    // 7. NpcMinSync (0x6d, 9B)
    let p7 = ServerPacket::NpcMinSync(S2cNpcMinSync {
        id: 4001,
        life_percent: 80,
        dir: 24,
        flags: NpcMinFlags {
            bit14: true,
            bit29: true,
            ..NpcMinFlags::default()
        },
    });
    let b7 = dispatcher.encode_s2c(&p7).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b7).unwrap(), p7);

    // 8. NpcMedSync (0x7e, 21B)
    let p8 = ServerPacket::NpcMedSync(S2cNpcMedSync {
        id: 5001,
        mps_x: 0x0011_2233,
        life_percent: 90,
        mps_y: 0x0044_5566,
        dir: 15,
        related_id: 1001,
        word_param: 200,
        byte_param1: 5,
        byte_param2: 1,
    });
    let b8 = dispatcher.encode_s2c(&p8).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b8).unwrap(), p8);

    // 9. NpcSecondarySync (0x27, 23B: +0x01..+0x04 padding, id at +0x05)
    let p9 = ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
        id: 6001,
        cmd_state: 0x0e,
        param1: 12,
        param2: 0,
        param3: 0,
        flag: 1,
    });
    let b9 = dispatcher.encode_s2c(&p9).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b9).unwrap(), p9);

    // 10. NpcSyncWithoutPos (0x40, 25B)
    let p10 = ServerPacket::NpcSyncWithoutPos(S2cNpcSyncWithoutPos {
        id: 7001,
        npc_setting_idx: 500,
        mps_x: 100_000,
        mps_y: 200_000,
        life_percent: 90,
        duration_s: 5,
        state_raw: [0xcc; 8],
    });
    let b10 = dispatcher.encode_s2c(&p10).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b10).unwrap(), p10);

    // 11. ItemCountSync (0x3b, 7B)
    let p11 = ServerPacket::ItemCountSync(S2cItemCountSync::new(1024, 20));
    let b11 = dispatcher.encode_s2c(&p11).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b11).unwrap(), p11);

    // 12. ItemDurabilitySync (0x44, 9B)
    let p12 = ServerPacket::ItemDurabilitySync(S2cItemDurabilitySync::new(1024, 20, 50));
    let b12 = dispatcher.encode_s2c(&p12).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b12).unwrap(), p12);

    // 13. NpcPosMinSync (0x25, 17B) & NpcRemoveSync (0x29, 9B) & NpcDeathSync (0x2a, 9B)
    let p13 = ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
        id: 9001,
        position: PackedNpcPosition {
            mps_x: 120_000,
            mps_y: 240_000,
            life_percent: 75,
            dir: 10,
            flag_bit30: false,
        },
        flags1: 0x0015,
        flags2: 0x0002,
    });
    let b13 = dispatcher.encode_s2c(&p13).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b13).unwrap(), p13);

    let p13b = ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 9001 });
    let b13b = dispatcher.encode_s2c(&p13b).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b13b).unwrap(), p13b);

    let p13c = ServerPacket::NpcDeathSync(S2cNpcDeathSync { id: 9002, param: 1 });
    let b13c = dispatcher.encode_s2c(&p13c).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b13c).unwrap(), p13c);

    // 13d. CustomCampPairSync (0x88, 13B: TASK-11-04-01)
    let p13d = ServerPacket::CustomCampPairSync(S2cCustomCampPairSync {
        key1: 111,
        key2: 222,
        value: -1,
    });
    let b13d = dispatcher.encode_s2c(&p13d).unwrap();
    assert_eq!(b13d.len(), 13);
    assert_eq!(dispatcher.decode_s2c(&b13d).unwrap(), p13d);

    // 13e. NpcCustomCampSync (0x89, 9B: TASK-11-04-01)
    let p13e = ServerPacket::NpcCustomCampSync(S2cNpcCustomCampSync {
        id: 5002,
        custom_camp: 444,
    });
    let b13e = dispatcher.encode_s2c(&p13e).unwrap();
    assert_eq!(b13e.len(), 9);
    assert_eq!(dispatcher.decode_s2c(&b13e).unwrap(), p13e);

    // 14. ItemSync (0x31, 97+B)
    let mut item = S2cItemSync::new(8888, 1, 2, 305, 80, 1, ItemGridCoord::new(1, 0, 0));
    item.custom_tail = vec![0xfd, 0x00, 0x81];
    let p14 = ServerPacket::ItemSync(Box::new(item));
    let b14 = dispatcher.encode_s2c(&p14).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b14).unwrap(), p14);

    // 15. QuickBarSync (0x38, 9B)
    let p15 = ServerPacket::QuickBarSync(S2cQuickBarSync::new(0x8000_2aa9, 8888));
    let b15 = dispatcher.encode_s2c(&p15).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b15).unwrap(), p15);

    // 16. IdentifyItemSync (0x43, 21B)
    let p16 = ServerPacket::IdentifyItemSync(S2cIdentifyItemSync::new(
        10,
        100,
        [1, 2, 3, 4, 5, 6],
        [7, 8, 9, 10, 11, 12],
    ));
    let b16 = dispatcher.encode_s2c(&p16).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b16).unwrap(), p16);

    // 17. PlayerShowChat (0x28)
    let p17 = ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(
        9,
        0xffffffff,
        "Chào mừng bạn đến với Võ Lâm Truyền Kỳ 2!",
    ));
    let b17 = dispatcher.encode_s2c(&p17).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b17).unwrap(), p17);

    // 18. TeamSync (0x39)
    let p18 = ServerPacket::TeamSync(S2cTeamSync::new(3, vec![1, 2, 3, 4]));
    let b18 = dispatcher.encode_s2c(&p18).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b18).unwrap(), p18);

    // 19. NpcTagValueSync (0x34, 9+4*N B)
    let p19 = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id: 4201,
        pairs: vec![(0x50, 0x0500), (0x52, 0x31)],
    });
    let b19 = dispatcher.encode_s2c(&p19).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b19).unwrap(), p19);

    // 20. NpcTongSync (0x65, 78B)
    let p20 = ServerPacket::NpcTongSync(S2cNpcTongSync {
        npc_id: 4202,
        tong_figure: 3,
        tong_name_id: 0x1234_5678,
        tong_flag: 1,
        tong_name: "Thiếu Lâm".to_string(),
        tong_title: "Phương Trượng".to_string(),
    });
    let b20 = dispatcher.encode_s2c(&p20).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b20).unwrap(), p20);

    // 21. PlayerPkSync (0x3a, >= 6B)
    let p21 = ServerPacket::PlayerPkSync(S2cPlayerPkSync::new(3, vec![2, 0x78, 0x56, 0x34, 0x12]));
    let b21 = dispatcher.encode_s2c(&p21).unwrap();
    assert_eq!(dispatcher.decode_s2c(&b21).unwrap(), p21);

    assert_eq!(dispatcher.stats().total_s2c_packets, 50); // 25 encode + 25 decode
    assert_eq!(dispatcher.stats().error_count, 0);
}

#[test]
fn test_dispatcher_item_moved_and_separate_item() {
    let mut dispatcher = ProtocolDispatcher::new();

    // S2C 0x33 subtype 0x0b routes to ItemMoved
    let moved = ServerPacket::ItemMoved(S2cItemMoved::new(9001, ItemGridCoord::new(1, 3, 4)));
    let moved_bytes = dispatcher.encode_s2c(&moved).unwrap();
    assert_eq!(moved_bytes.len(), 10);
    assert_eq!(moved_bytes[0], 0x33);
    assert_eq!(moved_bytes[1], 0x0b);
    assert_eq!(dispatcher.decode_s2c(&moved_bytes).unwrap(), moved);

    // Other S2C 0x33 subtypes remain PlayerAttr2Sync
    let attr2 = ServerPacket::PlayerAttr2Sync(S2cPlayerAttr2Sync {
        sub_type: 0x01,
        val1: 100,
        val2: 200,
    });
    let attr2_bytes = dispatcher.encode_s2c(&attr2).unwrap();
    assert_eq!(dispatcher.decode_s2c(&attr2_bytes).unwrap(), attr2);

    // C2S 0x40 SeparateItem routes through ClientPacket
    let split = ClientPacket::SeparateItem(C2sSeparateItem::new(ItemGridCoord::new(1, 2, 5), 10));
    let split_bytes = dispatcher.encode_c2s(&split).unwrap();
    assert_eq!(split_bytes.len(), 6);
    assert_eq!(split_bytes[0], 0x40);
    assert_eq!(dispatcher.decode_c2s(&split_bytes).unwrap(), split);
}

#[test]
fn test_dispatcher_dispatch_all_c2s_types() {
    let mut dispatcher = ProtocolDispatcher::new();

    // 1. PlayerAddProperty (0x28, 11B)
    let c1 =
        ClientPacket::PlayerAddProperty(C2sPlayerAddProperty::new(10, 20, 30, 40, 50).unwrap());
    let b1 = dispatcher.encode_c2s(&c1).unwrap();
    assert_eq!(dispatcher.decode_c2s(&b1).unwrap(), c1);

    // 2. NpcCommandSync (0x23, 18B, wLength = 17, VA 0x00507956)
    let c2 = ClientPacket::NpcCommandSync(C2sNpcCommandSync::new(
        NpcCommandKind::MoveTo,
        150000,
        250000,
        0,
        0,
        0,
    ));
    let b2 = dispatcher.encode_c2s(&c2).unwrap();
    assert_eq!(b2.len(), 18);
    assert_eq!(dispatcher.decode_c2s(&b2).unwrap(), c2);

    // 3. NpcImmedCommandSync (0x24, 18B)
    let c3 = ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
        npc_id: 1001,
        cmd_kind: NpcCommandKind::Idle,
        param_x: 0,
        param_y: 0,
        param_z: 0,
    });
    let b3 = dispatcher.encode_c2s(&c3).unwrap();
    assert_eq!(dispatcher.decode_c2s(&b3).unwrap(), c3);

    // 4. Pk (0x2b)
    let c4 = ClientPacket::Pk(C2sPkCommand::switch_mode(1, 0));
    let b4 = dispatcher.encode_c2s(&c4).unwrap();
    assert_eq!(dispatcher.decode_c2s(&b4).unwrap(), c4);

    // 5. SetQuickBar (0x29, 9B)
    let c5 = ClientPacket::SetQuickBar(C2sSetQuickBar::new(0, 1, 1, 0, 1024));
    let b5 = dispatcher.encode_c2s(&c5).unwrap();
    assert_eq!(dispatcher.decode_c2s(&b5).unwrap(), c5);

    // 6. PlayerMoveItem (0x25, 7B)
    let c6 = ClientPacket::PlayerMoveItem(C2sPlayerMoveItem::new(
        ItemGridCoord::new(1, 0, 0),
        ItemGridCoord::new(0, 5, 0),
    ));
    let b6 = dispatcher.encode_c2s(&c6).unwrap();
    assert_eq!(dispatcher.decode_c2s(&b6).unwrap(), c6);

    // 7. PlayerBuyCmd (0x27, 7B)
    let c7 = ClientPacket::PlayerBuyCmd(C2sPlayerBuyCmd::new(1, 2, 3, 0, 5).unwrap());
    let b7 = dispatcher.encode_c2s(&c7).unwrap();
    assert_eq!(dispatcher.decode_c2s(&b7).unwrap(), c7);

    // 8. Trade (0x34, 5B)
    let c8 = ClientPacket::Trade(C2sTradeCmd::ApplyStart(C2sTradeApplyStart::new(9999)));
    let b8 = dispatcher.encode_c2s(&c8).unwrap();
    assert_eq!(b8.len(), 5);
    assert_eq!(dispatcher.decode_c2s(&b8).unwrap(), c8);

    // 9. Team (0x2a, 10B)
    let c9 = ClientPacket::Team(C2sTeamCmd::create_team());
    let b9 = dispatcher.encode_c2s(&c9).unwrap();
    assert_eq!(dispatcher.decode_c2s(&b9).unwrap(), c9);

    // 10. PlayerSelectResult (0x65, >=18B)
    let c10 =
        ClientPacket::PlayerSelectResult(C2sPlayerSelectResult::new(1, 100, 200, 300, vec![1, 2]));
    let b10 = dispatcher.encode_c2s(&c10).unwrap();
    assert_eq!(dispatcher.decode_c2s(&b10).unwrap(), c10);

    // 11. Notify (0x26, 6B)
    let c11 = ClientPacket::Notify(C2sNotifyEnvelope::standard(7, 0x12345678));
    let b11 = dispatcher.encode_c2s(&c11).unwrap();
    assert_eq!(dispatcher.decode_c2s(&b11).unwrap(), c11);

    // 12. NpcRequest (0x26 sub-opcode 0, 6B)
    let c12 = ClientPacket::NpcRequest(C2sNpcRequest::new(9001).unwrap());
    let b12 = dispatcher.encode_c2s(&c12).unwrap();
    assert_eq!(dispatcher.decode_c2s(&b12).unwrap(), c12);

    assert_eq!(dispatcher.stats().total_c2s_packets, 24); // 12 encode + 12 decode
    assert_eq!(dispatcher.stats().error_count, 0);
}

#[test]
fn test_dispatcher_unknown_opcodes_handling() {
    let mut dispatcher = ProtocolDispatcher::new();

    // In-range S2C opcode 0x30 (fixed 7 bytes in G_N_S2C_PROTOCOL_SIZE) decodes as typed ActiveOpaque.
    let raw_typed = [0x30u8, 1, 2, 3, 4, 5, 6];
    assert_eq!(
        dispatcher.decode_s2c(&raw_typed).unwrap(),
        ServerPacket::ActiveOpaque(S2cActiveOpaquePacket {
            opcode: 0x30,
            is_variable: false,
            payload: vec![1, 2, 3, 4, 5, 6],
        })
    );
    assert_eq!(dispatcher.stats().unknown_s2c_opcodes, 0);
    assert_eq!(dispatcher.stats().error_count, 0);

    // Empty packet should return error and increment error_count
    assert_eq!(dispatcher.decode_s2c(&[]), Err(ProtocolError::EmptyPacket));
    assert_eq!(dispatcher.stats().error_count, 1);

    // Out-of-table S2C opcode 0xe6 is rejected as UnknownS2cOpcode and increments error_count.
    assert_eq!(
        dispatcher.decode_s2c(&[0xe6; 5]),
        Err(ProtocolError::UnknownS2cOpcode(0xe6))
    );
    assert_eq!(dispatcher.stats().error_count, 2);
}

#[test]
fn test_dispatcher_accepts_missing_c2s_opcode_with_runtime_size() {
    let mut dispatcher = ProtocolDispatcher::new();

    // 0x5d is in G_N_PROTOCOL_SIZE as 1 byte without a C2sOpcode variant: must validate and return RawUnknown.
    let raw = vec![0x5du8];
    match dispatcher.decode_c2s(&raw).unwrap() {
        ClientPacket::RawUnknown { opcode, payload } => {
            assert_eq!(opcode, 0x5d);
            assert!(payload.is_empty());
        }
        other => panic!("Expected RawUnknown packet, got {other:?}"),
    }
    assert_eq!(dispatcher.stats().unknown_c2s_opcodes, 1);
    assert_eq!(dispatcher.stats().error_count, 0);
}

#[test]
fn test_dispatcher_roundtrip_sync_time_and_sync_end() {
    let mut dispatcher = ProtocolDispatcher::new();

    let s2c_sync_time = ServerPacket::SyncTime {
        client_tick: 0x1122_3344,
        server_tick: 0x5566_7788,
    };
    assert_eq!(s2c_sync_time.opcode(), 0x20);
    let s2c_sync_time_bytes = dispatcher.encode_s2c(&s2c_sync_time).unwrap();
    assert_eq!(
        &s2c_sync_time_bytes[..],
        &[0x20, 0x44, 0x33, 0x22, 0x11, 0x88, 0x77, 0x66, 0x55]
    );
    assert_eq!(
        dispatcher.decode_s2c(&s2c_sync_time_bytes).unwrap(),
        s2c_sync_time
    );

    let s2c_sync_end = ServerPacket::SyncEnd;
    assert_eq!(s2c_sync_end.opcode(), 0x21);
    let s2c_sync_end_bytes = dispatcher.encode_s2c(&s2c_sync_end).unwrap();
    assert_eq!(&s2c_sync_end_bytes[..], &[0x21]);
    assert_eq!(
        dispatcher.decode_s2c(&s2c_sync_end_bytes).unwrap(),
        s2c_sync_end
    );

    let c2s_sync_time = ClientPacket::SyncTime {
        client_tick: 0xAABB_CCDD,
    };
    assert_eq!(c2s_sync_time.opcode(), 0x20);
    let c2s_sync_time_bytes = dispatcher.encode_c2s(&c2s_sync_time).unwrap();
    assert_eq!(&c2s_sync_time_bytes[..], &[0x20, 0xDD, 0xCC, 0xBB, 0xAA]);
    assert_eq!(
        dispatcher.decode_c2s(&c2s_sync_time_bytes).unwrap(),
        c2s_sync_time
    );

    let c2s_sync_end = ClientPacket::SyncEnd;
    assert_eq!(c2s_sync_end.opcode(), 0x22);
    let c2s_sync_end_bytes = dispatcher.encode_c2s(&c2s_sync_end).unwrap();
    assert_eq!(&c2s_sync_end_bytes[..], &[0x22]);
    assert_eq!(
        dispatcher.decode_c2s(&c2s_sync_end_bytes).unwrap(),
        c2s_sync_end
    );
}

#[test]
fn test_dispatcher_e2e_integration_with_jx2_net() {
    use jx2_net::{encode_frame, FramerMode, KingsoftCipher, PacketFramer};

    let mut dispatcher = ProtocolDispatcher::new();

    // Khởi tạo KingsoftCipher với session key đối xứng
    let session_key: u32 = 0x87654321;
    let mut client_cipher = KingsoftCipher::new(session_key);
    let mut server_cipher = KingsoftCipher::new(session_key);

    // 1. Server gửi PlayerNormalSync (273B) qua mạng TCP
    let player_sync = ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id: 778899,
        sex: u8::from(RoleSex::Male),
        figure: 0,
        level: 99,
        camp: 0x22,
        raw_0b: 0x33,
        aux_0c: 0x44,
        exp_low: 88_888_888,
        exp_high: 0,
        stat_15: 45,
        stat_17: 150,
        stat_19: 120,
        stat_1b: 180,
        stat_1d: 200,
        field_1f: 110,
        life: 250,
        field_27: 220,
        mana: 280,
        field_2f: 300,
        attr_11_raw: 210,
        field_33: 42,
        map_x: 1580,
        map_y: 3240,
        state_flags: 101,
        bag_silver: 5_000_000,
        storage_silver: 10_000_000,
        tong_name: "Thiếu Lâm Tự".to_string(),
        tong_title: "Phương Trượng".to_string(),
        tong_field: 99999,
        tong_flag: 1,
        stall_name: "Sạp hàng".to_string(),
        name: "Tiêu Phong".to_string(),
        secondary_name: "Kiều Phong".to_string(),
        feature_flags: 0x55,
        player_word_ee: 0x2021,
        anti_addiction: AntiAddictionState {
            kind: 1,
            value_lo: 1_000_000,
            value_hi: 2_000_000,
        },
        stat_f9: 11,
        stat_fd: 22,
        stat_101: 33,
        stat_105: 44,
        stat_109: 55,
        tong_name_id: 66,
    }));
    let s2c_raw = dispatcher.encode_s2c(&player_sync).unwrap();
    assert_eq!(s2c_raw.len(), 273);

    // Mã hóa luồng bằng KingsoftCipher
    let mut encrypted_payload = s2c_raw.to_vec();
    server_cipher.process(&mut encrypted_payload);

    // Đóng khung TCP 2-byte header qua jx2_net::encode_frame
    let framed_packet = encode_frame(FramerMode::Standard, None, &encrypted_payload).unwrap();
    assert_eq!(framed_packet.len(), 275); // 2 bytes header + 273 bytes payload

    // Giả lập TCP Stream phân mảnh thành 3 gói nhỏ qua mạng
    let chunk1 = &framed_packet[..50];
    let chunk2 = &framed_packet[50..180];
    let chunk3 = &framed_packet[180..];

    let mut client_framer = PacketFramer::new(FramerMode::Standard);

    // Client nhận chunk 1: chưa đủ khung
    client_framer.feed(chunk1);
    assert_eq!(client_framer.poll_next().unwrap(), None);

    // Client nhận chunk 2: vẫn chưa đủ khung
    client_framer.feed(chunk2);
    assert_eq!(client_framer.poll_next().unwrap(), None);

    // Client nhận chunk 3: nhận trọn vẹn khung 273 bytes!
    client_framer.feed(chunk3);
    let raw_frame = client_framer
        .poll_next()
        .unwrap()
        .expect("Should extract complete frame");

    assert_eq!(raw_frame.payload.len(), 273);

    // Client giải mã luồng bằng KingsoftCipher
    let mut decrypted_payload = raw_frame.payload.to_vec();
    client_cipher.process(&mut decrypted_payload);

    // Chuyển sang ProtocolDispatcher để phân tích gói tin
    let received_packet = dispatcher.decode_s2c(&decrypted_payload).unwrap();
    assert_eq!(received_packet, player_sync);

    // 2. Client gửi lệnh di chuyển C2sNpcCommandSync (18B, wLength = 17, VA 0x00507956 / 0x00663bd4) ngược lại cho Server
    let move_cmd = ClientPacket::NpcCommandSync(C2sNpcCommandSync::new(
        NpcCommandKind::MoveTo,
        150000,
        250000,
        0,
        0,
        0,
    ));
    let c2s_raw = dispatcher.encode_c2s(&move_cmd).unwrap();
    assert_eq!(c2s_raw.len(), 18);

    // Client mã hóa
    let mut client_enc_payload = c2s_raw.to_vec();
    client_cipher.process(&mut client_enc_payload);

    let client_framed = encode_frame(FramerMode::Standard, None, &client_enc_payload).unwrap();
    assert_eq!(client_framed.len(), 20); // 2 + 18

    // Server framer nhận
    let mut server_framer = PacketFramer::new(FramerMode::Standard);
    server_framer.feed(&client_framed);
    let server_raw_frame = server_framer
        .poll_next()
        .unwrap()
        .expect("Server gets frame");

    // Server giải mã
    let mut server_dec_payload = server_raw_frame.payload.to_vec();
    server_cipher.process(&mut server_dec_payload);

    let server_parsed = dispatcher.decode_c2s(&server_dec_payload).unwrap();
    assert_eq!(server_parsed, move_cmd);
}

#[test]
fn test_dispatcher_custom_camp_roundtrip_and_wrong_length() {
    // TASK-11-04-01: encode -> decode_s2c round-trip with asymmetric values.
    let mut dispatcher = ProtocolDispatcher::new();

    let p88 = ServerPacket::CustomCampPairSync(S2cCustomCampPairSync {
        key1: 111,
        key2: 222,
        value: -1,
    });
    let b88 = dispatcher.encode_s2c(&p88).unwrap();
    assert_eq!(b88.len(), 13);
    assert_eq!(b88[0], 0x88);
    match dispatcher.decode_s2c(&b88).unwrap() {
        ServerPacket::CustomCampPairSync(decoded) => {
            assert_eq!(decoded.key1, 111);
            assert_eq!(decoded.key2, 222);
            assert_eq!(decoded.value, -1);
        }
        other => panic!("Expected CustomCampPairSync, got {other:?}"),
    }

    let p89 = ServerPacket::NpcCustomCampSync(S2cNpcCustomCampSync {
        id: 5002,
        custom_camp: 444,
    });
    let b89 = dispatcher.encode_s2c(&p89).unwrap();
    assert_eq!(b89.len(), 9);
    assert_eq!(b89[0], 0x89);
    match dispatcher.decode_s2c(&b89).unwrap() {
        ServerPacket::NpcCustomCampSync(decoded) => {
            assert_eq!(decoded.id, 5002);
            assert_eq!(decoded.custom_camp, 444);
        }
        other => panic!("Expected NpcCustomCampSync, got {other:?}"),
    }

    // Wrong lengths are rejected and bump error_count.
    let err_before = dispatcher.stats().error_count;
    assert!(dispatcher.decode_s2c(&[0x88u8; 12]).is_err());
    assert!(dispatcher.decode_s2c(&[0x89u8; 10]).is_err());
    assert_eq!(dispatcher.stats().error_count, err_before + 2);
}

#[test]
fn test_dispatcher_npc_tag_value_and_tong_roundtrip_and_malformed() {
    // TASK-11-04-03: round-trip 0x34 and 0x65 and malformed frame rejection.
    let mut dispatcher = ProtocolDispatcher::new();

    // 0x34 with 3 pairs: total length = 9 + 12 = 21.
    let p34 = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id: 9988,
        pairs: vec![(0x50, 0x0500), (0x51, 5), (0x52, 0x31)],
    });
    let b34 = dispatcher.encode_s2c(&p34).unwrap();
    assert_eq!(b34.len(), 21);
    assert_eq!(b34[0], 0x34);
    assert_eq!(
        dispatcher.decode_s2c(&b34).unwrap(),
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 9988,
            pairs: vec![(0x50, 0x0500), (0x51, 5), (0x52, 0x31)],
        })
    );

    // 0-pair 9B frame.
    let p34_empty = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id: 77,
        pairs: vec![],
    });
    let b34_empty = dispatcher.encode_s2c(&p34_empty).unwrap();
    assert_eq!(b34_empty.len(), 9);
    assert_eq!(dispatcher.decode_s2c(&b34_empty).unwrap(), p34_empty);

    // Reject misaligned 11B 0x34 frame (wLength = 10, tail_len = 2 -> LengthMismatch).
    let err_before = dispatcher.stats().error_count;
    let mut misaligned_34 = vec![0u8; 11];
    misaligned_34[0] = 0x34;
    misaligned_34[1..5].copy_from_slice(&10u32.to_le_bytes());
    assert!(matches!(
        dispatcher.decode_s2c(&misaligned_34),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x34,
            expected: 9,
            actual: 11,
        })
    ));
    assert_eq!(dispatcher.stats().error_count, err_before + 1);

    // 0x65 fixed 78B round-trip with non-zero fields and TCVN3 strings.
    let p65 = ServerPacket::NpcTongSync(S2cNpcTongSync {
        npc_id: 12345,
        tong_figure: 7,
        tong_name_id: 0xDEAD_BEEF,
        tong_flag: 2,
        tong_name: "Thiếu Lâm Tự".to_string(),
        tong_title: "Đệ Tử".to_string(),
    });
    let b65 = dispatcher.encode_s2c(&p65).unwrap();
    assert_eq!(b65.len(), 78);
    assert_eq!(b65[0], 0x65);
    match dispatcher.decode_s2c(&b65).unwrap() {
        ServerPacket::NpcTongSync(decoded) => {
            assert_eq!(decoded.npc_id, 12345);
            assert_eq!(decoded.tong_figure, 7);
            assert_eq!(decoded.tong_name_id, 0xDEAD_BEEF);
            assert_eq!(decoded.tong_flag, 2);
            assert_eq!(decoded.tong_name, "Thiếu Lâm Tự");
            assert_eq!(decoded.tong_title, "Đệ Tử");
        }
        other => panic!("Expected NpcTongSync, got {other:?}"),
    }

    // Reject 77B 0x65 frame.
    let err_before = dispatcher.stats().error_count;
    assert!(dispatcher.decode_s2c(&[0x65u8; 77]).is_err());
    assert_eq!(dispatcher.stats().error_count, err_before + 1);
}

#[test]
fn test_dispatcher_player_pk_sync_roundtrip_and_short_frame() {
    // TASK-11-04-04: round-trip 0x3a subtypes 3 and 4, plus 5B short-frame rejection.
    let mut dispatcher = ProtocolDispatcher::new();

    // Subtype 3: mode = 2, id = 0x1234_5678, trailing name bytes.
    let mut sub3_payload = vec![2];
    sub3_payload.extend_from_slice(&0x1234_5678u32.to_le_bytes());
    sub3_payload.extend_from_slice(b"TieuPhong\0");
    let p_sub3 = ServerPacket::PlayerPkSync(S2cPlayerPkSync::new(3, sub3_payload.clone()));
    let raw_sub3 = dispatcher.encode_s2c(&p_sub3).unwrap();
    assert_eq!(raw_sub3.len(), 6 + sub3_payload.len());
    assert_eq!(raw_sub3[0], 0x3a);
    match dispatcher.decode_s2c(&raw_sub3).unwrap() {
        ServerPacket::PlayerPkSync(decoded) => {
            assert_eq!(decoded.sub_cmd, 3);
            assert_eq!(decoded.payload, sub3_payload);
        }
        other => panic!("Expected PlayerPkSync subtype 3, got {other:?}"),
    }

    // Subtype 4: active = 1, id = 99.
    let mut sub4_payload = vec![1];
    sub4_payload.extend_from_slice(&99u32.to_le_bytes());
    let p_sub4 = ServerPacket::PlayerPkSync(S2cPlayerPkSync::new(4, sub4_payload.clone()));
    let raw_sub4 = dispatcher.encode_s2c(&p_sub4).unwrap();
    assert_eq!(raw_sub4.len(), 11);
    assert_eq!(raw_sub4[0], 0x3a);
    match dispatcher.decode_s2c(&raw_sub4).unwrap() {
        ServerPacket::PlayerPkSync(decoded) => {
            assert_eq!(decoded.sub_cmd, 4);
            assert_eq!(decoded.payload, sub4_payload);
        }
        other => panic!("Expected PlayerPkSync subtype 4, got {other:?}"),
    }

    // Reject 5B frame (wLength = 4 -> total_len = 5 < min_size = 6) and bump error_count.
    let err_before = dispatcher.stats().error_count;
    let mut short_3a = vec![0u8; 5];
    short_3a[0] = 0x3a;
    short_3a[1..5].copy_from_slice(&4u32.to_le_bytes());
    assert!(matches!(
        dispatcher.decode_s2c(&short_3a),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x3a,
            expected: 6,
            actual: 5,
        })
    ));
    assert_eq!(dispatcher.stats().error_count, err_before + 1);
}

#[test]
fn item_events_preserve_other_short_sync_subtypes() {
    let mut dispatcher = ProtocolDispatcher::new();

    // 0x32/0x01 -> ItemRemove
    let mut raw_remove = [0u8; 6];
    raw_remove[0] = 0x32;
    raw_remove[1] = 0x01;
    raw_remove[2..6].copy_from_slice(&0x1234_5678u32.to_le_bytes());
    let decoded_remove = dispatcher.decode_s2c(&raw_remove).unwrap();
    assert_eq!(
        decoded_remove,
        ServerPacket::ItemRemove(S2cItemRemove {
            item_id: 0x1234_5678
        })
    );
    assert_eq!(
        dispatcher.encode_s2c(&decoded_remove).unwrap().as_ref(),
        &raw_remove
    );

    // 0x32/0x16 -> ItemMoveRejected
    let mut raw_rejected = [0u8; 6];
    raw_rejected[0] = 0x32;
    raw_rejected[1] = 0x16;
    raw_rejected[2..6].copy_from_slice(&0x0000_0007u32.to_le_bytes());
    let decoded_rejected = dispatcher.decode_s2c(&raw_rejected).unwrap();
    assert_eq!(
        decoded_rejected,
        ServerPacket::ItemMoveRejected(S2cItemMoveRejected { raw_value: 7 })
    );
    assert_eq!(
        dispatcher.encode_s2c(&decoded_rejected).unwrap().as_ref(),
        &raw_rejected
    );

    // 0x32/0x20 -> ItemSessionReset
    let mut raw_reset = [0u8; 6];
    raw_reset[0] = 0x32;
    raw_reset[1] = 0x20;
    raw_reset[2..6].copy_from_slice(&0xdead_beefu32.to_le_bytes());
    let decoded_reset = dispatcher.decode_s2c(&raw_reset).unwrap();
    assert_eq!(
        decoded_reset,
        ServerPacket::ItemSessionReset(S2cItemSessionReset {
            raw_value: 0xdead_beef
        })
    );
    assert_eq!(
        dispatcher.encode_s2c(&decoded_reset).unwrap().as_ref(),
        &raw_reset
    );

    // 0x32/0x03 -> PlayerAttrSync with learned_skill_delta == Some((26, 6))
    let mut raw_skill = [0u8; 6];
    raw_skill[0] = 0x32;
    raw_skill[1] = 0x03;
    raw_skill[2..4].copy_from_slice(&26u16.to_le_bytes());
    raw_skill[4..6].copy_from_slice(&6u16.to_le_bytes());
    match dispatcher.decode_s2c(&raw_skill).unwrap() {
        ServerPacket::PlayerAttrSync(sync) => {
            assert_eq!(sync.learned_skill_delta(), Some((26, 6)));
        }
        other => panic!("expected PlayerAttrSync, got {other:?}"),
    }

    // Truncated 0x32/0x01 frame
    let truncated = [0x32u8, 0x01, 0, 0, 0];
    assert!(matches!(
        dispatcher.decode_s2c(&truncated),
        Err(ProtocolError::UnexpectedEof {
            expected: 6,
            actual: 5
        })
    ));
}

#[test]
fn test_dispatcher_storage_merchant_back_to_back_stream_and_c2s() {
    use jx2_net::{encode_frame, FramerMode, PacketFramer};

    let mut dispatcher = ProtocolDispatcher::new();

    // 1. Back-to-back S2C packets: 0x32/0x00 (6B), 0x32/0x0e (6B), 0x43 (21B), 0x4b (10B)
    let expected = vec![
        ServerPacket::OpenSaleSync(S2cOpenSaleSync::new(12, 100)),
        ServerPacket::OpenStoreBoxSync(S2cOpenStoreBoxSync::new(0x020e)),
        ServerPacket::IdentifyItemSync(S2cIdentifyItemSync::new(
            7788,
            0x0102_0304,
            [1, 2, 3, 4, 5, 6],
            [10, 10, 5, 0, 0, 0],
        )),
        ServerPacket::BoxOperationSync(S2cBoxOperationSync::new(1, 0x020e, 0)),
    ];

    let mut raw_stream = Vec::new();
    let mut tcp_stream = Vec::new();
    for pkt in &expected {
        let encoded = dispatcher.encode_s2c(pkt).unwrap();
        raw_stream.extend_from_slice(&encoded);
        let framed = encode_frame(FramerMode::Standard, None, &encoded).unwrap();
        tcp_stream.extend_from_slice(&framed);
    }
    assert_eq!(raw_stream.len(), 6 + 6 + 21 + 10);

    // Decode contiguous unframed S2C stream using inspect_s2c_frame_len without desync
    let mut cursor = 0;
    let mut decoded_raw = Vec::new();
    while cursor < raw_stream.len() {
        let frame_len = inspect_s2c_frame_len(&raw_stream[cursor..]).unwrap();
        let pkt = dispatcher
            .decode_s2c(&raw_stream[cursor..cursor + frame_len])
            .unwrap();
        decoded_raw.push(pkt);
        cursor += frame_len;
    }
    assert_eq!(cursor, raw_stream.len());
    assert_eq!(decoded_raw, expected);

    // Decode TCP-framed stream via PacketFramer -> ProtocolDispatcher::decode_s2c
    let mut framer = PacketFramer::new(FramerMode::Standard);
    framer.feed(&tcp_stream);
    let mut decoded_tcp = Vec::new();
    while let Some(frame) = framer.poll_next().unwrap() {
        decoded_tcp.push(dispatcher.decode_s2c(&frame.payload).unwrap());
    }
    assert_eq!(decoded_tcp, expected);

    // 2. Roundtrip C2S Storage/Merchant commands through ProtocolDispatcher
    let c2s_packets = vec![
        ClientPacket::PlayerBuyCmd(C2sPlayerBuyCmd::for_bag(3, 50).unwrap()),
        ClientPacket::UseItem(C2sUseItem::new(2, 1, 0).unwrap()),
        ClientPacket::BoxOperation(Box::new(C2sBoxOperation::set_password("abc123").unwrap())),
        ClientPacket::SellItem(C2sSellItem::new(90001)),
        ClientPacket::RepairItem(C2sRepairItem::normal(2, 1, 3).unwrap()),
        ClientPacket::RepairItem(C2sRepairItem::special_mode4(1, 0, 0).unwrap()),
    ];
    for pkt in c2s_packets {
        let encoded = dispatcher.encode_c2s(&pkt).unwrap();
        assert_eq!(dispatcher.decode_c2s(&encoded).unwrap(), pkt);
    }
}

#[test]
fn test_c2s_game_plug_anti_roundtrip_and_validation() {
    let mut dispatcher = ProtocolDispatcher::new();

    for answer_index in 1u8..=8 {
        let pkt = ClientPacket::C2sGamePlugAnti {
            param0: 0x0abc,
            answer_index,
            param2: 0x1234,
        };
        let encoded = dispatcher.encode_c2s(&pkt).unwrap();
        let expected_word = (0x0abcu32 << 20) | (u32::from(answer_index) << 16) | 0x1234;
        let mut expected = vec![0x49, 7, 0, 0];
        expected.extend_from_slice(&expected_word.to_le_bytes());
        assert_eq!(encoded, expected);
        assert_eq!(dispatcher.decode_c2s(&encoded).unwrap(), pkt);
    }

    assert!(dispatcher
        .encode_c2s(&ClientPacket::C2sGamePlugAnti {
            param0: 0,
            answer_index: 0,
            param2: 0,
        })
        .is_err());
    assert!(dispatcher
        .encode_c2s(&ClientPacket::C2sGamePlugAnti {
            param0: 0,
            answer_index: 9,
            param2: 0,
        })
        .is_err());
    assert!(dispatcher
        .encode_c2s(&ClientPacket::C2sGamePlugAnti {
            param0: 0x1000,
            answer_index: 1,
            param2: 0,
        })
        .is_err());

    // Wrong wLength
    let bad_len = [0x49, 6, 0, 0, 0, 0, 1, 0];
    assert!(dispatcher.decode_c2s(&bad_len).is_err());

    // Non-zero align pad
    let bad_pad = [0x49, 7, 0, 1, 0, 0, 1, 0];
    assert!(dispatcher.decode_c2s(&bad_pad).is_err());

    // Out-of-range answer_index (0 and 9)
    let word_0 = 0x0000_0000u32.to_le_bytes();
    let bad_ans_0 = [0x49, 7, 0, 0, word_0[0], word_0[1], word_0[2], word_0[3]];
    assert!(dispatcher.decode_c2s(&bad_ans_0).is_err());

    let word_9 = (9u32 << 16).to_le_bytes();
    let bad_ans_9 = [0x49, 7, 0, 0, word_9[0], word_9[1], word_9[2], word_9[3]];
    assert!(dispatcher.decode_c2s(&bad_ans_9).is_err());
}
