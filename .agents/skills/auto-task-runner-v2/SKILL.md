---
name: auto-task-runner-v2
description: Autonomously executes a module's tasks and sub-tasks using `gemini-web-bridge` MCP tasks for Implementation and Bug Fixes (every MCP task runs on Neon, regardless of complexity or review severity) and `swarm` gemini-pro-orchestrator-neon workers for Requirement Clarification and Code Review (Full Review on i=1, Git-snapshot Delta Re-Review on i>=2). Executor prompts come from `.agents/prompts/mcp-task-implementation-template.md` and swarm worker briefs from `.agents/prompts/swarm-worker-templates.md`. Trigger when the user asks to complete or run tasks for a specific item or module using v2 / MCP executors.
---

# Autonomous Task Runner v2 (MCP Executor + Swarm Reviewer Protocol)

When the user requests to complete the tasks and sub-tasks of a target item or module (e.g., `11-07`) with `auto-task-runner-v2`, act strictly as the **Coordinator**. Do not write implementation code or perform deep code reviews directly in the main conversation thread. Instead:
- **Implement & Fix steps (Executors):** Submit tasks to the **`gemini-web-bridge`** MCP server (`submit_task` + `get_task_status`), with prompts generated from the **MCP Prompt Template** below.
- **Clarification & Code Review steps:** Orchestrate with **`swarm`** (`gemini-pro-orchestrator-neon`), using standardized briefs from [`.agents/prompts/swarm-worker-templates.md`](../../prompts/swarm-worker-templates.md) (Full Review on `i = 1`, incremental Delta Re-Review via Git snapshot on `i >= 2`).

> **Important:** Do **NOT** use `invoke_subagent` for this skill. Always use `gemini-web-bridge` for Executors and `swarm` for Clarification/Review.

## Phase 0: Dual-Backend Init & Model Verification (MANDATORY)

Before running any sub-task, run the following startup sequence:

1. **Verify `gemini-web-bridge` MCP (Executors):**
   - Call `bridge_status` (server: `gemini-web-bridge`). If `bridge.connected` is `false` or `available_slots < 1`, **STOP immediately** and report to the user.
   - Call `list_models` (server: `gemini-web-bridge`) to inspect `available_models` and resolve **Neon:** exact match for `Neon` (e.g., `4 Neon`). Neon is the only MCP executor model; never use Hydrogen or Carbon.
   - **Strict Fail-Safe:** If `Neon` cannot be unambiguously matched in `available_models`, **STOP** and ask the user which exact model name to use. Never guess, substitute another model, or omit `model`.

2. **Verify `swarm` (Clarifier & Reviewer):**
   - Call `swarm(action="title", title="Auto Task Runner v2: <item>")`.
   - Call `swarm(action="models", all=true)` and resolve **gemini-pro-orchestrator-neon** (exact match for `gemini-pro-orchestrator-neon`).
   - If `gemini-pro-orchestrator-neon` cannot be unambiguously matched, **STOP** and ask the user.

3. **Load both prompt template files:**
   - Read [`.agents/prompts/mcp-task-implementation-template.md`](../../prompts/mcp-task-implementation-template.md) once. If missing or lacking **Template A — Implement** / **Template B — Fix review issues**, **STOP** and report to the user.
   - Read [`.agents/prompts/swarm-worker-templates.md`](../../prompts/swarm-worker-templates.md) once. If missing or lacking **Template C**, **Template D1**, or **Template D2**, **STOP** and report to the user.

4. **Summary & Git Branch Safety Check:**
   - Print a 1-line summary of the verified mappings (e.g., `MCP Executor: <Neon> | Swarm Reviewer/Clarifier: <gemini-pro-orchestrator-neon>`).
   - Run `git branch --show-current`. Never commit directly on `main` (per `AGENTS.md`). If currently on `main`, **STOP** and ask the user whether to create/switch to a feature branch (e.g., `feat/FEAT-XX-<feature-name>`) before running any tasks.

## Task Discovery & Execution Hygiene

1. **Task Discovery:**
   - Locate and read the task documents for the requested item (e.g., `docs/tasks/FEAT-XX/INDEX.md` and the owning `Task-XX-YY*.md` files).
   - Identify all pending sub-tasks (unfinished rows in `INDEX.md` and/or incomplete `[ ]` items in the task document).
   - Process them sequentially, one sub-task at a time, using counter `<n>` (`1, 2, 3...`).
2. **Swarm Hygiene (Clarifier & Reviewer):**
   - Always pass `workspace: "inherit"`, never pass `fork`, and use valid names (`clarify-<n>`, `review-<n>` — or `review-<n>-<i>` if spawning fresh workers).
   - **Clarifier (`clarify-<n>`):** Immediately `swarm(action="kill", name="clarify-<n>")` as soon as the reply is processed.
   - **Reviewer (`review-<n>`):** Prefer keeping the same `review-<n>` worker alive across fix iterations so `i >= 2` runs as a stateful Delta Re-Review without re-reading the task doc; call `swarm(action="kill", name="review-<n>")` immediately once `STATUS: APPROVED` is received or the 3-iteration guardrail halts execution. (If a fresh worker `review-<n>-<i>` must be spawned for `i >= 2`, kill the previous worker and keep `[OPTIONAL: FRESH_WORKER_HEADER]` in Template D2.)
3. **MCP Polling & Approval Hygiene (`gemini-web-bridge`):**
   - Always submit with `wait: false`, `strict_model: true`, and `close_tab_on_complete: true` (to avoid leaving stale Chrome tabs open).
   - Poll `get_task_status(task_id=..., since_revision=..., wait_ms=30000)`, updating `since_revision` to `next_revision` after each poll until `status` is `"completed"` or `"failed"`.
   - If `phase` becomes `"awaiting_approval"`, **pause polling**, show `pending_approval` to the user, and ask before calling `respond_to_approval`.
   - If `status` is `"failed"`, report `error` / `error_code` to the user and **STOP** (do not silently mark complete).

## Model Routing

Every MCP executor task (Step 1 Implement, Step 2 resubmission, Step 4 Fix) runs on `<Neon>`. The task document's declared `Complexity` field does not change the model, and there is no model escalation. Never submit an MCP task with Hydrogen or Carbon.

## MCP Prompt Template (Single Source)

Every `submit_task` prompt (Step 1 Implement, Step 2 post-clarification resubmission, Step 4 Fix) **MUST** be generated from:

> **[`.agents/prompts/mcp-task-implementation-template.md`](../../prompts/mcp-task-implementation-template.md)**

The template is the only home of the executor prompt wording, its worker rules, and its structured output block. Do not restate or improvise prompt text in this skill or in the main thread.

1. **Select the template:**

   | Step | Template | Optional blocks |
   | :--- | :--- | :--- |
   | Step 1 — Implement | **Template A — Implement** | Delete `CLARIFICATIONS`. Keep `RE` only when `docs/REVERSE_ENGINEERING_WORKFLOW.md` is selected in **Additional Reference Docs** below; otherwise delete it. |
   | Step 2 — Resubmit after clarification | **Template A — Implement** | Keep `CLARIFICATIONS`, filled with the clarifier's Q→A pairs. `RE` as in Step 1. |
   | Step 4 — Fix review issues | **Template B — Fix review issues** | Keep `CLARIFICATIONS` if Step 2 ran earlier for this sub-task; otherwise delete it. |

2. **Fill every `{{PLACEHOLDER}}`** per the template's *Placeholder guide*, taking values from the sub-task's task document (title, `Goal`, `Branch`, `Evidence`, `Steps`/`Files`, `Done when`) and, for Step 4, from the reviewer's verdict and previous executor results. Set `{{REFERENCE_DOCS}}` to the sentence built per **Additional Reference Docs** below, or delete that line if no doc matches.
3. **Token optimization:** pass paths, never pasted file contents; keep `{{SCOPE}}` to 1–2 lines; `{{VERIFICATION_COMMANDS}}` lists only the scoped commands from the task's `Done when` (per `docs/ENGINEERING_QUALITY_GATE.md` §8 — never `cargo test --workspace` or `cargo clippy --workspace --all-targets` on routine sub-tasks).
4. **Pre-submit check:** the generated prompt starts with `@Gemini Local Workspace`, names the project folder `D:\Games\Volam\RustClient`, preserves the workspace & path boundary rule forbidding `D:\Games\Volam\Dev2021\Client2021` (and any folder under `D:\Games\Volam\Dev2021\`), ends with the template's structured output block unchanged, and contains no leftover `{{` or `[OPTIONAL` markers. If a placeholder cannot be filled from the task document, **STOP** and ask the user.
5. **Parsing `final_result`:** read `STATUS`, `MODIFIED_FILES`, `VERIFICATION`, `QUESTIONS`, and `NOTES` from the output block. For Template B runs, `NOTES` holds one `FIXED | NOT FIXED (<reason>)` line per review issue; pass every `NOT FIXED` line to the next reviewer.
6. **Responsibility split (enforced by the template):** the MCP executor implements, runs scoped verification, and appends one line to the task's `Log`. It never ticks `Done when` boxes, edits any `INDEX.md`/`MASTER_TASK_INDEX.md`, or runs git commands — those are Coordinator duties (Steps 5–6).
7. **Workspace & path restriction (enforced before and inside every MCP prompt):**
   - Every prompt submitted via `gemini-web-bridge` MUST explicitly forbid the MCP executor from accessing, reading, searching, or citing unrelated external directories outside `D:\Games\Volam\RustClient` — specifically forbidding `D:\Games\Volam\Dev2021\Client2021` and any folder under `D:\Games\Volam\Dev2021\`.
   - Only `D:\Games\Volam\RustClient` is in scope, plus — strictly when required by the task or RE block — the canonical client data directory `D:\Games\Volam\Client-2021-Offline-Original` and the canonical unpacked binary `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`.
   - The Coordinator must NEVER pass paths under `D:\Games\Volam\Dev2021\` in `{{EVIDENCE_FILES}}`, `{{RELEVANT_FILES}}`, `{{SCOPE}}`, or `{{CLARIFICATIONS}}`. If a task document still cites such a path, **STOP** and report to the user.

### Additional Reference Docs (Task-Type Routing)

Before Step 1 of each sub-task, classify the sub-task from its task document (title, `Goal`, `Steps`, tags such as `[RE — Neon High]`, and its `Done when` checklist) and select **only** the matching docs from the table below. Compute the selection once per sub-task and reuse it as `{{REFERENCE_DOCS}}` for the Step 1 prompt, the post-clarification resubmission (Step 2), and every Step 4 fix prompt.

| Doc | Include when the sub-task... | Description to place in the prompt (verbatim) |
| :--- | :--- | :--- |
| `docs/ENGINEERING_QUALITY_GATE.md` | changes production code or tests (default for every implementation/fix run that touches code) | `Definition of Done (5 questions), wiring proof, invariant scanning, single source of truth, forbidden fake-test patterns, seam bugs, and §8 scoped verification policy (consult only if a rule in EXECUTION RULES #5 is ambiguous or for seam-test patterns).` |
| `docs/REVERSE_ENGINEERING_WORKFLOW.md` | requires reverse engineering of legacy binaries/packets/data files, or creates/amends a `docs/evidence/` file from binary analysis (RE tag, mentions `z_unpacked.exe`, `Shiina.dll`, `Engine.dll`, Ghidra, Frida, offsets, etc.) | `Mandatory RE protocol: binary inventory, canonical z_unpacked.exe, packing-evidence rules, multi-encoding (ASCII/UTF-16LE/GBK) scans, and the negative-result rule (never conclude "does not exist" without it).` |
| `docs/03_REVIEW_PROCESS.md` | is itself a review/audit of another completed task's output | `How to review one task's output: what to check, finding triage, no standalone review documents, and how to log the pass or the opened remediation tasks.` |
| `docs/04_FEATURE_REVIEW_PROCESS.md` | is a whole-feature review/audit (e.g., pre-merge feature audit) | `How to audit a whole feature: required inputs, audit passes, the feature review record output, and closure before the merge decision.` |
| `docs/05_TASK_CREATION.md` | creates, splits, or allocates task documents (e.g., turning review findings into `Task-XX-YY-ZZ.md` remediation sub-tasks) | `The single task-document template, decomposition rules, and the INDEX updates required after creating tasks.` |

- **Prompt format:** render the selection as one sentence substituted for `{{REFERENCE_DOCS}}`: `Additional reference docs (read only the sections you need): <path> — <description>; <path> — <description>.`
- **Selection rules:** never include a doc whose condition does not match (per `AGENTS.md`, reading process docs written for other roles is a defect). Review and task-creation sub-tasks usually combine `03`/`04` with `05`. If no doc matches, delete the `{{REFERENCE_DOCS}}` line entirely.

## Swarm Prompt Templates (Single Source)

Every `swarm` worker brief (Step 2 Clarifier, Step 3 Full Review `i = 1`, Step 3 Delta Re-Review `i >= 2`) **MUST** be generated from:

> **[`.agents/prompts/swarm-worker-templates.md`](../../prompts/swarm-worker-templates.md)**

Do not improvise reviewer or clarifier instructions in prose; fill all placeholders per its *Placeholder guide* and remove unused `[OPTIONAL: ...]` blocks before sending.

## Sub-Task Execution Loop

For each pending sub-task `<n>`, execute the following state machine:

### Step 1: Implementation (MCP Executor)
- **Model Routing:** Always `<Neon>`.
- **Action:** Call `submit_task` on `gemini-web-bridge` with:
  - `model`: `<Neon>`
  - `wait`: `false`
  - `strict_model`: `true`
  - `close_tab_on_complete`: `true`
  - `prompt`: **Template A — Implement**, filled per **MCP Prompt Template** above (`CLARIFICATIONS` block deleted).
- **Poll:** Poll `get_task_status` until `completed` or `failed`, then parse `final_result`.

### Step 2: Requirement Clarification (`swarm` `gemini-pro-orchestrator-neon`) — *Conditional*
- **Trigger:** MCP executor returns `STATUS: NEEDS_CLARIFICATION` (from either Step 1 or Step 4).
- **Action:** Spawn `swarm(action="add", name="clarify-<n>", model=<gemini-pro-orchestrator-neon>, workspace="inherit", brief=...)` using **Template C — Requirement Clarifier** from `.agents/prompts/swarm-worker-templates.md`.
- **Cleanup & Resume:** Call `swarm(action="kill", name="clarify-<n>")` immediately after parsing the reply.
  - If `STATUS` is `PARTIAL` or `UNANSWERABLE` (any question cannot be answered from specs), **STOP** and ask the user.
  - Otherwise, store/append the Q→A pairs as the sub-task's active `CLARIFICATIONS` (reused for both Step 1 resubmission and any later Step 4 fix runs) and resubmit the interrupted MCP step on `<Neon>` with `CLARIFICATIONS` populated (Step 1 uses **Template A**; Step 4 uses **Template B** without incrementing the fix counter `<i>`).

### Step 3: Code Review (`swarm` `gemini-pro-orchestrator-neon` — Full on `i = 1`, Delta on `i >= 2`)
- **Trigger:** MCP executor returns `STATUS: COMPLETED`. Track review iteration `<i>` starting at `1`.
- **Iteration `i = 1` (Full Review — Template D1):**
  - Spawn `swarm(action="add", name="review-<n>", model=<gemini-pro-orchestrator-neon>, workspace="inherit", brief=...)` filled from **Template D1 — Full Code Review** in `.agents/prompts/swarm-worker-templates.md` (include `CLARIFICATIONS` if Step 2 ran).
  - Follows `docs/03_REVIEW_PROCESS.md` §2 (pre-commit adaptation): review against `{{TASK_FILE}}` only — do **not** point the reviewer at `docs/ENGINEERING_QUALITY_GATE.md` or evidence files.
  - **Severity Gating:** Only `CRITICAL`, `HIGH`, or `MEDIUM` defects return `STATUS: CHANGES_REQUESTED` with stable `[ISS-N]` IDs, `<path>:<line>`, and `Pass when:` criteria. `LOW` doc/comment-only nits are recorded in `ADVISORY_NOTES` with `STATUS: APPROVED`.
- **Iteration `i >= 2` (Delta Re-Review — Template D2):**
  - **Do NOT re-read the entire task or full `git diff` from scratch.**
  - Send **Template D2 — Delta Re-Review** (with `{{SNAPSHOT_REV}}`, `{{FIX_MODIFIED_FILES}}`, `{{OPEN_ISSUES}}`, `{{FIX_NOTES}}`, and latest `{{VERIFICATION_SUMMARY}}`) as a follow-up to the existing `review-<n>` worker (delete `[OPTIONAL: FRESH_WORKER_HEADER]`). If a fresh worker `review-<n>-<i>` must be spawned, keep `[OPTIONAL: FRESH_WORKER_HEADER]`.
  - Reviewer checks ONLY closure of open `ISS-*` items and `CRITICAL`/`HIGH` regressions in `git diff {{SNAPSHOT_REV}}` (anti-nitpick lock prevents new `LOW`/`MEDIUM` nits on untouched code).
- **Cleanup:**
  - If `STATUS: APPROVED`: immediately `swarm(action="kill", name="review-<n>")` (or `review-<n>-<i>`) and proceed to **Step 5**.
  - If `STATUS: CHANGES_REQUESTED`: keep `review-<n>` alive (for stateful `i + 1` follow-up) unless the 3-iteration guardrail in Step 4 triggers, in which case kill it before halting.

### Step 4: Bug Fix Loop (MCP Executor <-> `swarm` `gemini-pro-orchestrator-neon` reviewer)
- **Trigger:** Reviewer returns `STATUS: CHANGES_REQUESTED`.
- **Model:** Always `<Neon>`, for every fix iteration and every `MAX_SEVERITY` (no escalation).
- **Guardrail:** Enforce a strict limit of **3 fix iterations** (`<i> = 1..3`) per sub-task. If the sub-task still receives `STATUS: CHANGES_REQUESTED` after the 3rd fix attempt's review (`review i = 4`), kill the active reviewer, **halt execution immediately**, and report the unresolved `ISS-*` items to the user for manual intervention.
- **Git Snapshot (MANDATORY before every Step 4 submit):**
  - If the working tree has new untracked files from Step 1 or a prior fix, mark them intent-to-add first: `git add -N <untracked_files>`.
  - Capture the pre-fix tree without modifying the working tree or stash list: `$SNAPSHOT_REV = git stash create` (if empty because nothing is dirty, fall back to `HEAD`). Save `$SNAPSHOT_REV` for Step 3 (`i + 1`).
- **Action:** Call `submit_task` on `gemini-web-bridge` with:
  - `model`: `<Neon>`
  - `wait`: `false`
  - `strict_model`: `true`
  - `close_tab_on_complete`: `true`
  - `prompt`: **Template B — Fix review issues**, filled per **MCP Prompt Template** above, with `{{REVIEW_ISSUES}}` = the reviewer's open `ISSUES` list (`[ISS-N][SEVERITY] ... | Pass when: ...`, verbatim), `{{MODIFIED_FILES}}` = the union of `MODIFIED_FILES` across all prior executor runs on this sub-task, `{{FIX_ITERATION}}` = `<i>`, and `CLARIFICATIONS` kept if Step 2 ran earlier for this sub-task.
- **Poll & Route:** Poll `get_task_status` until completion and parse `final_result`:
  - If `STATUS: NEEDS_CLARIFICATION`: route to **Step 2 (Clarifier)** without incrementing `<i>`.
  - If `STATUS: COMPLETED`: update the union of modified files, record this run's `FIX_MODIFIED_FILES`, `NOTES`, and `VERIFICATION`, and loop back to **Step 3** (`<i> + 1`, Delta Re-Review using `$SNAPSHOT_REV`).

### Step 5: Update Task Tracking (Coordinator)
- **Trigger:** Reviewer returns `STATUS: APPROVED`.
- **Action:**
  - Mark completed `Done when` / checklist items `[ ]` -> `[x]` in the task file (the executor never ticks them).
  - If the sub-task is tracked in `docs/tasks/FEAT-XX/INDEX.md` and `docs/tasks/MASTER_TASK_INDEX.md`, update its status row and aggregate counts per repository rules.

### Step 6: Commit Changes & Advance (Coordinator)
- **Trigger:** Step 5 is complete (review passed and task tracking updated).
- **Action:**
  1. Verify the current branch is **not** `main` (`git branch --show-current`).
  2. Inspect `git status --short` and stage **only** the files modified/created for this sub-task plus the updated task/index files (`git add <paths>` — avoid blindly staging unrelated dirty files).
  3. Commit using Conventional Commits in English:
     - `git commit -m "feat(FEAT-XX): <concise sub-task summary>"` (or `fix(FEAT-XX): ...` for bug-fix tasks).
  4. Never run `git push` or `git merge` into `main` without explicit user consent.
  5. Output a concise 1–2 line progress update in the main thread naming the commit short SHA and exact models used (e.g., `✓ Completed <sub-task> (<short-sha>) [Executor: <mcp-model> | Reviewer: <swarm-model>]`).
  6. Proceed immediately to the next pending sub-task until the entire requested item is finished, then present a final completion summary to the user. *(Invoking `auto-task-runner-v2` is an explicit user override of `AGENTS.md`'s per-task pause; the Feature Completion Gate before merge to `main` remains mandatory.)*
