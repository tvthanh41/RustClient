# Staged Review v2 — Shared Stage Rules (`{{STAGE_RULES}}`)

Insert this `text` block at `{{STAGE_RULES}}` at the top of every staged MCP prompt (Stage 1 Evidence, Stage 2 Scope/Facts/Plan, Stage 3 Draft, Stage 4 Unified Verify). Fill `{{TASK_ID}}`, `{{STAGE_NAME}}` and `{{WORK_DIR}}` (`.agents/tmp/doc-review-v2/<TASK_ID>`).

```text
@Gemini Local Workspace

PROJECT: D:\Games\Volam\RustClient — pass `workspace_path: "D:\\Games\\Volam\\RustClient"` on every tool call. Do not switch branches. Never run `git add/commit/push/checkout/merge/reset/stash/restore`.
STAGE: {{STAGE_NAME}} of the v2 staged task-doc review for {{TASK_ID}}. Earlier stages ran in separate sessions; their results exist ONLY in `{{WORK_DIR}}` files listed under INPUTS. Do this stage's work only.

CONTEXT BUDGET (mandatory — a bloated context produces wrong answers):
1. Open only the files and line ranges listed under INPUTS. Find anything else with `search_code` or `codegraph_explore`, then read only the returned range.
2. Never read a whole file longer than 400 lines (the manifest marks them RANGE-ONLY). Read at most 150 lines per `read_file` call, centered on the symbol you need.
3. Never re-read a range you already hold. Read process docs only at the line ranges given in the manifest.
4. No recursive directory listings. Never call `list_downstream_mcp_tools` on `rea`.

BOUNDARIES:
- Work only inside D:\Games\Volam\RustClient. Never access, search or cite D:\Games\Volam\Dev2021\ or anything under it. Read-only external paths are allowed only when this stage names them: D:\Games\Volam\Client-2021-Offline-Original and C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe.
- Never edit `.rs`, `Cargo.toml`, `docs/features/*.md`, `RE-FINDINGS.md` or `GHIDRA-FINDINGS.md`. Write only the files this stage lists under OUTPUTS (Stage 1 may also append a dated addendum to an owning `docs/evidence/<subject>.md` file ONLY when it has direct reproducible proof of a discrepancy, never rewriting original text).
- Never guess legacy behavior, signatures or widget data. Mark it UNVERIFIABLE or ask under QUESTIONS.
- PowerShell 5.1 (`;`, not `&&`). English only.
- Write each OUTPUTS file completely before replying. Your reply is ONLY the final block of this prompt, unchanged in shape.
```
