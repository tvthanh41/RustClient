# Evidence: `KShortcutKeyCentre` Command Registry, `UiConfig.ini` `[ScriptAuto]`, and `Esc` Gap Analysis

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `D:\Games\Volam\Client-2021-Offline-Original\data\update_c.pak` `\Ui\autoexec.lua` (`0x8fbb77de`, 19,483 B, SHA-256 `187cffa4e698ba1a7d44f7faddf10d97218d53eb5eb552c516db78751bfa2a57`); `D:\Games\Volam\Client-2021-Offline-Original\UserData\<role_dir>\UiConfig.ini` (47,188 B, SHA-256 `d34f9ce6e0edc2132f173cc5457a405feb9222cb03a7627703df7b469fe22b20`)
- **Date:** 2026-12-05
- **Confidence:** observed across binary disassembly, `.rdata`/`.data` lookup tables, extracted `\Ui\autoexec.lua`, `UiConfig.ini`, and Rust `DawnUiShell`/`ScreenHost` source inspection.
- **Reproduce:** `C:\msys64\ucrt64\bin\objdump.EXE -d -M intel --start-address=0x00644520 --stop-address=0x0064cfa0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` and `--start-address=0x00639180 --stop-address=0x0063c800`.
- **Used by:** [TASK-18-03](../tasks/FEAT-18/Task-18-03.md), [TASK-18-04](../tasks/FEAT-18/Task-18-04.md), [TASK-18-06](../tasks/FEAT-18/Task-18-06.md), [TASK-18-07](../tasks/FEAT-18/Task-18-07.md), [TASK-18-08](../tasks/FEAT-18/Task-18-08.md)

## 1. `AddCommand`, `RemoveCommand`, `RegisterFunctionAlias`, and Key Encoding (Q2, Q3)

1. **`COMMAND_SETTING` layout & `AddCommand` (`0x0064c560..0x0064c66c`):**
   - `AddCommand(key, name, script)` checks `lua_gettop(L) == 3` (`0x0064c5aa`). Calls with `!= 3` arguments are ignored (`jne 0x0064c644`).
   - Entries live in heap array `ds:0x00ba13b0` (count `ds:0x00ba13b4`), stride **`0xa4` (`164` bytes)** (`imul edi, edi, 0xa4` at `0x00644dd8`):
     - `+0x00`: `u32 uKey` (`0` for console-only commands where `key == ""`).
     - `+0x04`: `char szCommand[32]` (`strncpy` max `0x1f = 31` bytes at `0x0064c616`, NUL-terminated).
     - `+0x24`: `char szDo[128]` (`strncpy` max `0x7f = 127` bytes at `0x0064c620`, NUL-terminated).
   - Upsert rule (`0x00644da0..0x00644e65`): if `uKey != 0`, searches existing entries by `uKey` (`0x006449a0`) and overwrites in place; if `uKey == 0` and `szCommand` is non-empty, searches case-insensitively by `szCommand` (`0x006449e0`, `_stricmp` via `ds:0x0085f758`); otherwise appends.
   - `RemoveCommand(key, name)` (`0x0064c670..0x0064c78b`): checks `lua_gettop(L) == 2`; removes by `uKey` or `szCommand`, or clears all (`0x00644990`) when both are empty.
2. **Packed `uKey` encoding (`0x0064c370..0x0064c54e` & `0x00644bf0..0x00644c2a`):**
   - `uKey = ((mods as u32) << 16) | (vk as u32)` (`shl eax, 0x10; or eax, ecx` at `0x00644c25`).
   - Modifier bitmask (`0x00639213..0x00639249`, modifier names at `0x008fc060..0x008fc06c`): `Shift = 0x01` (`VK_SHIFT 0x10`), `Ctrl = 0x02` (`VK_CONTROL 0x11`), `Alt = 0x04` (`VK_MENU 0x12`), `Ext = 0x08`.
   - Primary key names (`256` entries at `0x008fc080 + vk * 4`): `0x01="LButton"`, `0x02="RButton"`, `0x04="MButton"`, `0x08="BackSpace"`, `0x09="Tab"`, `0x0d="Enter"`, `0x1b="ESC"`, `0x20="Space"`, `0x21="PageUp"`, `0x22="PageDown"`, `0x23="End"`, `0x24="Home"`, `0x25="Left"`, `0x26="Up"`, `0x27="Right"`, `0x28="Down"`, `0x2c="PrintScreen"`, `0x2d="Insert"`, `0x2e="Delete"`, `0x30..0x39="0".."9"`, `0x41..0x5a="A".."Z"`, `0x60..0x69="Num0".."Num9"`, `0x6a="Num*"`, `0x6b="Num+"`, `0x6d="Num-"`, `0x6e="Num."`, `0x6f="Num/"`, `0x70..0x87="F1".."F24"`, `0xba=";"`, `0xbb="="`, `0xbc=","`, `0xbd="-"`, `0xbe="."`, `0xbf="/"`, plus shifted/alias tokens (`"+"`, `"_"`, `"Del"`, `` "`" ``) registered in the parser map `0x00ba304c` (`0x00649c90`). If low 16 bits are `0`, `0x0064c532` returns `0`.
3. **Typed console / slash-command dispatch (`0x0075af90..0x0075afe0` & `TranslateEx` `0x00647020..0x00647187`):**
   - Prefix `?` (`0x3f`, `0x0075af99`): checks GM/shortcut guard `0x0075af20` (which scans `0x008fbce8` via `strstr` at `0x0075af40`); if permitted locally, executes `input[1..]` directly via `ExecuteScriptBuf` (`0x00644770` at `0x0075afad`). Server `?gm`/`?gs` forwarding is already covered in [chat-commands-itemlinks-and-news.md](chat-commands-itemlinks-and-news.md).
   - Prefix `/` (`0x2f`, `0x0075afc0`): calls `TranslateEx` (`0x00647020`), normalizing full-width `'　'` (`0x008956f8`) to `' '`, then:
     1. Looks up `input[1..]` via `FindCommandByName` (`0x006449e0` at `0x006470d3`) and runs `szDo` via `0x00644770` (e.g., `/help`, `/bz`, `/team`, `/dw`, `/exit`, `/quit`, `/3d`, `/2d`, `/fullwindow`, `/window`).
     2. Otherwise expands `RegisterFunctionAlias` (`0x0064ce50`, tree `0x00ba2fc8`, formatter `0x00646b60` -> `0x0064717f`; 107 aliases in `\Ui\autoexec.lua`: 13 social/trade/team aliases + 94 `SayEmote` aliases).
     3. If neither matches, chat input falls through to `/Target message` whisper parsing (`0x00675984..0x006759f4`).

## 2. Default `\Ui\autoexec.lua` Bindings and `Open` / `Switch` Target Tables (Q2, Q3)

Defaults live **entirely in `\Ui\autoexec.lua`** (97 `AddCommand` calls in `update_c.pak`; 96 in `ui.pak`), **not** hardcoded in C++ (disproving `FEAT-18-LUA-AND-AUTOMATION.md`'s guessed `C`/`B`/`V`/`M`/`Space`/`F1..F10` bindings):

| Category | Key(s) in `\Ui\autoexec.lua` | Command `name` | Lua `script` (`szDo`) | Native C handler / target |
| :--- | :--- | :--- | :--- | :--- |
| Mouse | `LButton`, `RButton`, `Shift+LButton`, `Shift+RButton`, `Ctrl+LButton`, `Ctrl+RButton`, `Alt+RButton` | `""` | `Mouse_Action()`, `Mouse_Force1()`, `Mouse_Force0()`, `Mouse_Force1()`, `Mouse_Say()`, `Mouse_Menu()`, `Mouse_Emote_Menu()` | `0x00642c40..0x00643240`, `0x0066c470` |
| System / UI | `Esc`, `Tab`, `Enter`, `Del`, `PrintScreen`, `Insert`, `Alt+Enter`, `L` | `""` | `Open([[system]])`, `Open([[map]])`, `Focus([[commandline]])`, `ClearMessage()`, `PrintScreen()`, `SwitchPrivateMsgMode()`, `SwitchScreen()`, `HoldCursor()` | `Open` (`0x0064b250`), `Focus` (`0x00641440`) |
| Function keys | `F1` (`"Help"`, plus `""` aliases `"Gióp ®ì"`, `"bz"`), `F2`, `F3`, `F4`, `F5`, `F6`, `F11` (`F10`, `F12` **unbound**) | `"Help"` / `""` | `Open([[help]])`, `Open([[options]])`, `Open([[status]])`, `Open([[items]])`, `Open([[skills]])`, `Open([[friend]])`, `Open([[tasknote]])` | `0x008fbba0` indices `7, 12, 2, 3, 4, 6, 8` |
| HUD / PK toggles | `F7`, `F8`, `F9` & `Ctrl+H` | `""` | `Switch([[showplayername]])`, `Switch([[showplayerlife]])`, `Switch([[pk]])` | `Switch` (`0x00641630`), `0x008fbcb8` indices `5, 6, 3` |
| Skill hotkeys | `Q, W, E, A, S, D, Z, X, C` | `""` | `ShortcutSkill(0)` .. `ShortcutSkill(8)` (`C` is skill slot `8`, **not** Character) | `0x00641490` (see [combat-quickbar-and-shortcuts.md](combat-quickbar-and-shortcuts.md)) |
| QuickBar items | `1..8`, `shift+1..8`, `ctrl+1..8` | `""` | `ShortcutUseItem(0..7)`, `ShortcutUseItemByPage(0..7,2)`, `ShortcutUseItemByPage(0..7,3)` | `0x00641540`, `0x006415b0` |
| World / Panels | `Space`, `P` (`"team"`, `"Tæ"`, `"dw"`), `R`, `M`, `V`, `T` & `O`, `F`, `G`, `H`, `B`, ``Shift+` ``, `J`, `K`, `Ctrl+K` | `"team"` / `""` | `PickNearest()`, `Open([[team]])`, `Switch([[run]])`, `Switch([[horse]])`, `Switch([[sit]])`, `Switch([[trade]])`, `WeaponEffectActive()`, `Open([[WorldMap]])`, `Open([[SceneMap]])`, `Open('topscore')`, `ShowTopScore()`, `Open('meridian')`, `Open('3v3')`, `Open('XvxRank')` | `PickNearest` (`0x00641170`), `Open` (`0x0064b250`), `Switch` (`0x00641630`) |
| Camera / Numpad / Chat | `NUM2/1/4/7/8/9/6/3`, `Left`/`Right`, `+`/`=` & `-`/`_`, `Ctrl+.`/`Ctrl+,`, `Alt+.`/`Alt+,`, `Alt+0..9`, `Alt+X`, `Alt+Q` | `"exit"`, `"quit"` | `MoveTo(0..56, 0)`, `TurnTo(0/1)`, `Zoom([[in]]/[[out]])`, `TravelChatTab(0/1)`, `TravelChannel(0/1)`, `SayPhrase(9, 0..8)`, `ExitGame()`, `Exit()` | `0x00642a80..0x00642b70`, `0x006414c0`, `0x006429f0`, `0x006424b0`, `0x00642a20` |
| Console-only | `""` | `"3d"`, `"2d"`, `"fullwindow"`, `"window"` | `Set3D(1)`, `Set3D(0)`, `SetFullWindow(1)`, `SetFullWindow(0)` | `0x00645260` |

- **`Open()` 70-entry window table (`0x008fbba0`, lookup `0x00641130`, jump table `0x0064bff4`):** `0:team`, `1:map`, `2:status`, `3:Items`, `4:skills`, `5:system`, `6:friend`, `7:help`, `8:tasknote`, `9:leftskill`, `10:rightskill`, `11:commandline`, `12:options`, `15:chatroom`, `16:newsmessage`, `17:tongcreate`, `18:tongmanager`, `27:WorldMap`, `28:SceneMap`, `29:Fairy` (no-op `0x0064bfe7`), `30:neigua` (no-op `0x0064bfe7`), `31:topscore`, `46:EquipShop`, `47:meridian`, `49:TaskCancel`, `54:3v3`, `55:XvxRank`, .. `69:MonthlyGoals`.
- **`Switch()` 11-entry toggle table (`0x008fbcb8`, lookup `0x006415f0`, jump table `0x006417fc`):** `0:run`, `1:sit`, `2:trade`, `3:pk`, `4:horse`, `5:showplayername`, `6:showplayerlife`, `7:showplayermana`, `8:showplayernumber`, `9:switch`, `10:combat`.

## 3. Custom Binding Persistence in `UserData\<role_dir>\UiConfig.ini` (Q3)

1. **Root `config.ini` (`609` B, SHA-256 `8be4db426114b7de67bc134be8baa1d388002a0e7edb5672044ecdd49113e577`):** Contains only `[Server]`, `[Client]`, and `[Represent]` — **zero hotkey sections**.
2. **Per-role `UserData\<role_dir>\UiConfig.ini` (`[ScriptAuto]`):**
   - Contains 4 sections: `[Main]`, `[Player]`, `[QuickBar]`, and **`[ScriptAuto]`** (`0x0088bc8c`).
   - Loader (`0x006445b0..0x00644768`): reads `[ScriptAuto]` `Version` (`0x0088a0a0`, observed `Version=5` in `UiConfig.ini`) and compares against `[ShortcutSet]` `Version` (default `1`). When `[ScriptAuto].Version >= [ShortcutSet].Version`, clears commands and loops integer keys `0`, `1`, `2`, ... (`"%d"`, `0x800`-byte line buffer), executing each stored Lua call (`0=AddCommand("LButton", "", "Mouse_Action()")`, ..., `7=AddCommand("ESC", "", "Open([[system]])")`, ...) inside `\Ui\autoexec.lua`'s Lua VM (`0x00644713..0x00644745`).

## 4. Legacy `Esc` Chain vs Existing Rust `smart_esc` — Gap Analysis (Q4)

1. **Legacy `Esc` execution path (`z_unpacked.exe`):**
   - `Wnd_ProcessInput` (`0x00639194..0x00639256`): (a) IME/edit pre-filter (`0x007156f0`), (b) mouse capture widget (`s_pCaptureWnd` `0x00b9bb74`), (c) modal/exclusive window top (`s_pExclusiveWnd` `0x00b9bb80` — e.g. open `KUiESCDlg`, closes itself on `VK_ESCAPE` and returns immediately), (d) `WM_KEYDOWN` (`0x100`) invokes `KShortcutKeyCentre::HandleKeyInput` (`0x00644bf0`), running `Open([[system]])`.
   - `Open("system")` (`0x0064b399..0x0064b3ff`): dismisses transient system popup (`0x0063bd70 -> 0x0063bd40`); if special modal (`0x0070caa0`) is open, closes it (`0x0070d440`) and returns; calls `CloseTopWindow` (`0x00625130(0)`) across open non-HUD panels (`Items`, `Status`, `Skills`, `Team`, `Help`, etc.) and returns if any closed; checks `g_pCoreShell->GetGameData(0x10, 0, 0)` (`vtable+0x2c`) and returns if `> 0`; finally opens modal `KUiESCDlg` (`0x0063c6a0`).
   - Note: `docs/05_ESC_CRASH_ANALYSIS_AND_FIX.md` cited in `FEAT-18-LUA-AND-AUTOMATION.md` does not exist; `dumper.dll` is the standalone crash-dump reporter, not an `Esc` handler.
2. **Comparison against Rust (`crates/jx2-ui/src/shell/mod.rs` & `crates/jx2-screens/src/host.rs`):**

| `Esc` step | Legacy `z_unpacked.exe` | Existing Rust implementation | Disposition for FEAT-18 |
| :--- | :--- | :--- | :--- |
| Key-repeat suppression | First `WM_KEYDOWN` consumes modal/panel | `ScreenHost::handle_input_inner` (`host.rs:1739`, `fresh_escape`) | **Already done — do NOT re-plan** |
| IME preedit & focused edit box | `0x007156f0` cancels IME / blurs edit | `DawnUiShell::smart_esc` (`shell/mod.rs:1129`) + `host.rs:1760..1830` | **Already done — do NOT re-plan** |
| Active mouse drag / capture / shop mode / player menu | `s_pCaptureWnd` (`0x00b9bb74`) & cursor state | `DawnUiShell::smart_esc` (`shell/mod.rs:1132..1142`) + `host.rs:2110..2124, 2861..2972` | **Already done — do NOT re-plan** |
| Modal dialogs (`SystemMenu`, `F4Protection`, `KUiGetString`, NPC `Say`/`Talk`) | `s_pExclusiveWnd` (`0x00b9bb80`) & `0x0070caa0` | `host.rs:2880..2965` & modal screen close | **Already done — do NOT re-plan** |
| Close 1 topmost closable panel while skipping persistent HUDs (`chat`, `quickbar`, `minimap`, `party_hud`) | `0x00625130(0)` | `DawnUiShell::smart_esc` (`shell/mod.rs:1149..1156`) + `host.rs:1745..1758` (`stack_effectively_empty`) | **Already done — do NOT re-plan** |
| Close `WorldMapOverlay`, cancel cross-map automove, then open modal `SystemMenu` (`0xb2b0d28a`) | `0x0064b3d6..0x0064b3f1` -> `0x0063c6a0` | `host.rs:5395..5449` | **Already done — do NOT re-plan** |
| **Lua `Open([[system]])` & `DawnUiShell::drain_scripts()` wiring** | `Esc` runs `Open([[system]])` via `KShortcutKeyCentre`; widget `Script=` runs in Lua | `host.rs:2301, 6058` discards `self.shell.drain_scripts()`; `Open("system")` has no Lua bridge into `ScreenHost`'s Esc routine | **ONLY remaining gap — owned by [TASK-18-07](../tasks/FEAT-18/Task-18-07.md)** |

## Addendum (2026-12-05)

- **Complete `[ScriptAuto]` statement census in `UserData\0R0S54a97146l6ed9265ed\UiConfig.ini` (`437` numbered entries `0..=436`):** `[ScriptAuto]` contains not only `AddCommand` (`112` entries, `0..=111`), but also `RegisterFunctionAlias` (`139`), `SetEmote` (`126`), `SetChannelTextColor` (`45`), `SetPhrase` (`10`), `ShowWindow` (`1`), `SetChatFontSize` (`1`), `SetMeTextColor` (`1`), `SetFriendTextColor` (`1`), and `SetStrangerTextColor` (`1`).
- **`RegisterFunctionAlias` variadic format & `0x00646b60` expansion:** Observed calls have form `RegisterFunctionAlias(alias, fn_name, default_count, default_expr_1, ..., default_expr_k)` — e.g. `RegisterFunctionAlias("invite", "InviteTeam", 0)` and `RegisterFunctionAlias("88", "SayEmote", 3, "GetRecentPlayerName()", "GetCurrentChannelName()", "7")`. In `0x00646b60`, `TranslateEx` splits the input after `/` on ASCII whitespace (`0x646bd5` / `0x646dbc`), matches token 0 against the alias table, emits `fn_name(`, copies user-supplied arguments quoted as string literals, then appends any remaining default expression strings from index `user_arg_count` up to `default_count` verbatim (unquoted, so `"GetRecentPlayerName()"` and `"7"` evaluate in Lua), and closes with `)`.
- **Correction on `ScreenHost` `drain_scripts()` & hotkey ownership (`host.rs`):**
  1. `host.rs:2301` (`let _ = self.shell.drain_scripts();`) is in the non-world Login/Startup branch (`self.world.is_none()`), not world mode.
  2. In world mode, `DawnUiShell::route_actions` (`shell/mod.rs:1165`) pushes every `UiAction::RunScript` to **both** `self.scripts` and `result.scripts`. `handle_world_ui_scripts` (`host.rs:5474`) and `handle_system_and_options_actions` (`host.rs:6057`) strip ~55 internal non-Lua Rust tokens (`ItemF3Close()`, `ChatSend()`, `OptApply()`, etc.) from `result.actions` and `result.scripts` (not from `self.shell.scripts`). Therefore, [TASK-18-07](../tasks/FEAT-18/Task-18-07.md) must execute only the **remaining unhandled `result.scripts`** through `ShortcutRuntime::exec_script` and then clear `self.shell.drain_scripts()`.
  3. Existing world hotkeys in `ScreenHost::attach_world_items` (`host.rs:1419`) currently pass `CombatInputRouter::new(ShortcutProfile::sampled_default())` to `ItemScreenController` (`F3`/`F4`) and match `Tab`/`G`/`F5`/`F11`/`P` directly in `host.rs:3041..3207`. Passing an empty `ShortcutProfile::new()` to `WorldItems.router` and routing world non-repeat `KeyDown` through `WorldItems.shortcuts` (`ShortcutRuntime`) makes `ShortcutRuntime` the single source of truth so `[ScriptAuto]` custom rebinds actually take effect without double-firing.

## Addendum (2026-12-06)

- **Raw single-byte TCVN3 encoding in `UserData\<role_dir>\UiConfig.ini` (observed):** Inspecting `D:\Games\Volam\Client-2021-Offline-Original\UserData\0R0S54a97146l6ed9265ed\UiConfig.ini` (`47,188` B, SHA-256 `d34f9ce6e0edc2132f173cc5457a405feb9222cb03a7627703df7b469fe22b20`) confirms **4,146** non-ASCII bytes (`0x80..=0xFF`); strict UTF-8 decoding fails at byte offset `14` (`0xB5`). Within `[ScriptAuto]` (`438` non-empty lines: `Version=5` plus `0..=436`), **187** lines contain raw single-byte TCVN3 literals (`13=AddCommand("", "Gióp ®ì", ...)`, `28=AddCommand("", "Tæ", ...)`, `145=RegisterFunctionAlias("Mêi", ...)`, `251=SetPhrase(0, "H·y theo t«i! :K")`). Consequently, `[ScriptAuto]` INI parsing and `ShortcutRuntime` application must operate on raw `&[u8]` slices rather than UTF-8 `&str` so real `UiConfig.ini` files load directly without UTF-8 errors or Latin-1-to-UTF-8 byte doubling (used by [TASK-18-03-01](../tasks/FEAT-18/Task-18-03-01.md) and [TASK-18-07-01](../tasks/FEAT-18/Task-18-07-01.md)).

## Addendum (2026-12-16) — R-17 Switch Target Table (0x008fbcb8), VK 0xDB..0xDE & Mouse Shortcuts

See [`docs/evidence/lua-4-runtime-shortcuts-and-script-host-commands.md`](lua-4-runtime-shortcuts-and-script-host-commands.md) for full anchors.

- **Legacy 11-entry `Switch(...)` target table (`z_unpacked.exe:0x008fbcb8..0x008fbce4`, lookup `0x006415f0`, jump table `0x006417fc`):** `0: run`, `1: sit`, `2: trade`, `3: pk`, `4: horse`, `5: showplayername`, `6: showplayerlife`, `7: showplayermana`, `8: showplayernumber`, `9: switch`, `10: combat`. Rust `host.rs:9585` drops the optional `mode: Option<i32>` argument on all `SwitchToggle` commands, and `ShowPlayerMana`, `ShowPlayerNumber`, `SwitchAssist`, `Combat` are unhandled (`Pk` is owned by `TASK-18-09`).
- **Legacy VK table `0x008fc080` additions:** `0x2C = PrintScreen`, `0x6E = Num.` (`NumpadDecimal`), `0x70..0x87 = F1..F24` (including `0x7C..0x87 = F13..F24`), `0xDB = [`, `0xDC = \`, `0xDD = ]`, `0xDE = '`, plus `0x01 = LButton`, `0x02 = RButton`, `0x04 = MButton`. Rust `jx2-script/src/shortcut.rs` `NAMED_VKS` lacks `0xDB..0xDE`; `jx2-app/src/keycodes.rs` lacks `PrintScreen`, `NumpadDecimal`, and `F13..=F24`; `jx2-screens/src/script_bridge.rs:447-460` drops brackets/backslash/quote/`Other` and `host.rs:6299-6324` never dispatches `InputEvent::MouseDown` through shortcuts.
- **`autoexec.lua` mouse shortcuts (7):** `LButton -> Mouse_Action()`, `RButton -> Mouse_Force1()`, `Shift+LButton -> Mouse_Force0()`, `Shift+RButton -> Mouse_Force1()`, `Ctrl+LButton -> Mouse_Say()`, `Ctrl+RButton -> Mouse_Menu()`, `Alt+RButton -> Mouse_Emote_Menu()`, plus `PrintScreen -> PrintScreen()`.
- **Output tasks:** [`TASK-18-11`](../tasks/FEAT-18/Task-18-11.md), [`TASK-18-12`](../tasks/FEAT-18/Task-18-12.md).
