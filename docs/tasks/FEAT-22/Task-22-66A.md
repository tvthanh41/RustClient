# TASK-22-66A: Sanitize legacy `.mesh` non-finite UVs, normals, weights, and unreferenced NaN positions

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** None
- **Evidence:** [docs/evidence/mesh-nonfinite-vertex-sanitization.md](../../evidence/mesh-nonfinite-vertex-sanitization.md) — §1–§3 (`represent3.dll 0x1000e010..0x1000ebb2`, `022.mesh`, `f2_hd_mod027.mesh`, `f2_hd_mod028.mesh`)

## Goal
Sanitize non-finite UV, normal, bone-weight, and unreferenced-vertex position data during `MeshFile::parse` so legacy shipped meshes (`022.mesh` `Đãng Đao Khách` / `Đao Khách` and `f2_hd_mod027`/`028.mesh`) render instead of being rejected. Keep `mesh_nonfinite_reason` strict against referenced non-finite positions.

## STOP — report back, do not improvise, if:
- Any vertex index in `022.mesh` has a non-finite **referenced** `position` (evidence shows only UVs `349..351, 361..363` are `NaN`).
- Sanitizing `uv` / `normal` / `bone_weights` breaks any existing unit test in `jx2-world --test world_visual_resource_tests` that asserts rejection of a synthetic `MeshFile` constructed directly in memory (bypassing `MeshFile::parse`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `MeshFile::parse` in `crates/jx2-render/src/mesh.rs` and `mesh_nonfinite_reason` in `crates/jx2-world/src/visual_validation.rs`.

## Steps
### Step 1 — `crates/jx2-render/src/mesh.rs`, symbol `MeshFile::parse`
1. Build a `referenced: Vec<bool>` mask of length `num_vertices` from `raw_faces` / `indices` before assembling `vertices: Vec<MeshVertex>`.
2. During assembly of each `MeshVertex`:
   - Replace non-finite `uv` components with `0.0` (`[if u.is_finite() { u } else { 0.0 }, if v.is_finite() { v } else { 0.0 }]`).
   - Replace non-finite `normal` components with `[0.0, 1.0, 0.0]` if any component is `!is_finite()`.
   - Zero out non-finite `bone_weight` entries prior to normalization (defaulting to `[1.0, 0.0, 0.0, 0.0]` when sum `<= 0.0`).
   - When `!referenced[i]` and any component of `position` is `!is_finite()`, replace `position` with `[0.0, 0.0, 0.0]`. Leave referenced non-finite `position` values untouched so `mesh_nonfinite_reason` continues to reject genuinely corrupt geometry.
3. Add a brief `///` / inline comment citing `docs/evidence/mesh-nonfinite-vertex-sanitization.md` (`represent3.dll 0x1000eb08..0x1000ebb2`).

Run: `cargo test -p jx2-render --lib`
Expect: all unit tests pass, 0 failed.

### Step 2 — `crates/jx2-render/tests/mesh_tests.rs` & `crates/jx2-world/tests/world_visual_resource_tests.rs`
1. In `crates/jx2-render/tests/mesh_tests.rs`, add synthetic unit tests covering: (a) non-finite UV sanitized to `0.0`, (b) unreferenced non-finite position sanitized to `[0.0, 0.0, 0.0]`, and (c) referenced non-finite position preserved for downstream rejection.
2. In `crates/jx2-world/tests/world_visual_resource_tests.rs`, add real-PAK tests verifying `\image\enemy\022\022.mesh` (`荡刀客` with `022c.Mtl` + `022c.Ani` + `WQ022c`) and `\image\player\f2_hd_mod027.mesh` / `f2_hd_mod028.mesh` parse with 100% finite vertices and load cleanly through `NpcVisualCache::load_model` / `validate_geometry_finite`.

Run: `cargo test -p jx2-render --test mesh_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-world/src/render_bridge.rs` (owned by `TASK-22-66B`).
- `crates/jx2-world/src/visual_validation.rs` (keep strict finite guard on `MeshFile` vertices).

## Done when
- [x] `MeshFile::parse` sanitizes non-finite UVs, normals, bone weights, and unreferenced positions (`crates/jx2-render/src/mesh.rs`).
- [x] Real-PAK test verifies `荡刀客` (`022.mesh`) and `f2_hd_mod027`/`028.mesh` assemble with 0 non-finite vertices (production caller: `NpcVisualCache::load_model -> NpcVisualCache::mesh -> MeshFile::parse -> validate_geometry_finite`).
- [x] Scoped tests pass: `cargo test -p jx2-render --lib --test mesh_tests` and `cargo test -p jx2-world --test world_visual_resource_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render --lib --test mesh_tests -p jx2-world --test world_visual_resource_tests -- -D warnings` and `cargo fmt -p jx2-render -p jx2-world -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: 4 Neon — Sanitized non-finite UVs, normals, bone weights, and unreferenced positions in `MeshFile::parse` while keeping referenced non-finite positions rejected; added synthetic, in-memory guard, and real-PAK (`022.mesh`, `f2_hd_mod027`/`028.mesh`) tests and updated byte-patched normal/UV boundary tests; 106 tests passed; clippy/fmt clean.
