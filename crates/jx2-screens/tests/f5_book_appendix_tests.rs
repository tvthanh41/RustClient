use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_item::{ItemCatalog, ItemKey, ROOM_EQUIP};
use jx2_protocol::npc::S2cSyncWorld;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ItemGridCoord, ProtocolDispatcher, S2cItemSync, ServerPacket};
use jx2_screens::host::{
    bind_legacy_quickbar_widgets, compose_legacy_f5_layout_with_tabs,
    prepare_legacy_quickbar_layout, prepare_legacy_select_skill_level_layout, world_item_layouts,
    ScreenHost, LEGACY_F5_BOOK_HASH, LEGACY_F5_FRAME_HASH, LEGACY_F5_LIVE_SKILL_HASH,
    LEGACY_QUICKBAR_HASH, LEGACY_SELECT_SKILL_LEVEL_HASH,
};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    parse_layout, DawnUiShell, LayoutLoader, PointI, RectI, SpriteKey, WidgetFlags, WidgetId,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, SkillDef, WorldSimulation};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const F5_INFO_HASH: u32 = 0x4A58_3524;

fn pak_vfs(pak_names: &[&str]) -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in pak_names {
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

fn legacy_f5_archives() -> Vec<PakArchive> {
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    vec![
        PakArchive::open(data_dir.join("shiina.pak")).unwrap(),
        PakArchive::open(data_dir.join("update_c.pak")).unwrap(),
        PakArchive::open(data_dir.join("ui.pak")).unwrap(),
    ]
}

fn setup_book_host() -> (Arc<VirtualFileSystem>, ScreenHost) {
    let vfs = pak_vfs(&[
        "shiina.pak",
        "update_c.pak",
        "settings_c.pak",
        "settings.pak",
        "ui.pak",
        "image.pak",
        "uimage.pak",
    ]);
    let archives = legacy_f5_archives();
    let frame_doc = LayoutLoader::from_archive_hashes(&[LEGACY_F5_FRAME_HASH], &archives)
        .unwrap()
        .by_hash(LEGACY_F5_FRAME_HASH)
        .unwrap()
        .clone();
    let pad_doc = LayoutLoader::from_archive_hashes(&[0xf2ac_33c8], &archives)
        .unwrap()
        .by_hash(0xf2ac_33c8)
        .unwrap()
        .clone();
    let jump_doc = LayoutLoader::from_archive_hashes(&[0xedd1_0ced], &archives)
        .unwrap()
        .by_hash(0xedd1_0ced)
        .unwrap()
        .clone();
    let qb_doc = LayoutLoader::from_archive_hashes(&[LEGACY_QUICKBAR_HASH], &archives)
        .unwrap()
        .by_hash(LEGACY_QUICKBAR_HASH)
        .unwrap()
        .clone();
    let live_doc = LayoutLoader::from_archive_hashes(&[LEGACY_F5_LIVE_SKILL_HASH], &archives)
        .unwrap()
        .by_hash(LEGACY_F5_LIVE_SKILL_HASH)
        .unwrap()
        .clone();
    let book_doc = LayoutLoader::from_archive_hashes(&[LEGACY_F5_BOOK_HASH], &archives)
        .unwrap()
        .by_hash(LEGACY_F5_BOOK_HASH)
        .unwrap()
        .clone();
    let picker_doc =
        LayoutLoader::from_archive_hashes(&[LEGACY_SELECT_SKILL_LEVEL_HASH], &archives)
            .unwrap()
            .by_hash(LEGACY_SELECT_SKILL_LEVEL_HASH)
            .unwrap()
            .clone();

    let mut docs = world_item_layouts();
    docs.push(compose_legacy_f5_layout_with_tabs(
        &frame_doc,
        &pad_doc,
        Some(&jump_doc),
        [Some(&live_doc), Some(&book_doc), Some(&book_doc)],
    ));
    docs.push(prepare_legacy_select_skill_level_layout(&picker_doc));
    docs.push(prepare_legacy_quickbar_layout(&qb_doc));

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_QUICKBAR_HASH));
    if let Some(qb_screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
    {
        bind_legacy_quickbar_widgets(qb_screen, |_| true);
    }

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items should succeed");
    host.attach_legacy_f5_assets(&archives);

    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 80,
            camp: 11,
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
            name: "Hero".to_string(),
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
        })),
    );
    (vfs, host)
}

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    let session = host
        .world_session_mut()
        .expect("world session must be attached");
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly"
    );
}

fn feed_learned_skill_raw(host: &mut ScreenHost, skill_id: u16, level: u16) {
    let mut frame = [0x32u8, 3, 0, 0, 0, 0];
    frame[2..4].copy_from_slice(&skill_id.to_le_bytes());
    frame[4..6].copy_from_slice(&level.to_le_bytes());
    let session = host
        .world_session_mut()
        .expect("world session must be attached");
    assert!(
        session.feed_network_frame(&frame),
        "0x32/3 frame must apply cleanly"
    );
}

#[allow(clippy::too_many_arguments)]
fn make_book_sync(
    item_id: u32,
    detail: u8,
    particular: u16,
    practice: u32,
    level: u8,
    affinities: [u8; 4],
    book_skill_level: u8,
    slots: [u16; 4],
    equip_slot: u8,
) -> S2cItemSync {
    let mut pkt = S2cItemSync::new(
        item_id,
        0,
        detail,
        particular,
        practice,
        level,
        ItemGridCoord::new(ROOM_EQUIP, 0, equip_slot),
    );
    pkt.magic_level = [
        u16::from_le_bytes([affinities[0], affinities[1]]),
        u16::from_le_bytes([affinities[2], affinities[3]]),
        u16::from_le_bytes([4, book_skill_level]),
    ];
    pkt.max_durability = slots[0];
    pkt.cur_durability = slots[1];
    pkt.stack_count = slots[2];
    pkt.max_stack_count = slots[3];
    pkt
}

fn key_down(code: KeyCode) -> InputEvent {
    InputEvent::KeyDown {
        code,
        is_repeat: false,
    }
}

fn click(host: &mut ScreenHost, pt: PointI, t: u32, metrics: &FixedMetrics) {
    let pos = (pt.x as f32, pt.y as f32);
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: pos,
        },
        t,
        metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: pos,
        },
        t + 2,
        metrics,
    );
}

fn move_mouse(host: &mut ScreenHost, pt: PointI, t: u32, metrics: &FixedMetrics) {
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: (pt.x as f32, pt.y as f32),
            physical: (f64::from(pt.x), f64::from(pt.y)),
        },
        t,
        metrics,
    );
}

fn f5_widget_id_and_rect(host: &ScreenHost, name: &str) -> (WidgetId, RectI) {
    let f5 = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
        .expect("F5 must be open");
    let id = f5
        .tree
        .find(name)
        .unwrap_or_else(|| panic!("widget {name} missing"));
    let rect = f5.tree.widget(id).unwrap().absolute;
    (id, rect)
}

fn open_f5_and_select_tab(host: &mut ScreenHost, tab: usize, t: u32, metrics: &FixedMetrics) {
    if !host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_F5_FRAME_HASH)
    {
        assert_eq!(
            host.handle_input(&key_down(KeyCode::F5), t, metrics).opened,
            Some(LEGACY_F5_FRAME_HASH)
        );
    }
    let (_, btn_rect) = f5_widget_id_and_rect(host, &format!("BtnInfoPad_{tab}"));
    click(host, btn_rect.center(), t + 2, metrics);
}

fn first_four_jue_particulars(catalog: &ItemCatalog) -> [u16; 4] {
    let mut found = Vec::new();
    for p in 1u16..=500 {
        if let Some(tpl) = catalog.get(ItemKey {
            genre: 2,
            detail: 6,
            particular: p,
        }) {
            if tpl.addenda_id().is_some_and(|id| id > 0)
                && tpl.resource_path().is_some_and(|path| !path.is_empty())
            {
                found.push(p);
                if found.len() == 4 {
                    break;
                }
            }
        }
    }
    assert_eq!(found.len(), 4, "must find 4 valid yếu quyết in jue.txt");
    [found[0], found[1], found[2], found[3]]
}

#[test]
fn tab2_book_renders_0_1_3_4_appendices_and_scrolls_via_buttons_and_wheel() {
    let (_vfs, mut host) = setup_book_host();
    let metrics = FixedMetrics { per_char: 7 };
    let slots_4 = first_four_jue_particulars(host.world_session().unwrap().item_catalog().unwrap());

    open_f5_and_select_tab(&mut host, 2, 10, &metrics);

    let img_backs: Vec<WidgetId> = (0..3)
        .map(|i| f5_widget_id_and_rect(&host, &format!("TabPage_2_ImgKeyBack_{i}")).0)
        .collect();
    let img_keys: Vec<WidgetId> = (0..3)
        .map(|i| f5_widget_id_and_rect(&host, &format!("TabPage_2_ImgKey_{i}")).0)
        .collect();
    let txt_describs: Vec<(WidgetId, RectI)> = (0..3)
        .map(|i| f5_widget_id_and_rect(&host, &format!("TabPage_2_TxtDescrib_{i}")))
        .collect();
    let (list_article_id, _) = f5_widget_id_and_rect(&host, "TabPage_2_ListArticle");
    let (_, btn_up_rect) = f5_widget_id_and_rect(&host, "TabPage_2_BtnUp");
    let (_, btn_down_rect) = f5_widget_id_and_rect(&host, "TabPage_2_BtnDown");

    // 0 socketed yếu quyết: ImgKeyBack_0..2 visible, ListArticle hidden, 0 ImgKey/TxtDescrib items.
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9101,
            0x6b,
            1,
            50,
            5,
            [90, 90, 90, 90],
            0,
            [0, 0, 0, 0],
            11,
        ))),
    );
    host.tick(20);
    let draw0 = host.draw_list(21, &metrics);
    for &back_id in &img_backs {
        assert!(draw0.quads().any(|q| q.widget == back_id));
    }
    assert!(!draw0.texts().any(|t| t.widget == list_article_id));
    for i in 0..3 {
        assert!(!draw0.quads().any(|q| q.widget == img_keys[i]));
        assert!(!draw0.texts().any(|t| t.widget == txt_describs[i].0));
    }

    // 1 socketed yếu quyết: slot 0 populated, slots 1..2 empty.
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9101,
            0x6b,
            1,
            50,
            5,
            [90, 90, 90, 90],
            0,
            [slots_4[0], 0, 0, 0],
            11,
        ))),
    );
    let draw1 = host.draw_list(25, &metrics);
    assert!(draw1
        .quads()
        .any(|q| q.widget == img_keys[0] && q.key != SpriteKey::SOLID));
    assert!(draw1
        .texts()
        .any(|t| t.widget == txt_describs[0].0 && t.multiline && !t.text.is_empty()));
    for i in 1..3 {
        assert!(!draw1.quads().any(|q| q.widget == img_keys[i]));
        assert!(!draw1.texts().any(|t| t.widget == txt_describs[i].0));
    }

    // 3 socketed yếu quyết: all 3 slots populated; BtnDown is a no-op.
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9101,
            0x6b,
            1,
            50,
            5,
            [90, 90, 90, 90],
            0,
            [slots_4[0], slots_4[1], slots_4[2], 0],
            11,
        ))),
    );
    let draw3 = host.draw_list(30, &metrics);
    for i in 0..3 {
        assert!(draw3
            .quads()
            .any(|q| q.widget == img_keys[i] && q.key != SpriteKey::SOLID));
        assert!(draw3
            .texts()
            .any(|t| t.widget == txt_describs[i].0 && t.multiline && !t.text.is_empty()));
    }
    let slot0_before = draw3
        .texts()
        .find(|t| t.widget == txt_describs[0].0)
        .unwrap()
        .text
        .clone();
    click(&mut host, btn_down_rect.center(), 35, &metrics);
    let draw3_after = host.draw_list(40, &metrics);
    assert_eq!(
        draw3_after
            .texts()
            .find(|t| t.widget == txt_describs[0].0)
            .unwrap()
            .text,
        slot0_before
    );

    // 4 socketed yếu quyết: resolve exact descriptions from EquippedBookView.
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9101,
            0x6b,
            1,
            50,
            5,
            [90, 90, 90, 90],
            0,
            slots_4,
            11,
        ))),
    );
    let expected_descs: Vec<String> = host
        .world_session()
        .unwrap()
        .equipped_book_view(11)
        .unwrap()
        .appendices
        .into_iter()
        .map(|a| a.description)
        .collect();
    assert_eq!(expected_descs.len(), 4);

    let draw4_top = host.draw_list(45, &metrics);
    for i in 0..3 {
        let drawn = draw4_top
            .texts()
            .find(|t| t.widget == txt_describs[i].0)
            .expect("slot must draw description");
        assert_eq!(drawn.text.as_ref(), expected_descs[i]);
        assert!(drawn.multiline);
        assert_eq!(drawn.scissor.intersect(&txt_describs[i].1), drawn.scissor);
    }

    // Click BtnDown -> reveals appendices[1..4].
    click(&mut host, btn_down_rect.center(), 50, &metrics);
    let draw4_down = host.draw_list(55, &metrics);
    for i in 0..3 {
        let drawn = draw4_down
            .texts()
            .find(|t| t.widget == txt_describs[i].0)
            .expect("scrolled slot must draw description");
        assert_eq!(drawn.text.as_ref(), expected_descs[i + 1]);
    }

    // Click BtnUp -> returns to appendices[0..3].
    click(&mut host, btn_up_rect.center(), 60, &metrics);
    let draw4_up = host.draw_list(65, &metrics);
    assert_eq!(
        draw4_up
            .texts()
            .find(|t| t.widget == txt_describs[0].0)
            .unwrap()
            .text
            .as_ref(),
        expected_descs[0]
    );

    // Mouse-wheel over appendix region scrolls down & back up.
    move_mouse(&mut host, txt_describs[1].1.center(), 70, &metrics);
    let wheel_down = host.handle_input(
        &InputEvent::MouseWheel {
            delta_x: 0.0,
            delta_y: -1.0,
        },
        72,
        &metrics,
    );
    assert!(wheel_down.consumed && wheel_down.redraw);
    let draw4_wheel_down = host.draw_list(74, &metrics);
    assert_eq!(
        draw4_wheel_down
            .texts()
            .find(|t| t.widget == txt_describs[2].0)
            .unwrap()
            .text
            .as_ref(),
        expected_descs[3]
    );

    let wheel_up = host.handle_input(
        &InputEvent::MouseWheel {
            delta_x: 0.0,
            delta_y: 1.0,
        },
        76,
        &metrics,
    );
    assert!(wheel_up.consumed && wheel_up.redraw);
    let draw4_wheel_up = host.draw_list(78, &metrics);
    assert_eq!(
        draw4_wheel_up
            .texts()
            .find(|t| t.widget == txt_describs[0].0)
            .unwrap()
            .text
            .as_ref(),
        expected_descs[0]
    );
}

#[test]
fn tab3_subbook_article_mode_vs_appendix_mode_and_scrolling() {
    let (_vfs, mut host) = setup_book_host();
    let metrics = FixedMetrics { per_char: 7 };

    let (empty_article_p, article_p, slots_4) = {
        let cat = host.world_session().unwrap().item_catalog().unwrap();
        let mut empty_p = None;
        let mut art_p = None;
        for p in 1u16..=500 {
            if let Some(tpl) = cat.get(ItemKey {
                genre: 0,
                detail: 0x70,
                particular: p,
            }) {
                if tpl.sub_book_article().is_none() && empty_p.is_none() {
                    empty_p = Some(p);
                } else if tpl.sub_book_article().is_some() && art_p.is_none() {
                    art_p = Some(p);
                }
            }
        }
        (
            empty_p.expect("empty col[29] subbook"),
            art_p.expect("non-empty col[29] subbook"),
            first_four_jue_particulars(cat),
        )
    };

    open_f5_and_select_tab(&mut host, 3, 10, &metrics);
    let img_backs: Vec<WidgetId> = (0..3)
        .map(|i| f5_widget_id_and_rect(&host, &format!("TabPage_3_ImgKeyBack_{i}")).0)
        .collect();
    let img_keys: Vec<WidgetId> = (0..3)
        .map(|i| f5_widget_id_and_rect(&host, &format!("TabPage_3_ImgKey_{i}")).0)
        .collect();
    let txt_describs: Vec<WidgetId> = (0..3)
        .map(|i| f5_widget_id_and_rect(&host, &format!("TabPage_3_TxtDescrib_{i}")).0)
        .collect();
    let (list_article_id, list_article_rect) =
        f5_widget_id_and_rect(&host, "TabPage_3_ListArticle");
    let (_, btn_up_rect) = f5_widget_id_and_rect(&host, "TabPage_3_BtnUp");
    let (_, btn_down_rect) = f5_widget_id_and_rect(&host, "TabPage_3_BtnDown");

    // 1. Sub-Book with empty col[29]: behaves identically to Tab 2 Appendix mode.
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9201,
            0x70,
            empty_article_p,
            25,
            3,
            [80, 80, 80, 80],
            0,
            slots_4,
            9,
        ))),
    );
    host.tick(20);
    let draw_app = host.draw_list(21, &metrics);
    for i in 0..3 {
        assert!(draw_app.quads().any(|q| q.widget == img_backs[i]));
        assert!(draw_app.quads().any(|q| q.widget == img_keys[i]));
        assert!(draw_app.texts().any(|t| t.widget == txt_describs[i]));
    }
    assert!(!draw_app.texts().any(|t| t.widget == list_article_id));

    // 2. Sub-Book with non-empty col[29]: hides ImgKeyBack/ImgKey/TxtDescrib and renders ListArticle.
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9201,
            0x70,
            article_p,
            25,
            3,
            [80, 80, 80, 80],
            0,
            slots_4,
            9,
        ))),
    );
    host.tick(30);
    {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .unwrap();
        for &back_id in &img_backs {
            assert!(f5
                .tree
                .widget(back_id)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN));
        }
        assert!(!f5
            .tree
            .widget(list_article_id)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
    }
    let draw_art_top = host.draw_list(32, &metrics);
    for i in 0..3 {
        assert!(!draw_art_top.quads().any(|q| q.widget == img_backs[i]));
        assert!(!draw_art_top.quads().any(|q| q.widget == img_keys[i]));
        assert!(!draw_art_top.texts().any(|t| t.widget == txt_describs[i]));
    }
    let top_lines: Vec<String> = draw_art_top
        .texts()
        .filter(|t| t.widget == list_article_id)
        .map(|t| t.text.to_string())
        .collect();
    assert!(
        !top_lines.is_empty(),
        "ListArticle must render wrapped article lines"
    );

    // Scroll down via BtnDown and wheel, then back up via BtnUp.
    click(&mut host, btn_down_rect.center(), 35, &metrics);
    let draw_art_down = host.draw_list(38, &metrics);
    let down_lines: Vec<String> = draw_art_down
        .texts()
        .filter(|t| t.widget == list_article_id)
        .map(|t| t.text.to_string())
        .collect();
    assert_ne!(
        down_lines, top_lines,
        "BtnDown must advance ListArticle scroll offset"
    );

    move_mouse(&mut host, list_article_rect.center(), 40, &metrics);
    let wheel_down = host.handle_input(
        &InputEvent::MouseWheel {
            delta_x: 0.0,
            delta_y: -1.0,
        },
        42,
        &metrics,
    );
    assert!(wheel_down.consumed);
    let draw_art_down2 = host.draw_list(44, &metrics);
    let down2_lines: Vec<String> = draw_art_down2
        .texts()
        .filter(|t| t.widget == list_article_id)
        .map(|t| t.text.to_string())
        .collect();
    assert_ne!(down2_lines, down_lines);

    click(&mut host, btn_up_rect.center(), 46, &metrics);
    click(&mut host, btn_up_rect.center(), 50, &metrics);
    let draw_art_back = host.draw_list(54, &metrics);
    let back_lines: Vec<String> = draw_art_back
        .texts()
        .filter(|t| t.widget == list_article_id)
        .map(|t| t.text.to_string())
        .collect();
    assert_eq!(back_lines, top_lines);
}

#[test]
fn book_objskill_renders_icon_level_hover_and_opens_level_picker_only_when_active_learned() {
    let (_vfs, mut host) = setup_book_host();
    let metrics = FixedMetrics { per_char: 7 };

    // Find an active book skill (`miji_skill_id > 0` and `skill_type % 100 != 3`).
    let (active_book_p, active_skill_id) = {
        let session = host.world_session().unwrap();
        let cat = session.item_catalog().unwrap();
        (1u16..=500)
            .find_map(|p| {
                let tpl = cat.get(ItemKey {
                    genre: 0,
                    detail: 0x6b,
                    particular: p,
                })?;
                let sid = tpl.miji_skill_id().and_then(|id| u16::try_from(id).ok())?;
                let def = session.sim.world.skills.get(sid)?;
                (sid > 0 && def.skill_type % 100 != 3).then_some((p, sid))
            })
            .expect("must find Main Book with active miji_skill_id")
    };
    let active_skill_name = host
        .world_session()
        .unwrap()
        .sim
        .world
        .skills
        .display_name(active_skill_id)
        .unwrap_or("")
        .to_string();

    feed_learned_skill_raw(&mut host, active_skill_id, 5);
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9301,
            0x6b,
            active_book_p,
            50,
            5,
            [90, 90, 90, 90],
            5,
            [0, 0, 0, 0],
            11,
        ))),
    );

    open_f5_and_select_tab(&mut host, 2, 10, &metrics);
    let (obj_skill_id, obj_skill_rect) = f5_widget_id_and_rect(&host, "TabPage_2_ObjSkill");

    let draw_book = host.draw_list(20, &metrics);
    assert!(
        draw_book
            .quads()
            .any(|q| q.widget == obj_skill_id && q.key != SpriteKey::SOLID),
        "ObjSkill must render skill .spr icon"
    );
    assert!(
        draw_book
            .texts()
            .any(|t| t.widget == obj_skill_id && t.text.as_ref() == "5"),
        "ObjSkill must render effective level badge '5'"
    );

    // Hover ObjSkill -> renders skill tooltip.
    move_mouse(&mut host, obj_skill_rect.center(), 25, &metrics);
    let draw_hover = host.draw_list(26, &metrics);
    assert!(
        draw_hover
            .texts()
            .any(|t| t.text.contains(&active_skill_name) || t.text.contains("Luyện đến: cấp 5")),
        "hovering ObjSkill must render skill tooltip"
    );

    // Click ObjSkill -> opens KUiSelectSkillLevel (0xbf2403f6).
    click(&mut host, obj_skill_rect.center(), 30, &metrics);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH),
        "clicking active learned ObjSkill must open KUiSelectSkillLevel (0xbf2403f6)"
    );
    // Close picker via Esc.
    let _ = host.handle_input(&key_down(KeyCode::Escape), 35, &metrics);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH));

    // Passive skill (skill_type == 3) on Tab 3 ObjSkill must NOT open KUiSelectSkillLevel.
    let (passive_book_p, passive_skill_id) = {
        let session = host.world_session().unwrap();
        let cat = session.item_catalog().unwrap();
        (1u16..=500)
            .find_map(|p| {
                let tpl = cat.get(ItemKey {
                    genre: 0,
                    detail: 0x70,
                    particular: p,
                })?;
                let sid = tpl.miji_skill_id().and_then(|id| u16::try_from(id).ok())?;
                (sid > 0).then_some((p, sid))
            })
            .expect("must find Sub-Book with miji_skill_id")
    };
    host.world_session_mut()
        .unwrap()
        .sim
        .world
        .skills
        .insert(SkillDef {
            id: passive_skill_id,
            skill_type: 3,
            style1: 0,
            route: 0,
            max_level: 10,
            max_expand_level: 10,
        });
    feed_learned_skill_raw(&mut host, passive_skill_id, 4);
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9302,
            0x70,
            passive_book_p,
            10,
            1,
            [90, 90, 90, 90],
            4,
            [0, 0, 0, 0],
            9,
        ))),
    );
    open_f5_and_select_tab(&mut host, 3, 40, &metrics);
    let (_, tab3_obj_skill_rect) = f5_widget_id_and_rect(&host, "TabPage_3_ObjSkill");
    click(&mut host, tab3_obj_skill_rect.center(), 45, &metrics);
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH),
        "passive ObjSkill (skill_type == 3) must not open KUiSelectSkillLevel"
    );
}

#[test]
fn book_txtdescrib_hover_renders_unclipped_kmouseover_tooltip() {
    let (_vfs, mut host) = setup_book_host();
    let metrics = FixedMetrics { per_char: 7 };
    let slots_4 = first_four_jue_particulars(host.world_session().unwrap().item_catalog().unwrap());

    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9401,
            0x6b,
            1,
            50,
            5,
            [90, 90, 90, 90],
            0,
            [slots_4[0], 0, 0, 0],
            11,
        ))),
    );
    let expected_desc = host
        .world_session()
        .unwrap()
        .equipped_book_view(11)
        .unwrap()
        .appendices[0]
        .description
        .clone();
    assert!(!expected_desc.is_empty());

    open_f5_and_select_tab(&mut host, 2, 10, &metrics);
    let (txt0_id, txt0_rect) = f5_widget_id_and_rect(&host, "TabPage_2_TxtDescrib_0");
    let (_, obj_secret_rect) = f5_widget_id_and_rect(&host, "TabPage_2_ObjSecret");

    move_mouse(&mut host, txt0_rect.center(), 20, &metrics);
    let draw_hover = host.draw_list(22, &metrics);
    let tooltip_cmd = draw_hover
        .texts()
        .find(|t| t.widget != txt0_id && t.text.as_ref() == expected_desc)
        .expect("hovering TxtDescrib_0 must render KMouseOver tooltip");
    assert_ne!(
        tooltip_cmd.scissor.intersect(&txt0_rect),
        tooltip_cmd.scissor,
        "KMouseOver tooltip must not be clipped to TxtDescrib_0 bounds"
    );

    // Moving away clears the tooltip.
    move_mouse(&mut host, obj_secret_rect.center(), 25, &metrics);
    let draw_away = host.draw_list(26, &metrics);
    assert!(!draw_away
        .texts()
        .any(|t| t.widget != txt0_id && t.text.as_ref() == expected_desc));
}

#[test]
fn book_progress_uses_book_level_up_ratio_and_level_100_fallback() {
    let (_vfs, mut host) = setup_book_host();
    let metrics = FixedMetrics { per_char: 7 };

    open_f5_and_select_tab(&mut host, 2, 10, &metrics);
    let (txt_prog_id, _) = f5_widget_id_and_rect(&host, "TabPage_2_TxtProgress");
    let (prog_id, prog_rect) = f5_widget_id_and_rect(&host, "TabPage_2_Progress");

    // Level 5 (particular = 1 -> next = 100 in book_level_up.txt), practice = 50 -> 50/100 (0.5 width).
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9501,
            0x6b,
            1,
            50,
            5,
            [90, 90, 90, 90],
            0,
            [0, 0, 0, 0],
            11,
        ))),
    );
    let draw_mid = host.draw_list(20, &metrics);
    assert!(draw_mid
        .texts()
        .any(|t| t.widget == txt_prog_id && t.text.as_ref() == "Mức luyện: 50/100"));
    let fill_mid = draw_mid
        .quads()
        .filter(|q| {
            q.widget == prog_id && q.dst.height == prog_rect.height && q.dst.width < prog_rect.width
        })
        .max_by_key(|q| q.dst.width)
        .expect("half-filled Progress quad must exist");
    assert_eq!(
        fill_mid.dst.width,
        ((prog_rect.width as f32) * 0.5).round() as i32
    );

    // Level 100 (next == 0): fallback ratio = 100/100 = 1.0 (full width fill quad).
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9501,
            0x6b,
            1,
            0,
            100,
            [90, 90, 90, 90],
            0,
            [0, 0, 0, 0],
            11,
        ))),
    );
    let draw_max = host.draw_list(25, &metrics);
    assert!(draw_max
        .texts()
        .any(|t| t.widget == txt_prog_id && t.text.as_ref() == "Mức luyện: 0/0"));
    assert!(
        draw_max.quads().any(|q| q.widget == prog_id
            && q.tint == [86, 178, 108, 235]
            && q.dst.width == prog_rect.width),
        "level 100 must fill full Progress bar via level/100 fallback"
    );
}

fn scrollbar_state(host: &ScreenHost, bar_name: &str) -> (i32, i32, i32, i32, bool, RectI, RectI) {
    let f5 = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
        .expect("F5 must be open");
    let bar_id = f5.tree.find(bar_name).expect("scrollbar missing");
    let btn_name = format!("{bar_name}_Btn");
    let btn_id = f5.tree.find(&btn_name).expect("scrollbar thumb missing");
    let bar_rect = f5.tree.widget(bar_id).unwrap().absolute;
    let btn_widget = f5.tree.widget(btn_id).unwrap();
    let spec = jx2_ui::widgets::scroll::scroll_bar_spec(&f5.tree, bar_id).unwrap();
    let model = f5.scrolls().model(bar_id).unwrap();
    (
        model.pos,
        spec.max,
        spec.slide_begin,
        spec.slide_end,
        btn_widget.flags.contains(WidgetFlags::HIDDEN),
        bar_rect,
        btn_widget.absolute,
    )
}

#[test]
fn tab2_scrollbar_thumb_visibility_position_track_click_and_drag() {
    let (_vfs, mut host) = setup_book_host();
    let metrics = FixedMetrics { per_char: 7 };
    let slots_4 = first_four_jue_particulars(host.world_session().unwrap().item_catalog().unwrap());

    open_f5_and_select_tab(&mut host, 2, 10, &metrics);
    let txt0_id = f5_widget_id_and_rect(&host, "TabPage_2_TxtDescrib_0").0;
    let btn2_id = f5_widget_id_and_rect(&host, "TabPage_2_Scroll_Btn").0;

    // 3 socketed yếu quyết (max_scroll == 0): thumb must be hidden.
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9601,
            0x6b,
            1,
            50,
            5,
            [90, 90, 90, 90],
            0,
            [slots_4[0], slots_4[1], slots_4[2], 0],
            11,
        ))),
    );
    host.tick(20);
    let (pos3, max3, _, _, hidden3, _, _) = scrollbar_state(&host, "TabPage_2_Scroll");
    assert_eq!((pos3, max3, hidden3), (0, 0, true));
    let draw3 = host.draw_list(21, &metrics);
    assert!(!draw3.quads().any(|q| q.widget == btn2_id));

    // 4 socketed yếu quyết (max_scroll == 1): thumb visible and centered at slide_begin.
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9601,
            0x6b,
            1,
            50,
            5,
            [90, 90, 90, 90],
            0,
            slots_4,
            11,
        ))),
    );
    host.tick(30);
    let expected_descs: Vec<String> = host
        .world_session()
        .unwrap()
        .equipped_book_view(11)
        .unwrap()
        .appendices
        .into_iter()
        .map(|a| a.description)
        .collect();
    let (pos4, max4, slide_begin, slide_end, hidden4, bar_rect, thumb_rect) =
        scrollbar_state(&host, "TabPage_2_Scroll");
    assert_eq!((pos4, max4, hidden4), (0, 1, false));
    assert_eq!(
        thumb_rect.y + thumb_rect.height / 2,
        bar_rect.y + slide_begin
    );

    // Track click below thumb scrolls down to pos=1, moves thumb to slide_end, updates TxtDescrib.
    let bottom_track = PointI::new(bar_rect.center().x, bar_rect.bottom() - 4);
    click(&mut host, bottom_track, 40, &metrics);
    let (pos_down, _, _, _, _, _, thumb_down) = scrollbar_state(&host, "TabPage_2_Scroll");
    assert_eq!(pos_down, 1);
    assert_eq!(thumb_down.y + thumb_down.height / 2, bar_rect.y + slide_end);
    let draw_down = host.draw_list(45, &metrics);
    assert_eq!(
        draw_down
            .texts()
            .find(|t| t.widget == txt0_id)
            .unwrap()
            .text
            .as_ref(),
        expected_descs[1]
    );

    // Track click above thumb scrolls back to pos=0.
    let top_track = PointI::new(bar_rect.center().x, bar_rect.y + 4);
    click(&mut host, top_track, 50, &metrics);
    let (pos_up, _, _, _, _, _, thumb_up) = scrollbar_state(&host, "TabPage_2_Scroll");
    assert_eq!(pos_up, 0);
    assert_eq!(thumb_up.y + thumb_up.height / 2, bar_rect.y + slide_begin);

    // Thumb drag from top to bottom scrolls to pos=1 and renders appendices[1..4].
    let start_pt = thumb_up.center();
    let end_pt = PointI::new(bar_rect.center().x, bar_rect.bottom() - 1);
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (start_pt.x as f32, start_pt.y as f32),
        },
        60,
        &metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: (end_pt.x as f32, end_pt.y as f32),
            physical: (f64::from(end_pt.x), f64::from(end_pt.y)),
        },
        62,
        &metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (end_pt.x as f32, end_pt.y as f32),
        },
        64,
        &metrics,
    );
    let (pos_drag, _, _, _, _, _, thumb_drag) = scrollbar_state(&host, "TabPage_2_Scroll");
    assert_eq!(pos_drag, 1);
    assert_eq!(thumb_drag.y + thumb_drag.height / 2, bar_rect.y + slide_end);
    let draw_drag = host.draw_list(66, &metrics);
    assert_eq!(
        draw_drag
            .texts()
            .find(|t| t.widget == txt0_id)
            .unwrap()
            .text
            .as_ref(),
        expected_descs[1]
    );
}

#[test]
fn tab3_scrollbar_live_tick_sync_hidden_tab2_non_interference_track_click_and_drag() {
    let (_vfs, mut host) = setup_book_host();
    let metrics = FixedMetrics { per_char: 7 };

    let (empty_article_p, article_p, slots_4) = {
        let cat = host.world_session().unwrap().item_catalog().unwrap();
        let mut empty_p = None;
        let mut art_p = None;
        for p in 1u16..=500 {
            if let Some(tpl) = cat.get(ItemKey {
                genre: 0,
                detail: 0x70,
                particular: p,
            }) {
                if tpl.sub_book_article().is_none() && empty_p.is_none() {
                    empty_p = Some(p);
                } else if tpl.sub_book_article().is_some() && art_p.is_none() {
                    art_p = Some(p);
                }
            }
        }
        (
            empty_p.expect("empty col[29] subbook"),
            art_p.expect("non-empty col[29] subbook"),
            first_four_jue_particulars(cat),
        )
    };

    // Give Tab 2 an active 4-appendix book so hidden TabPage_2_Scroll has max=1.
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9701,
            0x6b,
            1,
            50,
            5,
            [90, 90, 90, 90],
            0,
            slots_4,
            11,
        ))),
    );
    open_f5_and_select_tab(&mut host, 3, 10, &metrics);
    let list_article_id = f5_widget_id_and_rect(&host, "TabPage_3_ListArticle").0;

    // Equip Sub-Book with article while Tab 3 is already open -> tick() alone updates TabPage_3_Scroll!
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9702,
            0x70,
            article_p,
            25,
            3,
            [80, 80, 80, 80],
            0,
            [0, 0, 0, 0],
            9,
        ))),
    );
    host.tick(20);

    let (pos3, max3, slide_begin, slide_end, hidden3, bar_rect, thumb3) =
        scrollbar_state(&host, "TabPage_3_Scroll");
    assert_eq!((pos3, hidden3), (0, false));
    assert!(max3 > 0, "tick() must update TabPage_3_Scroll range live");
    assert_eq!(thumb3.y + thumb3.height / 2, bar_rect.y + slide_begin);
    let top_lines: Vec<String> = host
        .draw_list(22, &metrics)
        .texts()
        .filter(|t| t.widget == list_article_id)
        .map(|t| t.text.to_string())
        .collect();

    // Track click below thumb must reach TabPage_3_Scroll (not shadowed by hidden TabPage_2_Scroll).
    let bottom_track = PointI::new(bar_rect.center().x, bar_rect.bottom() - 4);
    click(&mut host, bottom_track, 30, &metrics);
    let (pos_click, _, _, _, _, _, _) = scrollbar_state(&host, "TabPage_3_Scroll");
    let (pos_tab2_after_click, _, _, _, _, _, _) = scrollbar_state(&host, "TabPage_2_Scroll");
    assert_eq!(pos_tab2_after_click, 0);
    assert!(pos_click > 0, "track click must advance TabPage_3_Scroll");
    let click_lines: Vec<String> = host
        .draw_list(32, &metrics)
        .texts()
        .filter(|t| t.widget == list_article_id)
        .map(|t| t.text.to_string())
        .collect();
    assert_ne!(click_lines, top_lines);

    // Thumb drag to bottom reaches max3 (slide_end) and keeps TabPage_2_Scroll untouched.
    let (_, _, _, _, _, _, thumb_before_drag) = scrollbar_state(&host, "TabPage_3_Scroll");
    let start_pt = thumb_before_drag.center();
    let end_pt = PointI::new(bar_rect.center().x, bar_rect.bottom() - 1);
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (start_pt.x as f32, start_pt.y as f32),
        },
        40,
        &metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: (end_pt.x as f32, end_pt.y as f32),
            physical: (f64::from(end_pt.x), f64::from(end_pt.y)),
        },
        42,
        &metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (end_pt.x as f32, end_pt.y as f32),
        },
        44,
        &metrics,
    );
    let (pos_drag, _, _, _, _, _, thumb_drag) = scrollbar_state(&host, "TabPage_3_Scroll");
    let (pos_tab2_after_drag, _, _, _, _, _, _) = scrollbar_state(&host, "TabPage_2_Scroll");
    assert_eq!(pos_tab2_after_drag, 0);
    assert_eq!(pos_drag, max3);
    assert_eq!(thumb_drag.y + thumb_drag.height / 2, bar_rect.y + slide_end);

    // Swapping to an empty-article Sub-Book with 0 appendices hides TabPage_3_Scroll_Btn on tick().
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9702,
            0x70,
            empty_article_p,
            25,
            3,
            [80, 80, 80, 80],
            0,
            [0, 0, 0, 0],
            9,
        ))),
    );
    host.tick(50);
    let (pos_empty, max_empty, _, _, hidden_empty, _, _) =
        scrollbar_state(&host, "TabPage_3_Scroll");
    assert_eq!((pos_empty, max_empty, hidden_empty), (0, 0, true));
}

#[test]
fn f5_book_skill_selection_and_quickbar() {
    let (_vfs, mut host) = setup_book_host();
    let metrics = FixedMetrics { per_char: 7 };

    // Upgrade local player to level 90, route 11 so real Main Book (0, 0x6b, 30051) -> skill 30235 is eligible.
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 90,
            camp: 11,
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
            mana: 100,
            field_2f: 0,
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
            name: "Hero".to_string(),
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
        })),
    );

    // Equip book (0, 0x6b, 30051) at mastery 5 with NO learned-skill packet.
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9801,
            0x6b,
            30051,
            50,
            5,
            [90, 90, 90, 90],
            5,
            [0, 0, 0, 0],
            11,
        ))),
    );
    {
        let session = host.world_session().unwrap();
        assert!(session.sim.world.local_skills.base_level(30235).is_none());
        assert_eq!(session.effective_skill_level(30235), Some(5));
    }
    let skill_name = host
        .world_session()
        .unwrap()
        .sim
        .world
        .skills
        .display_name(30235)
        .unwrap_or("")
        .to_string();

    // 1. Open F5 Tab 2: ObjSkill shows icon + level badge "5", hover shows skill tooltip.
    open_f5_and_select_tab(&mut host, 2, 10, &metrics);
    let (obj_skill_id, obj_skill_rect) = f5_widget_id_and_rect(&host, "TabPage_2_ObjSkill");
    let draw_active = host.draw_list(15, &metrics);
    assert!(
        draw_active
            .quads()
            .any(|q| q.widget == obj_skill_id && q.key != SpriteKey::SOLID),
        "ObjSkill must render primary book skill icon"
    );
    assert!(
        draw_active
            .texts()
            .any(|t| t.widget == obj_skill_id && t.text.as_ref() == "5"),
        "ObjSkill must render effective level badge '5'"
    );

    move_mouse(&mut host, obj_skill_rect.center(), 18, &metrics);
    let draw_hover = host.draw_list(20, &metrics);
    assert!(
        draw_hover
            .texts()
            .any(|t| t.text.contains(&skill_name) || t.text.contains("Luyện đến: cấp 5")),
        "hovering active book ObjSkill must render skill tooltip"
    );

    // 2. Click ObjSkill -> opens KUiSelectSkillLevel with levels 1..5 visible, level 6 hidden.
    click(&mut host, obj_skill_rect.center(), 25, &metrics);
    let (slot2_rect, slot3_rect) = {
        let picker = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH)
            .expect("clicking eligible book ObjSkill must open KUiSelectSkillLevel");
        assert!(
            !picker
                .tree
                .widget(picker.tree.find("SkillBox_4").unwrap())
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "SkillBox_4 (level 5) must be visible"
        );
        assert!(
            picker
                .tree
                .widget(picker.tree.find("SkillBox_5").unwrap())
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "SkillBox_5 (level 6) must be hidden"
        );
        let rect_of = |name: &str| {
            picker
                .tree
                .widget(picker.tree.find(name).unwrap())
                .unwrap()
                .absolute
        };
        (rect_of("SkillBox_2"), rect_of("SkillBox_3"))
    };

    // Right-click SkillBox_2 (level 3) selects right skill (30235, 3) and closes picker.
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Right,
            logical: (slot2_rect.center().x as f32, slot2_rect.center().y as f32),
        },
        30,
        &metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Right,
            logical: (slot2_rect.center().x as f32, slot2_rect.center().y as f32),
        },
        32,
        &metrics,
    );
    assert_eq!(
        host.world_session().unwrap().selected_right_skill(),
        Some((30235, 3))
    );

    // 3. Re-open picker, left-drag SkillBox_3 (level 4) onto QuickBar slot 0, trigger & hover QuickBar.
    click(&mut host, obj_skill_rect.center(), 35, &metrics);
    let qb_slot0_rect = {
        let qb = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
            .expect("QuickBar must be open");
        let id = qb.tree.find("MainBox_0").expect("MainBox_0");
        qb.tree.widget(id).unwrap().absolute
    };
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (slot3_rect.center().x as f32, slot3_rect.center().y as f32),
        },
        40,
        &metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (
                qb_slot0_rect.center().x as f32,
                qb_slot0_rect.center().y as f32,
            ),
        },
        42,
        &metrics,
    );
    let _ = host.handle_input(&key_down(KeyCode::Num1), 45, &metrics);
    assert_eq!(
        host.world_session().unwrap().selected_right_skill(),
        Some((30235, 4)),
        "triggering bound QuickBar slot 0 must select book skill (30235, 4)"
    );
    move_mouse(&mut host, qb_slot0_rect.center(), 48, &metrics);
    let draw_qb_hover = host.draw_list(50, &metrics);
    assert!(
        draw_qb_hover
            .texts()
            .any(|t| t.text.contains(&skill_name) || t.text.contains("Luyện đến: cấp 4")),
        "hovering bound QuickBar slot must render book skill tooltip"
    );

    // 4. Lose eligibility (route mismatch camp=2): icon retained at zero level, no badge, picker blocked, QuickBar inert.
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 90,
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
            life: 100,
            field_27: 0,
            mana: 100,
            field_2f: 0,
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
            name: "Hero".to_string(),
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
        })),
    );
    assert_eq!(
        host.world_session().unwrap().effective_skill_level(30235),
        None
    );
    assert_eq!(host.world_session().unwrap().selected_right_skill(), None);

    let draw_inactive = host.draw_list(55, &metrics);
    assert!(
        draw_inactive
            .quads()
            .any(|q| q.widget == obj_skill_id && q.key != SpriteKey::SOLID),
        "ObjSkill must retain primary skill icon at zero level after eligibility loss"
    );
    assert!(
        !draw_inactive
            .texts()
            .any(|t| t.widget == obj_skill_id && t.text.as_ref() == "5"),
        "ObjSkill must not render active level badge after eligibility loss"
    );

    click(&mut host, obj_skill_rect.center(), 60, &metrics);
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH),
        "clicking ineligible ObjSkill must not open KUiSelectSkillLevel"
    );

    let _ = host.handle_input(&key_down(KeyCode::Num1), 65, &metrics);
    assert_eq!(
        host.world_session().unwrap().selected_right_skill(),
        None,
        "triggering QuickBar slot after eligibility loss must not select book skill"
    );
}

#[test]
fn f5_tab0_book_granted_skill_with_learning_details_opens_level_picker_not_info_modal() {
    static TEMP_SEQ: AtomicUsize = AtomicUsize::new(0);
    struct TempGuard(PathBuf);
    impl Drop for TempGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    let temp_dir = std::env::temp_dir().join(format!(
        "jx2_f5_tab0_book_info_{}_{}",
        std::process::id(),
        TEMP_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&temp_dir);
    let item_dir = temp_dir.join("settings").join("item");
    std::fs::create_dir_all(&item_dir).expect("create temp settings/item");
    let _guard = TempGuard(temp_dir.clone());

    // Synthetic Main Book (0, 0x6b, 9999) granting active skill 26 (which has learning_details).
    let mut book_bytes = (0..30)
        .map(|i| format!("Col{i}"))
        .collect::<Vec<_>>()
        .join("\t")
        .into_bytes();
    book_bytes.extend_from_slice(b"\r\n");
    let mut cols = vec![String::new(); 30];
    cols[0] = "TestBook26".to_string();
    cols[1] = "0".to_string();
    cols[2] = "107".to_string();
    cols[3] = "9999".to_string();
    cols[7] = "26".to_string();
    cols[24] = "1".to_string();
    cols[27] = "0".to_string();
    book_bytes.extend_from_slice(cols.join("\t").as_bytes());
    book_bytes.extend_from_slice(b"\r\n");
    std::fs::write(item_dir.join("book.txt"), book_bytes).expect("write synthetic book.txt");

    let client_path = Path::new(REAL_CLIENT_DIR);
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst);
    for pak_name in [
        "shiina.pak",
        "update_c.pak",
        "settings_c.pak",
        "settings.pak",
        "ui.pak",
        "image.pak",
        "uimage.pak",
    ] {
        let archive = PakArchive::open(data_dir.join(pak_name)).expect("open pak");
        vfs.add_package(archive);
    }
    let vfs = Arc::new(vfs);
    let archives = legacy_f5_archives();
    let picker_doc =
        LayoutLoader::from_archive_hashes(&[LEGACY_SELECT_SKILL_LEVEL_HASH], &archives)
            .unwrap()
            .by_hash(LEGACY_SELECT_SKILL_LEVEL_HASH)
            .unwrap()
            .clone();
    let legacy_f5 = parse_layout(
        b"[MainHead]\n._WndType=WndImage\nLeft=10\nTop=20\nWidth=460\nHeight=391\n\
          [SkillBox_Detail]\n._WndType=WndObjectBox\n._Parent=MainHead\nLeft=70\nTop=40\nWidth=36\nHeight=36\nSkillId=26\n",
        LEGACY_F5_FRAME_HASH,
    );

    let mut docs = world_item_layouts();
    docs.push(legacy_f5);
    docs.push(prepare_legacy_select_skill_level_layout(&picker_doc));
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_F5_FRAME_HASH));

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items should succeed");
    host.attach_legacy_f5_assets(&archives);

    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 90,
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
            life: 100,
            field_27: 0,
            mana: 100,
            field_2f: 0,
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
            name: "Hero".to_string(),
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
        })),
    );

    let metrics = FixedMetrics { per_char: 7 };
    {
        let session = host.world_session().unwrap();
        assert!(session.sim.world.skills.learning_details(26).is_some());
        assert!(session.sim.world.local_skills.base_level(26).is_none());
        assert_eq!(session.effective_skill_level(26), None);
    }

    // 1. Before equipping book: clicking unlearned skill 26 opens F5_INFO_HASH, not level picker.
    let (_, box_rect) = f5_widget_id_and_rect(&host, "SkillBox_Detail");
    click(&mut host, box_rect.center(), 10, &metrics);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == F5_INFO_HASH),
        "unlearned skill 26 with learning_details must open F5 info modal"
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH),
        "unlearned skill 26 must not open KUiSelectSkillLevel"
    );
    let _ = host.handle_input(&key_down(KeyCode::Escape), 15, &metrics);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == F5_INFO_HASH));

    // 2. Equip book granting skill 26 (no learned packet): clicking opens KUiSelectSkillLevel, not F5_INFO_HASH.
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(make_book_sync(
            9901,
            0x6b,
            9999,
            50,
            5,
            [90, 90, 90, 90],
            5,
            [0, 0, 0, 0],
            11,
        ))),
    );
    {
        let session = host.world_session().unwrap();
        assert!(session.sim.world.local_skills.base_level(26).is_none());
        assert_eq!(session.effective_skill_level(26), Some(5));
    }

    click(&mut host, box_rect.center(), 25, &metrics);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH),
        "clicking book-granted Tab 0 skill with learning_details must open KUiSelectSkillLevel"
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == F5_INFO_HASH),
        "clicking book-granted Tab 0 skill must not open unlearned F5 info modal"
    );
}
