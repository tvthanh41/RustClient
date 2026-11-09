use std::collections::HashMap;

use slotmap::SlotMap;

use jx2_vfs::VirtualFileSystem;

use crate::entity::{EntityEquipment, EntityKey, NpcKind, WorldEntity};
use crate::error::WorldError;
use crate::template::NpcTemplateTable;

/// Authoritative client-side world simulation state holding all active world entities.
pub struct WorldState {
    entities: SlotMap<EntityKey, WorldEntity>,
    by_dw_id: HashMap<u32, EntityKey>,
    pub templates: NpcTemplateTable,
    pub local_player: Option<EntityKey>,
}

impl WorldState {
    /// Constructs a new empty `WorldState` with the provided template table.
    pub fn new(templates: NpcTemplateTable) -> Self {
        Self {
            entities: SlotMap::with_key(),
            by_dw_id: HashMap::new(),
            templates,
            local_player: None,
        }
    }

    /// Loads the template table from the VFS and initializes `WorldState`.
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, WorldError> {
        let templates = NpcTemplateTable::from_vfs(vfs)?;
        Ok(Self::new(templates))
    }

    /// Spawns an entity into the world arena.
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
        let key = self.entities.insert_with_key(|k| {
            seed.key = k;
            seed
        });
        self.by_dw_id.insert(dw_id, key);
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
            spawn_mps: at,
            last_active_tick: None,
        };

        self.spawn_entity(entity)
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
        self.by_dw_id.remove(&dw_id);
        self.entities.remove(key)
    }

    /// Removes an entity by `EntityKey`, clearing its `dw_id` mapping.
    ///
    /// If the removed entity is currently designated as `local_player`, `self.local_player` is reset to `None`.
    pub fn remove_entity(&mut self, key: EntityKey) -> Option<WorldEntity> {
        if Some(key) == self.local_player {
            self.local_player = None;
        }
        if let Some(entity) = self.entities.remove(key) {
            self.by_dw_id.remove(&entity.dw_id);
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
