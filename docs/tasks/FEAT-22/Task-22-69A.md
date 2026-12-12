# TASK-22-69A: Unify `VisualAssetCache`, eliminate TGA existence decompression, add player clip fast path, and cache `.ani`-only durations

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 4h — stop and re-plan before exceeding 6h
- **Depends on:** [TASK-22-67C](Task-22-67C.md) (must be Completed)
- **Evidence:** [docs/evidence/render-and-frame-performance-audit.md](../../evidence/render-and-frame-performance-audit.md) — §1 Item #2 (uncached player visual rebuilds, full-TGA existence reads, 15× spawn duration spikes)

## Goal
Eliminate 150–500 ms spawn hitches and 10–40 ms player-action freezes by sharing a unified `VisualAssetCache` across NPCs and players, replacing full-TGA reads on existence checks with `contains_hash`/`exists`, adding a player animation-only clip-switch fast path, and caching `.ani`-only action durations.

## STOP — report back, do not improvise, if:
- `VfsLayer` (in `crates/jx2-vfs`) does not yet expose a non-decompressing `contains_hash`/`exists` helper for PAK/disk entries (if missing, report back before adding public API to `jx2-vfs` outside this task's file list).
- Player equipment/coat transitions share a `VisualRequestKey` field that would cause stale meshes if excluded from the fast-path guard.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `resolve_first_existing_texture_path` & `NpcVisualCache` (`crates/jx2-world/src/visual_resources.rs`), `build_player_visual_inner` (`crates/jx2-world/src/player_visual.rs`), `reconcile_active_entities` & `prepare_entity_durations` (`crates/jx2-world/src/render_bridge.rs`), and `apply_decoded_server_packet` (`crates/jx2-world/src/tick.rs`).

## Steps
### Step 1 — `crates/jx2-world/src/visual_resources.rs`, symbols `NpcVisualCache`, `resolve_first_existing_texture_path`, `resolve_subset_textures_from_mtl`
1. Replace `vfs.read_file_by_hash(hash).is_ok() || vfs.read_file(&candidate).is_ok()` in `resolve_first_existing_texture_path` with zero-decompression index/metadata existence checks (`vfs.contains_hash(hash) || ...`) and avoid OS `fs::read_dir` directory walks per miss when no disk override root is active.
2. Extend `NpcVisualCache` (or a shared `VisualAssetCache` field on it) to cache parsed `.mesh`, `.mtl`, `.ani`, and resolved `mtl_textures` per normalized virtual path across both `NormalNpc` and `PlayerPaperdoll` loaders.

### Step 2 — `crates/jx2-world/src/player_visual.rs`, symbols `build_player_visual_inner`, `load_animation`, `load_player_part`
1. Route player `.mesh`, `.mtl`, `.ani`, and `.mtl` texture resolution through the shared `NpcVisualCache` / `VisualAssetCache` instead of re-reading and re-parsing from VFS on every call.

### Step 3 — `crates/jx2-world/src/render_bridge.rs` & `crates/jx2-world/src/tick.rs`, symbols `reconcile_active_entities`, `prepare_entity_durations`, `apply_decoded_server_packet`
1. Add a player animation-only fast path in `reconcile_active_entities`: when `(figure, sex, body_type, mounted, equipment slots)` are unchanged and only `(action, skill_id, cast_stage, cast_seq)` changed, swap only the cached `.ani` clip on existing `head`/`body`/`leg`/`mount` models without rebuilding meshes or textures.
2. Rewrite `prepare_entity_durations` (called from `tick.rs`) to inspect only the cached `.ani` clip durations (never loading `.mesh`/`.mtl`/TGAs) and cache the `Vec<ClipDurationMetadata>` by `DurationIdentity` (`display_type` / `(body_type, mounted, weapon_kind)`).

Run: `cargo test -p jx2-world --test render_bridge_cache_tests --test world_player_visual_tests --test world_action_duration_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-render/src/model.rs` or `crates/jx2-world/src/visual_transform.rs` (owned by `TASK-22-69B`).
- `crates/jx2-app/` or `crates/jx2-screens/` (owned by `TASK-22-69C`).

## Done when
- [x] `resolve_first_existing_texture_path` never decompresses TGA bytes to test existence (`crates/jx2-world/src/visual_resources.rs`).
- [x] Player visuals share the asset cache, switch clips without mesh rebuilds, and `prepare_entity_durations` loads `.ani`-only with `DurationIdentity` caching.
- [x] Tests verify `load_attempts_total` / cache hit behavior on player clip switches and repeated entity spawns (production caller: `WorldRenderBridge::reconcile_active_entities`, `WorldState::apply_decoded_server_packet -> prepare_entity_durations`).
- [x] Scoped tests pass: `cargo test -p jx2-world --test render_bridge_cache_tests --test world_player_visual_tests --test world_action_duration_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-world --test render_bridge_cache_tests --test world_player_visual_tests --test world_action_duration_tests -- -D warnings` and `cargo fmt -p jx2-world -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-12: 4 Neon — Unified VisualAssetCache across NPC/player loaders, replaced TGA existence reads with contains_hash/exists, added player animation-only clip-switch fast path, and cached .ani-only durations by DurationIdentity; tests 24 scoped (45 with lib+leap_skill) passed; clippy/fmt clean
- 2026-12-12: 4 Neon — fix iteration 1: restored EmptyGeometry caller validation/eviction, evicted failing part mesh on InvalidPose, preserved looping elapsed_ms when coat_body<0, and ran full sibling test/clippy suite; tests 82 passed
