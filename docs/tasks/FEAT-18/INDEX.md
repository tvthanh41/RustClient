# FEAT-18 Task Index — Lua Scripting VM, Hotkeys/SmartEsc & Automation Hooks

[Master index](../MASTER_TASK_INDEX.md) · [Feature specification](../../features/FEAT-18-LUA-AND-AUTOMATION.md)

| Total | Completed | In Progress | Planned |
| ---: | ---: | ---: | ---: |
| 25 | 24 | 0 | 1 |

| Task | Title | Complexity / Target Model | Status | Depends on |
| --- | --- | --- | --- | --- |
| [TASK-18-01](Task-18-01.md) | Create `jx2-script` crate and sandboxed `ScriptVm` with VFS `Include` and no-op `Import` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | — |
| [TASK-18-02](Task-18-02.md) | Implement Lua 4.0 syntax normalizer and global stdlib shims in `jx2-script` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-18-01](Task-18-01.md) |
| [TASK-18-03](Task-18-03.md) | Implement `ShortcutKey`, `ShortcutRegistry`, `TranslateEx`, and `[ScriptAuto]` INI codec | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-18-02](Task-18-02.md) |
| [TASK-18-04](Task-18-04.md) | Implement `ScriptHostCommand` and `ShortcutRuntime` Lua `0x008fbce8` bindings | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-18-03](Task-18-03.md) |
| [TASK-18-05](Task-18-05.md) | Add opt-in QoL `AutomationConfig`, `step_automation`, and gated `PickNearest` seam in `jx2-app` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | — |
| [TASK-18-06](Task-18-06.md) | Create `script_bridge` key translator, default `\Ui\autoexec.lua` fallback, and command mapper in `jx2-screens` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-18-04](Task-18-04.md) |
| [TASK-18-07](Task-18-07.md) | Wire `ShortcutRuntime`, unhandled `RunScript` execution, `Open("system")` Esc bridge, and `[ScriptAuto]` INI into `ScreenHost` | `[Complexity: High]` (`Hydrogen - High`) | `[x]` Completed | [TASK-18-06](Task-18-06.md) |
| [TASK-18-08](Task-18-08.md) | Wire `/command` alias dispatch, `Space -> PickNearest`, `/auto` toggles, and `AutomationOutcome` into `ScreenHost` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-18-05](Task-18-05.md), [TASK-18-07](Task-18-07.md) |
| [TASK-18-08-01](Task-18-08-01.md) | Fix world-session deadline check and timeout in `jx2-screens` test harnesses | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | — |
| [TASK-18-05-01](Task-18-05-01.md) | Restrict auto-HP potion selection to `usable.txt` life-restoring items | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | — |
| [TASK-18-03-01](Task-18-03-01.md) | Support raw single-byte TCVN3 `[ScriptAuto]` INI parsing and execution in `jx2-script` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | — |
| [TASK-18-07-01](Task-18-07-01.md) | Wire `[ScriptAuto]` INI loading and saving into `ScreenHost` and `jx2-screens/src/main.rs` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-18-03-01](Task-18-03-01.md) |
| [TASK-18-07-02](Task-18-07-02.md) | Unify world Escape dismissal in `ScreenHost::trigger_system_escape` for Lua `Open("system")` | `[Complexity: High]` (`Hydrogen - High`) | `[x]` Completed | [TASK-18-07-01](Task-18-07-01.md) |
| [TASK-18-08-02](Task-18-08-02.md) | Wire `SayPhrase` chat dispatch and eliminate orphaned `last_automation_outcome` state in `ScreenHost` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-18-07-02](Task-18-07-02.md), [TASK-18-08-01](Task-18-08-01.md) |
| [TASK-18-02-01](Task-18-02-01.md) | Batch Low fidelity fixes — Lua 4.0 `tinsert`/`tremove` `t.n` sync and `/auto` full-width space normalization | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | — |
| [TASK-18-09](Task-18-09.md) | Wire `SwitchTarget::Pk` (F9/Ctrl+H) & Consolidate Battlefield PK-Mode Builder (`Origin: R-09`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | — |
| [TASK-18-10](Task-18-10.md) | Wire Auto-Buff & Auto-Pickup Evaluators into GameSession::step_automation and /auto Command Toggles (`Origin: R-13`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | — |
| [TASK-18-11-01](Task-18-11-01.md) | Harden Lua 4.0 compatibility layer (`%upvalue` snapshots, stdlib, numeric `tag()`, tag dispatch, bound-VFS `Include`) (`Origin: R-17`) | `[Complexity: High]` (`Hydrogen - High`) | `[x]` Completed | [TASK-18-02-01](Task-18-02-01.md) |
| [TASK-18-11-02](Task-18-11-02.md) | Register 20 client-closure `KLuaScript` bindings and add `OpenWindow` trailing arguments (`Origin: R-17`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-18-11-01](Task-18-11-01.md) |
| [TASK-18-11-03](Task-18-11-03.md) | Complete `NAMED_VKS` (`0xDB..=0xDE`) and `KeyCode` (`PrintScreen`, `NumpadDecimal`, `F13..=F24`) mappings (`Origin: R-17`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | — |
| [TASK-18-12-01](Task-18-12-01.md) | Wire `ShortcutRuntime` VFS binding, world/UI state sync, `SayEmote` & `Open("help", arg)` in `ScreenHost` (`Origin: R-17`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-18-11-02](Task-18-11-02.md) |
| [TASK-18-12-02](Task-18-12-02.md) | Handle remaining unowned `OpenTarget` (5) & `SwitchTarget` (4) variants and `SwitchToggle` `mode` in `ScreenHost` (`Origin: R-17`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-18-12-01](Task-18-12-01.md) |
| [TASK-18-12-03](Task-18-12-03.md) | Wire unowned `ScriptHostCommand` handlers (`SetFullWindow`, `SwitchScreen`, `HoldCursor`, `PrintScreen`, `Set3D`, `SwitchPrivateMsgMode`, `MouseAction`) in `ScreenHost` & `main.rs` (`Origin: R-17`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-18-12-02](Task-18-12-02.md) |
| [TASK-18-12-04](Task-18-12-04.md) | Complete `key_event_to_shortcut`, add `mouse_event_to_shortcut` & world-viewport mouse shortcut dispatch in `ScreenHost` (`Origin: R-17`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-18-11-03](Task-18-11-03.md), [TASK-18-12-03](Task-18-12-03.md) |
| [TASK-18-13](Task-18-13.md) | Add `OpenTarget::{StrengthRank, Jbz, StateChess}` & fix `JbzBox`, `chess`/`statechess` script routing (`Origin: R-21B`) | `[Complexity: Medium]` (`Helium - Medium`) | `[ ]` Planned | — |
