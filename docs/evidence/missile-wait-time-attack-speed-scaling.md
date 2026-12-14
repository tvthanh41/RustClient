# Evidence: Missile `MissleWaitTime` & Cast Frame Attack/Cast Speed Scaling

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Date:** 2026-12-14
- **Confidence:** `observed` (disassembly of `z_unpacked.exe`, PE constant reads, frame-by-frame analysis of `Original.mp4` vs `Client.mp4`, and Rust source audit); `derived` (exact `cbtest` live `cast_speed` value in `Client.mp4` inferred from hit delta `+0.448s..+0.578s`)
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x0059a7d0 --stop-address=0x0059a870 z_unpacked.exe` (`KSkill::CreateMissle` wait scaling)
  - `objdump -d -M intel --start-address=0x0059db60 --stop-address=0x0059dbe0 z_unpacked.exe` (`KNpc::GetBurstSpeedRate` / `GetAnkyloseSpeedRate`)
  - `objdump -d -M intel --start-address=0x004a31e0 --stop-address=0x004a3280 z_unpacked.exe` & `--start-address=0x004a3860 --stop-address=0x004a3b20` (`KNpc::DoAttack` speed-rate setup)
  - `objdump -d -M intel --start-address=0x004a6ae0 --stop-address=0x004a6b40 z_unpacked.exe` (`KNpc::OnAttack` release-frame scaling)
  - `objdump -d -M intel --start-address=0x0059ad3f --stop-address=0x0059ad7a z_unpacked.exe` (`KSkill::Load` `Type` normalization)
  - `objdump -d -M intel --start-address=0x0059ce90 --stop-address=0x0059d4f0 z_unpacked.exe` (`KSkill::GetScaledBurstOrAnkylose`)
  - `objdump -d -M intel --start-address=0x005e7a7e --stop-address=0x005e7d45 z_unpacked.exe` (`KMissle::Activate` / `OnWait`)
- **Used by:** [TASK-22-92A](../tasks/FEAT-22/Task-22-92A.md), [TASK-22-92B](../tasks/FEAT-22/Task-22-92B.md)

---

## 1. Visual & Timing Comparison (`Original.mp4` vs `Client.mp4`)

Casting **"Lục Hợp Quyền Pháp"** (`skill_id = 110`, Missile `67`, `MissleWaitTime = 12`, `BurstTime = 18`, `ValidObject = 456` / `0x1C8`, `AutoExplode = 0`, `CollisionSFX = 丐帮\306_c(六合拳法).3e`, `VanishSFX = ""`):

| Observation | `Original.mp4` (Legacy Client) | `Client.mp4` (Rust Client) |
| :--- | :--- | :--- |
| Targets tested | `Bò Tỉ Khâu` (`4831 Kháng`, 1-hit kill) and `Bò Ảo Đạo` (`20715 Kháng`, 1-hit kill) | `Bò Tỉ Khâu` (`4831 Kháng`, 1-hit kill `-4391`) |
| Cast start -> damage & death (`S2C 0x35` + `S2C 0x26 cmd=8`) | Orange `306_c(六合拳法).3e` burst appears simultaneously with damage/death on both targets | Cast starts at `t = 0.88s`; `-4391` and death animation begin at `t = 1.38s` (`+0.50s` = ~9 ticks); mob is already dead on the ground by `t = 1.55s` (`+0.67s` = tick 12) |
| Client Missile `67` `CheckCollision` wake tick | Scaled by `[KNpc+0x3424] / 100.0` (wakes on tick 8–9, `+0.44s..+0.50s`, while target is still alive) | Unscaled `wait_ticks = 12 - 1 = 11` -> `Wait -> Fly` on tick 11, first `CheckCollision` on **tick 12 (`+0.667s`)** |
| Result | `CheckCollision` matches alive enemy (`0x08 & 0x08 != 0`) -> `Collision` -> `306_c(六合拳法).3e` plays | Target is already in `NpcDoing::Death` (`RAW_DOING_5`) -> `evaluate_conditional_peace` returns `0x20` (dead enemy) -> `(0x20 & 0x08) == 0` -> collision fails -> tick 13 expires to `Vanish` (`VanishSFX = ""`) -> orange VFX silently dropped |

This matches the 2026-12-12 live wire capture of 12 casts of Skill `110` lv 6 in [skill-vfx-systemic-remediation-audit.md](skill-vfx-systemic-remediation-audit.md) (Addendum), where the server delivered `S2C 0x35` + `S2C 0x27` at **`+0.448s..+0.578s` (ticks 8–10)** after `C2S 0x23`. Existing Rust test `real_pak_luc_hop_quyen_phap_110_spawns_missile_67_at_target_collides_and_emits_306_c` passed only because the target remained alive at default 100% speed through tick 12.

---

## 2. Legacy Binary Findings (`z_unpacked.exe`)

### 2.1 `KNpc::GetBurstSpeedRate` & `KSkill::CreateMissle` Wait-Time Scaling

| Symbol / Role | VA Range | Observed Behavior |
| :--- | :--- | :--- |
| `KNpc::GetBurstSpeedRate()` | `0x0059db60..0x0059db93` | If `[KNpc+0x108] == 0x0e` (kind 14), returns `1.0f`; otherwise returns `(float)((double)[KNpc+0x3424] / 100.0)` (`ds:0x00860e60 = 100.0`). |
| `KNpc::GetAnkyloseSpeedRate()` | `0x0059dba0..0x0059dbd3` | Same check on `[KNpc+0x108] == 0x0e`, reading `[KNpc+0x3428] / 100.0`. |
| `KSkill::CreateMissle` wait scaling | `0x0059a7d8..0x0059a864` | Let `raw_wait = level_data.m_nMissleWaitTime ([skill + level*0x164 + 0x198]) + ComputeGenerateWaitOffset(0x59bf10)`. If `raw_wait < 0`: `m_nStartLifeTime ([+0x60]) = 0`. Else if `fSpeed > 0.0` (`ds:0x00864900 = 0.0`): `m_nStartLifeTime = (int)((double)raw_wait / (double)fSpeed)` (truncated via `_ftol2_sse` `0x007aa370`). Else: `m_nStartLifeTime = 0`. Finally (`0x0059a84f..0x0059a864`): if `m_nStartLifeTime > 1`, `m_nStartLifeTime -= 1`. |
| `KMissle::Activate` & `OnWait` | `0x005e7a7e..0x005e7ba5`, `0x005e7d0c..0x005e7d3f` | `OnWait` checks `m_nCurrentLife ([+0x7c]) >= m_nStartLifeTime ([+0x60])` -> calls `InitFly` (`0x5e7d50`) and `BeginFly` (`0x5e84f0`), then `Activate` increments `m_nCurrentLife++` (`0x5e7b92`). First `OnFly`/`CheckCollision` runs on tick `m_nStartLifeTime + 1`. Rust's `MissileEngine::step_tick` (`age += 1` before `age >= wait_ticks`) matches this tick count 1-to-1 once `wait_ticks` is speed-scaled before `spawn`. |

### 2.2 `KNpc::DoAttack` Speed-Rate Setup (`[KNpc+0x3424]` / `[KNpc+0x3428]`)

| Path | VA Range | Observed Behavior |
| :--- | :--- | :--- |
| Remote NPC (`GetSlotIndex() != 1`) | `0x004a3202..0x004a3254` | `[KNpc+0x3424] = ((param4 >> 16) & 0xff) * 10`; `[KNpc+0x3428] = ((param4 >> 24) & 0xff) * 10` (`param4` is `[KNpc+0x33b0]` from `S2C 0x26`). |
| Local player (`GetSlotIndex() == 1`) | `0x004a3995..0x004a3a65` | `S2C 0x26 cmd=3` is skipped for local player (`0x004e5120..0x004e51db`). Calls `scaled_burst = KSkill::GetScaledBurstOrAnkylose(npc->m_dwID, level, 0, -1)` and sets `[KNpc+0x3424] = (scaled_burst > 0) ? (int)((double)base_burst_time / (double)scaled_burst * 100.0) : 0`. Same pattern for `[KNpc+0x3428]` using `is_ankylose = 1` and `base_ankylose_time`. |
| Local total & release frame | `0x004a3aab..0x004a3b16`, `0x004a6af9..0x004a6b32` | `KNpc::DoAttack` (`0x004a3a9c..0x004a3b16`) computes `[KNpc+0x38f4]` (`total_frames`) as `(burst_speed_rate > 0 ? base_burst_time * 100 / burst_speed_rate : 0) + (ankylose_speed_rate > 0 ? base_ankylose_time * 100 / ankylose_speed_rate : 0)`, and `OnAttack` (`0x004a6af9..0x004a6b32`) computes `release_frame = base_burst_time * 100 / [KNpc+0x3424]` (when `[KNpc+0x3424] > 0`). |

### 2.3 `KSkill::GetScaledBurstOrAnkylose` (`0x0059ce90..0x0059d4f0`)

Signature: `int KSkill::GetScaledBurstOrAnkylose(int npc_id, int level, int is_ankylose, int base_time_override)`.

- **PE Float/Double Constants:**
  - `ds:0x00860e60` = `100.0` (`f64`)
  - `ds:0x008660c0` = `18.0` (`f64`)
  - `ds:0x00885158` = `1.2000000476837158` (`f64`, promoted `1.2f`)
  - `ds:0x00885150` = `0.05000000074505806` (`f64`)
  - `ds:0x0088514c` = `0.05f` (`f32`)
- **Level Defaults (`0x0059b209..0x0059b273`):**
  - `[skill + level*0x164 + 0xc4]` (`skill_burst_speed_percent`) defaults to **`100`** (`0x64`).
  - `[skill + level*0x164 + 0xc8]` (`skill_ankylose_speed_percent`) defaults to **`100`** (`0x64`).
- **Branch Matrix (`fRate` starts at `1.0f` at `0x0059cf49`):**
  1. **Non-local (`GetSlotIndex() != 1`, `0x0059cf56`):** jumps to `0x0059d3e8` and sets `fRate = (is_ankylose == 0) ? npc->GetBurstSpeedRate()` (`0x0059db60`) `: npc->GetAnkyloseSpeedRate()` (`0x0059dba0`).
  2. **Normal/basic attack (`[skill+0x14] == 0`, normalized `Type == 0`, `0x0059cf62..0x0059d04e`):** `KSkill::Load` (`0x0059ad42..0x0059ad77`) normalizes raw `skills.txt` `Type` (`-1 -> 0`, then `% 100`) into `[skill+0x14]`; Rust's `SkillDef::skill_type` stores the raw column (`-1` for basic attacks like Skill `1`/`2`).
     - If `[KNpc+0x108] == 0x0d` (kind 13), `fRate = 1.0f`.
     - Else reads `attr[0x2d]` (`S2C 0x34` tag `0x1f`, `attack_speed`, see [f3-attribute-pad-and-hud-zorder.md](f3-attribute-pad-and-hud-zorder.md) Addendum 2 §1):
       `fRate = ((double)attack_speed / 100.0) * ((double)base_time / 18.0)` (divided by `1.2` when weapon/crit check at `0x0059d02a..0x0059d045` triggers).
  3. **Martial arts skill (`[skill+0x14] != 0`, `0x0059d053..0x0059d312`):**
     - When `is_ankylose == 0` and `skill_burst_speed_percent >= 0`:
       - `slow_bonus = (attr[0x97] < 0) ? -attr[0x97] : 0` (`0x0059d093..0x0059d0c1`).
       - `bonus = player_skill_speed_bonus + attr[0x92]` (`attr[0x92]` = `S2C 0x34` tag `0x42`, `Tốc độ xuất chiêu` / `cast_speed`, see [f3-attribute-pad-and-hud-zorder.md](f3-attribute-pad-and-hud-zorder.md) Addendum 2 §1; `0x0059d27a..0x0059d290`).
       - `fRate = (float)((double)(skill_burst_speed_percent + slow_bonus + bonus) / 100.0)` (`0x0059d2b4..0x0059d2df`).
     - When `is_ankylose == 1` and `skill_ankylose_speed_percent >= 0`:
       - Same formula using `skill_ankylose_speed_percent` (`+0xc8`) and `attr[0xa2]` (`0x0059d295..0x0059d30f`).
     - Negative `skill_burst_speed_percent` / `skill_ankylose_speed_percent` (`0x0059d317..0x0059d3e6`): reads `attr[0x93]` / `attr[0x98]`.
  4. **Per-skill bonus (`0x0059d40c..0x0059d488`):** when `is_ankylose == 0`, scans `attr[0x153..=0x157]` for matching `skill_id` in high 16 bits and adds `(i16)(val & 0xffff) / 100.0` to `fRate`.
  5. **Floor & `Style1` override (`0x0059d48a..0x0059d4b7`):**
     - If `fRate < 0.05`: `fRate = 0.05f`.
     - If `[skill+0x1c]` (`Style1`, verified in [skill-cooldown-clock-sweep.md](skill-cooldown-clock-sweep.md) Addendum) is `3` or `7`: `fRate = 1.0f`.
  6. **Ceiling return (`0x0059d4ba..0x0059d4e9`):**
     - `raw = (f32)(base_time as f64 / fRate as f64)`; `trunc = raw as i32`; returns `if raw > trunc as f32 { trunc + 1 } else { trunc }` (exact integer ceiling).

**Concrete Skill `110` (`Lục Hợp Quyền Pháp`) Example:**
- `skill_type != 0`, `BurstTime = 18`, `MissleWaitTime = 12`, `skill_burst_speed_percent = 100`.
- At `cast_speed = 0`: `fRate = 1.0`, `scaled_burst = 18`, `burst_speed_rate = 100`, `scaled_wait = 12` -> `wait_ticks = 11` -> `CheckCollision` on tick 12.
- At `cast_speed = 40` (`+40%`): `fRate = 1.4`, `scaled_burst = ceil(18 / 1.4) = 13`, `burst_speed_rate = (18.0 / 13.0 * 100.0) as i32 = 138`, `scaled_wait = (12.0 / 1.38) as i32 = 8` -> `wait_ticks = 7` -> `CheckCollision` on **tick 8 (`+0.444s`)** — BEFORE `Bò Tỉ Khâu` dies at tick 9 (`+0.50s`).

---

## 3. Rust Codebase Audit

1. `crates/jx2-world/src/entity.rs` (`WorldEntity`): has `stat_sync.combat_attrs.attack_speed` (`S2C 0x34` `0x1f`, `attr[0x2d]`) and `cast_speed` (`S2C 0x34` `0x42`, `attr[0x92]`), but lacks `burst_speed_rate: i32` (`[KNpc+0x3424]`). `[KNpc+0x3428]` (`ankylose_speed_rate`) is deferred to `U-22-92-2` until an animation playback consumer exists.
2. `crates/jx2-world/src/sync.rs` (`apply_attack_cast_state`): decodes `action_rate = ((decoded.param4 >> 16) & 0xff) * 10` for `release_frame` only; discards it without storing `burst_speed_rate` on `WorldEntity`. (`((decoded.param4 >> 24) & 0xff) * 10` for `[KNpc+0x3428]` is deferred per `U-22-92-2`).
3. `crates/jx2-world/src/world.rs` (`WorldState::spawn_skill_missiles`): passes raw unscaled `base_wait.saturating_add(extra_wait)` to `MissileEngine::spawn`, ignoring `[KNpc+0x3424]`.
4. `crates/jx2-app/src/game_session.rs` (`GameSession::request_cast`): uses raw unscaled `combat_row.burst_time` and `combat_row.ankylose_time` and never computes or stores `burst_speed_rate` / `ankylose_speed_rate` on the local player entity.

---

## 4. Recorded Unknowns

- **`U-22-92-1` (Secondary speed modifiers, deferred):** `attr[0x97]` / `attr[0x98]` (slow debuff), `attr[0x93]` / `attr[0xa2]` (negative-percent/ankylose speed), `attr[0x153..=0x157]` (per-skill speed bonus), and `0x0048bac0` (player book/item speed bonus) are not yet decoded from `S2C 0x34` into `CombatAttrSync`. Owned by future combat-attribute parity work; default to `0` in `TASK-22-92A`/`TASK-22-92B` (`// TODO(FEAT-22-92-U1)`).
- **`U-22-92-2` (`[KNpc+0x3428]` `ankylose_speed_rate` playback consumer, deferred):** Legacy `KNpc::DoCast` animation playback speed (`0x004a1a43`) and `GetAnkyloseSpeedRate` (`0x0059dba0`, called at `0x00593f36`, `0x0059d3fe`) read `[KNpc+0x3428]`. Because Rust's animation/recovery playback does not consume `ankylose_speed_rate` yet (and `GameSession::request_cast` folds `scaled_ankylose` directly into `total_frames`), do not add an unread `ankylose_speed_rate` field to `WorldEntity` (Quality Gate §2.4).
