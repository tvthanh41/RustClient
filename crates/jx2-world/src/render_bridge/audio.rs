use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ActiveLocalFootstepLoop {
    key: EntityKey,
    entity_dw_id: u32,
    sound_table_row: usize,
    world_mps: (i32, i32),
}

impl AudioTransitionState {
    pub(super) fn retain_active_audio(
        &mut self,
        active_keys: &HashSet<EntityKey>,
        world: &WorldState,
        out: &mut RenderFrame,
    ) {
        if let Some(active) = self.active_local_footstep_loop {
            if !active_keys.contains(&active.key) || world.local_player != Some(active.key) {
                let world_mps = world.get(active.key).map_or(active.world_mps, |entity| {
                    let mps = entity_world_mps(entity);
                    (mps.x, mps.y)
                });
                out.npc_action_audio_events.push(NpcActionAudioEvent {
                    entity_dw_id: active.entity_dw_id,
                    sound_table_row: active.sound_table_row,
                    action_index: logical_action_index(LogicalAction::NormalStand),
                    world_mps,
                    looping: false,
                    stop_loop: true,
                });
                self.active_local_footstep_loop = None;
            }
        }
        self.prev_entity_actions
            .retain(|key, _| active_keys.contains(key));
    }

    pub(super) fn collect_game_audio_events(
        &mut self,
        world: &WorldState,
        out: &mut Vec<GameAudioEvent>,
    ) {
        self.seen_ground_drop_obj_ids
            .retain(|obj_id| world.ground_objects.get(*obj_id).is_some());
        let mut new_drops: Vec<(u32, u32)> = world
            .ground_objects
            .iter()
            .filter(|obj| {
                obj.should_play_drop_sound() && !self.seen_ground_drop_obj_ids.contains(&obj.obj_id)
            })
            .map(|obj| (obj.obj_id, u32::from(obj.color_or_flag).min(8)))
            .collect();
        new_drops.sort_unstable_by_key(|(obj_id, _)| *obj_id);
        for (obj_id, sound_index) in new_drops {
            self.seen_ground_drop_obj_ids.insert(obj_id);
            out.push(GameAudioEvent::GroundDrop {
                obj_id,
                sound_index,
            });
        }

        let Some(local_key) = world.local_player else {
            self.prev_local_level = None;
            self.prev_local_skills = None;
            return;
        };
        let Some(local) = world.get(local_key) else {
            self.prev_local_level = None;
            self.prev_local_skills = None;
            return;
        };

        if let Some((prev_id, prev_lvl)) = self.prev_local_level {
            if prev_id == local.dw_id && local.level > prev_lvl {
                out.push(GameAudioEvent::LevelUp {
                    new_level: local.level,
                });
            }
        }
        self.prev_local_level = Some((local.dw_id, local.level));

        match &mut self.prev_local_skills {
            Some((prev_id, seen_skills)) if *prev_id == local.dw_id => {
                for (skill_id, _) in world.local_skills.learned_levels() {
                    if seen_skills.insert(skill_id) {
                        out.push(GameAudioEvent::LearnSkill { skill_id });
                    }
                }
            }
            _ => {
                let initial = world
                    .local_skills
                    .learned_levels()
                    .map(|(skill_id, _)| skill_id)
                    .collect();
                self.prev_local_skills = Some((local.dw_id, initial));
            }
        }
    }

    pub(super) fn collect_entity_action_audio(
        &mut self,
        registry: &NpcResRegistry,
        world: &WorldState,
        key: EntityKey,
        entity: &WorldEntity,
        world_mps: (i32, i32),
        out: &mut Vec<NpcActionAudioEvent>,
    ) {
        let doing = entity.doing;
        let action = doing.to_logical_action();
        let current = (doing, action);
        let prev = self.prev_entity_actions.insert(key, current);
        if prev == Some(current) {
            if let Some(active) = self.active_local_footstep_loop.as_mut() {
                if active.key == key {
                    active.world_mps = world_mps;
                }
            }
            return;
        }
        // Internal Attack -> Cast release continues the same skill cast whose Attack1 already fired.
        if matches!(prev, Some((NpcDoing::Attack, _)))
            && doing == NpcDoing::Cast
            && entity.active_cast.is_some_and(|c| c.released)
        {
            return;
        }

        let sound_table_row = if entity.kind == NpcKind::Player {
            Some(player_body_row(entity))
        } else {
            let display_type = world
                .templates
                .res_type_override(&entity.title)
                .unwrap_or(entity.npc_res_type.as_str());
            registry.normal_npc_row(display_type).map(|row| 4 + row)
        };
        let Some(sound_table_row) = sound_table_row else {
            return;
        };

        let is_local = world.local_player == Some(key);
        let was_locomoting = prev
            .is_some_and(|(prev_doing, _)| matches!(prev_doing, NpcDoing::Walk | NpcDoing::Run));
        let action_index = logical_action_index(action);

        // See docs/evidence/combat-skill-and-npc-action-sfx.md (§3, `0x004a2351..0x004a2443`).
        match doing {
            NpcDoing::Walk | NpcDoing::Run => {
                if is_local {
                    self.active_local_footstep_loop = Some(ActiveLocalFootstepLoop {
                        key,
                        entity_dw_id: entity.dw_id,
                        sound_table_row,
                        world_mps,
                    });
                    out.push(NpcActionAudioEvent {
                        entity_dw_id: entity.dw_id,
                        sound_table_row,
                        action_index,
                        world_mps,
                        looping: true,
                        stop_loop: false,
                    });
                }
            }
            NpcDoing::None
            | NpcDoing::Stand
            | NpcDoing::Stall
            | NpcDoing::Pet
            | NpcDoing::Corpse => {
                if is_local {
                    let had_loop = self.active_local_footstep_loop.take().is_some();
                    if was_locomoting || had_loop {
                        out.push(NpcActionAudioEvent {
                            entity_dw_id: entity.dw_id,
                            sound_table_row,
                            action_index: logical_action_index(LogicalAction::NormalStand),
                            world_mps,
                            looping: false,
                            stop_loop: true,
                        });
                    }
                }
            }
            _ => {
                let is_skill_cast_start = entity.active_cast.is_some()
                    && matches!(
                        doing,
                        NpcDoing::Attack
                            | NpcDoing::Cast
                            | NpcDoing::SpecialSkill
                            | NpcDoing::Special1
                            | NpcDoing::Special2
                            | NpcDoing::Special3
                    );
                if is_local {
                    let had_loop = self.active_local_footstep_loop.take().is_some();
                    if was_locomoting || had_loop || is_skill_cast_start {
                        out.push(NpcActionAudioEvent {
                            entity_dw_id: entity.dw_id,
                            sound_table_row,
                            action_index: logical_action_index(LogicalAction::NormalStand),
                            world_mps,
                            looping: false,
                            stop_loop: true,
                        });
                    }
                }
                out.push(NpcActionAudioEvent {
                    entity_dw_id: entity.dw_id,
                    sound_table_row,
                    action_index,
                    world_mps,
                    looping: false,
                    stop_loop: false,
                });
            }
        }
    }

    pub(super) fn collect_skill_audio_events(
        &mut self,
        world: &WorldState,
        out: &mut Vec<SkillAudioEvent>,
    ) {
        let (max_seq, commands) = world.ready_skill_audio_since(self.consumed_skill_audio_seq);
        self.consumed_skill_audio_seq = max_seq;
        out.extend(commands.into_iter().map(|cmd| match cmd {
            SkillAudioCommand::Start {
                owner_dw_id,
                skill_id,
                raw_cell,
                world_mps,
                looping,
                crit,
                seed,
                ..
            } => SkillAudioEvent {
                owner_dw_id,
                skill_id,
                raw_cell,
                world_mps,
                crit,
                variant_seed: seed,
                looping,
                stop: false,
            },
            SkillAudioCommand::StopPersist {
                owner_dw_id,
                skill_id,
            } => SkillAudioEvent {
                owner_dw_id,
                skill_id,
                raw_cell: Vec::new(),
                world_mps: (0, 0),
                crit: false,
                variant_seed: 0,
                looping: true,
                stop: true,
            },
        }));
    }

    pub(super) fn drain_missile_audio(
        &mut self,
        world: &WorldState,
        missile_audio_events: &mut Vec<MissileAudioEvent>,
    ) {
        let (max_seq, terminal_events) =
            world.pending_missile_audio_since(self.consumed_missile_audio_seq);
        self.consumed_missile_audio_seq = max_seq;
        missile_audio_events.extend(terminal_events);
    }
}

fn player_body_row(entity: &WorldEntity) -> usize {
    match select_player_body(entity.figure, entity.sex).body_type {
        CharacterBodyType::StandardMale => 0,
        CharacterBodyType::MuscularMale => 1,
        CharacterBodyType::SexyFemale => 2,
        CharacterBodyType::PetiteFemale => 3,
    }
}

fn logical_action_index(action: LogicalAction) -> usize {
    match action {
        LogicalAction::FightStand => 0,
        LogicalAction::GuardStand => 1,
        LogicalAction::NormalStand => 2,
        LogicalAction::Walk => 3,
        LogicalAction::Run => 4,
        LogicalAction::Hurt => 5,
        LogicalAction::Block => 6,
        LogicalAction::Dodge => 7,
        LogicalAction::Knockback => 8,
        LogicalAction::Knockdown => 9,
        LogicalAction::Death => 10,
        LogicalAction::GetUp => 11,
        LogicalAction::Attack1 => 12,
        LogicalAction::Attack2 => 13,
        LogicalAction::CritAttack => 14,
    }
}
