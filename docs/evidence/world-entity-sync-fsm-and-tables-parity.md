# Evidence: World Entity Sync (`0x23..0x27`), `NpcDoing 13..=28`, Remote `KPlayer` & NPC/Obj Table Parity

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` (`settings.pak`, `settings_c.pak`, `shiina.pak`, `update_c.pak`); workspace HEAD `dcde8fe`.
- **Date:** `2026-12-16`
- **Confidence:** `observed` (disassembly of `z_unpacked.exe`, PAK extraction via UCL NRV2B-8, and Rust source inspection).
- **Reproduce:** `objdump -d -M intel` on `0x004e2a90..0x004e3b00` (`0x23/0x24`), `0x004e47b0..0x004e5310` (`0x25/0x26/0x27`), `0x0049d170..0x0049eb70` (`SendClientCommand`), `0x0049f6b0..0x0049f9a4` (`ProcessCommand`), `0x004a0e00..0x004a25e8` (`KNpc::Paint`), `0x005b2e70..0x005b3b10` (`KNpcTemplate::Init`), `0x005f4430..0x005f4800` (`KObjData::Load`), `0x004e6040..0x004e6130` & `0x00507d70` (`S2C 0x2d`), `0x005eaa80` (`KObj::SetState`), `0x004ec8c0` (`S2C 0x58`), plus `g_FileNameHash` scan across all 15 PAKs and loose client files.
- **Used by:** `R-10`, `TASK-11-08-01`, `TASK-11-08-02`, `TASK-11-08-03`, `TASK-11-08-04`, `TASK-11-09-01`, `TASK-11-09-02`, `TASK-11-09-03`, `TASK-12-06-01`, `TASK-12-06-02`, `TASK-12-06-03`.

---

## 1. `crates/jx2-world/src/*.rs` `TODO(...)` Census (Claim 1 — Partially Confirmed)

Raw scan (`Select-String -Path crates/jx2-world/src/*.rs -Pattern "TODO\("`): **`46` matching lines / `48` `TODO(...)` tokens** (`visual_action.rs:11` carries `3` tokens).

| Category | Lines / tokens | Locations | Disposition |
| :--- | :---: | :--- | :--- |
| Stale / already wired | `4` lines | `action_duration.rs:196`; `player_effect.rs:57,148` (`TODO(TASK-23-03A)`); `entity.rs:204` (`player_word_ee` already read at `crates/jx2-screens/src/host/role_status_hud.rs:253`) | Remove stale markers in `TASK-11-08` |
| Stale leap marker | `1` line | `world.rs:3176` (`TODO(FEAT-13-07-LEAP)`) — 3-phase leap already wired at `entity.rs:260` (`compute_leap_trajectory`) and `sync.rs:2035-2053` | Remove stale marker in `TASK-11-08` |
| Already tasked by `R-09` | `2` lines | `pk.rs:108,270` (`TODO(TASK-23-01B)`) | Owned by `TASK-13-23` (`R-09`) |
| Out of scope (`R-15A`) | `1` line | `player_effect.rs:107` (`.3e` rendering) | Deferred to `R-15A` |
| Remote `KPlayer` (`TODO(FEAT-11-06-51)`) | `6` lines | `relation.rs:431`, `sync.rs:252,255`, `team.rs:7`, `visibility.rs:125,144` | Owned by `TASK-11-08` |
| Remaining FEAT-11 markers | `12` lines | `entity.rs:518,522`; `sync.rs:41,206,1110,1117,1438,1504,1517,1786`; `world.rs:1034,1064` (`sync.rs:1504` `FEAT-11-05F` Run sync and `sync.rs:1517` `FEAT-11-05D` alive resync are owned by `TASK-11-08`) | Keep tracked; two closed by `TASK-11-08` |
| Remaining FEAT-13/14/12 markers | `20` lines | `action_duration.rs:9`; `entity.rs:195,198,201,209,211,213,503,508,511,519,532,538,545`; `fsm.rs:12`; `sync.rs:205,2545,2580`; `visual_action.rs:11,12` | Keep tracked under FEAT-13/14/12 |

**Remote `KPlayer` (`S2C 0x58`):** `0x004ec8c0` is registered in the S2C dispatch table at `0x004e1b13` (`[edx+0x160]`) and allocates a `KPlayer` in `g_PlayerSet` (`0x009be464`) for remote player sync. `relation.rs`, `team.rs`, and `visibility.rs` currently treat remote `KPlayer` counterparts as `Unavailable` and return `ConservativeUnknown` / `Unavailable`.

---

## 2. `S2C 0x23..0x27` Field & Handler Parity (Claim 2 — Partially Confirmed with RE Corrections)

### 2.1 `S2C 0x23` (`0x004e2a90..0x004e3046`)

| Field | Legacy target / behavior | Verdict |
| :--- | :--- | :--- |
| `raw_0b` (`+0x0b`) | Unread wire byte (padding) | **Refuted** (not a gap) |
| `stat_fd` (`+0xfd`), `stat_105` (`+0x105`) | Legacy double-writes into `KNpc+0x38d4` / `KNpc+0x38d8`; later `stat_101`/`stat_109` overwrite the same slots (`stat_d4`/`stat_d8`) | **Refuted** (legacy overwrite/padding, not gaps) |
| `player_word_ee` (`+0xee`) | Already read at `crates/jx2-screens/src/host/role_status_hud.rs:253` (`i32::from(... as i16)`) | **Refuted** (already read) |
| `field_2f` (`+0x2f i16`) | -> `KNpc+0x38b0`, `8` `.text` xrefs | **Confirmed unread** |
| `field_33` (`+0x33 i16`) | -> `KNpc+0x38c4`, `2` `.text` xrefs | **Confirmed unread** |
| `feature_flags` (`+0xec u16`) | Bits `0,1,2,4,5,6,7` -> `0x9be5f9/fa/fb/fd/60a/610/614` (all with live `.text` readers) | **Confirmed unread** |
| `stat_f9` (`+0xf9 u32`) | -> `KNpc+0x38cc`, `4` xrefs | **Confirmed unread** |
| `stat_d4` / `stat_d8` (`stat_101`/`stat_109`) | -> `KNpc+0x38d4/+0x38d8`, `6`/`5` xrefs | **Confirmed unread** |

### 2.2 `S2C 0x24` (`0x004e3050..0x004e3b00`)

| Region / field | Legacy handler behavior | Verdict |
| :--- | :--- | :--- |
| `stats_3d_41[0]` (`+0x3d u8`) | `SetAttribute(0x99)` (`0x4e327e`) | Confirmed unread |
| `stats_3d_41[1]` (`+0x3e u8`) | `SetAttribute(0x9a)` (`0x4e329b`) | Confirmed unread |
| `stats_3d_41[2..4]` (`+0x3f..+0x40 i16`) | `SetAttribute(0x2d)` (`0x4e32b8`) | Confirmed unread |
| `stats_3d_41[4]` (`+0x41 u8`) | `SetAttribute(0x9f)` (`0x4e3593`) | Confirmed unread |
| `aux_flags_57_5d[2]` / `[3..7]` (`+0x59 i8`, `+0x5a u32`) | `KNpcRes::0x4fb870(i8, u32 == local_id ? 0 : u32)` (`0x4e35b3..0x4e35ed`), writes `KNpcRes+0x2428` | Confirmed unread |
| `tong_banner_raw` (`+0x76 u32`) | For `NpcKind::Player` (`+0x108 == 5`): `genre = (raw >> 16) as u8`, `detail = (raw & 0xffff) as u16` -> `KTitleManager::0x5b20f0(genre, detail)` (`0x4e384e..0x4e389e`) copies title string `+0x0a` into `KNpc+0x118` (`active_title`) | Confirmed unread |
| `command_params[0..5]` (`+0x43..+0x53`) | `0x4e3662..0x4e36fc` forwards all `5` params to `KNpc::SendCommand` (`0x49ebd0`) when `g_DoingToCmd[doing] == 3` (`0x875200`), else `[0..3]` + `0, 0` | Confirmed partial (only 3 forwarded) |
| `slots_19_21` (`0x4e32dd..0x4e3425`) | Rust `equipment_from_raw` already maps `[0..5]`; refinements: `flags_3a & 0x1000` passed to `0x4a9820`/`0x4a9930` for head/body/bottom (`+0x19/+0x1b` slot 0, `+0x1d/+0x1f` slot 1, `+0x28/+0x2a` slot 2); weapon `+0x21` passed unmasked with `byte[+0x27]` (`KNpc+0x2da`) to `0x4a99f0`; horse `+0x23` masks `(val & 0xf800)` | Partially mapped; refinements confirmed |

### 2.3 `S2C 0x25` (`0x004e47b0..0x004e50d6`)

| Field / behavior | Legacy behavior | Verdict |
| :--- | :--- | :--- |
| `flags2 >> 5` | `0x4e48dd..0x4e48f6` only reads bit `0` and `(flags2 >> 1) & 0x0f` | **Refuted** (no consumer) |
| `doing_hint > 2` | `0x4e4ab7..0x4e4acd` only handles `1` and `2`, default no-op | **Refuted** (no consumer) |
| Alive mismatch (`flags1 & 0x10`) | `0x4e4a29..0x4e4aa4`: `local_alive = !IsDoing(5) && !IsDoing(6)`; mismatch sends `SendCommand(9)` (`Revive`) if `server_alive != 0`, else `SendCommand(8, force=1)` (`Death`) | **Confirmed gap** (Rust only increments `unhandled_subcommands`) |
| Large non-local delta `51..=200` MPS | Legacy dispatches `SendCommand(2)` (`m_Doing == 1` unifies Walk/Run via `run_mode` flag `0x100`) | **Confirmed mismatch** (Rust hardcodes `Walk`; must respect `entity.run_mode`) |

### 2.4 `S2C 0x26` (`0x004e50e0..0x004e526a`, `KNpc::ProcessCommand` `0x0049f6b0`, jump table `0x0049f9a4`, `OnDoing` `0x008733f8`)

- **Speculative KnockBack/Drag trajectory claim refuted:** `cmd 0x15` (`0x4a53a0 -> doing 22`, `OnDoing[22] 0x4a6700 -> DoStand`); `cmd 0x16` (`0x4a53d0 -> doing 23`, calls `KSkillManager::GetSkill(param_x, 1, 1, 0)` `0x46ce80`, `OnDoing[23] 0x4a6720 -> ret` no-op); `cmd 0x17` (`0x4a54b0 -> doing 24`, `OnDoing[24] 0x4a6730 -> DoStand`). Neither `cmd 0x16` nor `cmd 0x17` computes a displacement trajectory. The Rust bug at `world.rs:3064-3097` is requiring `target_mps` on `doing 22/23/24` (resetting to `Stand` when absent) and immediately resetting `doing 23` to `Stand`.
- **Local-player whitelist** (`0x4e512c..0x4e51db`): `{0x01, 0x05, 0x06, 0x07, 0x0a, 0x0b, 0x0e, 0x11, 0x12, 0x15, 0x16, 0x17, 0x18, 0x19}`; `cmd 0x03 | 0x19` forward `param4/param5` (`skill_params`).

| `cmd` | `SetDoing` | `param_x / param_y / param_z` usage |
| :---: | :---: | :--- |
| `0x0e` | `13` (`SpecialSkill`) | none |
| `0x0f` | `17` (`RunAttack`) | `[x, y]` |
| `0x11` | `19` (`JumpAttack`) | `[x, y, z]` |
| `0x13` | `20` (`Revive`) | `[x, y, z]` |
| `0x14` | `21` (`Stall`) | `[x, z]` |
| `0x15` | `22` (`MovePos`) | none |
| `0x16` | `23` (`KnockBack`) | `[x]` (skill id to `GetSkill(param_x, 1, 1, 0)` `0x46ce80`) |
| `0x17` | `24` (`Drag`) | `[x, p4]` |
| `0x1a` | `25` (`Special4`) | `[x, y]` |
| `0x1b` | `28` (`Pet`) | `[x, y]` |
| `0x1d` | `26` (`None2`) | `[x]` |
| `0x1e` | `27` (`RunAttackMagic`) | none |

### 2.5 `S2C 0x27` (`0x004e5270 -> KNpc::SendClientCommand` `0x0049d170`, jump table `0x0049eb70`, `cmd_state 1..=20`)

- `param3` (`[ebp-0x20]`) is read only by `cmd_state == 0x14` (`0x49e280`/`0x49e28f`: `skill_id = param3 & 0xffff`, `skill_level = param3 >> 16`) and the epilogue `0x49eb2f`.

| `cmd_state` | VA | Legacy behavior |
| :---: | :--- | :--- |
| `2` | `0x49d35b` | 14-state gate + `0x4a40f0` (ignores `param2`/`active_cast`) |
| `7` | `0x49d7b9` | `KNpcRes::0x4f9340` overhead bubble |
| `8` | `0x49d7de` | Burst hit when `doing in {7,8}` and `active_skill == param1` |
| `0x0a` | `0x49da77` | `0x4a56e0` idle (`doing 12`) |
| `0x10` | `0x49e139` | `SetFlag(2)` |
| `0x11` | `0x49e151` | Type-25 skill validate `0x5958e0` |
| `0x12` | `0x49dbd3` | One-shot `.3e`/`0x550140` + SFX `0x45d780` |
| `0x13` | `0x49d690` | `0x4ad010(0)` + `0x4acdd0` (`doing 27`) |
| `0x14` | `0x49e279` | Client skill/missile cast using `param3` & target `(param1, param2)` |

---

## 3. `NpcDoing 13..=28` `KNpc::Paint` Mapping (`0x004a2574`) & Per-Skill `.ani` (Claim 3 — Confirmed)

| `doing` | `KNpc::Paint` branch | Legacy action / clip resolution | Rust current (`fsm.rs:121-161`, `render_bridge.rs:2216-2224`) |
| :---: | :--- | :--- | :--- |
| `13` `SpecialSkill` | `0x004a1697` | `0x463760` per-skill `.ani` | `Attack1` fallback; per-skill wired |
| `14` `Special1` | `0x004a1753` | `0x463760` per-skill `.ani` | `CritAttack` fallback; per-skill wired |
| `15` `Special2` | `0x004a17b1` | `0x463760` per-skill `.ani` | `CritAttack` fallback; per-skill wired |
| `16` `Special3` | `0x004a17c9` | `0x463760` per-skill `.ani` | `CritAttack` fallback; per-skill wired |
| `17` `RunAttack` | `0x004a16f5` | `0x463760` per-skill `.ani` | `Attack1`; **per-skill missing in `render_bridge.rs:2216-2224`** |
| `18` `ManyAttack` | `0x004a21c0` | flag-only `0x4a21c0` | `Attack2` |
| `19` `JumpAttack` | `0x004a20e0` | `0x004fb690` | `CritAttack` |
| `20` `Revive` | `0x004a1567` | `0x46ce80 + 0x4ae9a0` | `GetUp` |
| `21` `Stall` | `0x004a112f` | looping `0x4ae9a0` | `NormalStand` |
| `22` `MovePos` | `0x004a1567` | `0x46ce80 + 0x4ae9a0` | `GetUp` |
| `23` `KnockBack` | `0x004a15fc` | `0x46ce80 + 0x4ae9a0` | `Knockback` |
| `24` `Drag` | `0x004a15fc` | `0x46ce80 + 0x4ae9a0` | `Knockback` |
| `25` `Special4` | `0x004a2139` | looping `0x4ae9a0` | `CritAttack` |
| `26` `None2` | `0x004a21c0` | flag-only `0x4a21c0` | `Attack2` |
| `27` `RunAttackMagic` | `0x004a16f5` | `0x463760` per-skill `.ani` | `Attack1`; **per-skill missing in `render_bridge.rs:2216-2224`** |
| `28` `Pet` | `0x004a2156` | `0x463760` per-skill `.ani` | `NormalStand`; **per-skill missing in `render_bridge.rs:2216-2224`** |

---

## 4. `npcs.txt` 53-Column Census & `ai_drop_configs` (Claim 4 — Confirmed with Client-vs-Server Split)

- `settings_c.pak:\settings\npcs.txt` (`g_FileNameHash` `0x38ebcb17`, 635,528 B, 3,893 lines, 53 data cols `0..=52`); `KNpcTemplate::Init` (`0x005b2e70..0x005b3b10`) reads all 53 (`0x01..=0x35`).
- Rust `crates/jx2-world/src/template.rs:66-125` parses 14 cols; `ai_drop_configs` / `combat_config` has `0` production callers.

| Group | Columns (0-based) | Consumer side |
| :--- | :--- | :--- |
| Parsed by Rust today | `0,1,2,3,4,5,6,7,8,10,11,23,24,38` (14) | Client template fields / reaction budgets |
| Client-relevant missing | `9`; `12..=22`; `39` `Level`; `42` `AttackInterval`; `43` `Boss`; `44` `TurnWhenTalk`; `45` `RecoverLife`; `46` `BossCfg` | Client (`TASK-11-09`) |
| Server-only AI/drop/exp/script | `25..=38` (minus `38` drop count), `40..=41`, `47..=52` (AI, drop table paths, exp/reward, scripts) | Server-side; retire `ai_drop_configs`/`combat_config` |

---

## 5. `object.txt` 11-Column Schema, `KObj` Consumers & `S2C 0x2d` (`0x004e6040 -> 0x00507d70`) (Claim 5 — Confirmed)

- `\settings\object.txt` (`g_FileNameHash` `0xae71ff87`, `settings_c.pak`, 8,263 B, 95 lines, 12 cols); `\settings\obj\objdata.txt` absent from all 15 PAKs.
- `KObjData::Load` (`0x005f4430..0x005f4760`) reads 0-based cols `0..=10` (1-based `1..=11`): `Name, Kind, Obstacle, LifeTime, Layer, Height, Scale, Mesh, Mtl, Image/SFX, Sound`; skips 0-based col `11` (`Script`).
- `KObj::SetState` (`0x005eaa80`): writes `+0x30`, dispatches `kind == 1` (`0 -> 0x5eab60`, `1 -> 0x5eab20`), `kind == 7` (`0 -> 0x5eabc0`, `1 -> 0x5eab90`), `kind == 9` (`state == 1` copies `+0x34 -> +0x38`). `param0` formats `"%d%s"` when `kind == 3 && param0 > 0` (`0x004e5f7b`).
- `S2C 0x2d` (`0x004e6040`): on unknown `obj_id`, inserts a `(0, 0)` stub via `ClientAdd` (`0x004f2280`) **and** sends the 6-byte `C2S 0x26/0x08` (`[0x26, 0x08, obj_id_le32]`) via `0x00507d70`.

---

## 6. Unreferenced NPC/Obj Config Tables Census (Claim 6 — Partially Confirmed; 7 Present / 3 Rule-8 Absent)

| Virtual path | `g_FileNameHash` | PAK presence (out bytes) | Size / lines | `.rdata` VA | Loader / startup call-site VA | Schema summary | Disposition |
| :--- | :---: | :--- | :--- | :---: | :---: | :--- | :--- |
| `\settings\npcres\冒血相关.txt` | `0x0866e1c4` | `settings.pak` (2,306), `shiina.pak` (2,306) | 2,306 B / 191 | `0x00867380` (`0x008673b8`) | `0x0047ed04` / `0x0047ed4d` | INI sections (`[EXP_ADD]` etc.: `Time=27`, `Speed=1`, `AccStartTime`, `AccTime`, `Acc`, `Dir`, `HOffset`) | Client-active PAK table to wire (`TASK-11-09`) |
| `\settings\npcres\动作编号表.txt` | `0x062c0b4f` | `settings.pak` (5,187), `shiina.pak` (5,185), `update_c.pak` (5,187) | 5,187 B / 212 | `0x00866d88` (`0x00866ea0`) | `0x0047ba3f` -> `0x51f100` (`KNameList::Init`) | TSV 2 cols (`Action`, canonical action name) | Client-active PAK table to wire (`TASK-11-09`) |
| `\settings\npcres\变身后动作表.txt` | `0x6a75b284` | `settings.pak` (3,182), `shiina.pak` (3,180) | 3,182 B / 180 | `0x00866ec0` | `0x0047d01c` | TSV 2 cols (`主角动作名称`, `怪物动作对应`) | Client-active PAK table to wire (`TASK-11-09`) |
| `\settings\npcres\图形常用动画名称.txt` | `0x72c79b6d` | `settings.pak` (2,814), `shiina.pak` (2,812), `update_c.pak` (2,814) | 2,814 B / 226 | `0x00866da8` | `0x0047ba5a` -> `0x51f100` (`KNameList::Init`) | TSV 1 col (`Action`) | Client-active PAK table to wire (`TASK-11-09`) |
| `\settings\npcres\摆摊模型级别表.txt` | `0x50ddecad` | `settings.pak` (2,078), `shiina.pak` (2,076) | 2,078 B / 8 | `0x00866f8c` | `0x0047d63b` | TSV 13 cols (`Level` + 4 body types × `*_mesh/*_mtl/*_ani`) | Client-active PAK table to wire (`TASK-11-09`) |
| `\settings\npc_wuxing.txt` | `0xf3e15536` | `settings.pak` (16,927), `settings_c.pak` (16,927), `shiina.pak` (16,927) | 16,927 B / 345 | `0x00872da0` | `0x004926ce` -> `0x5b2e70` (`KNpcTemplate::Init`) | TSV 11 cols (name + 5 attack + 5 defense five-element `%` modifiers) | Client-active PAK table to wire (`TASK-11-09`) |
| `\settings\npc\npc_settings.ini` | `0x5f5b326b` | `shiina.pak` only (517) | 517 B / 24 | `0x00872f20` | `0x00492c99` | INI `[Recover]`/`[MoveRule]`/`[Pick]` loaded into `KNpcSet+0x1277e4..+0x1277fc` | Server-only AI config; no client runtime consumer |
| `\settings\npcres\动作特效表.txt` | `0xe940cca2` | Absent from all 15 PAKs + loose disk | — | `0x00866c30` | `0x0047388b` | — (loader exists, file absent) | Rule-8 double-negation absent |
| `\settings\obj\money_obj.txt` | `0x4e83b7eb` | Absent from all 15 PAKs + loose disk | — | `0x00875464` | `0x004f204d` | — (loader exists, file absent) | Rule-8 double-negation absent |
| `\settings\obj\obj_name_color.ini` | `0x95c38bd1` | Absent from all 15 PAKs + loose disk | — | `0x00875480` | `0x004f2084` | — (fallback `0x008f9494` palette) | Rule-8 double-negation absent; fallback already matched in Rust `obj.rs:120` |

---

## Addendum (2026-12-17)

Read-only `objdump -d -M intel` spot-checks on canonical `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) pinning exact branch predicates for `TASK-11-08-01..04`:

1. **`S2C 0x25` alive mismatch (`0x004e4872..0x004e4883`, `0x004e4a29..0x004e4aa4`):**
   - `server_alive = ((flags1 >> 4) & 1) > 0`; `local_alive = !IsDoing(5) && !IsDoing(6)`.
   - On `server_alive != local_alive`: `server_alive != 0` calls `SendCommand(9, 0, ...)` (`0x004e4a80`, jump-table entry `0x0049f893 -> 0x004a3f30`, which sets `KNpc+0xc3a = 100` at `0x004a3fc2` and `SetDoing(6)` / `Corpse` at `0x004a3fc9`); `server_alive == 0` calls `SendCommand(8, force=1)` (`0x004e4a9a`, `Death`).
2. **`S2C 0x27` `cmd_state == 2` 14-state gate (`0x0049d35b..0x0049d4a6`):**
   - Early-returns (blocks `OnSpecialSkill` `0x004a40f0`) if `IsDoing(state)` is non-zero for any of the 14 blocked states: `{2 (Walk), 5 (Death), 7 (Attack), 8 (Cast), 9 (Hurt), 10 (Knockdown), 11 (GetUp), 13 (SpecialSkill), 14 (Special1), 15 (Special2), 16 (Special3), 17 (RunAttack), 21 (Stall), 27 (RunAttackMagic)}`.
   - Also early-returns if `(attr(0xc2) & 1) != 0` (`0x0049d46d..0x0049d486`) or `(attr(0xa8) >> 6) == 2` (`0x0049d488..0x0049d4a4`).
3. **`S2C 0x27` `cmd_state == 0x0a` (`0x0049da77..0x0049daaf`), `0x10` (`0x0049e139..0x0049e14c`), `8`, `0x11`, `0x14`:**
   - `cmd_state == 0x0a` calls `0x004a56e0` (`doing 12`) only when `IsDoing(0)` (`NpcDoing::None`) is true and the command queue (`+0x359c`, `0x004ae770`) is empty.
   - `cmd_state == 0x10` checks `[ebp-0x14] != 0` (`KPlayer*` counterpart pointer, **not** `param2` at `[ebp-0x18]`) and calls `0x00422620(0x2)` (`HasFlag(0x2)` on `KNpc+0x3598`) with the return value discarded — **not** `SetFlag(0x2)` on `KNpc+0xf0` (`SetFlag` is `0x0048ef80(mask, bool)`). Effective no-op on entity state once the `0x2_0010` sink is removed.
   - `cmd_state == 8` skips local-player burst when `param2 == 1 && flag != 0`.
   - `cmd_state == 0x11` gates on `param2 > 0`, `HasSkill` (for the local player), and `skill_type == 25`.
   - `cmd_state == 0x14` treats `param1 == -1` as an entity target (`EntityId(param2 as u32)`) and otherwise as ground MPS `(param1, param2)`.
4. **`S2C 0x58` remote `KPlayer` sync (`0x004ec8c0..0x004ecb55`, `g_nProtocolSize[0x58]` at `0x008f76ec`):**
   - Fixed length: `0x4d` = **77 bytes**.
   - Wire layout: `+0x00 u8 opcode (0x58)`, `+0x01 u32 dw_id`, `+0x05 i32 field_05` (`+0x4c`), `+0x09 i32 field_09` (`+0x54`), `+0x0d i32 mps_x`, `+0x11 i32 mps_y`, `+0x15..+0x25 [u8; 16] reserved`, `+0x25 u32 has_extra`, `+0x29 u32 extra_id` (`+0x10c` via `0x004ef770`), `+0x2d..+0x4d [u8; 32]` NUL-terminated string (`+0x110`). `extra_id` (`+0x29`) and `name` (`+0x2d`) are read **only** when `has_extra != 0` (`0x004ec9fa..0x004eca39`).
   - Allocates a `KPlayer` slot (`> 0`) in `g_PlayerSet` (`0x009be464`) via `0x00496fd0`/`0x00497220`, and when `KPlayer+0xf4 <= 0` spawns a `kind = 5` `KNpc`, sets `KNpc+0xf0` bits `0x200` (`0x004ecb15`) and `0x2` (`0x004ecb24`), and stores the `KNpc` index into `KPlayer+0xf4`.

---

## Addendum (2026-12-18)

Read-only `objdump -d -M intel` on canonical `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) and direct PAK extraction from `D:\Games\Volam\Client-2021-Offline-Original\data\{settings_c.pak,settings.pak}` pinning exact schemas and branch contracts for `TASK-11-09-01..03`:

1. **`KNpc::Paint` (`0x004a112f`, `0x004a1567..0x004a174e`, `0x004a2139..0x004a21c4`):**
   - `20 Revive` & `22 MovePos` (`0x004a1567`): call `KNpcRes::0x4ae9a0(1)` (looping = `true`), then `KSkillManager::GetSkill(KNpc+0x33a4, KNpc+0x33a8 & 0xffff, 1, 0)` (`0x46ce80`); if non-null, call vtable `+0x14` (`GetActionName(4, buf, 0)`) into `[ebp-0x7c]`.
   - `23 KnockBack` & `24 Drag` (`0x004a15fc`): call `KSkillManager::GetSkill(KNpc+0x33a4, 1, 1, 0)` (`0x46ce80`) and `KNpcRes::0x4ae9a0(1)` (looping = `true`); if non-null, call vtable `+0x14` (`GetActionName(4, buf, 0)`) into `[ebp-0x7c]`.
   - `13 SpecialSkill` (`0x004a1697`), `17 RunAttack` & `27 RunAttackMagic` (`0x004a16f5`), and `28 Pet` (`0x004a2156`, gated on `KNpc+0x108 == 5` i.e. `NpcKind::Player`): call `KNpcRes::0x4ae9a0(0)` (looping = `false`) and `0x463760` per-skill `.ani` resolver.
   - `21 Stall` (`0x004a112f`) and `25 Special4` (`0x004a2139`): identical 20-byte blocks calling `KNpcRes::0x4ae9a0(1)` (looping = `true`) and setting `[ebp-0xd] = 1`, `[ebp-0x7d] = 1`.
   - `18 ManyAttack` & `26 None2` (`0x004a21c0`): flag-only `[ebp-0xd] = 1` (no `0x4ae9a0`, no `0x463760`).
2. **`settings_c.pak:\settings\npcs.txt` (`0x38ebcb17`, 3,894 raw lines, 3,882 data rows, 53 data cols `0..=52`):**
   - Client-relevant columns (0-based): `9` `revive_time` (TCVN3 header `Thời gian phục hồi (số liệu)`, `i32`); `12` `attack_rating` (GBK `命中值`, `i32`); `13` `crit_unused` (`i32`); `14` `defense` (`i32`); `15` `phys_attack_range` (`"min;max"` string parsed via `0x005b332f -> 0x4064c0`); `16` `magic_attack_range` (`"min;max"` string parsed via `0x005b337e -> 0x4064c0`); `17` `agility_unused` (`i32`); `18` `physical_defense` (`i32`); `19` `physical_resist_pct` (`i32`); `20` `magic_defense` (`i32`); `21` `magic_resist_pct` (`i32`); `22` `attack_radius` (`i32`); `39` `level` (TCVN3 `Cấp`, `u16`); `42` `attack_interval` (`u16`); `43` `boss_flag` (`Boss?`, `u8`); `44` `turn_when_talk` (`bool`, empty defaults `true`, `"0"` => `false`); `45` `recover_life` (`bool`, empty defaults `true`, `"0"` => `false`); `46` `boss_cfg` (`BossCfg`, GBK string).
   - Verified real rows: template `4` (`Cọc gỗ`): `revive_time=720`, `attack_rating=70`, `level=1`, `attack_interval=36`, `boss_flag=0`; template `71` (`Võ Tòng`): `level=60`, `attack_interval=21`, `boss_flag=2`, `turn_when_talk=true`, `recover_life=true`, `boss_cfg="\\settings\\npc\\boss_setting\\武松.ini"`; template `1404` (`lanhua_viet`): `level=95`, `attack_interval=27`, `boss_flag=1`, `turn_when_talk=false`, `recover_life=true`, `boss_cfg="\\settings\\npc\\boss_setting\\lanhua_viet.ini"`.
3. **Six client-active PAK tables (`settings.pak`) exact non-trailing line counts, encodings & duplicates:**
   - `\settings\npcres\冒血相关.txt` (`0x0866e1c4`): 191 lines, 11 INI sections (`EXP_ADD`, `RESTORE_LIFE`, `RESTORE_MANA`, `DAMAGE_PVN`, `DAMAGE_PVN_S`, `DODGE_PVN`, `DAMAGE_NVP`, `DODGE_NVP`, `RESIST_PVN`, `RESIST_NVP`, `SKILL_WORD`); `[EXP_ADD]` has `Time=27`, `Speed=1`, `AccStartTime=0`, `AccTime=0`, `Acc=0`, `Dir=1`, `HOffset=-50`, `XOffset=0`, `AlphaStartTime=0`, `AlphaTime=0`, `Alpha=240`.
   - `\settings\npcres\动作编号表.txt` (`0x062c0b4f`): 211 non-empty lines (1 header + 210 data rows, 208 unique keys, 2 duplicates: `空手闪避`, `双持匕首骑马站立`), GBK, TSV 2 cols.
   - `\settings\npcres\变身后动作表.txt` (`0x6a75b284`): 179 lines (1 header + 178 data rows, 177 unique keys, 1 duplicate: `死亡`), GBK, TSV 2 cols (`主角动作名称` -> `怪物动作对应`, e.g. `战斗站立` -> `站立01`).
   - `\settings\npcres\图形常用动画名称.txt` (`0x72c79b6d`): 225 lines (1 header + 224 data rows, 221 unique keys, 3 duplicates: `空手闪避`, `双持匕首骑马站立`, `攻击01`), GBK, TSV 1 col (`Action`).
   - `\settings\npcres\摆摊模型级别表.txt` (`0x50ddecad`): 7 lines (1 header + 6 data rows `Level 0..=5`), GBK, TSV 13 cols (`Level`, `std_man_{mesh,mtl,ani}`, `sup_man_{mesh,mtl,ani}`, `sex_girl_{mesh,mtl,ani}`, `cute_girl_{mesh,mtl,ani}`).
   - `\settings\npc_wuxing.txt` (`0xf3e15536`): 344 lines (1 header + 343 data rows), **TCVN3-encoded** col 0 (`Tên mô phỏng`, matching `npcs.txt` template names such as `Cọc gỗ`, `STR_G_MAN_STD`) + 5 attack `%` (`Công-Kim..Thổ`) + 5 defense `%` (`Phòng-Kim..Thổ`), empty cells default to `0`.
4. **`KObjData::Load`, `KObj::SetState`, `KObj::SetDir` & `SendObjStateRequest` (`TASK-12-06-01..03`):**
   - `KObjData::Load` (`0x005f4430..0x005f4769`): 0-based cols `2..=6` (`Obstacle`, `LifeTime`, `Layer` stored as `u8`, `Height`, `Scale`) use `GetInteger` with defaults `0, 0, 0, 0, 100` (`0x005f4647: push 0x64` — `Scale` defaults to `100`, not `0`); cols `7..=10` (`Mesh`, `Mtl`, `Image/SFX`, `Sound`) use `GetString(..., "", 0x50)`; col `11` (`Script`) is skipped.
   - `KObjSet::ClientAdd` (`0x004f29a0..0x004f2ad6`): copies `ObjData` `LifeTime -> KObj+0x34`, `Layer -> +0x1f8`, `Height -> +0x1fc`, `Scale -> +0x1b0`, `Obstacle -> +0x218`, `Mesh -> +0x70`, `Mtl -> +0xc0`, `Sound -> +0x160`; calls `KObj::SetDir` (`0x005eabf0`, normalizing `dir < 0 || dir >= 64` to `0` at `+0x2c`).
   - `KObj::SetState(nState, nPlaySound)` (`0x005eaa80..0x005eabe5`): writes `KObj+0x30 = nState`; `kind == 1` (`Box`): `0 -> 0x5eab60` clears `+0x38 = 0`, `1 -> 0x5eab20` copies `m_nLifeTime (+0x34) -> +0x38`; `kind == 7` (`Door`): `0 -> 0x5eabc0` / `1 -> 0x5eab90` (updates `+0x30` only, no `+0x38` mutation); `kind == 9` (`Prop`): `state == 1` copies `m_nLifeTime (+0x34) -> +0x38` (not `param0`/`param1`); `0x005eb520` is an empty `ret` no-op in `z_unpacked.exe`; `S2C 0x2d` (`0x004e6085`) calls `SetState(state, 0)`.
   - `SendObjStateRequest` (`0x00507d70..0x00507dd1`): emits 6-byte `[0x26, 0x08, obj_id_le32]` without rejecting `obj_id == 0`; `S2C 0x2d` (`0x004e610f..0x004e6124`) calls `0x00507d70` whenever `ClientAdd` (`0x004f2280`) returns a non-zero slot for an unknown `obj_id`.
