# FEAT-23 Task Index: Full Legacy Parity & Missing Subsystems Remediation

- **Feature Spec:** [`docs/features/FEAT-23-FULL-LEGACY-PARITY-REMEDIATION.md`](../../features/FEAT-23-FULL-LEGACY-PARITY-REMEDIATION.md)
- **Branch:** `feat/FEAT-23-full-legacy-parity`
- **Aggregate Counts:** Total: `15` | Completed: `15` | In Progress: `0` | Planned: `0`

## Execution Queue & Task Status

| Task ID | Workstream | Priority | Title | Complexity | Status | Depends On |
| :--- | :--- | :---: | :--- | :---: | :---: | :--- |
| [TASK-23-00A](Task-23-00A.md) | `SUBAGENT-00` | `P0` | Implement missing S2C and C2S wire codecs in `jx2-protocol` | `High` | `[x]` Completed | — |
| [TASK-23-00B](Task-23-00B.md) | `SUBAGENT-00` | `P0` | Complete `jx2-ui` widget behaviors, layout engine & loader parity | `High` | `[x]` Completed | — |
| [TASK-23-00C](Task-23-00C.md) | `SUBAGENT-00` | `P0` | Wire Stage 1 extension hooks in `game_session.rs`, `host.rs` & `script_bridge.rs` | `High` | `[x]` Completed | [TASK-23-00A](Task-23-00A.md), [TASK-23-00B](Task-23-00B.md) |
| [TASK-23-01A](Task-23-01A.md) | `SUBAGENT-01` | `P1` | Wire PK protocol (`0x2b`/`0x3a`), modifier attrs & equipment cooldown/speed reductions | `Medium` | `[x]` Completed | [TASK-23-00C](Task-23-00C.md) |
| [TASK-23-01B](Task-23-01B.md) | `SUBAGENT-01` | `P1` | Complete cast validation, skill chaining, procedural scripts & F5/QuickBar UI | `High` | `[x]` Completed | [TASK-23-01A](Task-23-01A.md) |
| [TASK-23-02A](Task-23-02A.md) | `SUBAGENT-02` | `P1` | Complete `0x31` item fields, stack split, item lock ops, storage sort & shop/trade/stall gaps | `High` | `[x]` Completed | [TASK-23-00C](Task-23-00C.md) |
| [TASK-23-02B](Task-23-02B.md) | `SUBAGENT-02` | `P1` | Implement Enhancement, Bagua/Gem Socketing, Crafting, IBShop & `C2S 0x51` | `High` | `[x]` Completed | [TASK-23-02A](Task-23-02A.md) |
| [TASK-23-03A](Task-23-03A.md) | `SUBAGENT-03` | `P1` | Resolve `jx2-world` sync gaps, `npcs.txt` AES/names & `NpcDoing 13..=28` | `High` | `[x]` Completed | [TASK-23-00C](Task-23-00C.md) |
| [TASK-23-03B](Task-23-03B.md) | `SUBAGENT-03` | `P1` | Wire F3 tabs/buttons, Pets, Meridian, LeftPearl, Parade, Collection & RoleStatus HUD | `High` | `[x]` Completed | [TASK-23-03A](Task-23-03A.md) |
| [TASK-23-04A](Task-23-04A.md) | `SUBAGENT-04` | `P1` | Implement Friends (`KUiChatCentre`), Mail (`KUiPostOffice*`) & full Player Context Menu | `High` | `[x]` Completed | [TASK-23-00C](Task-23-00C.md) |
| [TASK-23-04B](Task-23-04B.md) | `SUBAGENT-04` | `P1` | Complete Guild (`0x62`/`0x48`/Totem), Chat Filter/Emote/Menus & Party HUD | `High` | `[x]` Completed | [TASK-23-04A](Task-23-04A.md) |
| [TASK-23-05A](Task-23-05A.md) | `SUBAGENT-05` | `P1` | Complete Quests (F11 tree/TaskCan/Triggers), `0x7c`/`0x7a` Dialogs & Map Search | `High` | `[x]` Completed | [TASK-23-00C](Task-23-00C.md) |
| [TASK-23-05B](Task-23-05B.md) | `SUBAGENT-05` | `P1` | Implement PvP/Battlefield/Arena/Bounty UIs & complete `jx2-script` Lua VM/bindings | `High` | `[x]` Completed | [TASK-23-05A](Task-23-05A.md) |
| [TASK-23-06A](Task-23-06A.md) | `SUBAGENT-06` | `P1` | Wire BladeTrail, AfterimageTrail, PointLights, StatusTints, Day/Night, Weather, Shadows & Ambient Audio | `High` | `[x]` Completed | [TASK-23-00C](Task-23-00C.md) |
| [TASK-23-06B](Task-23-06B.md) | `SUBAGENT-06` | `P2` | Complete Options, InteractiveBar, Help/Alerts/Login UX & `LOW-22-01/02/05/06` | `Medium` | `[x]` Completed | [TASK-23-06A](Task-23-06A.md) |

## Exclusive File Ownership Quick-Reference (Zero Collision)

| Workstream | Stage | Exclusive Files |
| :--- | :---: | :--- |
| `SUBAGENT-00` | 0 | `crates/jx2-protocol/src/**`, `crates/jx2-ui/src/**` (excl. `item_screen.rs`), `crates/jx2-app/src/game_session.rs`, `crates/jx2-screens/src/{host.rs,script_bridge.rs}` |
| `SUBAGENT-01` | 1 | `crates/jx2-combat/src/**`, `crates/jx2-world/src/{pk.rs,player_effect.rs,action_duration.rs}`, `crates/jx2-screens/src/host/skill_screen.rs` |
| `SUBAGENT-02` | 1 | `crates/jx2-item/src/**`, `crates/jx2-app/src/{shop.rs,storage.rs,trade.rs,stall.rs}`, `crates/jx2-screens/src/{equip_shop_panel.rs,host/{item_protection,storage,shop,trade,stall,enhance,crafting,ib_shop}.rs}` |
| `SUBAGENT-03` | 1 | `crates/jx2-world/src/{entity,fsm,sync,template,attr_tables,obj,relation,visibility,team,visual_action,visual_resources,world}.rs`, `crates/jx2-ui/src/item_screen.rs`, `crates/jx2-screens/src/host/{meridian,left_pearl,parade_item,collection,role_status_hud}.rs` |
| `SUBAGENT-04` | 1 | `crates/jx2-social/src/**`, `crates/jx2-screens/src/host/{chat,party,guild,player_interact,friends,mail}.rs` |
| `SUBAGENT-05` | 1 | `crates/jx2-quest/src/**`, `crates/jx2-nav/src/**`, `crates/jx2-script/src/**`, `crates/jx2-app/src/{npc_dialog,automation,news_and_sysmsg}.rs`, `crates/jx2-screens/src/{minimap,world_map,npc_dialog_panel,host/{quest_log,battlefield,arena,bounty}}.rs` |
| `SUBAGENT-06` | 1 | `crates/jx2-render/src/**`, `crates/jx2-audio/src/**`, `crates/jx2-world/src/{subworld,render_bridge,overhead_color}.rs`, `crates/jx2-screens/src/{login,connect_info,role_select,role_preview,options,world_renderer,audio_director,host/{world_huds,help,alerts}}.rs` |
