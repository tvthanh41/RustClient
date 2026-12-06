# FEAT-21: Live World Runtime Integration (Playable Client Assembly)
## End-to-End Wiring of World Rendering, 18 TPS Simulation, Map/Nav Loading, Viewport Controls & Live Audio

> **Metadata:**
> - **Feature ID:** `FEAT-21`
> - **Priority:** `P1 (Playable Client Blocker — End-to-End Runtime Integration)`
> - **Complexity:** `8/10`
> - **Estimated Sessions:** `6 sessions (~30h)`
> - **Legacy Kingsoft Modules:** `z.exe` (`KSubWorldSet::MainLoop`, `KSubWorld::Load`, `KScenePlaceC`, world viewport input dispatch), `represent3.dll`, `sound.dll` (`ISoundShell`)
> - **Target Rust Crates:** `crates/jx2-screens` (primary assembly in `jx2-client`), `crates/jx2-app`, `crates/jx2-world`, `crates/jx2-render`, `crates/jx2-audio`, `crates/jx2-protocol` (no new crates)
> - **Document Scope:** High-level overview only. Deep reverse-engineering verification, codebase seam audits, evidence files (`docs/evidence/*.md`), and executable task specs (`docs/tasks/FEAT-21/Task-21-YY.md`) are produced during the FEAT-21 feature research and planning phase.

---

## 1. High-Level Overview

All 20 foundational and subsystem features (`FEAT-01` through `FEAT-20`) have been implemented and verified in isolation, giving `jx2-client` a working window/GPU bootstrap (`winit` + `wgpu`), VFS/PAK mounting, `connectings.ini` realm loading, font rendering, live TCP networking to Bishop and GameServer (`0x22` handshake + framed packet dispatch), and a full 2D UI shell (`UiRenderer` + `ScreenHost` + `ShortcutRuntime`).

However, an end-to-end codebase audit (`2026-12-06`) identified that several completed subsystems are not yet wired into the live `jx2-client` runtime loop. Today, after entering the game world, 2D UI panels and overhead overlays render over a blank dark-blue clear color (`CLEAR_COLOR`) with no terrain, entities, simulation ticks, click-to-move/combat viewport controls, map/obstacle loading, or audio playback.

**Goal of FEAT-21:** Wire the existing world rendering, 18 TPS simulation, map/navigation loading, world viewport mouse controls, and audio playback subsystems into `jx2-client` (and resolve or explicitly disposition the remaining gameplay integration TODOs) to deliver an end-to-end playable client.

---

## 2. Sub-Features & Integration Seams

### Critical Playability Blockers

1. **SUB-21.1: World Rendering Pipeline Wiring (`jx2-screens` <-> `jx2-render` <-> `jx2-world`)**
   - Currently `crates/jx2-screens/src/main.rs` constructs only `UiRenderer` and renders `CLEAR_COLOR` followed by the 2D UI `DrawList`.
   - `WorldMapScene`, `TerrainRenderer`, `EntityRenderPipeline`, `EntityTextureCache`, `CameraController`, and `BladeTrail` in `jx2-render` have zero production callers outside `jx2-render/src/`, and `WorldSimulation::render_snapshot_with_offsets` / `WorldRenderBridge::collect_scene` in `jx2-world` are never called by `jx2-client`.
   - Wire the world render pass (terrain tiles, 3D skinned characters/NPCs, 2D sprites, missiles/blade FX, depth/isometric sorting) ahead of the 2D `UiRenderer` overlay pass using a single shared camera/viewport projection, preserving `--preview-ui` and Login/RoleSelect behavior.

2. **SUB-21.2: 18 TPS World Simulation Loop (`jx2-screens` <-> `jx2-app` <-> `jx2-world`)**
   - Currently `ScreenHost` (`crates/jx2-screens/src/host.rs`) only calls `world.session.advance_clock_ms(dt_ms)` (session clock, news marquee, opt-in automation).
   - `GameSession::update(&camera)` (`crates/jx2-app/src/game_session.rs`) — which drives 18 TPS `WorldSimulation::step_ticks(1)`, auto-move, combat/missile simulation, and position reconciliation — has zero callers in `jx2-screens`.
   - Wire `GameSession::update(&camera)` into the active world frame loop, synchronize the camera controller with the local player's authoritative/interpolated world position, and feed the resulting `RenderFrame` into the world renderer.

3. **SUB-21.3: World Viewport Mouse Controls (`jx2-screens` <-> `jx2-app`)**
   - Currently world viewport clicks in `crates/jx2-screens/src/host.rs` handle only player stalls, NPC dialogs (`try_click_world_npc`), and `Ctrl + Right-click` social menus; only keyboard skill shortcuts invoke `GameSession::handle_combat_action`.
   - Route ground click-to-move, enemy targeting/attack, and normal right-click skill casting through `CombatInputRouter` -> `GameSession::handle_combat_action`, with clean priority arbitration against UI hit capture, stall banners, NPC talk range, and `Ctrl + Right-click`.

4. **SUB-21.4: Runtime Map Loading & Navigation Obstacle Grids (`jx2-screens` <-> `jx2-world` <-> `jx2-render` <-> `jx2-nav`)**
   - Currently `WorldState::set_obstacle_grid` (`crates/jx2-world/src/world.rs`) has zero production callers.
   - On `S2cSyncWorld` (`0x22`) initial map entry and subsequent map changes, resolve the map ID via `maplist.ini`, load/stream `.wor` and region tiles (`WorldMapScene` / `ActiveRegionGrid`), populate `ObstacleGrid` for client-side A* pathfinding and barrier collision, and release/reset prior map state on transition or logout.

### Secondary Integration & Gameplay Parity Gaps

5. **SUB-21.5: Live Audio Playback & Frame Update (`jx2-screens` <-> `jx2-audio`)**
   - Currently `AudioEngine` is initialized in `crates/jx2-screens/src/main.rs` and passed only to `LiveSettingsSink` (`crates/jx2-screens/src/options.rs`) for Options volume persistence/adjustment; `play_music`, `play_sfx`, and `audio.update(dt)` have zero callers outside `jx2-audio`.
   - Share the single `AudioEngine` instance with the runtime loop, step `audio.update(dt)` and spatial listener position per frame, switch BGM on login/map transitions (`musiclist.txt`), and trigger UI, quest, and combat SFX (`soundlist.txt`).

6. **SUB-21.6: Remaining Deferred Gameplay TODOs (Audit & Disposition)**
   - Audit and either wire or explicitly track/defer the remaining gameplay gaps surfaced in the codebase:
     - Ground object sync (`S2C 0x2b..=0x2f`, `KObj`, deferred in `crates/jx2-protocol/src/dispatcher.rs`) and `GameSession::request_pick_nearest_obj` (`crates/jx2-app/src/game_session.rs`).
     - Local absolute mana projection (`TODO(FEAT-18-05)` / `TODO(FEAT-13-05-MANA)`).
     - Out-of-range right-click chase-then-recheck (`TODO(FEAT-13-17-CHASE)`).
     - Authoritative PK mode sync (`TODO(FEAT-13-PK)` in `crates/jx2-world/src/world.rs`).

---

## 3. Architectural Principles & Non-Goals

- **Wire first, do not rewrite:** Reuse existing tested implementations in `jx2-render`, `jx2-world`, `jx2-nav`, `jx2-app`, `jx2-audio`, and `jx2-protocol`; modify lower crates only where an integration seam reveals an actual API mismatch or bug.
- **Single Source of Truth:** One `IsometricCamera` / `CameraController` drives terrain rendering, entity rendering, overhead UI projection, and viewport mouse picking; one `AudioEngine` serves both `LiveSettingsSink` and live playback.
- **Preservation of Existing Modes:** `--preview-ui`, Login/RoleSelect screens, offline/headless tests, and cross-platform packaging (`jx2-xtask verify-install`) must continue working without regression.
- **Non-Goals:** No new crates; no server-side emulation; no speculative visual/gameplay features beyond legacy parity and the verified integration seams above.

---

## 4. High-Level Completion Criteria

1. Launching `jx2-client` and entering a live world renders the map terrain, local character, nearby NPCs/players, and combat/missile FX underneath the existing 2D UI shell and overhead overlays.
2. Entering or changing maps (`S2cSyncWorld` `0x22`) loads map visuals and populates `ObstacleGrid` so click-to-move and A* pathfinding navigate around real map barriers.
3. The 18 TPS simulation loop (`GameSession::update`) runs live every frame, driving movement prediction/reconciliation, auto-move, and combat/missile simulation.
4. World viewport left-click, right-click, and `Ctrl + Right-click` cleanly arbitrate movement, targeting/attack, skill casting, NPC dialogs, stalls, and social menus.
5. Map BGM and core UI/combat/quest SFX play through the single `AudioEngine` and respect Options volume controls.
6. Every item in `SUB-21.6` is either wired with tests or explicitly dispositioned with evidence and tracked IDs.
7. Deterministic headless integration tests cover every newly wired production seam, and full workspace verification passes at Feature Review (`docs/04_FEATURE_REVIEW_PROCESS.md`).

---

## 5. References

- Architecture & Feature Catalog: [`docs/00_INDEX_AND_ARCHITECTURE.md`](../00_INDEX_AND_ARCHITECTURE.md)
- Quality Gate: [`docs/ENGINEERING_QUALITY_GATE.md`](../ENGINEERING_QUALITY_GATE.md)
- Reverse Engineering Workflow: [`docs/REVERSE_ENGINEERING_WORKFLOW.md`](../REVERSE_ENGINEERING_WORKFLOW.md)
- Evidence Library: [`docs/evidence/README.md`](../evidence/README.md)
- Master Task Index: [`docs/tasks/MASTER_TASK_INDEX.md`](../tasks/MASTER_TASK_INDEX.md)
