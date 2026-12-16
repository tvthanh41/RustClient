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

    for i in 0..=2 {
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
    for gated in ["BtnInfoPad_3", "BtnInfoPad_4"] {
        let gated_id = f3
            .tree
            .find(gated)
            .unwrap_or_else(|| panic!("missing {gated}"));
        assert!(
            f3.tree
                .widget(gated_id)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "{gated} must be gated hidden by default when unsynced/unmarried"
        );
    }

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
        if target_tab == 3 {
            // Feed S2C 0x7f sub=0x15 with flags = 4 to enable BtnInfoPad_3 (0x00706afc).
            let root = jx2_protocol::MasterPrenticeNode::new(
                jx2_protocol::MasterPrenticeNode::FLAG_ENABLED,
                true,
            );
            let mp_pkt = ServerPacket::MasterPrenticeSync(Box::new(
                jx2_protocol::S2cMasterPrenticeSync::FullTree {
                    words: String::new(),
                    root_name: String::new(),
                    root: Box::new(root),
                },
            ));
            let mut dispatcher = ProtocolDispatcher::new();
            let bytes = dispatcher.encode_s2c(&mp_pkt).expect("encode 0x7f");
            assert!(host.world_session_mut().unwrap().feed_network_frame(&bytes));
            now_ms += 10;
            host.handle_input(
                &InputEvent::MouseMove {
                    physical: (0.0, 0.0),
                    logical: (0.0, 0.0),
                },
                now_ms,
                &metrics,
            );
        }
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

    // 1. Default unsynced/unmarried gating hides BtnInfoPad_3/4, disambiguates labels/$Tip, and updates WndTitle.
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
        assert!(btn3.flags.contains(WidgetFlags::HIDDEN));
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
        tab0_draw_check(&draw_tab0),
        "Tab 0 WndTitle must render 'Nhân vật'"
    );

    // 2. Enable Master/Prentice + marriage and click BtnInfoPad_4 right-edge overlap (MainHead + (380, 40)).
    host.set_f3_master_prentice_enabled(true);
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

    // Tab 3: feed S2C 0x7f sub=0x15 with flags = 4 to enable BtnInfoPad_3, then verify clean defaults.
    let mp_root =
        jx2_protocol::MasterPrenticeNode::new(jx2_protocol::MasterPrenticeNode::FLAG_ENABLED, true);
    let mp_bytes = dispatcher
        .encode_s2c(&ServerPacket::MasterPrenticeSync(Box::new(
            jx2_protocol::S2cMasterPrenticeSync::FullTree {
                words: String::new(),
                root_name: String::new(),
                root: Box::new(mp_root),
            },
        )))
        .expect("encode 0x7f")
        .to_vec();
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&mp_bytes));
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (0.0, 0.0),
            logical: (0.0, 0.0),
        },
        now_ms,
        &metrics,
    );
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
        for active_btn in ["TabPage_3_BtnCreateTask", "TabPage_3_BtnConfirmChangeWords"] {
            let btn_w = f3.tree.widget(f3.tree.find(active_btn).unwrap()).unwrap();
            assert!(
                !btn_w.flags.contains(WidgetFlags::HIDDEN),
                "{active_btn} must be visible"
            );
            assert!(
                btn_w.flags.contains(WidgetFlags::INTERACTIVE),
                "{active_btn} must be interactive"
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

#[test]
fn f3_tab1_all_13_live_fields_edit_nickname_and_title_list_emit_packets() {
    use jx2_protocol::player::{S2cPlayerAttrSync, S2cPlayerCharmSync, S2cPlayerRebornSync};
    use jx2_protocol::{ClientPacket, S2cSyncTaskValue};

    let mut host = legacy_f3_tabs_host();
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100;

    let mut sync = S2cPlayerNormalSync {
        player_id: 2001,
        sex: 0,
        figure: 1,
        level: 95,
        camp: 11, // Cái Bang
        raw_0b: 0,
        aux_0c: 3, // PK 3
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
        tong_name: "Thiên Hạ".to_string(),
        tong_title: "Bang Chủ".to_string(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: "Lãng Khách".to_string(),
        name: "TieuLong".to_string(),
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
    let mut dispatcher = ProtocolDispatcher::new();
    let mut feed_s2c = |pkt: ServerPacket| {
        let bytes = dispatcher.encode_s2c(&pkt).expect("encode s2c").to_vec();
        assert!(
            host.world_session_mut()
                .expect("world attached")
                .feed_network_frame(&bytes),
            "feed_network_frame failed for {pkt:?}"
        );
    };
    feed_s2c(ServerPacket::PlayerNormalSync(Box::new(sync.clone())));

    // S2C 0x50 tasks: 0x150, 0x602, 0xdb6, 0x2c0, 0x2bd, 0xb76, 0xb83..=0xb86, 0xe13.
    for (task_id, value) in [
        (0x150, 1234),         // school_points
        (0x602, (2 << 8) | 3), // reborn=3, cultural=2 ("Hổ Tử") before S2C 0x87
        (0xdb6, 7),            // realm_stars -> "7 Sao"
        (0x2c0, -5),           // abs(-5 as i8) = 5 -> "Tướng quân"
        (0x2bd, -450),         // merit -> 450
        (0xb76, 100),          // true_qi sum = 100 + 10 + 20 + 30 + 40 = 200
        (0xb83, 10),
        (0xb84, 20),
        (0xb85, 30),
        (0xb86, 40),
        (0xe13, 5678), // school_prestige
    ] {
        feed_s2c(ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id,
            value,
        }));
    }

    // S2C 0x87 overrides reborn (2 + 5 = 7) and cultural (4 -> "Phụng Tử").
    feed_s2c(ServerPacket::PlayerRebornSync(Box::new(
        S2cPlayerRebornSync::new(2, 4),
    )));
    // S2C 0xa4 charm.
    feed_s2c(ServerPacket::PlayerCharmSync(S2cPlayerCharmSync::new(888)));
    // S2C 0x34 tags 0x1c (lo16) & 0x1d (hi16) -> reputation = (1 << 16) | 0x0100 = 65792.
    feed_s2c(ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id: sync.player_id,
        pairs: vec![(0x1c, 0x0100), (0x1d, 0x0001)],
    }));
    // S2C 0x32 sub=0x0f adds a title.
    feed_s2c(ServerPacket::PlayerAttrSync(S2cPlayerAttrSync::add_title(
        1, 1,
    )));

    // Open F3 and switch to Tab 1.
    let res = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(res.opened, Some(LEGACY_F3_FRAME_HASH));
    click_f3_widget(&mut host, "BtnInfoPad_1", &mut now_ms);

    let draw_tab1 = host.draw_list(now_ms, &metrics);

    for expected in [
        "TieuLong",
        "1234",
        "7 chuyển 95 cấp",
        "Cái Bang",
        "Phụng Tử",
        "7 Sao",
        "Tướng quân",
        "450",
        "3",
        "65792",
        "Thiên Hạ",
        "Bang Chủ",
        "200",
        "5678",
        "888",
    ] {
        assert!(
            draw_tab1.texts().any(|t| t.text.as_ref() == expected),
            "Tab 1 must render '{expected}'"
        );
    }

    // Verify EditNickName was refreshed on Tab 1 open and commits C2S 0x46 on Enter.
    {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let edit_id = f3.tree.find("TabPage_1_EditNickName").unwrap();
        assert_eq!(
            f3.tree
                .widget(edit_id)
                .unwrap()
                .props
                .get_text("$Text")
                .as_deref(),
            Some("Lãng Khách")
        );
    }
    click_f3_widget(&mut host, "TabPage_1_EditNickName", &mut now_ms);
    {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let edit_id = f3.tree.find("TabPage_1_EditNickName").unwrap();
        let center = f3.tree.widget(edit_id).unwrap().absolute.center();
        assert_eq!(
            f3.tree.hit_test_interactive(center),
            Some(edit_id),
            "hit_test_interactive at EditNickName center {:?} (rect {:?}) hit {:?}",
            center,
            f3.tree.widget(edit_id).unwrap().absolute,
            f3.tree
                .hit_test_interactive(center)
                .and_then(|id| f3.tree.widget(id).map(|w| (&w.name, w.absolute)))
        );
        assert_eq!(
            f3.edits().focused(),
            Some(edit_id),
            "EditNickName must be focused"
        );
    }
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();
    // Clear and type a new nickname, then press Enter.
    for _ in 0..12 {
        now_ms += 10;
        host.handle_input(
            &InputEvent::KeyDown {
                code: KeyCode::Backspace,
                is_repeat: false,
            },
            now_ms,
            &metrics,
        );
    }
    now_ms += 10;
    host.handle_input(
        &InputEvent::ImeCommit("HiepKhach".to_string()),
        now_ms,
        &metrics,
    );
    now_ms += 10;
    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Enter,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        outbound.iter().any(|p| matches!(
            p,
            ClientPacket::SetMoodPhrase(pkt) if pkt.nickname == "HiepKhach"
        )),
        "Enter in TabPage_1_EditNickName must emit C2S 0x46 SetMoodPhrase, got {outbound:?}"
    );
    {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        assert_eq!(
            f3.edits().focused(),
            None,
            "Enter in TabPage_1_EditNickName must blur focus"
        );
    }

    // Pressing Escape after editing cancels without C2S 0x46 and restores session local_nickname.
    click_f3_widget(&mut host, "TabPage_1_EditNickName", &mut now_ms);
    now_ms += 10;
    host.handle_input(&InputEvent::CharReceived('X'), now_ms, &metrics);
    now_ms += 10;
    let esc_res = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(esc_res.redraw, "Escape in EditNickName must request redraw");
    assert_eq!(
        esc_res.closed, None,
        "Escape in EditNickName must not close F3"
    );
    let outbound_esc = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        !outbound_esc
            .iter()
            .any(|p| matches!(p, ClientPacket::SetMoodPhrase(_))),
        "Escape in EditNickName must not emit C2S 0x46, got {outbound_esc:?}"
    );
    {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let edit_id = f3.tree.find("TabPage_1_EditNickName").unwrap();
        assert_eq!(f3.edits().focused(), None);
        assert_eq!(
            f3.tree
                .widget(edit_id)
                .unwrap()
                .props
                .get_text("$Text")
                .as_deref(),
            Some("Lãng Khách")
        );
    }

    // Re-click EditNickName, edit nickname, and leave Tab 1 (clicking BtnInfoPad_0) to commit C2S 0x46.
    click_f3_widget(&mut host, "TabPage_1_EditNickName", &mut now_ms);
    now_ms += 10;
    host.handle_input(&InputEvent::CharReceived('2'), now_ms, &metrics);
    click_f3_widget(&mut host, "BtnInfoPad_0", &mut now_ms);
    let outbound_leave = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        outbound_leave.iter().any(|p| matches!(
            p,
            ClientPacket::SetMoodPhrase(pkt) if pkt.nickname == "Lãng Khách2"
        )),
        "Leaving Tab 1 while EditNickName changed must commit C2S 0x46, got {outbound_leave:?}"
    );

    // Switch back to Tab 1 and test TitleList dropdown -> C2S 0x26 sub=0x0d.
    click_f3_widget(&mut host, "BtnInfoPad_1", &mut now_ms);
    click_f3_widget(&mut host, "TabPage_1_TitleList", &mut now_ms);
    let draw_dd = host.draw_list(now_ms, &metrics);
    assert!(
        draw_dd
            .texts()
            .any(|t| t.text.as_ref() == "<Hiển thị biệt hiệu>"),
        "TitleList dropdown must render '<Hiển thị biệt hiệu>'"
    );

    let (first_row_pt, second_row_pt) = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let list_id = f3.tree.find("TabPage_1_TitleList_List").unwrap();
        let list_w = f3.tree.widget(list_id).unwrap();
        assert!(!list_w.flags.contains(WidgetFlags::HIDDEN));
        let abs = list_w.absolute;
        ((abs.x + 8, abs.y + 7), (abs.x + 8, abs.y + 21))
    };
    for (pt, expected_genre, expected_detail) in [
        (first_row_pt, 1u8, 1u16),
        (second_row_pt, 0xffu8, 0xffffu16),
    ] {
        let is_hidden = {
            let f3 = host
                .shell()
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
                .unwrap();
            let list_id = f3.tree.find("TabPage_1_TitleList_List").unwrap();
            f3.tree
                .widget(list_id)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN)
        };
        if is_hidden {
            click_f3_widget(&mut host, "TabPage_1_TitleList", &mut now_ms);
        }
        let logical = (pt.0 as f32, pt.1 as f32);
        now_ms += 10;
        host.handle_input(
            &InputEvent::MouseDown {
                button: MouseButton::Left,
                logical,
            },
            now_ms,
            &metrics,
        );
        now_ms += 10;
        host.handle_input(
            &InputEvent::MouseUp {
                button: MouseButton::Left,
                logical,
            },
            now_ms,
            &metrics,
        );
        let pkts = host.world_session_mut().unwrap().drain_outbound_packets();
        let expected_param = (u32::from(expected_detail) << 16) | u32::from(expected_genre);
        assert!(
            pkts.iter().any(|p| matches!(
                p,
                ClientPacket::Notify(jx2_protocol::C2sNotifyEnvelope::Standard(n))
                    if n.sub_opcode == jx2_protocol::C2sNotify::SUB_SELECT_TITLE
                        && n.param == expected_param
            )),
            "TitleList row click must emit C2S 0x26 sub=0x0d ({expected_genre}, {expected_detail}), got {pkts:?}"
        );
    }

    // Clicking outside F3 (game world) closes TitleList dropdown and sets redraw = true.
    click_f3_widget(&mut host, "TabPage_1_TitleList", &mut now_ms);
    let outside_pt = (795.0f32, 595.0f32);
    now_ms += 10;
    let outside_res = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: outside_pt,
        },
        now_ms,
        &metrics,
    );
    assert!(
        outside_res.redraw,
        "Outside click closing TitleList dropdown must set redraw"
    );
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: outside_pt,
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
        let list_id = f3.tree.find("TabPage_1_TitleList_List").unwrap();
        assert!(
            f3.tree
                .widget(list_id)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "Outside click must close TitleList_List"
        );
    }

    // Occluded row click (another screen above F3 at row_pt) closes dropdown without selecting.
    let (drag_from, drag_delta) = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let head = f3.tree.widget(f3.root).unwrap().absolute;
        let list_id = f3.tree.find("TabPage_1_TitleList_List").unwrap();
        let list_abs = f3.tree.widget(list_id).unwrap().absolute;
        let cur_row = (list_abs.x + 8, list_abs.y + 7);
        // Move F3 so TitleList_List row lands inside F4_INVENTORY_HASH (20..170, 40..382).
        (
            (head.x + 12, head.y + 12),
            (95 - cur_row.0, 180 - cur_row.1),
        )
    };
    for ev in [
        InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (drag_from.0 as f32, drag_from.1 as f32),
        },
        InputEvent::MouseMove {
            physical: (
                f64::from(drag_from.0 + drag_delta.0),
                f64::from(drag_from.1 + drag_delta.1),
            ),
            logical: (
                (drag_from.0 + drag_delta.0) as f32,
                (drag_from.1 + drag_delta.1) as f32,
            ),
        },
        InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (
                (drag_from.0 + drag_delta.0) as f32,
                (drag_from.1 + drag_delta.1) as f32,
            ),
        },
    ] {
        now_ms += 10;
        host.handle_input(&ev, now_ms, &metrics);
    }
    let occluded_row_pt = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let list_id = f3.tree.find("TabPage_1_TitleList_List").unwrap();
        let list_abs = f3.tree.widget(list_id).unwrap().absolute;
        (list_abs.x + 8, list_abs.y + 7)
    };
    click_f3_widget(&mut host, "TabPage_1_TitleList", &mut now_ms);
    now_ms += 10;
    let f4_res = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F4,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    let f4_hash = f4_res.opened.expect("F4 must open on top of F3");
    {
        let f4 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == f4_hash)
            .unwrap();
        assert!(
            f4.tree
                .hit_test(jx2_ui::PointI::new(occluded_row_pt.0, occluded_row_pt.1))
                .is_some(),
            "F4 must cover occluded_row_pt {occluded_row_pt:?}"
        );
    }
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();
    let occluded_logical = (occluded_row_pt.0 as f32, occluded_row_pt.1 as f32);
    now_ms += 10;
    let occ_res = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: occluded_logical,
        },
        now_ms,
        &metrics,
    );
    assert!(
        occ_res.redraw,
        "Occluded click closing TitleList dropdown must set redraw"
    );
    let occ_pkts = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        !occ_pkts.iter().any(|p| matches!(
            p,
            ClientPacket::Notify(jx2_protocol::C2sNotifyEnvelope::Standard(n))
                if n.sub_opcode == jx2_protocol::C2sNotify::SUB_SELECT_TITLE
        )),
        "Occluded TitleList row click must not emit C2S 0x26 sub=0x0d, got {occ_pkts:?}"
    );
    {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let list_id = f3.tree.find("TabPage_1_TitleList_List").unwrap();
        assert!(
            f3.tree
                .widget(list_id)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "Occluded click must close TitleList_List"
        );
    }
    let _ = &mut sync;
}

#[test]
fn f3_tab2_pet_and_tab4_marriage_live_sync_and_btn_infopad_4_gating() {
    use jx2_protocol::{
        S2cFriendRelationGroup, S2cFriendRelationMember, S2cFriendRelationSync, S2cSyncTaskValue,
    };

    let mut host = legacy_f3_tabs_host();
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100;

    let sync = S2cPlayerNormalSync {
        player_id: 2001,
        sex: 0,
        figure: 1,
        level: 95,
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
        life: 5000,
        field_27: 5000,
        mana: 2000,
        field_2f: 2000,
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
        name: "LangKhach".to_string(),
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
    let mut dispatcher = ProtocolDispatcher::new();
    let mut feed = |host: &mut ScreenHost, pkt: &ServerPacket| {
        let bytes = dispatcher.encode_s2c(pkt).expect("encode_s2c").to_vec();
        assert!(host.world_session_mut().unwrap().feed_network_frame(&bytes));
    };

    feed(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(sync.clone())),
    );

    // Open F3: BtnInfoPad_4 is hidden by default.
    let res = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(res.opened, Some(LEGACY_F3_FRAME_HASH));
    {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let btn4 = f3.tree.find("BtnInfoPad_4").unwrap();
        assert!(f3
            .tree
            .widget(btn4)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
    }

    // Feed S2C 0x3e "Phối ngẫu" + Marriage tasks + Pet tasks.
    feed(
        &mut host,
        &ServerPacket::FriendRelationSync(Box::new(S2cFriendRelationSync::Snapshot {
            header_byte: 0,
            groups: vec![S2cFriendRelationGroup {
                group: "Phối ngẫu".to_string(),
                members: vec![S2cFriendRelationMember {
                    online: true,
                    name: "NgocNu".to_string(),
                    friendliness: 300,
                }],
            }],
        })),
    );
    for (task_id, value) in [
        (2015, 88),
        (2023, 200),
        (2016, 2024 * 600 + 5 * 40 + 10),
        (2017, 3),
        (2560, 400),
        (1535, 100),
        (2912, 0),
        (2907, (2 << 16) | 12),
        (2902, 45 | (90 << 16)),
        (2882, (300 << 8) | 2),
        (2883, (301 << 8) | 3),
        (2884, (302 << 8) | 4),
    ] {
        feed(
            &mut host,
            &ServerPacket::SyncTaskValue(S2cSyncTaskValue { task_id, value }),
        );
    }
    let mut name_buf = [0u8; 16];
    name_buf[..6].copy_from_slice(b"TieuHo");
    for (i, chunk) in name_buf.as_chunks::<4>().0.iter().enumerate() {
        feed(
            &mut host,
            &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
                task_id: 2861 + i as u32,
                value: u32::from_le_bytes(*chunk) as i32,
            }),
        );
    }
    {
        let session = host.world_session_mut().unwrap();
        session.sim.world.local_skills.apply_learned_level(865, 4);
        session
            .sim
            .world
            .local_skills
            .apply_learned_level(0x75c5, 3);
    }

    // Input/step syncs BtnInfoPad_4 visible, allowing Tab 4 click and rendering MarriageInfoView.
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (0.0, 0.0),
            logical: (0.0, 0.0),
        },
        now_ms,
        &metrics,
    );
    click_f3_widget(&mut host, "BtnInfoPad_4", &mut now_ms);
    let draw_tab4 = host.draw_list(now_ms, &metrics);
    let tab4_texts: Vec<&str> = draw_tab4.texts().map(|t| t.text.as_ref()).collect();
    assert!(
        tab4_texts.contains(&"LangKhach") && tab4_texts.contains(&"NgocNu"),
        "Tab 4 must render MaleName/FemaleName, got {tab4_texts:?}"
    );
    assert!(
        tab4_texts.contains(&"10/05/2024"),
        "Tab 4 must render TxtDate, got {tab4_texts:?}"
    );
    assert!(
        tab4_texts.contains(&"88/200"),
        "Tab 4 must render Đồng tâm TxtValue, got {tab4_texts:?}"
    );
    let skill_box0_id = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        f3.tree.find("TabPage_4_SkillBox0").unwrap()
    };
    assert!(
        draw_tab4
            .texts()
            .any(|t| t.widget == skill_box0_id && t.text.as_ref() == "4"),
        "Tab 4 must render skill level '4' on TabPage_4_SkillBox0"
    );

    // Switch to Tab 2 and verify AttrTxts per-row rect.y alignment & dedicated assist_skills area.
    click_f3_widget(&mut host, "BtnInfoPad_2", &mut now_ms);
    let (tab2_page_id, skill_backs_abs, val_x) = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let page = f3.tree.find("TabPage_2").unwrap();
        let backs = f3
            .tree
            .widget(f3.tree.find("TabPage_2_imgSkillBacks").unwrap())
            .unwrap()
            .absolute;
        let attr_vals = f3
            .tree
            .widget(f3.tree.find("TabPage_2_AttrTxtValues").unwrap())
            .unwrap();
        let vx = attr_vals
            .props
            .get_i32("_ValueLeft")
            .map(|left| f3.tree.widget(page).unwrap().absolute.x + left)
            .unwrap_or(attr_vals.absolute.x);
        (page, backs, vx)
    };
    let draw_tab2 = host.draw_list(now_ms, &metrics);
    let tab2_texts: Vec<&str> = draw_tab2.texts().map(|t| t.text.as_ref()).collect();
    assert!(
        !tab2_texts.contains(&"Chưa có bạn đồng hành"),
        "Tab 2 must not show empty placeholder when pets exist"
    );
    assert!(
        tab2_texts.contains(&"Xuất chiến"),
        "Tab 2 must render active pet status, got {tab2_texts:?}"
    );
    assert!(
        tab2_texts.contains(&"Khóa 45/90"),
        "Tab 2 must render lock badge and stats in listPet, got {tab2_texts:?}"
    );
    for (label, expected_value) in [
        ("Tên thú nuôi", "TieuHo"),
        ("Tư chất", "45/90"),
        ("Điểm nâng cấp", "4"),
        ("Điểm linh lực", "1"),
        ("Cấp Giáng Linh Thuật", "Lv.3"),
    ] {
        let label_cmd = draw_tab2
            .texts()
            .find(|t| t.widget == tab2_page_id && t.text.as_ref() == label)
            .unwrap_or_else(|| panic!("Tab 2 missing AttrTxts label '{label}'"));
        let val_cmd = draw_tab2
            .texts()
            .find(|t| {
                t.widget == tab2_page_id
                    && t.rect.x == val_x
                    && t.rect.y == label_cmd.rect.y
                    && t.text.as_ref() == expected_value
            })
            .unwrap_or_else(|| {
                let same_y: Vec<_> = draw_tab2
                    .texts()
                    .filter(|t| t.widget == tab2_page_id && t.rect.y == label_cmd.rect.y)
                    .map(|t| (t.text.as_ref(), t.rect.x))
                    .collect();
                panic!(
                    "Tab 2 row '{label}' (y={}) expected value '{expected_value}' at x={val_x}, found {same_y:?}",
                    label_cmd.rect.y
                )
            });
        assert_eq!(val_cmd.rect.y, label_cmd.rect.y);
    }
    for skill_text in ["300 Lv.2", "301 Lv.3", "302 Lv.4"] {
        let cmd = draw_tab2
            .texts()
            .find(|t| t.widget == tab2_page_id && t.text.as_ref() == skill_text)
            .unwrap_or_else(|| panic!("Tab 2 missing assist skill '{skill_text}'"));
        assert_eq!(
            cmd.rect.y, skill_backs_abs.y,
            "assist skill '{skill_text}' must render in TabPage_2_imgSkillBacks band (y={}), got y={}",
            skill_backs_abs.y, cmd.rect.y
        );
    }

    // Switch to Tab 4, then delete spouse via sub 0x09 (rel_type=0, state=0): auto-leaves Tab 4 -> Tab 0 & hides BtnInfoPad_4.
    click_f3_widget(&mut host, "BtnInfoPad_4", &mut now_ms);
    feed(
        &mut host,
        &ServerPacket::FriendRelationSync(Box::new(S2cFriendRelationSync::SingleRelation {
            rel_type: 0,
            state: 0,
            reserved_0b: 0,
            name: "NgocNu".to_string(),
        })),
    );
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (0.0, 0.0),
            logical: (0.0, 0.0),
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
        let btn4 = f3.tree.find("BtnInfoPad_4").unwrap();
        let btn0 = f3.tree.find("BtnInfoPad_0").unwrap();
        let tab4 = f3.tree.find("TabPage_4").unwrap();
        let main = f3.tree.find("Main").unwrap();
        assert!(f3
            .tree
            .widget(btn4)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(f3
            .tree
            .widget(btn0)
            .unwrap()
            .flags
            .contains(WidgetFlags::CHECKED));
        assert!(f3
            .tree
            .widget(tab4)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(!f3
            .tree
            .widget(main)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
    }

    // Re-sync spouse via sub 0x09 (rel_type=3), enter Tab 4, then delete via sub 0x0c: auto-leaves Tab 4 -> Tab 0.
    feed(
        &mut host,
        &ServerPacket::FriendRelationSync(Box::new(S2cFriendRelationSync::SingleRelation {
            rel_type: S2cFriendRelationSync::REL_SPOUSE,
            state: 180,
            reserved_0b: 0,
            name: "NgocNu".to_string(),
        })),
    );
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (0.0, 0.0),
            logical: (0.0, 0.0),
        },
        now_ms,
        &metrics,
    );
    click_f3_widget(&mut host, "BtnInfoPad_4", &mut now_ms);
    feed(
        &mut host,
        &ServerPacket::FriendRelationSync(Box::new(S2cFriendRelationSync::Delete {
            group_name: "Phối ngẫu\n".to_string(),
            names: vec!["NgocNu".to_string()],
        })),
    );
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (0.0, 0.0),
            logical: (0.0, 0.0),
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
        assert!(f3
            .tree
            .widget(f3.tree.find("BtnInfoPad_4").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(f3
            .tree
            .widget(f3.tree.find("TabPage_4").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(!f3
            .tree
            .widget(f3.tree.find("Main").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
    }

    // Re-sync spouse, enter Tab 4, then switch character (different player_id -> relations.clear()): must clear stale BtnInfoPad_4.
    feed(
        &mut host,
        &ServerPacket::FriendRelationSync(Box::new(S2cFriendRelationSync::SingleRelation {
            rel_type: S2cFriendRelationSync::REL_SPOUSE,
            state: 220,
            reserved_0b: 0,
            name: "NgocNu".to_string(),
        })),
    );
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (0.0, 0.0),
            logical: (0.0, 0.0),
        },
        now_ms,
        &metrics,
    );
    click_f3_widget(&mut host, "BtnInfoPad_4", &mut now_ms);
    let mut alt_sync = sync;
    alt_sync.player_id = 2002;
    feed(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(alt_sync)),
    );
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (0.0, 0.0),
            logical: (0.0, 0.0),
        },
        now_ms,
        &metrics,
    );
    let f3 = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
        .unwrap();
    let btn4 = f3.tree.find("BtnInfoPad_4").unwrap();
    assert!(
        f3.tree
            .widget(btn4)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN),
        "BtnInfoPad_4 must hide after relations.clear() on character change"
    );
    assert!(
        f3.tree
            .widget(f3.tree.find("TabPage_4").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN),
        "TabPage_4 must auto-leave to Tab 0 after relations.clear()"
    );
}

fn tab0_draw_check(draw: &jx2_ui::render::DrawList) -> bool {
    draw.texts().any(|t| t.text.as_ref() == "Nhân vật")
}

#[test]
fn f3_tab3_master_prentice_sync_gating_and_readonly_render() {
    use jx2_protocol::{
        C2sMasterPrentice, ClientPacket, MasterPrenticeChild, MasterPrenticeNode,
        MasterPrenticePendingEntry, S2cMasterPrenticeSync,
    };

    let mut host = legacy_f3_tabs_host();
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100;
    let mut dispatcher = ProtocolDispatcher::new();

    // Sync local player so GameSession can identify local node in lineage tree.
    let normal_sync = ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id: 4001,
        sex: 1,
        figure: 1,
        level: 85,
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
        life: 3000,
        field_27: 3000,
        mana: 1000,
        field_2f: 1000,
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
        name: "TieuDoDe".to_string(),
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
    let bytes = dispatcher
        .encode_s2c(&normal_sync)
        .expect("encode")
        .to_vec();
    assert!(host.world_session_mut().unwrap().feed_network_frame(&bytes));
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();

    // 1. Opening F3 while unsynced emits C2S 0x57 sub=0x0e (6 B) once and hides BtnInfoPad_3.
    let res = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(res.opened, Some(LEGACY_F3_FRAME_HASH));
    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(
        outbound,
        vec![ClientPacket::MasterPrentice(C2sMasterPrentice::query_tree())],
        "opening unsynced F3 must emit C2S 0x57 sub=0x0e once"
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
                .widget(f3.tree.find("BtnInfoPad_3").unwrap())
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "BtnInfoPad_3 must be hidden while unsynced"
        );
    }

    // Reopening F3 while still unsynced must not spam C2S 0x57 sub=0x0e.
    click_f3_widget(&mut host, "BtnClose", &mut now_ms);
    now_ms += 10;
    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "reopening F3 must not re-emit C2S 0x57 sub=0x0e"
    );

    // 2. Receive S2C 0x7f sub=0x15 with flags=4 + sub=0x16 pending list -> enables BtnInfoPad_3 & renders Tab 3.
    let mut root = MasterPrenticeNode::new(MasterPrenticeNode::FLAG_ENABLED, true);
    root.set_role_name("DaiSuPhu");
    root.raw_head[0x28..0x2a].copy_from_slice(&99u16.to_le_bytes());

    let mut local_node = MasterPrenticeNode::new(MasterPrenticeNode::FLAG_ENABLED, true);
    local_node.set_role_name("TieuDoDe");
    local_node.raw_head[0x28..0x2a].copy_from_slice(&85u16.to_le_bytes());
    local_node.raw_head[0x0c..0x0e].copy_from_slice(&240i16.to_le_bytes());
    local_node.raw_head[0x16..0x1a].copy_from_slice(&500i32.to_le_bytes());
    local_node.raw_head[0x08..0x0a].copy_from_slice(&17i16.to_le_bytes());
    local_node.raw_head[0x0e..0x10].copy_from_slice(&6i16.to_le_bytes());

    root.children.push(MasterPrenticeChild {
        name: "TieuDoDe".to_string(),
        node: local_node,
    });

    for pkt in [
        ServerPacket::MasterPrenticeSync(Box::new(S2cMasterPrenticeSync::FullTree {
            words: "Nhat tu vi su".to_string(),
            root_name: "DaiSuPhu".to_string(),
            root: Box::new(root),
        })),
        ServerPacket::MasterPrenticeSync(Box::new(S2cMasterPrenticeSync::PendingList {
            entries: vec![MasterPrenticePendingEntry {
                name: "TanThu".to_string(),
                rel_time: 60,
                value: 30,
            }],
        })),
    ] {
        let bytes = dispatcher.encode_s2c(&pkt).expect("encode 0x7f").to_vec();
        assert!(host.world_session_mut().unwrap().feed_network_frame(&bytes));
    }

    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (0.0, 0.0),
            logical: (0.0, 0.0),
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
            !f3.tree
                .widget(f3.tree.find("BtnInfoPad_3").unwrap())
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "BtnInfoPad_3 must become visible when S2C 0x7f sets flags & 4"
        );
    }

    click_f3_widget(&mut host, "BtnInfoPad_3", &mut now_ms);
    let draw_tab3 = host.draw_list(now_ms, &metrics);
    let tab3_texts: Vec<&str> = draw_tab3.texts().map(|t| t.text.as_ref()).collect();
    for expected in [
        "Nhat tu vi su",
        "DaiSuPhu",
        "TieuDoDe",
        "TanThu",
        "Sư phụ",
        "Đồ đệ",
        "240",
        "500",
        "Nhiệm vụ #17",
    ] {
        assert!(
            tab3_texts.contains(&expected),
            "Tab 3 must render '{expected}', got {tab3_texts:?}"
        );
    }

    // 3. Incremental sub 0x17 0x08 updates EditMasterWords live;
    //    0x09 is a no-op, 0x03 marks offline, 0x01 updates stats without changing online.
    let update_words = dispatcher
        .encode_s2c(&ServerPacket::MasterPrenticeSync(Box::new(
            S2cMasterPrenticeSync::IncrementalUpdate {
                update_kind: 0x08,
                payload: b"Tam tam tuong an\0".to_vec(),
            },
        )))
        .expect("encode 0x17 0x08")
        .to_vec();
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&update_words));
    let draw_updated = host.draw_list(now_ms, &metrics);
    assert!(
        draw_updated
            .texts()
            .any(|t| t.text.as_ref() == "Tam tam tuong an"),
        "Tab 3 must render updated words after S2C 0x7f sub=0x17 0x08"
    );

    let noop_09 = dispatcher
        .encode_s2c(&ServerPacket::MasterPrenticeSync(Box::new(
            S2cMasterPrenticeSync::IncrementalUpdate {
                update_kind: 0x09,
                payload: b"DaiSuPhu\0".to_vec(),
            },
        )))
        .expect("encode 0x17 0x09")
        .to_vec();
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&noop_09));
    assert!(
        host.world_session_mut()
            .unwrap()
            .master_prentice_view()
            .unwrap()
            .members[0]
            .online,
        "sub 0x17 0x09 must be a no-op"
    );

    let offline_03 = dispatcher
        .encode_s2c(&ServerPacket::MasterPrenticeSync(Box::new(
            S2cMasterPrenticeSync::IncrementalUpdate {
                update_kind: 0x03,
                payload: b"DaiSuPhu\0".to_vec(),
            },
        )))
        .expect("encode 0x17 0x03")
        .to_vec();
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&offline_03));
    assert!(
        !host
            .world_session_mut()
            .unwrap()
            .master_prentice_view()
            .unwrap()
            .members[0]
            .online,
        "sub 0x17 0x03 must mark target offline"
    );

    let mut stats_01_payload = vec![0u8; 0x48];
    stats_01_payload[..8].copy_from_slice(b"DaiSuPhu");
    stats_01_payload[0x20..0x29].copy_from_slice(b"DaiSuPhu2");
    stats_01_payload[0x40..0x42].copy_from_slice(&102u16.to_le_bytes());
    let stats_01 = dispatcher
        .encode_s2c(&ServerPacket::MasterPrenticeSync(Box::new(
            S2cMasterPrenticeSync::IncrementalUpdate {
                update_kind: 0x01,
                payload: stats_01_payload,
            },
        )))
        .expect("encode 0x17 0x01")
        .to_vec();
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&stats_01));
    let draw_stats_01 = host.draw_list(now_ms, &metrics);
    let stats_01_texts: Vec<&str> = draw_stats_01.texts().map(|t| t.text.as_ref()).collect();
    assert!(
        stats_01_texts.contains(&"DaiSuPhu2") && stats_01_texts.contains(&"Lv.102"),
        "sub 0x17 0x01 must update role_name and level without marking online, got {stats_01_texts:?}"
    );
    assert!(
        !host
            .world_session_mut()
            .unwrap()
            .master_prentice_view()
            .unwrap()
            .members[0]
            .online,
        "sub 0x17 0x01 must keep offline state untouched"
    );

    // 4. Incremental sub 0x17 0x0b graduates/removes local prentice -> clears tree, hides BtnInfoPad_3, exits Tab 3.
    let mut grad_local = vec![0u8; 0x40];
    grad_local[..8].copy_from_slice(b"DaiSuPhu");
    grad_local[0x20..0x28].copy_from_slice(b"TieuDoDe");
    let grad_pkt = dispatcher
        .encode_s2c(&ServerPacket::MasterPrenticeSync(Box::new(
            S2cMasterPrenticeSync::IncrementalUpdate {
                update_kind: 0x0b,
                payload: grad_local,
            },
        )))
        .expect("encode 0x17 0x0b")
        .to_vec();
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&grad_pkt));
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (0.0, 0.0),
            logical: (0.0, 0.0),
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
                .widget(f3.tree.find("BtnInfoPad_3").unwrap())
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "BtnInfoPad_3 must hide after S2C 0x7f sub=0x17 0x0b removes local player"
        );
        assert!(
            f3.tree
                .widget(f3.tree.find("TabPage_3").unwrap())
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "TabPage_3 must auto-leave to Tab 0 after 0x0b clears tree"
        );
    }

    // 5. Re-sync tree, enter Tab 3, then test disconnect reset & character-switch reset.
    let mut root2 = MasterPrenticeNode::new(MasterPrenticeNode::FLAG_ENABLED, true);
    root2.set_role_name("DaiSuPhu");
    let resync_tree = dispatcher
        .encode_s2c(&ServerPacket::MasterPrenticeSync(Box::new(
            S2cMasterPrenticeSync::FullTree {
                words: "Ton su trong dao".to_string(),
                root_name: "DaiSuPhu".to_string(),
                root: Box::new(root2),
            },
        )))
        .expect("encode resync")
        .to_vec();
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&resync_tree));
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (0.0, 0.0),
            logical: (0.0, 0.0),
        },
        now_ms,
        &metrics,
    );
    click_f3_widget(&mut host, "BtnInfoPad_3", &mut now_ms);

    // Disconnect clears Master/Prentice state, hides BtnInfoPad_3, auto-leaves Tab 3, and resets sync_requested.
    host.disconnect_active_sessions();
    {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        assert!(
            f3.tree
                .widget(f3.tree.find("BtnInfoPad_3").unwrap())
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "BtnInfoPad_3 must hide after disconnect"
        );
        assert!(
            f3.tree
                .widget(f3.tree.find("TabPage_3").unwrap())
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "TabPage_3 must auto-leave to Tab 0 after disconnect"
        );
    }
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();
    click_f3_widget(&mut host, "BtnClose", &mut now_ms);
    now_ms += 10;
    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::MasterPrentice(C2sMasterPrentice::query_tree())],
        "reopening F3 after disconnect must re-emit C2S 0x57 sub=0x0e"
    );

    // Re-sync tree, enter Tab 3, then switch character (different player_id): must clear & re-arm sync request.
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&resync_tree));
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (0.0, 0.0),
            logical: (0.0, 0.0),
        },
        now_ms,
        &metrics,
    );
    click_f3_widget(&mut host, "BtnInfoPad_3", &mut now_ms);
    let mut alt_sync = match normal_sync {
        ServerPacket::PlayerNormalSync(p) => *p,
        _ => unreachable!(),
    };
    alt_sync.player_id = 4002;
    let alt_bytes = dispatcher
        .encode_s2c(&ServerPacket::PlayerNormalSync(Box::new(alt_sync)))
        .expect("encode alt sync")
        .to_vec();
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&alt_bytes));
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (0.0, 0.0),
            logical: (0.0, 0.0),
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
                .widget(f3.tree.find("BtnInfoPad_3").unwrap())
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "BtnInfoPad_3 must hide after character switch"
        );
        assert!(
            f3.tree
                .widget(f3.tree.find("TabPage_3").unwrap())
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "TabPage_3 must auto-leave to Tab 0 after character switch"
        );
    }
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();
    click_f3_widget(&mut host, "BtnClose", &mut now_ms);
    now_ms += 10;
    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::MasterPrentice(C2sMasterPrentice::query_tree())],
        "reopening F3 after character switch must re-emit C2S 0x57 sub=0x0e"
    );

    // 6. Re-sync tree and verify sub 0x17 0x0a clears flags & 4 and exits Tab 3.
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&resync_tree));
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (0.0, 0.0),
            logical: (0.0, 0.0),
        },
        now_ms,
        &metrics,
    );
    click_f3_widget(&mut host, "BtnInfoPad_3", &mut now_ms);
    let disable_mp = dispatcher
        .encode_s2c(&ServerPacket::MasterPrenticeSync(Box::new(
            S2cMasterPrenticeSync::IncrementalUpdate {
                update_kind: 0x0a,
                payload: b"DaiSuPhu\0".to_vec(),
            },
        )))
        .expect("encode 0x17 0x0a")
        .to_vec();
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&disable_mp));
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (0.0, 0.0),
            logical: (0.0, 0.0),
        },
        now_ms,
        &metrics,
    );
    let f3 = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
        .unwrap();
    assert!(
        f3.tree
            .widget(f3.tree.find("BtnInfoPad_3").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN),
        "BtnInfoPad_3 must hide after S2C 0x7f sub=0x17 0x0a clears flags & 4"
    );
    assert!(
        f3.tree
            .widget(f3.tree.find("TabPage_3").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN),
        "TabPage_3 must auto-leave to Tab 0 after flags & 4 clears"
    );
}
