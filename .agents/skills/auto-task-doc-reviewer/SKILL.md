---
name: auto-task-doc-reviewer
description: Autonomously reviews, clarifies, and splits planned task documents (`docs/tasks/FEAT-XX/Task-XX-YY[-ZZ].md`) using `gemini-web-bridge` MCP (`Neon`) for Task Doc Review/Hardening/Splitting and `swarm` (`gemini-pro-orchestrator-neon`) for Requirement Clarification and Doc-Diff Auditing. Prompts are generated from the single template `.agents/prompts/mcp-task-doc-review-template.md` so every resulting ticket is clear, accurate against live `crates/`, and one-pass executable by entry-level models (Hydrogen, DeepSeek Flash V4.1). Trigger when the user asks to review, harden, clarify, or split task docs (e.g., "review task doc 14-14", "review planned tasks in FEAT-14", or invokes `auto-task-doc-reviewer`).
---

# Autonomous Task Doc Reviewer (MCP Reviewer + Swarm Auditor Protocol)

When the user requests to review, harden, clarify, or split one or more planned task documents (e.g., `14-14`, `14-12..14-15`, or all planned tasks in `FEAT-14`) with `auto-task-doc-reviewer`, act strictly as the **Coordinator**. Do not perform deep task-doc audits, rewrites, or splits directly in the main conversation thread. Instead:
- **Task Doc Review / Clarify / Split (MCP Reviewer):** Submit tasks to the **`gemini-web-bridge`** MCP server (`submit_task` + `get_task_status`), with prompts generated from the **MCP Prompt Template** below.
- **Clarification & Diff Audit (`swarm`):** Orchestrate with **`swarm`** (`gemini-pro-orchestrator-neon`), keeping the same dual-backend hygiene as `auto-task-runner-v2`.

> **Important:** Do **NOT** use `invoke_subagent` for this skill. Always use `gemini-web-bridge` for Task Doc Review/Updates/Splits and `swarm` for Clarification/Diff Auditing.

## Phase 0: Dual-Backend Init & Model Verification (MANDATORY)

Before reviewing any task doc, run the following startup sequence:

1. **Verify `gemini-web-bridge` MCP (Task Doc Reviewer):**
   - Call `bridge_status` (server: `gemini-web-bridge`). If `bridge.connected` is `false` or `available_slots < 1`, **STOP immediately** and report to the user.
   - Call `list_models` (server: `gemini-web-bridge`) to inspect `available_models` and resolve **Neon:** exact match for `Neon` (e.g., `4 Neon`). Neon is the only MCP reviewer model; never use Hydrogen or Carbon (entry-level models are the *target consumers* of the hardened task docs, not the reviewers).
   - **Strict Fail-Safe:** If `Neon` cannot be unambiguously matched in `available_models`, **STOP** and ask the user which exact model name to use. Never guess, substitute another model, or omit `model`.

2. **Verify `swarm` (Clarifier & Diff Auditor):**
   - Call `swarm(action="title", title="Auto Task Doc Reviewer: <target>")`.
   - Call `swarm(action="models", all=true)` and resolve **gemini-pro-orchestrator-neon** (exact match for `gemini-pro-orchestrator-neon`).
   - If `gemini-pro-orchestrator-neon` cannot be unambiguously matched, **STOP** and ask the user.

3. **Load the MCP prompt template:**
   - Read [`.agents/prompts/mcp-task-doc-review-template.md`](../../prompts/mcp-task-doc-review-template.md) once. If the file is missing or lacks **Template A — Review, Clarify & Split One Task Doc** / **Template B — Review, Clarify & Split a Batch of Task Docs**, **STOP** and report to the user.

4. **Summary & Git Branch Safety Check:**
   - Print a 1-line summary of the verified mappings (e.g., `MCP Doc Reviewer: <Neon> | Swarm Clarifier/Auditor: <gemini-pro-orchestrator-neon>`).
   - Run `git branch --show-current` and `git status --short`. Never commit directly on `main` (per `AGENTS.md`). If currently on `main`, **STOP** and ask the user whether to create/switch to a feature branch (e.g., `feat/FEAT-XX-<feature-name>`) before reviewing/editing task docs. Note any pre-existing unrelated dirty files so they are never staged.

## Task Discovery & Execution Hygiene

1. **Task Discovery & Ordering:**
   - Locate and read `docs/tasks/FEAT-XX/INDEX.md` and the target `Task-XX-YY[-ZZ].md` file(s).
   - Filter to `[ ] Planned` task docs (skip `[x] Completed` tasks unless the user explicitly asked to inspect them).
   - Order the queue in dependency order (`Depends on` topological order) and process sequentially using counter `<n>` (`1, 2, 3...`).
   - **Single vs. Batch policy:** Default to **Template A** (one task doc per MCP call) for deepest live-codebase verification and clean per-task commits. Use **Template B** only when the user explicitly requests batch review of a small chain (2–4 tightly coupled planned tasks in one feature).
2. **Swarm Hygiene (Clarifier & Diff Auditor):**
   - Always pass `workspace: "inherit"`, never pass `fork`, and use valid names (`doc-clarify-<n>`, `doc-audit-<n>-<i>`).
   - Immediately `swarm(action="kill", name=...)` as soon as the worker's reply is processed.
3. **MCP Polling & Approval Hygiene (`gemini-web-bridge`):**
   - Always submit with `wait: false`, `strict_model: true`, and `close_tab_on_complete: true` (to avoid leaving stale Chrome tabs open).
   - Poll `get_task_status(task_id=..., since_revision=..., wait_ms=30000)`, updating `since_revision` to `next_revision` after each poll until `status` is `"completed"` or `"failed"`.
   - If `phase` becomes `"awaiting_approval"`, **pause polling**, show `pending_approval` to the user, and ask before calling `respond_to_approval`.
   - If `status` is `"failed"`, report `error` / `error_code` to the user and **STOP** (do not silently mark ready).

## Model Routing

Every MCP task doc review / revision run (Step 1 Review, Step 2 post-clarification rerun, Step 4 audit-fix rerun) runs on `<Neon>`. Never assign Hydrogen or Carbon to the MCP reviewer. Every `swarm` worker (Clarifier and Diff Auditor) runs on `<gemini-pro-orchestrator-neon>`.

## MCP Prompt Template (Single Source)

Every `submit_task` prompt (Step 1 Review, Step 2 post-clarification rerun, Step 4 audit-fix rerun) **MUST** be generated from:

> **[`.agents/prompts/mcp-task-doc-review-template.md`](../../prompts/mcp-task-doc-review-template.md)**

The template is the only home of the doc-reviewer prompt wording, its 6-check entry-level readiness rubric, split rules, and structured output block. Do not restate or improvise prompt text in this skill or in the main thread.

1. **Select the template:**

   | Step | Template | Optional blocks |
   | :--- | :--- | :--- |
   | Step 1 — Initial review | **Template A** (default, 1 task) or **Template B** (explicit 2–4 task batch) | Delete `CLARIFICATIONS`. Keep `RE` (and set `{{REFERENCE_DOCS}}` to `docs/REVERSE_ENGINEERING_WORKFLOW.md`) ONLY when the task doc cites VAs/`z_unpacked.exe`/DLL offsets that need spot-checking; otherwise delete both. |
   | Step 2 — Resubmit after clarification | Same template as Step 1 | Keep `CLARIFICATIONS`, filled with the clarifier's verified Q→A pairs. `RE` as in Step 1. |
   | Step 4 — Fix diff-audit issues | Same template as Step 1 | Keep `CLARIFICATIONS`, filled with `AUDIT ISSUES TO FIX (iteration <i> of 3 — apply to the current uncommitted doc edits):` + the auditor's itemized issues verbatim. `RE` as in Step 1. |

2. **Fill every `{{PLACEHOLDER}}`** per the template's *Placeholder guide*, taking values from the task document (`TASK_ID`, `TASK_TITLE`, `TASK_FILE`, `FEATURE_ID`, `FEATURE_NUM`, `BRANCH`, `EVIDENCE_FILES`, `RELEVANT_FILES`, and `DATE` if `RE` is kept).
3. **Token optimization:** pass file paths only, never pasted file contents.
4. **Pre-submit check:** the generated prompt starts with `@Gemini Local Workspace`, names the project folder `D:\Games\Volam\RustClient`, preserves the workspace & path boundary rule forbidding `D:\Games\Volam\Dev2021\Client2021` (and any folder under `D:\Games\Volam\Dev2021\`), ends with the template's structured output block unchanged, and contains no leftover `{{` or `[OPTIONAL` markers. If a placeholder cannot be filled from the task document, **STOP** and ask the user.
5. **Parsing `final_result`:** read `STATUS`, `DECISION`, `COMPLEXITY_RECOMMENDATION`, `MODIFIED_FILES`, `CREATED_TASKS`, `REMOVED_FILES`, `ISSUES_FOUND_AND_FIXED`, `CHECKS`, `QUESTIONS`, and `NOTES` (plus `PER_TASK_VERDICT` for Template B) from the output block.
6. **Responsibility split (enforced by the template):** the MCP reviewer audits against live `crates/` + cited evidence, edits/splits the task doc(s) (plus downstream task links, `INDEX.md`, and `MASTER_TASK_INDEX.md` when split or metadata changed), touches documentation files ONLY, and runs NO mutating git commands. The Coordinator handles clarification, swarm diff auditing, and git commits (Steps 2–5).
7. **Workspace & path restriction (enforced before and inside every MCP prompt):**
   - Every prompt submitted via `gemini-web-bridge` MUST explicitly forbid accessing, reading, searching, or citing unrelated external directories outside `D:\Games\Volam\RustClient` — specifically forbidding `D:\Games\Volam\Dev2021\Client2021` and any folder under `D:\Games\Volam\Dev2021\`.
   - Only `D:\Games\Volam\RustClient` is in scope, plus — strictly when required by cited evidence or the `RE` block — the canonical client data directory `D:\Games\Volam\Client-2021-Offline-Original` and the canonical unpacked binary `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`.
   - The Coordinator must NEVER pass paths under `D:\Games\Volam\Dev2021\` in `{{EVIDENCE_FILES}}`, `{{RELEVANT_FILES}}`, or `{{CLARIFICATIONS}}`. If a task doc itself cites such a path, report it to the user or instruct removal in `CLARIFICATIONS` without ever reading `Dev2021`.

## Task Doc Review Loop

For each queued task doc `<n>` (or batch `<n>`), execute the following state machine:

### Step 1: Review, Clarify & Split (MCP Reviewer)
- **Model Routing:** Always `<Neon>`.
- **Action:** Call `submit_task` on `gemini-web-bridge` with:
  - `model`: `<Neon>`
  - `wait`: `false`
  - `strict_model`: `true`
  - `close_tab_on_complete`: `true`
  - `prompt`: **Template A** (or **Template B** for explicit 2–4 task batches), filled per **MCP Prompt Template** above (`CLARIFICATIONS` block deleted).
- **Poll:** Poll `get_task_status` until `completed` or `failed`, then parse `final_result`.
- **Branching on `STATUS`:**
  - `STATUS: READY` → verify `git status --short` shows no unexpected edits, skip to **Step 5 (Ready path)**.
  - `STATUS: NEEDS_CLARIFICATION` → proceed to **Step 2**.
  - `STATUS: UPDATED` or `STATUS: SPLIT` → proceed to **Step 3**.
  - `STATUS: FAILED` → report error/notes to the user and **STOP**.

### Step 2: Spec Clarification (`swarm` `gemini-pro-orchestrator-neon`) — *Conditional*
- **Trigger:** MCP reviewer returns `STATUS: NEEDS_CLARIFICATION`.
- **Action:** Spawn `swarm(action="add", name="doc-clarify-<n>", model=gemini-pro-orchestrator-neon, workspace="inherit", brief=...)`.
- **Brief Payload:** The MCP reviewer's `QUESTIONS` + file paths to the task doc, feature spec (`docs/features/FEAT-XX-*.md`), cited evidence files, and relevant Rust files.
- **Instruction to Clarifier:** Read-only (do **not** edit files). Answer every question concisely and strictly from project specifications, evidence files, and live `crates/` code; reply to `@coordinator`. If any question cannot be answered without guessing legacy behavior or user intent, state so explicitly.
- **Cleanup & Resume:** Call `swarm(action="kill", name="doc-clarify-<n>")`. If any question remains unanswerable from project specs/evidence/code, **STOP** and ask the user. Otherwise resubmit `submit_task` on `<Neon>` using the same template as Step 1 with `[OPTIONAL: CLARIFICATIONS]` filled with the verified Q→A pairs, and poll until completion.

### Step 3: Entry-Level Readiness & Diff Audit (`swarm` `gemini-pro-orchestrator-neon`) — *Conditional*
- **Trigger:** MCP reviewer returns `STATUS: UPDATED` or `STATUS: SPLIT`. Track audit iteration `<i>` starting at `1`.
- **Action:** Spawn `swarm(action="add", name="doc-audit-<n>-<i>", model=gemini-pro-orchestrator-neon, workspace="inherit", brief=...)`.
- **Brief Payload:** Target task ID(s), `DECISION`, `COMPLEXITY_RECOMMENDATION`, `MODIFIED_FILES`, `CREATED_TASKS`, `REMOVED_FILES`, `ISSUES_FOUND_AND_FIXED`, `CHECKS`, and pointers to `docs/05_TASK_CREATION.md`, `docs/02_TASK_EXECUTION_FRAMEWORK.md` §6, and `docs/ENGINEERING_QUALITY_GATE.md` §2 & §8.
- **Instruction to Auditor:** Read-only (do **not** modify any files). Inspect `git status --short`, `git diff`, and every modified/created task doc to verify:
  1. **Doc-only hygiene:** zero `.rs` files, `Cargo.toml`, `docs/features/*.md`, or frozen `RE-FINDINGS.md`/`GHIDRA-FINDINGS.md` were touched.
  2. **Entry-level readiness (Hydrogen / DeepSeek Flash V4.1):** every Step has exact file paths, verified live symbol anchors (not line-only anchors), literal Rust code blocks, explicit edge cases, concrete observable test assertions, and working Windows PowerShell checks — zero vague prose or misleading `Done when`/caller/sweep claims.
  3. **Template, scope & scoped verification:** exact `docs/05_TASK_CREATION.md` §3 template, ~150-line target cap, accurate `Complexity` routing (`Medium` only when genuinely entry-level safe), and scoped verification commands ONLY (no `--workspace` or `--all-targets`; verified `--test <target>` names).
  4. **Split integrity (if `SPLIT`):** valid 3-part naming (`Task-XX-YY-ZZ.md`, never 4 numeric groups), independently buildable/testable slices, shared files strictly serialized via `Depends on` + `Do NOT touch`, all `docs/` cross-references updated (`git grep -n "<OLD_ID>" docs/`), and exact arithmetic in `docs/tasks/FEAT-XX/INDEX.md` and `docs/tasks/MASTER_TASK_INDEX.md`.
  Reply to `@coordinator` with strictly `STATUS: APPROVED` or `STATUS: CHANGES_REQUESTED`. When returning `STATUS: CHANGES_REQUESTED`, include `MAX_SEVERITY: CRITICAL | HIGH | MEDIUM | LOW` and an itemized list of defects tagged by severity (`[CRITICAL]`, `[HIGH]`, `[MEDIUM]`, or `[LOW]`).
- **Cleanup:** Once the verdict is received, call `swarm(action="kill", name="doc-audit-<n>-<i>")`.

### Step 4: Doc Fix Loop (MCP Reviewer <-> `swarm` `gemini-pro-orchestrator-neon` auditor) — *Conditional*
- **Trigger:** Auditor returns `STATUS: CHANGES_REQUESTED`.
- **Model:** Always `<Neon>`, for every revision iteration and every `MAX_SEVERITY` (no escalation).
- **Guardrail:** Enforce a strict limit of **3 revision iterations** (`<i> = 1..3`) per task/batch. If still `STATUS: CHANGES_REQUESTED` after the 3rd revision's audit, **halt execution immediately** and report the unresolved issues to the user.
- **Action:** Call `submit_task` on `gemini-web-bridge` with:
  - `model`: `<Neon>`
  - `wait`: `false`
  - `strict_model`: `true`
  - `close_tab_on_complete`: `true`
  - `prompt`: Same template as Step 1 (**Template A** or **Template B**) with `[OPTIONAL: CLARIFICATIONS]` kept and filled with `AUDIT ISSUES TO FIX (iteration <i> of 3 — apply to the current uncommitted doc edits):` followed verbatim by the auditor's itemized issues.
- **Poll & Re-Audit:** Poll `get_task_status` until completion, parse `final_result`, and loop back to **Step 3** (`<i> + 1`).

### Step 5: Commit Changes & Advance (Coordinator)
- **Trigger:** Step 1 returned `STATUS: READY`, OR Step 3 auditor returned `STATUS: APPROVED`.
- **Ready path (`STATUS: READY`):**
  1. Confirm `git status --short` shows no new edits for this task.
  2. Output a concise 1-line progress update (e.g., `✓ Ready TASK-XX-YY (no changes) [MCP Reviewer: <Neon>]`) and advance to the next task.
- **Updated / Split path (`STATUS: APPROVED`):**
  1. Verify the current branch is **not** `main` (`git branch --show-current`).
  2. Inspect `git status --short` and stage **only** the task doc, index, cross-referenced doc, and evidence-header/addendum files modified, created, or removed for this review (`git add -- <paths>` — avoid blindly staging unrelated dirty files; confirm zero `.rs` or `Cargo.toml` files are staged).
  3. Commit using Conventional Commits in English:
     - `UPDATED`: `git commit -m "docs(FEAT-XX): clarify and harden TASK-XX-YY for entry-level execution"`
     - `SPLIT`: `git commit -m "docs(FEAT-XX): split TASK-XX-YY into atomic sub-tasks for entry-level execution"`
     - Batch: `git commit -m "docs(FEAT-XX): review and harden planned task docs (<ids>)"`
  4. Never run `git push` or `git merge` into `main` without explicit user consent.
  5. Output a concise 1–2 line progress update naming the commit short SHA, verdict (`UPDATED` / `SPLIT`), resulting task ID(s) + Complexity, and exact models used (e.g., `✓ Split TASK-14-14 -> TASK-14-14-01..02 (<short-sha>) [MCP Reviewer: <Neon> | Swarm Auditor: <gemini-pro-orchestrator-neon>]`).
  6. If this task was split, re-read any downstream queued task's updated `Depends on` line before proceeding. Continue immediately to the next queued task until all requested tasks are finished, then present a concise final summary table (Original Task | Verdict | Resulting Task(s) & Complexity | Commit) to the user.
