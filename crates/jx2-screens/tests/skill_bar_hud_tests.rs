use std::path::PathBuf;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_combat::SkillTable;
use jx2_screens::host::{
    bind_legacy_skill_bar_widgets, draw_legacy_skill_bar_overlay, prepare_legacy_skill_bar_layout,
    world_item_layouts, ScreenHost, LEGACY_SKILL_BAR_HASH,
};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    load_layout_from_pak, parse_layout, DawnUiShell, DrawItem, DrawList, LayoutLoader, SpriteKey,
    WidgetFlags, WndClass,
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
