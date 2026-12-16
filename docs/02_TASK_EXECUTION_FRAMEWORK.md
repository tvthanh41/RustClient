# Task Execution Framework

How a task is **implemented**. **Read this document only when your job is
to implement a task** — together with the task document itself. It is the
only process document a Worker needs.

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

1. **Execute the ticket, only the ticket.** Follow its Steps in order.
   Do not invent semantics, refactor untouched code, or change wire/struct
   layouts outside the spec.
2. **Honor STOP conditions.** If one triggers — a hash mismatch, a snippet
   that does not match its anchor symbol, a needed behavior that is an
   open unknown — stop and report. Guessing is the one unforgivable error.
3. **Honor `Do NOT touch`.** Those files and behaviors belong to other
   tasks, even if they look wrong. Note them in your report instead.
4. **Gates before done (scoped verification).** A task is done only when
   every box in its `Done when` is true, with **scoped** verification
   commands run fresh on the affected crates, modules, and test targets
   only (unit tests `--lib`, affected `--test <target>` suites including
   sibling targets covering touched modules, affected downstream
   `cargo check`/`--test` when a public API changes, scoped `cargo clippy`,
   and `cargo fmt -p <crate> -- --check` — exact rules in
   [`ENGINEERING_QUALITY_GATE.md`](ENGINEERING_QUALITY_GATE.md) §8). Do
   **not** run `cargo test --workspace` or
   `cargo clippy --workspace --all-targets` on routine per-task runs
   (even if an older task doc still lists them); full workspace
   verification runs at the feature review / pre-merge gate. Record the
   commands and pass counts in the task's `Log` (one line).
5. **One task, then stop.** After finishing a task, stop and ask for user
   approval before starting the next one (AGENTS.md Step 5). Never merge
   anything yourself.
6. **Branch discipline.** Work on the branch named in the ticket, created
   from `main`. Never commit directly on `main`.

The quality bar behind these rules — the five DoD questions, invariant
scanning, forbidden test patterns — lives in
[`ENGINEERING_QUALITY_GATE.md`](ENGINEERING_QUALITY_GATE.md). The ticket's
`Done when` checklist is written so that satisfying it satisfies the gate;
consult the gate itself only when a ticket is ambiguous.

## 3. Plan Gate (Architect)

After task documents for a feature are created
([`05_TASK_CREATION.md`](05_TASK_CREATION.md)), the Architect stops and
presents the plan — task sequence, target files, serialization
constraints, open unknowns — and waits for explicit user approval before
any implementation begins.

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
  verified its `Done when` boxes and gates.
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
