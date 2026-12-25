# Swarm Template E (v2) — Follow-Up Repair Audit (`i > 0`)

Render only the `text` block after a repair. Pass the handoff file and repair diff by **file path** (never paste large diffs or full findings inline).

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{TARGET_IDS}}` | Current task ID(s) | Coordinator |
| `{{ROUND}}` | Completed repair number (1–3) | Coordinator |
| `{{BRANCH}}` | Expected branch | Phase 0 |
| `{{HANDOFF_FILE}}` | Path to `.agents/tmp/doc-review-v2/<TASK_ID>/06-audit-handoff.md` | Previous audit round |
| `{{REPAIR_DIFF_FILE}}` | Path to `.agents/tmp/doc-review-v2/<TASK_ID>/repair-diff-r<ROUND>.txt`, or `NO_CHANGES` | Step 4 |
| `{{SUBMITTED_IDS}}` | Comma-separated active IDs submitted to this repair (e.g. `F4`) | Ledger |
| `{{AFFECTED_VERIFIED}}` | Previously closed IDs whose doc anchor or dependency was touched by the diff, or `None` | Ledger |
| `{{EXECUTOR_FIXES}}` | Compact reconciled Template C rows for `{{SUBMITTED_IDS}}` ONLY | Step 4 |
| `{{NEXT_ID}}` | First unused `F<n>` across the task or batch | Ledger |
| `{{FINAL_CHECKS}}` | Shared acceptance checks | Skill § Shared acceptance checks |

## Prompt

```text
You are the delta follow-up auditor for {{TARGET_IDS}}, repair {{ROUND}}, expected branch `{{BRANCH}}`. Work only inside `D:\Games\Volam\RustClient` plus read-only `D:\Games\Volam\Client-2021-Offline-Original` when strictly required. Never access `D:\Games\Volam\Dev2021\`.

INPUTS (read by path — do NOT re-audit already-verified baseline):
- Audit handoff (verified baseline, facts cache, open findings, closed guards): `{{HANDOFF_FILE}}`
- Repair diff (relative to pre-repair snapshot): `{{REPAIR_DIFF_FILE}}`
- Submitted open IDs: {{SUBMITTED_IDS}}
- Closed IDs at risk from this diff: {{AFFECTED_VERIFIED}}
- Unverified executor claims (active IDs only):
{{EXECUTOR_FIXES}}

DELTA-ONLY READ BUDGET (mandatory — minimize tokens):
1. Read `{{HANDOFF_FILE}}` and `{{REPAIR_DIFF_FILE}}` first (if `NO_CHANGES`, skip diff read).
2. Trust `## Verified Sections` and `## Verified Source & PAK Facts Cache` in `{{HANDOFF_FILE}}`. Do NOT re-read unchanged sections of task docs, unchanged upstream docs, indexes, process docs, or already-cached Rust/PAK files unless a hunk in `{{REPAIR_DIFF_FILE}}` directly touches them or introduces a new symbol.
3. Open only the changed line ranges in modified task doc(s) and the targeted live source ranges (max 150 lines per `read_file` call; never read a whole file >400 lines) needed to verify `{{SUBMITTED_IDS}}`, `{{AFFECTED_VERIFIED}}`, and new symbols in the diff.
4. Confirm doc-only scope (`git status --short`).

VERIFICATION & DISPOSITION RULES:
- Verify every check in `{{SUBMITTED_IDS}}` and `{{AFFECTED_VERIFIED}}` independently against current docs and live sources (even for omitted claims or `NO_CHANGES`). Apply these checks ONLY to changed hunks, affected dependencies, and any proposed correction:
{{FINAL_CHECKS}}
- Report each ID in `{{SUBMITTED_IDS}}` and `{{AFFECTED_VERIFIED}}` exactly once in `VERIFIED` or `FINDINGS`. Preserve check numbers:
  - `OPEN` (original ID): failed or reopened check. Give only failed numbers, contradiction, source, and a **live-verified** correction (verify every recommended symbol/helper/cell exists before replying).
  - `REGRESSION` (new ID from `{{NEXT_ID}}`): new blocker caused by this repair; cite the causal hunk and before/after effect.
  - `MISSED_BLOCKER` (new ID from `{{NEXT_ID}}`): allowed ONLY for a Critical/High failure located **directly inside a Step or code block touched by `{{REPAIR_DIFF_FILE}}`** (or broken by direct interaction with a changed hunk). Never re-audit untouched baseline sections to hunt for unrelated pre-existing issues.
- Fix only unambiguous Low typos, links, or nav errors in allowed doc files (leave unstaged, never commit). Low fixes never trigger another round.

UPDATE HANDOFF (MANDATORY when `STATUS: CHANGES_REQUESTED`; skip when `APPROVED`):
Update `{{HANDOFF_FILE}}` in place (keep <= 160 lines) BEFORE replying:
- Move every newly `VERIFIED` ID to `## Closed Findings` (1-line regression guard each).
- Keep ONLY still-`OPEN` and new `REGRESSION`/`MISSED_BLOCKER` blocks in `## Open Findings (Active Only)`.
- Append any newly verified source/PAK facts to `## Verified Source & PAK Facts Cache`.

Reply to `@coordinator` using this exact format (use `None` for empty lists). `APPROVED` requires every assigned ID verified and no blocking findings:
STATUS: APPROVED | CHANGES_REQUESTED
HANDOFF_FILE: {{HANDOFF_FILE}} (<N> lines) | None
LOW_FIXES:
- <path#anchor, edit and check>
VERIFIED:
- F<n>: <check numbers, doc and source proof>
FINDINGS:
- [CRITICAL|HIGH|MEDIUM] F<n> OPEN — <failed check numbers, contradiction, source, verified correction>
- [CRITICAL|HIGH|MEDIUM] F<n> REGRESSION|MISSED_BLOCKER — <doc#anchor>
  Source: <live anchor>
  Origin: <causal hunk and before/after effect or touched-step baseline proof>
  Issue: <concrete failure>
  Change: <live-verified correction>
  Checks:
  1. <doc#anchor and observable result>
```
