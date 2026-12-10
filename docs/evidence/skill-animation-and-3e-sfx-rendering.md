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
- **Used by:** [TASK-22-54A](../tasks/FEAT-22/Task-22-54A.md), [TASK-22-54B](../tasks/FEAT-22/Task-22-54B.md), [TASK-22-54C](../tasks/FEAT-22/Task-22-54C.md)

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
