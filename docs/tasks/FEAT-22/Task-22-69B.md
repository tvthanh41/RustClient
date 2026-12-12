# TASK-22-69B: Single-pass `SkeletalPose` evaluation, entity 2D frustum culling, and single-reconcile snapshot

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** [TASK-22-69A](Task-22-69A.md) (must be Completed)
- **Evidence:** [docs/evidence/render-and-frame-performance-audit.md](../../evidence/render-and-frame-performance-audit.md) — §1 Item #3 (5–22× redundant `evaluate_pose()`, zero entity culling, double reconcile, 5–6× `active_entities()`)

## Goal
Cut per-frame CPU skeletal pose work from ~550–800 evaluations down to 1 per visible model by extracting sockets directly from a single `SkeletalPose`, culling offscreen entities before pose evaluation, and reconciling once per frame.

## STOP — report back, do not improvise, if:
- `SkeletalPose` does not currently retain socket world matrices or bone global transforms needed for `pose.find_socket_matrix(...)`; report if `SkeletalPose` needs a new cached `socket_matrices` field and confirm impact on public callers.
- Viewport frustum culling clips tall mounted characters or oversized `.3e` effects with a ±256 px margin (verify margin accounts for camera zoom).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `Model3D::evaluate_pose` / `get_socket_world_matrix` / `PaperdollCharacter::update` (`crates/jx2-render/src/model.rs`), `apply_*_world_transform` (`crates/jx2-world/src/visual_transform.rs`), `advance_visuals` / `collect_scene_inner` (`crates/jx2-world/src/render_bridge.rs`), and `render_snapshot_with_offsets` (`crates/jx2-world/src/tick.rs`).

## Steps
### Step 1 — `crates/jx2-render/src/model.rs`, symbols `SkeletalPose`, `Model3D::evaluate_pose`, `Model3D::get_socket_world_matrix`, `PaperdollCharacter::update`
1. Include resolved socket transforms (or expose `SkeletalPose::socket_matrix(&self, name: &str)`) on `SkeletalPose` computed during the single `evaluate_pose()` pass so callers do not re-run `evaluate_pose()` per socket.
2. Update `PaperdollCharacter::update` to evaluate `mount` and `body` poses at most once when attaching rider/weapon transforms.

Run: `cargo test -p jx2-render --test model_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-world/src/visual_transform.rs` & `crates/jx2-world/src/render_bridge.rs` & `tick.rs`
1. In `apply_paperdoll_world_transform` and `apply_normal_npc_world_transform`, read attachment sockets from the already-evaluated `SkeletalPose` (or once per frame).
2. In `collect_scene_inner`, perform 2D viewport frustum culling (projecting entity `mps` with zoom-scaled ±256 px margin) before evaluating poses or pushing to `SceneQueue`, and read hand sockets (`read_hand_sockets`) only when an active `pos_slot ∈ {3, 4, 6}` skill effect targets that entity (reusing the single `body` pose!).
3. In `render_snapshot_with_offsets` (`tick.rs`), reconcile visuals once per frame and pass a single `active_entities` slice to `advance_visuals` and `collect_scene_inner`.

Run: `cargo test -p jx2-world --test render_bridge_tests --test tick_tests --test world_visual_transform_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-app/src/game_session.rs` or `crates/jx2-screens/src/host.rs` (owned by `TASK-22-69C`).

## Done when
- [x] Each visible model evaluates `evaluate_pose()` at most once per frame (`crates/jx2-render/src/model.rs`, `visual_transform.rs`, `render_bridge.rs`).
- [x] Offscreen entities outside the zoom-scaled viewport margin are culled before pose evaluation/submission; `render_snapshot_with_offsets` reconciles once.
- [x] Tests verify offscreen culling and single-pose socket consistency (production caller: `GameSession::render_snapshot_with_offsets -> WorldRenderBridge::collect_scene_inner`).
- [x] Scoped tests pass: `cargo test -p jx2-render --test model_tests` and `cargo test -p jx2-world --test render_bridge_tests --test tick_tests --test world_visual_transform_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render --test model_tests -p jx2-world --test render_bridge_tests --test tick_tests --test world_visual_transform_tests -- -D warnings` and `cargo fmt -p jx2-render -p jx2-world -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-12: 4 Neon — Implemented single-pass SkeletalPose socket extraction & SceneQueue pose reuse, zoom-scaled ±256 px 2D entity frustum culling, gated hand-socket reads, and single-reconcile snapshot; tests 49 passed (16 model + 26 world + 7 sfx/tex); clippy/fmt/check clean
