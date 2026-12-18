# Evidence: Obstacle Bitmask & Barrier Queries

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (JX2-VIP-2022 repack, unpacked from Enigma)
- **Date:** 2026-11-26
- **Confidence:** `observed` (x86 disassembly of `z_unpacked.exe` and decompressed `Region_C.dat` PAK histograms across 651 regions in Maps 100 & 200)
- **Reproduce:** `objdump -d -M intel --start-address=0x005e14a0 --stop-address=0x005e17e0 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` and `objdump -d -M intel --start-address=0x00553980 --stop-address=0x005540fb C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
- **Used by:** TASK-12-01, TASK-12-02, TASK-12-03, R-14, TASK-12-07-03

---

## 1. Two-Layer Barrier Architecture

1. **Static Terrain Obstacles (`KSubWorld` -> `KRegionObstacle` cache):**
   - `KSubWorld+0x36d310` holds a `5x5` (25-slot) region obstacle cache (`+0x7c728` array of 25 pointers).
   - `0x004e0530(mps_x, mps_y)` resolves the slot and calls `0x005e14a0` (`GetBarrier`). Returns `1` if the target region slot is unloaded.
   - `0x004e0630(mps_x, mps_y, off_x, off_y)` resolves the slot and calls `0x005e1620` (`GetBarrierMin`). Returns `1` if unloaded.
   - `0x004e05b0(mps_x, mps_y)` resolves the slot and calls `0x005e15b0` (`GetTrap`, reading `[16][32]` of `i32` at `+0x874`).
   - Dynamic static-grid mutations: `0x005e1720(mps_x, mps_y, nType)` writes `nType + 0x10` (`nKind = 1` Full, `nType` in `0..=5`); `0x005e17b0` clears the cell to `0`.
2. **Dynamic Entity Obstacles (`KRegion`, stride `0xef4`):**
   - `0x005aea00` and `0x005aea50` (`KRegion::GetBarrier`) inspect occupancy matrices after static terrain returns `0`:
     - `monster_ref` at `KRegion+0x4e0` (`[32][16]` of `u8`, updated with a 3x3 dilation): if `> 0`, returns `5` (`COLLISION_MONSTER`).
     - `npc_ref` at `KRegion+0x0e0` (`[32][16]` of `u8`): if `> 0`, returns `4` (`COLLISION_NPC`).
     - Otherwise returns `0`.
   - `KRegion+0x6e0` (`[32][16]` of `u32`, `cell_y * 64 + cell_x * 4`) stores active NPC indices, not obstacle bitmasks.

---

## 2. `Region_C.dat` Section 0 & Fallback Loader (`0x005ada00..0x005adda6`)

- Section `0` is a `16 x 32` array of `i32` (`2048` bytes / `0x800`), indexed `[cell_x][cell_y]` (`cell_x * 128 + cell_y * 4`).
- When `Region_C.dat` is absent, the loader falls back to `%03d_OBSTACLE.DAT` (`VA 0x008864a4` / `0x008864b4`).
- Compact `u8` export at `0x005add01..0x005add79` transposes `[x][y] -> out[y * 16 + x] = (u8)buf[x][y]`, confirming only the low byte (`nKind << 4 | nType`) is used by gameplay logic.

---

## 3. Obstacle Bitmask Encoding (`0x005e14a0..0x005e1598`, `0x005e1620..0x005e1704`)

### 3.1 Low Nibble: `nType = val & 0x0F` (Passage Rules)

| Value | Engine Name | Walk | Jump (`0x004a45d7`) | Missile (`0x005e8c08..0x005e8c12`) | Source |
| :---: | :--- | :---: | :---: | :---: | :--- |
| `0` | `Obstacle_NULL` | Pass | Pass | Pass | Static / default |
| `1` | `Obstacle_Normal` | Block | Block (`cmp 1`) | Block (`cmp 1`) | Static terrain / unloaded fallback |
| `2` | `Obstacle_Fly` | Block | Pass | Pass | Static terrain |
| `3` | `Obstacle_Jump` | Block | Pass | Block (`cmp 3`) | Static terrain |
| `4` | `Obstacle_JumpFly` | Block | Pass | Pass | Static terrain or `npc_ref > 0` (`COLLISION_NPC`) |
| `5` | `COLLISION_MONSTER` | Block | Pass | Pass | Dynamic `monster_ref > 0` (3x3 dilation) |
| `0xFF` | Out of bounds / unloaded | Block | Block | Block | `KSubWorld::TestBarrier` (`0x00553980`) |

### 3.2 High Nibble: `nKind = (val >> 4) & 0x0F` (Sub-Cell Triangle Geometry)

Evaluated on jump table `0x005e1598` using sub-cell pixel coordinates `off_x, off_y` in `0..=31` inside a `32 x 32` MPS cell (`off_x = mps_x & 31`, `off_y = mps_y & 31`):

| `nKind` | Name | VA | Returns Clear (`0`) When | Blocked (`nType`) Condition |
| :---: | :--- | :--- | :--- | :--- |
| `0`, `1` | `Obstacle_Full` | `0x005e1540` | Never | Always (entire `32 x 32` cell) |
| `2` | `Obstacle_LT` | `0x005e1545` | `off_x + off_y > 32` | `off_x + off_y <= 32` (top-left triangle) |
| `3` | `Obstacle_RT` | `0x005e1559` | `off_x < off_y` | `off_x >= off_y` (top-right triangle) |
| `4` | `Obstacle_LB` | `0x005e156a` | `off_x > off_y` | `off_x <= off_y` (bottom-left triangle) |
| `5` | `Obstacle_RB` | `0x005e157b` | `off_x + off_y < 32` | `off_x + off_y >= 32` (bottom-right triangle) |

---

## 4. `KSubWorld::TestBarrier*` Family (`0x00553980..0x005540fb`)

| VA | Signature | Resolution Steps |
| :--- | :--- | :--- |
| `0x00553980` | `TestBarrier(mps_x, mps_y)` | Static `0x004e0530` -> if `0`, `KRegion::GetBarrier` (`0x005aea00`). Returns `0xFF` if region unloaded. |
| `0x00553ac0` | `TestBarrier(reg, cx, cy, ox_q10, oy_q10, dx_q10, dy_q10)` | Wraps `0x8000` sub-cells and `16`/`32` cells across orthogonal neighbor slots (`+0xa0` W, `+0xb0` E, `+0xa8` N, `+0x98` S); queries static `0x004e0530`, then `0x005aea00`. |
| `0x00553d20` | `TestBarrierMin(mps_x, mps_y)` | Static `0x004e0530`, then `0x005aea50(..., check_npc=0)`. |
| `0x00553e70` | `TestBarrierMin(reg, cx, cy, ox_q10, oy_q10, dx_q10, dy_q10)` | Called by `KFindPath::CheckBarrier` (`0x005b0cf0`). Wraps sub-cells/cells across neighbor regions, checks static `0x004e0630` (`GetBarrierMin` with `(off_x, off_y)`). If non-zero, returns it. Otherwise **if destination remains in the same `(reg, cx, cy)` cell, returns `0`** (self-collision bypass); else checks `0x005aea50(..., check_npc=1)`. |

---

## 5. Shipped PAK Data Histogram

Extracted from `D:\Games\Volam\Client-2021-Offline-Original\data\maps.pak` and `update_c.pak`:

| Map | Regions | Total Cells | `0x00` Clear | `0x11` Full Normal | `0x21..0x51` Triangle Normal | `0x12..0x52` Fly | `0x14..0x54` JumpFly |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Map 100 (`江南区\泉州`, Quanzhou) | 301 | 154,112 | 122,348 | 21,531 | `0x21`: 2,626; `0x51`: 2,522; `0x31`: 2,242; `0x41`: 2,227 | `0x12`: 369; `0x42`: 75; `0x32`: 69; `0x22`: 28; `0x52`: 25 | `0x14`: 34; `0x44`: 5; `0x54`: 4; `0x24`: 4; `0x34`: 3 |
| Map 200 (`中原一区\汴京`, Bianjing) | 350 | 179,200 | 147,574 | 21,720 | `0x41`: 2,506; `0x21`: 2,469; `0x31`: 2,465; `0x51`: 2,378 | `0x12`: 29; `0x32`: 3; `0x42`: 2; `0x22`: 2; `0x52`: 1 | `0x14`: 35; `0x24`: 5; `0x54`: 4; `0x34`: 4; `0x44`: 3 |

**Key observation:** Across all `333,312` cells in Maps 100 and 200, **100% of non-zero obstacle cells carry `nKind` in `1..=5`** (`0x11..0x54`); zero blocked cells have `nKind == 0`.

---

## 6. Defect in Existing Rust Code (`crates/jx2-render`)

1. `crates/jx2-render/src/map_data.rs::ObstacleKind::from_raw(val)` matches full `i32` against `0..=3` without masking `& 0x0F`, causing 100% of shipped map obstacles (`0x11..0x54`) to fall through into `ObstacleKind::Other(val)`.
2. `ObstacleKind::is_jumpable()` and `is_projectile_passable()` invert `nType = 2` (`Fly`) and `nType = 3` (`Jump`) missile/jump rules compared to `0x004a45d7` and `0x005e8c08..0x005e8c12`.
3. `ActiveRegionGrid::get_obstacle_at_mps` does not pass sub-cell `(off_x, off_y)` to evaluate `nKind = 2..5` half-cell triangles.
