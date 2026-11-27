# Evidence — Combat status sync and death lifecycle

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Date:** 2026-11-27
- **Confidence:** observed packet framing, handler fields, timer storage, reader and death writes. Derived persistence semantics. Presentation mappings beyond the anchors below remain open.
- **Reproduce:** Set `$client = 'C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe'`. Run `Get-FileHash $client`; use `objdump -d -M intel --start-address=0x4ec070 --stop-address=0x4ec240 $client`, with table bytes from `objdump -s --start-address=0x8f76c0 --stop-address=0x8f76c4 $client` and `objdump -s --start-address=0x8f7790 --stop-address=0x8f7798 $client`.
- **Used by:** [TASK-13-14](../tasks/FEAT-13/Task-13-14.md), [TASK-13-15](../tasks/FEAT-13/Task-13-15.md)

The binary is the repository's canonical unpacked JX2-VIP-2022 repack. Existing player sleep-effect evidence has its own producer and resource ownership. [Entity visibility and player resource-state transitions](entity-visibility-resource-state.md)

## Local status producers and reader

| Opcode | Size | Dispatch and handler | Observable behavior |
| --- | --- | --- | --- |
| `0x4d` | 7 | `0x004e1a5d` -> `0x004ec070` | Applies the common status update. |
| `0x81` | 11 | `0x004e1ca6` -> `0x004ec0f0` | Applies the common update, then sends UI notification `0x87` with `0xffff0000 \| id` and the DWORD composed from the two words at `+7/+9`. |
| `0x82` | 41 | `0x004e1cb3` -> `0x004ec1a0` | Applies the common update, then sends UI notification `0x87` with `(u16_at_7 << 16) \| id` and a pointer to the 32-byte tail at `+9`. |

Common payload starts with a little-endian `u16` at `+1`. Bits 0 through 14 carry the ID and bit 15 carries the active flag. The signed little-endian `i32` at `+3` is a duration in world ticks. A nonnegative duration is added to the current world loop tick. Any negative duration writes `-1` as the indefinite deadline. `0x004ae5a0` accepts IDs `0..=163`, sets or clears the active bit, stores the deadline for active entries, and zeroes the deadline when clearing. It writes one local-player status table at `0x00a64730`. These packets carry no entity network ID.

`0x00421e80` is the active-status listing used by the UI-related query at `0x0040f22f` and the death function at `0x004a2d7d`. It scans ascending IDs, stops after 20 active entries, and returns `max(0, (deadline - now) / 18)` whole seconds for a positive absolute deadline or `-1` for nonpositive deadlines. The listing continues to return a set bit when its reported remaining time reaches zero. The sampled read path preserves the bit until a separate writer clears it.

## Death status preservation

The death command's local-only block checks return value `1` from `0x00409ee0` at `0x004a2d51`. It snapshots the current active list and its whole seconds, then calls `0x0040a510` to clear every active bit and deadline. It reinserts only IDs `0x96..=0xa3` whose listed remaining seconds are strictly positive, giving them the recomputed deadline `now + seconds * 18` at `0x004a2e4e..0x004a2e6d`. Zero-second and indefinite entries are dropped in this block. IDs outside the first 20 active entries are also dropped because they were never in the snapshot.

This corrects the interpretation attached to `DEATH_PURGE_BUFF_ID_RANGES` in `crates/jx2-world/src/sync.rs`. For example, at tick 100 a status `0x96` with 37 ticks left survives with new deadline 136. Active `0x95`, indefinite `0x97`, and `0xa3` with 17 ticks left are cleared. The existing `0x26` command 8 and `0x2a` death routes meet in `apply_cmd8_death_cast`. Keep the status recreation local to the validated local-player death path.

Reproduce with `objdump -d -M intel` over `0x00421e80..0x00421f76`, `0x0040a510..0x0040a540`, `0x004a2d47..0x004a2e77`, and `0x004ae5a0..0x004ae660`.

## Presentation evidence

- `0x0046dfeb` loads `\settings\skill\skill_state_titles.txt` (VA `0x008667f4`). `0x0046e0d8..0x0046e172` reads `SkillID`, `SkillLevel`, and `Title`, and indexes the title by `(SkillLevel << 16) + SkillID`. This is a candidate skill-status title source. The link from a displayed status ID to a title lookup is open.
- The separate loader at `0x00491610` opens `\settings\skill\special_state_config.txt` (VA `0x00872cf8`) and reads `AttributeCount`, `EventType`, `TargetType`, `TimeEnhance`, and indexed attribute columns through `0x00491c7b`. A loose Eopi copy at `D:\Games\Volam\ClientJX2Eopi\settings\skill\special_state_config.txt` is 7,948 bytes, SHA-256 `abd00ab11ab966debe5115c1baca2f8c604f66ddf65e3478fff0b60601f6da62`. Its header and rows describe conditional triggered attributes, such as `life_damage_2_magic`. The loader establishes the resource path and parsing contract for this mechanism.

## Coverage

- **U-13-14.1, TASK-13-14.** The sampled listing observes expiration as a displayed value. Trace the timer and clear writers before introducing automatic state removal at the deadline. Keep status identity and the loop clock shared with the world owner.
- **U-13-15.1, TASK-13-15.** Follow event `0x87` from `0x0040a900` through its UI callback and establish how icon/title data is selected and updated. Keep `0x81` and `0x82` tails lossless until the pairing is confirmed.
- **U-13-15.2, TASK-13-15.** Poison, frost, stun and burn presentation needs positive packet-to-entity-to-resource evidence. Trace the independent world resource callers and compare visual frames before adding tints or generic shader behavior.


## Addendum (2026-11-27) — Complete status-table xref census (closes U-13-14.1)

A full `.text` scan of `z_unpacked.exe` for immediate `0x00a64730` yields **exactly 11 references**: `0x0040f22b` (UI active-status query `0x00421e80`), `0x00489312` (`KPlayer::Release` calling `0x0040a510` clear), `0x004a2d79` / `0x004a2d86` / `0x004a2e69` (local death snapshot, clear, and `0x96..=0xa3` reinsert), and `0x004ec0c4` / `0x004ec0da` / `0x004ec144` / `0x004ec15a` / `0x004ec1f4` / `0x004ec20a` (`0x4d` / `0x81` / `0x82` handlers). No tick-driven automatic expiry writer exists; active bits are cleared only by S2C bit 15 = 0, local player death, or player lifetime reset.