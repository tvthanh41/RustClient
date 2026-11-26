use jx2_nav::EntityOccupancyQuery;
use jx2_render::coords::RegionCoord;

use crate::entity::EntityKey;
use crate::region::{
    KRegion, COLLISION_CLEAR, COLLISION_NPC, DIR_EAST, DIR_NORTH, DIR_SOUTH, DIR_WEST,
};

/// Pool capacity replicating `KSubWorld::m_Region` (15 slots).
pub const POOL_SIZE: usize = 15;

/// Number of regions in the active 3x3 simulation window.
pub const ACTIVE_WINDOW_SIZE: usize = 9;

/// Computes the 9 `RegionCoord`s making up the 3x3 window centered at `center`.
///
/// Order:
/// - `[0]`: Center `(rx, ry)`
/// - `[1..=8]`: Surrounding 8 neighbors from `center.neighbors_8()`
///   (S, SW, W, NW, N, NE, E, SE).
#[inline]
pub fn window_9_coords(center: RegionCoord) -> [RegionCoord; ACTIVE_WINDOW_SIZE] {
    let n = center.neighbors_8();
    [center, n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7]]
}

/// Represents the client's current subworld map with a 15-slot region pool and a 3x3 active window.
#[derive(Debug)]
pub struct KSubWorld {
    pub subworld_id: u32,
    pub weather: u8,
    pub center_region: Option<RegionCoord>,
    /// 15-slot region pool replicating `KSubWorld::m_Region[15]` (`pool[i].slot_index == i`).
    pub(crate) pool: [Option<KRegion>; POOL_SIZE],
    /// Indices into `pool` for the active 3x3 window (9 regions).
    pub(crate) active_window: [Option<usize>; ACTIVE_WINDOW_SIZE],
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
    /// The caller is responsible for clearing world entities that referenced the old pool.
    pub fn reset(&mut self, subworld_id: u32, weather: u8) {
        self.subworld_id = subworld_id;
        self.weather = weather;
        self.center_region = None;
        self.pool = Default::default();
        self.active_window = Default::default();
    }

    /// Returns a reference to the **loaded** region matching `coord`.
    ///
    /// "Loaded" includes both the active 3x3 window and the 6 buffered pool slots,
    /// matching the original client's region pool. Use [`Self::get_active_region`]
    /// when only simulated regions are acceptable.
    pub fn get_region(&self, coord: RegionCoord) -> Option<&KRegion> {
        self.pool.iter().flatten().find(|reg| reg.id() == coord)
    }

    /// Returns a mutable reference to the **loaded** region matching `coord`.
    pub fn get_region_mut(&mut self, coord: RegionCoord) -> Option<&mut KRegion> {
        self.pool.iter_mut().flatten().find(|reg| reg.id() == coord)
    }

    /// Iterates over all loaded `KRegion`s currently inside the active 3x3 window
    /// (excludes the 6 buffered off-window pool slots).
    pub fn active_regions(&self) -> impl Iterator<Item = &KRegion> {
        self.active_window
            .iter()
            .flatten()
            .filter_map(|&slot| self.pool[slot].as_ref())
    }

    /// Returns a reference to the region only if it is inside the active 3x3 window.
    pub fn get_active_region(&self, coord: RegionCoord) -> Option<&KRegion> {
        self.active_regions().find(|reg| reg.id() == coord)
    }

    /// Checks if a region coordinate is currently within the active 3x3 window.
    pub fn is_region_active(&self, coord: RegionCoord) -> bool {
        self.get_active_region(coord).is_some()
    }

    /// Checks if a region coordinate is loaded anywhere in the 15-slot pool.
    pub fn is_region_loaded(&self, coord: RegionCoord) -> bool {
        self.get_region(coord).is_some()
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
                loaded_coords[i] = (r.id(), true);
            }
        }

        for i in 0..POOL_SIZE {
            if let Some(reg) = &mut self.pool[i] {
                let rx = reg.id.rx;
                let ry = reg.id.ry;

                let s_coord = RegionCoord::new(rx, ry.saturating_add(1));
                let w_coord = RegionCoord::new(rx.saturating_sub(1), ry);
                let n_coord = RegionCoord::new(rx, ry.saturating_sub(1));
                let e_coord = RegionCoord::new(rx.saturating_add(1), ry);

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

    /// Finds a free or evictable pool slot for `target_coord`.
    ///
    /// Rules from the original binary:
    /// 1. If the region is already loaded, reuse its slot.
    /// 2. If an empty slot exists (`None`), return it.
    /// 3. Otherwise evict an inactive slot whose region satisfies `|dx| > 2` or `|dy| > 1`
    ///    relative to `center`; when several qualify, choose the furthest.
    ///
    /// Any entities in the evicted region are returned through `evicted_entities`
    /// (the pool slot is cleared, but the entities stay alive in `WorldState`).
    fn find_or_evict_slot(
        &mut self,
        target_coord: RegionCoord,
        center: RegionCoord,
        active_coords: &[RegionCoord; ACTIVE_WINDOW_SIZE],
        evicted_entities: &mut Vec<EntityKey>,
    ) -> usize {
        // 1. Check if already loaded.
        if let Some(pos) = self
            .pool
            .iter()
            .position(|r| r.as_ref().is_some_and(|reg| reg.id() == target_coord))
        {
            return pos;
        }

        // 2. Look for an empty slot.
        if let Some(pos) = self.pool.iter().position(|r| r.is_none()) {
            return pos;
        }

        // 3. Find an evictable slot.
        let mut best_slot = None;
        let mut best_dist = -1_i64;

        for (i, reg_opt) in self.pool.iter().enumerate() {
            if let Some(reg) = reg_opt {
                if !active_coords.contains(&reg.id()) {
                    let dx = (reg.id.rx as i64 - center.rx as i64).abs();
                    let dy = (reg.id.ry as i64 - center.ry as i64).abs();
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
            // Fallback: pick any slot outside the new active window. With 15 pool
            // slots and 9 active regions this must always succeed; 0 is only a
            // defensive last resort that cannot be reached with a valid window.
            self.pool
                .iter()
                .position(|r| {
                    r.as_ref()
                        .is_some_and(|reg| !active_coords.contains(&reg.id()))
                })
                .unwrap_or(0)
        });

        // Evict the previous region in this slot (clears grids, detaches entities).
        if let Some(mut old_reg) = self.pool[evict_slot].take() {
            let detached = old_reg.clear_entities();
            evicted_entities.extend(detached);
        }

        evict_slot
    }

    /// Recenters the 3 x 3 active region window around `new_center`.
    ///
    /// Preserves overlapping regions in the 15-slot pool and evicts far-away regions
    /// only when necessary.
    /// Returns any entities detached from evicted regions; these entities remain alive
    /// in `WorldState` and can be re-linked by `WorldState::relink_entities`.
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

impl EntityOccupancyQuery for KSubWorld {
    /// Returns `5` (`COLLISION_MONSTER`) when `monster_ref > 0`, `4` (`COLLISION_NPC`)
    /// when `check_npc` is `true` and `npc_ref > 0`, and `0` (`COLLISION_CLEAR`) otherwise.
    fn cell_collision(&self, region: RegionCoord, cell_x: i32, cell_y: i32, check_npc: bool) -> u8 {
        let Some(reg) = self.get_region(region) else {
            return COLLISION_CLEAR;
        };
        let code = reg.cell_collision(cell_x, cell_y);
        if code == COLLISION_NPC && !check_npc {
            COLLISION_CLEAR
        } else {
            code
        }
    }
}
