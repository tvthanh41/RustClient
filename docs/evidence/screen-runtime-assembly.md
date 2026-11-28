# Evidence: Rust screen runtime assembly

- **Artifact:** crates/jx2-ui/src/shell/mod.rs — 47,946 bytes — SHA-256 885bd3f25cab28c467871454b4c0c35cdb276262daba8867ca3a4fca4e1843e0. Workspace source at 6619f34336fb538990c4157854d2ac0eca01d269.
- **Date:** 2026-11-28
- **Confidence:** observed for source, dependency declarations, and tests. Derived for the assembly gap.
- **Reproduce:** Run the source searches and existing seam tests below from the workspace root.
- **Used by:** [TASK-15-01](../tasks/FEAT-15/Task-15-01.md), [TASK-15-02](../tasks/FEAT-15/Task-15-02.md), [TASK-15-03](../tasks/FEAT-15/Task-15-03.md), [TASK-15-04](../tasks/FEAT-15/Task-15-04.md), [TASK-15-05](../tasks/FEAT-15/Task-15-05.md), [TASK-15-06](../tasks/FEAT-15/Task-15-06.md), [TASK-15-07](../tasks/FEAT-15/Task-15-07.md), [TASK-15-08](../tasks/FEAT-15/Task-15-08.md), [TASK-15-12-02](../tasks/FEAT-15/Task-15-12-02.md), [TASK-15-14-02](../tasks/FEAT-15/Task-15-14-02.md), [TASK-15-15](../tasks/FEAT-15/Task-15-15.md), [TASK-15-16](../tasks/FEAT-15/Task-15-16.md), [TASK-15-17](../tasks/FEAT-15/Task-15-17.md), [TASK-15-18](../tasks/FEAT-15/Task-15-18.md), [TASK-15-21](../tasks/FEAT-15/Task-15-21.md), [TASK-15-22](../tasks/FEAT-15/Task-15-22.md)

| ID | Source location | Observation |
| --- | --- | --- |
| R1 | [jx2-ui manifest](../../crates/jx2-ui/Cargo.toml), [jx2-app manifest](../../crates/jx2-app/Cargo.toml) | jx2-ui depends on jx2-app for production. jx2-app depends on jx2-ui only for tests and examples. Assembling the two crates in a consumer avoids a production dependency cycle. The tracked workspace has app and shell examples but no unified screen executable. |
| R2 | [UiEvent::from_input_with_modifiers](../../crates/jx2-ui/src/event/mod.rs), [DawnUiShell](../../crates/jx2-ui/src/shell/mod.rs) | An input conversion path, window instances, stacking, modal ownership, and rendering primitives already exist. The same viewport and metrics must reach event dispatch and draw-list generation. |
| R3 | DawnUiShell::handle_with, smart_esc, and escape in [shell/mod.rs](../../crates/jx2-ui/src/shell/mod.rs) | Shell routing gives focused edits and active drags priority. It reports a closed screen and consumes escape when it cancels an interaction or closes a screen. smart_esc alone exposes a closed hash as Option and cannot describe every handled Esc case. |
| R4 | [ItemScreenController](../../crates/jx2-ui/src/item_screen.rs), [item integration tests](../../crates/jx2-app/tests/item_ui_integration_tests.rs) | Existing F3/F4 layout, drag, draw, tooltip, and room-selection paths already cross UI and GameSession in a test harness. The production screen input and render caller is still needed. |
| R5 | [LocalSkillRoster](../../crates/jx2-combat/src/roster.rs), [GameSession](../../crates/jx2-app/src/game_session.rs), [QuickBarHudModel](../../crates/jx2-ui/src/widgets/quickbar.rs) | Source ownership exists for learned levels and QuickBar state. A read-only roster view and a screen-to-QuickBar drop caller are integration work. |
| R6 | GameSession::request_automove and visual_entity_mps in [game_session.rs](../../crates/jx2-app/src/game_session.rs) | Physical entity positions and same-map movement requests are available. A screen can define a single invertible projection for map drawing and click input without another pathfinder. |

~~~powershell
rg -n 'DawnUiShell|ItemScreenController' crates/jx2-app/src crates/jx2-ui/src
rg --files crates -g main.rs
cargo test -p jx2-ui --test shell_tests esc
cargo test -p jx2-app --test item_ui_integration_tests --test combat_input_routing_tests
~~~

The four Esc tests, ten item integration tests, and one combat input routing test passed. These runs exercise existing pieces and do not demonstrate a production screen host.

## Addendum (2026-11-28) — Host input and equipment handoffs

| ID | Source location | Observation |
| --- | --- | --- |
| R7 | `UiEvent::from_input_with_modifiers` in [event/mod.rs](../../crates/jx2-ui/src/event/mod.rs), `is_escape_pressed` in [shell/mod.rs](../../crates/jx2-ui/src/shell/mod.rs) | Event conversion carries the key repeat flag. The shell's Escape predicate accepts any pressed Escape, so a host that requires one action per physical press must suppress repeat before its shell dispatch. |
| R8 | `ItemScreenController::handle_input` in [item_screen.rs](../../crates/jx2-ui/src/item_screen.rs), `GameSession::request_item_move` in [game_session.rs](../../crates/jx2-app/src/game_session.rs), `EquipmentView::check_equip_request` in [equipment.rs](../../crates/jx2-item/src/equipment.rs) | The item controller dispatches its event through the shell internally and accepts eligibility from its caller. The session rejects `EquipRequirements::Unknown` for an equipment target. The item integration harness supplies an explicit fixture value. A source scan of production crates identified consumers of `EquipRequirements::Met` and no producer for a live equip decision. |

`rg -n 'EquipRequirements::(Met|Unknown)' crates -g '*.rs' --glob '!**/tests/**' --glob '!**/examples/**'` reproduces the production scan.

**U-1** — The screen host needs an authoritative equipment eligibility producer before it can enable live equip requests. [TASK-15-21](../tasks/FEAT-15/Task-15-21.md) owns the evidence and follow-up contract. [TASK-15-04](../tasks/FEAT-15/Task-15-04.md) can route bag movement and verify the equip seam with explicit fixture eligibility while live unknowns stay blocked.
