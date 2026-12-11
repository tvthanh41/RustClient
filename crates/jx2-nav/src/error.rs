use jx2_render::coords::RegionCoord;
use thiserror::Error;

/// Navigation and obstacle-grid error types.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NavError {
    /// Target region is out of map bounds or not loaded in the obstacle grid.
    #[error("region ({}, {}) is not loaded in ObstacleGrid", .0.rx, .0.ry)]
    RegionNotLoaded(RegionCoord),
    /// Grid-space pathfinding requires `MapRegionRect` bounds from `.wor`, but `ObstacleGrid::bounds()` is `None`.
    #[error("ObstacleGrid has no MapRegionRect bounds for grid-space pathfinding")]
    UnboundedGrid,
    /// Map region bounds have inverted extents (`right < left` or `bottom < top`) or overflow cell counts.
    #[error("invalid MapRegionRect bounds ({left}..={right}, {top}..={bottom})")]
    InvalidBounds {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    },
    /// Start cell is out of bounds or no walkable cell exists within `clamp_radius`.
    #[error("start cell ({gx}, {gy}) is out of bounds or blocked with no walkable neighbor")]
    StartBlocked { gx: i32, gy: i32 },
    /// Goal cell is out of bounds or no walkable cell exists within `clamp_radius`.
    #[error("goal cell ({gx}, {gy}) is out of bounds or blocked with no walkable neighbor")]
    GoalBlocked { gx: i32, gy: i32 },
    /// Open set exhausted with no walkable route between start and goal.
    #[error("no walkable path exists between start and goal")]
    Unreachable,
    /// A* reached `AStarConfig::max_expansions` before finding the goal.
    #[error("A* exceeded expansion limit ({limit})")]
    ExpansionLimitExceeded { limit: usize },
    /// `Extracted_Map_%d.map` buffer is truncated or contains invalid RLE data.
    #[error("invalid ExtractedMap data: {0}")]
    InvalidExtractedMap(String),
}
