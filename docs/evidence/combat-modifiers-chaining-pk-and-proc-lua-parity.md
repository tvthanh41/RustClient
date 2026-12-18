# Evidence: Combat Modifiers, Extended Cast Costs, Skill Chaining, PK & Procedural Lua Parity

- **Binary (Client):** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Binary (Server):** `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin` — `25,399,296` bytes — SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`
- **Server Data:** `D:\Games\Volam\Dev2021\GameServer2021\settings\skill\{skill_adjust.txt,special_state_config.txt,skills.txt}`, `script\skill\skillfunctions.lua`, and 51 unpacked `LvlSetScript` files
- **Date:** `2026-12-16`
- **Confidence:** `observed` (binary disassembly, server table counts, source audit) / `derived` (Rust wiring seam mapping)
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x0051a80a --stop-address=0x0051aa9d C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (equipment cooldown modifiers)
  - `objdump -d -M intel --start-address=0x0059819c --stop-address=0x00598931 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`KSkill::CanCast` target-type jump table)
  - `objdump -d -M intel --start-address=0x0059aec4 --stop-address=0x0059afa9 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`KSkill::Load` chaining fields)
  - `objdump -d -M intel --start-address=0x006415d0 --stop-address=0x006417fc C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`Switch("pk")` string table + jump table)
  - `objdump -d -M intel --start-address=0x005908a0 --stop-address=0x00590d00 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`KSkillAdjustManager::Init`)
  - `objdump -d -M intel --start-address=0x00492100 --stop-address=0x00492350 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`&ss_` token formatting + `Enhance_i` bitmask)
  - `objdump -d -M intel --start-address=0x00610632 --stop-address=0x00610738 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`&ss_` prefix dispatch)
  - `objdump -d -M intel --start-address=0x004a02b0 --stop-address=0x004a0364 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`FollowingSkillBurstMode == 1` interrupt snap)
  - `objdump -d -M intel --start-address=0x004a7468 --stop-address=0x004a75fa C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`GetParam(0x16)`/`GetParam(0x17)` sub-skills)
  - `objdump -d -M intel --start-address=0x004a7a60 --stop-address=0x004a7b50 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`GetParam(0x12)` `NextSkillID`)
  - Workspace audit: `rg` over `crates/**` for `CooldownEquipmentModifiers`, `record_cooldown_with_equipment`, `SecondarySpeedModifiers`, `compute_scaled_burst_or_ankylose_with_modifiers`, `ActiveStatusEntry`, `LocalSkillRoster`, `validate_cast_extended`, `resolve_next_skill_chain`, `resolve_sub_skills`, `SwitchTarget::Pk`, `ProcVm`, `resolve_entity_status_tint`, `&ss_`, `skill_adjust.txt`, `FollowingSkillBurstMode`, `active_local_effect_resource_ids`
- **Used by:** `R-09`, `TASK-13-21-01`, `TASK-13-21-02`, `TASK-13-22-01`, `TASK-13-22-02`, `TASK-13-22-03`, `TASK-13-22-04`, `TASK-13-22-05`, `TASK-13-23-01`, `TASK-13-23-02`, `TASK-13-23-03`, `TASK-18-09`

---

## 1. Claim Validation Matrix (Claims 1–9)

| # | Claim | Verdict | Exact anchors |
| :-: | :--- | :--- | :--- |
| 1 | `CooldownEquipmentModifiers` / `record_cooldown_with_equipment` orphaned; live callers pass `pct_modifier = 0` and inverted `+timing_adjust` | **Confirmed** | `crates/jx2-combat/src/cooldown.rs:80-219` (**0** prod callers); all 4 live callers `crates/jx2-world/src/world.rs:2688, 2982` and `crates/jx2-app/src/game_session.rs:4544, 8176` pass `pct_modifier = 0` and `+timing_adjust` (legacy subtracts at `0x0051a8dd..0x0051a8e6`: `sub edx, ecx`) |
| 2 | `SecondarySpeedModifiers` / `compute_scaled_burst_or_ankylose_with_modifiers` orphaned | **Confirmed** | `crates/jx2-combat/src/missile/engine.rs:1324-1455` (**0** external prod callers); all 4 live sites `crates/jx2-app/src/game_session.rs:8046, 8056` and `crates/jx2-world/src/world.rs:2769, 2779` call `compute_scaled_burst_or_ankylose` with default modifiers |
| 3 | `LocalSkillRoster` extra fields & `ActiveStatusEntry` payload unread | **Partially Confirmed** | `crates/jx2-combat/src/roster.rs:53-98` extra fields **0** live prod callers; `ActiveStatusEntry::word_7`/`word_9`/`tail_bytes` and `LocalStatusTable::payload` (`crates/jx2-combat/src/status.rs:25-52, 168-175`) have **0** callers **except** `crates/jx2-world/src/render_bridge.rs:1594-1610` directly matches `ActiveStatusEntry.payload` to extract `word_7` for `status_titles`; `word_9` (`0x81`) and `bytes: [u8; 32]` (`0x82`) have **0** prod readers |
| 4 | `validate_cast_extended` orphaned; `target_type == 3` trap handling missing | **Confirmed (with legacy semantic correction)** | `crates/jx2-combat/src/validator.rs:438-700` (**0** prod callers); `crates/jx2-app/src/game_session.rs:7955` calls legacy `validate_cast`; trap tracking absent; legacy `TargetType == 3` is **trap-targeting (`nParamX == -2`)**, NOT trap-placement count limit (see §3) |
| 5 | `resolve_next_skill_chain` / `resolve_sub_skills` orphaned | **Confirmed** | `crates/jx2-combat/src/data/skill_def.rs:838-942` (**0** prod callers); `NextSkillID`/`SubSkill1ID`/`SubSkill2ID` never executed |
| 6 | `pk.rs` builders orphaned; `SwitchTarget::Pk` silent no-op | **Confirmed** | `crates/jx2-world/src/pk.rs:108-136, 270-286` (**0** prod callers); `crates/jx2-world/src/battlefield.rs:435-441` and `crates/jx2-screens/src/player_menu.rs:145` bypass `pk.rs` via direct `C2sPkCommand`; `C2sPkCommand::exercise` **0** callers; `SwitchTarget::Pk` bound to `F9`/`Ctrl+H` at `crates/jx2-screens/src/script_bridge.rs:37-38, 339` falls through `crates/jx2-screens/src/host.rs:9587-9641` as silent no-op |
| 7 | `ProcVm` Lua 4.0 gaps; `ScriptVm` unification viable | **Confirmed** | `crates/jx2-combat/src/data/skill_level.rs:344-466, 942-2945` returns `Nil` for `Include` at `:2685`, lacks `%upvalue`, `:`, Lua 4.0 `for k,v in tbl`, full stdlib, multi-return; `jx2-script::ScriptVm` already provides these with zero dependency cycle to `jx2-combat` |
| 8 | Status tint, `&ss_` tokens, `skill_adjust.txt` gaps | **Confirmed** | `crates/jx2-world/src/render_bridge.rs:2196-2208` only checks `immobilize_root` + local `sleep_active`; `crates/jx2-combat/src/data/skill_tooltip.rs:477-482` returns hardcoded `"0"` for `&ss_`; `skill_adjust.txt` has **0** occurrences in `crates/**` |
| 9 | `FollowingSkillBurstMode`, `active_local_effect_resource_ids` / `loaded_local_effect_3e_path` | **Partially Confirmed** | `crates/jx2-world/src/world.rs:2710` checks `0 \| 1`, and exhaustive RE proves **no values `>= 2` exist** in `z_unpacked.exe` or `skills.txt` — the real gap is `burst_mode == 1`'s early command-interrupt snap at `0x004a02df`; `crates/jx2-world/src/world.rs:2109-2117` local effect fields have **0** prod callers, with `.3e` rendering out of scope under `R-15A` |

### 1.1 Summary of verdicts

- **7 Confirmed:** Claims 1, 2, 4, 5, 6, 7, 8.
- **2 Partially Confirmed:** Claims 3 (`render_bridge.rs:1594-1610` reads `word_7` via `payload`; `word_9`/`tail_bytes` and `LocalSkillRoster` extra fields unread), 9 (no `FollowingSkillBurstMode >= 2`; real gap is `burst_mode == 1` interrupt snap; `.3e` local effects deferred to `R-15A`).

---

## 2. Equipment Cooldown Formula & Sign Bug (`z_unpacked.exe 0x0051a80a..0x0051aa9d`)

- **Instant-reset check (`0x0051a80a..0x0051a88f`):** Reads `attr[0x16f]` (`1..=100`) and rolls against a random value via `0x4aecc0` to short-circuit the cooldown (`next_ready = now`).
- **Timing-adjust subtraction (`0x0051a8dd..0x0051a8e6`):** `sub edx, ecx` (`flat_adjust -= skill_timing_adjust`). All 4 live Rust callers (`world.rs:2688, 2982`; `game_session.rs:4544, 8176`) pass `+timing_adjust` (inverted sign). The orphaned `aggregate_equipment_cooldown_adjustments` (`cooldown.rs:115`) already uses the correct `-`.
- **Packed skill-cooldown slots (`0x0051a8e9..0x0051a9bd`):** Two groups of 6 packed slots: `attr[0x14d..=0x152]` and the subsequent 6 slots. Each packed slot has `high16 = skill_id`, `low16 = signed i16` cooldown adjustment; matching the skill adds the low16 delta to `flat_adjust`.
- **Attribute adjustments (`0x0051a9bd..0x0051aa1b`):** `flat_adjust -= attr[0x96]`; if `skill.type == 10` (`0x0a`), `flat_adjust -= attr[0x7c]`; `pct_modifier += attr[0x3c]`.
- **Final cooldown (`0x0051aa64..0x0051aa9d`):**
  `next_ready = now + action_offset + flat_adjust + (base_cd * (100 + pct_modifier)) / 100`.

### 2.1 Rust wiring seam (derived)

- Wire `CooldownEquipmentModifiers` (`cooldown.rs:80-219`) through `record_cooldown_with_equipment` at `world.rs:2688, 2982` and `game_session.rs:4544, 8176`; pass `-timing_adjust` (or let `aggregate_equipment_cooldown_adjustments` apply the sign once).
- Populate `SecondarySpeedModifiers::from_roster` and call `compute_scaled_burst_or_ankylose_with_modifiers` (`missile/engine.rs:1324-1455`) at `game_session.rs:8046, 8056` and `world.rs:2769, 2779`.

---

## 3. `TargetType == 3` Trap Targeting (`0x0059819c..0x00598560`, `0x004ae4f0`) & Cast Validation

### 3.1 `KSkill::CanCast` jump table (`0x00598bf4`)

| `TargetType` | Handler VA | Semantics |
| :---: | :---: | :--- |
| `0` | `0x5981d1` | NPC target |
| `1` | `0x598309` | Ground target; rewrites `-1` via `0x48efd0`, `-2` via `0x4ae4f0` |
| `2` | `0x59837e` | NPC or Ground target |
| `3` | `0x598520` | **Trap-only target**: checks `nParamX == -2` (`0xfffffffe`), else emits TCVN3 `"Chỉ có thể sử dụng võ công này với Bẫy!"` (`0x0091faa8`, `0x00928fa8 = b'B\xc9y'`) |

- `0x004ae4f0` resolves `nParamX == -2` via `KSubWorld::GetTrapPos` (`0x00553750`).
- `skills.txt` (`2,447` rows): `TargetType` distribution `{0: 928, 1: 871, 2: 541, 3: 1 (ID=64 Phá quan thuật / 机关破解术.lua), 5: 1 (ID=1218 Nuôi Tiểu Điêu / 喂养小貂.lua)}`.
- **Correction:** `crates/jx2-combat/src/validator.rs:691-697` conflated `target_type == 3` with `TrapLimitReached`. Legacy semantics are **trap-targeting** (`nParamX == -2` resolved through `GetTrapPos`), not a trap-placement count limit.

---

## 4. Skill Chaining (`NextSkillID`, `SubSkill1..2ID`, `FollowingSkillBurstMode`)

- **`KSkill::Load` (`0x0059aec4..0x0059afa9`) struct offsets:**
  - `+0x4c NextSkillID`
  - `+0x50 FollowingSkillID`
  - `+0x54 FollowingSkillBurstMode`
  - `+0x58 FollowingSkillTargetType`
  - `+0x5c SubSkill1ID`
  - `+0x60 SubSkill2ID`
- **`skills.txt` counts:** `NextSkillID = 412`, `FollowingSkillID = 18`, `SubSkill1ID = 392`, `SubSkill2ID = 56`, `FollowingSkillBurstMode = {'1': 2}` (IDs `44 -> 519`, `1942 -> 1943`; all others `0`/empty).
- **`GetParam(0x12)` (`NextSkillID`, `0x004a7a62..0x004a7ab6`, `0x004a395d`):** combo skills (`skill_type == 13` / `0x0d`) resolve `NextSkillID` at caster skill level (`[npc+0x341a]`) via `g_SkillManager` (`0xaeb1e0 -> 0x46ce80`) within `NextSkillWaitTime` (`0x0059b2a7`).
- **`GetParam(0x16)`/`GetParam(0x17)` (`SubSkill1ID`/`SubSkill2ID`, `0x004a7468..0x004a75fa`):** computes sub-skill level/probability from level params `0x09`/`0x0a` (`SubSkill1`) and `0x0b`/`0x0c` (`SubSkill2`) plus `attr[0x9f]`, `attr[0x105]`, `attr[0xe3]` (`SubSkill1`) / `attr[0x106]` (`SubSkill2`) + roster modifier + `[npc+0x344c]`.
- **`GetParam(0x14)` (`FollowingSkillBurstMode`):** exhaustive `.text` census yields **only 2 callers**:
  1. `0x004a6939` — completion check (`0 | 1`).
  2. `0x004a02df` — command-interrupt check (`== 1` calling `EndRushAndSnapToRelease` `0x004ac150`).
  Confirms **no values `>= 2` exist**.

---

## 5. `Switch("pk")` (`0x006416f8`) & PK Command Consolidation

- `Switch` string table at `0x008fbcb8` (11 entries: `run..combat`, index `3 = "pk"` at `0x008fbcc4`), jump table `0x006417fc[3] -> 0x006416f8`.
- **1-arg `Switch("pk")` (`ebx == -1`):** calls `g_pCoreShell->GetGameData(0x2a, 0, 0)` and toggles `0 <-> 1` (`!cur`).
- **2-arg `Switch("pk", mode)`:** uses explicit `mode`.
- Both call `g_pCoreShell->OperationRequest(0x39, 0, value)` (`GOI_PK_SETTING -> C2S 0x2b` sub `1`) and refresh `KUiPK` (`0x006729b0`).
- **Rust consolidation (derived):** route `battlefield.rs:435-441` and `player_menu.rs:145` through `jx2_world::pk` builders (`build_pk_mode_packet`, `build_enmity_pk_packet`, `build_exercise_pk_packet`) and wire `C2sPkCommand::exercise` + `LocalPkState` spar invite state (`pk.rs:108-136`).

---

## 6. Procedural Lua (`GetSkillLevelData`) & `ScriptVm` Unification

- `skills.txt` references `2,029` unique `LvlSetScript` paths; all `51/51` unpacked scripts on `GameServer2021` invoke `Include("\\script\\skill\\skillfunctions.lua")` (`239` lines defining curve helpers `Link`/`Line`/`Conic` & `GetSkillLevelData`).
- `jx2-script::ScriptVm` (`crates/jx2-script/src/{vm.rs,compat.rs}`) already provides:
  - sandboxed Lua 5.4 (`16 MiB` / `100k` instruction limit),
  - GBK/TCVN3 raw-byte preservation,
  - real VFS `Include` (`MAX_INCLUDE_DEPTH = 16`),
  - Lua 4.0 normalizer (`%upvalue`, `for k,v in tbl`, `arg`),
  - `:` methods, multi-return, and full stdlib,
  - with zero dependency cycle to `jx2-combat`.
- `ProcVm` (`skill_level.rs:344-466, 942-2945`) returns `Nil` for `Include` at `:2685` and lacks the above; unifying onto `ScriptVm` retires the bespoke VM.

---

## 7. `skill_adjust.txt` (`KSkillAdjustManager`, `0x005908a0`), `&ss_` Tooltip Tokens (`special_state_config.txt`, `0x00610632`), & Status Tints

### 7.1 `skill_adjust.txt`

- Path `\settings\skill\skill_adjust.txt` (`133` lines; `KSkillAdjustManager::Init` `0x005908a0`, `.\Src\Skill\SkillAdjust\KSkillAdjustManager.cpp`).
- Columns: `ID`, `SkillID` (`%d;%d;%d`), `AttriType`, `AttriContent`, `AdjustValue`, `AdjustPercent`, `NeedSync`.
  - `AttriType 0`: `55` rows -> magic attrib via `0x0048fb60`.
  - `AttriType 1`: `54` rows -> skill attrib via `0x0059d7d0`.
  - `AttriType 2`: `23` rows -> 38-entry damage attrib table at `0x008799d8` via `0x0059d910`.
- Server handlers: `KSpecialAttribute::SkillAdjust` (`0x0072f674`), `SkillAdjust2` (`0x0072f736`).

### 7.2 `&ss_` tokens

- `0x00610632..0x00610738`, `0x00464afb`, `0x00492100`, `0x004922b0`, `0x00492350`.
- Singleton `0xa64ed0` loaded from `\settings\skill\special_state_config.txt` (`263` lines, `0x00491610`).
- Packed value `(param_hi16 << 16) | state_id_lo16`:
  - `&ss_t` -> duration (if `TimeEnhance != 0 && param_hi16 > 0`, `time * param_hi16 / 100`).
  - `&ss_<0..9>` -> attribute `Value_i`.
  - `&ss_<0..9>p` -> `Probability_i`.
- `Enhance_i` bitmask (`0x00492100`):
  - `0x1` scales `prob * hi16 / 100`,
  - `0x2` scales full `val`,
  - `0x4` scales low16 of `val`,
  - `0x8` scales high16 of `val`.

### 7.3 Status tints & ownership boundaries

- Extend `crates/jx2-world/src/render_bridge.rs:2196-2208` beyond `immobilize_root` + local `sleep_active` using active status IDs/payload.
- Respect `R-15A` ownership for `.3e` VFX overlays and `R-02` ownership for `KUiRoleStatus` buff tooltips.

---

## Addendum (2026-12-18)

Direct `objdump -d -M intel --start-address=0x0051a8dd --stop-address=0x0051aa25` verification on canonical `z_unpacked.exe` (`SHA-256 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) clarifies three §2 / Claim 3 details:

1. **Packed cooldown slot loops (`0x0051a8e9..0x0051a9bb`):** The first loop iterates `attr[0x14d..=0x152]` (`6` slots) and **subtracts** the signed low-16-bit delta (`sub edx, ecx` at `0x0051a94b`). The second loop iterates `attr[0x1ee..=0x1f2]` (**`5`** slots, not 6) and **adds** the signed low-16-bit delta (`add ecx, [ebp+0x14]` at `0x0051a9b3`). `crates/jx2-combat/src/cooldown.rs` (`skill_cd_reduction_slots: [u32; 6]`, `skill_cd_extension_slots: [u32; 5]`) already matches the binary.
2. **`attr[0x7c]` gate (`0x0051a9d8..0x0051a9ee`):** Calls `KSkill::GetParam(4)` (`Style1 == 10`, `[skill+0x1c]`), not `skill.type == 10`. `crates/jx2-combat/src/cooldown.rs` (`skill_style1 == 10`) already matches the binary.
3. **Claim 3 consumer boundaries:** `LocalSkillRoster::field_0` and `field_2` are consumed by `SecondarySpeedModifiers::from_roster`, and `ActiveStatusEntry::word_7()` is consumed by `render_bridge.rs` status-title lookup (`TASK-13-21-02`). Remaining `S2C 0x6e` fields (`field_4`, `attack_completion_adjust`, `completion_byte`, `field_c`) remain `U-1` (`combat-learned-skill-sync.md`); `ActiveStatusEntry::word_9()`, `tail_bytes()`, and `LocalStatusTable::payload()` have no verified consumer outside `TASK-13-23` (status tints) and `R-02` (`KUiRoleStatus` buff tooltips).
4. **Trap-targeting resolution (`0x00598309..0x00598560`, `0x004ae4f0 -> 0x00553750`):** Direct `objdump` verification confirms `0x00553750` is `KSubWorld::Map2Mps` (called via `0x004ae4f0`), `TargetType == 3` (`0x00598520`) strictly requires `nParamX == -2` (`0xfffffffe`, mapped to `WireAttackTarget::CursorToken` in `jx2-protocol`), and `TargetType == 1` (`0x0059832b..0x00598343`) rewrites `nParamX == -2` to ground MPS coordinates.
5. **`FollowingSkillBurstMode == 1` interrupt (`0x004a029c..0x004a035b`):** Direct `objdump` verification confirms `KNpc::SendCommand` snaps via `EndRushAndSnapToRelease` (`0x004ac150`) only when an active skill is in progress, the incoming skill ID equals `[npc+0x3418]`, `GetParam(0x13) > 0` (`FollowingSkillID`), and `GetParam(0x14) == 1` (`FollowingSkillBurstMode`), then forwards the command and returns `0` without overwriting `active_cast`.
6. **`special_state_config.txt` (`0x00491610`) & `&ss_` bitmask (`0x00492100`, `0x004922b0`, `0x00492350`, `0x00610632`):** Direct `objdump` verification confirms `0x00491610` indexes rows 1-based (`state_id = row_index - 1`, valid `1..count`) and reads `AttributeCount`, `EventType` (`0x00491821..0x004918d5` reads via `GetString` and scans a 7-entry `char[7][32]` string table at `0x008faa18`, default `7`), `TargetType`, `Time`, `TimeEnhance`, and 0-indexed `Attribute_%d`, `Value_%d`, `Probability_%d`, `Enhance_%d` (`i in 0..AttributeCount`). `0x00492100` scales `prob` by `hi16 / 100` (signed) when `enhance & 0x1 != 0`, then applies mutually exclusive `if/else if` branches: `0x2` scales full `val * hi16 / 100` (signed); `0x4` scales `(val & 0xFFFF) * hi16 / 100` (signed) added to `val & 0xFFFF0000`; `0x8` scales `(((val as u32 & 0xFFFF0000) * (hi16 as u32)) / 100) & 0xFFFF0000` (unsigned `div`) added to `val & 0xFFFF`. `0x00610632..0x00610738` evaluates the base variable first, unpacks `state_id = raw & 0xFFFF` and `param_hi16 = (raw >> 16) & 0xFFFF`, dispatches `t` (`0x00492350`) or `'0'..='9'` with optional `'p'` (`0x004922b0`), and passes the replaced value into downstream formatting.
7. **`skill_adjust.txt` (`KSkillAdjustManager::Init` `0x005908a0`) & client caller boundary:** Direct `objdump` verification confirms `KSkillAdjustManager` lives at `g_SkillManager + 0x44` (`0x00aeb224`) and reads `ID`, `SkillID` (`%d;%d;%d`), `AttriType`, `AttriContent`, `AdjustValue`, `AdjustPercent` (client does not read `NeedSync`). `0x0059d910` scans the 38-entry fixed-stride `char[38][32]` table at `0x008799d8` (`common_probability` .. `damage_condition_attribute`). Exhaustive `.text` xref scan of `0x00aeb224` finds **only 2 runtime callers**: `0x005c30d0` (called by `0x004eaa12`) and `0x005c3150` (called by `0x004eaa8d`), both mutating `[KNpc + 0x39a8]`; no Rust S2C skill-adjust decoder or `[KNpc + 0x39a8]` accumulator exists yet, so `TASK-13-23-03` parses and exposes `SkillAdjustTable` on `SkillTable` as an intentional `public API for FEAT-13`.
8. **Status tints (`render_bridge.rs:2196-2208`) & `U-13-15.2` boundary:** `docs/evidence/combat-status-sync-and-death.md` Addendum (`2026-11-27`) proves `LocalStatusTable` (`0x00a64730`) has 0 render/tint xrefs in `z_unpacked.exe`, and `U-13-15.2` remains open (no binary-verified status-ID-to-RGB tint mapping beyond `immobilize_root` + `sleep_active`; `[KNpc+0xac0]`/`[KNpc+0xae0]` are `.3e` VFX IDs owned by `R-15A`). Status tint extension is deferred until positive binary/resource evidence closes `U-13-15.2`; this supersedes item #3's earlier mention of `TASK-13-23` (status tints), as `TASK-13-23` was split into `TASK-13-23-01..03` without status-tint changes.
9. **`Switch("pk")` (`0x006416f8`), `C2S 0x2b` sub-command (`0x0053c250`), & Rust PK crate boundaries:** Direct `objdump -d -M intel` verification on canonical `z_unpacked.exe` (`0x006416f8..0x00641735`, `0x0053c41c..0x0053c496`) confirms: (a) `0x006416f8` checks `ebx == -1` (1-arg) to read `GetGameData(0x2a, 0, 0)` and toggle `!cur` (`neg eax; sbb eax, eax; inc eax`), otherwise forwards explicit `ebx`, calling `OperationRequest(0x39, 0, value)`; (b) `0x0053c250` (`KPlayerPK::ApplySetNormalPKState`, `0x0053c41c..0x0053c43d`) emits 7-byte `C2S 0x2b` with `wLength = 6` and **`btSubCmd = 0`** (not `sub 1`, correcting §5's typo that conflated `S2C 0x3a sub 1` with `C2S 0x2b sub 0`), `packed_mode = (pk_state & 0x0f) | ((sub_flag & 0x0f) << 4)` (matching `C2sPkCommand::switch_mode` in `crates/jx2-protocol/src/combat.rs:140,175`), and does not mutate local `pk_mode` client-side (waits for `S2C 0x3a sub 1`). Live crate paths are `crates/jx2-screens/src/host/battlefield.rs:435-441` (not `jx2-world/src/battlefield.rs`) and `crates/jx2-social/src/player_menu.rs:145` (not `jx2-screens/src/player_menu.rs`); `jx2-social` intentionally depends only on `jx2-data` + `jx2-protocol` (not `jx2-world`), so `player_menu.rs` keeps calling `C2sPkCommand::apply_enmity` directly. No `KUiPK` screen, enmity PK UI, or spar-invite prompt UI exists in `crates/jx2-screens/` yet, so `build_enmity_pk_packet`, `build_exercise_pk_packet`, and `LocalPkState` spar-invite accessors (`pk.rs:108-136, 276-286`) remain public library APIs in `jx2-world::pk` until `KUiPK`/spar-invite UI lands.
