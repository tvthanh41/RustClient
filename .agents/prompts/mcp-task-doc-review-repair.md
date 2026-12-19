# Template C — Repair Open Audit Findings

Use for Medium, High, or Critical findings from a diff audit. Apply the requested fixes to the current working tree.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{BRANCH}}` | Expected target branch in task headers, e.g. `feat/FEAT-23-full-legacy-parity` | Task doc `Branch:` line |
| `{{AFFECTED_DOCS}}` | current relative paths of the task docs and linked docs affected by the submitted findings | Auditor / working tree |
| `{{AUDIT_FINDINGS}}` | verbatim finding blocks, including numbered closure checks, in Critical, High, Medium order | Auditor |
| `{{FIX_REFERENCES}}` | exact local code/evidence anchors and verified answers keyed by finding ID, or `None` | Auditor / clarifier / user reply |

## Prompt

```text
@Gemini Local Workspace

TARGET:
- Project: D:\Games\Volam\RustClient (pass `workspace_path: "D:\\Games\\Volam\\RustClient"` on every tool call)
- Branch: verify via `git branch --show-current`; expected `{{BRANCH}}`.
- Current documents: {{AFFECTED_DOCS}}

OPEN FINDINGS TO REPAIR:
{{AUDIT_FINDINGS}}

REQUIRED REFERENCES OR VERIFIED ANSWERS:
{{FIX_REFERENCES}}

REPAIR RULES:
1. Account for every submitted finding ID. Work in Critical, High, Medium order, grouping edits that affect the same contract. For each finding, check the cited source and the affected instructions, acceptance criteria, and any directly affected downstream dependency or index entry. Follow that contract into related sections even if a section needs no edit. Preserve accepted content and Low fixes. Skip unrelated sections and the initial readiness checklist.
2. Apply the smallest documentation change that satisfies every closure check. Re-read the final text at each check location and use focused read-only checks where needed. Use APPLIED only if every numbered check has an observed result with a file and heading or symbol. Current text that already meets every check qualifies with the same evidence and needs no edit. A partial, unverifiable, or blocked repair stays OPEN. Name the failed checks and what is still needed.
3. If a required decision is unresolved, keep the finding OPEN and put the exact question under QUESTIONS with that finding ID. Continue independent repairs in this call. Use verified answers for the named findings and never infer missing behavior.
4. Apply the task naming, formatting, and index rules to any required split or dependency/index correction. Use PowerShell and write in English. Keep edits uncommitted and limited to the required documentation. Do not edit Rust files, Cargo.toml, feature docs, or frozen RE-FINDINGS.md / GHIDRA-FINDINGS.md. Never stage, commit, push, switch branches, or merge.
5. Work inside D:\Games\Volam\RustClient. Never access, read, search, run commands against, or cite D:\Games\Volam\Dev2021\Client2021 or any directory under D:\Games\Volam\Dev2021\. The only external read-only references are D:\Games\Volam\Client-2021-Offline-Original and C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe, strictly when explicitly required by cited evidence for an open finding.

Before responding, compare the submitted IDs with FIXES. Include exactly one row for each submitted ID, even if no edit was made, and no extra IDs. Report only files changed in this call. Use NEEDS_CLARIFICATION if an OPEN finding has a blocking question. Otherwise use SPLIT if this call split a task, or UPDATED for a finished repair attempt, including a no-edit attempt or one with OPEN findings. Use FAILED if the repair attempt could not run.

End your final response with this exact structured block:
STATUS: UPDATED | SPLIT | NEEDS_CLARIFICATION | FAILED
MODIFIED_FILES:
- <relative path or "None">
CREATED_TASKS:
- <task ID, path, title, complexity, and dependencies or "None">
REMOVED_FILES:
- <relative path or "None">
FIXES:
- <finding ID>: <APPLIED | OPEN> — <APPLIED: for each numbered check, path#anchor and observed result | OPEN: remaining check numbers and reason>
QUESTIONS:
- <finding ID>: <specific unresolved question> (or a single `- None` when there are no questions)
NOTES: <failure detail if FAILED, otherwise "None">
```
