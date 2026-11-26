# Evidence: World Tick Loop, Active-Region Iteration, `+0x3918` Double-Tick Guard, and `+0x38e0` Lifetime Census

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (JX2-VIP-2022 private-server repack; observations are specific to this artifact).
- **Date:** 2026-11-26
- **Confidence:** Observed x86 disassembly and complete `.text` (`0x00401000..0x0085f000`) 32-bit immediate scans.
- **Reproduce:**
  - Verify binary: `(Get-Item C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe).Length; (Get-FileHash -Algorithm SHA256 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe).Hash.ToLower()`
  - Disassemble cited VAs: `objdump -d -M intel --start-address=<start> --stop-address=<end> C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - Scan `.text` (`raw 0x1000..0x45f000`, `va 0x00401000..0x0085f000`) for little-endian `u32` immediates `0x00003918`, `0x000038e0`, `0x0036d2d0`, and `E8 rel32` callers of `0x0049c690`.
- **Used by:** [TASK-11-07](../tasks/FEAT-11/Task-11-07.md), [TASK-11-07-01](../tasks/FEAT-11/Task-11-07-01.md), [TASK-11-07-02](../tasks/FEAT-11/Task-11-07-02.md), [TASK-11-07-03](../tasks/FEAT-11/Task-11-07-03.md).

---

## 1. Main Tick Loop & `m_nLoopRate` (`+0x36d2d0`)

1. **`KSubWorldSet::MainLoop` (`VA 0x004f18f0..0x004f1ae7`; supersedes legacy mis-citation `0x004f1900`):**
   - Reads `[world+0x36d2d0]` (`m_nLoopRate`) at `0x004f1971` and `0x004f19be` (`div 0x12` = 18 TPS periodic check at `0x004f19c6..0x004f19cf`).
   - Calls `KSubWorld::Activate` (`0x00553640`) at `0x004f19fa`.
2. **Tick counter increment (`VA 0x0041d058..0x0041d071`):**
   - Caller invokes `0x004f18f0` at `0x0041d058`, then increments `[world+0x36d2d0]` by `1` at `0x0041d065..0x0041d071`.
   - Rust `WorldSimulation.loop_rate` starts at `0` and pre-increments to `1` before calling `WorldState::step_single_tick(self.loop_rate)` so fresh entities (`last_active_tick: None`) are never skipped on tick `1`.

## 2. Active-Region & Entity Traversal

3. **`KSubWorld::Activate` (`VA 0x00553640..0x005536f6`; supersedes legacy mis-citation `0x0052bf70`):**
   - Loops `i = 0..[subworld+0x30]` (`0x0055368f..0x005536ec`), checks region active state via `0x0048e8a0` (`0x005536bb`), and invokes `KRegion::Activate` (`0x005addb0`) at `0x005536da` in slot order.
4. **`KRegion::Activate` (`VA 0x005addb0..0x005adee0`; supersedes legacy mis-citation `0x005af0f0`):**
   - Walks the region's entity lists (`+0x08` at `0x005addd6..0x005ade2a` and `+0x20` at `0x005ade6d..0x005adec1`), saving the next node (`0x00421e00`) before calling `KNpc::Activate` (`0x0049c690`) at `0x005ade1f` and `0x005adeb6` so cross-region movement during activation does not corrupt list traversal.
   - Complete `E8` caller census of `0x0049c690`: `0x005ade1f`, `0x005adeb6` (both inside `KRegion::Activate`), and `0x006132df`.

## 3. Double-Tick Guard (`KNpc+0x3918` in `KNpc::Activate` `0x0049c690`)

5. **Entry check (`VA 0x0049c6a5..0x0049c6b6`):**
   - Loads `edx = [npc+0x3918]`, compares `cmp edx, [world+0x36d2d0]`; if equal, jumps directly to epilogue `0x0049d050` (skip).
6. **Pre-movement stamp (`VA 0x0049c705..0x0049c71a`):**
   - Writes `[npc+0x3918] = [world+0x36d2d0]` **before** any movement or FSM dispatch. Consequently, an entity moving from an earlier active region slot into a later active region slot during the same tick is stamped first and skipped when the later slot is visited.
7. **Initialization (`VA 0x0049c41c`):** resets `[npc+0x3918]`.

## 4. `KNpc+0x38e0` (`WorldEntity::duration_ticks`) Census

8. **Complete `.text` census for `0x000038e0` (exact 6 hits):**
   - `KNpc` range: `0x0049c1b1` (init `mov DWORD PTR [eax+0x38e0], 0xffffffff`), `0x004e5629` and `0x004e5b3c` (sync writes, each followed by `0x0049d060` stamping `[npc+0x3910] = m_nLoopRate`).
   - Unrelated renderer class: `0x0065d2b9`, `0x0065d328`, `0x0065db6d` (`[esi+ecx*4+0x38e0]`).
   - **Consequence:** `KNpc::Activate` (`0x0049c690`) has **no** client-side expiry reader for `+0x38e0`. Server `0x29` (`S2C_NpcRemoveSync`) remains the authoritative despawner; `WorldState::step_single_tick` must NOT locally despawn entities from `duration_ticks`.
