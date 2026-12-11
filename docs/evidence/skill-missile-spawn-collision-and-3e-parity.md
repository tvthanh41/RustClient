# Evidence: Skill/Missile Spawn, Rotated AoE Collision, Chaining, `.3e` Transform Parity & `S2C 0x7e`/`0x76`

- **Binary:** `z_unpacked.exe` (`19,681,280` bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) and `represent3.dll` (`1,379,840` bytes, SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`)
- **Date:** 2026-12-11
- **Confidence:** `observed` (PAK census, binary disassembly, and Rust source trace)
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  $dll = "D:\Games\Volam\Client-2021-Offline-Original\represent3.dll"
  objdump -d -M intel --start-address=0x0059b010 --stop-address=0x0059b110 $exe
  objdump -d -M intel --start-address=0x0059b2d0 --stop-address=0x0059b370 $exe
  objdump -d -M intel --start-address=0x00599610 --stop-address=0x0059a270 $exe
  objdump -d -M intel --start-address=0x005e8cf0 --stop-address=0x005e9490 $exe
  objdump -d -M intel --start-address=0x005e9f00 --stop-address=0x005ea420 $exe
  objdump -d -M intel --start-address=0x005993c0 --stop-address=0x00599610 $exe
  objdump -d -M intel --start-address=0x0045d51a --stop-address=0x0045d765 $exe
  objdump -d -M intel --start-address=0x004e5640 --stop-address=0x004e5b55 $exe
  objdump -d -M intel --start-address=0x0059abe0 --stop-address=0x0059ac75 $exe
  objdump -d -M intel --start-address=0x004e5dd0 --stop-address=0x004e5e10 $exe
  objdump -d -M intel --start-address=0x10036410 --stop-address=0x10036755 $dll
  objdump -d -M intel --start-address=0x10011480 --stop-address=0x100115b0 $dll
  objdump -d -M intel --start-address=0x1001271e --stop-address=0x10012885 $dll
  objdump -d -M intel --start-address=0x1001e950 --stop-address=0x1001ea40 $dll
  objdump -d -M intel --start-address=0x100202a0 --stop-address=0x10020455 $dll
  ```
- **Used by:** [TASK-22-67A](../tasks/FEAT-22/Task-22-67A.md), [TASK-22-67B](../tasks/FEAT-22/Task-22-67B.md), [TASK-22-67C](../tasks/FEAT-22/Task-22-67C.md), [TASK-22-67D](../tasks/FEAT-22/Task-22-67D.md)

---

## 1. End-to-End Trace: `Lục Hợp Quyền Pháp` (`skill_id = 110`, `SubSkill1ID = 239`, Missile `67`)

1. **`skills.txt` row `110`:** `UseRange=224`, `BurstTime=18`, `MissleID=67`, `MissleWaitTime=12`, `MisslesForm=1`, **`MissleReferenceFrame=1`**, `MissleGenerateOrder=2`, `MissleNum=1`, `LvlSetScript=\script\skill\丐帮净衣\六合拳法.lua` (`SKILL_LEVEL_MISSLE_ATTRIB = {}`).
2. **`skill_res.txt` row `110`:** `AniBurstSkillNotOnHorse=六合拳法`, `LauncherBurstSFX_1=丐帮\302_b(霸王拳).3e` (`Pos=6` -> `S_HL`/`S_HR`; `1,600` B, `dur=400ms`, 3 `type=6` emitters with `T3_scale=(0.08, 0.15, 1.0)` & `(0.15, 0.15, 0.923)`).
3. **`missles.txt` + `missle_res.txt` row `67`:** `Type=0`, `LifeTime=2`, `Height=60`, `Speed=60`, **`CollidRangeW=9`**, **`CollidRangeH=9`**, `DamageRangeW=11`, `DamageRangeH=11`, **`AutoExplode=0`**, `MoveKind=1`, `FlySFX=""`, **`CollisionSFX=丐帮\306_c(六合拳法).3e`**, `VanishSFX=""`, `LightRadius=150`, `LightColor=0xFFFFA000`.
4. **`\image\effect\sfx\丐帮\306_c(六合拳法).3e` (`image.pak`, `2,168` B, `dur=400ms`, 4 `type=6` `.Mesh` emitters):**
   - `E[0]` (`手掌`, `大力金刚指_(闪光2).Mesh`), `T2_colorBGRA=(128,128,255,255)->(192,192,192,0)`, `T3_scale=1.3->0.5`.
   - `E[1]` (`光球`, `七宝神照心法_(拳套03).Mesh`), `T2_colorBGRA=(0,128,255,255)->(0,128,255,0)` (RGB `(255, 128, 0)` bright orange), `T3_scale=5.0`.
   - `E[2]` (`气浪`, `六合掌法_(气浪).SPR` + `大力金刚指_(闪光2).Mesh`), bright orange `(0,128,255)`, `T3_scale=1.0->3.0` (`221` MPS wide).
   - `E[3]` (`气圈`, `燃木刀法_(炸开光条).SPR` + `大力金刚指_(闪光2).Mesh`), bright orange `(0,128,255)`, `T3_scale=3.0`.
   - All `.Mesh` and `.SPR` assets exist and are valid in `image.pak`.
5. **Failure chain in RustClient:**
   - `SkillCombatRow` ignores `MissleReferenceFrame == 1` (`world.rs` spawns Missile `67` at `caster.spatial` instead of target); with `LifeTime=2, Speed=60`, the missile expires after `60` MPS before reaching a target `100..224` MPS away.
   - `ActiveMissile` drops `CollidRangeW × CollidRangeH`; `WorldMissileOccupancy::has_entity_hit` checks only `1×1` cell, never crosses regions, never filters `ValidObject`, and never snaps to the hit NPC; when `age >= lifetime` with `AutoExplode == 0`, the missile transitions to `Vanish` (empty `VanishSFX`), so `306_c(六合拳法).3e` never spawns.

---

## 2. Legacy Binary Contracts (`z_unpacked.exe` & `represent3.dll`)

| Subject | Binary Anchor | Contract |
| :--- | :--- | :--- |
| **`KSkill::Load`** | `z_unpacked.exe 0x0059b010..0x0059b110`, `0x0059b2d0..0x0059b370` | Reads `MisslesForm` (`+0x74`), `MissleReferenceFrame` (`+0x78`), `MissleGenerateOrder` (`+0x7c`), `MissleRelativePosType` (`+0x88`), `MissleNum`, `MissleGenerateData`, `MissleWaitTime`. |
| **`KSkill::Cast` origin** | `z_unpacked.exe 0x005998a2..0x005998de` (table `0x005999cc`) | `MissleReferenceFrame == 1` (`0x005998c9`) spawns relative to `(target_x, target_y)`; `0/2/3` (`0x005998bb`) spawn relative to `(caster_x, caster_y)`. |
| **5 `MisslesForm` generators** | `z_unpacked.exe 0x005999f0..0x0059a26c` | `0` (`0x005999f0`): Wall/Line; `1` (`0x00599b50`): Line-forward; `2` (`0x00599c60`): Spread/Fan/Random-cone; `3` (`0x00599f30`): Circle/Ring; `4` (`0x0059a060`): Grid/Rect; uses `MissleNum`, `MissleGenerateOrder`, `MissleGenerateData`. |
| **Lua missile overrides** | `z_unpacked.exe 0x0059a37e..0x0059a635` | Applies `SKILL_LEVEL_MISSLE_ATTRIB` overrides (`life_time`, `speed`, `collide_range_w/h`, `vanish_after_collide`, `collide_skill_id`, `vanish_skill_id`, `damage_interval`). |
| **`KMissle::CheckCollision`** | `z_unpacked.exe 0x005e8cf0..0x005e9484` | Scans `dx ∈ [-W/2, (W+(W&1))/2)`, `dy ∈ [-H/2, (H+(H&1))/2)` (`0x005e8dee..0x005e8e54`), rotated by `dir` via `g_DirSin`/`g_DirCos` when `MoveKind != 0` (`0x005e8ecb..0x005e9072`), crossing loaded neighbor regions (`0x005e8f2c..0x005e9128`), filtering by `ValidObject` (`0x005e8dbe..0x005e8dda`), and snapping missile position to hit NPC (`0x005e9403..0x005e9471`) before `OnCollision`. |
| **Piercing, chaining & lifetime** | `z_unpacked.exe 0x005e9f00..0x005ea415`, `0x005993c0` | `vanish_after_collide == 0` keeps piercing/ground-AoE missiles alive (`0x005e9fe0..0x005ea220`); `OnCollision` (`0x005e9f4b..0x005e9f7d`) and `OnVanish` (`0x005ea290..0x005ea2c5`) invoke `0x005993c0` to spawn chained child skills; `.3e` completion polls `GetProgress() >= 1.0f` (`0x005ea360..0x005ea415`, no 3s cap). |
| **`KMissleRes::PlaySFX` dir** | `z_unpacked.exe 0x0045d51a..0x0045d765` | `MoveKind != 0` sets `(g_DirSin/1024, -g_DirCos/1024, 0)`; `MoveKind == 0` sets `(0, 0, 1)` (no yaw rotation). Dynamic light at `0x0045d68f..0x0045d761`. |
| **`S2C 0x7e` & `S2C 0x76`** | `z_unpacked.exe 0x004e5640..0x004e5b50` (`0x0059abe0`), `0x004e5dd0..0x004e5e10` | `S2C 0x7e` (21 B, decoded as `S2cNpcMedSync`) tail (`0x004e5a2b..0x004e5b45`) calls `KSkill::CreateMissle2` (`0x0059abe0`) to spawn/bind an NPC-linked missile (`[npc+0x33f0]`, `[missile+0x54..+0x58]`). `S2C 0x76` (4 B) reads `(u16, u8)` at `+0x01/+0x03` and calls `0x004ef310` on `missile_mgr+0x4c` (**`U-22-67D-1`**: exact map/effect consumer on `0x004ef310`). |
| **`represent3.dll` `.3e` rules** | `0x100366ad..0x10036750`, `0x10011480..0x100115b0`, `0x1001271e..0x10012885`, `0x1001e950..0x1001ea40`, `0x100202a0..0x10020455` | Type-6 scale uses `(sx, sy, sx)` (`0x10036724..0x10036738`); `D3DXMatrixScaling` accepts negative Track-3 scales without culling (`0x10011480..0x100114aa`); Track 5 specifies 3D rotation pivot for types `1,2` (`0x100114dd..0x100115a9`); emitter byte `+0x01` adds signed color bias `/ 256.0` (`0x1001271e..0x1001287d`); `tex_fps <= 0` uses `duration_ms / frame_count` (`0x1001e9a8..0x1001e9c8`); `flags & 0xff == 3` uses bright additive TSS (`0x100202b2..0x10020395`). |

---

## 3. Full PAK Corpus Census (`2,418` Skills, `1,479` Missile Skills, `575` Missiles, `713` `.3e` Files)

All `713` `.3e` files (`5,779` emitters, `1,008` `.SPR`, `402` `.Mesh`, `161` `.Ani`) use `"3de\0"` magic with `0` parse errors.

| Bug Class | Corpus Scope |
| :--- | :--- |
| `MissleReferenceFrame == 1` ignored | `611 / 1,479` missile skills (`41.3%`) |
| `CollidRangeW/H > 1×1` ignored | `506 / 575` missiles (`88.0%`, `397` > `3×3`), `1,313 / 1,479` skills (`88.8%`); `51` `CollisionSFX`-only `AutoExplode == 0` missiles (`172` skills) |
| `MissleNum > 1` / `MisslesForm ∈ {2,3,4}` ignored | `414 / 1,479` skills (`28.0%`) have `MissleNum > 1`; `314` use `MisslesForm ∈ {2,3,4}` (`0:92, 1:1073, 2:139, 3:80, 4:95`) |
| Lua `SKILL_LEVEL_MISSLE_ATTRIB` & chains ignored | `781` skills override attrs (`614` `damage_interval`, `581` `vanish_after_collide`, `91` `life_time`, `59` `vanish_skill_id`, `49` `collide_range`, `18` `speed`, `16` `collide_skill_id`), `412` `NextSkillID`, `16` `FollowingSkillID` |
| Type-6 `[sx, sy, sz]` regression | `874 / 1,779` Type-6 emitters (`49.1%`) have `sz != sx`; `9` have `sz == 0` |
| Negative Track-3 scale culled | `192` emitters across `66` `.3e` files |
| Inverted/180°-off `dir` yaw & missing missile `dir` | `213` directional `MoveKind ∈ {1,2,3}` missile defs; `MoveKind == 0` must not yaw-rotate |
| One-shot 54-tick (`3000ms`) cap | `40` `.3e` files (`36` in `3001..5000ms`, `4` > `5000ms`, max `8400ms`) |
| Track 5 pivot / `tex_fps == 0` / `+0x01` bias / `flags==3` | `37` Track 5 pivot emitters (`17` files), `37` `tex_fps == 0`, `47` `+0x01 != 0`, `7` `flags & 0xff == 3` |

- **Deferred P2 unknowns:** `U-VFX-1` (`Blade` trails `0x004675e0` — `135` skills) and `U-VFX-2` (`Blur` afterimages `48` rows & dynamic missile lights `0x0045d68f..0x0045d761`).

---

## Addendum (2026-12-11)

Correction to §2 line 56 (`missle_vanish_after_collide` polarity):

- Re-verification of `z_unpacked.exe` confirms the opposite polarity from the original summary in §2 line 56:
  - `0x0059a8c3..0x0059a8e4` loads attrib `0x46` (`"missle_vanish_after_collide"`, `0x00884b30[5]`) and stores `BYTE [missile+0x64] = (val > 0) ? 1 : 0` (`test eax, eax; setg cl`). Passive pierce skill `0x3b` (`0x0059a9f0..0x0059aa4b`) and NPC attrib `0x144` (`0x0059aa60..0x0059aab4`) likewise write `1` to `[missile+0x64]` on pierce proc.
  - In `KMissle::OnCollision` (`0x005ea1f6..0x005ea223`), `test ecx, ecx; je 0x5ea20d` calls `0x5ea230` (`OnVanish`) when `[missile+0x64] == 0` and calls `0x5e84f0` (`OnFly`, keeping the missile alive) when `[missile+0x64] == 1` (and `[missile+0xa8] <= 0`).
  - In `KMissle::CheckCollision` (`0x005e93ec..0x005e9403`), the missile snaps to the hit NPC only when `[missile+0x64] == 0`; piercing missiles (`[missile+0x64] == 1`) skip the hit-NPC snap.
- Effective contract: `missle_vanish_after_collide > 0` persists/pierces (`vanish_after_collide = false`, no hit-NPC snap), while `<= 0` or absent vanishes on collide (`vanish_after_collide = true`, snaps to hit NPC).

## Addendum (2026-12-11) — `S2C 0x76` (`U-22-67D-1`) & `S2C 0x7e` `CreateMissle2`

Verified in `z_unpacked.exe` (`19,681,280` bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`):

1. **`S2C 0x76` (`0x004e5dd0..0x004e5e0c` -> `0x004ef310..0x004ef33c`, resolving `U-22-67D-1`):**
   - Reads `param1: u16` at `+0x01` (`missile_id`) and `param2: u8` at `+0x03` (`active_count`), fetches `KMissleSet` via `0x004ae4d0` (`[core + 0x3f0998]`), and calls `0x004ef310(missile_id, active_count)`.
   - `0x004ef310` clamps `active_count >= 0` (`cmp [ebp+0xc], 0; setl bl; sub ebx, 1; and ebx, [ebp+0xc]`) and writes `map[missile_id] = active_count` into `std::map<int, int>` at `[KMissleSet + 0x4c]` via `0x00548520`. Cleared in `KMissleSet` destroy/reset (`0x004f4e91`, `0x004f4f46`, `0x004f53a3`).
   - Sole reader `0x0059dd80` (`GetCount(missile_id)`) is called once at `0x0059c3e3` (inside `0x0059c360..0x0059c449`), which compares `active_count >= max_count` (skill attrib `0x41`) and formats the TCVN3 warning string at `0x0091eea8` (`"Trong cùng thời điểm, số lượng bẫy không thể vượt quá %d"`) to UI channel `0x28` (`0x0040a900`). It does not mutate live missile slots, map tiles, or NPC entities.
2. **`S2C 0x7e` tail (`0x004e5892..0x004e5b45` -> `KSkill::CreateMissle2` `0x0059abe0`):**
   - `byte_param2` (`+0x14`) toggles bit `0x400` on NPC attr `0xc1` (`0x004e5892..0x004e58fb`).
   - `0x004e59d6..0x004e5a28` checks existing `[npc + 0x33f0]` slot liveness (`[missile + 0x28] == [npc + 0x33f0]`), skipping `CreateMissle2` (`0x004e5a12..0x004e5a18`, `je 0x4e5b42`) while the existing slot is still active and resetting `[npc + 0x33f0]` to `-1` if no longer active; when `related_npc` (`[ebp-0x8]`) is resolved (`0x004e5a2b`), it calls `KSkill::CreateMissle2(skill_level, mps_x, mps_y, related_id, related_npc_idx, dir, life_percent)` (`0x0059abe0`) and binds `[npc + 0x33f0] = missile_idx`, `[missile + 0x54] = npc_idx` (`0x004e5a78 -> 0x00422b50`, `[npc + 0x8]`, initialized to `-1` at `0x0059aafe`), `[missile + 0x58] = npc_dw_id` (`0x004e5aa9 -> 0x007b4a60`, `[npc + 0x4]`, matching `SetNpcId` `0x00470a20`, initialized to `0` at `0x0059aaf4`), and `[npc + 0x38e0] = current_frame + [missile + 0x04] - [missile + 0x7c]`.
