# TASK-22-20B: Render legacy Vietnamese F3 `[TextAttrs]` 25-row overlay and align `[0, 2, 3, 1, 4]` stat-row clicks

- **Status:** `[x]` Completed
- **Severity:** `HIGH`
- **Complexity:** `[Complexity: High]`
- **Origin:** Planned (FEAT-22, Live Audit Track 5 `T5-02`, `T5-03`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 2h — stop and re-plan before exceeding 3.5h
- **Depends on:** `TASK-22-20A` (must be Completed)
- **Evidence:** [docs/evidence/f3-attribute-pad-and-hud-zorder.md](../../evidence/f3-attribute-pad-and-hud-zorder.md) — §2 and Addendum §1–§2 (`0x3c652479[TextAttrs]` exact cumulative Y formula, `HAlign==0`, 25-row mapping)

## Goal
Render the 25-row legacy Vietnamese `[TextAttrs]` (`_txt1.._txt25`) overlay on `LEGACY_F3_FRAME_HASH` using exact `z_unpacked.exe` row geometry and colors, and share `LEGACY_STAT_WIRE_ORDER = [0, 2, 3, 1, 4]` between rendering and `handle_f3_stat_click` while keeping synthetic `F3_EQUIPMENT_HASH` English tests green.

## STOP — report back, do not improvise, if:
- Synthetic `F3_EQUIPMENT_HASH` tests in `item_equipment_effects_tests.rs` or `f3_stat_allocation_tests.rs` render Vietnamese `[TextAttrs]` instead of keeping their existing English layout.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-ui/src/item_screen.rs` (`draw_f3_overlay`, `handle_f3_stat_click` `~1414-1488`, `has_legacy_image`).

## Steps
### Step 1 — `crates/jx2-ui/src/item_screen.rs`, add `LEGACY_STAT_WIRE_ORDER` & 25-row legacy `[TextAttrs]` overlay
1. Define single source of truth for legacy F3 base-stat display order (`[Sức mạnh, Thân pháp, Nội công, Gân cốt, Linh hoạt]` -> wire `[Str=0, Vit=1, Dex=2, Eng=3, Ins=4]`):
   `const LEGACY_STAT_WIRE_ORDER: [usize; 5] = [0, 2, 3, 1, 4];`
2. Gate legacy `[TextAttrs]` strictly on `has_legacy_image(screen)` (`LEGACY_F3_FRAME_HASH`), leaving synthetic `F3_EQUIPMENT_HASH` rendering English `"Outer damage"` / `"Remain:"` / `"Str:"` untouched.
3. For `has_legacy_image(screen)`:
   - Read `[TextAttrs]` base `(left, top)`, `_YOffset` (default `16`), `_YOffset_Add1` (default `5`), `_YOffset_Add2` (default `12`), `_txt1.._txt25`, `PrefixColor` (`79,142,101`), and `[AttributePad]` `AttributeTextClr` (`205,205,205`) / `PotentialPointColor` (`255,206,0`).
   - Exact row Y (`z_unpacked.exe VA 0x00733531..0x007335bd`):
     `let extra = (if i >= 19 { add1 } else { 0 }) + (if i >= 24 { add2 } else { 0 });`
     `let y = base_top + (i as i32) * y_offset + extra;`
   - Draw `{prefix} {value}` (`HAlign == 0` single-space per `KWndPrefixText`), with exact row values & colors:
     - `i = 0` (`Sinh lực`): `"{hp}/{max_hp}"`, color `[239, 95, 95]`.
     - `i = 1` (`Nội lực`): `"{mp}/{max_mp}"`, color `[68, 151, 232]`.
     - `i = 2` (`Ngoại công`): `"{min}-{max}"` outer damage (or `"-"`).
     - `i = 3` (`Nội công`): `"{min}-{max}"` **inner damage** (combat stat, NOT base Energy!).
     - `i = 4..=17` (`_txt5.._txt18`): `"-"` (`// TODO(FEAT-22-20B): decode remaining S2C 0x34 combat stat tags`).
     - `i = 18` (`Tốc độ di chuyển`): `format!("{}", id.move_speed)` (or `"-"`).
     - `i = 19..=23` (`_txt20.._txt24`): wire index `let wire_idx = LEGACY_STAT_WIRE_ORDER[i - 19];` displaying effective/base stat value (`_txt22` = Base Energy `wire 3`).
     - `i = 24` (`Tiềm năng`): remaining points (`PotentialPointColor` `[255, 206, 0]` when `> 0`, else `AttributeTextClr`).
4. In `handle_f3_stat_click` (`~lines 1414-1488`): when `has_legacy_image(screen)`, map clicked UI row `row_idx` (`0..5`) through `LEGACY_STAT_WIRE_ORDER[row_idx]` so clicking `+`/`-` on `Thân pháp` (`row 1`) modifies `Dex` (`wire 2`), NOT `Vit` (`wire 1`)!

### Step 2 — `crates/jx2-screens/tests/f3_character_sheet_tests.rs`, add `[TextAttrs]` & stat-click alignment tests
Add tests verifying:
- Legacy F3 emits all 25 rows with cumulative Y offsets (`y[19] - y[18] == 16 + 5`, `y[24] - y[23] == 16 + 12`), red HP (`i=0`), blue MP (`i=1`), yellow `Tiềm năng` when `remain > 0`, `_txt4` = inner damage, `_txt22` = base Energy.
- Clicking `+` on legacy row 1 (`Thân pháp`) increments wire index `2` (`Dex`) in `StatAllocationDraft` (not `1` `Vit`).

Run: `cargo test -p jx2-app --test item_equipment_effects_tests; cargo test -p jx2-screens --test f3_character_sheet_tests --test f3_stat_allocation_tests --test pak_skin_atlas_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- Synthetic `F3_EQUIPMENT_HASH` English layout & tests
- F3 secondary tabs (`BtnInfoPad_1..4`) & 3D paperdoll (owned by `TASK-22-22A`/`22-22B`)

## Done when
- [x] Legacy F3 renders all 25 Vietnamese `[TextAttrs]` rows with exact `z_unpacked.exe` Y offsets/colors, and `LEGACY_STAT_WIRE_ORDER` is shared by draw and `handle_f3_stat_click`
- [x] `f3_character_sheet_tests`, `f3_stat_allocation_tests`, `item_equipment_effects_tests`, and `pak_skin_atlas_tests` pass (production caller: `ItemScreenController::draw_f3_overlay` & `handle_f3_stat_click`)
- [x] Scoped tests pass: `cargo test -p jx2-ui --lib`; `cargo test -p jx2-app --test item_equipment_effects_tests`; `cargo test -p jx2-screens --lib --test f3_character_sheet_tests --test f3_stat_allocation_tests --test pak_skin_atlas_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-ui --lib -- -D warnings`; `cargo clippy -p jx2-screens --lib --test f3_character_sheet_tests --test f3_stat_allocation_tests -- -D warnings`; `cargo fmt -p jx2-ui -p jx2-screens -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-08: Implemented 25-row legacy Vietnamese `[TextAttrs]` F3 overlay and shared `LEGACY_STAT_WIRE_ORDER = [0, 2, 3, 1, 4]` across draw and `handle_f3_stat_click`; scoped tests, clippy, fmt, and Neon-High review approved.
