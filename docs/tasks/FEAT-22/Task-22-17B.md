# TASK-22-17B: Load, normalize, open, and wire `KUiInteractiveBar` (`0xf9a4d907`) existing target-action handlers

- **Status:** `[x]` Completed
- **Severity:** `MEDIUM`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Audit Track 4 `T4-06`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** `TASK-22-17A` (must be Completed)
- **Evidence:** [docs/evidence/minimap-radar-and-world-hud-assembly.md](../../evidence/minimap-radar-and-world-hud-assembly.md) — Addendum §4 (`0xf9a4d907` 23 sections, `BntJiaoHu1..10`, unparented `BntJiaoHu`/`ImgEnergyProcess`)

## Goal
Normalize `KUiInteractiveBar` (`0xf9a4d907`) by reparenting `BntJiaoHu`/`ImgEnergyProcess` to `WndMain` while preserving `WndMain_01..03`, wire `BtnExpand`/`BtnUnexpand` collapse toggle, and connect the 4 existing target-action handlers (`Trade`, `Party`, `InspectStall`, `Whisper`).

## STOP — report back, do not improvise, if:
- Any of `request_trade_with_target`, `party_action_for_target`, `request_party_action`, or `inspect_stalling_entity` in `host.rs` changes signature.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-screens/src/host/world_huds.rs` and `crates/jx2-screens/src/host.rs` (`request_trade_with_target` `~1750`, `request_party_action` `~2216`, `inspect_stalling_entity` `~5744`, `world.session.sim.world.selected_entity()`).

## Steps
### Step 1 — `crates/jx2-screens/src/host/world_huds.rs`, normalize & bind `KUiInteractiveBar`
1. Define `pub const LEGACY_INTERACTIVE_BAR_HASH: u32 = 0xf9a4_d907;` and script constants (`SCRIPT_INTERACTIVE_EXPAND`, `SCRIPT_INTERACTIVE_UNEXPAND`, `SCRIPT_INTERACTIVE_TRADE`, `SCRIPT_INTERACTIVE_PARTY`, `SCRIPT_INTERACTIVE_STALL`, `SCRIPT_INTERACTIVE_WHISPER`).
2. `prepare_legacy_interactive_bar_layout(doc: &mut LayoutDoc)`:
   - **Preserve `WndMain_01..03`** (`[WndMain]` has `AutoAglin=1`).
   - Reparent unparented `BntJiaoHu` and `ImgEnergyProcess` to `._Parent = WndMain`.
   - Strip/hide metadata sections `UiConfig` and `test`.
3. `bind_legacy_interactive_bar_widgets(screen: &mut OpenScreen, expanded: bool)`:
   - Toggle visibility of `BtnUnexpand` (visible when `expanded`) vs `BtnExpand` (visible when `!expanded`) and action buttons `BntJiaoHu1..10` (`expanded`).
   - Bind existing handlers:
     - `BntJiaoHu1` (`Giao dịch`) -> `SCRIPT_INTERACTIVE_TRADE`
     - `BntJiaoHu2` (`Tổ đội`) -> `SCRIPT_INTERACTIVE_PARTY`
     - `BntJiaoHu4` (`Xem bày bán`) -> `SCRIPT_INTERACTIVE_STALL`
     - `BntJiaoHu7` (`Chat mật`) -> `SCRIPT_INTERACTIVE_WHISPER`
   - Mark unimplemented buttons disabled (`WidgetFlags::DISABLED`, `// TODO(FEAT-22-17B): Friend/ViewEquip/Follow/Battlefield/Help handlers not yet in ScreenHost`): `BntJiaoHu3`, `BntJiaoHu5`, `BntJiaoHu6`, `BntJiaoHu9`, `BntJiaoHu10`.

### Step 2 — `crates/jx2-screens/src/host.rs`, open on world entry & dispatch scripts
1. Open `LEGACY_INTERACTIVE_BAR_HASH` in `ensure_persistent_hud_open`; track `interactive_bar_expanded: bool` (default `true`) on `WorldItems`.
2. Dispatch scripts in `handle_input_inner` using `world.session.sim.world.selected_entity()`:
   - `EXPAND`/`UNEXPAND`: toggle `interactive_bar_expanded` and re-apply `bind_legacy_interactive_bar_widgets`.
   - `TRADE`: `self.request_trade_with_target(dw_id)`.
   - `PARTY`: `party_action_for_target` + `self.request_party_action(...)`.
   - `STALL`: `self.inspect_stalling_entity(dw_id)`.
   - `WHISPER`: prefill `format!("/{name} ")` in chat input when target has a non-empty name.

### Step 3 — `crates/jx2-screens/tests/world_huds_tests.rs`, add interactive bar tests
Add tests verifying `BntJiaoHu`/`ImgEnergyProcess` reparenting, `BtnExpand`/`BtnUnexpand` visibility toggle, disabled unimplemented buttons (`BntJiaoHu3/5/6`), and clicking `BntJiaoHu1` (Trade) / `BntJiaoHu7` (Whisper) with a selected target.

Run: `cargo test -p jx2-screens --test world_huds_tests --test pak_skin_atlas_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- Implementing new Friend/Follow/ViewEquip protocol handlers in `jx2-app` (deferred `TODO(FEAT-22-17B)`)
- `ScreenLayer::Hud` (owned by `TASK-22-19`)

## Done when
- [x] `KUiInteractiveBar` (`0xf9a4d907`) opens on world entry, reparents `BntJiaoHu`/`ImgEnergyProcess`, preserves `WndMain_01..03`, toggles collapse, and dispatches Trade/Party/Stall/Whisper
- [x] Interactive bar tests pass in `world_huds_tests` (production caller: `ScreenHost::ensure_persistent_hud_open` & `handle_input_inner`)
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test world_huds_tests --test pak_skin_atlas_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test world_huds_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-08: Completed and approved (loaded, normalized, opened, and wired KUiInteractiveBar 0xf9a4d907 with non-local player guard on Trade/Party/Stall/Whisper; 50 scoped tests + clippy + fmt green).
