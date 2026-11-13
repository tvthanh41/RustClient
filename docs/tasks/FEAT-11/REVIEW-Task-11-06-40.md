# Fix Review: Tasks 11-06-40 and 11-06-41

Date: 2026-11-13. Reviewed commits: `fab7a797f4320edc49947e4cbb183c6310c2825a` (Task 40) and `52cf6a9400f2d1771e32badfe1448343a0378e28` (Task 41), against their common baseline `4c48bc2`. The dated verdicts are recorded in the execution logs of [Task 40](Task-11-06-40.md#execution-log) and [Task 41](Task-11-06-41.md#execution-log).

Scope: both complete fix diffs, packet handlers, every master/linked assignment and relation consumer, reference generations, skill-gate placement, both new regression matrices, and their interaction with normal-sync owner lists. No new code/test defect was identified in this scope. The existing required-fixture defect remains reproducible and owned by [Task 42](Task-11-06-42.md); no duplicate task is needed.

## Code and Acceptance Evidence

| Area | Verified behavior |
| :--- | :--- |
| Task 40 Player gate | `sync.rs::apply_npc_normal` assigns the packet kind before the final loop, then gates only that loop with `p.kind == 5`. Kind-7/13 direct master writes remain outside the gate. |
| Loop invariants | Fixed five-word array, first-zero termination, dependent kind 13, matching master network ID, and `master.key.is_none()` all remain intact. Stale `Some(old_key)` is retained; no ID-only fallback was added. |
| Task 41 accepted update | `on_npc_med_sync` resolves one local reference before spawning, preserves the known entity kind, updates `linked`, and copies that reference to `master` for effective kinds 7/13 only. New kind 14 retains its existing linked consumer. |
| Rejection and clearing | Skill validation precedes all world writes. The regression matrix checks unchanged kind/position/life/dir/master/linked for levels 0/2; accepted zero clears both relevant references; missing nonzero ID remains unresolved. |
| Generation lifecycle | Owner removal/reuse alone stays conservative. Rejected dependent packets cannot capture a replacement generation. Accepted dependent packets can capture it. Task 40 cannot overwrite a stale captured key. |
| Observable relation outcomes | Both kinds 7/13 switch direct owner raw `0x80000` to the new Player; the former camp-zero owner becomes raw `0x4`. For a Pet target, new/old Players yield raw `0x20000`/`0x1`. Non-Player owner-list repair remains conservative. |
| Independent cross-fix probes | All owner kinds 0–14 versus dependent kinds 7/13, a dependent in the fifth list entry, missing preceding IDs, a zero before a later dependent, accepted `0x7e` followed by distinct kind-7 `0x24` master/link identities, and missing `0x7e` owner followed by Player-list repair all pass. |

The missing-owner cross-fix probe distinguishes **arrival without a qualifying list** from **Player-list repair**: a listed kind-13 dependent with `master.key == None` may bind; kind 7 may not. A later accepted dependent `0x7e` refreshes both references. Therefore temporary inequality between kind-13 `master` and `linked` after list repair is not a new defect: this relation branch reads `master`, and the two fields have different packet semantics. Do not introduce a global alias or ID-only lookup.

Writer/reader scan: `rg -n '\.(master|linked)|linked_npc_ids|FEAT-11-06-(37|40|41|42)' crates --glob '*.rs'`, followed by reading `sync.rs`, `entity.rs`, `world.rs::evaluate_relation`, and `relation.rs::evaluate_verified_prefix_with_lookup`. Both fixes modify existing state; neither introduces a new cache or public field. The caller remains `WorldSyncHandler::handle_packet` -> handler -> world entity state, and `WorldState::evaluate_relation` -> lookup evaluator. Relation evaluation remains the explicit Task-07 public-library exception; application integration is still Task 11-07. Social/custom-camp/peace continuation remains with Tasks 34–36.

## Fresh Canonical Binary Evidence

Input: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`, 19,681,280 bytes; freshly computed SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`. This is the approved private-server repack, not evidence of official VNG behavior.

REA `inspect_with_objdump(operation=section_headers)` confirmed the canonical image layout: parent Evidence `ev_ca83732577de2fbb32d96004257aff27a3515d7b313e23254b28b33261f28752`, summary Evidence `ev_e4b378f6341efa217dd062eaa75876c07e17805cda855cc55e8dbae5c37bf4e7`. A separate shell hash and fresh focused GNU objdump disassemblies corroborated the bytes. For these ranges, file offset = VA - `0x00400000`.

```powershell
Get-FileHash C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe -Algorithm SHA256
& C:/msys64/ucrt64/bin/objdump.exe -d -M intel --start-address=0x004e3832 --stop-address=0x004e3ac0 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
& C:/msys64/ucrt64/bin/objdump.exe -d -M intel --start-address=0x004e5640 --stop-address=0x004e5960 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
& C:/msys64/ucrt64/bin/objdump.exe -d -M intel --start-address=0x00493604 --stop-address=0x00493820 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
```

| VA | Freshly observed instruction evidence |
| :--- | :--- |
| `0x004e3841..0x004e3848` | Compare effective kind `+0x108` to 5; non-Player jumps to `0x004e3ab0`, past the list repair. |
| `0x004e3a35..0x004e3aa9` | Bound of five, zero terminator, dependent kind 13, master ID `+0xb8` matching packet ID `+5`, then master slot `+0xb4` write. Rust's additional stale-generation guard is the approved Task 37 safety policy. |
| `0x004e56c4..0x004e56fc` | Skill ID/level lookup and null-result exit precede entity creation/update. |
| `0x004e5722..0x004e5726`, `0x004e579a` | Known-ID branch enters shared updates; only the new-entity Add path supplies kind 14. |
| `0x004e58fb..0x004e5955` | Related ID `+0x0d` writes linked/master ID pairs; resolved owner slot writes both slot fields, or both are zeroed when absent. |
| `0x00493604..0x0049381c` | Kind-13/7 viewers consume the master pair; direct Player-owner matches jump to the established owner return at `0x004940e7`. |

Confidence: hash/instructions and test output **observed**; correspondence to the Rust handlers **derived**. No live game/server session or global absence claim. No persistent native-analysis session was opened. Frozen `RE-FINDINGS.md` was not modified.

## Verification and Reproduction

| Check | Result |
| :--- | :--- |
| `cargo test -p jx2-world --test world_relation_tests` | 14 passed, 0 failed |
| `cargo test -p jx2-world` | 120 passed, 0 failed |
| `cargo test --workspace` | 1,004 passed, 0 failed, 3 pre-existing ignored |
| `cargo clippy -p jx2-world --all-targets -- -D warnings` | Exit 0 |
| `cargo fmt -p jx2-world -- --check` | Exit 0 |
| Independent external harness, three `review_*` tests | 3 passed, 0 failed |
| Required real-skill test with nonexistent explicit asset directory | Incorrectly passes / exit 0; existing Task 42 remains open |

External diagnostic source/build arguments, runnable `run.ps1`, results, and focused disassembly are retained in `%TEMP%/rustclient-task-11-06-40-41-review/`. The harness copies current integration helpers and adds three independent probes, compiled with `rustc --test --edition=2021` against exact dependencies/native paths from `%TEMP%/task40-41-cargo-artifacts.jsonl`. Repository tests were not changed. The initial broad-kind probe incorrectly expected unknown for kind-6 targets; its expectation was corrected to the documented earlier kind-6 raw `0x40` gate (and Pet-target raw `0x1`) before the final passing run. That diagnostic setup error is not a product finding. The unavailable `python` command was bypassed using PowerShell; no tooling was installed.

Normal world/workspace/clippy logs are `%TEMP%/task40-41-review-{world,workspace,clippy}.log`. Required-fixture failure was rechecked in a separate PowerShell process using nonexistent `%TEMP%/rustclient-task-11-06-40-41-review/missing-assets` as `JX2_CLIENT_DIR`; the path was confirmed absent. Task 42 already supplies step-by-step edits, expected accepted/rejected packet outcomes, and separate-process negative acceptance commands suitable for its implementation worker.

## Mandatory Finding Triage

| ID / severity | Verdict | Evidence | Task / disposition | Execution order |
| :--- | :--- | :--- | :--- | :--- |
| Review 33 M3 / existing Medium | Valid original finding; remediated | Fresh Player-only branch, exact packet/relation regression and broad-kind/fifth-entry probe | [Task 40](Task-11-06-40.md) `[x]`; no new task | Complete |
| Review 39 M1 / existing Medium | Valid original finding; remediated | Fresh common owner-pair writes, both kind matrices, distinct-link restoration and late-owner probes | [Task 41](Task-11-06-41.md) `[x]`; no new task | Complete |
| Review 39 L1 / existing Low | Valid; still open | Nonexistent configured asset directory still yields a green required-fixture test | Existing single Low batch [Task 42](Task-11-06-42.md) `[ ]`; no duplicate | Next |
| D1 / comment only | Valid; Fixed in-review | Owner-list comment mentioned only `0x24` authoritative refresh although accepted `0x7e` now refreshes masters too | Corrected `sync.rs` comment; no task | Done |
| D2 / navigation only | Valid; Fixed in-review | Task 41 header still called Task 40 planned; current statuses/source triage still named completed remediation as open | Corrected current task headers, feature navigation and prior review dispositions; preserved historical logs; no task | Done |
| Candidate: owner arrival must always bind | Invalid | Kind-7 arrival remains unresolved; only a qualifying Player list repairs initial-None kind 13; stale generations remain protected | Rejected; no task | None |
| Candidate: late-bound kind-13 master requires a global linked mirror | Invalid under approved scope | Distinct packet semantics; kind-13 reader consumes master; accepted dependent refresh already updates both | Rejected; no task | None |

No new High/Medium finding or Low implementation/test finding was validated, so no new task number is allocated. Counts remain FEAT-11 67 total / 57 completed / 10 planned; master index unchanged. Remaining order: **42 -> 34 -> 35 -> 36**, with the existing approval/review gates. No remediation implementation or merge was performed.
