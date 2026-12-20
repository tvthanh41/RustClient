# Stage 4 — Cross-References & Indexes (mechanical edits)

Run after all slices are drafted, and only when the plan lists cross-reference edits or index arithmetic (SPLIT, or a changed title, complexity or `Depends on`). Skip for an UPDATE with no index impact.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{STAGE_RULES}}` | Shared stage rules with `STAGE_NAME = Stage 4 — Cross-References & Indexes` | `mcp-doc-stage-common.md` |
| `{{TASK_ID}}` / `{{TASK_FILE}}` / `{{WORK_DIR}}` / `{{FEATURE_ID}}` | Same as Stage 1 | Manifest |
| `{{DRAFTED_SLICES}}` | One line per slice: `ID — path — title — Complexity — Depends on` from Stage 3 replies | Stage 3 |
| `{{REMOVE_ORIGINAL}}` | `yes` for a 2-part split (delete `{{TASK_FILE}}`), otherwise `no` | Stage 2 plan |

## Prompt

```text
{{STAGE_RULES}}

INPUTS:
1. `{{WORK_DIR}}/02-plan.md` — only the `## Cross-reference edits` and `## Index arithmetic` sections.
2. Drafted slices (do NOT open them; titles and metadata are here):
{{DRAFTED_SLICES}}
3. Only the files named in those plan sections. Use `search_code` to find the exact rows before editing.

OUTPUTS: the files in the plan's cross-reference list, `docs/tasks/{{FEATURE_ID}}/INDEX.md`, the `{{FEATURE_ID}}` and `TOTAL` rows of `docs/tasks/MASTER_TASK_INDEX.md`, and deletion of `{{TASK_FILE}}` when REMOVE_ORIGINAL = {{REMOVE_ORIGINAL}} is yes.

RULES:
1. INDEX.md: one row per task (ID link, short title, status, Depends on), with counts recomputed exactly. MASTER_TASK_INDEX.md: update counts only.
2. Downstream tasks: update `Depends on`, `Do NOT touch` and `Done when` references to `{{TASK_ID}}` to point at the correct slice.
3. Evidence: change only `docs/evidence/README.md` navigation rows and `Used by:` header lines. Never rewrite evidence body text.
4. Afterwards, run `git grep -n "{{TASK_ID}}" docs/`. Every remaining hit must be intended (a slice's Origin line or a historical log line).

Reply with ONLY this block:
STATUS: UPDATED | FAILED
MODIFIED_FILES:
- <path>
REMOVED_FILES:
- <path, or None>
INDEX_COUNTS: <INDEX.md before -> after; MASTER rows before -> after>
GREP_CHECK: <remaining hits with reason, or "clean">
NOTES: <one line or None>
```
