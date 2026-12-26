# Evidence: Lua 4.0 Runtime, `KLuaScript` Bindings, Shortcuts & `ScriptHostCommand` (R-17)

- **Status:** Observed + Derived
- **Created:** 2026-12-16
- **Research Task:** [R-17](../tasks/RESEARCH/R-17.md)
- **Owned Unknown:** `U-GAP-8` (Lua slice) — **RESOLVED**
- **Binaries / Assets analyzed:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` B — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - `D:\Games\Volam\Client-2021-Offline-Original\Engine.dll` — `227,840` B — SHA-256 `696d9051906fee0ca36f336be31e12902f10afcfba7cddc6a752f44e0395a3de`
  - `D:\Games\Volam\Client-2021-Offline-Original\LuaLibDll.dll` — `118,784` B — SHA-256 `1c026903a70fcca3f85341e026b1d75844e63d59b737325187db67099b99622e`
  - Shipped PAK corpora: `script.pak` (`EOPI`, `2,122` entries, `2,112` decompressed Lua scripts), `update_c.pak` (`\ui\autoexec.lua` `0x8fbb77de`, `\script\class\ktabfile.lua` `0xf1cf9674`, `\script\lib\globalfunctions.lua` `0xa853f065`, `\script\action\location.lua`, `\script\global\book_function.lua`, `\script\misc\topscore.lua`, `\script\ui\uimanage.lua`), `ui.pak` (`45` `Script=` INI bindings).
- **Confidence:** observed for PE `TLua_Funcs` table entries/handler VAs, PAK script corpus scans, `Switch`/VK lookup tables, and Rust source audit; derived for client-closure reachability ranking and Lua 4.0 compatibility fix semantics.
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x00577890 --stop-address=0x00577E80 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (bit/byte helpers)
  - `objdump -d -M intel --start-address=0x00641630 --stop-address=0x00644520 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`Switch`, `PrintScreen`, `HoldCursor`, `SetFullWindow`, `SwitchScreen`, `CL_GetWorldPos`, `ReloadUI`, `UpdateWindow`, `Chat`)
  - Dump `TLua_Funcs` tables at `0x008f9dc8`, `0x008f9dd8`, `0x008f9e60`, `0x008f9ed8`, `0x008f9f18`, `0x008fa040`, `0x008fbce8` (8-byte `{ name_va, fn_va }` pairs); scan `script.pak` + `update_c.pak` + `ui.pak` decompressed Lua/INI text against the `270` unique legacy names.
- **Used by:** [R-17](../tasks/RESEARCH/R-17.md), [TASK-18-11-01](../tasks/FEAT-18/Task-18-11-01.md), [TASK-18-11-02](../tasks/FEAT-18/Task-18-11-02.md), [TASK-18-11-03](../tasks/FEAT-18/Task-18-11-03.md), [TASK-18-12-01](../tasks/FEAT-18/Task-18-12-01.md), [TASK-18-12-02](../tasks/FEAT-18/Task-18-12-02.md), [TASK-18-12-03](../tasks/FEAT-18/Task-18-12-03.md), [TASK-18-12-04](../tasks/FEAT-18/Task-18-12-04.md)

## Claim-by-Claim Verdict Summary

| # | Claim | Verdict | Key Evidence |
| :---: | :--- | :--- | :--- |
| 1 | Only `67/275` `KLuaScript` bindings registered (`51/111` UI, `16/127` core, `0/37` other 5 tables) | **Partially Confirmed** (count nuance + `U-GAP-8` Lua slice **RESOLVED**) | Exact legacy census across all 7 `TLua_Funcs` tables = **275 raw slots / 270 unique names** (5 duplicates: `AddLocalNews` x2, `AddLocalCountNews` x2 in Core; `Include`, `EnableConsole`, `Say2SomeOne` in both Core & UI). Rust (`crates/jx2-script/src/{vm.rs,runtime.rs}`) registers **67** non-stdlib globals; **3** (`Set3D`, `SwitchPrivateMsgMode`, `ShowTopScore`) do not exist in `0x008fbce8` (`Set3D`/`SwitchPrivateMsgMode` have `0` hits in `z_unpacked.exe`; `ShowTopScore` is a Lua function in `topscore.lua`). True legacy match: **`49/111`** UI (`48` permanent + transient `Include`), **`16/125`** unique Core (`17/127` raw), **`0/37`** other 5 tables -> **`64/270` unique legacy (`206` missing)**. |
| 2 | `ShortcutRuntime` VFS/pos/recent/channel/`world_state`/`ui_state`/`load_vfs_script` unwired in `host.rs`, leaving 14 core + 9 `ScriptAuto` globals as no-ops | **Partially Confirmed** (**13** core globals, not 14) | `0` production callers in `crates/` for `bind_vfs`/`unbind_vfs`, `set_player_pos`, `set_recent_player_name`, `set_current_channel_name`, `world_state()`/`world_state_mut()`, `ui_state()`/`ui_state_mut()`, `load_vfs_script`, `register_tab_file_bytes`, `register_ini_file_bytes`, plus adjacent orphan `ShortcutRegistry::banned_channels()`. **13** of 14 `register_kluascript_globals` stay no-ops (`TabFile_*` x5, `IniFile_*` x3, `Say`, `Talk`, `GetPos`, `PlaySFX`, `AddLocalNews`); the 14th (`OpenUi`) is wired via `outbox`. **9** of 10 `register_script_auto_compat` stay no-ops (`GetRecentPlayerName`, `GetCurrentChannelName`, `SetEmote`, `ShowWindow`, `SetChatFontSize`, `SetChannelTextColor`, `SetMeTextColor`, `SetFriendTextColor`, `SetStrangerTextColor`); `ShowTopScore` is wired. |
| 3 | Lua 4.0 compatibility gaps (`%upvalue`, missing `foreach`/`foreachi`/`dostring`/`call`/`str*`/math/date, `tag()` type string, `gettable`/`index` & `settable`/`newindex` collision) | **Confirmed** (with load-time nuance) | All 4 defects confirmed in `crates/jx2-script/src/compat.rs`: `:254-264` `%upvalue` strips `%` -> mutable ref + `:212-217` newline reset breaks multiline modulo; `:7-155` missing stdlib globals; `:145-153` `tag()` returns type string; `:94-98, 124-137` metamethod overwrite. Corpus: `%upvalue` in `13` PAK scripts (client closure: `book_function.lua`, `system_switch_config.lua`, `uimanage.lua`, `ktabfile.lua`); `str*` in `15` files (`location.lua`, `book_function.lua`, `topscore.lua`, `ktabfile.lua`, `globalfunctions.lua`); `math*` in `8` files; `date()` in `3` files (`globalfunctions.lua`); `tag()`/`settagmethod(..., "index", ...)` in `globalfunctions.lua`; `gmscript.lua` is absent from 2021 shipped PAKs (server-side). `lua_parity_tests.rs:249-279` only chunk-loads `ktabfile.lua`/`globalfunctions.lua` without executing functions. |
| 4 | `6` `OpenTarget`s & `5` `SwitchTarget`s unhandled; `0` modules implement `handle_switch_target` | **Confirmed** (2 planned-task overlaps + `mode` arg ignored bug) | Unhandled `OpenTarget`s: `Chat`, `Stall`, `Trade`, `Storage`, `GmConsole` (unowned) + `"equipshop"` (owned by `TASK-15-25` & `TASK-16-07`). Legacy 11-entry `Switch(...)` table confirmed at `z_unpacked.exe:0x008fbcb8..0x008fbce4` (`run`, `sit`, `trade`, `pk`, `horse`, `showplayername`, `showplayerlife`, `showplayermana`, `showplayernumber`, `switch`, `combat`). Unhandled `SwitchTarget`s: `ShowPlayerMana`, `ShowPlayerNumber`, `SwitchAssist`, `Combat` (unowned) + `Pk` (owned by `TASK-18-09`). Zero of `14` `ParityScreenModule`s override `handle_switch_target`. `host.rs:9585` drops `mode: Option<i32>` on all `SwitchToggle` commands. |
| 5 | `ScriptHostCommand` stubs (`SetFullWindow`, `Set3D`, `SwitchScreen`, `HoldCursor`, `PrintScreen`, `WeaponEffectActive`, `SwitchPrivateMsgMode`, `MouseAction`) | **Confirmed** (`Set3D`/`SwitchPrivateMsgMode` non-legacy counter-evidence + 2 overlaps) | Legacy handlers confirmed: `SwitchScreen` (`0x006440b0`, toggles fullscreen `ds:0xb8f4cc` + `KUiOptions`), `HoldCursor` (`0x00642160`, toggles cursor confine `ds:0xba6f84`), `SetFullWindow` (`0x00645260`), `PrintScreen` (`0x00641fa0`), `Mouse_Action` (`0x00642c40`, context-sensitive walk/interact/attack). `Set3D` and `SwitchPrivateMsgMode` have **0 hits** in `z_unpacked.exe` (`Set3D` survives only as a dead empty-key `AddCommand("", ...)` entry in `autoexec.lua`). Overlaps: `WeaponEffectActive` owned by `TASK-15-38`; `PrintScreen` file encoding & `cap_path` owned by `R-18B`. Also `SayEmote` (`host/bounty.rs:271-303`) ignores `ui_state().emotes`. |
| 6 | `key_event_to_shortcut` drops `PrintScreen`, `BracketLeft`/`BracketRight`, `Backslash`, `Quote`, `F13..F24`, `NumpadDecimal`, and mouse buttons | **Confirmed** (3-layer gap) | Legacy VK table `z_unpacked.exe:0x008fc080` confirms all 13 names (`0x01=LButton`, `0x02=RButton`, `0x04=MButton`, `0x2C=PrintScreen`, `0x6E=Num.`, `0x70..0x87=F1..F24`, `0xDB=[`, `0xDC=\`, `0xDD=]`, `0xDE='`), and `autoexec.lua` binds `7` mouse shortcuts (`LButton`, `RButton`, `Shift+LButton`, `Shift+RButton`, `Ctrl+LButton`, `Ctrl+RButton`, `Alt+RButton`) plus `PrintScreen`. Rust 3-layer gap: `jx2-script/src/shortcut.rs` missing `0xDB..0xDE` in `NAMED_VKS`; `jx2-app/src/keycodes.rs` missing `PrintScreen`, `NumpadDecimal`, `F13..=F24` variants; `jx2-screens/src/script_bridge.rs:447-460` drops brackets/backslash/quote/`Other` and `host.rs:6299-6324` never translates `InputEvent::MouseDown` to shortcuts. |

## 1. Legacy `TLua_Funcs` Tables & Exact Binding Census

All 7 `TLua_Funcs` tables in `z_unpacked.exe` are arrays of 8-byte `{ const char* name_va, lua_CFunction fn_va }` pairs:

| Table | Data VA range | Raw slots | Unique names | Registration call site |
| :--- | :--- | ---: | ---: | :--- |
| SkillApp | `0x008f9dc8..0x008f9dd8` | 2 | 2 | `0x0042788e` |
| FightTeam | `0x008f9dd8..0x008f9df0` | 3 | 3 | `0x00427879` |
| Npc | `0x008f9e60..0x008f9e68` | 1 | 1 | `0x00427865` |
| MissionEx | `0x008f9ed8..0x008f9f18` | 8 | 8 | `0x00427851` |
| ItemSubData | `0x008f9f18..0x008f9fd0` | 23 | 23 | `0x0042783d` |
| Core | `0x008fa040..0x008fa438` | 127 | 125 | `0x00427829` |
| UI / `KShortcutKeyCentre` | `0x008fbce8..0x008fc060` | 111 | 111 | `0x00644d76` |
| **Total** | | **275** | **270** | |

- **Duplicates (5):** Core `AddLocalNews` (`0x0057A180` at indices `56` & `124`), Core `AddLocalCountNews` (`0x0057A3E0` at indices `58` & `126`), and cross-table `Include` (`0x0057B1C0`), `EnableConsole` (`0x0057AF80`), `Say2SomeOne` (`0x00579FA0`) present in both Core and UI.
- **Rust registered globals (67 non-stdlib in `vm.rs` + `runtime.rs`):**
  - `49/111` UI legacy matches = `48` permanent + transient `Include` (`load_vfs_script`).
  - `16/125` unique Core legacy matches = `17/127` raw slots (`AddLocalNews` matches both indices `56` and `124`).
  - `0/37` other 5 tables.
  - **64/270 unique legacy bindings matched -> 206 missing.**
  - **3 non-legacy Rust globals:** `Set3D` (`0` hits in `z_unpacked.exe`), `SwitchPrivateMsgMode` (`0` hits in `z_unpacked.exe`), `ShowTopScore` (Lua function defined in `\script\misc\topscore.lua`, not a C binding).
  - Note: `Set3D` survives only as dead empty-key console commands `AddCommand("", "3d", "Set3D(1)")` / `AddCommand("", "2d", "Set3D(0)")` in `autoexec.lua`.

## 2. `U-GAP-8` (Lua Slice) Resolution — Client-Closure Binding Matrix

### 2.1 Corpus scan results

- `script.pak` (`EOPI`, `2,122` entries, `2,112` decompressed Lua scripts) + `z_unpacked.exe` client entry `.lua` paths + transitive `Include`/`Import` closure + `45` `ui.pak`/`update_c.pak` `Script=` lines (mostly `Open("help", "<topic>")`, requiring optional trailing `Open` arguments):
  - Only **70/270** legacy bindings are called anywhere in shipped PAKs.
  - Only **52** legacy bindings appear in the live client transitive closure: **37 already registered** + **15 missing client-reachable `KLuaScript` bindings** (+ `unpack` Lua 4.0 stdlib global missing from `compat.rs`).
- **Client entry `.lua` paths in `z_unpacked.exe` (10) and transitive closure (14 files: 10 present, 4 server-only/missing):**
  - Present in PAKs: `\Ui\autoexec.lua`, `\script\action\location.lua`, `\script\misc\topscore.lua`, `\script\ui\uimanage.lua`, `\script\class\ktabfile.lua`, `\script\lib\globalfunctions.lua`, `\script\global\script_protocol.lua`, `\script\class\mem.lua`, `\script\global\book_function.lua`, `\script\system_switch_config.lua` (plus `\script\global\skill_process_callback_c.lua`, `\script\global\auto_move.lua`, `\script\global\mail.lua`, `\script\global\collection.lua`).
  - Server-only / absent from 2021 shipped PAKs: `\script\gmscript.lua`, `\script\isolate\event\common_event.lua`, `\script\meridian\meridian_exp_exchg_zhenqi.lua`, `\script\pet\pet_book.lua`.
- **Remaining ~190+ legacy bindings** (`MissionEx` 8, `FightTeam` 3, `SkillApp` 2, `Npc` 1, `ItemSubData` 23, trigger/server helpers in Core, UI addin/debug helpers) have **0 client callers** in the shipped PAK closure.

### 2.2 Missing client-reachable `KLuaScript` bindings (15) + `unpack` stdlib

| # | Binding | Table / Index | Handler VA | Contract / Notes |
| :---: | :--- | :--- | :--- | :--- |
| 1 | `nothing` | Core[5] | `0x0057fbc0` | No-op `xor eax,eax; ret` (returns `0`); shares handler with `no` |
| 2 | `no` | Core[4] | `0x0057fbc0` | Same no-op handler as `nothing` |
| 3 | `CL_GetWorldPos` | UI[103] | `0x00644310` | Returns `(map_id, x, y)` from runtime `world_state` (`set_player_pos` + `set_player_map_id`) |
| 4 | `Chat` | UI[36] | `0x00642080` | Chat UI action (channel/text); record on `world_state` / dispatch |
| 5 | `UpdateWindow` | UI[18] | `0x00644ce0` | Window visibility update `(name, visible)` |
| 6 | `ReloadUI` | UI[95] | `0x00643a60` | UI reload request |
| 7 | `SendScript2VM` | Core[102] | `0x0057f710` | Forward Lua script payload to VM queue |
| 8 | `IsSubSystemOpen` | Core[106] | `0x0057c480` | 1 int arg -> `0/1` from subsystem switch flags |
| 9 | `IsSpecialSystemOpen` | Core[107] | `0x0057c4f0` | 1 int arg -> `0/1` from special-system switch flags |
| 10 | `GetTask` | Core[86] | `0x0057b5d0` | Task value lookup from `world_state` |
| 11 | `GetPopur` | Core[88] | `0x0057bc90` | Popularity/point value from `world_state` |
| 12 | `AskClientForNumber` | Core[100] | `0x0057f1b0` | Number input request/pending response |
| 13 | `ReadBook` | Core[89] | `0x0057b800` | Book read request |
| 14 | `ReadBookApp` | Core[90] | `0x0057b8e0` | Book appendix read request |
| 15 | `ExchangePopurPoint` | Core[91] | `0x0057b9e0` | Popularity point exchange request |
| + | `unpack` | Core[14] | `0x00472190` | Lua 4.0 global `unpack(t)` (`table.unpack`); add in `LUA4_GLOBALS_PREAMBLE` |

### 2.3 Additional `script.pak` bindings required (5)

| Binding | Table / Index | Handler VA | Legacy behavior (observed) |
| :--- | :--- | :--- | :--- |
| `GetWorldPos` | Core[84] | `0x0057c120` | Returns current world position `(x, y, map_id)` |
| `GetBit` | Core[39] | `0x00577890` | `argc >= 2`; bit `1..=32` (1-based) -> `(value >> (bit-1)) & 1`; else `0` |
| `GetByte` | Core[40] | `0x00577c10` | `argc >= 2`; byte `1..=4` (1-based) -> `(value >> ((idx-1)*8)) & 0xff`; else `0` |
| `SetBit` | Core[41] | `0x00577a10` | `argc >= 3`; bit `1..=32`; `flag == 1` sets, else clears; returns updated value |
| `SetByte` | Core[42] | `0x00577da0` | `argc >= 3`; byte `1..=4`; writes `(byte_val & 0xff)` at `(idx-1)`; returns updated value |

### 2.4 Already-registered client-closure bindings (37)

`AddCommand`, `BanChannel`, `ClearMessage`, `Exit`, `ExitGame`, `Focus`, `GetCurrentChannelName`, `GetRecentPlayerName`, `HoldCursor`, `Import`, `Include`, `Mouse_Action`, `Mouse_Emote_Menu`, `Mouse_Force0`, `Mouse_Force1`, `Mouse_Menu`, `Mouse_Say`, `MoveTo`, `Open`, `PickNearest`, `PrintScreen`, `RegisterFunctionAlias`, `Say`, `SayPhrase`, `SetFullWindow`, `SetPhrase`, `ShortcutSkill`, `ShortcutUseItem`, `ShortcutUseItemByPage`, `Switch`, `SwitchScreen`, `TabFile_GetColCount`, `TabFile_GetData`, `TabFile_GetRowCount`, `TabFile_Load`, `TabFile_Unload`, `Talk` (plus registered `autoexec.lua`/`UiConfig.ini` helpers `TravelChannel`, `TravelChatTab`, `TurnTo`, `WeaponEffectActive`, `Zoom`, `SayEmote`, `DirectShortcutSkill`, `SetEmote`, `ShowWindow`, `SetChatFontSize`, `SetChannelTextColor`, `SetMeTextColor`, `SetFriendTextColor`, `SetStrangerTextColor`).

## 3. `ShortcutRuntime` Orphan Wiring Audit

- **Zero production callers in `crates/`** for: `ShortcutRuntime::bind_vfs`, `unbind_vfs`, `set_player_pos`, `set_recent_player_name`, `set_current_channel_name`, `world_state()`/`world_state_mut()`, `ui_state()`/`ui_state_mut()`, `load_vfs_script`, `register_tab_file_bytes`, `register_ini_file_bytes`; plus `ShortcutRegistry::banned_channels()`.
- **`register_kluascript_globals` (14 globals):** **13** stay no-ops (`TabFile_Load`, `TabFile_Unload`, `TabFile_GetRowCount`, `TabFile_GetColCount`, `TabFile_GetData`, `IniFile_Load`, `IniFile_Unload`, `IniFile_GetData`, `Say`, `Talk`, `GetPos`, `PlaySFX`, `AddLocalNews`); the 14th (`OpenUi`) IS wired via `outbox` -> `ScriptHostCommand::OpenWindow`.
- **`register_script_auto_compat` (10 globals):** **9** stay no-ops (`GetRecentPlayerName`, `GetCurrentChannelName`, `SetEmote`, `ShowWindow`, `SetChatFontSize`, `SetChannelTextColor`, `SetMeTextColor`, `SetFriendTextColor`, `SetStrangerTextColor`); `ShowTopScore` IS wired (`OpenWindow { target: "topscore" }`).
- **`host.rs` wiring seam:** `init_world_shortcuts(vfs)` (`script_bridge.rs:602-614`, called at `host.rs:3737`) constructs `ShortcutRuntime` and loads `autoexec.lua`, but never calls `bind_vfs`; world tick/chat paths never sync player pos/recent player/channel or drain `world_state`/`ui_state`.

## 4. Lua 4.0 Compatibility Gaps & Corpus Evidence

All 4 defects confirmed in `crates/jx2-script/src/compat.rs`:

1. **`%upvalue` scanner & snapshot semantics (`:254-264`, `:212-217`):** scanner strips `%` so Lua 5.4 treats `%ident` as a mutable lexical upvalue instead of Lua 4.0 read-only value-snapshot; newline whitespace resets `prev_is_expr_value` (`:212-217`), breaking multiline modulo such as `a\n%b` (treating `%b` as upvalue).
2. **Missing Lua 4.0 stdlib globals (`:7-155`):** `foreach`, `foreachi`, `dostring`, `call`, `unpack`, `strbyte`, `strchar`, `strrep`, math globals (`sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `sqrt`, `log`, `log10`, `exp`, `deg`, `rad`, `min`, `max`, `randomseed`, `PI`), `date`/`clock`, `getglobal`/`setglobal`/`globals`.
3. **`tag()` type string (`:145-153`):** returns `type(val)` string for untagged values instead of numeric Lua 4.0 tag IDs.
4. **Metamethod collision (`:94-98`, `:124-137`):** `gettable`/`index` both map to `__index` and `settable`/`newindex` both map to `__newindex`; setting one overwrites the other.

**Corpus usage (shipped 2021 PAKs):**
- `%upvalue`: `13` PAK scripts; client closure includes `book_function.lua`, `system_switch_config.lua`, `uimanage.lua`, `ktabfile.lua`.
- `str*`: `15` files, including `location.lua`, `book_function.lua`, `topscore.lua`, `ktabfile.lua`, `globalfunctions.lua`.
- `math*`: `8` files.
- `date()`: `3` files, including `globalfunctions.lua`.
- `tag()` / `settagmethod(..., "index", ...)`: `globalfunctions.lua`.
- `gmscript.lua`: absent from 2021 shipped PAKs (server-side).
- **Load-time nuance:** `crates/jx2-script/tests/lua_parity_tests.rs:249-279` only chunk-loads `ktabfile.lua`/`globalfunctions.lua` without executing any function bodies, masking runtime failures.

## 5. `OpenTarget` / `SwitchTarget` & `ScriptHostCommand` Audit

- **Unhandled `OpenTarget`s (6):**
  - Unowned: `Chat`, `Stall`, `Trade`, `Storage`, `GmConsole`.
  - Overlap: `"equipshop"` (already owned by `TASK-15-25` & `TASK-16-07`).
- **Legacy `Switch(...)` 11-entry table (`z_unpacked.exe:0x008fbcb8..0x008fbce4`, lookup `0x006415f0`, jump table `0x006417fc`):**
  - `0: run`, `1: sit`, `2: trade`, `3: pk`, `4: horse`, `5: showplayername`, `6: showplayerlife`, `7: showplayermana`, `8: showplayernumber`, `9: switch`, `10: combat`.
- **Unhandled `SwitchTarget`s (5):**
  - Unowned: `ShowPlayerMana`, `ShowPlayerNumber`, `SwitchAssist`, `Combat`.
  - Overlap: `Pk` (owned by `TASK-18-09`).
  - Zero of `14` `ParityScreenModule`s override `handle_switch_target`.
  - `host.rs:9585` (`ScriptHostCommand::SwitchToggle { target, .. }`) drops `mode: Option<i32>` for all targets.
- **`ScriptHostCommand` stubs:**

| Command | Legacy VA | Status / Contract |
| :--- | :--- | :--- |
| `SetFullWindow(bool)` | `0x00645260` | Stub in `host/arena.rs:391-416`; forward pending fullscreen toggle to `main.rs` winit loop + sync `OptionsScreen` |
| `SwitchScreen` | `0x006440b0` | Toggles fullscreen `ds:0xb8f4cc` + `KUiOptions`; stub in `arena.rs:401-406` |
| `HoldCursor` | `0x00642160` | Toggles cursor confine `ds:0xba6f84`; stub in `arena.rs:407-411`; forward to `main.rs` `set_cursor_grab` |
| `PrintScreen` | `0x00641fa0` | Stub in `arena.rs:412-416`; expose pending screenshot hook; file encoding & `cap_path` owned by `R-18B` |
| `Set3D(bool)` | **0 hits in `z_unpacked.exe`** | Non-legacy (dead `AddCommand("", ...)` in `autoexec.lua`); mark explicit no-op |
| `SwitchPrivateMsgMode` | **0 hits in `z_unpacked.exe`** | Non-legacy; forward toggle to `ChatStore` private-message mode |
| `MouseAction(MouseBindingKind)` | `0x00642c40` (`Mouse_Action`) | `host/battlefield.rs:283-308` conflates `Action`/`Force0`/`Force1` into right-skill cast and no-ops `MoveTo`/`Menu`/`EmoteMenu`/`Say` |
| `WeaponEffectActive` | `0x00644280` | Overlap: owned by `TASK-15-38` |

- **Adjacent `SayEmote` gap:** `host/bounty.rs:271-303` ignores `ui_state().emotes` and always formats `/emote:{emote_id}`.

## 6. VK/KeyCode & Mouse Shortcut 3-Layer Gap

- **Legacy VK table `z_unpacked.exe:0x008fc080` (256 entries):**
  - `0x01 = LButton`, `0x02 = RButton`, `0x04 = MButton`
  - `0x2C = PrintScreen`
  - `0x6E = Num.` (`NumpadDecimal`)
  - `0x70..0x87 = F1..F24`
  - `0xDB = [`, `0xDC = \`, `0xDD = ]`, `0xDE = '`
- **`autoexec.lua` bindings:** `7` mouse shortcuts (`LButton`, `RButton`, `Shift+LButton`, `Shift+RButton`, `Ctrl+LButton`, `Ctrl+RButton`, `Alt+RButton`) plus `PrintScreen` -> `PrintScreen()`.
- **Rust 3-layer gap:**
  1. `crates/jx2-script/src/shortcut.rs` `NAMED_VKS` (`:102-134`) missing `0xDB => "["`, `0xDC => "\\"`, `0xDD => "]"`, `0xDE => "'"`.
  2. `crates/jx2-app/src/keycodes.rs` (`:7-243`) missing `PrintScreen`, `NumpadDecimal`, and `F13..=F24` variants/`from_winit_key` arms.
  3. `crates/jx2-screens/src/script_bridge.rs:447-460` drops `BracketLeft`, `BracketRight`, `Backslash`, `Quote`, and `Other(_)`; `crates/jx2-screens/src/host.rs:6299-6324` never translates `InputEvent::MouseDown` to shortcuts.

## 7. Planned-Task Overlap Exclusion Table

| Overlap | Owner Task | R-17 Disposition |
| :--- | :--- | :--- |
| `SwitchTarget::Pk` (`F9`/`Ctrl+H`) | `TASK-18-09` | Excluded from `TASK-18-12` |
| `OpenTarget` `"equipshop"` | `TASK-15-25`, `TASK-16-07` | Excluded from `TASK-18-12` |
| `WeaponEffectActive` | `TASK-15-38` | Excluded from `TASK-18-11`/`TASK-18-12` |
| `PrintScreen` screenshot encoding & `cap_path` | `R-18B` | Excluded from `TASK-18-12` (hook only) |
| Combat `ProcVm` / `GetSkillLevelData` unification | `TASK-13-23` | Excluded from `TASK-18-11` |

## 8. Used By / Output Tasks

- [R-17](../tasks/RESEARCH/R-17.md) — research record.
- [TASK-18-11](../tasks/FEAT-18/Task-18-11.md) — Lua 4.0 runtime hardening, 20 client-closure/`script.pak` `KLuaScript` bindings, `NAMED_VKS` + `KeyCode` completion.
- [TASK-18-12](../tasks/FEAT-18/Task-18-12.md) — `ShortcutRuntime` world/UI state wiring, remaining `OpenTarget`/`SwitchTarget` & `ScriptHostCommand` handlers, complete `key_event_to_shortcut` + mouse shortcut dispatch in `ScreenHost`.


---

## Addendum (2026-12-26) — TASK-18-11-02 Decision: Shipped `collection.lua` Syntax Defect (Option B)

- **Decision (chosen by user delegation on 2026-12-26):** **Option B** — `real_pak_client_closure_scripts_load_and_invoke_functions_when_present` in `crates/jx2-script/tests/lua_parity_tests.rs` asserts that `load_autoexec_bytes` on the **unmodified** shipped `\script\global\collection.lua` (from `data\script.pak`, entry `0xe6aa9c0a`, 4,226 B) returns `Err` (`is_err()`) and leaves `world_state().say_log` empty, then continues to `system_switch_config.lua`.
- **Why (observed):** Raw PAK bytes of `collection.lua` contain 12 unescaped ASCII double-quote bytes (`0x22`) inside double-quoted Lua strings across lines 28, 29, 38, 39, 48, and 70 (legacy TCVN3 localization replaced GBK curly quotes `\xa1\xb0`/`\xa1\xb1` with ASCII `"` — e.g. line 28 `..."T\xf1 \xb8o Nh\xe1"...` where `\xf1` is TCVN3). Lua 4.0 rejects this with `SyntaxError` (`syntax error near '<\241>'` at line 28). Legacy `TASK-18-01` DoD likewise treats malformed Lua chunks as `SyntaxError`.
- **Rejected alternatives & rationale:**
  - Option C (escaping 12 quotes in test bytes) would no longer test the unmodified shipped script and would mask an asset defect behind test-only preprocessing.
  - Option A (replacing/dropping `collection.lua` without an assertion on it) would silently lose coverage that Lua 4.0 syntax-error handling rejects this specific broken shipped script.
  - Editing `compat.rs` or `vm.rs` to accept unescaped inner quotes is forbidden (`Do NOT touch`) and would diverge from legacy Lua 4.0 syntax rules.
- **Impact / review note if future issues arise:** `ShowHelp()` in `collection.lua` is never executed from the shipped file on 2021 clients either (legacy Lua 4.0 fails to compile the chunk with the same syntax error). `Say` / `say_log` behavior itself remains covered by existing `lua_parity_tests.rs` tests. `docs/tasks/FEAT-18/Task-18-11-02.md` Step 4 was amended to match.