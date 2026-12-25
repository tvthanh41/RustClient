# Planned Task Topology — Task Docs Still Needing Review

> **Scope:** every `[ ] Planned` task document under `docs/tasks/FEAT-*/` that has **not** yet passed a task-doc review. Companion file: [`PLANNED_TASK_TOPOLOGY_REVIEWED.md`](PLANNED_TASK_TOPOLOGY_REVIEWED.md) — the already-reviewed Planned tasks and the full dependency topology.
> **Generated:** 2026-12-24 from the live tree + git history on branch `docs/planned-task-topology` (refreshed after `TASK-17-14` split). Method: see §1 of the companion file.

## Queue summary

**6 task docs need review**, in **2 features** (FEAT-15: 4, FEAT-16: 2). Review them with `auto-task-doc-reviewer`, in the dependency order below (upstream Planned docs first, so downstream reviews can cite hardened `Depends on` sections).

```mermaid
flowchart TD
    TASK_15_40["TASK-15-40 (L12)"]
    TASK_16_08["TASK-16-08 (L12)"]
    TASK_16_09["TASK-16-09 (L12)"]
    TASK_15_44["TASK-15-44 (L13)"]
    TASK_15_42["TASK-15-42 (L14)"]
    TASK_15_43["TASK-15-43 (L15)"]
    TASK_16_09 --> TASK_15_44
    TASK_15_42 --> TASK_15_43
```

## Review queue (dependency order)

Levels are from the full Planned subgraph (see companion file §3): L0 = no Planned dependencies. Review in level order; within a level, any order. Run `/auto-task-doc-reviewer` (skill) per task — never batch a parent and its child in one pipeline run.

| # | Level | Task | Depends on | Created by (never review-hardened) |
|---:|---:|---|---|---|
| 1 | L12 | [TASK-15-40](tasks/FEAT-15/Task-15-40.md) — Replace `EquipShop` Synthetic Overlay with Native `\ui\第三版\黑店.ini` Matrix & Implement `KUiOfflineTrade` ( | [TASK-05-15-01](), [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md), [TASK-15-34-01](tasks/FEAT-15/Task-15-34-01.md), [TASK-15-39-03](tasks/FEAT-15/Task-15-39-03.md) | `05c5d6ce docs(RESEARCH): complete R-08B (economy shop/trade/stall/storage/offline-trade parity, TASK-14-15, TASK-15-40, TASK-16-08, TASK-17-11)` |
| 2 | L12 | [TASK-16-08](tasks/FEAT-16/Task-16-08.md) — Wire Merchant Coin Purchases (`validate_buy_with_coin`), Live Repair Price Estimation & `JudgeBtn` (`C2S  | [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md), [TASK-16-07-03](tasks/FEAT-16/Task-16-07-03.md) | `05c5d6ce docs(RESEARCH): complete R-08B (economy shop/trade/stall/storage/offline-trade parity, TASK-14-15, TASK-15-40, TASK-16-08, TASK-17-11)` |
| 3 | L12 | [TASK-16-09](tasks/FEAT-16/Task-16-09.md) — Wire QuestTriggerTables, 14-Type gtask_condition Evaluator, Checked Task-Value Mutation, Extended Say (C2 | [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md), [TASK-16-07-01](tasks/FEAT-16/Task-16-07-01.md), [TASK-16-07-03](tasks/FEAT-16/Task-16-07-03.md) | `fb3cf642 docs(RESEARCH): complete R-13 (quests, triggers, dialogs, bounty/guides/dice & automation parity, TASK-16-09, TASK-18-10, TASK-15-44)` |
| 4 | L13 | [TASK-15-44](tasks/FEAT-15/Task-15-44.md) — Wire F11 KUiTaskCan & SCRIPT_QUEST_* Controls, NPC Talk Portrait Binding, DiceWeave/Bounty/Roll Payloads  | [TASK-05-19-03](tasks/FEAT-05/Task-05-19-03.md), [TASK-05-20-01](), [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md), [TASK-15-37-03](tasks/FEAT-15/Task-15-37-03.md), [TASK-16-07-01](tasks/FEAT-16/Task-16-07-01.md), [TASK-16-09](tasks/FEAT-16/Task-16-09.md) | `fb3cf642 docs(RESEARCH): complete R-13 (quests, triggers, dialogs, bounty/guides/dice & automation parity, TASK-16-09, TASK-18-10, TASK-15-44)` |
| 5 | L14 | [TASK-15-42](tasks/FEAT-15/Task-15-42.md) — Wire Friends/Mail UI, Chat HUD Buttons & PAK-Backed Emote/Motion Pickers | [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md), [TASK-15-35-02](tasks/FEAT-15/Task-15-35-02.md), [TASK-15-35-03](tasks/FEAT-15/Task-15-35-03.md), [TASK-15-41-01](tasks/FEAT-15/Task-15-41-01.md), [TASK-17-12-01](tasks/FEAT-17/Task-17-12-01.md), [TASK-17-12-02](tasks/FEAT-17/Task-17-12-02.md), [TASK-17-12-03](tasks/FEAT-17/Task-17-12-03.md), [TASK-18-09]() | `7bd66af9 docs(RESEARCH): complete R-12A (friends/blacklist, mail 0xa6/0x69, chat controls & emotes parity, TASK-17-12, TASK-15-42)` |
| 6 | L15 | [TASK-15-43](tasks/FEAT-15/Task-15-43.md) — Wire PAK-Backed Guild/Tong Sub-Screens & UiTongTotem, Party Scroll, 11-Action Player Menu, Master-Prentic | [TASK-15-42](tasks/FEAT-15/Task-15-42.md), [TASK-17-13-01](tasks/FEAT-17/Task-17-13-01.md), [TASK-17-13-02](tasks/FEAT-17/Task-17-13-02.md), [TASK-17-14-02](tasks/FEAT-17/Task-17-14-02.md), [TASK-17-14-03](tasks/FEAT-17/Task-17-14-03.md) | `479b7786 docs(RESEARCH): complete R-12B (guild/tong, party, marriage, master-prentice & interactive actions parity, TASK-17-13, TASK-17-14, TASK-15-43)` |

## Per-task notes

- **[TASK-15-40](tasks/FEAT-15/Task-15-40.md)** (L12, FEAT-15): Replace `EquipShop` Synthetic Overlay with Native `\ui\第三版\黑店.ini` Matrix & Implement `KUiOfflineTrade` (`OpenUiSync 0x0f`, `提交物品框_小.ini`)
- **[TASK-16-08](tasks/FEAT-16/Task-16-08.md)** (L12, FEAT-16): Wire Merchant Coin Purchases (`validate_buy_with_coin`), Live Repair Price Estimation & `JudgeBtn` (`C2S 0x2d` IdentifyItem)
- **[TASK-16-09](tasks/FEAT-16/Task-16-09.md)** (L12, FEAT-16): Wire QuestTriggerTables, 14-Type gtask_condition Evaluator, Checked Task-Value Mutation, Extended Say (C2S 0x65) & Activity/Pop/LargeMsg Tables (Origin: R-13)
- **[TASK-15-44](tasks/FEAT-15/Task-15-44.md)** (L13, FEAT-15): Wire F11 KUiTaskCan & SCRIPT_QUEST_* Controls, NPC Talk Portrait Binding, DiceWeave/Bounty/Roll Payloads & Pop/LargeMsg Consumers (Origin: R-13)
- **[TASK-15-42](tasks/FEAT-15/Task-15-42.md)** (L14, FEAT-15): Wire Friends/Mail UI, Chat HUD Buttons & PAK-Backed Emote/Motion Pickers (Origin: R-12A)
- **[TASK-15-43](tasks/FEAT-15/Task-15-43.md)** (L15, FEAT-15): Wire PAK-Backed Guild/Tong Sub-Screens & UiTongTotem, Party Scroll, 11-Action Player Menu, Master-Prentice Refresh & Incoming Interactive Prompt (Origin: R-12B)

## After reviewing each task

- The doc-reviewer pipeline already syncs `FEAT-XX/INDEX.md` + `MASTER_TASK_INDEX.md` counts and downstream `Depends on` lines on split (skill Step 1 local xref sync).
- Move the reviewed task (or its replacement slice IDs) from this file to [`PLANNED_TASK_TOPOLOGY_REVIEWED.md`](PLANNED_TASK_TOPOLOGY_REVIEWED.md) in the same commit, and update the counts in both files.
