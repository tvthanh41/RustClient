---
name: auto-research-runner
description: Autonomously executes one or more research tasks (`docs/tasks/RESEARCH/R-XX*.md`) sequentially using Antigravity's native dual-model Orchestrator loop paired with per-phase subagents (Plan Mode Planner + read-only `research` subagent for Stage 1–3 claim validation & RE; Execution Mode Executor + fresh `self` subagent for Stage 4 doc authoring, followed by main-thread verification, commit, and `enter_plan_mode` hand-back) instead of Swarm workers. Enforces the `docs/06_RESEARCH_TASK_FRAMEWORK.md` 4-stage lifecycle and strict relevance gating: validate every claim first, create evidence and implementation task docs only for valid points, and otherwise close the task with `STATUS: NOT_RELEVANT`. Trigger when the user asks to run or execute research tasks (e.g., "run research task R-01", "run R-01 to R-04", "run all P0 research tasks", or invokes `auto-research-runner`).
---

# Autonomous Research Task Runner (Dual-Model Orchestrator + Per-Phase Subagents)

When the user requests to execute one or more research tasks (e.g., `R-01`, `R-01..R-04`, `all P0 research tasks`), run them sequentially in the active **dual-model Orchestrator conversation** (`plan_execute_protocol`: `exit_plan_mode` / `enter_plan_mode`) with **per-phase subagents** (`invoke_subagent` with `Model: "inherit"`) to keep main-thread context lean across multi-task batches — **do not use `swarm`**.

> **Important:**
> - **Why Dual-Model Orchestrator + Per-Phase Subagents (No `swarm`):** Antigravity `swarm` workers accept only a single `model` ID and cannot run a custom Planner + Executor pairing (e.g., Gemini 4 Neon High planner + DeepSeek V4.1 Flash executor). Running the loop in the main Orchestrator thread preserves your exact Planner → Executor pairing natively, while per-phase `invoke_subagent` calls (`Model: "inherit"`) isolate large reads/writes per task:
>   - **Plan Mode (Planner model, e.g., Gemini 4 Neon High):** Main thread coordinates Phase 0 and per-task **Stages 1–3** (read-only); delegates heavy codebase/evidence reading & claim anchoring to a fresh read-only `research` subagent (inherits the Planner model, keeps raw file reads out of main context) and runs targeted read-only `objdump`/PAK/binary shell checks directly → calls `exit_plan_mode`.
>   - **Execution Mode (Executor model, e.g., DeepSeek V4.1 Flash):** Main thread delegates **Stage 4** doc authoring (`docs/evidence/*.md`, `docs/tasks/FEAT-XX/Task-XX-YY.md`, `R-XX.md`, indexes) to a fresh `self` subagent (inherits the Executor model, keeps large markdown writes out of main context), then runs post-checks, stages explicit `docs/` paths, commits, prints progress, and **immediately calls `enter_plan_mode`** if another task remains in the queue so the Planner model owns the next task's Stages 1–3.
>   - **Single-Model Fallback:** If the active session does not expose `exit_plan_mode` / `enter_plan_mode`, execute Phase A (`research` subagent + targeted RE) and Phase B (`self` subagent + verify/commit) sequentially in the main thread directly without calling `swarm`.
> - **No Review Stage:** Per `docs/06_RESEARCH_TASK_FRAMEWORK.md` §1, research tasks have **no** separate code-review or fix-loop stage (`docs/03_REVIEW_PROCESS.md` does not apply).
> - **Documentation-Only:** Neither the main thread nor any subagent may edit production Rust source files (`crates/**`), `Cargo.toml`, `Cargo.lock`, or Rust tests — only `docs/**`.

---

## Phase 0: Branch Safety Check & Queue Resolution (Planner — Read-Only)

Before starting the first research task:

1. **Git Branch Safety Check:**
   - Run `git branch --show-current` and `git status --short`. Never commit directly on `main` (per `AGENTS.md`).
   - If currently on `main`, **STOP** and ask the user whether to create/switch to a working branch before running any research tasks.
   - Record any pre-existing dirty/untracked paths so they are never accidentally staged during per-task commits.
2. **Research Queue Discovery & Dependency Ordering:**
   - Read `docs/tasks/RESEARCH/INDEX.md` to resolve the requested research task IDs (single `R-XX`, list/range, priority tier `P0`/`P1`/`P2`, or first `N` remaining).
   - Skip tasks already marked `[x] Completed`, `[x] Closed (Invalidated)`, or `[x] Closed (Already Resolved)` unless the user explicitly requests a re-run.
   - Check the `Depends On` column in `docs/tasks/RESEARCH/INDEX.md` (and `Depends on:` in each `R-XX.md`):
     - If a prerequisite is inside the requested batch, order the prerequisite **before** its dependent task (e.g., `R-05B` before `R-05A`, `R-06A`/`R-06B` before `R-11`/`R-12A`/`R-12B`).
     - If a prerequisite is still `[ ] Planned` and **not** in the requested batch, **STOP** and ask the user whether to run the prerequisite first or proceed anyway.
3. Record the ordered queue and proceed directly into Phase A for the first queued task.

---

## Subagent Hygiene Rules

1. **Model & Workspace Inheritance:**
   - Always set `Model: "inherit"` on every `invoke_subagent` call (never hardcode `flash`, `flash_lite`, or `pro`) so Plan Mode subagents inherit the Planner model and Execution Mode subagents inherit the Executor model.
   - Always set `Workspace: "inherit"` (tasks run strictly sequentially in the working tree to prevent `Task-XX-YY` numbering collisions across shared `FEAT-XX/INDEX.md`, `MASTER_TASK_INDEX.md`, `docs/evidence/README.md`, and `docs/tasks/RESEARCH/INDEX.md`; killing an `inherit` subagent never deletes the workspace).
2. **Fresh Subagent per Phase & Task:**
   - Use distinct task-specific `Role` names:
     - Plan Mode: `"<R-XX> Claim & Evidence Researcher"` (`TypeName: "research"`)
     - Execution Mode: `"<R-XX> Docs & Task Author"` (`TypeName: "self"`)
   - Never reuse a prior task's subagent for a new `<R-XX>` (only use `send_message` to clarify or fix something for the *same* `<R-XX>`).
   - After launching a subagent, stop calling tools and wait reactively for its reply — never poll.
   - Once a subagent's reply is processed (and no follow-up is needed for that phase), clean it up via `manage_subagents(Action="kill", ConversationIds=[<conversationId>])` so subagent state does not accumulate across long batches.

---

## Sequential Research Task Loop (Planner ↔ Executor Ping-Pong)

Process the ordered queue strictly **one research task `<R-XX>` at a time**:

### Phase A: Claim Validation, Relevance Gate & Deep RE (Plan Mode — Planner + `research` Subagent)

For the current queued task `<R-XX>`:

1. **Delegate Heavy Codebase & Doc Survey (`research` subagent — inherits Planner model):**
   - Call `invoke_subagent(TypeName="research", Role="<R-XX> Claim & Evidence Researcher", Model="inherit", Workspace="inherit", Prompt=...)` instructing it to:
     - Read `docs/06_RESEARCH_TASK_FRAMEWORK.md`, `docs/tasks/RESEARCH/<R-XX>.md`, relevant `docs/evidence/*.md` (from Starting Artifacts + `docs/evidence/README.md`), target `docs/tasks/FEAT-XX/INDEX.md` + `docs/tasks/MASTER_TASK_INDEX.md` (to report next free `YY` IDs and current counts), and the exact `crates/**/src/**/*.rs` files/symbols referenced by each numbered claim.
     - Return a compact, structured report (no giant raw file dumps):
       - Per-claim Rust source & existing-evidence verification (exact file paths, symbols, line hints, current behavior).
       - Exact list of legacy binary VAs / DLLs / PAK paths / hashes still needing shell verification (`objdump` / PAK extraction).
       - Target `FEAT-XX/INDEX.md` next free `YY` numbers and current `MASTER_TASK_INDEX.md` row counts.
   - Wait reactively for the `research` subagent's report, then kill it via `manage_subagents`.
2. **Targeted Binary / PAK RE & Double-Negation Checks (Main Planner — Read-Only):**
   - Run focused read-only shell commands (`objdump`, PowerShell/Python PAK/PE extractors) against canonical legacy binaries:
     - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — verify `19,681,280` bytes / SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`,
     - unpacked DLLs (`Shiina.dll`, `represent3.dll`, `Engine.dll`, `LuaLibDll.dll`, `sound.dll`), and
     - `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak`,
     following `AGENTS.md` RE Rules 1–11 (including Rule 8 double-negation with >=2 independent methods/encodings before confirming any "absent / 0 hits" claim).
   - Label every numbered claim **Confirmed**, **Partially Confirmed**, or **Not Relevant (Refuted / Already Resolved / N/A)** with concrete code/VA/PAK anchors.
3. **Stage 2 Branch Gate & Stage 3 Deep Investigation:**
   - **If genuinely blocked** by a missing required local artifact/tool or an ambiguous user scope decision that cannot be resolved from the repo/binaries, **STOP** in Plan Mode and report the exact blocker/question to the user without calling `exit_plan_mode`.
   - **If NO points in `<R-XX>.md` are valid/relevant (`STATUS: NOT_RELEVANT`):**
     - Do **not** run Stage 3.
     - Prepare a minimal Stage 4 closure spec for Execution Mode:
       - Create **zero** new `docs/evidence/*.md` files and **zero** new `docs/tasks/FEAT-*/Task-*.md` files.
       - Do **not** modify `docs/tasks/FEAT-XX/INDEX.md` or `docs/tasks/MASTER_TASK_INDEX.md`.
       - Append a dated counter-evidence `## Addendum (YYYY-MM-DD)` **only** if an existing catalog or evidence file contains an inaccurate claim (never rewrite original text).
       - Update `docs/tasks/RESEARCH/<R-XX>.md` (`Status` -> `[x] Closed (Invalidated)` or `[x] Closed (Already Resolved)`, check applicable `Done when` boxes, add one dated `Log` line with counter-evidence) and `docs/tasks/RESEARCH/INDEX.md` (row status + aggregate counts).
   - **If one or more points ARE valid (`STATUS: COMPLETED`):**
     - Complete **Stage 3 (Deep Investigation)** strictly for the valid slice only (skip non-relevant points; record refuted points in the task `Log`, plus a dated addendum to the source catalog/evidence file if inaccurate):
       - Resolve `Owned Unknowns` to exact VAs, structs, PAK paths/hashes, and Rust seams (keep any genuinely unresolvable item as an explicit `U-*` unknown with hypothesis + verification plan — never guess).
     - Prepare a complete, concrete Stage 4 spec for Execution Mode containing:
       - Exact evidence file path(s), required header fields (`Binary`, `Date`, `Confidence`, `Reproduce`, `Used by`), verified findings tables/sections, any dated addenda to existing evidence files, and `docs/evidence/README.md` row updates.
       - Exact thin, worker-ready `docs/tasks/FEAT-XX/Task-XX-YY.md` specifications per `docs/05_TASK_CREATION.md` (with allocated next free `YY` IDs, literal code contracts, symbol anchors, `STOP` conditions, `Do NOT touch`, scoped `Done when` per `docs/ENGINEERING_QUALITY_GATE.md` §8, `Depends on`), plus `FEAT-XX/INDEX.md` (`[ ] Planned`) and `MASTER_TASK_INDEX.md` (aggregate counts only) updates.
       - Exact `docs/tasks/RESEARCH/<R-XX>.md` closure edits (check all `Done when` boxes, `Status` -> `[x] Completed`, one dated `Log` line) and `docs/tasks/RESEARCH/INDEX.md` row/count updates.
4. **Hand Off to Execution Mode:**
   - Call `exit_plan_mode` with the complete Stage 4 spec for `<R-XX>`, the explicit `docs/...` file list to stage, the exact Conventional Commit message, the progress line format, and the **remaining ordered queue** after `<R-XX>`.

### Phase B: Stage 4 Doc Authoring, Guardrails, Commit & Hand-Back (Execution Mode — Executor + `self` Subagent)

Upon receiving the Planner's Stage 4 spec for `<R-XX>`:

1. **Delegate Stage 4 Doc Authoring (`self` subagent — inherits Executor model):**
   - Call `invoke_subagent(TypeName="self", Role="<R-XX> Docs & Task Author", Model="inherit", Workspace="inherit", Prompt=...)` passing the Planner's Stage 4 spec and strict rules:
     - **Documentation-only:** Edit/create **only** the specified `docs/**` files; **never** modify `crates/**`, `Cargo.toml`, `Cargo.lock`, or Rust tests; **never** run `git add` or `git commit` (the main thread verifies and commits).
     - Follow `docs/evidence/README.md` (Required Header, write-once + dated addenda) and `docs/05_TASK_CREATION.md` (~150-line thin task cap, literal contracts, symbol anchors, `STOP` conditions, scoped `Done when`).
     - Reply concisely listing every created/modified `docs/` path and confirming all `Done when` boxes and index counts were updated.
   - Wait reactively for the `self` subagent's reply, then kill it via `manage_subagents`.
   - *(Optional shortcut: for a tiny `NOT_RELEVANT` closure touching only 2–3 files, the Executor may apply those edits directly instead of spawning a `self` subagent.)*
2. **Main-Thread Post-Checks (MANDATORY for both `COMPLETED` and `NOT_RELEVANT`):**
   - Run `git branch --show-current` and `git status --short`.
   - **Branch Guardrail:** Confirm current branch is **not** `main`. If on `main`, do not commit; call `enter_plan_mode`.
   - **Documentation-Only Guardrail:** Confirm **zero** files outside `docs/` were created or modified for `<R-XX>` (ignoring pre-existing unrelated dirty/untracked paths). If violated, do not commit; call `enter_plan_mode`.
   - **Relevance Guardrail (if `NOT_RELEVANT`):** Confirm **zero** new `docs/evidence/*.md` files and **zero** new `docs/tasks/FEAT-*/Task-*.md` files were created, and neither `docs/tasks/FEAT-*/INDEX.md` nor `docs/tasks/MASTER_TASK_INDEX.md` was modified. If violated, do not commit; call `enter_plan_mode`.
   - **Index Consistency Check:** Spot-check `docs/tasks/RESEARCH/INDEX.md` (and any modified `FEAT-XX/INDEX.md` / `MASTER_TASK_INDEX.md`) to confirm row statuses and aggregate counts match reality; fix any minor count/row mismatch directly before committing.
3. **Commit (Main Thread):**
   - Stage **only** the explicit `docs/...` files created or modified for `<R-XX>` (`git add <paths>` — never `git add -A`).
   - Commit using Conventional Commits in English:
     - Completed: `git commit -m "docs(RESEARCH): complete <R-XX> (<concise summary>)"`
     - Not Relevant: `git commit -m "docs(RESEARCH): close <R-XX> as not relevant (<short reason>)"`
   - Never run `git push` or `git merge` into `main` without explicit user consent.
4. **Progress Update & Hand-Back to Planner:**
   - Output a concise 1–2 line progress update:
     - Completed: `✓ <R-XX>: COMPLETED (<short-sha>) [Dual-Model Orchestrator] — Evidence: <files> | Tasks: <ids>`
     - Not Relevant: `⊘ <R-XX>: NOT RELEVANT (<short-sha>) [Dual-Model Orchestrator] — <reason>`
   - **If more tasks remain in the ordered queue:** Immediately call `enter_plan_mode` reporting `<R-XX>` committed (`<short-sha>`), its concise summary-table fields, and naming the next queued `<R-NEXT>` so the **Planner model** runs `<R-NEXT>`'s Stage 1–3 validation and RE. **Never** start Stage 1–3 of `<R-NEXT>` in Execution Mode.
   - **If `<R-XX>` was the last task in the batch:** Output the Final Summary & Plan Gate below and finish.

---

## Context Hygiene (Multi-Task Batches)

- Per-phase `research` and `self` subagents keep raw codebase reads and full markdown file bodies out of the main thread.
- Keep main-thread shell RE outputs targeted (extract only needed VAs, struct layouts, and PAK hashes — never dump huge raw logs into the main thread).
- For very large batches (e.g., 10+ tasks), recommend `/compact` between batches if main-thread context grows large.

---

## Final Summary & Plan Gate

When the entire requested research batch finishes, present a concise final summary table to the user:

| Research ID | Status | Commit | Evidence | Created Implementation Tasks | Notes |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `R-XX` | `COMPLETED` / `NOT RELEVANT` / `BLOCKED` | `<short-sha>` | `<files or None>` | `<Task-XX-YY... or None>` | `<skipped claims / closure reason / U-* unknowns>` |

- Explicitly highlight any tasks closed as **`NOT RELEVANT`** (confirming zero evidence/task docs were created for them).
- If any implementation tasks (`Task-XX-YY.md`) were created, explicitly remind the user of **AGENTS.md Step 4 (Plan Review Gate)**: all newly generated tasks are `[ ] Planned` and require user review/approval before implementation begins.
