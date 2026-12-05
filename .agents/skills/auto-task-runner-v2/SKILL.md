---
name: auto-task-runner-v2
description: Autonomously executes a module's tasks and sub-tasks using `gemini-web-bridge` MCP tasks for Implementation and Bug Fixes (Medium -> Hydrogen, High -> Neon, escalating Hydrogen -> Neon -> Carbon on HIGH/CRITICAL review issues) and `swarm` Neon - High workers for Requirement Clarification and Code Review. Executor prompts are generated from the single template `.agents/prompts/mcp-task-implementation-template.md` with a strict structured output block. Trigger when the user asks to complete or run tasks for a specific item or module using v2 / MCP executors.
---

# Autonomous Task Runner v2 (MCP Executor + Swarm Reviewer Protocol)

When the user requests to complete the tasks and sub-tasks of a target item or module (e.g., `11-07`) with `auto-task-runner-v2`, act strictly as the **Coordinator**. Do not write implementation code or perform deep code reviews directly in the main conversation thread. Instead:
- **Implement & Fix steps (Executors):** Submit tasks to the **`gemini-web-bridge`** MCP server (`submit_task` + `get_task_status`), with prompts generated from the **MCP Prompt Template** below.
- **Clarification & Code Review steps:** Orchestrate with **`swarm`** (`Neon - High`), keeping the exact same protocol as `auto-task-runner`.

> **Important:** Do **NOT** use `invoke_subagent` for this skill. Always use `gemini-web-bridge` for Executors and `swarm` for Clarification/Review.

## Phase 0: Dual-Backend Init & Model Verification (MANDATORY)

Before running any sub-task, run the following startup sequence:

1. **Verify `gemini-web-bridge` MCP (Executors):**
   - Call `bridge_status` (server: `gemini-web-bridge`). If `bridge.connected` is `false` or `available_slots < 1`, **STOP immediately** and report to the user.
   - Call `list_models` (server: `gemini-web-bridge`) to inspect `available_models` and resolve:
     - **Hydrogen:** exact match for `Hydrogen` (e.g., `4 Hydrogen`)
     - **Neon:** exact match for `Neon` (e.g., `4 Neon`)
     - **Carbon (optional):** exact match for `Carbon` (e.g., `4 Carbon`) if present in `available_models`; if absent, record `Carbon = unavailable (fallback: Neon)`.
   - **Strict Fail-Safe:** If `Hydrogen` or `Neon` cannot be unambiguously matched in `available_models`, **STOP** and ask the user which exact model names to use. Never guess or omit `model`.

2. **Verify `swarm` (Clarifier & Reviewer):**
   - Call `swarm(action="title", title="Auto Task Runner v2: <item>")`.
   - Call `swarm(action="models", all=true)` and resolve **Neon - High** (exact match for Neon High).
   - If `Neon - High` cannot be unambiguously matched, **STOP** and ask the user.

3. **Load the MCP prompt template:**
   - Read [`.agents/prompts/mcp-task-implementation-template.md`](../../prompts/mcp-task-implementation-template.md) once. If the file is missing or lacks **Template A — Implement** / **Template B — Fix review issues**, **STOP** and report to the user.

4. **Summary & Git Branch Safety Check:**
   - Print a 1-line summary of the verified mappings (e.g., `MCP Executors: Medium=<Hydrogen>, High=<Neon>, Escalation=<Carbon|Neon> | Swarm Reviewer/Clarifier: <Neon - High>`).
   - Run `git branch --show-current`. Never commit directly on `main` (per `AGENTS.md`). If currently on `main`, **STOP** and ask the user whether to create/switch to a feature branch (e.g., `feat/FEAT-XX-<feature-name>`) before running any tasks.

## Task Discovery & Execution Hygiene

1. **Task Discovery:**
   - Locate and read the task documents for the requested item (e.g., `docs/tasks/FEAT-XX/INDEX.md` and the owning `Task-XX-YY*.md` files).
   - Identify all pending sub-tasks (unfinished rows in `INDEX.md` and/or incomplete `[ ]` items in the task document).
   - Process them sequentially, one sub-task at a time, using counter `<n>` (`1, 2, 3...`).
2. **Swarm Hygiene (Clarifier & Reviewer):**
   - Always pass `workspace: "inherit"`, never pass `fork`, and use valid names (`clarify-<n>`, `review-<n>-<i>`).
   - Immediately `swarm(action="kill", name=...)` as soon as the worker's reply is processed.
3. **MCP Polling & Approval Hygiene (`gemini-web-bridge`):**
   - Always submit with `wait: false`, `strict_model: true`, and `close_tab_on_complete: true` (to avoid leaving stale Chrome tabs open).
   - Poll `get_task_status(task_id=..., since_revision=..., wait_ms=30000)`, updating `since_revision` to `next_revision` after each poll until `status` is `"completed"` or `"failed"`.
   - If `phase` becomes `"awaiting_approval"`, **pause polling**, show `pending_approval` to the user, and ask before calling `respond_to_approval`.
   - If `status` is `"failed"`, report `error` / `error_code` to the user and **STOP** (do not silently mark complete).

## Model Routing by Declared Complexity

Every task document declares its complexity in its header (`- **Complexity:** ...`). Read that field and assign the MCP executor model directly:

| Declared `Complexity` field | Assigned MCP Executor Model |
| :--- | :--- |
| `[Complexity: Medium]` | `<Hydrogen>` |
| `[Complexity: High]` | `<Neon>` |
| Contains `do not assign to Hydrogen` (e.g., `[RE — Neon High]`) | `<Neon>` |

- **Fail-Safe:** If a sub-task has no `Complexity` field, or its value matches none of the rows above, **STOP** and ask the user which model to assign. Never guess complexity yourself.

## MCP Prompt Template (Single Source)

Every `submit_task` prompt (Step 1 Implement, Step 2 post-clarification resubmission, Step 4 Fix) **MUST** be generated from:

> **[`.agents/prompts/mcp-task-implementation-template.md`](../../prompts/mcp-task-implementation-template.md)**

The template is the only home of the executor prompt wording, its worker rules, and its structured output block. Do not restate or improvise prompt text in this skill or in the main thread.

1. **Select the template:**

   | Step | Template | Optional blocks |
   | :--- | :--- | :--- |
   | Step 1 — Implement | **Template A — Implement** | Delete `CLARIFICATIONS`. Keep `RE` only when `docs/REVERSE_ENGINEERING_WORKFLOW.md` is selected in **Additional Reference Docs** below; otherwise delete it. |
   | Step 2 — Resubmit after clarification | **Template A — Implement** | Keep `CLARIFICATIONS`, filled with the clarifier's Q→A pairs. `RE` as in Step 1. |
   | Step 4 — Fix review issues | **Template B — Fix review issues** | — |

2. **Fill every `{{PLACEHOLDER}}`** per the template's *Placeholder guide*, taking values from the sub-task's task document (title, `Goal`, `Branch`, `Evidence`, `Steps`/`Files`, `Done when`) and, for Step 4, from the reviewer's verdict and previous executor results. Set `{{REFERENCE_DOCS}}` to the sentence built per **Additional Reference Docs** below, or delete that line if no doc matches.
3. **Token optimization:** pass paths, never pasted file contents; keep `{{SCOPE}}` to 1–2 lines; `{{VERIFICATION_COMMANDS}}` lists only the scoped commands from the task's `Done when` (per `docs/ENGINEERING_QUALITY_GATE.md` §8 — never `cargo test --workspace` or `cargo clippy --workspace --all-targets` on routine sub-tasks).
4. **Pre-submit check:** the generated prompt starts with `@Gemini Local Workspace`, names the project folder `D:\Games\Volam\RustClient`, ends with the template's structured output block unchanged, and contains no leftover `{{` or `[OPTIONAL` markers. If a placeholder cannot be filled from the task document, **STOP** and ask the user.
5. **Parsing `final_result`:** read `STATUS`, `MODIFIED_FILES`, `VERIFICATION`, `QUESTIONS`, and `NOTES` from the output block. For Template B runs, `NOTES` holds one `FIXED | NOT FIXED (<reason>)` line per review issue; pass every `NOT FIXED` line to the next reviewer.
6. **Responsibility split (enforced by the template):** the MCP executor implements, runs scoped verification, and appends one line to the task's `Log`. It never ticks `Done when` boxes, edits any `INDEX.md`/`MASTER_TASK_INDEX.md`, or runs git commands — those are Coordinator duties (Steps 5–6).

### Additional Reference Docs (Task-Type Routing)

Before Step 1 of each sub-task, classify the sub-task from its task document (title, `Goal`, `Steps`, tags such as `[RE — Neon High]`, and its `Done when` checklist) and select **only** the matching docs from the table below. Compute the selection once per sub-task and reuse it as `{{REFERENCE_DOCS}}` for the Step 1 prompt, the post-clarification resubmission (Step 2), and every Step 4 fix prompt.

| Doc | Include when the sub-task... | Description to place in the prompt (verbatim) |
| :--- | :--- | :--- |
| `docs/ENGINEERING_QUALITY_GATE.md` | changes production code or tests (default for every implementation/fix run that touches code) | `Definition of Done (5 questions), wiring proof, invariant scanning, single source of truth, forbidden fake-test patterns, seam bugs, and §8 scoped verification policy.` |
| `docs/REVERSE_ENGINEERING_WORKFLOW.md` | requires reverse engineering of legacy binaries/packets/data files, or creates/amends a `docs/evidence/` file from binary analysis (RE tag, mentions `z_unpacked.exe`, `Shiina.dll`, `Engine.dll`, Ghidra, Frida, offsets, etc.) | `Mandatory RE protocol: binary inventory, canonical z_unpacked.exe, packing-evidence rules, multi-encoding (ASCII/UTF-16LE/GBK) scans, and the negative-result rule (never conclude "does not exist" without it).` |
| `docs/03_REVIEW_PROCESS.md` | is itself a review/audit of another completed task's output | `How to review one task's output: what to check, finding triage, no standalone review documents, and how to log the pass or the opened remediation tasks.` |
| `docs/04_FEATURE_REVIEW_PROCESS.md` | is a whole-feature review/audit (e.g., pre-merge feature audit) | `How to audit a whole feature: required inputs, audit passes, the feature review record output, and closure before the merge decision.` |
| `docs/05_TASK_CREATION.md` | creates, splits, or allocates task documents (e.g., turning review findings into `Task-XX-YY-ZZ.md` remediation sub-tasks) | `The single task-document template, decomposition rules, and the INDEX updates required after creating tasks.` |

- **Prompt format:** render the selection as one sentence substituted for `{{REFERENCE_DOCS}}`: `Additional reference docs (read only the sections you need): <path> — <description>; <path> — <description>.`
- **Selection rules:** never include a doc whose condition does not match (per `AGENTS.md`, reading process docs written for other roles is a defect). Review and task-creation sub-tasks usually combine `03`/`04` with `05`. If no doc matches, delete the `{{REFERENCE_DOCS}}` line entirely.

## Sub-Task Execution Loop

For each pending sub-task `<n>`, execute the following state machine:

### Step 1: Implementation (MCP Executor)
- **Model Routing:** Use the MCP model resolved from the task's declared `Complexity` (`<Hydrogen>` or `<Neon>`).
- **Action:** Call `submit_task` on `gemini-web-bridge` with:
  - `model`: `<assigned MCP model>`
  - `wait`: `false`
  - `strict_model`: `true`
  - `close_tab_on_complete`: `true`
  - `prompt`: **Template A — Implement**, filled per **MCP Prompt Template** above (`CLARIFICATIONS` block deleted).
- **Poll:** Poll `get_task_status` until `completed` or `failed`, then parse `final_result`.

### Step 2: Requirement Clarification (`swarm` `Neon - High`) — *Conditional*
- **Trigger:** MCP executor returns `STATUS: NEEDS_CLARIFICATION`.
- **Action:** Spawn `swarm(action="add", name="clarify-<n>", model=<Neon - High>, workspace="inherit", brief=...)`.
- **Brief Payload:** The executor's specific questions + file paths to the relevant feature spec, evidence files, or architecture docs.
- **Instruction to Clarifier:** Read-only (do **not** edit files). Answer the questions concisely based strictly on the project specifications and reply to `@coordinator`. If the specifications cannot answer a question, say so explicitly instead of guessing.
- **Cleanup & Resume:** Call `swarm(action="kill", name="clarify-<n>")`. If any question remains unanswerable from the specifications, **STOP** and ask the user. Otherwise submit a fresh MCP `submit_task` (same `<assigned MCP model>` and the same `wait` / `strict_model` / `close_tab_on_complete` values) whose `prompt` is **Template A — Implement** filled exactly as in Step 1 (same `{{REFERENCE_DOCS}}`), with the `CLARIFICATIONS` block kept and filled with Neon's Q→A pairs, and poll until completion.

### Step 3: Code Review (`swarm` `Neon - High`)
- **Trigger:** MCP executor (or fix task) returns `STATUS: COMPLETED`. Track review iteration `<i>` starting at `1`.
- **Action:** Spawn `swarm(action="add", name="review-<n>-<i>", model=<Neon - High>, workspace="inherit", brief=...)`.
- **Brief Payload:** `<task_file_path>`, sub-task acceptance criteria, `MODIFIED_FILES` from the executor, `VERIFICATION` output, any `NOT FIXED` lines from a previous fix run's `NOTES`, and pointer to `docs/03_REVIEW_PROCESS.md` & `docs/ENGINEERING_QUALITY_GATE.md` (if present in the repo).
- **Instruction to Reviewer:** Read-only (do **not** modify source files). Inspect `git diff` and the modified files for bugs, edge cases, missing callers/wiring, adherence to acceptance criteria, and **verification scope completeness** (confirm every modified module, sibling test target, and downstream public-API consumer was tested; do **not** run `cargo test --workspace`). Also confirm the `Log` section of the task doc (`<task_file_path>`) is updated and accurate. Reply to `@coordinator` with strictly `STATUS: APPROVED` or `STATUS: CHANGES_REQUESTED`. When returning `STATUS: CHANGES_REQUESTED`, include `MAX_SEVERITY: CRITICAL | HIGH | MEDIUM | LOW` and an itemized list of issues/bugs with each item tagged by severity (`[CRITICAL]`, `[HIGH]`, `[MEDIUM]`, or `[LOW]`).
- **Cleanup:** Once the verdict is received, call `swarm(action="kill", name="review-<n>-<i>")`.

### Step 4: Bug Fix Loop (MCP Executor <-> `swarm` `Neon - High` reviewer)
- **Trigger:** Reviewer returns `STATUS: CHANGES_REQUESTED`.
- **Model Escalation Rules:**
  - If `MAX_SEVERITY` is `LOW` or `MEDIUM`: keep the sub-task's current MCP executor model (`<Hydrogen>` stays `<Hydrogen>`, `<Neon>` stays `<Neon>`).
  - If `MAX_SEVERITY` is `HIGH` or `CRITICAL`:
    - If current MCP executor model is `<Hydrogen>`: escalate immediately to `<Neon>` for this fix iteration and all remaining fix iterations on this sub-task.
    - If current MCP executor model is `<Neon>`: escalate immediately to `<Carbon>` if `Carbon` was resolved in Phase 0; if `Carbon` is unavailable, keep using `<Neon>`.
- **Guardrail:** Enforce a strict limit of **3 fix iterations** (`<i> = 1..3`) per sub-task. If the sub-task still receives `STATUS: CHANGES_REQUESTED` after the 3rd fix attempt's review, **halt execution immediately** and report the unresolved issues to the user for manual intervention.
- **Action:** Call `submit_task` on `gemini-web-bridge` with:
  - `model`: `<fix MCP model>`
  - `wait`: `false`
  - `strict_model`: `true`
  - `close_tab_on_complete`: `true`
  - `prompt`: **Template B — Fix review issues**, filled per **MCP Prompt Template** above, with `{{REVIEW_ISSUES}}` = the reviewer's itemized list with severity tags (verbatim), `{{MODIFIED_FILES}}` = the union of `MODIFIED_FILES` from all previous executor runs on this sub-task, and `{{FIX_ITERATION}}` = `<i>`.
- **Poll & Re-Review:** Poll `get_task_status` until completion, parse `final_result`, and loop back to **Step 3** (`<i> + 1`).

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
  6. Proceed immediately to the next pending sub-task until the entire requested item is finished, then present a final completion summary to the user.
