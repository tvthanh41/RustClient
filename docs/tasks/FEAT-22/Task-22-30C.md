# TASK-22-30C: Wire all 25 F3 `[TextAttrs]` rows, 5-element widgets, `TxtNextLevelExp`, and fix `_txt1` right-edge clipping

- **Status:** `[ ]` Planned
- **Severity:** `HIGH`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Client Playtest Remediation — F3 Character Attributes, Layer C)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** `TASK-22-30A`, `TASK-22-30B` (both must be Completed)
- **Evidence:** [docs/evidence/f3-attribute-pad-and-hud-zorder.md](../../evidence/f3-attribute-pad-and-hud-zorder.md) — Addendum 2 (2026-12-08) §§1–4, 6

## Goal
Bind F3 `[TextAttrs]` rows `_txt5.._txt19` and `_txt25` (`Tiềm năng`), `txtElementAttack_0..4` / `txtElementDefend_0..4`, and `TxtNextLevelExp` to the live values from `TASK-22-30A`, and relax `[TextAttrs]` horizontal scissor from `AttributePad` (`178px`) to `TextAttrs.Width` (`180px`, clamped to F3/viewport) so 6-digit `Sinh lực` never clips.

## STOP — report back, do not improvise, if:
- `WorldSimulation::new` in `crates/jx2-screens/src/host.rs` does not pass the live VFS to `WorldState` when loading `gblvar_cfg.ini` and `uplevel.txt` — wire the existing `WorldBootstrap` VFS directly.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-ui/src/item_screen.rs` (`append_f3_legacy_text_attrs` `~line 1524-1726`, `append_f3_exp_labels` `~line 2907-2932`, `append_f3_elements` `~line 2952-2960`).

## Steps
### Step 1 — `crates/jx2-ui/src/item_screen.rs`, bind all 25 rows, 5-elements, `TxtNextLevelExp`, and fix `_txt1` scissor
1. In `append_f3_legacy_text_attrs`:
   - Read `session.local_combat_attributes()` and populate rows `4..=17` (`_txt5.._txt18`) with exact legacy formats:
     - `4` (`Sát thương`): `"{fixed_damage}"`
     - `5` (`Chính xác`): `"{accuracy}"`
     - `6` (`Ngoại phòng`): `"{outer_def_pct}%+{outer_def_flat}"`
     - `7` (`Nội phòng`): `"{inner_def_pct}%+{inner_def_flat}"`
     - `8` (`Né tránh`): `"{dodge}"`
     - `9..=17`: `fatal_strike`, `crit_rate`, `crit_def`, `crit_dmg_bonus`, `crit_dmg_red`, `armor_pierce`, `dmg_negation`, `cast_speed`, `attack_speed` (`"{v}"`)
   - Row `18` (`_txt19` `Tốc độ di chuyển`): format `"{walk}/{run}"` (e.g. `"5/14"`).
   - Row `24` (`_txt25` `Tiềm năng`): render `"0"` whenever `unspent_stat_points` is `Some(0)` (never `"-"` once `S2C 0x23` arrived).
   - Horizontal scissor (`~line 1547, 1595, 1683, 1708`): allow each row's scissor rect to cover `[base_left, base_left + text_attrs_width]` (`180px`) intersected with the F3 screen / viewport clip instead of `AttributePad.absolute` (`178px`, which clipped to `160px`), so 6-digit `Sinh lực 322499/348800` renders unclipped.
2. In `append_f3_elements` (`~line 2952-2960`): remove the `TODO(FEAT-22-20A)` placeholder and render `element_attack[0..5]` / `element_defend[0..5]` into `txtElementAttack_0..4` and `txtElementDefend_0..4`.
3. In `append_f3_exp_labels` (`~line 2907-2932`): populate `TxtNextLevelExp` from `session.local_next_level_exp()` (`format!("{exp}")`, falling back to `"-"` only before `S2C 0x23`).

### Step 2 — `crates/jx2-screens/tests/f3_character_sheet_tests.rs`, verify all 25 rows, 5-elements, `TxtNextLevelExp`, & `_txt1` scissor
1. Add tests asserting:
   - After `S2C 0x23` + `S2C 0x34`, all 25 rows (`_txt1.._txt25`) render real values (including `Né tránh`, `Chính xác`, `Ngoại phòng` `"X%+Y"`, `Tốc độ di chuyển` `"5/14"`, `Tiềm năng` `"0"`), with zero `"-"` placeholders on synced players.
   - `txtElementAttack_0..4`, `txtElementDefend_0..4`, and `TxtNextLevelExp` display live synced/table values.
   - 6-digit `Sinh lực 322499/348800` draw item has horizontal scissor width `>= 180` (unclipped by `AttributePad`'s `160px` inner width).

Run: `cargo test -p jx2-ui --lib --test item_screen_geometry_tests`; `cargo test -p jx2-screens --test f3_character_sheet_tests --test f3_secondary_tabs_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `S2C 0x34` decoding & `gblvar_cfg.ini`/`uplevel.txt` loaders (completed in `TASK-22-30A`)
- `LEGACY_STAT_WIRE_ORDER` fix (completed in `TASK-22-30B`)

## Done when
- [ ] All 25 F3 `[TextAttrs]` rows, `txtElementAttack_0..4`, `txtElementDefend_0..4`, and `TxtNextLevelExp` render live legacy-formatted values (zero stale `"-"` once `S2C 0x23` arrives)
- [ ] 6-digit `Sinh lực` (`322499/348800`) is no longer clipped by `AttributePad`'s `160px` inner scissor
- [ ] Scoped tests pass: `cargo test -p jx2-ui --lib --test item_screen_geometry_tests`; `cargo test -p jx2-screens --test f3_character_sheet_tests --test f3_secondary_tabs_tests`
- [ ] Scoped lint & format clean: `cargo clippy -p jx2-ui -p jx2-screens --lib --test f3_character_sheet_tests -- -D warnings`; `cargo fmt -p jx2-ui -p jx2-screens -- --check`
- [ ] No field/state is written but never read

## Log (one line per work session, maximum 5)
