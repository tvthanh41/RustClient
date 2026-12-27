//! Discrete world simulation facade connecting protocol decode, sync, 18 TPS stepping,
//! and CPU visual bridge preparation/collection without owning a clock or frame timer.
//!
//! Public library API consumed by `jx2_app::GameSession` (`TASK-11-07-03`).

use std::sync::Arc;

use jx2_combat::SkillLevelData;
use jx2_nav::VisualPositionReconciler;
use jx2_protocol::npc::initial_doing_from_state_byte;
use jx2_protocol::{C2sNpcRequest, C2sObjStateRequest, ProtocolDispatcher, ServerPacket};
use jx2_render::{IsometricCamera, NpcResRegistry};
use jx2_vfs::VirtualFileSystem;

use crate::error::WorldError;
use crate::fsm::NpcDoing;
use crate::nameplate::OverheadDisplayOptions;
use crate::overhead_color::NameColorPalette;
use crate::render_bridge::{duration_identity, stature_identity, RenderFrame, WorldRenderBridge};
use crate::sync::{
    doing_from_command_id, resolve_npc_normal_initial_total_frames, WorldSyncHandler,
};
use crate::world::WorldState;

/// Pure discrete simulation facade owning world state, sync, protocol decode, visual bridge,
/// and overhead configuration. Owns no wall clock, timer, or catch-up cap.
pub struct WorldSimulation {
    pub world: WorldState,
    pub sync: WorldSyncHandler,
    pub dispatcher: ProtocolDispatcher,
    pub render_bridge: WorldRenderBridge,
    pub palette: NameColorPalette,
    pub overhead_options: OverheadDisplayOptions,
    pub loop_rate: u64,
    vfs: Option<Arc<VirtualFileSystem>>,
}

fn packet_identity_target_dw_id(packet: &ServerPacket) -> Option<u32> {
    match packet {
        ServerPacket::PlayerNormalSync(p) => Some(p.player_id),
        ServerPacket::NpcNormalSync(p) => Some(p.id),
        ServerPacket::NpcMedSync(p) => Some(p.id),
        ServerPacket::NpcSyncWithoutPos(p) => Some(p.id),
        ServerPacket::NpcSecondarySync(p) => Some(p.id),
        ServerPacket::NpcTagValueSync(p) => Some(p.npc_id),
        _ => None,
    }
}

impl WorldSimulation {
    /// Loads `WorldState::from_vfs(&vfs)?`, `WorldRenderBridge::new(Arc::clone(&vfs))?`,
    /// and `NameColorPalette::from_vfs(&vfs)?` (failing loudly with `WorldError`, never
    /// silently falling back to `NameColorPalette::default()`).
    pub fn new(vfs: Arc<VirtualFileSystem>) -> Result<Self, WorldError> {
        let render_bridge = WorldRenderBridge::new(Arc::clone(&vfs))?;
        Self::with_render_bridge(vfs, render_bridge)
    }

    /// Creates a `WorldSimulation` using a pre-loaded shared `Arc<NpcResRegistry>`.
    /// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §5.1.
    pub fn with_shared_registry(
        vfs: Arc<VirtualFileSystem>,
        registry: Arc<NpcResRegistry>,
    ) -> Result<Self, WorldError> {
        let render_bridge = WorldRenderBridge::with_shared_registry(Arc::clone(&vfs), registry);
        Self::with_render_bridge(vfs, render_bridge)
    }

    /// Returns the shared `Arc<NpcResRegistry>` held by this simulation's render bridge.
    #[must_use]
    pub fn shared_npc_res(&self) -> Arc<NpcResRegistry> {
        self.render_bridge.shared_registry()
    }

    fn with_render_bridge(
        vfs: Arc<VirtualFileSystem>,
        render_bridge: WorldRenderBridge,
    ) -> Result<Self, WorldError> {
        let mut world = WorldState::from_vfs(&vfs)?;
        world.set_vfs(Arc::clone(&vfs));
        let palette = NameColorPalette::from_vfs(&vfs)?;
        Ok(Self {
            world,
            sync: WorldSyncHandler::new(),
            dispatcher: ProtocolDispatcher::new(),
            render_bridge,
            palette,
            overhead_options: OverheadDisplayOptions::default(),
            loop_rate: 0,
            vfs: Some(vfs),
        })
    }

    /// Resolves per-level combat parameters for `skill_id` at `level` using the simulation's VFS.
    pub fn resolve_skill_level(
        &self,
        skill_id: u16,
        level: u8,
    ) -> Option<Result<SkillLevelData, WorldError>> {
        let vfs = self.vfs.as_ref()?;
        Some(self.world.resolve_skill_level(vfs, skill_id, level))
    }

    /// Resolves `skill_cast_interval` ticks from Lua level data, falling back to `skills.txt` defaults.
    #[must_use]
    pub fn resolve_skill_cast_interval(&self, skill_id: u16, skill_level: u8) -> i32 {
        let fallback = self
            .world
            .skills
            .combat_row(skill_id)
            .and_then(|row| {
                row.default_attribs
                    .iter()
                    .rev()
                    .find(|(k, _)| k == "skill_cast_interval")
                    .map(|(_, v)| *v)
            })
            .unwrap_or(0);
        match self.resolve_skill_level(skill_id, skill_level) {
            Some(Ok(data)) => data.attr_value("skill_cast_interval").unwrap_or(fallback),
            _ => fallback,
        }
    }

    /// Decodes one complete S2C frame via `ProtocolDispatcher::decode_s2c`, applies it via
    /// `WorldSyncHandler::handle_packet`, and calls `WorldRenderBridge::prepare_entity_durations`
    /// whenever an entity is newly spawned or its duration-relevant visual identity changes.
    ///
    /// Returns `false` for malformed frames (`Err`, incrementing `dispatcher.stats().error_count`)
    /// or unknown/unparsed frames (`ServerPacket::RawUnknown`, incrementing
    /// `dispatcher.stats().unknown_s2c_opcodes`), without mutating `WorldState`.
    pub fn feed_network_frame(&mut self, frame: &[u8]) -> bool {
        let Ok(packet) = self.dispatcher.decode_s2c(frame) else {
            return false;
        };
        self.apply_decoded_server_packet(&packet)
    }

    /// Applies an already-decoded world packet through the normal sync and visual timing path.
    pub fn apply_decoded_server_packet(&mut self, packet: &ServerPacket) -> bool {
        if matches!(packet, ServerPacket::RawUnknown { .. }) {
            return false;
        }
        let target_dw_id = packet_identity_target_dw_id(packet);
        let before = target_dw_id
            .and_then(|id| self.world.get_by_dw_id(id))
            .and_then(|key| {
                self.world.get(key).map(|e| {
                    (
                        key,
                        duration_identity(e, &self.world.templates),
                        stature_identity(e, &self.world.templates),
                        e.duration_fallbacks,
                    )
                })
            });

        let before_cast_seq = if matches!(packet, ServerPacket::NpcCommandSync(_)) {
            self.world
                .local_player
                .and_then(|k| self.world.get(k))
                .map(|e| e.cast_seq_counter)
        } else {
            None
        };

        self.sync
            .handle_packet(&mut self.world, packet, self.loop_rate);

        if let ServerPacket::NpcCommandSync(p) = packet {
            if let Some(decoded) = p.decode_attack().filter(|d| d.skill_id != 0) {
                if let Some(local_key) = self.world.local_player {
                    let applied_local_cast = self.world.get(local_key).is_some_and(|e| {
                        e.dw_id == p.npc_id
                            && Some(e.cast_seq_counter) != before_cast_seq
                            && e.active_cast
                                .is_some_and(|c| !c.released && c.skill_id == decoded.skill_id)
                    });
                    if applied_local_cast {
                        if let Some(Ok(data)) =
                            self.resolve_skill_level(decoded.skill_id, decoded.skill_level)
                        {
                            if let Some(interval) = data.attr_value("skill_cast_interval") {
                                if let Some(cast) = self
                                    .world
                                    .get_mut(local_key)
                                    .and_then(|e| e.active_cast.as_mut())
                                {
                                    cast.cooldown_delay_ticks = interval;
                                }
                            }
                        }
                    }
                }
            }
        }

        if let Some(after_key) = target_dw_id.and_then(|id| self.world.get_by_dw_id(id)) {
            let after_ids = self.world.get(after_key).map(|e| {
                (
                    duration_identity(e, &self.world.templates),
                    stature_identity(e, &self.world.templates),
                )
            });
            let stature_changed = match (&before, &after_ids) {
                (Some((bk, _, bsid, _)), Some((_, asid))) => *bk != after_key || bsid != asid,
                (None, Some(_)) => true,
                _ => false,
            };
            if stature_changed {
                let _ = self
                    .render_bridge
                    .sync_entity_stature(&mut self.world, after_key);
            }
            let changed = match (&before, &after_ids) {
                (Some((bk, bid, _, _)), Some((aid, _))) => *bk != after_key || bid != aid,
                (None, Some(_)) => true,
                _ => false,
            };
            if changed {
                let _ = self
                    .render_bridge
                    .prepare_entity_durations(&mut self.world, after_key);
                if let ServerPacket::NpcNormalSync(p) = packet {
                    if let Some(command_id) = initial_doing_from_state_byte(p.state_byte) {
                        let fallbacks_before = before
                            .as_ref()
                            .filter(|(bk, _, _, _)| *bk == after_key)
                            .map_or(0, |(_, _, _, fb)| *fb);
                        if command_id == 5 && p.command_params[0] == -1 {
                            if self.world.local_player == Some(after_key) {
                                if let Some(entity) = self.world.get_mut(after_key) {
                                    entity.duration_fallbacks = fallbacks_before;
                                    entity.total_frames = entity
                                        .resolve_command_duration(NpcDoing::Attack, None)
                                        .frames
                                        .max(1);
                                }
                            }
                        } else if let Some(doing) = doing_from_command_id(command_id) {
                            if let Some((entity, templates)) =
                                self.world.entity_and_templates_mut(after_key)
                            {
                                entity.duration_fallbacks = fallbacks_before;
                                entity.total_frames = resolve_npc_normal_initial_total_frames(
                                    entity,
                                    templates,
                                    command_id,
                                    doing,
                                    p.command_params[1],
                                );
                            }
                        }
                    }
                }
            }
        }
        true
    }

    /// Executes exactly `count` fixed 18 TPS simulation steps (`0` is a no-op; no internal cap).
    pub fn step_ticks(&mut self, count: u32) {
        for _ in 0..count {
            self.loop_rate = self.loop_rate.saturating_add(1);
            self.world.step_single_tick(self.loop_rate);
        }
    }

    /// Returns and clears pending outbound `C2S` recovery requests (single source of truth in `sync`).
    pub fn drain_outbound(&mut self) -> Vec<C2sNpcRequest> {
        self.sync.drain_outbound_requests()
    }

    /// Returns and clears pending `C2S 0x26/0x08` unknown ground-object state requests.
    pub fn drain_obj_state_requests(&mut self) -> Vec<C2sObjStateRequest> {
        self.sync.drain_obj_state_requests()
    }

    /// Returns the resolved diffuse TGA VFS path for a `hash_gbk_path` key, if known.
    #[must_use]
    pub fn resolved_texture_path(&self, hash: u32) -> Option<&str> {
        self.render_bridge.resolved_texture_path(hash)
    }

    /// Returns the resolved diffuse TGA VFS path and optional separate opacity mask path.
    #[must_use]
    pub fn resolved_texture_source(&self, hash: u32) -> Option<(&str, Option<&str>)> {
        self.render_bridge.resolved_texture_source(hash)
    }

    /// Advances visual playback once by `frame_dt_ms`, then collects a non-advancing `RenderFrame`.
    /// Does not step simulation or increment `loop_rate`.
    pub fn render_snapshot(&mut self, camera: &IsometricCamera, frame_dt_ms: f32) -> RenderFrame {
        let mut frame = RenderFrame::default();
        self.render_snapshot_into_inner(camera, frame_dt_ms, None, &mut frame);
        frame
    }

    /// Advances visual playback once by `frame_dt_ms`, then collects a non-advancing `RenderFrame`
    /// with per-entity visual reconciliation offsets applied. Does not step simulation or increment `loop_rate`.
    pub fn render_snapshot_with_offsets(
        &mut self,
        camera: &IsometricCamera,
        frame_dt_ms: f32,
        reconciler: &VisualPositionReconciler,
    ) -> RenderFrame {
        let mut frame = RenderFrame::default();
        self.render_snapshot_with_offsets_into(camera, frame_dt_ms, reconciler, &mut frame);
        frame
    }

    /// Advances visual playback once by `frame_dt_ms`, then collects a non-advancing `RenderFrame`
    /// into `out` with per-entity visual reconciliation offsets applied, reusing `out`'s buffers.
    /// Does not step simulation or increment `loop_rate`.
    pub fn render_snapshot_with_offsets_into(
        &mut self,
        camera: &IsometricCamera,
        frame_dt_ms: f32,
        reconciler: &VisualPositionReconciler,
        out: &mut RenderFrame,
    ) {
        self.render_snapshot_into_inner(camera, frame_dt_ms, Some(reconciler), out);
    }

    fn render_snapshot_into_inner(
        &mut self,
        camera: &IsometricCamera,
        frame_dt_ms: f32,
        reconciler: Option<&VisualPositionReconciler>,
        out: &mut RenderFrame,
    ) {
        self.render_bridge.refresh_active_entity_keys(&self.world);
        self.render_bridge
            .reconcile_active_entities_slice(&self.world, Some(camera), reconciler);
        self.render_bridge.advance_visuals_reconciled(frame_dt_ms);
        self.render_bridge.collect_scene_reconciled_into(
            &self.world,
            camera,
            &self.palette,
            &self.overhead_options,
            reconciler,
            out,
        );
        self.world.clear_ready_audio_events();
    }
}
