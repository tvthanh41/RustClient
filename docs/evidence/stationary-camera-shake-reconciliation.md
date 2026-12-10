# Evidence: Stationary Camera Shake from `S2C 0x25` `SmoothDrift` Invariant Violation

- **Artifacts:**
  - `z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (JX2-VIP-2022 repack)
  - `represent3.dll` — `1,379,840` bytes — SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`
  - User capture `Recording_2026-12-10_173327.mp4` (`390x246`, `30.00 fps`, `204` frames / `6.80 s`)
- **Date:** 2026-12-10
- **Confidence:** `observed` (frame-level video displacement measurement + `z_unpacked.exe`/`represent3.dll` disassembly + Rust source trace)
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  $dll = "D:\Games\Volam\Client-2021-Offline-Original\represent3.dll"
  objdump -d -M intel --start-address=0x004e4c30 --stop-address=0x004e4eb0 $exe
  objdump -d -M intel --start-address=0x004ddbc0 --stop-address=0x004ddcf0 $exe
  objdump -d -M intel --start-address=0x0050f650 --stop-address=0x0050f6f0 $exe
  objdump -d -M intel --start-address=0x004a6010 --stop-address=0x004a60f0 $exe
  objdump -d -M intel --start-address=0x10029d30 --stop-address=0x10029dc0 $dll
  ```
- **Used by:** [TASK-22-53](../tasks/FEAT-22/Task-22-53.md)

---

## 1. Quantitative Video Measurement (`Recording_2026-12-10_173327.mp4`)

Decoded all `204` frames (`30.00 fps`, `33.33 ms/frame`) in memory:
- **Local player HP bar (`abtest`):** bounding box `[140..194, 156..158]`, centroid `(163.68, 157.11)` — **`0.00 px` movement across all 204 frames** (both `camera.focus` and local nameplate anchor add the same rounded reconciler offset).
- **Background terrain & scenery:** rigidly translate together in discrete steps of `(-1.11 px, +0.56 px)`, matching `zoom = 6000` (`zoom_scale() = (6000 - 1000)/4500 = 1.11111`) for integer `camera.focus` steps of `(+1, -1)` MPS (`Δscreen_x = -Δfocus_x * 1.1111`, `Δscreen_y = -Δfocus_y * 0.5 * 1.1111`).
- **Period:** `20` cycles across `6666.7 ms` = **`333.33 ms/cycle` (`3.00 Hz`) = 6 ticks at 18 TPS**, matching `ox(t) = -3.0 * 0.5^(t / 120.0)` with `DEFAULT_RECONCILE_HALF_LIFE_MS = 120.0`, `DEFAULT_RECONCILE_SNAP_EPSILON_MPS = 0.5`, and `round(ox)` buckets for residual `current_mps - target = (-3, +3)` MPS:

| `round(ox)` bucket | Theoretical duration (`ox(t) = -3.0 * 0.5^(t/120)`) | Observed video (`30 fps`) |
| :--- | :---: | :--- |
| `round(ox) = -3` (`|ox| ∈ [2.5, 3.0]`) | `31.6 ms` (`0..31.6 ms`) | `1 frame (33 ms)`: `(+1.10, -0.55) px` |
| `round(ox) = -2` (`|ox| ∈ [1.5, 2.5]`) | `88.4 ms` (`31.6..120.0 ms`) | `3 frames (100 ms)`: `(0.00, 0.00) px` |
| `round(ox) = -1` (`|ox| ∈ [0.5, 1.5]`) | `190.2 ms` (`120.0..310.2 ms`) | `5–6 frames (167–200 ms)`: `(-1.08, +0.57) px` |
| `round(ox) = 0` (`|ox| < 0.5`) | `23.1 ms` (`310.2..333.3 ms`) | `0–1 frame (0–33 ms)`: `(-2.15, +1.06) px` |

---

## 2. RustClient Root Cause & Invariant Violation

1. **Contract mismatch (`crates/jx2-world/src/sync.rs:1170-1176` vs `crates/jx2-nav/src/reconciler.rs:173-195`):**
   - When the local player has `1 <= max(|dx|, |dy|) <= 400` MPS relative to `S2C 0x25` (`WorldSyncHandler::on_npc_pos_min_sync`, e.g., residual left after movement stop due to `U-22-34-2` speed mismatch), `sync.rs:1170-1176` emits `ReconcileEvent::smooth_drift(p.id, (current_mps.x, current_mps.y), (target.x, target.y))` **without** mutating `WorldEntity.spatial`.
   - `VisualPositionReconciler::apply_event(SmoothDrift)` (`reconciler.rs:173-195`) assumes authoritative `entity.spatial` **already moved** to `new_mps` and therefore adds `dx = old_mps - new_mps` to `self.offsets[dw_id]`.
   - Because `entity.spatial` remained at `current_mps`, `visual_mps = current_mps + offset` jumps away from the server (`current_mps + (current_mps - target)`), decays back to `current_mps` over `~310 ms`, and restarts on the next periodic 6-tick `S2C 0x25` packet forever.
2. **Sibling defect (`crates/jx2-world/src/sync.rs:1154-1169`):**
   - For remote entities with `51 <= delta <= 200` and `doing == NpcDoing::None`, `on_npc_pos_min_sync` dispatches `NpcCommand::Walk { target }` (without teleporting `spatial`) **and** pushes `ReconcileEvent::smooth_drift`, kicking the remote entity backwards at walk start.
3. **Anti-recurrence invariant:**
   > **`ReconcileEvent::SmoothDrift(id, old_mps, new_mps)` MUST ONLY be emitted if and only if authoritative `WorldEntity.spatial` was mutated from `old_mps` to `new_mps` in the same operation.**
4. **Repo-wide sweep:** No camera shake subsystem, idle root-motion camera coupling, or any other `ReconcileEvent::smooth_drift` producer exists in `crates/*/src/`.

---

## 3. Legacy Binary Contract (`z_unpacked.exe` & `represent3.dll`)

- **Local `S2C 0x25` (`z_unpacked.exe 0x004e4d9b..0x004e4e9d`):** When `|dx| <= 400`, `|dy| <= 400`, `m_RegionIndex >= 0`, `flag 0x10 == 0`, and `(attr 0xc1 & 8) == 0`, jumps via `0x004e4dfe: je 0x4e4e9d` — skips position update entirely (no snap, no visual offset).
- **Remote `S2C 0x25` (`z_unpacked.exe 0x004e4c3a..0x004e4d96`):** When `51..=200` and `IsDoing(0)`, dispatches `KNpc::SendCommand(2, target)` (`0x004e4d91 -> 0x0049ebd0`) with zero visual offset.
- **Camera focus (`z_unpacked.exe 0x004ddbc0`, `represent3.dll 0x10029d30`), `GetMpsPos` (`0x0050f650`), `OnStand` (`0x004a6010`):** `KScenePlaceC::SetFocusPosition` truncates `(x, y)` to `int`, early-exits when unchanged, clamps, and calls `LookAt`; `OnStand` never mutates coordinates.
