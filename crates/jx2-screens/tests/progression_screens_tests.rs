#[allow(dead_code)]
mod economy_legacy_common;
use economy_legacy_common::{
    click_widget, enter_legacy_economy_world, feed_world_s2c, legacy_data_dir, press_key,
    wait_for_c2s, LegacyEconomyHarness,
};
use jx2_app::keycodes::KeyCode;
use jx2_protocol::{
    C2sCollectionOper, C2sNotify, C2sNotifyBig, C2sNotifyEnvelope, ClientPacket, S2cPlayerAttrSync,
    S2cPlayerCharmSync, S2cPlayerSaveBlobSync, S2cSyncTaskValue, ServerPacket,
};
use jx2_screens::host::{
    ScreenHost, LEGACY_CHARM_FRAME_HASH, LEGACY_CHARM_MAIN_HASH, LEGACY_CHARM_RANK_HASH,
    LEGACY_CHAT_PANEL_HASH, LEGACY_FAIR_HASH, LEGACY_FAIR_HELP_HASH, LEGACY_MOMENTUM_HASH,
    LEGACY_PET_BOOK_HASH, LEGACY_PET_COMPOSE_HASH,
};
use jx2_ui::{render::FontMetrics, Widget, WidgetFlags, WndClass, LEGACY_F3_FRAME_HASH};

const LEGACY_MERIDIAN_HASH: u32 = 0xe044_acb4;
const LEGACY_LEFT_PEARL_MAIN_HASH: u32 = 0xe1bf_0ad9;
const LEGACY_LEFT_PEARL_BAG_HASH: u32 = 0x2b54_2c79;
const LEGACY_LEFT_PEARL_FILTER_HASH: u32 = 0x17b7_46ac;
const LEGACY_COLLECTION_FRAME_HASH: u32 = 0xb223_21f7;

fn harness() -> LegacyEconomyHarness {
    enter_legacy_economy_world(
        &legacy_data_dir().expect("Legacy PAKs required for progression screens"),
    )
}
fn is_open(host: &ScreenHost, hash: u32) -> bool {
    host.shell().screens().iter().any(|s| s.hash == hash)
}
fn widget<'a>(host: &'a ScreenHost, hash: u32, name: &str) -> &'a Widget {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("Missing screen {hash:#x}"));
    screen
        .tree
        .find(name)
        .and_then(|id| screen.tree.widget(id))
        .unwrap_or_else(|| panic!("Missing {name} on {hash:#x}"))
}

#[test]
fn chat_toolbar_meridian_and_friends_buttons_route_to_screens() {
    let mut h = harness();
    let metrics = FontMetrics::new(&h.fonts);
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnMeridian",
        &mut h.now_ms,
        &metrics,
    );
    assert!(is_open(&h.host, 0xe044_acb4));
    press_key(&mut h.host, KeyCode::Escape, &mut h.now_ms, &metrics);
    assert!(!is_open(&h.host, 0xe044_acb4));
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnHaoYou",
        &mut h.now_ms,
        &metrics,
    );
    assert!(is_open(&h.host, 0x701d_2957));
}

#[test]
fn momentum_hud_opens_on_positive_s2c_and_closes_on_zero() {
    let mut h = harness();
    for value in [80, 42, 0] {
        feed_world_s2c(
            &mut h.host,
            &ServerPacket::PlayerAttrSync(S2cPlayerAttrSync {
                attr_id: S2cPlayerAttrSync::SUB_MOMENTUM,
                value,
            }),
        );
        h.now_ms += 16;
        h.host.tick(h.now_ms);
        assert_eq!(is_open(&h.host, LEGACY_MOMENTUM_HASH), value > 0);
        if value > 0 {
            let w = widget(&h.host, LEGACY_MOMENTUM_HASH, "Momentum");
            assert_eq!(w.class, WndClass::WndText);
            assert_eq!((w.local.width, w.local.height), (23, 22));
            assert_eq!(w.props.get_text("$Text").unwrap(), value.to_string());
        }
    }
}

#[test]
fn fair_screen_and_help_load_real_pak_bind_view_and_emit_c2s_0x55_0x06() {
    let mut h = harness();
    let metrics = FontMetrics::new(&h.fonts);
    for (task_id, value) in [(3510, 2), (3230, 3)] {
        feed_world_s2c(
            &mut h.host,
            &ServerPacket::SyncTaskValue(S2cSyncTaskValue { task_id, value }),
        );
    }
    press_key(&mut h.host, KeyCode::F3, &mut h.now_ms, &metrics);
    click_widget(
        &mut h.host,
        LEGACY_F3_FRAME_HASH,
        "LevelUpFairBtn",
        &mut h.now_ms,
        &metrics,
    );
    assert!(is_open(&h.host, LEGACY_FAIR_HASH));
    for name in ["txtTitle", "txtLv", "txtLvVal", "txtAttrValue_0"] {
        let w = widget(&h.host, LEGACY_FAIR_HASH, name);
        assert!(w.local.width > 0 && w.local.height > 0, "{name}");
    }
    for name in ["SomeDefine", "HigestTip", "AnimationPath"] {
        assert!(
            widget(&h.host, LEGACY_FAIR_HASH, name)
                .flags
                .contains(WidgetFlags::HIDDEN),
            "{name}"
        );
    }
    let text = widget(&h.host, LEGACY_FAIR_HASH, "txtLvVal")
        .props
        .get_text("$Text")
        .unwrap();
    assert!(text.contains("Lv.2") && text.contains("Star.3"), "{text}");
    click_widget(
        &mut h.host,
        LEGACY_FAIR_HASH,
        "btnHelp",
        &mut h.now_ms,
        &metrics,
    );
    assert!(is_open(&h.host, LEGACY_FAIR_HELP_HASH));
    let main = widget(&h.host, LEGACY_FAIR_HELP_HASH, "Main").id;
    for (name, height) in [("txtInfo1", 105), ("txtInfo2", 65), ("txtInfo3", 160)] {
        let w = widget(&h.host, LEGACY_FAIR_HELP_HASH, name);
        assert_eq!(w.parent, Some(main));
        assert_eq!(w.class, WndClass::WndText);
        assert_eq!(w.local.height, height);
    }
    click_widget(
        &mut h.host,
        LEGACY_FAIR_HELP_HASH,
        "btnClose",
        &mut h.now_ms,
        &metrics,
    );
    assert!(!is_open(&h.host, LEGACY_FAIR_HELP_HASH));
    for (button, params) in [("btnInfo", (0, 2)), ("btnUpLevel_0", (1, 0))] {
        click_widget(
            &mut h.host,
            LEGACY_FAIR_HASH,
            button,
            &mut h.now_ms,
            &metrics,
        );
        wait_for_c2s(&mut h.host,&h.c2s_rx,&mut h.now_ms,|packet|matches!(packet,ClientPacket::Notify(C2sNotifyEnvelope::Big(b)) if b.sub_opcode==C2sNotifyBig::SUB_FAIR_ACTION&&(b.param1,b.param2)==params)).unwrap_or_else(||panic!("Missing Fair action from {button}"));
    }
}

#[test]
fn charm_frame_main_rank_load_real_pak_bind_view_and_emit_c2s_0x26_0x33() {
    let mut h = harness();
    let metrics = FontMetrics::new(&h.fonts);
    h.host
        .apply_shortcut_ini(
            "[ScriptAuto]\nVersion=5\n0=AddCommand(\"F6\", \"\", \"Open([[charm]])\")\n",
        )
        .expect("shortcut ini");
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::PlayerCharmSync(S2cPlayerCharmSync {
            values: [120, 80, 0],
            reserved: [0; 8],
            charm: 500,
            tail_value: 3,
        }),
    );

    press_key(&mut h.host, KeyCode::F6, &mut h.now_ms, &metrics);
    assert!(is_open(&h.host, LEGACY_CHARM_FRAME_HASH));
    assert!(is_open(&h.host, LEGACY_CHARM_MAIN_HASH));

    let main_rect = widget(&h.host, LEGACY_CHARM_MAIN_HASH, "Main").absolute;
    assert_eq!(
        (main_rect.x, main_rect.y, main_rect.width, main_rect.height),
        (220, 132, 336, 376)
    );
    let tab1 = widget(&h.host, LEGACY_CHARM_FRAME_HASH, "btnPageTab_1");
    assert!(tab1.local.width > 0 && tab1.local.height > 0);
    assert_eq!(
        widget(&h.host, LEGACY_CHARM_MAIN_HASH, "Description_richText").class,
        WndClass::WndRichText
    );
    assert_eq!(
        widget(
            &h.host,
            LEGACY_CHARM_MAIN_HASH,
            "GeneralView_processBar_Label"
        )
        .class,
        WndClass::WndText
    );
    assert_eq!(
        widget(&h.host, LEGACY_CHARM_MAIN_HASH, "GeneralView_txtTotalPoint")
            .props
            .get_text("$Text")
            .unwrap(),
        "500"
    );
    let detail = widget(&h.host, LEGACY_CHARM_MAIN_HASH, "DetailView_txtPoint")
        .props
        .get_text("$Text")
        .unwrap()
        .into_owned();
    assert!(detail.contains("120/80"), "{detail}");

    click_widget(
        &mut h.host,
        LEGACY_CHARM_MAIN_HASH,
        "Toolbar_btnRankAward",
        &mut h.now_ms,
        &metrics,
    );
    wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |packet| {
        matches!(
            packet,
            ClientPacket::Notify(C2sNotifyEnvelope::Standard(n))
                if n.sub_opcode == C2sNotify::SUB_CHARM_ACTION && n.param == 0x59
        )
    })
    .expect("Expected C2S 0x26/0x33 charm action 0x59");

    click_widget(
        &mut h.host,
        LEGACY_CHARM_FRAME_HASH,
        "btnPageTab_1",
        &mut h.now_ms,
        &metrics,
    );
    assert!(is_open(&h.host, LEGACY_CHARM_RANK_HASH));
    let rank_main = widget(&h.host, LEGACY_CHARM_RANK_HASH, "Main").absolute;
    assert_eq!(
        (rank_main.x, rank_main.y, rank_main.width, rank_main.height),
        (220, 132, 336, 376)
    );
    let list_player = widget(&h.host, LEGACY_CHARM_RANK_HASH, "RankList_listPlayer");
    let list_rank = widget(&h.host, LEGACY_CHARM_RANK_HASH, "RankList_listRank");
    assert_eq!(list_player.class, WndClass::WndList);
    assert_eq!(list_rank.class, WndClass::WndList);
    assert!(list_rank.local.x >= list_player.local.x + list_player.local.width);
    assert!(list_rank.local.width <= 130);
    for name in ["RankNameData", "RankTitleData", "Description"] {
        assert!(
            widget(&h.host, LEGACY_CHARM_RANK_HASH, name)
                .flags
                .contains(WidgetFlags::HIDDEN),
            "{name}"
        );
    }
    let rank_time = widget(&h.host, LEGACY_CHARM_RANK_HASH, "RankTitle_txtTime")
        .props
        .get_text("$Text")
        .unwrap()
        .into_owned();
    assert!(rank_time.contains("Rank 3"), "{rank_time}");

    click_widget(
        &mut h.host,
        LEGACY_CHARM_FRAME_HASH,
        "btnClose",
        &mut h.now_ms,
        &metrics,
    );
    assert!(!is_open(&h.host, LEGACY_CHARM_FRAME_HASH));
    assert!(!is_open(&h.host, LEGACY_CHARM_MAIN_HASH));
    assert!(!is_open(&h.host, LEGACY_CHARM_RANK_HASH));
}

#[test]
fn pet_book_loads_real_pak_binds_summary_and_catalog_and_emits_pet_action() {
    let mut h = harness();
    let metrics = FontMetrics::new(&h.fonts);
    h.host
        .apply_shortcut_ini(
            "[ScriptAuto]\nVersion=5\n0=AddCommand(\"F7\", \"\", \"Open([[petbook]])\")\n",
        )
        .expect("shortcut ini");
    for (task_id, value) in [(2560u32, 4500i32), (2907, 101), (2912, 0)] {
        feed_world_s2c(
            &mut h.host,
            &ServerPacket::SyncTaskValue(S2cSyncTaskValue { task_id, value }),
        );
    }

    press_key(&mut h.host, KeyCode::F7, &mut h.now_ms, &metrics);
    assert!(is_open(&h.host, LEGACY_PET_BOOK_HASH));
    assert_eq!(
        widget(&h.host, LEGACY_PET_BOOK_HASH, "Main").class,
        WndClass::WndImage
    );
    assert_eq!(
        widget(&h.host, LEGACY_PET_BOOK_HASH, "WndTitle").class,
        WndClass::WndText
    );
    assert_eq!(
        widget(&h.host, LEGACY_PET_BOOK_HASH, "txtOptMsg").class,
        WndClass::WndText
    );
    assert_eq!(
        widget(&h.host, LEGACY_PET_BOOK_HASH, "Items").class,
        WndClass::WndObjectBox
    );
    let need_time = widget(&h.host, LEGACY_PET_BOOK_HASH, "txtNeedTime")
        .props
        .get_text("$Text")
        .unwrap()
        .into_owned();
    assert!(
        need_time.contains("Speed: 5") && need_time.contains("Lingli: 45"),
        "{need_time}"
    );
    let describe = widget(&h.host, LEGACY_PET_BOOK_HASH, "txtDescribe")
        .props
        .get_text("$Text")
        .unwrap()
        .into_owned();
    assert!(describe.contains("ExpSpeed: 18"), "{describe}");

    click_widget(
        &mut h.host,
        LEGACY_PET_BOOK_HASH,
        "btnStart",
        &mut h.now_ms,
        &metrics,
    );
    wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |packet| {
        matches!(
            packet,
            ClientPacket::Notify(C2sNotifyEnvelope::Standard(n))
                if n.sub_opcode == C2sNotify::SUB_PET_AUXILIARY && n.param == 0
        )
    })
    .expect("Expected C2S 0x26/0x41 pet auxiliary action");

    click_widget(
        &mut h.host,
        LEGACY_PET_BOOK_HASH,
        "BtnClose",
        &mut h.now_ms,
        &metrics,
    );
    assert!(!is_open(&h.host, LEGACY_PET_BOOK_HASH));
}

#[test]
fn pet_compose_loads_real_pak_binds_rates_and_pet_list() {
    let mut h = harness();
    let metrics = FontMetrics::new(&h.fonts);
    h.host
        .apply_shortcut_ini(
            "[ScriptAuto]\nVersion=5\n0=AddCommand(\"F8\", \"\", \"Open([[petcompose]])\")\n",
        )
        .expect("shortcut ini");
    for (task_id, value) in [(2560u32, 3000i32), (2907, 101), (2908, 102)] {
        feed_world_s2c(
            &mut h.host,
            &ServerPacket::SyncTaskValue(S2cSyncTaskValue { task_id, value }),
        );
    }

    press_key(&mut h.host, KeyCode::F8, &mut h.now_ms, &metrics);
    assert!(is_open(&h.host, LEGACY_PET_COMPOSE_HASH));
    assert_eq!(
        widget(&h.host, LEGACY_PET_COMPOSE_HASH, "Main").class,
        WndClass::WndImage
    );
    assert_eq!(
        widget(&h.host, LEGACY_PET_COMPOSE_HASH, "WndTitle").class,
        WndClass::WndText
    );
    let list_pet = widget(&h.host, LEGACY_PET_COMPOSE_HASH, "listPet");
    assert_eq!(list_pet.class, WndClass::WndList);
    assert_eq!(
        (list_pet.local.y, list_pet.local.height),
        (278, 70),
        "listPet local rect: {:?}",
        list_pet.local
    );
    let screen = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_PET_COMPOSE_HASH)
        .unwrap();
    let list_id = screen.tree.find("listPet").unwrap();
    assert_eq!(screen.tree.list_model(list_id).unwrap().len(), 2);
    assert!(widget(&h.host, LEGACY_PET_COMPOSE_HASH, "_StrRes")
        .flags
        .contains(WidgetFlags::HIDDEN));
    let list_title = widget(&h.host, LEGACY_PET_COMPOSE_HASH, "txtListTitle")
        .props
        .get_text("$Text")
        .unwrap()
        .into_owned();
    assert!(
        list_title.contains("Pets (2)") && list_title.contains("Target Lv.1"),
        "{list_title}"
    );
    let describe = widget(&h.host, LEGACY_PET_COMPOSE_HASH, "txtDescribe")
        .props
        .get_text("$Text")
        .unwrap()
        .into_owned();
    assert!(describe.contains("Rate(total=4->Lv.1):"), "{describe}");

    click_widget(
        &mut h.host,
        LEGACY_PET_COMPOSE_HASH,
        "btnSelStates",
        &mut h.now_ms,
        &metrics,
    );
    let list_title = widget(&h.host, LEGACY_PET_COMPOSE_HASH, "txtListTitle")
        .props
        .get_text("$Text")
        .unwrap()
        .into_owned();
    assert!(list_title.contains("Target Lv.2"), "{list_title}");

    click_widget(
        &mut h.host,
        LEGACY_PET_COMPOSE_HASH,
        "BtnClose",
        &mut h.now_ms,
        &metrics,
    );
    assert!(!is_open(&h.host, LEGACY_PET_COMPOSE_HASH));
}

#[test]
fn meridian_reads_meridian_view_and_emits_c2s_0x26_0x65() {
    let mut h = harness();
    let metrics = FontMetrics::new(&h.fonts);
    for (task_id, value) in [(2933u32, 4i32), (2934, 180), (2947, 2)] {
        feed_world_s2c(
            &mut h.host,
            &ServerPacket::SyncTaskValue(S2cSyncTaskValue { task_id, value }),
        );
    }

    press_key(&mut h.host, KeyCode::KeyJ, &mut h.now_ms, &metrics);
    assert!(is_open(&h.host, LEGACY_MERIDIAN_HASH));
    let title = widget(&h.host, LEGACY_MERIDIAN_HASH, "WndTitle")
        .props
        .get_text("$Text")
        .unwrap()
        .into_owned();
    assert!(title.contains("Meridian Lv.4"), "{title}");
    let zhen_qi = widget(&h.host, LEGACY_MERIDIAN_HASH, "m_txtZhenQi")
        .props
        .get_text("$Text")
        .unwrap()
        .into_owned();
    assert!(zhen_qi.contains("180/"), "{zhen_qi}");

    click_widget(
        &mut h.host,
        LEGACY_MERIDIAN_HASH,
        "m_btnNodes",
        &mut h.now_ms,
        &metrics,
    );
    wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |packet| {
        matches!(
            packet,
            ClientPacket::Notify(C2sNotifyEnvelope::Standard(n))
                if n.sub_opcode == C2sNotify::SUB_MERIDIAN_NODE_ACTION
                    && (n.param >> 16) > 0
                    && (n.param & 0xffff) > 0
        )
    })
    .expect("Expected C2S 0x26/0x65 meridian node action");
}

#[test]
fn left_pearl_main_exposes_bag_and_filter_with_progression_catalog_rules() {
    let mut h = harness();
    let metrics = FontMetrics::new(&h.fonts);
    h.host
        .apply_shortcut_ini(
            "[ScriptAuto]\nVersion=5\n0=AddCommand(\"F9\", \"\", \"Open([[leftpearl]])\")\n",
        )
        .expect("shortcut ini");

    press_key(&mut h.host, KeyCode::F9, &mut h.now_ms, &metrics);
    assert!(is_open(&h.host, LEGACY_LEFT_PEARL_MAIN_HASH));
    assert!(is_open(&h.host, LEGACY_LEFT_PEARL_BAG_HASH));

    let describe = widget(&h.host, LEGACY_LEFT_PEARL_MAIN_HASH, "peral_describe")
        .props
        .get_text("$Text")
        .unwrap()
        .into_owned();
    assert!(describe.contains("Tables: pearls="), "{describe}");
    assert!(!describe.contains("cap 0"), "{describe}");
    assert!(!describe.contains("suit=none"), "{describe}");
    assert!(!describe.contains("attr=none"), "{describe}");
    assert!(!describe.contains("blob="), "{describe}");

    click_widget(
        &mut h.host,
        LEGACY_LEFT_PEARL_BAG_HASH,
        "btnFilterWnd",
        &mut h.now_ms,
        &metrics,
    );
    assert!(is_open(&h.host, LEGACY_LEFT_PEARL_FILTER_HASH));
}

#[test]
fn collection_binds_slots_emits_all_four_c2s_0x64_subs_and_opens_charm() {
    let mut h = harness();
    let metrics = FontMetrics::new(&h.fonts);
    h.host
        .apply_shortcut_ini(
            "[ScriptAuto]\nVersion=5\n0=AddCommand(\"F12\", \"\", \"Open([[collection]])\")\n",
        )
        .expect("shortcut ini");
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::PlayerSaveBlobSync(Box::new(S2cPlayerSaveBlobSync::new(4, 2, [0x03; 1024]))),
    );

    press_key(&mut h.host, KeyCode::F12, &mut h.now_ms, &metrics);
    assert!(is_open(&h.host, LEGACY_COLLECTION_FRAME_HASH));
    let tips = widget(&h.host, LEGACY_COLLECTION_FRAME_HASH, "Exhibit_txtTips")
        .props
        .get_text("$Text")
        .unwrap()
        .into_owned();
    assert!(
        tips.contains("slots=2B") && tips.contains("owned=4"),
        "{tips}"
    );

    for page in 0..4usize {
        let name = format!("btnPage_{page}");
        if page == 1 {
            let rect = widget(&h.host, LEGACY_COLLECTION_FRAME_HASH, "btnPage_1").absolute;
            let logical = ((rect.x + 8) as f32, rect.center().y as f32);
            h.now_ms += 16;
            let _ = h.host.handle_input(
                &jx2_app::input::InputEvent::MouseDown {
                    button: jx2_app::input::MouseButton::Left,
                    logical,
                },
                h.now_ms,
                &metrics,
            );
            h.now_ms += 16;
            let _ = h.host.handle_input(
                &jx2_app::input::InputEvent::MouseUp {
                    button: jx2_app::input::MouseButton::Left,
                    logical,
                },
                h.now_ms,
                &metrics,
            );
            h.host.tick(h.now_ms);
        } else {
            click_widget(
                &mut h.host,
                LEGACY_COLLECTION_FRAME_HASH,
                &name,
                &mut h.now_ms,
                &metrics,
            );
        }

        press_key(&mut h.host, KeyCode::Enter, &mut h.now_ms, &metrics);
        let expected_sub = match page {
            0 => C2sCollectionOper::SUB_EXHIBIT,
            1 => C2sCollectionOper::SUB_WITHDRAW,
            2 => C2sCollectionOper::SUB_RENAME,
            _ => C2sCollectionOper::SUB_COLLECT,
        };
        let pkt = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |packet| {
            matches!(packet, ClientPacket::CollectionOper(op) if op.sub_cmd == expected_sub)
        })
        .unwrap_or_else(|| panic!("Missing CollectionOper sub={expected_sub:#04x} on page {page}"));
        if let ClientPacket::CollectionOper(op) = pkt {
            if expected_sub == C2sCollectionOper::SUB_RENAME {
                assert!(op.tail_32.iter().any(|&b| b != 0), "rename tail_32 empty");
            }
        }
    }

    click_widget(
        &mut h.host,
        LEGACY_COLLECTION_FRAME_HASH,
        "btnCharm",
        &mut h.now_ms,
        &metrics,
    );
    assert!(is_open(&h.host, LEGACY_CHARM_FRAME_HASH));
}
