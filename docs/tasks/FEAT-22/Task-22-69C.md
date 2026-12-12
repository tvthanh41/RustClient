# TASK-22-69C: Sync camera post-tick before snapshot collection and gate closed-panel UI view builds

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** [TASK-22-69B](Task-22-69B.md) (must be Completed)
- **Evidence:** [docs/evidence/render-and-frame-performance-audit.md](../../evidence/render-and-frame-performance-audit.md) — §1 Item #3 (`rebuild_world_overlays` duplicate pass while moving) & Item #8 (closed-panel view allocs in `host.rs`)

## Goal
Sync the world camera after simulation stepping before collecting the `RenderFrame` snapshot so `rebuild_world_overlays` never has to recompute entity overlays a second time while moving, and skip allocating closed-panel view snapshots in `ScreenHost::tick_with`.

## STOP — report back, do not improvise, if:
- `stationary_camera_reconcile_tests.rs` or `world_tick_and_map_tests.rs` depends on pre-camera-sync ordering of `SmoothDrift` / camera reconciliation; verify camera sync invariants before moving the sync point.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `GameSession` (`crates/jx2-app/src/game_session.rs`) and `ScreenHost::tick_with` / `rebuild_world_overlays` (`crates/jx2-screens/src/host.rs`).

## Steps
### Step 1 — `crates/jx2-app/src/game_session.rs`, symbol `GameSession`
1. Separate simulation stepping from snapshot collection (or accept a camera-sync hook invoked after stepping and before `render_snapshot_with_offsets`) so `world.camera` has the exact post-tick viewport focus when `RenderFrame` and its entity overlays are generated.

Run: `cargo test -p jx2-app --lib`
Expect: all unit tests pass, 0 failed.

### Step 2 — `crates/jx2-screens/src/host.rs`, symbols `tick_with`, `draw_list`, `rebuild_world_overlays`
1. Sync `world.camera` using the post-tick focus before snapshot collection, removing the duplicate `rebuild_world_overlays` pass on movement frames.
2. Gate `guild_view()`, `party_view()`, `quest_log_view()`, and `merchant_shop_view()` allocations in `tick_with` on whether the corresponding UI panel is actually open (or dirty).

Run: `cargo test -p jx2-screens --test world_overlays_seam_tests --test world_tick_and_map_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/world_overlays.rs` (owned by `TASK-22-70C`).

## Done when
- [x] Moving frames compute entity overlays once with post-tick camera focus (`crates/jx2-app/src/game_session.rs`, `crates/jx2-screens/src/host.rs`).
- [x] Closed guild/party/quest/shop panels do not allocate view snapshots every frame.
- [x] Scoped tests pass: `cargo test -p jx2-app --lib` and `cargo test -p jx2-screens --test world_overlays_seam_tests --test world_tick_and_map_tests --test stationary_camera_reconcile_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-app --lib -p jx2-screens --test world_overlays_seam_tests --test world_tick_and_map_tests -- -D warnings` and `cargo fmt -p jx2-app -p jx2-screens -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-12: 4 Neon — Split GameSession::step_simulated/collect_render_frame so ScreenHost::tick_with syncs post-tick camera once before snapshot collection (removing rebuild_world_overlays) and gated closed guild/party/quest/shop view builds; tests 54 passed (10 app + 15 core screens + 29 panel screens); clippy/fmt clean
