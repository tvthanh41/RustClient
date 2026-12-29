---
name: auto-task-runner-v10
description: Autonomously executes module tasks using exact-model Swarm workers. Medium complexity uses WorkBuddy Kimi K3.2 Flash High; High complexity uses Extra. The first blocking fix uses Extra; after one failed fix round, remaining fixes use Max. Enforces task steps, bounded discovery, checkpoint handoffs, and repairs limited to reviewer issues and pass criteria. gemini-pro-orchestrator-neon retains clarification, full and delta code review, and tasks marked "do not assign to Helium". Preserves severity gating and the three-fix limit. Trigger when the user requests auto-task-runner-v10 or asks to run an item with the WorkBuddy Kimi executor.
---

# Autonomous Task Runner v10 (WorkBuddy Kimi Executors)

When the user requests to complete the tasks and sub-tasks of a target item or module (e.g., `11-07`), act strictly as the **Swarm Coordinator**. Do not write implementation code or perform deep code reviews directly in the main conversation thread. Instead, explicitly orchestrate every step using the **`swarm`** tool so each role is pinned to its exact requested model with a fresh worker conversation.

> **Important:** Use `swarm` for this runner's roles and pass the verified exact model on every worker creation. Do not substitute `invoke_subagent` for the routing defined here.

## Instruction Precedence & Task Contract

- Within applicable higher-priority instructions, explicit user scope, model preferences, autonomy, and stopping rules take precedence over this skill's defaults. Carry those constraints into every affected worker brief; never ask again for an action already authorized.
- The task's `Steps`, `Do NOT touch`, STOP conditions, and `Done when`, plus binding `CLARIFICATIONS`, define implementation scope. Execute them in order. Evidence supplies facts; it does not authorize additional work. Do not replace the task with a new design, omit acceptance criteria, or add unrelated improvements.
- During repair, the reviewer's supplied `ISSUES` and `Pass when:` criteria define the required changes within that task contract. Follow the repair brief exactly. If an issue conflicts with the task, a binding clarification, or a user restriction, report the exact conflict through Step 2 instead of silently following one side or expanding scope.
- A scope limit never permits skipping mandatory project instructions, required verification, or a safety/access restriction. Read only the applicable instructions and referenced sections; do not load process documents for unrelated roles.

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

The requested family is WorkBuddy's `Kimi K3.2 Flash` (configured as `openai/workbuddy-ai/kimi-k3.2-flash`). Resolve each exact High/Extra/Max name above from the returned catalog. Do not substitute Open Design, Eco, or another provider's Kimi model. Apply the original complexity and review-driven escalation rules below unless the user explicitly overrides them for the active run. A run-specific override does not change this skill's defaults.

4. **Strict Model Fail-Safe:**
   - If **any** of the 4 target models/thinking levels cannot be unambiguously matched in the `swarm(action="models", all=true)` output, **STOP immediately**.
   - Show the user the exact list of models returned by `swarm(action="models", all=true)` and ask which exact model name to map to each role.
   - **Never** omit `model`, never silently fall back to your own conversation model, and never guess a model name that is not in the returned list.
5. **Load Swarm Prompt Templates:** Read [`.agents/prompts/swarm-worker-templates.md`](../../prompts/swarm-worker-templates.md) once. If missing or lacking **Template C**, **Template D1**, or **Template D2**, **STOP** and report to the user.
6. Once all 4 roles are resolved, print a 1-line summary of the verified mapping to the user before starting task execution.
7. **Git Branch Safety Check:** Run `git branch --show-current` and `git status --short`. Never commit directly on `main` (per `AGENTS.md`). If the user has authorized task branches, create/switch to the appropriate branch without asking again; otherwise obtain the required branch authorization. Preserve unrelated working-tree changes.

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
   - Never reuse a killed worker's name. For additional resumptions, use a unique suffix such as `-r2`, while preserving task and fix counters.
2. **Board Payload Hygiene:**
   - Swarm briefs are public on the board, so keep every `brief` compact: pass only the sub-task ID/description, relevant file paths, acceptance criteria, and required output tag. Never paste full conversation histories or large file dumps.
   - Instruct every worker to reply concisely to `@coordinator` using the exact required status tag.
   - After spawning a worker, stop calling tools and wait reactively for its message — never poll `swarm(action="status")` in a loop.
   - Copy the **Worker Execution Contract** below verbatim into every executor/fixer brief, including delegated helpers. A coordinator-only rule that was not passed to the worker is insufficient. Include any user restrictions that are stricter than this contract.
   - Every replacement brief must include a concise factual `HANDOFF`: current task step, completed edits and file paths, symbol-to-file map/anchors already established, verification commands/results, unresolved question (if any), and the exact next action. Use `None` for facts not yet available; never include private reasoning or a transcript dump. Do not restart discovery or repeat valid checks without a changed input or a specific unresolved question.
3. **Worker Cleanup (`swarm(action="kill", ...)`):**
   - **Executors, Fixers (`exec-*`, `fix-*`):** Validate the final `COMPLETED` or `NEEDS_CLARIFICATION` report, obtain any missing fields from that same worker, and preserve its factual handoff before killing it. `STATUS: PROGRESS` is a checkpoint, not a final result: keep that worker alive and resume waiting after processing it. Never start review, tick checkboxes, or advance a task from a progress report.
   - **Clarifiers (`clarify-*`):** Kill after processing their final answer. Honor explicit user stop instructions immediately; use the latest recorded factual checkpoint if a replacement is later authorized.
   - **Reviewer (`review-<n>`):** Prefer keeping `review-<n>` alive across fix iterations so `i >= 2` runs as a stateful Delta Re-Review without re-reading the task doc; `kill` immediately on `STATUS: APPROVED` or when the 3-iteration guardrail halts execution. (If spawning fresh `review-<n>-<i>`, kill the previous reviewer and keep `[OPTIONAL: FRESH_WORKER_HEADER]` in Template D2.)
4. **Workspace & Path Boundary (MANDATORY in every worker brief):**
   - Every worker MUST work strictly inside `D:\Games\Volam\RustClient`. Explicitly forbid accessing, reading, searching, running commands against, or citing `D:\Games\Volam\Dev2021\Client2021` or anything under `D:\Games\Volam\Dev2021\`.
   - The ONLY allowed external read-only references (strictly when cited by the task or evidence) are `D:\Games\Volam\Client-2021-Offline-Original` and `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`.
   - Never pass paths under `D:\Games\Volam\Dev2021\` in any brief. If a task document cites such a path, **STOP** and report to the user.
5. **Task Discovery:**
   - Locate and read the task documents for the requested item (e.g., `docs/tasks/FEAT-XX/INDEX.md` and the owning `Task-XX-YY*.md` files).
   - Identify all pending sub-tasks (unfinished rows in `INDEX.md` and/or incomplete `[ ]` items in the task document).
   - Process them sequentially, one sub-task at a time, using counter `<n>` (`1, 2, 3...`).

## Worker Execution Contract (MANDATORY in Every Executor/Fixer Brief)

```text
EXECUTION CONTRACT:
1. Execute the supplied task steps or reviewer repair instructions exactly, within user restrictions and mandatory project rules. Do not redesign, weaken tests/pass criteria, add unrelated cleanup, or change forbidden files. Report a concrete conflict through NEEDS_CLARIFICATION instead of improvising.
2. After mandatory instruction loading, read only the active task/relevant clauses, its cited evidence sections, supplied issue lines, and the minimum source/test ranges needed for the current step. If .codegraph/ exists, use CodeGraph before source discovery. Do not launch repository-wide searches, inspect unrelated sibling tasks/modules or logs, or reopen binaries/PAKs unless the active step or issue explicitly requires them.
3. Read each needed range once. A repeated read/search must answer a named unresolved question or inspect code changed since the previous read. Rechecking unchanged slice boundaries, imports, callers, or conventions is not progress. Do not batch unrelated discovery to evade this rule. For large files, use targeted ranges and small edits; never dump or overwrite the whole file.
4. Bound discovery: within 5 minutes or 12 read/search tool calls (whichever comes first) after mandatory instruction loading, make the first scoped implementation edit or report the exact blocker via NEEDS_CLARIFICATION. Reaching the bound does not justify inventing a blocker: if the required facts are known, the next action must implement the current step. Apply the same bound to discovery between implementation edits; required test/build runtime does not count as discovery. A concrete missing fact beyond the bound must be routed to the coordinator, not investigated indefinitely.
5. At each discovery bound and before any handoff, send a factual checkpoint: current step, modified paths, checks completed, and exact next action or blocker. Use STATUS: PROGRESS while continuing or STATUS: NEEDS_CLARIFICATION with QUESTIONS for a blocker. Do not expose private reasoning. Keep the same worker for progress checkpoints; do not wait for coordinator permission to continue an already authorized step.
6. Do not seek certainty through scratch generators, repeated line-number assertions, baseline reruns, or unrelated research. A mechanical refactor may use one scoped transformation with checked anchors, then inspect its diff and compile before the next step. Follow the task's order; run its required scoped verification after the corresponding changes. Re-run checks only after relevant changes, a failure, or a concrete unresolved concern. Do not poll background tasks; wait for their notifications.
7. For a blocker, report the exact conflicting requirement or missing fact, source/issue references, the smallest additional scope or decision needed, completed edits, valid verification, and next action. Never silently broaden scope, mark the task complete, or omit a reviewer issue. Helpers must obey this same contract and the same assigned model/thinking level.
```

The coordinator must treat a checkpoint showing repeated discovery with no edit or precise blocker as a scope violation: instruct that worker to perform the stated next implementation action or return the specific blocker. Discovery stalls do not trigger thinking-level escalation; only the review outcomes specified in Step 4 do. Do not spawn a fresh worker to repeat discovery.

## Model Routing by Declared Complexity

Every task document declares its complexity in its header (`- **Complexity:** ...`). The coordinator reads that field and assigns the worker model directly — there is **no** complexity-triage step.

| Declared `Complexity` field | Assigned worker model |
| :--- | :--- |
| `[Complexity: Medium]` | `<Kimi - High>` |
| `[Complexity: High]` | `<Kimi - Extra>` |
| Contains `do not assign to Helium` (e.g., `[RE — Neon High] *(Evidence / binary RE only; do not assign to Helium)*`) | `<gemini-pro-orchestrator-neon>` |

- **Fail-Safe:** If a sub-task has no `Complexity` field, or its value matches none of the rows above, **STOP** and ask the user which model to assign. Never guess or assess complexity yourself.
- The assigned model is the sub-task's **worker model** for Steps 1, 2 (resumed executor), and 4, subject to the escalation rules in Step 4. Resumed workers and delegated helpers retain the model and thinking level assigned to their current attempt.

## Swarm Prompt Templates (Single Source for Clarifier & Reviewer)

Every Clarifier and Reviewer brief (Step 2 Clarifier, Step 3 Full Review `i = 1`, Step 3 Delta Re-Review `i >= 2`) **MUST** be generated from:

> **[`.agents/prompts/swarm-worker-templates.md`](../../prompts/swarm-worker-templates.md)**

Do not improvise clarifier or reviewer instructions in prose; fill all placeholders per its *Placeholder guide* and remove unused `[OPTIONAL: ...]` blocks before sending.

## Sub-Task Execution Loop

For each pending sub-task `<n>`, execute the following state machine:

### Step 1: Implementation (assigned worker model)
- **Model Routing:** Use the worker model resolved from the task's declared `Complexity` (see **Model Routing by Declared Complexity**).
- **Action:** Spawn `swarm(action="add", name="exec-<n>", model=<assigned model>, workspace="inherit", brief=...)`.
- **Brief Payload:** `<task_file_path>`, concise 1–2 line scope, the current step and next action, relevant source/test paths and anchors, cited `docs/evidence/` section identifiers, pointer to `docs/02_TASK_EXECUTION_FRAMEWORK.md` (if present), the workspace/path boundary, and the verbatim **Worker Execution Contract**. Include active `CLARIFICATIONS` and a factual `HANDOFF` for every replacement; do not paste full source/evidence documents.
- **Instruction to Executor:**
  - Follow `<task_file_path>` `Steps` in order; honor its `Do NOT touch` list and STOP conditions. After the single scoped discovery pass, implement the current step before investigating later steps. For a split, move the named items and preserve exports first, then perform the specified decomposition in task order; do not design a broader architecture or audit untouched code.
  - Before replacing a local helper with a shared helper, compare the exact signatures and relevant side effects once. A mismatch with a zero-behavior-change requirement is a specific clarification request, not permission for a general runtime/PAK investigation. Stop that affected change and return the conflicting lines to Step 2.
  - **Optional Sub-Agents:** Include the executor's exact verified model in the brief. You may spawn a sub-agent if needed using `swarm(action="add", ...)` with that exact same model and thinking level passed explicitly. The sub-agent must follow your scope and restrictions and report to you. Collect its result and kill it before returning your final status to `@coordinator`.
  - Run **scoped** verification checks only (per `docs/ENGINEERING_QUALITY_GATE.md` §8): unit tests (`cargo test -p <crate> --lib`), affected integration test targets (`cargo test -p <crate> --test <target>`), scoped `cargo clippy -p <crate> --lib --test <target>... -- -D warnings`, `cargo fmt -p <crate> -- --check`, and `cargo check -p <dependent>` if a public API changed. Never run `cargo test --workspace` or `cargo clippy --workspace --all-targets`.
  - **Bookkeeping boundary:** Append exactly 1 line to `## Log` in `<task_file_path>` (`- YYYY-MM-DD: <model> — <what you did; tests N passed; clippy/fmt clean>`). Do **NOT** tick `Done when` boxes, edit `INDEX.md` / `MASTER_TASK_INDEX.md` / `RE-FINDINGS.md`, or run `git add/commit/push/checkout/merge` — those are Coordinator duties.
  - If any requirement is ambiguous or a STOP condition triggers, stop without guessing and reply to `@coordinator` with `STATUS: NEEDS_CLARIFICATION` and a numbered `QUESTIONS:` list.
  - Otherwise reply to `@coordinator` with `STATUS: COMPLETED`, `MODIFIED_FILES:` (relative paths), `VERIFICATION:` (command -> PASS/FAIL + 1-line summary), and `NOTES:`. Claim completion only when every task step and acceptance criterion is supported by the actual diff and required successful checks; a plan, partial split, baseline test pass, or progress checkpoint is not completion.
- **Cleanup:** On a final report, record `MODIFIED_FILES`, verification, and the factual handoff, then call `swarm(action="kill", name="exec-<n>")`. On `STATUS: PROGRESS`, keep the worker alive; enforce the checkpoint rule without resetting discovery or task counters.

### Step 2: Requirement Clarification (`gemini-pro-orchestrator-neon`) — *Conditional*
- **Trigger:** Executor or Fixer returns `STATUS: NEEDS_CLARIFICATION` (from either Step 1 or Step 4).
- **Action:** Spawn `swarm(action="add", name="clarify-<n>", model=<gemini-pro-orchestrator-neon>, workspace="inherit", brief=...)` using **Template C — Requirement Clarifier** from `.agents/prompts/swarm-worker-templates.md`.
- **Cleanup & Resume:** Call `swarm(action="kill", name="clarify-<n>")` immediately after parsing the reply.
  - If `STATUS` is `PARTIAL` or `UNANSWERABLE` (any question cannot be answered from specs), **STOP** and ask the user.
  - Otherwise, store/append the Q→A pairs as the sub-task's active `CLARIFICATIONS` (reused for both Step 1 resumption and any later Step 4 fix runs). Spawn a fresh worker with the **Worker Execution Contract**, `CLARIFICATIONS`, factual `HANDOFF`, and the clarifier's exact source references. Resume the interrupted step and next action without repeating completed discovery or valid verification:
    - From Step 1: `exec-<n>-r` on `<assigned model>`.
    - From Step 4: `fix-<n>-<i>-r` on `<fix model>` **without incrementing `<i>`**; preserve the original pre-fix `$SNAPSHOT_REV` so Delta Re-Review includes edits made before clarification.
  - If the same blocker returns after clarification without new evidence, do not repeat the clarification/replacement cycle. Report the unresolved conflict and follow the user's batch stopping/skipping rules, or the default STOP rule if none were supplied.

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
- **Repair Brief Validation (Coordinator):** Preserve the reviewer's issue IDs, severity, exact file/line references, and `Pass when:` text verbatim. Each blocking issue must identify a concrete defect and pass criterion. If either is missing or contradicts the task/user constraints, obtain a targeted clarification from the reviewer or Step 2 before dispatching a fix. Do not invent a repair, convert `LOW` advisories into work, silently discard an issue, or restart Step 1.
- **Action:** Spawn `swarm(action="add", name="fix-<n>-<i>", model=<fix model>, workspace="inherit", brief=...)` with:
  - `<task_file_path>` as a reference, the exact task clauses needed by the issues, active `CLARIFICATIONS`, the union of `MODIFIED_FILES`, a factual `HANDOFF`, the reviewer's verbatim `ISSUES` list (`[ISS-N][SEVERITY] <path>:<line> — ... | Pass when: ...`), the scoped verification commands, the workspace/path boundary, and the verbatim **Worker Execution Contract**.
  - **Optional Sub-Agents:** Include the fix executor's exact verified model in the brief. Delegate only a named independent portion of the supplied issues, using `swarm(action="add", ...)` with that exact same model and thinking level explicitly passed. Include the verbatim **Worker Execution Contract**, issue IDs/pass criteria, and all scope/path restrictions. Helpers report to the fixer; collect their results and kill them before the final reply.
  - **Scoped Fix & Bookkeeping Instructions:** Inspect ONLY the affected files/lines cited in `ISSUES` (e.g., `git diff -- <affected_files>`) rather than dumping the full `git diff`; fix only the listed issues; honor `Do NOT touch`; re-run **scoped** verification checks only (no `--workspace`); append 1 fix line to `## Log` (replacing the oldest own line if Log already has 5 lines); never tick `Done when`, edit `INDEX.md`, or run git commits.
  - **Strict Repair Scope:** Treat the supplied `ISSUES`, `Pass when:` criteria, `CLARIFICATIONS`, and cited file/line references as the repair scope. After loading mandatory project instructions, read only the cited code ranges and the minimum surrounding code needed for the listed fixes. Do not dump whole files or the full diff, perform repository-wide discovery, re-read unrelated task/evidence documents, or fix unrelated issues. Inspect diffs only for affected files and run the required scoped verification. If information is insufficient or a required fix needs investigation outside that scope, stop and return `STATUS: NEEDS_CLARIFICATION` with `QUESTIONS:` identifying the exact missing information or additional file/range needed instead of expanding the search. Any sub-agent must obey these same restrictions.
  - **Required Repair Sequence:** Read the supplied issue and minimum cited context once, make the smallest change satisfying its unchanged `Pass when:` criterion, inspect the affected diff, and run the specified scoped check. Repeat for each supplied issue. Do not re-review the feature, redo implementation discovery, add a different solution outside the repair brief, or weaken/remove assertions to obtain a pass.
  - **Issue Accounting:** Return exactly one result per supplied `ISS-*`, with no omissions: `[ISS-N]: FIXED — <changed path:anchor>; <Pass when verification/result>` or `[ISS-N]: NOT FIXED — <specific blocker/conflict and required clarification>`. Do not claim `FIXED` from an intention, an unrelated passing test, or an unchanged baseline.
  - If an issue contradicts `<task_file_path>`, requires scope expansion, or remains `NOT FIXED`, return `STATUS: NEEDS_CLARIFICATION` with `QUESTIONS:`, partial `MODIFIED_FILES`, actual `VERIFICATION`, and issue accounting. Otherwise return `STATUS: COMPLETED`, `MODIFIED_FILES:` (only paths touched in this fix), `VERIFICATION:`, and `NOTES:` containing every issue's `FIXED` result. Never mark task checkboxes or change tracking as a substitute for the requested repair.
- **Cleanup & Route:** Keep the worker alive on `STATUS: PROGRESS`. Before killing a fixer or forwarding a final report:
  - Validate that every supplied `ISS-*` has a result and the required check evidence. If a final report omits an issue or claims completion with `NOT FIXED`/missing verification, obtain a corrected report or clarification from the same worker; do not forward it as a completed fix or advance the counter.
  - Once the report is valid, preserve its factual handoff and call `swarm(action="kill", name="fix-<n>-<i>")`.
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
  4. Never run `git push` or `git merge` into `main` without explicit user consent. Existing batch authorization counts; do not ask for the same consent again. A merge still requires final reviewer approval and successful required verification.
  5. Output a concise 1–2 line progress update in the main thread naming the commit short SHA and exact models used (e.g., `✓ Completed <sub-task> (<short-sha>) [Executor: <exact-model> | Reviewer: <exact-model>]`).
  6. Proceed immediately to the next pending sub-task until the entire requested item is finished, then present a final completion summary to the user. *(Invoking `auto-task-runner-v10` is an explicit user override of `AGENTS.md`'s per-task pause; the Feature Completion Gate before merge to `main` remains mandatory.)*
