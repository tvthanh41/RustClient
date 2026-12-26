# FEAT-21 Task Index — Live World Runtime Integration (Playable Client Assembly)

[Master index](../MASTER_TASK_INDEX.md) · [Feature specification](../../features/FEAT-21-LIVE-WORLD-RUNTIME-INTEGRATION.md)

| Total | Completed | In Progress | Planned |
| ---: | ---: | ---: | ---: |
| 26 | 26 | 0 | 0 |

| Task | Title | Complexity / Target Model | Status | Depends on |
| --- | --- | --- | --- | --- |
| [TASK-21-01](Task-21-01.md) | Decode `S2C 0x2c..=0x2f` ground object (`KObj`) sync packets and add `C2sNotify::pick_obj` in `jx2-protocol` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | — |
| [TASK-21-02](Task-21-02.md) | Add raw-byte GBK BGM playback, `SoundListTable`, `TitleMusicConfig`, and SFX voice cleanup in `jx2-audio` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | — |
| [TASK-21-03](Task-21-03.md) | Add `texture_hash` on `Model3D`/`SceneMeshItem`, `EntityRenderPipeline::render_scene_queue`, `clear_color_target`, and `sync_region_textures_to_atlas` in `jx2-render` | `[Complexity: High]` (`Hydrogen - High`) | `[x]` Completed | — |
| [TASK-21-04](Task-21-04.md) | Add `ObjDataKindTable` (`\settings\obj\objdata.txt`) and `GroundObjectTable` (`S2C 0x2c..=0x2f`) in `jx2-world` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-21-01](Task-21-01.md) |
| [TASK-21-05](Task-21-05.md) | Wire `LocalVitalSync` (`0x23`/`0x34`) and authoritative `LocalPkState` (`0x3A`, removing `TODO(FEAT-13-PK)`) in `jx2-world` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-21-04](Task-21-04.md) |
| [TASK-21-06](Task-21-06.md) | Resolve diffuse TGA `texture_hash` and `resolved_texture_path` in `NpcVisualCache`, `player_visual`, and `WorldRenderBridge` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-21-03](Task-21-03.md) |
| [TASK-21-07](Task-21-07.md) | Wire ground-object pickup (`request_pick_obj`/`request_pick_nearest_obj`, `C2S 0x26/0x03`) and local mana projection (`check_cast` + auto-MP) in `jx2-app` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-21-05](Task-21-05.md) |
| [TASK-21-08](Task-21-08.md) | Wire out-of-range targeted attack chase (`PendingChaseAttack`, removing `TODO(FEAT-13-17-CHASE)`) in `jx2-app` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-21-07](Task-21-07.md) |
| [TASK-21-09](Task-21-09.md) | Share single `AudioEngine` (`SharedAudioEngine`), add `WorldAudioDirector`, and expose `DawnUiShell` `SfxSink` hook | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-21-02](Task-21-02.md) |
| [TASK-21-10](Task-21-10.md) | Wire `WorldAudioDirector` into `main.rs` and `ScreenHost` (Title/Map BGM, UI/Game/Missile SFX, per-frame `audio.update`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-21-08](Task-21-08.md), [TASK-21-09](Task-21-09.md) |
| [TASK-21-11](Task-21-11.md) | Promote `jx2-nav` dependency and add headless `WorldMapRuntime` (`MapList`, `ActiveRegionGrid`, `ObstacleGrid`, `CameraController`) in `jx2-screens` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-21-06](Task-21-06.md), [TASK-21-09](Task-21-09.md) |
| [TASK-21-12](Task-21-12.md) | Wire 18 TPS `GameSession::update_simulated`, `WorldMapRuntime`, camera follow, and map BGM into `ScreenHost::tick` | `[Complexity: High]` (`Hydrogen - High`) | `[x]` Completed | [TASK-21-10](Task-21-10.md), [TASK-21-11](Task-21-11.md) |
| [TASK-21-13](Task-21-13.md) | Add `world_picking` module and wire world viewport Left-click/Left-hold arbitration & hover tracking in `ScreenHost` | `[Complexity: High]` (`Hydrogen - High`) | `[x]` Completed | [TASK-21-12](Task-21-12.md) |
| [TASK-21-14](Task-21-14.md) | Wire normal Right-click (`MouseForce1`) skill casting and `MouseWheel`/`ZoomIn`/`ZoomOut` camera zoom in `ScreenHost` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-21-13](Task-21-13.md) |
| [TASK-21-15](Task-21-15.md) | Render full world overhead overlays (HP bars, nameplates, stall banners, combat feedback, ground object labels) in `jx2-screens` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-21-14](Task-21-14.md) |
| [TASK-21-16](Task-21-16.md) | Add `ScreenHost::world_render_inputs`, build `WorldGpuRenderer`, and add headless GPU composite tests in `jx2-screens` | `[Complexity: High]` (`Hydrogen - High`) | `[x]` Completed | [TASK-21-15](Task-21-15.md) |
| [TASK-21-17](Task-21-17.md) | Wire `WorldGpuRenderer` World-before-UI composite pass into `main.rs` and verify Login/Preview clear preservation | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-21-16](Task-21-16.md) |
| [TASK-21-18](Task-21-18.md) | Add full scripted playable-loop end-to-end verification suite in `jx2-screens` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-21-17](Task-21-17.md) |
| [TASK-21-15-01](Task-21-15-01.md) | Add `is_world_overlay_widget` and scope pre-FEAT-21 UI tests against world nameplates and penetrable HUD click-through | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-21-15](Task-21-15.md) |
| [TASK-21-12-01](Task-21-12-01.md) | Preserve unclamped wall-clock delta for `GameSession::update_simulated` in `ScreenHost::tick` | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-21-12](Task-21-12.md) |
| [TASK-21-13-01](Task-21-13-01.md) | Enforce legacy `KObjSet::SearchObjAt` selectable kind filter (`1\|2\|3\|7\|9`) in `GroundObject`, `request_pick_obj`, and `pick_ground_object` | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-21-13](Task-21-13.md) |
| [TASK-21-13-02](Task-21-13-02.md) | Continue left-hold ground movement during `ScreenHost::tick` when cursor is stationary | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-21-12-01](Task-21-12-01.md), [TASK-21-13-01](Task-21-13-01.md) |
| [TASK-21-16-01](Task-21-16-01.md) | Render active `RenderFrame.missiles` sprites/billboards in `WorldGpuRenderer` | `[Complexity: High]` (`Neon - High`) | `[x]` Completed | [TASK-21-16](Task-21-16.md) |
| [TASK-21-16-02](Task-21-16-02.md) | Reset `TerrainTextureAtlas` on map transitions and `clear_map_cache` in `WorldGpuRenderer` | `[Complexity: Medium]` (`Neon - Medium`) | `[x]` Completed | [TASK-21-16-01](Task-21-16-01.md) |
| [TASK-21-19-01](Task-21-19-01.md) | Add Tinh Lực (`life_energy`), carry-weight (`max_carry_weight`, `carry_weight_pct`), and equipped-durability (`min_equipped_durability_pct`) projections on `GameSession` | `[Complexity: Medium]` | `[x]` Completed | — |
| [TASK-21-19-02](Task-21-19-02.md) | Add client-side player follow (`start_follow_player`, `clear_follow_player`, `follow_target_dw_id`) on `GameSession` | `[Complexity: Medium]` | `[x]` Completed | [TASK-21-19-01](Task-21-19-01.md) |
