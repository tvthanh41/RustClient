# Evidence: Horse Mount Sync (`S2C 0x34` Tag `0x1e`), `KUiSkillBar` L/R Selection (`0x49ed0636`), and Pre-Cast `HorseLimit`/`WeaponLimit` Gates

- **Binaries:** `z_unpacked.exe` (`19,681,280` B, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`), `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin` (SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`)
- **PAK Corpus:** `D:\Games\Volam\Client-2021-Offline-Original\data\{shiina,update_c,ui,settings}.pak`
- **Date:** 2026-12-09
- **Confidence:** `observed` (direct disassembly of client + server + PAK `skills.txt`/INIs)
- **Reproduce:** `objdump -d -M intel --start-address=0x00516ca0 --stop-address=0x00516e16 z_unpacked.exe`; `--start-address=0x0050ab70 --stop-address=0x0050ac50`; `--start-address=0x00509150 --stop-address=0x00509170`; `--start-address=0x0067b8f0 --stop-address=0x0067b947`; `--start-address=0x0051a270 --stop-address=0x0051a690`; `--start-address=0x00703b00 --stop-address=0x00704675`; `--start-address=0x00503dc0 --stop-address=0x005059b0`; `--start-address=0x00597bd0 --stop-address=0x00597e80`; `--start-address=0x004abdb0 --stop-address=0x004abe68`; `--start-address=0x004a2f00 --stop-address=0x004a3e15`; `objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x005ae882 --stop-address=0x005ae9ee SO2GameSvrD_unpacked.bin`; `--start-address=0x00663bd4 --stop-address=0x00663d08 SO2GameSvrD_unpacked.bin`
- **Used by:** [TASK-22-43](../tasks/FEAT-22/Task-22-43.md), [TASK-22-44A](../tasks/FEAT-22/Task-22-44A.md), [TASK-22-44B](../tasks/FEAT-22/Task-22-44B.md), [TASK-22-45A](../tasks/FEAT-22/Task-22-45A.md), [TASK-22-45B](../tasks/FEAT-22/Task-22-45B.md)

---

## 1. Horse Mount/Dismount (`M` Hotkey & `S2C 0x34` Tag `0x1e`)

1. **Hotkey & C2S path (`\Ui\autoexec.lua` `0x8fbb77de`, `0x00516ca0..0x00516e16`, `0x0049fa20`):**
   - `AddCommand("M", "", "Switch([[horse]])")` -> `0x00641758` -> `CoreShell::ProcessInput(op=4,1,0)` -> `0x00516ca0(1)`:
     - Checks horse equipped in slot `0xa` (`KItemList::GetEquipment(0xa)` at `0x00516d22`).
     - Reads `KNpc::CheckFlag(0x2)` (`bRideHorse` at `0x00516d3e`); sends `KNpc::SendImmediateCommand(6)` (Dismount) if mounted, `5` (Mount) if on foot -> `KNpc::RideHorse(1|0)` (`0x0049fa20`, checking alive/non-blocking states) -> emits 18-byte `C2S 0x24` (`0x00507a00`).
2. **Server handling & authoritative S2C reply (`SO2GameSvrD` `0x005ab8a7`/`0x005ab8bf` -> `0x005ae882` -> `0x005be03c`):**
   - Server `RideHorse` (`0x005ae882`) silently rejects (`ret 0`) if `CheckFlag(0x2)` already equals target state; otherwise queues `cmd=0x1a` without emitting `S2C 0x27`, completes in `OnRide` (`0x005be03c`), and sends **`S2C 0x34` tag `0x1e`** (`SyncStateFlags`).
   - Client `S2C 0x34` tag `0x1e` (`0x00509151..0x0050916b`) calls `0x0050ab70` (same routine as `S2C 0x23`/`0x24`), setting `riding = (flags & 0x0008) != 0`, calling `KPlayerRes::SetHorse(riding ? [npc+0x2dc] : 0)` (`0x0050abe3`) AND `KNpc::SetFlag(0x2, riding)` (`0x0050ac3c`).
3. **Rust defects (`crates/jx2-world/src/sync.rs`, `crates/jx2-app/src/game_session.rs`):**
   - `WorldSyncHandler::on_npc_med_sync` drops `S2C 0x34` tag `0x1e` into `_ => {}`.
   - Riding truth is split: `toggle_mount` reads `entity_flags & 0x2`, while rendering reads `equipment.is_riding` (written by tag `0x03`/`0x23`, never synced with `entity_flags & 0x2` by `apply_player_state_flags` or `0x27` cmd `5|6`). When `S2C 0x34 tag 0x03` mounts `cbtest` visually, `entity_flags & 0x2` stays `0`, so pressing `M` sends `cmd=5` (Mount) which the server rejects.
   - `toggle_mount` lacks the slot `0xa` equipped-horse check and dead/blocking state guard.

---

## 2. `KUiSkillBar` (`0xbf32c1af`) & `KUiSkillTree` (`0x49ed0636`) Left/Right Skill Selection

1. **`KUiSkillBar::WndProc` (`0x0067b8f0..0x0067b944`, `0xbf32c1af`):**
   - Clicking `ImediaLeftSkill` (`7,7,36x36`) runs `Open([[leftskill]])` (`0x0064b4b3` -> `KUiSkillTree::OpenWindow(1)`).
   - Clicking `ImediaRightSkill` (`48,7,36x36`) runs `Open([[rightskill]])` (`0x0064b4e4` -> `KUiSkillTree::OpenWindow(0)`).
2. **`KUiSkillTree` (`0x007038b0..0x00704674`, `\ui\第三版\技能选择树.ini`, `0x49ed0636`, `ui.pak`, 224 B):**
   - `[Main]`: `LeftBtnPos=740,400`, `RightBtnPos=740,400`, `BtnSize=40,40`, `AutoAglin=1, XAglinType=1, YAglinType=1`.
   - `LoadScheme` adds `(screen_w - 800, screen_h - 600)` to `LeftBtnPos`/`RightBtnPos`; `UpdateWndRect` (`0x00703b00`) lays out `6` skills per row above-left of the anchor.
   - Click selects Left (`op=7` -> `0x0048aca0`, `player+0x66a0/+0x66ac`) or Right (`op=5` -> `0x0048abf0`, `player+0x66a4/+0x66a8`) and hides popup; right-click/outside/Esc dismisses.
3. **Left vs Right skill filtering (`0x0051a510` / `0x0051a270`) & `skills.txt` col `[18]` `CastInLeftKey`:**
   - **Left list (`0x0051a510`):** slot 0 is ALWAYS `[player+0x669c]` (weapon-matched normal attack, written on weapon equip/unequip at `0x00503e22` / `0x005041df` via lookup `0x005058b0` by `detail_type 0..=15`, `15` = unarmed -> ID `1`, `0` -> ID `2` where `Type == -1` and `WeaponLimit == (1 << detail_type)`), followed by learned skills with `Type % 100 ∉ {0, 3, 6, 25}` AND `CastInLeftKey != 0`.
   - **Right list (`0x0051a270`):** learned skills with `Type % 100 ∉ {-1, 0, 3, 6, 25}` (all active skills regardless of `CastInLeftKey`, excluding `Type == -1` normal attacks).
   - Sample `cbtest` (`Route=11`): `ID=1` (`Type=-1, CastInLeftKey=1`), `ID=2` (`Type=-1, CastInLeftKey=1`), `ID=107` (`Type=1, CastInLeftKey=1`), `ID=105,108,110,111,112,113` (`CastInLeftKey=0`, Right-only), `ID=103,104,106,109` (`Type=3`, Passive).
4. **Rust defects:** `KUiSkillBar` slots are non-interactive; `OpenTarget` lacks `LeftSkill`/`RightSkill`; `GameSession` has a single `selected_skill` for both left and right clicks; `SkillTable` omits `CastInLeftKey`; `KUiSkillTree` (`0x49ed0636`) does not exist.

---

## 3. Pre-Cast `HorseLimit` & `WeaponLimit` Validation (`0x004a2f00`, `0x00596ba0`, `0x004abdb0`)

1. **`C2S 0x23 cmd=3` wire parity:** Verified byte-exact against `SO2GameSvrD` (`0x00663bd4..0x00663d06`).
2. **Validation BEFORE swing/send:** `KNpc::DoAttack` (`0x004a2f00`) calls `KSkill::CanCast` (`0x00596ba0`) BEFORE `SetDoing(7)` (`0x004a3db7`) and BEFORE sending `C2S 0x23` (`0x004a086a`). Failed `CanCast` plays zero animation and sends zero packets.
3. **`skills.txt` col `[15]` `HorseLimit` (`0x00597bef..0x00597ce9`) & `KNpc::IsRidingWarHorse` (`0x004abdb0..0x004abe68`):**
   - `HorseLimit == 0`: allowed on foot; while riding (`CheckFlag(0x2)`), requires `IsRidingWarHorse == true`, else `"Bạn cần phải cưỡi chiến mã đặc thù để sử dụng võ công này!"` (`0x0091e4a8`).
   - `HorseLimit == 1`: forbidden while riding, else `"Không thể cưỡi ngựa khi sử dụng võ công này!"` (`0x0091e3a8`).
   - `HorseLimit == 2`: requires riding AND `IsRidingWarHorse == true`, else `0x0091e4a8`.
   - `IsRidingWarHorse` (`0x004abdb0`): reads horse item in slot `0xa` (`0x00501790`), returns `true` iff `(item.detail_type == 6 && npc.faction == 6)` OR `item.detail_type == 20 (0x14)`.
4. **`skills.txt` col `[14]` `WeaponLimit` (`0x00597d23..0x00597e76`):**
   - `-1`: any weapon / unarmed.
   - Unarmed (`slot 2 == None`): requires `(WeaponLimit & 0x8000) != 0`, else `"Bạn không thể tay không sử dụng võ công này!"` (`0x0091eda8`).
   - Armed (`slot 2 == Some(weapon)`): requires `(WeaponLimit & (1 << weapon.detail_type)) != 0`, else `"Vũ khí của bạn không phù hợp với võ công sử dụng!"` (`0x0091e2a8`), AND `weapon.durability > 0`, else `"Trang bị đã hỏng, không thể sử dụng võ công này!"` (`0x009203a8`).
5. **Sample `cbtest`:** `ID=1` (`WeaponLimit=32768` unarmed-only, `HorseLimit=1`), `ID=2` (`WeaponLimit=1` gloves, `HorseLimit=1`), `ID=105..113` (`WeaponLimit=1`, `HorseLimit=1`).
6. **Rust defects:** `SkillTable` ignores `HorseLimit`/`WeaponLimit`; `validate_cast`/`check_cast` omits horse/weapon checks so `request_cast` swings optimistically on horseback while server rejects; `try_auto_select_default_skill` hardcodes `ID=1` even with gloves equipped; `host.rs` discards `CastRejection` instead of emitting system message feedback.

---

## 4. Unknowns

- **`U-4-1`:** Exact `KUiGatherProgress` bar hook during `m_Doing == 0x19` mount channel.
- **`U-6-2`:** `CastInCity` (col 17) and stamina/life cost checks in `0x00597e80..0x005987e0`.

---

## Addendum (2026-12-09) — Resolution of `U-4-1` (`KUiGatherProgress` Mount Bar) and `U-6-2` (`CastInCity` & `CheckCost`)

- **Binary / Corpus:** `z_unpacked.exe` (`19,681,280` B, SHA-256 `83ba1862…`), `Dev2021\Client2021\settings\skill\skills.txt` (2,447 rows, 62 cols), `Dev2021\GameServer2021\script\skill\*.lua` (2,118 scripts)
- **Confidence:** `observed` (`objdump -d -M intel` + TSV/Lua corpus scan)
- **Reproduce:** `objdump -d -M intel --start-address=0x0067c4f0 --stop-address=0x0067c8eb z_unpacked.exe`; `--start-address=0x00673540 --stop-address=0x00673610`; `--start-address=0x004a4990 --stop-address=0x004a4d17`; `--start-address=0x004a6620 --stop-address=0x004a6664`; `--start-address=0x004ab530 --stop-address=0x004abb4d`; `--start-address=0x004a6cf0 --stop-address=0x004a7065`; `--start-address=0x005953e0 --stop-address=0x00596560`; `--start-address=0x00596ba0 --stop-address=0x00598bb3`
- **Used by:** [TASK-22-43B](../tasks/FEAT-22/Task-22-43B.md), [TASK-22-44A](../tasks/FEAT-22/Task-22-44A.md), [TASK-22-44B](../tasks/FEAT-22/Task-22-44B.md)

### 1. `U-4-1` Resolved — `KUiGatherProgress` (`0xcef6b2cb`) Mount Channel Bar
- **Frame-polled (no `CoreDataChanged` / no S2C progress packet):** `KUiPlayerBar::Breathe` (`0x00675250`) calls `0x00673540` -> `CoreShell::GetGameData(1)` (`0x004151b1`) -> `KNpc::GetGatherProgress` (`0x004ab530`) -> `KUiGatherProgress::UpdateData(cur, max, szDesc)` (`0x0067c510`, hides on `cur <= 0`; shows & updates `[ProgressBar]` + `[TxtDiscrib]` on `cur > 0`).
- **`KNpc::DoRide` (`0x004a4990..0x004a4d16`) & `KNpc::OnRide` (`0x004a6620`):**
  - Duration `[npc+0x38f4]`: `1` tick on dismount (`bRide <= 0`) or in city/peace (`CheckFlag(0x8)`), else `max(1, 9000 / (100 + GetAttr(0x142)))` ticks (`90` ticks = `5.0 s` at 18 TPS when `attr_0x142 == 0`).
  - Sets `m_Doing = 0x19` (`NpcDoing::Ride`) and resets `[npc+0x38f8] = 0`. Each tick increments `[npc+0x38f8] += 1`; on completion `OnRide` returns to stand without toggling `bRideHorse` (authoritative flag arrives via `S2C 0x34` tag `0x1e`). Any interrupting command cancels `0x19`.
- **`GetGatherProgress` (`0x004ab9fd..0x004aba5b`) `IsDoing(0x19)`:** outputs `cur = [npc+0x38f8]`, `max = [npc+0x38f4]`, and `szDesc` formatted via `"%s(%d%%)"` (`0x008733c4`) + `"Thú cưỡi"` (`0x009217a8`) -> `"Thú cưỡi(0%)"`..`"Thú cưỡi(100%)"`.
- **Rust gap:** `NpcDoing::Special4` (`25` = `0x19`) has no ride-channel timer, and `draw_gather_progress_overlay` (`crates/jx2-screens/src/host/world_huds.rs:299`, `TODO(FEAT-22-17A)`) has zero callers in `host.rs`.

### 2. `U-6-2` Resolved — `CastInCity` (Col 17) & `KSkill::CanCast` / `CheckCost` Audit
- **`CastInCity` (`skills.txt` col `[17]`, Lua `"skill_cast_in_city"`, `1,849` skills `0` / `543` skills `1`):** checked in `KNpc::SetActiveSkill` (`0x004a6e02..0x004a6ea3`, BEFORE `KSkill::CanCast`). When `CheckFlag(0x8)` (`entity_flags & 0x8`, city/peace flag from `flags & 0x0100`) and `CastInCity == 0` -> `"Võ công này không thể sử dụng tại đây!"` (`0x0091f2a8`). (Sample `cbtest` `Route=11`: `ID=1,2,107,108,110,112,113` have `CastInCity=0`; `ID=103..106,109,111` have `CastInCity=1`.)
- **`KSkill::CheckCost` (`0x005958e0..0x0059655e`):**
  - **Mana (`0x0059596a..0x00595dcf`):** `cost_mana_point` (349 scripts) + `cost_mana_percent` (36 scripts, `%` of `max_mana`, min `1` if `> 0`) -> `"Nội lực không đủ!"` (`0x0091e8a8`).
  - **Life (`0x00595b3c..0x00595d90`):** `cost_life_point` + `cost_life_percent` (4 scripts, `%` of `max_life`, min `1` if `> 0`) -> `"Sinh lực còn lại không đủ!"` (`0x0091e9a8`).
  - **Stamina (`0x00595dcf..0x00595ecb`):** `cost_stamina_point` / `cost_stamina_point_pk` -> `"Thể lực hiện tại không đủ!"` (`0x009200a8`).
  - **Secondary/deferred checks (recorded for future gameplay polish):** `cost_gas_point/percent` (`"Tụ khí hiện tại vẫn chưa đủ!"`), `cost_momentum` (`"Điểm sát khí hiện tại không đủ!"`), `cost_lingli_point`, `cost_love_degree`, consumables/ammo (`0x0091f7a8`/`0x0091fca8`/`0x0091eaa8`), `SpecialStateLimit` col `[60]`, `FormerSkillID` col `[21]`, emote flag `0x1`, stall/trade state `0x10`, bag weight `> 95%`, ground-target range clamping (`0x005988cb`), `Type 5/11/12/15/16/21/24/27/31` gates.
