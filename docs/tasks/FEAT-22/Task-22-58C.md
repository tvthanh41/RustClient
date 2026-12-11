# TASK-22-58C: Render 3D .3e emitter types 1..=6 (.Mesh/.Ani, XZ ground rings, spheres/cylinders), +0x84 blend/depth flags, and tex_fps timing

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, `U-SFX-2` resolution: 3D `.3e` emitter geometry & blend parity)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 5h — stop and re-plan before exceeding 7h
- **Depends on:** TASK-22-58B (must be Completed)
- **Evidence:** [docs/evidence/skill-animation-and-3e-sfx-rendering.md](../../evidence/skill-animation-and-3e-sfx-rendering.md) — §3, Addendum (2026-12-10), Addendum (2026-12-11) §3

## Goal
Render all 6 `.3e` emitter types (`1` XZ ground quad, `2` vertical quad, `3` sphere, `4` cylinder, `5` billboard, `6` 3D `.Mesh`+`.Ani`) with `represent3.dll` transforms, `+0x84` blend/depth flags, and `+0x88`/`+0x8c` `tex_fps`/`tex_loop` SPR timing so `Tuý Quyền` (`308_a`/`308_a2`), `Túy Điệp` (`307_a/b`), `Thông Tý Quyền` (`301_a/b`), and `Kim Chung Tráo` (`003_a/b`) render properly.

## STOP — report back, do not improvise, if:
- Any `.Mesh` or `.Ani` referenced by `type=6` skill `.3e` files fails `Model3D` / `AniClip` parsing due to an unimplemented mesh/ani binary variant.
- Depth-disabled (`(flags >> 16) & 0xff == 1`) 3D mesh draws require adding a new pipeline variant that conflicts with `SceneQueue` sorting.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `EffectEmitterDef` (`crates/jx2-render/src/fx.rs`) already parses `+0x44` `spr_path`, `+0x90` `mesh_path`, and `+0x130` `ani_path`.

## Steps
### Step 1 — `crates/jx2-render/src/fx.rs`, symbols `EffectEmitterDef`, `Effect3eFile::parse`
1. Parse `+0x3c` (`seg_u: u32`), `+0x40` (`seg_v: u32`), `+0x88` (`tex_fps: f32`), and `+0x8c` (`tex_loop: u32`) from emitter definitions `1..=6` (`0x10012b18..0x10012cf8`).
2. Add `blend_mode(&self) -> BlendMode` (`(self.flags >> 8) & 0xff == 0` -> `AlphaBlend`, else `Additive`, `0x100202a0`) and `depth_test_enabled(&self) -> bool` (`(self.flags >> 16) & 0xff != 1`).

Run: `cargo test -p jx2-render --lib`
Expect: lib tests pass.

### Step 2 — `crates/jx2-render/src/entity_pipeline.rs` & `crates/jx2-render/src/scene.rs`, symbols `SceneMeshItem`, `EntityRenderPipeline::render_scene_queue`
Support optional `depth_test: bool` (default `true`) on `SceneMeshItem` / `SceneSpriteItem` (or render `depth_test == false` items in a post-pass with depth-compare `Always` and `depth_write = false` so `flags = 0x10101` overlay emitters render on top without occluding entities).

Run: `cargo test -p jx2-render --lib --test scene_pipeline_tests`
Expect: all tests pass.

### Step 3 — `crates/jx2-screens/src/world_renderer.rs`, symbols `WorldGpuRenderer`, `evaluate_3e_emitter_quads`, `decode_cached_spr_frame`
1. Add `.Mesh`/`.Ani` caches and unit primitive mesh builders (`type=1` XZ ground quad rotated `+π/2`, `type=2` XY vertical quad, `type=3` sphere, `type=4` cylinder).
2. Render `type=6` emitters as 3D `SceneItem::Mesh` using `mesh_path` + optional `ani_path` (evaluated at `track_time_ms`), `.SPR` frame texture, world transform `translate(world_pos + base_offset + pos_delta) * rot_y(track1) * scale(sx, sy, sx)` (`0x100366ad`), color tint, and `emitter.blend_mode()` / `depth_test_enabled()`.
3. Render `type=1..=4` via 3D `SceneItem::Mesh` projected by `view_proj` (applying `base_size * 0.5 * scale_xyz` for `1, 2` and Track 1 Y-spin), and `type=5` via `SceneItem::Sprite` with `emitter.blend_mode()`.
4. Fix `decode_cached_spr_frame` to advance frames using `emitter.tex_fps` (`+0x88`, fallback `18.0` if `<= 0.0`) and `emitter.tex_loop` (`+0x8c`) instead of `spr.interval() * 55.56ms`, and remove the `scale_xyz[0] <= 0.0 || scale_xyz[1] <= 0.0` cull when other 3D axes are active.

### Step 4 — `crates/jx2-screens/tests/skill_vfx_3d_tests.rs` *(new)*
Real-PAK headless GPU tests verifying: (a) `308_a2(醉拳).3e` expands a red XZ ground circle in radius from `t=50ms` to `t=250ms` and fades out by `t=450ms`; (b) `308_a(醉拳).3e` (`type=6` + `type=2`), `307_a`/`307_b` (`100%` `type=6` butterflies), `301_b` (`type=6` spheres), and `003_b` (ground rings + golden bell `type=6`) render non-empty textured pixels; (c) `+0x84` `AlphaBlend` vs `Additive` and `tex_fps` frame advancement.

Run: `cargo test -p jx2-screens --test skill_vfx_3d_tests --test skill_vfx_gpu_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-world/**` (`TASK-22-58A/58B/60A`), `crates/jx2-screens/src/host/skill_screen.rs` (`TASK-22-59B`).

## Done when
- [x] `.3e` emitters `1..=6` render with 3D geometry/meshes, Track 1 Y-rotation, `+0x84` blend/depth flags, and `tex_fps`/`tex_loop` SPR timing.
- [x] `skill_vfx_3d_tests` passes for `308_a`/`308_a2`, `307_a/b`, `301_b`, and `003_b` (caller: `WorldGpuRenderer::render_world -> evaluate_3e_emitter_quads -> EntityRenderPipeline::render_scene_queue`).
- [x] Scoped tests pass: `cargo test -p jx2-render --lib --test scene_pipeline_tests` and `cargo test -p jx2-screens --lib --test skill_vfx_3d_tests --test skill_vfx_gpu_tests --test world_gpu_composite_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render -p jx2-screens --lib --test scene_pipeline_tests --test skill_vfx_3d_tests --test skill_vfx_gpu_tests -- -D warnings` and `cargo fmt -p jx2-render -p jx2-screens -- --check`.
- [x] Sweep: `TODO(U-SFX-2)` resolved in `crates/jx2-screens/` and `crates/jx2-render/`.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: Completed and reviewed (1 fix iteration); scoped tests, clippy, and fmt passed.
