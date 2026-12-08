# TASK-22-30B: Fix `LEGACY_STAT_WIRE_ORDER` stat scramble to 1:1 `[Str, Dex, Eng, Vit, Ins]` across F3 UI & stat allocation

- **Status:** `[ ]` Planned
- **Severity:** `CRITICAL`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Client Playtest Remediation — F3 Character Attributes, Layer B)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.0h — stop and re-plan before exceeding 2.0h
- **Depends on:** `TASK-22-22-01` (must be Completed)
- **Evidence:** [docs/evidence/character-equip-and-stat-actions.md](../../evidence/character-equip-and-stat-actions.md) — Addendum (2026-12-08) (`0x5164a4`, `0x733fb0`, `0x734400`, `0x50a930`, `SO2GameSvrD 0x5a95d8`)

## Goal
Replace the incorrect `LEGACY_STAT_WIRE_ORDER = [0, 2, 3, 1, 4]` permutation with the verified 1:1 wire order `[0, 1, 2, 3, 4]` (`[Str, Dex, Eng, Vit, Ins]`) so F3 displays `Thân pháp`, `Nội công`, and `Gân cốt` accurately and `+`/`-` allocation clicks send `C2S 0x28` to the right stat slot.

## STOP — report back, do not improvise, if:
- Any non-UI crate (`jx2-protocol`, `jx2-world`, `jx2-app`) permutes the 5-element stat array differently from `[0, 1, 2, 3, 4]` — audit all references to `LEGACY_STAT_WIRE_ORDER`, `STAT_LABELS`, and `C2sPlayerAddProperty` field names across `crates/`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-ui/src/item_screen.rs` (`LEGACY_STAT_WIRE_ORDER` `~line 750-755`, `STAT_LABELS`, `~line 1649`, `~line 1845`) and `crates/jx2-protocol/src/player.rs` (`C2sPlayerAddProperty`).

## Steps
### Step 1 — `crates/jx2-ui/src/item_screen.rs` & `crates/jx2-protocol/src/player.rs`, align 5-stat order to `[Str, Dex, Eng, Vit, Ins]`
1. In `crates/jx2-ui/src/item_screen.rs`:
   - Change `LEGACY_STAT_WIRE_ORDER` to `[0, 1, 2, 3, 4]` (or remove the permutation cleanly and index directly `0..5`) and update `STAT_LABELS` to `["Str", "Dex", "Eng", "Vit", "Ins"]`.
   - Ensure `append_f3_legacy_text_attrs` (`_txt20.._txt24`) and `+`/`-` row hit-testing (`~line 1845`) both map rows `0..=4` linearly to wire slots `0..=4`.
2. Update doc comments on `C2sPlayerAddProperty` (`crates/jx2-protocol/src/player.rs`) and `WorldEntity` stat arrays (`crates/jx2-world/src/entity.rs`) to document `[Str, Dex, Eng, Vit, Ins]` (`0..=4`) citing `character-equip-and-stat-actions.md` Addendum (2026-12-08).

### Step 2 — Update affected stat-order tests across `jx2-world`, `jx2-app`, `jx2-screens`
1. Update tests in `crates/jx2-screens/tests/f3_character_sheet_tests.rs`, `crates/jx2-screens/tests/f3_stat_allocation_tests.rs`, `crates/jx2-app/tests/stat_allocation_session_tests.rs`, and `crates/jx2-world/tests/stat_equip_sync_tests.rs` that asserted the old `[0, 2, 3, 1, 4]` permutation, and add an explicit assertion that `S2C 0x34` tags `0x34..=0x38` = `[1609, 513, 425, 1048, 295]` display as `Sức mạnh 1609`, `Thân pháp 513`, `Nội công 425`, `Gân cốt 1048`, `Linh hoạt 295` and clicking `+` on row 1 (`Thân pháp`) increments wire slot `1`.

Run: `cargo test -p jx2-world --test stat_equip_sync_tests`; `cargo test -p jx2-app --test stat_allocation_session_tests`; `cargo test -p jx2-screens --test f3_character_sheet_tests --test f3_stat_allocation_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- Rows `_txt5.._txt19`, 5-elements, `TxtNextLevelExp`, and `_txt1` clip (owned by `TASK-22-30C`)

## Done when
- [ ] F3 rows `_txt20.._txt24` and `+`/`-` allocation clicks map 1:1 to wire slots `[0, 1, 2, 3, 4]` (`[Str, Dex, Eng, Vit, Ins]`)
- [ ] Sweep: `LEGACY_STAT_WIRE_ORDER` with `[0, 2, 3, 1, 4]` returns 0 hits in `crates/`
- [ ] Scoped tests pass: `cargo test -p jx2-protocol --lib --test player_tests`; `cargo test -p jx2-world --test stat_equip_sync_tests`; `cargo test -p jx2-app --test stat_allocation_session_tests`; `cargo test -p jx2-ui --lib --test item_screen_geometry_tests`; `cargo test -p jx2-screens --test f3_character_sheet_tests --test f3_stat_allocation_tests`
- [ ] Scoped lint & format clean: `cargo clippy -p jx2-ui -p jx2-screens --lib --test f3_character_sheet_tests --test f3_stat_allocation_tests -- -D warnings`; `cargo fmt -p jx2-protocol -p jx2-world -p jx2-ui -p jx2-screens -- --check`
- [ ] No field/state is written but never read

## Log (one line per work session, maximum 5)
