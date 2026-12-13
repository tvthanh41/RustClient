# Evidence: `S2C 0x26` `cmd 5/6/7` Stationary Combat Reactions & Continuous Rubberbanding Lockout

- **Binary / Artifact:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - Live log `D:\Games\Volam\Client-2021-Offline-Original\logs\jx2-client.log` (`11,010` bytes, recorded `2026-12-13T11:35:02Z..11:36:05Z`, `release`, `1024x768`, `paint_fps=100`)
  - Capture `20261213-1135-51.4947926.mp4` (`8.1s`, recorded `2026-12-13 18:35 +07:00`)
  - `RustClient` workspace commit `5a3c9c9` on `feat/FEAT-22-live-client-playability-remediation`
- **Date:** 2026-12-13
- **Confidence:** `observed` (`objdump -d -M intel` disassembly, Ghidra decompilations in `rea_work/`, live log kinematic fit, and static Rust source trace)
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  objdump -d -M intel --start-address=0x004e50e0 --stop-address=0x004e526a $exe
  objdump -d -M intel --start-address=0x004a5720 --stop-address=0x004a5825 $exe
  objdump -s --start-address=0x008733f8 --stop-address=0x00873420 $exe
  objdump -d -M intel --start-address=0x004a1473 --stop-address=0x004a151b $exe
  ```
- **Used by:** [TASK-22-84](../tasks/FEAT-22/Task-22-84.md)

---

## §1. Live Incident Kinematics (`jx2-client.log` & `20261213-1135-51.4947926.mp4`)

1. **Map & Combat Context:** Character `abtest` enters Map `207` (`11:35:15.714974Z`, `region_id=6226005`), mounted on a horse in combat with `Cung Liệp`, `Binh Mộc Bài`, and `Kẻ Ác Nhân` (taking `-1` / `-381` hits).
2. **Repeated Hard-Snap Loop:** Starting at `11:35:32.002399Z`, the server repeatedly hard-snaps the local player back to `new_mps=(43702, 98115)` every `10`, `20`, or `30` simulation ticks (`0.555s`, `1.114s`, `1.667s` at `18 TPS`):
   - `10` ticks (`0.555s`): `old_mps=(43625, 97930)` → `new_mps=(43702, 98115)` (`delta = (-77, -185)`)
   - `20` ticks (`1.114s`): `old_mps=(43549, 97745)` → `new_mps=(43702, 98115)` (`delta = (-153, -370)`)
   - `30` ticks (`1.667s`): `old_mps=(43472, 97560)` → `new_mps=(43702, 98115)` (`delta = (-230, -555)`)
3. **Exact Speed & Heading Fit:**
   - Distance in `10` ticks: $\sqrt{77^2 + 185^2} = 200.38$ MPS = **`20.0` MPS/tick** (`jump_speed = 20`, vs `player_run_speed = 8`).
   - Heading: $\text{dir64\_from\_delta}(0 - 43702,\; 0 - 98115) = 44$ ($247.5^\circ$, $\cos = -0.3827$, $\sin = -0.9239$) — the local client is flying toward world origin **`(0, 0)`** (`~107,000` MPS away).
   - Video matches: mounted player faces up-left (`dir = 44`), snaps back to the mob pack every `~1–2s`, and cannot move, attack, cast, or dismount.

---

## §2. Legacy Binary Ground Truth (`z_unpacked.exe`)

### §2.1 `S2C 0x26` Local-Player Allowlist (`0x004e50e0..0x004e526a`)
`S2C 0x26` (`syncnpccmd`) permits `cmd_kind == 5` (`0x004e5130`), `cmd_kind == 6` (`0x004e5160`), and `cmd_kind == 7` (`0x004e516c`) for the local player and forwards them to `KNpc::SendCommand` (`0x0049ebd0`).

### §2.2 `KNpc::ProcessCommand` (`0x0049f6b0`) & `OnDoing` / `KNpc::Paint` Tables

| Wire `cmd_kind` | `ProcessCommand` Callee | Sets `m_Doing` | Frame Budget Formula | `OnDoing` Table (`0x008733f8`) | `KNpc::Paint` (`0x004a2574`) |
| :---: | :---: | :---: | :--- | :--- | :--- |
| `5` | `0x004a5720` | `2` | `([+0x3902] * (param_y + 100)) / 100` (ignores `param_x`) | `0x004a6b60` (stationary countdown → `OnStand`) | `0x004a1473` → action `0x5` (`被击`, Hurt/Hit flinch) |
| `6` | `0x004a5790` | `3` | `[+0x3904]` (ignores `param_x`, `param_y`) | `0x004a6b60` (stationary countdown → `OnStand`) | `0x004a14b5` → action `0x6` (`闪避`, Dodge) |
| `7` | `0x004a57e0` | `4` | `[+0x3906]` (ignores `param_x`, `param_y`) | `0x004a6b60` (stationary countdown → `OnStand`) | `0x004a14e8` → action `0x7` (`格挡`/`防御`, Block/Defend) |

- **All locomotion is `m_Doing == 1`** (`OnDoing[1] = 0x004a60f0`); `m_Doing == 0` is `OnStand` (`0x004a6010`).
- **None of `cmd 5`, `cmd 6`, or `cmd 7` moves the NPC or reads `(param_x, param_y)` as world coordinates.** When the server broadcasts `S2C 0x26 cmd_kind = 7` (Block/Defend) during combat, `(param_x, param_y)` is `(0, 0)`.

---

## §3. Compounding RustClient Defect Chain (`5a3c9c9`)

1. **Primary regression (`crates/jx2-world/src/sync.rs:1750-1759`, introduced in `TASK-22-62A`):**
   - `on_npc_command_sync` maps `0x07 => NpcCommand::Jump { target_mps_x: p.param_x, target_mps_y: p.param_y }`.
   - When the server sends `cmd_kind = 7` with `(0, 0)`, `WorldEntity::apply_command` (`crates/jx2-world/src/entity.rs:791-807`) sets `doing = NpcDoing::Jump` and `target_mps = Some((0, 0))`, and `world.rs:2506` flies the player at `jump_speed = 20` MPS/tick toward `(0, 0)`.
   - `sync.rs:1730-1749` also mislabels `0x05` / `0x06` as `NpcDoing::Walk` / `NpcDoing::Run` (though with `target_mps = None`, they only misplay animations).
2. **Hard-snap fails to clear `Jump` (`crates/jx2-world/src/sync.rs:1250-1252`, `crates/jx2-world/src/world.rs:2278-2285`):**
   - `on_npc_pos_min_sync` calls `world.halt_walk_run(key)` on server hard-snap, which only matches `NpcDoing::Walk | NpcDoing::Run`, leaving `NpcDoing::Jump` and `target_mps = Some((0, 0))` intact → infinite rubberband loop.
3. **Voluntary-action lockout (`crates/jx2-world/src/fsm.rs:371-373`):**
   - `if current_doing == NpcDoing::Jump && target_mps_active { return matches!(cmd, NpcCommand::Hurt { .. } | NpcCommand::KnockBack { .. }); }` permanently rejects all player movement, attacks, casts, sit, mount, and stand inputs while `Jump` flies toward `(0, 0)`.
