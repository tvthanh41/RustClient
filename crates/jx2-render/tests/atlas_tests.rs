//! Integration tests for `TerrainTextureAtlas` with real client map regions.

use jx2_render::{
    sync_region_textures_to_atlas, ActiveRegionGrid, CameraController, CameraMode, GraphicsContext,
    GroundTileRef, IsometricCamera, RegionCoord, RegionData, RenderConfig, RenderError,
    TerrainBatchBuilder, TerrainTextureAtlas, TileAtlasKey, TimeAmbientTable, WorFile,
    WorldMapScene, WorldMpsCoord,
};
use jx2_vfs::{hash_bytes, PakArchive, VirtualFileSystem, MAGIC_PACK, PAK_HEADER_SIZE};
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

fn build_synthetic_spr(width: u16, height: u16) -> Vec<u8> {
    assert!(width <= 255);
    let mut out = Vec::new();
    out.extend_from_slice(&jx2_render::SPR_MAGIC);
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // cx
    out.extend_from_slice(&0u16.to_le_bytes()); // cy
    out.extend_from_slice(&1u16.to_le_bytes()); // frame_count
    out.extend_from_slice(&256u16.to_le_bytes()); // color_count
    out.extend_from_slice(&1u16.to_le_bytes()); // directions
    out.extend_from_slice(&1u16.to_le_bytes()); // interval
    out.extend_from_slice(&[0u8; 12]); // reserved

    for idx in 0..256u16 {
        let v = (idx & 0xFF) as u8;
        out.extend_from_slice(&[v, v.wrapping_add(40), v.wrapping_add(80)]);
    }

    let mut rle = Vec::with_capacity((height as usize) * (2 + width as usize));
    for _ in 0..height {
        rle.push(width as u8);
        rle.push(255u8);
        rle.resize(rle.len() + width as usize, 1u8);
    }

    let frame_len = (8 + rle.len()) as u32;
    out.extend_from_slice(&0u32.to_le_bytes()); // frame 0 offset
    out.extend_from_slice(&frame_len.to_le_bytes()); // frame 0 length

    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&0i16.to_le_bytes());
    out.extend_from_slice(&0i16.to_le_bytes());
    out.extend_from_slice(&rle);
    out
}

fn build_memory_pak(entries: &[(&[u8], Vec<u8>)]) -> PakArchive {
    let mut sorted: Vec<(u32, &[u8])> = entries
        .iter()
        .map(|(path, data)| (hash_bytes(path), data.as_slice()))
        .collect();
    sorted.sort_by_key(|(hash, _)| *hash);

    let mut buf = vec![0u8; PAK_HEADER_SIZE];
    let mut index_records = Vec::with_capacity(sorted.len());
    for (hash, data) in &sorted {
        let offset = buf.len() as u32;
        let size = data.len() as u32;
        buf.extend_from_slice(data);
        index_records.push((*hash, offset, size));
    }

    let index_offset = buf.len() as u32;
    for (hash, offset, size) in index_records {
        buf.extend_from_slice(&hash.to_le_bytes());
        buf.extend_from_slice(&offset.to_le_bytes());
        buf.extend_from_slice(&size.to_le_bytes());
        buf.extend_from_slice(&size.to_le_bytes());
    }

    buf[0..4].copy_from_slice(&MAGIC_PACK.to_le_bytes());
    buf[4..8].copy_from_slice(&(sorted.len() as u32).to_le_bytes());
    buf[8..12].copy_from_slice(&index_offset.to_le_bytes());
    buf[12..16].copy_from_slice(&(PAK_HEADER_SIZE as u32).to_le_bytes());
    buf[16..20].copy_from_slice(&0u32.to_le_bytes());

    PakArchive::from_bytes(buf).expect("Synthetic PAK must parse")
}

fn make_region_with_tiles(coord: RegionCoord, paths: &[&[u8]]) -> RegionData {
    let mut region = RegionData::empty(coord);
    region.is_empty = false;
    region.ground_tiles = paths
        .iter()
        .enumerate()
        .map(|(idx, path)| GroundTileRef {
            tile_x: ((idx % 8) * 2) as u16,
            tile_y: ((idx / 8) * 2) as u16,
            frame_index: 0,
            spr_path_bytes: path.to_vec(),
        })
        .collect();
    region
}

fn make_synthetic_wor() -> WorFile {
    WorFile {
        rect_left: 0,
        rect_top: 0,
        rect_right: 10,
        rect_bottom: 10,
        is_indoor: false,
        ambient_color: [255, 255, 255, 255],
        wind_speed: [0.0, 0.0, 0.0],
    }
}

fn region_center_mps(coord: RegionCoord) -> WorldMpsCoord {
    WorldMpsCoord::new(coord.rx * 512 + 256, coord.ry * 1024 + 512, 0)
}

#[test]
fn test_atlas_full_evicts_stale_region_and_reuploads_active_tiles() {
    let ctx = GraphicsContext::new_headless(256, 256, RenderConfig::default())
        .expect("GraphicsContext::new_headless must succeed");

    // 128x128 atlas with 2px padding fits at most 4 tiles of 48x48 (2x2 shelves).
    let spr_48 = build_synthetic_spr(48, 48);
    let tile_a1: &[u8] = b"\\maps\\test\\tile_a1.spr";
    let tile_a2: &[u8] = b"\\maps\\test\\tile_a2.spr";
    let tile_a3: &[u8] = b"\\maps\\test\\tile_a3.spr";
    let tile_shared: &[u8] = b"\\maps\\test\\tile_shared.spr";
    let tile_b1: &[u8] = b"\\maps\\test\\tile_b1.spr";
    let tile_b2: &[u8] = b"\\maps\\test\\tile_b2.spr";

    let pak = build_memory_pak(&[
        (tile_a1, spr_48.clone()),
        (tile_a2, spr_48.clone()),
        (tile_a3, spr_48.clone()),
        (tile_shared, spr_48.clone()),
        (tile_b1, spr_48.clone()),
        (tile_b2, spr_48),
    ]);
    let mut vfs = VirtualFileSystem::default();
    vfs.add_package(pak);

    let key_a1 = TileAtlasKey::from_path_bytes(tile_a1, 0);
    let key_a2 = TileAtlasKey::from_path_bytes(tile_a2, 0);
    let key_a3 = TileAtlasKey::from_path_bytes(tile_a3, 0);
    let key_shared = TileAtlasKey::from_path_bytes(tile_shared, 0);
    let key_b1 = TileAtlasKey::from_path_bytes(tile_b1, 0);
    let key_b2 = TileAtlasKey::from_path_bytes(tile_b2, 0);

    let region_a = RegionCoord::new(1, 1);
    let region_b = RegionCoord::new(8, 8);

    // 1) Direct public function: sync_region_textures_to_atlas
    let mut grid = ActiveRegionGrid::with_wor(1, b"test".to_vec(), make_synthetic_wor());
    grid.insert_region_for_testing(make_region_with_tiles(
        region_a,
        &[tile_a1, tile_a2, tile_a3, tile_shared],
    ));
    grid.insert_region_for_testing(make_region_with_tiles(
        region_b,
        &[tile_shared, tile_b1, tile_b2],
    ));

    let mut atlas = TerrainTextureAtlas::new(128, 128, Some(ctx.device()));
    grid.update_focus(&vfs, region_center_mps(region_a))
        .expect("Focus Region A");
    let uploaded_a = sync_region_textures_to_atlas(&grid, &vfs, &mut atlas, ctx.queue());
    assert_eq!(uploaded_a, 4);
    assert_eq!(atlas.packer().allocation_count(), 4);

    // Move focus to Region B: shared tile is already cached, new tiles overflow 128x128.
    grid.update_focus(&vfs, region_center_mps(region_b))
        .expect("Focus Region B");
    let uploaded_b = sync_region_textures_to_atlas(&grid, &vfs, &mut atlas, ctx.queue());
    assert_eq!(uploaded_b, 3, "Must clear and re-upload all 3 active tiles");

    assert!(!atlas.packer().contains(&key_a1));
    assert!(!atlas.packer().contains(&key_a2));
    assert!(!atlas.packer().contains(&key_a3));
    assert!(atlas.packer().contains(&key_shared));
    assert!(atlas.packer().contains(&key_b1));
    assert!(atlas.packer().contains(&key_b2));
    assert_eq!(atlas.packer().allocation_count(), 3);

    // 2) Production caller: WorldMapScene::sync_active_region_textures
    let mut scene_grid = ActiveRegionGrid::with_wor(1, b"test".to_vec(), make_synthetic_wor());
    scene_grid.insert_region_for_testing(make_region_with_tiles(
        region_a,
        &[tile_a1, tile_a2, tile_a3, tile_shared],
    ));
    scene_grid.insert_region_for_testing(make_region_with_tiles(
        region_b,
        &[tile_shared, tile_b1, tile_b2],
    ));
    scene_grid
        .update_focus(&vfs, region_center_mps(region_a))
        .expect("Focus Region A");

    let mut scene = WorldMapScene {
        grid: scene_grid,
        camera: IsometricCamera::new(256, 256),
        camera_controller: CameraController::new(CameraMode::FollowTarget {
            target_mps: region_center_mps(region_a),
        }),
        time_ambient: TimeAmbientTable::default(),
        hour_of_day: 12.0,
        atlas: TerrainTextureAtlas::new(128, 128, Some(ctx.device())),
        batch_builder: TerrainBatchBuilder::new(),
        renderer: None,
    };

    assert_eq!(
        scene
            .sync_active_region_textures(&vfs, Some(ctx.queue()))
            .expect("Region A upload must succeed"),
        4
    );

    scene
        .grid
        .update_focus(&vfs, region_center_mps(region_b))
        .expect("Focus Region B");
    assert_eq!(
        scene
            .sync_active_region_textures(&vfs, Some(ctx.queue()))
            .expect("Region B recovery upload must succeed"),
        3
    );

    assert!(!scene.atlas.packer().contains(&key_a1));
    assert!(!scene.atlas.packer().contains(&key_a2));
    assert!(!scene.atlas.packer().contains(&key_a3));
    assert!(scene.atlas.packer().contains(&key_shared));
    assert!(scene.atlas.packer().contains(&key_b1));
    assert!(scene.atlas.packer().contains(&key_b2));
    assert_eq!(scene.atlas.packer().allocation_count(), 3);
}

#[test]
fn test_atlas_full_single_region_overflow_returns_err_without_looping() {
    let ctx = GraphicsContext::new_headless(256, 256, RenderConfig::default())
        .expect("GraphicsContext::new_headless must succeed");

    // 5 distinct 48x48 tiles cannot fit in a 128x128 atlas (capacity is 4).
    let spr_48 = build_synthetic_spr(48, 48);
    let tile_a: &[u8] = b"\\maps\\test\\stale_a.spr";
    let tile_c1: &[u8] = b"\\maps\\test\\ovf_c1.spr";
    let tile_c2: &[u8] = b"\\maps\\test\\ovf_c2.spr";
    let tile_c3: &[u8] = b"\\maps\\test\\ovf_c3.spr";
    let tile_c4: &[u8] = b"\\maps\\test\\ovf_c4.spr";
    let tile_c5: &[u8] = b"\\maps\\test\\ovf_c5.spr";

    let pak = build_memory_pak(&[
        (tile_a, spr_48.clone()),
        (tile_c1, spr_48.clone()),
        (tile_c2, spr_48.clone()),
        (tile_c3, spr_48.clone()),
        (tile_c4, spr_48.clone()),
        (tile_c5, spr_48),
    ]);
    let mut vfs = VirtualFileSystem::default();
    vfs.add_package(pak);

    let region_a = RegionCoord::new(1, 1);
    let region_overflow = RegionCoord::new(5, 5);

    let mut grid = ActiveRegionGrid::with_wor(1, b"test".to_vec(), make_synthetic_wor());
    grid.insert_region_for_testing(make_region_with_tiles(region_a, &[tile_a]));
    grid.insert_region_for_testing(make_region_with_tiles(
        region_overflow,
        &[tile_c1, tile_c2, tile_c3, tile_c4, tile_c5],
    ));

    // Case 1: Empty atlas overflow terminates immediately without retrying.
    grid.update_focus(&vfs, region_center_mps(region_overflow))
        .expect("Focus overflow region");
    let mut scene = WorldMapScene {
        grid,
        camera: IsometricCamera::new(256, 256),
        camera_controller: CameraController::new(CameraMode::FollowTarget {
            target_mps: region_center_mps(region_overflow),
        }),
        time_ambient: TimeAmbientTable::default(),
        hour_of_day: 12.0,
        atlas: TerrainTextureAtlas::new(128, 128, Some(ctx.device())),
        batch_builder: TerrainBatchBuilder::new(),
        renderer: None,
    };

    let err_empty = scene
        .sync_active_region_textures(&vfs, Some(ctx.queue()))
        .expect_err("Single-region overflow on empty atlas must return AtlasFull");
    assert!(matches!(
        err_empty,
        RenderError::AtlasFull {
            requested_w: 48,
            requested_h: 48,
        }
    ));

    // Case 2: Non-empty atlas clears once, retries once, then returns AtlasFull cleanly.
    scene.atlas.clear();
    scene
        .grid
        .update_focus(&vfs, region_center_mps(region_a))
        .expect("Focus Region A");
    assert_eq!(
        scene
            .sync_active_region_textures(&vfs, Some(ctx.queue()))
            .expect("Region A upload"),
        1
    );

    scene
        .grid
        .update_focus(&vfs, region_center_mps(region_overflow))
        .expect("Focus overflow region");
    let err_after_clear = scene
        .sync_active_region_textures(&vfs, Some(ctx.queue()))
        .expect_err("Single-region overflow after clear must return AtlasFull");
    assert!(matches!(
        err_after_clear,
        RenderError::AtlasFull {
            requested_w: 48,
            requested_h: 48,
        }
    ));

    // Case 3: Public usize wrapper returns 0 cleanly without panicking or looping.
    let mut direct_atlas = TerrainTextureAtlas::new(128, 128, Some(ctx.device()));
    assert_eq!(
        sync_region_textures_to_atlas(&scene.grid, &vfs, &mut direct_atlas, ctx.queue()),
        0
    );
}
