# Engineering Quality Gate (ENGINEERING QUALITY GATE)

> **Status:** MANDATORY — Applies to **every** task, every feature, and every agent.
> **Enacted:** `2026-11-08` following the FEAT-10 incident (see §1).
> **Referenced by:** [`AGENTS.md`](../AGENTS.md), [`GEMINI.md`](../GEMINI.md), [`docs/tasks/TASK_TEMPLATE.md`](tasks/TASK_TEMPLATE.md).

---

## 1. Why This Document Exists (Real Incident, Not Theory)

`FEAT-10` (DawnUI) was merged with the declaration **"10/10 tasks ✅"**, `cargo test` **315 tests passing, 0 failed**,
and `clippy -D warnings` completely clean. Immediately afterward, `Task-10-11` uncovered **8 real bugs**, including 4 Critical/High severity bugs that prevented users from interacting with the UI.

Root-cause analysis revealed **4 recurring failure mechanisms** (not "sloppy line-by-line coding"):

| # | Mechanism | Manifestation in FEAT-10 |
| :--- | :--- | :--- |
| **A** | **Orphaned Capability** — Complete implementation + tests exist, but **no caller** at the final assembly layer | `UiTree::dispatch` (window drag), `ButtonInteraction::tick` (hold repeat), `append_edit_overlay` (caret), `TooltipManager::visible` (tip box), `UiQuad::stretch` (scaling), `AtlasEntry` offset |
| **B** | **Two Sources of Truth** — Same state stored in 2 places, manually synchronized ⇒ drift | `screens: Vec<OpenScreen>` **and** `ScreenStack`; `UiTree` **and** `ButtonInteraction` both tracking pressed/hover state |
| **C** | **Patching at Point of Detection Without Invariant Scanning** | Duplicate `WidgetId(0,0)` was known, `ScreenId` was created, but only 1 of 3 call sites was updated; `remove_root(WidgetId)` was left untouched |
| **D** | **Self-Referential / Bug-Locking Tests** — Tests written **from the code** rather than from the specification | Asserting `screens().len()` decreased as "success"; `assert!(tree.pressed().is_none())` passed only because `dispatch` was never wired; `assert_eq!(clip, absolute)` locked in incorrect clipping |

**Core Conclusion:** *Green tests do NOT prove the feature works.* Tests only prove that "what I remembered to check didn't crash". Therefore, the following **mandatory quality gate** is strictly enforced.

---

## 2. Definition of Done — 5 Mandatory Questions Before Checking `[x]`

Every task, before checking an AC and creating a commit, **must provide concrete evidence** (recorded in the "DoD Evidence" section of the task doc, not just asserting "done"):

1. **Who calls this API in production?**
   - Provide the **real call chain**: `main → A::f → B::g`. If only tests or examples invoke it ⇒ it is an **orphaned capability** and is **NOT done**.
   - Verification commands: `rg "function_name\(" crates/<crate>/src` and `rg "function_name\(" crates/*/examples crates/*/tests`.
2. **Is there a test at the correct assembly layer?**
   - When a bug resides at a **seam**, the test must span that **seam**. Low-level unit tests only prove isolated pieces, not system integration.
   - Layer hierarchy: `unit` (within `src`, pure logic) → `integration` (`tests/`, consuming public APIs like production) → `end-to-end` (examples/demos with observable artifacts).
3. **Does the test assert observable outcomes or re-assert code?**
   - ✅ Good: "remaining screens are `[A, B]`", "window moved to `(30, 15)`", "text vertex color is `255,255,0`", "draw list contains text *Actual Hint*".
   - ❌ Bad: `assert!(x.is_none())` when `x` was never set; `assert_eq!(len(), n)` where broken behavior also yields `n`; `assert_eq!(result, freshly_computed_val)`.
4. **Is any field/state set but never read (or vice versa)?**
   - Every newly added `pub` field must have an active **consumer** in this task. If no consumer exists yet, **do not add it**; if deferred, use `todo!()`/`unimplemented!()` + an issue subtask so missing links fail early.
   - Rust does **not** warn on neglected `pub` fields (`dead_code` only inspects private items).
5. **Do doc comments match function behavior?**
   - If a doc comment promises "(including edit overlay)", the function **must** invoke `append_edit_overlay`.
   - Re-read comments after completing the implementation to eliminate documentation drift.

---

## 3. Invariant Scanning Rule ("Fix One Bug ⇒ Grep Everywhere")

When fixing a bug involving an **identifier/key mismatch**, **split source of truth**, or **missing wiring**:

1. Express the violated **invariant** in a single clear sentence (e.g., *"Screens must only be identified and compared by `ScreenId`"*).
2. `rg` across the **entire** codebase for all locations touching that invariant (not just the file being edited).
3. Fix **all** occurrences, or document explicit justification for any exemptions.
4. If the invariant is critical: add an **invariant guard test** + comment `// INVARIANT:` at the declaration.

---

## 4. Single Source of Truth Rule (Guarding Against Mechanism B)

- A given piece of state must **not** be stored in two places and synchronized by hand. Designate **one** owner; other places must **derive** it (via accessor/iterator) or be removed entirely.
- State attached to a `WidgetId` **must** reside within the widget tree that contains it (`WidgetId` is only unique within its tree).
- When a specification proposes structure A and the implementation introduces A + B in parallel ⇒ **stop immediately**, that is a bug breeding ground.

---

## 5. Three Forbidden Fake Test Patterns & Replacements

| Fake Pattern | Symptom | Replacement |
| :--- | :--- | :--- |
| **Vacuous** | Asserting a default value that code never sets (feature unwired) | Test must prove **both directions**: active under valid conditions, **inactive** when blocked |
| **Self-referential** | Asserting on the newly constructed object or popped return value | Asserting on the **observable consequences** after the operation (remaining state, pixels, positions, lists) |
| **Bug-locking** | Asserting current buggy behavior despite conflicting specification | Write tests **from the spec/AC**, not from code; if behavior changes, update test with rationale in bug log |

Golden rule: **A test must fail when the bug returns.** If you cannot describe "what bug makes this test fail", the test provides no value.

---

## 6. Mandatory Wiring Inventory in Every Task (Guarding Against Mechanism A)

For **every** new API, flag, or field, the task document must provide a wiring table:

| API / Field | Who Calls in Production | Assembly Layer Test | Notes |
| :--- | :--- | :--- | :--- |
| `UiTree::dispatch` | `DawnUiShell::handle_with` | `window_drag_in_shell_...` | If this cell is empty ⇒ NOT DONE |

Leaving "Who Calls" blank is unacceptable, unless the API is an **intentionally exposed public library API** (explicitly marked "public API for FEAT-XX").

---

## 7. Technical Debt Must Exist as Code, Not Prose

- Forbidden: Writing "only renders top screen — good enough for demo" in a report and checking the AC `[x]`.
- Required: `// TODO(FEAT-XX-YY): ...` at the exact line of code, **plus** a tracked subtask in `INDEX.md`, **plus** task ACs explicitly noting "part X deferred to Task-YY".

---

## 8. Definition of "DONE" (Replacing "Green Tests")

A task is considered complete only when **all** of the following hold true:

- [ ] `cargo clippy -p <crate> --all-targets -- -D warnings` is clean; `cargo fmt -p <crate> -- --check` is clean for the crate within scope.
- [ ] `cargo test --workspace` passes 100%.
- [ ] All 5 DoD questions (§2) are answered with concrete evidence in the task document.
- [ ] Wiring Inventory (§6) has zero blank cells.
- [ ] Every AC references a **specific test name** verifying it (not just "verified").
- [ ] End-to-end artifacts (images, logs, measurements) are regenerated and **compared against expectations** — not merely "ran without crashing".
- [ ] No untracked `TODO`, `todo!()`, or `unimplemented!()` items remain without a target task.

---

## 9. Review Checklist for Reviewers (Auditing a PR or Task)

1. `rg "pub fn" <new_file>` — For each function: Who calls it? (If only tests ⇒ flag for review).
2. `rg "\.([a-z_]+)" ` on new fields — Is this field ever read anywhere?
3. Test diff: Would any assertion **still pass** if the newly added implementation was deleted? (If yes ⇒ fake test).
4. Does the diff contain 2 structures storing the same data? (⇒ Mechanism B).
5. Does comment/doc promise something the code does not perform? (⇒ Documentation drift).
6. Are any ACs lacking associated test names? (⇒ Paper ACs).
7. Did behavior change without any test asserting the change? (⇒ Uncontrolled behavior).

---

## 10. Fifth Failure Mechanism — "Correct Patch, Wrong **Seam**" (Lessons from Task-10-12)

> **Real Incident (2026-11-08):** `Task-10-11` checked 10/10 ACs with 315 passing tests. A post-merge audit still uncovered
> **7 additional bugs** (2 HIGH) — all 7 occurred at an architectural **seam** that legacy tests failed to cross.

| Overlooked Seam | Defect | Why Old Tests Missed It |
| :--- | :--- | :--- |
| **GPU Geometry ↔ CPU Hit-Test** | B1: 56 buttons rendered but unclickable | Tests asserted `quad.destination` (GPU output), but not `widget.absolute`/`hit_test` |
| **Classification Table A ↔ Table B** | B2a/B7a: `Jigsaw2` treated as interactive control | The two tables were **identical** during baseline tests — drift occurred when one was changed |
| **`hit_test` ↔ `hit_test_interactive`** | B2b: Clicking button triggered window drag | Test fixtures lacked decorative images overlaying buttons |
| **Legacy Assumption ↔ New Feature** | B3: Deduplication broke invariant "modals are postfix" | No invariant test existed for `[A, B, M1, M2]` |
| **Copy 1 ↔ Copy 2 of Same Idiom** | B4: `cancel_drag_and_capture` repeated ordering bug fixed in `FocusLost` | Tests only covered `FocusLost` path, missing `Esc` |
| **Event Path ↔ Non-Event Path** | B5: `close`/`Esc` failed to refresh cursor | Cursor only refreshed within `handle(point: Some)` |
| **Doc Comment ↔ Function Body** | B6: Doc promised measurement by `metrics`, code used estimate | No one re-read comments after coding |
| **Tree State ↔ Widget State Machine** | B7b: Button lit `Hover` while `ButtonInteraction` was unaware | Hover tests only ran without edit focus |
| **Single Widget ↔ Sibling Widget** | B7c: Thumb button is a **sibling** of scrollbar, not child | Handcrafted fixtures constructed clean scrollbars matching mental models |

**Mandatory Rules:**

8. **Enumerate seams before patching.** For every behavior, write down: "Where else is this truth computed?" (CPU/GPU geometry, regular/interactive hit-test, class tables, cursor, tooltip, scroll, focus). If you cannot answer ⇒ the subsystem is not yet understood.
9. **Invariant tests on real assets, not just manual fixtures.** A test scanning all 221 layouts in `ui.pak` catches data shapes hand-crafted fixtures never imagine: `Width=0`, `Jigsaw2`, `_Btn` as sibling, `$Tip` on non-buttons, `300×0` scrollbars. Example: [`crates/jx2-ui/tests/parity_invariants_tests.rs`](../crates/jx2-ui/tests/parity_invariants_tests.rs).
10. **Consolidate duplicated logic immediately.** When fixing an issue present in multiple call sites, consolidate into a single shared function (`release_pressed`, `refresh_cursor`, `resolve_thumb_button`). Patching copies invites regression.
11. **Never "fix tests" by relaxing assertions.** If a spec calls for `Normal` and actual behavior is `Hover`, update the **AC with justification** and document in the bug log.
12. **Out-of-scope discoveries must be tracked as code issues, never ignored.** `Task-10-12` discovered B8 (Dock engine missing `Measure`), did not rush a patch, but tracked `// TODO(FEAT-10-13)` + an index entry in `INDEX.md` + logged metrics in task docs.

---

## 11. Review Finding Triage (MANDATORY)

> **Enacted `2026-11-11`.** A review that only lists findings is **not a deliverable**. Every review
> report must end with a triage section that allocates the findings to tasks (or rejects them with
> evidence).

### 11.1 Rules

1. **Validate first.** Re-read the cited code and re-disassemble every binary claim from the canonical
   binary. A finding that does not reproduce is **Invalid** and receives no task.
2. **HIGH and MEDIUM become tasks.** Each High/Critical and each Medium finding gets its own
   `docs/tasks/FEAT-XX/Task-XX-YY-ZZ.md`.
3. **LOW is one batch task.** All Low findings from the same review are consolidated into exactly one
   `Task-XX-YY-ZZ.md`; do not create one task per Low item.
4. **Naming.** `Task-XX-YY-ZZ.md` / `TASK-XX-YY-ZZ` / `TODO(FEAT-XX-YY-ZZ)` — **exactly three numeric
   groups**. `XX-YY` is the feature-level task (`Task-11-05`) and `ZZ` is the next free zero-padded
   sequence in that family. Reviewing a sub-task does **not** add a fourth group: a review of
   `Task-11-05-05` allocates `Task-11-05-15`, never `Task-11-05-05-01`; the reviewed sub-task goes in
   `Parent Task`. The primary task keeps its number.
5. **Triage table.** The review must contain: finding ID → verdict → evidence → task link (or
   rejection evidence), plus the recommended execution order and any shared-struct sequencing.
6. **Index updates.** Update the feature `INDEX.md`, `MASTER_TASK_INDEX.md`, and the reviewed task's
   dated log. A finding is closed only when its task is `[x]`.
7. **Caveats are explicit.** "Valid with caveat" must name the open unknown (U-n) and the task that
   owns it; it must not silently upgrade a candidate semantic (e.g. money) to a fact.
8. **Deferred sub-items need a downstream task.** A task may complete with a documented deferral only
   when the deferral has a named target task and a `TODO(FEAT-XX-YY-ZZ)` anchor.
9. **Doc/comment-only findings are fixed in-review.** A finding that requires no code change
   (documentation, task/review text, code comments, log wording) is fixed immediately by the reviewer
   in the review commit and recorded in the triage table as `Fixed in-review`; no sub-task is created
   and the task counts do not move.
10. **Keep review-derived task docs concise.** A `Task-XX-YY-ZZ.md` carries the finding traceability
    only; the fix-review verdict is recorded once, dated, in the reviewed task's execution log — not
    retold as a verdict section inside the new task.

### 11.2 Minimum Review Deliverables

| Artifact | Required content |
| :--- | :--- |
| `REVIEW-Task-XX-YY.md` | Findings + §Triage (verdicts, task links, execution order) |
| `Task-XX-YY-ZZ.md` | Review traceability, binary evidence, scope, AC, DoD evidence |
| `FEAT-XX/INDEX.md` | One compact row per task (ID, short title, link, current status), aggregate counts, dependency/ownership links to task docs; no task/review results |
| `MASTER_TASK_INDEX.md` | Correct totals (primary + sub-tasks) |

See [`docs/02_TASK_EXECUTION_FRAMEWORK.md`](02_TASK_EXECUTION_FRAMEWORK.md) §6 for the allocation and
naming details, and [`docs/tasks/TASK_TEMPLATE.md`](tasks/TASK_TEMPLATE.md) §7 for the sub-task
template variant.
