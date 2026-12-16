# Feature Review Process

How a **whole feature** is reviewed. **Read this document only when your job
is to review a feature.** Reviewing one task's output is a different job with
a different document: [`03_REVIEW_PROCESS.md`](03_REVIEW_PROCESS.md).
Executing a research task instead? Use [`06_RESEARCH_TASK_FRAMEWORK.md`](06_RESEARCH_TASK_FRAMEWORK.md).

---

## 1. When It Runs

- After all tasks of a feature are marked Completed in the feature
  `INDEX.md`, and **before** the merge decision (AGENTS.md Step 6 gate).
- Or on demand, when the user asks for a feature audit.

A feature review is performed by a high-reasoning model. Its findings feed
task creation ([`05_TASK_CREATION.md`](05_TASK_CREATION.md)); it never
produces implementation code itself.

## 2. Inputs

Read only:

1. The feature document: `docs/features/FEAT-XX-*.md` (the promised behavior).
2. The feature `INDEX.md` (the task list and statuses).
3. The implemented code of the feature's crates, and its tests.
4. Existing evidence files in [`docs/evidence/`](evidence/) for this feature's
   subjects.
5. The original binaries/resources, when a claim must be re-verified with
   REA/Ghidra/objdump (follow
   [`REVERSE_ENGINEERING_WORKFLOW.md`](REVERSE_ENGINEERING_WORKFLOW.md)).

Do **not** read every task document. Read a task document only when a
finding points at it.

## 3. Audit Passes

A feature review checks what task reviews cannot see — the seams *between*
tasks:

1. **Coverage:** every Acceptance Criterion in the feature document is
   implemented by some task and proven by some test. List any criterion
   with no owner.
2. **End-to-end wiring:** every capability the feature adds is reachable
   from a real production call path (no orphaned features whose only
   callers are tests — Quality Gate section 6).
3. **Cross-task consistency:** shared structs/fields have one owner and one
   meaning across tasks; no two tasks store the same state in two places.
4. **Binary fidelity at feature level:** the feature's behavior, taken as a
   whole, still matches the evidence — including interactions no single
   task owned (ordering, precedence, lifecycle).
5. **Status truth & full workspace gate:** because per-task execution
   runs scoped tests only
   ([`ENGINEERING_QUALITY_GATE.md`](ENGINEERING_QUALITY_GATE.md) §8),
   feature review is the owner of the **full workspace gate**. Run
   `cargo nextest run --workspace` + `cargo test --workspace --doc`
   (fallback: `cargo test --workspace`),
   `cargo clippy --workspace --all-targets -- -D warnings`, and
   `cargo fmt --all -- --check` once here to catch cross-crate or
   cross-task regressions. Verify `INDEX.md` statuses and counts match
   reality, and evidence files cited by tasks exist and match their
   headers (binary hash, VA ranges).

## 4. Outputs

A feature review produces exactly three kinds of output:

1. **Evidence files** — new or addended files in `docs/evidence/` for every
   finding that rests on binary/RE work (format:
   [`evidence/README.md`](evidence/README.md)). This is where the review's
   research lives — not in the review record, not in task documents.
2. **One review record:** `docs/reviews/REVIEW-FEAT-XX.md`, in English,
   using only this skeleton (target: 1–2 pages):

   ```markdown
   # Feature Review: FEAT-XX <Name>
   - **Date:** YYYY-MM-DD
   - **Scope:** <crates / tasks covered>
   - **Verdict:** Pass | Pass with remediation | Fail
   - **Merge recommendation:** <one line>

   ## Triage
   | Finding | Severity | Evidence | Disposition |
   | :--- | :--- | :--- | :--- |
   | F-01 | Critical/High/Medium/Low/Invalid | <evidence file + section, or code path> | TASK-XX-YY-ZZ \| Fixed in-review \| Rejected: <1-line proof> |

   ## Notes
   <Only what the triage table cannot say. No evidence dumps.>
   ```

3. **Remediation tasks** — for every valid code/test finding, created per
   [`05_TASK_CREATION.md`](05_TASK_CREATION.md) and allocated per
   [`02_TASK_EXECUTION_FRAMEWORK.md`](02_TASK_EXECUTION_FRAMEWORK.md)
   section 6. Doc/comment-only findings are fixed in-review; invalid
   findings get a 1-line counter-evidence row in the triage table.

## 5. Closure

- A feature is **not complete** while any `P0` or `P1` remediation task
  from its feature review is open.
- Remediation tasks are themselves checked by **task reviews**
  ([`03_REVIEW_PROCESS.md`](03_REVIEW_PROCESS.md)) with scoped tests —
  not by another full feature review. When the last remediation task
  completes, run the full workspace gate once more to confirm green
  status and append one dated line to the review record's triage section
  marking the finding closed; do not rewrite the record.
- The merge itself happens only at the AGENTS.md Step 6 gate, with the
  user's explicit consent.

## 6. Legacy

`docs/reviews/REVIEW-FEAT-04-AND-05.md` predates this process (ad-hoc
format, Vietnamese). It stays as a historical record and is not a format
example. New feature reviews follow section 4.
