use super::*;

/// Maximum recursive depth for `FollowingSkillID` cast chains (`KNpc::OnAttack` `0x004a691d`).
const MAX_FOLLOWING_CHAIN_DEPTH: u8 = 4;

impl WorldState {
    /// Dispatches a client-initiated [`NpcCommand`] (`bForce == 0`, debounced during the 2-tick
    /// post-sleep window on the local player).
    ///
    /// Returns:
    /// - `Ok(true)` if the command was accepted and applied.
    /// - `Ok(false)` if debounced or rejected by state priority guards (e.g. voluntary move while dead/hurt).
    /// - `Err(WorldError::InvalidEntityId)` if the entity does not exist.
    pub fn send_command(&mut self, key: EntityKey, cmd: NpcCommand) -> Result<bool, WorldError> {
        self.send_command_inner(key, cmd, false)
    }

    /// Dispatches a server-forced [`NpcCommand`] (`bForce == 1`, bypassing the 2-tick post-sleep
    /// client command debounce).
    pub fn send_forced_command(
        &mut self,
        key: EntityKey,
        cmd: NpcCommand,
    ) -> Result<bool, WorldError> {
        self.send_command_inner(key, cmd, true)
    }

    fn send_command_inner(
        &mut self,
        key: EntityKey,
        cmd: NpcCommand,
        force: bool,
    ) -> Result<bool, WorldError> {
        let is_local = self.local_player == Some(key);
        if !force
            && is_local
            && self
                .local_effect_state
                .is_command_debounced(self.current_tick)
            && matches!(
                cmd,
                NpcCommand::Walk { .. }
                    | NpcCommand::Run { .. }
                    | NpcCommand::Jump { .. }
                    | NpcCommand::Attack { .. }
                    | NpcCommand::Cast { .. }
                    | NpcCommand::Leap { .. }
            )
        {
            return Ok(false);
        }
        let entity = self
            .entities
            .get_mut(key)
            .ok_or(WorldError::InvalidEntityId)?;
        let dw_id = entity.dw_id;
        let accepted = entity.apply_command_with_scope(cmd, is_local);
        if accepted && matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            self.clear_entity_persist_effects(dw_id);
            self.missiles.remove_by_linked_npc_id(dw_id);
        }
        Ok(accepted)
    }

    fn reset_entity_to_stand(&mut self, key: EntityKey) {
        self.presented_burst_casts.remove(&key);
        self.spawned_burst_missiles.remove(&key);
        self.combo_windows.remove(&key);
        if let Some(entity) = self.entities.get_mut(key) {
            entity.doing = NpcDoing::Stand;
            entity.target_mps = None;
            entity.knockback_speed = 0;
            entity.cur_frame = 0;
            entity.total_frames = 0;
            entity.last_attack_target = None;
            entity.active_cast = None;
            entity.leap = None;
            entity.rush = None;
            entity.local_path_finder.reset();
        }
    }

    /// Stops an active `Walk`/`Run` and clears its target; other `doing` states are untouched.
    pub fn halt_walk_run(&mut self, key: EntityKey) {
        if matches!(
            self.entities.get(key).map(|e| e.doing),
            Some(NpcDoing::Walk | NpcDoing::Run)
        ) {
            self.reset_entity_to_stand(key);
        }
    }

    /// Stops an active local `Walk`/`Run`/`Jump` and clears its target; clears any active `rush` on snap.
    pub fn halt_local_movement(&mut self, key: EntityKey) {
        if matches!(
            self.entities.get(key).map(|e| e.doing),
            Some(NpcDoing::Walk | NpcDoing::Run | NpcDoing::Jump)
        ) {
            self.reset_entity_to_stand(key);
        } else if let Some(entity) = self.entities.get_mut(key) {
            entity.rush = None;
        }
    }

    fn finish_movement_step(
        &mut self,
        key: EntityKey,
        next_spatial: MapCellCoord,
        dir: u8,
        stopped: bool,
    ) -> Result<(), WorldError> {
        match self.set_entity_subcell_pos(key, next_spatial) {
            Ok(()) => {
                if let Some(entity) = self.entities.get_mut(key) {
                    entity.dir = dir;
                    if stopped {
                        self.presented_burst_casts.remove(&key);
                        self.spawned_burst_missiles.remove(&key);
                        entity.doing = NpcDoing::Stand;
                        entity.target_mps = None;
                        entity.knockback_speed = 0;
                        entity.cur_frame = 0;
                        entity.total_frames = 0;
                        entity.last_attack_target = None;
                        entity.active_cast = None;
                        entity.leap = None;
                        entity.rush = None;
                    } else {
                        entity.cur_frame = entity.cur_frame.wrapping_add(1);
                    }
                }
                Ok(())
            }
            Err(WorldError::RegionNotActive(r)) => {
                // Cannot move into unloaded region: stop at boundary and transition to Stand
                self.reset_entity_to_stand(key);
                Err(WorldError::RegionNotActive(r))
            }
            Err(e) => Err(e),
        }
    }

    fn enter_leap_special3(&mut self, key: EntityKey, leap: LeapTrajectoryState) {
        if let Some(entity) = self.entities.get_mut(key) {
            entity.doing = NpcDoing::Special3;
            entity.cur_frame = 0;
            entity.total_frames = u32::from(leap.down_frames).max(1);
        }
        // `skill_type == 14` teleports to `target_mps` on `Special3` entry when jumpable (`0x004a47b5..0x004a47ea`).
        if leap.skill_type == 14 {
            let (tx, ty) = leap.target_mps;
            let jumpable = self.obstacle_grid.as_ref().is_none_or(|grid| {
                grid.get_barrier_at_mps(tx, ty, Some(&self.subworld))
                    .is_jumpable()
            });
            if jumpable {
                let dest = mps_to_map(WorldMpsCoord::new_2d(tx, ty));
                let _ = self.set_entity_subcell_pos(key, dest);
            }
        }
    }

    fn advance_leap_step(
        &mut self,
        key: EntityKey,
        spatial: MapCellCoord,
        dir64: u8,
        speed: i32,
    ) -> Result<bool, WorldError> {
        let step = jump_move_step(
            self.obstacle_grid.as_ref(),
            Some(&self.subworld),
            &spatial,
            dir64,
            speed,
        );
        if step.next_spatial != spatial {
            if let Err(WorldError::RegionNotActive(r)) =
                self.set_entity_subcell_pos(key, step.next_spatial)
            {
                if let Some(entity) = self.entities.get_mut(key) {
                    entity.cur_frame = entity.total_frames;
                }
                return Err(WorldError::RegionNotActive(r));
            }
        }
        Ok(step.blocked)
    }

    /// Legacy `KNpc::EndRushAndSnapToRelease` (`0x004ac150..0x004ac238`):
    /// clears `rush`, snaps `cur_frame = release_frame`, and refreshes local cooldown.
    fn end_rush_and_snap_to_release(&mut self, key: EntityKey) {
        let local_cast = if let Some(entity) = self.entities.get_mut(key) {
            entity.rush = None;
            if let Some(cast) = entity.active_cast {
                entity.cur_frame = cast.release_frame;
                Some(cast)
            } else {
                None
            }
        } else {
            None
        };
        if Some(key) == self.local_player {
            if let Some(cast) = local_cast {
                self.record_local_skill_cooldown(
                    cast.skill_id,
                    self.current_tick,
                    cast.total_frames.saturating_sub(cast.release_frame),
                    cast.cooldown_delay_ticks,
                );
            }
        }
    }

    /// Legacy `KNpc::SendCommand` (`0x004a029c..0x004a0304 -> 0x004ac150`):
    /// when re-issuing the active skill with `FollowingSkillID > 0` and
    /// `FollowingSkillBurstMode == 1`, snaps `cur_frame = release_frame` instead of
    /// restarting the attack. See docs/evidence/combat-modifiers-chaining-pk-and-proc-lua-parity.md.
    pub fn try_interrupt_following_burst_mode(
        &mut self,
        key: EntityKey,
        incoming_skill_id: u16,
    ) -> bool {
        let should_snap = self.entities.get(key).is_some_and(|e| {
            e.doing == NpcDoing::Attack
                && e.active_cast.is_some_and(|cast| {
                    !cast.released
                        && cast.skill_id == incoming_skill_id
                        && self.skills.combat_row(cast.skill_id).is_some_and(|row| {
                            row.following_skill_id != 0 && row.following_skill_burst_mode == 1
                        })
                })
        });
        if should_snap {
            self.end_rush_and_snap_to_release(key);
            true
        } else {
            false
        }
    }

    /// Legacy `KNpc::OnAttack` (`z_unpacked.exe 0x004a691d..0x004a6a3c`, server `0x5bedb2..0x5beecd`):
    /// chains `FollowingSkillID` locally on cast completion without emitting a C2S packet.
    fn try_chain_following_skill(&mut self, key: EntityKey, cast: ActiveCastState) -> bool {
        if cast.chain_depth >= MAX_FOLLOWING_CHAIN_DEPTH {
            return false;
        }
        let Some(parent_row) = self.skills.combat_row(cast.skill_id) else {
            return false;
        };
        let following_id = parent_row.following_skill_id;
        if following_id == 0 || !matches!(parent_row.following_skill_burst_mode, 0 | 1) {
            return false;
        }
        let target_mode = parent_row.following_skill_target_type;
        let Some(follow_def) = self.skills.get(following_id) else {
            return false;
        };
        let Some(follow_row) = self.skills.combat_row(following_id) else {
            return false;
        };
        let follow_skill_type = follow_def.skill_type;
        let follow_style1 = follow_def.style1;
        let row_burst_time = follow_row.burst_time;
        let row_ankylose_time = follow_row.ankylose_time;
        let row_burst_speed = follow_row.burst_speed;
        let row_ankylose_speed = follow_row.ankylose_speed;

        let level_data = self.resolve_cached_skill_level(following_id, cast.skill_level);
        let base_burst_time = level_data
            .as_ref()
            .and_then(|d| d.attr_value("skill_burst_time"))
            .filter(|&v| v > 0)
            .or((row_burst_time > 0).then_some(row_burst_time))
            .unwrap_or(17);
        let base_ankylose_time = level_data
            .as_ref()
            .and_then(|d| d.attr_value("skill_ankylose_time"))
            .unwrap_or(row_ankylose_time)
            .max(0);
        let burst_speed_pct = level_data
            .as_ref()
            .and_then(|d| d.attr_value("skill_burst_speed_percent"))
            .filter(|&v| v != 0)
            .or((row_burst_speed != 0).then_some(row_burst_speed))
            .unwrap_or(100);
        let ankylose_speed_pct = level_data
            .as_ref()
            .and_then(|d| d.attr_value("skill_ankylose_speed_percent"))
            .filter(|&v| v != 0)
            .or((row_ankylose_speed != 0).then_some(row_ankylose_speed))
            .unwrap_or(100);

        let Some((caster_mps, cur_dir, attack_speed_raw, cast_speed)) =
            self.entities.get(key).map(|e| {
                (
                    e.mps_pos(),
                    e.dir,
                    e.stat_sync.combat_attrs.attack_speed,
                    e.stat_sync.combat_attrs.cast_speed,
                )
            })
        else {
            return false;
        };
        let attack_speed = if attack_speed_raw > 0 {
            attack_speed_raw
        } else {
            100
        };
        let speed_mods = self.secondary_speed_modifiers(key, following_id);
        let scaled_burst = jx2_combat::compute_scaled_burst_or_ankylose_with_modifiers(
            base_burst_time,
            follow_skill_type,
            follow_style1,
            false,
            burst_speed_pct,
            attack_speed,
            cast_speed,
            &speed_mods,
        )
        .max(1);
        let scaled_ankylose = jx2_combat::compute_scaled_burst_or_ankylose_with_modifiers(
            base_ankylose_time,
            follow_skill_type,
            follow_style1,
            true,
            ankylose_speed_pct,
            attack_speed,
            cast_speed,
            &speed_mods,
        )
        .max(0);
        let follow_burst_speed_rate =
            jx2_combat::compute_burst_speed_rate(base_burst_time, scaled_burst);
        let release_frame = scaled_burst as u32;
        let total_frames = release_frame.saturating_add(scaled_ankylose as u32);

        let (follow_target, follow_dir) = if target_mode == 0 {
            (
                jx2_protocol::WireAttackTarget::GroundMps {
                    x: caster_mps.x,
                    y: caster_mps.y,
                },
                cur_dir,
            )
        } else {
            let new_dir = match cast.target {
                jx2_protocol::WireAttackTarget::EntityId(target_dw_id) => self
                    .by_dw_id
                    .get(&target_dw_id)
                    .and_then(|&target_key| self.entities.get(target_key))
                    .map(WorldEntity::mps_pos)
                    .filter(|t| t.x != caster_mps.x || t.y != caster_mps.y)
                    .map_or(cur_dir, |t| {
                        crate::movement::dir64_from_delta(t.x - caster_mps.x, t.y - caster_mps.y)
                    }),
                jx2_protocol::WireAttackTarget::GroundMps { x, y }
                    if x != caster_mps.x || y != caster_mps.y =>
                {
                    crate::movement::dir64_from_delta(x - caster_mps.x, y - caster_mps.y)
                }
                _ => cur_dir,
            };
            (cast.target, new_dir)
        };

        self.presented_burst_casts.remove(&key);
        self.spawned_burst_missiles.remove(&key);

        let Some(entity) = self.entities.get_mut(key) else {
            return false;
        };
        let cast_seq = entity.allocate_cast_seq();
        entity.doing = NpcDoing::Attack;
        entity.cur_frame = 0;
        entity.total_frames = total_frames;
        entity.dir = follow_dir;
        entity.last_skill_id = following_id;
        entity.last_skill_level = cast.skill_level;
        entity.last_attack_target = Some(follow_target);
        entity.burst_speed_rate = follow_burst_speed_rate;
        entity.rush = None;
        entity.active_cast = Some(ActiveCastState {
            skill_id: following_id,
            skill_level: cast.skill_level,
            target: follow_target,
            release_frame,
            total_frames,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq,
            chain_depth: cast.chain_depth.saturating_add(1),
        });

        self.spawn_cast_burst_effects(key, following_id, cast_seq);
        self.queue_cast_start_missile_spawn(key);
        true
    }

    /// Legacy `KSkill::OnRush` (`z_unpacked.exe 0x0059c660..0x0059c902`).
    fn step_rush_tick(&mut self, key: EntityKey) {
        let Some((mut rush, cast, rooted, dir64, mut spatial)) =
            self.entities.get(key).and_then(|e| {
                let rush = e.rush?;
                let cast = e.active_cast.filter(|c| !c.released)?;
                let rooted = e.immobilize_root || (e.attr_c2 & 1) != 0;
                Some((rush, cast, rooted, e.dir, e.spatial))
            })
        else {
            return;
        };

        if rooted {
            self.end_rush_and_snap_to_release(key);
            return;
        }
        if rush.speed_mps_per_tick <= 0 {
            return;
        }

        let target_mps = match cast.target {
            jx2_protocol::WireAttackTarget::EntityId(dw_id) => self
                .by_dw_id
                .get(&dw_id)
                .and_then(|&target_key| self.entities.get(target_key))
                .map_or(rush.target_mps, |target| {
                    let mps = target.mps_pos();
                    (mps.x, mps.y)
                }),
            _ => rush.target_mps,
        };
        if target_mps != rush.target_mps {
            rush.target_mps = target_mps;
            if let Some(r) = self.entities.get_mut(key).and_then(|e| e.rush.as_mut()) {
                r.target_mps = target_mps;
            }
        }

        let max_step = i32::from(crate::movement::MAX_STEP_SPEED_MPS);
        let full_substeps = rush.speed_mps_per_tick / max_step;
        let rem_substep = rush.speed_mps_per_tick % max_step;
        for chunk in (0..full_substeps)
            .map(|_| max_step)
            .chain((rem_substep > 0).then_some(rem_substep))
        {
            let step = jump_move_step(
                self.obstacle_grid.as_ref(),
                Some(&self.subworld),
                &spatial,
                dir64,
                chunk,
            );
            if step.next_spatial != spatial {
                if self.set_entity_subcell_pos(key, step.next_spatial).is_err() {
                    self.end_rush_and_snap_to_release(key);
                    break;
                }
                spatial = step.next_spatial;
            }
            if !rush.allow_pass_target {
                let cur_mps = map_to_mps(&spatial);
                let dx = i64::from(cur_mps.x) - i64::from(target_mps.0);
                let dy = i64::from(cur_mps.y) - i64::from(target_mps.1);
                if step.blocked || dx * dx + dy * dy < 64 * 64 {
                    self.end_rush_and_snap_to_release(key);
                    break;
                }
            }
        }
    }

    fn step_leap_phase(
        &mut self,
        key: EntityKey,
        doing: NpcDoing,
        leap: LeapTrajectoryState,
    ) -> Result<(), WorldError> {
        let (cur_frame, total_frames, spatial, active_cast) = {
            let entity = self
                .entities
                .get_mut(key)
                .ok_or(WorldError::InvalidEntityId)?;
            entity.cur_frame += 1;
            (
                entity.cur_frame,
                entity.total_frames.max(1),
                entity.spatial,
                entity.active_cast,
            )
        };

        // See docs/evidence/khinh-cong-leap-trajectory.md §3 (`0x004a61d0..0x004a6524`).
        match doing {
            NpcDoing::Special1 => {
                if cur_frame >= total_frames {
                    if leap.mid_frames > 0 {
                        if let Some(entity) = self.entities.get_mut(key) {
                            entity.doing = NpcDoing::Special2;
                            entity.cur_frame = 0;
                            entity.total_frames = u32::from(leap.mid_frames).max(1);
                        }
                    } else {
                        self.enter_leap_special3(key, leap);
                    }
                } else if cur_frame >= 5
                    && self.advance_leap_step(key, spatial, leap.dir64, leap.speed)?
                {
                    if let Some(entity) = self.entities.get_mut(key) {
                        entity.cur_frame = entity.total_frames;
                    }
                }
            }
            NpcDoing::Special2 => {
                if cur_frame >= total_frames {
                    self.enter_leap_special3(key, leap);
                } else if self.advance_leap_step(key, spatial, leap.dir64, leap.speed)? {
                    if let Some(entity) = self.entities.get_mut(key) {
                        entity.cur_frame = entity.total_frames;
                    }
                }
            }
            NpcDoing::Special3 => {
                if cur_frame >= total_frames {
                    if leap.skill_type == 7 && Some(key) == self.local_player {
                        if let Some(cast) = active_cast {
                            self.record_local_skill_cooldown(
                                leap.skill_id,
                                self.current_tick,
                                0,
                                cast.cooldown_delay_ticks,
                            );
                        }
                    }
                    self.presented_burst_casts.remove(&key);
                    self.spawned_burst_missiles.remove(&key);
                    if let Some(entity) = self.entities.get_mut(key) {
                        entity.leap = None;
                        entity.active_cast = None;
                        entity.doing = NpcDoing::Stand;
                        entity.cur_frame = 0;
                        entity.total_frames = 0;
                        entity.last_attack_target = None;
                    }
                } else if leap.skill_type != 14
                    && cur_frame <= total_frames.saturating_sub(5)
                    && self.advance_leap_step(key, spatial, leap.dir64, leap.speed)?
                {
                    if let Some(entity) = self.entities.get_mut(key) {
                        entity.cur_frame = entity.total_frames;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Advances the accepted skill action on the fixed world tick. Legacy anchor: 0x004a6780.
    ///
    /// Advances an entity's finite state machine and movement by one 18 TPS simulation tick:
    ///
    /// - For `Walk` and `Run`, immediately transitions to `NpcDoing::Stand` (resetting
    ///   `local_path_finder`) without moving when `immobilize_root` is true. Otherwise, when
    ///   `obstacle_grid` is `Some`, routes through `move_multi_step_with_avoidance` against
    ///   `obstacle_grid` and `&self.subworld` occupancy, updating `spatial` and `region_slot`
    ///   via `set_entity_subcell_pos` and transitioning to `NpcDoing::Stand` when `stopped`.
    /// - For `Jump`, `MovePos`, `KnockBack`, `Drag`, and `Walk`/`Run` when `obstacle_grid` is
    ///   `None`, executes `move_one_step` and updates `spatial` and `region_slot` via
    ///   `set_entity_subcell_pos`, transitioning to `NpcDoing::Stand` upon arrival.
    /// - For `Attack` with `active_cast == Some(cast)`, advances `cur_frame`; when `!cast.released`
    ///   and `cur_frame >= cast.release_frame`, marks `cast.released = true`, transitions
    ///   `Attack -> Cast`, and pushes a `CastReleaseEvent` into `self.cast_release_events`. Once
    ///   `cur_frame >= cast.total_frames` (either during `Attack` when `release_frame == total_frames`
    ///   or during `Cast`), clears `active_cast = None` and transitions to `NpcDoing::Stand`
    ///   (`cur_frame = 0`).
    /// - For `Special1..=Special3` when `leap == Some(...)`, executes 3-phase leap stepping
    ///   (`Special1 -> Special2 -> Special3 -> Stand`) via `step_leap_phase`, advancing along
    ///   `dir64` with `jump_move_step` (or snapping to `target_mps` on `Special3` entry for
    ///   `skill_type == 14`) and clearing `leap = None` / `active_cast = None` on completion.
    /// - For `Attack` and `Cast` when `active_cast == None`, `Special1..=Special3` when
    ///   `leap == None`, and other timed states (`Hurt`, `Block`, `Dodge`, `GetUp`, `Hurt2`,
    ///   `SpecialSkill`, `Special4`, `Revive`), transitions to `NpcDoing::Stand` when
    ///   `cur_frame >= total_frames.max(1)`.
    /// - For `Knockdown` (`10`), transitions into `NpcDoing::GetUp` (`11`, 27 frames)
    ///   when `cur_frame >= total_frames`.
    /// - For terminal states (`Death` `5`, `Corpse` `6`), holds state and clamps `cur_frame`
    ///   instead of returning to `Stand`.
    pub fn step_entity_fsm(&mut self, key: EntityKey) -> Result<(), WorldError> {
        let (
            target,
            speed,
            is_movement,
            immobilize_root,
            allow_high_speed,
            is_walk_or_run,
            spatial,
            cur_dir,
            mut finder,
        ) = {
            let entity = self.entities.get(key).ok_or(WorldError::InvalidEntityId)?;
            let (target, speed, is_movement, is_walk_or_run) = match entity.doing {
                NpcDoing::Walk => (entity.target_mps, entity.walk_speed, true, true),
                NpcDoing::Run => (entity.target_mps, entity.run_speed, true, true),
                NpcDoing::Jump => (entity.target_mps, entity.jump_speed, true, false),
                NpcDoing::MovePos => (None, 0, false, false),
                NpcDoing::KnockBack if entity.target_mps.is_some() => {
                    let speed = if entity.knockback_speed > 0 {
                        entity.knockback_speed
                    } else {
                        entity.walk_speed
                    };
                    (entity.target_mps, speed, true, false)
                }
                NpcDoing::KnockBack | NpcDoing::Drag => (None, 0, false, false),
                _ => (None, 0, false, false),
            };
            (
                target,
                speed,
                is_movement,
                entity.immobilize_root,
                entity.allow_high_speed,
                is_walk_or_run,
                entity.spatial,
                entity.dir,
                entity.local_path_finder,
            )
        };

        if is_movement {
            if is_walk_or_run && immobilize_root {
                self.reset_entity_to_stand(key);
                return Ok(());
            }

            let Some((tx, ty)) = target else {
                self.reset_entity_to_stand(key);
                return Ok(());
            };

            if is_walk_or_run {
                if let Some(ref grid) = self.obstacle_grid {
                    let step = move_multi_step_with_avoidance(
                        grid,
                        Some(&self.subworld),
                        &mut finder,
                        &spatial,
                        cur_dir,
                        (tx, ty),
                        speed,
                        allow_high_speed,
                    );
                    if let Some(entity) = self.entities.get_mut(key) {
                        entity.local_path_finder = finder;
                        if step.stopped {
                            entity.local_path_finder.reset();
                        }
                    }

                    if let Some(r) = step.unloaded_region {
                        if step.next_spatial != spatial {
                            let _ = self.set_entity_subcell_pos(key, step.next_spatial);
                        }
                        self.reset_entity_to_stand(key);
                        return Err(WorldError::RegionNotActive(r));
                    }

                    return self.finish_movement_step(
                        key,
                        step.next_spatial,
                        step.dir,
                        step.stopped,
                    );
                }
            }

            let step = move_one_step(&spatial, tx, ty, speed);
            self.finish_movement_step(key, step.next_spatial, step.dir, step.reached)
        } else {
            let doing = self
                .entities
                .get(key)
                .ok_or(WorldError::InvalidEntityId)?
                .doing;
            match doing {
                NpcDoing::Attack => self.step_attack_frame(key),
                NpcDoing::Cast => self.step_cast_frame(key),
                NpcDoing::Special1 | NpcDoing::Special2 | NpcDoing::Special3 => {
                    self.step_special_frame(key, doing)
                }
                _ => self.step_animation_frame(key),
            }
        }
    }

    fn step_attack_frame(&mut self, key: EntityKey) -> Result<(), WorldError> {
        let cast_burst = self
            .entities
            .get(key)
            .and_then(|e| e.active_cast.map(|c| (c.skill_id, c.cast_seq)));
        if let Some((skill_id, cast_seq)) = cast_burst {
            self.spawn_cast_burst_effects(key, skill_id, cast_seq);
            self.queue_cast_start_missile_spawn(key);
        }
        let is_zero_missile = cast_burst.is_some_and(|(skill_id, _)| {
            self.skills
                .combat_row(skill_id)
                .is_some_and(|row| row.missile_id == 0)
        });
        let entity = self
            .entities
            .get_mut(key)
            .ok_or(WorldError::InvalidEntityId)?;
        entity.cur_frame += 1;
        let should_step_rush =
            entity.rush.is_some() && entity.active_cast.is_some_and(|c| !c.released);
        if should_step_rush {
            self.step_rush_tick(key);
        }
        let entity = self
            .entities
            .get_mut(key)
            .ok_or(WorldError::InvalidEntityId)?;
        let mut released_end_sfx: Option<(u32, u16, (i32, i32))> = None;
        let mut released_sub_skill: Option<(u32, u16, u8)> = None;
        let mut cleared_cast = false;
        let mut completed_cast: Option<ActiveCastState> = None;
        if let Some(mut cast) = entity.active_cast {
            if !cast.released && entity.cur_frame >= cast.release_frame {
                cast.released = true;
                entity.doing = NpcDoing::Cast;
                entity.rush = None;
                let release_ev = CastReleaseEvent {
                    caster_dw_id: entity.dw_id,
                    skill_id: cast.skill_id,
                    skill_level: cast.skill_level,
                    target: cast.target,
                    tick: self.current_tick,
                };
                let mps = entity.mps_pos();
                released_end_sfx = Some((entity.dw_id, cast.skill_id, (mps.x, mps.y)));
                released_sub_skill = Some((entity.dw_id, cast.skill_id, cast.skill_level));
                self.cast_release_events.push(release_ev);
                if is_zero_missile {
                    self.pending_missile_spawns.push(release_ev);
                }
            }
            if entity.cur_frame >= cast.total_frames {
                entity.active_cast = None;
                entity.rush = None;
                entity.doing = NpcDoing::Stand;
                entity.cur_frame = 0;
                entity.total_frames = 0;
                entity.last_attack_target = None;
                cleared_cast = true;
                completed_cast = Some(cast);
            } else {
                entity.active_cast = Some(cast);
            }
        } else {
            cleared_cast = true;
            let total = entity.total_frames.max(1);
            if entity.cur_frame >= total {
                entity.rush = None;
                entity.doing = NpcDoing::Stand;
                entity.cur_frame = 0;
                entity.total_frames = 0;
                entity.last_attack_target = None;
            }
        }
        if cleared_cast {
            self.presented_burst_casts.remove(&key);
            self.spawned_burst_missiles.remove(&key);
        }
        if let Some((caster_dw_id, skill_id, caster_mps)) = released_end_sfx {
            self.spawn_cast_end_effect(caster_dw_id, skill_id, caster_mps);
        }
        if let Some((caster_dw_id, skill_id, skill_level)) = released_sub_skill {
            for ev in self.resolve_cast_sub_skills(caster_dw_id, skill_id, skill_level) {
                if self.sub_skill_cast_events.len() >= MAX_SUB_SKILL_CAST_EVENTS {
                    self.sub_skill_cast_events.pop_front();
                }
                self.sub_skill_cast_events.push_back(ev);
            }
        }
        if let Some(completed) = completed_cast {
            let _ = self.try_chain_following_skill(key, completed);
        }
        Ok(())
    }

    fn step_cast_frame(&mut self, key: EntityKey) -> Result<(), WorldError> {
        let entity = self
            .entities
            .get_mut(key)
            .ok_or(WorldError::InvalidEntityId)?;
        entity.cur_frame += 1;
        let mut cleared_cast = false;
        let mut completed_cast: Option<ActiveCastState> = None;
        if let Some(cast) = entity.active_cast {
            if entity.cur_frame >= cast.total_frames {
                entity.active_cast = None;
                entity.doing = NpcDoing::Stand;
                entity.cur_frame = 0;
                entity.total_frames = 0;
                entity.last_attack_target = None;
                cleared_cast = true;
                completed_cast = Some(cast);
            }
        } else {
            cleared_cast = true;
            let total = entity.total_frames.max(1);
            if entity.cur_frame >= total {
                entity.doing = NpcDoing::Stand;
                entity.cur_frame = 0;
                entity.total_frames = 0;
                entity.last_attack_target = None;
            }
        }
        if cleared_cast {
            self.presented_burst_casts.remove(&key);
            self.spawned_burst_missiles.remove(&key);
        }
        if let Some(completed) = completed_cast {
            let _ = self.try_chain_following_skill(key, completed);
        }
        Ok(())
    }

    fn step_special_frame(&mut self, key: EntityKey, doing: NpcDoing) -> Result<(), WorldError> {
        let leap = self
            .entities
            .get(key)
            .ok_or(WorldError::InvalidEntityId)?
            .leap;
        if let Some(leap) = leap {
            return self.step_leap_phase(key, doing, leap);
        }
        let entity = self
            .entities
            .get_mut(key)
            .ok_or(WorldError::InvalidEntityId)?;
        entity.cur_frame += 1;
        let total = entity.total_frames.max(1);
        if entity.cur_frame >= total {
            entity.doing = NpcDoing::Stand;
            entity.cur_frame = 0;
            entity.total_frames = 0;
            entity.last_attack_target = None;
        }
        Ok(())
    }

    fn step_animation_frame(&mut self, key: EntityKey) -> Result<(), WorldError> {
        let entity = self
            .entities
            .get_mut(key)
            .ok_or(WorldError::InvalidEntityId)?;
        match entity.doing {
            NpcDoing::Hurt
            | NpcDoing::Block
            | NpcDoing::Dodge
            | NpcDoing::GetUp
            | NpcDoing::Hurt2
            | NpcDoing::SpecialSkill
            | NpcDoing::Special4
            | NpcDoing::RunAttack
            | NpcDoing::ManyAttack
            | NpcDoing::JumpAttack
            | NpcDoing::RunAttackMagic
            | NpcDoing::Revive
            | NpcDoing::MovePos
            | NpcDoing::Drag => {
                entity.cur_frame += 1;
                let total = entity.total_frames.max(1);
                if entity.cur_frame >= total {
                    entity.doing = NpcDoing::Stand;
                    entity.cur_frame = 0;
                    entity.total_frames = 0;
                    entity.last_attack_target = None;
                }
            }
            NpcDoing::Knockdown => {
                entity.cur_frame += 1;
                let total = entity.total_frames.max(1);
                if entity.cur_frame >= total {
                    // Transitions Knockdown (10) into GetUp (11) with 27 frames (0x1b).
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
            NpcDoing::KnockBack => {}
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

    /// Executes one 18 TPS activation pass across the active 3x3 region window
    /// (`KSubWorld::Activate` `0x00553640` -> `KRegion::Activate` `0x005addb0` ->
    /// `KNpc::Activate` `0x0049c690`).
    ///
    /// - Activates the live local player once first when it is linked in an active region.
    /// - Iterates `subworld.active_window` in slot order, snapshotting each region's entity
    ///   list upon visiting that slot so cross-region handovers cannot corrupt iteration.
    /// - Checks `entity.last_active_tick == Some(loop_rate)` (`KNpc+0x3918`, `0x0049c6a8`)
    ///   and stamps `Some(loop_rate)` **before** [`Self::step_entity_fsm`] (`0x0049c71a`),
    ///   preventing double-ticking when an entity crosses into a later region slot.
    /// - Ignores non-fatal per-entity `RegionNotActive` stops (the entity has already
    ///   transitioned to `Stand`) so sibling entities continue activating.
    /// - Public library API consumed by `WorldSimulation::step_ticks` (`TASK-11-07-02`).
    pub fn step_single_tick(&mut self, loop_rate: u64) {
        self.current_tick = loop_rate;
        self.tick_pending_skill_audio();
        if let Some(local_key) = self.local_player {
            let local_active = self.entities.get(local_key).is_some_and(|e| {
                e.region_slot.is_some() && self.subworld.is_region_active(e.spatial.region)
            });
            if local_active {
                self.activate_entity_once(local_key, loop_rate);
            }
        }

        let active_slots: Vec<usize> = self
            .subworld
            .active_window
            .iter()
            .flatten()
            .copied()
            .collect();

        for slot in active_slots {
            let keys: Vec<EntityKey> = match self.subworld.pool[slot].as_ref() {
                Some(reg) => reg.entities.clone(),
                None => continue,
            };
            for key in keys {
                self.activate_entity_once(key, loop_rate);
            }
        }

        self.spawn_pending_missiles();
        let pre_hit_missiles: Vec<jx2_combat::MissileKey> = self
            .missiles
            .iter()
            .filter(|(_, m)| {
                matches!(
                    m.phase,
                    jx2_combat::MissilePhase::Wait | jx2_combat::MissilePhase::Fly
                )
            })
            .map(|(k, _)| k)
            .collect();
        let local_pk_view = self.local_pk_relation_view();
        let occ = WorldMissileOccupancy {
            subworld: &self.subworld,
            entities: &self.entities,
            by_dw_id: &self.by_dw_id,
            custom_camps: &self.custom_camps,
            local_pk_view,
            local_counterpart: self.counterparts.local_counterpart,
            remote_counterparts: &self.counterparts.remote_counterparts,
            local_team: &self.local_team,
            verified_absent_counterparts: &self.counterparts.verified_absent_counterparts,
        };
        let by_dw_id = &self.by_dw_id;
        let entities = &self.entities;
        self.missiles.step_tick(
            self.current_tick,
            self.obstacle_grid.as_ref(),
            Some(&occ),
            |dw_id| {
                let key = by_dw_id.get(&dw_id).copied()?;
                let mps = entities.get(key)?.mps_pos();
                Some((mps.x, mps.y))
            },
        );
        let mut hit_target_sfx = Vec::new();
        for m_key in pre_hit_missiles {
            if let Some(m) = self.missiles.get(m_key) {
                if m.phase == jx2_combat::MissilePhase::Collision {
                    let mps = map_to_mps(&m.spatial);
                    let anchor_dw_id = self.find_hit_entity_dw_id_for_missile(m);
                    hit_target_sfx.push((m.skill_id, anchor_dw_id, (mps.x, mps.y)));
                }
            }
        }
        for hit in self.missiles.drain_pierce_hit_events() {
            let mps = map_to_mps(&hit.hit_spatial);
            let anchor_dw_id =
                self.find_hit_entity_dw_id_at_cell(hit.hit_spatial, hit.launcher_dw_id);
            hit_target_sfx.push((hit.skill_id, anchor_dw_id, (mps.x, mps.y)));
        }
        for (skill_id, anchor_dw_id, fallback_mps) in hit_target_sfx {
            self.spawn_target_sfx(skill_id, anchor_dw_id, fallback_mps, self.current_tick);
        }
        self.consume_missile_phase_sfx_events(self.current_tick);
        self.consume_chained_skill_events();
        self.skill_effects.retain(|fx| {
            if fx.looping {
                return true;
            }
            let active_start = fx.start_tick.saturating_add(u64::from(fx.wait_ticks));
            loop_rate.saturating_sub(active_start) < DEFAULT_ONE_SHOT_SKILL_EFFECT_LIFETIME_TICKS
        });
    }

    fn activate_entity_once(&mut self, key: EntityKey, loop_rate: u64) {
        let Some(entity) = self.entities.get_mut(key) else {
            return;
        };
        if entity.last_active_tick == Some(loop_rate) {
            return;
        }
        entity.last_active_tick = Some(loop_rate);
        if let Some(bubble) = &entity.chat_bubble {
            if loop_rate.saturating_sub(bubble.spawn_tick) >= u64::from(bubble.duration_ticks) {
                entity.chat_bubble = None;
            }
        }
        let _ = self.step_entity_fsm(key);
    }
}
