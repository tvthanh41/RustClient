# Evidence: F4 bag actions and F5 skill learning

- **Binary:** `C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`. The specimen is the JX2-VIP-2022 repack.
- **Comparison binary:** `D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin` — 25,399,296 bytes — SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`. This is a separate 2021 server build.
- **Date:** 2026-12-01
- **Confidence:** Observed instructions, table entries, decoded archive members, and server script branches. Derived data ownership and client/server joins. Live input, packet order, and approval/cancellation scenarios were not captured.
- **Reproduce:** For code and tables use the commands below with each cited VA range. For asset observations use `jx2_vfs::pak::PakArchive::open` and `read_file_by_hash` on the named archive. Use the SHA-256 of decoded member bytes to verify extraction.
- **Used by:** [TASK-15-22](../tasks/FEAT-15/Task-15-22.md) and [TASK-15-22-01 through -07](../tasks/FEAT-15/INDEX.md).

```powershell
$client = 'C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe'
$server = 'D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin'
Get-FileHash -LiteralPath $client,$server
objdump -d -M intel --start-address=0x00504e70 --stop-address=0x00504f60 $client
objdump -s --start-address=0x008fdbe8 --stop-address=0x008fdc6c $client
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x006650ca --stop-address=0x0066556d $server
```

The cited VAs map to file offsets by subtracting `0x00400000`. For the server jump tables, add each signed 32-bit entry to its table base. REA/Ghidra 12.1.4 corroborated the panel constructors, sort functions, and learning sender in `ev_ecd97338ef5a6936312abf0eec8bcae5203531975fb42da5c035477a6d0ef8e8`, `ev_fbe2dd950bc79a332e77d136e2233e7d7baa2076d34f55ef19039fc47b4e929a`, and `ev_1a1242901e696240220f276c561ef8b8d7246d30956cc84bc89f5da1e3b89853`. The first focused batch did not decompile both window message handlers, so the handler claims below use objdump.

## F4 use and sort

| ID | Anchor | Observation |
| --- | --- | --- |
| B1 | `KUiItem` constructor `0x006c2ef0`, matrix binding `0x006c007f..0x006c009a`, matrix event switch `0x006936bb..0x006936ca` and `0x0069385a..0x006938d4` | `ItemBox` binds to the matrix at `KUiItem+0x435c`. Matrix message `0x205` (right-button up) can forward `0x513` for an object. The bag's `0x513` branch at `0x006c3e27..0x006c40f6` includes context-dependent operations, including the target-room move from `0x006c3f7f` through `0x006c0710`. The latter constructs room `0x0c` as destination and calls core request `0x0b`, the existing item-move path. For an ordinary consumable in a neutral bag, the activation gesture and outbound command remain U-1. |
| B2 | `0x006c00c6..0x006c00db`, `0x006c3463..0x006c348c`, `0x006c3ad2..0x006c3af7`, `0x0041c81f..0x0041c831` | `SortOutItem` opens confirmation from the button at `KUiItem+0x2c54`. The accept branch for message `0x501` with result ID `6` and zero option calls core request `0xc7` for room `2`. The nonzero option skips the request. |
| B3 | `0x005047e0..0x0050499b`, `0x005049b0..0x00504bcc`, `0x00504e70..0x00504f5f`, `0x0048a1c0..0x0048a2cf`, `0x00507ad0..0x00507b5f` | The client prepares an ordered item list for the room, scans target cells in row order, and uses the existing movement path whenever source and target differ. The update caller at `0x0048a0a9..0x0048a0ba` advances the list only with the item request guard clear. The serializer emits ordinary seven-byte `C2S 0x25`. The sort entry checks room-lock state via `0x00503140` and exits before preparing moves when locked. Exact ordering, stack policy, and continuation after a move rejection remain U-2. |
| B4 | Server `0x00663dce..0x00663e8d` and `0x004ddfb7..0x004ddfe0` | Sort moves reach the ordinary move handler. Use the existing authoritative placement, scratch-room swap, and failure contracts in [Item synchronization and move requests](item-sync-and-move-protocol.md). A move rejection emits `S2C 0x32/0x16`. An empty destination move emits one `0x33/0x0b` placement; a two-item swap emits two. |

The paths `\settings\item\ibsort.ini` and `\settings\item\ib.txt` appear near `0x004848ab..0x0048490f`. The `settings_c.pak` members `0xd920993a` and `0xbcf2b2c0` match the loose server copies (decoded SHA-256 `7a00963357e6386b499f3f760e5c86ea0652e438dafb8e0f17b0b469b4188c27` and `623dccd8f6c863abb6f2c244183ae0d4434c7d051f1a0a684e63b705b7b0500d`). The first contains shop category names and descriptions. The second contains offer rows with `GiveItem1Genre` and `WantItem1Count` columns. These are item exchange configuration and supply no ordering rules for B3.

## F4 item protection

| ID | Anchor | Observation |
| --- | --- | --- |
| L1 | `0x006c0150..0x006c017c`, `0x006c35be..0x006c36b1`, `0x006c23df..0x006c2451` | F4 binds `BtnLock` and `BtnPassword`. The first branches on player protection state, opening the lock selector or a password dialog. The selector includes `BtnLock`, `BtnUnlock`, `BtnViewLockItem`, and `BtnConfirmUnlock`. The UI entry and resulting player-wide protection protocol are distinct from ordinary item moves and equipped-slot mask handling. |
| L2 | Client `0x0050bf40..0x0050c025`, `0x0040be15..0x0040beaa`. Server ELF dynamic symbol `KProtocolProcess::C2S_ItemLockOp` at `0x0066aaa6`, table `0x013ab3e8` | Fixed 130-byte `C2S 0x54`. Byte 1 is the operation. Two 64-byte opaque input fields start at `+0x02` and `+0x42`. The serializer zeroes each field, then copies from the corresponding pointer when present. Server operation `1` and `0x0e` pass the first field to `0x00a253e4`, and operation `2` passes both fields to `0x00a25490`. Credential preparation and the complete lock/unlock UI transition chain remain U-3. |
| L3 | Server `0x00a253e4..0x00a2548f`, `0x0066aceb..0x0066ad2c`, `0x0064f77a..0x0064f7dd`. Client `0x004e868c..0x004e875c` and `0x004e88fd..0x004e8918` | `S2C 0x32/0x2b` is six bytes. The first LE word at `+2` is the operation or status kind and the second at `+4` is its result/value. For operation 1, the server sets player flag `0x00800000`, emits an auxiliary kind-8 value, and replies with kind 1, result 1. If the flag is already set, the handler returns 0, sends kind 1/result 0, and leaves that flag set. Client kind 1/result 1 sets the flag, kind 1/result 0 preserves it, and kind 0 assigns the flag from its result. Kind 7 updates a different flag `0x04000000`. These responses address player/session state and carry no item ID. |

## F5 metadata and branch layout

| ID | Anchor | Observation |
| --- | --- | --- |
| S1 | `0x0046c3a4..0x0046c420`, `settings.pak` member `0x0de8e5e0` | The skill loader reads `Name` from `skills.txt` by ID. The selected plaintext settings archive is 2,494,662 bytes, SHA-256 `8ec328874c16c1c8bb1f9aa32e5f2e70e23cbe96e637a4087437e7adff249154`. Its member at `0x2067ee` matches the plaintext fixture in [Skill data and level resolution](skill-data-and-level-resolution.md). IDs 20 and 26 decode with the repository text decoder to `Khinh công` and `Kim Chung Tráo`. The sampled TSV header has `Faction` and `Route` columns and supplies no description column. |
| S2 | `0x004627be..0x004627d5`, F5 info action `0x006d7180..0x006d71e0` and text lookup `0x0040ce3a -> 0x004677f0` | The skill resource loader opens `\ui\common\skill\技能学习条件说明.txt`. In F5 the info action looks up a skill ID, copies the returned text into a bounded buffer, and opens a text box. The decoded TSV member `0x8371fe2b` in `Client-2021-Offline-Original/data/ui.pak` is 35,568 bytes at `0x11681`, SHA-256 `67da69493cff5f40f3aef040d27b728f610821a1b2a713db2b51ae45194357d4`. Its six columns are ID, skill name, introduction, level requirement, supporting-skill requirement, and reputation requirement. ID 26 has all four descriptive fields; ID 20 has none. Those are display fields. Server-side eligibility comes from the script below. |
| S3 | `0x006d4d0e..0x006d4d79`, `0x006d4eb8..0x006d50f0`, `0x006d5140..0x006d5cbb` | F5 reads the local route through core data selector 0, range-checks it to 0–32 and indexes the 33-pointer route table at `0x008fdbe8`. It loads a route-specific layout and a separate common movement-skill layout. Branch membership comes from `Main.SkillNum` and `SkillBox_N.SkillId`. The `LeadLine_N` links are layout node references, with some optional endpoints. The layout therefore supplies branch membership and presentation, while `LocalSkillRoster` supplies learned levels. |

`ui.pak` is 7,174,838 bytes, SHA-256 `be00f3ec6cd1674b59cb5860e2f3169358ef3ae92d48e407a7fa7438d9f7444e`. Hashing the NUL-terminated GBK names referenced by the route table with the raw prefix `5c75695cb5dac8fdb0e65c` using `jx2_vfs::hash_bytes` yields the following sequence in route index order. All 23 unique hashes are in the base archive.

```text
db793830 db793830 fe3e39f6 30f24cc2 43742c90 db793830 ecbe8125 db793830
8dd9d5b7 2d4c9c27 db793830 f2ac33c8 a0ac6f7d db793830 0a535919 a23ce166
db793830 72ae08b6 fac5f5d4 db793830 30e09afd 948c7f5e db793830 a8d70a7e
db793830 1037d3e0 103995d0 04472208 db793830 bceb6c6e 051633b4 46eea6d8
e5b72c74
```

| Example | Decoded member | Observable values |
| --- | --- | --- |
| Route 0, `0xdb793830` | Offset `479644`, 2,037 bytes, SHA-256 `257ecaacf0e0086819f96b40e998f783226e7377b86090e902d806fcc72fc352` | `SkillNum=0`. |
| Route 2, `0xfe3e39f6` | Offset `471773`, 6,342 bytes, SHA-256 `17b1395fce61a66cf73ec20d7009e0c668fd932c26fc1740430d7b90707a5874` | `SkillNum=12`. Node order is `21,22,23,26,24,25,29,27,28,30,31,32`. |
| Common movement skill, `0xedd10ced` | Offset `497313`, 127 bytes, SHA-256 `dec88329cf8fdd7468abeba5c9b3aca54ab2f0131789120cf9784e4088680099` | `SkillBox_Jump.SkillId=20`. |

## F5 learning request and confirmation

| ID | Anchor | Observation |
| --- | --- | --- |
| S4 | `0x006d70a4..0x006d70e1 -> 0x0040cbc1 -> 0x0050aab0` | The `0x565` button event with action tag 1 requests learning for the selected skill ID. The sender writes exactly `[0x26, 0x07, skill_id:u32 LE]`. `0x006d7103..0x006d717b` instead updates the local displayed use level, a separate action. |
| S5 | Server `0x006648f8`, selector at `0x013ab0c0+4*7`, body `0x006650ca..0x00665568` | Server subtype 7 reads the ID at `+2` and selects a faction script by the local NPC's signed route byte at `+0xd2`. An unmapped route or missing script exits before the call. A mapped route invokes `learnskill(id)` and records the selected ID on the player for the dialogue. Route 2 targets the Shaolin script whose raw legacy path starts at `0x013aaa00`. |
| S6 | `Dev2021/GameServer2021/script/ÖÐÔ­Ò»Çø/ÉÙÁÖ/npc/Ðþ±¯.lua` lines 1–2, 264–308, SHA-256 `955914c94957c4dd641ef567e66d7461d848d74c17d2f6bf91fca759db3e49f7`. Shared `script/global/¼¼ÄÜÊ÷²Ù×÷.lua` lines 39–66 and 70–136, SHA-256 `64358ed848284a36e1927ca5f2295b61f26d2a19eee8bf29d8c5124f4b1512ad`. | Requesting an eligible skill presents a `Say` choice. `yeslearn` revalidates level, prerequisite skills, experience, reputation and cash. Success deducts EXP and cash and calls `LearnSkill(id)` or `LevelUpSkill(id)`. A missing/at-cap skill returns before the confirmation prompt in the sampled path. Decline or eligibility failure does not call either skill mutator. The sampled workflow uses these resources rather than a client-maintained pool of spendable skill points. |
| S7 | Client `0x004e7c16..0x004e7cab`, existing Rust `EntitySync` learned-level dispatch | The authoritative learned-level projection consumes `S2C 0x32/0x03` and uses the existing `LocalSkillRoster`. A positive base level updates the ID and zero removes it. See [Learned combat skill sync](combat-learned-skill-sync.md). The exact learning-dialogue frame pair and response sequence from the sampled server remain U-4. |

## Open contracts and probes

| ID | Owner | Verification condition |
| --- | --- | --- |
| U-1 | TASK-15-22-06 | In the local test server, trace the matrix button event and core request for an occupied neutral F4 cell holding a consumable and a second cell holding an unusable item. Capture the C2S bytes and the count/removal or rejection frames. Repeat with empty space and an active drag to distinguish control routing from activation. |
| U-2 | TASK-15-22-04 | Trace the queue comparator at `0x0048d2d0`, temporary placement at `0x00504bd0`, and `0x005049b0` after a rejection. Capture a mixed-footprint and stackable room-2 example plus a mid-sort rejected move. Pin ordering keys, stack behavior, and whether the continuation stops or re-plans before wiring the command. |
| U-3 | TASK-15-22-05 | Capture the F4 selector and password dialog transitions on a disposable test character for configured/unconfigured protection, success, invalid password, and cancel. Trace the buffers before `0x0050bf40` using controlled test input, retaining the field shape and transformation rather than any credential. Confirm initial state and reversal before exposing an action. |
| U-4 | TASK-15-22-07 and FEAT-16 dialogue | Capture an accepted and declined `Say` interaction and a cap/eligibility failure. Trace request, response, option reply, resource sync and the learned-level delta. A separate remaining-skill-point field or opcode has not been observed. A profile that claims to support a point pool needs its own positive server writer and client reader evidence before adding a point counter. |

No legacy client or matching local server process was available for these runtime probes during the static investigation.

## Addendum (2026-12-01 — TASK-15-22 review)

Static disassembly of `z_unpacked.exe` (`SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) and `SO2GameSvrD_unpacked.bin` (`SHA-256 = ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`) corrects two items above and records static entry points for `U-1`–`U-3`:

1. **L3 complete `S2C 0x32/0x2b` client dispatch (`0x004e868c..0x004e89bd`, 15-entry jump table `0x004e96dc` for `kind 0..=0x0e`):**
   - `kind 0` (`0x004e86de`): assigns player flag `0x00800000` from `result != 0`.
   - `kind 1` and `kind 0x0e` (`0x004e86fa`, shared target): when `result == 1`, sets flag `0x00800000` to `true`; otherwise leaves `0x00800000` unchanged.
   - `kind 5` (`0x004e882e..0x004e8868`): sets both `0x00800000` and `0x01000000` to `(result == 0)` — a nonzero result clears protection flag `0x00800000`, while result `0` sets it.
   - Non-`0x00800000` cases: `kind 2` (`0x004e8761`) clears `0x02000000` (and decrements retry byte at `player+0x87b8` when `result != 1`); `kind 3` (`0x004e87af`) sets `0x01000000` and records timer state; `kind 4` (`0x004e87fe`) sets `0x01000000 = (result == 0)`; `kind 6`/`0x0d` (`0x004e886d`) sets `0x02000000 = (result == 1)`; `kind 7` (`0x004e88fd`) sets `0x04000000`; `kind 8` (`0x004e8919`) writes `player+0x87b8`.
2. **B3 / U-2 correction (sort comparator and single-cell stepping):**
   - `0x0048d2d0` is `std::_Tree::erase` (called at `0x00504b99` to remove the front entry of the map at `this+0x5044`), not a comparator.
   - Sort key construction at `0x005048ca..0x00504937` builds `(list_idx: i32, genre: i32 [0x4b3820], detail: i32 [0x4b3860], particular: i32 [0x4b38a0])` and inserts it via `0x005051a0`.
   - The actual comparator (`0x00505450 -> 0x005058e0..0x0050596f`) compares signed `i32` fields strictly ascending in order `(genre, detail, particular, list_idx)`.
   - The sort target scan (`0x00504b26..0x00504b78`) advances `(x, y)` by single cells (`x += 1; if x >= width { y += 1; x -= width }`), with no multi-cell footprint sizing.
   - Remaining `U-2` static RE scope: stacking/temp placement in `0x00504bd0` and `S2C 0x32/0x16` rejection behavior on `this+0x5044`.
3. **L2 / U-3 static server dispatch (`0x0066aaa6..0x0066ad2c`, jump table `0x013ab3e8` for `op 0..=0x0e`):**
   - `op 1`/`0x0e` -> `0x00a253e4(field_a)`, `op 2` -> `0x00a25490(field_a, field_b)`, `op 3` -> `0x00a2553a()`, `op 4` -> `0x00a25588()`, `op 6`/`0x0d` -> `0x00a258c4(field_a)`, `op 0x0b` -> `0x00a25a9a(field_a)` (also emits `kind 7`).
   - Remaining `U-3` static RE scope: client credential preparation before `0x0050bf40` and lock/unlock UI transitions.
4. **B1 / U-1 static anchor:**
   - `KUiItem` helper `0x006c0360` (called from `0x006c4158` / `0x006c4168`) calls `CoreShell::OperationRequest(0x16, &obj, 5)` at `0x006c04f6..0x006c050a` (with an optional confirmation gate via `GetGameData(0x7d, &obj, 5)` at `0x006c045f..0x006c04f1`) and `OperationRequest(0x25, &obj, 0)` at `0x006c0594..0x006c05a7`. Remaining `U-1` static RE scope: neutral-bag click entry into `0x006c0360`, wire bytes emitted by `OperationRequest(0x16)`, and server consumption/rejection frames.

## Addendum (2026-12-01 — U-2 resolution)

Static disassembly of `z_unpacked.exe` (`19,681,280` bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`, `file_offset = VA - 0x00400000`) and `SO2GameSvrD_unpacked.bin` (`25,399,296` bytes, SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`, `file_offset = VA - 0x00400000`) resolves `U-2` completely (Confidence: **observed** for all instructions, strings, `.text` xrefs, and server guards; **derived** for Rust `item_id` tie-breaker mapping):

1. **`0x00504bd0..0x00504f5f` (`file 0x104bd0..0x104f5f`) is Pearl Bag quick-deposit (`room 0x18`), NOT room-2 sort or temporary placement:**
   - `0x00504bee` (`file 0x104bee`) immediately returns when `room != 0x18`. It scans room `2` (`this+0x78`), filters items with `0x00504e30 -> 0x00422710`, enqueues `(2, x, y)` onto a separate queue `this+0x5064` (state `this+0x507c..0x5088`), is invoked from CoreShell `0x0041c9af`/`0x0041c9bf`, and advances via `S2C 0x33/0x0b` (`0x004ea21e -> 0x00504db0`). System strings are `"Bỏ vào nhanh bắt đầu..."` (`0x009b19a8`, `file 0x5b19a8`) and `"Bỏ vào nhanh kết thúc"` (`0x009b1aa8`, `file 0x5b1aa8`).
   - Room-2 sort (`0x005047e0` / `0x005049b0`) never calls `0x00504bd0` and uses no temporary cell or separate stacking pass.
2. **Room-2 sort preparation (`0x005047e0..0x0050499e`, `file 0x1047e0..0x10499e`) and ordering (`0x005058e0..0x0050596f`, `file 0x1058e0..0x10596f`):**
   - Whitelists rooms `{2, 3, 0x18}` (`0x005047fe..0x00504810`). Checks lock gate `0x00503140` (`file 0x103140`: `([this+0x4ffc] & 0x1) != 0`, matching `BOX_STATE_ACTIVE_LOCK_GATE`) at `0x00504815..0x00504838`; when locked, posts `"Rương đang khóa..."` (`0x0091e0a8`, `file 0x51e0a8`) and exits without touching `this+0x5044`.
   - Clears `this+0x5044` (`0x0050485e -> 0x0048c820`), scans `room` in row-major order via `KInventory::FindNextItem` (`0x00517360`, `file 0x117360`), reads `genre` (`u8` zero-extended at `0x004b3820`), `detail` (`u8` zero-extended at `0x004b3860`), `particular` (`u16` zero-extended at `0x004b38a0`), and `list_idx` (1-based `KItemList::m_Items[]` slot index allocated from `this+0x4fec`, not a wire field), and inserts into `std::map` at `this+0x5044` ordered strictly ascending by `(genre, detail, particular, list_idx)`.
   - Resets target cursor `(this+0x503c, this+0x5040) = (0, 0)` (`0x0050496a..0x00504981`) and posts `"Bắt đầu, trong quá trình sắp xếp không được vào thao tác"` (`0x009b17a8`, `file 0x5b17a8`).
   - Rust mapping (derived): `InventoryState` stores `BTreeMap<u32, PlacedItem>` without a client-local `m_Items[]` slot array; ascending `item_id: u32` serves as the deterministic unique tie-breaker corresponding to `list_idx` when `(genre, detail, particular)` collide.
3. **No stack merging during room-2 sort (client + server double-confirmed):**
   - Client `0x005047e0..0x00504bcc` never merges stacks and never routes through `ROOM_HAND` (`0`); every move uses `src.room == 2 && dst.room == 2`.
   - Server `KItemList::SwitchItem` (`SO2GameSvrD_unpacked.bin` `0x007675fe..0x0076765b`, `file 0x3675fe..0x36765b`) enters stack-merge ONLY when `src.room == 0 || dst.room == 0` (`0x00767636..0x0076764d`). For `room 2 -> room 2`, two identical partial stacks ALWAYS swap cells (emitting 2× `S2C 0x33/0x0b`) and preserve both item IDs and stack counts unchanged.
4. **Step dispatch (`0x005049b0..0x00504bcc`, `file 0x1049b0..0x104bcc`) and authoritative swap order:**
   - Driven from `KPlayer::Activate` (`0x0048a0b5`, `file 0x08a0b5`). Exits immediately when `this+0x5044` is empty (`0x007b25b0`) or request guard `[this+0x48] != 0` (`0x004221b0`, `file 0x0221b0`).
   - Peeks `it = map.begin()` (`0x005a85d0`), dynamically re-reads live `(src_x, src_y)` from `m_Items[list_idx]` (`+0x300/+0x304` at `0x00504a4e..0x00504a75`), and when `(src_room, src_x, src_y) != (dst_room, dst_x, dst_y)` calls `KPlayer::SwitchItem` (`0x0048a1c0`, `file 0x08a1c0`), which sets `[this+0x48] = 1` (`0x00501750`) and emits 7-byte `C2S 0x25` (`0x00507ad0`, `file 0x107ad0`).
   - Ignores `0x0048a1c0`'s return value, unconditionally advances target `(x, y)` in row-major single-cell order (`x += 1; if x >= width { y += 1; x -= width }`, `0x00504b26..0x00504b78`), erases `it` (`0x00504b99 -> 0x0048d2d0`), and posts `"Sắp xếp kết thúc."` (`0x009b18a8`, `file 0x5b18a8`) when empty.
   - Server swap emission order (`0x00767e0c..0x00767fc6`, `file 0x367e0c..0x367fc6`): emits `S2C 0x33/0x0b(src_item, dst)` first (`0x00767ed0 -> 0x00770c46`), then `S2C 0x33/0x0b(dst_item, src)` second (`0x00767fc6 -> 0x00770c46`). Client `S2C 0x33/0x0b` (`0x004e9fed..0x004ea223`, `file 0x0e9fed..0x0ea223`) parks the displaced occupant in scratch room `0x21` `(0,0)` (`0x004fe350`) on Frame 1 and clears `[this+0x48]` (`0x00501770`) on each frame; Rust must wait for both confirmed placements (with the displaced item out of `0x21`) before dispatching the next move.
5. **Rejection continuation on `S2C 0x32/0x16` (`0x004e824a..0x004e8283`, `file 0x0e824a..0x0e8283`) — skip-and-continue (no stop, no replan):**
   - Exhaustive `.text` (`0x00401000..0x0085f000`) immediate scan for `0x5044` confirms `this+0x5044` is referenced only by `KItemList` ctor/dtor (`0x004fd5ca`, `0x004fd6f8`, EH `0x007cb92e`/`0x007cb9ae`), `0x005047e0` (`0x0050485a`, `0x00504933`), and `0x005049b0` (`0x005049cc`, `0x00504a1b`, `0x00504a32`, `0x00504b95`, `0x00504ba3`).
   - On `S2C 0x32/0x16` (`[0x32, 0x16, 0x00, 0x00, 0x00, 0x00]`, emitted on server failure at `0x004ddfb7..0x004ddfe0`, `file 0x0ddfb7..0x0ddfe0`), client `0x004e827e` calls only `0x00501770` (`[this+0x48] = 0`). It does NOT clear `this+0x5044`, does NOT re-plan, and does NOT retry or roll back the entry/target cursor already erased and advanced at `0x00504b26..0x00504b99`.
   - Therefore, on `ItemMoveRejected` during an active sort run, the runner clears `pending_move`, **skips the rejected step, and continues dispatching the next remaining planned entry** (re-reading its live confirmed source cell before sending `C2S 0x25`, or ending cleanly if no entries remain).

Reproduce:

```powershell
$client = 'C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe'
$server = 'D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin'
objdump -d -M intel --start-address=0x005047e0 --stop-address=0x00504f60 $client
objdump -d -M intel --start-address=0x004e824a --stop-address=0x004e8288 $client
objdump -d -M intel --start-address=0x004e9fed --stop-address=0x004ea228 $client
objdump -d -M intel --start-address=0x0048a0a9 --stop-address=0x0048a2cf $client
objdump -d -M intel --start-address=0x00503140 --stop-address=0x00503160 $client
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x007675fe --stop-address=0x00767661 $server
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x00767e0c --stop-address=0x00767fcb $server
```

## Addendum (2026-12-01 — U-3 resolution)

Static disassembly of `z_unpacked.exe` (`19,681,280` bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`, `file_offset = VA - 0x00400000`), `Shiina.dll` (`2,185,728` bytes, SHA-256 `4ed822383bcaf499f9daa996e7a16720d8702374e8665488179670d4e3365d92`, image base `0x10000000`), and `SO2GameSvrD_unpacked.bin` (`25,399,296` bytes, SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`, `file_offset = VA - 0x00400000`) resolves `U-3` completely (Confidence: **observed** for all client/server instructions, IAT/PLT symbols, strings, and jump tables; **derived** for Rust session/UI state mapping):

1. **Client credential validation, hashing, and `C2S 0x54` serialization (`0x006dbc00..0x006dc6f1`, `0x0040ae60..0x0040beca`, `0x0050bf40..0x0050c025`):**
   - **Plaintext length & confirmation rules:** Password dialog (`0xbc5cf0`, vtable `0x00893df4`) reads up to 32 bytes from `WndEdit` (`0x00712ec0`) and enforces **`3..=8` bytes** (`add eax, -3; cmp eax, 5; ja`) in all three submit paths:
     - Mode `0` (verify / unlock, `0x006dbc00..0x006dbd20`, `file 0x2bbc00..0x2bbd20`): single edit box (`this+0x194`) checked to `3..=8` bytes (`0x006dbc49..0x006dbc4f`); invalid length posts error (`0x0095e6a8`) and emits no packet.
     - Mode `1` (set initial protection password, `0x006dc3a0..0x006dc4a7`, `file 0x2bc3a0..0x2bc4a7`) and Mode `2`/`3` (change password, `0x006dc4b0..0x006dc603`, `file 0x2bc4b0..0x2bc603`): call validator `0x006dbd30..0x006dbee2` (`file 0x2bbd30..0x2bbee2`), which verifies `strcmp(new_pw [+0x2cc], confirm_pw [+0x404]) == 0` (mismatch posts `0x0095e1a8`) and checks `new_pw` (and `old_pw [+0x194]` in mode `2`/`3`) length in `3..=8` bytes (`0x006dbe7c..0x006dbecb`).
   - **Hash transformation (identical to `C2sBoxOperation` `0x3c`):** Each output 64-byte slot is zeroed via `memset(dst, 0, 0x40)` (`0x007aa312`), then filled by indirect IAT call `DWORD PTR ds:0x0085f05c` (`0x006dbc8c`, `0x006dc43e`, `0x006dc554`, `0x006dc565`). Runtime-bound IAT slot `0x0085f05c` (`file 0x45f05c`) holds `0x100c2bb0` = **`Shiina.dll!KG_EDStringToMD5String`** (export ordinal 201, RVA `0x000c2bb0`, `file 0x0c1fb0`). `KG_EDStringToMD5String` hashes the exact raw plaintext bytes (no salt, no case folding) and formats all 16 MD5 bytes using `"%02X%02X..."` (`Shiina.dll` `0x101008a8`), yielding **32 uppercase ASCII hex bytes + 32 trailing `0x00` bytes**. Immediately after hashing, the dialog zeroes the stack plaintext buffer(s) (`0x006dbc97..0x006dbcb3`, `0x006dc449..0x006dc465`, `0x006dc573..0x006dc5af`).
   - **CoreShell command routing (`vtable[+0x30]` = `0x0040ae60`, jump table `0x0040c394` indexed by `id - 2`):**
     - `0x2b` (`0x0040be15`) -> `0x0050bf40(0x01, field_a, NULL)` (set initial protection password / enable protection).
     - `0x2c` (`0x0040be43`) -> `0x0050bf40(0x02, field_a, field_b)` (change password: old MD5, new MD5).
     - `0x2d` (`0x0040be5c`) -> `0x0050bf40(0x03, NULL, NULL)` (start force-unlock countdown).
     - `0x2e` (`0x0040be71`) -> `0x0050bf40(0x04, NULL, NULL)` (cancel force-unlock countdown).
     - `0x2f` (`0x0040be86`) -> `0x0050bf40(0x06, field_a, NULL)` (verify password / unlock session).
     - `0x30` (`0x0040beb4`) -> `0x0050bf40(0x0b, field_a, NULL)` (confirm per-item unlock).
     - `0x31` (`0x0040be2c`) -> `0x0050bf40(0x0e, field_a, NULL)` (alternate-UI set password, caller `0x007266a4`).
     - `0x32` (`0x0040be9d`) -> `0x0050bf40(0x0d, field_a, NULL)` (alternate-UI verify password, caller `0x007266de`).
   - **Wire frame (`0x0050bf40..0x0050c025`, `file 0x10bf40..0x10c025`):** Fixed **130 bytes** (`0x82`): `[0x54, op, field_a[64], field_b[64]]`. Zeroes both 64-byte slots (`0x007aa312`), copies 64 bytes from each non-null pointer via `0x007aaa52` (`memcpy`, identical to `C2S 0x3c` at `0x00507c06`/`0x00507c18`), and sends `0x82` bytes.

2. **Four-bit player protection state model (`CoreShell::GetGameData` `0x00414990` -> `0x004163db..0x004164e7`):**
   - `KPlayer+0x668c` (client writer `0x0048a0d0`, `file 0x08a0d0`) mirrors server `KPlayer+0x8720c` (reader `0x004d49b8`, writer `0x004dcea8`) with four independent protection flags queried via `GetGameData(0x13, sub, 0)` (`0x004163db..0x0041645d`, `file 0x0163db..0x01645d`):
     - `sub = 0` (`0x00800000`): **Protection configured / enabled** (password exists; `item_protection_enabled()` in Rust).
     - `sub = 1` (`0x01000000`): **Force-unlock countdown active**.
     - `sub = 2` (`0x02000000`): **Session password verified / unlocked** (authorizes unlock actions for this session without disabling `0x00800000`).
     - `sub = 3` (`0x04000000`): **Per-item pending-unlock items present**.
   - `GetGameData(0x14, 0, 0)` (`0x00416462`, `file 0x016462`) returns `u8` remaining password retries at `player+0x87b8`.
   - `GetGameData(0x15, 0, 0)` (`0x00416474`, `file 0x016474`) returns remaining force-unlock hours (`u16` at `player+0x87ba` minus elapsed hours since `player+0x87bc`).

3. **F4 lock/unlock selector, password dialog, and `CoreDataChanged(0x7f)` UI transitions:**
   - **F4 `BtnLock` (`KUiItem+0x3e74`, `0x006c35be..0x006c3629`, `file 0x2c35be..0x2c3629`):** Queries `GetGameData(0x13, 0, 0)` (`0x00800000`).
     - When `0x00800000 == 0` (unconfigured): writes callback tag `[KUiItem+0x42d0] = 1`, opens password dialog (`0x006dcf70`, mode `1`, target `KUiItem`). On Confirm (`0x006dc3a0`), dialog writes `MD5(pw)` to `KUiItem+0x42d4` and sends `0x501(1)` -> `KUiItem` `0x006c395d` invokes `CoreShell(0x2b, +0x42d4, 0)` (`C2S 0x54 op=0x01`) and closes dialog (`0x006dba70`).
     - When `0x00800000 != 0` (configured): opens lock selector `KUiLockItem` (`0xbc1df4`, `0x006c31c0`).
   - **`KUiLockItem` selector (`0x006c23df..0x006c2451`, WndProc `0x006c1970..0x006c1be0`, `file 0x2c1970..0x2c1be0`):**
     - `BtnLock` (`+0x220`, `0x006c19b1..0x006c19fd`): enters per-item lock cursor mode (`0x01000000`; out of scope for TASK-15-22-05).
     - `BtnUnlock` (`+0x494`, `0x006c1a02..0x006c1ab2`): requires `0x00800000 != 0`. If `0x02000000 == 0` (session still locked), writes `[KUiItem+0x42d0] = 3` and opens password dialog (`0x006dcf70`, mode `0`, target `KUiItem`). On Confirm (`0x006dbc00`), dialog writes `MD5(pw)` to `KUiItem+0x42d4` and sends `0x501(3)` -> `KUiItem` `0x006c39c9` invokes `CoreShell(0x2f, +0x42d4, 0)` (`C2S 0x54 op=0x06`) and closes dialog (`0x006dba70`). If `0x02000000 != 0`, enters per-item unlock cursor mode (`0x02000000`).
     - `BtnViewLockItem` (`+0x708`, `0x006c1ad0`): invokes CoreShell `0x85`.
     - `BtnConfirmUnlock` (`+0x97c`, enabled only when `0x04000000 != 0` at `0x006c0c62..0x006c0c94`): opens password dialog mode `0` -> `0x006c1ba1` invokes `CoreShell(0x30)` (`C2S 0x54 op=0x0b`; per-item, out of scope).
   - **F4 `BtnPassword` (`KUiItem+0x40a0`, `0x006c362e..0x006c36b1`, enabled only when `0x00800000 != 0` at `0x006c1db4..0x006c1dee`):** Checks `GetGameData(0x14)` (retries); if `0` calls `0x006c0ca0(2)` (exhausted error), else sets `[KUiItem+0x42d0] = 2`, opens password dialog mode `3`, and on Confirm `0x006c398c` invokes `CoreShell(0x2c, old_md5, new_md5)` (`C2S 0x54 op=0x02`).
   - **Cancel / Escape (`0x006dcf04..0x006dcf16`, `0x006dd297`, `0x006dc0d0 -> 0x006dba70`):** Clicking Cancel (`+0x178c`) / Close (`+0x1a00`) or pressing `ESC` (`0x1b`) closes and destroys `0xbc5cf0` without posting `0x501` and without emitting any C2S bytes.
   - **Server outcome callbacks (`CoreDataChanged(0x7f, kind, result)` at `0x00634a0d..0x00634b3c`, jump table `0x00636068`):**
     - `kind 1` (`0x006c32c0..0x006c335e`): `result != 0` opens `KUiLockItem` and refreshes F4; `result == 0` posts `"error, have itempass already!!!"` (`0x008927e0`).
     - `kind 2` (`0x006c0ca0..0x006c0da2`): `result == 1` posts success; `result == 0` re-opens change-password dialog; `result == 2` posts retry-exhausted error.
     - `kind 6` (`0x006c0ed0..0x006c0fe2`): `result == 1` activates unlocked cursor mode; `result == 0` re-opens unlock password dialog with formatted remaining retries from `GetGameData(0x14)`; `result == 2` posts retry-exhausted error without reopening.

4. **Server `C2S_ItemLockOp` (`0x0066aaa6..0x0066ad2c`), `KItemLock` handlers (`0x00a253e4..0x00a25b40`), and `S2C 0x32/0x2b` response matching:**
   - **ELF PLT resolution** (`.dynsym` at `file 0x53b0`, `.dynstr` at `file 0x16828`): `0x0044bfc8` (GOT `0x1e8ee88`, sym 300) = **`memcpy`**; `0x0044c098` (GOT `0x1e8eef0`, sym 315) = **`memcmp`**. Server stores and compares all **64 bytes** binary-exact, making the 32 trailing `0x00` padding bytes wire-significant.
   - **`S2C 0x32/0x2b` wire format (`0x0064f77a..0x0064f7dd`):** 6 bytes `[0x32, 0x2b, kind_lo, kind_hi, result_lo, result_hi]` (`u32 LE = (result << 16) | kind`). `C2S_ItemLockOp` tail (`0x0066aceb..0x0066ad2c`) ALWAYS replies with `kind = req.op` and `result = handler_return_value`.
   - **Complete jump table `0x013ab3e8` (`op 0..=0x0e`) and exact reply sequences:**
     - `op 0x01` / `0x0e` (`0x0066ab45 -> 0x00a253e4(lock, player, field_a)`): if `0x00800000` already set -> returns `0` -> emits `[kind=op, result=0]`. Otherwise `memcpy(lock+8, field_a, 64)`, sets `0x00800000 = 1`, emits auxiliary `[kind=8, result=10-fail_count]` (`0x00a2544b..0x00a25484` via `0x00a2597a`), returns `1`, and tail emits `[kind=op, result=1]`.
     - `op 0x02` (`0x0066ab6f -> 0x00a25490(lock, player, field_a, field_b)`): calls day-rollover check (`0x004e18de`); if `fail_count ([lock+1]) > 9` returns `2`; else `memcmp(lock+8, field_a, 64) == 0` -> `memcpy(lock+8, field_b, 64)`, clears `0x02000000 = 0`, returns `1`; mismatch -> `fail_count += 1`, returns `0`. Tail emits `[kind=2, result]`.
     - `op 0x03` (`0x0066aba1 -> 0x00a2553a`): records force-unlock start time, sets `0x01000000 = 1`, returns `0x150` (336 h) -> emits `[kind=3, result=0x150]`.
     - `op 0x04` (`0x0066abc3 -> 0x00a25588`): clears force-unlock flag, clears `0x01000000 = 0` (returns `1` if previously set else `0`) -> emits `[kind=4, result]`.
     - `op 0x06` / `0x0d` (`0x0066ac3b -> 0x00a258c4(lock, player, field_a)`): calls `0x004e18de`; if `fail_count > 9` clears `0x02000000 = 0`, returns `2`; else `memcmp(lock+8, field_a, 64) == 0` -> sets `0x02000000 = 1`, returns `1`; mismatch -> clears `0x02000000 = 0`, increments `fail_count += 1`, returns `0`. Tail emits `[kind=op, result]`.
     - `op 0x0b` (`0x0066ac65 -> 0x00a25a9a(lock, player, field_a)`): per-item confirm unlock; emits `[kind=7, has_pending]` then `[kind=0x0b, result]`.
     - Unmapped ops (`0x00, 0x05, 0x07..0x0a, 0x0c`): default `result = 0` -> emits `[kind=op, result=0]`.
   - **Client `S2C 0x32/0x2b` matching (`0x004e868c..0x004e89bd`):**
     - `kind 0`: `0x00800000 = (result != 0)`.
     - `kind 1` / `0x0e`: if `result == 1`, `0x00800000 = true`; if `result != 1`, `0x00800000` unchanged.
     - `kind 2`: `0x02000000 = false`; if `result != 1`, `player+0x87b8 -= 1`.
     - `kind 5`: `0x00800000 = (result == 0)` and `0x01000000 = (result == 0)`.
     - `kind 6` / `0x0d`: if `result == 1`, `0x02000000 = true`; else `0x02000000 = false` and `player+0x87b8 -= 1`.
     - `kind 7`: `0x04000000 = (result != 0)`.
     - `kind 8`: `player+0x87b8 = result as u8`.
   - **Note on clearing `0x00800000`:** There is no single-packet C2S op that directly clears `0x00800000`; `0x00800000` transitions `true -> false` only on server-pushed `kind=0, result=0` or force-unlock expiry `kind=5, result=1`. The in-session F4 lock/unlock cycle therefore uses **`op 0x01`** (unconfigured -> enables `0x00800000 = true`, session locked `0x02000000 = false`) followed by **`op 0x06`** (configured -> verifies password and sets session-unlocked `0x02000000 = true` while `0x00800000` remains `true`).

5. **Initial login status sync (`SO2GameSvrD_unpacked.bin` `KItemLock::Load`, `0x00a24960..0x00a2518e`, `file 0x624960..0x62518e`):**
   - If `[lock+8] == 0` (no password configured): emits no `kind=0` frame; client starts with all four flags `false` (and Rust `item_protection_enabled() == None` until a status frame arrives).
   - If `[lock+2] != 0` and force-unlock elapsed time `> 0x127500` s (14 days, `0x00a24a72..0x00a24b05`): zeroes lock struct, clears `0x00800000` & `0x01000000`, emits `[kind=5, result=1]`.
   - If `[lock+2] != 0` and unexpired (`0x00a24b0a..0x00a24b91`): sets `0x01000000 = 1`, emits `[kind=3, remaining_hours]`.
   - If `[lock+8] != 0` (configured, `0x00a24b92..0x00a24c34`): sets `0x00800000 = 1`, emits `[kind=0, result=1]` (`[0x32, 0x2b, 0x00, 0x00, 0x01, 0x00]`) followed by `[kind=8, result=10-fail_count]` (`[0x32, 0x2b, 0x08, 0x00, rem_lo, rem_hi]`). Session-unlock `0x02000000` always starts `false` on login.
   - If any per-item pending unlocks exist (`0x00a2511e..0x00a25170`): sets `0x04000000 = 1`, emits `[kind=7, result=1]`.

Reproduce:

```powershell
$client = 'C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe'
$shiina = 'D:/Games/Volam/Client-2021-Offline-Original/Shiina.dll'
$server = 'D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin'
Get-FileHash -LiteralPath $client,$shiina,$server
objdump -d -M intel --start-address=0x0050bf40 --stop-address=0x0050c028 $client
objdump -d -M intel --start-address=0x0040be15 --stop-address=0x0040becb $client
objdump -d -M intel --start-address=0x004163db --stop-address=0x004164ea $client
objdump -d -M intel --start-address=0x004e868c --stop-address=0x004e89bd $client
objdump -d -M intel --start-address=0x006c1970 --stop-address=0x006c1be0 $client
objdump -d -M intel --start-address=0x006c35be --stop-address=0x006c36b5 $client
objdump -d -M intel --start-address=0x006c395d --stop-address=0x006c39f8 $client
objdump -d -M intel --start-address=0x006dbc00 --stop-address=0x006dc6f2 $client
objdump -d -M intel --start-address=0x00634a0d --stop-address=0x00634b3d $client
objdump -s --start-address=0x0085f050 --stop-address=0x0085f060 $client
objdump -d -M intel --start-address=0x100c2bb0 --stop-address=0x100c2cce $shiina
objdump -s --start-address=0x101008a8 --stop-address=0x101008d8 $shiina
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x0066aaa6 --stop-address=0x0066ad35 $server
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x00a24960 --stop-address=0x00a24c35 $server
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x00a253e4 --stop-address=0x00a25b40 $server
```

## Addendum (2026-12-01 — U-1 resolution)

Static disassembly of `z_unpacked.exe` (`19,681,280` bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`, `file_offset = VA - 0x00400000`) and `SO2GameSvrD_unpacked.bin` (`25,399,296` bytes, SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`, `file_offset = VA - 0x00400000`) resolves `U-1` completely (Confidence: **observed** for all client/server instructions, vtables, jump tables, string bytes, and packet layouts; **derived** for Rust `ItemScreenController`/`GameSession` scope alignment):

1. **Neutral F4 matrix gesture (`WM_RBUTTONUP` `0x205` -> `0x513` -> `KUiItem::OnUseItem` `0x006c0360`) and B1 anchor refinement:**
   - `KUiItem` constructor (`0x006c2780`, `file 0x2c2780`) constructs `ItemBox` at `KUiItem+0x435c` via `KWndObjectMatrix::KWndObjectMatrix` (`0x00691f40`, `file 0x291f40`, vtable `0x0088ff6c`), whose `WndProc` (`vtable+0x10`) is **`0x00693ef0`** (`file 0x293ef0`, jump table `0x006942f4` for `0x200..=0x205`). The `0x00693690` handler cited in B1 is `KWndObjectBox::WndProc` (single-slot boxes); both share the same `0x205 -> 0x513` notification pattern.
   - In `KWndObjectMatrix::WndProc` (`0x0069406c..0x00694110`, `file 0x29406c..0x294110`), **`WM_RBUTTONUP` (`0x205`)** calls `GetItemAtPoint(x, y)` (`0x00692b60`):
     - **Occupied cell (`idx >= 0`, `0x0069409d..0x006940f0`):** copies the 24-byte `KUiDraggedObject` to stack and calls `parent->WndProc(0x513, &obj, this)` (`WND_N_RIGHT_CLICK_ITEM`).
     - **Empty cell (`idx < 0`, `0x006940f3..0x00694110`):** forwards `parent->WndProc(0x205, wParam, lParam)` to `KUiItem::WndProc` (`0x006c38b0..0x006c391c`, `file 0x2c38b0..0x2c391c`), which only clears active special cursor modes (`0x40000000` / `0xbc3a00` / `this+0x4510`) and emits **no C2S packet**.
   - In `KUiItem::WndProc` (`0x006c3730`), the `0x513` branch (`0x006c3e27..0x006c419d`, `file 0x2c3e27..0x2c419d`) gates neutral bag use in order:
     - Special UI cursor modes (`g_UiBase::GetStatus()` `0x0062bc20` testing `0x200 | 0x800000 | 0x2000000 | 0x1000000 | 0x4000000`, `0x006c3e27..0x006c3e8f`) cancel/dispatch those modes at `0x006c4005`.
     - `Shift` held (`GetAsyncKeyState(0x10) & 0x8000`, `0x006c3e90..0x006c3ee6`) routes to link/split (`0x006c0980`) or shop-mode (`0x006c4153`).
     - Open companion panels (`0x00623930` / `0x00623990` / `0x006fd800`, `0x006c3ee7..0x006c3f88`) route to room `0x18` (`0x006c07d0`) or room `0x0c` (`0x006c0710`, `OperationRequest(0x0b)`).
     - **Neutral F4 bag (`0x006c3f89..0x006c3f97`):** calls `g_UiBase::IsOperationEnable(2)` (`0x0062beb0` -> jump table `0x0062bf50[2]` = `0x0062bee9`: returns `1` iff `GetStatus() == 0`, i.e., `UIS_S_IDLE`). When enabled, jumps to `0x006c4153`: `push 1; push edi; call 0x006c0360` (`KUiItem::OnUseItem(pObj, bRightClick=1)`).
   - Inside `KUiItem::OnUseItem` (`0x006c0360..0x006c05c1`, `file 0x2c0360..0x2c05c1`), with `bRightClick == 1` (`0x006c0439`):
     - Packs `KUiObjAtRegion` (`uGenre`, `uId`, `DataX`, `DataY + page_offset`, `DataW`, `DataH`, `eContainer = 5` = `UOC_ITEM_TAKE_WITH`).
     - Tests `g_UiBase::GetStatus() & 0x6` (`0x006c043e..0x006c0445`):
       - **Nonzero (shop Sell/Repair mode, `0x006c0511..0x006c05a8`):** checks `GetGameData(0x4d)` + Shift, else invokes `CoreShell::OperationRequest(0x25, &obj, 0)` (`0x00418a6a -> 0x00508540` = **`C2S 0x26/0x04` `C2sSellItem`** `[0x26, 0x04, item_id:u32 LE]`).
       - **Zero (neutral bag, `0x006c044b..0x006c050e`):** confirms `IsOperationEnable(2) != 0`, queries `CoreShell::GetGameData(0x7d, &obj, 5)` (`0x0040eb70` -> `0x00413397` -> `0x00504710`: returns `1` only for bind-on-equip items with `(KItem+0xc14 & 0x8) == 0 && (KItem+0xc14 & 0x4) != 0`, opening the TCVN3 prompt `"Vật phẩm này được trang bị xong sẽ bị khóa, Xác định có muốn trang bị không??"` at `0x009a6ba8`, whose confirm callback `0x006c3a7c` re-enters `0x006c0360`). For ordinary consumables (`GetGameData(0x7d) == 0`), calls **`CoreShell::OperationRequest(0x16, &obj, 5)`** at `0x006c04f6..0x006c050a`.

2. **CoreShell `OperationRequest(0x16)` -> `KItemList::UseItem` -> exact C2S wire bytes (`C2S 0x26/0x02`):**
   - `ICoreShell` vtable is at `0x00860d84` (`vtable+0x08 = 0x0040eb70` `GetGameData`, `vtable+0x0c = 0x00417780` `OperationRequest`, jump table `0x0041ca88` indexed by `uOper - 1`).
   - `OperationRequest(0x16)` (`0x0041865c..0x004187ab`, `file 0x01865c..0x0187ab`): rejects when local NPC state `[npc+0xfc]` is `5` or `6` (`0x00422660`); maps `eContainer == 5` via jump table `0x0041cde0` / byte table `0x0041cdf4[5 - 3] = 1` -> `0x0041871c` -> **`room = 2` (`ROOM_BAG`)**; requires `obj.uGenre == 5 && obj.uId > 0 && room != -1`; calls **`KItemList::UseItem(room=2, x, y)`** at **`0x004ff550`** (`file 0x0ff550`).
   - `KItemList::UseItem` (`0x004ff550..0x004ffad5`, `file 0x0ff550..0x0ffad5`) pre-send guards:
     - Returns `0` (no packet) if `[this+0x48] != 0` (`0x004ff5f6 -> 0x004221b0`, pending item request guard).
     - Looks up `list_idx` at `(room, x, y)` (`0x004ff61e -> 0x00517170`); returns `0` if empty or confirmed room not in `{1, 2}` (`0x004ff656..0x004ff674`).
     - Returns `0` if item flag `0x10` is set (`0x004ff6ad -> 0x00422750(0x10)` on `KItem+0xc14`, populated from `S2C 0x31` byte `+0x11` bit `0x80` at `0x004e68c7..0x004e68d6`).
     - **Item-class admission (`0x004ff70d..0x004ff98a`):**
       - Medicine (`KItem::IsMedicine` at `0x004b9900..0x004b9939`: `genre == 1 && detail <= 7`): checks cooldown/peace-battle/state `0xaf`; `detail == 5` (`0x004ff87a..0x004ff8a3`) issues local NPC command `0x14` instead of `0x26/0x02`; all other `genre == 1, detail <= 7` reach `0x004ff98b`.
       - Non-medicine (`0x004ff92b..0x004ff98a`): reaches `0x004ff98b` only if `CanEquip(item) != 0` (`0x004fe960`), OR `[item+0xba4] != 0` (has script), OR `genre == 2` (`0x004ff953..0x004ff95b`). All other items (e.g. unequippable `genre == 0` without script, or `genre >= 3`) return `0` at `0x004ff984` with **no packet**.
     - **Important:** `KItemList::UseItem` does **not** set `[this+0x48]` (`pending_move`), so a silent server rejection never wedges subsequent moves or uses.
   - **Wire serializer (`0x004ff9cc -> 0x0050a870..0x0050a8cf`, `file 0x10a870..0x10a8cf`):** Fixed **6-byte `C2S 0x26` (`C2sOpcode::Notify`), subtype `0x02`**:
     - `+0x00`: `0x26` (`u8` opcode)
     - `+0x01`: `0x02` (`u8` sub_opcode)
     - `+0x02`: `room` (`u8`, `0x02` for F4 `ROOM_BAG`)
     - `+0x03`: `x` (`u8`, `0..5`)
     - `+0x04`: `y` (`u8`, `0..12`)
     - `+0x05`: `0x7f` (`u8` constant trailing sentinel written at `0x0050a893`)

3. **Server handler (`SO2GameSvrD_unpacked.bin` `0x00664ddb`, `0x00764e3e`) and exact S2C responses / silence:**
   - `C2S 0x26` jump table entry `0x013ab0c0 + 4*2` dispatches to **`0x00664ddb..0x00664e1d`** (`file 0x264ddb..0x264e1d`), which reads `room = [pkt+2]`, `x = [pkt+3]`, `y = [pkt+4]` (ignoring byte `+5`) and calls **`KItemList::UseItem(player+0x3a8, room, x, y)`** at **`0x00764e3e..0x00765d55`** (`file 0x364e3e..0x365d55`).
   - Entry guards (`0x00764e97..0x007651a4`): NPC state `0xa8`/`0xc2`, `0 <= room <= 0x18`, cell lookup `0x0074401a` (empty -> return `0`), room in `{1, 2}`, item flag `0x10` (`0x004b9f1c`), item-lock check (`0x004e90ee`). Every guard failure returns `0` with **complete silence (0 S2C frames; no `S2C 0x32/0x16`)**.
   - **Usable medicine (`genre == 1`, `0x007651f8..0x00765841`):** after cooldown/battle-peace/state `0xaf` checks and effect application:
     - **Stack count `> 1` (`0x00765730..0x007657d2`):** decrements `[item+0x96]` by 1, updates weight, and calls `0x0064e132` (`file 0x24e132..0x24e199`), emitting **7-byte `S2C 0x3b`** (`[0x3b, item_id:u32 LE, new_count:u16 LE]` = existing `ServerPacket::ItemCountSync`).
     - **Stack count `<= 1` (`0x007657d7..0x00765841`):** calls `KItemList::Remove` (`0x00763654`, tail `0x00763c8f..0x00763d81`, `file 0x363c8f..0x363d81`), emitting **6-byte `S2C 0x32/0x01`** (`[0x32, 0x01, item_id:u32 LE]` = existing `ServerPacket::ItemRemove`).
   - **Non-medicine (`genre != 1`, `0x00765842..0x00765d46`):**
     - `genre == 2` or `[item+0x574] != 0` invokes Lua `OnUse` (`0x00d6d774` / `0x004b170c`). If the item has no usable script or script declines consumption, no inventory mutation frame is emitted (**silence**).
     - Otherwise calls `KItemList::CanEquip` (`0x00763f18` at `0x00765bd5`); if `CanEquip == 0` (unusable item), jumps to `0x00765d3f` and returns with **complete silence (0 S2C frames)**, leaving item ID, placement, and count unchanged.

4. **Rust `ItemScreenController` / `GameSession` mapping (derived):**
   - `jx2-ui` `ItemScreenController` tracks an in-progress left-button drag via `active_press: Option<PendingPress>`. On `InputEvent::MouseUp { button: MouseButton::Right, .. }`, if `active_press.is_some()` (active drag), modal/non-topmost blocks F4, `modifiers.shift` is held, or F4 is in a non-neutral mode (e.g., merchant shop Sell/Repair mode or active bag sort), the controller must **not** call `request_use_bag_item` (emitting 0 bytes while preserving `active_press` and `DawnUiShell`'s `consumed = true` for points hitting F4).
   - Because TASK-15-22-06 excludes equip/move gestures (`Do NOT touch: QuickBar activation, equip and move gestures, and bulk use`), `GameSession::request_use_bag_item` admits bag consumables (`genre == 1 && detail <= 7 && detail != 5`) and scriptable/misc `genre == 2` items (rejecting `genre == 0` equipment, `genre >= 3`, and `series & 0x80 != 0` disabled items client-side with 0 bytes), re-reads confirmed `(ROOM_BAG, x, y)` by `item_id`, queues `C2sUseItem` (`[0x26, 0x02, 2, x, y, 0x7f]`), does not set `pending_move`, and relies on existing `ServerPacket::ItemCountSync` (`0x3b`) and `ServerPacket::ItemRemove` (`0x32/0x01`) handlers for authoritative count decrement / removal.

Reproduce:

```powershell
$client = 'C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe'
$server = 'D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin'
Get-FileHash -LiteralPath $client,$server
objdump -d -M intel --start-address=0x00691f40 --stop-address=0x00691fb5 $client
objdump -d -M intel --start-address=0x00693ef0 --stop-address=0x00694112 $client
objdump -s --start-address=0x006942f4 --stop-address=0x0069430c $client
objdump -d -M intel --start-address=0x006c38b0 --stop-address=0x006c391d $client
objdump -d -M intel --start-address=0x006c3e27 --stop-address=0x006c419f $client
objdump -d -M intel --start-address=0x006c0360 --stop-address=0x006c05c2 $client
objdump -d -M intel --start-address=0x0062beb0 --stop-address=0x0062bf08 $client
objdump -d -M intel --start-address=0x0041865c --stop-address=0x004187b0 $client
objdump -s --start-address=0x0041cde0 --stop-address=0x0041ce00 $client
objdump -d -M intel --start-address=0x004ff550 --stop-address=0x004ffad8 $client
objdump -d -M intel --start-address=0x004b9900 --stop-address=0x004b993a $client
objdump -d -M intel --start-address=0x0050a870 --stop-address=0x0050a8cf $client
objdump -d -M intel --start-address=0x00504710 --stop-address=0x005047d8 $client
objdump -d -M intel --start-address=0x004e68c4 --stop-address=0x004e68db $client
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x00664ddb --stop-address=0x00664e22 $server
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x00764e3e --stop-address=0x00765d55 $server
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x0064e132 --stop-address=0x0064e19a $server
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x00763c85 --stop-address=0x00763d86 $server
```


## Addendum (2026-12-03 — U-4 ownership re-homed to FEAT-16)

`TASK-15-22-07` was re-homed to `FEAT-16` as [`TASK-16-05`](../tasks/FEAT-16/Task-16-05.md). `U-4` is now owned by `TASK-16-05` and FEAT-16 dialogue (`TASK-16-01`).

## Addendum (2026-12-04) — FEAT-16 live server & binary resolution of `U-4` (`learnskill`)

Verified against `D:\Games\Volam\Dev2021\GameServer2021\script\global\技能树操作.lua:70-134`, `SO2GameSvrD_unpacked.bin` (`0x00664ddb..0x00664e22`, `0x00664141 -> 0x0073de40`), and `z_unpacked.exe` (`0x004bf259`):

1. **Request (`C2S 0x26` sub `0x07` — Observed):** Clicking a learnable/upgradeable F5 skill node emits 6-byte `C2sNotify { sub_opcode: 0x07, param: skill_id as u32 }` (`0x0050a870`), invoking `learnskill(id)` in `script\global\技能树操作.lua:70`.
2. **Server validation & confirmation prompt (`S2C 0x28` `action_type = 1` — Observed):** If prerequisites fail, `learnskill(id)` emits `Talk(1, "", reason)` (`S2C 0x28` `msg_type = 0` -> `KUiInformation2`). When eligible, lines `100–116` compute EXP/silver cost, cache the pending skill in player temp state, and call `Say(prompt, 2, "§ång ý/yeslearn", "Bá qua/no")`, emitting `S2C 0x28` with `msg_type = 1`, `color = dialog_param`, `flag2 = 2`, and `"<prompt>|§ång ý|Bá qua\0"` -> `KUiMsgSel` (`[KUiMsgSel+0x1058] = 0`).
3. **Accept / Decline reply (`C2S 0x55` sub `0x01` — Observed):** Selecting row `0` ("Đồng ý") or `1` ("Bỏ qua") in `KUiMsgSel` emits 10-byte **`C2sNotifyBig { sub_opcode: 0x01, param1: select_index, param2: dialog_param }`** (`0x004bf259`, **not** `C2S 0x65`). Row `0` runs `yeslearn()` (`ModifyExp` / `Pay` / `LearnSkill` or `LevelUpSkill` -> authoritative `S2C 0x32/0x03` learned-skill sync); row `1` runs `no()` with zero local mutation. Full byte trace in [`npc-dialogue-and-input-contract.md`](npc-dialogue-and-input-contract.md) §4.


## Addendum (2026-12-04 — RE Review Corrections)

1. **Server `C2S 0x26` sub `0x07` VA (`observed`):** `SO2GameSvrD` `C2S_Notify` jump table `0x013ab0c0` (dispatched at `0x00664a03`) maps `sub_opcode = 0x07` to **`0x006650ca`** (not `0x00664ddb`).
2. **`script\global\技能树操作.lua` (`¼¼ÄÜÊ÷²Ù×÷.lua`) line ranges & flow (`observed`):** `learnskill(id)` spans lines **`70–100`** (returns silently if `skillLevel == nil` or `>= max`, computes `needExp` L80 and `needRep` L83–86, calls `Say(...)` at L96/L98). `yeslearn()` spans lines **`103–134`** (calls `canlearnskill(id)` L109, deducts EXP/silver and calls `LearnSkill`/`LevelUpSkill` L119–127, and calls `showlimit(n)` L132 on failure).
