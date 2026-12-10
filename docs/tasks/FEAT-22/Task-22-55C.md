# TASK-22-55C: Wire `UiCooldownSweep` across all 5 skill UI surfaces (`KUiSkillBar`, `KUiQuickBar`, F5, `KUiSkillTree`, `KUiSelectSkillLevel`)

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, missing skill cooldown UI overlay remediation)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** TASK-22-55A (must be Completed), TASK-22-55B (must be Completed)
- **Evidence:** [docs/evidence/skill-cooldown-clock-sweep.md](../../evidence/skill-cooldown-clock-sweep.md) — §1, §2, §4, §6

## Goal
Render the legacy `[0, 0, 0, 128]` clockwise radial `UiCooldownSweep` overlay on every skill slot across `KUiSkillBar`, `KUiQuickBar`, `KUiFightSkill` (F5), `KUiSkillTree`, and `KUiSelectSkillLevel` through one shared helper.

## STOP — report back, do not improvise, if:
- Any existing test in `skill_bar_hud_tests` or `skill_screen_tests` asserts `DrawItem::Quad` count or `tint == [0, 0, 0, 160]` for QuickBar cooldowns (update those assertions to `DrawItem::CooldownSweep` / `[0, 0, 0, 128]`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `TASK-22-55A` (`GameSession::skill_cooldown_progress`) and `TASK-22-55B` (`DrawItem::CooldownSweep`) are Completed.

## Steps
### Step 1 — `crates/jx2-screens/src/host/skill_screen.rs`, symbol `push_skill_cooldown_sweep` *(new)*
Add one shared helper:

```rust
fn push_skill_cooldown_sweep(
    part: &mut DrawList,
    widget: WidgetId,
    dst: RectI,
    scissor: RectI,
    session: &GameSession,
    skill_id: u16,
) {
    let progress = session.skill_cooldown_progress(skill_id);
    if progress.is_finite() && progress < 1.0 && !dst.is_empty() && !scissor.is_empty() {
        part.items.push(DrawItem::CooldownSweep(UiCooldownSweep {
            widget,
            dst,
            progress: progress.max(0.0),
            tint: [0, 0, 0, 128],
            scissor,
        }));
    }
}
```

### Step 2 — `crates/jx2-screens/src/host/skill_screen.rs`, invoke `push_skill_cooldown_sweep` in all 5 surfaces
Call `push_skill_cooldown_sweep` strictly **after** the skill icon quad and **before** level text / hotkey number / selection border on all 5 surfaces:
1. `draw_skill_bar_slot` (`KUiSkillBar` `ImediaLeftSkill` & `ImediaRightSkill`)
2. `draw_legacy_quickbar_overlay` (`KUiQuickBar` `MainBox_0..7` for `entry_type == 4` using per-slot `clipped[col]` scissor, replacing `build_cooldown_quads`) and fallback `draw_quickbar_hud` (using `QuickBarHudModel::build_cooldown_sweeps`)
3. `draw_f5_overlay` (`KUiFightSkill` Tab 0)
4. `draw_skill_tree_popup_overlay` (`KUiSkillTree` `0x49ed0636`)
5. `draw_f5_level_picker_overlay` (`KUiSelectSkillLevel` `0xbf2403f6`)

### Step 3 — `crates/jx2-screens/tests/skill_cooldown_sweep_tests.rs` *(new test file per rule 2.7; `skill_bar_hud_tests.rs` & `skill_screen_tests.rs` > 1,500 lines)*
Test that casting a skill with non-zero cooldown emits `DrawItem::CooldownSweep` (with `0.0 <= progress < 1.0` and `tint == [0, 0, 0, 128]`, ordered after the icon quad and before level/hotkey text) across all 5 surfaces (`KUiSkillBar`, `KUiQuickBar`, `KUiFightSkill`, `KUiSkillTree`, `KUiSelectSkillLevel`), shares mutex cooldown across linked skills, and disappears once `progress >= 1.0`.

Run: `cargo test -p jx2-screens --test skill_cooldown_sweep_tests --test skill_bar_hud_tests --test skill_screen_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-combat/**`, `crates/jx2-world/**`, or 2D `.3e` ready-flash (`U-CD-1`).

## Done when
- [x] All 5 skill UI surfaces emit `DrawItem::CooldownSweep` via `push_skill_cooldown_sweep` between icon quad and text/border overlays.
- [x] `KUiQuickBar` uses per-slot clipped scissors instead of `viewport_rect` and no longer emits `[0, 0, 0, 160]` rectangular cooldown quads.
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test skill_cooldown_sweep_tests --test skill_bar_hud_tests --test skill_screen_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test skill_cooldown_sweep_tests --test skill_bar_hud_tests --test skill_screen_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`.
- [x] Sweep: `rg "build_cooldown_quads" crates/` returns 0 active callers in `crates/jx2-screens/src/`.

## Log (one line per work session, maximum 5)
- 2026-12-10: Wired `push_skill_cooldown_sweep` (`DrawItem::CooldownSweep`) across all 5 skill UI surfaces (`KUiSkillBar`, `KUiQuickBar`, F5, `KUiSkillTree`, `KUiSelectSkillLevel`) and added `skill_cooldown_sweep_tests.rs`; scoped tests/clippy/fmt clean and Neon review approved.
