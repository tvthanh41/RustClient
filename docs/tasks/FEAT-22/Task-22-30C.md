# TASK-22-30C: Bind all 25 F3 `[TextAttrs]` rows, 5-element widgets, and `TxtNextLevelExp`; fix `_txt1` clipping

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Client Playtest Remediation — F3 attributes, UI layer)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** TASK-22-30-03, TASK-22-30B, TASK-22-29-04 (must be Completed; `item_screen.rs` is shared with 30B, `f3_character_sheet_tests.rs` with 26-01/30B, `pak_skin_atlas_tests.rs` with 29-03/29-04)
- **Evidence:** [docs/evidence/f3-attribute-pad-and-hud-zorder.md](../../evidence/f3-attribute-pad-and-hud-zorder.md) — Addendum (2026-12-07) §2; Addendum 2 (2026-12-08) §§1–4, 6

## Goal
Show the live legacy values in F3 rows `_txt5.._txt19`, the 5-element widgets, and `TxtNextLevelExp`, and let rows use the full `TextAttrs` width (`180px`) so a 6-digit `Sinh lực` is not clipped by `AttributePad` (`178px`).

## STOP — report back, do not improvise, if:
- A snippet below does not match the code at its anchor symbol.
- `text_attrs.clip.width` is below `180` in the real F3 (an ancestor clips children to `AttributePad`); the fix below would not widen the scissor.
- `GameSession::local_combat_attributes` / `local_next_level_exp` is missing (TASK-22-30-03 not done).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "TODO(FEAT-22-20A)\|TODO(FEAT-22-20B)" -- crates/jx2-ui/src/item_screen.rs` returns 3 hits (`~1638, 2912, 2953`); `git grep -n "fn append_f3_elements" -- crates/jx2-ui/src/item_screen.rs` returns 1 hit.

## Steps
### Step 1 — `crates/jx2-ui/src/item_screen.rs`, symbol `append_f3_legacy_text_attrs` (clip)
Directly after `let Some(text_attrs) = ...;` (and after `row_width` is computed) add, and use it instead of `panel_clip` at the three clip sites (`row_scissor = row_rect.intersect(..)`, `visible_right = row_rect.right().min(..right())`, `value_scissor = value_rect.intersect(..)`):

```rust
        // Rows span the full `TextAttrs.Width` horizontally; only the vertical bound is the pad (evidence Addendum 2 §6).
        let text_clip = RectI::new(base_left, panel_clip.y, row_width, panel_clip.height)
            .intersect(&text_attrs.clip);
        if text_clip.is_empty() {
            return;
        }
```
Keep `panel_clip` for the early `is_empty()` check.

### Step 2 — `crates/jx2-ui/src/item_screen.rs`, symbol `append_f3_legacy_text_attrs` (rows)
Delete `let identity = session.local_player_identity();` (it becomes unused) and add `let combat = session.local_combat_attributes();` next to `vitals`. Replace the `4..=17` and `18` arms (including the `TODO(FEAT-22-20B)` comment):

```rust
                4 => (combat.map_or_else(dash, |c| c.fixed_damage.to_string()), attr_text_color),
                5 => (combat.map_or_else(dash, |c| c.accuracy.to_string()), attr_text_color),
                6 => (
                    combat.map_or_else(dash, |c| format!("{}%+{}", c.outer_def_pct, c.outer_def_flat)),
                    attr_text_color,
                ),
                7 => (
                    combat.map_or_else(dash, |c| format!("{}%+{}", c.inner_def_pct, c.inner_def_flat)),
                    attr_text_color,
                ),
                8 => (combat.map_or_else(dash, |c| c.dodge.to_string()), attr_text_color),
                9 => (combat.map_or_else(dash, |c| c.fatal_strike.to_string()), attr_text_color),
                10 => (combat.map_or_else(dash, |c| c.crit_rate.to_string()), attr_text_color),
                11 => (combat.map_or_else(dash, |c| c.crit_def.to_string()), attr_text_color),
                12 => (combat.map_or_else(dash, |c| c.crit_dmg_bonus.to_string()), attr_text_color),
                13 => (combat.map_or_else(dash, |c| c.crit_dmg_red.to_string()), attr_text_color),
                14 => (combat.map_or_else(dash, |c| c.armor_pierce.to_string()), attr_text_color),
                15 => (combat.map_or_else(dash, |c| c.dmg_negation.to_string()), attr_text_color),
                16 => (combat.map_or_else(dash, |c| c.cast_speed.to_string()), attr_text_color),
                17 => (combat.map_or_else(dash, |c| c.attack_speed.to_string()), attr_text_color),
                18 => (
                    combat.map_or_else(dash, |c| format!("{}/{}", c.walk_speed, c.run_speed)),
                    attr_text_color,
                ),
```
and define `let dash = || "-".to_string();` before the `for i in 0..LEGACY_TEXT_ATTR_ROWS` loop. Row `24` already prints `0` for `Some(0)` (TASK-22-30-01).

### Step 3 — `crates/jx2-ui/src/item_screen.rs`, symbols `append_f3_elements`, `append_f3_exp_labels`, `draw_f3_overlay`
Replace `append_f3_elements` (and delete its `TODO(FEAT-22-20A)`):

```rust
fn append_f3_elements(screen: &OpenScreen, part: &mut DrawList, session: &GameSession) {
    let combat = session.local_combat_attributes();
    for idx in 0..5 {
        let (attack, defend) =
            combat.map_or((0, 0), |c| (c.element_attack[idx], c.element_defend[idx]));
        push_f3_widget_text(screen, part, &format!("txtElementDefend_{idx}"), defend.to_string(), [255, 255, 255]);
        push_f3_widget_text(screen, part, &format!("txtElementAttack_{idx}"), attack.to_string(), [255, 255, 255]);
    }
}
```
Change the call in `draw_f3_overlay` (`~line 1498`) to `append_f3_elements(screen, part, session);`. In `append_f3_exp_labels` replace the `next_value`/`TODO(FEAT-22-20A)` lines with:

```rust
    let next_value = session
        .local_next_level_exp()
        .map_or_else(|| "-".to_string(), |v| v.to_string());
```
Delete the `// TODO(FEAT-22-30C)` anchors in `crates/jx2-app/src/game_session.rs` on the two getters.

Run: `cargo check -p jx2-ui -p jx2-screens`
Expect: compiles, 0 warnings (no unused `identity`).

### Step 4 — `crates/jx2-screens/tests/f3_character_sheet_tests.rs` (638 lines)
- `~lines 469-478` (rows `4..=17` equal `"-"`) and `~480-488` (row 18 equals `expected_speed.to_string()`): after `S2C 0x23` they now equal `"0"`/`"0%+0"` instead of `"-"`. Replace both assertions with: before any sync every row `4..=18` is `"-"`; after `S2C 0x23` + tags `0x3b=7, 0x3c=0x0100, 0x2c=0x0e05`, row 4 is `"7"`, row 9 is `"1"`, row 18 is `"5/14"`, row 6 is `"0%+0"`, row 24 is `"0"`.
- Add `legacy_f3_binds_elements_and_next_level_exp`: tags `0x72=11`, `0x73=22` give `txtElementAttack_0 == "11"` and `txtElementDefend_0 == "22"`; `TxtNextLevelExp` text is not `"... -"` and equals `"<prefix> <local_next_level_exp()>"`.
- Add `six_digit_hp_is_not_clipped_by_attribute_pad`: feed tags `0x10=5, 0x11=0x5280, 0x12=4, 0x13=0xEBC3` (max `348800`, life `322499`); take the two `UiTextCmd`s of widget `TextAttrs` for row 0 (`"Sinh lực"`, then `"322499/348800"`); assert `prefix.scissor.width >= 180`, `value.scissor.right() >= prefix.rect.x + 180`.

### Step 5 — `crates/jx2-screens/tests/pak_skin_atlas_tests.rs` (5,127 lines; existing lines `~2005-2008` only)
Replace `draw.texts().any(|t| t.text.contains('-'))` with `draw.texts().any(|t| t.text.contains("Tăng cấp"))` (keeping the message `"legacy F3 must display TxtNextLevelExp"`).

Run: `cargo test -p jx2-ui --lib --test item_screen_geometry_tests`; `cargo test -p jx2-screens --test f3_character_sheet_tests --test f3_secondary_tabs_tests --test f3_paperdoll_tests --test pak_skin_atlas_tests`
Expect: all pass, 0 failed.

## Do NOT touch
- `S2C 0x34` decoding, `attr_tables.rs` (TASK-22-30-01/02); stat order (TASK-22-30B); header layout (TASK-22-26-01).

## Done when
- [ ] After `S2C 0x23` + tags, rows `_txt5.._txt19` show real values (`"7"`, `"1"`, `"0%+0"`, `"5/14"`), elements show their tag values, `TxtNextLevelExp` shows `local_next_level_exp()`; before sync rows show `"-"` and elements `"0"`.
- [ ] Test `six_digit_hp_is_not_clipped_by_attribute_pad` passes (production caller: `ScreenHost::draw_list -> ItemScreenController::draw_f3_overlay -> append_f3_legacy_text_attrs / append_f3_elements / append_f3_exp_labels`).
- [ ] Scoped tests pass: the Step 5 commands.
- [ ] Scoped lint & format clean: `cargo clippy -p jx2-ui --lib --test item_screen_geometry_tests -- -D warnings`; `cargo clippy -p jx2-screens --test f3_character_sheet_tests --test f3_secondary_tabs_tests --test f3_paperdoll_tests -- -D warnings`; `cargo fmt -p jx2-ui -p jx2-screens -- --check`
- [ ] Sweep: `git grep -n "TODO(FEAT-22-20A)\|TODO(FEAT-22-20B)\|TODO(FEAT-22-30C)" -- crates` returns 0 hits.
- [ ] No field/state is written but never read (every `LocalCombatAttributes` field is read by a row or element).

## Log (one line per work session, maximum 5)
