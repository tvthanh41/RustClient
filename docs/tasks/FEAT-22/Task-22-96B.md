# TASK-22-96B: Replace Element-Wise `mat4_lerp` with Quaternion SLERP Bone Interpolation in `model.rs`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Complexity:** `[Complexity: Medium]` (`Neon - Medium`)
- **Depends on:** [TASK-22-96A](Task-22-96A.md)
- **Evidence:** [docs/evidence/monster-model-scale-and-bone-interp-distortion.md](../../evidence/monster-model-scale-and-bone-interp-distortion.md) — §1, §3

## Goal
Eliminate mid-animation mesh collapse, diagonal shear, and weapon/bow warping (observed on `Cung Liệp` during attack-to-idle transitions) by replacing element-wise `mat4_lerp(&m_a, &m_b, t)` in `Model3D::evaluate_pose_inner` (`resolve_bone`, `crates/jx2-render/src/model.rs:379`) with inline zero-allocation TRS decomposition + shortest-arc quaternion SLERP (`quat_slerp`) + linear scale and translation interpolation.

## STOP — report back, do not improvise, if:
- Any `.ani` bone matrix triggers NaNs or non-finite outputs — guard degenerate/non-affine/reflectional inputs (`det <= 1e-6`, zero scale, non-finite, or non-affine column 3) by falling back cleanly to `mat4_lerp(a, b, t)`.
- Do **not** add `glam` or any external dependency to `crates/jx2-render/Cargo.toml` — implement inline stack-allocated `[f32; 4]` / `[[f32; 3]; 3]` helpers in `model.rs`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-render/src/model.rs` (`mat4_lerp` lines 65–75, `Model3D::evaluate_pose_inner` / `resolve_bone` lines 350–443, unit tests lines 779–842).
3. Inspect `crates/jx2-render/tests/model_tests.rs` to verify existing pose interpolation expectations (`test_synthetic_model_pose_evaluation_and_interpolation`).

## Steps
### Step 1 — `crates/jx2-render/src/model.rs` (`mat4_interp_trs`, `Model3D::evaluate_pose_inner`)
1. Implement zero-allocation Direct3D row-major `[[f32; 4]; 4]` helpers (`mat3_to_quat`, `quat_slerp`, `quat_to_mat3`) and `pub fn mat4_interp_trs(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4], t: f32) -> [[f32; 4]; 4]` in `crates/jx2-render/src/model.rs`:
   - Add fast paths at the start of `mat4_interp_trs`: `if t <= 1e-5 { return *a; }` and `if t >= 1.0 - 1e-5 { return *b; }`.
   - Guard: if `!t.is_finite()`, any entry in `a` or `b` is non-finite, `a[0..3][3]`/`b[0..3][3]` has `abs() > 1e-5`, or `(a[3][3] - 1.0).abs() > 1e-5` / `(b[3][3] - 1.0).abs() > 1e-5`, return `mat4_lerp(a, b, t)`.
   - Extract basis row lengths `s_a[i] = |a[i][0..3]|`, `s_b[i] = |b[i][0..3]|` for `i in 0..3`; if any `<= 1e-6`, return `mat4_lerp(a, b, t)`.
   - Normalize rows `r_a[i] = a[i][0..3] / s_a[i]`, `r_b[i] = b[i][0..3] / s_b[i]`. Compute 3×3 determinants `det_a`, `det_b`; if `det_a <= 1e-6 || det_b <= 1e-6`, return `mat4_lerp(a, b, t)`.
   - Convert `r_a`, `r_b` via matching Shepperd's 4-branch `mat3_to_quat` (unit quaternion `[x, y, z, w]`) and `quat_to_mat3` that are exact inverses (`quat_to_mat3(mat3_to_quat(R)) == R` for Direct3D row-major rotation matrices).
   - Shortest-arc `quat_slerp(qa, qb, t)`: compute `dot`; if `dot < 0.0`, negate `qb` and `dot`; if `dot > 0.9995`, use normalized lerp (NLERP); otherwise standard SLERP and renormalize.
   - Recompose Direct3D row-major `S * R * T`: `out[i] = [r_out[i][0] * s_out[i], r_out[i][1] * s_out[i], r_out[i][2] * s_out[i], 0.0]` for `i in 0..3` (with `s_out[i] = s_a[i] * (1.0 - t) + s_b[i] * t`), and `out[3] = [a[3][0] * (1.0 - t) + b[3][0] * t, a[3][1] * (1.0 - t) + b[3][1] * t, a[3][2] * (1.0 - t) + b[3][2] * t, 1.0]`.
2. In `Model3D::evaluate_pose_inner` (`resolve_bone`, `model.rs:379`), replace `Some(mat4_lerp(&m_a, &m_b, t))` with `Some(mat4_interp_trs(&m_a, &m_b, t))`.

### Step 2 — Unit Tests (`crates/jx2-render/src/model.rs`)
Add focused unit tests in `crates/jx2-render/src/model.rs`:
- `mat4_interp_trs_preserves_orthogonality_and_length_at_90_and_150_deg`: interpolates `0° -> 90°` and `0° -> 150°` at `t = 0.5`; asserts basis row lengths remain `1.0 ± 1e-4` and pairwise dot products remain `0.0 ± 1e-4`.
- `mat4_interp_trs_takes_shortest_arc_across_antipodal_quaternions`: verifies `-170° -> +170°` interpolates through `180°` (20° arc, not 340°).
- `mat4_interp_trs_interpolates_scale_and_translation_cleanly`: verifies scale `(1, 1, 1) -> (2, 2, 2)`, rotation `0° -> 90°`, and translation `(0, 0, 0) -> (10, 20, 30)` at `t = 0.5` yield scale `1.5`, rotation `45°`, translation `(5, 10, 15)`.
- `mat4_interp_trs_falls_back_cleanly_on_degenerate_or_reflection_matrix`: verifies zero-scale and negative-determinant (`det < 0`) inputs produce finite results matching `mat4_lerp` with zero NaNs.

Run: `cargo test -p jx2-render --lib model`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-render/Cargo.toml` (no external math crates).
- Socket row-normalization (`model.rs:431-439`) — keep legacy `represent3.dll 0x1001ce94` scale-stripping intact.
- `crates/jx2-render/src/coords.rs` (owned by `TASK-22-96A`).
- `SkeletalPose` / `PoseEvalScratch` scratch pool (`TASK-22-86A`).

## Done when
- [x] `Model3D::evaluate_pose_inner` (`resolve_bone`) uses `mat4_interp_trs` (TRS + shortest-arc quaternion SLERP) with degenerate/reflection fallback.
- [x] All 4 unit tests (90°/150° orthogonality, shortest-arc, combined TRS, degenerate/reflection fallback) pass (production caller: `Model3D::evaluate_pose_inner`).
- [x] Scoped tests pass: `cargo test -p jx2-render --lib --test model_tests --test scene_pipeline_tests --test shader_parity_tests` and `cargo test -p jx2-screens --test role_preview_tests --test world_gpu_composite_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render --lib --test model_tests --test scene_pipeline_tests --test shader_parity_tests -- -D warnings`, `cargo check -p jx2-app`, and `cargo fmt -p jx2-render -- --check`.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-14: Architect — Created task from `represent3.dll 0x10011480` orthogonal TRS composition, `model.rs:379` `mat4_lerp` audit, and `Cung Liệp` bow-warp video frames.
- 2026-12-14: 4 Neon — Implemented `mat4_interp_trs` (TRS + shortest-arc quaternion SLERP with degenerate/reflection fallback), wired `Model3D::evaluate_pose_inner`, and added 4 unit tests in `model.rs`; tests 139 passed; clippy/check/fmt clean.
- 2026-12-14: 4 Neon — fix iteration 1: added negative-dot `tr = 0` crossing check (`-110° -> -130°`) and X/Y-axis 150° Shepperd branch coverage in `model.rs` tests; tests 139 passed
