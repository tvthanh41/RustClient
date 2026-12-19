# Template C — Repair Open Audit Findings

Use for Medium, High, or Critical findings from a diff audit. Apply the requested fixes to the current working tree.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{BRANCH}}` | Expected target branch in task headers, e.g. `feat/FEAT-23-full-legacy-parity` | Task doc `Branch:` line |
| `{{AFFECTED_DOCS}}` | current relative paths of the documents named in open findings | Auditor / working tree |
| `{{AUDIT_FINDINGS}}` | verbatim Medium-or-higher finding lines with stable IDs, locations, defects, and requested edits | Auditor |
| `{{FIX_REFERENCES}}` | exact local code/evidence references and verified answers required for the named findings, or `None` | Auditor / clarifier / user reply |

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
1. For each finding, inspect the named location and the minimal context needed to make the requested change. Apply and verify that fix in the current working tree. Preserve the auditor's Low fixes and the existing accepted content. Skip the initial readiness checklist and all untouched sections.
2. Change only documentation required by the findings. If a finding explicitly calls for a split or a dependency/index correction, apply the applicable task naming, formatting, and index rules to that change. Keep all edits uncommitted. Do not edit Rust files, Cargo.toml, feature docs, or frozen RE-FINDINGS.md / GHIDRA-FINDINGS.md. Never stage, commit, push, switch branches, or merge.
3. Work inside D:\Games\Volam\RustClient. Never access, read, search, run commands against, or cite D:\Games\Volam\Dev2021\Client2021 or any directory under D:\Games\Volam\Dev2021\. The only external read-only references are D:\Games\Volam\Client-2021-Offline-Original and C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe, strictly when explicitly required by cited evidence for an open finding.
4. Use PowerShell and write in English. Run focused read-only checks against the repairs. If a required decision is unresolved, report the exact question and finding ID under QUESTIONS. Never infer missing behavior from guesswork.

End your final response with this exact structured block:
STATUS: UPDATED | SPLIT | NEEDS_CLARIFICATION | FAILED
MODIFIED_FILES:
- <relative path or "None">
CREATED_TASKS:
- <task ID, path, title, complexity, and dependencies or "None">
REMOVED_FILES:
- <relative path or "None">
FIXES:
- <finding ID>: <APPLIED | OPEN> — <path>#<heading or symbol> — <specific change and local check, or reason it remains open>
QUESTIONS:
- <finding ID>: <specific unresolved question, or "None">
NOTES: <failure detail if FAILED, otherwise "None">
```
