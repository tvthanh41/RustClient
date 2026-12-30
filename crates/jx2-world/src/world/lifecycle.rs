use super::*;

/// Origin of a position change, which selects the handover semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PositionSource {
    /// Client-predicted movement: reject an unloaded destination and roll back
    /// (replicates `KNpc::MoveOneStep`).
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

fn strip_item_link_tags(input: &str) -> String {
    const OPEN: &str = "<item=";
    const CLOSE: &str = "</item>";
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    while let Some(rel) = input[cursor..].find(OPEN) {
        let tag_start = cursor + rel;
        let header_start = tag_start + OPEN.len();
        if let Some(rel_gt) = input[header_start..].find('>') {
            let header = &input[header_start..header_start + rel_gt];
            let label_start = header_start + rel_gt + 1;
            let mut parts = header.split(',');
            let valid_triple = parts
                .next()
                .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
                && parts
                    .next()
                    .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
                && parts
                    .next()
                    .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
                && parts.next().is_none();
            if valid_triple {
                if let Some(rel_close) = input[label_start..].find(CLOSE) {
                    let close_start = label_start + rel_close;
                    out.push_str(&input[cursor..tag_start]);
                    out.push_str(&input[label_start..close_start]);
                    cursor = close_start + CLOSE.len();
                    continue;
                }
            }
        }
        out.push_str(&input[cursor..header_start]);
        cursor = header_start;
    }
    out.push_str(&input[cursor..]);
    out
}

impl WorldState {
    #[must_use]
    pub fn with_skills(mut self, skills: SkillTable) -> Self {
        self.skills = skills;
        self.skill_level_cache.clear();
        self
    }

    /// Attaches the VFS used for lazy-cached `SkillLevelData` Lua resolution during missile spawns.
    pub fn set_vfs(&mut self, vfs: Arc<VirtualFileSystem>) {
        self.vfs = Some(vfs);
        self.skill_level_cache.clear();
    }

    /// Loads the world catalog used by NPC skill validation. Legacy anchor: 0x0046ce80.
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, WorldError> {
        let templates = NpcTemplateTable::from_vfs(vfs)?;
        let skills = SkillTable::from_vfs(vfs)?;
        let skill_mutex = jx2_combat::SkillMutexTable::from_vfs(vfs)?;
        let missile_table = match jx2_combat::MissileTable::from_vfs(vfs) {
            Ok(table) => table,
            Err(jx2_combat::CombatError::Data(jx2_data::DataError::FileNotFound(_))) => {
                jx2_combat::MissileTable::empty()
            }
            Err(err) => return Err(WorldError::Combat(err)),
        };
        let status_titles = jx2_combat::SkillStateTitleTable::from_vfs(vfs)?;
        let mut world = Self::new(templates).with_skills(skills);
        world.skill_mutex = skill_mutex;
        world.missile_table = missile_table;
        world.status_titles = status_titles;
        world
            .ground_objects
            .set_kind_table(ObjDataKindTable::load_from_vfs(vfs));
        world.combat_formula = crate::attr_tables::GlobalCombatFormulaConfig::from_vfs(vfs);
        world.level_exp = crate::attr_tables::LevelExpTable::from_vfs(vfs);
        world.title_table = crate::attr_tables::PlayerTitleTable::from_vfs(vfs);
        world.reborn_table = crate::attr_tables::PlayerRebornTable::from_vfs(vfs);
        world.progression_tables = jx2_item::ProgressionCatalog::load_from_vfs(vfs);
        world.npc_effects = crate::player_effect::NpcEffectTable::from_vfs(vfs).unwrap_or_default();
        Ok(world)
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
    /// Resolves `setting_idx` by full 32-bit `g_FileName2Id` template name hash first
    /// (using `client_stats.level` from `npcs.txt`, falling back to `1` when absent or `0`),
    /// falling back to `(setting_idx >> 16)` as `template_id` and
    /// `(setting_idx & 0xFFFF)` as `level` when no hash matches.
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
        let (template, matched_by_hash) = self
            .templates
            .resolve_by_setting_idx(setting_idx)
            .ok_or(WorldError::TemplateNotFound((setting_idx >> 16) as u16))?;
        let template_id = template.template_id;
        // `S2cNpcNormalSync` carries no level byte; on a hash match read `client_stats.level` (fallback 1).
        let level = if matched_by_hash {
            self.templates
                .client_stats(template_id)
                .map(|stats| stats.level)
                .filter(|&lvl| lvl > 0)
                .unwrap_or(1)
        } else {
            (setting_idx & 0xFFFF) as u16
        };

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
            template_id,
            level,
            kind,
            series,
            name: self
                .templates
                .resolve_display_name(&template.name)
                .to_string(),
            npc_res_type: if !template.npc_res_type.is_empty() {
                template.npc_res_type.clone()
            } else {
                template.replace_res.clone()
            },
            walk_speed,
            run_speed,
            jump_speed,
            spatial,
            ..WorldEntity::new_baseline(dw_id)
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
    /// is recentered around the destination first (loading the map for the local
    /// player before relinking).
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
    /// `KNpc::MoveOneStep`.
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
        let (old_spatial, kind, is_local, was_detached) = {
            let entity = self.entities.get(key).ok_or(WorldError::InvalidEntityId)?;
            (
                entity.spatial,
                entity.kind,
                Some(key) == self.local_player,
                entity.region_slot.is_none(),
            )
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
                    // The local player always owns the window (triggers map load).
                    self.recenter_region_window(old_spatial.region);
                } else if source == PositionSource::Movement {
                    // An unlinked NPC cannot move; bail out and leave position untouched.
                    return Err(WorldError::RegionNotActive(old_spatial.region));
                }
            }
            if old_spatial.cell_x != new_spatial.cell_x
                || old_spatial.cell_y != new_spatial.cell_y
                || was_detached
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
        // Local player always drives the window.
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

    /// Handles `S2cSyncWorld` (`0x22`) by removing non-local entities, detaching the
    /// preserved local player (`region_slot = None`), clearing transient map/cast/missile
    /// state while keeping local persistent buff effects, resetting the subworld, and
    /// loading the new center window without relinking old-map coordinates.
    pub fn sync_world(&mut self, subworld_id: u32, region_id: u32, weather: u8) {
        let preserved = self
            .local_player
            .and_then(|key| self.entities.get(key).map(|e| (key, e.dw_id)));
        let local_key = preserved.map(|(k, _)| k);
        let local_dw_id = preserved.map(|(_, id)| id);

        self.entities.retain(|key, _| Some(key) == local_key);
        self.by_dw_id.retain(|_, key| Some(*key) == local_key);
        self.side_tables
            .entity_attrs
            .retain(|key, _| Some(*key) == local_key);
        self.side_tables
            .state_effects_ac0
            .retain(|key, _| Some(*key) == local_key);
        self.side_tables
            .state_effects_ae0
            .retain(|key, _| Some(*key) == local_key);
        self.side_tables
            .mount_auras
            .retain(|key, _| Some(*key) == local_key);
        self.counterparts.verified_absent_counterparts.clear();
        self.counterparts.remote_counterparts.clear();
        self.local_player = local_key;
        self.selected_entity = None;
        if self
            .counterparts
            .local_counterpart
            .is_some_and(|cp| Some(cp.entity_key) != local_key)
        {
            self.counterparts.local_counterpart = None;
        }

        if let Some(entity) = local_key.and_then(|k| self.entities.get_mut(k)) {
            entity.region_slot = None;
            entity.doing = NpcDoing::Stand;
            entity.target_mps = None;
            entity.active_cast = None;
            entity.leap = None;
            entity.rush = None;
            entity.cur_frame = 0;
            entity.total_frames = 0;
            entity.knockback_speed = 0;
            entity.last_attack_target = None;
            entity.local_path_finder.reset();
            entity.overhead_feedback = Default::default();
        }

        self.obstacle_grid = None;
        self.cast_release_events.clear();
        self.sub_skill_cast_events.clear();
        self.pending_missile_spawns.clear();
        self.skill_effects.retain(|fx| {
            local_dw_id
                .is_some_and(|id| matches!(fx.persist_owner, Some((owner_id, _)) if owner_id == id))
        });
        self.audio.pending_skill_audio.clear();
        self.audio.ready_skill_audio.clear();
        self.audio.pending_missile_audio.clear();
        let mut stopped_remote_persists: Vec<(u32, u16)> = self
            .audio
            .active_persist_audio
            .iter()
            .copied()
            .filter(|&(owner_id, _)| Some(owner_id) != local_dw_id)
            .collect();
        stopped_remote_persists.sort_unstable();
        for (owner_dw_id, skill_id) in stopped_remote_persists {
            self.audio
                .active_persist_audio
                .remove(&(owner_dw_id, skill_id));
            self.queue_skill_audio(SkillAudioCommand::StopPersist {
                owner_dw_id,
                skill_id,
            });
        }
        self.presented_burst_casts.clear();
        self.spawned_burst_missiles.clear();
        self.combo_windows.clear();
        self.missiles.clear();
        self.ground_objects.clear();
        self.subworld.reset(subworld_id, weather);

        let center = RegionCoord::from_region_id(region_id);
        let _ = self.subworld.recenter_window(center);
    }

    /// Recenters the 3 x 3 active region window around `new_center`.
    ///
    /// Preserves overlapping and buffered regions in the 15-slot pool.
    /// Remote entities are **never** despawned on a window shift: entities whose
    /// region is evicted are only detached (`region_slot = None`) and stay in
    /// `entities` / `by_dw_id`.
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

    /// Split-borrows a mutable entity alongside the immutable NPC template table.
    pub(crate) fn entity_and_templates_mut(
        &mut self,
        key: EntityKey,
    ) -> Option<(&mut WorldEntity, &NpcTemplateTable)> {
        self.entities
            .get_mut(key)
            .map(|entity| (entity, &self.templates))
    }

    /// Looks up the generational `EntityKey` corresponding to a server `dw_id`.
    pub fn get_by_dw_id(&self, dw_id: u32) -> Option<EntityKey> {
        self.by_dw_id.get(&dw_id).copied()
    }

    /// Returns the currently selected world entity key, if any.
    #[must_use]
    pub fn selected_entity(&self) -> Option<EntityKey> {
        self.selected_entity
    }

    /// Selects a live AOI entity by server `dw_id` (`0x0040c640..0x0040c665`),
    /// returning `false` without clearing the existing selection when missing.
    pub fn select_entity_by_dw_id(&mut self, dw_id: u32) -> bool {
        let Some(key) = self
            .get_by_dw_id(dw_id)
            .filter(|&k| self.entities.contains_key(k))
        else {
            return false;
        };
        self.selected_entity = Some(key);
        true
    }

    /// Returns all live entities currently linked inside the active 3x3 region window,
    /// deduplicated by `EntityKey` and sorted deterministically by `dw_id`.
    ///
    /// Detached entities (`region_slot == None`) and entities in the 6 inactive buffered
    /// pool slots are excluded.
    #[must_use]
    pub fn active_entities(&self) -> Vec<(EntityKey, &WorldEntity)> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for reg in self.subworld.active_regions() {
            for &key in &reg.entities {
                if seen.insert(key) {
                    if let Some(entity) = self.entities.get(key) {
                        out.push((key, entity));
                    }
                }
            }
        }
        out.sort_by_key(|(_, entity)| entity.dw_id);
        out
    }

    /// Populates `seen` and `out` with all currently active entity keys in the 9-region window,
    /// deduplicated and sorted deterministically by `dw_id`, reusing caller-owned buffers.
    pub fn collect_active_entity_keys_into(
        &self,
        seen: &mut HashSet<EntityKey>,
        out: &mut Vec<EntityKey>,
    ) {
        seen.clear();
        out.clear();
        for reg in self.subworld.active_regions() {
            for &key in &reg.entities {
                if self.entities.contains_key(key) && seen.insert(key) {
                    out.push(key);
                }
            }
        }
        out.sort_by_key(|&key| {
            self.entities
                .get(key)
                .map_or(u32::MAX, |entity| entity.dw_id)
        });
    }

    /// Updates `WorldEntity.secondary_name` (stall banner) for `npc_dw_id` (`S2C 0x59` / `0x5b`,
    /// `z_unpacked.exe 0x004ecdb0 -> KNpc::SetStallName 0x004abc00`).
    pub fn set_entity_stall_banner(&mut self, npc_dw_id: u32, banner_utf8: String) -> bool {
        let Some(key) = self.by_dw_id.get(&npc_dw_id).copied() else {
            return false;
        };
        let Some(entity) = self.entities.get_mut(key) else {
            return false;
        };
        entity.secondary_name = banner_utf8;
        true
    }

    /// Returns the entity's current `stall_state` (`KNpc+0x2a8`), or `None` if not in world.
    #[must_use]
    pub fn entity_stall_state(&self, npc_dw_id: u32) -> Option<u8> {
        let key = self.by_dw_id.get(&npc_dw_id).copied()?;
        self.entities.get(key).map(|entity| entity.stall_state)
    }

    /// Returns parsed `npcs.txt` client stats for the entity's `template_id`, if present.
    #[must_use]
    pub fn npc_client_stats(&self, key: EntityKey) -> Option<&crate::template::NpcClientStats> {
        let entity = self.entities.get(key)?;
        self.templates.client_stats(entity.template_id)
    }

    /// Returns the entity's current overhead stall banner (`WorldEntity.secondary_name`), or `None` if not in world.
    #[must_use]
    pub fn entity_stall_banner(&self, npc_dw_id: u32) -> Option<&str> {
        let key = self.by_dw_id.get(&npc_dw_id).copied()?;
        self.entities
            .get(key)
            .map(|entity| entity.secondary_name.as_str())
    }

    /// Returns the total count of entities in the world arena.
    pub fn entity_count(&self) -> usize {
        self.entities.len()
    }

    /// Recomputes overhead quest markers on all live NPCs using `lookup(npc_name)`,
    /// clearing markers for the local player, dead/corpse entities, players, monsters,
    /// and unnamed entities.
    pub fn sync_npc_quest_markers(&mut self, lookup: impl Fn(&str) -> Option<NpcQuestMarker>) {
        let local_player = self.local_player;
        for (key, entity) in &mut self.entities {
            let excluded = Some(key) == local_player
                || matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse)
                || matches!(
                    entity.kind,
                    NpcKind::Player | NpcKind::Monster | NpcKind::MonsterLow
                )
                || entity.name.trim().is_empty();
            entity.quest_marker = if excluded { None } else { lookup(&entity.name) };
        }
    }

    /// Attaches a transient overhead chat bubble (`DEFAULT_CHAT_BUBBLE_TICKS`) to the matching
    /// live player entity by name, stripping `<item=g,d,p>label</item>` tags to `label`.
    pub fn set_player_chat_bubble_by_name(
        &mut self,
        sender_name: &str,
        text: String,
        current_tick: u64,
    ) -> bool {
        if sender_name.is_empty() {
            return false;
        }
        let clean = strip_item_link_tags(&text);
        if clean.is_empty() {
            return false;
        }
        let Some(entity) = self.entities.values_mut().find(|e| {
            e.kind == NpcKind::Player
                && !matches!(e.doing, NpcDoing::Death | NpcDoing::Corpse)
                && e.name == sender_name
        }) else {
            return false;
        };
        entity.chat_bubble = Some(EntityChatBubble {
            text: clean,
            spawn_tick: current_tick,
            duration_ticks: DEFAULT_CHAT_BUBBLE_TICKS,
        });
        true
    }

    /// Returns the transient lifetime in simulation ticks assigned by the `0x40`
    /// `S2C_NpcSyncWithoutPos` handler (`duration_s * 18`, `KNpc+0x38e0`).
    ///
    /// `None` when `dw_id` is unknown; `0` means no pending transient lifetime.
    /// `KNpc::Activate` (`0x0049c690`) has no client-side expiry reader for `+0x38e0`
    /// (`docs/evidence/world-tick-activation-and-guard.md` claim 8); server `0x29`
    /// (`S2C_NpcRemoveSync`) remains authoritative for despawning.
    pub fn entity_duration_ticks(&self, dw_id: u32) -> Option<u32> {
        let key = self.by_dw_id.get(&dw_id).copied()?;
        self.entities.get(key).map(|entity| entity.duration_ticks)
    }

    /// Returns the diagnostic count of commands that used the fallback duration
    /// because no clip metadata was prepared for the entity.
    ///
    /// `None` when `dw_id` is unknown.
    pub fn duration_fallback_count(&self, dw_id: u32) -> Option<u32> {
        let key = self.by_dw_id.get(&dw_id).copied()?;
        self.entities
            .get(key)
            .map(|entity| entity.duration_fallbacks)
    }

    /// Prepares one entity's deterministic action durations from immutable
    /// clip metadata.
    ///
    /// Returns `None` when the entity is unknown. This delegates to
    /// [`WorldEntity::prepare_action_durations`].
    /// Callers: `WorldSimulation::feed_network_frame` -> `WorldRenderBridge::prepare_entity_durations`.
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
        self.counterparts.verified_absent_counterparts.remove(&key);
        self.counterparts.remote_counterparts.remove(&key);
        self.presented_burst_casts.remove(&key);
        self.spawned_burst_missiles.remove(&key);
        self.combo_windows.remove(&key);
        self.side_tables.entity_attrs.remove(&key);
        self.side_tables.state_effects_ac0.remove(&key);
        self.side_tables.state_effects_ae0.remove(&key);
        self.side_tables.mount_auras.remove(&key);
        if Some(key) == self.local_player {
            self.local_player = None;
            self.reconcile_local_skills_owner(None);
        }
        if Some(key) == self.selected_entity {
            self.selected_entity = None;
        }
        if self
            .counterparts
            .local_counterpart
            .is_some_and(|cp| cp.entity_key == key)
        {
            self.counterparts.local_counterpart = None;
            self.local_team = LocalTeamState::Unowned;
            self.local_pk = LocalPkState::Unowned;
            self.local_effect_state = LocalPlayerEffectState::Unowned;
            self.reconcile_local_skills_owner(None);
        }
        if let Some(entity) = self.entities.remove(key) {
            self.by_dw_id.remove(&entity.dw_id);
            self.clear_entity_persist_effects(entity.dw_id);
            self.missiles.remove_by_linked_npc_id(entity.dw_id);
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
        let Some(dw_id) = self.entities.get(key).map(|entity| entity.dw_id) else {
            return false;
        };
        self.reconcile_local_skills_owner(Some(dw_id));
        self.local_player = Some(key);
        self.counterparts.verified_absent_counterparts.remove(&key);
        self.counterparts.remote_counterparts.remove(&key);
        if self
            .counterparts
            .local_counterpart
            .is_some_and(|cp| cp.entity_key != key)
        {
            self.counterparts.local_counterpart = None;
            self.local_team = LocalTeamState::Unowned;
            self.local_pk = LocalPkState::Unowned;
            self.local_effect_state = LocalPlayerEffectState::Unowned;
        }
        true
    }
}
