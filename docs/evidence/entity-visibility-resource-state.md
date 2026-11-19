# Evidence: Entity visibility and player resource-state transitions

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`.
- **Date:** 2026-11-19, consolidated from the cited 2026-11-12 and 2026-11-13 analyses.
- **Confidence:** Observed instruction paths, packet bits and stores from the cited analyses. The visibility role is derived from sampled callers. Gameplay semantics and the open inputs below remain unresolved.
- **Reproduce:** `objdump -d -M intel --start-address=<start> --stop-address=<end> C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` with the ranges below and the linked source commands. Confirm the file identity with `Get-FileHash -Algorithm SHA256`.
- **Used by:** [TASK-11-06-06](../tasks/FEAT-11/Task-11-06-06.md).

The artifact is the JX2-VIP-2022 private-server repack. The observations are specific to that artifact.

## Login visibility flag

1. The `0x23` login state-word apply path handles mask `0x1000` at `0x0050ac49..0x0050ac8b`. It writes a `1` or `0` to `KNpc+0x3a18` and calls `0x004fc9d0` on the resource instance at `KNpc+0xe64` with the corresponding bit value. The Rust `apply_player_state_flags` stores the bit as `WorldEntity::hidden_by_state_flag`. The earlier mapping does not establish the visual polarity or which paint outputs use it. [Login state-word evidence](../tasks/FEAT-11/Task-11-05-13.md#1-context--reverse-engineering-findings).

## U-8 player resource-state transition

2. `0x25` `flags1` bit 3 is extracted at `0x004e4858..0x004e486c`. The player-only path at `0x004e4f3a..0x004e4ff0` compares the incoming bit with mask `4` in `KPlayer+0x668c`, calls `0x0054f780` or `0x00550000` for resource mode `0x03a60102` on a change, and updates the player flag. [Position-minimal sync evidence](../tasks/FEAT-11/Task-11-05-15.md#0-review-traceability--validity).
3. `0x6d` bit 28 is extracted at `0x004e4328..0x004e4334`. The block at `0x004e4626..0x004e46dc` applies the same guarded state transition for both local and remote eligible players. The Rust packet diagnostics report these signals without applying the resource transition. [Minimal sync evidence](../tasks/FEAT-11/Task-11-05-18.md#1-traceability-and-evidence).
4. **Open, TASK-11-06-06.** Follow the mask-4 reader at `0x004117e8..0x00411807` to its enclosing dispatch case and the mode resource. The prior analysis identified the reader and the mode constant. It left the resource effect and the gameplay name unresolved. [Mask-4 reader provenance](../tasks/FEAT-11/Task-11-05-15.md#fix-review--2026-11-12-commit-a4549b9).

## U-9 concealment and mode fallback

5. The `0x25` path extracts `(flags2 >> 1) & 0xf` at `0x004e48ea..0x004e48f6` and stores it as a WORD at `KNpc+0xf8` at `0x004e4918`. The reset at `0x0049bf56` clears it. `WorldEntity::mode_val` is the Rust mirror. [Mode writer evidence](../tasks/FEAT-11/Task-11-05-17.md#0-review-traceability--validity).
6. The sampled callers of `0x004ae130` at `0x004efcec`, `0x0050fc92`, `0x00510a78`, `0x00510cf7`, `0x005dd0c0`, and `0x00596cbf` via `0x004ae280` test `0x004ae060` and reject a candidate when the access predicate returns false. The `0x004ae060..0x004ae130` window includes validated master ownership, a doing-state check through `0x00497560` (5 or 6), and attribute masks involving `attr_c1` bits `0x2` and `0xc000` and `attr_c2` bit `0x1`. The terms `IsConcealed` and `CanSeeHidden` are inferred labels.
7. `0x004ae130` has earlier success returns before the final nonzero mode-equality fallback at `0x004ae240..0x004ae261`. `0x004ae2b0` gates that fallback with `(c1 & 2) == 0`, `(c2 & 1) == 0`, and `(c1 & 0xc000) == 0x4000`. The prior review found no `+0xf8` read in `KNpcSet::GetRelation` at `0x00493450..0x00494100`. [Caller trace and static-analysis limits](../tasks/FEAT-11/Task-11-06-05.md#63-ac-5-implementation-review---2026-11-13).
8. **Open, TASK-11-06-06.** Establish which paint paths, local viewer and team inputs can reproduce the sampled filter using the existing Rust state. Direct-call scans cover the sampled sites and leave indirect paths open.

## Opaque hints

9. The legacy task plan identifies `min_flags`, `doing_hint`, and `aux_33dc` as raw state whose visual consumers still need verification. Trace the readers before attributing any change to eligibility, tint, or resource selection. [Parent unknown ownership](../tasks/FEAT-11/Task-11-06.md#4-inherited-unknown-and-todo-ownership).
