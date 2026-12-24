# Planned Task Topology — Task Docs Still Needing Review

> **Scope:** every `[ ] Planned` task document under `docs/tasks/FEAT-*/` that has **not** yet passed a task-doc review. Companion file: [`PLANNED_TASK_TOPOLOGY_REVIEWED.md`](PLANNED_TASK_TOPOLOGY_REVIEWED.md) — the 134 already-reviewed Planned tasks and the full dependency topology.
> **Generated:** 2026-12-24 from the live tree + git history on branch `docs/planned-task-topology`. Method: see §1 of the companion file (review = a `clarify and harden TASK-…` commit naming the task, or creation by a `split TASK-… into atomic sub-tasks…` commit; none of the tasks below has either).

## Queue summary

**16 task docs need review**, in **4 features** (FEAT-15: 9, FEAT-16: 2, FEAT-17: 2, FEAT-22: 3). All 16 were created by research/planning commits (`docs(RESEARCH): complete R-…`) or, for the FEAT-22 three, a planning/`feat` commit — i.e. they were authored as part of research delivery and never went through the `auto-task-doc-reviewer` hardening pipeline. Review them with that skill, in the dependency order below (upstream Planned docs first, so downstream reviews can cite hardened `Depends on` sections).

```mermaid
flowchart TD
    A["TASK-15-45 (L0)"] --> B["TASK-15-41 (L9)"]
    A2["TASK-17-11 (L8)"] --> C["TASK-15-42 (L14)"]
    B --> C
    C --> D["TASK-15-43 (L15)"]
    E["TASK-17-13 / TASK-17-14 (L12)"] --> D
    E --> C2["TASK-15-42 deps include TASK-17-12-01..03 (reviewed)"]
    F["TASK-15-44 (L13) ← TASK-16-09 (L12)"]
    G["TASK-16-08 (L12)"]
    H["TASK-15-40 (L12) · TASK-15-46 (L10) · TASK-15-48 (L0)"]
    I["FEAT-22: TASK-22-50A · TASK-22-53 · TASK-22-54B (verify status first)"]
```

## Review queue (dependency order)

Levels are from the full Planned subgraph (see companion file §3): L0 = no Planned dependencies. Review in level order; within a level, any order. Run `/auto-task-doc-reviewer` (skill) per task — never batch a parent and its child in one pipeline run.

| # | Level | Task | Depends on | Created by (never review-hardened) |
|---:|---:|---|---|---|
| 1 | L0 | [TASK-15-45](tasks/FEAT-15/Task-15-45.md) — Wire WorldSearchCatalog & WorldMapSearchState, Regional map_links/map_traffic Overlays, Minimap Controls & PAK | TASK-12-07-01 | `3586bfb7` docs(RESEARCH): complete R-14 (map search, regional links, minimap controls, KUiInputPos, dynamic obstacles & ExtractedMap graph, TASK-12-07, TASK-15-45) |
| 2 | L0 | [TASK-15-48](tasks/FEAT-15/Task-15-48.md) — Wire DNS Endpoints (`connectings.ini`), `KUiLogo`/`KUiLoading` Screens, Bishop 2FA (`KUiInputDynamicPassword`) | TASK-04-07-01, TASK-04-07-02 | `1524f6d1` docs(RESEARCH): complete R-18A startup, 2FA/AntiPlug, cipher & network resilience research |
| 3 | L0 | [TASK-22-50A](tasks/FEAT-22/Task-22-50A.md) — Add F3 Tab 1 protocol codecs (`S2C 0x5e`/`0x87`/`0xa4`/`0x32`/`0x33`, `C2S 0x46` framing fix, `0x26/0x0d`), `t | TASK-22-49B | `879290b6` feat(FEAT-22): add F3 Tab 1 protocol codecs, title.txt loader, and U-3 Reborn sync (TASK-22-50A) |
| 4 | L0 | [TASK-22-53](tasks/FEAT-22/Task-22-53.md) — Stop emitting `SmoothDrift` without mutating spatial in `S2C 0x25` to fix stationary camera shake | TASK-22-51C | `7d3ff69b` docs(FEAT-22): add evidence and planned tasks for animation loop, camera shake, skill VFX, and cooldown sweep (TASK-22-52A..55C) |
| 5 | L0 | [TASK-22-54B](tasks/FEAT-22/Task-22-54B.md) — Fix `Effect3eFile` `+0x44` `.SPR` parsing across all 6 emitter types, resolve `\image\effect\sfx\` & comma-del | TASK-22-54A | `7d3ff69b` docs(FEAT-22): add evidence and planned tasks for animation loop, camera shake, skill VFX, and cooldown sweep (TASK-22-52A..55C) |
| 6 | L8 | [TASK-17-11](tasks/FEAT-17/Task-17-11.md) — Wire Trade Yinpiao Extra Currency, Carry Fields, `BtnHelp` & Stall Message Controls (`BtnViewMessage`/`BtnLeft | [TASK-14-11-02](tasks/FEAT-14/Task-14-11-02.md), [TASK-15-34-03](tasks/FEAT-15/Task-15-34-03.md) | `05c5d6ce` docs(RESEARCH): complete R-08B (economy shop/trade/stall/storage/offline-trade parity, TASK-14-15, TASK-15-40, TASK-16-08, TASK-17-11) |
| 7 | L9 | [TASK-15-41](tasks/FEAT-15/Task-15-41.md) — Implement Legacy Progression Screens (`KUiMomentum`, `KUiFair*`, `KUiCharm*`, `KUiPetBook`/`Compose`) & Fix Pr | [TASK-11-10-03](tasks/FEAT-11/Task-11-10-03.md), [TASK-14-16-04](tasks/FEAT-14/Task-14-16-04.md), [TASK-15-36-03](tasks/FEAT-15/Task-15-36-03.md), [TASK-15-36-04](tasks/FEAT-15/Task-15-36-04.md), [TASK-15-36-05](tasks/FEAT-15/Task-15-36-05.md) | `ed8657b4` docs(RESEARCH): complete R-11 (character progression systems & U-GAP-5 progression parity, TASK-11-10, TASK-14-16, TASK-15-41) |
| 8 | L10 | [TASK-15-46](tasks/FEAT-15/Task-15-46.md) — Upgrade RolePreviewRenderer (Full Gear/Cosmetics/Live F3 Equip/Shared Renderer) and Wire KUiIbPreview, F3 Tab  | [TASK-07-11-02](tasks/FEAT-07/Task-07-11-02.md), [TASK-07-11-03](tasks/FEAT-07/Task-07-11-03.md), [TASK-07-11-04](tasks/FEAT-07/Task-07-11-04.md), [TASK-10-19-01](tasks/FEAT-10/Task-10-19-01.md), [TASK-10-19-02](tasks/FEAT-10/Task-10-19-02.md), [TASK-15-26-02](tasks/FEAT-15/Task-15-26-02.md), [TASK-15-41](tasks/FEAT-15/Task-15-41.md) | `03c38b98` docs(RESEARCH): complete R-15B (cosmetics, DDS spr, 3D UI preview widgets & final U-GAP-6 closure, TASK-07-11, TASK-10-19, TASK-15-46) |
| 9 | L12 | [TASK-15-40](tasks/FEAT-15/Task-15-40.md) — Replace `EquipShop` Synthetic Overlay with Native `\ui\第三版\黑店.ini` Matrix & Implement `KUiOfflineTrade` (`Open | TASK-05-15-01, [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md), [TASK-15-34-01](tasks/FEAT-15/Task-15-34-01.md), [TASK-15-39-03](tasks/FEAT-15/Task-15-39-03.md) | `05c5d6ce` docs(RESEARCH): complete R-08B (economy shop/trade/stall/storage/offline-trade parity, TASK-14-15, TASK-15-40, TASK-16-08, TASK-17-11) |
| 10 | L12 | [TASK-16-08](tasks/FEAT-16/Task-16-08.md) — Wire Merchant Coin Purchases (`validate_buy_with_coin`), Live Repair Price Estimation & `JudgeBtn` (`C2S 0x2d` | [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md), [TASK-16-07-03](tasks/FEAT-16/Task-16-07-03.md) | `05c5d6ce` docs(RESEARCH): complete R-08B (economy shop/trade/stall/storage/offline-trade parity, TASK-14-15, TASK-15-40, TASK-16-08, TASK-17-11) |
| 11 | L12 | [TASK-16-09](tasks/FEAT-16/Task-16-09.md) — Wire QuestTriggerTables, 14-Type gtask_condition Evaluator, Checked Task-Value Mutation, Extended Say (C2S 0x6 | [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md), [TASK-16-07-01](tasks/FEAT-16/Task-16-07-01.md), [TASK-16-07-03](tasks/FEAT-16/Task-16-07-03.md) | `fb3cf642` docs(RESEARCH): complete R-13 (quests, triggers, dialogs, bounty/guides/dice & automation parity, TASK-16-09, TASK-18-10, TASK-15-44) |
| 12 | L12 | [TASK-17-13](tasks/FEAT-17/Task-17-13.md) — Wire Guild Totem Catalog, S2C 0x78 Refresh, list_kind 10/11, Guild Write Codecs & ROOM_GUILD_BOX = 19 (Origin: | [TASK-05-17-04](tasks/FEAT-05/Task-05-17-04.md), [TASK-05-20-02](tasks/FEAT-05/Task-05-20-02.md), [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md) | `479b7786` docs(RESEARCH): complete R-12B (guild/tong, party, marriage, master-prentice & interactive actions parity, TASK-17-13, TASK-17-14, TASK-15-43) |
| 13 | L12 | [TASK-17-14](tasks/FEAT-17/Task-17-14.md) — Wire Party Sync/Overrides, Master-Prentice S2C 0x7f Control & C2S 0x57, Interactive Player Actions S2C 0x52..0 | [TASK-05-19-03](tasks/FEAT-05/Task-05-19-03.md), TASK-05-20-01, [TASK-05-20-02](tasks/FEAT-05/Task-05-20-02.md), [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md), [TASK-17-12-01](tasks/FEAT-17/Task-17-12-01.md) | `479b7786` docs(RESEARCH): complete R-12B (guild/tong, party, marriage, master-prentice & interactive actions parity, TASK-17-13, TASK-17-14, TASK-15-43) |
| 14 | L13 | [TASK-15-44](tasks/FEAT-15/Task-15-44.md) — Wire F11 KUiTaskCan & SCRIPT_QUEST_* Controls, NPC Talk Portrait Binding, DiceWeave/Bounty/Roll Payloads & Pop | [TASK-05-19-03](tasks/FEAT-05/Task-05-19-03.md), TASK-05-20-01, [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md), [TASK-15-37-03](tasks/FEAT-15/Task-15-37-03.md), [TASK-16-07-01](tasks/FEAT-16/Task-16-07-01.md), [TASK-16-09](tasks/FEAT-16/Task-16-09.md) | `fb3cf642` docs(RESEARCH): complete R-13 (quests, triggers, dialogs, bounty/guides/dice & automation parity, TASK-16-09, TASK-18-10, TASK-15-44) |
| 15 | L14 | [TASK-15-42](tasks/FEAT-15/Task-15-42.md) — Wire Friends/Mail UI, Chat HUD Buttons & PAK-Backed Emote/Motion Pickers (Origin: R-12A) | [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md), [TASK-15-35-02](tasks/FEAT-15/Task-15-35-02.md), [TASK-15-35-03](tasks/FEAT-15/Task-15-35-03.md), [TASK-15-41](tasks/FEAT-15/Task-15-41.md), [TASK-17-12-01](tasks/FEAT-17/Task-17-12-01.md), [TASK-17-12-02](tasks/FEAT-17/Task-17-12-02.md), [TASK-17-12-03](tasks/FEAT-17/Task-17-12-03.md), TASK-18-09 | `7bd66af9` docs(RESEARCH): complete R-12A (friends/blacklist, mail 0xa6/0x69, chat controls & emotes parity, TASK-17-12, TASK-15-42) |
| 16 | L15 | [TASK-15-43](tasks/FEAT-15/Task-15-43.md) — Wire PAK-Backed Guild/Tong Sub-Screens & UiTongTotem, Party Scroll, 11-Action Player Menu, Master-Prentice Ref | [TASK-15-42](tasks/FEAT-15/Task-15-42.md), [TASK-17-13](tasks/FEAT-17/Task-17-13.md), [TASK-17-14](tasks/FEAT-17/Task-17-14.md) | `479b7786` docs(RESEARCH): complete R-12B (guild/tong, party, marriage, master-prentice & interactive actions parity, TASK-17-13, TASK-17-14, TASK-15-43) |

## Per-task notes

- **[TASK-15-45](tasks/FEAT-15/Task-15-45.md)** (L0, FEAT-15): Wire WorldSearchCatalog & WorldMapSearchState, Regional map_links/map_traffic Overlays, Minimap Controls & PAK.
- **[TASK-15-48](tasks/FEAT-15/Task-15-48.md)** (L0, FEAT-15): Wire DNS Endpoints (`connectings.ini`), `KUiLogo`/`KUiLoading` Screens, Bishop 2FA (`KUiInputDynamicPassword`).
- **[TASK-22-50A](tasks/FEAT-22/Task-22-50A.md)** (L0, FEAT-22): Add F3 Tab 1 protocol codecs (`S2C 0x5e`/`0x87`/`0xa4`/`0x32`/`0x33`, `C2S 0x46` framing fix, `0x26/0x0d`), `t. **Verify first:** this file was created by a `feat(FEAT-22)` implementation commit (`879290b6`), yet its header still says `[ ] Planned` and `docs/tasks/MASTER_TASK_INDEX.md` counts FEAT-22 as 0 Planned. Check whether the work already landed (then mark Completed) before spending a review cycle.
- **[TASK-22-53](tasks/FEAT-22/Task-22-53.md)** (L0, FEAT-22): Stop emitting `SmoothDrift` without mutating spatial in `S2C 0x25` to fix stationary camera shake. FEAT-22 master-index counts are stale for this task (see companion §2); the header `[ ] Planned` was taken as truth.
- **[TASK-22-54B](tasks/FEAT-22/Task-22-54B.md)** (L0, FEAT-22): Fix `Effect3eFile` `+0x44` `.SPR` parsing across all 6 emitter types, resolve `\image\effect\sfx\` & comma-del. FEAT-22 master-index counts are stale for this task (see companion §2); the header `[ ] Planned` was taken as truth.
- **[TASK-17-11](tasks/FEAT-17/Task-17-11.md)** (L8, FEAT-17): Wire Trade Yinpiao Extra Currency, Carry Fields, `BtnHelp` & Stall Message Controls (`BtnViewMessage`/`BtnLeft.
- **[TASK-15-41](tasks/FEAT-15/Task-15-41.md)** (L9, FEAT-15): Implement Legacy Progression Screens (`KUiMomentum`, `KUiFair*`, `KUiCharm*`, `KUiPetBook`/`Compose`) & Fix Pr.
- **[TASK-15-46](tasks/FEAT-15/Task-15-46.md)** (L10, FEAT-15): Upgrade RolePreviewRenderer (Full Gear/Cosmetics/Live F3 Equip/Shared Renderer) and Wire KUiIbPreview, F3 Tab .
- **[TASK-15-40](tasks/FEAT-15/Task-15-40.md)** (L12, FEAT-15): Replace `EquipShop` Synthetic Overlay with Native `\ui\第三版\黑店.ini` Matrix & Implement `KUiOfflineTrade` (`Open.
- **[TASK-16-08](tasks/FEAT-16/Task-16-08.md)** (L12, FEAT-16): Wire Merchant Coin Purchases (`validate_buy_with_coin`), Live Repair Price Estimation & `JudgeBtn` (`C2S 0x2d`.
- **[TASK-16-09](tasks/FEAT-16/Task-16-09.md)** (L12, FEAT-16): Wire QuestTriggerTables, 14-Type gtask_condition Evaluator, Checked Task-Value Mutation, Extended Say (C2S 0x6.
- **[TASK-17-13](tasks/FEAT-17/Task-17-13.md)** (L12, FEAT-17): Wire Guild Totem Catalog, S2C 0x78 Refresh, list_kind 10/11, Guild Write Codecs & ROOM_GUILD_BOX = 19 (Origin:.
- **[TASK-17-14](tasks/FEAT-17/Task-17-14.md)** (L12, FEAT-17): Wire Party Sync/Overrides, Master-Prentice S2C 0x7f Control & C2S 0x57, Interactive Player Actions S2C 0x52..0.
- **[TASK-15-44](tasks/FEAT-15/Task-15-44.md)** (L13, FEAT-15): Wire F11 KUiTaskCan & SCRIPT_QUEST_* Controls, NPC Talk Portrait Binding, DiceWeave/Bounty/Roll Payloads & Pop.
- **[TASK-15-42](tasks/FEAT-15/Task-15-42.md)** (L14, FEAT-15): Wire Friends/Mail UI, Chat HUD Buttons & PAK-Backed Emote/Motion Pickers (Origin: R-12A). Depends on needs-review `TASK-15-41` (review it first); its `TASK-17-12-01..03` upstreams are already reviewed.
- **[TASK-15-43](tasks/FEAT-15/Task-15-43.md)** (L15, FEAT-15): Wire PAK-Backed Guild/Tong Sub-Screens & UiTongTotem, Party Scroll, 11-Action Player Menu, Master-Prentice Ref. Deepest task in the whole Planned graph (L15) — review it **last**; its upstreams `TASK-15-42`, `TASK-17-13`, `TASK-17-14` are all in this queue.

## After reviewing each task

- The doc-reviewer pipeline already syncs `FEAT-XX/INDEX.md` + `MASTER_TASK_INDEX.md` counts and downstream `Depends on` lines on split (skill Step 1 local xref sync).
- Move the row from this file to [`PLANNED_TASK_TOPOLOGY_REVIEWED.md`](PLANNED_TASK_TOPOLOGY_REVIEWED.md) in the same commit, and update the counts in both files.
- FEAT-22 housekeeping: whichever way `TASK-22-50A` resolves, fix the FEAT-22 row in `MASTER_TASK_INDEX.md` (currently 202 total / 202 completed / 0 planned) to match the three `[ ] Planned` headers.
