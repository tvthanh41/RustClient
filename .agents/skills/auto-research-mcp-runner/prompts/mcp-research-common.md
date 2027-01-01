# Research MCP Runner — Shared Common Rules (`{{COMMON_RULES}}`)

Insert this `text` block at `{{COMMON_RULES}}` at the top of **every** MCP prompt (both Orchestrator rounds and Sub-Agent runs). Fill all placeholders once per research task from `<R-XX>.md` and user instructions, and carry them verbatim into every stateless MCP call for that task.

## Placeholder Guide

| Placeholder | What to put | Source |
| :--- | :--- | :--- |
| `{{TASK_ID}}` | Research task ID (e.g., `R-19B`) or ad-hoc slug (e.g., `ADHOC-ibshop-audit`) | `R-XX.md` filename or coordinator |
| `{{TASK_FILE}}` | Repo-relative path (e.g., `docs/tasks/RESEARCH/R-19B.md`) or `NONE (ad-hoc)` | Research queue |
| `{{ROLE_LABEL}}` | Active role & round (e.g., `Orchestrator (Round 1/4)` or `Sub-Agent r1-sa1 (Round 1)`) | Coordinator |
| `{{WORK_DIR}}` | Task-scoped gitignored temp dir: `.agents/tmp/research/{{TASK_ID}}` | Coordinator |
| `{{DATE}}` | Current date `YYYY-MM-DD` (for evidence headers, dated addenda, and logs) | Coordinator |
| `{{TARGET_FEATURES}}` | Target feature(s) for output tasks (e.g., `FEAT-17, FEAT-14`) or `NONE` | `Target Feature(s)` in `R-XX.md` or user override |
| `{{OUT_OF_SCOPE}}` | Explicit exclusions for this task (e.g., sibling research IDs, excluded tasks) or `None` | `Out of Scope` in `R-XX.md` or user override |
| `{{SPECIAL_REQUIREMENTS}}` | Task-specific or user-supplied rules/overrides (e.g., `No Frida / no live VM`, `Evidence-only — do not create implementation tasks`, `Skip Claim 3`, `Dry-run report only — do not edit docs/`), or `None` | User prompt + task-specific constraints |

```text
@Gemini Local Workspace

PROJECT: D:\Games\Volam\RustClient — pass `workspace_path: "D:\\Games\\Volam\\RustClient"` on every tool call.
TASK: {{TASK_ID}} | SOURCE: {{TASK_FILE}} | ROLE: {{ROLE_LABEL}} | WORK_DIR: {{WORK_DIR}} | DATE: {{DATE}}
TARGET_FEATURES: {{TARGET_FEATURES}}
OUT_OF_SCOPE: {{OUT_OF_SCOPE}}

SPECIAL REQUIREMENTS FOR THIS TASK (binding; override lower-level defaults except hard safety/path/git rules below):
{{SPECIAL_REQUIREMENTS}}

STATELESS HANDOFF RULE:
- Earlier rounds and sibling sub-agents ran in separate sessions with zero shared chat memory; their results exist ONLY in `{{WORK_DIR}}` files named in this prompt. Do not assume prior conversation memory.

CONTEXT BUDGET (mandatory — a bloated context produces wrong answers):
1. Open only the files and line ranges needed for your assigned scope. Locate symbols with `search_code` or `codegraph_explore` first, then read only the returned range.
2. Never read a whole file longer than 400 lines; read at most 150 lines per `read_file` call centered on the symbol you need.
3. Never re-read a range you already hold. No recursive directory listings. Never call `list_downstream_mcp_tools` on `rea`.

HARD BOUNDARIES (never overridden):
- Stay on the current branch. NEVER run `git add`, `git commit`, `git push`, `git checkout`, `git merge`, `git reset`, `git stash`, or `git restore`.
- Work strictly inside `D:\Games\Volam\RustClient`. NEVER access, read, search, or cite `D:\Games\Volam\Dev2021\` or anything under it.
- Allowed read-only external paths ONLY when required by this task:
  1. Canonical unpacked exe: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (19,681,280 bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`). Verify SHA-256 before citing VAs.
  2. Legacy client DLLs & PAKs: `D:\Games\Volam\Client-2021-Offline-Original` (`Shiina.dll`, `represent3.dll`, `Engine.dll`, `LuaLibDll.dll`, `sound.dll`, `data\*.pak`).
  3. Live VM credentials (only if dynamic capture is required and not forbidden by SPECIAL REQUIREMENTS): read `.vm-credentials.local` locally; NEVER copy credentials into docs, tmp files, or replies.
- NEVER edit `crates/**`, `Cargo.toml`, `Cargo.lock`, `docs/features/*.md`, `RE-FINDINGS.md`, or `GHIDRA-FINDINGS.md`.
- All created/updated docs and tmp handoff files MUST be in English (keep Vietnamese only when quoting legacy game terms or resource paths).

RE & EVIDENCE HYGIENE:
- Prefer unpacked DLLs and fast tools (`objdump`, `rizin`, Python byte/string scans) before invoking Ghidra.
- Double-negation rule: never claim "absent / 0 hits" without >=2 independent methods/encodings (ASCII + UTF-16LE + GBK, byte scan + disassembly).
- Cite reproducible anchors (file:line/symbol, VA + SHA-256, PAK path/hash, commands run, confidence: observed/derived/inferred).
- PowerShell 5.1 syntax (`;`, not `&&`). Keep tmp reports concise; never dump giant raw files or disassembly logs.
```
