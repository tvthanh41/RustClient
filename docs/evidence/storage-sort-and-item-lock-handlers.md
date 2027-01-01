# Evidence: Storage Sort (`BtnSortOut`) & Item Lock (`BtnLock` / `BtnViewLockItem`) Handlers

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Date:** 2027-01-01
- **Confidence:** observed for VAs and command-switch structure (objdump); partial for `BtnSortOut` and `BtnLock` downstream behavior (not yet decoded); Rust anchors observed by source read.
- **Reproduce:** `objdump -d -M intel --start-address=0x6fecb0 --stop-address=0x6fef00 <z_unpacked.exe>`; `objdump -d -M intel --start-address=0x6c19b1 --stop-address=0x6c1ad0 <z_unpacked.exe>`; `objdump -d -M intel --start-address=0x41c81f --stop-address=0x41c840 <z_unpacked.exe>`.
- **Used by:** [R-19](../tasks/RESEARCH/R-19.md), [R-19B](../tasks/RESEARCH/R-19B.md)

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
