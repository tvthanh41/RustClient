# Task Review Process

How the output of **one completed task** is reviewed. **Read this document
only when your job is to review a task's output.**

- Reviewing a whole feature instead? Use
  [`04_FEATURE_REVIEW_PROCESS.md`](04_FEATURE_REVIEW_PROCESS.md).
- Implementing a task? Use
  [`02_TASK_EXECUTION_FRAMEWORK.md`](02_TASK_EXECUTION_FRAMEWORK.md).
- Executing a research task? Use
  [`06_RESEARCH_TASK_FRAMEWORK.md`](06_RESEARCH_TASK_FRAMEWORK.md).

---

## 1. Core Directive — No Standalone Review Documents

A task review never creates a review report file.

- **Zero code/test defects:** record the pass as one dated line in the
  reviewed task's `Log`, and stop.
- **Defects found:** each valid finding becomes a remediation task,
  created per [`05_TASK_CREATION.md`](05_TASK_CREATION.md) and allocated
  per [`02_TASK_EXECUTION_FRAMEWORK.md`](02_TASK_EXECUTION_FRAMEWORK.md)
  section 6. Log the opened task IDs as one dated line in the reviewed
  task's `Log`.

## 2. What to Check

Read only: the task document, its diff/commits, the code and tests it
touched, and the evidence files the task cites.

1. **Done-when truth & scoped test policy:** every box in the task's
   `Done when` is actually satisfied — inspect the code, diff, and
   recorded verification results rather than trusting ticks blindly.
   Verify **scope completeness** per
   [`ENGINEERING_QUALITY_GATE.md`](ENGINEERING_QUALITY_GATE.md) §8:
   every modified crate/module, every sibling test target exercising a
   touched module/symbol, and any downstream crate affected by a public
   API change was tested and linted. **Do not run
   `cargo test --workspace` during task review:** the task must have
   already run and passed its affected-scope tests before entering
   review; only run a targeted test
   (`cargo test -p <crate> --test <target> <filter>`) if a specific
   suspect behavior or an omitted affected target requires spot-checking.
2. **Binary fidelity:** the changed behavior matches the cited evidence
   (VA ranges, widths, ordering). Spot-check at least one claim against
   the evidence file or the binary.
3. **The five DoD questions** (owner:
   [`ENGINEERING_QUALITY_GATE.md`](ENGINEERING_QUALITY_GATE.md)
   section 2): production caller exists, test sits at the seam the bug
   lives at, assertions check observable outcomes, no written-but-unread
   state, doc comments match the code.
4. **Guardrail compliance:** nothing in `Do NOT touch` was modified; no
   out-of-scope refactor slipped in.
5. **Bug-locking tests:** no test asserts the old, unfaithful behavior.

## 3. Triage of Findings

| Outcome | Action |
| :--- | :--- |
| Valid code/test finding | Create one remediation task per finding (Low findings from one review: one batch task). Allocation and naming: [`02_TASK_EXECUTION_FRAMEWORK.md`](02_TASK_EXECUTION_FRAMEWORK.md) section 6; format: [`05_TASK_CREATION.md`](05_TASK_CREATION.md). |
| Doc/comment-only finding | Fix it immediately in the review commit. Never open a task for it. Log it in the parent task's `Log`. |
| Invalid / rejected | No task. Record a 1-line counter-evidence note (VA range or code proof) in the reviewed task's `Log`. |
| Open unknown (`U-n`) | Stays owned by the task that needs the answer; record it in that task's STOP conditions or the relevant evidence file. Never a standalone task. |
| New binary evidence discovered | Write it to [`docs/evidence/`](evidence/) (new file or dated addendum), then let the remediation task link it. Never paste it into the task or a review note. |

**Zero verdict retelling:** a remediation task names its Finding ID and
links the evidence; it must not paste this review's verdicts or sibling
findings into its document.

## 4. Closure

- A finding is **remediated** only when its remediation task is marked
  `[x] Completed` in the feature `INDEX.md`, with its `Done when` boxes
  verified by a task review and all gates green.
- While remediation is pending, the reviewed parent task keeps its
  Completed status; the open remediation tasks are visible in the
  `INDEX.md` — the parent document is not edited to narrate them.
