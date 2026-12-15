# Evidence: Left-Click Continuous Auto-Attack & Basic-Attack BurstTime Gate Parity

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Client Data:** `D:\Games\Volam\Client-2021-Offline-Original\data\` — `shiina.pak` (`EopiVip.ini` priority #0, `\settings\skill\skills.txt` plaintext 422,664 bytes, SHA-256 `94b5ab4e29436ef7273d2122033179375ce53981c177088b86ae35da6103ee02`), `script.pak` / `update_c.pak` skill Lua scripts, and `update_c.pak` (`package.ini` profile, AES-256-CBC `\settings\skill\skills.txt` decrypted plaintext 384,404 bytes, SHA-256 `f8474edd0694e97f1446285442c9c8eadb2176d750f852133e1d6e19e091a1fb`)
- **Date:** 2026-12-15
- **Confidence:** `observed` (`z_unpacked.exe` disassembly, canonical `Client-2021-Offline-Original` PAK extraction, and Rust source audit); `derived` (fallback to 17-tick baseline when `BurstTime <= 0` to match default weapon normal-attack cadence and prevent 1-tick rapid-click spam)
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x0040c649 --stop-address=0x0040c88b C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x004a0648 --stop-address=0x004a066e C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x004a35f6 --stop-address=0x004a3624 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x004a3924 --stop-address=0x004a3bb1 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x004a6a96 --stop-address=0x004a6b4b C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x004a7f48 --stop-address=0x004a7f8f C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x0058fcfe --stop-address=0x0058ffdb C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x0059b1c5 --stop-address=0x0059b250 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x0059ce90 --stop-address=0x0059d4f0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x00642e19 --stop-address=0x00643028 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `jx2-vfs` / `SkillTable::from_vfs` verification on `D:\Games\Volam\Client-2021-Offline-Original` (`EopiVip.ini` and `package.ini`)
- **Used by:** [TASK-22-98A](../tasks/FEAT-22/Task-22-98A.md), [TASK-22-98B](../tasks/FEAT-22/Task-22-98B.md)

---

## 1. Summary of Findings

Two distinct combat parity defects were confirmed against `z_unpacked.exe` and canonical `D:\Games\Volam\Client-2021-Offline-Original` PAK data:

1. **Issue 1 — Left-click continuous auto-attack missing (`TASK-22-98B`, `observed`):** In `z_unpacked.exe`, left-clicking a hostile target sets `KNpc+0x34cd = 1` (`m_bAttackMode`) and `KNpc+0x34cc = 1` (`m_bContinueAttack`) in `KNpc::SetActiveSkill` (`0x004a7f48..0x004a7f8f`). When `KNpc::DoAttack` executes (`0x004a35f6..0x004a3624`), non-zero `m_bContinueAttack` **retains** the locked target (`[npc+0xbb4] = target->m_dwID`, `[npc+0xbb8] = target_npc_idx`), so the per-tick auto-attack/chase loop (`0x0058fcfe..0x0058ffdb`) automatically re-dispatches `SendCommand(3, ...)` as soon as the previous attack animation and skill cooldown finish. Right-clicking sets `m_bAttackMode = 0`, enabling `m_bContinueAttack = 1` only while `VK_SHIFT` (`0x10`) is held. In Rust (`crates/jx2-app/src/game_session.rs`), `cast_targeted_or_chase`, `check_pending_chase_attack`, and `request_cast` unconditionally clear `self.pending_chase_attack = None` on `CastDecision::Admitted`, so a single click executes exactly one attack and stops.
2. **Issue 2 — Basic attack / empty `BurstTime` rapid-click exploit (`TASK-22-98A`):**
   - **Defect A (`BurstTime == 0` -> 1-tick cooldown / 18 attacks/sec, `observed` table/code + `derived` 17-tick guardrail):** In canonical `shiina.pak` (`EopiVip.ini` profile, `2,418` rows, `62` cols), **40** `CastInLeftKey == 1` skills have empty `BurstTime` (`""`) and empty `AnkyloseTime` (`""`) (`30` `Type=1`, `10` `Type=2`). Only **1** (`46`, `Phục Hổ Khí Công`) defines `skill_burst_time` in client PAK Lua (`script.pak`). The remaining **39** skills — including starter `(chiêu)` martial sub-skills `483..486, 488` (`Thái Tổ Trường Quyền`, `Tượng Hình Quyền Pháp`, `Trung Bình Kiếm Pháp`, `Khai Sơn Côn Pháp`, `Toái Diệp Châm Pháp`) — have empty `BurstTime` in `skills.txt` AND no `skill_burst_time` in Lua (under `package.ini` / `update_c.pak`, **35** `CastInLeftKey == 1` skills have empty `BurstTime` and empty `AnkyloseTime`). `SkillTable::parse_raw_bytes` (`crates/jx2-combat/src/data/skill_def.rs:623-625`) parses empty `BurstTime` as `0`. In `GameSession::request_cast` (`crates/jx2-app/src/game_session.rs:7402-7407`), `.or_else(|| combat_row.map(|r| r.burst_time)).unwrap_or(17).max(1)` receives `Some(0)`, skips `.unwrap_or(17)`, and clamps `base_burst_time = 1` tick (`55.5 ms`). That sets `scaled_burst = 1`, `total_frames = 1`, and `cooldown_deadline = loop_rate + 1`, allowing rapid-click casts at up to **18 attacks/second**. Filtering `<= 0` before `.unwrap_or(17)` restores the `17`-tick weapon normal-attack cadence as a local anti-exploit pacing guardrail.
   - **Defect B (Release-frame cooldown truncation, `observed`):** `GameSession::request_cast` (`7545-7552`) records `action_offset = total_frames` (`release_frame + scaled_ankylose`), matching `KNpc::DoAttack` (`0x004a3b73 -> 0x0051a7b0` `KSkillList::SetNextCastTime`). However, when `entity.cur_frame >= cast.release_frame`, `WorldState::step_entity_tick` (`crates/jx2-world/src/world.rs:2671-2680`) unconditionally overwrites the cooldown with `action_offset = 0`, shortening `cooldown_deadline` by `scaled_ankylose` ticks whenever `scaled_ankylose > 0`.

---

## 2. Legacy Binary Evidence — Left-Click Auto-Attack (`z_unpacked.exe`)

| Virtual Address | Symbol / Role | Verified Behavior |
| :--- | :--- | :--- |
| `0x00642e19..0x00642ef5` | `Mouse_Action` (left-click) | Left-clicking a hostile NPC invokes `OperationRequest(2, target_npc_idx, param2=1)`. |
| `0x00643013..0x00643028` | `Mouse_Force1` (right-click) | Right-clicking a hostile NPC invokes `OperationRequest(2, target_npc_idx, param2=0)`. |
| `0x0040c665..0x0040c88b` | `OperationRequest(2, target_idx, param2)` | If `param2 != 0` (left-click): selects left skill, calls `SetAttackMode(1)` (`0x004226ad`: `BYTE PTR [npc+0x34cd] = 1`), calls `SetActiveSkill`, stores `[npc+0xbb4] = target->m_dwID` and `[npc+0xbb8] = target_npc_idx`. If `param2 == 0` (right-click): selects right skill and calls `SetAttackMode(0)` (`[npc+0x34cd] = 0`). |
| `0x004a7f48..0x004a7f8f` | `KNpc::SetActiveSkill` | Resets `BYTE PTR [npc+0x34cc] = 0` (`m_bContinueAttack`). Checks `[npc+0x34cd]`: if non-zero (left-click), unconditionally sets `[npc+0x34cc] = 1`. If zero (right-click), calls `GetAsyncKeyState(0x10)` (`VK_SHIFT`, `0x004a7f60..0x004a7f71`) and sets `[npc+0x34cc] = 1` iff Shift is held (`& 0x8000`). |
| `0x004a35f6..0x004a3624` | `KNpc::DoAttack` target retention | Reads `BYTE PTR [npc+0x34cc]`. If `0`, clears `[npc+0xbb4] = 0` and `[npc+0xbb8] = 0`. If non-zero, **retains** both target fields across attacks. |
| `0x004a0648..0x004a066e` | `KNpc::CanExecuteCommand` | When `cmd->eCommand != 3` (any non-Attack command such as ground Walk/Run) and `[npc+0x34cc] != 0`, clears `BYTE PTR [npc+0x34cc] = 0`. |
| `0x0040c649..0x0040c656` | Ground-click cancellation | Clicking terrain clears `[npc+0xbb4] = 0` and `[npc+0xbb8] = 0`. |
| `0x004a2f8b`, `0x004a350a`, `0x004a3564` | `KNpc::DoAttack` failure cleanup | On invalid target / failed attack, clears `[npc+0xbb4]` and `[npc+0xbb8]`. |
| `0x0058fcfe..0x0058ffdb` | Per-tick auto-attack / chase loop | Validates `[npc+0xbb8]` and `target->m_dwID == [npc+0xbb4]`; clears on target death (`0x0058fec9..0x0058fed6`). When `dist <= range`, calls `SendCommand(3, -1, target->m_dwID, (level<<16)+skill_id, ...)` without clearing target lock. When `dist > range`, issues approach move toward `max(40, (range * 2) / 3)`. |

### Rust Parity Gap (`crates/jx2-app/src/game_session.rs`)
- `cast_targeted_or_chase` (`7046-7064`): only populates `self.pending_chase_attack` when `request_cast` returns `CastRejection::OutOfRange`; on `CastDecision::Admitted` it explicitly executes `self.pending_chase_attack = None` (`7062`).
- `check_pending_chase_attack` (`7067-7126`): clears `self.pending_chase_attack = None` on `CastDecision::Admitted` (`7121`).
- `request_cast` (`7516`): unconditionally clears `self.pending_chase_attack = None` on every admitted cast.
- `handle_combat_action` (`4212-4249`): does not carry `continue_attack` intent from left-click (`true`) vs right-click (`shift_held`).

---

## 3. Legacy Binary & Data Evidence — Attack Interval & Cooldown Gate

### 3.1 `KNpc::DoAttack` Frame & Cooldown Contract (`z_unpacked.exe`, `observed`)

| Virtual Address | Symbol / Role | Verified Behavior |
| :--- | :--- | :--- |
| `0x0059b1c5..0x0059b250` | `KSkill::LoadTabFile` | Loads `BurstTime` (`+0xcc` in level table, default `push 0x0`) and `AnkyloseTime` (`+0xd0` in level table, default `push 0x0`) columns from `skills.txt`. |
| `0x004a3924..0x004a3954` | `KNpc::DoAttack` base timing fetch | Fetches `base_burst_time` via `KSkill::GetParam(0x10)` (`0x0059d9a0 -> 0x0059da50`) into `[ebp-0x8]` and `base_ankylose_time` (`0x11`) into `[ebp-0x4]`. |
| `0x0059ce90..0x0059d4f0` | `KSkill::GetScaledBurstOrAnkylose` | Computes speed-scaled burst and ankylose frame durations from `attack_speed` / `cast_speed` and skill `burst_speed_pct` / `ankylose_speed_pct`. |
| `0x004a3aa2..0x004a3b29` | `KNpc::DoAttack` total frames | Computes `burst_frames = (base_burst * 100) / [npc+0x3424]` and `ankylose_frames = (base_ankylose * 100) / [npc+0x3428]`, stores `total_frames = burst_frames + ankylose_frames` in `[npc+0x38f4]`, and resets `[npc+0x38f8] = 0`. |
| `0x004a3b2c..0x004a3bb1` | `KNpc::DoAttack` -> `KSkillList::SetNextCastTime` (`0x0051a7b0`) | Records cooldown **once at attack entry** passing `[npc+0x38f4]` (`total_frames`) as `action_offset` (except skill types `0x0d`, `0x11`, `0x14` which pass `0` or defer). Never overwrites cooldown with `action_offset = 0` on release frame. |
| `0x004a6a96..0x004a6b4b` | `KNpc::OnAttack` | Advances `[npc+0x38f8]`, triggers release at scaled burst frame, and does **not** call `SetNextCastTime` again on release. |

### 3.2 `skills.txt` Empty `BurstTime` Census (`Client-2021-Offline-Original`)
- **Primary `EopiVip.ini` profile (`data\shiina.pak`, `\settings\skill\skills.txt`, `422,664` bytes plaintext, `2,418` rows, `62` cols, `xx_config.ini` `Switch=0`):**
  - Total `CastInLeftKey == 1` rows with empty `BurstTime` (`""`) and empty `AnkyloseTime` (`""`): **40** (`30` `Type=1`, `10` `Type=2`).
  - **1** skill defines `skill_burst_time` in its `LvlSetScript` Lua inside `script.pak`: `46` (`Phục Hổ Khí Công`, `17..19`). (Skills `126`, `127`, `130` already set `BurstTime = 28` in `shiina.pak`.)
  - **39** left-click skills have empty `BurstTime` in `skills.txt` AND **no** `skill_burst_time` in client PAK Lua (`script.pak` / `update_c.pak`): `219`, `378`, `379`, `382`, starter `(chiêu)` skills `483..486`, `488` (`Thái Tổ Trường Quyền`, `Tượng Hình Quyền Pháp`, `Trung Bình Kiếm Pháp`, `Khai Sơn Côn Pháp`, `Toái Diệp Châm Pháp`; note `487` `Khí Liệu Thuật (chiêu)` has `CastInLeftKey = 0`), plus `494`, `759`, `1035`, `1036`, `1069`, `1070`, `1144`, `1145`, `1266`, `1277`, `1802`, `1804`, `1807`, `1808`, `1810`, `1812`, `1815`, `1816`, `1818`, `1819`, `1821`, `1822`, `2312`, `2313`, `2384`, `2387`, `2388`, `2391`, `2392`, `30205`.
- **Secondary `package.ini` profile (`data\update_c.pak`, AES-256-CBC `\settings\skill\skills.txt`, `384,404` bytes decrypted plaintext, `2,234` rows, `61` cols):**
  - Total `CastInLeftKey == 1` rows with empty `BurstTime` (`""`) and empty `AnkyloseTime` (`""`): **35** (`30` `Type=1`, `5` `Type=2`), including `46`, `126`, `127`, `130`, `483..486`, `488`.
- **Weapon normal attacks (`IDs 1..17`, `Type = -1`):** have `BurstTime = 17` in both `shiina.pak` and `update_c.pak`.

### 3.3 Rust Parity Defects
1. **`crates/jx2-app/src/game_session.rs:7402-7407` (`derived` 17-tick guardrail):**
   ```rust
   let base_burst_time = level_data
       .as_ref()
       .and_then(|d| d.attr_value("skill_burst_time"))
       .or_else(|| combat_row.map(|r| r.burst_time))
       .unwrap_or(17)
       .max(1);
   ```
   Because `SkillTable::parse_raw_bytes` (`crates/jx2-combat/src/data/skill_def.rs:623-625`) parses empty `BurstTime` as `0`, `combat_row.map(|r| r.burst_time)` returns `Some(0)` (and any Lua `skill_burst_time <= 0` would also short-circuit). `.unwrap_or(17)` is bypassed and `.max(1)` clamps the attack duration to **1 tick (`55.5 ms`)**, enabling rapid-click spam (~18 casts/sec). Filtering `.filter(|&v| v > 0)` on both `attr_value("skill_burst_time")` and `combat_row.map(|r| r.burst_time)` enforces the `17`-tick default baseline (`18` ticks at `attack_speed = 100`) whenever `BurstTime` is empty/`0`.
2. **`crates/jx2-world/src/world.rs:2671-2680` (`observed`):**
   On the release frame (`entity.cur_frame >= cast.release_frame`), `WorldState::step_entity_tick` overwrites the local player's cooldown with `action_offset = 0`, erasing the `scaled_ankylose` portion that `GameSession::request_cast` (`7545-7552`) already recorded at cast entry (`total_frames = release_frame + scaled_ankylose`). Removing this redundant release-frame overwrite aligns local cooldown deadlines with `KNpc::DoAttack` (`0x004a3b73`) and preserves deferred leap cooldowns (`skill_type == 7` handled at `world.rs:2469`).

---

## 4. Reproduce Commands

```powershell
# 1. Inspect KNpc::SetActiveSkill, KNpc::DoAttack, KNpc::OnAttack, and auto-attack loop in canonical z_unpacked.exe
objdump -d -M intel --start-address=0x004a7f48 --stop-address=0x004a7f8f C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe
objdump -d -M intel --start-address=0x004a35f6 --stop-address=0x004a3624 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe
objdump -d -M intel --start-address=0x004a3924 --stop-address=0x004a3bb1 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe
objdump -d -M intel --start-address=0x004a6a96 --stop-address=0x004a6b4b C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe
objdump -d -M intel --start-address=0x0058fcfe --stop-address=0x0058ffdb C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe

# 2. Verify skills.txt loading from canonical Client-2021-Offline-Original (EopiVip.ini / package.ini) via jx2-vfs + jx2-data (`load_tab_bytes_from_vfs`)
cargo test -p jx2-world --test combat_archive_profile_tests
```
