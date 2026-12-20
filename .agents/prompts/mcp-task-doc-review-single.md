# Template A — Review, Clarify & Split One Task Doc

**Legacy single-shot.** Use only when the user explicitly asks for single-shot or legacy review. The default is the staged pipeline (`mcp-doc-stage-*.md`). Use for a single planned task doc and for resuming that review after clarification.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{TASK_ID}}` | e.g. `TASK-14-14` | Task doc title |
| `{{TASK_TITLE}}` | Task title, e.g. `Wire All 10 Unwired CraftCatalog Tables ...` | Task doc title |
| `{{TASK_FILE}}` | e.g. `docs/tasks/FEAT-14/Task-14-14.md` | Feature `INDEX.md` |
| `{{BRANCH}}` | Expected target branch in task headers, e.g. `feat/FEAT-23-full-legacy-parity` | Task doc `Branch:` line |
| `{{FEATURE_ID}}` | e.g. `FEAT-14` | Task doc header / folder |
| `{{EVIDENCE_FILES}}` | `docs/evidence/<file>.md §…` as listed in the task header(s), or `None` | Task doc `Evidence:` line |
| `{{RELEVANT_FILES}}` | Production + test files named in the task's `Pre-flight`/`Steps`/`Do NOT touch` (paths only) | Task doc `Steps` / `Files` |
| `{{UPSTREAM_TASK_DOCS}}` | Relative paths of unmerged `[ ] Planned` tasks in `Depends on` (e.g. `docs/tasks/FEAT-14/Task-14-09-03.md`), or `None` | Task doc `Depends on:` + `INDEX.md` |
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
- Review & harden task doc: {{TASK_ID}} — {{TASK_TITLE}} (`{{TASK_FILE}}`)
- Expected task header branch: `{{BRANCH}}`
- Target executor bar: entry-level coding models (**Hydrogen**, **DeepSeek Flash V4.1**) executing literally in one pass with zero guesswork.

CONTEXT:
- Rust rebuild of the legacy Kingsoft "Vo Lam Truyen Ky 2" (JX2) game client; Cargo workspace under `crates/`.
- Entry-level executors fail when a task doc contains: (a) vague verbs ("wire", "handle", "expose", "mirror") without compilable literal Rust signatures/bodies/types/imports, (b) stale line numbers or mismatched symbol/field/visibility names vs live `crates/` or unmerged upstream `Depends on` tasks, (c) unverified PAK/INI widget names, classes, coordinates, or z-order, (d) `clippy --lib -- -D warnings` `dead_code`/`unused_imports` traps or broken existing inline `#[cfg(test)]` tests, (e) misleading `Done when` / sweep / caller claims, or (f) oversized multi-layer/multi-concern scope.
- Your job: audit `{{TASK_FILE}}` against the LIVE codebase, upstream planned `Depends on` task docs, cited evidence, and shipped PAK INIs (if applicable). Leave it untouched if already ready (`READY`), fix and harden it directly (`UPDATED`), or split it into smaller atomic tasks and update all indexes/cross-references (`SPLIT`).

READ FIRST (batch independent reads in parallel — read ONLY listed sections):
1. `{{TASK_FILE}}` — the task doc under review.
2. `docs/05_TASK_CREATION.md` §2–§3 only — decomposition rules and THE single task template.
3. `docs/02_TASK_EXECUTION_FRAMEWORK.md` §6 only — task/sub-task naming & ID allocation rules.
4. `docs/ENGINEERING_QUALITY_GATE.md` §2 (5 DoD questions) and §8 (scoped verification policy).
5. `docs/tasks/{{FEATURE_ID}}/INDEX.md` — sibling task IDs, dependencies, Complexity column, and index layout.
6. Cited evidence (read ONLY the cited sections): {{EVIDENCE_FILES}}
7. Live Rust production & test files referenced by the task: {{RELEVANT_FILES}}
8. Upstream unmerged `Depends on` planned task docs (for exact APIs/state ownership): {{UPSTREAM_TASK_DOCS}}
9. Shipped PAK/INI files to verify (if not `None`): {{PAK_INI_PATHS}}

[OPTIONAL: CLARIFICATIONS — keep only when rerunning after NEEDS_CLARIFICATION]
CLARIFICATIONS (authoritative answers for the current task doc):
{{CLARIFICATIONS}}
[/OPTIONAL]

{{BINARY_EVIDENCE}}

AUDIT & HARDENING CHECKLIST (execute ALL 6 checks against LIVE code, upstream tasks, & evidence):

Check 1 — Live Codebase Reality, Upstream Contracts & Anti-Misleading Audit:
- Inspect EVERY cited production file, test file, struct, enum, field name, tuple index, visibility, method signature, return type (`bool` vs `Result`/`Option`), re-export, and `Cargo.toml` dependency in `crates/`.
- Cross-check unmerged `Depends on` tasks (`{{UPSTREAM_TASK_DOCS}}`) so this task uses their exact exported methods and single source of truth (never duplicate state or invent methods not declared in live `crates/` or upstream tasks).
- Fix every mismatch, stale symbol, or stale line number. Anchor every step by exact symbol name (`impl Foo`, `fn bar`, `pub struct Baz`); `~line N` is allowed only as a secondary hint.
- Whenever a step removes, renames, or changes behavior/side effects of a field, struct, or method, `git grep -n` ALL call-sites and trace existing inline `#[cfg(test)]` tests in touched files so every call-site and existing test update is explicitly specified.
- Verify target test file line counts (`docs/05_TASK_CREATION.md` §2.7): if the target test file already exceeds ~1,500 lines (or adding the task's tests would push it past ~1,500 lines), name a NEW test file (and shared `<subject>_common/mod.rs` if needed).
- Eliminate EVERY misleading statement: contradictions between `Goal`/`Steps`/`Do NOT touch`/`Done when`, false "already wired" / "caller exists" claims (name the downstream consumer task ID explicitly), or hidden work (`pub use` re-exports, `Cargo.toml` deps, enum match arms).

Check 2 — Compile-Safe Rust, Clippy `--lib` & Shipped PAK/INI Ground Truth:
- Check literal Rust against live signatures and the specified `cargo clippy -p <crate> --lib --test <target>... -- -D warnings` targets. Distinguish static inspection from executed checks.
  - External `crates/<crate>/tests/*.rs` can only call `pub` items re-exported from the crate/module (never private or un-re-exported `pub(crate)` items).
  - `--lib` compiles WITHOUT `cfg(test)`: any helper, field, or top-level `use` import used only inside `#[cfg(test)] mod tests` or a later task fails clippy (`dead_code`/`unused_imports`). Move test-only imports into `mod tests`, wire production callers, or drop unread fields.
- When the task touches UI or PAK layouts (`{{PAK_INI_PATHS}}` or `crates/jx2-ui` / `crates/jx2-screens`), verify against the real decompressed shipped PAK INIs under `D:\Games\Volam\Client-2021-Offline-Original`:
  - Exact widget section names (never invent widgets or confuse config sections with widget sections).
  - Exact `_WndType` and rendering rules (`WndEdit` vs `WndText`; untyped sections default to `WndWindow` which emits zero `DrawItem::Text` and must be promoted to `WndText`; `WndLabeledBtn` reads `$Label`, not `$Text`; non-widget config/backdrop sections must be hidden).
  - Real `Left`/`Top`/size coordinates, frame-relative offsets for child pads, z-order / `move_to_top` click-to-raise behavior, overlapping widget occlusion, and `SmartEsc` close lifecycle.
- Replace every vague instruction ("wire", "handle", "expose", "mirror", "add tests") with exact file path + symbol anchor + literal Rust code blocks, explicit edge-case contracts, exact test function names/files/preconditions/observable assertions, and working PowerShell `Run:`/`Expect:` checks.

Check 3 — Evidence Fidelity, Anti-Guessing & Thinness:
- Cross-check wire layouts, opcodes, VAs, table paths/columns, and constants against cited `docs/evidence/` sections.
- NEVER invent or guess legacy behavior. Guard unowned unknowns with an explicit `U-n` `STOP` condition, or STOP and return `STATUS: NEEDS_CLARIFICATION` with exact questions.
- Keep task docs concise (~150 lines target per `docs/05_TASK_CREATION.md` §2.4): link evidence instead of pasting VA tables/history, and trim redundant prose that merely restates the literal Rust blocks below it. Never omit required compilable contracts to save lines — split the task instead if it still exceeds ~180 lines after trimming redundant prose.

Check 4 — Scope Assessment & Split Criteria (`docs/05_TASK_CREATION.md` §2):
- **Split the task if ANY of these trigger:**
  1. Touches `> 4` production files or spans `> 2` crates with non-trivial logic in each.
  2. Spans multiple architectural layers that should be sequenced (wire/types → core state/logic → session/handler wiring → UI/rendering → seam tests).
  3. Bundles 2+ loosely coupled behaviors, subsystems, tables, or UI flows verifiable independently.
  4. Cannot hold full compilable literal Rust contracts + concrete tests within ~150–180 lines (after trimming redundant prose) or needs `> 4–5` substantial Steps.
  5. Mixes high-judgment RE/architecture changes with routine implementation.
- **Mandatory Split Procedure (follow EVERY step when splitting):**
  1. **Naming (`docs/02_TASK_EXECUTION_FRAMEWORK.md` §6.2 — max 3 numeric groups, NEVER a 4th):**
     - 2-part planned task (`TASK-XX-YY`, `[ ] Planned`, no history): create `docs/tasks/{{FEATURE_ID}}/Task-{{FEATURE_NUM}}-YY-01.md`, `-02.md`, … (next free `ZZ` in the `XX-YY` family) and delete the superseded `{{TASK_FILE}}`.
     - 3-part sub-task (`TASK-XX-YY-ZZ`): narrow `{{TASK_FILE}}` to slice 1 and create new siblings using the next free `ZZ` in the same `XX-YY` family (NEVER `XX-YY-ZZ-01`).
  2. **Cohesive, green-at-every-step slices:** each slice compiles and passes its own scoped tests/clippy independently. Serialize shared files via `Depends on` + `STOP` + `Do NOT touch`.
  3. **Harden every split task** to the full Check 1–5 bar.
  4. **Update all cross-references:** run `git grep -n "{{TASK_ID}}" docs/` and update every downstream task's `Depends on`/`Do NOT touch`/`Done when`, `INDEX.md` `Depends on` cells, `docs/evidence/README.md` navigation rows (if referencing `{{TASK_ID}}`), and `Used by:` header lines in cited `docs/evidence/*.md` (never rewrite evidence body text).
  5. **Update indexes (navigation & counts ONLY):** update `docs/tasks/{{FEATURE_ID}}/INDEX.md` and ONLY the `{{FEATURE_ID}}` + `TOTAL` rows in `docs/tasks/MASTER_TASK_INDEX.md` with exact arithmetic.

Check 5 — Quality Gate, `Done when`, Complexity & Template Compliance:
- Match `docs/05_TASK_CREATION.md` §3 verbatim, including `- **Complexity:** [Complexity: Medium]` or `[Complexity: High]` (append `— do not assign to Hydrogen` only if RE or deep cross-crate judgment remains unavoidable) and `- **Branch:** {{BRANCH}}`.
- `Done when` must answer all 5 DoD questions (`docs/ENGINEERING_QUALITY_GATE.md` §2) and use **scoped verification ONLY** (`docs/ENGINEERING_QUALITY_GATE.md` §8): exact `--lib` and `--test <target>` names verified under `crates/<crate>/tests/`, scoped `cargo clippy -p <crate> --lib --test <target>... -- -D warnings` (+ `cargo check -p <dependent>` on public API changes), and `cargo fmt -p <crate> -- --check`. Replace any `--workspace` or `--all-targets`.

Check 6 — Self-Verification & Hygiene:
After all edits and splits, apply these checks to the final text of every resulting slice, including unchanged snippets. Correct failures in this call and recheck affected contracts before READY, UPDATED or SPLIT. Surface unresolved decisions under QUESTIONS. Omit a separate audit narrative.
{{FINAL_CHECKS}}
- Confirm every file path, symbol name, test target name, and `Depends on` ID exists (`git grep -n` / directory listing).
- Verify exact line count of each resulting primary task doc and exact index arithmetic if edited.
- Run `git status --short` and `git diff --stat`: confirm ZERO `.rs`, `Cargo.toml`, `docs/features/*.md`, or frozen `RE-FINDINGS.md`/`GHIDRA-FINDINGS.md` files were modified, and NO git commits were created.

EXECUTION RULES (mandatory):
1. Run autonomously to completion — pause only on a genuine spec gap (`STATUS: NEEDS_CLARIFICATION`).
2. Documentation review & hardening ONLY: never edit `.rs`, `Cargo.toml`, `docs/features/*.md`, or frozen `RE-FINDINGS.md`/`GHIDRA-FINDINGS.md`. Never run `git add/commit/push/checkout/merge`.
3. Workspace & path boundary: work strictly inside `D:\Games\Volam\RustClient`. NEVER access, read, search, or cite `D:\Games\Volam\Dev2021\Client2021` or anything under `D:\Games\Volam\Dev2021\`. The ONLY allowed external read-only references (strictly when required) are `D:\Games\Volam\Client-2021-Offline-Original` and `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`.
4. Windows shell: use PowerShell `;` (not `&&`) and `git grep -n` or `Select-String`.
5. English only: write all task doc prose and embedded Rust comments in English (keep legacy game terms/resource paths verbatim). Code comments explain *why* only (1 line default; cite `// See docs/evidence/<file>.md`; no task narratives or commented-out code; deferred work only as `// TODO({{FEATURE_ID}}-YY[-ZZ])`).
6. Update `docs/tasks/{{FEATURE_ID}}/INDEX.md` if you split the task OR changed its title, `Complexity`, or `Depends on`. Leave `MASTER_TASK_INDEX.md` untouched unless total/planned counts changed.

End your final response with this exact structured block (use ONLY the allowed `STATUS` enum values — never `SUCCESS` or `DONE`):
STATUS: READY | UPDATED | SPLIT | NEEDS_CLARIFICATION | FAILED
COMPLEXITY_RECOMMENDATION: <Medium | High | High (do not assign to Hydrogen) — or per-subtask list if SPLIT>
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
- [CLARITY|MISLEADING|ANCHOR|SCOPE|VERIFICATION|DEPENDENCY|EVIDENCE|PAK|CLIPPY] <1-line summary — or "None">
CHECKS:
- <read-only verification command/check run>: <PASS | FAIL> (<1-line proof>)
QUESTIONS:
- <question 1 (only if STATUS: NEEDS_CLARIFICATION, otherwise "None")>
NOTES: <1-2 line readiness summary for entry-level models (Hydrogen / DeepSeek Flash V4.1), or "None">
```
