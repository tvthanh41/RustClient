use std::collections::HashMap;
use std::path::Path;

use jx2_nav::{BarrierResult, EntityOccupancyQuery, MapRegionRect, NavError, ObstacleGrid};
use jx2_render::coords::{
    MapCellCoord, RegionCoord, WorldMpsCoord, CELL_MPS_SIZE, REGION_CELL_HEIGHT, REGION_CELL_WIDTH,
    SUBCELL_FIXED_SCALE,
};
use jx2_render::map_data::{MapList, ObstacleKind, WorFile};
use jx2_render::region_grid::ActiveRegionGrid;
use jx2_vfs::{PakArchive, VirtualFileSystem};

const MAPS_PAK_PATH: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data\maps.pak";

#[derive(Default)]
struct MockOccupancy {
    /// Map `(region, cell_x, cell_y) -> (has_monster, has_npc)`.
    cells: HashMap<(RegionCoord, i32, i32), (bool, bool)>,
}

impl MockOccupancy {
    fn set(&mut self, region: RegionCoord, cell_x: i32, cell_y: i32, monster: bool, npc: bool) {
        self.cells.insert((region, cell_x, cell_y), (monster, npc));
    }
}

impl EntityOccupancyQuery for MockOccupancy {
    fn cell_collision(&self, region: RegionCoord, cell_x: i32, cell_y: i32, check_npc: bool) -> u8 {
        let Some(&(monster, npc)) = self.cells.get(&(region, cell_x, cell_y)) else {
            return 0;
        };
        if monster {
            5
        } else if check_npc && npc {
            4
        } else {
            0
        }
    }
}

#[test]
fn test_obstacle_shape_boundary_edges() {
    let reg = RegionCoord::new(0, 0);
    let mut cells = [[0u8; 32]; 16];
    // Place all 5 nKind shapes (with nType = 1 Normal) in cells (0..5, 0)
    cells[0][0] = 0x11; // Full
    cells[1][0] = 0x21; // LeftTop: blocked iff off_x + off_y <= 32
    cells[2][0] = 0x31; // RightTop: blocked iff off_x >= off_y
    cells[3][0] = 0x41; // LeftBottom: blocked iff off_x <= off_y
    cells[4][0] = 0x51; // RightBottom: blocked iff off_x + off_y >= 32

    let mut grid = ObstacleGrid::new();
    grid.insert_raw_region(reg, cells);

    let assert_subcell = |cx: i32, ox: i32, oy: i32, expected_blocked: bool| {
        let mps_x = cx * CELL_MPS_SIZE + ox;
        let mps_y = oy;
        let mps_res = grid.get_barrier_at_mps(mps_x, mps_y, None);
        let min_res = grid.get_barrier_min(reg, cx, 0, ox, oy);
        if expected_blocked {
            assert_eq!(
                mps_res,
                BarrierResult::Blocked(ObstacleKind::Normal),
                "cell {cx} ({ox}, {oy}) should be blocked via get_barrier_at_mps"
            );
            assert_eq!(
                min_res,
                ObstacleKind::Normal,
                "cell {cx} ({ox}, {oy}) should be blocked via get_barrier_min"
            );
        } else {
            assert_eq!(
                mps_res,
                BarrierResult::Clear,
                "cell {cx} ({ox}, {oy}) should be clear via get_barrier_at_mps"
            );
            assert_eq!(
                min_res,
                ObstacleKind::None,
                "cell {cx} ({ox}, {oy}) should be clear via get_barrier_min"
            );
        }
    };

    // 1. Full (0x11)
    assert_subcell(0, 0, 0, true);
    assert_subcell(0, 16, 16, true);
    assert_subcell(0, 31, 31, true);

    // 2. LeftTop (0x21): off_x + off_y <= 32
    assert_subcell(1, 0, 0, true);
    assert_subcell(1, 16, 16, true); // 32 <= 32
    assert_subcell(1, 1, 31, true); // 32 <= 32
    assert_subcell(1, 16, 17, false); // 33 > 32
    assert_subcell(1, 31, 31, false); // 62 > 32

    // 3. RightTop (0x31): off_x >= off_y
    assert_subcell(2, 0, 0, true);
    assert_subcell(2, 16, 16, true);
    assert_subcell(2, 31, 0, true);
    assert_subcell(2, 15, 16, false);
    assert_subcell(2, 0, 31, false);

    // 4. LeftBottom (0x41): off_x <= off_y
    assert_subcell(3, 0, 0, true);
    assert_subcell(3, 16, 16, true);
    assert_subcell(3, 0, 31, true);
    assert_subcell(3, 17, 16, false);
    assert_subcell(3, 31, 0, false);

    // 5. RightBottom (0x51): off_x + off_y >= 32
    assert_subcell(4, 16, 16, true); // 32 >= 32
    assert_subcell(4, 31, 31, true); // 62 >= 32
    assert_subcell(4, 1, 31, true); // 32 >= 32
    assert_subcell(4, 15, 16, false); // 31 < 32
    assert_subcell(4, 0, 0, false); // 0 < 32
}

#[test]
fn test_barrier_result_passage_matrix() {
    let reg = RegionCoord::new(0, 0);
    let mut cells = [[0u8; 32]; 16];
    cells[0][0] = 0x00; // None
    cells[1][0] = 0x11; // Normal
    cells[2][0] = 0x12; // Fly
    cells[3][0] = 0x13; // Jump
    cells[4][0] = 0x14; // JumpFly
    cells[5][0] = 0x15; // Monster

    let mut grid = ObstacleGrid::new();
    grid.insert_raw_region(reg, cells);

    let cases = [
        (0, true, true, true, true),     // Clear (0)
        (1, false, false, false, false), // Normal (1)
        (2, false, false, true, true),   // Fly (2)
        (3, false, false, true, false),  // Jump (3)
        (4, false, false, true, true),   // JumpFly (4)
        (5, false, false, true, true),   // Monster (5)
    ];

    for (cx, clear, walk, jump, proj) in cases {
        let res = grid.get_barrier_at_mps(cx * CELL_MPS_SIZE + 8, 8, None);
        assert_eq!(res.is_clear(), clear, "cx={cx} is_clear");
        assert_eq!(res.is_walkable(), walk, "cx={cx} is_walkable");
        assert_eq!(res.is_jumpable(), jump, "cx={cx} is_jumpable");
        assert_eq!(
            res.is_projectile_passable(),
            proj,
            "cx={cx} is_projectile_passable"
        );
    }

    let unloaded = BarrierResult::UnloadedRegion;
    assert!(!unloaded.is_clear());
    assert!(!unloaded.is_walkable());
    assert!(!unloaded.is_jumpable());
    assert!(!unloaded.is_projectile_passable());
}

#[test]
fn test_unloaded_and_out_of_bounds_queries() {
    let wor = WorFile {
        rect_left: 10,
        rect_top: 20,
        rect_right: 12,
        rect_bottom: 22,
        is_indoor: false,
        ambient_color: [255; 4],
        wind_speed: [0.0; 3],
    };
    let mut grid = ObstacleGrid::from_wor(&wor);
    assert_eq!(grid.bounds(), Some(MapRegionRect::new(10, 20, 12, 22)));

    let in_bounds_unloaded = RegionCoord::new(10, 20);
    let out_of_bounds = RegionCoord::new(9, 20);

    // Insert a region outside bounds to verify bounds check still rejects it
    grid.insert_raw_region(out_of_bounds, [[0u8; 32]; 16]);
    assert!(grid.has_region(out_of_bounds));
    assert_eq!(grid.loaded_region_count(), 1);

    // Queries on unloaded in-bounds region
    assert_eq!(grid.get_raw_cell(in_bounds_unloaded, 0, 0), None);
    assert_eq!(
        grid.get_cell_barrier(in_bounds_unloaded, 0, 0),
        BarrierResult::UnloadedRegion
    );
    assert_eq!(
        grid.get_barrier_min(in_bounds_unloaded, 0, 0, 0, 0),
        ObstacleKind::Normal
    );
    assert_eq!(
        grid.get_barrier_at_mps(10 * 512 + 10, 20 * 1024 + 10, None),
        BarrierResult::UnloadedRegion
    );

    // Queries on out-of-bounds region
    assert_eq!(grid.get_raw_cell(out_of_bounds, 0, 0), None);
    assert_eq!(
        grid.get_cell_barrier(out_of_bounds, 0, 0),
        BarrierResult::UnloadedRegion
    );
    assert_eq!(
        grid.get_barrier_min(out_of_bounds, 0, 0, 0, 0),
        ObstacleKind::Normal
    );
    assert_eq!(
        grid.get_barrier_at_mps(9 * 512 + 10, 20 * 1024 + 10, None),
        BarrierResult::UnloadedRegion
    );

    // Step into unloaded region
    grid.insert_raw_region(in_bounds_unloaded, [[0u8; 32]; 16]);
    let src = MapCellCoord::new(in_bounds_unloaded, 0, 0);
    assert_eq!(
        grid.test_barrier_min_step(&src, (-SUBCELL_FIXED_SCALE, 0), None),
        BarrierResult::UnloadedRegion
    );

    // Cell OOB on loaded region
    assert_eq!(grid.get_raw_cell(in_bounds_unloaded, -1, 0), None);
    assert_eq!(grid.get_raw_cell(in_bounds_unloaded, 16, 0), None);
    assert_eq!(
        grid.get_cell_barrier(in_bounds_unloaded, 0, 32),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );
    assert_eq!(
        grid.get_barrier_min(in_bounds_unloaded, 0, 32, 0, 0),
        ObstacleKind::Normal
    );

    assert!(grid.remove_region(out_of_bounds));
    assert!(!grid.remove_region(out_of_bounds));
}

#[test]
fn test_two_layer_precedence_and_dynamic_occupancy() {
    let reg = RegionCoord::new(0, 0);
    let mut cells = [[0u8; 32]; 16];
    cells[0][0] = 0x11; // Static Full Normal
    cells[1][0] = 0x21; // Static LeftTop Normal (clear at (31, 31))
    cells[2][0] = 0x00; // Static Clear (NPC only)
    cells[3][0] = 0x00; // Static Clear (Monster + NPC)

    let mut grid = ObstacleGrid::new();
    grid.insert_raw_region(reg, cells);

    let mut occ = MockOccupancy::default();
    occ.set(reg, 0, 0, true, true);
    occ.set(reg, 1, 0, false, true);
    occ.set(reg, 2, 0, false, true);
    occ.set(reg, 3, 0, true, true);

    // 1. Static Normal takes priority over Monster/NPC
    assert_eq!(
        grid.get_barrier_at_mps(8, 8, Some(&occ)),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );
    assert_eq!(
        grid.get_barrier_min_at_mps(8, 8, Some(&occ)),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );

    // 2. Triangle cell: blocked half returns static Normal, clear half falls through to NPC
    assert_eq!(
        grid.get_barrier_at_mps(CELL_MPS_SIZE + 4, 4, Some(&occ)),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );
    assert_eq!(
        grid.get_barrier_at_mps(CELL_MPS_SIZE + 31, 31, Some(&occ)),
        BarrierResult::Blocked(ObstacleKind::JumpFly)
    );
    assert_eq!(
        grid.get_barrier_min_at_mps(CELL_MPS_SIZE + 31, 31, Some(&occ)),
        BarrierResult::Clear
    );

    // 3. Static clear + NPC only: get_barrier_at_mps blocks (JumpFly=4), get_barrier_min_at_mps clears
    assert_eq!(
        grid.get_barrier_at_mps(2 * CELL_MPS_SIZE + 8, 8, Some(&occ)),
        BarrierResult::Blocked(ObstacleKind::JumpFly)
    );
    assert_eq!(
        grid.get_barrier_min_at_mps(2 * CELL_MPS_SIZE + 8, 8, Some(&occ)),
        BarrierResult::Clear
    );

    // 4. Static clear + Monster: both return Blocked(Monster=5)
    assert_eq!(
        grid.get_barrier_at_mps(3 * CELL_MPS_SIZE + 8, 8, Some(&occ)),
        BarrierResult::Blocked(ObstacleKind::Monster)
    );
    assert_eq!(
        grid.get_barrier_min_at_mps(3 * CELL_MPS_SIZE + 8, 8, Some(&occ)),
        BarrierResult::Blocked(ObstacleKind::Monster)
    );
}

#[test]
fn test_barrier_min_step_same_cell_bypass_and_border_wrapping() {
    let reg_center = RegionCoord::new(5, 5);
    let reg_west = RegionCoord::new(4, 5);
    let reg_east = RegionCoord::new(6, 5);
    let reg_north = RegionCoord::new(5, 4);
    let reg_south = RegionCoord::new(5, 6);

    let mut grid = ObstacleGrid::new();
    for reg in [reg_center, reg_west, reg_east, reg_north, reg_south] {
        grid.insert_raw_region(reg, [[0u8; 32]; 16]);
    }

    // Place distinctive obstacles in neighbor regions to prove exact cell & sub-cell landing:
    // West (4, 5) cell (15, 0): LeftTop Fly (0x22) -> blocked at (0,0), clear at (31,31)
    let mut west_cells = [[0u8; 32]; 16];
    west_cells[15][0] = 0x22;
    grid.insert_raw_region(reg_west, west_cells);

    // East (6, 5) cell (0, 0): RightBottom Jump (0x53) -> clear at (0,0), blocked at (31,31)
    let mut east_cells = [[0u8; 32]; 16];
    east_cells[0][0] = 0x53;
    grid.insert_raw_region(reg_east, east_cells);

    // North (5, 4) cell (0, 31): Full Fly (0x12)
    let mut north_cells = [[0u8; 32]; 16];
    north_cells[0][31] = 0x12;
    grid.insert_raw_region(reg_north, north_cells);

    // South (5, 6) cell (0, 0): Full Jump (0x13)
    let mut south_cells = [[0u8; 32]; 16];
    south_cells[0][0] = 0x13;
    grid.insert_raw_region(reg_south, south_cells);

    // 1. Same-cell self-collision bypass: Monster + NPC on source cell (5,5) (1,1)
    let mut occ = MockOccupancy::default();
    occ.set(reg_center, 1, 1, true, true);
    occ.set(reg_center, 2, 1, false, true); // NPC on neighbor cell (2,1)

    let src_in_cell = MapCellCoord::with_subcell(reg_center, 1, 1, 4 * SUBCELL_FIXED_SCALE, 0);
    // Step +10 MPS in X: stays in (1, 1) -> bypasses Monster!
    assert_eq!(
        grid.test_barrier_min_step(&src_in_cell, (10 * SUBCELL_FIXED_SCALE, 0), Some(&occ)),
        BarrierResult::Clear
    );
    // Step +28 MPS in X: crosses into (2, 1) -> checks occ with check_npc=true -> Blocked(JumpFly)
    assert_eq!(
        grid.test_barrier_min_step(&src_in_cell, (28 * SUBCELL_FIXED_SCALE, 0), Some(&occ)),
        BarrierResult::Blocked(ObstacleKind::JumpFly)
    );

    // 2. Negative step crossing West region border (rx - 1):
    // From (5,5) cell (0,0) off=(0,31) step (-1, 0) MPS -> (4,5) cell (15,0) off=(31,31) -> clear half of 0x22
    let src_west_edge = MapCellCoord::with_subcell(reg_center, 0, 0, 0, 31 * SUBCELL_FIXED_SCALE);
    assert_eq!(
        grid.test_barrier_min_step(&src_west_edge, (-SUBCELL_FIXED_SCALE, 0), None),
        BarrierResult::Clear
    );
    // From (5,5) cell (0,0) off=(0,0) step (-32, 0) MPS -> (4,5) cell (15,0) off=(0,0) -> blocked half of 0x22
    let src_west_corner = MapCellCoord::with_subcell(reg_center, 0, 0, 0, 0);
    assert_eq!(
        grid.test_barrier_min_step(&src_west_corner, (-32 * SUBCELL_FIXED_SCALE, 0), None),
        BarrierResult::Blocked(ObstacleKind::Fly)
    );

    // 3. Positive step crossing East region border (rx + 1):
    // From (5,5) cell (15,0) off=(31,0) step (+1, 0) MPS -> (6,5) cell (0,0) off=(0,0) -> clear half of 0x53
    let src_east_edge = MapCellCoord::with_subcell(
        reg_center,
        REGION_CELL_WIDTH - 1,
        0,
        31 * SUBCELL_FIXED_SCALE,
        0,
    );
    assert_eq!(
        grid.test_barrier_min_step(&src_east_edge, (SUBCELL_FIXED_SCALE, 0), None),
        BarrierResult::Clear
    );
    // Step (+32, 31) MPS -> (6,5) cell (0,0) off=(31,31) -> blocked half of 0x53
    assert_eq!(
        grid.test_barrier_min_step(
            &src_east_edge,
            (32 * SUBCELL_FIXED_SCALE, 31 * SUBCELL_FIXED_SCALE),
            None
        ),
        BarrierResult::Blocked(ObstacleKind::Jump)
    );

    // 4. Negative step crossing North region border (ry - 1):
    let src_north_edge = MapCellCoord::new(reg_center, 0, 0);
    assert_eq!(
        grid.test_barrier_min_step(&src_north_edge, (0, -SUBCELL_FIXED_SCALE), None),
        BarrierResult::Blocked(ObstacleKind::Fly)
    );

    // 5. Positive step crossing South region border (ry + 1):
    let src_south_edge = MapCellCoord::with_subcell(
        reg_center,
        0,
        REGION_CELL_HEIGHT - 1,
        0,
        31 * SUBCELL_FIXED_SCALE,
    );
    assert_eq!(
        grid.test_barrier_min_step(&src_south_edge, (0, SUBCELL_FIXED_SCALE), None),
        BarrierResult::Blocked(ObstacleKind::Jump)
    );
}

#[test]
fn test_dynamic_obstacle_mutations() {
    let reg = RegionCoord::new(1, 2);
    let mut grid = ObstacleGrid::new();
    grid.insert_raw_region(reg, [[0u8; 32]; 16]);

    let mps_x = reg.left_mps() + 3 * CELL_MPS_SIZE + 5;
    let mps_y = reg.top_mps() + 7 * CELL_MPS_SIZE + 9;

    grid.set_dynamic_obstacle(mps_x, mps_y, ObstacleKind::Jump)
        .expect("set dynamic obstacle");
    assert_eq!(grid.get_raw_cell(reg, 3, 7), Some(0x13));
    assert_eq!(
        grid.get_barrier_at_mps(
            reg.left_mps() + 3 * CELL_MPS_SIZE,
            reg.top_mps() + 7 * CELL_MPS_SIZE,
            None
        ),
        BarrierResult::Blocked(ObstacleKind::Jump)
    );
    assert_eq!(
        grid.get_barrier_at_mps(
            reg.left_mps() + 3 * CELL_MPS_SIZE + 31,
            reg.top_mps() + 7 * CELL_MPS_SIZE + 31,
            None
        ),
        BarrierResult::Blocked(ObstacleKind::Jump)
    );

    grid.clear_dynamic_obstacle(mps_x, mps_y)
        .expect("clear dynamic obstacle");
    assert_eq!(grid.get_raw_cell(reg, 3, 7), Some(0x00));
    assert_eq!(
        grid.get_barrier_at_mps(mps_x, mps_y, None),
        BarrierResult::Clear
    );

    // Unloaded region returns NavError::RegionNotLoaded
    let missing_reg = RegionCoord::new(99, 99);
    assert_eq!(
        grid.set_dynamic_obstacle(
            missing_reg.left_mps(),
            missing_reg.top_mps(),
            ObstacleKind::Normal
        ),
        Err(NavError::RegionNotLoaded(missing_reg))
    );
    assert_eq!(
        grid.clear_dynamic_obstacle(missing_reg.left_mps(), missing_reg.top_mps()),
        Err(NavError::RegionNotLoaded(missing_reg))
    );
}

#[test]
fn test_real_asset_parity_with_active_region_grid_map_100() {
    if !Path::new(MAPS_PAK_PATH).exists() {
        eprintln!("Skipping real-asset test: {MAPS_PAK_PATH} not found");
        return;
    }

    let pak = PakArchive::open(MAPS_PAK_PATH).expect("open maps.pak");
    let raw_map_list = pak
        .read_file(r"\maps\map_list.ini")
        .expect("read map_list.ini");
    let map_list = MapList::parse(&raw_map_list).expect("parse map_list.ini");
    let qz = map_list.get(100).expect("Map 100 Quanzhou");

    let mut vfs = VirtualFileSystem::default();
    vfs.add_package(pak);

    let mut active_grid = ActiveRegionGrid::open_map(&vfs, qz).expect("open ActiveRegionGrid");
    let focus = WorldMpsCoord::new(90 * 512 + 100, 92 * 1024 + 200, 0);
    active_grid.update_focus(&vfs, focus).expect("update_focus");

    let nav_grid = ObstacleGrid::from_active_region_grid(&active_grid);
    assert_eq!(
        nav_grid.loaded_region_count(),
        active_grid.active_coords().len()
    );

    let mut tested_nonzero = 0usize;
    for region in active_grid.active_regions() {
        for cx in 0..REGION_CELL_WIDTH {
            for cy in 0..REGION_CELL_HEIGHT {
                let raw = region.obstacles[cx as usize][cy as usize];
                if raw != 0 {
                    tested_nonzero += 1;
                }
                for (ox, oy) in [(0, 0), (16, 16), (31, 0), (0, 31), (31, 31)] {
                    let mps_x = region.coord.left_mps() + cx * CELL_MPS_SIZE + ox;
                    let mps_y = region.coord.top_mps() + cy * CELL_MPS_SIZE + oy;
                    let expected_kind =
                        active_grid.get_obstacle_at_mps(WorldMpsCoord::new_2d(mps_x, mps_y));
                    let actual_barrier = nav_grid.get_barrier_at_mps(mps_x, mps_y, None);
                    match expected_kind {
                        ObstacleKind::None => assert_eq!(actual_barrier, BarrierResult::Clear),
                        kind => assert_eq!(actual_barrier, BarrierResult::Blocked(kind)),
                    }
                }
            }
        }
    }
    assert!(
        tested_nonzero > 0,
        "Map 100 active regions should contain non-zero obstacles"
    );
}
