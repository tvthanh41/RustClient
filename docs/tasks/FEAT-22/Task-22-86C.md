# TASK-22-86C: Stream UI text vertices without temporaries, cache radar metadata and diff-guard HUD sync

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4.0h
- **Depends on:** [TASK-22-86B](Task-22-86B.md) (must be Completed)
- **Evidence:** [docs/evidence/post-task22-83-frame-perf-bottlenecks.md](../../evidence/post-task22-83-frame-perf-bottlenecks.md) — `§2 B-3` and 2026-12-13 Addenda (`Allocation and UI scope (B-2, B-3)` & `Source line corrections`).

## Goal
Stream UI text vertices directly into `UiRenderer`'s vertex buffer, eliminate per-frame `minimap_jpg_hash` and radar `canvas_size` scans in `ScreenHost::draw_list`, and skip unchanged HUD property allocations/writes.

## STOP — report back, do not improvise, if:
- Streaming text vertices alters glyph ordering, batch ranges, scissor rects, `glyphs_missing` counts, or `text_cache` invalidation.
- Caching radar metadata or diff-guarding HUD properties skips initialization when a screen is opened, rebuilt, or changed maps.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`; `TASK-22-86B` `[x] Completed` in `INDEX.md`.
2. Record pre-`86` allocation counts and `TASK-22-85` stage timings on a repeatable crowded scene after warmup (viewport, actor count, camera path, sample count).
3. Inspect `crates/jx2-render/src/text/renderer.rs`, `crates/jx2-ui/src/render/renderer.rs`, and `crates/jx2-screens/src/{world_map_runtime,host,minimap,host/role_status_hud}.rs`.

## Steps
### Step 1 — `crates/jx2-render/src/text/renderer.rs` & `crates/jx2-ui/src/render/renderer.rs`, symbols `emit_text_vertices`, `UiRenderer::text_vertices`
1. Add `pub fn emit_text_vertices<F: FnMut(GpuTextVertex)>(..., mut emit: F) -> u32` in `text/renderer.rs`, passing `&mut emit` through `push_quad` and `emit_glyph`; retain `build_text_vertices` as a collecting wrapper.
2. In `UiRenderer::text_vertices` (used by `record_draw` -> `build_batches_into`), call `emit_text_vertices(..., |v| vertices.push(UiVertex { pos: v.pos, uv: v.uv, color: v.color }))` directly into `self.scratch_vertices`, preserving batch ranges, scissors, `glyphs_missing`, and layout cache behavior.

Run: `cargo test -p jx2-render --test text_render_tests && cargo test -p jx2-ui --test render_real_tests`
Expect: all pass, 0 failed.

### Step 2 — `crates/jx2-screens/src/{world_map_runtime.rs,host.rs}`, symbols `WorldMapRuntime::minimap_jpg_hash`, `WorldItems::cached_radar_meta`, `ScreenHost::draw_list`
1. Cache `cached_minimap_jpg_hash: Option<u32>` inside `WorldMapRuntime` (updated in `load_map_if_changed`, cleared in `clear` and `reset_active_map`) so `minimap_jpg_hash()` returns without allocating a `Vec<u8>`.
2. Add `cached_radar_meta: RefCell<Option<CachedRadarMeta>>` on `WorldItems`, keyed by `(map_generation: u64, active_map_id: Option<u32>, jpg_hash: Option<u32>, pak_source_ptr: usize)`. In `ScreenHost::draw_list(&self, ...)`, reuse the cached `canvas_size` result when the key matches, while invalidating on map changes, initial resource arrival, and source swaps.

Run: `cargo test -p jx2-screens --test world_map_runtime_tests --test minimap_radar_tests`
Expect: all pass, 0 failed.

### Step 3 — `crates/jx2-screens/src/{minimap.rs,host/role_status_hud.rs}`, symbols `sync_minimap_widgets`, `sync_role_status_hud`
1. Format numeric/coord/vital labels into a stack buffer (`fmt::Write`, e.g. `[u8; 48]`) and add a helper comparing `&str` against existing `RawValue::Text(s)` before calling `w.props.insert(...)`; guard `hide_widget` on existing visibility flag changes. Every newly opened or rebuilt screen (including regional map `txtTime` hiding) still initializes cleanly on its first sync.

Run: `cargo test -p jx2-screens --test minimap_tests --test role_status_hud_tests`
Expect: all pass, 0 failed.

### Step 4 — Regression tests & matched `U-1` baseline measurement
1. Add `ui_text_appends_without_temporary_vertices` (`crates/jx2-screens/tests/frame_alloc_and_morph_tests.rs`), `radar_metadata_follows_map_changes` (`crates/jx2-screens/tests/minimap_radar_tests.rs`), and `unchanged_hud_skips_writes_and_reopen_refreshes` (`crates/jx2-screens/tests/role_status_hud_tests.rs`).
2. Re-run the exact pre-flight crowded scene under matching conditions and append the measured allocation deltas and `TASK-22-85` stage timings (`U-1`) to `docs/evidence/post-task22-83-frame-perf-bottlenecks.md`.

Run: `cargo test -p jx2-screens --test frame_alloc_and_morph_tests --test minimap_radar_tests --test role_status_hud_tests`
Expect: all pass, 0 failed.

## Do NOT touch
- Model/texture load budgets or `EntityRenderPipeline` dispatch (`TASK-22-87A`/`B`), legacy `.ini` screen layouts, or simulation timing.

## Done when
- [x] `ui_text_appends_without_temporary_vertices`, `radar_metadata_follows_map_changes`, and `unchanged_hud_skips_writes_and_reopen_refreshes` pass (production callers: `UiRenderer::record_draw -> build_batches_into -> text_vertices`, `ScreenHost::draw_list -> cached_radar_meta`, `ScreenHost::tick_with -> sync_minimap_widgets / sync_role_status_hud`).
- [x] Matched `U-1` post-`86` comparison appended to `post-task22-83-frame-perf-bottlenecks.md` confirming reduced allocations and zero per-part pose buffers or temporary text vertex vectors after warmup.
- [x] Scoped tests pass: `cargo test -p jx2-render --lib --test text_render_tests`, `cargo test -p jx2-ui --lib --test render_real_tests`, and `cargo test -p jx2-screens --lib --test frame_alloc_and_morph_tests --test minimap_radar_tests --test minimap_tests --test role_status_hud_tests --test world_map_runtime_tests --test render_frame_perf_tests`
- [x] Scoped lint, downstream check & format clean: `cargo clippy` with the same package/target flags plus `-- -D warnings`, `cargo check -p jx2-app -p jx2-world --tests`, and `cargo fmt -p jx2-render -p jx2-ui -p jx2-screens -- --check`
- [x] Sweep: `rg -n 'build_text_vertices' crates/jx2-ui/` returns 0 hits; all new cache fields have invalidation and consumers.

## Log (one line per work session, maximum 5)
- 2026-12-13 — Split from `TASK-22-86`; added `WorldMapRuntime::minimap_jpg_hash` caching, `RefCell` radar cache key, and stack-buffer HUD diffing.
- 2026-12-13: 4 Neon — Streamed UI text vertices via `emit_text_vertices`, cached `minimap_jpg_hash` & radar metadata, diff-guarded HUD sync with stack formatting, added 3 regression tests and `U-1` post-86 comparison; tests 327 passed; clippy/fmt clean
