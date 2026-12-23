---
name: auto-task-runner-v5
description: Autonomously executes a module's tasks and sub-tasks entirely through the `gemini-web-bridge` MCP (no Swarm workers), spawning a disposable transport sub-agent per MCP run so submission/polling noise never enters the parent conversation. Every role is a `submit_task` call made by that sub-agent: implementation/fixes use the task's declared `Complexity` (Medium -> Helium + medium thinking, High -> Helium + high thinking, "do not assign to Helium" -> Neon + high thinking), and requirement clarification + code review (Full Review on i=1, Git-snapshot Delta Re-Review on i>=2) use Neon + high thinking — replacing the v1 `gemini-pro-orchestrator-neon` Swarm reviewer. Prompts come from `.agents/prompts/mcp-task-runner-templates.md`, kept short/paths-only for Gemini Web cost. Severity gating (LOW nits never trigger fix loops) and immediate Helium medium->high escalation on the first fix are preserved from v1. Trigger when the user asks to complete or run tasks for a specific item or module using v5 / all-MCP executors (e.g., "run item 11-07 with v5").
---

# Autonomous Task Runner v5 (All-MCP Protocol — Gemini Web Bridge)

When the user requests to complete the tasks and sub-tasks of a target item or module (e.g., `11-07`) with `auto-task-runner-v5`, act strictly as the **Coordinator**. Do not write implementation code, perform deep code reviews, **or call `submit_task`/`get_task_status` yourself** in the main conversation thread. Instead, for every MCP run (Implement, Clarify, Review, Fix) spawn **one fresh, disposable `self` sub-agent** via `invoke_subagent` whose only job is transport: submit the Coordinator-filled prompt via `gemini-web-bridge`, long-poll to completion, and return **only** the parsed structured block. Polling iterations, progress noise, and tool logs stay in the child's context and die with it; the parent receives a few-hundred-token result per run and keeps all routing/state/commit decisions. There are **no Swarm workers** in this variant.

> **Important:** Do **NOT** use `swarm`, and do **NOT** call `gemini-web-bridge` tools directly (except the two cheap Phase 0 probes). Use `invoke_subagent` (`TypeName: self`) once per MCP run. The sub-agent's own model is **transport only** — quality is pinned by the MCP `model` + `thinking_level` it is told to submit with, so use `inherit` for the child (it inherits the parent's BYOM model instead of burning native Antigravity quota); only fall back to `flash` if `inherit` is unavailable. Never let the child improvise prompt text, routing, retries, or approvals — it executes the brief verbatim or reports back.

## Phase 0: Bridge Init & Exact Model Verification (MANDATORY)

Before submitting any task, run the following startup sequence:

1. Verify the bridge: call `bridge_status` (`gemini-web-bridge`). If `connected` is `false` or aggregate `available_slots < 1`, **STOP immediately** and report to the user.
2. Call `list_models` (`gemini-web-bridge`) and resolve each logical role to an exact `model` token + `thinking_level` pair (the bridge selects thinking level separately from the model):

   | Logical Role | `model` | `thinking_level` | Responsibilities |
   | :--- | :--- | :--- | :--- |
   | **Helium - Medium** | `Helium` | `medium` | Step 1 (Medium-complexity Implementation) |
   | **Helium - High** | `Helium` | `high` | Step 1 (High-complexity Implementation); Step 4 (High fixes + immediate escalation for any blocking finding on Helium-Medium tasks) |
   | **Neon - High** | `Neon` | `high` | Step 1 (tasks marked "do not assign to Helium"), Step 2 (Clarification), Step 3 (Code Review), Step 4 (fixes for Neon-assigned tasks) |

3. **Strict Fail-Safe:**
   - If `Helium` or `Neon` cannot be unambiguously matched in the aggregate `available_models`, **STOP immediately**, show the user the returned list, and ask which exact model name to map to each role.
   - Never omit `model`/`thinking_level`, never silently fall back to another model or a lower thinking level, and never submit with `strict_model: false` to paper over a missing model.
   - Note: a token may exist on only some connected extensions; with `strict_model: true` the bridge fails that submission with `MODEL_NOT_AVAILABLE` instead of substituting — report it and STOP (do not retry on a different model).
4. **Load Prompt Templates:** Read [`.agents/prompts/mcp-task-runner-templates.md`](../../prompts/mcp-task-runner-templates.md) once. If missing or lacking **Template A**, **B**, **C**, **D1**, or **D2**, **STOP** and report to the user.
5. Once both tokens are resolved, print a 1-line summary of the verified mapping to the user before starting task execution.
6. **Git Branch Safety Check:** Run `git branch --show-current`. Never commit directly on `main` (per `AGENTS.md`). If currently on `main`, **STOP** and ask the user whether to create/switch to a feature branch (e.g., `feat/FEAT-XX-<feature-name>`) before running any tasks.

## Gemini Web Execution & Cost Rules (MANDATORY)

Gemini Web makes each `submit_task` a fresh tab with no memory, per-call quota, and slow tool round-trips — so the Coordinator is the only state holder and every prompt must be minimal:

1. **Coordinator-held state (never re-derive, never paste history):** After each run, record `MODIFIED_FILES` (running union), `VERIFICATION_SUMMARY`, `CLARIFICATIONS`, open `ISSUES`, and `$SNAPSHOT_REV`. Pass only the trimmed slice the next template needs (e.g., D2 gets open issues + fix notes + delta files — never the full prior diff or executor transcript). The parent's per-run intake is **only** the child's returned structured block — never forward a child's raw polling/status output into the next brief as "context".
2. **Paths only, never contents:** Payloads carry relative paths + section/line anchors. Never paste file bodies, full task docs, full diffs, or conversation history into a prompt; the worker reads locally. Never put a content dump in `{{SCOPE}}` (1–2 lines), `{{RELEVANT_FILES}}`, or `{{CLARIFICATIONS}}`.
3. **Bridge prefix defaults stay on:** Submit with `prepend_prefix: true` and `append_tool_hints: true` (the defaults) so the bridge injects its worker guardrails/tool hints — do not restate generic tool instructions in the prompt. Keep `auto_retry: 1` (higher only burns quota on UI retries).
4. **Sequential fresh transport sub-agents, long-poll inside the child:** The working tree and git index are shared, so run **one sub-task at a time** — never spawn parallel executor sub-agents against the same tree, and wait reactively for each child's reply (no polling `manage_subagents` in a loop). Per MCP run the parent spawns exactly one fresh `self` sub-agent (`Role`: `MCP Executor <n>`, `MCP Clarifier <n>`, `MCP Reviewer <n>-<i>`, `MCP Fixer <n>-<i>`; `-r` suffix after clarification) with the **Transport Brief** from **MCP Prompt Templates** below; the child submits with `wait: false`, long-polls `get_task_status(task_id, wait_ms=30000–50000)` advancing `since_revision`, and returns only `task_id` + the structured block. The child is discarded after its reply — there is no kept-alive worker, including for Delta Re-Review (fresh tab + fresh child per iteration; state travels in the prompt, per rule 1). Do not use `wait_for_task` from the parent at all.
5. **Approvals don't stall the loop:** The transport brief submits with `approval_mode: "auto_approve"` so local-workspace confirmation cards don't pause the run, and the child must **never** call `respond_to_approval` itself. If a run surfaces `phase: "awaiting_approval"`, the child stops and returns `AWAITING_APPROVAL` + the pending detail to the parent; the parent shows it to the user and only then spawns a follow-up child (or instructs resume) — approval authority stays with the human/parent, never the disposable child.
6. **Thinking level is the cost dial:** Submit exactly the routed `thinking_level` — do not "be safe" and bump Medium tasks to `high`. Escalation happens only per Step 4's rule (first blocking fix), never preemptively.
7. **Fail fast, never blind-retry:** If the child returns `FAILED` / `MODEL_NOT_AVAILABLE` (or the run failed with an `error`/`error_code`), report it to the user and **STOP** that sub-task — the child must not retry, resubmit, or change `model`/`thinking_level` on its own. Any resubmit is a parent decision with the identical prompt (cost accounted), spawned as a new child.
8. **Workspace & Path Boundary (MANDATORY in every prompt):**
   - Every prompt MUST forbid the worker from accessing, reading, searching, running commands against, or citing `D:\Games\Volam\Dev2021\Client2021` or anything under `D:\Games\Volam\Dev2021\` (the template text already carries this line — never weaken it).
   - The ONLY allowed external read-only references (strictly when cited by the task or evidence) are `D:\Games\Volam\Client-2021-Offline-Original` and `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`.
   - Never pass paths under `D:\Games\Volam\Dev2021\` in any placeholder. If a task document cites such a path, **STOP** and report to the user.
9. **Task Discovery:** Locate and read the task documents for the requested item (e.g., `docs/tasks/FEAT-XX/INDEX.md` and the owning `Task-XX-YY*.md` files). Identify all pending sub-tasks (unfinished rows in `INDEX.md` and/or incomplete `[ ]` items in the task document). Process them sequentially, one sub-task at a time, using counter `<n>` (`1, 2, 3...`).

## Model Routing by Declared Complexity

Every task document declares its complexity in its header (`- **Complexity:** ...`). The Coordinator reads that field and assigns the MCP `model` + `thinking_level` pair directly — there is **no** complexity-triage step.

| Declared `Complexity` field | Assigned MCP pair |
| :--- | :--- |
| `[Complexity: Medium]` | `model=Helium`, `thinking_level=medium` |
| `[Complexity: High]` | `model=Helium`, `thinking_level=high` |
| Contains `do not assign to Helium` (e.g., `[RE — Neon High] *(Evidence / binary RE only; do not assign to Helium)*`) | `model=Neon`, `thinking_level=high` |

- **Fail-Safe:** If a sub-task has no `Complexity` field, or its value matches none of the rows above, **STOP** and ask the user which pair to assign. Never guess or assess complexity yourself.
- The assigned pair is the sub-task's **worker pair** for Steps 1, 2 (resubmission), and 4, subject to the escalation rule in Step 4.
- **Clarifier and Reviewer always use** `model=Neon`, `thinking_level=high` (the v1 `gemini-pro-orchestrator-neon` Swarm role, now via MCP), regardless of the executor's pair. A fresh MCP tab per review is mandatory even when the executor was also Neon — never reuse executor output as the review.

## MCP Prompt Templates (Single Source for All Roles)

Every `submit_task` prompt (Step 1 Implement, Step 2 Clarifier + resubmission, Step 3 Full/Delta Review, Step 4 Fix) **MUST** be generated from:

> **[`.agents/prompts/mcp-task-runner-templates.md`](../../prompts/mcp-task-runner-templates.md)**

Do not improvise prompt wording in prose; fill all placeholders per its *Placeholder guide*, delete unused `[OPTIONAL: ...]` blocks (markers included), and verify no `{{` or `[OPTIONAL` remains. Before submitting, check the prompt budgets in that file (Implement ≤120 lines, Fix ≤60, Clarifier ≤30, Full Review ≤80, Delta ≤50) — over budget means extract anchors/slices, not wider reads.

**`{{REFERENCE_DOCS_LINE}}` selection (compute once per sub-task, reuse for A/B):** default for code tasks is the one-liner `Docs if needed: docs/ENGINEERING_QUALITY_GATE.md §2/§8 only.`; append `docs/REVERSE_ENGINEERING_WORKFLOW.md` (and keep Template A's `[OPTIONAL: RE]` block) only for RE/binary tasks. Never paste doc contents, and never name a process doc (`02`/`03`/`04`/`05`) the sub-task doesn't need — the reviewer templates deliberately omit `ENGINEERING_QUALITY_GATE.md` per `docs/03_REVIEW_PROCESS.md` §2.

**Parsing `final_result`:** read `STATUS`, `MODIFIED_FILES`, `VERIFICATION`, `QUESTIONS`, and `NOTES` from the structured block only. For Template B runs, `NOTES` holds one `FIXED | NOT FIXED (<reason>)` line per review issue; carry every `NOT FIXED` line into the next D2 prompt. If the block is malformed/missing fields, treat the run as `FAILED` cost-wise: do not re-ask the worker to elaborate (that burns a second full run) — record what is recoverable and STOP for user direction.

**Transport Brief (the ONLY thing a child sub-agent receives per MCP run):** Fill the role/params/prompt slots and pass verbatim as the `invoke_subagent` prompt (`TypeName: self`, `Model: inherit` (keeps the child on the parent's BYOM model) unless unavailable → `flash`, `Workspace: inherit`); the child reads no skill/template files itself — the prompt arrives pre-filled, which keeps its context (and its cost) minimal:

> You are a transport-only sub-agent for sub-task `<n>` (<Step/Role>). Do NOT implement, review, or reason about code; do NOT edit files or run git.
> 1. Call `gemini-web-bridge` `submit_task` **once** with exactly: `model=<model>`, `thinking_level=<level>`, `wait=false`, `strict_model=true`, `close_tab_on_complete=true`, `approval_mode="auto_approve"`, `auto_retry=1`, `prepend_prefix=true`, `append_tool_hints=true`, and the filled prompt below **verbatim**.
> 2. Poll `get_task_status(task_id, wait_ms=30000–50000)` advancing `since_revision` until `completed`/`failed`. If `phase` becomes `awaiting_approval`: STOP polling and return `STATUS: AWAITING_APPROVAL` + the pending-approval detail. If `failed`: return `STATUS: FAILED` + `error`/`error_code`. Never retry, resubmit, approve, or change model/thinking level.
> 3. On `completed` return ONLY: `task_id: <id>` and the `final_result` structured block verbatim — strip all progress/thinking/tool-call noise. Reply with nothing else.
>
> FILLED PROMPT:
> <filled Template A/B/C/D1/D2 text>

## Sub-Task Execution Loop

For each pending sub-task `<n>`, execute the following state machine. `<worker pair>` below means the Complexity-routed `model` + `thinking_level` for this sub-task.

### Step 1: Implementation (`<worker pair>` via MCP)
- **Action:** Spawn one transport sub-agent (`invoke_subagent`: `TypeName=self`, `Role=MCP Executor <n>`, `Model=inherit`, `Workspace=inherit`) with the **Transport Brief** carrying `model=<worker model>`, `thinking_level=<worker level>`, and **Template A — Implement** filled (`CLARIFICATIONS` deleted on first run) as the verbatim prompt.
- **Prompt payload:** `{{TASK_FILE}}`, 1–2 line `{{SCOPE}}`, `{{RELEVANT_FILES}}` (paths from Steps), `{{EVIDENCE_FILES}}` (cited sections only), `{{REFERENCE_DOCS_LINE}}` per above, and the template's built-in path-boundary rule. The template already instructs: follow Steps in order, run **scoped** verification once (per `docs/ENGINEERING_QUALITY_GATE.md` §8 — never `cargo test --workspace` / `cargo clippy --workspace --all-targets`), append exactly 1 `## Log` line, never tick `Done when`, edit indexes, or run git commits (Coordinator duties).
- **Parse child reply:** When the child returns, record `MODIFIED_FILES` as the sub-task's running union (the child's context is discarded; nothing else carries over). On `NEEDS_CLARIFICATION` → Step 2; on `FAILED`/`AWAITING_APPROVAL` → fail-fast/approval rules above.

### Step 2: Requirement Clarification (Neon + high via MCP) — *Conditional*
- **Trigger:** Executor or Fixer returns `STATUS: NEEDS_CLARIFICATION` (from either Step 1 or Step 4).
- **Action:** Spawn one transport sub-agent (`Role=MCP Clarifier <n>`) with the **Transport Brief** (`model=Neon`, `thinking_level=high`, **Template C — Clarifier**) and `{{QUESTIONS}}` = the worker's questions verbatim. (No kept-alive conversation — the fresh child + fresh MCP tab read only the named inputs; the child is transport only, the clarification reasoning happens in the Neon MCP run.)
- **Route:** If `STATUS` is `PARTIAL` or `UNANSWERABLE`, **STOP** and ask the user. Otherwise store the Q→A pairs as the sub-task's active `CLARIFICATIONS` and resubmit the interrupted step with the block kept — Step 1 reruns Template A, Step 4 reruns Template B **without incrementing** fix iteration `<i>`. Both resubmissions reuse the original `<worker pair>` (subject to Step 4 escalation).

### Step 3: Code Review (Neon + high via MCP — Full on `i = 1`, Delta on `i >= 2`)
- **Trigger:** Executor (or Fixer) returns `STATUS: COMPLETED`. Track review iteration `<i>` starting at `1`.
- **Iteration `i = 1` (Full Review — Template D1):**
  - Spawn one transport sub-agent (`Role=MCP Reviewer <n>-1`) with the **Transport Brief** (`model=Neon`, `thinking_level=high`, **Template D1 — Full Review**) carrying `{{MODIFIED_FILES}}`, `{{VERIFICATION_SUMMARY}}` verbatim, and `CLARIFICATIONS` if Step 2 ran.
  - Follows `docs/03_REVIEW_PROCESS.md` §2 (pre-commit adaptation): review against `<task_file_path>` only — do **not** point the reviewer at `docs/ENGINEERING_QUALITY_GATE.md` or evidence files.
  - **Severity Gating:** Only `CRITICAL`, `HIGH`, or `MEDIUM` defects return `STATUS: CHANGES_REQUESTED` with stable `[ISS-N]` IDs, `<path>:<line>`, and `Pass when:` criteria. `LOW` doc/comment-only nits go to `ADVISORY_NOTES` with `STATUS: APPROVED` (never trigger a fix loop for `LOW` nits).
- **Iteration `i >= 2` (Delta Re-Review — Template D2):**
  - **Do NOT re-read the entire task or full `git diff` from scratch** — and because every MCP run is a fresh tab *and* a fresh transport child, there is no stateful reviewer to lean on: the Coordinator must pass the trimmed state (`{{SNAPSHOT_REV}}`, `{{FIX_MODIFIED_FILES}}`, `{{OPEN_ISSUES}}`, `{{FIX_NOTES}}`, latest `{{VERIFICATION_SUMMARY}}`) in the D2 prompt so the reviewer still inspects ONLY `git diff {{SNAPSHOT_REV}}` and the cited lines. Spawn a new child (`Role=MCP Reviewer <n>-<i>`) per iteration — never reuse the executor's child.
  - Reviewer checks ONLY closure of open `ISS-*` items and `CRITICAL`/`HIGH` regressions in the delta (anti-nitpick lock prevents new `LOW`/`MEDIUM` nits on untouched code).
- **Route:** `APPROVED` → Step 5. `CHANGES_REQUESTED` → Step 4 (both the reviewer tab and its transport child are already finished/consumed; nothing to keep alive or kill).

### Step 4: Bug Fix Loop (`<worker pair>` via MCP <-> Neon + high reviewer)
- **Trigger:** Reviewer returns `STATUS: CHANGES_REQUESTED` (only possible for `MEDIUM`/`HIGH`/`CRITICAL` under Severity Gating).
- **Fix Pair & Escalation:**
  - Neon-assigned tasks: always `model=Neon`, `thinking_level=high` (never reassigned to Helium).
  - `Helium - High` tasks: always `model=Helium`, `thinking_level=high`.
  - `Helium - Medium` tasks: **escalate immediately to `thinking_level=high`** on the first fix iteration (`<i> = 1`, same `model=Helium`) and keep `high` for all remaining fix iterations on that sub-task (since `LOW` findings do not enter Step 4, every blocking finding is `MEDIUM`/`HIGH`/`CRITICAL`).
- **Guardrail:** Enforce a strict limit of **3 fix iterations** (`<i> = 1..3`) per sub-task. If the sub-task still receives `STATUS: CHANGES_REQUESTED` after the 3rd fix attempt's review (`review i = 4`), **halt execution immediately** and report the unresolved `ISS-*` items to the user for manual intervention. Never spend a 4th fix run "to be safe" — each fix+review cycle is two full Gemini Web runs.
- **Git Snapshot (MANDATORY before every fix submit):** If the working tree has new untracked files from Step 1 or a prior fix, mark them intent-to-add first: `git add -N <untracked_files>`. Capture the pre-fix tree without modifying the working tree or stash list: `$SNAPSHOT_REV = git stash create` (fall back to `HEAD` if clean). Save `$SNAPSHOT_REV` for Step 3 (`i + 1`).
- **Action:** Spawn one transport sub-agent (`Role=MCP Fixer <n>-<i>`) with the **Transport Brief** (`model=<fix model>`, `thinking_level=<fix level>`, **Template B — Fix review issues**) carrying `{{REVIEW_ISSUES}}` = the reviewer's open `ISSUES` verbatim, `{{MODIFIED_FILES}}` = the union of `MODIFIED_FILES` across prior runs, `{{FIX_ITERATION}}` = `<i>`, and `CLARIFICATIONS` kept if Step 2 ran. Template B scopes the worker to the cited files/lines and to re-running only the scoped verification — no full-diff dumps, no `--workspace`.
- **Parse & Route:** When the child returns: `NEEDS_CLARIFICATION` → Step 2 without incrementing `<i>`; `COMPLETED` → update the modified-files union, record this run's `FIX_MODIFIED_FILES`/`NOTES`/`VERIFICATION`, and loop back to **Step 3** (`<i> + 1`, Delta Re-Review using `$SNAPSHOT_REV`).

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
  5. Output a concise 1–2 line progress update in the main thread naming the commit short SHA and exact MCP pairs used (e.g., `✓ Completed <sub-task> (<short-sha>) [Executor: Helium/high | Reviewer: Neon/high]`).
  6. Proceed immediately to the next pending sub-task until the entire requested item is finished, then present a final completion summary to the user. *(Invoking `auto-task-runner-v5` is an explicit user override of `AGENTS.md`'s per-task pause; the Feature Completion Gate before merge to `main` remains mandatory.)*
