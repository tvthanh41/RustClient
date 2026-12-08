# Evidence: Character Equipment Eligibility (`CanEquip`) and F3 Stat-Point Allocation

- **Binaries:**
  - Client: `C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`, 19,681,280 bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (JX2-VIP-2022 repack; unpacked canonical binary per RE Rule 10).
  - Server (unpacked ELF64 memory dump): `D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin`, 25,399,296 bytes, SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224` (code LOAD segment `vaddr 0x400000`, `file_off = VA - 0x400000`; paired packed binary `SO2GameSvrD`, 4,940,324 bytes, SHA-256 `882c89f3d328fbfcabe0d80746c3c6ee122270928dcc71a3c1a4ab5e27dbe884`).
- **Date:** 2026-12-01
- **Confidence:**
  - **Observed:** Client `KItemList::CanEquip` (`0x004fe960..0x004ff461`), server `KItemList::CanEquip` (`0x00763f18..0x00764c51`), client pre-move caller (`0x004ceffb..0x004cf068`), `KItem` TSV loader & template-to-instance mapping (`0x004c5f50..0x004c78c3`, `0x004cff80..0x004d0680`), `S2C 0x31` flag decoding (`0x004e67e8..0x004e696d`), `S2C 0x23` identity/route/stat decoding (`0x004e2bc9..0x004e2df0`), static 33-byte route lookup tables (`0x00873134`, `0x00873158`), `S2C 0x34` client dispatch (`0x005087b0..0x00509b00`) and server emitters (`0x0052fab2..0x00530c00`), `KUiPlayerAttributePad` draft/confirm/cancel state machine (`0x007337c0..0x007345e1`), `CoreShell::OperationRequest` (`0x0040aef8..0x0040af29`, `0x0040b182..0x0040b27b`), `C2S 0x28` sender (`0x0050a930`) and server `C2S_PlayerAddProperty` (`0x006681d8..0x006682cf` -> `0x004e15de` -> `0x005a95d8`), `C2S 0x26` subtype `0x0e` sender (`0x0050a9f0`) and server `C2S_Notify(0x0e)` (`0x00664f67` -> `0x0052fab2`), and current Rust anchors (`crates/jx2-item/src/equipment.rs`, `crates/jx2-item/src/catalog.rs`, `crates/jx2-protocol/src/player.rs`, `crates/jx2-protocol/src/social.rs`, `crates/jx2-protocol/src/item.rs`, `crates/jx2-world/src/sync.rs`, `crates/jx2-world/src/tick.rs`, `crates/jx2-app/src/game_session.rs`, `crates/jx2-ui/src/item_screen.rs`, `crates/jx2-screens/src/host.rs`, `crates/jx2-screens/src/main.rs`).
  - **Derived:** Exact Rust `EquipRequirements` producer boundary, separation of server-confirmed vs. local draft/display F3 stat fields, and follow-up implementation slices.
  - **Unobserved (tracked as owned `U-1..U-4`):** Upstream S2C/resource writers for slot-lock bitmask (`KItemList+0x5000`), item faction-reputation loader (`KItem+0x4b8`) and task S2C sync (`Task 0x150`/`0x602`/`0x6b3`), reborn byte S2C writer (`KPlayer+0x1c8`) and reborn stat-cap table resource path, and costume appearance slot writers (`KNpc+0x2d2`/`+0x2d6`).
- **Reproduce:**
  - Client disassembly: `objdump -d -M intel --start-address=<start> --stop-address=<stop> C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` on `0x004fe960..0x004ff461`, `0x004cefa0..0x004cf080`, `0x004b8dc0..0x004b8ef0`, `0x004b9870..0x004b9900`, `0x0048c3d0..0x0048c440`, `0x00495fc0..0x00496260`, `0x004c6150..0x004c7900`, `0x004cff80..0x004d0680`, `0x004e2bc9..0x004e2df0`, `0x004e67e8..0x004e696d`, `0x0040aef8..0x0040af2e`, `0x0040b182..0x0040b28f`, `0x004152b9..0x00415680`, `0x005087b0..0x00509b10`, `0x0050a930..0x0050aa60`, `0x007337c0..0x007345f0`.
  - Server disassembly: `objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=<start> --stop-address=<stop> D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin` on `0x00763f18..0x00764c52`, `0x006681d8..0x006682cf`, `0x004e15de..0x004e1694`, `0x005a95d8..0x005a9842`, `0x00664f67..0x00664f80`, `0x0052fab2..0x00530820`.
- **Used by:** [TASK-15-21](../tasks/FEAT-15/Task-15-21.md), [screen-runtime-assembly.md](screen-runtime-assembly.md) (resolves `U-1`).

---

## 1. Live Equipment Eligibility (`screen-runtime-assembly.md` `U-1` Resolution)

### 1.1 Architectural Finding & Parity Summary

- **Client gate:** `KItemList::CanEquip(KItem* pItem, int nPlace, BOOL bShowError, int nIgnorePearlSlot)` at `0x004fe960..0x004ff461` (`__thiscall`).
  - Pre-dispatch move caller (`0x004ceffb..0x004cf068`) calls `CanEquip` before sending `C2S 0x25` (`C2sPlayerMoveItem`) on both equip into `room == 2` and equip-swap targets.
  - Equip activation (`KItemList::OnEquip` `0x00503af0`) calls `CanEquipByIdx` (`0x004fe900` -> `0x004fe960`) and caches active state in `BYTE [pItem+0xbb1]`.
- **Server gate:** `KItemList::CanEquip` at `0x00763f18..0x00764c51` enforces **1:1 predicate parity** with the client across all 21 steps, plus one server-only Lua callback tail (`0x00764ba4..0x00764c3f`) that calls script function `"CanEquip"` (`0x013eb6ec`) when `DWORD [item+0x574] != 0` and rejects if `DWORD [npc+0x1110] == 1`.
- **Negative finding (verified on both binaries):** Neither client `0x004fe960` nor server `0x00763f18` checks any of the 5 character stats (Strength, Vitality, Dexterity, Energy, Insight; `KNpc+0x38b4..+0x38c2` or `attr[0x12..=0x16]`). Equipment eligibility does **not** depend on allocated stat points.

### 1.2 Complete 21-Step `KItemList::CanEquip` Predicate Matrix

Every predicate below executes in strict top-to-bottom order. On failure, client returns `0` (and displays the listed TCVN3 message when `bShowError != 0`).

| Step | Client VA | Server VA | Predicate (pass condition) | Item Source (`KItem` / TSV / Wire) | Local Player Source (`KNpc`/`KPlayer`/Task) | Error String VA (TCVN3) |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| 1 | `0x004fe97a` | `0x00763f49` | `pItem != NULL` | `ItemInstance` present | — | — |
| 2 | `0x004fe997` | `0x00763f5d` | If `nPlace == -1`, `slot = GetEquipPlace(genre, detail)` (`0x004fe2c0` / `0x00762704`) | `genre`, `detail` | Target slot index | — |
| 3 | `0x004fe9cb..0x004fea64` | `0x00763faf..0x0076402c` | **Left Pearl** (`genre == 0 && detail == 0x7a`, `0x00422710`): (a) PK mode `== 0` (`0x0053c4b0` / `0x005175e6`); (b) pearl uniqueness across equipped slots `[29..=35]` (`0x00861930`, skipping `nIgnorePearlSlot`, `0x00431b60` / `0x00dd8232`): no duplicate `[item+0x60]` or `[item+0x5c]`, and if `WORD [item+0x64] != 0`, at most `1` existing equipped pearl may have `[+0x64] != 0` (`< 2`). | `left_pearl.txt`: `+0x5c` = Col 9, `+0x60` = Col 14, `+0x64` = Col 11 (`0x004d01b2..0x004d01da`) | `KPlayer+0x5da0` PK mode (`0x004e2dcc` in `0x23`, `0x004eb120` S2C); equipped slots `29..=35` | `0x009441a8` (PK), `0x009442a8` (dup/cap) |
| 4 | `0x004fea65..0x004feacc` | `0x0076402d..0x007640ac` | **Task `0x6b3` (1715) special mount rule:** If `GetTaskValue(0x6b3) == 2`: **allow only** `i16 [item+0x6e] == 0x14 && slot == 10` (short-circuits `true` immediately; rejects all other items/slots). Otherwise (`!= 2`): reject if `i16 [item+0x6e] == 0x14 && slot == 10`. | `KItem+0x6e`: Col 18 (`0x004c71f4`, raw int for `detail == 0x69` horse) | `Task 0x6b3` (`1715`) (`U-2`) | — |
| 5 | `0x004feacd..0x004feaee` | `0x007640ad..0x00764134` | **Slot lock mask:** `([KItemList+0x5000] & g_SlotLockBit[slot]) == 0`. Table `0x00875a40` maps slots `0..=31` to `1u32 << slot`, and slots `32..=35` to `0`. | Target `slot` | `KItemList+0x5000` (`U-1`) | — |
| 6 | `0x004feaf0..0x004feb07` | `0x00764135..0x0076415c` | **`KItem::CanDoOperation(7)` (`0x004b8e0d` / `0x0074df46`):** (a) `([item+0xc14] & 0x10) == 0` (item not locked/disabled); (b) if `genre == 0 && detail in {0x6c, 0x6d, 0x6e, 0x6f}` (costumes), `WORD [item+0x72] != 0` (current durability `> 0`). | `S2C 0x31` wire `+0x11` (`series`) bit `0x80` -> `KItem+0xc14` bit `0x10` (`0x004e68c4..0x004e68d6`); wire `+0x29` (`cur_durability`) -> `KItem+0x72` | — | — |
| 7 | `0x004feb08..0x004feb51` | `0x0076415d..0x00764195` | **Faction reputation (`0x004b9870` / `0x0074f234`):** `GetTaskValue(0x150) >= i32 [item+0x4b8]`. | `KItem+0x4b8` (`U-2`) | `Task 0x150` (`336`) (`U-2`) | `0x00943fa8` |
| 8 | `0x004feb52..0x004fed3d` | `0x00764196..0x0076436c` | **Genre `2` (ammo / route-special items):** If `genre == 2`: only `detail in {0x0b, 0x0f, 0x10, 0x14, 0x06}` may pass. For `slot == 12` or `nPlace == -1`, check `route = i8 [npc+0xaa]`: `0x0b -> route in {0, 6}`; `0x0f -> route == 18`; `0x10 -> route == 21`; `0x14 -> (route == 30 && particular in 0..=99) || (route == 32 && particular in 100..=199)` (`0x004b4180`/`0x004b41d0`); `0x06 -> route == i16 [item+0x78]`. Short-circuits `true` on match; rejects otherwise. | `genre`, `detail`, `particular`, `KItem+0x78` = Col 28 (`0x004d054c`) | `KNpc+0xaa` (`route`, from `S2C 0x23 +0x0a`) | `0x00943aa8` |
| 9 | `0x004fed3e..0x004fed50` | `0x0076436d..0x00764385` | **Equipment genre gate:** `genre == 0`. | `genre` | — | — |
| 10 | `0x004fed51..0x004fed92` | `0x00764386..0x007643b8` | **Identified flag:** `([item+0xc14] & 0x01) != 0`. (Books `0x6b`/`0x70` set bit `0x01` at template init `0x004d006d`.) | `S2C 0x31` wire `+0x22` (`bit_flags`) bit `0x01` -> `KItem+0xc14` bit `0x01` (`0x004e67e8..0x004e67f7`) | — | `0x009438a8` |
| 11 | `0x004fedd0..0x004fee1f` | `0x007643b9..0x007643fa` | **Non-novice / branched-camp gate:** If `i16 [item+0x6e] > 0`, require `i8 [npc+0xac] != 0`. | `KItem+0x6e`: Col 18 (`0x004c7237..0x004c7244`, `1` if non-empty else `0` for non-horse) | `KNpc+0xac` = `ROUTE_TO_CAMP[route]` (`0x00496230`, table `0x00873158`) | `0x009439a8` |
| 12 | `0x004fee20..0x004fee49` | `0x007643fb..0x00764428` | **Required route:** If `i16 [item+0x78] > 0`, require `i16 [item+0x78] == i8 [npc+0xaa]`. | `KItem+0x78` = Col 28 (`0x004c7670` -> `0x004d0256`) | `KNpc+0xaa` (`route`, from `S2C 0x23 +0x0a`) | — |
| 13 | `0x004fee4a..0x004ff122` | `0x00764429..0x007647f4` | **Slot-to-detail & costume/outer-coat rules:** Using `EQUIP_DETAIL_TABLE[slot]` (`item-rooms-and-equipment.md`): (a) if `table[slot] == -1`, reject `slot == 12`, else require `detail in 0..=14`; (b) if `table[slot] in {0x6c, 0x6d}` (slots 6, 7) and `i32 [item+0x54] in 1..=10`, require `[item+0x54] == i8 [npc+0xab]` (faction); (c) costume slot conflicts: slot 7 (`0x6d`) with `[+0x54] == 11` rejects if slot 6 or 8 occupied; slot 7 with `[+0x54] in 1..=10` rejects if slot 8 occupied; slot 6 (`0x6c`) rejects if `i16 [npc+0x2d2] == -1`; slot 8 (`0x6e`) rejects if `i16 [npc+0x2d6] == -1`; (d) otherwise require `table[slot] == detail`; (e) `[+0x54] == 1` pairing between slot 6 and slot 7 (if opposite slot is occupied, its `[+0x54]` must also be `1`). | `detail`, `KItem+0x54` = Col 14 (`0x004c70ca` -> `0x004d036e`) | `KNpc+0xab` = `ROUTE_TO_FACTION[route]` (`0x00495fc0`, table `0x00873134`); equipped slots 6/7/8; `KNpc+0x2d2`/`+0x2d6` (`U-4`) | `0x00943aa8` |
| 14 | `0x004ff123..0x004ff192` | `0x007647f5..0x0076489a` | **Effective level check:** If `i16 [item+0x68] > 0`, require `[item+0x68] - KNpc.attr[0xe4] <= effective_level`, where `effective_level = level + reborn_count * 100` (`0x0048c3d0` / `0x00582830`) and `reborn_count = if BYTE [player+0x1c8] > 0 { BYTE [player+0x1c8] + 5 } else { GetTaskValue(0x602) & 0xff }`. | `KItem+0x68` = Col 15 (`0x004c70fa` -> `0x004d022a`; for books `0x6b`/`0x70`, Col 25 lo16 at `0x004d003b`) | `KNpc+0xae` (`level`, from `S2C 0x23 +0x09`), `KNpc.attr[0xe4]` (`S2C 0x34` tag `0x4f` at `0x00509ace`), `KPlayer+0x1c8` (`U-3`), `Task 0x602` (`1538`, `U-2`) | `0x00943ba8` |
| 15 | `0x004ff193..0x004ff1bc` | `0x0076489b..0x007648d2` | **Required sex:** If `i16 [item+0x6a] > 0`, require `i16 [item+0x6a] == i8 [npc+0xa9]` (`1 = male`, `2 = female`). | `KItem+0x6a` = Col 16 (`0x004c7129` -> `0x004d0235`; `0` for books) | `KNpc+0xa9` (`sex`, from `S2C 0x23 +0x07`) | — |
| 16 | `0x004ff1bd..0x004ff1e6` | `0x007648d3..0x0076490a` | **Required body figure:** If `i16 [item+0x6c] >= 0` (**note `>= 0`; `-1` means unrestricted**), require `i16 [item+0x6c] == i8 [npc+0xa8]` (`0..=3`). | `KItem+0x6c` = `Col 17 - 1` (`0x004c7194: sub eax, 1` -> `0x004d0240`, so TSV `0 -> -1`, TSV `1..4 -> 0..3`; `-1` for books) | `KNpc+0xa8` (`figure`, from `S2C 0x23 +0x08`) | — |
| 17 | `0x004ff1e7..0x004ff232` | `0x0076490b..0x0076495f` | **Hardcoded weapon-detail sex exclusions:** Reject `detail == 8` if `sex == 2` (female); reject `detail == 10` (`0x0a`, guqin/zither) if `sex == 1` (male). | `detail` | `KNpc+0xa9` (`sex`) | — |
| 18 | `0x004ff233..0x004ff2aa` | `0x00764960..0x007649f3` | **Allowed weapon bitmask (`slot == 2`):** Read `mask = KNpc.attr[0x33]`. If `slot == 2 && mask != 0`, require `(mask & (1 << detail)) != 0`. | `detail` | `KNpc.attr[0x33]` (`S2C 0x34` tag `0x48` at `0x005099d5`) | `0x00943aa8` |
| 19 | `0x004ff2ab..0x004ff38e` | `0x007649f4..0x00764aac` | **Miji / Secret Book skill level (`detail == 0x70`):** Look up skill `id = i32 [item+0x58]` in `g_SkillManager` (`0x00aeb1e0` / `0x01e8d920`). If `skill->GetSkillStyle(6) in {3, 7}`, require `KSkillList::GetLevel(id, 0) >= 10`. | `KItem+0x58` = Col 8 first token (`0x004c62e1` -> `0x004cffdc`) | Local learned skill levels (`KSkillList`, synced via `combat-learned-skill-sync.md`) | `0x00943ca8` |
| 20 | `0x004ff38f..0x004ff3e0` | `0x00764aad..0x00764b0d` | **Multi-slot occupancy conflict:** `mask = GetEquipSlotMask(item, slot, 1) & ~(1 << slot)` (`0x004cf350` / `0x00779b2a`); require `(mask & [KItemList+0x4ff8]) == 0`. | `item`, `slot` | Occupied equip-slot bitmask `[KItemList+0x4ff8]` | — |
| 21 | `0x004ff3e1..0x004ff44b` | `0x00764b0e..0x00764ba3` | **Recursive sub-item check:** For each attached sub-item in linked list `[item+0xbcc]` (server `[item+0x5c0]`), require `CanEquip(sub_item, -1, bShowError, -1)`. | Sub-item list (socketed/attached items) | Same context | (recursive) |

### 1.3 `S2C 0x23` Identity & Static Route Tables (`KNpc+0xaa/+0xab/+0xac`)

Client `S2C 0x23` (`0x004e2bc9..0x004e2c55`) decodes local player identity fields as follows (verified against `z_unpacked.exe` `0x004e2bcf..0x004e2c07` and `crates/jx2-protocol/src/player.rs:101-117`):
- `+0x07` (`u8`) -> `KNpc+0xa9` (`sex`, `1 = male, 2 = female`, `0x004e2bde..0x004e2be1`; `S2cPlayerNormalSync.sex` in `crates/jx2-protocol/src/player.rs:101-103`).
- `+0x08` (`u8`) -> `KNpc+0xa8` (`figure`, `0..=3`, `0x004e2bcf..0x004e2bd2`; `S2cPlayerNormalSync.figure` at `player.rs:104-107`).
- `+0x09` (`i8` sign-extended to `i16` in client; `u8` in Rust) -> `KNpc+0xae` (`level`, `0x004e2bea..0x004e2bf2`; `S2cPlayerNormalSync.level` at `player.rs:108-115`).
- **`+0x0a` (`i8`) -> `KNpc+0xaa` (`route`, `0..=32`, `0x004e2bff..0x004e2c02`)**, NOT raw camp! `crates/jx2-protocol/src/player.rs:116-117` currently names byte `+0x0a` `camp` (`WorldEntity.camp`), which is actually the player's **route** (`0..=32`). From `route`, `0x004e2c22` and `0x004e2c4a` derive:
  - `KNpc+0xab` (`faction`, `0..=10`) via `0x00495fc0(route)` reading 33-byte table `0x00873134`:
    `[0, 1, 1, 1, 1, 5, 5, 3, 3, 3, 4, 4, 4, 2, 2, 2, 6, 6, 6, 7, 7, 7, 8, 8, 9, 9, 9, 9, 10, 10, 10, 5, 8]`
  - `KNpc+0xac` (`camp` / branched-sect flag, `0 = novice/unbranched, 1..3 = branched`) via `0x00496230(route)` reading 33-byte table `0x00873158`:
    `[0, 0, 1, 3, 3, 0, 2, 0, 3, 2, 0, 1, 2, 0, 3, 2, 0, 1, 1, 0, 2, 3, 0, 3, 0, 1, 1, 2, 0, 2, 2, 1, 3]`

### 1.4 Exact `EquipRequirements` Producer Contract for `ScreenHost::handle_input`

Currently `ScreenHost::handle_input` (`crates/jx2-screens/src/host.rs:644-656`, line `654`) hardcodes `EquipRequirements::Unknown` when calling `handle_input_with_equip_requirements`. `EquipmentView::check_equip_request` (`crates/jx2-item/src/equipment.rs:142,163-167`) maps `EquipRequirements::Unknown` to `EquipRequestDecision::RequirementsUnknown`, and `GameSession::request_item_move` (`crates/jx2-app/src/game_session.rs:1733-1743`) rejects `RequirementsUnknown` (`_ => false`, allowing only `Allowed` or `Occupied` when `requirements == EquipRequirements::Met`). As recorded in `screen-runtime-assembly.md` R8 (and exercised by `crates/jx2-item/tests/equipment_slot_tests.rs:193` and `crates/jx2-screens/tests/item_screens_tests.rs:197-200`, whereas `crates/jx2-app/tests/item_session_tests.rs:383-391` passes `EquipRequirements::Unknown` for non-equip `ROOM_BAG` moves that bypass the `target.room == ROOM_EQUIP` branch), live equip requests through `ScreenHost::handle_input` are **fail-closed blocked** until an authoritative producer supplies `EquipRequirements::Met`.

**Domain ownership split (single source of truth):**
1. **`jx2-item` (`ItemTemplate` in `crates/jx2-item/src/catalog.rs`):** Extend `ItemTemplate` to parse the observed TSV columns used by `CanEquip`: `required_level` (Col 15, already parsed; add Col 25 lo16 override for books `0x6b`/`0x70`), `required_sex` (Col 16), `required_figure` (`Col 17 - 1`, stored as `i16` where `-1` = any), `require_non_novice_or_horse_kind` (Col 18), `required_route` (Col 28), `costume_faction_type` (Col 14), `miji_skill_id` (Col 8 first token for `0x6b`/`0x70`), and `left_pearl` fields (`Col 9`, `Col 11`, `Col 14` for `0x7a`).
2. **`jx2-item` (`EquipEligibilityContext` & `evaluate_equip_requirements` in `crates/jx2-item/src/equipment.rs`):** Pure domain evaluator taking `(&ItemInstance, Option<&ItemTemplate>, target_slot: u8, &EquipmentView, &EquipEligibilityContext) -> EquipRequirements` (plus optional rejection reason enum for UI feedback).
   - **`EquipEligibilityContext` fields (populated by `jx2-world` / `GameSession`):**
     - `level: u16`, `reborn_count: Option<u16>` (`Some(n)` once `KPlayer+0x1c8` / `Task 0x602` are synced, else `None`), `equip_level_reduction: i16` (`S2C 0x34` tag `0x4f`).
     - `sex: u8`, `figure: u8`, `route: u8` (derives `faction` and `camp` via the `0x00873134` / `0x00873158` tables in a single helper).
     - `allowed_weapon_mask: u32` (`S2C 0x34` tag `0x48`, `0` = unrestricted).
     - `pk_mode: Option<u8>` (`KPlayer+0x5da0`, `0` = practice/peace).
     - `learned_skills: &SkillLevels` (for `detail == 0x70` miji `>= 10` check).
     - Optional unobserved-source fields (`Option<...>`): `slot_lock_mask: Option<u32>` (`U-1`), `faction_reputation: Option<i32>` (`U-2`), `task_6b3_state: Option<i32>` (`U-2`), `costume_appearance_valid: Option<(bool, bool)>` (`U-4`).
   - **Evaluation tri-state rule (`Met` / `Unmet` / `Unknown`) & fail-closed seam contract:**
     - **Preserve fail-closed `Unknown` in `check_equip_request` / `request_item_move`:** Keep `EquipmentView::check_equip_request` (`crates/jx2-item/src/equipment.rs:142,163-167`) returning `EquipRequestDecision::RequirementsUnknown` for `EquipRequirements::Unknown`, and keep `GameSession::request_item_move` (`crates/jx2-app/src/game_session.rs:1733-1743`) rejecting `RequirementsUnknown` for `target.room == ROOM_EQUIP` (preserving `screen-runtime-assembly.md` R8, `equipment_slot_tests.rs:193`, and `item_screens_tests.rs:197-200`; non-equip moves such as `ROOM_BAG` in `item_session_tests.rs:383-391` bypass the `ROOM_EQUIP` check and continue passing `EquipRequirements::Unknown`). Only `EquipRequirements::Met` dispatches `C2S 0x25` for equip targets.
     - **Return `EquipRequirements::Unmet`** immediately if **any** observed predicate definitely fails (Steps 1–3, 6, 8–12, 13a/b/d/e, 14 when `reborn_count` is known and `req_level - equip_level_reduction > effective_level`, 15–21), **or** if an optional `U-1..U-4` input is provided (`Some(...)`) and fails its predicate.
     - **Return `EquipRequirements::Unknown` (fail-closed — blocks client `C2S 0x25`)** ONLY when required **observed** inputs are missing: (a) `ItemTemplate` is absent from `ItemCatalog`, (b) local player identity (`S2C 0x23`) has not yet arrived, (c) `pk_mode` is `None` for a Left Pearl (`0, 0x7a, *`, Step 3), or (d) `reborn_count` is `None` **and** `req_level - equip_level_reduction > level` (Step 14 / `U-3`, preventing a false `Unmet` on a reborn character while refusing to guess).
     - **Defer unobserved `U-1..U-4` `None` inputs to server `0x00763f18` (do NOT collapse to `Unknown`):** Because `slot_lock_mask` (`U-1`) applies to all slots `0..=31`, `task_6b3_state` (`U-2`) applies to every equip check (Step 4), `faction_reputation` (`U-2`) applies in Step 7, and `costume_appearance_valid` (`U-4`) applies to slots 6/8, returning `EquipRequirements::Unknown` when those `Option` fields are `None` would contradict fail-closed `request_item_move` and block every live equip. Inside `evaluate_equip_requirements`, a `None` value on any `U-1..U-4` optional field (and `reborn_count == None` whenever base `level >= req_level - equip_level_reduction`, since `reborn_count >= 0` guarantees Step 14 passes) is explicitly **deferred to authoritative server validation (`0x00763f18` -> `S2C 0x32/0x16` on rejection)** instead of collapsing to `Unknown`. Once each `U-1..U-4` producer is wired and populates `Some(v)`, the same evaluator enforces it client-side without API changes.
     - **Return `EquipRequirements::Met`** when all required observed inputs are present and every applicable observed predicate (plus any populated `Some(...)` `U-1..U-4` gate) passes.
3. **`jx2-world` (`crates/jx2-world/src/entity.rs` & `sync.rs`):** Store `route: u8` (from `S2C 0x23 +0x0a`), `allowed_weapon_mask: u32` (from `S2C 0x34` tag `0x48`), `equip_level_reduction: i16` (from `S2C 0x34` tag `0x4f`), and expose `local_equip_context()` on `WorldState` (using `S2cItemSync.bit_flags & 0x01`, `series & 0x80`, and `cur_durability` already carried in `ItemInstance.raw`).
4. **`jx2-screens` (`ScreenHost::handle_input` in `crates/jx2-screens/src/host.rs:644-656`) & `jx2-app` (`GameSession`):** Compute `EquipRequirements` from `evaluate_equip_requirements` for the dragged/active source item and target equip slot before invoking `ItemScreenController::handle_input` -> `GameSession::request_item_move`, removing the hardcoded `EquipRequirements::Unknown` placeholder at `host.rs:654`.

### 1.5 Equipment Eligibility Positive & Rejected Test Cases

| Case | Scenario | Expected Result | Predicate Anchor |
| :--- | :--- | :--- | :--- |
| E-P1 | Identified (`bit_flags & 1 != 0`), unlocked (`series & 0x80 == 0`) sword `(0, 0, 1)`, `req_level = 10`, `req_sex = 0`, `req_figure = -1`, `req_route = 0`, player `level = 10`, `allowed_weapon_mask = 0x01`, slot `2` | `Met` -> `C2S 0x25` dispatched | Steps 6, 9, 10, 13a, 14–18 |
| E-P2 | Level reduction via `S2C 0x34` tag `0x4f`: `req_level = 80`, `level = 75`, `attr[0xe4] = 5` (`80 - 5 <= 75`) | `Met` | Step 14 (`0x004ff123`, `0x00509ace`) |
| E-P3 | Reborn effective level: `req_level = 120`, `level = 20`, `reborn_count = 1` (`20 + 100 >= 120`) | `Met` | Step 14 (`0x0048c3d0`) |
| E-P4 | Genre `2` route-special item: `(2, 0x0f, 1)` on `route = 18` into slot `12` | `Met` (short-circuits before Step 9) | Step 8 (`0x004feb52`) |
| E-P5 | Figure unrestricted: TSV Col 17 = `0` -> `req_figure = -1`, player `figure = 3` | `Met` | Step 16 (`0x004c7194`, `0x004ff1bd`) |
| E-P6 | All observed predicates pass while unobserved `U-1..U-4` inputs (`slot_lock_mask`, `task_6b3_state`, `faction_reputation`, `costume_appearance_valid`) are `None` | `Met` -> `C2S 0x25` dispatched (unobserved `U-1..U-4` gates deferred to server `0x00763f18`) | §1.4 deferred `U-1..U-4` rule |
| E-R1 | Unidentified equip: `bit_flags & 0x01 == 0` | `Unmet` (no `C2S 0x25`) | Step 10 (`0x004fed51`, `0x004e67e8`) |
| E-R2 | Locked/disabled item: `series & 0x80 != 0` | `Unmet` | Step 6 (`0x004b8e0d`, `0x004e68c4`) |
| E-R3 | Zero-durability costume (`detail in 0x6c..=0x6f`, `cur_durability == 0`) | `Unmet` | Step 6 (`0x004b8e29`) |
| E-R4 | Novice / unbranched camp (`route = 1` -> `ROUTE_TO_CAMP[1] = 0`) equipping item with `Col 18 != ""` (`+0x6e = 1`) | `Unmet` | Step 11 (`0x004fedd0`, `0x00873158`) |
| E-R5 | Route mismatch: `req_route = 2`, player `route = 3` | `Unmet` | Step 12 (`0x004fee20`) |
| E-R6 | Hardcoded sex weapon exclusions: `detail = 8` on Female (`sex = 2`), or `detail = 10` on Male (`sex = 1`) | `Unmet` | Step 17 (`0x004ff1e7`) |
| E-R7 | Weapon bitmask exclusion (`S2C 0x34` tag `0x48`): `slot = 2`, `detail = 1`, `allowed_weapon_mask = 0x01` (only bit 0) | `Unmet` | Step 18 (`0x004ff233`, `0x005099d5`) |
| E-R8 | Left Pearl (`0, 0x7a, *`) in non-peace PK mode (`pk_mode != 0`), or duplicate `+0x5c`/`+0x60` across slots `29..=35`, or 3rd special pearl (`+0x64 != 0`) | `Unmet` | Step 3 (`0x004fe9cb`, `0x00431b60`) |
| E-R9 | Miji book (`0, 0x70, *`) whose skill style is `3` or `7` and local skill level `< 10` | `Unmet` | Step 19 (`0x004ff2ab`) |
| E-R10 | Costume slot conflict: slot 7 (`0x6d`) with `Col 14 == 11` while slot 6 or slot 8 occupied | `Unmet` | Step 13c (`0x004fefb0`) |
| E-U1 | Missing `ItemTemplate` in catalog, missing local `S2C 0x23` context, Left Pearl with `pk_mode = None`, OR `effective_req > level` while `reborn_count` is `None` | `Unknown` -> fail-closed blocked by `check_equip_request` / `request_item_move` (no `C2S 0x25`, preserving `screen-runtime-assembly.md` R8) | §1.4 tri-state rule |

---

## 2. F3 Stat-Point Allocation (`C2sPlayerAddProperty` `0x28` & S2C Sync)

### 2.1 Authoritative S2C Sync Sources vs. Display/Draft Fields

Legacy F3 stat allocation lives in `KUiPlayerAttributePad` (vtable `0x00899e7c`, RTTI `0x008fef48`, `WndProc` `0x007359b0`) inside `KUiStatus` (vtable `0x0089a094`, RTTI `0x008fefa8`, alongside `KUiEquipPad` RTTI `0x008fef8c`).

#### A. Server-Confirmed State (Authoritative; NEVER mutated directly by UI clicks)

| Domain Field | Initial Sync (`S2C 0x23`) | Live Delta Sync (`S2C 0x34`) | Client Storage | Server Storage & Emitter |
| :--- | :--- | :--- | :--- | :--- |
| Unspent stat points (`RemainPoint`) | — (arrives via `S2C 0x34`) | **Tag `0x1a`** (`i16`, `0x005090e9`, local player only) | `KPlayer+0x665c` (`i32`) | `KPlayer+0x87180` (`0x0052fdbe..0x0052fdfd`) |
| Base allocated stats `[Str, Vit, Dex, Eng, Ins]` | `+0x15..+0x1d` (`5 × u16`, `0x004e2cb1..0x004e2d00`; note server `0x00648d00` packs `attr[0x12..=0x16]` into `0x23`) | **Tags `0x2f..=0x33`** (`5 × i16`, `0x0050940b..0x00509471`) | `KNpc+0x38b4` (i32), `+0x38b8` (i16), `+0x38bc` (i32), `+0x38c0` (i16), `+0x38c2` (i16) | Server `0x00530341..0x0053049d` |
| Effective stats `[Str, Vit, Dex, Eng, Ins]` (base + gear/buffs) | Same initial `0x23` before first `0x34` | **Tags `0x34..=0x38`** (`5 × i16`, `0x00509472..0x00509507`) | `KNpc.attr[0x12..=0x16]` | Server `0x00530620..0x00530818` |
| Anti-addiction fatigue state | `S2C 0x23 +0xf0..+0xf8` (`kind`, `value_lo`, `value_hi`) | (separate anti-addiction S2C updates) | `KPlayer+0x65f0..+0x65f8` (queried via `GetGameData(0x1b)` at `0x0040fb29`) | Checked by `0x00aaa11c` |
| External / Internal injury | — | Synced via `KNpc` state queried by `GetData(1)` `+0x30`/`+0x34` | `KUiPlayerAttributePad+0xcb24`/`+0xcb28` | Hides F3 `+`/`-` buttons when either `> 0` (`0x00733900`) |

> **Rust gap (`crates/jx2-world/src/sync.rs:383..409`):** `on_npc_tag_value_sync` currently handles only `0x24..=0x2b` (`effective_damage` hi/lo16 pairs) and `0x50..=0x52` (`relation_byte_210`, `kind`, `relation_mode_211`/`relation_submode_212`). It does **not** yet handle tag `0x1a` (`unspent_stat_points`), `0x2f..=0x33` (base stats), `0x34..=0x38` (effective stats), `0x48` (`allowed_weapon_mask`), or `0x4f` (`equip_level_reduction`).

#### B. Local Draft & Display Fields (`KUiPlayerAttributePad`, `0x00733c46..0x007345e1`)

| Field (`KUiPlayerAttributePad` offset) | Meaning | Authority |
| :--- | :--- | :--- |
| `m_nConfirmedRemainPoint` (`+0xc44c`) | Last server-confirmed unspent points (`GetData(2)+0x08`) | Server-confirmed |
| `m_nConfirmedBase[5]` (`+0xc468..+0xc478`) | Last server-confirmed base stats `[Str, Vit, Dex, Eng, Ins]` (`GetData(2)+0x0c..+0x1c`) | Server-confirmed |
| `m_nInnateBaseline[5]` (`+0xc454..+0xc464`) | Route/level static innate stat baseline `[core + level * 0xa5 + route * 5 + 0x2a6b1c]` (`GetData(2)+0x34..+0x44`) | Static table (display-only) |
| `m_nDraftRemainPoint` (`+0xc450`) | `-1` when idle (no draft); otherwise `>= 0` remaining draft points | Local draft (never authoritative) |
| `m_nDraftOrDisplay[5]` (`+0xc47c..+0xc48c`) | **When idle (`+0xc450 == -1`):** `max(0, effective[i] - innate[i])` for display (`0x00733fb0`). **When drafting (`+0xc450 != -1`):** draft base stat initialized from `m_nConfirmedBase[i]` on first `+` (`0x0073420d..0x00734234`) and adjusted by `+`/`-`. | Local display / draft |
| `m_bHasDraft` (`+0xcb2c`) | Set to `1` once at least one `+` increment is staged | Local draft |

### 2.2 Two-Phase Client State Machine (`+`, `-`, Shift-Bulk, Cancel, Confirm)

Clicking `+` on F3 does **not** send a packet immediately. Legacy implements a two-phase local draft with explicit **Confirm** and **Cancel**:

- **Shared `CoreShell::OperationRequest` entry guard (`0x0040aef8..0x0040af29`):** At function entry, `OperationRequest` checks `KNpc.doing == 5 || KNpc.doing == 6` (`0x00422660`, reading `DWORD [KNpc+0xfc]`) and returns early for **all** ops except `0x09`, `0x0a`, and `0x47`. This entry guard therefore suppresses **all four** stat-allocation ops (`0x0b`, `0x0c`, `0x0d`, and `0x0f`) whenever `doing == 5 || 6`.

1. **Button visibility gate (`0x00733900`):** If `external_injury > 0 || internal_injury > 0`, all `+`/`-` controls are hidden.
2. **`+` click (`0x007344e0` -> `OnAdd` `0x00734160`):**
   - Checks anti-addiction fatigue (`GetGameData(0x1b)`): if `kind != 0 && value_lo >= 0x4650` (18,000 s = 5 h), aborts and displays TCVN3 fatigue warning `0x0099faa8`.
   - If `Shift` (`VK_SHIFT`) is held (`0x00734517`), opens a numeric bulk dialog (`0x0072dfe0`) whose callback `0x00734590` applies `N` iterations of `OnAdd`.
   - On first `+` from idle (`m_nDraftRemainPoint == -1 && m_nConfirmedRemainPoint > 0`), snapshots `m_nDraftRemainPoint = m_nConfirmedRemainPoint` and copies `m_nConfirmedBase[0..5] -> m_nDraftOrDisplay[0..5]`.
   - Computes per-stat cap: default `350` (`0x15e`), overridden by reborn cap `GetData(0x24, 1, 0)` -> `0x0053d6c0` -> `0x005fe620` if `> 0` (`U-3`).
   - If `m_nDraftRemainPoint > 0 && m_nDraftOrDisplay[idx] < cap`: decrements `m_nDraftRemainPoint`, increments `m_nDraftOrDisplay[idx]`, sets `m_bHasDraft = 1`, and calls `CoreShell::OperationRequest(0x0b, idx, +1)` (`0x0040b182..0x0040b192` -> `0x0048a7c0`) for **local combat-stat preview only** (zero network traffic; suppressed if `doing == 5 || 6`).
3. **`-` click (`OnSub` `0x007342e0`):**
   - Same fatigue guard (`>= 0x4650`).
   - Requires `m_nDraftOrDisplay[idx] > m_nConfirmedBase[idx]`; decrements `m_nDraftOrDisplay[idx]`, increments `m_nDraftRemainPoint`, calls `OperationRequest(0x0b, idx, -1)`.
   - If `m_nDraftRemainPoint == m_nConfirmedRemainPoint` (all staged points undone), invokes `Cancel` (`0x00734080`).
4. **Cancel / Reset (`0x00734080`):**
   - If drafting (`m_nDraftRemainPoint != -1`), clears `m_nDraftRemainPoint = -1`, copies `m_nConfirmedBase` back to `m_nDraftOrDisplay`, restores client-side preview via `OperationRequest(0x0c, &confirmed_base, remain_point)` (`0x0040b197..0x0040b259`), and triggers `OperationRequest(0x0d, 0, 0)` (`0x0040b25e..0x0040b268` -> `0x0050a9f0`), which transmits **6-byte `C2S 0x26` subtype `0x0e`** (`[0x26, 0x0e, 0x00, 0x00, 0x00, 0x00]`) unless suppressed by the entry `doing == 5 || 6` guard (`0x0040aef8..0x0040af29`).
5. **Confirm (`0x00734400`):**
   - Guards: `m_nDraftRemainPoint != -1`, `m_nConfirmedRemainPoint > 0`, and `m_nDraftRemainPoint < m_nConfirmedRemainPoint`.
   - Computes 5 signed `i16` deltas: `delta[i] = max(0, i16(m_nDraftOrDisplay[i]) - i16(m_nConfirmedBase[i]))` in order `[Str, Vit, Dex, Eng, Ins]`.
   - Calls `OperationRequest(0x0f, &deltas, 0)` (`0x0040b26d..0x0040b27b` -> `0x0050a930`):
     - Subject to the entry state guard (`0x0040aef8..0x0040af29`): suppressed if `KNpc.doing == 5 || KNpc.doing == 6`.
     - Otherwise calls `0x0050a930`, encoding and sending **11-byte `C2S 0x28` (`C2sPlayerAddProperty`)**: `[0x28, i16 str, i16 vit, i16 dex, i16 eng, i16 ins]`.
   - Immediately calls `Cancel` (`0x00734080`), clearing local draft state and invoking `OperationRequest(0x0c)` + `OperationRequest(0x0d)` (sending `C2S 0x26` subtype `0x0e` when not blocked by `doing == 5 || 6`) so the UI reverts to and awaits authoritative `S2C 0x34` confirmation.

### 2.3 Server Wire Processing (`C2S 0x28` & `C2S 0x26 / 0x0e`)

- **Protocol discrepancy note (`crates/jx2-protocol/src/player.rs:547,566-570`):** The doc comment at line `547` claims *"Server validates each delta `0 <= delta < 1000` (`0x006681fa`)"*, and `C2sPlayerAddProperty::new` (`player.rs:566-570`, asserted in `crates/jx2-protocol/tests/player_tests.rs:413-416`) enforces `!(0..1000).contains(&v)` in code. **Disproved by server disassembly (`0x006681d8..0x006682cf`):** there is no `< 1000` check at `0x006681fa`. **Follow-up Slice E** (not Slice B) updates `C2sPlayerAddProperty::new`, its doc comment at line `547`, and `player_tests.rs:413-416` to remove the fabricated `< 1000` upper-bound guard while keeping `v < 0` rejection for client-constructed deltas (matching client `Confirm` clamping at `0x00734400`). Actual server validation is:
  1. **`C2S_PlayerAddProperty` (`0x006681d8..0x006682cf`):**
     - Anti-addiction fatigue check (`0x0066822d` -> `0x00aaa11c`): rejects the **entire** packet if `kind != 0 && value_lo > 0x4650` (note: server uses strict `> 0x4650`, client uses `>= 0x4650`).
     - Loops `i = 0..5` (Str, Vit, Dex, Eng, Ins), calling `KPlayer::AddProperty(player, i, delta[i])` (`0x004e15de`) **independently per slot** (earlier valid slots commit even if a later slot fails!).
  2. **`KPlayer::AddProperty` (`0x004e15de..0x004e1694`):**
     - Rejects slot if `KPlayer::CheckState(0x100)` (`0x004e4a02`: `([player+0x8721c] & 0x100) != 0`) or `npc == NULL`.
     - Rejects slot if `remain_point ([player+0x87180]) < delta[i]`.
     - Calls `KNpc::AddProperty(npc, i, delta[i])` (`0x005a95d8..0x005a9842`):
       - Rejects slot if `delta[i] <= 0`.
       - Computes `cap = if reborn == 0 { 350 (0x15e) } else { RebornCapLookup(reborn, 1) (0x00ae324e -> 0x00efaca2) }`.
       - Rejects slot if `base[i] + delta[i] > cap`.
       - On success: adds `delta[i]` to base stat, recalculates derived combat stats (`0x0060d976`, `0x005c3a7e`, `0x0060731c`, `0x0060dbae`, `0x005d7062`), returns `1`.
     - On `KNpc::AddProperty == 1`: deducts `delta[i]` from `remain_point ([player+0x87180])`.
  3. **Authoritative response & rejection behavior:**
     - **No dedicated ACK or error opcode exists for `C2S 0x28`.** Rejected slots (or fatigue-rejected packets) are silently skipped.
     - **`C2S_Notify` (`0x26`) subtype `0x0e` (`0x00664f67` -> `0x0052fab2`):** Zeros the server's cached "last synced" shadow values on `player+0x5cf0` (`[+0xb0]`, `[+0xb4]`, `[+0xc4..+0xd4]`, etc.), forcing the next `S2C 0x34` delta-sync pass to emit authoritative tag `0x1a` (`RemainPoint`), tags `0x2f..=0x33` (base stats), tags `0x34..=0x38` (effective stats), and derived combat stats. Because the client sends `0x26/0x0e` right after `C2S 0x28` (and on Cancel), both accepted and silently rejected allocations converge to server truth.

### 2.4 F3 Stat Allocation Positive & Rejected-Response Scenarios

| Case | Scenario | Client Behavior | Server / Sync Outcome |
| :--- | :--- | :--- | :--- |
| S-P1 | Normal single-stat allocate: confirmed `remain = 5`, `Str base = 20`; user clicks `+Str` twice, then `Confirm` | `+` stages `draft_remain = 3`, `draft_base[0] = 22` (no packet). `Confirm` sends `C2S 0x28 [2,0,0,0,0]` + `C2S 0x26/0x0e` and clears draft. Confirmed fields stay `remain = 5, base = 20` until `S2C 0x34`. | Server commits `+2 Str`, emits `S2C 0x34` tags `0x1a=3`, `0x2f=22`, `0x34=22+bonus`. UI updates confirmed + display. |
| S-P2 | Multi-stat Shift-bulk allocate + partial `-` undo before `Confirm` | Bulk stages `+10 Vit`, `-` removes `3`, `Confirm` sends `[0,7,0,0,0]` + `0x26/0x0e`. | Server commits `+7 Vit`, syncs via `S2C 0x34`. |
| S-P3 | Undo all staged points via `-` or click `Cancel` | Draft resets (`draft_remain = -1`), local preview restores confirmed base, sends `C2S 0x26/0x0e`, never sends `C2S 0x28`. | Server refreshes `S2C 0x34`; confirmed values unchanged. |
| S-R1 | Cap reached (`base[i] == 350` for non-reborn) | `+` is a no-op locally; `Confirm` disabled if `draft_remain == confirmed_remain`. If a crafted `C2S 0x28` exceeds cap, server silently skips slot. | `0x26/0x0e` resync confirms `remain` and `base[i]` unchanged. |
| S-R2 | Anti-addiction fatigue lock (`kind != 0 && value_lo >= 0x4650`) | `+` and `-` immediately block and emit fatigue warning `0x0099faa8`; no draft created, no `C2S 0x28`. | Server independently rejects entire `C2S 0x28` if `value_lo > 0x4650`. |
| S-R3 | External or internal injury (`> 0`) | F3 hides all `+`/`-` buttons (`0x00733900`). | No `C2S 0x28` sent. |
| S-R4 | Disallowed `NpcDoing` state (`5` or `6`) at `+`/`-`/`Cancel`/`Confirm` | `CoreShell::OperationRequest` entry guard (`0x0040aef8..0x0040af29`) blocks all ops except `0x09`/`0x0a`/`0x47`, suppressing `0x0b`, `0x0c`, `0x0d`, and `0x0f`. At `Confirm`, `OperationRequest(0x0f)` suppresses `C2S 0x28`, `Cancel` clears local draft UI fields (`m_nDraftRemainPoint = -1`, `m_nDraftOrDisplay = m_nConfirmedBase`), and `OperationRequest(0x0c)` / `0x0d` are likewise suppressed (neither `C2S 0x28` nor `C2S 0x26/0x0e` is sent). | Zero outbound stat packets; server values unchanged. |
| S-R5 | Server silent rejection (stale client `remain`, `CheckState(0x100)`, or race) | Client sent `C2S 0x28` + `C2S 0x26/0x0e` and cleared draft without overwriting confirmed fields. | Server drops rejected slot(s) silently; `S2C 0x34` from `0x26/0x0e` restores authoritative `remain` and `base[0..5]`. |
| S-R6 | Partial-slot server acceptance (e.g. `remain = 3`, client sends `[2, 2, 0, 0, 0]`) | Client awaits `S2C 0x34`. | Server commits `Str +2` (`remain -> 1`), rejects `Vit +2` (`1 < 2`), syncs `0x1a=1`, `0x2f=old+2`, `0x30=old`. |

---

## 3. Open Unknowns (`U-n`) & Verification Probes

Every predicate in `KItemList::CanEquip` and `C2S_PlayerAddProperty` is observed on both client and server. Only four upstream data/sync producers outside these handlers remain unobserved and MUST NOT be guessed:

| ID | Owner | Gap | Concrete Verification Probe |
| :--- | :--- | :--- | :--- |
| U-1 | Follow-up Slice B (`jx2-world`) | S2C packet writer for `KItemList+0x5000` (equip slot-lock bitmask checked at `0x004fead9`). | Xref all writes to `[ecx+0x5000]` / setter `0x00503f80` in `z_unpacked.exe` (`objdump` scan for calls to `0x00503f80` or `0x5000` in `KItemList` / protocol handlers) and check `SO2GameSvrD_unpacked.bin` writers to server slot-lock mask (`0x007640ad`). |
| U-2 | Follow-up Slice A/B (`jx2-item` / `jx2-world`) | (a) Exact TSV/wire source of `KItem+0x4b8` (`req_faction_rep`, checked at `0x004b98af`); (b) S2C task-value sync opcode populating client `GetTaskValue` for tasks `0x150` (336, faction rep), `0x602` (1538, reborn count), and `0x6b3` (1715, special mount). | Disassemble `KItem` constructors/loaders referencing `+0x4b8` (`0x004b1beb`, `0x004b45e9`, `0x004d235e`) and trace `KTask::SetTask` callers in `0x004e1800..0x004ef000` to pin the S2C task-sync opcode. |
| U-3 | Follow-up Slice B/D (`jx2-world` / `jx2-data`) | (a) S2C writer for `KPlayer+0x1c8` (reborn byte > 5); (b) PAK/TSV resource path loaded into the reborn stat-cap table queried by `0x0053d6c0 -> 0x005fe620` (and server `0x00ae324e -> 0x00efaca2`). | Trace callers/init of the table owning `0x0053d6c0` (stride `0x7e0` client / `0x970` server) and xrefs to `0x0053d710` (`+0x1c8` accessor). Until resolved, default non-reborn cap `350` (`0x15e`) is observed; return `Unknown` for level check if `reborn_count` is `None` and `level < effective_req`. |
| U-4 | Follow-up Slice B (`jx2-world`) | Writers of `KNpc+0x2d2` and `KNpc+0x2d6` (costume appearance slot validity checked at `0x004ff020`/`0x004ff050` for slots 6 and 8). | Trace writes to `[npc+0x2d2]` / `[npc+0x2d6]` around `0x004edddf` / `KNpcRes` equip sync in `z_unpacked.exe`. |

---

## 4. Proposed Follow-Up Implementation Slices

Every slice below is atomic, respects single-source-of-truth ownership, and explicitly names both its **production caller** and its **assembly-layer seam test**.

| Slice | Target Crate / Module | Scope | Production Caller | Assembly-Layer Seam Test |
| :--- | :--- | :--- | :--- | :--- |
| **Slice A: Item Requirement Template & Pure Evaluator** | `crates/jx2-item/src/catalog.rs`, `crates/jx2-item/src/equipment.rs` | Parse TSV columns 14, 16, 17 (`- 1`), 18, 28, book Col 8 / Col 25 lo16, and `left_pearl` Col 9/11/14 into `ItemTemplate`; add `ROUTE_TO_FACTION` (`0x873134`), `ROUTE_TO_CAMP` (`0x873158`), `EquipEligibilityContext`, and `evaluate_equip_requirements(...) -> EquipRequirements` covering observed Steps 1–21 (tri-state `Met`/`Unmet`/`Unknown`: `Unknown` only for missing template/local `S2C 0x23`/required observed inputs, while unobserved `U-1..U-4` `None` inputs are deferred to server `0x00763f18` per §1.4). | `ScreenHost::handle_input` (`crates/jx2-screens/src/host.rs:644`) reading `world.session` (`GameSession` / `WorldState`) context. | Unit + catalog-backed seam test in `crates/jx2-item/src/equipment.rs` covering `E-P1..E-P6`, `E-R1..E-R10`, `E-U1` against parsed TSV fixtures (`weapon.txt`, `cloth.txt`, `book.txt`, `left_pearl.txt`). |
| **Slice B: `S2C 0x34` Stat/Equip Tags & `WorldState` Producer** | `crates/jx2-world/src/entity.rs`, `crates/jx2-world/src/sync.rs`, `crates/jx2-protocol/src/player.rs` (`S2cPlayerNormalSync` `+0x0a` `route` doc only; `C2sPlayerAddProperty::new` guard/doc update is owned by **Slice E**) | Decode `S2C 0x34` tags `0x1a` (`unspent_stat_points`), `0x2f..=0x33` (confirmed base stats), `0x34..=0x38` (effective stats), `0x48` (`allowed_weapon_mask`), and `0x4f` (`equip_level_reduction`) in `on_npc_tag_value_sync`; store `route` from `S2C 0x23 +0x0a`, `anti_addiction` fatigue, and expose `WorldState::local_equip_context()` and `WorldState::local_stat_allocation_state()`. | `GameSession::feed_network_frame` (`crates/jx2-app/src/game_session.rs:1337,1567`) -> `WorldSimulation::apply_decoded_server_packet` (`crates/jx2-world/src/tick.rs:122,139`) -> `WorldSyncHandler::handle_packet` (`crates/jx2-world/src/sync.rs:250,258,284`) on `ServerPacket::PlayerNormalSync` (`0x23`) and `ServerPacket::NpcTagValueSync` (`0x34`). | Packet-to-world seam test in `crates/jx2-world/src/sync.rs` feeding encoded `S2C 0x23` + `S2C 0x34` frames and asserting `local_equip_context()` and confirmed vs. effective stat separation. |
| **Slice C: Wire `EquipRequirements` into `ScreenHost` & `GameSession`** | `crates/jx2-screens/src/host.rs`, `crates/jx2-app/src/game_session.rs` | Replace the hardcoded `EquipRequirements::Unknown` at `host.rs:654` with `evaluate_equip_requirements` evaluated from `WorldState::local_equip_context()`, `ItemCatalog`, `EquipmentView`, and local `SkillLevels`; keep `EquipmentView::check_equip_request` (`crates/jx2-item/src/equipment.rs:142,163-167`) and `GameSession::request_item_move` (`crates/jx2-app/src/game_session.rs:1733-1743`) fail-closed on both `Unmet` and `Unknown` (`screen-runtime-assembly.md` R8), dispatching `C2S 0x25` only on `Met` (with unobserved `U-1..U-4` `None` inputs deferred inside `evaluate_equip_requirements` per §1.4 so live equips are not blocked). | `crates/jx2-screens/src/main.rs` (`ScreenApp::window_event`, lines 199, 247) -> `ScreenHost::handle_window_event` (`crates/jx2-screens/src/host.rs:570`) -> `ScreenHost::handle_input` (`host.rs:644`) -> `ItemScreenController::handle_input` (`crates/jx2-ui/src/item_screen.rs:188`) -> `GameSession::request_item_move` (`crates/jx2-app/src/game_session.rs:1684`). | Assembly-layer seam test in `crates/jx2-screens/src/host.rs` driving F3 equip click/drop through `ScreenHost::handle_input` for `Met` (including deferred `U-1..U-4` `None` inputs -> emits `C2sPlayerMoveItem`), `Unmet` (e.g., wrong sex/route/unidentified/weapon-mask -> zero packets + feedback), and `Unknown` (missing template / uninitialized `S2C 0x23` -> fail-closed zero packets, preserving R8). |
| **Slice D: F3 Two-Phase Stat Draft Controller & Confirm/Cancel UI** | `crates/jx2-ui/src/item_screen.rs`, `crates/jx2-screens/src/host.rs` | Implement `StatAllocationDraft` state machine in F3 controller/UI (confirmed vs. draft remain/base, `+`/`-`/Shift-bulk, cap `350`/reborn, fatigue `>= 0x4650`, injury hide, `Cancel`, `Confirm`), surfacing Confirm/Cancel actions to `ScreenHost` (no immediate send on `+`, never mutating confirmed stats locally). | `crates/jx2-screens/src/main.rs` -> `ScreenHost::handle_window_event` (`host.rs:570`) -> `ScreenHost::handle_input` (`host.rs:644`) -> `ItemScreenController::handle_input` (`crates/jx2-ui/src/item_screen.rs:188`). | Assembly-layer seam test in `crates/jx2-screens/src/host.rs` verifying `S-P1..S-P3` and `S-R1..S-R4`: `+` stages draft without packets, `Confirm` invokes `world.session` stat allocation + resync, `Cancel` invokes resync only, fatigue/cap/injury/doing-5-6 block staging or sends. |
| **Slice E: `C2S 0x28` & `C2S 0x26/0x0e` Dispatch + Authoritative Resync** | `crates/jx2-protocol/src/player.rs` (update `C2sPlayerAddProperty::new` guard at lines `566-570` and doc at line `547`, plus `crates/jx2-protocol/tests/player_tests.rs:413-416`), `crates/jx2-app/src/game_session.rs`, `crates/jx2-screens/src/host.rs` (reuse existing `C2sNotify` `0x26` in `crates/jx2-protocol/src/social.rs:825` via `ClientPacket::Notify(C2sNotifyEnvelope::standard(0x0e, 0))` at `social.rs:933,940` and `dispatcher.rs:287`) | Add `GameSession::request_add_property([i16; 5])` and `GameSession::request_stat_resync()` gated on `NpcDoing != 5 && != 6` (matching `CoreShell::OperationRequest` entry guard `0x0040aef8..0x0040af29` blocking `0x0b`/`0x0c`/`0x0d`/`0x0f`); transmit `ClientPacket::PlayerAddProperty(C2sPlayerAddProperty)` (`0x28`) followed by `ClientPacket::Notify(C2sNotifyEnvelope::standard(0x0e, 0))` (`C2S 0x26/0x0e`), and reconcile F3 confirmed/display values solely upon incoming `S2C 0x34` tags `0x1a` / `0x2f..=0x38`. | `ScreenHost::handle_input_with_equip_requirements` (`crates/jx2-screens/src/host.rs:658`), which owns `world.session: GameSession` (`host.rs:209`) and invokes `world.session.request_add_property(...)` / `world.session.request_stat_resync()` directly on F3 Confirm/Cancel. | End-to-end session seam test in `crates/jx2-app/src/game_session.rs` covering `S-P1`, `S-R4` (both `0x28` and `0x26/0x0e` suppressed in `doing == 5 || 6`), `S-R5` (server silent drop + `0x26/0x0e` `S2C 0x34` rollback), and `S-R6` (partial-slot acceptance). |

---

## Addendum (2026-12-08) — Correction: Wire Stat Order Is `[Str, Dex, Eng, Vit, Ins]` (`[0, 1, 2, 3, 4]`), NOT `[Str, Vit, Dex, Eng, Ins]`

- **Used by:** [TASK-22-30B](../tasks/FEAT-22/Task-22-30B.md)
- **Confidence:** `observed` (`z_unpacked.exe` `0x5164a4..0x516570`, `0x733fb0..0x734040`, `0x734400`, `0x50a930`; `SO2GameSvrD_unpacked.bin` `0x5a95d8` jump table `0x13875a8`; live user F3 screenshot)

1. The 5 base stat slots across `S2C 0x23` (`+0x15..+0x1d`), `S2C 0x34` base (`0x2f..=0x33`) and effective (`0x34..=0x38`), `KNpc.attr[0x12..=0x16]`, `C2S 0x28`, `SO2GameSvrD::KNpc::AddProperty` (`0x5a95d8`), and F3 `[TextAttrs]` `_txt20.._txt24` are **strictly 1:1 `[0, 1, 2, 3, 4]`**:
   - `0`: `Sức mạnh` (`Strength`, `attr[0x12]`, `0x2f`/`0x34`, `gblvarStrength2*`)
   - `1`: `Thân pháp` (`Dexterity`, `attr[0x13]`, `0x30`/`0x35`, `gblvarDesterity2*`)
   - `2`: `Nội công` (`Energy`, `attr[0x14]`, `0x31`/`0x36`, `gblvarEnergy2*`)
   - `3`: `Gân cốt` (`Vitality`, `attr[0x15]`, `0x32`/`0x37`, `gblvarVitality2*`)
   - `4`: `Linh hoạt` (`Insight`/`Observe`, `attr[0x16]`, `0x33`/`0x38`, `gblvarObserve2*`)
2. Earlier §2.1 & `f3-attribute-pad-and-hud-zorder.md` Addendum assumed `[Str, Vit, Dex, Eng, Ins]`, causing `LEGACY_STAT_WIRE_ORDER = [0, 2, 3, 1, 4]` (`item_screen.rs:752`) to scramble `Thân pháp`, `Nội công`, and `Gân cốt` on both F3 display and `+`/`-` allocation. Replace with identity `[0, 1, 2, 3, 4]`.
