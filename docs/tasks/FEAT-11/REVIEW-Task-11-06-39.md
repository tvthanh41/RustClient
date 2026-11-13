# Review: Task 11-06-39 — Skill-Gated Kind-14 Packet Identity

Date: 2026-11-13. Reviewed commit: `0cd5faf5a7615f1aac0347f76d552f314ac9844d` against `57cbf41`. Scope: complete diff, skill-table parsing/loading, `0x7e` gate and known/new branches, every master/linked writer and relation reader, stale generations, existing regression tests, and required fixture behavior. The dated fix-review verdict is recorded once in [Task 39's execution log](Task-11-06-39.md#execution-log).

## Findings

### M1 — Medium: Known kind-7/13 updates leave the previous master active

At `sync.rs:1007`, accepted `0x7e` packets assign only `entity.linked`. The known-ID branch correctly retains the entity's existing kind, but kind-7/13 relation evaluation consumes `entity.master`. The two references therefore disagree after a re-owner packet. This is a remaining branch of the original packet-identity work, not a request to duplicate kind-14 ownership globally.

Reproduction through packet handlers:

1. Load the independently verified minimal skill table `ID\tType\tMaxLevel\n1\t-1\t1\n`.
2. Send complete `0x24` fixtures creating Players 1001 and 1002, then entity 2001 of kind 7 or 13 with master 1001. Initially 2001 -> 1001 returns raw `0x80000`.
3. Encode/decode a complete `0x7e` for 2001: position `(160,224)`, life 75, dir 11, `related_id=1002`, skill ID 1, level 1, final auxiliary byte 0.
4. Observed: kind stays 7/13; linked names 1002, master still names 1001; 2001 -> 1002 is `ConservativeUnknown`, and 2001 -> 1001 incorrectly remains raw `0x80000`.
5. In a fresh kind-13 setup, accepted `related_id=0` still leaves the old direct-owner raw `0x80000`, rather than clearing ownership and becoming conservative.

The canonical known-ID jump enters common writes to **both** legacy owner pairs, and both kind-7/13 consumers are independently visible in the relation routine. Three diagnostic assertions fail on current code. Live traffic frequency for known non-kind-14 targets was not measured. Allocate [Task 41](Task-11-06-41.md), with narrow handler instructions, rejected-gate cases, both viewer and Pet-target outcomes, and generation-refresh tests.

### L1 — Low: Missing required real assets silently produce a green test

`world_relation_tests.rs:1534` wraps the real-skill fixture in `if client_dir.exists()`. Setting `JX2_CLIENT_DIR` to a nonexistent path still passes `kind14_skill_gate_matches_canonical_skills_txt` with exit 0, without calling the production VFS loader. Synthetic assertions alone cannot verify the required real fixture; parent Task 11-06 AC-6 explicitly rejects skipped fixtures as acceptance evidence.

Reproduce in a fresh PowerShell process:

```powershell
$env:JX2_CLIENT_DIR = 'D:\Games\Volam\RustClient\__missing_review_assets__'
cargo test -p jx2-world --test world_relation_tests kind14_skill_gate_matches_canonical_skills_txt -- --exact --nocapture
```

The review used the nonexistent `%TEMP%/rustclient-task-11-06-39-review/missing-assets` path and observed the same exit-0 result. Normal checks separately used the available allowed assets. Allocate this review's single Low batch, [Task 42](Task-11-06-42.md), to require a clear missing-path failure and accepted/rejected real-fixture packet outcomes. No new binary claim is involved.

### Existing issue: Task 40 remains open

Review 33 M3 still reproduces: kind-13 dependent 2002 names missing master 1001; kind-13 target 1002 exists; a kind-0 1001 packet lists 2002. Dependent -> target becomes raw `0x8`, instead of remaining conservative. The final `apply_npc_normal` repair loop still lacks the binary's Player-only guard. [Task 40](Task-11-06-40.md) already owns the precise fix and regression matrix; no duplicate is created.

## Verified Behavior and Wiring

| Seam | Evidence / result |
| :--- | :--- |
| Real VFS -> skill prerequisite | `WorldState::from_vfs` calls `SkillTable::from_vfs`; the actual allowed client asset test passes with skills loaded. `WorldState::new` intentionally starts with an empty table; no implicit successful gate. |
| Skill table -> handler | Parser validates ID and signed `Type % 100`, with default MaxLevel 20 and MaxExpandLevel falling back to MaxLevel. `handle_packet` -> `on_npc_med_sync` checks ID/level before any world mutation. Binary validation and non-life-skill lookup bounds agree for the verified fixture. |
| New `0x7e` -> relation | Accepted packets create kind 14, store the resolved generational linked identity, and return owner raw `0x80000`; camp-zero substitution returns raw `0x4`. Existing literal target exits `0x1` and `0x40000` remain covered. |
| Rejected gate | Existing repository tests prove no rejected creation and unchanged known-entity position/link. The supplementary generation probe proves rejected updates cannot capture a reused owner generation. |
| Owner removal/reuse | Captured stale key remains conservative until an accepted authoritative dependent `0x7e` refreshes it. Supplementary kind-14 test passes this two-sided behavior; ordinary owner arrival is not sufficient. |
| Known entity | Kind is preserved and position/life/dir/link update. Existing kind-14 case passes. Known kinds 7/13 expose M1 because their reader uses master. |
| State ownership | One local resolved `LinkedEntityRef` per accepted packet; no new kind-14 master mirror is required. Stored `SkillDef.id`, `skill_type`, and `max_level` are inspection metadata; parsing consumes local values and the packet gate consumes stored `max_expand_level`. |
| Production boundary | Relation evaluation remains the explicit public library API for Task 11-06-07 (`build_overhead`); application assembly remains Task 11-07. These existing integration owners are not new findings. |

Writer/read scan: `rg -n '\.(master|linked)|SkillTable|WorldState::(new|from_vfs)|is_valid_skill_level' crates --glob '*.rs'`. Reviewed `sync.rs` normal-sync and medium-sync branches, world removal/reset and ID lookup, and relation viewer/target substitution. Skill virtual-load continuation was also checked to ensure the verified input was not justified solely by the Rust predicate.

## Canonical Binary Evidence

Input: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`; size `19,681,280`; freshly verified SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`. This is the approved private-server repack, not proof of official VNG behavior. REA skill / `inspect_with_objdump` section-layout Evidence: `ev_ca83732577de2fbb32d96004257aff27a3515d7b313e23254b28b33261f28752`; artifact unchanged. No persistent native session was opened.

Reproduce the hash with `Get-FileHash <canonical-path> -Algorithm SHA256`. Re-disassemble each range with:

```powershell
objdump -d -M intel --start-address=<start> --stop-address=<exclusive-end> C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
```

| Start / exclusive end | Fresh instruction evidence |
| :--- | :--- |
| `0x004e5640 / 0x004e5b50` | Complete handler: owner lookup before Add; skill `u16 +0x11` and level `u8 +0x13`; null gate at `0x004e56f1..0x004e56f7`; known-ID jump at `0x004e5722..0x004e5726`; kind-14 Add argument `0x004e579a`; common identity writes below. |
| `0x004e58fb / 0x004e5956` | `related_id +0x0d` -> linked ID `+0x33e0` at `0x004e5904` and master ID `+0xb8` at `0x004e5913`; resolved slot -> `+0x33e4` and `+0xb4` at `0x004e5925/0x004e5931`; missing-owner branch zeros both slots at `0x004e593f/0x004e594c`. |
| `0x00493604 / 0x00493820` | Kind-13 and kind-7 viewers compare master ID `+0xb8` and slot `+0xb4` against a Player; both direct-owner branches jump to raw `0x80000`. They do not consume the linked pair. |
| `0x004940e7 / 0x004940f7` | Direct-owner return loads literal `0x80000`; unmatched identity legacy return is 1, deliberately conservative in the approved Rust contract. |
| `0x0046c010 / 0x0046ca68` | Skill table load and row acceptance: ID `(0,65536)`, signed remainder Type `(-2,51)`, MaxLevel/MaxExpandLevel defaults, accepted ID -> internal row map. Strings confirmed at `0x00866410/14/38/44`. |
| `0x0046ce80 / 0x0046d28d` | Non-life-skill gate calls ID lookup `0x004225a0`, rejects missing ID, rejects level <= 0 or above stored expansion, then loads/returns skill. |
| `0x004225a0 / 0x004225f7` | ID map lookup returns mapped accepted row or -1. |
| `0x00593450 / 0x00593584`, `0x0059ce20 / 0x0059ce8d` | Constructor writes vtable `0x00885134`; `+0x10` entry at `0x00885144` is `0x0059ce20`. That skill-load wrapper returns 1 after initialization, supporting the minimal loaded ID/level fixture; no guessed external success flag. |
| `0x004e3832 / 0x004e384e` | Kind != 5 jumps past the owner-list loop; confirms existing Task 40. |

For these VAs, file offset = VA - `0x00400000`, confirmed by section layout. Confidence: bytes/instructions, hash, call arguments and diagnostic outputs **observed**; mapping to Rust identity/gate behavior **derived**. No live game/server execution, global absence claim, or official-client equivalence claim was made.

## Verification and Limits

| Check | Result |
| :--- | :--- |
| `cargo test -p jx2-world` | 118 passed, 0 failed, including 12 relation tests and real assets |
| `cargo test --workspace` | 1,002 passed, 0 failed, 3 ignored |
| `cargo clippy -p jx2-world --all-targets -- -D warnings` | Exit 0 |
| `cargo fmt -p jx2-world -- --check` | Exit 0 |
| `review_7e_known_kind7_refresh`, `review_7e_known_kind13_refresh` | Expected failures: replacement owner unknown; old owner still raw `0x80000` |
| `review_7e_known_kind13_clears_master` | Expected failure: zero ID leaves old owner raw `0x80000` |
| `review_7e_kind14_authoritative_refresh_and_gate` | Passed: rejected refresh preserves stale generation; accepted refresh binds replacement generation |
| Existing Review 33 M3 probe | Expected failure: actual raw `0x8`; Task 40 still open |
| Required real-skill test with missing assets override | Exit 0 / passed in 0.00s; demonstrates L1 |

Diagnostic sources/build script/logs: `%TEMP%/rustclient-task-11-06-39-review/` contains `probes.rs`, `harness.rs`, `run.ps1`, `7e.log`, `existing-m3.log`, `missing-assets.log`, and focused `handler.asm`, `skill-init.asm`, `skill-get.asm`, `relation-master.asm`. The harness copies current integration helpers, adds independent probes, and reuses Review 33's existing M3 probe. It is compiled using `rustc --test --edition=2021` with exact dependency/native paths from `%TEMP%/task39-cargo-artifacts.jsonl`. A temporary harness type mismatch was corrected before running; only successfully compiled results above are counted. The expected diagnostic failures are separate from the green repository suites. Repository test behavior and production behavior were not changed by this review.

Crate/workspace/clippy logs: `%TEMP%/task39-review-world.log`, `task39-review-workspace.log`, `task39-review-clippy.log`. Verification covers CPU packet/world/relation seams; no live visual or server parity is claimed.

## Mandatory Finding Triage

| ID / severity | Verdict | Binary/code evidence | Task / disposition | Execution order |
| :--- | :--- | :--- | :--- | :--- |
| M1 / Medium | Valid original finding; remediated | Original common binary writes and failing packet/relation assertions; [fix verification](REVIEW-Task-11-06-40.md) | [Task 41](Task-11-06-41.md) `[x]` | Complete |
| L1 / Low | Valid | Missing-path override still passes required real-fixture test | Single Low batch [Task 42](Task-11-06-42.md) `[ ]` | After 41 |
| Review 33 M3 / existing Medium | Valid original finding; remediated | Original Player-kind guard and failing raw `0x8` probe; [fix verification](REVIEW-Task-11-06-40.md) | Existing [Task 40](Task-11-06-40.md) `[x]`; no duplicate | Complete |
| Review 33 M2 / original packet producer | Valid original finding; main kind-14 path and residual M1 implemented | Real/verified minimal skill input, new kind-14 raw `0x80000`, accepted/rejected gate and generation tests; [Task 41 verification](REVIEW-Task-11-06-40.md) | [Task 39](Task-11-06-39.md) `[x]`; [41](Task-11-06-41.md) `[x]`; only fixture follow-up [42](Task-11-06-42.md) remains open | Task 42 next |
| Candidate: same-ID owner replacement must never bind after accepted `0x7e` | Invalid | Authoritative dependent refresh is explicitly allowed; supplemental two-sided test passes | Rejected; no task | None |
| Candidate: all kind-14 packets must duplicate `master` storage | Invalid under approved scope | Kind-14 relation reader uses `linked`; original task requires a mirror only for another proven consumer (M1 supplies that consumer for kinds 7/13) | Rejected; no generic mirror task | None |
| D1 / metadata and wiring documentation | Valid; Fixed in-review | Stored metadata fields are inspection-only; missing formal wiring table/AC mapping filled from actual callers/tests | Corrected Task 39 DoD and added wiring/evidence mapping; no task | Done |
| D2 / stale navigation | Valid; Fixed in-review | Task 39 done in task doc but still planned in feature index | Corrected current statuses/counts, parent navigation, Review 33 disposition; no task | Done |

Recommended order: **40 -> 41 -> 42 -> 34 -> 35 -> 36**, with approval/review after each task. Source TODO anchors name 41/42. No remediation code was implemented. Frozen `RE-FINDINGS.md` was not edited.

Current navigation correction, 2026-11-13: the findings, reproductions and order above describe this review's original baseline. Tasks 40/41 are now completed and verified in the [combined fix review](REVIEW-Task-11-06-40.md); only Task 42 remains open from this review. The source now retains the Task 42 TODO; remaining order **42 -> 34 -> 35 -> 36**.
