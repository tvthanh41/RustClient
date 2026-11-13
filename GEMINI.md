# SUPPLEMENTARY DEVELOPMENT & ARCHITECTURE SPECIFICATIONS (GEMINI)
## Technical Execution Guide, Modernization Standards & Audit Checklists

> [!IMPORTANT]
> **COMPLEMENTARY DIRECTIVE:** This document provides the expanded technical guidelines, architecture governance, and audit checklists that complement [`AGENTS.md`](./AGENTS.md).
> All core mandates (English-only documentation, 7-step review gates, 5 DoD questions, and 10 binary research rules) are defined in [`AGENTS.md`](./AGENTS.md) and must be strictly followed.

---

## 1. Detailed Execution Flow for Feature Delivery

```mermaid
flowchart TD
    STEP1["STEP 1: Read Architecture<br/>docs/00_INDEX_AND_ARCHITECTURE.md<br/>Locate layer, dependencies & crate"]
    STEP2["STEP 2: Read Feature Spec<br/>docs/features/FEAT-XX-*.md<br/>Understand scope & risks"]
    STEP3["STEP 3: Reverse Engineer & Decompose<br/>Decompile 2021 assets & create tasks in English<br/>docs/tasks/FEAT-XX/Task-XX-YY.md"]
    STEP4["STEP 4: PLAN REVIEW GATE<br/>Stop completely, present task list & plan<br/>NO CODING WITHOUT USER APPROVAL"]
    STEP5["STEP 5: Create Branch & Implement<br/>git checkout -b feat/FEAT-XX-*<br/>Code with 'Think First - Code Later'"]
    GATE_TASK["TASK REVIEW GATE<br/>Report task result & STOP<br/>PROCEED ONLY WITH USER CONSENT"]
    STEP6["STEP 6: FEATURE COMPLETION REVIEW GATE<br/>Complete 100% tasks, run full audit<br/>NO MERGE WITHOUT EXPLICIT CONSENT"]
    STEP7["STEP 7: Merge into main<br/>Merge feat branch post-approval"]

    STEP1 --> STEP2
    STEP2 --> STEP3
    STEP3 --> STEP4
    STEP4 -->|User approves plan| STEP5
    STEP5 --> GATE_TASK
    GATE_TASK -->|Tasks remain & User approves| STEP5
    GATE_TASK -->|All tasks completed & tests green| STEP6
    STEP6 -->|User approves merge| STEP7
```

### Elaboration on Key Steps:
- **Step 1 (Architecture):** Consult [`docs/00_INDEX_AND_ARCHITECTURE.md`](file:///d:/Games/Volam/RustClient/docs/00_INDEX_AND_ARCHITECTURE.md). Read only the relevant layer to save tokens.
- **Step 2 (Feature Doc):** Review [`docs/features/FEAT-XX-*.md`](file:///d:/Games/Volam/RustClient/docs/features/). Treat as high-level guidance, not final task specifications.
- **Step 3 (Reverse Engineering & Decomposition):**
  - **Directory Restriction:** Only inspect `D:\Games\Volam\Client-2021-Offline-Original` and `D:\Games\Volam\Dev2021\GameServer2021`. Never search external 2008/2017 client folders. When analyzing unpacked client binaries, **strictly use `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`** (`19,681,280` bytes, `SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) per [`docs/REVERSE_ENGINEERING_WORKFLOW.md`](file:///d:/Games/Volam/RustClient/docs/REVERSE_ENGINEERING_WORKFLOW.md) §1.2.
  - **Decomposition:** If the scope exceeds 5 hours, split into Evolution Phases (e.g., Phase 1: Data parsing; Phase 2: Pipeline; Phase 3: Feature completion; Phase 4: Optimization).
  - **Task Docs:** Format according to [`docs/tasks/TASK_TEMPLATE.md`](file:///d:/Games/Volam/RustClient/docs/tasks/TASK_TEMPLATE.md).
  - **Review-derived sub-tasks:** Every review finding must be validated and triaged. High/Critical and Medium findings each get `Task-XX-YY-ZZ.md` (`TASK-XX-YY-ZZ`); all Low findings from the same review go into one consolidated batch task. The review document must carry the finding→task triage table. See [`docs/02_TASK_EXECUTION_FRAMEWORK.md`](file:///d:/Games/Volam/RustClient/docs/02_TASK_EXECUTION_FRAMEWORK.md) §6 and [`docs/ENGINEERING_QUALITY_GATE.md`](file:///d:/Games/Volam/RustClient/docs/ENGINEERING_QUALITY_GATE.md) §11.
  - **Token Optimization:** Keep feature `INDEX.md` to one row per task (ID, short title, link, current status), aggregate counts, and brief dependency/ownership navigation; keep [`docs/tasks/MASTER_TASK_INDEX.md`](file:///d:/Games/Volam/RustClient/docs/tasks/MASTER_TASK_INDEX.md) for aggregate counts and feature links only. Record task/review results in the owning task document or source review, never in either index. Update existing rows/counts instead of appending logs. `RE-FINDINGS.md` is updated only during feature planning and frozen afterward; subsequent evidence/corrections belong in task logs, per `AGENTS.md` documentation ownership rules. Agents load the feature index and active task doc; consult linked reviews only as needed.
- **Step 4 (Plan Review Gate):** Stop completely and present the plan to the User.
- **Step 5 (Implementation):** Create a new branch `feat/FEAT-XX-...` from `main`. Stop after each task for user approval.
- **Step 6 (Feature Completion Review Gate):** Ensure 100% tests green, clippy clean, and report full git diff summary to the User.
- **Step 7 (Merge to main):** Fast-forward or merge into `main` only after explicit user approval.

---

## 2. Modern Rust Performance Upgrades over Legacy Kingsoft (2005-2008)

When rebuilding legacy subsystems, apply modern Rust patterns to eliminate 32-bit architectural bottlenecks:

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

## 3. Git Command Reference & Workflow Matrix

| Workflow Phase | Git Commands | Mandatory Invariant |
| :--- | :--- | :--- |
| **1. Start Feature** | `git checkout main`<br/>`git checkout -b feat/FEAT-XX-<feature-name>` | Branch off `main`. Follow `feat/FEAT-XX-...` convention. **Never code directly on `main`.** |
| **2. Commit Each Task** | `git add <files>`<br/>`git commit -m "feat(FEAT-XX): <task description>"` | Commit after green tests and updated bug log. Use Conventional Commits in English.<br/>**STOP AND ASK USER before starting next task.** |
| **3. Report Completion** | `git status`<br/>`git diff --stat main` | **STOP COMPLETELY.** Present summary for user review. Never merge unilaterally! |
| **4. Merge Post-Approval** | `git checkout main`<br/>`git merge feat/FEAT-XX-<feature-name>` | Run only when user explicitly confirms approval. |

---

## 4. Mandatory Verification Checklists

### A. Per-Task Internal Checklist:
- [ ] Automated unit or integration tests verify the capability **at the correct assembly seam**.
- [ ] `cargo clippy` and `cargo test` pass 100% with zero warnings.
- [ ] Verified with real assets from `D:\Games\Volam\Client-2021-Offline-Original`.
- [ ] **All 5 DoD Questions** (defined in [`AGENTS.md`](./AGENTS.md) and [`docs/ENGINEERING_QUALITY_GATE.md`](./docs/ENGINEERING_QUALITY_GATE.md)) are answered with concrete evidence in the task doc.
- [ ] **Wiring Inventory** has zero blank "Who calls in production" entries.
- [ ] Review-derived tasks exist for every High/Medium finding (one task each) and one consolidated task for all Low findings; the source review has a triage table.
- [ ] Living bug fix log and acceptance criteria updated in `docs/tasks/FEAT-XX/Task-XX-YY.md`.
- [ ] Status marked `[x]` in `docs/tasks/FEAT-XX/INDEX.md`; affected feature counts and project totals updated in `docs/tasks/MASTER_TASK_INDEX.md` without adding a task/review summary.
- [ ] Clean git commit with English message.
- [ ] **STOPPED AND REPORTED TO USER; RECEIVED APPROVAL BEFORE STARTING NEXT TASK.**

### B. Full-Feature Merge Checklist (Prior to Merging into `main`):
- [ ] 100% of tasks in `docs/tasks/FEAT-XX/` are marked `[x]`.
- [ ] `cargo test --all` passes 100% across the workspace.
- [ ] Audit per §9 of Quality Gate completed (every new `pub fn` has real callers, no fake tests, no neglected fields).
- [ ] Checked out on the feature branch (`feat/FEAT-XX-...`).
- [ ] **Presented comprehensive report and received explicit user approval to merge into `main`.**

---

## 5. Forbidden Fake Test Anti-Patterns

Refer to [`docs/ENGINEERING_QUALITY_GATE.md`](./docs/ENGINEERING_QUALITY_GATE.md) §5. The following test patterns are strictly forbidden:

| Pattern | Sign | Replace With |
| :--- | :--- | :--- |
| **Vacuous** | Asserting a default value that code never sets (feature unwired) | Two-sided test: active when condition met, **inactive** when blocked |
| **Self-referential** | Asserting on the newly created object itself | Asserting on observable side-effects after the operation |
| **Bug-locking** | Asserting current buggy behavior despite conflicting spec | Write tests from spec/AC; log behavior changes in the bug log |

> Golden rule: **A test must fail when the bug returns.** If you cannot describe "what bug makes this test red", the test is useless.

---

## 6. Core Reference Documents

- **Language & Core Directives:** [`AGENTS.md`](./AGENTS.md)
- **Quality Gate & Seam Verification:** [`docs/ENGINEERING_QUALITY_GATE.md`](./docs/ENGINEERING_QUALITY_GATE.md)
- **Reverse Engineering Protocol & Binary Inventory:** [`docs/REVERSE_ENGINEERING_WORKFLOW.md`](./docs/REVERSE_ENGINEERING_WORKFLOW.md)
- **System Architecture (7 Layers):** [`docs/00_INDEX_AND_ARCHITECTURE.md`](./docs/00_INDEX_AND_ARCHITECTURE.md)
- **Task Specification Template:** [`docs/tasks/TASK_TEMPLATE.md`](./docs/tasks/TASK_TEMPLATE.md)
