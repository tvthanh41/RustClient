# Evidence: Item Rooms, Inventory Matrix, and Equipment Slots

- **Binary:** `C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`, 19,681,280 bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`.
- **Date:** 2026-11-28
- **Confidence:** Observed layout fields, binary coordinate reads, room and slot branches. Runtime page and storage assignments remain open.
- **Reproduce:** Use the PACK recipe in [item-template-catalog.md](item-template-catalog.md) on the entries below. Run `objdump -d -M intel --start-address=<start> --stop-address=<end> <binary>` for each VA range, or request REA pseudocode at the named entry VAs. For the data map use `objdump -s --start-address=0x008f8a48 --stop-address=0x008f8a90 <binary>`.
- **Used by:** [TASK-14-03](../tasks/FEAT-14/Task-14-03.md), [TASK-14-04](../tasks/FEAT-14/Task-14-04.md), [TASK-14-07](../tasks/FEAT-14/Task-14-07.md)

`ui.pak` is 7,174,838 bytes, SHA-256 `be00f3ec6cd1674b59cb5860e2f3169358ef3ae92d48e407a7fa7438d9f7444e`. For the selected `update_c.pak` identity, see [item-template-catalog.md](item-template-catalog.md).

| ID | Anchor | Observation |
| --- | --- | --- |
| P1 | F4 hash `0x2b542c79`, `ui.pak` entry `0x6d60a6` and payload `0x4a5e5`, update entry `0x565139f4` and payload `0x1ca347b7` | Both yield 5,640 identical bytes, SHA-256 `7c1d4753677e02a2851499d78dab3f71fca0d18d3f7a2290c652f64d6f10a10c`. `[mtxItemList]` has `HUnits=10`, `VUnits=6`. Seven page controls, an extension control, and a room-count label are declared separately. Code references the matrix section at `0x00739d33` and `0x0079b2b9`. |
| P2 | `0x00517580`, `0x00517000` | The free-cell scan visits `y` outside `x`, both ascending from zero, and returns the first zero-valued cell. Placement validates both bounds and a positive internal item index, then writes an empty cell at `y * width + x`. An occupied destination fails this primitive. Inspect the higher-level branches for swaps or merges. |
| P3 | `0x004e656a..0x004e65da`, `0x004fe3f3..0x004fe440` | In the item sync path, `0xff` is translated to `-1` separately for each coordinate. The placement routine enters its free-cell lookup when either is unset. Preserve the sentinel in the wire/domain adapter. |
| P4 | `0x004fe4bd..0x004fe4e9`, `0x00503af0` | Room `1` routes through `KItemList::OnEquip`. That path finds an explicit or category-derived slot, checks the target cell, and persists the equipped coordinates as `room=1, x=0, y=slot`. REA `ev_5315c78d542118b1673a5f70b135c4a3c4c768afedf0c388ff822a08148076ef`. |
| P5 | F3 hash `0x3c652479`, update entry `0x56517a04`, payload `0x54cdb4f4`, `0x007364bd..0x00736506` | The selected layout yields 18,163 bytes, SHA-256 `a8bd08dc78712a1ff712df4e639c8fc87d1708c6e4982574241c3f833053de39`. It contains 25 numbered `Obj_N` sections (`0–12`, `17–28`). The loader generates names for indices `0–35`. Section presence alone does not establish the server slot vocabulary. |
| P6 | `0x004fe2c0`, `0x004fe960`, `0x00503af0` | The default slot resolver maps first category `0`, second category `0–14` to slot `2`, then searches a 36-entry signed-short table for other second-category values. It maps category `2` with second category `11`, `15`, `16`, or `20` to slot `12`. `OnEquip` distinguishes placement from whether requirements are met, updating an item flag from the validation result. |

## Unknowns

| ID | Owner | Verification condition |
| --- | --- | --- |
| U-1 | TASK-14-03 | Trace bag page selection into the item-room accessor and verify room IDs, page unlock source, and storage dimensions with one populated profile. Treat geometry as 60 display cells per matrix while this is pending. Verify merge and split behavior at the caller above the observed placement primitive. |
| U-2 | TASK-14-04 | Match displayed slots to server room/slot coordinates for each supported category. Verify occupation, eligibility, unequip and special slots with observed frames. |
| U-3 | TASK-14-07 | Confirm which page and item interactions are active through ordinary keyboard and pointer input for the selected profile. Compare behavior with a distinct Rust presentation. |

## Addendum (2026-11-28) — P1 Correction, Complete 36-Slot Table, U-1, and U-2

- **P1 correction & U-1 resolved (`KItemList::Init` client `0x004fd770`, server `0x00761940`; `uoc` map `0x008f9630`):**
  - `mtxItemList` (`10×6`, `btnPage1..btnPage7`, `btnExtendBag`, `txtRoomCount` at `0x00739c3e`/`0x0079ade0`, `c沧海遗珠背包.ini`) is **Room `24` (`0x18`)** (Canghai Pearl Bag, `10 × 30 = 300` cells, unlocked cell count = `player->GetTaskValue(0x0e08)` = task `3592`), **not** the main F4 bag.
  - Core room dimensions (identical on client and server): Room `0` (`1 × 1`, Hand/Cursor); Room `1` (`1 × 36`, Equipment); Room `2` (`5 × 12 = 60`, **Main F4 Bag** `主界面-物品栏.ini`); Room `3` (`5 × 70 = 350`, **Repository/Storage** `储物箱.ini`, 10 tabs × `5 × 7`, unlocked tabs = `KItemList+0x0` `m_nRepositoryCount`, default `2`); Room `24` (`10 × 30 = 300`, Pearl Bag); Room `33` (`0x21`, `1 × 1`, Swap Scratch).
  - Page buttons slice a single room by row offset (`y_room = page * VUnits + y_ui` at `0x007960c1` for Pearl Bag, `y_room = page * 6 + y_ui` at `0x006c07d9` for compact F4 Bag); pages never switch room IDs.
  - Merge/split above `0x00517000`: `ExchangeItem` (`0x005001f0`) performs atomic two-cell moves/swaps with rollback; `SplitItem` (`0x00502e70`) validates empty room `0` hand, `split_count > 0`, `genre != 0`, and item in room `2` or `3`, then sends `C2S 0x40`; stack merges are server-authoritative (`C2S 0x25` with one side in room `0`).
- **P6 & U-2 resolved (`0x008f8a48..0x008f8a90`, `0x004fe2c0`, server `0x00762704`, F3 `0x007363ee..0x00736506` & `0x00735090`):**
  - Complete 36-entry `i16` `g_EquipDetailType` table (`0x008f8a48..0x008f8a90`, slots `y = 0..35`):
    `[103, 100, -1, 101, 102, 102, 108, 109, 110, 112, 105, 107, -1, -1, -1, -1, -1, 152, 153, 154, 155, 119, 120, 121, 116, 113, 114, 115, 117, 122, 122, 122, 122, 122, 122, 122]`.
  - `GetEquipPlace` (`0x004fe2c0`): `(0, 0..=14) -> 2`; `(0, d)` returns first index `i` where `table[i] == d`; `(2, 11|15|16|20) -> 12`. Dual slots: `(0, 102)` defaults to `4` and also fits `5`; `(0, 122)` defaults to `29` and also fits `29..=35`; `(2, 6)` is accepted when explicitly placed in a valid slot matching route.
  - F3 `Obj_N` registration (`0x00736426..0x00736506`, `0x00735090`) is exact **1:1 identity** (`Obj_N <-> room=1, x=0, y=N` for `N = 0..35`).
  - `CanEquip` (`0x004fe960`) validates: pearl PK mode/uniqueness, task `0x6b3 == 2` horse rule, slot lock mask `0x00875a40`, durability (`!= 0` except `0x77..=0x79` and `0x71..=0x75`), faction reputation (`task 0x150`), genre `2` route checks, identified flag `0x1`, non-novice/route, costume conflicts (`slots 6/7/8`), `level + reborn*100`, sex, body type, weapon mask, miji skill level `>= 10`, and multi-slot mask.
  - `OnEquip` (`0x00503af0`) fails if target `m_Room[1].GetItem(0, slot)` is occupied (`bForce` overrides eligibility and stores active flag `BYTE [item+0xbb1]`); `OnUnEquip` (`0x00503f10`) removes from `m_Room[1]` and clears `m_dwEquipBit`.
- **Reproduce:** `objdump -s --start-address=0x008f8a48 --stop-address=0x008f8a90 z_unpacked.exe`, `0x004fd770..0x004fda5a`, `0x004fe960..0x004ff461`, `0x005001f0..0x00504231`, `0x007363ee..0x00736508`.
