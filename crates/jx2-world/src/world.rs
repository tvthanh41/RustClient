use std::collections::HashMap;

use slotmap::SlotMap;

use jx2_render::coords::{mps_to_map, MapCellCoord, RegionCoord, WorldMpsCoord};
use jx2_vfs::VirtualFileSystem;

use crate::entity::{EntityEquipment, EntityKey, NpcKind, WorldEntity};
use crate::error::WorldError;
use crate::region::KRegion;
use crate::subworld::KSubWorld;
use crate::template::NpcTemplateTable;

/// Authoritative client-side world simulation state holding all active world entities.
pub struct WorldState {
    entities: SlotMap<EntityKey, WorldEntity>,
    by_dw_id: HashMap<u32, EntityKey>,
    pub templates: NpcTemplateTable,
    pub subworld: KSubWorld,
    pub local_player: Option<EntityKey>,
}

impl WorldState {
    /// Constructs a new empty `WorldState` with the provided template table.
    pub fn new(templates: NpcTemplateTable) -> Self {
        Self {
            entities: SlotMap::with_key(),
            by_dw_id: HashMap::new(),
            templates,
            subworld: KSubWorld::new(0),
            local_player: None,
        }
    }

    /// Loads the template table from the VFS and initializes `WorldState`.
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, WorldError> {
        let templates = NpcTemplateTable::from_vfs(vfs)?;
        Ok(Self::new(templates))
    }

    /// Spawns an entity into the world arena and links it into the active region window if present.
    ///
    /// Rejects `dw_id == 0` with `WorldError::InvalidEntityId`.
    /// Rejects duplicate `dw_id` with `WorldError::DuplicateEntityId`.
    ///
    /// Note: `seed.key` is ignored and overwritten with the newly allocated generational `EntityKey`.
    pub fn spawn_entity(&mut self, mut seed: WorldEntity) -> Result<EntityKey, WorldError> {
        if seed.dw_id == 0 {
            return Err(WorldError::InvalidEntityId);
        }
        if self.by_dw_id.contains_key(&seed.dw_id) {
            return Err(WorldError::DuplicateEntityId(seed.dw_id));
        }

        let dw_id = seed.dw_id;
        let spatial = seed.spatial;
        let kind = seed.kind;

        let key = self.entities.insert_with_key(|k| {
            seed.key = k;
            seed
        });
        self.by_dw_id.insert(dw_id, key);

        // Link into region cell occupancy if the region is active
        if let Some(reg) = self.subworld.get_region_mut(spatial.region) {
            reg.add_entity(key, kind, spatial.cell_x, spatial.cell_y);
            self.entities.get_mut(key).unwrap().region_slot = Some(reg.slot_index);
        }

        Ok(key)
    }

    /// Spawns an entity from a Kingsoft `m_NpcSettingIdx` integer (`+0x3414`).
    ///
    /// Upper 16 bits = `template_id`. Lower 16 bits = `level`.
    pub fn spawn_from_setting_idx(
        &mut self,
        dw_id: u32,
        setting_idx: u32,
        at: Option<(i32, i32)>,
    ) -> Result<EntityKey, WorldError> {
        let template_id = (setting_idx >> 16) as u16;
        let level = (setting_idx & 0xFFFF) as u16;

        let template = self
            .templates
            .get(template_id)
            .ok_or(WorldError::TemplateNotFound(template_id))?;

        // TODO(FEAT-11-01C): Run/jump speeds, stature, and combat frame counts are not present in the shipped npcs.txt.
        // Use verified player speeds from player_setting.ini for players, and engine fallbacks (run: 12, jump: 20, stature: 0) for NPCs.
        let walk_speed = if template.kind == NpcKind::Player {
            self.templates.player_walk_speed
        } else {
            template.walk_speed
        };
        let run_speed = if template.kind == NpcKind::Player {
            self.templates.player_run_speed
        } else {
            12
        };
        let jump_speed = 20;

        // NOTE: entity.series is provisionally initialized from template.series_def;
        // authoritative runtime series will be updated when S2C 0x24 arrives in Task-11-05 (+0x18).
        let series = template.series_def;
        let spatial = at
            .map(|(x, y)| mps_to_map(WorldMpsCoord::new_2d(x, y)))
            .unwrap_or_default();

        let entity = WorldEntity {
            key: EntityKey::default(),
            dw_id,
            template_id,
            level,
            kind: template.kind,
            series,
            camp: 0,
            current_camp: 0,
            name: template.name.clone(),
            title: String::new(),
            tong_name: String::new(),
            tong_title: String::new(),
            stall_name: String::new(),
            npc_res_type: template.npc_res_type.clone(),
            walk_speed,
            run_speed,
            jump_speed,
            life_percent: 100,
            equipment: EntityEquipment::default(),
            dir: 0,
            map_z: 0,
            stature_offset: 0,
            doing: 1, // Stand (do_stand)
            cur_frame: 0,
            total_frames: 0,
            target_mps: None,
            spatial,
            region_slot: None,
            last_active_tick: None,
        };

        self.spawn_entity(entity)
    }

    /// Sets an entity's continuous World Map Pixel Space (MPS) position.
    ///
    /// Automatically converts MPS to `MapCellCoord` via `jx2_render::coords::mps_to_map`
    /// and handles cell/region handovers and occupancy updates.
    pub fn set_entity_mps_pos(
        &mut self,
        key: EntityKey,
        mps: WorldMpsCoord,
    ) -> Result<(), WorldError> {
        let new_spatial = mps_to_map(mps);
        self.set_entity_subcell_pos(key, new_spatial)
    }

    /// Sets an entity's discrete Region/Cell and sub-cell position.
    ///
    /// Atomically updates region entity membership and cell occupancy (`npc_ref` and `monster_ref`).
    ///
    /// If the local player crosses into a new region, automatically recenters the 3x3 region window.
    /// Transactional guarantee: if the destination region is not active or loaded, returns
    /// `Err(WorldError::RegionNotActive)` and rolls back (leaves entity coordinates and cell refs untouched),
    /// replicating `KNpc::MoveOneStep` (`VA 0x004A5A00` at `0x004A5EA0..0x004A5ED0`).
    pub fn set_entity_subcell_pos(
        &mut self,
        key: EntityKey,
        new_spatial: MapCellCoord,
    ) -> Result<(), WorldError> {
        let (old_spatial, kind, is_local) = {
            let entity = self
                .entities
                .get_mut(key)
                .ok_or(WorldError::InvalidEntityId)?;
            (entity.spatial, entity.kind, Some(key) == self.local_player)
        };

        if old_spatial.region == new_spatial.region {
            // Intra-region cell move
            if old_spatial.cell_x != new_spatial.cell_x || old_spatial.cell_y != new_spatial.cell_y
            {
                if let Some(reg) = self.subworld.get_region_mut(new_spatial.region) {
                    reg.move_cell_ref(
                        kind,
                        old_spatial.cell_x,
                        old_spatial.cell_y,
                        new_spatial.cell_x,
                        new_spatial.cell_y,
                    );
                }
            }
            self.entities.get_mut(key).unwrap().spatial = new_spatial;
        } else {
            // Cross-region boundary handover
            // If local player, recenter 3x3 window first so new region becomes active
            if is_local && !self.subworld.is_region_active(new_spatial.region) {
                self.recenter_region_window(new_spatial.region);
            }

            // Transactional rollback guard: destination region MUST be active
            if !self.subworld.is_region_active(new_spatial.region) {
                return Err(WorldError::RegionNotActive(new_spatial.region));
            }

            // Remove from old region
            if let Some(old_reg) = self.subworld.get_region_mut(old_spatial.region) {
                old_reg.remove_entity(key, kind, old_spatial.cell_x, old_spatial.cell_y);
            }

            // Add to new region
            let new_slot = if let Some(new_reg) = self.subworld.get_region_mut(new_spatial.region) {
                new_reg.add_entity(key, kind, new_spatial.cell_x, new_spatial.cell_y);
                Some(new_reg.slot_index)
            } else {
                None
            };

            // Commit new spatial position and region slot
            let entity = self.entities.get_mut(key).unwrap();
            entity.spatial = new_spatial;
            entity.region_slot = new_slot;

            // Auto-recenter 3x3 window if local player crossed region boundary and not already centered
            if is_local && self.subworld.center_region != Some(new_spatial.region) {
                self.recenter_region_window(new_spatial.region);
            }
        }

        Ok(())
    }

    /// Handles `S2cSyncWorld` (`0x22`) by clearing previous map entities, resetting the subworld,
    /// setting subworld ID and weather, and loading the new center region and active window.
    ///
    /// Grounded in Kingsoft packet 0x22 handler (`VA 0x004E2830`): calls `FUN_00494430` first to
    /// remove all active entities (`KNpcSet::Remove(idx, 1)`), then calls `LoadMap` (`VA 0x005541F0`).
    /// RegionId packing verified at `VA 0x0055445B` (`rx = id & 0xFFFF`) and `0x0055446A` (`ry = id >> 16`).
    pub fn sync_world(&mut self, subworld_id: u32, region_id: u32, weather: u8) {
        // Reset old world entities and region pool completely
        self.entities.clear();
        self.by_dw_id.clear();
        self.local_player = None;
        self.subworld.reset();

        let center = RegionCoord::from_region_id(region_id);
        self.subworld.subworld_id = subworld_id;
        self.subworld.weather = weather;
        self.recenter_region_window(center);
    }

    /// Recenters the 3 x 3 active region window around `new_center`.
    ///
    /// Preserves overlapping regions in the 15-slot pool.
    /// Remote entities are NEVER despawned from the world state on window shift (resolving finding A1).
    /// If an entity's region is evicted from the pool, its `region_slot` is set to `None` while remaining
    /// intact in `entities` and `by_dw_id`.
    pub fn recenter_region_window(&mut self, new_center: RegionCoord) {
        let detached_entities = self.subworld.recenter_window(new_center);

        for entity_key in detached_entities {
            if Some(entity_key) == self.local_player {
                // Local player is immune to detachment; re-link into current active region
                if let Some(player) = self.entities.get(entity_key) {
                    if let Some(active_reg) = self.subworld.get_region_mut(player.spatial.region) {
                        active_reg.add_entity(
                            entity_key,
                            player.kind,
                            player.spatial.cell_x,
                            player.spatial.cell_y,
                        );
                        let slot = active_reg.slot_index;
                        self.entities.get_mut(entity_key).unwrap().region_slot = Some(slot);
                    }
                }
            } else if let Some(entity) = self.entities.get_mut(entity_key) {
                // Detach from region pool slot, but KEEP alive in WorldState (replicates FUN_005AFF10)
                entity.region_slot = None;
            }
        }
    }

    /// Returns a reference to the active region matching `coord`, if present in the 3x3 window.
    #[inline]
    pub fn get_region(&self, coord: RegionCoord) -> Option<&KRegion> {
        self.subworld.get_region(coord)
    }

    /// Returns a mutable reference to the active region matching `coord`, if present in the 3x3 window.
    #[inline]
    pub fn get_region_mut(&mut self, coord: RegionCoord) -> Option<&mut KRegion> {
        self.subworld.get_region_mut(coord)
    }

    /// Retrieves an entity by its generational `EntityKey`.
    pub fn get(&self, key: EntityKey) -> Option<&WorldEntity> {
        self.entities.get(key)
    }

    /// Retrieves a mutable reference to an entity by its generational `EntityKey`.
    pub fn get_mut(&mut self, key: EntityKey) -> Option<&mut WorldEntity> {
        self.entities.get_mut(key)
    }

    /// Looks up the generational `EntityKey` corresponding to a server `dw_id`.
    pub fn get_by_dw_id(&self, dw_id: u32) -> Option<EntityKey> {
        self.by_dw_id.get(&dw_id).copied()
    }

    /// Returns the total count of active entities in the world arena.
    pub fn entity_count(&self) -> usize {
        self.entities.len()
    }

    /// Removes a remote entity by server `dw_id` (e.g. on `0x29` `S2C_NpcRemoveSync`).
    ///
    /// Never removes the local player: returns `None` and leaves the slot intact if `dw_id` belongs to the local player.
    pub fn remove_remote_by_dw_id(&mut self, dw_id: u32) -> Option<WorldEntity> {
        let key = self.by_dw_id.get(&dw_id).copied()?;
        if Some(key) == self.local_player {
            return None;
        }
        self.remove_entity(key)
    }

    /// Removes an entity by `EntityKey`, clearing its `dw_id` mapping and unlinking from its region.
    ///
    /// If the removed entity is currently designated as `local_player`, `self.local_player` is reset to `None`.
    pub fn remove_entity(&mut self, key: EntityKey) -> Option<WorldEntity> {
        if Some(key) == self.local_player {
            self.local_player = None;
        }
        if let Some(entity) = self.entities.remove(key) {
            self.by_dw_id.remove(&entity.dw_id);
            // Unlink from region occupancy
            if let Some(reg) = self.subworld.get_region_mut(entity.spatial.region) {
                reg.remove_entity(
                    key,
                    entity.kind,
                    entity.spatial.cell_x,
                    entity.spatial.cell_y,
                );
            }
            Some(entity)
        } else {
            None
        }
    }

    /// Marks the given entity key as the authoritative local player.
    pub fn set_local_player(&mut self, key: EntityKey) {
        self.local_player = Some(key);
    }
}
