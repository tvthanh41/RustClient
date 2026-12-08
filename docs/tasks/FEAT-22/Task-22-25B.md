# TASK-22-25B: Render localized Vietnamese equipment tooltips in `jx2-ui`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Client Playtest Remediation — item tooltips, UI layer)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** TASK-22-25-01, TASK-22-25-02 (must be Completed)
- **Evidence:** [docs/evidence/item-tooltip-formatting.md](../../evidence/item-tooltip-formatting.md) — Addendum (2026-11-28), Addendum (2026-12-08) §§1–3, Addendum 2 (2026-12-08) §§2–4 (`U-22-25-1`)

## Goal
Replace the English `Durability`/`Price:` lines and raw `state_*` affixes in `build_item_tooltip_lines` with Vietnamese equipment tooltips: title, base stats, `Độ bền`, requirements, Column-20 affixes with `<color>`/`<enter>`, flavor text, and `vàng/bạc/đồng` price.

## STOP — report back, do not improvise, if:
- A snippet below does not match `build_item_tooltip_lines` in `crates/jx2-ui/src/item_screen.rs`.
- `jx2_item::split_copper` or `jx2_protocol::route_name` is missing.
- A legacy quality colour is needed beyond the `U-22-25-1` rule (unidentified `BAttr`, else `[238, 224, 196]`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "pub fn split_copper" -- crates/jx2-item/src/inventory.rs` returns 1 hit; `git grep -n "pub fn route_name" -- crates/jx2-protocol/src/bishop.rs` returns 1 hit; `git grep -n "pub use jx2_protocol" -- crates/jx2-app/src/lib.rs` returns 0 hits.

## Steps
### Step 1 — `crates/jx2-app/src/lib.rs`
Add one line next to the other `pub use` items: `pub use jx2_protocol::{route_name, ROUTE_NAMES_VI};` (single source of truth; `jx2-ui` already depends on `jx2-app`).

### Step 2 — `crates/jx2-ui/src/item_screen.rs`, new public helpers above `build_item_tooltip_lines`
```rust
/// `10_000` copper = 1 vàng, `100` = 1 bạc (`jx2_item::split_copper`); e.g. `12_345` -> `Giá: 1 vàng 23 bạc 45 đồng`.
#[must_use]
pub fn format_vietnamese_price(copper: i32) -> String {
    let d = jx2_item::split_copper(copper);
    let mut parts = Vec::new();
    if d.gold > 0 {
        parts.push(format!("{} vàng", d.gold));
    }
    if d.silver > 0 {
        parts.push(format!("{} bạc", d.silver));
    }
    if d.copper > 0 || parts.is_empty() {
        parts.push(format!("{} đồng", d.copper));
    }
    format!("Giá: {}", parts.join(" "))
}

/// Splits a rich-text affix on `<enter>`; each non-empty row takes its first span's colour, else `fallback`.
#[must_use]
pub fn split_affix_rich_text(text: &str, fallback: [u8; 3]) -> Vec<(String, [u8; 3])> {
    use jx2_text::rich_text::{Rgba8, RichText, TextContext};
    let mut ctx = TextContext::default();
    ctx.default_color = Rgba8::rgb(fallback[0], fallback[1], fallback[2]);
    let rich = RichText::parse(text, &ctx);
    let mut rows: Vec<(String, [u8; 3])> = vec![(String::new(), fallback)];
    let mut row_has_color = false;
    for span in &rich.spans {
        for (i, piece) in span.text.split('\n').enumerate() {
            if i > 0 {
                rows.push((String::new(), fallback));
                row_has_color = false;
            }
            if piece.trim().is_empty() {
                continue;
            }
            let row = rows.last_mut().expect("rows is never empty");
            if !row_has_color {
                row.1 = [span.style.color.r, span.style.color.g, span.style.color.b];
                row_has_color = true;
            }
            row.0.push_str(piece);
        }
    }
    rows.retain(|(t, _)| !t.trim().is_empty());
    rows
}
```

`Rgba8::rgb` (`palette.rs`) and `span.style.color` (`rich_text/mod.rs`) are the real names; import `Rgba8` from `jx2_text::rich_text`.

### Step 3 — `crates/jx2-ui/src/item_screen.rs`, symbol `build_item_tooltip_lines`
Rewrite the body in this order (keep the signature and the `resolved`/`enhance` prologue):
1. Title: `[+{level}] {name}`; colour `[72, 141, 255]` (`BAttr`) when `placed.item.details` is `Some` and `details.fields[0x15] & 0x1 == 0`, else `[238, 224, 196]`.
2. Inside `if let Some(resolved)`: `template.defense()` -> `"Ngoại phòng: +{outer}"` when `outer > 0`, `"Nội phòng: +{inner}"` when `inner > 0`; `template.outer_damage()` / `inner_damage()` with `max > 0` -> `"Ngoại công: {min}-{max}"` / `"Nội công: {min}-{max}"`; all `[220, 220, 220]`.
3. Durability `"Độ bền: {current}/{maximum}"` (`[235, 90, 90]` when `Broken`, else `[220, 220, 220]`).
4. Requirements, colour `[220, 220, 220]`: `required_level > 0` -> `"Yêu cầu cấp: {lv}"`; `required_sex` `1`/`2` -> `"Yêu cầu giới tính: Nam"`/`"Yêu cầu giới tính: Nữ"`; `required_route > 0` -> `format!("Yêu cầu lưu phái: {}", jx2_app::route_name(r as u8))`.
5. Affixes: for each `resolved.formatted_affixes` entry, fallback colour `[130, 214, 165]` (`Active`) or `[156, 161, 170]` (otherwise); push each row from `split_affix_rich_text`. Remove the `resolved.affixes` loop and its raw `name: +value` text.
6. Flavor: `template.description()` non-empty -> one line `[210, 200, 170]`.
7. Price: `template.and_then(ItemTemplate::price).filter(|&p| p > 0)` -> `format_vietnamese_price(price)`, `[220, 200, 140]`.
Delete the `// TODO(FEAT-22-25B)` anchors left by TASK-22-25-01/02.

Run: `cargo check -p jx2-ui -p jx2-screens`
Expect: compiles.

### Step 4 — NEW `crates/jx2-ui/tests/item_tooltip_tests.rs`
`format_vietnamese_price_cases` (`40_000 -> "Giá: 4 vàng"`, `12_345 -> "Giá: 1 vàng 23 bạc 45 đồng"`, `0 -> "Giá: 0 đồng"`), `split_affix_rich_text_splits_enter_and_colors` (`"<color=Blue2>Sinh lực +5<enter>Nội lực +3"` -> 2 rows, first colour `[76, 151, 255]`, second the fallback), `split_affix_rich_text_plain_uses_fallback`.

### Step 5 — `crates/jx2-app/tests/item_ui_integration_tests.rs` (914 lines), existing assertions near lines 711-770
Change `"Durability 35/40"` to `"Độ bền: 35/40"`; `starts_with("Price: ")` to `starts_with("Giá: ")`; replace the `": +"`/`": "` affix assertions with: the affix text is non-empty, contains no `"state_"`, and the inactive affix text equals the active one (colours stay `[130, 214, 165]` / `[156, 161, 170]`).

Run: `cargo test -p jx2-ui --lib --test item_tooltip_tests --test tooltip_tests --test item_screen_geometry_tests`; `cargo test -p jx2-app --test item_ui_integration_tests`
Expect: all pass, 0 failed.

## Do NOT touch
- `format_item_template_tooltip` in `crates/jx2-app/src/game_session.rs` (chat `<item>` links; English labels remain, out of scope).
- `crates/jx2-item/` parsers (TASK-22-25-01/02); F3 header layout (TASK-22-26-01).
- `crates/jx2-screens/tests/item_screens_tests.rs` (1,957 lines; no tooltip assertions).

## Done when
- [x] A fixture `[+15] …` item renders `"Độ bền: 199/200"`, `"Ngoại phòng: +25"`, `"Nội phòng: +17"`, `"Yêu cầu cấp: 79"`, `"Giá: 4 vàng"`, with no `"state_"` substring.
- [x] Tests `format_vietnamese_price_cases`, `split_affix_rich_text_splits_enter_and_colors` pass (production caller: `ItemScreenController::draw_list -> build_item_tooltip_lines`, exercised by `item_ui_integration_tests`).
- [x] Scoped tests pass: `cargo test -p jx2-ui --lib --test item_tooltip_tests --test tooltip_tests --test item_screen_geometry_tests`; `cargo test -p jx2-app --test item_ui_integration_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-ui --lib --test item_tooltip_tests --test tooltip_tests --test item_screen_geometry_tests -- -D warnings`; `cargo clippy -p jx2-app --test item_ui_integration_tests -- -D warnings`; `cargo check -p jx2-screens`; `cargo fmt -p jx2-ui -p jx2-app -- --check`
- [x] Sweep: `git grep -n "TODO(FEAT-22-25B)" -- crates` returns 0 hits; `git grep -n "Durability {" -- crates/jx2-ui/src` returns 0 hits.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-08: 4 Neon — Re-exported `route_name`/`ROUTE_NAMES_VI` in `jx2-app`, added `format_vietnamese_price`/`split_affix_rich_text`, localized `build_item_tooltip_lines` (title `BAttr` when unidentified, defense/damage, `Độ bền`, requirements, rich-text affixes, flavor, `vàng/bạc/đồng` price), removed `TODO(FEAT-22-25B)` anchors, and added unit/integration tests; 170 passed (160 `jx2-ui` + 10 `jx2-app`), clippy/fmt/check clean.
