# TASK-22-63B: Render socket-bound `.3e` effects (`RotZ -π/2`), facing yaw, Track 3 `sz` scale, and under-entity ground pass in `WorldGpuRenderer`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** [TASK-22-63A](Task-22-63A.md) (must be Completed)
- **Evidence:** [docs/evidence/skill-animation-and-3e-sfx-rendering.md](../../evidence/skill-animation-and-3e-sfx-rendering.md) — Addendum (2026-12-11) `U-SFX-1` §2–§4

## Goal
Consume `socket_world_transform`, `dir`, and `render_below_entity` in `WorldGpuRenderer` so socket-bound `.3e` meshes (such as Thông Tý Quyền `301_a`/`301_b` on `S_HL`/`S_HR`) render at hand scale and orientation, directional skills/missiles rotate with `dir`, Track 3 preserves `sz`, and `SFXPos == 0` draws underneath the entity.

## STOP — report back, do not improvise, if:
- `SceneQueue::push_vfx_mesh` / `SceneLayer::Ground` sorting prevents `render_below_entity` from drawing beneath the entity body (check `crates/jx2-render/src/scene_queue.rs`).
- `world_gpu_composite_tests.rs` exceeds 1,500 lines — do NOT append new tests there; use a dedicated `skill_vfx_socket_tests.rs` file (per `docs/05_TASK_CREATION.md` §2.7).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `TASK-22-63A` fields on `SkillEffectRenderDescriptor` are present.

## Steps
### Step 1 — `crates/jx2-screens/src/world_renderer.rs`, symbol `build_3e_world_transform` and new `build_3e_socket_world_transform`
1. Update `build_3e_world_transform` to accept `dir: u8` (`yaw = (f32::from(dir) / 64.0) * std::f32::consts::TAU`) and apply the entity/missile heading rotation on the world-space `.3e` transform.
2. Add `build_3e_socket_world_transform(socket_world: [[f32; 4]; 4], pos: [f32; 3], rot_y: f32, x_pitch: f32, scale: [f32; 3]) -> [[f32; 4]; 4]` implementing `represent3.dll 0x1001f780..0x1001f886` / `0x10070735` (`local_srt * RotZ(-FRAC_PI_2) * socket_world`, inheriting entity `scale_pct`, bone position, and bone orientation).

### Step 2 — `crates/jx2-screens/src/world_renderer.rs`, symbols `append_missile_sprites`, `append_skill_effects`, `evaluate_3e_emitter_quads`
1. Pass `missile.dir` in `append_missile_sprites` and `effect.dir`, `effect.socket_world_transform`, `effect.render_below_entity` in `append_skill_effects` into `evaluate_3e_emitter_quads`.
2. Inside `evaluate_3e_emitter_quads`:
   - When `socket_world_transform` is `Some(sock)`, use `build_3e_socket_world_transform` for 3D emitters (`1, 2, 3, 4, 6`) and project the socket origin for billboard `5`.
   - Fix `emitter_type == 3` (`~line 636`) and `emitter_type == 6` (`~line 749`) to pass `[sx, sy, sz]` (`sz = scale_xyz[2].max(0.0)`, guarded with `sz <= 0.0`) instead of `[sx, sy, sx]`.
   - When `render_below_entity` is `true`, push into `SceneLayer::Ground` (with `sort_key`) instead of `SceneLayer::WorldEntity`.

### Step 3 — NEW `crates/jx2-screens/tests/skill_vfx_socket_tests.rs`
Test:
- `build_3e_socket_world_transform` scales a `301_b`-like `type=6` mesh by the socket's `0.60` `scale_pct` and places it at the `S_HL`/`S_HR` translation (not `1.67×` unscaled above the head).
- `Thông Tý Quyền` (`SFXPos == 6`) dual descriptors emit two distinct draw calls at left/right hand socket coordinates.
- Track 3 `sz` non-uniform scaling is preserved on `type == 3` and `type == 6`, heading `dir` rotates directional missiles/effects, and `render_below_entity` emits on `SceneLayer::Ground`.

Run: `cargo test -p jx2-screens --test skill_vfx_socket_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/tests/world_gpu_composite_tests.rs` (already > 1,500 lines — read/run only, do not append).

## Done when
- [x] `build_3e_socket_world_transform` applies `RotZ(-π/2)` and `socket_world_transform` (`crates/jx2-screens/src/world_renderer.rs`).
- [x] `append_missile_sprites` passes `missile.dir`, `type == 3 | 6` use `[sx, sy, sz]`, and `render_below_entity` pushes to `SceneLayer::Ground`.
- [x] `skill_vfx_socket_tests` passes (production caller: `WorldGpuRenderer::render_world -> append_skill_effects -> evaluate_3e_emitter_quads`).
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test skill_vfx_socket_tests --test skill_vfx_3d_tests --test skill_vfx_gpu_tests --test world_gpu_composite_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test skill_vfx_socket_tests --test skill_vfx_3d_tests --test skill_vfx_gpu_tests --test world_gpu_composite_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: 4 Neon — Added `build_3e_socket_world_transform` (`RotZ -π/2`), `dir` heading yaw, Track 3 `sz` on types 3/6, `SceneLayer::Ground` for `render_below_entity`, and `skill_vfx_socket_tests`; tests 67 passed; clippy/fmt clean
- 2026-12-11: 4 Neon — fix iteration 1: force `depth_test` for `render_below_entity` ground pass + GPU occlusion readback test, test `skill_effects` `dir != 0`, derive 3D emitter `sort_key` from `world_transform`; tests 68 passed
