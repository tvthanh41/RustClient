# TASK-22-07B: Wire `KUiConnectInfo` (`0x83a1ad7d`) across `bishop_session`, `login`, and `ScreenHost`

- **Status:** `[x]` Completed
- **Severity:** `HIGH`
- **Complexity:** `[Complexity: High]`
- **Origin:** Planned (FEAT-22, Live Audit Track 2 `T2-02`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 2h — stop and re-plan before exceeding 3.5h
- **Depends on:** `TASK-22-07A` (must be Completed)
- **Evidence:** [docs/evidence/login-server-select-and-connect-info.md](../../evidence/login-server-select-and-connect-info.md) — §2 and Addendum (2026-12-07)

## Goal
Wire `ConnectInfoModal` into `BishopSession`, `LoginScreen`, and `ScreenHost` for all login/role/enter-world transitions (including all 3 enter-world failure paths and `LoginBg` preservation), eliminating silent errors and softlocks.

## STOP — report back, do not improvise, if:
- `sync_login_background` falls back to `"Init"` (`800x400`) when `KUiConnectInfo` is open over a hidden underlying screen.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-screens/src/{bishop_session.rs, login.rs, host.rs}` (`LEGACY_LOGIN_SHELL_HASHES`, `sync_login_background`, `bind_legacy_screen_widgets`, `is_login_or_role_script`, `draw_common_screen_overlay`, `return_to_login_on_disconnect`, `BishopEvent::EnterGameInfo`, `GameTransportEvent::Connected`).

## Steps
### Step 1 — `crates/jx2-screens/src/{bishop_session.rs, login.rs}`, typed auth error codes & `SubmitAttempt`
1. In `bishop_session.rs`: add `result_code: Option<u32>` on `BishopEvent::AuthFailed { message: String, result_code: Option<u32> }` (preserving existing `message` format with `"50003"` so `login_tests.rs:361` stays green). Add `pub fn auth_error_info_string_id(result_code: Option<u32>) -> u32` matching evidence Addendum §4 (`0x03 -> 5`, `0x04 | 0x0f -> 6`, `0x0a -> 14`, `0x0b -> 30`, `0x14 -> 12`, `None -> 2`, other -> `42`).
2. In `login.rs`: add `pub enum SubmitAttempt { Ready(RealmEntry, String, String), EmptyCredentials, Ignored }` and `pub fn try_submit_attempt(&mut self, ...) -> SubmitAttempt` (existing `try_prepare_submit` delegates to it) so `host.rs` distinguishes empty credentials (`InfoString[15]`) from `pending`.

### Step 2 — `crates/jx2-screens/src/host.rs`, wire `ConnectInfoModal` & all 9 transitions
1. Expand `LEGACY_LOGIN_SHELL_HASHES` from `[u32; 7]` to `[u32; 8]` including `LEGACY_CONNECT_INFO_HASH`.
2. Store `connect_info: ConnectInfoModal` and `active_login_bg: String` (default `"Login5"`) on `LoginState`. Update `sync_login_background` to remember the last non-connect-info screen's `LoginBg` in `active_login_bg` so `KUiConnectInfo` NEVER falls back to `"Init"`.
3. Call `bind_legacy_connect_info_widgets` in `bind_legacy_screen_widgets`, strip `SCRIPT_CONNECT_INFO_CONFIRM`/`SCRIPT_CONNECT_INFO_CANCEL` in `is_login_or_role_script`, call `connect_info.draw_overlay(screen, part)` in `draw_list` / `draw_common_screen_overlay`, and close/reset `connect_info` in `return_to_login_on_disconnect`.
4. Wire all transitions (in legacy PAK mode; synthetic mode keeps existing inline `StatusText` behavior):
   - Empty credentials on `Login` -> `Error { msg: InfoString[15], return_to: Login }`.
   - Valid `Login` submit -> `ConnectingAccount` (`InfoString[1]`).
   - `BishopEvent::AuthVerified` -> `FetchingRoles` (`InfoString[10]`).
   - `BishopEvent::AuthFailed { result_code, .. }` -> `Error { msg: InfoString[auth_error_info_string_id(result_code)], return_to: Login }`.
   - `BishopEvent::RoleList` -> hide `ConnectInfo`, open `KUiSelPlayer`.
   - `CreateRole` submit -> `CreatingRole` (`InfoString[8]`); `RoleCreateFailed` -> `Error { msg: InfoString[7], return_to: RoleSelect }`.
   - `SCRIPT_ROLE_ENTER` -> `EnteringWorld` (`InfoString[11]`, no buttons).
   - **All 3 enter-world failure paths** (`EnterGameInfo` with `world_bootstrap.is_none()`, `game_transport.connect` `Err`, `GameTransportEvent::Connected` with `world_bootstrap.is_none()` or `init_result` `Err`, plus `EnterGameFailed` / `GameTransportEvent::Failed`) -> `Error { return_to: RoleSelect }` (shows `ConfirmBtn`, no softlock!).
   - `SCRIPT_CONNECT_INFO_CANCEL` -> `login.bishop.disconnect()`, `login.screen.on_auth_failed("")`, hide `ConnectInfo`, return to `Login` (or `RoleSelect` if `CreatingRole`).
   - `SCRIPT_CONNECT_INFO_CONFIRM` -> hide `ConnectInfo`, return to `return_to` screen.

### Step 3 — `crates/jx2-screens/tests/connect_info_modal_tests.rs`, add state-machine seam tests
Create `crates/jx2-screens/tests/connect_info_modal_tests.rs` testing:
- Empty login credentials opens `0x83a1ad7d` with `InfoString[15]` and `ConfirmBtn` visible; clicking `ConfirmBtn` closes modal and restores `KUiLogin`.
- `AuthFailed(Some(0x03))` displays `InfoString[5]`; `CancelBtn` during `ConnectingAccount` disconnects Bishop and returns to `KUiLogin`.
- `EnterGameInfo` with `world_bootstrap == None` transitions from `EnteringWorld` to `Error { return_to: RoleSelect }` with `ConfirmBtn` visible (no softlock).
- `LoginBg` never reverts to `"Init"` while `KUiConnectInfo` is active.

Run: `cargo test -p jx2-screens --test connect_info_modal_tests --test login_tests --test login_flow_tests --test role_screen_tests --test role_creation_tests --test world_entry_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `connectings.ini` `[List]`/`[TopServers]` (owned by `TASK-22-08A`/`22-08B`)
- `ConfirmDeleteRole` stage (owned by `TASK-22-13`)

## Done when
- [x] All 9 transitions including all 3 enter-world failure paths route through `KUiConnectInfo` without `Init` background crop or softlock
- [x] `connect_info_modal_tests` passes (production caller: `ScreenHost::handle_input_inner` & `ScreenHost::tick` -> `ConnectInfoModal`)
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test connect_info_modal_tests --test login_tests --test login_flow_tests --test role_screen_tests --test role_creation_tests --test world_entry_tests --test economy_legacy_interactions_tests --test economy_legacy_skin_tests --test pak_skin_atlas_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test connect_info_modal_tests --test login_tests --test login_flow_tests --test role_screen_tests --test role_creation_tests --test world_entry_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-07: Completed and approved (scoped tests/clippy/fmt green; added hidden-edit blur behind KUiConnectInfo modal on review).
