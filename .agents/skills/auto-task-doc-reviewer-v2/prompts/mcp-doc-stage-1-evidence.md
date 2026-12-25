# Stage 1 — Scoped Evidence Verification (always-on; writes `01-evidence.md`, optional dated addendum in `docs/evidence/`)

Always runs first for every task. Verifies **only the slice of evidence used by this task** (never audits unrelated sections of an evidence file) so downstream stages start from proven legacy/PAK truth.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{STAGE_RULES}}` | Shared stage rules with `STAGE_NAME = Stage 1 — Scoped Evidence Verification` | `prompts/mcp-doc-stage-common.md` |
| `{{TASK_ID}}` / `{{TASK_FILE}}` | e.g. `TASK-15-36` / `docs/tasks/FEAT-15/Task-15-36.md` | Manifest `## Task` |
| `{{WORK_DIR}}` | `.agents/tmp/doc-review-v2/<TASK_ID>` | Stage 0 |
| `{{PAK_INI_PATHS}}` | Shipped UI INI names/hashes or PAK data-table paths (`\settings\...\*.txt`/`.ini`/`.pak`) when `UI_TASK: yes` or `PAK_PATHS != None`, else `None` | Manifest `## UI / PAK` |
| `{{DATE}}` | Current ISO date (`YYYY-MM-DD`) for any dated evidence addendum | Coordinator |
| `{{CLARIFICATIONS}}` | Verified answers from a prior `NEEDS_CLARIFICATION`, or `None` | Clarifier / user |

## Prompt

```text
{{STAGE_RULES}}

INPUTS:
1. `{{TASK_FILE}}` — read in full first to identify the EXACT evidence claims, legacy behaviors, constants/opcodes, or PAK/INI entries this task relies on.
2. `{{WORK_DIR}}/00-manifest.md` — read `## Evidence (cited sections only)` and `## UI / PAK`.
3. Cited evidence files — read ONLY the section line ranges listed in the manifest (never audit unrelated sections of the evidence file).
4. Shipped PAK/INIs and unpacked binary (read-only external references, ONLY when needed to verify cited claims or PAK paths):
   - `D:\Games\Volam\Client-2021-Offline-Original` (PAK/INI targets: {{PAK_INI_PATHS}})
   - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (only if the task's evidence slice relies on binary constants, opcodes, or offsets that lack reproducible proof)
CLARIFICATIONS: {{CLARIFICATIONS}}

OUTPUTS:
1. `{{WORK_DIR}}/01-evidence.md` (max 200 lines) — ALWAYS write this file.
2. Optional dated addendum appended to an owning `docs/evidence/<subject>.md` file ONLY when you find a proven discrepancy (per `AGENTS.md`: never rewrite original text; never edit frozen `RE-FINDINGS.md` or `GHIDRA-FINDINGS.md`). Do NOT edit any task doc, index, or code file in Stage 1.

WORKFLOW (STRICTLY SCOPED TO THIS TASK'S EVIDENCE SLICE):
1. List every legacy/evidence claim that `{{TASK_FILE}}` actually depends on (constants, opcodes, formulas, UI widget layouts, PAK tables, legacy state rules). Ignore parts of the evidence doc that `{{TASK_FILE}}` does not use.
2. Verify each claim in that slice:
   - If the cited evidence already has reproducible proof (SHA-256, VA/offset, exact PAK dump/command) AND no PAK/INI check contradicts it, mark `VERIFIED_CITED`.
   - If `{{PAK_INI_PATHS}}` != `None`, extract shipped PAK entries using the repo tooling/method cited in evidence.
     - For **UI widget INIs**: record touched widgets, parents, and EVERY sibling widget whose rect overlaps a touched widget or `ItemBox`/grid cell (with exact overlapped `(col, row)` coordinates); note untyped = `WndWindow` (no `DrawItem::Text`), `WndLabeledBtn` reads `$Label`, config/backdrop != widget, child pads are frame-relative.
     - For **non-UI PAK data tables** (`\settings\*.txt`/`.ini`/`.tab`): record archive source (`settings_c.pak` vs `update_c.pak`, AES encryption or stub shadowing), encoding/header row, key columns/matrix dimensions, and edge rows (e.g., `unuse` rows, fractional values, TCVN3/GBK headers).
   - If the task cites `Evidence: None` (pure Rust/architecture task), verify whether any legacy constant/UI/PAK behavior is implicitly assumed. If none is assumed, record `Pure Rust/architecture task — no legacy evidence required` and return `VALID`.
3. Classify the Stage 1 verdict:
   - `VALID`: Every evidence claim used by this task is accurate and sufficient (or no legacy evidence is required). Continue to Stage 2.
   - `DISCREPANCY_UPDATED`: One or more cited evidence claims had a **proven** discrepancy (wrong constant, widget rect, overlap, table column, or missing detail), **but the task is still valid and required** once corrected. Append a concise dated addendum (`## Addendum ({{DATE}})`) to the owning `docs/evidence/<subject>.md` with reproducible proof (never rewrite original text; if the stale claim lives in frozen `RE-FINDINGS.md`/`GHIDRA-FINDINGS.md`, append to the superseding `docs/evidence/<subject>.md` if one exists, otherwise record the proven correction in `01-evidence.md` and note `FROZEN_SOURCE` in `ADDENDA_FILES`). Record the corrected truth in `01-evidence.md` so Stage 2 uses it. **Continue to Stage 2.**
   - `INVALID_EVIDENCE`: The task's evidence premise is **completely invalid** (e.g., the legacy feature/widget/table/behavior does not exist after >=2 independent checks per `AGENTS.md`, or the evidence is fundamentally broken/unverified and requires a dedicated research task under `docs/06_RESEARCH_TASK_FRAMEWORK.md` before any implementation task can be drafted). **STOP** — do not continue.
   - `NEEDS_CLARIFICATION`: Blocking ambiguity in the evidence slice that cannot be settled from PAK/binary/evidence.

01-evidence.md FORMAT:
# Evidence Verification — {{TASK_ID}}
VERDICT: VALID | DISCREPANCY_UPDATED | INVALID_EVIDENCE | NEEDS_CLARIFICATION
## Verified Evidence Slice (used by this task only)
| # | Evidence ref | Claim used by task | Verdict (VERIFIED_CITED/VERIFIED_LIVE/DISCREPANCY_FIXED/INVALID/UNVERIFIABLE) | Proof / Corrected truth |
## PAK/INI Facts (omit or "None" if neither UI nor PAK data tables apply)
- UI widget INIs: `| INI (hash) | Section | Kind | _WndType | Parent | Rect (L,T,W,H) | Text keys | Notes (z-order, exact overlapping siblings/cells) |`
- PAK data tables: `| Table path | Archive / AES | Encoding & header | Key columns / dims | Edge rows / notes |`
## Discrepancies & Addenda Applied
- <docs/evidence/<file>.md#Addendum-{{DATE}}>: <what was corrected and why task remains required> (or None)
## Unknowns / Stop Reason
- <U-n or invalid-evidence proof> (or None)

Reply with ONLY this block:
STATUS: VALID | DISCREPANCY_UPDATED | INVALID_EVIDENCE | NEEDS_CLARIFICATION | FAILED
EVIDENCE_FILE: {{WORK_DIR}}/01-evidence.md (<N> lines)
ADDENDA_FILES:
- <docs/evidence/<file>.md, or None>
COUNTS: verified=<n> discrepancy_fixed=<n> invalid=<n> unverifiable=<n>
QUESTIONS:
- <question only if NEEDS_CLARIFICATION, or None>
NOTES: <one line summary or INVALID_EVIDENCE reason, or None>
```
