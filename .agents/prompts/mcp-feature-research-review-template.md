# MCP Prompt Template — Review Feature Research Output (Pre-Implementation Gate)

Template for `gemini-web-bridge` `submit_task` (or `swarm` `Neon - High`) prompts that
**adversarially review** the uncommitted output of a Feature Research run
(`docs/evidence/*.md`, `docs/tasks/FEAT-XX/Task-XX-YY.md`, `INDEX.md`, `MASTER_TASK_INDEX.md`)
**before** presenting the Plan Review Gate (AGENTS.md Step 4) and before writing any Rust code.

Why this gate exists: missing requirements, skipped legacy encodings/tables, unwired
production entrypoints, and stale codebase anchors discovered *during* or *after*
implementation cost 5–10x more to remediate than catching them before Task 01 starts.

## How to use

1. Copy the prompt from **Template — Review Feature Research Output** below.
2. Replace every `{{PLACEHOLDER}}` using the **Placeholder guide**.
3. Check that no `{{` remains in the prompt.
4. Submit with: `model: <Neon>` or `<Carbon>` (high-reasoning adversarial reviewer; never `Hydrogen`),
   `wait: false`, `strict_model: true`, `close_tab_on_complete: true`.
5. Routing the verdict:
   - `STATUS: APPROVED` → present the plan to the user at the Plan Review Gate (AGENTS.md Step 4).
   - `STATUS: CHANGES_REQUESTED` → feed `FINDINGS` verbatim into
     `.agents/prompts/mcp-feature-research-template.md` (**Template B — Fix Research Review Findings**),
     then re-run this review (max 3 iterations).
   - `STATUS: NEEDS_CLARIFICATION` → escalate the listed `QUESTIONS` to the user.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{FEATURE_ID}}` | e.g. `FEAT-19` | `docs/tasks/MASTER_TASK_INDEX.md` |
| `{{FEATURE_NUM}}` | Two-digit number, e.g. `19` | Same |
| `{{FEATURE_TITLE}}` | Short English title | Feature doc heading |
| `{{FEATURE_DOC}}` | e.g. `docs/features/FEAT-19-AUDIO.md` | `docs/features/` |
| `{{BRANCH}}` | Expected target implementation branch in task headers, e.g. `feat/FEAT-19-audio` | Research run |
| `{{REVIEW_ITERATION}}` | `1`, `2`, or `3` | Your counter |
| `{{EVIDENCE_FILES}}` | Bullet list of new/addended `docs/evidence/*.md` files from the research run | Research `MODIFIED_FILES` |
| `{{TASK_FILES}}` | Bullet list of `docs/tasks/FEAT-XX/Task-XX-YY.md` files + `INDEX.md` | Research `MODIFIED_FILES` |
| `{{RESEARCH_SUMMARY}}` | Compact summary / traceability matrix / `UNKNOWNS` / `NOTES` from the researcher (or previous `NOT FIXED` items on re-review) | Researcher output |
| `{{LEGACY_TARGETS}}` | Legacy binaries, PAK archives, scripts, INI/TSV tables owning this feature | Feature doc / research prompt |

---

## Template — Review Feature Research Output

```text
@Gemini Local Workspace

TARGET:
- Project: D:\Games\Volam\RustClient (pass `workspace_path: "D:\\Games\\Volam\\RustClient"` on every tool call)
- Branch: verify via `git branch --show-current` (READ-ONLY audit — NEVER edit any file and NEVER run `git add/commit/push/checkout/merge`)
- Review target: Feature Research output for {{FEATURE_ID}} — {{FEATURE_TITLE}} (review iteration {{REVIEW_ITERATION}})
- Expected task header branch: `{{BRANCH}}`

CONTEXT (you will not get this from anywhere else):
- Rust rebuild of the legacy Kingsoft "Vo Lam Truyen Ky 2" (JX2) game client; Cargo workspace under `crates/`.
- Legacy client: `D:\Games\Volam\Client-2021-Offline-Original`. Extracted research data: `D:\Games\Volam\Jx2_2017_Research`. Legacy targets: {{LEGACY_TARGETS}}
- Canonical unpacked executable: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (19,681,280 bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`).
- The researcher's outputs are uncommitted in the working tree (`git status` / `git diff`).
- Evidence files to audit:
{{EVIDENCE_FILES}}
- Task documents & index to audit:
{{TASK_FILES}}
- Researcher summary / prior notes:
{{RESEARCH_SUMMARY}}

READ FIRST (batch independent reads in parallel):
1. `{{FEATURE_DOC}}` — full feature promise and acceptance criteria.
2. `docs/05_TASK_CREATION.md` — mandatory decomposition rules (§2), task format (§3), and index rules (§4).
3. `docs/evidence/README.md` — required evidence header, write-once/addendum rules, and index table.
4. `docs/ENGINEERING_QUALITY_GATE.md` §2 (5 DoD questions) and §8 (scoped verification policy).
5. `docs/REVERSE_ENGINEERING_WORKFLOW.md` §1.2, §3, §6 — canonical binary & negative-result rules.
6. Every file listed under Evidence files and Task documents above, plus `docs/tasks/MASTER_TASK_INDEX.md`.

ADVERSARIAL AUDIT PASSES (execute ALL 7 passes; assume the research missed functionality until you prove otherwise):

Pass 1 — Feature Promise & Legacy Completeness (Anti-Omission Audit):
- Cross-check EVERY requirement, sub-feature, hotkey, packet, UI screen, config key, and AC in `{{FEATURE_DOC}}` against the evidence and tasks.
- Cross-check EVERY finding, opcode subtype, data table, encoding quirk (TCVN3/GBK/UTF-16LE), and edge case inside `{{EVIDENCE_FILES}}` against `{{TASK_FILES}}`: is any researched behavior dropped with no owning `TASK-{{FEATURE_NUM}}-YY`?
- Any silently omitted, hand-waved, or under-scoped requirement is `[CRITICAL]` or `[HIGH]`.

Pass 2 — End-to-End Vertical Slice & Production Wiring Audit:
- Trace each feature capability end-to-end across all 7 layers:
  (L1) Data/PAK/Config/Encoding → (L2) Wire C2S/S2C & error/rejection paths → (L3) Core state, timers/cooldowns & lifecycle cleanup (death, disconnect, map change, trade/stall/sort suppression) → (L4) Production entrypoints (`main.rs` load/save, `GameSession`, `ScreenHost`, `WorldState`) & unification with existing Rust subsystems → (L5) UI/input/Esc/tooltip/audio/HUD feedback.
- Catch orphaned capabilities BEFORE coding: verify every new `pub fn`, struct field, state flag, command, or event introduced by a task has a real production consumer in that task or a downstream `TASK-{{FEATURE_NUM}}-YY`.
- Catch duplicate sources of truth: verify no task plans a parallel mechanism where an existing Rust subsystem should be unified.

Pass 3 — Live Codebase Reality & Gap-Analysis Verification:
- For EVERY item the researcher claimed is "already implemented": inspect the actual Rust file AND verify its production callers (`git grep -n` / `Select-String`). If it is a stub, partial, or test-only, flag `[CRITICAL]`/`[HIGH]`.
- For EVERY `TASK-{{FEATURE_NUM}}-YY`: check that cited file paths, anchor symbols, struct fields, method signatures, and crate dependencies match the live `crates/` codebase. Also check line counts of target test files (`~1,500`-line split rule from `docs/05_TASK_CREATION.md` §2.7).

Pass 4 — Binary & Evidence Fidelity Spot-Check (Anti-False-Negative Audit):
- Verify every evidence file has the exact Required Header (`Binary`/artifact + SHA-256, `Date`, `Confidence`, `Reproduce`, `Used by`), uses kebab-case under `docs/evidence/`, is indexed in `docs/evidence/README.md`, and preserves write-once immutability (dated `## Addendum` only on existing files).
- Audit EVERY "does not exist / 0 hits / unsupported" claim: confirm ≥2 independent methods and multi-encoding scans (ASCII + UTF-16LE + GBK) across unpacked binaries/PAKs; otherwise flag `[HIGH]`.
- Independently spot-check ≥2 high-impact binary, PAK, or data-table claims (using REA MCP / `objdump` / `rizin` / byte scan / `jx2-vfs` fixtures) and record exact PASS/FAIL results.

Pass 5 — Unknowns (`U-n`) & Anti-Guessing Audit:
- Verify no task embeds unverified heuristics or guesses (e.g., guessing item filter predicates instead of reading real TSV tables, guessing packet byte layouts, or guessing legacy encodings).
- Verify every `U-n` has a concrete verification plan, an owning `TASK-{{FEATURE_NUM}}-YY`, and matching `STOP` conditions in all dependent tasks.

Pass 6 — Task Decomposition & One-Pass Executability (`docs/05_TASK_CREATION.md`):
- For every `TASK-{{FEATURE_NUM}}-YY`:
  - Matches §3 template + `- **Complexity:** [Complexity: Medium | High]` (and `— do not assign to Hydrogen` where RE or heavy cross-crate unification is needed) + `- **Branch:** {{BRANCH}}`.
  - Cohesive scope (1–4 prod files + 1 test file), ~150-line cap, literal code contracts, no pasted VA tables/asm dumps.
  - Shared files edited by multiple tasks are strictly ordered via `Depends on` (check for missing edges or cycles).
  - `Done when` answers all 5 DoD questions (`docs/ENGINEERING_QUALITY_GATE.md` §2): named production caller, named seam test + file, concrete observable values, sweep checks where applicable, and **scoped verification commands only** (primary + sibling `--test` targets + downstream `cargo check` on public API changes; flag any `--workspace` or `--all-targets` command as `[MEDIUM]`/`[HIGH]`).
  - Code comments in snippets follow project rules (*why* only, English, `// See docs/evidence/<file>.md`, `// TODO({{FEATURE_ID}}-YY)`).

Pass 7 — Index, Hygiene & Boundary Check:
- Run `git status --short` and `git diff --stat`: confirm NO Rust source, `Cargo.toml`, test files, `{{FEATURE_DOC}}`, or frozen `RE-FINDINGS.md`/`GHIDRA-FINDINGS.md` were touched, and NO git commits were created.
- Verify `docs/tasks/{{FEATURE_ID}}/INDEX.md` matches every `Task-{{FEATURE_NUM}}-YY.md` (exact links, titles, Complexity, Status `[ ] Planned`, Depends on, counts) with no prose/verdicts/history.
- Verify `docs/tasks/MASTER_TASK_INDEX.md` updated ONLY the `{{FEATURE_ID}}` row and `TOTAL` row with exact arithmetic.
- Verify all new docs and comments are in English.

EXECUTION RULES (mandatory):
1. Run autonomously to completion — do not pause for confirmation.
2. Strictly READ-ONLY: do NOT create, modify, or delete any file, and do NOT run any mutating git command.
3. Windows shell: use PowerShell `;` (not `&&`) and `git grep -n` or `Select-String` (`rg` may be unavailable).
4. Severity rules:
   - `[CRITICAL]`: Missing core feature requirement, wrong/hallucinated wire layout or binary behavior, falsely marked "already implemented", or unwired/broken core entrypoint.
   - `[HIGH]`: Missing edge case/lifecycle guard/encoding rule, orphaned state/API with no consumer task, wrong codebase anchor/signature that will block execution, unverified negative claim, or missing shared-file dependency ordering.
   - `[MEDIUM]`: Missing sibling test target or downstream `cargo check`, wrong `Complexity` routing, task >~150 lines or missing literal contract, `--workspace` in routine `Done when`, index count/link mismatch.
   - `[LOW]`: Minor wording, missing `Used by` cross-link, minor comment/format polish.
   - Return `STATUS: APPROVED` ONLY if there are zero `[CRITICAL]`, `[HIGH]`, and `[MEDIUM]` findings (at most minor `[LOW]` notes). Otherwise return `STATUS: CHANGES_REQUESTED`.

End your final response with this exact structured block:
STATUS: APPROVED | CHANGES_REQUESTED | NEEDS_CLARIFICATION
MAX_SEVERITY: NONE | LOW | MEDIUM | HIGH | CRITICAL
COVERAGE_GAPS:
- <missing requirement, dropped evidence detail, or unwired L1–L5 seam — or "None">
SPOT_CHECKS:
- <claim checked + exact command/REA call/file:line>: <PASS | FAIL> (<1-line proof>)
FINDINGS:
- RF-01 [CRITICAL|HIGH|MEDIUM|LOW] (<file / task / section>): <concrete defect> — Fix: <exact required change>
(or "None")
QUESTIONS:
- <question requiring user decision (only if STATUS: NEEDS_CLARIFICATION, otherwise "None")>
NOTES: <1-2 line readiness assessment for the Plan Review Gate, or "None">
```
