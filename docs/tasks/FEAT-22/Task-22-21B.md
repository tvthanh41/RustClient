# TASK-22-21B: Render Quickbar `entry_type == 5` item/potion `.spr` icons and stack counts in `host/skill_screen.rs`

- **Status:** `[x]` Completed
- **Severity:** `MEDIUM`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Audit Track 5 `T5-08`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1h — stop and re-plan before exceeding 2h
- **Depends on:** `TASK-22-16` (must be Completed — sequences shared edits to `host/skill_screen.rs`)
- **Evidence:** [docs/evidence/f3-attribute-pad-and-hud-zorder.md](../../evidence/f3-attribute-pad-and-hud-zorder.md) — §5 (Quickbar item/potion icon rendering)

## Goal
Render item/potion `.spr` icons and stack counts on Quickbar slots (`entry_type == 5`) in `crates/jx2-screens/src/host/skill_screen.rs` by resolving `entry.entry_id` as an `ItemInstance.id` through `session.inventory()` and `session.item_catalog()`.

## STOP — report back, do not improvise, if:
- `QuickBarEntry` (`entry_type == 5`, `entry_id`) in `crates/jx2-app/src/game_session.rs:948-958` no longer stores `ItemInstance.id`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-screens/src/host/skill_screen.rs` (Quickbar slot rendering) and `crates/jx2-app/src/game_session.rs:948-958, 3859-3879`.

## Steps
### Step 1 — `crates/jx2-screens/src/host/skill_screen.rs`, resolve `entry_type == 5` item `.spr` & stack count
In Quickbar slot rendering (`entry_type == 4` stays skill icon lookup):
```rust
if entry.entry_type == 5 {
    let placed = u32::try_from(entry.entry_id)
        .ok()
        .and_then(|id| session.inventory()?.item(id));
    let icon_key = placed
        .and_then(|p| session.item_catalog()?.get(p.item.key))
        .and_then(ItemTemplate::resource_path)
        .filter(|p| !p.is_empty())
        .map(|p| SpriteKey::from_path_bytes(p, 0))
        .unwrap_or(SpriteKey::SOLID);
    // Draw icon_key quad inside slot rect (fallback SOLID box if consumed/missing).
    if let Some(qty) = placed.and_then(|p| p.item.quantity()).map(NonZeroU16::get).filter(|&q| q > 1) {
        // Draw bottom-right stack count (h_align: 2, v_align: 2, font: 11, color: [255,255,255], border: Some([0,0,0])).
    }
}
```

### Step 2 — `crates/jx2-screens/tests/quickbar_item_icons_tests.rs`, add Quickbar item icon & stack-count tests
Create `crates/jx2-screens/tests/quickbar_item_icons_tests.rs` verifying:
- Assigning an inventory potion (`entry_type == 5`, `entry_id == item.id`, `quantity == 5`, catalog `resource_path = r"\spr\item\med\potion.spr"`) emits the `.spr` `SpriteKey` quad inside the Quickbar slot and `"5"` text bottom-right.
- Quantity `1` omits the stack count text; a consumed/missing `item_id` falls back cleanly to `SpriteKey::SOLID` without panicking.

Run: `cargo test -p jx2-screens --test quickbar_item_icons_tests --test skill_screen_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/host/chat.rs` (owned by `TASK-22-21A`)
- `KUiSkillBar` (`0xbf32c1af`) (completed in `TASK-22-16`)

## Done when
- [x] Quickbar `entry_type == 5` slots resolve `ItemInstance.id -> PlacedItem -> ItemTemplate::resource_path` `.spr` icon and draw stack count when `quantity > 1`
- [x] `quickbar_item_icons_tests` passes (production caller: `ScreenHost::draw_list` -> Quickbar overlay in `host/skill_screen.rs`)
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test quickbar_item_icons_tests --test skill_screen_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test quickbar_item_icons_tests --test skill_screen_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-08: Rendered Quickbar `entry_type == 5` item `.spr` icons and bottom-right stack counts (`quantity > 1`) with `SpriteKey::SOLID` fallback in `host/skill_screen.rs`, added `quickbar_item_icons_tests.rs`; scoped tests, clippy, fmt, and Neon-High review approved.
