//! `jx2-nav`: Obstacle grid, local avoidance, A* pathfinding, and position reconciliation.

pub mod astar;
pub mod error;
pub mod find_path;
pub mod obstacle;
pub mod trig;

pub use astar::{AStarConfig, AStarPathfinder, CellCoord, PathResult};
pub use error::NavError;
pub use find_path::{has_direct_los, FindPathStep, LocalPathFinder};
pub use obstacle::{BarrierResult, EntityOccupancyQuery, MapRegionRect, ObstacleGrid};
pub use trig::{dir64_cos_q10, dir64_from_delta, dir64_sin_q10, DIR64_COS_Q10, DIR64_SIN_Q10};
