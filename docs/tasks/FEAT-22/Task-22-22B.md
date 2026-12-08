# TASK-22-22B: Wire F3 3D paperdoll preview (`SelfImage`/`RoleImg`) via `UiRenderer` external offscreen texture and coat toggle

- **Status:** `[x]` Completed
- **Severity:** `MEDIUM`
- **Complexity:** `[Complexity: High]`
- **Origin:** Planned (FEAT-22, Live Audit Track 5 `T5-05`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** `TASK-22-11C`, `TASK-22-22A` (both must be Completed)
- **Evidence:** [docs/evidence/f3-attribute-pad-and-hud-zorder.md](../../evidence/f3-attribute-pad-and-hud-zorder.md) — Addendum §1 (`SelfImage`, `RoleImg`, `Bntzouzuang`, `Bntyouzuang`, `CheckButton`); [docs/evidence/role-select-wire-and-3d-preview.md](../../evidence/role-select-wire-and-3d-preview.md) — Addendum §3 (coat override)

## Goal
Add zero-readback `ExternalTextureId` / `DrawItem::ExternalQuad` support to `jx2-ui::UiRenderer`, render the live player 3D paperdoll into an offscreen `Rgba8Unorm` texture via `RolePreviewRenderer`, and wire F3 `Bntzouzuang`/`Bntyouzuang` rotation and `CheckButton` coat toggle so F4/modals/tooltips naturally occlude the paperdoll.

## STOP — report back, do not improvise, if:
- Changing `Batch.glyph: bool` to `BatchSource` in `crates/jx2-ui/src/render/renderer.rs` affects any caller outside `renderer.rs`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-ui/src/render/{draw_list.rs, renderer.rs}` (`UiRenderer`, `Batch`), `crates/jx2-ui/src/item_screen.rs` (`~379-382`), and `crates/jx2-screens/src/{role_preview.rs, host.rs, main.rs}`.

## Steps
### Step 1 — `crates/jx2-ui/src/render/{draw_list.rs, renderer.rs, mod.rs}`, add `ExternalTextureId` & `DrawItem::ExternalQuad`
1. In `draw_list.rs`: add `#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub struct ExternalTextureId(pub u32);`, `pub const F3_PAPERDOLL_TEXTURE_ID: ExternalTextureId = ExternalTextureId(1);`, and `DrawItem::ExternalQuad { widget: WidgetId, texture: ExternalTextureId, dst: RectI, uv: [f32; 4], tint: [u8; 4], scissor: RectI }` (re-exported from `jx2_ui`).
2. In `renderer.rs` (keeping `UiRenderer::draw` signature **unchanged**):
   - Retain `texture_layout: wgpu::BindGroupLayout` and `sampler: wgpu::Sampler` as struct fields; add `external_bind_groups: HashMap<ExternalTextureId, wgpu::BindGroup>`.
   - Add `pub fn set_external_texture(&mut self, device: &wgpu::Device, id: ExternalTextureId, view: &wgpu::TextureView)` and `pub fn remove_external_texture(&mut self, id: ExternalTextureId)`.
   - Replace `Batch.glyph: bool` with `enum BatchSource { SpriteAtlas, GlyphAtlas, External(ExternalTextureId) }`; bind the matching bind group in `draw` (if unregistered, skip & increment `stats.quads_missing`).

Run: `cargo test -p jx2-ui --lib --test draw_list_tests --test render_real_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-ui/src/item_screen.rs` & `crates/jx2-screens/src/{host.rs, main.rs}`, wire F3 paperdoll & controls
1. In `item_screen.rs`: when legacy F3 Tab 0 is active, emit `DrawItem::ExternalQuad { texture: F3_PAPERDOLL_TEXTURE_ID, dst: role_img_rect, uv: [0.0, 0.0, 1.0, 1.0], tint: [255, 255, 255, 255], scissor }` inside `RoleImg` (`100,20 158x280`, fallback `SelfImage`) spliced after `[Main]` background and before buttons/overlays; bind `Bntzouzuang` (`SCRIPT_F3_TURN_LEFT`), `Bntyouzuang` (`SCRIPT_F3_TURN_RIGHT`), and `CheckButton` (`SCRIPT_F3_TOGGLE_COAT`).
2. In `host.rs`: store `f3_preview: RolePreviewState` + `show_coat: bool` (default `true`) on `WorldItems`; dispatch the 3 scripts (`±0.15 rad`, toggle `show_coat`); expose `pub fn f3_paperdoll_inputs(&self) -> Option<(&RolePreviewState, &VirtualFileSystem, (u32, u32))>` building `RolePreviewTarget::RoleSelect` from local player `body_type` + cached `BishopRoleEntry` / default `0` part IDs + `show_coat`.
3. In `main.rs`: when `host.f3_paperdoll_inputs()` is `Some((state, vfs, (w, h)))`, lazily create an `Rgba8Unorm` offscreen texture (`RENDER_ATTACHMENT | TEXTURE_BINDING`), render into it via `role_preview_renderer.render_to_view(..., Some(wgpu::Color::TRANSPARENT), vfs, state)` **before** `UiRenderer::draw`, and register its view via `active.renderer.set_external_texture(device, F3_PAPERDOLL_TEXTURE_ID, &view)`; call `remove_external_texture` when F3 closes.

### Step 3 — `crates/jx2-screens/tests/f3_paperdoll_tests.rs`, add external-quad & occlusion GPU tests
Create `crates/jx2-screens/tests/f3_paperdoll_tests.rs` verifying:
- F3 Tab 0 emits `DrawItem::ExternalQuad(F3_PAPERDOLL_TEXTURE_ID)` at `RoleImg` rect; Tab 1..4 do NOT emit it.
- Clicking `Bntzouzuang`/`Bntyouzuang`/`CheckButton` mutates `f3_preview.yaw_rad` and `show_coat`.
- Headless `wgpu` test: rendering F3 paperdoll into `ExternalTextureId(1)` draws non-transparent pixels inside `RoleImg`, and opening F4/a modal overlapping `RoleImg` cleanly occludes the paperdoll pixels.

Run: `cargo test -p jx2-screens --test f3_paperdoll_tests --test f3_secondary_tabs_tests --test world_gpu_composite_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `UiRenderer::draw` public signature
- Login-screen 3-layer compositing (completed in `TASK-22-11C`)

## Done when
- [x] `UiRenderer` supports `ExternalTextureId` / `DrawItem::ExternalQuad` with unchanged `draw` signature, F3 renders offscreen 3D paperdoll with `Bntzouzuang`/`Bntyouzuang`/`CheckButton`, and overlapping F4/modals occlude it
- [x] `f3_paperdoll_tests` passes (production caller: `main.rs` -> `RolePreviewRenderer::render_to_view` + `UiRenderer::set_external_texture`)
- [x] Scoped tests pass: `cargo test -p jx2-ui --lib --test draw_list_tests --test render_real_tests`; `cargo test -p jx2-screens --lib --test f3_paperdoll_tests --test f3_secondary_tabs_tests --test world_gpu_composite_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-ui --lib --test draw_list_tests --test render_real_tests -- -D warnings`; `cargo clippy -p jx2-screens --lib --bin jx2-client --test f3_paperdoll_tests -- -D warnings`; `cargo fmt -p jx2-ui -p jx2-screens -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-08: Added `ExternalTextureId`/`DrawItem::ExternalQuad` to `UiRenderer`, wired F3 3D paperdoll offscreen rendering, rotation (`Bntzouzuang`/`Bntyouzuang`), and coat toggle (`CheckButton`) with `f3_paperdoll_tests.rs`; scoped tests, clippy, fmt, and Neon-High review approved.
