# Swarm Worker Prompt Templates — Clarifier, Full Review & Delta Re-Review

Single source of truth for `swarm` (`gemini-pro-orchestrator-neon`) worker briefs orchestrated by
`.agents/skills/auto-task-runner/SKILL.md` and `.agents/skills/auto-task-runner-v2/SKILL.md`.

Standardizing these briefs ensures:
- Consistent read-only boundaries (including the `Dev2021` path ban).
- Strict alignment with `docs/03_REVIEW_PROCESS.md` (review against the task doc only; no re-auditing evidence/Quality Gate).
- Machine-parseable `ISS-N` issue IDs that flow cleanly from **Template D1** -> **MCP Template B** -> **Template D2**.
- **Zero full re-reads on `i >= 2`:** Template D2 verifies only open `ISS-N` items and the incremental delta diff captured via a Git snapshot.

## How to use

1. Pick the template for the current step:
   - **Template C — Requirement Clarifier**: Step 2, triggered when the MCP executor returns `STATUS: NEEDS_CLARIFICATION`.
   - **Template D1 — Full Code Review (`i = 1`)**: Step 3, first review of a completed sub-task before commit.
   - **Template D2 — Delta Re-Review (`i >= 2`)**: Step 3, subsequent review after a Step 4 fix run (`i = 2, 3, 4`).
2. **Capture a Git snapshot before every Step 4 fix run** (so Template D2 inspects only the delta):
   ```powershell
   # If the working tree contains new untracked files from Step 1 / prior fix, intent-to-add them first:
   git add -N <untracked_files>
   $SNAPSHOT_REV = git stash create
   ```
   - `git stash create` creates a dangling commit object without modifying the working tree or `git stash list`.
   - After Step 4 completes, pass `{{SNAPSHOT_REV}}` (and optionally the scoped `{{FIX_MODIFIED_FILES}}`) to Template D2 so the reviewer runs `git diff {{SNAPSHOT_REV}}` instead of `git diff`.
3. **Stateful vs. Fresh Reviewer (`i >= 2`):**
   - **Preferred (Stateful):** Keep the `review-<n>` swarm worker alive after `CHANGES_REQUESTED`, and send **Template D2** as a follow-up message on the same worker (kill only on `STATUS: APPROVED` or after the 3rd failed fix attempt).
   - **Fallback (Fresh worker):** If you spawn a new `review-<n>-<i>` worker, send **Template D2** with the `[OPTIONAL: FRESH_WORKER_HEADER]` block kept.
4. Replace every `{{PLACEHOLDER}}` using the **Placeholder guide** below, remove unused `[OPTIONAL: ...]` blocks (and their markers), and verify no `{{` or `[OPTIONAL` remains.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{TASK_ID}}` | e.g. `TASK-17-06` | Task doc title |
| `{{TASK_TITLE}}` | Task title | Task doc title |
| `{{TASK_FILE}}` | e.g. `docs/tasks/FEAT-17/Task-17-06.md` | Feature `INDEX.md` |
| `{{FEATURE_DOC}}` | e.g. `docs/features/FEAT-17-chat-and-social.md` (or `None`) | Task doc header / `docs/features/` |
| `{{EVIDENCE_FILES}}` | `docs/evidence/<file>.md §…` from task header, or `None` | Task doc header |
| `{{QUESTIONS}}` | Numbered list of questions from the executor's `QUESTIONS` block | MCP `final_result` |
| `{{CLARIFICATIONS}}` | Numbered `Q -> A` pairs from Template C (only if Step 2 ran) | Clarifier reply |
| `{{MODIFIED_FILES}}` | Bulleted relative paths modified by the executor | MCP `final_result` |
| `{{VERIFICATION_SUMMARY}}` | Executor's `VERIFICATION` block verbatim | MCP `final_result` |
| `{{REVIEW_ITERATION}}` | Current review iteration (`2`, `3`, or `4`) | Coordinator counter `<i>` |
| `{{FIX_ITERATION}}` | Fix iteration just completed (`1`, `2`, or `3`) | Coordinator counter |
| `{{SNAPSHOT_REV}}` | Commit hash returned by `git stash create` before Step 4 | Coordinator shell |
| `{{FIX_MODIFIED_FILES}}` | Relative paths touched during the latest Step 4 fix run | Latest MCP `final_result` |
| `{{OPEN_ISSUES}}` | Verbatim `ISSUES` list (`[ISS-1]...`) from the previous review | Previous Reviewer reply |
| `{{FIX_NOTES}}` | Verbatim `NOTES` block (`FIXED \| NOT FIXED`) from the latest Step 4 run | Latest MCP `final_result` |

---

## Template C — Requirement Clarifier (Step 2)

```text
ROLE: Read-only Requirement Clarifier for {{TASK_ID}} — {{TASK_TITLE}}.

SCOPE & INPUTS:
- Task doc: `{{TASK_FILE}}`
- Feature doc: `{{FEATURE_DOC}}`
- Cited evidence (read ONLY cited sections): {{EVIDENCE_FILES}}

EXECUTOR QUESTIONS TO ANSWER:
{{QUESTIONS}}

RULES:
1. Strictly READ-ONLY: do NOT edit any files, create documents, or run mutating git commands.
2. Workspace & path boundary: work strictly inside `D:\Games\Volam\RustClient`. NEVER access, read, search, or cite `D:\Games\Volam\Dev2021\Client2021` or any path under `D:\Games\Volam\Dev2021\`. External read-only references are limited strictly to `D:\Games\Volam\Client-2021-Offline-Original` and `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` only when explicitly cited by the task/evidence.
3. Ground every answer strictly in the task doc, feature doc, cited evidence, or live code in `D:\Games\Volam\RustClient`. Never guess, extrapolate, or invent missing behavior.
4. If a question cannot be answered unambiguously from existing specs/code, mark it `UNANSWERABLE` and state the exact decision needed from the user.
5. Keep each answer concise (1–3 sentences) with exact file/section citations so the Coordinator can paste it verbatim into the executor's `CLARIFICATIONS` block.

Reply to @coordinator using ONLY this exact structured block:
STATUS: ANSWERED | PARTIAL | UNANSWERABLE
CLARIFICATIONS:
1. Q: <question 1>
   A: <concise grounded answer> (Source: <relative_path>:<section_or_line>)
   # If unanswerable, write instead:
   # A: UNANSWERABLE (<exact missing spec/decision>)
```

---

## Template D1 — Full Code Review (`i = 1`, Step 3)

```text
ROLE: Read-only Pre-Commit Code Reviewer for {{TASK_ID}} — {{TASK_TITLE}} (Review Iteration 1 — Full Review).

INPUTS:
- Task doc (sole authoritative checklist): `{{TASK_FILE}}`
- Modified files reported by executor:
{{MODIFIED_FILES}}
- Executor verification output:
{{VERIFICATION_SUMMARY}}

[OPTIONAL: CLARIFICATIONS — keep only if Step 2 ran for this sub-task]
CLARIFICATIONS (binding decisions from Step 2 — treat as part of the task spec):
{{CLARIFICATIONS}}
[/OPTIONAL]

REVIEW PROTOCOL (Pre-Commit Adaptation of `docs/03_REVIEW_PROCESS.md` §2):
1. Review against `{{TASK_FILE}}` (and `CLARIFICATIONS`, if present) ONLY. Do NOT re-audit `docs/evidence/`, legacy binaries, feature docs, or `docs/ENGINEERING_QUALITY_GATE.md` — the task doc was already hardened before execution.
2. Strictly READ-ONLY: do NOT modify source files, edit `Log` / `INDEX.md`, create remediation task files (`Task-XX-YY-ZZ.md`), or run mutating git commands. This is a pre-commit gate; return your verdict to `@coordinator`.
3. Workspace & path boundary: stay strictly inside `D:\Games\Volam\RustClient`. NEVER access or cite anything under `D:\Games\Volam\Dev2021\`.

WHAT TO CHECK (inspect `git diff` and the modified files):
1. Steps followed: `git diff` implements every step in `{{TASK_FILE}}` in order and matches specified behavior, including required production callers/wiring named in the task.
2. Guardrails & `Do NOT touch`: nothing in `Do NOT touch` was altered; no out-of-scope refactor slipped in; no fake/weakened tests (assertions verify real observable behavior).
3. `Done when` & `Log`: every `Done when` box is satisfied by the diff and `{{VERIFICATION_SUMMARY}}` (boxes stay unticked — Coordinator ticks them), and `## Log` has an accurate 1-line executor entry.

VERIFICATION RESTRAINT:
- Trust `{{VERIFICATION_SUMMARY}}` if the diff and tests are consistent. Do NOT re-run the full verification suite and NEVER run `cargo test --workspace`.
- Run a single targeted test (`cargo test -p <crate> --test <target> <filter>`) ONLY if you suspect a fake test, missing assertion, or mismatch with `Done when`.

SEVERITY GATING & ISSUE CONTRACT:
- Return `STATUS: CHANGES_REQUESTED` ONLY for `CRITICAL`, `HIGH`, or `MEDIUM` defects (bugs, broken wiring, missing `Steps`/`Done when`, `Do NOT touch` violations, fake/missing required tests).
- If the ONLY findings are `LOW` doc/comment/style nits that do not violate `Steps` or `Done when`, return `STATUS: APPROVED` and put them under `ADVISORY_NOTES` (do not trigger another MCP fix loop for trivial nits).
- Assign every blocking issue a stable sequential ID (`ISS-1`, `ISS-2`, ...), exact `<relative_path>:<line>`, severity, and a concrete `Pass when:` check so the fix run and Delta Re-Review can close it unambiguously.

Reply to @coordinator using ONLY this exact structured block:
STATUS: APPROVED | CHANGES_REQUESTED
MAX_SEVERITY: CRITICAL | HIGH | MEDIUM | LOW | NONE
ISSUES:
- [ISS-1][CRITICAL|HIGH|MEDIUM] <relative_path>:<line> — <concise defect description> | Pass when: <concrete verification criterion>
# (Write "None" if STATUS: APPROVED)
ADVISORY_NOTES:
- <optional non-blocking LOW/doc note, or "None">
```

---

## Template D2 — Delta Re-Review (`i >= 2`, Step 3 after Fix)

```text
[OPTIONAL: FRESH_WORKER_HEADER — keep ONLY if spawned as a new worker; delete if sent as a follow-up to an existing `review-<n>` worker]
ROLE: Read-only Targeted Delta Re-Reviewer for {{TASK_ID}} — {{TASK_TITLE}} (Review Iteration {{REVIEW_ITERATION}}, verifying Fix Iteration {{FIX_ITERATION}} of 3).
- Task doc (reference ONLY if an open issue disputes the spec): `{{TASK_FILE}}`
- Workspace boundary: stay strictly inside `D:\Games\Volam\RustClient`; NEVER access anything under `D:\Games\Volam\Dev2021\`.
[/OPTIONAL]

DELTA RE-REVIEW — Review Iteration {{REVIEW_ITERATION}} (after Fix Iteration {{FIX_ITERATION}} of 3):

OPEN ISSUES FROM PREVIOUS REVIEW (verify each one):
{{OPEN_ISSUES}}

EXECUTOR FIX REPORT (`NOTES`):
{{FIX_NOTES}}

FILES TOUCHED IN THIS FIX:
{{FIX_MODIFIED_FILES}}

DELTA DIFF COMMAND (inspect ONLY this incremental diff):
- Run `git diff {{SNAPSHOT_REV}} -- {{FIX_MODIFIED_FILES}}` (or `git diff {{SNAPSHOT_REV}}` if new files were added).

LATEST VERIFICATION OUTPUT:
{{VERIFICATION_SUMMARY}}

STRICT DELTA RULES (Token & Scope Discipline):
1. Do NOT re-read the entire task document, untouched files, or the full `git diff` from iteration 1. Inspect ONLY the delta diff from `{{SNAPSHOT_REV}}` and the exact lines around each `ISS-*`.
2. Strictly READ-ONLY: do NOT edit files or run mutating git commands.
3. Verify ONLY two things:
   (a) Closure of every `ISS-*` above against its `Pass when:` criterion (if the executor marked an item `NOT FIXED`, evaluate whether the reason is valid per `{{TASK_FILE}}`).
   (b) No new `CRITICAL` or `HIGH` regression or `Do NOT touch` violation introduced by the delta diff itself.
4. Anti-nitpick lock: do NOT raise new `LOW` or `MEDIUM` style/cleanup issues on code outside this delta diff. Only open a new issue (`ISS-<next>`) for a `CRITICAL` or `HIGH` regression introduced by this fix.
5. Verification restraint: trust `{{VERIFICATION_SUMMARY}}` unless a fix looks suspicious; never run `cargo test --workspace`.

Reply to @coordinator using ONLY this exact structured block:
STATUS: APPROVED | CHANGES_REQUESTED
MAX_SEVERITY: CRITICAL | HIGH | MEDIUM | LOW | NONE
ISSUE_VERDICTS:
- [ISS-1]: RESOLVED | STILL_OPEN (<concise reason if still open>)
ISSUES:
- [ISS-<id>][CRITICAL|HIGH|MEDIUM] <relative_path>:<line> — <still-open issue or new CRITICAL/HIGH regression> | Pass when: <concrete verification criterion>
# (Write "None" if STATUS: APPROVED)
ADVISORY_NOTES:
- <optional non-blocking note, or "None">
```
