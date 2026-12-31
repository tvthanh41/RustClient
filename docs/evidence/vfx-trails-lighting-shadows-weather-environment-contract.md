# Evidence: Combat VFX, Trails, Lighting, Shadows, Weather & Environment Rendering Contract (`R-15A`)

- **Date:** `2026-12-16`
- **Sources:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`19,681,280` bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`), `D:\Games\Volam\Client-2021-Offline-Original\represent3.dll` (`1,379,840` bytes, SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`), `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` (`settings.pak`, `settings_c.pak`, `shiina.pak`, `update_c.pak`, `image.pak`), RustClient workspace @ `3586bfb` (`feat/FEAT-23-full-legacy-parity`)
- **Confidence:** `observed` (disassembly of `z_unpacked.exe` and `represent3.dll`, PAK hash/size inspection, Rust workspace source audit); `derived` for task boundary assignments
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  $dll = "D:\Games\Volam\Client-2021-Offline-Original\represent3.dll"
  objdump -d -M intel --start-address=0x100130b0 --stop-address=0x100131f2 $dll
  objdump -d -M intel --start-address=0x10021912 --stop-address=0x1002198b $dll
  objdump -d -M intel --start-address=0x10024a80 --stop-address=0x10024b80 $dll
  objdump -d -M intel --start-address=0x1006dd00 --stop-address=0x1006dd20 $dll
  objdump -d -M intel --start-address=0x004e0890 --stop-address=0x004e0900 $exe
  objdump -d -M intel --start-address=0x004dadf0 --stop-address=0x004daf00 $exe
  objdump -d -M intel --start-address=0x005e3f84 --stop-address=0x005e4b50 $exe
  objdump -d -M intel --start-address=0x006d76f5 --stop-address=0x006d7902 $exe
  ```
- **Used by:** `R-15A`, `TASK-06-08-01`, `TASK-06-08-02`, `TASK-06-08-03`, `TASK-06-08-04`, `TASK-07-10-01`, `TASK-07-10-02`, `TASK-07-10-03`, `TASK-07-10-04`, `TASK-07-10-05`

---

## 1. Resolved Unknowns

| Unknown | Status | Resolution |
| :--- | :---: | :--- |
| **`U-GAP-6` (VFX/environment slice)** | **Resolved** | All 10 VFX/trails/lighting/shadows/weather/day-night/environment claims validated against `z_unpacked.exe`, `represent3.dll`, `data/*.pak`, and workspace @ `3586bfb`. Non-legacy claims (petals/fog weather, terrain/sprite dynamic point lights, `.3e` multi-particle physics & Type-6 `.mtl`, and 5/7 post-FX items) are refuted. Cosmetics/DDS/3D-UI-preview slice remains owned by `R-15B`. |
| **`U-VFX-2`** | **Resolved** | `represent3.dll` concrete `shell_t` singleton `0x10148680` (vtable `0x1011d914`), slot `[29]` / `+0x74` (`AddLight`) resolves to `0x1006dd00`, an **empty no-op stub (`ret 0x14`)**. `represent3.dll` has **0** `IDirect3DDevice9::SetLight`/`LightEnable` calls in `0x10001000..0x10040000`. Legacy JX2 2021 has no dynamic missile point lights on terrain, sprites, or meshes; RustClient's existing 3D mesh `PointLights` already exceeds legacy parity. |
| **`U-22-AMBIENT-1`** | **Resolved** | `z_unpacked.exe 0x4e0890` (`KScenePlaceC::SetCurrentTime`) -> `0x4dadf0` (`KAmbient::GetAmbient`) computes `game_minute = (dwCurrentTime / 100) % 1440` (stored at `KScenePlaceC+0x7dbc0`, matching `100 * 1440 = 144,000 == TICKS_PER_GAME_DAY`), driven by `S2C 0x60` (`SyncFrame`) -> `GameSession::server_frame`. |

---

## 2. Claim Validation Summary

| Claim | Verdict | Key Evidence Anchors |
| :--- | :---: | :--- |
| 1 — `BladeTrail` flat cyan, per-vertex alpha dropped, untextured/lit, per-frame VB/IB alloc, hardcoded `75.0` tip | **Confirmed** | `entity_pipeline.rs:2114-2140, 2626-2675`, `world_renderer.rs:1633-1707`; `represent3.dll` `blade_t` (`0x10021912..0x1002198b`, `0x10024a80..0x10024b80`, `blade_screen_blend` `0x10148608`, `blade_smooth_quality` `0x1014860c`) |
| 2 — `BladeBinaryFile` / `resolve_blade_*` orphaned | **Partially Confirmed** | 0 prod callers for `BladeBinaryFile::parse`, `resolve_blade_ani_path`, `resolve_blade_mtl_path`, `SkillResourceEntry::{blade_ani, blade_mtl}` (`skill_def.rs:249-251`); `resolve_blade_path` has 1 prod caller (`world_renderer.rs:1693`). **Critical offset defect:** `represent3.dll 0x100130b0..0x100131f2` reads `num_frames` at `+0x08` and `data_offset` at `+0x0c`, NOT `+0x1c` as in `fx.rs:695`. |
| 3 — `DecorateModelInfo.ini` & `DecorateEffectInfo.ini` unwired | **Confirmed** | `NpcResRegistry::decorate_models` (`\settings\npcres\DecorateModelInfo.ini`, `0x7b1e53d4`, 2,199 B `settings/shiina.pak`, loader `0x4732e7`) 0 prod readers; `\settings\npcres\DecorateEffectInfo.ini` (`0xfddb46aa`, 255 KB `settings.pak` / 304 KB `update_c.pak` / 388 KB `shiina.pak`) 0 hits in `crates/`. |
| 4 — Shadows fallback to radial blob & ignore rotation/type | **Confirmed** | 5 `\settings\npcres\shadow_{s,m,l,xl,long}.ini` (`settings/shiina.pak` hashes below) + `\image\player\Texture\Shadow.png` (`0x5952fa62`, 4,005 B PNG in `image.pak` & `shiina.pak`); `ensure_shadow_texture` (`world_renderer.rs:1776-1780`) `.tga`-only -> 100% radial fallback; `shadow_config_for` (`npcres.rs:751`) bypassed. |
| 5 — Weather only white rain, ignores snow/life/flare | **Partially Confirmed** | `append_weather_particles` (`world_renderer.rs:2019-2064`) renders up to 256 white rain streaks only, ignoring `life_time_min`/`life_time_max`/`flare_time` and snow. **Refuted:** petals & fog weather classes do not exist in `z_unpacked.exe`/`represent3.dll`; `\settings\weather\weather.ini` is absent from all shipped 2021 PAKs. |
| 6 — Day/Night `set_hour_from_tick` jump & no server sync | **Partially Confirmed** | `WorldMapScene::set_hour_from_tick` (`scene.rs:643-649`) still has tick `0->1` noon->midnight jump (0 callers); live `resolve_world_hour_of_day` (`world_renderer.rs:2068-2072`) already fixed jump (`+TICKS_PER_GAME_DAY/2`) but reads local `current_tick` instead of `GameSession::server_frame`. `U-22-AMBIENT-1` resolved (`0x4e0890`). |
| 7 — `PointLights` missing on terrain/sprites; ignores `dynamic_light`/`light_switch` | **Partially Confirmed** | **Refuted:** terrain/sprite point lights are non-legacy (`U-VFX-2`: `AddLight` `0x1006dd00` is a no-op `ret 0x14`, 0 `SetLight`/`LightEnable` in renderer). **Confirmed gap:** `RenderConfig::dynamic_light` (`config.rs:72`, `context.rs:20`) & `OptionsScreen::light_switch` (`options.rs:347`) have 0 renderer readers; gate existing 3D `PointLights` (`world_renderer.rs:611-613`). |
| 8 — `AfterimageTrail` strips `ghost.material` & samples first `.3e` emitter only | **Confirmed** | `world_renderer.rs:1800-2017`; `ghost.material = None` (`:1841`) drops `material.subsets.len()` & subset blend info despite `push_subset_draws:2577-2578` forcing `AlphaBlend`; missile blur (`:1859-1948`) samples only first `.3e` emitter `.spr` or radial blob. |
| 9 — `.3e` lacks multi-particle physics & Type-6 `.mtl` | **Refuted** | Existing `represent3.dll` disassembly (`skill-animation-and-3e-sfx-rendering.md`, `skill-missile-spawn-collision-and-3e-parity.md`) + `.mtl` xref check: `.3e` only defines `emitter_type 1..=6`; Track 1 is Y-rotation, Track 3 is 3D scale (`D3DXMatrixScaling`), Track 4 is step visibility, Track 5 is rotation pivot for types `1, 2`; Type-6 uses `+0x44` `.SPR` exclusively (0 `.mtl` loads). Catalog misread stale field names in `fx.rs:38-55`. Action: rename track fields in `fx.rs` only. |
| 10 — Environment post-FX absent | **Partially Confirmed** | **Confirmed (2):** `\settings\color_adjustment.ini` (`0x915953a5`, 145 B, loader `0x4044af`) is NPC status-effect RGB tinting (not post-process grading); `KUiLoading` (RTTI `0x8fdcd8`, `0x6d76f5..0x6d7902`) is real map-transition loading overlay. **Refuted (5/7 as non-legacy):** water reflections/animation, skybox/clouds, distance fog, camera rotation/smooth zoom, mesh LOD. |

---

## 3. Detailed Findings by Claim

### 3.1 Claim 1 — `BladeTrail` Rendering Contract (`represent3.dll`)

- **Rust defects (`entity_pipeline.rs:2114-2140, 2626-2675`, `world_renderer.rs:1633-1707`):**
  - Drops `tv.color` per-vertex RGBA fade.
  - Allocates fresh vertex/index buffers every frame.
  - Hardcodes `tint_color: [0.4, 0.85, 1.0, 0.85]`, `effective_tex_key: None`, and `unlit: false`.
  - Uses a hardcoded `75.0` tip offset along the socket X-axis.
- **Legacy `represent3.dll` contract:**
  - `blade_t` draw/update at `0x10021912..0x1002198b` and `0x10024a80..0x10024b80`; globals `blade_screen_blend` at `0x10148608` and `blade_smooth_quality` at `0x1014860c`.
  - Render states: **unlit** (`D3DRS_LIGHTING = 0`), **double-sided** (`D3DRS_CULLMODE = 1` `D3DCULL_NONE`), `D3DRS_ZWRITEENABLE = 0`, `D3DRS_ALPHABLENDENABLE = 1`.
  - Texture: loaded via `BladeMtl` from `\image\effect\blade\mtl\`.
  - Per-vertex RGBA alpha fade preserved along the ribbon.
  - Blend mode: when `blade_screen_blend != 0`, Screen blend (`SRC = ONE (2)`, `DST = INVSRCCOLOR (4)`); otherwise standard alpha blend (`SRC = SRCALPHA (5)`, `DST = INVSRCALPHA (6)`).

### 3.2 Claim 2 — `BladeBinaryFile` & `resolve_blade_*` Orphans + Header Offset Bug

- **Orphan status:** `BladeBinaryFile::parse` (`fx.rs:682-744`), `resolve_blade_ani_path`, `resolve_blade_mtl_path` (`fx.rs:604-618`), and `SkillResourceEntry::{blade_ani, blade_mtl}` (`skill_def.rs:249-251`) have **0 production callers**. `resolve_blade_path` has 1 production caller at `world_renderer.rs:1693`.
- **Binary header offset defect (`represent3.dll 0x100130b0..0x100131f2`, `blade_media_t::load`):**
  - Magic `0x78965434` at `+0x00`.
  - `num_frames` is at **`+0x08`** (NOT `+0x1c` as parsed in `fx.rs:695`).
  - `data_offset` is at **`+0x0c`**.
  - Frame records start at `data_offset`, stride **`0x94` (148 bytes)**:
    - `+0x00`: `u32` frame time/flag
    - `+0x28..+0x34`: `tip: [f32; 3]`
    - `+0x34..+0x40`: `base: [f32; 3]`

### 3.3 Claim 3 — `DecorateModelInfo.ini` & `DecorateEffectInfo.ini`

- **`DecorateModelInfo.ini`:** `\settings\npcres\DecorateModelInfo.ini` (`0x7b1e53d4`, 2,199 B in `settings/shiina.pak`, legacy loader `0x4732e7`). `NpcResRegistry::decorate_models` (`npcres.rs:490-564`) has **0 production readers**.
- **`DecorateEffectInfo.ini`:** `\settings\npcres\DecorateEffectInfo.ini` (`0xfddb46aa`) is present at 255 KB in `settings.pak`, 304 KB in `update_c.pak`, and 388 KB in `shiina.pak`, and is loaded by `z_unpacked.exe`. It has **0 hits** in `crates/`.
- **Schema (both INIs):**
  - `Trans`: 9 floats — `scale xyz`, `rot xyz` (units of 180°), `translate xyz`.
  - `SoltName`: bone/socket name.
  - `MeshName` / `MtlName` / `AniName` (model decoration) or `EffectName=*.3e` (effect decoration).

### 3.4 Claim 4 — Shadows (`shadow_{s,m,l,xl,long}.ini` & `Shadow.png`)

- **Shipped INIs (`settings/shiina.pak`):**
  - `\settings\npcres\shadow_s.ini` (`0xb400f0ec`)
  - `\settings\npcres\shadow_m.ini` (`0xa0d22472`)
  - `\settings\npcres\shadow_l.ini` (`0xa730458b`)
  - `\settings\npcres\shadow_xl.ini` (`0x88333276`)
  - `\settings\npcres\shadow_long.ini` (`0xcdcb6a56`)
  - All 5 specify `[Board]` `Type=1`, `Size=25/50/100/150/80`, `Rotation=0.0`, `Color=150,0,0,0`, `FileName0=\image\player\Texture\Shadow.png`.
- **Texture asset:** `\image\player\Texture\Shadow.png` (`0x5952fa62`, 4,005 B PNG) is present in both `image.pak` and `shiina.pak`.
- **Rust defects (`world_renderer.rs:1709-1798`, `npcres.rs:383-390`):**
  - `ensure_shadow_texture` (`world_renderer.rs:1776-1780`) decodes `.tga` only, so 100% of real shadow configs fall back to the procedural 32×32 radial blob.
  - `ShadowConfig::rotation` and `shadow_type` are ignored.
  - `NpcResRegistry::shadow_config_for` (`npcres.rs:751`) is bypassed by duplicate parsing in `world_renderer.rs`.

### 3.5 Claim 5 — Weather Classes & `flare_time` Lightning

- **Rust defects (`world_renderer.rs:2019-2064`):** `append_weather_particles` renders up to 256 white rain streaks only, ignoring `life_time_min`, `life_time_max`, `flare_time`, and snow.
- **Legacy RE correction (`z_unpacked.exe`):**
  - Exactly **2 weather classes** exist:
    1. `KWeatherRain` (`0x5e3f84`): keys `Weather%.3d`, `LifeTimeMin`, `LifeTimeMax`, `ParticleNum`, `DownSpeed`, `WindSpeed`, `FlareTime`, `LenRate`, `RainSound`, `FlareSound1..3`.
    2. Snow (`0x5e4ade`): keys `Weather%3d`, `LifeTime`, `ParticleNum`, `DownSpeed`, `WindSpeed`.
  - **Petals and fog weather classes do NOT exist** in `z_unpacked.exe` or `represent3.dll`.
  - `\settings\weather\weather.ini` is absent from all shipped 2021 PAKs (`0` hits across all PAKs, RE Rule 8 double-negation).

### 3.6 Claim 6 — Day/Night Sync & `U-22-AMBIENT-1`

- **Rust defects:**
  - `WorldMapScene::set_hour_from_tick` (`scene.rs:643-649`) has the tick `0 -> 1` noon-to-midnight jump bug (0 callers).
  - Live `resolve_world_hour_of_day` (`world_renderer.rs:2068-2072`) already fixed the jump via `+TICKS_PER_GAME_DAY / 2`, but still reads local `current_tick` instead of server time.
- **`U-22-AMBIENT-1` resolution (`z_unpacked.exe`):**
  - `0x4e0890` (`KScenePlaceC::SetCurrentTime`) -> `0x4dadf0` (`KAmbient::GetAmbient`) computes `game_minute = (dwCurrentTime / 100) % 1440` and stores it at `KScenePlaceC+0x7dbc0`.
  - Matches `100 * 1440 = 144,000 == TICKS_PER_GAME_DAY`, driven by `S2C 0x60` (`SyncFrame`) -> `GameSession::server_frame`.
  - Indoor maps must honor `WorFile::is_indoor` / `ambient_color`.

### 3.7 Claim 7 — `PointLights` & `U-VFX-2` Resolution

- **`U-VFX-2` resolution (`represent3.dll`):**
  - Concrete `shell_t` singleton at `0x10148680`, vtable at `0x1011d914`, slot `[29]` / `+0x74` (`AddLight`) points to `0x1006dd00`.
  - `0x1006dd00` is an empty no-op stub (`ret 0x14`).
  - `represent3.dll` contains **0** `IDirect3DDevice9::SetLight`/`LightEnable` calls across `0x10001000..0x10040000`.
- **Verdict on terrain/sprite point lights:** **Refuted as legacy parity defect.** Legacy JX2 2021 has no dynamic missile point lights on terrain, sprites, or meshes; RustClient's existing 3D mesh `PointLights` already exceeds legacy parity. Do NOT add point lights to `terrain.wgsl` (`:6-59`) or `sprite.wgsl`.
- **Confirmed wiring gap:** `RenderConfig::dynamic_light` (`config.rs:72`, `context.rs:20`) and `OptionsScreen::light_switch` (`options.rs:347`) have 0 renderer readers. Gate the existing 3D `PointLights` (`world_renderer.rs:611-613`) on `dynamic_light && light_switch`.

### 3.8 Claim 8 — `AfterimageTrail` Material & Missile Blur

- **Entity afterimages (`world_renderer.rs:1800-2017`):**
  - `ghost.material = None` (`:1841`) unnecessarily strips `material`, dropping `material.subsets.len()` slot count and per-subset blend info, even though `push_subset_draws` (`:2577-2578`) already forces `AlphaBlend`.
  - Fix: preserve `ghost.material` while keeping `AlphaBlend` override.
- **Missile afterimage blur (`world_renderer.rs:1859-1948`):**
  - Currently samples only the first `.3e` emitter's `.spr` or falls back to a radial blob; needs multi-emitter `.3e` sampling.

### 3.9 Claim 9 — `.3e` VFX Track Semantics & Type-6 Texture (Refuted)

- **Existing `represent3.dll` disassembly** (`skill-animation-and-3e-sfx-rendering.md`, `skill-missile-spawn-collision-and-3e-parity.md`) plus the `.mtl` xref check confirm:
  - `.3e` only defines `emitter_type 1..=6`; there is **no** multi-particle physics simulation (velocity/gravity/lifetime/emission).
  - Track 1 IS Y-rotation; Track 3 IS 3D scale (`D3DXMatrixScaling`); Track 4 IS step visibility; Track 5 IS rotation pivot for emitter types `1, 2`.
  - Type-6 uses `+0x44` `.SPR` exclusively (`0` `.mtl` loads in Type-6).
  - Catalog claim misread stale field names in `fx.rs:38-55` (`scale_values` / `velocity_values` / `alpha_values`).
- **Action:** Rename misleading track field names in `fx.rs:38-55` only; do not invent particle physics or Type-6 `.mtl` binding.

### 3.10 Claim 10 — Environment Post-FX Audit (Partially Confirmed)

#### Confirmed in Legacy (2 items)

1. **`\settings\color_adjustment.ini`** (`0x915953a5`, 145 B in `settings/settings_c/shiina.pak`, loader `0x4044af`):
   - **NPC status-effect RGB tinting**, NOT post-process color grading.
   - Values (divided by `256.0`):
     - `None = 256,256,256`
     - `Palsy = 0,128,0`
     - `Fetter = 128,128,0`
     - `Poison = 0,128,0`
     - `MoveSlow = 0,0,128`
     - `AttackSlow = 128,0,128`
     - `OverLap = 128,128,128`
2. **`KUiLoading` map-transition overlay** (RTTI `0x8fdcd8`, `z_unpacked.exe 0x6d76f5..0x6d7902`):
   - Controls: `Main`/`Time`, `MapFrame`, `TxtLoading`, `TxtLoadingTip` (`_TipTxtCount` / `_TipTxt%d`), `Processing` (`Color` / `Increase` / rect).

#### Refuted as Non-Legacy in JX2 2021 (5 of 7 items; 0 RTTI / 0 renderer calls)

1. **Water reflections / animation:** Refuted; legacy uses static ground tiles only.
2. **Skybox / cloud layer:** Refuted; 0 hits across `z_unpacked.exe` and `represent3.dll`.
3. **Distance fog:** Refuted; `D3DRS_FOGENABLE = TRUE` has 0 hits in `represent3.dll` renderer `0x10001000..0x10040000` (only dead D3DX9 stub `0x100a496f`).
4. **Camera rotation & smooth zoom:** Refuted; `Zoom([[in]])`/`Zoom([[out]])` at `0x64f780`/`0x64f8bc` are discrete step commands on a fixed isometric projection.
5. **Mesh LOD:** Refuted; 0 hits. Texture mipmaps/anisotropy are already handled in `TASK-22-83`.

---

## 4. Output Tasks & Ownership

| Task | Feature | Scope | Dependencies |
| :--- | :--- | :--- | :--- |
| [`TASK-06-08-01`](../tasks/FEAT-06/Task-06-08-01.md) | `FEAT-06` | S2C 0x60 server-frame day/night sync (`0x4e0890`) & `WorldMapScene::set_hour_from_tick` fix (`U-22-AMBIENT-1`) | `TASK-15-33-01` |
| [`TASK-06-08-02`](../tasks/FEAT-06/Task-06-08-02.md) | `FEAT-06` | Gate 3D mesh `PointLights` on `RenderConfig::dynamic_light && OptionsRuntimeToggles::light_switch` (`U-VFX-2`) | `TASK-15-33-01`, `TASK-06-08-01` |
| [`TASK-06-08-03`](../tasks/FEAT-06/Task-06-08-03.md) | `FEAT-06` | `WeatherTable` & `WorldGpuRenderer` `KWeatherRain` (`LifeTimeMin/Max`, `LenRate`, `FlareTime` flash) & `KWeatherSnow` | `TASK-06-08-02` |
| [`TASK-06-08-04`](../tasks/FEAT-06/Task-06-08-04.md) | `FEAT-06` | `KUiLoading` map-transition loading overlay state in `ScreenHost` (`0x6d76f5..0x6d7902`) | `TASK-06-08-01` |
| [`TASK-07-10-01`](../tasks/FEAT-07/Task-07-10-01.md) | `FEAT-07` | `BladeBinaryFile::parse` `+0x08`/`+0x0c` header offset fix (`0x100130b0..0x100131f2`) & `.3e` `EffectKeyTracks` field renames (`rotation_y_*`/`scale_xyz_*`/`visibility_*`/`rotation_pivot_*`) | None |
| [`TASK-07-10-02`](../tasks/FEAT-07/Task-07-10-02.md) | `FEAT-07` | `BladeTrail` persistent growable vertex buffer, `blade_trail.wgsl` unlit double-sided alpha/screen-blend pipelines, `BladeMtl` texture loading & `.blade` frame sampling | `TASK-07-10-01` |
| [`TASK-07-10-03`](../tasks/FEAT-07/Task-07-10-03.md) | `FEAT-07` | `DecorateEffectInfo.ini` (`0xfddb46aa`) parser & `DecorateModelInfo`/`DecorateEffectInfo` socket-attachment transforms and render seams | `TASK-07-10-02` |
| [`TASK-07-10-04`](../tasks/FEAT-07/Task-07-10-04.md) | `FEAT-07` | Runtime `decode_png` for `Shadow.png` (`.png`/`.tga`/`.spr`) & unified `NpcResRegistry::shadow_config_for` → `EntityShadowDescriptor` (`ShadowConfig` rotation/type) | `TASK-07-10-03` |
| [`TASK-07-10-05`](../tasks/FEAT-07/Task-07-10-05.md) | `FEAT-07` | `color_adjustment.ini` (`0x915953a5`, `/ 256.0`) status RGB tinting & `AfterimageTrail` `ghost.material` preservation / multi-emitter `.3e` blur parity | `TASK-07-10-04` |

- **Out of scope:** Cosmetics / DDS `.spr` / 3D UI preview widgets (`R-15B`), weather/thunder audio (`R-16B`), `OptionsScreen` toggle persistence (`R-04` / `R-18B`).

---

## Addendum (2026-12-31)

Subsequent binary xref and `represent3.dll` disassembly disproved the assumption in §1 (`U-22-AMBIENT-1`), §2 (Claim 6), and §3.6 above that the `S2C 0x60` / `SetCurrentTime` -> `KAmbient::GetAmbient` color drives live terrain or character brightness:

1. `KAmbient::GetAmbient` (`z_unpacked.exe 0x004dadf0`) reaches the renderer **only** via `g_pRepresent->SetOption(0x0c, ambient, 0)` (`0x004deb11` in `KScenePlaceC::Paint`) and an unread field write `[KIpoTree + 0x59]` (`0x004de9c4 -> 0x004e0870 -> 0x004e1690`).
2. In `represent3.dll`, `shell_t::SetOption` (`0x1002a710`, vtable `0x1011d914 [+0x8c]`) handles only options `0x06, 0x0d, 0x64, 0x3e8, 0x3e9, 0x7d0, 0x7d1, 0x7d2`; **`0x0c` and `0x0f` fall straight through to `0x1002a8b4` (`xor eax, eax; ret 0xc`, a complete no-op)**.
3. Terrain/ground sprites (`represent3.dll 0x10016f62..0x10016f8f`) use vertex diffuse `0xFFFFFFFF` when `(bRenderStyle & 0x08) == 0` (and `PrerenderGround` sets `bRenderStyle = 0x02`), and 3D meshes default `[model+0x64]` to `0xFFFFFFFF` (`0x100251d3`), which with `light_enable == 0` and `MODULATE2X` yields unit (`1.0`) lighting. `D3DRS_AMBIENT` is never set by `represent3.dll` renderer code.
4. Consequently, commit `1cba04a3` (`TASK-06-08-01`) darkened in-game world visuals (`~30–53%` during midnight/evening/dawn `server_frame` windows) by wiring `S2C 0x60` `server_frame` into `TimeAmbientTable::sample_ambient_color` — a non-legacy behavior. Full proof and remediation live in [represent3-ambient-option-noop-and-dark-world-regression.md](represent3-ambient-option-noop-and-dark-world-regression.md) and [TASK-22-103](../tasks/FEAT-22/Task-22-103.md).
