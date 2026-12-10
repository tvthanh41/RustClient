# TASK-22-52B: Wire non-looping action playback and `Corpse` start-at-end snap across NormalNpc and Player visuals

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, monster/player death animation looping remediation)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** TASK-22-52A (must be Completed)
- **Evidence:** [docs/evidence/npc-animation-loop-and-playback.md](../../evidence/npc-animation-loop-and-playback.md) — §1, §2, §3

## Goal
Propagate `LogicalAction::is_looping()` and `NpcDoing::starts_at_action_end()` across all NormalNpc and Player visual build/fast-path/cold-load paths so death and one-shot actions play once and `Corpse` holds the final frame.

## STOP — report back, do not improvise, if:
- `render_bridge_cache_tests::normal_npc_cold_load_and_fast_path_apply_resolved_speed_percent` fails for reasons unrelated to clip duration.
- Any `NormalNpc` or `PlayerPaperdoll` path constructs `Model3D` outside `visual_resources.rs`, `player_visual.rs`, or `render_bridge.rs`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `TASK-22-52A` (`LogicalAction::is_looping`, `set_looping`, `snap_to_end`) is present in `jx2-render`.

## Steps
### Step 1 — `crates/jx2-world/src/fsm.rs`, symbol `NpcDoing::starts_at_action_end` *(new)*
```rust
    /// Returns `true` when this state enters at the end of its clip (`start_progress = 1.0`).
    /// See `docs/evidence/npc-animation-loop-and-playback.md` (`m_Doing == 6` `0x004a153d..0x004a155c`).
    #[must_use]
    pub const fn starts_at_action_end(self) -> bool {
        matches!(self, Self::Corpse)
    }
```

### Step 2 — `crates/jx2-world/src/visual_resources.rs` & `crates/jx2-world/src/player_visual.rs`
- In `assemble_validated_model` and `attach_optional_parts` (`visual_resources.rs`): propagate `resolved.action.is_looping()` (or pass `action: LogicalAction`) via `model.set_looping(...)` on primary NPC `model`, each animated `weapon_model`, and `mount_model`.
- In `build_player_visual` (`player_visual.rs`): call `paperdoll.set_looping(request.action.is_looping())` after attaching parts and before `paperdoll.update(0.0)`.

### Step 3 — `crates/jx2-world/src/render_bridge.rs`, symbols `WorldRenderBridge::reconcile_active_entities`, `snap_visual_to_end` *(new)*
- Add helper `snap_visual_to_end(model: &mut EntityVisualModel)` calling `snap_to_end()` on `paperdoll` + `model` + `mount` + animated `weapons`.
- In `if instance.request_key == request_key`: if `entity.doing.starts_at_action_end()`, call `snap_visual_to_end(&mut instance.model)` (handles `Death -> Corpse`).
- In the `NormalNpc` fast path: bind `weapons` (not `weapons: _`), set `let looping = action.is_looping()`, call `candidate.set_looping(looping)`; if `!looping` (entering a new one-shot action, even when sharing a clip name like `Knockdown -> Death`), call `candidate.set_clip(...)` directly, else `set_model_clip_if_changed`; if `entity.doing.starts_at_action_end()`, call `candidate.snap_to_end()`. Apply the same to `mount_model` and animated `weapon.model`.
- In cold-load `Ok((mut instance, textures))`: if `entity.doing.starts_at_action_end()`, call `snap_visual_to_end(&mut instance.model)`.

### Step 4 — `crates/jx2-world/tests/npc_animation_loop_tests.rs` *(new test file per rule 2.7; `world_visual_animation_tests.rs` > 1,500 lines)*
Test: (1) Monster `Stand -> Death` (`S2C 0x26 cmd 8` / `NpcDoing::Death`) plays once (`is_looping == false`) and holds final pose across repeated `advance_visuals`; (2) `Corpse` cold load (`S2C 0x24 state_byte == 6`) and `Death -> Corpse` (`S2C 0x26 cmd 9`) snap immediately (`is_finished == true`); (3) Player `Death`/`Corpse` holds final frame; (4) Fallback-clip round-trip (`Stand -> Hurt -> Stand` on an NPC missing `被击01`) resumes looping `Stand` without freezing.

Run: `cargo test -p jx2-world --lib --test npc_animation_loop_tests --test render_bridge_cache_tests --test render_bridge_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-world/src/sync.rs` (owned by `TASK-22-53`).
- `crates/jx2-combat/**` or `crates/jx2-screens/**`.

## Done when
- [x] Monster and player `Death` animations play once and remain at the final frame (`is_finished == true`).
- [x] `NpcDoing::Corpse` snaps to the final frame on both cold spawn and `Death -> Corpse` transition.
- [x] Fallback one-shot -> `Stand` transitions resume looping without freezing; animated `NormalNpc` weapons follow `set_looping`.
- [x] Scoped tests pass: `cargo test -p jx2-world --lib --test npc_animation_loop_tests --test render_bridge_cache_tests --test render_bridge_tests --test world_visual_animation_tests --test world_visual_assembly_tests --test world_visual_resource_tests --test world_player_visual_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-world --lib --test npc_animation_loop_tests --test render_bridge_cache_tests --test render_bridge_tests -- -D warnings` and `cargo fmt -p jx2-world -- --check`.
- [x] Sweep: `Model3D::new(` in `crates/jx2-world/src/` has no un-configured `is_looping` site.

## Log (one line per work session, maximum 5)
- 2026-12-10: Wired `is_looping()` and `starts_at_action_end()` across `fsm.rs`, `visual_resources.rs`, `player_visual.rs`, and `render_bridge.rs`; scoped `jx2-world` tests/clippy/fmt clean and Neon review approved.
