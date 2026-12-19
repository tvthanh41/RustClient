# Binary Evidence Spot-Check Fragment

Read this fragment only for a single or batch review that needs to verify cited binary details. Insert the text block at `{{BINARY_EVIDENCE}}` and replace `{{DATE}}` with the current date in `YYYY-MM-DD` format.

```text
Read the sections of docs/REVERSE_ENGINEERING_WORKFLOW.md relevant to this spot-check before inspecting the cited evidence.

REVERSE ENGINEERING (read-only verification):
- Use the REA MCP server ("rea"). Canonical binary: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (19,681,280 bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) — never another copy.
- `open_binary`, verify SHA-256 via `binary_session`, prefer instant tools (`inspect_with_objdump`, `search_strings`, `read_bytes`, `execute_rizin_command`), then Ghidra-backed `analyze_function` / `procedure_pseudo_code` / `xrefs` (never cancel an in-flight Ghidra call).
- Any new or corrected binary finding goes ONLY as a dated `## Addendum ({{DATE}})` on the cited `docs/evidence/` file — never inside any task doc, never rewriting original evidence text.
```
