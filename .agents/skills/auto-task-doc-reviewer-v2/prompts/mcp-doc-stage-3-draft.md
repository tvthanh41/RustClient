# Stage 3 — Draft One Slice (writes exactly one task doc)

One call per slice in `DRAFT_ORDER`, run strictly sequentially (one slice at a time). For `UPDATE` the single slice is the original task file, edited in place.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{STAGE_RULES}}` | Shared stage rules with `STAGE_NAME = Stage 3 — Draft <SLICE_ID>` | `prompts/mcp-doc-stage-common.md` |
| `{{TASK_ID}}` / `{{TASK_FILE}}` / `{{WORK_DIR}}` | Original task, same as Stage 1 | Manifest |
| `{{SLICE_ID}}` / `{{SLICE_PATH}}` | e.g. `TASK-15-36-02` / `docs/tasks/FEAT-15/Task-15-36-02.md` | Stage 2 `SLICES` |
| `{{BRANCH}}` / `{{FEATURE_ID}}` | Header branch / feature | Task header |
| `{{SIBLING_DOCS}}` | Already-drafted slice docs this slice depends on, or `None` | Stage 3 results |
| `{{FINAL_CHECKS}}` | Shared acceptance checks | Skill § Shared acceptance checks |

## Prompt

```text
{{STAGE_RULES}}

INPUTS:
1. `{{WORK_DIR}}/03-plan.md` — read the whole plan, then follow the `### {{SLICE_ID}}` section and the Fix list. The plan is binding. If it is wrong, stop with NEEDS_CLARIFICATION; do not re-plan.
2. `{{WORK_DIR}}/01-evidence.md` — verified legacy evidence slice, corrected discrepancies, and `## PAK/INI Facts` (when UI/PAK).
3. `{{WORK_DIR}}/02-facts.md` — live code truth and `## Read map` for this slice's files and symbols.
4. `{{TASK_FILE}}` — reuse its correct content.
5. Drafted sibling slices this slice depends on (use their exact declared APIs): {{SIBLING_DOCS}}
6. `docs/05_TASK_CREATION.md` §3 and `docs/ENGINEERING_QUALITY_GATE.md` §2 and §8 — only the manifest line ranges.
7. Source ranges from `02-facts.md` read map only. Re-open a range only to copy an exact signature, constructor, or test helper.

OUTPUTS: `{{SLICE_PATH}}` only. Create or overwrite it; for an in-place UPDATE, use targeted edits. Do not touch indexes, siblings or evidence; Coordinator updates those locally after drafting.

WRITE RULES:
1. Follow the §3 template exactly, with header lines `- **Branch:** {{BRANCH}}` and `- **Complexity:** [Complexity: <plan value>]`.
2. Anchor every step by file path and exact symbol (`impl Foo`, `fn bar`). Use `~line N` only as a secondary hint.
3. Replace every vague verb with literal, compilable Rust (signatures, bodies, imports, types) checked against `01-evidence.md` and `02-facts.md`. External `tests/` files can use only re-exported `pub` items. `--lib` builds without `cfg(test)`, so test-only helpers and imports belong in `mod tests`; every new production item needs a production caller in this slice.
4. Specify every call-site and existing test update (both live and upstream `Depends on` task docs) listed in `02-facts.md` for the symbols this slice changes.
5. Tests: before writing any test snippet, verify exact constructor/helper signatures (e.g. packet constructors, `economy_legacy_common` helpers, fixture builders) against live code or `02-facts.md` — never guess helper names or parameter order, and verify that the chosen test harness/constructor actually initializes every subsystem the test exercises (e.g. world/screen layouts, widget bindings, VFS/PAK mounts), not just that it compiles. Give exact file, test names, fixture values, action order, intermediate values, unoccluded PAK cells (per `01-evidence.md`), and observable assertions. If the target test file is >1,500 lines, use a new test file.
6. Verification is scoped only: `cargo test -p <crate> --lib ...` / `--test <verified target>`, `cargo clippy -p <crate> --lib --test <target> -- -D warnings`, `cargo fmt -p <crate> -- --check`, plus `cargo check -p <dependent>` when a public API changes. Never `--workspace` or `--all-targets`. Every Step ends with PowerShell `Run:` / `Expect:`.
7. Cover unknowns with an explicit `STOP` condition. Link evidence instead of pasting it. Aim for ~150 lines, max ~180. `Done when` answers the 5 DoD questions with checkable boxes.
8. Code comments explain why, in one line; deferred work only as `// TODO({{FEATURE_ID}}-YY[-ZZ])`.

SELF-CHECK (on the final text of `{{SLICE_PATH}}`; fix failures before replying):
{{FINAL_CHECKS}}
- Check literal Rust snippets against warn-by-default `clippy -D warnings` lints (e.g. `manual_range_contains`, `dead_code`, `unused_imports`).
- Dry-run any `Pre-flight` zero-hit `git grep`/`Select-String` pattern against live `crates/` to confirm it does not match unrelated existing symbols.
- Every path, symbol, constructor/helper, test target and `Depends on` ID exists in live code, in `02-facts.md` as NEW, or in an upstream or sibling doc.

Reply with ONLY this block:
STATUS: DRAFTED | NEEDS_CLARIFICATION | FAILED
DOC: {{SLICE_PATH}} (<N> lines)
COMPLEXITY: <value>
DECLARED_APIS: <pub items this slice introduces that later slices may use, or None>
SELF_CHECK:
- <check>: PASS | FAIL (<one-line proof>)
QUESTIONS:
- <question, or None>
NOTES: <one line or None>
```
