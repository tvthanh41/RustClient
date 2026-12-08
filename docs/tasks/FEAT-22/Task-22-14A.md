# TASK-22-14A: Bump `UiSpriteAtlas` to `4096`, load `maps.pak` `*24.jpg`, fix `1/16 x 1/32` minimap scale, and splice edge-clamped radar

- **Status:** `[x]` Completed
- **Severity:** `HIGH`
- **Complexity:** `[Complexity: High]`
- **Origin:** Planned (FEAT-22, Live Audit Track 4 `T4-02`, `T4-03`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** `TASK-22-13` (must be Completed)
- **Evidence:** [docs/evidence/minimap-radar-and-world-hud-assembly.md](../../evidence/minimap-radar-and-world-hud-assembly.md) — §2 and Addendum §2 (`DEFAULT_ATLAS_SIZE = 4096`, `1/16 x 1/32` scale)

## Goal
Bump `DEFAULT_ATLAS_SIZE` to `4096` so `1248x768` `*24.jpg` radar images pack safely, add `maps.pak` to `LEGACY_CLIENT_PAKS`, switch minimap scale to `1/16 x 1/32`, and render edge-clamped `*24.jpg` spliced behind `txtScenePos`/`txtFlagPos`.

## STOP — report back, do not improvise, if:
- Any headless test adapter reports `max_texture_dimension_2d < 4096`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-ui/src/render/{atlas.rs, sprites.rs}` (`zune-jpeg` already decodes `.jpg`), `crates/jx2-screens/src/{world_map_runtime.rs, minimap.rs, world_map.rs, host.rs}`, and `crates/jx2-screens/tests/minimap_tests.rs:247-287`.

## Steps
### Step 1 — `crates/jx2-ui/src/render/atlas.rs`, bump `DEFAULT_ATLAS_SIZE` to `4096`
1. Change `pub const DEFAULT_ATLAS_SIZE: u32 = 2048;` -> `4096;` (`sprites.rs:169` `decode_jpeg` automatically inherits this cap; do NOT add the `image` crate).
2. Update the hardcoded `"atlas 2048²"` panic string in `crates/jx2-ui/tests/render_real_tests.rs:63`.

Run: `cargo test -p jx2-ui --test render_real_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-screens/src/{host.rs, world_map_runtime.rs, minimap.rs, world_map.rs}`, `maps.pak`, `1/16 x 1/32` scale & edge-clamped `*24.jpg`
1. In `host.rs:1153`: add `"maps.pak"` to `LEGACY_CLIENT_PAKS` (`[&str; 9]`).
2. In `world_map_runtime.rs`: expose `pub fn active_map_entry(&self) -> Option<&MapListEntry>`, `pub fn active_wor(&self) -> Option<&WorFile>`, and `pub fn minimap_jpg_hash(&self) -> Option<u32>` hashing `\maps\<folder>24.jpg`.
3. In `minimap.rs`: replace `PIXELS_PER_MPS = 1.0` with `MINIMAP_PX_PER_MPS_X: f32 = 1.0 / 16.0` and `MINIMAP_PX_PER_MPS_Y: f32 = 1.0 / 32.0`.
4. In `draw_legacy_minimap_overlay` (`minimap.rs:154`) and `draw_legacy_regional_map_overlay` (`world_map.rs:404`):
   - Pass `(jpg_hash: Option<u32>, jpg_size: Option<(u32, u32)>, active_wor: Option<&WorFile>)` from `host.rs` (only when `sprite_exists(jpg_hash)` is true, keeping `pak_skin_atlas_tests` `missing == 0` green when `maps.pak` is absent!).
   - For minimap (`0xa1b1d57c`): compute 1:1 crop `src` centered on player pixel `((mps.x - wor_min_x) / 16, (mps.y - wor_min_y) / 32)`; **intersect `src` with `(0, 0, jpg_w, jpg_h)` and shift/shrink `dst` proportionally** so `sub_uv` never samples outside the JPEG into adjacent atlas sprites!
   - **Splice** the `*24.jpg` + entity dot quads in `part.items` **before `txtScenePos`/`txtFlagPos`** (right after `MapRect`/`ImgShadow`, matching `draw_f5_overlay` at `skill_screen.rs:875`) so coordinates stay visible on top of the radar.
   - For regional map (`0x7d4f1e51`): draw full `*24.jpg` inside `MapRect` spliced behind entity/flag markers.

### Step 3 — Update `minimap_tests.rs:247-287` & create `crates/jx2-screens/tests/minimap_radar_tests.rs`
1. Update pixel-exact assertions in `crates/jx2-screens/tests/minimap_tests.rs:247-287` to `1/16 x 1/32` scale.
2. Create `crates/jx2-screens/tests/minimap_radar_tests.rs` verifying `*24.jpg` quad emission, border-clamped `src`/`dst` invariants (zero out-of-bounds UV), and z-order (`*24.jpg` index < `txtScenePos`/`txtFlagPos` index in `DrawList`).

Run: `cargo test -p jx2-screens --test minimap_tests --test world_map_tests --test minimap_radar_tests --test pak_skin_atlas_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `txtSceneName`/`txtScenePos`/`txtFlagPos`/`txtTime` text binding (owned by `TASK-22-14B`)
- `KUiRoleStatus` (`0x96211aae`) (owned by `TASK-22-15A`)

## Done when
- [x] `DEFAULT_ATLAS_SIZE == 4096`, `maps.pak` is loaded, minimap uses `1/16 x 1/32` scale, and edge-clamped `*24.jpg` renders spliced behind `txtScenePos`/`txtFlagPos`
- [x] `minimap_radar_tests` and updated `minimap_tests` pass (production caller: `ScreenHost::draw_list` -> `draw_legacy_minimap_overlay` / `draw_legacy_regional_map_overlay`)
- [x] Scoped tests pass: `cargo test -p jx2-ui --test render_real_tests`; `cargo test -p jx2-screens --lib --test minimap_tests --test world_map_tests --test minimap_radar_tests --test pak_skin_atlas_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-ui --test render_real_tests -- -D warnings`; `cargo clippy -p jx2-screens --lib --test minimap_tests --test world_map_tests --test minimap_radar_tests -- -D warnings`; `cargo fmt -p jx2-ui -p jx2-screens -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-08: Completed and approved (bumped DEFAULT_ATLAS_SIZE to 4096, added maps.pak to LEGACY_CLIENT_PAKS, switched minimap to 1/16x1/32 scale with edge-clamped *24.jpg spliced behind coords; scoped tests + clippy + fmt green).
