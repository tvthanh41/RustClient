# Evidence: KUi RTTI and configuration references

- **Binary:** %TEMP%\z_unpacked.exe — 19,681,280 bytes — SHA-256 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e
- **Date:** 2026-11-28
- **Confidence:** observed for byte ranges and instructions. Derived for the type census. Runtime screen reachability is unobserved.
- **Reproduce:** Use the Node.js census and objdump commands below.
- **Used by:** [TASK-15-01](../tasks/FEAT-15/Task-15-01.md), [TASK-15-07](../tasks/FEAT-15/Task-15-07.md), [TASK-15-13](../tasks/FEAT-15/Task-15-13.md), [TASK-15-15](../tasks/FEAT-15/Task-15-15.md), [TASK-15-16](../tasks/FEAT-15/Task-15-16.md), [TASK-15-17](../tasks/FEAT-15/Task-15-17.md), [TASK-15-18](../tasks/FEAT-15/Task-15-18.md), [TASK-15-19](../tasks/FEAT-15/Task-15-19.md), [TASK-15-20](../tasks/FEAT-15/Task-15-20.md)

The canonical executable is from the JX2-VIP-2022 repack documented in the [reverse-engineering workflow](../REVERSE_ENGINEERING_WORKFLOW.md#12-canonical-location-of-unpacked-binary-z_unpackedexe-mandatory). REA identified it as an x86 PE and independently returned the expected hash. This analysis is build-specific.

| ID | Location | Observation |
| --- | --- | --- |
| B1 | File offsets 0x4fb9d0–0x501224 inclusive for the first and last names. VAs 0x008fb9d0–0x00901224 from the section mapping. | The ASCII pattern for MSVC class/struct RTTI names yields 249 matches and 249 distinct KUi names. The count covers type names, including 0x008fe21c (KUiTaskNotePageBase) as well as 0x008fe240 (KUiTaskNote). It provides no one-to-one mapping to archive entries or reachable windows. |
| B2 | 0x008fc850, 0x008fc8e4, 0x008fca04, 0x008fca84, 0x008fef8c, 0x008fd9c0, 0x008fdcb8 | Sample names in order are KUiLoginBackGround, KUiNewPlayer, KUiSelPlayer, KUiLogin, KUiEquipPad, KUiItem, and KUiSkillTreePad. REA read 32 bytes at 0x008fc850 and confirmed the first RTTI name. |
| B3 | 0x008fd038, 0x008fd074, 0x008fe348, 0x008fded0, 0x008fe2b8, 0x008fe2d4, 0x008fe2a0 | Sample names in order are KUiMiniMap, KUiChatCentre, KUiOptions, KUiStall, KUiTeamManage, KUiStoreBox, and KUiShop. |
| B4 | String at 0x00887eb0, reference at 0x005dba88–0x005dba9f | The code pushes the path \Ui\Setting.ini, calls through 0x0085f198, then passes the return value to 0x00403410 and tests its result. The exact contents and precedence of the configuration sources are outside this trace. |

The raw string scan started with Shiina.dll, represent3.dll and Engine.dll, then covered the canonical executable and all 28 executable or DLL files in the referenced client directory. The nine draft Ui\ui32\ paths for base, F3, F4, F5, login, role selection, minimap, trade, and stall were not observed as complete embedded paths in the tested encodings. A split, computed, or archive-only path remains possible. The path spellings therefore cannot serve as loader specifications. Confirm a path through a loader call and the selected archive resolver before adopting it.

## Reproduction

Run from the workspace root in PowerShell. The byte scan covers all sections and overlays. The draft path probes are ASCII-only, so ASCII and GBK encode those complete needles identically. UTF-16LE is a separate byte scan.

~~~powershell
@'
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve('../Client-2021-Offline-Original');
const engine = ['Shiina.dll', 'represent3.dll', 'Engine.dll'];
const names = fs.readdirSync(root, { recursive: true })
  .filter(x => /\.(dll|exe)$/i.test(x) && !engine.includes(x));
const files = [...engine.map(x => path.join(root, x)),
  path.join(process.env.TEMP, 'z_unpacked.exe'),
  ...names.map(x => path.join(root, x))];
const probes = ['base','f3_attrib','f4_bag','f5_skill','login',
  'selplayer','minimap','trade','stall'].map(x => 'ui\\ui32\\' + x + '.ini');
for (const file of files) {
  const buffer = fs.readFileSync(file);
  const bytes = buffer.toString('latin1');
  const rtti = [...bytes.matchAll(/\.\?A[UV](KUi[A-Za-z0-9_]+)@@/g)];
  const lower = bytes.toLowerCase();
  const hits = probes.filter(p => lower.includes(p) ||
    lower.includes(Buffer.from(p, 'utf16le').toString('latin1')));
  console.log(path.basename(file), rtti.length,
    new Set(rtti.map(m => m[1])).size, rtti.at(0)?.index, rtti.at(-1)?.index, hits);
}
'@ | node
objdump -h "$env:TEMP/z_unpacked.exe"
objdump -s --start-address=0x008fc8d8 --stop-address=0x008fc8ff "$env:TEMP/z_unpacked.exe"
objdump -s --start-address=0x008fd030 --stop-address=0x008fd092 "$env:TEMP/z_unpacked.exe"
objdump -s --start-address=0x00887eb0 --stop-address=0x00887ec0 "$env:TEMP/z_unpacked.exe"
objdump -d -M intel --start-address=0x005dba84 --stop-address=0x005dbaa7 "$env:TEMP/z_unpacked.exe"
~~~

**U-1** — Live reachability and layout-source mapping for the remaining types are open. [TASK-15-20](../tasks/FEAT-15/Task-15-20.md) owns the coverage ledger and verification plan. The screen host can proceed after approval using original layouts and independently specified behavior.
