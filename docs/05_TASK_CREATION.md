# Task Creation Process

How task documents are written. **Read this document only when your job is to
create tasks** — typically the Architect (strong model) after a feature review
has produced evidence, or after a task review has produced findings.

Other agent roles do not read this document:

| Your job | Read instead |
| :--- | :--- |
| Implement a task | [`02_TASK_EXECUTION_FRAMEWORK.md`](02_TASK_EXECUTION_FRAMEWORK.md) + your task document |
| Review one task's output | [`03_REVIEW_PROCESS.md`](03_REVIEW_PROCESS.md) |
| Review a whole feature | [`04_FEATURE_REVIEW_PROCESS.md`](04_FEATURE_REVIEW_PROCESS.md) |
| Execute a research task | [`06_RESEARCH_TASK_FRAMEWORK.md`](06_RESEARCH_TASK_FRAMEWORK.md) |

---

## 1. Inputs and Outputs

- **Inputs:** evidence files in [`docs/evidence/`](evidence/) (the findings),
  the feature document (`docs/features/FEAT-XX-*.md`), and — for remediation
  tasks — the findings recorded by a review.
- **Outputs:** task documents in `docs/tasks/FEAT-XX/Task-XX-YY[-ZZ].md`
  written **only** in the format of section 3 below, plus the feature
  `INDEX.md` rows for the new tasks (status rules live in
  [`02_TASK_EXECUTION_FRAMEWORK.md`](02_TASK_EXECUTION_FRAMEWORK.md) section 6).
- If the evidence needed for a task does not exist yet, create the evidence
  file first (rules: [`evidence/README.md`](evidence/README.md)). Never bury
  new findings inside a task document.

## 2. Decomposition Rules

1. **One task = one cohesive behavior or seam**, typically 1–4 production files
   plus 1 test file. Split by layer when a change spans layers:
   wire/types → core state/logic → handler integration → seam tests.
2. **Sequence shared files.** If two tasks edit the same file, order them in
   `Depends on` and say so; never issue them as parallel work.
3. **Every new task document must be a standalone execution specification.**
   An entry-level model such as Hydrogen, Helium, or DeepSeek V4.1 Flash must
   be able to implement and verify the task in one pass using the task document
   as its only source of task-specific instructions, with access to the
   repository and the named tools and fixtures. State the prerequisites, exact
   files and symbols, ordered changes, literal code contracts, required behavior
   and edge cases, and verification commands with expected results. Resolve
   decisions needed for the planned steps before handoff. State the STOP
   conditions, including any `U-n` and its owning task if it could block a step.
   Include the minimum facts from evidence needed to execute each step and cite
   their source for traceability. If the instructions cannot fit in one
   cohesive task, split it.
4. **Size cap: ~150 lines per task document.** If it grows past that, the
   overflow is almost always evidence or history — move evidence to
   `docs/evidence/`, and let git carry history.
5. **No verdict retelling.** A remediation task names its finding ID and
   links the review record; it does not paste the parent review's verdicts
   or sibling findings.
6. **Plan gate:** after creating the task set for a feature, stop and present
   it for user approval before any implementation starts (AGENTS.md Step 4).
7. **One test file per subject; split at ~1,500 lines.** A task's tests go in
   the test file for their subject (`crates/<crate>/tests/<subject>_tests.rs`).
   If that file already exceeds roughly 1,500 lines — or the task's tests
   would push it past that — the ticket must instead name a **new** test file
   for the subject, with shared fixtures in a `<subject>_common/mod.rs`
   module beside it. Never append a new subject's tests to an unrelated
   large test file just because it exists.

## 3. Task Document Format (THE single template)

Every task document — planned or remediation — uses exactly this structure.
Do not copy the format from older task documents; they predate it.

````markdown
# TASK-XX-YY[-ZZ]: <Imperative title — what will be true when done>

- **Status:** [ ] Planned
- **Origin:** Planned (FEAT-XX) | Remediation of TASK-XX-YY, Finding <ID>
- **Branch:** feat/FEAT-XX-<name>
- **Estimate:** <X>h — stop and re-plan before exceeding <Y>h
- **Depends on:** TASK-XX-YY (must be Completed) | None
- **Evidence:** [docs/evidence/<file>.md](../../evidence/<file>.md) — cite the rows or sections behind the requirements stated in this task

## Goal
<2 sentences maximum: what changes, and why. No history, no verdicts.>

## STOP — report back, do not improvise, if:
- <e.g. Binary SHA-256 does not match the evidence header>
- <e.g. A literal snippet below does not match the code at its anchor symbol>
- <e.g. Behavior <…> is needed but is U-n, owned by TASK-XX-YY>

## Pre-flight
1. `git status` clean; on the branch above.
2. <Required tool or fixture, its path or setup, and the exact check and expected result.>

## Steps
### Step 1 — `crates/<crate>/src/<file>.rs`, symbol `<fn_or_struct>`
<One action: replace / add / rename. Literal code, including the exact
`///` doc comment with its VA citation:>

```rust
<exact code the worker should end up with>
```

Run: `cargo test -p <crate> --test <target> <filter>`
Expect: <n passed, 0 failed — or the exact observable result>

### Step 2 — <next file/symbol, same pattern>

## Do NOT touch
- <file / struct / opcode / sibling task's scope, with its owning task ID>

## Done when
- [ ] <Observable outcome 1, with concrete values>
- [ ] Test `<test_name>` passes (production caller: `<caller -> callee>`)
- [ ] Scoped tests pass: `cargo test -p <crate> --lib` and `cargo test -p <crate> --test <affected_target>...` (list every affected target, including sibling targets covering touched modules and downstream targets if a public API changed)
- [ ] Scoped lint & format clean: `cargo clippy -p <crate> --lib --test <affected_target>... -- -D warnings` (plus `cargo check -p <dependent>` if a public API changed) and `cargo fmt -p <crate> -- --check`
- [ ] Sweep: `<symbol>` in `crates/` returns only <allowed hits>
- [ ] No field/state is written but never read (or it is anchored `TODO(FEAT-XX-YY-ZZ)` + owned `U-n`)

## Log (one line per work session, maximum 5)
- YYYY-MM-DD: <agent> — <did X; tests Y green; commit <hash>>
````

### Format notes for the author

- **Steps are numbered and ordered**; one file/symbol per step; each step
  ends in a check (`Run` / `Expect`) whenever it can fail silently.
- **A Step that adds or edits tests names its exact target test file**
  (rule 2.7): the existing subject file, or a new one when the size rule
  applies — never just "the tests".
- **Name the exact affected test targets in `Done when`**
  ([`ENGINEERING_QUALITY_GATE.md`](ENGINEERING_QUALITY_GATE.md) §8): list
  the task's primary test target, any sibling test target whose
  production module the task modifies, and any downstream affected
  crate/target if a public API changes. Do **not** put
  `cargo test --workspace` or `cargo clippy --workspace --all-targets`
  in routine task tickets — full workspace verification runs at Feature
  Review (`04_FEATURE_REVIEW_PROCESS.md`), except for tickets that
  explicitly modify workspace-wide infrastructure.
- **Anchor by symbol name**, not line number. Line numbers rot; symbols
  are what the worker can search for. A `~line N` hint is allowed but
  never as the only anchor.
- **"Done when" replaces free-text DoD answers.** The five DoD questions
  (owner: [`ENGINEERING_QUALITY_GATE.md`](ENGINEERING_QUALITY_GATE.md)
  section 2) must be answerable from the checked boxes: production caller
  named, seam test named, observable values stated, unread state excluded,
  doc comments included literally in the step code.
- **STOP conditions are part of the spec**, not a failure of it. Writing
  them is how the architect's judgment protects the worker's pass.
- Review-derived tasks add one thing only: the `Origin` line and, in
  `Do NOT touch`, the sibling findings explicitly excluded.

## 4. After Creating Tasks

1. Check each draft as if the implementer received only the task document and
   access to the repository and named tools and fixtures. Confirm they can
   identify what to change, perform every step, verify completion, and recognize
   when to stop without opening another specification, reading review history,
   or asking for clarification. Fill any gaps before adding the task to the index.
2. Add one row per task to `docs/tasks/FEAT-XX/INDEX.md` (status
   `[ ] Planned`) and update the counts in `docs/tasks/MASTER_TASK_INDEX.md`
   — counts and navigation only, per AGENTS.md ownership rules.
3. Present the task list (IDs, titles, order, dependencies) at the plan
   gate and stop. Implementation begins only after user approval.
