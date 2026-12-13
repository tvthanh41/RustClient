# Evidence: Khinh Công (`skill_id = 20`) & 3-Phase `Special1..Special3` Leap Trajectory

- **Binary & Tables:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - `D:\Games\Volam\Client-2021-Offline-Original\data\shiina.pak` (`\settings\skill\skills.txt`, `\settings\skill\skill_res.txt`)
- **Date:** 2026-12-11
- **Confidence:** `observed` (`objdump -d -M intel` disassembly + PAK TSV values + Rust source trace)
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  objdump -d -M intel --start-address=0x004a33d0 --stop-address=0x004a3400 $exe
  objdump -d -M intel --start-address=0x004a4550 --stop-address=0x004a4837 $exe
  objdump -d -M intel --start-address=0x004a5a00 --stop-address=0x004a5b20 $exe
  objdump -d -M intel --start-address=0x004a61d0 --stop-address=0x004a6524 $exe
  objdump -d -M intel --start-address=0x004aa380 --stop-address=0x004aa613 $exe
  objdump -d -M intel --start-address=0x004a1753 --stop-address=0x004a1826 $exe
  ```
- **Used by:** [TASK-22-62A](../tasks/FEAT-22/Task-22-62A.md), [TASK-22-62B](../tasks/FEAT-22/Task-22-62B.md), [TASK-22-84](../tasks/FEAT-22/Task-22-84.md)

---

## 1. Legacy Skill `20` ("Khinh công") Data

- **`skills.txt` (Skill `20`):**
  - `Type = 7` (`skill_type == 7`), `TargetType = 1` (Ground-only), `HorseLimit = 1`, `CastInCity = 1`, `ValidObject = 2`, `UseRange = 600`
  - `BurstTime = 8`, `BurstSpeed = 30`, `AnkyloseTime = 8`, `AnkyloseSpeed = 20`
  - `DefaultAttrib1 = cost_stamina_point_pk (5)`, `DefaultAttrib2 = skill_cast_interval (9)`
- **`skill_res.txt` (Skill `20`):**
  - `AniPlaySpeed = 100`, `AniBurstSkillNotOnHorse = 轻功-跃起`, `AniEndSkillNotOnHorse = Khinh công-Lạc Địa`

---

## 2. `KNpc::DoAttack` Leap Branch & 3-Phase Trajectory Partition

1. **Dispatch (`0x004a33dd..0x004a33f4`):** Inside `KNpc::DoAttack` (`0x004a2f00`), before entering `Attack (7)`, if `skill_type == 7` (ground leap) or `skill_type == 14` (`0x0e`, targeted leap), `DoAttack` calls `KNpc::DoSpecial1` (`0x004a4230..0x004a471c`) and returns.
2. **Destination & trajectory init (`0x004a4550..0x004a4709`, `KNpc::InitLeapTrajectory` `0x004aa380..0x004aa613` — see also [`npc-duration-and-cooldown-audit.md`](npc-duration-and-cooldown-audit.md) §1):**
   - Queries `up_frames = ISkill(0x10)` (`BurstTime`), `down_frames = ISkill(0x11)` (`AnkyloseTime`), `speed = ISkill(0x0e)` (`BurstSpeed`). Returns `0` if `speed == 0`.
   - Computes 2D `dist` to target (`0x00422de0`):
     - `threshold = (up_frames - 5) * speed + (down_frames - 5) * speed`
     - If `dist <= threshold`: `mid_frames = 0`, `up_frames = down_frames = dist / (2 * speed) + 5`
     - Else: `mid_frames = (dist - threshold) / speed + 1`
   - Writes `[npc+0x391f] = speed`, `[npc+0x391c] = up_frames`, `[npc+0x391d] = mid_frames`, `[npc+0x391e] = down_frames`, `[npc+0x3920] = dir64`, sets `total_frames = up_frames`, and enters `SetDoing(0xe)` (`Special1`).

---

## 3. 3-Phase Tick Movement (`OnSpecial1..3`) & Obstacle Sub-Stepping

| State (`NpcDoing`) | Handler VA | Movement & Transition Behavior |
| :--- | :---: | :--- |
| `Special1` (`14` / `0xe`) | `0x004a61d0..0x004a62bb` | Frames `0..5` wind-up (stationary). Frames `>= 5` advance by `speed` in `dir64` via `0x004a5a00` (clamped sub-steps `<= 31` MPS). When `cur_frame >= total_frames`: transitions to `Special2` (`0x004a4720`) if `mid_frames > 0`, else `Special3` (`0x004a4770`). |
| `Special2` (`15` / `0xf`) | `0x004a62c0..0x004a6383` | Advances every tick by `speed` in `dir64` via `0x004a5a00`. On completion transitions to `Special3` (`0x004a4770`). |
| `Special3` (`16` / `0x10`) | `0x004a6390..0x004a6524` | On entry (`0x004a47b5..0x004a47ea`), `skill_type == 14` teleports via `0x0050f2e0`. Advances while `cur_frame <= total_frames - 5` (last 5 frames are landing recovery). On completion starts cooldown (`0x0051a7b0` for `skill_type == 7` at `0x004a63fd`) and returns to `Stand`. |
| `JumpMoveStep` | `0x004a5a00..0x004a5b20` | Sub-steps `<= 31` (`0x1f`) MPS along `dir64` checking jumpable barriers; if blocked (`eax == 0`), clamps `cur_frame = total_frames` to finish the phase. |

---

## 4. 3D Animation Mapping (`KNpc::Paint` `0x004a1753..0x004a1826`, jump table `0x004a2574`)

- `Special1 (14)` (`0x004a1753`): plays `KSkillRes::GetAniName(mounted, skill_id, stage=0)` (`AniBurstSkillNotOnHorse` = `轻功-跃起`).
- `Special2 (15)` (`0x004a17b1`): holds the airborne animation without resetting it.
- `Special3 (16)` (`0x004a17c9`): plays `KSkillRes::GetAniName(mounted, skill_id, stage=1)` (`AniEndSkillNotOnHorse` = `Khinh công-Lạc Địa`).

---

## 5. RustClient Defect Inventory

1. **`crates/jx2-combat/src/data/skill_def.rs:65-86` (`SkillCombatRow`):** Drops `BurstSpeed` (col 44) and `AnkyloseSpeed` (col 46).
2. **`crates/jx2-app/src/game_session.rs:7065-7161` (`GameSession::request_cast`):** Sends `NpcCommand::Attack` (`target_mps = None`) for all skills including `skill_type == 7 | 14`, leaving the player stationary locally while `C2S 0x23` leaps them on the server.
3. **`crates/jx2-world/src/sync.rs:1500-1542` (`on_npc_command_sync`):** Routes remote/echoed `skill_type == 7 | 14` attacks to stationary `NpcCommand::Attack`; `cmd_kind == 0x07` (`1585-1594`) drops `(param_x, param_y)` and calls `NpcCommand::Action { doing: Jump }`, immediately resetting to `Stand` on the next tick.
4. **`crates/jx2-world/src/world.rs:1895-2162` (`step_entity_fsm`):** `Special1 | Special2 | Special3` have `is_movement = false` and never sub-step horizontally or chain phases (`TODO(FEAT-13-07-LEAP)` at line `2015`).
5. **`crates/jx2-world/src/sync.rs:1167-1190` (`on_npc_pos_min_sync`):** Local `snap_threshold = 400` MPS hides server-side leaps `<= 400` MPS when local prediction is missing.
6. **`crates/jx2-world/src/render_bridge.rs:976-1079` & `visual_action.rs:111-119`:** `Special1..=Special3` map to `LogicalAction::CritAttack` instead of `AniBurst*` / airborne hold / `AniEnd*` for `active_cast`.

---

## Addendum (2026-12-13)

- **Correction to §5 item 3 (`cmd_kind == 0x07`):** Disassembly of `z_unpacked.exe` (`KNpc::ProcessCommand` `0x0049f6b0`, `0x004a5720..0x004a5821`, `OnDoing` table `0x008733f8`, and `KNpc::Paint` `0x004a2574`) proves that `S2C 0x26` `cmd_kind == 5`, `6`, and `7` are **stationary combat reactions** (`m_Doing = 2, 3, 4` → `0x004a6b60` countdown → `OnStand`, painting actions `0x5` Hurt, `0x6` Dodge, `0x7` Block/Defend) and do **not** read `(param_x, param_y)` as leap coordinates. Routing `cmd_kind == 0x07` to `NpcCommand::Jump { target_mps_x, target_mps_y }` in `TASK-22-62A` caused live combat rubberbanding toward `(0, 0)` and player action lockout. See [`s2c-0x26-combat-reaction-rubberbanding.md`](s2c-0x26-combat-reaction-rubberbanding.md) and `TASK-22-84`.

## Addendum (2026-12-13) — Command dispatch review

### Skill types and wire commands

The first addendum reversed the action names for commands 6 and 7 and overstated the incident attribution. Use the [verified command mapping and incident limits](s2c-0x26-combat-reaction-rubberbanding.md#verified-command-mapping) for [TASK-22-84](../tasks/FEAT-22/Task-22-84.md), including the command 5 attack exception. The movement fit supports a possible cause. The live packet values remain unknown.

The distinction in §2 stands. In the binary identified above, `objdump -d -M intel --start-address=0x004a33dd --stop-address=0x004a33f9 $exe` shows the attack branch comparing **skill types** 7 and 14 before calling `0x004a4230`. At `5a3c9c9`, `jx2-world/src/sync.rs::on_npc_command_sync` selects `NpcCommand::Leap` for qualifying decoded attacks, separately from its erroneous **command** 7 jump branch. Preserve the skill path when correcting the command.

### Skill 20 resources and phase boundaries

- **Observed, §§1 and 4** — The literal GBK animation keys in row ID 20 are `轻功-跃起` and `轻功-落地`. The Vietnamese landing label above is a translation and will not resolve as the resource key. Both archives below agree on the listed skill values, including burst speed 30 and ankylose speed 20. The trajectory calculation uses the former for both moving legs.
- **Reproduce** — Under the client data directory in the header, verify with `Get-FileHash -Algorithm SHA256 shiina.pak,settings.pak`. Read `\settings\skill\skills.txt` and `\settings\skill\skill_res.txt` with `jx2_vfs::PakArchive::read_file_by_hash` (respectively `0x0de8e5e0` and `0xe3181eca`). The table gives decimal byte offsets of the member data. For a command-line check, use the [archive reader example](s2c-0x26-combat-reaction-rubberbanding.md#resource-checks) with the skill hashes and select the row by ID instead of truncating to nine lines. Decode the tab-separated animation cells on the row with first column `20` as GBK.

| Archive | Bytes | SHA-256 | Skills offset | Resources offset |
| --- | ---: | --- | ---: | ---: |
| `shiina.pak` | 38,487,530 | `d7b30c79486689b0d2fe1b668b5d41124a241e1261b6d0db5107e8896eaaff8b` | 2211867 | 35294108 |
| `settings.pak` | 2,494,662 | `8ec328874c16c1c8bb1f9aa32e5f2e70e23cbe96e637a4087437e7adff249154` | 2123758 | 2208005 |

- **Observed, §§2–4** — Use the header's disassembly commands plus `objdump -d -M intel --start-address=0x004a08b0 --stop-address=0x004a08d8 $exe`. Completion tests `cur_frame >= total_frames` before movement. At `0x004a620d` the wind-up excludes frame 5, so movement may start at 5. At `0x004a47b5..0x004a47ea` the type 14 reposition call also requires `[npc+0x4c] == [npc+0x3434]`. Type 14 skips ordinary landing movement at `0x004a6462`. For other types the upper bound is inclusive at `total_frames - 5`. The two paint calls push the constant skill ID 20 and stages 0 and 1 (`0x004a1790..0x004a17a7`, `0x004a1806..0x004a181d`). The middle branch skips the lookup. An airborne hold is the inferred visual effect.
- **Source scope, §5** — The defect inventory describes `0b37efb` before `c548802` and `39e9aaf`. Compare `git diff 0b37efb 39e9aaf -- crates/jx2-combat/src/data/skill_def.rs crates/jx2-app/src/game_session.rs crates/jx2-world/src`. The local 400 MPS threshold applies to the maximum absolute axis delta. Region, flag or attribute gates can also cause smaller snaps (`sync.rs:1239–1243` at `5a3c9c9`). Check current skill presentation with `cargo test -p jx2-world --test leap_skill_tests world_render_bridge_resolves_skill_20_special1_holds_special2_and_switches_special3 -- --exact`.
