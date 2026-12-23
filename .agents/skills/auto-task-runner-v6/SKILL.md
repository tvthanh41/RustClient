---
name: auto-task-runner-v6
description: >-
  Runs a module's tasks and sub-tasks with Gemini Web Bridge for implementation,
  fixes, and requirement clarification. Uses a native Swarm worker pinned to
  gemini-pro-orchestrator-neon for full code review and Git-snapshot delta
  re-review. Retains v5's disposable MCP transport, complexity-based
  Helium/Neon routing, and Helium escalation on the first blocking fix.
  Use when the user asks to run an item with v6 or auto-task-runner-v6.
---

# Autonomous Task Runner v6 (MCP Execution and Swarm Review)

Act as the Coordinator when the user invokes this skill for an item such as `11-07`. Run one sub-task at a time. Delegate implementation, clarification, and fixes to Gemini Web Bridge through disposable `self` transport sub-agents. Run every code review through the native `swarm` tool using the exact model `gemini-pro-orchestrator-neon`. The Coordinator manages routing, structured results, Git snapshots, task tracking, and commits.

## Phase 0 — Verify backends and discover tasks

1. Run `git branch --show-current`. Task execution requires the approved feature branch under `AGENTS.md`. If on `main`, at a detached HEAD, or on the wrong branch, follow the applicable branch authorization before starting workers.
2. Call `bridge_status` and `list_models` on `gemini-web-bridge`. Require an active connection, at least one available slot, and unambiguous `Helium` and `Neon` model tokens. Stop and report an unavailable backend or unresolved mapping. All submissions use `strict_model: true` and the exact model and thinking level in the routing table.
3. Use native `swarm` for the reviewer. Call `swarm(action="models", all=true)` and require the exact ID `gemini-pro-orchestrator-neon`. If unavailable, stop and report the missing ID. Set the Swarm title to `Auto Task Runner v6: <item>` for a new session.
4. Read the [MCP templates](../../prompts/mcp-task-runner-templates.md) once and verify A, B, and C are present. Read the [Swarm templates](../../prompts/swarm-worker-templates.md) once and verify D1 and D2 are present. Stop and report missing templates.
5. Read the requested item's task documents and relevant feature `INDEX.md`. Identify pending sub-tasks and process them sequentially as `<n> = 1, 2, ...`. Report the verified route in one line before execution.

## Model and prompt routing

| Role | Backend | Exact model and thinking level | Template |
| :--- | :--- | :--- | :--- |
| Implement, Medium complexity | Gemini Web Bridge | `Helium` with `medium` | MCP A |
| Implement, High complexity | Gemini Web Bridge | `Helium` with `high` | MCP A |
| Implement, marked `do not assign to Helium` | Gemini Web Bridge | `Neon` with `high` | MCP A |
| Requirement clarification | Gemini Web Bridge | `Neon` with `high` | MCP C |
| Initial code review | Native Swarm | `gemini-pro-orchestrator-neon` | Swarm D1 |
| Delta re-review | Native Swarm | `gemini-pro-orchestrator-neon` | Swarm D2 |
| Fix review issues | Gemini Web Bridge | Implementation model with `high` | MCP B |

Match the explicit `do not assign to Helium` marker before matching Medium or High. If `Complexity` is missing or unsupported, ask the user for the routing decision. Promote Helium Medium to Helium High on its first blocking fix and retain that pair for all fixes on the sub-task. Implementation resubmissions reuse the initial pair. Fix resubmissions reuse the current fix pair.

## Prompt preparation and transport

- Fill prompts from their owning template, using the placeholder guide. Remove unused optional blocks and strip retained block markers. Check that no `{{` or `[OPTIONAL` remains. Send only the paths, cited sections, concise structured results, and other inputs called for by the template. Keep the MCP budgets of 120 lines for A, 60 for B, and 30 for C.
- For MCP A and B, compute `{{REFERENCE_DOCS_LINE}}` once per sub-task. For code tasks, use `Docs if needed: docs/ENGINEERING_QUALITY_GATE.md §2/§8 only.` Add `docs/REVERSE_ENGINEERING_WORKFLOW.md` and keep A's `RE` block only for applicable RE tasks. Scope executor verification to the affected crates and targets per §8.
- Keep each template's workspace boundary intact. The project root is `D:\Games\Volam\RustClient`. If a task cites any path under `D:\Games\Volam\Dev2021\`, stop and report it. MCP workers may use the template's two external read-only references only when the task or its cited evidence calls for them. Swarm reviewers stay within the repository.
- Maintain the union of executor `MODIFIED_FILES`, the latest `VERIFICATION`, active Q→A `CLARIFICATIONS`, open `ISSUES`, the highest review issue ID used, and the active fix's snapshot and results. Record any files reported by interrupted executor runs before routing. Pass each fix `NOT FIXED` note to the next reviewer. Wait for each worker's structured reply before advancing the shared working tree.

For every MCP run, use `invoke_subagent` with `TypeName: self`, `Workspace: inherit`, and `Model: inherit` (`flash` only if `inherit` is unavailable). The child model transports the request. The Bridge model in the routing table performs the work. Name the role `MCP Executor <n>`, `MCP Clarifier <n>`, or `MCP Fixer <n>-<i>`, as applicable. Give each new child the following brief with the exact pair and fully filled A, B, or C prompt:

> You are a transport-only sub-agent for sub-task `<n>` and role `<role>`. Your tools for this run are `gemini-web-bridge` `submit_task` and `get_task_status`.
> 1. Submit the filled prompt below verbatim exactly once with `model=<model>`, `thinking_level=<level>`, `wait=false`, `strict_model=true`, `close_tab_on_complete=true`, `approval_mode="auto_approve"`, `auto_retry=1`, `prepend_prefix=true`, and `append_tool_hints=true`.
> 2. Long-poll `get_task_status(task_id, wait_ms=30000–50000)` and advance `since_revision`. On `awaiting_approval`, return `STATUS: AWAITING_APPROVAL` and the task ID and pending approval detail. On failure, return `STATUS: FAILED`, task ID, and `error` or `error_code`. Leave approval, retries, and routing to the Coordinator.
> 3. On completion, return only the task ID and the verbatim `final_result` structured block.
>
> FILLED PROMPT:
> `<filled MCP Template A, B, or C>`

The Coordinator directly calls only the Phase 0 Bridge probes. Wait reactively for the transport reply. If a run fails, returns `MODEL_NOT_AVAILABLE`, or omits fields required by its template, stop the sub-task and report the failure. Surface any pending approval and wait for authorized resolution before resuming that same task. Parse A/B using `STATUS`, `MODIFIED_FILES`, `VERIFICATION`, `QUESTIONS`, and `NOTES`. Parse C using `STATUS` and `CLARIFICATIONS`.

## Sub-task execution loop

### Step 1 — Implement via MCP

Submit MCP Template A with the routed implementation pair. Omit `CLARIFICATIONS` on the first run. Pass the task path, a one- or two-line scope, relevant paths, cited evidence sections, and scoped verification commands. On `NEEDS_CLARIFICATION`, go to Step 2. On `COMPLETED`, record the modified files and verification and start Step 3 at review iteration `i = 1`.

### Step 2 — Clarify requirements via MCP

When Template A or B returns `NEEDS_CLARIFICATION`, submit MCP Template C with `Neon` and `high` and pass the worker's `QUESTIONS` verbatim. On `PARTIAL` or `UNANSWERABLE`, surface the exact unresolved decision to the user. On `ANSWERED`, accumulate the cited Q→A pairs and resubmit the interrupted template with its `CLARIFICATIONS` block populated. Keep the original iteration and, for a fix, the original pre-fix snapshot.

### Step 3 — Review via native Swarm

Use `swarm(action="add", name="review-<n>-<i>", model="gemini-pro-orchestrator-neon", workspace="inherit", brief=<filled Swarm template>)` for each review. Use a fresh, unused roster name for every review and omit `fork`. Have the reviewer send its structured verdict to `@coordinator`. Consume the verdict, then clean up that worker with `swarm(action="kill", name=<reviewer name>)` before advancing. A missing or malformed verdict blocks advancement until resolved.

- **Full review (`i = 1`)** uses Swarm D1. Pass the task ID, title, task file, modified paths, executor verification, and any binding clarifications. Review against the task and clarifications under the pre-commit process in `docs/03_REVIEW_PROCESS.md` §2. Before review, use `git add -N -- <new task-owned files>` for reported files that are still untracked, so the working-tree diff includes them.
- **Delta re-review (`i = 2, 3, 4`)** uses Swarm D2. Keep `FRESH_WORKER_HEADER` and pass the previous open issues verbatim, the cumulative files modified during this fix iteration, its fix notes, the latest verification, and the pre-fix `SNAPSHOT_REV`. Mark new task-owned files from the fix intent-to-add before review. Supply the highest previously assigned issue number in the D2 issue handoff when needed to keep new IDs unique. Evaluate the supplied Git delta and cited lines for issue closure and new `CRITICAL` or `HIGH` regressions.
- **Severity gate**. Accept `CHANGES_REQUESTED` only for blocking `CRITICAL`, `HIGH`, or `MEDIUM` defects with stable `ISS-N` IDs, exact `path:line` anchors, and concrete `Pass when:` criteria. `LOW` nits belong in `ADVISORY_NOTES` and never start a fix. `APPROVED` advances to Step 5. A valid `CHANGES_REQUESTED` at `i = 1..3` enters Step 4. At `i = 4`, stop and report all remaining blocking issues.

### Step 4 — Fix via MCP

1. Capture the pre-fix tree once for each fix index `i`, before submitting Template B. Use a temporary Git index so the snapshot includes files already marked intent-to-add. Set `GIT_INDEX_FILE` to a new, nonexistent temporary path for the snapshot commands only. Run `git read-tree HEAD`, `git add -A -- <current task-modified paths>`, then `git write-tree`. Use its tree ID as `SNAPSHOT_REV` for `git diff <SNAPSHOT_REV>` in D2. Check each command, restore the original environment, and remove the temporary index. A failed snapshot blocks the fix until resolved. This leaves the working tree and real index intact.
2. Submit MCP Template B using the fix pair. Pass the reviewer's open issues verbatim, the modified-files union, the fix iteration, scoped verification commands, and active clarifications. Limit the fix to the listed issues and the template's scoped checks and bookkeeping.
3. On `NEEDS_CLARIFICATION`, go to Step 2 with the same fix index and snapshot. On `COMPLETED`, record the fix notes and verification, accumulate all paths touched during the fix iteration, and return to Step 3 at `i + 1`. Stop after three fix attempts if the fourth review still requests changes.

### Step 5 — Update task tracking

After `APPROVED`, verify the task's completion criteria and mark the satisfied `Done when` checkboxes. Update the relevant feature index and master counts when the task's tracked status changes. The executor owns the task's log line under Templates A and B.

### Step 6 — Commit and advance

Recheck the approved feature branch and `git status --short`. Stage only the task's verified changes and related tracking edits. Commit in English using `feat(FEAT-XX): <summary>` or `fix(FEAT-XX): <summary>`. Report the short SHA and exact routes used, for example `Executor: Helium/medium | Fixer: Helium/high | Reviewer: gemini-pro-orchestrator-neon`.

Invoking v6 to run an item authorizes sequential execution of its pending sub-tasks. Continue through the requested item and summarize the result. Keep the feature completion review and explicit merge approval required by `AGENTS.md`. Any push or merge requires explicit user consent.
