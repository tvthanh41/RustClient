//! Integration tests for `TerrainTextureAtlas` with real client map regions.

use jx2_render::{GraphicsContext, RegionCoord, RenderConfig, TerrainTextureAtlas, TileAtlasKey};
use jx2_vfs::VirtualFileSystem;
use std::path::Path;

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

#[test]
fn test_real_quanzhou_region_tiles_deduplication() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Skipping real client test: {} not found", REAL_CLIENT_DIR);
        return;
    }

    let maps_pak = client_path.join("data").join("maps.pak");
    let pak = jx2_vfs::PakArchive::open(&maps_pak).expect("Must open maps.pak");
    let raw_map_list = pak
        .read_file(r"\maps\map_list.ini")
        .expect("Must read map_list.ini");
    let map_list = jx2_render::MapList::parse(&raw_map_list).expect("Must parse map_list.ini");
    let qz = map_list.get(100).expect("Map 100 Quanzhou");

    let mut vfs = VirtualFileSystem::default();
    vfs.add_package(pak);

    let mut grid =
        jx2_render::ActiveRegionGrid::open_map(&vfs, qz).expect("Must open Quanzhou grid");

    // Center on region (80, 85)
    let focus = jx2_render::WorldMpsCoord::new(80 * 512 + 100, 85 * 1024 + 200, 0);
    grid.update_focus(&vfs, focus)
        .expect("Must update focus to 80, 85");

    let region = grid
        .get_region(RegionCoord::new(80, 85))
        .expect("Region (80, 85) must be loaded");
    eprintln!(
        "Region (80, 85) loaded, is_empty={}, tile_count={}",
        region.is_empty,
        region.ground_tiles.len()
    );
    if !region.ground_tiles.is_empty() {
        eprintln!(
            "First tile spr: {:?}, frame: {}",
            String::from_utf8_lossy(&region.ground_tiles[0].spr_path_bytes),
            region.ground_tiles[0].frame_index
        );
    }

    // Initialize headless graphics context
    let ctx = GraphicsContext::new_headless(800, 600, RenderConfig::default())
        .expect("GraphicsContext::new_headless must succeed");

    let mut atlas = TerrainTextureAtlas::new(2048, 2048, Some(ctx.device()));
    let fallback_rgba = TerrainTextureAtlas::generate_fallback_tile_rgba(64, 64, 0);

    let mut first_alloc = None;

    // Process all 64 tiles from the region
    for tile in &region.ground_tiles {
        let key = TileAtlasKey::from_path_bytes(&tile.spr_path_bytes, tile.frame_index);
        let alloc = atlas
            .upload_tile(Some(ctx.queue()), key, 64, 64, &fallback_rgba)
            .expect("Tile upload must succeed");

        if let Some(first) = first_alloc {
            assert_eq!(
                alloc, first,
                "Deduplication must return the identical allocation for all 64 default tiles"
            );
        } else {
            first_alloc = Some(alloc);
        }
    }

    // Crucial verification: exactly 1 allocation used despite 64 tiles processed!
    assert_eq!(
        atlas.packer().allocation_count(),
        1,
        "64 default tiles must consume exactly 1 allocation slot in the atlas"
    );

    let _ = ctx.device().poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: None,
    });

    let first = first_alloc.unwrap();
    assert_eq!(first.width, 64);
    assert_eq!(first.height, 64);
    assert_eq!(first.x, atlas.packer().padding());
    assert_eq!(first.y, atlas.packer().padding());
}
