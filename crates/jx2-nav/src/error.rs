use jx2_render::coords::RegionCoord;
use thiserror::Error;

/// Navigation and obstacle-grid error types.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NavError {
    /// Target region is out of map bounds or not loaded in the obstacle grid.
    #[error("region ({}, {}) is not loaded in ObstacleGrid", .0.rx, .0.ry)]
    RegionNotLoaded(RegionCoord),
}
