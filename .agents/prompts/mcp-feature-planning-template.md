# MCP Prompt Template — Feature Planning (RE Research + Task Creation)

Template for `gemini-web-bridge` `submit_task` prompts that plan a new feature.
The MCP workspace agent does not load `AGENTS.md`, rules, or skills, so the prompt
carries the project context and the rules itself.

## How to use

1. Copy the prompt from the **Template** section below.
2. Replace every `{{PLACEHOLDER}}` using the **Placeholder guide**.
3. For research without task creation, apply the **Variant** edits at the bottom.
4. Check that no `{{` is left in the prompt.
5. Submit with: `model: <Neon>` (RE-heavy planning; never Hydrogen), `wait: false`,
   `strict_model: true`, `close_tab_on_complete: true`.

## Placeholder guide

| Placeholder | What to put | Where to find it |
| :--- | :--- | :--- |
| `{{FEATURE_ID}}` | e.g. `FEAT-18` | `docs/tasks/MASTER_TASK_INDEX.md` |
| `{{FEATURE_NUM}}` | Two-digit number, e.g. `18` (used in `Task-18-YY`) | Same |
| `{{FEATURE_TITLE}}` | Short English title, e.g. `Lua Scripting VM, Hotkeys/SmartEsc & Automation Hooks` | Feature doc heading |
| `{{FEATURE_DOC}}` | e.g. `docs/features/FEAT-18-LUA-AND-AUTOMATION.md` | `docs/features/` |
| `{{FEATURE_DOC_RELATIVE_TO_DOCS}}` | Feature doc path without the leading `docs/`, e.g. `features/FEAT-18-LUA-AND-AUTOMATION.md` | Same |
| `{{FEATURE_DOC_CAVEATS}}` | Known stale/wrong items in the feature doc (missing referenced files, outdated crate layout), or `None known` | Skim the feature doc |
| `{{BRANCH}}` | e.g. `feat/FEAT-18-lua-and-automation` | AGENTS.md naming convention |
| `{{CURRENT_STATE}}` | 1–3 lines: which features are done/in progress, whether this feature has a task folder, what the master index currently says for it | `MASTER_TASK_INDEX.md` |
| `{{LEGACY_TARGETS}}` | Binaries/resources holding the logic, e.g. `lualibdll.dll, z_unpacked.exe (KShortcutKeyCentre), Ui/autoexec.lua (likely inside PAK)` | Feature doc metadata ("Module gốc") |
| `{{RELATED_EVIDENCE}}` | Bullet lines `docs/evidence/<file>.md (<one-line subject>)` for existing evidence that overlaps this feature | `docs/evidence/README.md` index; grep feature keywords in `docs/evidence` |
| `{{OVERLAPPING_CODE}}` | Bullet lines of Rust files that already implement part of the feature, with one-line notes | Grep feature keywords in `crates/` |
| `{{RESEARCH_QUESTIONS}}` | Numbered `Q1.`… questions; one per sub-feature. Always include a gap analysis vs `{{OVERLAPPING_CODE}}` and a final "reconcile the feature doc's proposed tasks with reality" question | Feature doc sub-features + your own judgment |
| `{{EVIDENCE_NAME_EXAMPLES}}` | 1–2 example kebab-case file names, e.g. `lua-vm-and-script-bindings.md` | Your choice |
| `{{INDEX_FORMAT_REF}}` | An up-to-date feature index to copy the layout from, e.g. `docs/tasks/FEAT-17/INDEX.md` | Most recent feature folder |
| `{{DATE}}` | Today, `YYYY-MM-DD` (for addendum headings) | — |

---

## Template

```text
@Gemini Local Workspace In project folder D:\Games\Volam\RustClient, plan the feature {{FEATURE_ID}} ({{FEATURE_TITLE}}) in two phases: PHASE A = reverse-engineering research written to evidence files; PHASE B = task documents created from that evidence. This is planning only: do NOT write or modify any Rust code, Cargo.toml, or tests, and do NOT run git checkout/commit/push (stay on the current branch, leave all changes uncommitted).

PROJECT CONTEXT (you will not get this from anywhere else):
- Rust rebuild of the legacy Kingsoft "Vo Lam Truyen Ky 2" (JX2) game client. List crates/ to see the current workspace crates; do not assume a crate exists unless it is there.
- Current state: {{CURRENT_STATE}}
- Legacy client: D:\Games\Volam\Client-2021-Offline-Original (28 .exe/.dll). Extracted research data: D:\Games\Volam\Jx2_2017_Research. Game scripts/resources may live inside the PAK archives (jx2-vfs reads them) rather than as loose files.
- Legacy targets for this feature: {{LEGACY_TARGETS}}
- Canonical unpacked executable for ALL static analysis: C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe (19,681,280 bytes, SHA-256 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e). Never use any other z_unpacked.exe copy (D:\Games\Volam\Dev2021\Client2021\z_unpacked.exe is a different unpack with different VAs). The shipped z.exe is an Enigma-packed third-party repack ("JX2-VIP-2022"), not the official client. z_unpacked.exe has no PDB: function names in docs are analyst labels, so always cite VA + SHA-256.

READ FIRST (only these, only the sections you need):
1. docs/00_INDEX_AND_ARCHITECTURE.md — architecture map.
2. {{FEATURE_DOC}} — the feature promise (may be written in Vietnamese; treat it as UNVERIFIED planning prose, not truth). Known caveats: {{FEATURE_DOC_CAVEATS}}
3. docs/REVERSE_ENGINEERING_WORKFLOW.md — mandatory RE protocol: binary inventory (§1), tooling matrix + Ghidra timeout invariants (§2, §2.1), standard protocol (§3), negative-result rule (§6).
4. docs/evidence/README.md — the mandatory evidence-file format and index.
5. docs/05_TASK_CREATION.md — the whole document (inputs/outputs, decomposition rules, THE task template in §3, post-creation steps in §4).
6. docs/02_TASK_EXECUTION_FRAMEWORK.md §6 only — task naming rules.
7. docs/ENGINEERING_QUALITY_GATE.md §2 (5 DoD questions, answered by each task's "Done when" boxes) and §8 (scoped verification commands that go into "Done when").
8. Existing related evidence (link or addend, never duplicate):
{{RELATED_EVIDENCE}}
9. Existing Rust code that already overlaps this feature:
{{OVERLAPPING_CODE}}
10. Format reference for the feature index only: {{INDEX_FORMAT_REF}} (copy its table layout, not its content).

REVERSE-ENGINEERING TOOLING — use the REA MCP server ("rea"), exactly as the project does:
- Native binaries: `open_binary` with the absolute path, then verify the SHA-256 it reports via `binary_session` before citing any VA. Keep the session open and reuse it; do not open duplicate sessions; `close_binary` only when Phase A is finished.
- Fast, instant paths first: `inspect_with_objdump` (headers/sections/exports/disassembly), `inspect_pe_resources`, `search_strings`, `search_bytes`, `read_bytes`, `address_to_file_offset`, `execute_rizin_command` (instant VA disassembly).
- Deeper analysis once warm (Ghidra provider; the first call can take minutes on the 19.6 MB exe — NEVER cancel or retry an in-flight Ghidra call, it discards the database): `search_procedures`, `analyze_function <VA>`, `procedure_pseudo_code`, `procedure_assembly`, `xrefs`, `find_xrefs_to_name`, `procedure_callers`/`procedure_callees`, `trace_call_path`.
- Use `list_unknowns` / `record_unknown` to track open questions; cite REA Evidence IDs in the evidence files next to the VA.
- Runtime (Frida: `start_frida_session` / `instrument_with_frida`) only if static analysis cannot answer a question; document anti-dump limitations.
- If REA is unavailable or a call fails, fall back to objdump/rizin/byte scans, say so in the evidence file, and record any remaining gap as U-n. Never guess.

PHASE A — RESEARCH QUESTIONS (answer each with evidence or an explicit U-n unknown):
{{RESEARCH_QUESTIONS}}

PHASE B — TASK CREATION (only after Phase A evidence files are written):
1. Decompose per docs/05_TASK_CREATION.md §2: one cohesive behavior/seam per task, typically 1–4 production files + 1 test file, layered wire/types → core state/logic → integration → seam tests; tasks touching the same file are sequenced via "Depends on"; ~150 lines max per task document; every task executable by an entry-level model in one pass (literal code contracts, all decisions made, every unknown a U-n STOP condition). Drop or defer anything already implemented and say so in your final response.
2. Write each task as docs/tasks/{{FEATURE_ID}}/Task-{{FEATURE_NUM}}-YY.md (YY = 01, 02, …; naming per 02 §6) using EXACTLY the template in docs/05_TASK_CREATION.md §3, plus one extra header line directly under "Branch": `- **Complexity:** [Complexity: Medium]` or `- **Complexity:** [Complexity: High]` (the automated task runner routes models from this line; append `— do not assign to Hydrogen` for tasks needing RE or deep cross-crate judgment). Use `- **Branch:** {{BRANCH}}`. Each "Evidence" line links the evidence file(s) and exact sections/rows used; tasks link evidence, never paste VA tables or asm.
3. "Done when" must make the 5 DoD questions answerable: named production caller (no orphaned capability), named seam test in a named test file (new file if the target would exceed ~1,500 lines), concrete observable values, scoped verification only (`cargo test -p <crate> --lib`, `--test <target>` for every affected target, scoped `cargo clippy -p <crate> ... -- -D warnings`, `cargo fmt -p <crate> -- --check`; never `cargo test --workspace`). If a task creates a new crate, it must also cover adding it to the workspace Cargo.toml and name that in its Steps.
4. Create docs/tasks/{{FEATURE_ID}}/INDEX.md in the same layout as {{INDEX_FORMAT_REF}}: header links to ../MASTER_TASK_INDEX.md and ../../{{FEATURE_DOC_RELATIVE_TO_DOCS}}, a counts table, then one row per task: Task link | Title | Complexity / Target Model | Status `[ ] Planned` | Depends on. Navigation and statuses only — no prose, evidence, or results.
5. Update ONLY the {{FEATURE_ID}} row of docs/tasks/MASTER_TASK_INDEX.md (real task count, Planned count, link to {{FEATURE_ID}}/INDEX.md) and recompute the TOTAL row. Change nothing else in that file.

RULES (mandatory, these replace the project's agent rules file you cannot see):
- Write ALL new documents in English (keep original game terms/resource paths as-is).
- Findings go ONLY into evidence files under docs/evidence/: one file per subject, kebab-case name (e.g. {{EVIDENCE_NAME_EXAMPLES}}), using the exact Required Header from docs/evidence/README.md, with "Used by" listing the new TASK-{{FEATURE_NUM}}-YY IDs; add one row per new file to the README index table. Existing evidence files are write-once: corrections/extensions go in a dated "## Addendum ({{DATE}})" at the bottom, never rewrite original text.
- Every claim needs reproducible evidence: binary path + SHA-256, VA and/or file offset, the exact REA tool call or command, REA Evidence ID when available, and a confidence tag (observed / derived / inferred).
- Never conclude "does not exist / impossible" without checking all binaries in the client directory with ASCII + UTF-16LE + GBK scans; a 0-hit result needs 2 independent methods. Otherwise record "not yet observed + hypothesis + verification plan" as a U-n unknown, owned by the task that needs the answer.
- Prefer the unpacked binaries (Engine.dll, Shiina.dll, represent3.dll, z_unpacked.exe, and any other unpacked DLL owning this feature). Claiming a binary is "packed" requires ≥3 PE indicators.
- Do NOT edit the feature doc, any docs/tasks/FEAT-*/RE-FINDINGS.md or GHIDRA-FINDINGS.md (frozen legacy), any other feature's files, or any source code.
- Code comments in literal step snippets follow the project rule: explain only the *why*, one line, cite evidence as `// See docs/evidence/<file>.md`; no task narratives in comments; deferred work only as `// TODO({{FEATURE_ID}}-YY)`.

FINAL RESPONSE: a short summary of the key findings per research question, then the task list (ID, title, complexity, depends on, one-line scope), then this exact structured block:
STATUS: COMPLETED | NEEDS_CLARIFICATION | FAILED
MODIFIED_FILES:
- <relative path from D:\Games\Volam\RustClient, or "None">
VERIFICATION:
- <REA tool call or command>: <PASS | FAIL> (<short 1-line summary of what it proved>)
QUESTIONS:
- <question 1 (only if STATUS: NEEDS_CLARIFICATION, otherwise "None")>
UNKNOWNS:
- <U-n: one-line gap + verification plan + owning TASK-{{FEATURE_NUM}}-YY, or "None">
NOTES: <1-2 line summary or "None">
```

---

## Variant: research only (no task creation)

To run Phase A alone, make these edits to the filled prompt:

1. First sentence: replace "in two phases … created from that evidence" with
   "as reverse-engineering research written to evidence files only".
2. READ FIRST: keep only items 1–4, 8, 9 (and §1–§2 of `docs/05_TASK_CREATION.md`
   so findings are shaped for task creation).
3. Delete the whole `PHASE B` block and item 10.
4. Add to RULES: `Do NOT create task documents or folders, and do NOT edit docs/tasks/MASTER_TASK_INDEX.md.`
5. FINAL RESPONSE: replace "the task list" with "a PROPOSED task breakdown (ID, title,
   target crate/files, depends on, evidence section, U-n STOP conditions, suggested Complexity)".
6. In the evidence "Used by" rule, write `Used by: (pending task creation)`.

## Example research questions (FEAT-18)

```text
Q1. Lua VM: which Lua version/API does lualibdll.dll implement (exports, version strings)? Which functions does z_unpacked.exe register into Lua, and which script files does the client load at startup (locate them in loose files or PAK and extract their content)?
Q2. Command registry: the exact AddCommand set and syntax from the real autoexec.lua (or equivalent), and how a typed console command is dispatched.
Q3. KShortcutKeyCentre: default key → action table, where it is defined (script vs binary), and where custom bindings are persisted (file, section/key names).
Q4. Esc behavior: what the legacy Esc chain actually does, and a GAP ANALYSIS against the existing Rust `smart_esc` in crates/jx2-ui/src/shell/mod.rs. Do not plan work that already exists.
Q5. Automation hooks: does the legacy client itself contain such logic? Which existing Rust APIs would a built-in hook call? Flag any server-protocol risk.
Q6. Reconcile the feature doc's proposed tasks with reality: which are still valid, split, re-scoped, or dropped, and the correct crate placement in today's workspace.
```
