# TASK-22-49A: Fix F3 `BtnInfoPad_4` overlap, sync `WndTitle` + tab gating, and bind Tab 1 (`Tin tức`, `0xc75537f6`) live player fields

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Issue #7: F3 secondary tabs broken / Tab 1 blank)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** TASK-22-48B (must be Completed)
- **Evidence:** [docs/evidence/f3-attribute-pad-and-hud-zorder.md](../../evidence/f3-attribute-pad-and-hud-zorder.md) — Addendum 4 (2026-12-09) §1, §2, §5 (`U-F3T-1` resolved in Addendum 5 -> TASK-22-50A/50B)

## Goal
Fix `AttributePad`'s 6px hit/draw overlap over `BtnInfoPad_4`, sync F3 `WndTitle` and legacy marriage tab gating (`BtnInfoPad_4` hidden when unmarried), promote Tab 1's 16 info fields + `txtCharm` to `WndPrefixText`, hide colliding/internal Tab 1 widgets, and bind live player data from `GameSession::local_player_base_info`.

## STOP — report back, do not improvise, if:
- `f3_character_sheet_tests.rs` or `f3_stat_allocation_tests.rs` relies on `AttributePad` z-order over `MainHead` (ensure `AttributePad` only stays below `BtnInfoPad_0..4` / header or clamp its overlap at `Top >= 51`? — wait: `AttributePad` has `Top=-1` so its top bar draws above `MainHead` at `x=378..556`; adjusting `BtnInfoPad_0..4` z-order / hit-test priority above `AttributePad` avoids breaking Tab 0 visual alignment).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "TabPage_1\|local_player_identity" -- crates/` confirms Tab 1 widgets and identity getters.

## Steps
### Step 1 — `crates/jx2-app/src/game_session.rs`, symbol `local_player_base_info` *(new)*
Add `pub struct LocalPlayerBaseInfo { pub name: String, pub reborn: u8, pub level: u16, pub faction: String, pub tong_name: String, pub tong_title: String, pub pk_value: i32, pub reputation: i32 }` and `pub fn local_player_base_info(&self) -> Option<LocalPlayerBaseInfo>` reading `WorldEntity::{name, level, route}` (`route_to_faction` helper), `tong_name` / `tong_title` (fallback `"Chưa"`), `local_pk_state().pk_value()`, and `faction_reputation` (leaving unsynced `U-F3T-1` fields documented in a concise comment citing Addendum 4).

### Step 2 — `crates/jx2-ui/src/item_screen.rs`, symbols `compose_legacy_f3_layout`, `bind_legacy_f3_widgets`, `set_f3_tab`, `draw_f3_overlay`
1. **Tab bar & overlap (`0x00705c90`, `0x00706ba1`):**
   - In `compose_legacy_f3_layout`, move `BtnInfoPad_0..4` (or keep `AttributePad` below `BtnInfoPad_0..4` in section order so `BtnInfoPad_4` at `x=378..384` receives clicks and renders cleanly above `AttributePad`!).
   - Disambiguate `BtnInfoPad_3` / `BtnInfoPad_4` short labels / `$Tip` so both don't collapse to `"Thông tin .."` (e.g. `"Sư đồ"` / `"Kết hôn"` or `$Tip` preserved).
   - Gate `BtnInfoPad_4` (`Thông tin kết hôn`) hidden by default when unmarried (`0x00706b3c`), shifting any later visible tabs cleanly, and update `WndTitle` from the active tab's `$WndTitle` in `set_f3_tab` (`0x00705d8a`).
2. **Tab 1 (`0xc75537f6`) cleanup & `WndPrefixText` promotion (`0x00706376`):**
   - In `bind_legacy_f3_widgets`: promote `TabPage_1_{Name,Id,Level,Faction,Title,Cultural,Reputation,FactionContri,WinCount,LoseCount,State,Tong,TongTitle,PKValue,Attrib,FactionPrestige,txtCharm,txtFightTeam}` to `WndClass::WndPrefixText` (when present) so `$PrefixText` renders (`text.rs:83`).
   - Hide unloaded/colliding/dropdown-internal Tab 1 widgets: `TabPage_1_Brother`, `TabPage_1_____txtFightTeam`, `TabPage_1_____btnFightTeam`, `TabPage_1_MatePic`, `TabPage_1_TxtMate`, `TabPage_1_ImgMate_0..4`, `TabPage_1_BtnScrollUp`, `TabPage_1_BtnScrollDown`, `TabPage_1_TitleList_List`, `TabPage_1_TitleList_Scroll`, `TabPage_1_TitleList_Scroll_Btn`.
   - In `draw_f3_overlay`: when `active_f3_tab == 1`, bind `local_player_base_info()` values (`Name`, `Level` = `"{reborn} chuyển {level} cấp"`, `Faction`, `Tong`, `TongTitle`, `LoseCount` PK, `State` Danh vọng, and `"0"`/`"-"` clean defaults for `U-F3T-1` fields) onto Tab 1's widgets or overlay draw items.

### Step 3 — `crates/jx2-ui/src/item_screen.rs` & `crates/jx2-screens/tests/f3_secondary_tabs_tests.rs` (401 lines)
Add tests verifying: `BtnInfoPad_4` right-edge `(x=380, y=40)` hits `BtnInfoPad_4` (when enabled) rather than `AttributePad`, `WndTitle` updates per tab, `BtnInfoPad_4` hides when unmarried, and Tab 1 renders visible `$PrefixText` labels + live player name/level/faction/tong/PK/reputation. *(Update `f3_secondary_tabs_tests.rs` Tab 4 test assertions if `BtnInfoPad_4` is gated hidden when unmarried — or add an explicit `set_f3_marriage_enabled` test knob!)*

Run: `cargo test -p jx2-ui --lib item_screen && cargo test -p jx2-screens --test f3_secondary_tabs_tests --test f3_character_sheet_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- Tabs 2, 3, 4 template/dummy sanitization (owned by TASK-22-49B).
- Remaining `U-F3T-1` protocol codecs & Tab 1 interactive actions (owned by TASK-22-50A and TASK-22-50B).

## Done when
- [x] Clicking `BtnInfoPad_4` right edge is not stolen by `AttributePad`, `WndTitle` tracks the active tab, and unmarried characters gate `BtnInfoPad_4` cleanly.
- [x] Tab 1 promotes all `m_InfoTexts` + `txtCharm` to `WndPrefixText`, hides colliding/internal widgets, and displays live player base info from `GameSession::local_player_base_info()`.
- [x] Scoped tests pass: `cargo test -p jx2-app --lib`, `cargo test -p jx2-ui --lib`, and `cargo test -p jx2-screens --lib --test f3_secondary_tabs_tests --test f3_character_sheet_tests --test f3_paperdoll_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-app -p jx2-ui -p jx2-screens --lib --test f3_secondary_tabs_tests --test f3_character_sheet_tests -- -D warnings` and `cargo fmt -p jx2-app -p jx2-ui -p jx2-screens -- --check`.

## Log
- 2026-12-10: Completed via auto-task-runner (`exec-9` `gemini-4-hydrogen-high`, `review-9-1` `gemini-4-neon-high` APPROVED).
