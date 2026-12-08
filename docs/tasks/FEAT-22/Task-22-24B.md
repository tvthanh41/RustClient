# TASK-22-24B: Render per-subset textures & alpha/opacity blend modes in `EntityRenderPipeline`, fix preview yaw (`0.0`) & `.mtl` logging

- **Status:** `[ ]` Planned
- **Severity:** `CRITICAL`
- **Complexity:** `[Complexity: High]`
- **Origin:** Planned (FEAT-22, Live Client Playtest Remediation — Issue 1, Layer B)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 2.5h — stop and re-plan before exceeding 4.0h
- **Depends on:** `TASK-22-24A` (must be Completed)
- **Evidence:** [docs/evidence/role-select-wire-and-3d-preview.md](../../evidence/role-select-wire-and-3d-preview.md) — Addendum (2026-12-08) §§1–3; [docs/evidence/npc-actions-weapons-mounts-audit.md](../../evidence/npc-actions-weapons-mounts-audit.md) — §2.1 (`world_renderer.rs` multi-subset upload gap)

## Goal
Render each `MeshSubset` with its own resolved diffuse texture and blend mode (respecting `AlphaTest`/`AlphaBlend`/`Additive` flags and `*MAP_OPACITY` stages) across both preview and world render paths, flip `DEFAULT_PREVIEW_YAW_RAD` to `0.0` so characters face the camera, and log `.mtl` load/parse failures instead of silently swallowing them.

## STOP — report back, do not improvise, if:
- A real multi-subset `.mtl` has a `*MAP_OPACITY` separate alpha texture whose alpha channel is NOT baked into the diffuse TGA (check one sample in `D:\Games\Volam\Client-2021-Offline-Original\data\` such as `性感女.mtl` / `f2_bd_029a.Mtl`; if the diffuse TGA has opaque alpha = 255 and opacity lives only in a separate grayscale TGA, combine the opacity mask into the uploaded RGBA8 alpha channel during TGA upload!).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-render/src/{model.rs, entity_pipeline.rs, scene.rs}`, `crates/jx2-screens/src/{role_preview.rs, world_renderer.rs}`, and `crates/jx2-world/src/{visual_resources.rs, render_bridge.rs}`.

## Steps
### Step 1 — `crates/jx2-render/src/{model.rs, scene.rs, entity_pipeline.rs}`, support per-subset texture hashes & per-subset draws
1. On `Model3D` (`model.rs`) and `MeshDrawItem` (`scene.rs`), add `pub subset_texture_hashes: Vec<Option<u32>>` (default empty; keep existing `texture_hash: Option<u32>` as fallback when `subset_texture_hashes` is empty so existing callers stay source-compatible) plus helper `Model3D::with_subset_texture_hashes(mut self, hashes: Vec<Option<u32>>) -> Self`.
2. Add helper `resolve_subset_blend_mode(subset: &MaterialSubset) -> BlendMode` in `entity_pipeline.rs`:
   - `Additive` if `subset.flags.is_additive_blend()`,
   - `AlphaBlend` if `subset.flags.is_alpha_blend()`,
   - `AlphaTest` if `subset.flags.is_alpha_test() || subset.has_opacity_stage()`,
   - else `BlendMode::Opaque`.
3. In both `EntityRenderPipeline::render_models_inner` (`~line 741-791`) and `render_scene_queue` (`~line 997-1031`):
   - Share one uploaded `vertex_buffer`, `index_buffer`, `model_buffer`, and `bone_buffer` per model, and iterate `model.mesh.subsets` (falling back to a single range `0..indices.len()` if `subsets.is_empty()`).
   - For each subset `s`, look up `subset_mat_idx = s.material_id as usize`, resolve texture from `subset_texture_hashes.get(subset_mat_idx)` (fallback `texture_hash`), resolve `blend_mode` from `material.subsets.get(subset_mat_idx)`, and emit `rpass.draw_indexed(s.index_start..(s.index_start + s.index_count), 0, 0..1)` (drawing opaque/alpha-test subsets before alpha-blended/additive subsets within the model so transparent wings/ribbons composite cleanly over the body).

Run: `cargo test -p jx2-render --lib --test scene_pipeline_tests --test model_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-screens/src/role_preview.rs`, wire per-subset textures, opacity alpha-combine, yaw `0.0`, and `.mtl` logging
1. Change `pub const DEFAULT_PREVIEW_YAW_RAD: f32 = 0.0;` (`~line 24`) so the preview character faces the camera (`[0, 200, -400]` looking toward `+Z`).
2. In `RolePreviewRenderer::load_mesh_and_material` (`~line 637-647`): log `tracing::warn!` if reading or parsing `mtl_path` fails; upload **one texture per subset** in `material.subsets` (combining `*MAP_OPACITY` grayscale TGA into the diffuse RGBA8 alpha channel when a subset specifies both diffuse + opacity stages and diffuse alpha is all `255`), and attach via `.with_subset_texture_hashes(subset_hashes)`.

Run: `cargo test -p jx2-screens --test role_preview_tests --test f3_paperdoll_tests`
Expect: all tests pass, 0 failed.

### Step 3 — `crates/jx2-world/src/{visual_resources.rs, render_bridge.rs}` & `crates/jx2-screens/src/world_renderer.rs`, wire per-subset textures & live GPU upload for in-world entities
1. Add `resolve_subset_textures_from_mtl` in `visual_resources.rs` resolving one diffuse (matching `*MAP_DIFFUSE` or empty `map_type == ""`, since `125` NPC diffuse stages have empty `map_type`) + optional separate `*MAP_OPACITY` texture path per `MaterialSubset`.
2. In `render_bridge.rs`, populate `MeshDrawItem.subset_texture_hashes` + per-subset material reference and register **all** per-subset `(hash, path)` entries in `WorldRenderBridge::resolved_texture_paths` (not just subset 0).
3. In `crates/jx2-screens/src/world_renderer.rs` (`WorldGpuRenderer::render_world`, `~line 190-227`): iterate and upload every hash in `mesh_item.subset_texture_hashes` (falling back to `mesh_item.texture_hash` when empty), combining separate `*MAP_OPACITY` TGA alpha when present so multi-subset NPCs (`029a.Mtl`, `029b.Mtl`) and players render all subsets in live gameplay.
4. Add headless tests in `crates/jx2-render/tests/scene_pipeline_tests.rs` and `crates/jx2-screens/tests/role_preview_tests.rs` verifying:
   - A 2-subset mesh with distinct textures and an opacity-masked second subset renders both subsets with distinct colors/alpha-cutout.
   - `DEFAULT_PREVIEW_YAW_RAD == 0.0` (update any existing test asserting `PI`).
   - `WorldGpuRenderer::render_world` uploads all hashes in `subset_texture_hashes` (not only `texture_hash`).

Run: `cargo test -p jx2-world --test render_bridge_tests --test render_bridge_cache_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `MaterialFile::parse` header length check or bone palette sizing (completed in `TASK-22-24A`)
- `NpcTemplateTable` hash lookup (owned by `TASK-22-27`)

## Done when
- [ ] `EntityRenderPipeline` draws every `MeshSubset` with its own texture hash and blend mode (`Opaque`/`AlphaTest`/`AlphaBlend`/`Additive`), sorting transparent subsets after opaque
- [ ] `RolePreviewRenderer` uploads per-subset textures (combining `*MAP_OPACITY` when separate), logs `.mtl` parse errors, and defaults `DEFAULT_PREVIEW_YAW_RAD` to `0.0`
- [ ] `WorldRenderBridge` populates `subset_texture_hashes` + registers all per-subset paths, and `WorldGpuRenderer::render_world` uploads every subset texture hash to `EntityTextureCache`
- [ ] Scoped tests pass: `cargo test -p jx2-render --lib --test scene_pipeline_tests`; `cargo test -p jx2-world --lib --test render_bridge_tests --test render_bridge_cache_tests`; `cargo test -p jx2-screens --lib --test role_preview_tests --test f3_paperdoll_tests`
- [ ] Scoped lint & format clean: `cargo clippy -p jx2-render -p jx2-world -p jx2-screens --lib --test scene_pipeline_tests --test render_bridge_tests --test role_preview_tests --test f3_paperdoll_tests -- -D warnings`; `cargo fmt -p jx2-render -p jx2-world -p jx2-screens -- --check`
- [ ] No field/state is written but never read

## Log (one line per work session, maximum 5)
