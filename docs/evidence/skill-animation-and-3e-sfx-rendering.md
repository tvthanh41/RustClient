# Evidence: Skill Caster Animation, `skill_res.txt` / `missle_res.txt` Path Resolution, and `.3e` SFX Format

- **Binaries & Corpus:**
  - `z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (JX2-VIP-2022 repack)
  - `represent3.dll` — `1,379,840` bytes — SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`
  - `D:\Games\Volam\Client-2021-Offline-Original\EopiVip.ini` PAK corpus (`shiina.pak`, `image.pak`, `update_c.pak`)
- **Date:** 2026-12-10
- **Confidence:** `observed` (`z_unpacked.exe` + `represent3.dll` disassembly, full PAK corpus census, Rust source trace)
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  $dll = "D:\Games\Volam\Client-2021-Offline-Original\represent3.dll"
  objdump -d -M intel --start-address=0x00462d40 --stop-address=0x00463260 $exe
  objdump -d -M intel --start-address=0x00463760 --stop-address=0x004638c5 $exe
  objdump -d -M intel --start-address=0x004aea40 --stop-address=0x004aea84 $exe
  objdump -d -M intel --start-address=0x004a1a0d --stop-address=0x004a23b8 $exe
  objdump -d -M intel --start-address=0x004fb590 --stop-address=0x004fb686 $exe
  objdump -d -M intel --start-address=0x005f2330 --stop-address=0x005f2540 $exe
  objdump -d -M intel --start-address=0x005f4290 --stop-address=0x005f441a $exe
  objdump -d -M intel --start-address=0x0045cf10 --stop-address=0x0045d500 $exe
  objdump -d -M intel --start-address=0x004673c0 --stop-address=0x004675c0 $exe
  objdump -d -M intel --start-address=0x004aa8e0 --stop-address=0x004aaac0 $exe
  objdump -d -M intel --start-address=0x10011750 --stop-address=0x10011c50 $dll
  objdump -d -M intel --start-address=0x10012570 --stop-address=0x10012de0 $dll
  ```
- **Used by:** [TASK-22-54A](../tasks/FEAT-22/Task-22-54A.md), [TASK-22-54B](../tasks/FEAT-22/Task-22-54B.md), [TASK-22-54C](../tasks/FEAT-22/Task-22-54C.md), [TASK-22-58A](../tasks/FEAT-22/Task-22-58A.md), [TASK-22-58B](../tasks/FEAT-22/Task-22-58B.md), [TASK-22-58C](../tasks/FEAT-22/Task-22-58C.md), R-15A, TASK-07-10-01..05

---

## 1. `KSkillRes` Layout & Caster Skill Animation (`z_unpacked.exe`)

- **`KSkillRes` record layout** (`stride = 0x13d8`, global `0x00aeb080`, loader `0x00462d40..0x00463260`):
  - `+0x04` (`i32`, default `100`): `AniPlaySpeed` (`0x004aea40`)
  - `+0x08` (`char[0x5a]`): `AniBurstSkillOnHorse` (`0x00864bd8`); `+0x62`: `AniEndSkillOnHorse` (`0x00864bf0`)
  - `+0xbc` (`char[0x5a]`): `AniBurstSkillNotOnHorse` (`0x00864c04`); `+0x116`: `AniEndSkillNotOnHorse` (`0x00864c1c`)
  - `+0x170` (`[6][0x50]`): `LauncherBurstSFX_1` (`0x00864c34`), `LauncherBurstSFX_2`, `LauncherEndSFX`, `TargetSFX` (`0x00864d00`), `PersistSFX_1` (`0x00864d1c`), `PersistSFX_2`
  - `+0x350` (`[6] i32`): `...Pos` (`0..=6`)
  - `+0x368` (`[3] i32`): `LauncherBurstSFXWaittime_1`, `_2`, `LauncherEndSFXWaittime`
  - `+0x374` / `+0x3c4` / `+0x414` (`char[0x50]`): `Blade`, `BladeAni`, `BladeMtl`
- **`KSkillRes::GetAniName(is_on_horse, skill_id, stage, out_buf)` (`0x00463760..0x004638c0`):**
  1. Reads `rec + 0x08 + (is_on_horse ? 0 : 0xb4) + stage * 0x5a` (`stage = 0` Burst, `1` End).
  2. If `out_buf[0] == '*'` (`0x2a`), strips `'*'` and returns verbatim (`0x004637de..0x004637fe`).
  3. Otherwise scans for first `'0'`, parses `N = atoi(after '0')`, and if `N > 0` replaces trailing digits with `rand() % N` (`0x00463803..0x004638a2`, e.g. `空手攻击03` -> `空手攻击00`/`01`/`02`).
- **`KNpc::UpdateAction` skill branch (`0x004a1a0d..0x004a2364`):**
  - Speed (`0x004a1a20..0x004a1a55`): `(AniPlaySpeed / 100.0) * (npc[+0x3428] / 100.0)`.
  - `|` weapon-variant split (`0x004a1aaa..0x004a1c5c`, delimiter `0x008732f0 = "|"`): selects variant by equipped weapon type.
  - `,` token split (`0x004a1c62..0x004a1f77`, delimiter `0x00873300 = ","`):
    - Normal attack (`style == 0`, `0x004a1c82..0x004a1cb2`): index `0` if crit (`[npc+0x342c] != 0`), else `1`.
    - `:` multi-phase combo (`buf[0] == ':'`, `0x004a1cb7..0x004a1e61`): strips `':'`, plays tokens sequentially as clip progress reaches `1.0` (`0x004a1e03`).
    - Self/target buff (`style == 0xb`, `0x004a1e63..0x004a1e9d`): index `0` if `target == self`, else `1`.
  - `0x005f4290` loads `<base_dir><part_action_dir>\<ani_name>.Ani` across slots `0..=3` for `type < 4`; if `SetActionByName` returns `< 0` while `doing == 7`, falls back to `"攻击00"` (`0x004fb645..0x004fb67b`).

---

## 2. Missile & Skill SFX Path Resolution (`z_unpacked.exe`)

- **Missile SFX (`0x0045cf10..0x0045d4f2`):**
  - Prepends literal `"\image\effect\sfx\"` (`0x00864850`) at `0x0045d021..0x0045d054`.
  - Phase `1` (Fly, `rec+0x04`), `2` (Collision, `rec+0x54`), `3` (Vanish, `rec+0xa4`): splits on `","` (`0x00864864`), selects 2nd token when `crit_flag` is nonzero, calls `g_pRepresent->CreateEffect(path)` (`0x0045d3b5`). Plays Fly with `loop = true` (`0x0045d16e`) and Collision/Vanish with `loop = false` (`0x0045d216`, `0x0045d2f3`).
- **Skill SFX (`KSkillRes::GetSFX`, `0x004673c0..0x004675c0`):**
  - Prepends `"\image\effect\sfx\"` (`0x00865274`) at `0x00467418` to `rec + idx * 0x50 + 0x170`, returning `Pos` (`+0x350`, `0..=6`) and `Waittime` (`+0x368` for `idx in 0..=2`).
  - Dispatched by `0x004aa8e0` (`stage 0`: indices `0, 1` `LauncherBurstSFX_1/2`; `stage 1`: `2` `LauncherEndSFX`; `stage 2`: `4, 5` `PersistSFX_1/2`) and `KMissle` (`0x005e8493`: `3` `TargetSFX`).

---

## 3. `.3e` Binary Format (`represent3.dll 0x10012570..0x10012dc8`)

`effect_media_t::LoadEmitter` (`0x10012570..0x10012dc8`):
- `emitter_type` (`[def+0x00]`) is `1..=6` (`1..=5` record size = **`144`** (`0x90`) bytes; `6` record size = **`440`** (`0x1b8`) bytes).
- **Common fields present for ALL 6 emitter types (`1..=6`):**
  - `+0x00`: `u8 emitter_type`
  - `+0x04..+0x24`: GBK emitter name (NUL-terminated)
  - `+0x24`: `[f32; 3]` base position offset (`0x10012a62`)
  - `+0x30`, `+0x34`: `f32 width`, `f32 height` scale factors (`0x1001294f`, `0x10012986`)
  - `+0x3c`, `+0x40`: `u32` primitive segment counts (`0x10012cf3..0x10012cfa`)
  - **`+0x44`: NUL-terminated GBK `.SPR` texture path — loaded unconditionally at `0x10012aef..0x10012aff` for ALL 6 emitter types (`1..=6`), NOT only type `6`!**
  - `+0x84`: `u32` flags / blend mode (`0x100125eb`)
  - `+0x88`: `f32` (`0x10012b18`); `+0x8c`: `u32` (`0x10012b2a`)
- **Extra fields for `emitter_type == 6` (3D Mesh emitter, `0x10012d63..0x10012dc4`):**
  - `+0x90` (160 B): 3D `.Mesh` virtual path
  - `+0x130` (136 B): optional `.Ani` virtual path

---

## 4. Real PAK Corpus Census (`EopiVip.ini`)

- **`shiina.pak:\settings\skill\skill_res.txt`:** `1,956` rows, `44` columns (`has_0`: `533`, `*prefix`: `498`, `comma`: `78`, `:prefix`: `50`, `pipe`: `2`). `SFXPos` distribution: `'1': 932`, `'2': 101`, `'0': 77`, `'6': 48`, `'4': 31`, `'3': 11`, `'5': 10`.
- **`shiina.pak:\settings\skill\missle_res.txt`:** `563` rows, `703` non-empty `.3e` cells (`8` comma-delimited).
  - Without `\image\effect\sfx\`: **`0 / 703` found**.
  - With `\image\effect\sfx\` + comma split: **`347 / 368`** unique missile `.3e` and **`411 / 442`** unique skill `.3e` found; all `758` parse cleanly (`"3de\0"`).
- **Emitter & `.SPR` coverage across all `758` `.3e` files:**
  - Emitter counts: `{6: 1781, 1: 1463, 5: 1215, 2: 785, 4: 508, 3: 29}`.
  - Restricting `+0x44` to `emitter_type == 6` fails `147 / 347` (`42.4%`) missile `.3e` and `177 / 411` (`43.1%`) skill `.3e` files.
  - Reading `+0x44` on all 6 types yields `1,050` unique `.SPR` paths, **`1,008 / 1,050`** found (`737` standard + `271` multi-fragment `0x10`, with `191+` multi-frame `.SPR`s).

---

## 5. RustClient Defect Inventory

| ID | File & Symbol | Root Cause |
| :--- | :--- | :--- |
| **C1** | `crates/jx2-combat/src/data/skill_def.rs` (`SkillResourceEntry`, `parse_skill_res`) | Drops cols 5–35 (`AniPlaySpeed`, `AniBurstSkill*`, `AniEndSkill*`, `LauncherBurstSFX*`, `LauncherEndSFX`, `TargetSFX`, `PersistSFX*`, `Blade*`, `Blur*`). |
| **C2** | `crates/jx2-world/src/fsm.rs` (`to_logical_action`), `render_bridge.rs` (`VisualRequestKey`), `player_visual.rs`, `npcres.rs` | `Attack \| Cast \| SpecialSkill` all collapse to `LogicalAction::Attack1`; players always play weapon default `Attack1` (or stand on mount). |
| **C3** | `crates/jx2-world/src/render_bridge.rs` (`reconcile_active_entities`) | `Attack -> Cast` keeps identical `VisualRequestKey` (no `AniEnd*`, no re-cast reset); missing faction `.ani` blacklists entity instead of falling back. |
| **V1** | `crates/jx2-screens/src/world_renderer.rs` (`resolve_missile_texture`) | Fails on `703 / 703` `missle_res.txt` cells (no `\image\effect\sfx\` prefix, no `,` split) -> always renders flat `24x24` `missile_phase_fallback_color` square (`texture_id = 0`). |
| **V2** | `crates/jx2-render/src/fx.rs` (`Effect3eFile::parse`, `EffectEmitterDef`) | Reads `+0x44` `spr_path` only when `emitter_type == 6`; drops `spr_path` for `1..=5`, and omits `+0x24/+0x30/+0x84` and type-6 `+0x90/+0x130`. |
| **V3** | `crates/jx2-screens/src/world_renderer.rs` (`append_missile_sprites`, `upload_spr_frame0`) | Renders only first emitter's static SPR frame 0; ignores multi-emitter composition, `.3e` keyframe tracks, and multi-frame `.SPR` animation. |
| **V4** | `crates/jx2-screens/src/world_renderer.rs` (`WorldGpuRenderer::render_world`) | Unconditionally draws a hardcoded cyan spinning `BladeTrail` ribbon whenever `inputs.local_attacking` is true. |
| **V5** | `crates/jx2-world/src/world.rs`, `render_bridge.rs` | `MissleID == 0` skills emit zero VFX because `skill_res.txt` `Launcher*`/`Target*`/`Persist*` SFX are unimplemented. |
| **V6** | `crates/jx2-world/src/world.rs` (`spawn_pending_missiles`) | Always spawns 1 missile regardless of `MissleNum`/`MisslesForm` (already tracked as `U-1` in [missile-spawn-tick-and-presentation.md](missile-spawn-tick-and-presentation.md)). |
| **T1** | `crates/jx2-screens/tests/world_gpu_composite_tests.rs` | Bug-locking test used synthetic rooted `\effect\missile\bolt.3e` with `emitter_type == 6` only, masking V1 and V2. |

---

## 6. Unknowns

- **`U-SFX-1`:** Exact bone/socket or vertical Z mapping for `SFXPos` `0..=6` in `KNpcRes` effect slots (`0x00550be0..0x00551200`).
- **`U-SFX-2`:** Exact `+0x84` blend flags and 3D primitive mesh geometry for runtime types `0..=5` (`represent3.dll 0x10011c00..0x10012560`).
- **`U-SFX-3`:** `Blade` / `BladeAni` / `BladeMtl` VFS path prefix and bone attachment (`z_unpacked.exe 0x004675e0`, `0x004f7400`).
- **`U-SFX-4`:** Normal-NPC (`type >= 4`) skill animation clip names vs `普通npc资源.txt`.

---

## Addendum (2026-12-10)

### 1. `.3e` Keyframe Track Mapping Correction (`represent3.dll`)
`represent3.dll` (`effect_media_t` track load & evaluation at `0x10011900..0x10011b3a`, `0x100125f4..0x10012620`, `0x10012888..0x100129da`, `0x100363a0..0x100363c2`, `0x10036460..0x10036750`, `0x10011480..0x100115ac`, `0x10055680..0x100556ca`) establishes the exact runtime semantics for Tracks 1, 3, and 4:
- **Track 1 (`emitter+0xe0`, currently named `EffectKeyTracks::scale_values` in `crates/jx2-render/src/fx.rs`, `f32`, default `0.0`):** Y-axis rotation angle (`D3DXMatrixRotationYawPitchRoll`), NOT scale. Emitters with Track 1 `0.0` or negative values are rotated, never culled.
- **Track 3 (`emitter+0x120`, currently named `EffectKeyTracks::velocity_values` in `fx.rs`, `[f32; 3]`, default `[1.0, 1.0, 1.0]`):** 3D scale track `[sx, sy, sz]` (`D3DXMatrixScaling`), multiplied by `base_size[0..2] * 0.5` for emitter types `0..=2` (`0x1001294f..0x1001299d`).
- **Track 4 (`emitter+0x0c`, currently named `EffectKeyTracks::alpha_values` in `fx.rs`, default `u32 = 1`):** Step-function visibility boolean (`values[i] != 0`, no linear interpolation between keyframes).

### 2. Additional Unknowns Extending §6
- **`U-SFX-5`:** Stage-2 persistent skill SFX lifecycle (`PersistSFX_1` / `PersistSFX_2` in `SkillResourceEntry::persist_sfx`, `z_unpacked.exe 0x004aa8e0`).
- **`U-SFX-6`:** Afterimage motion blur parameters (`BlurNum` / `BlurInterval` in `SkillResourceEntry::{blur_num, blur_interval}`).

---

## Addendum (2026-12-11) — Missile Terminal SFX Lifecycle, `U-SFX-5` (`S2C 0x27` `cmd_state=0x0b`), and 3D `.3e` Emitter Rendering

- **Binaries & Corpus:**
  - `z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - `represent3.dll` — `1,379,840` bytes — SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`
  - `D:\Games\Volam\Client-2021-Offline-Original\EopiVip.ini` PAK corpus (`684` unique `.3e`, `5,351` emitters, `0` DDS `.spr`)
  - Live log `D:\Games\Volam\Client-2021-Offline-Original\logs\jx2-client.log` (`0` texture fallback warnings)
- **Confidence:** `observed` (`objdump -d -M intel` disassembly, full PAK corpus scan, live log & Rust source audit)
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  $dll = "D:\Games\Volam\Client-2021-Offline-Original\represent3.dll"
  objdump -d -M intel --start-address=0x005e7a81 --stop-address=0x005e7ac0 $exe
  objdump -d -M intel --start-address=0x005e9f00 --stop-address=0x005ea415 $exe
  objdump -d -M intel --start-address=0x0045cf10 --stop-address=0x0045d3b5 $exe
  objdump -d -M intel --start-address=0x004a3db5 --stop-address=0x004a3e08 $exe
  objdump -d -M intel --start-address=0x0059a7d8 --stop-address=0x0059a8b9 $exe
  objdump -d -M intel --start-address=0x004e5270 --stop-address=0x004e52ef $exe
  objdump -d -M intel --start-address=0x0049dab4 --stop-address=0x0049dbce $exe
  objdump -d -M intel --start-address=0x004aa8e0 --stop-address=0x004aaf5c $exe
  objdump -d -M intel --start-address=0x004e3ec0 --stop-address=0x004e3f20 $exe
  objdump -d -M intel --start-address=0x10012570 --stop-address=0x10012dc8 $dll
  objdump -d -M intel --start-address=0x10036410 --stop-address=0x10036753 $dll
  objdump -d -M intel --start-address=0x1001eaa0 --stop-address=0x10020460 $dll
  ```
- **Used by:** [TASK-22-58A](../tasks/FEAT-22/Task-22-58A.md), [TASK-22-58B](../tasks/FEAT-22/Task-22-58B.md), [TASK-22-58C](../tasks/FEAT-22/Task-22-58C.md)

### 1. Missile Terminal SFX (`CollisionSFX`/`VanishSFX`) & Cast-Start `MissileWaitTime`
- `KMissle::Activate` (`0x005e7a81..0x005e7ac0`, jump table `0x005e7ba8`) dispatches `[this+0x80]`: `0` Wait (`0x005e7be0`), `1` Fly (`0x005e8590`), `2` Collision (`0x005e9fe0`), `3` Vanish (`0x005ea360`).
- `KMissle::OnCollision` (`0x005e9f00..0x005e9fdb`) sets `[this+0x80] = 2`, calls `KMissleRes::PlaySFX(this, stage=2, crit)` (`0x0045cf10` at `0x005e9f93`), and only calls `OnVanish(1)` (`0x005ea230`) if `PlaySFX` returns `false`.
- `KMissle::OnVanish` (`0x005ea230..0x005ea35b`) sets `[this+0x80] = 3`, calls `PlaySFX(stage=3)` (`0x005ea2e5`), and only deletes the missile (`0x004ae690` at `0x005ea326`) if `PlaySFX` returns `false`. Otherwise `OnVanishTick` (`0x005ea360..0x005ea415`) polls `[this+0x100]` vtable `+0x14` (`GetProgress()`) against `ds:0x00860e78` (`1.0f`) and deletes only once progress `>= 1.0`.
- `KMissleRes::PlaySFX` (`0x0045cf10..0x0045d3b5`) resets the `.3e` effect clock to `t = 0` on every phase change (`Fly`/`Collision`/`Vanish`) and on repeated `Collision` (`vtable+0x18` at `0x0045d01a`).
- `KNpc::DoAttack` (`0x004a3db5..0x004a3e08`) enters `KSkill::Cast` (`0x00598c10` -> `0x0059a270` `CreateMissle`) at cast **start** (tick 0), setting `wait_ticks = max(0, floor(MissileWaitTime / speed_ratio) - 1)` (`0x0059a84f..0x0059a864`) and `lifetime += wait_ticks` (`0x0059a8a7`), NOT after `BurstTime`.
- **Live Case Study (`Tuý Quyền` ID `112`):** `Burst1 = 丐帮\308_a(醉拳).3e`, `MissleID = 68` (`MissileWaitTime = 18`, `lifetime = 2`, `Fly = ""`, `Collision = ""`, `Vanish = 丐帮\308_a2(醉拳).3e` — the expanding red circle: `dur=1200ms`, E[0]/E[2] `type=1` XZ ground rings scaling `2.33 -> 4.79 -> 7.00` with red BGRA fading to `alpha=0` at `400ms`, E[1] `type=4` cylinder). Rust deleted Missile 68 after 1 tick while `WorldRenderBridge::collect_missiles` passed cumulative `m.age * 55.56ms = 1055.6ms` (`alpha=0`), double-waited `BurstTime + MissileWaitTime` (`36` ticks instead of `17`), and drew a flat 24×24 yellow fallback square for empty `FlySFX`.

### 2. `U-SFX-5` Resolved — Buff `PersistSFX_1/2` via `S2C 0x27` `cmd_state = 0x0b`
- `S2C 0x27` (`S2cNpcSecondarySync`, `0x004e5270`, registered at `0x004e1855`; skips local player only when `flag == 0` at `0x004e52b1..0x004e52bf`) dispatches to `KNpc::DoSecondaryCommand` (`0x0049d170`, jump table `0x0049eb70[10]` -> `0x0049dab4..0x0049dbce`):
  - `param1 = skill_id | (skill_level << 16)`.
  - `param2 != 0`: calls `KNpc::AddSkillEffect(stage=2, param1, 1.0f)` (`0x004aa8e0` at `0x0049db29`), looping `PersistSFX_1` (`4`) and `PersistSFX_2` (`5`) in `KNpc+0x34f0`, and records active entry in `KNpc+0x3380`.
  - `param2 == 0`: calls `KNpc::RemoveSkillEffect(stage=2, skill_id)` (`0x004aadb0` at `0x0049dbc9`) and erases from `KNpc+0x3380`.
- `S2C 0x72` (`0x004e3ec0`, 9 B seen in `jx2-client.log`) updates `KPlayer+0x528c` (`0x005a92f0`, 5-domain cooldown map), NOT buff SFX.
- **Rust defects:** `crates/jx2-world/src/sync.rs` (`on_npc_secondary_sync`) ignores `cmd_state = 0x0b`, and `SkillResourceEntry::persist_sfx` has zero callers.

### 3. `U-SFX-2` Resolved — `represent3.dll` `.3e` Emitter Types `1..=6`, Blend/Depth Flags & Timing
- **Corpus census (`684` `.3e`, `5,351` emitters):** `type=1` ground quad `1,336` (`25.0%`), `type=2` vertical quad `732` (`13.7%`), `type=3` sphere `28` (`0.5%`), `type=4` cylinder `458` (`8.6%`), `type=5` billboard `1,091` (`20.4%`), `type=6` 3D `.Mesh`+`.Ani` `1,706` (`31.9%` — including 4/6 of `308_a`, 100% of `307_a/b`, 100% of `301_b`, 100% of `302_b`, 5/10 of `003_b`). `0` DDS `.spr`; `5,215/5,323` `.spr` decode cleanly; `183` emitters culled by Rust's `scale_xyz[0] <= 0 || scale_xyz[1] <= 0`.
- **Runtime type & transform mapping (`0x10012570`, `0x10036410`, `0x1001eaa0..0x1001f381`):**
  - File `1 -> 1` (XZ ground quad via X-pitch `+π/2` `0x1011d4c0` + Track 1 Y-spin), `2 -> 0` (vertical quad), `3 -> 4` (sphere `0x10010e00`), `4 -> 3` (cylinder `0x100111e0`), `5 -> 2` (camera billboard `0x1001ebb0`), `6 -> 5` (3D `.Mesh` + `.Ani` `0x1001ef00`).
  - `base_size * 0.5` pre-multiplies Track 3 ONLY for file types `1, 2, 5`, NOT `3, 4, 6`.
- **`ApplyEmitterFlags` (`0x100202a0..0x10020451`, `+0x84`):**
  - `(flags >> 8) & 0xff == 0`: `AlphaBlend` (`DESTBLEND = INVSRCALPHA`) + `ZWRITEENABLE = 1`; `!= 0`: `Additive` (`DESTBLEND = ONE`) + `ZWRITEENABLE = 0`.
  - `(flags >> 16) & 0xff == 1` (e.g., `0x10101` on `308_a` E[4..5]): `D3DRS_ZENABLE = 0` (draw on top).
  - `flags & 0xff == 3`: 2-stage bright TSS (`COLOROP = ADD`).
- **Sprite animation timing:** Emitter `+0x88` (`f32 tex_fps`) and `+0x8c` (`u32 tex_loop`) drive `.SPR` frame rate instead of `spr.interval() * 55.56ms` (which froze `interval=40` SPRs such as `伏虎气功_(尾火).SPR` on frame 0 for `2222ms`).

---

## Addendum (2026-12-11) — `U-SFX-1` Resolved: `SFXPos 0..=6` Bone Sockets (`S_HL`/`S_HR`), Thông Tý Quyền, and 3D VFX Transform Parity

- **Binaries:**
  - `z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - `D:\Games\Volam\Client-2021-Offline-Original\represent3.dll` — `1,379,840` bytes — SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`
- **Confidence:** `observed` (`objdump -d -M intel` disassembly + `skill_res.txt` / `.3e` inspection + Rust source audit)
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  $dll = "D:\Games\Volam\Client-2021-Offline-Original\represent3.dll"
  objdump -d -M intel --start-address=0x00550140 --stop-address=0x00550a0e $exe
  objdump -d -M intel --start-address=0x00550be0 --stop-address=0x0055117f $exe
  objdump -d -M intel --start-address=0x004aab65 --stop-address=0x004aabc6 $exe
  objdump -d -M intel --start-address=0x1001f780 --stop-address=0x1001f890 $dll
  objdump -d -M intel --start-address=0x10070735 --stop-address=0x10070790 $dll
  ```
- **Used by:** [TASK-22-63A](../tasks/FEAT-22/Task-22-63A.md), [TASK-22-63B](../tasks/FEAT-22/Task-22-63B.md)

### 1. Exact `SFXPos 0..=6` Mapping (`KNpcRes::SetEffect` `0x00550140..0x00550a0e`, `DrawEffect` `0x00550be0..0x0055117f`)
| `SFXPos` | Legacy Placement | Disassembly Anchor |
| :---: | :--- | :--- |
| `0` | Ground under-entity at `(x, y, z)` in dedicated pre-entity pass | `0x00550be0..0x00550cc0` |
| `1` | Body / feet at `(x, y, z)` in post-entity pass | `0x00550de5..0x00550e93` |
| `2` | Head / overhead at `(x, y, z + stature_height + 5.0)` (`ds:0x875a20 = 5.0f64`) | `0x00550e76..0x00550e88` |
| `3` | Left hand bone socket `"S_HL"` (`BindToModel(body, "S_HL", 0)`) | `0x005503d7` (`push 0x876ef4`) |
| `4` | Right hand bone socket `"S_HR"` (`BindToModel(body, "S_HR", 0)`) | `0x00550499` (`push 0x876efc`) |
| `5` | Orbiting circle at `(x + cos(a)*r/1024, y + sin(a)*r/1024, z + stature_height / 2.0)` (`ds:0x874ca0 = 2.0f64`, radius from skill attr `0x44`) | `0x00550f03..0x005510de`, `0x004aab65..0x004aabc6` |
| `6` | **BOTH HANDS (`"S_HL"` AND `"S_HR"`):** instantiates TWO independent `.3e` effects from the same path and binds slot 3 (`+0x294`) to `"S_HL"` and slot 4 (`+0x354`) to `"S_HR"` | `0x0055017f -> 0x0055054d..0x005509d5` (`0x00876f04`, `0x00876f0c`) |

### 2. Socket-Bound `.3e` Matrix (`represent3.dll 0x1001f780..0x1001f886`, `0x10070735..0x10070790`)
- Looks up `socket_idx` on parent model (`0x1001f7b2`), applies `D3DXMatrixRotationZ(-π/2)` (`ds:0x1011d4d0 = -1.5707964`, `[cos, sin; -sin, cos]`), multiplies by bind offset (`[effect+0xc4]`), and right-multiplies by `parent_model.socket_world_matrix[socket_idx]` (`0x1001f873..0x1001f881`).
- Multiplying by `socket_world_matrix` automatically inherits entity `scale_pct` (`60%` for players), bone animation position, and bone orientation.

### 3. Live Case Study (`Thông Tý Quyền`, `skill_id = 105`) & Additional Rust VFX Defects
- `skill_res.txt` for `Thông Tý Quyền`: `LauncherBurstSFX_1 = 丐帮\301_a(通臂拳).3e` (`Pos = 6`, `Waittime = 12`), `PersistSFX_1 = 丐帮\301_b(通臂拳).3e` (`Pos = 6`), both 100% `emitter_type == 6` 3D meshes.
- **Rust defects causing "spherical mark above head" & general VFX inaccuracy:**
  1. `sfx_pos_height_tier` (`crates/jx2-world/src/render_bridge.rs:1082-1093`) maps `pos = 0..=6` to linear height `pos * 16` MPS (`96` MPS for `pos = 6` -> `(96 * 887) >> 9 = 166 px` above feet = above head), never duplicates `pos == 6`, and never binds `S_HL`/`S_HR` socket matrices (`visual_transform.rs:85-98`).
  2. Unbound world-space rendering (`world_renderer.rs:1104-1150`) lacks entity `scale_pct` (`60%`), making `301_b`'s sphere mesh `1.67×` oversized above the head.
  3. Missing facing yaw (`dir`): `SkillEffectRenderDescriptor` (`render_bridge.rs:162-169`) omits `dir`, and `append_missile_sprites` (`world_renderer.rs:340-363`) never passes `missile.dir` into `evaluate_3e_emitter_quads`.
  4. `emitter_type == 3` (`world_renderer.rs:636`) and `emitter_type == 6` (`world_renderer.rs:749`) pass `[sx, sy, sx]` instead of `[sx, sy, sz]` (losing Track 3 Z-scale).
  5. `SFXPos == 0` pushes to `SceneLayer::WorldEntity` instead of sorting strictly beneath the entity.
  6. `collect_skill_effects` (`render_bridge.rs:858-891`) uses raw `entity.mps_pos()` instead of applying `reconciler.offset(entity.dw_id)`.


---

## Addendum (2026-12-11) — Type-6 Z-Scale Correction (`represent3.dll 0x10036724..0x10036738`)

- **Correction to `U-SFX-1` Item #4 (`TASK-22-63B`):** Disassembly of `represent3.dll` (`1,379,840` bytes, SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`) at `0x100366ad..0x10036750` (specifically `0x10036724..0x10036738`) proves that `emitter_type == 6` (`runtime_type == 5`) loads `scale.x` (`[ebp-0xc]`) for **both** X and Z, passing `(scale.x, scale.y, scale.x)` to `D3DXMatrixScaling` and **never** using `scale.z`.
- **Reproduce:** `objdump -d -M intel --start-address=0x10036410 --stop-address=0x10036755 D:\Games\Volam\Client-2021-Offline-Original\represent3.dll`
- **Impact:** Applying `[sx, sy, sz]` in `TASK-22-63B` distorted `874 / 1,779` (`49.1%`) Type-6 emitters across the PAK corpus (for example, `丐帮\302_b(霸王拳).3e` with `scale = (0.08, 0.15, 1.0)` was stretched `12.5×` on Z) and culled `9` emitters whose Track-3 `sz == 0`.
- **Superseding evidence & remediation:** See [skill-missile-spawn-collision-and-3e-parity.md](skill-missile-spawn-collision-and-3e-parity.md) (§2–§3).
- **Used by:** [TASK-22-67C](../tasks/FEAT-22/Task-22-67C.md).
