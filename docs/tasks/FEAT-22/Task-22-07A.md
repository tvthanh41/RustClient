# TASK-22-07A: Implement standalone `KUiConnectInfo` (`0x83a1ad7d`) model, `InfoStringTable`, and `[Message]` overlay

- **Status:** `[x]` Completed
- **Severity:** `HIGH`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Audit Track 2 `T2-02`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** `TASK-22-06` (must be Completed)
- **Evidence:** [docs/evidence/login-server-select-and-connect-info.md](../../evidence/login-server-select-and-connect-info.md) — §2 and Addendum (2026-12-07)

## Goal
Create the standalone `crates/jx2-screens/src/connect_info.rs` module implementing `InfoStringTable`, `ConnectInfoModal` state machine, legacy `0x83a1ad7d` widget binding, and `[Message]` `Pos`/`Size` CSV overlay rendering, ready for `ScreenHost` wiring in `TASK-22-07B`.

## STOP — report back, do not improvise, if:
- `PakSpriteSource::archives()` does not expose `read_file_by_hash(u32)` for loading `\ui\Setting.ini` (`0x6fcaa162`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-screens/src/{lib.rs, login.rs}` and `crates/jx2-ui/src/tree/mod.rs` (`local_rect` ~line 1214).

## Steps
### Step 1 — `crates/jx2-screens/src/{connect_info.rs, lib.rs}`, create `connect_info` module
Create `crates/jx2-screens/src/connect_info.rs` and export it from `crates/jx2-screens/src/lib.rs`:
1. Constants:
   - `pub const LEGACY_CONNECT_INFO_HASH: u32 = 0x83a1_ad7d;`
   - `pub const LEGACY_UI_SETTING_INI_HASH: u32 = 0x6fca_a162;`
   - `pub const SCRIPT_CONNECT_INFO_CONFIRM: &str = "__jx2_connect_info_confirm";`
   - `pub const SCRIPT_CONNECT_INFO_CANCEL: &str = "__jx2_connect_info_cancel";`
2. `InfoStringTable`:
   - `pub fn from_archives(archives: &[PakArchive]) -> Self`: read `LEGACY_UI_SETTING_INI_HASH`, decode TCVN3 via `jx2_text::tcvn3_to_utf8`, parse `[InfoString]` numeric keys (`u32 -> String`), and fill missing keys from built-in fallback table covering IDs `1..=15, 20, 30, 31, 42` (verbatim from evidence Addendum §2).
   - `pub fn get(&self, id: u32) -> &str` (fallback `"..."` if unknown).
3. State types:
   - `pub enum ConnectReturnTarget { Login, RoleSelect }`
   - `pub enum ConnectInfoStage { Hidden, ConnectingAccount, FetchingRoles, CreatingRole, EnteringWorld, Error { message: String, return_to: ConnectReturnTarget } }`
   - `pub struct ConnectInfoModal { stage: ConnectInfoStage, strings: InfoStringTable }` with `show_progress`, `show_error`, `hide`, `stage()`, `is_visible()`, `active_message()`, `is_error()`.
4. `pub fn bind_legacy_connect_info_widgets(screen: &mut OpenScreen, stage: &ConnectInfoStage)`:
   - Always hide: `DelRoleBgImg`, `DelRole`, `CancelDelRole`, `Password`, `RoleName`, `ActiveCountUrl`, `BtnUnlock`, `ContinueBtn`, `WebBtn`.
   - Bind `ConfirmBtn` -> `SCRIPT_CONNECT_INFO_CONFIRM` and `CancelBtn` -> `SCRIPT_CONNECT_INFO_CANCEL`.
   - Visibility per stage:
     - `ConnectingAccount | FetchingRoles | CreatingRole`: show `CancelBtn`, hide `ConfirmBtn`.
     - `EnteringWorld`: hide both `ConfirmBtn` and `CancelBtn`.
     - `Error { .. }`: show `ConfirmBtn`, hide `CancelBtn`.
5. `pub fn draw_overlay(&self, screen: &OpenScreen, draw: &mut DrawList)`:
   - Note: `jx2-ui` does NOT parse `Pos`/`Size` into `widget.absolute` (`[Message]` is `0x0` `DATA_SECTION`). Read `widget.props.get_csv("Pos")` and `get_csv("Size")` on `"Message"` (fallback `RectI::new(234, 293, 338, 18)`), offset by `screen.tree.root().absolute` origin.
   - Draw `self.active_message()` centered (`h_align: 1, v_align: 1`, font `14`) using `MsgRedColor`/`MsgRedBorderColor` (`[255,0,0]` / `[0,0,0]`) when `is_error()`, else `MsgColor`/`MsgBorderColor` (`[0,0,0]` / `[202,230,171]`).

### Step 2 — Unit tests inside `crates/jx2-screens/src/connect_info.rs`
Add `#[cfg(test)] mod tests` verifying:
- `InfoStringTable::default()` resolves all IDs `1..=15, 20, 30, 31, 42` to non-empty Vietnamese strings.
- `bind_legacy_connect_info_widgets` hides `ActiveCountUrl` and `DelRole*` and toggles `ConfirmBtn`/`CancelBtn` across `ConnectingAccount`, `EnteringWorld`, and `Error`.
- `draw_overlay` emits centered text at `root_origin + (234, 293, 338, 18)` with red color on `Error`.

Run: `cargo test -p jx2-screens --lib connect_info`
Expect: all unit tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/{host.rs, bishop_session.rs, login.rs}` (owned by `TASK-22-07B`)
- `ConfirmDeleteRole` stage / `DelRole*` interactive flow (owned by `TASK-22-13`)

## Done when
- [x] `connect_info.rs` compiles with `InfoStringTable`, `ConnectInfoModal`, `bind_legacy_connect_info_widgets` (hiding `ActiveCountUrl`), and `Pos`/`Size` CSV `draw_overlay`
- [x] Unit tests in `connect_info::tests` pass (production caller: `ScreenHost` wired in `TASK-22-07B`)
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib connect_info`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-07: Completed and approved (scoped tests/clippy/fmt green).
