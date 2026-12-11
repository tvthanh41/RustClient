# TASK-22-66B: Deduplicate action-independent NPC visual load failures in `WorldRenderBridge`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** None
- **Evidence:** [docs/evidence/mesh-nonfinite-vertex-sanitization.md](../../evidence/mesh-nonfinite-vertex-sanitization.md) — §1, §3 Class B (`FailedVisualEntry` `422×` log spam & PAK re-read churn)

## Goal
Prevent `WorldRenderBridge::reconcile_active_entities` from retrying action-independent `NormalNpc` load failures on every `LogicalAction` transition, eliminating repeated PAK reads and `WARN` log spam for the `335` legacy missing-asset `npcres` entries.

## STOP — report back, do not improvise, if:
- Any action-specific failure (such as `UnknownClip` for a specific `LogicalAction` when another action's clip exists) would be suppressed indefinitely by the failure key change.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `FailedVisualEntry` and `WorldRenderBridge::reconcile_active_entities` in `crates/jx2-world/src/render_bridge.rs`.

## Steps
### Step 1 — `crates/jx2-world/src/render_bridge.rs`, symbols `FailedVisualEntry`, `reconcile_active_entities`
1. Classify `VisualLoadError` (or the returned error) into action-independent failures (e.g., missing registry entry, missing/corrupt/invalid `.mesh`, `.mtl`, or `.ani` file) vs action-specific failures.
2. When a `NormalNpc` fails with an action-independent error, key/match the failure suppression in `self.failures` by `display_type` (e.g., store `action_independent: bool` on `FailedVisualEntry` and compare `display_type` regardless of `action` when `action_independent` is true) so stance transitions (`Stand`/`Walk`/`Run`/`Attack`/`Hurt`) honor `MAX_VISUAL_LOAD_ATTEMPTS` without re-reading the broken `.mesh`/`.mtl`/`.ani` or emitting new `tracing::warn!` lines.
3. Clear the failure entry automatically if the entity's `display_type` changes or the entity despawns.

Run: `cargo test -p jx2-world --test render_bridge_cache_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-world/tests/render_bridge_cache_tests.rs`
1. Add a test spawning a `NormalNpc` whose `display_type` has a missing/corrupt `.mesh` or `.mtl`, exhausting `MAX_VISUAL_LOAD_ATTEMPTS`, then transitioning through `Stand -> Walk -> Attack -> Hurt` across multiple `reconcile_active_entities` calls and asserting `load_attempts_total` does not increase.
2. Add a test verifying that changing `display_type` resets suppression and allows loading the new visual.

Run: `cargo test -p jx2-world --test render_bridge_cache_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-render/src/mesh.rs` (owned by `TASK-22-66A`).
- `crates/jx2-world/src/visual_resources.rs` (owned by `TASK-22-69A`).

## Done when
- [x] Action-independent `NormalNpc` failures do not re-attempt or re-warn across `LogicalAction` transitions (`crates/jx2-world/src/render_bridge.rs`).
- [x] Regression tests pass in `crates/jx2-world/tests/render_bridge_cache_tests.rs` (production caller: `WorldRenderBridge::reconcile_active_entities`).
- [x] Scoped tests pass: `cargo test -p jx2-world --test render_bridge_cache_tests --test render_bridge_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-world --test render_bridge_cache_tests --test render_bridge_tests -- -D warnings` and `cargo fmt -p jx2-world -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: 4 Neon — Deduplicated action-independent `NormalNpc` failures by `display_type` via `FailedVisualEntry::action_independent` in `render_bridge.rs` with 3 regression/boundary tests; 19 passed (10 cache + 9 bridge), clippy/fmt clean.
