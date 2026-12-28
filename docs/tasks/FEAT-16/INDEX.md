# FEAT-16 Task Index — NPC Dialogs, Merchant & Token Shops, Storage Seam, Quests, and Cross-Map Navigation

[Master index](../MASTER_TASK_INDEX.md) · [Feature specification](../../features/FEAT-16-NPC-DIALOG-QUEST.md)

| Total | Completed | In Progress | Planned |
| ---: | ---: | ---: | ---: |
| 27 | 27 | 0 | 0 |

| Task | Title | Complexity / Target Model | Status | Depends on |
| --- | --- | --- | --- | --- |
| [TASK-16-01](Task-16-01.md) | Establish NPC talk, `Say`/`Talk` S2C, `KUiMsgSel`/`KUiGetString`, and F5 `U-4` contracts *(RE)* | `[RE — Neon High]` | [x] Completed | — |
| [TASK-16-01-01](Task-16-01-01.md) | Add NPC talk, `S2C 0x28`/`0x6c`/`0x7c` (`KUiCountDown`), and `C2S 0x4c`/`0x4d` codecs in `jx2-protocol` | `[Complexity: Medium]` (`Hydrogen`) | [x] Completed | [TASK-16-01](Task-16-01.md) |
| [TASK-16-01-02](Task-16-01-02.md) | Wire NPC talk range/auto-approach (`< 1024` MPS) and dialogue/input state in `GameSession` | `[Complexity: High]` (`Neon`) | [x] Completed | [TASK-16-01-01](Task-16-01-01.md) |
| [TASK-16-01-03](Task-16-01-03.md) | Mount `KUiMsgSel`, `KUiInformation2`, and `KUiGetString` panels and world NPC click in `ScreenHost` | `[Complexity: Medium]` (`Hydrogen`) | [x] Completed | [TASK-16-01-02](Task-16-01-02.md) |
| [TASK-16-02](Task-16-02.md) | Resolve merchant `U-3` pricing/coin/repair/tax formulas and `U-4` `KUiEquipShop` scope *(RE)* | `[RE — Neon High]` | [x] Completed | — |
| [TASK-16-02-01](Task-16-02-01.md) | Add `GetSellPrice`/tax/repair estimators and NPC-to-`KUiShop` dialogue handoff | `[Complexity: Medium]` (`Hydrogen`) | [x] Completed | [TASK-16-02](Task-16-02.md), [TASK-16-01-03](Task-16-01-03.md) |
| [TASK-16-02-02](Task-16-02-02.md) | Implement `S2C 0x7a` `DoScript`, `equip_shop*.txt` catalogs, and `KUiEquipShop` (`C2S 0x55/0x03`) | `[Complexity: High]` (`Neon`) | [x] Completed | [TASK-16-02-01](Task-16-02-01.md) |
| [TASK-16-03](Task-16-03.md) | Resolve storage `U-1` `m_nRepositoryCount` sync and `U-2` `box_state` lock masks *(RE)* | `[RE — Neon High]` | [x] Completed | — |
| [TASK-16-03-01](Task-16-03-01.md) | Decode `box_state` lock bitflags and wire NPC-to-`KUiStoreBox` dialogue handoff | `[Complexity: Medium]` (`Hydrogen`) | [x] Completed | [TASK-16-03](Task-16-03.md), [TASK-16-02-01](Task-16-02-01.md) |
| [TASK-16-04](Task-16-04.md) | Resolve quest catalogs (`U-2, U-3, U-6`) and overhead NPC quest marker (`client_trigger.txt`) contracts *(RE)* | `[RE — Neon High]` | [x] Completed | — |
| [TASK-16-04-01](Task-16-04-01.md) | Load quest/GTask TSV catalogs, `client_trigger.txt`, and `IsTaskFinished` in `jx2-quest` | `[Complexity: High]` (`Neon`) | [x] Completed | [TASK-16-04](Task-16-04.md) |
| [TASK-16-04-02](Task-16-04-02.md) | Wire typed `S2C 0x51`/`0x98`, `KUiTaskCancel` (`C2S 0x26/0x33`), `C2S 0x4a`, and F11 action links | `[Complexity: High]` (`Neon`) | [x] Completed | [TASK-16-04-01](Task-16-04-01.md), [TASK-16-01-03](Task-16-01-03.md) |
| [TASK-16-04-03](Task-16-04-03.md) | Project overhead NPC quest markers (`!` SFX `906` / `?` SFX `907`) in `jx2-world`, `GameSession`, and `ScreenHost` | `[Complexity: Medium]` (`Hydrogen`) | [x] Completed | [TASK-16-04-02](Task-16-04-02.md) |
| [TASK-16-05](Task-16-05.md) | Wire F5 skill-learning request (`C2S 0x26/0x07`) and `KUiMsgSel` confirmation (`C2S 0x55/0x01`) | `[Complexity: Medium]` (`Hydrogen`) | [x] Completed | [TASK-16-01-03](Task-16-01-03.md) |
| [TASK-16-06](Task-16-06.md) | Resolve `\settings\PathFinder\WorldPathInfo.txt` / `WorldPathLimits.txt` schemas and `WayOutNPC` / `WayOutScroll` rules (`U-12-2`) *(RE)* | `[RE — Neon High]` | [x] Completed | [TASK-16-01](Task-16-01.md) |
| [TASK-16-06-01](Task-16-06-01.md) | Add `WorldPathGraph` parser, limit filter, and cross-map route planner in `jx2-nav` | `[Complexity: High]` (`Neon`) | [x] Completed | [TASK-16-06](Task-16-06.md) |
| [TASK-16-06-02](Task-16-06-02.md) | Wire cross-map `WayOutNPC` `Say` interceptor (`0x00506d70`) and `WayOutScroll` execution in `GameSession` & `ScreenHost` | `[Complexity: High]` (`Neon`) | [x] Completed | [TASK-16-06-01](Task-16-06-01.md), [TASK-16-04-02](Task-16-04-02.md), [TASK-16-05](Task-16-05.md) |
| [TASK-16-05-01](Task-16-05-01.md) | Align `npc_dialog_screen_tests::test_8` occlusion check with `KUiMsgSel` `WL_TOPMOST` layering | `[Complexity: Medium]` (`Hydrogen`) | [x] Completed | [TASK-16-05](Task-16-05.md) |
| [TASK-16-02-03](Task-16-02-03.md) | Hide legacy Party HUD while `KUiEquipShop` is open | `[Complexity: Medium]` (`Hydrogen`) | [x] Completed | [TASK-16-02-02](Task-16-02-02.md) |
| [TASK-16-02-04](Task-16-02-04.md) | Purge queued `C2S 0x55/0x03` `KUiEquipShop` exchange packets in `clear_shop_packets` | `[Complexity: Medium]` (`Hydrogen`) | [x] Completed | [TASK-16-02-02](Task-16-02-02.md) |
| [TASK-16-07-01](Task-16-07-01.md) | Wire S2C 0x28 Talk callback (`C2S 0x55/0x01`), `str_ids`/`dw_param` & `Say` `str_id` (`Origin: R-03`) | `[Complexity: Medium]` (`Hydrogen`) | [x] Completed | [TASK-05-15-02](../FEAT-05/Task-05-15-02.md) |
| [TASK-16-07-02](Task-16-07-02.md) | Update `ShowChatSideEffect` (`msg_type 5..=8`) and 70-entry Lua `Open`/`URL`/`Add3EElf`/`SyncClear` parser (`Origin: R-03`) | `[Complexity: Medium]` (`Hydrogen`) | [x] Completed | — |
| [TASK-16-07-03](Task-16-07-03.md) | Wire S2C 0x28 `msg_type 5..=8` audio/DoScript dispatch and switch S2C 0x7a to `BattleReportSync` (`Origin: R-03`) | `[Complexity: Medium]` (`Hydrogen`) | [x] Completed | [TASK-05-15-01](../FEAT-05/Task-05-15-01.md), [TASK-05-15-02](../FEAT-05/Task-05-15-02.md), [TASK-16-07-01](Task-16-07-01.md), [TASK-16-07-02](Task-16-07-02.md) |
| [TASK-16-08-01](Task-16-08-01.md) | Wire Merchant Coin Purchases (`validate_buy_with_coin`) & Buy Modal Xu/Coin Toggle (`Origin: R-08B`) | `[Complexity: Medium]` (`Neon`) | [x] Completed | [TASK-16-07-03](Task-16-07-03.md), [TASK-05-20-03](../FEAT-05/Task-05-20-03.md) |
| [TASK-16-08-02](Task-16-08-02.md) | Wire Live Repair Price Estimation, `JudgeBtn` Identify Mode (`C2S 0x2d`) & Shop `BtnHelp` (`Origin: R-08B`) | `[Complexity: Medium]` (`Neon`) | [x] Completed | [TASK-16-08-01](Task-16-08-01.md), [TASK-05-20-03](../FEAT-05/Task-05-20-03.md) |
| [TASK-16-09-01](Task-16-09-01.md) | Add 14-Type gtask_condition Evaluator, Dialog Projections & 4 Quest/Activity Config Tables in `jx2-quest` (`Origin: R-13`) | `[Complexity: Medium]` (`Neon`) | [x] Completed | — |
| [TASK-16-09-02](Task-16-09-02.md) | Wire QuestTriggerTables, Acceptable Quests, Checked Task Values, Config Tables & Extended Say (`C2S 0x65`) in `GameSession` (`Origin: R-13`) | `[Complexity: Medium]` (`Neon`) | [x] Completed | [TASK-16-09-01](Task-16-09-01.md), [TASK-05-20-03](../FEAT-05/Task-05-20-03.md), [TASK-16-07-01](Task-16-07-01.md), [TASK-16-07-03](Task-16-07-03.md) |
