use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use jx2_render::{
    ActiveRegionGrid, GraphicsContext, GroundObjectRef, GroundTileRef, IsometricCamera,
    RegionCoord, RegionData, RenderConfig, TerrainDecodeWorker, TerrainTextureAtlas, TileAtlasKey,
    WorFile, WorldMpsCoord, SPR_MAGIC,
};
use jx2_screens::{TerrainStreamingMode, WorldGpuRenderer, WorldRenderInputs};
use jx2_vfs::{
    hash_bytes, FindFileMode, PakArchive, VirtualFileSystem, FLAG_TYPE_NONE, MAGIC_PACK,
    PAK_HEADER_SIZE,
};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn base_client_vfs() -> Arc<VirtualFileSystem> {
    static VFS: OnceLock<Arc<VirtualFileSystem>> = OnceLock::new();
    Arc::clone(VFS.get_or_init(|| {
        let client_path = std::env::var_os("JX2_CLIENT_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| Path::new(REAL_CLIENT_DIR).to_path_buf());
        assert!(
            client_path.exists(),
            "real client folder missing: {}",
            client_path.display()
        );
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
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

const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 0.04,
    g: 0.07,
    b: 0.10,
    a: 1.0,
};

fn build_synthetic_spr(width: u16, height: u16, rgb: [u8; 3]) -> Vec<u8> {
    assert!(width <= 255);
    let mut out = Vec::new();
    out.extend_from_slice(&SPR_MAGIC);
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&256u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 12]);

    let mut palette = vec![0u8; 256 * 3];
    palette[3] = rgb[0];
    palette[4] = rgb[1];
    palette[5] = rgb[2];
    out.extend_from_slice(&palette);

    let mut rle = Vec::with_capacity((height as usize) * (2 + width as usize));
    for _ in 0..height {
        rle.push(width as u8);
        rle.push(255u8);
        rle.resize(rle.len() + width as usize, 1u8);
    }

    let frame_len = (8 + rle.len()) as u32;
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&frame_len.to_le_bytes());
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

    let mut data_section = Vec::new();
    let mut index_entries = Vec::with_capacity(sorted.len());
    for (hash, bytes) in sorted {
        let offset = (PAK_HEADER_SIZE + data_section.len()) as u32;
        let len = bytes.len() as u32;
        data_section.extend_from_slice(bytes);
        index_entries.push((hash, offset, len));
    }

    let index_offset = (PAK_HEADER_SIZE + data_section.len()) as u32;
    let mut pak = Vec::with_capacity(index_offset as usize + index_entries.len() * 16);
    pak.extend_from_slice(&MAGIC_PACK.to_le_bytes());
    pak.extend_from_slice(&(index_entries.len() as u32).to_le_bytes());
    pak.extend_from_slice(&index_offset.to_le_bytes());
    pak.extend_from_slice(&(PAK_HEADER_SIZE as u32).to_le_bytes());
    pak.extend_from_slice(&0u32.to_le_bytes());
    pak.extend_from_slice(&[0u8; 12]);
    pak.extend_from_slice(&data_section);
    for (hash, offset, len) in index_entries {
        pak.extend_from_slice(&hash.to_le_bytes());
        pak.extend_from_slice(&offset.to_le_bytes());
        pak.extend_from_slice(&len.to_le_bytes());
        pak.extend_from_slice(&(len | FLAG_TYPE_NONE).to_le_bytes());
    }
    PakArchive::from_bytes(pak).expect("synthetic PAK must parse")
}

fn make_synthetic_wor() -> WorFile {
    WorFile {
        rect_left: 0,
        rect_top: 0,
        rect_right: 4,
        rect_bottom: 4,
        is_indoor: false,
        ambient_color: [255, 255, 255, 255],
        wind_speed: [0.0, 0.0, 0.0],
    }
}

fn make_region_with_tiles(coord: RegionCoord, paths: &[&[u8]]) -> RegionData {
    let mut region = RegionData::empty(coord);
    region.is_empty = false;
    region.ground_tiles = paths
        .iter()
        .enumerate()
        .map(|(idx, path)| {
            GroundTileRef::new(
                ((idx % 8) * 2) as u16,
                ((idx / 8) * 2) as u16,
                0,
                path.to_vec(),
            )
        })
        .collect();
    region
}

fn make_grid(map_id: u32, paths: &[&[u8]], vfs: &VirtualFileSystem) -> ActiveRegionGrid {
    let coord = RegionCoord::new(1, 1);
    let mut grid = ActiveRegionGrid::with_wor(map_id, b"test".to_vec(), make_synthetic_wor());
    grid.insert_region_for_testing(make_region_with_tiles(coord, paths));
    grid.update_focus(
        vfs,
        WorldMpsCoord::new(coord.rx * 512 + 256, coord.ry * 1024 + 512, 0),
    )
    .expect("focus synthetic region");
    grid
}

fn make_vfs(entries: &[(&[u8], Vec<u8>)]) -> Arc<VirtualFileSystem> {
    let mut vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    vfs.add_package(build_memory_pak(entries));
    Arc::new(vfs)
}

fn create_offscreen_target(
    ctx: &GraphicsContext,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = ctx.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("terrain_async_stream_offscreen_target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ctx.texture_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

#[test]
fn duplicate_in_flight_keys_are_queued_once() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("GraphicsContext::new_headless must succeed");
    let tile_a: &[u8] = b"\\maps\\async\\dup_a.spr";
    let tile_b: &[u8] = b"\\maps\\async\\dup_b.spr";
    let spr = build_synthetic_spr(64, 64, [40, 180, 90]);
    let vfs = make_vfs(&[(tile_a, spr.clone()), (tile_b, spr)]);

    let grid = make_grid(10, &[tile_a, tile_a, tile_a, tile_b, tile_a, tile_b], &vfs);
    let mut atlas = TerrainTextureAtlas::new(512, 512, Some(ctx.device()));
    let mut worker = TerrainDecodeWorker::new();

    worker.enqueue_missing_tiles(&grid, &vfs, &atlas);
    assert_eq!(
        worker.in_flight_count(),
        2,
        "6 tile references across 2 distinct keys must queue only 2 in-flight entries"
    );

    worker.enqueue_missing_tiles(&grid, &vfs, &atlas);
    assert_eq!(
        worker.in_flight_count(),
        2,
        "re-enqueuing while keys are still in flight must not queue duplicates"
    );

    let summary = worker.flush_pending(&mut atlas, ctx.queue());
    assert_eq!(summary.uploaded, 2);
    assert!(!summary.atlas_cleared);
    assert_eq!(worker.in_flight_count(), 0);
    assert_eq!(atlas.packer().allocation_count(), 2);
}

#[test]
fn zero_budget_uploads_at_most_one_tile_per_drain_and_finishes_across_frames() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("GraphicsContext::new_headless must succeed");
    let paths: [&[u8]; 4] = [
        b"\\maps\\async\\z0.spr",
        b"\\maps\\async\\z1.spr",
        b"\\maps\\async\\z2.spr",
        b"\\maps\\async\\z3.spr",
    ];
    let spr = build_synthetic_spr(64, 64, [90, 140, 220]);
    let vfs = make_vfs(&[
        (paths[0], spr.clone()),
        (paths[1], spr.clone()),
        (paths[2], spr.clone()),
        (paths[3], spr),
    ]);
    let grid = make_grid(11, &paths, &vfs);

    // Direct worker budget check: Duration::ZERO must upload <= 1 tile per drain call.
    let mut atlas = TerrainTextureAtlas::new(512, 512, Some(ctx.device()));
    let mut worker = TerrainDecodeWorker::new();
    worker.enqueue_missing_tiles(&grid, &vfs, &atlas);

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut non_empty_drains = 0usize;
    while atlas.packer().allocation_count() < 4 && Instant::now() < deadline {
        let summary = worker.drain_decoded_with_budget(&mut atlas, ctx.queue(), Duration::ZERO);
        assert!(
            summary.uploaded <= 1,
            "Duration::ZERO budget must upload at most 1 tile per drain, got {}",
            summary.uploaded
        );
        if summary.uploaded == 1 {
            non_empty_drains += 1;
        } else {
            std::thread::yield_now();
        }
    }
    assert_eq!(atlas.packer().allocation_count(), 4);
    assert_eq!(non_empty_drains, 4);
    assert_eq!(worker.in_flight_count(), 0);

    // Seam check via WorldGpuRenderer::render_world with unchanged map_generation across frames.
    let mut renderer = WorldGpuRenderer::new(&ctx, (128, 128)).with_terrain_streaming_mode(
        TerrainStreamingMode::Async {
            upload_budget: Duration::ZERO,
        },
    );
    let (_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(512 + 256, 1024 + 512, None);
    let sim = WorldSimulation::new(base_client_vfs()).expect("WorldSimulation must initialize");
    let inputs = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: Some(&grid),
        render_frame: None,
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };

    let frame_deadline = Instant::now() + Duration::from_secs(5);
    let mut prev_allocs = 0usize;
    while renderer.terrain_atlas_allocations() < 4 && Instant::now() < frame_deadline {
        renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 0);
        let allocs = renderer.terrain_atlas_allocations();
        let delta = allocs - prev_allocs;
        assert!(
            delta <= 1,
            "WorldGpuRenderer Async Duration::ZERO must upload <= 1 tile per frame, delta={delta}"
        );
        prev_allocs = allocs;
        if delta == 0 {
            std::thread::yield_now();
        }
    }
    assert_eq!(
        renderer.terrain_atlas_allocations(),
        4,
        "subsequent frames with unchanged map_generation must drain remaining tiles"
    );
}

#[test]
fn reset_generation_discards_stale_map_decodes() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("GraphicsContext::new_headless must succeed");
    let map1_paths: [&[u8]; 4] = [
        b"\\maps\\async\\m1_0.spr",
        b"\\maps\\async\\m1_1.spr",
        b"\\maps\\async\\m1_2.spr",
        b"\\maps\\async\\m1_3.spr",
    ];
    let map2_path: &[u8] = b"\\maps\\async\\m2_0.spr";
    let spr = build_synthetic_spr(64, 64, [200, 80, 60]);
    let vfs = make_vfs(&[
        (map1_paths[0], spr.clone()),
        (map1_paths[1], spr.clone()),
        (map1_paths[2], spr.clone()),
        (map1_paths[3], spr.clone()),
        (map2_path, spr),
    ]);

    let grid_m1 = make_grid(101, &map1_paths, &vfs);
    let grid_m2 = make_grid(102, &[map2_path], &vfs);

    let mut atlas = TerrainTextureAtlas::new(512, 512, Some(ctx.device()));
    let mut worker = TerrainDecodeWorker::new();

    worker.enqueue_missing_tiles(&grid_m1, &vfs, &atlas);
    assert_eq!(worker.in_flight_count(), 4);

    // Map switch before draining map 1 tiles.
    worker.reset_generation();
    assert_eq!(worker.in_flight_count(), 0);
    assert_eq!(worker.map_generation(), 1);

    // Enqueue map 2 and flush; stale map 1 decodes must be discarded.
    worker.enqueue_missing_tiles(&grid_m2, &vfs, &atlas);
    let summary = worker.flush_pending(&mut atlas, ctx.queue());
    assert_eq!(summary.uploaded, 1);
    assert!(!summary.atlas_cleared);
    assert_eq!(atlas.packer().allocation_count(), 1);
    assert!(atlas
        .packer()
        .contains(&TileAtlasKey::from_path_bytes(map2_path, 0)));
    for stale in map1_paths {
        assert!(
            !atlas
                .packer()
                .contains(&TileAtlasKey::from_path_bytes(stale, 0)),
            "stale map 1 tile must be discarded after reset_generation"
        );
    }

    // Seam check via WorldGpuRenderer map switch.
    let mut renderer = WorldGpuRenderer::new(&ctx, (128, 128)).with_terrain_streaming_mode(
        TerrainStreamingMode::Async {
            upload_budget: Duration::ZERO,
        },
    );
    let (_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(512 + 256, 1024 + 512, None);
    let sim = WorldSimulation::new(base_client_vfs()).expect("WorldSimulation must initialize");

    let inputs_m1 = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: Some(&grid_m1),
        render_frame: None,
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_m1, 0);

    let inputs_m2 = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: Some(&grid_m2),
        render_frame: None,
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_m2, 16);
    renderer.flush_pending_terrain_uploads_for_test(ctx.queue());
    assert_eq!(
        renderer.terrain_atlas_allocations(),
        1,
        "map switch in WorldGpuRenderer must discard stale map 1 tiles and leave only map 2"
    );
}

#[test]
fn flush_pending_terrain_uploads_for_test_drains_all_queued_tiles() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("GraphicsContext::new_headless must succeed");
    let paths: [&[u8]; 5] = [
        b"\\maps\\async\\f0.spr",
        b"\\maps\\async\\f1.spr",
        b"\\maps\\async\\f2.spr",
        b"\\maps\\async\\f3.spr",
        b"\\maps\\async\\f4.spr",
    ];
    let spr = build_synthetic_spr(64, 64, [60, 210, 140]);
    let vfs = make_vfs(&[
        (paths[0], spr.clone()),
        (paths[1], spr.clone()),
        (paths[2], spr.clone()),
        (paths[3], spr.clone()),
        (paths[4], spr),
    ]);

    let missing_obj_path = b"\\maps\\async\\missing_obj.spr".to_vec();
    let mut grid = make_grid(200, &paths, &vfs);
    let mut region = grid
        .get_region(RegionCoord::new(1, 1))
        .expect("region must exist")
        .clone();
    region.ground_objects.push(GroundObjectRef {
        world_mps_x: 512 + 128,
        world_mps_y: 1024 + 128,
        spr_path_bytes: missing_obj_path.clone(),
        width: 32,
        height: 32,
        frame_index: 0,
        style: 0,
        sort_order: 0,
        atlas_key: TileAtlasKey::from_path_bytes(&missing_obj_path, 0),
    });
    grid.insert_region_for_testing(region);
    grid.update_focus(&vfs, WorldMpsCoord::new(512 + 256, 1024 + 512, 0))
        .expect("re-focus synthetic region");

    let mut renderer = WorldGpuRenderer::new(&ctx, (128, 128)).with_terrain_streaming_mode(
        TerrainStreamingMode::Async {
            upload_budget: Duration::ZERO,
        },
    );
    let (_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(512 + 256, 1024 + 512, None);
    let sim = WorldSimulation::new(base_client_vfs()).expect("WorldSimulation must initialize");
    let inputs = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: Some(&grid),
        render_frame: None,
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };

    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 0);
    renderer.flush_pending_terrain_uploads_for_test(ctx.queue());
    assert_eq!(
        renderer.terrain_atlas_allocations(),
        5,
        "flush_pending_terrain_uploads_for_test must drain all 5 valid tiles (and negative-cache the missing object)"
    );
}

#[test]
fn sync_mode_remains_default_and_uploads_all_tiles_in_one_frame() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("GraphicsContext::new_headless must succeed");
    let paths: [&[u8]; 4] = [
        b"\\maps\\async\\s0.spr",
        b"\\maps\\async\\s1.spr",
        b"\\maps\\async\\s2.spr",
        b"\\maps\\async\\s3.spr",
    ];
    let spr = build_synthetic_spr(64, 64, [150, 150, 40]);
    let vfs = make_vfs(&[
        (paths[0], spr.clone()),
        (paths[1], spr.clone()),
        (paths[2], spr.clone()),
        (paths[3], spr),
    ]);
    let grid = make_grid(300, &paths, &vfs);

    let mut renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    let (_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(512 + 256, 1024 + 512, None);
    let sim = WorldSimulation::new(base_client_vfs()).expect("WorldSimulation must initialize");
    let inputs = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: Some(&grid),
        render_frame: None,
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };

    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 0);
    assert_eq!(
        renderer.terrain_atlas_allocations(),
        4,
        "WorldGpuRenderer::new must default to Sync and upload all 4 tiles immediately"
    );
}

#[test]
fn async_atlas_full_reenqueues_evicted_tiles_even_when_post_allocs_gte_prev_allocs() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("GraphicsContext::new_headless must succeed");
    let s1: &[u8] = b"\\maps\\async\\ovf_s1.spr";
    let s2: &[u8] = b"\\maps\\async\\ovf_s2.spr";
    let n1: &[u8] = b"\\maps\\async\\ovf_n1.spr";
    let n2: &[u8] = b"\\maps\\async\\ovf_n2.spr";
    let n3: &[u8] = b"\\maps\\async\\ovf_n3.spr";
    let spr_48 = build_synthetic_spr(48, 48, [40, 180, 90]);
    let spr_80x70 = build_synthetic_spr(80, 70, [180, 90, 40]);
    let vfs = make_vfs(&[
        (s1, spr_48.clone()),
        (s2, spr_80x70),
        (n1, spr_48.clone()),
        (n2, spr_48.clone()),
        (n3, spr_48),
    ]);

    // Gen 1 holds S1 (48x48 on Shelf 1) + S2 (80x70 on Shelf 2) = 2 allocs in a 128x128 atlas.
    // Shelf 2 has cursor_x=84, leaving no room for another 48x48 tile.
    // Gen 2 requests S1 + N1 + N2 + N3 (all 48x48; capacity is 4).
    // The 1st of {N1,N2,N3} fits on Shelf 1 next to S1 (3 allocs), the 2nd triggers AtlasFull + clear (1 alloc),
    // and the 3rd uploads immediately (2 allocs >= prev_allocs 2), evicting S1 and the 1st N-tile.
    let grid_gen1 = make_grid(400, &[s1, s2], &vfs);
    let grid_gen2 = make_grid(400, &[s1, n1, n2, n3], &vfs);

    // 1. Direct TerrainDecodeWorker check verifying explicit atlas_cleared flag when post_allocs >= prev_allocs.
    let mut atlas = TerrainTextureAtlas::new(128, 128, Some(ctx.device()));
    let mut worker = TerrainDecodeWorker::new();
    worker.enqueue_missing_tiles(&grid_gen1, &vfs, &atlas);
    let gen1_summary = worker.flush_pending(&mut atlas, ctx.queue());
    assert_eq!(gen1_summary.uploaded, 2);
    assert!(!gen1_summary.atlas_cleared);
    assert_eq!(atlas.packer().allocation_count(), 2);

    worker.reset_atlas_clear_guard(&atlas);
    worker.enqueue_missing_tiles(&grid_gen2, &vfs, &atlas);
    let gen2_first = worker.flush_pending(&mut atlas, ctx.queue());
    assert!(
        gen2_first.atlas_cleared,
        "AtlasFull must report atlas_cleared=true even when post_allocs ({}) >= prev_allocs (2)",
        atlas.packer().allocation_count()
    );
    assert_eq!(
        atlas.packer().allocation_count(),
        2,
        "2 tiles must remain in atlas after clearing mid-batch, matching prev_allocs"
    );

    worker.enqueue_missing_tiles(&grid_gen2, &vfs, &atlas);
    let gen2_recovery = worker.flush_pending(&mut atlas, ctx.queue());
    assert!(!gen2_recovery.atlas_cleared);
    assert_eq!(gen2_recovery.uploaded, 2);
    assert_eq!(atlas.packer().allocation_count(), 4);
    for key_path in [s1, n1, n2, n3] {
        assert!(atlas
            .packer()
            .contains(&TileAtlasKey::from_path_bytes(key_path, 0)));
    }

    // 2. WorldGpuRenderer seam check: generous budget drains N1..N3 in one frame (post_allocs >= prev_allocs)
    //    and must still re-enqueue evicted active tiles so all 4 tiles end up in the atlas.
    let mut renderer = WorldGpuRenderer::new(&ctx, (128, 128))
        .with_terrain_atlas_size_for_test(&ctx, 128)
        .with_terrain_streaming_mode(TerrainStreamingMode::Async {
            upload_budget: Duration::from_millis(50),
        });
    let (_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(512 + 256, 1024 + 512, None);
    let sim = WorldSimulation::new(base_client_vfs()).expect("WorldSimulation must initialize");

    let inputs_gen1 = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: Some(&grid_gen1),
        render_frame: None,
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_gen1, 0);
    renderer.flush_pending_terrain_uploads_for_test(ctx.queue());
    assert_eq!(renderer.terrain_atlas_allocations(), 2);

    let inputs_gen2 = WorldRenderInputs {
        map_generation: 2,
        camera: &camera,
        region_grid: Some(&grid_gen2),
        render_frame: None,
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    while (renderer.terrain_atlas_allocations() < 4
        || renderer.terrain_in_flight_count_for_test() > 0)
        && Instant::now() < deadline
    {
        renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_gen2, 16);
        std::thread::yield_now();
    }
    assert_eq!(
        renderer.terrain_atlas_allocations(),
        4,
        "WorldGpuRenderer must re-enqueue evicted active tiles after AtlasFull clear"
    );
    assert_eq!(renderer.terrain_in_flight_count_for_test(), 0);
}

#[test]
fn async_atlas_full_does_not_thrash_when_active_tiles_exceed_capacity() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("GraphicsContext::new_headless must succeed");
    let stale: &[u8] = b"\\maps\\async\\cap_stale.spr";
    let active_paths: [&[u8]; 5] = [
        b"\\maps\\async\\cap_0.spr",
        b"\\maps\\async\\cap_1.spr",
        b"\\maps\\async\\cap_2.spr",
        b"\\maps\\async\\cap_3.spr",
        b"\\maps\\async\\cap_4.spr",
    ];
    let spr_48 = build_synthetic_spr(48, 48, [120, 70, 210]);
    let vfs = make_vfs(&[
        (stale, spr_48.clone()),
        (active_paths[0], spr_48.clone()),
        (active_paths[1], spr_48.clone()),
        (active_paths[2], spr_48.clone()),
        (active_paths[3], spr_48.clone()),
        (active_paths[4], spr_48),
    ]);

    let grid_stale = make_grid(401, &[stale], &vfs);
    // 5 distinct 48x48 tiles exceed the 128x128 atlas capacity (max 4).
    let grid_overflow = make_grid(401, &active_paths, &vfs);

    // 1. Direct worker check: clears at most once, then skips remaining overflow without re-clearing.
    let mut atlas = TerrainTextureAtlas::new(128, 128, Some(ctx.device()));
    let mut worker = TerrainDecodeWorker::new();
    worker.enqueue_missing_tiles(&grid_stale, &vfs, &atlas);
    assert_eq!(worker.flush_pending(&mut atlas, ctx.queue()).uploaded, 1);

    worker.reset_atlas_clear_guard(&atlas);
    worker.enqueue_missing_tiles(&grid_overflow, &vfs, &atlas);
    let first_overflow = worker.flush_pending(&mut atlas, ctx.queue());
    assert!(first_overflow.atlas_cleared);
    assert!(
        atlas.packer().allocation_count() < 4,
        "after clearing mid-batch, only the tiles drained at/after clear remain ({})",
        atlas.packer().allocation_count()
    );
    assert_eq!(worker.in_flight_count(), 0);

    // Simulates re-enqueue after clear: evicted active tiles fill the remaining capacity (up to 4)
    // and the 5th overflow tile must fail without clearing the atlas again.
    worker.enqueue_missing_tiles(&grid_overflow, &vfs, &atlas);
    let re_enqueued = worker.in_flight_count();
    assert!(re_enqueued >= 1);
    let second_overflow = worker.flush_pending(&mut atlas, ctx.queue());
    assert!(
        !second_overflow.atlas_cleared,
        "clear-once guard must prevent repeated atlas.clear() thrashing"
    );
    assert_eq!(atlas.packer().allocation_count(), 4);
    assert_eq!(worker.in_flight_count(), 0);

    // 2. WorldGpuRenderer seam check: rendering many frames settles at capacity 4 with 0 in-flight.
    let mut renderer = WorldGpuRenderer::new(&ctx, (128, 128))
        .with_terrain_atlas_size_for_test(&ctx, 128)
        .with_terrain_streaming_mode(TerrainStreamingMode::Async {
            upload_budget: Duration::from_millis(50),
        });
    let (_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(512 + 256, 1024 + 512, None);
    let sim = WorldSimulation::new(base_client_vfs()).expect("WorldSimulation must initialize");

    let inputs_stale = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: Some(&grid_stale),
        render_frame: None,
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_stale, 0);
    renderer.flush_pending_terrain_uploads_for_test(ctx.queue());
    assert_eq!(renderer.terrain_atlas_allocations(), 1);

    let inputs_overflow = WorldRenderInputs {
        map_generation: 2,
        camera: &camera,
        region_grid: Some(&grid_overflow),
        render_frame: None,
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut settled_frames = 0usize;
    while Instant::now() < deadline && settled_frames < 10 {
        renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_overflow, 16);
        if renderer.terrain_atlas_allocations() == 4
            && renderer.terrain_in_flight_count_for_test() == 0
        {
            settled_frames += 1;
        } else {
            settled_frames = 0;
        }
        std::thread::yield_now();
    }
    assert_eq!(
        settled_frames, 10,
        "oversized active set must settle at capacity 4 with 0 in-flight instead of thrashing"
    );
}

#[test]
fn worker_drop_exits_promptly_with_queued_work() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("GraphicsContext::new_headless must succeed");
    let spr = build_synthetic_spr(64, 64, [30, 120, 200]);
    let mut path_storage = Vec::new();
    for i in 0..64 {
        path_storage.push(format!("\\maps\\async\\drop_{i}.spr").into_bytes());
    }
    let entries: Vec<(&[u8], Vec<u8>)> = path_storage
        .iter()
        .map(|p| (p.as_slice(), spr.clone()))
        .collect();
    let vfs = make_vfs(&entries);
    let paths: Vec<&[u8]> = path_storage.iter().map(|p| p.as_slice()).collect();
    let grid = make_grid(500, &paths, &vfs);
    let atlas = TerrainTextureAtlas::new(512, 512, Some(ctx.device()));

    let mut worker = TerrainDecodeWorker::new();
    worker.enqueue_missing_tiles(&grid, &vfs, &atlas);
    worker.reset_generation();

    let drop_start = Instant::now();
    drop(worker);
    assert!(
        drop_start.elapsed() < Duration::from_secs(2),
        "TerrainDecodeWorker::drop must exit promptly without draining stale queued requests"
    );
}
