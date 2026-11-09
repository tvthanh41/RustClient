# DEVELOPMENT RULES & MANDATORY INSTRUCTIONS FOR AI AGENTS (ANTIGRAVITY)
## Mandatory Project Guidelines, "Think First - Code Later" Protocol & Architecture Governance

> [!IMPORTANT]
> **MANDATORY DIRECTIVE:** Every AI Agent (including Antigravity, Subagents, and Autonomous Workers) **MUST READ AND STRICTLY COMPLY** with the standards set forth in this document before accepting, researching, or executing any code implementation or feature request in the Võ Lâm Truyền Kỳ 2 client rebuilding project (`RustClient`).
> Jumping directly into writing code without completing the thorough research and detailed task documentation phase is strictly forbidden.

---

## 0. Mandatory Language Directive: All Documentation in English

> [!IMPORTANT]
> **MANDATORY POLICY FOR ALL FUTURE WORK:**
> From this point forward, **ALL newly created documents, task files (`docs/tasks/**`), architecture documents, design proposals, review reports, git commit messages, code comments, and bug fix logs MUST be written in ENGLISH.**
> Vietnamese or other languages are only retained when quoting original game assets, Chinese/Vietnamese string encodings, legacy paths, or historical research findings.

---

## 1. Strict Execution Flow for Feature Delivery

Whenever a user requests the implementation of a feature or subsystem, the AI Agent must strictly follow this sequential flow:

```mermaid
flowchart TD
    STEP1["STEP 1: Read Overall Architecture<br/>docs/00_INDEX_AND_ARCHITECTURE.md<br/>Identify layer position, dependencies & target crate"]
    STEP2["STEP 2: Read High-Level Feature Doc<br/>docs/features/FEAT-XX-*.md<br/>Understand feature scope & initial risks"]
    STEP3["STEP 3: Deep Research via /reverse-engineer-anything<br/>Decompile original binaries, inspect packets & settings<br/>Decompose into Phases & create docs/tasks/FEAT-XX/Task-XX-YY.md"]
    STEP4["STEP 4: STOPPING POINT 1 - PLAN REVIEW GATE<br/>Stop, present complete task list, ACs & solution to User<br/>STRICTLY DO NOT CODE WITHOUT EXPLICIT APPROVAL"]
    STEP5["STEP 5: Create New Branch & Implement Tasks<br/>Create branch feat/FEAT-XX-* branching from main<br/>Code with 'Think First - Code Later', pass tests & commit"]
    GATE_TASK["STOPPING POINT AFTER EACH TASK (TASK REVIEW GATE)<br/>Report task outcome. STRICTLY DO NOT START NEXT TASK<br/>Proceed only after User gives explicit consent"]
    STEP6["STEP 6: STOPPING POINT 2 - FEATURE COMPLETION REVIEW GATE<br/>Complete 100% tasks, run full audit, report to User for review<br/>STRICTLY DO NOT MERGE WITHOUT EXPLICIT USER CONSENT"]
    STEP7["STEP 7: Merge into main Branch<br/>Only when User confirms approval, merge feature branch into main"]

    STEP1 --> STEP2
    STEP2 --> STEP3
    STEP3 --> STEP4
    STEP4 -->|Only when User approves plan| STEP5
    STEP5 --> GATE_TASK
    GATE_TASK -->|Remaining tasks & User approves next task| STEP5
    GATE_TASK -->|All tasks completed & tests green| STEP6
    STEP6 -->|Only when User reviews & approves merge| STEP7
```

---

## 2. Details of Mandatory Steps

### Step 1: Read the System Architecture Index
- **Required Document:** [`docs/00_INDEX_AND_ARCHITECTURE.md`](file:///d:/Games/Volam/RustClient/docs/00_INDEX_AND_ARCHITECTURE.md).
- **Objective:** Identify which of the 7 architecture layers the feature belongs to, its home crate inside `crates/`, and which crates depend on it.
- **Token Efficiency:** Only read the sections relevant to the target subsystem. Do not load the entire file unless necessary.

---

### Step 2: Read the High-Level Feature Document
- **Document:** The corresponding file in [`docs/features/FEAT-XX-*.md`](file:///d:/Games/Volam/RustClient/docs/features/).
- **Critical Note:** The `FEAT-XX` documents are high-level frameworks outlining scope, risks, and initial ideas.
- **Requirement:** Never treat task outlines in `FEAT-XX` as final specifications ready for immediate coding. Deep research in Step 3 is mandatory.

---

### Step 3: Deep Reverse Engineering Research & Task Decomposition
Before writing any code:
1. **Activate `/reverse-engineer-anything` skill within strict directory bounds:**
   - **The ONLY target version is the 2021 release.**
   - **Mandatory Original Client Directory:** `D:\Games\Volam\Client-2021-Offline-Original` — Inspect original binaries (`z.exe`, `SO2Game.exe`, etc.), core DLLs (`engine.dll`, `Shiina.dll`, `represent3.dll`, `rainbow.dll`, `sound.dll`, `lualibdll.dll`), and real data assets (`.pak`, `.spr`, `.wor`/`.map`, `settings/*.txt`).
   - **Reference GameServer Directory (only when server-side packet/settings cross-check is required):** `D:\Games\Volam\Dev2021\GameServer2021`.
   - > [!CAUTION]
     > **MANDATORY DIRECTORY RESTRICTION:** Agents are **STRICTLY PERMITTED** to inspect only the user-designated directories (`D:\Games\Volam\Client-2021-Offline-Original` and `D:\Games\Volam\Dev2021\GameServer2021`). **NEVER attempt to search external directories** (such as 2008, 2017, or outside paths), as their data formats and offsets diverge from the 2021 target.
2. **Decompose into Evolution Phases if the feature is large:**
   - If a feature is broad (e.g., FEAT-06 Map Render, FEAT-07 Animation, FEAT-13 Skills), decompose into phases (e.g., Phase 1: Data parsing; Phase 2: Minimal render/logic pipeline; Phase 3: Extended features; Phase 4: Performance optimization).
3. **Establish Detailed Task Documents `Task-XX-YY.md` (in English):**
   - Create directory: `docs/tasks/FEAT-XX/` (where `XX` is the 2-digit feature code, e.g., `FEAT-01`).
   - Create task files: `Task-XX-YY.md` (where `YY` is the task sequence, e.g., `Task-01-01.md`).
   - Each task file must strictly follow [`docs/tasks/TASK_TEMPLATE.md`](file:///d:/Games/Volam/RustClient/docs/tasks/TASK_TEMPLATE.md), including:
     - Specific objective and technical context extracted from original binaries/settings.
     - Exact inputs (sample files, struct offsets, packet opcodes).
     - Concrete outputs in `crates/jx2-...`.
     - Detailed requirements and edge cases.
     - **Acceptance Criteria (AC / DoD)** with concrete, verifiable tests.
     - Automated test command (`cargo test`).
     - **Living Bug Fix Log:** Whenever bugs or adjustments arise, record the problem, root cause, and fix directly in this file.
4. **Token-Efficient Indexing:**
   - Each `docs/tasks/FEAT-XX/` folder must maintain an `INDEX.md` listing tasks, status (`[ ]`, `[/]`, `[x]`), and a one-sentence summary.
   - Maintain the global tracking table in [`docs/tasks/MASTER_TASK_INDEX.md`](file:///d:/Games/Volam/RustClient/docs/tasks/MASTER_TASK_INDEX.md).
   - When an AI Agent starts a session, it **ONLY reads `INDEX.md`** to locate the target task, then **loads ONLY the corresponding `Task-XX-YY.md`**, saving 80-90% token context!

---

### Step 4: MANDATORY STOPPING POINT 1 — Plan Review Gate
> [!CAUTION]
> **PREREQUISITE:** After completing Step 3 (deep research and creating all `Task-XX-YY.md` files), **THE AI AGENT MUST STOP IMMEDIATELY.**
> 
> **Writing any implementation code at this point without approval is strictly prohibited.**

The agent must:
1. Clearly present to the user:
   - Summary of binary and asset findings.
   - Task breakdown table from `docs/tasks/FEAT-XX/INDEX.md` with estimated hours and ACs.
   - Proposed first task to execute.
2. Request explicit approval (e.g., *"Do you approve this plan and task breakdown so we can begin implementing Task-XX-01?"*).
3. **Proceed to Step 5 ONLY when the user explicitly grants approval.**

---

### Step 5: Create New Feature Branch & Implement ("Think First - Code Later")
> [!IMPORTANT]
> **MANDATORY GIT BRANCH RULE:** For every feature implementation, the agent **MUST CREATE A NEW BRANCH** from `main` (e.g., `git checkout -b feat/FEAT-XX-<short-name>`).
> Never write code directly on `main`.

1. **Branch Initialization:**
   - Ensure `main` is clean: `git checkout main`.
   - Create and checkout feature branch: `git checkout -b feat/FEAT-XX-<feature-name>`.
2. **Execute Tasks Following "Think First - Code Later":**
   - Maximize upfront design and evaluation before coding.
   - Decision criteria:
     1. **High Performance:** Zero-copy, cache locality, SIMD, safe concurrency.
     2. **Fewest Bugs / Memory-Safe:** Leverage Rust's type system (`enum`, `Option`, `Result`) for compile-time safety.
     3. **Extensibility:** Support future features without breaking existing code.
     4. **Maintainability:** Clean code, modular architecture, documented functions.
     5. **Development Velocity:** Avoid unnecessary overengineering (KISS principle).
   - Write automated tests (`cargo test`), run linters (`cargo clippy`), test with real client assets, and document everything.
   - Make clean commits for each completed task.
3. **MANDATORY STOPPING POINT AFTER EACH TASK (TASK REVIEW GATE):**
   > [!CAUTION]
   > **TASK-BY-TASK APPROVAL RULE:** After completing EACH task (100% tests pass, living bug fix log updated, status `[x]` checked in `INDEX.md`, and git committed):
   > 
   > **THE AI AGENT MUST STOP COMPLETELY.**
   > 
   > The agent must:
   > 1. Briefly report task outcomes (test results, files created/modified).
   > 2. **ASK FOR USER APPROVAL** before starting the next task.
   > 3. **NEVER start the next task without user consent.**

#### Modern Rust Performance Upgrades over Legacy Kingsoft Client (2005-2008):
The original Kingsoft client carried technical limitations of the 32-bit era. In Rust, we apply modern best practices:

| Subsystem | Legacy Kingsoft Limitation (2005-2008) | Modern Rust Optimization (2024+) |
| :--- | :--- | :--- |
| **VFS Data Access** | Win32 `ReadFile` in small blocks, continuous heap allocations | `memmap2` memory mapping, zero-copy string slices (`&str`), parallel loading via `rayon`. |
| **Graphics Rendering** | DirectX 9 fixed-function pipeline, single quad draw calls causing CPU bottlenecks | Modern `wgpu` (DirectX 12 / Vulkan / Metal), Instanced Batch Rendering merging thousands of quads into 1 draw call. |
| **Networking & Sockets** | Synchronous Winsock2 or `WSAAsyncSelect` bound to Win32 message pump, causing stutter | Asynchronous `tokio` runtime, background I/O thread independent of render tick, lock-free ring buffers. |
| **Memory Management** | Raw C++ pointers (`void*`, `reinterpret_cast`), fixed static arrays (`Npc[1024]`) vulnerable to buffer overflow | Generational indexing (`SlotMap`) preventing use-after-free, dynamic bounds. |
| **Text Localization** | Legacy Windows GDI font rendering, patched 1-byte TCVN3 encoding, broken fonts on Linux/macOS | Cross-platform TrueType rasterization (`ab_glyph`/`cosmic-text`), 100% internal UTF-8 normalization. |
| **Audio** | Legacy DirectSound 8, thread blocking during WAV loads | Lock-free streaming audio engine (`kira`/`rodio`) on a dedicated audio thread. |
| **User Interface (UI)** | Complex polymorphic C++ pointer tree, modal window conflicts causing crashes on Esc | Data-driven UI widget tree, safe exclusive modal management (`SmartEsc`). |
| **Operating System** | 100% locked to 32-bit Windows PE x86 | Clean Hardware Abstraction Layer (HAL), native compilation for Windows x64, Linux (Steam Deck), and macOS. |

---

### Step 6: MANDATORY STOPPING POINT 2 — Final Feature Review Gate
> [!CAUTION]
> **PREREQUISITE:** After completing all tasks for a feature, **THE AI AGENT MUST STOP COMPLETELY.**
> 
> **Merging the feature branch into `main` without explicit user approval is strictly prohibited.**

The agent must:
1. Ensure all technical criteria are 100% fulfilled:
   - All unit & integration tests pass (`cargo test`).
   - Linter is clean (`cargo clippy -D warnings`).
   - All tasks in `docs/tasks/FEAT-XX/` are documented and marked `[x]`.
2. Present a comprehensive summary report to the user:
   - Completed modules and capabilities on the feature branch.
   - Verification test results and asset parity validation.
   - Summary of changed files (`git diff --stat main`).
3. Request explicit user review:
   > *"Feature `FEAT-XX` has completed all tasks and passed 100% of test suites on branch `<branch-name>`. Please review the changes. If approved, I will proceed to merge this branch into `main`."*
4. **Stop and wait for user response.**

---

### Step 7: Merge into `main` After Approval
Only after the user explicitly responds with approval / "OK":
1. Switch to `main`: `git checkout main`.
2. Merge the feature branch: `git merge feat/FEAT-XX-<feature-name>`.
3. Run verification test suite on `main` (`cargo test`) to guarantee no regression.
4. Report successful merge completion to the user.

---

## 3. Git Branch Management & Merge Standards

| Process | Git Commands | Mandatory Rule |
| :--- | :--- | :--- |
| **1. Start Feature** | `git checkout main`<br/>`git checkout -b feat/FEAT-XX-<feature-name>` | Branch off `main`. Follow `feat/FEAT-XX-...` convention. **Never code directly on `main`.** |
| **2. Commit Each Task** | `git add <files>`<br/>`git commit -m "feat(FEAT-XX): <task description>"` | Commit after task completion and green tests. Use Conventional Commits in English.<br/>**MUST STOP AND ASK USER before starting next task.** |
| **3. Report Completion** | `git status`<br/>`git diff --stat main` | **STOP COMPLETELY.** Present summary for user review. Never merge unilaterally! |
| **4. Merge Post-Approval** | `git checkout main`<br/>`git merge feat/FEAT-XX-<feature-name>` | Run only when user confirms approval. |

---

## 4. Mandatory Checklists Before Requesting Review & Merge

### A. Per-Task Internal Checklist:
- [ ] Automated unit or integration tests verify the capability **at the correct assembly seam**.
- [ ] `cargo clippy` and `cargo test` pass 100% with zero warnings.
- [ ] Verified with real assets from `D:\Games\Volam\Client-2021-Offline-Original`.
- [ ] **All 5 DoD Questions** in [`docs/ENGINEERING_QUALITY_GATE.md`](file:///d:/Games/Volam/RustClient/docs/ENGINEERING_QUALITY_GATE.md) §2 are answered with evidence in the task doc.
- [ ] **Wiring Inventory (§6)** has no blank "Who calls in production" entries.
- [ ] Acceptance criteria, completion date, and bug fix log updated in `docs/tasks/FEAT-XX/Task-XX-YY.md`.
- [ ] Status updated to `[x]` in `docs/tasks/FEAT-XX/INDEX.md` and `docs/tasks/MASTER_TASK_INDEX.md`.
- [ ] Git commit created using English Conventional Commits.
- [ ] **STOPPED AND REPORTED TO USER; RECEIVED APPROVAL BEFORE PROCEEDING TO NEXT TASK.**

### B. Full-Feature Merge Checklist (Prior to Merging into `main`):
- [ ] 100% of tasks in `docs/tasks/FEAT-XX/` are marked `[x]`.
- [ ] `cargo test --all` passes 100% across the workspace.
- [ ] Audit per §9 of Quality Gate completed (every new `pub fn` has real callers, no fake tests, no unhandled fields).
- [ ] Currently checked out on the feature branch (`feat/FEAT-XX-...`).
- [ ] **Presented comprehensive report and received explicit user approval to merge into `main`.**

---

## 5. Mandatory Engineering Quality Gate — "Green Tests ≠ Done"

> [!CAUTION]
> **REAL INCIDENT (2026-11-08):** `FEAT-10` was merged with *"10/10 tasks ✅"*, `cargo test`
> **315 tests green / 0 failed**, `clippy -D warnings` clean — yet immediately `Task-10-11` found
> **8 real bugs** (4 Critical/High). Green tests do **not** prove feature functionality.

Full reference + case study + review checklist: [`docs/ENGINEERING_QUALITY_GATE.md`](file:///d:/Games/Volam/RustClient/docs/ENGINEERING_QUALITY_GATE.md). Summary of **mandatory rules**:

### 5.1. 5 DoD Questions (Must answer with evidence before ticking `[x]`)

1. **Who calls this API in production?** State the real call chain (`main → A::f → B::g`). If only test/example calls it ⇒ **orphaned capability**, not done.
2. **Is there a test at the correct assembly seam?** Bugs occur at seams ⇒ tests must span the seam.
3. **Does the test assert observable outcomes or re-assert code?** ("remaining screens are `[A, B]`", "window moved to `(30, 15)`", "draw list contains text X") — do not assert `len()` or freshly calculated return values.
4. **Is any field/state set but never read?** Rust does **not** warn about unused `pub` fields. If no consumer exists yet ⇒ do not add, or add `todo!()` + subtask issue.
5. **Do doc comments match function behavior?** Comments must accurately describe what the code executes.

### 5.2. Three Anti-Recurrence Invariant Rules

- **Scan Invariants:** When fixing an identifier/key/truth mismatch ⇒ express the invariant in one sentence, `rg` the entire codebase, fix **all** occurrences, add `// INVARIANT:` comments and guarding tests.
- **Single Source of Truth:** Never store the same truth in two places and synchronize manually. State associated with a `WidgetId` must live with its widget tree.
- **Technical Debt Must Have an Issue Code:** Never write "good enough for demo" and still tick AC `[x]`; require `// TODO(FEAT-XX-YY)` + a tracked subtask in `INDEX.md`.

### 5.3. Three Forbidden Fake Test Patterns

| Pattern | Sign | Replace With |
| :--- | :--- | :--- |
| **Vacuous** | Asserting a default value that code never sets (feature unwired) | Two-sided test: active when condition met, **inactive** when blocked |
| **Self-referential** | Asserting on the newly created object itself | Asserting on observable side-effects after the operation |
| **Bug-locking** | Asserting current buggy behavior despite conflicting spec | Write tests from spec/AC; log behavior changes in the bug log |

> Golden rule: **A test must fail when the bug returns.** If you cannot describe "what bug makes this test red", the test is useless.

---

## 6. Mandatory Rules for Binary Research (Reverse Engineering)

Before concluding *"cannot be read / not found / packed so impossible"*, agents **must** follow [`docs/REVERSE_ENGINEERING_WORKFLOW.md`](file:///d:/Games/Volam/RustClient/docs/REVERSE_ENGINEERING_WORKFLOW.md) and the RE guidelines in [`AGENTS.md`](file:///d:/Games/Volam/RustClient/AGENTS.md).

Summary: Inventory **all** binaries → prioritize unpacked binaries (`Shiina.dll`, `represent3.dll`, `Engine.dll`) → verify "packed" status with PE evidence → extract readable headers (imports/resources) → employ dynamic tools (Frida) when needed → record findings with SHA-256, offsets, and reproducible commands.
