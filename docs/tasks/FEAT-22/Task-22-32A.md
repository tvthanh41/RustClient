# TASK-22-32A: Derive per-bone local bind poses from `offset_matrix` and unscale socket parent matrices

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Remediation — issues #1 character-select render glitches, #2 in-game paperdoll)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** TASK-22-31A (must be Completed)
- **Evidence:** [docs/evidence/3d-skinning-material-and-player-equip-sync.md](../../evidence/3d-skinning-material-and-player-equip-sync.md) — §1 (rows 1–3, displacement table), §2 (rows 1–3)

## Goal
Unmapped bones (`FL_*` cloth/hair/ribbon) use the legacy local bind `inverse(offset_matrix) * parent.offset_matrix` instead of the raw `.mesh` `m2` matrix, and socket matrices drop the parent bone's `2.54×` scale. This removes the hip ribbon and the oversized weapons.

## STOP — report back, do not improvise, if:
- A snippet below does not match the code at its anchor symbol (`MeshFile::parse`, `Model3D::evaluate_pose`).
- `f1_hd_mod001.mesh` is absent from `image.pak` while the client folder exists (report, do not skip).
- After Step 4 the real-PAK `FL_Bone01` displacement is still `>= 100` (evidence §1 expects `~55.7`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "base_transform" -- crates` lists only `mesh.rs`, `model.rs`, `tests/model_tests.rs`, `jx2-world/src/visual_validation.rs` (anything else: STOP, report).

## Steps
### Step 1 — `crates/jx2-render/src/model.rs`, symbol `mat4_mul` (add `mat4_invert` directly below it)
```rust
/// Inverts a 4x4 matrix; `None` when singular or non-finite (legacy `D3DXMatrixInverse`, represent3.dll `0x1000e6a8`).
#[allow(clippy::needless_range_loop)]
pub fn mat4_invert(m: &[[f32; 4]; 4]) -> Option<[[f32; 4]; 4]> {
    let mut a = *m;
    let mut inv = MAT4_IDENTITY;
    for col in 0..4 {
        let pivot = (col..4).max_by(|&x, &y| a[x][col].abs().total_cmp(&a[y][col].abs()))?;
        if !a[pivot][col].is_finite() || a[pivot][col].abs() < 1e-9 {
            return None;
        }
        a.swap(col, pivot);
        inv.swap(col, pivot);
        let scale = 1.0 / a[col][col];
        for c in 0..4 {
            a[col][c] *= scale;
            inv[col][c] *= scale;
        }
        for r in 0..4 {
            if r != col {
                let f = a[r][col];
                for c in 0..4 {
                    a[r][c] -= f * a[col][c];
                    inv[r][c] -= f * inv[col][c];
                }
            }
        }
    }
    inv.iter().flatten().all(|v| v.is_finite()).then_some(inv)
}
```
Export `mat4_invert` in `crates/jx2-render/src/lib.rs` (`pub use model::{ ... }`).

### Step 2 — `crates/jx2-render/src/mesh.rs`, symbols `MeshBone`, `derive_local_bind_matrices` (new)
Replace the `base_transform` field of `MeshBone` and add the function directly after the struct:

```rust
    /// Parent-relative bind pose: `inverse(offset_matrix) * parent.offset_matrix` (root: `inverse(offset_matrix)`).
    pub local_bind_matrix: [[f32; 4]; 4],
}

/// Fills `local_bind_matrix` for every bone; call after `parent_index` is resolved.
/// `.mesh` `m2` is never read by the legacy engine (represent3.dll `0x1000e2ca..0x1000e2f3`, bind `0x1000e64f..0x1000e770`).
pub fn derive_local_bind_matrices(bones: &mut [MeshBone]) {
    let offsets: Vec<[[f32; 4]; 4]> = bones.iter().map(|b| b.offset_matrix).collect();
    for bone in bones.iter_mut() {
        let Some(model_bind) = crate::model::mat4_invert(&bone.offset_matrix) else {
            bone.local_bind_matrix = crate::model::MAT4_IDENTITY;
            continue;
        };
        bone.local_bind_matrix = match bone.parent_index {
            Some(p) if p < offsets.len() => crate::model::mat4_mul(&model_bind, &offsets[p]),
            _ => model_bind,
        };
    }
}
```
Export `derive_local_bind_matrices` in `lib.rs` (`pub use mesh::{ ... }`).

### Step 3 — `crates/jx2-render/src/mesh.rs`, symbol `MeshFile::parse` (bone matrices)
Replace the matrix read (`~428-437`) and the `bones.push(MeshBone { .. })` fields; keep the `pos + 128 > bytes.len()` truncation check above:

```rust
                // `m2` (second 64-byte matrix) is skipped on purpose; docs/evidence/3d-skinning-material-and-player-equip-sync.md §1.
                let offset_matrix = read_matrix4x4(bytes, pos);
                pos += 128;

                bones.push(MeshBone {
                    name: bone_name,
                    parent_name,
                    parent_index: None, // Resolved after loop
                    kind,
                    offset_matrix,
                    local_bind_matrix: crate::model::MAT4_IDENTITY,
                });
```
After the `// Resolve parent_index for each bone` loop add `derive_local_bind_matrices(&mut bones);`.

### Step 4 — `crates/jx2-render/src/model.rs`, symbol `Model3D::evaluate_pose`
(a) In the inner `resolve_bone`, replace the three `bone.base_transform` uses (two `unwrap_or(..)` fallbacks and `mat4_mul(&bone.base_transform, &parent_anim_m)`) with `bone.local_bind_matrix`. (b) Replace the socket-loop body after `parent_anim_m` (delete `let socket_m`):

```rust
            // Legacy divides out the parent's row lengths (represent3.dll 0x1001ce94..0x1001cfc7); row 3 untouched.
            let mut parent_unscaled = parent_anim_m;
            for row in parent_unscaled.iter_mut().take(3) {
                let len = (row[0] * row[0] + row[1] * row[1] + row[2] * row[2]).sqrt();
                if len > 1e-6 {
                    row[0] /= len;
                    row[1] /= len;
                    row[2] /= len;
                }
            }
            socket_matrices.push(mat4_mul(&socket.local_matrix, &parent_unscaled));
```
Update the `SkeletalPose::socket_matrices` doc to `M_socket[s] = M_local_socket[s] * unscaled(M_anim[parent_bone])`.

Run: `cargo check -p jx2-render`
Expect: compiles.

### Step 5 — migrate remaining `base_transform` users (compile-checked by Step 6)
- `crates/jx2-world/src/visual_validation.rs` (`bone.base_transform` loop): use `bone.local_bind_matrix`; message `"non-finite local bind matrix at bone {i} [{r}][{c}]: {value}"`.
- `crates/jx2-render/tests/model_tests.rs`: mechanical rename `base_transform` → `local_bind_matrix` in `make_synthetic_mesh` and tests `unmapped_child_follows_mapped_parent`, `unmapped_grandchild_chain_follows_nearest_animated_ancestor`, `unmapped_root_chain_stays_identity`.

### Step 6 — tests (exact files)
1. `crates/jx2-render/tests/mesh_tests.rs` — add `local_bind_is_inverse_offset_times_parent_offset`: three `MeshBone`s (root `offset[3][0] = -100.0`; child `parent_index: Some(0)`, `offset[3][0] = -130.0`; third all-zero `offset_matrix`); after `derive_local_bind_matrices` assert root `[3][0] == 100.0`, child `== 30.0` (`1e-4`), third `== MAT4_IDENTITY`.
2. `crates/jx2-render/tests/model_tests.rs` — add:
   - `unmapped_bone_pose_ignores_m2_and_follows_parent`: `make_synthetic_mesh(2, false)`, `offset[3][0]` = `0.0` / `-10.0`, `derive_local_bind_matrices(&mut mesh.bones)`, clip maps only `Bone_0` (`matrices[0][3][0] = 7.0`); assert `bone_palette[1]` equals `bone_palette[0]` within `1e-4` (no `m2` field remains to leak).
   - `socket_matrix_drops_parent_scale`: `make_synthetic_mesh(1, true)`; clip `matrices[0]` = diag `2.54` (rows 0..=2), translation `[10.0, 20.0, 30.0]`; assert socket row-0..2 lengths `≈ 1.0` (`1e-4`) and `socket_matrices[0][3] ≈ [10.0, 25.0, 30.0, 1.0]`.
   - `real_pak_fl_bone01_displacement_is_small`: return with `eprintln!` when `REAL_CLIENT_DIR` is missing; `image.pak` mesh `find_entry(hash_gbk_path(r"\image\player\f1_hd_mod001.mesh"))`, clip `find_entry(0x266de36d)` + `find_clip("空手普通站立")`; for frames `0..19` set `model.elapsed_ms = f as f32 * 160.0`; with bind origin `p = mat4_invert(&offset_matrix)[3][0..3]` of `FL_Bone01` and moved `= [p,1] * bone_palette[idx]`, assert max `|moved - p| < 100.0`.

Run: `cargo test -p jx2-render --test mesh_tests --test model_tests`
Expect: all pass, 0 failed.

## Do NOT touch
- `material.rs`, `entity_pipeline.rs`, subset blend/texture logic (TASK-22-32B).
- `AnimationSetFile` parsing, `bone_map` binding, `default_bind_pose`; weapon/equipment resolution (TASK-22-33A/B).

## Done when
- [x] `FL_Bone01` (`f1_hd_mod001.mesh` + `空手普通站立.ani`) moves `< 100` units over all 19 frames (was `1117`); `MeshBone` has no `base_transform`.
- [x] Tests `local_bind_is_inverse_offset_times_parent_offset`, `unmapped_bone_pose_ignores_m2_and_follows_parent`, `socket_matrix_drops_parent_scale`, `real_pak_fl_bone01_displacement_is_small` pass (production caller: `PaperdollCharacter::update -> Model3D::evaluate_pose`, consumed by `EntityRenderPipeline` bone palette).
- [x] Scoped tests pass: `cargo test -p jx2-render --lib` and `cargo test -p jx2-render --test mesh_tests --test model_tests --test material_anim_tests --test scene_pipeline_tests`; `cargo test -p jx2-world --lib`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render --lib --test mesh_tests --test model_tests -- -D warnings`; `cargo check -p jx2-world --tests`; `cargo fmt -p jx2-render -p jx2-world -- --check`
- [x] Sweep: `git grep -n "base_transform" -- crates` returns 0 hits.
- [x] No field/state is written but never read (`local_bind_matrix` is read by `evaluate_pose` and `mesh_nonfinite_reason`).

## Log (one line per work session, maximum 5)
- 2026-12-09: Implemented `mat4_invert`, `derive_local_bind_matrices`, `local_bind_matrix` in `MeshBone`/`Model3D::evaluate_pose`, socket parent unscaling, and 4 new mesh/model tests; `review-3-1` approved.
