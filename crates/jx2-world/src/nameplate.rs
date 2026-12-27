//! CPU overhead projection, health bar, and text-stack descriptors (`0x004f7680..0x004faf47`).
//!
//! Public library API consumed by `TASK-11-06-08` (`render_bridge.rs`). Does not duplicate
//! visibility or color state; delegates to `WorldState::evaluate_visibility` and `overhead_color`.

use jx2_render::coords::{IsometricCamera, ScreenCoord, WorldMpsCoord};

use crate::entity::{EntityKey, NpcKind, NpcQuestMarker, WorldEntity};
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
pub const CHAT_BUBBLE_MAX_CHARS_PER_LINE: usize = 20;
pub const CHAT_BUBBLE_LINE_STEP_PX: u32 = 13;
pub const CHAT_BUBBLE_Z_GAP: i32 = 15;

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
    /// `Switch("showplayermana")`: draw player MP bars (`z_unpacked.exe:0x008fbcb8`).
    pub show_player_mana: bool,
    /// `Switch("showplayernumber")`: draw floating damage/heal numbers (`z_unpacked.exe:0x008fbcb8`).
    pub show_player_number: bool,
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
            show_player_mana: true,
            show_player_number: true,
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

/// CPU descriptor for an overhead chat bubble (`KNpcRes::PaintChatBubble`, `0x004f91c0`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChatBubbleDescriptor {
    pub lines: Vec<String>,
    pub screen: ScreenCoord,
    pub z_offset: i32,
    pub width_px: u32,
    pub height_px: u32,
}

/// Screen-space hit-box for a non-local stalling player's overhead banner (`0x004f98d0`, `0x0067681e`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StallBannerHitBox {
    pub seller_dw_id: u32,
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl StallBannerHitBox {
    #[must_use]
    pub const fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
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
    /// Transient overhead chat bubble projected above the HP bar while active.
    pub chat_bubble: Option<ChatBubbleDescriptor>,
    /// Deterministic screen hit-box for a non-local stalling player's overhead banner.
    pub stall_banner_hit: Option<StallBannerHitBox>,
}

pub type NameplateDescriptor = OverheadOverlayDescriptor;

/// Legacy `extra_z` (`0x004f78e0..0x004f79ec`): Sit (`0x0d`) ramp to `-45` and 3-phase leap (`0x0e..=0x10`) arc `0..=+100`.
/// See `docs/evidence/overhead-nameplate-stature-height.md` (§2.4).
pub(crate) fn doing_overhead_extra_z(entity: &WorldEntity) -> i32 {
    match entity.doing {
        NpcDoing::SpecialSkill => -((entity.cur_frame.min(22) as i32) * 45 / 22),
        NpcDoing::Special1 => {
            if entity.cur_frame >= 5 {
                ((entity.cur_frame - 5).saturating_mul(25)).min(100) as i32
            } else {
                0
            }
        }
        NpcDoing::Special2 => 100,
        NpcDoing::Special3 => 100i32.saturating_sub((entity.cur_frame.min(4) as i32) * 25),
        _ => 0,
    }
}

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
        entity
            .map_z
            .saturating_add(entity.stature_offset)
            .saturating_add(doing_overhead_extra_z(entity)),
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
    let is_selected = options.selected_target.or(world.selected_entity()) == Some(target_key);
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

    // Chat bubble (`0x004f7b6a..0x004f7b93` -> `0x004f91c0`).
    let chat_bubble = entity
        .chat_bubble
        .as_ref()
        .filter(|b| world.current_tick.saturating_sub(b.spawn_tick) < u64::from(b.duration_ticks))
        .and_then(|b| {
            let lines = wrap_chat_bubble_lines(&b.text);
            if lines.is_empty() || lines.iter().all(String::is_empty) {
                return None;
            }
            let max_line_chars = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
            let width_px = (max_line_chars as u32 + 6) * u32::from(OVERHEAD_FONT_SIZE_PX);
            let height_px = CHAT_BUBBLE_LINE_STEP_PX * (lines.len() as u32) + 6;
            z_cursor += CHAT_BUBBLE_Z_GAP;
            let bubble_z = z_cursor;
            z_cursor += height_px as i32;
            Some(ChatBubbleDescriptor {
                lines,
                screen: project(bubble_z),
                z_offset: bubble_z,
                width_px,
                height_px,
            })
        });

    // Nameplate stack (`0x004f7b93..0x004f7c84` -> `0x004f9d30`), suppressed while chat bubble is active.
    let mut lines = Vec::new();
    let draw_nameplate = chat_bubble.is_none()
        && (is_alive || is_player)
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
    let mut stall_banner_hit = None;
    if entity.stall_state > 0 {
        z_cursor += STALL_BANNER_Z_GAP;
        if !entity.secondary_name.is_empty() {
            z_cursor += STALL_TEXT_Z_GAP;
            let banner_screen = project(z_cursor);
            lines.push(OverheadTextLine {
                kind: OverheadTextKind::StallBanner,
                text: entity.secondary_name.clone(),
                color_argb: STALL_TEXT_COLOR_ARGB,
                font_size: OVERHEAD_FONT_SIZE_PX,
                z_offset: z_cursor,
                screen: banner_screen,
            });
            if is_player && Some(target_key) != world.local_player {
                let width = (entity.secondary_name.chars().count().max(4) as i32 * 7) + 16;
                let height = 18;
                let cx = banner_screen.x.round() as i32;
                let cy = banner_screen.y.round() as i32;
                let left = cx - width / 2;
                let top = cy - height / 2;
                stall_banner_hit = Some(StallBannerHitBox {
                    seller_dw_id: entity.dw_id,
                    left,
                    top,
                    right: left + width,
                    bottom: top + height,
                });
            }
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

    if health_bar.is_none() && lines.is_empty() && quest_marker.is_none() && chat_bubble.is_none() {
        None
    } else {
        Some(OverheadOverlayDescriptor {
            entity_id: entity.dw_id,
            base_world,
            anchor,
            health_bar,
            lines,
            quest_marker,
            chat_bubble,
            stall_banner_hit,
        })
    }
}

fn wrap_chat_bubble_lines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut count = 0usize;
    for ch in text.chars() {
        if ch == '\r' {
            continue;
        }
        if ch == '\n' {
            lines.push(std::mem::take(&mut current));
            count = 0;
            if lines.len() == 4 {
                return lines;
            }
            continue;
        }
        current.push(ch);
        count += 1;
        if count == CHAT_BUBBLE_MAX_CHARS_PER_LINE {
            lines.push(std::mem::take(&mut current));
            count = 0;
            if lines.len() == 4 {
                return lines;
            }
        }
    }
    if !current.is_empty() && lines.len() < 4 {
        lines.push(current);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::WorldSyncHandler;
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::S2cSyncWorld;
    use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};

    fn make_world_with_local_and_remote(
        remote_kind: NpcKind,
        stall_state: u8,
        secondary_name: &str,
    ) -> (WorldState, EntityKey, EntityKey) {
        let mut world = WorldState::new(crate::template::NpcTemplateTable::empty());
        let mut sync = WorldSyncHandler::new();
        sync.handle_packet(
            &mut world,
            &ServerPacket::SyncWorld(S2cSyncWorld {
                subworld_id: 200,
                region_id: 0x0003_0004,
                weather: 0,
                reserved: [0; 4],
            }),
            1,
        );
        sync.handle_packet(
            &mut world,
            &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
                player_id: 101,
                sex: u8::from(RoleSex::Male),
                figure: 1,
                level: 40,
                camp: 2,
                raw_0b: 0,
                aux_0c: 0,
                exp_low: 0,
                exp_high: 0,
                stat_15: 0,
                stat_17: 0,
                stat_19: 0,
                stat_1b: 0,
                stat_1d: 0,
                field_1f: 0,
                life: 100,
                field_27: 0,
                mana: 100,
                field_2f: 0,
                attr_11_raw: 0,
                field_33: 0,
                map_x: 0,
                map_y: 0,
                state_flags: 0,
                bag_silver: 0,
                storage_silver: 0,
                tong_name: String::new(),
                tong_title: String::new(),
                tong_field: 0,
                tong_flag: 0,
                stall_name: String::new(),
                name: "LocalHero".to_string(),
                secondary_name: String::new(),
                feature_flags: 0,
                player_word_ee: 0,
                anti_addiction: AntiAddictionState::default(),
                stat_f9: 0,
                stat_fd: 0,
                stat_101: 0,
                stat_105: 0,
                stat_109: 0,
                tong_name_id: 0,
            })),
            2,
        );
        let local_key = world.local_player.expect("local player");
        let mut remote = world.get(local_key).expect("local entity").clone();
        remote.dw_id = 202;
        remote.kind = remote_kind;
        remote.name = "VendorA".to_string();
        remote.stall_state = stall_state;
        remote.secondary_name = secondary_name.to_string();
        let remote_key = world.spawn_entity(remote).expect("spawn remote");
        (world, local_key, remote_key)
    }

    #[test]
    fn stall_banner_hit_box_populated_for_remote_stalling_player() {
        let (world, local_key, remote_key) =
            make_world_with_local_and_remote(NpcKind::Player, 1, "Tiệm Thuốc");
        let mut camera = IsometricCamera::new(800, 600);
        let pos = world.get(local_key).expect("local").mps_pos();
        camera.look_at(pos.x, pos.y, None);
        let palette = NameColorPalette::default();
        let options = OverheadDisplayOptions::default();

        let desc = build_overhead(&world, remote_key, &camera, &palette, &options)
            .expect("overhead descriptor");
        let banner_line = desc
            .lines
            .iter()
            .find(|l| l.kind == OverheadTextKind::StallBanner)
            .expect("StallBanner line");
        let hit = desc.stall_banner_hit.expect("stall_banner_hit");
        let expected_w = ("Tiệm Thuốc".chars().count().max(4) as i32 * 7) + 16;
        let expected_h = 18;
        let cx = banner_line.screen.x.round() as i32;
        let cy = banner_line.screen.y.round() as i32;
        assert_eq!(hit.seller_dw_id, 202);
        assert_eq!(hit.left, cx - expected_w / 2);
        assert_eq!(hit.top, cy - expected_h / 2);
        assert_eq!(hit.right - hit.left, expected_w);
        assert_eq!(hit.bottom - hit.top, expected_h);
        assert!(hit.contains(hit.left, hit.top));
        assert!(hit.contains(cx, cy));
        assert!(!hit.contains(hit.right, hit.top));
        assert!(!hit.contains(hit.left, hit.bottom));
    }

    #[test]
    fn stall_banner_hit_box_absent_for_local_player_non_stalling_or_npc() {
        let (mut world, local_key, remote_key) =
            make_world_with_local_and_remote(NpcKind::Player, 0, "Tiệm Thuốc");
        if let Some(local) = world.get_mut(local_key) {
            local.stall_state = 1;
            local.secondary_name = "My Stall".to_string();
        }
        let mut camera = IsometricCamera::new(800, 600);
        let pos = world.get(local_key).expect("local").mps_pos();
        camera.look_at(pos.x, pos.y, None);
        let palette = NameColorPalette::default();
        let options = OverheadDisplayOptions::default();

        let local_desc =
            build_overhead(&world, local_key, &camera, &palette, &options).expect("local");
        assert!(local_desc.stall_banner_hit.is_none());

        let non_stalling =
            build_overhead(&world, remote_key, &camera, &palette, &options).expect("remote");
        assert!(non_stalling.stall_banner_hit.is_none());

        let (world_npc, local_npc, npc_key) =
            make_world_with_local_and_remote(NpcKind::Dialoger, 1, "NPC Sign");
        let npc_pos = world_npc.get(local_npc).expect("local").mps_pos();
        camera.look_at(npc_pos.x, npc_pos.y, None);
        let npc_desc =
            build_overhead(&world_npc, npc_key, &camera, &palette, &options).expect("npc");
        assert!(npc_desc.stall_banner_hit.is_none());
    }
}
