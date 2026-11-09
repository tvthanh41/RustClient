use jx2_render::coords::{RegionCoord, REGION_CELL_HEIGHT, REGION_CELL_WIDTH};

use crate::entity::{EntityKey, NpcKind};

/// Orthogonal neighbor slot directions (`+0x98`, `+0xA0`, `+0xA8`, `+0xB0`).
pub const DIR_SOUTH: usize = 0;
pub const DIR_WEST: usize = 1;
pub const DIR_NORTH: usize = 2;
pub const DIR_EAST: usize = 3;

/// 8-neighbor directions in clockwise order from South (`+0xB8`):
/// S, SW, W, NW, N, NE, E, SE.
pub const NEIGHBOR_8_DIRS: [(i32, i32); 8] = [
    (0, 1),   // S
    (-1, 1),  // SW
    (-1, 0),  // W
    (-1, -1), // NW
    (0, -1),  // N
    (1, -1),  // NE
    (1, 0),   // E
    (1, 1),   // SE
];

/// Collision return codes from `FUN_005AEA50` (`VA 0x005AEA50`).
pub const COLLISION_CLEAR: u8 = 0;
pub const COLLISION_NPC: u8 = 4;
pub const COLLISION_MONSTER: u8 = 5;

/// Saturation ceiling of the byte reference grids.
///
/// `FUN_005AEB60` skips a cell whose value is already `0xFF`, and `FUN_005AF2E0`
/// skips a cell whose value is `0`, so both grids saturate instead of wrapping.
const REF_MAX: u8 = u8::MAX;

/// Represents a 512 x 1024 MPS (16 x 32 cells) spatial partition.
///
/// Replicates Kingsoft's `KRegion` (`sizeof = 0xef4 = 3,828` bytes, ctor at `VA 0x005AD1C0`).
/// Structure layout:
/// - `m_nIndex` (`+0x00`): slot index in the 15-slot pool.
/// - `m_RegionID` (`+0x04`): packed `(ry << 16) | (rx & 0xffff)`.
/// - `m_NpcList` (`+0x08`): entity membership list.
/// - `m_nConnectRegion[4]` (`+0x98`, `+0xA0`, `+0xA8`, `+0xB0`): adjacent pool slot indices for S, W, N, E (-1 if unloaded).
/// - `m_nRegionID[8]` (`+0xB8`): adjacent RegionIDs in order S, SW, W, NW, N, NE, E, SE.
/// - `m_OriginMps` (`+0xD8`, `+0xDC`): origin MPS coordinates `(rx << 9, ry << 10)`.
/// - Grids:
///   - `+0x0E0`: `npc_ref` (16 x 32 bytes, normal NPC cell occupancy).
///   - `+0x2E0`: secondary grid (16 x 32 bytes).
///   - `+0x4E0`: `monster_ref` (16 x 32 bytes, 3x3 monster dilation exclusion).
///   - `+0x6E0`: obstacle/collision dwords (16 x 32 dwords = 2,048 bytes).
#[derive(Debug, Clone)]
pub struct KRegion {
    pub id: RegionCoord,
    pub(crate) slot_index: usize,
    pub entities: Vec<EntityKey>,
    pub neighbor_slots: [Option<usize>; 4],
    pub neighbor_regions: [RegionCoord; 8],
    pub origin_mps: (i32, i32),
    npc_ref: [[u8; REGION_CELL_WIDTH as usize]; REGION_CELL_HEIGHT as usize],
    monster_ref: [[u8; REGION_CELL_WIDTH as usize]; REGION_CELL_HEIGHT as usize],
}

fn in_bounds(cell_x: i32, cell_y: i32) -> bool {
    (0..REGION_CELL_WIDTH).contains(&cell_x) && (0..REGION_CELL_HEIGHT).contains(&cell_y)
}

impl KRegion {
    /// Creates a new region with empty entities, zeroed cell grids, and precomputed neighbor tables.
    ///
    /// Replicates `KRegion::KRegion` (`VA 0x005AD1C0`) and `FUN_005AD3B0`.
    /// Neighbor and origin coordinates use saturating arithmetic so malformed
    /// coordinates cannot overflow a debug build.
    pub fn new(id: RegionCoord, slot_index: usize) -> Self {
        let rx = id.rx;
        let ry = id.ry;
        let neighbor_regions = NEIGHBOR_8_DIRS
            .map(|(dx, dy)| RegionCoord::new(rx.saturating_add(dx), ry.saturating_add(dy)));
        let origin_mps = (rx.saturating_mul(512), ry.saturating_mul(1024));

        Self {
            id,
            slot_index,
            entities: Vec::new(),
            neighbor_slots: [None; 4],
            neighbor_regions,
            origin_mps,
            npc_ref: [[0; REGION_CELL_WIDTH as usize]; REGION_CELL_HEIGHT as usize],
            monster_ref: [[0; REGION_CELL_WIDTH as usize]; REGION_CELL_HEIGHT as usize],
        }
    }

    /// Returns the region coordinate.
    #[inline]
    pub fn id(&self) -> RegionCoord {
        self.id
    }

    /// Returns the pool slot index (`KRegion::m_nIndex`, `0..=14`).
    #[inline]
    pub fn slot_index(&self) -> usize {
        self.slot_index
    }

    /// Returns the NPC reference count at the specified cell (0..16, 0..32) from `+0x0E0`.
    #[inline]
    pub fn npc_ref(&self, cell_x: i32, cell_y: i32) -> u8 {
        if in_bounds(cell_x, cell_y) {
            self.npc_ref[cell_y as usize][cell_x as usize]
        } else {
            0
        }
    }

    /// Returns the Monster dilation reference count at the specified cell from `+0x4E0`.
    #[inline]
    pub fn monster_ref(&self, cell_x: i32, cell_y: i32) -> u8 {
        if in_bounds(cell_x, cell_y) {
            self.monster_ref[cell_y as usize][cell_x as usize]
        } else {
            0
        }
    }

    /// Performs the collision query replicating `FUN_005AEA50` (`VA 0x005AEA50`).
    /// - Returns `COLLISION_MONSTER` (5) if a monster's 3x3 footprint occupies the cell (blocks motion).
    /// - Returns `COLLISION_NPC` (4) if a normal NPC occupies the cell (walk-through allowed).
    /// - Returns `COLLISION_CLEAR` (0) if free.
    #[inline]
    pub fn cell_collision(&self, cell_x: i32, cell_y: i32) -> u8 {
        if !in_bounds(cell_x, cell_y) {
            return COLLISION_CLEAR;
        }
        if self.monster_ref[cell_y as usize][cell_x as usize] > 0 {
            COLLISION_MONSTER
        } else if self.npc_ref[cell_y as usize][cell_x as usize] > 0 {
            COLLISION_NPC
        } else {
            COLLISION_CLEAR
        }
    }

    /// Checks if a cell is passable by an NPC or Player with respect to entity occupancy.
    ///
    /// Per `KNpc::MoveOneStep` (`VA 0x004A5A00`), collision codes 0 and 4 are passable, but 5 is blocked.
    #[inline]
    pub fn can_walk_npc(&self, cell_x: i32, cell_y: i32) -> bool {
        self.cell_collision(cell_x, cell_y) != COLLISION_MONSTER
    }

    /// Checks if at least one NPC occupies the specified cell (`+0x0E0 > 0`).
    #[inline]
    pub fn has_npc_at(&self, cell_x: i32, cell_y: i32) -> bool {
        self.npc_ref(cell_x, cell_y) > 0
    }

    /// Checks if at least one Monster dilation occupies the specified cell (`+0x4E0 > 0`).
    #[inline]
    pub fn has_monster_at(&self, cell_x: i32, cell_y: i32) -> bool {
        self.monster_ref(cell_x, cell_y) > 0
    }

    /// Increments the normal NPC reference count at the cell (`+0x0E0`).
    ///
    /// Replicates `FUN_005AEB60` (`VA 0x005AEB60`, AddNpcRef mode 0).
    /// Returns `false` when the cell is already saturated at `0xFF`.
    #[inline]
    pub fn add_npc_ref(&mut self, cell_x: i32, cell_y: i32) -> bool {
        if !in_bounds(cell_x, cell_y) {
            return false;
        }
        let cell = &mut self.npc_ref[cell_y as usize][cell_x as usize];
        if *cell == REF_MAX {
            return false;
        }
        *cell += 1;
        true
    }

    /// Decrements the normal NPC reference count at the cell (`+0x0E0`).
    ///
    /// Replicates `FUN_005AF2E0` (`VA 0x005AF2E0`, DecNpcRef mode 0).
    /// Returns `false` when the cell is already `0` (no underflow).
    #[inline]
    pub fn dec_npc_ref(&mut self, cell_x: i32, cell_y: i32) -> bool {
        if !in_bounds(cell_x, cell_y) {
            return false;
        }
        let cell = &mut self.npc_ref[cell_y as usize][cell_x as usize];
        if *cell == 0 {
            return false;
        }
        *cell -= 1;
        true
    }

    /// Increments the monster dilation reference count in `+0x4E0`.
    ///
    /// Returns `false` when the cell is already saturated at `0xFF`.
    #[inline]
    pub fn add_monster_ref(&mut self, cell_x: i32, cell_y: i32) -> bool {
        if !in_bounds(cell_x, cell_y) {
            return false;
        }
        let cell = &mut self.monster_ref[cell_y as usize][cell_x as usize];
        if *cell == REF_MAX {
            return false;
        }
        *cell += 1;
        true
    }

    /// Decrements the monster dilation reference count in `+0x4E0`.
    ///
    /// Returns `false` when the cell is already `0` (no underflow).
    #[inline]
    pub fn dec_monster_ref(&mut self, cell_x: i32, cell_y: i32) -> bool {
        if !in_bounds(cell_x, cell_y) {
            return false;
        }
        let cell = &mut self.monster_ref[cell_y as usize][cell_x as usize];
        if *cell == 0 {
            return false;
        }
        *cell -= 1;
        true
    }

    /// Applies the 3x3 monster dilation increments around `(cx, cy)` into `+0x4E0`.
    fn add_monster_footprint(&mut self, cx: i32, cy: i32) {
        for dy in -1..=1 {
            for dx in -1..=1 {
                self.add_monster_ref(cx + dx, cy + dy);
            }
        }
    }

    /// Applies the 3x3 monster dilation decrements around `(cx, cy)` from `+0x4E0`.
    fn dec_monster_footprint(&mut self, cx: i32, cy: i32) {
        for dy in -1..=1 {
            for dx in -1..=1 {
                self.dec_monster_ref(cx + dx, cy + dy);
            }
        }
    }

    /// Moves an entity reference from one cell to another within this region.
    ///
    /// The monster footprint is updated only when the cell counter actually moved,
    /// matching the cell gate in `FUN_005AEB60` / `FUN_005AF2E0` mode 2.
    pub fn move_cell_ref(&mut self, kind: NpcKind, from_x: i32, from_y: i32, to_x: i32, to_y: i32) {
        let removed = self.dec_npc_ref(from_x, from_y);
        let added = self.add_npc_ref(to_x, to_y);
        if kind == NpcKind::Monster {
            if removed {
                self.dec_monster_footprint(from_x, from_y);
            }
            if added {
                self.add_monster_footprint(to_x, to_y);
            }
        }
    }

    /// Adds an entity to this region and symmetrically increments cell occupancy.
    ///
    /// Replicates `KNpc::AddToRegion` (`VA 0x004AC0D0`).
    /// Returns `true` if newly added, or `false` if already present (protecting against counter leaks).
    pub fn add_entity(&mut self, key: EntityKey, kind: NpcKind, cell_x: i32, cell_y: i32) -> bool {
        if self.entities.contains(&key) {
            return false;
        }
        self.entities.push(key);
        let added = self.add_npc_ref(cell_x, cell_y);
        if kind == NpcKind::Monster && added {
            self.add_monster_footprint(cell_x, cell_y);
        }
        true
    }

    /// Removes an entity from this region and symmetrically decrements cell occupancy.
    ///
    /// Replicates `KNpc::RemoveFromRegion` (`VA 0x004AC030`).
    pub fn remove_entity(
        &mut self,
        key: EntityKey,
        kind: NpcKind,
        cell_x: i32,
        cell_y: i32,
    ) -> bool {
        if let Some(pos) = self.entities.iter().position(|&k| k == key) {
            self.entities.swap_remove(pos);
            let removed = self.dec_npc_ref(cell_x, cell_y);
            if kind == NpcKind::Monster && removed {
                self.dec_monster_footprint(cell_x, cell_y);
            }
            true
        } else {
            false
        }
    }

    /// Clears all entities and resets both occupancy grids (`FUN_005AFF10`).
    /// Returns all detached entity keys (entities stay alive in WorldState).
    pub fn clear_entities(&mut self) -> Vec<EntityKey> {
        self.npc_ref = [[0; REGION_CELL_WIDTH as usize]; REGION_CELL_HEIGHT as usize];
        self.monster_ref = [[0; REGION_CELL_WIDTH as usize]; REGION_CELL_HEIGHT as usize];
        std::mem::take(&mut self.entities)
    }
}
