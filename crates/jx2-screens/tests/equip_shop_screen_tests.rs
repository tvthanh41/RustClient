//! `TASK-16-02-02`: Integration tests for `S2C 0x7a` (`DoScript`), `equip_shop*.txt` catalogs
//! (plain TSV + AES-256-CBC), and `KUiEquipShop` (`\ui\第三版\黑店.ini`, `0x6d508f6f`) emitting
//! exact 10-byte `C2S 0x55/0x03`.

use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::{parse_equip_shop_open_script, GameSession};
use jx2_item::EquipShopCatalog;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNotifyBig, C2sNotifyEnvelope, ClientPacket, EncodePacket, PacketWriter, ProtocolDispatcher,
    S2cBattleReportSync, S2cDoScript, S2cOpcode, S2cPlayerShowChat, S2cSyncWorld, S2cTeamSync,
    ServerPacket,
};
use jx2_screens::equip_shop_panel::{self, EQUIP_SHOP_PANEL_HASH, LEGACY_EQUIP_SHOP_HASH};
use jx2_screens::host::{
    open_legacy_sprite_source, world_item_layouts, ScreenHost, LEGACY_PARTY_HUD_HASH,
};
use jx2_screens::npc_dialog_panel::is_npc_msg_sel_hash;
use jx2_ui::tree::WidgetFlags;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{load_layout_from_pak, DawnUiShell, LayoutLoader};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const LOCAL_PLAYER_ID: u32 = 1001;

fn real_vfs(include_update_c: bool) -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    let mut paks: Vec<&str> = Vec::new();
    if include_update_c {
        paks.push("update_c.pak");
    }
    paks.extend(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied());
    for pak_name in paks {
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
    }
    Arc::new(vfs)
}

fn synthetic_catalog_bytes() -> (&'static [u8], &'static [u8], &'static [u8]) {
    let shop = b"ID\tRemark\tGood_0\tGood_1\tGood_2\n3\tSynthetic Shop\t101\t102\t103\n";
    let goods = concat!(
        "ID\tTitle\tAwrdItem\tNeedSex\tNeedBody\tNeedRoute\tAwardTimes\tGlobalMsg\tExchangeMode\tTimeLimitHours\n",
        "101\tDragon Helm\t0;103;231;1\t1\t1\t2\t\t\t30028;30033\t0\n",
        "102\tPhoenix Robe\t0;100;232;1\t1\t1\t2\t\t\t30033\t24\n",
        "103\tTiger Boots\t0;101;233;1\t1\t1\t2\t\t\t30028\t0\n",
    )
    .as_bytes();
    let exchange = concat!(
        "ID\tType\tTitle\tRemark\tBaguaFlag\tSpecialOpStr\tSpecialOpDesc\tBangdingFlag\tBatchNum\tLimitTaskValue_0\tLimitTaskValue_1\tCostTaskValue_0\tLimitDesc\tCostItem_0\tCostItem_1\tCostItem_2\tCostItem_3\tCostItem_4\tCostVMoney_0\tCostVMoney_1\tCostVMoney_2\n",
        "--Header comment line\n",
        "30028\t0\tSpirit Stone\t\t\t\t\t\t5\t\t\t\tLv80+\t2;1;30368;300\t;;;\t\t\t\t\t\t\n",
        "30033\t0\tFragment Trade\t\t\t\t\t\t1\t\t\t\t\t2;1;30368;200\t2;1;30299;400\t\t\t\t1;50000\t\t\n",
    )
    .as_bytes();
    (shop, goods, exchange)
}

fn encode_s2c(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher.encode_s2c(pkt).expect("encode S2C").to_vec()
}

fn encode_c2s_raw(pkt: &C2sNotifyBig) -> Vec<u8> {
    let mut writer = PacketWriter::with_capacity(C2sNotifyBig::PACKET_SIZE);
    pkt.encode(&mut writer).expect("encode C2sNotifyBig");
    writer.into_bytes_mut().to_vec()
}

fn bind_local_player(host: &mut ScreenHost) {
    let sync_world = ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id: 1,
        region_id: RegionCoord::new(0, 0).region_id(),
        weather: 0,
        reserved: [0; 4],
    });
    let player_sync = ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id: LOCAL_PLAYER_ID,
        sex: u8::from(RoleSex::Male),
        figure: 1,
        level: 80,
        camp: 2,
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
        life: 5000,
        field_27: 0,
        mana: 2000,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 0,
        map_y: 0,
        state_flags: 0x0001,
        bag_silver: 100_000,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: "Hero".to_owned(),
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
    }));
    let session = host.world_session_mut().expect("session attached");
    assert!(session.feed_network_frame(&encode_s2c(&sync_world)));
    assert!(session.feed_network_frame(&encode_s2c(&player_sync)));
    let _ = session.drain_outbound_packets();
}

fn legacy_equip_shop_host(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let mut docs = world_item_layouts();
    {
        let borrowed = source.borrow();
        let archives = borrowed.archives();
        let pak = archives
            .iter()
            .find(|p| p.contains_hash(LEGACY_EQUIP_SHOP_HASH))
            .expect("0x6d508f6f (\\ui\\第三版\\黑店.ini) must exist in ui.pak");
        let doc = load_layout_from_pak(pak, LEGACY_EQUIP_SHOP_HASH).expect("load 0x6d508f6f");
        docs.push(equip_shop_panel::prepare_legacy_equip_shop_layout(&doc));
    }

    let mut loader = LayoutLoader::from_docs(docs);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(
        loader,
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    shell.set_sprite_dimensions(Box::new(source));

    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, vfs, None)
        .expect("attach_world_items should succeed");
    bind_local_player(&mut host);
    host
}

fn headless_equip_shop_host(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, vfs, None)
        .expect("attach_world_items should succeed");
    bind_local_player(&mut host);
    host
}

fn click_point(host: &mut ScreenHost, x: i32, y: i32, now_ms: u32, metrics: &FixedMetrics) {
    let pos = (x as f32, y as f32);
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: pos,
        },
        now_ms,
        metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: pos,
        },
        now_ms + 5,
        metrics,
    );
}

fn find_text_center(
    host: &ScreenHost,
    exact_text: &str,
    now_ms: u32,
    metrics: &FixedMetrics,
) -> (i32, i32) {
    let dl = host.draw_list(now_ms, metrics);
    let cmd = dl
        .texts()
        .find(|t| !jx2_screens::is_world_overlay_widget(t.widget) && t.text.as_ref() == exact_text)
        .unwrap_or_else(|| panic!("expected text {exact_text:?} in draw_list"));
    let center = cmd.rect.center();
    (center.x, center.y)
}

#[test]
fn protocol_s2c_doscript_and_c2s_equip_shop_exchange_roundtrip() {
    assert_eq!(S2cOpcode::DoScript as u8, 0x7a);
    assert_eq!(S2cOpcode::DoScript.name(), "S2C_DoScript");

    let mut dispatcher = ProtocolDispatcher::new();
    let pkt = ServerPacket::DoScript(S2cDoScript::new("Open([[EquipShop]], 3, [[Shop]]);"));
    let encoded = dispatcher.encode_s2c(&pkt).expect("encode 0x7a");
    assert_eq!(encoded[0], 0x7a);
    let w_len = u32::from_le_bytes([encoded[1], encoded[2], encoded[3], encoded[4]]) as usize;
    assert_eq!(w_len + 1, encoded.len());
    let decoded = dispatcher.decode_s2c(&encoded).expect("decode 0x7a");
    let mut expected_payload = jx2_data::utf8_to_tcvn3("Open([[EquipShop]], 3, [[Shop]]);");
    expected_payload.push(0);
    assert_eq!(
        decoded,
        ServerPacket::BattleReportSync(S2cBattleReportSync::new(expected_payload))
    );

    let exchange = C2sNotifyBig::equip_shop_exchange(3, 1, 30028, 2).expect("valid exchange");
    let raw = encode_c2s_raw(&exchange);
    assert_eq!(raw.len(), 10);
    assert_eq!(raw[0], 0x55);
    assert_eq!(raw[1], 0x03);
    let expected_p1: u32 = ((3 & 0x0fff) << 20) | (1 & 0x000f_ffff);
    let expected_p2: u32 = (2u32 << 16) | 30028u32;
    assert_eq!(&raw[2..6], &expected_p1.to_le_bytes());
    assert_eq!(&raw[6..10], &expected_p2.to_le_bytes());

    assert!(C2sNotifyBig::equip_shop_exchange(0x1000, 1, 1, 1).is_err());
    assert!(C2sNotifyBig::equip_shop_exchange(3, 0, 1, 1).is_err());
    assert!(C2sNotifyBig::equip_shop_exchange(3, 0x0010_0000, 1, 1).is_err());
    assert!(C2sNotifyBig::equip_shop_exchange(3, 1, 0, 1).is_err());
}

#[test]
fn doscript_parser_accepts_only_equip_shop_open_variants() {
    assert_eq!(
        parse_equip_shop_open_script("Open([[EquipShop]], 3, [[Shop]]);"),
        Some((3, "Shop".to_owned()))
    );
    assert_eq!(
        parse_equip_shop_open_script(r#"Open("EquipShop", 13, "Token, Shop")"#),
        Some((13, "Token, Shop".to_owned()))
    );
    assert_eq!(
        parse_equip_shop_open_script("open ( 'EquipShop' , 6 , 'Single Quoted' ) ;"),
        Some((6, "Single Quoted".to_owned()))
    );
    assert_eq!(
        parse_equip_shop_open_script("Open([[Other]], 3, [[X]])"),
        None
    );
    assert_eq!(
        parse_equip_shop_open_script("AddItem(2, 1, 30368, 1)"),
        None
    );
    assert_eq!(
        parse_equip_shop_open_script("Open([[EquipShop]], 4096, [[X]])"),
        None
    );
    assert_eq!(
        parse_equip_shop_open_script("Open([[EquipShop]], 3, [[X]]); DoEvil()"),
        None
    );
}

#[test]
fn equip_shop_catalog_loads_plain_and_aes_encrypted_tables() {
    // 1. Plain TSV from shiina.pak / settings_c.pak
    let plain_vfs = real_vfs(false);
    let plain_cat = EquipShopCatalog::from_vfs(&plain_vfs).expect("load plain equip_shop*.txt");
    assert!(plain_cat.shop_count() > 0);
    assert!(plain_cat.goods_count() > 0);
    assert!(plain_cat.exchange_count() > 0);
    let shop3_goods = plain_cat.shop_goods(3);
    assert!(
        !shop3_goods.is_empty(),
        "shop 3 must have goods in real PAK"
    );
    assert!(!plain_cat.good_exchanges(shop3_goods[0].id).is_empty());

    // 2. Real VFS with update_c.pak (supports AES-256-CBC overrides via xx_config.ini)
    let update_vfs = real_vfs(true);
    let update_cat =
        EquipShopCatalog::from_vfs(&update_vfs).expect("load update_c equip_shop*.txt");
    assert!(update_cat.shop_count() > 0);
    assert!(!update_cat.shop_goods(3).is_empty());
}

#[test]
fn s2c_doscript_opens_legacy_0x6d508f6f_renders_real_goods_and_emits_c2s_0x55_0x03() {
    let vfs = real_vfs(false);
    let mut host = legacy_equip_shop_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    // Open an NPC Say dialog first to verify S2C 0x7a closes npc_dialog locally.
    let say = ServerPacket::PlayerShowChat(S2cPlayerShowChat {
        msg_type: 1,
        color: 77,
        flag1: 0,
        flag2: 1,
        reserved: 0,
        msg: "Merchant Greeting|Open Token Shop".to_owned(),
        raw_msg_bytes: Box::default(),
    });
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&encode_s2c(&say)));
    host.tick(100);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| is_npc_msg_sel_hash(s.hash)));

    // Unrecognized S2C 0x28/08 script is consumed and queued as DoScriptAction::RunScript while KUiEquipShop stays closed.
    let inert = ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(8, 0, "UnrelatedLuaCall(123)"));
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&encode_s2c(&inert)));
    host.tick(120);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| equip_shop_panel::is_equip_shop_hash(s.hash)));

    // S2C 0x28/08 Open([[EquipShop]], 3, [[Shop]]) closes npc_dialog and mounts 0x6d508f6f.
    let open_shop = ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(
        8,
        0,
        "Open([[EquipShop]], 3, [[Shop]]);",
    ));
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&encode_s2c(&open_shop)));
    host.tick(140);

    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| is_npc_msg_sel_hash(s.hash)),
        "npc_dialog must close locally when KUiEquipShop opens"
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_EQUIP_SHOP_HASH),
        "expected legacy KUiEquipShop 0x6d508f6f to be mounted"
    );

    let view = host.world_session_mut().unwrap().equip_shop_view();
    assert!(view.is_open);
    assert_eq!(view.shop_id, 3);
    assert_eq!(view.title, "Shop");
    assert!(!view.page_goods.is_empty());
    let first_good = &view.page_goods[0];
    let first_ex = &first_good.exchanges[0];

    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_EQUIP_SHOP_HASH)
        .unwrap();
    for name in [
        "txtTitle",
        "btnClose",
        "btnHelp",
        "btnLimitRoute",
        "txtLimitRoute",
        "txtTips1",
        "txtTips2",
        "imgBkg",
        "listData",
        "listData_btnUp",
        "listData_btnDown",
        "listData_scrollList",
    ] {
        assert!(screen.tree.find(name).is_some(), "missing {name}");
    }
    let row0_id = screen.tree.find("listData_Row0").unwrap();
    assert_ne!(row0_id, screen.root);
    let mut overlay = jx2_ui::DrawList::default();
    equip_shop_panel::draw_equip_shop_overlay(
        screen,
        &mut overlay,
        (800, 600),
        &view,
        &Default::default(),
    );
    assert!(overlay.items.is_empty());
    let dl = host.draw_list(160, &metrics);
    assert!(dl
        .texts()
        .any(|cmd| cmd.widget == row0_id && cmd.text.as_ref() == first_good.title));

    let (ex_x, ex_y) = find_text_center(&host, &first_good.title, 160, &metrics);
    click_point(&mut host, ex_x, ex_y, 180, &metrics);

    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    let expected =
        C2sNotifyBig::equip_shop_exchange(3, first_good.good_id, first_ex.exchange_id, 1)
            .expect("expected packet");
    let matched = outbound.iter().find_map(|pkt| match pkt {
        ClientPacket::Notify(C2sNotifyEnvelope::Big(big)) => Some(*big),
        _ => None,
    });
    assert_eq!(matched, Some(expected));
    let raw = encode_c2s_raw(&matched.unwrap());
    assert_eq!(raw.len(), 10);
    assert_eq!(raw[0], 0x55);
    assert_eq!(raw[1], 0x03);

    // Esc closes KUiEquipShop locally with no C2S packet.
    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        200,
        &metrics,
    );
    assert!(!host.world_session_mut().unwrap().equip_shop_view().is_open);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| equip_shop_panel::is_equip_shop_hash(s.hash)));
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}

#[test]
fn synthetic_equip_shop_pagination_and_close_button() {
    let vfs = real_vfs(false);
    let mut host = headless_equip_shop_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    let (shop_raw, goods_raw, exchange_raw) = synthetic_catalog_bytes();
    let catalog =
        EquipShopCatalog::from_bytes(shop_raw, goods_raw, exchange_raw).expect("synthetic catalog");
    {
        let session = host.world_session_mut().unwrap();
        session.configure_equip_shop_catalog(catalog);
        assert!(session.set_equip_shop_page_size(2));
        let pkt = ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(
            8,
            0,
            "Open([[EquipShop]], 3, [[Token Shop]])",
        ));
        assert!(session.feed_network_frame(&encode_s2c(&pkt)));
    }
    host.tick(100);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == EQUIP_SHOP_PANEL_HASH));

    // Page 1 shows Dragon Helm & Phoenix Robe.
    let texts_p0: Vec<String> = host
        .draw_list(110, &metrics)
        .texts()
        .map(|t| t.text.to_string())
        .collect();
    assert!(texts_p0.iter().any(|t| t == "Dragon Helm"));
    assert!(texts_p0.iter().any(|t| t == "1/2"));

    // Footer stepper `-` must not overlap `Next` (`qty_dec_rect.x >= next_rect.x + next_rect.width + 4`).
    {
        let dl = host.draw_list(110, &metrics);
        let next_rect = dl
            .texts()
            .find(|t| !jx2_screens::is_world_overlay_widget(t.widget) && t.text.as_ref() == "Next")
            .expect("Next button text")
            .rect;
        let dec_rect = dl
            .texts()
            .find(|t| !jx2_screens::is_world_overlay_widget(t.widget) && t.text.as_ref() == "-")
            .expect("qty dec button text")
            .rect;
        assert!(
            dec_rect.x >= next_rect.x + next_rect.width + 4,
            "stepper `-` {dec_rect:?} must not overlap `Next` {next_rect:?}"
        );
    }

    // Clicking `+` then `-` updates quantity without accidentally triggering `Next` page.
    let (inc_x, inc_y) = find_text_center(&host, "+", 110, &metrics);
    click_point(&mut host, inc_x, inc_y, 112, &metrics);
    assert_eq!(host.world_session_mut().unwrap().equip_shop_view().page, 0);
    let (dec_x, dec_y) = find_text_center(&host, "-", 114, &metrics);
    click_point(&mut host, dec_x, dec_y, 116, &metrics);
    assert_eq!(host.world_session_mut().unwrap().equip_shop_view().page, 0);

    // Click Next -> Page 2 shows Tiger Boots.
    let (nx, ny) = find_text_center(&host, "Next", 110, &metrics);
    click_point(&mut host, nx, ny, 120, &metrics);
    assert_eq!(host.world_session_mut().unwrap().equip_shop_view().page, 1);
    let texts_p1: Vec<String> = host
        .draw_list(130, &metrics)
        .texts()
        .map(|t| t.text.to_string())
        .collect();
    assert!(texts_p1.iter().any(|t| t == "Tiger Boots"));
    assert!(texts_p1.iter().any(|t| t == "2/2"));

    // Click Exchange on Tiger Boots (good_id=103, exchange_id=30028, count=1).
    let (ex_x, ex_y) = find_text_center(&host, "Exchange", 130, &metrics);
    click_point(&mut host, ex_x, ex_y, 140, &metrics);
    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(
        outbound,
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Big(
            C2sNotifyBig::equip_shop_exchange(3, 103, 30028, 1).unwrap()
        ))]
    );

    // Click Prev -> back to Page 1.
    let (px, py) = find_text_center(&host, "Prev", 150, &metrics);
    click_point(&mut host, px, py, 160, &metrics);
    assert_eq!(host.world_session_mut().unwrap().equip_shop_view().page, 0);

    // Click Close button -> closes locally without emitting C2S.
    let (cx, cy) = find_text_center(&host, "Close", 170, &metrics);
    click_point(&mut host, cx, cy, 180, &metrics);
    assert!(!host.world_session_mut().unwrap().equip_shop_view().is_open);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}

fn party_snapshot_s2c(leader_dw_id: u32, members: &[(u32, u8, &str)]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&leader_dw_id.to_le_bytes());
    body.extend_from_slice(&(members.len() as u32).to_le_bytes());
    body.push(0); // loot_mode = Individual
    for idx in 0..8 {
        let id = members.get(idx).map_or(0, |m| m.0);
        body.extend_from_slice(&id.to_le_bytes());
    }
    for idx in 0..8 {
        body.push(u8::from(idx < members.len()));
    }
    for idx in 0..8 {
        body.push(u8::from(idx < members.len()));
    }
    for idx in 0..8 {
        body.push(u8::from(idx < members.len()));
    }
    for idx in 0..8 {
        let route = members.get(idx).map_or(0, |m| m.1);
        body.push(route);
    }
    for (_, _, name) in members {
        let mut slot = [0u8; 21];
        let bytes = name.as_bytes();
        let copy_len = bytes.len().min(slot.len() - 1);
        slot[..copy_len].copy_from_slice(&bytes[..copy_len]);
        body.extend_from_slice(&slot);
    }
    encode_s2c(&ServerPacket::TeamSync(S2cTeamSync::new(5, body)))
}

fn party_hud_is_hidden(host: &ScreenHost) -> bool {
    let hud = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_PARTY_HUD_HASH)
        .expect("legacy Party HUD 0x0fd376e4 must be mounted");
    hud.tree
        .widget(hud.root)
        .expect("Party HUD root widget")
        .flags
        .contains(WidgetFlags::HIDDEN)
}

#[test]
fn equip_shop_hides_and_restores_legacy_party_hud() {
    let vfs = real_vfs(false);
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let mut docs = world_item_layouts();
    {
        let borrowed = source.borrow();
        let archives = borrowed.archives();
        let equip_pak = archives
            .iter()
            .find(|p| p.contains_hash(LEGACY_EQUIP_SHOP_HASH))
            .expect("0x6d508f6f (\\ui\\第三版\\黑店.ini) must exist in ui.pak");
        let equip_doc =
            load_layout_from_pak(equip_pak, LEGACY_EQUIP_SHOP_HASH).expect("load 0x6d508f6f");
        docs.push(equip_shop_panel::prepare_legacy_equip_shop_layout(
            &equip_doc,
        ));

        let party_pak = archives
            .iter()
            .find(|p| p.contains_hash(LEGACY_PARTY_HUD_HASH))
            .expect("0x0fd376e4 (Party HUD) must exist in ui.pak");
        let party_doc =
            load_layout_from_pak(party_pak, LEGACY_PARTY_HUD_HASH).expect("load 0x0fd376e4");
        docs.push(party_doc);
    }

    let mut loader = LayoutLoader::from_docs(docs);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(
        loader,
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    shell.set_sprite_dimensions(Box::new(source));
    assert!(
        shell.open_full(LEGACY_PARTY_HUD_HASH, false, false),
        "LEGACY_PARTY_HUD_HASH 0x0fd376e4 must mount"
    );

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items should succeed");
    bind_local_player(&mut host);

    let metrics = FixedMetrics { per_char: 8 };
    let snapshot = party_snapshot_s2c(
        LOCAL_PLAYER_ID,
        &[(LOCAL_PLAYER_ID, 2, "Hero"), (2002, 3, "Ally")],
    );
    {
        let session = host.world_session_mut().unwrap();
        assert!(session.feed_network_frame(&snapshot));
        let _ = session.drain_outbound_packets();
    }
    host.tick(100);

    assert!(
        !party_hud_is_hidden(&host),
        "Party HUD 0x0fd376e4 must be visible with active party members before KUiEquipShop opens"
    );

    let open_shop = ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(
        8,
        0,
        "Open([[EquipShop]], 3, [[Shop]])",
    ));
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&encode_s2c(&open_shop)));
    host.tick(120);

    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_EQUIP_SHOP_HASH),
        "KUiEquipShop 0x6d508f6f must mount after S2C 0x7a"
    );
    assert!(
        party_hud_is_hidden(&host),
        "Party HUD 0x0fd376e4 must become WidgetFlags::HIDDEN while KUiEquipShop is open"
    );

    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        140,
        &metrics,
    );

    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| equip_shop_panel::is_equip_shop_hash(s.hash)),
        "Escape must close KUiEquipShop"
    );
    assert!(
        !party_hud_is_hidden(&host),
        "Party HUD 0x0fd376e4 must become visible again when Escape closes KUiEquipShop"
    );
}
