use super::*;

impl WorldSyncHandler {
    /// Applies a valid feedback frame to the resolved entity's overhead queue. Legacy anchor: 0x004f7cb0.
    pub(super) fn on_combat_feedback(
        &mut self,
        world: &mut WorldState,
        p: &S2cCombatFeedback,
        current_tick: u64,
    ) {
        if p.amount <= 0 {
            return;
        }
        let Some(key) = world.get_by_dw_id(p.target_dw_id) else {
            return;
        };
        let Some(entity) = world.get_mut(key) else {
            return;
        };
        entity
            .overhead_feedback
            .push(p.amount, p.effective_kind(), current_tick);
        if p.opcode == S2cCombatFeedback::HIT_OPCODE {
            entity.entity_flags |= 0x10;
        }
    }

    /// Applies server missile messages to the live projectile store. Legacy anchor: 0x004e5b60.
    pub(super) fn on_missile_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cMissileSync,
        current_tick: u64,
    ) {
        let region = mps_to_map(WorldMpsCoord::new_2d(p.mps_x, p.mps_y)).region;
        if world.local_player.is_none() {
            tracing::debug!(
                missile_id = p.missile_id,
                skill_id = p.skill_id,
                skill_level = p.skill_level,
                launcher_dw_id = p.launcher_dw_id,
                phase = ?p.phase,
                ?region,
                "dropping S2C 0x2b missile sync: local player not spawned"
            );
            return;
        }
        if !world.skills.is_valid_skill_level(p.skill_id, p.skill_level) {
            tracing::debug!(
                missile_id = p.missile_id,
                skill_id = p.skill_id,
                skill_level = p.skill_level,
                launcher_dw_id = p.launcher_dw_id,
                phase = ?p.phase,
                ?region,
                "dropping S2C 0x2b missile sync: invalid skill/level"
            );
            return;
        }
        if !world.subworld.is_region_loaded(region) {
            tracing::debug!(
                missile_id = p.missile_id,
                skill_id = p.skill_id,
                skill_level = p.skill_level,
                launcher_dw_id = p.launcher_dw_id,
                phase = ?p.phase,
                ?region,
                "dropping S2C 0x2b missile sync: region not loaded"
            );
            return;
        }
        let launcher = world
            .get_by_dw_id(p.launcher_dw_id)
            .and_then(|key| world.get(key));
        let launcher_exists = launcher.is_some();
        let dir = if let Some(launcher) = launcher {
            let launcher_mps = launcher.mps_pos();
            let dx = p.mps_x - launcher_mps.x;
            let dy = p.mps_y - launcher_mps.y;
            if dx != 0 || dy != 0 {
                dir64_from_delta(dx, dy)
            } else {
                launcher.dir
            }
        } else {
            0
        };
        let overrides = world.resolve_skill_missile_overrides(p.skill_id, p.skill_level);
        let prev_phase = (p.missile_id != 0)
            .then(|| world.missiles.get_by_net_id(p.missile_id))
            .flatten()
            .map(|(_, m)| m.phase);
        let synced = world.missiles.apply_s2c_sync(
            p,
            &world.missile_table,
            &world.skills,
            launcher_exists,
            dir,
            &overrides,
            current_tick,
        );
        if synced.is_none() {
            tracing::debug!(
                missile_id = p.missile_id,
                skill_id = p.skill_id,
                skill_level = p.skill_level,
                launcher_dw_id = p.launcher_dw_id,
                phase = ?p.phase,
                ?region,
                "dropping S2C 0x2b missile sync: apply_s2c_sync rejected"
            );
        }
        if synced.is_some()
            && p.phase == jx2_protocol::MissileSyncPhase::Collision
            && prev_phase != Some(jx2_combat::MissilePhase::Collision)
        {
            world.spawn_target_sfx(p.skill_id, None, (p.mps_x, p.mps_y), current_tick);
        }
        world.consume_missile_phase_sfx_events(current_tick);
        world.consume_chained_skill_events();
    }

    /// `0x2a` `S2C_NpcDeathSync`: local-player death sync (applies cmd 8 death cast).
    pub(super) fn on_npc_death_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cNpcDeathSync,
        current_tick: u64,
    ) {
        let Some(key) = world.get_by_dw_id(p.id) else {
            return;
        };
        if world.local_player != Some(key) {
            return;
        }
        if world
            .get(key)
            .is_some_and(|entity| entity.region_slot.is_none())
        {
            if let Some(entity) = world.get_mut(key) {
                reset_to_on_stand(entity);
            }
            return;
        }
        let previous_dir = world.get(key).map_or(0, |entity| entity.dir);
        let applied = self.send(world, key, NpcCommand::Death { frames: Some(0x36) });
        if applied {
            if let Some(entity) = world.get_mut(key) {
                apply_cmd8_death_cast(entity);
                entity.dir = previous_dir;
                entity.quest_marker = None;
            }
            world.local_statuses.apply_death_preservation(current_tick);
        }
    }

    pub(super) fn apply_stationary_reaction(
        &mut self,
        world: &mut WorldState,
        key: EntityKey,
        p: &S2cNpcCommandSync,
        command_id: u8,
        is_local: bool,
    ) {
        // Stationary combat reactions (`5` Hurt, `6` Block, `7` Dodge); never read `(param_x, param_y)` as coordinates.
        // See docs/evidence/s2c-0x26-combat-reaction-rubberbanding.md.
        let doing = match command_id {
            0x05 => NpcDoing::Hurt,
            0x06 => NpcDoing::Block,
            _ => NpcDoing::Dodge,
        };
        let probe = NpcCommand::Action {
            doing,
            frames: Some(1),
        };
        let can_accept = world.get(key).is_some_and(|entity| {
            can_change_doing_for_entity(
                entity.doing,
                entity.cur_frame,
                entity.total_frames,
                entity.target_mps.is_some(),
                is_local,
                &probe,
            )
        });
        if !can_accept {
            return;
        }
        let frames = world
            .entity_and_templates_mut(key)
            .map(|(entity, templates)| {
                resolve_reaction_frames(entity, templates, u32::from(command_id), p.param_y)
            })
            .unwrap_or(1);
        self.send(
            world,
            key,
            NpcCommand::Action {
                doing,
                frames: Some(frames.min(u16::MAX as u32) as u16),
            },
        );
    }
}
