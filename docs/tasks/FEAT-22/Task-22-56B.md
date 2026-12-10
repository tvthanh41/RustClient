# TASK-22-56B: Wire live `SkillTooltipPlayerContext` into tooltip overlay and cap `KMouseOver` wrapping width

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** TASK-22-56A
- **Evidence:** [docs/evidence/f5-skill-tree-tooltip-and-level-picker.md](../../evidence/f5-skill-tree-tooltip-and-level-picker.md) — Addendum (2026-12-10) §2–§4

## Goal
Pass the local player's effective stats, outer/inner attack, equipped weapon damage, and `fatal_strike` into `draw_skill_tooltip_overlay`, and enforce legacy `KMouseOver` min/max tooltip wrapping width and row spacing so long skill descriptions never clip or sprawl across the screen.

## STOP — report back, do not improvise, if:
- `SkillTooltipPlayerContext` is not yet exported from `jx2_combat`.
- Any existing `skill_screen_tests` or `skill_bar_hud_tests` breaks unexpectedly due to the `300px` max tooltip width cap.

## Pre-flight
1. `git status` clean; on branch `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `TASK-22-56A` is Completed and `crates/jx2-app/src/game_session.rs` exposes `local_character_damage()` and `EquipmentSlot::new(2)`.

## Steps
### Step 1 — `crates/jx2-app/src/game_session.rs`, `GameSession::local_skill_tooltip_context`
Add `pub fn local_skill_tooltip_context(&self) -> jx2_combat::SkillTooltipPlayerContext` near `local_character_damage`:
```rust
/// Collects live player combat values required by `KSkillResManager::GetSkillDesc` (`0x004a0950`).
#[must_use]
pub fn local_skill_tooltip_context(&self) -> jx2_combat::SkillTooltipPlayerContext {
    let effective_stats = self
        .sim
        .world
        .local_player
        .and_then(|key| self.sim.world.get(key))
        .map_or([0; 5], |e| e.stat_sync.effective);
    let dmg = self.local_character_damage();
    let weapon_tpl = self.equipment_view().and_then(|view| {
        let placed = view.equipped(EquipmentSlot::new(2))?;
        self.items.as_ref()?.catalog.get(placed.item.key)
    });
    jx2_combat::SkillTooltipPlayerContext {
        effective_stats,
        outer_attack: dmg.outer.unwrap_or((0, 0)),
        inner_attack: dmg.inner.unwrap_or((0, 0)),
        weapon_outer_attack: weapon_tpl.and_then(|t| t.outer_damage()).unwrap_or((0, 0)),
        weapon_inner_attack: weapon_tpl.and_then(|t| t.inner_damage()).unwrap_or((0, 0)),
        fatal_strike: self.local_combat_attributes().map_or(0, |a| a.fatal_strike),
    }
}
```
Run: `cargo test -p jx2-app --lib`
Expect: lib tests compile and pass.

### Step 2 — `crates/jx2-screens/src/host/skill_screen.rs`, `measure_wrapped_tooltip_size`, `draw_skill_tooltip_overlay`
1. Define constants matching `KMouseOver` (`0x00715f67`, `0x00715f88`, `0x22bfd3f7`): `MIN_SKILL_TOOLTIP_WIDTH: i32 = 156`, `MAX_SKILL_TOOLTIP_WIDTH: i32 = 300`, `SKILL_TOOLTIP_PAD_X: i32 = 6`, `SKILL_TOOLTIP_ROW_SPACE: i32 = 1`.
2. In `measure_wrapped_tooltip_size`: include `row_space` (`line_height = i32::from(font.max(1)) + row_space`, and pass `line_spacing: f32::from(row_space)` in `LayoutOptions`), use `SKILL_TOOLTIP_PAD_X`, and enforce `.max(min_width.min(max_box_width))`.
3. In `draw_skill_tooltip_overlay`: call `format_skill_tooltip_with_context(skills, vfs, hovered.skill_id, hovered.level, max_level, hovered.show_next_level, &session.local_skill_tooltip_context())`, pass `MAX_SKILL_TOOLTIP_WIDTH.min(viewport_rect.width)` to `measure_wrapped_tooltip_size`, deflate `text_rect` by `SKILL_TOOLTIP_PAD_X`, and set `UiTextCmd { row_space: SKILL_TOOLTIP_ROW_SPACE, .. }`.

Run: `cargo test -p jx2-screens --lib`
Expect: lib tests pass.

### Step 3 — NEW `crates/jx2-screens/tests/skill_tooltip_context_tests.rs`
Create a dedicated test file (rule 2.7: `skill_screen_tests.rs` is 4,094 lines > 1,500) that loads real/synthetic `skill_res.txt` + `skills.txt` for `Thông Tý Quyền` (`ID = 105` lv5) + `334`, syncs `S2C 0x34` outer attack `(100, 120)` and `fatal_strike = 50`, hovers `SkillBox` for ID `105` on F5, and asserts rendered `DrawList` text contains `Lực tấn công cơ bản <color=Blue1>165` and `Tỷ lệ xuất hiện <color=Blue0>47%`, with tooltip width in `156..=300` and non-clipped height.

Run: `cargo test -p jx2-screens --test skill_tooltip_context_tests`
Expect: all tests in `skill_tooltip_context_tests` pass.

## Do NOT touch
- `crates/jx2-screens/tests/skill_screen_tests.rs` (4,094 lines), `crates/jx2-screens/tests/skill_bar_hud_tests.rs` (1,866 lines), `crates/jx2-combat`.

## Done when
- [x] `draw_skill_tooltip_overlay` formats tooltips with `session.local_skill_tooltip_context()` and caps width at `MAX_SKILL_TOOLTIP_WIDTH` (`300px`, min `156px`) with `row_space = 1`
- [x] Test in `crates/jx2-screens/tests/skill_tooltip_context_tests.rs` passes (production caller: `draw_skill_tooltip_overlay -> GameSession::local_skill_tooltip_context -> format_skill_tooltip_with_context`)
- [x] Scoped tests pass: `cargo test -p jx2-app --lib`, `cargo test -p jx2-screens --lib --test skill_tooltip_context_tests --test skill_screen_tests --test skill_bar_hud_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-app --lib -- -D warnings`, `cargo clippy -p jx2-screens --lib --test skill_tooltip_context_tests -- -D warnings`, and `cargo fmt -p jx2-app -p jx2-screens -- --check`
- [x] Sweep: `format_skill_tooltip(` in `crates/jx2-screens/` returns 0 hits (all overlays use `format_skill_tooltip_with_context`)
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-10: Wired `GameSession::local_skill_tooltip_context` and `KMouseOver` wrapping (`156..=300px`, `row_space = 1`) into `draw_skill_tooltip_overlay` (`jx2-app`/`jx2-screens` tests, clippy, fmt green; `review-2-1` approved).
