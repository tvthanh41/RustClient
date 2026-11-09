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

Whenever an AI Agent completes a task session, record the result in the corresponding task document and the feature index:

| Task Code | Session | Executed By / Model | Duration | Status | Notes & Commit Hash |
| :---: | :---: | :---: | :---: | :---: | :--- |
| `TASK-01-01` | Session 1 | AI Agent | 2h 30m | `COMPLETED` | Hashed 10,000 file names without collision |
| `TASK-01-02` | Session 2 | AI Agent | 4h 15m | `COMPLETED` | Successfully decompressed `settings_c.pak` |
| `...` | ... | ... | ... | `PLANNED` | Pending allocation |
