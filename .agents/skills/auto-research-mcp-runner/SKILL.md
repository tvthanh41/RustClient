---
name: auto-research-mcp-runner
description: Autonomously executes research tasks (`docs/tasks/RESEARCH/R-XX*.md` or ad-hoc research requests) via `gemini-web-bridge` MCP (`Neon`) using an externalized stateless Orchestrator ↔ Sub-Agent loop. Instead of Gemini Web spawning internal sub-agents, each Orchestrator round returns structured sub-agent requests (inline or `.md` prompt files under `.agents/tmp/research/<TASK_ID>/subagents/`); Antigravity executes each sub-agent sequentially as its own fresh MCP task via transport-only `invoke_subagent` children, collects their output files in `.agents/tmp/research/<TASK_ID>/`, and feeds them into the next Orchestrator round until finalization (`FINALIZE_COMPLETE` or `FINALIZE_NOT_RELEVANT`). Enforces `docs/06_RESEARCH_TASK_FRAMEWORK.md`, per-task special requirements, strict write boundaries, and post-checks before committing. Trigger when the user invokes `auto-research-mcp-runner` or asks to run research tasks through Gemini Web Bridge MCP with externalized sub-agents.
---

# Autonomous Research MCP Runner (Externalized Stateless Sub-Agent Loop)

When the user requests to run one or more research tasks (`R-XX`, `R-19B..R-21B`, `all P1 research tasks`, or an ad-hoc research request) via `auto-research-mcp-runner`, act strictly as the **External Coordinator**.

Do **not** perform deep RE or research synthesis directly in the main Antigravity thread, and do **not** call `submit_task` or `get_task_status` directly in the parent thread (call only Phase 0 `bridge_status` / `list_models` and `respond_to_approval` directly). Instead:
- Spawn **one fresh transport-only sub-agent** (`invoke_subagent`, `TypeName: "self"`, `Model: "inherit"`, `Workspace: "inherit"`) for **each** `gemini-web-bridge` MCP run (every Orchestrator round and every sequential Sub-Agent call) so template expansion and long-polling never bloat parent context.
- Every MCP call runs in a brand-new stateless Gemini Web tab (`close_tab_on_complete=true`), so all persistent context lives in `.agents/tmp/research/<TASK_ID>/` (gitignored via `/.agents/tmp/`) and in `{{COMMON_RULES}}`.

> **Important:**
> - **No Review Stage:** Per `docs/06_RESEARCH_TASK_FRAMEWORK.md` §1, research tasks have no separate code-review loop (`docs/03_REVIEW_PROCESS.md` does not apply).
> - **Documentation-Only:** Neither the Coordinator nor any MCP tab may edit production Rust source files (`crates/**`), `Cargo.toml`, `Cargo.lock`, or Rust tests — only `docs/**` (and gitignored `.agents/tmp/research/<TASK_ID>/**`).
> - **Sequential Execution:** Run queued research tasks sequentially and run each round's requested sub-agents **sequentially** (one MCP tab at a time) to prevent Ghidra/REA DB lock conflicts, file-write races, and CAPTCHA rate-limit spikes.

## Default Limits & Model Routing

| Parameter | Default | Rule |
| :--- | :--- | :--- |
| `MAX_ROUNDS` | `4` | On Round `== MAX_ROUNDS`, Orchestrator must finalize (recording unresolved gaps as explicit `U-*` unknowns per `docs/06_RESEARCH_TASK_FRAMEWORK.md`) rather than dispatching more sub-agents, unless the user explicitly overrides `MAX_ROUNDS`. |
| `MAX_SUBAGENTS_PER_ROUND` | `4` | If Orchestrator requests more than `MAX_SUBAGENTS_PER_ROUND`, stop and report the protocol violation instead of launching unbounded tabs. |
| Orchestrator MCP model | `<Neon>`, `thinking_level=high` | Always `strict_model=true`, `wait=false`, `close_tab_on_complete=true`. |
| Sub-Agent MCP model | `<Neon>`, `thinking_level=<medium \| high>` | Read from Orchestrator's `THINKING_LEVEL` field (`medium` for Rust/doc/evidence lookups, `high` for binary RE/Ghidra/Frida). Never omit `thinking_level` or fall back to Hydrogen/Carbon. |

## Phase 0: Pre-Flight, Bridge Verification & Queue Resolution

Before starting the first research task:

1. **Verify `gemini-web-bridge` MCP:**
   - Call `bridge_status` (server: `gemini-web-bridge`). If `bridge.connected` is `false` or `available_slots < 1`, **STOP immediately** and report to the user.
   - Call `list_models` (server: `gemini-web-bridge`) and resolve the exact match for **`Neon`** (e.g., `4 Neon`). If `Neon` cannot be unambiguously matched, **STOP** and ask the user which exact model name to use.
2. **Git Branch Safety Check:**
   - Run `git branch --show-current` and `git status --short`.
   - Never commit research outputs directly on `main` (per `AGENTS.md`). If currently on `main`, **STOP** and ask the user whether to create/switch to a working branch (unless the user explicitly authorized a dry-run/no-commit or explicitly authorized committing on the current branch).
   - Record any pre-existing dirty/untracked paths (`PREEXISTING_DIRTY`) so they are never flagged or staged.
3. **Queue Discovery & Dependency Ordering:**
   - For standard `R-XX` tasks: read `docs/tasks/RESEARCH/INDEX.md`, resolve requested IDs, skip tasks already marked `[x]` unless the user asked for a re-run, and order prerequisites (`Depends On`) before dependent tasks. If a prerequisite is `[ ] Planned` and not in the batch, **STOP** and ask the user.
   - For an ad-hoc research request (no `R-XX.md`): assign a clean slug `TASK_ID` (e.g., `ADHOC-<topic>`), set `TASK_FILE = NONE (ad-hoc)`, and place the full user objective and constraints into `SPECIAL_REQUIREMENTS`.
4. Print a 1-line startup summary (`MCP Research Runner: <Neon> | Branch: <branch> | Queue: <list>`) and start the loop.

## Prompt Files

All prompt templates live inside this skill folder:

| File | Purpose |
| :--- | :--- |
| [prompts/mcp-research-common.md](prompts/mcp-research-common.md) | `{{COMMON_RULES}}` — task ID, source file, role, work dir, date, target features, out-of-scope, `SPECIAL_REQUIREMENTS`, context budget, hard boundaries, RE hygiene |
| [prompts/mcp-research-orchestrator.md](prompts/mcp-research-orchestrator.md) | Orchestrator round prompt (`DISPATCH_SUBAGENTS` / `FINALIZE_COMPLETE` / `FINALIZE_NOT_RELEVANT` / `NEEDS_USER_INPUT` / `BLOCKED`) |
| [prompts/mcp-research-subagent-wrapper.md](prompts/mcp-research-subagent-wrapper.md) | Wrapper for every sequential sub-agent MCP call |

If any prompt file is missing or lacks its `text` block, **STOP** and report the missing file.

## Transport Sub-Agent Contract (Every MCP Submission)

Never paste rendered prompt text into parent context. For every MCP call (Orchestrator round or Sub-Agent), spawn **one fresh transport-only sub-agent**:
`invoke_subagent(TypeName="self", Role="MCP Research <TASK_ID> <label>", Model="inherit", Workspace="inherit", Prompt=<Transport Brief>)`

Wait reactively for its reply (never poll `manage_subagents`), then immediately clean it up via `manage_subagents(Action="kill", ConversationIds=[<id>])`.

**Transport Brief:**
> You are a transport-only sub-agent for `{{TASK_ID}}` (`<label>`).
> 1. Read `COMMON_PATH` and `TEMPLATE_PATH`. Render ONLY `COMMON_PATH`'s `text` block using `COMMON_PLACEHOLDERS`, then insert it at `{{COMMON_RULES}}` in `TEMPLATE_PATH`'s `text` block and fill `TEMPLATE_PLACEHOLDERS`. Verify the rendered prompt starts with `@Gemini Local Workspace`, names `D:\Games\Volam\RustClient`, forbids `D:\Games\Volam\Dev2021\`, and has zero leftover `{{` markers (if any required value is missing, return `STATUS: FAILED` with the missing key).
> 2. Call `gemini-web-bridge` `submit_task` once with the rendered prompt, `model=<Neon>`, `thinking_level=<level>`, `wait=false`, `strict_model=true`, `close_tab_on_complete=true`.
> 3. Long-poll `get_task_status(task_id=..., wait_ms=50000)` until terminal or `awaiting_approval`. If `phase` becomes `"awaiting_approval"`, stop polling and return `STATUS: AWAITING_APPROVAL`, `task_id`, and `pending_approval`. If `status` is `"failed"` or `"cancelled"`, return `STATUS: FAILED` (or `CANCELLED`), `task_id`, and `error`/`error_code`. Never retry, approve, or route inside the child.
> 4. On completion, return ONLY `task_id` and the verbatim `final_result` structured block.
>
> COMMON_PATH: `.agents/skills/auto-research-mcp-runner/prompts/mcp-research-common.md`
> TEMPLATE_PATH: `<path>`
> COMMON_PLACEHOLDERS:
> - `TASK_ID`: `<value>`
> - `TASK_FILE`: `<value>`
> - `ROLE_LABEL`: `<value>`
> - `WORK_DIR`: `<value>`
> - `DATE`: `<YYYY-MM-DD>`
> - `TARGET_FEATURES`: `<value>`
> - `OUT_OF_SCOPE`: `<value>`
> - `SPECIAL_REQUIREMENTS`: `<value>`
> TEMPLATE_PLACEHOLDERS:
> - `<KEY>`: `<value>`

**Coordinator handling of transport replies:**
- **`STATUS: AWAITING_APPROVAL`:** Show `pending_approval` to the user and ask before calling `respond_to_approval`, then resume polling that `task_id` in a new transport child.
- **`STATUS: FAILED` / `CANCELLED`:** Stop immediately and report `error` / `error_code` to the user.
- **CAPTCHA circuit-breaker:** If `error` mentions `sorry/index`, `captcha`, or a browser verification challenge, **STOP immediately** — do NOT retry or submit more MCP tabs; ask the user to solve the CAPTCHA in the bridge browser before resuming (all `.agents/tmp/research/<TASK_ID>/` files stay intact for resume).

## Sequential Research Task Loop

Process each queued `<TASK_ID>` strictly one at a time:

### Step 1: Prepare Task Context & Work Dir (Local, 0 MCP Tabs)

1. If `TASK_FILE` is a `docs/tasks/RESEARCH/R-XX*.md` file, read its header and `## Out of Scope` section once to extract:
   - `TARGET_FEATURES` (from `- **Target Feature(s) for Output Tasks:**`, or `NONE`)
   - `OUT_OF_SCOPE` (compact 1-line summary of `## Out of Scope`, or `None`)
2. Merge any user-provided special instructions for this run/task into `SPECIAL_REQUIREMENTS` (or `None` if none).
3. Set `WORK_DIR = .agents/tmp/research/<TASK_ID>` and ensure `<WORK_DIR>/subagents/` exists.
4. Initialize `round = 1`, `NEW_SUBAGENT_OUTPUTS = None (initial round)`, `USER_ANSWERS = None`.

### Step 2: Orchestrator ↔ Sub-Agent Round Loop

While `round <= MAX_ROUNDS`:

1. **Run Orchestrator (`Neon`, `thinking_level=high`):**
   - Launch a transport sub-agent with `TEMPLATE_PATH = .agents/skills/auto-research-mcp-runner/prompts/mcp-research-orchestrator.md`, `ROLE_LABEL = Orchestrator (Round <round>/<MAX_ROUNDS>)`, `ROUND = <round>`, `MAX_ROUNDS = <MAX_ROUNDS>`, `MAX_SUBAGENTS_PER_ROUND = <MAX_SUBAGENTS_PER_ROUND>`, `NEW_SUBAGENT_OUTPUTS`, and `USER_ANSWERS`.
   - Wait reactively, kill the transport child, and parse the returned block (`ACTION`, `STATE_FILE`, `SUMMARY`, `SUBAGENTS`, `MODIFIED_DOCS`, `QUESTIONS_OR_BLOCKERS`).
2. **Validate `00-state.md`:**
   - Confirm `<WORK_DIR>/00-state.md` exists and is non-empty (check with `Test-Path` / `Select-String -Pattern '^#'`; never read its full body in the Coordinator).
3. **Route by `ACTION`:**
   - **`DISPATCH_SUBAGENTS`:**
     - **Guardrails:** Verify `round < MAX_ROUNDS`, `SUBAGENTS` count is `1..MAX_SUBAGENTS_PER_ROUND`, and `git status --short` shows **zero** new tracked edits outside `PREEXISTING_DIRTY` (Orchestrator must not edit `docs/**` during dispatch rounds).
     - Reset `round_outputs = []`.
     - **Run each sub-agent sequentially:**
       1. If `PROMPT_MODE == FILE`, verify `PROMPT_PATH` exists and is non-empty under `<WORK_DIR>/subagents/`, and set `ASSIGNED_TASK_DIRECTIVE = Read \`<PROMPT_PATH>\` in full and execute every instruction and question in it.`
       2. If `PROMPT_MODE == INLINE`, set `ASSIGNED_TASK_DIRECTIVE = <INLINE_PROMPT>`.
       3. Launch a fresh transport sub-agent with `TEMPLATE_PATH = .agents/skills/auto-research-mcp-runner/prompts/mcp-research-subagent-wrapper.md`, `ROLE_LABEL = Sub-Agent <ID> (Round <round>)`, `thinking_level = <THINKING_LEVEL>`, `SUBAGENT_ID = <ID>`, `OUTPUT_PATH = <OUTPUT_PATH>`, and `ASSIGNED_TASK_DIRECTIVE`.
       4. Wait reactively, kill the transport child, and verify:
          - `<OUTPUT_PATH>` exists and is non-empty (check headers with `Select-String -Pattern '^#'`, do not read full content in the Coordinator).
          - `git status --short` shows **zero** new edits to `docs/**` or `crates/**` (ignoring `PREEXISTING_DIRTY`). If violated, **STOP** and report to the user.
       5. Append `- <ID> (<STATUS>): <OUTPUT_PATH> — <SUMMARY>` to `round_outputs`.
     - Set `NEW_SUBAGENT_OUTPUTS = round_outputs`, `USER_ANSWERS = None`, `round += 1`, and continue the loop.
   - **`FINALIZE_COMPLETE` or `FINALIZE_NOT_RELEVANT`:**
     - Exit the round loop and proceed to **Step 3**.
   - **`NEEDS_USER_INPUT`:**
     - Keep `<WORK_DIR>` intact, present `QUESTIONS_OR_BLOCKERS` to the user, and wait. Once answered, set `USER_ANSWERS` and rerun the **current** `round` (do not increment `round`).
   - **`BLOCKED` (or unparseable reply):**
     - Keep `<WORK_DIR>` intact, report `SUMMARY` and `QUESTIONS_OR_BLOCKERS` to the user, and **STOP** the queue.

### Step 3: Post-Checks, Commit & Cleanup (Coordinator — Local)

*(If `SPECIAL_REQUIREMENTS` specified dry-run / no-commit, skip the commit step, report the findings & `<WORK_DIR>` path, and stop.)*

1. **Git & Scope Guardrails:**
   - Run `git branch --show-current` and `git status --short`.
   - **Branch Guardrail:** Confirm current branch is **not** `main` (unless explicitly authorized by the user for this run).
   - **Documentation-Only Guardrail:** Confirm **zero** files outside `docs/` were created or modified (ignoring `.agents/tmp/` and `PREEXISTING_DIRTY`). If violated, do **not** commit and report to the user.
   - **Relevance Guardrail (if `FINALIZE_NOT_RELEVANT`):** Confirm **zero** new `docs/evidence/*.md` files and **zero** new `docs/tasks/FEAT-*/Task-*.md` files were created, and neither `docs/tasks/FEAT-*/INDEX.md` nor `docs/tasks/MASTER_TASK_INDEX.md` was modified.
   - **Index Consistency Check:** Spot-check `docs/tasks/RESEARCH/INDEX.md` (and any modified `FEAT-XX/INDEX.md` / `MASTER_TASK_INDEX.md`) to confirm row statuses and aggregate counts match reality; fix minor count mismatches directly before committing.
2. **Commit:**
   - Stage **only** the explicit `docs/...` paths created or modified for `<TASK_ID>` (`git add -- <paths>` — never `git add -A` and never stage `PREEXISTING_DIRTY`).
   - Commit using Conventional Commits in English:
     - `FINALIZE_COMPLETE`: `git commit -m "docs(RESEARCH): complete <TASK_ID> (<concise summary>)"`
     - `FINALIZE_NOT_RELEVANT`: `git commit -m "docs(RESEARCH): close <TASK_ID> as not relevant (<short reason>)"`
   - Never run `git push` or `git merge` into `main` without explicit user consent.
3. **Temp Cleanup:**
   - After a successful commit, delete `.agents/tmp/research/<TASK_ID>/` (unless the user asked to keep temp files). Keep it whenever a task stops on `BLOCKED` or `NEEDS_USER_INPUT`.
4. **Progress Update:**
   - Print 1–2 concise lines naming `<TASK_ID>`, verdict, rounds/sub-agents used, commit short SHA, evidence files, and created task IDs, then advance to the next queued task.

## Final Summary & Plan Gate

When the requested batch finishes, output a concise summary table:

| Research ID | Status | Rounds / Sub-Agents | Commit | Evidence | Created Tasks | Notes |
| :--- | :--- | :---: | :--- | :--- | :--- | :--- |
| `R-XX` | `COMPLETED` / `NOT RELEVANT` / `BLOCKED` | `2 / 3` | `<short-sha>` | `<files or None>` | `<Task-XX-YY or None>` | `<unknowns / closure reason>` |

If any implementation tasks (`Task-XX-YY.md`) were created, explicitly remind the user of **AGENTS.md Step 4 (Plan Review Gate)**: all newly created tasks are `[ ] Planned` and require user review/approval before implementation begins.
