# TASK-22-25B: Render localized Vietnamese equipment tooltips in `jx2-ui` (`Độ bền`, base stats, requirements, rich-text affixes, flavor, `vàng/bạc/đồng`)

- **Status:** `[ ]` Planned
- **Severity:** `HIGH`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Client Playtest Remediation — Issue 3, UI Layer)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** `TASK-22-25A` (must be Completed)
- **Evidence:** [docs/evidence/item-tooltip-formatting.md](../../evidence/item-tooltip-formatting.md) — Addendum (2026-11-28) & Addendum (2026-12-08) §§1–3

## Goal
Replace English `"Durability"` / `"Price:"` and raw internal `state_*` keys in `build_item_tooltip_lines` with localized Vietnamese JX2 equipment tooltips matching `KItem::GetDesc` (`0x004b4230`): quality-colored title, base defense/damage, requirements, `Độ bền: cur/max`, formatted Column-20 Vietnamese affixes (with `<enter>` line breaks & `<color=...>` tags), flavor description, and `vàng / bạc / đồng` price.

## STOP — report back, do not improvise, if:
- Any `<color=...>` name in `item_attribute.txt` is missing from `jx2_text::rich_text` color lookup (inspect `jx2_text` color map and map standard JX2 names like `Blue2`, `Green2`, `Fire`, `Gold`, `Purple`, `Nor`, `BAttr`, `white`, `red`, `gray`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-ui/src/item_screen.rs` (`build_item_tooltip_lines`, `~line 2434-2506`) and `crates/jx2-ui/tests/tooltip_tests.rs`.

## Steps
### Step 1 — `crates/jx2-ui/src/item_screen.rs`, upgrade `build_item_tooltip_lines` to localized Vietnamese composition
1. **Title:** keep `[+{level}] {name}` format; color title using legacy quality color byte when available (default `[238, 224, 196]`).
2. **Base combat stats (from `ItemTemplate`):**
   - If `template.defense()` is `Some((outer, inner))`: emit `"Ngoại phòng: +{outer}"` (when `outer > 0`) and `"Nội phòng: +{inner}"` (when `inner > 0`).
   - If `template.outer_damage()` is `Some((min, max))` (`max > 0`): emit `"Ngoại công: {min}-{max}"`; similarly `"Nội công: {min}-{max}"` for `inner_damage()`.
3. **Durability:** replace `"Durability {current}/{maximum}"` with `"Độ bền: {current}/{maximum}"` (red `[235, 90, 90]` when broken, else `[220, 220, 220]`).
4. **Requirements (from `ItemTemplate`):**
   - `required_level` (`> 0`): `"Yêu cầu cấp: {lv}"`
   - `required_sex`: `1 => "Yêu cầu giới tính: Nam"`, `2 => "Yêu cầu giới tính: Nữ"`
   - `required_route` (`> 0`): `"Yêu cầu lưu phái: {route_name}"` (using the `0..=32` route table).
5. **Magic affixes:** use the formatted Vietnamese template from `TASK-22-25A` (`display_text`), splitting on `<enter>` and resolving `<color=...>` tags to RGB `[u8; 3]` via `jx2_text` (falling back to active green `[130, 214, 165]` / inactive gray `[156, 161, 170]`). Never print raw `state_*` keys when a Column-20 template exists.
6. **Flavor description:** if `template.description()` is `Some(desc)` and non-empty, wrap/emit in `[210, 200, 170]`.
7. **Price:** add helper `format_vietnamese_price(copper: i32) -> String` formatting `vàng` (`10_000`), `bạc` (`100`), `đồng` (`1`), e.g. `40_000 -> "Giá: 4 vàng"`, `12_345 -> "Giá: 1 vàng 23 bạc 45 đồng"`.

Run: `cargo test -p jx2-ui --lib --test tooltip_tests --test item_screen_geometry_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-ui/tests/tooltip_tests.rs` & `crates/jx2-screens/tests/item_screens_tests.rs`, update & add Vietnamese tooltip assertions
1. Update any existing assertion checking English `"Durability"` or `"Price:"`.
2. Add a test modeling `[+15] Chiến Cuồng Thần Du Cân` (with `defense = (25, 17)`, `required_level = 79`, `durability = 199/200`, `price = 40_000`, localized Column-20 affixes including `<color=Blue2>` and `<enter>`, and flavor text) asserting zero raw `state_*` substrings, exact `"Độ bền: 199/200"`, `"Ngoại phòng: +25"`, `"Nội phòng: +17"`, `"Yêu cầu cấp: 79"`, and `"Giá: 4 vàng"`.

Run: `cargo test -p jx2-ui --test tooltip_tests`; `cargo test -p jx2-screens --test item_screens_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `jx2-item` table parsers (completed in `TASK-22-25A`)
- F3 `WndSubTitle`/`WndLabel` layout (owned by `TASK-22-26`)

## Done when
- [ ] Equipment tooltips render Vietnamese `Độ bền`, base defense/damage, requirements, Column-20 localized affixes (splitting `<enter>` and applying `<color=...>`), flavor text, and `Giá: ... vàng/bạc/đồng`
- [ ] Zero raw `state_*` keys appear for items backed by `item_attribute.txt`
- [ ] Scoped tests pass: `cargo test -p jx2-ui --lib --test tooltip_tests --test item_screen_geometry_tests`; `cargo test -p jx2-screens --test item_screens_tests`
- [ ] Scoped lint & format clean: `cargo clippy -p jx2-ui --lib --test tooltip_tests --test item_screen_geometry_tests -- -D warnings`; `cargo clippy -p jx2-screens --test item_screens_tests -- -D warnings`; `cargo fmt -p jx2-ui -p jx2-screens -- --check`
- [ ] No field/state is written but never read

## Log (one line per work session, maximum 5)
