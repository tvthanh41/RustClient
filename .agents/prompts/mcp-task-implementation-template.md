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
5. Submit with `wait: false`, `strict_model: true`, `close_tab_on_complete: true`, and the model
   from the task's `Complexity` line:

   | Task `Complexity` | Model |
   | :--- | :--- |
   | `[Complexity: Medium]` | `<Hydrogen>` |
   | `[Complexity: High]` | `<Neon>` |
   | contains `do not assign to Hydrogen` | `<Neon>` |
   | Fix run with `MAX_SEVERITY` HIGH/CRITICAL | escalate one level: Hydrogen → Neon → Carbon (or stay Neon) |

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
| `{{ACCEPTANCE_CRITERIA}}` | Usually `every box in the task's "Done when" section`; add 1–3 key concrete values if useful | Task doc `Done when` |
| `{{VERIFICATION_COMMANDS}}` | The scoped commands from `Done when` (crate `--lib`, each `--test <target>`, scoped clippy, `cargo fmt -p`) | Task doc `Done when` |
| `{{REFERENCE_DOCS}}` | The reference-doc sentence built per the skill's **Additional Reference Docs** table (see below), or delete the line | `auto-task-runner-v2/SKILL.md` |
| `{{DATE}}` | Today, `YYYY-MM-DD` (for the Log line) | — |
| `{{CLARIFICATIONS}}` | Template A rerun only: numbered Q→A pairs from the clarifier | Clarifier reply |
| `{{REVIEW_ISSUES}}` | Template B only: itemized issues with `[SEVERITY]` tags, verbatim from the reviewer | Reviewer reply |
| `{{MODIFIED_FILES}}` | Template B only: `MODIFIED_FILES` from the previous executor run | Previous `final_result` |
| `{{FIX_ITERATION}}` | Template B only: `1`, `2`, or `3` (max 3) | Your counter |

**`{{REFERENCE_DOCS}}` quick picks** (paths + descriptions only, never pasted contents):

- Any task touching code/tests (default):
  `Additional reference docs (read only the sections you need): docs/ENGINEERING_QUALITY_GATE.md — Definition of Done (5 questions), wiring proof, invariant scanning, single source of truth, forbidden fake-test patterns, seam bugs, and §8 scoped verification policy.`
- Task also needs RE (tag `[RE — …]`, mentions VAs/`z_unpacked.exe`/Ghidra/Frida): append
  `; docs/REVERSE_ENGINEERING_WORKFLOW.md — Mandatory RE protocol: binary inventory, canonical z_unpacked.exe, packing-evidence rules, multi-encoding (ASCII/UTF-16LE/GBK) scans, and the negative-result rule (never conclude "does not exist" without it).`
  and keep the `[OPTIONAL: RE]` block.

---

## Template A — Implement

```text
@Gemini Local Workspace In project folder D:\Games\Volam\RustClient, implement sub-task {{TASK_ID}}: {{TASK_TITLE}}.

CONTEXT (you will not get this from anywhere else):
- Rust rebuild of the legacy Kingsoft "Vo Lam Truyen Ky 2" (JX2) game client; Cargo workspace under crates/.
- Work on branch {{BRANCH}} (already checked out). Never switch branches, never work on main.
- Scope: {{SCOPE}}

READ FIRST:
1. {{TASK_FILE}} — the ticket. It is the spec: follow its Steps literally and in order.
2. docs/02_TASK_EXECUTION_FRAMEWORK.md §2 — worker rules.
3. Evidence the ticket relies on (read only the cited sections): {{EVIDENCE_FILES}}
Relevant files: {{RELEVANT_FILES}}
{{REFERENCE_DOCS}}

[OPTIONAL: CLARIFICATIONS — keep only when rerunning after NEEDS_CLARIFICATION]
Clarifications already answered from the project specifications (treat as part of the ticket):
{{CLARIFICATIONS}}
[/OPTIONAL]

[OPTIONAL: RE — keep only for tasks that need binary verification]
Reverse engineering: use the REA MCP server ("rea"). Canonical binary: C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe (19,681,280 bytes, SHA-256 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e) — never another copy. `open_binary`, verify SHA-256 via `binary_session`, prefer instant tools (`inspect_with_objdump`, `search_strings`, `read_bytes`, `execute_rizin_command`), then Ghidra-backed `analyze_function` / `procedure_pseudo_code` / `xrefs` (never cancel an in-flight Ghidra call). Cite VA + SHA-256. New findings go into docs/evidence/ as a dated "## Addendum ({{DATE}})" on the cited evidence file — never inside the task document, never rewriting original text.
[/OPTIONAL]

WORKER RULES (mandatory, these replace the project's agent rules file you cannot see):
1. Execute the ticket, only the ticket. Do not invent semantics, refactor untouched code, or change wire/struct layouts outside the spec. Honor the ticket's "Do NOT touch" list.
2. STOP conditions: if any STOP condition in the ticket triggers, a literal snippet does not match the code at its anchor symbol, the ticket depends on an unfinished task, or a needed behavior is an open unknown (U-n) or ambiguous — stop without guessing and return STATUS: NEEDS_CLARIFICATION with precise questions. Guessing is the one unforgivable error.
3. Definition of Done (answer with evidence, not prose): every new pub fn/field has a real production caller (not only tests); tests sit at the seam they claim to cover and assert observable values (no assertion that would still pass if the implementation were deleted); no field/state is written but never read; doc comments match behavior.
4. Fixing an identifier/key/wiring bug: state the invariant, search the whole repo for every instance (use `git grep -n` or PowerShell `Select-String`; `rg` may be unavailable), and fix all of them.
5. Single source of truth: never store the same data in two places synced by hand.
6. Code comments explain only the *why*, one line by default; cite legacy quirks as `// See docs/evidence/<file>.md`; no task narratives (`// Added in Task-…`), no commented-out code; deferred work only as `// TODO({{FEATURE_ID}}-YY[-ZZ])` with a tracked task. Update or delete nearby comments your change makes wrong. All comments and docs in English.
7. Tests for a subject go in that subject's test file; if it already exceeds ~1,500 lines, use the new file the ticket names.
8. Scoped verification only — run, fresh, every command the ticket's "Done when" lists:
{{VERIFICATION_COMMANDS}}
   Also add `cargo check -p <dependent>` (and its affected --test targets) if you changed a public API. Do NOT run `cargo test --workspace` or `cargo clippy --workspace --all-targets`.
9. Acceptance criteria: {{ACCEPTANCE_CRITERIA}}
10. Bookkeeping: append exactly one line to the ticket's "## Log" section: `- {{DATE}}: <your model name> — <what you did; tests N passed; clippy/fmt clean>` (max 5 Log lines; no commit hash, the Coordinator commits). Do NOT tick "Done when" boxes, do NOT edit any INDEX.md or MASTER_TASK_INDEX.md, do NOT edit docs/tasks/FEAT-*/RE-FINDINGS.md, and do NOT run git add/commit/push/checkout/merge.

If any requirement is ambiguous or missing, stop and return STATUS: NEEDS_CLARIFICATION. Otherwise complete the changes and return STATUS: COMPLETED.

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
@Gemini Local Workspace In project folder D:\Games\Volam\RustClient, fix the review issues for sub-task {{TASK_ID}}: {{TASK_TITLE}} (fix iteration {{FIX_ITERATION}} of 3).

CONTEXT (you will not get this from anywhere else):
- Rust rebuild of the legacy Kingsoft "Vo Lam Truyen Ky 2" (JX2) game client; Cargo workspace under crates/.
- Work on branch {{BRANCH}} (already checked out). The previous implementation is uncommitted in the working tree; inspect it with `git diff` and `git status`.
- Ticket (the spec): {{TASK_FILE}}. Evidence it relies on: {{EVIDENCE_FILES}}
- Files modified by the previous run: {{MODIFIED_FILES}}
{{REFERENCE_DOCS}}

REVIEW ISSUES TO FIX (all of them, highest severity first):
{{REVIEW_ISSUES}}

RULES (mandatory):
1. Fix exactly the listed issues within the ticket's scope; honor its "Do NOT touch" list and STOP conditions. If an issue contradicts the ticket or its evidence, or cannot be fixed without guessing, do not fix it — return STATUS: NEEDS_CLARIFICATION and explain.
2. For each issue that is an identifier/key/wiring/invariant bug: state the invariant, search the whole repo (`git grep -n` or `Select-String`; `rg` may be unavailable), and fix every instance, not only the reported line.
3. Tests must assert observable values at the seam the issue lives on; a fixed bug needs a test that fails without the fix. Never weaken or delete an existing assertion to make it pass.
4. Code comments: *why* only, one line, English; update or delete comments your fix makes wrong; deferred work only as `// TODO({{FEATURE_ID}}-YY[-ZZ])`.
5. Re-run scoped verification only, fresh:
{{VERIFICATION_COMMANDS}}
   plus any sibling/downstream target touched by the fixes (`cargo check -p <dependent>` if a public API changed). Do NOT run `cargo test --workspace` or `cargo clippy --workspace --all-targets`.
6. Bookkeeping: append one line to the ticket's "## Log": `- {{DATE}}: <your model name> — fix iteration {{FIX_ITERATION}}: <issues fixed>; tests N passed` (if the Log already has 5 lines, replace the oldest of your own lines instead). Do NOT tick "Done when" boxes, edit any INDEX.md, or run git add/commit/push/checkout/merge.

End your final response with this exact structured block:
STATUS: COMPLETED | NEEDS_CLARIFICATION | FAILED
MODIFIED_FILES:
- <relative path from D:\Games\Volam\RustClient, or "None">
VERIFICATION:
- <command run>: <PASS | FAIL> (<short 1-line summary, e.g. "42 passed, 0 failed">)
QUESTIONS:
- <question 1 (only if STATUS: NEEDS_CLARIFICATION, otherwise "None")>
NOTES: <one line per review issue: "<issue id/summary>: FIXED | NOT FIXED (<reason>)">
```
