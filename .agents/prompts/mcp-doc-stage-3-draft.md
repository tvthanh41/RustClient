# Stage 3 — Draft One Slice (writes exactly one task doc)

One call per slice in `DRAFT_ORDER`. For `UPDATE` the single slice is the original task file, edited in place. Slices whose dependencies are already drafted can run in parallel (max 4 tabs).

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{STAGE_RULES}}` | Shared stage rules with `STAGE_NAME = Stage 3 — Draft <SLICE_ID>` | `mcp-doc-stage-common.md` |
| `{{TASK_ID}}` / `{{TASK_FILE}}` / `{{WORK_DIR}}` | Original task, same as Stage 1 | Manifest |
| `{{SLICE_ID}}` / `{{SLICE_PATH}}` | e.g. `TASK-15-36-02` / `docs/tasks/FEAT-15/Task-15-36-02.md` | Stage 2 `SLICES` |
| `{{BRANCH}}` / `{{FEATURE_ID}}` | Header branch / feature | Task header |
| `{{SIBLING_DOCS}}` | Already-drafted slice docs this slice depends on, or `None` | Stage 3 results |
| `{{PAK_FILE}}` | `01b-pak.md` path, or `None` | Stage 1b |
| `{{FINAL_CHECKS}}` | Shared acceptance checks | Skill § Shared acceptance checks |

## Prompt

```text
{{STAGE_RULES}}

INPUTS:
1. `{{WORK_DIR}}/02-plan.md` — read the whole plan, then follow the `### {{SLICE_ID}}` section and the Fix list. The plan is binding. If it is wrong, stop with NEEDS_CLARIFICATION; do not re-plan.
2. `{{WORK_DIR}}/01-facts.md` — live truth. Use its read map entries for this slice's files and symbols. PAK facts: {{PAK_FILE}}.
3. `{{TASK_FILE}}` — reuse its correct content.
4. Drafted sibling slices this slice depends on (use their exact declared APIs): {{SIBLING_DOCS}}
5. `docs/05_TASK_CREATION.md` §3 and `docs/ENGINEERING_QUALITY_GATE.md` §2 and §8 — only the manifest line ranges.
6. Source ranges from the read map only. Re-open a range only to copy an exact signature or anchor.

OUTPUTS: `{{SLICE_PATH}}` only. Create or overwrite it; for an in-place UPDATE, use targeted edits. Do not touch indexes, siblings or evidence; Stage 4 owns them.

WRITE RULES:
1. Follow the §3 template exactly, with header lines `- **Branch:** {{BRANCH}}` and `- **Complexity:** [Complexity: <plan value>]`.
2. Anchor every step by file path and exact symbol (`impl Foo`, `fn bar`). Use `~line N` only as a secondary hint.
3. Replace every vague verb with literal, compilable Rust (signatures, bodies, imports, types) checked against facts. External `tests/` files can use only re-exported `pub` items. `--lib` builds without `cfg(test)`, so test-only helpers and imports belong in `mod tests`; every new production item needs a production caller in this slice.
4. Specify every call-site and existing test update listed in facts for the symbols this slice changes.
5. Tests: give the exact file, function names, fixture values, action order, intermediate values when order matters, and observable assertions. If the target test file is over ~1,500 lines, use a new test file.
6. Verification is scoped only: `cargo test -p <crate> --lib ...` / `--test <verified target>`, `cargo clippy -p <crate> --lib --test <target> -- -D warnings`, `cargo fmt -p <crate> -- --check`, plus `cargo check -p <dependent>` when a public API changes. Never `--workspace` or `--all-targets`. Every Step ends with PowerShell `Run:` / `Expect:`.
7. Cover unknowns with an explicit `STOP` condition. Link evidence instead of pasting it. Aim for ~150 lines, max ~180. `Done when` answers the 5 DoD questions with checkable boxes.
8. Code comments explain why, in one line; deferred work only as `// TODO({{FEATURE_ID}}-YY[-ZZ])`.

SELF-CHECK (on the final text of `{{SLICE_PATH}}`; fix failures before replying):
{{FINAL_CHECKS}}
- Every path, symbol, test target and `Depends on` ID exists in live code, in facts as NEW, or in an upstream or sibling doc.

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
