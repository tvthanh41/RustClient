# Swarm Template E — Follow-Up Repair Audit (`i > 0`)

Use for Step 3 follow-up audit after a Step 4 repair round. Render only the `text` block as the Swarm worker's `brief`.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{TARGET_IDS}}` | Current task ID(s) under audit | Coordinator state |
| `{{ROUND}}` | Repair round number (`1`, `2`, or `3`) | Coordinator state |
| `{{BRANCH}}` | Expected branch, e.g. `feat/FEAT-23-full-legacy-parity` | Phase 0 |
| `{{SUBMITTED_FINDINGS}}` | Verbatim open finding blocks (`F<n>`) submitted to Template C in this round | Coordinator open list |
| `{{EXECUTOR_FIXES}}` | Reconciled `FIXES` and `MODIFIED_FILES` / `CREATED_TASKS` / `REMOVED_FILES` from Template C | Step 4 output |
| `{{REPAIR_DIFF_SUMMARY}}` | Repair-round diff (or changed file paths + hunks since the Step 4 pre-repair baseline) | Coordinator baseline comparison |
| `{{RELEVANT_SOURCES}}` | Exact `Rust/Tests` and `Upstream Tasks` paths tied to the open findings | `INSPECTED_SOURCES` |
| `{{AFFECTED_VERIFIED}}` | Previously verified finding IDs whose contracts the repair diff touched, or `None` | Coordinator verified list |

## Prompt

```text
You are the Follow-Up Diff Auditor (repair round {{ROUND}}) for `auto-task-doc-reviewer`.

TARGET:
- Task(s): {{TARGET_IDS}} (expected branch: `{{BRANCH}}`)
- Repair-round diff summary / changed files:
{{REPAIR_DIFF_SUMMARY}}
- Relevant live sources for verification:
{{RELEVANT_SOURCES}}
- Previously verified findings touched by this diff (regression check): {{AFFECTED_VERIFIED}}

ASSIGNED FINDINGS TO VERIFY (account for EVERY ID below):
{{SUBMITTED_FINDINGS}}

EXECUTOR REPORTED RESULTS (treat as unverified claims):
{{EXECUTOR_FIXES}}

STRICT READ BUDGET (follow-up scope ONLY):
1. Do NOT re-audit unrelated sections or re-read full process docs/indexes.
2. Start from each assigned `F<n>` (including any omitted or `OPEN` ID). Independently verify every numbered closure check in the current doc files AND against live `{{RELEVANT_SOURCES}}` (including expected locations with no diff hunk).
3. Inspect every changed hunk in the repair diff for new compile/visibility/`clippy --lib`/test-sequence/PAK regressions and confirm doc-only file scope (zero `.rs`, `Cargo.toml`, feature docs, or frozen RE docs).
4. Workspace boundary: strictly inside `D:\Games\Volam\RustClient` (plus read-only `D:\Games\Volam\Client-2021-Offline-Original` if a finding cites a PAK INI). NEVER access `D:\Games\Volam\Dev2021\`.

OWNERSHIP & DISPOSITION RULES:
- Fix unambiguous **Low** issues directly in allowed doc files (leave unstaged) and report under `LOW_FIXES`.
- Every assigned `F<n>` MUST appear **exactly once** across `FINDINGS` (still open) and `VERIFIED` (closed).
- For any finding remaining open, retain its exact `F<n>` ID and full numbered closure checks, naming the exact failed check number(s) and contradictory/missing text.
- Assign new IDs (continuing the `F<n>` sequence) ONLY to newly introduced regressions discovered in the repair diff, including exact `Source:` anchors.
- Return `STATUS: APPROVED` ONLY when every assigned ID is in `VERIFIED` and `FINDINGS` is `None`.

Reply to `@coordinator` with this exact structure (use `None` for empty lists):
STATUS: APPROVED | CHANGES_REQUESTED
LOW_FIXES:
- <path>#<anchor>: <issue> -> <applied edit> (verified: <check>)
VERIFIED:
- F<n>: <concise evidence confirming all numbered checks passed>
FINDINGS:
- [CRITICAL|HIGH|MEDIUM] F<n> — <path>#<heading or symbol>
  Source: <exact live file:symbol/signature, upstream task doc anchor, or PAK INI section/coords>
  Issue: <failed check number(s) + exact contradictory/missing text or new regression>
  Change: <exact edit or contract required>
  Checks:
  1. <path>#<heading or symbol> — <expected observable result>
```
