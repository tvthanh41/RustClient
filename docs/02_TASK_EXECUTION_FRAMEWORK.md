# Task Execution Framework

How a task is **implemented**. **Read this document only when your job is
to implement a task** — together with the task document itself. It is the
only process document a Worker needs.

**Focus on the task document.** Every task document is secured before
execution by the task-doc review process
([auto-task-doc-reviewer](../.agents/skills/auto-task-doc-reviewer/SKILL.md)),
which hardens its requirements, anchors, and scoped checks against the
live codebase. Follow the task document's steps literally; linked
evidence files may be read as optional context when helpful, but are not
required. Nothing else is needed.

| Your job | Read instead |
| :--- | :--- |
| Review one task's output | [`03_REVIEW_PROCESS.md`](03_REVIEW_PROCESS.md) |
| Review a whole feature | [`04_FEATURE_REVIEW_PROCESS.md`](04_FEATURE_REVIEW_PROCESS.md) |
| Create task documents | [`05_TASK_CREATION.md`](05_TASK_CREATION.md) |
| Execute a research task | [`06_RESEARCH_TASK_FRAMEWORK.md`](06_RESEARCH_TASK_FRAMEWORK.md) |

---

## 1. Roles

| Role | Tier | Responsibility |
| :--- | :--- | :--- |
| Architect / Reviewer | High-reasoning | RE work, evidence files, task documents, reviews. |
| Worker / Executor | Fast execution | Implements **one** approved task document, literally, in one pass. |

```text
FEAT-XX (feature)  ->  TASK-XX-YY (task)  ->  TASK-XX-YY-ZZ (remediation sub-task)
```

## 2. Worker Rules

1. **Follow the task document, step by step.** The task document is the
   single source of truth and is already self-contained. Read it and its
   `Steps`; consult linked evidence only if useful (never required), and
   do not read other process or feature documents unless the task doc
   explicitly directs you. Do not invent semantics, refactor untouched
   code, or change wire/struct layouts outside the spec.
2. **Honor STOP conditions.** If one triggers — a hash mismatch, a snippet
   that does not match its anchor symbol, a needed behavior that is an
   open unknown — stop and report. Guessing is the one unforgivable error.
3. **Honor `Do NOT touch`.** Those files and behaviors belong to other
   tasks, even if they look wrong. Note them in your report instead.
4. **Satisfy `Done when`.** A task is done only when every box in its
   `Done when` checklist is true and the verification commands written
   there pass fresh. Record the commands and pass counts in the task's
   `Log` (one line). Run only the checks the task document specifies — do
   not expand a routine task to `cargo test --workspace` or
   `cargo clippy --workspace --all-targets` unless the ticket itself
   requires workspace-wide infrastructure.
5. **One task, then stop.** After finishing a task, stop and ask for user
   approval before starting the next one (AGENTS.md Step 5). Never merge
   anything yourself.
6. **Branch discipline.** Work on the branch named in the ticket, created
   from `main`. Never commit directly on `main`.

The quality gate (`ENGINEERING_QUALITY_GATE.md`) and live-codebase checks
are already folded into each hardened task document's `Steps` and
`Done when` before execution. Following the task document is enough —
there is no separate gate document to consult.

## 3. Plan Gate (Architect)

After task documents for a feature are created
([`05_TASK_CREATION.md`](05_TASK_CREATION.md)), they are secured by the
task-doc review process
([auto-task-doc-reviewer](../.agents/skills/auto-task-doc-reviewer/SKILL.md)).
The Architect then stops and presents the plan — task sequence, target
files, serialization constraints, open unknowns — and waits for explicit
user approval before any implementation begins.

---

## 4. Index Synchronization

- New tasks are appended to the feature `INDEX.md`; the primary task row
  is never replaced by its sub-tasks.
- Statuses change only in `INDEX.md` (and counts in
  `MASTER_TASK_INDEX.md`) — aggregate counts and navigation only, per
  AGENTS.md ownership rules. Results and history never go into an index.

## 5. Closure

- A task closes when the feature `INDEX.md` marks it `[x] Completed`
  after a task review ([`03_REVIEW_PROCESS.md`](03_REVIEW_PROCESS.md))
  verified that the worker followed the task document and satisfied its
  `Done when` boxes (review verdict `PASSED`).
- While remediation sub-tasks are open, the parent task's status reads
  `[x] Completed (remediation open: Task-XX-YY-ZZ…)`.
- A feature closes only via the feature review
  ([`04_FEATURE_REVIEW_PROCESS.md`](04_FEATURE_REVIEW_PROCESS.md)).

## 6. Naming & Allocation (single home)

All task-ID and finding-allocation rules live here. Every other document
links to this section instead of restating it.

### 6.1 Severity Allocation

| Severity | Allocation |
| :--- | :--- |
| Critical / High | One remediation task per finding |
| Medium | One remediation task per finding |
| Low | One batch task for **all** Low findings of that review |
| Doc/comment-only | No task — fixed in-review by the reviewer |
| Invalid | No task — 1-line counter-evidence in the reviewed task's `Log` |
| Open unknown (`U-n`) | No task — owned by the task that needs the answer |

No code/test finding may be folded into a "misc fixes" commit. Every
valid code/test finding maps to an explicit task file.

### 6.2 Naming

- Task file: `docs/tasks/FEAT-XX/Task-XX-YY.md`; remediation sub-task:
  `docs/tasks/FEAT-XX/Task-XX-YY-ZZ.md`.
- **Exactly three numeric groups — never a fourth.** `ZZ` is the next
  free zero-padded sequence number in the `XX-YY` family, never reused.
  Reviewing a sub-task allocates the next number in the same family:
  reviewing `Task-11-05-05` creates `Task-11-05-15`, never
  `Task-11-05-05-01`. The reviewed task is named in the new task's
  `Origin` line.
- Deferred work in code is anchored `TODO(FEAT-XX-YY-ZZ)`.
- Finding IDs are unique within their review (`F-01`, `BUG-04-01`, …)
  and are cited by the remediation task's `Origin` line — quoted nowhere
  else.
