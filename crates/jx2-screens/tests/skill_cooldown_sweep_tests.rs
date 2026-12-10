use std::path::{Path, PathBuf};
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_app::GameSession;
use jx2_combat::SkillMutexTable;
use jx2_protocol::npc::S2cSyncWorld;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, S2cQuickBarSync, ServerPacket};
use jx2_screens::host::{
    bind_legacy_quickbar_widgets, bind_legacy_skill_bar_widgets, draw_legacy_skill_bar_overlay,
    draw_skill_tree_popup_overlay, prepare_legacy_quickbar_layout,
    prepare_legacy_select_skill_level_layout, prepare_legacy_skill_bar_layout, world_item_layouts,
    ScreenHost, SkillBarSelectorMode, SkillBarSelectorState, LEGACY_F5_FRAME_HASH,
    LEGACY_QUICKBAR_HASH, LEGACY_SELECT_SKILL_LEVEL_HASH, LEGACY_SKILL_BAR_HASH,
};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{parse_layout, DawnUiShell, DrawItem, DrawList, LayoutLoader, RectI};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const VIEWPORT: (u32, u32) = (800, 600);
const SKILL_PRIMARY: u16 = 105;
const SKILL_MUTEX_PARTNER: u16 = 106;

const SYNTHETIC_SKILL_BAR_INI: &[u8] = b"\
[wndMain]\r\n\
._WndType=WndWindow\r\n\
Left=395\r\n\
Top=548\r\n\
Width=86\r\n\
Height=48\r\n\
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
Height=12\r\n\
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

const SYNTHETIC_QUICKBAR_INI: &[u8] = b"\
[Main]\r\n\
._WndType=WndWindow\r\n\
Left=100\r\n\
Top=540\r\n\
Width=380\r\n\
Height=44\r\n\
BoxIntervalX=42\r\n\
\r\n\
[MainBox_0]\r\n\
._WndType=WndImage\r\n\
Left=10\r\n\
Top=4\r\n\
Width=36\r\n\
Height=36\r\n\
\r\n\
[SpecialNum_0]\r\n\
._WndType=WndText\r\n\
Left=15\r\n\
Top=28\r\n\
Width=18\r\n\
Height=12\r\n\
Color=130,202,156\r\n\
HAlign=2\r\n";

const SYNTHETIC_F5_INI: &[u8] = b"\
[Main]\r\n\
._WndType=WndWindow\r\n\
Left=50\r\n\
Top=50\r\n\
Width=320\r\n\
Height=260\r\n\
SkillNum=2\r\n\
\r\n\
[SkillBox_0]\r\n\
._WndType=WndImage\r\n\
Left=20\r\n\
Top=40\r\n\
Width=36\r\n\
Height=36\r\n\
SkillId=105\r\n\
\r\n\
[SkillBox_1]\r\n\
._WndType=WndImage\r\n\
Left=70\r\n\
Top=40\r\n\
Width=36\r\n\
Height=36\r\n\
SkillId=106\r\n";

const SYNTHETIC_LEVEL_PICKER_INI: &[u8] = b"\
[Main]\r\n\
._WndType=WndWindow\r\n\
Left=200\r\n\
Top=120\r\n\
Width=240\r\n\
Height=160\r\n\
\r\n\
[SkillBox_0]\r\n\
._WndType=WndImage\r\n\
Left=8\r\n\
Top=8\r\n\
Width=36\r\n\
Height=36\r\n\
\r\n\
[SkillBox_1]\r\n\
._WndType=WndImage\r\n\
Left=48\r\n\
Top=8\r\n\
Width=36\r\n\
Height=36\r\n";

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher.encode_s2c(packet).expect("encode server packet");
    assert!(host
        .world_session_mut()
        .expect("world session")
        .feed_network_frame(&bytes));
}

fn quickbar_skill_sync(col: u32, param: u32, skill_id: u16) -> S2cQuickBarSync {
    let packed = (col & 0x07) | ((4 & 0x07) << 5) | ((param & 0x3f) << 8);
    S2cQuickBarSync::new(packed, u32::from(skill_id))
}

fn legacy_data_dir() -> PathBuf {
    std::env::var_os("JX2_TEST_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data"))
}

fn world_vfs_from_data_dir(data_dir: &Path) -> Arc<VirtualFileSystem> {
    let client_root = data_dir.parent().unwrap_or(data_dir);
    let mut vfs = VirtualFileSystem::new(client_root, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak", "ui.pak", "settings.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        if pak_path.is_file() {
            let archive = PakArchive::open(&pak_path).expect("open pak");
            vfs.add_package(archive);
        }
    }
    Arc::new(vfs)
}

fn setup_host_with_all_skill_screens() -> ScreenHost {
    let data_dir = legacy_data_dir();
    assert!(
        data_dir.is_dir(),
        "missing test data dir: {}",
        data_dir.display()
    );
    let vfs = world_vfs_from_data_dir(&data_dir);

    let mut skill_bar_doc = parse_layout(SYNTHETIC_SKILL_BAR_INI, LEGACY_SKILL_BAR_HASH);
    prepare_legacy_skill_bar_layout(&mut skill_bar_doc);

    let qb_doc =
        prepare_legacy_quickbar_layout(&parse_layout(SYNTHETIC_QUICKBAR_INI, LEGACY_QUICKBAR_HASH));
    let f5_doc = parse_layout(SYNTHETIC_F5_INI, LEGACY_F5_FRAME_HASH);
    let picker_doc = prepare_legacy_select_skill_level_layout(&parse_layout(
        SYNTHETIC_LEVEL_PICKER_INI,
        LEGACY_SELECT_SKILL_LEVEL_HASH,
    ));

    let mut docs = world_item_layouts();
    docs.push(skill_bar_doc);
    docs.push(qb_doc);
    docs.push(f5_doc);
    docs.push(picker_doc);

    let mut loader = LayoutLoader::from_docs(docs);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(
        loader,
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open_full(LEGACY_SKILL_BAR_HASH, false, false));
    if let Some(sb) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_SKILL_BAR_HASH)
    {
        bind_legacy_skill_bar_widgets(sb);
    }
    assert!(shell.open(LEGACY_QUICKBAR_HASH));
    if let Some(qb) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
    {
        bind_legacy_quickbar_widgets(qb, |_| true);
    }

    let mut sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new");
    sim.world.skill_mutex = SkillMutexTable::parse_ini(
        format!("[SkillCDShare]\nSkillSet0={SKILL_PRIMARY},{SKILL_MUTEX_PARTNER}\n").as_bytes(),
    );
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");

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
            player_id: 0x1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 50,
            camp: 0,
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
            life: 1000,
            field_27: 0,
            mana: 500,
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
            name: "SweepTester".to_string(),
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

    let session = host.world_session_mut().expect("world session");
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(SKILL_PRIMARY, 4);
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(SKILL_MUTEX_PARTNER, 2);
    session.left_skill = Some((SKILL_PRIMARY, 4));
    session.right_skill = Some((SKILL_MUTEX_PARTNER, 2));

    feed_s2c(
        &mut host,
        &ServerPacket::QuickBarSync(quickbar_skill_sync(0, 4, SKILL_PRIMARY)),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::QuickBarSync(quickbar_skill_sync(1, 2, SKILL_MUTEX_PARTNER)),
    );

    host
}

fn assert_sweep_ordered_between_icon_and_text(list: &DrawList, expected_dst: RectI, label: &str) {
    let sweep_idx = list
        .items
        .iter()
        .position(|item| matches!(item, DrawItem::CooldownSweep(s) if s.dst == expected_dst))
        .unwrap_or_else(|| panic!("{label}: expected CooldownSweep at {expected_dst:?}"));

    let DrawItem::CooldownSweep(sweep) = &list.items[sweep_idx] else {
        unreachable!();
    };
    assert!(
        (0.0..1.0).contains(&sweep.progress),
        "{label}: expected 0.0 <= progress < 1.0, got {}",
        sweep.progress
    );
    assert_eq!(sweep.tint, [0, 0, 0, 128], "{label}: legacy tint mismatch");
    assert!(!sweep.scissor.is_empty(), "{label}: empty scissor");

    let has_prior_icon_quad = list.items[..sweep_idx]
        .iter()
        .any(|item| matches!(item, DrawItem::Quad(q) if q.dst == expected_dst));
    assert!(
        has_prior_icon_quad,
        "{label}: CooldownSweep must follow the skill icon quad at {expected_dst:?}"
    );

    let has_later_text = list.items[sweep_idx + 1..].iter().any(|item| {
        matches!(item, DrawItem::Text(t) if t.rect.intersect(&expected_dst) != RectI::default())
    });
    assert!(
        has_later_text,
        "{label}: level/hotkey text must follow CooldownSweep at {expected_dst:?}"
    );
}

#[test]
fn cooldown_sweep_renders_across_all_five_surfaces_with_mutex_and_expires() {
    let mut host = setup_host_with_all_skill_screens();
    let metrics = FixedMetrics { per_char: 7 };

    // Open F5 (KUiFightSkill).
    let f5_res = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::F5,
            is_repeat: false,
        },
        10,
        &metrics,
    );
    assert_eq!(f5_res.opened, Some(LEGACY_F5_FRAME_HASH));

    // Click SkillBox_0 on F5 to open KUiSelectSkillLevel (0xbf2403f6).
    let f5_box0_rect = {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("F5 open");
        f5.tree
            .widget(f5.tree.find("SkillBox_0").expect("SkillBox_0"))
            .expect("SkillBox_0 widget")
            .absolute
    };
    let click_pt = (
        f5_box0_rect.center().x as f32,
        f5_box0_rect.center().y as f32,
    );
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: click_pt,
        },
        12,
        &metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: click_pt,
        },
        14,
        &metrics,
    );

    // Record active cooldown on SKILL_PRIMARY (halfway elapsed: progress == 0.5).
    // Mutex partner SKILL_MUTEX_PARTNER shares the same 0.5 progress.
    {
        let session = host.world_session_mut().expect("world session");
        let start_tick = session.sim.world.current_tick;
        session
            .sim
            .world
            .cooldowns
            .record_cooldown(SKILL_PRIMARY, start_tick, 0, 10, 0, 0);
        session.sim.world.current_tick = start_tick + 5;
        assert_eq!(session.skill_cooldown_progress(SKILL_PRIMARY), 0.5);
        assert_eq!(session.skill_cooldown_progress(SKILL_MUTEX_PARTNER), 0.5);
    }

    // Surfaces 1..4 via ScreenHost::draw_list (KUiSkillBar, KUiQuickBar, KUiFightSkill, KUiSelectSkillLevel).
    let list = host.draw_list(20, &metrics);

    // No legacy [0, 0, 0, 160] rectangular cooldown quads should remain.
    assert!(
        !list
            .items
            .iter()
            .any(|item| matches!(item, DrawItem::Quad(q) if q.tint == [0, 0, 0, 160])),
        "legacy [0, 0, 0, 160] rectangular cooldown quads must not be emitted"
    );

    // 1. KUiSkillBar (ImediaLeftSkill & ImediaRightSkill, including mutex partner on right slot).
    let (left_rect, right_rect) = {
        let sb = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_SKILL_BAR_HASH)
            .expect("KUiSkillBar open");
        let l = sb
            .tree
            .widget(sb.tree.find("ImediaLeftSkill").unwrap())
            .unwrap()
            .absolute;
        let r = sb
            .tree
            .widget(sb.tree.find("ImediaRightSkill").unwrap())
            .unwrap()
            .absolute;
        (l, r)
    };
    assert_sweep_ordered_between_icon_and_text(&list, left_rect, "KUiSkillBar left");
    assert_sweep_ordered_between_icon_and_text(&list, right_rect, "KUiSkillBar right (mutex)");

    // 2. KUiQuickBar (MainBox_0 & MainBox_1, per-slot clipped scissor).
    let qb_box0_rect = {
        let qb = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
            .expect("KUiQuickBar open");
        qb.tree
            .widget(qb.tree.find("MainBox_0").unwrap())
            .unwrap()
            .absolute
    };
    let qb_box1_rect = RectI::new(
        qb_box0_rect.x + 42,
        qb_box0_rect.y,
        qb_box0_rect.width,
        qb_box0_rect.height,
    );
    assert_sweep_ordered_between_icon_and_text(&list, qb_box0_rect, "KUiQuickBar slot 0");
    assert_sweep_ordered_between_icon_and_text(&list, qb_box1_rect, "KUiQuickBar slot 1 (mutex)");
    let qb_sweep = list
        .cooldown_sweeps()
        .find(|s| s.dst == qb_box0_rect)
        .expect("KUiQuickBar slot 0 sweep");
    assert_eq!(
        qb_sweep.scissor, qb_box0_rect,
        "KUiQuickBar must use per-slot clipped scissor instead of full viewport"
    );

    // 3. KUiFightSkill (F5 Tab 0 SkillBox_0 & SkillBox_1).
    let f5_box1_rect = {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("F5 open");
        f5.tree
            .widget(f5.tree.find("SkillBox_1").unwrap())
            .unwrap()
            .absolute
    };
    assert_sweep_ordered_between_icon_and_text(&list, f5_box0_rect, "KUiFightSkill SkillBox_0");
    assert_sweep_ordered_between_icon_and_text(
        &list,
        f5_box1_rect,
        "KUiFightSkill SkillBox_1 (mutex)",
    );

    // 4. KUiSelectSkillLevel (0xbf2403f6 SkillBox_0).
    let picker_box0_rect = {
        let picker = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH)
            .expect("KUiSelectSkillLevel open");
        picker
            .tree
            .widget(picker.tree.find("SkillBox_0").unwrap())
            .unwrap()
            .absolute
    };
    assert_sweep_ordered_between_icon_and_text(
        &list,
        picker_box0_rect,
        "KUiSelectSkillLevel SkillBox_0",
    );

    // 5. KUiSkillTree (0x49ed0636) via draw_skill_tree_popup_overlay:
    //    sweep must appear after icon quad and before selection border + level text.
    host.world_session_mut().expect("world session").right_skill = Some((SKILL_PRIMARY, 4));
    let selector = SkillBarSelectorState {
        left_btn_pos: (740, 400),
        right_btn_pos: (740, 400),
        btn_size: (40, 40),
        active: Some(SkillBarSelectorMode::Right),
    };
    let session = host.world_session().expect("world session");
    let (_, cells) = selector
        .layout_cells(session, (VIEWPORT.0 as i32, VIEWPORT.1 as i32))
        .expect("KUiSkillTree layout_cells");
    let partner_cell = cells
        .iter()
        .find(|c| c.skill_id == SKILL_PRIMARY)
        .expect("primary skill cell in KUiSkillTree");
    let mut tree_dl = DrawList::default();
    draw_skill_tree_popup_overlay(
        &selector,
        session,
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        &mut tree_dl,
    );
    assert_sweep_ordered_between_icon_and_text(&tree_dl, partner_cell.rect, "KUiSkillTree cell");
    let sweep_idx = tree_dl
        .items
        .iter()
        .position(|i| matches!(i, DrawItem::CooldownSweep(s) if s.dst == partner_cell.rect))
        .expect("KUiSkillTree sweep");
    let has_later_selection_border = tree_dl.items[sweep_idx + 1..]
        .iter()
        .any(|i| matches!(i, DrawItem::Quad(q) if q.tint == [255, 224, 112, 255]));
    assert!(
        has_later_selection_border,
        "KUiSkillTree selection border must be drawn after CooldownSweep"
    );

    // Once cooldown expires (progress >= 1.0), all 5 surfaces stop emitting CooldownSweep.
    {
        let session = host.world_session_mut().expect("world session");
        session.sim.world.current_tick += 5;
        assert_eq!(session.skill_cooldown_progress(SKILL_PRIMARY), 1.0);
        assert_eq!(session.skill_cooldown_progress(SKILL_MUTEX_PARTNER), 1.0);
    }
    let expired_list = host.draw_list(30, &metrics);
    assert_eq!(
        expired_list.cooldown_sweeps().count(),
        0,
        "CooldownSweep must disappear when progress >= 1.0 across host surfaces"
    );
    let mut expired_tree_dl = DrawList::default();
    draw_skill_tree_popup_overlay(
        &selector,
        host.world_session().expect("world session"),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        &mut expired_tree_dl,
    );
    assert_eq!(
        expired_tree_dl.cooldown_sweeps().count(),
        0,
        "CooldownSweep must disappear when progress >= 1.0 on KUiSkillTree"
    );

    // Also verify draw_legacy_skill_bar_overlay directly emits 0 sweeps when expired.
    let sb = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_SKILL_BAR_HASH)
        .unwrap();
    let mut direct_sb_dl = DrawList::default();
    draw_legacy_skill_bar_overlay(sb, host.world_session().unwrap(), &mut direct_sb_dl);
    assert_eq!(direct_sb_dl.cooldown_sweeps().count(), 0);
}
