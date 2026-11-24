# Evidence: Entity visibility and player resource-state transitions

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`.
- **Date:** 2026-11-19, consolidated from the cited 2026-11-12 and 2026-11-13 analyses.
- **Confidence:** Observed instruction paths, packet bits and stores from the cited analyses. The visibility role is derived from sampled callers. Gameplay semantics and the open inputs below remain unresolved.
- **Reproduce:** `objdump -d -M intel --start-address=<start> --stop-address=<end> C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` with the ranges below and the linked source commands. Confirm the file identity with `Get-FileHash -Algorithm SHA256`.
- **Used by:** [TASK-11-06-06](../tasks/FEAT-11/Task-11-06-06.md), [TASK-11-06-61](../tasks/FEAT-11/Task-11-06-61.md).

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

## Addendum (2026-11-19) — Model-part selection, sleep effect, and team lookup

Rechecked the binary identity against the header using Get-Item and Get-FileHash. REA inspect_with_objdump(section_headers) confirmed the file-backed PE sections. Subtract 0x00400000 from the VAs below to obtain file offsets. Disassemble the cited ranges with the command in the header. The instructions and archive rows are observed. The output roles are derived from the sampled callers and resource consumers in this build.

### Login mask 0x1000

10. The writer at 0x0050ac49..0x0050ac90 sends both bit values to 0x004fc9d0. The wrapper invokes the part-resource routine at 0x005f1cc0 only when its template check at 0x004fca00..0x004fcabf returns zero. The nonzero branch iterates three part slots and can select an alternate part index at +0x48, with base-part handling where the alternate is unavailable. The zero branch at 0x005f20ef..0x005f2314 selects the base index at +0x38 and reloads the corresponding part resources. The update path at 0x005088ae..0x00508909 also forwards the flag to the part setter via 0x004a9930, 0x004fb150, and 0x005f1250. Both bit values select part resources and permit otherwise eligible model and overhead output in the sampled paths. The Rust field name hidden_by_state_flag suggests a broader effect. Paired render fixtures are still needed to establish the exact part appearance for each supported template.

### U-8 shared sleep-effect transition

11. Both packet branches first call 0x00409ec0, which tests KNpc+0xf0 & 0x200, then require a resolved KPlayer counterpart indexed by KNpc+0xf4. Rust currently counts diagnostics using NpcKind::Player, so the counterpart gate needs independent proof in Rust. The set paths at 0x004e467c..0x004e468f and 0x004e4f90..0x004e4fa3 call the loader 0x0054f780 on the NPC resource owner only for a clear-to-set transition. The clear paths at 0x004e46a2..0x004e46cb and 0x004e4fb6..0x004e4fdf call 0x00550000, then 0x004eed00, which copies a world value to KNpc+0x3914. The mask update follows at 0x004e46dc and 0x004e4ff0. Repeating the current mask bypasses both resource calls. The clear-side world's value and its subsequent use remain open.
12. The loader splits 0x03a60102 into category 2, variant 1, and effect ID 0x03a6 (934) at 0x0054f7a7..0x0054f821. Lookup 0x0047dff0 reads the table loaded at 0x0047e0a4 from the GBK path at 0x008670c0, `\settings\npcres\角色特效.txt`. Row 34 of all three sampled copies maps ID 934 to `\Image\effect\sfx\其他\睡眠.3e` (sleep). The renderer receives that path at 0x0054f890..0x0054f8ab. The remover checks the packed ID against the selected resource slot before releasing and clearing its handle at 0x00550009..0x005500a6. These branches verify attachment and removal of the sleep effect.
13. The mask-4 reader is case 0x4f in dispatch 0x0040eb70. Dispatch uses argument minus one at 0x0040ebe4..0x0040ec09. Read the little-endian DWORD at file offset 0x146f4 + 0x4e * 4 to reproduce the case entry 0x0041176f. The case can set its result to one at 0x0041180c only after the NPC and player-mask checks pass. A set sleep bit blocks that result at 0x004117e8..0x00411807. The command's external name remains open. The neighboring 0x1000 check reads the same KPlayer+0x668c word, a different source from the login flag in claim 10.

| Archive entry | Path hash | Index offset | Data offset | Decoded bytes | Decoded SHA-256 |
| :--- | :--- | ---: | ---: | ---: | :--- |
| `settings.pak` effect table | `39e856ea` | 2490342 | 1847028 | 4582 | `ee22cdf48d3bd49ace773139f2239ad6a1678eb4d0e97348b875028433a6423e` |
| `shiina.pak` effect table | `39e856ea` | 38470442 | 17050375 | 11062 | `1256f8076eef69b379663fab270bdde211f6a7134e2b3b6f5d05144886d4145e` |
| `update_c.pak` effect table | `39e856ea` | 1448177572 | 1422762872 | 4663 | `764774762b057957de76d966810bcd973127f284b30766c81908d1306900e44f` |
| `image.pak` sleep effect | `f9f5704c` | 1048603694 | 9114233 | 896 | `eafb0cf499294633ff12950856e1dc5a7c5f4c3da67a9b2b51b0fbbd1d613b34` |

Reproduce the asset probe using the archives in `D:\Games\Volam\Client-2021-Offline-Original\data`. The read-only probe applied the algorithms from [hash_bytes](../../crates/jx2-vfs/src/hash.rs) and [decompress_nrv2b](../../crates/jx2-vfs/src/decompress.rs). Read the 16-byte PAK index record at the stated offset as four little-endian DWORDs. The last DWORD carries the 0x20000000 compression flag and the compressed length. The lengths in table order are 1282, 2992, 1309, and 328. After decompression, decode the table as GBK and select ID 934. Hash the raw GBK path using ASCII case folding to locate its effect entry. The effect's first four bytes are `33 64 65 00`.

### U-9 paint gate and team input

14. Paint dispatch 0x004efc87..0x004efe39 resolves the local player object at slot 1 and then its NPC through 0x0048b240. The target is the implicit receiver of 0x004ae060 and 0x004ae130. The local viewer NPC is the explicit argument of the latter. A concealed target whose access check fails exits the sampled dispatch before model and overhead calls. The later attr_c2 & 1 branch has additional output-specific handling at 0x004efcfa..0x004efd36, including a local-only call at 0x004efd2c.
15. The target concealment check can follow a master whose identity matches KNpc+0xb8 before evaluating doing 5/6 and attributes. Access grants for slot 1, self, and matching master identities occur at 0x004ae146..0x004ae1a9. The team branch at 0x004ae1a9..0x004ae231 prefers the target's player counterpart and uses the viewer's counterpart if the first fails to resolve. It asks 0x0055bf20 for the selected counterpart's active roster and searches the target's identity through 0x007b4a60 and 0x004b0d70. At 0x004ae1ff, xor ecx,ecx makes the following backward branch untaken. The lookup runs once, even when the resolved counterpart's roster is unavailable. A roster hit returns before the guarded mode fallback. A seam fixture should cover an early access grant and a separate roster miss whose target guard permits mode equality.
16. **U-9 remains open for production wiring.** The command `rg -n 'TeamSync|member_ids|team_roster' crates --glob '!**/tests/**' --glob '!**/examples/**'` locates the codec and dispatch variant. The world packet handler currently leaves TeamSync unhandled, and WorldState::local_player supplies the local entity key only. [TASK-11-06-51](../tasks/FEAT-11/Task-11-06-51.md) owns the roster and counterpart producer work. Verify that its supported paths cover the target-first selection above before wiring the paint consumer. The consumer must distinguish unavailable state from verified absence.

### Other sync hints

17. The 0x25 hint value selects a dispatch case. In the sampled hint-1 path at 0x004e4ad2..0x004e4aea, 0x004abb70 writes KNpc+0x2a8 and forwards the value to resource +0x11a4 through 0x004f6fe0. Hint 2 can write KNpc+0x33dc with flag 0x8000 at 0x004e4bbd..0x004e4bd4. The paint dispatch reads that field under the 0x8000 gate at 0x004efd9a..0x004efddf. The model path at 0x004f7055..0x004f70f7 passes a value derived from it to a part-resource call under additional local and pass conditions. The specific render outcomes of these gated paths and the remaining raw min_flags inputs need paired fixtures. Preserve diagnostics for unsupported inputs.

## Addendum (2026-11-24) — Paint pass split, full +0x3a18/+0x668c scans, and effect-table parser

Verified binary identity (`19,681,280` bytes, SHA-256 `83BA1862E3D9ADC0651ED794B7F22F1BAA4A55E207C362ABCE6E1CCB8EC5421E`) and disassembled the exact gate and parser ranges with `objdump -d -M intel`.

18. **Observed — Paint dispatch pass ordering (`0x004efc87..0x004efe39`):**
    - Local viewer resolution (`0x004efc87..0x004efcd4`): loads `player_registry[1]` and its NPC via `0x0048b240`. If either is null, exits early (`0x004f03a8`), emitting neither model nor overhead.
    - Concealment gate (`0x004efcd4..0x004efcf5`): calls `target->IsConcealed()` (`0x004ae060`). When nonzero, calls `target->CanSeeHidden(local_npc)` (`0x004ae130`); a zero return exits early (`0x004f03a8`), suppressing both model and overhead.
    - `attr_c2 & 1` split (`0x004efcfa..0x004efd36`): runs unconditionally after the concealment gate (even when `IsConcealed` returned 0, e.g. `doing == 5 || 6`). If `(target.attr_c2 & 1) != 0`: only when `target->GetPlayerIdx() == 1` (`0x00409ee0`, local slot 1) does it invoke `0x004f7680` (overhead pass on `KNpc+0xe64`) before exiting (`0x004f03a8`); otherwise it exits immediately. Thus `attr_c2 & 1` suppresses model output for all targets and allows overhead output only for local slot 1.
    - Normal pass gates (`0x004efd36..0x004efe39`): pass flag `0x4` invokes `0x004f7680` (overhead pass) unless `target.kind == 11` (`0x004efd41: cmp DWORD PTR [eax+0x108], 0xb`); pass flag `0x2` invokes `0x004f7000` (model pass); pass flag `0x1` invokes `0x004f6a90`.
19. **Observed — Exact `0x004ae060` / `0x004ae130` / `0x004ae2b0` instruction contracts:**
    - `0x004ae060` (`IsConcealed`): if `target` resolves a live master via `[target+0xb4]` whose `dw_id` (`0x007b4a60`) matches `[target+0xb8]`, recursively evaluates `master->IsConcealed()`; otherwise falls through to `target`. Calls `0x00497560` (`doing == 5 || doing == 6`, via `0x00422660(5)` / `0x00422660(6)`): if true, returns `0` (not concealed). Otherwise returns `1` iff `(attr_c1 & 2) != 0`, `(attr_c1 & 0xc000) == 0x4000`, or `(attr_c2 & 1) != 0`.
    - `0x004ae130` (`CanSeeHidden(viewer)`): returns `0` if `viewer == NULL`; returns `1` on early grants: `target->GetPlayerIdx() == 1` (`0x004ae146`), `target == viewer` (`0x004ae15d`), `[target+0xb8] == viewer.dw_id` (`0x004ae16f`), or `[viewer+0xb8] == target.dw_id` (`0x004ae18c`). Team branch (`0x004ae1a9..0x004ae231`): resolves `p = 0x0048eee0(target)` first, falling back to `0x0048eee0(viewer)` only when `p == NULL`; when `p != NULL`, calls `0x0055bf20(p + 0x5d78)` (returns active roster pointer iff `[team+4] == 1 && [team+0] > 0`) and tests `0x004b0d70(roster, target.dw_id)` (returns `1` iff `0x004b0d20 != -1`). Mode fallback (`0x004ae231..0x004ae26a`): calls `0x004ae2b0(target)` (`(c1 & 2) == 0 && (c2 & 1) == 0 && (c1 & 0xc000) == 0x4000`) and returns `1` iff `target.mode_val != 0 && viewer.mode_val == target.mode_val`.
20. **Observed — Code-section scans of `KNpc+0x3a18` and `KPlayer+0x668c` (`0x00401000..0x00800000`):**
    - `+0x3a18` (`18 3a 00 00`): 51 hits; zero hits in `0x004ef000..0x004f8000` (paint dispatch, model draw, overhead draw). Confirms `0x23` mask `0x1000` (`KNpc+0x3a18`) is purely an alternate-part-slot selector (`0x0050ac59`/`0x0050ac78`, `0x005088b3..0x00508b05`, `0x0050a373`, `0x0048bf6c`) and does not hide model or overhead output.
    - `+0x668c` (`8c 66 00 00`): 11 hits total — getter `0x00422b70` (`0x00422b7c`), setter `0x0048a0d0` (`0x0048a0e2..0x0048a107`), zero-initialization/reset (`0x00488a7e`, `0x00488b2b`, `0x00488b9a`, `0x00489656`, `0x004896c3`), and `0x0076b63a`. `0x23` update does not clear `+0x668c`; fresh player init/reset clears it to `0`.
21. **Observed — Effect table parser (`0x0047e12c..0x0047e236`) and `0x03a60102` loader (`0x0054f7a7..0x0054f821`):**
    - `0x0047e060` opens `\settings\npcres\角色特效.txt`, starts at 1-based row `2` (skipping header row 1), reads up to `256` entries (`0x100`): column 1 (`i32` ID via `KTabFile::GetInteger`, breaks on read failure or `id == 0`) and column 2 (80-byte path via `KTabFile::GetString`, skips empty path).
    - `0x0054f780` unpacks `packed: u32` into `category = packed & 0xff` (must be `< 7`), `variant = (packed & 0x100) != 0`, and `effect_id = ((packed as i32) >> 16) as i16 as i32`. For `0x03a60102`: `category = 2`, `variant = 1`, `effect_id = 0x03a6` (`934`).
