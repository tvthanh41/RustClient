# Task Review Process

How the output of **one completed task** is reviewed. **Read this document
only when your job is to review a task's output.**

**Review against the task document only.** Task documents are already
secured by the task-doc review process
([auto-task-doc-reviewer](../.agents/skills/auto-task-doc-reviewer/SKILL.md)),
which verifies requirements, live code anchors, evidence fidelity, and
scoped checks before execution. The reviewer reviews the task document
and the worker's output against it — no need to touch anything else
(evidence files, binaries, feature docs, or other process documents). As
long as the worker followed the task document requirements, mark the
review **`PASSED`**.

- Reviewing a whole feature instead? Use
  [`04_FEATURE_REVIEW_PROCESS.md`](04_FEATURE_REVIEW_PROCESS.md).
- Implementing a task? Use
  [`02_TASK_EXECUTION_FRAMEWORK.md`](02_TASK_EXECUTION_FRAMEWORK.md).
- Executing a research task? Use
  [`06_RESEARCH_TASK_FRAMEWORK.md`](06_RESEARCH_TASK_FRAMEWORK.md).

---

## 1. Core Directive — No Standalone Review Documents

A task review never creates a review report file.

- **Worker followed the task doc → `PASSED`:** record one dated `PASSED`
  line in the reviewed task's `Log`, and stop.
- **Worker deviated from the task doc:** each valid finding becomes a
  remediation task, created per [`05_TASK_CREATION.md`](05_TASK_CREATION.md)
  and allocated per
  [`02_TASK_EXECUTION_FRAMEWORK.md`](02_TASK_EXECUTION_FRAMEWORK.md)
  section 6. Log the opened task IDs as one dated line in the reviewed
  task's `Log`.

## 2. What to Check

Read only the task document, its diff/commits, and the code and tests it
touched. The task document is the sole review checklist; do not re-audit
evidence files, binaries, feature docs, or
[`ENGINEERING_QUALITY_GATE.md`](ENGINEERING_QUALITY_GATE.md) — those were
already enforced when the task document was hardened.

Mark the review **`PASSED`** when the worker followed the task document
requirements:

1. **Steps followed:** the diff implements the task document's `Steps` in
   order and matches its specified behavior — nothing missing or altered.
2. **STOP conditions & `Do NOT touch` honored:** nothing in `Do NOT touch`
   was modified; no out-of-scope refactor slipped in; any triggered STOP
   condition was reported instead of guessed.
3. **`Done when` satisfied:** every box in the task's `Done when` is true,
   confirmed from the diff/code/tests and the worker's recorded
   verification results in `Log`.

Do not run `cargo test --workspace` during task review. Run a targeted
test (`cargo test -p <crate> --test <target> <filter>`) only if a specific
deviation or unmet `Done when` box needs spot-checking.

## 3. Triage of Findings

| Outcome | Action |
| :--- | :--- |
| Worker deviated from the task doc (code/test defect or missed `Done when` box) | Create one remediation task per finding (Low findings from one review: one batch task). Allocation and naming: [`02_TASK_EXECUTION_FRAMEWORK.md`](02_TASK_EXECUTION_FRAMEWORK.md) section 6; format: [`05_TASK_CREATION.md`](05_TASK_CREATION.md). |
| Doc/comment-only finding | Fix it immediately in the review commit. Never open a task for it. Log it in the parent task's `Log`. |
| Open unknown (`U-n`) | Stays owned by the task that needs the answer; record it in that task's STOP conditions or the relevant evidence file. Never a standalone task. |
| Out-of-scope issue in a `Do NOT touch` area | Leave it untouched; note it in the reviewed task's `Log` for its owning task. |

**Zero verdict retelling:** a remediation task names its Finding ID and
links the relevant task or evidence; it must not paste this review's
verdicts or sibling findings into its document.

## 4. Closure

- A finding is **remediated** only when its remediation task is marked
  `[x] Completed` in the feature `INDEX.md` and its task review is marked
  `PASSED`.
- While remediation is pending, the reviewed parent task keeps its
  Completed status; the open remediation tasks are visible in the
  `INDEX.md` — the parent document is not edited to narrate them.
