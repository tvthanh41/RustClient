# Evidence: Legacy `+0x391c..+0x391e` Duration Slots, `+0x3914` Command Cooldown, and `11-06-09` Audit Dispositions

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (JX2-VIP-2022 private-server repack; observations are specific to this artifact).
- **Date:** 2026-11-25
- **Confidence:** Observed x86 instructions and complete `.text` (`0x00401000..0x0085f000`) 32-bit offset scans. Downstream feature ownership (`FEAT-13`, `FEAT-14`) is derived from observed callers and existing feature boundaries.
- **Reproduce:**
  - Verify binary: `(Get-Item C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe).Length; Get-FileHash -Algorithm SHA256 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - Disassemble cited VA ranges: `objdump -d -M intel --start-address=<start> --stop-address=<end> C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - Scan `.text` (`raw=0x1000..0x45f000`, `va=0x00401000..0x0085f000`) for little-endian `u32` immediates `0x00003914`, `0x0000391c`, `0x0000391d`, `0x0000391e`.
- **Used by:** [TASK-11-06-09](../tasks/FEAT-11/Task-11-06-09.md), [TASK-11-06-72](../tasks/FEAT-11/Task-11-06-72.md), [TASK-11-06-73](../tasks/FEAT-11/Task-11-06-73.md).

---

## 1. Resolution of AC-7 (`KNpc+0x391c..+0x391e`, `0x004aa380..0x004aa613`)

1. **Complete `.text` offset census (`0x00401000..0x0085f000`):**
   - `0x391c` (2 hits): `0x004a46d1` (reader), `0x004aa5ab` (writer).
   - `0x391d` (3 hits): `0x004a472d` (reader), `0x004a61eb` (reader), `0x004aa5b7` (writer).
   - `0x391e` (2 hits): `0x004a4803` (reader), `0x004aa5c3` (writer).
2. **`0x004aa380..0x004aa613` is `ISkill` 3-phase leap/jump trajectory partitioning, NOT `KNpcRes` clip-to-tick scaling:**
   - `0x004aa38d..0x004aa3ad`: calls `g_SkillManager::GetSkill` (`ecx = 0x00aeb1e0`, `call 0x0046ce80`) with `[npc+0x3418]` (`i16` skill ID) and `[npc+0x341a]` (`i8` skill level) to obtain `ISkill*` (`[ebp-0x10]`).
   - `0x004aa4a9..0x004aa4c1`: computes 2D distance `dist = 0x00422de0(dst_x, dst_y, src_x, src_y)` (`[ebp-0x20]`).
   - `0x004aa4c4..0x004aa51c`: queries three skill parameters through `ISkill` virtual methods:
     - `vtable+0x08(0x10, level, npc)` → `up_frames` (`[ebp-0x08]`),
     - `vtable+0x0c(0x11, level)` → `down_frames` (`[ebp-0x18]`),
     - `vtable+0x0c(0x0e, level)` → `speed` (`[ebp-0x0c]`; returns `0` if `speed == 0` at `0x004aa51f..0x004aa527`).
   - `0x004aa52c..0x004aa594`: compares `dist` against `(up_frames - 5) * speed + (down_frames - 5) * speed`. If `dist <= threshold`, sets `mid_frames = 0` and `up_frames = down_frames = dist / (2 * speed) + 5`; otherwise sets `mid_frames = (dist - threshold) / speed + 1`.
   - `0x004aa597..0x004aa5c6`: writes `[npc+0x391f] = speed`, `[npc+0x391c] = up_frames`, `[npc+0x391d] = mid_frames`, `[npc+0x391e] = down_frames` (each as `u8`).
   - Readers set `KNpc+0x38f4` (`total_frames`) for the three leap-skill doing phases:
     - `0x004a46aa..0x004a46fe`: calls `0x004aa380`, loads `movsx eax, BYTE PTR [npc+0x391c]` into `[npc+0x38f4]`, calls `SetDoing(0xe)` (`Special1`).
     - `0x004a61d0..0x004a6205`: `OnDoing(0xe)` completion tests `[npc+0x391d] > 0`, dispatching to `0x004a4720` (`[npc+0x38f4] = [npc+0x391d]`, `SetDoing(0xf)` `Special2`) or directly to `0x004a4770` (`[npc+0x38f4] = [npc+0x391e]`, `SetDoing(0x10)` `Special3`).
3. **Correction to historical `Task-11-06-04` §1.1 wording:** `0x004aa380` does not read `KNpcRes` action slots. There is no `KNpcRes` frame-to-tick scaling formula at `+0x391c..+0x391e` to reconcile against `action_duration::ticks_from_clip_metadata`. Skill-parameterized leap durations belong strictly to **`FEAT-13` (`TODO(FEAT-13-SKILLS)`)**. Rust's deterministic clip-duration-to-tick table (`action_duration.rs`) remains the documented non-explicit timing policy with no tick-for-tick parity claim against `ISkill` attribute timings.

---

## 2. Resolution of `U-8-1` (`KNpc+0x3914`, `0x004eed00`)

4. **Complete `.text` offset census (`0x00401000..0x0085f000`, exact 6 hits):**
   - `0x0049bf07` and `0x0049c3e8`: entity reset/initialization zeros `DWORD PTR [npc+0x3914] = 0`.
   - `0x0049d228`: writes current world loop rate via `0x00421d50` (`mov eax, [world_singleton+0x36d2d0]`, `0x00421d50..0x00421d6c`).
   - `0x0049ec22` (**the sole reader in the binary**, inside `KNpc::SendCommand` `0x0049ebd0..0x0049ee16`): when `([ebp+0x24] != 0 || cmd == 2)` and `[ebp+0x20] == 0`, computes `m_nLoopRate - [npc+0x3914]`; if `< 2` (`cmp eax, 2; jae 0x49ec32`), returns early without applying the command.
   - `0x0049ee0d` (tail of `KNpc::SendCommand`): writes `m_nLoopRate` to `[npc+0x3914]`.
   - `0x004eed0d` (`0x004eed00..0x004eed16`: `mov [ecx+0x3914], arg1`): invoked on U-8 sleep-bit clear at `0x004e46b5..0x004e46cb` (`0x6d`) and `0x004e4fc9..0x004e4fdf` (`0x25`) with `[world_singleton+0x36d2d0]` (`m_nLoopRate`).
5. **Consequence:** `KNpc+0x3914` is a **2-tick `SendCommand` debounce timestamp**, not a visual or effect-rendering field. `WorldRenderBridge` has no missing consumer; optional 2-tick post-sleep command debounce belongs downstream in **`FEAT-13` (`TODO(FEAT-13-COMBAT)`)**.

---

## 3. Final Disposition of Remaining `11-06-09` Audit Items

6. **`WorldEntity::current_camp` (`KNpc+0xab`):** Already consumed in production by `overhead_color::NameColorPalette::resolve_name_color` (`0x004f9edc`, landed in `TASK-11-06-64`). No open audit gap.
7. **`U-7-1` (stature height table `0x005f3a90..0x005f3b63`):** Documented bounded deviation in [`model-transform-mount-and-override.md`](model-transform-mount-and-override.md#4-recorded-open-items-deferred-beyond-task-11-06-08). `nameplate::build_overhead` consumes `WorldEntity::stature_offset` directly; populating `stature_offset` from `人物类型`/`普通npc资源` heights + `+35` mount bonus is deferred to **`FEAT-15`** UI/HUD polish.
8. **`U-8-2` (`KNpc+0x33dc` part-pass floor `0x004f7055..0x004f70f7`) & `U-8-3` (`KNpc+0x3a18` alternate part-slot selector `0x005f1cc0`):** Both govern equipment/cosmetic part-slot rendering and belong to **`FEAT-14` (`TODO(FEAT-14-EQUIP)`)**.
9. **`WorldEntity::{min_flags, doing_hint}`:** `doing_hint == 1` is consumed by `stall_state` (`TASK-11-06-63`) and `doing_hint == 2` writes `aux_33dc` (`U-8-2`). Remaining raw `min_flags` / hint cases stay preserved diagnostics for **`FEAT-13` (`TODO(FEAT-13-BUFFS)`)** and **`FEAT-14` (`TODO(FEAT-14-EQUIP)`)**.
