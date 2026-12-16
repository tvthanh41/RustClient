# Evidence: Item Synchronization and Move Requests

- **Binaries:** `C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`, 19,681,280 bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`. `D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin`, 25,399,296 bytes, SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`.
- **Date:** 2026-11-28
- **Confidence:** Observed client dispatch, client and server field access, and existing Rust codec routes. Packet cadence and move success responses require a controlled session.
- **Reproduce:** Use `objdump -d -M intel --start-address=<start> --stop-address=<end> <client>` and `objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=<start> --stop-address=<end> <server>`. Use `objdump -s --start-address=0x008f7650 --stop-address=0x008f7670 <client>` for the length table. REA byte evidence at `0x0040eb38` is `ev_33e360cb9e2f9af633f91bfeffdee6ae33b8c45fbe129abdc466987be6452fed`.
- **Used by:** [TASK-14-02](../tasks/FEAT-14/Task-14-02.md), [TASK-14-03](../tasks/FEAT-14/Task-14-03.md), [TASK-14-06](../tasks/FEAT-14/Task-14-06.md)

## Frames and consumers

Multi-byte fields below are little-endian. Opcode direction is part of the contract.

| ID | Frame | Observation |
| --- | --- | --- |
| W1 | S2C `0x31` | The framer reads `u32` at `+1` and adds 1 (`0x0040eb38`). The server initializes the frame size to 97 (`0x0064b455`), writes the opcode (`0x0064b48d`), then writes `total_len - 1` at `+1` (`0x0064bde2..0x0064bdee`). Client registration `0x004e190b` selects `0x004e6450`. The client looks up the `u32` item ID at `+5` (`0x004e64b2..0x004e64c7`), and the server writes room, x, and y at `+0x5e..+0x60` (`0x0064bdb5..0x0064bddf`). If a custom tail is present, the server writes it starting at `+0x61` (`0x0064bd5f..0x0064bdb2`). The client takes that address and a length of the frame length minus 97 when the encoded length exceeds 97 (`0x004e6610..0x004e662d`). |
| W2 | S2C `0x31` type-specific fields | Client `0x004e6a5b` and `0x004e6a68` sign-extend the words at `+0x16` and `+0x18` on one branch. The words at `+0x27`, `+0x29`, `+0x2b`, and `+0x2d` are routed to different item fields in `0x004e6a30..0x004e6cf0`. Server `0x0064b9ac..0x0064ba57` writes stack-associated words conditionally and includes a branch writing zeros to both. The existing `S2cItemSync` field names and unsigned getters are a codec representation. Domain meaning requires the item category and downstream branch. |
| W3 | C2S `0x25` | In the server handler at `0x00663dce`, the first byte after the opcode begins the source tuple and `+4` begins the destination tuple. Each tuple is three bytes. Loads at `0x00663df1..0x00663e3e` are forwarded to the move path at `0x00663e82`. `C2sPlayerMoveItem` in `jx2-protocol` already defines this shape. |
| W4 | S2C `0x32`, subtype `0x01` | Six-byte frame. Client registration at `0x004e1918` selects `0x004e7850`. Subtype 1 loads item ID from `+2`, resolves it, and removes the matching item-list entry through `0x004fe620` (`0x004e7910..0x004e796d`). It clears the local item request flag through `0x00501770` after a successful ID lookup. |
| W5 | S2C `0x32`, subtype `0x16` | The matched server move path calls `0x0064f77a` with subtype `0x16` and value 0 on failure (`0x004ddfb7..0x004ddfe0`). The emitter writes `[opcode:u8, subtype:u8, value:u32]` and sends six bytes (`0x0064f792..0x0064f7d5`). Client branch `0x004e824a..0x004e8283` clears the item request flag without reading the value or placing an item. |
| W6 | S2C `0x38` | Nine bytes. `0x004ead20` extracts column from bits 0–2, page from bits 3–4, entry type from bits 5–7, and a parameter from bits 8–13. The value at `+5` is dispatched with these fields to `0x0048a2d0`, which writes a 12-byte entry in the page/column array at player `+0x5be0`. Item-backed entries resolve the item ID. This is the QuickBar receive counterpart to the packed-slot C2S writer in [combat-quickbar-and-shortcuts.md](combat-quickbar-and-shortcuts.md). The current `S2cPlayerMoveItemSync` name and placement-oriented test terminology need correction before inventory wiring. REA `ev_4a7285ef16fa259eb9409e26b0d1fbee8c4e290aac6bbe4571760883afa108bc`. |

## Coverage and open verification

`ServerFiles/enter_world.pcap` is 65,979 bytes, SHA-256 `b6b330a9e912ec5e0c1276003908beb9a04793b39cdde3e76331e5f7197a9e7d`. A record-header scan from offset 24 (little-endian `seconds`, `micros`, `captured_len`, `original_len`, then `captured_len` bytes) counts 547 Linux cooked v2 records. REA's packet summary provider required a local Wireshark executable. The capture inventory supplies no labeled move outcome, and no gameplay fields in this file were used as evidence above.

| ID | Owner | Verification condition |
| --- | --- | --- |
| U-1 | TASK-14-02 | Check the shortest populated `0x31` tail emitted by the server, text encoding and termination, and the typed semantics of signed words on representative item categories. Preserve raw bytes where semantic evidence remains incomplete. |
| U-2 | TASK-14-06 | Record one successful move, one rejected move, a split, and a fresh-login snapshot in the local offline environment. Identify the success frame sequence, session boundaries, and whether equip and unequip reuse the normal move path. |

## Addendum (2026-11-28) — W6, U-1, U-2, and Existing Codec Corrections

- **W6 verified (`0x004ead20`, `0x0048a2d0`, `0x004ffb50`):**
  - `entry_type == 0 | 4` forwards `sub_param` directly to `0x0048a2d0`.
  - Other types (including `entry_type == 5`) resolve `value` as item ID via `KItemList::FindSame` (`0x004ffb50`): missing ID (`<= 0`) is silently dropped; only `room == 1` or `room == 2` is accepted; `sub_param` is hardcoded to `0` (`0x004eae03`).
- **U-1 resolved (`S2C 0x31` tail & per-genre words; server `0x0064b422..0x0064be10`, client `0x004e6610..0x004e6d75`):**
  - `+0x61..` (`custom_tail`): `BelongPlayerName` (disabled in both binaries). Server `0x74d11a` returns `""`, always sending 97 bytes (`[pkt+1] == 0x60`). Client `0x4e6613` enters `0x4b39b0` only when `total_len >= 99` (`[pkt+1] > 0x61`) and logs disabled without storing. Preserve trailing bytes opaquely.
  - **Existing codec bug (`crates/jx2-protocol/src/item.rs`):** Wire `+0x27` (`u16`) is **`max_durability` / `max_stack`** (`KItem+0x66`) and wire `+0x29` (`u16`) is **`cur_durability` / `stack_count`** (`KItem+0x72`). The existing Rust struct swapped them.
  - Per-genre word mapping: default uses `+0x16..+0x1b` (`magic_attr_id`), `+0x1c..+0x21` (`magic_level_and_seed`), `+0x27` (`max`), `+0x29` (`cur`), `+0x2b/+0x2d` (`lingqi/max_lingqi`, or hi/lo suit ID when `flags & 0x10000`). `(2, 0x10)` Gu insect sign-extends `i16` at `+0x16` (lifespan) and `+0x18` (hunger) and packs 4 bytes across `+0x27/+0x29`; `(2, 0x12)` LingShi, `(2, 0x14)` Pet, `(0, 0x6b|0x70)` Books, and `(0, 0x71..=0x75)` Armory remap `+0x1c..+0x2d` per `0x004e6a58..0x004e6d73`.
- **U-2 resolved (static client + server trace):**
  - **`S2C 0x33` subtype `0x0b` (10 bytes, `val1 = item_id:u32`, `val2 = room | (x << 8) | (y << 16)`):** emitted by server `0x00770c46 -> 0x0064f7de`, handled by client `0x004e9740 -> 0x004e9fed`. Move/equip/unequip to empty cell = **1× `0x33/0x0b`** (never `0x31`). Swap of two occupied cells = **2× `0x33/0x0b`** (client parks displaced occupant in scratch room `0x21` `(0,0)` via `0x004fe350` on the first frame, then moves it to `src` on the second).
  - **`S2C 0x3b` (7 bytes: `[0x3b, item_id:u32, new_count:u16]`):** emitted by server `0x0064e132`, handled by client `0x004eb200` (updates stack/durability, removes non-equip if `< 1`, clears pending flag). Currently mislabeled `S2cSkillLevelSync` in `jx2-protocol`.
  - **`S2C 0x44` (9 bytes: `[0x44, item_id:u32, cur:i16, max:i16]`):** handled by client `0x004e2380` (removes stackable if `cur < 1`, else writes `0` to `cur`). Currently mislabeled `S2cSkillExpSync` in `jx2-protocol`.
  - **`C2S 0x40` (`SeparateItem`, 6 bytes: `[0x40, room:u8, x:u8, y:u8, split_count:u16]`):** server `0x00669f4e -> 0x0076ba4a`. Success emits **`S2C 0x31`** (new split stack in room `0` hand) + **`S2C 0x3b`** (remaining count); failure emits no packet.
  - **Stack merge (`C2S 0x25` with `src.room == 0 || dst.room == 0`):** emits `S2C 0x32/0x01` + `S2C 0x3b` (+ `S2C 0x31` if partial overflow) (+ `S2C 0x32/0x16`).
  - **Session reset (`KItemList::ClearAll` `0x004fe870`):** **`S2C 0x32` subtype `0x20`** (`0x004e84f6`, logout/role-select) and **fresh-login `S2C 0x23`** (`0x004e2a90` when `PlayerSet` is empty). Same-role map-change `S2C 0x23` preserves items.
- **Reproduce:** `objdump -d -M intel` on `0x004ead20..0x004eae26`, `0x0048a2d0..0x0048a3fe`, `0x004e6610..0x004e6d75`, `0x004e2380..0x004e251c`, `0x004e84f6..0x004e8530`, `0x004e9fed..0x004ea223`, `0x004eb200..0x004eb390` (`z_unpacked.exe`) and `0x0064b422..0x0064be10`, `0x00669f4e..0x00669fde`, `0x00766ffa..0x00768105`, `0x0076ba4a..0x0076bf29`, `0x00770c46..0x00770cb6` (`SO2GameSvrD_unpacked.bin`).

## Addendum (2026-12-16) — S2C 0x31 +0x37/+0x54/+0x61 Field Verification

Static RE of `z_unpacked.exe` `KProtocolProcess::s2cSyncItem` (`0x004e6450`) and its callees:

- **`+0x37` (`padding_37`) is a live boolean flag:** Passed to `0x0052ee20(&item, pkt[0x37])`; if nonzero, calls `0x004b3a00(item, 0x4888a6ff)`; if zero, calls `0x004b3a00(item, 0)`. Value is stored at `[item+0xc18]`.
- **`+0x54` (`u32`) is timeout/expiration:** Passed directly to `0x004b3a00(item, DWORD [pkt+0x54])`, stored at `[item+0xc18]`.
- **`+0x61..` (`custom_tail`, length `pkt_len - 0x60`) formats into `[item+0xbe8]`:** Passed to `0x004b39b0(item, pkt+0x61, len)`, which formats non-empty strings into `[item+0xbe8]` via `ds:0x85f168` (`0x873658`). `generator_param` (`+0x38..+0x54`) and `extra_param` (`+0x58..+0x5e`) remain raw arrays with no separate field-level consumer found in `0x004e6450`.
- **Reproduce:** `objdump -d -M intel --start-address=0x004e6450 --stop-address=0x004e6e00 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (plus `0x0052ee20..0x0052ef00`, `0x004b3a00..0x004b3a80`, `0x004b39b0..0x004b3a00`). Full context: [`s2c-opcode-and-opaque-tail-parity.md`](s2c-opcode-and-opaque-tail-parity.md) §1 Claim 3.
