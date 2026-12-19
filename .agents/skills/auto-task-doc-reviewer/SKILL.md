---
name: auto-task-doc-reviewer
description: Autonomously reviews, clarifies, and splits planned task documents (`docs/tasks/FEAT-XX/Task-XX-YY[-ZZ].md`) using `gemini-web-bridge` MCP (`Neon`) for Task Doc Review/Hardening/Splitting and `swarm` (`gemini-pro-orchestrator-neon`) for Requirement Clarification and Doc-Diff Auditing. Loads the prompt for the active review or repair phase so every resulting ticket is clear, accurate against live `crates/`, and one-pass executable by entry-level models (Hydrogen, DeepSeek Flash V4.1). Trigger when the user asks to review, harden, clarify, or split task docs (e.g., "review task doc 14-14", "review planned tasks in FEAT-14", or invokes `auto-task-doc-reviewer`).
---

# Autonomous Task Doc Reviewer (MCP Reviewer + Swarm Auditor Protocol)

When the user requests to review, harden, clarify, or split one or more planned task documents (e.g., `14-14`, `14-12..14-15`, or all planned tasks in `FEAT-14`) with `auto-task-doc-reviewer`, act strictly as the **Coordinator**. Do not perform deep task-doc audits, rewrites, or splits directly in the main conversation thread. Instead:
- **Task Doc Review / Clarify / Split (MCP Reviewer):** Submit tasks to the **`gemini-web-bridge`** MCP server (`submit_task` + `get_task_status`), with prompts generated from the **MCP Prompt Files** section.
- **Clarification, Diff Audit & Low Fixes (`swarm`):** Orchestrate with **`swarm`** (`gemini-pro-orchestrator-neon`). The auditor applies Low fixes directly and returns Medium-or-higher findings to the Coordinator for executor repair.

> **Important:** Use `gemini-web-bridge` for the initial review, splits, and executor repairs. Use `swarm` for clarification and diff audits, including Low fixes.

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

3. **Summary & Git Branch Safety Check:**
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
   - Poll `get_task_status(task_id=..., wait_ms=30000)` until the task reaches a terminal status. Treat `cancelled` as a stopped task and report it before advancing.
   - If `phase` becomes `"awaiting_approval"`, **pause polling**, show `pending_approval` to the user, and ask before calling `respond_to_approval`.
   - If `status` is `"failed"`, report `error` / `error_code` to the user and **STOP** (do not silently mark ready).

## Model Routing

Every MCP task doc review / revision run (Step 1 Review, Step 2 post-clarification rerun, Step 4 audit-fix rerun) runs on `<Neon>`. Never assign Hydrogen or Carbon to the MCP reviewer. Every `swarm` worker (Clarifier and Diff Auditor) runs on `<gemini-pro-orchestrator-neon>`.

## MCP Prompt Files

1. **Load the prompt for the current MCP call.** Select the file after task discovery and reuse it when the same phase recurs. Startup, Swarm clarification, and diff auditing need no MCP prompt files. If a file required for the current call is missing or lacks its `text` block, **STOP** and report that file.

   | Current work | File to read | Inputs |
   | :--- | :--- | :--- |
   | Step 1 — Review one task | [Template A](../../prompts/mcp-task-doc-review-single.md) | Task paths and cited references. Omit `CLARIFICATIONS` for the initial call. |
   | Step 1 — Review an explicitly requested batch of 2–4 tasks | [Template B](../../prompts/mcp-task-doc-review-batch.md) | Tasks in dependency order and cited references. Omit `CLARIFICATIONS` for the initial call. |
   | Step 2 — Resume initial review after clarification | Reuse the selected A or B file | Fill `CLARIFICATIONS` with verified answers and remove the block markers. |
   | Step 4 — Repair open audit findings | [Template C](../../prompts/mcp-task-doc-review-repair.md) | Open finding blocks with closure checks verbatim in severity order, affected paths, and exact references or verified answers keyed by finding ID. |

2. **Render only the selected file's `text` block.** Fill its placeholders using the guide in that file. For A or B, read the [binary evidence fragment](../../prompts/mcp-task-doc-review-binary-evidence.md) only when a cited VA, binary behavior, or DLL offset needs spot-checking. Insert its `text` block at `{{BINARY_EVIDENCE}}` and fill `{{DATE}}` from the current date. Otherwise remove the `{{BINARY_EVIDENCE}}` line.
3. **Token optimization:** pass paths and exact findings. Include a short replacement snippet when needed to make a fix explicit.
4. **Pre-submit check:** the generated prompt starts with `@Gemini Local Workspace`, names the project folder `D:\Games\Volam\RustClient`, preserves the workspace & path boundary rule forbidding `D:\Games\Volam\Dev2021\Client2021` (and any folder under `D:\Games\Volam\Dev2021\`), ends with the template's structured output block unchanged, and contains no leftover `{{` or `[OPTIONAL` markers. If a required value remains unknown, **STOP** and ask the user.
5. **Parsing `final_result`:** read the fields defined by the selected template. For Template C, reconcile the submitted IDs with `FIXES` by ID, accepting Markdown list markers `-` or `*`. Verify file scope against the repair baseline. Missing IDs, duplicate rows for an ID, and `APPLIED` rows without evidence for each closure check remain open for the auditor. Ignore and flag unknown IDs. Treat valid `APPLIED` rows as claims pending independent audit. Carry forward the original verdict and routing metadata, updating them from verified edits, including any split across repair and clarification calls.
6. **Responsibility split (enforced by the template):** the MCP reviewer audits against live `crates/` + cited evidence, edits/splits the task doc(s) (plus downstream task links, `INDEX.md`, and `MASTER_TASK_INDEX.md` when split or metadata changed), touches documentation files ONLY, and runs NO mutating git commands. The Coordinator handles clarification, swarm diff auditing, and git commits (Steps 2–5).
7. **Workspace & path restriction (enforced before and inside every MCP prompt):**
   - Every prompt submitted via `gemini-web-bridge` MUST explicitly forbid accessing, reading, searching, or citing unrelated external directories outside `D:\Games\Volam\RustClient` — specifically forbidding `D:\Games\Volam\Dev2021\Client2021` and any folder under `D:\Games\Volam\Dev2021\`.
   - Only `D:\Games\Volam\RustClient` is in scope, plus — strictly when required by cited evidence or the binary evidence fragment — the canonical client data directory `D:\Games\Volam\Client-2021-Offline-Original` and the canonical unpacked binary `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`.
   - The Coordinator must NEVER pass paths under `D:\Games\Volam\Dev2021\` as places to inspect. If a task doc cites such a path, report it to the user or instruct the executor to remove the out-of-scope reference without reading it.

## Task Doc Review Loop

For each queued task doc `<n>` (or batch `<n>`), execute the following state machine:

### Step 1: Review, Clarify & Split (MCP Reviewer)
- **Model Routing:** Always `<Neon>`.
- **Action:** Call `submit_task` on `gemini-web-bridge` with:
  - `model`: `<Neon>`
  - `wait`: `false`
  - `strict_model`: `true`
  - `close_tab_on_complete`: `true`
  - `prompt`: **Template A** (or **Template B** for explicit 2–4 task batches), filled per **MCP Prompt Files** above (`CLARIFICATIONS` block deleted).
- **Poll:** Follow MCP Polling & Approval Hygiene and parse `final_result` on completion.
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
- **Cleanup & Resume:** Call `swarm(action="kill", name="doc-clarify-<n>")`. If any question remains unanswerable from project specs/evidence/code, **STOP** and ask the user. Otherwise resubmit `submit_task` on `<Neon>` using the same template as Step 1 with `[OPTIONAL: CLARIFICATIONS]` filled with the verified Q→A pairs, and route the result using Step 1's status handling.

### Step 3: Entry-Level Readiness & Diff Audit (`swarm` `gemini-pro-orchestrator-neon`) — *Conditional*
- **Trigger:** The initial MCP review returns `STATUS: UPDATED` or `STATUS: SPLIT`, or Step 4 routes a completed repair round to audit. Use audit index `<i> = 0` for the initial audit and the repair number for follow-ups.
- **Action:** Spawn `swarm(action="add", name="doc-audit-<n>-<i>", model=gemini-pro-orchestrator-neon, workspace="inherit", brief=...)`.
- **Initial audit (`<i> = 0`):** Pass target IDs, current file paths and changes (including created and removed docs), the MCP verdict and checks, and the applicable process references. Verify the following across the affected task documents:
  1. **Doc-only hygiene:** inspect working tree status for changes from this review outside the allowed documentation scope. Rust files, `Cargo.toml`, feature docs, and frozen `RE-FINDINGS.md` or `GHIDRA-FINDINGS.md` are out of scope.
  2. **Standalone entry-level readiness:** Hydrogen, Helium, or DeepSeek V4.1 Flash can execute from the task doc alone. Verify exact paths and live symbol anchors, literal code contracts, edge cases, observable checks, and PowerShell commands.
  3. **Template, scope & scoped verification:** verify `docs/05_TASK_CREATION.md` §3, task size, complexity routing, and exact affected test targets per `docs/ENGINEERING_QUALITY_GATE.md` §2 and §8.
  4. **Split integrity (if `SPLIT`):** verify naming per `docs/02_TASK_EXECUTION_FRAMEWORK.md` §6, independently verifiable slices, shared-file ordering, downstream references, and index counts.
- **Follow-up audit (`<i> > 0`):** Pass the repair-round diff, submitted findings, any previously verified findings whose contracts the diff affects, and reconciled executor results. Start from each assigned finding, including omitted or disputed results. Independently verify every closure check in current files and directly affected references, including expected locations with no diff hunk. Inspect changed hunks for regressions and confirm file scope. Skip unrelated sections.
- **Severity and ownership:** A Low issue is local and unambiguous, with no change to the required behavior, scope, dependencies, or verification contract. Fix Low issues directly in the task documentation during the audit, verify each edit locally, and report the changes under `LOW_FIXES`. Leave edits unstaged for the Coordinator. Use `STATUS: CHANGES_REQUESTED` for unresolved Medium, High, or Critical findings and `STATUS: APPROVED` when every assigned finding is verified and none remain open.
- **Feedback to `@coordinator`:** Return `STATUS`, `LOW_FIXES`, `FINDINGS`, and, for follow-ups, `VERIFIED`. Use `None` for an empty list. For each Low fix, state the location, issue, applied change, and check. Report each open finding in this format:
  ```text
  - [MEDIUM|HIGH|CRITICAL] <stable ID> — <path>#<heading or symbol> — Issue: <defect and effect> — Change: <exact edit or expected outcome>
    1. <path>#<heading or symbol> — <expected observable result and source anchor when needed>
  ```
  Use separate numbered checks when a High or Critical finding spans multiple required conditions. Include affected linked sections or docs as check locations. In follow-ups, retain the ID and its full set of applicable checks. Name failed checks with the conflicting text or missing requirement. Assign new IDs only to new findings. Under `VERIFIED`, list each closed ID once with concise evidence for its checks. Each assigned ID must appear exactly once across `FINDINGS` and `VERIFIED`.
- **Cleanup:** Reconcile the auditor's IDs and verify reported Low edits against the allowed scope. Ask the same auditor for any missing or conflicting disposition before cleanup. Keep IDs open if coverage still cannot be confirmed. Call `swarm(action="kill", name="doc-audit-<n>-<i>")` after processing the reply. Advance only when the auditor approved and the open list is empty.

### Step 4: Targeted Doc Repair (MCP Executor) — *Conditional*
- **Trigger:** Step 3 leaves at least one Medium, High, or Critical finding open. Keep a single in-memory list by stable ID for the task or batch, including newly discovered findings and verified checks needed for regression review. Surface the open findings in the progress update. Pass their blocks verbatim in Critical, High, Medium order in one submission. If a High or Critical condition survived the previous round, include the failed check and exact contradictory or missing text identified by the auditor.
- **Guardrail:** Allow up to three executor repair rounds per task or batch. Resubmit only IDs that remain open after audit. If the third follow-up audit still has open findings, report their issue, required change, and location to the user and stop before commit.
- **Baseline:** Immediately before submitting the repair, after the auditor's Low fixes, record working tree status and snapshot the exact contents of already-dirty documents relevant to the repair, including untracked docs. After the repair, compare against that snapshot and record new or removed paths. For previously clean tracked files, use their tracked version as the baseline. Treat new documents as full additions. Preserve the original review edits and unrelated user changes.
- **Action:** Submit **Template C** with `<Neon>`, `wait: false`, `strict_model: true`, and `close_tab_on_complete: true`.
- **Result routing:** Follow MCP Polling & Approval Hygiene, then reconcile each completed submission as described in MCP Prompt Files. Send `UPDATED` or `SPLIT` to Step 3 even if no files changed or `FIXES` is incomplete. A completed response with an invalid or missing `STATUS` goes to the same audit after the file-scope check, with unresolved results still open. On `FAILED`, report the failure and stop.
- **Repair clarification:** On `NEEDS_CLARIFICATION`, use Step 2's read-only clarification procedure for unanswered blocking questions tied to submitted, unresolved IDs. If none is valid, send the round to Step 3 with those findings open. Otherwise resume Template C for the clarified IDs with verified answers. Retain the other per-ID results for the shared audit. Keep the same repair number and baseline across clarification, then audit the cumulative diff and every finding submitted in the round. Apply Step 2's user escalation if a question requires user intent.

### Step 5: Commit Changes & Advance (Coordinator)
- **Trigger:** Step 1 returned `STATUS: READY`, or Step 3 confirmed approval and an empty open list.
- **Ready path (`STATUS: READY`):**
  1. Confirm `git status --short` shows no new edits for this task.
  2. Output a concise 1-line progress update (e.g., `✓ Ready TASK-XX-YY (no changes) [MCP Reviewer: <Neon>]`) and advance to the next task.
- **Updated / Split path (`STATUS: APPROVED`):** If a split materially changes the plan, present it for confirmation before committing.
  1. Verify the current branch is **not** `main` (`git branch --show-current`).
  2. Inspect `git status --short` and stage **only** the task doc, index, cross-referenced doc, and evidence-header/addendum files modified, created, or removed for this review (`git add -- <paths>` — avoid blindly staging unrelated dirty files; confirm zero `.rs` or `Cargo.toml` files are staged).
  3. Commit using Conventional Commits in English:
     - `UPDATED`: `git commit -m "docs(FEAT-XX): clarify and harden TASK-XX-YY for entry-level execution"`
     - `SPLIT`: `git commit -m "docs(FEAT-XX): split TASK-XX-YY into atomic sub-tasks for entry-level execution"`
     - Batch: `git commit -m "docs(FEAT-XX): review and harden planned task docs (<ids>)"`
  4. Never run `git push` or `git merge` into `main` without explicit user consent.
  5. Output a concise 1–2 line progress update naming the commit short SHA, verdict (`UPDATED` / `SPLIT`), resulting task ID(s) + Complexity, and exact models used (e.g., `✓ Split TASK-14-14 -> TASK-14-14-01..02 (<short-sha>) [MCP Reviewer: <Neon> | Swarm Auditor: <gemini-pro-orchestrator-neon>]`).
  6. If this task was split, re-read any downstream queued task's updated `Depends on` line before proceeding. Continue immediately to the next queued task until all requested tasks are finished, then present a concise final summary table (Original Task | Verdict | Resulting Task(s) & Complexity | Commit) to the user.
