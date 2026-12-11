# TASK-22-67C: Fix `.3e` Type-6 Z-scale, negative scale, `dir` heading yaw, Track 5 pivot, color bias, `tex_fps == 0`, and one-shot duration cap

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** [TASK-22-66B](Task-22-66B.md), [TASK-22-67B](Task-22-67B.md) (must be Completed)
- **Evidence:** [docs/evidence/skill-missile-spawn-collision-and-3e-parity.md](../../evidence/skill-missile-spawn-collision-and-3e-parity.md) — §2–§3 & [docs/evidence/skill-animation-and-3e-sfx-rendering.md](../../evidence/skill-animation-and-3e-sfx-rendering.md) Addendum (2026-12-11)

## Goal
Align `.3e` emitter math and lifetime with `represent3.dll` and `z_unpacked.exe`: fix Type-6 `[sx, sy, sx]` scale, allow negative Track-3 scales, fix heading `dir` yaw and `MoveKind == 0` non-rotation, apply Track 5 pivot, `+0x01` color bias, `flags & 0xff == 3`, `tex_fps <= 0`, and remove the premature 3s one-shot cap.

## STOP — report back, do not improvise, if:
- Real-PAK GPU render of `丐帮\306_c(六合拳法).3e` or `丐帮\302_b(霸王拳).3e` renders zero non-background pixels due to missing `.Mesh`/`.SPR` resolution in the test harness.
- `skill_vfx_3d_tests.rs` or `skill_vfx_socket_tests.rs` fails an existing assertion that hard-coded the disproved `[sx, sy, sz]` Type-6 Z-scale (`TASK-22-63B`); update that specific assertion only with a comment citing the 2026-12-11 addendum.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `EffectEmitterDef` (`crates/jx2-render/src/fx.rs`), `DEFAULT_ONE_SHOT_SKILL_EFFECT_LIFETIME_TICKS` (`crates/jx2-world/src/world.rs`), and `evaluate_3e_emitter_quads` / `build_3e_world_transform` (`crates/jx2-screens/src/world_renderer.rs`).

## Steps
### Step 1 — `crates/jx2-render/src/fx.rs`, symbols `EffectEmitterDef`, `Effect3eFile::parse`
1. Parse byte `+0x01` of each emitter header as `color_bias: i8` (`represent3.dll 0x1001271e..0x1001287d`) and add `is_bright_additive(&self) -> bool` (`(self.flags & 0xff) == 3`, `0x100202b2..0x10020395`).

Run: `cargo test -p jx2-render --test fx_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-world/src/world.rs` & `crates/jx2-world/src/render_bridge.rs`, symbols `DEFAULT_ONE_SHOT_SKILL_EFFECT_LIFETIME_TICKS`, `SkillEffectRenderDescriptor`, `collect_skill_effects`
1. Raise `DEFAULT_ONE_SHOT_SKILL_EFFECT_LIFETIME_TICKS` from `54` (`3.0s`) to `180` (`10.0s`, covering the longest `.3e` duration `8400ms` in the PAK corpus; renderer already stops at `elapsed_ms > effect.duration_ms`).
2. Propagate `rotate_by_dir: bool` and `dir` on `SkillEffectRenderDescriptor` from `ActiveSkillEffect` (`render_bridge.rs`).

Run: `cargo test -p jx2-world --test missile_presentation_tests --test persist_sfx_tests`
Expect: all tests pass, 0 failed.

### Step 3 — `crates/jx2-screens/src/world_renderer.rs`, symbols `evaluate_3e_emitter_quads`, `build_3e_world_transform`, `decode_cached_spr_frame`, `evaluate_emitter_color`
1. For `emitter_type == 6`, pass `[sx, sy, sx]` (`represent3.dll 0x10036724..0x10036738`), never `sz`.
2. Remove `.max(0.0)` clamping on Track-3 scales across emitter types `1..=6`; skip only when `sx.abs() <= 1e-6 || sy.abs() <= 1e-6 || sz.abs() <= 1e-6` (`0x10011480`).
3. Fix `build_3e_world_transform` heading `dir` yaw to match `z_unpacked.exe 0x0045d5a1..0x0045d66c` and `dir64_to_yaw_radians` (skipping heading yaw when `!rotate_by_dir` / `MoveKind == 0`).
4. Apply Track 5 3D rotation pivot (`0x100114dd..0x100115a9`) for types `1, 2`, apply `color_bias as f32 / 256.0` and `is_bright_additive` blend handling, and compute frame duration as `effect.duration_ms / frame_count` when `tex_fps <= 0.0` (`0x1001e9a8`).

### Step 4 — NEW `crates/jx2-screens/tests/skill_vfx_parity_tests.rs`
1. Add unit + real-PAK GPU render tests verifying: (a) `丐帮\306_c(六合拳法).3e` renders visible orange pixels (`R > 180, G > 70, B < 80`); (b) `丐帮\302_b(霸王拳).3e` uses `[sx, sy, sx]` without `12.5×` Z-stretch; (c) negative Track-3 scale emitters render; (d) Track 5 pivot, `tex_fps == 0`, `+0x01` color bias, and `>3000ms` duration `.3e` files work.

Run: `cargo test -p jx2-screens --test skill_vfx_parity_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/tests/world_gpu_composite_tests.rs` or `skill_vfx_gpu_tests.rs` (> 1,400 lines — run only, do not append).
- `crates/jx2-render/src/mesh.rs` or `crates/jx2-render/src/entity_pipeline.rs` (owned by `TASK-22-68A`).

## Done when
- [x] Type-6 uses `[sx, sy, sx]`, negative scales render, `dir` yaw matches legacy, Track 5 / `+0x01` / `flags & 0xff == 3` / `tex_fps <= 0` / `180`-tick cap are wired.
- [x] Real-PAK GPU test renders orange pixels for `306_c(六合拳法).3e` and non-stretched Z for `302_b(霸王拳).3e` (production caller: `WorldGpuRenderer::render_world -> compose_scene_queue -> evaluate_3e_emitter_quads`).
- [x] Scoped tests pass: `cargo test -p jx2-render --test fx_tests`, `cargo test -p jx2-world --test missile_presentation_tests --test persist_sfx_tests`, and `cargo test -p jx2-screens --test skill_vfx_parity_tests --test skill_vfx_socket_tests --test skill_vfx_3d_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render --test fx_tests -p jx2-screens --test skill_vfx_parity_tests --test skill_vfx_socket_tests --test skill_vfx_3d_tests -- -D warnings` and `cargo fmt -p jx2-render -p jx2-world -p jx2-screens -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: 4 Neon — aligned .3e Type-6 [sx, sy, sx], negative Track-3 scales, dir yaw & MoveKind==0 non-rotation, Track 5 pivot, +0x01 color_bias, flags&0xff==3 bright additive, tex_fps<=0, and 180-tick one-shot cap; tests 33 passed; clippy/fmt clean
- 2026-12-11: 4 Neon — fix iteration 1: set emit0 tex_fps in skill_vfx_gpu_tests.rs, moved zero-scale guards per emitter type, preserved emitter.blend_mode() on flags&0xff==3 MODULATE2X; tests 187 passed; clippy/fmt clean
