# TASK-22-30B: Remove the F3 stat permutation and align the wire order to `[Str, Dex, Eng, Vit, Ins]`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Client Playtest Remediation — F3 attributes, stat order)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.0h — stop and re-plan before exceeding 2.0h
- **Depends on:** TASK-22-30-01, TASK-22-26-01, TASK-22-30-03 (must be Completed; they edit `entity.rs`, `item_screen.rs`, and `stat_allocation_session_tests.rs`)
- **Evidence:** [docs/evidence/character-equip-and-stat-actions.md](../../evidence/character-equip-and-stat-actions.md) — Addendum (2026-12-08) (`0x5164a4`, `0x733fb0`, `0x734400`, `0x50a930`, `SO2GameSvrD 0x5a95d8`); [docs/evidence/f3-attribute-pad-and-hud-zorder.md](../../evidence/f3-attribute-pad-and-hud-zorder.md) — Addendum 2 (2026-12-08) §5

## Goal
Delete `LEGACY_STAT_WIRE_ORDER` so F3 rows `_txt20.._txt24` and the `+`/`-` clicks use wire slots `0..=4` directly, and rename the `C2sPlayerAddProperty` fields to the real slot order `[Str, Dex, Eng, Vit, Ins]`. The `0x28` bytes on the wire do not change.

## STOP — report back, do not improvise, if:
- A snippet below does not match the code at its anchor symbol.
- `git grep -n "add_vitality\|add_dexterity\|add_energy" -- crates` hits a file other than `crates/jx2-protocol/src/player.rs` and `crates/jx2-screens/tests/f3_character_sheet_tests.rs` (another caller names these fields).
- Any non-UI crate permutes the 5-element stat array (the whole chain must be 1:1).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "LEGACY_STAT_WIRE_ORDER" -- crates` returns exactly 3 hits, all in `crates/jx2-ui/src/item_screen.rs`.

## Steps
### Step 1 — `crates/jx2-protocol/src/player.rs`, symbol `C2sPlayerAddProperty`
Rename and reorder fields, `new` parameters, `encode`, and `decode` (positional callers `C2sPlayerAddProperty::new(d[0], d[1], d[2], d[3], d[4])` keep compiling and keep their wire bytes):

```rust
/// `C2S_PlayerAddProperty` (`0x28`, 11 bytes): potential points added per slot `[Str, Dex, Eng, Vit, Ins]`
/// (docs/evidence/character-equip-and-stat-actions.md Addendum 2026-12-08).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sPlayerAddProperty {
    pub add_strength: i16,
    pub add_dexterity: i16,
    pub add_energy: i16,
    pub add_vitality: i16,
    pub add_insight: i16,
}
```
In `new(add_strength, add_dexterity, add_energy, add_vitality, add_insight)` update the doc line to `[Str, Dex, Eng, Vit, Ins]`, the negative-value array, and the `Self { .. }`. In `encode` write `add_strength`, `add_dexterity`, `add_energy`, `add_vitality`, `add_insight` in that order; in `decode` read into the same names in the same order. Also update the doc comment on `stat_15..stat_1d` of `S2cPlayerNormalSync` (`~lines 134-139`) to `[Str, Dex, Eng, Vit, Ins]`.

Run: `cargo test -p jx2-protocol --lib --test player_tests --test dispatcher_integration_tests`
Expect: all pass, 0 failed.

### Step 2 — `crates/jx2-world/src/entity.rs`, symbol `CharacterStatSync`
Change the two field comments (`confirmed_base`, `effective`) from `[Str, Vit, Dex, Eng, Ins]` to `[Str, Dex, Eng, Vit, Ins]`.

### Step 3 — `crates/jx2-ui/src/item_screen.rs`, symbols `STAT_LABELS`, `LEGACY_STAT_WIRE_ORDER`, F3 text-attr rows, `+`/`-` hit handling
1. Replace lines `750-752` with:

```rust
const STAT_LABELS: [&str; STAT_COUNT] = ["Str", "Dex", "Eng", "Vit", "Ins"];
```
2. In `append_f3_legacy_text_attrs` replace `let wire_idx = LEGACY_STAT_WIRE_ORDER[i - 19];` with `let wire_idx = i - 19;`.
3. In the click handler (`~lines 1843-1850`) delete the `legacy_mode` binding and the `to_wire_idx` closure, and use `row_idx` directly: `StatHit::Add(row_idx) => { let idx = row_idx; ... }` (and likewise `StatHit::Sub(row_idx)`); remove any remaining `to_wire_idx(..)` call.

Run: `cargo test -p jx2-ui --lib --test item_screen_geometry_tests`
Expect: all pass, 0 failed.

### Step 4 — update existing assertions (existing lines only)
- `crates/jx2-screens/tests/f3_stat_allocation_tests.rs` (759 lines): `~345` and `~686` `"Bulk Vit: 10_"` -> `"Bulk Dex: 10_"`; `~366` `"Vit: 27"` -> `"Dex: 27"`; `~418` `"Dex: 10"` -> `"Eng: 10"`; `~710` `"Vit: 20"` -> `"Dex: 20"`; refresh the nearby comments (`~307, 357, 405, 435`).
- `crates/jx2-screens/tests/f3_character_sheet_tests.rs` (638 lines): `~371-380` and `~490-500` (`[11, 22, 33, 44, 55]`) expect `Sức mạnh 11`, `Thân pháp 22`, `Nội công 33`, `Gân cốt 44`, `Linh hoạt 55`; the test at `~531-638` feeds `S2C 0x34` tags `0x34..=0x38 = [1609, 513, 425, 1048, 295]`, asserts those values display in rows `_txt20.._txt24`, clicks `+` on row 1 (`Thân pháp`) and asserts the sent packet equals `C2sPlayerAddProperty { add_strength: 0, add_dexterity: 1, add_energy: 0, add_vitality: 0, add_insight: 0 }` (replace the old field names at `~628-632`).
- `crates/jx2-app/tests/stat_allocation_session_tests.rs` (288 lines): comments at `~268, 277` say `Dex +2` instead of `Vit +2`.

Run: `cargo test -p jx2-world --test stat_equip_sync_tests`; `cargo test -p jx2-app --test stat_allocation_session_tests`; `cargo test -p jx2-screens --test f3_character_sheet_tests --test f3_stat_allocation_tests`
Expect: all pass, 0 failed.

## Do NOT touch
- Rows `_txt5.._txt19`, 5-element widgets, `TxtNextLevelExp`, `_txt1` clip (TASK-22-30C); `combat_attrs` (TASK-22-30-01/02).

## Done when
- [x] F3 rows `_txt20.._txt24` show `[1609, 513, 425, 1048, 295]` as `Sức mạnh`, `Thân pháp`, `Nội công`, `Gân cốt`, `Linh hoạt`; `+` on row 1 sends `C2sPlayerAddProperty { add_dexterity: 1, .. }`.
- [x] Test (the `~531-638` test in `f3_character_sheet_tests.rs`, renamed `f3_stat_rows_are_wire_order_and_plus_targets_dexterity`) passes (production caller: `ItemScreenController::handle_pointer -> StatAllocationDraft::on_add -> GameSession` stat commit -> `C2sPlayerAddProperty`).
- [x] Scoped tests pass: `cargo test -p jx2-protocol --lib --test player_tests --test dispatcher_integration_tests`; `cargo test -p jx2-world --test stat_equip_sync_tests`; `cargo test -p jx2-app --test stat_allocation_session_tests`; `cargo test -p jx2-ui --lib --test item_screen_geometry_tests`; `cargo test -p jx2-screens --test f3_character_sheet_tests --test f3_stat_allocation_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-protocol --lib --test player_tests --test dispatcher_integration_tests -- -D warnings`; `cargo clippy -p jx2-world --test stat_equip_sync_tests -- -D warnings`; `cargo clippy -p jx2-app --test stat_allocation_session_tests -- -D warnings`; `cargo clippy -p jx2-ui --lib --test item_screen_geometry_tests -- -D warnings`; `cargo clippy -p jx2-screens --test f3_character_sheet_tests --test f3_stat_allocation_tests -- -D warnings`; `cargo fmt -p jx2-protocol -p jx2-world -p jx2-app -p jx2-ui -p jx2-screens -- --check`
- [x] Sweep: `git grep -n "LEGACY_STAT_WIRE_ORDER" -- crates` returns 0 hits; `git grep -n "add_vitality" -- crates` returns only `crates/jx2-protocol/src/player.rs` and `crates/jx2-screens/tests/f3_character_sheet_tests.rs`.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-09: Implemented Task-22-30B (aligned `C2sPlayerAddProperty` and F3 rows/clicks to `[Str, Dex, Eng, Vit, Ins]`, removed `LEGACY_STAT_WIRE_ORDER`); scoped tests passed (`jx2-protocol` 18+13+15, `jx2-world` 6, `jx2-app` 5, `jx2-ui` 149+2, `jx2-screens` 5+10), scoped clippy `-D warnings` and `cargo fmt --check` clean.
