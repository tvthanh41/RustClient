# Evidence: NPC & Player Animation Loop Flags, Start Progress & Clamp Contract

- **Binaries:**
  - `z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (JX2-VIP-2022 repack)
  - `represent3.dll` — `1,379,840` bytes — SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`
- **Date:** 2026-12-10
- **Confidence:** `observed` (`z_unpacked.exe` + `represent3.dll` disassembly, PAK `基本动作表.txt` inspection, Rust workspace audit)
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  $dll = "D:\Games\Volam\Client-2021-Offline-Original\represent3.dll"
  objdump -d -M intel --start-address=0x004a0e00 --stop-address=0x004a0ef0 $exe
  objdump -d -M intel --start-address=0x004a151b --stop-address=0x004a1567 $exe
  objdump -d -M intel --start-address=0x004a21c0 --stop-address=0x004a23a8 $exe
  objdump -d -M intel --start-address=0x005f2540 --stop-address=0x005f2980 $exe
  objdump -d -M intel --start-address=0x10024ef0 --stop-address=0x10024f78 $dll
  objdump -d -M intel --start-address=0x1001ccdb --stop-address=0x1001cdc0 $dll
  objdump -d -M intel --start-address=0x10035de0 --stop-address=0x10035e3d $dll
  objdump -d -M intel --start-address=0x10010620 --stop-address=0x100106e6 $dll
  ```
- **Used by:** [TASK-22-52A](../tasks/FEAT-22/Task-22-52A.md), [TASK-22-52B](../tasks/FEAT-22/Task-22-52B.md)

---

## 1. `KNpc::Paint` / `SyncDoingToRes` (`0x004a0e00..0x004a2571`)

`KNpc::Paint` (`0x004a0e00`) is invoked on `m_Doing` state transitions (`DoStand` `0x004a2636`, `DoDeath` `0x004a2e9d`, `DoAttack` `0x004a3dc8`, `DoCast` `0x004a3eec`, `DoCorpse` `0x004a3fd6`, `DoHurt` `0x004a4031`, `DoKnockdown` `0x004a409e`, `DoGetUp` `0x004a40de`). Neither `shiina.pak:\settings\npcres\基本动作表.txt` (382 B) nor `settings.pak:\settings\npcres\基本动作表.txt` (223 B) contains a loop column; looping and start progress are 100% code-driven.

### 1.1 Prologue Defaults & Exhaustive Write Census
- Prologue (`0x004a0e4a..0x004a0e6f`) initializes:
  - `[ebp-0x84]` (`f32 speed_scale`) = `1.0f` (`0x004a0e4a`)
  - `[ebp-0x8c]` (`f32 start_progress`) = `0.0f` (`0x004a0e52: fldz`)
  - `[ebp-0x88]` (`i32 action_id`) = `0xf` (`0x004a0e61`)
  - `[ebp-0x7d]` (`u8 bLoop`) = **`0` (`false` — play-once is the default)** (`0x004a0e6b: mov BYTE PTR [ebp-0x7d], 0x0`)
- Every write to `[ebp-0x7d]` (`bLoop`) across `0x004a0e00..0x004a2571`:
  - `0x004a0e6b`: `0x00` (prologue default — applies to `Death`, `Corpse`, `Hurt`, `Hurt2`, `Knockdown`, `GetUp`, non-channeled `Attack`/`Cast`, `Block`, `Dodge`, `Special*`)
  - `0x004a0ee1`: `0x01` (`m_Doing == 0` Stand)
  - `0x004a1146`: `0x01` (`m_Doing == 21` Stall -> Stand)
  - `0x004a1225`: `0x01` (`m_Doing == 1` Walk/Run -> `action_id = flag_0x100 ? 4 : 3`)
  - `0x004a1e33`, `0x004a1e43`: `0x01` (channeled multi-phase skill named-clip loop in `m_Doing == 7|8`)
  - `0x004a2150`: `0x01` (`m_Doing == 25` Ride -> Stand)
  - `0x004a225d`: `0x01` (shared `bFallbackToStand` block `0x004a21dc..0x004a2260`, setting `action_id` to `0`/`1`/`2`)
- Every write to `[ebp-0x8c]` (`start_progress`) across `0x004a0e00..0x004a2571`:
  - `0x004a0e54`: `0.0f` (prologue default)
  - `0x004a155a..0x004a155c`: **`1.0f` (`fld1`) — ONLY in `m_Doing == 6` (`Corpse`)**

### 1.2 `Death` vs `Corpse` & Complete 15-Action Partition

| `m_Doing` / `LogicalAction` | Legacy `action_id` | `bLoop` | `start_progress` | Legacy VA |
| :--- | :---: | :---: | :---: | :--- |
| `FightStand`, `GuardStand`, `NormalStand`, `Walk`, `Run` | `0..=4` | `true` (`1`) | `0.0f` | `0x004a0ee1`, `0x004a1225`, `0x004a225d` |
| `Hurt`, `Block`, `Dodge`, `Knockback`, `Knockdown` | `5..=9` | `false` (`0`) | `0.0f` | `0x004a0e6b` (default) |
| `m_Doing == 5` (`Death`) | `0xa` (`死亡`) | `false` (`0`) | `0.0f` | `0x004a151b..0x004a1538` |
| `m_Doing == 6` (`Corpse`) | `0xa` (`死亡`) | `false` (`0`) | **`1.0f`** | `0x004a153d..0x004a1562` |
| `GetUp`, `Attack1`, `Attack2`, `CritAttack` | `0xb..=0xe` | `false` (`0`) | `0.0f` | `0x004a0e6b` (default) |

`KNpc::OnDoing(5)` (`0x004a6b80..0x004a6c93`) skips `OnStand` (`0x004a6c62..0x004a6c70`) and holds `Death` until the server sends `cmd 9` (`DoCorpse` `0x004a3f30` -> `SetDoing(6)` + `0x004a0e00`) or `S2C 0x29` removal.

---

## 2. `KNpcRes::SetAction` (`0x005f2540`) & `represent3.dll` Playback Contract

1. `0x004fb330` forwards `(action_id, bLoop, start_progress, speed_adjust)` to `KNpcRes::SetAction` (`0x005f2540`), which propagates the exact same `bLoop` and `start_progress` to all peer model slots `[this+0x618..=0x61c]` (head/body/leg/mount) and weapon slots `[this+0xd8]` / `[this+0x9c]` via `IModel::PlayAnimation` (`vtable+0x1c` at `0x005f288c`, `0x005f2904`, `0x005f2977`).
2. `KRUModel::PlayAnimation(name, start_progress, bLoop)` (`represent3.dll 0x10024ef0..0x10024f75`) stores `m_fStartProgress` (`+0x58`), `m_bLoop` (`+0x60`), and `m_fCurProgress` (`+0xd0`).
3. Pose advance (`0x1001ccdb..0x1001cdbd`) computes `duration = clip->GetDuration(m_bLoop)` (`0x10035de0`: `(num_frames - 1) * interval` when `!bLoop`). When `elapsed >= duration && !m_bLoop`, `KAniClip::Update` (`0x10010620..0x100106e3`) clamps `frame_a = frame_b = num_frames - 1` and `t = 1.0f`, holding the final corpse frame indefinitely.

---

## 3. RustClient Root Causes & Anti-Recurrence Pitfalls

1. **All world visual paths leave `is_looping == true`:**
   - `Model3D::new` (`crates/jx2-render/src/model.rs:153`) and `PaperdollCharacter::new` (`model.rs:497`) default `is_looping: true`; zero code sites in `crates/` set `is_looping = false`.
   - `WorldRenderBridge::reconcile_active_entities` (`crates/jx2-world/src/render_bridge.rs:314-399`), `assemble_validated_model` / `attach_optional_parts` (`crates/jx2-world/src/visual_resources.rs:698-702, 910-915, 962-968`), and `build_player_visual` (`crates/jx2-world/src/player_visual.rs:305-405`) never set `is_looping` from `LogicalAction::is_looping()`. Additionally, `NormalNpc` fast path (`render_bridge.rs:321`) ignores animated `weapons: _`.
   - `Model3D::update` (`model.rs:233-240`), `evaluate_pose` (`model.rs:266-278`), and `evaluate_morph_positions` (`model.rs:377-390`) already implement final-frame clamping when `!self.is_looping`, but `is_looping == true` forces `elapsed_ms %= total_dur` indefinitely.
2. **`Corpse` does not snap to the final frame:**
   - `NpcDoing::Death` and `NpcDoing::Corpse` both map to `LogicalAction::Death` (`crates/jx2-world/src/fsm.rs:133`). Fresh `Corpse` spawns (`S2C 0x24 state_byte == 6`) and `Death -> Corpse` transitions (`S2C 0x26 cmd 9`) start at `elapsed_ms = 0.0` instead of `start_progress = 1.0f`.
3. **Network sync & FSM cleared:** `S2C 0x25`, `0x6d`, `0x27`, `0x26`, `0x2a`, and `WorldState::step_entity_fsm` do NOT re-trigger `Death` or reset `elapsed_ms`.
4. **Anti-recurrence invariants:**
   - **Sticky `is_finished` on fallback clips:** When a one-shot action falls back to `"站立01"` (e.g. `Hurt` on the `340/790` NPCs lacking `"被击01"` per [npc-actions-weapons-mounts-audit.md](npc-actions-weapons-mounts-audit.md) §2.2) and completes (`is_finished = true`), transitioning back to `Stand` (`"站立01"`) skips `set_clip` because the clip name is unchanged. Enabling looping (`set_looping(true)`) MUST reset `is_finished = false` so the NPC does not freeze permanently.
   - **Shared clip names across distinct one-shot actions:** `基本动作表.txt` maps both `Knockdown` and `Death` to `"被击03"` and both `Attack2` and `CritAttack` to `"攻击01"`. Transitioning into a new non-looping action on the `NormalNpc` fast path must restart from frame `0` (via `set_clip`), or snap to end if `NpcDoing::Corpse`.
   - **`PaperdollCharacter::update` unbounded `elapsed_ms`:** `PaperdollCharacter::update` (`model.rs:529-558`) overwrites `part.elapsed_ms = self.elapsed_ms`; when `!self.is_looping`, `self.elapsed_ms` must clamp to `current_clip_duration_ms()` and propagate `part.set_looping(self.is_looping)`.

---

## 4. Unknowns

- **`U-ANIM-1`:** Channeled multi-phase player skill loops (`z_unpacked.exe 0x004a1e33`/`0x004a1e43`) set `bLoop = 1` on named skill clips while channeling; deferred to channeled-skill presentation follow-ups (outside `TASK-22-52A` / `TASK-22-52B`).
