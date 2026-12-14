# TASK-22-94B: Render Dodge / Miss / Dy Floating Overhead Text (`"Né"`, Kinds `6..=9`) in `world_overlays.rs`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1h — stop and re-plan before exceeding 2h
- **Complexity:** `[Complexity: Low]` (`Neon - Low`)
- **Depends on:** [TASK-22-94A](Task-22-94A.md)
- **Evidence:** [docs/evidence/combat-overhead-feedback.md](../../evidence/combat-overhead-feedback.md) — Addendum (2026-12-14)

## Goal
Display floating dodge/evade (`"Né"`) and deflect/dy (`"Đỡ"`) combat feedback text above characters and monsters in `crates/jx2-screens/src/world_overlays.rs` for overhead feedback kinds `6..=9` (`(redmiss)`, `(whitemiss)`, `(reddy)`, `(whitedy)`), using `jx2_combat::feedback::lifetime_ticks` (`8, 8, 7, 7` ticks) and red/white colors matching numeric kinds `0`/`2`.

## STOP — report back, do not improvise, if:
- `CombatFeedbackDescriptor` (`crates/jx2-world/src/render_bridge.rs:363, 1298-1308`) filters out `amount == 0` entries before reaching `emit_combat_feedback` — report before editing.
- Any existing `world_overlays` or `world_overlays_seam_tests` test expects unknown `kind` `6..=9` to format as numeric `amount` or `"MISS"`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-screens/src/world_overlays.rs` (`emit_world_overhead_overlays`, `emit_combat_feedback`, `feedback_lifetime_ticks`, `format_combat_feedback`, lines 142–146 and 489–552).
3. Verify `crates/jx2-world/src/render_bridge.rs:1298-1308` forwards `CombatFeedbackDescriptor` entries with `amount == 0` and `kind in 6..=9` unfiltered into `RenderFrame::combat_feedback`.

## Steps
### Step 1 — `crates/jx2-screens/src/world_overlays.rs` (`feedback_lifetime_ticks`, `format_combat_feedback`)
Replace `feedback_lifetime_ticks` and `format_combat_feedback` (single source of truth via `jx2_combat::feedback::lifetime_ticks`):

```rust
fn feedback_lifetime_ticks(kind: u8) -> i32 {
    jx2_combat::feedback::lifetime_ticks(kind)
}

fn format_combat_feedback(kind: u8, amount: i32) -> (String, [u8; 3], u16) {
    match kind {
        0 => (format!("-{amount}"), [255, 64, 64], 14),
        1 => (format!("+{amount}"), [80, 240, 96], 14),
        2 => (format!("-{amount}"), [248, 248, 248], 14),
        3 => (format!("{amount}!"), [255, 224, 64], 16),
        4 => (format!("+{amount}"), [96, 184, 255], 14),
        5 => (format!("EXP +{amount}"), [255, 212, 72], 14),
        6 => ("Né".to_string(), [255, 64, 64], 14),
        7 => ("Né".to_string(), [248, 248, 248], 14),
        8 => ("Đỡ".to_string(), [255, 64, 64], 14),
        9 => ("Đỡ".to_string(), [248, 248, 248], 14),
        _ if amount == 0 => ("MISS".to_string(), [220, 220, 220], 13),
        _ => (format!("{amount}"), [220, 220, 220], 13),
    }
}
```

### Step 2 — Unit Tests (`crates/jx2-screens/src/world_overlays.rs`)
Add unit tests in `crates/jx2-screens/src/world_overlays.rs`:
- `format_combat_feedback_renders_dodge_and_dy_kinds`: asserts `(text, rgb, font)` for `6 => ("Né", [255, 64, 64], 14)`, `7 => ("Né", [248, 248, 248], 14)`, `8 => ("Đỡ", [255, 64, 64], 14)`, `9 => ("Đỡ", [248, 248, 248], 14)`, and checks `0..=5` remain unchanged.
- `feedback_lifetime_ticks_matches_legacy_table_for_markup_kinds`: asserts `6 | 7 => 8` and `8 | 9 => 7`.
- `emit_combat_feedback_emits_dodge_text_for_zero_amount_kind_6_and_7`: calls `emit_combat_feedback` directly with `CombatFeedbackDescriptor { entity_dw_id: 1, world_mps: (0, 0), horizontal_offset: 15, amount: 0, kind: 6, remaining_ticks: 8, aliases: vec!["(redmiss)".into()] }` (and `kind: 7`), asserting `DrawItem::Text(UiTextCmd)` has `widget == COMBAT_FEEDBACK_DRAW_TAG`, `text == "Né"`, `color == [255, 64, 64]` / `[248, 248, 248]`, and `draw_list.stats.texts` increments.

Run: `cargo test -p jx2-screens --lib world_overlays`
Expect: all tests pass, 0 failed.

## Do NOT touch
- Health bar geometry or border styling in `world_overlays.rs` (owned by `TASK-22-95`).
- Nameplate colors or stature height projection (`TASK-22-89A/B`).

## Done when
- [x] `feedback_lifetime_ticks` delegates to `jx2_combat::feedback::lifetime_ticks` and returns `8` for `6, 7` and `7` for `8, 9`.
- [x] `format_combat_feedback` formats `6/7` as `"Né"` (red/white) and `8/9` as `"Đỡ"` (red/white) without printing `"0"` or `"MISS"`.
- [x] `emit_combat_feedback` emits `"Né"` text commands for active `kind = 6/7` (`amount == 0`) entries (production caller: `emit_world_overhead_overlays -> emit_combat_feedback`).
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib world_overlays` and `cargo test -p jx2-screens --test world_overlays_seam_tests --test playable_runtime_e2e_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test world_overlays_seam_tests --test playable_runtime_e2e_tests -- -D warnings`, `cargo check -p jx2-app`, and `cargo fmt -p jx2-screens -- --check`.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-14: Architect — Created task from `z_unpacked.exe` `0x004e5270` -> `0x0049de0b..0x0049e011`, `0x00b7fc64`/`0x00b7fcd8`, and `world_overlays.rs:489-552` audit.
- 2026-12-14: 4 Neon — Delegated `feedback_lifetime_ticks` to `jx2_combat::feedback::lifetime_ticks`, added dodge/dy (`"Né"`/`"Đỡ"`) formatting for kinds `6..=9`, and added 3 unit tests in `world_overlays.rs`; tests 12 passed (4 unit, 7 seam, 1 e2e); clippy/check/fmt clean.
