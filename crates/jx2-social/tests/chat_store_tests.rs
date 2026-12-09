use jx2_protocol::{
    C2sExtendChat, C2sTongChatSend, ClientPacket, EncodePacket, PacketWriter, S2cChatChannel,
    S2cDynChannelSync, S2cNewTongHandler,
};
use jx2_social::{
    ChatChannelInfo, ChatChannelKind, ChatMessageSource, ChatSendError, ChatSendRequest, ChatStore,
    ChatTabFilter, DEFAULT_MAX_HISTORY, DEFAULT_SEND_INTERVAL_MS, DYN_CHANNEL_COST,
    DYN_CHANNEL_MAX_BYTES, GM_CHANNEL_ID, STANDARD_MAX_BYTES, TONG_CHANNEL_ID, TONG_MAX_BYTES,
    WHISPER_CHANNEL_SENTINEL,
};

fn notify_channel(name: &str, channel_id: u32, cost: u8, flag: u8) -> S2cChatChannel {
    S2cChatChannel::NotifyChannelId {
        channel_name: name.to_string(),
        channel_id,
        cost,
        flag,
    }
}

#[test]
fn channel_registration_classification_and_removal() {
    let mut store = ChatStore::new();

    store.apply_chat_channel(&notify_channel("Tổ", 10, 0, 0));
    store.apply_chat_channel(&notify_channel("Faction#Shaolin", 11, 0, 1));
    store.apply_chat_channel(&notify_channel("Bang hội", TONG_CHANNEL_ID, 0, 0));
    store.apply_chat_channel(&notify_channel("Cận", 12, 0, 0));
    store.apply_chat_channel(&notify_channel("GM", GM_CHANNEL_ID, 0, 0));
    store.apply_chat_channel(&notify_channel("TongUnion#1", 13, 0, 2));
    store.apply_chat_channel(&notify_channel("Thế giới", 14, 1, 0));
    store.apply_dyn_channel(&S2cDynChannelSync::Open {
        channel_id: 7,
        flag: 0x0103,
        channel_name: "Arena".to_string(),
    });

    let view = store.view();
    assert_eq!(
        view.channels,
        vec![
            ChatChannelInfo {
                channel_id: 0,
                kind: ChatChannelKind::Gm,
                name: "GM".to_string(),
                cost: 0,
                flag: 0,
            },
            ChatChannelInfo {
                channel_id: 7,
                kind: ChatChannelKind::Dynamic,
                name: "Arena".to_string(),
                cost: DYN_CHANNEL_COST,
                flag: 0x03,
            },
            ChatChannelInfo {
                channel_id: 10,
                kind: ChatChannelKind::Team,
                name: "Tổ".to_string(),
                cost: 0,
                flag: 0,
            },
            ChatChannelInfo {
                channel_id: 11,
                kind: ChatChannelKind::Faction,
                name: "Faction#Shaolin".to_string(),
                cost: 0,
                flag: 1,
            },
            ChatChannelInfo {
                channel_id: 12,
                kind: ChatChannelKind::Nearby,
                name: "Cận".to_string(),
                cost: 0,
                flag: 0,
            },
            ChatChannelInfo {
                channel_id: 13,
                kind: ChatChannelKind::TongUnion,
                name: "TongUnion#1".to_string(),
                cost: 0,
                flag: 2,
            },
            ChatChannelInfo {
                channel_id: 14,
                kind: ChatChannelKind::World,
                name: "Thế giới".to_string(),
                cost: 1,
                flag: 0,
            },
            ChatChannelInfo {
                channel_id: TONG_CHANNEL_ID,
                kind: ChatChannelKind::Tong,
                name: "Bang hội".to_string(),
                cost: 0,
                flag: 0,
            },
        ]
    );

    // 0x3d sub 3 with channel_id = 0xffff_ffff removes by matching name.
    store.apply_chat_channel(&notify_channel("Thế giới", WHISPER_CHANNEL_SENTINEL, 0, 0));
    assert!(!store.view().channels.iter().any(|c| c.channel_id == 14));

    // 0x67 sub 1 closes dynamic channel and appends a leave notice.
    store.apply_dyn_channel(&S2cDynChannelSync::Close { channel_id: 7 });
    let view = store.view();
    assert!(!view.channels.iter().any(|c| c.channel_id == 7));
    assert_eq!(view.messages.len(), 2);
    assert_eq!(view.messages[0].source, ChatMessageSource::System);
    assert_eq!(view.messages[1].source, ChatMessageSource::System);
    assert!(view.messages[1].text.contains("Arena"));
}

#[test]
fn inbound_delivery_ordering_receipts_and_history_cap() {
    let mut store = ChatStore::new();
    store.set_local_player_name(Some("Hero".to_string()));

    store.apply_chat_channel(&S2cChatChannel::ChannelMessage {
        sender: "PlayerA".to_string(),
        channel_id: 1,
        message: "Hello".to_string(),
    });
    store.apply_chat_channel(&S2cChatChannel::ChannelMessage {
        sender: String::new(),
        channel_id: 1,
        message: "Server notice".to_string(),
    });
    store.apply_chat_channel(&S2cChatChannel::Whisper {
        sender: "PlayerB".to_string(),
        message: "Hi".to_string(),
    });
    store.apply_chat_channel(&S2cChatChannel::ChannelReceipt {
        status: 1,
        channel_id: 1,
        message: "Muted".to_string(),
    });
    store.apply_chat_channel(&S2cChatChannel::WhisperReceipt {
        status: 2,
        target: "PlayerB".to_string(),
        message: "Offline".to_string(),
    });
    store.apply_chat_channel(&S2cChatChannel::WhisperReceipt {
        status: 0,
        target: "PlayerB".to_string(),
        message: "Delivered".to_string(),
    });
    store.apply_chat_channel(&S2cChatChannel::WhisperReceipt {
        status: 9,
        target: "PlayerB".to_string(),
        message: "Other".to_string(),
    });
    store.apply_chat_channel(&S2cChatChannel::OfflineForwardStatus {
        mode: 3,
        target: "PlayerB".to_string(),
    });
    store.apply_dyn_channel(&S2cDynChannelSync::Say {
        channel_id: 7,
        sender: "PlayerA".to_string(),
        message: "Yo".to_string(),
    });
    store.apply_tong_handler(&S2cNewTongHandler::ChatArrival {
        reserved: [0; 4],
        sender: "Leader".to_string(),
        message: "Rally".to_string(),
    });
    store.apply_chat_channel(&S2cChatChannel::UnknownSub {
        sub_cmd: 99,
        payload: vec![1, 2],
    });
    store.apply_dyn_channel(&S2cDynChannelSync::UnknownSub {
        sub_cmd: 2,
        payload: vec![],
    });
    store.apply_tong_handler(&S2cNewTongHandler::UnknownSub {
        sub_cmd: 1,
        payload: vec![],
    });

    let view = store.view();
    assert_eq!(view.messages.len(), 10);
    for pair in view.messages.windows(2) {
        assert!(pair[0].seq < pair[1].seq);
    }

    assert_eq!(
        view.messages[0].source,
        ChatMessageSource::Channel {
            channel_id: 1,
            sender: "PlayerA".to_string(),
            succeeded: true,
        }
    );
    assert_eq!(view.messages[1].source, ChatMessageSource::System);
    assert_eq!(
        view.messages[2].source,
        ChatMessageSource::Whisper {
            source: "PlayerB".to_string(),
            sender: "PlayerB".to_string(),
            status: 0,
        }
    );
    assert_eq!(
        view.messages[3].source,
        ChatMessageSource::Channel {
            channel_id: 1,
            sender: "Hero".to_string(),
            succeeded: false,
        }
    );
    assert_eq!(
        view.messages[4].source,
        ChatMessageSource::Whisper {
            source: "PlayerB".to_string(),
            sender: "Hero".to_string(),
            status: 1,
        }
    );
    assert_eq!(
        view.messages[5].source,
        ChatMessageSource::Whisper {
            source: "PlayerB".to_string(),
            sender: "Hero".to_string(),
            status: 0,
        }
    );
    assert_eq!(
        view.messages[6].source,
        ChatMessageSource::Whisper {
            source: "PlayerB".to_string(),
            sender: "Hero".to_string(),
            status: 2,
        }
    );
    assert_eq!(view.messages[7].source, ChatMessageSource::System);
    assert!(view.messages[7].text.contains("PlayerB"));
    assert!(view.messages[7].text.contains('3'));
    assert_eq!(
        view.messages[8].source,
        ChatMessageSource::Channel {
            channel_id: 7,
            sender: "PlayerA".to_string(),
            succeeded: true,
        }
    );
    assert_eq!(
        view.messages[9].source,
        ChatMessageSource::Channel {
            channel_id: TONG_CHANNEL_ID,
            sender: "Leader".to_string(),
            succeeded: true,
        }
    );

    // Bounded history cap at DEFAULT_MAX_HISTORY drops oldest entries.
    for i in 0..DEFAULT_MAX_HISTORY {
        store.apply_chat_channel(&S2cChatChannel::ChannelMessage {
            sender: "Spammer".to_string(),
            channel_id: 1,
            message: format!("msg-{i}"),
        });
    }
    let capped = store.view().messages;
    assert_eq!(capped.len(), DEFAULT_MAX_HISTORY);
    assert_eq!(capped.first().map(|m| m.text.as_str()), Some("msg-0"));
    assert_eq!(
        capped.last().map(|m| m.text.as_str()),
        Some(format!("msg-{}", DEFAULT_MAX_HISTORY - 1).as_str())
    );
    for pair in capped.windows(2) {
        assert!(pair[0].seq < pair[1].seq);
    }
}

#[test]
fn prepare_send_encodes_all_routes_and_never_mutates_history() {
    let mut store = ChatStore::new();
    store.set_local_player_name(Some("Hero".to_string()));
    store.apply_chat_channel(&notify_channel("Cận", 1, 0, 0));
    store.apply_chat_channel(&notify_channel("Bang hội", TONG_CHANNEL_ID, 0, 0));
    store.apply_dyn_channel(&S2cDynChannelSync::Open {
        channel_id: 7,
        flag: 0,
        channel_name: "Arena".to_string(),
    });
    let initial_msg_count = store.view().messages.len();

    let std_pkt = store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "Hello".to_string(),
            },
            1000,
        )
        .expect("standard channel send must succeed");
    assert_eq!(
        std_pkt,
        ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
            channel_id: 1,
            cost: 0,
            flag: 0,
            message: "Hello".to_string(),
        })
    );

    let tong_pkt = store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: TONG_CHANNEL_ID,
                text: "Hi".to_string(),
            },
            1000,
        )
        .expect("tong channel send must succeed");
    assert_eq!(
        tong_pkt,
        ClientPacket::TongChatSend(C2sTongChatSend {
            sub_channel: 0,
            message: "Hi".to_string(),
        })
    );

    // Dynamic channel accepts > 255 B (up to DYN_CHANNEL_MAX_BYTES = C2sExtendChat::MAX_SIZE - 11).
    let long_dyn_msg = "a".repeat(300);
    let dyn_pkt = store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 7,
                text: long_dyn_msg.clone(),
            },
            1000,
        )
        .expect("dyn channel send must succeed");
    assert_eq!(
        dyn_pkt,
        ClientPacket::ExtendChat(C2sExtendChat::DynChannelSay {
            channel_id: 7,
            message: long_dyn_msg,
        })
    );

    let max_dyn_msg = "a".repeat(DYN_CHANNEL_MAX_BYTES);
    let max_dyn_pkt = store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 7,
                text: max_dyn_msg,
            },
            3000,
        )
        .expect("4085 B dyn channel payload must succeed");
    let mut writer = PacketWriter::new();
    max_dyn_pkt
        .encode(&mut writer)
        .expect("4085 B dyn channel packet must encode cleanly");
    assert_eq!(writer.as_slice().len(), C2sExtendChat::MAX_SIZE);

    let whisper_pkt = store
        .prepare_send(
            &ChatSendRequest::Whisper {
                target: " PlayerB ".to_string(),
                text: "Hi".to_string(),
            },
            1000,
        )
        .expect("whisper send must succeed");
    assert_eq!(
        whisper_pkt,
        ClientPacket::ExtendChat(C2sExtendChat::Whisper {
            target: "PlayerB".to_string(),
            message: "Hi".to_string(),
        })
    );

    // prepare_send must never append fake messages to delivered history.
    assert_eq!(store.view().messages.len(), initial_msg_count);
}

#[test]
fn prepare_send_rejects_invalid_empty_unsubscribed_too_long_self_and_rate_limited() {
    let mut store = ChatStore::new();
    store.set_local_player_name(Some("Hero".to_string()));
    store.apply_chat_channel(&notify_channel("Cận", 1, 0, 0));
    store.apply_chat_channel(&notify_channel("Bang hội", TONG_CHANNEL_ID, 0, 0));
    store.apply_dyn_channel(&S2cDynChannelSync::Open {
        channel_id: 7,
        flag: 0,
        channel_name: "Arena".to_string(),
    });

    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "   \t\n ".to_string(),
            },
            1000,
        ),
        Err(ChatSendError::EmptyMessage)
    );
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Whisper {
                target: "PlayerB".to_string(),
                text: "".to_string(),
            },
            1000,
        ),
        Err(ChatSendError::EmptyMessage)
    );

    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 99,
                text: "Hello".to_string(),
            },
            1000,
        ),
        Err(ChatSendError::ChannelNotSubscribed)
    );
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: WHISPER_CHANNEL_SENTINEL,
                text: "Hello".to_string(),
            },
            1000,
        ),
        Err(ChatSendError::ChannelNotSubscribed)
    );

    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: TONG_CHANNEL_ID,
                text: "a".repeat(TONG_MAX_BYTES + 1),
            },
            1000,
        ),
        Err(ChatSendError::MessageTooLong {
            max_bytes: TONG_MAX_BYTES
        })
    );
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "a".repeat(STANDARD_MAX_BYTES + 1),
            },
            1000,
        ),
        Err(ChatSendError::MessageTooLong {
            max_bytes: STANDARD_MAX_BYTES
        })
    );
    assert_eq!(DYN_CHANNEL_MAX_BYTES, 4085);
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 7,
                text: "a".repeat(DYN_CHANNEL_MAX_BYTES + 1),
            },
            1000,
        ),
        Err(ChatSendError::MessageTooLong {
            max_bytes: DYN_CHANNEL_MAX_BYTES
        })
    );
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Whisper {
                target: "PlayerB".to_string(),
                text: "a".repeat(STANDARD_MAX_BYTES + 1),
            },
            1000,
        ),
        Err(ChatSendError::MessageTooLong {
            max_bytes: STANDARD_MAX_BYTES
        })
    );

    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Whisper {
                target: "  ".to_string(),
                text: "Hi".to_string(),
            },
            1000,
        ),
        Err(ChatSendError::InvalidTarget)
    );
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Whisper {
                target: "x".repeat(32),
                text: "Hi".to_string(),
            },
            1000,
        ),
        Err(ChatSendError::InvalidTarget)
    );
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Whisper {
                target: "hErO".to_string(),
                text: "Hi".to_string(),
            },
            1000,
        ),
        Err(ChatSendError::SelfWhisper)
    );

    // Rate limit per channel & whisper sentinel; failures must not reset cooldown.
    assert_eq!(store.send_interval_ms(), DEFAULT_SEND_INTERVAL_MS);
    assert!(store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "First".to_string(),
            },
            1000,
        )
        .is_ok());
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "Too soon".to_string(),
            },
            1400,
        ),
        Err(ChatSendError::RateLimited {
            retry_after_ms: 2600
        })
    );
    // Different channel is unaffected by channel 1's cooldown.
    assert!(store
        .prepare_send(
            &ChatSendRequest::Whisper {
                target: "PlayerB".to_string(),
                text: "Whisper ok".to_string(),
            },
            1400,
        )
        .is_ok());
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Whisper {
                target: "PlayerB".to_string(),
                text: "Whisper too soon".to_string(),
            },
            1900,
        ),
        Err(ChatSendError::RateLimited {
            retry_after_ms: 500
        })
    );
    // Once interval elapses, send succeeds again.
    assert!(store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "Second".to_string(),
            },
            4000,
        )
        .is_ok());

    store.clear();
    assert!(store.view().channels.is_empty());
    assert!(store.view().messages.is_empty());
    assert_eq!(store.local_player_name(), None);
}

#[test]
fn rate_limit_handles_zero_and_u32_wraparound() {
    let mut store = ChatStore::new();
    store.apply_chat_channel(&notify_channel("Tổ", 1, 0, 0));

    // Sending at now_ms == 0 still enforces cooldown and clears once interval elapses.
    assert!(store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "At zero".to_string(),
            },
            0,
        )
        .is_ok());
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "Still zero".to_string(),
            },
            0,
        ),
        Err(ChatSendError::RateLimited {
            retry_after_ms: DEFAULT_SEND_INTERVAL_MS
        })
    );
    assert!(store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "After zero interval".to_string(),
            },
            DEFAULT_SEND_INTERVAL_MS,
        )
        .is_ok());

    // Wrapping past u32::MAX must not deadlock the channel.
    let near_max = u32::MAX - 100;
    assert!(store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "Near max".to_string(),
            },
            near_max,
        )
        .is_ok());
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "At max".to_string(),
            },
            u32::MAX,
        ),
        Err(ChatSendError::RateLimited {
            retry_after_ms: 900
        })
    );
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "Wrapped but early".to_string(),
            },
            500,
        ),
        Err(ChatSendError::RateLimited {
            retry_after_ms: 399
        })
    );
    assert!(store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "Wrapped past interval".to_string(),
            },
            899,
        )
        .is_ok());
}

#[test]
fn multibyte_utf8_maps_to_one_byte_tcvn3_for_tong_length_limit() {
    let mut store = ChatStore::new();
    store.apply_chat_channel(&notify_channel("Bang hội", TONG_CHANNEL_ID, 0, 0));

    // 'ệ' is 3 UTF-8 bytes but encodes to 1 TCVN3 byte; 64 chars = 192 UTF-8 B / 64 TCVN3 B.
    let exactly_64_tcvn3 = "ệ".repeat(TONG_MAX_BYTES);
    assert!(exactly_64_tcvn3.len() > TONG_MAX_BYTES);
    assert_eq!(
        jx2_data::utf8_to_tcvn3(&exactly_64_tcvn3).len(),
        TONG_MAX_BYTES
    );
    assert!(store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: TONG_CHANNEL_ID,
                text: exactly_64_tcvn3,
            },
            1000,
        )
        .is_ok());

    let over_64_tcvn3 = "ệ".repeat(TONG_MAX_BYTES + 1);
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: TONG_CHANNEL_ID,
                text: over_64_tcvn3,
            },
            2000,
        ),
        Err(ChatSendError::MessageTooLong {
            max_bytes: TONG_MAX_BYTES
        })
    );
}

#[test]
fn sentinel_channel_broadcast_maps_to_gm_channel_or_system_source() {
    let msg = S2cChatChannel::ChannelMessage {
        sender: "Chú ý".into(),
        channel_id: WHISPER_CHANNEL_SENTINEL,
        message: "Số liệu xếp hạng".into(),
    };
    let mut store = ChatStore::new();
    store.apply_chat_channel(&msg);
    let view = store.view();
    assert_eq!(
        (&view.messages[0].source, view.messages[0].text.as_str()),
        (&ChatMessageSource::System, "Chú ý: Số liệu xếp hạng")
    );
    assert!(ChatTabFilter::System.matches(&view.messages[0], &view.channels));
    store.apply_chat_channel(&notify_channel("GM", GM_CHANNEL_ID, 0, 0));
    store.apply_chat_channel(&msg);
    let view = store.view();
    assert_eq!(
        view.messages[1].source,
        ChatMessageSource::Channel {
            channel_id: GM_CHANNEL_ID,
            sender: "Chú ý".into(),
            succeeded: true,
        }
    );
    assert!(ChatTabFilter::System.matches(&view.messages[1], &view.channels));
}
