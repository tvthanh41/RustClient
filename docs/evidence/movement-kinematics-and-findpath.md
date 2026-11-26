# Evidence: Movement Kinematics & KFindPath Avoidance

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (JX2-VIP-2022 repack, unpacked from Enigma)
- **Date:** 2026-11-26
- **Confidence:** `observed` (x86 disassembly of `z_unpacked.exe`)
- **Reproduce:** `objdump -d -M intel --start-address=0x004a60f0 --stop-address=0x004a6250 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`, `objdump -d -M intel --start-address=0x0048f090 --stop-address=0x0048fa68 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`, and `objdump -d -M intel --start-address=0x005b05f0 --stop-address=0x005b10c0 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
- **Used by:** TASK-12-02

---

## 1. `OnDoing[1]` Unified Movement Tick (`0x004a60f0`, Table `0x008733f8`)

1. `DoMoveTo` (`0x004a2650..0x004a2960`) enters `SetDoing(1)` (`0x004a2944`), storing target `(dest_x, dest_y)`. Note: walk and run share `OnDoing[1]` dispatch (`0x004a60f0`).
2. `OnDoing[1]` checks root/immobilize bit (`attr 0xa8 & 2`); if set, immediately calls `OnStand` (`0x004a25f0`) without advancing.
3. Speed resolution:
   - If override field `[npc+0x33ac] >> 16` is non-zero, uses that speed value.
   - Otherwise checks run-toggle flag `0x02000000` (auto-cleared when stamina `[npc+0x35dc]` / flag `0x100` prevents running) and selects `attr 0x99` (walk speed) or `attr 0x9a` (run speed).
4. Invokes the multi-step speed sub-stepper `0x004a5830(speed)`.

---

## 2. Multi-Step Speed Sub-Stepping (`0x004a5830`)

| Condition / Branch | Behavior | Purpose |
| :--- | :--- | :--- |
| `attr 0x177` (375) == `0` && `speed > 32` | Clamps `speed = 31` (`0x1f`) | Normal speed cap without multi-step override |
| `speed > 31` (`0x1f`) | Calls `KNpc::MoveOneStep(31, target_x, target_y)` `speed / 31` times, then a final call with `speed % 31` | Prevents tunneling across 32-MPS cells and thin obstacle walls |
| Any `MoveOneStep` returns `0` | Calls `OnStand` (`0x004a25f0`) and aborts remaining sub-steps | Stops immediately on arrival or unresolvable blockage |

---

## 3. `KNpc::MoveOneStep` (`0x0048f090..0x0048fa68`)

1. Clamps per-call `speed` to `1..=31`.
2. Calls `KFindPath::GetDir` (`0x005b0670`) on embedded `KNpc+0xd4`.
3. Updates facing direction via `0x0048fa90` when `((old_dir - new_dir) & 0xff8) != 0`.
4. Return-code handling:
   - **`GetDir == 1` (advance):** Computes `dx_q10 = g_DirCos(dir, 64) * speed`, `dy_q10 = g_DirSin(dir, 64) * speed` (Q10 fixed-point where `0x8000` sub-units = 1 cell = 32 MPS), adds to `m_OffX` (`+0x68`) / `m_OffY` (`+0x6c`), wraps `0x8000` -> `16 x 32` cell coords -> neighbor regions (`+0xa0` W, `+0xb0` E, `+0xa8` N, `+0x98` S), and updates `KRegion` occupancy refcounts via `0x005af2e0` / `0x005ae2a0`.
   - **`GetDir == 0` (arrived or blocked):** Returns `0` to `0x004a5830` -> `OnStand`.
   - **`GetDir == -1` (unloaded region):** Detaches non-players (`m_RegionIndex = -1`) and returns `0`.

---

## 4. `KFindPath` Local Obstacle Avoidance (`KNpc+0xd4`, `0x005b05f0..0x005b10c0`)

| Function / Offset | Exact Constants & Logic |
| :--- | :--- |
| `0x005b0cb0` `CheckDistance` | Returns `(dx * dx + dy * dy) >= dist * dist` |
| `0x005b0679` Arrival stop | Returns `0` when Euclidean distance `< 16` MPS (`dist < 16`) |
| `0x005b0cf0` `CheckBarrier` | Probes `KSubWorld::TestBarrierMin(reg, cx, cy, ox_q10, oy_q10, g_DirCos(dir)*speed, g_DirSin(dir)*speed)` (`0x00553e70`) |
| Direct step passable (`0`) | Resets `m_nFindState = 0` and returns `want_dir` (`1`) |
| Wall-follow entry (`m_nFindState == 0`, blocked) | 1. Calls `KSubWorld::TestBarrier(dest_x, dest_y)` (`0x00553980`); if destination cell is blocked AND distance `< 64` MPS (`0x40`), returns `0` (stop).<br>2. Quantizes desired direction to 8-dir `((dir + 4) >> 3) & 7`, probes `0`, then alternating `+i` (`side=1`) and `-i` (`side=0`) for `i = 1..=3` (converting 8-dir index back to `dir64 = d8 * 8`).<br>3. On first clear direction, sets `m_nFindState = 1`, `m_nFindTimer = 0`, `m_nPathSide = side`. |
| Wall-follow continuation (`m_nFindState != 0`) | 1. If `m_nFindTimer++ >= 90` (`0x5a` ticks = 5.0 s at 18 TPS), stops and returns `0`.<br>2. First probes continuing `cur_dir`; if blocked, sweeps 4 candidate directions along `m_nPathSide`. |
| `0x005b0ea0..0x005b10c0` LOS ray-march | Steps `31` MPS (`0x1f`) up to `100` steps (`0x64`), treating `0` (`NULL`) and `4` (`COLLISION_NPC`) as passable. |

---

## 2026-11-26 Addendum — Exact `KFindPath` Fields, `attr 0xa8` vs `attr 0xc1`, and `has_direct_los`

- **Used by:** `TASK-12-02-01`, `TASK-12-02-02`, `TASK-12-02-03`
- **Confidence:** `observed` (`objdump -d -M intel` on `z_unpacked.exe` at `0x004a60f0..0x004a61b0` and `0x005b05f0..0x005b0f9d`)

1. **Root / immobilize attribute (`0x004a60f9..0x004a6119`):** `OnDoing[1]` queries `KAttribute` index `0xa8` (`168`) `& 2` via `0x00421fc0`. This is **not** `WorldEntity::attr_c1` (`0xc1` = `193`, concealment/visibility in `visibility.rs` and `sync.rs`).
2. **`KFindPath` state fields (`KNpc+0xd4`, `0x005b0610..0x005b065e`):**
   - `+0x0c`: `m_nFindTimer` (reset to `0` on arrival, wall-follow entry, or wall-follow abort; incremented up to `0x5a` = `90` in continuation).
   - `+0x10`: `m_nFindState` (`0` = direct, `1` = wall-following).
   - `+0x14`: `m_nPathSide` (`0` = left/`-i`, `1` = right/`+i`).
   - `+0x18`: `m_nFindTimes` (retry counter in wall-follow entry: incremented at `0x005b07d9`; if `> 1`, resets to `0` and returns `0`; reset to `0` on `< 16` arrival or `< 64` blocked-goal abort).
3. **`KFindPath::GetDir` exact branches (`0x005b0670..0x005b0c5f`):**
   - Direct step `TestBarrierMin` returning `0xff` (`UnloadedRegion`) immediately returns `-1` (`0x005b0744`).
   - Wall-follow entry (`m_nFindState == 0`) first probes `i = 0` (`d0 = quantize_dir8(want_dir) * 8`) at `0x005b0802..0x005b08c1`, choosing `m_nPathSide = 0` when `(d0 < want_dir && want_dir - d0 <= 4) || (d0 > want_dir && d0 - want_dir >= 60)` else `1`, before probing alternating `+i` / `-i` for `i in 1..4`.
   - Wall-follow continuation (`m_nFindState != 0`) probes `cur_dir`, then sweeps `start_i..4` along `m_nPathSide` (`start_i` is `1` when `path_side == 1 && prefers_left` or `path_side == 0 && !prefers_left`, else `0`; `0x005b0a72..0x005b0c2c`), and resets `m_nFindState = 0`, `m_nFindTimer = 0` if all probes fail.
4. **LOS ray-march (`0x005b0ea0..0x005b0f9d` vs `0x005b0fa0..0x005b10c0`):** `0x005b0ea0..0x005b0f9d` is the 2-arg LOS check allowing `0` (`Clear`) and `4` (`JumpFly`/`COLLISION_NPC`) up to `100` steps of `31` MPS and returning `true` when `CheckDistance(..., 31)` becomes false (`dist < 31` MPS). `0x005b0fa0..0x005b10c0` is a separate 3-arg variant matching a specific `nWaitBarrier` code.
