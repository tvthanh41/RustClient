use jx2_render::coords::{RegionCoord, REGION_CELL_HEIGHT, REGION_CELL_WIDTH};

use crate::entity::EntityKey;

/// Represents a 512 x 1024 MPS (16 x 32 cells) spatial partition.
///
/// Replicates Kingsoft's `KRegion` (`sizeof = 0xef4 = 3,828` bytes, `VA 0x005ae6f0`).
/// Maintains a 16 x 32 cell NPC occupancy reference grid and an entity membership list.
#[derive(Debug, Clone)]
pub struct KRegion {
    pub id: RegionCoord,
    pub entities: Vec<EntityKey>,
    npc_ref: [[u8; REGION_CELL_WIDTH as usize]; REGION_CELL_HEIGHT as usize],
}

impl KRegion {
    /// Creates a new region with empty entities and zeroed cell reference counts.
    pub fn new(id: RegionCoord) -> Self {
        Self {
            id,
            entities: Vec::new(),
            npc_ref: [[0; REGION_CELL_WIDTH as usize]; REGION_CELL_HEIGHT as usize],
        }
    }

    /// Returns the region coordinate.
    #[inline]
    pub fn id(&self) -> RegionCoord {
        self.id
    }

    /// Returns the NPC reference count at the specified cell (0..16, 0..32).
    ///
    /// Replicates `KRegion::GetNpcRef` (`VA 0x005aebf0`).
    #[inline]
    pub fn npc_ref(&self, cell_x: i32, cell_y: i32) -> u8 {
        if (0..REGION_CELL_WIDTH).contains(&cell_x) && (0..REGION_CELL_HEIGHT).contains(&cell_y) {
            self.npc_ref[cell_y as usize][cell_x as usize]
        } else {
            0
        }
    }

    /// Checks if at least one NPC occupies the specified cell.
    #[inline]
    pub fn has_npc_at(&self, cell_x: i32, cell_y: i32) -> bool {
        self.npc_ref(cell_x, cell_y) > 0
    }

    /// Increments the NPC reference count at the cell (`saturating_add(1)`).
    ///
    /// Replicates `KRegion::AddNpcRef` (`VA 0x005aec20`).
    #[inline]
    pub fn add_npc_ref(&mut self, cell_x: i32, cell_y: i32) {
        if (0..REGION_CELL_WIDTH).contains(&cell_x) && (0..REGION_CELL_HEIGHT).contains(&cell_y) {
            let cell = &mut self.npc_ref[cell_y as usize][cell_x as usize];
            *cell = cell.saturating_add(1);
        }
    }

    /// Decrements the NPC reference count at the cell (`saturating_sub(1)`).
    ///
    /// Replicates `KRegion::DecNpcRef` (`VA 0x005aec60`).
    #[inline]
    pub fn dec_npc_ref(&mut self, cell_x: i32, cell_y: i32) {
        if (0..REGION_CELL_WIDTH).contains(&cell_x) && (0..REGION_CELL_HEIGHT).contains(&cell_y) {
            let cell = &mut self.npc_ref[cell_y as usize][cell_x as usize];
            *cell = cell.saturating_sub(1);
        }
    }

    /// Moves an NPC reference from one cell to another within this region.
    #[inline]
    pub fn move_cell_ref(&mut self, from_x: i32, from_y: i32, to_x: i32, to_y: i32) {
        self.dec_npc_ref(from_x, from_y);
        self.add_npc_ref(to_x, to_y);
    }

    /// Adds an entity to this region and increments cell occupancy.
    pub fn add_entity(&mut self, key: EntityKey, cell_x: i32, cell_y: i32) {
        if !self.entities.contains(&key) {
            self.entities.push(key);
        }
        self.add_npc_ref(cell_x, cell_y);
    }

    /// Removes an entity from this region and decrements cell occupancy.
    pub fn remove_entity(&mut self, key: EntityKey, cell_x: i32, cell_y: i32) -> bool {
        if let Some(pos) = self.entities.iter().position(|&k| k == key) {
            self.entities.swap_remove(pos);
            self.dec_npc_ref(cell_x, cell_y);
            true
        } else {
            false
        }
    }

    /// Clears all entities and resets cell occupancy, returning all detached entity keys.
    pub fn clear_entities(&mut self) -> Vec<EntityKey> {
        self.npc_ref = [[0; REGION_CELL_WIDTH as usize]; REGION_CELL_HEIGHT as usize];
        std::mem::take(&mut self.entities)
    }
}
