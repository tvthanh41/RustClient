---
name: auto-task-runner-v10
description: Autonomously executes module tasks using exact-model Swarm workers. Medium complexity uses WorkBuddy Kimi K3.2 Flash High; High complexity uses Extra. The first blocking fix uses Extra; after one failed fix round, remaining fixes use Max. gemini-pro-orchestrator-neon retains clarification, full and delta code review, and tasks marked "do not assign to Helium". Preserves severity gating and the three-fix limit. Trigger when the user requests auto-task-runner-v10 or asks to run an item with the WorkBuddy Kimi executor.
---

# Autonomous Task Runner v10 (WorkBuddy Kimi Executors)

When the user requests to complete the tasks and sub-tasks of a target item or module (e.g., `11-07`), act strictly as the **Swarm Coordinator**. Do not write implementation code or perform deep code reviews directly in the main conversation thread. Instead, explicitly orchestrate every step using the **`swarm`** tool so each role is pinned to its exact requested model with a fresh worker conversation.

> **Important:** Do **NOT** use `invoke_subagent` for this skill. `invoke_subagent` only accepts opaque tier aliases (`inherit`, `flash_lite`, `flash`, `pro`) and cannot guarantee exact model or thinking-level selection. Always use the `swarm` tool as specified below.

## Phase 0: Swarm Init & Exact Model Verification (MANDATORY)

Before spawning any worker, run the following startup sequence:

1. Call `swarm(action="title", title="Auto Task Runner v10: <item>")`.
2. Call `swarm(action="models", all=true)` to inspect every exact model selectable in this environment.
3. Resolve each logical role to an **exact model name** from that list:

| Logical Role | Target Model | Responsibilities |
| :--- | :--- | :--- |
| **gemini-pro-orchestrator-neon** | Exact match for `gemini-pro-orchestrator-neon` | Step 1 (Implementation of tasks marked "do not assign to Helium"), Step 2 (Clarification), Step 3 (Code Review), Step 4 (Fixes for Neon-assigned tasks) |
| **Kimi - Extra** | Exact match for `Kimi K3.2 Flash (Extra)` | Step 1 (High-complexity Implementation), Step 4 (first fix attempt for any Kimi task) |
| **Kimi - High** | Exact match for `Kimi K3.2 Flash (High)` | Step 1 (Medium-complexity Implementation) |
| **Kimi - Max** | Exact match for `Kimi K3.2 Flash (Max)` | Step 4 (remaining fixes after one failed Kimi fix round) |

The requested family is WorkBuddy's `Kimi K3.2 Flash` (configured as `openai/workbuddy-ai/kimi-k3.2-flash`). Resolve each exact High/Extra/Max name above from the returned catalog. Do not substitute Open Design, Eco, or another provider's Kimi model.

4. **Strict Model Fail-Safe:**
   - If **any** of the 4 target models/thinking levels cannot be unambiguously matched in the `swarm(action="models", all=true)` output, **STOP immediately**.
   - Show the user the exact list of models returned by `swarm(action="models", all=true)` and ask which exact model name to map to each role.
   - **Never** omit `model`, never silently fall back to your own conversation model, and never guess a model name that is not in the returned list.
5. **Load Swarm Prompt Templates:** Read [`.agents/prompts/swarm-worker-templates.md`](../../prompts/swarm-worker-templates.md) once. If missing or lacking **Template C**, **Template D1**, or **Template D2**, **STOP** and report to the user.
6. Once all 4 roles are resolved, print a 1-line summary of the verified mapping to the user before starting task execution.
7. **Git Branch Safety Check:** Run `git branch --show-current`. Never commit directly on `main` (per `AGENTS.md`). If currently on `main`, **STOP** and ask the user whether to create/switch to a feature branch (e.g., `feat/FEAT-XX-<feature-name>`) before running any tasks.

## Swarm Execution & Hygiene Rules

1. **Worker Spawning (`swarm(action="add", ...)`):**
   - Always pass the exact verified `model` string on every `add` call.
   - Always use `workspace: "inherit"` (sub-tasks execute sequentially in the current working tree; `kill` never deletes an `inherit` workspace).
   - Never pass `fork` — every worker must start with a fresh, isolated conversation.
   - Keep worker `name` strictly valid: **lowercase, starting with a letter/digit, only `a-z`, `0-9`, `-`, `_`, max 24 characters**, and never `all`, `coordinator`, or `coordinator-*`. Use a sequential sub-task counter `<n>` (`1, 2, 3...`) and iteration `<i>` (`1, 2, 3`):
     - Implement: `exec-<n>` (or `exec-<n>-r` after clarification)
     - Clarify: `clarify-<n>`
     - Review: `review-<n>` (kept alive for stateful Delta Re-Review `i >= 2`, or `review-<n>-<i>` if spawning fresh workers)
     - Fix: `fix-<n>-<i>` (or `fix-<n>-<i>-r` after Step 4 clarification)
2. **Board Payload Hygiene:**
   - Swarm briefs are public on the board, so keep every `brief` compact: pass only the sub-task ID/description, relevant file paths, acceptance criteria, and required output tag. Never paste full conversation histories or large file dumps.
   - Instruct every worker to reply concisely to `@coordinator` using the exact required status tag.
   - After spawning a worker, stop calling tools and wait reactively for its message — never poll `swarm(action="status")` in a loop.
3. **Worker Cleanup (`swarm(action="kill", ...)`):**
   - **Executors, Clarifiers, Fixers (`exec-*`, `clarify-*`, `fix-*`):** Immediately `kill` as soon as the reply is received and processed.
   - **Reviewer (`review-<n>`):** Prefer keeping `review-<n>` alive across fix iterations so `i >= 2` runs as a stateful Delta Re-Review without re-reading the task doc; `kill` immediately on `STATUS: APPROVED` or when the 3-iteration guardrail halts execution. (If spawning fresh `review-<n>-<i>`, kill the previous reviewer and keep `[OPTIONAL: FRESH_WORKER_HEADER]` in Template D2.)
4. **Workspace & Path Boundary (MANDATORY in every worker brief):**
   - Every worker MUST work strictly inside `D:\Games\Volam\RustClient`. Explicitly forbid accessing, reading, searching, running commands against, or citing `D:\Games\Volam\Dev2021\Client2021` or anything under `D:\Games\Volam\Dev2021\`.
   - The ONLY allowed external read-only references (strictly when cited by the task or evidence) are `D:\Games\Volam\Client-2021-Offline-Original` and `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`.
   - Never pass paths under `D:\Games\Volam\Dev2021\` in any brief. If a task document cites such a path, **STOP** and report to the user.
5. **Task Discovery:**
   - Locate and read the task documents for the requested item (e.g., `docs/tasks/FEAT-XX/INDEX.md` and the owning `Task-XX-YY*.md` files).
   - Identify all pending sub-tasks (unfinished rows in `INDEX.md` and/or incomplete `[ ]` items in the task document).
   - Process them sequentially, one sub-task at a time, using counter `<n>` (`1, 2, 3...`).

## Model Routing by Declared Complexity

Every task document declares its complexity in its header (`- **Complexity:** ...`). The coordinator reads that field and assigns the worker model directly — there is **no** complexity-triage step.

| Declared `Complexity` field | Assigned worker model |
| :--- | :--- |
| `[Complexity: Medium]` | `<Kimi - High>` |
| `[Complexity: High]` | `<Kimi - Extra>` |
| Contains `do not assign to Helium` (e.g., `[RE — Neon High] *(Evidence / binary RE only; do not assign to Helium)*`) | `<gemini-pro-orchestrator-neon>` |

- **Fail-Safe:** If a sub-task has no `Complexity` field, or its value matches none of the rows above, **STOP** and ask the user which model to assign. Never guess or assess complexity yourself.
- The assigned model is the sub-task's **worker model** for Steps 1, 2 (resumed executor), and 4, subject to the escalation rules in Step 4.

## Swarm Prompt Templates (Single Source for Clarifier & Reviewer)

Every Clarifier and Reviewer brief (Step 2 Clarifier, Step 3 Full Review `i = 1`, Step 3 Delta Re-Review `i >= 2`) **MUST** be generated from:

> **[`.agents/prompts/swarm-worker-templates.md`](../../prompts/swarm-worker-templates.md)**

Do not improvise clarifier or reviewer instructions in prose; fill all placeholders per its *Placeholder guide* and remove unused `[OPTIONAL: ...]` blocks before sending.

## Sub-Task Execution Loop

For each pending sub-task `<n>`, execute the following state machine:

### Step 1: Implementation (assigned worker model)
- **Model Routing:** Use the worker model resolved from the task's declared `Complexity` (see **Model Routing by Declared Complexity**).
- **Action:** Spawn `swarm(action="add", name="exec-<n>", model=<assigned model>, workspace="inherit", brief=...)`.
- **Brief Payload:** `<task_file_path>`, concise 1–2 line scope, relevant source/test file paths, cited `docs/evidence/` sections (paths only), pointer to `docs/02_TASK_EXECUTION_FRAMEWORK.md` (if present), and the workspace/path boundary rule forbidding `D:\Games\Volam\Dev2021\`.
- **Instruction to Executor:**
  - Follow `<task_file_path>` `Steps` in order; honor its `Do NOT touch` list and STOP conditions. Never refactor untouched code.
  - **Optional Sub-Agents:** Include the executor's exact verified model in the brief. You may spawn a sub-agent if needed using `swarm(action="add", ...)` with that exact same model and thinking level passed explicitly. The sub-agent must follow your scope and restrictions and report to you. Collect its result and kill it before returning your final status to `@coordinator`.
  - Run **scoped** verification checks only (per `docs/ENGINEERING_QUALITY_GATE.md` §8): unit tests (`cargo test -p <crate> --lib`), affected integration test targets (`cargo test -p <crate> --test <target>`), scoped `cargo clippy -p <crate> --lib --test <target>... -- -D warnings`, `cargo fmt -p <crate> -- --check`, and `cargo check -p <dependent>` if a public API changed. Never run `cargo test --workspace` or `cargo clippy --workspace --all-targets`.
  - **Bookkeeping boundary:** Append exactly 1 line to `## Log` in `<task_file_path>` (`- YYYY-MM-DD: <model> — <what you did; tests N passed; clippy/fmt clean>`). Do **NOT** tick `Done when` boxes, edit `INDEX.md` / `MASTER_TASK_INDEX.md` / `RE-FINDINGS.md`, or run `git add/commit/push/checkout/merge` — those are Coordinator duties.
  - If any requirement is ambiguous or a STOP condition triggers, stop without guessing and reply to `@coordinator` with `STATUS: NEEDS_CLARIFICATION` and a numbered `QUESTIONS:` list.
  - Otherwise reply to `@coordinator` with `STATUS: COMPLETED`, `MODIFIED_FILES:` (relative paths), `VERIFICATION:` (command -> PASS/FAIL + 1-line summary), and `NOTES:`.
- **Cleanup:** Once the worker replies, call `swarm(action="kill", name="exec-<n>")`. Record `MODIFIED_FILES` as the sub-task's running union of modified files.

### Step 2: Requirement Clarification (`gemini-pro-orchestrator-neon`) — *Conditional*
- **Trigger:** Executor or Fixer returns `STATUS: NEEDS_CLARIFICATION` (from either Step 1 or Step 4).
- **Action:** Spawn `swarm(action="add", name="clarify-<n>", model=<gemini-pro-orchestrator-neon>, workspace="inherit", brief=...)` using **Template C — Requirement Clarifier** from `.agents/prompts/swarm-worker-templates.md`.
- **Cleanup & Resume:** Call `swarm(action="kill", name="clarify-<n>")` immediately after parsing the reply.
  - If `STATUS` is `PARTIAL` or `UNANSWERABLE` (any question cannot be answered from specs), **STOP** and ask the user.
  - Otherwise, store/append the Q→A pairs as the sub-task's active `CLARIFICATIONS` (reused for both Step 1 resumption and any later Step 4 fix runs) and spawn a fresh worker to resume the interrupted step with `CLARIFICATIONS` included:
    - From Step 1: `exec-<n>-r` on `<assigned model>`.
    - From Step 4: `fix-<n>-<i>-r` on `<fix model>` **without incrementing `<i>`**.

### Step 3: Code Review (`gemini-pro-orchestrator-neon` — Full on `i = 1`, Delta on `i >= 2`)
- **Trigger:** Executor (or Fixer) returns `STATUS: COMPLETED`. Track review iteration `<i>` starting at `1`.
- **Iteration `i = 1` (Full Review — Template D1):**
  - Spawn `swarm(action="add", name="review-<n>", model=<gemini-pro-orchestrator-neon>, workspace="inherit", brief=...)` filled from **Template D1 — Full Code Review** in `.agents/prompts/swarm-worker-templates.md` (include `CLARIFICATIONS` if Step 2 ran).
  - Always a fresh worker, even when the executor was also `gemini-pro-orchestrator-neon`.
  - Follows `docs/03_REVIEW_PROCESS.md` §2 (pre-commit adaptation): review against `<task_file_path>` only — do **not** point the reviewer at `docs/ENGINEERING_QUALITY_GATE.md` or evidence files.
  - **Severity Gating:** Only `CRITICAL`, `HIGH`, or `MEDIUM` defects return `STATUS: CHANGES_REQUESTED` with stable `[ISS-N]` IDs, `<path>:<line>`, and `Pass when:` criteria. `LOW` doc/comment-only nits are recorded under `ADVISORY_NOTES` with `STATUS: APPROVED` (never trigger a fix loop for `LOW` nits).
- **Iteration `i >= 2` (Delta Re-Review — Template D2):**
  - **Do NOT re-read the entire task or full `git diff` from scratch.**
  - Send **Template D2 — Delta Re-Review** (with `{{SNAPSHOT_REV}}`, `{{FIX_MODIFIED_FILES}}`, `{{OPEN_ISSUES}}`, `{{FIX_NOTES}}`, and latest `{{VERIFICATION_SUMMARY}}`) as a follow-up to the existing `review-<n>` worker (delete `[OPTIONAL: FRESH_WORKER_HEADER]`). If a fresh worker `review-<n>-<i>` must be spawned, keep `[OPTIONAL: FRESH_WORKER_HEADER]`.
  - Reviewer checks ONLY closure of open `ISS-*` items and `CRITICAL`/`HIGH` regressions in `git diff {{SNAPSHOT_REV}}` (anti-nitpick lock prevents new `LOW`/`MEDIUM` nits on untouched code).
- **Cleanup:**
  - If `STATUS: APPROVED`: immediately `swarm(action="kill", name="review-<n>")` (or `review-<n>-<i>`) and proceed to **Step 5**.
  - If `STATUS: CHANGES_REQUESTED`: keep `review-<n>` alive (for stateful `i + 1` follow-up) unless the 3-iteration guardrail in Step 4 triggers, in which case kill it before halting.

### Step 4: Bug Fix Loop (assigned/escalated worker model <-> `gemini-pro-orchestrator-neon` reviewer)
- **Trigger:** Reviewer returns `STATUS: CHANGES_REQUESTED` (only possible for `MEDIUM`, `HIGH`, or `CRITICAL` findings under Severity Gating).
- **Fix Model & Escalation:**
  - `gemini-pro-orchestrator-neon` tasks: always fixed by `<gemini-pro-orchestrator-neon>` (never reassigned to Kimi).
  - Kimi tasks: use `<Kimi - Extra>` for the first fix attempt (`<i> = 1`), including immediate escalation from `<Kimi - High>` for Medium-complexity tasks.
  - **After one failed fix round:** If Delta Re-Review of the first fix attempt returns `STATUS: CHANGES_REQUESTED` (`review i = 2`), escalate to `<Kimi - Max>` for fix attempts `<i> = 2` and `<i> = 3`. Keep Max for the rest of that sub-task; never downgrade or reset the fix counter.
  - The initial implementation receiving `CHANGES_REQUESTED` starts the first fix round; it does not itself count as a failed fix round. `NEEDS_CLARIFICATION` resumes the same attempt on the same fix model without advancing the counter. `LOW` advisories do not trigger fixes or escalation.
- **Guardrail:** Enforce a strict limit of **3 fix iterations** (`<i> = 1..3`) per sub-task. If the sub-task still receives `STATUS: CHANGES_REQUESTED` after the 3rd fix attempt's review (`review i = 4`), kill the active reviewer, **halt execution immediately**, and report the unresolved `ISS-*` items to the user for manual intervention.
- **Git Snapshot (MANDATORY before spawning `fix-<n>-<i>`):**
  - If the working tree has new untracked files from Step 1 or a prior fix, mark them intent-to-add first: `git add -N <untracked_files>`.
  - Capture the pre-fix tree without modifying the working tree or stash list: `$SNAPSHOT_REV = git stash create` (fall back to `HEAD` if clean). Save `$SNAPSHOT_REV` for Step 3 (`i + 1`).
- **Action:** Spawn `swarm(action="add", name="fix-<n>-<i>", model=<fix model>, workspace="inherit", brief=...)` with:
  - `<task_file_path>`, active `CLARIFICATIONS` (if Step 2 ran), the union of `MODIFIED_FILES`, the reviewer's verbatim `ISSUES` list (`[ISS-N][SEVERITY] <path>:<line> — ... | Pass when: ...`), and the `Dev2021` workspace boundary rule.
  - **Optional Sub-Agents:** Include the fix executor's exact verified model in the brief. You may spawn a sub-agent if needed using `swarm(action="add", ...)` with that exact same model and thinking level passed explicitly, including the current Extra/Max escalation level. The sub-agent must follow your scope and restrictions and report to you. Collect its result and kill it before returning your final status to `@coordinator`.
  - **Scoped Fix & Bookkeeping Instructions:** Inspect ONLY the affected files/lines cited in `ISSUES` (e.g., `git diff -- <affected_files>`) rather than dumping the full `git diff`; fix only the listed issues; honor `Do NOT touch`; re-run **scoped** verification checks only (no `--workspace`); append 1 fix line to `## Log` (replacing the oldest own line if Log already has 5 lines); never tick `Done when`, edit `INDEX.md`, or run git commits.
  - **Strict Repair Scope:** Treat the supplied `ISSUES`, `Pass when:` criteria, `CLARIFICATIONS`, and cited file/line references as the repair scope. After loading mandatory project instructions, read only the cited code ranges and the minimum surrounding code needed for the listed fixes. Do not dump whole files or the full diff, perform repository-wide discovery, re-read unrelated task/evidence documents, or fix unrelated issues. Inspect diffs only for affected files and run the required scoped verification. If information is insufficient or a required fix needs investigation outside that scope, stop and return `STATUS: NEEDS_CLARIFICATION` with `QUESTIONS:` identifying the exact missing information or additional file/range needed instead of expanding the search. Any sub-agent must obey these same restrictions.
  - If a review issue contradicts `<task_file_path>` or requires guessing, return `STATUS: NEEDS_CLARIFICATION` with `QUESTIONS:`. Otherwise reply with `STATUS: COMPLETED`, `MODIFIED_FILES:` (files touched in this fix), `VERIFICATION:`, and `NOTES:` (`[ISS-1]: FIXED | NOT FIXED (<reason>)`).
- **Cleanup & Route:** Immediately `swarm(action="kill", name="fix-<n>-<i>")`:
  - If `STATUS: NEEDS_CLARIFICATION`: route to **Step 2 (Clarifier)** without incrementing `<i>`.
  - If `STATUS: COMPLETED`: update the sub-task's union of modified files, record this run's `FIX_MODIFIED_FILES`, `NOTES`, and `VERIFICATION`, and loop back to **Step 3** (`<i> + 1`, Delta Re-Review using `$SNAPSHOT_REV`).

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
  5. Output a concise 1–2 line progress update in the main thread naming the commit short SHA and exact models used (e.g., `✓ Completed <sub-task> (<short-sha>) [Executor: <exact-model> | Reviewer: <exact-model>]`).
  6. Proceed immediately to the next pending sub-task until the entire requested item is finished, then present a final completion summary to the user. *(Invoking `auto-task-runner-v10` is an explicit user override of `AGENTS.md`'s per-task pause; the Feature Completion Gate before merge to `main` remains mandatory.)*
