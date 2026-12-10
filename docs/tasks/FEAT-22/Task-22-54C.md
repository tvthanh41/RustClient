# TASK-22-54C: Render animated multi-emitter `.3e` missile and `skill_res.txt` caster/target/persist VFX

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, animated skill/missile `.3e` VFX remediation)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** TASK-22-54A (must be Completed), TASK-22-54B (must be Completed)
- **Evidence:** [docs/evidence/skill-animation-and-3e-sfx-rendering.md](../../evidence/skill-animation-and-3e-sfx-rendering.md) — §2, §3, §4, §5, §6

## Goal
Emit `skill_res.txt` caster/target/persist `.3e` effects (so `MissleID == 0` skills also render VFX) and animate multi-emitter `.3e` keyframe tracks + multi-frame `.SPR` textures for both missiles and skill effects.

## STOP — report back, do not improvise, if:
- Multi-fragment (`FLAG_TYPE_FRAME 0x10`) `.spr` files referenced by `.3e` emitters fail `SprFile::decode_frame(i)` for `i > 0` in `jx2-render`.
- `U-SFX-1` (`SFXPos` `0..=6` exact bone offset) requires bone-socket lookup inside `WorldGpuRenderer` (use deterministic vertical MPS offset tiers for `0..=6` anchored to entity position and document `TODO(U-SFX-1)` if needed).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `TASK-22-54A` (`SkillResourceEntry` SFX slots) and `TASK-22-54B` (`Effect3eFile` all-6-emitter `.spr_path` + `resolve_sfx_virtual_path`) are Completed.

## Steps
### Step 1 — `crates/jx2-world/src/world.rs` & `crates/jx2-world/src/render_bridge.rs`, symbols `ActiveSkillEffect`, `SkillEffectRenderDescriptor`, `RenderFrame::skill_effects`, `MissileRenderDescriptor`
- In `world.rs`: track active `ActiveSkillEffect { raw_sfx_path: Vec<u8>, anchor_dw_id: Option<u32>, fallback_mps: (i32, i32), pos_slot: u8, start_tick: u64, wait_ticks: u16, looping: bool, crit: bool }` spawned on cast start (`LauncherBurstSFX_1/2`), cast release (`LauncherEndSFX`), and hit (`TargetSFX`) from `SkillResourceEntry`; tick and expire one-shot effects after a bounded lifetime.
- In `render_bridge.rs`: add `elapsed_ms: f32` and `crit: bool` to `MissileRenderDescriptor` (computed from missile `age` ticks * `tick_ms`), add `SkillEffectRenderDescriptor` and `RenderFrame::skill_effects: Vec<SkillEffectRenderDescriptor>`.

### Step 2 — `crates/jx2-screens/src/world_renderer.rs`, symbols `WorldGpuRenderer::append_missile_sprites`, `append_skill_effects` *(new)*, `evaluate_3e_emitter_quads` *(new)*
- Cache parsed `Effect3eFile` by `raw_hash` and decoded `.SPR` frame metadata/textures by `(spr_hash, frame_idx)` (wrapping `frame_idx = ((elapsed_ms / frame_interval_ms) as usize) % frame_count` when multi-frame).
- Evaluate `.3e` keyframe tracks (`position`, `scale`, `color`, `alpha` interpolated at `elapsed_ms % duration_ms` when looping or clamped to `[0, duration_ms]` when one-shot) across **all** emitters with non-empty `spr_path` to emit layered `SpriteQuad`s for both `frame.missiles` and `frame.skill_effects`.

### Step 3 — `crates/jx2-world/tests/missile_presentation_tests.rs` & `crates/jx2-screens/tests/skill_vfx_gpu_tests.rs`
Test: (1) `MissleID == 0` skill (e.g. Skill 26 `金钟罩`) emits `SkillEffectRenderDescriptor` from `LauncherBurstSFX_1` and renders textured pixels; (2) multi-emitter `.3e` renders multiple emitter layers and advances animated `.SPR` frames / `.3e` tracks as `elapsed_ms` increases.

Run: `cargo test -p jx2-world --test missile_presentation_tests --test missile_simulation_tests && cargo test -p jx2-screens --test skill_vfx_gpu_tests --test world_gpu_composite_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-combat/src/cooldown.rs` and `crates/jx2-ui/**` (owned by `TASK-22-55A` / `TASK-22-55B`).

## Done when
- [x] `MissleID == 0` skills emit `LauncherBurstSFX_1/2` / `LauncherEndSFX` / `TargetSFX` descriptors and render in `WorldGpuRenderer`.
- [x] Multi-emitter `.3e` files evaluate keyframe tracks and animate multi-frame `.SPR` frames over `elapsed_ms`.
- [x] Scoped tests pass: `cargo test -p jx2-world --lib --test missile_presentation_tests --test missile_simulation_tests` and `cargo test -p jx2-screens --lib --test skill_vfx_gpu_tests --test world_gpu_composite_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-world -p jx2-screens --lib --test missile_presentation_tests --test missile_simulation_tests --test skill_vfx_gpu_tests --test world_gpu_composite_tests -- -D warnings` and `cargo fmt -p jx2-world -p jx2-screens -- --check`.
- [x] No unread field/state added (all `SkillResourceEntry` SFX fields consumed or documented `TODO(U-SFX-*)`).

## Log (one line per work session, maximum 5)
- 2026-12-10: Implemented `ActiveSkillEffect`, `SkillEffectRenderDescriptor`, `RenderFrame::skill_effects`, `MissileRenderDescriptor::{elapsed_ms, crit}`, and multi-emitter `.3e` + animated `.SPR` rendering in `WorldGpuRenderer`; `jx2-combat` 7+3 ok, `jx2-world` 11+4+6 ok, `jx2-screens` 39+6+8 ok, `jx2-app` check ok, clippy/fmt clean.
