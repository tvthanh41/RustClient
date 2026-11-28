# Evidence: KUi saved selection and options settings

- **Artifact:** D:\Games\Volam\Client-2021-Offline-Original\UserData\uiCommon.ini — 594 bytes — SHA-256 b3eafd24ea430a3d7613077bc436fa035f3e3a500a89f413b6225683a50e9aafa
- **Date:** 2026-11-28
- **Confidence:** observed for the keys in this file. The mapping from option indices to runtime settings is unobserved.
- **Reproduce:** Run the PowerShell commands below. They emit only section names and keys.
- **Used by:** [TASK-15-10](../tasks/FEAT-15/Task-15-10.md), [TASK-15-14-01](../tasks/FEAT-15/Task-15-14-01.md), [TASK-15-14-02](../tasks/FEAT-15/Task-15-14-02.md)

| ID | Source location | Observation |
| --- | --- | --- |
| S1 | [Login] | The saved-selection keys are grouped as LastSelRegion0–6, LastSelServer0–6, and LastSelName0–6, plus SelServerRegion and LastGameServer. The config sample supplies evidence of persistence. Endpoint discovery and credential handling require their own contracts. |
| S2 | [Options] | Index keys span option_00 through option_10. The file alone does not identify their runtime meanings. |

~~~powershell
$file = '../Client-2021-Offline-Original/UserData/uiCommon.ini'
Get-Item $file | Select-Object Name,Length
Get-FileHash $file
Get-Content $file | ForEach-Object {
    if ($_ -match '^\s*(\[[^]]+\])') { $Matches[1] }
    elseif ($_ -match '^\s*([A-Za-z0-9_]+)\s*=') { $Matches[1] }
}
~~~

**U-1** — Mapping legacy option indices to settings requires a reader/writer trace or controlled before/after observations. [TASK-15-14-01](../tasks/FEAT-15/Task-15-14-01.md) / [TASK-15-14-02](../tasks/FEAT-15/Task-15-14-02.md) own the compatibility decision. Their first scope uses named Rust options.
