//! Comprehensive End-to-End Integration Test for `jx2-render`
//!
//! Validates the complete pipeline:
//! 1. Open Quanzhou map 100 from real client `maps.pak` and `config.ini`.
//! 2. Coordinate unprojection & raycasting picking (`ScreenCoord -> WorldMpsCoord -> MapCellCoord -> ObstacleKind`).
//! 3. Camera movement across regions streaming 3x3 active grid.
//! 4. Quad batch generation with 2D Frustum Culling.
//! 5. Offscreen GPU render pass via `GraphicsContext::new_headless`.

use std::path::Path;
use jx2_render::{
    GraphicsContext, MapList, RenderConfig, TimeAmbientTable,
    WorldMapScene, WorldMpsCoord, RegionCoord, ObstacleKind,
};
use jx2_vfs::{PakArchive, VirtualFileSystem};

const CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

#[test]
fn test_end_to_end_quanzhou_world_map_scene_lifecycle() {
    let client_path = Path::new(CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Skipping end-to-end test: Client folder not found at {}", CLIENT_DIR);
        return;
    }

    // 1. Mount maps.pak and load config.ini
    let maps_pak_path = client_path.join("data").join("maps.pak");
    assert!(maps_pak_path.exists(), "maps.pak must exist");
    let pak = PakArchive::open(&maps_pak_path).expect("Open maps.pak");

    let raw_map_list = pak.read_file(r"\maps\map_list.ini").expect("Read map_list.ini");
    let map_list = MapList::parse(&raw_map_list).expect("Parse map_list.ini");
    let qz_entry = map_list.get(100).expect("Map 100 Quanzhou");

    let config_ini_path = client_path.join("config.ini");
    let time_table = if config_ini_path.exists() {
        let ini_bytes = std::fs::read(&config_ini_path).expect("Read config.ini");
        Some(TimeAmbientTable::from_ini_bytes(&ini_bytes))
    } else {
        None
    };

    let mut vfs = VirtualFileSystem::default();
    vfs.add_package(pak);

    // 2. Initialize Headless GraphicsContext
    let render_config = RenderConfig::default();
    let ctx = GraphicsContext::new_headless(800, 600, render_config)
        .expect("Headless GraphicsContext initialization");

    // 3. Open WorldMapScene facade
    let mut scene = WorldMapScene::open_map(
        &vfs,
        qz_entry,
        800,
        600,
        Some(&ctx),
        time_table,
    )
    .expect("Open WorldMapScene");

    assert_eq!(scene.grid.map_id(), 100);
    assert_eq!(scene.grid.active_coords().len(), 9);

    // 4. Test Coordinate Picking: Center camera on focus (90, 92)
    let focus = WorldMpsCoord::new(90 * 512 + 256, 92 * 1024 + 512, 0);
    scene.camera.look_at(focus.x, focus.y, Some(5500)); // zoom = 5500 -> zoom_scale = 1.0

    // Project focus onto screen: screen_x = 400.0, screen_y = 300.0 + 80 * 0.5 = 340.0
    let projected_screen = scene.camera.world_to_screen(focus);
    assert_eq!(projected_screen.x, 400.0);
    assert_eq!(projected_screen.y, 340.0);

    // Unproject clicked point back via pick_screen_point
    let pick = scene.pick_screen_point(projected_screen);
    assert_eq!(pick.screen, projected_screen);
    assert_eq!(pick.world_mps.x, focus.x);
    assert_eq!(pick.world_mps.y, focus.y);
    assert_eq!(pick.map_cell.region, RegionCoord::new(90, 92));
    assert_eq!(pick.map_cell.cell_x, 8);  // 256 / 32 = 8
    assert_eq!(pick.map_cell.cell_y, 16); // 512 / 32 = 16

    // Verify obstacle query from real Region (90, 92) data
    let expected_obs = scene.grid.get_obstacle_at_mps(focus);
    assert_eq!(pick.obstacle, expected_obs);
    assert_eq!(pick.is_walkable, expected_obs == ObstacleKind::None);

    // 5. Test Camera Movement & Dynamic Grid Streaming across Regions
    let target_95_96 = WorldMpsCoord::new(95 * 512 + 256, 96 * 1024 + 512, 0);
    scene.camera_controller.set_follow_target(target_95_96);

    let quad_count = scene
        .step_and_prepare_batches(&vfs, 0.016)
        .expect("Step and prepare batches");

    assert_eq!(scene.grid.center_region(), Some(RegionCoord::new(95, 96)));
    assert_eq!(scene.grid.active_coords().len(), 9);
    assert!(
        !scene.grid.active_coords().contains(&RegionCoord::new(90, 92)),
        "Old center region (90, 92) must not be in active 3x3 window around (95, 96)"
    );
    assert!(
        quad_count > 0 && quad_count <= 576,
        "Visible quad count must be positive and bounded by 576 (got {quad_count})"
    );

    // 6. Test Full GPU Render Pass
    let target_view = ctx.offscreen_view.as_ref().unwrap();
    ctx.clear_frame(wgpu::Color::BLACK).expect("Clear frame");

    scene
        .render(&ctx, target_view)
        .expect("WorldMapScene render pass must succeed on GPU");
}
