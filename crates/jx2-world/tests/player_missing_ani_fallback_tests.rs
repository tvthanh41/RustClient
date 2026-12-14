//! `TASK-22-88`: preserve player paperdoll visuals when an action `.ani` is missing
//! from the PAKs (legacy `KNpcRes::SetAction` early-return parity on in-place clip
//! switches and `NormalStand` fallback on uncached full builds).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_render::{
    read_vfs_gbk, AnimationSetFile, CharacterBodyType, LogicalAction, NpcResRegistry, RegionCoord,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    build_player_visual, load_npc_registry, EntityEquipment, EntityKey, EntityVisualModel,
    NpcDoing, NpcKind, NpcTemplateTable, PlayerPartKind, PlayerVisualError, PlayerVisualRequest,
    WorldError, WorldRenderBridge, WorldState,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);

static OVERLAY_COUNTER: AtomicU64 = AtomicU64::new(0);

struct OverlayGuard {
    root: PathBuf,
}

impl OverlayGuard {
    fn new(tag: &str) -> Self {
        let id = OVERLAY_COUNTER.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("jx2_22_88_{tag}_{}_{id}", std::process::id()));
        if root.exists() {
            let _ = std::fs::remove_dir_all(&root);
        }
        std::fs::create_dir_all(&root).expect("overlay scratch dir");
        Self { root }
    }

    fn write(&self, virtual_path: &str, bytes: &[u8]) {
        let disk_path = virtual_path
            .split(['/', '\\'])
            .filter(|s| !s.is_empty())
            .fold(self.root.clone(), |p, s| p.join(s));
        std::fs::create_dir_all(disk_path.parent().expect("overlay parent")).expect("overlay dirs");
        std::fs::write(&disk_path, bytes).expect("overlay file");
    }

    fn build_vfs(&self) -> Arc<VirtualFileSystem> {
        let mut vfs = VirtualFileSystem::new(&self.root, FindFileMode::DiskFirst);
        for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
            let pak = PakArchive::open(Path::new(REAL_CLIENT_DIR).join("data").join(pak_name))
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(pak);
        }
        Arc::new(vfs)
    }
}

impl Drop for OverlayGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-22-88: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-22-88: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-22-88: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn spawn_player(
    vfs: &VirtualFileSystem,
    figure: u8,
    sex: u8,
    is_riding: bool,
    weapon_row: i16,
    doing: NpcDoing,
) -> (WorldState, EntityKey) {
    let templates = NpcTemplateTable::from_vfs(vfs).expect("npcs.txt must load");
    let mut world = WorldState::new(templates);
    world.recenter_region_window(ACTIVE_CENTER);

    let player_dw_id = 0x1001;
    let player_key = world
        .spawn_from_setting_idx(player_dw_id, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn player");
    {
        let player = world.get_mut(player_key).expect("player exists");
        player.kind = NpcKind::Player;
        player.figure = figure;
        player.sex = sex;
        player.npc_res_type.clear();
        player.equipment.is_riding = is_riding;
        player.equipment.ids.weapon = weapon_row;
        player.doing = doing;
    }
    assert!(world.bind_local_player_counterpart(player_key, player_dw_id));
    (world, player_key)
}

fn bow_weapon_row(registry: &NpcResRegistry) -> i16 {
    registry
        .weapon_rows
        .iter()
        .position(|w| w.weapon_name == "弓1b")
        .expect("weapon_rows must contain 弓1b") as i16
}

fn read_u32_le(bytes: &[u8], offset: usize) -> usize {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]) as usize
}

fn patch_u32_le(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn first_clip_frame_count_offset(bytes: &[u8]) -> usize {
    let cursor = 12usize;
    match read_u32_le(bytes, cursor) as u32 {
        10 => cursor + 38,
        1 | 2 => cursor + 42,
        other => panic!("clip 0 carries no frame timing (anim_type {other})"),
    }
}

#[test]
fn mounted_hurt_and_block_preserve_existing_visual_without_eviction() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, player_key) = spawn_player(&vfs, 3, 2, true, 0, NpcDoing::Stand);

    bridge.advance_visuals(&world, 16.0);
    assert!(bridge.get_visual(player_key).is_some());
    assert!(bridge.failure_for(player_key).is_none());
    let initial_attempts = bridge.load_attempts_total();
    assert_eq!(initial_attempts, 1);

    let assert_preserved = |bridge: &WorldRenderBridge, label: &str| {
        assert!(
            bridge.failure_for(player_key).is_none(),
            "{label}: missing action .ani must not record a failure"
        );
        assert_eq!(
            bridge.load_attempts_total(),
            initial_attempts,
            "{label}: must not trigger full rebuild"
        );
        let visual = bridge
            .get_visual(player_key)
            .unwrap_or_else(|| panic!("{label}: player visual must stay cached"));
        match &visual.model {
            EntityVisualModel::PlayerPaperdoll {
                paperdoll, mount, ..
            } => {
                assert_eq!(
                    paperdoll
                        .body
                        .as_ref()
                        .and_then(|m| m.active_clip.as_deref()),
                    Some("骑马空手站立"),
                    "{label}: body clip must stay 骑马空手站立"
                );
                assert_eq!(
                    paperdoll
                        .mount
                        .as_ref()
                        .and_then(|m| m.active_clip.as_deref()),
                    Some("骑马空手站立"),
                    "{label}: paperdoll mount active_clip must stay 骑马空手站立"
                );
                assert_eq!(
                    mount.mount_clip, "骑马空手站立",
                    "{label}: mount.mount_clip must stay 骑马空手站立"
                );
                assert!(
                    paperdoll.is_looping,
                    "{label}: paperdoll.is_looping must stay true"
                );
            }
            other => panic!("{label}: expected PlayerPaperdoll, got {other:?}"),
        }
    };

    assert_preserved(&bridge, "initial Stand");

    // Stand -> Hurt (`骑马被击.ani` missing on all 4 player bodies).
    world.get_mut(player_key).expect("player").doing = NpcDoing::Hurt;
    bridge.advance_visuals(&world, 16.0);
    assert_preserved(&bridge, "Stand -> Hurt frame 1");
    bridge.advance_visuals(&world, 16.0);
    assert_preserved(&bridge, "Stand -> Hurt frame 2");

    // Hurt -> Stand -> Block (`骑马空手格档.ani` missing on body and RD_HORSE).
    world.get_mut(player_key).expect("player").doing = NpcDoing::Stand;
    bridge.advance_visuals(&world, 16.0);
    assert_preserved(&bridge, "Hurt -> Stand");

    world.get_mut(player_key).expect("player").doing = NpcDoing::Block;
    bridge.advance_visuals(&world, 16.0);
    assert_preserved(&bridge, "Stand -> Block frame 1");
    bridge.advance_visuals(&world, 16.0);
    assert_preserved(&bridge, "Stand -> Block frame 2");
}

#[test]
fn mounted_bow_block_switches_body_and_preserves_mount_clip() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("registry loads");
    let bow_row = bow_weapon_row(&registry);

    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, player_key) = spawn_player(&vfs, 0, 1, true, bow_row, NpcDoing::Stand);

    bridge.advance_visuals(&world, 16.0);
    assert!(bridge.get_visual(player_key).is_some());
    assert!(bridge.failure_for(player_key).is_none());
    let initial_attempts = bridge.load_attempts_total();
    assert_eq!(initial_attempts, 1);

    match &bridge.get_visual(player_key).expect("initial visual").model {
        EntityVisualModel::PlayerPaperdoll {
            paperdoll, mount, ..
        } => {
            assert_eq!(
                paperdoll
                    .body
                    .as_ref()
                    .and_then(|m| m.active_clip.as_deref()),
                Some("骑马弓站立")
            );
            assert_eq!(
                paperdoll
                    .mount
                    .as_ref()
                    .and_then(|m| m.active_clip.as_deref()),
                Some("骑马弓站立")
            );
            assert_eq!(mount.mount_clip, "骑马弓站立");
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }

    // Stand -> Block: `骑马弓格档.ani` exists on body, missing on `RD_HORSE`.
    world.get_mut(player_key).expect("player").doing = NpcDoing::Block;
    bridge.advance_visuals(&world, 16.0);
    assert!(bridge.failure_for(player_key).is_none());
    assert_eq!(bridge.load_attempts_total(), initial_attempts);

    match &bridge.get_visual(player_key).expect("block visual").model {
        EntityVisualModel::PlayerPaperdoll {
            paperdoll, mount, ..
        } => {
            assert_eq!(
                paperdoll
                    .body
                    .as_ref()
                    .and_then(|m| m.active_clip.as_deref()),
                Some("骑马弓格档")
            );
            assert_eq!(
                paperdoll
                    .mount
                    .as_ref()
                    .and_then(|m| m.active_clip.as_deref()),
                Some("骑马弓站立")
            );
            assert_eq!(mount.mount_clip, "骑马弓站立");
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }
}

#[test]
fn mounted_initial_spawn_into_missing_ani_falls_back_to_normal_stand() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("registry loads");

    // 1. Cold-spawn mounted unarmed in Hurt and Block via `build_player_visual` and `advance_visuals`.
    let unarmed_equip = EntityEquipment {
        is_riding: true,
        ..Default::default()
    };
    for (doing, action, expected_mount_clip) in [
        (NpcDoing::Hurt, LogicalAction::Hurt, "骑马被击"),
        (NpcDoing::Block, LogicalAction::Block, "骑马空手站立"),
    ] {
        let req = PlayerVisualRequest {
            figure: 3,
            sex: 2,
            mounted: true,
            equipment: &unarmed_equip,
            action,
            skill_clip: None,
            speed_percent_override: None,
        };
        let built = build_player_visual(&vfs, &registry, &req)
            .unwrap_or_else(|e| panic!("cold-spawn {action:?} must fall back to NormalStand: {e}"));
        assert!(
            built.resolved.body_ani_path.ends_with("骑马空手站立.ani"),
            "expected body fallback path ending in 骑马空手站立.ani, got {}",
            built.resolved.body_ani_path
        );
        assert!(built.paperdoll.is_looping);

        let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
        let (world, player_key) = spawn_player(&vfs, 3, 2, true, 0, doing);
        bridge.advance_visuals(&world, 16.0);
        assert_eq!(bridge.failed_visual_count(), 0);
        let visual = bridge
            .get_visual(player_key)
            .unwrap_or_else(|| panic!("cold-spawn {doing:?} must render via fallback"));
        match &visual.model {
            EntityVisualModel::PlayerPaperdoll {
                paperdoll, mount, ..
            } => {
                assert_eq!(
                    paperdoll
                        .body
                        .as_ref()
                        .and_then(|m| m.active_clip.as_deref()),
                    Some("骑马空手站立")
                );
                assert_eq!(mount.mount_clip, expected_mount_clip);
                assert!(paperdoll.is_looping);
            }
            other => panic!("expected PlayerPaperdoll, got {other:?}"),
        }
    }

    // 2. Cold-spawn mounted bow (`弓1b`) in Block: body uses `骑马弓格档`, mount falls back to
    // weapon-specific `NormalStand` (`骑马弓站立.ani`).
    let bow_row = bow_weapon_row(&registry);
    let mut bow_equip = EntityEquipment {
        is_riding: true,
        ..Default::default()
    };
    bow_equip.ids.weapon = bow_row;
    let bow_req = PlayerVisualRequest {
        figure: 0,
        sex: 1,
        mounted: true,
        equipment: &bow_equip,
        action: LogicalAction::Block,
        skill_clip: None,
        speed_percent_override: None,
    };
    let bow_built = build_player_visual(&vfs, &registry, &bow_req)
        .expect("cold-spawn mounted bow Block must build with mount fallback");
    assert_eq!(
        bow_built
            .paperdoll
            .body
            .as_ref()
            .and_then(|m| m.active_clip.as_deref()),
        Some("骑马弓格档")
    );
    assert!(!bow_built.paperdoll.is_looping);
    let mount_ani_path = bow_built
        .resolved
        .mount_ani_path
        .as_deref()
        .expect("mounted bow has mount_ani_path");
    assert!(
        mount_ani_path.ends_with("骑马弓站立.ani"),
        "expected bow mount fallback path ending in 骑马弓站立.ani, got {mount_ani_path}"
    );
    assert_eq!(bow_built.mount.mount_clip, "骑马弓站立");
}

#[test]
fn corrupt_timing_and_mesh_missing_errors_still_fail() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("registry loads");
    let equipment = EntityEquipment::default();

    // Resolve Stand and Walk body `.ani` paths for StandardMale unarmed.
    let stand_res = registry
        .resolve_player_paperdoll_with_clip_override(
            &vfs,
            CharacterBodyType::StandardMale,
            &equipment.ids,
            LogicalAction::NormalStand,
            None,
        )
        .expect("resolve Stand");
    let walk_res = registry
        .resolve_player_paperdoll_with_clip_override(
            &vfs,
            CharacterBodyType::StandardMale,
            &equipment.ids,
            LogicalAction::Walk,
            None,
        )
        .expect("resolve Walk");

    // (a) Corrupt `.ani` (`b"BAD"`) fails `build_player_visual` with `Corrupt`
    // and fails `Stand -> Walk` in `WorldRenderBridge::advance_visuals`.
    let corrupt_guard = OverlayGuard::new("corrupt_ani");
    corrupt_guard.write(&walk_res.body_ani_path, b"BAD");
    let corrupt_vfs = corrupt_guard.build_vfs();
    let corrupt_registry = load_npc_registry(&corrupt_vfs).expect("corrupt overlay registry");

    let walk_req = PlayerVisualRequest {
        figure: 0,
        sex: 1,
        mounted: false,
        equipment: &equipment,
        action: LogicalAction::Walk,
        skill_clip: None,
        speed_percent_override: None,
    };
    match build_player_visual(&corrupt_vfs, &corrupt_registry, &walk_req) {
        Err(WorldError::PlayerVisual(PlayerVisualError::Corrupt {
            part: PlayerPartKind::Body,
            ..
        })) => {}
        other => panic!("expected PlayerVisualError::Corrupt for Body, got {other:?}"),
    }

    let mut bridge = WorldRenderBridge::new(Arc::clone(&corrupt_vfs)).expect("bridge init");
    let (mut world, player_key) = spawn_player(&corrupt_vfs, 0, 1, false, 0, NpcDoing::Stand);
    bridge.advance_visuals(&world, 16.0);
    assert!(bridge.get_visual(player_key).is_some());
    assert!(bridge.failure_for(player_key).is_none());

    world.get_mut(player_key).expect("player").doing = NpcDoing::Walk;
    bridge.advance_visuals(&world, 16.0);
    assert!(
        bridge.failure_for(player_key).is_some(),
        "corrupt Walk .ani must fail clip switch and record failure"
    );

    // (b) Zero-frame `.ani` fails `build_player_visual` with `InvalidAnimationTiming`.
    let stand_ani_bytes = read_vfs_gbk(&vfs, &stand_res.body_ani_path).expect("stand ani bytes");
    let parsed = AnimationSetFile::parse(&stand_ani_bytes).expect("real stand ani parses");
    assert!(!parsed.clips.is_empty());
    let frame_count_off = first_clip_frame_count_offset(&stand_ani_bytes);
    let mut zero_frame_ani = stand_ani_bytes.clone();
    patch_u32_le(&mut zero_frame_ani, 8, 1);
    patch_u32_le(&mut zero_frame_ani, frame_count_off, 0);

    let timing_guard = OverlayGuard::new("zero_frame_ani");
    timing_guard.write(&stand_res.body_ani_path, &zero_frame_ani);
    let timing_vfs = timing_guard.build_vfs();
    let timing_registry = load_npc_registry(&timing_vfs).expect("timing overlay registry");
    let stand_req = PlayerVisualRequest {
        action: LogicalAction::NormalStand,
        ..walk_req.clone()
    };
    match build_player_visual(&timing_vfs, &timing_registry, &stand_req) {
        Err(WorldError::PlayerVisual(PlayerVisualError::InvalidAnimationTiming {
            part: PlayerPartKind::Body,
            ..
        })) => {}
        other => {
            panic!("expected PlayerVisualError::InvalidAnimationTiming for Body, got {other:?}")
        }
    }

    // (c) Nonexistent body `.mesh` fails `build_player_visual` with `PlayerVisualError::Missing`.
    let mut missing_mesh_registry = registry.clone();
    let body_table = missing_mesh_registry
        .character_types
        .get(CharacterBodyType::StandardMale.as_str())
        .expect("StandardMale row")
        .body_table
        .clone();
    let rows = missing_mesh_registry
        .equipment_part_rows
        .get_mut(&body_table)
        .expect("StandardMale body equipment rows");
    let body_row_idx = equipment.ids.body as usize;
    rows[body_row_idx].0 = "__nonexistent_body_22_88.mesh".to_string();

    match build_player_visual(&vfs, &missing_mesh_registry, &stand_req) {
        Err(WorldError::PlayerVisual(PlayerVisualError::Missing {
            part: PlayerPartKind::Body,
            ..
        })) => {}
        other => panic!("expected PlayerVisualError::Missing for Body mesh, got {other:?}"),
    }
}
