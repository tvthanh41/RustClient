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

## Addendum (2026-11-30) — Priority screen coverage

The executable and base archive matched the pinned SHA-256 values in B1 and [A1](kui-layout-archive-inventory.md). REA objdump evidence: ev_ca83732577de2fbb32d96004257aff27a3515d7b313e23254b28b33261f28752. The addresses below are preferred-image VAs in the canonical repack. The cited range has file offset VA minus 0x00400000. Instructions, byte identities and index membership are observed. Linking those observations to screen lifecycle is derived. Every route below is static. No legacy screen activation was observed in a running process.

### Theme and archive lookup

**C1.** The file loader at 0x0062b135 reads \Ui\Setting.ini (0x6fcaa162). Its base archive entry has [Theme] 0_Path set to 第三版 (GBK b5 da c8 fd b0 e6). The subsequent scheme getter at 0x0062b050 copies the stored directory, and callers such as 0x0063c633–0x0063c63d pass it to a layout loader. The table abbreviates the matching GBK prefix \ui\第三版\ as &lt;theme&gt;. All listed layout hashes are indexed in base ui.pak unless explicitly marked as a probe. A + after a hash indicates another indexed copy in update_c.pak. Base and update.pak both index Setting.ini. The priority comparison used the index of ui.pak, update.pak and update_c.pak. Archive membership does not identify which copy a running client returned.

**C2.** Base and update_c both index \Ui\autoexec.lua (0x8fbb77de). Both decoded copies bind F3, F4, F5, F11, Esc, P and Tab to status, items, skills, tasknote, system, team and map respectively. Both bind G to WorldMap. The Open lookup at 0x00641140 reads the name table at 0x008fbba0. The dispatch at 0x0064b2e3 reads the jump table at 0x0064bff4. Indices 0, 1, 2, 3, 4, 5, 8, 12, 18, 27 and 28 target 0x0064b2ea, 0x0064b79b, 0x0064b311, 0x0064b347, 0x0064b373, 0x0064b399, 0x0064b487, 0x0064b501, 0x0064b58f, 0x0064b74f and 0x0064b788 respectively.

### Screen ledger

| Group | Verified RTTI name VA and constructor or activation xrefs | Layout disposition and load reference | Static route and legacy live probe |
| --- | --- | --- | --- |
| SCR-01 Login and realm select | KUiLogin 0x008fca84, vtable write 0x006619da, startup call 0x00658a47 → 0x00662840 → constructor call at 0x00662889. KUiLoginBackGround 0x008fc850, write 0x0065943d, caller 0x00622ff4 → 0x006598f0, constructor call at 0x00659939. | &lt;theme&gt;登陆.ini 0x7676fac8+ (0x00661ed2). &lt;theme&gt;登陆过程背景窗口.ini 0x46ef3b3b+ (literal copy at 0x006595df, file open at 0x0065961d). | Startup and login-background paths traced. Observe both constructor calls at the title screen and switch realm before submitting credentials. |
| SCR-02 Role select and create | KUiSelPlayer 0x008fca04, write 0x0065d9ce, branch at 0x00659a2b → 0x0065fd70, constructor call at 0x0065fdef. KUiNewPlayer 0x008fc8e4, write 0x0065bffe, role transition at 0x0065d591 → 0x0065d030, constructor call at 0x0065d079. | &lt;theme&gt;选游戏存档人物.ini 0xfb1b47c4+ (0x0065e919). &lt;theme&gt;新建角色.ini 0xa88348cf+ (0x0065c7e1). Both read the shared \ui\common\role_resource.ini 0x9080eb56 (0x0065e5cd and 0x0065c2e1). | Role selection and creation entrances traced. Observe selection, enter creation and go back on an offline test role list. Model and appearance bindings remain U-2. |
| SCR-03 Attributes and equipment | KUiEquipPad 0x008fef8c, write 0x0073702b, constructor call at 0x007372e7. KUiPlayerInfoFrame 0x008fe494, write 0x00706f40, F3 activation call 0x0064b335 → 0x00707180, constructor call at 0x007071d5. | &lt;theme&gt;主界面-玩家信息分页-属性装备.ini 0x3c652479+ (0x00736854). Composed with &lt;theme&gt;主界面-玩家信息分页-公用底图.ini 0x7a35dec6+ (0x007067f4). | F3 targets the frame. Observe frame and equipment pad construction and switch to the equipment page. KUiPlayerInfoPad 0x008fcbfc remains U-3. |
| SCR-04 Inventory | KUiItem 0x008fd9c0, write 0x006c2ef8, F4 call 0x0064b364 → 0x006c2f10, constructor call at 0x006c2f72. | &lt;theme&gt;主界面-物品栏.ini 0x4b7593bb+ (0x006c2065) and &lt;theme&gt;主界面-物品栏-扩展.ini 0x0fd2045a+ (0x006c2126). | F4 and paired openings are traced. Observe F4 and switch the bag page. |
| SCR-05 Skills | KUiSkillTreePad 0x008fdcb8, write 0x006d482c. F5 is dispatched via 0x0064b373 and open call 0x0064b6c2 → 0x00705b20. This calls the parent constructor at 0x00705b69, which constructs the pad inline at 0x00704a86. KUiSkillTree 0x008fe37c is a separate tree with write 0x007038c3 and construction call at 0x007045f9. | Parent &lt;theme&gt;主界面-技能分页-公用底图.ini 0xc6f24499+ (0x00704c30); pad examples &lt;theme&gt;技能树_无路线.ini 0xdb793830 (0x006d50cd) and &lt;theme&gt;技能树_轻功.ini 0xedd10ced (0x006d4eb8); tree &lt;theme&gt;技能选择树.ini 0x49ed0636 (0x00704361). | F5 and the static parent/child chain are established. Observe the load with two offline skill profiles. Branch-specific layout selection remains U-4. |
| SCR-06 Minimap | KUiMiniMap 0x008fd038, write 0x0068196a, world assembly call 0x00623338 → 0x00682080, constructor call at 0x006820ca. | &lt;theme&gt;小地图_小窗口.ini 0xa1b1d57c and &lt;theme&gt;小地图_大窗口.ini 0x7d4f1e51 (0x00680dd8–0x00680e6c). The class also opens the non-layout \settings\map_traffic.ini at 0x00681dd9. | World initialization path traced. Observe compact minimap on entry with no map key pressed. |
| SCR-07 Regional map | Tab → map index 1 → 0x0064b79b → 0x00682a00 → mode setter 0x00682170 in the KUiMiniMap family (0x008fd038). The minimap window procedure also dispatches mode changes at 0x00682660 and 0x00682679. | Composed with the same small and large minimap layouts as SCR-06. G → WorldMap index 27 → 0x0064b779 → 0x00711680 constructs the separate KUiWorldmap (0x008fe678) at 0x007116c9, with &lt;theme&gt;小地图_世界地图.ini 0xbeade0c7 (0x0070f31f). | Tab and G reach distinct paths. Observe the mode and layout calls on Tab and compare a separate G press. |
| SCR-08 Quest log | KUiTaskNote 0x008fe240, write 0x006f76cb, F11 open call 0x0064b4a4 → 0x006f79f0, constructor call at 0x006f7a39. KUiTaskNotePageBase 0x008fe21c is constructed in the parent lifecycle at 0x006f70ac and 0x006f76f1. | &lt;theme&gt;任务记事.ini 0x30cd8627 (0x006f77cd). The page helper loads the separate &lt;theme&gt;任务记事-系统任务分页.ini 0x617a4d01 (0x006f7344) and consumes the common task data referenced by the [quest contract](quest-log-screen-contract.md). | F11 and embedded page lifecycle traced. Observe a normal open and the hidden system-task page gate. |
| SCR-09 Multichannel chat | KUiMsgCentrePad 0x008fcb84, write 0x00667d5c, world assembly call 0x0062335b → 0x00669d80, constructor call at 0x00669dc9. KUiChatCentre 0x008fd074, write 0x0068793e, secondary opener 0x00688900 from 0x00677ee3 and 0x0064b41f, constructor call at 0x00688949. | HUD uses &lt;theme&gt;消息集合面板_左.ini 0x181bce67+ (0x006678c8). Right-hand variant is U-5. KUiChatCentre is separately composed. Its own layout source is U-6. | World startup admits the message pad and other callers admit ChatCentre. Observe startup, focus entry and invoke the secondary chat control separately. |
| SCR-10 System menu and options | KUiESCDlg 0x008fbb10 via vtable 0x0088ac1c, write 0x0063c51b. Esc system index 5 calls 0x0063c6a0 at 0x0064b3f1 and constructor 0x0063c4e0 at 0x0063c6e9. KUiOptions 0x008fe348, write 0x0070060a. Dialog call 0x0063bf5e and options dispatch call 0x0064b525 target 0x00701540, which calls the constructor at 0x007015c4. | &lt;theme&gt;ESC打开的界面.ini 0xb2b0d28a+ (0x0063c244); &lt;theme&gt;系统菜单.ini 0xa6e77a63+ (0x007010f1). | Menu and options are separate legacy windows. Observe Esc from an empty stack, then choose options in the dialog. |
| SCR-11 Trade and stall | KUiTrade 0x008fe364, write 0x00702d5b, activation 0x0063321f → 0x00703680. KUiStallManage 0x008fdeb0, write 0x006e22ca, bag calls 0x006c302c / 0x006c3535 → 0x006e2c20. KUiStall 0x008fded0, write 0x006e309a, activation 0x00633ef4 → 0x006e3610. | &lt;theme&gt;玩家间交易.ini 0x69104ac6+ (0x00702bdd); &lt;theme&gt;摆摊管理界面.ini 0x6b461df4 (0x006e28fc); &lt;theme&gt;摆摊界面.ini 0x7bc72b99 (0x006e330c). | Bag and two event-driven openers traced. Observe seller, buyer and trade routes in a controlled session with two roles. |
| SCR-12 Party and guild | KUiTeamManage 0x008fe2b8, write 0x006fc67a, P entry 0x0064b302 → 0x006fd740. KUiTeamOverview 0x008fcf20, write 0x0067d8dd, world assembly call 0x00623347 → 0x0067d980, constructor call at 0x0067d9ca. KUiTongManager 0x008fe020, write 0x006eeada, named dispatch call 0x0064b5ac. KUiTongManageMain 0x008fdbc4, write 0x006d301e, player bar branch 0x006784fa → 0x006d33f0 → constructor call 0x006d3439. | &lt;theme&gt;队伍管理.ini 0xff78f807 (0x006fd08c); &lt;theme&gt;队伍一览信息.ini 0x0fd376e4 (0x0067d74c); &lt;theme&gt;帮会主界面.ini 0xf428b83a (0x006d287e). Older manager layout is U-7. | Party management and the world HUD have different callers. Guild toolbar and named manager use different classes. Observe world entry with a party, P, then the guild toolbar with a guild member. |
| SCR-13 Storage and merchant | KUiStoreBox 0x008fe2d4, write 0x006fde1a, activation 0x00633793 → 0x006ff350 and constructor call at 0x006ff399. KUiShop 0x008fe2a0, write 0x006fb1fe, activation 0x006332ca → 0x006fb980 and constructor call at 0x006fb9c9. Both open KUiItem. | &lt;theme&gt;储物箱.ini 0xd869935d (0x006fe54c); &lt;theme&gt;npc买卖界面.ini 0x8bffef9a (0x006fb3f1). | Separate event-driven windows paired with inventory. Observe an authorized storage request and merchant interaction in the offline profile. |

### Open probes

U-1 still owns live validation and the unmapped remainder of the 249 RTTI names. Embedded, shared, alternate and independently activated classes are all represented in that census. The rows above track the 13 priority groups without treating the RTTI, layout and visible-screen counts as interchangeable. Using a locally controlled legacy session, rebase the row's entry addresses to the loaded image, break on the entry and loader, and record the resolved path, selected archive, and visible window. Host-side layout, keyboard and network replay tests exercise Rust assembly only.

| ID | Gap and next probe |
| --- | --- |
| U-2 | Character preview selection and transform. Trace the decoded role-resource keys at 0x0065c2e1 and 0x0065e5cd through the preview renderer, observing selection and creation separately. Hold non-default create parameters and deletion behind their [Bishop gates](bishop-screen-session-seam.md). |
| U-3 | KUiPlayerInfoPad 0x008fcbfc. Trace references to its type descriptor at 0x008fcbf4 through base-class descriptors and compare the constructor calls under 0x00706f00 before assigning a screen or an independent layout. |
| U-4 | Skill variants. Trace the branch and indirect pointer selections surrounding 0x006d4eb8–0x006d50cd, then probe the constructed GBK path for two offline routes. Do not infer spending behavior from layouts. |
| U-5 | The right-hand chat literal at 0x0088da98 produces 0xd0d93fcd under the measured theme, which misses the three compared indexes. Take both branches at 0x006678c1–0x006678ef and capture the loader path, source type, and fallback outcome. |
| U-6 | The secondary KUiChatCentre's layout source. Follow initialization call 0x00688969 → 0x006844e0 and trace dynamic or indirect resource calls as well as any parent controls it receives. |
| U-7 | The older guild manager literal at 0x00894eb0 produces 0xa77e2617 under the measured theme, which misses the three compared indexes. Invoke the named route beginning at 0x0064b58f and capture the path at the load site following 0x006ed7ac. |
| U-8 | Effective live archive precedence. The local package.ini lists update_c.pak at slot 2 and Ui.pak at slot 6, and does not list update.pak. Compare selected file handles at 0x0085f198 for an override, a base-only hash, and the right-chat miss, checking UserData and any extra mounts for the active profile. |

### Reproduction

1. Run Get-FileHash on the canonical executable and each archive. SHA-256 for update_c.pak is 436da66229483b34ef0f70e0499a3bcc37e993883de42b56446e71f3206e25f9. For update.pak it is 3c8cc35ca4763cd38df4febba27b66019983c1ab2f795f357a0ef13ae08dbddd. For package.ini it is 98f4fe4aa56e55a601529c5ded3d18b6259567150192d3d4a0dca5f5e780ad04.
2. From each name VA subtract eight to get the type descriptor. Search its little-endian address in 0x0085f000–0x008f7000. Subtract 12 from each candidate type-pointer slot to find its complete object locator. Confirm the locator signature and class-descriptor pointer, then find the locator pointer stored immediately before the vtable. Run objdump -d -M intel on the constructor, call site and layout reference for each row. Direct xrefs can be found by computing instruction VA plus instruction size plus signed rel32 from call/jump bytes, and checked against i386 disassembly. Read the exact loader literal with objdump -s, stopping at its NUL.
3. Use PakArchive::read_file_by_hash with 0x6fcaa162 for the base settings member and 0x8fbb77de for autoexec in base and update_c. Read the raw theme bytes from the 0_Path key and concatenate them with the raw basename and separators. Use jx2_vfs::hash_bytes on the GBK path bytes and PakArchive::find_entry on each of the three archives. An independent index probe reads the entry count at byte 4 and index offset at byte 8, and compares each 16-byte record's first little-endian DWORD to the computed hash. The test suite can be replayed with cargo test -p jx2-ui --test real_ui_pak_tests -- --nocapture.

### Rust implementation seams

- **C3. Archive diagnostics.** The real-archive tests enumerate base layout counts. The index probe against every installed PAK listed in package.ini finds 0x7676fac8 in slots 2 and 6, 0xff78f807 only in slot 6, and 0xd0d93fcd in none. PakArchive::find_entry and Vfs::packages can drive a read-only diagnostic for those cases. Vfs::read_file_by_hash reads the first indexed match. U-8 covers legacy runtime resolution.
- **C4. Map HUD entry.** ScreenHost::handle_input_with_equip_requirements opens WorldMapOverlay via Tab. The compact minimap in crates/jx2-screens/src/minimap.rs contains no pointer control. The optional original HUD button can drive the existing regional overlay through the same production input path and leave same-map projection and movement in the current owner.
- **C5. Party HUD.** ScreenHost::draw_list presents party state only while PARTY_PANEL_HASH is open. The authoritative roster is already projected by GameSession::party_view from WorldState::local_team_state. Read-only HUD rows can use that roster for member names, online flags and leader status. No health value is available in PartyMemberView.

## Addendum (2026-12-01) — SCR-08 `KUiTaskNotePageBase` destructor correction

In the 2026-11-30 `SCR-08` row, `0x006f70ac` and `0x006f76f1` were both listed as constructing `KUiTaskNotePageBase` (`0x008fe21c`). Disassembly of `z_unpacked.exe` (`objdump -d -M intel` at `0x006f70a1..0x006f70b1`, `0x006f6db0..0x006f6e08`, and `0x006f76e6..0x006f76f6`) confirms:

- `0x006f76f1` (`call 0x006f7130` inside `KUiTaskNote::KUiTaskNote`, ascending EH states) is the `KUiTaskNotePageBase` constructor call (`0x006f7130` writes vtable `0x008954f4` at `0x006f716c`).
- `0x006f70ac` (`call 0x006f6db0` inside `~KUiTaskNote`, descending EH states) is the `~KUiTaskNotePageBase` destructor call (`0x006f6db0` writes vtable `0x008954f4` at `0x006f6dd9`, sets EH state `0x12`, and frees `[esi+0x2984]` via `0x007aa762`).
