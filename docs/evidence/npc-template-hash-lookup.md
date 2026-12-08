# Evidence: NPC Template 32-bit `g_FileName2Id` Hash Lookup (`S2C 0x24` + `\settings\npcs.txt`)

- **Binary / Artifacts:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - `D:\Games\Volam\Client-2021-Offline-Original\data\shiina.pak` (`\settings\npcs.txt`)
  - `D:\Games\Volam\Client-2021-Offline-Original\logs\jx2-client.log`
- **Date:** 2026-12-08
- **Confidence:** `observed` (x86 disassembly of `z_unpacked.exe`, live PAK `\settings\npcs.txt` hash cross-verification against live `jx2-client.log`)
- **Reproduce:**
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x004e3050 --stop-address=0x004e31e0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x005b2e70 --stop-address=0x005b3100 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x00405e40 --stop-address=0x00405f4a C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
- **Used by:** [TASK-22-27](../tasks/FEAT-22/Task-22-27.md)

---

## 1. Wire Field & Lookup Key (`z_unpacked.exe`)

| Anchor VA | Function | Behavior |
| :--- | :--- | :--- |
| `0x004e3050..0x004e31e0` | `KProtocolProcess::S2C_NpcSyncAll` (`S2C 0x24`) | Reads 32-bit `npc_setting_idx` at packet offset `+0x13` (`0x004e3069`) and looks it up in the global `KNpcTemplate` map (`0x00b80708`) via `0x004ae560` as a **full 32-bit key**, NOT a 16-bit row index. |
| `0x005b2e70..0x005b3b10` | `KNpcTemplate::Init` | Iterates rows of `\settings\npcs.txt`, computes `key = g_FileName2Id(col1_name_bytes, 0)` (`0x005b3016`), and inserts the template into `0x00b80708` keyed by that 32-bit hash. |
| `0x00405e40..0x00405f4a` | `g_FileName2Id` (`hash_bytes`) | Kingsoft 32-bit lowercase rolling hash: returns `0` if null or `bytes[0] == 0` (`0x00405e59..0x00405e6b`); lowercases ASCII `A..=Z` via `strlwr` (`0x00405ee3`) without slash rewriting or leading `\`; sign-extends each byte via `movsx edx, BYTE PTR [ecx]` (`0x00405ef8`/`0x00405f0b`, **signed `i8`**, critical for TCVN3 bytes `>= 0x80`); accumulates `id = ((id + i * (b as i8 as i32 as u32)) % 0x8000000b) * 0xffffffef` (`i = 1..`); finishes with `id ^ 0x12345678` (`0x00405f34`). |

---

## 2. Live Verification Against `shiina.pak:\settings\npcs.txt` and `jx2-client.log`

In `crates/jx2-world/src/world.rs:318` (`spawn_from_setting_idx_with_kind`), Rust wrongly unpacks `let template_id = (setting_idx >> 16) as u16;` and queries `NpcTemplateTable` by 1-based row number. Every live server NPC fails lookup and spawns as a provisional entity with `npc_res_type = ""`:

| `jx2-client.log` `WARN` `template_id` (`setting_idx >> 16`) | Exact `g_FileName2Id(col1_raw_bytes)` | Upper 16 Bits | Matched Row in `shiina.pak:\settings\npcs.txt` (TCVN3 → UTF-8) |
| :---: | :---: | :---: | :--- |
| `22755` | `0x58e37c65` | `0x58e3` (`22755`) | `Cái Bang chưởng môn` |
| `62361` | `0xf399f100` | `0xf399` (`62361`) | `Cái Bang phó chưởng môn` |
| `24972` | `0x618cdd24` | `0x618c` (`24972`) | `Chưởng dược Tây Nam` |

Note: `NpcTemplateTable` must index by full 32-bit `g_FileName2Id(raw_col0_bytes)` (first-wins on duplicate name), and `WorldState::spawn_from_setting_idx_with_kind` must query by full 32-bit `setting_idx` first (retaining `(setting_idx >> 16) as u16` row-index fallback only when `setting_idx` is not found in the 32-bit hash map, preserving compatibility with synthetic unit tests).
