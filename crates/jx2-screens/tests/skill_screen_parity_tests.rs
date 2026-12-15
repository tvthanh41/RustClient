use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton as AppMouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_protocol::npc::S2cNpcTagValueSync;
use jx2_protocol::{ProtocolDispatcher, S2cLifeSkillSync, ServerPacket};
use jx2_screens::host::{
    bind_legacy_quickbar_widgets, compose_legacy_f5_layout_with_tabs,
    prepare_legacy_quickbar_layout, world_item_layouts, ScreenHost, LEGACY_F5_BOOK_HASH,
    LEGACY_F5_FRAME_HASH, LEGACY_F5_LIVE_SKILL_HASH, LEGACY_QUICKBAR_HASH,
};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    DawnUiShell, LayoutLoader, MouseButton as UiMouseButton, PointI, UiAction, UiEvent,
    WidgetFlags, WndClass,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const LEGACY_BOOK_APPENDIX_HASH: u32 = 0xe462_7a9b;
const VIEWPORT: (u32, u32) = (800, 600);

fn real_data_dir() -> Option<&'static Path> {
    let dir = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original\data");
    dir.is_dir().then_some(dir)
}

fn pak_vfs(pak_names: &[&str]) -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in pak_names {
        let archive = PakArchive::open(data_dir.join(pak_name))
            .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("packet must encode")
        .to_vec();
    assert!(
        host.world_session_mut()
            .expect("world session attached")
            .feed_network_frame(&bytes),
        "packet frame must apply"
    );
}

fn click_shell_center(shell: &mut DawnUiShell, hash: u32, widget_name: &str) -> Vec<UiAction> {
    let rect = {
        let screen = shell
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .unwrap_or_else(|| panic!("screen 0x{hash:08x} missing"));
        let id = screen
            .tree
            .find(widget_name)
            .unwrap_or_else(|| panic!("widget {widget_name} missing"));
        screen.tree.widget(id).unwrap().absolute
    };
    let pos = PointI::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
    let _ = shell.handle(
        &UiEvent::MouseDown {
            pos,
            button: UiMouseButton::Left,
        },
        100,
    );
    shell
        .handle(
            &UiEvent::MouseUp {
                pos,
                button: UiMouseButton::Left,
            },
            110,
        )
        .actions
}

#[test]
fn real_pak_f5_binds_help_bgbtn_and_live_skill_recipe_buttons() {
    let Some(data_dir) = real_data_dir() else {
        return;
    };
    let mut paks = vec![
        "update_c.pak",
        "shiina.pak",
        "ui.pak",
        "settings.pak",
        "settings_c.pak",
        "image.pak",
        "uimage.pak",
    ];
    paks.extend_from_slice(NPC_FIXTURE_ARCHIVE_PRECEDENCE);
    let vfs = pak_vfs(&paks);
    let archives = vec![
        PakArchive::open(data_dir.join("shiina.pak")).unwrap(),
        PakArchive::open(data_dir.join("update_c.pak")).unwrap(),
        PakArchive::open(data_dir.join("ui.pak")).unwrap(),
    ];
    let loader = LayoutLoader::from_archive_hashes(
        &[
            LEGACY_F5_FRAME_HASH,
            0xf2ac_33c8,
            LEGACY_F5_LIVE_SKILL_HASH,
            LEGACY_F5_BOOK_HASH,
            0xedd1_0ced,
        ],
        &archives,
    )
    .unwrap();
    let composed_f5 = compose_legacy_f5_layout_with_tabs(
        loader.by_hash(LEGACY_F5_FRAME_HASH).unwrap(),
        loader.by_hash(0xf2ac_33c8).unwrap(),
        loader.by_hash(0xedd1_0ced),
        [
            loader.by_hash(LEGACY_F5_LIVE_SKILL_HASH),
            loader.by_hash(LEGACY_F5_BOOK_HASH),
            loader.by_hash(LEGACY_F5_BOOK_HASH),
        ],
    );
    let mut docs = world_item_layouts();
    docs.push(composed_f5);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation init");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");

    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1001,
            pairs: vec![(0x14, 0), (0x15, 100), (0x16, 0), (0x17, 100)],
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::LifeSkillSync(S2cLifeSkillSync {
            skill_type: 1,
            skill_id: 10,
            level: 3,
            max_level: 10,
            exp: 40,
            flag: 1,
        }),
    );

    let metrics = FixedMetrics { per_char: 7 };
    let res = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F5,
            is_repeat: false,
        },
        10,
        &metrics,
    );
    assert_eq!(res.opened, Some(LEGACY_F5_FRAME_HASH));

    let f5 = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
        .expect("F5 open");

    for (name, expected_script) in [
        ("BtnHelp", "Open(\"help\")"),
        ("BGBtn_10", "SkillF5BgBtn10()"),
        ("TabPage_1_btnBaseSkill1", "Open(\"crafting\")"),
        ("TabPage_1_btnSkill1", "Open(\"crafting\")"),
        ("TabPage_1_btnSkill4", "Open(\"crafting\")"),
    ] {
        let wid = f5
            .tree
            .find(name)
            .unwrap_or_else(|| panic!("missing widget {name}"));
        let w = f5.tree.widget(wid).unwrap();
        assert!(
            !w.flags.contains(WidgetFlags::DISABLED),
            "{name} must be enabled"
        );
        assert!(
            w.flags.contains(WidgetFlags::INTERACTIVE),
            "{name} must be interactive"
        );
        let script = w
            .props
            .get_bytes("Script")
            .map(|b| String::from_utf8_lossy(b).into_owned());
        assert_eq!(script.as_deref(), Some(expected_script), "{name} script");
    }

    // Verify clicking Tab 1 switches to KUiLiveSkill, then recipe opener click runs cleanly.
    let tab1_rect = {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .unwrap();
        f5.tree
            .widget(f5.tree.find("BtnInfoPad_1").unwrap())
            .unwrap()
            .absolute
    };
    let tab1_pos = (
        (tab1_rect.x + tab1_rect.width / 2) as f32,
        (tab1_rect.y + tab1_rect.height / 2) as f32,
    );
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: AppMouseButton::Left,
            logical: tab1_pos,
        },
        20,
        &metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: AppMouseButton::Left,
            logical: tab1_pos,
        },
        30,
        &metrics,
    );

    let recipe_rect = {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .unwrap();
        let tp1 = f5.tree.widget(f5.tree.find("TabPage_1").unwrap()).unwrap();
        assert!(
            !tp1.flags.contains(WidgetFlags::HIDDEN),
            "TabPage_1 must be visible after clicking BtnInfoPad_1"
        );
        f5.tree
            .widget(f5.tree.find("TabPage_1_btnBaseSkill1").unwrap())
            .unwrap()
            .absolute
    };
    let recipe_pos = (
        (recipe_rect.x + recipe_rect.width / 2) as f32,
        (recipe_rect.y + recipe_rect.height / 2) as f32,
    );
    let recipe_down = host.handle_input(
        &InputEvent::MouseDown {
            button: AppMouseButton::Left,
            logical: recipe_pos,
        },
        40,
        &metrics,
    );
    let recipe_up = host.handle_input(
        &InputEvent::MouseUp {
            button: AppMouseButton::Left,
            logical: recipe_pos,
        },
        50,
        &metrics,
    );
    assert!(
        recipe_down.consumed,
        "TabPage_1_btnBaseSkill1 MouseDown must be consumed"
    );
    assert!(
        recipe_up.consumed,
        "TabPage_1_btnBaseSkill1 MouseUp must be consumed"
    );
    assert!(
        recipe_up
            .actions
            .iter()
            .any(|a| matches!(a, UiAction::OpenScreen(s) if s == "crafting")),
        "TabPage_1_btnBaseSkill1 click must emit OpenScreen(\"crafting\"), got {:?}",
        recipe_up.actions
    );
}

#[test]
fn real_pak_quickbar_binds_expand_and_lock_buttons_in_shell() {
    let Some(data_dir) = real_data_dir() else {
        return;
    };
    let archives = vec![
        PakArchive::open(data_dir.join("shiina.pak")).unwrap(),
        PakArchive::open(data_dir.join("update_c.pak")).unwrap(),
        PakArchive::open(data_dir.join("ui.pak")).unwrap(),
    ];
    let loader = LayoutLoader::from_archive_hashes(&[LEGACY_QUICKBAR_HASH], &archives).unwrap();
    let qb_doc = prepare_legacy_quickbar_layout(loader.by_hash(LEGACY_QUICKBAR_HASH).unwrap());
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![qb_doc]),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_QUICKBAR_HASH));
    let qb_mut = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
        .unwrap();
    bind_legacy_quickbar_widgets(qb_mut, |_| false);

    let actions = click_shell_center(&mut shell, LEGACY_QUICKBAR_HASH, "BtnMainExpand");
    assert_eq!(
        actions,
        vec![UiAction::RunScript("QuickBarToggleExpand()".to_owned())]
    );

    // Reveal SubBar + BarLock to verify BarLock click action and non-overlapping bounds in DawnUiShell.
    {
        let qb_mut = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
            .unwrap();
        for name in ["SubBar", "BarLock"] {
            let id = qb_mut.tree.find(name).unwrap();
            let w = qb_mut.tree.widget_mut(id).unwrap();
            w.flags.remove(WidgetFlags::HIDDEN | WidgetFlags::DISABLED);
            w.flags.insert(WidgetFlags::INTERACTIVE);
        }
        let main_rect = qb_mut.tree.widget(qb_mut.root).unwrap().absolute;
        let expand_rect = qb_mut
            .tree
            .widget(qb_mut.tree.find("BtnMainExpand").unwrap())
            .unwrap()
            .absolute;
        let sub_id = qb_mut.tree.find("SubBar").unwrap();
        let sub_rect = qb_mut.tree.widget(sub_id).unwrap().absolute;
        let lock_w = qb_mut
            .tree
            .widget(qb_mut.tree.find("BarLock").unwrap())
            .unwrap();
        let box_w = qb_mut
            .tree
            .widget(qb_mut.tree.find("BarBox_0").unwrap())
            .unwrap();
        assert_eq!(lock_w.parent, Some(sub_id), "BarLock must parent to SubBar");
        assert_eq!(box_w.parent, Some(sub_id), "BarBox_0 must parent to SubBar");
        assert!(
            sub_rect.y + sub_rect.height <= main_rect.y
                && sub_rect.intersect(&main_rect).is_empty(),
            "SubBar {sub_rect:?} must sit strictly above Main {main_rect:?}"
        );
        assert!(
            sub_rect.intersect(&expand_rect).is_empty()
                && lock_w.absolute.intersect(&main_rect).is_empty()
                && lock_w.absolute.intersect(&expand_rect).is_empty(),
            "SubBar/BarLock must not overlap Main or BtnMainExpand"
        );
    }
    let lock_actions = click_shell_center(&mut shell, LEGACY_QUICKBAR_HASH, "BarLock");
    assert_eq!(
        lock_actions,
        vec![UiAction::RunScript("QuickBarLock()".to_owned())]
    );
}

#[test]
fn real_pak_book_appendix_layout_opens_in_shell_with_expected_controls() {
    let Some(data_dir) = real_data_dir() else {
        return;
    };
    let archives = vec![
        PakArchive::open(data_dir.join("shiina.pak")).unwrap(),
        PakArchive::open(data_dir.join("update_c.pak")).unwrap(),
        PakArchive::open(data_dir.join("ui.pak")).unwrap(),
    ];
    let loader =
        LayoutLoader::from_archive_hashes(&[LEGACY_BOOK_APPENDIX_HASH], &archives).unwrap();
    let doc = loader
        .by_hash(LEGACY_BOOK_APPENDIX_HASH)
        .expect("KUiBookAppendix layout in ui.pak");

    for required in [
        "Main",
        "BtnAddPoint",
        "BtnExchangePoint",
        "BtnSpeed_0",
        "BtnSpeed_1",
        "BtnSpeed_2",
        "BtnSpeed_3",
        "BtnAutoRead",
        "ImgKeyBack_0",
        "ImgKeyBack_New",
        "TxtPractice",
        "TxtProgress",
        "prcJingli",
    ] {
        assert!(
            doc.sections
                .iter()
                .any(|s| s.name.eq_ignore_ascii_case(required)),
            "0x{LEGACY_BOOK_APPENDIX_HASH:08x} missing section {required}"
        );
    }

    let mut prepared = doc.clone();
    prepared.hash = LEGACY_BOOK_APPENDIX_HASH;
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![prepared]),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_BOOK_APPENDIX_HASH));
    let screen = shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_BOOK_APPENDIX_HASH)
        .unwrap();

    for btn in ["BtnAddPoint", "BtnExchangePoint"] {
        let w = screen.tree.widget(screen.tree.find(btn).unwrap()).unwrap();
        assert_eq!(
            w.class,
            WndClass::WndLabeledBtn,
            "{btn} must parse as WndLabeledBtn from real PAK"
        );
        assert!(!w.absolute.is_empty());
    }
    let new_slot = screen
        .tree
        .widget(screen.tree.find("ImgKeyBack_New").unwrap())
        .unwrap();
    assert!(
        new_slot.flags.contains(WidgetFlags::HIDDEN),
        "ImgKeyBack_New must default to Hide=1 in real PAK"
    );
    for ctrl in [
        "BtnSpeed_0",
        "BtnSpeed_1",
        "BtnSpeed_2",
        "BtnSpeed_3",
        "BtnAutoRead",
        "ImgKeyBack_0",
        "prcJingli",
    ] {
        let w = screen.tree.widget(screen.tree.find(ctrl).unwrap()).unwrap();
        assert!(!w.absolute.is_empty(), "{ctrl} must have non-empty bounds");
    }
}
