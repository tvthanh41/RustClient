use std::path::PathBuf;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_app::GameSession;
use jx2_combat::SkillTable;
use jx2_item::ROOM_BAG;
use jx2_protocol::{
    C2sUseItem, ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cItemSync, ServerPacket,
};
use jx2_screens::host::{
    bind_legacy_skill_bar_widgets, draw_legacy_skill_bar_overlay, draw_skill_tree_popup_overlay,
    prepare_legacy_skill_bar_layout, skill_tree_popup_skill_at, world_item_layouts, ScreenHost,
    SkillBarSelectorMode, SkillBarSelectorState, LEGACY_QUICKBAR_HASH, LEGACY_SKILL_BAR_HASH,
    LEGACY_SKILL_TREE_POPUP_HASH,
};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    load_layout_from_pak, parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, LayoutLoader,
    PointI, ScreenLayer, SpriteKey, WidgetFlags, WndClass, F4_INVENTORY_HASH,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const SYNTHETIC_SKILL_BAR_INI: &[u8] = b"\
[wndMain]\r\n\
._WndType=WndWindow\r\n\
Left=395\r\n\
Top=548\r\n\
Width=86\r\n\
Height=48\r\n\
AutoAglin=1\r\n\
\r\n\
[wndMain_01]\r\n\
Left=507\r\n\
Top=716\r\n\
\r\n\
[wndMain_02]\r\n\
Left=635\r\n\
Top=668\r\n\
\r\n\
[wndMain_03]\r\n\
Left=955\r\n\
Top=1026\r\n\
\r\n\
[ImediaRightSkill]\r\n\
._WndType=WndImage\r\n\
Left=46\r\n\
Top=4\r\n\
Width=36\r\n\
Height=36\r\n\
\r\n\
[RightUseLevelNum]\r\n\
Left=46\r\n\
Top=28\r\n\
Width=36\r\n\
Heigh=12\r\n\
Font=12\r\n\
Color=255,255,255\r\n\
\r\n\
[ImediaLeftSkill]\r\n\
._WndType=WndImage\r\n\
Left=4\r\n\
Top=4\r\n\
Width=36\r\n\
Height=36\r\n\
\r\n\
[LeftUseLevelNum]\r\n\
Left=4\r\n\
Top=28\r\n\
Width=36\r\n\
Height=12\r\n\
Font=12\r\n\
Color=255,255,255\r\n\
\r\n\
[txtCurBooks]\r\n\
._WndType=WndText\r\n\
Left=2\r\n\
Top=40\r\n\
Width=80\r\n\
Height=12\r\n\
$Text=0\r\n";

fn legacy_data_dir() -> Option<PathBuf> {
    let path = std::env::var_os("JX2_TEST_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data"));
    path.is_dir().then_some(path)
}

fn world_vfs_from_data_dir(data_dir: &std::path::Path) -> Arc<VirtualFileSystem> {
    let client_root = data_dir.parent().unwrap_or(data_dir);
    let mut vfs = VirtualFileSystem::new(client_root, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak", "ui.pak", "settings.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        if pak_path.is_file() {
            if let Ok(archive) = PakArchive::open(&pak_path) {
                vfs.add_package(archive);
            }
        }
    }
    Arc::new(vfs)
}

fn synthetic_skill_table(entries: &[(u16, &str)]) -> SkillTable {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock")
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "jx2_skill_bar_test_{}_{}",
        std::process::id(),
        unique
    ));
    let skill_dir = root.join("settings").join("skill");
    std::fs::create_dir_all(&skill_dir).expect("create temp skill dir");
    let mut skills_tsv = String::from("SkillId\tSkillName\n");
    let mut res_tsv = String::from("ID\tIcon\n");
    for &(skill_id, icon_path) in entries {
        skills_tsv.push_str(&format!("{skill_id}\tTestSkill_{skill_id}\n"));
        res_tsv.push_str(&format!("{skill_id}\t{icon_path}\n"));
    }
    std::fs::write(skill_dir.join("skills.txt"), skills_tsv).expect("write skills.txt");
    std::fs::write(skill_dir.join("skill_res.txt"), res_tsv).expect("write skill_res.txt");

    let vfs = VirtualFileSystem::new(&root, FindFileMode::DiskFirst);
    let table = SkillTable::from_vfs(&vfs).expect("load synthetic SkillTable");
    let _ = std::fs::remove_dir_all(&root);
    table
}

#[test]
fn skill_bar_preserves_resolution_variants_parents_children_and_binds_widgets() {
    let mut doc = parse_layout(SYNTHETIC_SKILL_BAR_INI, LEGACY_SKILL_BAR_HASH);
    prepare_legacy_skill_bar_layout(&mut doc);

    let wnd_main_idx = doc
        .sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case("wndMain"))
        .expect("wndMain section");
    assert_eq!(doc.root, Some(wnd_main_idx));

    for variant in ["wndMain_01", "wndMain_02", "wndMain_03"] {
        let sec = doc
            .sections
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(variant))
            .unwrap_or_else(|| panic!("{variant} must be preserved for AutoAglin=1"));
        assert!(
            sec.parent.is_none() && sec.parent_index.is_none(),
            "{variant} must stay unparented for resolution_sections"
        );
    }

    for child in [
        "ImediaRightSkill",
        "RightUseLevelNum",
        "ImediaLeftSkill",
        "LeftUseLevelNum",
        "txtCurBooks",
    ] {
        let sec = doc
            .sections
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(child))
            .unwrap_or_else(|| panic!("missing {child}"));
        assert_eq!(
            sec.parent_index,
            Some(wnd_main_idx),
            "{child} must be reparented to wndMain"
        );
    }

    // 800x600 uses base wndMain Top=548.
    let mut loader_800 = LayoutLoader::from_docs(vec![doc.clone()]);
    loader_800.set_exact_width_overrides(true);
    let mut shell_800 =
        DawnUiShell::new(loader_800, (800, 600), Box::new(MemoryClipboard::default()));
    assert!(shell_800.open_full(LEGACY_SKILL_BAR_HASH, false, false));
    let screen_800 = &mut shell_800.screens_mut()[0];
    bind_legacy_skill_bar_widgets(screen_800);
    let root_800 = screen_800.tree.widget(screen_800.root).expect("wndMain");
    assert_eq!(root_800.absolute.y, 548);

    // 1920x1080 applies wndMain_03 (Top=1026, not 548).
    let mut loader_1920 = LayoutLoader::from_docs(vec![doc]);
    loader_1920.set_exact_width_overrides(true);
    let mut shell_1920 = DawnUiShell::new(
        loader_1920,
        (1920, 1080),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell_1920.open_full(LEGACY_SKILL_BAR_HASH, false, false));
    let screen = &mut shell_1920.screens_mut()[0];
    bind_legacy_skill_bar_widgets(screen);

    let root = screen.tree.widget(screen.root).expect("wndMain");
    assert_eq!(
        root.absolute.y, 1026,
        "1920x1080 viewport must apply wndMain_03 Top=1026"
    );

    for child_name in [
        "ImediaRightSkill",
        "RightUseLevelNum",
        "ImediaLeftSkill",
        "LeftUseLevelNum",
        "txtCurBooks",
    ] {
        let cid = screen
            .tree
            .find(child_name)
            .unwrap_or_else(|| panic!("{child_name} must exist in UiTree"));
        let w = screen.tree.widget(cid).expect("child widget");
        assert_eq!(
            w.parent,
            Some(screen.root),
            "{child_name} must be a direct child of wndMain"
        );
    }

    let books_id = screen.tree.find("txtCurBooks").expect("txtCurBooks");
    assert!(
        screen
            .tree
            .widget(books_id)
            .expect("txtCurBooks")
            .flags
            .contains(WidgetFlags::HIDDEN),
        "txtCurBooks must be hidden"
    );

    for level_name in ["LeftUseLevelNum", "RightUseLevelNum"] {
        let lid = screen.tree.find(level_name).expect("level widget");
        let w = screen.tree.widget(lid).expect("level widget");
        assert_eq!(
            w.class,
            WndClass::WndText,
            "{level_name} must be bound to WndText"
        );
        assert!(!w.flags.contains(WidgetFlags::DUMMY));
        assert!(w.local.height > 0, "{level_name} must have non-zero height");
    }
}

#[test]
fn skill_bar_selected_skill_renders_icon_quad_and_level_text_and_solid_fallback() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut doc = parse_layout(SYNTHETIC_SKILL_BAR_INI, LEGACY_SKILL_BAR_HASH);
    prepare_legacy_skill_bar_layout(&mut doc);

    let mut loader = LayoutLoader::from_docs(vec![doc]);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(loader, (800, 600), Box::new(MemoryClipboard::default()));
    assert!(shell.open_full(LEGACY_SKILL_BAR_HASH, false, false));
    bind_legacy_skill_bar_widgets(&mut shell.screens_mut()[0]);
    let screen = &shell.screens()[0];

    let vfs = world_vfs_from_data_dir(&data_dir);
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation");
    let left_id = 42;
    let right_id = 43;
    let left_icon = r"\uimage\skill\test_42.spr";
    let right_icon = r"\uimage\skill\test_43.spr";
    sim.world.skills = synthetic_skill_table(&[(left_id, left_icon), (right_id, right_icon)]);
    let mut session = GameSession::new(sim);

    // No left_skill/right_skill => no overlay quads or texts.
    let mut empty_list = DrawList::default();
    draw_legacy_skill_bar_overlay(screen, &session, &mut empty_list);
    assert!(empty_list.items.is_empty());

    // Distinct left_skill = Some((42, 5)), right_skill = Some((43, 9)) => distinct L/R icons and levels.
    session.left_skill = Some((left_id, 5));
    session.right_skill = Some((right_id, 9));
    let mut active_list = DrawList::default();
    draw_legacy_skill_bar_overlay(screen, &session, &mut active_list);

    let left_key = SpriteKey::from_path_bytes(left_icon.as_bytes(), 0);
    let right_key = SpriteKey::from_path_bytes(right_icon.as_bytes(), 0);
    for (slot_name, expected_key, wrong_key) in [
        ("ImediaLeftSkill", left_key, right_key),
        ("ImediaRightSkill", right_key, left_key),
    ] {
        let wid = screen.tree.find(slot_name).expect("slot widget");
        let rect = screen.tree.widget(wid).expect("slot widget").absolute;
        let quad = active_list
            .quads()
            .find(|q| q.widget == wid && q.key == expected_key)
            .unwrap_or_else(|| panic!("expected skill .spr quad inside {slot_name}"));
        assert_eq!(quad.dst, rect);
        assert!(
            !active_list
                .quads()
                .any(|q| q.widget == wid && q.key == wrong_key),
            "{slot_name} must not render the opposite slot's icon"
        );
    }

    for (level_name, expected_lvl) in [("LeftUseLevelNum", "5"), ("RightUseLevelNum", "9")] {
        let wid = screen.tree.find(level_name).expect("level widget");
        let rect = screen.tree.widget(wid).expect("level widget").absolute;
        let text = active_list
            .items
            .iter()
            .find_map(|item| match item {
                DrawItem::Text(t) if t.widget == wid => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("expected level text inside {level_name}"));
        assert_eq!(text.text.as_ref(), expected_lvl);
        assert_eq!(text.rect, rect);
    }

    // Asymmetric Some / None: left_skill = Some((42, 5)), right_skill = None => only Left emits.
    session.left_skill = Some((left_id, 5));
    session.right_skill = None;
    let mut left_only_list = DrawList::default();
    draw_legacy_skill_bar_overlay(screen, &session, &mut left_only_list);
    let left_wid = screen.tree.find("ImediaLeftSkill").expect("left slot");
    let right_wid = screen.tree.find("ImediaRightSkill").expect("right slot");
    let left_lvl_wid = screen.tree.find("LeftUseLevelNum").expect("left level");
    let right_lvl_wid = screen.tree.find("RightUseLevelNum").expect("right level");
    assert!(left_only_list
        .quads()
        .any(|q| q.widget == left_wid && q.key == left_key));
    assert!(left_only_list
        .items
        .iter()
        .any(|item| matches!(item, DrawItem::Text(t) if t.widget == left_lvl_wid && t.text.as_ref() == "5")));
    assert!(!left_only_list.quads().any(|q| q.widget == right_wid));
    assert!(!left_only_list
        .items
        .iter()
        .any(|item| matches!(item, DrawItem::Text(t) if t.widget == right_lvl_wid)));

    // Unknown skill icon => falls back to SpriteKey::SOLID + distinct L/R level texts.
    session.left_skill = Some((998, 2));
    session.right_skill = Some((999, 3));
    let mut fallback_list = DrawList::default();
    draw_legacy_skill_bar_overlay(screen, &session, &mut fallback_list);

    assert!(
        fallback_list
            .quads()
            .any(|q| q.widget == left_wid && q.key == SpriteKey::SOLID),
        "missing left icon path must fall back to SpriteKey::SOLID"
    );
    assert!(
        fallback_list
            .quads()
            .any(|q| q.widget == right_wid && q.key == SpriteKey::SOLID),
        "missing right icon path must fall back to SpriteKey::SOLID"
    );
    assert!(fallback_list
        .items
        .iter()
        .any(|item| matches!(item, DrawItem::Text(t) if t.widget == left_lvl_wid && t.text.as_ref() == "2")));
    assert!(fallback_list
        .items
        .iter()
        .any(|item| matches!(item, DrawItem::Text(t) if t.widget == right_lvl_wid && t.text.as_ref() == "3")));
}

#[test]
fn skill_bar_renders_through_screen_host_draw_list() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let vfs = world_vfs_from_data_dir(&data_dir);

    // Load real 0xbf32c1af from update_c.pak (or ui.pak) and normalize.
    let mut skill_bar_doc = None;
    for pak_name in ["update_c.pak", "ui.pak"] {
        let pak_path = data_dir.join(pak_name);
        if let Ok(archive) = PakArchive::open(&pak_path) {
            if archive.contains_hash(LEGACY_SKILL_BAR_HASH) {
                if let Ok(mut doc) = load_layout_from_pak(&archive, LEGACY_SKILL_BAR_HASH) {
                    prepare_legacy_skill_bar_layout(&mut doc);
                    skill_bar_doc = Some(doc);
                    break;
                }
            }
        }
    }
    let skill_bar_doc = skill_bar_doc.expect("0xbf32c1af must exist in update_c.pak or ui.pak");

    // Verify 1920x1080 real PAK positioning (`wndMain_03` Top=1026).
    let mut docs = world_item_layouts();
    docs.push(skill_bar_doc);
    let mut loader = LayoutLoader::from_docs(docs);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(loader, (1920, 1080), Box::new(MemoryClipboard::default()));
    assert!(shell.open_full(LEGACY_SKILL_BAR_HASH, false, false));
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_SKILL_BAR_HASH)
    {
        bind_legacy_skill_bar_widgets(screen);
    }

    let mut host = ScreenHost::new((1920, 1080), shell);
    let mut sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let left_id = 42;
    let right_id = 43;
    let left_icon = r"\uimage\skill\host_42.spr";
    let right_icon = r"\uimage\skill\host_43.spr";
    sim.world.skills = synthetic_skill_table(&[(left_id, left_icon), (right_id, right_icon)]);
    let mut session = GameSession::new(sim);
    session.left_skill = Some((left_id, 5));
    session.right_skill = Some((right_id, 9));
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");

    let (root_top, left_slot_id, left_lvl_id, right_slot_id, right_lvl_id, books_id) = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_SKILL_BAR_HASH)
            .expect("KUiSkillBar open");
        let root_top = screen.tree.widget(screen.root).expect("wndMain").absolute.y;
        let left_slot_id = screen
            .tree
            .find("ImediaLeftSkill")
            .expect("ImediaLeftSkill");
        let left_lvl_id = screen
            .tree
            .find("LeftUseLevelNum")
            .expect("LeftUseLevelNum");
        let right_slot_id = screen
            .tree
            .find("ImediaRightSkill")
            .expect("ImediaRightSkill");
        let right_lvl_id = screen
            .tree
            .find("RightUseLevelNum")
            .expect("RightUseLevelNum");
        let books_id = screen.tree.find("txtCurBooks").expect("txtCurBooks");
        assert!(screen
            .tree
            .widget(books_id)
            .expect("txtCurBooks")
            .flags
            .contains(WidgetFlags::HIDDEN));
        (
            root_top,
            left_slot_id,
            left_lvl_id,
            right_slot_id,
            right_lvl_id,
            books_id,
        )
    };
    assert_eq!(
        root_top, 1026,
        "real 0xbf32c1af at 1920x1080 must position wndMain at Top=1026"
    );

    let metrics = FixedMetrics { per_char: 7 };
    let draw = host.draw_list(100, &metrics);
    let left_key = SpriteKey::from_path_bytes(left_icon.as_bytes(), 0);
    let right_key = SpriteKey::from_path_bytes(right_icon.as_bytes(), 0);
    assert!(
        draw.quads()
            .any(|q| q.widget == left_slot_id && q.key == left_key),
        "ScreenHost::draw_list must emit left skill .spr quad inside ImediaLeftSkill"
    );
    assert!(
        draw.items
            .iter()
            .any(|item| matches!(item, DrawItem::Text(t) if t.widget == left_lvl_id && t.text.as_ref() == "5")),
        "ScreenHost::draw_list must emit level '5' inside LeftUseLevelNum"
    );
    assert!(
        draw.quads()
            .any(|q| q.widget == right_slot_id && q.key == right_key),
        "ScreenHost::draw_list must emit right skill .spr quad inside ImediaRightSkill"
    );
    assert!(
        draw.items
            .iter()
            .any(|item| matches!(item, DrawItem::Text(t) if t.widget == right_lvl_id && t.text.as_ref() == "9")),
        "ScreenHost::draw_list must emit level '9' inside RightUseLevelNum"
    );
    assert!(
        !draw
            .items
            .iter()
            .any(|item| matches!(item, DrawItem::Text(t) if t.widget == books_id)),
        "hidden txtCurBooks must not emit any text"
    );
}

const SYNTHETIC_SKILL_TREE_POPUP_INI: &[u8] = b"\
[Main]\r\n\
LeftBtnPos=740,400\r\n\
RightBtnPos=740,400\r\n\
BtnSize=40,40\r\n";

fn load_pak_doc(data_dir: &std::path::Path, hash: u32) -> Option<LayoutDoc> {
    for pak_name in ["update_c.pak", "ui.pak"] {
        let pak_path = data_dir.join(pak_name);
        if let Ok(archive) = PakArchive::open(&pak_path) {
            if archive.contains_hash(hash) {
                if let Ok(doc) = load_layout_from_pak(&archive, hash) {
                    return Some(doc);
                }
            }
        }
    }
    None
}

fn synthetic_combat_skill_table() -> SkillTable {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock")
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "jx2_skill_tree_popup_test_{}_{}",
        std::process::id(),
        unique
    ));
    let skill_dir = root.join("settings").join("skill");
    std::fs::create_dir_all(&skill_dir).expect("create temp skill dir");
    let skills_tsv = "\
ID\tName\tType\tMaxLevel\tWeaponLimit\tCastInLeftKey\n\
1\tUnarmedAttack\t-1\t1\t32768\t1\n\
103\tPassiveMastery\t3\t20\t-1\t0\n\
105\tRightOnlyPalm\t1\t20\t-1\t0\n\
107\tLeftRightStrike\t1\t20\t-1\t1\n\
113\tRightOnlyUltimate\t1\t20\t-1\t0\n\
201\tExtraL1\t1\t20\t-1\t1\n\
202\tExtraL2\t1\t20\t-1\t1\n\
203\tExtraL3\t1\t20\t-1\t1\n\
204\tExtraL4\t1\t20\t-1\t1\n\
205\tExtraL5\t1\t20\t-1\t1\n\
206\tExtraL6\t1\t20\t-1\t1\n";
    let res_tsv = "\
ID\tIcon\n\
1\t\\uimage\\skill\\unarmed_1.spr\n\
103\t\\uimage\\skill\\passive_103.spr\n\
105\t\\uimage\\skill\\right_105.spr\n\
107\t\\uimage\\skill\\both_107.spr\n\
113\t\\uimage\\skill\\right_113.spr\n";
    std::fs::write(skill_dir.join("skills.txt"), skills_tsv).expect("write skills.txt");
    std::fs::write(skill_dir.join("skill_res.txt"), res_tsv).expect("write skill_res.txt");

    let vfs = VirtualFileSystem::new(&root, FindFileMode::DiskFirst);
    let table = SkillTable::from_vfs(&vfs).expect("load synthetic SkillTable");
    let _ = std::fs::remove_dir_all(&root);
    table
}

fn click_host_point(
    host: &mut ScreenHost,
    x: i32,
    y: i32,
    button: MouseButton,
    now_ms: &mut u32,
    metrics: &FixedMetrics,
) {
    let logical = (x as f32, y as f32);
    *now_ms += 16;
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical,
            physical: (x as f64, y as f64),
        },
        *now_ms,
        metrics,
    );
    *now_ms += 16;
    let _ = host.handle_input(&InputEvent::MouseDown { button, logical }, *now_ms, metrics);
    *now_ms += 16;
    let _ = host.handle_input(&InputEvent::MouseUp { button, logical }, *now_ms, metrics);
}

fn slot_center(host: &ScreenHost, name: &str) -> PointI {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_SKILL_BAR_HASH)
        .expect("KUiSkillBar open");
    let id = screen.tree.find(name).expect("slot widget");
    screen
        .tree
        .widget(id)
        .expect("slot widget")
        .absolute
        .center()
}

#[test]
fn skill_tree_popup_pak_keys_and_grid_scaling() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let doc = load_pak_doc(&data_dir, LEGACY_SKILL_TREE_POPUP_HASH)
        .expect("0x49ed0636 must exist in ui.pak");
    let main = doc
        .sections
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case("Main"))
        .expect("0x49ed0636 [Main] section");
    assert!(
        main.get_csv("LeftBtnPos").is_some_and(|v| v.len() >= 2),
        "0x49ed0636 [Main] must contain LeftBtnPos"
    );
    assert!(
        main.get_csv("RightBtnPos").is_some_and(|v| v.len() >= 2),
        "0x49ed0636 [Main] must contain RightBtnPos"
    );
    assert!(
        main.get_csv("BtnSize").is_some_and(|v| v.len() >= 2),
        "0x49ed0636 [Main] must contain BtnSize"
    );

    let vfs = world_vfs_from_data_dir(&data_dir);
    let sim = WorldSimulation::new(vfs).expect("WorldSimulation");
    // Verify real PAK skills.txt filtering for ID 103 (passive), 105/113 (R-only), 107 (L+R).
    let mut real_session = GameSession::new(sim);
    for (id, lvl) in [(103, 2), (105, 3), (107, 4), (113, 5)] {
        real_session
            .sim
            .world
            .local_skills
            .apply_learned_level(id, lvl);
    }
    let real_left: Vec<u16> = real_session
        .left_skill_candidates()
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let mut real_right: Vec<u16> = real_session
        .right_skill_candidates()
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    real_right.sort_unstable();
    assert_eq!(real_left, vec![1, 107]);
    assert_eq!(real_right, vec![105, 107, 113]);

    let mut session = real_session;
    session.sim.world.skills = synthetic_combat_skill_table();
    for id in [201, 202, 203, 204, 205, 206] {
        session.sim.world.local_skills.apply_learned_level(id, 4);
    }

    let mut selector = SkillBarSelectorState::from_layout(&doc);
    selector.active = Some(SkillBarSelectorMode::Left);
    let (rect_800, cells_800) = selector
        .layout_cells(&session, (800, 600))
        .expect("800x600 cells");
    let (rect_1920, cells_1920) = selector
        .layout_cells(&session, (1920, 1080))
        .expect("1920x1080 cells");
    assert_eq!(cells_800.len(), 8);
    assert_eq!(rect_800.width, 6 * selector.btn_size.0);
    assert_eq!(rect_800.height, 2 * selector.btn_size.1);
    assert_eq!(rect_1920.x - rect_800.x, 1920 - 800);
    assert_eq!(rect_1920.y - rect_800.y, 1080 - 600);
    assert_eq!(
        cells_800[6].rect.y,
        cells_800[0].rect.y + selector.btn_size.1
    );
    assert_eq!(cells_800[6].rect.x, cells_800[0].rect.x);
    assert_eq!(
        skill_tree_popup_skill_at(
            &selector,
            &session,
            (1920, 1080),
            cells_1920[1].rect.center()
        ),
        Some((cells_1920[1].skill_id, 4))
    );
}

#[test]
fn skill_bar_lr_clicks_open_filtered_selectors_and_update_independently() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let vfs = world_vfs_from_data_dir(&data_dir);
    let mut sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    sim.world.skills = synthetic_combat_skill_table();
    let mut session = GameSession::new(sim);
    for (id, lvl) in [(103, 5), (105, 7), (107, 6), (113, 8)] {
        session.sim.world.local_skills.apply_learned_level(id, lvl);
    }

    let mut skill_bar_doc = load_pak_doc(&data_dir, LEGACY_SKILL_BAR_HASH)
        .unwrap_or_else(|| parse_layout(SYNTHETIC_SKILL_BAR_INI, LEGACY_SKILL_BAR_HASH));
    prepare_legacy_skill_bar_layout(&mut skill_bar_doc);

    let popup_doc = load_pak_doc(&data_dir, LEGACY_SKILL_TREE_POPUP_HASH).unwrap_or_else(|| {
        parse_layout(SYNTHETIC_SKILL_TREE_POPUP_INI, LEGACY_SKILL_TREE_POPUP_HASH)
    });
    let expected_selector = SkillBarSelectorState::from_layout(&popup_doc);

    let mut docs = world_item_layouts();
    docs.push(skill_bar_doc);
    docs.push(popup_doc);

    let mut loader = LayoutLoader::from_docs(docs);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(loader, (800, 600), Box::new(MemoryClipboard::default()));
    assert!(shell
        .open_in_layer(LEGACY_SKILL_BAR_HASH, ScreenLayer::Hud, false)
        .is_ok());
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_SKILL_BAR_HASH)
    {
        bind_legacy_skill_bar_widgets(screen);
    }

    let mut host = ScreenHost::new((800, 600), shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");

    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;

    // 1. Click ImediaLeftSkill -> Left selector opens with ID 1 (default unarmed) + ID 107 (CastInLeftKey=1).
    let left_pt = slot_center(&host, "ImediaLeftSkill");
    click_host_point(
        &mut host,
        left_pt.x,
        left_pt.y,
        MouseButton::Left,
        &mut now_ms,
        &metrics,
    );

    let mut left_probe = expected_selector;
    left_probe.active = Some(SkillBarSelectorMode::Left);
    let left_cells = {
        let session_ref = host.world_session().expect("session");
        let (_, cells) = left_probe
            .layout_cells(session_ref, (800, 600))
            .expect("left selector cells");
        cells
    };
    let left_ids: Vec<u16> = left_cells.iter().map(|c| c.skill_id).collect();
    assert_eq!(
        left_ids,
        vec![1, 107],
        "Left popup must exclude R-only 105/113 and Passive 103"
    );

    let popup_dl = host.draw_list(now_ms, &metrics);
    assert!(
        popup_dl
            .quads()
            .any(|q| q.key == SpriteKey::from_path_bytes(br"\uimage\skill\both_107.spr", 0)),
        "Left popup must draw ID 107 skill icon above HUDs"
    );

    // Select ID 107 in Left popup -> updates left_skill, leaves right_skill None, dismisses popup.
    let pick_107 = left_cells
        .iter()
        .find(|c| c.skill_id == 107)
        .expect("cell 107")
        .rect
        .center();
    click_host_point(
        &mut host,
        pick_107.x,
        pick_107.y,
        MouseButton::Left,
        &mut now_ms,
        &metrics,
    );
    assert_eq!(host.world_session().unwrap().left_skill, Some((107, 6)));
    assert_eq!(host.world_session().unwrap().right_skill, None);
    let after_pick_dl = host.draw_list(now_ms, &metrics);
    let left_slot_id = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_SKILL_BAR_HASH)
        .unwrap()
        .tree
        .find("ImediaLeftSkill")
        .unwrap();
    assert!(after_pick_dl.quads().any(|q| {
        q.widget == left_slot_id
            && q.key == SpriteKey::from_path_bytes(br"\uimage\skill\both_107.spr", 0)
    }));
    assert!(!after_pick_dl
        .quads()
        .any(|q| q.key == SpriteKey::from_path_bytes(br"\uimage\skill\unarmed_1.spr", 0)));

    // 2. Click ImediaRightSkill -> Right selector opens with 105, 107, 113 (excludes Type -1 ID 1 and Type 3 ID 103).
    let right_pt = slot_center(&host, "ImediaRightSkill");
    click_host_point(
        &mut host,
        right_pt.x,
        right_pt.y,
        MouseButton::Left,
        &mut now_ms,
        &metrics,
    );

    let mut right_probe = expected_selector;
    right_probe.active = Some(SkillBarSelectorMode::Right);
    let right_cells = {
        let session_ref = host.world_session().expect("session");
        let (_, cells) = right_probe
            .layout_cells(session_ref, (800, 600))
            .expect("right selector cells");
        cells
    };
    let mut right_ids: Vec<u16> = right_cells.iter().map(|c| c.skill_id).collect();
    right_ids.sort_unstable();
    assert_eq!(
        right_ids,
        vec![105, 107, 113],
        "Right popup must show active L+R and R-only skills while excluding Type -1 and Type 3"
    );

    // Select ID 105 in Right popup -> updates right_skill independently, keeps left_skill at (107, 6).
    let pick_105 = right_cells
        .iter()
        .find(|c| c.skill_id == 105)
        .expect("cell 105")
        .rect
        .center();
    click_host_point(
        &mut host,
        pick_105.x,
        pick_105.y,
        MouseButton::Left,
        &mut now_ms,
        &metrics,
    );
    assert_eq!(host.world_session().unwrap().left_skill, Some((107, 6)));
    assert_eq!(host.world_session().unwrap().right_skill, Some((105, 7)));

    let final_dl = host.draw_list(now_ms, &metrics);
    let right_slot_id = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_SKILL_BAR_HASH)
        .unwrap()
        .tree
        .find("ImediaRightSkill")
        .unwrap();
    assert!(final_dl.quads().any(|q| {
        q.widget == left_slot_id
            && q.key == SpriteKey::from_path_bytes(br"\uimage\skill\both_107.spr", 0)
    }));
    assert!(final_dl.quads().any(|q| {
        q.widget == right_slot_id
            && q.key == SpriteKey::from_path_bytes(br"\uimage\skill\right_105.spr", 0)
    }));

    // 3. Re-open Right selector, switch directly to Left by clicking ImediaLeftSkill, then dismiss via outside left-click.
    click_host_point(
        &mut host,
        right_pt.x,
        right_pt.y,
        MouseButton::Left,
        &mut now_ms,
        &metrics,
    );
    click_host_point(
        &mut host,
        left_pt.x,
        left_pt.y,
        MouseButton::Left,
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .draw_list(now_ms, &metrics)
        .quads()
        .any(|q| q.key == SpriteKey::from_path_bytes(br"\uimage\skill\unarmed_1.spr", 0)));
    click_host_point(&mut host, 50, 50, MouseButton::Left, &mut now_ms, &metrics);
    assert!(!host
        .draw_list(now_ms, &metrics)
        .quads()
        .any(|q| q.key == SpriteKey::from_path_bytes(br"\uimage\skill\unarmed_1.spr", 0)));

    // 4. Re-open Right selector and dismiss with right-click -> selection stays (105, 7).
    click_host_point(
        &mut host,
        right_pt.x,
        right_pt.y,
        MouseButton::Left,
        &mut now_ms,
        &metrics,
    );
    click_host_point(
        &mut host,
        100,
        100,
        MouseButton::Right,
        &mut now_ms,
        &metrics,
    );
    assert_eq!(host.world_session().unwrap().right_skill, Some((105, 7)));
    assert!(!host
        .draw_list(now_ms, &metrics)
        .quads()
        .any(|q| q.key == SpriteKey::from_path_bytes(br"\uimage\skill\right_113.spr", 0)));

    // 5. Re-open Left selector and dismiss with Esc -> selection stays (107, 6).
    click_host_point(
        &mut host,
        left_pt.x,
        left_pt.y,
        MouseButton::Left,
        &mut now_ms,
        &metrics,
    );
    now_ms += 16;
    let esc_res = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::Escape,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(esc_res.consumed);
    assert_eq!(host.world_session().unwrap().left_skill, Some((107, 6)));
    assert!(!host
        .draw_list(now_ms, &metrics)
        .quads()
        .any(|q| q.key == SpriteKey::from_path_bytes(br"\uimage\skill\unarmed_1.spr", 0)));
}

#[test]
fn skill_tree_popup_overlay_renders_six_per_row_and_ignores_outside_click() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let vfs = world_vfs_from_data_dir(&data_dir);
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation");
    sim.world.skills = synthetic_combat_skill_table();
    let mut session = GameSession::new(sim);
    session.sim.world.local_skills.apply_learned_level(107, 3);
    session.left_skill = Some((1, 1));

    let state = SkillBarSelectorState {
        left_btn_pos: (740, 400),
        right_btn_pos: (740, 400),
        btn_size: (40, 40),
        active: Some(SkillBarSelectorMode::Left),
    };
    let mut dl = DrawList::default();
    draw_skill_tree_popup_overlay(&state, &session, (800, 600), &mut dl);
    assert!(dl.stats.quads >= 2);
    assert!(dl
        .items
        .iter()
        .any(|item| matches!(item, DrawItem::Text(t) if t.text.as_ref() == "3")));
    assert_eq!(
        skill_tree_popup_skill_at(&state, &session, (800, 600), PointI::new(10, 10)),
        None
    );
}

fn setup_skill_bar_host(data_dir: &std::path::Path, session: GameSession) -> ScreenHost {
    let vfs = world_vfs_from_data_dir(data_dir);
    let mut skill_bar_doc = load_pak_doc(data_dir, LEGACY_SKILL_BAR_HASH)
        .unwrap_or_else(|| parse_layout(SYNTHETIC_SKILL_BAR_INI, LEGACY_SKILL_BAR_HASH));
    prepare_legacy_skill_bar_layout(&mut skill_bar_doc);

    let popup_doc = load_pak_doc(data_dir, LEGACY_SKILL_TREE_POPUP_HASH).unwrap_or_else(|| {
        parse_layout(SYNTHETIC_SKILL_TREE_POPUP_INI, LEGACY_SKILL_TREE_POPUP_HASH)
    });

    let mut docs = world_item_layouts();
    docs.push(skill_bar_doc);
    docs.push(popup_doc);

    let mut loader = LayoutLoader::from_docs(docs);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(loader, (800, 600), Box::new(MemoryClipboard::default()));
    assert!(shell
        .open_in_layer(LEGACY_SKILL_BAR_HASH, ScreenLayer::Hud, false)
        .is_ok());
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_SKILL_BAR_HASH)
    {
        bind_legacy_skill_bar_widgets(screen);
    }

    let mut host = ScreenHost::new((800, 600), shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");
    host
}

#[test]
fn right_click_dismissal_does_not_leak_mouse_up_into_f4_bag_item() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let vfs = world_vfs_from_data_dir(&data_dir);
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation");
    sim.world.skills = synthetic_combat_skill_table();
    let mut session = GameSession::new(sim);
    session.sim.world.local_skills.apply_learned_level(105, 4);

    let mut host = setup_skill_bar_host(&data_dir, session);
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;

    // Open F4 inventory underneath and place a usable medicine item at bag cell (0, 0).
    let f4_res = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::F4,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(f4_res.opened, Some(F4_INVENTORY_HASH));

    let pkt = ServerPacket::ItemSync(Box::new(S2cItemSync::new(
        7001,
        1,
        0,
        1,
        1,
        0,
        ItemGridCoord::new(ROOM_BAG, 0, 0),
    )));
    let raw = ProtocolDispatcher::new()
        .encode_s2c(&pkt)
        .expect("encode S2cItemSync")
        .to_vec();
    assert!(host.world_session_mut().unwrap().feed_network_frame(&raw));
    host.world_session_mut().unwrap().drain_outbound_packets();

    let cell_0_0 = {
        let f4 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == F4_INVENTORY_HASH)
            .expect("F4 open");
        let grid_id = f4.tree.find("ItemGrid").expect("F4 ItemGrid");
        let rect = f4.tree.widget(grid_id).expect("ItemGrid widget").absolute;
        PointI::new(rect.x + rect.width / 10, rect.y + rect.height / 24)
    };

    // Open Right selector popup.
    let right_pt = slot_center(&host, "ImediaRightSkill");
    click_host_point(
        &mut host,
        right_pt.x,
        right_pt.y,
        MouseButton::Left,
        &mut now_ms,
        &metrics,
    );
    let right_105_key = SpriteKey::from_path_bytes(br"\uimage\skill\right_105.spr", 0);
    assert!(host
        .draw_list(now_ms, &metrics)
        .quads()
        .any(|q| q.key == right_105_key));

    // Right-click over F4 bag cell (0, 0): MouseDown keeps popup open, MouseUp dismisses without using item.
    let cell_logical = (cell_0_0.x as f32, cell_0_0.y as f32);
    now_ms += 16;
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: cell_logical,
            physical: (f64::from(cell_0_0.x), f64::from(cell_0_0.y)),
        },
        now_ms,
        &metrics,
    );
    now_ms += 16;
    let rdown = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Right,
            logical: cell_logical,
        },
        now_ms,
        &metrics,
    );
    assert!(rdown.consumed);
    assert!(
        host.draw_list(now_ms, &metrics)
            .quads()
            .any(|q| q.key == right_105_key),
        "MouseDown Right must keep popup open until MouseUp Right"
    );

    now_ms += 16;
    let rup = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Right,
            logical: cell_logical,
        },
        now_ms,
        &metrics,
    );
    assert!(rup.consumed);
    assert!(
        !host
            .draw_list(now_ms, &metrics)
            .quads()
            .any(|q| q.key == right_105_key),
        "MouseUp Right must dismiss popup"
    );
    assert!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "dismissing skill selector by right-click must not leak MouseUp Right into F4 bag item use"
    );

    // Subsequent right-click at the same F4 bag cell (popup closed) does use the item.
    click_host_point(
        &mut host,
        cell_0_0.x,
        cell_0_0.y,
        MouseButton::Right,
        &mut now_ms,
        &metrics,
    );
    let sent = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(
        sent,
        vec![ClientPacket::UseItem(
            C2sUseItem::new(ROOM_BAG, 0, 0).unwrap()
        )]
    );
}

#[test]
fn empty_right_selector_does_not_get_stuck_or_swallow_next_input() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let vfs = world_vfs_from_data_dir(&data_dir);
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation");
    sim.world.skills = synthetic_combat_skill_table();
    let mut session = GameSession::new(sim);
    // Only passive skill 103 learned -> zero active skills for Right selector.
    session.sim.world.local_skills.apply_learned_level(103, 5);

    let mut host = setup_skill_bar_host(&data_dir, session);
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;

    // Open F4 so we can observe whether the next Escape input is swallowed or reaches normal handling.
    let f4_res = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::F4,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(f4_res.opened, Some(F4_INVENTORY_HASH));

    // Clicking ImediaRightSkill with 0 active skills must not stick an invisible selector.
    let right_pt = slot_center(&host, "ImediaRightSkill");
    click_host_point(
        &mut host,
        right_pt.x,
        right_pt.y,
        MouseButton::Left,
        &mut now_ms,
        &metrics,
    );
    assert!(!host
        .draw_list(now_ms, &metrics)
        .quads()
        .any(|q| q.key == SpriteKey::from_path_bytes(br"\uimage\skill\passive_103.spr", 0)));

    now_ms += 16;
    let esc_res = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::Escape,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(
        esc_res.closed,
        Some(F4_INVENTORY_HASH),
        "Escape must close F4 rather than being swallowed by an empty Right selector"
    );

    // Clicking ImediaRightSkill again followed by ImediaLeftSkill opens Left selector on the first click.
    click_host_point(
        &mut host,
        right_pt.x,
        right_pt.y,
        MouseButton::Left,
        &mut now_ms,
        &metrics,
    );
    let left_pt = slot_center(&host, "ImediaLeftSkill");
    click_host_point(
        &mut host,
        left_pt.x,
        left_pt.y,
        MouseButton::Left,
        &mut now_ms,
        &metrics,
    );
    assert!(
        host.draw_list(now_ms, &metrics)
            .quads()
            .any(|q| q.key == SpriteKey::from_path_bytes(br"\uimage\skill\unarmed_1.spr", 0)),
        "Left selector must open immediately after clicking empty Right selector"
    );
}

#[test]
fn skill_bar_lr_hover_renders_matching_slot_skill_tooltips() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock")
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "jx2_skill_bar_tooltip_test_{}_{}",
        std::process::id(),
        unique
    ));
    let skill_dir = root.join("settings").join("skill");
    std::fs::create_dir_all(&skill_dir).expect("create temp skill dir");
    let skills_tsv = "\
ID\tName\tType\tMaxLevel\tWeaponLimit\tCastInLeftKey\n\
107\tLeftStrike\t1\t20\t-1\t1\n\
105\tRightPalm\t1\t20\t-1\t0\n";
    let res_tsv = "\
ID\tName\tType\tDesc\tNameColor\n\
107\tThieu Lam Quyen\tVo cong\tChieu thuc co ban\tGold\n\
105\tThien Thu Chuong\tVo cong\tChieu thuc chuong phap\tGold\n";
    std::fs::write(skill_dir.join("skills.txt"), skills_tsv).expect("write skills.txt");
    std::fs::write(skill_dir.join("skill_res.txt"), res_tsv).expect("write skill_res.txt");

    let vfs = VirtualFileSystem::new(&root, FindFileMode::DiskFirst);
    let table = SkillTable::from_vfs(&vfs).expect("load synthetic SkillTable");
    let _ = std::fs::remove_dir_all(&root);

    let mut skill_bar_doc = parse_layout(SYNTHETIC_SKILL_BAR_INI, LEGACY_SKILL_BAR_HASH);
    prepare_legacy_skill_bar_layout(&mut skill_bar_doc);
    let mut docs = world_item_layouts();
    docs.push(skill_bar_doc);
    let mut loader = LayoutLoader::from_docs(docs);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(loader, (800, 600), Box::new(MemoryClipboard::default()));
    assert!(shell.open_full(LEGACY_SKILL_BAR_HASH, false, false));
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_SKILL_BAR_HASH)
    {
        bind_legacy_skill_bar_widgets(screen);
    }

    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut host = ScreenHost::new((800, 600), shell);
    let world_vfs = world_vfs_from_data_dir(&data_dir);
    let mut sim = WorldSimulation::new(Arc::clone(&world_vfs)).expect("WorldSimulation");
    sim.world.skills = table;
    let mut session = GameSession::new(sim);
    session.sim.world.local_skills.apply_learned_level(107, 5);
    session.sim.world.local_skills.apply_learned_level(105, 3);
    session.left_skill = Some((107, 5));
    session.right_skill = Some((105, 3));
    host.attach_world_items(session, &world_vfs, None)
        .expect("attach_world_items");

    let metrics = FixedMetrics { per_char: 7 };
    let left_pt = slot_center(&host, "ImediaLeftSkill");
    let right_pt = slot_center(&host, "ImediaRightSkill");

    let move_left = host.handle_input(
        &InputEvent::MouseMove {
            logical: (left_pt.x as f32, left_pt.y as f32),
            physical: (left_pt.x as f64, left_pt.y as f64),
        },
        20,
        &metrics,
    );
    assert!(move_left.redraw);
    let left_draw = host.draw_list(20, &metrics);
    let left_tip = left_draw
        .texts()
        .find(|t| t.text.as_ref().contains("Thieu Lam Quyen"))
        .expect("hovering ImediaLeftSkill must render left skill tooltip");
    assert!(left_tip.text.as_ref().contains("Luyện đến: cấp 5"));
    assert!(!left_tip.text.as_ref().contains("Cấp kế tiếp"));

    let move_right = host.handle_input(
        &InputEvent::MouseMove {
            logical: (right_pt.x as f32, right_pt.y as f32),
            physical: (right_pt.x as f64, right_pt.y as f64),
        },
        30,
        &metrics,
    );
    assert!(move_right.redraw);
    let right_draw = host.draw_list(30, &metrics);
    let right_tip = right_draw
        .texts()
        .find(|t| t.text.as_ref().contains("Thien Thu Chuong"))
        .expect("hovering ImediaRightSkill must render right skill tooltip");
    assert!(right_tip.text.as_ref().contains("Luyện đến: cấp 3"));
    assert!(!right_tip.text.as_ref().contains("Cấp kế tiếp"));

    let move_away = host.handle_input(
        &InputEvent::MouseMove {
            logical: (10.0, 10.0),
            physical: (10.0, 10.0),
        },
        40,
        &metrics,
    );
    assert!(move_away.redraw);
    let cleared_draw = host.draw_list(40, &metrics);
    assert!(
        !cleared_draw
            .texts()
            .any(|t| t.text.as_ref().contains("Luyện đến: cấp")),
        "moving cursor off KUiSkillBar must clear tooltip"
    );
}

fn synthetic_rich_combat_skill_table() -> SkillTable {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock")
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "jx2_skill_tooltip_rich_test_{}_{}",
        std::process::id(),
        unique
    ));
    let skill_dir = root.join("settings").join("skill");
    std::fs::create_dir_all(&skill_dir).expect("create temp skill dir");
    let skills_tsv = "\
ID\tName\tType\tMaxLevel\tWeaponLimit\tCastInLeftKey\n\
1\tUnarmedAttack\t-1\t1\t32768\t1\n\
105\tRightOnlyPalm\t1\t20\t-1\t0\n\
107\tLeftRightStrike\t1\t20\t-1\t1\n";
    let res_tsv = "\
ID\tName\tType\tDesc\tNameColor\tIcon\n\
1\tVo Cong Co Ban\tVo cong\tDanh thuong\tWhite\t\\uimage\\skill\\unarmed_1.spr\n\
105\tThien Thu Chuong\tVo cong\tChieu thuc chuong phap\tGold\t\\uimage\\skill\\right_105.spr\n\
107\tThieu Lam Quyen\tVo cong\tChieu thuc quyen phap\tGold\t\\uimage\\skill\\both_107.spr\n";
    std::fs::write(skill_dir.join("skills.txt"), skills_tsv).expect("write skills.txt");
    std::fs::write(skill_dir.join("skill_res.txt"), res_tsv).expect("write skill_res.txt");

    let vfs = VirtualFileSystem::new(&root, FindFileMode::DiskFirst);
    let table = SkillTable::from_vfs(&vfs).expect("load synthetic SkillTable");
    let _ = std::fs::remove_dir_all(&root);
    table
}

#[test]
fn skill_tree_popup_hover_renders_tooltip_and_clears_on_close_paths() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let vfs = world_vfs_from_data_dir(&data_dir);
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation");
    sim.world.skills = synthetic_rich_combat_skill_table();
    let mut session = GameSession::new(sim);
    session.sim.world.local_skills.apply_learned_level(107, 6);
    session.left_skill = Some((1, 1));

    let mut host = setup_skill_bar_host(&data_dir, session);
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;

    let popup_doc = load_pak_doc(&data_dir, LEGACY_SKILL_TREE_POPUP_HASH).unwrap_or_else(|| {
        parse_layout(SYNTHETIC_SKILL_TREE_POPUP_INI, LEGACY_SKILL_TREE_POPUP_HASH)
    });
    let mut probe = SkillBarSelectorState::from_layout(&popup_doc);
    probe.active = Some(SkillBarSelectorMode::Left);
    let cell_107_pt = {
        let s = host.world_session().unwrap();
        let (_, cells) = probe.layout_cells(s, (800, 600)).expect("popup cells");
        cells
            .into_iter()
            .find(|c| c.skill_id == 107)
            .expect("cell 107")
            .rect
            .center()
    };

    let left_pt = slot_center(&host, "ImediaLeftSkill");

    let open_and_hover = |host: &mut ScreenHost, now_ms: &mut u32| {
        click_host_point(
            host,
            left_pt.x,
            left_pt.y,
            MouseButton::Left,
            now_ms,
            &metrics,
        );
        *now_ms += 16;
        let mv = host.handle_input(
            &InputEvent::MouseMove {
                logical: (cell_107_pt.x as f32, cell_107_pt.y as f32),
                physical: (f64::from(cell_107_pt.x), f64::from(cell_107_pt.y)),
            },
            *now_ms,
            &metrics,
        );
        assert!(mv.redraw);
        let dl = host.draw_list(*now_ms, &metrics);
        let tip = dl
            .texts()
            .find(|t| t.text.as_ref().contains("Thieu Lam Quyen"))
            .expect("hovering KUiSkillTree cell 107 must render skill tooltip");
        assert!(tip.text.as_ref().contains("Luyện đến: cấp 6"));
        assert!(!tip.text.as_ref().contains("Cấp kế tiếp"));
    };

    // 1. Escape dismissal clears hovered_skill immediately without a follow-up MouseMove.
    open_and_hover(&mut host, &mut now_ms);
    now_ms += 16;
    let esc = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::Escape,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(esc.consumed);
    assert!(
        !host
            .draw_list(now_ms, &metrics)
            .texts()
            .any(|t| t.text.as_ref().contains("Thieu Lam Quyen")),
        "Escape closing KUiSkillTree must clear tooltip immediately"
    );

    // 2. Right-click dismissal clears hovered_skill immediately.
    open_and_hover(&mut host, &mut now_ms);
    now_ms += 16;
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Right,
            logical: (cell_107_pt.x as f32, cell_107_pt.y as f32),
        },
        now_ms,
        &metrics,
    );
    now_ms += 16;
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Right,
            logical: (cell_107_pt.x as f32, cell_107_pt.y as f32),
        },
        now_ms,
        &metrics,
    );
    assert!(
        !host
            .draw_list(now_ms, &metrics)
            .texts()
            .any(|t| t.text.as_ref().contains("Thieu Lam Quyen")),
        "right-click closing KUiSkillTree must clear tooltip immediately"
    );

    // 3. Left-click cell selection clears hovered_skill immediately.
    open_and_hover(&mut host, &mut now_ms);
    now_ms += 16;
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (cell_107_pt.x as f32, cell_107_pt.y as f32),
        },
        now_ms,
        &metrics,
    );
    assert!(
        !host
            .draw_list(now_ms, &metrics)
            .texts()
            .any(|t| t.text.as_ref().contains("Thieu Lam Quyen")),
        "left-clicking KUiSkillTree cell must clear tooltip immediately"
    );
}

#[test]
fn quickbar_hover_uses_sub_param_or_base_level_ignores_items_and_resets_on_page_switch() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let quickbar_doc = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=200\nTop=540\nWidth=400\nHeight=44\nBoxIntervalX=42\n\
          [MainBox_0]\n._WndType=WndObjectBox\n._Parent=Main\nLeft=50\nTop=4\nWidth=36\nHeight=36\n\
          [BtnMainNextPage]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=4\nWidth=30\nHeight=20\nScript=QuickBarNextPage()\n",
        LEGACY_QUICKBAR_HASH,
    );
    let mut docs = world_item_layouts();
    docs.push(quickbar_doc);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_QUICKBAR_HASH));

    let vfs = world_vfs_from_data_dir(&data_dir);
    let mut sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    sim.world.skills = synthetic_rich_combat_skill_table();
    let mut session = GameSession::new(sim);
    session.sim.world.local_skills.apply_learned_level(107, 6);
    session.sim.world.local_skills.apply_learned_level(105, 4);
    // Page 0: slot 0 has sub_param=2 (overrides base 6), slot 1 has sub_param=0 (falls back to base 4), slot 2 is item (entry_type=5).
    assert!(session.assign_quickbar(0, 0, 4, 2, 107).is_some());
    assert!(session.assign_quickbar(0, 1, 4, 0, 105).is_some());
    assert!(session.assign_quickbar(0, 2, 5, 0, 7001).is_some());
    // Page 1: slot 0 has skill 105 sub_param=3.
    assert!(session.assign_quickbar(1, 0, 4, 3, 105).is_some());

    let mut host = ScreenHost::new((800, 600), shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");

    let metrics = FixedMetrics { per_char: 7 };
    let slot_center_at = |col: i32| ((250 + col * 42 + 18) as f32, (544 + 18) as f32);

    // Slot 0 (entry_type=4, sub_param=2) -> shows cấp 2, no Cấp kế tiếp.
    let s0 = slot_center_at(0);
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: s0,
            physical: (f64::from(s0.0), f64::from(s0.1)),
        },
        10,
        &metrics,
    );
    let dl0 = host.draw_list(10, &metrics);
    let tip0 = dl0
        .texts()
        .find(|t| t.text.as_ref().contains("Thieu Lam Quyen"))
        .expect("QuickBar skill slot 0 must render tooltip");
    assert!(tip0.text.as_ref().contains("Luyện đến: cấp 2"));
    assert!(!tip0.text.as_ref().contains("Cấp kế tiếp"));

    // Slot 1 (entry_type=4, sub_param=0) -> falls back to learned base level 4.
    let s1 = slot_center_at(1);
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: s1,
            physical: (f64::from(s1.0), f64::from(s1.1)),
        },
        20,
        &metrics,
    );
    let dl1 = host.draw_list(20, &metrics);
    let tip1 = dl1
        .texts()
        .find(|t| t.text.as_ref().contains("Thien Thu Chuong"))
        .expect("QuickBar skill slot 1 must render tooltip");
    assert!(tip1.text.as_ref().contains("Luyện đến: cấp 4"));
    assert!(!tip1.text.as_ref().contains("Cấp kế tiếp"));

    // Slot 2 (entry_type=5 item) -> ignored for skill tooltip.
    let s2 = slot_center_at(2);
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: s2,
            physical: (f64::from(s2.0), f64::from(s2.1)),
        },
        30,
        &metrics,
    );
    let dl2 = host.draw_list(30, &metrics);
    assert!(
        !dl2.texts()
            .any(|t| t.text.as_ref().contains("Luyện đến: cấp")),
        "QuickBar entry_type == 5 item slot must not render skill tooltip"
    );

    // Switch to page 1 via BtnMainNextPage -> slot 0 now resolves page 1 skill (105, cấp 3).
    let mut now_ms = 40u32;
    click_host_point(
        &mut host,
        225,
        554,
        MouseButton::Left,
        &mut now_ms,
        &metrics,
    );
    now_ms += 16;
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: s0,
            physical: (f64::from(s0.0), f64::from(s0.1)),
        },
        now_ms,
        &metrics,
    );
    let dl_p1 = host.draw_list(now_ms, &metrics);
    let tip_p1 = dl_p1
        .texts()
        .find(|t| t.text.as_ref().contains("Thien Thu Chuong"))
        .expect("QuickBar page 1 slot 0 must render skill 105 tooltip");
    assert!(tip_p1.text.as_ref().contains("Luyện đến: cấp 3"));
    assert!(
        !dl_p1
            .texts()
            .any(|t| t.text.as_ref().contains("Thieu Lam Quyen")),
        "page 0 skill tooltip must not linger on page 1"
    );
}

#[test]
fn skill_tooltip_suppressed_when_f4_item_tooltip_is_active() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let vfs = world_vfs_from_data_dir(&data_dir);
    let mut sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    sim.world.skills = synthetic_rich_combat_skill_table();
    let mut session = GameSession::new(sim);
    session.sim.world.local_skills.apply_learned_level(107, 6);

    let mut skill_bar_doc = load_pak_doc(&data_dir, LEGACY_SKILL_BAR_HASH)
        .unwrap_or_else(|| parse_layout(SYNTHETIC_SKILL_BAR_INI, LEGACY_SKILL_BAR_HASH));
    prepare_legacy_skill_bar_layout(&mut skill_bar_doc);

    // Open F4 first to find bag cell (0, 0) center, and anchor KUiSkillTree popup directly over it.
    let mut probe_shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(probe_shell.open(F4_INVENTORY_HASH));
    let cell_0_0 = {
        let f4 = &probe_shell.screens()[0];
        let grid_id = f4.tree.find("ItemGrid").expect("F4 ItemGrid");
        let rect = f4.tree.widget(grid_id).expect("ItemGrid widget").absolute;
        PointI::new(rect.x + rect.width / 10, rect.y + rect.height / 24)
    };

    let popup_ini = format!(
        "[Main]\r\nLeftBtnPos={},{}\r\nRightBtnPos={},{}\r\nBtnSize=40,40\r\n",
        cell_0_0.x - 20,
        cell_0_0.y - 20,
        cell_0_0.x - 20,
        cell_0_0.y - 20
    );
    let popup_doc = parse_layout(popup_ini.as_bytes(), LEGACY_SKILL_TREE_POPUP_HASH);
    let mut docs = world_item_layouts();
    docs.push(skill_bar_doc);
    docs.push(popup_doc);
    let mut loader = LayoutLoader::from_docs(docs);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(loader, (800, 600), Box::new(MemoryClipboard::default()));
    assert!(shell
        .open_in_layer(LEGACY_SKILL_BAR_HASH, ScreenLayer::Hud, false)
        .is_ok());
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_SKILL_BAR_HASH)
    {
        bind_legacy_skill_bar_widgets(screen);
    }

    let mut host = ScreenHost::new((800, 600), shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");

    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 50u32;

    // Open F4 and place an item in bag cell (0, 0).
    let f4_res = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::F4,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(f4_res.opened, Some(F4_INVENTORY_HASH));
    let pkt = ServerPacket::ItemSync(Box::new(S2cItemSync::new(
        7001,
        1,
        0,
        1,
        1,
        0,
        ItemGridCoord::new(ROOM_BAG, 0, 0),
    )));
    let raw = ProtocolDispatcher::new()
        .encode_s2c(&pkt)
        .expect("encode S2cItemSync")
        .to_vec();
    assert!(host.world_session_mut().unwrap().feed_network_frame(&raw));

    // Open Left KUiSkillTree selector so cell 0 overlaps F4 bag cell (0, 0).
    let left_pt = slot_center(&host, "ImediaLeftSkill");
    click_host_point(
        &mut host,
        left_pt.x,
        left_pt.y,
        MouseButton::Left,
        &mut now_ms,
        &metrics,
    );

    // Move cursor onto bag cell (0, 0) / popup cell 0 at t=150 (item tooltip delay not elapsed yet).
    let hover_ms = 150u32;
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: (cell_0_0.x as f32, cell_0_0.y as f32),
            physical: (f64::from(cell_0_0.x), f64::from(cell_0_0.y)),
        },
        hover_ms,
        &metrics,
    );
    let before_delay = host.draw_list(hover_ms, &metrics);
    assert!(
        before_delay
            .texts()
            .any(|t| t.text.as_ref().contains("Luyện đến: cấp")),
        "before item tooltip delay elapses, skill tooltip should render"
    );

    // After 500ms item tooltip delay (t=700), F4 item tooltip is visible and must suppress skill tooltip.
    let after_delay = host.draw_list(700, &metrics);
    assert!(
        !after_delay
            .texts()
            .any(|t| t.text.as_ref().contains("Luyện đến: cấp")),
        "active F4 item tooltip must suppress overlapping skill hover tooltip"
    );
}

#[test]
fn skill_bar_hover_ignores_hidden_parent_and_occluding_sibling() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let bar_ini = b"\
[wndMain]\r\n\
._WndType=WndWindow\r\n\
Left=395\r\n\
Top=548\r\n\
Width=86\r\n\
Height=48\r\n\
\r\n\
[HiddenGroup]\r\n\
._WndType=WndWindow\r\n\
._Parent=wndMain\r\n\
Left=0\r\n\
Top=0\r\n\
Width=42\r\n\
Height=48\r\n\
Hide=1\r\n\
\r\n\
[ImediaLeftSkill]\r\n\
._WndType=WndImage\r\n\
._Parent=HiddenGroup\r\n\
Left=4\r\n\
Top=4\r\n\
Width=36\r\n\
Height=36\r\n\
\r\n\
[ImediaRightSkill]\r\n\
._WndType=WndImage\r\n\
._Parent=wndMain\r\n\
Left=46\r\n\
Top=4\r\n\
Width=36\r\n\
Height=36\r\n\
\r\n\
[Occluder]\r\n\
._WndType=WndImage\r\n\
._Parent=wndMain\r\n\
Left=46\r\n\
Top=4\r\n\
Width=36\r\n\
Height=36\r\n";

    let doc = parse_layout(bar_ini, LEGACY_SKILL_BAR_HASH);
    let mut docs = world_item_layouts();
    docs.push(doc);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_SKILL_BAR_HASH));
    bind_legacy_skill_bar_widgets(&mut shell.screens_mut()[0]);

    let vfs = world_vfs_from_data_dir(&data_dir);
    let mut sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    sim.world.skills = synthetic_rich_combat_skill_table();
    let mut session = GameSession::new(sim);
    session.left_skill = Some((107, 5));
    session.right_skill = Some((105, 3));

    let mut host = ScreenHost::new((800, 600), shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");

    let metrics = FixedMetrics { per_char: 7 };
    let left_pt = slot_center(&host, "ImediaLeftSkill");
    let right_pt = slot_center(&host, "ImediaRightSkill");

    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: (left_pt.x as f32, left_pt.y as f32),
            physical: (f64::from(left_pt.x), f64::from(left_pt.y)),
        },
        10,
        &metrics,
    );
    assert!(
        !host
            .draw_list(10, &metrics)
            .texts()
            .any(|t| t.text.as_ref().contains("Thieu Lam Quyen")),
        "KUiSkillBar slot under hidden parent must not render tooltip"
    );

    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: (right_pt.x as f32, right_pt.y as f32),
            physical: (f64::from(right_pt.x), f64::from(right_pt.y)),
        },
        20,
        &metrics,
    );
    assert!(
        !host
            .draw_list(20, &metrics)
            .texts()
            .any(|t| t.text.as_ref().contains("Thien Thu Chuong")),
        "occluded KUiSkillBar slot must not render tooltip"
    );
}
