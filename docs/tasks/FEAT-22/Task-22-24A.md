# TASK-22-24A: Fix `MaterialFile::parse` bogus length check, unmapped child-bone skinning (`FL_Bone*`), and raise `MAX_BONES_PER_PALETTE` to `192`

- **Status:** `[ ]` Planned
- **Severity:** `CRITICAL`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Client Playtest Remediation — Issue 1, Layer A)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** `TASK-22-22-01` (must be Completed)
- **Evidence:** [docs/evidence/role-select-wire-and-3d-preview.md](../../evidence/role-select-wire-and-3d-preview.md) — Addendum (2026-12-08) §§1, 4; [docs/evidence/npc-actions-weapons-mounts-audit.md](../../evidence/npc-actions-weapons-mounts-audit.md) — §2.3 (171-bone NPC ceiling)

## Goal
Fix three foundational `jx2-render` data/skinning defects so modern/coat `.mtl` files parse cleanly instead of failing back to white, unmapped `FL_Bone*` cloth/ribbon bones evaluate through their parent chain instead of creating diagonal vertex spikes, and 65–171-bone player/NPC meshes no longer overflow the GPU bone palette.

## STOP — report back, do not improvise, if:
- Any real `.mtl` file in `D:\Games\Volam\Client-2021-Offline-Original\data\` fails to parse after removing the `bytes.len() < total_length` rejection due to an unrecognized subset/stage op ID.
- Increasing `MAX_BONES_PER_PALETTE` from `64` (`4096` B) to `192` (`12,288` B) exceeds wgpu's minimum `max_uniform_buffer_binding_size` (`16,384` B — `12,288` B is well within spec).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-render/src/material.rs` (`MaterialFile::parse`), `crates/jx2-render/src/model.rs` (`Model3D::evaluate_skeletal_pose`), `crates/jx2-render/src/entity_pipeline.rs` (`MAX_BONES_PER_PALETTE`, `BonePaletteUniform`), and `crates/jx2-render/src/shaders/skinned_mesh.wgsl`.

## Steps
### Step 1 — `crates/jx2-render/src/material.rs`, remove bogus `bytes.len() < total_length` check in `MaterialFile::parse`
1. In `MaterialFile::parse` (`~line 175-184`), stop rejecting files when `bytes.len() < total_length` (the header field at `bytes[4..8]` holds an in-memory block size such as `2320`/`4632` on real `380`/`744`-byte modern `.mtl` files). Rely on the existing per-subset/per-stage bounds checks (`cur + ... > bytes.len()`).
2. Add a helper method `pub fn has_opacity_stage(&self) -> bool` on `MaterialSubset` returning `true` when any stage has `map_type.eq_ignore_ascii_case("*MAP_OPACITY")` and `!texture_filename.is_empty()` (for `TASK-22-24B`).

Run: `cargo test -p jx2-render --lib --test material_anim_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-render/src/model.rs`, evaluate unmapped bones via parent animated chain
1. In `Model3D::evaluate_skeletal_pose` (`~line 235-251`), compute each bone's model-space animated matrix `anim_matrices[i]` in two steps (with cycle-safe memoized recursion over `bone.parent_index`):
   - If `self.bone_map.get(i)` is `Some(Some(track_idx))`, sample `mat4_lerp(&m_a, &m_b, t)` directly from the `.ani` clip.
   - Otherwise (unmapped secondary bone such as `FL_Bone*`): if `bone.parent_index` resolves to an ancestor that has an animated track, compute `mat4_mul(&bone.base_transform, &parent_anim_m)` (row-vector convention: local transform followed by parent model-space matrix); if no ancestor is animated, emit `MAT4_IDENTITY` for `final_m` directly (bind pose, matching `default_bind_pose`) instead of `offset_matrix * local_base_transform`.
2. Reuse the resolved `anim_matrices` for socket evaluation (`~line 254-279`) so sockets on unmapped bones also inherit their parent's animated transform.

Run: `cargo test -p jx2-render --lib --test model_tests`
Expect: all tests pass, 0 failed.

### Step 3 — `crates/jx2-render/src/{entity_pipeline.rs, shaders/skinned_mesh.wgsl}`, raise `MAX_BONES_PER_PALETTE` to `192` and clamp shader bone indices
1. Change `pub const MAX_BONES_PER_PALETTE: usize = 192;` in `crates/jx2-render/src/entity_pipeline.rs` and `bones: array<mat4x4<f32>, 192>,` in `crates/jx2-render/src/shaders/skinned_mesh.wgsl`, and clamp bone indices with `min(idx, 191u)` in `skinned_mesh.wgsl` before indexing `bones[...]`.
2. Add regression tests in `crates/jx2-render/tests/material_anim_tests.rs` and `crates/jx2-render/tests/model_tests.rs` verifying:
   - A synthetic `.mtl` with `total_length = 2320` and `len = 380` parses cleanly with its diffuse stage intact.
   - An unmapped child bone (`FL_Bone03` parented to an animated `Bip01 R Thigh`) inherits parent animation rather than collapsing to `offset_matrix * local_base_transform`; an unmapped root bone stays in bind pose (`MAT4_IDENTITY`).
   - `BonePaletteUniform::from_pose` preserves bone indices `64`..`170` (no truncation at 64 or 128).

Run: `cargo test -p jx2-render --lib --test material_anim_tests --test model_tests --test mesh_tests --test scene_pipeline_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- Per-subset multi-texture rendering and `RolePreviewRenderer` yaw/loading (owned by `TASK-22-24B`)

## Done when
- [ ] `MaterialFile::parse` accepts valid `.mtl` files where `bytes[4..8] > bytes.len()` (e.g. `2320` vs `380` bytes) while still rejecting truncated subsets/stages
- [ ] `Model3D::evaluate_skeletal_pose` propagates parent model-space transforms to unmapped child bones (`FL_Bone*`) and keeps unmapped root bones in bind pose (`MAT4_IDENTITY`)
- [ ] `MAX_BONES_PER_PALETTE == 192` in both `entity_pipeline.rs` and `skinned_mesh.wgsl` with `min(idx, 191u)` WGSL clamp
- [ ] Scoped tests pass: `cargo test -p jx2-render --lib --test material_anim_tests --test model_tests --test mesh_tests --test scene_pipeline_tests`
- [ ] Scoped lint & format clean: `cargo clippy -p jx2-render --lib --test material_anim_tests --test model_tests --test mesh_tests --test scene_pipeline_tests -- -D warnings`; `cargo fmt -p jx2-render -- --check`
- [ ] No field/state is written but never read

## Log (one line per work session, maximum 5)
