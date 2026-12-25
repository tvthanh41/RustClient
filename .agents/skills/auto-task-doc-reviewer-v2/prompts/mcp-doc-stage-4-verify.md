# Stage 4 — Unified Fresh-Context Verification (read-only, writes `05-verify.md`)

ONE call per task verifying ALL drafted slices together (so cross-slice API contracts are checked in one context without opening 3–4 parallel verify tabs or re-reading `01-evidence.md` / `02-facts.md` multiple times). Its findings feed Template C, and its `## Verified Anchors` seeds Swarm `i = 0`.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{STAGE_RULES}}` | Shared stage rules with `STAGE_NAME = Stage 4 — Unified Verify {{TASK_ID}}` | `prompts/mcp-doc-stage-common.md` |
| `{{TASK_ID}}` / `{{WORK_DIR}}` | Original task / work dir | Manifest |
| `{{SLICE_PATHS}}` | All drafted slice doc paths for this task (comma- or bullet-separated) | Stage 3 `DOC` lines |
| `{{UPSTREAM_DOCS}}` | Unmerged upstream `[ ] Planned` docs this task depends on, or `None` | Manifest |
| `{{OUTPUT_FILE}}` | `{{WORK_DIR}}/05-verify.md` (or `05-verify-b.md` on `mcp-only` re-verify) | Coordinator |
| `{{ID_PREFIX}}` | Unique prefix per round, e.g. `V1-` (or `V2-` on `mcp-only` re-verify) | Coordinator |
| `{{FINAL_CHECKS}}` | Shared acceptance checks | Skill § Shared acceptance checks |

## Prompt

```text
{{STAGE_RULES}}

INPUTS:
1. Drafted slice docs (READ IN FULL):
{{SLICE_PATHS}}
2. Upstream planned docs (only Steps declaring APIs/tests touched here): {{UPSTREAM_DOCS}}
3. `{{WORK_DIR}}/01-evidence.md` — verified evidence slice, corrected discrepancies, and `## PAK/INI Facts` (when UI/PAK).
4. `{{WORK_DIR}}/02-facts.md` — read map and call-site lists.
5. Source ranges: open only the read map ranges for symbols/constructors touched by the slices. Use `search_code` for anything the slices name that the read map lacks.

OUTPUTS: `{{OUTPUT_FILE}}` (create or overwrite).

CHECKS (simulate execution across ALL slices; do not rewrite the docs):
1. Compile & Test Harness: every literal Rust block (production AND test snippets, including constructors and test helpers) against live and declared types, signatures, visibility, imports, and `use` paths. Check `--lib` (no `cfg(test)`) separately from test builds for `dead_code`/`unused_imports` and external `tests/` `pub` visibility.
2. Evidence, Cross-Slice & Upstream Contracts: verify all slices respect the verified/corrected truth in `01-evidence.md`; verify later slices use earlier slices' exact declared APIs; verify every removed, renamed, or behavior-changed item updates all live AND upstream `Depends on` call-sites and tests.
3. Tests & UI: apply the shared checks below. Verify every `--test` target exists or is created, every chosen test harness/constructor actually initializes all subsystems the test asserts (layouts, widget bindings, VFS/PAK mounts), and every UI test cell is unoccluded per `01-evidence.md` `## PAK/INI Facts`.
4. Hygiene: `Goal`, `Steps`, `Do NOT touch`, and `Done when` do not contradict each other; scoped verification only with valid PowerShell `Run:`/`Expect:`.
{{FINAL_CHECKS}}

SEVERITY: Block only demonstrated failures (CRITICAL = cannot execute/compile, HIGH = wrong outcome or invalid test, MEDIUM = mandatory gap with concrete impact). Omit polish and length-only remarks. Verify every symbol/helper/cell you propose in `Change:` exists before emitting. Give each root cause one ID with separately numbered observable checks.

OUTPUT FILE FORMAT (exactly this; include `## Verified Anchors` even when `STATUS: PASS` so downstream audit does not re-verify basic signatures/targets):
STATUS: PASS | FINDINGS
## Verified Anchors (max 40 lines across all slices — exact proof for downstream audit)
- <slice>#<Step>: <path:line> — <verified symbol/signature, visibility, test target, or PAK rect/overlap>
## Findings (sorted by severity; "None" if clean)
- [CRITICAL|HIGH|MEDIUM] {{ID_PREFIX}}F<n> — <slice path>#<heading or symbol>
  Source: <live path:line signature, sibling/upstream doc#step, or PAK row>
  Issue: <defect and its compile/runtime/test effect>
  Change: <exact live-verified edit or contract required>
  Checks:
  1. <slice path>#<anchor> — <expected observable result>

Reply with ONLY this block:
STATUS: PASS | FINDINGS | FAILED
VERIFY_FILE: {{OUTPUT_FILE}}
FINDINGS_SUMMARY:
- <ID> [SEVERITY] <slice>#<anchor> — <one line, or None>
NOTES: <one line or None>
```
