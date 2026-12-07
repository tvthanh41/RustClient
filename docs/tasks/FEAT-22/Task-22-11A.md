# TASK-22-11A: Add row-indexed `NpcResRegistry` lookup, viewport-scoped `EntityRenderPipeline`, and WGSL preview camera math

- **Status:** `[x]` Completed
- **Severity:** `CRITICAL`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Audit Track 3 `T3-03`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** `TASK-22-10` (must be Completed)
- **Evidence:** [docs/evidence/role-select-wire-and-3d-preview.md](../../evidence/role-select-wire-and-3d-preview.md) — §4 and Addendum §3 (`NpcRes` row numbering `z_unpacked.exe VA 0x0065e700`)

## Goal
Expose row-indexed player part lookup on `NpcResRegistry`, viewport/scissor-scoped model rendering on `EntityRenderPipeline`, and column-major WGSL preview camera helpers in `jx2-render`, unblocking `RolePreviewRenderer` (`TASK-22-11B`) and F3 paperdoll (`TASK-22-22B`).

## STOP — report back, do not improvise, if:
- `crates/jx2-render/src/shaders/skinned_mesh.wgsl` matrix multiplication order (`scene.view_proj * (model_uniforms.world_transform * pos)`) has changed.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-render/src/{npcres.rs, entity_pipeline.rs, lib.rs}` and `crates/jx2-render/src/shaders/skinned_mesh.wgsl` (`~lines 95-105`).

## Steps
### Step 1 — `crates/jx2-render/src/npcres.rs`, store row-ordered part entries & add `resolve_player_part_by_row`
1. In `NpcResRegistry::parse_part_table`: in addition to the existing `HashMap<(String, String), (String, String)>`, store row-ordered `Vec<(String, String)>` (`mesh_file, mtl_file`) keyed by table filename (preserving exact 0-based `TabDocument` data row order, where row `0` = `KTabFile` row `2`).
2. Add `pub fn resolve_player_part_by_row(&self, body_type: u8, part_kind: PlayerPartKind, row_id: u16) -> Option<PartMeshRef>`:
   - Return `None` if `row_id == 0xFFFF` (`z_unpacked.exe VA 0x0065e797`).
   - Map `body_type` (`0..=3` -> `标准男`/`魁梧男`/`性感女`/`娇小女`) and `part_kind` (`Head`/`Body`/`Leg` -> `主角头部.txt`/`主角躯体.txt`/`主角下身.txt`) to the table filename and index directly by `row_id as usize` (1:1 with `KTabFile` `part_id + 2`).

### Step 2 — `crates/jx2-render/src/{entity_pipeline.rs, lib.rs}`, viewport/scissor pass & column-major preview camera math
1. Add `pub fn render_models_in_viewport(...)` on `EntityRenderPipeline` accepting `viewport: Option<[f32; 4]>` (`[x, y, w, h]`) and `scissor: Option<[u32; 4]>` (`[x, y, w, h]`) and `clear_color: Option<wgpu::Color>` (calling `rpass.set_viewport(x, y, w, h, 0.0, 1.0)` and `rpass.set_scissor_rect(...)` when `Some`, while existing `render_models_and_trail` stays unchanged).
2. Add and re-export column-major WGSL preview math helpers:
   - `pub fn build_preview_view_proj(eye: [f32; 3], target: [f32; 3], aspect: f32, fov_y_rad: f32, near: f32, far: f32) -> [[f32; 4]; 4]` (left-handed perspective, `z` in `[0, 1]` for `wgpu`, column-major where `m[col][row]` matches `skinned_mesh.wgsl`).
   - `pub fn build_preview_world_transform(yaw_rad: f32, scale: f32, offset_y: f32) -> [[f32; 4]; 4]` (column-major Y-rotation + uniform scale + Y translation).

### Step 3 — `crates/jx2-render/tests/npcres_tests.rs`, add row-index & camera math tests
Add tests verifying:
- `resolve_player_part_by_row(0, Head, 0)` returns row 0 (`m2_hd_mod001.mesh`, `m2_hd_mod001a.mtl`), `row_id = 0xFFFF` returns `None`.
- `build_preview_view_proj([0.0, 200.0, -400.0], [0.0, 130.0, 0.0], 1.0, 45f32.to_radians(), 10.0, 5000.0)` projects `[0.0, 130.0, 0.0, 1.0]` to NDC `(0.0, 0.0, z in 0..1)` under column-major matrix-vector multiplication (`skinned_mesh.wgsl` convention).

Run: `cargo test -p jx2-render --lib --test npcres_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/` (owned by `TASK-22-11B`/`22-11C`)
- Existing `NpcResRegistry::equipment_parts` name-based lookup (keep intact)

## Done when
- [x] `NpcResRegistry::resolve_player_part_by_row` maps `0xFFFF -> None` and `row_id -> 0-based data row`, `render_models_in_viewport` supports viewport/scissor/clear, and column-major WGSL preview math is unit-tested
- [x] `npcres_tests` passes (production caller: `RolePreviewRenderer` in `TASK-22-11B`)
- [x] Scoped tests pass: `cargo test -p jx2-render --lib --test npcres_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render --lib --test npcres_tests -- -D warnings` and `cargo fmt -p jx2-render -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-07: Completed and approved (NpcResRegistry::resolve_player_part_by_row, EntityRenderPipeline::render_models_in_viewport, column-major WGSL preview camera/world math; scoped tests/clippy/fmt green).
