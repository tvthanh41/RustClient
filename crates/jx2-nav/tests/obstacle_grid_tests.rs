use std::collections::{HashMap, VecDeque};
use std::path::Path;

use jx2_nav::{
    AStarConfig, AStarPathfinder, BarrierResult, CellCoord, EntityOccupancyQuery, ExtractedMap,
    MapRegionRect, NavError, ObstacleGrid,
};
use jx2_render::coords::{
    MapCellCoord, RegionCoord, WorldMpsCoord, CELL_MPS_SIZE, REGION_CELL_HEIGHT, REGION_CELL_WIDTH,
    SUBCELL_FIXED_SCALE,
};
use jx2_render::map_data::{MapList, ObstacleKind, RegionData, WorFile};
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

fn encode_extracted_map(
    budget_scale: i32,
    bounds: MapRegionRect,
    tokens: &[i16],
    trailing: &[u8],
) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(20 + tokens.len() * 2 + trailing.len());
    bytes.extend_from_slice(&budget_scale.to_le_bytes());
    bytes.extend_from_slice(&bounds.left.to_le_bytes());
    bytes.extend_from_slice(&bounds.top.to_le_bytes());
    bytes.extend_from_slice(&bounds.right.to_le_bytes());
    bytes.extend_from_slice(&bounds.bottom.to_le_bytes());
    for &tok in tokens {
        bytes.extend_from_slice(&tok.to_le_bytes());
    }
    bytes.extend_from_slice(trailing);
    bytes
}

fn encode_region_graph(xs: &[i16], ys: &[i16], next_hop: &[i16]) -> Vec<u8> {
    assert_eq!(xs.len(), ys.len());
    let n = xs.len();
    assert_eq!(next_hop.len(), n * n);
    let mut out = Vec::with_capacity(2 + n * 4 + 4 + next_hop.len() * 2);
    out.extend_from_slice(&(n as i16).to_le_bytes());
    for &x in xs {
        out.extend_from_slice(&x.to_le_bytes());
    }
    for &y in ys {
        out.extend_from_slice(&y.to_le_bytes());
    }
    out.extend_from_slice(&(n as i32).to_le_bytes());
    for &h in next_hop {
        out.extend_from_slice(&h.to_le_bytes());
    }
    out
}

#[test]
fn test_extracted_map_parse_column_major_rle_and_errors() {
    // 2x1 regions -> width = 32, height = 32, total_cells = 1024.
    let bounds = MapRegionRect::new(10, 20, 11, 20);
    // Column-major:
    // - skip 3 blocked cells: (0,0), (0,1), (0,2)
    // - walkable (0,3) with val = 0
    // - skip 28 blocked cells: (0,4)..(0,31) -> finishes col 0 (idx = 32)
    // - skip 32 * 16 = 512 blocked cells: cols 1..16 (idx = 544, which is gx=17, gy=0)
    // - walkable (17,0) with val = 0x0015 (component_id=1, flags=5)
    // - walkable (17,1) with val = 0x0020
    // - skip remaining 1024 - 546 = 478 blocked cells
    let tokens = [-3i16, 0, -28, -512, 0x0015, 0x0020, -478];
    let graph = encode_region_graph(&[17, 17], &[0, 1], &[0, 1, 0, 1]);
    let bytes = encode_extracted_map(7, bounds, &tokens, &graph);

    let parsed = ExtractedMap::parse(&bytes).expect("valid RLE extracted map should parse");
    assert_eq!(parsed.budget_scale, 7);
    assert_eq!(parsed.bounds, bounds);
    assert_eq!(parsed.width, 32);
    assert_eq!(parsed.height, 32);
    assert_eq!(parsed.walkable.len(), 1024);

    let h = parsed.height as usize;
    assert!(!parsed.walkable[0]);
    assert!(parsed.walkable[3]); // (gx=0, gy=3)
    assert!(!parsed.walkable[3 * h]); // (gx=3, gy=0) must be blocked (proves column-major, not row-major)
    assert!(parsed.walkable[17 * h]); // (gx=17, gy=0)
    assert!(parsed.walkable[17 * h + 1]); // (gx=17, gy=1)
    assert!(!parsed.walkable[17 * h + 2]);
    assert_eq!(parsed.walkable.iter().filter(|&&w| w).count(), 3);
    assert_eq!(parsed.cell_region_id(17, 0), 1);
    assert_eq!(parsed.cell_weight(17, 0), 0x25);
    assert_eq!(parsed.cell_region_id(17, 1), 2);
    assert_eq!(parsed.cell_weight(17, 1), 0x20);
    assert_eq!(parsed.next_hop_region(1, 2), Some(2));
    assert_eq!(parsed.region_centroid(2), Some((17, 1)));

    let mut with_extra_byte = bytes.clone();
    with_extra_byte.push(0xFF);
    assert!(matches!(
        ExtractedMap::parse(&with_extra_byte),
        Err(NavError::InvalidExtractedMap(_))
    ));
    assert!(matches!(
        ExtractedMap::parse(&bytes[..bytes.len() - 1]),
        Err(NavError::InvalidExtractedMap(_))
    ));

    // Header shorter than 20 bytes -> InvalidExtractedMap
    assert!(matches!(
        ExtractedMap::parse(&bytes[..19]),
        Err(NavError::InvalidExtractedMap(_))
    ));

    // Inverted bounds -> InvalidBounds
    let bad_bounds = encode_extracted_map(1, MapRegionRect::new(12, 20, 10, 20), &[], &[]);
    assert_eq!(
        ExtractedMap::parse(&bad_bounds),
        Err(NavError::InvalidBounds {
            left: 12,
            top: 20,
            right: 10,
            bottom: 20,
        })
    );

    // Truncated RLE stream -> InvalidExtractedMap
    let truncated = encode_extracted_map(1, bounds, &[-3, 0, -28], &[]);
    assert!(matches!(
        ExtractedMap::parse(&truncated),
        Err(NavError::InvalidExtractedMap(_))
    ));
}

#[test]
fn test_obstacle_grid_from_extracted_map_and_overlay_region() {
    let bounds = MapRegionRect::new(10, 20, 11, 20);
    // Mark (gx=0, gy=3) in region (10,20) and (gx=17, gy=0) -> region (11,20) local (1,0) walkable.
    let tokens = [-3i16, 0, -28, -512, 1, -479];
    let bytes = encode_extracted_map(1, bounds, &tokens, &encode_region_graph(&[], &[], &[]));
    let extracted = ExtractedMap::parse(&bytes).expect("parse extracted map");

    let mut grid = ObstacleGrid::from_extracted_map(&extracted);
    assert_eq!(grid.bounds(), Some(bounds));
    assert_eq!(grid.loaded_region_count(), 2);

    let reg_left = RegionCoord::new(10, 20);
    let reg_right = RegionCoord::new(11, 20);

    // Walkable -> 0x00 (Clear); Blocked -> 0x11 (Full Normal)
    assert_eq!(grid.get_raw_cell(reg_left, 0, 3), Some(0x00));
    assert_eq!(grid.get_cell_barrier(reg_left, 0, 3), BarrierResult::Clear);
    assert_eq!(grid.get_raw_cell(reg_left, 0, 0), Some(0x11));
    assert_eq!(
        grid.get_cell_barrier(reg_left, 0, 0),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );
    assert_eq!(grid.get_raw_cell(reg_right, 1, 0), Some(0x00));
    assert_eq!(grid.get_raw_cell(reg_right, 0, 0), Some(0x11));

    // Overlay streamed Region_C.dat onto reg_left: triangle LeftTop Jump (0x23) at (0,0) and clear (0,1).
    let mut streamed = RegionData::empty(reg_left);
    streamed.obstacles[0][0] = 0x23;
    streamed.obstacles[0][1] = 0x00;
    grid.overlay_region(&streamed);

    assert_eq!(grid.get_raw_cell(reg_left, 0, 0), Some(0x23));
    assert_eq!(
        grid.get_barrier_min(reg_left, 0, 0, 0, 0),
        ObstacleKind::Jump
    );
    assert_eq!(
        grid.get_barrier_min(reg_left, 0, 0, 31, 31),
        ObstacleKind::None
    );
    assert_eq!(grid.get_cell_barrier(reg_left, 0, 1), BarrierResult::Clear);

    // Non-overlaid region retains ExtractedMap cells.
    assert_eq!(grid.get_raw_cell(reg_right, 1, 0), Some(0x00));
    assert_eq!(grid.get_raw_cell(reg_right, 0, 0), Some(0x11));
}

#[test]
fn test_real_asset_extracted_map_parse_and_fullmap_astar() {
    if !Path::new(MAPS_PAK_PATH).exists() {
        eprintln!("Skipping real-asset test: {MAPS_PAK_PATH} not found");
        return;
    }

    let pak = PakArchive::open(MAPS_PAK_PATH).expect("open maps.pak");
    for map_id in [100u32, 200u32] {
        let path = format!(r"\maps\extracted_maps\Extracted_Map_{map_id}.map");
        let raw = pak
            .read_file(&path)
            .unwrap_or_else(|e| panic!("read {path}: {e}"));
        let parsed = ExtractedMap::parse(&raw).unwrap_or_else(|e| panic!("parse {path}: {e}"));
        let walkable_count = parsed.walkable.iter().filter(|&&w| w).count();
        assert!(
            walkable_count > 0 && walkable_count < parsed.walkable.len(),
            "Map {map_id} should have both walkable and blocked cells, got {walkable_count}/{}",
            parsed.walkable.len()
        );

        let grid = ObstacleGrid::from_extracted_map(&parsed);
        let expected_regions =
            (parsed.bounds.region_width() * parsed.bounds.region_height()) as usize;
        assert_eq!(grid.loaded_region_count(), expected_regions);

        // Cross-check Map 100 bounds and column-major walkability against real .wor and Region_C.dat.
        if map_id == 100 {
            let raw_map_list = pak
                .read_file(r"\maps\map_list.ini")
                .expect("read map_list.ini");
            let map_list = MapList::parse(&raw_map_list).expect("parse map_list.ini");
            let qz = map_list.get(100).expect("Map 100 Quanzhou");
            let mut vfs = VirtualFileSystem::default();
            vfs.add_package(PakArchive::open(MAPS_PAK_PATH).expect("open maps.pak for vfs"));
            let mut active_grid =
                ActiveRegionGrid::open_map(&vfs, qz).expect("open ActiveRegionGrid");
            let wor_bounds = ObstacleGrid::from_wor(active_grid.wor()).bounds();
            assert_eq!(
                Some(parsed.bounds),
                wor_bounds,
                "Extracted_Map_100 bounds should match Map 100 .wor bounds"
            );

            let focus = WorldMpsCoord::new(90 * 512 + 100, 92 * 1024 + 200, 0);
            active_grid.update_focus(&vfs, focus).expect("update_focus");

            let mut total = 0usize;
            let mut matched = 0usize;
            for region in active_grid.active_regions() {
                for cx in 0..REGION_CELL_WIDTH {
                    for cy in 0..REGION_CELL_HEIGHT {
                        let raw_cell = region.obstacles[cx as usize][cy as usize];
                        let region_clear = raw_cell == 0;
                        let extracted_clear =
                            grid.get_cell_barrier(region.coord, cx, cy) == BarrierResult::Clear;
                        total += 1;
                        if region_clear == extracted_clear {
                            matched += 1;
                        }
                    }
                }
            }
            // ExtractedMap collapses sub-cell triangles and non-normal obstacles to 1-bit walkability (~92% exact parity).
            assert!(
                total > 0 && matched * 100 / total >= 90,
                "Map 100 ExtractedMap column-major layout should align with Region_C.dat ({matched}/{total} cells matched)"
            );
        }

        // Verify A* with default config finds a multi-region path between two distinct reachable cells.
        if map_id == 200 {
            let w = parsed.width as usize;
            let h = parsed.height as usize;
            let mut visited = vec![false; w * h];
            let mut pair = None;

            'search: for sx in (w / 4)..(3 * w / 4) {
                for sy in (h / 4)..(3 * h / 4) {
                    let seed_idx = sx * h + sy;
                    if !parsed.walkable[seed_idx] || visited[seed_idx] {
                        continue;
                    }
                    let start = CellCoord::new(sx as i32, sy as i32);
                    let mut queue = VecDeque::new();
                    visited[seed_idx] = true;
                    queue.push_back((sx, sy));

                    while let Some((cx, cy)) = queue.pop_front() {
                        let dist = (cx as i32 - start.gx).abs() + (cy as i32 - start.gy).abs();
                        let cross_region = (cx as i32 / REGION_CELL_WIDTH)
                            != (start.gx / REGION_CELL_WIDTH)
                            && (cy as i32 / REGION_CELL_HEIGHT) != (start.gy / REGION_CELL_HEIGHT);
                        if dist >= 80 && cross_region {
                            pair = Some((start, CellCoord::new(cx as i32, cy as i32)));
                            break 'search;
                        }
                        for (dx, dy) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1)] {
                            let nx = cx as isize + dx;
                            let ny = cy as isize + dy;
                            if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize {
                                continue;
                            }
                            let nidx = (nx as usize) * h + (ny as usize);
                            if parsed.walkable[nidx] && !visited[nidx] {
                                visited[nidx] = true;
                                queue.push_back((nx as usize, ny as usize));
                            }
                        }
                    }
                }
            }

            let (start, goal) = pair.expect("find two distant reachable walkable cells on Map 200");
            assert_ne!(start, goal);

            let mut pf = AStarPathfinder::new();
            let res = pf
                .find_path(&grid, start, goal)
                .expect("A* should find multi-region path on Map 200");
            assert_eq!(res.clamped_start, start);
            assert_eq!(res.clamped_goal, goal);
            assert_eq!(res.waypoints.first().copied(), Some(start));
            assert_eq!(res.waypoints.last().copied(), Some(goal));
            assert!(
                res.waypoints.len() > 1,
                "expected multi-waypoint path, got {}",
                res.waypoints.len()
            );
            assert!(
                res.expansions > 0,
                "expected A* to expand nodes, got 0 expansions"
            );
        }
    }
}

#[test]
fn test_real_asset_extracted_map_region_graph_five_maps() {
    if !Path::new(MAPS_PAK_PATH).exists() {
        eprintln!("Skipping real-asset test: {MAPS_PAK_PATH} not found");
        return;
    }

    let pak = PakArchive::open(MAPS_PAK_PATH).expect("open maps.pak");
    for (map_id, expected_nodes) in [
        (100u32, 88usize),
        (150, 33),
        (200, 86),
        (300, 71),
        (350, 57),
    ] {
        let path = format!(r"\maps\extracted_maps\Extracted_Map_{map_id}.map");
        let raw = pak
            .read_file(&path)
            .unwrap_or_else(|e| panic!("read {path}: {e}"));
        let parsed = ExtractedMap::parse(&raw).unwrap_or_else(|e| panic!("parse {path}: {e}"));
        assert_eq!(parsed.region_count(), expected_nodes, "map {map_id}");
        assert_eq!(
            parsed.next_hop.len(),
            expected_nodes * expected_nodes,
            "map {map_id}"
        );
        assert!(parsed.region_centroid(1).is_some(), "map {map_id}");
        for gx in 0..parsed.width {
            for gy in 0..parsed.height {
                let idx = parsed.cell_index(gx, gy).unwrap();
                let w = parsed.cell_weight(gx, gy);
                if parsed.walkable[idx] {
                    assert!((0x20..=0x2f).contains(&w), "map {map_id} ({gx},{gy}) w={w}");
                } else {
                    assert_eq!(w, 0, "map {map_id} ({gx},{gy}) blocked weight");
                }
            }
        }
    }
}

#[test]
fn dynamic_obstacles_preserved_across_overlay_region_and_restored_on_clear() {
    let reg = RegionCoord::new(0, 0);
    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 0, 0));

    let make_wall_cells = || {
        let mut cells = [[0u8; 32]; 16];
        for (cy, cell) in cells[3].iter_mut().enumerate() {
            if cy != 7 {
                *cell = 0x11;
            }
        }
        cells[4][8] = 0x23;
        cells
    };

    grid.insert_raw_region(reg, make_wall_cells());

    let doorway_x = reg.left_mps() + 3 * CELL_MPS_SIZE + 8;
    let doorway_y = reg.top_mps() + 7 * CELL_MPS_SIZE + 8;
    let tri_x = reg.left_mps() + 4 * CELL_MPS_SIZE + 8;
    let tri_y = reg.top_mps() + 8 * CELL_MPS_SIZE + 8;

    grid.set_dynamic_obstacle(doorway_x, doorway_y, ObstacleKind::Normal)
        .expect("set dynamic obstacle on doorway");

    let mut fresh = RegionData::empty(reg);
    let wall_cells = make_wall_cells();
    for (cx, col) in wall_cells.iter().enumerate() {
        for (cy, &raw) in col.iter().enumerate() {
            fresh.obstacles[cx][cy] = i32::from(raw);
        }
    }
    grid.overlay_region(&fresh);

    assert_eq!(grid.get_raw_cell(reg, 3, 7), Some(0x11));
    assert_eq!(
        grid.get_cell_barrier(reg, 3, 7),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );
    let mut pf = AStarPathfinder::with_config(AStarConfig {
        max_expansions: 1024,
        clamp_radius: 0,
    });
    assert_eq!(
        pf.find_path(&grid, CellCoord::new(2, 7), CellCoord::new(5, 7)),
        Err(NavError::Unreachable)
    );

    grid.clear_dynamic_obstacle(doorway_x, doorway_y)
        .expect("clear dynamic obstacle on doorway");
    assert_eq!(grid.get_cell_barrier(reg, 3, 7), BarrierResult::Clear);
    assert!(pf
        .find_path(&grid, CellCoord::new(2, 7), CellCoord::new(5, 7))
        .is_ok());

    grid.set_dynamic_obstacle(tri_x, tri_y, ObstacleKind::Normal)
        .expect("set dynamic obstacle over static triangle");
    assert_eq!(grid.get_raw_cell(reg, 4, 8), Some(0x11));
    grid.clear_dynamic_obstacle(tri_x, tri_y)
        .expect("clear dynamic obstacle over static triangle");
    assert_eq!(grid.get_raw_cell(reg, 4, 8), Some(0x23));
}
