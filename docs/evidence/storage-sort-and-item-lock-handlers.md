# Evidence: Storage Sort (`BtnSortOut`) & Item Lock (`BtnLock` / `BtnViewLockItem`) Handlers

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Date:** 2027-01-01
- **Confidence:** observed for VAs and command-switch structure (objdump); partial for `BtnSortOut` and `BtnLock` downstream behavior (not yet decoded); Rust anchors observed by source read.
- **Reproduce:** `objdump -d -M intel --start-address=0x6fecb0 --stop-address=0x6fef00 <z_unpacked.exe>`; `objdump -d -M intel --start-address=0x6c19b1 --stop-address=0x6c1ad0 <z_unpacked.exe>`; `objdump -d -M intel --start-address=0x41c81f --stop-address=0x41c840 <z_unpacked.exe>`.
- **Used by:** [R-19](../tasks/RESEARCH/R-19.md), [R-19B](../tasks/RESEARCH/R-19B.md), [TASK-05-22](../tasks/FEAT-05/Task-05-22.md), [TASK-14-17](../tasks/FEAT-14/Task-14-17.md), [TASK-14-18](../tasks/FEAT-14/Task-14-18.md)

## 1. Item lock — `KUiItemLockOp` / `KUiLockItem`

| # | Item | VA / Location | Detail |
| :-- | :--- | :--- | :--- |
| 1 | `BtnLock` handler | `0x6C19B1` | `lea ecx,[esi+0x220]; cmp eax,ecx` — `BtnLock` control at `+0x220`. |
| 2 | Cursor-mode entry | `0x6C19BB..0x6C19CA` | `CoreShell` vtable `+0x2c` call with id `0x13`; enters cursor mode `0x01000000` (matches `bag-and-skill-screen-actions.md`). |
| 3 | F4 slot click in cursor mode | not decoded | Open. |
| 4 | `CoreShell(0x85)` (`BtnViewLockItem`) | not decoded | Open. |

Rust seams (observed):

- `crates/jx2-ui/src/item_screen/binding.rs:806-810` — disables `BtnLock` (0x0 rect) and `BtnViewLockItem` (`TODO(FEAT-14-15-02)`).
- `crates/jx2-ui/src/item_screen/binding.rs:624` — binds `SCRIPT_F4_LOCK`.
- `crates/jx2-screens/src/host/item_protection.rs:521` — defers cursor-click and C2S `0x54` ops `0x0d` / `0x0e`.
- C2S `0x54` ops `0x0d` / `0x0e` are `OP_ALT_UNLOCK_SESSION` / `OP_ALT_SET_PASSWORD` (`inventory.rs:1049-1050`), i.e. the alt-UI password flow, **not** per-item lock. Prior evidence: `bag-and-skill-screen-actions.md`.

Unresolved: why `BtnLock` has a `0x0` rect in `update_c.pak` (ui file hash `0xb0809fc5`). The PAK was not re-read in R-19; hypothesis: the rect is set at runtime by script / cursor mode, not by layout. Unverified.

## 2. Storage sort — `KUiStoreBox::BtnSortOut`

| # | Item | VA / Location | Detail |
| :-- | :--- | :--- | :--- |
| 1 | `KUiStoreBox::WndProc` | `0x6FECB0` | Message switch: `cmp eax,0x511`, `0x205`, `0x501`. |
| 2 | Command switch | `0x6FECF6` (`cmp edi,7`), jump table `0x6FF324` | Entries: cmd 0 `0x6FED06`, 1 `0x6FED38`, 2 `0x6FED6A`, 3 `0x6FEDB5`, 4 `0x6FEDFA`, 5 `0x6FEE3F`, 6 `0x6FEE54`, 7 `0x6FEE69`. |
| 3 | cmd 3 (`0x6FEDB5`) | if `[esi+0x3e54]` set → `CoreShell` vtable `+0x44` with args `(6, &esi+0x3dd4, 3)` | Client call id 6. |
| 4 | cmd 5 (`0x6FEE3F`) | sets `[esi+0x3e70]=1`, calls `0x6FDA80` | `CoreShell` vtable `+0x0c` with id `0x11`, one argument. |
| 5 | cmd 6 (`0x6FEE54`) | sets `[esi+0x3e70]=2`, calls `0x6FDAA0` | Same pattern, argument `1`. |
| 6 | cmd 7 (`0x6FEE69`) | if argument zero → `CoreShell` call id `0xC7` | Unverified meaning. |
| 7 | Sort call site | `0x41C82C`: `call 0x5047E0`, `ecx = this+0x200`, arg `[ebp+0x10]` = sort mode | Lives in the Storage handler at `0x41C81F`, **not** in `WndProc`. |
| 8 | `0x5047E0` body | not decoded | Page-vs-all scope branches at `0x5047FE` / `0x504804` (`cmp [ebp+8],2/3`) not decoded; whether it emits C2S `0x25` not yet confirmed. |

Rust seams (observed):

- `crates/jx2-screens/src/host/storage.rs:277-278` — `TODO(FEAT-14-15-01)`, `set_widget_enabled(screen, "BtnSortOut", false)`.
- `crates/jx2-app/src/storage.rs:416-424` — `plan_storage_sort` (doc cites `0x005047e0`, `unlocked_y_limit * 7` rows, `ROOM_STORAGE`). Prior grep: no production caller.

Note: the R-19 header named the handler `KUiStoreBox::OnSortOut`; the decoded entry is `KUiStoreBox::WndProc` at `0x6FECB0`.

## 3. Unknowns

- **U-2 (OPEN):** cursor-mode `0x01000000` F4 slot-click handler; `CoreShell(0x85)` behavior; `BtnLock` `0x0` rect reason. Owned by [R-19B](../tasks/RESEARCH/R-19B.md).
- **U-3 (OPEN):** `0x5047E0` body, page-vs-all scope, prompt rule, and whether it reuses C2S `0x25`. Owned by [R-19B](../tasks/RESEARCH/R-19B.md).

## Addendum (2027-01-01)

- None yet.

## Addendum (2027-01-02 — R-19B Resolution of `U-2` and `U-3`)

- **Comparison binary & PAKs:** `D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin` (`25,399,296` B, SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`); `D:/Games/Volam/Client-2021-Offline-Original/data/ui.pak` & `update_c.pak` (`0xB0809FC5`, `0x4B7593BB`).
- **Confidence:** **observed** for all VAs, wire frames, server handlers, and decompressed PAK INIs.
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x41B114 --stop-address=0x41B14F C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` (`OperationRequest 0x85`)
  - `objdump -d -M intel --start-address=0x6C3CB1 --stop-address=0x6C3D75 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` (`KUiItem` cursor modes)
  - `objdump -d -M intel --start-address=0x6C2C70 --stop-address=0x6C2CE6 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` (`KUiItem::OnLockItem`)
  - `objdump -d -M intel --start-address=0x41EC75 --stop-address=0x41EEDD C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` (`ICoreShell::vtable+0x50` cases `0x2a`/`0x2b`)
  - `objdump -d -M intel --start-address=0x50BD80 --stop-address=0x50BDE5 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` (`C2S 0x26` serializer)
  - `objdump -d -M intel --start-address=0x6FF29B --stop-address=0x6FF2C9 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` (`KUiStoreBox::BtnSortOut`)
  - `objdump -d -M intel --start-address=0x4FD79C --stop-address=0x4FD7BD C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` (`KItemList::Init` room 2/3 dimensions)
  - `objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x6665F0 --stop-address=0x666820 D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin` (`C2S 0x26/0x28..0x29`)

### 1. `U-2` RESOLVED — `BtnViewLockItem` (`0x85`), F4 Cursor Lock/Unlock (`C2S 0x26/0x28..0x2a`), & `BtnLock` `0x0` Rect

1. **`BtnViewLockItem` -> `CoreShell::OperationRequest(0x85)` is 100% client-local (zero C2S):**
   - `KUiLockItem::WndProc` (`0x6C1AD0..0x6C1AF0`) invokes `ICoreShell::OperationRequest` (`vtable+0x0c` = `0x417780`, jump table `0x41CA88[0x84]` = **`0x41B114`**) with `(0x85, 1, 0)`.
   - `0x41B114..0x41B14A` reads (`uParam == 0` -> `*(int*)nParam = ds:0x00A658F8`) or toggles (`uParam == 1` -> `ds:0x00A658F8 = !ds:0x00A658F8`) a client-local boolean global (`0x00A658F8`).
   - Consumers: `KWndObjectMatrix::PaintWindow` (`0x692339..0x692377`) and `KWndObjectBox::PaintWindow` (`0x693072..0x6930AA`) query `OperationRequest(0x85, 0, &show)` and draw a locked-item highlight overlay whenever `show != 0`.
2. **F4 cursor-mode per-item lock/unlock emits 6-byte `C2S 0x26` (`0x28` / `0x29` / `0x2a`), NOT `C2S 0x54` and NOT client-local:**
   - `KUiLockItem::WndProc` enters cursor mode `0x01000000` (standard lock) from `BtnLock` (`+0x220`, `0x6C19B1`) or popup `0x502` `di==0` (`0x6C1B64`), cursor mode `0x04000000` (high/owner-bound lock) from popup `0x502` `di==1` (`0x6C1B75`), and cursor mode `0x02000000` (per-item unlock) from `BtnUnlock` (`+0x494`, `0x6C1A68..0x6C1AB2`) when session is already unlocked (`GetGameData(0x13, 2, 0) != 0`).
   - In `KUiItem::WndProc` (`0x6C3CB1..0x6C3D2E`), clicking an F4 item under `0x01000000` (`IsOperationEnable(6)`) or `0x04000000` (`IsOperationEnable(8)`) calls `0x6C2C70(&obj)` -> `ICoreShell::vtable[+0x50]` (`0x41E560`, jump table `0x421668[0x2a]` = `0x41EC75`) with `(0x2a, item_id, confirm=0, mode=0|1)`.
   - Pre-check (`confirm == 0`, `0x41EC75..0x41EDB9`): rejects already-locked (`KItem+0xc14 & 0x40`, unless transitioning to `0x80`), validates eligible item classes (`genre == 0` equipment/book `detail in {0x6b, 0x70}` or other `genre == 0`, or `genre == 2 && detail == 6` appendix), and returns modal prompt code (`0x0a/0x0b/0x0c` for `mode=0`, `0x14/0x15/0x16` for `mode=1`) shown by `0x6C0FF0` (`ProcessRetInfo` `Info_12..14` / `Info_26..28` in `0xB0809FC5`).
   - Confirm (`KUiItem::WndProc` `0x6C39F8..0x6C3A77`): calls `vtable[+0x50](0x2a, item_id, confirm=1, mode)` (`0x41EDBB..0x41EDFB`) -> `0x50BD80(sub, item_id)` (`[0x26, sub, item_id:u32 LE]`, 6 bytes):
     - **`mode == 0` (cursor `0x01000000`):** **`C2S 0x26/0x28`** — server `SO2GameSvrD 0x006665F0` -> `KItemLock::LockItem` (`0x00A255DE`).
     - **`mode == 1` (cursor `0x04000000`):** **`C2S 0x26/0x29`** — server `SO2GameSvrD 0x006665F0` (requires level `> 69` `0x45` at `0x666753`, binds owner name via `0x74D0CA`, then calls `0x00A255DE`).
   - Unlock cursor mode `0x02000000` (`vtable[+0x50]` case `0x2b` at `0x41EE07..0x41EED9`): requires player flag `0x02000000` (session unlocked), verifies owner match and `(KItem+0xc14 & 0x40) != 0 && (KItem+0xc14 & 0x80) == 0`, and emits **`C2S 0x26/0x2a`** (`[0x26, 0x2a, item_id:u32 LE]`, 6 bytes; server `SO2GameSvrD 0x00666BEB`).
3. **`BtnLock` `0x0` rect in `0xB0809FC5` (`\ui\第三版\物品锁定选择.ini`) is intentional static INI data (hypothesis refuted):**
   - Decompressed `0xB0809FC5` from both `ui.pak` (4,289 B) and `update_c.pak` (4,346 B) contains `[BtnLock]` with `Left=12, Top=75, Width=0, Height=0` (whereas `[BtnUnlock]` `110,75 68×19`, `[BtnViewLockItem]` `12,52 68×19`, `[BtnConfirmUnlock]` `110,52 68×19`).
   - Exhaustive scan of all 10 references to `KUiLockItem+0x220` (`0x6C0A00..0x6C2750`) and `KWndLabeledBtn::Init` (`0x719320`) confirms no code or script ever resizes `BtnLock` (`0x6C0C25..0x6C0C4F` calls only `Enable(0/1)`). By contrast, F4's own `[BtnLock]` in `update_c.pak` `0x4B7593BB` has `Left=170, Top=34, Width=23, Height=26` and opens `KUiLockItem`.

### 2. `U-3` RESOLVED — `KUiStoreBox::BtnSortOut` Prompt, Scope, and `C2S 0x25` Emission

1. **Correction to `[ebp+8]` hypothesis:** In `KItemList::SortOut` (`0x5047E0..0x50499E`), `[ebp+8]` is the **room ID** (`2 = ROOM_BAG`, `3 = ROOM_STORAGE`, `0x18 = ROOM_PEARL`), NOT a page-vs-all mode selector.
2. **Exact trigger & confirmation modal (`KUiStoreBox::WndProc` `0x6FF29B..0x6FF2C7` & `0x6FEE69..0x6FEE8E`):**
   - Clicking `BtnSortOut` (`KUiStoreBox+0x16cc`) opens confirmation modal `0x6527F0` with TCVN3 message `0x9B16A8` (`"Bạn đồng ý dùng chế độ tự động sắp xếp không?"`), Accept `"Đồng ý"` (`0x94F1A8`), Cancel `"Hủy bỏ"` (`0x94F2A8`), callback ID `7`.
   - Accepting (`0x501`, `edi=7`, `ebx=0` at `0x6FEE69..0x6FEE8E`) calls `CoreShell->OperationRequest(0xC7, 0, 3)` (`0x41C81F..0x41C831`) -> `KItemList::SortOut(3)` (`0x5047E0`).
3. **Full unlocked-room scope & `C2S 0x25` wire emitter:**
   - `KItemList::Init` (`0x4FD7AB..0x4FD7B8`) initializes `m_Room[3]` (`this+0x8c`) to `5 × 70` (`10` pages × `7` rows; `KInventory::Init` `0x516E80` is never called again to resize it).
   - `SortOut(3)` checks box-lock gate `0x503140` (`BOX_STATE_ACTIVE_LOCK_GATE`; posts `0x91E0A8` if locked), scans all items in `m_Room[3]` via `KInventory::FindNextItem` (`0x517360`), orders ascending by `(genre, detail, particular, list_idx)`, and steps via `0x5049B0` emitting ordinary 7-byte **`C2S 0x25`** (`room=3 -> room=3`), matching `StorageSessionState::plan_storage_sort` (`crates/jx2-app/src/storage.rs:416-424`). Both `U-2` and `U-3` are **CLOSED**.
