# FEAT-23: Full Legacy Parity & Missing Subsystems Remediation
## Conflict-Free Sub-Agent Execution Packages Across Protocol, UI Widgets, Gameplay, Social, Quests & Rendering

> **Metadata:**
> - **Feature ID:** `FEAT-23`
> - **Priority:** `P1 (Full Legacy Feature Completeness & Parallel Remediation)`
> - **Complexity:** `9/10`
> - **Branch:** `feat/FEAT-23-full-legacy-parity`
> - **Legacy Kingsoft Modules:** `z.exe` (`KProtocolProcess`, `KUi*` 249 classes, `KWnd*` 57 classes, `KLuaScript` 275 functions), `represent3.dll`, `sound.dll`, `\settings\*` (249 tables)
> - **Target Rust Crates:** All 17 production crates (`crates/jx2-*` excluding `jx2-xtask`)
> - **Evidence Baseline:** [Protocol & Opcodes](../evidence/parity-audit-protocol-and-opcodes.md), [UI Screens & Widgets](../evidence/parity-audit-ui-screens-and-widgets.md), [Gameplay Configs & Lua](../evidence/parity-audit-gameplay-configs-and-lua.md), [Stubs, TODOs & Unknowns](../evidence/parity-audit-stubs-todos-and-unknowns.md)

---

## 1. High-Level Overview

An evidence-based 4-layer discovery audit of `RustClient` HEAD against `z_unpacked.exe` (`SHA-256 = 83ba1862…`) and the canonical `\settings\*` / `ui.pak` corpus identified the exact remaining parity surface:
1. **Protocol (`jx2-protocol`, `jx2-app`, `jx2-world`):** `71/141` S2C opcodes have typed decoders (`10` `RawUnknown`, `60` missing incl. live-dropped `0x4c, 0x78, 0x80, 0x8d, 0x92, 0x9b, 0x9d`); `38/84` C2S opcodes have typed encoders (`36` `RawUnknown`, `9` missing, `5` orphaned typed encoders, `4` partially orphaned multiplexers).
2. **UI & Widget Framework (`jx2-ui`, `jx2-screens`):** `63/249` `KUi*` screens implemented (`186` missing across crafting, enhance, friends, mail, IBShop, meridian, PvP/arena, bounty, help/alerts); `14/57` `KWnd*` widget classes wired end-to-end (`13` partial/orphaned, `30` unimplemented); 28+ disconnected `script = None` buttons and disabled tabs across implemented screens.
3. **Gameplay, Tables & Lua (`jx2-combat`, `jx2-item`, `jx2-world`, `jx2-quest`, `jx2-social`, `jx2-script`, `jx2-render`, `jx2-audio`):** `~68/249` `\settings\*` tables loaded (`170+` missing), `48/275` `KLuaScript` bindings (`10` runtime stubs, `11` no-op host commands), plus unconsumed VFX/day-night/weather/ambient/crafting/enhancement/pet/friend/mail systems.
4. **Stubs & Tracked Debt:** `70` tracked `TODO(...)` markers, `1` stale `/auto mp` guard (`U-18-2` already closed), write-only sync struct fields, and `LOW-22-01/02/04/05/06`.

---

## 2. Sub-Agent Partitioning & Exclusive File Ownership Matrix

Execution runs in two stages so parallel Stage 1 sub-agents have **zero file overlap**:

### Stage 0 — `SUBAGENT-00-CORE-FOUNDATION` (Prerequisite, Sequential Gate)
| Task | Exclusive File Ownership | Responsibility |
| :--- | :--- | :--- |
| **`TASK-23-00A`** | `crates/jx2-protocol/src/{opcode.rs,dispatcher.rs,combat.rs,dialog.rs,item.rs,npc.rs,player.rs,quest.rs,social.rs}`, `crates/jx2-protocol/tests/parity_protocol_tests.rs` | Typed S2C/C2S codecs for live-dropped S2C opcodes, PK `0x3a`, `0x33/0x17`, generic `0x32/0x07`, and missing C2S feature opcodes. |
| **`TASK-23-00B`** | `crates/jx2-ui/src/{layout/model.rs,layout/engine.rs,widgets/registry.rs,widgets/mod.rs,widgets/list.rs,widgets/page_set.rs,widgets/rich_text.rs,widgets/scroll.rs,widgets/image.rs,widgets/jigsaw.rs,widgets/button.rs,render/draw_list.rs,render/sprites.rs,shell/mod.rs,shell/loader.rs,tree/mod.rs}`, `crates/jx2-ui/tests/parity_widgets_tests.rs` | Wire `WndProcess`, `WndNpcView`, `WndPageSet`, `WndList`, `WndScrollPanel`, `WndRichText`, `WndDropDownList`/`PopupButtonMenu`/`TreeList`, `Trans` alpha, `Jigsaw` 9-slice, `Pos`/`Size`, `Dock` Measure (`TODO(FEAT-10-13)`), `LayoutLoader` untyped INIs, update PAK order. |
| **`TASK-23-00C`** | `crates/jx2-app/src/game_session.rs`, `crates/jx2-screens/src/{host.rs,script_bridge.rs}`, `crates/jx2-screens/tests/parity_hooks_tests.rs` *(+ initial `host/{enhance,crafting,ib_shop,meridian,left_pearl,parade_item,collection,friends,mail,battlefield,arena,bounty,help,alerts}.rs` stubs)* | Pre-declare Stage 1 submodule slots in `host.rs`, expose extension dispatch hooks in `game_session.rs`/`host.rs`/`script_bridge.rs`, wire `S2C 0x60` server clock & `0x66` params, and unblock `/auto mp`. |

### Stage 1 — Parallel Feature Workstreams (`Depends on: TASK-23-00C`, Zero File Collision)
| Workstream | Tasks | Exclusive File Ownership |
| :--- | :--- | :--- |
| **`SUBAGENT-01`** Combat, Skills & Buffs | `TASK-23-01A`, `TASK-23-01B` | `crates/jx2-combat/src/**`, `crates/jx2-world/src/{pk.rs,player_effect.rs,action_duration.rs}`, `crates/jx2-screens/src/host/skill_screen.rs` |
| **`SUBAGENT-02`** Items, Enhance, Craft & Economy | `TASK-23-02A`, `TASK-23-02B` | `crates/jx2-item/src/**`, `crates/jx2-app/src/{shop.rs,storage.rs,trade.rs,stall.rs}`, `crates/jx2-screens/src/{equip_shop_panel.rs,host/item_protection.rs,host/storage.rs,host/shop.rs,host/trade.rs,host/stall.rs,host/enhance.rs,host/crafting.rs,host/ib_shop.rs}` |
| **`SUBAGENT-03`** World Entities, Pets, Meridian & F3 | `TASK-23-03A`, `TASK-23-03B` | `crates/jx2-world/src/{entity.rs,fsm.rs,sync.rs,template.rs,attr_tables.rs,obj.rs,relation.rs,visibility.rs,team.rs,visual_action.rs,visual_resources.rs,world.rs}`, `crates/jx2-ui/src/item_screen.rs`, `crates/jx2-screens/src/host/{meridian.rs,left_pearl.rs,parade_item.rs,collection.rs,role_status_hud.rs}` |
| **`SUBAGENT-04`** Social, Friends, Mail, Guild & Chat | `TASK-23-04A`, `TASK-23-04B` | `crates/jx2-social/src/**`, `crates/jx2-screens/src/host/{chat.rs,party.rs,guild.rs,player_interact.rs,friends.rs,mail.rs}` |
| **`SUBAGENT-05`** Quests, Maps, Arena & Lua VM | `TASK-23-05A`, `TASK-23-05B` | `crates/jx2-quest/src/**`, `crates/jx2-nav/src/**`, `crates/jx2-script/src/**`, `crates/jx2-app/src/{npc_dialog.rs,automation.rs,news_and_sysmsg.rs}`, `crates/jx2-screens/src/{minimap.rs,world_map.rs,npc_dialog_panel.rs,host/quest_log.rs,host/battlefield.rs,host/arena.rs,host/bounty.rs}` |
| **`SUBAGENT-06`** Render VFX, Audio, Login & System HUDs | `TASK-23-06A`, `TASK-23-06B` | `crates/jx2-render/src/**`, `crates/jx2-audio/src/**`, `crates/jx2-world/src/{subworld.rs,render_bridge.rs,overhead_color.rs}`, `crates/jx2-screens/src/{login.rs,connect_info.rs,role_select.rs,role_preview.rs,options.rs,world_renderer.rs,audio_director.rs,host/world_huds.rs,host/help.rs,host/alerts.rs}` |

---

## 3. Completion Criteria & References

1. All 3 foundation tasks (`TASK-23-00A..C`) and all 12 parallel feature tasks (`TASK-23-01A..23-06B`) pass their scoped verification gates and are integrated cleanly on `feat/FEAT-23-full-legacy-parity`.
2. Full workspace verification (`cargo nextest run --workspace`, `cargo test --workspace --doc`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`) passes at Feature Review (`docs/04_FEATURE_REVIEW_PROCESS.md`).
3. Task index: [`docs/tasks/FEAT-23/INDEX.md`](../tasks/FEAT-23/INDEX.md).
