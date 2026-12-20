# Stage 1 — Fact Check (read-only, writes `01-facts.md`)

Verifies every checkable claim in the task doc against live code, upstream planned tasks and cited evidence. No judgement on scope and no task-doc edits. The output read map becomes the only source list later stages use.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{STAGE_RULES}}` | Shared stage rules with `STAGE_NAME = Stage 1 — Fact Check` | `mcp-doc-stage-common.md` |
| `{{TASK_ID}}` / `{{TASK_FILE}}` | e.g. `TASK-15-36` / `docs/tasks/FEAT-15/Task-15-36.md` | Manifest `## Task` |
| `{{WORK_DIR}}` | `.agents/tmp/doc-review/<TASK_ID>` | Stage 0 |
| `{{CLARIFICATIONS}}` | Verified answers from a prior `NEEDS_CLARIFICATION`, or `None` | Clarifier / user |

## Prompt

```text
{{STAGE_RULES}}

INPUTS:
1. `{{TASK_FILE}}` — read in full first.
2. `{{WORK_DIR}}/00-manifest.md` — symbol anchors, file sizes, upstream docs, evidence ranges. Use its line numbers as starting hints.
3. Upstream planned task docs listed in the manifest — read only their Steps that declare APIs this task uses.
4. Evidence files — only the § line ranges in the manifest.
5. Source code — only ranges located via manifest anchors, `search_code` or `codegraph_explore`.
CLARIFICATIONS: {{CLARIFICATIONS}}

OUTPUTS: `{{WORK_DIR}}/01-facts.md` (create or overwrite; at most 220 lines).

WORK:
1. List every checkable claim in the task doc: file paths; symbols; function signatures and return types (`bool` vs `Result`/`Option`); visibility and re-exports (external `crates/<crate>/tests/*.rs` can only reach re-exported `pub` items); imports; struct fields; enum variants; line hints; test target names and test-file sizes (flag files over ~1,500 lines); `Cargo.toml` dependencies; APIs taken from upstream tasks; evidence constants, opcodes and layouts; "already wired" or "caller exists" claims.
2. Check each claim against the live range or upstream doc. For each manifest token with zero hits, decide NEW (this task introduces it), UPSTREAM (a planned task declares it; cite the doc and step) or STALE.
3. For every item the task removes, renames or changes in behavior, list all call-sites (`git grep -n`) and every existing inline `#[cfg(test)]` or integration test that the change affects.
4. Record only facts: no rewrites, no scope opinions. UI widget data belongs to Stage 1b; here, list only the widget names the task depends on.

01-facts.md FORMAT:
# Facts — {{TASK_ID}}
## Claims
| # | Kind | Doc anchor | Claim | Verdict | Live truth (path:line + ≤2-line excerpt or upstream doc#step) |
(Kind: PATH | SYMBOL | SIGNATURE | VISIBILITY | REEXPORT | IMPORT | FIELD | VARIANT | LINE | TEST_TARGET | TEST_FILE | DEP | UPSTREAM_API | EVIDENCE | WIRING. Verdict: OK | STALE | MISSING | NEW | UPSTREAM | UNVERIFIABLE)
## Call-sites and tests affected by changes
- <symbol>: <path:line list> — <test names>
## Read map (the ONLY sources later stages may open; at most 40 entries)
- <path>:<start>-<end> — <symbol> — <why it matters>
## Unknowns
- U-<n>: <what cannot be verified and why> (or None)

Reply with ONLY this block:
STATUS: DONE | NEEDS_CLARIFICATION | FAILED
FACTS_FILE: {{WORK_DIR}}/01-facts.md (<N> lines)
COUNTS: ok=<n> stale=<n> missing=<n> new=<n> upstream=<n> unverifiable=<n>
BLOCKING_UNKNOWNS:
- <U-n one line, or None>
QUESTIONS:
- <question only if NEEDS_CLARIFICATION, or None>
NOTES: <one line or None>
```
