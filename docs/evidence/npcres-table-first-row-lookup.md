# Evidence: NpcRes Table First-Row-Wins Lookup (`KNameList` & Row-Indexed Normal NPC Tables)

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (JX2-VIP-2022 private-server repack; observations are specific to this artifact).
- **Shipped Settings Fixture:** `D:\Games\Volam\Client-2021-Offline-Original\data\{settings_c.pak, settings.pak}` — `\settings\npcres\普通npc资源信息.txt`.
- **Date:** 2026-11-25
- **Confidence:** Observed x86 instructions in `z_unpacked.exe` and observed rows decoded from `\settings\npcres\普通npc资源信息.txt`.
- **Reproduce:**
  - Verify binary: `(Get-Item C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe).Length; Get-FileHash -Algorithm SHA256 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - Disassemble `g_NpcResList` init: `objdump -d -M intel --start-address=0x0047ba40 --stop-address=0x0047bb53 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - Disassemble `KNameList::Init` and `KNameList::FindString`: `objdump -d -M intel --start-address=0x0051f100 --stop-address=0x0051f2f5 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - Disassemble `人物类型.txt`, `普通npc资源.txt`, and `普通npc资源信息.txt` loaders: `objdump -d -M intel --start-address=0x0047c000 --stop-address=0x0047c91a C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - Disassemble `SetNpcResByName` and resource entry lookup: `objdump -d -M intel --start-address=0x005efee0 --stop-address=0x005eff61 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` and `objdump -d -M intel --start-address=0x0047bd80 --stop-address=0x0047bf74 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
- **Used by:** [TASK-11-06-71](../tasks/FEAT-11/Task-11-06-71.md), [TASK-11-06-68](../tasks/FEAT-11/Task-11-06-68.md).

---

## 1. Sequential `KNameList` Loading and First-Match Linear Scan (`0x0051f100..0x0051f2f4`)

1. **`KNameList::Init(const char* tab_path)` (`0x0051f100..0x0051f283`):**
   - Opens the tab file, computes `count = row_count - 1` (`0x0051f1ab..0x0051f1b3`, stored at `[this+0x4]`), allocates a contiguous `count * 0x20` byte array (`0x0051f1e2..0x0051f205`, stored at `[this+0x0]`), and reads column `1` of 1-based row `i + 2` into slot `i` (`0x0051f224..0x0051f258`) for `i = 0 .. count - 1`.
   - Duplicate names in later rows are NOT deduplicated and do NOT overwrite earlier slots.
2. **`KNameList::FindString(const char* name)` (`0x0051f290..0x0051f2f4`):**
   - Returns `-1` on `NULL` or empty string (`0x0051f299..0x0051f2ac`).
   - Loops `i = 0 .. [this+0x4] - 1` (`0x0051f2ae..0x0051f2c9`), calls `strcmp(name, [this+0x0] + i * 0x20)` (`0x0051f2db -> 0x007aa2de`), and immediately returns `i` on the **first** `eax == 0` match (`0x0051f2e3..0x0051f2ea`).
   - **Consequence:** Every `KNameList`-indexed lookup is strictly **first-row-wins** (exact match).

---

## 2. `g_NpcResList` (`0x00aec4a8`) Table Initialization and Row-Indexed Lookup (`0x0047ba40..0x0047c919`, `0x005efee0..0x005eff60`)

3. **Name lists initialized via `0x0051f100` (`0x0047ba5a..0x0047bb00`):**
   - `g_NpcResList+0x30`: `\settings\npcres\图形常用动画名称.txt` (`0x00866da8`).
   - `g_NpcResList+0xb8` (`0x00aec560`): `\settings\npcres\人物类型.txt` (`0x00866dd0`).
   - `g_NpcResList+0x38 + body*0x20 + part*8` (`4 x 4 = 16` tables, `0x0047ba93..0x0047bb00`): player head/body/leg/mount part tables.
4. **Parallel row-indexed arrays for `人物类型.txt`, `普通npc资源.txt`, and `普通npc资源信息.txt` (`0x0047bb02..0x0047bb1a`):**
   - `0x0047c000..0x0047c435` loads `\settings\npcres\人物类型.txt` (`0x00866df0`): rows `0..3` (1-based `2..5`) are the 4 player body types; remaining `count = total_rows - 6 + 1` rows (`[this+0x7aea4]`, `0x0047c291..0x0047c2b9`) are loaded sequentially into `[this+0x7aea0]` (stride `0x56`).
   - `0x0047c440..0x0047c7eb` loads `\settings\npcres\普通npc资源.txt` (`0x00866e10`): allocates `[this+0x7aea4] * 0x53c` at `[this+0x7aea8]` and fills entry `row` sequentially from 1-based row `row + 2` (`0x0047c4f3..0x0047c7b5`).
   - `0x0047c7f0..0x0047c919` loads `\settings\npcres\普通npc资源信息.txt` (`0x00866e34`): for `row = 0 .. [this+0x7aea4] - 1` and `col = 0 .. [this+0x24] - 1`, reads `GetInteger(row + 2, col + 2, 0, &val)` (`0x0047c8bb..0x0047c8d6`) and stores `u16` at `[this+0x7aea8] + row * 0x53c + 0xf4 + col * 2` (`0x0047c8d8..0x0047c8f8`).
5. **Runtime resolution (`SetNpcResByName`, `0x005efee0..0x005eff60` -> `0x0047bd80..0x0047bf73`):**
   - `0x005efef3..0x005eff00` calls `0x0051f290(0x00aec560, display_type)` to get the first matching 0-based row index `idx`.
   - `0x005eff23..0x005eff34` passes `idx` to `0x0047bd80(0x00aec4a8, idx)`.
   - For normal NPCs (`idx >= 4`, `0x0047bde9..0x0047bf2b`), `0x0047bd80` computes `normal_idx = idx - 4` and selects the single contiguous `0x53c`-byte record at `[this+0x7aea8] + normal_idx * 0x53c` (containing both the resource paths from `普通npc资源.txt` and all action speeds from `普通npc资源信息.txt` for that exact row — later duplicate rows are never merged or consulted).

---

## 3. Observed Shipped Duplicate Row (`山贼头目`)

6. **Observed in `\settings\npcres\普通npc资源信息.txt` (`settings_c.pak` / `settings.pak`):**
   - 0-based data row `357`: `["山贼头目", "100", ..., "攻击1" = "150", "攻击2" = "150", "100"]`.
   - 0-based data row `1297`: `["山贼头目", "100", ..., "攻击1" = "100", "攻击2" = "100", "100"]`.
   - Under first-row-wins (`0x0051f290` + `0x0047c7f0`), `"山贼头目"` resolves `LogicalAction::Attack1` with `speed_percent == 150`. Under last-row-wins `HashMap::insert`, row `1297` silently overwrites row `357` with `100`.
