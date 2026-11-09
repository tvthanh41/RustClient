use jx2_render::coords::RegionCoord;

use crate::region::KRegion;

/// Computes the 9 `RegionCoord`s making up the 3x3 window centered at `center`.
///
/// Order:
/// - `[0]`: Center `(rx, ry)`
/// - `[1..=8]`: Surrounding 8 neighbors from `center.neighbors_8()`.
#[inline]
pub fn window_9_coords(center: RegionCoord) -> [RegionCoord; 9] {
    let n = center.neighbors_8();
    [center, n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7]]
}

/// Represents the client's current subworld map and the 3 x 3 (9-region) active window.
///
/// Replicates Kingsoft's `KSubWorld` (`m_Region[9]` array).
#[derive(Debug)]
pub struct KSubWorld {
    pub subworld_id: u32,
    pub weather: u8,
    pub center_region: Option<RegionCoord>,
    pub regions: [Option<KRegion>; 9],
}

impl KSubWorld {
    /// Creates a new subworld with the specified ID and an uninitialized 3x3 window.
    pub fn new(subworld_id: u32) -> Self {
        Self {
            subworld_id,
            weather: 0,
            center_region: None,
            regions: [None, None, None, None, None, None, None, None, None],
        }
    }

    /// Returns a reference to the region matching `coord`, if active in the 3x3 window.
    pub fn get_region(&self, coord: RegionCoord) -> Option<&KRegion> {
        self.regions
            .iter()
            .filter_map(|r| r.as_ref())
            .find(|r| r.id == coord)
    }

    /// Returns a mutable reference to the region matching `coord`, if active in the 3x3 window.
    pub fn get_region_mut(&mut self, coord: RegionCoord) -> Option<&mut KRegion> {
        self.regions
            .iter_mut()
            .filter_map(|r| r.as_mut())
            .find(|r| r.id == coord)
    }

    /// Checks if a region coordinate is currently within the active 3x3 window.
    #[inline]
    pub fn is_region_active(&self, coord: RegionCoord) -> bool {
        self.get_region(coord).is_some()
    }

    /// Recenters the 3 x 3 active region window around `new_center`.
    ///
    /// Preserves overlapping regions (up to 6 during a 1-region shift).
    /// Creates new `KRegion` instances for newly entered coordinates.
    /// Returns any old `KRegion`s that scrolled outside the 3x3 window (so their entities can be pruned).
    pub fn recenter_window(&mut self, new_center: RegionCoord) -> Vec<KRegion> {
        if self.center_region == Some(new_center) {
            return Vec::new();
        }

        let new_coords = window_9_coords(new_center);
        let mut old_regions = std::mem::take(&mut self.regions);
        let mut next_regions: [Option<KRegion>; 9] = Default::default();

        for (slot, &target_coord) in new_coords.iter().enumerate() {
            // Check if target_coord was already loaded in old_regions
            if let Some(pos) = old_regions
                .iter()
                .position(|r| r.as_ref().is_some_and(|reg| reg.id == target_coord))
            {
                // Preserve existing region (preserving its entities and npc_ref counts)
                next_regions[slot] = old_regions[pos].take();
            } else {
                // Newly entered region
                next_regions[slot] = Some(KRegion::new(target_coord));
            }
        }

        self.regions = next_regions;
        self.center_region = Some(new_center);

        // Any remaining regions in old_regions have scrolled out of bounds
        old_regions.into_iter().flatten().collect()
    }
}
