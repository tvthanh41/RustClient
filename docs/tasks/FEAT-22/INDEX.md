# FEAT-22 Task Index — Live Client Playability & Legacy Parity Remediation

[Master index](../MASTER_TASK_INDEX.md) · [Feature specification](../../features/FEAT-22-LIVE-CLIENT-PLAYABILITY-REMEDIATION.md) · [Low-severity deferred notes](LOW_ISSUES.md)

| Total | Completed | In Progress | Planned |
| ---: | ---: | ---: | ---: |
| 34 | 29 | 0 | 5 |

| Task | Severity | Title | Complexity / Target Model | Status | Depends on |
| --- | --- | --- | --- | --- | --- |
| [TASK-22-01](Task-22-01.md) | `CRITICAL` | Align `jx2-protocol` S2C size table to all 141 `z_unpacked.exe` opcodes (`0x20..=0xac`) and fix 8 mismatched lengths | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | — |
| [TASK-22-02](Task-22-02.md) | `CRITICAL` | Remove spurious `w_len != 272` rejection in `S2cPlayerNormalSync::decode` | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-01](Task-22-01.md) |
| [TASK-22-03A](Task-22-03A.md) | `CRITICAL` | Add multi-packet S2C burst splitter (`split_s2c_tcp_frame`) and `enter_world.pcap` frame fixtures | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-01](Task-22-01.md), [TASK-22-02](Task-22-02.md) |
| [TASK-22-03B](Task-22-03B.md) | `CRITICAL` | Add `SyncEnd` (`0x21`/`0x22`) & `SyncTime` (`0x20`) codecs and fix `jx2-net` `0xe6 -> 0x20` 9-byte pong | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-03A](Task-22-03A.md) |
| [TASK-22-04A](Task-22-04A.md) | `CRITICAL` | Add `GameSession::feed_tcp_frame`, `SyncEnd`/`SyncTime` state, and `push_system_message` in `jx2-app` | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-03B](Task-22-03B.md) |
| [TASK-22-04B](Task-22-04B.md) | `CRITICAL` | Wire `feed_tcp_frame`, 3-second `C2S 0x20` keepalive, and disconnect logging in `jx2-screens` | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-04A](Task-22-04A.md) |
| [TASK-22-05](Task-22-05.md) | `CRITICAL` | Fix `S2cSyncWorld` `(0, 0)` map-load and camera fallback race in `WorldMapRuntime` and `ScreenHost` | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-04B](Task-22-04B.md) |
| [TASK-22-06](Task-22-06.md) | `HIGH` | Open `KUiSelServer` (`0x2a89b2eb`) first on legacy startup and fix ServerSelect/Login/RoleSelect navigation | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-05](Task-22-05.md) |
| [TASK-22-07A](Task-22-07A.md) | `HIGH` | Implement standalone `KUiConnectInfo` (`0x83a1ad7d`) model, `InfoStringTable`, and `[Message]` overlay | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-06](Task-22-06.md) |
| [TASK-22-07B](Task-22-07B.md) | `HIGH` | Wire `KUiConnectInfo` (`0x83a1ad7d`) across `bishop_session`, `login`, and `ScreenHost` | `[Complexity: High]` (`Neon - High`) | `[x]` Completed | [TASK-22-07A](Task-22-07A.md) |
| [TASK-22-08A](Task-22-08A.md) | `MEDIUM` | Parse `connectings.ini` `[List]` regions and `[TopServers]` into `RealmCatalog` and wire `main.rs` startup | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-07B](Task-22-07B.md) |
| [TASK-22-08B](Task-22-08B.md) | `MEDIUM` | Wire multi-region filtering, multi-column `NewList`/`RegionList` grid, and double-click confirm in `KUiSelServer` | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-08A](Task-22-08A.md) |
| [TASK-22-09](Task-22-09.md) | `MEDIUM` | Persist `Remember` account, auto-focus Login edits, and wire `Tab`/`Enter`/`Esc` keyboard navigation | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-08B](Task-22-08B.md) |
| [TASK-22-10](Task-22-10.md) | `HIGH` | Decode full 88-byte `BishopRoleEntry`, populate `SelPlayer` role cards, auto-select slot 0, and pass `body_type` in `C2S 0x21` | `[Complexity: High]` (`Neon - High`) | `[x]` Completed | [TASK-22-09](Task-22-09.md) |
| [TASK-22-11A](Task-22-11A.md) | `CRITICAL` | Add row-indexed `NpcResRegistry` lookup, viewport-scoped `EntityRenderPipeline`, and WGSL preview camera math | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-10](Task-22-10.md) |
| [TASK-22-11B](Task-22-11B.md) | `CRITICAL` | Implement `RolePreviewRenderer` (`role_resource.ini` config, 3-part & single-mesh loader, offscreen/viewport pass) | `[Complexity: High]` (`Neon - High`) | `[x]` Completed | [TASK-22-11A](Task-22-11A.md) |
| [TASK-22-11C](Task-22-11C.md) | `CRITICAL` | Wire `ScreenHost` bg/fg `DrawList` split, `btnTurnLeft`/`btnTurnRight`, and `main.rs` 3-layer 3D preview compositing | `[Complexity: High]` (`Neon - High`) | `[x]` Completed | [TASK-22-11B](Task-22-11B.md) |
| [TASK-22-12](Task-22-12.md) | `MEDIUM` | Restrict `$PrefixText` prepending in `jx2-ui` `WndText` to `WndPrefixText` (fixes jammed `"Têncbtest"`) | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | — |
| [TASK-22-13](Task-22-13.md) | `MEDIUM` | Implement `C2S 0x22` `BishopDeleteRoleRequest` (129B MD5), `S2C 0x22` (39B), and `KUiConnectInfo` delete-confirm flow | `[Complexity: High]` (`Neon - High`) | `[x]` Completed | [TASK-22-11C](Task-22-11C.md) |
| [TASK-22-14A](Task-22-14A.md) | `HIGH` | Bump `UiSpriteAtlas` to `4096`, load `maps.pak` `*24.jpg`, fix `1/16 x 1/32` minimap scale, and splice edge-clamped radar | `[Complexity: High]` (`Neon - High`) | `[x]` Completed | [TASK-22-13](Task-22-13.md) |
| [TASK-22-14B](Task-22-14B.md) | `HIGH` | Bind minimap & regional map `txtSceneName`, `txtScenePos`, `txtFlagPos`, and `txtTime` (`time_setting.ini`) | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-14A](Task-22-14A.md) |
| [TASK-22-15A](Task-22-15A.md) | `HIGH` | Load, normalize, open, and bind top-left persistent player HUD `KUiRoleStatus` (`0x96211aae`) vitals & bars | `[Complexity: High]` (`Neon - High`) | `[x]` Completed | [TASK-22-14B](Task-22-14B.md) |
| [TASK-22-15B](Task-22-15B.md) | `HIGH` | Bind `RenderFrame::local_statuses` buff/debuff icons and timers on `KUiRoleStatus` | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-15A](Task-22-15A.md) |
| [TASK-22-16](Task-22-16.md) | `HIGH` | Load, open, and bind read-only active skill display on `KUiSkillBar` (`0xbf32c1af`) | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-15B](Task-22-15B.md) |
| [TASK-22-17A](Task-22-17A.md) | `MEDIUM` | Load and open `KUiSystemStatus` (`0x3c92c2b5`) and `KUiGatherProgress` (`0xcef6b2cb`) | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-16](Task-22-16.md) |
| [TASK-22-17B](Task-22-17B.md) | `MEDIUM` | Load, normalize, open, and wire `KUiInteractiveBar` (`0xf9a4d907`) existing target-action handlers | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-17A](Task-22-17A.md) |
| [TASK-22-18](Task-22-18.md) | `MEDIUM` | Recover from `TerrainTextureAtlas` `AtlasFull` by clearing and re-uploading all active region tiles | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | — |
| [TASK-22-19](Task-22-19.md) | `HIGH` | Add `ScreenLayer` (`Hud` strictly below `{Normal, Modal}`) to `DawnUiShell` so persistent HUDs never occlude F3/F4/F5/F11 | `[Complexity: High]` (`Neon - High`) | `[x]` Completed | [TASK-22-17B](Task-22-17B.md) |
| [TASK-22-20A](Task-22-20A.md) | `HIGH` | Replace invisible `\u{2014}` in F3, add `GameSession::local_player_identity()`, and bind `WndSubTitle`/`WndLabel`/EXP/5-Elements | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-22-19](Task-22-19.md) |
| [TASK-22-20B](Task-22-20B.md) | `HIGH` | Render legacy Vietnamese F3 `[TextAttrs]` 25-row overlay and align `[0, 2, 3, 1, 4]` stat-row clicks | `[Complexity: High]` (`Neon - High`) | `[ ]` Planned | [TASK-22-20A](Task-22-20A.md) |
| [TASK-22-21A](Task-22-21A.md) | `MEDIUM` | Gate legacy Chat `[GUILD]` chip and relocate `[TabButtons]` inside Chat root above `channel_tab_rects` | `[Complexity: Medium]` (`Neon - Medium`) | `[ ]` Planned | [TASK-22-20A](Task-22-20A.md) |
| [TASK-22-21B](Task-22-21B.md) | `MEDIUM` | Render Quickbar `entry_type == 5` item/potion `.spr` icons and stack counts in `host/skill_screen.rs` | `[Complexity: Medium]` (`Neon - Medium`) | `[ ]` Planned | [TASK-22-16](Task-22-16.md) |
| [TASK-22-22A](Task-22-22A.md) | `MEDIUM` | Load and wire F3 secondary tabs (`BtnInfoPad_0..4` -> `0xc75537f6`, `0x8c1b9a5e`, `0xe88e6ea9`, `0x7da8d02b`) | `[Complexity: Medium]` (`Neon - Medium`) | `[ ]` Planned | [TASK-22-20B](Task-22-20B.md) |
| [TASK-22-22B](Task-22-22B.md) | `MEDIUM` | Wire F3 3D paperdoll preview (`SelfImage`/`RoleImg`) via `UiRenderer` external offscreen texture and coat toggle | `[Complexity: High]` (`Neon - High`) | `[ ]` Planned | [TASK-22-11C](Task-22-11C.md), [TASK-22-22A](Task-22-22A.md) |
