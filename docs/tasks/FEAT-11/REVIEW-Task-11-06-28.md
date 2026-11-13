# Task 11-06-28 Fix Review — 2026-11-13

Review target: `a88f365`; current checkout: `a6b3cd7`, including the subsequent Task 29 FSM rename. The dated review verdict is recorded once in [Task 28's execution log](Task-11-06-28.md#fix-review--2026-11-13).

## Findings

### M1 — Medium: follow-on FSM rename prevents unit-test compilation

`crates/jx2-world/src/action_duration.rs:307..310` still refers to `NpcDoing::Skill`, `Magic` and `Sit`. Task 29 removed those variants but did not edit this file, despite claiming to update its budget test. World tests, workspace tests and all-target clippy independently reproduce three E0599 errors (exit 101). The relation integration target passes because it does not compile the library's `#[cfg(test)]` module.

Merely renaming the removed states would be wrong: Death and Corpse no longer share Attack1. The test also still expects seven prepared states, whereas the current mapping has five. [Task 30](Task-11-06-30.md) specifies the complete state list, observable duration assertions and negative controls. This regression comes from `a6b3cd7`, not Task 28's cleanup, but blocks verification of the current fix stack. This review is not a complete audit of Task 29 gameplay behavior.

### L1 — Low: the required condition-focused category rename is unfinished

The enum, adapter arm and integration assertion still use `Doing5Or6Neutralized` rather than `Kind6TargetDoing5Or6`. Both Task 28 §3.1 and §3.6 specify the latter. AC-2 and the execution log incorrectly claim the former was required and the replacement snippet was a typo. The remaining name retains a neutralization claim that the cleanup was meant to remove. No raw-return regression was found. [Task 31](Task-11-06-31.md) specifies the three-occurrence rename and verification.

### D1 — Documentation/comment-only corrections

Fixed in-review: corrected AC-2's unsupported naming exception; recorded the execution-log correction without deleting history; updated relation comments that still said FSM names needed allocation after Task 29; updated duration comments naming removed states. Added tracked TODO anchors for M1/L1 without implementing either fix. Task 29's current status/AC-6 now reflect the reproduced build failure; its earlier test report remains historical, not current validation evidence.

## Binary and Code Validation

Canonical executable: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`, 19,681,280 bytes; independently verified SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`. This is the private-server repack, not proof of official VNG rules.

Read-only GNU objdump re-disassembly confirmed:

- `0x00493450..0x00493520`: self precedes viewer doing-5/6 early return, which precedes the kind-6 gate.
- `0x00493edd..0x00494100`: conditional peace block returns 1/0x20/8; kind-6 target-doing gate returns 0x10/0x40; other raw-0x10 and raw-8 sites support conservative naming.
- `0x004a151b..0x004a1567`: both paint branches use action 0xa; the latter sets ratio 1.0.
- `0x004a3f30..0x004a3fe4`, `0x0049ee20..0x0049ee75`, `0x004a6ca0..0x004a6ced`: command 9 sets doing 6, guards reject external commands in 6, and internal timer completion calls OnStand.
- `0x004e4a29..0x004e4aa4`: alive-bit mismatch sends command 9 from dead states or command 8 from live states, consistent with the bounded Step G verdict.

Reproduce each range with `objdump -d -M intel --start-address=<start> --stop-address=<end> C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`; hash with `Get-FileHash <path> -Algorithm SHA256`. Confidence: observed static control flow; Rust gate equivalence is derived. No new resource extraction or server execution was performed; action-table translation/server details in RE-FINDINGS §9.3 remain prior research rather than newly observed runtime evidence.

Inspected the complete Task 28 code diff and current exports, evaluator, adapter and tests. Removed constants, HostileBase, constant-false guard, old names and dead tuple are absent. The evaluator's conditions, order and numeric constants are unchanged by Task 28. Existing public-library wiring exception for Task 07 remains explicit; no running-client relation caller is claimed. No new state was introduced. Parent relation unknowns remain owned by Task 05.

## Verification

| Check at `a6b3cd7` | Result |
| :--- | :--- |
| `cargo test -p jx2-world --test world_relation_tests` | 5 passed |
| `cargo test -p jx2-world` | Compilation fails, E0599 x3, M1 |
| `cargo test --workspace` | Compilation fails, E0599 x3, M1; no workspace pass claim |
| `cargo clippy -p jx2-world --all-targets -- -D warnings` | Compilation fails, E0599 x3, M1 |
| `cargo fmt -p jx2-world -- --check` | Pass |

## Mandatory Triage

| ID | Severity / Validity | Evidence | Allocation / Recommended Order |
| :--- | :--- | :--- | :--- |
| M1 | Medium / Valid | Removed variants and stale seven-state expectation; three independently invoked build checks fail at the reviewed revision | [Task 30](Task-11-06-30.md), first; remediated by `da3192b`, accepted in its dated fix review on 2026-11-13 |
| L1 | Low / Valid | Three residual code occurrences contradict §3.1/§3.6; canonical raw-0x10 sites re-disassembled | [Task 31](Task-11-06-31.md), single Low batch, second; remediated by `e7fef53`, accepted in its dated fix review on 2026-11-13 |
| D1 | Documentation / Valid | Naming-exception claim contradicts task; stale FSM prose contradicts current enum | Fixed in-review; no task |
| Step G's previously reported HIGH FSM issue | Existing tracked issue; no duplicate allocation | Task 29 owns the implementation; current build regression is M1 | Existing [Task 29](Task-11-06-29.md), reopened for build validation; broader gameplay audit remains separate |

Execute **30 -> 31 -> re-review 28/05**, sequentially with project approval gates. No implementation fix or merge was performed. Current totals: FEAT-11 **56/45/3/8**, project **171/117/4/50** (total/completed/in-progress/planned).
