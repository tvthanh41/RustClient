# Evidence: Monster Model Vertical Stretch & Bone Interpolation Distortion

- **Binary:** `D:\Games\Volam\Client-2021-Offline-Original\represent3.dll` — 1,379,840 bytes — SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`
- **Date:** 2026-12-14
- **Confidence:** observed (`represent3.dll` world-transform and bone-animation disassembly + paired video frame comparison + Rust `coords.rs` / `model.rs` inspection)
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x1001ca90 --stop-address=0x1001cb70 D:/Games/Volam/Client-2021-Offline-Original/represent3.dll`
  - `objdump -d -M intel --start-address=0x10011480 --stop-address=0x10011640 D:/Games/Volam/Client-2021-Offline-Original/represent3.dll`
  - `objdump -d -M intel --start-address=0x1001ce90 --stop-address=0x1001cfd0 D:/Games/Volam/Client-2021-Offline-Original/represent3.dll`
- **Used by:** TASK-22-96A, TASK-22-96B

## 1. Visual Observation (`original client.mp4` vs `rust client.mp4`)

Frame-by-frame inspection (10 fps contact sheets + zoomed monster crops) shows two distinct geometric distortions on monsters (`Hổ Y Nhân`, `Cung Liệp`) and moving/rotating limbs:
1. **Persistent vertical stretch (~+15%)**: All 3D entities appear taller and narrower in the Rust client than in the original client, and tilted limbs/weapons change apparent length as entities turn across facing angles.
2. **Dynamic bow/limb warping during animation transitions**: In `rust client.mp4` (`Cung Liệp` transitioning between attack and idle/movement frames), the bow and arms noticeably flatten, shear diagonally, and shrink mid-transition before snapping back at the next keyframe.

## 2. Defect A — Non-Uniform Z Scale in `build_entity_world_transform` (`crates/jx2-render/src/coords.rs:475-490`)

### 2.1 Legacy `represent3.dll` World Matrix (`0x1001ca9b..0x1001cb63`)

`represent3.dll` constructs the 3D entity world matrix with **strictly uniform scaling `(s, s, s)`**:

| Step | VA | Call / Constant | Formula |
| :--- | :--- | :--- | :--- |
| Scale | `0x1001cacb` | `D3DXMatrixScaling` (`0x100704ee`) | `(s, s, s)` — uniform on all 3 axes |
| Stand upright | `0x1001caec` | `D3DXMatrixRotationX` (`0x100705fc`), `0x1011d4c0 = 1.57079637` (`+π/2`) | Maps model `+Y` to world `+Z`, model `+Z` to world `-Y` |
| Facing yaw | `0x1001cb39` | `D3DXMatrixRotationZ` (`0x10070735`) | `yaw = -dir * 2π / 64` |
| World offset | `0x1001cb50` | `0x1011d4b8 = 4.0f` | Translation `(x, y, z + 4.0)` |

### 2.2 Rust Non-Uniform Scale Bug (`crates/jx2-render/src/coords.rs:481`)

```rust
let s = (scale_pct / 100.0).max(0.01);
let s_z = s / Z_ELEVATION_SCREEN_FACTOR; // s / 0.86621094 = 1.15445 * s
```

`build_isometric_view_proj` already projects world `Y` by `sin(30°) = 0.5` and world `Z` by `cos(30°) = 0.86621094` (standard 30° isometric foreshortening, where `0.5² + 0.8662² ≈ 1.0`). Inflating `s_z` by `1 / 0.86621094` (`+15.45%`) breaks orthographic isotropy (`0.5² + 1.0² = 1.25 ≠ 1.0`):
- Vertical parts (`world_z`) are stretched by **`+15.45%`** relative to horizontal parts (`world_x`).
- Diagonal/angled parts (weapons, bows, leaning torsos, quadruped bodies) undergo angle-dependent aspect shear as `yaw` rotates between screen-horizontal (`±X`) and screen-depth (`±Y`, foreshortened by `0.5`) vs vertical (`+Z`, inflated to `1.1545`).

**Fix:** Use uniform `s` on all three axes (Direct3D row-major basis row 1 `[0.0, 0.0, s, 0.0]` mapping model `+Y` to world `+Z` instead of `s_z`) in `build_entity_world_transform`, matching `represent3.dll 0x1001cacb` and `docs/evidence/model-transform-mount-and-override.md`.

## 3. Defect B — Element-Wise `mat4_lerp` Bone Interpolation (`crates/jx2-render/src/model.rs:379`)

### 3.1 Legacy `represent3.dll` Orthogonal TRS Composition (`0x10011480..0x100115ac`)

`represent3.dll` composes orthogonal `S * R * T` transforms (observed):
- `0x100704ee`: `D3DXMatrixScaling`
- `0x10070a02`: `D3DXMatrixRotationYawPitchRoll` (`0x100114b7..0x100114d8` pushes 3 floats `rot.z, rot.x, rot.y`)
- `0x1007057e`: `D3DXMatrixTranslation`
- `0x1006fc09`: `D3DXMatrixMultiply`

Separately, for socket attachments (`0x1001ce94..0x1001cfc7`), `represent3.dll` normalizes each basis row of the bone matrix to strip bone scale before attaching weapons/hats. Replacing element-wise `mat4_lerp` with TRS decomposition + shortest-arc quaternion SLERP is the derived rigid-motion interpolant that preserves orthogonality for `anim_type == 10` keyframe matrices.

### 3.2 Rust Element-Wise Matrix Blending Bug (`crates/jx2-render/src/model.rs:379`)

In `Model3D::evaluate_pose_inner` (`resolve_bone`, `crates/jx2-render/src/model.rs:371-379`), `mat4_lerp` is called unconditionally:

```rust
let (frame_a, frame_b, t) = frame;
let m_a = skel
    .get_bone_matrix(track_idx, frame_a)
    .unwrap_or(bone.local_bind_matrix);
let m_b = skel
    .get_bone_matrix(track_idx, frame_b)
    .unwrap_or(bone.local_bind_matrix);
Some(mat4_lerp(&m_a, &m_b, t))
```

Because `.ani` files store per-frame 4×4 bone matrices (row-major in DX convention), linearly interpolating the 16 floats between `m_a` and `m_b` does **not** preserve rotation orthogonality:
- For a bone rotating by angle `θ` between adjacent keyframes (or wrapping from `frame = N-1` to `frame = 0`), the midpoint `(R_a + R_b) / 2` shrinks perpendicular basis vectors by `cos(θ/2)` (approaching **0 / singular collapse** near `θ = 180°`).
- When a bone rotates around an oblique axis or combines rotation with non-identity scale, `mat4_lerp` produces non-orthogonal basis vectors (`row0 · row1 ≠ 0`), introducing **shear** that visually flattens and stretches skinned monster meshes.
- Socket evaluation (`model.rs:431-439`) normalizes each basis row's length, which hides uniform shrinkage on attached weapons (like `Cung Liệp`'s bow) but **cannot remove shear** (`row0 · row1 ≠ 0`), causing attached bows/weapons to warp diagonally mid-transition.

**Fix:** Replace `mat4_lerp(&m_a, &m_b, t)` in `Model3D::evaluate_pose_inner` (`resolve_bone`) with TRS decomposition + shortest-arc quaternion SLERP (`quat_slerp`, ensuring `dot >= 0.0` by negating `qb` when negative) + linear scale and translation interpolation, falling back cleanly to `mat4_lerp` only if a keyframe matrix is degenerate/reflectional (`det <= 1e-6`).
