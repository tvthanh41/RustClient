# Evidence: `Type == 20` Rush (`KSkill::OnRush`) & `FollowingSkillID` Chain (`30235 -> 993`)

- **Binary (Client):** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Binary (Server):** `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin` — 25,399,296 bytes — SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`
- **Client PAK / Server Data:** `Client-2021-Offline-Original\data\{shiina.pak, script.pak, image.pak}` (under `EopiVip.ini`) & live VM GameServer (`skills.txt`, `skill_res.txt`, `missles.txt`, `book.txt`, `混沌冲刺.lua`, `混沌镇岳掌.lua`)
- **Live Capture:** User video (`20261215-0359-52.4278613.mp4`) + `Client-2021-Offline-Original\logs\jx2-client.log` (`2026-12-15T03:59:52..04:00:05Z`, `cbtest` on map `Vương Mẫu Động -1` targeting `Thiên Độc Vũ`)
- **Date:** 2026-12-15
- **Confidence:** **observed** (disassembly of `z_unpacked.exe` and `SO2GameSvrD_unpacked.bin`, PAK extraction, live server tables, client log); **derived** (video frame/log correlation and Rust root-cause mapping)
- **Reproduce:**
  - Client: `objdump -d --start-address=0x0040c798 --stop-address=0x0040c88b z_unpacked.exe`, `0x004a3920..0x004a3bd0`, `0x004a5a00..0x004a5c00`, `0x004a6780..0x004a6b55`, `0x004ac150..0x004ac238`, `0x005948b2..0x00594960`, `0x0059c660..0x0059c902`, `0x0059d317..0x0059d406`
  - Server: `objdump -D -b binary -m i386:x86-64 --adjust-vma=0x400000 --start-address=0x5b880c --stop-address=0x5b9f60 SO2GameSvrD_unpacked.bin`, `0x5bed80..0x5bef40`, `0x5bfcb6..0x5c0150`, `0x6a1eac..0x6a2557`, `0x6a9a50..0x6a9de0`
- **Used by:** TASK-22-99A, TASK-22-99B, TASK-22-99C

---

## §1 Skill `30235` & Follow-Up Skill `993` Data Matrix (Observed)

Verified identical across `shiina.pak` (`settings.pak` matches), `script.pak`, and live VM GameServer:

| Field | Skill `30235` (`[Bí Điển] Hỗn Độn Trấn Nhạc Chưởng`) | Skill `993` (`Trấn Nhạc Chưởng Pháp`) |
| :--- | :--- | :--- |
| `Type` | `20` (`0x14`, Rush/Dash — 29 skills in `skills.txt`) | `1` (Missile cast) |
| `Style1` / `Style2` / `Route` | `2` / `2` / `11` (Cái Bang Tịnh Y) | `2` / `2` / `11` |
| `TargetType` / `ValidObject` | `1` (Ground-only in `CanCast`) / `456` (`0x1c8`) | `1` / `456` |
| `WeaponLimit` / `HorseLimit` | `1` (bit 0 = gloves) / `1` (dismounted) | `1` / `1` |
| `UseRange` | `600` MPS | `96` MPS |
| `BurstTime` / `BurstSpeed` | `54` ticks / `-100` (unscaled fixed `1.0` rate) | `18` ticks / `200` (`9` ticks @ `200%`) |
| `AnkyloseTime` / `AnkyloseSpeed` | `0` / `0` | `0` / `0` |
| `MissleID` / `MissleWaitTime` / `MissleNum` | `0` / `0` / `0` | `105` (`LifeTime=2, Speed=16, CollidRange=5x5`) / `6` / `5` |
| `MisslesForm` / `RefFrame` / `GenOrder` / `GenData` | `0` / `0` / `0` / `0` | `4` / `1` / `2` / `2` (`SubSkill1ID = 994`) |
| `FollowingSkillID` / `BurstMode` / `TargetType` | `993` / `0` / `0` | `0` / `0` / `0` |
| `DefaultAttrib1` | `skill_cast_interval = 216` (12.0 s) | `skill_interrupt_rate = -55` |
| `LvlSetScript` | `\script\skill\秘籍武功\混沌冲刺.lua`: `cost_mana_point = 10`, **`skill_param1 = 100`** (dash speed MPS/tick), `damage_reserved = 2` (no real damage) | `\script\skill\秘籍武功\混沌镇岳掌.lua`: all `damage_life` (700% × 5), `damage_ignore_rebound_per`, `damage_interrupt_rate_add`, `state_slow` |
| `skill_res.txt` `AniBurstSkillNotOnHorse` | `舍身诀(刀)` — present in `image.pak` for `MA_STD` (`11,384 B`) & `MA_SUP` (`8,120 B`), **MISSING for `FM_SEX` & `FM_EFF`** (`cbtest` is female) | `六合拳法` — **present in `image.pak` for ALL 4 bodies** (`MA_STD` `84,762 B`, `MA_SUP` `96,620 B`, `FM_SEX` `84,762 B`, `FM_EFF` `111,866 B`) |
| `skill_res.txt` VFX & Sound | All SFX and sound columns **EMPTY** | `LauncherBurstSFX_1 = 秘籍\mj007_a(混沌五岳拳).3e` (`Pos = 1`), verified in `image.pak` at `\image\effect\sfx\秘籍\mj007_a(混沌五岳拳).3e` (`1,584 B`) |

---

## §2 Legacy `Type == 20` (`0x14`, Rush/Dash) Contract (Observed)

1. **`KNpc::DoAttack` entry cooldown & speed (`z_unpacked.exe 0x004a3957..0x004a3b71`; `SO2GameSvrD 0x5b971e..0x5b99bc`):**
   - For `Type == 20` (`0x14`) and `Type == 17` (`0x11`): records entry cooldown with **`action_offset = 0`** (not `total_frames`), because rush duration terminates early upon arrival or obstacle impact.
   - `KSkill::GetScaledBurstOrAnkylose` (`z_unpacked.exe 0x0059d317..0x0059d3e6`): when `BurstSpeed < 0` (loaded from `skills.txt` col 44 into `level_data+0xc4`, default `100` at `0x0059b211`), negates the value and divides by `100.0` (`f_rate = (-burst_speed) / 100.0`, bypassing `cast_speed`). For `30235`, `BurstSpeed = -100` -> `f_rate = 1.0`, `scaled_burst = 54`. For `993`, `BurstSpeed = 200` -> `f_rate = (200 + cast_speed) / 100.0`, `scaled_burst = 9` at `cast_speed = 0`.
2. **Per-tick `KNpc::OnAttack` -> `KSkill::OnBurst` (`0x005948c1`) -> `KSkill::OnRush` (`z_unpacked.exe 0x0059c660..0x0059c902`; `SO2GameSvrD 0x6a9a50..0x6a9de0`):**
   - Requires `m_Doing == 7` (`Attack`). If rooted (`attr[0xa8] & 2 != 0`), immediately calls `EndRushAndSnapToRelease` (`0x004ac150` / server `0x5ce32c`) and returns `0`.
   - Reads `skill_param1` (`+0x19c`, `100` for `30235`). If `skill_param1 < 0`, sets `allow_pass_target = true` and `speed = -skill_param1`; else `allow_pass_target = false` and `speed = skill_param1`.
   - Reads current facing `dir` (`KNpc::GetDir` at `0x0059c7b0`). Advances caster along `dir` via `KNpc::JumpMoveStep(dir, step_len, 0)` (`0x004a5a00` / server `0x5bc02c`, clamped to `<= 31` MPS per call):
     - Runs `speed / 31` full `31`-MPS substeps (`0x0059c7ec..0x0059c87f`), then one remainder substep of `speed % 31` MPS (`0x0059c884..0x0059c8f8`).
     - After each substep, if `!allow_pass_target`:
       - If `JumpMoveStep` succeeded and `GetDistance(caster, target) < 64` (`0x40` client `0x0059c852`/`0x0059c8d3`; `<= 0x3f` server `0x6a9d97`): calls `EndRushAndSnapToRelease` and returns `0`.
       - If `JumpMoveStep` returned `0` (obstacle blocked): calls `EndRushAndSnapToRelease` and returns `0`.
3. **`KNpc::EndRushAndSnapToRelease` (`z_unpacked.exe 0x004ac150..0x004ac238`; `SO2GameSvrD 0x5ce32c`):**
   - Computes scaled `release_frame = (base_burst_time * 100) / burst_speed_rate` (`0x004ac1a0..0x004ac1e9`).
   - Sets `cur_frame = release_frame` (`0x004ac1ef`).
   - Refreshes skill cooldown with `action_offset = total_frames - cur_frame` (`0x004ac1ff..0x004ac22b`).
   - On the same `KNpc::OnAttack` tick (`0x004a6b21..0x004a6b37`), `cur_frame == release_frame` immediately triggers `KNpc::DoCast()` (`0x004a3e50`); on the next tick (`0x004a681b -> 0x004a08b0`, `cur_frame >= total_frames` since `AnkyloseTime == 0`), `KNpc::OnAttack` enters the `FollowingSkillID` chain.

---

## §3 Legacy `FollowingSkillID` Chain Contract (Observed)

In `KNpc::OnAttack` (`z_unpacked.exe 0x004a681b..0x004a6a3c`; `SO2GameSvrD 0x5bedb2..0x5beecd`), once `cur_frame >= total_frames`:

1. Calls `OnStand()` (`0x004a25f0`), records `LastAttackSkillID`, then queries:
   - `following_id = skill->GetParam(0x13)` (`FollowingSkillID`; `993` on `30235`) — must be `> 0`.
   - `burst_mode = skill->GetParam(0x14)` (`FollowingSkillBurstMode`; `0` on `30235`) — must be `0` or `1` (`0x004a694b..0x004a6955`, server `0x5bedf6..0x5bee00`).
   - `target_type = skill->GetParam(0x15)` (`FollowingSkillTargetType`; `0` on `30235`).
2. If `target_type == 0` (`0x004a696d..0x004a6995`, server `0x5bee25..0x5bee56`), overwrites command `(nParamX, nParamY)` with caster's current `(mps_x, mps_y)`. Because `KNpc::DoAttack` skips rotating `dir` when `(target_x, target_y) == (caster_x, caster_y)` (`SO2GameSvrD 0x5b9b76..0x5b9b94`), the caster keeps facing the target direction established by `30235`.
3. Packs `nParamZ = (current_skill_level << 16) + following_id` (`0x004a699b..0x004a69ae`, server `0x5bee5c..0x5bee76`) and invokes `KNpc::DoAttack()` directly (`0x004a6a22` / server `0x5beeb1`).
4. **No extra C2S packet is sent** — both client and server execute the chain independently at `KNpc::OnAttack` completion, and server `KNpc::SetActiveSkill` (`0x5bff95..0x5c004c`) explicitly permits `FollowingSkillID` without requiring `993` in `m_SkillList`.
5. Right after `DoAttack()`, both client (`0x004a6a27..0x004a6a36`) and server (`0x5beeb6..0x5beec7`) decrement `cur_frame` by `1` because `KNpc::Activate` increments `cur_frame` at end-of-tick; in Rust's `step_entity_fsm` (which increments at tick start), setting `cur_frame = 0` gives identical tick-0 parity.

---

## §4 Legacy `TargetType == 1` Entity Right-Click Chase vs Cast-Time Resolution (Observed)

1. **`OperationRequest(2)` right-click (`z_unpacked.exe 0x0040c798..0x0040c862`):**
   - When right-clicking a non-self entity with any skill where `GetSkillType(skill_id) != 8` (including `Type == 20`, `TargetType == 1`), client stores `m_dwTargetNpcID = target->dw_id`, `m_nTargetNpcIdx = target_idx`, and calls `SetActiveSkill(skill_id, level)` (`0x004a7fd0`), handing control to the per-tick chase loop (`0x0058fcfe..0x0058ffdb`).
   - The chase loop chases toward `max(40, range * 2 / 3)` whenever `dist > UseRange`, and once `dist <= UseRange` emits `SendCommand(3, -1, target_dw_id, (level << 16) | skill_id, ...)` (`WireAttackTarget::EntityId(target_dw_id)`).
2. **`KSkill::CanCast` (`z_unpacked.exe 0x00598309..0x00598329` / `SO2GameSvrD 0x6a1eac..0x6a1eeb`):**
   - Only at cast execution time does `TargetType == 1` rewrite `nParamX == -1` (`EntityId`) to the target entity's **live** `(mps_x, mps_y)`. Direct ground clicks (`nParamX >= 0`) continue to clamp to `UseRange` (`0x00598867..0x0059891f` / server `0x6a2441..0x6a2545`).

---

## §5 Rust Defects & Video Incident Root-Cause Mapping (Derived)

1. **No `Type == 20` Rush movement (`crates/jx2-app/src/game_session.rs:7691-7707`, `crates/jx2-world/src/world.rs:2631-2698`, `sync.rs:1760-1796`):** Only `skill_type == 7 | 14` (leap) is handled. `30235` runs as a stationary 54-tick (`3.0 s`) `NpcCommand::Attack` with zero dash movement, no early stop at `< 64` MPS or obstacle, and wrong entry cooldown `action_offset = total_frames (54)` instead of `0`. Client/server positions diverge by `> 400` MPS, triggering `S2C 0x25` hard snaps (`jx2-client.log 03:59:58.012Z`: `old_mps=(53593, 102001) new_mps=(53281, 102468)`).
2. **`FollowingSkillID` dead data (`crates/jx2-combat/src/data/skill_def.rs:89`, `crates/jx2-world/src/world.rs:2671-2728`):** `FollowingSkillBurstMode` and `FollowingSkillTargetType` are not parsed; `following_skill_id` has zero production readers. Because `30235` has empty VFX/sound and `舍身诀(刀).ani` is absent for female bodies (`FM_SEX`/`FM_EFF`), failing to chain into `993` causes complete absence of `六合拳法` animation, `mj007_a(混沌五岳拳).3e` VFX, and `5× MissleID = 105` client missiles.
3. **`TargetType == 1` hostile entity right-click clamps & freezes stale coords (`crates/jx2-combat/src/validator.rs:310-318, 355-368`, `crates/jx2-app/src/game_session.rs:7112-7196, 7583-7588`):** `validate_cast` rewrites `Entity -> GroundMps` and clamps out-of-range hostile clicks to `UseRange` instead of chasing via `PendingChaseAttack`, and emits `WireAttackTarget::GroundMps` (stale snapshot) instead of `WireAttackTarget::EntityId` (`-1, dw_id`). Because `993`'s `MissleID = 105` has `LifeTime = 2, Speed = 16` (`~32` MPS punch), rushing to a clamped/stale point misses the moving mob (`Thiên Độc Vũ` stays `1276/1276`).
4. **Ignored `combat_row.burst_speed`/`ankylose_speed` and negative `BurstSpeed` math (`crates/jx2-app/src/game_session.rs:7609-7616`, `crates/jx2-combat/src/missile/engine.rs:1127-1129`, `crates/jx2-world/src/sync.rs:2112-2167`):** `request_cast_inner` defaults `burst_speed_pct`/`ankylose_speed_pct` to `100` without consulting `combat_row.burst_speed`/`ankylose_speed` (`30235`'s `-100` gets cast-speed-scaled; `993`'s `200` is ignored so `993` takes `18` ticks instead of `9`), `compute_scaled_burst_or_ankylose` hardcodes `1.0` instead of `(-skill_speed_percent) / 100.0`, and `apply_attack_cast_state` hardcodes `total_frames = release_frame + 4` instead of using `ankylose_time`.

### Recorded Unknowns
- **`U-22-99-1`** (deferred, non-blocking — owned by future `Type == 20` AoE task if needed): `KSkill::OnRush` (`0x0059c764..0x0059c7ad`) calls `ApplyAreaMagic` (`0x00596570`) every `skill_param2` (`+0x1a0`) ticks on skills with `skill_param2 >= 0` (`30235` has `skill_param2 == 0` and `damage_reserved = 2`; authoritative AoE damage is server-side).
