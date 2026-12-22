use std::path::PathBuf;

use jx2_data::load_tab_from_vfs;
use jx2_nav::{
    cell_to_mps_center, AStarPathfinder, AutoMoveAction, AutoMoveController, AutoMoveState,
    CellCoord, CrossMapAdvance, CrossMapPlan, MapRegionRect, MapTrafficKind, ObstacleGrid,
    PathLimitDecision, PlayerTravelContext, WorldPathEdgeKind, WorldPathGraph, WorldSearchCatalog,
    WORLD_PATH_INFO_PATH, WORLD_PATH_LIMITS_PATH,
};
use jx2_render::coords::{RegionCoord, REGION_CELL_HEIGHT, REGION_CELL_WIDTH};
use jx2_vfs::{hash_file_name, FindFileMode, Vfs};

const REAL_DATA_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data";

fn open_real_settings_vfs() -> Option<Vfs> {
    let dir = PathBuf::from(REAL_DATA_DIR);
    let pak_path = dir.join("settings_c.pak");
    if !pak_path.exists() {
        eprintln!("Skipping real PAK test: {} not found", pak_path.display());
        return None;
    }
    let mut vfs = Vfs::new(&dir, FindFileMode::PakFirst);
    vfs.load_package(&pak_path)
        .expect("load settings_c.pak into Vfs");
    Some(vfs)
}

const FIXTURE_INFO_TSV: &str = concat!(
    "SourceMapId\tSourceMapString\tTargetMapId\tTargetMapString\tType\tSourceScriptFile\tScrollType\tNpcName_0\tPosition_0\tNpcName_1\tPosition_1\tSelIndexs_0\tSelIndexs_1\tSelIndexs_2\n",
    "100\tQuanzhou\t200\tBianjing\t3\t\\script\\trap\\100_to_200.lua\t\t\t150;200\t\t\t\t\t\n",
    "200\tBianjing\t300\tChengdu\t2\t\\script\\npc\\wagoner.lua\t\tWagoner East\t160;180\tWagoner West\t140;180\t1;2;\t\t\n",
    "200\tBianjing\t300\tChengdu\t1\t\\script\\npc\\faction_guide.lua\t\tFaction Guide\t170;190\t\t\t\t3;1\t4\n",
    "\t\t400\tXiangyang\t5\t\t1;5;1\t\t\t\t\t\t\t\n",
    "\t\t300\tChengdu\t4\t\t\t\t120;130\t\t\t2;3\t\t\n",
    "300\tChengdu\t400\tXiangyang\t3\t\\script\\trap\\300_to_400.lua\t\t\t180;220\t\t\t\t\t\n",
);

const FIXTURE_LIMITS_TSV: &str = concat!(
    "ScriptFiles\tTargetMapIds\tTargetMapString\tLimit_0\tLimit_1\n",
    "\\script\\trap\\100_to_200.lua\t200\tBianjing\t9;-1\t99;0\n",
    "\\script\\npc\\wagoner.lua\t300\tChengdu\t14;-1\t99;300\n",
    "\\script\\trap\\300_to_400.lua\t400\tXiangyang\t99;500\t\n",
);

#[test]
fn parses_real_settings_c_pak_world_path_tables_without_dropping_chains_or_scrolls() {
    assert_eq!(hash_file_name(WORLD_PATH_INFO_PATH), 0xa4c9_dd8c);
    assert_eq!(hash_file_name(WORLD_PATH_LIMITS_PATH), 0x98c6_56ee);

    let Some(vfs) = open_real_settings_vfs() else {
        return;
    };

    let raw_info = load_tab_from_vfs(&vfs, WORLD_PATH_INFO_PATH)
        .expect("load raw WorldPathInfo.txt from settings_c.pak");

    let mut raw_type_counts = [0usize; 6];
    for row in 0..raw_info.row_count() {
        if let Some(ty) = raw_info.get_int_by_name(row, "Type") {
            if (1..=5).contains(&ty) {
                raw_type_counts[ty as usize] += 1;
            }
        }
    }

    let graph = WorldPathGraph::from_vfs(&vfs).expect("parse WorldPathGraph from settings_c.pak");

    let mut parsed_type_counts = [0usize; 6];
    let mut faction_npc_with_chains = 0usize;
    let mut npc_with_chains = 0usize;
    let mut matched_paid_at_lv40 = 0usize;
    let mut matched_blocked_at_lv10 = 0usize;

    for map_id in 0..=u16::MAX {
        for edge in graph.edges_from(map_id) {
            parsed_type_counts[edge.kind.type_id() as usize] += 1;
            match &edge.kind {
                WorldPathEdgeKind::FactionNpc { sel_chains, .. }
                    if sel_chains.iter().any(|c| !c.is_empty()) =>
                {
                    faction_npc_with_chains += 1;
                }
                WorldPathEdgeKind::Npc { sel_chains, .. }
                    if sel_chains.iter().any(|c| !c.is_empty()) =>
                {
                    npc_with_chains += 1;
                }
                _ => {}
            }
            if let Some(script) = edge.kind.source_script_file() {
                if graph.evaluate_limit(script, edge.target_map_id, 10)
                    == PathLimitDecision::Blocked
                {
                    matched_blocked_at_lv10 += 1;
                }
                if let PathLimitDecision::Allowed { copper_cost } =
                    graph.evaluate_limit(script, edge.target_map_id, 40)
                {
                    if copper_cost > 0 {
                        matched_paid_at_lv40 += 1;
                    }
                }
            }
        }
    }
    parsed_type_counts[4] = graph.rapid_edges().len();
    parsed_type_counts[5] = graph.scroll_edges().len();

    assert!(graph.map_edge_count() > 200);
    assert_eq!(graph.limit_entry_count(), 92);
    for edge_type in 1..=5 {
        assert_eq!(
            parsed_type_counts[edge_type], raw_type_counts[edge_type],
            "Type {edge_type} rows must not be silently dropped"
        );
    }
    assert_eq!(faction_npc_with_chains, parsed_type_counts[1]);
    assert_eq!(npc_with_chains, parsed_type_counts[2]);
    assert!(
        matched_blocked_at_lv10 > 0,
        "expected real WorldPathLimits to block low-level routes"
    );
    assert!(
        matched_paid_at_lv40 > 40,
        "expected real WorldPathLimits (including comma-separated row 0) to apply fares at level 40"
    );
    assert!(
        graph
            .scroll_edges()
            .iter()
            .any(|e| e.kind.scroll_gdp() == Some((1, 5, 1))),
        "expected town-portal scroll (1, 5, 1) in real WorldPathInfo.txt"
    );

    // Real cross-map route from Quanzhou (100) to Chengdu (300) and faction map Shaolin (204).
    let ctx = PlayerTravelContext {
        level: 40,
        faction: 1,
        silver: 100_000,
        available_scrolls: vec![],
        allow_paid: true,
        allow_rapid: false,
    };
    let to_chengdu = graph
        .plan_route(100, 300, &ctx)
        .expect("real graph route 100 -> 300");
    assert!(!to_chengdu.is_empty());
    assert_eq!(to_chengdu.first().unwrap().from_map_id, 100);
    assert_eq!(to_chengdu.last().unwrap().to_map_id, 300);

    let to_shaolin = graph
        .plan_route(100, 204, &ctx)
        .expect("real graph route 100 -> 204 (Shaolin)");
    assert_eq!(to_shaolin.len(), 1);
    assert_eq!(to_shaolin[0].copper_cost, 500);
    assert!(matches!(
        to_shaolin[0].kind,
        WorldPathEdgeKind::FactionNpc { .. }
    ));
}

#[test]
fn deterministic_fixture_parses_all_five_edge_kinds_and_limit_tiers() {
    let graph = WorldPathGraph::parse(FIXTURE_INFO_TSV, Some(FIXTURE_LIMITS_TSV))
        .expect("parse fixture graph");

    assert_eq!(graph.edges_from(100).len(), 1);
    assert_eq!(graph.edges_from(200).len(), 2);
    assert_eq!(graph.edges_from(300).len(), 1);
    assert_eq!(graph.rapid_edges().len(), 1);
    assert_eq!(graph.scroll_edges().len(), 1);
    assert_eq!(graph.limit_entry_count(), 3);

    let npc_edge = graph
        .edges_from(200)
        .iter()
        .find(|e| matches!(e.kind, WorldPathEdgeKind::Npc { .. }))
        .expect("Npc edge from 200");
    match &npc_edge.kind {
        WorldPathEdgeKind::Npc {
            npc_positions,
            sel_chains,
            source_script_file,
        } => {
            assert_eq!(
                npc_positions,
                &vec![
                    ("Wagoner East".to_string(), (160, 180)),
                    ("Wagoner West".to_string(), (140, 180)),
                ]
            );
            assert_eq!(sel_chains, &vec![vec![1, 2]]);
            assert_eq!(source_script_file, r"\script\npc\wagoner.lua");
        }
        other => panic!("unexpected edge kind: {other:?}"),
    }

    let faction_edge = graph
        .edges_from(200)
        .iter()
        .find(|e| matches!(e.kind, WorldPathEdgeKind::FactionNpc { .. }))
        .expect("FactionNpc edge from 200");
    assert_eq!(faction_edge.kind.sel_chain_for_faction(0), None);
    assert_eq!(
        faction_edge.kind.sel_chain_for_faction(1),
        Some([3, 1].as_slice())
    );
    assert_eq!(
        faction_edge.kind.sel_chain_for_faction(2),
        Some([4].as_slice())
    );

    assert_eq!(
        graph.scroll_edges()[0].kind,
        WorldPathEdgeKind::Scroll {
            scroll_gdp: (1, 5, 1)
        }
    );

    assert_eq!(
        graph.evaluate_limit(r"\script\npc\wagoner.lua", 300, 14),
        PathLimitDecision::Blocked
    );
    assert_eq!(
        graph.evaluate_limit(r"\script\npc\wagoner.lua", 300, 15),
        PathLimitDecision::Allowed { copper_cost: 300 }
    );
    assert_eq!(
        graph.evaluate_limit(r"\script\npc\wagoner.lua", 300, 100),
        PathLimitDecision::Allowed { copper_cost: 0 }
    );
    assert_eq!(
        graph.evaluate_limit("/SCRIPT/NPC/WAGONER.LUA", 300, 20),
        PathLimitDecision::Allowed { copper_cost: 300 }
    );
}

#[test]
fn limits_filter_blocks_ineligible_level_insufficient_silver_and_missing_scrolls() {
    let graph = WorldPathGraph::parse(FIXTURE_INFO_TSV, Some(FIXTURE_LIMITS_TSV))
        .expect("parse fixture graph");

    // 1. Level 9 is blocked on 100 -> 200 trap (Limit_0 = 9;-1).
    let low_level = PlayerTravelContext {
        level: 9,
        faction: 0,
        silver: 10_000,
        available_scrolls: vec![],
        allow_paid: true,
        allow_rapid: false,
    };
    assert_eq!(graph.plan_route(100, 200, &low_level), None);

    // 2. Level 14 passes 100 -> 200 trap, but is blocked on 200 -> 300 Npc (Limit_0 = 14;-1)
    //    and has faction 0 (no FactionNpc chain).
    let mid_level_no_faction = PlayerTravelContext {
        level: 14,
        faction: 0,
        silver: 10_000,
        available_scrolls: vec![],
        allow_paid: true,
        allow_rapid: false,
    };
    assert!(graph.plan_route(100, 200, &mid_level_no_faction).is_some());
    assert_eq!(graph.plan_route(100, 300, &mid_level_no_faction), None);

    // 3. Level 20 with 299 copper cannot pay the 300 copper Npc fare on 200 -> 300.
    let poor_player = PlayerTravelContext {
        level: 20,
        faction: 0,
        silver: 299,
        available_scrolls: vec![],
        allow_paid: true,
        allow_rapid: false,
    };
    assert_eq!(graph.plan_route(100, 300, &poor_player), None);

    // 4. Level 20 with 500 copper can pay 300 (200 -> 300), but not 300 + 500 = 800 to reach 400
    //    without the WayOutScroll (1, 5, 1).
    let half_funded = PlayerTravelContext {
        level: 20,
        faction: 0,
        silver: 500,
        available_scrolls: vec![],
        allow_paid: true,
        allow_rapid: false,
    };
    assert!(graph.plan_route(100, 300, &half_funded).is_some());
    assert_eq!(graph.plan_route(100, 400, &half_funded), None);

    // 5. Wrong scroll G;D;P does not unlock Scroll edge to 400.
    let wrong_scroll = PlayerTravelContext {
        available_scrolls: vec![(1, 5, 2)],
        ..half_funded
    };
    assert_eq!(graph.plan_route(100, 400, &wrong_scroll), None);

    // 6. Free-only mode (allow_paid = false) blocks 300-copper Npc edge even with plenty of silver.
    let free_only = PlayerTravelContext {
        level: 20,
        faction: 0,
        silver: 10_000,
        available_scrolls: vec![],
        allow_paid: false,
        allow_rapid: false,
    };
    assert_eq!(graph.plan_route(100, 300, &free_only), None);

    // 7. Enabling allow_rapid unlocks Type 4 global Rapid edge to 300.
    let with_rapid = PlayerTravelContext {
        allow_rapid: true,
        ..free_only
    };
    let rapid_route = graph
        .plan_route(100, 300, &with_rapid)
        .expect("Rapid edge should connect 100 -> 300");
    assert_eq!(rapid_route.len(), 1);
    assert!(matches!(
        rapid_route[0].kind,
        WorldPathEdgeKind::Rapid {
            src_cell: (120, 130),
            ..
        }
    ));
}

#[test]
fn multi_hop_planner_selects_trap_npc_scroll_and_budget_fallback_routes() {
    let info_tsv = concat!(
        "SourceMapId\tTargetMapId\tType\tSourceScriptFile\tScrollType\tNpcName_0\tPosition_0\tSelIndexs_0\n",
        "100\t200\t3\t\\script\\trap\\100_200.lua\t\t\t150;200\t\n",
        "200\t300\t2\t\\script\\npc\\200_300.lua\t\tCourier\t160;180\t1;2;\n",
        // Alternative free 2-hop detour 200 -> 250 -> 300 to verify cumulative budget fallback
        "200\t250\t3\t\\script\\trap\\200_250.lua\t\t\t120;140\t\n",
        "250\t300\t3\t\\script\\trap\\250_300.lua\t\t\t130;150\t\n",
        "300\t400\t3\t\\script\\trap\\300_400.lua\t\t\t190;210\t\n",
        "\t400\t5\t\t1;5;1\t\t\t\n",
        "400\t500\t3\t\\script\\trap\\400_500.lua\t\t\t110;120\t\n",
    );
    let limits_tsv = concat!(
        "ScriptFiles\tTargetMapIds\tLimit_0\n",
        "\\script\\npc\\200_300.lua\t300\t99;200\n",
        "\\script\\trap\\300_400.lua\t400\t99;500\n",
    );

    let graph = WorldPathGraph::parse(info_tsv, Some(limits_tsv)).expect("parse chain graph");

    // Rich player without scroll takes shortest 3-hop path: Trap (100->200) -> Npc (200->300) -> Trap (300->400).
    let rich_no_scroll = PlayerTravelContext {
        level: 30,
        faction: 0,
        silver: 1_000,
        available_scrolls: vec![],
        allow_paid: true,
        allow_rapid: false,
    };
    let trap_npc_trap = graph
        .plan_route(100, 400, &rich_no_scroll)
        .expect("3-hop Trap -> Npc -> Trap route");
    assert_eq!(trap_npc_trap.len(), 3);
    assert!(matches!(
        trap_npc_trap[0].kind,
        WorldPathEdgeKind::Trap {
            src_cell: (150, 200),
            ..
        }
    ));
    assert_eq!(trap_npc_trap[1].copper_cost, 200);
    assert_eq!(
        trap_npc_trap[1].kind.sel_chain_for_faction(0),
        Some([1, 2].as_slice())
    );
    assert_eq!(trap_npc_trap[2].copper_cost, 500);

    // Budget-constrained player (silver = 500) cannot afford 200 + 500 = 700,
    // so Pareto Dijkstra finds the 4-hop free detour 100->200->250->300 plus paid 300->400 (500 copper).
    let budget_player = PlayerTravelContext {
        silver: 500,
        ..rich_no_scroll
    };
    let detour = graph
        .plan_route(100, 400, &budget_player)
        .expect("budget fallback route via free 200->250->300 detour");
    assert_eq!(detour.len(), 4);
    assert_eq!(
        detour.iter().map(|h| h.to_map_id).collect::<Vec<_>>(),
        vec![200, 250, 300, 400]
    );
    assert_eq!(detour.iter().map(|h| h.copper_cost).sum::<u32>(), 500);

    // With scroll (1, 5, 1): 100 -> 400 (Scroll) -> 500 (Trap) in 2 hops, 0 copper.
    let with_scroll = PlayerTravelContext {
        available_scrolls: vec![(1, 5, 1)],
        silver: 0,
        ..rich_no_scroll
    };
    let scroll_then_trap = graph
        .plan_route(100, 500, &with_scroll)
        .expect("2-hop Scroll -> Trap route");
    assert_eq!(scroll_then_trap.len(), 2);
    assert_eq!(
        scroll_then_trap[0].kind,
        WorldPathEdgeKind::Scroll {
            scroll_gdp: (1, 5, 1)
        }
    );
    assert_eq!(scroll_then_trap[1].from_map_id, 400);
    assert_eq!(scroll_then_trap[1].to_map_id, 500);

    // Same-map query yields 0 hops.
    assert_eq!(graph.plan_route(100, 100, &with_scroll), Some(vec![]));
}

fn build_open_grid(bounds: MapRegionRect) -> ObstacleGrid {
    let mut grid = ObstacleGrid::with_bounds(bounds);
    let empty = [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize];
    for ry in bounds.top..=bounds.bottom {
        for rx in bounds.left..=bounds.right {
            grid.insert_raw_region(RegionCoord::new(rx, ry), empty);
        }
    }
    grid
}

#[test]
fn automove_controller_tracks_and_advances_cross_map_plan() {
    let graph = WorldPathGraph::parse(FIXTURE_INFO_TSV, Some(FIXTURE_LIMITS_TSV))
        .expect("parse fixture graph");
    let ctx = PlayerTravelContext {
        level: 30,
        faction: 1,
        silver: 1_000,
        available_scrolls: vec![],
        allow_paid: true,
        allow_rapid: false,
    };
    let hops = graph
        .plan_route(100, 300, &ctx)
        .expect("route 100 -> 200 -> 300");
    assert_eq!(hops.len(), 2);

    let bounds = MapRegionRect::new(0, 0, 0, 0);
    let grid = build_open_grid(bounds);
    let mut pathfinder = AStarPathfinder::new();
    let start_mps = cell_to_mps_center(bounds.left, bounds.top, CellCoord::new(2, 2));
    let leg_dest_mps = cell_to_mps_center(bounds.left, bounds.top, CellCoord::new(10, 10));

    let mut ctrl = AutoMoveController::new();
    ctrl.set_cross_map_plan(CrossMapPlan::new(hops, Some((51200, 102400))));

    let hop0 = ctrl
        .active_cross_map_hop(100)
        .expect("hop0 active on map 100");
    assert_eq!(hop0.to_map_id, 200);
    assert!(ctrl.active_cross_map_hop(200).is_none());

    // Start an active same-map leg on map 100 before transitioning to map 200.
    ctrl.start_to_mps(&grid, &mut pathfinder, start_mps, leg_dest_mps)
        .expect("start same-map leg on map 100");
    assert_eq!(ctrl.state(), AutoMoveState::Moving);
    assert!(ctrl.current_target_mps().is_some());
    assert!(!ctrl.remaining_waypoints().is_empty());
    assert!(matches!(
        ctrl.advance_if_arrived(start_mps, 0),
        AutoMoveAction::MoveTo(_, _)
    ));

    assert_eq!(
        ctrl.advance_cross_map_on_map_change(200),
        Some(CrossMapAdvance::NextHop)
    );
    assert_eq!(ctrl.state(), AutoMoveState::Idle);
    assert!(!ctrl.is_active());
    assert!(ctrl.current_target_mps().is_none());
    assert!(ctrl.remaining_waypoints().is_empty());
    assert!(ctrl.active_chunk().is_empty());
    assert_eq!(ctrl.advance_if_arrived(start_mps, 0), AutoMoveAction::Idle);

    let hop1 = ctrl
        .active_cross_map_hop(200)
        .expect("hop1 active on map 200");
    assert_eq!(hop1.to_map_id, 300);

    // Start an active same-map leg on map 200 before arriving on final map 300.
    ctrl.start_to_mps(&grid, &mut pathfinder, start_mps, leg_dest_mps)
        .expect("start same-map leg on map 200");
    assert_eq!(ctrl.state(), AutoMoveState::Moving);
    assert!(ctrl.current_target_mps().is_some());
    assert!(!ctrl.remaining_waypoints().is_empty());
    assert!(matches!(
        ctrl.advance_if_arrived(start_mps, 0),
        AutoMoveAction::MoveTo(_, _)
    ));

    assert_eq!(
        ctrl.advance_cross_map_on_map_change(300),
        Some(CrossMapAdvance::ArrivedFinalMap {
            dest_mps: Some((51200, 102400))
        })
    );
    assert_eq!(ctrl.state(), AutoMoveState::Idle);
    assert!(!ctrl.is_active());
    assert!(ctrl.current_target_mps().is_none());
    assert!(ctrl.remaining_waypoints().is_empty());
    assert!(ctrl.active_chunk().is_empty());
    assert_eq!(ctrl.advance_if_arrived(start_mps, 0), AutoMoveAction::Idle);
    assert!(ctrl.cross_map_plan().is_none());

    // Unexpected map transition cancels active plan and active same-map leg immediately.
    let hops_again = graph.plan_route(100, 300, &ctx).unwrap();
    ctrl.start_cross_map_plan(hops_again, Some((1000, 2000)));
    ctrl.start_to_mps(&grid, &mut pathfinder, start_mps, leg_dest_mps)
        .expect("start same-map leg before unexpected map");
    assert_eq!(
        ctrl.advance_cross_map_on_map_change(999),
        Some(CrossMapAdvance::UnexpectedMap)
    );
    assert!(ctrl.cross_map_plan().is_none());
    assert_eq!(ctrl.state(), AutoMoveState::Cancelled);
    assert!(ctrl.current_target_mps().is_none());
    assert!(ctrl.remaining_waypoints().is_empty());

    // Map-only plan (no final MPS coordinate) arrives with `dest_mps: None`.
    let hops_map_only = graph.plan_route(100, 200, &ctx).unwrap();
    ctrl.start_cross_map_plan(hops_map_only, None);
    assert_eq!(
        ctrl.advance_cross_map_on_map_change(200),
        Some(CrossMapAdvance::ArrivedFinalMap { dest_mps: None })
    );
    assert_eq!(ctrl.state(), AutoMoveState::Idle);
    assert!(ctrl.cross_map_plan().is_none());
}

#[test]
fn world_search_catalog_parses_map_npc_and_traffic_inis_and_queries() {
    let mut catalog = WorldSearchCatalog::default();
    catalog.parse_map_search_bytes(
        b"[Main]\r\n\
          1id=100\r\n\
          1cn=Tuy\xEAn Ch\xE2u\r\n\
          1py=qz\r\n\
          2id=300\r\n\
          2cn=Th\xE0nh \xC4\x90\xF4\r\n\
          2py=cd\r\n",
    );
    catalog.parse_npc_search_bytes(
        b"[100]\r\n\
          1cn=D\xC3\xA3 T\xE1\xBA\xA9u\r\n\
          1py=ys\r\n\
          1pos=1447,2800\r\n\
          [300]\r\n\
          1cn=Weapon Merchant\r\n\
          1py=wqdlb\r\n\
          1pos=1386,3002\r\n",
    );
    catalog.parse_map_traffic_bytes(
        b"[300]\r\n\
          1_Type=0\r\n\
          1_Point=227,228\r\n\
          1_TargetPoint=500,500\r\n\
          1_Index=301\r\n\
          2_Type=1\r\n\
          2_Point=227,223\r\n\
          2_Content=West Chengdu\r\n\
          3_Type=2\r\n\
          3_Point=230,240\r\n\
          3_Content=\\spr\\Ui3\\map\\flag.spr\r\n",
    );

    assert_eq!(catalog.map_count(), 2);
    assert_eq!(catalog.npc_count(), 2);
    assert_eq!(catalog.traffic_count(), 3);

    assert_eq!(catalog.search_maps("cd").len(), 1);
    assert_eq!(catalog.search_maps("cd")[0].map_id, 300);
    assert_eq!(catalog.map_by_id(100).unwrap().pinyin, "qz");

    assert_eq!(catalog.search_npcs(Some(100), "ys").len(), 1);
    assert_eq!(catalog.search_npcs(Some(100), "ys")[0].cell, (1447, 2800));
    assert_eq!(catalog.search_npcs(None, "merchant").len(), 1);

    let traffic = catalog.traffic_for_map(300);
    assert_eq!(traffic.len(), 3);
    assert_eq!(
        traffic[0].kind,
        MapTrafficKind::Portal {
            target_point: (500, 500),
            target_map_id: 301,
        }
    );
    assert_eq!(
        traffic[1].kind,
        MapTrafficKind::Label {
            content: "West Chengdu".to_string(),
        }
    );
    assert_eq!(
        traffic[2].kind,
        MapTrafficKind::Sprite {
            path: r"\spr\Ui3\map\flag.spr".to_string(),
        }
    );
}

#[test]
fn real_settings_pak_loads_search_and_traffic_configs() {
    let dir = PathBuf::from(REAL_DATA_DIR);
    let mut vfs = Vfs::new(&dir, FindFileMode::PakFirst);
    for pak in ["update_c.pak", "settings_c.pak", "settings.pak"] {
        let p = dir.join(pak);
        if p.exists() {
            let _ = vfs.load_package(&p);
        }
    }
    if !dir.join("settings.pak").exists() && !dir.join("settings_c.pak").exists() {
        return;
    }
    let catalog = WorldSearchCatalog::from_vfs(&vfs).expect("WorldSearchCatalog::from_vfs");
    assert!(
        catalog.map_count() > 0 || catalog.npc_count() > 0 || catalog.traffic_count() > 0,
        "expected at least one real search/traffic table from settings PAKs"
    );
    if catalog.traffic_count() > 0 {
        let sprite_count = (0..=u16::MAX)
            .flat_map(|id| catalog.traffic_for_map(id))
            .filter(|e| matches!(e.kind, MapTrafficKind::Sprite { .. }))
            .count();
        assert!(sprite_count > 0, "expected _Type=2 sprite traffic entries");
    }
}
