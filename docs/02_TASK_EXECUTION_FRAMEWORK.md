# 5-Hour Task Execution Framework for AI Agents
## Decomposition Standards, Review Checkpoints & Acceptance for Work Sessions

> **Objective:** Ensure every major feature (Epic) in the Rust Client rebuild project is decomposed into atomic tasks that can be fully completed within a **single focused session of at most 5.0 hours** by an AI Agent or developer.

---

## 1. 3-Tier Hierarchy

Every subsystem in the project follows a uniform 3-tier decomposition:

```
[Level 1: Major Feature / Epic] (20 Major Features)
   └── [Level 2: Sub-Feature] (Each feature contains 3 - 6 sub-features)
          └── [Level 3: 5-Hour Atomic Task] (Duration: 1.5h - 5.0h)
```

### Illustrative Example:
- **Level 1 (Major Feature):** `FEAT-01: Virtual File System (VFS) & PAK Archives`
  - **Level 2 (Sub-Feature):** `SUB-01.1: String Hashing & aPLib Bitstream Decompression`
    - **Level 3 (Atomic Task):** `TASK-01-01: Implement g_FileNameHash polynomial hash in Rust (Estimated: 2.5h)`
    - **Level 3 (Atomic Task):** `TASK-01-02: Implement aPLib bitstream decompressor (Estimated: 4.5h)`

---

## 2. Standards for a 5-Hour Session Task

A task is valid only when it satisfies all of the following requirements:

1. **Strict Time Limit:** The workload must not exceed 5.0 hours of focused execution. If a scope is too vast (e.g., "Implement entire 2.5D map loader"), it **must be broken down further** (e.g., Task A: Parse file header and ground tile layer; Task B: Render tile layer to screen; Task C: Load and parse obstacle grid).
2. **Self-Contained & Testable:** After completing the 5-hour session, the code must compile cleanly (`cargo check` zero errors) and include at least one automated test (`cargo test`) proving its correctness.
3. **Non-Breaking:** Never leave compiler errors, unhandled warnings, or half-finished files that impede subsequent sessions.

---

## 3. Mandatory Checkpoint: User Plan Approval (Plan Review Gate)

> [!CAUTION]
> **MANDATORY CHECKPOINT:** After completing deep reverse engineering (via `/reverse-engineer-anything`) and preparing the detailed `Task-XX-YY.md` documents for a feature or phase, **THE AI AGENT MUST STOP IMMEDIATELY.**
> 
> Strictly do not begin writing code (implementation) without explicit user approval.

The agent must summarize:
1. Binary analysis and real asset inspection results.
2. The planned task list (duration, objectives, Acceptance Criteria).
3. The recommended design approach ("Think First - Code Later") and request confirmation.

---

## 4. Standard Task Specification Format for AI Agents

Each task file is formatted in Markdown according to [`docs/tasks/TASK_TEMPLATE.md`](tasks/TASK_TEMPLATE.md):

```markdown
### TASK-XX-YY: [Concise Task Title]
- **Estimated Duration:** [1.5h - 5.0h]
- **Priority:** [P0 / P1 / P2 / P3]
- **Session Objective:** [1-2 sentences describing the deliverable]
- **Reference Docs:** [Source code references, binary offsets, struct layouts]
- **Inputs:**
  - [Sample files, binary assets, dependent APIs]
- **Outputs:**
  - [Created/modified Rust files, e.g., `crates/jx2-vfs/src/hash.rs`]
- **Definition of Done (DoD / AC):**
  - [x] Criterion 1 (e.g., Compiles cleanly with zero clippy warnings)
  - [x] Criterion 2 (e.g., String hash output matches Kingsoft sample 100%)
  - [x] Criterion 3 (e.g., Automated unit tests pass via `cargo test`)
- **Verification Command:**
  ```powershell
  cargo test -p <crate_name> --test <test_name>
  ```
```

---

## 5. Session Tracking Log

Whenever an AI Agent completes a task session, record the result in the corresponding task document only. In the feature index, update the existing task row/status and aggregate counts as needed; do not copy the session log, review verdict, or validation results into either index.

| Task Code | Session | Executed By / Model | Duration | Status | Notes & Commit Hash |
| :---: | :---: | :---: | :---: | :---: | :--- |
| `TASK-01-01` | Session 1 | AI Agent | 2h 30m | `COMPLETED` | Hashed 10,000 file names without collision |
| `TASK-01-02` | Session 2 | AI Agent | 4h 15m | `COMPLETED` | Successfully decompressed `settings_c.pak` |
| `...` | ... | ... | ... | `PLANNED` | Pending allocation |

---

## 6. Review-Derived Sub-Tasks (MANDATORY)

Every review report (`REVIEW-Task-XX-YY.md`) must be triaged before any remediation coding starts.
The triage result is a **task allocation**, not a prose list.

### 6.1 Severity Allocation

| Severity | Allocation |
| :--- | :--- |
| **Critical / High** | One independent task per finding. |
| **Medium** | One independent task per finding. |
| **Low** | One consolidated batch task for **all** Low findings in that review. |
| **Invalid / rejected** | No task; record the counter-evidence in the review's triage table. |
| **Open unknown (U-n)** | Owned by the task that needs the answer; it is not a standalone task. |

No finding may be silently folded into a "misc fixes" commit. The review's triage table must map
every finding to exactly one task (or to a documented rejection).

**Immediate in-review fixes (no task).** A finding that requires **no code change** — documentation,
task/review text, code comments, or log wording — is fixed **immediately by the reviewer** in the
review commit. It is never allocated a sub-task; the triage table records it as `Fixed in-review`
with the fixed file/line. Only findings that change code behaviour, structure, or tests are allocated
tasks. A review that finds only in-review-fixable items therefore opens **no** new task, and the task
counts in `MASTER_TASK_INDEX.md` do not move.

**Concise review-derived task docs.** A review-derived task doc records the finding traceability only
(§6.3 item 1); it does **not** retell the fix-review verdict. The fix-review outcome is recorded once,
dated, in the reviewed task's execution log (or the review record itself).

### 6.2 Naming Convention

- Sub-task file: `docs/tasks/FEAT-XX/Task-XX-YY-ZZ.md`
  - `XX` = feature number, `YY` = the feature-level task number (`Task-XX-YY`, e.g. `Task-11-05`),
    `ZZ` = next free zero-padded sequence **in that family** (`01`, `02`, ...; never reused).
  - Example: `docs/tasks/FEAT-11/Task-11-05-01.md` = first remediation task for `Task-11-05`.
  - **Exactly three numeric groups — never a fourth.** A review of a sub-task stays in the same family:
    reviewing `Task-11-05-05` allocates `Task-11-05-15` / `Task-11-05-16`, **not**
    `Task-11-05-05-01`. The reviewed sub-task number is recorded in the new task's `Parent Task`
    field, not appended to the file name.
- Sub-task code: `TASK-XX-YY-ZZ`.
- Deferred-work anchor in code: `TODO(FEAT-XX-YY-ZZ)`.
- The main `Task-XX-YY.md` is **not** renumbered and its historical text is not deleted; corrections go
  in a dated note plus a link to the sub-task.
- Add new sub-task links/statuses to the feature `INDEX.md` without replacing the primary task row.
  Keep one compact row per task and current aggregate counts; dependencies/unknown ownership may
  link to task documents, but findings, evidence, and task/review histories must stay out of the index.
  In `MASTER_TASK_INDEX.md`, update only the affected feature's counts and project totals; do not
  append task entries, review results, or count-change histories. If counts/statuses are unchanged,
  leave the master index untouched. Detailed evidence and verdicts stay in the task log/source review.

### 6.3 Required Sections in a Review-Derived Task

In addition to the normal template, every review-derived task must contain:

1. **Review Traceability** — source review path, finding ID, and a validity verdict
   (`Valid` / `Valid with caveat` / `Invalid`).
2. **Binary evidence** — the re-disassembled `VA` range(s) and the reproducible command, or an
   explicit "code hygiene, no binary claim" note.
3. **Scope boundary** — what this task fixes and what stays in another task/unknown.
4. **Dependency/sequence** — especially when multiple sub-tasks touch the same struct.
5. **DoD Evidence** — the standard 5 questions; a deferred sub-item needs a named downstream task.

### 6.4 Status and Closure

- A finding is **remediated** only when its task is `[x]` **and** the review triage table points to a
  completed task.
- The main task remains `[x] Completed` while remediation is pending, but its status line must name the
  open sub-tasks (e.g. `Completed (third-review remediation opened as Task-11-05-01..07)`).
- Do not mark the feature complete while any `P0`/`P1` remediation task is open.
