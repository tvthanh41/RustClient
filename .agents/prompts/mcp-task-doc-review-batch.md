# Template B — Review, Clarify & Split a Batch of Task Docs

Use for an explicitly requested batch of 2–4 tightly coupled planned tasks in dependency order and for resuming that batch after clarification.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{FEATURE_ID}}` | e.g. `FEAT-14` | Task doc header / folder |
| `{{TASK_LIST}}` | bullet list of `TASK-XX-YY` + relative path in dependency order | Feature `INDEX.md` |
| `{{BRANCH}}` | Expected target branch in task headers, e.g. `feat/FEAT-23-full-legacy-parity` | Task doc `Branch:` line |
| `{{EVIDENCE_FILES}}` | `docs/evidence/<file>.md §…` as listed in the task header(s), or `None` | Task doc `Evidence:` line |
| `{{RELEVANT_FILES}}` | Production + test files named in the task's `Pre-flight`/`Steps`/`Do NOT touch` (paths only) | Task doc `Steps` / `Files` |
| `{{CLARIFICATIONS}}` | Verified answers to the current review questions. Keep the optional block only when resuming after clarification. | Clarifier / user reply |
| `{{BINARY_EVIDENCE}}` | Insert the binary evidence fragment when cited binary details need spot-checking. Otherwise remove this line. | Task evidence |
| `{{FEATURE_NUM}}` | Two-digit number, e.g. `14` | Same |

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
- Entry-level executors fail when a task doc contains vague prose instead of literal code contracts, stale anchors/line numbers vs live `crates/`, misleading `Done when`/sweep/caller claims, unpinned edge cases, broad `--workspace`/`--all-targets` verification commands, or oversized multi-layer scope.
- Your job: audit every listed task doc in dependency order against the LIVE codebase, cited evidence, and each other. Leave already-ready docs untouched, clarify/fix unclear or misleading docs in place, and split any oversized task into smaller atomic tasks while keeping all cross-task dependencies, `INDEX.md`, and `MASTER_TASK_INDEX.md` strictly consistent.

READ FIRST (batch independent reads in parallel):
1. All task files listed under `TARGET` above.
2. `docs/05_TASK_CREATION.md` — mandatory decomposition rules (§2), THE single task template (§3), and index rules (§4).
3. `docs/02_TASK_EXECUTION_FRAMEWORK.md` §6 only — task/sub-task naming & ID allocation rules.
4. `docs/ENGINEERING_QUALITY_GATE.md` §2 (5 DoD questions) and §8 (scoped verification policy).
5. `docs/tasks/{{FEATURE_ID}}/INDEX.md` — sibling task IDs, dependencies, Complexity column, and index layout.
6. Cited evidence (read ONLY the cited sections): {{EVIDENCE_FILES}}
7. Live Rust files referenced by the tasks: {{RELEVANT_FILES}}

[OPTIONAL: CLARIFICATIONS — keep only when rerunning after NEEDS_CLARIFICATION]
CLARIFICATIONS (authoritative answers for the current task docs):
{{CLARIFICATIONS}}
[/OPTIONAL]

{{BINARY_EVIDENCE}}

AUDIT & HARDENING RULES (apply ALL 6 checks to every listed task, plus cross-task consistency):
1. Live Codebase Reality & Anchors: inspect every cited file/symbol/signature/field/test file in `crates/`. Anchor by exact symbol name (`~line N` hint only). Apply the ~1,500-line test file split rule (`docs/05_TASK_CREATION.md` §2.7). Eliminate every misleading claim (contradictions, false production-caller or premature sweep assertions expecting later tasks' code, hidden `Cargo.toml`/`pub use` edits).
2. Entry-Level Executability: verify that each task doc is the only task-specific instruction source an entry-level model needs. Include required facts in the doc and cite evidence for traceability. Use literal Rust code blocks, explicit edge cases, exact test names and target files, observable assertions, and working PowerShell `Run:`/`Expect:` checks.
3. Evidence Fidelity & Anti-Guessing: verify all wire layouts/opcodes/VAs/tables against cited evidence. Never guess unverified behavior — guard with a `U-n` `STOP` condition (if owned elsewhere) or record in `QUESTIONS` and return `STATUS: NEEDS_CLARIFICATION`. Keep every task doc thin (~150 lines max; link evidence, never paste VA tables/asm).
4. Scope & Split Rules: split any task that touches >4 production files, spans >2 crates with non-trivial logic, spans multiple heavy layers, bundles unrelated behaviors, or cannot carry literal contracts + tests in ~150–180 lines. Name split sub-tasks per `docs/02_TASK_EXECUTION_FRAMEWORK.md` §6.2 (`Task-{{FEATURE_NUM}}-YY-01.md`, `-02.md`, … — max 3 numeric groups; delete superseded `[ ] Planned` 2-part file only if unused; for 3-part sub-tasks narrow the original and allocate the next free `ZZ`). Update all `git grep -n "<OLD_ID>" docs/` cross-references, `INDEX.md`, and ONLY `{{FEATURE_ID}}` + `TOTAL` rows in `MASTER_TASK_INDEX.md`.
5. Cross-Task Serialization & Scoped Verification: verify every shared file touched by ≥2 tasks in the batch is strictly ordered via `Depends on` + `Do NOT touch` (no cycles, no missing edges). Verify every task's `Done when` answers all 5 DoD questions, uses scoped verification ONLY (never `--workspace` or `--all-targets`; name exact `--lib` and `--test <target>` targets + downstream `cargo check` on public API changes), and sets accurate `Complexity` (`Medium` only when one-pass safe for Hydrogen / DeepSeek Flash V4.1).
6. Hygiene & Boundaries:
   - Documentation review & hardening ONLY: do NOT edit any `.rs` file, `Cargo.toml`, `docs/features/*.md`, or frozen `RE-FINDINGS.md`/`GHIDRA-FINDINGS.md`. Never run `git add/commit/push/checkout/merge`.
   - Workspace & path boundary: strictly inside D:\Games\Volam\RustClient. NEVER access D:\Games\Volam\Dev2021\Client2021 or anything under D:\Games\Volam\Dev2021\. Only allowed external read-only refs (strictly when required) are D:\Games\Volam\Client-2021-Offline-Original and C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe.
   - Windows PowerShell: use `;` (not `&&`) and `git grep -n` / `Select-String`. English only. Run `git status --short` and verify all modified files, symbol anchors, test target names, and index counts before finishing.

End your final response with this exact structured block:
STATUS: READY | UPDATED | SPLIT | NEEDS_CLARIFICATION | FAILED
PER_TASK_VERDICT:
- <TASK-XX-YY>: <READY | UPDATED | SPLIT_INTO_<N> | NEEDS_CLARIFICATION> (<Complexity> — 1-line summary)
MODIFIED_FILES:
- <relative path from D:\Games\Volam\RustClient, or "None">
CREATED_TASKS:
- <TASK-XX-YY-ZZ: title [Complexity: ...] (Depends on: ...) — or "None">
REMOVED_FILES:
- <relative path of superseded planned task file if deleted during split, or "None">
ISSUES_FOUND_AND_FIXED:
- <TASK-XX-YY> [CLARITY|MISLEADING|ANCHOR|SCOPE|VERIFICATION|DEPENDENCY|EVIDENCE] <what was wrong and how it was fixed — or "None">
CHECKS:
- <read-only verification command/check run>: <PASS | FAIL> (<1-line proof>)
QUESTIONS:
- <TASK-XX-YY>: <question (only if STATUS: NEEDS_CLARIFICATION, otherwise "None")>
NOTES: <1-2 line readiness summary for entry-level models (Hydrogen / DeepSeek Flash V4.1), or "None">
```
