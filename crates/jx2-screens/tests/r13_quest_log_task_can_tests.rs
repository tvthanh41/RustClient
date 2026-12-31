use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_nav::{MapRegionRect, ObstacleGrid, WorldPathGraph};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, S2cSyncTaskValue, S2cSyncWorld, ServerPacket};
use jx2_quest::MainEventDef;
use jx2_screens::host::{
    compose_legacy_quest_log_layout, open_legacy_sprite_source, prepare_legacy_task_cancel_layout,
    world_item_layouts, ScreenHost, LEGACY_F11_QUEST_FRAME_HASH, LEGACY_F11_QUEST_PAGE_HASH,
    LEGACY_TASK_CANCEL_HASH,
};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{load_layout_from_pak, DawnUiShell, LayoutLoader, PointI, RectI, WidgetFlags};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);

fn item_vfs() -> Arc<VirtualFileSystem> {
    fixture_vfs(
        ["update_c.pak", "ui.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied()),
    )
}

fn fixture_vfs(archives: impl IntoIterator<Item = &'static str>) -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in archives {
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

fn world_host(vfs: &Arc<VirtualFileSystem>, shell: DawnUiShell) -> ScreenHost {
    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, vfs, None)
        .expect("attach_world_items should succeed");
    host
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

fn bind_local_player(host: &mut ScreenHost) {
    feed_s2c(
        host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 42,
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
    let _ = host
        .world_session_mut()
        .expect("world session")
        .drain_outbound_packets();
}

fn legacy_pak_host(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
    legacy_pak_host_with_detail_height(vfs, None)
}

fn legacy_pak_host_with_detail_height(
    vfs: &Arc<VirtualFileSystem>,
    detail_height: Option<i32>,
) -> ScreenHost {
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let mut docs = world_item_layouts();
    {
        let borrowed = source.borrow();
        let archives = borrowed.archives();
        let qframe_pak = archives
            .iter()
            .find(|p| p.contains_hash(LEGACY_F11_QUEST_FRAME_HASH))
            .expect("0x30cd8627 must exist in ui.pak");
        let qpage_pak = archives
            .iter()
            .find(|p| p.contains_hash(LEGACY_F11_QUEST_PAGE_HASH))
            .expect("0x617a4d01 must exist in ui.pak");
        let qframe =
            load_layout_from_pak(qframe_pak, LEGACY_F11_QUEST_FRAME_HASH).expect("load 0x30cd8627");
        let qpage =
            load_layout_from_pak(qpage_pak, LEGACY_F11_QUEST_PAGE_HASH).expect("load 0x617a4d01");
        let mut quest_layout = compose_legacy_quest_log_layout(&qframe, &qpage);
        if let Some(height) = detail_height {
            let detail = quest_layout.index_of("MsgBox_TaskStep").unwrap();
            quest_layout.sections[detail]
                .explicit
                .insert("Height", jx2_ui::RawValue::text(height.to_string()));
        }
        docs.push(quest_layout);

        let qcancel_pak = archives
            .iter()
            .find(|p| p.contains_hash(LEGACY_TASK_CANCEL_HASH))
            .expect("0x425c3f5d must exist in ui.pak");
        let qcancel =
            load_layout_from_pak(qcancel_pak, LEGACY_TASK_CANCEL_HASH).expect("load 0x425c3f5d");
        docs.push(prepare_legacy_task_cancel_layout(&qcancel));
    }
    let mut loader = LayoutLoader::from_docs(docs);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(
        loader,
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    shell.set_sprite_dimensions(Box::new(source));
    let mut host = world_host(vfs, shell);
    bind_local_player(&mut host);
    host
}

fn key_down(code: KeyCode, is_repeat: bool) -> InputEvent {
    InputEvent::KeyDown { code, is_repeat }
}

fn mouse_down(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseDown {
        button: MouseButton::Left,
        logical: pos,
    }
}

fn mouse_up(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseUp {
        button: MouseButton::Left,
        logical: pos,
    }
}

fn click_point(host: &mut ScreenHost, point: PointI, now_ms: u32, metrics: &FixedMetrics) {
    let pos = (point.x as f32, point.y as f32);
    let _ = host.handle_input(&mouse_down(pos), now_ms, metrics);
    let _ = host.handle_input(&mouse_up(pos), now_ms + 1, metrics);
}

fn widget_rect_and_center(
    host: &ScreenHost,
    hash: u32,
    name: &str,
) -> (jx2_ui::WidgetId, RectI, PointI) {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .expect("screen must be open");
    let id = screen
        .tree
        .find(name)
        .unwrap_or_else(|| panic!("widget {name} missing"));
    let rect = screen.tree.widget(id).unwrap().absolute;
    (id, rect, rect.center())
}

#[test]
fn f11_script_controls_toggle_help_acceptable_tab_and_detail_scroll() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = legacy_pak_host(&vfs);

    assert_eq!(
        host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics)
            .opened,
        Some(LEGACY_F11_QUEST_FRAME_HASH)
    );

    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F11_QUEST_FRAME_HASH)
        .unwrap();
    let tip_id = screen.tree.find("TxtCanBeReceivedTip").unwrap();
    assert!(screen
        .tree
        .widget(tip_id)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));

    let (_, _, scroll_index_center) =
        widget_rect_and_center(&host, LEGACY_F11_QUEST_FRAME_HASH, "ScrollIndex_Btn");
    let (scroll_btn_id, _, _) =
        widget_rect_and_center(&host, LEGACY_F11_QUEST_FRAME_HASH, "ScrollIndex_Btn");
    {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F11_QUEST_FRAME_HASH)
            .unwrap();
        assert!(screen.tree.is_visible(scroll_btn_id));
        assert_eq!(
            screen.tree.hit_test_interactive(scroll_index_center),
            Some(scroll_btn_id),
            "ScrollIndex_Btn center must be visible and unoccluded"
        );
    }

    let (_, _, help_center) = widget_rect_and_center(&host, LEGACY_F11_QUEST_FRAME_HASH, "BtnHelp");
    click_point(&mut host, help_center, 20, &metrics);
    assert!(host
        .draw_list(22, &metrics)
        .texts()
        .any(|t| t.text.contains("F11 HELP:")));

    click_point(&mut host, help_center, 30, &metrics);
    assert!(!host
        .draw_list(32, &metrics)
        .texts()
        .any(|t| t.text.contains("F11 HELP:")));

    click_point(&mut host, scroll_index_center, 40, &metrics);
    let expected_can_view = host.world_session().unwrap().acceptable_quests_view();
    assert!(!expected_can_view.can_receive.is_empty());
    assert!(!expected_can_view.cannot_receive.is_empty());

    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F11_QUEST_FRAME_HASH)
        .unwrap();
    let tip = screen.tree.widget(tip_id).unwrap();
    assert!(!tip.flags.contains(WidgetFlags::HIDDEN));
    assert_eq!(
        tip.props.get_text("$Text").as_deref(),
        Some(format!("Acceptable ({})", expected_can_view.can_receive.len()).as_str())
    );

    let layout_names = [
        "TxtCanBeReceivedTip",
        "TxtNoCanBeReceivedTask",
        "TxtCanNotBeReceivedTip",
        "TxtNoCanNotBeReceivedTask",
        "TxtLevelLimitTip",
        "TxtTitleTaskList",
        "ScrollIndex",
    ];
    let abs_rects: Vec<RectI> = layout_names
        .iter()
        .map(|name| {
            screen
                .tree
                .widget(screen.tree.find(name).unwrap())
                .unwrap()
                .absolute
        })
        .collect();
    for i in 0..abs_rects.len() {
        for j in (i + 1)..abs_rects.len() {
            assert!(
                abs_rects[i].intersect(&abs_rects[j]).is_empty(),
                "{} {:?} overlaps {} {:?}",
                layout_names[i],
                abs_rects[i],
                layout_names[j],
                abs_rects[j]
            );
        }
    }

    let first_row_label = format!(
        "{} (Lv.{}) [{}]",
        expected_can_view.can_receive[0].name,
        expected_can_view.can_receive[0].level,
        if expected_can_view.can_receive[0].can_accept {
            "ACCEPT"
        } else {
            "LOCKED"
        }
    );
    let tracked_row_label = format!(
        "{} (Lv.{}) [{}]",
        expected_can_view.can_receive[1].name,
        expected_can_view.can_receive[1].level,
        if expected_can_view.can_receive[1].can_accept {
            "ACCEPT"
        } else {
            "LOCKED"
        }
    );
    let draw_acceptable = host.draw_list(45, &metrics);
    assert!(draw_acceptable
        .texts()
        .any(|t| t.text.as_ref() == first_row_label.as_str()));
    let detail_y_before = draw_acceptable
        .texts()
        .find(|t| t.text.as_ref() == tracked_row_label.as_str())
        .expect("second task-can row drawn")
        .rect
        .y;

    let (_, _, scroll_down2_center) =
        widget_rect_and_center(&host, LEGACY_F11_QUEST_FRAME_HASH, "BtnScrollDown2");
    click_point(&mut host, scroll_down2_center, 50, &metrics);
    let draw_scrolled_down = host.draw_list(55, &metrics);
    let detail_y_after_down = draw_scrolled_down
        .texts()
        .find(|t| t.text.as_ref() == tracked_row_label.as_str())
        .expect("second task-can row drawn after scroll down")
        .rect
        .y;
    assert_eq!(detail_y_after_down - detail_y_before, -20);

    let (_, _, scroll_up2_center) =
        widget_rect_and_center(&host, LEGACY_F11_QUEST_FRAME_HASH, "BtnScrollUp2");
    click_point(&mut host, scroll_up2_center, 60, &metrics);
    let draw_scrolled_up = host.draw_list(65, &metrics);
    let detail_y_after_up = draw_scrolled_up
        .texts()
        .find(|t| t.text.as_ref() == tracked_row_label.as_str())
        .expect("second task-can row drawn after scroll up")
        .rect
        .y;
    assert_eq!(detail_y_after_up - detail_y_after_down, 20);

    click_point(&mut host, scroll_index_center, 110, &metrics);
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F11_QUEST_FRAME_HASH)
        .unwrap();
    assert!(screen
        .tree
        .widget(tip_id)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
}

#[test]
fn f11_selecting_new_quest_resets_detail_scroll_and_list_scroll_button_advances() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = legacy_pak_host(&vfs);
    host.world_session_mut()
        .unwrap()
        .quest_catalog_mut()
        .insert_main_event_desc(
            700,
            std::iter::repeat_n("Follow the path to the bridge.", 18)
                .collect::<Vec<_>>()
                .join("\n"),
        );

    for id in 700u16..712 {
        host.world_session_mut()
            .unwrap()
            .quest_catalog_mut()
            .insert_main_event(
                id,
                MainEventDef {
                    title: format!("MAIN {id}"),
                    finish_step: 3,
                },
            );
        feed_s2c(
            &mut host,
            &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
                task_id: u32::from(id),
                value: 1,
            }),
        );
    }

    assert_eq!(
        host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics)
            .opened,
        Some(LEGACY_F11_QUEST_FRAME_HASH)
    );

    let draw_open = host.draw_list(12, &metrics);
    let list_header = draw_open
        .texts()
        .find(|t| t.text.as_ref() == "WORLD QUESTS")
        .expect("visual row 0 WORLD QUESTS header must be drawn");
    let list_area_x = list_header.rect.x;
    let list_area_top = list_header.rect.y;

    let first_entry_pos = draw_open
        .texts()
        .find(|t| t.text.as_ref() == "MAIN 700 - IN PROGRESS")
        .expect("1st quest entry MAIN 700 drawn")
        .rect
        .center();
    let _ = host.handle_input(
        &mouse_down((first_entry_pos.x as f32, first_entry_pos.y as f32)),
        20,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((first_entry_pos.x as f32, first_entry_pos.y as f32)),
        21,
        &metrics,
    );

    let baseline_step_y = host
        .draw_list(22, &metrics)
        .texts()
        .find(|t| t.text.as_ref() == "STEP 1/3")
        .expect("detail STEP 1/3 drawn for selected quest")
        .rect
        .y;

    let (_, _, scroll_down2_center) =
        widget_rect_and_center(&host, LEGACY_F11_QUEST_FRAME_HASH, "BtnScrollDown2");
    click_point(&mut host, scroll_down2_center, 30, &metrics);
    let scrolled_step_y = host
        .draw_list(32, &metrics)
        .texts()
        .find(|t| t.text.as_ref() == "STEP 1/3")
        .expect("detail STEP 1/3 drawn after detail scroll")
        .rect
        .y;
    assert_eq!(scrolled_step_y - baseline_step_y, -20);

    let second_entry_pos = host
        .draw_list(33, &metrics)
        .texts()
        .find(|t| t.text.as_ref() == "MAIN 701 - IN PROGRESS")
        .expect("2nd quest entry MAIN 701 drawn")
        .rect
        .center();
    let _ = host.handle_input(
        &mouse_down((second_entry_pos.x as f32, second_entry_pos.y as f32)),
        40,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((second_entry_pos.x as f32, second_entry_pos.y as f32)),
        41,
        &metrics,
    );

    let reset_step_y = host
        .draw_list(42, &metrics)
        .texts()
        .find(|t| t.text.as_ref() == "STEP 1/3")
        .expect("detail STEP 1/3 drawn after selecting 2nd quest")
        .rect
        .y;
    assert_eq!(reset_step_y, baseline_step_y);

    let (list_scroll_btn_id, _, list_scroll_btn_center) =
        widget_rect_and_center(&host, LEGACY_F11_QUEST_FRAME_HASH, "ListIndex_Scroll_Btn");
    {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F11_QUEST_FRAME_HASH)
            .unwrap();
        assert_eq!(
            screen.tree.hit_test_interactive(list_scroll_btn_center),
            Some(list_scroll_btn_id)
        );
    }

    click_point(&mut host, list_scroll_btn_center, 50, &metrics);
    let draw_after_list_scroll = host.draw_list(52, &metrics);
    assert!(!draw_after_list_scroll
        .texts()
        .any(|t| t.text.as_ref() == "WORLD QUESTS"));
    let top_row_after = draw_after_list_scroll
        .texts()
        .filter(|t| t.rect.x == list_area_x && t.rect.y >= list_area_top)
        .min_by_key(|t| t.rect.y)
        .expect("top visible row after ListIndex_Scroll_Btn click");
    assert_eq!(top_row_after.text.as_ref(), "MAIN 700 - IN PROGRESS");
}

#[test]
fn f11_open_auto_selects_legacy_beginner_quest_with_brief_and_yellow_step() {
    let vfs = fixture_vfs(["update_c.pak", "settings.pak", "ui.pak", "image.pak"]);
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = legacy_pak_host(&vfs);
    feed_s2c(
        &mut host,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 1,
            value: 100,
        }),
    );
    let view = host.world_session().unwrap().quest_log_view();
    let beginner = view
        .entries
        .iter()
        .find(|entry| entry.task_value_id == Some(1))
        .expect("beginner quest projected from the mounted archives");
    assert!(!beginner.description.trim().is_empty());

    assert_eq!(
        host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics)
            .opened,
        Some(LEGACY_F11_QUEST_FRAME_HASH)
    );
    let (_, detail_area, _) =
        widget_rect_and_center(&host, LEGACY_F11_QUEST_FRAME_HASH, "MsgBox_TaskStep");
    let draw = host.draw_list(12, &metrics);
    let detail_text = |label: &str| {
        draw.texts()
            .find(|text| {
                text.text.as_ref() == label
                    && !text.scissor.is_empty()
                    && text.scissor.intersect(&detail_area) == text.scissor
            })
            .unwrap_or_else(|| panic!("missing quest detail: {label}"))
    };
    detail_text("Nhiệm vụ hướng dẫn Tân Thủ");
    detail_text(&beginner.description);
    assert_eq!(detail_text("*Bái kiến Dã Tẩu.").color, [255, 255, 0]);
}

#[test]
fn f11_long_description_expands_preserves_color_tags_and_scrolls_by_wheel() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = legacy_pak_host(&vfs);
    let tagged_line = "<color=yellow>Follow the path past the bridge.</color>";
    let description = std::iter::repeat_n(tagged_line, 18)
        .collect::<Vec<_>>()
        .join("<enter>");
    let catalog = host.world_session_mut().unwrap().quest_catalog_mut();
    catalog.insert_main_event(
        700,
        MainEventDef {
            title: "Bridge Crossing".to_string(),
            finish_step: 3,
        },
    );
    catalog.insert_main_event_desc(700, description.clone());
    feed_s2c(
        &mut host,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 700,
            value: 1,
        }),
    );
    assert_eq!(
        host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics)
            .opened,
        Some(LEGACY_F11_QUEST_FRAME_HASH)
    );
    let (_, detail_area, center) =
        widget_rect_and_center(&host, LEGACY_F11_QUEST_FRAME_HASH, "MsgBox_TaskStep");
    let draw = host.draw_list(12, &metrics);
    let before = draw
        .texts()
        .find(|text| text.text.as_ref() == description)
        .expect("description retains original rich-text markup");
    assert_eq!(before.rect.height, 18 * 16 + 4);
    assert_eq!(before.v_align, 0);
    assert_eq!(before.scissor, before.rect.intersect(&detail_area));

    host.handle_input(
        &InputEvent::MouseMove {
            logical: (center.x as f32, center.y as f32),
            physical: (f64::from(center.x), f64::from(center.y)),
        },
        20,
        &metrics,
    );
    let wheel = host.handle_input(
        &InputEvent::MouseWheel {
            delta_x: 0.0,
            delta_y: -1.0,
        },
        21,
        &metrics,
    );
    assert!(wheel.consumed && wheel.redraw);
    let scrolled = host.draw_list(22, &metrics);
    let after = scrolled
        .texts()
        .find(|text| text.text.as_ref() == description)
        .expect("description still visible after scrolling");
    assert_eq!(after.rect.y, before.rect.y - 20);
    let list_row_y = |draw: &jx2_ui::DrawList| {
        draw.texts()
            .find(|text| text.text.as_ref() == "Bridge Crossing - IN PROGRESS")
            .expect("quest list row visible")
            .rect
            .y
    };
    assert_eq!(list_row_y(&scrolled), list_row_y(&draw));
}

fn configure_cross_map_100_to_200(host: &mut ScreenHost) {
    feed_s2c(
        host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    let session = host.world_session_mut().unwrap();
    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 2, 2));
    for ry in 0..=2 {
        for rx in 0..=2 {
            grid.insert_raw_region(RegionCoord::new(rx, ry), [[0u8; 32]; 16]);
        }
    }
    session.sim.world.obstacle_grid = Some(grid);
    let graph = WorldPathGraph::parse(
        "SourceMapId\tTargetMapId\tType\tSourceScriptFile\tPosition_0\n\
         100\t200\t3\t\\script\\trap\\100_200.lua\t10;10\n",
        None,
    )
    .expect("parse fixture graph");
    session.attach_world_path(graph);
}

fn setup_cancellable_gtask_with_action_point(host: &mut ScreenHost, task_id: u16, title: &str) {
    configure_cross_map_100_to_200(host);
    {
        let session = host.world_session_mut().unwrap();
        session.quest_catalog_mut().parse_gtask_main_bytes(
            format!(
                "Task_Name\tTask_ID\tTask_Flag\tFrom_NPC\tTo_NPC\tEx_Condition\tFinish_Condition\tTask_Action\tTask_Prize\tCancel_Task\tSkip_Task\r\n\
                 Comment\tComment\t\t\t\t\t\t\t\t\r\n\
                 {title}\t{task_id}\t0\tElder\tElder\t\t\t\t30020\t1\t-1\r\n"
            )
            .as_bytes(),
        );
        session.quest_catalog_mut().parse_f11_right_bytes(
            format!(
                "Task_ID\tMotherID\tTask_Target\tTask_Describe\tPrize_ID\tLevel\tTop\tValue2\tRemark\r\n\
                 {task_id}\t0\tVisit <ActionPoint=Bianjing Elder,talk,200,512,512>Bianjing Elder</ActionPoint>\tShort desc.\t30020\t10\t0\t\t\r\n"
            )
            .as_bytes(),
        );
        let lo = (task_id & 0xff) as u8;
        let hi = (task_id >> 8) as u8;
        assert!(session.feed_network_frame(&[0x33, 0x18, 0, 0, 1, 0, lo, hi, 0, 0]));
        let _ = session.drain_outbound_packets();
    }
}

#[test]
fn f11_acceptable_tab_ignores_hidden_rows_and_detail_actions() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = legacy_pak_host(&vfs);
    setup_cancellable_gtask_with_action_point(&mut host, 950, "Hidden Guard Hunt");

    for id in 700u16..708 {
        host.world_session_mut()
            .unwrap()
            .quest_catalog_mut()
            .insert_main_event(
                id,
                MainEventDef {
                    title: format!("MAIN {id}"),
                    finish_step: 3,
                },
            );
        feed_s2c(
            &mut host,
            &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
                task_id: u32::from(id),
                value: 1,
            }),
        );
    }

    assert_eq!(
        host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics)
            .opened,
        Some(LEGACY_F11_QUEST_FRAME_HASH)
    );

    let draw_open = host.draw_list(12, &metrics);
    let target_row = draw_open
        .texts()
        .find(|t| t.text.as_ref().starts_with("Hidden Guard Hunt - "))
        .expect("target GTask row drawn")
        .rect
        .center();
    click_point(&mut host, target_row, 20, &metrics);

    let other_row_center = host
        .draw_list(21, &metrics)
        .texts()
        .find(|t| t.text.as_ref() == "MAIN 700 - IN PROGRESS")
        .expect("MAIN 700 entry drawn on active tab")
        .rect
        .center();

    let draw_detail = host.draw_list(22, &metrics);
    let go_btn_center = draw_detail
        .texts()
        .find(|t| t.text.as_ref().starts_with("GO TO:"))
        .expect("GO TO button drawn")
        .rect
        .center();
    let cancel_btn_center = draw_detail
        .texts()
        .find(|t| t.text.as_ref() == "CANCEL QUEST")
        .expect("CANCEL QUEST button drawn")
        .rect
        .center();

    // Switch to acceptable tab and scroll its detail rows down by one step.
    let (_, _, scroll_index_center) =
        widget_rect_and_center(&host, LEGACY_F11_QUEST_FRAME_HASH, "ScrollIndex_Btn");
    click_point(&mut host, scroll_index_center, 30, &metrics);

    let can_view = host.world_session().unwrap().acceptable_quests_view();
    let tracked_can = &can_view.can_receive[1];
    let tracked_can_label = format!(
        "{} (Lv.{}) [{}]",
        tracked_can.name,
        tracked_can.level,
        if tracked_can.can_accept {
            "ACCEPT"
        } else {
            "LOCKED"
        }
    );
    let baseline_tracked_y = host
        .draw_list(35, &metrics)
        .texts()
        .find(|t| t.text.as_ref() == tracked_can_label.as_str())
        .expect("tracked acceptable row drawn before scroll")
        .rect
        .y;

    let (_, _, scroll_down2_center) =
        widget_rect_and_center(&host, LEGACY_F11_QUEST_FRAME_HASH, "BtnScrollDown2");
    click_point(&mut host, scroll_down2_center, 40, &metrics);

    let scrolled_y = host
        .draw_list(45, &metrics)
        .texts()
        .find(|t| t.text.as_ref() == tracked_can_label.as_str())
        .expect("tracked acceptable row drawn after scroll down")
        .rect
        .y;
    assert_eq!(scrolled_y - baseline_tracked_y, -20);

    // Clicking hidden detail button rects on acceptable tab must neither navigate nor open cancel modal.
    let _ = host.handle_input(
        &mouse_down((go_btn_center.x as f32, go_btn_center.y as f32)),
        50,
        &metrics,
    );
    assert!(!host.world_session().unwrap().has_active_cross_map_plan());
    let _ = host.handle_input(
        &mouse_up((go_btn_center.x as f32, go_btn_center.y as f32)),
        51,
        &metrics,
    );

    let cancel_click = host.handle_input(
        &mouse_down((cancel_btn_center.x as f32, cancel_btn_center.y as f32)),
        60,
        &metrics,
    );
    assert_ne!(cancel_click.opened, Some(LEGACY_TASK_CANCEL_HASH));
    let _ = host.handle_input(
        &mouse_up((cancel_btn_center.x as f32, cancel_btn_center.y as f32)),
        61,
        &metrics,
    );

    // Clicking inside list_area (both a visible Txt* tip and a hidden active row) must not change
    // selection or reset detail_scroll_offset.
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F11_QUEST_FRAME_HASH)
        .unwrap();
    let list_rect = screen
        .tree
        .widget(screen.tree.find("ListIndex").unwrap())
        .unwrap()
        .absolute;
    let tip_rect = screen
        .tree
        .widget(screen.tree.find("TxtCanNotBeReceivedTip").unwrap())
        .unwrap()
        .absolute;
    let tip_in_list_rect = tip_rect.intersect(&list_rect);
    assert!(
        !tip_in_list_rect.is_empty(),
        "TxtCanNotBeReceivedTip overlaps list_area"
    );
    let tip_in_list = tip_in_list_rect.center();

    click_point(&mut host, tip_in_list, 70, &metrics);
    click_point(&mut host, other_row_center, 80, &metrics);

    let y_after_list_clicks = host
        .draw_list(85, &metrics)
        .texts()
        .find(|t| t.text.as_ref() == tracked_can_label.as_str())
        .expect("tracked acceptable row still drawn")
        .rect
        .y;
    assert_eq!(
        y_after_list_clicks, scrolled_y,
        "clicking hidden active rows or Txt* tips on acceptable tab must not reset detail_scroll_offset"
    );

    // Toggle back to active tab: original selection must still be active (not MAIN 700).
    click_point(&mut host, scroll_index_center, 90, &metrics);
    let draw_back = host.draw_list(95, &metrics);
    assert!(
        draw_back
            .texts()
            .any(|t| t.text.as_ref().starts_with("GO TO:"))
            && draw_back.texts().any(|t| t.text.as_ref() == "CANCEL QUEST"),
        "previously selected quest with detail buttons must remain selected"
    );
}

#[test]
fn f11_help_shifts_detail_action_hit_testing_with_rendered_buttons() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = legacy_pak_host(&vfs);
    setup_cancellable_gtask_with_action_point(&mut host, 951, "Shifted Help Quest");

    assert_eq!(
        host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics)
            .opened,
        Some(LEGACY_F11_QUEST_FRAME_HASH)
    );

    let draw_open = host.draw_list(12, &metrics);
    let row_pos = draw_open
        .texts()
        .find(|t| t.text.as_ref().starts_with("Shifted Help Quest - "))
        .expect("target quest row drawn")
        .rect
        .center();
    click_point(&mut host, row_pos, 20, &metrics);

    let draw_before_help = host.draw_list(22, &metrics);
    let go_rect_before = draw_before_help
        .texts()
        .find(|t| t.text.as_ref().starts_with("GO TO:"))
        .expect("GO TO drawn before help")
        .rect;
    let cancel_rect_before = draw_before_help
        .texts()
        .find(|t| t.text.as_ref() == "CANCEL QUEST")
        .expect("CANCEL QUEST drawn before help")
        .rect;

    let (_, _, help_center) = widget_rect_and_center(&host, LEGACY_F11_QUEST_FRAME_HASH, "BtnHelp");
    click_point(&mut host, help_center, 30, &metrics);

    let draw_with_help = host.draw_list(32, &metrics);
    assert!(draw_with_help.texts().any(|t| t.text.contains("F11 HELP:")));
    let go_rect_after = draw_with_help
        .texts()
        .find(|t| t.text.as_ref().starts_with("GO TO:"))
        .expect("GO TO drawn after help")
        .rect;
    let cancel_rect_after = draw_with_help
        .texts()
        .find(|t| t.text.as_ref() == "CANCEL QUEST")
        .expect("CANCEL QUEST drawn after help")
        .rect;
    assert_eq!(go_rect_after.y - go_rect_before.y, 20);
    assert_eq!(cancel_rect_after.y - cancel_rect_before.y, 20);

    // Clicking the stale unshifted top band of the old action button must miss shifted buttons.
    let stale_top_band_pt = (go_rect_before.x + 10, go_rect_before.y + 5);
    let stale_res = host.handle_input(
        &mouse_down((stale_top_band_pt.0 as f32, stale_top_band_pt.1 as f32)),
        40,
        &metrics,
    );
    assert_ne!(stale_res.opened, Some(LEGACY_TASK_CANCEL_HASH));
    assert!(
        !host.world_session().unwrap().has_active_cross_map_plan(),
        "stale unshifted band must not trigger NavigateActionPoint"
    );
    let _ = host.handle_input(
        &mouse_up((stale_top_band_pt.0 as f32, stale_top_band_pt.1 as f32)),
        41,
        &metrics,
    );

    let go_live_center = go_rect_after.center();

    let go_click = host.handle_input(
        &mouse_down((go_live_center.x as f32, go_live_center.y as f32)),
        110,
        &metrics,
    );
    assert!(
        go_click.consumed,
        "shifted GO TO rect must hit NavigateActionPoint"
    );
    assert!(host.world_session().unwrap().has_active_cross_map_plan());
    let _ = host.handle_input(
        &mouse_up((go_live_center.x as f32, go_live_center.y as f32)),
        111,
        &metrics,
    );

    let cancel_live_center = host
        .draw_list(112, &metrics)
        .texts()
        .find(|t| t.text.as_ref() == "CANCEL QUEST")
        .expect("CANCEL QUEST still drawn")
        .rect
        .center();
    assert_eq!(cancel_live_center, cancel_rect_after.center());
    let cancel_click = host.handle_input(
        &mouse_down((cancel_live_center.x as f32, cancel_live_center.y as f32)),
        120,
        &metrics,
    );
    assert_eq!(
        cancel_click.opened,
        Some(LEGACY_TASK_CANCEL_HASH),
        "shifted CANCEL QUEST rect must hit OpenCancelModal"
    );
}

#[test]
fn f11_scrolled_cancel_button_only_hits_below_help_band() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    // Leave one 20 px scroll row under the header so the 24 px button straddles the clip edge.
    let mut host = legacy_pak_host_with_detail_height(&vfs, Some(40));
    setup_cancellable_gtask_with_action_point(&mut host, 951, "Clipped Help Quest");
    assert_eq!(
        host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics)
            .opened,
        Some(LEGACY_F11_QUEST_FRAME_HASH)
    );
    let (_, _, help_center) = widget_rect_and_center(&host, LEGACY_F11_QUEST_FRAME_HASH, "BtnHelp");
    click_point(&mut host, help_center, 20, &metrics);
    assert!(!host
        .draw_list(22, &metrics)
        .texts()
        .any(|t| t.text.as_ref() == "CANCEL QUEST"));

    let (_, _, scroll_down_center) =
        widget_rect_and_center(&host, LEGACY_F11_QUEST_FRAME_HASH, "BtnScrollDown2");
    for step in 0..12 {
        click_point(&mut host, scroll_down_center, 30 + step * 2, &metrics);
    }
    let scrolled = host.draw_list(55, &metrics);
    let help = scrolled
        .texts()
        .find(|t| t.text.starts_with("F11 HELP:"))
        .expect("help header drawn after scrolling");
    let cancel = scrolled
        .texts()
        .find(|t| t.text.as_ref() == "CANCEL QUEST")
        .expect("scrolling brings the cancel button into view");
    let clipped_part = cancel.rect.intersect(&help.rect);
    assert!(
        !clipped_part.is_empty(),
        "the scrolled button must overlap the help band"
    );
    assert_eq!(cancel.scissor.y, help.rect.bottom());

    let clipped = clipped_part.center();
    let clipped_cursor = (clipped.x as f32, clipped.y as f32);
    assert_ne!(
        host.handle_input(&mouse_down(clipped_cursor), 60, &metrics)
            .opened,
        Some(LEGACY_TASK_CANCEL_HASH),
        "the help band must clip the cancel hitbox"
    );
    assert!(!host.world_session().unwrap().has_active_cross_map_plan());
    let _ = host.handle_input(&mouse_up(clipped_cursor), 61, &metrics);

    let visible = cancel.scissor.center();
    let visible_cursor = (visible.x as f32, visible.y as f32);
    assert_eq!(
        host.handle_input(&mouse_down(visible_cursor), 70, &metrics)
            .opened,
        Some(LEGACY_TASK_CANCEL_HASH),
        "the visible part of the scrolled cancel button must open the modal"
    );
}
