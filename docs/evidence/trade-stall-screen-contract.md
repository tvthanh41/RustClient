# Evidence: Trade and Stall Screen Contracts

- **Binary (client):** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`19,681,280` bytes, `SHA-256: 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`)
- **Binary (server):** `C:\Users\Thanh\AppData\Local\Temp\SO2GameSvrD_unpacked_noshdr.bin` (`26,586,944` bytes, `SHA-256: 11132859a08870661330ead8325612e62b48166527b70eb1243a2a3ded688648`; code VAs cross-checked identical to `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin`, `25,399,296` bytes, `SHA-256: ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`, loaded at base `0x00400000`)
- **Date:** `2026-11-29`
- **Confidence:** Observed (x86-32 client and x86-64 server disassembly + `.rdata` strings on both binaries; remaining unverified items are explicitly owned as `U-1`..`U-4` in Section 5)
- **Reproduce:** PowerShell `Get-FileHash` + `objdump` commands in Section 7
- **Used by:** `TASK-15-18`, future FEAT-15 Trade & Stall implementation tasks
- **Cross-references:**
  - [`docs/evidence/kui-type-and-config-inventory.md`](kui-type-and-config-inventory.md) (B3: `KUiTrade`, `KUiStall`, `KUiStallManage`, `KUiTradeConfirmMarkPrice`)
  - [`docs/evidence/item-sync-and-move-protocol.md`](item-sync-and-move-protocol.md) (`S2C 0x31`, `S2C 0x32`, `C2S 0x25`)
  - [`docs/evidence/item-rooms-and-equipment.md`](item-rooms-and-equipment.md) (Room IDs `0..9`, `24`, `33`)
  - [`docs/evidence/overhead-nameplate-and-stall-draw.md`](overhead-nameplate-and-stall-draw.md) (Stall overhead state & banner rendering)
  - [`docs/evidence/screen-runtime-assembly.md`](screen-runtime-assembly.md) (R4: `ScreenHost`, `DawnUiShell`, `GameSession` ownership)

---

## 1. Pre-Flight Rust Anchor Audit

The task specification references `crates/jx2-protocol/src/packets/item.rs` and `crates/jx2-protocol/src/packets/player.rs`. In the current workspace those modules live at `crates/jx2-protocol/src/item.rs` and `crates/jx2-protocol/src/player.rs`. Auditing all anchors against the canonical binaries uncovered the following protocol, model, and comment defects that **must be resolved before implementing Trade or Stall screens**:

| Anchor | Current Workspace State | Binary Fact (Observed) | Impact |
| :--- | :--- | :--- | :--- |
| `crates/jx2-protocol/src/player.rs:43-81` | `MoneyCandidate` (`U-6`) parses `S2C 0x23 +0xf0..+0xf9` (`u8 kind`, `u32 value_lo`, `u32 value_hi`) as suspected silver/gold; `+0x3f` (`attr_2_payload`) and `+0x43` (`attr_3_payload`) are tagged `U-1` | **`+0xf0..+0xf9` is Anti-Addiction / Playtime Fatigue** (`player+0x65f0`, 3h/5h thresholds, also synced by `S2C 0x8d`). **`+0x3f` is Bag Silver (Room `2`) and `+0x43` is Storage Silver (Room `3`)** (Section 2) | Any Trade/Stall UI reading `MoneyCandidate` would display online-time seconds instead of silver. Must decode `+0x3f`/`+0x43` + `S2C 0x32 sub 0x02/0x21` |
| `crates/jx2-protocol/src/opcode.rs` (`S2C 0x42`) | Named `PlayerReputeSync` with `Fixed(10)` | **`S2C 0x42` is `SystemMessageId`** (`Fixed(3)`: `[0x42, u16 msg_id]`), carrying Trade success (`0x07`), cancel (`0x0a`/`0x0b`), failure (`0x0c`..`0x0f`), and invite decline (`0x44e`) | Wrong fixed length (`10` vs `3`) desynchronizes the TCP frame stream whenever a Trade result arrives |
| `crates/jx2-protocol/src/opcode.rs` (`S2C 0x45`) | Named `PlayerRankSync` | **`S2C 0x45` is `TradeStartSync`** (`Fixed(6)`: `[0x45, u8 partner_level_or_zero, u32 partner_dw_id]`), opening (`!= 0`) or closing (`0`) `KUiTrade` | Trade session open/close cannot be decoded |
| `crates/jx2-protocol/src/opcode.rs:571-572,608-681` (`S2C 0x46`, `0x47`) | **Missing** from `S2cOpcode` and `S2cOpcode::length_spec` | **`S2C 0x46` = `TradeApplySync`** (`Fixed(5)`: `[0x46, u32 requester_dw_id]`); **`S2C 0x47` = `TradeStateSync`** (`Fixed(2)`: `[0x47, u8 state]`) | Incoming trade invites, partner lock/confirm, and trade close are unframeable/undecodable |
| `crates/jx2-protocol/src/opcode.rs:572` (`S2C 0x48`) | Named `TradeStateSync` (`Fixed(5)`) | **`S2C 0x48` is `TradeMoneySync`** (`Fixed(5)`: `[0x48, i32 partner_silver]`) | Length (`5`) is right, but semantic name is swapped with `0x47` |
| `crates/jx2-protocol/src/opcode.rs` (`C2S 0x41..0x45`) | Named `StallApplyStart` (`0x41`), `StallReplyStart` (`0x42`, `VariableU16AtOffset1`), `StallPutItem` (`0x43`), `StallGetItem` (`0x44`), `StallStateChange` (`0x45`) | **All five names (and `0x42`'s framing) are wrong:** `0x41` = `StallSetSellAdv` (`Fixed(33)`), `0x42` = `StallMarkPrice` (`VariableU32AtOffset1`, `9 + 8*count` B), `0x43` = `StallSetSellState` (`Fixed(5)`), `0x44` = `StallViewStall` (`Fixed(5)`), `0x45` = `StallBuy` (`Fixed(13)`) | Every Stall C2S packet would encode wrong semantics or corrupt framing (`0x42` uses `u32 wLen`, not `u16`) |
| `crates/jx2-protocol/src/opcode.rs` (`C2S 0x3b`, `S2C 0x4a`, `0x59`, `0x5b`) | Not decoded in `dispatcher.rs` (some missing from opcode tables) | `C2S 0x3b` (`Fixed(7)`), `S2C 0x4a` (`Fixed(7)`), `S2C 0x59` (`Fixed(37)` `StallAdvSync`), `S2C 0x5b` (`VariableU32AtOffset1` `StallRestoreSync`) | Required for bag/repo silver move, stall banners, and login stall restoration |
| `crates/jx2-protocol/src/item.rs:1057` | Comment states `C2sTradeStateChange` `new_state == 0` is "Unlock" | **`0` = Cancel Trade** (immediately aborts trade for both players). Once locked (`1`), there is **no unlock transition** (`0`=Cancel, `1`=Lock, `2`=Confirm) | Implementing an "Unlock" button sending `0` would silently cancel the trade |
| `crates/jx2-protocol/src/item.rs:69,207` | `S2cItemSync.price: u32` decoded at `+0x33..+0x37` | **Verified correct:** client `0x004e6751` reads `[pkt+0x33]` and calls `KItem::SetStallPrice` (`0x004eee10`); server `0x0064bcf4` writes item stall price into `+0x33` when syncing Room `9` (`StallViewStall`) | Ready to reuse; needs propagation into `jx2-item` item metadata |
| `crates/jx2-item/src/inventory.rs:6-46` | Declares Rooms `0, 1, 2, 3, 24, 33` only; no silver balance | Missing **`ROOM_TRADE_SELF = 5`** (`3×5`), **`ROOM_TRADE_PARTNER = 6`** (`3×5`), **`ROOM_STALL_SELL = 7`** (`5×7`), **`ROOM_STALL_BUY = 9`** (`5×7`), and Bag/Storage silver state | Trade and Stall grids cannot be placed in `Inventory` until those rooms are registered |
| `crates/jx2-world/src/entity.rs:277,280` | `WorldEntity` already stores `secondary_name: String` (`:277`) and `stall_state: u8` (`:280`, from `S2C 0x25` / `S2C 0x6d`) | `S2C 0x59` (`cli 0x004ecdb0 -> KNpc::SetStallName 0x004abc00`) writes `KNpc+0x2ac` (`secondary_name` / stall banner) | `GameSession` only needs to apply `S2C 0x59` onto `WorldEntity.secondary_name` |

---

## 2. Currency Ownership & `MoneyCandidate` (`U-6`) Resolution

> **Rule for all Trade & Stall implementation slices:** Every silver/gold amount displayed in `KUiTrade`, `KUiStallManage`, `KUiStall`, `KUiTradeConfirmMarkPrice`, or `KUiItem` MUST bind to the authoritative Copper-denominated Silver pipeline below. **`MoneyCandidate` (`U-6`) MUST NEVER be read as currency.**

### 2.1 Definitive Disproof of `MoneyCandidate` (`U-6`) as Currency

In `crates/jx2-protocol/src/player.rs:43-81`, `S2C 0x23` bytes `+0xf0..+0xf9` (`u8 kind`, `u32 value_lo`, `u32 value_hi`) were provisionally named `MoneyCandidate` (`U-6`). Disassembly proves this slice is the **Anti-Addiction / Playtime Fatigue** state:

1. **Server `S2C 0x23` packer (`SO2GameSvrD 0x00649092..0x006490bf`):** copies `[player+0x6838]` (`u8` -> `+0xf0`), `[player+0x683c]` (`u32` -> `+0xf1`), and `[player+0x6840]` (`u32` -> `+0xf5`). The server packs those exact same three player fields into `S2C 0x8d` (`0x0064926e`, 13 bytes).
2. **Client `S2C 0x23` handler (`z_unpacked.exe 0x004e2df9..0x004e2e21`):** invokes `FUN_005a6d50(player + 0x65f0, kind, value_lo, value_hi)`.
3. **Consumer methods on `player + 0x65f0` (`z_unpacked.exe 0x005a6d80..0x005a6df0`):** test `kind != 0` and compare `[this+0x04]` (`value_lo`, accumulated online seconds) against **`0x2a30` (`10,800`s = 3 hours)** at `0x005a6d9b` (50% gain threshold) and **`0x4650` (`18,000`s = 5 hours)** at `0x005a6ddb` (0% gain threshold).

**Action:** Deprecate/rename `MoneyCandidate` to `AntiAddictionState` (retiring `U-6` as a currency hypothesis) and remove any currency dependency on `S2C 0x23 +0xf0..+0xf9`.

### 2.2 Authoritative Silver Pipeline (100% Observed)

- **Storage Type & Cap:** Signed 32-bit copper count (`i32`), validated in `0..=2,000,000,000` (`0x77359400`) by client `KItemList::SetMoney` (`z_unpacked.exe 0x00500da0`, writing `m_Room[room].m_nMoney` at `player + 0x250 + room * 0x14`: Bag Room `2` = `player+0x278`, Storage Room `3` = `player+0x28c`).
- **Display Denomination (`z_unpacked.exe 0x00702230`, `0x007022f0` in `KUiTrade`):** Base unit is **Copper (Đồng)**:
  - `gold   = amount / 10_000` (Vàng / Kim)
  - `silver = (amount % 10_000) / 100` (Bạc / Lượng)
  - `copper = amount % 100` (Đồng)
  - Recomposition: `amount = gold * 10_000 + silver * 100 + copper` (clamped to `0..=2_000_000_000`).

| Flow | Opcode | Length / Framing | Wire Layout | Server Anchor | Client Anchor | Semantics |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| Initial Bag Silver (Room `2`) | `S2C 0x23` (`+0x3f`) | Inside `PlayerNormalSync` | `i32` LE at `+0x3f..+0x43` (currently `attr_2_payload`, resolves `U-1` in `player.rs:164`) | `0x00648e26` (`KItemList::GetMoney(2)` `0x004d4984`) | `0x004e2e3f` (`KItemList::SetMoney(2, val)` `0x00500da0`) | Authoritative initial bag silver on world entry |
| Initial Storage Silver (Room `3`) | `S2C 0x23` (`+0x43`) | Inside `PlayerNormalSync` | `i32` LE at `+0x43..+0x47` (currently `attr_3_payload`) | `0x00648e44` (`KItemList::GetMoney(3)`) | `0x004e2e57` (`KItemList::SetMoney(3, val)`) | Authoritative initial repository silver on world entry |
| Live Bag Silver Update | `S2C 0x32` sub `0x02` | `Fixed(6)` | `[0x32, 0x02, i32 new_bag_silver]` | `0x0064cd64` (called by `EarnMoney` `0x004de6ae`, `PayMoney` `0x004de77e`) | `0x004e7972` -> `SetMoney(2, new)` + `CDC(0x07)` | Replaces bag silver; client diffs old vs new and logs TCVN3 `"B¹n nhËn ®­îc "` (`0x00942da8`) or `"B¹n bÞ trõ "` (`0x00942ca8`) |
| Live Storage Silver Update | `S2C 0x32` sub `0x21` | `Fixed(6)` | `[0x32, 0x21, i32 new_repo_silver]` | `0x0064cdae` | `0x004e7b40` -> `SetMoney(3, new)` | Replaces storage silver |
| Bag <-> Storage Transfer Request | `C2S 0x3b` | `Fixed(7)` | `[0x3b, u8 src_room, u8 dst_room, i32 amount]` | `0x006698ce` | `KItemList` exchange sender | Moves silver between Room `2` and Room `3` |
| Bag <-> Storage Transfer Confirm | `S2C 0x4a` | `Fixed(7)` | `[0x4a, u8 src_room, u8 dst_room, i32 amount]` | `0x006698ce` path | `0x004e2680` -> `0x004ffeb0` | Server-confirmed transfer between rooms |

### 2.3 Extra Trade Currencies (Gated Pending `U-1`)

`KUiTrade` also contains inputs for `SelfHighYinpiao`, `SelfLowYinpiao`, and a feature-flagged special currency (`ds:0x009be610`, controlled by `S2C 0x23 +0xec` bit 6):
- `C2S 0x26 sub 0x18` (`cli 0x00552b40` -> `srv 0x005420cc` -> partner `S2C 0x32 sub 0x1e` -> `cli 0x00553210` tag `0x0e`): High Yinpiao offer.
- `C2S 0x26 sub 0x19` (`cli 0x00552bc0` -> `srv 0x005421fc` -> partner `S2C 0x32 sub 0x1f` -> `cli 0x00553240` tag `0x0f`): Low Yinpiao offer.
- `C2S 0x26 sub 0x2e` (`cli 0x00552c40` -> `srv 0x0054232c` -> partner `S2C 0x32 sub 0x2f` -> `cli 0x00553210`): Special currency offer (server delegates settlement to `\script\misc\trade_callback.lua::end_trade` at `0x00543965`).

Because the **initial/live S2C balance sync** for `[player+0x6684]`/`[player+0x6688]` (Yinpiao getters `0x0048af30`) and `[player+0x65e4]` (special currency) is not yet verified (`U-1`), Rust implementation slices MUST keep extra-currency inputs disabled/hidden while shipping full Silver trading backed by the verified pipeline above.

---

## 3. Two-Player Trade Contract (`KPlayerTrade`, `KUiTrade`)

### 3.1 Legacy UI & Room Ownership

- **UI Class:** `KUiTrade` (RTTI `0x008fe364`, COL `0x008ab200`, vtable `0x0089640c`, singleton `0x00bcebd0`, `OpenWindow` `0x00703680` called from `UiCoreDataChanged` at `0x0063321f`, `WndProc` `0x007034d0`, `UpdateData` `0x00702340`, `UpdateState` `0x00701cd0`, INI `"%s\\玩家间交易.ini"` `0x008963f4`).
- **Rooms:**
  - **Room `5` (`ROOM_TRADE_SELF`):** `3 × 5` (`15` cells; server `KPlayerTrade+0x18` initialized with `(3, 5)` at `0x005419aa`). Items placed from Bag (Room `2`) remain owned by the player until `DoTrade` commits.
  - **Room `6` (`ROOM_TRADE_PARTNER`):** `3 × 5` (`15` cells). Populated exclusively by server-pushed `S2C 0x31` frames with `coord.room == 6` (`srv 0x00541e19`) and cleared by `S2C 0x32 sub 0x01` (`ItemRemove`) or trade reset (`0x00552590`).
- **UI Event Notifications (`CoreDataChanged`):** `0x28` (incoming trade invite popup), `0x13` (open `KUiTrade`), `0x14` (partner money/extra currency updated: tag `1`=silver, `0x0e`=high yinpiao, `0x0f`=low yinpiao), `0x15` (partner lock/confirm state changed), `0x16` (close `KUiTrade`).
- **Client Status Strings (`.rdata`, TCVN3):**
  - `0x009454a8`: `"%s xin phÐp giao dÞch víi b¹n!"` (Incoming invite prompt)
  - `0x00944da8`: `"%s ®· khãa giao dÞch!"` (System chat notice on partner lock)
  - `0x0095cda8`: `"§ang chê giao dÞch"` (Waiting for trade)
  - `0x0095cfa8`: `"Chê ®èi ph­¬ng ®Æt m· khãa"` (Waiting for partner to lock)
  - `0x0095cea8` / `0x0095d8a8`: `"§èi ph­¬ng ®· khãa giao dÞch"` (Partner has locked trade)

### 3.2 Trade Wire Protocol Table (C2S & S2C)

#### C2S (Client -> Server)

| Opcode | Name | Framing | Wire Layout | Client Anchor | Server Anchor | Behavior |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `0x34` | `TradeApplyStart` | `Fixed(5)` | `[0x34, u32 target_dw_id]` | `0x00552ce0` | `0x005426ea` (via `0x006696be`) | Sends trade invitation to target player |
| `0x35` | `TradeReplyStart` | `Fixed(6)` | `[0x35, u8 accept, u32 requester_dw_id]` | `0x005528b0` | `0x0054245e` (via `0x00669716`) | `accept != 0` starts trade (`S2C 0x45` to both); `accept == 0` notifies requester (`S2C 0x42(0x44e)`) |
| `0x36` | `TradePutItem` | `Fixed(6)` | `[0x36, u8 room, u8 src_x, u8 src_y, u8 dst_x, u8 dst_y]` | `0x00552920` | `0x00541b7e` (via `0x0066976e`) | Offers item from `(room, src_x, src_y)` at trade cell `(dst_x, dst_y)` (requires self unlocked); pushes `S2C 0x31(room=6)` to partner |
| `0x37` | `TradeGetItem` | `Fixed(3)` | `[0x37, u8 room_x, u8 room_y]` | `0x00552a40` | `0x00541e4c` (via `0x006697c6`) | Removes offered item at `(x, y)` (requires self unlocked); pushes `S2C 0x32/0x01` to partner |
| `0x38` | `TradeMoneySync` | `Fixed(5)` | `[0x38, i32 offer_silver]` | `0x00552ac0` | `0x00541fb8` (via `0x0066981e`) | Sets offered copper-denominated silver (`0 <= val <= bag_silver`, requires self unlocked); pushes `S2C 0x48` to partner |
| `0x39` | `TradeStateChange` | `Fixed(2)` | `[0x39, u8 new_state]` | `0x00553010` (`0x00419710`) | `0x0054289c` (via `0x00669876`) | `0` = **Cancel Trade** (both players); `1` = **Lock** (one-way, no unlock); `2` = **Confirm** (requires both locked) |
| `0x26` sub `0x18`/`0x19`/`0x2e` | `TradeExtraCurrencySync` | `Fixed(6)` | `[0x26, u8 sub, i32 amount]` | `0x00552b40`/`0x00552bc0`/`0x00552c40` | `0x005420cc`/`0x005421fc`/`0x0054232c` | Gated extra currencies (Yinpiao / special currency; see `U-1`) |

#### S2C (Server -> Client)

| Opcode | Name | Framing | Wire Layout | Server Anchor | Client Anchor | Behavior |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `0x46` | `TradeApplySync` | `Fixed(5)` | `[0x46, u32 requester_dw_id]` | `0x005426ea` | `0x004e2570` | If client busy/auto-reject (`0x0048b3d0`), auto-replies `C2S 0x35(0, id)`; else `0x00552e00` queues invite (`CDC 0x28`) |
| `0x45` | `TradeStartSync` | `Fixed(6)` | `[0x45, u8 partner_level_or_zero, u32 partner_dw_id]` | `0x005419be` | `0x004e2520` -> `0x00552f20` | Nonzero `+1`: resets trade state, opens `KUiTrade` (`CDC 0x13`); `0`: closes (`CDC 0x16`) + resets |
| `0x31` (room `6`) | `ItemSync` | `VariableU32AtOffset1` | Standard `S2cItemSync`, `coord.room == 6` | `0x00541e19` | `0x004e6626` | Inserts partner offered item into Room `6`; resets client's 6s confirm cooldown timestamp (`KUiTrade+0x4130`) |
| `0x32` sub `0x01` | `ItemRemove` | `Fixed(6)` | `[0x32, 0x01, u32 item_id]` | `0x00541f00` / `0x00543414` | `0x004e7950` | Removes partner item from Room `6` (or self item from Room `2` during finalization); resets 6s cooldown |
| `0x48` | `TradeMoneySync` | `Fixed(5)` | `[0x48, i32 partner_silver]` | `0x00541fb8` | `0x004e2630` -> `0x005531e0` | Sets partner silver offer (`CDC 0x14`, tag `1`); resets 6s confirm cooldown timestamp (`KUiTrade+0x4544`) |
| `0x47` | `TradeStateSync` | `Fixed(2)` | `[0x47, u8 state]` | `0x0054289c`, `0x005429f2`, `0x00542a46` | `0x004e25e0` -> `0x005530f0` | `0` = close/end trade (`CDC 0x16` + reset `0x00552590`); `1` = partner locked (`[+0x10]=1`, chat notice `0x00944da8`, `CDC 0x15`, resets 6s cooldown `KUiTrade+0x4654`); `2` = partner confirmed (`[+0x0c]=1`, `CDC 0x15`) |
| `0x42` | `SystemMessageId` | `Fixed(3)` | `[0x42, u16 msg_id]` | `0x0064e1fc` | `0x004eb440` -> `0x004bfa00` -> `0x00457b40` | Trade outcome/error code: `0x07`=success, `0x0a`=self cancelled, `0x0b`=partner cancelled, `0x0c`/`0x0d`=overweight, `0x0e`/`0x0f`=bag full, `0x1b`=busy/invalid, `0x44e`=invite declined (see `U-2`) |
| `0x32` sub `0x02` | `BagSilverSync` | `Fixed(6)` | `[0x32, 0x02, i32 new_bag_silver]` | `0x0064cd64` (called inside `DoTrade`) | `0x004e7972` | Authoritative silver settlement on finalization |

### 3.3 Authoritative Trade Stage Transitions & Wire Asymmetry

| Current Stage | Trigger (Client or Server) | Wire Packet(s) | Next Stage | Authoritative Rules & Side Effects |
| :--- | :--- | :--- | :--- | :--- |
| `Idle` | Local player invites target | `C2S 0x34(target_dw_id)` | `InviteSent` (transient) | No `S2C` echo on send; awaits `S2C 0x45` (accepted) or `S2C 0x42(0x44e)` (declined) or silent drop if server guard fails |
| `Idle` | Incoming invite from peer | `S2C 0x46(requester_dw_id)` | `InvitePrompt` | Auto-sends `C2S 0x35(0, id)` if local player is busy/blocking trades; otherwise shows prompt (`CDC 0x28`) |
| `InvitePrompt` | Local player declines | `C2S 0x35(0, requester_dw_id)` | `Idle` | Server emits `S2C 0x42(0x44e)` to requester |
| `InvitePrompt` / `InviteSent` | Peer accepts | `C2S 0x35(1, id)` -> `S2C 0x45(lvl, partner_id)` | `Editing` (`self_locked=false, partner_locked=false`) | Both clients clear Rooms `5`/`6`, zero offer silver, and open `KUiTrade` (`CDC 0x13`) |
| `Editing` | Offer item put / remove / silver edit | `C2S 0x36` / `0x37` / `0x38` | `Editing` | Ignored if `self_locked == true`. Partner receives `S2C 0x31(room=6)` / `S2C 0x32/0x01` / `S2C 0x48` and resets 6s anti-scam timer |
| `Editing` | Local player clicks **Lock** | `C2S 0x39(1)` | `SelfLocked` (or `BothLocked` if `partner_locked`) | **Wire Asymmetry (Observed `srv 0x005429f2`):** Server forwards `S2C 0x47(1)` to **partner ONLY** — no self-echo! Client locally latches `self_locked = true` (`[player+0x52d0]=1` at `0x00419714`) and freezes Room `5` / silver edits |
| `Editing` / `SelfLocked` | Partner locks | `S2C 0x47(1)` | `PartnerLocked` / `BothLocked` | Sets `partner_locked = true`, posts `"%s ®· khãa giao dÞch!"`, resets 6s anti-scam timer (`KUiTrade+0x4654`) |
| `BothLocked` | Local player clicks **Confirm** | `C2S 0x39(2)` | `SelfConfirmed` (or triggers `DoTrade`) | **6-Second Anti-Scam Gate (`z 0x00702180..0x007021dd`):** `KUiTrade::OnConfirm` refuses to send `C2S 0x39(2)` unless `> 6,000 ms` (`0x1770`) has elapsed since last partner item (`+0x4130`), partner money (`+0x4544`), and partner lock (`+0x4654`). Server forwards `S2C 0x47(2)` to **partner ONLY** if partner has not yet confirmed; client latches `self_confirmed = true` (`0x0041974f`) |
| `BothLocked` / `SelfConfirmed` | Second player confirms -> Server `DoTrade` (`0x00542a46`) | `S2C 0x47(0)` to BOTH -> (`S2C 0x32/0x01`, `S2C 0x31(room=2)`, `S2C 0x32/0x02`) -> `S2C 0x42(0x07)` (or error `0x0c..0x0f`) | `Idle` (Finalized or Aborted) | Server sends `S2C 0x47(0)` immediately to close both windows before committing item/silver swaps and emitting the outcome `S2C 0x42` code |
| Any active stage | Either player clicks **Cancel** / closes UI / disconnects | `C2S 0x39(0)` -> `S2C 0x42(0x0a)` (self), `S2C 0x42(0x0b)` + `S2C 0x47(0)` (partner) | `Idle` | **There is no Unlock state.** `C2S 0x39(0)` always aborts the session; Room `5` items remain in Bag (Room `2`) and Room `6` is cleared |

### 3.4 Trade Acceptance & Rejection Scenarios

| Scenario | Server Validation Anchor | Outcome / Wire Response |
| :--- | :--- | :--- |
| **Accept: Start trade** | `0x005426ea` (`Apply`) & `0x0054245e` (`Reply`) | Both players in same map/range, neither dead/stalling/trading/blocked -> `S2C 0x45(partner_level, partner_dw_id)` to both |
| **Accept: Commit trade** | `0x00542a46` (`DoTrade`) | Both locked & confirmed, task `0x33a` clear, both have enough Room `2` free cells, post-trade weight `<= 100,000`, silver & extra currencies valid, all offered items still in Room `2` & tradeable -> `S2C 0x47(0)`, atomic item/silver transfer (`S2C 0x32/0x01`, `S2C 0x31(room=2)`, `S2C 0x32/0x02`), `S2C 0x42(0x07)` to both |
| **Reject: Invite declined** | `0x0054245e` (`accept == 0`) | Requester receives `S2C 0x42(0x44e)` |
| **Reject: Offer edit after Lock** | `0x00541b7e` (`Put`), `0x00541e4c` (`Get`), `0x00541fb8` (`Money`) | Silently dropped (`if self_locked != 0 return`); no partner sync |
| **Reject: Offer silver exceeds Bag silver or `< 0`** | `0x00541fb8` (`Money`) | Rejected/clamped by server (`GetMoney(2)`); no `S2C 0x48` emitted on invalid negative/overflow |
| **Reject: Confirm before both locked** | `0x0054289c` (`state == 2`) | Ignored unless both `self_locked` and `partner_locked` are set; client also enforces 6,000 ms cooldown |
| **Reject: Finalization overweight (`> 100,000`)** | `0x00542c00..0x00542d40` | Trade aborted; `S2C 0x47(0)` + `S2C 0x42(0x0c)` / `S2C 0x42(0x0d)`; no items or silver transferred |
| **Reject: Finalization bag full** | `0x00542d40..0x00542e80` | Trade aborted; `S2C 0x47(0)` + `S2C 0x42(0x0e)` / `S2C 0x42(0x0f)`; no items or silver transferred |
| **Reject: Task `0x33a` lock / missing item / currency mismatch at commit** | `0x00542a46..0x00543400` | Trade aborted; `S2C 0x47(0)` + chat notice (`0x00703d6c`) or silent rollback; both sessions reset |
| **Cancel: Self or Partner cancels** | `0x0054289c` (`state == 0`) | Canceller gets `S2C 0x42(0x0a)`; partner gets `S2C 0x42(0x0b)` + `S2C 0x47(0)`; both clear trade rooms |

---

## 4. Player Stall Contract (`KUiStallManage`, `KUiStall`, `KUiTradeConfirmMarkPrice`)

### 4.1 Legacy UIs & Room Ownership

- **Seller UI — `KUiStallManage`:**
  - RTTI `0x008fdeb0`, COL `0x008aaa64`, vtable `0x00894534`, singleton `0x00bc5e14`, `OpenWindow` `0x006e2c20` (invoked from `KUiItem` F4 Bag at `0x006c302c` and `0x006c3535`), `WndProc` `0x006e2560`, INI `"摆摊管理界面.ini"` (`0x008945e4`).
  - Default banner template: `"Cöa hiÖu %s"` (`0x0095f2a8`, `"Cửa hiệu <PlayerName>"`).
  - **Room `7` (`ROOM_STALL_SELL`):** `5 × 7` (`35` cells; `0x006e1c4d: cmp eax, 7`, `0x006e21cf..0x006e21de`: 5-wide, 35 slots; UI container ID `0x8` bound at `0x006e2bd8`). Seller moves items between Bag (Room `2`) and Stall (Room `7`) using standard **`C2S 0x25` (`PlayerMoveItem`)**.
- **Price Modal — `KUiTradeConfirmMarkPrice`:**
  - RTTI `0x008fd230`, COL `0x008a9150`, vtable `0x0088fd0c`, `WndProc` `0x0068c890`, INI `"标价界面.ini"` (`0x0088fd58`). Sets copper-denominated price on a Room `7` item (via `C2S 0x42`).
- **Buyer UI — `KUiStall`:**
  - RTTI `0x008fded0`, COL `0x008aaab4`, vtable `0x008945fc`, singleton `0x00bc5e18`, `OpenWindow` `0x006e3610` (called from `0x00633ef4` on `CDC 0x3e`), `UpdateData` `0x006e3150`, `OnItemPick` `0x006e2ed0`, `WndProc` `0x006e2f80`, INI `"摆摊界面.ini"` (`0x0089466c`).
  - **Room `9` (`ROOM_STALL_BUY`):** `5 × 7` (`35` cells; UI container ID `0x9` bound at `0x006e35b8`). Clicking an item calls `GetGameData(0x1a, ...)` with container `9` and opens buy-confirmation (`0x00690340`), which submits `C2S 0x45`.
  - Seller-closed notice string (`.rdata` `0x0094cda8`): `"Ng­êi b¸n ®· xÕp cÊt hµng!"`.

### 4.2 Stall Wire Protocol Table (C2S & S2C)

#### C2S (Client -> Server)

| Opcode | Corrected Name | Framing | Wire Layout | Client Anchor | Server Anchor | Behavior |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `0x25` | `PlayerMoveItem` | `Fixed(7)` | Standard Bag (Room `2`) <-> Stall (Room `7`) move | Existing `C2sPlayerMoveItem` | `0x00663dce` | Seller stocks/unstocks Room `7` while stall is closed (blocked while open) |
| `0x41` | `StallSetSellAdv` | `Fixed(33)` | `[0x41, char[32] adv_tcvn3]` (NUL-padded) | `0x0050b740` | `0x00669fde` -> `0x00df5a48` | Sets stall banner text; broadcasts `S2C 0x59` to nearby clients |
| `0x42` | `StallMarkPrice` | `VariableU32AtOffset1` | `[0x42, u32 wLen, u32 count, {u32 item_id, u32 price}[count]]` (`1 <= count <= 7`, `total_len = 9 + 8*count`, `wLen = total_len - 1`, upper 16 bits of `wLen` must be `0`) | `0x0050b7d0` | `0x0066a014` -> `0x00df5b78` | Marks copper-denominated price on Room `7` items while stall is closed; no S2C echo (server writes `[item+0x638]` via `0x0052c7e6`) |
| `0x43` | `StallSetSellState` | `Fixed(5)` | `[0x43, u32 open_flag]` (`1`=open, `0`=close) | `0x0050b8e0` | `0x0066a0b0` -> `0x00df5cfa` (open) / `0x00df6206` (close) | Opens or closes seller's stall after server validation |
| `0x44` | `StallViewStall` | `Fixed(5)` | `[0x44, u32 seller_dw_id]` | `0x0050b940` | `0x0066a0f2` -> `0x00df648c` | Buyer requests seller's Room `7` snapshot; server replies with `S2C 0x31(room=9, price=+0x33)` items + `S2C 0x32 sub 0x07 (0x0e, 1)` |
| `0x45` | `StallBuy` | `Fixed(13)` | `[0x45, u32 seller_dw_id, u32 item_id, u32 expected_price]` | `0x0050b9a0` | `0x0066a12c` -> `0x00df6588` | Buyer purchases one item at `expected_price` (server enforces exact price match!) |

#### S2C (Server -> Client)

| Opcode | Name | Framing | Wire Layout | Server Anchor | Client Anchor | Behavior |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `0x59` | `StallAdvSync` | `Fixed(37)` | `[0x59, u32 npc_dw_id, char[32] adv_tcvn3]` | `0x0064fab6` | `0x004ecdb0` -> `KNpc::SetStallName 0x004abc00` | Updates stalling entity's banner (`KNpc+0x2ac` / `WorldEntity.secondary_name`) |
| `0x5b` | `StallRestoreSync` | `VariableU32AtOffset1` | `[0x5b, u32 wLen, char[32] adv_tcvn3, u32 count, {u32 item_id, u32 price}[count]]` (`count <= 35`, `total_len = 41 + 8*count`) | `0x0064fc42` (login `0x0051f4aa`) | `0x004ece20` | Restores seller's saved banner and Room `7` item prices on login/reconnect |
| `0x31` (room `9`, `+0x33`) | `ItemSync` | `VariableU32AtOffset1` | Standard `S2cItemSync` with `coord.room == 9` and `price` at `+0x33..+0x37` | `0x0064fb3c` -> `0x0064bcf4` | `0x004e6751` -> `KItem::SetStallPrice 0x004eee10` | Populates buyer's `KUiStall` Room `9` grid and item price |
| `0x32` sub `0x07` (`0x0e`, `1`) | `OpenUiSync` (`PlayerAttrSyncShort`) | `Fixed(6)` | `[0x32, 0x07, u16 ui_id=0x000e, u16 param=0x0001]` (packed inside the 4-byte `value` of `S2cPlayerAttrSync`) | `0x0064e5bc` (called at end of `0x0064fb3c`) | `0x004e7ef1` -> `0x004bf7a0` case `0x0e` (`0x004bf92e`) -> `CDC(0x3e, 1, 0)` -> `KUiStall::OpenWindow` (`0x006e3610`) | Opens buyer's `KUiStall` window after Room `9` items arrive |
| `0x6d` / `0x25` | `NpcMinSync` / `NpcNormalSync` | Existing | `stall_state` in `S2C 0x6d` bits 20..27 (`0x0064a790`, 9 B) and `S2C 0x25` | `0x005cdc0c` (`KNpc::SetStallState`) | Existing `WorldEntity.stall_state` | Authoritative open (`1`) / closed (`0`) state for seller & nearby buyers; triggers `"Ng­êi b¸n ®· xÕp cÊt hµng!"` if watched seller closes |
| `0x32` sub `0x01` & `0x31` (room `2`) | `ItemRemove` / `ItemSync` | Existing | Standard | `0x00df6588` purchase commit | Existing `GameSession` item handlers | Removes sold item from seller's Room `7` and delivers to buyer's Room `2` |
| `0x32` sub `0x02` | `BagSilverSync` | `Fixed(6)` | `[0x32, 0x02, i32 new_bag_silver]` | `EarnMoney` (seller net) & `PayMoney` (buyer price) inside `0x00df6588` | `0x004e7972` | Atomic silver settlement for both seller and buyer |
| Chat Notice (`0x00df7010`) | Server system chat | `S2C` chat (`0x00703d6c`) | Formatted text from server `.bss` table `0x01e8d1c0 + offset` | `0x00df7010` | Standard system chat log | Rejection & sale notices (`0x45300`..`0x46200`, `0x16f00`, `0x32500`, `0x3e900`, `0x99600`; see `U-2`) |

### 4.3 Authoritative Stall Stage Transitions (Seller & Buyer Separately)

#### Seller Lifecycle (`KUiStallManage`, Room `7`)

| Current Stage | Trigger | Wire Packet(s) | Next Stage | Authoritative Rules |
| :--- | :--- | :--- | :--- | :--- |
| `Closed` (or login restore) | Server login sync | `S2C 0x5b` | `Closed` (prices + banner preloaded) | Restores up to `35` Room `7` prices and banner string |
| `Closed` | Open `KUiStallManage` from Bag | Local UI (`KUiItem` `0x006c302c`) | `Preparing` | Displays Room `7` (`5×7`) and banner editor (default `"Cửa hiệu <name>"`) |
| `Preparing` | Move item Bag <-> Room `7` | `C2S 0x25` -> `S2C 0x32/0x15` (`ItemMoved`) | `Preparing` | Blocked once `Stalling` |
| `Preparing` | Set item price(s) via `KUiTradeConfirmMarkPrice` | `C2S 0x42` (chunks of `<= 7` items) | `Preparing` | **No S2C echo;** client caches marked prices locally while Room `7` item remains present |
| `Preparing` | Set banner text | `C2S 0x41` -> `S2C 0x59` | `Preparing` | Banner truncated/padded to 32 bytes (TCVN3) |
| `Preparing` | Click **Open Stall** | `C2S 0x43(1)` -> `S2C 0x59` + `S2C 0x6d` (`stall_state=1`) | `Stalling` | Server validates all open guards (Section 4.4), dismounts & sits player, sets player flag `0x1000`. Room `7` edits & price edits are now locked |
| `Stalling` | A buyer purchases an item | `S2C 0x32/0x01` (Room `7` item removed) + `S2C 0x32/0x02` (bag silver increased by `price - tax`) + sale notice (`0x46200`) | `Stalling` (or `Closed` if last item sold) | **Tax formula (`srv 0x00df69a0`):** if `[g_Server+0x1309db] != 0`, `tax = (tax_rate * price) / 1000`, `seller_net = price - tax`. **Auto-close:** if Room `7` becomes empty, server automatically calls `0x00df6206` and emits `S2C 0x6d` (`stall_state=0`) |
| `Stalling` | Click **Close Stall** | `C2S 0x43(0)` -> `S2C 0x6d` (`stall_state=0`) | `Preparing` / `Closed` | Server stands player up, clears flag `0x1000`, broadcasts `S2C 0x6d` (`stall_state=0`) |

#### Buyer Lifecycle (`KUiStall`, Room `9`)

| Current Stage | Trigger | Wire Packet(s) | Next Stage | Authoritative Rules |
| :--- | :--- | :--- | :--- | :--- |
| `Idle` | Inspect a stalling player (`WorldEntity.stall_state != 0`) | `C2S 0x44(seller_dw_id)` | `Fetching` | Server validates seller exists & has flag `0x1000` |
| `Fetching` | Server streams Room `9` items + OpenUI | `N × S2C 0x31(room=9, price=+0x33)` + `S2C 0x32/0x07(0x0e, 1)` | `Browsing` | `KUiStall` opens (`CDC 0x3e`) displaying seller's `WorldEntity.secondary_name` and Room `9` grid with copper/silver/gold prices |
| `Browsing` | Click item -> Confirm buy modal | `C2S 0x45(seller_dw_id, item_id, expected_price)` | `Buying` | `expected_price` MUST equal the `S2cItemSync.price` shown to buyer |
| `Buying` | Purchase succeeds | `S2C 0x31(room=2)` (new item in Bag) + `S2C 0x32/0x02` (bag silver decreased by `price`) + Room `9` refresh/removal | `Browsing` (or `Idle` if stall auto-closed) | Atomic swap on server |
| `Buying` | Price mismatch (`item.price != expected_price`) | Chat notice (`0x45e00`) + automatic server `0x00df648c` re-sync (`S2C 0x31(room=9)` + `S2C 0x32/0x07`) | `Browsing` (refreshed prices) | Buyer MUST NOT mutate Bag or Silver locally; replaces Room `9` snapshot with server re-sync |
| `Browsing` | Seller closes stall (`S2C 0x6d` `stall_state=0` for `seller_dw_id`) or buyer clicks Close | `S2C 0x6d` or local close | `Idle` | Clears Room `9`, closes `KUiStall`, logs `"Ng­êi b¸n ®· xÕp cÊt hµng!"` if closed remotely |

### 4.4 Stall Acceptance & Rejection Scenarios

| Scenario | Server Validation Anchor | Outcome / Wire Response |
| :--- | :--- | :--- |
| **Accept: Open stall** | `0x00df5cfa` | Global stall enabled (`[g_Server+0x1309c9]`, mirrored in `S2C 0x23 +0xec` bit 0), item-lock clear (`0x0076d53a`), zone allows stall (`0x004cd320(2)`), `level >= 10` (`> 9`), no combat/PK/trade flags, Room `7` non-empty, **every** Room `7` item has `price > 0` (`0x00df634e`), banner non-empty -> dismount/sit, flag `0x1000`, `S2C 0x59` + `S2C 0x6d(stall_state=1)` |
| **Reject: Open stall (feature disabled / wrong zone / level `< 10` / combat / PK / trading / empty Room `7` / unpriced item / empty banner)** | `0x00df5cfa..0x00df61e0` | Stall stays closed (no `S2C 0x6d(1)`); server sends formatted system chat notice via `0x00df7010` (`0x45300`..`0x45b00`, `0x16f00`, `0x32500`, `0x3e900`, `0x99600`) |
| **Reject: Mark price while stalling or item not in Room `7`** | `0x00df5b78` | Silently ignored; server refuses mutation if flag `0x1000` is set or item is outside Room `7` |
| **Reject: Mark price batch `count == 0` or `count > 7` or bad `wLen`** | `0x0066a014` / `0x00df5b78` | Packet rejected by server length/count check |
| **Reject: View stall of non-stalling / missing seller** | `0x00df648c` | Chat notice `0x45c00`; no `S2C 0x31(room=9)` or `S2C 0x32/0x07` emitted |
| **Reject: Buy with `expected_price == 0`, seller closed, queue cap reached, or task `0x33a` active** | `0x00df6588..0x00df66d0` | Purchase rejected with server chat notice; no silver or item change |
| **Reject: Buy item already sold / missing from seller Room `7`** | `0x00df66d0..0x00df6760` | Purchase rejected with server chat notice |
| **Reject: Buy with stale/mismatched `expected_price`** | `0x00df6790..0x00df6830` | Chat notice `0x45e00` **and** server immediately invokes `0x00df648c` to re-stream updated Room `9` items + prices |
| **Reject: Buyer overweight (`> 100,000`), Room `2` full, or Bag silver `< expected_price`** | `0x00df6830..0x00df6940` | Purchase rejected with server chat notice; no silver or item change |
| **Accept: Buy succeeds** | `0x00df6940..0x00df6b80` | Seller loses Room `7` item (`S2C 0x32/0x01`), gains `price - tax` (`S2C 0x32/0x02`), receives notice `0x46200`; buyer pays `price` (`S2C 0x32/0x02`), receives item in Room `2` (`S2C 0x31`); seller auto-closes (`0x00df6206`) if Room `7` is now empty |

---

## 5. Open Unknowns (`U-n`) & Verification Probes

| ID | Owner (Slice / Task) | Gap | Current Impact & Safe Guardrail | Concrete Verification Probe |
| :--- | :--- | :--- | :--- | :--- |
| **`U-1`** | `Slice C` / follow-up FEAT-15 Extra Trade Currency task | **Extra Trade Currencies Initial/Live Balance Sync:** Client reads Yinpiao balances via `0x0048af30(0\|1)` (`[player+0x6684]`/`[player+0x6688]`) and special currency from `[player+0x65e4]`, and sends `C2S 0x26 sub 0x18/0x19/0x2e` (receiving `S2C 0x32 sub 0x1e/0x1f/0x2f` for partner offers), but the S2C opcodes that populate self balances are unverified | Trade Silver (`C2S 0x38` / `S2C 0x48` + `S2C 0x23 +0x3f` + `S2C 0x32/0x02`) is 100% verified and unblocked. Keep Yinpiao/special-currency fields disabled in `KUiTrade` until resolved | Scan `z_unpacked.exe` `.text` for writes to `[reg+0x6684]`, `[reg+0x6688]`, and `[reg+0x65e4]` (`objdump` + byte scan for displacements `84 66 00 00`, `88 66 00 00`, `e4 65 00 00`) and cross-check `SO2GameSvrD` `\script\misc\trade_callback.lua` |
| **`U-2`** | `Slice C` (`S2C 0x42` trade strings) & `Slice E` (Stall notice strings) | **Exact Localized Text for `S2C 0x42` IDs & Server `0x01e8d1c0` Stall Notice Offsets:** Client `0x00457b40` looks up `S2C 0x42` IDs (`0x07`, `0x0a..0x0f`, `0x1b`, `0x44e`) in INI section `"%d"` key `"STRING"` (`0xaeaf50`); server Stall notices live in `.bss` (`0x01e8d1c0 + offset`), populated at server startup from server config files | Wire IDs and transitions are observed and usable with English fallback labels; exact legacy Vietnamese/Chinese wording is optional polish | Extract the INI loaded into `0xaeaf50` from `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` (trace `0x00457b56` initializer) and inspect `SO2GameSvrD` init loader writing `0x01e8d1c0` (or `settings` text files in `Dev2021\GameServer2021`) |
| **`U-3`** | `Slice A` / `Slice D` (Stall protocol & live verification) | **Live Wire Verification of `C2S 0x42` (`StallMarkPrice`), `S2C 0x5b` (`StallRestoreSync`), and Active Server Tax Rate (`[g_Server+0x1309db..0x1309dc]`):** Disassembly confirms `VariableU32AtOffset1` header (`wLen = total_len - 1`, upper 16 bits zero) and tax formula `(tax_rate * price) / 1000`, but no live server capture has been recorded yet | Client does not compute authoritative tax (server sends net silver via `S2C 0x32/0x02`); framing matches server parser at `0x0066a014` and packer at `0x0064fc42` | Capture one live login + mark-price + stall-buy session against `SO2GameSvrD` (via `jx2-net` trace or Wireshark) and assert byte-for-byte match against Section 4.2 layouts |
| **`U-4`** | `Slice E` (world-click buyer entry) & deferred FEAT-15 `KUiOfflineTrade` task | **World-Click Buyer Stall Entry & Offline Stall (`KUiOfflineTrade`) Scope:** Confirmed `KUiStallManage` opens from `KUiItem` (`0x006c302c`/`0x006c3535`) and `KUiStall` opens from `S2C 0x32/0x07(0x0e,1)` after `C2S 0x44`, but the exact world-click / overhead-banner hit-test path that emits `C2S 0x44` and whether `KUiOfflineTrade` is in FEAT-15 scope are not yet audited | Implementing an explicit "Inspect Stall" action on selected stalling player (`stall_state != 0`) plus nameplate click hook covers buyer entry cleanly; defer `KUiOfflineTrade` to a dedicated task if needed | Trace callers of `z_unpacked.exe 0x0050b940` (`C2S 0x44` sender) and `KUiOfflineTrade` RTTI to confirm click-to-browse trigger |

---

## 6. Proposed Implementation Slices

Each slice below is atomic, independently testable, and names its **production caller**, **target crates/files**, **recommended complexity**, and **assembly-layer seam test**. Slices **A -> B -> C** deliver Two-Player Trade; **A -> D -> E** deliver Player Stall (B/C and D/E can proceed sequentially or in parallel once Slice A lands).

### Slice A — Currency (`U-6` Retirement), Opcode Corrections & Trade/Stall Wire Codecs
- **Recommended Complexity:** `High`
- **Target Crates & Files:**
  - `crates/jx2-protocol/src/opcode.rs` — fix `S2C 0x42` (`SystemMessageId`, `Fixed(3)`), `S2C 0x45` (`TradeStartSync`, `Fixed(6)`), add `S2C 0x46` (`TradeApplySync`, `Fixed(5)`), `S2C 0x47` (`TradeStateSync`, `Fixed(2)`), rename `S2C 0x48` (`TradeMoneySync`, `Fixed(5)`), add `S2C 0x4a`, `0x59`, `0x5b`; rename `C2S 0x41..0x45` (`StallSetSellAdv`, `StallMarkPrice` with `VariableU32AtOffset1`, `StallSetSellState`, `StallViewStall`, `StallBuy`) and add `C2S 0x3b`.
  - `crates/jx2-protocol/src/player.rs` — rename `MoneyCandidate` (`+0xf0..+0xf9`) to `AntiAddictionState`, expose `bag_silver: i32` (`+0x3f`) and `storage_silver: i32` (`+0x43`) on `S2cPlayerNormalSync`.
  - `crates/jx2-protocol/src/item.rs` — fix `C2sTradeStateChange` `0` = Cancel documentation/constants; add typed structs for `S2cTradeApplySync`, `S2cTradeStartSync`, `S2cTradeStateSync`, `S2cTradeMoneySync`, `S2cSystemMessageId`, `S2cBagSilverSync`, `S2cStorageSilverSync`, `S2cOpenUiSync`, `C2sExchangeMoney`, `S2cExchangeMoney`, `C2sStallSetSellAdv`, `C2sStallMarkPrice`, `C2sStallSetSellState`, `C2sStallViewStall`, `C2sStallBuy`, `S2cStallAdvSync`, `S2cStallRestoreSync`.
  - `crates/jx2-protocol/src/dispatcher.rs` — decode all new S2C packets (including `S2C 0x32` subcodes `0x02`, `0x07`, `0x21`) and encode/decode all C2S Stall & ExchangeMoney packets.
- **Production Caller:** `GameSession::feed_network_frame` (`crates/jx2-app/src/game_session.rs:755`, calling `ProtocolDispatcher::decode_s2c`) and `ScreenHost::tick` (`crates/jx2-screens/src/host.rs:1752-1753`, draining `GameSession::drain_outbound_packets` and calling `ProtocolDispatcher::encode_c2s`).
- **Assembly-Layer Seam Test:** Add packet-framing & dispatcher roundtrip tests in `crates/jx2-protocol/tests/` (and verify existing `crates/jx2-screens/tests/party_screen_tests.rs` & `item_screens_tests.rs` compile with `AntiAddictionState` / `bag_silver`), asserting a back-to-back stream containing `S2C 0x42` (3 B) followed by `S2C 0x47` (2 B) and `S2C 0x48` (5 B) frames without desync, and `C2sStallMarkPrice` encodes `VariableU32AtOffset1` with `1..=7` chunk validation.

### Slice B — Trade Domain State, Rooms `5`/`6`, Silver Ledger & `GameSession` Trade Seam
- **Recommended Complexity:** `High`
- **Target Crates & Files:**
  - `crates/jx2-item/src/inventory.rs` — register `ROOM_TRADE_SELF = 5` (`3×5`), `ROOM_TRADE_PARTNER = 6` (`3×5`), `ROOM_STALL_SELL = 7` (`5×7`), `ROOM_STALL_BUY = 9` (`5×7`), add `stall_price: u32` propagation on `ItemInstance` / `RawItemDetails`, and add a Copper-denominated `SilverLedger` (`bag_silver`, `storage_silver`, `0..=2_000_000_000`, Gold/Silver/Copper split helper).
  - `crates/jx2-app/src/trade.rs` (new) & `crates/jx2-app/src/game_session.rs` — implement `TradeSessionState` (Idle -> InvitePrompt -> Editing -> SelfLocked/PartnerLocked/BothLocked -> SelfConfirmed -> Idle), apply `S2C 0x23` initial silver + `S2C 0x32 sub 0x02/0x21` + `S2C 0x45/0x46/0x47/0x48/0x42`, enforce client-side local latch on `C2S 0x39(1|2)` (wire asymmetry), enforce 6,000 ms anti-scam confirm cooldown on partner item/money/lock changes, and expose typed `GameSession` trade action methods (`request_trade`, `reply_trade`, `trade_put_item`, `trade_get_item`, `trade_set_silver`, `trade_lock`, `trade_confirm`, `trade_cancel`) plus read-only `TradePanelView`.
- **Production Caller:** `ScreenHost::tick` (`crates/jx2-screens/src/host.rs:1735,1743` calling `world.session.feed_network_frame`) and `ScreenHost` trade UI handlers in `crates/jx2-screens/src/host.rs` (calling `GameSession::trade_*` methods).
- **Assembly-Layer Seam Test:** Integration test in `crates/jx2-app/tests/trade_session_tests.rs` driving raw S2C frames (`S2C 0x23` silver -> `S2C 0x46` -> `C2S 0x35(1)` -> `S2C 0x45` -> `C2S 0x36`/`0x38` -> `S2C 0x31(room=6)`/`0x48` -> `C2S 0x39(1)` + `S2C 0x47(1)` -> verify `trade_confirm` blocked `< 6000 ms` and emitted `>= 6000 ms` -> `S2C 0x47(0)` + item/silver sync + `S2C 0x42(0x07)`), plus cancel (`C2S 0x39(0)` -> `S2C 0x42(0x0a)`) and failure (`S2C 0x42(0x0c)`/`0x0e`) rollback checks.

### Slice C — `KUiTrade` Screen, Invite Prompt & `ScreenHost` Wiring
- **Recommended Complexity:** `Medium`
- **Target Crates & Files:**
  - `crates/jx2-screens/src/host/trade.rs` (new) — `KUiTrade` panel layout (`DawnUiShell`), 3×5 self & partner grids (Rooms `5`/`6`), Gold/Silver/Copper offer inputs (extra currencies disabled per `U-1`), Lock/Confirm (with visible 6s countdown)/Cancel controls, incoming trade invite accept/decline banner, and `SmartEsc` close -> `C2S 0x39(0)` cancel hook.
  - `crates/jx2-screens/src/host.rs` — mount `trade` module into `ScreenHost` (`world_item_layouts`, event routing, click/key dispatch, draw pass, and bag-to-trade offer bridge).
- **Production Caller:** `crates/jx2-screens/src/main.rs` (`ScreenHost::handle_window_event`, `ScreenHost::tick`, `ScreenHost::draw_list` at `:199`).
- **Assembly-Layer Seam Test:** End-to-end test in `crates/jx2-screens/tests/trade_screen_tests.rs` (modeled on `crates/jx2-screens/tests/party_screen_tests.rs`) over loopback framed TCP + `ScreenHost` + `DawnUiShell`, asserting real pointer clicks on invite Accept, Lock, Confirm (blocked before 6s, sends `C2S 0x39(2)` after advancing clock `>= 6s`), Cancel/Esc (`C2S 0x39(0)`), and rendered Gold/Silver/Copper display reflecting `S2C 0x32 sub 0x02` (never `AntiAddictionState`).

### Slice D — Stall Domain State, Banner Sync & `GameSession` Stall Seam
- **Recommended Complexity:** `High`
- **Target Crates & Files:**
  - `crates/jx2-app/src/stall.rs` (new) & `crates/jx2-app/src/game_session.rs` — implement separate `SellerStallState` (Room `7`, banner, price map with `<= 7`-item batching for `C2S 0x42`, open/close pre-checks) and `BuyerStallState` (Room `9`, watched `seller_dw_id`, stale-price refresh handling). Wire `S2C 0x59` -> `WorldEntity.secondary_name`, `S2C 0x5b` -> seller login restore, `S2C 0x31(room=9, price)` -> Room `9`, `S2C 0x32 sub 0x07 (0x0e, 1)` -> open buyer view, and `S2C 0x6d` `stall_state == 0` -> seller close / buyer auto-close with `"Người bán đã xếp cất hàng!"` notice. Expose `GameSession` methods (`stall_set_banner`, `stall_mark_prices`, `stall_open`, `stall_close`, `stall_inspect`, `stall_buy`).
- **Production Caller:** `ScreenHost::tick` (`world.session.feed_network_frame`) and `ScreenHost` stall UI handlers in `crates/jx2-screens/src/host.rs` (and overhead nameplate renderer reading `WorldEntity.stall_state` + `WorldEntity.secondary_name`).
- **Assembly-Layer Seam Test:** Integration test in `crates/jx2-app/tests/stall_session_tests.rs` driving raw S2C frames for both flows: (1) Seller: `S2C 0x5b` restore -> `C2S 0x41`/`0x42` (verify 10 items split into 7 + 3 frames) -> `C2S 0x43(1)` -> `S2C 0x6d(1)` -> sale (`S2C 0x32/0x01` + `S2C 0x32/0x02` net silver) -> auto-close (`S2C 0x6d(0)`); (2) Buyer: `C2S 0x44` -> `S2C 0x31(room=9, price)` + `S2C 0x32/0x07(0x0e,1)` -> `C2S 0x45` -> stale-price re-sync vs purchase commit -> remote seller close (`S2C 0x6d(0)`).

### Slice E — `KUiStallManage`, `KUiStall`, Price Modal & `ScreenHost` Wiring
- **Recommended Complexity:** `Medium`
- **Target Crates & Files:**
  - `crates/jx2-screens/src/host/stall.rs` (new) — `KUiStallManage` seller window (5×7 Room `7` grid, banner input, Open/Close Stall button, opened from F4 Bag button matching `KUiItem` `0x006c302c`), `KUiTradeConfirmMarkPrice` modal (Gold/Silver/Copper inputs), `KUiStall` buyer window (5×7 Room `9` grid, seller banner, click-to-confirm buy modal emitting `C2S 0x45`).
  - `crates/jx2-screens/src/host.rs` — mount `stall` module into `ScreenHost`, wire F4 Bag "Stall" trigger and selected stalling-entity "Inspect Stall" trigger (`WorldEntity.stall_state != 0`), and verify `SmartEsc` closes modal -> stall panel without sending spurious packets.
- **Production Caller:** `crates/jx2-screens/src/main.rs` (`ScreenHost::handle_window_event`, `ScreenHost::tick`, `ScreenHost::draw_list` at `:199`).
- **Assembly-Layer Seam Test:** End-to-end test in `crates/jx2-screens/tests/stall_screen_tests.rs` over loopback framed TCP + `ScreenHost` + `DawnUiShell`, verifying: (1) Seller clicks Bag -> Stall Manage, sets banner (`C2S 0x41`), marks price via modal (`C2S 0x42`), opens stall (`C2S 0x43(1)`), and sees locked Room `7` while `stall_state == 1`; (2) Buyer triggers inspect (`C2S 0x44`), receives `S2C 0x31(room=9, price)` + `S2C 0x32/0x07(0x0e,1)` opening `KUiStall`, clicks item -> confirm buy (`C2S 0x45` with exact `expected_price`), and sees `KUiStall` auto-close when `S2C 0x6d(stall_state=0)` arrives.

---

## 7. Reproduction Commands

```powershell
# 1. Verify canonical binary SHA-256 hashes
Get-FileHash -Algorithm SHA256 `
  'C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe', `
  'C:\Users\Thanh\AppData\Local\Temp\SO2GameSvrD_unpacked_noshdr.bin', `
  'D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin'

# 2. Client disassembly anchors (z_unpacked.exe)
$obj = 'C:\msys64\ucrt64\bin\objdump.exe'
$z   = 'C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe'
& $obj -d -M intel --start-address=0x004e2df0 --stop-address=0x004e2e70 $z  # S2C 0x23 anti-addiction (+0xf0) & Bag/Repo silver (+0x3f/+0x43)
& $obj -d -M intel --start-address=0x005a6d50 --stop-address=0x005a6df0 $z  # Anti-addiction 3h (0x2a30) / 5h (0x4650) check
& $obj -d -M intel --start-address=0x004e7950 --stop-address=0x004e7f20 $z  # S2C 0x32 sub 0x01/0x02/0x07/0x21
& $obj -d -M intel --start-address=0x004e6740 --stop-address=0x004e6770 $z  # S2C 0x31 +0x33 -> KItem::SetStallPrice
& $obj -d -M intel --start-address=0x004e2520 --stop-address=0x004e26a0 $z  # S2C 0x45/0x46/0x47/0x48/0x4a handlers
& $obj -d -M intel --start-address=0x005528b0 --stop-address=0x00553270 $z  # Client KPlayerTrade C2S senders & S2C handlers
& $obj -d -M intel --start-address=0x00701cd0 --stop-address=0x00702350 $z  # KUiTrade state, 6s confirm cooldown (0x1770), copper/silver/gold split
& $obj -d -M intel --start-address=0x0050b740 --stop-address=0x0050ba20 $z  # Client C2S 0x41..0x45 Stall senders
& $obj -d -M intel --start-address=0x004ecdb0 --stop-address=0x004ecea0 $z  # Client S2C 0x59 / 0x5b handlers
& $obj -d -M intel --start-address=0x004bf7a0 --stop-address=0x004bfb20 $z  # S2C 0x32/0x07 UI open switch (case 0x0e -> CDC 0x3e) + S2C 0x42
& $obj -d -M intel --start-address=0x006e2b50 --stop-address=0x006e36e0 $z  # KUiStallManage (Room 7) & KUiStall (Room 9)

# 3. Server disassembly anchors (SO2GameSvrD_unpacked_noshdr.bin, x86-64, VMA 0x400000)
$s = 'C:\Users\Thanh\AppData\Local\Temp\SO2GameSvrD_unpacked_noshdr.bin'
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x00648e20 --stop-address=0x006490d0 $s  # S2C 0x23 silver & fatigue
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x006696be --stop-address=0x006698ce $s  # Server C2S 0x34..0x39 dispatch
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x00541980 --stop-address=0x005439a0 $s  # Server KPlayerTrade & DoTrade
& $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x00df5a48 --stop-address=0x00df6c00 $s  # Server Stall C2S 0x41..0x45 handlers
```


---

## Addendum (2026-12-05 — FEAT-17 Resolution of Trade `U-2` and Stall `U-4`)

Resolved in [chat-commands-itemlinks-and-news.md](chat-commands-itemlinks-and-news.md) §4 (`TASK-17-02`) and [party-hud-and-world-social-interaction.md](party-hud-and-world-social-interaction.md) §3 (`TASK-17-10`):

- **Trade `U-2` resolved (`\settings\string_resource.txt`, `0xd9b99a00` in `shiina.pak`, `0x00457b40`):** Extracted exact Vietnamese strings for `S2C 0x42` trade IDs `7` (`"Giao dịch thành công!"`), `10` (`"Bạn hủy bỏ giao dịch!"`), `11` (`"Đối phương hủy bỏ giao dịch!"`), `12..=15` (weight/bag-space errors), and `27` (`"%s này không thể giao dịch"`).
- **Stall `U-4` resolved (`0x006767a0..0x00676890`, `0x0040c390[29] -> 0x0040bc57 -> 0x0050f120 -> 0x0050b940`):** Verified world `LeftClick` hit-testing on stalling player bodies and overhead stall banners (`KNpcRes::PaintStall` `0x004f98d0`) dispatching `C2S 0x44` (`C2sStallViewStall`), plus `KUiInteractiveBar` (`0x00674c40`) player social actions (`Whisper`, `Invite/Apply Party`, `Invite Trade`, `Inspect Stall`).
