# TASK-22-22A: Load and wire F3 secondary tabs (`BtnInfoPad_0..4` -> `0xc75537f6`, `0x8c1b9a5e`, `0xe88e6ea9`, `0x7da8d02b`)

- **Status:** `[x]` Completed
- **Severity:** `MEDIUM`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Audit Track 5 `T5-09`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** `TASK-22-20B` (must be Completed)
- **Evidence:** [docs/evidence/f3-attribute-pad-and-hud-zorder.md](../../evidence/f3-attribute-pad-and-hud-zorder.md) — Addendum §3 (all 5 `KUiPlayerInfoFrame` tab INIs & PAK hashes)

## Goal
Compose all 4 verified F3 secondary tab INIs (`0xc75537f6`, `0x8c1b9a5e`, `0xe88e6ea9`, `0x7da8d02b`) into `LEGACY_F3_FRAME_HASH` under non-colliding prefixed containers (`TabPage_1..TabPage_4`) and wire `BtnInfoPad_0..4` tab switching in `item_screen.rs` and `host.rs`.

## STOP — report back, do not improvise, if:
- Any of the 4 secondary tab INI hashes (`0xc75537f6`, `0x8c1b9a5e`, `0xe88e6ea9`, `0x7da8d02b`) fails to parse from `shiina.pak` / `ui.pak`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-ui/src/item_screen.rs` (`compose_legacy_f3_layout` `~180-246`, `BtnInfoPad_0..4`) and `crates/jx2-screens/src/host.rs` (`SCRIPT_F3_CLOSE` `~6647`).

## Steps
### Step 1 — `crates/jx2-ui/src/item_screen.rs`, compose prefixed `TabPage_1..4` containers & active-tab state
1. Define constants:
   - `pub const LEGACY_F3_TAB1_BASE_INFO_HASH: u32 = 0xc755_37f6;` (`Tin tức`)
   - `pub const LEGACY_F3_TAB2_PET_HASH: u32 = 0x8c1b_9a5e;` (`Thú nuôi`)
   - `pub const LEGACY_F3_TAB3_MASTER_PRENTICE_HASH: u32 = 0xe88e_6ea9;` (`Thông tin sư đồ`)
   - `pub const LEGACY_F3_TAB4_MARRIAGE_HASH: u32 = 0x7da8_d02b;` (`Thông tin kết hôn`)
   - `pub const SCRIPT_F3_TAB_0..4` (`"__jx2_f3_tab_0"` .. `"__jx2_f3_tab_4"`).
2. Extend `compose_legacy_f3_layout` to accept optional `tab_docs: [Option<&LayoutDoc>; 4]` (tabs `1..=4`):
   - Rename each tab's `[Main]` section to `TabPage_{idx}` (parented to frame `Main`) and prefix every child section name & `._Parent` with `TabPage_{idx}_` so `[Main]` and child names never collide across tabs!
   - Hide `TabPage_1..TabPage_4` by default (Tab `0` active).
3. Track `active_f3_tab: u8` (default `0`, `0..=4`) on `ItemScreenController`; add `pub fn set_f3_tab(&mut self, screen: &mut OpenScreen, tab: u8)`:
   - Enable `BtnInfoPad_0..4`, bind each to `SCRIPT_F3_TAB_0..4`, set `WidgetFlags::CHECKED` only on `BtnInfoPad_{tab}`.
   - When `tab == 0`: show Tab 0 equip/attribute widgets (`AttributePad`, equip slots, etc.) and hide `TabPage_1..4`.
   - When `tab in 1..=4`: hide Tab 0 equip/attribute widgets (`AttributePad`, equip slots, `draw_f3_overlay` skips `[TextAttrs]` & equip slots), show only `TabPage_{tab}`.

### Step 2 — `crates/jx2-screens/src/host.rs`, load tab docs & dispatch `SCRIPT_F3_TAB_0..4`
1. Pass the 4 tab `LayoutDoc`s from `PakSpriteSource` into `compose_legacy_f3_layout` when loading `LEGACY_F3_FRAME_HASH`.
2. In `handle_input_inner` (next to `SCRIPT_F3_CLOSE` `~line 6647`), dispatch `SCRIPT_F3_TAB_0..4` -> `item_screens.set_f3_tab(screen, tab)`.

### Step 3 — `crates/jx2-screens/tests/f3_secondary_tabs_tests.rs`, add tab-switching tests
Create `crates/jx2-screens/tests/f3_secondary_tabs_tests.rs` verifying:
- Opening F3 defaults to Tab 0 (`BtnInfoPad_0` checked, `TabPage_1..4` hidden, `[Main]` resolves to frame root without collision).
- Clicking `BtnInfoPad_1..4` switches active tab, checks the clicked button, hides `AttributePad`/equip slots, and shows only `TabPage_{tab}`; clicking `BtnInfoPad_0` restores Tab 0.

Run: `cargo test -p jx2-ui --lib; cargo test -p jx2-screens --test f3_secondary_tabs_tests --test f3_character_sheet_tests --test pak_skin_atlas_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- F3 3D paperdoll preview & `UiRenderer` external textures (owned by `TASK-22-22B`)

## Done when
- [x] All 4 verified secondary F3 tab INIs compose under `TabPage_1..4` without `[Main]` collisions, and clicking `BtnInfoPad_0..4` toggles active tab cleanly
- [x] `f3_secondary_tabs_tests` passes (production caller: `ScreenHost::handle_input_inner` -> `ItemScreenController::set_f3_tab`)
- [x] Scoped tests pass: `cargo test -p jx2-ui --lib`; `cargo test -p jx2-screens --lib --test f3_secondary_tabs_tests --test f3_character_sheet_tests --test pak_skin_atlas_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-ui --lib -- -D warnings`; `cargo clippy -p jx2-screens --lib --test f3_secondary_tabs_tests -- -D warnings`; `cargo fmt -p jx2-ui -p jx2-screens -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-08: Composed F3 secondary tab INIs (`0xc75537f6`, `0x8c1b9a5e`, `0xe88e6ea9`, `0x7da8d02b`) into `TabPage_1..4` and wired `BtnInfoPad_0..4` switching via `set_f3_tab` + `f3_secondary_tabs_tests.rs`; scoped tests, clippy, fmt, and Neon-High review approved.
