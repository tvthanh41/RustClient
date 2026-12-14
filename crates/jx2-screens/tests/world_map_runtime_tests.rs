use std::io;
use std::sync::{Arc, Mutex};

use jx2_nav::{BarrierResult, ObstacleGrid};
use jx2_render::coords::{IsometricCamera, RegionCoord, WorldMpsCoord};
use jx2_render::map_data::ObstacleKind;
use jx2_screens::WorldMapRuntime;
use jx2_vfs::{
    hash_bytes, FindFileMode, PakArchive, VirtualFileSystem, MAGIC_PACK, PAK_HEADER_SIZE,
};
use jx2_world::{NpcTemplateTable, WorldState};

fn build_synthetic_pak(entries: &[(&[u8], Vec<u8>)]) -> PakArchive {
    let mut records: Vec<(u32, Vec<u8>)> = entries
        .iter()
        .map(|(path, data)| (hash_bytes(path), data.clone()))
        .collect();
    records.sort_by_key(|(hash, _)| *hash);

    let data_offset = PAK_HEADER_SIZE as u32;
    let mut blob = vec![0u8; PAK_HEADER_SIZE];
    let mut index_entries: Vec<(u32, u32, u32)> = Vec::with_capacity(records.len());

    for (hash, data) in &records {
        let offset = blob.len() as u32;
        blob.extend_from_slice(data);
        index_entries.push((*hash, offset, data.len() as u32));
    }

    let index_offset = blob.len() as u32;
    for (hash, offset, size) in &index_entries {
        blob.extend_from_slice(&hash.to_le_bytes());
        blob.extend_from_slice(&offset.to_le_bytes());
        blob.extend_from_slice(&size.to_le_bytes());
        blob.extend_from_slice(&size.to_le_bytes());
    }

    blob[0..4].copy_from_slice(&MAGIC_PACK.to_le_bytes());
    blob[4..8].copy_from_slice(&(records.len() as u32).to_le_bytes());
    blob[8..12].copy_from_slice(&index_offset.to_le_bytes());
    blob[12..16].copy_from_slice(&data_offset.to_le_bytes());

    PakArchive::from_bytes(blob).expect("valid synthetic PAK")
}

fn build_region_c_bytes(blocked_cells: &[(usize, usize, i32)]) -> Vec<u8> {
    let mut section0 = vec![0u8; 16 * 32 * 4];
    for &(cx, cy, raw) in blocked_cells {
        let idx = (cx * 32 + cy) * 4;
        section0[idx..idx + 4].copy_from_slice(&raw.to_le_bytes());
    }

    let mut out = Vec::with_capacity(4 + 8 + section0.len());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(section0.len() as u32).to_le_bytes());
    out.extend_from_slice(&section0);
    out
}

fn synthetic_vfs() -> VirtualFileSystem {
    let map_list_ini =
        b"[List]\r\n100=test_small\r\n100_name=Small\r\n200=test_large\r\n200_name=Large\r\n"
            .to_vec();
    let small_wor = b"[MAIN]\r\nrect=0,0,2,2\r\nIsInDoor=0\r\n".to_vec();
    let large_wor = b"[MAIN]\r\nrect=10,10,20,20\r\nIsInDoor=0\r\n".to_vec();

    let region_0_0 = build_region_c_bytes(&[(2, 3, 1)]);
    let region_2_0 = build_region_c_bytes(&[(1, 1, 1), (4, 6, 3)]);

    let pak = build_synthetic_pak(&[
        (br"\maps\map_list.ini", map_list_ini),
        (br"\maps\test_small.wor", small_wor),
        (br"\maps\test_large.wor", large_wor),
        (br"\maps\test_small\v_000\000_Region_C.dat", region_0_0),
        (br"\maps\test_small\v_000\002_Region_C.dat", region_2_0),
    ]);

    let mut vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    vfs.add_package(pak);
    vfs
}

fn empty_world() -> WorldState {
    WorldState::new(NpcTemplateTable::empty())
}

#[test]
fn load_map_populates_obstacle_grid_and_is_idempotent() {
    let vfs = synthetic_vfs();
    let mut world = empty_world();
    let mut runtime = WorldMapRuntime::new();

    let center = WorldMpsCoord::new_2d(128, 256);
    assert!(runtime.load_map_if_changed(Some(&vfs), 100, center, &mut world));
    assert_eq!(runtime.active_map_id(), Some(100));
    assert_eq!(runtime.map_generation(), 1);
    assert_eq!(
        runtime
            .region_grid()
            .expect("grid loaded")
            .streaming_radius(),
        1
    );

    let grid = world.obstacle_grid.as_ref().expect("obstacle grid set");
    assert_eq!(
        grid.get_cell_barrier(RegionCoord::new(0, 0), 2, 3),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );
    assert_eq!(
        grid.get_cell_barrier(RegionCoord::new(0, 0), 4, 5),
        BarrierResult::Clear
    );

    assert!(!runtime.load_map_if_changed(Some(&vfs), 100, center, &mut world));
    assert_eq!(runtime.map_generation(), 1);
}

#[test]
fn crossing_region_updates_obstacle_grid_and_generation() {
    let vfs = synthetic_vfs();
    let mut world = empty_world();
    let mut runtime = WorldMapRuntime::new();

    let start_mps = WorldMpsCoord::new_2d(64, 64);
    assert!(runtime.load_map_if_changed(Some(&vfs), 100, start_mps, &mut world));
    let initial_gen = runtime.map_generation();

    assert!(!world
        .obstacle_grid
        .as_ref()
        .expect("grid")
        .has_region(RegionCoord::new(2, 0)));

    assert!(!runtime.update_focus_regions(Some(&vfs), WorldMpsCoord::new_2d(200, 200), &mut world,));
    assert_eq!(runtime.map_generation(), initial_gen);

    let region_2_0_mps = WorldMpsCoord::new_2d(2 * 512 + 64, 64);
    assert!(runtime.update_focus_regions(Some(&vfs), region_2_0_mps, &mut world));
    assert_eq!(runtime.map_generation(), initial_gen + 1);

    let grid = world.obstacle_grid.as_ref().expect("updated obstacle grid");
    assert!(grid.has_region(RegionCoord::new(2, 0)));
    assert_eq!(
        grid.get_cell_barrier(RegionCoord::new(2, 0), 1, 1),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );
    assert_eq!(
        grid.get_cell_barrier(RegionCoord::new(2, 0), 4, 6),
        BarrierResult::Blocked(ObstacleKind::Jump)
    );
}

#[test]
fn large_wor_uses_streaming_radius_three() {
    let vfs = synthetic_vfs();
    let mut world = empty_world();
    let mut runtime = WorldMapRuntime::new();

    let center = WorldMpsCoord::new_2d(15 * 512 + 64, 15 * 1024 + 64);
    assert!(runtime.load_map_if_changed(Some(&vfs), 200, center, &mut world));
    assert_eq!(
        runtime
            .region_grid()
            .expect("large grid")
            .streaming_radius(),
        3
    );
}

#[test]
fn missing_vfs_and_missing_map_fallback_gracefully() {
    let vfs = synthetic_vfs();
    let mut world = empty_world();
    let mut runtime = WorldMapRuntime::new();

    let center = WorldMpsCoord::new_2d(64, 64);
    assert!(!runtime.load_map_if_changed(None, 100, center, &mut world));
    assert!(runtime.active_map_id().is_none());
    assert!(runtime.region_grid().is_none());
    assert!(world.obstacle_grid.is_none());

    assert!(!runtime.load_map_if_changed(Some(&vfs), 999, center, &mut world));
    assert!(runtime.active_map_id().is_none());
    assert!(runtime.region_grid().is_none());
    assert!(world.obstacle_grid.is_none());

    assert!(runtime.load_map_if_changed(Some(&vfs), 100, center, &mut world));
    assert!(world.obstacle_grid.is_some());

    assert!(!runtime.load_map_if_changed(Some(&vfs), 999, center, &mut world));
    assert!(runtime.active_map_id().is_none());
    assert!(runtime.region_grid().is_none());
    assert!(world.obstacle_grid.is_none());
}

#[test]
fn sync_camera_clamps_to_wor_bounds_and_preserves_zoom() {
    let vfs = synthetic_vfs();
    let mut world = empty_world();
    let mut runtime = WorldMapRuntime::new();
    let mut camera = IsometricCamera::new(1024, 768);
    camera.set_zoom(7200);

    runtime.sync_camera(&mut camera, (-250.0, -500.0), 12);
    assert_eq!(camera.focus_x, -250);
    assert_eq!(camera.focus_y, -500);
    assert_eq!(camera.focus_z, 12);
    assert_eq!(camera.zoom, 7200);

    let center = WorldMpsCoord::new_2d(512, 1024);
    assert!(runtime.load_map_if_changed(Some(&vfs), 100, center, &mut world));

    runtime.sync_camera(&mut camera, (-250.0, -500.0), 18);
    assert_eq!(camera.focus_x, 0);
    assert_eq!(camera.focus_y, 0);
    assert_eq!(camera.focus_z, 18);
    assert_eq!(camera.zoom, 7200);

    runtime.sync_camera(&mut camera, (50_000.0, 50_000.0), 24);
    assert_eq!(camera.focus_x, 3 * 512 - 1);
    assert_eq!(camera.focus_y, 3 * 1024 - 1);
    assert_eq!(camera.focus_z, 24);
    assert_eq!(camera.zoom, 7200);

    runtime.camera_controller_mut().zoom_in(&mut camera, 500);
    assert_eq!(camera.zoom, 7700);
}

#[test]
fn clear_resets_state_and_allows_reload() {
    let vfs = synthetic_vfs();
    let mut world = empty_world();
    let mut runtime = WorldMapRuntime::new();

    let center = WorldMpsCoord::new_2d(64, 64);
    assert!(runtime.load_map_if_changed(Some(&vfs), 100, center, &mut world));
    let gen_before_clear = runtime.map_generation();

    runtime.clear();
    assert!(runtime.active_map_id().is_none());
    assert!(runtime.region_grid().is_none());
    assert!(runtime.map_generation() > gen_before_clear);

    assert!(runtime.load_map_if_changed(Some(&vfs), 100, center, &mut world));
    assert_eq!(runtime.active_map_id(), Some(100));
}

#[test]
fn same_map_obstacle_grid_reset_resyncs_focus_and_reinstalls_grid() {
    let vfs = synthetic_vfs();
    let mut world = empty_world();
    let mut runtime = WorldMapRuntime::new();

    let region_0_0_mps = WorldMpsCoord::new_2d(64, 64);
    assert!(runtime.load_map_if_changed(Some(&vfs), 100, region_0_0_mps, &mut world));
    let gen_initial = runtime.map_generation();
    assert!(!world
        .obstacle_grid
        .as_ref()
        .expect("grid set")
        .has_region(RegionCoord::new(2, 0)));

    world.set_obstacle_grid(None);
    assert!(runtime.load_map_if_changed(Some(&vfs), 100, region_0_0_mps, &mut world));
    assert_eq!(runtime.map_generation(), gen_initial + 1);
    assert_eq!(
        world
            .obstacle_grid
            .as_ref()
            .expect("grid reinstalled")
            .get_cell_barrier(RegionCoord::new(0, 0), 2, 3),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );
    assert!(!runtime.load_map_if_changed(Some(&vfs), 100, region_0_0_mps, &mut world));

    world.set_obstacle_grid(None);
    let region_2_0_mps = WorldMpsCoord::new_2d(2 * 512 + 64, 64);
    assert!(runtime.load_map_if_changed(Some(&vfs), 100, region_2_0_mps, &mut world));
    assert_eq!(runtime.map_generation(), gen_initial + 2);
    let grid = world.obstacle_grid.as_ref().expect("resynced grid");
    assert!(grid.has_region(RegionCoord::new(2, 0)));
    assert_eq!(
        grid.get_cell_barrier(RegionCoord::new(2, 0), 1, 1),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );
    assert_eq!(
        grid.get_cell_barrier(RegionCoord::new(2, 0), 4, 6),
        BarrierResult::Blocked(ObstacleKind::Jump)
    );
}

#[test]
fn clear_resets_map_list_cache_after_failed_load_and_vfs_swap() {
    let empty_pak = build_synthetic_pak(&[]);
    let mut empty_vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    empty_vfs.add_package(empty_pak);

    let valid_vfs = synthetic_vfs();
    let mut world = empty_world();
    let mut runtime = WorldMapRuntime::new();
    let center = WorldMpsCoord::new_2d(64, 64);

    assert!(!runtime.load_map_if_changed(Some(&empty_vfs), 100, center, &mut world));
    assert!(runtime.active_map_id().is_none());
    assert!(world.obstacle_grid.is_none());

    runtime.clear();
    assert!(runtime.load_map_if_changed(Some(&valid_vfs), 100, center, &mut world));
    assert_eq!(runtime.active_map_id(), Some(100));
    assert_eq!(
        world
            .obstacle_grid
            .as_ref()
            .expect("grid loaded after clear")
            .get_cell_barrier(RegionCoord::new(0, 0), 2, 3),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );

    let swapped_pak = build_synthetic_pak(&[
        (
            br"\maps\map_list.ini",
            b"[List]\r\n300=test_swapped\r\n300_name=Swapped\r\n".to_vec(),
        ),
        (
            br"\maps\test_swapped.wor",
            b"[MAIN]\r\nrect=0,0,1,1\r\nIsInDoor=0\r\n".to_vec(),
        ),
        (
            br"\maps\test_swapped\v_000\000_Region_C.dat",
            build_region_c_bytes(&[(5, 5, 3)]),
        ),
    ]);
    let mut swapped_vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    swapped_vfs.add_package(swapped_pak);

    runtime.clear();
    assert!(runtime.load_map_if_changed(Some(&swapped_vfs), 300, center, &mut world));
    assert_eq!(runtime.active_map_id(), Some(300));
    assert_eq!(
        world
            .obstacle_grid
            .as_ref()
            .expect("swapped grid")
            .get_cell_barrier(RegionCoord::new(0, 0), 5, 5),
        BarrierResult::Blocked(ObstacleKind::Jump)
    );
}

#[test]
fn missing_vfs_does_not_block_subsequent_vfs_backed_load_for_same_map() {
    let vfs = synthetic_vfs();
    let mut world = empty_world();
    let mut runtime = WorldMapRuntime::new();

    let center_100 = WorldMpsCoord::new_2d(64, 64);
    let center_200 = WorldMpsCoord::new_2d(15 * 512 + 64, 15 * 1024 + 64);

    assert!(runtime.load_map_if_changed(Some(&vfs), 100, center_100, &mut world));
    assert_eq!(runtime.active_map_id(), Some(100));

    assert!(!runtime.load_map_if_changed(None, 200, center_200, &mut world));
    assert!(!runtime.load_map_if_changed(None, 200, center_200, &mut world));
    assert!(runtime.active_map_id().is_none());
    assert!(world.obstacle_grid.is_none());

    assert!(runtime.load_map_if_changed(Some(&vfs), 200, center_200, &mut world));
    assert_eq!(runtime.active_map_id(), Some(200));
    assert!(world.obstacle_grid.is_some());
}

#[derive(Clone, Default)]
struct CaptureBuffer(Arc<Mutex<Vec<u8>>>);

struct CaptureWriter(Arc<Mutex<Vec<u8>>>);

impl io::Write for CaptureWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().expect("lock").extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for CaptureBuffer {
    type Writer = CaptureWriter;

    fn make_writer(&'a self) -> Self::Writer {
        CaptureWriter(Arc::clone(&self.0))
    }
}

#[test]
fn update_focus_regions_deduplicates_corrupt_region_warnings() {
    let mut corrupt_region = vec![0u8; 64];
    corrupt_region[0..4].copy_from_slice(&100u32.to_le_bytes());

    let pak = build_synthetic_pak(&[
        (
            br"\maps\map_list.ini",
            b"[List]\r\n100=test_corrupt\r\n100_name=Corrupt\r\n".to_vec(),
        ),
        (
            br"\maps\test_corrupt.wor",
            b"[MAIN]\r\nrect=0,0,2,2\r\nIsInDoor=0\r\n".to_vec(),
        ),
        (
            br"\maps\test_corrupt\v_000\000_Region_C.dat",
            build_region_c_bytes(&[(2, 3, 1)]),
        ),
        (
            br"\maps\test_corrupt\v_000\002_Region_C.dat",
            corrupt_region,
        ),
    ]);
    let mut vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    vfs.add_package(pak);

    let mut world = empty_world();
    let mut runtime = WorldMapRuntime::new();

    let start_mps = WorldMpsCoord::new_2d(64, 64);
    assert!(runtime.load_map_if_changed(Some(&vfs), 100, start_mps, &mut world));

    let capture = CaptureBuffer::default();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_max_level(tracing::Level::WARN)
        .with_writer(capture.clone())
        .finish();

    let corrupt_region_mps = WorldMpsCoord::new_2d(2 * 512 + 64, 64);
    tracing::subscriber::with_default(subscriber, || {
        assert!(!runtime.update_focus_regions(Some(&vfs), corrupt_region_mps, &mut world));
        assert!(!runtime.update_focus_regions(Some(&vfs), corrupt_region_mps, &mut world));
        assert!(!runtime.update_focus_regions(Some(&vfs), corrupt_region_mps, &mut world));
    });

    let logs = String::from_utf8(capture.0.lock().expect("lock").clone()).expect("utf8");
    let warn_count = logs
        .matches("WorldMapRuntime: failed to update focus regions")
        .count();
    assert_eq!(warn_count, 1, "expected deduplicated warning, got:\n{logs}");
    assert_eq!(
        world
            .obstacle_grid
            .as_ref()
            .expect("existing grid preserved")
            .get_cell_barrier(RegionCoord::new(0, 0), 2, 3),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );
}

#[test]
fn update_focus_regions_skips_obstacle_rebuild_when_window_unchanged_unless_missing() {
    let pak = build_synthetic_pak(&[
        (
            br"\maps\map_list.ini",
            b"[List]\r\n100=test_tiny\r\n100_name=Tiny\r\n".to_vec(),
        ),
        (
            br"\maps\test_tiny.wor",
            b"[MAIN]\r\nrect=0,0,1,1\r\nIsInDoor=0\r\n".to_vec(),
        ),
        (
            br"\maps\test_tiny\v_000\000_Region_C.dat",
            build_region_c_bytes(&[(2, 3, 1)]),
        ),
    ]);
    let mut vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    vfs.add_package(pak);

    let mut world = empty_world();
    let mut runtime = WorldMapRuntime::new();

    assert!(runtime.load_map_if_changed(
        Some(&vfs),
        100,
        WorldMpsCoord::new_2d(64, 64),
        &mut world
    ));
    let initial_gen = runtime.map_generation();

    world.set_obstacle_grid(Some(ObstacleGrid::default()));
    let region_1_0_mps = WorldMpsCoord::new_2d(512 + 64, 64);
    assert!(!runtime.update_focus_regions(Some(&vfs), region_1_0_mps, &mut world));
    assert_eq!(runtime.map_generation(), initial_gen);
    assert!(
        !world
            .obstacle_grid
            .as_ref()
            .expect("sentinel grid intact")
            .has_region(RegionCoord::new(0, 0)),
        "ObstacleGrid should not be rebuilt when active region window is unchanged"
    );

    world.set_obstacle_grid(None);
    let region_0_1_mps = WorldMpsCoord::new_2d(64, 1024 + 64);
    assert!(!runtime.update_focus_regions(Some(&vfs), region_0_1_mps, &mut world));
    assert_eq!(runtime.map_generation(), initial_gen);
    assert_eq!(
        world
            .obstacle_grid
            .as_ref()
            .expect("grid restored when missing")
            .get_cell_barrier(RegionCoord::new(0, 0), 2, 3),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );
}

fn large_map_bounds_vfs() -> VirtualFileSystem {
    let pak = build_synthetic_pak(&[
        (
            br"\maps\map_list.ini",
            b"[List]\r\n200=test_large\r\n200_name=Large\r\n".to_vec(),
        ),
        (
            br"\maps\test_large.wor",
            b"[MAIN]\r\nrect=10,10,20,20\r\nIsInDoor=0\r\n".to_vec(),
        ),
        (
            br"\maps\test_large\v_010\010_Region_C.dat",
            build_region_c_bytes(&[(2, 3, 1)]),
        ),
        (
            br"\maps\test_large\v_020\020_Region_C.dat",
            build_region_c_bytes(&[(4, 5, 3)]),
        ),
    ]);
    let mut vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    vfs.add_package(pak);
    vfs
}

#[test]
fn load_map_if_changed_clamps_out_of_bounds_mps_to_wor_rect() {
    let vfs = large_map_bounds_vfs();
    let mut world = empty_world();
    let mut runtime = WorldMapRuntime::new();

    assert!(runtime.load_map_if_changed(Some(&vfs), 200, WorldMpsCoord::new_2d(0, 0), &mut world));
    assert_eq!(runtime.active_map_id(), Some(200));
    assert_eq!(runtime.map_generation(), 1);
    let region_grid = runtime.region_grid().expect("large grid loaded");
    assert_eq!(region_grid.center_region(), Some(RegionCoord::new(10, 10)));
    assert!(region_grid
        .active_coords()
        .contains(&RegionCoord::new(10, 10)));
    assert!(!region_grid
        .active_coords()
        .contains(&RegionCoord::new(0, 0)));
    assert_eq!(
        world
            .obstacle_grid
            .as_ref()
            .expect("obstacle grid populated from clamped region")
            .get_cell_barrier(RegionCoord::new(10, 10), 2, 3),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );

    // Probe that last_region_coord stored the clamped (10, 10) rather than raw (0, 0):
    // update_focus_regions at (10, 10) must short-circuit before touching obstacle_grid.
    world.set_obstacle_grid(None);
    assert!(!runtime.update_focus_regions(
        Some(&vfs),
        WorldMpsCoord::new_2d(10 * 512 + 64, 10 * 1024 + 64),
        &mut world
    ));
    assert_eq!(runtime.map_generation(), 1);
    assert!(
        world.obstacle_grid.is_none(),
        "last_region_coord must match clamped (10, 10) and short-circuit update_focus_regions"
    );

    let mut high_world = empty_world();
    let mut high_runtime = WorldMapRuntime::new();
    assert!(high_runtime.load_map_if_changed(
        Some(&vfs),
        200,
        WorldMpsCoord::new_2d(50 * 512, 50 * 1024),
        &mut high_world
    ));
    let high_grid = high_runtime.region_grid().expect("high grid loaded");
    assert_eq!(high_grid.center_region(), Some(RegionCoord::new(20, 20)));
    assert!(high_grid
        .active_coords()
        .contains(&RegionCoord::new(20, 20)));
    assert_eq!(
        high_world
            .obstacle_grid
            .as_ref()
            .expect("obstacle grid populated from high-clamped region")
            .get_cell_barrier(RegionCoord::new(20, 20), 4, 5),
        BarrierResult::Blocked(ObstacleKind::Jump)
    );
}

#[test]
fn same_map_obstacle_grid_reload_clamps_out_of_bounds_mps_to_wor_rect() {
    let vfs = large_map_bounds_vfs();
    let mut world = empty_world();
    let mut runtime = WorldMapRuntime::new();

    let mid_mps = WorldMpsCoord::new_2d(15 * 512 + 64, 15 * 1024 + 64);
    assert!(runtime.load_map_if_changed(Some(&vfs), 200, mid_mps, &mut world));
    let gen_after_mid = runtime.map_generation();
    assert!(!world
        .obstacle_grid
        .as_ref()
        .expect("mid obstacle grid")
        .has_region(RegionCoord::new(10, 10)));

    world.set_obstacle_grid(None);
    assert!(runtime.load_map_if_changed(Some(&vfs), 200, WorldMpsCoord::new_2d(0, 0), &mut world));
    assert_eq!(runtime.map_generation(), gen_after_mid + 1);
    let region_grid = runtime.region_grid().expect("grid still loaded");
    assert_eq!(region_grid.center_region(), Some(RegionCoord::new(10, 10)));
    assert!(region_grid
        .active_coords()
        .contains(&RegionCoord::new(10, 10)));
    assert!(!region_grid
        .active_coords()
        .contains(&RegionCoord::new(0, 0)));
    assert_eq!(
        world
            .obstacle_grid
            .as_ref()
            .expect("reloaded obstacle grid")
            .get_cell_barrier(RegionCoord::new(10, 10), 2, 3),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );

    // Probe that same-map reload updated last_region_coord to clamped (10, 10).
    world.set_obstacle_grid(None);
    assert!(!runtime.update_focus_regions(
        Some(&vfs),
        WorldMpsCoord::new_2d(10 * 512 + 64, 10 * 1024 + 64),
        &mut world
    ));
    assert_eq!(runtime.map_generation(), gen_after_mid + 1);
    assert!(
        world.obstacle_grid.is_none(),
        "same-map reload must store clamped last_region_coord (10, 10)"
    );

    assert!(runtime.load_map_if_changed(
        Some(&vfs),
        200,
        WorldMpsCoord::new_2d(50 * 512, 50 * 1024),
        &mut world
    ));
    assert_eq!(runtime.map_generation(), gen_after_mid + 2);
    assert_eq!(
        runtime.region_grid().expect("grid").center_region(),
        Some(RegionCoord::new(20, 20))
    );
    assert_eq!(
        world
            .obstacle_grid
            .as_ref()
            .expect("high-clamped obstacle grid")
            .get_cell_barrier(RegionCoord::new(20, 20), 4, 5),
        BarrierResult::Blocked(ObstacleKind::Jump)
    );
}

#[test]
fn update_focus_regions_clamps_out_of_bounds_mps_before_last_region_comparison() {
    let vfs = large_map_bounds_vfs();
    let mut world = empty_world();
    let mut runtime = WorldMapRuntime::new();

    let mid_mps = WorldMpsCoord::new_2d(15 * 512 + 64, 15 * 1024 + 64);
    assert!(runtime.load_map_if_changed(Some(&vfs), 200, mid_mps, &mut world));
    let gen_after_load = runtime.map_generation();

    assert!(runtime.update_focus_regions(Some(&vfs), WorldMpsCoord::new_2d(0, 0), &mut world));
    assert_eq!(runtime.map_generation(), gen_after_load + 1);
    let region_grid = runtime.region_grid().expect("grid loaded");
    assert_eq!(region_grid.center_region(), Some(RegionCoord::new(10, 10)));
    assert!(region_grid
        .active_coords()
        .contains(&RegionCoord::new(10, 10)));
    assert_eq!(
        world
            .obstacle_grid
            .as_ref()
            .expect("clamped obstacle grid")
            .get_cell_barrier(RegionCoord::new(10, 10), 2, 3),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );

    // Repeated out-of-bounds focus updates on the same side must clamp to (10, 10)
    // and return false without bumping map_generation.
    for oob in [
        WorldMpsCoord::new_2d(0, 0),
        WorldMpsCoord::new_2d(2 * 512, 3 * 1024),
        WorldMpsCoord::new_2d(-500, -500),
    ] {
        assert!(!runtime.update_focus_regions(Some(&vfs), oob, &mut world));
        assert_eq!(runtime.map_generation(), gen_after_load + 1);
        assert_eq!(
            runtime.region_grid().expect("grid").center_region(),
            Some(RegionCoord::new(10, 10))
        );
    }

    // Confirm clamping happens before last_region_coord comparison: a different out-of-bounds
    // coord still short-circuits before rebuilding a cleared obstacle_grid.
    world.set_obstacle_grid(None);
    assert!(!runtime.update_focus_regions(
        Some(&vfs),
        WorldMpsCoord::new_2d(2 * 512, 3 * 1024),
        &mut world
    ));
    assert_eq!(runtime.map_generation(), gen_after_load + 1);
    assert!(
        world.obstacle_grid.is_none(),
        "out-of-bounds update_focus_regions must short-circuit on clamped last_region_coord"
    );

    // Beyond-max transition clamps to (20, 20), and subsequent beyond-max calls are no-ops.
    assert!(runtime.update_focus_regions(
        Some(&vfs),
        WorldMpsCoord::new_2d(50 * 512, 50 * 1024),
        &mut world
    ));
    assert_eq!(runtime.map_generation(), gen_after_load + 2);
    assert_eq!(
        runtime.region_grid().expect("grid").center_region(),
        Some(RegionCoord::new(20, 20))
    );
    assert_eq!(
        world
            .obstacle_grid
            .as_ref()
            .expect("high-clamped obstacle grid")
            .get_cell_barrier(RegionCoord::new(20, 20), 4, 5),
        BarrierResult::Blocked(ObstacleKind::Jump)
    );

    assert!(!runtime.update_focus_regions(
        Some(&vfs),
        WorldMpsCoord::new_2d(60 * 512, 70 * 1024),
        &mut world
    ));
    assert_eq!(runtime.map_generation(), gen_after_load + 2);
}

#[test]
fn load_map_caches_and_clears_minimap_lt_region_index() {
    let map_list_ini =
        b"[List]\r\n116=test_cave\r\n116_name=Cave\r\n200=test_no_ini\r\n200_name=NoIni\r\n"
            .to_vec();
    let cave_wor = b"[MAIN]\r\nrect=98,92,111,105\r\nIsInDoor=1\r\n".to_vec();
    let cave_ini = b"[Main]\r\nMapLTRegionIndex=96,92\r\n".to_vec();
    let no_ini_wor = b"[MAIN]\r\nrect=10,10,12,12\r\nIsInDoor=0\r\n".to_vec();

    let pak = build_synthetic_pak(&[
        (br"\maps\map_list.ini", map_list_ini),
        (br"\maps\test_cave.wor", cave_wor),
        (br"\maps\test_cave.ini", cave_ini),
        (br"\maps\test_no_ini.wor", no_ini_wor),
    ]);
    let mut vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    vfs.add_package(pak);

    let mut world = empty_world();
    let mut runtime = WorldMapRuntime::new();
    assert_eq!(runtime.minimap_lt_region(), None);

    let cave_center = WorldMpsCoord::new_2d(100 * 512, 95 * 1024);
    assert!(runtime.load_map_if_changed(Some(&vfs), 116, cave_center, &mut world));
    assert_eq!(runtime.minimap_lt_region(), Some((96, 92)));

    // Map without .ini must clear the cached origin to None.
    let other_center = WorldMpsCoord::new_2d(11 * 512, 11 * 1024);
    assert!(runtime.load_map_if_changed(Some(&vfs), 200, other_center, &mut world));
    assert_eq!(runtime.minimap_lt_region(), None);

    // Reload Map 116, then verify clear() resets cached origin to None.
    assert!(runtime.load_map_if_changed(Some(&vfs), 116, cave_center, &mut world));
    assert_eq!(runtime.minimap_lt_region(), Some((96, 92)));
    runtime.clear();
    assert_eq!(runtime.minimap_lt_region(), None);

    // Reload Map 116, then verify failed map switch (reset_active_map) resets cached origin to None.
    assert!(runtime.load_map_if_changed(Some(&vfs), 116, cave_center, &mut world));
    assert_eq!(runtime.minimap_lt_region(), Some((96, 92)));
    assert!(!runtime.load_map_if_changed(None, 200, other_center, &mut world));
    assert_eq!(runtime.minimap_lt_region(), None);
}
