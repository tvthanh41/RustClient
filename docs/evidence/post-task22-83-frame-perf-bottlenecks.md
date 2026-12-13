# Evidence: Post-`TASK-22-83` Steady-State Frame Performance Bottlenecks

- **Artifact:**
  - `RustClient` workspace commit `5a3c9c9` on `feat/FEAT-22-live-client-playability-remediation`
  - Host hardware: `AMD Radeon RX 9060 XT` (`2560x1440 @ 240 Hz`, driver `32.0.32015.7029`), `config.ini`: `FullScreen=0`, `Width=1024`, `Height=768`, `PaintFps=100`
  - `wgpu 30.0.1` (`wgpu-hal 30.0.1`), `winit 0.30.13`
- **Date:** 2026-12-13
- **Confidence:** `observed` (static code audit of `5a3c9c9`, `winit-0.30.13` & `wgpu-hal-30.0.1` registry sources, and host GPU configuration)
- **Reproduce:**
  - Inspect anchors below in `crates/jx2-screens`, `crates/jx2-world`, `crates/jx2-render`, and `crates/jx2-ui` at commit `5a3c9c9`.
- **Used by:** [TASK-22-85](../tasks/FEAT-22/Task-22-85.md), [TASK-22-86A](../tasks/FEAT-22/Task-22-86A.md), [TASK-22-86B](../tasks/FEAT-22/Task-22-86B.md), [TASK-22-86C](../tasks/FEAT-22/Task-22-86C.md), [TASK-22-87A](../tasks/FEAT-22/Task-22-87A.md), [TASK-22-87B](../tasks/FEAT-22/Task-22-87B.md)

---

## §1. Why `TASK-22-74..83` Delivered Negligible Live FPS Improvement

| Tasks | What They Changed | Steady-State Frame-Time Impact |
| :--- | :--- | :--- |
| `TASK-22-74` | `FramePacer` (`PaintFps=100`, `10 ms` interval) | Caps idle GPU/CPU busy-spin; does **not** speed up slow frames |
| `TASK-22-75` | Removed `256 MiB` terrain `cpu_pixels` shadow buffer | Saves RAM only; `0 ms` steady-state frame time |
| `TASK-22-76` | Async terrain tile PAK decode worker (`2 ms` upload budget) | Eliminates map-entry / region-cross hitches; `0 ms` steady-state |
| `TASK-22-77` | Compact bone storage buffer (`~2.5 KiB` vs `12 KiB`/mesh) | Saves PCIe bandwidth only (`<0.05 ms`/frame on RX 9060 XT) |
| `TASK-22-78` | LRU & map-transition cache eviction | Bounds long-session VRAM/RAM; `0 ms` steady-state |
| `TASK-22-79` | Scratch `Vec` reuse & Type-6 `.3e` morph slab | Saves minor scratch allocs (`<0.1 ms`/frame outside Type-6 morphs) |
| `TASK-22-80..83` | Alpha-test threshold, opaque/transparent split, ClampToEdge, entity `.tga` mipmaps | Pure graphics parity; `TASK-22-83` **added** synchronous CPU mipmap generation on first-seen entity `.tga` textures |

*(Note: verified `winit 0.30.13` uses `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION` on Windows, and `wgpu-hal 30.0.1` DX12 exposes `PresentMode::Mailbox` via `Present(0, 0)`. However, `GraphicsContext::new_windowed` never logs the selected adapter, backend, or `PresentMode`.)*

---

## §2. Verified Remaining Hot-Path Bottlenecks (HEAD `5a3c9c9`)

| ID | Bottleneck | Exact Code Anchors (`5a3c9c9`) | Impact | Task |
| :--- | :--- | :--- | :--- | :--- |
| **B-1** | **Unbudgeted synchronous entity texture/mipmap & model loads on main thread:** `record_world` synchronously reads `.tga` diffuse + opacity from PAK and builds full CPU mipmap chains (`upload_rgba8_with_mips`) for every unseen entity texture in one frame. `reconcile_active_entities_slice` synchronously parses `.mesh`/`.mtl`/`.ani` for **all** active entities (including offscreen — frustum culling only runs later in `collect_scene_reconciled:973`) with zero per-frame budget. | `crates/jx2-screens/src/world_renderer.rs:446-514`; `crates/jx2-render/src/entity_pipeline.rs:2737-2840`; `crates/jx2-world/src/render_bridge.rs:474-798` | Multi-10ms frame spikes when entering crowded areas or when new players/NPCs enter AoI | TASK-22-87 |
| **B-2** | **Per-frame CPU skeletal pose & entity allocation storm:** `Model3D::evaluate_pose` allocates **4 heap `Vec`s** (`states`, `resolved`, `bone_palette`, `socket_matrices`) per mesh part per frame (up to 6 parts = 24 `Vec`s per visible player/frame). `WorldState::active_entities` allocates a fresh `HashSet` + `Vec` + sorts every frame. `reconcile_active_entities_slice` allocates `VisualRequestKey::from_entity` (`display_type.to_string()`) + `PlayerEquipmentNote` for every active entity every frame. `collect_scene_reconciled` allocates a brand-new `RenderFrame` (`SceneQueue`, `overlays`, `combat_feedback`, `local_statuses`, `missiles`, `skill_effects`), clones `subset_texture_hashes` (`Vec`) per mesh part, and runs `build_overhead_with_offset` for **all** active entities without viewport frustum culling. | `crates/jx2-render/src/model.rs:263-381`; `crates/jx2-world/src/world.rs:1479-1493`; `crates/jx2-world/src/render_bridge.rs:120-154, 474-520, 893-1124`; `crates/jx2-render/src/scene_queue.rs:512-541`; `crates/jx2-world/src/nameplate.rs:175-270` | High steady-state CPU time and allocator pressure scaling with total AoI entity count (even offscreen) | TASK-22-86 |
| **B-3** | **Per-frame UI text vertex allocs, redundant HUD mutations & minimap PAK scan:** `build_text_vertices` allocates a fresh `Vec<GpuTextVertex>` for every `DrawItem::Text` every frame (all HUD labels + all overhead lines). `ScreenHost::draw_list` linearly scans all PAK archives (`pak.contains_hash`) and calls `canvas_size(hash)` for the minimap JPG every frame. `sync_minimap_widgets` and `sync_role_status_hud` unconditionally `format!` + `w.props.insert(...)` every frame even when coordinates/HP/MP/stamina/exp are unchanged. | `crates/jx2-render/src/text/renderer.rs:101-108`; `crates/jx2-ui/src/render/renderer.rs:497-508`; `crates/jx2-screens/src/host.rs:11161-11184, 11377-11393`; `crates/jx2-screens/src/minimap.rs:76-101`; `crates/jx2-screens/src/host/role_status_hud.rs:206-228` | Unnecessary per-frame CPU overhead and heap churn on every HUD + overhead text item | TASK-22-86 |
| **B-4** | **Render-pass draw-call state churn & missing frame-stage telemetry:** `EntityRenderPipeline::record_scene_queues` iterates `prepared_draws_scratch` 5 times across `PHASES`, performs a `HashMap` lookup (`self.model_bind_groups[&(...)]`) per subset inside the render pass, and rebinds VB/IB per part without state-sorting opaque subsets. `FramePacer::poll_redraw` anchors `next = now + interval` (post-frame relative drift). `GraphicsContext::new_windowed` and `main.rs` log **zero** adapter/backend/`PresentMode` or per-stage frame timings (`tick_ms`, `draw_list_ms`, `world_gpu_ms`, `ui_gpu_ms`, `present_ms`), making live bottlenecks unobservable in `jx2-client.log`. | `crates/jx2-render/src/entity_pipeline.rs:2124-2225`; `crates/jx2-screens/src/frame_pacing.rs:38-52`; `crates/jx2-render/src/context.rs:120-196`; `crates/jx2-screens/src/main.rs:583-763` | High draw-call/driver overhead in crowded scenes; cadence drift; blind profiling | TASK-22-85, TASK-22-87 |

## Addendum (2026-12-13)

This supersedes the timing conclusions in §1 and the scope and impact claims in §2. B-1 through B-4 identify work visible in source. The cited artifacts contain no controlled before/after FPS, stage timings, allocation counts or GPU timestamps. The claims of negligible gains, zero cost, sub-millisecond savings, multi-tens-of-milliseconds spikes and eliminated hitches remain unverified.

### Baseline and measurements

- **Observed** — Source revision `5a3c9c93459ea4d51ead8bd88cf1b9656030ac9f`. Reproduce with `git log --oneline 19d2ad7..5a3c9c9` and `git diff 5a3c9c9 57525fb -- crates`. The ten changes match the subjects in §1. The 2 ms terrain upload budget is configured in `jx2-screens/src/main.rs` during window initialization. A budget cannot guarantee a frame time. In `jx2-render/src/entity_pipeline.rs:292–328`, each uploaded palette matrix takes 64 bytes. The 2.5 KiB example assumes 40 matrices. Actual counts vary by mesh.
- **Observed** — `D:\Games\Volam\Client-2021-Offline-Original\config.ini`, 459 bytes, SHA-256 `f56aafbafbb85c948e4903658b08308833e79590f04efd8eeec46634c59393ab`, lines 2–5 match the header. `Get-CimInstance Win32_VideoController | Select-Object Name, DriverVersion, CurrentHorizontalResolution, CurrentVerticalResolution, CurrentRefreshRate` confirms the listed RX 9060 XT display and driver alongside other adapters. This inventory cannot identify the adapter selected by the client.
- **Observed** — Local, ignored `Cargo.lock`, 88,575 bytes, SHA-256 `9eb15b0a4c22292ba618c1529ae3dea3096ca334344501f31d31edbedab6a1d1`, lines 3056, 3147 and 3451 match the dependency versions above. Check file identities with `Get-FileHash -Algorithm SHA256`. Under Cargo registry sources, `winit-0.30.13/src/platform_impl/windows/event_loop.rs:637–652` attempts high-resolution timer creation and handles failure. `wgpu-hal-30.0.1/src/dx12/{adapter.rs:1316,mod.rs:1832–1841}` advertises Mailbox and maps it to sync interval 0 and default flags. Neither establishes the live backend, mode or wakeup precision.
- **U-1** — [TASK-22-85](../tasks/FEAT-22/Task-22-85.md) owns the instrumentation baseline. [TASK-22-86](../tasks/FEAT-22/Task-22-86.md) and [TASK-22-87](../tasks/FEAT-22/Task-22-87.md) own matched comparisons for their changes. Separate cold asset arrival from warmed frames and report the scene, build, resolution, cap, adapter, sample sizes and measured deltas.

### Pacing and telemetry (B-4)

- **Observed** — `jx2-screens/Cargo.toml` declares the `jx2-client` binary. `main.rs:189–268,752–791` reads the cap, initializes the window, polls from `about_to_wait` and already logs configured size and FPS. `jx2-render/src/context.rs:120–196,422–428` requests Mailbox when supported, otherwise AutoVsync. The windowed path lacks an application log of adapter, capabilities and configured mode. AutoVsync is a preference, so logging that value alone cannot identify the resolved backend mode.
- **Observed** — `jx2-screens/src/frame_pacing.rs:11–52` sets the next deadline at **poll time** plus the interval on a due timer or pending discrete input. The active pacer has no separate idle cap. Zero is uncapped and positive values clamp to 15–360. `tests/frame_pacing_tests.rs` requires an early discrete wake to rebase the deadline and cursor movement to coalesce. **Derived** — At 100 FPS a timer due at 10 ms polled at 12 ms schedules 22 ms. Repeated lateness shifts phase. This does not imply a full render duration is added to every interval.
- **Observed** — `jx2-screens/src/main.rs:583–738` handles redraw separately. It calls `tick_with`, constructs lists and syncs the atlas before acquiring a surface texture. Preview draws and single-list recording take different paths. CPU elapsed time around command recording, submission and presentation includes any blocking and cannot measure GPU execution or displayed FPS. See `diagnostics.rs:114–157,204–259` for the default INFO filter, log path override and buffered output.

### Asset loading and draw order (B-1, B-4)

- **Observed** — `jx2-screens/src/host.rs:10961–10984` → `jx2-app/src/game_session.rs:6421–6428` → `jx2-world/src/tick.rs:257–277` reconciles visuals before offset-aware viewport culling (`render_bridge.rs:461–798,968–980`). Hidden models, matching visuals, clip switches and retry limits can avoid a rebuild. The loaders reuse parsed assets (`visual_resources.rs:439–490,616–660`). Player clip switches can still read animations (`player_visual.rs:353–407`). Network duration preparation is a separate path (`tick.rs:185`, `render_bridge.rs:1483–1550`).
- **Observed** — `jx2-screens/src/world_renderer.rs:446–514` attempts scene mesh hashes absent from both the texture cache and missing set. Successful diffuse decodes can include an opacity mask and CPU mip generation (`jx2-render/src/entity_pipeline.rs:2737–2878`). Neither visual reconciliation nor that texture loop sets a per-frame quota. A single visual can require multiple files.
- **Observed** — `entity_pipeline.rs:1779–1803,1855–1903,2065–2228` merges ordered queues and filters prepared draws five times inside one render pass. Pipeline, group 0 and sprite buffers already have reuse checks. Skinned draws rebind vertex/index buffers and look up group 1 per subset with a dynamic model offset. Missing views have a fallback key (lines 1259–1273, 2330–2336, 2642–2674). **Derived** — With `LessEqual` and sprites without depth writes (lines 1003–1063), sorting all opaque draws by material can change overlapping pixels.

### Allocation and UI scope (B-2, B-3)

- **Observed** — `jx2-render/src/model.rs:263–382,437–445` uses four vectors on the animated skeletal path. Empty vectors need no heap storage. The bind path returns identity palettes and local socket matrices. Six parts therefore do not establish 24 allocations. `jx2-world/src/visual_transform.rs:75–150` and `jx2-render/src/scene_queue.rs:497–567` reuse precomputed poses for some parts, move poses into scene items and clone `Vec<Option<u32>>` subset hashes.
- **Observed** — `jx2-world/src/world.rs:1479–1493` deduplicates active region members and sorts by `dw_id` per call. `render_bridge.rs:114–154,474–520` checks model visibility first. Only non-player keys own `display_type`. `PlayerEquipmentNote` is a copyable count and flag (`player_visual.rs:104–142`). Collection constructs fresh outputs and requests overheads outside the model frustum check (`render_bridge.rs:893–1124`). `nameplate.rs:175–212` separately evaluates overhead visibility and projects position with offset and stature.
- **Observed** — `jx2-ui/src/render/renderer.rs:446–509,572–585,670–672` skips missing fonts and empty scissors. For eligible text it converts the free function's temporary `Vec<GpuTextVertex>` into `Vec<UiVertex>` even on layout hits. Heap storage depends on emitted vertices (`jx2-render/src/text/renderer.rs:101–110`).
- **Observed** — `jx2-screens/src/host.rs:11376–11399` resolves the radar hash, short-circuits the archive search on the first hit and then calls `canvas_size`. `jx2-ui/src/render/sprites.rs:143–165,236–241` already caches hits and misses. Repeated lookup does not establish repeated JPG decoding. Matching screens synchronize during `tick_with` (`host.rs:11161–11175`), with conditional coordinates and time handling in `minimap.rs:76–101` and repeated role updates in `host/role_status_hud.rs:206–228`.

### Source checks

Paths above are relative to `crates/` or the named module's source directory. Reproduce at the pinned revision with these searches.

```powershell
git grep -n -E 'poll_redraw|note_input_event|RedrawRequested|about_to_wait|log_startup|select_present_mode' 5a3c9c9 -- crates/jx2-screens crates/jx2-render
git grep -n -E 'collect_render_frame|render_snapshot_with_offsets|reconcile_active_entities_slice|prepare_entity_durations|switch_player_visual_action_inner|upload_rgba8_with_mips|missing_textures|PHASES|LessEqual|subset.model_offset|effective_tex_key' 5a3c9c9 -- 'crates/*/src/*.rs'
git grep -n -E 'evaluate_pose\(|default_bind_pose\(|subset_texture_hashes|active_entities\(|from_equipment\(|build_overhead_with_offset\(|build_text_vertices\(|text_vertices\(|minimap_jpg_hash\(|canvas_size\(|sync_minimap_widgets\(|sync_role_status_hud\(' 5a3c9c9 -- 'crates/*/src/*.rs'
```

## Addendum (2026-12-13) — Source line corrections, overlooked allocations, and task split

- **Pacing & telemetry (`jx2-screens/src/main.rs`, `diagnostics.rs`):** `RedrawRequested` ends at line `733` (`734–738` is the `_ =>` arm). Line `627` runs `active.update_f3_paperdoll()` (which invokes `RolePreviewRenderer::render_to_view` with its own `queue.submit` when F3 is open). The `LoginPreview` branch (`629–673`) performs 3 internal `queue.submit` calls (`renderer.draw(&bg)`, `render_to_view`, `renderer.draw(&fg)`) with no standalone submit in `main.rs`. `log_startup` (`766–790`) logs raw `config.ini` values *before* CLI `--windowed`/`--resolution` overrides (`179–185`) and OS physical surface sizing. `BufferedLogWriter` is at `diagnostics.rs:48–112` (wired in `init_diagnostics` at `244–250`).
- **Overlooked allocations & loading/dispatch seams:**
  - `Model3D::evaluate_pose` (`jx2-render/src/model.rs:341–345`) allocates a redundant `resolved: Vec<Option<[[f32; 4]; 4]>>` alongside `states: Vec<BoneAnimState>`, which already holds `BoneAnimState::Resolved(...)`.
  - `WorldMapRuntime::minimap_jpg_hash` (`jx2-screens/src/world_map_runtime.rs:278–288`) allocates a `Vec<u8>` on every call.
  - `WorldRenderBridge::reconcile_active_entities_slice` has two additional callers in `render_bridge.rs`: `collect_scene_inner` (`872–890`, which already receives `camera` and `reconciler`) and `advance_visuals` (`802–806`, which has no camera). Furthermore, `jx2-world/tests/render_bridge_cache_tests.rs:937, 961, 988` asserts that player animation-only clip switches do **not** increment `load_attempts_total()`.
  - `WorldGpuRenderer::record_world` (`jx2-screens/src/world_renderer.rs:451–455`) only chains `mesh_item.texture_hash` when `subset_texture_hashes.is_empty()`, whereas `entity_pipeline.rs:2329–2335` falls back per slot on `None` or out-of-range material indices.
- **Task split & `U-1` ownership:** Original `TASK-22-86` was split into `TASK-22-86A` (pose scratch/pool + `Arc<[Option<u32>]>` subset hashes in `jx2-render`), `TASK-22-86B` (frame/key/borrowed-key reuse + conservative overhead culling), and `TASK-22-86C` (UI text vertex sink, cached radar metadata, and diff-guarded HUD sync). Original `TASK-22-87` was split into `TASK-22-87A` (B-1 budgeted visual & texture loading) and `TASK-22-87B` (B-4 `EntityRenderPipeline::record_scene_queues` phase partitioning and bind reuse). Under `U-1`, `TASK-22-86C`, `TASK-22-87A`, and `TASK-22-87B` own the matched post-change comparisons against the `TASK-22-85` baseline.

### `U-1` Instrumentation Baseline (`TASK-22-85`, 2026-12-13)

- **Observed** — Windowed release run (`jx2-client 0.1.0 (release)`, `--windowed --resolution 1024x768`, `JX2_CLIENT_DIR=D:\Games\Volam\Client-2021-Offline-Original`, `PaintFps=100`, login screen idle, clean `CloseMainWindow` exit flushing `BufferedLogWriter`).
- **Graphics config (1 event):** `adapter_name=AMD Radeon RX 9060 XT`, `backend=Vulkan`, `device_type=DiscreteGpu`, `driver=AMD proprietary driver`, `driver_info=26.10.1 (LLPC)`, `supported_present_modes=[Immediate, Fifo, FifoRelaxed]`, `configured_present_mode=AutoVsync`, `surface=1024x768`, `texture_format=Rgba8Unorm`, `paint_fps=100`.
- **Cold window (5.01 s, `Normal`, `n=500`, `skipped_acquisitions=0`):** `fps=99.82`, `tick=0.001 ms`, `draw_list=0.025 ms`, `atlas_sync=0.021 ms`, `surface_acquire=0.278 ms`, `paperdoll=0.000 ms`, `world_record=0.000 ms`, `ui_record=0.024 ms`, `preview_render=0.000 ms`, `submit=0.081 ms`, `present=0.119 ms`, `total_mean=0.555 ms`, `total_p95=0.658 ms`, `total_max=13.770 ms`.
- **Warm window (5.01 s, `Normal`, `n=501`, `skipped_acquisitions=0`):** `fps=100.03`, `tick=0.001 ms`, `draw_list=0.025 ms`, `atlas_sync=0.000 ms`, `surface_acquire=0.262 ms`, `paperdoll=0.000 ms`, `world_record=0.000 ms`, `ui_record=0.023 ms`, `preview_render=0.000 ms`, `submit=0.077 ms`, `present=0.097 ms`, `total_mean=0.492 ms`, `total_p95=0.601 ms`, `total_max=1.089 ms`.

### `U-1` Post-`TASK-22-86` Matched Comparison (`TASK-22-86C`, 2026-12-13)

- **Observed** — Matched windowed release run (`jx2-client 0.1.0 (release)`, `--windowed --resolution 1024x768`, `JX2_CLIENT_DIR=D:\Games\Volam\Client-2021-Offline-Original`, `PaintFps=100`, login screen idle, clean `CloseMainWindow` exit flushing `BufferedLogWriter`) after `TASK-22-86A`/`B`/`C`.
- **Graphics config (1 event):** `adapter_name=AMD Radeon RX 9060 XT`, `backend=Vulkan`, `device_type=DiscreteGpu`, `driver=AMD proprietary driver`, `driver_info=26.10.1 (LLPC)`, `supported_present_modes=[Immediate, Fifo, FifoRelaxed]`, `configured_present_mode=AutoVsync`, `surface=1024x768`, `texture_format=Rgba8Unorm`, `paint_fps=100` (identical to baseline).
- **Cold window (5.00 s, `Normal`, `n=498`, `skipped_acquisitions=0`):** `fps=99.58`, `tick=0.001 ms`, `draw_list=0.027 ms`, `atlas_sync=0.026 ms`, `surface_acquire=0.260 ms`, `paperdoll=0.000 ms`, `world_record=0.000 ms`, `ui_record=0.020 ms`, `preview_render=0.000 ms`, `submit=0.081 ms`, `present=0.110 ms`, `total_mean=0.532 ms`, `total_p95=0.630 ms`, `total_max=21.534 ms`.
- **Warm window (5.01 s, `Normal`, `n=501`, `skipped_acquisitions=0`):** `fps=100.00`, `tick=0.001 ms`, `draw_list=0.025 ms`, `atlas_sync=0.000 ms`, `surface_acquire=0.260 ms`, `paperdoll=0.000 ms`, `world_record=0.000 ms`, `ui_record=0.020 ms`, `preview_render=0.000 ms`, `submit=0.078 ms`, `present=0.094 ms`, `total_mean=0.486 ms`, `total_p95=0.630 ms`, `total_max=1.048 ms`.
- **Warm-window delta vs `TASK-22-85` baseline:** `ui_record` `0.023 ms -> 0.020 ms` (`-0.003 ms`, `-13.0%`), `total_mean` `0.492 ms -> 0.486 ms` (`-0.006 ms`), `total_max` `1.089 ms -> 1.048 ms` (`-0.041 ms`).
- **Allocation & reuse verification (warmed frames):**
  - Zero per-part pose buffer allocations after warmup (`TASK-22-86A`/`B` `PoseEvalScratch` + `pose_pool`, verified by `snapshot_reuses_independent_poses_and_resets_events`).
  - Zero temporary `Vec<GpuTextVertex>` allocations in `UiRenderer` (`emit_text_vertices` streams directly into `scratch_vertices`, `git grep -n 'build_text_vertices' crates/jx2-ui/` = 0 hits, verified by `ui_text_appends_without_temporary_vertices`).
  - Zero per-frame `minimap_jpg_hash` `Vec<u8>` allocations or `pak_source` radar `canvas_size` scans on unchanged maps (`cached_minimap_jpg_hash` + `cached_radar_meta`, verified by `radar_metadata_follows_map_changes`), and zero `RawValue::Text(Arc<str>)` re-allocations on unchanged HUD ticks (`unchanged_hud_skips_writes_and_reopen_refreshes`).
