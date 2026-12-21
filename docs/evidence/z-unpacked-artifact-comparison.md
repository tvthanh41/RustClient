# Evidence: Supplied and Canonical Unpacked Client Comparison

- **Binaries:** Supplied `D:\Coding\UnpackVMP\z_unpacked.exe` — 9,466,880 bytes — SHA-256 `6c6bb832c9ed91457081af6ba1ba3e1ef3b64087c157bc131c98c047a82b8374`; canonical `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`.
- **Date:** 2026-12-21
- **Confidence:** Observed for hashes, PE metadata, mapped byte comparisons, import/export structures, and resource identity; inferred for artifact provenance and the cause of writable-data differences.
- **Reproduce:** PowerShell `Get-FileHash -Algorithm SHA256 -LiteralPath <path>`; `C:\msys64\ucrt64\bin\objdump.exe -f -h <path>`; `objdump.exe -p <path>`; the read-only [comparison script](file:///C:/Users/Thanh/.gemini/antigravity/brain/ea12f042-0c06-4773-a135-38a35b89397a/scratch/compare-pe.ps1) with its default paths. Run the script in a fresh PowerShell process because it defines C# types.
- **Used by:** User-requested artifact comparison; no implementation task allocated.

## Scope and method

Both inputs were read without executing or modifying either executable. The supplied file was explicitly selected by the user for comparison. The canonical artifact specified by [RE workflow section 1.2](../REVERSE_ENGINEERING_WORKFLOW.md#12-canonical-location-of-unpacked-binary-z_unpackedexe-mandatory) remains unchanged.

A PowerShell/C# parser read PE32 headers, section mappings, SHA-256 per raw section, import descriptors and thunks, export names/ordinals, and compared corresponding section bytes at equal RVAs. GNU objdump independently reported section layouts and data directories. Windows `FileVersionInfo` supplied version metadata. No decompiler, live debugger, or target execution was used.

Raw offsets differ, so comparing equal file offsets would misrepresent code identity. All section comparisons below align by RVA, with identical image bases of `0x00400000`.

## Observed identity and layout

| Property | Supplied artifact | Canonical artifact |
| :--- | :--- | :--- |
| File length | 9,466,880 bytes | 19,681,280 bytes |
| Format / machine | PE32 / i386 (`0x014c`) | Same |
| COFF timestamp | `1616945807` | Same |
| Sections | 6 | 7 |
| Entry-point RVA | `0x003aa757` | `0x012c250c` |
| Entry-point VA | `0x007aa757` | `0x016c250c` |
| SizeOfImage | `0x00908000` | `0x012c5000` |
| File / section alignment | `0x200` / `0x1000` | Same |
| File version / product version | `1.0.0.17` / `1.0.0.11` | Same |
| Company / description | `TuyetPhanIT` / `JX2-VIP-2022` | Same |
| Original filename | `so2game.exe` | Same |
| Bytes beyond last raw section | 0 | 0 |

The supplied artifact is 10,214,400 bytes (51.8991%) smaller. This is not evidence of new gameplay code or a different official client build.

## Observed mapped section comparison

Unnamed canonical sections are identified by their RVA.

| Supplied section | VA start | Supplied raw offset | Canonical raw offset | Bytes compared | Different bytes |
| :--- | :--- | :--- | :--- | ---: | ---: |
| `.text` | `0x00401000` | `0x00000400` | `0x00001000` | 4,579,328 | **0** |
| `.rdata` | `0x0085f000` | `0x0045e400` | `0x0045f000` | 622,592 | 2,381 |
| `.data` | `0x008f7000` | `0x004f6400` | `0x004f7000` | 3,219,456 | 738,976 |
| `.rdata2` | `0x00c09000` | `0x00808400` | `0x00809000` | 995,328 | **0** |
| `.rsrc` | `0x00cfc000` | `0x008fb400` | `0x008fc000` | 32,768 | **0** |

The full `.text` interval `0x00401000..0x0085efff` is byte-identical, including the bytes at both artifacts' supplied-file entry-point VA. Its section SHA-256 is `0201421b866aee11beb1c51d37bd0a9fb63c70f66383c22c0f2c693e3977054d` in both files. Entropy is 6.44968 bits/byte in both.

The additional read-only interval `.rdata2` has SHA-256 `7c3320db3956c87913bd95678cc63842ff1e95dd36c4f683cdd12dee29bae97c` in both files. The entire resource section has SHA-256 `57f5cad8e5f3099126784b995231096cb772201d70c487596d38c211cc207ff3` in both files.

Consequently, instruction addresses inside the shared `.text` remain applicable to both inputs. File offsets do not: for the five shared sections, supplied offsets are `0xc00` lower. Equal instruction bytes do not prove equal initialized data or runtime behavior.

## Observed imports and read-only data

The supplied PE import directory is at RVA `0x00907de0`, size `0x140`. It describes 15 DLL descriptors and 601 import entries, including 595 distinct normalized `dll!symbol` identities. All symbol entries were decoded without parser issues.

Its IAT directory is RVA `0x0045f000`, size `0x9a0`, corresponding to VA `0x0085f000..0x0085f99f`. **Every one of the 2,381 differing `.rdata` bytes lies within that IAT.** The remainder of `.rdata` is identical. For example, the supplied IAT contains RVAs pointing to import-by-name records, whereas the canonical image has values resembling process-resolved DLL addresses.

| DLL | Supplied import entries |
| :--- | ---: |
| `advapi32.dll` | 4 |
| `shiina.dll` | 132 |
| `GDI32.dll` | 10 |
| `IMM32.dll` | 1 |
| `KERNEL32.DLL` | 88 |
| `LuaLibDll.dll` | 27 |
| `MSVCP90.dll` | 76 |
| `MSVCR90.dll` | 134 |
| `NETAPI32.dll` | 1 |
| `oleaut32.dll` | 9 |
| `shell32.dll` | 2 |
| `user32.dll` | 73 |
| `version.dll` | 3 |
| `WS2_32.dll` | 29 |
| `ole32.dll` | 12 |

The canonical import directory is RVA `0x0109d098`, size `0x3d8`. It names the same set of 15 DLLs, but its thunk arrays begin with values outside the mapped executable RVAs; neither the custom parser nor objdump resolves those values to import-by-name entries. Examples include `0x765fd5f0` and `0x100e3a90`. This is a limitation of recovering names from that static artifact, not evidence that it imports zero functions.

The supplied artifact therefore presents more useful static DLL/API names. Measured decompiler speed and recovered call-graph completeness remain unknown.

## Observed writable data

At the shared `.data` RVA `0x004f7000`, 738,976 of 3,219,456 bytes differ (22.953443%). Among differing bytes:

- 738,937 are zero in the supplied image and nonzero in the canonical image.
- 8 are nonzero in the supplied image and zero in the canonical image.
- 31 are nonzero but unequal in both images.

The first differing VA is `0x008fd3a8`; the last is `0x00c08fef`. One contiguous unequal run starts at VA `0x00a76558` (supplied file offset `0x00675958`, canonical offset `0x00676558`) and spans 477,089 bytes. Its initial supplied bytes are zero and initial canonical bytes are `0xff`.

**Inference:** These differences are consistent with differing initialization/dump states and deliberate resetting of writable storage. The acquisition process and runtime initialization were not observed, so zeroing cannot be classified as correct restoration or data loss from this comparison alone. Preserve both files for global-data investigations.

## Observed higher-RVA layout and exports

The canonical image includes an unnamed raw section starting at RVA `0x00904000`, size `0x00796000`, and a final `.data` section at RVA `0x0109a000`, size `0x0022b000`. Both have executable and writable flags.

The supplied image instead has a 16,384-byte `.idata` section at RVA `0x00904000` and no final section corresponding to canonical RVA `0x0109a000`. Its entry point is in the shared `.text`, while the canonical entry point is in the high-RVA final section. The semantic purpose and necessity of omitted content were not established.

Both export directories decode to the same three names, ordinals and function RVAs:

| Ordinal | Name | Function RVA |
| ---: | :--- | :--- |
| 1 | `??4_Init_locks@std@@QAEAAV01@ABV01@@Z` | `0x003a9f8b` |
| 2 | `CoreGetShell` | `0x0000a970` |
| 3 | `DawnUiGetShell` | `0x00222290` |

GNU objdump reported `Invalid Ordinal Table rva` for the supplied export-name view. Direct RVA-to-file parsing found the three name strings, valid function indexes, and ordinal-table bytes `00-00-01-00-02-00`. Record this as a tool discrepancy; it does not establish an invalid export table or Windows-loader acceptance.

## Interpretation and remaining unknowns

The shared machine code, read-only data outside the IAT, resources, image base and export targets strongly support the interpretation that these are different representations of the same underlying client code. The supplied file improves import-name visibility and uses a smaller PE layout. It does not reveal additional code inside the shared `.text`.

- **U-COMP-1:** Runtime startup and behavior equivalence are unverified; neither executable was launched.
- **U-COMP-2:** Completeness of any claimed Enigma/VMProtect removal is unverified. Size, section names and entry-point changes alone cannot establish it; no protection-removal process was performed.
- **U-COMP-3:** The exact cause and correctness of writable-data differences remain unknown.
- **U-COMP-4:** Decompiler time, function recovery and call-graph improvement were not benchmarked.

Use the supplied image as a companion for import-aware analysis. Keep the canonical file and existing hash-bound evidence unchanged. Selecting a new canonical reference would require an explicit provenance/documentation decision and targeted initialization/runtime validation.

## Reproduction outputs

Session outputs are supplementary retained files, not replacement artifact identities:

- [Mapped comparison JSON](file:///C:/Users/Thanh/.gemini/antigravity/brain/ea12f042-0c06-4773-a135-38a35b89397a/scratch/pe-comparison.json).
- [Supplied objdump headers](file:///C:/Users/Thanh/.gemini/antigravity/brain/ea12f042-0c06-4773-a135-38a35b89397a/scratch/new-pe-headers.txt).
- [Canonical objdump headers](file:///C:/Users/Thanh/.gemini/antigravity/brain/ea12f042-0c06-4773-a135-38a35b89397a/scratch/reference-pe-headers.txt).

## Addendum (2026-12-21): Protection-indicator assessment

**Subject:** Whether the supplied 9,466,880-byte image still shows VMProtect or Enigma indicators. SHA-256 was rechecked and remains `6c6bb832c9ed91457081af6ba1ba3e1ef3b64087c157bc131c98c047a82b8374`.

### Observed checks

1. A whole-file, case-insensitive byte search checked `VMProtect`, `Enigma`, `.vmp`, `EP_Checkup`, `EP_Reg`, `EP_Crypt`, `EP_ProtectedString`, `EP_Misc`, and `EP_Enigma` under ASCII, UTF-16LE, and GBK encoding. All counts were zero. These selected markers are ASCII text, so their ASCII and GBK byte forms coincide; they are not independent negative tests.
2. An independent GNU strings extraction across the entire file, once for ASCII and once for UTF-16LE, found zero matches for the same marker set. Together these methods corroborate only the bounded statement that these literal markers were not observed.
3. All six section raw sizes equal their declared virtual sizes. No section is both writable and executable. Only `.text` is executable (`0x60000020`); `.data` and `.idata` are writable but not executable (`0xc0000040`). Section names are `.text`, `.rdata`, `.data`, `.rdata2`, `.rsrc`, `.idata`.
4. Section entropy ranges from 0.23639 to 6.44968 bits/byte. No section reaches the project's 7.9-bit packing indicator. The `.text` entropy is 6.44968. This does not prove the absence of every encoded subregion.
5. The entry point at VA `0x007aa757` (RVA `0x003aa757`, file offset `0x003a9b57`) lies within the shared, byte-identical `.text`. Its first instructions are `call 0x007ab028` and `jmp 0x007aa497`. This bounded disassembly observes ordinary x86 instructions, not the complete startup path or a protector classification.
6. The preceding PE comparison established readable import names, no declared TLS directory, and no bytes beyond the final raw section. These are supporting layout observations, not evidence about all runtime code paths.

| Section | Entropy (bits/byte) | Writable | Executable |
| :--- | ---: | :--- | :--- |
| `.text` | 6.44968 | No | Yes |
| `.rdata` | 4.67199 | No | No |
| `.data` | 0.23639 | Yes | No |
| `.rdata2` | 5.96694 | No | No |
| `.rsrc` | 5.13938 | No | No |
| `.idata` | 5.04748 | Yes | No |

### Interpretation and limits

**Observed:** No selected VMProtect/Enigma literal marker or the listed conspicuous PE packing indicators was found in this image.

**Inferred:** The layout is consistent with an unpacked/reconstructed native executable rather than an obvious remaining outer packing layer. It is useful for ordinary static client analysis.

**Unresolved:** `U-COMP-2` remains open. This assessment does not certify complete removal of Enigma or VMProtect, establish whether VMProtect was used on the original input, or establish that every function is free of virtualization/obfuscation. Signature absence and a normal-looking entry point cannot answer those questions. No whole-program semantic classification, runtime execution, protection modification, or removal procedure was performed.

### Reproduction

- [Read-only marker scanner](file:///C:/Users/Thanh/.gemini/antigravity/brain/ea12f042-0c06-4773-a135-38a35b89397a/scratch/scan-protection-markers.ps1) and [byte-scan results](file:///C:/Users/Thanh/.gemini/antigravity/brain/ea12f042-0c06-4773-a135-38a35b89397a/scratch/protection-markers.json).
- [Independent GNU strings results](file:///C:/Users/Thanh/.gemini/antigravity/brain/ea12f042-0c06-4773-a135-38a35b89397a/scratch/protection-strings.json), using `strings.exe -a -t x -n 4 <path>` and `strings.exe -a -t x -n 4 -e l <path>`, filtered case-insensitively for the selected markers.
- [Entry-point disassembly](file:///C:/Users/Thanh/.gemini/antigravity/brain/ea12f042-0c06-4773-a135-38a35b89397a/scratch/entry-point-disassembly.txt), using `objdump.exe -d -M intel --start-address=0x007aa757 --stop-address=0x007aa7d7 <path>`. The final truncated instruction reflects the requested display boundary.

No dedicated Detect It Easy executable was found on PATH or at the three explicitly checked conventional locations. No detector was installed; this result is based on the documented byte, strings, PE and disassembly checks above.
