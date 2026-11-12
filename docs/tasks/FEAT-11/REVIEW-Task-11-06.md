# Planning Review: Task-11-06

- **Date:** 2026-11-12
- **Verdict:** Split before implementation. The four-hour task is not an atomic session.
- **Scope:** Task specification, actual Rust API contracts, inherited 11-05 unknowns, and the 11-07 handoff. This is not a review of implemented bridge code.

## 1. Findings and Validation

| ID / Severity | Validated Finding | Evidence |
| :--- | :--- | :--- |
| P1 / High | One session combines resource loading, player composition, animation/FSM timing, relations, visibility, overheads, cache lifecycle and queue assembly, plus three inherited RE probes. | Original Task-11-06 sections 1-5, U-7/U-8/U-9 additions; GEMINI.md requires decomposition above five hours. A four-hour label does not bound this work. |
| P2 / High | The proposed relation labels/precedence are unsafe to implement as verified behavior. | Canonical disassembly: either kind is 6 at 0x004934ff..0x0049351f branches to 0x00493fcb; target doing 5/6 returns 0x10, otherwise 0x00493ff3 returns **0x40**, not the proposed Dialoger=0x8. Other branches return 0x8 for different cases. This is observed control flow; the full gameplay naming remains open. |
| P3 / Medium | Proposed equipment/cache fields no longer match the authoritative entity type. | entity.rs:157 defines structured EntityEquipment; WorldEntity.equipment is at line 287. The planned equipment_raw/[i16;7] cannot express it. NpcKind already offers relation_index() at line 89; casting the enum and clamping unknown kinds to row 15 is inappropriate. |
| P4 / High | Playback time is duplicated and its caller contract is incomplete. | Model3D.elapsed_ms at model.rs:83 and PaperdollCharacter.elapsed_ms at :392 already own playback. Both set_clip methods reset time (:119/:422). The planned bridge adds clip_time_ms, but Task-11-07 passes only alpha. Calling set_clip every frame restarts playback. |
| P5 / High | A correct depth key could hide incorrect model placement, and the cache identity omits effective inputs. | scene_queue.rs:260/284 copies model.world_transform when flattening parts; a sort key does not set translation/orientation. Original cache tuple omits npc_res_type/body identity, and conflicts with the action-dependent NPC resource requirement. |
| P6 / High | Important state consumers and lifecycle cases lack bounded ownership and acceptance tests. | entity.rs:319..323 calls visibility polarity a hypothesis; U-7/U-8/U-9 use broad 11-06A anchors. Original ACs omit world reset, active-window culling/reentry, same-ID new generation, failed replacement/retry, repeated clips and both packet state writers. |
| P7 / Medium | DoD evidence describes planned callers/tests as existing evidence; queue/type assertions cannot prove rendered transforms/poses. | No WorldRenderBridge/render_bridge implementation is present in jx2-world/src or jx2-app/src. SceneQueue flattens paperdolls into meshes. Existing model/registry tests do not prove a packet-to-world-to-bridge path. |
| P8 / Medium | Adjacent Task-11-07 contradicts GameLoop catch-up and lacks elapsed visual time. | game_loop.rs:93..118 caps one update at max_ticks_per_frame and drops excess debt. A single one-second default update produces at most five ticks, not eighteen. StepInfo has ticks/alpha, no frame duration. |

These are specification defects, not nine established runtime bugs. All are corrected in documentation during this review; no finding-remediation task is allocated. The nine new children are the user's requested decomposition of the existing unimplemented deliverable.

## 2. Binary Evidence and Reproduction

Canonical executable: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`, **19,681,280 bytes**, SHA-256 **83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e** (re-hashed this review). Private-server repack evidence must not be generalized to official VNG behavior.

REA's Rizin command returned capability_unavailable / ERR_REA_WINDOWS_NATIVE. Read-only GNU objdump was used instead; no tool installation or configuration change was needed. Static evidence does not establish runtime observations.

```powershell
Get-FileHash C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe -Algorithm SHA256
objdump -d -M intel --start-address=0x00493450 --stop-address=0x00493830 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
objdump -d -M intel --start-address=0x00493ed3 --stop-address=0x004940ff C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
objdump -d -M intel --start-address=0x0049341d --stop-address=0x00493448 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
objdump -s --start-address=0x008f8160 --stop-address=0x008f81a0 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
objdump -d -M intel --start-address=0x004ae240 --stop-address=0x004ae272 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
objdump -d -M intel --start-address=0x004e4f3a --stop-address=0x004e4ff5 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
objdump -d -M intel --start-address=0x004abc00 --stop-address=0x004abc35 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
```

For this unpacked image the cited file offsets are VA minus 0x400000: relation entry 0x93450, kind gate 0x934ff, return 0x93ff3, base table 0x4f8160, mode comparison 0xad240, player resource toggle 0xe3f3a, secondary-name writer 0xaac00.

Observed: the base lookup at 0x00493432 uses kind1*64 + kind2*4 + 0x008f8160; sampled row 0 contains 1/8. This review did not independently extract/verify all 256 entries: Task-11-06-05 owns that fixture.

Observed: U-9's sampled code compares nonzero WORD +0xf8 values. U-8's sampled code toggles resource constant 0x03a60102 through 0x0054f780/0x00550000. U-7's writer copies to +0x2ac and NUL-terminates +0x2cb. These reproduce the starting evidence only: no new gameplay meaning, visibility polarity, or secondary-name draw consumer is claimed. Their enclosing callers/guards/readers remain child-owned research.

This review does not revalidate every historical paint/color/equipment claim or run the new tests. Those claims are explicitly conditional in the child ACs. No absence claim is made from a zero-hit scan.

## 3. Recommended Plan

Nine implementation sessions, **34.0h** total: resources (3h), player/mount composition (4h), action mapping/playback (4h), deterministic FSM durations (4h), relations (4h), visibility/resource state (4h), overheads (4h), cache/transforms/scene assembly (4h), and packet-to-render audit (3h). See the full [parent plan](Task-11-06.md) and child specifications.

Default order is 01 -> 02 -> 03 -> 04 -> 05 -> 06 -> 07 -> 08 -> 09 -> Task-11-07. Each child must compile, pass relevant checks, record evidence, commit and stop for user review. If an RE unknown makes a session exceed five hours, re-plan before coding further. No research-only placeholder task is introduced.

The design keeps simulation state in WorldState, resource identity derived from it, playback time in renderer model types, and non-advancing scene collection separate from visual advancement. The final audit crosses framed packets to actual mesh transforms/poses and text descriptors. GPU rendering and exact unmapped equipment parity remain explicit boundaries.

## 4. Mandatory Triage

| Finding | Verdict | Evidence | Disposition | Execution Order |
| :--- | :--- | :--- | :--- | :--- |
| P1 | Valid | Scope/unknown inventory above | Fixed in-review: parent and nine bounded planned children; not code remediation | 01..09 sequentially |
| P2 | Valid with caveat: full relation semantics remain open | Canonical branch/return addresses above | Fixed in-review: superseded constants and RE summary; [11-06-05](Task-11-06-05.md) owns implementation proof/U-9 | 05, before 07 |
| P3 | Valid | Actual entity/registry APIs | Fixed in-review: structured appearance and safe relation indexing in parent/children | 02, 05 |
| P4 | Valid | Existing elapsed fields/reset methods and missing handoff delta | Fixed in-review: one playback owner, separate advancement/collection, Task-11-07 elapsed-delta contract | 03/04 -> 08 -> Task-11-07 |
| P5 | Valid | Queue copies world transforms; omitted identity inputs | Fixed in-review: full effective identity, transform/pose and generation ACs | 08 |
| P6 | Valid with caveat: U-7/U-8/U-9 remain unknown | Current raw fields, diagnostic state and sampled canonical instructions | Fixed in-review: explicit owners and adversarial acceptance requirements | 05/U-9, 06/U-8, 07/U-7, then 08/09 |
| P7 | Valid | Source scan and mesh-flattening API | Fixed in-review: planned evidence clearly pending; public-library exception and final seam audit | Every child, audit 09 |
| P8 | Valid | GameLoop cap/drop code and current StepInfo | Fixed in-review: Task-11-07 cadence/delta/alpha wording and ACs | Task-11-07 after 09 |

No new code bug is closed by this review. FEAT-11 stays incomplete; all nine new children are planned. Parent and child completion evidence is pending.

## 5. Review Verification

Documentation checks passed: nine consecutive child IDs, 34.0h child subtotal (each at most 4h), required planned status/DoD/review stops, 146 local link targets, 34 FEAT-11 task files and master totals 149/95/1/53. The historical Task-11-06 text is preserved verbatim after newline normalization. `git diff --check` passed. No Rust source changed and no runtime/cargo tests were run for this documentation-only review.
