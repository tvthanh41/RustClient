# Evidence: Skill Cooldown Clock-Sweep Primitive (`KRUShadowClock`) & Timing Parity

- **Binaries:**
  - `z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (JX2-VIP-2022 repack)
  - `represent3.dll` — `1,379,840` bytes — SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`
- **Date:** 2026-12-10
- **Confidence:** `observed` (`z_unpacked.exe` + `represent3.dll` disassembly, Rust workspace audit)
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  $dll = "D:\Games\Volam\Client-2021-Offline-Original\represent3.dll"
  objdump -d -M intel --start-address=0x004667a0 --stop-address=0x00466fb8 $exe
  objdump -d -M intel --start-address=0x0051a360 --stop-address=0x0051a505 $exe
  objdump -d -M intel --start-address=0x004a3b30 --stop-address=0x004a3ec0 $exe
  objdump -d -M intel --start-address=0x00509e80 --stop-address=0x00509f20 $exe
  objdump -d -M intel --start-address=0x1002785a --stop-address=0x100278b0 $dll
  objdump -d -M intel --start-address=0x10024040 --stop-address=0x100246f0 $dll
  ```
- **Used by:** [TASK-22-55A](../tasks/FEAT-22/Task-22-55A.md), [TASK-22-55B](../tasks/FEAT-22/Task-22-55B.md), [TASK-22-55C](../tasks/FEAT-22/Task-22-55C.md)

---

## 1. Unified 5-Surface Skill Icon & Cooldown Call Chain (`z_unpacked.exe`)

All 5 skill UI surfaces route through `KWndObjectBox::PaintWindow` (`0x00692f90`) -> `g_pCoreShell->DrawGameObj` (`0x0040adb0` -> `0x004efbd0`) -> `KSkillResManager::DrawSkillIcon` (`0x004667a0`), which has exactly 3 callers in `.text`: `0x004effd2` (dragged skill), `0x004f010a` (`KUiQuickBar`), and `0x004f0131` (`KUiSkillBar`, `KUiFightSkill` F5, `KUiSelectSkillLevel`; `KUiSkillTree` calls `DrawGameObj` at `0x007041b2`).

---

## 2. `KSkillResManager::DrawSkillIcon` (`0x004667a0..0x00466fb8`)

1. Draws icon sprite (`\uimage\技能图标\%s`); if unlearned (`0x00422060 == 0`) and `(flags & 0x20000) == 0`, dims with `0xff808080` (`0x0046695d`).
2. If learned (`0x00466a11..0x00466ad5`):
   - Builds 32-byte `KRUShadowClock` primitive (`(x, y, 0)` .. `(x + w, y + h, 0)`, `color = 0x80000000` ARGB = `[0, 0, 0, 128]` 50% black at `0x00466a80`, `progress = GetSkillCooldownProgress(skill_id)` at `0x00466a9a`).
   - Calls `g_pRepresent->DrawPrimitives(1, &prim, 9, 1)` (`vtable+0x50` at `0x00466ad5`).
3. Ready flash (`0x00466b02..0x00466fa0`): plays `\image\effect\sfx\其他\技能完毕.3e` (`0x00865224`) once when `progress < 1.0 -> >= 1.0`.

---

## 3. `KSkillList::GetSkillCooldownProgress` (`0x0051a360..0x0051a505`)

- Reads `end_tick = map_280[skill_id]`, `start_tick = map_260[skill_id]`.
- Iterates `[SkillCDShare]` mutex links (`g_SkillManager::GetMutexSkill` `0x0046eab0`): if `map_280[linked_id] > end_tick`, adopts **both** `end_tick = map_280[linked_id]` and `start_tick = map_260[linked_id]`.
- Computes elapsed progress against `now = m_nLoopRate`:
  - If `end_tick > now && now >= start_tick`: `(float)(now - start_tick) / (float)(end_tick - start_tick)` in `[0.0, 1.0)`.
  - Otherwise (`end_tick == 0` or `end_tick <= now` or `now < start_tick`): **`1.0f`**.

---

## 4. Exact Clock-Sweep Geometry (`represent3.dll 0x10024040..0x100246ee`)

For rect `(x1, y1)..(x2, y2)`, `color = 0x80000000`, elapsed `progress`:
1. If `progress >= 1.0`, return without drawing. Clamp `p = progress.max(0.0)`.
2. Six base vertices `pts[0..6]`:
   - `pts[0]` = Center `((x1+x2)*0.5, (y1+y2)*0.5)`
   - `pts[1]` = Top-Mid `((x1+x2)*0.5, y1)` (12 o'clock)
   - `pts[2]` = Top-Left `(x1, y1)`
   - `pts[3]` = Bottom-Left `(x1, y2)`
   - `pts[4]` = Bottom-Right `(x2, y2)`
   - `pts[5]` = Top-Right `(x2, y1)`
3. Four edge midpoints `mid[0..4]`: Top-Mid, Right-Mid `(x2, cy)`, Bottom-Mid `(cx, y2)`, Left-Mid `(x1, cy)`.
4. `n_base = ceil(5.5 - 4.0 * p) as usize` (`6, 5, 4, 3, 2` as `p: 0 -> 1`); `edge_idx = ((4.0 * p + 0.5) as i32) % 4`; `theta = p * 2.0 * PI`; `half_w = (x2 - x1) * 0.5`; `half_h = (y2 - y1) * 0.5`.
   - `edge_idx == 0` (Top): `mid[0] + (tan(theta) * half_h, 0)`
   - `edge_idx == 1` (Right): `mid[1] + (0, -tan(PI/2 - theta) * half_w)`
   - `edge_idx == 2` (Bottom): `mid[2] - (tan(theta) * half_h, 0)`
   - `edge_idx == 3` (Left): `mid[3] + (0, tan(PI/2 - theta) * half_w)`
   (Note: `edge_idx` switches at `p = 0.125, 0.375, 0.625, 0.875`, keeping `tan` arguments strictly within `[-PI/4, +PI/4]`.)
5. Emits `D3DPT_TRIANGLEFAN` (`0x100246d9`) with `n_base + 1` vertices `[pts[0], pts[1], ..., pts[n_base - 1], sweep_pt]` (`1..=5` triangles), starting fully dark at 12 o'clock and sweeping clockwise (`12 -> 3 -> 6 -> 9 -> 12`) to uncover the bright icon.

---

## 5. Cooldown Trigger & Reset Callers (`0x0051a7b0`, `0x0051adc0`)

- `KNpc::DoAttack` (`0x004a3b6c` types `0x11`/`0x14` -> `action_offset = 0`; `0x004a3bac` ordinary active -> `total_frames`).
- **`KNpc::DoCast` (`0x004a3e71..0x004a3e96`, at release frame):** passes **`action_offset = 0`** (`start = now`, `end = now + delay`).
- **`S2C 0x34` tag `0x63` (`0x00509ea9` -> `0x0051adc0` `ClearCooldownRange`):** `i16 bitmask` clears cooldowns for skill-type ranges (`bit 0` -> `0..=7`, `bit 1` -> `8..=13`, `bit 2` -> `16, 17, 19`, `bit 3` -> `18`). `S2C 0x34` tag `0x62` (`0x00509e88`) sets `attr 0x16f`.

---

## 6. RustClient Defects & Unknowns

1. **4 of 5 skill UIs draw zero cooldown overlay** (`KUiSkillBar`, `KUiFightSkill` F5, `KUiSkillTree`, `KUiSelectSkillLevel` in `crates/jx2-screens/src/host/skill_screen.rs`); `KUiQuickBar` only draws a vertical rectangle (`QuickBarHudModel::build_cooldown_quads`, `tint [0,0,0,160]`, `viewport_rect` scissor).
2. **`DrawList` / `UiRenderer` (`crates/jx2-ui/src/render/`)** lack a radial clock-sweep item; `GameSession` only exposes cooldowns via `quickbar_page_views`.
3. **`WorldState::step_entity_fsm` (`crates/jx2-world/src/world.rs:1718-1725`)** passes `action_offset = cast.release_frame` at `Attack -> Cast` release instead of `0`, double-counting windup and giving `0`-cooldown normal attacks (`ID=1,2`) a false 17-tick cooldown.
4. **`CombatCooldowns` (`crates/jx2-combat/src/cooldown.rs:135-186`)** selects the first positive linked skill rather than max `cooldown_deadline`, and computes `remaining / duration` rather than `(now - start) / (end - start)`. Type-25 immediate skills (`trigger_quickbar_slot`), `S2C 0x26 cmd=0x19` (`apply_attack_cast_state`), and `S2C 0x34` tag `0x63` omit cooldown updates.
5. **`U-CD-1`:** Equipment-driven %/flat cooldown reductions (`attr 0x14d..0x152`, `attr 0x16f`, tracked in `crates/jx2-combat/src/cooldown.rs:96`) and 2D `.3e` ready-flash playback (`\image\effect\sfx\其他\技能完毕.3e`) are orthogonal follow-ups.

---

## Addendum (2026-12-10): `S2C 0x34` Tag `0x63` Filters on `Style1`, Not `Type`

- **Correction to §5:** `ClearCooldownRange` (`z_unpacked.exe 0x0051adc0`, called from `S2C 0x34` tag `0x63` at `0x00509ea9..0x00509f56`) queries `KSkill::vtable+0x4(6)` (`0x0051ae3c..0x0051ae49`), which filters on `[this + 0x1c]` (`"Style1"`, parsed via `GetInteger(..., "Style1", 0, &[this + 0x1c])` at `0x0059ad7a..0x0059ad99`), **not** `[this + 0x14]` (`"Type"`).
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  objdump -d -M intel --start-address=0x0051adc0 --stop-address=0x0051aed2 $exe
  objdump -d -M intel --start-address=0x0059ad60 --stop-address=0x0059ad9b $exe
  ```
- **Bitmask ranges (on `Style1`):** `bit 0` -> `0..=7`, `bit 1` -> `8..=13`, `bit 2` -> `16, 17, 19`, `bit 3` -> `18`. Missing/empty `Style1` defaults to `0`.
