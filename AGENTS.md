# DEVELOPMENT RULES & MANDATORY INSTRUCTIONS FOR AGENTS

> [!IMPORTANT]
> Every AI Agent participating in the project MUST strictly follow 100% of the rules in this document before performing any task.

---

### 🌐 MANDATORY LANGUAGE DIRECTIVE: ALL NEW DOCUMENTATION IN ENGLISH
> [!IMPORTANT]
> **MANDATORY POLICY FOR ALL AGENTS:**
> From this point forward, **ALL newly created documents, task specifications (`docs/tasks/**`), architecture documents, plans, review reports, git commit messages, code comments, and bug fix logs MUST be written in ENGLISH.**
> Vietnamese or other languages are only kept when quoting original game terms, legacy resource paths, or historical references.

---

### Summary of Mandatory Workflow & Git Branch Management:
1. **Step 1 (ROUTE BY TASK TYPE):** Identify your task type and read **only** its process document — do not read the others. Every agent also reads the system architecture at [`docs/00_INDEX_AND_ARCHITECTURE.md`](file:///d:/Games/Volam/RustClient/docs/00_INDEX_AND_ARCHITECTURE.md) once.

   | Task type | Read only this process document |
   | :--- | :--- |
   | **Implement a task** | [`docs/02_TASK_EXECUTION_FRAMEWORK.md`](file:///d:/Games/Volam/RustClient/docs/02_TASK_EXECUTION_FRAMEWORK.md) + the task document itself |
   | **Review a task's output** | [`docs/03_REVIEW_PROCESS.md`](file:///d:/Games/Volam/RustClient/docs/03_REVIEW_PROCESS.md) |
   | **Review a feature** | [`docs/04_FEATURE_REVIEW_PROCESS.md`](file:///d:/Games/Volam/RustClient/docs/04_FEATURE_REVIEW_PROCESS.md) |
   | **Create tasks (planning)** | [`docs/05_TASK_CREATION.md`](file:///d:/Games/Volam/RustClient/docs/05_TASK_CREATION.md) |
   | **Execute a research task** | [`docs/06_RESEARCH_TASK_FRAMEWORK.md`](file:///d:/Games/Volam/RustClient/docs/06_RESEARCH_TASK_FRAMEWORK.md) + the research task document itself |

   Beyond your process document, read only what it directs you to (the feature doc, the task's evidence files, the Quality Gate section it cites). Reading everything is a defect: it poisons context with rules written for other roles.
2. **Step 2:** Read the corresponding high-level feature doc at [`docs/features/FEAT-XX-*.md`](file:///d:/Games/Volam/RustClient/docs/features/), as your process document directs.
3. **Step 3:** Deep dive into original binaries, packets, and settings using `/reverse-engineer-anything`. Record the findings as evidence files in `docs/evidence/` (project-wide; format in `docs/evidence/README.md`), then establish task files per [`docs/05_TASK_CREATION.md`](file:///d:/Games/Volam/RustClient/docs/05_TASK_CREATION.md). Findings live in evidence files, never inside task documents. All new documents MUST be written in English.
4. **Step 4 (STOPPING POINT 1 - PLAN REVIEW GATE):** Stop completely, present the full plan and task breakdown for user review. **Strictly DO NOT write any code without explicit approval.**
5. **Step 5 (CREATE BRANCH & IMPLEMENT TASKS ONE BY ONE):** Once approved, **a new branch branched from `main` is mandatory** for the feature (e.g., `git checkout -b feat/FEAT-XX-<feature-name>`). Never code directly on `main`. Apply the **"Think First - Code Later"** philosophy: implement each task, pass **scoped verification** on affected crates/modules/test targets only (per [`docs/ENGINEERING_QUALITY_GATE.md`](file:///d:/Games/Volam/RustClient/docs/ENGINEERING_QUALITY_GATE.md) §8 — do not run `cargo test --workspace` per routine task), commit with clear English messages, and update the task log. **SPECIAL REQUIREMENT: After finishing each task, STOP COMPLETELY AND ASK FOR USER APPROVAL before starting the next task.**
6. **Step 6 (STOPPING POINT 2 - FEATURE COMPLETION REVIEW GATE):** After all tasks for a feature are completed, run the full workspace verification gate (`cargo nextest run --workspace` + `cargo test --workspace --doc` — fallback `cargo test --workspace` — plus `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check`) as part of Feature Review ([`docs/04_FEATURE_REVIEW_PROCESS.md`](file:///d:/Games/Volam/RustClient/docs/04_FEATURE_REVIEW_PROCESS.md)), **stop completely**, present the completion report, and request user review of all changes. **Strictly DO NOT merge without explicit user consent.**
7. **Step 7 (MERGE TO MAIN):** Only when the user responds with "OK"/approval, proceed to merge the feature branch into `main`.

---

## Review Finding Triage & Sub-Task Naming (MANDATORY)

> **Policy enacted `2026-11-11`; restructured `2026-11-14`.** A review is not complete until every finding is validated and allocated.
> Review findings must directly generate atomic remediation sub-task files (`Task-XX-YY-ZZ.md`) without creating standalone review documents (the one exception is the feature review record, see `docs/04_FEATURE_REVIEW_PROCESS.md`).
> Naming and severity allocation live in exactly one place: [`docs/02_TASK_EXECUTION_FRAMEWORK.md`](file:///d:/Games/Volam/RustClient/docs/02_TASK_EXECUTION_FRAMEWORK.md) section 6. Triage workflow: task reviews in [`docs/03_REVIEW_PROCESS.md`](file:///d:/Games/Volam/RustClient/docs/03_REVIEW_PROCESS.md), feature reviews in [`docs/04_FEATURE_REVIEW_PROCESS.md`](file:///d:/Games/Volam/RustClient/docs/04_FEATURE_REVIEW_PROCESS.md). Task format: [`docs/05_TASK_CREATION.md`](file:///d:/Games/Volam/RustClient/docs/05_TASK_CREATION.md).

---

## Documentation Ownership & Token-Efficient Navigation (MANDATORY)

0. **Four layers, one home each (enacted `2026-11-14`).** Every fact lives in exactly one layer: **Status** → the feature `INDEX.md` (and counts in `MASTER_TASK_INDEX.md`); **Evidence/findings** → `docs/evidence/` (project-wide, shared across features); **Execution** → the task document (steps and gates only); **History** → git commits. A document that needs a fact from another layer links to it; it never copies it.
1. **Master index = aggregate counts and navigation only.** Keep `docs/tasks/MASTER_TASK_INDEX.md` to one row per feature, project totals, feature-index links, and brief navigation instructions. Do not add individual task results, review verdicts, finding descriptions, test output, commit histories, milestone narratives, or count-change logs. When a validated bug requires a task, allocate it per [`docs/02_TASK_EXECUTION_FRAMEWORK.md`](file:///d:/Games/Volam/RustClient/docs/02_TASK_EXECUTION_FRAMEWORK.md) section 6, add its feature-index entry, and update the master counts only.
2. **Feature indexes follow the same compact-index rule.** Keep `FEAT-XX/INDEX.md` to task IDs, short titles, task-document links, current statuses, aggregate counts, and brief dependency/ownership navigation. Use one row per task; update the existing row and counts rather than appending a history. Do not include architecture/specification prose, research evidence, risk matrices, bug descriptions, review verdicts, test results, commit histories, session logs, or count-change narratives. Requirements and detailed results belong in the owning evidence file or task document. Read the active task directly; consult its linked evidence only when needed. If navigation/statuses/counts do not change, leave both indexes untouched.
3. **Evidence lives in `docs/evidence/` — project-wide, one file per subject, write-once.** Format and rules: `docs/evidence/README.md`. New findings from any work (planning, implementation, reviews) are written there, before any task that relies on them is created. Corrections are dated addenda appended to the evidence file; the original text is never rewritten. Task documents link evidence and quote only the minimal slice a step cannot be executed without.
4. **`RE-FINDINGS.md` files are frozen legacy research.** The existing `docs/tasks/FEAT-*/RE-FINDINGS.md` (and `GHIDRA-FINDINGS.md`) are planning-stage documents from before the evidence convention. They are never updated again — not during implementation, bug fixes, reviews, or completion. Anything they got wrong is corrected by an addendum in the superseding evidence file under `docs/evidence/`, not by editing them.
5. **Task documents stay thin.** A task document contains its steps, STOP conditions, guardrails, and `Done when` checklist — nothing else. Discoveries made while implementing go to `docs/evidence/` (rule 3), outcomes go to the `INDEX.md` status and one `Log` line in the task; neither justifies growing the task document into a report.
6. **These ownership rules supersede older update checklists.** A historical task/AC requesting a `RE-FINDINGS.md` update, a log narrative, or a feature/master-index result summary must use the evidence file and index instead. Do not create duplicate logs or extra tasks solely to maintain those obsolete documentation requirements.

---

## Mandatory Quality Gate — "Green Tests ≠ Done"

> **Real Incident (2026-11-08):** `FEAT-10` was merged with the claim *"10/10 tasks ✅"*, **315 green tests / 0 failed**, `clippy -D warnings` clean — yet `Task-10-11` uncovered **8 real bugs** (4 Critical/High), and `Task-10-12` discovered another **7 bugs** (2 HIGH) even though Task-10-11 had also checked all ACs.
> The root cause was not "sloppy line-by-line coding" but 5 repeating mechanisms: **orphaned capabilities** (feature has tests but no caller in production), **two sources of truth**, **patching at point of detection without invariant scanning**, **self-referential / bug-locking tests**, and **correct patch at the wrong seam** (tests stayed in the same layer without bridging CPU↔GPU, hit-test normal↔interactive, comment↔code, widget↔sibling).
>
> **MANDATORY READING:** [`docs/ENGINEERING_QUALITY_GATE.md`](file:///d:/Games/Volam/RustClient/docs/ENGINEERING_QUALITY_GATE.md).

**5 DoD Questions — the single normative text lives in [`docs/ENGINEERING_QUALITY_GATE.md`](file:///d:/Games/Volam/RustClient/docs/ENGINEERING_QUALITY_GATE.md) section 2; do not restate them here or anywhere else.** In practice an agent meets them as the `Done when` checklist of its task document, which is written so that every box checked means the corresponding DoD question is answered with evidence. Reviewers verify the boxes; they do not ask for separate DoD prose.

**3 Anti-Recurrence Rules:** (a) Fix a key/identifier error ⇒ state the invariant + `rg` entire repo + fix all instances; (b) Single source of truth, never store in 2 places and sync manually; (c) Technical debt must have a tracked issue code (`// TODO(FEAT-XX-YY)` + subtask in index), never just prose in reports.

---

## Code Comments — Self-Explanatory Code First (MANDATORY)

> **Why:** Code changed, comments didn't, and outdated comments now mislead readers. A wrong comment is worse than none.

1. **Code explains itself.** Use clear names, small functions, named constants, and types instead of comments. If code needs a comment to be understood, rename or restructure it first.
2. **Comment only the *why*, never the *what*.** Allowed: non-obvious intent, invariants, workarounds, legacy-binary quirks (cite the evidence file, e.g. `// See docs/evidence/<subject>.md`), safety (`// SAFETY:`), and tracked debt (`// TODO(FEAT-XX-YY)`).
3. **Keep it short.** One line is the default. No banners, no multi-paragraph essays, no restating the signature in doc comments. Findings, history, and reasoning belong in `docs/evidence/` or git commits, not in code.
4. **Forbidden:** comments that restate the code, commented-out code, change logs / task narratives (`// Fixed in Task-13-05`, `// Added for review finding`), and stale TODOs without a tracked ID.
5. **Change the code ⇒ update or delete its comment in the same commit.** When touching a file, remove nearby comments that are wrong or noise. Reviewers treat an outdated or redundant comment as a finding.

---

## Mandatory Rules for Reverse Engineering (RE) — Preventing False Conclusions

> **Real Incident (2026-11):** An agent previously concluded *"color table could not be found, had to infer"* (in reality, the 44-color table was in Shiina.dll), and *"z.exe is packed so it cannot be extracted"* (in reality, only 3/28 binaries were packed; Shiina.dll, represent3.dll, Engine.dll are uncompressed; z.exe still exposes imports/resources/version info).
> Full workflow + 28 binary inventory: [`docs/REVERSE_ENGINEERING_WORKFLOW.md`](file:///d:/Games/Volam/RustClient/docs/REVERSE_ENGINEERING_WORKFLOW.md).

1. **Never conclude "does not exist / impossible"** without checking **all** .exe/.dll files in the client directory and testing **ASCII + UTF-16LE + GBK** across entire files (including .rsrc, .data, overlay).
2. **Always inspect UNPACKED binaries first:** Shiina.dll (TCVN3, GBK, 44 colors, rich-text, encoded text), represent3.dll (font/text config, ASF loader, GDI), Engine.dll (network/Lua). These hold almost all engine logic.
3. **Claiming "packed" requires PE evidence** (≥3 indicators): unnamed/RWX section, entropy ≥ 7.9, raw_size ≪ virtual_size, entrypoint in data section, packer signature strings (Enigma/Themida/VMProtect…). Record evidence in the subject's file under `docs/evidence/`.
4. **Packed binaries still yield partial data:** import table, export table, resource/version info, overlay, UTF-16 strings in .rsrc. Never ignore them.
5. **Absence of a decompiler is no excuse to stop:** use objdump -d/-p (readily available), scan E8 rel32 / FF 15 for xrefs; or use Ghidra with GHIDRA_INSTALL_DIR (Ghidra 12.1.x) / rizin via REA_RIZIN_COMMAND.
6. **When static analysis stalls, use dynamic:** local Frida is available (start_frida_session / instrument_with_frida) — spawn/attach, hook exports (e.g., TEncodeText), dump modules post-unpack; document anti-dump limitations.
7. **Every conclusion must include reproducible evidence:** SHA-256, file offset/VA, commands/scripts run, confidence level (observed/derived/inferred).
8. **Double-negation rule:** a "0 hits" result must be confirmed by **≥2 independent methods** (byte scan + disassembly, or 2 encoding formats) before stating "does not exist"; if still not found, record **"not yet observed + hypothesis + verification plan"**, strictly never "impossible".
9. **Document corrections** as dated addenda in the owning evidence file whenever past conclusions are found wrong — never silently overwrite.
10. **Note binary origin & canonical unpacked binary:** `z.exe` in the current client is a repack **"JX2-VIP-2022" (TuyetPhanIT)** protected by Enigma, not the official VNG client; do not equate its modified behaviors with the official release when concluding gameplay rules. For static analysis of the unpacked executable, **ALWAYS use `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`** (`19,681,280` bytes, `SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`), never any other copy.
11. **Live test VM credentials (gitignored):** When inspecting the live GameServer VM or capturing network traces, read connection details from the gitignored root file `.vm-credentials.local` (see [`docs/REVERSE_ENGINEERING_WORKFLOW.md`](file:///d:/Games/Volam/RustClient/docs/REVERSE_ENGINEERING_WORKFLOW.md) §1.3). Never copy credentials into tracked docs, code, or commits.

---

## Git Command Reference

| Workflow Phase | Git Commands | Mandatory Invariant |
| :--- | :--- | :--- |
| **1. Start Feature** | `git checkout main`<br/>`git checkout -b feat/FEAT-XX-<feature-name>` | Branch off `main`. Follow `feat/FEAT-XX-...` convention. **Never code directly on `main`.** |
| **2. Commit Each Task** | `git add <files>`<br/>`git commit -m "feat(FEAT-XX): <task description>"` | Commit after green tests and updated bug log. Use Conventional Commits in English.<br/>**STOP AND ASK USER before starting next task.** |
| **3. Report Completion** | `git status`<br/>`git diff --stat main` | **STOP COMPLETELY.** Present summary for user review. Never merge unilaterally! |
| **4. Merge Post-Approval** | `git checkout main`<br/>`git merge feat/FEAT-XX-<feature-name>` | Run only when user explicitly confirms approval. |

---

## Modern Rust Upgrades vs. Legacy Kingsoft (Reference)

When rebuilding legacy subsystems, apply modern Rust patterns to eliminate 32-bit architectural bottlenecks:

| Subsystem | Legacy Kingsoft (2005-2008) | Modern Rust (2024+) |
| :--- | :--- | :--- |
| **VFS Data Access** | Win32 `ReadFile` in small blocks, continuous heap allocations | `memmap2` zero-copy mmap, parallel loading via `rayon` |
| **Graphics Rendering** | DirectX 9 fixed-function pipeline, single quad draw calls | `wgpu` (DX12/Vulkan/Metal), instanced batch rendering |
| **Networking** | Synchronous Winsock2 / `WSAAsyncSelect` bound to Win32 message pump | `tokio` async runtime, lock-free ring buffers |
| **Memory Management** | Raw C++ pointers, fixed static arrays (`Npc[1024]`) | Generational indexing (`SlotMap`), dynamic bounds |
| **Text Localization** | GDI bitmap fonts, 1-byte TCVN3 encoding | `ab_glyph`/`cosmic-text`, internal UTF-8 normalization |
| **Audio** | DirectSound 8, blocking WAV loads | `kira`/`rodio` lock-free streaming on a dedicated thread |
| **UI** | Polymorphic C++ pointer tree, modal crashes on Esc | Data-driven widget tree, `SmartEsc` modal management |
| **Platform** | 32-bit Windows PE x86 only | HAL abstraction: Windows x64, Linux (Steam Deck), macOS |
