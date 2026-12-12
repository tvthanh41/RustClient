# Reverse Engineering (RE) Workflow — Preventing False Conclusions

> **Why this document exists:** During FEAT-08, agents made **two false negative conclusions**:
>
> 1. Concluded *"color table could not be found, had to infer"* → In reality, the **44-color table** was in `Shiina.dll` (file offset `0x102300`), missed only because initial scanning omitted files.
> 2. Concluded *"z.exe is packed so it cannot be extracted"* as a blanket assertion → In reality, `Shiina.dll`, `represent3.dll`, and `Engine.dll` are **completely unpacked**, and `z.exe` itself still exposes **imports, resources, and version info**.
>
> This document formalizes the **mandatory reverse engineering workflow**, 28-binary inventory, and measured evidence.

---

## 1. Binary Inventory & Packing Status (Measured 2026-11-07)

Client directory: `D:\Games\Volam\Client-2021-Offline-Original` (28 `.exe/.dll` files, excluding `data/`).

| File | Size (bytes) | Format | Sections | Packed? | Evidence |
| :--- | ---: | :--- | --- | :--- | :--- |
| `Shiina.dll` | 2,185,728 | PE32 x86 | 5 (.text/.rdata/.data/.rsrc/.reloc) | **No** | .text entropy 6.32; imports 11 DLLs; contains TCVN3/44 colors/ASF/iconv |
| `represent3.dll` | 1,379,840 | PE32 x86 | 5 | **No** | entropy 6.58; 34 configuration keys; `ASF` loader; `gdiplus` |
| `Engine.dll` | 227,840 | PE32 x86 | 5 | **No** | entropy 6.47; `WS2_32`/`LuaLibDll` |
| `localization.dll` | 172,032 | PE32 x86 | 5 | **No** | entropy 5.46 |
| `LuaLibDll.dll` | 118,784 | PE32 x86 | 5 | **No** | entropy 5.95 |
| `So2Game.exe` | 1,771,008 | **.NET (CLR v4.7)** | 3 | **No** | assembly `Jx2ShiinaClient`, 5 types/54 methods; imports `mscoree.dll` |
| `jxq.exe` | 5,267,048 | PE32 x86 (TCC) | 12 (`.text`, `.data`, `/4`, `/18`, … `.symtab`) | **No** | .text entropy 5.67; TinyCC-style sections |
| `z.exe` | 5,243,392 | PE32 x86 | 7 (6 unnamed; 5 **RWX**) | **YES — Enigma Protector** | entropy 8.00; raw 875 KB ↔ vsize 7.95 MB; entrypoint in `.data`; 7 `Enigma` strings |
| `data.dll` | 1,922,232 | PE32 x86 | 7 random names (`vnugisrl`…) | **YES** | entropy 7.90; invalid section names |
| `cfeapplt.exe` | 1,554,640 | PE32 x86 | 7 (4 raw = 0, `.csm0/.csm1`) | **YES** | entropy 8.0; empty raw sections |
| `mfc71/msvcr*/msvcp*` | — | PE32 | Standard MS | No | Microsoft C/C++ runtimes |

**Key Takeaway:** *The client as a whole is NOT "packed"* — only **3 files** are protected (`z.exe`, `data.dll`, `cfeapplt.exe`). The vast majority of engine, text, and font logic resides within **completely readable DLLs**.

### 1.1. What Is `z.exe` in Reality?

Version info extracted from `.rsrc` (UTF-16LE):

| Field | Value |
| :--- | :--- |
| CompanyName | `TuyetPhanIT` |
| FileDescription | `JX2-VIP-2022` |
| FileVersion | `1.0.0.17` |
| ProductVersion | `1.0.0.11` |
| InternalName / OriginalFilename | `so2game.exe` |
| Comments | `Tuyet Phan Love Eopi Noriko` |

⇒ This is a **third-party private server repack ("JX2-VIP-2022")** of `so2game.exe`, protected by **Enigma Protector**. The import table is intact and proves it loads `shiina.dll` (function `TGetLimitLenString`), `LuaLibDll`, `MSVCP90`, `WS2_32`, etc. ⇒ **`z.exe` is the actual game client**, not a launcher.

> Scope note: Because `z.exe` is a third-party repack, **never equate its behavior with the official VNG client** when drawing conclusions about gameplay formulas.

### 1.2. Canonical Location of Unpacked Binary (`z_unpacked.exe`) (MANDATORY)

> [!IMPORTANT]
> When performing static analysis, disassembly, or symbol verification on the unpacked client executable, **ALWAYS AND ONLY USE**:
> - **Path:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
> - **File Size:** `19,681,280` bytes (approx 19.6 MB)
> - **SHA-256:** `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
>
> **STRICT RULE:** Never search or use any other `z_unpacked.exe` or temporary binaries in `Dev2021` or other folders. Always verify the SHA-256 matches `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`.

### 1.3. Live Test VM Access (Gitignored Credentials)

When inspecting the live GameServer VM (`SO2GameSvrD`, loose server tables/scripts, or `tcpdump` packet captures), read the SSH connection details, hostkey fingerprint, and server paths from the gitignored root file [`.vm-credentials.local`](file:///d:/Games/Volam/RustClient/.vm-credentials.local). **Never copy credentials into tracked documentation, code, or git commits.**

---

## 2. Tooling Matrix (Verified 2026-11-07)

| Tool | Status | Notes |
| :--- | :--- | :--- |
| **Python + Custom PE Parser** | ✅ Available | Primary daily workhorse; sample script in §4.1 |
| **objdump (msys64)** + `inspect_with_objdump` (REA) | ✅ Available | Disassembly/symbols/sections, **no automatic xrefs** |
| **REA `inspect_pe_imports` / `inspect_pe_exports` / `inspect_pe_resources`** | ✅ Available | Structured import/export/resource inspection |
| **REA Managed (`inspect_managed_artifact/members`)** | ✅ Available | Reads .NET metadata, user strings, call edges |
| **Frida (REA `start_frida_session` / `instrument_with_frida`)** | ✅ Available (verified with `cmd.exe`) | Used for **dynamic extraction** |
| **Ghidra** | ✅ Available (2026-11-07) | `GHIDRA_INSTALL_DIR=C:\Ghidra\ghidra_12.1.4_PUBLIC`, `JAVA_HOME=JDK 25`; REA 6.8.0 **only supports 12.1.x** (verified 12.1.4) and Java ≥ 21 64-bit. **Ghidra 12.2 is rejected by version gate**. `rea doctor` healthy; headless import tested successfully |
| **Rizin** | ✅ Available (2026-11-08) | `execute_rizin_command` / `rizin_debug_command` available; instantaneous VA disassembly without auto-analysis wait |
| **IDA / JEB** | ❌ Unconfigured | `REA_IDA_MCP_CONFIG` / JEB MCP |
| **Hopper** | ❌ macOS-only | Not used on Windows |
| **Kuna** | ❌ PE unsupported | ELF/Mach-O only |

⇒ Lack of a decompiler **never** means "impossible": objdump + raw byte scanning + pattern matching + Frida provide full visibility.

### 2.1. Resolving Ghidra MCP `Request timed out` (Root Cause & Fix)

**Symptom:** `open_binary` succeeds, but `search_procedures` / `list_procedures` / `analyze_function` return `Error: Request timed out`. Retrying repeatedly fails and gets slower.

**Root Cause (Measured, Not Speculated):**

| Layer | Default Timeout | Behavior |
| :--- | :--- | :--- |
| DSH MCP client (`@deepseek-ai/dsh-mcp-client`) | **60,000 ms** (`toolCallTimeoutMs`) | Terminates `tools/call` while Ghidra is still running import + auto-analysis |
| REA (`ghidra.startup_timeout_ms`) | 330,000 ms | REA is still waiting for Ghidra when the client cuts the connection |
| Ghidra headless | — | Initial import + auto-analysis of `z_unpacked.exe` (19.6 MB) **exceeds 60 seconds** |

**Fatal Catch:** REA documentation states: *"Cancelling an active Ghidra request terminates its ephemeral database… the next provider query imports the original artifact again"*. The client aborts ⇒ REA **discards the temporary database** ⇒ the next call **starts over from scratch** ⇒ exceeds 60s again ⇒ infinite retry loop.

**Definitive Solution:** In `%USERPROFILE%\.dsh\profiles\<profile>\cordis.patch.yml`:

```yaml
- id: rea-mcp
  config:
    serverName: rea
    transport: stdio
    command: npx
    args: [-y, rea-agents@6.8.0, mcp]   # Pin version, avoid breaking @latest
    toolCallTimeoutMs: 1800000          # 30 minutes: sufficient for initial analysis
    failOnStartupError: false
```

And internal REA settings:

```text
update_analysis_settings  ghidra.startup_timeout_ms = 540000   (9 minutes; must be lower than client)
update_analysis_settings  ghidra.decompile_timeout_seconds = 120  (stops runaway function decompilation)
```

**Operational Invariants (Mandatory):**
1. **Open the correct artifact** — All VAs in [`docs/tasks/FEAT-10/RE-FINDINGS.md`](tasks/FEAT-10/RE-FINDINGS.md) correspond to `%TEMP%\z_unpacked.exe`, **19,681,280 bytes**, `SHA-256 = 83BA1862E3D9ADC0651ED794B7F22F1BAA4A55E207C362ABCE6E1CCB8EC5421E`. The file `D:\Games\Volam\Dev2021\Client2021\z_unpacked.exe` (9,475,072 bytes) is a **different unpack** with different VAs. Always verify SHA-256 via `binary_session` or `open_binary`.
2. **Never abort an active Ghidra call** (unless willing to lose all progress).
3. **Warm up the session once and keep it open**: The first Ghidra call incurs the initial auto-analysis overhead; subsequent queries return in seconds. Do not `close_binary` prematurely.
4. **Use lightweight paths for quick queries**: `inspect_with_objdump` (headers/sections/symbols/disassembly, instant) and `read_bytes`/`inspect_pe_imports`/`inspect_pe_resources`.
5. **Function names in documentation are analyst labels, not binary symbols** — `z_unpacked.exe` **has no PDB**; Ghidra labels them `FUN_00xxxxxx`. Because Windows Ghidra P0 **does not permit database mutation** (`annotate_native_function` unsupported), labels do not persist across sessions. **Always reference by VA + SHA-256**, never grep by name alone.
   Example confirmed 2026-11-08: `0x00717100` = constructor `KWndScrollBar` (sets vtable `PTR_FUN_00897324`, zeroes `[this+0x194..0x1ac]`/`[this+0x3dc]`, calls `FUN_0063add0(this + 0x1b0)` = `m_SlideBtn`) — matches RE-FINDINGS §1.1.

**Tool Selection for Common Questions:**

| Question | Tool | Latency |
| :--- | :--- | :--- |
| "What are the arguments/callees of this function?" | `analyze_function <VA>` (once warm) | ~seconds |
| "What assembly instructions are at this VA?" | `procedure_assembly` / `read_function_instructions` | ~seconds |
| "Does this string or import exist?" | `search_strings`, `inspect_pe_imports` | Instant |
| "Section/layout/entropy details?" | `inspect_with_objdump`, `inspect_pe_*` | Instant |
| "Full pseudocode?" | `procedure_pseudo_code` (120s limit/function) | ~seconds to minutes |

---

## 3. Standard Reverse Engineering Protocol (Sequential)

### Step 0 — Comprehensive Binary Inventory
List **every** `.exe` and `.dll` (including subdirectories), not just the suspect file. Record size and SHA-256.

### Step 1 — Classify Packing with PE Evidence
A file is classified as "packed" ONLY with **≥3 concrete indicators**:
- Empty or randomized section names; **RWX** permissions;
- Entropy ≥ 7.9 on code sections;
- `raw_size` ≪ `virtual_size` (runtime unpacking);
- Entrypoint located in a data section;
- Packer identification strings (`Enigma`, `Themida`, `VMProtect`, `UPX`, `ASPack`…).

Absence of plain string matches does **NOT** justify calling a binary packed.

### Step 2 — Prioritize Unpacked Binaries (Where Logic Resides)
Standard search hierarchy for JX2:

| Target Domain | Correct Location |
| :--- | :--- |
| TCVN3, GBK tables, transcoding | `Shiina.dll` (embedded iconv; `TranscodeTCVNToUtf8`/`TranscodeANSIToUtf8`) |
| 44-color palette, rich-text tags, encoded text | `Shiina.dll` (`0x102300`; `TEncodeText`, `TFilterEncodedText`, `TGetEncodedTextLineCount`) |
| Font/text config, `ASF` loader, GDI/ClearType | `represent3.dll` (34 config keys; loader `0x1000C4C0`) |
| Network, Lua VM, game loop | `Engine.dll`, `z.exe` (if needed), `LuaLibDll.dll` |
| .NET Launcher | `So2Game.exe` (assembly `Jx2ShiinaClient`) |
| Data tables, UI templates, tags | `data/*.pak` (script.pak, ui.pak, settings.pak…) |

### Step 3 — Multi-Encoding Data Scanning
- Scan **ASCII**, **UTF-16LE**, and **GBK**;
- Scan the **entire file** (including `.rsrc`, `.data`, overlay), not just `.rdata`;
- Map **file offset ↔ VA** (using section headers) before drawing conclusions;
- For disassembly VAs: use `read_bytes` or objdump at the exact virtual address.

### Step 4 — When a Binary Is Truly Packed
1. Extract **readable portions**: import table, exports, resource/version info, overlay, UTF-16 in `.rsrc`.
2. **Dynamic extraction**: Run under Frida, await unpack, dump memory (§4.4). Document anti-dump limitations.
3. Locate **unpacked equivalents**: engine DLLs, .NET launchers, or alternative builds in the workspace.

### Step 5 — Evidence-Backed Conclusions
Every conclusion must state: SHA-256, offset/VA, commands/scripts run, confidence level (`observed`/`derived`/`inferred`).

**Where conclusions are written (mandatory):** every RE session writes its conclusions to the subject's evidence file in [`docs/evidence/`](evidence/) — one file per subject, with the header defined in [`docs/evidence/README.md`](evidence/README.md) — *before* any task relying on them is created. Task documents link the evidence file; they never contain the dumps themselves. Corrections to earlier conclusions are dated addenda in the same evidence file, never silent rewrites.

---

## 4. Reproducible Scripts & Recipes

### 4.1. PE Packing & Entropy Inventory Script

```python
import struct, math, os
def ent(b):
    if not b: return 0.0
    f=[0]*256
    for x in b: f[x]+=1
    return -sum((c/len(b))*math.log2(c/len(b)) for c in f if c)
d=open(path,'rb').read()
pe=struct.unpack_from('<I',d,0x3c)[0]
nsec=struct.unpack_from('<H',d,pe+6)[0]; opt=struct.unpack_from('<H',d,pe+20)[0]
sec=pe+24+opt
for i in range(nsec):
    off=sec+40*i
    name=d[off:off+8].rstrip(b'\x00')
    vsize,vaddr,rsize,raddr=struct.unpack_from('<IIII',d,off+8)
    chars=struct.unpack_from('<I',d,off+36)[0]
    print(name, hex(vaddr), vsize, rsize, round(ent(d[raddr:raddr+rsize]),2),
          'RWX' if chars & 0xE0000000 == 0xE0000000 else '')
```

### 4.2. Multi-Encoding String Search

```python
needles=[b'<sex>', b'<F3>', b'PageUp', b'<color']
for nd in needles:
    ascii_hits=d.count(nd)
    utf16_hits=d.count(nd.decode().encode('utf-16le'))
    print(nd, ascii_hits, utf16_hits)
```

### 4.3. Disassembly Without Ghidra

```powershell
objdump -d -M intel Shiina.dll > shiina.asm
objdump -p Shiina.dll            # imports/exports/sections
objdump -h z.exe                 # section headers + flags
```

Manual xref scanning: Search for `E8 rel32` (call) and `FF 15 [IAT]` (indirect call), computing `VA + 5 + rel32`.

### 4.4. Frida — Memory Dump Post-Unpack (Enigma)

```js
// dump.js — run with: frida -f z.exe -l dump.js
const m = Process.getModuleByName('z.exe');
const base = m.base;
console.log(JSON.stringify({base: base.toString(), size: m.size}));
setTimeout(() => {
  const chunks = [];
  for (let off = 0; off < m.size; off += 0x10000) {
    try { chunks.push(Array.from(new Uint8Array(base.add(off).readByteArray(0x10000) || new ArrayBuffer(0)))); }
    catch (e) { chunks.push([]); }
  }
  send({ dump: chunks });
}, 8000);   // Allow Enigma to complete runtime unpacking
```

- Use `send()` (not `console.log`) to transmit data back via REA.
- If anti-dump is active: call `Memory.protect(base, m.size, 'rwx')` before reading, iterate via `Process.enumerateRanges('rwx')`, or hook at the Original Entry Point (OEP).
- Verify dumps by checking for reconstituted import tables and strings.

### 4.5. .NET Inspection

```text
inspect_managed_artifact(path) -> assembly/module/MVID/types count
inspect_managed_members(path)  -> types, methods, call edges, user strings
```

`So2Game.exe` = `Jx2ShiinaClient` (5 types, 54 methods, 40 user strings) — WinForms launcher, **contains no game logic**.

---

## 5. Case Study: `<F3>` / `<sex>` — Evidence & Hypotheses

| Investigation | Result |
| :--- | :--- |
| Scanned 28 binaries (ASCII + UTF-16LE) for `<sex>`, `<F3>`, `<F5>`, `PageUp` | **0 hits** |
| `ui.pak` | 3 `<F3>`, 1 `<PageUp>` (inside `$Tip`/`$Text`) |
| `settings.pak` | 1 `<sex>` (NPC dialog) |
| `script.pak` (2,122 entries) | 0 hits |
| `Shiina.dll` parser vocabulary | only `enter`, `color`, `bclr`, `pic` |

**Hypotheses (Working):**
1. Tag evaluation in `z.exe` compares character-by-character, eliminating literal string references;
2. Tags are resolved at the data/scripting layer prior to feeding into the renderer;
3. Legacy renderer prints `<F3>` verbatim (since it is outside the parser vocabulary).

**Verification Plan:**
- Dynamic: Frida hook on `TEncodeText`/`TextOutA`, passing `<F3>` to observe output;
- Or compare with original in-game client screenshots of help screens displaying `<F3>`.

In FEAT-08, the safe resolution chosen was rendering **key caps** `[F3]` (Task-08-09) — preserving semantic meaning without relying on unproven dynamic assumptions.

---

## 6. Negative-Result Protocol (Rules for "Not Found")

Before writing *"does not exist / not found / impossible"*:

1. Did you inspect **all** binaries and data archives?
2. Did you test **ASCII + UTF-16LE + GBK** across `.rsrc`, `.data`, and overlays?
3. Did you verify using **2 independent tools** (byte scan + disassembly/objdump)?
4. Did you inspect **unpacked equivalent binaries**?
5. For packed binaries: did you extract readable headers (imports/resources) and formulate a dynamic plan?

If still unobserved, write: **"Not yet observed; hypothesis: ...; verification plan: ..."** — strictly never "impossible".

---

## 7. Historical Corrections Log

| Date | Previous False Conclusion | Observed Fact | Source |
| :--- | :--- | :--- | :--- |
| 2026-11-06 | "Color table unreadable, had to infer" | 44-color table located in `Shiina.dll` @ `0x10102F00` (file `0x102300`), 11-byte records, `_stricmp` comparison | Task-08-03 |
| 2026-11-07 | "z.exe is packed so it cannot be extracted" | Only 3/28 binaries packed; `Shiina.dll`/`represent3.dll`/`Engine.dll` uncompressed; `z.exe` exposes imports/resources/version info | §1 of this document |
