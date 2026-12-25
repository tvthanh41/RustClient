# Template C (v2) — Repair Open Audit Findings

Use for Medium, High, or Critical findings from Stage 4 verification or a Swarm diff audit. Apply the requested fixes to the current working tree.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{BRANCH}}` | Expected target branch in task headers, e.g. `feat/FEAT-23-full-legacy-parity` | Task doc `Branch:` line |
| `{{AFFECTED_DOCS}}` | current relative paths of the primary task docs and linked docs affected by the submitted findings | Auditor / working tree |
| `{{RELEVANT_FILES}}` | `.agents/tmp/doc-review-v2/<TASK_ID>/01-evidence.md` (verified legacy + `## PAK/INI Facts`), `Read map in .agents/tmp/doc-review-v2/<TASK_ID>/02-facts.md`, and `## Verified Source & PAK Facts Cache` in `06-audit-handoff.md` (read ranges only, max 150 lines/read) | Step 1 / Handoff |
| `{{UPSTREAM_TASK_DOCS}}` | relative paths of unmerged `[ ] Planned` tasks in `Depends on`, or `None` | Step 1 / Task doc |
| `{{AUDIT_FINDINGS}}` | By file reference (never paste full blocks inline when a file exists): for Step 4 write `Read ## Open Findings and ## Closed Findings in .agents/tmp/doc-review-v2/<TASK_ID>/06-audit-handoff.md (active IDs: <list>)`; for Stage 4 write `Read every finding block in .agents/tmp/doc-review-v2/<TASK_ID>/05-verify.md (IDs: <list>)` | Handoff / Stage 4 |
| `{{FIX_REFERENCES}}` | Verified clarifications, failed check numbers, and prior ineffective edits for **ACTIVE OPEN IDs ONLY** (never include closed Stage 4 `V*` or already-verified Swarm IDs), or `None` | Coordinator ledger / clarifier |
| `{{FINAL_CHECKS}}` | Shared acceptance checks | Skill § Shared acceptance checks |

## Prompt

```text
@Gemini Local Workspace

TARGET:
- Project: D:\Games\Volam\RustClient (pass `workspace_path: "D:\\Games\\Volam\\RustClient"` on every tool call)
- Branch: verify via `git branch --show-current`; expected `{{BRANCH}}`.
- Affected documents: {{AFFECTED_DOCS}}
- Source & facts caches: {{RELEVANT_FILES}}
- Upstream unmerged `Depends on` task docs: {{UPSTREAM_TASK_DOCS}}

OPEN FINDINGS TO REPAIR (active IDs only):
{{AUDIT_FINDINGS}}

PRIOR FAILED ATTEMPTS & CLARIFICATIONS (active IDs only; supersedes earlier suggested edits):
{{FIX_REFERENCES}}

CONTEXT BUDGET (mandatory — a bloated context produces wrong answers):
1. Read the findings file and affected task doc(s) first. Use `01-evidence.md`, `02-facts.md`, and `06-audit-handoff.md` caches before opening raw source files.
2. Never read a whole file longer than 400 lines. Read at most 150 lines per `read_file` call, centered on the symbol you need. Never re-read a range you already hold.
3. No recursive directory listings. Never call `list_downstream_mcp_tools` on `rea`.

REPAIR RULES:
1. Resolve every submitted active ID in Critical -> High -> Medium order. Validate each suggested `Change:` against live sources, `01-evidence.md`, and upstream tasks BEFORE editing; if the suggestion fails or names a missing helper, implement a live-verified alternative satisfying the same checks. Preserve accepted sections, closed-finding guards, and auditor Low fixes. Never repeat an ineffective edit.
2. Ripple & Inline-Test Check (structural edits): when a fix changes a signature, visibility, field, hit-test guard, or runtime side effect, run `git grep -n` across affected sources and check BOTH live tests and unmerged `Depends on` upstream task docs so every affected call-site and test is updated (`--lib`, `--test`, and `clippy --lib -- -D warnings` clean).
3. Conciseness & Split Rule: apply focused edits; trim redundant prose when adding literal Rust to stay near ~150–180 lines. Split per `docs/02_TASK_EXECUTION_FRAMEWORK.md` §6.2 only if a slice cannot stay compilable within ~180–200 lines.
4. Post-edit Self-Check: re-read every modified check site and verify against:
{{FINAL_CHECKS}}
   Mark `APPLIED` only when every numbered check has live proof. If a decision cannot be verified from listed sources/evidence, keep that ID `OPEN` and list the exact question under `QUESTIONS` keyed by ID (continue independent repairs).
5. Boundaries: PowerShell 5.1 (`;` not `&&`); English only; edit required documentation ONLY (never `.rs`, `Cargo.toml`, `docs/features/*.md`, `RE-FINDINGS.md`, `GHIDRA-FINDINGS.md`); never run mutating git commands. Work strictly inside `D:\Games\Volam\RustClient` (read-only `D:\Games\Volam\Client-2021-Offline-Original` and `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` only when explicitly required; NEVER access `D:\Games\Volam\Dev2021\`).

Include exactly one `FIXES` row per submitted active ID and no extra/closed IDs. Report only files changed in this call. Use `NEEDS_CLARIFICATION` if an `OPEN` ID has a blocking question; else `SPLIT` if split, `UPDATED` for a finished attempt, or `FAILED` if it could not run.

Return only this block:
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
