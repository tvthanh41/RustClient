use std::collections::HashMap;

use slotmap::SlotMap;

use jx2_render::coords::{
    mps_to_map, MapCellCoord, RegionCoord, WorldMpsCoord, CELL_MPS_SIZE, REGION_CELL_HEIGHT,
    REGION_CELL_WIDTH, SUBCELL_FIXED_SCALE,
};
use jx2_vfs::VirtualFileSystem;

use crate::entity::{EntityEquipment, EntityKey, NpcKind, PlayerNormalSyncMirror, WorldEntity};
use crate::error::WorldError;
use crate::fsm::{NpcCommand, NpcDoing};
use crate::movement::move_one_step;
use crate::region::KRegion;
use crate::relation::CustomCampTable;
use crate::skill::SkillTable;
use crate::subworld::KSubWorld;
use crate::template::NpcTemplateTable;

/// Origin of a position change, which selects the handover semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PositionSource {
    /// Client-predicted movement: reject an unloaded destination and roll back
    /// (replicates `KNpc::MoveOneStep`, `VA 0x004A5A00`).
    Movement,
    /// Server-authoritative snap (`0x25` / `0x7E`): always commit the position,
    /// detaching the entity when the destination region is not loaded yet.
    Server,
}

/// Returns `true` when a discrete cell position is inside the 16 x 32 region grid
/// and its sub-cell offsets are inside `0..0x8000` (Q22.10).
fn is_valid_position(p: &MapCellCoord) -> bool {
    let subcell_limit = CELL_MPS_SIZE * SUBCELL_FIXED_SCALE;
    (0..REGION_CELL_WIDTH).contains(&p.cell_x)
        && (0..REGION_CELL_HEIGHT).contains(&p.cell_y)
        && (0..subcell_limit).contains(&p.dx_fixed)
        && (0..subcell_limit).contains(&p.dy_fixed)
}

/// Authoritative client-side world simulation state holding all active world entities.
pub struct WorldState {
    entities: SlotMap<EntityKey, WorldEntity>,
    by_dw_id: HashMap<u32, EntityKey>,
    pub templates: NpcTemplateTable,
    pub skills: SkillTable,
    pub subworld: KSubWorld,
    pub local_player: Option<EntityKey>,
    custom_camps: CustomCampTable,
}

impl WorldState {
    /// Constructs a new empty `WorldState` with the provided template table.
    pub fn new(templates: NpcTemplateTable) -> Self {
        Self {
            entities: SlotMap::with_key(),
            by_dw_id: HashMap::new(),
            templates,
            skills: SkillTable::empty(),
            subworld: KSubWorld::new(0),
            local_player: None,
            custom_camps: CustomCampTable::new(),
        }
    }

    #[must_use]
    pub fn with_skills(mut self, skills: SkillTable) -> Self {
        self.skills = skills;
        self
    }

    /// Loads template and skill tables from the VFS and initializes `WorldState`.
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, WorldError> {
        let templates = NpcTemplateTable::from_vfs(vfs)?;
        let skills = SkillTable::from_vfs(vfs)?;
        Ok(Self::new(templates).with_skills(skills))
    }

    /// Spawns an entity into the world arena and links it into its loaded region if present.
    ///
    /// Rejects `dw_id == 0` with `WorldError::InvalidEntityId`.
    /// Rejects duplicate `dw_id` with `WorldError::DuplicateEntityId`.
    /// Rejects an out-of-grid cell/sub-cell position with `WorldError::InvalidCellPosition`.
    ///
    /// Note: `seed.key` is ignored and overwritten with the newly allocated generational `EntityKey`.
    /// If the destination region is not loaded yet the entity stays detached and is linked
    /// by [`Self::relink_entities`] once the region enters the pool.
    pub fn spawn_entity(&mut self, mut seed: WorldEntity) -> Result<EntityKey, WorldError> {
        if seed.dw_id == 0 {
            return Err(WorldError::InvalidEntityId);
        }
        if self.by_dw_id.contains_key(&seed.dw_id) {
            return Err(WorldError::DuplicateEntityId(seed.dw_id));
        }
        if !is_valid_position(&seed.spatial) {
            return Err(WorldError::InvalidCellPosition {
                cell_x: seed.spatial.cell_x,
                cell_y: seed.spatial.cell_y,
                dx_fixed: seed.spatial.dx_fixed,
                dy_fixed: seed.spatial.dy_fixed,
            });
        }

        let dw_id = seed.dw_id;
        let spatial = seed.spatial;
        let kind = seed.kind;

        let key = self.entities.insert_with_key(|k| {
            seed.key = k;
            seed
        });
        self.by_dw_id.insert(dw_id, key);

        // Link into the loaded region (active window or pool buffer).
        if let Some(reg) = self.subworld.get_region_mut(spatial.region) {
            reg.add_entity(key, kind, spatial.cell_x, spatial.cell_y);
            let slot = reg.slot_index();
            if let Some(entity) = self.entities.get_mut(key) {
                entity.region_slot = Some(slot);
            }
        }

        Ok(key)
    }

    /// Spawns an entity from a Kingsoft `m_NpcSettingIdx` integer (`+0x3414`).
    ///
    /// Upper 16 bits = `template_id`. Lower 16 bits = `level`.
    ///
    /// `at = None` intentionally falls back to region `(0, 0)`, cell `(0, 0)`
    /// (the local player is created there; the `0x23` login position and the first
    /// `0x25` snap then place it, see `Task-11-05-04` / `TODO(FEAT-11-05E)`).
    pub fn spawn_from_setting_idx(
        &mut self,
        dw_id: u32,
        setting_idx: u32,
        at: Option<(i32, i32)>,
    ) -> Result<EntityKey, WorldError> {
        self.spawn_from_setting_idx_with_kind(dw_id, setting_idx, at, None)
    }

    pub(crate) fn spawn_from_setting_idx_with_kind(
        &mut self,
        dw_id: u32,
        setting_idx: u32,
        at: Option<(i32, i32)>,
        kind_override: Option<NpcKind>,
    ) -> Result<EntityKey, WorldError> {
        let template_id = (setting_idx >> 16) as u16;
        let level = (setting_idx & 0xFFFF) as u16;

        let template = self
            .templates
            .get(template_id)
            .ok_or(WorldError::TemplateNotFound(template_id))?;

        let kind = kind_override.unwrap_or(template.kind);
        // TODO(FEAT-11-01C): Run/jump speeds, stature, and combat frame counts are not present in the shipped npcs.txt.
        // Use verified player speeds from player_setting.ini for players, and engine fallbacks (run: 12, jump: 20, stature: 0) for NPCs.
        let walk_speed = if kind == NpcKind::Player {
            self.templates.player_walk_speed
        } else {
            template.walk_speed
        };
        let run_speed = if kind == NpcKind::Player {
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
            // Template-spawned entities carry no `0x23` identity header; the wire bytes
            // are filled by `on_player_normal_sync` for the local player.
            sex: 0,
            figure: 0,
            kind,
            series,
            camp: 0,
            current_camp: 0,
            name: template.name.clone(),
            title: String::new(),
            tong_name: String::new(),
            tong_title: String::new(),
            stall_name: String::new(),
            // Template spawns have no `0x23`/`0x24` string producers yet; the wire
            // values are filled by `apply_npc_normal`/`apply_player_fields`.
            secondary_name: String::new(),
            npc_res_type: template.npc_res_type.clone(),
            walk_speed,
            run_speed,
            jump_speed,
            life_percent: 100,
            equipment: EntityEquipment::default(),
            dir: 0,
            knockback_speed: 0,
            map_z: 0,
            stature_offset: 0,
            doing: NpcDoing::Stand,
            cur_frame: 0,
            total_frames: 0,
            // No animation resource is loaded at spawn; the composition layer prepares
            // clip-derived budgets via `WorldEntity::prepare_action_durations`
            // (`TASK-11-06-04`, `TODO(FEAT-11-06-08)`).
            action_durations: Default::default(),
            duration_fallbacks: 0,
            target_mps: None,
            spatial,
            region_slot: None,
            last_active_tick: None,
            entity_flags: 0,
            // Template-spawned entities carry no `0x23` state word; the render bit
            // stays clear until the local player's own `0x23` fills it.
            hidden_by_state_flag: false,
            attr_c1: 0,
            attr_c2: 0,
            misc_flags_f0: 0,
            duration_ticks: 0,
            min_flags: Default::default(),
            subworld_index: 0,
            mode_val: 0,
            doing_hint: 0,
            hint_value: 0,
            aux_33dc: 0,
            initial_command_id: 0,
            initial_command_params: [0; 5],
            last_skill_id: 0,
            last_skill_level: 0,
            // Template-spawned entities carry no `0x23`; the mirror stays zeroed until
            // the local player's own `0x23` fills theirs (Task-11-05-02 requirement 10).
            player_normal_sync_mirror: PlayerNormalSyncMirror::default(),
            master: Default::default(),
            linked: Default::default(),
            custom_camp: None,
        };

        self.spawn_entity(entity)
    }

    /// Sets an entity's continuous World Map Pixel Space (MPS) position from a
    /// server sync (`0x23` login position, `0x25` / `0x7E`).
    ///
    /// This is the **server-authoritative** path: unlike client movement it never
    /// rejects a position. The position is committed even when the destination
    /// region is not loaded, in which case the entity is detached
    /// (`region_slot = None`) and re-linked by [`Self::relink_entities`] once the
    /// region enters the pool. If the entity is the local player, the 3x3 window
    /// is recentered around the destination first, mirroring `FUN_005568A0`
    /// (which calls `LoadMap` for the local player before relinking).
    pub fn set_entity_mps_pos(
        &mut self,
        key: EntityKey,
        mps: WorldMpsCoord,
    ) -> Result<(), WorldError> {
        let new_spatial = mps_to_map(mps);
        self.apply_position(key, new_spatial, PositionSource::Server)
    }

    /// Sets an entity's discrete Region/Cell and sub-cell position from a
    /// client-side movement step.
    ///
    /// Transactional: if the destination region is not loaded, returns
    /// `WorldError::RegionNotActive` and leaves coordinates and cell references
    /// untouched, replicating the `m_RegionIndex == -1` rollback in
    /// `KNpc::MoveOneStep` (`VA 0x004A5A00`).
    pub fn set_entity_subcell_pos(
        &mut self,
        key: EntityKey,
        new_spatial: MapCellCoord,
    ) -> Result<(), WorldError> {
        self.apply_position(key, new_spatial, PositionSource::Movement)
    }

    fn apply_position(
        &mut self,
        key: EntityKey,
        new_spatial: MapCellCoord,
        source: PositionSource,
    ) -> Result<(), WorldError> {
        let (old_spatial, kind, is_local) = {
            let entity = self.entities.get(key).ok_or(WorldError::InvalidEntityId)?;
            (entity.spatial, entity.kind, Some(key) == self.local_player)
        };

        if !is_valid_position(&new_spatial) {
            return Err(WorldError::InvalidCellPosition {
                cell_x: new_spatial.cell_x,
                cell_y: new_spatial.cell_y,
                dx_fixed: new_spatial.dx_fixed,
                dy_fixed: new_spatial.dy_fixed,
            });
        }

        // ---- Same region: move the cell reference in place. ----
        if old_spatial.region == new_spatial.region {
            if !self.subworld.is_region_loaded(old_spatial.region) {
                if is_local {
                    // The local player always owns the window (`FUN_005568A0` -> `LoadMap`).
                    self.recenter_region_window(old_spatial.region);
                } else if source == PositionSource::Movement {
                    // An unlinked NPC cannot move: `KNpc::MoveOneStep` bails out with
                    // `m_RegionIndex == -1` and leaves the position untouched.
                    return Err(WorldError::RegionNotActive(old_spatial.region));
                }
            }
            if old_spatial.cell_x != new_spatial.cell_x || old_spatial.cell_y != new_spatial.cell_y
            {
                if let Some(reg) = self.subworld.get_region_mut(new_spatial.region) {
                    if reg.entities.contains(&key) {
                        reg.move_cell_ref(
                            kind,
                            old_spatial.cell_x,
                            old_spatial.cell_y,
                            new_spatial.cell_x,
                            new_spatial.cell_y,
                        );
                    } else {
                        // Detached/orphaned entity: establish membership instead of
                        // decrementing a reference it never owned.
                        reg.add_entity(key, kind, new_spatial.cell_x, new_spatial.cell_y);
                    }
                    let slot = reg.slot_index();
                    if let Some(entity) = self.entities.get_mut(key) {
                        entity.region_slot = Some(slot);
                    }
                }
            }
            if let Some(entity) = self.entities.get_mut(key) {
                entity.spatial = new_spatial;
            }
            return Ok(());
        }

        // ---- Cross-region handover. ----
        // Local player always drives the window (FUN_005568A0 calls LoadMap).
        if is_local && !self.subworld.is_region_loaded(new_spatial.region) {
            self.recenter_region_window(new_spatial.region);
        }

        // Client movement must roll back if the destination is still not loaded.
        if source == PositionSource::Movement && !self.subworld.is_region_loaded(new_spatial.region)
        {
            return Err(WorldError::RegionNotActive(new_spatial.region));
        }

        // Unlink from the old region (duplicate-safe; no-op when it was evicted).
        if let Some(old_reg) = self.subworld.get_region_mut(old_spatial.region) {
            old_reg.remove_entity(key, kind, old_spatial.cell_x, old_spatial.cell_y);
        }

        // Commit the new position. The entity is detached until linked below.
        if let Some(entity) = self.entities.get_mut(key) {
            entity.spatial = new_spatial;
            entity.region_slot = None;
        }

        if let Some(new_reg) = self.subworld.get_region_mut(new_spatial.region) {
            new_reg.add_entity(key, kind, new_spatial.cell_x, new_spatial.cell_y);
            let slot = new_reg.slot_index();
            if let Some(entity) = self.entities.get_mut(key) {
                entity.region_slot = Some(slot);
            }
        }

        if is_local && self.subworld.center_region != Some(new_spatial.region) {
            self.recenter_region_window(new_spatial.region);
        }

        Ok(())
    }

    /// Handles `S2cSyncWorld` (`0x22`) by clearing previous map entities, resetting the subworld,
    /// setting subworld ID and weather, and loading the new center region and active window.
    ///
    /// Grounded in the Kingsoft `0x22` handler (`VA 0x004E2830`): it calls `FUN_00494430` first to
    /// remove all NPCs (`KNpcSet::Remove(idx, 1)`), then `LoadMap` (`VA 0x005541F0`). The packed
    /// `RegionId` unpack is in `LoadMap` (`rx = id & 0xFFFF`, `ry = id >> 16`).
    pub fn sync_world(&mut self, subworld_id: u32, region_id: u32, weather: u8) {
        self.entities.clear();
        self.by_dw_id.clear();
        self.local_player = None;
        self.subworld.reset(subworld_id, weather);

        let center = RegionCoord::from_region_id(region_id);
        self.recenter_region_window(center);
    }

    /// Recenters the 3 x 3 active region window around `new_center`.
    ///
    /// Preserves overlapping and buffered regions in the 15-slot pool.
    /// Remote entities are **never** despawned on a window shift: entities whose
    /// region is evicted are only detached (`region_slot = None`) and stay in
    /// `entities` / `by_dw_id`, replicating `FUN_005AFF10`.
    /// All detached entities whose region is loaded are then re-linked, so an
    /// entity that was created before its region entered the pool becomes active
    /// as soon as the region loads.
    pub fn recenter_region_window(&mut self, new_center: RegionCoord) {
        for entity_key in self.subworld.recenter_window(new_center) {
            if let Some(entity) = self.entities.get_mut(entity_key) {
                entity.region_slot = None;
            }
        }
        self.relink_entities();
    }

    /// Re-links every detached entity whose region is currently loaded.
    ///
    /// This covers both entities spawned before their region entered the pool and
    /// entities detached by pool eviction. It is idempotent and safe to call at any
    /// time (e.g. after movement or protocol handling).
    pub fn relink_entities(&mut self) {
        let pending: Vec<(EntityKey, RegionCoord, i32, i32, NpcKind)> = self
            .entities
            .iter()
            .filter(|(_, entity)| entity.region_slot.is_none())
            .filter(|(_, entity)| self.subworld.is_region_loaded(entity.spatial.region))
            .map(|(key, entity)| {
                (
                    key,
                    entity.spatial.region,
                    entity.spatial.cell_x,
                    entity.spatial.cell_y,
                    entity.kind,
                )
            })
            .collect();

        for (key, region, cell_x, cell_y, kind) in pending {
            if let Some(reg) = self.subworld.get_region_mut(region) {
                reg.add_entity(key, kind, cell_x, cell_y);
                let slot = reg.slot_index();
                if let Some(entity) = self.entities.get_mut(key) {
                    entity.region_slot = Some(slot);
                }
            }
        }
    }

    /// Returns a reference to the **loaded** region matching `coord`
    /// (active 3x3 window or pool buffer).
    #[inline]
    pub fn get_region(&self, coord: RegionCoord) -> Option<&KRegion> {
        self.subworld.get_region(coord)
    }

    /// Returns a mutable reference to the **loaded** region matching `coord`.
    #[inline]
    pub fn get_region_mut(&mut self, coord: RegionCoord) -> Option<&mut KRegion> {
        self.subworld.get_region_mut(coord)
    }

    /// Returns a reference to the region only if it is inside the active 3x3 window.
    #[inline]
    pub fn get_active_region(&self, coord: RegionCoord) -> Option<&KRegion> {
        self.subworld.get_active_region(coord)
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

    /// Evaluates the verified `KNpcSet::GetRelation` prefix for `viewer` and
    /// `target` using generation-safe world entity lookups for pet/master and
    /// linked-entity substitution, plus the `TASK-11-06-34` custom-camp routes.
    ///
    /// The shared [`CustomCampTable`] is the single lookup owner; per-entity
    /// `custom_camp` inputs are read from the resolved entities. When a local
    /// controller exists, unmodeled `Task-11-06-35` team/flag predicates own
    /// precedence and numeric custom conclusions stay unknown.
    #[must_use]
    pub fn evaluate_relation(
        &self,
        viewer: Option<EntityKey>,
        target: Option<EntityKey>,
        ctx: &crate::relation::RelationContext,
    ) -> crate::relation::RelationOutcome {
        crate::relation::evaluate_verified_prefix_with_lookup(
            viewer.and_then(|key| self.get(key)),
            target.and_then(|key| self.get(key)),
            ctx,
            |key| self.get(key),
            &self.custom_camps,
            self.local_player.is_some(),
        )
    }

    /// Returns a borrow of the shared ordered-pair custom-camp lookup.
    #[must_use]
    pub fn custom_camp_table(&self) -> &CustomCampTable {
        &self.custom_camps
    }

    /// Applies the `0x004ed4a0` / `0x005b5290` mutation semantics to the shared
    /// ordered-pair lookup: existing entry with signed negative `value` deletes,
    /// zero/nonnegative overwrites; absent entry with positive `value` inserts,
    /// zero/negative does nothing. Packet DWORDs `+0x1/+0x5/+0x9` map to
    /// `(key1, key2, value)`. Opcode dispatch remains a next probe
    /// (`TODO(FEAT-11-06-34)`); this is the authoritative world-side owner.
    pub fn update_custom_camp_entry(&mut self, key1: u32, key2: u32, value: i32) {
        self.custom_camps.update(key1, key2, value);
    }

    /// Applies the `0x004ed4e0` producer semantics: resolves the entity by
    /// `dw_id` (via `0x496b30`-equivalent generation-safe lookup) and writes
    /// packet DWORD `+0x5` to `[npc+0xb0]` as `Some(value)`, including observed
    /// zero. Returns `false` when the entity is missing/stale. Opcode dispatch
    /// and framing for this handler remain a next probe
    /// (`TODO(FEAT-11-06-34)`); this method is the authoritative world-side
    /// owner wired before closure.
    pub fn set_custom_camp_by_dw_id(&mut self, dw_id: u32, value: u32) -> bool {
        let Some(key) = self.by_dw_id.get(&dw_id).copied() else {
            return false;
        };
        let Some(entity) = self.entities.get_mut(key) else {
            return false;
        };
        entity.custom_camp = Some(value);
        true
    }

    /// Returns the total count of entities in the world arena.
    pub fn entity_count(&self) -> usize {
        self.entities.len()
    }

    /// Returns the transient lifetime in simulation ticks assigned by the `0x40`
    /// `S2C_NpcSyncWithoutPos` handler (`duration_s * 18`, `[npc+0x38e0]`).
    ///
    /// `None` when `dw_id` is unknown. Task-11-07 consumes this to expire transient
    /// entities; `0` means "no pending transient lifetime".
    pub fn entity_duration_ticks(&self, dw_id: u32) -> Option<u32> {
        let key = self.by_dw_id.get(&dw_id).copied()?;
        self.entities.get(key).map(|entity| entity.duration_ticks)
    }

    /// Returns the diagnostic count of commands that used the tracked
    /// [`crate::fsm::DEFAULT_UNLINKED_ACTION_FRAMES`] fallback because no clip
    /// metadata was prepared for the entity (`TASK-11-06-04`).
    ///
    /// `None` when `dw_id` is unknown. A non-zero value is the observable
    /// signal that a spawn/action path ran before resource preparation; it is
    /// diagnostics only and never changes timing.
    pub fn duration_fallback_count(&self, dw_id: u32) -> Option<u32> {
        let key = self.by_dw_id.get(&dw_id).copied()?;
        self.entities
            .get(key)
            .map(|entity| entity.duration_fallbacks)
    }

    /// Prepares one entity's deterministic action durations from immutable
    /// clip metadata (`TASK-11-06-04` composition hook).
    ///
    /// Returns `None` when the entity is unknown. This is the single entry
    /// point for duration preparation: it delegates to
    /// [`WorldEntity::prepare_action_durations`], so no caller can build a
    /// second clip table. Planned callers: the `TASK-11-07` spawn/frame
    /// ingestion and `TASK-11-06-08` resource identity changes.
    pub fn prepare_action_durations(
        &mut self,
        key: EntityKey,
        clips: &[crate::visual_action::VisualClipMetadata],
    ) -> Option<crate::action_duration::DurationPreparation> {
        self.entities
            .get_mut(key)
            .map(|entity| entity.prepare_action_durations(clips))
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
            // Unlink from region occupancy (no-op when the owning region was evicted).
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
    ///
    /// Returns `false` (and leaves the previous designation untouched) when `key`
    /// does not belong to a live entity, preventing a dangling protection key.
    pub fn set_local_player(&mut self, key: EntityKey) -> bool {
        if self.entities.contains_key(key) {
            self.local_player = Some(key);
            true
        } else {
            false
        }
    }

    /// Dispatches an [`NpcCommand`] to an entity, respecting authoritative state priority guards.
    ///
    /// Returns:
    /// - `Ok(true)` if the command was accepted and applied.
    /// - `Ok(false)` if the command was rejected by state priority guards (e.g. voluntary move while dead/hurt).
    /// - `Err(WorldError::InvalidEntityId)` if the entity does not exist.
    pub fn send_command(&mut self, key: EntityKey, cmd: NpcCommand) -> Result<bool, WorldError> {
        let entity = self
            .entities
            .get_mut(key)
            .ok_or(WorldError::InvalidEntityId)?;
        Ok(entity.apply_command(cmd))
    }

    /// Advances an entity's finite state machine and movement by one 18 TPS simulation tick.
    ///
    /// - Advances `cur_frame`.
    /// - For movement states (`Walk`, `Run`, `Jump`, `MovePos`, `KnockBack`, `Drag`), executes
    ///   `move_one_step` and updates `spatial` and `region_slot` via `set_entity_subcell_pos`.
    ///   Transitions to `NpcDoing::Stand` upon arrival.
    /// - For timed states (`Attack`, `Cast`, `Hurt`, `GetUp`, `Hurt2`, `Special*`, `Revive`),
    ///   transitions to `NpcDoing::Stand` when `cur_frame >= total_frames`.
    /// - For `Knockdown` (`10`), transitions into `NpcDoing::GetUp` (`11`, `0x1b = 27` frames)
    ///   when `cur_frame >= total_frames` (`VA 0x004a6c75..0x004a6c86 -> 0x004a40b0`).
    /// - For terminal states (`Death` `5`, `Corpse` `6`), holds state and clamps `cur_frame`
    ///   instead of returning to `Stand` (`0x004a6c62` skips `OnStand` for `5`).
    pub fn step_entity_fsm(&mut self, key: EntityKey) -> Result<(), WorldError> {
        let (target, speed, is_movement) = {
            let entity = self.entities.get(key).ok_or(WorldError::InvalidEntityId)?;
            match entity.doing {
                NpcDoing::Walk => (entity.target_mps, entity.walk_speed, true),
                NpcDoing::Run => (entity.target_mps, entity.run_speed, true),
                NpcDoing::Jump => (entity.target_mps, entity.jump_speed, true),
                NpcDoing::MovePos => (entity.target_mps, entity.walk_speed, true),
                NpcDoing::KnockBack => {
                    let speed = if entity.knockback_speed > 0 {
                        entity.knockback_speed
                    } else {
                        entity.walk_speed
                    };
                    (entity.target_mps, speed, true)
                }
                NpcDoing::Drag => (entity.target_mps, entity.walk_speed, true),
                _ => (None, 0, false),
            }
        };

        if is_movement {
            let Some((tx, ty)) = target else {
                if let Some(entity) = self.entities.get_mut(key) {
                    entity.doing = NpcDoing::Stand;
                    entity.target_mps = None;
                    entity.knockback_speed = 0;
                    entity.cur_frame = 0;
                    entity.total_frames = 0;
                }
                return Ok(());
            };

            let spatial = {
                let entity = self.entities.get(key).ok_or(WorldError::InvalidEntityId)?;
                entity.spatial
            };

            let step = move_one_step(&spatial, tx, ty, speed);

            match self.set_entity_subcell_pos(key, step.next_spatial) {
                Ok(()) => {
                    if let Some(entity) = self.entities.get_mut(key) {
                        entity.dir = step.dir;
                        if step.reached {
                            entity.doing = NpcDoing::Stand;
                            entity.target_mps = None;
                            entity.knockback_speed = 0;
                            entity.cur_frame = 0;
                            entity.total_frames = 0;
                        } else {
                            entity.cur_frame = entity.cur_frame.wrapping_add(1);
                        }
                    }
                    Ok(())
                }
                Err(WorldError::RegionNotActive(r)) => {
                    // Cannot move into unloaded region: stop at boundary and transition to Stand
                    if let Some(entity) = self.entities.get_mut(key) {
                        entity.doing = NpcDoing::Stand;
                        entity.target_mps = None;
                        entity.knockback_speed = 0;
                        entity.cur_frame = 0;
                        entity.total_frames = 0;
                    }
                    Err(WorldError::RegionNotActive(r))
                }
                Err(e) => Err(e),
            }
        } else {
            let entity = self
                .entities
                .get_mut(key)
                .ok_or(WorldError::InvalidEntityId)?;
            match entity.doing {
                NpcDoing::Attack
                | NpcDoing::Cast
                | NpcDoing::Hurt
                | NpcDoing::GetUp
                | NpcDoing::Hurt2
                | NpcDoing::SpecialSkill
                | NpcDoing::Special1
                | NpcDoing::Special2
                | NpcDoing::Special3
                | NpcDoing::Special4
                | NpcDoing::RunAttack
                | NpcDoing::ManyAttack
                | NpcDoing::JumpAttack
                | NpcDoing::RunAttackMagic
                | NpcDoing::Revive => {
                    entity.cur_frame += 1;
                    let total = entity.total_frames.max(1);
                    if entity.cur_frame >= total {
                        entity.doing = NpcDoing::Stand;
                        entity.cur_frame = 0;
                        entity.total_frames = 0;
                    }
                }
                NpcDoing::Knockdown => {
                    entity.cur_frame += 1;
                    let total = entity.total_frames.max(1);
                    if entity.cur_frame >= total {
                        // VA 0x004a6c75..0x004a6c86 -> 0x004a40b0: transitions Knockdown (10)
                        // into GetUp (11) with literal 0x1b (27) frames.
                        entity.doing = NpcDoing::GetUp;
                        entity.cur_frame = 0;
                        entity.total_frames = 0x1b;
                    }
                }
                NpcDoing::Death => {
                    let total = entity.total_frames.max(1);
                    entity.cur_frame = (entity.cur_frame + 1).min(total);
                }
                NpcDoing::Corpse => {
                    entity.cur_frame = (entity.cur_frame + 1).min(entity.total_frames);
                }
                NpcDoing::Stand
                | NpcDoing::Stall
                | NpcDoing::Pet
                | NpcDoing::None
                | NpcDoing::None2 => {
                    entity.cur_frame = entity.cur_frame.wrapping_add(1);
                }
                _ => {
                    entity.cur_frame = entity.cur_frame.wrapping_add(1);
                }
            }
            Ok(())
        }
    }
}
