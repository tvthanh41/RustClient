# TASK INDEX: FEAT-11 — World Entity Simulation & State Machine

Task navigation and current counts only. Read the linked task document for requirements, bug evidence, dependencies, execution logs, and review results.

[Master index](../MASTER_TASK_INDEX.md) · [Feature specification](../../features/FEAT-11-ENTITY-AND-WORLD-SIM.md) · [Planning research (frozen)](RE-FINDINGS.md)

| Total tasks | Completed | In progress | Planned |
| :---: | :---: | :---: | :---: |
| 120 | 119 | 0 | 1 |

Counts include primary tasks and sub-tasks owned by this feature.

## Primary tasks

| Task | Title | Status |
| :--- | :--- | :--- |
| [TASK-11-01](Task-11-01.md) | Entity model and template loading | [x] Completed |
| [TASK-11-02](Task-11-02.md) | Spatial partitioning and region handover | [x] Completed |
| [TASK-11-03](Task-11-03.md) | Character state machine and movement | [x] Completed |
| [TASK-11-04](Task-11-04.md) | Protocol framing and wire codecs | [x] Completed |
| [TASK-11-05](Task-11-05.md) | Network entity synchronization | [x] Completed |
| [TASK-11-06](Task-11-06.md) | Entity visual bridge (parent plan) | [x] Completed |
| [TASK-11-07](Task-11-07.md) | Simulation tick and application integration (parent plan) | [x] Completed |

## Task-11-04 sub-tasks

| Task | Title | Status |
| :--- | :--- | :--- |
| [TASK-11-04-01](Task-11-04-01.md) | S2C opcodes 0x88/0x89 codecs | [x] Completed |
| [TASK-11-04-02](Task-11-04-02.md) | Correct unverified S2C 0x70..0x74 | [x] Completed |
| [TASK-11-04-03](Task-11-04-03.md) | Replace S2C 0x34 and 0x65 wire codecs | [x] Completed |
| [TASK-11-04-04](Task-11-04-04.md) | Add S2C 0x3A player PK sync wire codec | [x] Completed |

## Task-11-05 sub-tasks

| Task | Title | Status |
| :--- | :--- | :--- |
| [TASK-11-05-01](Task-11-05-01.md) | Player identity header mapping | [x] Completed |
| [TASK-11-05-02](Task-11-05-02.md) | Player tail fields and attributes | [x] Completed |
| [TASK-11-05-03](Task-11-05-03.md) | Player string field mapping | [x] Completed |
| [TASK-11-05-04](Task-11-05-04.md) | Local-player login position | [x] Completed |
| [TASK-11-05-05](Task-11-05-05.md) | Non-local flags and life baseline | [x] Completed |
| [TASK-11-05-06](Task-11-05-06.md) | Command 8 side effects and buff purge | [x] Completed |
| [TASK-11-05-07](Task-11-05-07.md) | Naming, anchors, and research boundaries | [x] Completed |
| [TASK-11-05-08](Task-11-05-08.md) | Sex diagnostics and schema cleanup | [x] Completed |
| [TASK-11-05-09](Task-11-05-09.md) | Feature-flag mask and field documentation | [x] Completed |
| [TASK-11-05-10](Task-11-05-10.md) | Non-empty NPC title guard | [x] Completed |
| [TASK-11-05-11](Task-11-05-11.md) | NPC paperdoll field offsets | [x] Completed |
| [TASK-11-05-12](Task-11-05-12.md) | Secondary-name probe and copy semantics | [x] Completed |
| [TASK-11-05-13](Task-11-05-13.md) | Login player state-flags mapping | [x] Completed |
| [TASK-11-05-14](Task-11-05-14.md) | Login-position side effects and tracking | [x] Completed |
| [TASK-11-05-15](Task-11-05-15.md) | Player resource-state diagnostics | [x] Completed |
| [TASK-11-05-16](Task-11-05-16.md) | Test mask and acceptance-evidence cleanup | [x] Completed |
| [TASK-11-05-17](Task-11-05-17.md) | Four-bit mode mirror | [x] Completed |
| [TASK-11-05-18](Task-11-05-18.md) | Min-sync player-state diagnostics | [x] Completed |

## Task-11-06 sub-tasks

| Task | Title | Status |
| :--- | :--- | :--- |
| [TASK-11-06-01](Task-11-06-01.md) | Normal NPC resource loading | [x] Completed |
| [TASK-11-06-02](Task-11-06-02.md) | Player paperdoll and mount composition | [x] Completed |
| [TASK-11-06-03](Task-11-06-03.md) | Action mapping and visual playback | [x] Completed |
| [TASK-11-06-04](Task-11-06-04.md) | FSM duration integration | [x] Completed |
| [TASK-11-06-05](Task-11-06-05.md) | Relations and mode consumer | [x] Completed |
| [TASK-11-06-06](Task-11-06-06.md) | Entity visibility eligibility policy | [x] Completed |
| [TASK-11-06-07](Task-11-06-07.md) | Overhead text and health descriptors | [x] Completed |
| [TASK-11-06-08](Task-11-06-08.md) | Visual cache, transforms, and scene collection | [x] Completed |
| [TASK-11-06-09](Task-11-06-09.md) | Reconcile `Task-11-07.md` handoff contract | [x] Completed |
| [TASK-11-06-10](Task-11-06-10.md) | Finite NPC geometry validation | [x] Completed |
| [TASK-11-06-11](Task-11-06-11.md) | Shared parsed NPC resources | [x] Completed |
| [TASK-11-06-12](Task-11-06-12.md) | Independent NPC fixture expectations | [x] Completed |
| [TASK-11-06-13](Task-11-06-13.md) | Builder failure coverage | [x] Completed |
| [TASK-11-06-14](Task-11-06-14.md) | Invalid cache-entry rejection and recovery | [x] Completed |
| [TASK-11-06-15](Task-11-06-15.md) | Archive precedence in loader manifests | [x] Completed |
| [TASK-11-06-16](Task-11-06-16.md) | Retained invalid-resource eviction | [x] Completed |
| [TASK-11-06-17](Task-11-06-17.md) | Required player-part resolution | [x] Completed |
| [TASK-11-06-18](Task-11-06-18.md) | Finite player geometry validation | [x] Completed |
| [TASK-11-06-19](Task-11-06-19.md) | Player animation timing validation | [x] Completed |
| [TASK-11-06-20](Task-11-06-20.md) | Independent animation metadata expectations | [x] Completed |
| [TASK-11-06-21](Task-11-06-21.md) | Playback and mount assertions | [x] Completed |
| [TASK-11-06-22](Task-11-06-22.md) | Residual playback assertions | [x] Completed |
| [TASK-11-06-23](Task-11-06-23.md) | Mount playback continuation assertions | [x] Completed |
| [TASK-11-06-24](Task-11-06-24.md) | Explicit initial-command durations | [x] Completed |
| [TASK-11-06-25](Task-11-06-25.md) | Conflicting initial-command metadata assertions | [x] Completed |
| [TASK-11-06-26](Task-11-06-26.md) | Viewer raw-state relation precedence | [x] Completed |
| [TASK-11-06-27](Task-11-06-27.md) | Peace byte and kind-6 precedence | [x] Completed |
| [TASK-11-06-28](Task-11-06-28.md) | Relation names and raw-value provenance | [x] Completed |
| [TASK-11-06-29](Task-11-06-29.md) | NPC state and command alignment | [x] Completed |
| [TASK-11-06-30](Task-11-06-30.md) | Duration unit-test repair | [x] Completed |
| [TASK-11-06-31](Task-11-06-31.md) | Relation display-category rename | [x] Completed |
| [TASK-11-06-32](Task-11-06-32.md) | General target-doing display names | [x] Completed |
| [TASK-11-06-33](Task-11-06-33.md) | Pet/master and linked-entity relations | [x] Completed |
| [TASK-11-06-34](Task-11-06-34.md) | Custom-camp and remaining kind routing | [x] Completed |
| [TASK-11-06-35](Task-11-06-35.md) | Verified non-player relation tail | [x] Completed |
| [TASK-11-06-36](Task-11-06-36.md) | Conditional peace and relation-tail coverage | [x] Completed |
| [TASK-11-06-37](Task-11-06-37.md) | Stale master generation preservation | [x] Completed |
| [TASK-11-06-38](Task-11-06-38.md) | Kind-4 packet identity wiring | [x] Completed |
| [TASK-11-06-39](Task-11-06-39.md) | Kind-14 packet identity prerequisites | [x] Completed |
| [TASK-11-06-40](Task-11-06-40.md) | Player-only owner-list back-patching | [x] Completed |
| [TASK-11-06-41](Task-11-06-41.md) | Known kind-7/13 medium-sync master refresh | [x] Completed |
| [TASK-11-06-42](Task-11-06-42.md) | Required real-skill fixture enforcement | [x] Completed |
| [TASK-11-06-43](Task-11-06-43.md) | Required settings archive validation | [x] Completed |
| [TASK-11-06-44](Task-11-06-44.md) | Custom-camp lifecycle probe (RE only) | [x] Completed |
| [TASK-11-06-45](Task-11-06-45.md) | Wire S2C 0x88/0x89 into the world | [x] Completed |
| [TASK-11-06-46](Task-11-06-46.md) | Custom-camp spawn default and table reset | [x] Completed |
| [TASK-11-06-47](Task-11-06-47.md) | Fresh-spawn relation gate controls | [x] Completed |
| [TASK-11-06-48](Task-11-06-48.md) | Existing-update delivery controls | [x] Completed |
| [TASK-11-06-49](Task-11-06-49.md) | Player prerequisite for the kind-12 target gate | [x] Completed |
| [TASK-11-06-50](Task-11-06-50.md) | Social relation input wiring plan | [x] Completed |
| [TASK-11-06-51](Task-11-06-51.md) | Team-shortcut inputs (arg3, counterpart, roster) | [x] Completed |
| [TASK-11-06-52](Task-11-06-52.md) | Pre-lookup flags in relation rows 4 and 5 | [x] Completed |
| [TASK-11-06-53](Task-11-06-53.md) | Mode bytes and DWORD inputs in rows 10-12 | [x] Completed |
| [TASK-11-06-54](Task-11-06-54.md) | Detached `0x39` team authority invalidation | [x] Completed |
| [TASK-11-06-55](Task-11-06-55.md) | Subtype-0 highest-empty-slot insertion | [x] Completed |
| [TASK-11-06-56](Task-11-06-56.md) | `0x2000` flag lifecycle and self-removal reset | [x] Completed |
| [TASK-11-06-57](Task-11-06-57.md) | Eliminate custom-camp fallback masking in rows 4–5 tests | [x] Completed |
| [TASK-11-06-58](Task-11-06-58.md) | Wire S2C 0x34/0x65 and unified mode/+0x264 fields | [x] Completed |
| [TASK-11-06-59](Task-11-06-59.md) | Add LocalPkState and wire S2C 0x3A into world | [x] Completed |
| [TASK-11-06-60](Task-11-06-60.md) | Wire Row-9 PK predicates into relation.rs | [x] Completed |
| [TASK-11-06-61](Task-11-06-61.md) | U-8 player sleep-effect transitions and asset lookup | [x] Completed |
| [TASK-11-06-62](Task-11-06-62.md) | Unmask slot-1 and attr_c2 visibility test branches | [x] Completed |
| [TASK-11-06-63](Task-11-06-63.md) | Overhead stall-state and custom-title-mode producers | [x] Completed |
| [TASK-11-06-64](Task-11-06-64.md) | `character_name_color.ini` parser and color resolvers | [x] Completed |
| [TASK-11-06-65](Task-11-06-65.md) | Active-entity iteration, title override, and transform helpers | [x] Completed |
| [TASK-11-06-66](Task-11-06-66.md) | Generational visual cache, identity, and failure isolation | [x] Completed |
| [TASK-11-06-67](Task-11-06-67.md) | ASCII case-insensitive NPC template name lookup | [x] Completed |
| [TASK-11-06-68](Task-11-06-68.md) | Apply resolved NormalNpc `speed_percent` on initial model assembly | [x] Completed |
| [TASK-11-06-69](Task-11-06-69.md) | Enforce clip timing and finite-pose validation on NormalNpc fast path | [x] Completed |
| [TASK-11-06-70](Task-11-06-70.md) | Add visibility suppression seam coverage for `WorldRenderBridge` | [x] Completed |
| [TASK-11-06-71](Task-11-06-71.md) | Make `NpcResRegistry` duplicate-row table lookups first-row-wins | [x] Completed |
| [TASK-11-06-72](Task-11-06-72.md) | NPC template resource corpus classifier and manifest test | [x] Completed |
| [TASK-11-06-73](Task-11-06-73.md) | Framed packet-to-render assembly seam tests | [x] Completed |
| [TASK-11-06-74](Task-11-06-74.md) | Re-anchor `TODO(FEAT-11-06-09)` / `11-06A` in `jx2-world` core | [x] Completed |
| [TASK-11-06-75](Task-11-06-75.md) | Clean remaining `TODO(FEAT-11-06A)` in `sync.rs`, `visual_action.rs`, and `jx2-protocol` | [x] Completed |
| [TASK-11-06-76](Task-11-06-76.md) | Align `0x24` `Corpse` (`0x09`) initial frame budget to `0` | [x] Completed |
| [TASK-11-06-77](Task-11-06-77.md) | Add AC-4 sync seam tests and rename legacy FSM test | [x] Completed |

## Task-11-07 sub-tasks

| Task | Title | Status |
| :--- | :--- | :--- |
| [TASK-11-07-01](Task-11-07-01.md) | `WorldState::step_single_tick` and `+0x3918` guard | [x] Completed |
| [TASK-11-07-02](Task-11-07-02.md) | `WorldSimulation` facade, ingestion, and TODO closure | [x] Completed |
| [TASK-11-07-03](Task-11-07-03.md) | `StepInfo::frame_delta` and `jx2_app::GameSession` seam | [x] Completed |
| [TASK-11-07-04](Task-11-07-04.md) | Reconcile `0x24` timed initial durations after preparation | [x] Completed |

## Task-11-08 sub-tasks

| Task | Title | Status |
| :--- | :--- | :--- |
| [TASK-11-08-01](Task-11-08-01.md) | Wire `S2C 0x23`/`0x24` unread fields (attrs, feature flags, aux, title, 5-param attack) & remove `entity.rs` stale TODO | [x] Completed |
| [TASK-11-08-02](Task-11-08-02.md) | Wire `S2C 0x25` alive/run_mode resync, `S2C 0x26` params, `doing 22/23/24` FSM & stale TODOs | [x] Completed |
| [TASK-11-08-03](Task-11-08-03.md) | Wire `S2C 0x27` `cmd_state` live handlers (`2, 7, 8, 0x0a, 0x10..=0x14`) | [x] Completed |
| [TASK-11-08-04](Task-11-08-04.md) | Wire `S2C 0x58` `NpcPlayerSync` (`S2cNpcPlayerSync`) codec, remote `KPlayer` counterparts & resolve `TODO(FEAT-11-06-51)` | [x] Completed |

## Task-11-09 sub-tasks

| Task | Title | Status |
| :--- | :--- | :--- |
| [TASK-11-09-01](Task-11-09-01.md) | `NpcDoing 13..=28` `KNpc::Paint` looping-mode & render-bridge parity (`Origin: R-10`) | [x] Completed |
| [TASK-11-09-02](Task-11-09-02.md) | `npcs.txt` client-loaded columns (`NpcClientStats`) & `WorldState` template wiring (`Origin: R-10`) | [x] Completed |
| [TASK-11-09-03](Task-11-09-03.md) | 6 client-active NPC config tables (`NpcResRegistry`, `WorldRenderBridge` & `world_overlays`) (`Origin: R-10`) | [x] Completed |

## Task-11-10 sub-tasks

| Task | Title | Status |
| :--- | :--- | :--- |
| [TASK-11-10-01](Task-11-10-01.md) | Add progression protocol helpers (`S2cPlayerAttrSync` Momentum, `S2cPlayerCharmSync`, `C2sCollectionOper`, `C2sNotify`/`Big`) (`Origin: R-11`) | [x] Completed |
| [TASK-11-10-02](Task-11-10-02.md) | Wire progression domain state & S2C sync in `jx2-world` (`Momentum`, `Meridian`, `Fair`, `Collection`, `Charm`) (`Origin: R-11`) | [x] Completed |
| [TASK-11-10-03](Task-11-10-03.md) | Wire `GameSession` progression task sync, Fair/Charm catalogs, projections & emitters (`Origin: R-11`) | [x] Completed |

## Dependency and ownership navigation

[TASK-11-06-36](Task-11-06-36.md) owns conditional peace. Task 29 remediation sequence is 11-06-76 -> 11-06-77. Task 50 owns the social relation input plan. Task 51 remediation sequence is 11-06-54 -> 11-06-55 -> 11-06-56; Task 52 remediation is 11-06-57 (test-only); the shared `relation.rs` / prerequisite sequence for Task 53 is `11-04-03 -> 11-04-04` (`jx2-protocol`) feeding `11-06-58 -> 11-06-59 -> 11-06-60 -> 11-06-53` (`jx2-world`), after `11-06-51 -> 11-06-36 -> 11-06-52`; [TASK-11-06-06](Task-11-06-06.md) (visibility policy; test-only remediation is [11-06-62](Task-11-06-62.md)) feeds [TASK-11-06-61](Task-11-06-61.md) (U-8 sleep-effect transitions) after `11-06-51 -> 11-06-54 -> 11-06-55 -> 11-06-56`. Overhead descriptor sequence is `11-06-63 -> 11-06-64 -> 11-06-07` (`11-06-63` and `11-06-64` both edit `entity.rs` and must run sequentially before `11-06-07`). Visual-bridge scene sequence is `11-06-65 -> 11-06-66 -> 11-06-08 -> {11-06-72, 11-06-73} -> 11-06-74 -> 11-06-75 -> 11-06-09` (`11-06-65` provides active-entity iteration, title override lookup, verified mount anchor, and transform helpers; remediation [11-06-67](Task-11-06-67.md) makes `NpcTemplateTable::find_by_name` ASCII case-insensitive; `11-06-66` creates `render_bridge.rs` cache/identity/advance, with sequential remediation `11-06-71 -> 11-06-68 -> 11-06-69 -> 11-06-70`; `11-06-08` adds `RenderFrame` and non-advancing `collect_scene`; `11-06-72` adds corpus classification and `world_resource_corpus_tests`; `11-06-73` adds framed packet replay `world_visual_assembly_tests`; `11-06-74` and `11-06-75` clear all `TODO(FEAT-11-06-09)` and `TODO(FEAT-11-06A)` anchors across `crates/`; `11-06-09` reconciles `Task-11-07.md`). Task 34's prerequisites 11-04-01 -> 11-06-44 -> 11-06-45 -> 11-06-46 are complete (11-04-02 is independent). Simulation tick and application integration sequence is 11-07-01 -> 11-07-02 -> 11-07-03 (parent plan: Task-11-07.md; `11-07-02` remediation: `11-07-04`). World entity sync parity sequence is `11-08-01 -> 11-08-02 -> 11-08-03 -> 11-08-04 -> 11-09-01 -> 11-09-02 -> 11-09-03`. Progression sync parity sequence is `11-10-01 -> 11-10-02 -> 11-10-03`.

Visual-bridge dependencies and unknown ownership: [Task-11-06 parent plan](Task-11-06.md#4-inherited-unknown-and-todo-ownership). Application integration: [Task-11-07](Task-11-07.md). Follow each task's dependencies and the repository's approval gates before execution.
