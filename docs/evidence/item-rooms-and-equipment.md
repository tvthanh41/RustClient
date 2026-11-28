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
