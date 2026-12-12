# TASK-22-70B: Upload `UiSpriteAtlas` dirty sub-rects only, bound `text_cache`, and skip unchanged UI sprite-key scans

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** [TASK-22-68C](Task-22-68C.md) (must be Completed)
- **Evidence:** [docs/evidence/render-and-frame-performance-audit.md](../../evidence/render-and-frame-performance-audit.md) — §1 Item #4 (64 MiB `UiSpriteAtlas` full re-upload + full tree walk/frame) & Item #8 (`text_cache` cloning/unbounded growth)

## Goal
Eliminate 15–60 ms frame hitches from 64 MiB `UiSpriteAtlas` full-texture uploads by tracking and uploading only dirty sub-rects, share `Arc<(RichText, TextLayout)>` in a bounded `text_cache`, and replace per-frame full-UI-tree sprite key walks with O(1) incremental quad key checks + a `DawnUiShell` tree revision counter.

## STOP — report back, do not improvise, if:
- `wgpu::Queue::write_texture` row-stride alignment (`COPY_BYTES_PER_ROW_ALIGNMENT = 256`) on arbitrary dirty sub-rects requires row-copying into a small staging buffer when `width * 4` is not 256-aligned; handle this via `pixels()` slice with `bytes_per_row = Some(atlas.size() * 4)` starting at `(x, y)` byte offset! (Only stop if `wgpu` rejects `bytes_per_row` > `width * 4` on a backend.)

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `UiSpriteAtlas::insert` (`crates/jx2-ui/src/render/atlas.rs`), `UiRenderer::{update_sprite_atlas, text_vertices}` (`crates/jx2-ui/src/render/renderer.rs`), `DawnUiShell` (`crates/jx2-ui/src/shell/mod.rs`), and `ActiveWindow::sync_sprite_atlas` (`crates/jx2-screens/src/main.rs`).

## Steps
### Step 1 — `crates/jx2-ui/src/render/atlas.rs` & `crates/jx2-ui/src/render/renderer.rs`
1. Record dirty sub-rects `(x, y, width, height)` in `UiSpriteAtlas::insert` (and mark `full_upload_needed: true` on `new()` / clear/rebuild).
2. In `UiRenderer::update_sprite_atlas` (taking `&mut UiSpriteAtlas` or internal dirty queue), upload only dirty sub-rects via `queue.write_texture` with `bytes_per_row = Some(atlas.size() * 4)` (using full upload only on initial upload / rebuild).
3. In `UiRenderer::text_vertices`, store `Arc<(RichText, TextLayout)>` in `text_cache` (zero deep-clone on hit), append vertices directly into `&mut Vec<UiVertex>`, and evict/clear `text_cache` when it exceeds `2048` entries.

### Step 2 — `crates/jx2-ui/src/shell/mod.rs` & `crates/jx2-screens/src/main.rs`, symbols `DawnUiShell`, `ActiveWindow::sync_sprite_atlas`
1. Add a monotonic `tree_revision: u64` on `DawnUiShell` bumped on screen open/close/layout mutation.
2. In `ActiveWindow::sync_sprite_atlas`, check `draw_list` quads directly for `!atlas.entry(key).is_some()` (O(1) fast path without building/sorting a full `Vec<SpriteKey>` every frame) and scan screen trees only when `tree_revision` changes.

### Step 3 — NEW `crates/jx2-ui/tests/sprite_atlas_dirty_rect_tests.rs`
1. Verify `UiSpriteAtlas::insert` emits exact dirty sub-rects, `drain` clears them, and `UiRenderer::update_sprite_atlas` renders newly inserted sprites identically to full-atlas upload while bounding `text_cache` at `<= 2048`.

Run: `cargo test -p jx2-ui --test sprite_atlas_dirty_rect_tests --test render_real_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-ui/tests/shell_tests.rs` (> 1,600 lines — run only, do not append).
- `crates/jx2-ui/src/layout/model.rs`, `widgets/image.rs`, `tree/mod.rs`, `render/draw_list.rs` (owned by `TASK-22-70D`).

## Done when
- [x] `UiSpriteAtlas` + `UiRenderer::update_sprite_atlas` upload only dirty sub-rects after initial creation (`crates/jx2-ui/src/render/atlas.rs`, `renderer.rs`).
- [x] `text_cache` uses `Arc` and is bounded to `2048` entries; `sync_sprite_atlas` skips full tree walks on unchanged frames (`shell/mod.rs`, `main.rs`).
- [x] NEW `sprite_atlas_dirty_rect_tests` passes (production caller: `ActiveWindow::sync_sprite_atlas -> UiRenderer::update_sprite_atlas`).
- [x] Scoped tests pass: `cargo test -p jx2-ui --test sprite_atlas_dirty_rect_tests --test render_real_tests --test shell_tests` and `cargo test -p jx2-screens --test render_frame_perf_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-ui --test sprite_atlas_dirty_rect_tests --test render_real_tests -p jx2-screens --test render_frame_perf_tests -- -D warnings` and `cargo fmt -p jx2-ui -p jx2-screens -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-12: 4 Neon — Added dirty sub-rect tracking/upload in UiSpriteAtlas & UiRenderer::update_sprite_atlas, Arc-backed bounded (2048) text_cache, DawnUiShell::tree_revision + O(1) quad sync in ActiveWindow::sync_sprite_atlas, and sprite_atlas_dirty_rect_tests; tests 52 passed (jx2-ui 50, jx2-screens 2); clippy/fmt clean
