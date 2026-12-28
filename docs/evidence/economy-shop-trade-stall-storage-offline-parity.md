# Evidence: Economy Shop, Trade, Stall, Storage & Offline Trade Parity

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `SO2GameSvrD_unpacked.bin` — SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`
- **Date:** 2026-12-16
- **Confidence:** observed (PE RTTI / `objdump` disassembly of `z_unpacked.exe` and `SO2GameSvrD_unpacked.bin`, 15-PAK hash verification, and exhaustive Rust workspace source audit); derived/inferred where explicitly noted.
- **Reproduce:**
  - Disassemble client anchors: `objdump -d -M intel --start-address=0x006fb51a --stop-address=0x006fb560 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - Repair cost / setting anchors: `objdump -d -M intel --start-address=0x00874970 --stop-address=0x00874994 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` and `objdump -d -M intel --start-address=0x0074d6dc --stop-address=0x0074da99 SO2GameSvrD_unpacked.bin`
  - Permission field anchors: `objdump -d -M intel --start-address=0x004b438e --stop-address=0x004b43b5 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - Offline trade anchors: RTTI `.?AVKUiOfflineTrade@@` at `0x008fd820`, `CDC 0x8c` at `0x00634ed0`, `OpenWindow 0x006b9a10`, `CloseWindow 0x006b8b50`, layout `\ui\第三版\提交物品框_小.ini` at `0x008920bc`, `OperationRequest(0x37, ...)` at `0x006b8bae`/`0x006b91cb`/`0x006b92ac`/`0x006b9a8a`, server `KPlayerOfflineTrade::dwOfflineTradeScriptID` at `0x00432023`, Lua `ListOfflineTradeItem`/`AddOfflineTradeItem`/`GetOfflineTradeItem`/`Want2AddOfflineTradeItem` at `0x01363f01..0x0154d112`
  - Auction Rule 8 double-negation scan: ASCII + UTF-16LE scan of all 28 binaries in `D:\Games\Volam\Client-2021-Offline-Original\*.{exe,dll}`, `z_unpacked.exe`, and `SO2GameSvrD_unpacked.bin` for `auction`, `auctionpad`, `KUiAuction`
  - Workspace audit: `rg` over `crates/**` for `validate_buy_with_coin`, `estimate_repair_price`, `send_identify_item`, `KUiTradeConfirmSeparate`, `KUiItemLockOp`, `pending_repair_cost_copper`, `KUiOfflineTrade`, `auctionpad`
- **Used by:** `R-08B`, `TASK-14-15-01`, `TASK-14-15-02`, `TASK-15-40-01`, `TASK-15-40-02`, `TASK-16-08-01`, `TASK-16-08-02`, `TASK-17-11-01`, `TASK-17-11-02`

---

## 1. Claim Validation Matrix (All 9 Claims from `R-08B`)

### Claim 1 — `shop_buy` coin rejection & `validate_buy_with_coin` orphaned

- **Verdict:** **Confirmed**
- **Observed source anchors:**
  - `GameSession::shop_buy` (`crates/jx2-app/src/game_session.rs:2309-2321`) calls `MerchantShopState::validate_buy` (`crates/jx2-app/src/shop.rs:476-501`).
  - `validate_buy` rejects `entry.coin > 0` at `crates/jx2-app/src/shop.rs:491-493` with `ShopError::CoinCurrencyUnsupported`.
  - `MerchantShopState::validate_buy_with_coin` (`crates/jx2-app/src/shop.rs:505-537`) and `count_default_bag_coins` (`crates/jx2-app/src/shop.rs:1054`) have **0** production callers.
  - UI guards block coin buys at `crates/jx2-screens/src/host/shop.rs:505, 1527-1556`.
- **Cross-task boundary:** Routed to `TASK-16-08-01` (`FEAT-16`).

### Claim 2 — Repair modal `"0"`, `JudgeBtn`/`BtnHelp`, sell steppers

- **Verdict:** **Partially Confirmed**
- **Observed source anchors:**
  - Repair modal renders `""` (empty strings, **not** `"0"`) at `crates/jx2-screens/src/host/shop.rs:374-384` (with fallback `"--"` at `:1260-1266`) because `crates/jx2-screens/src/host.rs:4966-4989` never populates `pending_repair_cost_copper`.
  - `estimate_repair_price` (`crates/jx2-app/src/shop.rs:116`) and `estimate_item_repair_price` (`:174`) already implement `KItem::GetRepairPrice` (`SO2GameSvrD 0x0074d6dc..0x0074da99`, `item_setting.ini` `DestroyRepair`/`Repair`/`NoDecRepair` at `z_unpacked.exe 0x00874970..0x00874994`) with **0** production callers.
  - `JudgeBtn` (`z_unpacked.exe 0x006fb51a`) and `BtnHelp` are disabled at `crates/jx2-screens/src/host/shop.rs:246-249`.
  - `C2sIdentifyItem` (`C2S 0x2d`, `SO2GameSvrD 0x00669582`) and `GameSessionParityExt::send_identify_item` (`crates/jx2-app/src/game_session.rs:591`) are orphaned (**0** production callers), even though `S2cIdentifyItemSync` (`S2C 0x43`) is already handled (`game_session.rs:5198, 6113`).
  - Sell modal steppers (`BtnIncrease`/`BtnDecrease`, `crates/jx2-screens/src/host/shop.rs:284-285`) are **intentionally disabled** because `C2S 0x26/0x04` (`[0x26, 0x04, u32 item_id]`) has no count field (`docs/evidence/storage-merchant-screen-contract.md:155`).
- **Cross-task boundary:** Coin purchase & buy modal UI routed to `TASK-16-08-01` (`FEAT-16`); live repair quote, `JudgeBtn` & `BtnHelp` routed to `TASK-16-08-02` (`FEAT-16`); sell steppers remain disabled.

### Claim 3 — `EquipShop` painted overlay geometry

- **Verdict:** **Confirmed**
- **Observed source anchors:**
  - `crates/jx2-screens/src/equip_shop_panel.rs:259-366, 533-769` computes hardcoded `PanelGeometry` rects and paints synthetic rows/buttons via `append_solid_box` / `push_text` instead of binding native PAK widgets from `\ui\第三版\黑店.ini` (`0x6d50_8f6f`).
  - `TASK-15-34` (`R-05A`) fixes only the `0x4A58_352B` hash collision in `crates/jx2-screens/src/npc_dialog_panel.rs`, not `equip_shop_panel.rs`.
- **Cross-task boundary:** Routed to `TASK-15-40-01` (`FEAT-15`).

### Claim 4 — Trade Yinpiao, orphaned helpers, `BtnHelp`, carry fields

- **Verdict:** **Confirmed**
- **Observed source anchors:**
  - `crates/jx2-screens/src/host/trade.rs:30-37, 395-409, 487-504, 1350-1369` hides all 6 Yinpiao widgets (`YinPiaoTrade` `z_unpacked.exe 0x008634d8..0x00896280`), hides 4 carry fields (`TxtOtherCarryLabel`, `TxtOtherCarry`, `TxtSelfCarryLabel`, `TxtSelfCarry`), and disables `BtnHelp`.
  - All 7 extra-currency helpers in `crates/jx2-app/src/trade.rs:341-397, 502-521` (`set_extra_currency_balances`, `set_extra_offer`, `set_self_high_yinpiao`, `set_self_low_yinpiao`, `set_self_special_currency`, `on_partner_high_yinpiao_changed`, `on_partner_low_yinpiao_changed`, `on_partner_special_currency_changed`) have **0** production callers.
- **Cross-task boundary:** Routed to `TASK-17-11-01` (`FEAT-17`).

### Claim 5 — Stall disabled buttons & partial-stack steppers

- **Verdict:** **Confirmed (with wire nuance)**
- **Observed source anchors:**
  - `crates/jx2-screens/src/host/stall.rs:278-281` disables `BtnViewMessage`/`BtnHelp` (`z_unpacked.exe 0x006e2a31`).
  - `crates/jx2-screens/src/host/stall.rs:296-299` disables `BtnLeftMessage`/`BtnHelp` (`0x006e3407`).
  - `crates/jx2-screens/src/host/stall.rs:309-346` hides count steppers on price/buy modals — `C2S 0x45` `StallBuy` is fixed 13 bytes `[0x45, seller_dw_id:u32, item_id:u32, expected_price:u32]` with no count field (`docs/evidence/trade-stall-screen-contract.md:182`), so hiding partial-stack steppers matches the wire contract.
- **Cross-task boundary:** Message/help buttons routed to `TASK-17-11-02` (`FEAT-17`); steppers remain hidden.

### Claim 6 — Storage disabled buttons, orphaned `KUiTradeConfirmSeparate` & `KUiItemLockOp`, F4 ext-bag

- **Verdict:** **Confirmed (with `TASK-14-11` boundary)**
- **Observed source anchors:**
  - `crates/jx2-screens/src/host/storage.rs:274-277` disables `BtnSeparate`/`BtnSortOut`/`BtnHelp` (`TODO(FEAT-23-STAGE2)` at `:277`).
  - `KUiTradeConfirmSeparate` (`crates/jx2-screens/src/host/storage.rs:1846-2073`, 13 `#[allow(dead_code)]` markers) and `KUiItemLockOp` (`crates/jx2-screens/src/host/item_protection.rs:512-761`, 10 `#[allow(dead_code)]` markers; `C2S 0x54` ops `0x02/0x03/0x04/0x0b` dead, `0x0d/0x0e` 0 callers) have **0** production callers.
  - `crates/jx2-ui/src/item_screen.rs:839-840, 872-873, 1166-1169` disables lock/force-unlock controls (`BtnForceUnlock`, `BtnItemUnlocking`, `BtnLock`, `BtnViewLockItem`, `BtnConfirmUnlock`).
  - F4 `BtnHelp` and Ext-Bag `BtnPrevPage`/`BtnNextPage`/`BtnHelp` are already tasked in `TASK-14-11` (`R-04`); `BtnSeparateItem` (`item_screen.rs:1042, 1088`), Storage, and `KUiItemLockOp` belong to `R-08B`.
- **Cross-task boundary:** Routed to `TASK-14-15` (`FEAT-14`).

### Claim 7 — `ItemPermissionContext::from_item` & `EquipRecycleTable`

- **Verdict:** **Confirmed (partially covered by `TASK-14-12`)**
- **Observed source anchors:**
  - `TASK-14-12` (`R-07`) wires `EquipRecycleTable` (`can_split`) into tooltips (`crates/jx2-ui/src/item_screen.rs:3428`), but `GameSession` lacks `equip_recycle_table` ownership and `player_state_ae` (`[player+0xae]`) + `item_flag_c00` (`[item+0xc00]`, verified at `z_unpacked.exe 0x004b438e..0x004b43b5`) remain unmapped in `ItemPermissionContext::from_item` (`crates/jx2-item/src/permissions.rs:278-293`).
- **Cross-task boundary:** Routed to `TASK-14-15` (`FEAT-14`).

### Claim 8 — Auction House / `auctionpad.ini`

- **Verdict:** **REFUTED AS A LEGACY PARITY GAP (RE Rule 8 Double-Negation Verified)**
- **Observed evidence:**
  - Scanning ALL 28 client binaries in `D:\Games\Volam\Client-2021-Offline-Original\*.{exe,dll}` (both ASCII and UTF-16LE), `z_unpacked.exe`, and `SO2GameSvrD_unpacked.bin` yields **0 hits** for `auction` / `auctionpad` / `KUiAuction`.
  - `\ui\ui3_800\auctionpad.ini` (`0x0937_E586`) at `crates/jx2-vfs/tests/hash_tests.rs:38` is a synthetic hash test fixture alongside non-existent `\ui\ui3_800\*.ini` paths.
  - JX2 2021 ships **no Auction House** — **zero implementation tasks created** for Claim 8.

### Claim 9 — Offline Trade / `KUiOfflineTrade`

- **Verdict:** **Confirmed**
- **Observed evidence:**
  - **0 hits** in `crates/**`.
  - **100% live in both legacy binaries:**
    - `z_unpacked.exe` RTTI `.?AVKUiOfflineTrade@@` (`0x008fd820`), opened by `S2cOpenUiSync 0x0f` -> `CDC 0x8c` (`0x00634ed0` -> `OpenWindow 0x006b9a10` / `CloseWindow 0x006b8b50`).
    - Loads layout **`\ui\第三版\提交物品框_小.ini`** (`0x008920bc`; widgets `ItemBox`, `BtnConfirm`, `BtnLock`, `BtnUnLock`, `BtnPrevPage`, `BtnNextPage`, `BtnClose`, `BtnHelp`, `TxtPageIndex`, `TxtTitle`).
    - Emits `OperationRequest(0x37, item_id_or_0, sub: 0=close/init | 1=add | 2=remove)` (`0x006b8bae`, `0x006b91cb`, `0x006b92ac`, `0x006b9a8a`).
    - Backed on `SO2GameSvrD` by `KPlayerOfflineTrade::dwOfflineTradeScriptID` (`0x00432023`) and Lua `ListOfflineTradeItem` / `AddOfflineTradeItem` / `GetOfflineTradeItem` / `Want2AddOfflineTradeItem` (`0x01363f01..0x0154d112`).
- **Cross-task boundary:** Routed to `TASK-15-40-02` (`FEAT-15`).

---

## 2. Verified Binary Anchors & Cross-Task Ownership Boundaries

### 2.1 Verified Binary Anchors

| Area | Binary | Anchor VA / Offset | Meaning |
| :--- | :--- | :--- | :--- |
| Repair price | `SO2GameSvrD_unpacked.bin` | `0x0074d6dc..0x0074da99` | `KItem::GetRepairPrice` |
| Repair settings | `z_unpacked.exe` | `0x00874970..0x00874994` | `item_setting.ini` `DestroyRepair` / `Repair` / `NoDecRepair` |
| Shop `JudgeBtn` | `z_unpacked.exe` | `0x006fb51a` | Identify button handler (`C2S 0x2d`) |
| Identify server | `SO2GameSvrD_unpacked.bin` | `0x00669582` | `C2S 0x2d` `IdentifyItem` handler -> `S2C 0x43` |
| Item permission fields | `z_unpacked.exe` | `0x004b438e..0x004b43b5` | `[player+0xae]` (`player_state_ae`) & `[item+0xc00]` (`item_flag_c00`) checks |
| Trade Yinpiao | `z_unpacked.exe` | `0x008634d8..0x00896280` | `YinPiaoTrade` widgets/strings in `KUiTrade` |
| Stall manage buttons | `z_unpacked.exe` | `0x006e2a31` | `BtnViewMessage` / `BtnHelp` (`KUiStallManage`) |
| Stall buyer buttons | `z_unpacked.exe` | `0x006e3407` | `BtnLeftMessage` / `BtnHelp` (`KUiStall`) |
| `EquipShop` layout | `ui.pak` | `0x6d50_8f6f` | `\ui\第三版\黑店.ini` |
| `KUiOfflineTrade` RTTI | `z_unpacked.exe` | `0x008fd820` | `.?AVKUiOfflineTrade@@` |
| `KUiOfflineTrade` CDC | `z_unpacked.exe` | `0x00634ed0` | `S2cOpenUiSync 0x0f` -> `CDC 0x8c` |
| `KUiOfflineTrade` open/close | `z_unpacked.exe` | `0x006b9a10` / `0x006b8b50` | `OpenWindow` / `CloseWindow` |
| `KUiOfflineTrade` layout | `z_unpacked.exe` | `0x008920bc` | `\ui\第三版\提交物品框_小.ini` |
| `KUiOfflineTrade` ops | `z_unpacked.exe` | `0x006b8bae`, `0x006b91cb`, `0x006b92ac`, `0x006b9a8a` | `OperationRequest(0x37, item_id_or_0, sub: 0=close/init, 1=add, 2=remove)` |
| Offline trade server | `SO2GameSvrD_unpacked.bin` | `0x00432023` | `KPlayerOfflineTrade::dwOfflineTradeScriptID` |
| Offline trade Lua | `SO2GameSvrD_unpacked.bin` | `0x01363f01..0x0154d112` | `ListOfflineTradeItem` / `AddOfflineTradeItem` / `GetOfflineTradeItem` / `Want2AddOfflineTradeItem` |
| Auction House absence | All 28 client DLLs/EXEs + `z_unpacked.exe` + `SO2GameSvrD_unpacked.bin` | N/A (0 hits ASCII + UTF-16LE) | No `auction` / `auctionpad` / `KUiAuction` |

### 2.2 Cross-Task Ownership Boundaries

- **Already tasked elsewhere:**
  - `TASK-14-11` (`R-04`): F4 `BtnHelp` & Ext-Bag `BtnPrevPage`/`BtnNextPage`/`BtnHelp`.
  - `TASK-14-12` (`R-07`): `EquipRecycleTable` / `can_split` tooltip plumbing.
  - `TASK-15-34` (`R-05A`): `0x4A58_352B` hash collision in `npc_dialog_panel.rs` (not `equip_shop_panel.rs`).
  - `TASK-16-07` (`R-03`): `0x008fbba0` `Open(...)` parsing / `S2C 0x28/08` DoScript routing.
- **New tasks created by `R-08B`:**
  - `TASK-14-15` (`FEAT-14`): Wire Storage split (`KUiTradeConfirmSeparate`), F4 `BtnSeparateItem`, `KUiItemLockOp` (`C2S 0x54` ops `0x02..0x0b`), and permission fields (`player_state_ae` / `item_flag_c00`).
  - `TASK-15-40-01` (`FEAT-15`): Replace `EquipShop` synthetic overlay with native `\ui\第三版\黑店.ini` (`0x6d50_8f6f`) bindings.
  - `TASK-15-40-02` (`FEAT-15`): Implement `KUiOfflineTrade` (`OpenUiSync 0x0f`, `提交物品框_小.ini` `0xdd76_7221`) & `C2S 0x26` (`0x39`/`0x3a`) wiring.
  - `TASK-16-08-01` (`FEAT-16`): Wire merchant coin purchases (`validate_buy_with_coin`) & buy modal Xu/Coin toggle.
  - `TASK-16-08-02` (`FEAT-16`): Wire live repair price estimation, `JudgeBtn` identify mode (`C2S 0x2d`) & shop `BtnHelp`.
  - `TASK-17-11-01` (`FEAT-17`): Wire Trade Yinpiao extra currency & `KUiTrade` `BtnHelp` (carry placeholders remain hidden).
  - `TASK-17-11-02` (`FEAT-17`): Enable Stall message/help controls (`BtnViewMessage`/`BtnLeftMessage`/`BtnHelp`).
- **Refuted:** Auction House (`auctionpad.ini`) -> no task.

---

## Addendum (2026-12-25) — `TASK-15-40` PAK/INI & `KUiOfflineTrade` Wire Verification

Direct verification against `D:\Games\Volam\Client-2021-Offline-Original\data\ui.pak` (via `pak_hash_audit` and NRV2B extraction) and `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`objdump -d -M intel`) surfaced four factual corrections for Claim 3, Claim 9, and §2.1:

1. **`KUiOfflineTrade` PAK hash vs string VA:** `0x008920bc` is the `z_unpacked.exe` VA of the relative filename `"提交物品框_小.ini"` (used by `KUiOfflineTrade::LoadScheme` at `0x006b932c` with `"%s\\%s"`), **not** a PAK hash (`pak_hash_audit` reports `0x008920bc missing`). The real `ui.pak` hash for `\ui\第三版\提交物品框_小.ini` is **`0xdd76_7221`** (`ui.pak`, offset `500973`, uncompressed `2879` bytes).
2. **`OperationRequest(0x37, ...)` wire protocol & `sub` VA mapping:** `0x37` is client-internal `KCoreShell::OperationRequest` (`0x0040ae60` jump table `0x0040c394[(0x37-2)*4] -> 0x0040bf92`), **not** `C2S 0x37` (which is 3-byte `TradeGetItem`). On the wire, `0x0040bf92` calls `0x0050bd80` to send 6-byte **`C2S 0x26` (`Notify`)** `[0x26, sub_cmd: u8, dw_param: u32 LE]`:
   - `sub = 0` (`uParam = 0`, `0x006b8bae`, `0x006b9a8a`): local-only reset (`player+0x11eac` via `0x4bac10` and `KItemList` room `0x13` via `0x500e00`); sends **no** C2S packet.
   - `sub = 1` (`0x006b92ac`, not `0x006b91cb`): sends `C2S 0x26` sub-cmd **`0x39`** + `u32 item_id` (`0x0040bfdc`).
   - `sub = 2` (`0x006b91cb`, not `0x006b92ac`): validates item (not already in offline-trade list, room 2 check) and sends `C2S 0x26` sub-cmd **`0x3a`** + `u32 item_id` (`0x0040c08c`).
3. **`\ui\第三版\提交物品框_小.ini` (`0xdd76_7221`) full widget set & overlaps:** `LoadScheme` (`0x006b9320..0x006b9540`) loads **12 child widgets** plus `[Msg]` config strings (`Overflow`/`EmptySet`, not a widget): the 10 listed in Claim 9 plus `TxtPageIndexBkImg` (`WndImage`, `29,94,39,15`) and `StoreBoxLock` (`WndText`, `23,47,180,28`, declared after `ItemBox` and overlapping all 5 `ItemBox` cells `(0,0)..(4,0)` — must be hidden when unlocked). `BtnLock` and `BtnUnLock` share identical rect `(102,91,47,19)` (mutually exclusive). All 10 Claim 9 widgets omit `._WndType` in the INI (`WndWindow` default) and require explicit class binding; `BtnConfirm`/`BtnLock`/`BtnUnLock` read `$Label`.
4. **`\ui\第三版\黑店.ini` (`0x6d50_8f6f`) widget names & controls:** Top-level widgets use camelCase (`txtTitle`, `btnClose`, `btnHelp`, `btnLimitRoute`, `txtLimitRoute`, `txtTips1`, `txtTips2`, `imgBkg`, `listData`). The INI has no `BtnPrevPage`/`BtnNextPage`/`BtnExchange`/`BtnDecrease`/`BtnIncrease`; it uses a scrollable `listData` (`listData_ElemInfo`, `listData_scrollList`, `listData_btnUp`, `listData_btnDown`, `listData_listExchangeMode` dropdown, double-click exchange). `[listData_Color]` and `[StringTable]` are config sections, not widgets.

---

## Addendum (2026-12-25) — `TASK-16-08` Merchant UI INIs, `item_setting.ini` & `JudgeBtn` Verification

Direct verification against `D:\Games\Volam\Client-2021-Offline-Original\data\{ui.pak,settings_c.pak}` (via `pak_hash_audit` and NRV2B `0x20` extraction) and `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`objdump -d -M intel`) surfaced four factual corrections for Claim 1, Claim 2, and §2.1:

1. **`JudgeBtn` VA & toggle-mode interaction (`z_unpacked.exe`):** `0x006fb519` (`push 0x00895ac8` `"JudgeBtn"`) is `KUiShop::LoadScheme` (INI widget init), **not** the click handler. The actual `JudgeBtn` (`esi+0x9e8`) click handler in `KUiShop::WndProc` is **`0x006fadd5..0x006fae47`**: `JudgeBtn` (`CheckBox=1`) is a cursor-mode toggle mutually exclusive with `BuyBtn` (`0x8`), `SellBtn` (`0x4`), and `RepairBtn` (`0x10`). Toggling ON unchecks Buy/Sell/Repair and sets `g_UiBase` status to **`0x200`** (`UIS_S_TRADE_IDENTIFY`, `0x006fae11: push 0x200; call 0x62db20`); toggling OFF resets status to **`0x2`** (`UIS_S_TRADE_NPC`, `0x006fae38`). Clicking `JudgeBtn` itself does **not** send `C2S 0x2d`; it switches into Identify mode so clicking an item in the bag dispatches `C2S 0x2d` (`IdentifyItem`).
2. **`BtnHelp` INI script (`ui.pak` `0x8bffef9a`):** `[BtnHelp]` (`_WndType=WndButton`, `185,5,17,17`, `CheckBox=1`) in `npc买卖界面.ini` (`0x8bffef9a`, 3418 B) is not dispatched in `KUiShop::WndProc`; it declares **`Script=Open("help", "Giao dịch với NPC")`** (TCVN3) directly in the INI.
3. **`\settings\item\item_setting.ini` (`settings_c.pak` `0xdec1000d`, offset `10065460`, 402 B, NRV2B `0x20`, non-AES, GBK):** `[Repair]` keys (`NoDecRepair=2,1,148,1`, `IncRepair=2,1,149,1`, `IncRepair_1=2,0,1064,2`, `DestroyRepair=2,1,533,1`, `WaveRate=10`) are **consumable item tuples `(genre, detail, particular, count)` and boost fluctuation % for special repair modes (`C2S 0x26` sub `0x10`/`0x11`/`0x12`)**, **not** silver price multipliers for `KItem::GetRepairPrice` (`estimate_repair_price`).
4. **Buy modal (`ui.pak` `0xcbdbe826`, 3205 B) coin vs copper widgets & overlaps:** `[TxtCoin]` (`107,44,13,0`, `$Text=99`, next to `[ImgCopper]` `94,45,12,12` `t铜币.spr`) is the **Copper** denomination field, **not** Xu/Coin. Coin/Xu (`entry.coin > 0`) uses `[ImgMoneySY]` (untyped `WndWindow`, `8,40,21,14`, `\UImage\表情符等\碎银.spr`, overlapping `[ImgGold]` `8,44,21,14`) and `[TxtMoneySY]` (`WndText`, `31,44,60,0`, overlapping `[TxtGold]` `30,44,31,0`, `[ImgSliver]` `62,45,19,12`, and `[TxtSilver]` `79,44,13,0`). Silver (`Gold`/`Silver`/`Copper`) and Coin (`MoneySY`) rows are mutually exclusive and must be toggled per `entry.coin > 0`.

## Addendum (2026-12-28) — TASK-14-15-02: ItemLockOp sender API substitution

- **Decision:** Use `GameSessionParityExt::queue_client_packet(ClientPacket::ItemLockOp(Box::new(pkt)))` in the `KUiItemLockOp` modal handlers instead of the deleted `GameSessionParityExt::send_item_lock_op` anchor.
- **Alternatives considered:** (1) reintroduce a `send_item_lock_op` helper in `jx2-app`; (2) call the existing `queue_client_packet` API directly.
- **Rationale:** `TASK-05-20-03` (`4474995a`) deleted `send_item_lock_op` when pruning duplicate `GameSession` wrappers; its body was exactly `self.queue_client_packet(ClientPacket::ItemLockOp(Box::new(pkt)))`, so calling it directly is behavior-identical and respects `Do NOT touch: crates/jx2-app/**`. `GameSessionParityExt` and `ClientPacket` are already imported in `crates/jx2-screens/src/host.rs`, and the call matches existing `jx2-screens` callers (e.g. `host/arena.rs:556`).

## Addendum (2026-12-28) — TASK-14-15-02: Baseline sibling-test exceptions

- **Decision:** Accept 5 pre-existing sibling-gate failures as documented baseline exceptions (reproduced identically on clean `main` `9e225683`), with direct `BtnUnlock`/`BtnClose` regression checks in `crates/jx2-screens/tests/item_lock_op_modal_tests.rs` compensating for the skipped `pak_skin_atlas_tests` F4 block.
- **Alternatives considered:** (1) fix the unrelated baseline regressions inside `TASK-14-15-02`; (2) accept as documented exceptions with compensating coverage.
- **Rationale:** `item_screens_tests` equipment right-click (`:1810`), `pak_skin_atlas_tests` `SelRole` roots (`:1051`), F3 `BtnClose` (`:2189`), Minimap `btnWorldMap` (`:3173`), and Chat `ChatRoom_Up` (`:4155`) are pre-existing `main` failures outside this task's diff (the first two were already accepted in `TASK-14-11-02`); `legacy_scr03_04_05` aborts at `:2189` before reaching the F4 lock-selector block. Fixing them here violates single-task scope. The 3 newer `main` click regressions (`:2189`, `:3173`, `:4155`) need separate tracking before Feature Review / full workspace gate.

## Addendum (2026-12-28) — TASK-14-15-02 execution targets

- The approved per-task branch is `feat/TASK-14-15-02`, created from `main`. This supersedes the historical feature branch in the task preflight.
- `cargo metadata --format-version 1 --no-deps` and `crates/jx2-screens/Cargo.toml` identify `jx2-client` as a binary of package `jx2-screens`. Cargo rejected the package selector `-p jx2-client`. Use `cargo check -p jx2-screens --bin jx2-client` for this gate.

## 2026-12-28 Addendum — TASK-16-08-01: Exhaustive `CoinShopError` match in `GameSession::shop_buy` & client check package

- **Decision:** In `GameSession::shop_buy` (`crates/jx2-app/src/game_session.rs`), handle `CoinShopError::Expired | CoinShopError::InsufficientYinpiao` with `unreachable!("IBShop-only CoinShopError variant cannot be returned by MerchantShopState::validate_buy_with_coin")` (merchant validation in `crates/jx2-app/src/shop.rs:508-540` never returns those two IBShop-only variants), and run the client check gate via `cargo check -p jx2-screens --bin jx2-client` (since `-p jx2-client` is a binary target, not a Cargo package).
- **Alternatives considered:** (1) add extra `ShopError` variants for IBShop errors (out of scope; `ShopError` is for merchant shop operations); (2) silently map them to `ShopError::NotOpen` or `ShopError::CoinCurrencyUnsupported` (misleading error message); (3) make `ShopError` carry `#[from] CoinShopError` (breaking `ShopError` API and existing merchant error strings).
- **Rationale:** Keeps `ShopError` minimal per Step 1 while enforcing an explicit exhaustive match over `CoinShopError` with zero silent misclassification.

## Addendum (2026-12-28) — TASK-16-08-02: Live `LEGACY_HELPER_HASH` & Repair Quote Fixture Anchors

- **Live Help panel hash after `TASK-15-34-03` (`75462d15`):** The synthetic `HELP_PANEL_HASH = 0x4A58_3731` in `crates/jx2-screens/src/host/help.rs` was removed by `TASK-15-34-03`. `HelpUiState::handle_ui_action(UiAction::RunScript("Open([[help]])"))` -> `HelpUiState::handle_open_target(OpenTarget::Help, "help", ctx)` opens `LEGACY_HELPER_HASH = 0xba19_49a7` (`\ui\第三版\简单帮助界面.ini`, loaded from `update_c.pak` / `ui.pak` when `pak_source` is `Some`). When `ScreenHost::with_login` runs without legacy PAKs (`pak_source: None`), `0xba19_49a7` is not registered in `shell.loader()`, so `open_preferred_world_screen` returns `None` while `ShopClickOutcome::OpenHelp` dispatch still succeeds. Accordingly, the legacy `BtnHelp` -> `0xba19_49a7` open assertion lives in the PAK-backed `economy_legacy_skin_tests.rs`, while the synthetic loopback test (`shop_screen_tests.rs`) exercises `"HELP"` dispatch via `ShopClickOutcome::OpenHelp` -> `dispatch_ui_action` without asserting removed hash `0x4A58_3731` (matching `TASK-14-15-01` precedent).
- **Repair quote fixture `max_lingqi`:** `S2cItemSync::new` defaults `max_lingqi` to `1` (wire `fields[0x20..=0x21]`). `estimate_item_repair_price` reads `max_lingqi` from `ItemInstance.details.fields[0x20..=0x21]` (`1` adds `cost / 60`), whereas scalar `estimate_repair_price(..., max_lingqi = 0, ...)` omits it; loopback expected text must compute `estimate_item_repair_price(item, session.item_catalog())` on the synced bag `ItemInstance` (or set `S2cItemSync::max_lingqi = 0`).
- **`jx2-client` check selector:** `jx2-client` is a binary target of package `jx2-screens` (Cargo package `jx2-client` does not exist). Use `cargo check -p jx2-screens --bin jx2-client` alongside/instead of `cargo check -p jx2-client`.

