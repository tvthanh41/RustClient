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
