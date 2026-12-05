//! CPU overhead projection, health bar, and text-stack descriptors (`0x004f7680..0x004faf47`).
//!
//! Public library API consumed by `TASK-11-06-08` (`render_bridge.rs`). Does not duplicate
//! visibility or color state; delegates to `WorldState::evaluate_visibility` and `overhead_color`.

use jx2_render::coords::{IsometricCamera, ScreenCoord, WorldMpsCoord};

use crate::entity::{EntityKey, NpcKind, NpcQuestMarker};
use crate::fsm::NpcDoing;
use crate::overhead_color::{
    resolve_hp_bar_colors, HpBarColors, NameColorPalette, STALL_TEXT_COLOR_ARGB,
};
use crate::visibility::{EntityVisibility, VisibilityOutcome};
use crate::world::WorldState;

/// Default overhead font size in pixels (`0x004fa380`, `0x004f9963`: `0xc`).
pub const OVERHEAD_FONT_SIZE_PX: u16 = 12;
/// Standard HP bar geometry (`0x004f9699..0x004f96ad`: `50x3`, Z advance `15`).
pub const HP_BAR_NORMAL_WIDTH: u32 = 50;
pub const HP_BAR_NORMAL_HEIGHT: u32 = 3;
pub const HP_BAR_NORMAL_Z_ADVANCE: i32 = 15;
/// Boss/elite (`entity_flags & 0x4000`) HP bar geometry (`0x004f96bf..0x004f96d3`: `60x7`, Z advance `20`).
pub const HP_BAR_BOSS_WIDTH: u32 = 60;
pub const HP_BAR_BOSS_HEIGHT: u32 = 7;
pub const HP_BAR_BOSS_Z_ADVANCE: i32 = 20;
/// Z spacing constants (`0x004f7b56..0x004f7b67`, `0x004fa46c`, `0x004faa80`, `0x004faedf`, `0x004faf3d`, `0x004f9910`, `0x004f9ca5`, `0x004f9d09`).
pub const POST_HP_DRAWN_Z_GAP: i32 = 5;
pub const POST_HP_SKIPPED_Z_GAP: i32 = 15;
pub const OVERHEAD_LINE_Z_STEP: i32 = 20;
pub const NAMEPLATE_TAIL_Z_ADVANCE: i32 = 15;
pub const STALL_BANNER_Z_GAP: i32 = 5;
pub const STALL_TEXT_Z_GAP: i32 = 8;
pub const STALL_TAIL_Z_ADVANCE: i32 = 15;
pub const QUEST_MARKER_Z_GAP: i32 = 12;

/// Client display toggles mirroring `0x004f7680` option-bit checks (`0x004947f0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverheadDisplayOptions {
    /// Option bit `0x2`: draw player HP bars.
    pub show_player_life: bool,
    /// Option bit `0x4`: draw player names.
    pub show_player_name: bool,
    /// Option bit `0x8`: draw all eligible HP bars.
    pub show_all_life: bool,
    /// Option bit `0x10`: draw all eligible names.
    pub show_all_name: bool,
    /// Currently hovered/selected target (`0x004f77fc..0x004f782f`).
    pub selected_target: Option<EntityKey>,
    /// Explicit presentation toggle: append `({life}%)` on alive non-boss names (boss `0x4000`
    /// always appends `"  {life}%"` per `0x00875790`).
    pub show_non_boss_life_percent: bool,
}

impl Default for OverheadDisplayOptions {
    fn default() -> Self {
        Self {
            show_player_life: true,
            show_player_name: true,
            show_all_life: true,
            show_all_name: true,
            selected_target: None,
            show_non_boss_life_percent: false,
        }
    }
}

/// Semantic slot of one overhead text line (emitted strictly bottom-to-top).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverheadTextKind {
    PrimaryName,
    Kind13Master,
    Tong,
    CustomTitle,
    StallBanner,
}

/// CPU descriptor for one projected overhead text line.
#[derive(Debug, Clone, PartialEq)]
pub struct OverheadTextLine {
    pub kind: OverheadTextKind,
    pub text: String,
    pub color_argb: u32,
    pub font_size: u16,
    pub z_offset: i32,
    pub screen: ScreenCoord,
}

/// CPU descriptor for an overhead health bar (`0x004f9650`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HealthBarDescriptor {
    pub screen: ScreenCoord,
    pub z_offset: i32,
    pub width: u32,
    pub height: u32,
    pub life_percent: u8,
    pub fill_width: u32,
    pub colors: HpBarColors,
}

/// CPU descriptor for an overhead NPC quest marker (`!` SFX 906 / `?` SFX 907) above the nameplate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuestMarkerDescriptor {
    pub marker: NpcQuestMarker,
    pub sfx_id: u16,
    pub sfx_path: &'static str,
    pub z_offset: i32,
    pub screen: ScreenCoord,
}

/// Complete CPU overhead descriptor for one entity.
#[derive(Debug, Clone, PartialEq)]
pub struct OverheadOverlayDescriptor {
    pub entity_id: u32,
    pub base_world: WorldMpsCoord,
    pub anchor: ScreenCoord,
    pub health_bar: Option<HealthBarDescriptor>,
    /// Ordered bottom-to-top (`PrimaryName` -> `Kind13Master` -> `Tong` -> `CustomTitle` -> `StallBanner`).
    pub lines: Vec<OverheadTextLine>,
    /// Overhead quest marker (`!` SFX 906 / `?` SFX 907) projected above the nameplate.
    pub quest_marker: Option<QuestMarkerDescriptor>,
}

pub type NameplateDescriptor = OverheadOverlayDescriptor;

/// Builds the CPU overhead health-bar and text-stack descriptor for `target_key`
/// (`0x004f7680..0x004faf47`).
#[must_use]
pub fn build_overhead(
    world: &WorldState,
    target_key: EntityKey,
    camera: &IsometricCamera,
    palette: &NameColorPalette,
    options: &OverheadDisplayOptions,
) -> Option<OverheadOverlayDescriptor> {
    build_overhead_with_offset(world, target_key, camera, palette, options, (0.0, 0.0))
}

/// Builds the CPU overhead health-bar and text-stack descriptor for `target_key` with an
/// additive visual-only MPS offset `(offset.0, offset.1)` (`0x004f7680..0x004faf47`).
#[must_use]
pub fn build_overhead_with_offset(
    world: &WorldState,
    target_key: EntityKey,
    camera: &IsometricCamera,
    palette: &NameColorPalette,
    options: &OverheadDisplayOptions,
    offset: (f32, f32),
) -> Option<OverheadOverlayDescriptor> {
    match world.evaluate_visibility(target_key) {
        VisibilityOutcome::Decided(EntityVisibility { overhead: true, .. }) => {}
        _ => return None,
    }

    let entity = world.get(target_key)?;
    let mps = entity.mps_pos();
    let dx = if offset.0.is_finite() {
        offset.0.round() as i32
    } else {
        0
    };
    let dy = if offset.1.is_finite() {
        offset.1.round() as i32
    } else {
        0
    };
    let base_world = WorldMpsCoord::new(
        mps.x.saturating_add(dx),
        mps.y.saturating_add(dy),
        entity.map_z.saturating_add(entity.stature_offset),
    );
    let project = |z_off: i32| {
        camera.world_to_screen(WorldMpsCoord::new(
            base_world.x,
            base_world.y,
            base_world.z.saturating_add(z_off),
        ))
    };
    let anchor = project(0);

    let is_alive = !matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse);
    let is_player = entity.kind == NpcKind::Player;
    let is_combat_npc = matches!(
        entity.kind,
        NpcKind::CombatNpc
            | NpcKind::Kind1
            | NpcKind::Kind2
            | NpcKind::MonsterLow
            | NpcKind::Monster
            | NpcKind::Kind13
            | NpcKind::Kind14
    );
    let is_selected = options.selected_target == Some(target_key);
    let clamped_life = entity.life_percent.min(100);

    let mut z_cursor: i32 = 0;

    // Health bar pass (`0x004f7a5d..0x004f7b56` -> `0x004f9650`).
    let draw_hp = (is_player && (options.show_player_life || options.show_all_life))
        || (is_combat_npc && is_alive && (options.show_all_life || is_selected));
    let health_bar = if draw_hp {
        let (width, height, z_adv) = if (entity.entity_flags & 0x4000) != 0 {
            (HP_BAR_BOSS_WIDTH, HP_BAR_BOSS_HEIGHT, HP_BAR_BOSS_Z_ADVANCE)
        } else {
            (
                HP_BAR_NORMAL_WIDTH,
                HP_BAR_NORMAL_HEIGHT,
                HP_BAR_NORMAL_Z_ADVANCE,
            )
        };
        let fill_width = (u32::from(clamped_life) * width) / 100;
        let colors = resolve_hp_bar_colors(entity, clamped_life);
        let desc = HealthBarDescriptor {
            screen: project(z_cursor),
            z_offset: z_cursor,
            width,
            height,
            life_percent: clamped_life,
            fill_width,
            colors,
        };
        z_cursor += z_adv;
        Some(desc)
    } else {
        None
    };

    z_cursor += if health_bar.is_some() {
        POST_HP_DRAWN_Z_GAP
    } else {
        POST_HP_SKIPPED_Z_GAP
    };

    // Nameplate stack (`0x004f7b93..0x004f7c84` -> `0x004f9d30`).
    let mut lines = Vec::new();
    let draw_nameplate = (is_alive || is_player)
        && ((is_player && (options.show_player_name || options.show_all_name))
            || (!is_player && options.show_all_name)
            || is_selected);
    if draw_nameplate {
        let name_color = palette.resolve_name_color(world, world.local_player, target_key);
        let hide_identity = (entity.entity_flags & 0x2000_0000) != 0;

        let mut primary_text = if hide_identity {
            String::new()
        } else {
            entity.name.clone()
        };
        if (entity.entity_flags & 0x4000) != 0 {
            primary_text.push_str(&format!("  {clamped_life}%"));
        } else if options.show_non_boss_life_percent && is_alive {
            primary_text.push_str(&format!("({clamped_life}%)"));
        }
        if !primary_text.is_empty() {
            lines.push(OverheadTextLine {
                kind: OverheadTextKind::PrimaryName,
                text: primary_text,
                color_argb: name_color,
                font_size: OVERHEAD_FONT_SIZE_PX,
                z_offset: z_cursor,
                screen: project(z_cursor),
            });
        }

        if entity.kind == NpcKind::Kind13 && entity.master.dw_id != 0 {
            if let Some(master) = entity
                .master
                .key
                .and_then(|mk| world.get(mk))
                .filter(|m| m.dw_id == entity.master.dw_id)
            {
                if (master.entity_flags & 0x2000_0000) == 0 && !master.name.is_empty() {
                    z_cursor += OVERHEAD_LINE_Z_STEP;
                    lines.push(OverheadTextLine {
                        kind: OverheadTextKind::Kind13Master,
                        text: format!("({})", master.name),
                        color_argb: name_color,
                        font_size: OVERHEAD_FONT_SIZE_PX,
                        z_offset: z_cursor,
                        screen: project(z_cursor),
                    });
                }
            }
        }

        if !hide_identity && !entity.tong_name.is_empty() {
            z_cursor += OVERHEAD_LINE_Z_STEP;
            let tong_text = if entity.tong_title.is_empty() {
                entity.tong_name.clone()
            } else {
                format!("{}-{}", entity.tong_name, entity.tong_title)
            };
            lines.push(OverheadTextLine {
                kind: OverheadTextKind::Tong,
                text: tong_text,
                color_argb: name_color,
                font_size: OVERHEAD_FONT_SIZE_PX,
                z_offset: z_cursor,
                screen: project(z_cursor),
            });
        }

        if !hide_identity && entity.custom_text_title_enabled && !entity.stall_name.is_empty() {
            z_cursor += OVERHEAD_LINE_Z_STEP;
            lines.push(OverheadTextLine {
                kind: OverheadTextKind::CustomTitle,
                text: entity.stall_name.clone(),
                color_argb: name_color,
                font_size: OVERHEAD_FONT_SIZE_PX,
                z_offset: z_cursor,
                screen: project(z_cursor),
            });
        }

        z_cursor += NAMEPLATE_TAIL_Z_ADVANCE;
    }

    // Stall banner (`0x004f7c8f..0x004f7ca3` -> `0x004f98d0`).
    if entity.stall_state > 0 {
        z_cursor += STALL_BANNER_Z_GAP;
        if !entity.secondary_name.is_empty() {
            z_cursor += STALL_TEXT_Z_GAP;
            lines.push(OverheadTextLine {
                kind: OverheadTextKind::StallBanner,
                text: entity.secondary_name.clone(),
                color_argb: STALL_TEXT_COLOR_ARGB,
                font_size: OVERHEAD_FONT_SIZE_PX,
                z_offset: z_cursor,
                screen: project(z_cursor),
            });
        }
        z_cursor += STALL_TAIL_Z_ADVANCE;
    }

    let quest_marker_eligible = is_alive
        && !is_player
        && !matches!(entity.kind, NpcKind::Monster | NpcKind::MonsterLow)
        && Some(target_key) != world.local_player;
    let quest_marker = if quest_marker_eligible {
        entity.quest_marker.map(|marker| {
            z_cursor += QUEST_MARKER_Z_GAP;
            QuestMarkerDescriptor {
                marker,
                sfx_id: marker.sfx_id(),
                sfx_path: marker.sfx_path(),
                z_offset: z_cursor,
                screen: project(z_cursor),
            }
        })
    } else {
        None
    };

    if health_bar.is_none() && lines.is_empty() && quest_marker.is_none() {
        None
    } else {
        Some(OverheadOverlayDescriptor {
            entity_id: entity.dw_id,
            base_world,
            anchor,
            health_bar,
            lines,
            quest_marker,
        })
    }
}
