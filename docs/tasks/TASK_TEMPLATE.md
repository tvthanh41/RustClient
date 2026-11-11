# STANDARD TASK SPECIFICATION TEMPLATE: Task-XX-YY.md
## [TASK-XX-YY]: [Clear and Concise Task Title]

> **Task Metadata:**
> - **Task Code:** `TASK-XX-YY` (e.g., `TASK-01-01`)
> - **Feature:** `FEAT-XX: [Feature Name]` (Reference: [`docs/features/FEAT-XX-*.md`](../features/))
> - **Phase:** `Phase 1 / Phase 2 ...`
> - **Priority:** `P0 / P1 / P2 / P3`
> - **Estimated Duration:** `[X.X] hours` (Maximum 5.0 hours per session)
> - **Status:** `[ ] Planned` / `[/] In Progress` / `[x] Completed` / `[!] Blocked`
> - **Assignee:** `[Agent / Model Name]`
> - **Last Updated:** `YYYY-MM-DD`

---

## 1. Context & Reverse Engineering Findings (/reverse-engineer-anything)

- **Kingsoft Technical Artifacts:**
  - Relevant binaries: `z.exe`, `engine.dll`, `represent3.dll`...
  - Offsets / Function addresses / Struct layouts: (e.g., `VA 0x00401000`, `g_FileNameHash`)
  - Sample asset files: Paths within `D:\Games\Volam\Client-2021-Offline-Original`
- **Specification of Target Behavior:**
  - Clear description of how Kingsoft implemented this mechanism based on machine code / data analysis.
  - Bottlenecks, architectural traps, or bugs of the legacy version to avoid.

---

## 2. Architectural Design & Modern Optimizations (Think First - Code Later)

- **Architecture Selection:**
  - Justification for this approach over alternatives (Evaluated against: Time, Maintainability, Extensibility, Performance, Bug Resistance).
- **Modern Technologies Applied:**
  - (e.g., Replace frequent heap allocations $\rightarrow$ Zero-copy string slices; Replace single-threaded loop $\rightarrow$ Rayon/Tokio).
- **Target Data Structures:**
  ```rust
  // Outline primary structs and enums
  pub struct ExampleStruct {
      // ...
  }
  ```

---

## 3. Inputs & Outputs

- **Inputs:**
  - Configuration files, sample assets, or dependent public APIs.
- **Outputs:**
  - Rust source files created or modified within `crates/`.
  - Corresponding automated test files in `tests/`.

### 3.1. Wiring Inventory (MANDATORY, see [Quality Gate](../ENGINEERING_QUALITY_GATE.md) §6)

> Every **new** API, flag, or field must have an entry here. The "Who calls in production" column **must not be left blank**
> (unless it is an intentionally exposed public library API — explicitly marked "public API for FEAT-XX").

| New API / Field | Who Calls in Production | Assembly Layer Test | Notes |
| :--- | :--- | :--- | :--- |
| `Example: UiTree::dispatch` | `DawnUiShell::handle_with` | `window_drag_in_shell_...` | |

---

## 4. Detailed Requirements & Edge Cases

1. **Core Functional Requirements:**
   - Step-by-step processing logic.
2. **Boundary Conditions & Edge Cases:**
   - Empty files (0 bytes).
   - Character sequences outside supported code pages.
   - Network connection dropped midway.
   - Malformed, missing, or truncated fields in tables.

---

## 5. Acceptance Criteria (AC / DoD)

> [!IMPORTANT]
> **Mandatory Quality Gate:** Before checking any AC, you must answer all **5 DoD questions** from
> [`docs/ENGINEERING_QUALITY_GATE.md`](../ENGINEERING_QUALITY_GATE.md) §2 with evidence in
> subsection **5.1** below. Every AC must name the **specific automated test** verifying it.

- [ ] **AC-1:** Compiles 100% cleanly via `cargo check` and `cargo clippy` with zero warnings.
- [ ] **AC-2:** Processing output matches Kingsoft legacy behavior 100% when tested with real client samples.
- [ ] **AC-3:** Zero panics or crashes when encountering corrupt, truncated, or edge-case input.
- [ ] **AC-4:** Comprehensive automated unit tests achieve > 90% branch coverage.
- [ ] **AC-5:** Automated verification test passes:
  ```powershell
  cargo test -p <crate_name> --test <test_name>
  ```

### 5.1. DoD Evidence (MANDATORY — Answer with concrete proof, not "done")

1. **Who calls this API in production?** →
2. **Test at the correct assembly layer?** (test name + layer) →
3. **Test asserts observable outcomes?** (list primary assertions) →
4. **Any field/state set but not read?** (how handled) →
5. **Doc comments match function body?** →

---

## 6. Execution Log & Living Bug Fix Log

> [!NOTE]
> This section is a Living Document. Whenever a bug, compiler error, discrepancy, or optimization occurs,
> developers/agents **must record the root cause and solution** here.

| Timestamp | Developer / Agent | Issue / Bug Description | Root Cause | Solution Applied | Commit / Modified Files |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `YYYY-MM-DD` | Agent | Bug X parsing file Y | Missing trailing padding byte | Added length validation before read | `crates/...` |

---

## 7. Review-Derived Sub-Task Variant (`Task-XX-YY-ZZ.md`)

When a review (`REVIEW-Task-XX-YY.md`) produces a High/Critical or Medium finding, create a sub-task
with the standard sections above **plus** this header block:

> **Naming (MANDATORY):** the file is `Task-XX-YY-ZZ.md` with **exactly three numeric groups**. `ZZ`
> continues the single sequence of the `Task-XX-YY` family. When the reviewed task is itself a sub-task
> (e.g. `Task-11-05-05`), the new task still belongs to `Task-11-05-ZZ` — `Task-11-05-15`, **never**
> `Task-11-05-05-01`.

```markdown
> **Task Metadata:**
> - **Task Code:** `TASK-XX-YY-ZZ`
> - **Parent Task:** [`TASK-XX-YY`](Task-XX-YY.md) (or the reviewed sub-task `TASK-XX-YY-ZZ` when applicable)
> - **Priority:** `P0` (High) / `P1` (Medium) / `P2` (Low batch)
> - **Source Review:** [`REVIEW-Task-XX-YY.md`](REVIEW-Task-XX-YY.md) §<section> **<FINDING-ID>**

## 0. Review Traceability & Validity

| Item | Value |
| :--- | :--- |
| Finding | <one-line statement> |
| Verdict | `Valid` / `Valid with caveat` / `Invalid` |
| Code confirmed at | `path:line` |
| Binary confirmed at | `z_unpacked.exe` `VA 0x...` (or "no binary claim") |
| Reproducible command | `objdump ...` |
| Caveat / open unknown | `U-n` and its owner task (or "none") |
```

Mandatory additions:
- **Scope boundary** — list what this task does *not* fix and which task/unknown owns it.
- **Dependency/sequence** — name any sibling sub-task that edits the same struct/file.
- **DoD Evidence** — the normal 5 questions; a deferred sub-item must name a downstream task and a
  `TODO(FEAT-XX-YY-ZZ)` anchor.

**Low findings** use the same variant but with title `LOW Findings Batch — <summary>` and a
per-finding table in §0; one batch task per review, never one task per Low item.

**Documentation/comment-only findings** are **not** turned into tasks: the reviewer fixes them
immediately in the review commit and records them in the triage table as `Fixed in-review`
([`docs/02_TASK_EXECUTION_FRAMEWORK.md`](../02_TASK_EXECUTION_FRAMEWORK.md) §6.1). A review whose
findings are all in-review-fixable opens no new task. Keep every review-derived task doc concise:
include the traceability table only — the fix-review verdict is recorded once, dated, in the reviewed
task's execution log, never retold as a separate verdict section inside the new task.
