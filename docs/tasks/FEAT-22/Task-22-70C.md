# TASK-22-70C: Batch world overhead nameplates and HP bars into two grouped UI passes

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** None
- **Evidence:** [docs/evidence/render-and-frame-performance-audit.md](../../evidence/render-and-frame-performance-audit.md) — §1 Item #7 (`world_overlays.rs` 200–300 unbatched UI draw calls/frame)

## Goal
Collapse ~200–300 per-frame UI draw calls, scissor switches, and bind-group switches in `emit_world_overhead_overlays` down to ~2 batches by using `viewport_rect` for unclipped overhead elements and grouping quads before text.

## STOP — report back, do not improvise, if:
- Any overhead test in `world_overlays_seam_tests.rs` asserts exact per-entity draw-command interleaving order or per-HP-bar tight scissor bounds (keep tight scissor ONLY on clipped chat bubbles and multi-line stall banners; update any order-only test assertion only if needed to allow quad-pass-then-text-pass).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `emit_world_overhead_overlays`, `emit_ground_object_labels`, `emit_entity_overlay`, and `emit_combat_feedback` in `crates/jx2-screens/src/world_overlays.rs`.

## Steps
### Step 1 — `crates/jx2-screens/src/world_overlays.rs`, symbols `emit_world_overhead_overlays`, `emit_entity_overlay`, `emit_ground_object_labels`, `emit_combat_feedback`
1. Use `viewport_rect` as the scissor for overhead HP bars, backdrops, rings, quest markers, single-line nameplates, ground labels, and combat feedback numbers that do not require per-box clipping (retaining tight box scissor only for clipped chat bubbles / stall banners).
2. Emit world overhead items in two grouped passes inside `emit_world_overhead_overlays`:
   - Pass 1: all unclipped `SpriteAtlas` quads (HP bar backgrounds/fills, rings, backdrops, icons).
   - Pass 2: all unclipped `GlyphAtlas` texts (nameplates, titles, ground labels, combat feedback numbers), followed by any tight-scissored bubbles/banners.

Run: `cargo test -p jx2-screens --test world_overlays_seam_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-screens/tests/world_overlays_seam_tests.rs`
1. Add a test spawning `20` entities with HP bars + nameplates + ground labels + combat feedback and verifying `DrawList` items group cleanly into minimal consecutive `(scissor, source)` batches (`<= 4` UI batches for unclipped elements instead of `>= 60`).

Run: `cargo test -p jx2-screens --test world_overlays_seam_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-ui/src/render/renderer.rs` (owned by `TASK-22-68B` / `TASK-22-70B`).

## Done when
- [x] Overhead quads and unclipped texts emit in two grouped passes with shared `viewport_rect` scissor (`crates/jx2-screens/src/world_overlays.rs`).
- [x] Batch-count test passes in `world_overlays_seam_tests.rs` (production caller: `ScreenHost::draw_list -> emit_world_overhead_overlays`).
- [x] Scoped tests pass: `cargo test -p jx2-screens --test world_overlays_seam_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --test world_overlays_seam_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-12: 4 Neon — Batched unclipped overhead quads and texts in `world_overlays.rs` into two `viewport_rect`-scissored passes ahead of tight-scissored stall banners/chat bubbles and added 20-entity batch seam test; tests 6 passed; clippy/fmt clean
