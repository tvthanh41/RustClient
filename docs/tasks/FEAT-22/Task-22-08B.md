# TASK-22-08B: Wire multi-region filtering, multi-column `NewList`/`RegionList` grid, and double-click confirm in `KUiSelServer`

- **Status:** `[x]` Completed
- **Severity:** `MEDIUM`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Audit Track 2 `T2-03`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** `TASK-22-08A` (must be Completed)
- **Evidence:** [docs/evidence/login-server-select-and-connect-info.md](../../evidence/login-server-select-and-connect-info.md) — §3 (`KUiSelServer` `RegionList`, `ServerList`, `NewList`)

## Goal
Render and hit-test `RegionList`, `ServerList`, and `NewList` in `KUiSelServer` using a single shared multi-column (`NumColumn`/`ColumnFirst`) grid helper, region-scoped `step_realm`, and double-click-to-confirm on `ServerList`/`NewList`.

## STOP — report back, do not improvise, if:
- `0x2a89b2eb` widget rects for `RegionList`, `ServerList`, or `NewList` have zero width or height.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-screens/src/{login.rs, host.rs}` (`draw_realm_select_overlay`, `select_realm_at`, `step_realm`) and `crates/jx2-screens/tests/pak_skin_atlas_tests.rs:855`.

## Steps
### Step 1 — `crates/jx2-screens/src/login.rs`, multi-region state, shared grid helper & double-click tracking
1. Store `catalog: RealmCatalog`, `selected_region: usize`, `selected_server: usize`, and `last_realm_click: Option<(RealmClickTarget, u32)>` (`const DOUBLE_CLICK_MS: u32 = 450;`) on `LoginScreen`.
2. Define a single shared cell-rect helper `grid_cell_rect(bounds: RectI, index: usize, total: usize, num_cols: usize, column_first: bool, row_height: i32) -> RectI` reading `NumColumn` (default `1`) and `ColumnFirst` (default `false`) from widget props — used by **BOTH** `draw_realm_select_overlay` and `select_realm_at` (CPU hit-test == GPU draw invariant!).
3. Update `draw_realm_select_overlay`:
   - `RegionList`: render `catalog.regions` names using `grid_cell_rect` (`NumColumn=3, ColumnFirst=1`).
   - `ServerList`: render `catalog.regions[selected_region].servers` names.
   - `NewList`: render `catalog.top_servers` names using `grid_cell_rect` (`NumColumn=4`).
4. Update `select_realm_at(screen, pos, now_ms) -> RealmClickOutcome` (`None | Selected | DoubleClickedConfirm`):
   - Clicking `RegionList` switches `selected_region`, resets `selected_server = 0`, returns `Selected` (NEVER `DoubleClickedConfirm`).
   - Clicking `ServerList` or `NewList` selects the server (and matching region for `NewList`); if the same `(target, index)` is clicked again within `DOUBLE_CLICK_MS`, returns `DoubleClickedConfirm`.
5. Update `step_realm(delta)` (`~line 321`) to step `selected_server` within the active region's servers.

### Step 2 — `crates/jx2-screens/src/host.rs`, handle `DoubleClickedConfirm`
When `select_realm_at` returns `RealmClickOutcome::DoubleClickedConfirm`, execute the same transition as clicking `Login` on `KUiSelServer` (close `LEGACY_REALM_SELECT_HASH`, open `LEGACY_LOGIN_HASH` non-modal).

### Step 3 — `crates/jx2-screens/tests/realm_select_catalog_tests.rs`, add multi-region & double-click tests
Create `crates/jx2-screens/tests/realm_select_catalog_tests.rs` verifying:
- Switching `RegionList` filters `ServerList` to the chosen region's servers.
- Clicking an entry in multi-column `NewList` (`NumColumn=4`) selects the corresponding region & server.
- Double-clicking a `ServerList` or `NewList` entry within `450` ms advances to `KUiLogin`, while double-clicking `RegionList` does NOT.
- Verify `pak_skin_atlas_tests.rs:855` (`"Cụm máy chủ"` passes via `RealmCatalog::from_flat`; update only if broken, do NOT append new tests there).

Run: `cargo test -p jx2-screens --test realm_select_catalog_tests --test login_flow_tests --test pak_skin_atlas_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-ui/src/widgets/list.rs` (multi-column layout is self-contained in `login.rs`)
- Keyboard `Tab`/`Enter`/`Esc` ergonomics (owned by `TASK-22-09`)

## Done when
- [x] `RegionList`, `ServerList`, and `NewList` share one multi-column `grid_cell_rect` helper, region selection filters `ServerList`, and double-click on `ServerList`/`NewList` opens `KUiLogin`
- [x] `realm_select_catalog_tests` passes (production caller: `ScreenHost::handle_input_inner` & `draw_list` -> `LoginScreen::select_realm_at` / `draw_realm_select_overlay`)
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test realm_select_catalog_tests --test login_flow_tests --test login_tests --test pak_skin_atlas_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test realm_select_catalog_tests --test login_flow_tests --test login_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-07: Completed and approved (shared grid_cell_rect, multi-region filtering, NewList/ServerList double-click confirm; fixed stale last_realm_click resets & region-keyed click target on review; scoped tests/clippy/fmt green).
