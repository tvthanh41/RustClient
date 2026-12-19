# Template C — Repair Open Audit Findings

Use for Medium, High, or Critical findings from a diff audit. Apply the requested fixes to the current working tree.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{BRANCH}}` | Expected target branch in task headers, e.g. `feat/FEAT-23-full-legacy-parity` | Task doc `Branch:` line |
| `{{AFFECTED_DOCS}}` | current relative paths of the primary task docs and linked docs affected by the submitted findings | Auditor / working tree |
| `{{RELEVANT_FILES}}` | live Rust production & test files in `crates/` referenced by the affected task docs (from `INSPECTED_SOURCES`) | Step 1 / Auditor |
| `{{UPSTREAM_TASK_DOCS}}` | relative paths of unmerged `[ ] Planned` tasks in `Depends on`, or `None` | Step 1 / Task doc |
| `{{AUDIT_FINDINGS}}` | verbatim atomic finding blocks (`F1`, `F2`, …) including `Source:` anchors and numbered closure checks, in Critical, High, Medium order | Auditor |
| `{{FIX_REFERENCES}}` | additional verified answers or user clarifications keyed by finding ID, or `None` | Clarifier / user reply |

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

ADDITIONAL VERIFIED ANSWERS / REFERENCES:
{{FIX_REFERENCES}}

REPAIR RULES:
1. Account for every submitted finding ID (`F<n>`). Work in Critical, High, Medium order, grouping edits that touch the same contract. Preserve already-accepted content and auditor Low fixes.
2. Live Signature & Compile Proof (MANDATORY): before writing or editing ANY literal Rust block, verify every called method signature, return type (`bool` vs `Result`/`Option`), visibility (`pub` / `pub(crate)`), import (`--lib` vs `#[cfg(test)] mod tests`), and PAK INI widget name/class/coord directly against `{{RELEVANT_FILES}}`, `{{UPSTREAM_TASK_DOCS}}`, and the finding's `Source:` anchor. Never guess a signature or return type.
3. Ripple & Inline-Test Check (MANDATORY on structural edits): whenever a fix removes/renames a field or struct, changes a method signature/visibility, or alters runtime state/tab side effects, run `git grep -n` across `{{RELEVANT_FILES}}` to locate EVERY affected call-site and trace every existing inline `#[cfg(test)]` and integration test in the touched files. Update all affected steps (and sibling split docs if needed) so the entire slice compiles and passes `--lib`, `--test`, and `clippy --lib -- -D warnings` cleanly.
4. Conciseness & Split Rule: apply focused edits that satisfy every numbered closure check. When adding literal Rust blocks, trim redundant prose that merely restates the code block to stay near the ~150-line target. If a single task still cannot carry compilable contracts cleanly within ~180–200 lines, split it per `docs/02_TASK_EXECUTION_FRAMEWORK.md` §6.2 and update cross-references/indexes.
5. Closure Evidence: re-read the final edited text at every check location. Mark a finding `APPLIED` ONLY when every numbered check is satisfied AND backed by live source proof (exact `crates/...:symbol` signature/visibility or PAK INI section). A partial, unverifiable, or blocked repair stays `OPEN` (name remaining check numbers and reason).
6. Unresolved Decisions: if a required decision cannot be verified from `{{RELEVANT_FILES}}`, `{{UPSTREAM_TASK_DOCS}}`, or cited evidence, keep that finding `OPEN` and put the exact question under `QUESTIONS` keyed by finding ID. Continue independent repairs in this call; never infer missing behavior.
7. Hygiene & Boundaries:
   - Use PowerShell (`;` not `&&`) and English only. Keep edits uncommitted and limited to required documentation.
   - Do NOT edit `.rs` files, `Cargo.toml`, `docs/features/*.md`, or frozen `RE-FINDINGS.md`/`GHIDRA-FINDINGS.md`. Never stage, commit, push, switch branches, or merge.
   - Work strictly inside `D:\Games\Volam\RustClient`. NEVER access, read, search, or cite `D:\Games\Volam\Dev2021\Client2021` or any directory under `D:\Games\Volam\Dev2021\`. The only allowed external read-only references (strictly when explicitly required by a finding) are `D:\Games\Volam\Client-2021-Offline-Original` and `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`.

Before responding, compare the submitted IDs with `FIXES`: include exactly one row per submitted ID (even if no edit was needed) and no extra IDs. Report only files changed in this call. Use `NEEDS_CLARIFICATION` if an `OPEN` finding has a blocking question; otherwise `SPLIT` if this call split a task, `UPDATED` for a finished repair attempt (including partial/no-edit), or `FAILED` if the repair could not run.

End your final response with this exact structured block:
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
- <finding ID>: <APPLIED | OPEN> — <APPLIED: for each numbered check, doc path#anchor + live source proof (crates/...:symbol or INI section) + ripple check | OPEN: remaining check numbers and reason>
QUESTIONS:
- <finding ID>: <specific unresolved question> (or a single `- None` when there are no questions)
NOTES: <failure detail if FAILED, otherwise "None">
```
