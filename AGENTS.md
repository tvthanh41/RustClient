# DEVELOPMENT RULES & MANDATORY INSTRUCTIONS FOR AGENTS (ANTIGRAVITY)
## Full Details Available in GEMINI.md

> [!IMPORTANT]
> All mandatory guidelines, rules, and the **"Think First - Code Later"** protocol are specified in detail in [`GEMINI.md`](file:///d:/Games/Volam/RustClient/GEMINI.md).
> Every AI Agent participating in the project MUST strictly follow 100% of the terms in this document before performing any task.

---

### 🌐 MANDATORY LANGUAGE DIRECTIVE: ALL NEW DOCUMENTATION IN ENGLISH
> [!IMPORTANT]
> **MANDATORY POLICY FOR ALL AGENTS:**
> From this point forward, **ALL newly created documents, task specifications (`docs/tasks/**`), architecture documents, plans, review reports, git commit messages, code comments, and bug fix logs MUST be written in ENGLISH.**
> Vietnamese or other languages are only kept when quoting original game terms, legacy resource paths, or historical references.

---

### Summary of Mandatory Workflow & Git Branch Management:
1. **Step 1:** Read system architecture at [`docs/00_INDEX_AND_ARCHITECTURE.md`](file:///d:/Games/Volam/RustClient/docs/00_INDEX_AND_ARCHITECTURE.md).
2. **Step 2:** Read the corresponding high-level feature doc at [`docs/features/FEAT-XX-*.md`](file:///d:/Games/Volam/RustClient/docs/features/).
3. **Step 3:** Deep dive into original binaries, packets, and settings using `/reverse-engineer-anything`. Establish detailed task files as `docs/tasks/FEAT-XX/Task-XX-YY.md` with full requirements and Acceptance Criteria (AC). All new task files MUST be written in English.
4. **Step 4 (STOPPING POINT 1 - PLAN REVIEW GATE):** Stop completely, present the full plan and task breakdown for user review. **Strictly DO NOT write any code without explicit approval.**
5. **Step 5 (CREATE BRANCH & IMPLEMENT TASKS ONE BY ONE):** Once approved, **a new branch branched from `main` is mandatory** for the feature (e.g., `git checkout -b feat/FEAT-XX-<feature-name>`). Never code directly on `main`. Apply the **"Think First - Code Later"** philosophy: implement each task, pass tests, commit with clear English messages, and update the task log. **SPECIAL REQUIREMENT: After finishing each task, STOP COMPLETELY AND ASK FOR USER APPROVAL before starting the next task.**
6. **Step 6 (STOPPING POINT 2 - FEATURE COMPLETION REVIEW GATE):** After all tasks for a feature are completed, **stop completely**, present the completion report, and request user review of all changes. **Strictly DO NOT merge without explicit user consent.**
7. **Step 7 (MERGE TO MAIN):** Only when the user responds with "OK"/approval, proceed to merge the feature branch into `main`.

---

## Review Finding Triage & Sub-Task Naming (MANDATORY)

> **Policy enacted `2026-11-11`.** A review report is not complete until every finding is validated and allocated.

1. **Validate before allocating.** Re-read the cited code and re-disassemble each binary claim from the canonical binary. Record `Valid` / `Valid with caveat` / `Invalid` per finding.
2. **HIGH and MEDIUM ⇒ one task each.** Create `docs/tasks/FEAT-XX/Task-XX-YY-ZZ.md` (`TASK-XX-YY-ZZ`), where `Task-XX-YY` is the feature-level task that owns the reviewed code and `ZZ` is the next free zero-padded sequence **in that family**. **Exactly three numeric groups — never add a fourth.** A fix review of a sub-task stays in the same family: reviewing `Task-11-05-05` allocates `Task-11-05-15` / `Task-11-05-16`, **never** `Task-11-05-05-01`. The reviewed sub-task is named in the new task's `Parent Task` field. The primary `Task-XX-YY.md` is not renumbered.
3. **LOW ⇒ exactly one batch task.** Gather all Low findings from that review into one `Task-XX-YY-ZZ.md`; do not create one task per Low item.
4. **Invalid ⇒ no task.** Record the counter-evidence in the review triage table.
5. **Doc/comment-only ⇒ fix immediately, no task.** A finding that requires no code change (documentation, task/review text, code comments, log wording) is fixed by the reviewer right away in the review commit and recorded as `Fixed in-review` in the triage table; never allocate a sub-task for it, and do not move the task counts. A review whose findings are all in-review-fixable opens no new task.
6. **Keep review-derived task docs concise.** A `Task-XX-YY-ZZ.md` carries the finding traceability only — it must **not** retell the fix-review verdict; the verdict is recorded once, dated, in the reviewed task's execution log.
7. **Mandatory review triage section.** Finding ID → verdict → binary/code evidence → task link (or rejection/`Fixed in-review`) → recommended execution order. Do not ship a review that only lists issues.
8. **Closed means tracked.** A finding is remediated only when its task is `[x]`. Deferred work uses `TODO(FEAT-XX-YY-ZZ)` + a named downstream task.
9. **Update the indexes.** Feature `INDEX.md`, `MASTER_TASK_INDEX.md`, and the reviewed task's dated log must reflect the new sub-tasks and counts.

**Normative details:** [`docs/02_TASK_EXECUTION_FRAMEWORK.md`](file:///d:/Games/Volam/RustClient/docs/02_TASK_EXECUTION_FRAMEWORK.md) §6, [`docs/ENGINEERING_QUALITY_GATE.md`](file:///d:/Games/Volam/RustClient/docs/ENGINEERING_QUALITY_GATE.md) §11, [`docs/tasks/TASK_TEMPLATE.md`](file:///d:/Games/Volam/RustClient/docs/tasks/TASK_TEMPLATE.md) §7.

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
