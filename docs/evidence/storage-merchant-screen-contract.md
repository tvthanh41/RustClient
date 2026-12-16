# Evidence: Storage and Merchant Screen Contracts

- **Binary (client):** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`19,681,280` bytes, `SHA-256: 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`)
- **DLL (client crypto):** `D:\Games\Volam\Client-2021-Offline-Original\Shiina.dll` (`2,185,728` bytes, `SHA-256: 4ed822383bcaf499f9daa996e7a16720d8702374e8665488179670d4e3365d92`, export `KG_EDStringToMD5String` at RVA `0x000c2bb0` / VA `0x100c2bb0`)
- **Binary (server):** `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin` (`25,399,296` bytes, `SHA-256: ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`, ELF64 loaded at base `0x00400000`; dynamic symbols parsed from `.dynsym` `0x53b0..0x16828` / `.dynstr` `0x16828+`)
- **Data tables (verified byte-identical across client PAKs and server):**
  - `\settings\buysell.txt` — `51,846` bytes (`SHA-256: 8b1932d78dc227bc3935df958515d0dc3dacec73b0da9998d543c27fe6a82eb3`, `g_FileNameHash = 0x71f71778`, present in `Client-2021-Offline-Original\data\{settings,settings_c,shiina,update_c}.pak` and `Dev2021\{Client2021,GameServer2021}\settings\buysell.txt`)
  - `\settings\goods.txt` — `169,987` bytes (`SHA-256: d82487070c6a6fa3a506d6a1ee665ef6cd2340cdfec35c65707f6b4d70373e71`, `g_FileNameHash = 0x52ef96d7`, present in `Client-2021-Offline-Original\data\{settings,settings_c,shiina,update_c}.pak` and `Dev2021\{Client2021,GameServer2021}\settings\goods.txt`)
- **Date:** `2026-11-30`
- **Confidence:** Observed (x86-32 client, `Shiina.dll`, and x86-64 server disassembly + `.rdata`/`.dynsym` + PAK index hashes + loose server TSV verification; remaining unverified items are explicitly owned as `U-1`..`U-4` in Section 5)
- **Reproduce:** PowerShell `Get-FileHash` + `objdump` + Node.js PAK hash commands in Section 7
- **Used by:** `TASK-15-19`, future FEAT-15 Storage & Merchant implementation tasks, FEAT-16 NPC interaction seam
- **Cross-references:**
  - [`docs/evidence/kui-type-and-config-inventory.md`](kui-type-and-config-inventory.md) (B3: `KUiStoreBox`, `KUiShop`)
  - [`docs/evidence/item-rooms-and-equipment.md`](item-rooms-and-equipment.md) (`ROOM_BAG = 2`, `ROOM_STORAGE = 3`, `5 × 70` geometry, `m_nRepositoryCount`)
  - [`docs/evidence/item-sync-and-move-protocol.md`](item-sync-and-move-protocol.md) (`S2C 0x31`, `S2C 0x32/0x01`, `S2C 0x32/0x16`, `S2C 0x33/0x0b`, `S2C 0x3b`, `S2C 0x44`, `C2S 0x25`, `C2S 0x40`)
  - [`docs/evidence/trade-stall-screen-contract.md`](trade-stall-screen-contract.md) (Authoritative Silver ledger, `C2S 0x3b` / `S2C 0x4a` `ExchangeMoney`, `S2C 0x32/0x02` & `0x21`, `S2C 0x42`)
  - [`docs/evidence/screen-runtime-assembly.md`](screen-runtime-assembly.md) (R4: `ScreenHost`, `DawnUiShell`, `GameSession` ownership)

---

## 1. Pre-Flight Rust Anchor Audit

Auditing every existing Storage and Merchant anchor in the current workspace against `z_unpacked.exe` and `SO2GameSvrD_unpacked.bin` uncovered two **high-severity protocol defects** (`S2C 0x43` misidentification and `C2sPlayerBuyCmd::with_room_pos` field corruption) plus missing codecs that **must be resolved before implementing Storage or Merchant screens**:

| Anchor | Current Workspace State | Binary Fact (Observed) | Impact |
| :--- | :--- | :--- | :--- |
| `crates/jx2-protocol/src/opcode.rs:570,683` & `item.rs:709-783` (`S2C 0x43`) | Named `OpenSaleBoxSync` (`Fixed(21)`): `shop_id`, `discount_rate`, `shop_kind`, `extra_param`, `reserved` | **`S2C 0x43` is NOT merchant shop open — it is `IdentifyItemSync`** (`srv 0x0064e862`, called by `C2S_IdentifyItem` `0x006695d6 -> 0x004dd336`; `cli 0x004e22b0`): `[0x43, u32 item_dw_id, u32 attr_seed_or_level, [u8; 6] magic_id, [u8; 6] magic_level]`. **Real Merchant Shop Open is `S2C 0x32 sub 0x00`** (`Fixed(6)`: `[0x32, 0x00, u16 shop_id, u16 price_rate]`, default `price_rate = 100` / `0x64`, `srv 0x006fdcab`, `cli 0x004e78dd`) | Wiring `KUiShop` to `S2C 0x43` would never open from a real server and would misparse item-identification responses as merchant shops |
| `crates/jx2-protocol/src/item.rs:640-672` (`C2sPlayerBuyCmd`, `C2S 0x27`) | `shop_header: [u8; 3]`, `buy_idx: u8`, `count: u16`; helper `with_room_pos` packs `(dest_room \| (dest_pos << 8))` into `count: u16` | Client `0x005084b0` writes `[0x27, u8 dest_y, u8 dest_x, u8 dest_room, u8 buy_idx, u16 count]`. Server `0x00668140` **ignores `+0x01..+0x04`** (hardcodes `ROOM_BAG = 2`, `x = -1`, `y = -1`), reads `buy_idx` (`+0x04`) and **`count: u16` (`+0x05..+0x07`, validated `1..=1000` at `0x006fd163..0x006fd170`)** | Calling `with_room_pos` corrupts the buy quantity (sending `> 1000` or wrong count) and causes silent server rejection |
| `crates/jx2-protocol/src/opcode.rs:575-577` (`S2C 0x4b`) | **Missing** from `S2cOpcode`, `item.rs`, and `dispatcher.rs` | **`S2C 0x4b` is `BoxOperationSync`** (`Fixed(10)`: `[0x4b, u8 op_code, u32 box_state, u32 result_code]`, `srv 0x0064e984`, `cli 0x004e26e0 -> 0x00503430`) | Server responses to storage password/lock operations cannot be framed or decoded |
| `crates/jx2-protocol/src/dispatcher.rs` (`S2C 0x32` subcodes `0x00`, `0x0e`) | Only decodes `S2C 0x32` subcodes `0x01`, `0x02`, `0x07`, `0x16`, `0x20`, `0x21` | **`S2C 0x32 sub 0x00`** (`OpenSaleSync`, `[0x32, 0x00, u16 shop_id, u16 price_rate]`, default `price_rate = 100`) opens `KUiShop`; **`S2C 0x32 sub 0x0e`** (`OpenStoreBoxSync`, `[0x32, 0x0e, u32 box_state]`) opens `KUiStoreBox` | Neither Storage nor Merchant screens can be opened by live server packets until both subcodes are decoded |
| `crates/jx2-protocol/src/opcode.rs:178,262` (`C2S 0x3c`, `BoxOperation`) | Opcode & `Fixed(130)` length declared; **no struct or dispatcher codec** | `cli 0x00507bd0`, `srv 0x0066999e`: `[0x3c, u8 op_code (0..=8), [u8; 64] param1, [u8; 64] param2]`; password slots carry 32-char uppercase MD5 hex via `Shiina.dll!KG_EDStringToMD5String` (`0x100c2bb0`), NUL-padded to 64 B | Storage query/password/lock/unlock commands cannot be encoded |
| `crates/jx2-protocol/src/opcode.rs:157,238` (`C2S 0x26`, `Notify`) | Length `Fixed(6)` declared; no codecs for shop Sell or Repair | **`sub 0x04`** (`[0x26, 0x04, u32 item_id]`) = **Sell Item** (`srv 0x00664e91 -> 0x006fd8ec`); **`sub 0x0c/0x10/0x11/0x12`** (`[0x26, sub, u8 x, u8 y, u8 room, u8 mode_flag]`) = **Repair Item** (`srv 0x0066556d -> 0x004de98e`/`0x004defbc`) | Merchant sell and repair actions cannot be emitted |
| `crates/jx2-item/src/inventory.rs:9,60` & `crates/jx2-app/src/game_session.rs:1216-1223,1397,1461` | `ROOM_STORAGE = 3` (`5 × 70`), `SilverLedger` (`bag_silver`, `storage_silver`), `S2C 0x32/0x21`, `S2C 0x4a` (`ExchangeMoney`), `request_item_move`, `request_item_split` **already landed** | Matches binary `ROOM_STORAGE` (`5×70`), `ExchangeMoney` (`C2S 0x3b` / `S2C 0x4a`), and `0..=2_000_000_000` cap | Reusable as-is; needs `GameSession` Storage open/lock/page state, `exchange_storage_silver` emitter, and `box_operation` emitter |
| `crates/jx2-ui/src/item_screen.rs:167` (`select_bag_room`) | Explicitly rejects `ROOM_STORAGE` (tested at `crates/jx2-app/tests/item_ui_integration_tests.rs:422`) | Correct: legacy `KUiStoreBox` is a separate side-by-side window paired with `KUiItem` (F4 Bag), never a tab inside F4 | Keep F4 bag room selector restricted to Room `2` / Room `24`; host Storage in a dedicated `KUiStoreBox` screen |

---

## 2. Storage Contract (`KUiStoreBox`, `ROOM_STORAGE = 3`)

### 2.1 Legacy UI & Room Ownership

- **UI Class:** `KUiStoreBox` (RTTI `0x008fe2d4`, COL `0x008ab160`, vtable `0x00895de4`, singleton `ds:0x00bcb390`, instance size `0x3e74`, constructor `0x006fdde0`, `OpenWindow` `0x006ff350`, `CloseWindow` `0x006fd820`, `UpdateData` `0x006fe060`, `WndProc` `0x006fecb0`, INI basename `"储物箱.ini"` at `0x00895ec4`, GBK `b4 a2 ce ef cf e4 2e 69 6e 69`).
- **Paired Modals:** `KUiSetNewPassword` (RTTI `0x008fdd98`, COL `0x008aa77c`, vtable `0x00893df4`, password length gate `3..=8` chars at `0x006dbc47..0x006dbc4f`, MD5 hash via `Shiina.dll!KG_EDStringToMD5String` at `0x006dbc8c`), `KUiExtendBox` (RTTI `0x008fdd38`, COL `0x008aa688`, vtable `0x00893cec`).
- **Declared Widget Names (`z_unpacked.exe 0x006fdc00..0x006ff840`):** `ImgMain`, `ImgBack`, `TxtTitle`, `ItemBox`, `BtnPutMoney`, `BtnGetMoney`, `BtnClose`, `BtnPassword`, `BtnBox`, `BtnLock`, `TxtLock`, `TxtGold`, `TxtSilver`, `TxtCopper`, `BtnPrevPage`, `BtnNextPage`, `BtnLockPrevPage`, `BtnLockNextPage`, `BtnSeparate`, `BtnSortOut`, `ImgPageIndex`, `TxtPageIndex`, `LockPage`, `LockPageColor`.
- **Room Geometry & Pagination (`item-rooms-and-equipment.md` Addendum & `z_unpacked.exe 0x006fd8ff..0x006fd922`):**
  - `ROOM_STORAGE = 3` is a single **`5 × 70`** matrix (`350` cells) sliced into **`10` pages × (`5 × 7`)** (`35` cells per page).
  - Page-to-room row mapping: `y_room = page * 7 + y_ui` (`0 <= page < unlocked_pages <= 10`, `0 <= x_ui < 5`, `0 <= y_ui < 7`).
  - Unlocked page count is stored in `KItemList+0x0` (`m_nRepositoryCount`, default `2` pages = `5 × 14 = 70` cells; Lua getters/setters `GetStoreBoxPageCount` `0x0145c533` / `SetStoreBoxPageCount` `0x0145c548`; live wire sync beyond default `2` is owned as `U-1`).

### 2.2 Storage Open / Close Eligibility & Lifecycle

| Event | Direction | Wire / Anchor | Authoritative Behavior |
| :--- | :--- | :--- | :--- |
| **Login lock-state query** | `C2S` | `C2S 0x3c sub 0` (`Fixed(130)`) — `cli 0x004e2a22..0x004e2a33` -> `srv 0x00669b03 -> 0x00672568 -> 0x0076d5d2` | Client queries initial storage lock state immediately upon world entry; server replies with `S2C 0x4b` (`op_code = 0, box_state, result = 0`) |
| **Open Storage (NPC Lua `OpenBox`)** | `S2C` | `S2C 0x32 sub 0x0e` (`Fixed(6)`: `[0x32, 0x0e, u32 box_state]`) — `srv 0x00e38000` (`Lua OpenBox`) -> `0x0076d554` -> `KPlayer::SetState(0x800, 1)` (`0x004dcea8`) -> `0x0064f2da`; `cli 0x004e7fb0` -> `KItemList::SetBoxState` (`0x00503410`) -> `OpenStoreBox` (`0x004bf9e0`) -> `CDC(0x2b, 0, 0)` -> `0x00633793` | Server sets **`PLAYER_FLAG_BOX_OPEN` (`0x800`)** and sends `S2C 0x32 sub 0x0e`. Client stores `box_state` at `KItemList+0x4ffc` and opens **`KUiStoreBox::OpenWindow()` (`0x006ff350`)** together with **`KUiItem::OpenWindow()` (`0x006c2f10`)**. Client MUST NOT open Storage without server authorization |
| **Close Storage (UI close / Esc)** | Local | `KUiStoreBox::CloseWindow()` (`0x006fd820..0x006fd869`) | Destroys `KUiStoreBox` and child modals locally with **no C2S close packet** |
| **Server auto-close (`ClearDialogState`)** | Server | `KPlayer::ClearDialogState` (`srv 0x004e1e32`, clearing flags `0x80`, `0x4000`, `0x400`, **`0x800`**, `0x100`, `0x1`, `0x1000`, called at `0x00640863` and `0x0064110b`) | Movement / map transition / ending NPC interaction clears `0x800` on server. Client `ScreenHost` should also close `KUiStoreBox` on local movement initiation or map change (`S2C 0x22`/`0x23`) so UI never stays open after `0x800` is cleared |

### 2.3 Storage Wire Protocol Table (Items, Silver, & `BoxOperation`)

| Flow | Dir | Opcode | Framing | Wire Layout | Client Anchor | Server Anchor | Rules / Response |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Open Storage** | `S2C` | `0x32` sub `0x0e` | `Fixed(6)` | `[0x32, 0x0e, u32 box_state]` | `0x004e7fb0` -> `0x00503410` -> `0x004bf9e0` (`CDC 0x2b`) | `0x00e38000` -> `0x0064f2da` | Sets `PLAYER_FLAG_BOX_OPEN` (`0x800`), updates `box_state`, opens `KUiStoreBox` + `KUiItem` |
| **Move / Swap Item (`ROOM_BAG <-> ROOM_STORAGE`)** | `C2S` | `0x25` (`PlayerMoveItem`) | `Fixed(7)` | `[0x25, u8 src_room, u8 src_x, u8 src_y, u8 dst_room, u8 dst_x, u8 dst_y]` | Existing `GameSession::request_item_move` | `0x00663dce -> 0x00766ffa` (`KItemList::ExchangeItem`) | Server enforces `CheckState(0x800)` at `0x00767216..0x0076728e` whenever `src.room == 3 \|\| dst.room == 3`, plus item-lock/can-move check (`0x0074df46(5)`). **Accept:** `1×` or `2× S2C 0x33 sub 0x0b` (`ItemMoved`). **Reject:** `S2C 0x32 sub 0x16` (`ItemMoveRejected`, clears pending flag) |
| **Split Stack in Storage** | `C2S` | `0x40` (`SeparateItem`) | `Fixed(6)` | `[0x40, u8 room, u8 x, u8 y, u16 split_count]` | Existing `GameSession::request_item_split` | `0x00669f4e -> 0x0076ba4a` | Allowed for `room == 2 \|\| room == 3`, `genre != 0`, empty hand, `split_count > 0`; enforces `CheckState(0x800)` at `0x0076bac8` when `room == 3`. **Accept:** `S2C 0x31` (hand) + `S2C 0x3b` (remaining). **Reject:** silent |
| **Transfer Silver (`Bag <-> Storage`)** | `C2S` | `0x3b` (`ExchangeMoney`) | `Fixed(7)` | `[0x3b, u8 src_room, u8 dst_room, i32 amount]` | `0x00507b69` (existing `C2sExchangeMoney`) | `0x006698ce -> 0x007662fc` | `src_room, dst_room ∈ {2, 3}`, `src != dst`; enforces `CheckState(0x800)` at `0x0076635e..0x007663c8` and both resulting balances in `0..=2_000_000_000` (`0x77359400`). **Accept:** `S2C 0x4a` (`ExchangeMoneySync`, 7 B). **Reject:** silent |
| **Transfer Silver Confirm** | `S2C` | `0x4a` (`ExchangeMoneySync`) | `Fixed(7)` | `[0x4a, u8 src_room, u8 dst_room, i32 amount]` | `0x004e2680 -> 0x004ffeb0` (existing `GameSession` handler) | `0x007662fc` path | Mutates `SilverLedger` (`bag_silver` <-> `storage_silver`) |
| **Live Storage Silver Replace** | `S2C` | `0x32` sub `0x21` | `Fixed(6)` | `[0x32, 0x21, i32 new_storage_silver]` | `0x004e7b40` (existing `GameSession` handler) | `0x0064cdae` | Replaces `SilverLedger.storage_silver` (initial value from `S2C 0x23 +0x43`) |
| **Box Lock / Password Request** | `C2S` | `0x3c` (`BoxOperation`) | `Fixed(130)` | `[0x3c, u8 op_code (0..=8), [u8; 64] param1, [u8; 64] param2]` | `0x00507bd0` (via `0x00503200..0x005033e0`, `0x004e2a33`) | `0x0066999e` (jump table `0x013ab36c`, delegates policy to `\script\global\储物箱.lua` `0x013ab346`) | See Section 2.4 for all 9 subcommands |
| **Box Lock / Password Response** | `S2C` | `0x4b` (`BoxOperationSync`) | `Fixed(10)` | `[0x4b, u8 op_code, u32 box_state, u32 result_code]` | `0x004e26e0 -> 0x00503430` + `CDC(0x49, result==0, 0)` | `0x0076d5d2 -> 0x0064e984` | Updates `KItemList+0x4ffc = box_state`, displays localized feedback string for `(op_code, result_code)`, notifies UI via `CDC(0x49)` |

### 2.4 `C2S 0x3c` (`BoxOperation`) Subcommands, Password Format, & `box_state` Bitfield

- **Password Encoding (`z_unpacked.exe 0x006dbc00..0x006dbc8c`, `Shiina.dll 0x100c2bb0`):**
  1. Plaintext password length MUST satisfy `3 <= len <= 8` (`0x006dbc47..0x006dbc4f`).
  2. Client zeroes the 64-byte slot and invokes `Shiina.dll!KG_EDStringToMD5String` (`0x100c2bb0`, IAT `0x0085f05c`), which computes standard raw MD5 over the plaintext bytes and formats 32 **uppercase** hex ASCII characters (`"%02X%02X..."`, `0x101008a8`), NUL-padded to 64 bytes.

| `op_code` | Client Wrapper | Server Callee | `param1` (`+0x02..+0x42`) | `param2` (`+0x42..+0x82`) | Behavior & Server Lua Hook |
| :---: | :--- | :--- | :--- | :--- | :--- |
| `0` | `0x004e2a33` | `0x00672568` | Unused (zeroed) | Unused (zeroed) | Query current `box_state` (`S2C 0x4b` with `op_code=0, result=0`) |
| `1` | `0x00503200` | `0x0076c020` | `md5_upper(pw)` (64 B) | `md5_upper(pw)` (64 B) | **Set Password** (requires `box_state & 0x2 != 0` and `(box_state & 0x8) == 0`; Lua `CanBoxSetPassword`) |
| `2` | `0x00503260` | `0x0076c754` | `md5_upper(old_pw)` (64 B) | `md5_upper(new_pw)` (64 B) | **Change Password** (verifies `old_pw` against stored hash at `KItemList+0x4cfc`; Lua `CanBoxChangePassword`) |
| `3` | `0x00503230` | `0x0076c476` | `md5_upper(pw)` (64 B) | `md5_upper(pw)` (64 B) | **Cancel / Clear Password** (verifies `pw`, clears `+0x4cfc` and bit `0x8` via `0x0076da7c`) |
| `4` | `0x00503290` | `0x0076cc54` | `md5_upper(pw)` (64 B) | `u32 lock_mask` LE at `+0x42..+0x46` (zero-padded) | **Lock StoreBox** (Lua `CanBoxLock` / `ProcessBoxLock`, sets lock bits in `box_state`) |
| `5` | `0x005032f0` | `0x0076cfbe` | `md5_upper(pw)` (64 B) | `u32 unlock_mask` LE at `+0x42..+0x46` (zero-padded) | **Unlock StoreBox** (verifies `pw`, clears lock bits in `box_state`) |
| `6` | `0x00503350` | `0x0076c186` | Unused (zeroed) | Unused (zeroed) | **Complete Force Unlock** (after lapse check `NeedBoxForceUnlock`; Lua `ProcessBoxForceUnlock`, clears password) |
| `7` | *(server/GM)* | `0x00669c26` -> `0x76c3d2` / `0x76c6ac` / `0x76cf0a` / `0x76d2c6` | `u32 sub_op` (`0..=3`) | `0`: 64 B pw; `1..=3`: unused | Internal/GM force-set (`0`), force-clear (`1`), force-lock (`2`), force-unlock (`3`) |
| `8` | `0x00503390` | `0x0076c952` | `u32 enable` (`1`=prepare, `0`=cancel) at `+0x02..+0x06` | Unused | **Prepare / Cancel Force Unlock** (sets/clears bit `0x0800` and records server timestamp at `KItemList+0x4d3c`) |

- **Observed `box_state` (`u32`, server `KItemList+0x4cf4`, client `KItemList+0x4ffc`) Bitfield (`srv 0x0076d3dc..0x0076d5b6`, `0x0076da16..0x0076dabe`, `cli 0x00503160..0x005031f5`):**
  - `0x0001` (bit 0): Active lock / force-unlock check gate (`0x0076d53a`, `0x0076d564`)
  - `0x0002` (bit 1): Lock feature enabled (`0x0076c03a`; if `0`, `SetPassword` returns result `1`)
  - `0x0004` (bit 2): Box lock system active (`cli 0x00503190`)
  - `0x0008` (bit 3): Password is set (`0x0076da16` `IsNoPassword`, `0x0076da6d` set, `0x0076dab0` clear)
  - `0x0010` (bit 4), `0x0080` (bit 7): Secondary lock state flags (exact trigger owned by `U-2`)
  - `0x0200` (bit 9): Lock slot 1 (`cli 0x005031b0(mask & 1)`)
  - `0x0400` (bit 10): Lock slot 2 (`cli 0x005031b0(mask & 2)`)
  - `0x0800` (bit 11): Force-unlock preparation pending (`srv 0x0076c990..0x0076c9ac`, timestamp at `KItemList+0x4d3c`)
- **Observed `S2C 0x4b` Feedback Matrix (`z_unpacked.exe 0x00503430..0x00503844`, `op_code 1..=6`):**
  - `result_code == 0`: Operation succeeded (`0x91c4a8` set, `0x91c9a8` change, `0x91c6a8` cancel, `0x91cca8` lock, `0x91cea8` unlock, `0x91d2a8` force unlock).
  - Non-zero `result_code` (`1..=6`): Capability disabled (`0x91d1a8`), already set (`0x91c5a8`), not set (`0x91caa8`/`0x91c7a8`/`0x91cda8`/`0x91cfa8`/`0x91d3a8`), wrong password (`0x91cba8`/`0x91c8a8`/`0x91d6a8`/`0x91d0a8`), no box selected (`0x91d5a8`), or insufficient silver (`0x91dda8`/`0x91d7a8`/`0x91d8a8`/`0x91d9a8`/`0x91d4a8`).

---

## 3. Merchant Shop Contract (`KUiShop`, `KBuySell`)

### 3.1 Legacy UI & Scope Boundary

- **UI Class:** `KUiShop` (RTTI `0x008fe2a0`, COL `0x008ab0c0`, vtable `0x00895a4c`, singleton `ds:0x00bcb384`, instance size `0x206c`, constructor `0x006fb1d0`, `OpenWindow` `0x006fb980`, `CloseWindow` `0x006fa940`, `WndProc` `0x006fb6d0`, INI `"%s\\npc买卖界面.ini"` at `0x00895afc`).
- **Paired Confirmation Modals:** `KUiTradeConfirmSell` (RTTI `0x008fd148`, vtable `0x0088fb6c`) and `KUiTradeConfirmRepair` (RTTI `0x008fd1a8`, vtable `0x0088fbfc`).
- **Declared Widget Names (`z_unpacked.exe 0x006fa500..0x006fbaff`):** `Main`, `MainBody`, `MainTail`, `ImgBack`, `ItemBox`, `BuyBtn`, `SellBtn`, `RepairBtn`, `JudgeBtn`, `PrePageBtn`, `NextPageBtn`, `ImgPageIndex`, `TxtPageIndex`, `CloseBtn`, `WndTitle`, `BtnHelp`, `TxtCess`, `LeftPos`, `MiddlePos`.
- **Out-of-Scope Sibling Class:** `KUiEquipShop` (RTTI `0x008fcafc`, vtable `0x0088d95c`, server `KEquipShop` `0x00b76d54`) is a separate special-currency equipment exchange shop backed by `\settings\item\equip_shop\equip_shop_goods.txt` (`g_FileNameHash = 0x8a31ed02`), NOT `buysell.txt`/`goods.txt`, and is explicitly excluded from base `KUiShop` (see `U-4`).

### 3.2 Merchant Open / Close Eligibility & Lifecycle

| Event | Direction | Wire / Anchor | Authoritative Behavior |
| :--- | :--- | :--- | :--- |
| **Open Merchant Shop (NPC Lua `Sale`)** | `S2C` | **`S2C 0x32 sub 0x00`** (`Fixed(6)`: **`[0x32, 0x00, u16 shop_id, u16 price_rate]`**) — `srv 0x00e47e30..0x00e47e8f` (Lua `Sale`, defaults arg2 `price_rate` to `0x64` = `100`, converts 1-based arg1 to 0-based `shop_id = arg1 - 1` at `0x00e47e76`) `-> KBuySell::OpenSale 0x006fdbc6..0x006fdd32`; `cli 0x004e78dd -> KBuySell::OpenSale 0x004cca70 -> CDC(0x17, 0, 1) -> 0x006332c6` | Server writes `player+0x35c = shop_id` (`m_nBuyIdx`), `player+0x36c = price_rate` (`0x006fdc62`, percentage price scale, default `100` / `0x64`), snapshots player map/position at `player+0x360/+0x364/+0x368`, and emits `S2C 0x32 sub 0x00` (`+0x04 = price_rate` at `0x006fdcbd`). Client validates `shop_id < m_nHeight`, saves `player+0x1e0 = shop_id` & `player+0x1f0 = price_rate`, and opens **`KUiShop::OpenWindow()` (`0x006fb980`)** + **`KUiItem::OpenWindow()` (`0x006c2f10`)**. Currency is selected per-item via `goods.txt` col 9 `coin > 0`, not by `price_rate` |
| **Close Merchant Shop (UI close / Esc)** | Local | `KUiShop::CloseWindow()` (`0x006fa940..0x006fa9cf`) | Cancels active buy/sell/repair/judge cursor states (`0x00705c60(0\|1\|3)` -> `0x00705de0(1)`), closes confirm dialog (`0x0068bf90(1)`), destroys `KUiShop`, and closes `KUiItem` (`0x006c1840(1)`) with **no C2S close packet** |
| **Server auto-close (`ClearDialogState`)** | Server | `KPlayer::ClearDialogState` (`srv 0x004e1e32`, clearing flag `0x100` required by `KBuySell::Buy`/`Sell`) and `0x00e6bd9a` (`m_nBuyIdx = 0`) | Movement, map change, or switching NPC service clears `0x100` and/or `m_nBuyIdx`. Client `ScreenHost` should close `KUiShop` on local movement initiation or map change |

### 3.3 `buysell.txt` & `goods.txt` Authoritative Catalog Mapping

Both tables are **authoritative and byte-identical** between the client PAK archives (`Client-2021-Offline-Original\data\{settings,settings_c,shiina,update_c}.pak`) and the server (`Dev2021\GameServer2021\settings\`):

1. **`\settings\buysell.txt`** (`51,846` B, `171` lines = `1` header row + `170` shop rows, `KBuySell::Init` `srv 0x006fc4fa`):
   - TSV line `1` (row index `0`): column header (`§¹o cô 1\t§¹o cô2\t...`).
   - 0-based `shop_id` (`0 <= shop_id < m_nHeight`, where `m_nHeight = total_rows - 1 = 170` at **`srv 0x006fccd6`** / **`cli 0x004cc5d3`**; Lua `Sale` converts 1-based arg1 via `shop_id = arg1 - 1` at `srv 0x00e47e76`) loads from **1-based TSV row `shop_id + 2`** (`srv 0x006fce3c..0x006fce53`; `cli 0x004cc789..0x004cc7bf`).
   - Empty cells default to **`-1` (`0xffffffff`)** (`srv 0x006fce4b..0x006fce81`; `cli 0x004cc79e..0x004cc7d6`).
   - For every positive cell integer, both server and client **subtract `1` (`goods_id = cell - 1`)** (`srv 0x006fceb0..0x006fcf08: sub eax, 1`; `cli 0x004cc7eb..0x004cc819: sub ecx, 1`) to obtain the 0-based `m_Item` index (`goods.txt` data row `0` = TSV line `2`; validated `0 <= goods_id < m_nItemCount` at `0x006fd2fc..0x006fd307`, indexing `m_SellItem[shop_id][buy_idx]` at `0x006fd2dc..0x006fd339`).
2. **`\settings\goods.txt`** (`169,987` B, `4,491` lines = `1` header row + `4,490` goods entries, `m_nItemCount = total_rows - 1` at **`srv 0x006fc5d5`**, stride `0x6e8` in `g_BuySell.m_Item` at `0x006fd350`):
   - 11 TSV columns (TCVN3 headers; 1-based `KTabFile` col `1..11`, 0-based `[0]..[10]`):
     - `[0]` (col 1) `genre` (`C¸c lo¹i ®¹o cô`)
     - `[1]` (col 2) `detail` (`§¹o cô cô thÓ`)
     - `[2]` (col 3) `particular` (`Ph©n lo¹i chi tiÕt`)
     - `[3]` (col 4) `series` (`Thuéc tÝnh ngò hµnh`)
     - `[4]` (col 5) `level` (`CÊp` — **skipped by `KBuySell::Init`** `srv 0x006fc740..0x006fc822`, which reads cols `1, 2, 3, 4, 6, 7, 8, 9`)
     - `[5]` (col 6) `price` (`Ng©n l­îng` — unit price in Copper; **zeroed by `KBuySell::Init` when `coin > 0`** at `srv 0x006fc8ba..0x006fc8c1`)
     - `[6]` (col 7) `option` (`Chän`)
     - `[7]` (col 8) `faction_repute` (`Danh väng s­ m«n`)
     - `[8]` (col 9) `coin` (`®ång` — per-item coin/item-currency cost stored at `item+0x4d8`; when `> 0`, `KBuySell::Init` zeroes `price` at `srv 0x006fc8ba..0x006fc8c1` and `KItem::GetBuyPrice` selects currency `1` = Coin at `0x0074f0d2..0x0074f0fa`)
     - `[9]` (col 10) `log_trade` (`Ghi nhí giao ®Þch?`)
     - `[10]` (col 11) `name` (`Tªn ®¹o cô` — TCVN3 display name)
3. **Wire Index Lookup (`C2S 0x27` -> `KBuySell::Buy`):**
   - `S2C 0x32 sub 0x00` provides `(shop_id, price_rate)` — **the server never streams shop item lists over TCP.**
   - Client renders the items in `buysell[shop_id]` (1-based TSV row `shop_id + 2`) by subtracting `1` from each positive cell (`goods_id = cell - 1`, skipping `-1` empty cells) and looking up 0-based `goods_id` in `goods.txt` (TSV line `goods_id + 2`, joined with `jx2-item` template catalog for icon/tooltip).
   - When buying slot `buy_idx`, client sends `buy_idx: u8` and `count: u16` (`1..=1000`) in `C2S 0x27`; server resolves `goods_id = m_SellItem[player.m_nBuyIdx][buy_idx]` (`0x006fd313..0x006fd339`, already 0-based from `cell - 1` during `KBuySell::Init`).

### 3.4 Merchant Transaction Wire Table (Buy, Sell, Repair, Identify, & BuyBack Disposition)

| Action | Dir | Opcode | Framing | Wire Layout | Client Anchor | Server Anchor | Acceptance / Rejection & S2C Feedback |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Buy Item** | `C2S` | `0x27` (`PlayerBuyCmd`) | `Fixed(7)` | `[0x27, u8 dest_y, u8 dest_x, u8 dest_room, u8 buy_idx, u16 count]` | `0x005084b0..0x00508534` | `0x00668140 -> KBuySell::Buy 0x006fd142..0x006fd8ea` | Server ignores `+0x01..+0x04` (hardcodes `ROOM_BAG = 2`, `-1`, `-1`). Validates `1 <= count <= 1000`, `CheckState(0x100)`, `npc->CheckState(8)`, `!CheckFlag(0x80)`, `0 <= shop_id < m_nHeight`, `player.m_nBuyIdx == shop_id`, valid `goods_id`, per-item currency & price via `KItem::GetBuyPrice` (`0x0074f0ba..0x0074f17f`: `item+0x4d8` `goods.txt` col 9 `coin > 0` => currency `1` Coin item at `0x006fd39c`, else currency `0` Silver with `subtotal = floor(base_price * (price_rate / 100.0))` at `0x0074f117..0x0074f135` plus city tax `floor(subtotal * (player+0x90be4 / 1000.0))` at `0x0074f143..0x0074f177`), eligibility (`0x0074f234`), and Bag space (`0x0076205e`/`0x00762d5e`; stackable items clamp stack at `30,000` `0x7530`). **Accept:** `S2C 0x31` (or `S2C 0x3b` stack merge) + `S2C 0x32 sub 0x02` (`BagSilverSync`). **Reject:** returns `0` (no Bag/Silver mutation; optional server chat notice) |
| **Sell Item** | `C2S` | `0x26` sub `0x04` (`Notify`) | `Fixed(6)` | `[0x26, 0x04, u32 item_id]` | `KUiShop` / `KUiTradeConfirmSell` -> `C2S 0x26` sender | `0x00664e91 -> KBuySell::Sell 0x006fd8ec..0x006fdbc4` | Resolves `item_id` via `KItemList::FindSame` (`0x00765e16`). Validates `CheckState(0x100)`, `npc->CheckState(8)`, `!CheckFlag(0x80)`, item sellable (`0x0074df46(1)`), and `player.m_nBuyIdx == shop_id`. Computes `KItem::GetSellPrice` (`0x0074f180`) × `stack_count` (`WORD [item+0x96]` if stackable). **Accept:** `EarnMoney` (`S2C 0x32 sub 0x02`), removes & **permanently destroys** item (`KItemList::Remove` `0x00763654` -> `S2C 0x32 sub 0x01`, `KItemSet::Remove` `0x00779e18`). **Reject:** returns `0` |
| **Repair Item (Normal)** | `C2S` | `0x26` sub `0x0c` (`Notify`) | `Fixed(6)` | `[0x26, 0x0c, u8 x, u8 y, u8 room, u8 mode_flag=0]` (`0 <= room <= 24`) | `KUiShop` / `KUiTradeConfirmRepair` | `0x0066556d..0x006656b8 -> KPlayer::RepairItem 0x004de98e` | Resolves item at `(room, x, y)`. Deducts repair silver (`S2C 0x32 sub 0x02`) and updates durability (`S2C 0x44` `ItemDurabilitySync`) |
| **Repair Item (Special Modes 1–4)** | `C2S` | `0x26` sub `0x10` / `0x11` / `0x12` (`Notify`) | `Fixed(6)` | `[0x26, sub, u8 x, u8 y, u8 room, u8 mode_flag]` | `KUiTradeConfirmRepair` | `0x006656bd..0x006657b1 -> KPlayer::SpecialRepairItem 0x004defbc`: `sub 0x10 -> mode 1`; `sub 0x11, flag 0 -> mode 2`; `sub 0x11, flag 1 -> mode 4`; `sub 0x12 -> mode 3` | Recursively handles container items (`0x004df085..0x004df0e7`), validates silver (`ROOM_BAG`), updates durability (`S2C 0x44`) and silver (`S2C 0x32 sub 0x02`) |
| **Identify Item (`JudgeBtn`)** | `C2S` / `S2C` | `C2S 0x2d` / `S2C 0x43` | `Fixed(5)` / `Fixed(21)` | `C2S: [0x2d, u32 item_id]` · `S2C: [0x43, u32 item_dw_id, u32 param, [u8; 6] magic_id, [u8; 6] magic_level]` | `cli 0x004e22b0` | `0x00669582 -> 0x004dd336 -> 0x0064e862` | Pays fee or consumes scroll, marks item identified, sends `S2C 0x43` (`IdentifyItemSync`). Distinct from shop open |
| **BuyBack** | — | **Not observed in this build** | — | None | `0` hits across `z_unpacked.exe`, `Shiina.dll`, `Engine.dll` (`KUiShop` has no BuyBack control) | `0` hits in `SO2GameSvrD_unpacked.bin`; `KBuySell::Sell` (`0x006fdb97..0x006fdbb4`) immediately deletes sold items from `KItemSet` | **Negative-result compliance (RE Workflow §6):** Verified `0` hits in ASCII (`buyback`/`saleback`), UTF-16LE, GBK (`回购`/`赎回`/`买回`), and TCVN3 (`mua l¹i`) across client & server binaries plus disassembly of `KBuySell::Sell`. Hypothesis: JX2-2021 has no engine-level buyback queue; any custom buyback would exist only in a server Lua script (tracked in `U-4`) |

---

## 4. FEAT-16 NPC Interaction Coordination Seam

Both Storage (`KUiStoreBox`) and Merchant Shops (`KUiShop`) are **server-driven outcomes of FEAT-16 NPC dialogue** (`KUiNpcDialog` -> `C2S` talk / select dialog answer -> server NPC Lua script calling `OpenBox()` or `Sale(shop_id, price_rate)`). To prevent orphaned capabilities or duplicate state between FEAT-15 and FEAT-16:

1. **Single Authoritative Open Seam (`GameSession`):**
   - FEAT-16 owns NPC click/talk/dialogue selection (`C2S` talk & option select) and emits nothing directly to `KUiStoreBox` or `KUiShop`.
   - When the server executes Lua `OpenBox()` or `Sale(...)`, it sends `S2C 0x32 sub 0x0e` or `S2C 0x32 sub 0x00`.
   - `GameSession::feed_network_frame` (`crates/jx2-app/src/game_session.rs:1098`) consumes both frames and transitions dedicated `StorageSessionState` and `MerchantShopState` machines — **the exact same server-authoritative pattern used by `S2C 0x32 sub 0x07 (0x0e, 1)` for `KUiStall` (`game_session.rs:1244-1255`)**.
2. **Existing Production Callers Shared by FEAT-15 & FEAT-16:**
   - Inbound decode: `GameSession::feed_network_frame` (`crates/jx2-app/src/game_session.rs:1098`) called by `ScreenHost::tick` (`crates/jx2-screens/src/host.rs:1986`).
   - Outbound encode: `GameSession::drain_outbound_packets` (`crates/jx2-app/src/game_session.rs:2000`) drained by `ScreenHost::tick` (`crates/jx2-screens/src/host.rs:1986`).
   - UI event & render host: `ScreenHost::handle_window_event` (`crates/jx2-screens/src/host.rs:548`), `ScreenHost::tick` (`crates/jx2-screens/src/host.rs:1986`), and `ScreenHost::draw_list` (`crates/jx2-screens/src/host.rs:2206`), invoked by `crates/jx2-screens/src/main.rs:189,197,199`.
   - Shared Inventory & Silver state: `Inventory` (`ROOM_BAG = 2`, `ROOM_STORAGE = 3`, `crates/jx2-item/src/inventory.rs:9`), `SilverLedger` (`crates/jx2-item/src/inventory.rs:60`), `GameSession::request_item_move` (`game_session.rs:1397`), `GameSession::request_item_split` (`game_session.rs:1461`).
3. **Mutual Exclusion & Movement Auto-Close:**
   - Because server `ClearDialogState` (`0x004e1e32`) clears both `0x800` (Storage) and `0x100` (Merchant) on movement/map transition, `GameSession::request_automove` / movement commands and map-change `S2C 0x22`/`0x23` MUST close any active local Storage or Merchant view (matching server authority).

---

## 5. Open Unknowns (`U-n`) & Reproducible Verification Probes

| ID | Owner (Slice / Task) | Gap | Current Impact & Safe Guardrail | Concrete Reproducible Verification Probe |
| :--- | :--- | :--- | :--- | :--- |
| **`U-1`** | `Slice B` (Storage domain state) | **Live Wire Sync of `m_nRepositoryCount` (`> 2` unlocked storage pages):** Default `2` pages (`5 × 14`) and `10`-page (`5 × 70`) max capacity are confirmed (`item-rooms-and-equipment.md`, `GetStoreBoxPageCount`/`SetStoreBoxPageCount` `0x0145c533`/`0x0145c548`), but the exact S2C packet/offset (`S2C 0x23`, `S2C 0x32`, or `S2C 0x50` task value) that updates client `KItemList+0x0` when a player expands storage is not yet observed | Default `unlocked_pages = 2` (clamped `2..=10`) works safely for baseline characters without permitting out-of-bounds moves to locked pages | Disassemble `SO2GameSvrD` `SetStoreBoxPageCount` Lua binding (scan `.text` for writes to `[KItemList+0x0]` and its S2C emitter) and cross-check `z_unpacked.exe` `0x004fd770..0x00504000` for callers writing `[KItemList+0x0]` or `KCoreShell::GetGameData(0x16/0x17)` |
| **`U-2`** | `Slice B` / `Slice C` (Storage lock UX) | **Exact Semantics of Secondary `box_state` Bits (`0x0010`, `0x0080`), Lock-Mask Values (`0x0200` vs `0x0400`) in `C2S 0x3c sub 4/5`, and Server Lua Policy (`\script\global\储物箱.lua`):** All 9 wire subcommands, MD5 format, and 23 feedback strings are observed, but the exact bitmask passed in `sub 4/5` `+0x42` for Bag vs Storage vs Equip lock and the force-unlock lapse duration (`ProcessUnlockLapse`) live in server Lua | Expose password Set/Change/Clear, Lock/Unlock, and Prepare/Cancel/Complete Force Unlock backed verbatim by `box_state` and `S2C 0x4b` result codes; do not hardcode server fee/lapse durations client-side | Inspect `Dev2021\GameServer2021\script\global\储物箱.lua` (if present) and disassemble `z_unpacked.exe 0x006fe210..0x006ff340` (`KUiStoreBox::WndProc` `BtnLock` / `BtnPassword` handlers) to record exact `u32` mask constants passed to `0x00503290`/`0x005032f0` |
| **`U-3`** | `Slice D` (Merchant pricing & repair) | **Non-Silver Coin Item `(g,d,p)` (`g_Server+0x130610..0x130614`), `GetSellPrice`, Repair Cost Formulas (`0x004de98e`/`0x004defbc`), and Client `TxtCess` Tax Sync:** `KItem::GetBuyPrice` (`0x0074f0ba..0x0074f17f`) is now **observed**: per-item currency is selected by `item+0x4d8` (`goods.txt` col 9 `coin > 0` => currency `1` Coin with `0` tax, else currency `0` Silver), Silver base price scales by `subtotal = floor(base_price * (price_rate / 100.0))` (`player+0x36c`, default `100`, `0x0074f117..0x0074f135`) plus city tax `floor(subtotal * (player+0x90be4 / 1000.0))` (`0x0074f143..0x0074f177`). Still unverified: `g_Server+0x130610..0x130614` coin-item `(g,d,p)` initializer, `KItem::GetSellPrice` (`0x0074f180`), repair silver formulas, and how `player+0x90be4` (`TxtCess`) is synced to the client | Ship full Silver (`coin == 0`) buy/sell/repair using `price_rate` scaling and server-authoritative settlement (`S2C 0x32 sub 0x02` / `S2C 0x44`); gate per-item `coin > 0` purchases behind an explicit UI badge/guard until `g_Server+0x130610..0x130614` is resolved | Disassemble `SO2GameSvrD` `0x0074f180` (`KItem::GetSellPrice`), `0x004de98e..0x004df9e7` (`RepairItem`/`SpecialRepairItem`), locate the initializer writing `g_Server+0x130610..0x130614`, and trace the S2C writer for `player+0x90be4` (`TxtCess`) |
| **`U-4`** | `Slice C` / `Slice E` (UI INI resolution & deferred shops) | **Exact Archive Paths for `储物箱.ini` / `npc买卖界面.ini`, `KUiEquipShop` Scope, and Custom Lua BuyBack Check:** Neither INI hashed under `\ui\ui32\` or `\ui\ui3\` in `ui.pak` (likely under a scheme subdirectory resolved by `g_UiSet`); `KUiEquipShop` (`equip_shop_goods.txt`) is a separate screen; no engine BuyBack exists | Render Storage and Merchant windows via `DawnUiShell` native layouts (matching `trade.rs`/`stall.rs` pattern) until `TASK-15-20` maps scheme INI paths; keep `KUiEquipShop` deferred to a dedicated task | Trace `z_unpacked.exe 0x006fea70` (`KUiStoreBox::Initialize`) and `0x006fb840` (`KUiShop::Initialize`) to read the exact `%s` prefix passed to `"%s\\npc买卖界面.ini"` / `"%s\\%s"`, then probe `ui.pak`/`update_c.pak` with `g_FileNameHash`; audit server NPC Lua scripts for any custom buyback dialog |

---

## 6. Proposed Implementation Slices

Each slice below is atomic, independently testable, and names its **recommended complexity**, **target crates/files**, **exact existing production caller**, and **assembly-layer seam test**. Slices **A -> B -> C** deliver Storage (`KUiStoreBox`); **A -> D -> E** deliver Merchant (`KUiShop`).

### Slice A — Protocol Fixes (`S2C 0x43`, `C2S 0x27`) & Storage/Merchant Wire Codecs
- **Recommended Complexity:** `High`
- **Target Crates & Files:**
  - `crates/jx2-protocol/src/opcode.rs` — rename `S2C 0x43` from `OpenSaleBoxSync` to `IdentifyItemSync` (`Fixed(21)`); add `S2cOpcode::BoxOperationSync = 0x4b` (`Fixed(10)`).
  - `crates/jx2-protocol/src/item.rs` — replace `S2cOpenSaleBoxSync` with `S2cIdentifyItemSync` (`item_dw_id: u32`, `param: u32`, `magic_id: [u8; 6]`, `magic_level: [u8; 6]`); fix `C2sPlayerBuyCmd` (`dest_y: u8`, `dest_x: u8`, `dest_room: u8`, `buy_idx: u8`, `count: u16`, removing/fixing the buggy `with_room_pos` helper and validating `1..=1000`); add `S2cOpenSaleSync` (`0x32/0x00`: `shop_id: u16`, `price_rate: u16`, default `100`), `S2cOpenStoreBoxSync` (`0x32/0x0e`), `S2cBoxOperationSync` (`0x4b`), `C2sBoxOperation` (`0x3c`, `Fixed(130)`, all subcommands `0..=8` + uppercase MD5 helper matching `KG_EDStringToMD5String`), `C2sSellItem` (`0x26/0x04`), and `C2sRepairItem` (`0x26/0x0c, 0x10, 0x11, 0x12`).
  - `crates/jx2-protocol/src/dispatcher.rs` — route `S2C 0x32 sub 0x00` & `0x0e`, `S2C 0x43`, `S2C 0x4b`, `C2S 0x3c`, and `C2S 0x26` Sell/Repair variants.
- **Production Caller:** `GameSession::feed_network_frame` (`crates/jx2-app/src/game_session.rs:1098`, decoding via `ProtocolDispatcher::decode_s2c`) and `ScreenHost::tick` (`crates/jx2-screens/src/host.rs:1986`, draining `GameSession::drain_outbound_packets` at `game_session.rs:2000` and encoding via `ProtocolDispatcher::encode_c2s`).
- **Assembly-Layer Seam Test:** Add framing and roundtrip tests in `crates/jx2-protocol/tests/item_tests.rs` and `crates/jx2-protocol/tests/dispatcher_integration_tests.rs` asserting: (1) a back-to-back TCP stream containing `S2C 0x32 sub 0x00` (6 B), `S2C 0x32 sub 0x0e` (6 B), `S2C 0x43` (21 B), and `S2C 0x4b` (10 B) frames and decodes without desync; (2) `C2sPlayerBuyCmd` encodes `count` at `+0x05..+0x07` and rejects `count == 0` / `count > 1000`; (3) `C2sBoxOperation` encodes exact 130-byte frames with 32-char uppercase MD5 hex padded to 64 B.

### Slice B — Storage Domain State (`ROOM_STORAGE`), Silver Transfer, & `GameSession` Storage Seam
- **Recommended Complexity:** `High`
- **Target Crates & Files:**
  - `crates/jx2-app/src/storage.rs` (new) & `crates/jx2-app/src/game_session.rs` — add `StorageSessionState` tracking server-authoritative `is_open` (`S2C 0x32 sub 0x0e`), `box_state: u32` bitfield, `unlocked_pages: u8` (default `2`, clamped `2..=10` pending `U-1`), `active_page: u8`, and last `BoxOperation` result feedback.
  - Wire `S2C 0x32 sub 0x0e`, `S2C 0x4b`, login query `C2S 0x3c sub 0`, and auto-close on movement/map-change.
  - Expose typed `GameSession` emitters: `storage_move_item` (validating `is_open` and `y < unlocked_pages * 7` before delegating to `request_item_move`), `storage_split_item` (validating `is_open` before `request_item_split`), `storage_exchange_silver(src_room, dst_room, amount)` (emitting `C2sExchangeMoney` `0x3b` only when `is_open` and within `SilverLedger` bounds), `storage_box_operation(...)` (emitting `C2sBoxOperation` `0x3c`), `close_storage_local()`, and read-only `StoragePanelView`.
- **Production Caller:** `ScreenHost::tick` (`crates/jx2-screens/src/host.rs:1986` calling `GameSession::feed_network_frame` at `game_session.rs:1098`) and `ScreenHost` storage UI handlers in `crates/jx2-screens/src/host.rs`.
- **Assembly-Layer Seam Test:** Integration test in `crates/jx2-app/tests/storage_session_tests.rs` driving raw S2C frames: (1) reject `storage_move_item` and `storage_exchange_silver` while `is_open == false`; (2) feed `S2C 0x32 sub 0x0e(box_state)` -> verify `is_open == true`, move Bag <-> Storage (`C2S 0x25` -> `S2C 0x33/0x0b` and rejection `S2C 0x32/0x16`), reject move to locked page (`page >= unlocked_pages`), deposit/withdraw silver (`C2S 0x3b` -> `S2C 0x4a` updating `SilverLedger`), submit `C2S 0x3c` password/lock op -> `S2C 0x4b` updating `box_state` and status text; (3) verify movement/map-change clears `is_open`.

### Slice C — `KUiStoreBox` Screen, Silver Transfer & Password/Lock Modals in `ScreenHost`
- **Recommended Complexity:** `Medium`
- **Target Crates & Files:**
  - `crates/jx2-screens/src/host/storage.rs` (new) — `KUiStoreBox` panel (`5 × 7` page grid mapped to `ROOM_STORAGE` via `y_room = page * 7 + y_ui`, page prev/next buttons respecting `unlocked_pages`, Gold/Silver/Copper storage balance display, Deposit/Withdraw silver modal, Password/Lock modal enforcing `3..=8` char length, and side-by-side F4 Bag coordination).
  - `crates/jx2-screens/src/host.rs` — mount `storage` module into `ScreenHost` (auto-open alongside F4 when `StoragePanelView.is_open` flips true, pointer/keyboard dispatch, `SmartEsc` close modal -> close `KUiStoreBox` locally with no C2S packet, draw pass).
- **Production Caller:** `crates/jx2-screens/src/main.rs:189,197,199` (`ScreenHost::handle_window_event`, `ScreenHost::tick`, `ScreenHost::draw_list`).
- **Assembly-Layer Seam Test:** End-to-end test in `crates/jx2-screens/tests/storage_screen_tests.rs` over loopback framed TCP + `ScreenHost` + `DawnUiShell` verifying: `S2C 0x32 sub 0x0e` opens both `KUiStoreBox` and F4 Bag; clicking page next/prev slices `ROOM_STORAGE` rows; deposit/withdraw clicks emit `C2S 0x3b` and render updated `S2C 0x4a` Gold/Silver/Copper totals; password modal enforces `3..=8` chars and emits 130-byte `C2S 0x3c` with uppercase MD5; `Esc` closes locally without spurious packets.

### Slice D — `buysell.txt`/`goods.txt` Catalog Loader & `GameSession` Merchant Shop Seam
- **Recommended Complexity:** `High`
- **Target Crates & Files:**
  - `crates/jx2-item/src/shop_catalog.rs` (new) — TSV parser for `\settings\buysell.txt` (`170` shop rows) and `\settings\goods.txt` (`4,490` entries) loaded through `jx2-vfs` (`VirtualFileSystem`) or loose settings path, mapping 0-based `shop_id` (TSV row `shop_id + 2`) `-> Vec<ShopGoodsEntry>` with 1-based -> 0-based cell conversion (`cell > 0 => goods_id = cell - 1`, empty cell => `-1`), preserving exact `buy_idx`, 0-based `goods_id`, `(genre, detail, particular, series)` (skipping col 5 `level` per `KBuySell::Init`), `price_copper` (zeroed when `coin > 0`), `coin`, `faction_repute`, and TCVN3->UTF-8 `name`.
  - `crates/jx2-app/src/shop.rs` (new) & `crates/jx2-app/src/game_session.rs` — add `MerchantShopState` (`is_open`, `shop_id`, `price_rate` default `100`, resolved page items with `price_rate`-scaled silver unit prices and per-item `coin > 0` coin-currency guard per `U-3`). Wire `S2C 0x32 sub 0x00` -> open shop, movement/map-change -> close shop. Expose `GameSession` emitters: `shop_buy(buy_idx, count)` (`C2S 0x27`, validating `is_open`, `1 <= count <= 1000`, per-item `coin == 0` silver pre-check scaled by `price_rate / 100.0`), `shop_sell(item_id)` (`C2S 0x26 sub 0x04`), `shop_repair(room, x, y, mode)` (`C2S 0x26 sub 0x0c/0x10/0x11/0x12`), `close_shop_local()`, and read-only `MerchantShopView`.
- **Production Caller:** `ScreenHost::tick` (`crates/jx2-screens/src/host.rs:1986` calling `GameSession::feed_network_frame` at `game_session.rs:1098`) and `ScreenHost` merchant UI handlers in `crates/jx2-screens/src/host.rs`.
- **Assembly-Layer Seam Test:** Integration tests in `crates/jx2-item/tests/shop_catalog_tests.rs` (verifying real `buysell.txt`/`goods.txt` fixture parsing, `cell - 1` shop-row -> goods-row resolution, and `coin > 0` price zeroing) and `crates/jx2-app/tests/shop_session_tests.rs` driving raw S2C frames: `S2C 0x32 sub 0x00(shop_id, 100)` opens shop (and verifies `price_rate` scaling + per-item `coin > 0` guard) -> `shop_buy` emits `C2S 0x27` and commits on `S2C 0x31` + `S2C 0x32/0x02`; `shop_sell` emits `C2S 0x26/0x04` and commits on `S2C 0x32/0x01` + `S2C 0x32/0x02`; `shop_repair` emits `C2S 0x26/0x0c` and updates durability on `S2C 0x44` + `S2C 0x32/0x02`; `S2C 0x43` (`IdentifyItemSync`) does NOT open a shop.

### Slice E — `KUiShop` Screen, Confirm Buy/Sell/Repair Modals & `ScreenHost` Wiring
- **Recommended Complexity:** `Medium`
- **Target Crates & Files:**
  - `crates/jx2-screens/src/host/shop.rs` (new) — `KUiShop` panel (paginated goods grid resolved from `MerchantShopView` displaying `price_rate`-scaled silver prices, Buy/Sell/Repair mode toggles matching `BuyBtn`/`SellBtn`/`RepairBtn`, quantity confirm modal for Buy `1..=1000`, sell confirm modal matching `KUiTradeConfirmSell`, repair confirm modal matching `KUiTradeConfirmRepair`, per-item `coin > 0` disabled-badge guard per `U-3`, and side-by-side F4 Bag click-to-sell/repair routing).
  - `crates/jx2-screens/src/host.rs` — mount `shop` module into `ScreenHost` (auto-open alongside F4 on `S2C 0x32 sub 0x00`, pointer/keyboard dispatch, `SmartEsc` cancel mode/modal -> close `KUiShop` + F4 locally without C2S packet, draw pass).
- **Production Caller:** `crates/jx2-screens/src/main.rs:189,197,199` (`ScreenHost::handle_window_event`, `ScreenHost::tick`, `ScreenHost::draw_list`).
- **Assembly-Layer Seam Test:** End-to-end test in `crates/jx2-screens/tests/shop_screen_tests.rs` over loopback framed TCP + `ScreenHost` + `DawnUiShell` verifying: `S2C 0x32 sub 0x00` opens `KUiShop` + F4 Bag populated from `ShopCatalog`; clicking an item and confirming quantity emits `C2S 0x27` with exact `buy_idx`/`count` and updates Bag/Silver on `S2C 0x31` + `S2C 0x32/0x02`; Sell mode + Bag item click -> confirm emits `C2S 0x26/0x04`; Repair mode + item click emits `C2S 0x26/0x0c`; `Esc` cancels active mode first, then closes `KUiShop` locally.

---

## 7. Reproduction Commands

```powershell
# 1. Verify canonical binary & table SHA-256 hashes
Get-FileHash -Algorithm SHA256 `
  'C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe', `
  'D:\Games\Volam\Client-2021-Offline-Original\Shiina.dll', `
  'D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin', `
  'D:\Games\Volam\Dev2021\GameServer2021\settings\buysell.txt', `
  'D:\Games\Volam\Dev2021\GameServer2021\settings\goods.txt'

# 2. Client disassembly anchors (z_unpacked.exe & Shiina.dll)
$obj = 'C:\msys64\ucrt64\bin\objdump.exe'
$z   = 'C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe'
$sh  = 'D:\Games\Volam\Client-2021-Offline-Original\Shiina.dll'
& $obj -d -M intel --start-address=0x004e22b0 --stop-address=0x004e2380 $z  # S2C 0x43 = IdentifyItemSync (NOT OpenSaleBoxSync)
& $obj -d -M intel --start-address=0x004e78d0 --stop-address=0x004e7910 $z  # S2C 0x32 sub 0x00 -> KBuySell::OpenSale
& $obj -d -M intel --start-address=0x004e7fb0 --stop-address=0x004e8002 $z  # S2C 0x32 sub 0x0e -> KItemList::SetBoxState + OpenStoreBox
& $obj -d -M intel --start-address=0x004e26e0 --stop-address=0x004e2760 $z  # S2C 0x4b -> KItemList::OnBoxOperation + CDC(0x49)
& $obj -d -M intel --start-address=0x004cc5d3 --stop-address=0x004cc5df $z  # KBuySell::Init buysell.txt m_nHeight = total_rows - 1
& $obj -d -M intel --start-address=0x004cc789 --stop-address=0x004cc821 $z  # KBuySell::Init buysell.txt cell - 1 conversion
& $obj -d -M intel --start-address=0x004cca70 --stop-address=0x004ccb20 $z  # KBuySell::OpenSale -> CDC(0x17, 0, 1) -> KUiShop
& $obj -d -M intel --start-address=0x004bf9e0 --stop-address=0x004bf9f9 $z  # OpenStoreBox -> CDC(0x2b, 0, 0) -> KUiStoreBox
& $obj -d -M intel --start-address=0x00503160 --stop-address=0x00503844 $z  # Client BoxOperation helpers, C2S 0x3c wrappers, S2C 0x4b handler
& $obj -d -M intel --start-address=0x00507bd0 --stop-address=0x00507c89 $z  # Client C2S 0x3c (130 B) packet builder
& $obj -d -M intel --start-address=0x005084b0 --stop-address=0x00508535 $z  # Client C2S 0x27 (7 B) PlayerBuyCmd packet builder
& $obj -d -M intel --start-address=0x006dbc00 --stop-address=0x006dbd20 $z  # KUiSetNewPassword: 3..=8 len + KG_EDStringToMD5String
& $obj -d -M intel --start-address=0x006fa940 --stop-address=0x006fa9d5 $z  # KUiShop::CloseWindow (local close)
& $obj -d -M intel --start-address=0x006fb980 --stop-address=0x006fba6b $z  # KUiShop::OpenWindow + KUiItem
& $obj -d -M intel --start-address=0x006fd820 --stop-address=0x006fd86a $z  # KUiStoreBox::CloseWindow (local close)
& $obj -d -M intel --start-address=0x006ff350 --stop-address=0x006ff431 $z  # KUiStoreBox::OpenWindow + KUiItem
& $obj -d -M intel --start-address=0x100c2bb0 --stop-address=0x100c2cc5 $sh # Shiina.dll!KG_EDStringToMD5String
& $obj -s --start-address=0x101008a8 --stop-address=0x101008e8 $sh          # Uppercase "%02X" MD5 format string

# 3. Server disassembly anchors (SO2GameSvrD_unpacked.bin, x86-64, VMA 0x400000)
$s = 'D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin'
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x0064e862 --stop-address=0x0064e917 $s  # S2C 0x43 IdentifyItemSync emitter
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x0064e984 --stop-address=0x0064e9f2 $s  # S2C 0x4b BoxOperationSync emitter
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x0064f2da --stop-address=0x0064f336 $s  # S2C 0x32 sub 0x0e OpenStoreBox emitter
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x00664e91 --stop-address=0x00664f33 $s  # C2S 0x26 sub 0x04 Sell
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x0066556d --stop-address=0x006657b6 $s  # C2S 0x26 sub 0x0c/0x10/0x11/0x12 Repair
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x00668140 --stop-address=0x006681d8 $s  # C2S 0x27 PlayerBuyCmd
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x006698ce --stop-address=0x00669ca4 $s  # C2S 0x3b ExchangeMoney & C2S 0x3c BoxOperation
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x006fc5d5 --stop-address=0x006fc8c8 $s  # KBuySell::Init goods.txt m_nItemCount, col 5 skip, coin>0 zeroes price
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x006fccd6 --stop-address=0x006fcf10 $s  # KBuySell::Init buysell.txt m_nHeight & cell - 1 conversion
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x006fd142 --stop-address=0x006fdd33 $s  # KBuySell::Buy, Sell, OpenSale (price_rate at player+0x36c)
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x0074f0ba --stop-address=0x0074f180 $s  # KItem::GetBuyPrice (coin>0 vs Silver * price_rate/100 + tax)
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x00e47e30 --stop-address=0x00e47e95 $s  # Lua Sale (default price_rate=0x64, shop_id=arg1-1)
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x0076635e --stop-address=0x007663c8 $s  # ExchangeMoney CheckState(0x800) guard
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x00767216 --stop-address=0x00767293 $s  # ExchangeItem CheckState(0x800) guard
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x0076d3dc --stop-address=0x0076d628 $s  # box_state bitfield & SyncBoxState
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x00e38000 --stop-address=0x00e380b1 $s  # Lua OpenBox -> SetState(0x800, 1) + S2C 0x32/0x0e
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x004e1e32 --stop-address=0x004e1ef8 $s  # ClearDialogState clearing 0x800 & 0x100
```

## Addendum (2026-12-04) — FEAT-16 live binary & PAK resolution of `U-1..U-4`

Verified against `z_unpacked.exe` (`SHA-256 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`), `SO2GameSvrD_unpacked.bin` (`SHA-256 ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`), `ui.pak` (`SHA-256 be00f3ec6cd1674b59cb5860e2f3169358ef3ae92d48e407a7fa7438d9f7444e`), `shiina.pak` (`SHA-256 d7b30c79486689b0d2fe1b668b5d41124a241e1261b6d0db5107e8896eaaff8b`), and `settings_c.pak` (`SHA-256 883907ad39fb1133243a46839918ecd45fc488a8a5f0bac619b0e94b5fa61d23`):

1. **`U-1` (`m_nRepositoryCount` S2C sync — Negative-Result Protocol §6, Observed):** `SetStoreBoxPageCount` (`SO2GameSvrD` `0x0145c548`, `file_off = 0x105c548`) has `0` RIP-relative `lea` xrefs in `.text` (`0x00400000..0x01450000`) and `0` pointer hits in `.data.rel.ro` across both raw qword and RIP-displacement scans. `KUiExtendBox` (`vt 0x00893cec`) loads `\ui\第三版\扩展箱子.ini`, while `StorageSessionState::unlocked_pages` safely retains its `2..=10` clamp until a live server script exercises repository expansion.
2. **`U-2` (`box_state` bitfield at `[storebox+0x4cf4]` — Observed):** `SO2GameSvrD` `0x0076d3dc..0x0076d538` formats `"[Box] L%01d%01d%01d E%01d S%01d P%01d G%01d"` (`0x013eb898`):
   - `L1 = (box_state & 0x0001) != 0` (box locked), `L2 = (box_state & 0x0200) != 0` (secondary lock), `L3 = (box_state & 0x0400) != 0` (tertiary lock),
   - `E = (box_state & 0x0002) != 0` (equipment lock), `S = (box_state & 0x0004) != 0` (password configured), `P = (box_state & 0x0008) != 0` (password reset/change pending), `G = (box_state & 0x0010) != 0` (gold/silver lock).
   - `0x0076d5d2 -> 0x0064e984` emits 10-byte `S2C 0x4b` (`[0x4b, op_code:u8, box_state:u32 LE, result_code:u32 LE]`).
3. **`U-3` (Merchant `GetSellPrice`, tax `TxtCess`, coin override, and `RepairItem` — Observed):**
   - `SO2GameSvrD` `KItem::GetSellPrice` (`0x0074f180..0x0074f232`) + `KItem::GetBaseSellPrice` (`0x0074dda2..0x0074df35`): if `[item+0x4d8] > 0` (coin item), returns coin override with `tax = 0`; if `[item+0x62c] != 0` (unsellable), returns `0`; otherwise scales `[item+0x4d0]` (`base_price`) by `cur_durability / max_durability` (when `max_durability > 0`), divides by `2` when `([item+0x624] & 1) == 0` (else `1`), computes `tax = trunc((cess_permille_u16 / 1000.0) * base_sell_price)` (`[player+0x90be4]`, `1000.0` IEEE-754 double at `0x013e9a48`), and returns `base_sell_price.saturating_sub(tax)`.
   - `SO2GameSvrD` `KPlayer::RepairItem` (`0x004de98e..0x004ded40`): rejects undamaged items (`cur_dur >= max_dur`), deducts silver / repair reagent (`[player+0x87138..0x8713c]`), restores `[item+0x96] = [item+0x8a]`, and emits `S2C 0x44` (`ItemDurabilitySync`, `0x0064e132`).
4. **`U-4` (`KUiEquipShop` token/exchange shop — Observed):**
   - Client class `KUiEquipShop`: RTTI `0x008fcafc`, vtable `0x0088d95c`, singleton `ds:0x00baf624`, `OpenWindow` `0x006652a0`, `LoadScheme` `0x00665240`, `UpdateData` `0x006653b0` (`GetGameData(0xb3, shop_id, &out)` @ `0x00665418`), `WndProc` `0x00664be0`. Loads **`\ui\第三版\黑店.ini`** (`g_FileNameHash = 0x6d508f6f` in `ui.pak`, `off=583771, usz=7043`).
   - Server trigger: `script\equip_shop\equip_shop_head.lua:89,93` calls `SendScript2Client(format("Open([[EquipShop]], %d, [[%s]]);", nShopId, szTitle))`. `SO2GameSvrD` `0x006505a6..0x00650655` emits **`S2C 0x7a`** (`DoScript`, `g_nProtocolSize[0x7a] = -1` at `0x008f7774`, client handler `0x004e3fa0 -> CoreDataChanged(0x7c, buf+5, wLength-4)` -> Lua `Open` `0x0064ba26 -> 0x006652a0`): `[0x7a, wLength:u32 LE (= script_len + 4), script_bytes...]`.
   - Client VFS catalogs (`0x0044e355..0x0044f1b2`, strings `0x00863fc0..0x00864130`): `\settings\item\equip_shop\equip_shop.txt` (`0xdac15156`: `ID`, `Remark`, `Good_0..Good_1000`), `\settings\item\equip_shop\equip_shop_goods.txt` (`0x8a31ed02`: `ID`, `Title`, `AwrdItem`, `NeedSex`, `NeedBody`, `NeedRoute`, `AwardTimes`, `ExchangeMode`, `TimeLimitHours`), and `\settings\item\equip_shop\equip_shop_exchange.txt` (`0x2bdf6c67`: `ID`, `Type`, `Title`, `BaguaFlag`, `BangdingFlag`, `BatchNum`, `LimitTaskValue_0..1`, `CostTaskValue_0`, `LimitDesc`, `CostItem_0..4`, `CostVMoney_0..2`) — all verified in `shiina.pak`, `settings_c.pak`, `settings.pak`, and `update_c.pak`.
   - Purchase / exchange wire packet (`OperationRequest(0xb2)` @ `0x0041c4f8 -> 0x0050ccf0..0x0050cdd6`, server `NotifyBig` sub `3` @ `0x00664225`): 10-byte **`C2S 0x55` (`C2sNotifyBig` `sub_opcode = 0x03`)** with `param1 = ((shop_id & 0x1fff) << 20) | (good_id & 0x001f_ffff)` and `param2 = ((u32::from(count) & 0xffff) << 16) | (u32::from(exchange_id) & 0xffff)`.

```powershell
$obj = 'C:\msys64\ucrt64\bin\objdump.EXE'
$c = 'C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe'
$s = 'D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin'
& $obj -d -M intel --start-address=0x004e3fa0 --stop-address=0x004e3fcd $c  # S2C 0x7a DoScript handler
& $obj -d -M intel --start-address=0x0064ba26 --stop-address=0x0064baba $c  # Lua Open([[EquipShop]], shop_id, title)
& $obj -d -M intel --start-address=0x006652a0 --stop-address=0x00665450 $c  # KUiEquipShop::OpenWindow & UpdateData (0xb3)
& $obj -d -M intel --start-address=0x0050ccf0 --stop-address=0x0050cdd6 $c  # EquipShop buy -> C2S 0x55 sub 0x03
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x006505a6 --stop-address=0x00650658 $s  # S2C 0x7a emitter
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x0074f180 --stop-address=0x0074f232 $s  # KItem::GetSellPrice & tax
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x004de98e --stop-address=0x004ded40 $s  # KPlayer::RepairItem
```


## Addendum (2026-12-04 — RE Review Corrections)

1. **`C2S 0x55` sub `0x03` (`EquipShop` buy) bit-packing widths (`SO2GameSvrD` `0x00664225..0x00664269`, `observed`):**
   - Server unpacks: `shop_id = param1 >> 20` (**12 bits**, `0x000..=0x0fff`), `good_id = param1 & 0x000f_ffff` (**20 bits**, `0x00000..=0x000f_ffff`), `exchange_id = param2 & 0xffff`, `count = param2 >> 16`.
   - The previous addendum's `(shop_id & 0x1fff) << 20 | (good_id & 0x001f_ffff)` overlapped bit 20 and overflowed bit 32; Rust encoders must pack `param1 = ((shop_id & 0x0fff) << 20) | (good_id & 0x000f_ffff)` (and reject `shop_id > 0x0fff`, `good_id == 0 || good_id > 0x000f_ffff`, or `exchange_id == 0`). Note client `0x0050cd38`/`0x0050cd4f` checks `<= 0x1fff` / `<= 0x1fffff` before `shl edx, 0x14; or edx, good_id`.
2. **`KItem::GetSellPrice` (`0x0074f180`) & `KItem::GetBaseSellPrice` (`0x0074dda2..0x0074df44`) semantics (`observed`):**
   - `coin_override` (`[item+0x4d8] > 0`) is checked **first** in `GetSellPrice` (`0x0074f198`) before calling `GetBaseSellPrice`.
   - Inside `GetBaseSellPrice`: `[rbp-0x14]` starts as `[item+0x4d0]` (`base_price`). If `BYTE [item+0x62c] != 0` (`0x0074de3d..0x0074de46`), it jumps to `0x0074df36` and returns **full `base_price`** (bypassing durability scaling and `/ 2` division), **NOT `0`**.
   - Actual unsellable gating lives in `KBuySell::Sell` (`0x006fda1c..0x006fda45`) via `KItem::CanOperate(item, 1, 0, 0)` (`0x0074df46` -> jump table `0x013e81f0[1] = 0x0074dfa9`, checking item restriction bitflags such as `0x10` / `0x20000`).
   - When `[item+0x62c] == 0` and template `max_dur` (`[rbp-0x7c]`) `<= 0`, `0x0074def2` sets price to `0`; when `max_dur > 0`, `0x0074de64..0x0074def0` applies overflow-safe durability scaling (`if base_price / 5 > max_dur { (base_price / max_dur) * cur_dur } else { (base_price * cur_dur) / max_dur }`) before dividing by `1` (if `([item+0x624] & 1) != 0`) or `2`.
3. **`KUiExtendBox` INI note (`U-1`, `observed`):** `z_unpacked.exe` references `"扩展箱子.ini"` (`0x00893d40`), whose `\ui\第三版\扩展箱子.ini` hash (`0x80590a1c`) is absent from `ui.pak` / `update_c.pak` (further confirming `KUiExtendBox` is unused in this client build).

## Addendum (2026-12-16) — `S2C 0x7a` (`BattleReportSync`) vs `S2C 0x28/08` (`SendScript2Client`) Correction

1. **Line 309 protocol correction (`observed`):** `SO2GameSvrD 0x006505a2` (`S2C 0x7a`) emits `_PlayerBattleRankS` (`0x01476880`) via `0x00a2c976` as binary **`BattleReportSync`** (client `0x004e3fa0 -> CDC 0x7c -> 0x0063491e -> KUiBattle 0x006c4210(1) -> 0x0072c880`), **not** `DoScript` / `EquipShop` open.
2. **Actual `EquipShop` trigger path (`observed`):** `script\equip_shop\equip_shop_head.lua:89,93` calls `SendScript2Client("Open([[EquipShop]], ...)")`, which routes through **`S2C 0x28 msg_type == 8`** (`0x004e543c -> CDC 0x8d -> 0x00634f14 -> KShortcutKeyCentre::ExcuteScript 0x00644770 -> Lua Open 0x0064b250` table `0x008fbba0` index `0x2e: "EquipShop"` -> `KUiEquipShop::OpenWindow 0x006652a0`).
3. See [`server-driven-ui-and-s2c-multiplexers.md`](server-driven-ui-and-s2c-multiplexers.md) §1 for full proof and the 70-entry Lua `Open(...)` table.
