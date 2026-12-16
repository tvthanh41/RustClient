# MCP Prompt Template — Review, Clarify & Split Task Docs (Entry-Level Readiness Gate)

Template for `gemini-web-bridge` `submit_task` prompts that review **existing** task
documents (`docs/tasks/FEAT-XX/Task-XX-YY[-ZZ].md`), fix unclear or misleading points
directly in the task doc(s), and split oversized tasks into smaller atomic tasks so that
entry-level models (such as **Hydrogen** and **DeepSeek Flash V4.1**) can execute each
resulting ticket literally in one pass with zero guesswork.

The MCP workspace agent does not load `AGENTS.md`, rules, or skills, so the prompt
carries the project context and worker rules itself.

Responsibility split: the MCP reviewer audits against the **live codebase** and cited
evidence, edits/splits the task doc(s) (plus downstream task links, `INDEX.md`, and
`MASTER_TASK_INDEX.md` when needed), and leaves all changes uncommitted; the
**Coordinator** (you) reviews the diff and commits.

## How to use

1. Pick the template:
   - **Template A — Review, Clarify & Split One Task Doc** (recommended default; deep,
     focused audit of one ticket, and rerun with `[OPTIONAL: CLARIFICATIONS]` if a prior
     run returned `STATUS: NEEDS_CLARIFICATION`).
   - **Template B — Review, Clarify & Split a Batch of Task Docs** (for 2–4 tightly
     coupled planned tasks in dependency order inside one feature; prefer Template A for
     large or complex tasks).
2. Replace every `{{PLACEHOLDER}}` using the **Placeholder guide**.
3. Keep or delete the `[OPTIONAL: …]` blocks (delete the markers too).
4. Check that no `{{` or `[OPTIONAL` is left in the prompt.
5. Submit with `wait: false`, `strict_model: true`, `close_tab_on_complete: true`, and a
   high-reasoning reviewer model (`<Neon>` or `<Carbon>` — **never** an entry-level model
   like Hydrogen or DeepSeek Flash V4.1; a strong model must harden the ticket *for*
   entry-level executors).
6. Route the verdict:
   - `STATUS: READY` → no doc edits needed; ticket is ready for entry-level implementation.
   - `STATUS: UPDATED` → inspect `git diff`, verify the clarified task doc, and commit.
   - `STATUS: SPLIT` → inspect `git status` / `git diff` (new sub-tasks, downstream refs,
     `INDEX.md`, `MASTER_TASK_INDEX.md`), present/confirm if plan changed materially, and
     commit.
   - `STATUS: NEEDS_CLARIFICATION` → answer `QUESTIONS` from specs/user, then rerun
     Template A with `[OPTIONAL: CLARIFICATIONS]` filled.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{TASK_ID}}` | Template A: e.g. `TASK-14-14` | Task doc title |
| `{{TASK_TITLE}}` | Template A: Task title, e.g. `Wire All 10 Unwired CraftCatalog Tables ...` | Task doc title |
| `{{TASK_FILE}}` | Template A: e.g. `docs/tasks/FEAT-14/Task-14-14.md` | Feature `INDEX.md` |
| `{{TASK_LIST}}` | Template B only: bullet list of `TASK-XX-YY` + relative path in dependency order | Feature `INDEX.md` |
| `{{FEATURE_ID}}` | e.g. `FEAT-14` | Task doc header / folder |
| `{{FEATURE_NUM}}` | Two-digit number, e.g. `14` | Same |
| `{{BRANCH}}` | Expected target branch in task headers, e.g. `feat/FEAT-23-full-legacy-parity` | Task doc `Branch:` line |
| `{{EVIDENCE_FILES}}` | `docs/evidence/<file>.md §…` as listed in the task header(s), or `None` | Task doc `Evidence:` line |
| `{{RELEVANT_FILES}}` | Production + test files named in the task's `Pre-flight`/`Steps`/`Do NOT touch` (paths only) | Task doc `Steps` / `Files` |
| `{{REFERENCE_DOCS}}` | Extra reference-doc sentence (see quick picks below), or delete the line | Quick picks below |
| `{{DATE}}` | Today, `YYYY-MM-DD` (needed only if `[OPTIONAL: RE]` is kept, for evidence addendum headings) | — |
| `{{CLARIFICATIONS}}` | Rerun only: numbered Q→A pairs answering prior `QUESTIONS`, or itemized follow-up audit issues to fix | Coordinator / auditor / user reply |

**`{{REFERENCE_DOCS}}` quick picks** (paths + descriptions only, never pasted contents):

- Default (already included in `READ FIRST` below): delete the `{{REFERENCE_DOCS}}` line.
- Task references binary VAs, `z_unpacked.exe`, DLL offsets, or RE findings that may need
  spot-checking: set `{{REFERENCE_DOCS}}` to:
  `Additional reference docs (read only the sections you need): docs/REVERSE_ENGINEERING_WORKFLOW.md — Mandatory RE protocol: binary inventory, canonical z_unpacked.exe, packing-evidence rules, multi-encoding (ASCII/UTF-16LE/GBK) scans, and the negative-result rule.`
  and keep the `[OPTIONAL: RE]` block.

---

## Template A — Review, Clarify & Split One Task Doc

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
- Entry-level executors fail when a task doc contains: (a) vague verbs ("wire", "handle", "expose", "mirror") without literal Rust signatures/bodies/types/imports, (b) stale line numbers or mismatched symbol/field names vs live `crates/`, (c) misleading `Done when` / sweep / caller claims (e.g., asserting a future downstream task's consumer already exists), (d) unpinned edge cases or implicit `Cargo.toml` edits, (e) invalid/broad verification commands (`--workspace`, `--all-targets`, wrong test target name), or (f) oversized multi-layer/multi-concern scope.
- Your job: audit `{{TASK_FILE}}` against the LIVE codebase and cited evidence. If it is already clear and right-sized, leave it untouched (`READY`). If anything is unclear, incomplete, stale, or misleading, fix and harden `{{TASK_FILE}}` directly (`UPDATED`). If its scope is too large for an entry-level model, split it into smaller atomic tasks and update all indexes/references (`SPLIT`).

READ FIRST (batch independent reads in parallel):
1. `{{TASK_FILE}}` — the task doc under review.
2. `docs/05_TASK_CREATION.md` — mandatory decomposition rules (§2), THE single task template (§3), and index rules (§4).
3. `docs/02_TASK_EXECUTION_FRAMEWORK.md` §6 only — task/sub-task naming & ID allocation rules.
4. `docs/ENGINEERING_QUALITY_GATE.md` §2 (5 DoD questions) and §8 (scoped verification policy).
5. `docs/tasks/{{FEATURE_ID}}/INDEX.md` — sibling task IDs, dependencies, Complexity column, and index layout.
6. Cited evidence (read ONLY the cited sections): {{EVIDENCE_FILES}}
7. Live Rust files referenced by the task: {{RELEVANT_FILES}}
{{REFERENCE_DOCS}}

[OPTIONAL: CLARIFICATIONS — keep only when rerunning after NEEDS_CLARIFICATION or audit follow-up]
CLARIFICATIONS / FOLLOW-UP CORRECTIONS (authoritative — apply to the current task doc):
{{CLARIFICATIONS}}
[/OPTIONAL]

[OPTIONAL: RE — keep only if the task cites VAs/binary behavior that needs spot-checking]
REVERSE ENGINEERING (read-only verification):
- Use the REA MCP server ("rea"). Canonical binary: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (19,681,280 bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) — never another copy.
- `open_binary`, verify SHA-256 via `binary_session`, prefer instant tools (`inspect_with_objdump`, `search_strings`, `read_bytes`, `execute_rizin_command`), then Ghidra-backed `analyze_function` / `procedure_pseudo_code` / `xrefs` (never cancel an in-flight Ghidra call).
- Any new or corrected binary finding goes ONLY as a dated `## Addendum ({{DATE}})` on the cited `docs/evidence/` file — never inside the task doc, never rewriting original evidence text.
[/OPTIONAL]

AUDIT & HARDENING CHECKLIST (execute ALL 6 checks against the LIVE codebase & evidence):

Check 1 — Live Codebase Reality & Anti-Misleading Audit:
- Inspect EVERY cited production file, test file, struct, enum, field name, tuple index, visibility, method signature, re-export, and `Cargo.toml` dependency in `crates/`.
- Fix every mismatch, stale symbol, or stale line number. Anchor every step by exact symbol name (`impl Foo`, `fn bar`, `pub struct Baz`); `~line N` is allowed only as a secondary hint, never the sole anchor.
- Verify `Depends on`: confirm prerequisite tasks/APIs are either already merged in `crates/` or explicitly listed in `Depends on` + `STOP`.
- Verify target test file line counts (`docs/05_TASK_CREATION.md` §2.7): if the target test file already exceeds ~1,500 lines (or adding the task's tests would push it past ~1,500 lines), name a NEW test file (and shared `<subject>_common/mod.rs` if needed).
- Eliminate EVERY misleading statement:
  - Contradictions between `Goal`, `Steps`, `Do NOT touch`, and `Done when`.
  - False "already wired" or "caller exists" claims (if the production consumer lives in a later task `TASK-AA-BB`, say so explicitly — e.g. `production consumer: TASK-AA-BB; exercised in unit tests here` — and never write a sweep assertion that expects `TASK-AA-BB` callers to exist before `TASK-AA-BB` runs!).
  - Hidden work not listed in `Steps` (e.g., missing `pub use` re-export, missing `Cargo.toml` dep, missing enum arm in a `match`).

Check 2 — Entry-Level Executability Bar (Hydrogen & DeepSeek Flash V4.1):
- Read every Step as if you were an entry-level model with zero tribal knowledge. Could you execute it literally in ONE pass without guessing?
- Replace every vague instruction ("expose typed lookups", "add validation", "mirror fields", "add tests") with:
  - Exact file path + exact anchor symbol + exact edit action (add / replace / update / re-export).
  - Literal Rust code blocks (exact signatures, derives, visibility, `#[must_use]`, field/variant names, return types, imports/re-exports, and concise 1-line *why* comments citing `// See docs/evidence/<file>.md`).
  - Explicit edge-case contracts: ordering/tie-breaking (e.g., unsorted slices vs sorted lookup), empty/zero/out-of-range inputs, exact error variants, encoding rules (TCVN3/GBK/UTF-8), and ownership/borrowing details.
  - Concrete test specifications: exact test function names, exact target test file, concrete inputs/fixtures (real VFS/PAK vs synthetic), and exact assertions on observable values (never tautological/fake assertions that would still pass if the implementation were deleted).
  - Working per-step `Run:` and `Expect:` checks (Windows PowerShell syntax, verified Cargo package and `--test <target>` names).

Check 3 — Evidence Fidelity & Anti-Guessing:
- Cross-check wire layouts, opcodes, VAs, table paths/columns, and constants in the task doc against the cited `docs/evidence/` sections.
- NEVER invent or guess legacy behavior to make a step look concrete. If clarifying an ambiguity requires unverified protocol/binary/domain rules absent from both evidence and live code (and not resolvable via `[OPTIONAL: RE]`), either guard it with an explicit `U-n` `STOP` condition (if owned by another task) or STOP and return `STATUS: NEEDS_CLARIFICATION` with exact questions.
- Keep task docs thin (~150 lines max per `docs/05_TASK_CREATION.md` §2.4): link evidence sections, never paste VA tables, assembly dumps, or history prose.

Check 4 — Scope Assessment & Split Criteria (`docs/05_TASK_CREATION.md` §2):
- **Split the task if ANY of these trigger:**
  1. Touches `> 4` production files or spans `> 2` crates with non-trivial logic in each.
  2. Spans multiple architectural layers that should be sequenced (e.g., wire/types → core state/logic → session/handler wiring → UI/rendering → seam tests) where each layer has substantial work.
  3. Bundles 2+ loosely coupled behaviors, subsystems, tables, or UI flows that can be delivered and verified independently.
  4. Cannot be written with full literal code contracts + concrete tests within `~150–180` lines (or `> 4–5` substantial Steps) without compressing steps back into vague prose.
  5. Mixes high-judgment RE/architecture changes with routine implementation (split out the clean `Complexity: Medium` slice(s) from the `Complexity: High` slice).
- **Mandatory Split Procedure (follow EVERY step when splitting):**
  1. **Naming (`docs/02_TASK_EXECUTION_FRAMEWORK.md` §6.2 — max 3 numeric groups, NEVER a 4th):**
     - If `{{TASK_ID}}` is a 2-part planned task (`TASK-XX-YY`, file `Task-XX-YY.md`, status `[ ] Planned`, no completed log/history): create `docs/tasks/{{FEATURE_ID}}/Task-{{FEATURE_NUM}}-YY-01.md`, `Task-{{FEATURE_NUM}}-YY-02.md`, … (using the next free zero-padded `ZZ` in the `XX-YY` family if any sub-tasks already exist) and delete the superseded `{{TASK_FILE}}`.
     - If `{{TASK_ID}}` is already a 3-part sub-task (`TASK-XX-YY-ZZ`): keep `{{TASK_FILE}}` narrowed to slice 1, and create new sibling files using the next free zero-padded `ZZ` in the same `XX-YY` family (NEVER `XX-YY-ZZ-01`).
  2. **Cohesive, green-at-every-step slices:** each resulting task must compile cleanly and pass its own scoped tests independently. Strictly serialize any shared files via `Depends on`, add matching `STOP` conditions, and list sibling slices' scopes in `Do NOT touch`.
  3. **Harden every split task** to the full Check 1–5 entry-level bar (literal code contracts, `~150` lines max, exact §3 template, accurate `Complexity`).
  4. **Update all cross-references:** run `git grep -n "{{TASK_ID}}" docs/` and update every downstream task's `Depends on`, `Do NOT touch`, or `Done when` (and `INDEX.md` `Depends on` cells) to point to the exact new sub-task ID(s) it actually depends on. If a cited `docs/evidence/*.md` header `Used by:` lists `{{TASK_ID}}`, update that header line only (never rewrite evidence body text).
  5. **Update indexes (navigation & counts ONLY — no prose/history):**
     - Update `docs/tasks/{{FEATURE_ID}}/INDEX.md`: replace the superseded planned row (or append new sibling rows for a 3-part split), keeping exact table formatting, and recompute `Total` and `Planned`.
     - Update ONLY the `{{FEATURE_ID}}` row and `TOTAL` row of `docs/tasks/MASTER_TASK_INDEX.md` with exact arithmetic. Change nothing else in that file.

Check 5 — Quality Gate, `Done when`, Complexity & Template Compliance:
- Verify every resulting task doc matches `docs/05_TASK_CREATION.md` §3 verbatim, including `- **Complexity:** [Complexity: Medium]` or `[Complexity: High]` (append `— do not assign to Hydrogen` only if RE or deep cross-crate judgment remains unavoidable) and `- **Branch:** {{BRANCH}}`.
- Verify `Done when` answers all 5 DoD questions (`docs/ENGINEERING_QUALITY_GATE.md` §2): concrete observable values, named production caller (or explicit downstream consumer task ID), named seam test + file, valid sweep check (that passes immediately after this task completes), and no unread/write-only state.
- Verify `Done when` uses **scoped verification ONLY** (`docs/ENGINEERING_QUALITY_GATE.md` §8):
  - `cargo test -p <crate> --lib` and/or `cargo nextest run -p <crate> --test <target>` (explicitly naming primary + every sibling affected `--test <target>`).
  - Scoped `cargo clippy -p <crate> --lib --test <target>... -- -D warnings` (plus `cargo check -p <dependent>` if a public API changes).
  - `cargo fmt -p <crate> -- --check`.
  - **Replace** any `--workspace` or `--all-targets` command in routine tasks with exact scoped targets (verify every `--test <target>` filename exists under `crates/<crate>/tests/`).

Check 6 — Self-Verification & Hygiene:
- Confirm every file path, symbol name, test target name, and `Depends on` task ID in the final task doc(s) exists (via `git grep -n` / directory listing).
- If `INDEX.md` or `MASTER_TASK_INDEX.md` was edited, double-check all counts and links.
- Run `git status --short` and `git diff --stat`: confirm ZERO Rust files (`.rs`), `Cargo.toml`, feature docs (`docs/features/*.md`), or frozen `RE-FINDINGS.md`/`GHIDRA-FINDINGS.md` were modified, and NO git commits were created.

EXECUTION RULES (mandatory — these replace the project's agent rules file you cannot see):
1. Run autonomously to completion — do not pause for confirmation unless a genuine spec gap triggers `STATUS: NEEDS_CLARIFICATION`.
2. Documentation review & hardening ONLY: do NOT edit any Rust source/test files, `Cargo.toml`, `docs/features/*.md`, or frozen `docs/tasks/FEAT-*/RE-FINDINGS.md` / `GHIDRA-FINDINGS.md`. Never run `git add/commit/push/checkout/merge`.
3. Workspace & path boundary: work strictly inside D:\Games\Volam\RustClient. Do NOT access, read, search, run commands against, or cite unrelated external directories (in particular, NEVER access D:\Games\Volam\Dev2021\Client2021 or anything under D:\Games\Volam\Dev2021\ — that folder is unrelated to this repository). The ONLY allowed external read-only references (strictly when required by cited evidence or the RE block) are the canonical client directory D:\Games\Volam\Client-2021-Offline-Original and the canonical unpacked binary C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe.
4. Windows shell: use PowerShell `;` (not `&&`) and `git grep -n` or `Select-String` (`rg` may be unavailable).
5. English only: write all task doc prose and embedded Rust comments in English (keep legacy game terms/resource paths verbatim). Code comments in literal snippets explain *why* only (1 line default; cite evidence as `// See docs/evidence/<file>.md`; no task narratives or commented-out code; deferred work only as `// TODO({{FEATURE_ID}}-YY[-ZZ])`).
6. Update `docs/tasks/{{FEATURE_ID}}/INDEX.md` if you split the task OR if you changed its title, `Complexity`, or `Depends on`. Leave `MASTER_TASK_INDEX.md` untouched unless total/planned counts changed.

End your final response with this exact structured block:
STATUS: READY | UPDATED | SPLIT | NEEDS_CLARIFICATION | FAILED
DECISION: KEEP_AS_IS | CLARIFIED_IN_PLACE | SPLIT_INTO_<N>_TASKS | BLOCKED
COMPLEXITY_RECOMMENDATION: <Medium | High | High (do not assign to Hydrogen) — or per-subtask list if SPLIT>
MODIFIED_FILES:
- <relative path from D:\Games\Volam\RustClient, or "None">
CREATED_TASKS:
- <TASK-XX-YY-ZZ: title [Complexity: ...] (Depends on: ...) — or "None">
REMOVED_FILES:
- <relative path of superseded planned task file if deleted during split, or "None">
ISSUES_FOUND_AND_FIXED:
- [CLARITY|MISLEADING|ANCHOR|SCOPE|VERIFICATION|DEPENDENCY|EVIDENCE] <what was wrong and how it was fixed — or "None">
CHECKS:
- <read-only verification command/check run>: <PASS | FAIL> (<1-line proof>)
QUESTIONS:
- <question 1 (only if STATUS: NEEDS_CLARIFICATION, otherwise "None")>
NOTES: <1-2 line readiness summary for entry-level models (Hydrogen / DeepSeek Flash V4.1), or "None">
```

---

## Template B — Review, Clarify & Split a Batch of Task Docs

Use only for a small ordered chain (2–4 planned tasks in the same feature) so shared-file
sequencing, cross-task dependencies, and index arithmetic stay consistent in one pass.
For large or complex tasks, run **Template A** one task at a time.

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
{{REFERENCE_DOCS}}

[OPTIONAL: CLARIFICATIONS — keep only when rerunning after NEEDS_CLARIFICATION or audit follow-up]
CLARIFICATIONS / FOLLOW-UP CORRECTIONS (authoritative — apply to the current task doc(s)):
{{CLARIFICATIONS}}
[/OPTIONAL]

[OPTIONAL: RE — keep only if any task cites VAs/binary behavior that needs spot-checking]
REVERSE ENGINEERING (read-only verification):
- Use the REA MCP server ("rea"). Canonical binary: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (19,681,280 bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) — never another copy.
- `open_binary`, verify SHA-256 via `binary_session`, prefer instant tools (`inspect_with_objdump`, `search_strings`, `read_bytes`, `execute_rizin_command`), then Ghidra-backed `analyze_function` / `procedure_pseudo_code` / `xrefs` (never cancel an in-flight Ghidra call).
- Any new or corrected binary finding goes ONLY as a dated `## Addendum ({{DATE}})` on the cited `docs/evidence/` file — never inside a task doc, never rewriting original evidence text.
[/OPTIONAL]

AUDIT & HARDENING RULES (apply ALL 6 checks to every listed task, plus cross-task consistency):
1. Live Codebase Reality & Anchors: inspect every cited file/symbol/signature/field/test file in `crates/`. Anchor by exact symbol name (`~line N` hint only). Apply the ~1,500-line test file split rule (`docs/05_TASK_CREATION.md` §2.7). Eliminate every misleading claim (contradictions, false production-caller or premature sweep assertions expecting later tasks' code, hidden `Cargo.toml`/`pub use` edits).
2. Entry-Level Executability (Hydrogen / DeepSeek Flash V4.1): replace vague prose with literal Rust code blocks (exact signatures, derives, types, visibility, imports/re-exports, 1-line *why* comments citing evidence), explicit edge-case behavior, exact test names + target files + observable assertions, and working PowerShell `Run:`/`Expect:` checks.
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
