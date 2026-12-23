# MCP Prompt Templates — auto-task-runner-v5 (Implement, Fix, Clarify, Review)

Single source of truth for every `gemini-web-bridge` `submit_task` prompt sent (by a disposable transport sub-agent, per `auto-task-runner-v5`) by
`.agents/skills/auto-task-runner-v5/SKILL.md`. The MCP Gemini Web agent does not load
`AGENTS.md`, rules, or skills, and every `submit_task` runs in a **fresh tab with no
memory of previous runs** — the Coordinator carries all state (`CLARIFICATIONS`,
`MODIFIED_FILES`, `OPEN_ISSUES`, `{{SNAPSHOT_REV}}`, `{{VERIFICATION_SUMMARY}}`)
explicitly between prompts. The transport sub-agent submits the filled prompt
**verbatim** and returns only the structured block; it adds no text of its own.

## Gemini Web cost/performance rules (apply to every template)

1. **Paths, never contents.** Pass relative paths (+ section/line anchors), never paste
   file bodies, full diffs, task docs, or conversation history. The worker reads locally.
2. **Bridge auto-prefix stays on.** Submit with the defaults `prepend_prefix: true`,
   `append_tool_hints: true` — the bridge already prepends its worker guardrails and
   tool hints. Do not restate generic tool-usage instructions in these prompts; keep only
   project-specific rules (path boundary, scoped verification, bookkeeping, output block).
3. **Batch reads, grep first.** Every template orders parallel batch reads of only the
   named files/sections and `git grep`/targeted search before reading. Workers must not
   browse the repo, read `AGENTS.md`, or open process docs.
4. **Short output contract.** Workers end with the template's structured block only —
   no prose recap, no pasted command logs. `VERIFICATION` is one PASS/FAIL line per
   command (counts only). This is the largest output-token saving on Gemini Web.
5. **Verify once.** Executors run the scoped commands once, batched in a single
   PowerShell call after final edits. Reviewers trust `{{VERIFICATION_SUMMARY}}` and
   re-run at most one targeted test on concrete suspicion. Never `--workspace`.
6. **Prompt budgets (Coordinator checks before submit).** Aim: Implement ≤120 lines,
   Fix ≤60, Clarifier ≤30, Full Review ≤80, Delta Review ≤50. Over budget ⇒ extract
   cited slices/anchors instead of widening scope.

## How to use

1. Pick the template: **A — Implement**, **B — Fix review issues**, **C — Clarifier**,
   **D1 — Full Review**, **D2 — Delta Re-Review**.
2. Replace every `{{PLACEHOLDER}}` per the guide below; keep/delete `[OPTIONAL: …]`
   blocks (delete the markers too); verify no `{{` or `[OPTIONAL` remains.
3. Instruct the transport sub-agent to submit it **verbatim** with `wait: false`, `strict_model: true`, `close_tab_on_complete: true`,
   `approval_mode: "auto_approve"`, `auto_retry: 1`, and the `model` +
   `thinking_level` pair from the skill's routing table (see the skill's **Transport
   Brief** — the sub-agent changes nothing, decides nothing, and returns only the
   structured block).

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{TASK_ID}}` / `{{TASK_TITLE}}` | e.g. `TASK-17-06` / task title | Task doc title |
| `{{TASK_FILE}}` | e.g. `docs/tasks/FEAT-17/Task-17-06.md` | Feature `INDEX.md` |
| `{{FEATURE_ID}}` | e.g. `FEAT-17` | Task doc header |
| `{{FEATURE_DOC}}` | e.g. `docs/features/FEAT-17-chat-and-social.md`, or `None` (Template C only) | Task doc header / `docs/features/` |
| `{{BRANCH}}` | Branch in task header | Task doc `Branch:` line |
| `{{SCOPE}}` | 1–2 lines condensed from `Goal` | Task doc `Goal` |
| `{{EVIDENCE_FILES}}` | `docs/evidence/<file>.md §…` from `Evidence:` line, or `None` | Task doc header |
| `{{RELEVANT_FILES}}` | Paths only (production + test files named in Steps) | Task doc `Steps` |
| `{{VERIFICATION_COMMANDS}}` | Scoped commands only (per `ENGINEERING_QUALITY_GATE.md` §8) | Task doc `Done when` |
| `{{REFERENCE_DOCS_LINE}}` | One short line or delete (see skill's Additional Reference Docs) | Skill routing table |
| `{{DATE}}` / `{{MODEL_NAME}}` | `YYYY-MM-DD` / exact `model`+`thinking_level` label, e.g. `Helium/Medium` | Coordinator |
| `{{CLARIFICATIONS}}` | Numbered Q→A pairs from clarifier (A rerun, B/D1 when Step 2 ran) | Clarifier reply |
| `{{QUESTIONS}}` | Executor's numbered questions verbatim (C only) | Executor `final_result` |
| `{{MODIFIED_FILES}}` | Prior runs' relative paths, union (B/D1) | Executor `final_result` |
| `{{VERIFICATION_SUMMARY}}` | Executor's `VERIFICATION` block verbatim (D1/D2) | Executor `final_result` |
| `{{REVIEW_ISSUES}}` | Open `[ISS-N][SEVERITY] … \| Pass when: …` lines verbatim (B) | Reviewer reply |
| `{{OPEN_ISSUES}}` / `{{FIX_NOTES}}` / `{{FIX_MODIFIED_FILES}}` | Previous review issues / fix `NOTES` / files touched in latest fix (D2) | Coordinator tracking |
| `{{SNAPSHOT_REV}}` / `{{FIX_ITERATION}}` / `{{REVIEW_ITERATION}}` | Pre-fix `git stash create` rev / counters (B/D2) | Coordinator shell/counters |

**`{{REFERENCE_DOCS_LINE}}` quick pick** (code tasks, default; paths only, never contents):
`Docs if needed: docs/ENGINEERING_QUALITY_GATE.md §2/§8 only.` Append
`docs/REVERSE_ENGINEERING_WORKFLOW.md` only for RE tasks and keep the `[OPTIONAL: RE]` block.

---

## Template A — Implement

```text
@Gemini Local Workspace

TASK: {{TASK_ID}} — {{TASK_TITLE}} | Branch: `{{BRANCH}}` | Project: D:\Games\Volam\RustClient
SCOPE: {{SCOPE}}

READ FIRST (batch in parallel; grep/targeted search before reading; cited sections only — do not open AGENTS.md or other docs):
1. `{{TASK_FILE}}` — authoritative spec; follow its Steps literally, in order.
2. `{{RELEVANT_FILES}}`
3. Evidence (cited sections only): {{EVIDENCE_FILES}}
{{REFERENCE_DOCS_LINE}}

[OPTIONAL: CLARIFICATIONS — keep only on rerun after NEEDS_CLARIFICATION]
CLARIFICATIONS (binding — part of the ticket):
{{CLARIFICATIONS}}
[/OPTIONAL]

[OPTIONAL: RE — keep only for binary-verification tasks]
RE: use REA MCP ("rea"); canonical binary `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` only (SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`); prefer `search_strings`/`read_bytes`/`inspect_with_objdump`, then Ghidra tools; cite VA+SHA-256; append findings as dated `## Addendum ({{DATE}})` in the cited evidence file, never in the task doc.
[/OPTIONAL]

RULES:
1. Work autonomously to completion. Execute ONLY this ticket; honor its "Do NOT touch" list and STOP conditions; never refactor untouched code or invent semantics.
2. Boundary: strictly inside D:\Games\Volam\RustClient. NEVER access/cite anything under D:\Games\Volam\Dev2021\ (unrelated). Allowed external reads (ticket/RE only): D:\Games\Volam\Client-2021-Offline-Original, C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe.
3. STOP with `STATUS: NEEDS_CLARIFICATION` + precise `QUESTIONS:` (never guess) if a STOP condition triggers, an anchor mismatches, a dependency is unfinished, or behavior hinges on an ambiguity/open unknown.
4. Quality: every new `pub fn`/field has a real production caller; single source of truth (no duplicate synced state); seam tests assert observable values that fail if the code were deleted; English comments explain *why* only (1 line; cite `// See docs/evidence/<file>.md`); deferred work only as `// TODO({{FEATURE_ID}}-YY[-ZZ])`; update/delete comments your change makes wrong.
5. Shell/sweeps: PowerShell `;` chaining (never `&&`); `git grep -n`/`Select-String`. On an identifier/key/wiring fix: state the invariant, sweep the whole repo, fix every instance.
6. Verify ONCE after final edits (one batched PowerShell call; NEVER `--workspace`/`--all-targets`; add `cargo check -p <dependent>` only if a public API changed):
{{VERIFICATION_COMMANDS}}
7. Bookkeeping: append exactly 1 line to `## Log` in `{{TASK_FILE}}`: `- {{DATE}}: {{MODEL_NAME}} — <did; tests N passed; clippy/fmt clean>`. Do NOT tick "Done when", edit any INDEX/RE-FINDINGS, or run git add/commit/push/checkout/merge.

End with ONLY this block (no prose, no pasted logs):
STATUS: COMPLETED | NEEDS_CLARIFICATION | FAILED
MODIFIED_FILES:
- <relative path, or "None">
VERIFICATION:
- <command>: <PASS|FAIL> (<counts/1 line>)
QUESTIONS:
- <question, only if NEEDS_CLARIFICATION, else "None">
NOTES: <≤2 lines, or "None">
```

---

## Template B — Fix review issues

```text
@Gemini Local Workspace

TASK: Fix review issues for {{TASK_ID}} — {{TASK_TITLE}} (fix iteration {{FIX_ITERATION}} of 3) | Branch: `{{BRANCH}}`
Ticket: `{{TASK_FILE}}` | Evidence (cited sections only): {{EVIDENCE_FILES}} | Previously modified: {{MODIFIED_FILES}}
{{REFERENCE_DOCS_LINE}}

[OPTIONAL: CLARIFICATIONS — keep only if clarification ran for this sub-task]
CLARIFICATIONS (binding):
{{CLARIFICATIONS}}
[/OPTIONAL]

FIX THESE ISSUES ONLY (highest severity first):
{{REVIEW_ISSUES}}

RULES:
1. Work autonomously. Inspect ONLY the files/lines cited above (`git diff -- <files>` scoped); do not re-read the whole ticket/diff. Fix only the listed issues; honor "Do NOT touch". If an issue contradicts the ticket or needs guessing, return `STATUS: NEEDS_CLARIFICATION` for it instead of fixing.
2. Boundary: strictly inside D:\Games\Volam\RustClient; NEVER access/cite D:\Games\Volam\Dev2021\. External reads only as the ticket allows.
3. Invariant sweep: for identifier/key/wiring bugs, state the invariant, `git grep -n` the whole repo, fix every instance — not just the reported line.
4. Tests/comments: each fix needs a test that fails without it; never weaken/delete assertions; English comments *why* only (1 line; `// TODO({{FEATURE_ID}}-YY[-ZZ])` for tracked debt).
5. Verify ONCE after final edits (scoped only; NEVER `--workspace`):
{{VERIFICATION_COMMANDS}}
6. Bookkeeping: append 1 line to `## Log` in `{{TASK_FILE}}` (`- {{DATE}}: {{MODEL_NAME}} — fix {{FIX_ITERATION}}: <issues fixed>; tests N passed`; replace your oldest own line if Log has 5). Do NOT tick boxes, edit indexes, or run git commits.

End with ONLY this block:
STATUS: COMPLETED | NEEDS_CLARIFICATION | FAILED
MODIFIED_FILES:
- <relative path, or "None">
VERIFICATION:
- <command>: <PASS|FAIL> (<counts/1 line>)
QUESTIONS:
- <question, only if NEEDS_CLARIFICATION, else "None">
NOTES:
- [ISS-1]: FIXED | NOT FIXED (<reason>)   # one line per review issue
```

---

## Template C — Clarifier (read-only)

```text
@Gemini Local Workspace

ROLE: Read-only Requirement Clarifier for {{TASK_ID}} — {{TASK_TITLE}}. Do NOT edit files.
INPUTS (read only these, batch in parallel; cited evidence sections only):
- `{{TASK_FILE}}` | Feature doc: {{FEATURE_DOC}} | Evidence: {{EVIDENCE_FILES}}

QUESTIONS TO ANSWER:
{{QUESTIONS}}

RULES: Ground every answer in the ticket, feature doc, cited evidence, or live code in D:\Games\Volam\RustClient — never guess. Boundary: strictly inside D:\Games\Volam\RustClient; NEVER access/cite D:\Games\Volam\Dev2021\. If a question is not unambiguously answerable, mark it UNANSWERABLE and name the exact user decision needed. Each answer ≤3 sentences with a file/section citation.

End with ONLY this block:
STATUS: ANSWERED | PARTIAL | UNANSWERABLE
CLARIFICATIONS:
1. Q: <question>
   A: <concise grounded answer> (Source: <path>:<section|line>)   # or: A: UNANSWERABLE (<missing decision>)
```

---

## Template D1 — Full Review (i = 1, read-only)

```text
@Gemini Local Workspace

ROLE: Read-only Pre-Commit Reviewer for {{TASK_ID}} — {{TASK_TITLE}} (Full Review). Do NOT edit files or run mutating git commands.
INPUTS:
- Ticket (sole checklist): `{{TASK_FILE}}`
- Modified files: {{MODIFIED_FILES}}
- Executor verification (trust it; see restraint below):
{{VERIFICATION_SUMMARY}}

[OPTIONAL: CLARIFICATIONS — keep only if clarification ran]
CLARIFICATIONS (binding — part of the spec):
{{CLARIFICATIONS}}
[/OPTIONAL]

PROTOCOL (`docs/03_REVIEW_PROCESS.md` §2, pre-commit): review against `{{TASK_FILE}}` (+ CLARIFICATIONS) ONLY — do not re-audit evidence, binaries, feature docs, or ENGINEERING_QUALITY_GATE.md. Boundary: strictly inside D:\Games\Volam\RustClient; NEVER D:\Games\Volam\Dev2021\.
Inspect ONLY `git diff -- <modified-files>` and those files. Check: (1) every Step implemented in order incl. named production callers/wiring; (2) "Do NOT touch" respected, no out-of-scope refactor, no fake/weakened tests; (3) every "Done when" box satisfied and `## Log` accurate (boxes stay unticked — Coordinator ticks).
VERIFICATION RESTRAINT: do NOT re-run the suite (never `--workspace`). Run at most ONE targeted test only on concrete suspicion of a fake/missing assertion.

SEVERITY GATING: `STATUS: CHANGES_REQUESTED` only for CRITICAL/HIGH/MEDIUM defects. LOW/doc nits only ⇒ `STATUS: APPROVED` + `ADVISORY_NOTES`. Give each blocking issue a stable `[ISS-N]`, exact `<path>:<line>`, severity, and concrete `Pass when:`.

End with ONLY this block:
STATUS: APPROVED | CHANGES_REQUESTED
MAX_SEVERITY: CRITICAL | HIGH | MEDIUM | LOW | NONE
ISSUES:
- [ISS-1][CRITICAL|HIGH|MEDIUM] <path>:<line> — <defect> | Pass when: <criterion>   # "None" if APPROVED
ADVISORY_NOTES:
- <LOW note or "None">
```

---

## Template D2 — Delta Re-Review (i >= 2, read-only)

```text
@Gemini Local Workspace

ROLE: Read-only Delta Re-Reviewer for {{TASK_ID}} — {{TASK_TITLE}} (Review {{REVIEW_ITERATION}}, after Fix {{FIX_ITERATION}} of 3). Do NOT edit files.
Scope: delta only — `git diff {{SNAPSHOT_REV}} -- {{FIX_MODIFIED_FILES}}`. Do NOT re-read the whole ticket or full diff; open `{{TASK_FILE}}` only if an issue disputes the spec. Boundary: D:\Games\Volam\RustClient only; NEVER D:\Games\Volam\Dev2021\.

OPEN ISSUES FROM PREVIOUS REVIEW:
{{OPEN_ISSUES}}
FIX REPORT:
{{FIX_NOTES}}
LATEST VERIFICATION (trust unless a fix looks suspicious; never re-run suite/`--workspace`):
{{VERIFICATION_SUMMARY}}

Verify ONLY: (a) each ISS-* against its `Pass when:` (judge `NOT FIXED` reasons against `{{TASK_FILE}}`); (b) no new CRITICAL/HIGH regression or "Do NOT touch" violation inside the delta. Anti-nitpick lock: no new LOW/MEDIUM issues on untouched code; new issues only for CRITICAL/HIGH regressions in this delta.

End with ONLY this block:
STATUS: APPROVED | CHANGES_REQUESTED
MAX_SEVERITY: CRITICAL | HIGH | MEDIUM | LOW | NONE
ISSUE_VERDICTS:
- [ISS-1]: RESOLVED | STILL_OPEN (<reason>)
ISSUES:
- [ISS-<id>][CRITICAL|HIGH|MEDIUM] <path>:<line> — <still-open/new regression> | Pass when: <criterion>   # "None" if APPROVED
ADVISORY_NOTES:
- <note or "None">
```
