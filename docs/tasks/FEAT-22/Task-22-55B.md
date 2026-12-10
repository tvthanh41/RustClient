# TASK-22-55B: Add legacy clockwise 12-o'clock `UiCooldownSweep` triangle-fan primitive to `DrawList` and `UiRenderer`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, radial clock-sweep cooldown primitive)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** TASK-22-51C (must be Completed)
- **Evidence:** [docs/evidence/skill-cooldown-clock-sweep.md](../../evidence/skill-cooldown-clock-sweep.md) — §2, §4, §6

## Goal
Implement the legacy `KRUShadowClock` (`represent3.dll 0x10024040..0x100246ee`) clockwise 12-o'clock radial triangle-fan primitive as `DrawItem::CooldownSweep` in `DrawList` and batch it into `UiRenderer` via `SpriteKey::SOLID` with zero new shaders.

## STOP — report back, do not improvise, if:
- Any non-`jx2-ui` crate has an exhaustive `match DrawItem` that fails to compile (inspect `rg "DrawItem::" crates/` first and update if trivial, or hand back if outside scope).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `UiRenderer::build_batches` (`crates/jx2-ui/src/render/renderer.rs`) uses `TriangleList` with `cull_mode: None` and `SpriteKey::SOLID` 1x1 white texel.

## Steps
### Step 1 — `crates/jx2-ui/src/render/draw_list.rs`, symbols `UiCooldownSweep` *(new)*, `DrawItem::CooldownSweep` *(new)*, `cooldown_sweep_fan_points` *(new)*, `DrawList::cooldown_sweeps` *(new)*
- Add `UiCooldownSweep { pub widget: WidgetId, pub dst: RectI, pub progress: f32, pub tint: [u8; 4], pub scissor: RectI }` and variant `DrawItem::CooldownSweep(UiCooldownSweep)`. Update `DrawItem::widget` and `DrawList::extend`/`cooldown_sweeps`.
- Implement `pub fn cooldown_sweep_fan_points(dst: RectI, progress: f32) -> Vec<[f32; 2]>` matching `represent3.dll 0x10024040..0x100246ee`: return empty if `!progress.is_finite() || progress >= 1.0 || dst.is_empty()`, clamp `p = progress.max(0.0)`, build `pts[0..6]`, `mid[0..4]`, `n_base = (5.5_f32 - 4.0 * p).ceil() as usize`, `edge_idx = ((4.0 * p + 0.5) as i32) % 4`, clamp `sweep_pt` to `[x1, x2] x [y1, y2]`, and return `[pts[0], pts[1], ..., pts[n_base - 1], sweep_pt]`.

### Step 2 — `crates/jx2-ui/src/render/renderer.rs`, symbol `UiRenderer::build_batches`
In `DrawItem::CooldownSweep(sweep)`: compute `fan = cooldown_sweep_fan_points(sweep.dst, sweep.progress)`; if `fan.len() >= 3` and `!clamped_scissor.is_empty()`, sample `SpriteKey::SOLID` center UV and push `(fan[0], fan[i], fan[i + 1])` for `i in 1..fan.len() - 1` into `prepared.vertices` under `BatchSource::SpriteAtlas`.

### Step 3 — `crates/jx2-ui/src/widgets/quickbar.rs`, symbol `QuickBarHudModel::build_cooldown_sweeps` *(new)*
Add `pub fn build_cooldown_sweeps(&self, views: &[QuickBarSlotView], scissors: &[RectI]) -> Vec<UiCooldownSweep>` emitting `progress = (1.0 - view.cooldown_fraction).clamp(0.0, 1.0)` with `tint = [0, 0, 0, 128]` (`0x80000000`) and per-slot scissor when `0.0 < cooldown_fraction <= 1.0`.

### Step 4 — `crates/jx2-ui/tests/draw_list_tests.rs` & `crates/jx2-ui/tests/combat_quickbar_ui_tests.rs`
Test `cooldown_sweep_fan_points` vertex counts/quadrants (`p = 0.0, 0.125, 0.25, 0.5, 0.75, 0.9, 1.0`), headless `UiRenderer` pixel coverage (at `p = 0.5`, left half darkened and right half clear; at `p = 0.25`, top-right quadrant clear and other 3 darkened), and `build_cooldown_sweeps`.

Run: `cargo test -p jx2-ui --test draw_list_tests --test combat_quickbar_ui_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/host/skill_screen.rs` (owned by `TASK-22-55C`).

## Done when
- [x] `DrawItem::CooldownSweep` and `cooldown_sweep_fan_points` match `represent3.dll 0x10024040..0x100246ee` and render in `UiRenderer` with `ALPHA_BLENDING`.
- [x] Exhaustive sweep of `DrawItem::` across `crates/` compiles cleanly.
- [x] Scoped tests pass: `cargo test -p jx2-ui --lib --test draw_list_tests --test combat_quickbar_ui_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-ui --lib --test draw_list_tests --test combat_quickbar_ui_tests -- -D warnings` (plus `cargo check -p jx2-screens`) and `cargo fmt -p jx2-ui -- --check`.
- [x] No unread field/state added.

## Log (one line per work session, maximum 5)
- 2026-12-10: Implemented `UiCooldownSweep`, `DrawItem::CooldownSweep`, `cooldown_sweep_fan_points`, `UiRenderer` triangle-fan batching, and `QuickBarHudModel::build_cooldown_sweeps`; scoped `jx2-ui` tests/clippy/fmt + `jx2-screens`/`jx2-app` checks clean and Neon review approved.
