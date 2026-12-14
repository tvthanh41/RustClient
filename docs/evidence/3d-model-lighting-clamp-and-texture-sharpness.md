# Evidence: 3D Character Model Lighting Clamp and Entity Texture Sharpness

- **Binary:** `D:\Games\Volam\Client-2021-Offline-Original\represent3.dll` — 1,379,840 bytes — SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`
- **Date:** 2026-12-14
- **Confidence:** observed (`represent3.dll` disassembly + embedded `vs.1.1` shader + Rust source + pixel-level screenshot measurement)
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x1001dcf0 --stop-address=0x1001de60 represent3.dll`
  - `objdump -d -M intel --start-address=0x100044f0 --stop-address=0x10004830 represent3.dll`
  - `objdump -d -M intel --start-address=0x1000f5a0 --stop-address=0x1000f6e0 represent3.dll`
  - `objdump -s -j .rdata --start-address=0x10117a90 --stop-address=0x10118180 represent3.dll`
- **Used by:** TASK-22-90

## 1. Legacy 3D Skinned Mesh Lighting (`represent3.dll`)

The legacy Direct3D 9 renderer compiles embedded `vs.1.1` skinned-mesh vertex shaders stored in `.rdata` (`0x10117a90..0x1011817f`, referenced via table at `0x1013a008`).

### 1.1 Shader Constant Layout and Lighting Clamp (`0x10117a90..0x101180e0`)

| Register | Purpose | Source |
| :--- | :--- | :--- |
| `c0` | `{1.0, 0.0, 0.0, 765.01}` | `.rdata` shader header comments |
| `c1..c4` | View-projection matrix | `0x10117a90` |
| `c5` | Directional light direction (`light_dir`) | `0x1001de35` (`SetVertexShaderConstantF(5, ...)`) |
| `c6` | Ambient light term | `0x1001ddb4` (`SetVertexShaderConstantF(6, ...)`) |
| `c7` | Diffuse light term | `0x1001dde0` (`SetVertexShaderConstantF(7, ...)`) |

Verbatim `vs.1.1` lighting instructions at `.rdata` `0x10118010..0x101180e0`:

```asm
dp3 r1, r5, c5       ; normal dot light
max r1, r1, c0.y     ; max(N.L, 0.0)
mul r0, r1, c7       ; Multiply with diffuse
add r0, r0, c6       ; Add in ambient
min oD0, r0, c0.x    ; clamp if > 1
```

Key invariant: `min oD0, r0, c0.x` **hard-clamps the vertex lighting output to `<= 1.0`** before texture modulation.

### 1.2 Runtime `light_enable` / `light_min` / `light_max` Setup (`0x1001dcf0..0x1001de4b`)

Configuration keys parsed at `0x10001a70..0x10001be5`:
- `light_enable` (`0x1011787c` → global `0x10148610`)
- `light_dir` (`0x10117924` → global `0x10148630..0x10148638`)
- `light_min` (`0x10117930` → global `0x1014863c`)
- `light_max` (`0x1011793c` → global `0x10148640`)

At mesh draw setup (`0x1001dcf0..0x1001dd30`):
- When `light_enable == 0`: `ambient_scale = 0.5f` (`0x1011cc14`), `diffuse_scale = 0.0f` (`fldz`). With D3D9 `MODULATE2X` (`* 2.0`), effective lighting is `1.0 * ambient_color` (zero directional blowout).
- When `light_enable != 0`: `ambient_scale = light_min * 0.5` (`0x1011c9d0`), `diffuse_scale = (light_max - light_min) * 0.5`. Therefore `ambient + diffuse * max(N·L, 0)` spans `[light_min, light_max]` (not `light_min + light_max`), and is still clamped to `<= 1.0` in `vs.1.1`.

## 2. Rust Unclamped Over-Bright Lighting Defect

| Location | Current Code | Effective Peak Multiplier | Defect |
| :--- | :--- | :--- | :--- |
| `crates/jx2-render/src/shaders/skinned_mesh.wgsl` (`fs_main`, `fs_alpha_test`) | `let lighting = scene.ambient_color.rgb + scene.diffuse_color.rgb * n_dot_l;` | Unclamped (`> 1.0`) | Missing `min(lighting, vec3<f32>(1.0))` clamp from `represent3.dll` `0x101180d0`. |
| `crates/jx2-render/src/entity_pipeline.rs` (`SkinnedSceneUniforms::default`) | `ambient_color: [0.6, 0.6, 0.6, 1.0]`, `diffuse_color: [0.8, 0.8, 0.8, 1.0]` | **`1.40x`** (`0.60 + 0.80`) | Default scene lighting exceeds `1.0` when callers rely on `SkinnedSceneUniforms::default()`. |
| `crates/jx2-screens/src/role_preview.rs` (`RolePreviewRenderer::render_to_view`) | `ambient_color: [0.65, 0.65, 0.65, 1.0]`, `diffuse_color: [0.7, 0.7, 0.7, 1.0]` | **`1.35x`** (`0.65 + 0.70`) | Front-facing skin/face/white-outfit texels (`>= 0.74`) clip to `#FFFFFF`. |
| `crates/jx2-screens/src/world_renderer.rs` (`WorldGpuRenderer::record_world`) | `ambient_color: 0.75` (or `(a*0.65+0.25).min(1.0)` up to `0.90`), `diffuse_color: 0.65` | **`1.40x..1.55x`** | Same unclamped highlight clipping on in-world player and NPC models. |

### 2.1 Measured Screenshot Comparison (Role Select Face Crop)

Measured on the same `WomanAmoretto` character (`cbtest`) in the Role Select screenshots (`orig_face` vs `curr_face`, center face region):

| Metric | Original Client (`represent3.dll`) | Current Rust Client | Delta |
| :--- | :---: | :---: | :---: |
| Mean RGB | `(205.6, 174.1, 157.2)` | `(215.5, 189.0, 171.2)` | `+9.9 R / +14.9 G / +14.0 B` |
| 90th-percentile luminance | `223.1` | `250.2` | `+27.1` (clipped highlight plateau) |
| 95th-percentile luminance | `225.0` | `252.5` | `+27.5` |
| Face pixels with `luma >= 240` | **`0.0%`** | **`24.0%`** | Forehead, cheeks, nose bridge, and collar wash out to pure white; dark eyes/eyebrows lose contrast |

## 3. Texture Filtering & Mipmap Softness (`EntityTextureCache`)

1. `represent3.dll` default sampler state (`0x1000475f..0x1000480c`) initializes `D3DSAMP_MIPFILTER = D3DTEXF_NONE (0)` and gates texture mipmap generation behind `max_texture_mipmap_level` (`0x10148614`) and `autogen_mipmap` (`0x10148618`) at `0x1000f5a0..0x1000f6c5`.
2. In Rust, `crates/jx2-render/src/entity_pipeline.rs` (`EntityTextureCache::new`) creates `jx2_entity_linear_sampler` and `jx2_entity_clamp_sampler` with `mag_filter: Linear`, `min_filter: Linear`, `mipmap_filter: Linear`, and `..Default::default()` — leaving **`anisotropy_clamp: 1`** (isotropic trilinear filtering).
3. `crates/jx2-screens/src/role_preview.rs` uploads character `.tga` textures via `upload_rgba8_with_mips` (full 2×2 box-filtered mip chain). When a 256×256 head texture is projected onto a ~24×28 screen-pixel face with isotropic trilinear filtering (`anisotropy_clamp: 1`), GPU LOD selection blends mips 2–3 (64×64 / 32×32), smearing 1–2 texel facial features (pupils, eyelashes, eyebrows, hair strands) into adjacent skin texels.
4. Enabling anisotropic filtering (`anisotropy_clamp: 4`) on `jx2_entity_linear_sampler` and `jx2_entity_clamp_sampler` (valid in `wgpu` whenever mag/min/mipmap filters are all `Linear`) preserves mipmap anti-aliasing at distance while keeping angled and small-footprint face/body textures sharp.
