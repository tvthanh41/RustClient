# MCP Prompt Template — Implement a Task (and Fix Review Issues)

Template for `gemini-web-bridge` `submit_task` prompts that implement **one** approved
task document (`docs/tasks/FEAT-XX/Task-XX-YY[-ZZ].md`). The MCP workspace agent does
not load `AGENTS.md`, rules, or skills, so the prompt carries the worker rules itself.

The prompt follows the executor contract of `.agents/skills/auto-task-runner-v2/SKILL.md`:
the executor implements, verifies, and writes one `Log` line; the **Coordinator** (you)
does the review, ticks `Done when`, updates `INDEX.md`/`MASTER_TASK_INDEX.md`, and commits.

## How to use

1. Pick the template: **A — Implement** (first run, or rerun after clarification) or
   **B — Fix review issues** (after a reviewer returned `CHANGES_REQUESTED`).
2. Replace every `{{PLACEHOLDER}}` using the **Placeholder guide**.
3. Keep or delete the `[OPTIONAL: …]` blocks (delete the markers too).
4. Check that no `{{` or `[OPTIONAL` is left in the prompt.
5. Submit with `wait: false`, `strict_model: true`, `close_tab_on_complete: true`, and `<Neon>` (per `auto-task-runner-v2/SKILL.md`, every MCP executor run uses `<Neon>` regardless of the task's `Complexity` field or review severity; never use Hydrogen or Carbon).

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{TASK_ID}}` | e.g. `TASK-17-06` | Task doc title |
| `{{TASK_TITLE}}` | Task title, e.g. `Render KUiTeamOverview vitals bars, tooltips, and HUD clicks` | Task doc title |
| `{{TASK_FILE}}` | e.g. `docs/tasks/FEAT-17/Task-17-06.md` | Feature `INDEX.md` |
| `{{FEATURE_ID}}` | e.g. `FEAT-17` | Task doc header |
| `{{BRANCH}}` | Branch named in the task header, e.g. `feat/FEAT-17-chat-and-social` | Task doc `Branch:` line |
| `{{SCOPE}}` | 1–2 lines: what changes and where (copy/condense the task's `Goal`) | Task doc `Goal` |
| `{{EVIDENCE_FILES}}` | `docs/evidence/<file>.md §…` exactly as listed in the task's `Evidence:` line, or `None` | Task doc header |
| `{{RELEVANT_FILES}}` | Production + test files the task's Steps name (paths only) | Task doc `Steps` / `Files` |
| `{{VERIFICATION_COMMANDS}}` | Bullet list (`- \`cmd\``) of scoped commands & sweep checks from `Done when` (crate `--lib`, each `--test <target>`, scoped clippy, `cargo fmt -p`, downstream `cargo check`, grep sweeps) | Task doc `Done when` |
| `{{REFERENCE_DOCS}}` | The reference-doc sentence built per the skill's **Additional Reference Docs** table (see below), or delete the line | `auto-task-runner-v2/SKILL.md` |
| `{{DATE}}` | Today, `YYYY-MM-DD` (for the Log line) | — |
| `{{MODEL_NAME}}` | Exact MCP model name assigned to this run (e.g. `4 Neon`) | Phase 0 model resolution |
| `{{CLARIFICATIONS}}` | Template A rerun & Template B (when Step 2 ran): numbered Q→A pairs from the clarifier | Clarifier reply |
| `{{REVIEW_ISSUES}}` | Template B only: itemized issues with `[ISS-N][SEVERITY]` tags and `Pass when:` criteria, verbatim from the reviewer | Reviewer reply |
| `{{MODIFIED_FILES}}` | Template B only: union of relative file paths modified by previous executor runs on this sub-task | Coordinator tracking |
| `{{FIX_ITERATION}}` | Template B only: `1`, `2`, or `3` (max 3) | Your counter |

**`{{REFERENCE_DOCS}}` quick picks** (paths + descriptions only, never pasted contents):

- Any task touching code/tests (default):
  `Additional reference docs (read only the sections you need): docs/ENGINEERING_QUALITY_GATE.md — Definition of Done (5 questions), wiring proof, invariant scanning, single source of truth, forbidden fake-test patterns, seam bugs, and §8 scoped verification policy (consult only if a rule in EXECUTION RULES #5 is ambiguous or for seam-test patterns).`
- Task also needs RE (tag `[RE — …]`, mentions VAs/`z_unpacked.exe`/Ghidra/Frida): append
  `; docs/REVERSE_ENGINEERING_WORKFLOW.md — Mandatory RE protocol: binary inventory, canonical z_unpacked.exe, packing-evidence rules, multi-encoding (ASCII/UTF-16LE/GBK) scans, and the negative-result rule (never conclude "does not exist" without it).`
  and keep the `[OPTIONAL: RE]` block.

---

## Template A — Implement

```text
@Gemini Local Workspace

TARGET:
- Project: D:\Games\Volam\RustClient (call `set_workspace` once first, or pass `workspace_path: "D:\\Games\\Volam\\RustClient"` on tool calls)
- Branch: `{{BRANCH}}` (verify via `git branch --show-current`; never switch branches or touch `main`)
- Task: {{TASK_ID}} — {{TASK_TITLE}}

CONTEXT:
- Rust rebuild of the legacy Kingsoft "Vo Lam Truyen Ky 2" (JX2) game client; Cargo workspace under `crates/`.
- Scope: {{SCOPE}}

READ FIRST (batch reads in parallel):
1. `{{TASK_FILE}}` — authoritative spec; follow its Steps literally and in order.
2. Evidence (read ONLY the cited sections): {{EVIDENCE_FILES}}
3. Relevant files: {{RELEVANT_FILES}}
{{REFERENCE_DOCS}}

[OPTIONAL: CLARIFICATIONS — keep only when rerunning after NEEDS_CLARIFICATION]
CLARIFICATIONS (answered from project specs — treat as part of the ticket):
{{CLARIFICATIONS}}
[/OPTIONAL]

[OPTIONAL: RE — keep only for tasks that need binary verification]
REVERSE ENGINEERING:
- Use the REA MCP server ("rea"). Canonical binary: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (19,681,280 bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) — never another copy.
- `open_binary`, verify SHA-256 via `binary_session`, prefer instant tools (`inspect_with_objdump`, `search_strings`, `read_bytes`, `execute_rizin_command`), then Ghidra-backed `analyze_function` / `procedure_pseudo_code` / `xrefs` (never cancel an in-flight Ghidra call).
- Cite VA + SHA-256. Append new findings as a dated `## Addendum ({{DATE}})` on the cited `docs/evidence/` file — never inside the task doc, never rewriting original text.
[/OPTIONAL]

EXECUTION RULES (mandatory — these replace the project's agent rules file you cannot see):
1. Run autonomously to completion — do not pause for confirmation unless a STOP condition triggers.
2. Execute ONLY this ticket. Honor its "Do NOT touch" list. Never invent semantics, refactor untouched code, or alter wire/struct layouts outside the spec.
3. Workspace & path boundary: work strictly inside D:\Games\Volam\RustClient. Do NOT access, read, search, run commands against, or cite unrelated external directories (in particular, NEVER access D:\Games\Volam\Dev2021\Client2021 or anything under D:\Games\Volam\Dev2021\ — that folder is unrelated to this repository). The ONLY allowed external read-only references (strictly when required by the ticket/tests or RE block) are the canonical client directory D:\Games\Volam\Client-2021-Offline-Original and the canonical unpacked binary C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe.
4. STOP & return `STATUS: NEEDS_CLARIFICATION` with precise questions (never guess) if: any ticket STOP condition triggers, an anchor snippet doesn't match the code, a dependency task is unfinished, or behavior depends on an open unknown (`U-n`) or ambiguity.
5. Quality bar: every new `pub fn`/field has a real production caller (not only tests); no write-only state; no duplicate synced state (single source of truth); seam tests assert real observable values (no assertion that would still pass if the implementation were deleted) and go in the subject's test file (or the new file the ticket names if it exceeds ~1,500 lines); English comments explain *why* only (1 line default; cite legacy quirks as `// See docs/evidence/<file>.md`; no task narratives or commented-out code; deferred work only as `// TODO({{FEATURE_ID}}-YY[-ZZ])` with a tracked task; update/delete nearby comments your change makes wrong).
6. Windows shell & invariant sweep: use PowerShell `;` (not `&&`) and `git grep -n` or `Select-String` (`rg` may be unavailable). When fixing an identifier/key/wiring bug, state the invariant, search the whole repo, and fix every instance.
7. Scoped verification (satisfy every box in `{{TASK_FILE}}`'s "Done when" section; run fresh after final edits; NEVER run `--workspace` or `--all-targets`):
{{VERIFICATION_COMMANDS}}
   - Add `cargo check -p <dependent>` (and affected `--test` targets) if you changed a public API.
8. Bookkeeping: append exactly 1 line to `## Log` in `{{TASK_FILE}}`:
   `- {{DATE}}: {{MODEL_NAME}} — <what you did; tests N passed; clippy/fmt clean>` (max 5 Log lines; no commit hash, the Coordinator commits).
   Do NOT tick "Done when" boxes, edit `INDEX.md`/`MASTER_TASK_INDEX.md`/`docs/tasks/FEAT-*/RE-FINDINGS.md`, or run `git add/commit/push/checkout/merge`.

End your final response with this exact structured block:
STATUS: COMPLETED | NEEDS_CLARIFICATION | FAILED
MODIFIED_FILES:
- <relative path from D:\Games\Volam\RustClient, or "None">
VERIFICATION:
- <command run>: <PASS | FAIL> (<short 1-line summary, e.g. "42 passed, 0 failed">)
QUESTIONS:
- <question 1 (only if STATUS: NEEDS_CLARIFICATION, otherwise "None")>
NOTES: <1-2 line summary, including any "Do NOT touch" issues you noticed but left alone, or "None">
```

---

## Template B — Fix review issues

```text
@Gemini Local Workspace

TARGET:
- Project: D:\Games\Volam\RustClient (call `set_workspace` once first, or pass `workspace_path: "D:\\Games\\Volam\\RustClient"` on tool calls)
- Branch: `{{BRANCH}}` (verify via `git branch --show-current`; never switch branches or touch `main`)
- Task: Fix review issues for {{TASK_ID}} — {{TASK_TITLE}} (fix iteration {{FIX_ITERATION}} of 3)

CONTEXT:
- Rust rebuild of the legacy Kingsoft "Vo Lam Truyen Ky 2" (JX2) game client; Cargo workspace under `crates/`.
- Previous implementation is uncommitted in the working tree; inspect ONLY the affected files/lines cited in REVIEW ISSUES (e.g., `git diff -- <affected_files>`) — do not dump the full `git diff` unless needed.
- Ticket (spec): `{{TASK_FILE}}` | Evidence: {{EVIDENCE_FILES}}
- Files modified by previous runs: {{MODIFIED_FILES}}
{{REFERENCE_DOCS}}

[OPTIONAL: CLARIFICATIONS — keep only if Step 2 ran for this sub-task]
CLARIFICATIONS (binding decisions from Step 2 — treat as part of the ticket):
{{CLARIFICATIONS}}
[/OPTIONAL]

REVIEW ISSUES TO FIX (all of them, highest severity first):
{{REVIEW_ISSUES}}

EXECUTION RULES (mandatory):
1. Run autonomously to completion — do not pause for confirmation unless a STOP condition triggers.
2. Fix ONLY the listed issues within the ticket's scope; honor its "Do NOT touch" list and STOP conditions. If an issue contradicts the ticket/evidence or requires guessing, do not fix it — return `STATUS: NEEDS_CLARIFICATION` and explain.
3. Workspace & path boundary: work strictly inside D:\Games\Volam\RustClient. Do NOT access, read, search, run commands against, or cite unrelated external directories (in particular, NEVER access D:\Games\Volam\Dev2021\Client2021 or anything under D:\Games\Volam\Dev2021\ — that folder is unrelated to this repository). The ONLY allowed external read-only references (strictly when required by the ticket/tests or RE block) are the canonical client directory D:\Games\Volam\Client-2021-Offline-Original and the canonical unpacked binary C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe.
4. Windows shell & invariant sweep: use PowerShell `;` (not `&&`) and `git grep -n` or `Select-String` (`rg` may be unavailable). For any identifier/key/wiring/invariant bug, state the invariant, search the whole repo, and fix every instance — not only the reported line.
5. Tests & comments: assert observable values at the seam the issue lives on; every fixed bug needs a test that fails without the fix (never weaken or delete an existing assertion to make it pass). English comments explain *why* only (1 line; update/delete comments your fix makes wrong; deferred work only as `// TODO({{FEATURE_ID}}-YY[-ZZ])`).
6. Scoped verification (re-run fresh after final edits; NEVER run `--workspace` or `--all-targets`):
{{VERIFICATION_COMMANDS}}
   - Add any sibling/downstream target touched by the fixes (`cargo check -p <dependent>` if a public API changed).
7. Bookkeeping: append 1 line to `## Log` in `{{TASK_FILE}}`:
   `- {{DATE}}: {{MODEL_NAME}} — fix iteration {{FIX_ITERATION}}: <issues fixed>; tests N passed` (if Log already has 5 lines, replace the oldest of your own lines instead).
   Do NOT tick "Done when" boxes, edit `INDEX.md`/`MASTER_TASK_INDEX.md`/`docs/tasks/FEAT-*/RE-FINDINGS.md`, or run `git add/commit/push/checkout/merge`.

End your final response with this exact structured block:
STATUS: COMPLETED | NEEDS_CLARIFICATION | FAILED
MODIFIED_FILES:
- <relative path from D:\Games\Volam\RustClient, or "None">
VERIFICATION:
- <command run>: <PASS | FAIL> (<short 1-line summary, e.g. "42 passed, 0 failed">)
QUESTIONS:
- <question 1 (only if STATUS: NEEDS_CLARIFICATION, otherwise "None")>
NOTES: <one line per review issue: "[ISS-1]: FIXED | NOT FIXED (<reason>)">
```
