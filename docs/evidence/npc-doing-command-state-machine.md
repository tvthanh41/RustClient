# Evidence: `NpcDoing` 5..=12, `SendCommand` 8..=11, `CanChangeDoing`, and `0x24` Initial Command Dispatch

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Date:** 2026-11-25
- **Confidence:** observed (all VAs, jump tables, and instructions directly disassembled via `objdump -d` / `objdump -s`)
- **Reproduce:**
  - `objdump -d --start-address=0x0049ee20 --stop-address=0x0049ee7a <z_unpacked.exe>` (`CanChangeDoing`)
  - `objdump -d --start-address=0x004a3e50 --stop-address=0x004a40f0 <z_unpacked.exe>` (`Cast`, `Corpse`, `Hurt`, `Knockdown`, `GetUp`)
  - `objdump -d --start-address=0x004a56e0 --stop-address=0x004a5720 <z_unpacked.exe>` (`Hurt2`)
  - `objdump -s --start-address=0x008733f8 --stop-address=0x0087346c <z_unpacked.exe>` (`OnDoing` table)
  - `objdump -d --start-address=0x004a6b60 --stop-address=0x004a6cee <z_unpacked.exe>` (`OnDoing(5/6/9/10/11/12)`)
  - `objdump -s --start-address=0x004a2574 --stop-address=0x004a25e8 <z_unpacked.exe>` (`KNpc::Paint` jump table)
  - `objdump -d --start-address=0x004e3662 --stop-address=0x004e36fc <z_unpacked.exe>` (`0x24` initial command dispatch)
- **Used by:** `TASK-11-06-29`, `TASK-11-06-76`, `TASK-11-06-77`

---

## 1. `NpcDoing` `5..=12` State & Handler Matrix

| `m_Doing` | Canonical Name | Entry Handler VA | `[+0x38f4]` (`total_frames`) | `OnDoing` Table Entry (`0x008733f8`) | `KNpc::Paint` Table Entry (`0x004a2574`) -> Action (`-0x88(%ebp)`) |
| :---: | :--- | :---: | :--- | :---: | :--- |
| `5` | `Death` | `0x004a2a60` (`cmd 8`) | `0x36` (54) | `0x004a6b80` (`IsDoing(5)` at `0x004a6c62..0x004a6c70` skips `OnStand`, holds state) | `0x004a151b` -> `0xa` (`死亡`) |
| `6` | `Corpse` | `0x004a3f30` (`cmd 9`) | `IsPlayer() ? (subworld_time + [+0x3908]) : 0` (`0x004a3f48..0x004a3f8e`) | `0x004a6ca0` (waits for `0x004a08e0` `[+0x38f4] < subworld_time`) | `0x004a153d` -> `0xa` (`死亡`, progress `1.0f`) |
| `7` | `Attack` | `0x004a3d00` (`cmd 3/0x19`) | skill/clip | `0x004a6780` | `0x004a1827` -> `0xc` (`攻击1`) |
| `8` | `Cast` | `0x004a3e50` (`KSkill::Cast` `0x51a7b0` + `SetDoing(8)`) | preserved from `Attack` | `0x004a6780` | `0x004a1827` -> `0xc` (`攻击1`) |
| `9` | `Hurt` | `0x004a3ff0` (`cmd 10`) | full 32-bit `[+0x33a8]` (`param_y`, `0x004a400b..0x004a4011`) | `0x004a6b80` (falls through to `0x004a25f0` `OnStand`) | `0x004a2058` -> `0x5` (`被击`) |
| `10` | `Knockdown` | `0x004a4040` (`cmd 11`) | `0x36` (54, `0x004a4058`) | `0x004a6b80` (`[+0x33a0] == 0xb` at `0x004a6c75` calls `0x004a40b0`) | `0x004a207a` -> `0x9` (`击倒`) |
| `11` | `GetUp` | `0x004a40b0` (from `OnDoing(10)`) | `0x1b` (27, `0x004a40ba`) | `0x004a6b60` (`0x004a08b0` -> `0x004a25f0`) | `0x004a209c` -> `0xb` (`爬起`) |
| `12` | `Hurt2` | `0x004a56e0` | `(i16)[+0x3902]` (`0x004a56ea..0x004a56f4`) | `0x004a6b60` (`0x004a08b0` -> `0x004a25f0`) | `0x004a20be` -> `0x5` (`被击`) |

---

## 2. `CanChangeDoing` Priority Prefix (`VA 0x0049ee3f..0x0049ee75`)

1. `0x0049ee3f..0x0049ee4c`: if `m_Doing == 5` (`[this+0xfc] == 5`) and `cmd != 9` (`[ebp+8] != 9`), jump to `0x0049ee5d` and return `0`.
2. `0x0049ee4e..0x0049ee5d`: if `m_Doing == 6` (`[this+0xfc] == 6`), return `0` unconditionally.
3. `0x0049ee64..0x0049ee75`: if `cmd == 8` or `cmd == 9`, return `1` unconditionally from any non-`5`/non-`6` state.

---

## 3. `0x24` `S2C_NpcNormalSync` Initial Command Dispatch (`VA 0x004e3662..0x004e36f7`)

1. `0x004e3665..0x004e3671`: reads `state_byte` (`[pkt+0x3c]`), looks up `cmd = INITIAL_DOING_TABLE[state_byte]` at `0x00875200`; returns early if `0`.
2. `0x004e36ec..0x004e36f7`: for `cmd != 3`, pushes `[pkt+0x43]`, `[pkt+0x47]`, `[pkt+0x4b]` and `cmd`, then calls `KNpc::SendCommand` (`0x0049ebd0`).
3. For `state_byte == 6`, `INITIAL_DOING_TABLE[6] == 9` (`Corpse`), so `0x24` routes through `SendCommand(9)` -> `0x004a3f30`, which sets `[+0x38f4] = 0` for non-players (`0x004a3f87`), identical to `0x26` command `0x09`.
4. Note: `0x004a3f51..0x004a3f7f` computes a subworld-clock revive timestamp (`subworld_time + [+0x3908]`) for `IsPlayer() != 0`; client revive-timestamp clock modeling remains deferred (non-player `0`-frame parity applies to both `0x24` and `0x26`).
