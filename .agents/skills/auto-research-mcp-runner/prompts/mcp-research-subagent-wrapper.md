# Research MCP Runner — Sub-Agent Wrapper Template (`mcp-research-subagent-wrapper.md`)

Wraps every individual sub-agent task dispatched by Antigravity to `gemini-web-bridge` (`Neon`, `thinking_level` = `medium` or `high` as requested by the Orchestrator). Guarantees that every stateless sub-agent receives full task identity, `OUT_OF_SCOPE`, `SPECIAL_REQUIREMENTS`, strict write boundaries, and a uniform output format.

## Placeholder Guide

| Placeholder | What to put |
| :--- | :--- |
| `{{COMMON_RULES}}` | Rendered `text` block from `prompts/mcp-research-common.md` |
| `{{SUBAGENT_ID}}` | Sub-agent ID from Orchestrator (e.g., `r1-sa1`) |
| `{{ROUND}}` | Current 1-based round number |
| `{{TASK_ID}}` | Research task ID (e.g., `R-19B`) |
| `{{WORK_DIR}}` | `.agents/tmp/research/{{TASK_ID}}` |
| `{{OUTPUT_PATH}}` | Exact output report path (e.g., `.agents/tmp/research/R-19B/subagents/r1-sa1-output.md`) |
| `{{ASSIGNED_TASK_DIRECTIVE}}` | If `PROMPT_MODE == FILE`: `Read \`<PROMPT_PATH>\` in full and execute every instruction and question in it.` If `PROMPT_MODE == INLINE`: the verbatim `INLINE_PROMPT` text. |

```text
{{COMMON_RULES}}

SUB-AGENT ASSIGNMENT: `{{SUBAGENT_ID}}` (Round {{ROUND}})
STATE CONTEXT (read for high-level context ONLY — do NOT redo already-completed items): `{{WORK_DIR}}/00-state.md`
OUTPUT FILE (the ONLY file you are allowed to write): `{{OUTPUT_PATH}}`

STRICT WRITE BOUNDARY:
- Write your complete findings ONLY to `{{OUTPUT_PATH}}`.
- DO NOT create, edit, or delete any file under `docs/**`, `crates/**`, `{{WORK_DIR}}/00-state.md`, or any other sub-agent file.
- DO NOT spawn internal sub-agents.

ASSIGNED TASK:
{{ASSIGNED_TASK_DIRECTIVE}}

REQUIRED STRUCTURE FOR `{{OUTPUT_PATH}}` (keep concise & high-signal, target <= 200 lines; summarize tables/disassembly instead of dumping raw logs):
1. `# Sub-Agent Report: {{SUBAGENT_ID}} ({{TASK_ID}})`
2. `## Status`: `COMPLETED` | `PARTIAL` | `BLOCKED`
3. `## Findings` — grouped by claim/unknown ID, with exact reproducible anchors (`file:line` / symbol, VA + SHA-256, PAK path/hash, confidence: `observed` / `derived` / `inferred`)
4. `## Commands & Reproduction` — exact commands/scripts run; confirm >=2 independent methods/encodings for any negative ("absent / 0 hits") finding
5. `## Remaining Unknowns / Blockers` — explicit `U-*` items (hypothesis + verification plan) or concrete missing artifacts, or `None`

REPLY FORMAT (write `{{OUTPUT_PATH}}` completely first, then return ONLY this structured block unchanged):
```text
STATUS: <COMPLETED | PARTIAL | BLOCKED>
SUBAGENT_ID: {{SUBAGENT_ID}}
OUTPUT_PATH: {{OUTPUT_PATH}}
SUMMARY: <1-3 concise sentences summarizing verified findings>
BLOCKERS: <None or concise blocker description>
```
```
