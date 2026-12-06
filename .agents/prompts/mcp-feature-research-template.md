# MCP Prompt Template — Feature Research (Deep RE, Gap Audit & Task Creation)

Template for `gemini-web-bridge` `submit_task` prompts that research a feature end-to-end
and produce its evidence files (`docs/evidence/*.md`) and complete task set
(`docs/tasks/FEAT-XX/Task-XX-YY.md`, `INDEX.md`, `MASTER_TASK_INDEX.md`).

The MCP workspace agent does not load `AGENTS.md`, rules, or skills, so the prompt
carries all project context, RE rules, completeness sweeps, and task-format rules itself.

Pairs with `.agents/prompts/mcp-feature-research-review-template.md`:
1. Run **Template A — Feature Research** (`Neon` or `Carbon`; never `Hydrogen`).
2. Run **Feature Research Review** (`mcp-feature-research-review-template.md`) on the uncommitted output.
3. If the reviewer returns `CHANGES_REQUESTED`, run **Template B — Fix Research Review Findings**
   (escalating `Neon → Carbon` on `HIGH`/`CRITICAL` findings if available) and re-review until `APPROVED`.
4. Only after `APPROVED`, present the plan at the Plan Review Gate (AGENTS.md Step 4) for user approval.

## How to use

1. Pick **Template A — Feature Research** (initial run) or **Template B — Fix Research Review Findings**
   (after a review returned `CHANGES_REQUESTED`).
2. Replace every `{{PLACEHOLDER}}` using the **Placeholder guide**.
3. For evidence-only research without task creation, apply the **Optional Variant — Phase A Only** edits at the bottom.
4. Check that no `{{` remains in the prompt.
5. Submit with: `model: <Neon>` (or `<Carbon>` for large/complex features or `HIGH`/`CRITICAL` review fixes;
   never `Hydrogen`), `wait: false`, `strict_model: true`, `close_tab_on_complete: true`.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{FEATURE_ID}}` | e.g. `FEAT-19` | `docs/tasks/MASTER_TASK_INDEX.md` |
| `{{FEATURE_NUM}}` | Two-digit number, e.g. `19` (used in `Task-19-YY`) | Same |
| `{{FEATURE_TITLE}}` | Short English title, e.g. `Audio Engine, BGM/SFX Routing & Spatial Mix` | Feature doc heading |
| `{{FEATURE_DOC}}` | e.g. `docs/features/FEAT-19-AUDIO.md` | `docs/features/` |
| `{{FEATURE_DOC_RELATIVE_TO_DOCS}}` | Path without leading `docs/`, e.g. `features/FEAT-19-AUDIO.md` | Same |
| `{{FEATURE_DOC_CAVEATS}}` | Known stale/wrong items in the feature doc (missing files, old crate names), or `None known` | Skim the feature doc |
| `{{BRANCH}}` | Target implementation branch, e.g. `feat/FEAT-19-audio` | AGENTS.md naming convention |
| `{{CURRENT_STATE}}` | 1–3 lines: finished/active features, whether `docs/tasks/FEAT-XX/` exists, current master index row | `docs/tasks/MASTER_TASK_INDEX.md` |
| `{{LEGACY_TARGETS}}` | Legacy binaries, PAK archives, scripts, INI/TSV tables owning this feature | Feature doc metadata + RE inventory |
| `{{RELATED_EVIDENCE}}` | Bullet lines `docs/evidence/<file>.md (<1-line subject>)` that overlap this feature, or `None` | `docs/evidence/README.md` index |
| `{{OVERLAPPING_CODE}}` | Bullet lines of Rust files/crates already touching this domain, with 1-line notes | `git grep` in `crates/` |
| `{{RESEARCH_QUESTIONS}}` | Numbered `Q1.`… questions covering every sub-feature, legacy edge case, existing-code gap analysis, and feature-doc reconciliation | Feature doc + Coordinator judgment |
| `{{EVIDENCE_NAME_EXAMPLES}}` | 1–2 kebab-case file names, e.g. `audio-bank-and-bgm-routing.md` | Your choice |
| `{{INDEX_FORMAT_REF}}` | Recent up-to-date feature index to match layout, e.g. `docs/tasks/FEAT-18/INDEX.md` | Most recent feature folder |
| `{{DATE}}` | Today, `YYYY-MM-DD` (for evidence headers and dated addenda) | — |
| `{{REVIEW_FINDINGS}}` | Template B only: itemized `RF-XX` findings with `[SEVERITY]` tags, verbatim from the research reviewer | Reviewer output |
| `{{EVIDENCE_AND_TASK_FILES}}` | Template B only: list of evidence files, task docs, and index files produced in the previous run | Previous `MODIFIED_FILES` |
| `{{FIX_ITERATION}}` | Template B only: `1`, `2`, or `3` (max 3) | Your counter |

---

## Template A — Feature Research (RE Evidence + Complete Task Plan)

```text
@Gemini Local Workspace

TARGET:
- Project: D:\Games\Volam\RustClient (pass `workspace_path: "D:\\Games\\Volam\\RustClient"` on every tool call)
- Branch: verify via `git branch --show-current` (stay on the current branch; NEVER switch branches, commit, push, or touch `main`)
- Feature: {{FEATURE_ID}} — {{FEATURE_TITLE}} (target implementation branch for task headers: `{{BRANCH}}`)
- Mode: Planning & research ONLY — write/update evidence files, task docs, and indexes; NEVER create or edit Rust source code, `Cargo.toml`, or test files.

CONTEXT (you will not get this from anywhere else):
- Rust rebuild of the legacy Kingsoft "Vo Lam Truyen Ky 2" (JX2) game client; list `crates/` to inspect the live workspace — never assume a crate or symbol exists without checking it.
- Current state: {{CURRENT_STATE}}
- Legacy client: `D:\Games\Volam\Client-2021-Offline-Original` (28 `.exe`/`.dll` files). Extracted research data: `D:\Games\Volam\Jx2_2017_Research`. Game scripts, TSV tables, and UI `.ini` layouts may live inside `data/*.pak` archives (`jx2-vfs` reads them) rather than as loose files.
- Legacy targets for this feature: {{LEGACY_TARGETS}}
- Canonical unpacked executable for ALL static analysis: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (19,681,280 bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`). NEVER use any other `z_unpacked.exe` copy (`D:\Games\Volam\Dev2021\Client2021\z_unpacked.exe` has different VAs). The shipped `z.exe` is an Enigma-packed third-party repack ("JX2-VIP-2022"), not the official VNG client. `z_unpacked.exe` has no PDB: function names in docs are analyst labels, so always cite VA + SHA-256.

READ FIRST (batch independent reads in parallel):
1. `docs/00_INDEX_AND_ARCHITECTURE.md` — crate architecture map.
2. `{{FEATURE_DOC}}` — high-level feature promise (may be in Vietnamese; treat as UNVERIFIED planning prose — verify every requirement against legacy binaries/data and live Rust code, and never silently drop any item). Known caveats: {{FEATURE_DOC_CAVEATS}}
3. `docs/REVERSE_ENGINEERING_WORKFLOW.md` — mandatory RE protocol (§1 binary inventory, §2/§2.1 tooling & Ghidra timeout invariants, §3 standard protocol, §6 negative-result rule).
4. `docs/evidence/README.md` — required evidence header, write-once/addendum rules, and index table.
5. `docs/05_TASK_CREATION.md` — decomposition rules (§2), THE single task template (§3), and post-creation steps (§4).
6. `docs/02_TASK_EXECUTION_FRAMEWORK.md` §6 only — task naming & allocation rules.
7. `docs/ENGINEERING_QUALITY_GATE.md` §2 (5 DoD questions answered by `Done when`) and §8 (scoped verification policy).
8. Existing related evidence (link or append dated addendum — never duplicate):
{{RELATED_EVIDENCE}}
9. Existing Rust code overlapping this feature (inspect actual production callers, not just definitions):
{{OVERLAPPING_CODE}}
10. Feature index layout reference ONLY: `{{INDEX_FORMAT_REF}}` (copy table layout, not content).

REVERSE-ENGINEERING TOOLING — use the REA MCP server ("rea"):
- Native binaries: `open_binary` with absolute path, verify SHA-256 via `binary_session` before citing any VA. Keep the session warm and reuse it; `close_binary` only when Phase A ends.
- Fast instant tools first: `inspect_with_objdump` (headers/sections/exports/disassembly), `inspect_pe_resources`, `search_strings`, `search_bytes`, `read_bytes`, `address_to_file_offset`, `execute_rizin_command` (instant VA disassembly).
- Ghidra provider once warm (first call on the 19.6 MB exe can take minutes — NEVER cancel or retry an in-flight Ghidra call, it discards the DB): `search_procedures`, `analyze_function <VA>`, `procedure_pseudo_code`, `procedure_assembly`, `xrefs`, `find_xrefs_to_name`, `procedure_callers`/`procedure_callees`, `trace_call_path`.
- Track gaps with `list_unknowns` / `record_unknown`; cite REA Evidence IDs alongside VAs.
- Runtime (Frida: `start_frida_session` / `instrument_with_frida`) only when static analysis cannot answer a question; document anti-dump limits.
- Fallback: if REA is unavailable or a tool fails, use objdump/rizin/Python byte scans, state the fallback in the evidence file, and record any unresolved gap as `U-n`. Never guess.

PHASE A — DEEP RESEARCH & 7-LAYER COMPLETENESS SWEEP (output: `docs/evidence/*.md`):
Answer EVERY research question below AND run the 7-layer sweep so no required functionality or production seam is missed:
{{RESEARCH_QUESTIONS}}

Mandatory 7-Layer Completeness Sweep (explicitly verify each layer for {{FEATURE_ID}}; record "N/A — <evidence-backed reason>" only when confirmed absent):
- L1. Data, PAK, Config & Encoding: every `.pak` file, TSV/TXT table, `.ini` layout or user-settings section/key, sprite/SFX/resource ID, and legacy encoding quirk (raw single-byte TCVN3, GBK, UTF-16LE, ASCII).
- L2. Wire Protocol (C2S & S2C): every opcode, sub-command, field width/order/signedness, bounds/cooldown/anti-cheat guard, and server error/rejection path.
- L3. Core State, Rules & Lifecycle Edge Cases: state machine transitions, timers/cooldowns, filtering rules (check real data tables, never guess heuristics), and lifecycle cleanup (death, disconnect, reconnect, map transition, busy states such as trade/stall/bag-sort, rejection rollback).
- L4. Production Entrypoints & Cross-System Unification: startup/shutdown hooks (`main.rs`, `GameSession`, `ScreenHost`, `WorldState`), disk load/save persistence, and unification with existing Rust subsystems (never plan a parallel/duplicate path when an existing mechanism owns it).
- L5. UI, Input & Player Feedback: legacy `KUi*` layout `.ini`, widget bindings, tooltips, hotkeys/Esc/IME arbitration, chat/HUD/overhead/audio feedback.
- L6. Honest Codebase Gap Analysis: for EVERY item that appears "already implemented" in `crates/`, inspect its **production callers** (via `git grep -n` or `Select-String`). Never mark a stub, unused type, or test-only helper as implemented.
- L7. Requirement Reconciliation: map EVERY requirement/AC in `{{FEATURE_DOC}}` AND every legacy capability discovered in L1–L5 to an explicit disposition (implemented by a planned task, already wired in production with caller proof, blocked on `U-n`, or explicitly deferred/out-of-scope with justification). Zero silent omissions.

PHASE B — COMPLETE, EXECUTABLE TASK CREATION (only AFTER Phase A evidence files are written):
1. Zero-Leak Coverage: every in-scope requirement from L1–L7 and every actionable behavior in the new/addended evidence MUST be owned by a `Task-{{FEATURE_NUM}}-YY.md`. Every new struct/field/command/event created by an earlier task MUST have a named production consumer in that task or a downstream `Task-{{FEATURE_NUM}}-YY.md` (zero orphaned capabilities or write-only state).
2. Decompose per `docs/05_TASK_CREATION.md` §2:
   - One cohesive behavior/seam per task (typically 1–4 production files + 1 test file), layered: data/wire/types → core state/logic → session/host/UI integration → seam tests.
   - Sequence shared-file edits via `Depends on` (never leave two independent tasks editing the same file without ordering).
   - Every task must be executable by an entry-level worker in ONE pass: verify every cited file path, anchor symbol, struct field, and method signature directly in the current codebase; write literal code contracts; resolve all design decisions; turn every unresolved gap into an explicit `U-n` `STOP` condition.
   - Size cap: ~150 lines per task document (findings stay in `docs/evidence/`, never pasted into tasks).
3. Write each task at `docs/tasks/{{FEATURE_ID}}/Task-{{FEATURE_NUM}}-YY.md` (`YY` = `01`, `02`, …; naming per `02_TASK_EXECUTION_FRAMEWORK.md` §6) using EXACTLY the template in `docs/05_TASK_CREATION.md` §3, plus one extra header line directly under `Branch`:
   - `- **Complexity:** [Complexity: Medium]` or `- **Complexity:** [Complexity: High]` (append `— do not assign to Hydrogen` for tasks needing RE, subtle state unification, or heavy cross-crate wiring).
   - `- **Branch:** {{BRANCH}}`
   - `- **Evidence:**` linking exact evidence file(s) and sections/rows used.
4. `Done when` quality bar: every task's `Done when` must answer all 5 DoD questions (`docs/ENGINEERING_QUALITY_GATE.md` §2) — named production caller (`caller -> callee`), named seam test in a named test file (create a new subject test file if the existing one exceeds ~1,500 lines), concrete observable values, grep/invariant sweep if relevant, and **scoped verification commands only** (`cargo test -p <crate> --lib`, `--test <target>` for primary + sibling affected targets, `cargo clippy -p <crate> ... -- -D warnings`, `cargo check -p <dependent>` when public APIs change, `cargo fmt -p <crate> -- --check`; NEVER `cargo test --workspace` or `cargo clippy --workspace --all-targets`). If a task creates a new crate, include workspace `Cargo.toml` registration in its Steps.
5. Create `docs/tasks/{{FEATURE_ID}}/INDEX.md` matching `{{INDEX_FORMAT_REF}}` layout: links to `../MASTER_TASK_INDEX.md` and `../../{{FEATURE_DOC_RELATIVE_TO_DOCS}}`, counts table, and one row per task (`Task` | `Title` | `Complexity / Target Model` | `Status` `[ ] Planned` | `Depends on`). Compact navigation/counts only — no prose, evidence, or verdicts.
6. Update ONLY the `{{FEATURE_ID}}` row and `TOTAL` row in `docs/tasks/MASTER_TASK_INDEX.md`. Touch nothing else in that file.

EXECUTION RULES (mandatory — these replace `AGENTS.md` which you cannot see):
1. Run autonomously to completion — do not pause for confirmation unless blocked by missing critical files or unreachable legacy artifacts.
2. Windows shell: use PowerShell `;` (not `&&`) and `git grep -n` or `Select-String` (`rg` may be unavailable).
3. Language: write ALL new documents and code comments in English (keep original game terms, resource paths, and legacy strings verbatim when quoting).
4. Evidence ownership: findings go ONLY in `docs/evidence/<kebab-case-subject>.md` (e.g. `{{EVIDENCE_NAME_EXAMPLES}}`) with the exact Required Header from `docs/evidence/README.md` (`Used by` listing the `TASK-{{FEATURE_NUM}}-YY` IDs) and 1 row added to `docs/evidence/README.md`'s index table. Existing evidence files are write-once: append a dated `## Addendum ({{DATE}})` at the bottom, NEVER rewrite original text.
5. Reproducibility & anti-false-negative rule: every claim cites binary/artifact path + SHA-256, VA and/or file offset, exact REA call or command, REA Evidence ID when available, and confidence (`observed` / `derived` / `inferred`). NEVER conclude "does not exist / impossible" without scanning all relevant binaries/PAKs in ASCII + UTF-16LE + GBK using ≥2 independent methods; otherwise record `"not yet observed + hypothesis + verification plan"` as `U-n` owned by the task that needs it. Prefer unpacked binaries (`Engine.dll`, `Shiina.dll`, `represent3.dll`, `LuaLibDll.dll`, `z_unpacked.exe`, etc.); claiming "packed" requires ≥3 PE indicators.
6. Code comments in literal task snippets: *why* only, 1 line default, cite legacy quirks as `// See docs/evidence/<file>.md`, no task narratives, deferred work only as `// TODO({{FEATURE_ID}}-YY)`.
7. Do NOT modify `{{FEATURE_DOC}}`, any `docs/tasks/FEAT-*/RE-FINDINGS.md` or `GHIDRA-FINDINGS.md` (frozen legacy), any other feature's docs, any Rust source/`Cargo.toml`/test files, and do NOT run `git add/commit/push/checkout/merge`.

FINAL RESPONSE:
1. Concise summary of findings per research question (`Q1`…) and 7-layer sweep (`L1`–`L7`).
2. **Requirement Traceability Matrix** (markdown table): `Source (Feature Doc AC / Legacy L1–L5) | Evidence § | Disposition (TASK-{{FEATURE_NUM}}-YY / Already Wired <caller> / Deferred <reason> / U-n)`.
3. **Task List**: ID, title, Complexity, Depends on, target files, 1-line scope.
4. End with this exact structured block:
STATUS: COMPLETED | NEEDS_CLARIFICATION | FAILED
MODIFIED_FILES:
- <relative path from D:\Games\Volam\RustClient, or "None">
VERIFICATION:
- <REA tool call, binary/PAK command, or codebase check>: <PASS | FAIL> (<1-line summary of what it proved>)
QUESTIONS:
- <question 1 (only if STATUS: NEEDS_CLARIFICATION, otherwise "None")>
UNKNOWNS:
- <U-n: 1-line gap + verification plan + owning TASK-{{FEATURE_NUM}}-YY, or "None">
NOTES: <1-2 line summary of scope reconciliations or deferred items, or "None">
```

---

## Template B — Fix Research Review Findings

Use this after `.agents/prompts/mcp-feature-research-review-template.md` returns `STATUS: CHANGES_REQUESTED`.

```text
@Gemini Local Workspace

TARGET:
- Project: D:\Games\Volam\RustClient (pass `workspace_path: "D:\\Games\\Volam\\RustClient"` on every tool call)
- Branch: verify via `git branch --show-current` (stay on current branch; NEVER switch branches, commit, push, or touch `main`)
- Feature: Fix feature-research review findings for {{FEATURE_ID}} — {{FEATURE_TITLE}} (fix iteration {{FIX_ITERATION}} of 3)
- Mode: Planning & research ONLY — update evidence files, task docs, and indexes; NEVER edit Rust source code, `Cargo.toml`, or test files.

CONTEXT:
- Previous research output is uncommitted in the working tree; inspect it with `git status` and `git diff`.
- Feature doc: `{{FEATURE_DOC}}` (caveats: {{FEATURE_DOC_CAVEATS}})
- Canonical unpacked binary: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (19,681,280 bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`).
- Files produced/modified by previous research run:
{{EVIDENCE_AND_TASK_FILES}}

REVIEW FINDINGS TO RESOLVE (all of them, highest severity first):
{{REVIEW_FINDINGS}}

EXECUTION RULES (mandatory):
1. Run autonomously to completion — do not pause for confirmation unless a finding requires user-level product decision (return `STATUS: NEEDS_CLARIFICATION`).
2. Windows shell: use PowerShell `;` (not `&&`) and `git grep -n` or `Select-String` (`rg` may be unavailable).
3. Verify every fix against the real legacy binary/PAK (via REA MCP / `objdump` / `rizin` / byte scans) and/or the live Rust codebase (`crates/`). Never patch a finding with a guess.
4. Evidence updates: if correcting or extending an existing/committed evidence file, append `## Addendum ({{DATE}})` at the bottom (never rewrite original text). If adding a new subject, create `docs/evidence/<kebab-case>.md` with the Required Header and update `docs/evidence/README.md`.
5. Task updates:
   - Fix every missing requirement, unwired seam, orphaned state, wrong anchor symbol/signature, missing `Depends on` serialization, wrong `Complexity`, or incomplete `Done when` (must remain scoped verification only, never `--workspace`).
   - Keep every task doc faithful to `docs/05_TASK_CREATION.md` §2–§3 (~150-line cap, literal code contracts, `~1,500`-line test-file rule, English only).
   - If you add, split, or drop tasks, synchronize `docs/tasks/{{FEATURE_ID}}/INDEX.md` and the `{{FEATURE_ID}}` + `TOTAL` rows in `docs/tasks/MASTER_TASK_INDEX.md`.
6. Do NOT modify `{{FEATURE_DOC}}`, frozen `RE-FINDINGS.md`/`GHIDRA-FINDINGS.md`, any Rust source/`Cargo.toml`/test files, and do NOT run `git add/commit/push/checkout/merge`.

End your final response with this exact structured block:
STATUS: COMPLETED | NEEDS_CLARIFICATION | FAILED
MODIFIED_FILES:
- <relative path from D:\Games\Volam\RustClient, or "None">
VERIFICATION:
- <REA tool call, binary/PAK command, or codebase check>: <PASS | FAIL> (<1-line summary>)
QUESTIONS:
- <question 1 (only if STATUS: NEEDS_CLARIFICATION, otherwise "None")>
UNKNOWNS:
- <U-n: 1-line gap + verification plan + owning TASK-{{FEATURE_NUM}}-YY, or "None">
NOTES: <one line per finding: "RF-XX: FIXED (<what changed>) | NOT FIXED (<reason>)">
```

---

## Optional Variant — Phase A Only (Research without Task Creation)

If you want to review the RE evidence before generating task docs, make these edits to **Template A**:
1. Replace `Mode:` with `Mode: Research ONLY (Phase A) — write/update docs/evidence/*.md and docs/evidence/README.md only; do NOT create task docs or edit INDEX.md / MASTER_TASK_INDEX.md.`
2. In `READ FIRST`, remove items 6 and 10 (keep `docs/05_TASK_CREATION.md` §1–§2 only so findings are shaped for task creation).
3. Delete `PHASE B`.
4. In `Evidence ownership`, set `Used by: (pending task creation)`.
5. In `FINAL RESPONSE`, replace `Task List` with `PROPOSED Task Breakdown (ID, title, target files, Complexity, Depends on, Evidence §, U-n STOP conditions)`.
