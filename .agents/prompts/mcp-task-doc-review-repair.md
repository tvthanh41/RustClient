# Template C — Repair Open Audit Findings

Use for Medium, High, or Critical findings from a diff audit. Apply the requested fixes to the current working tree.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{BRANCH}}` | Expected target branch in task headers, e.g. `feat/FEAT-23-full-legacy-parity` | Task doc `Branch:` line |
| `{{AFFECTED_DOCS}}` | current relative paths of the primary task docs and linked docs affected by the submitted findings | Auditor / working tree |
| `{{RELEVANT_FILES}}` | live Rust production & test files in `crates/` referenced by the affected task docs (from `INSPECTED_SOURCES`). In the staged pipeline: `the Read map in .agents/tmp/doc-review/<TASK_ID>/01-facts.md (read ranges only, max 150 lines per read)` | Step 1 / Auditor |
| `{{UPSTREAM_TASK_DOCS}}` | relative paths of unmerged `[ ] Planned` tasks in `Depends on`, or `None` | Step 1 / Task doc |
| `{{AUDIT_FINDINGS}}` | verbatim atomic finding blocks (`F1`, `F2`, …) including `Source:` anchors and numbered closure checks, in Critical, High, Medium order. For staged Stage 5 findings, write instead: `Read and repair every finding block in <05-verify file paths> (IDs: <list>)` | Auditor / Stage 5 |
| `{{FIX_REFERENCES}}` | Verified answers, failed check numbers, prior ineffective edits and accepted checks at risk, keyed by ID, or `None` | Coordinator ledger / clarifier |
| `{{FINAL_CHECKS}}` | Shared acceptance checks | Skill § Shared acceptance checks |

## Prompt

```text
@Gemini Local Workspace

TARGET:
- Project: D:\Games\Volam\RustClient (pass `workspace_path: "D:\\Games\\Volam\\RustClient"` on every tool call)
- Branch: verify via `git branch --show-current`; expected `{{BRANCH}}`.
- Affected documents: {{AFFECTED_DOCS}}
- Live Rust/test files to verify signatures & call-sites against: {{RELEVANT_FILES}}
- Upstream unmerged `Depends on` task docs: {{UPSTREAM_TASK_DOCS}}

OPEN FINDINGS TO REPAIR:
{{AUDIT_FINDINGS}}

VERIFIED ANSWERS, PRIOR ATTEMPTS AND ACCEPTED CHECKS AT RISK (corrected guidance supersedes earlier suggested edits):
{{FIX_REFERENCES}}

REPAIR RULES:
1. Resolve every submitted ID, grouping edits by contract in Critical, High, Medium order. Validate the suggested edit against the required outcome and live sources. If it fails, use a supported alternative that satisfies the same checks. Preserve accepted behavior and auditor Low fixes. Never repeat an ineffective edit.
2. Before editing, verify signatures, visibility, imports and UI contracts against the listed live files, upstream tasks and `Source:` anchors. Check production `--lib` separately from test builds.
3. Ripple & Inline-Test Check (MANDATORY on structural edits): whenever a fix removes/renames a field or struct, changes a method signature/visibility, or alters runtime state/tab side effects, run `git grep -n` across affected sources and `Select-String` on untracked split docs to locate EVERY affected call-site and trace every existing inline `#[cfg(test)]` and integration test in the touched files. Update all affected steps (and sibling split docs if needed) so the entire slice compiles and passes `--lib`, `--test`, and `clippy --lib -- -D warnings` cleanly.
4. Conciseness & Split Rule: apply focused edits that satisfy every numbered closure check. When adding literal Rust blocks, trim redundant prose that merely restates the code block to stay near the ~150-line target. If a single task still cannot carry compilable contracts cleanly within ~180–200 lines, split it per `docs/02_TASK_EXECUTION_FRAMEWORK.md` §6.2 and update cross-references/indexes.
5. After combining all edits, re-read every numbered check location, including unchanged sites. Apply the following checks to all modified snippets and affected contracts, including previously accepted ones. Correct regressions in this call and recheck. Mark `APPLIED` only when every numbered check has live proof. Partial or unverified work stays `OPEN`.
{{FINAL_CHECKS}}
6. Unresolved Decisions: if a required decision cannot be verified from the listed sources or cited evidence, keep that finding `OPEN` and put the exact question under `QUESTIONS` keyed by finding ID. Continue independent repairs in this call; never infer missing behavior.
7. Hygiene & Boundaries:
   - Use PowerShell (`;` not `&&`) and English only. Keep edits uncommitted and limited to required documentation.
   - Do NOT edit `.rs` files, `Cargo.toml`, `docs/features/*.md`, or frozen `RE-FINDINGS.md`/`GHIDRA-FINDINGS.md`. Never stage, commit, push, switch branches, or merge.
   - Work strictly inside `D:\Games\Volam\RustClient`. NEVER access, read, search, or cite `D:\Games\Volam\Dev2021\Client2021` or any directory under `D:\Games\Volam\Dev2021\`. The only allowed external read-only references (strictly when explicitly required by a finding) are `D:\Games\Volam\Client-2021-Offline-Original` and `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`.

Before responding, compare the submitted IDs with `FIXES`: include exactly one row per submitted ID (even if no edit was needed) and no extra IDs. Report only files changed in this call. Use `NEEDS_CLARIFICATION` if an `OPEN` finding has a blocking question; otherwise `SPLIT` if this call split a task, `UPDATED` for a finished repair attempt (including partial/no-edit), or `FAILED` if the repair could not run.

Return only this block. Group check numbers sharing proof and omit repeated finding text. Use static evidence honestly.
STATUS: UPDATED | SPLIT | NEEDS_CLARIFICATION | FAILED
MODIFIED_FILES:
- <relative path or "None">
CREATED_TASKS:
- <task ID, path, title, complexity, and dependencies or "None">
REMOVED_FILES:
- <relative path or "None">
LINE_COUNTS:
- <relative path of each modified/created primary task doc>: <N> lines (or "None")
FIXES:
- F<n>: <APPLIED | OPEN> — <check numbers → doc#anchor + source:symbol or INI section + observed result> | ripple: <result or N/A> | remaining: <numbers and reason or None>
QUESTIONS:
- <finding ID>: <specific unresolved question> (or a single `- None` when there are no questions)
NOTES: <failure detail if FAILED, otherwise "None">
```
