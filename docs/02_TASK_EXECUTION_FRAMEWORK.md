# Atomic Task Execution Framework for AI Agents
## Decomposition Standards, Architect/Worker Split, Review Checkpoints & Acceptance

> **Objective:** Ensure every feature (Epic) in the Rust Client rebuild project is decomposed by a high-reasoning **Architect Agent** into self-contained, zero-ambiguity atomic tasks that can be executed bug-free by fast **Worker Agents** in a single stateless pass.

---

## 1. Hierarchy & Two-Tier Agent Workflow

```
[Level 1: Major Feature / Epic] (FEAT-XX)
   └── [Level 2: Sub-Feature] (SUB-XX.Y)
          └── [Level 3: Atomic Task] (TASK-XX-YY / Review Sub-Task: TASK-XX-YY-ZZ)
```

| Role | Target Model Tier | Core Responsibilities |
| :--- | :--- | :--- |
| **Architect / Reviewer** | High-Reasoning (e.g., Gemini Argon) | Performs binary RE (`objdump`), verifies `VA` offsets, triages reviews, and writes **Contract-First Task Specs** with pre-written doc comments, exact file targets, and blast-radius guardrails. |
| **Worker / Executor** | Fast Execution (e.g., Gemini Flash / DeepSeek Flash) | Executes a single approved `Task-XX-YY[-ZZ].md` literally. Must NOT invent semantics, refactor untouched code, or alter wire/struct layouts outside the spec. |

---

## 2. Standards for an Atomic Task

A task specification is valid only when it satisfies all five requirements:

1. **Bounded Blast Radius (Single-Concern Scope):** Each task must target **one** cohesive behavioral unit or seam (typically 1–4 production files + 1 test file). If a feature spans multiple layers, split it sequentially: `1. Wire/Types` -> `2. Core State/Logic` -> `3. Handler Integration` -> `4. Seam Tests`.
2. **Anti-Context-Poisoning (Zero Narrative History):** Task specs must contain **ONLY** the binary evidence (`VA 0x...`) and code context required for *this specific task*. Never include review verdicts, memory addresses, or bitmasks from already-accepted parent tasks or sibling tasks.
3. **File-Centric Consolidation:** Group all required code and documentation edits by **target file path** with pre-written `///` doc comments and `// TODO(FEAT-XX-YY-ZZ)` anchors so the Worker never guesses `VA` offsets.
4. **Non-Breaking Compilation Gate:** Every completed task must compile cleanly (`cargo clippy --workspace --all-targets -- -D warnings`), pass formatting (`cargo fmt --check`), and pass automated tests (`cargo test`).
5. **Explicit Guardrails:** Every spec must state what the Worker **MUST NOT** modify (untouched structs, wire sizes, gate ordering, out-of-scope unknowns `U-n`).

---

## 3. Mandatory Checkpoint: User Plan Approval (Plan Review Gate)

> [!CAUTION]
> **MANDATORY CHECKPOINT:** After completing reverse engineering (via `/reverse-engineer-anything`) and generating the `Task-XX-YY[-ZZ].md` specifications, **THE AI AGENT MUST STOP IMMEDIATELY.**
> 
> Strictly do not begin writing implementation code without explicit user approval.

At the checkpoint, the Architect Agent must present:
1. Binary analysis (`VA` ranges, reproducible `objdump` commands) and real asset inspection results.
2. The planned task sequence (Task Code, Priority, Target Files, Serialization Constraints, Acceptance Criteria).
3. Recommended design contracts and open unknowns (`U-n`), then await user confirmation.

---

## 4. Standard Task Specification Format (`docs/tasks/TASK_TEMPLATE.md`)

All primary tasks (`Task-XX-YY.md`) and review-derived sub-tasks (`Task-XX-YY-ZZ.md`) use this unified structure:

```markdown
# TASK SPECIFICATION: [Task-ID]
## [Task-ID]: [Concise Action Title]

- **Parent / Feature:** `[Parent-Task-ID or Sub-Feature]` | `FEAT-XX` | **Priority:** `[P0/P1/P2]`
- **Status:** `[ ] Planned`
- **Dependencies / Serialization:** `[None | Must run after Task-XX-YY-ZZ; shared files: ...]`
- **Unknowns Owned:** `[None | U-n: 1-line description of unresolved binary behavior]`

---

## 1. Binary Truth & Traceability
- **Source / Finding:** `[Primary RE | Review of Task-XX-YY (Finding ID — Valid)]`
- **Reproducible Command:** `objdump -d -M intel --start-address=0x... --stop-address=0x... z_unpacked.exe`
- **Binary Truth (`VA 0x...`):** [1–2 telegraphic sentences stating exact client behavior].
- **Current Rust Gap/Bug (`file.rs:line`):** [1–2 telegraphic sentences stating what is missing or unfaithful].

```asm
; Minimal 4-12 instruction slice proving the invariant (omit full handler dumps)
```

---

## 2. Exact File Modifications (Execute in Order)

### 2.1 `crates/[crate]/src/[file].rs`
- **Action:** `[Create | Modify | Rename]` at `[Struct/Fn Name, ~line N]`
- **Implementation Contract:**
  ```rust
  // Exact signatures, struct fields, deterministic logic, and literal /// VA 0x... doc comments
  ```

### 2.2 `[Additional Rust or Doc Files]`
- **Action:** `[Update struct initializers / call sites / dated notes in RE-FINDINGS.md]`
- **Exact Change:** `[Literal replacement or dated correction note per RE rule 9]`

---

## 3. Hard Guardrails (DO NOT VIOLATE)
- **DO NOT** modify: `[Untouched structs, wire packet sizes, or unrelated functions]`.
- **DO NOT** implement: `[Out-of-scope unknowns U-n or sibling tasks]`.
- **Execution Invariant:** `[e.g., Gate ordering, local vs. non-local branch placement]`.

---

## 4. Test Specification & Verification Gates
- [ ] **AC-1 (Code & Sweep):** `[Exact state of structs/functions and rg sweep expectations]`.
- [ ] **AC-2 (Tests in `path/to/test.rs`):**
  - Update existing assertions: `[line N: old -> new]`.
  - Add/update test `[test_name]`: Assert `[concrete input -> expected output]`, `[boundary/edge cases]`, and `[unchanged side-effects]`.
- [ ] **AC-3 (Docs):** `[Dated corrections recorded in RE-FINDINGS.md / parent task]`.
- [ ] **AC-4 (Gates):** All verification commands below pass with zero warnings:

```powershell
cargo test -p [crate] --test [test_target]
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt -p [crate] -- --check
rg "[renamed_or_removed_symbol]" crates/
```

### 4.1 Mandatory DoD & Wiring Evidence (Worker Must Fill Before Checking `[x]`)
1. **Production Caller:** `[Exact caller fn -> target fn/field]`
2. **Assembly Layer Test:** `[Exact test target & test function name]`
3. **Observable Outcomes Asserted:** `[Exact fields/bitmasks checked before & after]`
4. **Unread State / Open Unknowns:** `[None, or anchored with TODO(FEAT-XX-YY-ZZ) + U-n probe]`
5. **Doc-to-Code Fidelity:** `[Confirmed VA citations and comments match implementation]`

---

## 5. Execution Log
| Date | Agent / Model | Status | Modified Files & Commit / Notes |
| :--- | :--- | :--- | :--- |
| `YYYY-MM-DD` | `[Agent]` | `[Planned/Completed]` | `[Summary]` |
```

---

## 5. Review-Derived Sub-Tasks (MANDATORY)

Every review report (`REVIEW-Task-XX-YY.md` or in-session fix review) must be triaged into a deterministic task allocation before remediation coding starts.

### 5.1 Severity Allocation
| Severity | Allocation Rule |
| :--- | :--- |
| **Critical / High / Medium** | One independent sub-task per finding. |
| **Low** | One consolidated batch sub-task for **all** Low findings in that review pass. |
| **Immediate In-Review Fix** | Findings requiring **no code/test change** (docs, comments, task/review text, log wording) are fixed **immediately by the reviewer** in the review commit (`Fixed in-review` in triage table). Never open a sub-task for doc-only fixes. |
| **Invalid / Rejected** | No task; record counter-evidence (`VA` range or code proof) in the review triage table. |
| **Open Unknown (`U-n`)** | Owned by the task that needs the answer; never allocated as a standalone task. |

### 5.2 Naming & Hygiene Rules
- **File Path & Code:** `docs/tasks/FEAT-XX/Task-XX-YY-ZZ.md` (`TASK-XX-YY-ZZ`), where `ZZ` is the next free zero-padded sequence in that family (`01`, `02`, ...; never reused).
- **Strictly Three Numeric Groups:** Reviewing a sub-task (e.g., `Task-11-05-05`) allocates the next sequence in the *same* family (`Task-11-05-15`), **never** a fourth group (`Task-11-05-05-01`). Record `Task-11-05-05` in `Parent / Feature`.
- **Deferred-Work Anchor:** Use `TODO(FEAT-XX-YY-ZZ)` in Rust comments.
- **No Silent Overwrites (RE Rule 9):** Never delete or renumber historical text in `Task-XX-YY.md` or `RE-FINDINGS.md`. Add a dated correction note linking to `Task-XX-YY-ZZ`.
- **Zero Verdict Retelling:** A review-derived sub-task records *only* its own finding in Section 1. Record the parent task's overall review verdict once in the parent task's Execution Log.

---

## 6. Index Synchronization & Closure Rules

1. **Index Updates:** Append new sub-tasks to the feature `INDEX.md` and `MASTER_TASK_INDEX.md` (do not overwrite the primary task row).
2. **Remediation Closure:** A finding is closed only when its `Task-XX-YY-ZZ.md` is marked `[x] Completed` (with Section 4.1 filled) **and** the review triage table links to the completed task.
3. **Parent & Feature Status:** While remediation sub-tasks are open, the parent task status reads `[x] Completed (remediation open: Task-XX-YY-01..NN)`. A Feature (`FEAT-XX`) cannot be marked complete while any `P0` or `P1` remediation task remains open.
