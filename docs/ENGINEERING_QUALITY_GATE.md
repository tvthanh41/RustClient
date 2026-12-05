# Engineering Quality Gate (ENGINEERING QUALITY GATE)

> **Status:** MANDATORY — Applies to **every** task, every feature, and every agent.
> **Enacted:** `2026-11-08` following the FEAT-10 incident (see §1).
> **Referenced by:** [`AGENTS.md`](../AGENTS.md), [`docs/02_TASK_EXECUTION_FRAMEWORK.md`](02_TASK_EXECUTION_FRAMEWORK.md), [`docs/05_TASK_CREATION.md`](05_TASK_CREATION.md).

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

Every task, before it can be marked complete, **must answer these five questions with concrete evidence**. The answers are not free-text prose: they are embodied in the task document's `Done when` checklist (format: [`docs/05_TASK_CREATION.md`](05_TASK_CREATION.md)), whose boxes name the production caller, the seam test, and the observable values. A checked box without that evidence behind it is a false claim, not a completion:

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

## 6. Mandatory Wiring Proof in Every Task (Guarding Against Mechanism A)

For **every** new API, flag, or field, the task document must name — inside the
relevant Step and in its `Done when` checklist — the **production caller** and
the **assembly-layer (seam) test** that exercises it
(e.g. "`UiTree::dispatch` ← called by `DawnUiShell::handle_with`, proven by
`window_drag_in_shell_...`").

A new API/field with no named production caller is **NOT DONE**, unless it is
an **intentionally exposed public library API** (explicitly marked
"public API for FEAT-XX" in the task document).

---

## 7. Technical Debt Must Exist as Code, Not Prose

- Forbidden: Writing "only renders top screen — good enough for demo" in a report and checking the AC `[x]`.
- Required: `// TODO(FEAT-XX-YY): ...` at the exact line of code, **plus** a tracked subtask in `INDEX.md`, **plus** task ACs explicitly noting "part X deferred to Task-YY".

---

## 8. Definition of "DONE" & Scoped Verification Policy (Replacing Full-Suite Per-Task Runs)

> **Policy updated `2026-12-05`:** Running `cargo test --workspace` and `cargo clippy --workspace --all-targets` on every task dominates development time as the workspace grows (240+ test suites). Verification is therefore **tiered** by scope; this section is the single normative home of the testing policy and supersedes older task checklists that list `--workspace` commands for routine tasks.

### 8.1 Tiered Verification Scope

| Stage | Required Verification | Forbidden / Deferred |
| :--- | :--- | :--- |
| **Per-Task (Implement / Remediate)** | Run **only** tests and lints for the affected crates, modules, and test cases: <br/>1. Unit tests (`cargo test -p <crate> --lib`) for each modified crate (or targeted module filter when `--lib` contains unrelated slow tests).<br/>2. Every affected integration test target (`cargo test -p <crate> --test <target>`): the task's primary test target **plus** any sibling test target covering a modified module/symbol.<br/>3. If a shared public API, struct, enum, or trait changed: `cargo check -p <dependent>` on affected downstream crates plus their affected `--test <target>` suites.<br/>4. Scoped lint & format: `cargo clippy -p <crate> --lib --test <target>... -- -D warnings` (add `--bins` only if a binary source was touched) and `cargo fmt -p <crate> -- --check` for each modified crate. | Do **not** run `cargo test --workspace` or `cargo clippy --workspace --all-targets` on routine per-task iterations unless the ticket explicitly touches workspace-wide infrastructure (`Cargo.toml`, shared test harness, or cross-cutting refactors). |
| **Task Review** (`03_REVIEW_PROCESS.md`) | Audit the worker's recorded scoped verification output and confirm **scope completeness** (no modified module, sibling test target, or downstream public-API consumer was omitted). Run a targeted test (`cargo test -p <crate> --test <target> <filter>`) only to spot-check a suspect behavior or an omitted target. | Never run `cargo test --workspace` during single-task review. |
| **Feature Review / Pre-Merge** (`04_FEATURE_REVIEW_PROCESS.md`, `AGENTS.md` Step 6) | Run the **full workspace gate** once before merging to `main` (and once more after feature-review P0/P1 remediations close):<br/>- `cargo nextest run --workspace` + `cargo test --workspace --doc` (or `cargo test --workspace` if `cargo-nextest` is not installed)<br/>- `cargo clippy --workspace --all-targets -- -D warnings`<br/>- `cargo fmt --all -- --check` | — |

### 8.2 Per-Task Completion Checklist

A task is considered complete only when **all** of the following hold true:

- [ ] Scoped lint & format are clean for every modified crate and tested target (`cargo clippy -p <crate> --lib --test <target>... -- -D warnings`, `cargo fmt -p <crate> -- --check`, plus `cargo check -p <dependent>` if a public API changed).
- [ ] All affected unit tests (`--lib`) and affected integration test targets (`--test <target>`) — including sibling targets covering touched modules and affected downstream targets — pass 100%.
- [ ] All 5 DoD questions (§2) are answered with concrete evidence through the task document's `Done when` checklist.
- [ ] Wiring proof (§6): every new API/field names its production caller and seam test.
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

## 10. Fifth Failure Mechanism — "Correct Patch, Wrong **Seam**"

> **Real Incident (2026-11-08):** Even after `Task-10-11` confirmed 10/10 ACs with 315 green tests, a post-merge audit found **7 more bugs** (2 HIGH). Every defect was at an architectural **seam** that tests never crossed — e.g., GPU geometry vs. CPU hit-test, interactive vs. decorative classification, event path vs. non-event path.

**Root cause:** Tests verified the patched layer in isolation but never validated the boundary where two layers meet. Handcrafted fixtures matched the developer's mental model, missing real edge cases (`Width=0`, sibling-not-child, `Jigsaw2`, `300×0` scrollbars) that exist in the actual 221 `ui.pak` layouts.

**Mandatory Rules (apply to every task):**

8. **Enumerate seams before patching.** For each behavior, ask: *"Where else is this truth computed?"* (e.g., CPU geometry vs. GPU hit-test, two classification tables, event vs. non-event path, widget vs. sibling). If you cannot answer, the subsystem is not yet understood.
9. **Test on real assets, not only hand-crafted fixtures.** Scan real data files (e.g., all 221 layouts in `ui.pak`) to catch shapes manual fixtures never imagine.
10. **Consolidate duplicated logic immediately.** If the same fix applies to multiple call sites, extract a shared function. Patching copies invites regression.
11. **Never "fix tests" by relaxing assertions.** If the spec says `Normal` but behavior is `Hover`, update the **AC with justification** and document in the bug log.
12. **Out-of-scope discoveries must be tracked, never ignored.** Add `// TODO(FEAT-XX-YY-ZZ)` + an index entry when you discover something outside the current task scope.

---

## 11. Review Finding Triage — Moved

This gate defines quality rules, not review workflow. Review triage is
specified exactly once, in the review documents:

- **Allocation & naming** (severity → task, three-group IDs):
  [`docs/02_TASK_EXECUTION_FRAMEWORK.md`](02_TASK_EXECUTION_FRAMEWORK.md) section 6.
- **Task review triage** (one completed task):
  [`docs/03_REVIEW_PROCESS.md`](03_REVIEW_PROCESS.md).
- **Feature review triage** (a whole feature, incl. the review record):
  [`docs/04_FEATURE_REVIEW_PROCESS.md`](04_FEATURE_REVIEW_PROCESS.md).

Two rules from the former text remain normative here because they are
quality rules, not workflow: a finding that does not reproduce against the
code or the canonical binary is **Invalid** and receives no task; and a
"Valid with caveat" verdict must name the open unknown (`U-n`) and its
owning task — it must never silently upgrade a candidate semantic
(e.g. money) to a fact.
