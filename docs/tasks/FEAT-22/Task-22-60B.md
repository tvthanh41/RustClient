# TASK-22-60B: Preserve GameSession/F3 state across map changes, move trade clear into SyncWorld, and gate detached local MPS in ScreenHost

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, map-change session preservation & F3 / 3D paperdoll integration seam)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** TASK-22-60A (must be Completed), TASK-22-59B (must be Completed)
- **Evidence:** [docs/evidence/map-transition-local-player-lifecycle.md](../../evidence/map-transition-local-player-lifecycle.md) — §3–§4

## Goal
Ensure `GameSession` preserves F3 combat/damage stats and persistent session state (`quest`/`chat`/`party`/`guild`/`relations`) across map transitions while explicitly clearing trade rooms on `S2C 0x22`, and gate detached `local_player_mps` in `ScreenHost` so old-map coordinates never leak during the `0x22 -> 0x23/0x25` gap.

## STOP — report back, do not improvise, if:
- Any `jx2-app` or `jx2-screens` test other than `party_session_tests.rs:701` fails because it relied on `SyncWorld` clearing `quest`/`chat`/`party`/`guild`/`silver`.
- `local_player_mps` or `local_player_visual_mps` has callers that require coordinates while `region_slot == None`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `TASK-22-60A` (`WorldState::sync_world` local-player preservation) and `TASK-22-59B` are Completed.

## Steps
### Step 1 — `crates/jx2-app/src/game_session.rs`, symbol `GameSession::apply_decoded_server_packet` (`ServerPacket::SyncWorld` arm)
Explicitly call `self.trade.reset()`, `self.clear_trade_rooms()`, and `self.outbound_packets.retain(|pkt| !matches!(pkt, ClientPacket::Trade(_)))` inside `ServerPacket::SyncWorld` (since `prev_local_dw_id == after_local_dw_id` now skips the role-switch wipe block during same-character map transitions). Verify `prev_local_dw_id != after_local_dw_id` still resets session state on role switch (`PlayerNormalSync(new_id)`) and `ItemSessionReset`.

Run: `cargo test -p jx2-app --lib --test trade_session_tests --test item_session_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-screens/src/host.rs`, symbols `local_player_mps`, `local_player_visual_mps`
Return `None` from `local_player_mps` and `local_player_visual_mps` when `entity.region_slot.is_none()` so the frame window between `S2C 0x22` and `S2C 0x23`/`0x25` falls back to `subworld.center_region` instead of passing stale old-map coordinates to `WorldMapRuntime::load_map_if_changed` or the camera.

### Step 3 — `crates/jx2-app/tests/party_session_tests.rs` & `crates/jx2-screens/tests/map_change_f3_and_visual_tests.rs` *(new)*
1. Update `party_session_tests.rs` (`bound_player_with_unavailable_roster_reports_unavailable_and_rejects_actions`) to detach via `session.sim.world.unbind_local_player_counterpart(false)` instead of `SyncWorld`.
2. In `map_change_f3_and_visual_tests.rs`: drive `ScreenHost` / `GameSession` through login (`0x22`, `0x23`, `0x34` gear + outer/inner damage + combat attrs + effective stats), then simulate map change (`0x22` × 2 -> `0x23` without `0x34`), asserting: (a) `PlayerVisualRequest` retains equipped gear (NOT Lv1 default), (b) F3 `Ngoại công`/`Nội công` render numeric ranges (NOT `"-"`), (c) `local_player_mps` is `None` between `0x22` and `0x23`, and (d) trade rooms clear on `0x22`.

Run: `cargo test -p jx2-app --test party_session_tests && cargo test -p jx2-screens --test map_change_f3_and_visual_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `sync_reconciler_events` `ClearAll` quickbar reset (`combat_quickbar_tests.rs:256` relies on it).

## Done when
- [x] `GameSession` retains F3 attack/combat stats and `quest`/`chat`/`party`/`guild` across `S2C 0x22 -> 0x23`, clears trade on `0x22`, and `ScreenHost` ignores detached old-map `mps` before `0x23`/`0x25`.
- [x] `map_change_f3_and_visual_tests` passes (production caller: `GameSession::feed_tcp_frame -> apply_decoded_server_packet(SyncWorld) -> ScreenHost::tick`).
- [x] Scoped tests pass: `cargo test -p jx2-app --lib --test party_session_tests --test trade_session_tests --test combat_quickbar_tests --test combat_session_tests` and `cargo test -p jx2-screens --lib --test map_change_f3_and_visual_tests --test f3_character_sheet_tests --test world_tick_and_map_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-app -p jx2-screens --lib --test party_session_tests --test map_change_f3_and_visual_tests -- -D warnings` and `cargo fmt -p jx2-app -p jx2-screens -- --check`.
- [x] Sweep: `trade.reset()` is called directly in `ServerPacket::SyncWorld` (`crates/jx2-app/src/game_session.rs`).
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: Completed and reviewed (2 fix iterations, escalated to Hydrogen - High; gated `sync_world_camera_to_local_player`, `draw_world_overhead_overlays`, `minimap_player_position`, and `WorldMapOverlay::draw_markers` on `region_slot`); scoped tests, clippy, and fmt passed.
