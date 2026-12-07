# TASK-22-11B: Implement `RolePreviewRenderer` (`role_resource.ini` config, 3-part & single-mesh loader, offscreen/viewport pass)

- **Status:** `[x]` Completed
- **Severity:** `CRITICAL`
- **Complexity:** `[Complexity: High]`
- **Origin:** Planned (FEAT-22, Live Audit Track 3 `T3-03`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** `TASK-22-11A` (must be Completed)
- **Evidence:** [docs/evidence/role-select-wire-and-3d-preview.md](../../evidence/role-select-wire-and-3d-preview.md) — §4 and Addendum §3 (`role_resource.ini` `0x9080eb56`, `NpcRes` coat override)

## Goal
Implement `crates/jx2-screens/src/role_preview.rs` (`RoleResourceConfig`, `RolePreviewState`, `RolePreviewRenderer`) supporting both `RoleSelect` 3-part assembly and `CreateRole` single-mesh preview, plus an offscreen/viewport render API reusable by F3 (`TASK-22-22B`).

## STOP — report back, do not improvise, if:
- `EntityRenderPipeline` or `EntityTextureCache` cannot be instantiated standalone inside `RolePreviewRenderer` without `WorldRenderer`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-render/src/{entity_pipeline.rs, model.rs, material.rs, npcres.rs}` and `crates/jx2-screens/src/{lib.rs, world_renderer.rs}`.

## Steps
### Step 1 — `crates/jx2-screens/src/{role_preview.rs, lib.rs}`, parse `role_resource.ini` & define `RolePreviewTarget` / `RolePreviewState`
Create `crates/jx2-screens/src/role_preview.rs` and export from `lib.rs`:
1. `RoleResourceConfig::from_vfs(vfs: &VirtualFileSystem) -> Option<Self>`: read `\ui\common\role_resource.ini` (`0x9080eb56`, GBK decoded), parsing `[Camera]` (`Position`, `LookAt`), `[RoleDetail]` (`Height`, `Scale`), `[ModelPos]` (`Left`, `Top`, `Scale`), and per-body-type (`0..=3`) `MeshBody`, `MtlBody`, `AniPath`, `ActionNormal`.
2. `pub enum RolePreviewTarget`:
   - `RoleSelect { body_type: u8, head_res_id: u16, body_res_id: u16, leg_res_id: u16, coat_head_res_id: u16, coat_body_res_id: u16, coat_leg_res_id: u16, show_coat: bool }`
   - `CreateRole { body_type: u8 }`
3. `RolePreviewState`: tracks `yaw_rad: f32`, `anim_time_s: f32`, `target: Option<RolePreviewTarget>`, with `turn_left(delta)`, `turn_right(delta)`, `advance(dt_s)`.

### Step 2 — `crates/jx2-screens/src/role_preview.rs`, implement `RolePreviewRenderer`
1. `RolePreviewRenderer` owns `EntityRenderPipeline`, `EntityTextureCache`, `Depth24Plus` texture (recreated on resize), `RoleResourceConfig`, `NpcResRegistry`, and cached loaded `Model3D` parts keyed by `RolePreviewTarget`.
2. Model loading:
   - `RoleSelect`: for each of `(Head, Body, Leg)`, choose `coat_*_res_id` when `show_coat && coat_*_res_id != 0` else base `*_res_id`; resolve via `NpcResRegistry::resolve_player_part_by_row` (fallback to row `0` if `None` or missing mesh); resolve diffuse `.tga` via `jx2_render::material::candidate_texture_virtual_paths` + `decode_tga`.
   - `CreateRole`: load `MeshBody`/`MtlBody` from `RoleResourceConfig` for `body_type`.
   - Load looping animation `{AniPath}\{ActionNormal}.Ani` (select clip matching filename stem, fallback to first clip in `AnimationSetFile`).
3. Render API (serving both `TASK-22-11C` and `TASK-22-22B`):
   - `pub fn render_to_view(&mut self, device, queue, encoder, target_view: &wgpu::TextureView, target_size: (u32, u32), viewport_rect: [f32; 4], clear_color: Option<wgpu::Color>, vfs: &VirtualFileSystem, state: &RolePreviewState)` using `build_preview_view_proj` (`fov_y = 45 deg`, `near = 10.0`, `far = 5000.0`) + `build_preview_world_transform` + `EntityRenderPipeline::render_models_in_viewport`.

### Step 3 — `crates/jx2-screens/tests/role_preview_tests.rs`, add config & headless GPU render tests
Create `crates/jx2-screens/tests/role_preview_tests.rs`:
- Unit test parsing synthetic `role_resource.ini` (GBK bytes).
- Headless `wgpu` tests (with real client VFS if present, or synthetic skinned cube mesh + TGA) verifying `RolePreviewRenderer::render_to_view` draws non-clear pixels inside `viewport_rect` for both `RoleSelect` and `CreateRole`, and that changing `yaw_rad` changes rendered pixels.

Run: `cargo test -p jx2-screens --test role_preview_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `[FactionBg]`, `[3DEffect]` (`脚底光环.3e`), `ActionSelected`, `VirtualBtn` double-click (deferred in `LOW_ISSUES.md`)
- `ScreenHost` / `main.rs` compositing (owned by `TASK-22-11C`)

## Done when
- [x] `RolePreviewRenderer` parses `role_resource.ini`, loads 3-part `RoleSelect` & single-mesh `CreateRole` models, animates looping idle, and renders into any target view/viewport
- [x] `role_preview_tests` passes (production caller: `main.rs` render loop wired in `TASK-22-11C`)
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test role_preview_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test role_preview_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-07: Completed and approved (RoleResourceConfig GBK parser, 3-part RoleSelect & single-mesh CreateRole RolePreviewRenderer, headless wgpu + real VFS tests; fixed viewport clamping, body_type fallback, BOM/ActionNormal parse, and anim_time finiteness on review).
