# Code & Binary Fidelity Review Process
## Zero-Report Triage & Direct Remediation Sub-Task Generation

> **Core Directive — NO STANDALONE REVIEW DOCUMENTS:**
> Reviewer Agents **MUST NOT** create separate review report files (e.g., never create `REVIEW-Task-XX-YY.md`).
> - If a review passes with zero code/test defects, record the pass directly in the reviewed task's `Execution Log`.
> - If a review uncovers code or test issues, **directly generate atomic remediation sub-task files (`Task-XX-YY-ZZ.md`)** using the Flash-optimized specification format below, and log the opened sub-task IDs in the reviewed task's `Execution Log`.

---

## 1. Review-Derived Sub-Tasks (MANDATORY)

Every review pass over a completed task (`Task-XX-YY` or `Task-XX-YY-ZZ`) must be triaged directly into action before any remediation coding starts.

### 1.1 Severity Allocation

| Severity | Action / Allocation Rule |
| :--- | :--- |
| **Critical / High** | Directly create **one independent sub-task file** (`Task-XX-YY-ZZ.md`) per finding. |
| **Medium** | Directly create **one independent sub-task file** (`Task-XX-YY-ZZ.md`) per finding. |
| **Low** | Directly create **one consolidated batch sub-task file** (`Task-XX-YY-ZZ.md`) for **all** Low findings in that review pass. |
| **Immediate In-Review Fix (No Task)** | Findings requiring **no code or test change** (documentation, task text, code comments, or log wording) are fixed **immediately by the reviewer** in the review commit and logged in the parent task's Execution Log. Never open a sub-task for doc/comment-only fixes. |
| **Invalid / Rejected** | No task created; record a 1-line counter-evidence note (`VA` range or code proof) in the reviewed task's Execution Log. |
| **Open Unknown (`U-n`)** | Owned by the task that needs the answer (`RE-FINDINGS.md` §9); never allocated as a standalone task. |

No code/test finding may be silently folded into a "misc fixes" commit. Every valid code/test finding must map to an explicit `Task-XX-YY-ZZ.md` file.

### 1.2 Naming & Context-Hygiene Conventions

- **Sub-Task File Path:** `docs/tasks/FEAT-XX/Task-XX-YY-ZZ.md` (Sub-Task Code: `TASK-XX-YY-ZZ`).
  - `XX` = Feature number, `YY` = Feature-level task number (`Task-XX-YY`, e.g., `Task-11-05`), `ZZ` = Next free zero-padded sequence in that family (`01`, `02`, ...; **never reused**).
- **Strictly Three Numeric Groups — Never a Fourth:** Reviewing a sub-task stays in the same family. For example, reviewing `Task-11-05-05` allocates `Task-11-05-15` / `Task-11-05-16` / `Task-11-05-17`, **not** `Task-11-05-05-01`. Record the reviewed sub-task (`Task-11-05-05`) in the new file's `Parent` field.
- **Deferred-Work Anchor in Code:** `TODO(FEAT-XX-YY-ZZ)`.
- **Dated Corrections, No Silent Overwrites (RE Rule 9):** The main `Task-XX-YY.md` and `RE-FINDINGS.md` are never renumbered and historical text is not deleted; add a dated correction note linking to `Task-XX-YY-ZZ`.
- **Index Synchronization:** Append new sub-tasks to the feature `INDEX.md` and `MASTER_TASK_INDEX.md`; do not replace the primary task row.
- **Zero Verdict Retelling (Anti-Context-Poisoning):** A remediation sub-task file records **only** the binary/code traceability for its own specific finding. It must **never** paste or retell the review verdict of the parent task or sibling findings (which pollutes worker LLM attention with unrelated `VA` addresses). Record the parent review verdict once, dated, in the reviewed task's `Execution Log`.

### 1.3 Status and Closure

- A finding is **remediated** only when its `Task-XX-YY-ZZ.md` is marked `[x] Completed` (with all 5 DoD Evidence questions answered and all `cargo` gates green).
- While remediation is pending, the reviewed parent task remains `[x] Completed`, with its status line naming the open sub-tasks (e.g., `[x] Completed (remediation open: Task-11-05-15..17)`).
- Do not mark a Feature (`FEAT-XX`) complete while any `P0` or `P1` remediation sub-task is open.

---

## 2. Remediation Sub-Task Specification Format (Flash-Optimized)

When an issue is found during review, the Reviewer/Architect Agent must generate `docs/tasks/FEAT-XX/Task-XX-YY-ZZ.md` following this exact structure (modeled after `Task-11-05-17.md`, stripped of parent-review narrative noise so Flash-tier worker models can execute it with zero hallucinations).

> [!NOTE]
> **Template Boundary & Independent Section Numbering:**
> The code block below represents the **full verbatim template for a standalone `Task-XX-YY-ZZ.md` file**.
> The headings inside (`## 1.` through `## 5.`) belong to the generated sub-task file and are numbered independently of this document's sections.

````markdown
# STANDARD TASK SPECIFICATION: Task-XX-YY-ZZ.md
## [TASK-XX-YY-ZZ]: [Concise Action Title Stating Binary Truth vs. Current Mirror/Code]

> **Task Metadata:**
> - **Task Code:** `TASK-XX-YY-ZZ`
> - **Parent Task:** [`TASK-XX-YY[-ZZ]`](Task-XX-YY.md) (fix commit `<hash>`)
> - **Feature:** `FEAT-XX: <Feature Name>`
> - **Priority:** `P0` / `P1` / `P2`
> - **Status:** `[ ] Planned`
> - **Source Review:** In-session review of `TASK-XX-YY[-ZZ]` (commit `<hash>`) — **no separate review document**. Finding **<ID>**.

---

## 1. Review Traceability & Binary Truth

### 1.1 Traceability & Finding Matrix

| Item | Value |
| :--- | :--- |
| Finding | **<ID>** — <1-sentence summary of what the Rust code does vs. what the binary actually does> |
| Verdict | **Valid** (or **Valid with caveat**) |
| Code confirmed at | `crates/<crate>/src/<file>.rs:<lines>` (`<exact snippet/symbol>`), `crates/<crate>/tests/<test>.rs:<line>` (`<assertion>`) |
| Binary confirmed at | `z_unpacked.exe` `VA 0x...` (`<instruction / extraction summary>`) |
| Reproducible command | `objdump -d -M intel --start-address=0x... --stop-address=0x... z_unpacked.exe` |
| Caveat / open unknown | **U-n** (or `None`) — <1-line description of any unresolved consumer/behavior owned by this task> |

### 1.2 The Gap & Binary Slice
<1 short paragraph + minimal 6–12 line `asm` slice showing the exact instructions in `z_unpacked.exe` vs. what the Rust code currently stores/executes.>

```asm
; Minimal instruction slice proving the invariant
```

### 1.3 Risk & Impact
1. **Doc/comment mismatch:** <Exact files/lines with inaccurate claims>.
2. **Semantic/state risk:** <Why the current Rust representation is unfaithful>.
3. **Bug-locking test:** <Exact test file and line asserting the unfaithful behavior>.

---

## 2. Exact File Modifications & Design

### 2.1 `crates/<crate>/src/<file1>.rs`
- **Action:** <Rename / Modify / Fix> at `<Struct/Fn, ~line N>`.
- **Exact Code & Doc Contract:**
  ```rust
  /// <Pre-written literal doc comment citing exact VA 0x... addresses>
  <exact Rust field or implementation snippet>
  ```

### 2.2 `crates/<crate>/src/<file2>.rs`
- **Action:** <Update handler / initializers / `TODO(FEAT-XX-YY-ZZ)` anchor>.
- **Exact Code & Comment Contract:**
  ```rust
  // <Pre-written literal comment citing VA 0x... and TODO(FEAT-XX-YY-ZZ)>
  <exact Rust statement>
  ```

### 2.3 Test & Initializer Sweep (`crates/...`)
- **Action:** <Update struct initializers in `world.rs`, test files, and dated notes in `RE-FINDINGS.md` / `Task-XX-YY.md`>.

### 2.4 Wiring Inventory

| API / Field | Who Calls in Production | Assembly Layer Test | Notes |
| :--- | :--- | :--- | :--- |
| `<New/Updated Field or Fn>` | `<Production Caller>` | `<seam_test_name>` | `<Faithful mirror / behavior note>` |
| *(removed)* `<Old Field>` | — | — | `<Why removed>` |

---

## 3. Detailed Requirements & Hard Guardrails (DO NOT VIOLATE)

1. **<Core Invariant 1>:** <e.g., Gate scope — keep assignment outside `!is_local` branch>.
2. **<Core Invariant 2>:** <e.g., Transient bit is not stored in struct>.
3. **DO NOT modify:** <e.g., Wire packet structs in `jx2-protocol`, unrelated flags/counters>.
4. **`rg` invariant sweep:** After the change, `rg '<symbol>' crates/` must return only <allowed hits>.
5. **Dated doc corrections, no silent overwrite (RE rule 9):** Update `RE-FINDINGS.md` and `Task-XX-YY.md` with dated notes citing `VA 0x...`.
6. **Bounded Unknown (`U-n`):** Record evidence in `RE-FINDINGS.md` §9; do not guess semantics beyond the binary proof.

---

## 4. Acceptance Criteria (AC / DoD)

- [ ] **AC-1:** <Struct/code change complete; `rg` sweep clean; doc comments match binary (`VA 0x...`)>.
- [ ] **AC-2:** Seam test `<test_name>` proves: <concrete values, local vs. non-local, edge cases, and unchanged side-effect gates>.
- [ ] **AC-3:** Bug-locking assertion at `<test_file.rs:line>` replaced; no test asserts the old unfaithful state.
- [ ] **AC-4:** `U-n` and dated `+0x...` corrections recorded in `RE-FINDINGS.md` and `Task-XX-YY.md`.
- [ ] **AC-5:** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo fmt -p <crate> -- --check` are clean.

### Verification Commands
```powershell
cargo test -p <crate> --test <test_target>
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt -p <crate> -- --check
rg "<symbol>" crates/
```

### 4.1 DoD Evidence (MANDATORY — fill with concrete proof before checking `[x]`)

1. **Who calls this API in production?** → `<Caller path>`
2. **Test at the correct assembly layer?** → `<Test target (encode -> decode -> handler -> state)>`
3. **Test asserts observable outcomes?** → `<Exact fields/values asserted before/after>`
4. **Any field/state set but not read?** → `<None, or mirrored state anchored with TODO(FEAT-XX-YY-ZZ) + U-n probe>`
5. **Do doc comments match the body?** → `<Yes, cites exact VA and behavior>`

---

## 5. Execution Log & Dependencies

- **Depends on:** `<Parent Task-XX-YY-ZZ>` (`<commit>`).
- **Serialization Warning:** <List sibling sub-tasks touching the same files that must not run in parallel>.
- **Scope Boundary (Not Fixed Here):** <Explicitly list sibling findings/tasks excluded from this sub-task>.

| Timestamp | Developer / Agent | Issue / Bug Description | Solution Applied | Modified Files |
| :--- | :--- | :--- | :--- | :--- |
| `YYYY-MM-DD` | Review Agent | <Finding ID> found during review of `<Parent Task>` | Created remediation spec | `docs/tasks/FEAT-XX/Task-XX-YY-ZZ.md` |
````
