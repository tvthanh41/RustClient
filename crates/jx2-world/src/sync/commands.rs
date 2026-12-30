use super::*;

impl WorldSyncHandler {
    /// `0x27` `S2C_NpcSecondarySync`: dispatches all jump-table states `1..=0x14` (`0x0049eb70`).
    pub(super) fn on_npc_secondary_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cNpcSecondarySync,
        current_tick: u64,
    ) {
        let Some(key) = world.get_by_dw_id(p.id) else {
            return;
        };
        if world.local_player == Some(key) && p.flag == 0 {
            return;
        }

        match p.cmd_state {
            1..=6 => self.apply_secondary_stance(world, key, p),
            7..=0x0e => self.apply_secondary_feedback(world, key, p, current_tick),
            // 0x0f (`0x0049e04d`): OnStand, pack `(param2 << 16) + param1` as skill/level, and call OnAttack.
            0x0f => {
                self.send(world, key, NpcCommand::None);
                let packed = p.param2.wrapping_shl(16).wrapping_add(p.param1) as u32;
                self.dispatch_secondary_attack_cmd(world, key, packed, None);
                self.stats.updated += 1;
            }
            // 0x10 (`0x0049e139..0x0049e14c`): HasFlag(0x2) with discarded return value (effective no-op).
            // See docs/evidence/world-entity-sync-fsm-and-tables-parity.md Addendum (2026-12-17).
            0x10 => {
                self.stats.updated += 1;
            }
            // 0x11 (`0x0049e151`): Type-25 skill validation (full 0x5958e0 execution deferred).
            0x11 => {
                let skill_id = (p.param1 & 0xffff) as u16;
                let has_skill = world.local_player != Some(key)
                    || world.local_skills.base_level(skill_id).is_some();
                let is_type_25 = world
                    .skills
                    .get(skill_id)
                    .is_some_and(|s| s.skill_type == 25);
                if p.param2 > 0 && has_skill && is_type_25 {
                    if let Some(entity) = world.get_mut(key) {
                        entity.last_skill_id = skill_id;
                    }
                }
                self.stats.updated += 1;
            }
            // 0x12 (`0x0049dbd3`): one-shot cast burst effect for valid skill_id.
            0x12 => {
                let skill_id = (p.param1 & 0xffff) as u16;
                if world.skills.get(skill_id).is_some() {
                    let cast_seq = world.get_mut(key).map(WorldEntity::allocate_cast_seq);
                    if let Some(seq) = cast_seq {
                        world.spawn_cast_burst_effects(key, skill_id, seq);
                    }
                }
                self.stats.updated += 1;
            }
            // 0x13 (`0x0049d690 -> 0x004ad010(0) + 0x004acdd0`): reset cast state and enter RunAttackMagic.
            0x13 => {
                if let Some(entity) = world.get_mut(key) {
                    entity.active_cast = None;
                    entity.target_mps = None;
                }
                self.send(
                    world,
                    key,
                    NpcCommand::Action {
                        doing: NpcDoing::RunAttackMagic,
                        frames: None,
                    },
                );
                self.stats.updated += 1;
            }
            // 0x14 (`0x0049e279`): client skill/missile cast using param3 and target (param1, param2).
            0x14 => {
                self.dispatch_secondary_attack_cmd(
                    world,
                    key,
                    p.param3 as u32,
                    Some((p.param1, p.param2)),
                );
                self.stats.updated += 1;
            }
            _ => {
                self.stats.unhandled_subcommands += 1;
            }
        }
    }

    fn apply_secondary_stance(
        &mut self,
        world: &mut WorldState,
        key: EntityKey,
        p: &S2cNpcSecondarySync,
    ) {
        match p.cmd_state {
            // 1 (`0x0049d2b3..0x0049d356`): call OnStand only when doing is in the allowed active set.
            1 => {
                let can_stand = world.get(key).is_some_and(|e| {
                    matches!(
                        e.doing,
                        NpcDoing::SpecialSkill
                            | NpcDoing::RunAttack
                            | NpcDoing::Stand
                            | NpcDoing::Revive
                            | NpcDoing::RunAttackMagic
                            | NpcDoing::Pet
                    )
                });
                if can_stand {
                    self.send(world, key, NpcCommand::None);
                }
                self.stats.updated += 1;
            }
            // 2 (`0x0049d35b..0x0049d4a6`): 14-state + attr_c2/attr 0xa8 gate before OnSpecialSkill (`0x004a40f0`).
            2 => {
                let blocked_by_doing_or_c2 = world.get(key).is_some_and(|entity| {
                    matches!(
                        entity.doing,
                        NpcDoing::Walk
                            | NpcDoing::Death
                            | NpcDoing::Attack
                            | NpcDoing::Cast
                            | NpcDoing::Hurt
                            | NpcDoing::Knockdown
                            | NpcDoing::GetUp
                            | NpcDoing::SpecialSkill
                            | NpcDoing::Special1
                            | NpcDoing::Special2
                            | NpcDoing::Special3
                            | NpcDoing::RunAttack
                            | NpcDoing::Stall
                            | NpcDoing::RunAttackMagic
                    ) || (entity.attr_c2 & 1) != 0
                });
                let blocked_by_a8 = world.entity_attr(key, 0xa8).is_some_and(|v| (v >> 6) == 2);
                if !blocked_by_doing_or_c2 && !blocked_by_a8 && p.param1 > 0 {
                    self.send(
                        world,
                        key,
                        NpcCommand::Action {
                            doing: NpcDoing::SpecialSkill,
                            frames: None,
                        },
                    );
                }
                self.stats.updated += 1;
            }
            // z_unpacked.exe 0x0049d6bb/0x0049d725 set/clear flag 0x100; 0x0049d78f/0x0049d7a4 mount/dismount.
            3 | 4 => {
                if let Some(entity) = world.get_mut(key) {
                    entity.set_run_mode(p.cmd_state == 3);
                }
                self.stats.updated += 1;
            }
            5 | 6 => {
                if let Some(entity) = world.get_mut(key) {
                    entity.set_riding(p.cmd_state == 5);
                }
                self.stats.updated += 1;
            }
            _ => unreachable!(),
        }
    }

    fn apply_secondary_feedback(
        &mut self,
        world: &mut WorldState,
        key: EntityKey,
        p: &S2cNpcSecondarySync,
        current_tick: u64,
    ) {
        match p.cmd_state {
            // 7 (`0x0049d7b9 -> 0x004f9340`): overhead bubble/script trigger.
            7 => {
                world.push_overhead_bubble_trigger(crate::world::OverheadBubbleTrigger {
                    entity_dw_id: p.id,
                    param1: p.param1,
                    param2: p.param2,
                    tick: current_tick,
                });
                self.stats.updated += 1;
            }
            // 8 (`0x0049d7de`): burst hit when Attack/Cast active skill matches param1.
            8 => {
                let skip_local = world.local_player == Some(key) && p.param2 == 1 && p.flag != 0;
                if !skip_local {
                    let burst = world.get(key).and_then(|e| {
                        if !matches!(e.doing, NpcDoing::Attack | NpcDoing::Cast) {
                            return None;
                        }
                        let cast = e.active_cast?;
                        if i32::from(cast.skill_id) == p.param1 {
                            Some((cast.skill_id, cast.cast_seq))
                        } else {
                            None
                        }
                    });
                    if let Some((skill_id, cast_seq)) = burst {
                        world.spawn_cast_burst_effects(key, skill_id, cast_seq);
                    }
                }
                self.stats.updated += 1;
            }
            9 => {
                let source_id = p.param1 as u32;
                let Some(source_key) = world.get_by_dw_id(source_id) else {
                    return;
                };
                if source_key == key {
                    return;
                }
                let (Some(source), Some(target)) = (world.get(source_key), world.get(key)) else {
                    return;
                };
                let source_mps = source.mps_pos();
                let target_mps = target.mps_pos();
                let dir =
                    dir64_from_delta(source_mps.x - target_mps.x, source_mps.y - target_mps.y);
                if let Some(entity) = world.get_mut(key) {
                    // Face the source entity; no `doing` change and no hurt animation.
                    entity.dir = dir;
                }
                self.stats.updated += 1;
            }
            // 0x0a (`0x0049da77 -> 0x004a56e0`): enter Hurt2 (doing 12) only from None.
            0x0a => {
                if world.get(key).is_some_and(|e| e.doing == NpcDoing::None) {
                    self.send(
                        world,
                        key,
                        NpcCommand::Action {
                            doing: NpcDoing::Hurt2,
                            frames: None,
                        },
                    );
                }
                self.stats.updated += 1;
            }
            0x0b => {
                let skill_id = (p.param1 & 0xffff) as u16;
                if p.param2 != 0 {
                    world.add_persist_skill_effect(p.id, skill_id);
                } else {
                    world.remove_persist_skill_effect(p.id, skill_id);
                }
                self.stats.updated += 1;
            }
            // z_unpacked.exe 0x0049de0b..0x0049e011: 6=(redmiss), 7=(whitemiss), 8=(reddy), 9=(whitedy);
            // out-of-range param1 returns early in KNpcRes::AddOverheadMarkup (0x004f7d40).
            0x0c => {
                if (6..=9).contains(&p.param1) {
                    if let Some(entity) = world.get_mut(key) {
                        entity
                            .overhead_feedback
                            .push_markup(p.param1 as u8, current_tick);
                    }
                }
                self.stats.updated += 1;
            }
            // 0x0d (`0x0049e016 -> 0x004a25f0`): OnStand.
            0x0d => {
                self.send(world, key, NpcCommand::None);
                self.stats.updated += 1;
            }
            0x0e => {
                let old_mps = world.get(key).map(WorldEntity::mps_pos);
                let mps = WorldMpsCoord::new_2d(p.param1, p.param2);
                match world.set_entity_mps_pos(key, mps) {
                    Ok(()) => {
                        self.stats.updated += 1;
                        if let Some(old) = old_mps {
                            self.reconcile_events.push(ReconcileEvent::hard_snap(
                                p.id,
                                (old.x, old.y),
                                (mps.x, mps.y),
                            ));
                        }
                    }
                    Err(error) => {
                        tracing::warn!(id = p.id, %error, "0x27 forced move rejected");
                    }
                }
            }
            _ => unreachable!(),
        }
    }

    fn dispatch_secondary_attack_cmd(
        &mut self,
        world: &mut WorldState,
        key: EntityKey,
        packed: u32,
        position: Option<(i32, i32)>,
    ) {
        let skill_id = (packed & 0xffff) as u16;
        let skill_level = ((packed >> 16) & 0xff) as u8;
        if skill_id == 0 {
            return;
        }
        let target = match position {
            Some((-1, id)) => WireAttackTarget::EntityId(id as u32),
            Some((x, y)) => WireAttackTarget::GroundMps { x, y },
            None => {
                let mps = world
                    .get(key)
                    .map_or_else(|| WorldMpsCoord::new_2d(0, 0), WorldEntity::mps_pos);
                WireAttackTarget::GroundMps { x: mps.x, y: mps.y }
            }
        };
        let decoded = DecodedAttackCommand {
            cmd_kind: NpcCommandKind::Attack,
            skill_id,
            skill_level,
            target,
            param4: 0,
            param5: 0,
        };
        let (target_x, target_y) = Self::attack_position(world, key, target);
        let command = NpcCommand::Attack {
            target_x,
            target_y,
            frames: None,
        };
        self.dispatch_attack(world, key, command, decoded, None);
    }

    fn attack_position(world: &WorldState, key: EntityKey, target: WireAttackTarget) -> (i32, i32) {
        let caster_mps = world
            .get(key)
            .map_or_else(|| WorldMpsCoord::new_2d(0, 0), WorldEntity::mps_pos);
        match target {
            WireAttackTarget::EntityId(id) => world
                .get_by_dw_id(id)
                .and_then(|target_key| world.get(target_key))
                .map_or((caster_mps.x, caster_mps.y), |target_entity| {
                    let mps = target_entity.mps_pos();
                    (mps.x, mps.y)
                }),
            WireAttackTarget::GroundMps { x, y } => (x, y),
            WireAttackTarget::CursorToken(_) => (caster_mps.x, caster_mps.y),
        }
    }
    /// `0x26` `S2C_NpcCommandSync`: dispatches action and movement commands (`0x0049f6b0`).
    ///
    /// Local player only accepts commands allowed by [`local_player_accepts_command`].
    pub(super) fn on_npc_command_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cNpcCommandSync,
        current_tick: u64,
    ) {
        let Some(key) = world.get_by_dw_id(p.npc_id) else {
            return;
        };
        let command_id = u8::from(p.cmd_kind);
        let is_local = world.local_player == Some(key);
        if is_local && !local_player_accepts_command(command_id) {
            self.stats.filtered_local_commands += 1;
            return;
        }

        if let Some(decoded) = p.decode_attack() {
            self.apply_attack_command(world, key, decoded, command_id, is_local);
            return;
        }

        match command_id {
            // None command (`0x01`, `0x0c`, `0x0d`, `0x10`, `0x1c` -> `0x004a25f0` `OnStand`, no frame budget).
            0x01 | 0x0c | 0x0d | 0x10 | 0x1c => {
                self.send(world, key, NpcCommand::None);
            }
            // Stand command (`0x12`, `0x18` -> `0x004a2650` `SetDoing(1)`, no frame budget).
            0x12 | 0x18 => {
                self.send(world, key, NpcCommand::Stand);
            }
            // Move-to command mapped to Walk.
            0x02 => {
                self.send(
                    world,
                    key,
                    NpcCommand::Walk {
                        target_mps_x: p.param_x,
                        target_mps_y: p.param_y,
                    },
                );
            }
            // Stationary combat reactions (`5` Hurt, `6` Block, `7` Dodge); never read `(param_x, param_y)` as coordinates.
            // See docs/evidence/s2c-0x26-combat-reaction-rubberbanding.md.
            0x05..=0x07 => self.apply_stationary_reaction(world, key, p, command_id, is_local),
            // Death command (cmd 8): sets death state and applies death cast.
            0x08 => {
                if world
                    .get(key)
                    .is_some_and(|entity| entity.region_slot.is_none())
                {
                    if let Some(entity) = world.get_mut(key) {
                        reset_to_on_stand(entity);
                    }
                    return;
                }
                if self.send(world, key, NpcCommand::Death { frames: Some(0x36) }) {
                    if let Some(entity) = world.get_mut(key) {
                        apply_cmd8_death_cast(entity);
                    }
                    if world.local_player == Some(key) {
                        world.local_statuses.apply_death_preservation(current_tick);
                    }
                }
            }
            // Corpse state.
            0x09 => {
                self.send(world, key, NpcCommand::Corpse { frames: Some(0) });
            }
            // Hurt state with frame duration.
            0x0a => {
                let frames = u32::try_from(p.param_y).unwrap_or(1);
                self.send(world, key, NpcCommand::Hurt { frames });
            }
            // Knockdown state with fixed 0x36 frames.
            0x0b => {
                self.send(world, key, NpcCommand::Knockdown { frames: Some(0x36) });
            }
            // SpecialSkill state.
            0x0e => {
                self.send(
                    world,
                    key,
                    NpcCommand::Action {
                        doing: NpcDoing::SpecialSkill,
                        frames: None,
                    },
                );
            }
            // 0x04 (`0x0049f7f7 -> 0x004a2960`): Target selection without doing change.
            0x04 => {
                if let Some(entity) = world.get_mut(key) {
                    entity.last_attack_target =
                        (p.param_x > 0).then_some(WireAttackTarget::EntityId(p.param_x as u32));
                }
            }
            _ => self.apply_extended_command(world, key, p, command_id),
        }
    }

    fn apply_extended_command(
        &mut self,
        world: &mut WorldState,
        key: EntityKey,
        p: &S2cNpcCommandSync,
        command_id: u8,
    ) {
        match command_id {
            0x0f | 0x1a | 0x1b => {
                if let Some(doing) = doing_from_command_id(u32::from(command_id)) {
                    if self.send(
                        world,
                        key,
                        NpcCommand::Action {
                            doing,
                            frames: None,
                        },
                    ) {
                        if let Some(entity) = world.get_mut(key) {
                            entity.initial_command_params = [p.param_x, p.param_y, 0, 0, 0];
                        }
                    }
                }
            }
            0x11 | 0x13 => {
                if let Some(doing) = doing_from_command_id(u32::from(command_id)) {
                    if self.send(
                        world,
                        key,
                        NpcCommand::Action {
                            doing,
                            frames: None,
                        },
                    ) {
                        if let Some(entity) = world.get_mut(key) {
                            entity.initial_command_params = [p.param_x, p.param_y, p.param_z, 0, 0];
                        }
                    }
                }
            }
            0x14 => {
                if self.send(
                    world,
                    key,
                    NpcCommand::Action {
                        doing: NpcDoing::Stall,
                        frames: None,
                    },
                ) {
                    if let Some(entity) = world.get_mut(key) {
                        entity.initial_command_params = [p.param_x, 0, p.param_z, 0, 0];
                    }
                }
            }
            0x15 | 0x1e => {
                if let Some(doing) = doing_from_command_id(u32::from(command_id)) {
                    if self.send(
                        world,
                        key,
                        NpcCommand::Action {
                            doing,
                            frames: None,
                        },
                    ) {
                        if let Some(entity) = world.get_mut(key) {
                            entity.initial_command_params = [0; 5];
                        }
                    }
                }
            }
            // 0x16 KnockBack (`0x004a53d0`): `param_x` is skill ID (`GetSkill` `0x46ce80`), not MPS coords.
            0x16 => {
                let applied = self.send(
                    world,
                    key,
                    NpcCommand::Action {
                        doing: NpcDoing::KnockBack,
                        frames: None,
                    },
                );
                if applied && p.param_x > 0 {
                    let skill_id = (p.param_x & 0xffff) as u16;
                    let _ = world.skills.get(skill_id);
                    if let Some(entity) = world.get_mut(key) {
                        entity.last_skill_id = skill_id;
                        entity.initial_command_params = [p.param_x, 0, 0, 0, 0];
                    }
                }
            }
            // 0x17 Drag (`0x004a54b0`): records `[param_x, param4]` without fabricating displacement.
            0x17 => {
                if self.send(
                    world,
                    key,
                    NpcCommand::Action {
                        doing: NpcDoing::Drag,
                        frames: None,
                    },
                ) {
                    let p4 = p.skill_params.map_or(0, |(a, _)| a);
                    if let Some(entity) = world.get_mut(key) {
                        entity.initial_command_params = [p.param_x, 0, 0, p4, 0];
                    }
                }
            }
            0x1d => {
                if self.send(
                    world,
                    key,
                    NpcCommand::Action {
                        doing: NpcDoing::None2,
                        frames: None,
                    },
                ) {
                    if let Some(entity) = world.get_mut(key) {
                        entity.initial_command_params = [p.param_x, 0, 0, 0, 0];
                    }
                }
            }
            other => {
                if let Some(doing) = doing_from_command_id(u32::from(other)) {
                    self.send(
                        world,
                        key,
                        NpcCommand::Action {
                            doing,
                            frames: None,
                        },
                    );
                } else {
                    // `0x0049f6f4`: `cmd == 0 || cmd > 0x1e` falls through to `0x004a25f0` (`OnStand`).
                    self.send(world, key, NpcCommand::None);
                }
            }
        }
    }

    fn apply_attack_command(
        &mut self,
        world: &mut WorldState,
        key: EntityKey,
        decoded: DecodedAttackCommand,
        command_id: u8,
        is_local: bool,
    ) {
        let is_local_walk_attack = decoded.cmd_kind == NpcCommandKind::Walk;
        if is_local_walk_attack && !is_local {
            self.stats.filtered_local_commands += 1;
            return;
        }
        let previous_dir = world.get(key).map_or(0, |entity| entity.dir);
        let (target_x, target_y) = Self::attack_position(world, key, decoded.target);
        let leap_cmd = matches!(command_id, 0x03 | 0x19)
            .then(|| {
                let skill_type = world.skills.get(decoded.skill_id)?.skill_type;
                if !matches!(skill_type, 7 | 14) {
                    return None;
                }
                let row = world.skills.combat_row(decoded.skill_id)?;
                Some(NpcCommand::Leap {
                    skill_id: decoded.skill_id,
                    skill_level: decoded.skill_level,
                    skill_type,
                    target_x,
                    target_y,
                    up_frames: row.burst_time,
                    down_frames: row.ankylose_time,
                    speed: row.burst_speed,
                })
            })
            .flatten();
        let cmd = leap_cmd.unwrap_or(NpcCommand::Attack {
            target_x,
            target_y,
            frames: None,
        });
        self.dispatch_attack(
            world,
            key,
            cmd,
            decoded,
            is_local_walk_attack.then_some(previous_dir),
        );
    }

    fn dispatch_attack(
        &mut self,
        world: &mut WorldState,
        key: EntityKey,
        cmd: NpcCommand,
        decoded: DecodedAttackCommand,
        restore_dir: Option<u8>,
    ) {
        let applied = self.send(world, key, cmd);
        if applied {
            if let Some(entity) = world.get_mut(key) {
                entity.last_skill_id = decoded.skill_id;
                entity.last_skill_level = decoded.skill_level;
                entity.last_attack_target = Some(decoded.target);
                if let Some(previous_dir) = restore_dir {
                    entity.dir = previous_dir;
                }
            }
            apply_attack_cast_state(world, key, &decoded);
        }
    }
}
/// Applies accepted server action fields to the existing world command path. Legacy anchor: 0x004e50e0.
pub(super) fn apply_attack_cast_state(
    world: &mut WorldState,
    key: EntityKey,
    decoded: &DecodedAttackCommand,
) {
    if decoded.skill_id == 0 {
        return;
    }
    let action_rate = ((decoded.param4 >> 16) & 0xff) * 10;
    let combat_row = world.skills.combat_row(decoded.skill_id);
    let burst_time = combat_row
        .map(|r| r.burst_time)
        .filter(|&v| v > 0)
        .unwrap_or(17);
    let existing_delay = if world.local_player == Some(key) {
        world
            .get(key)
            .and_then(|e| e.active_cast)
            .filter(|c| {
                !c.released
                    && c.skill_id == decoded.skill_id
                    && c.skill_level == decoded.skill_level
            })
            .map(|c| c.cooldown_delay_ticks)
    } else {
        None
    };
    let cooldown_delay_ticks = if world.local_player == Some(key) {
        combat_row
            .and_then(|row| {
                row.default_attribs
                    .iter()
                    .rev()
                    .find(|(k, _)| k == "skill_cast_interval")
                    .map(|(_, v)| *v)
            })
            .or(existing_delay)
            .unwrap_or(0)
    } else {
        0
    };
    let release_frame = if action_rate > 0 {
        u32::try_from((i64::from(burst_time) * 100 / i64::from(action_rate)).max(1))
            .unwrap_or(u32::MAX)
    } else {
        burst_time as u32
    };
    let ankylose_frames = if let Some(row) = combat_row {
        let ankylose_time = row.ankylose_time.max(0);
        if ankylose_time == 0 {
            0
        } else if action_rate > 0 {
            u32::try_from((i64::from(ankylose_time) * 100 / i64::from(action_rate)).max(1))
                .unwrap_or(u32::MAX)
        } else {
            ankylose_time as u32
        }
    } else {
        4
    };
    let is_rush_skill = world
        .skills
        .get(decoded.skill_id)
        .is_some_and(|def| def.skill_type == 20);
    let rush_param1 = if is_rush_skill {
        world
            .resolve_cached_skill_level(decoded.skill_id, decoded.skill_level)
            .and_then(|data| data.attr_value("skill_param1"))
            .unwrap_or(0)
    } else {
        0
    };
    let caster_mps = world
        .get(key)
        .map_or_else(|| WorldMpsCoord::new_2d(0, 0), WorldEntity::mps_pos);
    let rush_target_mps = match decoded.target {
        WireAttackTarget::EntityId(id) => world
            .get_by_dw_id(id)
            .and_then(|target_key| world.get(target_key))
            .map_or((caster_mps.x, caster_mps.y), |target_entity| {
                let mps = target_entity.mps_pos();
                (mps.x, mps.y)
            }),
        WireAttackTarget::GroundMps { x, y } => (x, y),
        WireAttackTarget::CursorToken(_) => (caster_mps.x, caster_mps.y),
    };
    let is_local = world.local_player == Some(key);
    let ankylose_rate = ((decoded.param4 >> 24) & 0xff) * 10;
    let cast_seq = if let Some(entity) = world.get_mut(key) {
        let cast_seq = entity.allocate_cast_seq();
        entity.burst_speed_rate = if action_rate > 0 { action_rate } else { 100 };
        if !is_local {
            entity.stat_sync.ankylose_speed_rate = if ankylose_rate > 0 {
                ankylose_rate
            } else {
                100
            };
        }
        entity.active_cast = Some(ActiveCastState {
            skill_id: decoded.skill_id,
            skill_level: decoded.skill_level,
            target: decoded.target,
            release_frame,
            total_frames: release_frame.saturating_add(ankylose_frames),
            released: false,
            cooldown_delay_ticks,
            cast_seq,
            chain_depth: 0,
        });
        entity.rush = (is_rush_skill && rush_param1 != 0).then_some(RushState {
            speed_mps_per_tick: rush_param1.saturating_abs(),
            allow_pass_target: rush_param1 < 0,
            target_mps: rush_target_mps,
        });
        Some(cast_seq)
    } else {
        None
    };
    if let Some(seq) = cast_seq {
        world.spawn_cast_burst_effects(key, decoded.skill_id, seq);
    }
}
