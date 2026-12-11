# Evidence: Combat Skill, Missile, and Character/Monster/NPC Action SFX

- **Binary & PAK Corpus:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - `D:\Games\Volam\Client-2021-Offline-Original\data\{shiina,settings,sound}.pak`
- **Date:** 2026-12-11
- **Confidence:** `observed` (`objdump -d -M intel` disassembly + PAK TSV inspection + Rust crate audit)
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  objdump -d -M intel --start-address=0x0045d780 --stop-address=0x0045d945 $exe
  objdump -d -M intel --start-address=0x00466fc0 --stop-address=0x004673a5 $exe
  objdump -d -M intel --start-address=0x0047d1a0 --stop-address=0x0047d2e2 $exe
  objdump -d -M intel --start-address=0x005b5980 --stop-address=0x005b5c7d $exe
  objdump -d -M intel --start-address=0x004a2330 --stop-address=0x004a2445 $exe
  ```
- **Used by:** [TASK-22-65A](../tasks/FEAT-22/Task-22-65A.md), [TASK-22-65B](../tasks/FEAT-22/Task-22-65B.md), [TASK-22-65C](../tasks/FEAT-22/Task-22-65C.md)

---

## 1. Missile Sound Path & Spatial Playback (`KMissleRes::PlaySound` `0x0045d780..0x0045d945`)

- Callers: `0x0049dcf1`, `0x0049dd67`, `0x005e8585` (`Fly`), `0x005e9fd3` (`Collision`), `0x005ea353` (`Vanish`).
- Prepends **`\sound\技能音效\`** (`VA 0x008648b0`, raw GBK `b"\\sound\\\xbc\xbc\xc4\xdc\xd2\xf4\xd0\xa7\\"`) via `"%s%s"` (`0x008648c4`) to `FlySound`/`CollisionSound`/`VanishSound` (`326` non-empty relative cells across `563` rows in `missle_res.txt`), computes pan/distance attenuation relative to local player, and calls `g_pSound` (`ds:0x9bcbb0`).

---

## 2. Skill Sound Columns & Suffix Rules (`KSkillRes::PlaySound` `0x00466fc0..0x004673a5`)

- Callers: `0x0049de01`, `0x0049e991`, `0x004aa700`, `0x00594c69`, `0x0059c2c2`.
- `skill_res.txt` columns 25–30: `LauncherBurstSound_1`, `LauncherBurstSoundWaittime_1`, `LauncherBurstSound_2`, `LauncherBurstSoundWaittime_2`, `TargetSound`, `PersistSound` (`VA 0x00864d94..0x00864e1c`).
- Resolution rules (`0x00467042..0x00467250`):
  1. Comma `,` split (`0x00467076..0x004670d5`): picks token 0 when `!crit`, token 1 when `crit`.
  2. Trailing `'+'` (`0x2b`, `0x004670ef..0x00467147`): strips `'+'`, toggles BGM/loop branch.
  3. Trailing `'-'` (`0x2d`, `0x00467163..0x004671ee`): reads count `N` from `[len - 6]` (`atoi`), replaces trailing 6 bytes with `sprintf("%d.wav", rand() % N)` (`0x00865250`).
  4. Prepends **`\sound\技能音效\`** (`VA 0x00865258`) and plays via `g_pSound` (with `play == 0` stopping active looping sound at `0x00467239..0x00467250`).

### Addendum (2026-12-11)
- At `0x004670a6` (`KSkillRes::PlaySound`), `[ebp+0x10]` selects comma-split token 0 when `!= 0` and token 1 when `== 0`. Its caller at `0x004aed20` passes the caster's `KNpc+0xa9` (`sex`) polarity so male players/non-players select token 0 and female players select token 1. Rust retains the `crit: bool` field name on `SkillAudioEvent`/`SkillAudioCommand::Start` and populates it as `true` for female players (`sex == 2`, or `sex_for_figure(figure) == 2` when `sex` is unset) so token selection matches legacy behavior.

---

## 3. Character, Monster & NPC Action Sounds (`0x0047d1a0..0x0047d2e2`, `0x005b5980..0x005b5c7d`)

- **Table:** `\settings\music\人物动作声音表.txt` (`VA 0x00866ee4`, `settings.pak` hash `0x5542078b`), loaded into `4 + npc_res_count` rows × `15` `LogicalAction` columns (`0..=14`, stride `0x4b0`, `80`-byte strings). Rows `0..=3` = 4 player body types; rows `4..` = normal NPCs/monsters.
- **Prefix (`0x005b59ea`, `0x005b5c4e`):** Prepends `\Sound` (`VA 0x00886724`, joined with `\` -> `\Sound\<cell>`).
- **Playback dispatch (`KNpc::Paint` `0x004a2351..0x004a2443`, `0x004a6813`):**
  - `action in 0..=2` (`Stand`, `Stand1`, `FightStand`): stops active looping footstep (`0x005b59ae..0x005b5a19`).
  - Local player (`0x00409ee0 == 1`) with `doing in 0..=1` (`None`/`Stand`): loops current `LogicalAction` sound (`bLoop = 1`, `0x004a23a8..0x004a23f4`).
  - Non-local entities skip `doing in 0..=1` (`0x004a23f6..0x004a2414`).
  - All entities with `doing not in {0, 1, 6 (Corpse)}`: play one-shot action sound (`bLoop = 0`, `0x004a2416..0x004a2443`).
  - Skill animation dispatch stops active footstep loop (`action = 2`, `0x004a2351..0x004a2364`).

---

## 4. RustClient Defect Inventory & `U-AUDIO-1`

1. **`crates/jx2-screens/src/audio_director.rs:82-93` (`play_missile_events`):** Passes bare relative `missle_res.txt` paths without `\sound\技能音效\`, swallows `AudioError::NotFound`, and plays 2D non-spatially (`MissileAudioEvent` lacks `world_mps`).
2. **`crates/jx2-combat/src/data/skill_def.rs`:** Drops `skill_res.txt` cols 25–30 (`LauncherBurstSound*`, `TargetSound`, `PersistSound`).
3. **`crates/jx2-audio` & `crates/jx2-world`:** `\settings\music\人物动作声音表.txt` is unparsed and unwired; `AudioEngine::play_sfx_at_raw` is unused in production and hardcodes `looping: false`; `WorldState`/`RenderFrame` emit zero skill or NPC/monster/player action audio events; single-tick missiles can miss terminal `Collision`/`Vanish` audio in `collect_missiles`.
4. **`U-AUDIO-1` (deferred / out of scope for `TASK-22-65A..C`):** `GroundObject.sound_flag` item drops (`[Game] 0..=8`), `[Game]` `9` (level up), `[Game]` `10` (learn skill), and `S2C 0x28` `msg_type 6/7`.
