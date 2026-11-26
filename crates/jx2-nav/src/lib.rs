//! `jx2-nav`: Obstacle grid, local avoidance, A* pathfinding, and position reconciliation.

pub mod error;
pub mod obstacle;

pub use error::NavError;
pub use obstacle::{BarrierResult, EntityOccupancyQuery, MapRegionRect, ObstacleGrid};
