# Review: Task 11-06-37 — Stale Master Generations

Date: 2026-11-13. Reviewed commit: `c6d6e6874137c262e593eafcac02fd5724ae3aa3` against `a61b31d`. Scope: complete fix diff, all `master`/`linked` writers in `crates`, removal/map-reset lifecycle, relation readers, the required packet/world/relation matrix, and the cited canonical back-patch instructions. The dated fix-review verdict is recorded once in [Task 37's execution log](Task-11-06-37.md#execution-log).

## Behavioral Findings and Scope

No new behavioral finding was validated for Task 37. The `pet.master.key.is_none()` guard prevents owner-list packets from replacing a previously resolved generation. Removal leaves the dependent's old `Some(key)` intact; relation lookup rejects that removed key. Initial unresolved references can still bind, repeated live-owner lists preserve the existing binding, and a fresh dependent-side `0x24` deliberately refreshes the reference.

The original Review 33 H1 sequence (owner arrives **before** dependent) also passes against the current library. This independently checks the original failure ordering alongside the new regression's dependent-before-owner ordering.

**Existing Medium issue remains: Review 33 M3 / Task 40.** `sync.rs::apply_npc_normal` still runs the owner-list loop for non-Player packets. Packet sequence: kind-13 dependent 2002 with missing master 1001; kind-13 target 1002; kind-0 owner 1001 listing 2002. Evaluating 2002 -> 1002 incorrectly yields raw `0x8` instead of `ConservativeUnknown`. The new guard cannot prevent this because the dependent starts with `key == None`. [Task 40](Task-11-06-40.md) already owns this exact issue and its regression matrix; no duplicate task is needed. Task 37 explicitly excluded that kind gate.

Kind-4/14 producers and remaining custom/social/peace routes retain their existing owners, Tasks 38/39/34–36. This focused review does not certify those implementations or claim application integration before Task 07.

## Documentation Corrections Made In-review

- **D1:** The new loop comment attached the legacy VA to the Rust-only `None` guard. Re-disassembly shows a slot write after kind/ID checks, without that guard. The comment now distinguishes legacy back-patching from the stronger Rust safety policy.
- **D2:** `LinkedEntityRef.key` and `WorldEntity.master` comments did not explain retained stale keys and ambiguously described the dependent as the late-arriving master. They now describe unresolved versus stale keys, dependent-side refresh, and the outstanding Task 40 gate.
- **D3:** Task 37 was completed in its document but still planned in both indexes. Corrected its row and counts: FEAT-11 `65 total / 53 completed / 12 planned`; project `180 total / 125 completed / 1 in progress / 54 planned`. Updated the current Task 33 remediation status and its H1 triage disposition. Historical review evidence remains unchanged.

These changes affect comments and documentation only. No implementation or repository regression test was changed in this review, and no new implementation task was allocated.

## Evidence and Verification

### Reference ownership and lifecycle

| Path | Observed behavior |
| :--- | :--- |
| `sync.rs::apply_npc_normal`, kind 13 / kind 7 branches | Dependent-side `0x24` sets the complete reference from the packet ID and current lookup. This is the explicit authoritative refresh exception in Task 37 Required Behavior 3. |
| Same function, final owner-list loop | Fills only `None` for a matching kind-13 dependent/master ID; preserves live and stale `Some` keys. Player-only gating remains Task 40. |
| `world.rs::spawn_from_setting_idx`; `sync.rs` login/provisional constructors | Initialize references to defaults. No second generation cache or tombstone was added. |
| `WorldState::remove_entity` / `remove_remote_by_dw_id` | Remove owner slot/ID mapping without clearing surviving dependents' references. |
| `WorldState::sync_world` | Clears all entities and ID mappings together; no surviving dependent needs rebinding across that reset. |
| `relation.rs::matches_linked_ref` / `resolve_linked_ref` | Require matching ID and generation, or a live lookup of that generation with matching ID. No ID-only fallback. |

Writer scan: `rg -n '\.(master|linked)(\s*=|\.(dw_id|key)\s*=)|master:|linked:' crates`. Audio's unrelated master-volume field is excluded. The existing direct kind-4 test assignment remains a known Task 38 limitation, not a new writer introduced by this fix.

### Packet-level matrix and mutation check

`relation_late_binding_rejects_reused_owner_generation` uses `handle_packet` fixtures without assigning reference fields directly:

| Case | Observed outcome |
| :--- | :--- |
| Initially missing owner arrives listing kind 13 | Raw `0x80000` |
| Same live owner repeats its list | Raw `0x80000` |
| Removed owner ID reused, replacement lists old dependent | `ConservativeUnknown` |
| Removed owner ID reused, replacement omits old dependent | `ConservativeUnknown` |
| Fresh dependent `0x24` refreshes after replacement | Raw `0x80000` |
| Kind-7 stale controls in both directions | `ConservativeUnknown` |

An isolated temporary source copy was compiled with **only** `&& pet.master.key.is_none()` removed. The same regression then fails at the listed replacement-owner assertion. The unmodified library passes. This demonstrates that the test detects the stale-generation bug rather than merely asserting fixture construction. Repository source was not mutated for the experiment.

| Check | Result |
| :--- | :--- |
| `cargo test -p jx2-world --test world_relation_tests` | 9 passed |
| `cargo test -p jx2-world` | Exit 0 |
| `cargo test --workspace` | Exit 0; 999 passed, 0 failed, 3 ignored |
| `cargo clippy -p jx2-world --all-targets -- -D warnings` | Exit 0 |
| `cargo fmt -p jx2-world -- --check` | Exit 0 |
| External original-H1 packet probe | Passed against current rlib |
| External existing-M3 packet probe | Expected failure: actual raw `0x8`; confirms open Task 40 |
| Isolated guard-removal mutation | Expected failure at the new stale-generation assertion |

Diagnostic source, build script, assembly extracts, and logs are in `%TEMP%/rustclient-task-11-06-37-review/`: `relation_review_probes.rs`, `run-review-probes.ps1`, `baseline-task37.log`, `original-h1.log`, `existing-task40.log`, `mutation.log`, `world-tests.log`, `workspace-tests.log`, and `clippy.log`. The script takes exact dependency rlibs/native search paths from `cargo test -p jx2-world --test world_relation_tests --no-run --message-format=json` saved as `%TEMP%/task37-cargo-artifacts.jsonl`; it compiles the temporary harness with `rustc --test --edition=2021`. Original H1/M3 probe definitions were reused from Review 33's temporary source and linked against the **current** library. The two expected diagnostic failures are separate from the passing repository test suite.

### Canonical binary revalidation

Canonical path: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`; size `19,681,280`; verified SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`. Private-server repack; no official VNG parity is asserted. REA section-header Evidence: `ev_ca83732577de2fbb32d96004257aff27a3515d7b313e23254b28b33261f28752`. Focused GNU objdump reads independently revalidated:

- `0x004e3841..0x004e3848`: kind != 5 skips the owner-list loop, confirming open Task 40.
- `0x004e3a35..0x004e3aa9`: at most five nonzero IDs; dependent kind 13; matching master ID; slot write at `0x004e3aa3`. The Rust generation guard is an intentional additional safety contract.
- `0x004e3ab0..0x004e3b21`: kind-13 dependent copies packet `+0x72` into master ID and resolves/writes its slot, supporting the distinct dependent-side refresh path.

For these ranges file offset = VA - `0x00400000`. Confidence: binary instructions and test results **observed**; Rust reference-policy correctness **derived** from the explicit task invariant and writer/reader audit. No target execution or broad binary-absence claim was needed.

```powershell
Get-FileHash C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe -Algorithm SHA256
objdump -d -M intel --start-address=0x004e3832 --stop-address=0x004e384e C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
objdump -d -M intel --start-address=0x004e3a35 --stop-address=0x004e3ab0 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
objdump -d -M intel --start-address=0x004e3ab0 --stop-address=0x004e3b24 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
```

## Mandatory Finding Triage

| ID / candidate | Verdict | Evidence | Disposition | Execution order |
| :--- | :--- | :--- | :--- | :--- |
| Review 33 H1 / stale-generation overwrite | Valid original finding; remediated | Current original-H1 probe passes; guard-removal mutation fails new regression | [Task 37](Task-11-06-37.md) `[x]` | Complete |
| Review 33 M3 / Medium, non-Player owner list | Valid; existing open issue | Canonical Player gate above; current independent packet probe returns raw `0x8` | Existing [Task 40](Task-11-06-40.md); no duplicate | Next, after user approval |
| Candidate: dependent-side refresh rebinds reused ID | Invalid as a new defect | Task 37 Required Behavior 3 explicitly permits this authoritative refresh; matrix verifies recovery | Rejected; no task | None |
| D1 / legacy versus Rust comment provenance | Valid; Fixed in-review | Binary slot-write path versus `sync.rs` guard | Corrected `sync.rs` comments; no task | Done |
| D2 / reference lifecycle comments | Valid; Fixed in-review | Removal retains `Some(old_key)`; owner-list guard preserves it | Corrected `entity.rs` comments; no task | Done |
| D3 / completion navigation and counts | Valid; Fixed in-review | Task 37 completed document and validated fix versus planned index row | Corrected indexes/current Task 33 status and H1 disposition; no task | Done |

Continue existing tasks in order **40 -> 38 -> 39 -> 34 -> 35 -> 36**, with approval/review after each. No new High/Medium/Low implementation finding was validated, so no new task or Low batch is opened. Application wiring remains the explicit Task 07 public-library consumer exception.
