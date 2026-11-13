# Review: Task 11-06-33 — Pet, Master, and Linked-Entity Relations

Date: 2026-11-13. Reviewed commit: `9232ff40de178fe95ab929edb3c9be5dc9011885`. Scope: complete commit diff, identity writers/readers and lifetime operations, canonical relation branches and packet producers, existing tests, and focused packet/world/relation probes. The dated fix-review verdict is recorded in [Task 33's execution log](Task-11-06-33.md#fix-review--2026-11-13).

## Findings

### H1 — High: Owner-list back-patching revives a stale generation

`sync.rs::apply_npc_normal` unconditionally sets `pet.master.key = Some(key)` when the numeric master ID matches. A formerly bound kind-13 dependent survives removal of its owner. If a replacement with the same `dw_id` lists that dependent, the loop overwrites the stale generation and the evaluator returns owner raw `0x80000`. `resolve_linked_ref` cannot reject it afterward because both the ID and key have already been changed to the replacement.

Reproduction: spawn Player 1001; spawn kind-13 2002 with master 1001; remove 1001 through `0x29`; spawn replacement Player 1001 with list `[2002,0,0,0,0]`; evaluate 2002 -> replacement. The focused probe observes raw `0x80000`, violating Task 33's explicit stale/reused-identity safety contract. Its existing reuse test covers only kind 7 and a replacement **without** a dependent list, so it misses this writer. Legacy slot back-patching is real; stronger generation safety is a Rust requirement, not a claim about legacy behavior.

### M1 — Medium: Kind-4 relations have no packet-driven linked identity

The evaluator consumes `linked` for kind-4 viewer and target substitution, but the only new production assignment to `linked` is inside `p.kind == 7` in `apply_npc_normal`. The actual kind-4 producer is `0x40`: the binary passes kind 4 to Add and stores packet `+0x11` as the linked owner ID, resolving its NPC slot. Rust's `on_npc_sync_without_pos` keeps the template/provisional kind and ignores these identity bytes.

With owner 1001 and `0x40` ID 3002 containing 1001 in the first DWORD of `state_raw`, the empty-template Rust path produces kind `-1`, link `{0,None}`, and unknown relation. A correctly created kind-4 viewer of its Player owner returns raw `0x80000`. A real-template path also needs an explicit kind override and link writer. The existing test at `world_relation_tests.rs:925` manually assigns `linked` to a kind-4 entity, bypassing both bugs. Thus target-side substitution is tested as evaluator logic, not as the claimed packet-to-relation seam.

### M2 — Medium: Kind-14 viewer substitution also lacks its packet producer

Kind-14 viewer substitution uses `linked`, but `on_npc_med_sync` ignores `related_id`, creates a generic provisional entity for an unknown ID, and never writes a linked reference even for an already known kind-14 entity. The canonical `0x7e` handler creates kind 14 and writes wire `+0x0d` into both linked/master ID slots, with their owner slot resolved from the entry lookup. The original test has no kind-14 case.

A diagnostic known-kind-14 fixture followed by `0x7e` with `related_id=1001` leaves `{0,None}` and yields unknown when viewing Player 1001. **Caveat U-R33-1:** this fixture uses arbitrary skill parameters; its Rust result proves the missing field consumer, not canonical acceptance of that exact packet. The binary has an earlier skill-data prerequisite/null return. Task 39 must verify an accepted real prerequisite fixture and preserve rejection behavior before claiming the complete packet path. This caveat is part of the allocation, not permission to bypass the gate.

### M3 — Medium: Non-player packets run the Player-only back-patch loop

The final `linked_npc_ids` loop runs for every `0x24` kind. Canonical `0x004e3841..0x004e3848` branches around the entire loop when kind != 5; kinds 13 and 7 have separate packet semantics afterward. The inner dependent-kind and master-ID checks do not replace this missing outer guard.

Reproduction: spawn unresolved kind-13 2002 with `master_id=1001`; spawn kind-13 target 1002; spawn kind-0 1001 with list `[2002,0,0,0,0]`. Rust back-patches 2002 to kind-0 1001, then 2002 -> 1002 returns raw `0x8`. Keeping the master slot unresolved, as the canonical non-player branch does, requires Rust `ConservativeUnknown`. This bug also exists for an initially `None` reference and therefore remains independently fixable after H1's stale-generation guard.

### D1 — Documentation/comments: Closure and API prose overstated coverage

The standalone evaluator's comments still said repeated gates were not modeled and all master paths were unknown; module/field prose implied `0x24 +0x5e` supplied the kind-4/14 identity source. The implementation log claimed complete packet-backed resolution and comment accuracy despite the manual kind-4 setup and absent kind-14 path. Fixed the live comments, added precise tracked TODOs, and recorded the corrections in Task 33 without rewriting its historical implementation claims. No implementation task is allocated for D1 itself.

## Binary Evidence

Canonical path: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`; size `19,681,280`; SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`, independently verified in this review. This is the private-server repack; no official VNG parity is asserted.

REA section-layout evidence: `ev_ca83732577de2fbb32d96004257aff27a3515d7b313e23254b28b33261f28752` (`inspect_with_objdump`, `section_headers`, unchanged artifact). Focused GNU objdump reads below directly revalidate the behavioral claims; no target execution was performed. For these ranges, original file offset = VA - `0x00400000` (for example, `0x004e55c0` -> `0x000e55c0`). Confidence: instructions/field widths/branches **observed statically**; correspondence to Rust outcomes **derived**; skill-fixture acceptance remains **unknown**.

```powershell
Get-FileHash C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe -Algorithm SHA256
objdump -d -M intel --start-address=0x00493450 --stop-address=0x00493970 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
objdump -d -M intel --start-address=0x00494061 --stop-address=0x004940f7 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
objdump -d -M intel --start-address=0x004e3832 --stop-address=0x004e3d80 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
objdump -d -M intel --start-address=0x004e54f0 --stop-address=0x004e563f C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
objdump -d -M intel --start-address=0x004e5640 --stop-address=0x004e5b4f C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
```

| Branch/field | Revalidated evidence |
| :--- | :--- |
| Initial precedence | Self -> viewer doing 5/6 -> either kind 6 -> target Pet/non-player gate at `0x004934c7..0x0049354f` |
| Viewer kinds 4/14 | `0x0049354f..0x004935ff`, linked ID `+0x33e0` and slot `+0x33e4`; direct Player owner -> `0x004940e7`, raw `0x80000` |
| Viewer kind 13 | `0x00493604..0x00493776`; master ID/slot and flag `0x40000000`, PK/peace dependent paths remain with Tasks 35/36 |
| Viewer kind 7 | `0x0049377b..0x0049381c`, master pair; non-player-to-Pet early gate still precedes substitution |
| Target/repeated gates | `0x0049381f..0x00493968`; kind 4 substitution, kinds 14/13/7 exits, repeated self/doing/kind-6, Player camp-zero |
| Terminal raw words | `0x00494061..0x004940f6`: kind 13 `0x8/0x2000`, Pet `0x20000/1`, kind 14 `1/0x40000`, owner view `0x80000` |
| Owner-list repair | Player-only gate `0x004e383e..0x004e3848`; up to five nonzero DWORD IDs `+0x5e`, dependent kind 13 + matching `+0xb8` check, slot write `0x004e3aa3` |
| `0x24` kind-7 link provenance | `0x004e3bef` writes linked ID; `0x004e3d04..0x004e3d57` obtains its slot through the local player roster (`0x004ffb50`). These slots have distinct provenance from the direct kind-4/14 owner lookups; the latter must be verified from their own producers in Tasks 38/39. |
| `0x40` kind-4 producer | Kind-4 Add argument `0x004e5573`; wire DWORD `+0x11` -> `+0x33e0` at `0x004e55c0`; ID lookup `0x004ef770` -> `+0x33e4` at `0x004e55e4`; existing entity skips create-only writes at `0x004e5569` |
| `0x7e` kind-14 producer | Owner lookup `0x004e565a..0x004e5680`; prerequisite lookup/null return `0x004e56c4..0x004e56fc`; kind-14 Add argument `0x004e579a`; wire DWORD `+0x0d` -> both ID slots, resolved owner slot or zero at `0x004e58fb..0x004e5953` |

Writer inventory was checked with `rg` across `crates` and the actual handler bodies: production `linked` assignment is kind-7 `0x24` only; default construction supplies zeros elsewhere. The temporary diagnostic probes do not supply new production writers. No claim of global binary absence is made; the canonical write scan also located the `0x40` and `0x7e` producers omitted by the original review scope.

## Verification and Limits

| Check | Observed result |
| :--- | :--- |
| Existing relation integration suite | Exit 0; 8/8 passed |
| `cargo test -p jx2-world` | Exit 0; 114 passed (7 unit, 107 integration) |
| `cargo test --workspace` | Exit 0; 998 passed, 0 failed, 3 ignored, 107 result groups |
| `cargo clippy -p jx2-world --all-targets -- -D warnings` | Exit 0 |
| `cargo fmt -p jx2-world -- --check` | Exit 0 |
| Focused external review probes | Exit 101 from Rust harness; four expected assertions fail, showing H1/M1/M2/M3; separate from the unchanged project suite |

Diagnostic source and result log: `%TEMP%/rustclient-task-11-06-33-review/relation_review_probes.rs` and `probe-results.log`. The source copies the current relation integration fixture/helpers and adds four `review_probe_*` tests, compiled with `rustc --test --edition=2021` against the exact rlibs and native link paths from `cargo test -p jx2-world --test world_relation_tests --no-run --message-format=json`. Reproduce each packet sequence above or in its allocated task through the same public APIs. No project test/implementation was edited for these probes. The M2 probe has the prerequisite limitation stated above; its failure is not treated as proof of legacy acceptance. World/workspace logs are in the same temporary folder. Harness setup initially needed dependency/native-link path corrections; only the successfully linked final harness results are counted.

The existing tests meaningfully cover direct kind-7/13 owner relations and several precedence branches. Their green status does not cover kind-13 owner replacement with a list, the non-player loop gate, or packet-backed kind-4/14 ownership. No new issue is allocated for the explicit public-library integration exception pending Task 07, the conservative display adapter for new raw values, or the social/custom/peace work already owned by 34–36.

## Mandatory Finding Triage

| ID / severity | Verdict | Binary/code evidence | Disposition | Order |
| :--- | :--- | :--- | :--- | :---: |
| H1 / High | Valid | Unconditional master-key overwrite; packet probe returns replacement owner `0x80000`; Rust Task 33 stale-generation invariant | [Task 37](Task-11-06-37.md) — [x] Completed | 1 |
| M3 / Medium | Valid original finding; remediated | Original missing Player gate and failing probe; [fix verification](REVIEW-Task-11-06-40.md) | [Task 40](Task-11-06-40.md) — [x] Completed | Complete |
| M1 / Medium | Valid | `0x40` create/link writes `0x004e5573/0x004e55c0/0x004e55e4`; Rust handler omitted both; old test set link manually | [Task 38](Task-11-06-38.md) — [x] Completed; [verification](REVIEW-Task-11-06-38.md) | 3 |
| M2 / Medium | Valid original finding; core producer and known-kind follow-up implemented | At this review: no `0x7e` consumer and prerequisite U-R33-1 unverified. [Review 39](REVIEW-Task-11-06-39.md) and [Task 41 verification](REVIEW-Task-11-06-40.md). | [Task 39](Task-11-06-39.md) `[x]`, U-R33-1 verified; [41](Task-11-06-41.md) `[x]`; remaining fixture follow-up [42](Task-11-06-42.md) `[ ]` | Task 42 next |
| D1 / docs/comments | Valid; Fixed in-review | Stale evaluator/field prose and overbroad closure statements | Live comments corrected, source TODOs assigned, dated correction in Task 33; no task | Done |
| Flagged-kind-13 social/peace continuation | Valid existing deferral | `0x004936fd..0x00493760` depends on player/PK state; conservative unknown is the approved current boundary | Existing [35](Task-11-06-35.md)/[36](Task-11-06-36.md); no duplicate task | After remediation/34 |

Execute **37 -> 40 -> 38 -> 39 -> 34 -> 35 -> 36**, with the repository's approval/review stop after each task. Tasks 37/40 share a loop; Tasks 38/39 share packet/relation tests. Do not run these edits concurrently. Findings stay open until their allocated tasks are `[x]`. No Low implementation finding was identified, so no Low batch task is created.

Current navigation correction, 2026-11-13: the sequence above is the original allocation order. Tasks 37–41 are now completed; the remaining order is **42 -> 34 -> 35 -> 36**. See the [Task 40/41 review](REVIEW-Task-11-06-40.md) for current validation and triage.
