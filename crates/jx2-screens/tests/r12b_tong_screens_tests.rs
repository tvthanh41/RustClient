#[allow(dead_code)]
mod economy_legacy_common;

use economy_legacy_common::{
    click_widget, enter_legacy_economy_world, feed_world_s2c, legacy_data_dir, type_ascii,
    wait_for_c2s, LOCAL_DW_ID,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNewTongHandler, ClientPacket, ProtocolDispatcher, S2cNewTongHandler, S2cTongBaseRefresh,
    ServerPacket,
};
use jx2_screens::host::{
    LEGACY_GUILD_PANEL_HASH, LEGACY_TONG_ATTRIBUTES_HASH, LEGACY_TONG_CREATE_CONFIRM_HASH,
    LEGACY_TONG_CREATE_SHEET_HASH, LEGACY_TONG_GET_STRING_HASH, LEGACY_TONG_MELEE_HASH,
    LEGACY_TONG_UPDATE_TITLE_NAME_HASH,
};
use jx2_ui::render::FontMetrics;
use jx2_ui::{WidgetFlags, WndClass};

#[test]
fn tong_pak_subscreens_load_and_skip_jbz_and_absent_inis() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping R-12B Tong sub-screen test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);

    for hash in [
        LEGACY_TONG_MELEE_HASH,
        LEGACY_TONG_CREATE_SHEET_HASH,
        LEGACY_TONG_CREATE_CONFIRM_HASH,
        LEGACY_TONG_ATTRIBUTES_HASH,
        LEGACY_TONG_GET_STRING_HASH,
        LEGACY_TONG_UPDATE_TITLE_NAME_HASH,
    ] {
        assert!(
            h.host.open_tong_subscreen(hash),
            "PAK sub-screen 0x{hash:08x} must open via open_tong_subscreen"
        );
    }

    assert!(
        !h.host.open_tong_subscreen(0xa6b2_5939),
        "KUiJbz (0xa6b25939) must not be openable as a Tong sub-screen"
    );
    for absent_hash in [0xe082_1def, 0xee48_8ff7, 0x6765_05ff, 0x5811_791a] {
        assert!(
            !h.host.open_tong_subscreen(absent_hash),
            "PAK-absent INI 0x{absent_hash:08x} must not open"
        );
    }

    let create = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_TONG_CREATE_SHEET_HASH)
        .expect("create sheet open");
    for edit_name in ["Input", "MsgBox"] {
        let id = create.tree.find(edit_name).expect("edit widget exists");
        assert_eq!(create.tree.widget(id).unwrap().class, WndClass::WndEdit);
    }
    let edit_count = create
        .tree
        .arena()
        .iter()
        .filter(|w| w.class == WndClass::WndEdit)
        .count();
    assert_eq!(
        edit_count, 2,
        "0xc8c1573c must expose exactly 2 WndEdit inputs (no faction_or_title box)"
    );

    let get_str = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_TONG_GET_STRING_HASH)
        .expect("get string open");
    for (name, class) in [
        ("Main", WndClass::WndImage),
        ("Title", WndClass::WndText),
        ("StringInput", WndClass::WndEdit),
        ("OkBtn", WndClass::WndButton),
        ("CancelBtn", WndClass::WndButton),
    ] {
        let id = get_str.tree.find(name).expect("widget exists");
        assert_eq!(
            get_str.tree.widget(id).unwrap().class,
            class,
            "{name} class"
        );
    }

    let update_title = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_TONG_UPDATE_TITLE_NAME_HASH)
        .expect("update title open");
    let input_title_id = update_title.tree.find("InputTitle").expect("InputTitle");
    let flags = update_title.tree.widget(input_title_id).unwrap().flags;
    assert!(flags.contains(WidgetFlags::PENETRABLE));
    assert!(!flags.contains(WidgetFlags::INTERACTIVE));
}

fn guild_player_normal_sync() -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id: LOCAL_DW_ID,
        sex: u8::from(RoleSex::Male),
        figure: 1,
        level: 42,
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
        field_1f: 0,
        life: 100,
        field_27: 0,
        mana: 0,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 128,
        map_y: 128,
        state_flags: 0x0001,
        bag_silver: 100_000,
        storage_silver: 50_000,
        tong_name: "ThienDiaHoi".to_owned(),
        tong_title: "BangChu".to_owned(),
        tong_field: 4,
        tong_flag: 1,
        stall_name: String::new(),
        name: "ThanhLong".to_string(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0x1234_5678,
    }))
}

fn assert_widget_renders_text(
    dl: &jx2_ui::DrawList,
    host: &jx2_screens::host::ScreenHost,
    hash: u32,
    widget_name: &str,
    expected: &str,
) {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .expect("screen open");
    let id = screen.tree.find(widget_name).expect("widget exists");
    let rect = screen.tree.widget(id).unwrap().absolute;
    assert!(
        dl.texts()
            .any(|t| t.text.as_ref() == expected && rect.contains(t.rect.center())),
        "expected text {expected:?} rendered on {widget_name} rect {rect:?}, got texts: {:?}",
        dl.texts()
            .map(|t| (t.text.as_ref(), t.rect))
            .collect::<Vec<_>>()
    );
}

#[test]
fn ui_tong_totem_projects_tongtotem_txt_and_unoccluded_handin_clicks() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping R-12B Tong totem test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    feed_world_s2c(&mut h.host, &guild_player_normal_sync());
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::NewTongHandler(S2cNewTongHandler::Totem {
            totem_id: 4,
            totem_param: 25,
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::NewTongHandler(S2cNewTongHandler::TotemMaterial {
            materials: [11, 22, 33, 44, 55],
        }),
    );

    let active_entry = {
        let session = h.host.world_session().expect("world session");
        let view = session.guild_totem_view();
        assert_eq!(view.catalog.len(), 10, "tongtotem.txt has 10 rows");
        assert_eq!(view.totem_id, Some(4));
        assert_eq!(view.totem_param, Some(25));
        assert_eq!(view.totem_materials, Some([11, 22, 33, 44, 55]));
        view.catalog
            .iter()
            .find(|e| e.id == 4)
            .expect("row 4 in catalog")
            .clone()
    };
    assert_eq!(active_entry.shop_level, 2);
    assert_eq!(active_entry.cash_cost_per_week, 1450);

    if let Some(session) = h.host.world_session_mut() {
        let _ = session.drain_outbound_packets();
    }
    while h.c2s_rx.try_recv().is_ok() {}

    assert!(h.host.open_guild_panel_and_sync());
    click_widget(
        &mut h.host,
        LEGACY_GUILD_PANEL_HASH,
        "BtnTongMainPad_3",
        &mut h.now_ms,
        &metrics,
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let dl = h.host.draw_list(h.now_ms, &metrics);
    assert_widget_renders_text(
        &dl,
        &h.host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab3/txtTotemType",
        &active_entry.name,
    );
    assert_widget_renders_text(
        &dl,
        &h.host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab3/txtTotemLevel",
        "25",
    );
    assert_widget_renders_text(
        &dl,
        &h.host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab3/txtShopLevel",
        "2",
    );
    assert_widget_renders_text(
        &dl,
        &h.host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab3/txtTongCashCostPerWeek",
        "1450",
    );
    for (idx, mat) in ["11", "22", "33", "44", "55"].iter().enumerate() {
        assert_widget_renders_text(
            &dl,
            &h.host,
            LEGACY_GUILD_PANEL_HASH,
            &format!("Tab3/txtTotemMaterial_{idx}"),
            mat,
        );
    }

    {
        let guild_screen = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_GUILD_PANEL_HASH)
            .expect("guild panel open");
        for idx in 0..5 {
            let id = guild_screen
                .tree
                .find(&format!("Tab3/txtTotemMaterial_{idx}"))
                .unwrap();
            let flags = guild_screen.tree.widget(id).unwrap().flags;
            assert!(flags.contains(WidgetFlags::PENETRABLE));
            assert!(!flags.contains(WidgetFlags::INTERACTIVE));
        }
    }

    click_widget(
        &mut h.host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab3/btnHandinMaterial_0",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::NewTongHandler(C2sNewTongHandler::TotemButtonClick { param: 3 })
        ))
        .is_some(),
        "btnHandinMaterial_0 must emit TotemButtonClick {{ param: 3 }}"
    );

    while h.c2s_rx.try_recv().is_ok() {}
    if let Some(session) = h.host.world_session_mut() {
        let _ = session.drain_outbound_packets();
    }

    let session = h.host.world_session_mut().unwrap();
    let epoch_before = session.guild_base_refresh_epoch();
    let refresh_bytes = {
        let mut dispatcher = ProtocolDispatcher::new();
        dispatcher
            .encode_s2c(&ServerPacket::TongBaseRefresh(S2cTongBaseRefresh))
            .expect("encode S2C 0x78")
            .to_vec()
    };
    assert!(session.feed_network_frame(&refresh_bytes));
    assert_eq!(session.guild_base_refresh_epoch(), epoch_before + 1);
    let queued = session.drain_outbound_packets();
    let tong_queued: Vec<_> = queued
        .iter()
        .filter(|p| matches!(p, ClientPacket::NewTongHandler(_)))
        .collect();
    assert_eq!(
        tong_queued.len(),
        10,
        "S2C 0x78 TongBaseRefresh must queue the 10-packet guild refresh batch"
    );
    assert!(matches!(
        tong_queued[0],
        ClientPacket::NewTongHandler(C2sNewTongHandler::RefreshBaseInfo)
    ));
}

#[test]
fn tong_create_sheet_wndedit_dispatches_create_tong() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping R-12B Tong create test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    while h.c2s_rx.try_recv().is_ok() {}
    assert!(h.host.open_tong_subscreen(LEGACY_TONG_CREATE_SHEET_HASH));

    click_widget(
        &mut h.host,
        LEGACY_TONG_CREATE_SHEET_HASH,
        "Input",
        &mut h.now_ms,
        &metrics,
    );
    type_ascii(&mut h.host, "Dragon", &mut h.now_ms, &metrics);

    click_widget(
        &mut h.host,
        LEGACY_TONG_CREATE_SHEET_HASH,
        "MsgBox",
        &mut h.now_ms,
        &metrics,
    );
    type_ascii(&mut h.host, "Unite", &mut h.now_ms, &metrics);

    let input_text = {
        let screen = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_TONG_CREATE_SHEET_HASH)
            .unwrap();
        let id = screen.tree.find("Input").unwrap();
        screen.edit_value(id)
    };
    assert_eq!(input_text, "Dragon", "Input WndEdit must hold typed name");

    click_widget(
        &mut h.host,
        LEGACY_TONG_CREATE_SHEET_HASH,
        "BtnDone",
        &mut h.now_ms,
        &metrics,
    );

    let received = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
        matches!(
            pkt,
            ClientPacket::NewTongHandler(C2sNewTongHandler::CreateTong(payload))
                if payload.tong_name == "Dragon" && payload.declaration == "Unite"
        )
    });
    assert!(
        received.is_some(),
        "BtnDone on 0xc8c1573c must emit CreateTong with tong_name=Dragon, declaration=Unite"
    );
}
