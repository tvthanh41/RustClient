use super::*;

#[derive(Default)]
pub(super) struct CrossMapNavState {
    pub(super) world_path: WorldPathGraph,
    pub(super) pending_wayout_sel_chain: Option<PendingWayOutSelChain>,
    pub(super) pending_wayout_npc: Option<PendingWayOutNpc>,
    pub(super) pending_cross_map_resume: Option<PendingCrossMapResume>,
    pub(super) cross_map_owner_dw_id: Option<u32>,
}

impl GameSession {
    /// Loads `\settings\PathFinder\WorldPathInfo.txt` and `WorldPathLimits.txt` from VFS.
    pub fn attach_world_path_from_vfs(
        &mut self,
        vfs: &jx2_vfs::Vfs,
    ) -> Result<(), jx2_data::DataError> {
        self.cross_map_nav.world_path = WorldPathGraph::from_vfs(vfs)?;
        Ok(())
    }

    /// Installs a pre-parsed [`WorldPathGraph`] for cross-map route planning.
    pub fn attach_world_path(&mut self, graph: WorldPathGraph) {
        self.cross_map_nav.world_path = graph;
    }

    /// Returns the loaded [`WorldPathGraph`].
    #[must_use]
    pub fn world_path(&self) -> &WorldPathGraph {
        &self.cross_map_nav.world_path
    }

    /// Returns `true` while a cross-map route plan, `WayOutNPC` approach/Say chain, or
    /// post-`SyncWorld` continuation is active.
    #[must_use]
    pub fn has_active_cross_map_plan(&self) -> bool {
        self.auto_move.cross_map_plan().is_some()
            || self.cross_map_nav.pending_wayout_sel_chain.is_some()
            || self.cross_map_nav.pending_wayout_npc.is_some()
            || self.cross_map_nav.pending_cross_map_resume.is_some()
    }

    /// Plans and executes same-map or cross-map auto-movement to `(dest_map_id, dest_mps)`.
    ///
    /// Delegates to same-map movement when `dest_map_id == current_map_id`; otherwise computes a
    /// `WorldPathGraph::plan_route` hop chain (`Trap`, `Npc`/`FactionNpc`, `Scroll`, `Rapid`) and
    /// launches hop 0 (`docs/evidence/quest-markers-and-crossmap-seam.md` §4).
    pub fn start_cross_map_auto_move(
        &mut self,
        dest_map_id: u16,
        dest_mps: (i32, i32),
    ) -> Result<(), String> {
        self.start_cross_map_auto_move_opt(dest_map_id, Some(dest_mps))
    }

    /// Plans and executes cross-map travel to `dest_map_id` without a final same-map walk on arrival.
    pub fn start_cross_map_auto_move_to_map(&mut self, dest_map_id: u16) -> Result<(), String> {
        self.start_cross_map_auto_move_opt(dest_map_id, None)
    }

    fn start_cross_map_auto_move_opt(
        &mut self,
        dest_map_id: u16,
        dest_mps: Option<(i32, i32)>,
    ) -> Result<(), String> {
        let local_key = self
            .sim
            .world
            .local_player
            .ok_or_else(|| "local player is not connected".to_owned())?;
        let local_entity = self
            .sim
            .world
            .get(local_key)
            .ok_or_else(|| "local player entity not found".to_owned())?;
        let move_blocked = local_entity.doing.blocks_client_move()
            || local_entity.immobilize_root
            || (local_entity.attr_c2 & 1) != 0;
        let local_dw_id = local_entity.dw_id;
        if move_blocked {
            self.pending_chase_attack = None;
            self.follow_target_dw_id = None;
            return Err("local player movement is currently blocked".to_owned());
        }
        let current_map_id = u16::try_from(self.sim.world.subworld.subworld_id)
            .map_err(|_| "current map ID out of u16 range".to_owned())?;

        if dest_map_id == current_map_id {
            self.clear_cross_map_state();
            self.auto_move.clear_cross_map_plan();
            let Some(dest_mps) = dest_mps else {
                self.pending_chase_attack = None;
                self.follow_target_dw_id = None;
                return Ok(());
            };
            let started = if self.sim.world.obstacle_grid.is_some() {
                self.request_automove(dest_mps)
                    .map_err(|err| err.to_string())?
            } else {
                self.pending_chase_attack = None;
                self.follow_target_dw_id = None;
                self.issue_move_command(dest_mps, false)
            };
            return if started {
                Ok(())
            } else {
                Err("failed to start same-map auto-move".to_owned())
            };
        }

        let ctx = self.build_player_travel_context();
        let hops = self
            .cross_map_nav
            .world_path
            .plan_route(current_map_id, dest_map_id, &ctx)
            .ok_or_else(|| {
                format!("no eligible cross-map route from map {current_map_id} to {dest_map_id}")
            })?;
        if hops.is_empty() {
            return Err(format!(
                "empty cross-map route from map {current_map_id} to {dest_map_id}"
            ));
        }

        self.cancel_automove();
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        self.cross_map_nav.cross_map_owner_dw_id = Some(local_dw_id);
        self.auto_move.start_cross_map_plan(hops, dest_mps);
        if let Err(err) = self.begin_active_cross_map_hop() {
            self.cancel_automove();
            return Err(err);
        }
        Ok(())
    }

    /// Resolves a same-map or cross-map `<ActionPoint=NpcName,action>` target and starts auto-move.
    pub fn navigate_to_quest_action_point(
        &mut self,
        point: &jx2_quest::QuestActionPoint,
    ) -> Result<bool, String> {
        let target_name = jx2_quest::normalize_npc_name(&point.npc_name).to_lowercase();
        if target_name.is_empty() {
            return Err("quest action point has empty NPC name".to_owned());
        }
        let local_key = self
            .sim
            .world
            .local_player
            .ok_or_else(|| "local player is not connected".to_owned())?;
        let local_pos = self
            .sim
            .world
            .get(local_key)
            .ok_or_else(|| "local player entity not found".to_owned())?
            .mps_pos();

        let (action_kind, explicit_target) = parse_action_point_target(&point.action);
        if let Some(target) = explicit_target {
            if u32::from(target.map_id) != self.sim.world.subworld.subworld_id {
                let dest_mps = target.mps.or_else(|| {
                    self.cross_map_nav
                        .world_path
                        .find_npc_location_by(|name| {
                            jx2_quest::normalize_npc_name(name).to_lowercase() == target_name
                        })
                        .filter(|&(map_id, _)| map_id == target.map_id)
                        .map(|(_, cell)| world_path_cell_to_mps(cell))
                });
                self.start_cross_map_auto_move_opt(target.map_id, dest_mps)?;
                return Ok(false);
            }
        }

        let matched = self
            .sim
            .world
            .active_entities()
            .into_iter()
            .filter(|(key, entity)| {
                *key != local_key
                    && !matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse)
                    && jx2_quest::normalize_npc_name(&entity.name).to_lowercase() == target_name
            })
            .min_by_key(|(_, entity)| {
                let p = entity.mps_pos();
                let dx = i64::from(p.x - local_pos.x);
                let dy = i64::from(p.y - local_pos.y);
                dx * dx + dy * dy
            })
            .map(|(_, entity)| (entity.dw_id, entity.kind, entity.mps_pos()));

        let Some((npc_dw_id, npc_kind, target_pos)) = matched else {
            if let Some((dest_map_id, cell)) =
                self.cross_map_nav.world_path.find_npc_location_by(|name| {
                    jx2_quest::normalize_npc_name(name).to_lowercase() == target_name
                })
            {
                if u32::from(dest_map_id) != self.sim.world.subworld.subworld_id {
                    self.start_cross_map_auto_move(dest_map_id, world_path_cell_to_mps(cell))?;
                    return Ok(false);
                }
            }
            return Err(format!(
                "quest action point '{}' is not on current map {}",
                point.npc_name, self.sim.world.subworld.subworld_id
            ));
        };

        if action_kind.eq_ignore_ascii_case("talk")
            && !matches!(
                npc_kind,
                NpcKind::Player | NpcKind::Monster | NpcKind::MonsterLow
            )
        {
            return self.request_talk_to_npc(npc_dw_id);
        }

        if self.sim.world.obstacle_grid.is_some() {
            self.request_automove((target_pos.x, target_pos.y))
                .map_err(|err| err.to_string())
        } else {
            self.pending_chase_attack = None;
            self.follow_target_dw_id = None;
            if self.auto_move.is_active() || self.has_active_cross_map_plan() {
                self.cancel_automove();
            }
            Ok(self.issue_move_command((target_pos.x, target_pos.y), false))
        }
    }

    /// Toggles walk/run, updates active `Walk`/`Run` doing, and queues `C2S 0x24` Run/Walk.
    pub fn toggle_run_mode(&mut self) -> Option<bool> {
        let key = self.sim.world.local_player?;
        let running = !self.sim.world.get(key)?.run_mode;
        self.sim.world.get_mut(key)?.set_run_mode(running);
        self.queue_run_mode_command(running);
        Some(running)
    }

    /// Sets walk/run locally without a wire command; returns `false` when no local player is bound.
    pub fn set_run_mode(&mut self, running: bool) -> bool {
        let Some(player) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get_mut(key))
        else {
            return false;
        };
        player.set_run_mode(running);
        true
    }

    /// `Switch([[sit]])`: queues `C2S 0x24` Sit/Stand (server `0x005ab1b0`); returns `true` when now sitting.
    pub fn toggle_sit(&mut self) -> bool {
        if self.local_player_dw_id().is_none() {
            return false;
        }
        self.sit_requested = !self.sit_requested;
        self.mount_channel = None;
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        self.queue_immed_command(if self.sit_requested {
            IMMED_CMD_SIT
        } else {
            IMMED_CMD_STAND
        });
        self.sit_requested
    }

    /// `Switch([[horse]])`: verifies non-blocking state and equipped horse in slot `0xa` (`0x00516d22`),
    /// then queues `C2S 0x24` Mount (`5`) / Dismount (`6`) and starts the `NpcDoing::RIDE` channel timer.
    pub fn toggle_mount(&mut self) -> Option<bool> {
        let key = self.sim.world.local_player?;
        let actor = self.sim.world.get(key)?;
        if self.sit_requested
            || matches!(
                actor.doing,
                NpcDoing::Death | NpcDoing::Corpse | NpcDoing::RIDE | NpcDoing::SpecialSkill
            )
        {
            return None;
        }
        self.equipment_view()?.equipped(EquipmentSlot::new(0xa))?;
        let riding = actor.equipment.is_riding || (actor.entity_flags & 0x2 != 0);
        let target_riding = !riding;
        if self
            .mount_channel
            .is_some_and(|ch| ch.target_riding == target_riding)
        {
            return None;
        }
        let in_city_or_peace = (actor.entity_flags & 0x8) != 0;
        let max_ticks = if riding || in_city_or_peace { 1 } else { 90 };
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        self.queue_immed_command(if riding {
            IMMED_CMD_DISMOUNT
        } else {
            IMMED_CMD_MOUNT
        });
        self.mount_channel = Some(MountChannel {
            cur_ticks: 0,
            max_ticks,
            target_riding,
        });
        Some(target_riding)
    }

    /// Sets run/walk mode with wire sync (`Switch("run", 0|1)`).
    /// See docs/evidence/lua-4-runtime-shortcuts-and-script-host-commands.md §5.
    pub fn set_run_mode_synced(&mut self, running: bool) -> Option<bool> {
        let key = self.sim.world.local_player?;
        let cur = self.sim.world.get(key)?.run_mode;
        if cur == running {
            return Some(cur);
        }
        self.toggle_run_mode()
    }

    /// Sets sit/stand mode with wire sync (`Switch("sit", 0|1)`).
    pub fn set_sit_mode(&mut self, sitting: bool) -> bool {
        if self.sit_requested == sitting {
            return self.sit_requested;
        }
        self.toggle_sit()
    }

    /// Sets mounted/dismounted state with wire sync (`Switch("horse", 0|1)`).
    pub fn set_mount_mode(&mut self, mounted: bool) -> Option<bool> {
        let key = self.sim.world.local_player?;
        let actor = self.sim.world.get(key)?;
        let riding = actor.equipment.is_riding || (actor.entity_flags & 0x2 != 0);
        if riding == mounted {
            return Some(riding);
        }
        self.toggle_mount()
    }

    pub(super) fn advance_mount_channel_tick(&mut self) {
        if let Some(ch) = self.mount_channel.as_mut() {
            ch.cur_ticks = ch.cur_ticks.saturating_add(1);
            if ch.cur_ticks >= ch.max_ticks {
                self.mount_channel = None;
            }
        }
    }

    pub(super) fn local_player_riding(&self) -> Option<bool> {
        let key = self.sim.world.local_player?;
        let actor = self.sim.world.get(key)?;
        Some(actor.equipment.is_riding || (actor.entity_flags & 0x2 != 0))
    }

    fn queue_run_mode_command(&mut self, running: bool) {
        self.queue_immed_command(if running {
            IMMED_CMD_RUN
        } else {
            IMMED_CMD_WALK
        });
    }

    fn queue_immed_command(&mut self, cmd: u8) {
        let Some(npc_id) = self.local_player_dw_id() else {
            return;
        };
        self.outbound_packets
            .push(ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
                npc_id,
                cmd_kind: NpcCommandKind::from(cmd),
                param_x: 0,
                param_y: 0,
                param_z: 0,
            }));
    }

    /// Cancels active auto-movement (same-map and cross-map) and clears pending tracking state.
    pub fn cancel_automove(&mut self) {
        self.auto_move.cancel();
        self.pending_talk_npc_id = None;
        self.clear_cross_map_state();
        self.pending_waypoint_sync = None;
        self.automation.last_automove_pos = None;
        self.automation.automove_stuck_ticks = 0;
    }

    pub(super) fn clear_cross_map_state(&mut self) {
        self.cross_map_nav.pending_wayout_sel_chain = None;
        self.cross_map_nav.pending_wayout_npc = None;
        self.cross_map_nav.pending_cross_map_resume = None;
        self.cross_map_nav.cross_map_owner_dw_id = None;
    }

    fn stop_same_map_leg_preserving_cross_map(&mut self) {
        self.auto_move.stop_same_map_leg();
        self.pending_waypoint_sync = None;
        self.automation.last_automove_pos = None;
        self.automation.automove_stuck_ticks = 0;
    }

    /// Resets both auto-movement state, [`MovementCommandEmitter`] debounce/target history,
    /// and tracked [`VisualPositionReconciler`] offsets.
    pub fn reset_movement_state(&mut self) {
        self.mount_channel = None;
        self.pending_talk_npc_id = None;
        self.pending_pickup_obj_id = None;
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        self.cancel_automove();
        self.cmd_emitter.reset();
        self.reconciler.clear_all();
    }

    /// Starts client-side player follow (`OperationRequest 0x10` `0x0040b28f`, requires remote `NpcKind::Player`).
    pub fn start_follow_player(&mut self, target_dw_id: u32) -> bool {
        let Some(local_dw_id) = self.local_player_dw_id() else {
            return false;
        };
        if target_dw_id == 0 || target_dw_id == local_dw_id {
            return false;
        }
        let Some(target_key) = self.sim.world.get_by_dw_id(target_dw_id) else {
            return false;
        };
        let Some(target) = self.sim.world.get(target_key) else {
            return false;
        };
        if target.kind != NpcKind::Player
            || matches!(target.doing, NpcDoing::Death | NpcDoing::Corpse)
        {
            return false;
        }
        self.pending_chase_attack = None;
        self.pending_talk_npc_id = None;
        self.pending_pickup_obj_id = None;
        if self.auto_move.is_active() || self.has_active_cross_map_plan() {
            self.cancel_automove();
        }
        self.follow_target_dw_id = Some(target_dw_id);
        true
    }

    /// Cancels active client-side player follow (`0x0058fed6`).
    pub fn clear_follow_player(&mut self) {
        self.follow_target_dw_id = None;
    }

    /// Returns the currently followed remote player's `dw_id`, if any.
    #[must_use]
    pub fn follow_target_dw_id(&self) -> Option<u32> {
        self.follow_target_dw_id
    }

    /// Drains queued `ReconcileEvent`s from `WorldSyncHandler` into `self.reconciler`.
    /// QuickBar and active skills survive `S2C 0x22` (`0x004e2830`); see
    /// `docs/evidence/map-transition-local-player-lifecycle.md` Addendum (2026-12-11).
    pub fn sync_reconciler_events(&mut self) {
        let events = self.sim.sync.take_reconcile_events();
        let local_dw_id = self.local_player_dw_id();
        for e in events.iter().filter(|e| e.kind == ReconcileKind::HardSnap) {
            if Some(e.dw_id) == local_dw_id {
                tracing::info!(old_mps = ?e.old_mps, new_mps = ?e.new_mps, "server hard-snapped the local player");
            } else {
                tracing::debug!(dw_id = e.dw_id, old_mps = ?e.old_mps, new_mps = ?e.new_mps, "server hard-snapped entity");
            }
        }
        self.reconciler.apply_events(events);
    }

    /// Returns the entity's visually smoothed `(x, y)` MPS coordinates without mutating
    /// authoritative `WorldEntity.spatial`, or `None` if `dw_id` is not present.
    #[must_use]
    pub fn visual_entity_mps(&self, dw_id: u32) -> Option<(f32, f32)> {
        let key = self.sim.world.get_by_dw_id(dw_id)?;
        let pos = self.sim.world.get(key)?.mps_pos();
        Some(self.reconciler.visual_mps(dw_id, (pos.x, pos.y)))
    }

    /// Handles a screen-space click-to-move request against the local player.
    ///
    /// Checks blocking gates before cancelling active [`AutoMoveController`], switches between
    /// direct movement and A* auto-movement via [`has_direct_los`], applies local prediction, and
    /// queues `C2S 0x23` (`NpcCommandSync`) when permitted.
    pub fn request_click_move(&mut self, camera: &IsometricCamera, screen: ScreenCoord) -> bool {
        let Some((spatial, cur_mps, map_z, doing, immobilize_root, attr_c2)) =
            self.local_player_move_snapshot()
        else {
            tracing::debug!("click-move ignored: no local player");
            return false;
        };

        let world = camera.screen_to_world(screen, map_z);
        let dest_mps = (world.x, world.y);

        // Ground-click cancels target lock even while Attack/Cast blocks immediate movement (`0x0040c649`).
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;

        // Blocking gates (VA 0x0049d35b..0x0049d4a6) must precede auto-move cancellation (0x0049d678).
        if doing.blocks_client_move() || immobilize_root || (attr_c2 & 1) != 0 {
            tracing::info!(
                ?doing,
                immobilize_root,
                attr_c2,
                "click-move blocked by local state"
            );
            return false;
        }

        self.pending_talk_npc_id = None;
        self.pending_pickup_obj_id = None;
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        self.npc_dialog.close_local();
        if self.auto_move.is_active() || self.has_active_cross_map_plan() {
            self.cancel_automove();
        }
        self.pending_waypoint_sync = None;

        if let Some(ref grid) = self.sim.world.obstacle_grid {
            if !has_direct_los(grid, &spatial, dest_mps, Some(&self.sim.world.subworld))
                && grid.bounds().is_some()
                && self
                    .auto_move
                    .start_to_mps(grid, &mut self.astar, (cur_mps.x, cur_mps.y), dest_mps)
                    .is_ok()
            {
                self.automation.last_automove_pos = Some((cur_mps.x, cur_mps.y));
                self.automation.automove_stuck_ticks = 0;
                return self.dispatch_automove_step((cur_mps.x, cur_mps.y), 0);
            }
        }

        self.issue_move_command(dest_mps, false)
    }

    /// Plans and starts same-map A* auto-movement to `dest_mps` for the local player.
    pub fn request_automove(&mut self, dest_mps: (i32, i32)) -> Result<bool, NavError> {
        let started = self.request_automove_internal(dest_mps, true)?;
        if started && self.has_active_cross_map_plan() {
            self.clear_cross_map_state();
            self.auto_move.clear_cross_map_plan();
        }
        Ok(started)
    }

    pub(super) fn request_automove_internal(
        &mut self,
        dest_mps: (i32, i32),
        cancel_pending_talk: bool,
    ) -> Result<bool, NavError> {
        let Some((_, cur_mps, _, doing, immobilize_root, attr_c2)) =
            self.local_player_move_snapshot()
        else {
            return Ok(false);
        };
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        if doing.blocks_client_move() || immobilize_root || (attr_c2 & 1) != 0 {
            return Ok(false);
        }

        let grid = self
            .sim
            .world
            .obstacle_grid
            .as_ref()
            .ok_or(NavError::UnboundedGrid)?;
        self.auto_move
            .start_to_mps(grid, &mut self.astar, (cur_mps.x, cur_mps.y), dest_mps)?;

        if cancel_pending_talk {
            self.pending_talk_npc_id = None;
        }
        self.pending_pickup_obj_id = None;
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        self.npc_dialog.close_local();
        self.pending_waypoint_sync = None;
        self.automation.last_automove_pos = Some((cur_mps.x, cur_mps.y));
        self.automation.automove_stuck_ticks = 0;
        Ok(self.dispatch_automove_step((cur_mps.x, cur_mps.y), 0))
    }

    /// Returns validated half-open MPS bounds `((min_x, min_y), (max_x, max_y))` derived from the
    /// active `ObstacleGrid::bounds()` (`512 x 1024` MPS per region), or `None` if unbounded/invalid.
    pub fn active_map_mps_bounds(&self) -> Option<((i32, i32), (i32, i32))> {
        let rect = self.sim.world.obstacle_grid.as_ref()?.bounds()?;
        if rect.right < rect.left || rect.bottom < rect.top {
            return None;
        }
        let min_x = rect
            .left
            .checked_mul(jx2_render::coords::REGION_MPS_WIDTH)?;
        let min_y = rect
            .top
            .checked_mul(jx2_render::coords::REGION_MPS_HEIGHT)?;
        let max_x = rect
            .right
            .checked_add(1)?
            .checked_mul(jx2_render::coords::REGION_MPS_WIDTH)?;
        let max_y = rect
            .bottom
            .checked_add(1)?
            .checked_mul(jx2_render::coords::REGION_MPS_HEIGHT)?;
        if max_x <= min_x || max_y <= min_y {
            return None;
        }
        Some(((min_x, min_y), (max_x, max_y)))
    }

    pub(super) fn step_simulation(&mut self, step: StepInfo) -> f32 {
        let total_ns = u128::from(self.session_clock_sub_ms_ns) + step.frame_delta.as_nanos();
        let dt_ms = u64::try_from(total_ns / 1_000_000).unwrap_or(u64::MAX);
        self.session_clock_sub_ms_ns = (total_ns % 1_000_000) as u32;
        self.advance_clock_ms(dt_ms);

        self.sync_reconciler_events();
        for _ in 0..step.ticks {
            self.step_tick();
            if !self.check_pending_wayout_npc_arrival()
                && !self.check_pending_talk_arrival()
                && !self.check_pending_obj_pickup()
                && !self.check_pending_chase_attack()
                && !self.check_follow_player()
            {
                self.drive_automove_tick();
            }
        }
        let frame_dt_ms = (step.frame_delta.as_secs_f32() * 1000.0).min(MAX_VISUAL_FRAME_DELTA_MS);
        self.reconciler.advance(frame_dt_ms);
        frame_dt_ms
    }

    fn local_player_move_snapshot(
        &self,
    ) -> Option<(
        jx2_render::coords::MapCellCoord,
        jx2_render::coords::WorldMpsCoord,
        i32,
        NpcDoing,
        bool,
        u16,
    )> {
        let key = self.sim.world.local_player?;
        let entity = self.sim.world.get(key)?;
        Some((
            entity.spatial,
            entity.mps_pos(),
            entity.map_z,
            entity.doing,
            entity.immobilize_root,
            entity.attr_c2,
        ))
    }

    fn apply_local_move(
        &mut self,
        key: jx2_world::EntityKey,
        run_mode: bool,
        target_mps: (i32, i32),
    ) {
        self.mount_channel = None;
        let cmd = if run_mode {
            NpcCommand::Run {
                target_mps_x: target_mps.0,
                target_mps_y: target_mps.1,
            }
        } else {
            NpcCommand::Walk {
                target_mps_x: target_mps.0,
                target_mps_y: target_mps.1,
            }
        };
        let _ = self.sim.world.send_command(key, cmd);
    }

    pub(super) fn issue_move_command(
        &mut self,
        target_mps: (i32, i32),
        defer_on_debounce: bool,
    ) -> bool {
        let Some(key) = self.sim.world.local_player else {
            return false;
        };
        let Some(entity) = self.sim.world.get(key) else {
            return false;
        };
        let run_mode = entity.run_mode;
        let req = MoveEmitRequest {
            target_mps,
            subworld_id: (self.sim.world.subworld.subworld_id & 0xFFFF) as i32,
            loop_rate: self.sim.loop_rate,
            doing_blocked: entity.doing.blocks_client_move(),
            immobilized: entity.immobilize_root || (entity.attr_c2 & 1) != 0,
            is_moving: matches!(entity.doing, NpcDoing::Walk | NpcDoing::Run),
        };

        match self.cmd_emitter.try_emit_move_to(req) {
            Ok(pkt) => {
                self.outbound_packets
                    .push(ClientPacket::NpcCommandSync(pkt));
                self.sit_requested = false;
                self.pending_waypoint_sync = None;
                self.storage.close_local();
                self.shops.shop.close_local();
                self.shops.equip_shop.close_local();
                self.npc_dialog.close_local();
                self.apply_local_move(key, run_mode, target_mps);
                true
            }
            Err(MoveBlockReason::Debounced) if defer_on_debounce => {
                self.storage.close_local();
                self.shops.shop.close_local();
                self.shops.equip_shop.close_local();
                self.npc_dialog.close_local();
                self.apply_local_move(key, run_mode, target_mps);
                self.pending_waypoint_sync = Some(target_mps);
                true
            }
            Err(_) => false,
        }
    }

    fn dispatch_automove_step(&mut self, cur_mps: (i32, i32), stuck_ticks: u32) -> bool {
        match self.auto_move.advance_if_arrived(cur_mps, stuck_ticks) {
            AutoMoveAction::MoveTo(wx, wy) => self.issue_move_command((wx, wy), true),
            AutoMoveAction::Arrived => {
                self.pending_talk_npc_id = None;
                self.pending_waypoint_sync = None;
                self.automation.last_automove_pos = None;
                self.automation.automove_stuck_ticks = 0;
                let _ = self.check_pending_wayout_npc_arrival();
                false
            }
            AutoMoveAction::Cancelled => {
                self.pending_talk_npc_id = None;
                self.clear_cross_map_state();
                self.pending_waypoint_sync = None;
                self.automation.last_automove_pos = None;
                self.automation.automove_stuck_ticks = 0;
                false
            }
            AutoMoveAction::Idle | AutoMoveAction::Continue => false,
        }
    }

    fn build_player_travel_context(&self) -> PlayerTravelContext {
        let local = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key));
        let (level, faction) = local.map_or((1, 0), |e| (e.level, e.current_camp));
        PlayerTravelContext {
            level,
            faction,
            silver: u64::try_from(self.silver.bag_silver().max(0)).unwrap_or(0),
            available_scrolls: self.available_bag_scrolls(),
            allow_paid: true,
            allow_rapid: false,
        }
    }

    fn available_bag_scrolls(&self) -> Vec<(u16, u16, u16)> {
        let Some(session) = self.items.as_ref() else {
            return Vec::new();
        };
        let Some(bag) = session.inventory.room_view(ROOM_BAG) else {
            return Vec::new();
        };
        let mut scrolls = Vec::new();
        for placed in bag.cells.into_iter().flatten() {
            let disabled = placed
                .item
                .details
                .as_ref()
                .is_some_and(|d| (d.fields[0x04] & 0x80) != 0);
            if disabled {
                continue;
            }
            let key = placed.item.key;
            let gdp = (u16::from(key.genre), u16::from(key.detail), key.particular);
            if !scrolls.contains(&gdp) {
                scrolls.push(gdp);
            }
        }
        scrolls
    }

    fn use_bag_scroll_by_gdp(&mut self, scroll_gdp: (u16, u16, u16)) -> Result<(), String> {
        if self.is_bag_sort_active() {
            return Err("cannot use travel scroll while bag sort is active".to_owned());
        }
        let Some(session) = self.items.as_ref() else {
            return Err("items are not configured".to_owned());
        };
        if session.pending_move.is_some() {
            return Err("cannot use travel scroll while an item move is pending".to_owned());
        }
        let Some(bag) = session.inventory.room_view(ROOM_BAG) else {
            return Err("bag room is unavailable".to_owned());
        };
        let coord = bag.cells.into_iter().flatten().find_map(|placed| {
            let disabled = placed
                .item
                .details
                .as_ref()
                .is_some_and(|d| (d.fields[0x04] & 0x80) != 0);
            if disabled || placed.location.x >= bag.width || placed.location.y >= bag.height {
                return None;
            }
            let key = placed.item.key;
            ((u16::from(key.genre), u16::from(key.detail), key.particular) == scroll_gdp)
                .then_some((placed.location.x, placed.location.y))
        });
        let Some((x, y)) = coord else {
            return Err(format!(
                "travel scroll ({};{};{}) not found in bag",
                scroll_gdp.0, scroll_gdp.1, scroll_gdp.2
            ));
        };
        let pkt = C2sUseItem::new(ROOM_BAG, x, y).map_err(|e| e.to_string())?;
        self.outbound_packets.push(ClientPacket::UseItem(pkt));
        Ok(())
    }

    fn start_cross_map_leg_walk(&mut self, target_mps: (i32, i32)) -> Result<(), String> {
        if self.sim.world.obstacle_grid.is_some() {
            self.request_automove_internal(target_mps, true)
                .map_err(|err| err.to_string())?;
            Ok(())
        } else if self.issue_move_command(target_mps, false) {
            Ok(())
        } else {
            Err("failed to issue move command for cross-map leg".to_owned())
        }
    }

    fn find_dialog_npc_near(
        &self,
        normalized_lower_name: &str,
        anchor_mps: (i32, i32),
    ) -> Option<(u32, (i32, i32))> {
        let local_key = self.sim.world.local_player?;
        let relation_ctx = RelationContext {
            viewer_peace: Some(false),
            target_peace: Some(false),
            team_shortcut: None,
        };
        self.sim
            .world
            .active_entities()
            .into_iter()
            .filter(|(key, entity)| {
                *key != local_key
                    && !matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse)
                    && !matches!(
                        entity.kind,
                        NpcKind::Player | NpcKind::Monster | NpcKind::MonsterLow
                    )
                    && jx2_quest::normalize_npc_name(&entity.name).to_lowercase()
                        == normalized_lower_name
                    && !matches!(
                        self.sim.world.evaluate_relation(
                            Some(local_key),
                            Some(*key),
                            &relation_ctx
                        ),
                        RelationOutcome::Raw(RelationRaw(0x8))
                    )
            })
            .min_by_key(|(_, entity)| {
                let p = entity.mps_pos();
                let dx = i64::from(p.x - anchor_mps.0);
                let dy = i64::from(p.y - anchor_mps.1);
                dx * dx + dy * dy
            })
            .map(|(_, entity)| {
                let p = entity.mps_pos();
                (entity.dw_id, (p.x, p.y))
            })
    }

    fn begin_active_cross_map_hop(&mut self) -> Result<(), String> {
        let current_map_id = u16::try_from(self.sim.world.subworld.subworld_id)
            .map_err(|_| "current map ID out of u16 range".to_owned())?;
        let hop = self
            .auto_move
            .active_cross_map_hop(current_map_id)
            .cloned()
            .ok_or_else(|| format!("no active cross-map hop for map {current_map_id}"))?;
        let local_entity = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .ok_or_else(|| "local player is not connected".to_owned())?;
        let local_pos = local_entity.mps_pos();
        let faction = local_entity.current_camp;

        self.cross_map_nav.pending_wayout_sel_chain = None;
        self.cross_map_nav.pending_wayout_npc = None;

        match hop.kind {
            WorldPathEdgeKind::Trap { src_cell, .. } => {
                let target_mps = world_path_cell_to_mps(src_cell);
                self.start_cross_map_leg_walk(target_mps)
            }
            WorldPathEdgeKind::Npc {
                ref npc_positions,
                ref source_script_file,
                ..
            }
            | WorldPathEdgeKind::FactionNpc {
                ref npc_positions,
                ref source_script_file,
                ..
            } => {
                let sel_chain = hop
                    .kind
                    .sel_chain_for_faction(faction)
                    .ok_or_else(|| format!("no WayOutNPC selection chain for faction {faction}"))?
                    .to_vec();
                let (npc_name, npc_cell) = npc_positions
                    .iter()
                    .min_by_key(|(_, cell)| {
                        let mps = world_path_cell_to_mps(*cell);
                        i64::from(mps.0 - local_pos.x).abs() + i64::from(mps.1 - local_pos.y).abs()
                    })
                    .cloned()
                    .ok_or_else(|| "WayOutNPC hop has no NPC positions".to_owned())?;
                let expected_dialog_param = (!source_script_file.trim().is_empty())
                    .then(|| jx2_vfs::hash_file_name(source_script_file.trim()));
                let npc_mps = world_path_cell_to_mps(npc_cell);
                let normalized_name = jx2_quest::normalize_npc_name(&npc_name).to_lowercase();

                if let Some((npc_dw_id, live_pos)) =
                    self.find_dialog_npc_near(&normalized_name, npc_mps)
                {
                    if is_within_npc_talk_range((local_pos.x, local_pos.y), live_pos) {
                        self.stop_same_map_leg_preserving_cross_map();
                        self.outbound_packets.push(ClientPacket::NpcCommandSync(
                            C2sNpcCommandSync::talk(npc_dw_id),
                        ));
                        self.npc_dialog.set_last_talk_npc_id(Some(npc_dw_id));
                        self.cross_map_nav.pending_wayout_sel_chain = Some(PendingWayOutSelChain {
                            expected_dialog_param,
                            sel_chain,
                            sub_idx: 0,
                            last_say_text: None,
                        });
                        return Ok(());
                    }
                    self.cross_map_nav.pending_wayout_npc = Some(PendingWayOutNpc {
                        npc_name,
                        npc_mps: live_pos,
                        expected_dialog_param,
                        sel_chain,
                    });
                    return self.start_cross_map_leg_walk(live_pos);
                }

                self.cross_map_nav.pending_wayout_npc = Some(PendingWayOutNpc {
                    npc_name,
                    npc_mps,
                    expected_dialog_param,
                    sel_chain,
                });
                self.start_cross_map_leg_walk(npc_mps)
            }
            WorldPathEdgeKind::Scroll { scroll_gdp } => {
                self.stop_same_map_leg_preserving_cross_map();
                self.use_bag_scroll_by_gdp(scroll_gdp)
            }
            WorldPathEdgeKind::Rapid {
                src_cell,
                sel_chain,
            } => {
                let target_mps = world_path_cell_to_mps(src_cell);
                self.cross_map_nav.pending_wayout_sel_chain = Some(PendingWayOutSelChain {
                    expected_dialog_param: None,
                    sel_chain,
                    sub_idx: 0,
                    last_say_text: None,
                });
                self.start_cross_map_leg_walk(target_mps)
            }
        }
    }

    pub(super) fn try_resume_cross_map_after_sync(&mut self) {
        let Some(resume) = self.cross_map_nav.pending_cross_map_resume.take() else {
            return;
        };
        let current_map_id = self.sim.world.subworld.subworld_id;
        match resume {
            PendingCrossMapResume::NextHop { map_id } => {
                if current_map_id != u32::from(map_id) || self.begin_active_cross_map_hop().is_err()
                {
                    self.cancel_automove();
                }
            }
            PendingCrossMapResume::FinalWalk { map_id, dest_mps } => {
                self.cross_map_nav.cross_map_owner_dw_id = None;
                if current_map_id != u32::from(map_id) {
                    self.cancel_automove();
                    return;
                }
                if self.start_cross_map_leg_walk(dest_mps).is_err() {
                    self.cancel_automove();
                }
            }
        }
    }

    /// Intercepts `S2C 0x28` (`msg_type == 1`, `Say`) for active `WayOutNPC` hops (`0x00506d70`).
    ///
    /// Returns `true` only when `dialog_param`, repeat-text guard (`0x00506dac`), and 1-based
    /// `SelIndexs[sub_idx]` (`sel - 1` at `0x00506dea`) all validate; otherwise cancels the
    /// active `CrossMapPlan` and returns `false` so `NpcDialogState`/`KUiMsgSel` opens normally.
    pub(super) fn try_intercept_wayout_say(
        &mut self,
        dialog_param: u32,
        question: &str,
        options: &[String],
    ) -> bool {
        if self.cross_map_nav.pending_wayout_sel_chain.is_none() {
            return false;
        }
        if self.auto_move.cross_map_plan().is_none() {
            self.cross_map_nav.pending_wayout_sel_chain = None;
            return false;
        }

        let say_text = format!("{question}|{}", options.join("|"));
        let validated_index = {
            let chain = self
                .cross_map_nav
                .pending_wayout_sel_chain
                .as_ref()
                .expect("checked above");
            let param_matches = chain
                .expected_dialog_param
                .is_none_or(|expected| expected == dialog_param);
            let is_repeat = chain.last_say_text.as_deref() == Some(say_text.as_str());
            let sel_0based = chain
                .sel_chain
                .get(chain.sub_idx)
                .copied()
                .filter(|&sel| sel > 0)
                .map(|sel| (sel - 1) as usize)
                .filter(|&idx| idx < options.len());
            if param_matches && !is_repeat {
                sel_0based
            } else {
                None
            }
        };

        let Some(select_index) = validated_index else {
            self.cancel_automove();
            return false;
        };

        if let Some(chain) = self.cross_map_nav.pending_wayout_sel_chain.as_mut() {
            chain.last_say_text = Some(say_text);
            chain.sub_idx += 1;
        }
        let pkt = ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig::say_select(
            select_index as u32,
            dialog_param,
        )));
        self.outbound_packets.push(pkt);
        true
    }

    fn check_pending_wayout_npc_arrival(&mut self) -> bool {
        let Some((npc_name, npc_mps)) = self
            .cross_map_nav
            .pending_wayout_npc
            .as_ref()
            .map(|p| (p.npc_name.clone(), p.npc_mps))
        else {
            return false;
        };
        let Some(local_key) = self.sim.world.local_player else {
            return false;
        };
        let Some(local_entity) = self.sim.world.get(local_key) else {
            self.cancel_automove();
            return false;
        };
        if matches!(local_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            self.cancel_automove();
            return false;
        }
        let local_pos = local_entity.mps_pos();
        let normalized_name = jx2_quest::normalize_npc_name(&npc_name).to_lowercase();
        let Some((npc_dw_id, live_pos)) = self.find_dialog_npc_near(&normalized_name, npc_mps)
        else {
            return false;
        };
        if !is_within_npc_talk_range((local_pos.x, local_pos.y), live_pos) {
            return false;
        }

        let pending = self
            .cross_map_nav
            .pending_wayout_npc
            .take()
            .expect("pending_wayout_npc checked above");
        self.stop_same_map_leg_preserving_cross_map();
        let _ = self.sim.world.send_command(local_key, NpcCommand::Stand);
        self.outbound_packets
            .push(ClientPacket::NpcCommandSync(C2sNpcCommandSync::talk(
                npc_dw_id,
            )));
        self.npc_dialog.set_last_talk_npc_id(Some(npc_dw_id));
        self.cross_map_nav.pending_wayout_sel_chain = Some(PendingWayOutSelChain {
            expected_dialog_param: pending.expected_dialog_param,
            sel_chain: pending.sel_chain,
            sub_idx: 0,
            last_say_text: None,
        });
        true
    }

    // See docs/evidence/world-entry-huds-and-status-bar-parity.md (§4.1 + Addendum, 0x0058fcde..0x0058fe8f).
    fn check_follow_player(&mut self) -> bool {
        let Some(target_dw_id) = self.follow_target_dw_id else {
            return false;
        };
        let Some(local_key) = self.sim.world.local_player else {
            self.follow_target_dw_id = None;
            return false;
        };
        let Some(local_entity) = self.sim.world.get(local_key) else {
            self.follow_target_dw_id = None;
            return false;
        };
        if matches!(local_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            self.follow_target_dw_id = None;
            return false;
        }
        let local_pos = local_entity.mps_pos();
        let Some(target_key) = self.sim.world.get_by_dw_id(target_dw_id) else {
            self.follow_target_dw_id = None;
            return false;
        };
        let Some(target_entity) = self.sim.world.get(target_key) else {
            self.follow_target_dw_id = None;
            return false;
        };
        if target_entity.kind != NpcKind::Player
            || matches!(target_entity.doing, NpcDoing::Death | NpcDoing::Corpse)
        {
            self.follow_target_dw_id = None;
            return false;
        }
        let target_pos = target_entity.mps_pos();
        let dx = i64::from(local_pos.x) - i64::from(target_pos.x);
        let dy = i64::from(local_pos.y) - i64::from(target_pos.y);
        let dist_sq = dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy));
        let threshold_sq = FOLLOW_PLAYER_DISTANCE_MPS * FOLLOW_PLAYER_DISTANCE_MPS;
        if dist_sq > threshold_sq {
            let _ = self.issue_move_command((target_pos.x, target_pos.y), false);
            return true;
        }
        false
    }

    fn drive_automove_tick(&mut self) {
        let Some(cur_mps) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map(|entity| {
                let pos = entity.mps_pos();
                (pos.x, pos.y)
            })
        else {
            if self.auto_move.is_active() {
                self.cancel_automove();
            } else {
                self.pending_waypoint_sync = None;
                self.automation.last_automove_pos = None;
                self.automation.automove_stuck_ticks = 0;
            }
            return;
        };

        if !self.auto_move.is_active() {
            self.pending_waypoint_sync = None;
            self.automation.last_automove_pos = None;
            self.automation.automove_stuck_ticks = 0;
            return;
        }

        if let Some(pending) = self.pending_waypoint_sync {
            if !self.cmd_emitter.is_debounced(self.sim.loop_rate) {
                self.pending_waypoint_sync = None;
                let _ = self.issue_move_command(pending, false);
            }
        }

        if self.automation.last_automove_pos == Some(cur_mps) {
            self.automation.automove_stuck_ticks =
                self.automation.automove_stuck_ticks.saturating_add(1);
        } else {
            self.automation.automove_stuck_ticks = 0;
            self.automation.last_automove_pos = Some(cur_mps);
        }

        let _ = self.dispatch_automove_step(cur_mps, self.automation.automove_stuck_ticks);
    }
}

#[inline]
fn world_path_cell_to_mps(cell: (i32, i32)) -> (i32, i32) {
    // Legacy `WorldPathFinder` (`z_unpacked.exe 0x005fc813 / 0x005fc839`): `cell << 5`.
    (cell.0.saturating_mul(32), cell.1.saturating_mul(32))
}

struct ActionPointExplicitTarget {
    map_id: u16,
    mps: Option<(i32, i32)>,
}

fn parse_action_point_target(action: &str) -> (&str, Option<ActionPointExplicitTarget>) {
    let mut parts = action.split(',').map(str::trim);
    let kind = parts.next().unwrap_or("");
    let Some(map_id) = parts
        .next()
        .and_then(|tok| tok.parse::<u16>().ok())
        .filter(|&id| id > 0)
    else {
        return (kind, None);
    };
    let mps = match (
        parts.next().and_then(|tok| tok.parse::<i32>().ok()),
        parts.next().and_then(|tok| tok.parse::<i32>().ok()),
    ) {
        (Some(x), Some(y)) => Some((x, y)),
        _ => None,
    };
    (kind, Some(ActionPointExplicitTarget { map_id, mps }))
}
