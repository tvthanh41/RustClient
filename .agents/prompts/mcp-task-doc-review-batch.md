# Template B — Review, Clarify & Split a Batch of Task Docs

**Legacy single-shot.** Use only when the user explicitly asks for single-shot or legacy batch review. The default is the staged pipeline, run per task. Use for an explicitly requested batch of 2–4 tightly coupled planned tasks in dependency order and for resuming that batch after clarification.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{FEATURE_ID}}` | e.g. `FEAT-14` | Task doc header / folder |
| `{{TASK_LIST}}` | bullet list of `TASK-XX-YY` + relative path in dependency order | Feature `INDEX.md` |
| `{{BRANCH}}` | Expected target branch in task headers, e.g. `feat/FEAT-23-full-legacy-parity` | Task doc `Branch:` line |
| `{{EVIDENCE_FILES}}` | `docs/evidence/<file>.md §…` as listed in the task header(s), or `None` | Task doc `Evidence:` line |
| `{{RELEVANT_FILES}}` | Production + test files named in the tasks' `Pre-flight`/`Steps`/`Do NOT touch` (paths only) | Task doc `Steps` / `Files` |
| `{{UPSTREAM_TASK_DOCS}}` | Relative paths of unmerged `[ ] Planned` tasks in `Depends on` outside this batch, or `None` | Task doc `Depends on:` + `INDEX.md` |
| `{{PAK_INI_PATHS}}` | Shipped PAK/INI names or hashes to inspect under `D:\Games\Volam\Client-2021-Offline-Original` when touching UI/PAK layouts, or `None` | Task doc / evidence |
| `{{CLARIFICATIONS}}` | Verified answers to the current review questions. Keep the optional block only when resuming after clarification. | Clarifier / user reply |
| `{{BINARY_EVIDENCE}}` | Insert the binary evidence fragment when cited binary details need spot-checking. Otherwise remove this line. | Task evidence |
| `{{FEATURE_NUM}}` | Two-digit number, e.g. `14` | Same |
| `{{FINAL_CHECKS}}` | Shared acceptance checks | Skill § Shared acceptance checks |

## Prompt

```text
@Gemini Local Workspace

TARGET:
- Project: D:\Games\Volam\RustClient (pass `workspace_path: "D:\\Games\\Volam\\RustClient"` on every tool call)
- Branch: verify via `git branch --show-current` (never switch branches or touch `main`; leave all edits uncommitted)
- Review & harden batch of task docs in {{FEATURE_ID}} (process in dependency order):
{{TASK_LIST}}
- Expected task header branch: `{{BRANCH}}`
- Target executor bar: entry-level coding models (**Hydrogen**, **DeepSeek Flash V4.1**) executing each ticket literally in one pass with zero guesswork.

CONTEXT:
- Rust rebuild of the legacy Kingsoft "Vo Lam Truyen Ky 2" (JX2) game client; Cargo workspace under `crates/`.
- Entry-level executors fail on vague prose without compilable literal Rust blocks, stale anchors/signatures vs live `crates/` or unmerged upstream `Depends on` tasks, unverified PAK/INI widget names/classes/coords/z-order, `clippy --lib -- -D warnings` `dead_code`/`unused_imports` traps or broken inline `#[cfg(test)]` tests, misleading `Done when`/sweep/caller claims, broad verification commands, or oversized scope.
- Your job: audit every listed task doc in dependency order against LIVE `crates/`, upstream planned tasks, cited evidence, shipped PAK INIs (if applicable), and each other. Leave ready docs untouched, harden unclear/misleading docs in place, and split oversized tasks while keeping cross-task dependencies, `INDEX.md`, and `MASTER_TASK_INDEX.md` strictly consistent.

READ FIRST (batch independent reads in parallel — read ONLY listed sections):
1. All task files listed under `TARGET` above.
2. `docs/05_TASK_CREATION.md` §2–§3 only — decomposition rules and THE single task template.
3. `docs/02_TASK_EXECUTION_FRAMEWORK.md` §6 only — task/sub-task naming & ID allocation rules.
4. `docs/ENGINEERING_QUALITY_GATE.md` §2 (5 DoD questions) and §8 (scoped verification policy).
5. `docs/tasks/{{FEATURE_ID}}/INDEX.md` — sibling task IDs, dependencies, Complexity column, and index layout.
6. Cited evidence (read ONLY the cited sections): {{EVIDENCE_FILES}}
7. Live Rust production & test files referenced by the tasks: {{RELEVANT_FILES}}
8. Upstream unmerged `Depends on` planned task docs outside this batch: {{UPSTREAM_TASK_DOCS}}
9. Shipped PAK/INI files to verify (if not `None`): {{PAK_INI_PATHS}}

[OPTIONAL: CLARIFICATIONS — keep only when rerunning after NEEDS_CLARIFICATION]
CLARIFICATIONS (authoritative answers for the current task docs):
{{CLARIFICATIONS}}
[/OPTIONAL]

{{BINARY_EVIDENCE}}

AUDIT & HARDENING RULES (apply ALL 6 checks to every listed task, plus cross-task consistency):
1. Live Codebase Reality, Upstream Contracts & Call-Site Ripples: inspect every cited file/symbol/signature/return type/visibility/test file in `crates/` and upstream `Depends on` docs (single source of truth; never invent unmerged methods or duplicate state). Anchor by exact symbol name (`~line N` hint only). Whenever a step removes/renames/changes a field or method, `git grep -n` all call-sites and trace existing inline `#[cfg(test)]` tests so every update is explicit. Apply the ~1,500-line test file split rule (`docs/05_TASK_CREATION.md` §2.7). Eliminate every misleading claim.
2. Compile-Safe Rust, Clippy `--lib` & Shipped PAK/INI Ground Truth:
   - External `tests/*.rs` can only call `pub` + re-exported items. `cargo clippy --lib -- -D warnings` compiles WITHOUT `cfg(test)`: move test-only imports into `mod tests`, wire production callers, or drop unread fields.
   - When touching UI/PAK layouts (`{{PAK_INI_PATHS}}` or `jx2-ui`/`jx2-screens`), verify real decompressed shipped PAK INIs under `D:\Games\Volam\Client-2021-Offline-Original`: exact widget names, `_WndType` (`WndEdit` vs `WndText` vs untyped `WndWindow` needing promotion vs `WndLabeledBtn` using `$Label`), non-widget sections to hide, frame-relative child-pad offsets, z-order/`move_to_top`/occlusion, and `SmartEsc` lifecycle.
   - Include literal Rust code blocks, explicit edge cases, exact test names/files/preconditions/observable assertions, and working PowerShell `Run:`/`Expect:` checks.
3. Evidence Fidelity, Anti-Guessing & Thinness: verify wire layouts/opcodes/VAs/tables against cited evidence. Never guess unverified behavior — guard with a `U-n` `STOP` condition or return `STATUS: NEEDS_CLARIFICATION`. Keep each task doc near ~150 lines by trimming prose that restates literal code blocks; never omit required compilable contracts — split if still >~180 lines.
4. Scope & Split Rules: split any task touching >4 production files, spanning >2 crates with non-trivial logic, spanning multiple heavy layers, bundling unrelated behaviors, or exceeding ~150–180 lines after trimming redundant prose. Name split sub-tasks per `docs/02_TASK_EXECUTION_FRAMEWORK.md` §6.2 (`Task-{{FEATURE_NUM}}-YY-01.md`, `-02.md`, … — max 3 numeric groups). Update all `git grep -n "<OLD_ID>" docs/` cross-references (including `docs/evidence/README.md` nav rows and cited `docs/evidence/*.md` `Used by:` headers only), `INDEX.md`, and ONLY `{{FEATURE_ID}}` + `TOTAL` rows in `MASTER_TASK_INDEX.md`.
5. Cross-Task Serialization & Scoped Verification: serialize every shared file touched by ≥2 tasks via `Depends on` + `STOP` + `Do NOT touch`. Verify every task matches `docs/05_TASK_CREATION.md` §3, answers all 5 DoD questions, uses scoped verification ONLY (never `--workspace`/`--all-targets`; exact `--lib` and `--test <target>` targets + downstream `cargo check` on public API changes), and sets accurate `Complexity`.
6. Hygiene & Boundaries:
   - Documentation review & hardening ONLY: never edit `.rs`, `Cargo.toml`, `docs/features/*.md`, or frozen `RE-FINDINGS.md`/`GHIDRA-FINDINGS.md`. Never run `git add/commit/push/checkout/merge`.
   - Workspace & path boundary: strictly inside `D:\Games\Volam\RustClient`. NEVER access `D:\Games\Volam\Dev2021\Client2021` or anything under `D:\Games\Volam\Dev2021\`. Only allowed external read-only refs (strictly when required) are `D:\Games\Volam\Client-2021-Offline-Original` and `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`.
   - Windows PowerShell (`;` not `&&`, `git grep -n`/`Select-String`). English only. Verify `git status --short`, symbol anchors, test target names, primary doc line counts, and index arithmetic before finishing.

After all edits and splits, apply these checks in dependency order to every final slice, including unchanged snippets. Verify consumers against the final upstream contracts. Correct failures in this call and recheck affected contracts before READY, UPDATED or SPLIT. Surface unresolved decisions under QUESTIONS. Omit a separate audit narrative.
{{FINAL_CHECKS}}

End your final response with this exact structured block (use ONLY the allowed `STATUS` enum values — never `SUCCESS` or `DONE`):
STATUS: READY | UPDATED | SPLIT | NEEDS_CLARIFICATION | FAILED
PER_TASK_VERDICT:
- <TASK-XX-YY>: <READY | UPDATED | SPLIT_INTO_<N> | NEEDS_CLARIFICATION> (<Complexity> — 1-line summary)
PRIMARY_TASK_DOCS:
- <relative path of each created/updated primary task doc> (<N> lines) — or "None"
CROSS_REF_AND_INDEX_FILES:
- <relative path of each modified index, sibling task, or evidence-header/README file — or "None">
REMOVED_FILES:
- <relative path of superseded planned task file if deleted during split, or "None">
CREATED_TASKS:
- <TASK-XX-YY-ZZ: title [Complexity: ...] (Depends on: ...) — or "None">
INSPECTED_SOURCES:
- Rust/Tests: <comma-separated relative paths in crates/, or "None">
- Upstream Tasks: <comma-separated relative paths of unmerged Depends on docs, or "None">
- PAK/Evidence: <comma-separated PAK INI names/hashes and evidence §sections, or "None">
ISSUES_FOUND_AND_FIXED:
- <TASK-XX-YY> [CLARITY|MISLEADING|ANCHOR|SCOPE|VERIFICATION|DEPENDENCY|EVIDENCE|PAK|CLIPPY] <1-line summary — or "None">
CHECKS:
- <read-only verification command/check run>: <PASS | FAIL> (<1-line proof>)
QUESTIONS:
- <TASK-XX-YY>: <question (only if STATUS: NEEDS_CLARIFICATION, otherwise "None")>
NOTES: <1-2 line readiness summary for entry-level models (Hydrogen / DeepSeek Flash V4.1), or "None">
```
