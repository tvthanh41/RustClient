---
name: auto-task-doc-reviewer
description: Autonomously reviews, clarifies, and splits planned task documents (`docs/tasks/FEAT-XX/Task-XX-YY[-ZZ].md`) using `gemini-web-bridge` MCP (`Neon`) for Task Doc Review/Hardening/Splitting and `swarm` (`gemini-pro-orchestrator-neon`) for Requirement Clarification and Doc-Diff Auditing. Loads the prompt for the active review, audit, or repair phase so every resulting ticket is clear, accurate against live `crates/`, upstream planned tasks, and shipped PAK INIs, and one-pass executable by entry-level models (Hydrogen, DeepSeek Flash V4.1). Trigger when the user asks to review, harden, clarify, or split task docs (e.g., "review task doc 14-14", "review planned tasks in FEAT-14", or invokes `auto-task-doc-reviewer`).
---

# Autonomous Task Doc Reviewer (MCP Reviewer + Swarm Auditor Protocol)

When the user requests to review, harden, clarify, or split one or more planned task documents (e.g., `14-14`, `14-12..14-15`, or all planned tasks in `FEAT-14`) with `auto-task-doc-reviewer`, act strictly as the **Coordinator**. Do not perform deep task-doc audits, rewrites, or splits directly in the main conversation thread. Instead:
- **Task Doc Review / Clarify / Split / Repair (MCP Reviewer):** Submit tasks to the **`gemini-web-bridge`** MCP server (`submit_task` + `get_task_status`), using Templates A, B, or C.
- **Clarification, Diff Audit & Low Fixes (`swarm`):** Orchestrate with **`swarm`** (`gemini-pro-orchestrator-neon`), using Templates D and E for diff audits. The auditor applies unambiguous Low fixes directly and returns atomic Medium/High/Critical findings (`F1`, `F2`, …) with live `Source:` anchors to the Coordinator for executor repair.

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
   - Run `git branch --show-current` and `git status --short`. Never commit directly on `main` (per `AGENTS.md`). If currently on `main`, **STOP** and ask the user whether to create/switch to a feature branch (e.g., `feat/FEAT-XX-<feature-name>`) before reviewing/editing task docs. Record any pre-existing unrelated dirty files (`{{PREEXISTING_DIRTY}}`) so they are never flagged or staged.

## Task Discovery & Execution Hygiene

1. **Task Discovery & Ordering:**
   - Locate and read `docs/tasks/FEAT-XX/INDEX.md` and the target `Task-XX-YY[-ZZ].md` file(s).
   - Filter to `[ ] Planned` task docs (skip `[x] Completed` tasks unless the user explicitly asked to inspect them).
   - For each target task, note: (a) cited `Evidence:` sections, (b) referenced `crates/` files, (c) any unmerged `[ ] Planned` upstream tasks in `Depends on` (`{{UPSTREAM_TASK_DOCS}}`), and (d) any UI/PAK INI names or hashes (`{{PAK_INI_PATHS}}`).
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

## Prompt Files (MCP & Swarm)

1. **Load the prompt for the active call.** Select the file for the current phase and reuse it when the same phase recurs. Only Startup and Swarm clarification need no prompt file. If a required prompt file is missing or lacks its `text` block, **STOP** and report that file.

   | Current work | Backend | File to read | Key inputs |
   | :--- | :--- | :--- | :--- |
   | Step 1 — Review one task | MCP (`Neon`) | [Template A](../../prompts/mcp-task-doc-review-single.md) | Task paths, cited evidence, `crates/` files, unmerged `Depends on` docs, PAK INIs (if UI). Omit `CLARIFICATIONS` initially. |
   | Step 1 — Review an explicit 2–4 task batch | MCP (`Neon`) | [Template B](../../prompts/mcp-task-doc-review-batch.md) | Tasks in dependency order + same context inputs. Omit `CLARIFICATIONS` initially. |
   | Step 2 — Resume review after clarification | MCP (`Neon`) | Reuse A or B | Fill `CLARIFICATIONS` with verified answers and remove `[OPTIONAL ...]` markers. |
   | Step 3 — Initial diff audit (`i = 0`) | Swarm | [Template D](../../prompts/swarm-doc-audit-initial.md) | `PRIMARY_TASK_DOCS` (full read), `CROSS_REF_AND_INDEX_FILES` (`git diff` only), `INSPECTED_SOURCES`, `PREEXISTING_DIRTY`. |
   | Step 3 — Follow-up repair audit (`i > 0`) | Swarm | [Template E](../../prompts/swarm-doc-audit-followup.md) | Repair-round diff summary, submitted `F<n>` findings, reconciled `FIXES`, `RELEVANT_SOURCES`, touched verified IDs. |
   | Step 4 — Repair open audit findings | MCP (`Neon`) | [Template C](../../prompts/mcp-task-doc-review-repair.md) | Verbatim atomic `F<n>` finding blocks (with `Source:` anchors & closure checks) in severity order, `AFFECTED_DOCS`, `RELEVANT_FILES`, `UPSTREAM_TASK_DOCS`, `FIX_REFERENCES`. |

2. **Render only the selected file's `text` block.** Fill its placeholders using the guide in that file. For A or B, read the [binary evidence fragment](../../prompts/mcp-task-doc-review-binary-evidence.md) only when a cited VA, binary behavior, or DLL offset needs spot-checking; insert its `text` block at `{{BINARY_EVIDENCE}}` and fill `{{DATE}}`, otherwise remove the `{{BINARY_EVIDENCE}}` line.
3. **Token optimization:** Never copy-paste the MCP reviewer's narrative `ISSUES_FOUND_AND_FIXED` list into the Swarm auditor brief. Pass structured paths (`PRIMARY_TASK_DOCS`, `CROSS_REF_AND_INDEX_FILES`, `INSPECTED_SOURCES`) and atomic `F<n>` findings with `Source:` anchors.
4. **Pre-submit check:**
   - Every MCP prompt starts with `@Gemini Local Workspace`, names `D:\Games\Volam\RustClient`, forbids `D:\Games\Volam\Dev2021\Client2021` (and any folder under `D:\Games\Volam\Dev2021\`), ends with the template's structured output block unchanged, and has no leftover `{{` or `[OPTIONAL` markers.
   - Every Swarm audit prompt uses Template D or E with no leftover `{{` markers.
   - If a required value remains unknown, **STOP** and ask the user.
5. **Parsing `final_result`:**
   - **Templates A & B:** Validate `STATUS` strictly against `READY | UPDATED | SPLIT | NEEDS_CLARIFICATION | FAILED` (if the worker emits a non-standard token like `SUCCESS`, infer `SPLIT` if `CREATED_TASKS` is non-empty, else `UPDATED` if files changed, and note the formatting drift). Capture `PRIMARY_TASK_DOCS`, `CROSS_REF_AND_INDEX_FILES`, `REMOVED_FILES`, `CREATED_TASKS`, `INSPECTED_SOURCES`, and `COMPLEXITY_RECOMMENDATION` in memory for Steps 3–5.
   - **Template C:** Reconcile submitted `F<n>` IDs with `FIXES` by ID (accepting `-` or `*`). Verify file scope against the repair baseline. Missing IDs, duplicate rows, and `APPLIED` rows lacking both check evidence and live source proof remain open for the auditor. Ignore and flag unknown IDs. Treat valid `APPLIED` rows as claims pending independent audit. Carry forward and update `PRIMARY_TASK_DOCS` / `INSPECTED_SOURCES` if the repair split a task.
6. **Responsibility split:** the MCP reviewer/repairer edits/splits task docs (plus cross-references, `docs/evidence/README.md` nav rows, `Used by:` headers, `INDEX.md`, and `MASTER_TASK_INDEX.md` when needed), touches documentation files ONLY, and runs NO mutating git commands. The Coordinator handles clarification, templated Swarm diff audits, and git commits (Steps 2–5).
7. **Workspace & path restriction (enforced before and inside every prompt):**
   - Strictly inside `D:\Games\Volam\RustClient`, forbidding `D:\Games\Volam\Dev2021\Client2021` and anything under `D:\Games\Volam\Dev2021\`.
   - Only allowed external read-only references (strictly when required by cited evidence, PAK INI verification, or the binary evidence fragment): `D:\Games\Volam\Client-2021-Offline-Original` and `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`.
   - Never pass paths under `D:\Games\Volam\Dev2021\` as places to inspect.

## Task Doc Review Loop

For each queued task doc `<n>` (or batch `<n>`), execute the following state machine:

### Step 1: Review, Clarify & Split (MCP Reviewer)
- **Model Routing:** Always `<Neon>`.
- **Action:** Call `submit_task` on `gemini-web-bridge` with `model: <Neon>`, `wait: false`, `strict_model: true`, `close_tab_on_complete: true`, and `prompt` rendered from **Template A** (or **Template B** for explicit 2–4 task batches), including `{{UPSTREAM_TASK_DOCS}}` and `{{PAK_INI_PATHS}}` (`CLARIFICATIONS` block deleted).
- **Poll:** Follow MCP Polling & Approval Hygiene and parse `final_result` on completion.
- **Branching on `STATUS`:**
  - `STATUS: READY` → verify `git status --short` shows no unexpected edits, skip to **Step 5 (Ready path)**.
  - `STATUS: NEEDS_CLARIFICATION` → proceed to **Step 2**.
  - `STATUS: UPDATED` or `STATUS: SPLIT` → proceed to **Step 3** (`i = 0`).
  - `STATUS: FAILED` → report error/notes to the user and **STOP**.

### Step 2: Spec Clarification (`swarm` `gemini-pro-orchestrator-neon`) — *Conditional*
- **Trigger:** MCP reviewer returns `STATUS: NEEDS_CLARIFICATION`.
- **Action:** Spawn `swarm(action="add", name="doc-clarify-<n>", model=gemini-pro-orchestrator-neon, workspace="inherit", brief=...)`.
- **Brief Payload:** The MCP reviewer's `QUESTIONS` + exact paths to the task doc, feature spec (`docs/features/FEAT-XX-*.md`), cited evidence sections, upstream `Depends on` task docs, and relevant Rust files.
- **Instruction to Clarifier:** Read-only (do **not** edit files). Answer every question concisely and strictly from project specifications, evidence files, and live `crates/` code; reply to `@coordinator`. If any question cannot be answered without guessing legacy behavior or user intent, state so explicitly.
- **Cleanup & Resume:** Call `swarm(action="kill", name="doc-clarify-<n>")`. If any question remains unanswerable from project specs/evidence/code, **STOP** and ask the user. Otherwise resubmit `submit_task` on `<Neon>` using the same template as Step 1 with `CLARIFICATIONS` filled with the verified Q→A pairs, and route the result using Step 1's status handling.

### Step 3: Entry-Level Readiness & Diff Audit (`swarm` `gemini-pro-orchestrator-neon`) — *Conditional*
- **Trigger:** Step 1 returns `STATUS: UPDATED` or `STATUS: SPLIT` (`i = 0`), or Step 4 finishes a repair round (`i = 1, 2, 3`).
- **Action:** Spawn `swarm(action="add", name="doc-audit-<n>-<i>", model=gemini-pro-orchestrator-neon, workspace="inherit", brief=...)` using:
  - **Initial audit (`i = 0`):** Render **Template D** (`swarm-doc-audit-initial.md`) with `PRIMARY_TASK_DOCS`, `CROSS_REF_AND_INDEX_FILES`, `REMOVED_FILES`, `INSPECTED_SOURCES`, and `PREEXISTING_DIRTY` from Step 1 / Phase 0. Do **not** improvise ad-hoc briefs or paste `ISSUES_FOUND_AND_FIXED`.
  - **Follow-up audit (`i > 0`):** Render **Template E** (`swarm-doc-audit-followup.md`) with the repair-round diff summary, submitted `F<n>` finding blocks, reconciled Template C `FIXES`, `RELEVANT_SOURCES`, and any previously verified IDs touched by the diff.
- **Cleanup & Reconciliation:**
  - Verify reported `LOW_FIXES` edits stay within allowed doc scope and confirm every assigned `F<n>` appears exactly once across `FINDINGS` and `VERIFIED` (for `i > 0`).
  - Ask the same auditor to clarify any missing/conflicting disposition or un-ID'd/bundled finding before killing it.
  - Call `swarm(action="kill", name="doc-audit-<n>-<i>")` once reconciled.
  - Advance to **Step 5** ONLY when `STATUS: APPROVED` and the open `F<n>` list is empty; otherwise proceed to **Step 4**.

### Step 4: Targeted Doc Repair (MCP Executor) — *Conditional*
- **Trigger:** Step 3 leaves at least one Medium, High, or Critical `F<n>` finding open. Keep a single in-memory list by stable ID (`F1`, `F2`, …) for the task or batch, including newly discovered regressions and verified checks needed for regression review. Surface open IDs in the progress update. Pass their verbatim blocks (including `Source:` anchors and numbered closure checks) in Critical, High, Medium order in one submission.
- **Guardrail:** Allow up to three executor repair rounds per task or batch. Resubmit only IDs that remain open after audit. If the third follow-up audit still has open findings, report their IDs, issues, required changes, and locations to the user and stop before commit.
- **Baseline:** Immediately before submitting the repair (after the auditor's Low fixes), record `git status --short` and snapshot the exact contents of already-dirty documents relevant to the repair (including untracked docs). After the repair, compare against that snapshot to produce `{{REPAIR_DIFF_SUMMARY}}` for Template E. Preserve prior review edits and unrelated user changes.
- **Action:** Submit **Template C** (`mcp-task-doc-review-repair.md`) with `<Neon>`, `wait: false`, `strict_model: true`, and `close_tab_on_complete: true`, populating `{{AFFECTED_DOCS}}`, `{{RELEVANT_FILES}}` and `{{UPSTREAM_TASK_DOCS}}` (from `INSPECTED_SOURCES`), `{{AUDIT_FINDINGS}}`, and `{{FIX_REFERENCES}}`.
- **Result routing:** Follow MCP Polling & Approval Hygiene, then reconcile `FIXES` per **Prompt Files** rule 5. Route `UPDATED` or `SPLIT` (or invalid/missing `STATUS` after file-scope check) to **Step 3** (`i = round`). On `FAILED`, report the failure and stop.
- **Repair clarification:** On `NEEDS_CLARIFICATION`, use Step 2's read-only clarification procedure for blocking questions tied to submitted `OPEN` IDs. If none is valid, send the round to Step 3 with those findings open; otherwise resume Template C for the clarified IDs with verified answers under `{{FIX_REFERENCES}}`, keeping the same repair number and baseline, then audit the cumulative repair diff in Step 3. Escalate to the user if a question requires user intent.

### Step 5: Commit Changes & Advance (Coordinator)
- **Trigger:** Step 1 returned `STATUS: READY`, or Step 3 confirmed `STATUS: APPROVED` and an empty open list.
- **Ready path (`STATUS: READY`):**
  1. Confirm `git status --short` shows no new edits for this task.
  2. Output a concise 1-line progress update (e.g., `✓ Ready TASK-XX-YY (no changes) [MCP Reviewer: <Neon>]`) and advance to the next task.
- **Updated / Split path (`STATUS: APPROVED`):** If a split materially changes the plan, present it for confirmation before committing.
  1. Verify the current branch is **not** `main` (`git branch --show-current`).
  2. Inspect `git status --short` and stage **only** the task doc, index, cross-referenced doc, and evidence-header/README files modified, created, or removed for this review (`git add -- <paths>` — never stage `PREEXISTING_DIRTY` files; confirm zero `.rs` or `Cargo.toml` files are staged).
  3. Commit using Conventional Commits in English:
     - `UPDATED`: `git commit -m "docs(FEAT-XX): clarify and harden TASK-XX-YY for entry-level execution"`
     - `SPLIT`: `git commit -m "docs(FEAT-XX): split TASK-XX-YY into atomic sub-tasks for entry-level execution"`
     - Batch: `git commit -m "docs(FEAT-XX): review and harden planned task docs (<ids>)"`
  4. Never run `git push` or `git merge` into `main` without explicit user consent.
  5. Output a concise 1–2 line progress update naming the commit short SHA, verdict (`UPDATED` / `SPLIT`), resulting task ID(s) + Complexity, and exact models used (e.g., `✓ Split TASK-14-14 -> TASK-14-14-01..02 (<short-sha>) [MCP Reviewer: <Neon> | Swarm Auditor: <gemini-pro-orchestrator-neon>]`).
  6. If this task was split, re-read any downstream queued task's updated `Depends on` line before proceeding. Continue immediately to the next queued task until all requested tasks are finished, then present a concise final summary table (Original Task | Verdict | Resulting Task(s) & Complexity | Commit) to the user.
