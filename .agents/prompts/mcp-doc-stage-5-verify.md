# Stage 5 — Fresh-Context Verification of One Slice (read-only, writes `05-verify-<SLICE_ID>.md`)

One call per drafted slice. Calls can run in parallel (max 4 tabs). A fresh session checks the slice the way an entry-level executor would meet it. Its findings feed Template C directly.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{STAGE_RULES}}` | Shared stage rules with `STAGE_NAME = Stage 5 — Verify <SLICE_ID>` | `mcp-doc-stage-common.md` |
| `{{TASK_ID}}` / `{{WORK_DIR}}` | Original task / work dir | Manifest |
| `{{SLICE_ID}}` / `{{SLICE_PATH}}` | Slice under verification | Stage 2 / 3 |
| `{{DEPENDENCY_DOCS}}` | Sibling slice docs and upstream planned docs this slice depends on, or `None` | Stage 2 plan + manifest |
| `{{PAK_FILE}}` | `01b-pak.md` path, or `None` | Stage 1b |
| `{{ID_PREFIX}}` | Unique per slice and round, e.g. `V2a-` (slice 2, round a) | Coordinator |
| `{{FINAL_CHECKS}}` | Shared acceptance checks | Skill § Shared acceptance checks |

## Prompt

```text
{{STAGE_RULES}}

INPUTS:
1. `{{SLICE_PATH}}` — read in full. This is the only doc under verification.
2. Dependency docs (only the Steps that declare APIs used here): {{DEPENDENCY_DOCS}}
3. `{{WORK_DIR}}/01-facts.md` — read map and call-site lists. PAK facts: {{PAK_FILE}}.
4. Source ranges: open the read map ranges for symbols this slice touches. Use `search_code` for anything the slice names that the read map lacks.

OUTPUTS: `{{WORK_DIR}}/05-verify-{{SLICE_ID}}.md` (create or overwrite).

CHECKS (simulate execution; do not rewrite the doc):
1. Compile: every literal Rust block against live and declared types, signatures, visibility, imports and `use` paths. Treat `--lib` (no `cfg(test)`) separately from test builds: check for `dead_code`/`unused_imports` traps, and that external `tests/` use only re-exported `pub` items.
2. Ripple: every removed, renamed or behavior-changed item has all call-sites and affected existing tests specified (compare with the facts call-site list).
3. Tests and UI: apply the shared checks below. Every `--test` target exists or is created by this slice.
4. Contract: the slice uses dependency APIs exactly as declared. `Goal`, `Steps`, `Do NOT touch` and `Done when` do not contradict each other. Verification is scoped only, with working PowerShell `Run:`/`Expect:`.
{{FINAL_CHECKS}}

SEVERITY: Block only demonstrated failures. CRITICAL = cannot execute or compile. HIGH = wrong outcome or invalid test. MEDIUM = another mandatory gap with concrete impact. Omit polish, style and length-only remarks. Give each root cause one ID with separately numbered observable checks.

05-verify file FORMAT (exactly this; include `## Verified Anchors` even when `STATUS: PASS` so downstream audit does not re-verify basic signatures/targets):
STATUS: PASS | FINDINGS
## Verified Anchors (max 30 lines — exact proof for downstream audit)
- <Step or heading>: <path:line> — <verified symbol/signature, visibility, test target, or PAK rect/overlap>
## Findings (sorted by severity; "None" if clean)
- [CRITICAL|HIGH|MEDIUM] {{ID_PREFIX}}F<n> — {{SLICE_PATH}}#<heading or symbol>
  Source: <live path:line signature, dependency doc#step, or PAK row>
  Issue: <defect and its compile/runtime/test effect>
  Change: <exact edit or contract required>
  Checks:
  1. {{SLICE_PATH}}#<anchor> — <expected observable result>

Reply with ONLY this block:
STATUS: PASS | FINDINGS | FAILED
VERIFY_FILE: {{WORK_DIR}}/05-verify-{{SLICE_ID}}.md
FINDINGS_SUMMARY:
- <ID> [SEVERITY] <anchor> — <one line, or None>
NOTES: <one line or None>
```
