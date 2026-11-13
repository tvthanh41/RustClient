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
1. **Step 1:** Read system architecture at [`docs/00_INDEX_AND_ARCHITECTURE.md`](file:///d:/Games/Volam/RustClient/docs/00_INDEX_AND_ARCHITECTURE.md). Then read **one** of the following based on task type:
   - **Implementation task** → [`docs/02_TASK_EXECUTION_FRAMEWORK.md`](file:///d:/Games/Volam/RustClient/docs/02_TASK_EXECUTION_FRAMEWORK.md)
   - **Review task** → [`docs/03_REVIEW_PROCESS.md`](file:///d:/Games/Volam/RustClient/docs/03_REVIEW_PROCESS.md)
2. **Step 2:** Read the corresponding high-level feature doc at [`docs/features/FEAT-XX-*.md`](file:///d:/Games/Volam/RustClient/docs/features/).
3. **Step 3:** Deep dive into original binaries, packets, and settings using `/reverse-engineer-anything`. Establish detailed task files as `docs/tasks/FEAT-XX/Task-XX-YY.md` with full requirements and Acceptance Criteria (AC). All new task files MUST be written in English.
4. **Step 4 (STOPPING POINT 1 - PLAN REVIEW GATE):** Stop completely, present the full plan and task breakdown for user review. **Strictly DO NOT write any code without explicit approval.**
5. **Step 5 (CREATE BRANCH & IMPLEMENT TASKS ONE BY ONE):** Once approved, **a new branch branched from `main` is mandatory** for the feature (e.g., `git checkout -b feat/FEAT-XX-<feature-name>`). Never code directly on `main`. Apply the **"Think First - Code Later"** philosophy: implement each task, pass tests, commit with clear English messages, and update the task log. **SPECIAL REQUIREMENT: After finishing each task, STOP COMPLETELY AND ASK FOR USER APPROVAL before starting the next task.**
6. **Step 6 (STOPPING POINT 2 - FEATURE COMPLETION REVIEW GATE):** After all tasks for a feature are completed, **stop completely**, present the completion report, and request user review of all changes. **Strictly DO NOT merge without explicit user consent.**
7. **Step 7 (MERGE TO MAIN):** Only when the user responds with "OK"/approval, proceed to merge the feature branch into `main`.

---

## Review Finding Triage & Sub-Task Naming (MANDATORY)

> **Policy enacted `2026-11-11`.** A review report is not complete until every finding is validated and allocated.
> Review findings must directly generate atomic remediation sub-task files (`Task-XX-YY-ZZ.md`) without creating standalone review documents.
> Refer to the exact triage rules and template at [`docs/03_REVIEW_PROCESS.md#L46`](file:///d:/Games/Volam/RustClient/docs/03_REVIEW_PROCESS.md#L46).

---

## Documentation Ownership & Token-Efficient Navigation (MANDATORY)

1. **Master index = aggregate counts and navigation only.** Keep `docs/tasks/MASTER_TASK_INDEX.md` to one row per feature, project totals, feature-index links, and brief navigation instructions. Do not add individual task results, review verdicts, finding descriptions, test output, commit histories, milestone narratives, or count-change logs. When a validated bug requires a task, create it under review triage rules ([`docs/03_REVIEW_PROCESS.md#L46`](file:///d:/Games/Volam/RustClient/docs/03_REVIEW_PROCESS.md#L46)), add its feature-index entry, and update the master counts only.
2. **Feature indexes follow the same compact-index rule.** Keep `FEAT-XX/INDEX.md` to task IDs, short titles, task-document links, current statuses, aggregate counts, and brief dependency/ownership navigation. Use one row per task; update the existing row and counts rather than appending a history. Do not include architecture/specification prose, research evidence, risk matrices, bug descriptions, review verdicts, test results, commit histories, session logs, or count-change narratives. Requirements and detailed results belong in the owning `Task-XX-YY[-ZZ].md` or source review. Read the active task directly; consult its linked review only when needed. If navigation/statuses/counts do not change, leave both indexes untouched.
3. **`RE-FINDINGS.md` is a planning-stage research document.** Keep only research not already covered elsewhere; replace covered packet layouts, field/state tables, formulas, evidence, and questions with direct links to their owning task/source. Do not preserve duplicate dumps or narratives. Update it only during feature planning. Once planning is complete, freeze it; implementation, bug fixes, reviews, and completion must not update it. An unfinished implementation does not reopen the research document.
4. **Post-planning discoveries and corrections stay with the task.** Record new binary evidence, corrected conclusions, unknown ownership, and bug triage in the active task's dated log or source review, citing the relevant frozen research section. Preserve correction provenance there; do not silently rewrite earlier research. Existing research corrections remain as historical evidence. Edit `RE-FINDINGS.md` again only within a newly authorized feature-planning phase.
5. **These ownership rules supersede older update checklists.** A historical task/AC requesting a post-planning `RE-FINDINGS.md` update or a feature/master-index result summary must use the task document instead. Do not create duplicate logs or extra tasks solely to maintain those obsolete documentation requirements.

---

## Mandatory Quality Gate — "Green Tests ≠ Done"

> **Real Incident (2026-11-08):** `FEAT-10` was merged with the claim *"10/10 tasks ✅"*, **315 green tests / 0 failed**, `clippy -D warnings` clean — yet `Task-10-11` uncovered **8 real bugs** (4 Critical/High), and `Task-10-12` discovered another **7 bugs** (2 HIGH) even though Task-10-11 had also checked all ACs.
> The root cause was not "sloppy line-by-line coding" but 5 repeating mechanisms: **orphaned capabilities** (feature has tests but no caller in production), **two sources of truth**, **patching at point of detection without invariant scanning**, **self-referential / bug-locking tests**, and **correct patch at the wrong seam** (tests stayed in the same layer without bridging CPU↔GPU, hit-test normal↔interactive, comment↔code, widget↔sibling).
>
> **MANDATORY READING:** [`docs/ENGINEERING_QUALITY_GATE.md`](file:///d:/Games/Volam/RustClient/docs/ENGINEERING_QUALITY_GATE.md).

**5 DoD Questions — Must be answered with concrete evidence before ticking AC `[x]`:**

1. **Who calls this API in production?** (State the actual call path; if only test/example calls it ⇒ **Not done**)
2. **Is there a test at the correct assembly layer?** (Bug is at the seam ⇒ test must be at the seam)
3. **Does the test assert observable outcomes or re-assert code?** (Do not assert `len()` or freshly constructed values)
4. **Is any field/state set but never read?** (Rust does **not** warn on neglected `pub` fields)
5. **Do doc comments match the function implementation?**

**3 Anti-Recurrence Rules:** (a) Fix a key/identifier error ⇒ state the invariant + `rg` entire repo + fix all instances; (b) Single source of truth, never store in 2 places and sync manually; (c) Technical debt must have a tracked issue code (`// TODO(FEAT-XX-YY)` + subtask in index), never just prose in reports.

---

## Mandatory Rules for Reverse Engineering (RE) — Preventing False Conclusions

> **Real Incident (2026-11):** An agent previously concluded *"color table could not be found, had to infer"* (in reality, the 44-color table was in Shiina.dll), and *"z.exe is packed so it cannot be extracted"* (in reality, only 3/28 binaries were packed; Shiina.dll, represent3.dll, Engine.dll are uncompressed; z.exe still exposes imports/resources/version info).
> Full workflow + 28 binary inventory: [`docs/REVERSE_ENGINEERING_WORKFLOW.md`](file:///d:/Games/Volam/RustClient/docs/REVERSE_ENGINEERING_WORKFLOW.md).

1. **Never conclude "does not exist / impossible"** without checking **all** .exe/.dll files in the client directory and testing **ASCII + UTF-16LE + GBK** across entire files (including .rsrc, .data, overlay).
2. **Always inspect UNPACKED binaries first:** Shiina.dll (TCVN3, GBK, 44 colors, rich-text, encoded text), represent3.dll (font/text config, ASF loader, GDI), Engine.dll (network/Lua). These hold almost all engine logic.
3. **Claiming "packed" requires PE evidence** (≥3 indicators): unnamed/RWX section, entropy ≥ 7.9, raw_size ≪ virtual_size, entrypoint in data section, packer signature strings (Enigma/Themida/VMProtect…). Record evidence in task doc.
4. **Packed binaries still yield partial data:** import table, export table, resource/version info, overlay, UTF-16 strings in .rsrc. Never ignore them.
5. **Absence of a decompiler is no excuse to stop:** use objdump -d/-p (readily available), scan E8 rel32 / FF 15 for xrefs; or use Ghidra with GHIDRA_INSTALL_DIR (Ghidra 12.1.x) / rizin via REA_RIZIN_COMMAND.
6. **When static analysis stalls, use dynamic:** local Frida is available (start_frida_session / instrument_with_frida) — spawn/attach, hook exports (e.g., TEncodeText), dump modules post-unpack; document anti-dump limitations.
7. **Every conclusion must include reproducible evidence:** SHA-256, file offset/VA, commands/scripts run, confidence level (observed/derived/inferred).
8. **Double-negation rule:** a "0 hits" result must be confirmed by **≥2 independent methods** (byte scan + disassembly, or 2 encoding formats) before stating "does not exist"; if still not found, record **"not yet observed + hypothesis + verification plan"**, strictly never "impossible".
9. **Document corrections** in the task doc whenever past conclusions are found wrong — never silently overwrite.
10. **Note binary origin & canonical unpacked binary:** `z.exe` in the current client is a repack **"JX2-VIP-2022" (TuyetPhanIT)** protected by Enigma, not the official VNG client; do not equate its modified behaviors with the official release when concluding gameplay rules. For static analysis of the unpacked executable, **ALWAYS use `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`** (`19,681,280` bytes, `SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`), never any other copy.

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
