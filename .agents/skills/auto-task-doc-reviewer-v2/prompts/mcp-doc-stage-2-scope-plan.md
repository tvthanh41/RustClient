# Stage 2 — Scope, Conflict, Code Facts & Split Plan (read-only on repo docs; writes `02-facts.md` and `03-plan.md`)

Runs after Stage 1 (`VALID` or `DISCREPANCY_UPDATED`). Trusts `01-evidence.md` as frozen legacy/PAK truth and focuses purely on: (A) validating task scope & requirements against `FEAT-XX` spec, live `crates/`, and upstream planned tasks, (B) live Rust code fact-checking, and (C) deciding verdict + atomic slice split plan.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{STAGE_RULES}}` | Shared stage rules with `STAGE_NAME = Stage 2 — Scope, Code Facts & Plan` | `prompts/mcp-doc-stage-common.md` |
| `{{TASK_ID}}` / `{{TASK_FILE}}` | e.g. `TASK-15-36` / `docs/tasks/FEAT-15/Task-15-36.md` | Manifest `## Task` |
| `{{WORK_DIR}}` | `.agents/tmp/doc-review-v2/<TASK_ID>` | Stage 0 |
| `{{FEATURE_ID}}` / `{{FEATURE_NUM}}` | e.g. `FEAT-15` / `15` | Task header |
| `{{FEATURE_SPEC}}` | Path to `docs/features/FEAT-XX-*.md` (from manifest `## Feature spec`), or `None` | Stage 0 |
| `{{CLARIFICATIONS}}` | Verified answers from a prior `NEEDS_CLARIFICATION`, or `None` | Clarifier / user |

## Prompt

```text
{{STAGE_RULES}}

INPUTS:
1. `{{WORK_DIR}}/01-evidence.md` — read in full first. Treat its verified evidence slice, corrected discrepancies, and `## PAK/INI Facts` as frozen legacy truth (do NOT re-extract PAK/INIs or re-audit binary evidence).
2. `{{TASK_FILE}}` — read in full.
3. `{{WORK_DIR}}/00-manifest.md` — symbol anchors, file sizes, feature spec, upstream docs, process-doc ranges (`05_TASK_CREATION.md` §2, `02_TASK_EXECUTION_FRAMEWORK.md` §6.2), INDEX row/header, and cross-reference list.
4. Feature spec (`{{FEATURE_SPEC}}`) — read ONLY the section(s) relevant to this task's scope/requirements (use `search_code` if >400 lines).
5. Upstream planned task docs in the manifest — read only Steps that declare APIs, file ownership, or tests this task interacts with.
6. Source code — only ranges located via manifest anchors, `search_code`, or `codegraph_explore` (max 150 lines/read).
CLARIFICATIONS: {{CLARIFICATIONS}}

OUTPUTS (write both in `{{WORK_DIR}}`; do NOT edit any tracked task/index/code files):
1. `{{WORK_DIR}}/02-facts.md` (max 220 lines)
2. `{{WORK_DIR}}/03-plan.md` (max 160 lines)

PART A — SCOPE & REQUIREMENT VALIDATION (record in `02-facts.md` `## Scope & Conflict Check`):
Even when `01-evidence.md` is valid, check whether `{{TASK_FILE}}` is still valid, necessary, and non-conflicting:
1. **Already implemented / superseded:** Is the requested behavior already wired in live `crates/` or fully covered by an upstream `[ ] Planned` task?
2. **Feature spec & architectural conflict:** Does the task contradict `{{FEATURE_SPEC}}`, crate boundaries, or an upstream planned task's declared API / file ownership?
3. **Evidence alignment:** Does the task contradict any corrected truth from `01-evidence.md` (`DISCREPANCY_FIXED` rows)? (If fixable by updating the task doc, mark for `UPDATE`/`SPLIT`; if it invalidates the whole task, mark `INVALID_OR_CONFLICT`.)
4. **Missing prerequisite:** Does this task depend on an unscheduled subsystem/API that neither live `crates/` nor any `Depends on` task provides?

PART B — VERIFY LIVE CODE FACTS (`02-facts.md`):
1. Verify every checkable code claim in `{{TASK_FILE}}`: file paths, symbols, exact signatures & return types (`bool` vs `Result`/`Option`), visibility/re-exports (external `tests/` can only reach `pub` items), imports, struct fields, enum variants, test targets & test-file sizes (flag >1,500 lines), test constructors/helpers, `Cargo.toml` deps, upstream APIs, and "already wired" claims. Classify zero-hit tokens as `NEW`, `UPSTREAM` (cite doc#step), or `STALE`.
2. For every item removed, renamed, or behavior-changed (including hit-test guards or layout bindings), list all call-sites (`git grep -n`) and every affected test in BOTH live `crates/` AND unmerged `Depends on` upstream task docs.

02-facts.md FORMAT:
# Code Facts & Scope — {{TASK_ID}}
## Scope & Conflict Check
- Status: VALID | CONFLICT | OBSOLETE | MISSING_PREREQ
- Findings: <bullet list of scope/requirement checks against feature spec, live crates/, upstream tasks, and 01-evidence.md>
## Claims
| # | Kind | Doc anchor | Claim | Verdict (OK/STALE/MISSING/NEW/UPSTREAM/UNVERIFIABLE) | Live truth (path:line + <=2-line excerpt or upstream doc#step) |
## Call-sites and tests affected by changes
- <symbol>: <path:line list> — <live & upstream test names>
## Read map (the ONLY code sources later stages may open; max 40 entries)
- <path>:<start>-<end> — <symbol> — <why it matters>
## Unknowns
- U-<n>: <what cannot be verified and why> (or None)

PART C — DECIDE & PLAN (`03-plan.md`):
- `INVALID_OR_CONFLICT` if Part A proves the task is already implemented/obsolete, directly conflicts with `{{FEATURE_SPEC}}` or upstream ownership in a way that requires plan-level resolution, or lacks an unscheduled prerequisite. **STOP** — do not design slices.
- `READY` only if Part A is `VALID`, zero `DISCREPANCY_FIXED` items in `01-evidence.md` require task edits, zero STALE/MISSING code claims, no vague verbs without literal Rust, template & scoped verification compliant, and no split trigger fires.
- `SPLIT` if Part A is `VALID` and ANY split trigger fires: (1) >4 production files or >2 crates with non-trivial logic; (2) multiple architectural layers to sequence; (3) 2+ loosely coupled behaviors/UI flows independently verifiable; (4) literal contracts + tests exceed ~150–180 lines or >4–5 substantial steps; (5) high-judgment RE/architecture mixed with routine work.
- `UPDATE` otherwise. `NEEDS_CLARIFICATION` only when facts, evidence, feature spec, or upstream docs cannot settle a blocking decision.
- **Consistency check before writing `03-plan.md`:** confirm zero contradiction between `01-evidence.md`, `02-facts.md`, and any slice's `Owns` / `Moves from original`; if unresolved, emit `NEEDS_CLARIFICATION` now.
- **SPLIT RULES:** Max 3 numeric groups (never 4). For 2-part `TASK-XX-YY`, create `Task-{{FEATURE_NUM}}-YY-01.md`, `-02.md`, ... and mark original for removal. For 3-part `TASK-XX-YY-ZZ`, narrow original to slice 1 and add next free `ZZ` in `INDEX.md`. Every slice must compile and pass scoped tests; serialize shared files via `Depends on` + `STOP` + `Do NOT touch`.

03-plan.md FORMAT:
# Plan — {{TASK_ID}}
VERDICT: READY | UPDATE | SPLIT | INVALID_OR_CONFLICT | NEEDS_CLARIFICATION
## Reasons
- <trigger, conflict, or defect -> evidence # / fact #>
## Fix list (UPDATE and SPLIT)
- <doc anchor> -> <required correction> (evidence #<n> / facts #<n>)
## Slices (SPLIT; UPDATE has 1 slice = {{TASK_FILE}}; omit if READY or INVALID_OR_CONFLICT)
### <TASK-ID> — <title>
- Path: <docs/tasks/...md>   Complexity: Medium | High | High — do not assign to Hydrogen   Depends on: <IDs>
- Goal: <one line>
- Owns (production files + symbols): <list>
- Tests: <file + test names, or new target>
- Moves from original: <original steps / evidence # / facts #>
- Do NOT touch: <files owned by other slices>
## Cross-reference edits (exact edits for Coordinator to apply locally)
- <file> -> <exact old -> new edit> (or None)
## Index arithmetic
- INDEX.md: total <a>-><b>, planned <c>-><d>; MASTER_TASK_INDEX.md {{FEATURE_ID}} and TOTAL rows: <before -> after> (or None)

Reply with ONLY this block:
STATUS: READY | UPDATE | SPLIT | INVALID_OR_CONFLICT | NEEDS_CLARIFICATION | FAILED
FACTS_FILE: {{WORK_DIR}}/02-facts.md (<N> lines)
PLAN_FILE: {{WORK_DIR}}/03-plan.md (<N> lines)
SCOPE_CHECK: VALID | CONFLICT | OBSOLETE | MISSING_PREREQ
COUNTS: ok=<n> stale=<n> missing=<n> new=<n> upstream=<n> unverifiable=<n>
SLICES:
- <TASK-ID> -> <path> [Complexity] (Depends on: ...) — or None if READY/INVALID_OR_CONFLICT
DRAFT_ORDER: <slice IDs in sequential dependency order, e.g. TASK-XX-YY-01 -> TASK-XX-YY-02, or None>
XREF_FILES:
- <path, or None>
QUESTIONS:
- <question only if NEEDS_CLARIFICATION, or None>
NOTES: <one line or INVALID_OR_CONFLICT reason, or None>
```
