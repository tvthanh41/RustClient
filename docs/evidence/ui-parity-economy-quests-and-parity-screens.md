# Evidence: UI Element Parity — Economy, Quests, Dialogs, Parity Screens & Missing Legacy `KUi*` Census

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` (`EopiVip.ini` mount order); workspace `HEAD 0a38f025`
- **Date:** 2026-12-31
- **Confidence:** observed (PE RTTI census of all `249` `KUi*` classes in `z_unpacked.exe`, direct PAK extraction of all `14` mounted PAKs, `economy_legacy_skin_tests` passing, Rust source audit across `crates/jx2-screens/src/**`)
- **Reproduce:**
  - `cargo test -p jx2-screens --test economy_legacy_skin_tests -- --nocapture` (`1 passed, 0 failed`)
  - Python PAK + RTTI audit against `z_unpacked.exe` (`249` `KUi*` classes = `217` covered in Rust + `9` internal non-screen sub-widgets + `24` truly `MISSING` player-facing screens; `255` Rust hash constants checked against `14` PAKs)
- **Used by:** `TASK-15-50-02`, `TASK-15-50-04`, `TASK-15-50-07`, `TASK-05-23`, `TASK-12-08`, `TASK-15-53`, `TASK-15-54`, `TASK-05-24`, `TASK-18-13`, `TASK-15-55`, `TASK-15-56`, `TASK-15-57`, `TASK-15-58`

## 1. Economy, Quests, Dialogs & Parity Screens Inventory (`35` rows: `26 MATCH`, `9 MISMATCH`)

| ElementID | Screen | Rust source | Legacy source | Status |
| :--- | :--- | :--- | :--- | :--- |
| `UI-ECO-01` | Storage Box (`KUiStoreBox`) | `crates/jx2-screens/src/host/storage.rs:277` | `\ui\第三版\储物箱.ini` (`0xd869935d`, `ui.pak`) | `MISMATCH` |
| `UI-ECO-02` | Merchant Shop (`KUiShop`) | `crates/jx2-screens/src/host/shop.rs` | `\ui\第三版\买卖交易.ini` (`0x44f46738`, `ui.pak`) | `MATCH` |
| `UI-ECO-03` | Equip Shop (`KUiEquipShop`) | `crates/jx2-screens/src/equip_shop_panel.rs` | `\ui\第三版\黑店.ini` (`0x6d508f6f`, `ui.pak`) | `MATCH` |
| `UI-ECO-04` | Offline Trade (`KUiOfflineTrade`) | `crates/jx2-screens/src/host/stall.rs` | `\ui\第三版\提交物品框_小.ini` (`0xdd767221`, `ui.pak`) | `MATCH` |
| `UI-ECO-05` | Player-to-Player Trade (`KUiTrade`) | `crates/jx2-screens/src/host/trade.rs:31-38, 1144` | `\ui\第三版\玩家间交易.ini` (`0x69104ac6`, `ui.pak`) | `MISMATCH` |
| `UI-ECO-06` | Player Stall Manage (`KUiStallManage`) | `crates/jx2-screens/src/host/stall.rs` | `\ui\第三版\摆摊管理.ini` (`0x0c0b817c`, `ui.pak`) | `MATCH` |
| `UI-ECO-07` | Player Stall Browse (`KUiStall`) | `crates/jx2-screens/src/host/stall.rs` | `\ui\第三版\摆摊.ini` (`0x05a5d468`, `ui.pak`) | `MATCH` |
| `UI-ECO-08` | IBShop Frame & Currency Display (`KUiIbFrame`) | `crates/jx2-screens/src/host/ib_shop.rs:1984-1985` | `\ui\第三版\ib\ib框架.ini` (`0x7049267f`, `ui.pak`) | `MISMATCH` |
| `UI-ECO-09` | IBShop Auxiliary Modals (`KUiIbShop` / `KUiInformation2` / Roll) | `crates/jx2-screens/src/host/ib_shop.rs:635` | `\ui\第三版\提示2.ini` (`0x9e4a9744`), `\ui\第三版\滚动选择界面.ini` | `MISMATCH` |
| `UI-ECO-10` | IBShop 3D Try-On Preview (`KUiIbPreview`) | `crates/jx2-screens/src/host/ib_shop.rs`, `role_preview.rs` | `\ui\第三版\ib\ib预览.ini` (`0xe497f5d8`, `ui.pak`) | `MATCH` |
| `UI-QST-01` | F11 Quest Log (`KUiTaskNote` & `KUiTaskCan`) | `crates/jx2-screens/src/host/quest_log.rs` | `\ui\第三版\任务记事本.ini` (`0x617a4d01`, `ui.pak`) | `MATCH` |
| `UI-QST-02` | NPC Dialog Selection (`KUiMsgSel`) | `crates/jx2-screens/src/npc_dialog_panel.rs` | `\ui\第三版\对话选择.ini` (`0xd7a95ff2`, `ui.pak`) | `MATCH` |
| `UI-QST-03` | NPC Talk Prompts (`KUiInformation` / `KUiInformation2`) | `crates/jx2-screens/src/npc_dialog_panel.rs` | `\ui\第三版\提示.ini` (`0x6c932e86`), `\ui\第三版\提示2.ini` (`0x9e4a9744`) | `MATCH` |
| `UI-QST-04` | String/Number Input & Countdown (`KUiGetString`/`KUiCountDown`) | `crates/jx2-screens/src/npc_dialog_panel.rs` | `\ui\第三版\输入字符串.ini`, `\ui\第三版\倒计时.ini` | `MATCH` |
| `UI-QST-05` | Large Message & Pop Frame (`KUiLargeMsg` / `KUiPopFrame`) | `crates/jx2-screens/src/host/world_huds.rs` | `0x75dd6f86`, `0x3c63d8e0` (`ui.pak`) | `MATCH` |
| `UI-PAR-01` | Battlefield Info (`KUiBattleFieldInfo` & WeaponEffectActive) | `crates/jx2-screens/src/host/battlefield.rs:125, 663` | `z_unpacked.exe` `KUiBattleFieldInfo`, `0x00644280` | `MISMATCH` |
| `UI-PAR-02` | Arena NvN (`KUiArena` — 4 PAK-absent hashes) | `crates/jx2-screens/src/host/arena.rs:30-33, 57` | `0x0ac7fe49`, `0x90c79dbc`, `0x49f4c93f`, `0x886639f0` (absent in 2021 PAKs) | `MISMATCH` |
| `UI-PAR-03` | Bounty / Killer / DiceWeave (`KUiKiller` / `KUiDiceWeaveBingo`) | `crates/jx2-screens/src/host/bounty.rs:25-27, 32, 38` | `0x347ad87a`, `0x83b1ce10`, `0x3b321436`, `0xc8874358` (absent in 2021 PAKs) | `MISMATCH` |
| `UI-PAR-04` | Crafting / Gathering (`KUiComposeItem` / `KUiNewGather`) | `crates/jx2-screens/src/host/crafting.rs:1006` | `0x082c4d08`, `0xd034c259` (`ui.pak`), `OperationRequest(0x80)` | `MISMATCH` |
| `UI-PAR-05` | World UI Script Locus Filter (`world_ui_scripts.rs`) | `crates/jx2-screens/src/host/world_ui_scripts.rs:810` | `z_unpacked.exe` locus filter dispatch | `MISMATCH` |
| `UI-PAR-06` | Enhance / Bagua / LingShi / EquipFeed (`KUiEnhance*`) | `crates/jx2-screens/src/host/enhance.rs` | `ui.pak` enhance/bagua/equipfeed INIs | `MATCH` |
| `UI-PAR-07` | Meridian (`KUiMeridian`) | `crates/jx2-screens/src/host/meridian.rs` | `ui.pak` meridian INIs | `MATCH` |
| `UI-PAR-08` | LeftPearl Bag & Filter (`KUiLeftPearlBag` / `Filter`) | `crates/jx2-screens/src/host/left_pearl.rs` | `ui.pak` left-pearl INIs | `MATCH` |
| `UI-PAR-09` | Collection (`KUiCollection*`) | `crates/jx2-screens/src/host/collection.rs` | `ui.pak` collection INIs | `MATCH` |
| `UI-PAR-10` | Charm Frame / Main / Rank (`KUiCharm*`) | `crates/jx2-screens/src/host/charm.rs` | `ui.pak` charm INIs | `MATCH` |
| `UI-PAR-11` | Momentum (`KUiMomentum`) | `crates/jx2-screens/src/host/momentum.rs` | `ui.pak` momentum INI | `MATCH` |
| `UI-PAR-12` | Fair & FairHelp (`KUiFair` / `KUiFairHelp`) | `crates/jx2-screens/src/host/fair.rs` | `ui.pak` fair INIs | `MATCH` |
| `UI-PAR-13` | Pet Book & Pet Compose (`KUiPetBook` / `KUiPetCompose`) | `crates/jx2-screens/src/host/pet_ui.rs` | `ui.pak` pet INIs | `MATCH` |
| `UI-PAR-14` | Sword Collector & Compose Mount | `crates/jx2-screens/src/host/crafting.rs` | `ui.pak` crafting INIs | `MATCH` |
| `UI-PAR-15` | Monthly Goals & Activity Calendar (`KUiActivity*`) | `crates/jx2-screens/src/host/activity.rs` | `ui.pak` activity INIs | `MATCH` |
| `UI-PAR-16` | Help & Alerts (`KUiHelp*`, recovered hashes) | `crates/jx2-screens/src/host/help.rs`, `alerts.rs` | `0x2be1a9ab`, `0xc406d7c3`, `0x99104a54`, `0x9d3133c1`, `0xba1949a7`, `0xf8f517a8`, `0x97e470c1` | `MATCH` |
| `UI-PAR-17` | Trade Separate / Split Item (`KUiTradeConfirmSeparate`) | `crates/jx2-screens/src/host/storage.rs` | `ui.pak` split confirmation INI | `MATCH` |
| `UI-PAR-18` | Gather Progress Bar (`KUiGatherProgress`) | `crates/jx2-screens/src/host/world_huds.rs` | `ui.pak` gather/mount progress INI | `MATCH` |
| `UI-PAR-19` | Tong Totem & Sub-Screens (`UiTongTotem` + 12 screens) | `crates/jx2-screens/src/host/guild/` | `ui.pak` tong INIs + `tongtotem.txt` (`0xef4d02bb`) | `MATCH` |
| `UI-PAR-20` | Internal Non-Screen `KUi*` Helpers (`9` RTTI classes) | *(internal base/helper classes)* | `z_unpacked.exe` RTTI (`9` internal sub-widget/helper classes) | `MATCH` |

## 2. Missing Legacy `KUi*` Player-Facing Screens (`24` rows: `24 MISSING`)

All `24` classes below exist in `z_unpacked.exe` PE RTTI as player-facing `KUi*` screens and have no Rust counterpart in `crates/jx2-screens/src/**` or `crates/jx2-ui/src/**` (verified by both RTTI-to-Rust symbol scan and PAK INI hash cross-check, per RE Rule 8):

| ElementID | Screen | Rust source | Legacy source | Status |
| :--- | :--- | :--- | :--- | :--- |
| `UI-MIS-01` | `KUi3P` | *(none)* | `z_unpacked.exe` RTTI `KUi3P` | `MISSING` |
| `UI-MIS-02` | `KUiCityManager` | *(none)* | `z_unpacked.exe` RTTI `KUiCityManager` | `MISSING` |
| `UI-MIS-03` | `KUiEquipUnderwear` | *(none)* | `z_unpacked.exe` RTTI `KUiEquipUnderwear` | `MISSING` |
| `UI-MIS-04` | `KUiFloatMsgWnd` | *(none)* | `z_unpacked.exe` RTTI `KUiFloatMsgWnd` | `MISSING` |
| `UI-MIS-05` | `KUiFollowCountDown` | *(none)* | `z_unpacked.exe` RTTI `KUiFollowCountDown` | `MISSING` |
| `UI-MIS-06` | `KUiFyjh` | *(none)* | `z_unpacked.exe` RTTI `KUiFyjh` | `MISSING` |
| `UI-MIS-07` | `KUiHealthGame` | *(none)* | `z_unpacked.exe` RTTI `KUiHealthGame` | `MISSING` |
| `UI-MIS-08` | `KUiInformation3` | *(none)* | `z_unpacked.exe` RTTI `KUiInformation3` | `MISSING` |
| `UI-MIS-09` | `KUiInformationTimeCount` | *(none)* | `z_unpacked.exe` RTTI `KUiInformationTimeCount` | `MISSING` |
| `UI-MIS-10` | `KUiJbz` | *(none)* | `z_unpacked.exe` RTTI `KUiJbz` | `MISSING` |
| `UI-MIS-11` | `KUiMask` | *(none)* | `z_unpacked.exe` RTTI `KUiMask` | `MISSING` |
| `UI-MIS-12` | `KUiMissionAward` | *(none)* | `z_unpacked.exe` RTTI `KUiMissionAward` | `MISSING` |
| `UI-MIS-13` | `KUiNewTaskFace` | *(none)* | `z_unpacked.exe` RTTI `KUiNewTaskFace` | `MISSING` |
| `UI-MIS-14` | `KUiNpcExhibit` | *(none)* | `z_unpacked.exe` RTTI `KUiNpcExhibit` | `MISSING` |
| `UI-MIS-15` | `KUiOtherPlane` | *(none)* | `z_unpacked.exe` RTTI `KUiOtherPlane` | `MISSING` |
| `UI-MIS-16` | `KUiPVP` | *(none)* | `z_unpacked.exe` RTTI `KUiPVP` | `MISSING` |
| `UI-MIS-17` | `KUiPlayerExhibit` | *(none)* | `z_unpacked.exe` RTTI `KUiPlayerExhibit` | `MISSING` |
| `UI-MIS-18` | `KUiPutInItemBoxSmall` | *(none)* | `z_unpacked.exe` RTTI `KUiPutInItemBoxSmall` | `MISSING` |
| `UI-MIS-19` | `KUiQuickSubBar` | *(none)* | `z_unpacked.exe` RTTI `KUiQuickSubBar` | `MISSING` |
| `UI-MIS-20` | `KUiRegAward` | *(none)* | `z_unpacked.exe` RTTI `KUiRegAward` | `MISSING` |
| `UI-MIS-21` | `KUiStrengthRank` | *(none)* | `z_unpacked.exe` RTTI `KUiStrengthRank` | `MISSING` |
| `UI-MIS-22` | `KUiSysNoticeWnd` | *(none)* | `z_unpacked.exe` RTTI `KUiSysNoticeWnd` | `MISSING` |
| `UI-MIS-23` | `KUiTransformItemAttr` | *(none)* | `z_unpacked.exe` RTTI `KUiTransformItemAttr` | `MISSING` |
| `UI-MIS-24` | `KUiTrembleItem` | *(none)* | `z_unpacked.exe` RTTI `KUiTrembleItem` | `MISSING` |

## 3. Detailed Findings & Measured Values (`9` Mismatches)

### `UI-ECO-01` (`MISMATCH`) — `KUiStoreBox` Storage Sort Button Disabled
- **Rust:** `crates/jx2-screens/src/host/storage.rs:277` leaves the storage sort button disabled/unwired.
- **Legacy:** `KUiStoreBox` (`0xd869935d`) enables sorting items in the active storage box tab.
- **Confidence:** `observed` (Rust source inspection).

### `UI-ECO-05` (`MISMATCH`) — `KUiTrade` Yinpiao Widgets Forcibly Hidden
- **Rust:** `crates/jx2-screens/src/host/trade.rs:31-38, 1144` defines `LEGACY_TRADE_HIDDEN_YINPIAO` and hides all 6 Yinpiao controls (`SelfLowYinpiao`, `SelfHighYinpiao`, `OtherLowYinpiao`, `OtherHighYinpiao`, `TextSelfLowYinPiao`, `TextSelfHighYinPiao`).
- **Legacy:** `KUiTrade` (`0x69104ac6`) displays low/high Yinpiao trade inputs and partner offer labels when trading currency notes.
- **Confidence:** `observed` (Rust source + PAK INI `0x69104ac6`).

### `UI-ECO-08` (`MISMATCH`) — `KUiIbFrame` Hardcoded Zero Yinpiao Balances
- **Rust:** `crates/jx2-screens/src/host/ib_shop.rs:1984-1985` hardcodes `little_yinpiao = 0; big_yinpiao = 0;` instead of reading synced player Yinpiao balances.
- **Legacy:** `KUiIbFrame` (`0x7049267f`) displays live player small/large Yinpiao balances alongside Gold Coin.
- **Confidence:** `observed` (Rust source inspection).

### `UI-ECO-09` (`MISMATCH`) — `KUiIbShop` Auxiliary Modals Unwired
- **Rust:** `crates/jx2-screens/src/host/ib_shop.rs:635` leaves `KUiInformation2` (`提示2.ini`) and Roll/Loot (`滚动选择界面.ini`) modal hashes unwired in the IBShop purchase/roll flow.
- **Legacy:** `KUiIbShop` invokes `KUiInformation2` for purchase confirmations and the roll modal for randomized IBShop rewards.
- **Confidence:** `observed` (Rust source inspection).

### `UI-PAR-01` (`MISMATCH`) — `KUiBattleFieldInfo` Local Toggle & Unrendered `.3e` Glow
- **Rust:** `crates/jx2-screens/src/host/battlefield.rs:125, 663` toggles weapon-effect active state using a local `bool` instead of server-acked state, and leaves the `.3e` glow widget pass unrendered.
- **Legacy:** `z_unpacked.exe` `0x00644280` synchronizes state via server ack and renders the `.3e` effect overlay.
- **Confidence:** `observed` (Rust source + `docs/evidence/enhance-bagua-gem-equipfeed-parity.md`).

### `UI-PAR-02` (`MISMATCH`) — `KUiArena` NvN Synthetic Dark-Box Fallback
- **Rust:** `crates/jx2-screens/src/host/arena.rs:30-33, 57` attempts to load 4 hashes (`0x0ac7fe49`, `0x90c79dbc`, `0x49f4c93f`, `0x886639f0`) that do not exist in the 2021 shipped PAKs and falls back to synthetic `ARENA_PANEL_HASH` dark boxes with English labels.
- **Legacy:** Per `docs/evidence/legacy-pak-ui-replacement-and-hash-recovery.md`, those 4 NvN INIs are absent from the 2021 PAKs (Rule 8 double-negation verified), so the fallback layout is non-legacy.
- **Confidence:** `observed` (PAK census + Rust source).

### `UI-PAR-03` (`MISMATCH`) — `KUiKiller` / `KUiDiceWeaveBingo` Synthetic Fallback
- **Rust:** `crates/jx2-screens/src/host/bounty.rs:25-27, 32, 38` attempts to load 4 hashes (`0x347ad87a`, `0x83b1ce10`, `0x3b321436`, `0xc8874358`) absent from the 2021 PAKs and falls back to synthetic `BOUNTY_PANEL_HASH`.
- **Legacy:** Those 4 INIs are absent from the 2021 PAKs (Rule 8 verified); synthetic fallback diverges in art and localization.
- **Confidence:** `observed` (PAK census + Rust source).

### `UI-PAR-04` (`MISMATCH`) — `KUiCrafting` Per-Map Drop Weights Unpopulated
- **Rust:** `crates/jx2-screens/src/host/crafting.rs:1006` leaves per-map gather drop weights (`OperationRequest(0x80)`) unpopulated in the crafting/gather view.
- **Legacy:** `KUiNewGather` queries and displays per-map drop weights via `OperationRequest(0x80)`.
- **Confidence:** `observed` (Rust source inspection).

### `UI-PAR-05` (`MISMATCH`) — World UI Script Locus Filter Options Unwired
- **Rust:** `crates/jx2-screens/src/host/world_ui_scripts.rs:810` leaves locus filter options unwired.
- **Legacy:** `z_unpacked.exe` applies locus filter options to world UI script commands.
- **Confidence:** `observed` (Rust source inspection).

## Addendum (2027-01-01) — Independent Re-Verification

Re-verification against `HEAD 0a38f025`, `docs/evidence/legacy-pak-ui-replacement-and-hash-recovery.md`, `docs/evidence/guild-tong-city-melee-salary-contract.md`, and `docs/evidence/world-entry-huds-and-status-bar-parity.md` refines the economy, parity, and missing-screen findings:
- **`UI-ECO-09` (`VALID`, description corrected -> `TASK-15-50-07`):** `crates/jx2-screens/src/host/ib_shop.rs:624-636` is `can_open_ib_shop` (`z_unpacked.exe 0x0066c0c0..0x0066c127`), which is missing the **mutual-exclusion blocker check** for `KUiInformation2` (`提示2.ini`, `0x9e4a9744`, already wired) and Roll/Loot (`滚动选择界面.ini`), not a purchase modal invocation.
- **`UI-ECO-05` & `UI-ECO-08` (`VALID`, shared root cause -> `TASK-15-50-08`):** Both `trade.rs:31-38, 187-189, 1144` (`TODO(FEAT-17-11-01): U-1`) and `ib_shop.rs:1984-1985` (`TODO(U-IB-1)`) are gated on the same missing S2C small/large Yinpiao balance sync.
- **`UI-ECO-01` (`VALID` -> `TASK-15-50-10`):** Confirmed `storage.rs:277-278` disables `BtnSortOut` pending `U-3` wire verification.
- **`UI-PAR-01` (`VALID` -> `TASK-15-50-11`):** Confirmed `battlefield.rs:125-126, 662-666` uses a local `weapon_effect_active: bool` pending `U-1` and `.3e` glow.
- **`UI-PAR-02` & `UI-PAR-03` (`FALSE_POSITIVE` — intentional fallback):** Per `docs/evidence/legacy-pak-ui-replacement-and-hash-recovery.md` §1.2, all 8 NvN/Killer/DiceWeave INIs are verified absent from all 15 shipped 2021 PAKs (`RE Rule 8`); `TASK-15-37` intentionally retained minimal fallbacks only for those 8 absent hashes while binding all 18 present PAK INIs natively. No remediation task is created.
- **`UI-PAR-04` (`VALID` -> `TASK-15-50-12`):** Confirmed `crafting.rs:1006` (`U-22-109-2`, `OperationRequest(0x80)` per-map drop weights).
- **`UI-PAR-05` (`VALID` -> `TASK-15-50-13`):** Confirmed `world_ui_scripts.rs:807-824` (`SCRIPT_WORLD_MAP_OPTION_1..3` closes dropdown without applying locus filter options).
- **Triage of `24` `MISSING` `KUi*` classes (`UI-MIS-01`..`24`):**
  - `UI-MIS-18` (`KUiPutInItemBoxSmall`) -> **`FALSE_POSITIVE`** (already implemented as `KUiOfflineTrade`, `提交物品框_小.ini` `0xdd76_7221`, `TASK-15-40-02`).
  - `UI-MIS-02` (`KUiCityManager`) -> **`OUT_OF_SCOPE_OR_OBSOLETE`** (`城市管理界面.ini` has 0 hits in all 15 PAKs + loose disk, `guild-tong-city-melee-salary-contract.md:82`).
  - **4 Active PAK-Backed `MISSING` Screens (`VALID`):** `UI-MIS-21` `KUiStrengthRank` (`0xeee4_eec9`/`0xc815_a842` in `ui.pak`, toggled by `KUiRoleStatus::BtnRank` `0x0067fb9e` -> `TASK-15-50-15`), `UI-MIS-10` `KUiJbz` (`\ui\第三版\jbz.ini` `0xa6b2_5939` in `ui.pak`, Tụ Bảo Trai -> `TASK-15-50-16`), and `UI-MIS-04` `KUiFloatMsgWnd` (`0xc754_fae4`) + `UI-MIS-09` `KUiInformationTimeCount` (`0x9bfd_2164`/`0x874e_3551` in `ui.pak` -> `TASK-15-50-17`).
  - Remaining 18 `UI-MIS-*` classes have no verified 2021 PAK INI or active caller and remain dormant until observed.

## Addendum (2027-01-01 — Task Review)

Independent code/binary review refines economy, parity, and missing-screen allocations:

- **`UI-ECO-09` (`TASK-15-50-07` updated):** `0x0070c270` (`\ui\第三版\滚动选择界面.ini`) is `KUiMsgSel` (`crate::npc_dialog_panel::LEGACY_NPC_MSG_SEL_HASH = 0xd7a9_5ff2` / `is_npc_msg_sel_hash`), not "Roll/Loot"; `KUiInformation2` is `crate::npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH` (`0x9e4a_9744`). See `docs/evidence/ibshop-end-to-end-parity.md` Addendum (2027-01-01 — Task Review).
- **Moved to `R-19`:**
  - `UI-ECO-05` / `UI-ECO-08` (`TASK-15-50-08`): `U-IB-1` / `U-1` has 0 S2C writers to `KPlayer+0x6684/+0x6688` in `z_unpacked.exe`; `trade.rs:279-294, 394-439` (`sync_yinpiao_row`) is already wired; `ib_shop.rs:1984` targets `KUiSilverPad` (`0x8a8b_42ee`), and `IbShopState::{little_yinpiao, big_yinpiao}` (`crates/jx2-app/src/shop.rs:1093-1096`) is also hardcoded to `0`.
  - `UI-ECO-01` (`TASK-15-50-10`): `StorageSessionState::plan_storage_sort` (`crates/jx2-app/src/storage.rs:415-425`) already implements multi-step `C2S 0x25` planning (`0x005047e0`, 0 prod callers); `KUiStoreBox::OnSortOut` (`0x006fecb0`) page-vs-room & prompt behavior is unverified.
  - `UI-PAR-04` (`TASK-15-50-12`): `U-22-109-2` (`OperationRequest(0x80)` and `skill_*_gather_list.ini` `Idx_%d -> (G,D,P)`) is unverified and may be client-local (`jx2-item/src/craft.rs`) rather than networked.
- **Moved to `R-20`:**
  - `UI-PAR-01` (`TASK-15-50-11`): `U-1` (`0x00644280` `0x37/0x39/0x3a`) is unverified and conflicts with `OperationRequest(0x37)` = `KUiOfflineTrade`; 3D `.3e` weapon glow belongs to `crates/jx2-world/src/render_bridge/cosmetics.rs:299`, not `battlefield.rs` / `role_preview.rs`.
  - `UI-PAR-05` (`TASK-15-50-13`): `0xbeade0c7` sprites `寻路设置.spr` + `对勾_无有a.spr` indicate 3 pathfinding checkboxes, not a locus-filter dropdown; requires INI and `KUiWorldmap::WndProc` (`0x70eb48..0x711f41`) RE.
- **Moved to `R-21`:**
  - `UI-MIS-21` (`TASK-15-50-15`): `BtnRank` currently opens `LEGACY_XVX_RANK_HASH` (`0x23ea_02ba`), locked by `crates/jx2-screens/tests/role_status_parity_tests.rs:819-827`; 0 INI widget / rank opcode specs exist.
  - `UI-MIS-10` (`TASK-15-50-16`): `Lua Open("JbzBox")` (`0x3f`, `0x0064be9a -> 0x00649890 -> 0x006a0fb0`) constructs `KUiJbz` (`vt 0x00890a90`), currently misrouted to `OpenTarget::Storage` at `crates/jx2-screens/src/script_bridge.rs:339` and locked at `crates/jx2-screens/tests/parity_hooks_tests.rs:622`; 0 draw opcodes / INI widget inventory exist.
  - `UI-MIS-04` / `UI-MIS-09` (`TASK-15-50-17`): 0 INI / widget / caller / opcode evidence exists (`update_c.pak` shadows `0x9bfd_2164`).

## Addendum (2027-01-02 — R-20B)

- **`UI-PAR-01` (`U-1` RESOLVED -> `TASK-05-23`, `TASK-15-53`):** `WeaponEffectActive` (`0x644280`) calls `KCoreShell::vtbl+0x50` (`0x41E560`) ops `0x39`/`0x3A`/`0x37`, sending **`C2S 0x26` sub `0x34` param `0/1`** (`0x50BD80`). Live server ack is **`S2C 0x85`** (`0x4ED310`, `Fixed(7)`, `[0x85, dwID:u32, packed_23:i16]`) updating `[KNpc+0x3930]` (`entity.equipment.packed_23`), which `crates/jx2-world/src/render_bridge/cosmetics.rs:297-306` already consumes.
- **`UI-PAR-05` (`U-WMAP-1` RESOLVED -> `TASK-12-08`, `TASK-15-54`):** Extracted `ui.pak` `0xBEADE0C7` (`SHA-256 cb45bd13…`) confirms `[BtnOption1..3]` are three independent `CheckBox=1` pathfinding options (`"Dùng xa phu, môn phái hộ tống nhân"`, `"Dùng Hồi phù"`, `"Dùng Thần hành bảo điển, mật tịch"`) read at `KUiWorldmap::FindPath` (`0x70DFA0`) into the 4-bit mask passed to `0x5FC280` (`allow_paid`, `allow_scrolls`, `allow_rapid`), not a locus-filter dropdown. See [`world-hud-3v3-weapon-effect-worldmap-re.md`](world-hud-3v3-weapon-effect-worldmap-re.md) Addendum (2027-01-02).

## Addendum (2027-01-02 — R-21B)

- **`UI-MIS-21` (`KUiStrengthRank`, `U-SCR-1a`/`1b` RESOLVED -> `TASK-05-24`, `TASK-18-13`, `TASK-15-55`):** `KUiRoleStatus::BtnRank` (`0x0067FB9E`) directly toggles `KUiStrengthRank` (`\ui\第三版\排名.ini` `0xEEE4EEC9` + `\ui\排名ID.ini` `0xC815A842`), not XvX (`0x23EA02BA`, opened by `Open("XvxRank")` `0x37` / `Ctrl+K`). Wire protocol: `C2S 0x47` (`SyncCompList`, 6 B, 10 s throttle), `S2C 0x61` (`StrengthRankSync`, `10` B / `390` B = `10 × 38` B), and `S2C 0x32/0x24` (`NpcMode` open).
- **`UI-MIS-10` (`KUiJbz`, `U-SCR-2a`/`2b` RESOLVED -> `TASK-05-24`, `TASK-18-13`, `TASK-15-56`):** `Open("JbzBox")` (`0x3F`, `0x0064BE9A -> 0x00649890 -> 0x006A0FB0`) opens `KUiJbz` (`\ui\第三版\jbz.ini` `0xA6B25939`, misrouted to `OpenTarget::Storage` at `script_bridge.rs:339`). Wire protocol: `C2S 0x26/0x62` (pool query), `0x26/0x63` (`btnStartFree`/`IB`/`IB10` params `0x0001_0001`/`0x0001_0002`/`0x000A_0002`), `0x26/0x33` (`0x32`), `S2C 0xA1` (`449` B = `28 × 16` B slots), `S2C 0x32/0x4D` (spin result/count).
- **`UI-MIS-04` (`KUiFloatMsgWnd`) & `UI-MIS-09` (`KUiInformationTimeCount`) (`U-SCR-3a`/`3b` RESOLVED -> `TASK-05-24`, `TASK-15-57`):** `KUiFloatMsgWnd` loads `\ui\第三版\漂浮消息.ini` (`0xC754FAE4`, triggered by `S2C 0x42` / `KPlayer::SystemMessage` IDs `1500..=1598` via `GDCNI 0x28` `nParam == 3`); `KUiInformationTimeCount` loads `\ui\第三版\提示4.ini` (`0x9BFD2164`, triggered solely by `KUiSys` 15 s logout countdown via `C2S 0x26/0x1B` start & `0x1C` cancel). `0x874E3551` (`\ui\第三版\时间进度提示.ini`) belongs to `KUiTimeGuage` (`vt 0x0088C9B4`), not `KUiInformationTimeCount`. Zero collision with `alerts.rs` or `npc_dialog_panel.rs`.
- **`KUiStateChess` (`U-SCR-4a` RESOLVED -> `TASK-05-24`, `TASK-18-13`, `TASK-15-58`):** Opened by `Open("chess")` (`0x3A`, misrouted to `Battlefield` at `script_bridge.rs:289`) and `KUiInteractiveBar::BntStateChess` (`world_huds.rs:301`); loads `\ui\第三版\山河社稷图.ini` (`0x613572F2`). Wire protocol: `C2S 0x26/0x65` (`0x0002_0010`), `C2S 0x26/0x54..0x5F`, `S2C 0x9F` (`45` B board state), `S2C 0x32/0x49..0x4B` (dice/prize/event). See [`kui-strength-rank-and-jbz-pak-screens.md`](kui-strength-rank-and-jbz-pak-screens.md) and [`kui-float-msg-time-count-and-state-chess-pak-screens.md`](kui-float-msg-time-count-and-state-chess-pak-screens.md) Addenda (2027-01-02).
