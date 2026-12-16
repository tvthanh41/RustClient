//! `jx2-nav`: Obstacle grid, local avoidance, A* pathfinding, and position reconciliation.

pub mod astar;
pub mod automove;
pub mod command_emitter;
pub mod error;
pub mod extracted_map;
pub mod find_path;
pub mod obstacle;
pub mod reconciler;
pub mod search;
pub mod smoother;
pub mod trig;
pub mod world_path;

pub use astar::{AStarConfig, AStarPathfinder, CellCoord, PathResult};
pub use automove::{
    AutoMoveAction, AutoMoveController, AutoMoveState, AUTOMOVE_ARRIVAL_DIST_MPS,
    AUTOMOVE_CHUNK_SIZE, DEFAULT_STUCK_CANCEL_TICKS,
};
pub use command_emitter::{
    MoveBlockReason, MoveEmitRequest, MovementCommandEmitter, DUPLICATE_TARGET_TOLERANCE_MPS,
    MOVE_CMD_DEBOUNCE_TICKS,
};
pub use error::NavError;
pub use extracted_map::ExtractedMap;
pub use find_path::{has_direct_los, FindPathStep, LocalPathFinder};
pub use obstacle::{BarrierResult, EntityOccupancyQuery, MapRegionRect, ObstacleGrid};
pub use reconciler::{
    ReconcileConfig, ReconcileEvent, ReconcileKind, VisualPositionReconciler,
    DEFAULT_RECONCILE_HALF_LIFE_MS, DEFAULT_RECONCILE_MAX_OFFSET_MPS,
    DEFAULT_RECONCILE_SNAP_EPSILON_MPS,
};
pub use search::{
    MapSearchEntry, MapTrafficEntry, MapTrafficKind, NpcSearchEntry, WorldSearchCatalog,
    MAP_SEARCH_PATH, MAP_TRAFFIC_PATH, NPC_SEARCH_PATH,
};
pub use smoother::{
    cell_to_mps_center, dda_line_of_sight, mps_to_grid_cell, smooth_path_los, LOS_LOOKAHEAD_STEPS,
};
pub use trig::{dir64_cos_q10, dir64_from_delta, dir64_sin_q10, DIR64_COS_Q10, DIR64_SIN_Q10};
pub use world_path::{
    CrossMapAdvance, CrossMapPlan, PathLimitDecision, PathLimitTier, PlayerTravelContext,
    WorldPathEdge, WorldPathEdgeKind, WorldPathGraph, WorldPathHop, WORLD_PATH_INFO_PATH,
    WORLD_PATH_LIMITS_PATH,
};
