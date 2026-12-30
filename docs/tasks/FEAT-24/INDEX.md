# FEAT-24 Task Index: Workspace Structural Refactoring & Maintainability Decomposition

- **Feature Spec:** [`docs/features/FEAT-24-WORKSPACE-REFACTORING.md`](../../features/FEAT-24-WORKSPACE-REFACTORING.md)
- **Branch:** `feat/FEAT-24-workspace-refactoring` *(planned; create off `main` only after approval)*
- **Aggregate Counts:** Total: `29` | Completed: `29` | In Progress: `0` | Planned: `0`

## Execution Queue & Task Status

| Task ID | Workstream | Priority | Title | Complexity | Status | Depends On |
| :--- | :--- | :---: | :--- | :---: | :---: | :--- |
| [TASK-24-01](Task-24-01.md) | `WS-A` | `P0` | Extract shared `host/ui_helpers.rs` from `trade.rs` and `enhance.rs` | `Medium` | `[x]` Completed | — |
| [TASK-24-02](Task-24-02.md) | `WS-A` | `P0` | Decompose `host/skill_screen.rs` into `host/skill_screen/` folder-module | `High` | `[x]` Completed | [TASK-24-01](Task-24-01.md) |
| [TASK-24-03](Task-24-03.md) | `WS-A` | `P1` | Decompose `host/guild.rs` into `host/guild/` folder-module | `High` | `[x]` Completed | [TASK-24-01](Task-24-01.md) |
| [TASK-24-04](Task-24-04.md) | `WS-A` | `P1` | Decompose `host/party.rs` into `host/party/` folder-module and isolate `hud_menu` | `Medium` | `[x]` Completed | [TASK-24-01](Task-24-01.md) |
| [TASK-24-05](Task-24-05.md) | `WS-A` | `P2` | Sweep `jx2-screens` callers to `host::ui_helpers` and remove duplicate helpers and shims | `Medium` | `[x]` Completed | [TASK-24-02](Task-24-02.md), [TASK-24-03](Task-24-03.md), [TASK-24-04](Task-24-04.md) |
| [TASK-24-06](Task-24-06.md) | `WS-B` | `P0` | Pivot `host.rs` to `host/mod.rs`, add characterization tests, and extract foundation submodules | `High` | `[x]` Completed | [TASK-24-05](Task-24-05.md) |
| [TASK-24-07](Task-24-07.md) | `WS-B` | `P0` | Extract `login_flow`, `login_input`, `options_menu`, and `draw` from `host/mod.rs` | `High` | `[x]` Completed | [TASK-24-06](Task-24-06.md) |
| [TASK-24-08](Task-24-08.md) | `WS-B` | `P0` | Extract `world_lifecycle` and `world_panel_sync` from `host/mod.rs` | `High` | `[x]` Completed | [TASK-24-07](Task-24-07.md) |
| [TASK-24-09](Task-24-09.md) | `WS-B` | `P0` | Extract `script_commands`, `world_panel_openers`, `world_ui_scripts`, and `world_social_scripts` | `High` | `[x]` Completed | [TASK-24-08](Task-24-08.md) |
| [TASK-24-10](Task-24-10.md) | `WS-B` | `P0` | Decompose `handle_input_inner` into 6 focused input-phase modules | `High` | `[x]` Completed | [TASK-24-09](Task-24-09.md) |
| [TASK-24-11](Task-24-11.md) | `WS-B` | `P1` | Group `WorldItems` into 8 private state components and unify screen-close reconciliation | `High` | `[x]` Completed | [TASK-24-10](Task-24-10.md) |
| [TASK-24-12](Task-24-12.md) | `WS-C` | `P0` | Pivot `game_session.rs` to `game_session/mod.rs` and extract pure-type & test submodules | `High` | `[x]` Completed | — |
| [TASK-24-13](Task-24-13.md) | `WS-C` | `P0` | Extract 8 domain `impl GameSession` modules from `game_session/mod.rs` | `High` | `[x]` Completed | [TASK-24-12](Task-24-12.md) |
| [TASK-24-14](Task-24-14.md) | `WS-C` | `P0` | Extract and decompose `feed_network_frame_inner` into `network_dispatch` and `network_reconcile` | `High` | `[x]` Completed | [TASK-24-13](Task-24-13.md) |
| [TASK-24-15](Task-24-15.md) | `WS-C` | `P2` | Group isolated `GameSession` private fields into 6 sub-state structs and split cast helpers | `Medium` | `[x]` Completed | [TASK-24-14](Task-24-14.md) |
| [TASK-24-16](Task-24-16.md) | `WS-D` | `P0` | Decompose `jx2-ui/src/item_screen.rs` into `item_screen/` folder-module | `High` | `[x]` Completed | — |
| [TASK-24-17](Task-24-17.md) | `WS-D` | `P2` | Decompose `jx2-ui/src/render/draw_list.rs` into `render/draw_list/` folder-module | `Medium` | `[x]` Completed | — |
| [TASK-24-18](Task-24-18.md) | `WS-D` | `P2` | Decompose `jx2-ui/src/shell/mod.rs` into `screen`, `dispatch`, `draw`, and `tests` | `Medium` | `[x]` Completed | — |
| [TASK-24-19](Task-24-19.md) | `WS-E` | `P0` | Add `WorldEntity::new_baseline` and decompose `jx2-world/src/world.rs` into `world/` | `High` | `[x]` Completed | — |
| [TASK-24-20](Task-24-20.md) | `WS-E` | `P0` | Decompose `jx2-world/src/sync.rs` into `sync/` folder-module | `High` | `[x]` Completed | [TASK-24-19](Task-24-19.md) |
| [TASK-24-21](Task-24-21.md) | `WS-E` | `P0` | Decompose `jx2-world/src/render_bridge.rs` into `render_bridge/` folder-module | `High` | `[x]` Completed | — |
| [TASK-24-22](Task-24-22.md) | `WS-F` | `P1` | Decompose `jx2-render/src/npcres.rs` into `npcres/` folder-module | `High` | `[x]` Completed | — |
| [TASK-24-23](Task-24-23.md) | `WS-F` | `P1` | Decompose `jx2-render/src/entity_pipeline.rs` into `entity_pipeline/` folder-module | `High` | `[x]` Completed | — |
| [TASK-24-24](Task-24-24.md) | `WS-F` | `P1` | Decompose `jx2-screens/src/world_renderer.rs` into `world_renderer/` folder-module | `High` | `[x]` Completed | [TASK-24-23](Task-24-23.md) |
| [TASK-24-25](Task-24-25.md) | `WS-F` | `P2` | Split Tong protocol out of `jx2-protocol/src/chat.rs` into `chat/` folder-module | `Medium` | `[x]` Completed | — |
| [TASK-24-26](Task-24-26.md) | `WS-F` | `P2` | Decompose multi-domain `jx2-protocol/src/social.rs` into `social/` folder-module | `Medium` | `[x]` Completed | — |
| [TASK-24-27](Task-24-27.md) | `WS-F` | `P2` | Decompose multi-domain `jx2-protocol/src/item.rs` into `item/` folder-module | `Medium` | `[x]` Completed | — |
| [TASK-24-28](Task-24-28.md) | `WS-F` | `P2` | Decompose `jx2-script/src/runtime.rs` into `runtime/` folder-module | `Medium` | `[x]` Completed | — |
| [TASK-24-29](Task-24-29.md) | `GATE` | `P0` | Run `FEAT-24` full workspace verification gate and post-refactor line-count audit | `Medium` | `[x]` Completed | `TASK-24-05, 11, 15, 16, 17, 18, 20, 21, 22, 24, 25, 26, 27, 28` |

## Exclusive File Ownership Quick-Reference

| Workstream | Mode | Exclusive Paths |
| :--- | :---: | :--- |
| `WS-A` | `24-01 -> {24-02,03,04} -> 24-05` | `crates/jx2-screens/src/host/{ui_helpers,skill_screen,guild,party,trade,enhance}.rs` + duplicate-helper sweep |
| `WS-B` | Sequential (`24-06..11` after `24-05`) | `crates/jx2-screens/src/host.rs` -> `crates/jx2-screens/src/host/**` (excluding `WS-A` folders) |
| `WS-C` | Sequential (`24-12..15`) | `crates/jx2-app/src/game_session.rs` -> `crates/jx2-app/src/game_session/**` |
| `WS-D` | Parallel (`24-16, 17, 18`) | `crates/jx2-ui/src/{item_screen.rs, render/draw_list.rs, shell/mod.rs}` |
| `WS-E` | `24-19 -> 24-20`; `24-21` parallel | `crates/jx2-world/src/{entity.rs, world.rs, sync.rs, render_bridge.rs}` |
| `WS-F` | `24-23 -> 24-24`; others parallel | `crates/jx2-render/src/{npcres,entity_pipeline}.rs`, `crates/jx2-screens/src/world_renderer.rs`, `crates/jx2-protocol/src/{chat,social,item}.rs`, `crates/jx2-script/src/runtime.rs` |
| `GATE` | Final (after all terminal tasks) | Verification-only + addendum in `docs/evidence/workspace-refactoring-inventory.md` |
