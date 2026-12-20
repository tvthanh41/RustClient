# Stage 1b — Shipped PAK/INI Facts (UI tasks only, writes `01b-pak.md`)

Run only when the manifest reports `UI_TASK: yes`. Can run in parallel with Stage 1. It records the real widget data so the drafting stages never read PAK files themselves.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{STAGE_RULES}}` | Shared stage rules with `STAGE_NAME = Stage 1b — PAK/INI Facts` | `mcp-doc-stage-common.md` |
| `{{TASK_ID}}` / `{{TASK_FILE}}` / `{{WORK_DIR}}` | Same as Stage 1 | Manifest |
| `{{PAK_INI_PATHS}}` | Shipped INI names/hashes from the task or evidence | Manifest `## UI / PAK` + task doc |

## Prompt

```text
{{STAGE_RULES}}

INPUTS:
1. `{{TASK_FILE}}` — read in full; note every widget section, `_WndType`, coordinate and z-order claim.
2. `{{WORK_DIR}}/00-manifest.md` — evidence ranges (the evidence file says how these INIs were extracted).
3. Shipped INIs, read-only, under D:\Games\Volam\Client-2021-Offline-Original: {{PAK_INI_PATHS}}
   Use the extraction method recorded in the cited evidence or existing repo tooling. If an INI cannot be obtained, mark it UNVERIFIABLE. Never reconstruct it from memory.

OUTPUTS: `{{WORK_DIR}}/01b-pak.md` (create or overwrite; at most 200 lines). Record only sections the task touches, their parents, and EVERY sibling widget whose rect overlaps a touched widget or grid/matrix cell (e.g. buttons overlapping `ItemBox` cells).

01b-pak.md FORMAT:
# PAK/INI facts — {{TASK_ID}}
## <INI name> (<hash>)
| Section | Kind (widget/config/backdrop) | _WndType (untyped = WndWindow) | Parent | Left,Top,Width,Height | Text keys ($Text/$Label/...) | Notes (z-order, exact overlapping siblings/cells) |
## Claim verdicts
| Doc anchor | Claim | Verdict (OK/STALE/MISSING/UNVERIFIABLE) | Shipped truth |
Rules to apply in the notes: untyped sections render as `WndWindow`, which emits no `DrawItem::Text`. `WndLabeledBtn` reads `$Label`, not `$Text`. Config and backdrop sections are not widgets. Child pads use offsets relative to their frame. For every `ItemBox` / grid widget touched by the task, explicitly list all sibling widgets that intersect any grid cell (including cell `(col, row)` coordinates) so tests pick unoccluded cells.

Reply with ONLY this block:
STATUS: DONE | FAILED
PAK_FILE: {{WORK_DIR}}/01b-pak.md (<N> lines)
COUNTS: ok=<n> stale=<n> missing=<n> unverifiable=<n>
NOTES: <one line or None>
```
