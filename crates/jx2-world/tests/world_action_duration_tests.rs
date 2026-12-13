//! `TASK-11-06-04`: deterministic FSM duration metadata integration.
//!
//! Real-asset fixtures fail clearly when unavailable: no silent skip. No GPU
//! device and no renderer clock participate in any assertion below; the only
//! renderer calls are explicit `advance_model` cadence probes that must not
//! move FSM timing.
//!
//! Independent expectations were recorded from the real PakFirst VFS
//! (`settings_c.pak`, `settings.pak`, `image.pak`) on `2026-11-12` and are
//! checked-in constants. They are never derived from the duration code under
//! test: the tick expectation is expressed from the domain rule
//! "18 ticks per second" over a recorded millisecond duration.

use std::path::Path;

use jx2_render::LogicalAction;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    advance_model, clip_metadata_from_clip, load_npc_registry, ticks_from_clip_metadata, EntityKey,
    NpcCommand, NpcDoing, NpcTemplateTable, NpcVisualCache, VisualClipMetadata, WorldState,
    DEFAULT_UNLINKED_ACTION_FRAMES,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

/// Wasp enemy (`大黄蜂`, template 6, `\image\enemy\002\002a.Ani`).
const WASP: &str = "大黄蜂";
/// Independently recorded wasp `CritAttack` clip (`攻击01`):
/// 9 frames x 155.55556 ms = 1400 ms, speed 100. `1400 * 18 / 1000 = 25.2`
/// rounds up to **26** simulation ticks.
const WASP_CRIT_CLIP: &str = "攻击01";
const WASP_CRIT_FRAMES: u32 = 9;
const WASP_CRIT_INTERVAL_MS: f32 = 155.55556;
const WASP_CRIT_DURATION_MS: f32 = 1400.0;
const WASP_CRIT_TICKS: u16 = 26;
/// Independently recorded wasp `NormalStand` clip (`站立01`): 1500 ms -> 27 ticks.
const WASP_STAND_DURATION_MS: f32 = 1500.0;
const WASP_STAND_TICKS: u16 = 27;
/// Independently recorded wasp `Hurt` clip (`被击01`): 1050 ms -> 19 ticks.
const WASP_HURT_DURATION_MS: f32 = 1050.0;

/// Iron Armour enemy (`铁甲`, `\image\enemy\007\007a.Ani`).
const IRON: &str = "铁甲";
/// Independently recorded `CritAttack` clip (`攻击01`): 1500 ms -> 27 ticks.
/// Different from the wasp's 1400 ms, so an identity change is observable.
const IRON_CRIT_DURATION_MS: f32 = 1500.0;
const IRON_CRIT_TICKS: u16 = 27;

const EPS_MS: f32 = 0.5;

/// Domain rule: one simulated second is 18 ticks; a frame budget never drops
/// below one tick.
fn expected_ticks(duration_ms: f32) -> u16 {
    (duration_ms * 18.0 / 1000.0).ceil().max(1.0) as u16
}

fn real_vfs() -> VirtualFileSystem {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-11-06-04: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-11-06-04: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-11-06-04: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    vfs
}

/// Collects immutable clip metadata for real actions of one display type.
///
/// Every requested action must resolve: a missing real asset is a fixture
/// failure, never a silent skip.
fn collect_metadata(
    vfs: &VirtualFileSystem,
    registry: &jx2_render::NpcResRegistry,
    cache: &mut NpcVisualCache,
    display_type: &str,
    actions: &[LogicalAction],
) -> Vec<VisualClipMetadata> {
    let mut out = Vec::new();
    for &action in actions {
        let validated = cache
            .load_model(vfs, registry, display_type, action)
            .unwrap_or_else(|e| {
                panic!("TASK-11-06-04: {display_type} {action:?} must resolve: {e}")
            });
        let clip = validated
            .model
            .get_active_clip()
            .unwrap_or_else(|| panic!("TASK-11-06-04: {display_type} {action:?} has no clip"));
        let meta = clip_metadata_from_clip(action, clip, validated.resolved.speed_percent)
            .unwrap_or_else(|| {
                panic!("TASK-11-06-04: {display_type} {action:?} clip has no verified timing")
            });
        out.push(meta);
    }
    out
}

fn spawn(world: &mut WorldState, dw_id: u32, template_id: u16) -> EntityKey {
    world
        .spawn_from_setting_idx(
            dw_id,
            (u32::from(template_id) << 16) | 1,
            Some((100_000, 100_000)),
        )
        .unwrap_or_else(|e| panic!("TASK-11-06-04: spawn {dw_id} failed: {e}"))
}

fn world_with_real_templates() -> WorldState {
    let vfs = real_vfs();
    let templates = NpcTemplateTable::from_vfs(&vfs).expect("TASK-11-06-04: npcs.txt");
    assert!(
        templates.len() > 6,
        "TASK-11-06-04: npcs.txt unexpectedly small ({})",
        templates.len()
    );
    WorldState::new(templates)
}

#[test]
fn action_durations_do_not_depend_on_render_frequency() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("TASK-11-06-04: registry");
    let mut cache = NpcVisualCache::new();
    let clips = collect_metadata(
        &vfs,
        &registry,
        &mut cache,
        WASP,
        &[LogicalAction::CritAttack, LogicalAction::NormalStand],
    );

    // The metadata itself matches the independently recorded real clip facts.
    let crit = clips
        .iter()
        .find(|c| c.action == LogicalAction::CritAttack)
        .expect("CritAttack metadata");
    assert_eq!(crit.clip_name, WASP_CRIT_CLIP);
    assert_eq!(crit.num_frames, WASP_CRIT_FRAMES);
    assert!((crit.frame_interval_ms - WASP_CRIT_INTERVAL_MS).abs() <= 0.01);
    assert!((crit.total_duration_ms - WASP_CRIT_DURATION_MS).abs() <= EPS_MS);
    assert_eq!(ticks_from_clip_metadata(crit), Some(WASP_CRIT_TICKS));
    assert_eq!(WASP_CRIT_TICKS, expected_ticks(WASP_CRIT_DURATION_MS));
    let stand = clips
        .iter()
        .find(|c| c.action == LogicalAction::NormalStand)
        .expect("NormalStand metadata");
    assert!((stand.total_duration_ms - WASP_STAND_DURATION_MS).abs() <= EPS_MS);
    assert_eq!(ticks_from_clip_metadata(stand), Some(WASP_STAND_TICKS));
    assert_eq!(WASP_STAND_TICKS, expected_ticks(WASP_STAND_DURATION_MS));
    assert_ne!(WASP_CRIT_TICKS, DEFAULT_UNLINKED_ACTION_FRAMES);

    // Two identical entities; only one is "rendered", at an arbitrary cadence.
    let mut world = world_with_real_templates();
    let unrendered = spawn(&mut world, 0x4001, 6);
    let rendered = spawn(&mut world, 0x4002, 6);
    for key in [unrendered, rendered] {
        let prep = world
            .prepare_action_durations(key, &clips)
            .expect("TASK-11-06-04: entity exists");
        // `NormalStand` covers 4 states (None/Stand/Stall/Pet); `CritAttack`
        // covers the 5 special-attack states.
        assert_eq!(prep.prepared_states, 4 + 5);
        assert_eq!(
            prep.unresolved_states,
            jx2_world::NPC_DOING_STATE_COUNT - prep.prepared_states
        );
    }

    for key in [unrendered, rendered] {
        assert!(world
            .send_command(
                key,
                NpcCommand::Action {
                    doing: NpcDoing::Special1,
                    frames: None,
                },
            )
            .expect("command accepted"));
        assert_eq!(
            world.get(key).unwrap().total_frames,
            u32::from(WASP_CRIT_TICKS)
        );
    }

    let mut model = cache
        .load_model(&vfs, &registry, WASP, LogicalAction::CritAttack)
        .expect("wasp crit model")
        .model;

    for tick in 0..u32::from(WASP_CRIT_TICKS) {
        world.step_entity_fsm(unrendered).unwrap();
        // Renderer cadence: three 33 ms advances per simulation tick.
        for _ in 0..3 {
            advance_model(&mut model, 33.0);
        }
        world.step_entity_fsm(rendered).unwrap();

        let a = world.get(unrendered).unwrap();
        let b = world.get(rendered).unwrap();
        assert_eq!(a.cur_frame, b.cur_frame, "tick {tick}");
        assert_eq!(a.total_frames, b.total_frames, "tick {tick}");

        let completed = tick + 1 == u32::from(WASP_CRIT_TICKS);
        if completed {
            // Independently expected completion tick: 26, not the 18-tick fallback.
            assert_eq!(a.doing, NpcDoing::Stand, "unrendered completion");
            assert_eq!(b.doing, NpcDoing::Stand, "rendered completion");
        } else {
            assert_eq!(a.doing, NpcDoing::Special1, "tick {tick} still casting");
            assert_eq!(b.doing, NpcDoing::Special1, "tick {tick} still casting");
        }
    }

    // Advancing the visual clock past the whole clip changes no FSM fact.
    advance_model(&mut model, 10_000.0);
    assert_eq!(world.get(unrendered).unwrap().doing, NpcDoing::Stand);
    assert_eq!(world.get(unrendered).unwrap().total_frames, 0);
    assert_eq!(world.duration_fallback_count(0x4001), Some(0));
}

#[test]
fn explicit_and_missing_action_duration_precedence() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("TASK-11-06-04: registry");
    let mut cache = NpcVisualCache::new();
    let clips = collect_metadata(
        &vfs,
        &registry,
        &mut cache,
        WASP,
        &[LogicalAction::CritAttack, LogicalAction::Hurt],
    );
    let hurt = clips
        .iter()
        .find(|c| c.action == LogicalAction::Hurt)
        .expect("Hurt metadata");
    assert!((hurt.total_duration_ms - WASP_HURT_DURATION_MS).abs() <= EPS_MS);

    let mut world = world_with_real_templates();
    let prepared = spawn(&mut world, 0x4101, 6);
    let unprepared = spawn(&mut world, 0x4102, 6);
    world
        .prepare_action_durations(prepared, &clips)
        .expect("prepared entity");

    // (1) Explicit values always win over prepared metadata.
    assert!(world
        .send_command(
            prepared,
            NpcCommand::Action {
                doing: NpcDoing::Special1,
                frames: Some(0x36),
            },
        )
        .unwrap());
    assert_eq!(world.get(prepared).unwrap().total_frames, 0x36);
    assert!(world
        .send_command(
            prepared,
            NpcCommand::Action {
                doing: NpcDoing::Special1,
                frames: Some(0),
            },
        )
        .unwrap());
    assert_eq!(
        world.get(prepared).unwrap().total_frames,
        0,
        "explicit zero keeps its meaning"
    );

    // (2) Full-width command-10 Hurt duration is never narrowed or replaced.
    assert!(world
        .send_command(prepared, NpcCommand::Hurt { frames: 0x1_0000 })
        .unwrap());
    assert_eq!(world.get(prepared).unwrap().total_frames, 0x1_0000);
    assert!(world
        .send_command(prepared, NpcCommand::Hurt { frames: 0 })
        .unwrap());
    assert_eq!(
        world.get(prepared).unwrap().total_frames,
        1,
        "Hurt keeps its `max(1)` floor"
    );

    // Leave the Hurt stagger (one tick of its documented `max(1)` floor) so the
    // state guard admits the next voluntary action.
    assert_eq!(world.get(prepared).unwrap().doing, NpcDoing::Hurt);
    world.step_entity_fsm(prepared).unwrap();
    assert_eq!(world.get(prepared).unwrap().doing, NpcDoing::Stand);

    // (3) Prepared metadata fills a `None` duration.
    assert!(world
        .send_command(
            prepared,
            NpcCommand::Action {
                doing: NpcDoing::Special2,
                frames: None,
            },
        )
        .unwrap());
    assert_eq!(
        world.get(prepared).unwrap().total_frames,
        u32::from(WASP_CRIT_TICKS)
    );
    assert_eq!(
        world.duration_fallback_count(0x4101),
        Some(0),
        "metadata path is not counted as a fallback"
    );

    // (4) Missing metadata uses the tracked fallback and counts it, twice.
    for expected in 1..=2u32 {
        assert!(world
            .send_command(
                unprepared,
                NpcCommand::Action {
                    doing: NpcDoing::Special3,
                    frames: None,
                },
            )
            .unwrap());
        assert_eq!(
            world.get(unprepared).unwrap().total_frames,
            u32::from(DEFAULT_UNLINKED_ACTION_FRAMES)
        );
        assert_eq!(world.duration_fallback_count(0x4102), Some(expected));
    }
}

#[test]
fn initial_spawn_and_identity_change_refresh_duration_metadata() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("TASK-11-06-04: registry");
    let mut cache = NpcVisualCache::new();
    let wasp_clips = collect_metadata(
        &vfs,
        &registry,
        &mut cache,
        WASP,
        &[LogicalAction::CritAttack],
    );
    let iron_clips = collect_metadata(
        &vfs,
        &registry,
        &mut cache,
        IRON,
        &[LogicalAction::CritAttack],
    );
    assert!((iron_clips[0].total_duration_ms - IRON_CRIT_DURATION_MS).abs() <= EPS_MS);
    assert_eq!(
        ticks_from_clip_metadata(&iron_clips[0]),
        Some(IRON_CRIT_TICKS)
    );
    assert_ne!(IRON_CRIT_TICKS, WASP_CRIT_TICKS);

    let mut world = world_with_real_templates();
    // Initial spawn path, then preparation before any command application.
    let key = spawn(&mut world, 0x4201, 6);
    assert!(world.prepare_action_durations(key, &wasp_clips).is_some());
    assert!(world
        .send_command(
            key,
            NpcCommand::Action {
                doing: NpcDoing::Special4,
                frames: None,
            },
        )
        .unwrap());
    assert_eq!(
        world.get(key).unwrap().total_frames,
        u32::from(WASP_CRIT_TICKS)
    );

    // Identity change while the command is running: the active command keeps
    // the budget it started with (preparation never rewrites live timing).
    world
        .prepare_action_durations(key, &iron_clips)
        .expect("identity change preparation");
    assert_eq!(
        world.get(key).unwrap().total_frames,
        u32::from(WASP_CRIT_TICKS),
        "running command keeps its original budget"
    );
    for _ in 0..u32::from(WASP_CRIT_TICKS) {
        world.step_entity_fsm(key).unwrap();
    }
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Stand);

    // A cleared identity (no prepared resource facts) falls back, and the next
    // command after re-preparation consumes the new metadata without any scene
    // collection or rendering.
    // An identity with no usable resource facts is prepared with an empty set
    // (the same call the bridge uses on identity change).
    world.get_mut(key).unwrap().prepare_action_durations(&[]);
    assert!(world
        .send_command(
            key,
            NpcCommand::Action {
                doing: NpcDoing::Special1,
                frames: None,
            },
        )
        .unwrap());
    assert_eq!(
        world.get(key).unwrap().total_frames,
        u32::from(DEFAULT_UNLINKED_ACTION_FRAMES)
    );
    assert_eq!(world.duration_fallback_count(0x4201), Some(1));

    world
        .prepare_action_durations(key, &iron_clips)
        .expect("re-preparation");
    assert!(world
        .send_command(
            key,
            NpcCommand::Action {
                doing: NpcDoing::Special1,
                frames: None,
            },
        )
        .unwrap());
    assert_eq!(
        world.get(key).unwrap().total_frames,
        u32::from(IRON_CRIT_TICKS)
    );
    assert_eq!(
        world.duration_fallback_count(0x4201),
        Some(1),
        "the new command is metadata-derived, not a fallback"
    );
}
