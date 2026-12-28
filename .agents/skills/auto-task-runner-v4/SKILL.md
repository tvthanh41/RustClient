---
name: auto-task-runner-v4
description: Autonomously executes a module's tasks and sub-tasks using isolated Swarm workers pinned to exact models, with GPT/DeepSeek executors instead of Hydrogen. Each task's declared `Complexity` field selects the worker model (Low -> DeepSeek V4.1 Flash - High, Medium -> GPT-6.2-Sol - Medium, High -> GPT-6.3-Astra - Medium, "do not assign to Hydrogen" -> gemini-pro-orchestrator-neon); gemini-pro-orchestrator-neon also performs requirement clarification and code review, with immediate tier escalation of bug fixes on medium/high/critical review findings. Guarantees exact model routing and minimizes token consumption. Trigger when the user asks to complete or run tasks for a specific item or module using v4 / GPT executors / `auto-task-runner-v4` (e.g., "run item 11-07 with v4").
---

# Autonomous Task Runner v4 (Swarm Exact-Model Protocol — GPT/DeepSeek Executors)

When the user requests to complete the tasks and sub-tasks of a target item or module (e.g., `11-07`), act strictly as the **Swarm Coordinator**. Do not write implementation code or perform deep code reviews directly in the main conversation thread. Instead, explicitly orchestrate every step using the **`swarm`** tool so each role is pinned to its exact requested model with a fresh worker conversation.

> **Important:** Do **NOT** use `invoke_subagent` for this skill. `invoke_subagent` only accepts opaque tier aliases (`inherit`, `flash_lite`, `flash`, `pro`) and cannot guarantee exact model or thinking-level selection. Always use the `swarm` tool as specified below.

## Phase 0: Swarm Init & Exact Model Verification (MANDATORY)

Before spawning any worker, run the following startup sequence:

1. Call `swarm(action="title", title="Auto Task Runner v4: <item>")`.
2. Call `swarm(action="models", all=true)` to inspect every exact model selectable in this environment.
3. Resolve each logical role to an **exact model name** from that list:

| Logical Role | Target Model | Tier | Responsibilities |
| :--- | :--- | :--- | :--- |
| **gemini-pro-orchestrator-neon** | Exact match for `gemini-pro-orchestrator-neon` | — | Step 1 (Implementation of tasks marked "do not assign to Hydrogen"), Step 2 (Clarification), Step 3 (Code Review), Step 4 (Fixes for Neon-assigned tasks) |
| **Astra - Medium** | Exact match for GPT-6.3-Astra (Medium) | 3 | Step 1 (High-complexity Implementation), Step 4 (High-complexity Fixes, plus escalation target for lower tiers) |
| **Sol - High** | Exact match for GPT-6.2-Sol (Medium) | 2 | Step 1 (Medium-complexity Implementation), Step 4 (Medium-complexity Fixes until escalated, plus escalation target for Tier 1) |
| **DeepSeek Flash - High** | Exact match for DeepSeek V4.1 Flash (High) | 1 | Step 1 (Low-complexity Implementation), Step 4 (`LOW`-severity Fixes only, until escalated) |

4. **Strict Model Fail-Safe:**
   - If **any** of the 4 target models/thinking levels cannot be unambiguously matched in the `swarm(action="models", all=true)` output, **STOP immediately**.
   - Show the user the exact list of models returned by `swarm(action="models", all=true)` and ask which exact model name to map to each role.
   - **Never** omit `model`, never silently fall back to your own conversation model, and never guess a model name that is not in the returned list.
5. Once all 4 roles are resolved, print a 1-line summary of the verified mapping to the user before starting task execution.
6. **Git Branch Safety Check:** Run `git branch --show-current`. Never commit directly on `main` (per `AGENTS.md`). If currently on `main`, **STOP** and ask the user whether to create/switch to a feature branch (e.g., `feat/FEAT-XX-<feature-name>`) before running any tasks.

## Swarm Execution & Hygiene Rules

1. **Worker Spawning (`swarm(action="add", ...)`):**
   - Always pass the exact verified `model` string on every `add` call.
   - Always use `workspace: "inherit"` (sub-tasks execute sequentially in the current working tree; `kill` never deletes an `inherit` workspace).
   - Never pass `fork` — every worker must start with a fresh, isolated conversation.
   - Keep worker `name` strictly valid: **lowercase, starting with a letter/digit, only `a-z`, `0-9`, `-`, `_`, max 24 characters**, and never `all`, `coordinator`, or `coordinator-*`. Use a sequential sub-task counter `<n>` (`1, 2, 3...`) and iteration `<i>` (`1, 2, 3`):
     - Implement: `exec-<n>` (or `exec-<n>-r` after clarification)
     - Clarify: `clarify-<n>`
     - Review: `review-<n>-<i>`
     - Fix: `fix-<n>-<i>`
2. **Board Payload Hygiene:**
   - Swarm briefs are public on the board, so keep every `brief` compact: pass only the sub-task ID/description, relevant file paths, acceptance criteria, and required output tag. Never paste full conversation histories or large file dumps.
   - Instruct every worker to reply concisely to `@coordinator` using the exact required status tag.
   - After spawning a worker, stop calling tools and wait reactively for its message — never poll `swarm(action="status")` in a loop.
3. **Worker Cleanup (`swarm(action="kill", ...)`):**
   - Immediately `kill` each worker as soon as its reply is received and processed, so finished workers do not linger or accumulate context across sub-tasks.
4. **Task Discovery:**
   - Locate and read the task documents for the requested item (e.g., `docs/tasks/FEAT-XX/INDEX.md` and the owning `Task-XX-YY*.md` files).
   - Identify all pending sub-tasks (unfinished rows in `INDEX.md` and/or incomplete `[ ]` items in the task document).
   - Process them sequentially, one sub-task at a time, using counter `<n>` (`1, 2, 3...`).

## Model Routing by Declared Complexity

Every task document declares its complexity in its header (`- **Complexity:** ...`). The coordinator reads that field and assigns the worker model directly — there is **no** complexity-triage step.

| Declared `Complexity` field | Assigned worker model |
| :--- | :--- |
| Contains `do not assign to Hydrogen` (e.g., `[RE — Neon High] *(Evidence / binary RE only; do not assign to Hydrogen)*`) | `<gemini-pro-orchestrator-neon>` |
| Level `Low` (e.g., `[Complexity: Low]`, `` `[Complexity: Low]` (`Neon - Low`) ``) | `<DeepSeek Flash - High>` (Tier 1) |
| Level `Medium` (e.g., `[Complexity: Medium]`, `Medium`, `` `[Complexity: Medium]` (`Hydrogen - Medium`) ``) | `<Sol - Medium>` (Tier 2) |
| Level `High` (e.g., `[Complexity: High]`, `High`, `` `High` (`Neon`) ``) | `<Astra - Medium>` (Tier 3) |

- **Match order:** Check the `do not assign to Hydrogen` row first; otherwise route by the `Low` / `Medium` / `High` level token alone.
- **Legacy model hints are ignored:** Parenthetical model names left over from older runners (e.g., `(Hydrogen - Medium)`, `(Neon - Low)`, `(Neon - High)`) do **not** affect routing in v4 — only the complexity level counts.
- **Fail-Safe:** If a sub-task has no `Complexity` field, or its value matches none of the rows above (or contains more than one level), **STOP** and ask the user which model to assign. Never guess or assess complexity yourself.
- The assigned model is the sub-task's **worker model** for Steps 1, 2 (resumed executor), and 4, subject to the escalation rules in Step 4.

## Sub-Task Execution Loop

For each pending sub-task `<n>`, execute the following state machine:

### Step 1: Implementation (assigned worker model)
- **Model Routing:** Use the worker model resolved from the task's declared `Complexity` (see **Model Routing by Declared Complexity**).
- **Action:** Spawn `swarm(action="add", name="exec-<n>", model=<assigned model>, workspace="inherit", brief=...)`.
- **Brief Payload:** Sub-task details, acceptance criteria, relevant source file paths, and pointer to `docs/02_TASK_EXECUTION_FRAMEWORK.md` (if present in the repo).
- **Instruction to Executor:** Implement the sub-task cleanly and run **scoped** verification checks only (per `docs/ENGINEERING_QUALITY_GATE.md` §8): unit tests (`cargo test -p <crate> --lib`), affected integration test targets (`cargo test -p <crate> --test <target>`) for every modified module/subject (including sibling targets covering touched modules and affected downstream crates if a public API changed), scoped `cargo clippy -p <crate> --lib --test <target>... -- -D warnings`, and `cargo fmt -p <crate> -- --check`. Do **not** run `cargo test --workspace` or `cargo clippy --workspace --all-targets` (even if an older task doc lists them, unless the ticket explicitly touches workspace-wide infrastructure). If any requirement is ambiguous or missing, stop immediately without guessing and reply to `@coordinator` with a structured list of questions tagged `STATUS: NEEDS_CLARIFICATION`. Otherwise, complete the changes and reply to `@coordinator` with `STATUS: COMPLETED`, modified file paths, and verification results.
- **Cleanup:** Once the worker replies, call `swarm(action="kill", name="exec-<n>")`.

### Step 2: Requirement Clarification (`gemini-pro-orchestrator-neon`) — *Conditional*
- **Trigger:** Executor returns `STATUS: NEEDS_CLARIFICATION`.
- **Action:** Spawn `swarm(action="add", name="clarify-<n>", model=<gemini-pro-orchestrator-neon>, workspace="inherit", brief=...)`.
- **Brief Payload:** The executor's specific questions + file paths to the relevant feature spec, evidence files, or architecture docs.
- **Instruction to Clarifier:** Read-only (do **not** edit files). Answer the questions concisely based strictly on the project specifications and reply to `@coordinator`. If the specifications cannot answer a question, say so explicitly instead of guessing.
- **Cleanup & Resume:** Call `swarm(action="kill", name="clarify-<n>")`. If any question remains unanswerable from the specifications, **STOP** and ask the user. Otherwise spawn a **fresh** executor `swarm(action="add", name="exec-<n>-r", model=<assigned model>, workspace="inherit", brief=...)` with the original sub-task payload plus `gemini-pro-orchestrator-neon`'s answers to complete Step 1, and `kill` it upon completion.

### Step 3: Code Review (`gemini-pro-orchestrator-neon`)
- **Trigger:** Executor (or fix worker) returns `STATUS: COMPLETED`. Track review iteration `<i>` starting at `1`.
- **Action:** Spawn `swarm(action="add", name="review-<n>-<i>", model=<gemini-pro-orchestrator-neon>, workspace="inherit", brief=...)`. The reviewer is always a fresh worker, even when the executor was also `gemini-pro-orchestrator-neon`.
- **Brief Payload:** Sub-task acceptance criteria, list of modified files, executor's verification output, and pointer to `docs/03_REVIEW_PROCESS.md` & `docs/ENGINEERING_QUALITY_GATE.md` (if present in the repo).
- **Instruction to Reviewer:** Read-only (do **not** modify source files). Inspect `git diff` and the modified files for bugs, edge cases, missing callers/wiring, adherence to acceptance criteria, and **verification scope completeness** (confirm every modified module, sibling test target, and downstream public-API consumer was tested; do **not** run `cargo test --workspace`). Reply to `@coordinator` with strictly `STATUS: APPROVED` or `STATUS: CHANGES_REQUESTED`. When returning `STATUS: CHANGES_REQUESTED`, include `MAX_SEVERITY: CRITICAL | HIGH | MEDIUM | LOW` and an itemized list of issues/bugs with each item tagged by severity (`[CRITICAL]`, `[HIGH]`, `[MEDIUM]`, or `[LOW]`).
- **Cleanup:** Once the verdict is received, call `swarm(action="kill", name="review-<n>-<i>")`.

### Step 4: Bug Fix Loop (assigned worker model <-> `gemini-pro-orchestrator-neon` reviewer)
- **Trigger:** Reviewer returns `STATUS: CHANGES_REQUESTED`.
- **Fix Model:** By default, fixes use the sub-task's assigned worker model:
  - `gemini-pro-orchestrator-neon` tasks: always fixed by `<gemini-pro-orchestrator-neon>` (never reassigned to a GPT/DeepSeek model; no escalation applies).
  - `Astra - Medium` (Tier 3) tasks: always fixed by `<Astra - Medium>` (top executor tier; no further escalation).
  - `Sol - Medium` (Tier 2) tasks: fixed by `<Sol - Medium>` unless escalated per the rules below.
  - `DeepSeek Flash - High` (Tier 1) tasks: fixed by `<DeepSeek Flash - High>` unless escalated per the rules below.
- **Escalation Rules (Tier 1 and Tier 2 tasks only):** The current fix model starts as the assigned model and can only move **up** the tier ladder (`DeepSeek Flash - High` → `Sol - Medium` → `Astra - Medium`), never down. Once escalated, keep the new model for all remaining fix iterations on that sub-task.
  - **Immediate Severity Escalation:** Evaluate `MAX_SEVERITY` on every review (including `<i>` = 1) — do **not** wait for the lower-tier model to attempt and fail a fix:

    | Current fix model | `MAX_SEVERITY: LOW` | `MAX_SEVERITY: MEDIUM` | `MAX_SEVERITY: HIGH` / `CRITICAL` |
    | :--- | :--- | :--- | :--- |
    | `DeepSeek Flash - High` (Tier 1) | stay Tier 1 | escalate to `<Sol - Medium>` | escalate to `<Astra - Medium>` |
    | `Sol - Medium` (Tier 2) | stay Tier 2 | escalate to `<Astra - Medium>` | escalate to `<Astra - Medium>` |

  - **Repeated-Failure Escalation:** If the current fix model only receives `LOW`-severity findings and the sub-task fails review twice, escalate the 3rd fix attempt (`<i>` = 3) one tier up (Tier 1 → `<Sol - Medium>`, Tier 2 → `<Astra - Medium>`).
- **Guardrail:** Enforce a strict limit of **3 fix iterations** (`<i>` = 1..3) per sub-task. If the sub-task still receives `STATUS: CHANGES_REQUESTED` after the 3rd fix attempt's review, **halt execution immediately** and report the unresolved issues to the user for manual intervention.
- **Action:** Spawn `swarm(action="add", name="fix-<n>-<i>", model=<fix model>, workspace="inherit", brief=...)` with the sub-task acceptance criteria, modified file paths, and the reviewer's itemized bug list. Instruct it to apply fixes, re-run **scoped** verification checks on the affected crates/modules/test targets only (no `cargo test --workspace`), and reply to `@coordinator` with `STATUS: COMPLETED`.
- **Cleanup & Re-Review:** Once it replies, call `swarm(action="kill", name="fix-<n>-<i>")` and loop back to **Step 3** (`<i>` + 1).

### Step 5: Update Task Tracking (Coordinator)
- **Trigger:** Reviewer returns `STATUS: APPROVED`.
- **Action:**
  - Mark completed checklist items `[ ]` -> `[x]` in the task file (if applicable).
  - If the sub-task is tracked in `docs/tasks/FEAT-XX/INDEX.md` and `docs/tasks/MASTER_TASK_INDEX.md`, update its status row and aggregate counts per repository rules.

### Step 6: Commit Changes & Advance (Coordinator)
- **Trigger:** Step 5 is complete (review passed and task tracking updated).
- **Action:**
  1. Verify the current branch is **not** `main` (`git branch --show-current`).
  2. Inspect `git status --short` and stage **only** the files modified/created for this sub-task plus the updated task/index files (`git add <paths>` — avoid blindly staging unrelated dirty files).
  3. Commit using Conventional Commits in English:
     - `git commit -m "feat(FEAT-XX): <concise sub-task summary>"` (or `fix(FEAT-XX): ...` for bug-fix tasks).
  4. Never run `git push` or `git merge` into `main` without explicit user consent.
  5. Output a concise 1–2 line progress update in the main thread naming the commit short SHA and exact models used, including any escalation (e.g., `✓ Completed <sub-task> (<short-sha>) [Executor: <exact-model> | Fixer: <exact-model> | Reviewer: <exact-model>]`).
  6. Proceed immediately to the next pending sub-task until the entire requested item is finished, then present a final completion summary to the user.
