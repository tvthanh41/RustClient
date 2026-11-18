//! Integration tests for terrain batching, 2D frustum culling, and time-of-day ambient lighting.

use jx2_render::{
    ActiveRegionGrid, CameraUniform, GraphicsContext, IsometricCamera, MapList, RenderConfig,
    TerrainBatchBuilder, TerrainRenderer, TerrainTextureAtlas, TileAtlasKey, TimeAmbientTable,
    WorldMpsCoord,
};
use jx2_vfs::{PakArchive, VirtualFileSystem};
use std::path::Path;

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

#[test]
fn test_real_quanzhou_9_regions_terrain_batch_and_culling() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Skipping real client test: {} not found", REAL_CLIENT_DIR);
        return;
    }

    let maps_pak = client_path.join("data").join("maps.pak");
    assert!(maps_pak.exists());
    let pak = PakArchive::open(&maps_pak).expect("Must open maps.pak");

    let raw_map_list = pak
        .read_file(r"\maps\map_list.ini")
        .expect("Read map_list.ini");
    let map_list = MapList::parse(&raw_map_list).expect("Parse map_list.ini");
    let qz = map_list.get(100).expect("Map 100 Quanzhou");

    let mut vfs = VirtualFileSystem::default();
    vfs.add_package(pak);

    let mut grid = ActiveRegionGrid::open_map(&vfs, qz).expect("Open Quanzhou grid");

    // Center on Quanzhou region (90, 92)
    let center_mps = WorldMpsCoord::new(90 * 512 + 256, 92 * 1024 + 512, 0);
    grid.update_focus(&vfs, center_mps).expect("Update focus");

    assert_eq!(grid.active_coords().len(), 9, "Must have 9 active regions");

    // Prepare Atlas with fallback tiles for all unique tile keys in the 9 regions
    let ctx = GraphicsContext::new_headless(800, 600, RenderConfig::default())
        .expect("Init headless context");
    let mut atlas = TerrainTextureAtlas::new(2048, 2048, Some(ctx.device()));
    let fallback_rgba = TerrainTextureAtlas::generate_fallback_tile_rgba(64, 64, 0);

    for region in grid.active_regions() {
        for tile in &region.ground_tiles {
            let key = TileAtlasKey::from_path_bytes(&tile.spr_path_bytes, tile.frame_index);
            let _ = atlas.upload_tile(Some(ctx.queue()), key, 64, 64, &fallback_rgba);
        }
    }

    // Camera 800x600 centered on center_mps
    let mut camera_800 = IsometricCamera::new(800, 600);
    camera_800.look_at(center_mps.x, center_mps.y, None);

    let mut builder = TerrainBatchBuilder::new();
    let vertices_800 = builder
        .build_visible_quads(&grid, &camera_800, &atlas)
        .to_vec();
    let quads_800 = vertices_800.len() / 4;

    // Total possible tiles across 9 regions is 9 * 64 = 576.
    // In 800x600 viewport, Frustum Culling should cull more than half of the 576 tiles.
    assert!(
        quads_800 > 0 && quads_800 < 576,
        "Visible quads in 800x600 must be culled (got {quads_800} of 576)"
    );

    // Verify all generated quad vertices intersect 800x600 viewport
    for q in 0..quads_800 {
        let base = q * 4;
        let v0 = vertices_800[base];
        let v2 = vertices_800[base + 2];
        let x0 = v0.pos[0];
        let y0 = v0.pos[1];
        let x1 = v2.pos[0];
        let y1 = v2.pos[1];

        assert!(
            x1 >= 0.0 && x0 <= 800.0 && y1 >= 0.0 && y0 <= 600.0,
            "Quad {q} at ({x0}, {y0}, {x1}, {y1}) must intersect 800x600 viewport"
        );
    }

    // Now test 1024x768 viewport: larger area must include strictly more visible quads!
    let mut camera_1024 = IsometricCamera::new(1024, 768);
    camera_1024.look_at(center_mps.x, center_mps.y, None);

    let vertices_1024 = builder.build_visible_quads(&grid, &camera_1024, &atlas);
    let quads_1024 = vertices_1024.len() / 4;

    assert!(
        quads_1024 > quads_800,
        "1024x768 viewport must contain more visible quads than 800x600 (got {quads_1024} vs {quads_800})"
    );
    assert!(
        quads_1024 <= 576,
        "1024x768 cannot exceed total active tiles 576"
    );

    // Test GPU Render Pipeline with the culled batch
    let mut renderer = TerrainRenderer::new(&ctx, 4096);
    let table = TimeAmbientTable::default();
    let ambient = table.sample_ambient_color(12.0, grid.wor());

    let uniform = CameraUniform {
        viewport_size: [800.0, 600.0],
        _padding: [0.0; 2],
        ambient_rgba: ambient,
    };

    let target_view = ctx.offscreen_view.as_ref().unwrap();
    renderer
        .render_batch(&ctx, target_view, &atlas, uniform, &vertices_800)
        .expect("Render batch of 9-region terrain must succeed on GPU");

    let _ = ctx.device().poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: None,
    });
}
