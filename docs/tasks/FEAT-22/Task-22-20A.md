# TASK-22-20A: Replace invisible `\u{2014}` in F3, add `GameSession::local_player_identity()`, and bind `WndSubTitle`/`WndLabel`/EXP/5-Elements

- **Status:** `[x]` Completed
- **Severity:** `HIGH`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Audit Track 5 `T5-02`, `T5-03`, `T5-04`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** `TASK-22-19` (must be Completed)
- **Evidence:** [docs/evidence/f3-attribute-pad-and-hud-zorder.md](../../evidence/f3-attribute-pad-and-hud-zorder.md) — §2 (`WndSubTitle`, `WndLabel`, `TxtNextLevelExp`, 5-Element widgets, `\u{2014}` ASF glyph gap)

## Goal
Expose `GameSession::local_player_identity()`, replace all invisible `\u{2014}` placeholders in `item_screen.rs` with ASCII `"-"`, and render F3 identity (`WndSubTitle`, `WndLabel`), `TxtNextLevelExp`, and 5-Element attack/defend overlays cleanly.

## STOP — report back, do not improvise, if:
- Any test outside `item_equipment_effects_tests.rs:378` and `pak_skin_atlas_tests.rs:1929` asserts `"\u{2014}"` in F3 draw output.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-app/src/{game_session.rs, lib.rs}`, `crates/jx2-ui/src/item_screen.rs` (`draw_f3_overlay` `~1302`, `append_f3_exp_labels` `~2368-2426`), `crates/jx2-app/tests/item_equipment_effects_tests.rs:378`, and `crates/jx2-screens/tests/pak_skin_atlas_tests.rs:1929`.

## Steps
### Step 1 — `crates/jx2-app/src/{game_session.rs, lib.rs}`, add `LocalPlayerIdentity` & `local_player_identity()`
Define and re-export from `crates/jx2-app/src/lib.rs`:
```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalPlayerIdentity {
    pub name: String,
    pub sex: u8,        // 1 = male ("Nam"), 2 = female ("Nữ")
    pub level: u16,
    pub move_speed: u8,
}
```
Add `pub fn local_player_identity(&self) -> Option<LocalPlayerIdentity>` on `GameSession` reading from the local `WorldEntity` (`crates/jx2-world/src/entity.rs:315-328`).

### Step 2 — `crates/jx2-ui/src/item_screen.rs`, replace `\u{2014}` -> `"-"` & render F3 identity/EXP/5-Element overlays
1. Replace every `"\u{2014}"` / `'\u{2014}'` in `crates/jx2-ui/src/item_screen.rs` with `"-"` (ASCII hyphen renders in legacy ASF fonts).
2. In `draw_f3_overlay` (which receives immutable `&OpenScreen` and `&GameSession` directly from `host.rs:7878` — emit `DrawItem::Text` overlays matching `append_f3_exp_labels`):
   - `WndSubTitle`: local player `name` (fallback `"-"`).
   - `WndLabel`: `match id.sex { 1 => "Nam", 2 => "Nữ", _ => "-" }`.
   - `TxtNextLevelExp`: `"-"` (`// TODO(FEAT-22-20A): load level EXP table once evidence added`).
   - `txtElementDefend_0..4` and `txtElementAttack_0..4`: `"0"` (`// TODO(FEAT-22-20A): wire S2C 0x34 5-element tags once decoded`).

### Step 3 — Update `item_equipment_effects_tests.rs:378` & `pak_skin_atlas_tests.rs:1929`, and create `crates/jx2-screens/tests/f3_character_sheet_tests.rs`
1. Update `"\u{2014}"` -> `"-"` at `crates/jx2-app/tests/item_equipment_effects_tests.rs:378` and `crates/jx2-screens/tests/pak_skin_atlas_tests.rs:1929` (do NOT append new tests to `pak_skin_atlas_tests.rs`).
2. Create `crates/jx2-screens/tests/f3_character_sheet_tests.rs` verifying `WndSubTitle` (player name), `WndLabel` (`"Nam"`/`"Nữ"`), `TxtNextLevelExp` (`"-"`), `txtElementDefend_0..4` / `txtElementAttack_0..4` (`"0"`), and zero `\u{2014}` characters in F3 `DrawList`.

Run: `cargo test -p jx2-app --test item_equipment_effects_tests; cargo test -p jx2-screens --test f3_character_sheet_tests --test f3_stat_allocation_tests --test pak_skin_atlas_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- Legacy Vietnamese `[TextAttrs]` 25-row overlay & `[0, 2, 3, 1, 4]` stat reorder (owned by `TASK-22-20B`)
- F3 secondary tabs & 3D paperdoll (owned by `TASK-22-22A`/`22-22B`)

## Done when
- [x] `GameSession::local_player_identity()` exists, zero `\u{2014}` remain in `item_screen.rs`, and `WndSubTitle`/`WndLabel`/`TxtNextLevelExp`/5-Element overlays render on F3
- [x] `f3_character_sheet_tests`, `item_equipment_effects_tests`, `f3_stat_allocation_tests`, and `pak_skin_atlas_tests` pass (production caller: `ScreenHost::draw_list` -> `ItemScreenController::draw_list_with_screen_overlay`)
- [x] Scoped tests pass: `cargo test -p jx2-app --lib --test item_equipment_effects_tests`; `cargo test -p jx2-ui --lib`; `cargo test -p jx2-screens --lib --test f3_character_sheet_tests --test f3_stat_allocation_tests --test pak_skin_atlas_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-app --lib --test item_equipment_effects_tests -- -D warnings`; `cargo clippy -p jx2-ui --lib -- -D warnings`; `cargo clippy -p jx2-screens --lib --test f3_character_sheet_tests -- -D warnings`; `cargo fmt -p jx2-app -p jx2-ui -p jx2-screens -- --check`
- [x] Sweep: `git grep -n "2014" crates/jx2-ui/src/item_screen.rs` returns 0 hits
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-08: Completed and approved (added GameSession::local_player_identity, replaced all \u{2014} with '-', bound F3 WndSubTitle/WndLabel/TxtNextLevelExp/5-Element overlays; scoped tests + clippy + fmt green).
