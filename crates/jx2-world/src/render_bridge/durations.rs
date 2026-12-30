use super::*;

/// Visual identity subset that governs `.ani` action clip durations (`prepare_entity_durations`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum DurationIdentity {
    Player {
        body_type: CharacterBodyType,
        mounted: bool,
        weapon: i16,
    },
    NormalNpc {
        display_type: String,
    },
}

/// Derives the duration-relevant visual identity from authoritative world state.
pub(crate) fn duration_identity(
    entity: &WorldEntity,
    templates: &NpcTemplateTable,
) -> DurationIdentity {
    if entity.kind == NpcKind::Player {
        DurationIdentity::Player {
            body_type: select_player_body(entity.figure, entity.sex).body_type,
            mounted: entity.equipment.is_riding,
            weapon: entity.equipment.ids.weapon,
        }
    } else {
        let display_type = templates
            .res_type_override(&entity.title)
            .unwrap_or(entity.npc_res_type.as_str())
            .to_string();
        DurationIdentity::NormalNpc { display_type }
    }
}

/// Visual identity subset that governs `WorldEntity::stature_offset` (`sync_entity_stature`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StatureIdentity {
    pub is_player: bool,
    pub display_type: String,
    pub mounted: bool,
    pub horse_id: i16,
}

/// Derives the stature-relevant visual identity from authoritative world state.
pub(crate) fn stature_identity(
    entity: &WorldEntity,
    templates: &NpcTemplateTable,
) -> StatureIdentity {
    let is_player = entity.kind == NpcKind::Player;
    let display_type = if is_player {
        select_player_body(entity.figure, entity.sex)
            .body_type
            .as_str()
            .to_string()
    } else {
        templates
            .res_type_override(&entity.title)
            .unwrap_or(entity.npc_res_type.as_str())
            .to_string()
    };
    StatureIdentity {
        is_player,
        display_type,
        mounted: entity.equipment.is_riding,
        horse_id: entity.equipment.ids.horse,
    }
}

impl WorldRenderBridge {
    /// Resolves and writes `WorldEntity::stature_offset` from `人物类型.txt`, mounted `+35`,
    /// and `特殊坐骑动作路径表.txt` (`0x005f3a90..0x005f3b63`).
    /// See `docs/evidence/overhead-nameplate-stature-height.md` (§2.2–2.3).
    pub fn sync_entity_stature(&self, world: &mut WorldState, key: EntityKey) -> Option<i32> {
        let id = stature_identity(world.get(key)?, &world.templates);
        let height = self.registry.resolve_stature_height(
            &id.display_type,
            id.mounted,
            i32::from(id.horse_id),
        );
        if let Some(entity) = world.get_mut(key) {
            entity.stature_offset = height;
        }
        Some(height)
    }

    /// Populates `WorldEntity::action_durations` from cached `.ani` clip metadata without loading
    /// meshes, materials, or textures, caching the resulting inventory by [`DurationIdentity`].
    pub fn prepare_entity_durations(
        &mut self,
        world: &mut WorldState,
        key: EntityKey,
    ) -> Option<DurationPreparation> {
        let identity = {
            let entity = world.get(key)?;
            duration_identity(entity, &world.templates)
        };

        if let Some(cached) = self.duration_cache.get(&identity) {
            return world.prepare_action_durations(key, cached);
        }

        let mut seen_actions = HashSet::new();
        let mut distinct_actions = Vec::new();
        for entry in full_action_inventory() {
            if seen_actions.insert(entry.action) {
                distinct_actions.push(entry.action);
            }
        }

        let mut clips = Vec::new();
        match &identity {
            DurationIdentity::Player {
                body_type,
                mounted,
                weapon,
            } => {
                let ids = PlayerEquipmentIds {
                    weapon: *weapon,
                    horse: i16::from(*mounted),
                    show_coat: true,
                    ..PlayerEquipmentIds::default()
                };
                for action in distinct_actions {
                    let Ok(resolved) = self.registry.resolve_player_paperdoll_with_clip_override(
                        &self.vfs, *body_type, &ids, action, None,
                    ) else {
                        continue;
                    };
                    let Ok(anim_set) = self
                        .npc_cache
                        .load_animation_raw(&self.vfs, &resolved.body_ani_path)
                    else {
                        continue;
                    };
                    let clip_name = clip_name_from_ani_path(&resolved.body_ani_path);
                    if let Some(clip) = anim_set.find_clip(clip_name) {
                        if let Some(meta) =
                            clip_metadata_from_clip(action, clip, resolved.speed_percent)
                        {
                            clips.push(meta);
                        }
                    }
                }
            }
            DurationIdentity::NormalNpc { display_type } => {
                for action in distinct_actions {
                    let Ok(resolved) = self.registry.resolve_normal_npc(display_type, action)
                    else {
                        continue;
                    };
                    let Ok(anim_set) = self
                        .npc_cache
                        .load_animation_raw(&self.vfs, &resolved.ani_path)
                    else {
                        continue;
                    };
                    if let Some(clip) = anim_set.find_clip(&resolved.clip_name) {
                        if let Some(meta) =
                            clip_metadata_from_clip(action, clip, resolved.speed_percent)
                        {
                            clips.push(meta);
                        }
                    }
                }
            }
        }

        let prep = world.prepare_action_durations(key, &clips);
        self.duration_cache.insert(identity, clips);
        prep
    }
}
