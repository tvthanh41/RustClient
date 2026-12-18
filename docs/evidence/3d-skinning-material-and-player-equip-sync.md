# Evidence: 3D Skinning, Material Blend/Texture, Socket Scale, and Player Equipment Sync

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `d:\Games\Volam\Client-2021-Offline\represent3.dll` (`0x1000xxxx` VAs); PAKs `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak`; `ServerFiles/enter_world.pcap`
- **Date:** 2026-12-09
- **Confidence:** observed (disassembly, PAK census, pcap bytes); derived (Rust defect mapping at `HEAD b98ae60`)
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x1000e64f --stop-address=0x1000e770 represent3.dll`
  - `objdump -d -M intel --start-address=0x1001ce15 --stop-address=0x1001cfc7 represent3.dll`
  - `objdump -d -M intel --start-address=0x1000f970 --stop-address=0x1000fb60 represent3.dll`
  - `objdump -d -M intel --start-address=0x005087b0 --stop-address=0x00508b60 z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x004e325a --stop-address=0x004e346c z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x005f0970 --stop-address=0x005f0d35 z_unpacked.exe`
- **Used by:** TASK-22-32A, TASK-22-32B, TASK-22-33A, TASK-22-33B, R-15B, TASK-07-11-03

Live symptoms (playtest 2026-12-09): character-select preview shows a huge red/white ribbon shooting from the hip, blocky hair buns, semi-transparent legs, grey neck; in-world the local player shows the default starter paperdoll, two giant sabers, and a vertical spike from the head.

## 1. Unmapped bones use garbage `.mesh` `m2` instead of the derived local bind pose (C-1A)

| # | Claim | Location | Confidence |
| :-- | :-- | :-- | :-- |
| 1 | `represent3.dll` copies only the first 64-byte per-bone matrix (`offset_matrix`, inverse bind) into `bone+0x4c` and skips `0x80` bytes per bone record; the second matrix `m2` is never read. | `0x1000e2ca..0x1000e2f3` (`add eax, 0x80` at `0x1000e2ee`) | observed |
| 2 | Per-bone model bind `bone+0x8c = D3DXMatrixInverse(bone+0x4c)`; local bind `bone+0xcc = bone+0x8c * parent.offset_matrix` (root: `bone+0x8c` alone). | `0x1000e64f..0x1000e770` (inverse call `0x1000e6a8`, multiply `0x1000e70d`) | observed |
| 3 | Rust reads `m2` as `base_transform` and multiplies it into bones absent from the active `.ani` (the `FL_*` cloth/hair/ribbon bones). | `crates/jx2-render/src/mesh.rs` `MeshFile::parse` (~435-437); `crates/jx2-render/src/model.rs` `Model3D::evaluate_pose` (~277-286) | observed |

Measured displacement (max bone displacement from origin, Python reproduction over real mesh+ani pairs):

| Mesh + clip | Bone | Rust (`m2`) | Legacy local bind |
| :-- | :-- | :-- | :-- |
| `f2_le_mod017.mesh` + `FM_EFF\已建站立00.Ani` | `FL_Bone03` | 2404.8 (`X=-1028.6, Z=-2192.3`) | 20.7 |
| `f2_bd_029.Mesh` + same | `FL_Bone11` | 10499.2 | 51.0 |
| `f2_hd_mod001.mesh` + same | `FL_Bone12` | 1289.5 (`586.9, 613.4, 1113.4`) | 30.8 |
| `f1_hd_mod001.mesh` + `FM_SEX\空手普通站立.ani` | `FL_Bone01` | `Y` 126.7 → 1011.3 (disp 1117.1) | `Y 139.7..173.8` (55.7) |

`m2` values are non-local (e.g. `Bip01 Pelvis m2_t=[-3841.61, 53.2, -0.83]` vs local bind `[0.33, 0, 0]`).

## 2. Socket matrices keep the parent bone's `2.54×` scale (C-2C)

1. `represent3.dll` computes `sx,sy,sz = |row0|,|row1|,|row2|` of the animated parent bone (`0x1001ce94..0x1001cecc`, `Vec3Length` `0x1002ff60`), builds `D3DXMatrixScaling(1/sx,1/sy,1/sz)` (`0x1001cedd..0x1001cf32`), and uses `((socket.local * inv_scale) * bone_anim) * world` (`0x1001cf98..0x1001cfc7`). Row 3 (translation) is preserved.
2. Real bodies (`f1_bd_mod001`, `f2_bd_mod001`, `m2_bd_mod001`) with `单手类普通站立.ani`: `S_HL/S_HR` local rows are unit length; parent `Bone_HL/Bone_HR` have `.mesh` offset row lengths `0.394` (`1/2.54`) and `.ani` anim rows `2.54`. Skinned vertices cancel (`0.394 × 2.54 = 1`); sockets do not.
3. Rust: `Model3D::evaluate_pose` socket loop (~`model.rs:311-320`) computes `socket.local_matrix * parent_m` unnormalized → every weapon is `2.54×` too large.

## 3. Material flags and texture selection (C-1B, C-1C, C-1D)

1. `.mtl` loader skips the 72-byte material block including the 4-byte `flags` word; `flags` is never read (`0x1000f97a`, `add edx, 0x48`).
2. Default 3D render state: `ZENABLE=1`, `ZFUNC=LESSEQUAL`, `ZWRITEENABLE=1`, `ALPHABLENDENABLE=0`, `ALPHATESTENABLE=0`, `CULLMODE=CCW` (`0x1000451f..0x10004606`).
3. PAK audit of **3,201 unique player `.mtl` (4,550 subsets)**: **3,855 (84.7%)** have bit `0x0004` set (dominant `0x6944`=1,354, `0x6544`=965, `0x8544`=761, `0xe944`=269, `0x6104`=212). Rust names bit `0x0004` `ALPHA_BLEND` (`crates/jx2-render/src/material.rs` `MaterialSubsetFlags`), so `resolve_subset_blend_mode` (`entity_pipeline.rs` ~33-43) routes them to a depth-write-off, two-sided, alpha-blended pipeline (~519-571).
4. Texture stage 0 is loaded unconditionally regardless of `map_type` (`0x1000fa7c..0x1000fb5b`). **329 subsets** have only a `*MAP_OPACITY` stage; Rust `select_subset_texture_path` (`crates/jx2-screens/src/role_preview.rs` ~708-712, `crates/jx2-world/src/visual_resources.rs` ~356-366) accepts only empty/`*MAP_DIFFUSE` and falls to flat grey `[240,240,240,240]`. The helper is duplicated in two crates.
5. `build_subset_draws` (`entity_pipeline.rs` ~1186-1220) indexes materials by enumeration order, not `MeshSubset::material_id`. 3 meshes (`m2_hd_mod021.mesh`, `m2_hd_mod022.mesh`, `m1_wz_bd_mod002.mesh`) have `subsets[0].material_id == 1`.

## 4. Player appearance wire (C-2A, C-2D)

`S2C 0x34` tag dispatch (`z_unpacked.exe 0x005087b0..0x00508b60`, jump table `0x0050a644`); `KItemList::OnEquip` (`0x00503af0..0x00503f07`) does **not** call `SetBasePart/SetCoatPart/SetWeapon`.

| Tag | Effect | KNpc offset |
| :-- | :-- | :-- |
| `0x00` | `SetBasePart(Body, i16)` | `+0x2ce` |
| `0x01` | `SetBasePart(Head, i16)` | `+0x2cc` |
| `0x02` | `SetBasePart(Leg, i16)` | `+0x2d0` |
| `0x03` | `SetBasePart(Horse, max(i16,0))` | `+0x2dc` |
| `0x04` | `SetWeapon`: `raw=i16`; `weapon_id = raw & 0x1ff` (`0x1ff` or `<=0` → `(0,0)` unarmed); `hand_mode = ((raw as u16) & 0xc000) >> 14` (`0`=right, `1`=left, `2`=both) | `+0x2d8/+0x2da` |
| `0x05/06/07` | `SetCoatPart(Head/Body/Leg, i16)` | `+0x2d2/+0x2d4/+0x2d6` |
| `0x08` | `val!=0`: `CoatHead=-1, CoatLeg=-1, CoatBody=max(val,0)`; `val==0`: all `0` | — |
| `0x09` | `val!=0`: `CoatLeg=-1, CoatBody=max(val,0)`; `val==0`: both `0` | — |
| `0x0b` | extra slot `0x004a9a60(0,(val>>12)&0xf,val&0xfff)` | — |

- `enter_world.pcap` Frame 1 (`+1070`), right after `S2C 0x23` of local `0xb52e`: `S2C 0x34` tags `[0x00:0,0x01:0,0x03:0,0x04:19,0x02:0,0x05:0,0x06:0,0x07:0]`; Frame 3: `[0x04:0]`, `[0x04:19]`.
- `S2C 0x24` (`0x004e325a..0x004e346c`): `+0x17` kind (`5`=player), `+0x18` `KNpc+0xa8` figure/body type, `+0x19/+0x1b/+0x1d/+0x1f/+0x21` = head, coat-head, body, coat-body, weapon res ids, `+0x27` weapon hand mode, `+0x28` leg, `+0x2a` coat-leg, `+0x2c` horse.
- Coat polarity (`KNpcRes::SetBasePart 0x005f0f65..0x005f0f79`, `SetCoatPart 0x005f16ef..0x005f1732`): `show_coat != 0` → `coat_id>0` replaces base slot, `coat_id<0` suppresses it; `show_coat == 0` → base slots only.
- All `NpcRes` tables are indexed by **0-based data row** (`SetBasePart 0x005f0e00`, `SetCoatPart 0x005f1250`, `SetWeapon 0x005f0970`, `SetHorse 0x005f2f90..0x005f3130`); weapon `0` = unarmed, horse `0` = unmounted.
- `KNpcRes::SetWeapon`: `hand_mode 0` = `S_HR` only (table cols 5–7), `1` = `S_HL` only (cols 2–4), `2` = both.

## 5. Rust gaps (observed at `HEAD b98ae60`)

| # | Gap | Location |
| :-- | :-- | :-- |
| 1 | `build_player_visual` ignores `request.equipment` and calls `resolve_default_player_paperdoll(..., None, ...)` | `crates/jx2-world/src/player_visual.rs` ~270-276 |
| 2 | `VisualRequestKey::Player` hashes only `{body_type, mounted, action}` — equipment changes never rebuild | `crates/jx2-world/src/render_bridge.rs` ~56-61, 300-309 |
| 3 | `resolve_default_player_paperdoll` substitutes `"单刀1c"` when weapon is `None` | `crates/jx2-render/src/npcres.rs` ~947-956 |
| 4 | `resolve_player_paperdoll` attaches both `S_HL` and `S_HR` whenever both table columns are non-empty (row 5 `"单刀1c"` fills both with `wea_bla_003.mesh`) — ignores `hand_mode` | `npcres.rs` ~677-691; `shiina.pak:\settings\npcres\武器图形类型表.txt` |
| 5 | `apply_npc_attrib_update` ignores tags `0x00..0x09`, `0x0b` | `crates/jx2-world/src/sync.rs` ~403-516 |
| 6 | `entity.figure` never set from `S2C 0x24` `+0x18` for `kind == 5` | `sync.rs` ~783 |
| 7 | `entity_to_visual_snapshot` hardcodes `is_riding: false` | `sync.rs` ~1819-1832 |
| 8 | `weapons` is only `HashMap<String, WeaponEntry>`; no row-ordered lookup, no `resolve_mount_by_row` | `npcres.rs` |

## 6. Unknowns

- **U-1** Horse (`0x03`) draw/animation parity (mounted action names) is not verified here; owned by TASK-22-33B (record result in an addendum).
- **U-2** `S2C 0x34` tag `0x0b` extra-slot rendering is undefined in Rust; TASK-22-33B stores it but does not render it.
