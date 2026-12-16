# TASK-23-05A: [SUBAGENT-05] Complete Quests (F11 tree/TaskCan/Triggers), `0x7c`/`0x7a` Dialogs & Map Search

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-23)
- **Branch:** feat/FEAT-23-full-legacy-parity
- **Estimate:** 4h — stop and re-plan before exceeding 6h
- **Depends on:** TASK-23-00C
- **Evidence:** [docs/evidence/parity-audit-ui-screens-and-widgets.md](../../evidence/parity-audit-ui-screens-and-widgets.md) §2; [docs/evidence/parity-audit-gameplay-configs-and-lua.md](../../evidence/parity-audit-gameplay-configs-and-lua.md) §1–3

## Goal
Complete quest, dialog, and map/navigation parity: consume `F11_left.txt` category tree, `MainEventDesc` `finish_step`, `taskid_status.txt`, repeatable metadata, `KUiTaskCan`, F11 scroll buttons, `C2S 0x4a`, `S2C 0x7c CountDownDialog` UI + `C2S 0x53`, `S2C 0x28 msg_type 5..8`/`0x7a` script routing, and Minimap/Regional pan/WorldMap search (`map_search.ini`, `npc_search.ini`, `KUiInputPos`).

## STOP — report back, do not improvise, if:
- `C2S 0x53 CountDownChoice` or `S2C 0x33/0x17` GTask aux decoder is missing from `jx2-protocol` (`TASK-23-00A`).
- `map_search.ini` / `npc_search.ini` encoding differs from standard GBK/TCVN3 INI parsing in `jx2-data`.

## Pre-flight
1. `git status` clean; `TASK-23-00C` is Completed.
2. Inspect `crates/jx2-quest/src/{catalog.rs,store.rs}`, `crates/jx2-app/src/npc_dialog.rs`, and `crates/jx2-screens/src/{minimap.rs,world_map.rs,host/quest_log.rs}`.

## Steps
### Step 1 — `crates/jx2-quest/src/{catalog.rs,store.rs,trigger.rs,view.rs}` & `crates/jx2-nav/src/world_path.rs`
1. Resolve `MainEventDef::finish_step` (`catalog.rs`), replace `"REPEATABLE {n}"` placeholders with catalog metadata (`store.rs`), expose `f11_left` category tree & `KUiTaskCan` acceptable-quest projection (`view.rs`), enforce `taskid_status.txt`, and load `\settings\trigger\{command,kill,log,rect,time}.txt` (`trigger.rs`).
2. Load `\settings\map_search.ini`, `\settings\npc_search.ini`, and `\settings\map_traffic.ini` in `jx2-nav` (`world_path.rs` / new search module).

Run: `cargo test -p jx2-quest --test quest_catalog_tests --test quest_store_tests` & `cargo test -p jx2-nav --test world_path_tests`
Expect: quest catalog/store and nav path tests pass.

### Step 2 — `crates/jx2-app/src/{npc_dialog.rs,news_and_sysmsg.rs}` & `crates/jx2-screens/src/{npc_dialog_panel.rs,host/quest_log.rs,minimap.rs,world_map.rs}`
1. Wire `S2C 0x7c CountDownDialog` view + `C2S 0x53` reply (`npc_dialog.rs`, `npc_dialog_panel.rs`) and `KUiInformation` speaker portrait + `C2S 0x4a RandomTaskCallBack`.
2. Wire F11 scroll buttons (`BtnScrollUp2`/`Down2`/`ScrollIndex_Btn`), `KUiTaskCan`, and `BtnHelp` (`host/quest_log.rs`); wire Minimap/Regional `btnArrow*`/`btnFlag`/`btnDesPos`/`btnPandMap` + WorldMap `MapEdit`/`NpcEdit`/`BtnInputPos` (`KUiInputPos`) + regional `map_links.ini` sections (`minimap.rs`, `world_map.rs`).

Run: `cargo test -p jx2-screens --test world_map_tests --test world_map_runtime_tests` & `cargo test -p jx2-app --test npc_dialog_session_tests --test quest_state_projection_tests`
Expect: map, dialog, and quest tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/host.rs`, `crates/jx2-app/src/game_session.rs`, `crates/jx2-protocol/**`.

## Done when
- [x] `F11_left.txt` tree, `MainEvent` `finish_step`, repeatable task names, `KUiTaskCan`, `S2C 0x7c`/`C2S 0x53`, and Map/NPC search + panning are active
- [x] Scoped tests pass: `cargo test -p jx2-quest --lib`, `cargo test -p jx2-quest --test quest_catalog_tests --test quest_store_tests`, `cargo test -p jx2-nav --lib`, `cargo test -p jx2-app --test npc_dialog_session_tests --test quest_state_projection_tests`, `cargo test -p jx2-screens --test world_map_tests --test world_map_runtime_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-quest -p jx2-nav -p jx2-app -p jx2-screens --lib -- -D warnings` and `cargo fmt -p jx2-quest -p jx2-nav -p jx2-app -p jx2-screens -- --check`
- [x] Sweep: `"REPEATABLE "` stub formatting in `jx2-quest/src/store.rs` removed

## Log (one line per work session, maximum 5)
- 2026-12-16: Completed via Swarm (`exec-12-r` / `fix-12-1` `gemini-4-hydrogen-high`, `review-12-2` `gemini-4-neon-high` APPROVED).
