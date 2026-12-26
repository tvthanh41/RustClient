//! `TASK-11-09-01`: `NpcDoing 13..=28` per-skill `.ani` resolution and `KNpc::Paint`
//! looping parity tests backed by real client PAKs.

use std::path::Path;
use std::sync::Arc;

use jx2_protocol::WireAttackTarget;
use jx2_render::{LogicalAction, RegionCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    ActiveCastState, EntityKey, EntityVisualModel, NpcDoing, NpcKind, NpcTemplateTable, SkillTable,
    VisualRequestKey, WorldRenderBridge, WorldState,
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
    let skills = SkillTable::from_vfs(vfs).expect("skills.txt must load");
    let mut world = WorldState::new(templates).with_skills(skills);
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

fn make_cast(seq: u32) -> ActiveCastState {
    ActiveCastState {
        skill_id: 20,
        skill_level: 1,
        target: WireAttackTarget::GroundMps {
            x: ACTIVE_MPS.0 + 64,
            y: ACTIVE_MPS.1,
        },
        release_frame: 6,
        total_frames: 12,
        released: false,
        cooldown_delay_ticks: 0,
        cast_seq: seq,
        chain_depth: 0,
    }
}

#[test]
fn player_per_skill_ani_resolves_for_doing_13_to_17_27_28_and_skips_18_26() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, player_key) = setup_world(&vfs);

    let per_skill_states = [
        NpcDoing::SpecialSkill,
        NpcDoing::Special1,
        NpcDoing::Special2,
        NpcDoing::Special3,
        NpcDoing::RunAttack,
        NpcDoing::RunAttackMagic,
        NpcDoing::Pet,
    ];
    for (idx, doing) in per_skill_states.into_iter().enumerate() {
        {
            let player = world.get_mut(player_key).expect("player");
            player.doing = doing;
            player.active_cast = Some(make_cast(idx as u32 + 1));
        }
        let player = world.get(player_key).expect("player");
        assert!(
            matches!(
                VisualRequestKey::from_entity(player, &world.templates),
                VisualRequestKey::Player { skill_id: 20, .. }
            ),
            "from_entity must expose skill_id 20 for {doing:?}"
        );
        bridge.advance_visuals(&world, 0.0);
        let request_key = &bridge
            .get_visual(player_key)
            .expect("player visual")
            .request_key;
        assert!(
            matches!(request_key, VisualRequestKey::Player { skill_id: 20, .. }),
            "bridge request_key must expose skill_id 20 for {doing:?}, got {request_key:?}"
        );
    }

    for (idx, doing) in [NpcDoing::ManyAttack, NpcDoing::None2]
        .into_iter()
        .enumerate()
    {
        {
            let player = world.get_mut(player_key).expect("player");
            player.doing = doing;
            player.active_cast = Some(make_cast(100 + idx as u32));
        }
        let player = world.get(player_key).expect("player");
        assert!(
            matches!(
                VisualRequestKey::from_entity(player, &world.templates),
                VisualRequestKey::Player { skill_id: 0, .. }
            ),
            "from_entity must skip per-skill ani for {doing:?}"
        );
        bridge.advance_visuals(&world, 0.0);
        let request_key = &bridge
            .get_visual(player_key)
            .expect("player visual")
            .request_key;
        assert!(
            matches!(request_key, VisualRequestKey::Player { skill_id: 0, .. }),
            "bridge request_key must skip per-skill ani for {doing:?}, got {request_key:?}"
        );
    }
}

#[test]
fn doing_20_22_23_24_resolve_skill_when_active_cast_and_fallback_when_none() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, player_key) = setup_world(&vfs);

    let cases = [
        (NpcDoing::Revive, LogicalAction::GetUp),
        (NpcDoing::MovePos, LogicalAction::GetUp),
        (NpcDoing::KnockBack, LogicalAction::Knockback),
        (NpcDoing::Drag, LogicalAction::Knockback),
    ];

    for (idx, (doing, expected_action)) in cases.into_iter().enumerate() {
        {
            let player = world.get_mut(player_key).expect("player");
            player.doing = doing;
            player.active_cast = Some(make_cast(idx as u32 + 1));
        }
        let player = world.get(player_key).expect("player");
        assert!(
            matches!(
                VisualRequestKey::from_entity(player, &world.templates),
                VisualRequestKey::Player { skill_id: 20, .. }
            ),
            "from_entity must resolve skill_id 20 for {doing:?} with active_cast"
        );
        bridge.advance_visuals(&world, 0.0);
        assert!(
            matches!(
                bridge
                    .get_visual(player_key)
                    .expect("player visual")
                    .request_key,
                VisualRequestKey::Player { skill_id: 20, .. }
            ),
            "bridge must resolve skill_id 20 for {doing:?} with active_cast"
        );

        world.get_mut(player_key).expect("player").active_cast = None;
        let player = world.get(player_key).expect("player");
        assert!(
            matches!(
                VisualRequestKey::from_entity(player, &world.templates),
                VisualRequestKey::Player {
                    skill_id: 0,
                    action,
                    ..
                } if action == expected_action
            ),
            "from_entity must fall back to {expected_action:?} for {doing:?} without active_cast"
        );
        bridge.advance_visuals(&world, 0.0);
        assert!(
            matches!(
                bridge
                    .get_visual(player_key)
                    .expect("player visual")
                    .request_key,
                VisualRequestKey::Player {
                    skill_id: 0,
                    action,
                    ..
                } if action == expected_action
            ),
            "bridge must fall back to {expected_action:?} for {doing:?} without active_cast"
        );
    }
}

#[test]
fn doing_21_25_and_20_22_23_24_loop_while_18_26_and_13_17_27_28_do_not() {
    for doing in [
        NpcDoing::Stall,
        NpcDoing::Special4,
        NpcDoing::Revive,
        NpcDoing::MovePos,
        NpcDoing::KnockBack,
        NpcDoing::Drag,
    ] {
        assert!(doing.is_looping_paint(), "{doing:?} must loop");
    }
    for doing in [
        NpcDoing::ManyAttack,
        NpcDoing::None2,
        NpcDoing::SpecialSkill,
        NpcDoing::RunAttack,
        NpcDoing::RunAttackMagic,
        NpcDoing::Pet,
        NpcDoing::Death,
        NpcDoing::Attack,
    ] {
        assert!(!doing.is_looping_paint(), "{doing:?} must not loop");
    }

    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, player_key) = setup_world(&vfs);
    let npc_key = spawn_wooden_dummy(&mut world, 0x2010, (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1 + 32));

    world.get_mut(npc_key).expect("npc").doing = NpcDoing::Special4;
    world.get_mut(player_key).expect("player").doing = NpcDoing::Special4;
    bridge.advance_visuals(&world, 0.0);

    let npc_dur = match &bridge.get_visual(npc_key).expect("npc visual").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert!(model.is_looping, "NormalNpc Special4 must loop");
            model
                .get_active_clip()
                .expect("npc active clip")
                .total_duration_ms()
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    };
    let player_dur = match &bridge.get_visual(player_key).expect("player visual").model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert!(paperdoll.is_looping, "PlayerPaperdoll Special4 must loop");
            paperdoll
                .current_clip_duration_ms()
                .expect("player active clip duration")
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    };

    let clip_dur = npc_dur.max(player_dur);
    assert!(clip_dur > 0.0);
    bridge.advance_visuals(&world, clip_dur + 250.0);

    match &bridge.get_visual(npc_key).expect("npc visual").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert!(model.is_looping, "NormalNpc Special4 must remain looping");
            assert!(
                !model.is_finished,
                "NormalNpc Special4 must not finish after clip duration"
            );
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }
    match &bridge.get_visual(player_key).expect("player visual").model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert!(
                paperdoll.is_looping,
                "PlayerPaperdoll Special4 must remain looping"
            );
            assert!(
                !paperdoll.body.as_ref().expect("body").is_finished,
                "PlayerPaperdoll Special4 must not finish after clip duration"
            );
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }

    // Transition PlayerPaperdoll from Special4 to JumpAttack (same CritAttack cache key).
    world.get_mut(player_key).expect("player").doing = NpcDoing::JumpAttack;
    bridge.advance_visuals(&world, 0.0);
    match &bridge.get_visual(player_key).expect("player visual").model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert!(
                !paperdoll.is_looping,
                "PlayerPaperdoll JumpAttack must revert looping override"
            );
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }
}

#[test]
fn pet_doing_28_skips_per_skill_ani_for_non_player_npc() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, _player_key) = setup_world(&vfs);
    let npc_key = spawn_wooden_dummy(&mut world, 0x2011, (ACTIVE_MPS.0 + 48, ACTIVE_MPS.1 + 48));

    {
        let npc = world.get_mut(npc_key).expect("npc");
        assert_eq!(npc.kind, NpcKind::MonsterLow);
        npc.doing = NpcDoing::Pet;
        npc.active_cast = Some(make_cast(99));
    }

    bridge.advance_visuals(&world, 0.0);
    let request_key = &bridge.get_visual(npc_key).expect("npc visual").request_key;
    assert!(
        matches!(
            request_key,
            VisualRequestKey::NormalNpc {
                action: LogicalAction::NormalStand,
                ..
            }
        ),
        "non-player Pet must stay on NormalNpc NormalStand, got {request_key:?}"
    );
}
