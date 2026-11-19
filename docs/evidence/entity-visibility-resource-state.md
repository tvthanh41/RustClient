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
