use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_protocol::npc::S2cNpcTagValueSync;
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_screens::host::{open_legacy_sprite_source, world_item_layouts, ScreenHost};
use jx2_ui::widgets::{button_spec, frame_for_state, FixedMetrics, MemoryClipboard};
use jx2_ui::{
    compose_legacy_f3_layout, load_layout_from_pak, DawnUiShell, LayoutLoader, WidgetFlags,
    LEGACY_F3_EQUIP_HASH, LEGACY_F3_FRAME_HASH, LEGACY_F3_TAB1_BASE_INFO_HASH,
    LEGACY_F3_TAB2_PET_HASH, LEGACY_F3_TAB3_MASTER_PRENTICE_HASH, LEGACY_F3_TAB4_MARRIAGE_HASH,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);

fn open_ui_paks() -> Vec<PakArchive> {
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    assert!(
        data_dir.exists(),
        "real client data folder missing: {}",
        data_dir.display()
    );
    ["shiina.pak", "ui.pak"]
        .iter()
        .filter_map(|name| PakArchive::open(data_dir.join(name)).ok())
        .collect()
}

fn load_pak_layout(ui_paks: &[PakArchive], hash: u32) -> jx2_ui::LayoutDoc {
    let doc = ui_paks
        .iter()
        .find(|pak| pak.contains_hash(hash))
        .and_then(|pak| load_layout_from_pak(pak, hash).ok())
        .unwrap_or_else(|| panic!("missing legacy layout 0x{hash:08x} in shiina.pak / ui.pak"));
    assert!(
        !doc.sections.is_empty(),
        "legacy layout 0x{hash:08x} parsed with 0 sections"
    );
    doc
}

fn legacy_f3_tabs_host() -> ScreenHost {
    let client_path = Path::new(REAL_CLIENT_DIR);
    let data_dir = client_path.join("data");

    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    let vfs = Arc::new(vfs);

    let ui_paks = open_ui_paks();
    let frame = load_pak_layout(&ui_paks, LEGACY_F3_FRAME_HASH);
    let equip = load_pak_layout(&ui_paks, LEGACY_F3_EQUIP_HASH);
    let tab1 = load_pak_layout(&ui_paks, LEGACY_F3_TAB1_BASE_INFO_HASH);
    let tab2 = load_pak_layout(&ui_paks, LEGACY_F3_TAB2_PET_HASH);
    let tab3 = load_pak_layout(&ui_paks, LEGACY_F3_TAB3_MASTER_PRENTICE_HASH);
    let tab4 = load_pak_layout(&ui_paks, LEGACY_F3_TAB4_MARRIAGE_HASH);

    let legacy_f3 = compose_legacy_f3_layout(
        &frame,
        &equip,
        [Some(&tab1), Some(&tab2), Some(&tab3), Some(&tab4)],
    );

    let mut docs = world_item_layouts();
    docs.push(legacy_f3);

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let pak_source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAK sprite source must exist");
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    shell.set_sprite_dimensions(Box::new(Rc::clone(&pak_source)));
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items should succeed");
    host
}

fn click_f3_widget(host: &mut ScreenHost, widget_name: &str, now_ms: &mut u32) {
    let metrics = FixedMetrics { per_char: 7 };
    let center = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .expect("legacy F3 must be open");
        let id = f3
            .tree
            .find(widget_name)
            .unwrap_or_else(|| panic!("missing F3 widget {widget_name}"));
        f3.tree.widget(id).unwrap().absolute.center()
    };
    let logical = (center.x as f32, center.y as f32);
    let physical = (f64::from(center.x), f64::from(center.y));
    *now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove { physical, logical },
        *now_ms,
        &metrics,
    );
    *now_ms += 10;
    host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical,
        },
        *now_ms,
        &metrics,
    );
    *now_ms += 10;
    host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical,
        },
        *now_ms,
        &metrics,
    );
}

#[test]
fn f3_defaults_to_tab_0_with_all_four_secondary_tabs_composed_without_main_collision() {
    let mut host = legacy_f3_tabs_host();
    let metrics = FixedMetrics { per_char: 7 };
    let res = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        100,
        &metrics,
    );
    assert_eq!(res.opened, Some(LEGACY_F3_FRAME_HASH));

    let f3 = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
        .expect("legacy F3 must be open");

    assert_eq!(f3.tree.roots().len(), 1, "F3 must have a single frame root");
    let main_head = f3.tree.find("MainHead").expect("MainHead must exist");
    assert_eq!(f3.root, main_head);

    let main_count = f3
        .tree
        .arena()
        .iter()
        .filter(|w| w.name.eq_ignore_ascii_case("Main"))
        .count();
    assert_eq!(
        main_count, 1,
        "secondary tabs must not introduce colliding [Main] widgets"
    );

    let main_id = f3.tree.find("Main").expect("Tab 0 Main must exist");
    assert_eq!(f3.tree.widget(main_id).unwrap().parent, Some(main_head));
    assert!(
        !f3.tree
            .widget(main_id)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN),
        "Tab 0 Main must be visible by default"
    );
    let attr_id = f3
        .tree
        .find("AttributePad")
        .expect("AttributePad must exist");
    assert!(
        !f3.tree
            .widget(attr_id)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN),
        "AttributePad must be visible by default"
    );

    for i in 0..=3 {
        let name = format!("BtnInfoPad_{i}");
        let id = f3
            .tree
            .find(&name)
            .unwrap_or_else(|| panic!("missing {name}"));
        let flags = f3.tree.widget(id).unwrap().flags;
        assert!(
            !flags.contains(WidgetFlags::HIDDEN),
            "{name} must be visible"
        );
        assert!(
            !flags.contains(WidgetFlags::DISABLED),
            "{name} must be enabled"
        );
        assert_eq!(
            flags.contains(WidgetFlags::CHECKED),
            i == 0,
            "{name} CHECKED mismatch on default Tab 0"
        );
    }
    let btn4_id = f3.tree.find("BtnInfoPad_4").expect("missing BtnInfoPad_4");
    assert!(
        f3.tree
            .widget(btn4_id)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN),
        "BtnInfoPad_4 must be gated hidden by default when unmarried"
    );

    for tab in 1..=4 {
        let page_name = format!("TabPage_{tab}");
        let page_id = f3
            .tree
            .find(&page_name)
            .unwrap_or_else(|| panic!("missing {page_name}"));
        let page = f3.tree.widget(page_id).unwrap();
        assert_eq!(
            page.parent,
            Some(main_head),
            "{page_name} must be parented to MainHead"
        );
        assert!(
            page.flags.contains(WidgetFlags::HIDDEN),
            "{page_name} must be hidden by default"
        );
        let child_prefix = format!("TabPage_{tab}_");
        let prefixed_children = f3
            .tree
            .arena()
            .iter()
            .filter(|w| w.name.starts_with(&child_prefix))
            .count();
        assert!(
            prefixed_children > 0,
            "{page_name} must contain prefixed child widgets"
        );
    }
}

#[test]
fn clicking_btn_info_pad_switches_tabs_and_restores_tab_0() {
    let mut host = legacy_f3_tabs_host();
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100;
    let res = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(res.opened, Some(LEGACY_F3_FRAME_HASH));

    let tab0_draw = host.draw_list(now_ms, &metrics);
    assert!(
        tab0_draw.texts().any(|t| t.text.contains("Sinh lực")),
        "Tab 0 must render [TextAttrs] rows"
    );

    for target_tab in 1..=3u8 {
        click_f3_widget(&mut host, &format!("BtnInfoPad_{target_tab}"), &mut now_ms);

        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .expect("legacy F3 must remain open");

        for i in 0..=3u8 {
            let id = f3.tree.find(&format!("BtnInfoPad_{i}")).unwrap();
            assert_eq!(
                f3.tree
                    .widget(id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::CHECKED),
                i == target_tab,
                "BtnInfoPad_{i} CHECKED mismatch on tab {target_tab}"
            );
        }

        for tab0_widget in ["Main", "AttributePad", "Obj_0"] {
            let id = f3.tree.find(tab0_widget).unwrap();
            assert!(
                f3.tree
                    .widget(id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::HIDDEN),
                "{tab0_widget} must be hidden on tab {target_tab}"
            );
        }

        for page in 1..=4u8 {
            let id = f3.tree.find(&format!("TabPage_{page}")).unwrap();
            assert_eq!(
                f3.tree
                    .widget(id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::HIDDEN),
                page != target_tab,
                "TabPage_{page} HIDDEN mismatch on tab {target_tab}"
            );
        }

        let draw = host.draw_list(now_ms, &metrics);
        assert!(
            !draw.texts().any(|t| t.text.contains("Sinh lực")),
            "[TextAttrs] must be skipped on tab {target_tab}"
        );
    }

    // Enable marriage to reveal BtnInfoPad_4 and verify Tab 4 switching as well.
    host.set_f3_marriage_enabled(true);
    click_f3_widget(&mut host, "BtnInfoPad_4", &mut now_ms);
    {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .expect("legacy F3 must remain open");
        let btn4_id = f3.tree.find("BtnInfoPad_4").unwrap();
        assert!(f3
            .tree
            .widget(btn4_id)
            .unwrap()
            .flags
            .contains(WidgetFlags::CHECKED));
        let tab4_id = f3.tree.find("TabPage_4").unwrap();
        assert!(!f3
            .tree
            .widget(tab4_id)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
    }

    // Restore Tab 0.
    click_f3_widget(&mut host, "BtnInfoPad_0", &mut now_ms);
    {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .expect("legacy F3 must remain open");
        for i in 0..=4u8 {
            let id = f3.tree.find(&format!("BtnInfoPad_{i}")).unwrap();
            assert_eq!(
                f3.tree
                    .widget(id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::CHECKED),
                i == 0,
                "BtnInfoPad_{i} CHECKED mismatch after restoring Tab 0"
            );
        }
        for tab0_widget in ["Main", "AttributePad", "Obj_0"] {
            let id = f3.tree.find(tab0_widget).unwrap();
            assert!(
                !f3.tree
                    .widget(id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::HIDDEN),
                "{tab0_widget} must be visible after restoring Tab 0"
            );
        }
        for page in 1..=4u8 {
            let id = f3.tree.find(&format!("TabPage_{page}")).unwrap();
            assert!(
                f3.tree
                    .widget(id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::HIDDEN),
                "TabPage_{page} must be hidden after restoring Tab 0"
            );
        }
    }
    let restored_draw = host.draw_list(now_ms, &metrics);
    assert!(
        restored_draw.texts().any(|t| t.text.contains("Sinh lực")),
        "[TextAttrs] must render again after restoring Tab 0"
    );
}

#[test]
fn closing_and_reopening_f3_resets_to_tab_0() {
    let mut host = legacy_f3_tabs_host();
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100;
    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    click_f3_widget(&mut host, "BtnInfoPad_2", &mut now_ms);
    click_f3_widget(&mut host, "BtnClose", &mut now_ms);
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F3_FRAME_HASH),
        "BtnClose must close F3"
    );

    now_ms += 10;
    let reopened = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(reopened.opened, Some(LEGACY_F3_FRAME_HASH));

    let f3 = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
        .expect("reopened F3 must be open");
    assert!(
        f3.tree
            .widget(f3.tree.find("BtnInfoPad_0").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::CHECKED),
        "reopened F3 must check BtnInfoPad_0"
    );
    assert!(
        f3.tree
            .widget(f3.tree.find("TabPage_2").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN),
        "reopened F3 must hide TabPage_2"
    );
    let draw = host.draw_list(now_ms, &metrics);
    assert!(
        draw.texts().any(|t| t.text.contains("Sinh lực")),
        "reopened F3 must render Tab 0 [TextAttrs]"
    );
}

#[test]
fn f3_tab_overlap_wndtitle_and_tab1_live_player_base_info() {
    let mut host = legacy_f3_tabs_host();
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100;

    let sync = ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id: 3001,
        sex: 1,
        figure: 1,
        level: 96,
        camp: 11, // Cái Bang Quyền -> faction "Cái Bang"
        raw_0b: 0,
        aux_0c: 4, // Trị PK = 4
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
        tong_name: "Thiên Long".to_string(),
        tong_title: "Trưởng Lão".to_string(),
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
    }));
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher.encode_s2c(&sync).expect("encode").to_vec();
    assert!(host.world_session_mut().unwrap().feed_network_frame(&bytes));

    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );

    // 1. Default unmarried gating hides BtnInfoPad_4, disambiguates labels/$Tip, and updates WndTitle.
    let head_abs = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let btn3 = f3
            .tree
            .widget(f3.tree.find("BtnInfoPad_3").unwrap())
            .unwrap();
        let btn4 = f3
            .tree
            .widget(f3.tree.find("BtnInfoPad_4").unwrap())
            .unwrap();
        assert!(btn4.flags.contains(WidgetFlags::HIDDEN));
        assert_eq!(btn3.props.get_text("$Label").as_deref(), Some("Sư đồ"));
        assert_eq!(btn4.props.get_text("$Label").as_deref(), Some("Kết hôn"));
        assert_eq!(
            btn3.props.get_text("$Tip").as_deref(),
            Some("Thông tin sư đồ")
        );
        assert_eq!(
            btn4.props.get_text("$Tip").as_deref(),
            Some("Thông tin kết hôn")
        );
        f3.tree
            .widget(f3.tree.find("MainHead").unwrap())
            .unwrap()
            .absolute
    };
    let draw_tab0 = host.draw_list(now_ms, &metrics);
    assert!(
        draw_tab0.texts().any(|t| t.text.as_ref() == "Nhân vật"),
        "Tab 0 WndTitle must render 'Nhân vật'"
    );

    // 2. Enable marriage and click BtnInfoPad_4 right-edge overlap (MainHead + (380, 40)).
    host.set_f3_marriage_enabled(true);
    let overlap_x = (head_abs.x + 380) as f32;
    let overlap_y = (head_abs.y + 40) as f32;
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (f64::from(overlap_x), f64::from(overlap_y)),
            logical: (overlap_x, overlap_y),
        },
        now_ms,
        &metrics,
    );
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (overlap_x, overlap_y),
        },
        now_ms,
        &metrics,
    );
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (overlap_x, overlap_y),
        },
        now_ms,
        &metrics,
    );
    {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        assert!(
            f3.tree
                .widget(f3.tree.find("BtnInfoPad_4").unwrap())
                .unwrap()
                .flags
                .contains(WidgetFlags::CHECKED),
            "clicking BtnInfoPad_4 right edge (x=380, y=40) must select Tab 4, not AttributePad"
        );
    }

    // 3. Switching to Tab 2 updates WndTitle to "Thông tin bạn đồng hành".
    click_f3_widget(&mut host, "BtnInfoPad_2", &mut now_ms);
    let draw_tab2 = host.draw_list(now_ms, &metrics);
    assert!(
        draw_tab2
            .texts()
            .any(|t| t.text.as_ref() == "Thông tin bạn đồng hành"),
        "Tab 2 WndTitle must update from TabPage_2 $WndTitle"
    );

    // 4. Switching to Tab 1 hides colliding/internal widgets, updates WndTitle, and renders live base info.
    click_f3_widget(&mut host, "BtnInfoPad_1", &mut now_ms);
    {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        for hidden_name in [
            "TabPage_1_Brother",
            "TabPage_1_____txtFightTeam",
            "TabPage_1_____btnFightTeam",
            "TabPage_1_MatePic",
            "TabPage_1_TxtMate",
            "TabPage_1_ImgMate_0",
            "TabPage_1_ImgMate_4",
            "TabPage_1_BtnScrollUp",
            "TabPage_1_BtnScrollDown",
            "TabPage_1_TitleList_List",
            "TabPage_1_TitleList_Scroll",
            "TabPage_1_TitleList_Scroll_Btn",
        ] {
            assert!(
                f3.tree
                    .widget(f3.tree.find(hidden_name).unwrap())
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::HIDDEN),
                "{hidden_name} must be hidden on Tab 1"
            );
        }
    }
    let draw_tab1 = host.draw_list(now_ms, &metrics);
    let tab1_texts: Vec<&str> = draw_tab1.texts().map(|t| t.text.as_ref()).collect();
    for expected in [
        "Nhân vật",
        "cbtest",
        "Cấp:",
        "0 chuyển 96 cấp",
        "Môn phái:",
        "Cái Bang",
        "Bang phái:",
        "Thiên Long",
        "Chức vụ:",
        "Trưởng Lão",
        "Trị PK:",
        "4",
        "Danh vọng:",
        "0",
    ] {
        assert!(
            tab1_texts.contains(&expected),
            "Tab 1 must render '{expected}', got {tab1_texts:?}"
        );
    }
    assert!(
        !tab1_texts.contains(&"Nick") && !tab1_texts.contains(&"Chiến đội:"),
        "Tab 1 must not render dummy 'Nick' or hidden 'Chiến đội:', got {tab1_texts:?}"
    );
}

#[test]
fn f3_tabs_0_to_4_sanitized_with_real_pak_and_synced_player() {
    let mut host = legacy_f3_tabs_host();
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100;

    let normal_sync = ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id: 3001,
        sex: 1,
        figure: 1,
        level: 96,
        camp: 11,
        raw_0b: 0,
        aux_0c: 4,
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
        tong_name: "Thiên Long".to_string(),
        tong_title: "Trưởng Lão".to_string(),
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
    }));
    let tag_sync = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id: 3001,
        pairs: vec![(0x24, 0), (0x25, 420), (0x26, 0), (0x27, 210)],
    });
    let mut dispatcher = ProtocolDispatcher::new();
    for pkt in [normal_sync, tag_sync] {
        let bytes = dispatcher.encode_s2c(&pkt).expect("encode").to_vec();
        assert!(host.world_session_mut().unwrap().feed_network_frame(&bytes));
    }

    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    host.set_f3_marriage_enabled(true);

    // Tab 0: live character + Sinh lực rendered.
    let draw_tab0 = host.draw_list(now_ms, &metrics);
    assert!(draw_tab0.texts().any(|t| t.text.as_ref() == "cbtest"));
    assert!(draw_tab0.texts().any(|t| t.text.contains("Sinh lực")));

    let assert_no_dummy_or_fmt = |tab_idx: u8, draw: &jx2_ui::render::DrawList| {
        for cmd in draw.texts() {
            let s = cmd.text.as_ref();
            for forbidden in [
                "%d",
                "%s",
                "Thời tiết hôm nay",
                "Tên nam",
                "Tên nữ",
                "99999",
                "1000",
                "10000",
            ] {
                assert!(
                    !s.contains(forbidden),
                    "Tab {tab_idx} emitted forbidden dummy/format text '{forbidden}' in '{s}'"
                );
            }
        }
    };

    // Tab 1: live base info + prefix labels + non-zero text count.
    click_f3_widget(&mut host, "BtnInfoPad_1", &mut now_ms);
    let draw_tab1 = host.draw_list(now_ms, &metrics);
    assert!(draw_tab1.texts().count() > 0);
    assert_no_dummy_or_fmt(1, &draw_tab1);
    let tab1_texts: Vec<&str> = draw_tab1.texts().map(|t| t.text.as_ref()).collect();
    for expected in [
        "cbtest",
        "0 chuyển 96 cấp",
        "Cái Bang",
        "Bang phái:",
        "Trị PK:",
        "Danh vọng:",
    ] {
        assert!(
            tab1_texts.contains(&expected),
            "Tab 1 missing '{expected}', got {tab1_texts:?}"
        );
    }

    // Tab 2: expanded clean layout, zero cycling PetViewBg quads.
    click_f3_widget(&mut host, "BtnInfoPad_2", &mut now_ms);
    let (tab2_page_id, pet_view_bg_id, btn_base, btn_size, btn_dist, attr_base_x, attr_indent) = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let btns = f3
            .tree
            .widget(f3.tree.find("TabPage_2_btnButtons").unwrap())
            .unwrap();
        let attrs = f3
            .tree
            .widget(f3.tree.find("TabPage_2_AttrTxts").unwrap())
            .unwrap();
        let label_font = attrs.props.get_i32("Font").unwrap_or(14).clamp(1, 200);
        let indent = attrs.props.get_i32("_HTxtOffsetLen").unwrap_or(0) * label_font / 2;
        (
            f3.tree.find("TabPage_2").unwrap(),
            f3.tree.find("TabPage_2_PetViewBg").unwrap(),
            (btns.absolute.x, btns.absolute.y),
            (btns.local.width.max(67), btns.local.height.max(21)),
            (
                btns.props.get_i32("_HDist").unwrap_or(10),
                btns.props.get_i32("_VDist").unwrap_or(8),
            ),
            attrs.absolute.x,
            indent,
        )
    };
    let draw_tab2_a = host.draw_list(now_ms, &metrics);
    let draw_tab2_b = host.draw_list(now_ms + 500, &metrics);
    assert_no_dummy_or_fmt(2, &draw_tab2_a);
    assert_eq!(
        draw_tab2_a
            .quads()
            .filter(|q| q.widget == pet_view_bg_id)
            .count(),
        0,
        "TabPage_2_PetViewBg must emit 0 cycling quads at t0"
    );
    assert_eq!(
        draw_tab2_b
            .quads()
            .filter(|q| q.widget == pet_view_bg_id)
            .count(),
        0,
        "TabPage_2_PetViewBg must emit 0 cycling quads at t0+500ms"
    );
    let tab2_texts: Vec<&str> = draw_tab2_a.texts().map(|t| t.text.as_ref()).collect();
    for expected in [
        "Thông tin bạn đồng hành",
        "Chưa có bạn đồng hành",
        "Thú nuôi",
        "Tên thú nuôi",
        "Ngũ hành",
        "Cấp",
        "Điểm sinh lực",
        "Tư chất",
        "Điểm nâng cấp",
        "Điểm linh lực",
        "Cấp Giáng Linh Thuật",
        "Trạng thái",
        "Giải bỏ",
        "Luyện sách",
        "Khóa",
        "Đổi tên",
        "Luyện yêu",
        "Triệu gọi",
        "Xuất chiến",
    ] {
        assert!(
            tab2_texts.contains(&expected),
            "Tab 2 missing '{expected}', got {tab2_texts:?}"
        );
    }

    // Tab 2 AttrTxts: header row 0 skips "-", rows 1..=7 indent by _HTxtOffsetLen * font / 2, row 9 unindented.
    let thu_nuoi_cmd = draw_tab2_a
        .texts()
        .find(|t| t.widget == tab2_page_id && t.text.as_ref() == "Thú nuôi")
        .expect("missing 'Thú nuôi'");
    assert_eq!(thu_nuoi_cmd.rect.x, attr_base_x);
    assert_eq!(
        draw_tab2_a
            .texts()
            .filter(|t| t.widget == tab2_page_id
                && t.text.as_ref() == "-"
                && t.rect.y == thu_nuoi_cmd.rect.y)
            .count(),
        0,
        "Tab 2 header row 'Thú nuôi' must not emit a '-' placeholder value"
    );
    assert_eq!(
        draw_tab2_a
            .texts()
            .filter(|t| t.widget == tab2_page_id && t.text.as_ref() == "-")
            .count(),
        8,
        "Tab 2 must emit '-' only for the 8 non-empty value rows (_Text01..=_Text07, _Text09)"
    );
    assert!(
        attr_indent > 0,
        "Tab 2 AttrTxts _HTxtOffsetLen must indent rows 1..=7"
    );
    for indented_label in [
        "Tên thú nuôi",
        "Ngũ hành",
        "Cấp",
        "Điểm sinh lực",
        "Tư chất",
        "Điểm nâng cấp",
        "Điểm linh lực",
    ] {
        let cmd = draw_tab2_a
            .texts()
            .find(|t| t.widget == tab2_page_id && t.text.as_ref() == indented_label)
            .unwrap_or_else(|| panic!("missing '{indented_label}'"));
        assert_eq!(
            cmd.rect.x,
            attr_base_x + attr_indent,
            "Tab 2 row '{indented_label}' indent mismatch"
        );
    }
    let jiang_ling_cmd = draw_tab2_a
        .texts()
        .find(|t| t.widget == tab2_page_id && t.text.as_ref() == "Cấp Giáng Linh Thuật")
        .expect("missing 'Cấp Giáng Linh Thuật'");
    assert_eq!(
        jiang_ling_cmd.rect.x, attr_base_x,
        "Tab 2 row 9 'Cấp Giáng Linh Thuật' must not be indented"
    );

    // Tab 2 btnButtons: L-shape anchored at btns.absolute: 0..4 upward, 4..7 leftward.
    for (i, label) in [
        "Giải bỏ",
        "Luyện sách",
        "Khóa",
        "Đổi tên",
        "Luyện yêu",
        "Triệu gọi",
        "Xuất chiến",
    ]
    .into_iter()
    .enumerate()
    {
        let i = i as i32;
        let (expected_x, expected_y) = if i < 4 {
            (btn_base.0, btn_base.1 - i * (btn_size.1 + btn_dist.1))
        } else {
            (btn_base.0 - (i - 3) * (btn_size.0 + btn_dist.0), btn_base.1)
        };
        let cmd = draw_tab2_a
            .texts()
            .find(|t| t.widget == tab2_page_id && t.text.as_ref() == label)
            .unwrap_or_else(|| panic!("missing Tab 2 button '{label}'"));
        assert_eq!(
            (cmd.rect.x, cmd.rect.y),
            (expected_x, expected_y),
            "Tab 2 button [{i}] '{label}' placed at {:?}, expected ({expected_x}, {expected_y})",
            (cmd.rect.x, cmd.rect.y)
        );
    }

    // Tab 3: clean defaults, overlapping buttons hidden, corrupted BtnHelp script stripped.
    click_f3_widget(&mut host, "BtnInfoPad_3", &mut now_ms);
    let draw_tab3 = host.draw_list(now_ms, &metrics);
    assert_no_dummy_or_fmt(3, &draw_tab3);
    assert!(
        draw_tab3
            .texts()
            .any(|t| t.text.as_ref() == "Chưa thông báo Nhiệm vụ Sư đồ"),
        "Tab 3 must render clean default 'Chưa thông báo Nhiệm vụ Sư đồ'"
    );
    {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        for hidden_btn in ["TabPage_3_BtnCreateTask", "TabPage_3_BtnConfirmChangeWords"] {
            assert!(
                f3.tree
                    .widget(f3.tree.find(hidden_btn).unwrap())
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::HIDDEN),
                "{hidden_btn} must be hidden"
            );
        }
        let help_btn = f3
            .tree
            .widget(f3.tree.find("TabPage_3_BtnHelp").unwrap())
            .unwrap();
        assert!(help_btn.flags.contains(WidgetFlags::DISABLED));
        assert_eq!(
            frame_for_state(help_btn),
            0,
            "TabPage_3_BtnHelp disabled frame must resolve to 0 rather than Frame=255"
        );
        assert!(
            button_spec(help_btn).and_then(|s| s.script).is_none(),
            "TabPage_3_BtnHelp corrupted Ope? script must be stripped"
        );
    }

    // Tab 4: clean defaults and backdrop clamped within MainHead (380px) without 388px overflow.
    click_f3_widget(&mut host, "BtnInfoPad_4", &mut now_ms);
    let draw_tab4 = host.draw_list(now_ms, &metrics);
    assert_no_dummy_or_fmt(4, &draw_tab4);
    let (head_abs, tab4_id) = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        (
            f3.tree
                .widget(f3.tree.find("MainHead").unwrap())
                .unwrap()
                .absolute,
            f3.tree.find("TabPage_4").unwrap(),
        )
    };
    let tab4_quad = draw_tab4
        .quads()
        .find(|q| q.widget == tab4_id)
        .expect("TabPage_4 backdrop quad must be emitted");
    assert!(
        tab4_quad.stretch,
        "TabPage_4 backdrop must stretch to clamped rect"
    );
    assert!(
        tab4_quad.dst.width <= head_abs.width
            && tab4_quad.dst.x + tab4_quad.dst.width <= head_abs.x + head_abs.width,
        "TabPage_4 backdrop ({:?}) must not overflow MainHead ({:?})",
        tab4_quad.dst,
        head_abs
    );
}
