# Evidence: `represent3.dll` Scene Ambient No-Op & Dark World Rendering Regression

- **Binary:** `z_unpacked.exe` (`C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`) — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Secondary Binary:** `represent3.dll` (`D:\Games\Volam\Client-2021-Offline-Original\represent3.dll`) — 1,379,840 bytes — SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`
- **Config / Logs:** `D:\Games\Volam\Client-2021-Offline-Original\config.ini` and `D:\Games\Volam\Client-2021-Offline-Original\logs\jx2-client.log` (session `2026-12-31T03:22:27Z..03:25:03Z`)
- **Date:** 2026-12-31
- **Confidence:** `observed` (PE disassembly + complete xref/caller scans of `z_unpacked.exe` and `represent3.dll` + Rust source & git history audit + live session log inspection); `derived` for the fix contract in `TASK-22-103`.
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  $dll = "D:\Games\Volam\Client-2021-Offline-Original\represent3.dll"
  objdump -d -M intel --start-address=0x00553640 --stop-address=0x00553690 $exe
  objdump -d -M intel --start-address=0x004e0890 --stop-address=0x004e090e $exe
  objdump -d -M intel --start-address=0x004dad60 --stop-address=0x004db110 $exe
  objdump -d -M intel --start-address=0x004de970 --stop-address=0x004dede0 $exe
  objdump -d -M intel --start-address=0x004db980 --stop-address=0x004dc2f0 $exe
  objdump -d -M intel --start-address=0x1002a710 --stop-address=0x1002a8c0 $dll
  objdump -d -M intel --start-address=0x10016f59 --stop-address=0x10016fa0 $dll
  objdump -d -M intel --start-address=0x10016cfc --stop-address=0x10016d26 $dll
  objdump -d -M intel --start-address=0x1001dcf0 --stop-address=0x1001de50 $dll
  objdump -d -M intel --start-address=0x100251c0 --stop-address=0x100251e0 $dll
  git show 1cba04a3
  ```
- **Used by:** `TASK-22-103`

---

## 1. `z_unpacked.exe` Ambient Computation Chain (and Its Two Consumers)

Although `z_unpacked.exe` computes a time-of-day `KAmbient` RGB color from `[TIMEAMBIENT]` / `.wor` INIs, **neither consumer in `z_unpacked.exe` affects rendered terrain or character pixel colors**:

1. **`KScenePlaceC::SetCurrentTime` (`0x004e0890`):**
   - Sole caller is `0x00553682`, which loads `[KSubWorldSet + 0x36d2d0]` (the client logic-tick counter incremented by `1` per `KCoreShell` logic step at `0x0041d065..0x0041d071`, **not** the `S2C 0x60` packet counter directly) and calls `SetCurrentTime(dwCurrentTime)`.
   - `0x004e0890` computes `game_minute = (dwCurrentTime / 100) % 1440` (`div 0x64`, `div 0x5a0` at `0x004e089c..0x004e08aa`) and stores it at `[KScenePlaceC + 0x7dbc0]`, then calls `0x004e1650` (`mov [this+0x54], edx` on `KScenePlaceC + 0x7db20`).
2. **`KAmbient::GetAmbient` (`0x004dadf0`) has exactly 2 callers** (verified by full `.text` `E8 rel32` xref scan of `z_unpacked.exe`):
   - **Caller A — `0x004de98c` (`KScenePlaceC` tick/Breathe):**
     - Calls `KAmbient::GetAmbient([this+0x7dbc0])` on `this + 0x7dbc4` (`0x004dadf0`), passes optional weather modifier via `vtable[+0x0c]` on `[this+0x7dbfc]`, and calls `0x004e0870` (`0x004de9c4`) -> `0x004e1690` (`0x004e0884`).
     - `0x004e1690` only executes `mov [ecx+0x59], edx; ret 4` — writing a 4-byte field on `KIpoTree` (`KScenePlaceC + 0x7db20 + 0x59`).
     - **Zero readers:** byte-pattern scans (`8b /r` loads with displacement `0x59`) across all `KIpoTree`/`KScenePlaceC` code ranges `0x004da000..0x004e2000`, `0x005de000..0x005e2000`, and `0x00614000..0x00616000` return **0 hits** for `[reg + 0x59]`.
   - **Caller B — `0x004deaf3` (`KScenePlaceC::Paint` at `0x004deab0`):**
     - At `0x004deaf3`, calls `KAmbient::GetAmbient` into `[ebp-0x0c]`, then invokes `g_pRepresent` (`ds:0xb806a8`, vtable `+0x8c` = `SetOption`) twice:
       ```asm
       4deaf8: mov [ebp-0xc], eax
       4deafb: push 0x0
       4deafd: push eax            ; ambient 0xAARRGGBB
       4deb01: push 0xc            ; option 12 (0x0c)
       ...   call [vtable+0x8c]    ; 0x004deb17
       4deb19: push 0x0
       4deb1b: push 0x1
       4deb1d: push 0xf            ; option 15 (0x0f), value 1
       ...   call [vtable+0x8c]    ; 0x004deb33
       ```
     - At end of `Paint` (`0x004decc3..0x004decd7`), resets option `0x0f` to `0` (`push 0; push 0; push 0xf; call [vtable+0x8c]`).
3. **All other `SetOption` (`vtable[+0x8c]`) call sites in `z_unpacked.exe`** (14 `8b 82/90 8c 00 00 00` + `ff d0..d7` sites scanned):
   - `SetOption(0x0c, ...)` is also called at `0x004db599` (`ClosePlace`, `arg2 = -1`, `arg3 = 0`), `0x004dbaf2` (`OpenPlace` `EpiColor == 1` branch, `arg2 = EpiColor`, `arg3 = 0`), and `0x004dbb1d` (`OpenPlace` else branch, `arg2 = -1`, `arg3 = 0`).
   - Other `SetOption` options used by the client are `0x07` (`0x004029a1`), `0x0d` (`0x004179f6`, `0x00419be6`), `0x0e` (`0x00417a33`, `0x006ffa4d`), and `0x11` (`0x00417a5c`) — **none of `0x0c`, `0x0e`, `0x0f` is implemented in `represent3.dll` (see §2.1)**.

---

## 2. `represent3.dll` Proofs That Scene Ambient Is Unapplied

### 2.1 `shell_t::SetOption` (`0x1002a710..0x1002a8b9`) Ignores `0x0c`, `0x0e`, and `0x0f`

Concrete `shell_t` singleton vtable at `0x1011d914`, slot `35` (`+0x8c`) = `0x1002a710`. Its entire dispatch (`0x1002a71f..0x1002a793`) is:

| Option ID (`[ebp+0x8]`) | Target VA | Effect | Reads arg2? |
| :--- | :---: | :--- | :---: |
| `0x06` (`6`) | `0x1002a798` | Updates `[this+0x44]` and viewport offset via `vtable[+0x60]` | Yes |
| `0x0d` (`13`) | `0x1002a7dc` | If `arg2 != 0`, calls `vtable[+0x08]` with `[arg2+0..8]` | Pointer |
| `0x64` (`100`) | `0x1002a81f` | Stores `arg2` to global `0x101485c8` | Yes |
| `0x3e8` (`1000`) | `0x1002a82d` | Stores `arg2` to global `0x10148298` (callback pointer) | Yes |
| `0x3e9` (`1001`) | `0x1002a83d` | Stores `arg2` to global `0x1014829c` | Yes |
| `0x7d0` (`2000`) | `0x1002a84e` | Stores `arg2` to global `0x10148610` (`light_enable`) | Yes |
| `0x7d1` (`2001`) | `0x1002a858` | Stores normalized `arg2` vector to `0x10148630..0x10148638` (`light_dir`) | Pointer |
| `0x7d2` (`2002`) | `0x1002a891` | Stores `arg2[0..2]` to `0x1014863c` (`light_min`) / `0x10148640` (`light_max`) | Pointer |
| **Anything else (including `0x0c` and `0x0f`)** | **`0x1002a8b4`** | **`xor eax, eax; mov esp, ebp; pop ebp; ret 0xc` — immediate return 0, zero state written.** | **No** |

Because `0x0c` falls straight through to `0x1002a8b4`, the `KAmbient` color passed from `KScenePlaceC::Paint` is **discarded in `represent3.dll`**. Similarly, `0x0f` (`arg2 = 1` during scene paint, `0` after) is a **no-op**.

### 2.2 Terrain, Ground Objects, and 3D Meshes Render at Unmodulated Brightness

| Subsystem | Disassembly VAs in `represent3.dll` | Observed Behavior |
| :--- | :--- | :--- |
| **`D3DRS_AMBIENT` (`0x8b`)** | Full `.text` `push 0x8b` scan (`0x10001000..0x10116200`) | Only 1 hit at `0x100a5d24` (inside statically linked D3DX9 effects parser, **0 hits** in `0x10001000..0x10040000` renderer code). |
| **Ground / region `AddLight`** | `z_unpacked.exe 0x005e01ce` (`vtable[+0x50]`) & `0x004de...` -> `represent3.dll` `shell_t` vtable `[29]` (`+0x74`) = `0x1006dd00` | `0x1006dd00` is `ret 0x14` (empty no-op; already recorded in `U-VFX-2`). |
| **World 2D sprites / ground tiles (`RU_T_IMAGE` batcher `0x101480cc`)** | State block `0x10016cfc..0x10016d1f`; vertex color write `0x10016f62..0x10016f8f`; vertex expansion `0x10017c0a..0x10017d3c` | `KScenePlaceRegionC::PrerenderGround` (`z_unpacked.exe 0x005df18d`) sets `bRenderStyle` byte `[item+0x1c] = 0x02` (`& 0x08 == 0`). At `0x10016f6c` (`test eax, 0x8` on `[item+0x1c]`), when clear it jumps to `0x10016f7c: mov [ebp-0x1f8], 0xffffffff`, stored to `[out+0x54]` at `0x10016f8f` and copied verbatim to all 4 vertices (`+0x0c` in each 24-byte `D3DVERTEX` at `0x10017c0d`, `0x10017c5f`, `0x10017d3c`). Texture stage 0 state (`0x10016cfc` `D3DTOP_MODULATE = 4`, `D3DTA_TEXTURE = 2`, `D3DTA_DIFFUSE = 0`) yields **`tex_color * 1.0`**. |
| **3D characters & NPC meshes (`0x101481fc` batcher)** | `model->color` (`+0x64`) default at `0x100251d3`; copy to draw item `[item+0x60]` at `0x1001d157..0x1001d15a`; shader lighting setup at `0x1001dcf0..0x1001dd60` and `0x1001e100..0x1001e170` | `0x100251d3` initializes `[model+0x64] = 0xffffffff`. Draw setup reads `[arg+0x60]` into `0x1002e390` (D3DXCOLOR from ARGB) and multiplies by `ambient_scale`: when `light_enable` (`0x10148610`) is `0` (default — shipped `config.ini` has no `light_enable` key, and `SetOption(0x7d0)` has **0 callers** in `z_unpacked.exe`), `ambient_scale = 0.5f` (`0x1011cc14`) and `diffuse_scale = 0.0f`. With D3D9 `MODULATE2X` (`* 2.0`) in the `.mtl` stage state, vertex lighting = **`1.0 * 1.0 = 1.0`** (`min oD0, r0, c0.x` at `0x101180d0`). |
| **Only per-model overrides on 3D meshes** | `0x1001f2dd..0x1001f336` (explicit `SetColor` tint when `arg2 != 0xffffffff`) and `0x1002866c..0x10028694` | Afterimage/fade builds `(alpha_u8 << 24) \| 0x00ffffff` (`or esi, 0xffffff` at `0x1002866f`), and status tints (`color_adjustment.ini`) multiply per-model RGB — neither comes from scene `TIMEAMBIENT`. |

**Conclusion:** In legacy JX2 2021 (`z.exe` + `represent3.dll`), terrain, ground scenery, characters, and monsters render with **unit (`[1.0, 1.0, 1.0]`) global ambient lighting at all hours of the day**. `[TIMEAMBIENT]` and `.wor [LIGHT]/[MAIN]` are parsed by `KAmbient` (`0x004da810`, `KScenePlaceC::OpenPlace` `0x004db980..0x004dc2ed`), but their output never reaches a live pixel modulation path.

---

## 3. Rust Regression Trace (`TASK-06-08-01` / Commit `1cba04a3`)

1. **Before `2026-12-27` (`1cba04a3`):** `WorldGpuRenderer::record_world` sampled `resolve_world_hour_of_day(inputs.sim.world.current_tick)` which added `TICKS_PER_GAME_DAY / 2` (`72,000`, half-day phase offset), keeping early session ticks around noon/daytime.
2. **Commit `1cba04a3` (`TASK-06-08-01`, `2026-12-27`):** Wired `GameSession::server_frame` (`S2C 0x60` `SyncFrame`) via `ScreenHost::world_server_frame` (`crates/jx2-screens/src/host/mod.rs:1486`) -> `world_renderer.set_server_frame(...)` (`crates/jx2-screens/src/main.rs:1010`) -> `WorldGpuRenderer::frame_environment` (`crates/jx2-screens/src/world_renderer/environment.rs:15-21`):
   ```rust
   let hour_of_day = match self.server_frame {
       Some(frame) => TimeAmbientTable::hour_of_day_from_server_frame(frame),
       None => resolve_world_hour_of_day(inputs.sim.world.current_tick),
   };
   ```
   `TimeAmbientTable::hour_of_day_from_server_frame(frame)` computes `((frame / 100) % 1440) as f32 / 60.0` **with no noon phase offset**:
   - `frame = 0..30,000` -> `game_minute = 0..300` -> `hour_of_day = 0.0..5.0` (**midnight to dawn**: ambient multiplies RGB by `[120/255, 150/255, 180/255] = [0.47, 0.59, 0.71]` up to `[150/255, 160/255, 190/255] = [0.59, 0.63, 0.75]`). At `18 TPS`, `30,000` server frames is the first **~28 minutes** after a server restart, and any server with arbitrary `SyncFrame` values landing in `17:00..07:00` (`game_minute >= 1020` or `< 420`) hits evening/midnight/dawn colors (`evening = 120/255 = 47%`, `dusk = 215/255 = 84%`, `midnight` blue-tinted `47%..71%`).
   - This sampled `ambient` is passed directly to `record_terrain` (`ambient_rgba` in `CameraUniform`, multiplied in `crates/jx2-render/src/shaders/terrain.wgsl:55` `tex_color.rgb * in.color.rgb * camera.ambient_rgba.rgb`) and to `entity_uniforms` -> `world_entity_lighting(ambient)` (`crates/jx2-screens/src/world_renderer/environment.rs:56,323-333`, returning `ambient_color = ambient`, `diffuse_color = 0.0`, multiplied in `skinned_mesh.wgsl` `tex_color.rgb * lighting * in.tint.rgb`), while UI (`jx2-ui`) is unaffected — producing the exact symptom: **in-game world visuals are ~30–53% darker and blue-tinted compared to the original client while UI looks normal**.
3. **Live session confirmation (`2026-12-31`):** `D:\Games\Volam\Client-2021-Offline-Original\logs\jx2-client.log` shows a live session on maps `116` and `310` (`subworld_id=116` at `03:22:43`, `subworld_id=310` at `03:24:01`) — both outdoor maps where the user compared against the original client.
4. **Bug-locking tests:**
   - `crates/jx2-screens/tests/world_gpu_composite_tests.rs:1793` `record_world_uses_server_frame_ambient_and_honors_indoor_wor` asserts `expected_midnight = [120/255, 150/255, 180/255, 1.0]` when `renderer.set_server_frame(Some(0))` and `[64/255, 128/255, 192/255, 1.0]` for an indoor `.wor`.
   - `crates/jx2-screens/src/world_renderer/tests.rs:65` `world_entity_lighting_matches_legacy_unlit_ambient_parity` asserts `world_entity_lighting(Some([0.4, 0.5, 0.6, 1.0]))` passes `0.4, 0.5, 0.6` into `ambient_color` (multiplying it into `world_entity_lighting` callers, though `frame_environment` will now always supply `[1.0, 1.0, 1.0, 1.0]`).

---

## 4. Ruled-Out Hypotheses (Double-Negation / Cross-Checks)

| Hypothesis | Verification & Verdict |
| :--- | :--- |
| **sRGB vs linear gamma mismatch (`UnormSrgb` decoding + linear output)** | **Ruled out.** `crates/jx2-render/src/context.rs` explicitly selects non-sRGB `Bgra8Unorm`/`Rgba8Unorm` (`:187-201`, headless `Rgba8Unorm` at `:280`); `TerrainTextureAtlas` (`atlas.rs:294`) and `EntityTextureCache` (`texture_cache.rs:111,223`) upload to `Rgba8Unorm`. Live log `jx2-client.log:3` confirms `texture_format=Rgba8Unorm` on AMD Vulkan. |
| **Status tint (`color_adjustment.ini`) darkening all entities** | **Ruled out.** `ColorAdjustmentTable::None` = `[256/256, 256/256, 256/256] = [1.0, 1.0, 1.0]` (`aux_configs.rs:347,367`), and `resolve_entity_status_tint_with_table` only applies non-None tints during active status states; it does not affect terrain. |
| **3D directional light Z-sign (`light_dir`)** | **Already fixed in `TASK-22-93`** (`environment.rs:62` passes `[-0.35, 0.45, -0.82, 0.0]`) and `world_entity_lighting` sets `diffuse_color = [0,0,0,1]` (`light_enable == 0` parity). Entities are darkened solely by `ambient_color` receiving the sub-1.0 `TIMEAMBIENT` multiplier. |
| **Terrain vertex tint `in.color` non-white** | **Ruled out.** `TerrainBatchBuilder::build_visible_quads` passes `white_tint = [1.0, 1.0, 1.0, 1.0]` to every tile and ground/buildin object quad (`terrain.rs:379,441,499`). |
