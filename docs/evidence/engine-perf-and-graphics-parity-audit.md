# Evidence: Engine Performance & Graphics Parity Audit (Post-TASK-22-73C)

- **Binary / Artifact:**
  - `RustClient` workspace commit `abd3ee2` on `feat/FEAT-22-live-client-playability-remediation`
  - `represent3.dll` (`D:\Games\Volam\Client-2021-Offline-Original\represent3.dll`, `1,379,840` bytes, SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`)
  - `z_unpacked.exe` (`C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`, `19,681,280` bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`)
  - Live log `D:\Games\Volam\Client-2021-Offline-Original\logs\jx2-client.log` (`23,487` bytes, `release`, `1024x768`, `paint_fps=100`)
- **Date:** 2026-12-12 (audited and cleaned 2026-12-13)
- **Confidence:** observed (`objdump` disassembly, live log timestamps, static Rust codebase inspection at `abd3ee2`)
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x10004510 --stop-address=0x10004640 D:\Games\Volam\Client-2021-Offline-Original\represent3.dll`
  - `objdump -d -M intel --start-address=0x10002720 --stop-address=0x10002790 D:\Games\Volam\Client-2021-Offline-Original\represent3.dll`
  - `objdump -d -M intel --start-address=0x0045d680 --stop-address=0x0045d770 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
- **Used by:** TASK-22-74 through TASK-22-83, R-15A, TASK-06-08-01..04, TASK-07-10-01..05

---

## §1. Legacy Binary Ground Truth (Verified Only)

### §1.1 `represent3.dll` Default 3D D3D9 Render States (`0x1000451f..0x10004629`)
Disassembly of `IDirect3DDevice9::SetRenderState` (`vtable+0xe4`):
- `0x1000451f`: `D3DRS_CULLMODE (0x16) = 3` (`D3DCULL_CCW`)
- `0x10004540`: `D3DRS_ALPHATESTENABLE (0x0f) = 0`
- `0x10004561`: `D3DRS_ALPHAREF (0x18) = 0x00` (full scan across `represent3.dll` shows only this single direct literal `SetRenderState(0x18, imm)` call at `0x00`, plus the dynamic render-state block applier at `0x10002720..0x1000276a`, and `0` literal `0x80`/0.5 calls)
- `0x10004582`: `D3DRS_ALPHAFUNC (0x19) = 8` (`D3DCMP_ALWAYS`)
- `0x100045a3`: `D3DRS_ZENABLE (0x07) = 1` (`D3DZB_TRUE`)
- `0x100045c4`: `D3DRS_ZFUNC (0x17) = 4` (`D3DCMP_LESSEQUAL`)
- `0x100045e5`: `D3DRS_ZWRITEENABLE (0x0e) = 1`
- `0x10004606`: `D3DRS_ALPHABLENDENABLE (0x1b) = 0`
- `0x10004627`: `D3DRS_SCISSORTESTENABLE (0xab) = 1`

Dynamic render-state block applier loop at `0x10002720..0x1000276a`. Cross-reference [`3d-skinning-material-and-player-equip-sync.md`](3d-skinning-material-and-player-equip-sync.md) §3: `.mtl` `flags` are skipped (`0x1000f97a`), and `84.7%` (`3,855 / 4,550`) of solid player `.mtl` subsets have bit `0x0004` set.

### §1.2 `z_unpacked.exe` Loop & Dynamic Point Light Push
- **18 TPS Fixed Loop:** `KCoreShell::Breathe` (`0x0041cf80..0x0041d0df`, cross-ref [`live-world-render-and-tick-seam.md`](live-world-render-and-tick-seam.md) §2.1) enforces `18 TPS` with `0–2` catch-up ticks.
- **Dynamic Point Lights (`U-VFX-2`):** `KMissleRes` (`0x0045d68f..0x0045d761`) checks `res[+0x1e4] > 0` (`LightRadius`) and `[missile+0x108] == 1`, pushes `(x, y, z=0, LightColor [+0x1e8], LightRadius [+0x1e4])`, and calls `g_pRepresent->vtable[+0x74]`. `represent3.dll vtable[+0x74]` remains un-disassembled (`U-VFX-2` unresolved).

*(Correction note 2026-12-13: an earlier draft misattributed `z_unpacked.exe 0x00623040..0x006230c7` to `KScenePlaceC` Y-depth interleaving and player-occlusion translucency. Disassembly confirms `0x00623040..0x006230c7` is DawnUi's top-level paint wrapper `RepresentBegin -> Wnd_RenderWindows -> DrawCursor -> RepresentEnd`; see [`live-world-render-and-tick-seam.md`](live-world-render-and-tick-seam.md) §1.1.)*

---

## §2. Verified Live Log Profiling Data
- **Map 208 Initial Entry Hitch:** `04:11:32.043455Z` → `04:11:32.129228Z` = **`85.8 ms`** main-thread stall for `uploaded=332` terrain tiles.
- **Region-Crossing Synchronous Upload Spikes (Map 208):** `uploaded=30` (`04:11:34.389Z`), `32` (`04:11:34.773Z`), `29` (`04:11:41.119Z`), `22` (`04:13:41.612Z`), `11` (`04:13:42.437Z`), `36` (`04:15:23.888Z`), `21` (`04:15:39.056Z`), `7` (`04:15:41.224Z`), `9` (`04:15:50.164Z`), `14` (`04:16:03.274Z`).
- **Missing/Fallback VFX Warnings:** `texture fallback ... why=".3e missing or parse failed"` (`0x70c93f55`, `0x66f1d8bb`).

---

## §3. Verified Remaining Performance Bottlenecks (Post-`TASK-22-73C`)

| ID | Issue | Anchors (HEAD `abd3ee2`) | Task |
| :--- | :--- | :--- | :--- |
| **P-1** | Unbounded `PresentMode::Mailbox` busy-spin: `about_to_wait` sets `WaitUntil` and unconditionally calls `request_redraw()`, ignoring `AppConfig.paint_fps` (`0` = Uncapped, non-zero clamped `[15, 360]`) | `crates/jx2-screens/src/main.rs` (`ScreenApp::about_to_wait`, `window_event`, `log_startup`); `crates/jx2-app/src/config.rs` (`paint_fps`) | TASK-22-74 |
| **P-2** | Permanent `256 MiB` (`8192×8192×4`) `TerrainTextureAtlas::cpu_pixels` shadow buffer (0 production readers; zeroed on `clear()`) + per-tile `ext_buf` heap allocation | `crates/jx2-render/src/atlas.rs` (`TerrainTextureAtlas::new`, `upload_tile`, `clear`) | TASK-22-75 |
| **P-3** | Blocking main-thread terrain tile PAK decode & unbounded single-frame GPU upload (`85.8 ms` Map 208 entry hitch + region spikes) | `crates/jx2-render/src/scene.rs` (`sync_region_textures_to_atlas`); `crates/jx2-screens/src/world_renderer.rs` (`record_world` `uploaded_map_generation`) | TASK-22-76 |
| **P-4** | Fixed `12,288`-byte (`192 × 64`) `BonePaletteUniform` copy per skinned mesh draw (static unskinned meshes already use shared identity slot 0) | `crates/jx2-render/src/entity_pipeline.rs` (`DynamicUniformSlab`, `BonePaletteUniform::from_pose`, `render_models_inner`, `record_scene_queues`, `prepare_trail_draw`); `skinned_mesh.wgsl` | TASK-22-77 |
| **P-5** | Unbounded `EntityTextureCache::textures`, `EntityRenderPipeline::{model_bind_groups, sprite_bind_groups}`, and `WorldGpuRenderer` VFX caches (`map_changed` never prunes VFX/entity caches). *(Non-issue: `UiSpriteAtlas` overflow is already rebuilt in production by `ActiveWindow::sync_sprite_atlas` at `main.rs:364-383`.)* | `crates/jx2-render/src/entity_pipeline.rs` (`EntityTextureCache`, `EntityRenderPipeline`); `crates/jx2-screens/src/world_renderer.rs` (`WorldGpuRenderer`, `clear_map_cache`, `record_world`) | TASK-22-78 |
| **P-6** | Per-frame `MeshFile::clone()` + `invalidate_id()` GPU VB/IB churn for morph Type-6 `.3e` meshes, full `chat_view()`/`buyer_stall_view()`/`party_hud_members()` clones in `ScreenHost::draw_list`, and per-frame scratch `Vec`/`HashMap`/`HashSet` allocs. *(Non-issue: `TimeAmbientTable::default()` is a 28-byte `Copy` stack struct.)* | `crates/jx2-screens/src/world_renderer.rs` (`evaluate_type6_mesh`); `crates/jx2-render/src/entity_pipeline.rs` (`record_scene_queues`, `build_subset_draws`); `crates/jx2-world/src/render_bridge.rs`; `crates/jx2-ui/src/render/renderer.rs` (`record_draw`, `build_batches`); `crates/jx2-screens/src/host.rs` (`draw_list`) | TASK-22-79 |

---

## §4. Verified Remaining Graphics Parity Issues (Post-`TASK-22-73C`)

| ID | Glitch | Anchors (HEAD `abd3ee2`) | Task |
| :--- | :--- | :--- | :--- |
| **G-1** | Hardcoded `0.5` alpha-test discard in `skinned_mesh.wgsl:128` & `sprite.wgsl:61` (vs `represent3.dll 0x10004561` `ALPHAREF=0x00`, never `0x80`/0.5), plus unguarded `normalize(world_norm_vec.xyz)` producing `NaN` on zero normals. *(`.mtl` `ALPHABLEND` intentionally omitted per `TASK-22-32B`.)* | `crates/jx2-render/src/shaders/skinned_mesh.wgsl` (`vs_main`, `fs_alpha_test`); `crates/jx2-render/src/shaders/sprite.wgsl` (`fs_alpha_test`) | TASK-22-80 |
| **G-2** | `sprite.wgsl:44` hardcodes `clip_position.z = 0.0` in the shared `Depth24Plus` pass (preventing closer 3D meshes from depth-occluding behind-entity 2D VFX sprites), and `record_scene_queues` does not separate opaque vs transparent draws within `SceneLayer::WorldEntity` | `crates/jx2-render/src/shaders/sprite.wgsl` (`vs_main`); `crates/jx2-render/src/entity_pipeline.rs` (`GpuSpriteVertex`, `record_scene_queues`); `crates/jx2-screens/src/world_renderer.rs` | TASK-22-81 |
| **G-3** | Shared `AddressMode::Repeat` + `FilterMode::Linear` sampler in `EntityTextureCache` used for `.spr`/`.3e` `[0, 1]` VFX quads, causing opposite-edge bilinear wrap bleeding | `crates/jx2-render/src/entity_pipeline.rs` (`EntityTextureCache`, `model_bind_groups`, `ensure_sprite_bind_group`); `crates/jx2-screens/src/world_renderer.rs` (`decode_cached_spr_frame`) | TASK-22-82 |
| **G-4** | Zero mipmaps (`mip_level_count: 1`, `mipmap_filter: Nearest`) on 3D entity `.tga` textures in `EntityTextureCache`. *(`TerrainTextureAtlas` excluded: default zoom `6000` is `1.111×` magnification; unaligned `ShelfAtlasPacker` would bleed seams and add `+80 MiB` VRAM.)* | `crates/jx2-render/src/entity_pipeline.rs` (`EntityTextureCache`); `crates/jx2-screens/src/world_renderer.rs` (entity `.tga` upload) | TASK-22-83 |

---

## §5. Recorded Unknowns & Rejected Claims (Blocked Pending RE)

- **`U-22-CULL-1`:** Real PAK `.mesh` triangle winding under D3D9 LH NDC (`FrontFace::Cw` vs `Ccw` — note `FrontFace::Ccw` + `Face::Back` equals `D3DCULL_CW`, opposite `represent3.dll`'s `D3DCULL_CCW`) and single-sided cape/cloth backface visibility. Blocks opaque backface culling.
- **`U-22-INTERLEAVE-1`:** `KScenePlaceC::Paint` / `KIpotTree` `BuildinObjectRef` Y-depth interleaving and whether player-occlusion translucency exists in `z_unpacked.exe`. Blocks building/entity interleaving.
- **`U-VFX-2`:** `represent3.dll vtable[+0x74]` (`AddLight`) target shader (`terrain.wgsl` vs `skinned_mesh.wgsl`), radius units, attenuation curve, and color channel packing. Blocks dynamic missile point lights.
- **`U-22-AMBIENT-1`:** `z_unpacked.exe` `KScenePlaceC` `[TIMEAMBIENT]` hour source. Blocks live time-of-day ambient wiring.
- **Rejected — embedded DDS `.spr` decoding:** `is_dds_spr()` (`bNewSpr`) headers hold only `SprDdsFrameMeta` pointers to external `"%s.%d.dds"` files (`SprFile::parse` sets `raw_frames_data: Vec::new()`); `0` DDS `.spr` files exist in the 684-`.3e` PAK corpus or client directory.
