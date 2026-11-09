use jx2_render::coords::RegionCoord;

use crate::entity::EntityKey;
use crate::region::{KRegion, DIR_EAST, DIR_NORTH, DIR_SOUTH, DIR_WEST};

/// Pool capacity replicating `KSubWorld::m_Region` (`15` slots allocated via `0x00554241`).
pub const POOL_SIZE: usize = 15;

/// Number of regions in the active 3x3 simulation window.
pub const ACTIVE_WINDOW_SIZE: usize = 9;

/// Computes the 9 `RegionCoord`s making up the 3x3 window centered at `center`.
///
/// Order:
/// - `[0]`: Center `(rx, ry)`
/// - `[1..=8]`: Surrounding 8 neighbors from `center.neighbors_8()`.
#[inline]
pub fn window_9_coords(center: RegionCoord) -> [RegionCoord; ACTIVE_WINDOW_SIZE] {
    let n = center.neighbors_8();
    [center, n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7]]
}

/// Represents the client's current subworld map with a 15-slot region pool and a 3x3 active window.
///
/// Replicates Kingsoft's `KSubWorld` (`VA 0x005541F0`).
#[derive(Debug)]
pub struct KSubWorld {
    pub subworld_id: u32,
    pub weather: u8,
    pub center_region: Option<RegionCoord>,
    /// 15-slot region pool replicating `KSubWorld::m_Region[15]`.
    pub pool: [Option<KRegion>; POOL_SIZE],
    /// Indices into `pool` for the active 3x3 window (9 regions).
    pub active_window: [Option<usize>; ACTIVE_WINDOW_SIZE],
}

impl KSubWorld {
    /// Creates a new subworld with the specified ID and an uninitialized 15-slot pool.
    pub fn new(subworld_id: u32) -> Self {
        Self {
            subworld_id,
            weather: 0,
            center_region: None,
            pool: Default::default(),
            active_window: Default::default(),
        }
    }

    /// Resets the subworld completely, clearing the pool and active window.
    ///
    /// Replicates `LoadMap` subworld change / map teardown (`FUN_00556D30` -> `FUN_005AFF10`).
    pub fn reset(&mut self) {
        self.subworld_id = 0;
        self.weather = 0;
        self.center_region = None;
        self.pool = Default::default();
        self.active_window = Default::default();
    }

    /// Returns a reference to the region matching `coord`, checking active window first, then pool.
    pub fn get_region(&self, coord: RegionCoord) -> Option<&KRegion> {
        // Prioritize active window
        for slot in self.active_window.iter().flatten() {
            if let Some(reg) = &self.pool[*slot] {
                if reg.id == coord {
                    return Some(reg);
                }
            }
        }
        // Fallback to pool cache
        self.pool.iter().flatten().find(|reg| reg.id == coord)
    }

    /// Returns a mutable reference to the region matching `coord`.
    pub fn get_region_mut(&mut self, coord: RegionCoord) -> Option<&mut KRegion> {
        // Find index first to avoid borrowing conflicts
        let found_index = self
            .pool
            .iter()
            .enumerate()
            .find(|(_, r)| r.as_ref().is_some_and(|reg| reg.id == coord))
            .map(|(i, _)| i);

        found_index.and_then(|i| self.pool[i].as_mut())
    }

    /// Checks if a region coordinate is currently within the active 3x3 window.
    pub fn is_region_active(&self, coord: RegionCoord) -> bool {
        self.active_window
            .iter()
            .flatten()
            .any(|&slot| self.pool[slot].as_ref().is_some_and(|reg| reg.id == coord))
    }

    /// Checks if a region coordinate is loaded anywhere in the 15-slot pool.
    pub fn is_region_loaded(&self, coord: RegionCoord) -> bool {
        self.pool
            .iter()
            .any(|r| r.as_ref().is_some_and(|reg| reg.id == coord))
    }

    /// Returns the pool slot index for an adjacent region in the specified orthogonal direction (S, W, N, E).
    /// Returns `None` if the adjacent region is not currently loaded in the pool.
    pub fn get_neighbor_slot(&self, coord: RegionCoord, dir: usize) -> Option<usize> {
        self.get_region(coord).and_then(|r| r.neighbor_slots[dir])
    }

    /// Updates the orthogonal neighbor slot indices (`+0x98`, `+0xA0`, `+0xA8`, `+0xB0`)
    /// for every loaded region in the pool.
    pub fn update_neighbor_slots(&mut self) {
        let mut loaded_coords = [(RegionCoord::new(0, 0), false); POOL_SIZE];
        for (i, reg) in self.pool.iter().enumerate() {
            if let Some(r) = reg {
                loaded_coords[i] = (r.id, true);
            }
        }

        for i in 0..POOL_SIZE {
            if let Some(reg) = &mut self.pool[i] {
                let rx = reg.id.rx;
                let ry = reg.id.ry;

                let s_coord = RegionCoord::new(rx, ry + 1);
                let w_coord = RegionCoord::new(rx - 1, ry);
                let n_coord = RegionCoord::new(rx, ry - 1);
                let e_coord = RegionCoord::new(rx + 1, ry);

                reg.neighbor_slots[DIR_SOUTH] = loaded_coords
                    .iter()
                    .position(|&(c, valid)| valid && c == s_coord);
                reg.neighbor_slots[DIR_WEST] = loaded_coords
                    .iter()
                    .position(|&(c, valid)| valid && c == w_coord);
                reg.neighbor_slots[DIR_NORTH] = loaded_coords
                    .iter()
                    .position(|&(c, valid)| valid && c == n_coord);
                reg.neighbor_slots[DIR_EAST] = loaded_coords
                    .iter()
                    .position(|&(c, valid)| valid && c == e_coord);
            }
        }
    }

    /// Finds a free or evictable pool slot for `target_coord` per `FUN_00553530` (`VA 0x00553530`).
    ///
    /// Rules from original binary:
    /// 1. If an empty slot exists (`None`), return it.
    /// 2. Otherwise, find a slot whose region is NOT in `active_coords` and has $|rx - \text{cx}| > 2$ or $|ry - \text{cy}| > 1$.
    /// 3. If multiple exist, choose the furthest slot.
    fn find_or_evict_slot(
        &mut self,
        target_coord: RegionCoord,
        center: RegionCoord,
        active_coords: &[RegionCoord; ACTIVE_WINDOW_SIZE],
        evicted_entities: &mut Vec<EntityKey>,
    ) -> usize {
        // 1. Check if already loaded
        if let Some(pos) = self
            .pool
            .iter()
            .position(|r| r.as_ref().is_some_and(|reg| reg.id == target_coord))
        {
            return pos;
        }

        // 2. Look for empty slot
        if let Some(pos) = self.pool.iter().position(|r| r.is_none()) {
            return pos;
        }

        // 3. Find evictable slot per FUN_00553530
        let mut best_slot = None;
        let mut best_dist = -1;

        for (i, reg_opt) in self.pool.iter().enumerate() {
            if let Some(reg) = reg_opt {
                if !active_coords.contains(&reg.id) {
                    let dx = (reg.id.rx - center.rx).abs();
                    let dy = (reg.id.ry - center.ry).abs();
                    if dx > 2 || dy > 1 {
                        let dist = dx + dy;
                        if dist > best_dist {
                            best_dist = dist;
                            best_slot = Some(i);
                        }
                    }
                }
            }
        }

        let evict_slot = best_slot.unwrap_or_else(|| {
            // Fallback: pick any slot not in the new active window
            self.pool
                .iter()
                .position(|r| {
                    r.as_ref()
                        .is_some_and(|reg| !active_coords.contains(&reg.id))
                })
                .unwrap_or(0)
        });

        // Evict previous region in this slot (clears grids, detaches entities)
        if let Some(mut old_reg) = self.pool[evict_slot].take() {
            let detached = old_reg.clear_entities();
            evicted_entities.extend(detached);
        }

        evict_slot
    }

    /// Recenters the 3 x 3 active region window around `new_center`.
    ///
    /// Preserves overlapping regions in the 15-slot pool.
    /// Evicts far-away regions only when necessary according to `FUN_00553530`.
    /// Returns any entities detached from evicted regions (these entities remain alive in WorldState).
    pub fn recenter_window(&mut self, new_center: RegionCoord) -> Vec<EntityKey> {
        let active_coords = window_9_coords(new_center);
        let mut evicted_entities = Vec::new();
        let mut next_active: [Option<usize>; ACTIVE_WINDOW_SIZE] = Default::default();

        for (i, &coord) in active_coords.iter().enumerate() {
            let slot =
                self.find_or_evict_slot(coord, new_center, &active_coords, &mut evicted_entities);
            if self.pool[slot].is_none() {
                self.pool[slot] = Some(KRegion::new(coord, slot));
            }
            next_active[i] = Some(slot);
        }

        self.active_window = next_active;
        self.center_region = Some(new_center);
        self.update_neighbor_slots();

        evicted_entities
    }
}
