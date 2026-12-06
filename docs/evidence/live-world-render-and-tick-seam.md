# Live World Render Pass, 18 TPS Loop, and Runtime Map Loading Seam

- **Subject:** Legacy world-before-UI render order (`z_unpacked.exe`, `represent3.dll`), 18 TPS simulation loop (`KSubWorldSet::MainLoop`), runtime map/region/obstacle loading (`\maps\map_list.ini`, `.wor`, `Region_C.dat`, `OBSTACLE.DAT`, `Extracted_Map_%d.map`), Rust GPU/tick/overlay seams, headless verification strategy, and crate/file serialization for FEAT-21
- **Binary / artifact:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`19,681,280` bytes, `SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`, REA `ev_ca83732577de2fbb32d96004257aff27a3515d7b313e23254b28b33261f28752`)
  - `D:\Games\Volam\Client-2021-Offline-Original\represent3.dll` (`SHA-256 = e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`, REA `ev_917e08a2b060503b18a99106d925674f6f3e0ccc318d6ca9b81f26a06d9134e5`)
  - `D:\Games\Volam\Client-2021-Offline-Original\data\update_c.pak` (`EOPI` magic; `\maps\map_list.ini`, hash `0x27e6088c`, `47,665` bytes, `2,084` lines)
  - `D:\Games\Volam\Client-2021-Offline-Original\EopiVip.ini` & `config.ini`
- **Date:** 2026-12-06
- **Confidence:** `observed` (disassembly, PE exports/sections, live EOPI PAK extraction, live Rust crate inspection)
- **Used by:** TASK-21-03, TASK-21-04, TASK-21-07, TASK-21-09, TASK-21-10, TASK-21-11
- **Reproduce:**
  - REA `inspect_with_objdump` (`file_headers` on `represent3.dll`, `section_headers` on `z_unpacked.exe`)
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x0041cf80 --stop-address=0x0041d0f0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x00623040 --stop-address=0x00623130 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x004f1890 --stop-address=0x004f1a80 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x00506310 --stop-address=0x00506520 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x005ad580 --stop-address=0x005ad7a0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - Note: REA Ghidra auto-analysis on the 19.6 MB `z_unpacked.exe` timed out at the 3m0s MCP deadline; static disassembly fell back to `C:\msys64\ucrt64\bin\objdump.exe` plus Python PE/PAK inspection against the verified SHA-256 artifacts.

---

## 1. World Rendering Pass Order & GPU Pipeline Seam (Q1)

### 1.1 Legacy Render Order (`z_unpacked.exe` & `represent3.dll`)

- `represent3.dll` exports `CreateRepresentShell` at VA `0x1002b8a0` (returning the singleton shell object at `0x10148680`). `z_unpacked.exe` binds `g_pRepresent` via `KCoreShell::SetRepresentShell` (`0x0040ae1a`, vtable `+0x5c`), storing `ds:0xb806a8` and calling `KScenePlaceC::RepresentShellReset` (`0x004e07c0` on `this + 0x36d310`).
- Main frame paint (`0x00623040..0x006230c7` in DawnUi):
  1. Calls `g_pRepresent->RepresentBegin(0, 0)` (`vtable +0x6c`, `0x00623040..0x00623048`).
  2. Calls `Wnd_RenderWindows` (`0x0062304c -> 0x00638130`), which renders the window tree bottom-up: `KUiGameSpace` paints the 2.5D world FIRST (terrain -> ground overlays/objects -> Y-sorted 3D skinned meshes, 2D sprites, missiles/blade FX -> overhead HP bars, nameplates, stall banners, quest markers, chat bubbles, combat feedback — see `docs/evidence/overhead-nameplate-and-stall-draw.md`), and then 2D `KUi` HUD panels, dialogs, tooltips, and popups paint on top.
  3. Calls `g_pCoreShell->vtable[+0x38]` (`0x0062306f`, `0x0041d100`) and cursor/picked-object draw (`0x00623090`, `0x006230a7`).
  4. Calls `g_pRepresent->RepresentEnd()` (`vtable +0x70`, `0x006230b4`).

### 1.2 Live Rust Codebase Audit & Required GPU Seams

- **Verified zero production callers:** `WorldMapScene`, `TerrainRenderer`, `EntityRenderPipeline`, `EntityTextureCache`, `CameraController`, and `BladeTrail` in `crates/jx2-render/src/` have **0 callers** outside `crates/jx2-render/src/`.
- **Surface composite seam (`crates/jx2-screens/src/main.rs:368` & `crates/jx2-ui/src/render/renderer.rs:510`):**
  - `UiRenderer::draw(..., clear: Option<wgpu::Color>)` already uses `wgpu::LoadOp::Load` when `clear == None`, compositing 2D UI cleanly over an already-rendered world color attachment.
  - `TerrainRenderer::render_batch` (`crates/jx2-render/src/terrain.rs:669`) uses `wgpu::LoadOp::Load` (it does **not** clear the swapchain view). Therefore the world pass MUST explicitly clear the swapchain color view to `CLEAR_COLOR` before rendering terrain.
  - Exact live `wgpu` pass order when `host.is_in_world()` is true:
    1. Clear swapchain color view to `CLEAR_COLOR`.
    2. `WorldMapScene` terrain + Section 4 ground overlays + Section 5 ground buildin objects (`TerrainRenderer::render_batch`, `LoadOp::Load`).
    3. `EntityRenderPipeline::render_scene_queue` (`LoadOp::Load` on color, `Depth24Plus` cleared to `1.0`) drawing Y-sorted `SceneItem::Mesh` (3D skinned characters/NPCs/mounts/weapons with `pose`, `world_transform`, `blend_mode`, `tint`, resolved `texture_hash`) and `SceneItem::Sprite` quads + active `BladeRibbonVertex` weapon trail ribbon, using `IsometricCamera::build_isometric_view_proj(50000.0)` (`crates/jx2-render/src/coords.rs:379`, verified to match `world_to_screen`).
    4. `UiRenderer::draw(..., None)` (`LoadOp::Load`), which renders both the world overhead overlays (emitted beneath HUD panels) and all 2D `KUi` HUD/dialog/tooltip screens.
  - Non-world screens (`Login`, `RoleSelect`, `--preview-ui`) MUST keep `UiRenderer::draw(..., Some(CLEAR_COLOR))` and skip the world pass entirely.
- **Depth buffer format & lifecycle:**
  - `EntityRenderPipeline::new(device, surface_format, Some(wgpu::TextureFormat::Depth24Plus))` matches `crates/jx2-render/examples/map_demo.rs:72` (`wgpu::TextureFormat::Depth24Plus`).
  - `GraphicsContext` (`crates/jx2-render/src/context.rs`) does not own a depth buffer; `WorldGpuRenderer` (owned by `ActiveWindow` in `jx2-screens`) creates and resizes the `Depth24Plus` texture/view on `WindowEvent::Resized` (skipping `0x0` minimized resizes).
- **Required `jx2-render` API bridge (currently missing):**
  - `WorldSimulation::render_snapshot_with_offsets` returns `RenderFrame { scene: SceneQueue, overlays, local_sleep_effect_active, local_statuses, missiles, missile_audio_events, combat_feedback }`.
  - `EntityRenderPipeline` (`crates/jx2-render/src/entity_pipeline.rs:586`) only exposes `render_models_and_trail(&[(&Model3D, Option<u32>, [f32; 4])], &[BladeRibbonVertex])` and cannot consume `&SceneQueue`.
  - `SceneMeshItem` (`crates/jx2-render/src/scene_queue.rs`) lacks a resolved diffuse texture key (`texture_hash: Option<u32>`), and `MaterialFile` alone does not store its `.mtl` virtual directory needed by `candidate_texture_virtual_paths(mtl_path, stage)` (`crates/jx2-render/src/material.rs:405`).
  - Resolution: add `pub texture_hash: Option<u32>` on `SceneMeshItem` (populated once when `VisualResourceCache` / `WorldRenderBridge` loads the `.mtl` and records its resolved candidate TGA path + `hash_gbk_path`, uploaded lazily into `EntityTextureCache` on the GPU side), and add `EntityRenderPipeline::render_scene_queue(...)` handling both `SceneItem::Mesh` and `SceneItem::Sprite` plus `&[BladeRibbonVertex]`.
- **Orphaned overhead rendering defect (`crates/jx2-screens/src/host.rs:8548-8647`):**
  - `draw_world_overhead_overlays` currently constructs `OverheadOverlayDescriptor` via `build_overhead_with_offset`, but only draws `overlay.quest_marker` and `overlay.chat_bubble`. It silently drops `overlay.health_bar`, `overlay.lines` (entity names, tong, custom titles, golden stall banner boxes), `RenderFrame.combat_feedback` (floating damage/EXP popups), and ground object (`KObj`) labels.
  - Resolution: draw all overhead elements from the single cached `RenderFrame` (and `GroundObjectTable`) using the single shared `world.camera` projection beneath 2D HUD screens.

---

## 2. 18 TPS World Simulation Loop & Camera Sync (Q2)

### 2.1 Legacy Loop (`0x0041cf80..0x0041d0df`)

- `KCoreShell::Breathe` (`0x0041cf80..0x0041d0df`) enforces 18 TPS via `(loop_count - base_loop) * 1000 <= elapsed_ms * ds:0x9bcbc8` (`ds:0x9bcbc8 == 18`, see also `docs/evidence/world-tick-activation-and-guard.md`).
- Per frame execution order:
  1. Poll network (`vtable +0x68`, `0x0041cfb8`).
  2. Update input/timers (`0x0041cfbd -> 0x00484670`).
  3. Compute bounded catch-up ticks (`0`, `1`, or `2` ticks from drift at `0x0041cfd1..0x0041d016`).
  4. For each simulation tick (`0x0041d016..0x0041d0db`): flush/apply protocol sync (`0x004e2140`), pre-activate (`0x004f1af0`), run `KSubWorldSet::MainLoop` (`0x004f18f0`), run post-tick (`0x004846f0`), increment `loop_count` (`[this+0x36d2d0]`).

### 2.2 Live Rust Seam & Double-Clock Hazard

- `ScreenHost::tick(now_ms)` (`crates/jx2-screens/src/host.rs:6867`) currently calls `world.session.advance_clock_ms(dt_ms)` before polling `game_transport` and has **0 callers** to `GameSession::update` or `GameSession::update_simulated`.
- `GameSession::step_and_render` (`crates/jx2-app/src/game_session.rs:4349`) ALREADY calls `self.advance_clock_ms(dt_ms)` (`L4353`), drains `reconciler` events (`L4355`), loops `0..step.ticks` executing `sim.step_ticks(1)` + `check_pending_wayout_npc_arrival` + `check_pending_talk_arrival` + `drive_automove_tick` (`L4356-4361`), clamps visual delta to `<= 250.0` ms, advances `reconciler.advance(frame_dt_ms)`, and extracts `RenderFrame` via `render_snapshot_with_offsets`.
- **Mandatory per-frame execution order in `ScreenHost::tick(now_ms)`:**
  1. Compute `dt_ms = now_ms.saturating_sub(last_tick_ms)` and clamp simulation/visual `dt_ms <= 250` ms (preventing frame-spike bursts).
  2. Poll `bishop_session` and `game_transport` FIRST so newly received `S2C` packets (`0x22`, `0x23`, `0x25`, `0x2c..=0x2f`, `0x34`, `0x3a`) apply in the same frame.
  3. Handle map transitions (`SyncWorld` `0x22` map ID change): open new map in `WorldMapRuntime`, rebuild `ObstacleGrid`, clear stale `RenderFrame`/chase/pickup/camera state, trigger map BGM switch.
  4. Update `CameraController` / `world.camera` to follow local player's smoothed visual MPS (`world.session.visual_entity_mps(local_dw_id)`), clamped to active `.wor` map bounds (when loaded) while preserving zoom.
  5. Call `world.session.update_simulated(Duration::from_millis(clamped_dt_ms), sim_now, &world.camera)` and **remove** the standalone `world.session.advance_clock_ms(dt_ms)` call (avoiding double-advancing `session_clock_ms`!). Cache the returned `RenderFrame` on `WorldItems`.
  6. Stream regions around the local player if the player crossed into a new region cell, incrementally inserting newly loaded `RegionData` into `ObstacleGrid` via `WorldState::set_obstacle_grid`.
  7. Tick `WorldAudioDirector` (`audio.update(dt)`, listener position sync, `RenderFrame.missile_audio_events`).
  8. Flush `world.session.drain_outbound_packets()` to `game_transport` AFTER ticking so auto-move, chase, pickup, and unknown-entity recovery (`C2S NpcRequest`) packets emit immediately.
  9. On disconnect or return to RoleSelect/Login: clear cached `RenderFrame`, active map runtime, `ObstacleGrid`, hover/hold state, and restore Login/Title BGM.

---

## 3. Runtime Map Loading, Region Streaming & Navigation `ObstacleGrid` (Q3)

### 3.1 Legacy Asset Paths & Load Sequence (Verified)

| Artifact | Verified Path in `z_unpacked.exe` | String VA | Code Xref VA | Notes |
| :--- | :--- | :--- | :--- | :--- |
| Map index | `\maps\map_list.ini` | `0x008753c4`, `0x00875c20`, `0x00876f24` | `0x004f18ae`, `0x00506338` | Loaded from `update_c.pak` (`47,665` B, `2,084` lines); `[List]` maps `<id>=<gbk_folder>` & `<id>_name=<tcvn3>`. Note: `settings\maplist.ini` has **0 hits** in ASCII and UTF-16LE across `z_unpacked.exe`. |
| World bounds | `\maps\<folder>.wor` | `0x00875c40`, `0x00875c4c` | `0x005063e2`, `0x005063fe` | `[MAIN] rect` gives 4-int region rectangle `(left, top, right, bottom)` (`0x0050648b..0x005064a6`). |
| Client region tiles & obstacles | `\<folder>\v_%03d\%03d_Region_C.dat` | `0x00886460`, `0x008754ec` | `0x005ad5d4`, `0x004f23fd` | Multi-section container (`RegionData` in `jx2-render/src/map_data.rs`); Section 0 holds obstacle bitmask, Sections 1–5 hold terrain/overlays/buildin objects. |
| Standalone obstacle file | `\<folder>\v_%03d\%03d_OBSTACLE.DAT` | `0x008864a4`, `0x00888256` | `0x005adc6e` | Optional legacy fallback when region obstacles are split. |
| Extracted A* map | `maps\extracted_maps\Extracted_Map_%d.map` | `0x00875c64` | `0x005064ac` | Loaded by `KAutoMove` (`0x005064d1 -> 0x005f5d20`) for whole-map A* pathing. |

### 3.2 Rust Runtime Seam (`jx2-render`, `jx2-nav`, `jx2-world`, `jx2-screens`)

- `WorldState::set_obstacle_grid` (`crates/jx2-world/src/world.rs:202`) currently has **0 production callers**, and `WorldState::sync_world` (`world.rs:573`) resets `self.obstacle_grid = None` on every `S2cSyncWorld` (`0x22`).
- `MapList::load_from_vfs(&vfs)` (`crates/jx2-render/src/map_data.rs`), `ActiveRegionGrid::open_map(&vfs, &entry)` / `stream_around(&vfs, center_mps)`, and `ObstacleGrid::from_active_region_grid(&grid)` / `ObstacleGrid::insert_region(&region)` (`crates/jx2-nav/src/obstacle.rs`) already exist and preserve raw GBK folder bytes for VFS hashing.
- Required runtime wiring:
  1. On `S2cSyncWorld` (`0x22`) map transition (or initial world entry once local player MPS is known): look up `map_id` in cached `MapList`, open `.wor` + stream initial regions around local player MPS via `ActiveRegionGrid` (radius 3 = 7x7 matching `WorldMapScene::open_map`, or radius 1 fallback in synthetic tests), build `ObstacleGrid::from_active_region_grid`, and call `world.session.sim.world.set_obstacle_grid(grid)`. Also load `Extracted_Map_%d.map` into `AutoMoveController` when present in VFS/disk.
  2. On each tick when the local player's region coordinate `(rx, ry)` changes: call `ActiveRegionGrid::stream_around` and rebuild/update `ObstacleGrid` so newly streamed regions participate in LOS (`has_direct_los`), `LocalPathFinder`, and A*.
  3. Asset-missing fallback: if `WorldBootstrap` VFS is absent, `\maps\map_list.ini` is missing, or `map_id` is absent from `MapList`, log once and continue with `active_map = None` and `obstacle_grid = None` (never panic or block movement/UI rendering).

---

## 4. Deterministic Headless & Seam Verification Strategy (Q7)

- **Headless `wgpu` safety rule (`docs/evidence/wgpu-headless-teardown-amd-gl.md`):** ALL headless GPU tests MUST use `GraphicsContext::new_headless(RenderConfig::default())` (`wgpu::Backends::PRIMARY`, never `Backends::all()`), rendering to an offscreen `Rgba8UnormSrgb` color texture (`COPY_SRC | RENDER_ATTACHMENT`) + `Depth24Plus` depth texture and reading back via a `MAP_READ` staging buffer.
- **Concrete automated seam proofs:**
  1. **Headless GPU Composite (`world_gpu_composite_tests.rs`):** render synthetic world quad/mesh + UI overlay into offscreen texture, assert non-clear world pixel values appear outside UI bounds, UI pixels overwrite world pixels inside UI bounds (proving world-before-UI `LoadOp::Load`), Login/preview pass still clears with `Some(CLEAR_COLOR)`, and `resize(0, 0)` + `resize(w, h)` succeed cleanly.
  2. **18 TPS Tick & Map/Obstacle Seam (`world_tick_and_map_tests.rs`):** feed `S2cSyncWorld` (`0x22`) + `S2cPlayerNormalSync` (`0x23`) with a synthetic in-memory VFS (`map_list.ini`, `.wor`, `Region_C.dat` with blocked cells), advance `ScreenHost::tick(now_ms)`, verify `ObstacleGrid` is populated, `session_clock_ms` advances exactly once per tick (no double-advance), `CameraController` tracks `visual_entity_mps`, and disconnect/return-to-role-select clears world runtime state.
  3. **Viewport Input Arbitration (`viewport_input_seam_tests.rs`):** verify UI hit-capture blocks world click; stall banner opens buyer stall; friendly NPC triggers talk/approach; ground `KObj` emits approach or `C2S 0x26/0x03`; hostile target triggers attack/chase; walkable ground emits `C2S 0x24`/A*; normal right-click emits skill cast/chase; `Ctrl+Right-click` opens social menu; mouse wheel / `ZoomIn`/`ZoomOut` updates camera zoom.
  4. **Audio Shared Ownership (`live_audio_seam_tests.rs`):** construct `SharedAudioEngine` backed by `MockBackend`, verify Options volume change affects the same engine playing Title/Map BGM, map transition switches BGM (and skips restart when two maps share the same track), `audio.update(dt)` unpins finished SFX voices, and GBK CJK paths load via raw-byte hash.
  5. **Test file size cap:** each new seam test lives in its own focused file under `crates/*/tests/` (well under the 1,500-line split threshold).

---

## 5. Crate Dependency & Shared-File Serialization Audit (Q8)

- **Crate graph (acyclic):**
  - `jx2-protocol` (leaf)
  - `jx2-audio` -> `jx2-vfs`
  - `jx2-render` -> `jx2-vfs`, `jx2-data`, `jx2-text`
  - `jx2-nav` -> `jx2-render`
  - `jx2-world` -> `jx2-protocol`, `jx2-render`, `jx2-nav`, `jx2-combat`, `jx2-data`, `jx2-quest`, `jx2-social`, `jx2-item`, `jx2-vfs`
  - `jx2-app` -> `jx2-world`, `jx2-protocol`, `jx2-nav`, `jx2-combat`, `jx2-render`, `jx2-item`, `jx2-quest`, `jx2-social`, `jx2-vfs`
  - `jx2-screens` (top-level leaf binary/lib): promote `jx2-nav` from `[dev-dependencies]` to `[dependencies]` in `crates/jx2-screens/Cargo.toml` — introduces **zero** cyclic dependencies.
- **Shared-file edit serialization across FEAT-21 tasks:**
  - `crates/jx2-screens/src/host.rs`: strictly serialized `TASK-21-06 -> TASK-21-07 -> TASK-21-08 -> TASK-21-09 -> TASK-21-10`.
  - `crates/jx2-screens/src/main.rs`: strictly serialized `TASK-21-06 -> TASK-21-10`.
  - `crates/jx2-screens/src/options.rs`: edited only by `TASK-21-06`.
  - `crates/jx2-app/src/game_session.rs`: edited only by `TASK-21-05`.
  - `crates/jx2-world/src/{world,sync,pk,entity,render_bridge,visual_resources}.rs`: edited only by `TASK-21-04`.
  - `crates/jx2-render/src/{scene_queue,entity_pipeline}.rs`: edited only by `TASK-21-03`.
  - `crates/jx2-audio/src/{lib,bgm,bank,sfx}.rs`: edited only by `TASK-21-02`.
  - `crates/jx2-protocol/src/{opcode,dispatcher,obj}.rs`: edited only by `TASK-21-01`.


## Addendum (2026-12-06): Verified Rust API Signatures & 18-Task File Serialization

- **Used by:** TASK-21-03, TASK-21-06, TASK-21-11, TASK-21-12, TASK-21-15, TASK-21-16, TASK-21-17, TASK-21-18
- **Confidence:** `observed` (direct inspection of `crates/jx2-render`, `crates/jx2-world`, `crates/jx2-nav`, and `crates/jx2-screens`)
- **Verified Rust API corrections:**
  - `MapList::parse(raw_bytes: &[u8])` (`crates/jx2-render/src/map_data.rs`): no `load_from_vfs` helper exists; read `\maps\map_list.ini` via `vfs.read_file` first.
  - `ActiveRegionGrid::update_focus(&mut self, vfs, focus_mps: WorldMpsCoord) -> Result<RegionUpdateDiff, RenderError>` (`crates/jx2-render/src/region_grid.rs`): no `stream_around` method exists.
  - `EntityRenderPipeline` (`crates/jx2-render/src/entity_pipeline.rs`): uses `ModelUniforms` (not `SkinnedModelUniforms`), `BonePaletteUniform::from_pose(&mesh_item.pose)` (reads `pose.bone_palette`), `crate::terrain::CameraUniform` for `sprite.wgsl` (`ambient_rgba: [1.0, 1.0, 1.0, 1.0]`), `SceneSpriteItem.texture_id: u64`, and `EntityTextureCache::get_view(tex_hash: u32)`.
  - `sprite.wgsl` depth guard: `sprite.wgsl:44` outputs `clip_position.z = 0.0`; `SceneLayer::Ground` sprites must not write `z = 0.0` into the `Depth24Plus` buffer before 3D meshes (`z ~ 0.5`).
  - `GraphicsContext::new_headless(width: u32, height: u32, RenderConfig::default())` (`crates/jx2-render/src/context.rs:197`) sets `ctx.texture_format = wgpu::TextureFormat::Rgba8Unorm`.
  - `TerrainRenderer::new(ctx: &GraphicsContext, max_batched_quad_count)` and `render_batch(ctx, target_view, atlas, uniform, vertices)` take `&GraphicsContext`. Extracting `sync_region_textures_to_atlas(grid, vfs, atlas, queue)` in `jx2-render/src/scene.rs` lets `WorldGpuRenderer` share terrain texture uploads without duplicating `ActiveRegionGrid` / `IsometricCamera`.
  - `NpcVisualCache` (`crates/jx2-world/src/visual_resources.rs`) and `player_visual::load_player_part` (`crates/jx2-world/src/player_visual.rs`) own `.mtl` loading (there is no `VisualResourceCache`); storing `pub texture_hash: Option<u32>` on `Model3D` and `SceneMeshItem`, plus `resolved_texture_paths: HashMap<u32, String>` on `WorldRenderBridge`, preserves single-pass texture resolution for both NPCs and player paperdolls.
  - `ScreenHost` has no `sync_world_hud` player vital-bar panel; `S2C 0x34` tags `0x10..=0x13` keep `WorldEntity.life_percent` synced with `vital_sync`, and `GameSession::local_vitals()` exposes full `LocalVitalSync`.
- **Shared-file edit serialization across the 18 FEAT-21 tasks:**
  - `crates/jx2-protocol/src/{obj,opcode,dispatcher,social,lib}.rs`: `TASK-21-01`
  - `crates/jx2-audio/src/{bgm,bank,map_music,lib}.rs`: `TASK-21-02`
  - `crates/jx2-render/src/{model,scene_queue,entity_pipeline,scene,lib}.rs`: `TASK-21-03`
  - `crates/jx2-world/src/{world,sync}.rs`: `TASK-21-04 -> TASK-21-05`
  - `crates/jx2-world/src/{visual_resources,player_visual,render_bridge,sim}.rs`: `TASK-21-06`
  - `crates/jx2-app/src/game_session.rs`: `TASK-21-07 -> TASK-21-08`
  - `crates/jx2-screens/src/lib.rs`: `TASK-21-09 -> TASK-21-11 -> TASK-21-13 -> TASK-21-15 -> TASK-21-16`
  - `crates/jx2-screens/src/host.rs`: `TASK-21-10 -> TASK-21-12 -> TASK-21-13 -> TASK-21-14 -> TASK-21-15 -> TASK-21-16`
  - `crates/jx2-screens/src/main.rs`: `TASK-21-10 -> TASK-21-17`
