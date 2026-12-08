# TASK-22-25A: Parse `item_attribute.txt` Column 20 Vietnamese templates and equipment defense/flavor fields in `jx2-item`

- **Status:** `[ ]` Planned
- **Severity:** `HIGH`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Client Playtest Remediation — Issue 3, Data Layer)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** `TASK-22-22-01` (must be Completed)
- **Evidence:** [docs/evidence/item-tooltip-formatting.md](../../evidence/item-tooltip-formatting.md) — Addendum (2026-12-08) §§1–2

## Goal
Parse Column 20 (`Miêu tả `, TCVN3 -> UTF-8) Vietnamese affix description templates with `/1`–`/3` placeholder formatting in `ItemAttributeTables`, and expose equipment defense (`col[8]` outer/inner defense) and flavor description (`col[20]` `Thuyết minh`) on `ItemTemplate` so UI tooltips no longer show raw internal attribute keys.

## STOP — report back, do not improvise, if:
- `load_tab_from_vfs` (`jx2-data`) decodes `item_attribute.txt` as GBK instead of raw bytes / TCVN3 (check how `jx2-item/src/catalog.rs` decodes TCVN3 via `load_tab_bytes_from_vfs` + `tcvn3_to_utf8` and use raw bytes for Column 20 so Vietnamese diacritics are never mangled!).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-item/src/attributes.rs` (`ItemAttributeTables`, `ItemAttributeEntry`, `ResolvedAffix`, `resolve_item_attributes`) and `crates/jx2-item/src/catalog.rs` (`ItemTemplate`, table column parsers for `cap.txt`/`cloth.txt`/`shoe.txt`/`weapon.txt`).

## Steps
### Step 1 — `crates/jx2-item/src/attributes.rs`, parse Column 20 TCVN3 template & format `/1`–`/3` placeholders
1. Read `ITEM_ATTRIBUTE_TABLE_PATH` with raw bytes (via `load_tab_bytes_from_vfs` + `tcvn3_to_utf8` on Column `20` `Miêu tả `, keeping existing column parsing intact) and store `desc_template: Option<String>` on `ItemAttributeEntry`.
2. Add `pub display_text: Option<String>` on `ResolvedAffix` (or formatted grouped affix lines on `ResolvedItemAttributes` — keep existing `ResolvedAffix.name` and `value` intact so all existing tests remain green!).
3. Implement `pub fn format_attribute_template(template: &str, values: &[i32]) -> String` replacing `/1`, `/2`, `/3` with `values[0..3]` (and stripping trailing whitespace); when an `ItemAttributeEntry` has a non-empty `desc_template` and 1..=3 resolved sub-effects, format it once for the attribute slot using all sub-effect values `[v1, v2, v3]` (avoiding duplicate lines for multi-sub-effect attributes).

Run: `cargo test -p jx2-item --lib --test item_attribute_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-item/src/catalog.rs`, parse equipment defense (`col[8]`) and flavor description (`col[20]`)
1. Add `defense: Option<(i32, i32)>` (outer defense, inner defense from `col[8]` `"25;17"` in `cap.txt`, `cloth.txt`, `shoe.txt`) and `description: Option<String>` (TCVN3 -> UTF-8 from `col[20]` `Thuyết minh`, when non-empty) to `ItemTemplate` with getters `pub fn defense(&self) -> Option<(i32, i32)>` and `pub fn description(&self) -> Option<&str>`.
2. Add unit tests in `crates/jx2-item/tests/item_attribute_tests.rs` and `crates/jx2-item/tests/item_catalog_tests.rs` verifying:
   - TCVN3 decoding & `/1`–`/3` substitution (`Thể lực +/1` with `[42]` -> `"Thể lực +42"`, multi-placeholder `/1` + `/2`, `<enter>` preservation for UI splitting).
   - `cap.txt` `col[8] = "25;17"` -> `defense() == Some((25, 17))` and `col[20]` TCVN3 -> UTF-8 `description()`.

Run: `cargo test -p jx2-item --lib --test item_attribute_tests --test item_catalog_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-ui/src/item_screen.rs` tooltip rendering (owned by `TASK-22-25B`)

## Done when
- [ ] `ItemAttributeTables` parses Column 20 TCVN3 Vietnamese templates and formats `/1`–`/3` placeholders cleanly without mojibake
- [ ] `ItemTemplate` exposes `defense()` (outer/inner defense) and `description()` (TCVN3 -> UTF-8 flavor text)
- [ ] Scoped tests pass: `cargo test -p jx2-item --lib --test item_attribute_tests --test item_catalog_tests --test equip_eligibility_tests`
- [ ] Scoped lint & format clean: `cargo clippy -p jx2-item --lib --test item_attribute_tests --test item_catalog_tests -- -D warnings`; `cargo fmt -p jx2-item -- --check`
- [ ] No field/state is written but never read

## Log (one line per work session, maximum 5)
