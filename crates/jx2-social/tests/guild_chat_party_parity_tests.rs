use jx2_data::utf8_to_tcvn3;
use jx2_protocol::{
    C2sNewTongHandler, ClientPacket, DecodePacket, EncodePacket, PacketReader, PacketWriter,
    S2cChatChannel, S2cNewTongHandler, S2cTeamSyncEvent, S2cTongBaseInfo, S2cTongMemberEntry,
};
use jx2_social::{
    parse_tong_totem_tsv, validate_guild_action_packets, ChatCostTable, ChatPlayerVitals,
    ChatSendError, ChatSendRequest, ChatSentFilter, ChatStore, GuildActionError,
    GuildActionRequest, GuildMemberMetadata, GuildNoticeKind, GuildStore, GuildTotemView,
    PartyMemberView, PartySocialState, DEFAULT_PARTY_PROMPT_TTL_MS,
    MAX_GUILD_TREASURY_SILVER_COPPER,
};

#[test]
fn guild_totem_view_combines_catalog_and_live_s2c_totem_state() {
    let catalog = parse_tong_totem_tsv(
        b"ID\tName\tShopLevel\tTemplete\tOffsetX\tOffsetY\tScale\tCashCostPerWeek\n\
          4\tOak\t1\tOak\t0\t-220\t90\t350\n\
          7\tPine\t3\tPine\t10\t-80\t90\t2750\n",
    );
    assert_eq!(catalog.len(), 2);
    let mut store = GuildStore::default();
    store.set_totem_catalog(catalog.clone());
    store.apply_telemetry_or_notice(
        &S2cNewTongHandler::Totem {
            totem_id: 4,
            totem_param: 321,
        },
        None,
    );
    store.apply_telemetry_or_notice(
        &S2cNewTongHandler::TotemMaterial {
            materials: [10, 20, 30, 40, 50],
        },
        None,
    );
    assert_eq!(
        store.totem_view(),
        GuildTotemView {
            catalog: catalog.clone(),
            totem_id: Some(4),
            totem_param: Some(321),
            totem_materials: Some([10, 20, 30, 40, 50]),
        }
    );

    store.clear_telemetry();
    assert_eq!(
        store.totem_view(),
        GuildTotemView {
            catalog,
            ..GuildTotemView::default()
        }
    );
}

#[test]
fn guild_action_c2s_0x48_post_rename_wire_lengths_and_noop_rejections() {
    let encode = |action| {
        let mut packets = validate_guild_action_packets(true, action).expect("valid guild action");
        assert_eq!(packets.len(), 1);
        let packet = packets.pop().expect("one guild packet");
        let mut writer = PacketWriter::new();
        packet.encode(&mut writer).expect("encode C2S 0x48");
        (packet, writer)
    };
    let (packet, writer) = encode(GuildActionRequest::AppointMember {
        name_a: "Alice".to_owned(),
        name_b: "Alice".to_owned(),
        old_title: "Member".to_owned(),
        new_title: "Elder".to_owned(),
        duty: 3,
        prev_duty: 5,
        right_mask_a: 0x11,
        right_mask_b: 0x22,
    });
    let C2sNewTongHandler::AppointMember(payload) = packet else {
        panic!("expected AppointMember, got {packet:?}");
    };
    assert_eq!((payload.param3, payload.param4), (0x11, 0x22));
    let bytes = writer.as_slice();
    assert_eq!(bytes.len(), 150);
    assert_eq!(&bytes[0x8e..], &[0x11, 0, 0, 0, 0x22, 0, 0, 0]);

    let (packet, writer) = encode(GuildActionRequest::ModifyMemberTitle {
        member_name: "Alice".to_owned(),
        new_title: "Elder".to_owned(),
        param1: 3,
        param2: 4,
    });
    assert!(matches!(packet, C2sNewTongHandler::ModifyMemberTitle(_)));
    let bytes = writer.as_slice();
    assert_eq!(bytes.len(), 78);
    assert_eq!(&bytes[0x46..], &[3, 0, 0, 0, 4, 0, 0, 0]);

    let entries = vec![(1, 500)];
    let (put, put_wire) = encode(GuildActionRequest::PutResToTong {
        entries: entries.clone(),
    });
    let (get, get_wire) = encode(GuildActionRequest::GetResFromTong {
        entries: entries.clone(),
    });
    assert_eq!(
        put,
        C2sNewTongHandler::PutResToTong {
            entries: entries.clone()
        }
    );
    assert_eq!(
        get,
        C2sNewTongHandler::GetResFromTong {
            entries: entries.clone()
        }
    );
    assert_eq!(&put_wire.as_slice()[5..], &[0x14, 1, 1, 0xf4, 1, 0, 0]);
    assert_eq!(&get_wire.as_slice()[5..], &[0x15, 1, 1, 0xf4, 1, 0, 0]);

    for (action, label) in [
        (GuildActionRequest::DismissTong, "DismissTong"),
        (
            GuildActionRequest::TransResTongToCity {
                entries: entries.clone(),
            },
            "TransResTongToCity",
        ),
        (
            GuildActionRequest::TransResCityToTong { entries },
            "TransResCityToTong",
        ),
    ] {
        assert_eq!(
            validate_guild_action_packets(true, action),
            Err(GuildActionError::Unsupported(label))
        );
    }
}

#[test]
fn guild_totem_tsv_parses_tcvn3_and_fields() {
    let mut tsv = Vec::new();
    tsv.extend_from_slice(
        b"ID\tName\tShopLevel\tTemplete\tOffsetX\tOffsetY\tScale\tCashCostPerWeek\r\n",
    );
    tsv.extend_from_slice(b"1\t");
    tsv.extend_from_slice(&utf8_to_tcvn3("Cự Tượng"));
    tsv.extend_from_slice(b"\t1\t");
    tsv.extend_from_slice(&utf8_to_tcvn3("Dã Mao Tượng"));
    tsv.extend_from_slice(b"\t0\t-220\t90\t350\r\n");
    tsv.extend_from_slice(b"7\t");
    tsv.extend_from_slice(&utf8_to_tcvn3("Phụng Hoàng"));
    tsv.extend_from_slice(b"\t3\t");
    tsv.extend_from_slice(&utf8_to_tcvn3("Phụng Hoàng"));
    tsv.extend_from_slice(b"\t10\t-80\t90\t2750\r\n");

    let entries = parse_tong_totem_tsv(&tsv);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].id, 1);
    assert_eq!(entries[0].name, "Cự Tượng");
    assert_eq!(entries[0].shop_level, 1);
    assert_eq!(entries[0].templete, "Dã Mao Tượng");
    assert_eq!(entries[0].offset_x, 0);
    assert_eq!(entries[0].offset_y, -220);
    assert_eq!(entries[0].scale, 90);
    assert_eq!(entries[0].cash_cost_per_week, 350);
    assert_eq!(entries[1].id, 7);
    assert_eq!(entries[1].name, "Phụng Hoàng");
    assert_eq!(entries[1].cash_cost_per_week, 2750);
}

#[test]
fn guild_store_parses_5_verified_unknown_subs_stores_9_metadata_fields_and_records_unverified_subs()
{
    let mut store = GuildStore::default();
    store.set_totem_catalog(parse_tong_totem_tsv(
        b"ID\tName\tShopLevel\tTemplete\tOffsetX\tOffsetY\tScale\tCashCostPerWeek\n1\tTotemA\t1\tTplA\t0\t0\t100\t500\n",
    ));

    // BaseInfo populates 4 previously unread metadata fields.
    let base = S2cNewTongHandler::BaseInfo(Box::new(S2cTongBaseInfo {
        tong_name: "Dragon".to_owned(),
        duty_title: "Master".to_owned(),
        tong_flag: 1,
        tong_figure: 2,
        raw_metrics: [7, 0x00ff_0011, 25, 4, 0x0000_0033, 5, 100_000, 888],
    }));
    store.apply_telemetry_or_notice(&base, Some("Hero"));
    assert_eq!(store.role_slot_index(), Some(7));
    assert_eq!(store.member_right_flags(), Some(0x00ff_0011));
    assert_eq!(store.duty_rank(), Some(4));
    assert_eq!(store.manage_status_flags(), Some(0x0000_0033));

    // MemberList populates header_meta + per-member side-map metadata (join_time/salary_or_score/last_logout_or_id).
    let header_meta = [1, 2, 3, 4, 5, 6, 7, 8, 9];
    let member_list = S2cNewTongHandler::MemberList {
        rank_kind: 3,
        header_meta,
        members: vec![S2cTongMemberEntry {
            name: "ElderOne".to_owned(),
            title: "Elder".to_owned(),
            sex_or_route: 2,
            online: true,
            level: 85,
            join_time: 123456,
            weekly_liveness: 55,
            contribution: 900,
            salary_or_score: 777,
            reserved: [0; 8],
            last_logout_or_id: 9991,
        }],
    };
    store.apply_telemetry_or_notice(&member_list, Some("Hero"));
    assert_eq!(store.header_meta(3), Some(header_meta));
    assert_eq!(
        store.member_metadata("ElderOne"),
        Some(GuildMemberMetadata {
            join_time: 123456,
            salary_or_score: 777,
            last_logout_or_id: 9991,
        })
    );

    // PostNoticeText populates post_meta.
    let post_meta = [10, 20, 30, 40];
    store.apply_telemetry_or_notice(
        &S2cNewTongHandler::PostNoticeText {
            header: [0; 7],
            has_post: true,
            post_meta,
            text: "Siege tonight".to_owned(),
        },
        None,
    );
    assert_eq!(store.post_meta(), Some(post_meta));

    // RelayListReady records list_kind 10/11.
    store.apply_telemetry_or_notice(
        &S2cNewTongHandler::RelayListReady {
            list_kind: 10,
            list_id: 42,
        },
        None,
    );
    store.apply_telemetry_or_notice(
        &S2cNewTongHandler::RelayListReady {
            list_kind: 11,
            list_id: 99,
        },
        None,
    );
    assert_eq!(store.pending_relay_lists(), &[(10, 42), (11, 99)]);
    assert_eq!(store.take_pending_relay_lists(), vec![(10, 42), (11, 99)]);
    assert!(store.pending_relay_lists().is_empty());

    // 5 typed S2C 0x62 variants (formerly raw-parsed UnknownSubs):
    // 0x0a r2sApproveRegister
    store.apply_telemetry_or_notice(
        &S2cNewTongHandler::ApproveRegister {
            result: 1,
            name: "NewRecru".to_string(),
        },
        None,
    );
    assert_eq!(store.last_approve_register(), Some((1, "NewRecru")));
    assert_eq!(
        store.last_notice().map(|n| n.kind),
        Some(GuildNoticeKind::Ack)
    );

    // 0x0e r2sMasterDemise
    store.apply_telemetry_or_notice(
        &S2cNewTongHandler::MasterDemise {
            name: "Successor".to_string(),
        },
        None,
    );
    assert_eq!(store.last_master_demise(), Some("Successor"));

    // 0x18 r2sRemoveDutyAgent
    store.apply_telemetry_or_notice(&S2cNewTongHandler::RemoveDutyAgent, None);
    assert_eq!(store.duty_agent_removed_count(), 1);

    // 0x30 r2sTotem
    store.apply_telemetry_or_notice(
        &S2cNewTongHandler::Totem {
            totem_id: 4,
            totem_param: 321,
        },
        None,
    );
    assert_eq!(store.totem_id(), Some(4));
    assert_eq!(store.totem_param(), Some(321));

    // 0x36 r2sTotemMaterial
    store.apply_telemetry_or_notice(
        &S2cNewTongHandler::TotemMaterial {
            materials: [10, 20, 30, 40, 50],
        },
        None,
    );
    assert_eq!(store.totem_materials(), Some([10, 20, 30, 40, 50]));

    // BinaryNoOp does not pollute unknown_sub_counts.
    store.apply_telemetry_or_notice(
        &S2cNewTongHandler::BinaryNoOp {
            sub_cmd: 0x04,
            payload: vec![],
        },
        None,
    );
    assert_eq!(store.unknown_sub_counts().get(&0x04), None);
    assert_eq!(store.last_unknown_sub(), None);

    // Unverified sub (e.g. 0x37, outside 0x01..=0x36) is recorded/ignored without fabricating schema.
    store.apply_telemetry_or_notice(
        &S2cNewTongHandler::UnknownSub {
            sub_cmd: 0x37,
            payload: vec![1, 2, 3],
        },
        None,
    );
    assert_eq!(store.unknown_sub_counts().get(&0x37), Some(&1));
    assert_eq!(store.last_unknown_sub(), Some((0x37, 3)));

    // clear_telemetry wipes runtime metadata/totem state while keeping static totem_catalog.
    store.clear_telemetry();
    assert_eq!(store.role_slot_index(), None);
    assert_eq!(store.totem_id(), None);
    assert_eq!(store.totem_materials(), None);
    assert_eq!(store.totem_catalog().len(), 1);
}

#[test]
fn guild_action_validation_builds_verified_c2s_0x48_subs_and_rejects_server_noop_stubs() {
    let verified_cases = vec![
        (
            false,
            GuildActionRequest::CreateTong {
                tong_name: "Dragon".to_owned(),
                faction_or_title: "Master".to_owned(),
                declaration: "Victory".to_owned(),
            },
            0x01u8,
        ),
        (
            false,
            GuildActionRequest::QueryTongInfoList {
                start_index: 0,
                count: 20,
            },
            0x02,
        ),
        (
            false,
            GuildActionRequest::ApplyAddTong {
                target_player_id: 9001,
            },
            0x07,
        ),
        (
            true,
            GuildActionRequest::AgreeAddTong {
                applicant_id: 9002,
                accept: true,
            },
            0x08,
        ),
        (
            true,
            GuildActionRequest::AppointMember {
                name_a: "Alice".to_owned(),
                name_b: "Alice".to_owned(),
                old_title: "Member".to_owned(),
                new_title: "Elder".to_owned(),
                duty: 3,
                prev_duty: 5,
                right_mask_a: 0,
                right_mask_b: 0,
            },
            0x0b,
        ),
        (
            true,
            GuildActionRequest::MasterDemise {
                target_name: "Alice".to_owned(),
                param: 0,
            },
            0x0c,
        ),
        (
            true,
            GuildActionRequest::SetDutyAgent {
                target_name: "Alice".to_owned(),
                duty: 2,
            },
            0x0f,
        ),
        (true, GuildActionRequest::RemoveDutyAgent, 0x10),
        (
            false,
            GuildActionRequest::QueryBaseByHash { tong_hash: 0xdead },
            0x13,
        ),
        (
            true,
            GuildActionRequest::PutResToTong {
                entries: vec![(1, MAX_GUILD_TREASURY_SILVER_COPPER)],
            },
            0x14,
        ),
        (
            true,
            GuildActionRequest::GetResFromTong {
                entries: vec![(1, 50_000)],
            },
            0x15,
        ),
        (
            false,
            GuildActionRequest::QueryCompList { flag: 1, param: 0 },
            0x18,
        ),
        (
            false,
            GuildActionRequest::QueryCityList {
                start_index: 0,
                count: 10,
            },
            0x19,
        ),
        (true, GuildActionRequest::ViewTongInfo { tong_id: 77 }, 0x1a),
        (
            true,
            GuildActionRequest::ModifyMemberTitle {
                member_name: "Alice".to_owned(),
                new_title: "Champion".to_owned(),
                param1: 0,
                param2: 0,
            },
            0x1c,
        ),
        (true, GuildActionRequest::QueryTotemMaterial, 0x1e),
        (
            true,
            GuildActionRequest::TotemButtonClick { btn_id: 3 },
            0x1f,
        ),
    ];

    for (in_guild, req, expected_sub) in verified_cases {
        let pkts = validate_guild_action_packets(in_guild, req).expect("valid guild action");
        assert_eq!(pkts.len(), 1);
        let mut writer = PacketWriter::new();
        pkts[0].encode(&mut writer).expect("encode C2S 0x48");
        let bytes = writer.as_slice();
        assert_eq!(bytes[0], 0x48);
        assert_eq!(bytes[5], expected_sub);
        let mut reader = PacketReader::new(bytes);
        let decoded = C2sNewTongHandler::decode(&mut reader).expect("decode C2S 0x48");
        assert_eq!(decoded, pkts[0]);
    }

    // Bounds & guard checks.
    assert_eq!(
        validate_guild_action_packets(
            true,
            GuildActionRequest::CreateTong {
                tong_name: "Dup".to_owned(),
                faction_or_title: String::new(),
                declaration: String::new(),
            },
        ),
        Err(GuildActionError::AlreadyInGuild)
    );
    assert_eq!(
        validate_guild_action_packets(
            true,
            GuildActionRequest::SetDutyAgent {
                target_name: "Alice".to_owned(),
                duty: 7,
            },
        ),
        Err(GuildActionError::InvalidDuty)
    );
    assert_eq!(
        validate_guild_action_packets(
            true,
            GuildActionRequest::PutResToTong {
                entries: vec![(1, MAX_GUILD_TREASURY_SILVER_COPPER + 1)],
            },
        ),
        Err(GuildActionError::InvalidAmount)
    );
    assert_eq!(
        validate_guild_action_packets(true, GuildActionRequest::TotemButtonClick { btn_id: 8 }),
        Err(GuildActionError::InvalidTarget)
    );

    // Server NO-OP stubs 0x11, 0x16, 0x17 must be rejected with zero C2S emitted.
    assert!(matches!(
        validate_guild_action_packets(true, GuildActionRequest::DismissTong),
        Err(GuildActionError::Unsupported(_))
    ));
    assert!(matches!(
        validate_guild_action_packets(
            true,
            GuildActionRequest::TransResTongToCity {
                entries: vec![(1, 100)]
            },
        ),
        Err(GuildActionError::Unsupported(_))
    ));
    assert!(matches!(
        validate_guild_action_packets(
            true,
            GuildActionRequest::TransResCityToTong {
                entries: vec![(1, 100)]
            },
        ),
        Err(GuildActionError::Unsupported(_))
    ));
}

#[test]
fn gm_prefix_policy_precedes_filtering_and_only_gm_bypasses_the_filter() {
    let mut store = ChatStore::new();
    store.set_sent_filter(ChatSentFilter::parse(b"@+gm\r\n"));
    for (channel_id, name) in [(4, "GM"), (1, "Nearby")] {
        store.apply_chat_channel(&S2cChatChannel::NotifyChannelId {
            channel_name: name.to_owned(),
            channel_id,
            cost: 1,
            flag: 0,
        });
    }
    let channel = |channel_id, text: &str| ChatSendRequest::Channel {
        channel_id,
        text: text.to_owned(),
    };
    assert_eq!(
        store.prepare_send(&channel(4, "hello gm"), 1000),
        Err(ChatSendError::GmPrefixRequired)
    );
    assert_eq!(
        store.prepare_send(&channel(1, "?gm test"), 1000),
        Err(ChatSendError::GmPrefixForbidden)
    );
    assert_eq!(
        store.prepare_send(&channel(1, "hello gm"), 1000),
        Err(ChatSendError::FilteredText)
    );
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Whisper {
                target: "Alice".to_owned(),
                text: "hello gm".to_owned(),
            },
            1000,
        ),
        Err(ChatSendError::FilteredText)
    );
    store.prepare_send(&channel(4, "?gm heal"), 1000).unwrap();
    store
        .prepare_send(&channel(4, "[GM] heal"), 16_000)
        .unwrap();
}

#[test]
fn chat_sent_filter_cost_table_and_ban_channel_enforce_send_policies() {
    let mut filter_bytes = Vec::new();
    filter_bytes.extend_from_slice(b"@+jxjlwg\\.com\r\n");
    filter_bytes.extend_from_slice(b"@+badword\r\n");
    filter_bytes.extend_from_slice(b"=ExactBanned\r\n");
    filter_bytes.extend_from_slice(b"@+");
    filter_bytes.extend_from_slice(&utf8_to_tcvn3("Hoàng Sa"));
    filter_bytes.extend_from_slice(b"\r\n");

    let filter = ChatSentFilter::parse(&filter_bytes);
    assert_eq!(filter.len(), 4);
    assert!(filter.matches("visit JXJLWG.COM now"));
    assert!(filter.matches("some BadWord here"));
    assert!(filter.matches("ExactBanned"));
    assert!(!filter.matches("ExactBanned extra"));
    assert!(filter.matches("nói về Hoàng Sa"));
    assert!(!filter.matches("hello world"));

    let cost_ini = b"\
// comment\n\
[0]\nLevel=0\nMoney=0\nManaPercent=0\nStaminaPercent=0\n\
[1]\nLevel=10\nMoney=50\nManaPercent=50\nStaminaPercent=10\n\
[4]\nLevel=20\nMoney=0\nManaPercent=80\nStaminaPercent=0\n";
    let cost_table = ChatCostTable::parse(cost_ini);
    assert_eq!(cost_table.tier(1).map(|t| t.level), Some(10));
    assert_eq!(cost_table.tier(1).map(|t| t.money), Some(50));
    assert_eq!(cost_table.tier(4).map(|t| t.mana_percent), Some(80));

    let mut store = ChatStore::new();
    store.set_sent_filter(filter);
    store.set_cost_table(cost_table);
    store.apply_chat_channel(&S2cChatChannel::NotifyChannelId {
        channel_name: "Thế giới".to_owned(),
        channel_id: 5,
        cost: 4,
        flag: 0,
    });
    store.apply_chat_channel(&S2cChatChannel::NotifyChannelId {
        channel_name: "Nearby".to_owned(),
        channel_id: 1,
        cost: 1,
        flag: 0,
    });

    // Profanity filter blocks send without triggering rate-limit cooldown.
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "check jxjlwg.com".to_owned(),
            },
            1000,
        ),
        Err(ChatSendError::FilteredText)
    );

    // BanChannel blocks both alias ("World" -> "Thế giới") and Whisper.
    store.ban_channel("World");
    store.ban_channel("Whisper");
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 5,
                text: "clean world msg".to_owned(),
            },
            1000,
        ),
        Err(ChatSendError::ChannelBanned)
    );
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Whisper {
                target: "Alice".to_owned(),
                text: "hi".to_owned(),
            },
            1000,
        ),
        Err(ChatSendError::ChannelBanned)
    );

    // Cost checks enforce Level, Money, ManaPercent, StaminaPercent cleanly.
    store.unban_channel("World");
    assert_eq!(
        store.prepare_send_with_cost(
            &ChatSendRequest::Channel {
                channel_id: 5,
                text: "world msg".to_owned(),
            },
            1000,
            Some(ChatPlayerVitals {
                level: 19,
                money: 0,
                mana_percent: 100,
                stamina_percent: 100,
            }),
        ),
        Err(ChatSendError::InsufficientLevel { required: 20 })
    );
    assert_eq!(
        store.prepare_send_with_cost(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "nearby msg".to_owned(),
            },
            1000,
            Some(ChatPlayerVitals {
                level: 15,
                money: 10,
                mana_percent: 100,
                stamina_percent: 100,
            }),
        ),
        Err(ChatSendError::InsufficientMoney { required: 50 })
    );
    assert_eq!(
        store.prepare_send_with_cost(
            &ChatSendRequest::Channel {
                channel_id: 5,
                text: "world msg".to_owned(),
            },
            1000,
            Some(ChatPlayerVitals {
                level: 25,
                money: 0,
                mana_percent: 40,
                stamina_percent: 100,
            }),
        ),
        Err(ChatSendError::InsufficientMana {
            required_percent: 80
        })
    );
    assert_eq!(
        store.prepare_send_with_cost(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "nearby msg".to_owned(),
            },
            1000,
            Some(ChatPlayerVitals {
                level: 15,
                money: 100,
                mana_percent: 80,
                stamina_percent: 5,
            }),
        ),
        Err(ChatSendError::InsufficientStamina {
            required_percent: 10
        })
    );

    // Valid vitals succeed and emit ClientPacket::ExtendChat.
    let pkt = store
        .prepare_send_with_cost(
            &ChatSendRequest::Channel {
                channel_id: 5,
                text: "world msg".to_owned(),
            },
            1000,
            Some(ChatPlayerVitals {
                level: 25,
                money: 0,
                mana_percent: 80,
                stamina_percent: 0,
            }),
        )
        .expect("send succeeds when vitals meet cost tier");
    assert!(matches!(pkt, ClientPacket::ExtendChat(_)));
}

#[test]
fn party_social_state_expires_stale_prompts_and_caches_sub13_member_attr_sync() {
    let mut state = PartySocialState::default();

    state.on_team_sync_event_at(
        &S2cTeamSyncEvent::InviteReceived {
            inviter_dw_id: 101,
            inviter_name: "InviterA".to_owned(),
        },
        999,
        10_000,
    );
    state.on_team_sync_event_at(
        &S2cTeamSyncEvent::ApplyReceived {
            applicant_dw_id: 202,
            applicant_name: "ApplicantB".to_owned(),
        },
        999,
        20_000,
    );

    assert_eq!(state.pending_invites().len(), 1);
    assert_eq!(state.pending_applies().len(), 1);

    // Before TTL expires, prompts remain.
    assert_eq!(
        state.expire_stale_prompts(10_000 + DEFAULT_PARTY_PROMPT_TTL_MS - 1),
        0
    );
    assert_eq!(state.pending_invites().len(), 1);
    assert_eq!(state.pending_applies().len(), 1);

    // At TTL for invite (10_000 + 60_000 = 70_000), invite expires while apply (received at 20_000) stays.
    assert_eq!(
        state.expire_stale_prompts(10_000 + DEFAULT_PARTY_PROMPT_TTL_MS),
        1
    );
    assert!(state.pending_invites().is_empty());
    assert_eq!(state.pending_applies().len(), 1);

    // At 80_000, apply expires too.
    assert_eq!(
        state.expire_stale_prompts(20_000 + DEFAULT_PARTY_PROMPT_TTL_MS),
        1
    );
    assert!(state.pending_applies().is_empty());

    // S2C 0x39 sub 13 (MemberAttrSync) caches online/name/camp/attr/route overrides.
    state.on_team_sync_event_at(
        &S2cTeamSyncEvent::MemberAttrSync {
            member_dw_id: 555,
            online: false,
            camp: 2,
            attr: 4,
            route: 14,
            name: "RenamedMate".to_owned(),
        },
        999,
        85_000,
    );
    let ov = state
        .member_attr_override(555)
        .expect("sub 13 override cached");
    assert!(!ov.online);
    assert_eq!(ov.name, "RenamedMate");
    assert_eq!(ov.route, 14);

    let mut projected = vec![PartyMemberView {
        slot: 1,
        dw_id: 555,
        name: "OldMate".to_owned(),
        is_leader: false,
        online: true,
        camp: 0,
        attr: 0,
        route: 0,
        blood_step: 15,
        mana_step: 15,
        level: Some(70),
        map_id: 100,
        pos_x: 1,
        pos_y: 2,
    }];
    state.apply_member_attr_overrides(&mut projected);
    assert!(!projected[0].online);
    assert_eq!(projected[0].name, "RenamedMate");
    assert_eq!(projected[0].camp, 2);
    assert_eq!(projected[0].attr, 4);
    assert_eq!(projected[0].route, 14);

    // AddMember removes stale override for the added member; FullSnapshot & CreateTeam clear all overrides.
    state.on_team_sync_event(
        &S2cTeamSyncEvent::AddMember {
            member_dw_id: 555,
            online: true,
            camp: 1,
            attr: 0,
            route: 2,
            name: "Rejoined".to_owned(),
        },
        999,
    );
    assert!(state.member_attr_override(555).is_none());

    state.on_team_sync_event(
        &S2cTeamSyncEvent::MemberAttrSync {
            member_dw_id: 777,
            online: true,
            camp: 1,
            attr: 1,
            route: 5,
            name: "Other".to_owned(),
        },
        999,
    );
    assert!(state.member_attr_override(777).is_some());
    state.on_team_sync_event(
        &S2cTeamSyncEvent::FullSnapshot {
            leader_id: 999,
            loot_mode: 0,
            members: Vec::new(),
        },
        999,
    );
    assert!(state.member_attr_override(777).is_none());

    state.on_team_sync_event(
        &S2cTeamSyncEvent::MemberAttrSync {
            member_dw_id: 888,
            online: true,
            camp: 1,
            attr: 1,
            route: 6,
            name: "Stale".to_owned(),
        },
        999,
    );
    assert!(state.member_attr_override(888).is_some());
    state.on_team_sync_event(&S2cTeamSyncEvent::CreateTeam, 999);
    assert!(state.member_attr_override(888).is_none());
}
