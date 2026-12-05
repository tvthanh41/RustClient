# FEAT-18 Task Index — Lua Scripting VM, Hotkeys/SmartEsc & Automation Hooks

[Master index](../MASTER_TASK_INDEX.md) · [Feature specification](../../features/FEAT-18-LUA-AND-AUTOMATION.md)

| Total | Completed | In Progress | Planned |
| ---: | ---: | ---: | ---: |
| 5 | 0 | 0 | 5 |

| Task | Title | Complexity / Target Model | Status | Depends on |
| --- | --- | --- | --- | --- |
| [TASK-18-01](Task-18-01.md) | Create `jx2-script` Lua 4.0-compatible sandbox VM and VFS `Include` loader | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[ ]` Planned | — |
| [TASK-18-02](Task-18-02.md) | Implement `KShortcutKeyCentre` registry, Lua command/alias bindings, and `[ScriptAuto]` INI codec | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[ ]` Planned | [TASK-18-01](Task-18-01.md) |
| [TASK-18-03](Task-18-03.md) | Add opt-in QoL automation controller and gated `PickNearest` seam in `jx2-app` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[ ]` Planned | — |
| [TASK-18-04](Task-18-04.md) | Wire `ShortcutRuntime`, `UiConfig.ini` `[ScriptAuto]`, and `Open("system")` Esc bridge into `ScreenHost` | `[Complexity: High]` (`Strong Model — do not assign to Hydrogen`) | `[ ]` Planned | [TASK-18-02](Task-18-02.md) |
| [TASK-18-05](Task-18-05.md) | Wire `/command` alias dispatch, `Space -> PickNearest`, and QoL automation controls into `ScreenHost` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[ ]` Planned | [TASK-18-03](Task-18-03.md), [TASK-18-04](Task-18-04.md) |
