# Research Task Framework

How a **research task** is executed. **Read this document only when your job is to execute a research task** — together with the research task document itself.

| Your job | Read instead |
| :--- | :--- |
| Implement a task | [`02_TASK_EXECUTION_FRAMEWORK.md`](02_TASK_EXECUTION_FRAMEWORK.md) |
| Review one task's output | [`03_REVIEW_PROCESS.md`](03_REVIEW_PROCESS.md) |
| Review a whole feature | [`04_FEATURE_REVIEW_PROCESS.md`](04_FEATURE_REVIEW_PROCESS.md) |
| Create task documents directly | [`05_TASK_CREATION.md`](05_TASK_CREATION.md) |

---

## 1. Purpose, Role & No-Review Policy

A research task validates seed findings from an evidence catalog (e.g. [`client-feature-gap-and-parity-catalog.md`](evidence/client-feature-gap-and-parity-catalog.md)) against the current workspace and canonical legacy binaries, and either:

1. **Confirms** the gap, performs deep reverse-engineering (RE) and seam analysis, writes reproducible evidence files, and creates worker-ready implementation task documents; or
2. **Invalidates / closes** the task immediately when the claims are false or already resolved, writing counter-evidence and zero implementation tasks.

- **Role:** High-reasoning (Architect-tier) agent.
- **Documentation-only:** A research agent **never edits production Rust source files or tests**.
- **No review stage:** [`03_REVIEW_PROCESS.md`](03_REVIEW_PROCESS.md) does **not** apply to research tasks. The assigned research agent itself validates every claim before investigating. Quality is enforced by:
  - reproducible binary/PAK/code evidence per [`evidence/README.md`](evidence/README.md) and [`REVERSE_ENGINEERING_WORKFLOW.md`](REVERSE_ENGINEERING_WORKFLOW.md),
  - worker-ready task specifications per [`05_TASK_CREATION.md`](05_TASK_CREATION.md), and
  - the AGENTS.md Step 4 Plan Gate plus worker `STOP` conditions.

---

## 2. Mandatory 4-Stage Execution Lifecycle

### Stage 1 — Pre-Flight & Claim Validation

1. Confirm `git status` and current workspace HEAD; record any drift from the source catalog's recorded HEAD.
2. Verify every numbered item in `Claims to Validate` against:
   - (a) current Rust source in `crates/**/src/**/*.rs` (symbol anchors + exact behavior),
   - (b) canonical legacy binaries — `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`19,681,280` bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) and unpacked DLLs (`Shiina.dll`, `represent3.dll`, `Engine.dll`, `LuaLibDll.dll`, `sound.dll`) — plus `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak`, following AGENTS.md RE Rules 1–11 and [`REVERSE_ENGINEERING_WORKFLOW.md`](REVERSE_ENGINEERING_WORKFLOW.md),
   - (c) existing evidence files in `docs/evidence/`.
3. Label each claim **Confirmed**, **Partially Confirmed**, or **Refuted / Already Resolved / Not Applicable**.
   - Any "0 hits / absent" claim requires the RE Rule 8 double-negation check (≥2 independent methods / encodings) before confirming absence.
   - Never equate `z.exe` repack quirks with official gameplay rules; use `z_unpacked.exe` with verified SHA-256.

### Stage 2 — Branch Gate (Close vs. Investigate)

- **All claims Refuted / Already Resolved / N/A:**
  1. Create **zero** new evidence files and **zero** implementation tasks.
  2. If the source catalog or an existing evidence file contains an inaccurate claim, append a dated `## Addendum (YYYY-MM-DD)` with counter-evidence (never rewrite original findings).
  3. Update `docs/tasks/RESEARCH/INDEX.md` and the research task's `Status` to `[x] Closed (Invalidated)` or `[x] Closed (Already Resolved)`, record one dated `Log` line with counter-evidence, and **stop**.
- **One or more claims Confirmed / Partially Confirmed:**
  - Proceed to Stages 3–4 for the confirmed slice only. Record refuted claims in the research task `Log` (and catalog addendum if the source catalog is wrong).

### Stage 3 — Deep Investigation (RE & Seam Analysis)

Resolve the task's `Owned Unknowns` (`U-GAP-*` / `U-*`) and `Investigation Scope & Questions to Answer` down to:
- exact VAs, function/symbol names, struct offsets, and packet byte layouts,
- PAK archive paths and 32-bit hashes, INI/TSV schemas and key columns,
- widget bindings and current Rust production caller/callee seams (naming orphaned symbols, hardcoded values, missing handlers).

Anything genuinely unresolvable after exhaustive search stays an explicit `U-<subject>-<n>` unknown (hypothesis + verification plan) and becomes a `STOP` condition in dependent implementation tasks — never guess.

### Stage 4 — Deliverables & Self-Closure

1. **Evidence (`docs/evidence/<subject>.md`):**
   - One file per subject (kebab-case), following [`evidence/README.md`](evidence/README.md) Required Header (`Binary`/artifact, `Date`, `Confidence`, `Reproduce`, `Used by`).
   - Add row(s) to `docs/evidence/README.md`; append dated `## Addendum (YYYY-MM-DD)` for refinements to existing evidence files.
2. **Implementation Task Docs (`docs/tasks/FEAT-XX/Task-XX-YY.md`):**
   - Follow [`05_TASK_CREATION.md`](05_TASK_CREATION.md) §2–§3 strictly (~150-line cap, literal code contracts, symbol anchors, `STOP` conditions, `Do NOT touch`, scoped `Done when` per [`ENGINEERING_QUALITY_GATE.md`](ENGINEERING_QUALITY_GATE.md) §8, `Depends on` serialization for shared files).
   - Use the `Target Feature(s)` declared in the research task unless overridden by the user/coordinator, and allocate the next free `YY` in `docs/tasks/FEAT-XX/INDEX.md` per [`02_TASK_EXECUTION_FRAMEWORK.md`](02_TASK_EXECUTION_FRAMEWORK.md) §6.
   - Update `docs/tasks/FEAT-XX/INDEX.md` (`[ ] Planned`), `docs/tasks/MASTER_TASK_INDEX.md` (counts only), and the evidence file's `Used by:` list.
   - When parallel research agents target the same `FEAT-XX/INDEX.md`, coordinate ID allocation / index edits via the coordinator to avoid numbering collisions.
3. **Close Research Task:**
   - Verify every box in the research task's `Done when` checklist.
   - Update `docs/tasks/RESEARCH/INDEX.md` and `R-XX.md` to `[x] Completed`, record one dated `Log` line naming the evidence files and task IDs produced, and stop.
   - Present outputs at the AGENTS.md Step 4 Plan Gate before any implementation starts.

---

## 3. Naming, Storage & Status Lifecycle

- **Location:** `docs/tasks/RESEARCH/INDEX.md` and `docs/tasks/RESEARCH/R-XX[A|B].md`.
- **Status values:**
  - `[ ] Planned`
  - `[/] In Progress`
  - `[x] Completed`
  - `[x] Closed (Invalidated)`
  - `[x] Closed (Already Resolved)`
- **Compact-index rule (AGENTS.md Ownership Rule 2):** `docs/tasks/RESEARCH/INDEX.md` holds IDs, titles, links, priorities, statuses, dependencies, owned unknowns, target features, and aggregate counts only — never findings, verdicts, or prose.
- Research tasks are tracked separately from the 23-feature implementation totals in `MASTER_TASK_INDEX.md`.

---

## 4. Research Task Document Format (THE single template)

Every research task document uses this structure and stays thin (~120 lines target cap; never paste evidence tables or asm dumps).

````markdown
# R-XX[A|B]: <Topic>

- **Status:** [ ] Planned
- **Priority:** P0 | P1 | P2
- **Source Catalog:** [docs/evidence/client-feature-gap-and-parity-catalog.md](../../evidence/client-feature-gap-and-parity-catalog.md) — sections <…>
- **Owned Unknowns:** U-GAP-n | None
- **Target Feature(s) for Output Tasks:** FEAT-XX[, FEAT-YY]
- **Depends on:** R-XX | None
- **Process:** [docs/06_RESEARCH_TASK_FRAMEWORK.md](../../06_RESEARCH_TASK_FRAMEWORK.md)

## Objective
<2–3 sentences: what this research task validates, investigates, and produces if confirmed.>

## Claims to Validate
1. <Specific verifiable claim 1 with file/symbol/VA anchor>
2. <Specific verifiable claim 2 ...>

## Investigation Scope & Questions to Answer
- <Question / RE target 1>
- <Question / RE target 2>

## Starting Artifacts & Anchors
- Workspace: `<crates/...>` symbols `<...>`
- Legacy binary / PAK: `z_unpacked.exe` VAs `<...>`, DLLs `<...>`, `data/*.pak` hashes/paths `<...>`
- Existing evidence: [`<file>.md`](../../evidence/<file>.md)

## Out of Scope
- <Sibling research task / boundary, naming its ID (e.g. R-0X)>

## Expected Outputs (if claims confirmed)
- Evidence file(s): `docs/evidence/<subject>.md` (plus dated addenda to existing evidence files as needed)
- Implementation task doc(s): `docs/tasks/FEAT-XX/Task-XX-YY.md` per `docs/05_TASK_CREATION.md`

## Done when
- [ ] Every claim above is labelled Confirmed / Partially Confirmed / Refuted with evidence anchors
- [ ] If any claim is confirmed: evidence written (or existing evidence addended), implementation tasks created & indexed, `Used by` links updated
- [ ] If all claims are refuted/already resolved: zero new evidence/tasks created, counter-evidence recorded in `Log` (and catalog addendum if inaccurate), status set to Closed
- [ ] `docs/tasks/RESEARCH/INDEX.md` status/counts updated; one dated `Log` line added

## Log (one line per work session, maximum 5)
- YYYY-MM-DD: <agent> — <validated claims, outputs or closure reason>
````
