//! `TASK-22-52B`: NPC and player non-looping action playback, `Corpse` start-at-end snap,
//! and fallback-clip round-trip tests backed by real client PAKs.

use std::path::Path;
use std::sync::Arc;

use jx2_render::{read_vfs_gbk, AnimationSetFile, LogicalAction, RegionCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    resolve_available_clip, EntityKey, EntityVisualModel, NpcDoing, NpcKind, NpcTemplateTable,
    WorldRenderBridge, WorldState,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "required pak missing: {}",
            pak_path.display()
        );
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn setup_world(vfs: &VirtualFileSystem) -> (WorldState, EntityKey) {
    let templates = NpcTemplateTable::from_vfs(vfs).expect("npcs.txt must load");
    let mut world = WorldState::new(templates);
    world.recenter_region_window(ACTIVE_CENTER);

    let player_dw_id = 0x1001;
    let player_key = world
        .spawn_from_setting_idx(player_dw_id, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn local player");
    {
        let player = world.get_mut(player_key).expect("player exists");
        player.kind = NpcKind::Player;
        player.figure = 0;
        player.sex = 1;
        player.npc_res_type.clear();
    }
    assert!(world.bind_local_player_counterpart(player_key, player_dw_id));
    (world, player_key)
}

fn spawn_wooden_dummy(world: &mut WorldState, dw_id: u32, pos: (i32, i32)) -> EntityKey {
    let key = world
        .spawn_from_setting_idx(dw_id, (4u32 << 16) | 1, Some(pos))
        .expect("spawn wooden dummy");
    assert_eq!(world.get(key).expect("npc exists").npc_res_type, "木人桩");
    key
}

#[test]
fn monster_stand_to_death_plays_once_and_holds_final_pose() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, _player_key) = setup_world(&vfs);
    let npc_key = spawn_wooden_dummy(&mut world, 0x2001, (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1 + 32));

    bridge.advance_visuals(&world, 16.0);
    match &bridge.get_visual(npc_key).expect("npc visual").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert!(model.is_looping, "Stand must loop");
            assert!(!model.is_finished);
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }

    world.get_mut(npc_key).expect("npc").doing = NpcDoing::Death;
    bridge.advance_visuals(&world, 0.0);

    let total_dur = match &bridge.get_visual(npc_key).expect("npc visual").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert!(!model.is_looping, "Death must not loop");
            assert!(
                !model.is_finished,
                "Death must start un-finished at frame 0"
            );
            model
                .get_active_clip()
                .expect("active clip")
                .total_duration_ms()
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    };
    assert!(total_dur > 0.0);

    bridge.advance_visuals(&world, total_dur + 250.0);
    let final_palette = match &bridge.get_visual(npc_key).expect("npc visual").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert!(model.is_finished, "Death must finish after clip duration");
            assert!((model.elapsed_ms - total_dur).abs() < 1e-3);
            model.evaluate_pose().bone_palette
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    };

    // Repeated advances must hold the final pose without wrapping or mutating bone palette.
    bridge.advance_visuals(&world, 500.0);
    match &bridge.get_visual(npc_key).expect("npc visual").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert!(model.is_finished);
            assert!((model.elapsed_ms - total_dur).abs() < 1e-3);
            assert_eq!(model.evaluate_pose().bone_palette, final_palette);
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }
}

#[test]
fn corpse_cold_load_and_death_to_corpse_snap_immediately() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, _player_key) = setup_world(&vfs);

    // 1. Cold load in Corpse state (e.g. S2C 0x24 state_byte == 6).
    let cold_corpse_key =
        spawn_wooden_dummy(&mut world, 0x2002, (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1 + 32));
    world.get_mut(cold_corpse_key).expect("npc").doing = NpcDoing::from_u8(6);
    assert_eq!(
        world.get(cold_corpse_key).expect("npc").doing,
        NpcDoing::Corpse
    );

    // 2. Live Death -> Corpse transition (e.g. S2C 0x26 cmd 9).
    let live_key = spawn_wooden_dummy(&mut world, 0x2003, (ACTIVE_MPS.0 + 64, ACTIVE_MPS.1 + 64));
    world.get_mut(live_key).expect("npc").doing = NpcDoing::Death;

    bridge.advance_visuals(&world, 0.0);

    match &bridge
        .get_visual(cold_corpse_key)
        .expect("cold corpse")
        .model
    {
        EntityVisualModel::NormalNpc { model, .. } => {
            let total_dur = model
                .get_active_clip()
                .expect("active clip")
                .total_duration_ms();
            assert!(!model.is_looping);
            assert!(model.is_finished, "Corpse cold load must snap to finished");
            assert!((model.elapsed_ms - total_dur).abs() < 1e-3);
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }

    match &bridge.get_visual(live_key).expect("live death").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert!(!model.is_looping);
            assert!(!model.is_finished, "Death starts at frame 0");
            assert!(model.elapsed_ms.abs() < 1e-3);
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }

    world.get_mut(live_key).expect("npc").doing = NpcDoing::Corpse;
    bridge.advance_visuals(&world, 0.0);

    match &bridge.get_visual(live_key).expect("live corpse").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            let total_dur = model
                .get_active_clip()
                .expect("active clip")
                .total_duration_ms();
            assert!(!model.is_looping);
            assert!(
                model.is_finished,
                "Death -> Corpse must snap immediately even with matching request_key"
            );
            assert!((model.elapsed_ms - total_dur).abs() < 1e-3);
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }
}

#[test]
fn player_death_and_corpse_hold_final_frame() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, player_key) = setup_world(&vfs);

    world.get_mut(player_key).expect("player").doing = NpcDoing::Death;
    bridge.advance_visuals(&world, 0.0);

    let total_dur = match &bridge.get_visual(player_key).expect("player visual").model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert!(!paperdoll.is_looping, "player Death must not loop");
            let body = paperdoll.body.as_ref().expect("player body");
            assert!(!body.is_looping);
            assert!(!body.is_finished);
            paperdoll
                .current_clip_duration_ms()
                .expect("player body clip duration")
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    };
    assert!(total_dur > 0.0);

    bridge.advance_visuals(&world, total_dur + 250.0);
    match &bridge.get_visual(player_key).expect("player visual").model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert!((paperdoll.elapsed_ms - total_dur).abs() < 1e-3);
            let body = paperdoll.body.as_ref().expect("player body");
            assert!(body.is_finished, "player Death must clamp at final frame");
            assert!((body.elapsed_ms - total_dur).abs() < 1e-3);
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }

    // Repeated advances hold final frame.
    bridge.advance_visuals(&world, 300.0);
    match &bridge.get_visual(player_key).expect("player visual").model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert!((paperdoll.elapsed_ms - total_dur).abs() < 1e-3);
            assert!(paperdoll.body.as_ref().expect("player body").is_finished);
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }

    // Transition to Corpse on a fresh cold-loaded player snaps immediately.
    let (mut corpse_world, corpse_player_key) = setup_world(&vfs);
    corpse_world
        .get_mut(corpse_player_key)
        .expect("corpse player")
        .doing = NpcDoing::Corpse;
    let mut corpse_bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    corpse_bridge.advance_visuals(&corpse_world, 0.0);
    match &corpse_bridge
        .get_visual(corpse_player_key)
        .expect("corpse player visual")
        .model
    {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert!(!paperdoll.is_looping);
            let body = paperdoll.body.as_ref().expect("player body");
            assert!(body.is_finished, "player Corpse cold load must snap to end");
            assert!((paperdoll.elapsed_ms - total_dur).abs() < 1e-3);
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }
}

#[test]
fn fallback_clip_round_trip_stand_hurt_stand_resumes_looping() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, _player_key) = setup_world(&vfs);

    let template_id = world
        .templates
        .iter()
        .into_iter()
        .find_map(|tpl| {
            let display_type = world
                .templates
                .res_type_override(&tpl.name)
                .unwrap_or(tpl.npc_res_type.as_str());
            let stand_res = bridge
                .registry()
                .resolve_normal_npc(display_type, LogicalAction::NormalStand)
                .ok()?;
            let hurt_res = bridge
                .registry()
                .resolve_normal_npc(display_type, LogicalAction::Hurt)
                .ok()?;
            if stand_res.ani_path != hurt_res.ani_path
                || stand_res.mesh_path != hurt_res.mesh_path
                || stand_res.mtl_path != hurt_res.mtl_path
            {
                return None;
            }
            let ani_bytes = read_vfs_gbk(&vfs, &hurt_res.ani_path).ok()?;
            let ani_set = AnimationSetFile::parse(&ani_bytes).ok()?;
            if ani_set.find_clip(&hurt_res.clip_name).is_some() {
                return None;
            }
            let stand_clip =
                resolve_available_clip(&ani_set, &stand_res.clip_name, stand_res.mount.is_some())?;
            let hurt_clip =
                resolve_available_clip(&ani_set, &hurt_res.clip_name, hurt_res.mount.is_some())?;
            if stand_clip == hurt_clip {
                Some(tpl.template_id)
            } else {
                None
            }
        })
        .expect("must find an NPC template missing Hurt clip that falls back to Stand");

    let npc_key = world
        .spawn_from_setting_idx(
            0x2004,
            (u32::from(template_id) << 16) | 1,
            Some((ACTIVE_MPS.0 + 32, ACTIVE_MPS.1 + 32)),
        )
        .expect("spawn fallback-clip npc");

    bridge.advance_visuals(&world, 16.0);
    let stand_clip = match &bridge.get_visual(npc_key).expect("npc visual").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert!(model.is_looping);
            assert!(!model.is_finished);
            model.active_clip.clone().expect("stand clip")
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    };

    // Stand -> Hurt: falls back to same clip name as Stand, must play once and finish.
    world.get_mut(npc_key).expect("npc").doing = NpcDoing::Hurt;
    bridge.advance_visuals(&world, 0.0);
    let total_dur = match &bridge.get_visual(npc_key).expect("npc visual").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert!(!model.is_looping, "Hurt must disable looping");
            assert_eq!(model.active_clip.as_deref(), Some(stand_clip.as_str()));
            model
                .get_active_clip()
                .expect("active clip")
                .total_duration_ms()
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    };

    bridge.advance_visuals(&world, total_dur + 100.0);
    match &bridge.get_visual(npc_key).expect("npc visual").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert!(model.is_finished, "Hurt fallback clip must finish");
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }

    // Hurt -> Stand: same clip name, set_looping(true) must clear is_finished and resume advancing.
    world.get_mut(npc_key).expect("npc").doing = NpcDoing::Stand;
    bridge.advance_visuals(&world, 50.0);
    match &bridge.get_visual(npc_key).expect("npc visual").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert!(model.is_looping, "Stand must re-enable looping");
            assert!(!model.is_finished, "Stand must clear sticky is_finished");
            assert_eq!(model.active_clip.as_deref(), Some(stand_clip.as_str()));
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }
}
