# Evidence: IBShop ("Ngự Các") End-to-End Parity (`R-01` / `U-GAP-1`)

- **Client Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Server Binary:** `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin` — SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`
- **Unpacked DLLs Audited (0 IBShop hits, ASCII + UTF-16LE):** `Shiina.dll`, `represent3.dll`, `Engine.dll`, `LuaLibDll.dll`, `sound.dll`
- **PAK Archives Audited:** All 15 PAKs in `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` (`ui.pak`, `shiina.pak`, `update_c.pak` carry IBShop INIs & tables)
- **Date:** 2026-12-16
- **Confidence:** **Observed** for all client/server VAs, wire layouts, PAK hashes, and Rust code anchors; **Derived** for `KUiIbMainButton` blocking-screen equivalence in Rust; **Explicit Unknowns** recorded in §6 (`U-IB-1`, `U-IB-2`).
- **Reproduce:**
  - Client C2S/S2C & CoreShell: `objdump -D -M intel -b binary -m i386 --adjust-vma=0x400000 --start-address=0x5083d0 --stop-address=0x508495 z_unpacked.exe`; `--start-address=0x4e3e40 --stop-address=0x4e3eb8`; `--start-address=0x486af0 --stop-address=0x4870e0`; `--start-address=0x509c72 --stop-address=0x509e27`
  - Client UI: `--start-address=0x66c0c0 --stop-address=0x670900` (`KUiIbMainButton` / `KUiIbFrame`); `--start-address=0x755000 --stop-address=0x759e00` (`KUiResultPad` / `KUiIbOtherTypePad` / `KUiSilverPad` / `KUiNavigationPad`); `--start-address=0x6bec00 --stop-address=0x6bf600` (`KUiIbPreview`); `--start-address=0x78abd0 --stop-address=0x78ac60` (`KUiPersonInfo` refutation)
  - Server IBShop & currency: `objdump -D -M intel -b binary -m i386:x86-64 --adjust-vma=0x400000 --start-address=0x97a55c --stop-address=0x97ad4a SO2GameSvrD_unpacked.bin`; `--start-address=0x97ad4a --stop-address=0x97b400`; `--start-address=0x663f6e --stop-address=0x664100`; `--start-address=0x666012 --stop-address=0x666072`; `--start-address=0x53107e --stop-address=0x5311c0`
- **Used by:** TASK-05-14-01, TASK-05-14-02, TASK-05-14-03, TASK-14-09, TASK-14-10, TASK-15-25, TASK-15-26-01, TASK-15-26-02, TASK-22-102A, TASK-22-102B, TASK-22-102C

---

## 1. Per-Claim Validation Summary (`R-01`)

| Claim | Verdict | Observed Anchors |
| :---: | :--- | :--- |
| **1** | **Confirmed** | `crates/jx2-screens/src/host.rs:1637-1658` (`ensure_quickbar_open`) spawns 8 persistent HUDs and never spawns `LEGACY_IB_MAIN_BUTTON_HASH` (`0xafbd_6ec0`); `crates/jx2-screens/src/host/ib_shop.rs:108,324` only loads/recognizes it. Legacy `z_unpacked.exe 0x00623388` calls `KUiIbMainButton::OpenWindow` (`0x0066d490`, ctor `0x0066c4b0`, VT `0x0088e04c`) at world entry. |
| **2** | **Confirmed** (nuance on `equipshop`) | `ib_shop.rs:152` opens `LEGACY_IB_OTHER_TYPE_HASH` (`0x17d5_67eb`) instead of `LEGACY_IB_FRAME_HASH` (`0x7049_267f`), never opens `IB_NAV` (`0xe5a4_fab7`) or `IB_PREVIEW` (`0xe497_f5d8`), unconditionally paints synthetic overlay (`515-616`), implements no `on_parity_s2c`, and rejects `Open("equipshop")` at `358`. **Nuance:** `script_bridge.rs:239` erroneously aliases `"equipshop"` to `OpenTarget::IbShop`; in legacy `z_unpacked.exe 0x0064ba26`, `Open([[EquipShop]], id, title)` opens `KUiEquipShop` (`0x006652a0`, `S2C 0x7a`, `R-08B`), NOT IBShop. Legacy Lua `Open(...)` has no `"ibshop"` target. |
| **3** | **Confirmed** (+2 critical protocol bugs) | `crates/jx2-app/src/shop.rs:1194-1199` (not `jx2-screens/src/host/shop.rs`) hand-builds `C2S 0x55 sub 0x00` with `param2 = count` and checks bag coin `(2,1,198)` at `1187-1188`. Legacy client/server prove: (a) `param2` is `expected_price` (`== WantItem1Count`), NOT `quantity` — client sends 1 packet per unit; (b) `159/159` shipped `ib.txt` rows have `WantItem1Type = 10` (Account Gold Coin / IB Xu synced via `S2C 0x34` tags `0x59`/`0x5a`), NOT bag item `(2,1,198)`. All 10 `C2S 0x55` subs (`0x00..=0x09`) mapped in §2.6 (`0x02, 0x04..=0x09` are non-IBShop -> `R-06B`). |
| **4** | **Confirmed** (scope clarified) | `crates/jx2-item/src/shop_catalog.rs:420,504` (not `jx2-screens/src/shop_catalog.rs`) loads `\settings\vip_card.txt` (12 zodiac cards, 30 days) into `IbShopCatalog::vip_cards` with 0 production callers. In `z_unpacked.exe`, `KVipCardConfig` (`0x00443e10..0x00444350`, `KPlayer+0x151a8`, task `0xca4` = `3236`) is **not** part of `KUiIbFrame`; it is evaluated solely by `KActivityCondition::Check` (`0x00429460` at `0x00429611..0x00429656`) for Lua `ActCheckCondition` (`0x0057fe20`) and CoreShell (`0x004146bf`). IBShop VIP display uses separate tasks `0xc3f` (`3135`) and `0xc40` (`3136`). |
| **5** | **Partially Confirmed** (`KUiPersonInfo` **Refuted**) | 6 IBShop sub-windows/layouts are confirmed absent from Rust and **present** in `ui.pak`: `IB_信息分页.ini` (`0x7049267f`), `IB_导航.ini` (`0xe5a4fab7`), `IB_其他类型.ini` (`0x17d567eb`), `IB_试衣间.ini` (`0xe497f5d8`), `IB_交易结果.ini` (`0x0af7e814`), `IB_碎银.ini` (`0x8a8b42ee`), plus `IB_主界面按钮.ini` (`0xafbd6ec0`, `update_c.pak` overrides `ui.pak`). **`KUiPersonInfo` (`VT 0x0089eec4`, `0x0078abd0`) is REFUTED as IBShop:** it loads `"XvX-各种排名.ini"` (`0x0089eea0`, XvX PvP Ranking). |

---

## 2. `U-GAP-1` Resolved: End-to-End IBShop Wire Protocol & Server Rules

### 2.1 Dynamic Catalog Sync (Server-Authoritative, Not Local `ib.txt`)
In `z_unpacked.exe`, the local `\settings\item\ib.txt` / `\settings\item\ibsort.ini` loader (`0x00484850`) has **0 callers** (confirmed via full `.text` E8 call scan). The live client populates `g_IbData` (`0x009be618`) dynamically from the GameServer:

1. **Request Sort/Category List — `C2S 0x26` sub `0x23`** (6 bytes fixed):
   - Client: `GetGameData(0x4e)` (`0x0041174d..0x00411765`) -> `0x00486ad0` -> `0x0050bd80(0x23, 0)` sends `[0x26, 0x23, 0x00, 0x00, 0x00, 0x00]`.
   - Server: `SO2GameSvrD 0x00666050 -> 0x0097a55c` replies with **`S2C 0x74`**.
2. **Sort/Category List Response — `S2C 0x74`** (variable `u32` at `+0x01`, `total_len = payload_len + 1`, currently `S2cOpcode::Unverified0x74` in `crates/jx2-protocol/src/opcode.rs:714,895`):
   - Client handler: `KProtocolProcess[0x74]` (`+0x1d0`, `0x004e3e80`) -> `0x00486af0(g_IbData, pkt)` -> emits `CDC 0x74 (pkt[5] = sort_count, 0)`.
   - Wire layout (`SO2GameSvrD 0x0097a55c..0x0097a724`, max 2000 bytes `0x7d0`):
     - `+0x00`: `u8 opcode = 0x74`
     - `+0x01..+0x05`: `u32 len_le` (`total_size - 1`)
     - `+0x05`: `u8 sort_count`
     - `+0x06..`: `sort_count` packed variable records:
       - `+0x00`: `u8 entry_len` (`7 + strlen(name) + strlen(desc)`)
       - `+0x01..+0x05`: `u32 page_count_le`
       - `+0x05..`: NUL-terminated GBK `name`, immediately followed by NUL-terminated GBK `desc`
3. **Request Page Items — `C2S 0x26` sub `0x21`** (6 bytes fixed):
   - Client: `OperationRequest(0x7a, (sort<<16)|(page<<8)|pos, &out)` (`0x0041a3c0..0x0041a3f4`) checks page loaded flag (`0x005394e0`); if unloaded, marks requested (`0x00539500(1)`) and calls `0x00508440(sort, page)` sending `[0x26, 0x21, u8 sort, u8 page, 0x00, 0x00]`.
   - Server: `SO2GameSvrD 0x00666012 -> 0x0097a726(ib_mgr, player, sort, page)` replies with **`S2C 0x71`**.
4. **Page Items Response — `S2C 0x71`** (variable `u32` at `+0x01`, `total_len = payload_len + 1`, currently `S2cOpcode::Unverified0x71` in `crates/jx2-protocol/src/opcode.rs:711,885`):
   - Client handler: `KProtocolProcess[0x71]` (`+0x1c4`, `0x004e3e40`) -> `0x00486ce0(g_IbData, pkt)` -> emits `CDC 0x73 (pkt[8] = sort, pkt[7] = page)` -> `0x006347ca..0x0063481d` refreshes active pad and calls `KUiIbFrame::OnUpdateData(sort, page)` (`0x0066ddf0`) to prune/reconcile cart entries.
   - Wire layout (`SO2GameSvrD 0x0097a726..0x0097ad49`, max 2000 bytes `0x7d0`):
     - `+0x00`: `u8 opcode = 0x71`
     - `+0x01..+0x05`: `u32 len_le` (`total_size - 1`)
     - `+0x05`: `u8 is_append` (`0` = clear page node via `0x005397e0` before inserting; non-zero = append)
     - `+0x06`: `u8 record_count`
     - `+0x07`: `u8 page`
     - `+0x08`: `u8 sort`
     - `+0x09..`: `record_count` variable records (advance pointer by `rec[0]`):
       - **Item Header (`rec[2] == 0x03`, `rec[1] == 0`, `rec_len = 0x1d + strlen(name) + strlen(desc)`):** starts a new item slot (`pos += 1`); `rec[3]` = `label_type` (`u8`), `rec[4]` = `flag_b` (`u8`), `+0x13..` = NUL-terminated GBK `name` + NUL-terminated GBK `desc`.
       - **Want/Give Component (`rec[2] in 6..=10`, `rec_len = 0x1c` = 28 bytes; `rec[1] == 1` = Want cost, `rec[1] == 0` = Give grant; server normalizes internal type `11` to `6` on wire at `0x0097aa2a`/`0x0097ab8f`):**
         - If `rec[2] == 6` (item): `+0x03`: `u8 g`, `+0x04`: `u8 d`, `+0x05`: `u16 p_le`, `+0x07`: `u32 count_le`, `+0x0b`: `u32 param_or_bind_le` (`0xed3750`), `+0x0f`: `u32 time_limit_le` (`0xed377a`), `+0x13`: `u8 0`, `+0x14`: `u32 exp_mul_le` (`0xed37bc`), `+0x18`: `u32 jinjuan_mul_le` (`0xed37e6`). (On Want records `+0x0b..+0x1b` are unused.)
         - If `rec[2] in 7..=10` (currency): `+0x03..+0x07`: `0`, `+0x07`: `u32 count_le`.

### 2.2 Checkout Request — `C2S 0x55` sub `0x00` (10 bytes fixed)
- **Client sender:** `KUiIbFrame::OnConfirm` (`0x006703f1..0x00670449`) -> `OperationRequest(0x7e, (sort<<16)|(page<<8)|pos, expected_price)` (`0x0041af0f..0x0041afd3`) -> `0x005083d0(sort, page, pos, expected_price)`:
  ```text
  +0x00: u8  0x55 (C2S_NotifyBig)
  +0x01: u8  0x00 (SUB_IB_SHOP_BUY)
  +0x02: u8  sort
  +0x03: u8  page
  +0x04: u16 pos_le      (0-based item index within (sort, page))
  +0x06: u32 expected_price_le  <-- MUST equal server WantItem1Count!
  ```
- **Per-unit loop (Critical Rust Bug #1):** `KUiIbFrame::OnConfirm` (`0x006703f1..0x00670449`) iterates `0..buy_count` and sends **one `C2S 0x55 sub 0x00` packet per unit**, passing `[cart_entry+0x258]` (`expected_price`) in `param2`. `crates/jx2-app/src/shop.rs:1194-1199` currently sends a single packet with `param2 = count`.
- **Server handler (`SO2GameSvrD 0x00663f6e..0x006640c2 -> 0x0097ad4a..0x0097b400`):**
  - If `[player+0x2d8] == 1` (previous async Relay IB buy in flight), queues packet into `[player+0x2e0]` (`0x00664067..0x006640c2`) and drains on Relay completion.
  - At `0x0097b216`, validates `expected_price == WantItem1Count` for `WantItem1Type == 6` (Coin) or `WantItem1Type == 10` (Account Gold Coin). **Mismatch causes silent rejection (`return 0`).**
  - For `WantItem1Type == 10`, deducts Account Gold Coin via Relay S2S `0x00/0x4c` (`0x00650924`, 102B), receives async Relay callback (`0x00678d8a..0x00679745`), grants `KItem` (`S2C 0x31`), updates `[player+0x6828]` -> syncs via `S2C 0x34` tags `0x59`/`0x5a`, and sends result chat/system message (`S2C 0x28`/`S2C 0x66`).

### 2.3 Currencies (`WantItemType 6..=10`) & `S2C 0x34` Balance Sync (Critical Rust Bug #2)
- Shipped `shiina.pak:\settings\item\ib.txt` (`0xbcf2b2c0`, 15,844 B, **159 product rows**): **159/159 rows** use `GiveItem1Type = 6` and **`WantItem1Type = 10`** (empty Want GDP). `shiina.pak:\settings\item\coin.txt` (`0x2dd8d6e7`, 24 B) defines bag Coin item GDP `(2, 1, 198)`, used only when `WantItemType == 6` matches `(2, 1, 198)`.
- `crates/jx2-app/src/shop.rs:1187-1188` erroneously checks bag item `(2, 1, 198)` instead of synced Account Gold Coin for `WantItem1Type == 10`.

| `WantItemType` | Currency | Server Storage (`SO2GameSvrD`) | Client Storage & Sync (`z_unpacked.exe`) | Rust Current Status (`crates/jx2-world/src/sync.rs:880`) |
| :---: | :--- | :--- | :--- | :--- |
| `6` | Bag Item (incl. Coin `2,1,198`) | `ROOM_BAG` item stack | `KItemList` (`0x004ffcd0`, `room=2`) | Supported via `InventoryState` |
| `7` | Bag Silver (`Lượng`) | `ROOM_BAG` money | `KItemList::GetMoney(2)` (`0x004227a0`), `S2C 0x32/0x02` | Supported via `InventoryState::bag_silver` |
| `8` | Little Yinpiao (`Ngân phiếu nhỏ`) | `[player+0x871e8]` + `[+0x871ec]` (`0x004e2bba(0)`, `0x004e31ee(0, n)`) | `[player+0x6684]` (`GetGameData(0x4b)`, `0x0048af30(0)`) | Missing; see `U-IB-1` (§6) |
| `9` | Big Yinpiao (`Ngân phiếu lớn`) | `[player+0x871f0]` + `[+0x871f4]` (`0x004e2bba(1)`, `0x004e31ee(1, n)`) | `[player+0x6688]` (`GetGameData(0x4c)`, `0x0048af30(1)`) | Missing; see `U-IB-1` (§6) |
| **`10`** | **Account Gold Coin (`IB Xu`)** | **`[player+0x6828]`** (`0x0053107e..0x00531116`), Relay `0x00/0x4c` | **`[player+0x65e4]`**, **`S2C 0x34` tag `0x59` (lo16, `0x00509c72`) & `0x5a` (hi16, `0x00509cd2`)** | **Dropped into unread synthetic attr `0x1_0000 + tag`** |
| *(aux)* | `CollectionCoin` | `[player+0x682c]` (`0x00531116..0x005311c0`, `0x004e291a`, log `0x1363698`) | `Get/SetCollectionCoin` (`0x0048ad70`/`0x0048ad90`), **`S2C 0x34` tag `0x5b` (lo16, `0x00509d35`) & `0x5c` (hi16, `0x00509daf`)** | **Dropped into unread synthetic attr `0x1_0000 + tag`** |

### 2.4 `TimeLimit` and `DayLimit` Enforcement
Observed in `SO2GameSvrD` (`0x00977626..0x00977784`, `0x0097999c..0x009799c4`, `0x0097af42..0x0097afa8`, `0x009791e4..0x009792ab`):
- `TimeLimit` column in `ib.txt`: integer **days**; converted to seconds as `TimeLimit * 86400` (`imul eax, 0x15180`).
- `DayLimit` column in `ib.txt`: `"YYYY,MM,DD"` date string parsed into local `00:00:00` Unix timestamp via `mktime`.
- **Availability gate (`0x0097af42..0x0097afa8`):** if `DayLimit > 0`, purchase is rejected unless `DayLimit > now + 1800` (`0x708` = 30-minute safety buffer).
- **Granted item expiry (`[item+0x550]`):** `min(now + TimeLimit * 86400, DayLimit)` when both `> 0`, otherwise whichever single limit is `> 0` (0 = permanent).

### 2.5 Server-Triggered IBShop Open — `S2C 0x32` sub `0x24`
- `KProtocolProcess[0x32]` (`+0xc8`, `0x004e7850`) switches on `pkt[1]` (`0x00..=0x51`) via jump table `0x004e9594`.
- Case **`0x24`** (`(0x4e9624 - 0x4e9594)/4 = 0x24`, VA `0x004e8545`) emits **`CDC 0x72 (0, 0)`**.
- UI dispatcher (`0x00634836`) calls `CanOpenIbShop()` (`0x0066c0c0`); if non-zero, calls `KUiIbFrame::OpenWindow(0x64)` (`0x0066fd00`, opening Navigation tab).

### 2.6 Complete `C2S 0x55` (`C2S_NotifyBig`) Sub-Opcode Map (`SO2GameSvrD 0x013aa9d4`)
Confirms **only `sub 0x00`** belongs to IBShop; subs `0x02` and `0x04..=0x09` are out of scope for `R-01` (owned by `R-06B`):
- `0x00`: IBShop Buy (`0x00663f6e -> 0x0097ad4a`) — **R-01**
- `0x01`: NPC `Say` option select — implemented (`C2sNotifyBig::say_select`)
- `0x02`: Item transform (`0x00b2f2f8`) — `R-06B`
- `0x03`: `KUiEquipShop` exchange (`0x00664225`) — implemented (`C2sNotifyBig::equip_shop_exchange`)
- `0x04`: Player subsystem `+0x91158` (`0x00b8d760`) — `R-06B`
- `0x05`: Client task modify — `R-06B`
- `0x06`: Daily Register Award — `R-06B`
- `0x07`: CommonEnhance — `R-06B`
- `0x08`: InviteCode Award — `R-06B`
- `0x09`: MonthlyGoals Award — `R-06B`

---

## 3. Legacy IBShop UI Inventory, PAK Hashes & Widget Bindings

All 7 IBShop INIs are present in `data/*.pak` (`g_FileNameHash` verified byte-exact against `crates/jx2-vfs/src/hash.rs`):

| Legacy Class | VTable VA | PAK INI Path | 32-bit Hash | PAK Source & Size | Root & Key Widgets / Behavior |
| :--- | :---: | :--- | :---: | :--- | :--- |
| `KUiIbMainButton` | `0x0088e04c` | `\ui\第三版\IB_主界面按钮.ini` | `0xafbd6ec0` | `update_c.pak` (887 B; overrides `ui.pak`/`shiina.pak` 913 B) | `[Main]` (`Left=575, Top=3, 66x60, AutoAglin=1, XAglinType=1, YAglinType=0`); `BtnOpen` (`$Tip="Ngự các"`), `BtnLockStore` (`CheckBox=1`), `BtnNewServ` (`Hide=1`), `txtLockRemainTime`. Opened at world entry `0x00623388 -> 0x0066d490`. |
| `KUiIbFrame` | `0x0088e1e4` | `\ui\第三版\IB_信息分页.ini` | `0x7049267f` | `ui.pak` (6,738 B) | **`[MainHead]`** / `[MainHead_01]` root (same `MainHead` normalization pattern as `jx2-ui/src/item_screen.rs:249,462`). Top tabs (`BtnInfoPad`, `BtnCurPay`, `BtnLastPay`, `BtnClose`), VIP labels (`TxtVipLevel`, `TxtVipExp` + `[VipLevelToExp]` `VIP_1=30000..VIP_5=300000000`), child pad host. |
| `KUiNavigationPad` | `0x0089bc64` | `\ui\第三版\IB_导航.ini` | `0xe5a4fab7` | `ui.pak` (1,073 B) | `[Main]`; default tab (`0x64`) category showcase (`txtCaption`, `BtnShop`, `shop_icon_%d`, `Conversion`, `BtnHalo`, `RoleButton`/`ButtonName%d` from `\ui\Common\role_resource.ini`). |
| `KUiIbOtherTypePad` | `0x0089ba0c` | `\ui\第三版\IB_其他类型.ini` | `0x17d567eb` | `ui.pak` (3,897 B) | `[Main]`; Sort `1..N` paginated item grid & CurPay/LastPay view (`txtCaption`, `BtnPreviousPage`, `BtnNextPage`, `imgPage`, `txtPage`, `ImgBig`, `ImgSmall`, `ItemName`, `NoItemMsg`, `BigExpMp`, `BigJJMp`, `txtPriceBefore`, `txtPriceNow`, `imgTrade`, `ItemImg`, `txtItemType`, `txtPrice`, `btnInsCount`, `btnDecCount`, `editSrcCount`, `txtDesCount`, `txtExpMp`, `txtJJMp`). |
| `KUiSilverPad` | `0x0089bb6c` | `\ui\第三版\IB_碎银.ini` | `0x8a8b42ee` | `ui.pak` (6,282 B) | `[Main]`; Sort `0` ("Đại Tống Ngân Trang") Yinpiao/Silver exchange pad (`txtCaption`, `ImgSmall`, `ItemName`, `txtResult`, `imgBg_%02d`, `imgTrade_%02d`, `txtItem_%02d`, `txtItemInfo_%02d`, `txtDecCount_%02d`, `editSrcCount_%02d`, `btnInsCount_%02d`, `btnDecCount_%02d`, `BtnLock`, `BtnUnLock`, `BtnConfirm`). Reads `GetGameData(0x11)` Silver, `0x4b` Little Yinpiao, `0x4c` Big Yinpiao (`0x00758523..0x00758555`). |
| `KUiResultPad` | `0x0088dfec` | `\ui\第三版\IB_交易结果.ini` | `0x0af7e814` | `ui.pak` (70 B) | `[Main]` container only; displays formatted rich-text `OutputResult` owned by `KUiIbFrame` (`[this+0x1a8]`) after checkout. |
| `KUiIbPreview` | `0x00892484` | `\ui\第三版\IB_试衣间.ini` | `0xe497f5d8` | `ui.pak` (1,360 B) | `[Main]`; opened from `KUiIbOtherTypePad::WndProc` (`0x00757dd9`) for cosmetic try-on (`BtnClose`, `BtnTurnLeft`, `BtnTurnRight`, `BtnVirtual`, `\ui\common\role_resource.ini` `RoleAction`). 3D renderer internals deferred to `R-15B` (`U-IB-2`). |

### 3.1 `KUiIbMainButton` Lifecycle & `CanOpenIbShop` (`0x0066c0c0`)
- **`CanOpenIbShop()` (`0x0066c0c0..0x0066c127`)** returns `false` (disabling `BtnOpen` and auto-closing `KUiIbFrame` via `0x0066ede0(0)` inside `KUiIbMainButton::Breathe` `0x0066f450`) whenever ANY of these hold:
  1. `KUiInformation2` (`0xba7070`, `提示2.ini`, `0x00650740`) is visible.
  2. Roll/Loot UI (`0xbd5e4c`, `滚动选择界面.ini`, `0x0070c270`) is visible.
  3. `KUiStall` / `KUiStallManage` (`0xbc5e1c`, `摆摊界面.ini`, `0x006e3740`) is visible.
  4. `KUiShop` (`0xbcb384`, `npc买卖界面.ini`, `0x006fa930`) is visible.
  5. `KUiStoreBox` (`0xbcb390`, `储物箱.ini`, `0x006fd800`) is visible.
  6. `KUiItem` F4 Inventory (`0xbc1df0`, `主界面-物品栏.ini`, `0x006c0a30`) is visible.
  7. `g_pCoreShell->GetGameData(0x4f, 0, 0) == 0` (`0x0041176f..0x00411813`: local NPC `relation_mode_211 != 0`, restricted states `0x14`/`0x11`, doing `0x01`, or player flags `0x4`/`0x1000`).
  8. Anti-plug/lockout byte `ds:0xb8f4f8 != 0` (`0x00635745`).
- **`KUiIbMainButton::Breathe` (`0x0066f450..0x0066f550`):** polls `KPlayerTask` `0x339` (`825`) and `0x33b` (`827`) for storage lock remaining countdown in `txtLockRemainTime`; toggles `BtnLockStore` (`0x0066c1a0`, storage lock dialog) and `BtnNewServ` (`0x0066c300`, `Hide=1` in `update_c.pak`).
- **Click `BtnOpen` (`0x0067089c..0x006708b6`):** if `CanOpenIbShop()`, calls `KUiIbFrame::OpenWindow(0x64)` (`0x0066fd00`).

### 3.2 `KUiIbFrame` VIP Display, Cart & `[IbLastPay]` Persistence
- **VIP level/exp (`0x0066be30..0x0066bf17`):** reads `KPlayerTask` **`0xc3f` (`3135`, VIP Level)** and **`0xc40` (`3136`, VIP Exp)** via `CoreShell->vtable+0x2c(0x12, task_id, 0)` and formats against `IB_信息分页.ini [VipLevelToExp]` (`VIP_1=30000` .. `VIP_5=300000000`).
- **Cart & LastPay (`0x0066f870` / `0x0066c760`):** `BtnCurPay` shows active shopping cart (`std::vector` of `0x298`-byte entries, validated via `OperationRequest(0x7b/0x7c/0x7d)` -> `0x00486210`/`0x004866b0`/`0x00486230` including Account Gold Coin check at `0x00486596`); `BtnLastPay` persists/reloads previous purchases locally in `[IbLastPay]` INI (`%02d_Index`, `%02d_Page`, `%02d_ClassNo`, `%02d_BuyCount`, `%02d_WantCount`) with no server query.

---

## 4. `vip_card.txt` (`KVipCardConfig`) & `KUiPersonInfo` Refutation

### 4.1 `vip_card.txt` Scope Clarification
- `update_c.pak:\settings\vip_card.txt` (`0xc85ab883`, 543 B) defines 12 zodiac monthly cards (`ID 1..=12`, `Thẻ Ma Kết` .. `Thẻ Nhân Mã`, `Time = 30` days). Also loaded server-side (`SO2GameSvrD 0x1106caa`).
- In `z_unpacked.exe`, `KVipCardConfig` (`0x00443e10..0x00444350`, member at `KPlayer+0x151a8`) reads `KPlayerTask` **`0xca4` (`3236`)** (activation timestamp) and checks `now - activate_time < duration_days * 86400`.
- **Callers (full `.text` E8 scan):** `0x004441a0` and `0x00444290` have **exactly 1 caller each** (`0x0042961c` and `0x0042962e`) inside `KActivityCondition::Check` (`0x00429460`), which has **2 callers**: CoreShell (`0x004146bf`) and Lua C function **`ActCheckCondition`** (`0x0057fe20`, table entry `0x008fa414`).
- **Conclusion:** `vip_card.txt` is an activity-condition VIP card check (task `0xca4`), completely distinct from IBShop VIP level/exp (tasks `0xc3f`/`0xc40`).

### 4.2 `KUiPersonInfo` Refutation
- `z_unpacked.exe` RTTI `KUiPersonInfo` (`VT 0x0089eec4`, `LoadScheme` `0x0078abd0`) loads `"XvX-各种排名.ini"` (`0x0089eea0`).
- Double-checked via vtable/LoadScheme disassembly and string xrefs: **0 references** to `IB_` or `g_IbData`. It is an **XvX PvP Ranking** window (`Arena` / `R-06`), **not** an IBShop sub-window.

---

## 5. `ibsort.ini` & `ib.txt` Shipped PAK Baseline
- `shiina.pak:\settings\item\ibsort.ini` (`0xd920993a`, 707 B): defines Sort categories & page counts matching `S2C 0x74` fallback.
- `shiina.pak:\settings\item\ib.txt` (`0xbcf2b2c0`, 15,844 B): 159 rows; columns include `Sort`, `Page`, `Name`, `Desc`, `GiveItem1Type/G/D/P/Count/Param`, `TimeLimit`, `DayLimit`, `ExpMulriple`, `JinJuanMulriple`, `WantItem1Type/G/D/P/Count`.

---

## 6. Remaining Explicit Unknowns

- **`U-IB-1` (Client-Side Yinpiao Wire Sync for `KPlayer+0x6684`/`+0x6688`):** Static `.text` scan of `z_unpacked.exe` found 0 S2C writers to `KPlayer+0x6684` (Little Yinpiao) and `KPlayer+0x6688` (Big Yinpiao) outside zero-init (`0x00488ca8`, `0x004897d1`) and `KPlayer::AddYinpiao` (`0x0048ae80`), whose sole caller `0x00495aa0` has 0 callers; meanwhile `SO2GameSvrD` maintains Yinpiao at `[player+0x871e8..+0x871f4]` and 0/159 shipped `ib.txt` rows use `WantItemType == 8 | 9`. **Hypothesis:** Yinpiao balance sync was removed or replaced by server-side/Lua dialog messaging in the 2021 repack, or uses an unverified `S2C 0x92`/`0x9b` blob. **Verification plan:** Capture a live GameServer session on an account with non-zero Little/Big Yinpiao while opening `KUiSilverPad` (Sort `0`) and inspect incoming S2C frames (`R-06A`).
- **`U-IB-2` (`KUiIbPreview` 3D Try-On Renderer Internals):** `IB_试衣间.ini` (`0xe497f5d8`) layout and rotation/close widgets are resolved in §3, while multi-part cosmetic/weapon/mount/aura rendering inside `RolePreviewRenderer` is explicitly out of scope for `R-01` and owned by **`R-15B`**.

---

## Addendum (2026-12-17)

Verified directly on canonical `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) via `objdump -D -M intel -b binary -m i386 --adjust-vma=0x400000 --start-address=0x486ce0 --stop-address=0x4870e0 z_unpacked.exe` (`S2C 0x71` parser `0x00486ce0..0x004870dc`):

- **Record loop & switch (`0x486d12..0x486d92`):** Record cursor starts at `pkt+0x09` (`0x486d12`) and iterates `pkt[6]` (`record_count`) times, switching on `rec[2] - 3` (`0..=7`, i.e., record types `3..=10`) via jump table `0x4870dc`; unknown record types jump directly to `0x4870ba`.
- **Type `3` header minimum span (`0x486df0..0x486e2e`):** Reads NUL-terminated `name` starting at `rec+0x13` (`0x486df0`), calls `strlen` (`0x7aa300` at `0x486e03`), reads NUL-terminated `desc` at `rec + strlen(name) + 0x14` (`0x486e0e`), and reads `u8 flag_b` at `rec+0x04` (`0x486e1e`) and `u8 label_type` at `rec+0x03` (`0x486e26`). The minimum client-read Type `3` record length is therefore **`0x15`** (`0x13` header bytes + 2 NUL terminators).
- **Strict `rec[0]` cursor advance (`0x4870ba..0x4870c3`):** Every loop iteration advances the record pointer strictly by `rec[0]` (`movzx ecx, BYTE PTR [eax]; add ecx, [ebp-0x14]`), so `SO2GameSvrD`'s `rec_len = 0x1d + strlen(name) + strlen(desc)` trailing padding in Type `3` records (§2.1) is naturally tolerated.
- **Type `6` item component (`0x486f65..0x486fe0`):** Reads `u8 genre` (`+0x03`), `u8 detail` (`+0x04`), `u16 particular` (`+0x05`), `u32 count` (`+0x07`), `u32 param` (`+0x0b`), `u32 time_limit` (`+0x0f`), `u32 exp_mul` (`+0x14`), and `u32 jinjuan_mul` (`+0x18..+0x1c`), confirming exact `0x1c`-byte record span.
- **Type `7..=10` currency component (`0x48709f..0x4870a9`):** Reads `u32 count` at `rec+0x07..+0x0b` (`mov ecx, [eax+0x7]`) inside the `0x1c`-byte server records.

Verified directly on canonical `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` via `objdump -D -M intel -b binary -m i386 --adjust-vma=0x400000 --start-address=0x66f450 --stop-address=0x66f5f0 z_unpacked.exe` (`KUiIbMainButton::Breathe` `0x0066f450..0x0066f5cb`) and `--start-address=0x66c1a0 --stop-address=0x66c280` (`BtnLockStore` click `0x0066c1a0..0x0066c260`):

- **`txtLockRemainTime` formatting (`0x0066f4b3..0x0066f55e`):** Reads `secs = CoreShell->GetGameData(0x12, 0x339, 0)` (task `0x339` = `825`) and `plus = CoreShell->GetGameData(0x12, 0x33b, 0)` (task `0x33b` = `827`), splits `secs` into `h = secs / 3600`, `m = (secs % 3600) / 60`, `s = secs % 60`, and formats with `"+%02d:%02d:%02d"` (`VA 0x0088e38c`) when `plus != 0` or `"%02d:%02d:%02d"` (`VA 0x0088c988`) when `plus == 0`, then writes to `txtLockRemainTime` (`[this+0x818]`).
- **`CanOpenIbShop` tick gate & auto-close (`0x0066f563..0x0066f5b3`):** Calls `CanOpenIbShop()` (`0x0066c0c0`); when non-zero, enables `BtnOpen` (`[this+0x194]`); when zero, disables `BtnOpen` and calls `KUiIbFrame::CloseWindow(0)` (`0x0066ede0`).
- **`BtnLockStore` click (`0x0066c1a0..0x0066c260`):** Toggles the `BtnLockStore` checkbox (`[this+0x3c0]`) and queries `CoreShell->vtable+0x44` to open the storage-lock/password prompt when locked or trigger lock when unlocked with a password set.

---

## Addendum (2026-12-18)

Verified directly on canonical `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) via `objdump -D -M intel -b binary -m i386 --adjust-vma=0x400000 --start-address=0x4441a0 --stop-address=0x444380 z_unpacked.exe` and `--start-address=0x429600 --stop-address=0x429665`:

- **VIP card ID getter (`0x00444310..0x00444335`):** Reads `KPlayerTask` **`0x0ca4` (`3236`)** (`push 0xca4; call 0x48bb70`) — this is the player's **active VIP card ID** (`VipCardEntry::id`, `1..=12`), not the activation timestamp.
- **VIP card activation timestamp getter (`0x00444340..0x00444365`):** Reads `KPlayerTask` **`0x0ca5` (`3237`)** (`push 0xca5; call 0x48bb70`) — this is the **activation Unix timestamp** (seconds).
- **Active `vip_card.txt` check (`0x004441a0..0x0044427e`, arg `card_id`):** Checks non-null player pointer (`[ecx] != 0`) and system switch `0xd` (`0x49b500(0xd) -> 0x49b630 != 0`). When `card_id == 0` (as called from `KActivityCondition::Check` at `0x00429611: push 0x0`), calls `0x00444310` (task `0x0ca4`) and looks up `KVipCardConfig::Find(id)` (`0x00444100`). Rejects (`return 0`) if missing or `card->switch (+0x4) != 1`. When `card_id != 0`, returns `1` once existence and `switch == 1` pass. When `card_id == 0`, calls `0x00444340` (task `0x0ca5`), rejects if `activate_time <= 0`, reads `now = time(0)` (`0x00444370`), and returns `1` iff `now - activate_time < card->duration_days (+0x94) * 24 * 3600` (`imul edx, 0x18; imul edx, 0xe10; cmp eax, edx; jl`).
- **Monthly VIP card check (`0x00444290..0x00444301`):** Reads `KPlayerTask` **`0x0d28` (`3368`)** (`push 0xd28; call 0x48bb70`), converts `now = time(0)` via `0x00444f50` (`localtime_s`) to `(tm_year + 1900) * 100 + (tm_mon + 1)` (`YYYYMM`, e.g., `202612`), and returns `1` iff `task(0x0d28) == YYYYMM`.
- **`KActivityCondition::Check` (`0x00429611..0x00429656`):** Evaluates `0x004441a0(0) || 0x00444290()` (active `vip_card.txt` card via `0x0ca4` + `0x0ca5`, OR monthly VIP card `0x0d28 == YYYYMM`).

---

## Addendum (2026-12-30)

Verified directly on canonical `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`SHA-256 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`), `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin` (`SHA-256 ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`), `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak`, and live log `D:\Games\Volam\Client-2021-Offline-Original\logs\jx2-client.log`:

### A. 1-Based Wire `page` Indexing & `S2C 0x74` `page_count` Off-By-One (`Observed`)
- `SO2GameSvrD` (`0x0097702c..0x009774e8`, `0x00ec699a`) allocates `sort = 0..=max_sort` (`0..=12`) and `page = 0..=max_page` **without subtracting 1** from `ib.txt`'s 1-based `Page` (`1..=3`). Consequently, for `Sort=1` (`Page=1,2,3`), the server creates 4 page nodes (`0,1,2,3`), leaves `page 0` empty, and reports `page_count = max_page + 1 = 4` in `S2C 0x74` (and `page_count = 0` for empty sorts `0, 9, 10, 11`).
- In `SO2GameSvrD` (`0x0097a726..0x0097a79b`), if `page_node == NULL` or `page_node->children.size() <= 0`, the server **returns immediately without sending `S2C 0x71`**.
- `z_unpacked.exe` (`KUiIbOtherTypePad`): ctor (`0x00755945`) sets `m_nCurPage = 1`; `UpdateData` (`0x00756e9a..0x00756e9f`) sets `m_nMaxPage = GetGameData(0x50, 0, sort) - 1` (`dec eax`); Prev/Next (`0x007575e0..0x00757630`) clamp `m_nCurPage` to `1..=m_nMaxPage`. Exception: `KUiSilverPad` (`Sort 0`, `0x0075814b`) queries `(sort=0, page=0, pos=0|1)`.

### B. `S2C 0x71` Type-3 `rec[3]` / `rec[4]` = `(X, Y)` Grid Coordinates (`Observed`)
- Corrects §2.1 labels `label_type`/`flag_b`: `SO2GameSvrD` (`0x0097a8fd..0x0097a91d`) writes `rec[3] = X` (`1..=3`, column) and `rec[4] = Y` (`1..=4`, row) from `ib.txt`.
- `z_unpacked.exe` `KUiIbOtherTypePad::LoadSlotFromCore` (`0x00755a2f..0x00755a45`) maps each entry to 3×4 grid slot `slot_idx = (Y - 1) * 3 + (X - 1)` (`0..=11`).

### C. Correction to §2.5 `CDC` Dispatch (`Observed`)
- `CoreDataChanged` switch (`0x00632377..0x00632392`) uses 1-based table `0x00635d08` (`dec eax; jmp [eax*4 + 0x00635d08]`):
  - `CDC 0x72` (`0x00635ecc`) → `0x006347ad` (not IBShop).
  - `CDC 0x73` (`0x00635ed0`) → `0x006347ca` (`S2C 0x71` page refresh + `KUiIbFrame::OnUpdateData`).
  - **`CDC 0x74` (`0x00635ed4`) → `0x00634836`** (`S2C 0x74` sort list arrived → `if CanOpenIbShop() -> KUiIbFrame::OpenWindow(0x64)`).

### D. `G_N_S2C_PROTOCOL_SIZE` Confirmation (`Observed`)
- Table base is `0x008f7608` (`0x1f..=0xac`, verified at `0x004045ea..0x00404627`). Both `S2C 0x71` (`0x008f7750`) and `S2C 0x74` (`0x008f775c`) hold `-1`, while `SO2GameSvrD` caps both at `<= 2000` (`0x7d0`) bytes and writes `u32_le(total_size - 1)` at `+0x01..+0x05` (matching `VariableU32AtOffset1` in `crates/jx2-protocol`).

### E. Shipped PAK Template-Cloning Geometry (`Observed`, `ui.pak` & `shiina.pak`)
- **`IB_信息分页.ini` (`0x7049267f`):** `[BtnPadInfo]` `IntervalX=81, MaxCount=6`; single template `[BtnInfoPad]` (`256, 53, 75×24`, empty `$Label`) is cloned per non-empty sort (`GetGameData(0x50, 0, sort) > 0` at `0x0066ef30..0x0066f141`), scrolled by `[BtnForward]`/`[BtnBack]`. `[txtResult]` (`472, 440, 149×12`) formats `<color=cyan>%d(<color=red>-%d<color>)`. `[BtnTop1]` is unused by `LoadScheme` (`0x0066ee20`).
- **`IB_导航.ini` (`0xe5a4fab7`):** `[Main]` `(177, 78, 600×350)`, `[ImgInterval]` `Width=205, Height=82, RowItemCount=3`, `[BtnShop]` (`14, 43, 164×40`) & `[BtnHalo]` (`(-3, -2)`) cloned for active sorts `0..14` (`0x00759960..0x00759bc0`), mapped via `[Conversion] shop_icon_1..8,12` (all 9 sprites verified in `uimage.pak`).
- **`IB_其他类型.ini` (`0x17d567eb`):** `[Main]` `(177, 78, 600×350)`, `[ImgTradeInterval]` `Width=200, Height=82, RowItemCount=3`. The 10-widget single card template (`imgTrade`, `txtItemType`, `ItemImg`, `txtPrice`, `txtExpMp`, `txtJJMp`, `btnDecCount`, `btnInsCount`, `editSrcCount`, `txtDesCount`) is cloned 12 times (`0..12`, `0x007553b0..0x00756755`) shifted by `+(col * 200, row * 82)`. Left-sidebar preview widgets sit at negative offsets relative to `[Main]`: `ImgSmall` (`-132, -20`), `ImgBig` (`-151, -40`), `BigExpMp` (`-160, -38`), `BigJJMp` (`-76, 72`), `ItemName` (`-175, 92`). `btnInsCount`/`btnDecCount` (`0x00755560`) clamp per-slot qty to `0..=99`.
- **`IB_碎银.ini` (`0x8a8b42ee`):** 2 active exchange rows use indexed `btnDecCount_00/01`, `btnInsCount_00/01`, `editSrcCount_00/01`, `txtDecCount_00/01`, `txtItem_00/01`, `txtItemInfo_00/01`.
- **`ibsort.ini` (`0xd920993a`) & `ib.txt` (`0xbcf2b2c0`, 159 rows):** Active sorts are `1..=8, 12` (no `0, 9, 10, 11`), pages `1..=3`, `X` in `1..=3`, `Y` in `1..=4`.

### F. Live Log & RustClient Root-Cause Audit (`RC-1..RC-10`, Observed)
- `D:\Games\Volam\Client-2021-Offline-Original\logs\jx2-client.log` line 230 logs a single `C2S sent opcode=38 len=6` (`0x26/0x23`), 0 decode errors, and 0 subsequent `0x26/0x21` page requests.
- Wire codecs (`crates/jx2-protocol/src/ib_shop.rs`, `social/notify.rs`) are byte-exact; the empty-shop failure stems from:
  - **RC-1 (`HIGH`, `crates/jx2-app/src/shop.rs:1265-1282,1330-1333`):** `page_count` off-by-one produces a phantom empty last page on every sort; empty sorts `0, 9, 10, 11` are not filtered.
  - **RC-2 (`HIGH`, `crates/jx2-app/src/shop.rs:1174-1175`):** `wire_entry_to_ib_item` hardcodes `x: 1, y: 1` instead of preserving `rec[3]`/`rec[4]`.
  - **RC-3 (`MEDIUM`, `crates/jx2-screens/src/host/ib_shop.rs:503-508,523,551,1294`):** Always passes `None` for fallback `IbShopCatalog`; `GameSession` lacks `ib_shop_catalog()`.
  - **RC-4 (`LOW`, `crates/jx2-app/src/shop.rs:1255-1263`):** `requested_pages` never clears unanswered requests on reopen.
  - **RC-5 (`CRITICAL`, `crates/jx2-screens/src/host/ib_shop.rs:112-121,899-911,1192`):** `KUiIbFrame` never clones/labels `[BtnInfoPad]` from `S2C 0x74`, `BtnForward`/`BtnBack` are unbound, and `on_parity_s2c(0x74)` is a no-op.
  - **RC-6 (`CRITICAL`, `crates/jx2-screens/src/host/ib_shop.rs:126-130,912-916`):** `KUiNavigationPad` hides `ImgInterval`/`Conversion` and shows only 1 static `[BtnShop]` (`百趣斋.spr`).
  - **RC-7 (`CRITICAL`, `crates/jx2-screens/src/host/ib_shop.rs:132-148,919-949,1268-1370`):** `KUiIbOtherTypePad` never clones the 12 cards, never sets `ItemImg`/`ImgSmall`/`ImgBig` sprites, never updates `txtItemType`/`txtDesCount`/`txtCaption`, leaves `txtItemType` stealing clicks over `imgTrade`, leaves the template card visible when empty, and renders raw `<color=...>` tags on plain `WndText`.
  - **RC-8 (`MEDIUM`, `crates/jx2-screens/src/host/ib_shop.rs:1268-1323`):** `CurPay`/`LastPay` render index `0` only with no pagination or per-slot cart feedback.
  - **RC-9 (`MEDIUM`, `crates/jx2-screens/src/host/ib_shop.rs:899-975,1372-1389`):** `KUiSilverPad` tab entry is orphaned, `btnDecCount_00/01` & `btnInsCount_00/01` are unbound, and `txtDecCount_00/01` are never updated.
  - **RC-10 (`LOW`, `crates/jx2-screens/src/host/ib_shop.rs:82-101`):** Local `hide_layout_sections`/`promote_text_sections` do not update `sec.resolved`.
- **Why existing tests missed these:** `crates/jx2-screens/tests/ib_shop_screen_tests.rs` bypassed tab/nav clicks via `ib_shop_switch_tab(...)`, mocked 1-item pages with `page_count: 1`, and only checked the single left-sidebar `ItemName` and template `txtPrice`.

## Addendum (2026-12-30) — Frame rendering and replacement pages

Observed during [TASK-22-102B](../tasks/FEAT-22/Task-22-102B.md) with the original PAKs and `cargo test -p jx2-screens --test ib_shop_grid_and_nav_tests` and `cargo test -p jx2-screens --test ib_shop_screen_tests`.

- `crates/jx2-ui/src/render/draw_list/emit.rs:458` emits `rich.raw` for `WndRichText`. `crates/jx2-ui/src/render/renderer.rs:1002` parses the markup later in `styled_rich_text`. Promoting `txtResult` alone therefore leaves tags in the draw command. The frame can use the same parser to emit colored runs before the draw list leaves the host. The presence of markup in an intermediate command alone does not establish what appears on screen.
- `crates/jx2-app/src/shop.rs:1297–1323` clears old positions on a replacement `0x71`, but `resolve_item` falls back to the local catalog on a missing position. In the cart reconciliation fixture, replacing two items with one left `txtPage` at `1/2` when lookup used the catalog unconditionally. Positions beyond the replacement length must be discarded before lookup. Append packets retain earlier positions.

## Addendum (2027-01-01 — Task Review)

Correction to §3.1 (`can_open_ib_shop`, `z_unpacked.exe 0x0066c0c0..0x0066c127`). **Confidence:** observed.

- `0x0066c0c0 -> 0x00650740` (`0xba7070`) is `KUiInformation2` (`\ui\第三版\提示2.ini`, Rust `crate::npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH = 0x9e4a_9744`).
- `0x0066c0ce -> 0x0070c270` (`ds:0xbd5e4c`) is **`KUiMsgSel`** (`\ui\第三版\滚动选择界面.ini`, Rust `crate::npc_dialog_panel::LEGACY_NPC_MSG_SEL_HASH = 0xd7a9_5ff2` / `is_npc_msg_sel_hash`), **not** "Roll/Loot UI" (previously mislabeled in §3.1).
- Remaining 4 checks in `0x0066c0c0..0x0066c127` (`KUiStall` `0x6e3740`, `KUiShop` `0x6fa930`, `KUiStoreBox` `0x6fd800`, `KUiItem` `0x6c0a30`) are already checked in `can_open_ib_shop`.
- **Used by:** [TASK-15-50-07](../tasks/FEAT-15/Task-15-50-07.md)
