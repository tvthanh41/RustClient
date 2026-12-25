---
name: auto-task-doc-reviewer-v2
description: Autonomously reviews, clarifies, and splits planned task documents (`docs/tasks/FEAT-XX/Task-XX-YY[-ZZ].md`) using an evidence-first 4-stage `gemini-web-bridge` MCP (`Neon`) pipeline (Stage 1 always-on scoped evidence & PAK verification -> Stage 2 scope/conflict/code-facts & split plan -> Stage 3 per-slice draft [sequential] -> local xref/index sync -> Stage 4 unified fresh-context verify) delegated through fresh `invoke_subagent` (`Model: inherit`) transport children so MCP polling stays out of parent context, and, in full mode, `swarm` (`gemini-pro-orchestrator-neon`) for Requirement Clarification and Doc-Diff Auditing. Trigger when the user invokes `auto-task-doc-reviewer-v2` or asks to review task docs with the v2 evidence-first pipeline.
---

# Autonomous Task Doc Reviewer v2 (Evidence-First MCP Pipeline + Swarm Auditor Protocol)

When the user requests to review, harden, clarify, or split one or more planned task documents with `auto-task-doc-reviewer-v2`, act strictly as the **Coordinator**. Do not perform deep task-doc audits, rewrites, or splits directly in the main conversation thread, and do **not** call `submit_task` or `get_task_status` directly in the parent thread (call only the cheap Phase 0 `bridge_status` / `list_models` probes directly). Instead:
- **Task Doc Review / Clarify / Split / Repair (MCP Reviewer via Transport Sub-Agent):** Spawn a fresh transport-only sub-agent (`invoke_subagent`, `TypeName: "self"`, `Model: "inherit"`, `Workspace: "inherit"`) for **each** `gemini-web-bridge` MCP run (`submit_task` + `get_task_status`), using the v2 staged prompts or Template C, so polling stays out of parent context.
- **Clarification, Diff Audit & Low Fixes (`swarm`):** Orchestrate with **`swarm`** (`gemini-pro-orchestrator-neon`), using v2 Templates D and E for diff audits. The auditor applies unambiguous Low fixes directly and returns atomic Medium/High/Critical findings (`F1`, `F2`, …) with live `Source:` anchors to the Coordinator for executor repair.

> **Important:** Use `gemini-web-bridge` for the 4-stage review, splits, and executor repairs. Use `swarm` for clarification and diff audits, including Low fixes.

## Run Modes

| Mode | Trigger | Runs |
| :--- | :--- | :--- |
| `full` (default) | No mode named | Step 1 4-stage MCP pipeline -> Step 2 swarm clarification if needed -> Steps 3–4 swarm audit/repair loop -> Step 5 commit |
| `mcp-only` | User says "mcp only", "mcp-only", "skip review/audit", "no swarm" | Step 1 4-stage MCP pipeline (including its internal verify/fix loop) -> Step 5 commit. Skip swarm entirely: no Phase 0 swarm check, no Step 2 clarifier (ask the user instead), no Steps 3–4. |

In `mcp-only`, commit per task with the suffix ` (MCP-only, not swarm-audited)` unless the user says "no commit". Never commit a task with unresolved Stage 4 blockers. Leave it uncommitted, report it, and stop the queue so later diffs do not mix.

Why 4-stage evidence-first: separating **Stage 1 (scoped evidence & PAK verification)** from **Stage 2 (scope/conflict check, live Rust fact-check & split plan)** keeps each MCP tab small and focused, catches broken evidence before any Rust analysis or drafting starts, and validates task scope/requirements against the feature spec and upstream tasks even when the evidence itself is valid. Each stage reads only a small, named set of inputs and writes a file under `.agents/tmp/doc-review-v2/<TASK_ID>/` (gitignored).

## Phase 0: Dual-Backend Init & Model Verification (MANDATORY)

Before reviewing any task doc, run the following startup sequence:

1. **Verify `gemini-web-bridge` MCP (Task Doc Reviewer):**
   - Call `bridge_status` (server: `gemini-web-bridge`). If `bridge.connected` is `false` or `available_slots < 1`, **STOP immediately** and report to the user.
   - Call `list_models` (server: `gemini-web-bridge`) to inspect `available_models` and resolve **Neon:** exact match for `Neon` (e.g., `4 Neon`). Neon is the only MCP reviewer model; never use Hydrogen or Carbon (entry-level models are the *target consumers* of the hardened task docs, not the reviewers). Confirm the `submit_task` parameter schema accepts the routing-table thinking levels (`medium`, `high`) — `list_models` returns model names only, while `thinking_level` is a separate `submit_task` parameter.
   - **Strict Fail-Safe:** If `Neon` cannot be unambiguously matched in `available_models`, **STOP** and ask the user which exact model name to use. Never guess, substitute another model, or omit `model`. Likewise, if `submit_task` does not expose `thinking_level` or rejects a required level at submission, **STOP** and ask the user — never omit `thinking_level` or silently fall back to a lower level.

2. **Verify `swarm` (Clarifier & Diff Auditor) — `full` mode only; skip in `mcp-only`:**
   - Call `swarm(action="title", title="Auto Task Doc Reviewer v2: <target>")`.
   - Call `swarm(action="models", all=true)` and resolve **gemini-pro-orchestrator-neon** (exact match for `gemini-pro-orchestrator-neon`).
   - If `gemini-pro-orchestrator-neon` cannot be unambiguously matched, **STOP** and ask the user.

3. **Summary & Git Branch Safety Check:**
   - Print a 1-line summary of the verified mappings (e.g., `MCP Doc Reviewer (v2): <Neon> (thinking levels per Model Routing) | Swarm Clarifier/Auditor: <gemini-pro-orchestrator-neon>`).
   - Run `git branch --show-current` and `git status --short`. Never commit directly on `main` (per `AGENTS.md`). If currently on `main`, **STOP** and ask the user whether to create/switch to a feature branch (e.g., `feat/FEAT-XX-<feature-name>`) before reviewing/editing task docs. Record any pre-existing unrelated dirty files (`{{PREEXISTING_DIRTY}}`) so they are never flagged or staged.

## Task Discovery & Execution Hygiene

1. **Task Discovery & Ordering:**
   - Locate and read `docs/tasks/FEAT-XX/INDEX.md` and the target `Task-XX-YY[-ZZ].md` file(s).
   - Filter to `[ ] Planned` task docs (skip `[x] Completed` tasks unless the user explicitly asked to inspect them).
   - For each target task, note: (a) cited `Evidence:` sections, (b) referenced `crates/` files, (c) any unmerged `[ ] Planned` upstream tasks in `Depends on` (`{{UPSTREAM_TASK_DOCS}}`), and (d) any UI/PAK INI names or hashes (`{{PAK_INI_PATHS}}`).
   - Order the queue in dependency order (`Depends on` topological order) and process sequentially using counter `<n>` (`1, 2, 3...`).
   - **Pipeline policy:** Every task runs the 4-stage pipeline (Step 1), one task at a time, in dependency order. Stage 1 (Scoped Evidence Verification) is **always-on**. Do not batch tasks into one MCP call.
2. **Swarm Hygiene (Clarifier & Diff Auditor):**
   - Always pass `workspace: "inherit"`, never pass `fork`, and use valid names (`doc-clarify-<n>`, `doc-audit-<n>-<i>`).
   - Reconcile the reply and resolve disputed checks with the same worker before `swarm(action="kill", name=...)`.
3. **MCP Transport Sub-Agent, Polling & Approval Hygiene (`gemini-web-bridge`):**
   - **Parent boundary:** The Coordinator calls only Phase 0 `bridge_status` and `list_models` (plus `respond_to_approval` after user approval) directly. For every MCP submission (Stage 1, Stage 2, each sequential Stage 3 slice, Stage 4 verify/re-verify, or Template C repair), spawn **one fresh transport-only sub-agent** via `invoke_subagent(TypeName="self", Role="MCP <stage> <n>", Model="inherit", Workspace="inherit", Prompt=<Transport Brief>)` so template expansion and long-polling never bloat parent context. Wait reactively for the child's reply (never poll `manage_subagents`), then clean up the finished child via `manage_subagents(Action="kill", ConversationIds=[<id>])`.
   - **No-Race Rule:** Always finish and verify all local file edits (e.g., xref/index sync), `05-verify.md` checks, and `baseline-r<round>` snapshots in a **prior turn** before calling `invoke_subagent` for the next MCP stage or repair — never run mutating local commands in parallel with launching an MCP sub-agent.
   - **Transport Brief (pass ONLY paths + placeholder values — never paste the rendered template text into the parent's `invoke_subagent` call):**
     > You are a transport-only sub-agent for task `<n>` (`<stage>`).
     > 1. Read `TEMPLATE_PATH` (and `COMMON_PATH` if not `None`, plus `.agents/skills/auto-task-doc-reviewer-v2/SKILL.md` § `Shared acceptance checks` if `{{FINAL_CHECKS}}` is present). Render ONLY the template's `text` block using `PLACEHOLDERS` below. Verify the rendered prompt starts with `@Gemini Local Workspace`, names `D:\Games\Volam\RustClient`, forbids `D:\Games\Volam\Dev2021\`, and has zero leftover `{{` or `[OPTIONAL` markers (if any required value is missing, return `STATUS: FAILED` with the missing key).
     > 2. Call `gemini-web-bridge` `submit_task` once with the rendered prompt, `model=<Neon>`, `thinking_level=<level>`, `wait=false`, `strict_model=true`, `close_tab_on_complete=true`. Never omit `thinking_level` or change `model`.
     > 3. Long-poll `get_task_status(task_id=..., wait_ms=50000)` until terminal or `awaiting_approval`. If `phase` becomes `"awaiting_approval"`, stop polling and return `STATUS: AWAITING_APPROVAL`, `task_id`, and `pending_approval`. If `status` is `"failed"` or `"cancelled"`, return `STATUS: FAILED` (or `CANCELLED`), `task_id`, and `error`/`error_code`. Never retry, approve, or route inside the child.
     > 4. On completion, return ONLY `task_id` and the verbatim `final_result` structured block.
     >
     > TEMPLATE_PATH: `<path>`
     > COMMON_PATH: `<.agents/skills/auto-task-doc-reviewer-v2/prompts/mcp-doc-stage-common.md or None>`
     > PLACEHOLDERS:
     > - `<KEY>`: `<value>`
   - **Coordinator handling of transport replies:**
     - On `STATUS: AWAITING_APPROVAL`, show `pending_approval` to the user and ask before calling `respond_to_approval` (then resume polling that `task_id` in a transport child).
     - On `STATUS: CANCELLED`, stop and report `cancelled`.
     - On `STATUS: FAILED`, report `error` / `error_code` to the user and **STOP** (do not silently mark ready).
     - **CAPTCHA circuit-breaker:** If any MCP task returns `status: "failed"` with an `error` containing `sorry/index` or `captcha` (or a browser verification challenge), **STOP immediately** — do NOT retry, do NOT submit more MCP tabs, and ask the user to solve the CAPTCHA in the bridge browser before resuming.

## Model Routing

Every MCP task doc review / revision run runs on `<Neon>`. Never assign Hydrogen or Carbon to the MCP reviewer. Every `swarm` worker (Clarifier and Diff Auditor) runs on `<gemini-pro-orchestrator-neon>`.

`thinking_level` is a separate `submit_task` parameter from `model` — pass the routed level on **every** MCP submission (it is not prompt text). The model never varies; only the level does:

| MCP call | `thinking_level` | Why |
| :--- | :--- | :--- |
| Stage 1 — Scoped Evidence Verification *(always-on)* | `high` | Verifies legacy/PAK/binary truth for the task's evidence slice, decides `VALID`/`DISCREPANCY_UPDATED`/`INVALID_EVIDENCE`, and writes any proven dated addendum; errors here poison all downstream stages. |
| Stage 2 — Scope, Conflict, Code Facts & Split Plan | `high` | Validates scope/requirements against feature spec, upstream tasks, and live `crates/`; builds the `Read map`; makes the `READY`/`UPDATE`/`SPLIT`/`INVALID_OR_CONFLICT` verdict and slice design. |
| Stage 3 — Draft (per slice, sequential) | `medium`; `high` if the slice `Complexity` is High, or on any rerun | Bounded transcription into one slice at a time: the Stage 2 plan is binding and Stage 1/2 facts are pre-verified, and Stage 4 + Swarm audit remain as safety nets. |
| Stage 4 — Unified Verify (incl. `mcp-only` re-verify) | `high` | Fresh-context adversarial check across all slices (compile, borrows, test order, UI hit-testing, evidence & cross-slice contracts); a miss here costs a scarce Swarm repair round. |
| Template C — Repair (Stage 4 fix round + Step 4 audit repair) | `high` (all rounds) | Repair attempts are capped by the Step 4 guardrail, so every attempt must count; findings are demonstrated blockers, often after an ineffective edit that must not be repeated. |
| Stage 0 manifest, local xref/index sync, Step 2 swarm clarifier, Step 3 swarm audits (Templates D/E) | — (no MCP tab) | Local steps need no submission; swarm workers take no `thinking_level` — their reasoning is pinned by `gemini-pro-orchestrator-neon`. |

Rules:
- Never omit `thinking_level`, never silently fall back to a lower level, and never submit with `strict_model: false` to paper over a missing model or level.
- Stage 3's level is read from the slice's Stage 2 `Complexity` (Medium -> `medium`, High -> `high`); if it is missing or unrecognised, **STOP** and ask the user — never judge difficulty yourself.
- Resume after clarification inherits the asking stage's level, except Stage 3 escalates `medium` -> `high` (the clarification itself is evidence the first attempt under-reasoned).
- Progress/commit lines report the pair actually used (e.g., `Neon+high`, `Neon+medium`).

## Shared acceptance checks

Insert the following block once at `{{FINAL_CHECKS}}` in Stage 3, Stage 4, and Templates C–E. The active template determines scope. Keep this single definition for all roles.

```text
- Check each Rust expression against live or declared upstream types, visibility and imports. Trace moves, borrows, closure returns and lifetimes through the next loop iteration, especially for non-Copy receivers.
- Simulate each test from fixture size, order and indexes through actions, state resets and side effects to the observable assertion. Specify exact action placement and expected intermediate values when order matters.
- For UI work, trace the interaction from shipped widget section, type and coordinates through visibility, occlusion, hit-testing and dispatch to its observable result.
```

## Prompt Files (MCP & Swarm)

1. **Load the prompt for the active call.** Select the file for the current phase and reuse it when the same phase recurs. Only Startup and Swarm clarification need no prompt file. If a required prompt file is missing or lacks its `text` block, **STOP** and report that file.

   | Current work | Backend | File to read | Key inputs |
   | :--- | :--- | :--- | :--- |
   | Step 1 — Stage 0 manifest | Coordinator (local) | [build-manifest.ps1](scripts/build-manifest.ps1) | `powershell -NoProfile -ExecutionPolicy Bypass -File .agents/skills/auto-task-doc-reviewer-v2/scripts/build-manifest.ps1 -TaskFile <task path>` |
   | All staged MCP prompts | — | [Shared stage rules](prompts/mcp-doc-stage-common.md) | Insert at `{{STAGE_RULES}}`; fill `TASK_ID`, `STAGE_NAME`, `WORK_DIR` |
   | Step 1 — Stage 1 scoped evidence verification *(always-on)* | MCP (`Neon+high`) | [Stage 1](prompts/mcp-doc-stage-1-evidence.md) | Task path, work dir, `PAK_INI_PATHS`, `DATE`, `CLARIFICATIONS` |
   | Step 1 — Stage 2 scope, conflict, code facts & split plan | MCP (`Neon+high`) | [Stage 2](prompts/mcp-doc-stage-2-scope-plan.md) | Task path, work dir, `FEATURE_ID`, `FEATURE_NUM`, `FEATURE_SPEC`, `CLARIFICATIONS` |
   | Step 1 — Stage 3 draft (per slice, sequential) | MCP (`Neon+medium/high`) | [Stage 3](prompts/mcp-doc-stage-3-draft.md) | Slice ID/path, drafted sibling docs |
   | Step 1 — Local cross-refs & index sync | Coordinator (local) | *(no MCP tab)* | Apply `## Cross-reference edits` & `## Index arithmetic` from `03-plan.md`, run `git grep -n "<OLD_ID>" docs/` |
   | Step 1 — Stage 4 unified verify (1 tab for all slices) | MCP (`Neon+high`) | [Stage 4](prompts/mcp-doc-stage-4-verify.md) | All drafted slice paths (`SLICE_PATHS`), `UPSTREAM_DOCS`, `OUTPUT_FILE`, `ID_PREFIX` |
   | Step 1 — Stage 4 fix round (1 in `full`, max 2 in `mcp-only`) | MCP (`Neon+high`) | [Template C](prompts/mcp-task-doc-review-repair.md) | `05-verify.md` by path, `01-evidence.md` + `02-facts.md` read map as `RELEVANT_FILES` |
   | Step 2 — Resume after clarification | MCP (`Neon`) | Reuse the stage that asked | Fill `CLARIFICATIONS` with verified answers |
   | Step 3 — Initial diff audit (`i = 0`) | Swarm | [Template D](prompts/swarm-doc-audit-initial.md) | `WORK_DIR`, `VERIFY_FILE` (`05-verify.md`), `PRIMARY_TASK_DOCS` (full read), `CROSS_REF_AND_INDEX_FILES` (+ any `EVIDENCE_ADDENDA_FILES`, `git diff` only), `INSPECTED_SOURCES`, `PREEXISTING_DIRTY`. Writes `06-audit-handoff.md` on `CHANGES_REQUESTED`. |
   | Step 3 — Follow-up repair audit (`i > 0`) | Swarm | [Template E](prompts/swarm-doc-audit-followup.md) | `HANDOFF_FILE` (`06-audit-handoff.md`), `REPAIR_DIFF_FILE` (`repair-diff-r<i>.txt` by path), `SUBMITTED_IDS`, `AFFECTED_VERIFIED`, compact active `EXECUTOR_FIXES`, `NEXT_ID`. Updates `06-audit-handoff.md` on `CHANGES_REQUESTED`. |
   | Step 4 — Repair open audit findings | MCP (`Neon+high`) | [Template C](prompts/mcp-task-doc-review-repair.md) | `AUDIT_FINDINGS` by path (`06-audit-handoff.md` + active IDs), `AFFECTED_DOCS`, `RELEVANT_FILES` (`01-evidence.md` + `02-facts.md` + `06-audit-handoff.md` caches), `UPSTREAM_TASK_DOCS`, active-only `FIX_REFERENCES`. |

2. **Render only the selected file's `text` block.** Expand `{{STAGE_RULES}}` (staged prompts) and `{{FINAL_CHECKS}}` from Shared acceptance checks, then fill the remaining placeholders using the file's guide. Pass stage files, `06-audit-handoff.md`, and `repair-diff-r<i>.txt` by path; never paste their contents into a prompt.
3. **Token budget:** Keep full findings in `WORK_DIR/06-audit-handoff.md` (updated by Swarm) and compact IDs/status in coordinator memory. Never paste full diffs or verbatim finding blocks into Template C or E when the file path exists. Never carry closed Stage 4 (`V*`) or already-verified Swarm IDs into `FIX_REFERENCES`.
4. **Pre-submit check:**
   - Every MCP prompt starts with `@Gemini Local Workspace` (staged prompts get it from `{{STAGE_RULES}}`), names `D:\Games\Volam\RustClient`, forbids `D:\Games\Volam\Dev2021\Client2021` (and any folder under `D:\Games\Volam\Dev2021\`), ends with the template's structured output block unchanged, and has no leftover `{{` or `[OPTIONAL` markers.
   - Every Swarm audit prompt uses Template D or E with no leftover `{{` markers.
   - If a required value remains unknown, **STOP** and ask the user.
5. **Parsing `final_result`:**
   - **Stages 1–4:** Parse only the reply block. Confirm each OUTPUTS file exists and has its required headings (`Select-String -Pattern '^#|^STATUS|^VERDICT'`). Never read stage files in full in the coordinator. A missing or empty stage file counts as `FAILED` for that stage.
   - **Template C:** Reconcile `FIXES` by submitted ID (accept `-` or `*`). Missing, duplicate, `OPEN` or incomplete rows stay open for independent audit. `APPLIED` requires every numbered check mapped to a doc anchor, live source, observed result and ripple disposition. Flag unknown IDs. Treat complete claims as unverified. Update task paths and sources after a split.
6. **Responsibility split:** Stage 1 verifies the task's evidence slice (and may append a dated addendum to an owning `docs/evidence/<subject>.md` file when proven); Stage 2 validates scope/conflicts, verifies live code, and plans slices; Stage 3/Template C edit/split task docs; all MCP stages touch documentation files ONLY and run NO mutating git commands. The Coordinator handles local xref/index sync, clarification, templated Swarm diff audits, and git commits (Steps 2–5).
7. **Workspace & path restriction (enforced before and inside every prompt):**
   - Strictly inside `D:\Games\Volam\RustClient`, forbidding `D:\Games\Volam\Dev2021\Client2021` and anything under `D:\Games\Volam\Dev2021\`.
   - Only allowed external read-only references (strictly when required by cited evidence, PAK INI verification, or binary verification): `D:\Games\Volam\Client-2021-Offline-Original` and `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`.
   - Never pass paths under `D:\Games\Volam\Dev2021\` as places to inspect.

## Task Doc Review Loop

For each queued task, start one ledger at `i = 0` (initial audit). Count completed repair attempts separately from audit calls, polling and worker launches. Preserve the ledger across retries, splits and clarification. For each root cause and contract retain one stable ID, original finding, numbered outcomes, latest disposition, failed attempts per check and ineffective edits. Reopening a verified check preserves its history.

### Step 1: 4-Stage Evidence-First MCP Review (Stages 0–4)
- **Model Routing & Transport:** Every MCP stage runs on `<Neon>` with `wait: false`, `strict_model: true`, `close_tab_on_complete: true`, and the `thinking_level` routed in Model Routing (Stages 1, 2, 4: `high`; Stage 3 draft: per-slice `medium`/`high`), submitted and polled via a fresh `invoke_subagent` transport child (`TypeName: "self"`, `Model: "inherit"`, `Workspace: "inherit"`). Every stage is a fresh MCP tab, so all handoff goes through files in `WORK_DIR = .agents/tmp/doc-review-v2/<TASK_ID>/`.
- **Coordinator token rules:** Keep only each stage's reply block. Never read stage files in full (except reading the short `## Cross-reference edits` / `## Index arithmetic` sections of `03-plan.md` to apply local xref/index sync), and never paste source, findings or stage files into prompts; pass paths. Do not re-read the task's source files yourself.
- **Stage 0 — Manifest (local, 0 MCP tabs):** Run `build-manifest.ps1 -TaskFile <task path>`. Its stdout gives `TASK_ID`, `FEATURE_SPEC`, `EVIDENCE_FILES`, `UI_TASK`, `PAK_PATHS`, `UPSTREAM_TASK_DOCS` and the manifest path. Stop if the script fails. Record `git status --short --untracked-files=all` as the task's pre-pipeline baseline.
- **Stage 1 — Scoped Evidence Verification (always-on, 1 MCP tab, `Neon+high`):** Uses `prompts/mcp-doc-stage-1-evidence.md` with `PAK_INI_PATHS`, `DATE`, and `CLARIFICATIONS`. Verifies only the evidence slice used by this task and writes `01-evidence.md`. Confirm `01-evidence.md` exists and only `WORK_DIR` (plus any reported `ADDENDA_FILES` under `docs/evidence/`, never `RE-FINDINGS.md`/`GHIDRA-FINDINGS.md`) changed.
  - `VALID` -> continue to Stage 2.
  - `DISCREPANCY_UPDATED` -> record `EVIDENCE_ADDENDA_FILES` (if any) in the ledger, confirm via `git diff --stat` that only an appended addendum occurred, and **continue to Stage 2** (task is still required against the corrected truth in `01-evidence.md`).
  - `INVALID_EVIDENCE` -> **STOP** (evidence is completely invalid; do not run Stage 2/3/4). Report `NOTES` and `01-evidence.md` path to the user and halt the queue.
  - `NEEDS_CLARIFICATION` -> Step 2, then rerun Stage 1 with `CLARIFICATIONS`.
  - `FAILED` -> STOP.
- **Stage 2 — Scope, Conflict, Code Facts & Split Plan (1 MCP tab, `Neon+high`):** Uses `prompts/mcp-doc-stage-2-scope-plan.md` with `FEATURE_SPEC` and `CLARIFICATIONS`. Reads `01-evidence.md` as frozen legacy truth, validates task scope/requirements against `FEAT-XX` + live `crates/` + upstream planned tasks, fact-checks live Rust code, and writes BOTH `02-facts.md` and `03-plan.md`. Confirm only files in `WORK_DIR` changed.
  - `READY` -> if `EVIDENCE_ADDENDA_FILES` is empty, confirm no tracked edits and go to Step 5 (Ready path); if Stage 1 wrote a dated evidence addendum, treat as `UPDATED` so the addendum is audited (`full`) and committed in Step 5.
  - `INVALID_OR_CONFLICT` -> **STOP** (task is obsolete, conflicts with feature spec/upstream, or lacks an unscheduled prerequisite). Report `SCOPE_CHECK`, `NOTES`, and `03-plan.md` path to the user and halt the queue.
  - `NEEDS_CLARIFICATION` -> Step 2, then rerun Stage 2 with `CLARIFICATIONS`.
  - `FAILED` -> STOP.
  - `UPDATE` / `SPLIT` -> continue. Keep `SLICES` and `DRAFT_ORDER` in the ledger.
- **Stage 3 — Draft (1 MCP tab per slice, strictly sequential):** Uses `prompts/mcp-doc-stage-3-draft.md` one slice at a time in `DRAFT_ORDER` (one transport sub-agent per slice; never run Stage 3 slices in parallel). Pass already-drafted dependency docs as `SIBLING_DOCS`. After each slice's sub-agent returns, confirm only `SLICE_PATH` changed and kill the transport child before starting the next slice. `NEEDS_CLARIFICATION` -> Step 2, then rerun that slice (`medium` -> `high`). A plan defect reported by Stage 3 -> rerun Stage 2 once with the question answered, then STOP if it repeats.
- **Local Cross-refs & Index Sync (Coordinator, 0 MCP tabs):** Read ONLY the `## Cross-reference edits` and `## Index arithmetic` sections of `03-plan.md`. If non-empty (or on `SPLIT`), apply those mechanical edits locally in the Coordinator (update `FEAT-XX/INDEX.md`, `MASTER_TASK_INDEX.md`, downstream `Depends on` lines, `docs/evidence/README.md` / `Used by:` headers, and delete the superseded original 2-part task file on `SPLIT`; prefer `edit_file` or `[IO.File]::WriteAllText(..., [Text.UTF8Encoding]::new($false))` — never PowerShell 5.1 `Set-Content -Encoding UTF8` which adds a BOM), then verify with `git grep -n "<OLD_ID>" docs/` **before** launching Stage 4 in the next turn. Record `CROSS_REF_AND_INDEX_FILES` and `REMOVED_FILES`.
- **Stage 4 — Unified Fresh-Context Verify (1 MCP tab for ALL slices, `Neon+high`):** Uses `prompts/mcp-doc-stage-4-verify.md` once for the entire task (`SLICE_PATHS` = all drafted slices, `OUTPUT_FILE: <WORK_DIR>/05-verify.md`, `ID_PREFIX: V1-`). Writes `## Verified Anchors` (max 40 lines, even on `PASS`) and `## Findings`, catching evidence, compile, test, UI, and cross-slice contract mismatches. Confirm `<WORK_DIR>/05-verify.md` exists and contains `## Verified Anchors` (`Select-String -Pattern '^#|^STATUS'`) before handing off to Template C or Swarm.
  - `PASS` -> pipeline done. Pass `<WORK_DIR>/05-verify.md` as `VERIFY_FILE` to Step 3 (`i = 0`).
  - `FINDINGS` -> run **1 Template C fix round** (`AUDIT_FINDINGS` pointing to `05-verify.md` by path, `RELEVANT_FILES` pointing to `01-evidence.md` and `02-facts.md`, affected slice paths as `AFFECTED_DOCS`).
    - In **`full` mode:** after that 1 fix round, **proceed directly to Step 3 (`i = 0` Swarm)** without extra MCP re-verify loops.
    - In **`mcp-only` mode:** run 1 unified Stage 4 re-verify pass (`OUTPUT_FILE: <WORK_DIR>/05-verify-b.md`, `ID_PREFIX: V2-`) and allow at most 1 more fix round (max **2 fix rounds** total). Stop early if the same finding survives two fixes or a fix repeats an ineffective edit.
- **Pipeline result (handoff to later steps):**
  - `PRIMARY_TASK_DOCS` = Stage 3 `DOC` lines.
  - `CROSS_REF_AND_INDEX_FILES` = Coordinator local xref & index sync + any `EVIDENCE_ADDENDA_FILES` from Stage 1.
  - `REMOVED_FILES` = Coordinator local xref & index sync.
  - `CREATED_TASKS` = Stage 2 `SLICES`.
  - `INSPECTED_SOURCES` = `<WORK_DIR>/01-evidence.md` and `Read map in <WORK_DIR>/02-facts.md`.
  - `COMPLEXITY_RECOMMENDATION` = Stage 3 values.
  - Verdict: `UPDATED` or `SPLIT`.
- **Branching:**
  - `full` mode: go to Step 3 (`i = 0`) with `VERIFY_FILE = <WORK_DIR>/05-verify.md`.
  - `mcp-only` mode: if blockers remain after the fix rounds, report IDs, anchors and attempts, leave the changes uncommitted, and STOP the queue. Otherwise go to Step 5.

### Step 2: Spec Clarification (`swarm` `gemini-pro-orchestrator-neon`) — *Conditional*
- **Trigger:** An MCP stage returns `STATUS: NEEDS_CLARIFICATION`. In `mcp-only` mode, do not spawn a clarifier: show the questions to the user, wait for answers, and resume the asking stage with them in `CLARIFICATIONS`.
- **Action:** Spawn `swarm(action="add", name="doc-clarify-<n>", model=gemini-pro-orchestrator-neon, workspace="inherit", brief=...)`.
- **Brief Payload:** The MCP reviewer's `QUESTIONS` + exact paths to the task doc, feature spec (`docs/features/FEAT-XX-*.md`), cited evidence sections, upstream `Depends on` task docs, and relevant Rust files.
- **Instruction to Clarifier:** Read-only (do **not** edit files). Answer every question concisely and strictly from project specifications, evidence files, and live `crates/` code; reply to `@coordinator`. If any question cannot be answered without guessing legacy behavior or user intent, state so explicitly.
- **Cleanup & Resume:** Call `swarm(action="kill", name="doc-clarify-<n>")`. Stop and ask the user for unanswerable questions or a repeated question without new evidence. Resume the stage that asked with verified `CLARIFICATIONS`, and carry those answers into every later stage. For repairs, resume only as specified in Step 4.

### Step 3: Entry-Level Readiness & Diff Audit (`swarm` `gemini-pro-orchestrator-neon`) — *Conditional*
- **Trigger (`full` mode only; skipped in `mcp-only`):** Step 1 returns `STATUS: UPDATED` or `STATUS: SPLIT` (`i = 0`), or Step 4 finishes a repair round (`i = 1, 2, 3`).
- **Action:** Spawn `swarm(action="add", name="doc-audit-<n>-<i>", model=gemini-pro-orchestrator-neon, workspace="inherit", brief=...)` using:
  - **Initial audit (`i = 0`):** Render **Template D** (`prompts/swarm-doc-audit-initial.md`) with `WORK_DIR`, `VERIFY_FILE` (`<WORK_DIR>/05-verify.md`), `PRIMARY_TASK_DOCS`, `CROSS_REF_AND_INDEX_FILES` (including any `EVIDENCE_ADDENDA_FILES`), `REMOVED_FILES`, `INSPECTED_SOURCES`, and `PREEXISTING_DIRTY`.
  - **Follow-up audit (`i > 0`):** Render **Template E** (`prompts/swarm-doc-audit-followup.md`) with `HANDOFF_FILE` (`<WORK_DIR>/06-audit-handoff.md`), `REPAIR_DIFF_FILE` (`<WORK_DIR>/repair-diff-r<i>.txt`, or `NO_CHANGES`), `SUBMITTED_IDS`, `AFFECTED_VERIFIED`, compact active `EXECUTOR_FIXES`, and `NEXT_ID`. Pass `HANDOFF_FILE` and `REPAIR_DIFF_FILE` by path — never paste full diffs or finding blocks inline.
- **Reconcile before releasing the auditor:**
  - Verify `LOW_FIXES` are local, unambiguous and in scope. Require exactly one disposition across `FINDINGS` and `VERIFIED` for each submitted and at-risk ID. Low fixes and optional polish never start another round.
  - When `STATUS: CHANGES_REQUESTED`, verify `WORK_DIR/06-audit-handoff.md` exists (<= 160 lines) and contains `## Verified Sections`, `## Verified Source & PAK Facts Cache`, `## Open Findings`, and `## Closed Findings` via `Select-String -Pattern '^#'` + line count only (never `read_file` it in full in the Coordinator); if missing or incomplete, ask the same auditor to write/update it before releasing.
  - Require one observable outcome per numbered check. Merge equivalent sites under the same ID. For `OPEN`, keep the original ID and record failed numbers and verified guidance. Count a failed check once per completed repair targeting it, excluding the initial audit.
  - Validate new IDs against the snapshot: `REGRESSION` needs a causal hunk; `MISSED_BLOCKER` on `i > 0` is allowed only for a Critical/High defect directly inside a Step/code block touched by the repair diff. Ask the same auditor to resolve missing proof, unverified `Change:` helpers, duplicate IDs, or conflicting verdicts before releasing.
  - Release the auditor. Advance to Step 5 only on `APPROVED` with no open blockers. Otherwise apply Step 4's guardrail before submitting anything.

### Step 4: Targeted Doc Repair (MCP Executor) — *Conditional, `full` mode only*
- **Trigger:** Report the open blocking IDs. Apply the guardrail before submitting all remaining active blockers together in Critical, High, Medium order.
- **Guardrail:** Allow two routine repairs. Stop if the same check fails two targeted repairs or the proposed correction repeats an ineffective edit. After audit `i = 2`, permit a third repair only if every remaining blocker was newly demonstrated at that audit and has a materially different, source-backed correction. After `i = 3` always stop if any blocker remains. On escalation, report IDs, locations, failed outcomes, attempted edits, contradictory evidence and the decision needed. Never commit or reset counters to continue.
- **Baseline:** After Low fixes and in a **prior turn before** launching the repair sub-agent, run `powershell -NoProfile -ExecutionPolicy Bypass -File .agents/skills/auto-task-doc-reviewer-v2/scripts/repair-snapshot.ps1 -Mode save -WorkDir <WORK_DIR> -Round <round> [-Exclude <PREEXISTING_DIRTY>]` to snapshot every dirty/untracked doc in scope under `WORK_DIR/baseline-r<round>/`.
- **Action:** Spawn a fresh transport sub-agent (`invoke_subagent`, `TypeName: "self"`, `Model: "inherit"`, `Workspace: "inherit"`) to submit Template C (`prompts/mcp-task-doc-review-repair.md`) on `<Neon>` at `thinking_level=high` (all repair rounds) with the standard MCP flags. Pass `AUDIT_FINDINGS` by file reference (`Read ## Open Findings and ## Closed Findings in <WORK_DIR>/06-audit-handoff.md (active IDs: <list>)`), `RELEVANT_FILES` pointing to `01-evidence.md`, `02-facts.md`, and `06-audit-handoff.md` caches, `AFFECTED_DOCS`, `UPSTREAM_TASK_DOCS`, and `FIX_REFERENCES` containing **active open IDs only**.
- **Reconcile:** Follow the polling rules and reconcile `FIXES` per Prompt Files rule 5. Verify changed paths independently against the baseline, including changes to previously dirty files. Stop on `FAILED` or unexpected file scope. On `NEEDS_CLARIFICATION`, use Step 2 for valid blocking questions tied to submitted `OPEN` IDs. Resume C once for those IDs with verified answers in `FIX_REFERENCES`, keeping the same baseline, other results and repair number. Escalate unresolved decisions. With no valid question, audit the attempt with those IDs still open.
- **Build `REPAIR_DIFF_FILE`:** Run `powershell -NoProfile -ExecutionPolicy Bypass -File .agents/skills/auto-task-doc-reviewer-v2/scripts/repair-snapshot.ps1 -Mode diff -WorkDir <WORK_DIR> -Round <round> [-Exclude <PREEXISTING_DIRTY>]` to write the relative-path unified diff to `WORK_DIR/repair-diff-r<round>.txt` (or report `NO_CHANGES`) without printing the diff body to stdout. Pass the file path to Template E — never paste or echo the diff body. Stop on missing baseline or comparison failure.
- **Follow-up:** For a completed attempt (including partial, no-edit or invalid status after scope checks), increment `i` once and run Step 3 on `WORK_DIR/repair-diff-r<round>.txt`. Include only `SUBMITTED_IDS` and any closed IDs (`AFFECTED_VERIFIED`) whose anchors or dependencies were touched by the diff.

### Step 5: Commit Changes & Advance (Coordinator)
- **Trigger:** Stage 2 returned `STATUS: READY` (with no Stage 1 addenda); or Step 3 confirmed `STATUS: APPROVED` with an empty open list; or (`mcp-only`) Stage 4 unified verify returned `PASS`. In `mcp-only`, append ` (MCP-only, not swarm-audited)` to the commit message and the progress line, and use `[MCP Reviewer v2: <Neon>]` only.
- **Workspace cleanup:** After the commit or Ready path, delete `.agents/tmp/doc-review-v2/<TASK_ID>/` unless the user asked to keep stage files. Keep it when the queue stops on blockers, `INVALID_EVIDENCE`, or `INVALID_OR_CONFLICT`, so the user can inspect it.
- **Context:** After a successful Ready or commit path, carry only task IDs, verdict, complexity, commit if any, dependency changes and pending queue state into the next task. Keep branch and pre-existing change safeguards. Drop completed ledgers, snapshots and raw replies from active handoffs.
- **Ready path (`STATUS: READY`, no addenda):**
  1. Confirm `git status --short` shows no new edits for this task.
  2. Output a concise 1-line progress update (e.g., `✓ Ready TASK-XX-YY (no changes) [MCP Reviewer v2: <Neon>]`) and advance to the next task.
- **Updated / Split path (`STATUS: APPROVED`):** If a split materially changes the plan, present it for confirmation before committing.
  1. Verify the current branch is **not** `main` (`git branch --show-current`).
  2. Inspect `git status --short` and stage **only** the task doc, index, cross-referenced doc, evidence-header/README, and Stage 1 `EVIDENCE_ADDENDA_FILES` modified, created, or removed for this review (`git add -- <paths>` — never stage `PREEXISTING_DIRTY` files; confirm zero `.rs` or `Cargo.toml` files are staged).
  3. Commit using Conventional Commits in English:
     - `UPDATED`: `git commit -m "docs(FEAT-XX): clarify and harden TASK-XX-YY for entry-level execution"`
     - `SPLIT`: `git commit -m "docs(FEAT-XX): split TASK-XX-YY into atomic sub-tasks for entry-level execution"`
  4. Never run `git push` or `git merge` into `main` without explicit user consent.
  5. Output a concise 1–2 line progress update naming the commit short SHA, verdict (`UPDATED` / `SPLIT`), resulting task ID(s) + Complexity, any evidence addenda, and exact models used (e.g., `✓ Split TASK-14-14 -> TASK-14-14-01..02 (<short-sha>) [MCP Reviewer v2: <Neon> | Swarm Auditor: <gemini-pro-orchestrator-neon>]`).
  6. If this task was split, re-read any downstream queued task's updated `Depends on` line before proceeding. Continue immediately to the next queued task until all requested tasks are finished, then present a concise final summary table (Original Task | Evidence Verdict | Scope/Plan Verdict | Resulting Task(s) & Complexity | Commit) to the user.
