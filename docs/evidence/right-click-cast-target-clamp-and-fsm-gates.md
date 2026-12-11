# Evidence: Right-Click Cast Target Normalization, Ground-Range Clamping, Cast FSM, Chase Loop, and HUD Hit-Testing

- **Binaries:** `z_unpacked.exe` (`19,681,280` B, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`), `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin` (SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`)
- **Data Corpus:** `D:\Games\Volam\Dev2021\Client2021\settings\skill\{skills,skill_res}.txt`, `D:\Games\Volam\Dev2021\GameServer2021\script\skill\丐帮净衣\霸王拳.lua`
- **Date:** 2026-12-10
- **Confidence:** `observed` (direct client + server disassembly and TSV/Lua inspection); `derived` for Rust failure traces
- **Reproduce:** `objdump -d -M intel --start-address=0x642f10 --stop-address=0x6430ad z_unpacked.exe`; `--start-address=0x64f6c0 --stop-address=0x64fb8c`; `--start-address=0x598100 --stop-address=0x598940`; `--start-address=0x49fcc0 --stop-address=0x4a088a`; `--start-address=0x4a2f00 --stop-address=0x4a3e15`; `--start-address=0x58fd00 --stop-address=0x58ffdb`; `objdump -D -b binary -m i386:x86-64 --adjust-vma=0x400000 -M intel --start-address=0x6a1d00 --stop-address=0x6a2560 SO2GameSvrD_unpacked.bin`; `--start-address=0x5ae43e --stop-address=0x5ae645`; `--start-address=0x5b880c --stop-address=0x5b9500`
- **Used by:** [TASK-22-57A](../tasks/FEAT-22/Task-22-57A.md), [TASK-22-57B](../tasks/FEAT-22/Task-22-57B.md), [TASK-22-57C](../tasks/FEAT-22/Task-22-57C.md), [TASK-22-57D](../tasks/FEAT-22/Task-22-57D.md)

---

## 1. `Bá Vương Quyền` (`ID = 107`) & Route 11 `skills.txt` Parameters

- **`Bá Vương Quyền` (`ID = 107`, Faction `10`, Route `11` Cái Bang Quyền):**
  - `[9] Type = 1`, `[13] TargetType = 2` (accepts BOTH Entity `-1` and Ground `>= 0`), `[14] WeaponLimit = 1` (gloves), `[15] HorseLimit = 1` (dismounted), `[17] CastInCity = 0`, `[18] CastInLeftKey = 1`, `[40] ValidObject = 456` (`0x1c8`: Enemy `0x8` + Player `0x40` + Monster `0x80` + Boss `0x100`, not Self `0x2`), **`[41] UseRange = 96` MPS** (~96px horizontal / ~48px vertical around feet), `[43] BurstTime = 18`, `[45] AnkyloseTime = 0`, `skill_cast_interval = 18` (1.0s), Lua `cost_mana_point = 4..5`.
- **Route 11 active right-click skills & `TargetType` / `UseRange` spread:**
  - `105` (`Thông Tý Quyền`): `Type=2`, `TargetType=0`, `ValidObject=2` (Self), `UseRange=1800`, `BurstTime=19`.
  - `108` (`Tỏa Hầu Cầm Nã Thủ`): `Type=1`, `TargetType=0`, `ValidObject=456`, `UseRange=224`, `BurstTime=13`.
  - `110` (`Lục Hợp Quyền Pháp`): `Type=1`, `TargetType=2`, `ValidObject=456`, `UseRange=160`, `BurstTime=18`.
  - `111` (`Túy Điệp`): `Type=2`, `TargetType=0`, `ValidObject=2` (Self), `UseRange=1800`, `BurstTime=37`.
  - `112` (`Túy Quyền`) / `113` (`Giáng Long Thập Bát Chưởng`): `Type=1`, `TargetType=1` (Ground-only), `ValidObject=456`, `UseRange=640` / `1800`.
- **Global `skills.txt` `Type % 100` active right-click census:** hundreds of active right-selectable skills (`Type % 100 ∉ {-1, 0, 3, 6, 25}`) have `Type % 100 >= 4` (e.g., `Type=10`: 75, `15`: 46, `20`: 29, `28`: 20, `8`: 16).

---

## 2. `KSkill::CanCast` Client (`0x0059819c..0x00598931`) & Server (`0x006a1d14..0x006a2556`) Parity

1. **`TargetType` jump table (`0x00598bf4` / svr `0x006a1d14`):**
   - `0` (`0x005981d1` / svr `0x006a1d88`): entity-only; if ground clicked and `(ValidObject & 0x2) != 0`, rewrites to `(-1, self.dw_id)`; else rejects (`"Chỉ có thể sử dụng võ công này với người!"`, `0x0091fea8`).
   - `1` (`0x00598309` / svr `0x006a1eac`): ground-only; if entity targeted (`param_x == -1`), rewrites `*param_x, *param_y` to target NPC's `(mps_x, mps_y)`, bypassing entity `CheckTarget` relation check.
   - `2` (`0x0059837e` / svr `0x006a1f2d`): accepts both Entity (`-1`) and Ground (`>= 0`).
   - `3` (`0x00598520` / svr `0x006a20f7`): trap/missile (`-2`).
2. **`CheckTarget` self-fallback (`0x005985a4..0x0059860a` / svr `0x006a2187`):** if `param_x == -1` and `CheckTarget` (`0x005953e0`) fails, if `(ValidObject & 0x2) != 0`, rewrites target to self (`self.dw_id`).
3. **Range handling (`0x005987e9..0x00598931` / svr `0x006a2388..0x006a2556`):**
   - **Entity target (`param_x == -1`):** rejects strictly if `dist > max_range` (zero server latency slack).
   - **Ground target (`param_x >= 0 && param_y >= 0`):** if `dist > max_range`, **never rejects** — clamps along the ray in `f32`: `*param_x = cx + trunc(((tx - cx) / dist) * max_range)`, `*param_y = cy + trunc(((ty - cy) / dist) * max_range)` and **admits** the cast.

---

## 3. Cast FSM, Cooldown Timing, & `C2S 0x23` Emission

1. **`KNpc::CanExecuteCommand` (`0x0049fcc0..0x004a06b0`):**
   - While `m_Doing == 7` (`Attack`, `0x004a010b..0x004a03c0`): rejects overlapping `cmd = 3` for local player (`return 0` at `0x004a03b9`).
   - While `m_Doing == 8` (`Cast`, `0x004a0090..0x004a0106`): rejects `cmd = 2 || 3`, emits `"Bạn đang thu chiêu, không thể tấn công!"` (`0x009298a8`), returns `0`.
2. **`KNpc::DoAttack` (`0x004a3b73..0x004a3bac`):** calls `SetNextCastTime` (`0x0051a7b0`) **immediately on entering `Attack`** with `action_offset = total_frames`, and refreshes in `DoCast` (`0x004a3e96`) with `action_offset = 0`. `total_frames` uses `BurstTime + AnkyloseTime` (e.g. `18 + 0 = 18` for `ID = 107`).
3. **`KNpc::ProcessCommand` (`0x004a086a`):** emits `C2S 0x23` ONLY **after** `CanExecuteCommand` + `DoAttack` + `KSkill::CanCast` succeed, carrying normalized/clamped coordinates.
4. **Server `ProcessCommand` (`0x005ae51b..0x005ae5ad`):** if `DoAttack` (`0x005b880c`) fails, clears active skill and forces `DoStand` (`0x005b6276`).

---

## 4. Right-Click Input, Chase Loop, & HUD Hit-Test

1. **`KUiGameSpace::WndProc` (`0x0064f660..0x0064fb8c`):** `WM_RBUTTONDOWN` (`0x0064f7c3`) invokes `Mouse_Force1()` (`0x00642f10`) -> `FindSelectNPC` (`0x0050fb10`); right-button hold does NOT auto-repeat (`[esi+0x124]` has zero readers in `0x0064e400..0x0064fc00`).
2. **Chase loop (`0x0040c811..0x0040c85d`, `0x0058fd00..0x0058ffdb`, `0x00510820`):** retains target `+0xbb4/+0xbb8`, approaches within `max(40, range * 2 / 3)` (e.g. `64` MPS for `96`-MPS melee) before attacking, and retries on transient busy/cooldown states.

---

## 5. Rust Root Causes (`RC-1`..`RC-7`)

| ID | Severity | Rust Location | Defect Summary |
| :--- | :--- | :--- | :--- |
| `RC-1` | `CRITICAL` | `crates/jx2-combat/src/validator.rs:280-289`, `host.rs:7725-7739` | Ground right-clicks beyond `UseRange` (`96` MPS for `ID = 107`) return silent `OutOfRange` instead of clamping `(x, y)` to `max_range_mps` along the ray. |
| `RC-2` | `CRITICAL` | `skill_def.rs:65-78`, `world_picking.rs:19-70`, `game_session.rs:6801-6833` | `TargetType` & `ValidObject` omitted; `pick_world_entity` picks non-hostile NPCs causing silent `DisallowedRelation` instead of ground fallback (`TargetType=2`), self-rewrite (`TargetType=0, ValidObject&2`), or entity->ground rewrite (`TargetType=1`). |
| `RC-3` | `CRITICAL` | `fsm.rs:328-352`, `game_session.rs:6873-6952`, `world.rs:1855-1864` | `can_change_doing` permits `Attack` re-entry during `Attack`/`Cast`; cooldown starts 18 ticks late at `DoCast`; `C2S 0x23` is queued before `send_command` succeeds; `total_frames` hardcodes `+ 4` instead of `AnkyloseTime`. |
| `RC-4` | `HIGH` | `crates/jx2-app/src/game_session.rs:6567-6635` | `check_pending_chase_attack` clears `pending_chase_attack` before `request_cast` and discards rejections (`OnCooldown`/busy), stops right at `96` MPS (server rejects if 1 tick behind), and `.max(50)` clamps short ranges up. |
| `RC-5` | `HIGH` | `crates/jx2-app/src/game_session.rs:6730-6733` | `check_cast` restricts `skill_supported` to `Type % 100 ∈ -1..=2`, rejecting hundreds of valid `is_right_selectable` skills (`Type=4,5,7..=24,26..=31`). |
| `RC-6` | `MEDIUM` | `crates/jx2-screens/src/host/chat.rs:174-261` | `ChatRoom_List` (`0x181bce67`, `313×120px` bottom-left) lacks `WidgetFlags::PENETRABLE`, swallowing world right-clicks via `is_input_consumed_at`. |
| `RC-7` | `LOW` | `validator.rs:58-74`, `host.rs:444-463` | Missing `RequiresEntityTarget` (`0x0091fea8`) legacy string and zero `tracing::debug!` telemetry on unmessaged cast rejections. |
