use std::path::{Path, PathBuf};
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::GameSession;
use jx2_item::ItemKey;
use jx2_screens::host::{
    prepare_ib_preview_doc, world_item_layouts, ScreenHost, LEGACY_IB_PREVIEW_HASH,
};
use jx2_screens::role_preview::{
    RolePreviewTarget, DEFAULT_PREVIEW_TURN_STEP_RAD, DEFAULT_PREVIEW_YAW_RAD,
};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard, TextMetrics};
use jx2_ui::{
    load_layout_from_pak, parse_layout, DawnUiShell, DrawItem, LayoutLoader, PointI, RectI,
    DYNAMIC_VIEW_TEXTURE_ID_BASE, IB_PREVIEW_TEXTURE_ID,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const SYNTHETIC_DYNAMIC_HASH: u32 = 0x5046_0003;

fn legacy_data_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data");
    dir.join("ui.pak").exists().then_some(dir)
}

fn build_world_vfs(data_dir: &Path) -> Arc<VirtualFileSystem> {
    let client_root = data_dir.parent().unwrap_or(data_dir);
    let mut vfs = VirtualFileSystem::new(client_root, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            if let Ok(archive) = PakArchive::open(&pak_path) {
                vfs.add_package(archive);
            }
        }
    }
    Arc::new(vfs)
}

fn click_logical(
    host: &mut ScreenHost,
    x: f32,
    y: f32,
    now_ms: &mut u32,
    metrics: &dyn TextMetrics,
) {
    let logical = (x, y);
    let physical = (f64::from(x), f64::from(y));
    *now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseMove { physical, logical },
        *now_ms,
        metrics,
    );
    *now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical,
        },
        *now_ms,
        metrics,
    );
    *now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical,
        },
        *now_ms,
        metrics,
    );
}

#[test]
fn ib_preview_turn_and_try_on() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let ui_pak = PakArchive::open(data_dir.join("ui.pak")).expect("open ui.pak");
    let archive_doc =
        load_layout_from_pak(&ui_pak, LEGACY_IB_PREVIEW_HASH).expect("load 0xe497f5d8 from ui.pak");
    let preview_doc = prepare_ib_preview_doc(&archive_doc);

    let mut docs = vec![preview_doc];
    docs.extend(world_item_layouts());
    let loader = LayoutLoader::from_docs(docs);
    let mut shell = DawnUiShell::new(loader, (800, 600), Box::new(MemoryClipboard::default()));
    assert!(shell.open(LEGACY_IB_PREVIEW_HASH));
    shell.set_screen_position(LEGACY_IB_PREVIEW_HASH, PointI::new(49, 66));

    let vfs = build_world_vfs(&data_dir);
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new((800, 600), shell);
    host.set_world_vfs(Arc::clone(&vfs));
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");

    assert!(host.ib_shop_try_on_item(Some(ItemKey {
        genre: 0,
        detail: 109,
        particular: 42,
    })));
    host.tick(100);

    let (state, _, size) = host.ib_preview_inputs().expect("ib_preview_inputs Some");
    assert_eq!(size, (160, 320));
    assert_eq!(state.yaw_rad, DEFAULT_PREVIEW_YAW_RAD);
    assert!(!state.action_selected);
    match state.target.as_ref().expect("ib preview target") {
        RolePreviewTarget::RoleSelect {
            coat_body_res_id,
            show_coat,
            ..
        } => {
            assert_eq!(*coat_body_res_id, 42);
            assert!(*show_coat);
        }
        other => panic!("expected RoleSelect target, got {other:?}"),
    }

    let metrics = FixedMetrics { per_char: 7 };
    let draw_list = host.draw_list(100, &metrics);
    assert!(
        draw_list.items.iter().any(|item| matches!(
            item,
            DrawItem::ExternalQuad {
                texture,
                dst: RectI {
                    x: 84,
                    y: 96,
                    width: 160,
                    height: 320,
                },
                ..
            } if *texture == IB_PREVIEW_TEXTURE_ID
        )),
        "expected IB_PREVIEW_TEXTURE_ID ExternalQuad at (84,96,160,320)"
    );

    let mut now_ms = 200u32;
    click_logical(&mut host, 132.0, 427.0, &mut now_ms, &metrics);
    assert_eq!(host.ib_shop_preview_yaw_step(), Some(-1));
    let (state_left, _, _) = host.ib_preview_inputs().expect("after BtnTurnLeft");
    assert!((state_left.yaw_rad - DEFAULT_PREVIEW_TURN_STEP_RAD).abs() < 1e-6);

    click_logical(&mut host, 192.0, 427.0, &mut now_ms, &metrics);
    click_logical(&mut host, 192.0, 427.0, &mut now_ms, &metrics);
    assert_eq!(host.ib_shop_preview_yaw_step(), Some(1));
    let (state_right, _, _) = host.ib_preview_inputs().expect("after BtnTurnRight x2");
    let expected_yaw =
        (DEFAULT_PREVIEW_YAW_RAD - DEFAULT_PREVIEW_TURN_STEP_RAD).rem_euclid(std::f32::consts::TAU);
    assert!((state_right.yaw_rad - expected_yaw).abs() < 1e-6);

    click_logical(&mut host, 164.0, 256.0, &mut now_ms, &metrics);
    assert_eq!(host.ib_shop_preview_action_selected(), Some(true));
    assert!(
        host.ib_preview_inputs()
            .expect("after BtnVirtual")
            .0
            .action_selected
    );

    click_logical(&mut host, 265.0, 80.0, &mut now_ms, &metrics);
    assert!(host.ib_preview_inputs().is_none());
}

#[test]
fn wnd_model_dice_and_wnd_effect_bind_external_quads() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };

    let layout = b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=400\nHeight=300\n\
[StaticMesh]\n._WndType=WndModel\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=120\nMeshFile=\\model\\test.mesh\nMtlFile=\\model\\test.mtl\nAniFile=\\model\\ani\nDefaultAni=idle\n\
[DiceView]\n._WndType=WndModel_Dice\n._Parent=Main\nLeft=120\nTop=10\nWidth=80\nHeight=80\nMeshFile=\\model\\dice.mesh\nMtlFile=\\model\\dice.mtl\nAniFile=\\model\\dice_ani\nRollAni_0=roll_0\nRollAni_1=roll_1\n\
[FxView]\n._WndType=WndEffect\n._Parent=Main\nLeft=220\nTop=10\nWidth=90\nHeight=90\nAniPath=\\image\\effect\\sfx\\test.3e\nAniSpeed=1.5\n";

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![parse_layout(layout, SYNTHETIC_DYNAMIC_HASH)]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(SYNTHETIC_DYNAMIC_HASH));
    shell.set_screen_position(SYNTHETIC_DYNAMIC_HASH, PointI::new(0, 0));

    let vfs = build_world_vfs(&data_dir);
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new((800, 600), shell);
    host.set_world_vfs(Arc::clone(&vfs));
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");
    host.tick(100);

    let (entries, _) = host
        .active_model_and_effect_views()
        .expect("active_model_and_effect_views Some");
    assert_eq!(entries.len(), 3);
    assert_eq!(
        entries[0].texture_id,
        jx2_ui::ExternalTextureId(DYNAMIC_VIEW_TEXTURE_ID_BASE)
    );
    assert_eq!(
        entries[1].texture_id,
        jx2_ui::ExternalTextureId(DYNAMIC_VIEW_TEXTURE_ID_BASE + 1)
    );
    assert_eq!(
        entries[2].texture_id,
        jx2_ui::ExternalTextureId(DYNAMIC_VIEW_TEXTURE_ID_BASE + 2)
    );

    assert_eq!(
        entries[0].state.target.as_ref(),
        Some(&RolePreviewTarget::StaticModel {
            mesh_path: r"\model\test.mesh".to_string(),
            mtl_path: r"\model\test.mtl".to_string(),
            ani_path: Some(r"\model\ani".to_string()),
            clip_name: Some("idle".to_string()),
        })
    );
    assert_eq!(
        entries[1].state.target.as_ref(),
        Some(&RolePreviewTarget::StaticModel {
            mesh_path: r"\model\dice.mesh".to_string(),
            mtl_path: r"\model\dice.mtl".to_string(),
            ani_path: Some(r"\model\dice_ani".to_string()),
            clip_name: Some("roll_0".to_string()),
        })
    );
    assert_eq!(
        entries[2].state.target.as_ref(),
        Some(&RolePreviewTarget::EffectPreview {
            ani_path: r"\image\effect\sfx\test.3e".to_string(),
            ani_speed_milli: 1500,
        })
    );

    let metrics = FixedMetrics { per_char: 7 };
    let draw_list = host.draw_list(100, &metrics);
    for entry in entries {
        assert!(
            draw_list.items.iter().any(|item| matches!(
                item,
                DrawItem::ExternalQuad { texture, dst, .. }
                    if *texture == entry.texture_id
                        && dst.width as u32 == entry.size.0
                        && dst.height as u32 == entry.size.1
            )),
            "missing ExternalQuad for {:?}",
            entry.texture_id
        );
    }
}
