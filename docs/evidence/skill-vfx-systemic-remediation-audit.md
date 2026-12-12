# Evidence: Skill VFX & Missile Simulation Systemic Remediation Audit

- **Binary:** `z_unpacked.exe` (`19,681,280` bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) and `SO2GameSvrD_unpacked.bin` (`25,399,296` bytes, SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`)
- **Date:** 2026-12-12
- **Confidence:** `observed` (disassembly of `z_unpacked.exe` and `SO2GameSvrD_unpacked.bin`, PAK extraction from `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` and `D:\Games\Volam\Dev2021\GameServer2021\data\settings_s.pak`, and Rust source audit); `U-22-72-1` recorded explicitly as unresolved pending live capture on `192.168.45.130`.
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  objdump -d -M intel --start-address=0x0059a270 --stop-address=0x0059abe0 $exe
  objdump -d -M intel --start-address=0x005e7a7e --stop-address=0x005e8622 $exe
  objdump -d -M intel --start-address=0x005e8a20 --stop-address=0x005e8b80 $exe
  objdump -d -M intel --start-address=0x005e8cf0 --stop-address=0x005e9484 $exe
  objdump -d -M intel --start-address=0x005e9f00 --stop-address=0x005ea415 $exe
  objdump -d -M intel --start-address=0x004e59d6 --stop-address=0x004e5d60 $exe
  objdump -d -M intel --start-address=0x0045cd00 --stop-address=0x0045d660 $exe
  objdump -d -M intel --start-address=0x0046b000 --stop-address=0x0046b230 $exe
  # Server ELF64 (`SO2GameSvrD_unpacked.bin`) ranges disassembled with Capstone CS_MODE_64:
  # 0x64ae3e..0x64af60 (SendMissleSync), 0x68f220..0x68f285 (AutoExplode loader),
  # 0x6a5482..0x6a54c0, 0x6a8886..0x6a8e08, 0xe2494c..0xe24a1c (OnFly), 0xe27224..0xe272c8 (OnCollision)
  ```
- **Used by:** [TASK-22-72A](../tasks/FEAT-22/Task-22-72A.md), [TASK-22-72B](../tasks/FEAT-22/Task-22-72B.md), [TASK-22-72C](../tasks/FEAT-22/Task-22-72C.md)

---

## 1. Verified Systemic Defects

| # | Systemic Defect | Affected Scope | Rust Anchors | Legacy Binary Anchors | Owning Task |
| :-: | :--- | :--- | :--- | :--- | :--- |
| 1 | Missing `KMissle::InitFly` (`Wait -> Fly` re-tracking & mounted `+35` height), missing `OnFly` periodic events (`missle_fly_timing_skill_id` `0x4b` / `missle_fly_timing_cycle` `0x4c`) & `Type == 4` child skills (`param1`/`param2`), plus 7 dropped Lua missile overrides | All `MissleWaitTime > 0` entity-targeted/follow skills (`1,170 / 1,214` missile skills), all `Type == 4` missiles (`141`, `450..454`), and Lua-overridden `height`/`z_speed`/`z_accel`/`param1..2`/`move_kind`/`valid_object` skills | `crates/jx2-combat/src/missile/engine.rs` (`ActiveMissile`, `MissileSpawnParams`, `step_tick`), `crates/jx2-combat/src/data/skill_level.rs:61,129-154`, `crates/jx2-world/src/world.rs:3040-3149` | `KMissle::InitFly` `0x005e7d50..0x005e84d5`, `KMissle::OnFly` `0x005e8a20..0x005e8b42`, `KSkill::CreateMissle` `0x0059a368..0x0059a635`, `SO2GameSvrD 0xe24f26..0xe250ae` | `TASK-22-72A` |
| 2 | Non-local missile collision fails with `ViewerCounterpartView::Unavailable` -> `ConservativeUnknown` -> `false` for `0x7e`/`0x40`/direct spawns, `0x24` provisional updates, and unbound local player | Remote player & monster missiles whose launcher was spawned via `S2C 0x7e`, `S2C 0x40`, direct `WorldState::spawn*`, or upgraded via `S2C 0x24` duplicate path, plus local player before `bind_local_player_counterpart` | `crates/jx2-world/src/world.rs:194-240`, `crates/jx2-world/src/relation.rs:553-602`, `crates/jx2-world/src/sync.rs:887-893, 1323, 1404, 1420` | `KMissle::CheckCollision` `0x005e8cf0..0x005e9484` | `TASK-22-72B` |
| 3 | `S2C 0x2b` (`apply_s2c_sync` / `on_missile_sync`) hardcodes `dir: 0`, drops Lua `SkillMissileOverrides`, omits `tracing::debug!` drop diagnostics, and defers `consume_chained_skill_events` | All server-spawned / late-synced `S2C 0x2b` missiles with directional `.3e` or Lua `SKILL_LEVEL_MISSLE_ATTRIB` overrides | `crates/jx2-combat/src/missile/engine.rs:334-409`, `crates/jx2-world/src/sync.rs:350-379` | `S2C 0x2b` `0x004e5b60..0x004e5d50`, `0x0059ab20..0x0059abe0` | `TASK-22-72B` |
| 4 | `S2C 0x7e` unconditionally replaces active linked missiles (resetting `.3e` `phase_start_tick` to `0ms`), shares `by_net_id` with `S2C 0x2b`/`0x75`, and leaks on NPC `S2C 0x29` removal / death | All `S2C 0x7e` NPC-linked / ground-aura / Kind14 trap missiles (`Type == 1` + NPC-linked hazards) | `crates/jx2-world/src/sync.rs:1348-1393`, `crates/jx2-combat/src/missile/engine.rs:165, 266-271`, `crates/jx2-world/src/world.rs:2161-2198, 2237-2239` | `KNpc::NpcMedSync` `0x004e59d6..0x004e5b45` (`0x004e5a12..0x004e5a18` skip-while-active guard) | `TASK-22-72C` |

---

## 2. Detailed Binary & Rust Evidence

### Defect 1 — `KMissle::InitFly`, `OnFly`/`Type == 4` Periodic Child Skills, and Dropped Lua Overrides (`TASK-22-72A`)
- **`KMissle::InitFly` (`z_unpacked.exe 0x005e7d50..0x005e84d5`):**
  - `0x005e7d69..0x005e7d91`: resolves launcher (`[m+0x44]`); if missing, returns `false` -> `OnVanish(bForce=1)` (`0x005e7d33`).
  - `0x005e7d9a..0x005e7e8e`: when `KSkill::GetAttr(0x1d) == 3`, reads parent/launcher live MPS and shifts `(m.x, m.y)` by `(cur_mps - orig_mps)`.
  - `0x005e7f10..0x005e8179`: when entity-targeted (`[m+0x4c] > 0`):
    - Missing/dead/wrong-subworld target returns `false` (`0x005e7f68`) -> `OnVanish(bForce=1)`.
    - `move_kind == 0` (`0x005e7fb2..0x005e8023`): teleports `(m.x, m.y)` to live target MPS `(tx, ty)`.
    - `move_kind == 1 | 3` (`0x005e8028..0x005e8091`): recomputes `m.dir` (`[m+0x40]`) from current missile MPS to `(tx, ty)` when distinct from original `(target_x, target_y)`, else copies launcher facing (`0x0048fa70`). Does **not** translate `(m.x, m.y)`.
  - `0x005e817e..0x005e82ad`: when not entity-targeted (`[m+0x4c] <= 0`), if `KSkill::GetAttr(9) != 0`, reads live MPS of launcher `[m+0x44]` and shifts `(m.x, m.y)` by `(cur_launcher_mps - orig_launcher_mps)`.
  - `0x005e82ad..0x005e82df`: `move_kind == 2` reverses `m.dir` (`(dir + 32) & 63`). Note: Rust `engine.rs:256-258` currently applies this reversal in `spawn()`, whereas legacy applies it in `InitFly` (for `wait_ticks == 0`, `spawn()` runs `InitFly` semantics immediately).
  - `0x005e8498..0x005e84d5`: for `Type == 0`, if launcher has ride-horse state (`0x00422620(2) != 0`), adds `+35` (`0x23`) to `m.height` (`[m+0x08]`).
  - Rust gap: `ActiveMissile` and `MissileSpawnParams` lack `missle_reference_frame`, `follow_launcher`, `initial_launcher_mps`, `launcher_mounted`, and `step_tick` (`engine.rs:442-452`) transitions `Wait -> Fly` without invoking `InitFly` re-tracking or checking target liveness.
- **`OnFly` Periodic Event & `Type == 4` Child Spawner (`z_unpacked.exe 0x005e8a20..0x005e8b42`, `SO2GameSvrD 0xe24f26..0xe250ae`):**
  - `0x005e8a20..0x005e8ab2`: during `OnFly`, queries `KSkill::GetAttr(0x4b)` (`onfly_skill_id`) and `KSkill::GetAttr(0x4c)` (`onfly_interval`); if both `> 0` and `age % attr_0x4c == 0`, invokes `KSkill::OnEvent(0, level, missile)` (`0x005993c0`).
  - `0x005e8ab2..0x005e8b42`: if `missile_type == 4` and `param1 > 0` (`[m+0x18]`) divides `age`, unpacks `param2` (`[m+0x1c]`): `skill_id = (param2 >> 16) & 0xffff`, `skill_level = param2 & 0xffff`, looks up `GetSkill(skill_id, skill_level)`, and calls `KSkill::Cast` (`0x00598c10`) at the missile's current MPS.
  - Rust gap: `MissileDef::param2` (`missile_def.rs:28, 270`) is parsed but not stored on `ActiveMissile` (`engine.rs:81-114`), and `step_tick` (`engine.rs:453-559`) handles neither `attr 0x4b/0x4c` nor `missile_type == 4`.
- **Lua Overrides Already Parsed in `skill_level.rs:61, 129-154` vs Ignored in `world.rs:3040-3149`:**
  - `crates/jx2-combat/src/data/skill_level.rs:140-141` already parses `"missle_fly_timing_skill_id"` (`0x4b`) and `"missle_fly_timing_cycle"` (`0x4c`), plus `"missle_height"` (`:143`), `"missle_z_speed"` (`:145`), `"missle_z_acceleration"` (`:146`), `"missle_param1"` (`:151`), `"missle_param2"` (`:152`), `"missle_move_kind"` (`:153`), and `"skill_valid_object"` (`:61`).
  - `crates/jx2-world/src/world.rs:3119-3149` defines `pub(crate) struct SkillMissileOverrides` reading only 8 of these keys and dropping the remaining 8 (`0x4b`, `0x4c`, `missle_height`, `missle_z_speed`, `missle_z_acceleration`, `missle_param1`, `missle_param2`, `missle_move_kind`, plus `skill_valid_object` at `world.rs:3079`).

### Defect 2 — Non-Local Missile Collision (`ViewerCounterpartView::Unavailable`, `TASK-22-72B`)
- **Code trace (`world.rs:194-240`, `relation.rs:553-602`, `sync.rs:887-915, 1323, 1404, 1420`):**
  - Fresh `S2C 0x24` spawns (`sync.rs:897, 915`) already call `world.mark_counterpart_verified_absent(key)` and therefore evaluate `VerifiedAbsent` -> `Raw(8)` (not `Unavailable`).
  - However, `verified_absent_counterparts` is **not** populated for: (a) `S2C 0x7e` spawns (`sync.rs:1323`), (b) `S2C 0x40` spawns (`sync.rs:1404, 1420`), (c) direct `WorldState::spawn` / `spawn_from_setting_idx` calls, or (d) `S2C 0x24` updates on an already-provisional `dw_id` (`sync.rs:887-893`). Also `set_local_player` without `bind_local_player_counterpart` (`world.rs:2210`) clears `verified_absent_counterparts` while `local_counterpart` stays `None`.
  - Any missile whose launcher (or Kind `4/7/13/14` linked/master entity) hits `ViewerCounterpartView::Unavailable` triggers `relation.rs:593, 599` (`RelationOutcome::ConservativeUnknown` -> `raw_value() == None` -> `false`).

### Defect 3 — `S2C 0x2b` (`apply_s2c_sync` / `on_missile_sync`) Hardcoded Defaults & Silent Drops (`TASK-22-72B`)
- `crates/jx2-combat/src/missile/engine.rs:334-409` hardcodes `dir: 0` (`:387`) and `..Default::default()` (`:392`), dropping all `SkillMissileOverrides`.
- `crates/jx2-world/src/sync.rs:350-379` drops invalid `S2C 0x2b` packets silently (`local_player.is_none()`, `!is_valid_skill_level`, `!is_region_loaded`, `apply_s2c_sync(...) == None`) with zero `tracing::debug!` diagnostics, and calls `consume_missile_phase_sfx_events` (`:378`) without calling `consume_chained_skill_events`.
- Legacy `S2C 0x2b` gate parity (`0x004e5bc6..0x004e5bdf` -> `0x0046d118..0x0046d154`, `0x0059a2e5..0x0059a2f6`) confirms `is_valid_skill_level` and `missile_type != 1 && !launcher_exists` gates themselves are accurate and must not be relaxed.

### Defect 4 — `S2C 0x7e` Linked Missile Overwrite, Namespace Collision & Despawn Leak (`TASK-22-72C`)
- Legacy `KNpc::NpcMedSync` (`z_unpacked.exe 0x004e59d6..0x004e5b45`):
  - `0x004e5a12..0x004e5a18`: checks `[npc+0x33f0]`; if pointing to an active missile, skips `CreateMissle2` (`0x0059abe0`) so the `.3e` clock continues smoothly.
  - `0x004e5a78..0x004e5b45`: binds `[npc+0x33f0] = missile_idx`, `[missile+0x54] = npc_idx`, `[missile+0x58] = npc_dw_id`.
- Rust (`sync.rs:1361-1389`, `engine.rs:165, 266-271`, `world.rs:2161-2198, 2237-2239`):
  1. Unconditionally calls `world.missiles.spawn(...)` on every `S2C 0x7e`, overwriting the slot and resetting `phase_start_tick = current_tick` (`elapsed_ms = 0.0`).
  2. Stores `net_id: Some(p.id)` (NPC `dw_id`) in `MissileEngine::by_net_id`, colliding with `S2C 0x2b`/`0x75` `missile_id`s.
  3. Neither `WorldState::remove_entity` (called by `S2C 0x29` `on_npc_remove_sync`, `sync.rs:1774-1779`) nor NPC death (`world.rs:2237-2239`, via `S2C 0x26` cmd `0x08` / `S2C 0x2a`) removes linked missiles.

---

## 3. Disproved / Eliminated Hypotheses (Do Not Re-Investigate)

### Previously Verified Eliminated Items
- **`custom_camp` uninitialized:** Verified initialized to `Some(0)`.
- **`world.set_vfs` missing:** Verified called in `WorldSimulation::new`.
- **Local `0x03` attack overwritten by `S2C 0x26`:** Verified `local_player_accepts_command(0x03) == false`.
- **Terrain depth occluding `.3e`:** Verified `render_scene_queue` clears `depth_view` to `1.0` after terrain pass.
- **`SubSkill1ID` / `SubSkill2ID` client-spawned:** Disassembly of `0x0046c6b4..0x0046c920` confirms `SubSkill1ID`, `SubSkill2ID`, `NextSkillID`, and `FollowingSkillID` only populate `KSkillManager` reverse-lookup owner maps (`+0xe4`, `+0x104`); they are server-driven.

### Claims Disproved by 2026-12-12 Audit
- **`MissleWaitTime` off-by-one `Fly` lifetime truncation (DISPROVED):**
  - `z_unpacked.exe` (`KSkill::CreateMissle` `0x0059a849..0x0059a8be`, `KMissle::Activate` `0x005e7a7e..0x005e7ba5`, `KMissle::OnWait` `0x005e7d0c..0x005e7d31`, `KMissle::OnFly` `0x005e85d0..0x005e8618`) and `SO2GameSvrD_unpacked.bin` (`0xe23b05`, `0xe249a0..0xe249b3`) **both** decrement `m_nWaitTime > 1` by `1`, compute `m_nLifeTime = base_lifetime + wait_ticks`, run `DoFly` on the `OnWait -> Fly` transition tick, increment `m_nCurrentLife` (`+0x7c` / `+0x88`) at the end of `Activate`, and test `m_nCurrentLife >= m_nLifeTime` at the start of `OnFly` — producing `base_lifetime - 1` `OnFly` ticks (`1` for `LifeTime=2`, `0` for `LifeTime=1`) for both `wait_ticks == 0` and `wait_ticks > 0`. Rust `engine.rs:242-253, 439-467` matches legacy 1:1.
- **`NpcDoing::Special1..3` leap burst SFX / missiles (DISPROVED):**
  - `z_unpacked.exe 0x004a1753..0x004a17c9` is inside `KNpc::Paint` calling `0x00463760` (`GetSkillActionName` for leap action `0x14`), **not** burst SFX (`0x0046dbb0`) or `KSkill::Cast` (`0x00598c10`). Neither `DoSpecial1..3` (`0x004a4230..0x004a4850`) nor `OnSpecial1..3` (`0x004a61d0..0x004a6524`) spawns burst SFX or missiles, and all three `Type == 7 | 14` skills in `shiina.pak` (`20`, `151`, `2006`) have empty `MissleID` and empty `LauncherBurstSFX`.
- **`WorldGpuRenderer::append_missile_sprites` `rotate_by_dir = true` on `move_kind == 0` (NO-OP IN PRODUCTION):**
  - `WorldRenderBridge::collect_missiles` (`crates/jx2-world/src/render_bridge.rs:1153`, sole production constructor of `MissileRenderDescriptor`) already sets `dir: if m.move_kind != 0 { m.dir } else { 0 }`, and `evaluate_3e_emitter_quads` (`crates/jx2-screens/src/world_renderer.rs:617`) computes `let effective_dir = if rotate_by_dir { dir } else { 0 };`.

---

## 4. Empty-Ground `Lục Hợp Quyền Pháp` (`skill_id = 110`, Missile `67`, `306_c`) Proof & Unknown `U-22-72-1`

### Observed Client & Server Disassembly (`z_unpacked.exe` + `SO2GameSvrD_unpacked.bin` + Live PAKs)
1. **Live Client PAKs (`D:\Games\Volam\Client-2021-Offline-Original\data\*.pak`):**
   - `shiina.pak`, `settings.pak`, `settings_c.pak`: Skill `110` (`MissleID=67`, `MissleWaitTime=12`, `MissleReferenceFrame=1`, `MisslesForm=1`, `MissleNum=1`, `ValidObject=456`, `LvlSetScript=\script\skill\丐帮净衣\六合拳法.lua`); Missile `67` (`Type=0`, `LifeTime=2`, `Height=60`, `Speed=60`, `CollidRangeW=9`, `CollidRangeH=9`, `AutoExplode=""`, `MoveKind=1`).
   - `update_c.pak` (`missles.txt` row `67`, `110.lua`): `LifeTime=2, Height=60, Speed=0, CollidRangeW=7, CollidRangeH=7, AutoExplode="", MoveKind=0`; `SKILL_LEVEL_MISSLE_ATTRIB = {}` (whereas `script.pak` `110.lua` has `missle_vanish_after_collide = 1`, `missle_damage_interval = -1`).
   - `missle_res.txt` row `67` (identical in all 4 PAKs): `FlySFX=""`, `CollisionSFX="丐帮\306_c(六合拳法).3e"`, `VanishSFX=""`, `FlySound="丐帮\六合拳法C.wav"`, `LightRadius=150`, `LightColor=4294914560` (`0xFFFFA000`, orange).
2. **`z_unpacked.exe` exhaustive callers of `KMissle::OnCollision` (`0x005e9f00`) — 6 total:**
   - `0x005e860c` (`KMissle::OnFly` expiry, `0x005e85f0..0x005e8618`): strictly gated on `cmp DWORD PTR [eax+0x50], 0; je 0x5e8611` (`AutoExplode != 0`; `"AutoExplode"` loader at `0x0046b1a5..0x0046b1c7` pushes default `0`).
   - `0x005e8859`, `0x005e896a`, `0x005e89fd` (`KMissle::OnFly` step loop): only reached when `KMissle::CheckAndStep` (`0x005e8b80..0x005e8cf0`) returns `1` via `KMissle::CheckCollision` (`0x005e8cf0..0x005e9484`) hitting an NPC matching `ValidObject & 0x000e_203e` (`0x08` hostile-only for Skill `110`).
   - `0x004e5ce7` (`S2C 0x2b` `0x004e5b60..0x004e5d50`) and `0x0059abb7` (`S2C 0x2b -> KSkill::CreateMissle`, `0x0059ab20..0x0059abe0`).
   - Also `KMissleRes::PlaySFX` (`0x0045cf10`) has only 5 callers (`0x005e8545` `DoFly`, `0x005e8b64` `OnFly`, `0x005e9f93` `OnCollision`, `0x005ea2e5` `OnVanish`, `0x005ea5b4` `Paint`); `OnVanish` (`0x005ea230`) renders `VanishSFX` (`""` on Missile `67`), never `CollisionSFX`.
3. **`SO2GameSvrD_unpacked.bin` exhaustive callers of `KMissle::OnCollision` (`0xe27224`) & `SendMissleSync` (`0x64ae3e`):**
   - `AutoExplode` loader (`0x68f22b..0x68f255`) defaults to `0`, and `KMissle::OnFly` (`0xe249cc..0xe24a01`) uses the identical `[rax+0x50] != 0` gate.
   - `KMissle::OnCollision` (`0xe27224`) has 4 callers (`0xe249fc`, `0xe24ccd`, `0xe24e26`, `0xe24ecd`) and **never** sends `S2C 0x2b`.
   - `SendMissleSync` (`0x64ae3e`, builds 21-byte `S2C 0x2b`) has only **3 callers** in the entire server binary: `0x6a54aa` (strictly gated on `missile_type == 1`), `0x6a8df9` (inside `0x6a8886`, trap disarm/detonate), and `0x6ced46` (region sync). Therefore, stock `SO2GameSvrD_unpacked.bin` does **not** send `S2C 0x2b` (`phase == 2`) for `Type == 0` Missile `67` on empty ground.

### Explicit Unknown `U-22-72-1` (Empty-Ground `Lục Hợp Quyền Pháp` Orange AoE)
- **Status:** Not yet observed in live capture; **cannot** occur from the inspected `z_unpacked.exe` + `SO2GameSvrD_unpacked.bin` + local PAKs (confirmed by 2 independent methods: full `.text` `E8` call-site scans on both client and server binaries plus raw PAK extraction across all archives).
- **Hypotheses for why the original live client on `192.168.45.130` (`Vo Lam 2 Offline 2022 - Shiina Eopi.ova`) displays the orange ground AoE on empty ground:**
  1. Live VM server binary or server `settings/skill/missles.txt` (`192.168.45.130`) differs from `SO2GameSvrD_unpacked.bin` / local PAKs (e.g., sets `AutoExplode = 1`, `Type = 1`, or emits `S2C 0x2b`/`0x7e` on cast/impact).
  2. Packed `z.exe` in `Client-2021-Offline-Original` carries a runtime/mod difference vs `z_unpacked.exe`.
  3. The visible orange glow on empty ground comes from `missle_res.txt` row `67`'s dynamic point light (`LightRadius=150`, `LightColor=0xFFFFA000`, `0x0045d68f..0x0045d761`, tracked as `U-VFX-2` in `skill-missile-spawn-collision-and-3e-parity.md`) rather than `306_c(六合拳法).3e`, OR `306_c` is triggered via a hook/patch.
- **Verification Plan:**
  1. Enable `tracing::debug!` drop logging in `WorldSyncHandler::on_missile_sync` (`TASK-22-72B`) so any `S2C 0x2b` packet from `192.168.45.130` is immediately observable in `jx2-client.log`.
  2. Capture a live `pcap` (or attach Frida to `z.exe` hooking `0x005e9f00` `OnCollision`, `0x004e5b60` `S2C 0x2b`, `0x004e5640` `S2C 0x7e`, and `0x0045cf10` `PlaySFX`) during an empty-ground cast of Skill `110` on `192.168.45.130`, then append the observed finding as a dated addendum here before implementing any empty-ground fallback.

---

## Addendum (2026-12-12) — Resolution of `U-22-72-1` (Collision-Only Verified)

- **Confidence:** `observed`
- **Closure Status:** `U-22-72-1` is **closed**. Client disassembly (`z_unpacked.exe`), live VM server audit (`SO2GameSvrD`), live port `6666` wire capture, and original-client live re-verification agree 100%: `Type == 0`, `AutoExplode == 0` missiles (`skill_id = 110`, Missile `67`) play `CollisionSFX` (`丐帮\306_c(六合拳法).3e`) **strictly on valid target collision**, never on empty ground and never via `S2C 0x2b`. Do **not** add an empty-ground fallback.

### Independent Verification Evidence
1. **Live VM Server Audit (`$VM_GAMESERVER_DIR`, connection details in gitignored `.vm-credentials.local`):**
   - `SO2GameSvrD` (`26,586,944` bytes, unpacked ELF64, SHA-256 `3f81cc902b03503a77588d1edc5eb8668b1065e62ad1aa2234cf512ba77488ce`): executable `PT_LOAD[0]` (`0x400000..0x1a1c72e`) matches local `SO2GameSvrD_unpacked.bin` across `352 / 354` 64 KiB chunks; the only code diff is `2` bytes at `VA 0x726c9f..0x726ca0` (`cmp eax, 0` → `cmp eax, 0x144`, unrelated to missiles). `AutoExplode` loader (`0x68f22b`, default `0`), `SendMissleSync` (`0x64ae3e`), `KMissle::OnFly` (`0xe2494c`, gate `0xe249e4`), and `KMissle::OnCollision` (`0xe27224`) are byte-for-byte identical.
   - `LD_PRELOAD` hooks in `run.sh` (`libequip_cd.so` hooking `0x9c1fec`; `libnpc_state_title.so` hooking `KNpc::Activate` at `0x5aa094`) do not touch missiles or `S2C 0x2b`.
   - `data/settings_s.pak` (`3,532,496` bytes, SHA-256 `3a738f52b39a45d730f98fe87464702c43b441109f93cafc7a4e1309185e5cb0`), loose `settings/skill/missles.txt` (row `67`: `Type=0`, `LifeTime=2`, `Speed=60`, `MoveKind=1`, `CollidRangeW/H=9`, `DamageRangeW/H=11`, `AutoExplode=""`), `settings/skill/skills.txt` (rows `110`, `239`), `settings/skill/missle_res.txt` (row `67`), `settings/skill/skill_res.txt` (row `110`), and `script/skill/丐帮净衣/六合拳法.lua` all match the local baseline.
2. **Live Wire Capture (`tcpdump -i ens33 -s 0 -U 'tcp port 6666'`, 120s, `4,523` packets, `523,560` bytes):**
   - Stream is plaintext (`WithIdentify4` C2S / `Standard4` S2C); `6,437 / 6,437` C2S bytes and `189,089 / 189,089` S2C bytes decoded with `0` framing errors.
   - Across `20` total skill casts — including **12 casts of Skill `110` (`Lục Hợp Quyền Pháp`, lv 6)** hitting 1–2 monsters each, plus Skills `105`, `111`, `112`, `334`, and `108` — the server emitted **0 `S2C 0x2b` (`MissileSync`)** and **0 `S2C 0x75` (`MissileRemove`)** packets.
   - Every Skill `110` cast transmitted only `S2C 0x26` (`cmd=3`, `skill=110`, `lv=6`, ground `(x, y)`), `S2C 0x72` (cooldown), and `S2C 0x34` (mana), followed `+0.448s..+0.578s` later on monster hit by `S2C 0x35` (`CombatHit`) + `S2C 0x27` (`NpcSecondarySync`) + `S2C 0x26` (`cmd=8`).
3. **Original Client Live Re-Verification (2026-12-12):**
   - Live testing in the original client confirmed the orange ground AoE (`丐帮\306_c(六合拳法).3e`) renders **only when a collision occurs**, not on empty ground.

---

## Addendum (2026-12-12) — Explicit Unknown `U-22-72-2` (`KSkill::GetAttr(9)` Follow-Launcher Column)

- **Confidence:** `unverified` (legacy `KMissle::InitFly` call site at `0x005e817e..0x005e82ad` is `observed`; `skills.txt` source column for `KSkill::GetAttr(9)` is not yet parsed in `crates/jx2-combat/src/data/skill_def.rs`).
- **Status:** Open. `WorldState::spawn_skill_missiles` (`crates/jx2-world/src/world.rs`) currently passes `follow_launcher: false` until the `skills.txt` column backing `KSkill::GetAttr(9)` is verified in `KSkill::Load` (`z_unpacked.exe`) and wired into `SkillCombatRow`.
- **Verification Plan:** Inspect `KSkill::Load` / `KSkill::GetAttr` in `z_unpacked.exe` to identify the exact `skills.txt` column name for attribute index `9`, parse it in `crates/jx2-combat/src/data/skill_def.rs`, and wire it into `WorldState::spawn_skill_missiles`.

