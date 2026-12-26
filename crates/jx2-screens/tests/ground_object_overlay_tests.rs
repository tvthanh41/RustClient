use std::path::Path;
use std::sync::{Arc, OnceLock};

use jx2_app::GameSession;
use jx2_protocol::S2cObjSyncPayload;
use jx2_render::IsometricCamera;
use jx2_screens::world_overlays::{emit_world_overhead_overlays, GROUND_OBJECT_LABEL_DRAW_TAG};
use jx2_ui::{DrawItem, DrawList};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const LOCAL_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);

fn real_vfs() -> Arc<VirtualFileSystem> {
    static CACHED_VFS: OnceLock<Arc<VirtualFileSystem>> = OnceLock::new();
    Arc::clone(CACHED_VFS.get_or_init(|| {
        let client_path = Path::new(REAL_CLIENT_DIR);
        assert!(
            client_path.exists(),
            "real client folder missing: {REAL_CLIENT_DIR}"
        );
        let data_dir = client_path.join("data");
        let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = data_dir.join(pak_name);
            assert!(
                pak_path.exists(),
                "required pak missing: {}",
                pak_path.display()
            );
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
        Arc::new(vfs)
    }))
}

fn ground_object_texts(draw_list: &DrawList) -> Vec<String> {
    draw_list
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Text(cmd) if cmd.widget == GROUND_OBJECT_LABEL_DRAW_TAG => {
                Some(cmd.text.to_string())
            }
            _ => None,
        })
        .collect()
}

#[test]
fn ground_object_overlay_formats_money_param0_prefix() {
    let vfs = real_vfs();
    let mut session =
        GameSession::new(WorldSimulation::new(vfs).expect("WorldSimulation must initialize"));
    session.sim.world.ground_objects.register_data_kind(300, 3);
    session.sim.world.ground_objects.register_data_kind(200, 2);

    session
        .sim
        .world
        .ground_objects
        .apply_add(&S2cObjSyncPayload {
            obj_id: 1,
            data_id: 300,
            map_x: LOCAL_MPS.0,
            map_y: LOCAL_MPS.1,
            dir: 0,
            state: 0,
            param0: 500,
            param1: 0,
            color_or_flag: 0,
            raw_name: b"Luong".to_vec(),
            sound_flag: false,
            have_name: true,
        });
    session
        .sim
        .world
        .ground_objects
        .apply_add(&S2cObjSyncPayload {
            obj_id: 2,
            data_id: 200,
            map_x: LOCAL_MPS.0 + 32,
            map_y: LOCAL_MPS.1,
            dir: 0,
            state: 0,
            param0: 500,
            param1: 0,
            color_or_flag: 0,
            raw_name: b"Huyet Hoan".to_vec(),
            sound_flag: false,
            have_name: true,
        });

    let camera = IsometricCamera::with_focus(LOCAL_MPS.0, LOCAL_MPS.1, 800, 600);

    let mut fallback_draw_list = DrawList::default();
    emit_world_overhead_overlays(
        &mut fallback_draw_list,
        (800, 600),
        &camera,
        &session,
        None,
        None,
    );
    let fallback_texts = ground_object_texts(&fallback_draw_list);
    assert!(
        fallback_texts.iter().any(|t| t == "500Luong"),
        "expected 500Luong in fallback texts: {fallback_texts:?}"
    );
    assert!(
        fallback_texts.iter().any(|t| t == "Huyet Hoan"),
        "expected Huyet Hoan in fallback texts: {fallback_texts:?}"
    );
    assert!(
        !fallback_texts.iter().any(|t| t == "500Huyet Hoan"),
        "item must not receive money param0 prefix: {fallback_texts:?}"
    );

    let render_frame = session.sim.render_snapshot(&camera, 0.0);
    let mut frame_draw_list = DrawList::default();
    emit_world_overhead_overlays(
        &mut frame_draw_list,
        (800, 600),
        &camera,
        &session,
        Some(&render_frame),
        None,
    );
    let frame_texts = ground_object_texts(&frame_draw_list);
    assert!(
        frame_texts.iter().any(|t| t == "500Luong"),
        "expected 500Luong in frame texts: {frame_texts:?}"
    );
    assert!(
        frame_texts.iter().any(|t| t == "Huyet Hoan"),
        "expected Huyet Hoan in frame texts: {frame_texts:?}"
    );
    assert!(
        !frame_texts.iter().any(|t| t == "500Huyet Hoan"),
        "item must not receive money param0 prefix: {frame_texts:?}"
    );
}
