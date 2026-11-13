# Review: Task 11-06-38 — Kind-4 Packet Identity

Date: 2026-11-13. Reviewed commit: `bef40f91f2c94bd5d6c7391dc868d4241ebfda2b` against `c1a4628`. Scope: complete diff, packet decoding and creation, all identity writers/readers, duplicate packets, removal/reuse, template/provisional initialization, region occupancy, and relation precedence. The dated fix-review verdict is recorded in [Task 38's execution log](Task-11-06-38.md#execution-log).

## Findings

No new behavioral defect was validated in Task 38. The original Review 33 M1 reproduction now returns raw `0x80000` through the packet/world/relation path. Both template-backed and provisional creation force kind 4 before region registration, and the first little-endian DWORD of `state_raw` supplies the existing authoritative `linked` reference. No second identity cache was added.

Known-ID `0x40` packets skip kind, position, and linked-reference writes, while updating life and duration. Missing owners stay unresolved; later owner arrival does not bind a create-only kind-4 link. Removed/reused owners and repeated `0x40` packets cannot replace the captured generation. Target-side stale lookups also remain conservative.

**Existing Medium M3 remains open in [Task 40](Task-11-06-40.md).** Its independent packet probe still returns raw `0x8`: unresolved kind-13 2002 names master 1001; kind-13 target 1002 exists; kind-0 1001 arrives listing 2002; evaluate 2002 -> 1002. The expected Rust safety result is `ConservativeUnknown`, because non-Player packets must not perform Player owner-list repair. Task 40 already has the exact reproduction, narrow implementation instructions, positive/negative matrix, and acceptance criteria; no duplicate task is allocated.

**Existing Medium M2 remains with [Task 39](Task-11-06-39.md), Valid with caveat U-R33-1.** `on_npc_med_sync` still ignores `related_id` and does not create/link kind 14. Canonical identity writes are behind a skill-data prerequisite. This review rechecked the producer instructions and current handler, but does not establish an accepted skill fixture or claim that an arbitrary `word_param=1` packet reaches those writes. Task 39 owns that investigation before implementation; Task 38 does not close it.

## Documentation Corrections Fixed In-review

- **D1:** The relation module still called the repeated viewer-doing gate unmodeled, although `evaluate_verified_prefix_with_lookup` implements it. Corrected the comment. Task 39's traceability also incorrectly described all current linked writers as kind-7-only; corrected it to include kind-4 `0x40` while retaining the missing kind-14 producer.
- **D2:** Task 38's document was completed but its feature-index row and aggregate counts were stale. Corrected those, Task 33's current remediation status, and Review 33 M1's task disposition. Historical research and execution evidence remain unchanged.
- **D3:** Added the formal wiring inventory and explicit AC-to-test mapping to Task 38 using the already implemented callers and tests. No new API or test behavior was introduced.

No production behavior or repository test was changed by this review.

## Evidence and Verification

### Wiring and lifecycle audit

| Seam | Observed behavior |
| :--- | :--- |
| `ProtocolDispatcher::decode_s2c` -> `handle_packet` -> `on_npc_sync_without_pos` | New tests construct raw 25-byte `0x40` frames; owner bytes are independently placed at wire `+0x11`. |
| Template creation | `spawn_from_setting_idx_with_kind(..., Some(NpcKind::Monster))` uses effective kind 4 before `spawn_entity`, retaining template name/resource/series/level and NPC speed policy. The public wrapper delegates with no override. |
| Provisional creation | `spawn_provisional(..., NpcKind::Monster)` supplies kind 4 before `spawn_entity`; other packet producers retain Unknown. |
| Creation -> region | `spawn_entity` calls `KRegion::add_entity` with the effective kind; both spawn paths register one 3x3 monster footprint. Duplicate packets do not increment it; removal clears it. This is a Rust assembly-seam observation, not a new legacy classification claim. |
| `linked` writer -> relation reader | Create-only `+0x11` ID plus a nonzero live ID lookup; `matches_linked_ref` and `resolve_linked_ref` require the captured generation and matching ID. No ID-only fallback. |
| Owner removal/reuse | Removal deletes the owner and ID mapping while retaining surviving dependents' stale keys. `sync_world` clears entities and ID mappings together. |
| Known-ID branch | Preserves identity for an existing kind 4 and an existing kind 7; life/duration still change. Repeating a packet after owner reuse does not refresh the stale link. |

Writer/read scan: `rg -n '\.(master|linked)|spawn_provisional|spawn_from_setting_idx_with_kind' crates/jx2-world/src`; region seam: `world.rs::spawn_entity`, `remove_entity`, `relink_entities`, and `region.rs::add_entity/remove_entity`. Existing owner-list generation protection remains intact; its missing Player-only gate is Task 40.

### Tests and diagnostic probes

| Check | Result |
| :--- | :--- |
| `cargo test -p jx2-world --test world_relation_tests` | 10 passed |
| `cargo test -p jx2-world` | 116 passed, 0 failed |
| `cargo test --workspace` | 1,000 passed, 0 failed, 3 ignored |
| `cargo clippy -p jx2-world --all-targets -- -D warnings` | Exit 0 |
| `cargo fmt -p jx2-world -- --check` | Exit 0 |
| Original Review 33 M1 probe against current library | Passed: packet-driven owner raw `0x80000` |
| `review_kind4_region_registration_and_cleanup` | Passed: template kind Player and missing-template paths both register/clear the 3x3 footprint; duplicate preserves counts |
| `review_kind4_stale_target_and_duplicate_cannot_rebind` | Passed: reused owner's list and duplicate `0x40` preserve old generation; stale viewer and target outcomes remain unknown |
| `review_known_non_kind4_packet_preserves_identity` | Passed: known kind 7 keeps kind/master/position/link and owner raw `0x80000`, while life/duration update |
| Isolated missing-key mutation | Expected failures: the Task 38 regression rejects `{1001,None}`; original M1 observable outcome becomes unknown instead of raw `0x80000` |
| Existing Review 33 M3 probe | Expected failure: actual raw `0x8`; confirms open Task 40 |

The expected diagnostic failures are separate from the passing repository suite. Diagnostics were compiled with `rustc --test --edition=2021` against exact current rlibs/native search paths from `cargo test -p jx2-world --test world_relation_tests --no-run --message-format=json` (`%TEMP%/task38-cargo-artifacts.jsonl`). Sources, build script and logs are in `%TEMP%/rustclient-task-11-06-38-review/`: `probes.rs`, `harness.rs`, `run.ps1`, `kind4.log`, `known.log`, `original-m1.log`, `existing-m3.log`, `mutation.log`, and `mutation-outcome.log`. The harness reuses Review 33's original probes and current integration helpers. The mutation changes only the temporary source copy's unique `key: linked_key` assignment to `key: None`; repository implementation remains unchanged. The temporary mutant emits an expected unused-variable warning and is not the clippy target.

Crate/workspace/clippy logs: `%TEMP%/task38-review-world.log`, `task38-review-workspace.log`, `task38-review-clippy.log`. Observable literal raw results, known-packet position/lifetime behavior, both creation paths and existing generation tests are covered. No live game/server run was performed; template seam probes use synthetic fixtures. Application composition remains the explicit Task 07 public-library consumer exception.

### Canonical binary revalidation

Canonical input: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`; size `19,681,280`; freshly verified SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`. Private-server repack, not evidence of official VNG rules. REA `inspect_with_objdump` section-layout Evidence: `ev_b60246779ce0be25d3d9fe7fbe5ce474ba8287d78e6c347abf4ab427ef90339d`; artifact unchanged. Focused GNU objdump re-disassembly establishes:

| Range / VA | Revalidated instruction facts |
| :--- | :--- |
| `0x004e54f0..0x004e563f` | Existing lookup branches at `0x004e5569/0x004e556d` to `0x004e55f9`, skipping create-only identity writes. New Add receives kind 4 at `0x004e5573`. Packet DWORD `+0x11` is stored in linked ID at `0x004e55c0`; lookup `0x004ef770` supplies linked slot at `0x004e55e4`. |
| `0x0049354f..0x004935ff` | Kind-4/14 viewer compares both owner ID and slot for direct Player owner return; otherwise resolves linked slot and verifies ID before substitution. |
| `0x0049381f..0x00493924` | Kind-4 target resolves its linked slot and verifies ID; repeated self, viewer-doing and kind-6 gates follow substitution. |
| `0x00494061..0x004940f6` | Terminal raw words include `0x8` for resolved viewer kind 0..4 against kind 13 and direct-owner `0x80000` at `0x004940e7`. Missing-identity raw `1` in legacy is deliberately conservative unknown in Rust per the approved contract. |
| `0x004e3832..0x004e384d`, `0x004e3a35..0x004e3aaf` | Kind != 5 skips the entire owner-list loop; its missing Rust guard remains Task 40. |
| `0x004e5640..0x004e56fb`, `0x004e579a..0x004e57cf`, `0x004e58fb..0x004e5955` | Kind-14 producer reads related ID `+0x0d`, gates on the `0x0046ce80` lookup/null result, passes kind 14 to Add, and writes related identity/slot. Accepted prerequisite fixture remains U-R33-1 / Task 39. |

Reproduce with `Get-FileHash <canonical-path> -Algorithm SHA256`, then `objdump -d -M intel --start-address=<range-start> --stop-address=<exclusive-end> <canonical-path>` for each row (exclusive end is the listed inclusive end plus one). For these ranges file offset = VA - `0x00400000`. Confidence: instructions, field widths, branch destinations and probe results **observed**; mapping those instructions to the Rust packet-to-relation contract **derived**; kind-14 accepted skill fixture **unknown**. No target execution or global absence claim was needed.

## Mandatory Finding Triage

| ID / candidate | Verdict | Binary/code evidence | Disposition | Recommended order |
| :--- | :--- | :--- | :--- | :--- |
| Review 33 M1 / missing kind-4 packet producer | Valid original finding; remediated | Original packet probe now raw `0x80000`; two-path regression and isolated missing-key mutation | [Task 38](Task-11-06-38.md) `[x]` | Complete |
| Review 33 M3 / Medium, non-Player owner-list repair | Valid; existing open issue | Fresh Player-only gate disassembly; independent probe still returns raw `0x8` | Existing [Task 40](Task-11-06-40.md); no duplicate | Next |
| Review 33 M2 / Medium, kind-14 packet producer | Valid with caveat U-R33-1 | Current `on_npc_med_sync` ignores related ID; rechecked guarded canonical producer | Existing [Task 39](Task-11-06-39.md), including accepted prerequisite fixture | After 40 |
| Candidate: duplicate `0x40` should replace owner or force kind 4 | Invalid | Canonical known-ID jump skips those writes; diagnostic kind-7 and stale-generation cases preserve identity | Rejected; no task | None |
| Candidate: late owner arrival must bind kind-4 `None` | Invalid under current contract | Canonical `0x40` resolves at creation; Task 38 requires conservative missing identity; owner-list repair handles kind 13 only | Rejected; no task | None |
| D1 / stale comments and Task 39 writer description | Valid; Fixed in-review | Lookup evaluator implements repeated gate; kind-4 writer now exists | Corrected `relation.rs` comment and Task 39 traceability; no task | Done |
| D2 / stale completion navigation and counts | Valid; Fixed in-review | Completed Task 38 document and verified fix versus planned index row | Corrected feature/master counts and current Task 33 / Review 33 disposition; no task | Done |
| D3 / missing formal wiring table and explicit AC test mapping | Valid; Fixed in-review | Existing production helper callers and named tests identified above | Added Task 38 documentation only; no task | Done |

Remaining order: **40 -> 39 -> 34 -> 35 -> 36**, with approval/review after each implementation. There is no new High/Medium/Low implementation finding, so no new task or Low batch is opened. Frozen `RE-FINDINGS.md` was not edited.
