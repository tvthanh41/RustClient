//! Discrete world simulation facade connecting protocol decode, sync, 18 TPS stepping,
//! and CPU visual bridge preparation/collection without owning a clock or frame timer.
//!
//! Public library API consumed by `jx2_app::GameSession` (`TASK-11-07-03`).

use std::sync::Arc;

use jx2_combat::SkillLevelData;
use jx2_nav::VisualPositionReconciler;
use jx2_protocol::npc::initial_doing_from_state_byte;
use jx2_protocol::{C2sNpcRequest, ProtocolDispatcher, ServerPacket};
use jx2_render::{CharacterBodyType, IsometricCamera};
use jx2_vfs::VirtualFileSystem;

use crate::entity::{NpcKind, WorldEntity};
use crate::error::WorldError;
use crate::nameplate::OverheadDisplayOptions;
use crate::overhead_color::NameColorPalette;
use crate::player_visual::select_player_body;
use crate::render_bridge::{RenderFrame, WorldRenderBridge};
use crate::sync::{
    doing_from_command_id, resolve_npc_normal_initial_total_frames, WorldSyncHandler,
};
use crate::template::NpcTemplateTable;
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

#[derive(Debug, Clone, PartialEq, Eq)]
enum DurationIdentity {
    Player {
        body_type: CharacterBodyType,
        mounted: bool,
        weapon: i16,
    },
    NormalNpc {
        display_type: String,
    },
}

fn duration_identity(entity: &WorldEntity, templates: &NpcTemplateTable) -> DurationIdentity {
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

fn packet_identity_target_dw_id(packet: &ServerPacket) -> Option<u32> {
    match packet {
        ServerPacket::PlayerNormalSync(p) => Some(p.player_id),
        ServerPacket::NpcNormalSync(p) => Some(p.id),
        ServerPacket::NpcMedSync(p) => Some(p.id),
        ServerPacket::NpcSyncWithoutPos(p) => Some(p.id),
        ServerPacket::NpcTagValueSync(p) => Some(p.npc_id),
        _ => None,
    }
}

impl WorldSimulation {
    /// Loads `WorldState::from_vfs(&vfs)?`, `WorldRenderBridge::new(Arc::clone(&vfs))?`,
    /// and `NameColorPalette::from_vfs(&vfs)?` (failing loudly with `WorldError`, never
    /// silently falling back to `NameColorPalette::default()`).
    pub fn new(vfs: Arc<VirtualFileSystem>) -> Result<Self, WorldError> {
        let world = WorldState::from_vfs(&vfs)?;
        let render_bridge = WorldRenderBridge::new(Arc::clone(&vfs))?;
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
                        e.duration_fallbacks,
                    )
                })
            });

        self.sync
            .handle_packet(&mut self.world, packet, self.loop_rate);

        if let Some(after_key) = target_dw_id.and_then(|id| self.world.get_by_dw_id(id)) {
            let after_id = self
                .world
                .get(after_key)
                .map(|e| duration_identity(e, &self.world.templates));
            let changed = match (&before, &after_id) {
                (Some((bk, bid, _)), Some(aid)) => *bk != after_key || bid != aid,
                (None, Some(_)) => true,
                _ => false,
            };
            if changed {
                let _ = self
                    .render_bridge
                    .prepare_entity_durations(&mut self.world, after_key);
                if let ServerPacket::NpcNormalSync(p) = packet {
                    if let Some(command_id) = initial_doing_from_state_byte(p.state_byte) {
                        if let Some(doing) = doing_from_command_id(command_id) {
                            let fallbacks_before = before
                                .as_ref()
                                .filter(|(bk, _, _)| *bk == after_key)
                                .map_or(0, |(_, _, fb)| *fb);
                            if let Some(entity) = self.world.get_mut(after_key) {
                                entity.duration_fallbacks = fallbacks_before;
                                entity.total_frames = resolve_npc_normal_initial_total_frames(
                                    entity,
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
        self.render_bridge.advance_visuals(&self.world, frame_dt_ms);
        self.render_bridge
            .collect_scene(&self.world, camera, &self.palette, &self.overhead_options)
    }

    /// Advances visual playback once by `frame_dt_ms`, then collects a non-advancing `RenderFrame`
    /// with per-entity visual reconciliation offsets applied. Does not step simulation or increment `loop_rate`.
    pub fn render_snapshot_with_offsets(
        &mut self,
        camera: &IsometricCamera,
        frame_dt_ms: f32,
        reconciler: &VisualPositionReconciler,
    ) -> RenderFrame {
        self.render_bridge.advance_visuals(&self.world, frame_dt_ms);
        self.render_bridge.collect_scene_with_offsets(
            &self.world,
            camera,
            &self.palette,
            &self.overhead_options,
            reconciler,
        )
    }
}
