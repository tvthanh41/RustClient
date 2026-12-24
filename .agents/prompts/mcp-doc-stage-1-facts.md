# Stage 1 — Facts, PAK & Verdict Plan (read-only on repo docs; writes `01-facts.md` and `02-plan.md`)

Combines live code/evidence fact-checking, shipped PAK/INI verification (when UI), and verdict/slice planning into ONE session so files are read once and the plan is 100% consistent with verified facts. Does not edit task docs.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{STAGE_RULES}}` | Shared stage rules with `STAGE_NAME = Stage 1 — Facts, PAK & Plan` | `mcp-doc-stage-common.md` |
| `{{TASK_ID}}` / `{{TASK_FILE}}` | e.g. `TASK-15-36` / `docs/tasks/FEAT-15/Task-15-36.md` | Manifest `## Task` |
| `{{WORK_DIR}}` | `.agents/tmp/doc-review/<TASK_ID>` | Stage 0 |
| `{{FEATURE_ID}}` / `{{FEATURE_NUM}}` | e.g. `FEAT-15` / `15` | Task header |
| `{{PAK_INI_PATHS}}` | Shipped UI INI names/hashes or PAK data-table paths (`\settings\...\*.txt`/`.ini`/`.pak`) when `UI_TASK: yes` or `PAK_PATHS != None`, else `None` | Manifest `## UI / PAK` |
| `{{CLARIFICATIONS}}` | Verified answers from a prior `NEEDS_CLARIFICATION`, or `None` | Clarifier / user |

## Prompt

```text
{{STAGE_RULES}}

INPUTS:
1. `{{TASK_FILE}}` — read in full first.
2. `{{WORK_DIR}}/00-manifest.md` — symbol anchors, file sizes, upstream docs, evidence ranges, process-doc ranges (`05_TASK_CREATION.md` §2, `02_TASK_EXECUTION_FRAMEWORK.md` §6.2), INDEX row/header, and cross-reference list.
3. Upstream planned task docs in the manifest — read only Steps that declare APIs or tests this task interacts with.
4. Evidence files — only the § line ranges in the manifest.
5. Source code — only ranges located via manifest anchors, `search_code`, or `codegraph_explore` (max 150 lines/read).
6. Shipped PAK/INIs (read-only under `D:\Games\Volam\Client-2021-Offline-Original`, ONLY if `{{PAK_INI_PATHS}}` != `None`): {{PAK_INI_PATHS}}
CLARIFICATIONS: {{CLARIFICATIONS}}

OUTPUTS (write both in `{{WORK_DIR}}`; do NOT edit any tracked task/index/code files):
1. `{{WORK_DIR}}/01-facts.md` (max 250 lines)
2. `{{WORK_DIR}}/02-plan.md` (max 160 lines)

PART A — VERIFY FACTS (`01-facts.md`):
1. Verify every checkable claim in `{{TASK_FILE}}`: file paths, symbols, exact signatures & return types (`bool` vs `Result`/`Option`), visibility/re-exports (external `tests/` can only reach `pub` items), imports, struct fields, enum variants, test targets & test-file sizes (flag >1,500 lines), test constructors/helpers, `Cargo.toml` deps, upstream APIs, evidence constants/opcodes, and "already wired" claims. Classify zero-hit tokens as `NEW`, `UPSTREAM` (cite doc#step), or `STALE`.
2. For every item removed, renamed, or behavior-changed (including hit-test guards or layout bindings), list all call-sites (`git grep -n`) and every affected test in BOTH live `crates/` AND unmerged `Depends on` upstream task docs.
3. If `{{PAK_INI_PATHS}}` != `None`, extract shipped PAK entries using the repo tooling/method cited in evidence. For **UI widget INIs**: record touched widgets, parents, and EVERY sibling widget whose rect overlaps a touched widget or `ItemBox`/grid cell (with exact overlapped `(col, row)` coordinates); note untyped = `WndWindow` (no `DrawItem::Text`), `WndLabeledBtn` reads `$Label`, config/backdrop != widget, child pads are frame-relative. For **non-UI PAK data tables** (`\settings\*.txt`/`.ini`/`.tab`): record archive source (`settings_c.pak` vs `update_c.pak`, AES encryption or stub shadowing), encoding/header row, key columns/matrix dimensions, and edge rows (e.g., `unuse` rows, fractional values, TCVN3/GBK headers).

01-facts.md FORMAT:
# Facts — {{TASK_ID}}
## Claims
| # | Kind | Doc anchor | Claim | Verdict (OK/STALE/MISSING/NEW/UPSTREAM/UNVERIFIABLE) | Live truth (path:line + <=2-line excerpt or upstream doc#step) |
## Call-sites and tests affected by changes
- <symbol>: <path:line list> — <live & upstream test names>
## PAK/INI Facts (omit or "None" if neither UI nor PAK data tables apply)
- UI widget INIs: `| INI (hash) | Section | Kind | _WndType | Parent | Rect (L,T,W,H) | Text keys | Notes (z-order, exact overlapping siblings/cells) |`
- PAK data tables: `| Table path | Archive / AES | Encoding & header | Key columns / dims | Edge rows / notes |`
## Read map (the ONLY sources later stages may open; max 40 entries)
- <path>:<start>-<end> — <symbol> — <why it matters>
## Unknowns
- U-<n>: <what cannot be verified and why> (or None)

PART B — DECIDE & PLAN (`02-plan.md`):
- `READY` only if zero STALE/MISSING, no vague verbs without literal Rust, template & scoped verification compliant, and no split trigger fires.
- `SPLIT` if ANY trigger fires: (1) >4 production files or >2 crates with non-trivial logic; (2) multiple architectural layers to sequence; (3) 2+ loosely coupled behaviors/UI flows independently verifiable; (4) literal contracts + tests exceed ~150–180 lines or >4–5 substantial steps; (5) high-judgment RE/architecture mixed with routine work.
- `UPDATE` otherwise. `NEEDS_CLARIFICATION` only when facts, evidence, or upstream docs cannot settle a blocking decision.
- **Consistency check before writing `02-plan.md`:** confirm zero contradiction between `01-facts.md` (`STALE`/`UNVERIFIABLE`) and any slice's `Owns` / `Moves from original`; if unresolved, emit `NEEDS_CLARIFICATION` now.
- **SPLIT RULES:** Max 3 numeric groups (never 4). For 2-part `TASK-XX-YY`, create `Task-{{FEATURE_NUM}}-YY-01.md`, `-02.md`, ... and mark original for removal. For 3-part `TASK-XX-YY-ZZ`, narrow original to slice 1 and add next free `ZZ` in `INDEX.md`. Every slice must compile and pass scoped tests; serialize shared files via `Depends on` + `STOP` + `Do NOT touch`.

02-plan.md FORMAT:
# Plan — {{TASK_ID}}
VERDICT: READY | UPDATE | SPLIT | NEEDS_CLARIFICATION
## Reasons
- <trigger or defect -> fact # / PAK row>
## Fix list (UPDATE and SPLIT)
- <doc anchor> -> <required correction> (facts #<n>)
## Slices (SPLIT; UPDATE has 1 slice = {{TASK_FILE}})
### <TASK-ID> — <title>
- Path: <docs/tasks/...md>   Complexity: Medium | High | High — do not assign to Hydrogen   Depends on: <IDs>
- Goal: <one line>
- Owns (production files + symbols): <list>
- Tests: <file + test names, or new target>
- Moves from original: <original steps / facts # / PAK rows>
- Do NOT touch: <files owned by other slices>
## Cross-reference edits (exact edits for Coordinator to apply locally)
- <file> -> <exact old -> new edit> (or None)
## Index arithmetic
- INDEX.md: total <a>-><b>, planned <c>-><d>; MASTER_TASK_INDEX.md {{FEATURE_ID}} and TOTAL rows: <before -> after> (or None)

Reply with ONLY this block:
STATUS: READY | UPDATE | SPLIT | NEEDS_CLARIFICATION | FAILED
FACTS_FILE: {{WORK_DIR}}/01-facts.md (<N> lines)
PLAN_FILE: {{WORK_DIR}}/02-plan.md (<N> lines)
COUNTS: ok=<n> stale=<n> missing=<n> new=<n> upstream=<n> unverifiable=<n>
SLICES:
- <TASK-ID> -> <path> [Complexity] (Depends on: ...) — or None if READY
DRAFT_ORDER: <slice IDs in dependency order; use -> for dependent slices and || ONLY for slices with no mutual Depends on edge, or None>
XREF_FILES:
- <path, or None>
QUESTIONS:
- <question only if NEEDS_CLARIFICATION, or None>
NOTES: <one line or None>
```
