# Stage 2 — Verdict & Slice Plan (read-only, writes `02-plan.md`)

Decides READY / UPDATE / SPLIT from the facts. It does not edit task docs. The plan is the contract for Stages 3 and 4.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{STAGE_RULES}}` | Shared stage rules with `STAGE_NAME = Stage 2 — Verdict & Slice Plan` | `mcp-doc-stage-common.md` |
| `{{TASK_ID}}` / `{{TASK_FILE}}` / `{{WORK_DIR}}` | Same as Stage 1 | Manifest |
| `{{FEATURE_ID}}` / `{{FEATURE_NUM}}` / `{{BRANCH}}` | e.g. `FEAT-15` / `15` / `feat/FEAT-23-full-legacy-parity` | Task header |
| `{{PAK_FILE}}` | `{{WORK_DIR}}/01b-pak.md`, or `None` | Stage 1b |
| `{{CLARIFICATIONS}}` | Verified answers, or `None` | Clarifier / user |

## Prompt

```text
{{STAGE_RULES}}

INPUTS:
1. `{{TASK_FILE}}` (full), `{{WORK_DIR}}/01-facts.md` (full), PAK facts: {{PAK_FILE}}.
2. `{{WORK_DIR}}/00-manifest.md` — use only its process-doc ranges (`docs/05_TASK_CREATION.md` §2, `docs/02_TASK_EXECUTION_FRAMEWORK.md` §6.2), the `docs/tasks/{{FEATURE_ID}}/INDEX.md` task row and header lines, and the cross-reference list.
3. Source code: at most 3 ranges, and only from the facts read map, when needed to settle a scope question.
CLARIFICATIONS: {{CLARIFICATIONS}}

OUTPUTS: `{{WORK_DIR}}/02-plan.md` (create or overwrite; at most 160 lines).

DECIDE:
- READY only if: facts show zero STALE/MISSING; no step uses vague verbs ("wire", "handle", "expose", "mirror", "add tests") without literal Rust; the template and scoped verification are compliant; and no split trigger fires.
- SPLIT if ANY trigger fires: (1) more than 4 production files, or more than 2 crates with non-trivial logic; (2) several architectural layers that should be sequenced (wire/types -> state/logic -> session wiring -> UI -> seam tests); (3) 2+ loosely coupled behaviors, tables or UI flows that can be verified independently; (4) the full literal contracts and tests cannot fit in ~150–180 lines, or need more than 4–5 substantial steps; (5) high-judgment RE/architecture work mixed with routine work.
- UPDATE otherwise.
- NEEDS_CLARIFICATION only for a decision that the facts, evidence or upstream docs cannot settle.

SPLIT RULES: Use at most 3 numeric groups, never a 4th. For a 2-part planned `TASK-XX-YY`, create `Task-{{FEATURE_NUM}}-YY-01.md`, `-02.md`, ... and delete the original. For a 3-part `TASK-XX-YY-ZZ`, narrow the original to slice 1 and add siblings using the next free `ZZ` in the family (check INDEX.md). Every slice must compile and pass its own scoped tests. Serialize shared files with `Depends on`, `STOP` and `Do NOT touch`.

02-plan.md FORMAT:
# Plan — {{TASK_ID}}
VERDICT: READY | UPDATE | SPLIT | NEEDS_CLARIFICATION
## Reasons
- <trigger or defect -> fact # / PAK row>
## Fix list (UPDATE and SPLIT)
- <doc anchor> -> <required correction> (facts #<n>)
## Slices (SPLIT; UPDATE has exactly one slice = {{TASK_FILE}})
### <TASK-ID> — <title>
- Path: <docs/tasks/...md>   Complexity: Medium | High | High — do not assign to Hydrogen   Depends on: <IDs>
- Goal: <one line>
- Owns (production files + symbols): <list>
- Tests: <file + test names, or new target>
- Moves from original: <original steps / facts # / PAK rows>
- Do NOT touch: <files owned by other slices>
## Cross-reference edits (SPLIT or title/complexity/dependency change)
- <file> -> <exact edit>
## Index arithmetic
- INDEX.md: total <a>-><b>, planned <c>-><d>; MASTER_TASK_INDEX.md {{FEATURE_ID}} and TOTAL rows: <before -> after> (or None)

Reply with ONLY this block:
STATUS: READY | UPDATE | SPLIT | NEEDS_CLARIFICATION | FAILED
PLAN_FILE: {{WORK_DIR}}/02-plan.md (<N> lines)
SLICES:
- <TASK-ID> -> <path> [Complexity] (Depends on: ...) — or None if READY
DRAFT_ORDER: <slice IDs in dependency order; mark slices that can be drafted in parallel with ||>
XREF_FILES:
- <path, or None>
QUESTIONS:
- <question, or None>
NOTES: <one line or None>
```
