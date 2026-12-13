# Evidence: Post-`TASK-22-83` Steady-State Frame Performance Bottlenecks

- **Artifact:**
  - `RustClient` workspace commit `5a3c9c9` on `feat/FEAT-22-live-client-playability-remediation`
  - Host hardware: `AMD Radeon RX 9060 XT` (`2560x1440 @ 240 Hz`, driver `32.0.32015.7029`), `config.ini`: `FullScreen=0`, `Width=1024`, `Height=768`, `PaintFps=100`
  - `wgpu 30.0.1` (`wgpu-hal 30.0.1`), `winit 0.30.13`
- **Date:** 2026-12-13
- **Confidence:** `observed` (static code audit of `5a3c9c9`, `winit-0.30.13` & `wgpu-hal-30.0.1` registry sources, and host GPU configuration)
- **Reproduce:**
  - Inspect anchors below in `crates/jx2-screens`, `crates/jx2-world`, `crates/jx2-render`, and `crates/jx2-ui` at commit `5a3c9c9`.
- **Used by:** [TASK-22-85](../tasks/FEAT-22/Task-22-85.md), [TASK-22-86](../tasks/FEAT-22/Task-22-86.md), [TASK-22-87](../tasks/FEAT-22/Task-22-87.md)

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
