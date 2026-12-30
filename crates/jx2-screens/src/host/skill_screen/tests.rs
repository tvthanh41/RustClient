use std::sync::Arc;

use jx2_app::GameSession;
use jx2_combat::SkillTable;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, PointI, SpriteKey, WidgetFlags,
    WndClass,
};
use jx2_vfs::VirtualFileSystem;

use super::f5_book::wrap_sub_book_article_lines;
use super::f5_hit::{apply_scroll_delta, top_f5_scroll_screen};
use super::quickbar::{legacy_quickbar_slot_rects, legacy_quickbar_subbar_slot_rects};

use super::*;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::LayoutLoader;

const OVERLAY_HASH: u32 = 0x4A58_9901;
const MODAL_HASH: u32 = 0x4A58_9902;

fn make_shell(extra_docs: Vec<LayoutDoc>, viewport: (i32, i32)) -> DawnUiShell {
    let mut docs = vec![skill_layout()];
    docs.extend(extra_docs);
    DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        viewport,
        Box::new(MemoryClipboard::default()),
    )
}

#[test]
fn scroll_delta_clamps_before_upward_scroll_and_handles_extreme_deltas() {
    let mut offset = 4;
    assert!(apply_scroll_delta(&mut offset, 9, 1.0));
    assert_eq!(offset, 0);

    let mut offset = 0;
    assert!(apply_scroll_delta(&mut offset, 12, -1e12));
    assert_eq!(offset, 4);

    assert!(!apply_scroll_delta(&mut offset, 12, f32::NEG_INFINITY));
    assert!(!apply_scroll_delta(&mut offset, 12, f32::NAN));
    assert_eq!(offset, 4);
}

#[test]
fn f5_scroll_target_respects_penetrable_overlap_and_modal_floor() {
    let overlay = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=340\nTop=110\nWidth=100\nHeight=100\n",
        OVERLAY_HASH,
    );
    let penetrable_hash: u32 = 0x4A58_9903;
    let penetrable = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=340\nTop=110\nWidth=100\nHeight=100\nPenetrable=1\n",
        penetrable_hash,
    );
    let modal = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=10\nTop=10\nWidth=60\nHeight=60\n",
        MODAL_HASH,
    );

    let mut shell = make_shell(vec![overlay, penetrable, modal], (800, 600));
    assert!(shell.open(F5_SKILLS_HASH));
    assert!(is_f5_scroll_target(&shell, PointI::new(360, 138)));

    // Non-modal window overlapping the cursor blocks F5 beneath it.
    assert!(shell.open(OVERLAY_HASH));
    assert!(!is_f5_scroll_target(&shell, PointI::new(360, 138)));
    assert!(is_f5_scroll_target(&shell, PointI::new(500, 138)));

    // Penetrable overlay lets hit-testing fall through to F5 beneath.
    let overlay_id = shell
        .screens()
        .iter()
        .find(|s| s.hash == OVERLAY_HASH)
        .unwrap()
        .id;
    assert!(shell.close(overlay_id).is_some());
    assert!(shell.open(penetrable_hash));
    assert!(is_f5_scroll_target(&shell, PointI::new(360, 138)));

    // Modal above F5 blocks F5 even outside the modal bounds.
    assert!(shell.open_modal(MODAL_HASH));
    assert!(!is_f5_scroll_target(&shell, PointI::new(500, 138)));
}

#[test]
fn sub_book_article_splits_on_dollar_and_wraps_long_segments() {
    let metrics = jx2_ui::widgets::FixedMetrics { per_char: 7 };
    let lines = wrap_sub_book_article_lines("Alpha$Beta Gamma Delta$", 12, 60, &metrics);
    assert_eq!(lines[0], "Alpha");
    assert!(lines.len() >= 3, "long segment must wrap: {lines:?}");
}

fn real_client_session() -> Option<GameSession> {
    let client_path = std::path::Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    if !client_path.is_dir() {
        return None;
    }
    let data_dir = jx2_vfs::resolve_or_default_child(client_path, "data");
    let mut vfs = VirtualFileSystem::new(client_path, jx2_vfs::FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let archive =
            jx2_vfs::PakArchive::open(jx2_vfs::resolve_or_default_child(&data_dir, pak_name))
                .ok()?;
        vfs.add_package(archive);
    }
    let sim = jx2_world::WorldSimulation::new(Arc::new(vfs)).ok()?;
    Some(GameSession::new(sim))
}

#[test]
fn f5_bg_btn_and_live_skill_recipe_helpers_resolve_real_widgets() {
    let f5_doc = parse_layout(
        b"[Main]\n._WndType=WndImage\nLeft=0\nTop=0\nWidth=400\nHeight=300\n\
[SkillBox_10]\n._WndType=WndObjectBox\n._Parent=Main\nLeft=10\nTop=10\nWidth=36\nHeight=36\nSkillId=113\nBGBtn=BGBtn_10\n\
[BGBtn_10]\n._WndType=WndButton\n._Parent=Main\nLeft=8\nTop=8\nWidth=40\nHeight=40\n\
[SkillBox_11]\n._WndType=WndObjectBox\n._Parent=Main\nLeft=60\nTop=10\nWidth=36\nHeight=36\nSkillId=2328\nBGBtn=BGBtn_11\n\
[SkillBox_12]\n._WndType=WndObjectBox\n._Parent=Main\nLeft=100\nTop=10\nWidth=36\nHeight=36\nSkillId=2329\nBGBtn=BGBtn_11\n\
[BGBtn_11]\n._WndType=WndButton\n._Parent=Main\nLeft=58\nTop=8\nWidth=80\nHeight=40\n",
        LEGACY_F5_FRAME_HASH,
    );
    let mut shell = make_shell(vec![f5_doc], (800, 600));
    assert!(shell.open(LEGACY_F5_FRAME_HASH), "open F5");
    let f5_mut = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
        .unwrap();
    bind_legacy_f5_widgets(f5_mut, |_| false, None);

    let skills =
        SkillTable::parse(b"SkillName\tSkillId\nSkillA\t113\nSkillB\t2328\nSkillC\t2329\n");
    let f5_screen = shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
        .unwrap();
    let bg10 = resolve_f5_bg_btn_info(f5_screen, &skills, "BGBtn_10").expect("bg10");
    assert_eq!(bg10.skill_id, 113);
    assert_eq!(bg10.owner_skill_ids, vec![113]);
    let bg11 = resolve_f5_bg_btn_info(f5_screen, &skills, "BGBtn_11").expect("bg11");
    assert_eq!(bg11.skill_id, 2328);
    assert_eq!(bg11.owner_skill_ids, vec![2328, 2329]);

    let Some(mut session) = real_client_session() else {
        return;
    };
    let mut dispatcher = jx2_protocol::ProtocolDispatcher::new();
    let frame = dispatcher
        .encode_s2c(&jx2_protocol::ServerPacket::LifeSkillSync(
            jx2_protocol::S2cLifeSkillSync {
                skill_type: 2,
                skill_id: 42,
                level: 5,
                max_level: 10,
                exp: 80,
                flag: 1,
            },
        ))
        .unwrap()
        .to_vec();
    assert!(session.feed_network_frame(&frame));
    let r0 = resolve_live_skill_recipe_open(&session, 0, "TabPage_1_btnBaseSkill1").unwrap();
    assert_eq!(r0.target_screen, "crafting");
    assert_eq!(r0.skill_id, Some(42));
    let r1 = resolve_live_skill_recipe_open(&session, 0, "TabPage_1_btnSkill1").unwrap();
    assert_eq!(r1.target_screen, "crafting");
    assert_eq!(r1.skill_id, Some(42));
    assert!(resolve_live_skill_recipe_open(&session, 0, "OtherWidget").is_none());
}

#[test]
fn quickbar_expand_and_lock_helpers_update_subbar_and_draw_state() {
    let qb_raw = parse_layout(
        b"[Main]\n._WndType=WndImage\nLeft=0\nTop=540\nWidth=420\nHeight=48\nBoxIntervalX=42\n\
[BtnMainExpand]\n._WndType=WndButton\n._Parent=Main\nLeft=382\nTop=12\nWidth=15\nHeight=15\n\
[MainBox_0]\n._WndType=WndObjectBox\n._Parent=Main\nLeft=50\nTop=4\nWidth=36\nHeight=36\n\
[SubBar]\n._WndType=WndImage\n._Parent=Main\nLeft=36\nTop=-44\nWidth=350\nHeight=44\n\
[SubBarImg]\n._WndType=WndImage\n._Parent=SubBar\nLeft=0\nTop=0\nWidth=350\nHeight=44\n\
[BarPageNum]\n._WndType=WndText\n._Parent=SubBar\nLeft=4\nTop=4\nWidth=20\nHeight=12\n\
[BarBox_0]\n._WndType=WndObjectBox\n._Parent=SubBar\nLeft=0\nTop=0\nWidth=36\nHeight=36\n\
[BarSpecialNum_0]\n._WndType=WndText\n._Parent=SubBar\nLeft=25\nTop=30\nWidth=13\nHeight=12\n\
[BarLock]\n._WndType=WndButton\n._Parent=SubBar\nLeft=333\nTop=0\nWidth=21\nHeight=21\n\
[BarUnlock]\n._WndType=WndButton\n._Parent=SubBar\nLeft=333\nTop=0\nWidth=21\nHeight=21\n",
        LEGACY_QUICKBAR_HASH,
    );
    let mut shell = make_shell(vec![prepare_legacy_quickbar_layout(&qb_raw)], (800, 600));
    assert!(shell.open(LEGACY_QUICKBAR_HASH), "open qb");
    let qb_mut = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
        .unwrap();
    bind_legacy_quickbar_widgets(qb_mut, |_| false);

    let mut state = SkillUiState::default();
    {
        let screen = shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
            .unwrap();
        assert!(legacy_quickbar_subbar_slot_rects(screen, (800, 600)).is_none());
    }

    let expanded = {
        let screen = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
            .unwrap();
        toggle_legacy_quickbar_expand(&mut state, screen)
    };
    assert!(expanded);
    {
        let screen = shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
            .unwrap();
        assert!(legacy_quickbar_subbar_slot_rects(screen, (800, 600)).is_some());
        let lock_w = screen
            .tree
            .widget(screen.tree.find("BarLock").unwrap())
            .unwrap();
        let unlock_w = screen
            .tree
            .widget(screen.tree.find("BarUnlock").unwrap())
            .unwrap();
        assert!(!lock_w.flags.contains(WidgetFlags::HIDDEN));
        assert!(unlock_w.flags.contains(WidgetFlags::HIDDEN));
    }

    {
        let screen = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
            .unwrap();
        set_legacy_quickbar_locked(&mut state, screen, true);
    }
    let screen = shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
        .unwrap();
    let lock_w = screen
        .tree
        .widget(screen.tree.find("BarLock").unwrap())
        .unwrap();
    let unlock_w = screen
        .tree
        .widget(screen.tree.find("BarUnlock").unwrap())
        .unwrap();
    assert!(lock_w.flags.contains(WidgetFlags::HIDDEN));
    assert!(!unlock_w.flags.contains(WidgetFlags::HIDDEN));

    if let Some(session) = real_client_session() {
        let mut dl = DrawList::default();
        draw_legacy_quickbar_overlay(screen, &mut dl, (800, 600), &session, 0);
        assert!(dl.stats.quads >= 8, "expanded subbar emits slot boxes");
    }
}

#[test]
fn book_appendix_standalone_layout_scripts_and_overlay_work() {
    let raw = parse_layout(
        b"[Main]\n._WndType=WndImage\nLeft=100\nTop=80\nWidth=440\nHeight=333\n\
[Settings]\nFoo=1\n[Data]\nBar=2\n\
[ImgKeyBack_0]\n._WndType=WndImage\n._Parent=Main\nLeft=16\nTop=20\nWidth=40\nHeight=40\n\
[TxtDescrib_0]\n._WndType=WndText\n._Parent=Main\nLeft=64\nTop=24\nWidth=200\nHeight=16\n\
[TxtPractice]\n._WndType=WndText\n._Parent=Main\nLeft=20\nTop=180\nWidth=100\nHeight=16\n$Text=999/999\n\
[TxtProgress]\n._WndType=WndText\n._Parent=Main\nLeft=140\nTop=180\nWidth=100\nHeight=16\n$Text=%d/%d\n\
[prcJingli]\n._WndType=WndImage\n._Parent=Main\nLeft=20\nTop=200\nWidth=200\nHeight=12\n\
[BtnAddPoint]\n._WndType=WndButton\n._Parent=Main\nLeft=240\nTop=180\nWidth=60\nHeight=20\n\
[BtnExchangePoint]\n._WndType=WndButton\n._Parent=Main\nLeft=310\nTop=180\nWidth=60\nHeight=20\n\
[BtnSpeed_0]\n._WndType=WndButton\n._Parent=Main\nLeft=20\nTop=230\nWidth=40\nHeight=20\n\
[BtnSpeed_1]\n._WndType=WndButton\n._Parent=Main\nLeft=70\nTop=230\nWidth=40\nHeight=20\n\
[BtnAutoRead]\n._WndType=WndButton\n._Parent=Main\nLeft=20\nTop=260\nWidth=60\nHeight=20\n",
        LEGACY_BOOK_APPENDIX_HASH,
    );
    let mut shell = make_shell(vec![prepare_legacy_book_appendix_layout(&raw)], (800, 600));
    assert!(shell.open(LEGACY_BOOK_APPENDIX_HASH), "open appendix");
    let screen = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_BOOK_APPENDIX_HASH)
        .unwrap();
    bind_legacy_book_appendix_widgets(screen, |_| false);

    let mut state = BookAppendixUiState {
        max_practice_points: 10,
        jingli: 5,
        max_jingli: 10,
        ..Default::default()
    };
    assert!(screen
        .tree
        .widget(screen.tree.find("Settings").unwrap())
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
    assert!(handle_book_appendix_script(
        &mut state,
        screen,
        SCRIPT_BOOK_APPENDIX_ADD_POINT
    ));
    assert_eq!(state.practice_points, 1);
    assert!(handle_book_appendix_script(
        &mut state,
        screen,
        SCRIPT_BOOK_APPENDIX_EXCHANGE_POINT
    ));
    assert_eq!((state.practice_points, state.jingli), (2, 4));
    assert!(handle_book_appendix_script(
        &mut state,
        screen,
        "BookAppendixSpeed1()"
    ));
    assert_eq!(state.selected_speed, 1);
    assert!(handle_book_appendix_script(
        &mut state,
        screen,
        SCRIPT_BOOK_APPENDIX_AUTO_READ
    ));
    assert!(state.auto_read_enabled);
    assert!(handle_book_appendix_script(
        &mut state,
        screen,
        "BookAppendixSelectSlot0()"
    ));
    assert_eq!(state.selected_slot, Some(0));

    if let Some(session) = real_client_session() {
        let mut dl = DrawList::default();
        draw_legacy_book_appendix_overlay(screen, &mut dl, (800, 600), &state, &session);
        assert!(dl.stats.texts >= 2);
        assert!(dl.stats.quads >= 1);
    }
}

fn real_ui_archives() -> Option<Vec<jx2_vfs::PakArchive>> {
    let data_dir = std::path::Path::new(r"D:\Games\Volam\Client-2021-Offline-Original\data");
    if !data_dir.is_dir() {
        return None;
    }
    Some(vec![
        jx2_vfs::PakArchive::open(data_dir.join("shiina.pak")).ok()?,
        jx2_vfs::PakArchive::open(data_dir.join("update_c.pak")).ok()?,
        jx2_vfs::PakArchive::open(data_dir.join("ui.pak")).ok()?,
    ])
}

fn click_widget_center(
    shell: &mut DawnUiShell,
    hash: u32,
    widget_name: &str,
) -> Vec<jx2_ui::UiAction> {
    let rect = {
        let screen = shell
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .unwrap_or_else(|| panic!("missing screen 0x{hash:08x}"));
        let id = screen
            .tree
            .find(widget_name)
            .unwrap_or_else(|| panic!("missing widget {widget_name}"));
        screen.tree.widget(id).unwrap().absolute
    };
    let pos = PointI::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
    let _ = shell.handle(
        &jx2_ui::UiEvent::MouseDown {
            pos,
            button: jx2_ui::MouseButton::Left,
        },
        100,
    );
    shell
        .handle(
            &jx2_ui::UiEvent::MouseUp {
                pos,
                button: jx2_ui::MouseButton::Left,
            },
            110,
        )
        .actions
}

#[test]
fn real_pak_quickbar_expand_lock_and_non_overlapping_subbar_bounds() {
    let Some(archives) = real_ui_archives() else {
        return;
    };
    let loader = LayoutLoader::from_archive_hashes(&[LEGACY_QUICKBAR_HASH], &archives).unwrap();
    let qb_doc = prepare_legacy_quickbar_layout(loader.by_hash(LEGACY_QUICKBAR_HASH).unwrap());
    let mut shell = make_shell(vec![qb_doc], (800, 600));
    assert!(shell.open(LEGACY_QUICKBAR_HASH));
    {
        let qb_mut = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
            .unwrap();
        bind_legacy_quickbar_widgets(qb_mut, |_| false);
    }

    let mut state = SkillUiState::default();
    assert_eq!(
        click_widget_center(&mut shell, LEGACY_QUICKBAR_HASH, "BtnMainExpand"),
        vec![jx2_ui::UiAction::RunScript(SCRIPT_QB_EXPAND.to_owned())]
    );
    {
        let qb_mut = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
            .unwrap();
        assert!(toggle_legacy_quickbar_expand(&mut state, qb_mut));
    }

    {
        let screen = shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
            .unwrap();
        let main_rect = screen.tree.widget(screen.root).unwrap().absolute;
        let expand_rect = screen
            .tree
            .widget(screen.tree.find("BtnMainExpand").unwrap())
            .unwrap()
            .absolute;
        let sub_rect = screen
            .tree
            .widget(screen.tree.find("SubBar").unwrap())
            .unwrap()
            .absolute;
        let lock_rect = screen
            .tree
            .widget(screen.tree.find("BarLock").unwrap())
            .unwrap()
            .absolute;
        let page_rect = screen
            .tree
            .widget(screen.tree.find("BarPageNum").unwrap())
            .unwrap()
            .absolute;
        let main_slots = legacy_quickbar_slot_rects(screen, (800, 600)).unwrap();
        let sub_slots = legacy_quickbar_subbar_slot_rects(screen, (800, 600)).unwrap();

        assert!(
            sub_rect.y + sub_rect.height <= main_rect.y,
            "SubBar {sub_rect:?} must sit strictly above Main {main_rect:?}"
        );
        assert!(
            sub_rect.intersect(&main_rect).is_empty(),
            "SubBar must not overlap Main"
        );
        assert!(
            sub_rect.intersect(&expand_rect).is_empty(),
            "SubBar must not overlap BtnMainExpand {expand_rect:?}"
        );
        assert!(
            lock_rect.intersect(&main_rect).is_empty()
                && lock_rect.intersect(&expand_rect).is_empty(),
            "BarLock {lock_rect:?} must not overlap Main or BtnMainExpand"
        );
        assert!(
            page_rect.intersect(&main_rect).is_empty(),
            "BarPageNum {page_rect:?} must not overlap Main"
        );
        for (col, (&m, &s)) in main_slots.iter().zip(sub_slots.iter()).enumerate() {
            assert!(
                s.y + s.height <= m.y && s.intersect(&m).is_empty(),
                "subbar col {col} {s:?} overlaps main col {m:?}"
            );
            assert!(
                s.intersect(&expand_rect).is_empty() && s.intersect(&lock_rect).is_empty(),
                "subbar col {col} {s:?} overlaps BtnMainExpand/BarLock"
            );
        }
    }

    assert_eq!(
        click_widget_center(&mut shell, LEGACY_QUICKBAR_HASH, "BarLock"),
        vec![jx2_ui::UiAction::RunScript(SCRIPT_QB_LOCK.to_owned())]
    );
    {
        let qb_mut = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
            .unwrap();
        assert!(set_legacy_quickbar_locked(&mut state, qb_mut, true));
        assert!(qb_mut
            .tree
            .widget(qb_mut.tree.find("BarLock").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(!qb_mut
            .tree
            .widget(qb_mut.tree.find("BarUnlock").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
    }
    assert_eq!(
        click_widget_center(&mut shell, LEGACY_QUICKBAR_HASH, "BarUnlock"),
        vec![jx2_ui::UiAction::RunScript(SCRIPT_QB_UNLOCK.to_owned())]
    );

    if let Some(session) = real_client_session() {
        let screen = shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
            .unwrap();
        let mut dl = DrawList::default();
        draw_legacy_quickbar_overlay(screen, &mut dl, (800, 600), &session, 0);
        assert!(dl.stats.quads >= 8, "expanded subbar emits slot boxes");
    }
}

#[test]
fn real_pak_book_appendix_bind_script_and_overlay_preserve_controls() {
    let Some(archives) = real_ui_archives() else {
        return;
    };
    let loader =
        LayoutLoader::from_archive_hashes(&[LEGACY_BOOK_APPENDIX_HASH], &archives).unwrap();
    let doc =
        prepare_legacy_book_appendix_layout(loader.by_hash(LEGACY_BOOK_APPENDIX_HASH).unwrap());
    let mut shell = make_shell(vec![doc], (800, 600));
    assert!(shell.open(LEGACY_BOOK_APPENDIX_HASH));
    {
        let screen = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_BOOK_APPENDIX_HASH)
            .unwrap();
        bind_legacy_book_appendix_widgets(screen, |_| true);

        for btn in ["BtnAddPoint", "BtnExchangePoint"] {
            let w = screen.tree.widget(screen.tree.find(btn).unwrap()).unwrap();
            assert_eq!(
                w.class,
                WndClass::WndLabeledBtn,
                "{btn} must preserve WndLabeledBtn"
            );
            assert!(!w.flags.contains(WidgetFlags::HIDDEN));
            assert!(w.flags.contains(WidgetFlags::INTERACTIVE));
        }
        let new_slot = screen
            .tree
            .widget(screen.tree.find("ImgKeyBack_New").unwrap())
            .unwrap();
        assert!(
            new_slot.flags.contains(WidgetFlags::HIDDEN),
            "ImgKeyBack_New must remain hidden when Hide=1"
        );

        for txt_name in ["TxtPractice", "TxtProgress", "TxtDescrib_0", "TxtDescrib_1"] {
            let w = screen
                .tree
                .widget(screen.tree.find(txt_name).unwrap())
                .unwrap();
            assert_eq!(w.props.get_text("$Text").as_deref().unwrap_or(""), "");
            assert_eq!(w.props.get_text("$PrefixText").as_deref().unwrap_or(""), "");
        }
    }

    let mut state = BookAppendixUiState {
        max_practice_points: 10,
        jingli: 5,
        max_jingli: 10,
        ..Default::default()
    };
    for (widget_name, expected_script) in [
        ("BtnAddPoint", SCRIPT_BOOK_APPENDIX_ADD_POINT),
        ("BtnExchangePoint", SCRIPT_BOOK_APPENDIX_EXCHANGE_POINT),
        ("BtnAutoRead", SCRIPT_BOOK_APPENDIX_AUTO_READ),
        ("BtnSpeed_1", "BookAppendixSpeed1()"),
        ("ImgKeyBack_0", "BookAppendixSelectSlot0()"),
    ] {
        let actions = click_widget_center(&mut shell, LEGACY_BOOK_APPENDIX_HASH, widget_name);
        assert_eq!(
            actions,
            vec![jx2_ui::UiAction::RunScript(expected_script.to_owned())],
            "{widget_name} click action"
        );
        let screen = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_BOOK_APPENDIX_HASH)
            .unwrap();
        assert!(handle_book_appendix_script(
            &mut state,
            screen,
            expected_script
        ));
    }
    assert_eq!(state.practice_points, 2);
    assert_eq!(state.jingli, 4);
    assert!(state.auto_read_enabled);
    assert_eq!(state.selected_speed, 1);
    assert_eq!(state.selected_slot, Some(0));

    if let Some(session) = real_client_session() {
        let screen = shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_BOOK_APPENDIX_HASH)
            .unwrap();
        let root_rect = screen.tree.widget(screen.root).unwrap().absolute;
        let mut dl = DrawList::default();
        draw_legacy_book_appendix_overlay(screen, &mut dl, (800, 600), &state, &session);
        let has_opaque_root_cover = dl.items.iter().any(|item| {
            matches!(
                item,
                DrawItem::Quad(q)
                    if q.dst == root_rect && q.key == SpriteKey::SOLID && q.tint[3] > 200
            )
        });
        assert!(
            !has_opaque_root_cover,
            "draw_legacy_book_appendix_overlay must not paint opaque box over root.absolute"
        );
        assert!(
            dl.items.iter().any(|item| matches!(
                item,
                DrawItem::Text(t) if &*t.text == "2/10"
            )),
            "TxtPractice must emit 2/10"
        );
        assert!(dl.stats.texts >= 1);
        assert!(dl.stats.quads >= 1);
    }
}

#[test]
fn real_pak_f5_bg_btn_10_11_resolve_from_real_f5_layout() {
    let Some(archives) = real_ui_archives() else {
        return;
    };
    let Some(session) = real_client_session() else {
        return;
    };
    let mut hashes = vec![
        LEGACY_F5_FRAME_HASH,
        LEGACY_F5_LIVE_SKILL_HASH,
        LEGACY_F5_BOOK_HASH,
        0xedd1_0ced,
    ];
    hashes.extend_from_slice(&jx2_combat::SKILL_BRANCH_HASHES);
    let loader = LayoutLoader::from_archive_hashes(&hashes, &archives).unwrap();

    let mut saw_bg10 = false;
    let mut saw_bg11 = false;
    for &branch_hash in &jx2_combat::SKILL_BRANCH_HASHES {
        if branch_hash == LEGACY_F5_NO_ROUTE_HASH {
            continue;
        }
        let Some(pad) = loader.by_hash(branch_hash) else {
            continue;
        };
        let composed = compose_legacy_f5_layout_with_tabs(
            loader.by_hash(LEGACY_F5_FRAME_HASH).unwrap(),
            pad,
            loader.by_hash(0xedd1_0ced),
            [
                loader.by_hash(LEGACY_F5_LIVE_SKILL_HASH),
                loader.by_hash(LEGACY_F5_BOOK_HASH),
                loader.by_hash(LEGACY_F5_BOOK_HASH),
            ],
        );
        let mut shell = make_shell(vec![composed], (800, 600));
        assert!(shell.open(LEGACY_F5_FRAME_HASH));
        {
            let f5_mut = shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
                .unwrap();
            bind_legacy_f5_widgets(f5_mut, |_| true, None);
        }
        let f5_screen = shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .unwrap();
        if f5_screen.tree.find("BGBtn_10").is_some() {
            if let Some(info) =
                resolve_f5_bg_btn_info(f5_screen, &session.sim.world.skills, "BGBtn_10")
            {
                assert!(!info.owner_skill_ids.is_empty());
                saw_bg10 = true;
            }
        }
        if f5_screen.tree.find("BGBtn_11").is_some() {
            if let Some(info) =
                resolve_f5_bg_btn_info(f5_screen, &session.sim.world.skills, "BGBtn_11")
            {
                assert!(!info.owner_skill_ids.is_empty());
                saw_bg11 = true;
            }
        }
        if saw_bg10 && saw_bg11 {
            break;
        }
    }
    assert!(
        saw_bg10 && saw_bg11,
        "expected real PAK routes to resolve both BGBtn_10 ({saw_bg10}) and BGBtn_11 ({saw_bg11})"
    );
}

#[cfg(test)]
fn is_f5_scroll_target(shell: &DawnUiShell, cursor: PointI) -> bool {
    top_f5_scroll_screen(shell, cursor).is_some_and(|s| s.hash == F5_SKILLS_HASH)
}
