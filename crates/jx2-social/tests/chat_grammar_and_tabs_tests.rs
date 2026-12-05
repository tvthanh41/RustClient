use jx2_protocol::{S2cChatChannel, S2cDynChannelSync};
use jx2_social::{
    format_item_link, parse_chat_input, parse_chat_rich_spans, ChatChannelInfo, ChatChannelKind,
    ChatMessageSource, ChatRichSpan, ChatSendError, ChatSendRequest, ChatStore, ChatTabFilter,
    DeliveredChatMessage, GM_CHANNEL_ID, TONG_CHANNEL_ID,
};

fn notify_channel(name: &str, channel_id: u32, cost: u8, flag: u8) -> S2cChatChannel {
    S2cChatChannel::NotifyChannelId {
        channel_name: name.to_string(),
        channel_id,
        cost,
        flag,
    }
}

fn sample_channels() -> Vec<ChatChannelInfo> {
    let mut store = ChatStore::new();
    store.apply_chat_channel(&notify_channel("Gần", 1, 0, 0));
    store.apply_chat_channel(&notify_channel("Tổ", 2, 0, 0));
    store.apply_chat_channel(&notify_channel("Thế giới", 3, 1, 0));
    store.apply_chat_channel(&notify_channel("Faction#Shaolin", 4, 0, 0));
    store.apply_chat_channel(&notify_channel("GM", GM_CHANNEL_ID, 0, 0));
    store.apply_chat_channel(&notify_channel("Thành", 5, 0, 0));
    store.apply_chat_channel(&notify_channel("Bang hội", TONG_CHANNEL_ID, 0, 0));
    store.apply_chat_channel(&notify_channel("TongUnion#1", 6, 0, 0));
    store.apply_dyn_channel(&S2cDynChannelSync::Open {
        channel_id: 7,
        flag: 0,
        channel_name: "Arena".to_string(),
    });
    store.view().channels
}

#[test]
fn parse_chat_input_handles_whisper_aliases_shortcuts_and_active_fallback() {
    let channels = sample_channels();

    assert_eq!(
        parse_chat_input("/Target hello world", &channels, Some(1)),
        Ok(ChatSendRequest::Whisper {
            target: "Target".to_string(),
            text: "hello world".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("/", &channels, Some(1)),
        Err(ChatSendError::InvalidTarget)
    );
    assert_eq!(
        parse_chat_input("/ hi", &channels, Some(1)),
        Err(ChatSendError::InvalidTarget)
    );
    assert_eq!(
        parse_chat_input(&format!("/{} hi", "x".repeat(32)), &channels, Some(1)),
        Err(ChatSendError::InvalidTarget)
    );
    assert_eq!(
        parse_chat_input("/Target", &channels, Some(1)),
        Err(ChatSendError::EmptyMessage)
    );
    assert_eq!(
        parse_chat_input("/Target   ", &channels, Some(1)),
        Err(ChatSendError::EmptyMessage)
    );

    assert_eq!(
        parse_chat_input("&SJ hello", &channels, Some(1)),
        Ok(ChatSendRequest::Channel {
            channel_id: 3,
            text: "hello".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("&Đội hi", &channels, Some(1)),
        Ok(ChatSendRequest::Channel {
            channel_id: 2,
            text: "hi".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("&cận hi", &channels, Some(3)),
        Ok(ChatSendRequest::Channel {
            channel_id: 1,
            text: "hi".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("&Phái hi", &channels, Some(1)),
        Ok(ChatSendRequest::Channel {
            channel_id: 4,
            text: "hi".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("&gm ?help", &channels, Some(1)),
        Ok(ChatSendRequest::Channel {
            channel_id: GM_CHANNEL_ID,
            text: "?help".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("&CS hi", &channels, Some(1)),
        Ok(ChatSendRequest::Channel {
            channel_id: 5,
            text: "hi".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("&Bang hi", &channels, Some(1)),
        Ok(ChatSendRequest::Channel {
            channel_id: TONG_CHANNEL_ID,
            text: "hi".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("&Minh hi", &channels, Some(1)),
        Ok(ChatSendRequest::Channel {
            channel_id: 6,
            text: "hi".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("&Arena hi", &channels, Some(1)),
        Ok(ChatSendRequest::Channel {
            channel_id: 7,
            text: "hi".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("&SJ   ", &channels, Some(1)),
        Err(ChatSendError::EmptyMessage)
    );
    assert_eq!(
        parse_chat_input("&SJ hi", &[], None),
        Err(ChatSendError::ChannelNotSubscribed)
    );

    assert_eq!(
        parse_chat_input("#  hi", &channels, Some(1)),
        Ok(ChatSendRequest::Channel {
            channel_id: 2,
            text: "hi".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("!  hi", &channels, Some(1)),
        Ok(ChatSendRequest::Channel {
            channel_id: TONG_CHANNEL_ID,
            text: "hi".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("#", &channels, Some(1)),
        Err(ChatSendError::EmptyMessage)
    );
    assert_eq!(
        parse_chat_input("!hi", &[], None),
        Err(ChatSendError::ChannelNotSubscribed)
    );

    assert_eq!(
        parse_chat_input("plain text", &channels, Some(3)),
        Ok(ChatSendRequest::Channel {
            channel_id: 3,
            text: "plain text".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("   ", &channels, Some(3)),
        Err(ChatSendError::EmptyMessage)
    );
    assert_eq!(
        parse_chat_input("plain text", &channels, Some(999)),
        Err(ChatSendError::ChannelNotSubscribed)
    );
    assert_eq!(
        parse_chat_input("plain text", &channels, None),
        Err(ChatSendError::ChannelNotSubscribed)
    );
}

#[test]
fn gm_guards_city_readonly_and_per_channel_cooldowns_enforce_timing() {
    let mut store = ChatStore::new();
    store.apply_chat_channel(&notify_channel("Gần", 1, 0, 0));
    store.apply_chat_channel(&notify_channel("Tổ", 2, 0, 0));
    store.apply_chat_channel(&notify_channel("Thế giới", 3, 1, 0));
    store.apply_chat_channel(&notify_channel("GM", GM_CHANNEL_ID, 0, 0));
    store.apply_chat_channel(&notify_channel("Thành", 5, 0, 0));
    store.apply_chat_channel(&notify_channel("General", 8, 0, 0));

    assert_eq!(store.channel_kind(1), Some(ChatChannelKind::Nearby));
    assert_eq!(store.channel_kind(3), Some(ChatChannelKind::World));
    assert_eq!(store.channel_kind(5), Some(ChatChannelKind::City));
    assert_eq!(store.channel_kind(8), Some(ChatChannelKind::Other));
    assert_eq!(store.channel_kind(999), None);

    assert_eq!(ChatChannelKind::City.send_interval_ms(), None);
    assert_eq!(ChatChannelKind::Nearby.send_interval_ms(), Some(3_000));
    assert_eq!(ChatChannelKind::Team.send_interval_ms(), Some(1_000));
    assert_eq!(ChatChannelKind::World.send_interval_ms(), Some(10_000));
    assert_eq!(ChatChannelKind::Gm.send_interval_ms(), Some(15_000));
    assert_eq!(ChatChannelKind::Other.send_interval_ms(), Some(1_000));
    assert_eq!(ChatChannelKind::World.rgb_color(), [146, 255, 143]);
    assert_eq!(ChatChannelKind::City.rgb_color(), [169, 255, 224]);

    // City is read-only.
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 5,
                text: "hello".to_string(),
            },
            1_000,
        ),
        Err(ChatSendError::ChannelReadOnly)
    );

    // GM requires '?' or '[gm]' (case-insensitive); rejected send does not trigger cooldown.
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: GM_CHANNEL_ID,
                text: "need help".to_string(),
            },
            1_000,
        ),
        Err(ChatSendError::GmPrefixRequired)
    );
    assert!(store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: GM_CHANNEL_ID,
                text: "?stuck".to_string(),
            },
            1_000,
        )
        .is_ok());
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: GM_CHANNEL_ID,
                text: "[GM] follow up".to_string(),
            },
            5_000,
        ),
        Err(ChatSendError::RateLimited {
            retry_after_ms: 11_000
        })
    );
    assert!(store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: GM_CHANNEL_ID,
                text: "[gm] follow up".to_string(),
            },
            16_000,
        )
        .is_ok());

    // Non-GM channels forbid '?gm' before consuming cooldown; Whisper allows '?gm'.
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 3,
                text: "?GM fake".to_string(),
            },
            1_000,
        ),
        Err(ChatSendError::GmPrefixForbidden)
    );
    assert!(store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 3,
                text: "real world msg".to_string(),
            },
            1_000,
        )
        .is_ok());
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 3,
                text: "too soon".to_string(),
            },
            6_000,
        ),
        Err(ChatSendError::RateLimited {
            retry_after_ms: 5_000
        })
    );
    assert!(store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 3,
                text: "after 10s".to_string(),
            },
            11_000,
        )
        .is_ok());
    assert!(store
        .prepare_send(
            &ChatSendRequest::Whisper {
                target: "Friend".to_string(),
                text: "?gm test".to_string(),
            },
            1_000,
        )
        .is_ok());

    // Team (1s), Nearby (3s), Other (1s).
    assert!(store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 2,
                text: "team1".to_string(),
            },
            1_000,
        )
        .is_ok());
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 2,
                text: "team2".to_string(),
            },
            1_500,
        ),
        Err(ChatSendError::RateLimited {
            retry_after_ms: 500
        })
    );
    assert!(store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 2,
                text: "team2".to_string(),
            },
            2_000,
        )
        .is_ok());

    assert!(store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "near1".to_string(),
            },
            1_000,
        )
        .is_ok());
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "near2".to_string(),
            },
            3_200,
        ),
        Err(ChatSendError::RateLimited {
            retry_after_ms: 800
        })
    );

    assert!(store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 8,
                text: "other1".to_string(),
            },
            1_000,
        )
        .is_ok());
    assert!(store
        .prepare_send(
            &ChatSendRequest::Channel {
                channel_id: 8,
                text: "other2".to_string(),
            },
            2_000,
        )
        .is_ok());
}

#[test]
fn chat_tab_filter_matches_all_five_legacy_tabs() {
    let channels = sample_channels();
    assert_eq!(
        ChatTabFilter::ALL.map(ChatTabFilter::label),
        ["Tổng hợp", "Mật", "Hệ thống", "Môn phái", "Bang phái"]
    );

    let msg_whisper = DeliveredChatMessage {
        seq: 1,
        source: ChatMessageSource::Whisper {
            source: "Alice".to_string(),
            sender: "Alice".to_string(),
            status: 0,
        },
        text: "secret".to_string(),
    };
    let msg_system = DeliveredChatMessage {
        seq: 2,
        source: ChatMessageSource::System,
        text: "notice".to_string(),
    };
    let msg_gm = DeliveredChatMessage {
        seq: 3,
        source: ChatMessageSource::Channel {
            channel_id: GM_CHANNEL_ID,
            sender: "GM01".to_string(),
            succeeded: true,
        },
        text: "maintenance".to_string(),
    };
    let msg_faction = DeliveredChatMessage {
        seq: 4,
        source: ChatMessageSource::Channel {
            channel_id: 4,
            sender: "Monk".to_string(),
            succeeded: true,
        },
        text: "amitabha".to_string(),
    };
    let msg_tong = DeliveredChatMessage {
        seq: 5,
        source: ChatMessageSource::Channel {
            channel_id: TONG_CHANNEL_ID,
            sender: "Boss".to_string(),
            succeeded: true,
        },
        text: "war".to_string(),
    };
    let msg_union = DeliveredChatMessage {
        seq: 6,
        source: ChatMessageSource::Channel {
            channel_id: 6,
            sender: "Ally".to_string(),
            succeeded: true,
        },
        text: "assist".to_string(),
    };

    for m in [
        &msg_whisper,
        &msg_system,
        &msg_gm,
        &msg_faction,
        &msg_tong,
        &msg_union,
    ] {
        assert!(ChatTabFilter::All.matches(m, &channels));
    }

    assert!(ChatTabFilter::Whisper.matches(&msg_whisper, &channels));
    assert!(!ChatTabFilter::Whisper.matches(&msg_system, &channels));

    assert!(ChatTabFilter::System.matches(&msg_system, &channels));
    assert!(ChatTabFilter::System.matches(&msg_gm, &channels));
    assert!(!ChatTabFilter::System.matches(&msg_faction, &channels));

    assert!(ChatTabFilter::Faction.matches(&msg_faction, &channels));
    assert!(!ChatTabFilter::Faction.matches(&msg_tong, &channels));

    assert!(ChatTabFilter::Tong.matches(&msg_tong, &channels));
    assert!(ChatTabFilter::Tong.matches(&msg_union, &channels));
    assert!(!ChatTabFilter::Tong.matches(&msg_faction, &channels));
}

#[test]
fn recent_whispers_maintains_10_slot_case_insensitive_mru_ring() {
    let mut store = ChatStore::new();
    store.set_local_player_name(Some("Hero".to_string()));

    // Self-whisper failure must not add to recent_whispers.
    assert_eq!(
        store.prepare_send(
            &ChatSendRequest::Whisper {
                target: "Hero".to_string(),
                text: "hi".to_string(),
            },
            100,
        ),
        Err(ChatSendError::SelfWhisper)
    );
    assert!(store.view().recent_whispers.is_empty());

    // Successful send records partner.
    assert!(store
        .prepare_send(
            &ChatSendRequest::Whisper {
                target: "Alice".to_string(),
                text: "hi".to_string(),
            },
            1_000,
        )
        .is_ok());

    // Incoming whisper & receipt update MRU; empty sender ignored.
    store.apply_chat_channel(&S2cChatChannel::Whisper {
        sender: String::new(),
        message: "ignored".to_string(),
    });
    store.apply_chat_channel(&S2cChatChannel::Whisper {
        sender: "Bob".to_string(),
        message: "hey".to_string(),
    });
    store.apply_chat_channel(&S2cChatChannel::WhisperReceipt {
        status: 0,
        target: "alice".to_string(),
        message: "re".to_string(),
    });
    assert_eq!(store.view().recent_whispers, vec!["alice", "Bob"]);

    // Fill past 10 entries; oldest beyond 10 are evicted.
    for i in 1..=10 {
        store.apply_chat_channel(&S2cChatChannel::Whisper {
            sender: format!("P{i}"),
            message: "ping".to_string(),
        });
    }
    let whispers = store.view().recent_whispers;
    assert_eq!(whispers.len(), 10);
    assert_eq!(whispers[0], "P10");
    assert_eq!(whispers[9], "P1");

    store.clear();
    assert!(store.view().recent_whispers.is_empty());
}

#[test]
fn item_link_format_and_rich_span_parser_round_trip_and_fallback() {
    assert!(parse_chat_rich_spans("").is_empty());

    let encoded = format_item_link(0, 2, 28, "Kim Sáng Dược");
    assert_eq!(encoded, "<item=0,2,28>[Kim Sáng Dược]</item>");
    assert_eq!(
        format_item_link(0, 2, 28, "[Kim Sáng Dược]"),
        "<item=0,2,28>[Kim Sáng Dược]</item>"
    );

    let line = format!("Bán {encoded} giá rẻ");
    assert_eq!(
        parse_chat_rich_spans(&line),
        vec![
            ChatRichSpan::Text("Bán ".to_string()),
            ChatRichSpan::ItemLink {
                genre: 0,
                detail: 2,
                particular: 28,
                label: "[Kim Sáng Dược]".to_string(),
            },
            ChatRichSpan::Text(" giá rẻ".to_string()),
        ]
    );

    // Non-greedy multiple links.
    let two = "<item=1,2,3>[A]</item>+<item=4,5,6>[B]</item>";
    assert_eq!(
        parse_chat_rich_spans(two),
        vec![
            ChatRichSpan::ItemLink {
                genre: 1,
                detail: 2,
                particular: 3,
                label: "[A]".to_string(),
            },
            ChatRichSpan::Text("+".to_string()),
            ChatRichSpan::ItemLink {
                genre: 4,
                detail: 5,
                particular: 6,
                label: "[B]".to_string(),
            },
        ]
    );

    // Malformed header degrades to Text without swallowing a later valid link.
    let malformed_then_valid = "hi <item=70000,1,1>bad <item=0,2,28>[Kim Sáng Dược]</item>!";
    assert_eq!(
        parse_chat_rich_spans(malformed_then_valid),
        vec![
            ChatRichSpan::Text("hi <item=70000,1,1>bad ".to_string()),
            ChatRichSpan::ItemLink {
                genre: 0,
                detail: 2,
                particular: 28,
                label: "[Kim Sáng Dược]".to_string(),
            },
            ChatRichSpan::Text("!".to_string()),
        ]
    );

    // Unclosed tag degrades cleanly to coalesced Text.
    assert_eq!(
        parse_chat_rich_spans("start <item=1,2,3>unclosed"),
        vec![ChatRichSpan::Text("start <item=1,2,3>unclosed".to_string())]
    );
}

#[test]
fn multi_word_ampersand_aliases_and_channel_names_route_without_body_corruption() {
    let channels = sample_channels();

    assert_eq!(
        parse_chat_input("&Thế giới Xin chào", &channels, Some(1)),
        Ok(ChatSendRequest::Channel {
            channel_id: 3,
            text: "Xin chào".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("&Hệ thống ?help", &channels, Some(1)),
        Ok(ChatSendRequest::Channel {
            channel_id: GM_CHANNEL_ID,
            text: "?help".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("&Đồng ý Tập hợp", &channels, Some(1)),
        Ok(ChatSendRequest::Channel {
            channel_id: TONG_CHANNEL_ID,
            text: "Tập hợp".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("&Bang hội Tập hợp", &channels, Some(1)),
        Ok(ChatSendRequest::Channel {
            channel_id: TONG_CHANNEL_ID,
            text: "Tập hợp".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("&Bang Tập hợp", &channels, Some(1)),
        Ok(ChatSendRequest::Channel {
            channel_id: TONG_CHANNEL_ID,
            text: "Tập hợp".to_string(),
        })
    );
    assert_eq!(
        parse_chat_input("&Bang hội   ", &channels, Some(1)),
        Err(ChatSendError::EmptyMessage)
    );
    assert_eq!(
        parse_chat_input("&Bang hội", &channels, Some(1)),
        Err(ChatSendError::EmptyMessage)
    );
    assert_eq!(
        parse_chat_input("&Bang hội\t", &channels, Some(1)),
        Err(ChatSendError::EmptyMessage)
    );
    assert_eq!(
        parse_chat_input("&Thế giới", &channels, Some(1)),
        Err(ChatSendError::EmptyMessage)
    );
    assert_eq!(
        parse_chat_input("&Hệ thống", &channels, Some(1)),
        Err(ChatSendError::EmptyMessage)
    );
    assert_eq!(
        parse_chat_input("&Đồng ý", &channels, Some(1)),
        Err(ChatSendError::EmptyMessage)
    );
    assert_eq!(
        parse_chat_input("&Bang hội hi", &[], None),
        Err(ChatSendError::ChannelNotSubscribed)
    );
}
