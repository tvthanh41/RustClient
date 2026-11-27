//! Composition root connecting [`GameLoop`] to [`WorldSimulation`].
//!
//! Public API for `FEAT-12`/`FEAT-13` and the future `jx2-app` `main` loop
//! (`docs/ENGINEERING_QUALITY_GATE.md` §6): owns the sole timing accumulator (`GameLoop`),
//! executes fixed 18 TPS simulation steps, and produces one CPU [`RenderFrame`] per frame.
//! GPU upload and sub-tick interpolation remain outside `FEAT-11`.

use std::time::{Duration, Instant};

use jx2_nav::{
    has_direct_los, AStarPathfinder, AutoMoveAction, AutoMoveController, MoveBlockReason,
    MoveEmitRequest, MovementCommandEmitter, NavError, VisualPositionReconciler,
};
use jx2_protocol::ClientPacket;
use jx2_render::coords::{IsometricCamera, ScreenCoord};
use jx2_world::{NpcCommand, NpcDoing, RenderFrame, WorldEntity, WorldSimulation};

use crate::game_loop::{GameLoop, StepInfo};

/// Upper bound on visual frame delta passed to `WorldSimulation::render_snapshot` (ms).
///
/// Leaves normal frame deltas (`<= 250 ms`) untouched while preventing multi-second stalls
/// from advancing visual playback across seconds in a single frame.
pub const MAX_VISUAL_FRAME_DELTA_MS: f32 = 250.0;

/// Public client composition root pairing [`GameLoop`] with [`WorldSimulation`].
pub struct GameSession {
    pub game_loop: GameLoop,
    pub sim: WorldSimulation,
    pub auto_move: AutoMoveController,
    pub astar: AStarPathfinder,
    pub cmd_emitter: MovementCommandEmitter,
    pub reconciler: VisualPositionReconciler,
    outbound_packets: Vec<ClientPacket>,
    pending_waypoint_sync: Option<(i32, i32)>,
    last_automove_pos: Option<(i32, i32)>,
    automove_stuck_ticks: u32,
}

impl GameSession {
    /// Creates a session using the default 60 FPS / 18 TPS [`GameLoop`].
    pub fn new(sim: WorldSimulation) -> Self {
        Self::with_game_loop(GameLoop::default(), sim)
    }

    /// Creates a session with an explicitly configured [`GameLoop`].
    pub fn with_game_loop(game_loop: GameLoop, sim: WorldSimulation) -> Self {
        Self {
            game_loop,
            sim,
            auto_move: AutoMoveController::new(),
            astar: AStarPathfinder::new(),
            cmd_emitter: MovementCommandEmitter::new(),
            reconciler: VisualPositionReconciler::new(),
            outbound_packets: Vec::new(),
            pending_waypoint_sync: None,
            last_automove_pos: None,
            automove_stuck_ticks: 0,
        }
    }

    /// Toggles the local player's walk/run movement mode and updates active `Walk`/`Run` doing.
    ///
    /// Returns `Some(new_run_mode)`, or `None` when no local player is bound.
    pub fn toggle_run_mode(&mut self) -> Option<bool> {
        let key = self.sim.world.local_player?;
        let player = self.sim.world.get_mut(key)?;
        player.run_mode = !player.run_mode;
        Self::sync_doing_with_run_mode(player);
        Some(player.run_mode)
    }

    /// Sets the local player's walk/run movement mode and updates active `Walk`/`Run` doing.
    ///
    /// Returns `false` when no local player is bound.
    pub fn set_run_mode(&mut self, running: bool) -> bool {
        let Some(key) = self.sim.world.local_player else {
            return false;
        };
        let Some(player) = self.sim.world.get_mut(key) else {
            return false;
        };
        player.run_mode = running;
        Self::sync_doing_with_run_mode(player);
        true
    }

    /// Cancels active same-map auto-movement and clears pending waypoint/stuck tracking state.
    pub fn cancel_automove(&mut self) {
        self.auto_move.cancel();
        self.pending_waypoint_sync = None;
        self.last_automove_pos = None;
        self.automove_stuck_ticks = 0;
    }

    /// Resets both auto-movement state, [`MovementCommandEmitter`] debounce/target history,
    /// and tracked [`VisualPositionReconciler`] offsets.
    pub fn reset_movement_state(&mut self) {
        self.cancel_automove();
        self.cmd_emitter.reset();
        self.reconciler.clear_all();
    }

    /// Decodes and applies one S2C frame via `WorldSimulation::feed_network_frame` and
    /// immediately applies any queued visual position reconciliation events.
    pub fn feed_network_frame(&mut self, frame: &[u8]) -> bool {
        let applied = self.sim.feed_network_frame(frame);
        self.sync_reconciler_events();
        applied
    }

    /// Drains queued `ReconcileEvent`s from `WorldSyncHandler` into `self.reconciler`.
    pub fn sync_reconciler_events(&mut self) {
        self.reconciler
            .apply_events(self.sim.sync.take_reconcile_events());
    }

    /// Returns the entity's visually smoothed `(x, y)` MPS coordinates without mutating
    /// authoritative `WorldEntity.spatial`, or `None` if `dw_id` is not present.
    #[must_use]
    pub fn visual_entity_mps(&self, dw_id: u32) -> Option<(f32, f32)> {
        let key = self.sim.world.get_by_dw_id(dw_id)?;
        let pos = self.sim.world.get(key)?.mps_pos();
        Some(self.reconciler.visual_mps(dw_id, (pos.x, pos.y)))
    }

    /// Drains outbound [`WorldSimulation`] NPC requests and queued movement [`ClientPacket`]s.
    pub fn drain_outbound_packets(&mut self) -> Vec<ClientPacket> {
        let mut out: Vec<ClientPacket> = self
            .sim
            .drain_outbound()
            .into_iter()
            .map(ClientPacket::NpcRequest)
            .collect();
        out.append(&mut self.outbound_packets);
        out
    }

    /// Handles a screen-space click-to-move request against the local player.
    ///
    /// Checks blocking gates before cancelling active [`AutoMoveController`], switches between
    /// direct movement and A* auto-movement via [`has_direct_los`], applies local prediction, and
    /// queues `C2S 0x24` (`NpcImmedCommandSync`) when permitted.
    pub fn request_click_move(&mut self, camera: &IsometricCamera, screen: ScreenCoord) -> bool {
        let Some((spatial, cur_mps, map_z, doing, immobilize_root, attr_c2)) =
            self.local_player_move_snapshot()
        else {
            return false;
        };

        let world = camera.screen_to_world(screen, map_z);
        let dest_mps = (world.x, world.y);

        // Blocking gates (VA 0x0049d35b..0x0049d4a6) must precede auto-move cancellation (0x0049d678).
        if doing.blocks_client_move() || immobilize_root || (attr_c2 & 1) != 0 {
            return false;
        }

        if self.auto_move.is_active() {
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
                self.last_automove_pos = Some((cur_mps.x, cur_mps.y));
                self.automove_stuck_ticks = 0;
                return self.dispatch_automove_step((cur_mps.x, cur_mps.y), 0);
            }
        }

        self.issue_move_command(dest_mps, false)
    }

    /// Plans and starts same-map A* auto-movement to `dest_mps` for the local player.
    pub fn request_automove(&mut self, dest_mps: (i32, i32)) -> Result<bool, NavError> {
        let Some((_, cur_mps, _, doing, immobilize_root, attr_c2)) =
            self.local_player_move_snapshot()
        else {
            return Ok(false);
        };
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

        self.pending_waypoint_sync = None;
        self.last_automove_pos = Some((cur_mps.x, cur_mps.y));
        self.automove_stuck_ticks = 0;
        Ok(self.dispatch_automove_step((cur_mps.x, cur_mps.y), 0))
    }

    /// Advances the wall-clock [`GameLoop`], runs pending 18 TPS simulation ticks, and returns
    /// one single-advance [`RenderFrame`].
    pub fn update(&mut self, camera: &IsometricCamera) -> RenderFrame {
        let step = self.game_loop.update();
        self.step_and_render(step, camera)
    }

    /// Deterministic headless/test variant using [`GameLoop::update_simulated`].
    pub fn update_simulated(
        &mut self,
        delta: Duration,
        now: Instant,
        camera: &IsometricCamera,
    ) -> RenderFrame {
        let step = self.game_loop.update_simulated(delta, now);
        self.step_and_render(step, camera)
    }

    fn step_and_render(&mut self, step: StepInfo, camera: &IsometricCamera) -> RenderFrame {
        self.sync_reconciler_events();
        for _ in 0..step.ticks {
            self.sim.step_ticks(1);
            self.drive_automove_tick();
        }
        let frame_dt_ms = (step.frame_delta.as_secs_f32() * 1000.0).min(MAX_VISUAL_FRAME_DELTA_MS);
        self.reconciler.advance(frame_dt_ms);
        self.sim
            .render_snapshot_with_offsets(camera, frame_dt_ms, &self.reconciler)
    }

    fn sync_doing_with_run_mode(player: &mut WorldEntity) {
        if matches!(player.doing, NpcDoing::Walk | NpcDoing::Run) {
            player.doing = if player.run_mode {
                NpcDoing::Run
            } else {
                NpcDoing::Walk
            };
        }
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

    fn issue_move_command(&mut self, target_mps: (i32, i32), defer_on_debounce: bool) -> bool {
        let Some(key) = self.sim.world.local_player else {
            return false;
        };
        let Some(entity) = self.sim.world.get(key) else {
            return false;
        };
        let run_mode = entity.run_mode;
        let req = MoveEmitRequest {
            npc_id: entity.dw_id,
            target_mps,
            running: run_mode,
            loop_rate: self.sim.loop_rate,
            doing_blocked: entity.doing.blocks_client_move(),
            immobilized: entity.immobilize_root || (entity.attr_c2 & 1) != 0,
            is_moving: matches!(entity.doing, NpcDoing::Walk | NpcDoing::Run),
        };

        match self.cmd_emitter.try_emit_move_to(req) {
            Ok(pkt) => {
                self.outbound_packets
                    .push(ClientPacket::NpcImmedCommandSync(pkt));
                self.pending_waypoint_sync = None;
                self.apply_local_move(key, run_mode, target_mps);
                true
            }
            Err(MoveBlockReason::Debounced) if defer_on_debounce => {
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
            AutoMoveAction::Arrived | AutoMoveAction::Cancelled => {
                self.pending_waypoint_sync = None;
                self.last_automove_pos = None;
                self.automove_stuck_ticks = 0;
                false
            }
            AutoMoveAction::Idle | AutoMoveAction::Continue => false,
        }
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
                self.last_automove_pos = None;
                self.automove_stuck_ticks = 0;
            }
            return;
        };

        if !self.auto_move.is_active() {
            self.pending_waypoint_sync = None;
            self.last_automove_pos = None;
            self.automove_stuck_ticks = 0;
            return;
        }

        if let Some(pending) = self.pending_waypoint_sync {
            if !self.cmd_emitter.is_debounced(self.sim.loop_rate) {
                self.pending_waypoint_sync = None;
                let _ = self.issue_move_command(pending, false);
            }
        }

        if self.last_automove_pos == Some(cur_mps) {
            self.automove_stuck_ticks = self.automove_stuck_ticks.saturating_add(1);
        } else {
            self.automove_stuck_ticks = 0;
            self.last_automove_pos = Some(cur_mps);
        }

        let _ = self.dispatch_automove_step(cur_mps, self.automove_stuck_ticks);
    }
}
