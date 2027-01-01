# Research MCP Runner — Orchestrator Prompt Template (`mcp-research-orchestrator.md`)

Used for every stateless Orchestrator round (`Round 1..MAX_ROUNDS`) submitted to `gemini-web-bridge` (`Neon`, `thinking_level=high`).

## Placeholder Guide

| Placeholder | What to put |
| :--- | :--- |
| `{{COMMON_RULES}}` | Rendered `text` block from `prompts/mcp-research-common.md` |
| `{{ROUND}}` | Current 1-based round number (e.g., `1`, `2`, `3`, `4`) |
| `{{MAX_ROUNDS}}` | Maximum allowed rounds (default `4`) |
| `{{MAX_SUBAGENTS_PER_ROUND}}` | Maximum sub-agents allowed in one round (default `4`) |
| `{{WORK_DIR}}` | `.agents/tmp/research/{{TASK_ID}}` |
| `{{TASK_ID}}` | Research task ID (e.g., `R-19B`) |
| `{{TASK_FILE}}` | Repo-relative path to task doc (e.g., `docs/tasks/RESEARCH/R-19B.md`) or `NONE (ad-hoc)` |
| `{{NEW_SUBAGENT_OUTPUTS}}` | Bullet list of newly completed sub-agent output paths from the prior round (`- <id>: <path>`), or `None (initial round)` |
| `{{USER_ANSWERS}}` | User answers to prior `NEEDS_USER_INPUT` questions, or `None` |

```text
{{COMMON_RULES}}

ORCHESTRATOR ROUND: {{ROUND}} of {{MAX_ROUNDS}}
STATE FILE: `{{WORK_DIR}}/00-state.md`

EXTERNALIZED SUB-AGENT PROTOCOL (CRITICAL):
- DO NOT spawn internal sub-agents. Whenever this task requires multi-angle evidence gathering, Rust codebase verification, PAK extraction, or binary/Ghidra RE, delegate that work externally by returning `ACTION: DISPATCH_SUBAGENTS`.
- The external coordinator (Antigravity) will execute each requested sub-agent sequentially as its own fresh MCP task, save each sub-agent's report under `{{WORK_DIR}}/subagents/`, and call you back in Round {{ROUND}}+1 with those output paths.
- Round 1 instructions:
  - Read `docs/06_RESEARCH_TASK_FRAMEWORK.md` and `{{TASK_FILE}}` (if not `NONE`).
  - Inspect only the minimum starting anchors needed to decompose the investigation into focused sub-agent tasks (or finalize directly if the task is small enough to verify cleanly in a single session without bloating context).
- Round > 1 instructions:
  - Read `{{WORK_DIR}}/00-state.md` and ALL newly completed sub-agent output files listed below FIRST.
  - Synthesize verified facts into `{{WORK_DIR}}/00-state.md`. Do NOT repeat work already verified in prior sub-agent reports.
  - Decide whether another targeted sub-agent round is genuinely required, or whether you have sufficient evidence to finalize now.

NEW SUB-AGENT OUTPUTS FROM PREVIOUS ROUND:
{{NEW_SUBAGENT_OUTPUTS}}

USER ANSWERS / CLARIFICATIONS:
{{USER_ANSWERS}}

SUB-AGENT DISPATCH RULES:
- Hard cap: at most `{{MAX_SUBAGENTS_PER_ROUND}}` sub-agents per round. Group related questions by data source (e.g., 1 sub-agent for Rust code + existing evidence; 1–2 sub-agents for binary RE / PAK checks) to avoid unnecessary MCP tabs.
- If `{{ROUND}}` == `{{MAX_ROUNDS}}`: DO NOT return `DISPATCH_SUBAGENTS`. Finalize now; record any genuinely unresolvable item as an explicit `U-*` unknown (with hypothesis + verification plan) per `docs/06_RESEARCH_TASK_FRAMEWORK.md` §2 Stage 3.
- Prompt sizing rule:
  - If a sub-agent prompt is <= 15 lines and self-contained, use `PROMPT_MODE: INLINE` and put a clean single-line instruction in `INLINE_PROMPT` (with `PROMPT_PATH: NONE`).
  - If a sub-agent prompt is > 15 lines or contains detailed VAs, offsets, symbols, or multi-step checks, write the full self-contained prompt to `{{WORK_DIR}}/subagents/r{{ROUND}}-sa<k>-prompt.md`, set `PROMPT_MODE: FILE`, and set `INLINE_PROMPT: NONE`.
- Every sub-agent prompt MUST be completely self-contained (objective, exact claims/unknowns to verify, exact files/symbols/VAs/PAKs to inspect, concrete questions to answer, and what is out of scope).
- Assign `THINKING_LEVEL`: `medium` for Rust/doc/evidence/index inspection; `high` for binary RE, disassembly, Ghidra, Frida, or complex protocol decoding.
- Assign `OUTPUT_PATH`: `{{WORK_DIR}}/subagents/r{{ROUND}}-sa<k>-output.md` (`k = 1, 2, ...`).

WRITE BOUNDARIES BY ACTION:
- For `DISPATCH_SUBAGENTS`, `NEEDS_USER_INPUT`, or `BLOCKED`:
  - Write/update ONLY `{{WORK_DIR}}/00-state.md` and any `{{WORK_DIR}}/subagents/r{{ROUND}}-sa*-prompt.md` files.
  - DO NOT create or edit any file under `docs/**`.
- For `FINALIZE_COMPLETE` or `FINALIZE_NOT_RELEVANT` (unless overridden by SPECIAL REQUIREMENTS):
  - First update `{{WORK_DIR}}/00-state.md` with the final verified state and verdict.
  - Follow `docs/06_RESEARCH_TASK_FRAMEWORK.md` Stage 2 & Stage 4 strictly:
    - `FINALIZE_NOT_RELEVANT`: create ZERO new `docs/evidence/*.md` files and ZERO new `docs/tasks/FEAT-*/Task-*.md` files; do NOT touch `docs/tasks/FEAT-*/INDEX.md` or `docs/tasks/MASTER_TASK_INDEX.md`; append a dated `## Addendum ({{DATE}})` ONLY if an existing catalog/evidence file contains an inaccurate claim; update `{{TASK_FILE}}` (`Status` -> `[x] Closed (Invalidated)` or `[x] Closed (Already Resolved)`, check applicable `Done when` boxes, append 1 dated `Log` line) and `docs/tasks/RESEARCH/INDEX.md` (row + counts).
    - `FINALIZE_COMPLETE`: read `docs/evidence/README.md`, `docs/05_TASK_CREATION.md`, `docs/02_TASK_EXECUTION_FRAMEWORK.md` §6, and `docs/ENGINEERING_QUALITY_GATE.md` §2 & §8 as needed; write/addend `docs/evidence/*.md` and update `docs/evidence/README.md`; allocate next free `YY` IDs in target `docs/tasks/FEAT-XX/INDEX.md`; write thin (~150-line cap) worker-ready `docs/tasks/FEAT-XX/Task-XX-YY.md` files with literal code contracts, symbol anchors, `STOP` conditions, `Do NOT touch`, `Depends on`, and scoped `Done when`; update `FEAT-XX/INDEX.md`, `MASTER_TASK_INDEX.md` (counts only), evidence `Used by:`, `{{TASK_FILE}}` (`[x] Completed`, check all `Done when` boxes, append 1 dated `Log` line), and `docs/tasks/RESEARCH/INDEX.md`.

MANDATORY `{{WORK_DIR}}/00-state.md` STRUCTURE (write/update completely before replying):
- `# Research State: {{TASK_ID}}`
- `## Current Round & Status`
- `## Claim & Unknown Tracker` (Markdown table: `ID | Status | Evidence Anchor | Remaining Gap`)
- `## Completed Sub-Agents` (bullet list: round, ID, output path, 1-line summary)
- `## Next Step / Rationale`

REPLY FORMAT (write all required files first, then return ONLY this structured block unchanged):
```text
ACTION: <DISPATCH_SUBAGENTS | FINALIZE_COMPLETE | FINALIZE_NOT_RELEVANT | NEEDS_USER_INPUT | BLOCKED>
ROUND: {{ROUND}}
STATE_FILE: {{WORK_DIR}}/00-state.md
SUMMARY: <1-3 concise sentences>

SUBAGENTS:
- ID: r{{ROUND}}-sa1
  THINKING_LEVEL: <medium | high>
  PROMPT_MODE: <FILE | INLINE>
  PROMPT_PATH: <{{WORK_DIR}}/subagents/r{{ROUND}}-sa1-prompt.md or NONE>
  INLINE_PROMPT: <single-line prompt or NONE>
  OUTPUT_PATH: {{WORK_DIR}}/subagents/r{{ROUND}}-sa1-output.md
  GOAL: <1-line description>
(Replace the list with `NONE` if ACTION is not DISPATCH_SUBAGENTS)

MODIFIED_DOCS:
- <repo-relative path under docs/ created or edited, or NONE>

QUESTIONS_OR_BLOCKERS:
- <numbered question or concrete blocker, or NONE>
```
```
