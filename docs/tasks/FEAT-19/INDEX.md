# FEAT-19 Task Index — Cross-Platform Builds, Standalone Client Binary & Release Packaging

[Master index](../MASTER_TASK_INDEX.md) · [Feature specification](../../features/FEAT-19-CROSS-PLATFORM-PACKAGING.md)

| Total | Completed | In Progress | Planned |
| ---: | ---: | ---: | ---: |
| 10 | 10 | 0 | 0 |

| Task | Title | Complexity / Target Model | Status | Depends on |
| --- | --- | --- | --- | --- |
| [TASK-19-01](Task-19-01.md) | Add cross-platform case-insensitive path resolution in `jx2-vfs` and fix PAK/`UserData` casing | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | — |
| [TASK-19-02](Task-19-02.md) | Add `InstallRoot` resolver and `connectings.ini` realm loader in `jx2-screens` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-19-01](Task-19-01.md) |
| [TASK-19-03](Task-19-03.md) | Wire `InstallRoot`, `load_login_realms`, and `host.rs` case-insensitive PAK/test portability in `jx2-screens` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-19-02](Task-19-02.md) |
| [TASK-19-04](Task-19-04.md) | Configure `jx2-client` binary, release `windows_subsystem`, and file-backed diagnostics/panic hook in `jx2-screens` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-19-03](Task-19-03.md) |
| [TASK-19-05](Task-19-05.md) | Configure cross-platform `winit` Linux backends, `.cargo/config.toml` targets, and verify Windows x64/x86 release builds | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-19-04](Task-19-04.md) |
| [TASK-19-06](Task-19-06.md) | Create cross-platform `jx2-xtask` release packager and non-destructive client-install verifier | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-19-05](Task-19-05.md) |
| [TASK-19-07](Task-19-07.md) | Add GitHub Actions cross-platform build, verification, and packaging CI matrix | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-19-06](Task-19-06.md) |
| [TASK-19-06-01](Task-19-06-01.md) | Fail `jx2-xtask verify-install` when any listed on-disk PAK is corrupted | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-19-06](Task-19-06.md) |
| [TASK-19-07-01](Task-19-07-01.md) | Fix `main.rs` PAK-dir precedence, `install_side_by_side` empty-target check, and CI `jx2-xtask` bin tests | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-19-06-01](Task-19-06-01.md), [TASK-19-07](Task-19-07.md) |
| [TASK-19-08](Task-19-08.md) | Add macOS `.app` bundle (`Info.plist`) and Linux `.desktop`/AppDir packaging targets to `jx2-xtask` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-19-07-01](Task-19-07-01.md) |
