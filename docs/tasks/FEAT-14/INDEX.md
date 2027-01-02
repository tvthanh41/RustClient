# FEAT-14 Task Index — Items, Inventory, and Equipment

| Total | Completed | In Progress | Planned |
| ---: | ---: | ---: | ---: |
| 34 | 32 | 0 | 2 |

| Task | Title | Complexity | Status | Depends on |
| --- | --- | :---: | --- | --- |
| [TASK-14-01-01](Task-14-01-01.md) | Scaffold jx2-item and load core item catalog tables | Medium | [x] Completed | — |
| [TASK-14-01-02](Task-14-01-02.md) | Extend ItemCatalog to all 29 T1 item tables and exclude surface.txt | Medium | [x] Completed | 14-01-01 |
| [TASK-14-02-01](Task-14-02-01.md) | Fix S2cItemSync, 0x38 QuickBar, and 0x32 item subtypes | Medium | [x] Completed | — |
| [TASK-14-02-02](Task-14-02-02.md) | Add 0x33/0x0b move sync, C2S 0x40 split, and fix 0x3b/0x44 item sync codecs | Medium | [x] Completed | 14-02-01 |
| [TASK-14-03](Task-14-03.md) | Store confirmed item instances and atomic bag placement | Medium | [x] Completed | 14-01-01, 14-02-01 |
| [TASK-14-04](Task-14-04.md) | Model equipment slots and equip-request eligibility | Medium | [x] Completed | 14-03 |
| [TASK-14-05-01](Task-14-05-01.md) | Load ItemAttributeTables and define attribute result types | Medium | [x] Completed | 14-04 |
| [TASK-14-05-02](Task-14-05-02.md) | Implement resolve_item_attributes from verified U-1 formulas | High | [x] Completed | 14-05-01 |
| [TASK-14-06-01](Task-14-06-01.md) | Extract apply_decoded_server_packet and add GameSession::configure_items | Medium | [x] Completed | 14-02-02, 14-04 |
| [TASK-14-06-02](Task-14-06-02.md) | Wire item/QuickBar sync and move/split intents in GameSession | High | [x] Completed | 14-06-01 |
| [TASK-14-07-01](Task-14-07-01.md) | Add draw_list_with_overlays, item_screen_layouts, and F4/F3 hit geometry | Medium | [x] Completed | 14-06-01 |
| [TASK-14-07-02](Task-14-07-02.md) | Implement ItemScreenController::handle_input | High | [x] Completed | 14-06-02, 14-07-01 |
| [TASK-14-07-03](Task-14-07-03.md) | Implement ItemScreenController::draw_list and tooltip rendering | High | [x] Completed | 14-05-02, 14-07-02 |
| [TASK-14-08-01](Task-14-08-01.md) | Mirror S2C 0x34 damage tags and expose local_character_damage | Medium | [x] Completed | 14-06-02 |
| [TASK-14-08-02](Task-14-08-02.md) | Render F3 CharacterStats outer/inner damage and verify lifecycle | Medium | [x] Completed | 14-07-03, 14-08-01 |
| [TASK-14-09-01](Task-14-09-01.md) | Sync IBShop Account Gold Coin & CollectionCoin (`S2C 0x34` `0x59..=0x5c`) in `jx2-world` | Medium | [x] Completed | — |
| [TASK-14-09-02](Task-14-09-02.md) | Parse IBShop `TimeLimit`, `DayLimit`, & multipliers and add purchase-gate helpers in `jx2-item` | Medium | [x] Completed | — |
| [TASK-14-09-03](Task-14-09-03.md) | Sync dynamic IBShop catalog (`S2C 0x74`/`0x71`/`0x32/0x24`), currencies, & per-unit checkout in `jx2-app` | Medium | [x] Completed | [TASK-05-14-03](../FEAT-05/Task-05-14-03.md), [TASK-14-09-01](Task-14-09-01.md), [TASK-14-09-02](Task-14-09-02.md) |
| [TASK-14-10](Task-14-10.md) | Wire vip_card.txt (KVipCardConfig) active-card evaluation (KPlayerTask 0xca4/0xca5/0xd28) and ActCheckCondition consumer | Medium | [x] Completed | [TASK-14-09-03](Task-14-09-03.md) |
| [TASK-14-11-01](Task-14-11-01.md) | Enable F3/F4 `BtnHelp` and Wire F4 `TxtWeight` Max Carry Cap (`attr[0x17]`) (`Origin: R-04`) | Medium | [x] Completed | [TASK-15-33-01](../FEAT-15/Task-15-33-01.md), [TASK-21-19-01](../FEAT-21/Task-21-19-01.md) |
| [TASK-14-11-02](Task-14-11-02.md) | Wire F4 Ext-Bag (`0x0fd2045a`) Paging (`BtnPrevPage`, `BtnNextPage`, `TxtPageIndex`) (`Origin: R-04`) | Medium | [x] Completed | [TASK-14-11-01](Task-14-11-01.md) |
| [TASK-14-12-01](Task-14-12-01.md) | Unify `EnhanceCatalog`/`ItemAttributeTables` VFS Loaders & Add `EquipRecycleTable::from_vfs_optional` in `jx2-item` (`Origin: R-07`) | Medium | [x] Completed | — |
| [TASK-14-12-02](Task-14-12-02.md) | Wire `EquipRecycleTable`/`EnhanceCatalog` into `GameSession` & Tooltip Metadata (`can_split`, `expire_time`, `bagua_suit_id`) (`Origin: R-07`) | Medium | [x] Completed | [TASK-14-11-02](Task-14-11-02.md), [TASK-14-12-01](Task-14-12-01.md) |
| [TASK-14-13-01](Task-14-13-01.md) | Load `EquipFeedCatalog` (8 `equip_feed/*.txt` Tables) in `jx2-item` (`Origin: R-07`) | Medium | [x] Completed | [TASK-14-12-01](Task-14-12-01.md) |
| [TASK-14-13-02](Task-14-13-02.md) | Load `ItemRuleTables` (12 `\settings\item\*` Display/Rule Tables) in `jx2-item` (`Origin: R-07`) | Medium | [x] Completed | [TASK-14-13-01](Task-14-13-01.md) |
| [TASK-14-14](Task-14-14.md) | Wire All 10 Unwired `CraftCatalog` Tables & Crafting/Gather/Bagua Domain Logic in `jx2-item` (`Origin: R-08A`) | Medium | [x] Completed | [TASK-14-13-02](Task-14-13-02.md) |
| [TASK-14-15-01](Task-14-15-01.md) | Wire Storage & F4/Ext-Bag Stack Split (`KUiTradeConfirmSeparate`), Storage `BtnHelp` & `BtnSortOut` Gate (`Origin: R-08B`) | High | [x] Completed | [TASK-14-11-02](Task-14-11-02.md), [TASK-14-12-02](Task-14-12-02.md) |
| [TASK-14-15-02](Task-14-15-02.md) | Wire F3/F4 Lock Controls & `KUiItemLockOp` Extended Modal (`C2S 0x54` Ops `0x02/0x03/0x04/0x0b`) (`Origin: R-08B`) | High | [x] Completed | [TASK-14-15-01](Task-14-15-01.md) |
| [TASK-14-16-01](Task-14-16-01.md) | Load Pet (7 tables) & Gu (2 tables) config catalogs in `jx2-item` (`Origin: R-11`) | Medium | [x] Completed | — |
| [TASK-14-16-02](Task-14-16-02.md) | Load LeftPearl 6-table rule catalog (AES/TSV) in `jx2-item` (`Origin: R-11`) | Medium | [x] Completed | [TASK-14-16-01](Task-14-16-01.md) |
| [TASK-14-16-03](Task-14-16-03.md) | Load Progression/Rank (7 tables) & aggregate `ProgressionCatalog` in `jx2-item` (`Origin: R-11`) | Medium | [x] Completed | [TASK-14-16-02](Task-14-16-02.md) |
| [TASK-14-16-04](Task-14-16-04.md) | Wire `ProgressionCatalog` into `jx2-world` `WorldState` (`Origin: R-11`) | Medium | [x] Completed | [TASK-14-16-03](Task-14-16-03.md) |
| [TASK-14-17](Task-14-17.md) | Wire `KUiStoreBox` `BtnSortOut` Confirmation Modal & Authoritative `ROOM_STORAGE` Sort Runner (`C2S 0x25`) (`Origin: R-19B`) | Medium | [ ] Planned | — |
| [TASK-14-18](Task-14-18.md) | Wire `KUiLockItem` `BtnViewLockItem` Highlight Toggle & F4 Per-Item Lock/Unlock Cursor Mode (`C2S 0x26/0x28, 0x29, 0x2a`) (`Origin: R-19B`) | High | [ ] Planned | [TASK-05-22](../FEAT-05/Task-05-22.md), [TASK-14-17](Task-14-17.md) |
