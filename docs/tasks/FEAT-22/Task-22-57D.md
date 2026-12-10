# TASK-22-57D: Mark `ChatRoom_List` penetrable so bottom-left world right-clicks reach `MouseForce1`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1h — stop and re-plan before exceeding 2h
- **Depends on:** TASK-22-57C
- **Evidence:** [docs/evidence/right-click-cast-target-clamp-and-fsm-gates.md](../../evidence/right-click-cast-target-clamp-and-fsm-gates.md) — §5 (`RC-6`)

## Goal
Mark legacy chat log widget `ChatRoom_List` (`0x181bce67`) with `WidgetFlags::PENETRABLE` so world clicks in the transparent bottom-left chat log region pass through `is_input_consumed_at` to `MouseForce1` / `MouseAction`, while keeping chat scrolling, filter tabs, item-link clicks, and `InputEdit` intact.

## STOP — report back, do not improvise, if:
- Marking `ChatRoom_List` `PENETRABLE` breaks `hud_zorder_layering_tests.rs:188` (`find_unobstructed_point` expects `ChatRoom_List` to hit-test). In that case, hand back to re-plan whether `is_input_consumed_at` for right-clicks or `hud_zorder_layering_tests` should be adjusted instead.

## Pre-flight
1. `git status` clean; on branch `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `TASK-22-57C` is Completed and `crates/jx2-screens/src/host/chat.rs` defines `bind_legacy_chat_widgets`.

## Steps
### Step 1 — `crates/jx2-screens/src/host/chat.rs`, `bind_legacy_chat_widgets`
In `bind_legacy_chat_widgets` (next to `WndMain`), mark `"ChatRoom_List"` penetrable:
```rust
    if let Some(id) = screen.tree.find("ChatRoom_List") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.insert(WidgetFlags::PENETRABLE);
        }
    }
```
Verify `is_chat_scroll_target` (`w.absolute.contains(cursor)`), `hit_filter_tab`, item-link hit-testing, and `InputEdit` continue to function independently of `PENETRABLE`.

Run: `cargo test -p jx2-screens --test hud_zorder_layering_tests --test chat_commands_links_news_tests --test chat_legacy_layout_tests`
Expect: all tests pass (if `hud_zorder_layering_tests` fails on `ChatRoom_List`, stop per STOP condition).

### Step 2 — `crates/jx2-screens/tests/viewport_right_and_zoom_tests.rs`
Add a regression test entering the legacy world with `0x181bce67` chat open and `ID = 107` (`Bá Vương Quyền`) bound to `right_skill`, sending a `MouseDown::Right` click inside `ChatRoom_List`'s bounding box (not on an item link or button), and asserting `MouseForce1` dispatches and queues `C2S 0x23` (`cmd = 3`), while mouse wheel over `ChatRoom_List` still scrolls chat and clicking `InputEdit` still focuses chat input.

Run: `cargo test -p jx2-screens --test viewport_right_and_zoom_tests`
Expect: all tests pass.

## Do NOT touch
- `crates/jx2-combat`, `crates/jx2-app`, `crates/jx2-world`, `InputEdit` or chat toolbar buttons.

## Done when
- [x] `ChatRoom_List` has `WidgetFlags::PENETRABLE` in `bind_legacy_chat_widgets` without breaking chat scroll, item links, filter tabs, or `InputEdit`
- [x] Regression test in `viewport_right_and_zoom_tests.rs` passes (caller: `host.rs MouseDown::Right -> !shell.is_input_consumed_at -> MouseForce1`)
- [x] Scoped tests pass (`viewport_right_and_zoom_tests` 10/10, `hud_zorder_layering_tests` 5/5, `chat_legacy_layout_tests` 3/3, `jx2-screens --lib` 39/39; `chat_commands_links_news_tests` 7/8 passed with 1 pre-existing unrelated `TASK-22-51C` failure at line 532)
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test viewport_right_and_zoom_tests --test hud_zorder_layering_tests -- -D warnings`, `cargo fmt -p jx2-screens -- --check`
- [x] Sweep: `ChatRoom_List` in `crates/jx2-screens/src/host/chat.rs` sets `WidgetFlags::PENETRABLE`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-10: Marked `ChatRoom_List` with `WidgetFlags::PENETRABLE` and verified RMB world-cast passthrough, discriminating chat scrollback/zoom, and `InputEdit` focus in `viewport_right_and_zoom_tests` (`Neon - High` re-review approved; `chat_commands_links_news_tests:532` confirmed pre-existing `TASK-22-51C` failure).
