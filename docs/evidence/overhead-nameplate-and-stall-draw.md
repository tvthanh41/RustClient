# Evidence: Overhead Nameplate, Health Bar, Name Colors, and Stall Banner Draw

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (JX2-VIP-2022 private-server repack; observations are specific to this artifact).
- **Date:** 2026-11-24
- **Confidence:** Observed x86 instructions, data-section literals, and decompressed PAK archive entries. Display-mode option names and remaining open items (`U-7-1..U-7-5`) are explicitly labeled.
- **Reproduce:**
  - Verify binary: `(Get-Item C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe).Length; Get-FileHash -Algorithm SHA256 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - Disassemble overhead pipeline: `objdump -d -M intel --start-address=<start> --stop-address=<end> C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` across ranges cited below.
  - Archive probe: hash `\settings\npcres\character_name_color.ini` with `jx2_vfs::hash_file_name` (`0x049f95b9`) and extract via `decompress_nrv2b` from `D:\Games\Volam\Client-2021-Offline-Original\data\{settings.pak, shiina.pak}`.
- **Used by:** [TASK-11-06-63](../tasks/FEAT-11/Task-11-06-63.md), [TASK-11-06-64](../tasks/FEAT-11/Task-11-06-64.md), [TASK-11-06-07](../tasks/FEAT-11/Task-11-06-07.md).

---

## 1. Overhead Orchestrator (`0x004f7680..0x004f7ca7`)

Invoked by `CoreDrawGameObj` (`0x004efc87..0x004efe39`; see [entity-visibility-resource-state.md](entity-visibility-resource-state.md) claim 18) on `KNpcRes` (`KNpc+0xe64`) with `arg = KNpc*`:

1. **Alive, player, combat-NPC, and selected-target flags (`0x004f7772..0x004f782f`):**
   - `is_alive` (`[ebp-0x9]`): `!(IsDoing(5) || IsDoing(6))` (`0x00422660(5/6)`).
   - `is_player` (`[ebp-0x14]`): `[KNpc+0x108] == 5`.
   - `is_combat_npc` (`[ebp-0x1]`): `[KNpc+0x108] in 0..=4 || [KNpc+0x108] == 13 || [KNpc+0x108] == 14`.
   - `is_selected_target` (`[ebp-0x3]`): compares `local_player.selected_dw_id` (`0x004f1220`) against `target.dw_id` (`0x007b4a60`).
2. **Base stature height (`0x004f7830..0x004f78db`):**
   - `height` (`[ebp-0x10]`) starts at `0x005f3a90(KNpcRes+0x11ac) + 0x005f3b40(KNpcRes+0x11ac)` (model stature table height plus riding offset; `+0x23` when mounted at `0x005f3ac7`/`0x005f3b12`).
   - Extra doing-dependent vertical offset `[ebp-0x18]` handles `doing` `0xe`, `0xf`, `0x10`, `0xd`, `0x14` (`0x004f78db..0x004f7a3d`).
3. **Display-option flag tester (`0x004947f0`):** returns `(option_mask & arg) != 0` where bit `0x2` = player life, `0x4` = player name, `0x8` = all life, `0x10` = all name.
4. **Vertical pass order (bottom to top, accumulating `height` in world-Z units):**
   - **HP bar pass (`0x004f7a5d..0x004f7b56` -> `0x004f9650`):**
     - If `is_player && (flag 0x2 || flag 0x8)`: calls `0x004f9650(npc, &height, extra_z)` (even when `!is_alive`); if `GetPlayerIdx() != 1`, also calls `0x004faf60` (non-local secondary bar, `U-7-2`). Sets `hp_drawn = true`.
     - Else if `is_combat_npc && is_alive && (flag 0x8 || is_selected_target)`: calls `0x004f9650(npc, &height, extra_z)` and sets `hp_drawn = true`.
   - **Post-HP vertical gap (`0x004f7b56..0x004f7b67`):** `height += if hp_drawn { 5 } else { 15 }` (`neg; sbb; and -10; add 15`).
   - **Chat bubble pass (`0x004f7b6a..0x004f7b93` -> `0x004f91c0`):** if active, skips nameplate and adds `height += 0x2d` (`45`) at `0x004f7c86` (`U-7-3`).
   - **Nameplate pass (`0x004f7b93..0x004f7c84` -> `0x004f9d30`):** when chat bubble did not draw:
     - Runs iff `(is_alive || is_player)` AND one of: `(is_player && (flag 0x4 || flag 0x10))`, `(!is_player && flag 0x10)`, or `is_selected_target`.
   - **Stall banner pass (`0x004f7c8f..0x004f7ca3` -> `0x004f98d0`):** runs unconditionally at the end using the updated `height`.

---

## 2. Health Bar Pass (`0x004f9650..0x004f98be`)

5. **Dimensions and Z advance (`0x004f967f..0x004f96df`, `0x004f98ac..0x004f98b9`):**
   - Returns `false` if `life_max <= 0`; clamps `life_cur < 0` to `0`.
   - Default (non-boss): `width = 50` (`0x32`), `height = 3`, `z_advance = 15` (`0xf`).
   - Boss/elite flag (`entity_flags & 0x4000`, `0x00422620(0x4000)` at `0x004f96ae`): `width = 60` (`0x3c`), `height = 7`, `z_advance = 20` (`0x14`).
   - `fill_width = (life_cur * width) / life_max`. (Not `36x4`.)
   - On completion, `*height += z_advance`.
6. **Fill and empty colors (`0x004f96e2..0x004f9760`, `0x004f987b..0x004f9898`):**
   - Base fill color (`0x00RRGGBB` / opaque `0xFFRRGGBB`):
     1. If `signed [KNpc+0x210] >= 4` (`0x004f96e5..0x004f96f8`): `0xFF_FF0000` (red).
     2. Else if `fill_width * 2 > width` (`> 50%`): `0xFF_00FF00` (green).
     3. Else if `fill_width * 5 > width` (`> 20%`): `0xFF_FFFF00` (yellow).
     4. Else (`<= 20%`): `0xFF_FF0000` (red).
   - Player override (`[KNpc+0x108] == 5` at `0x004f972b..0x004f9760`):
     - If `signed [KNpc+0x211] == 2`: `0xFF_EE0000`.
     - If `signed [KNpc+0x211] == 3`: `0xFF_FF00FF`.
   - Empty remainder track (`0x004f987b`): `0xFF_A0A0A0` (drawn when `fill_width != width`).

---

## 3. Name Colors and `\settings\npcres\character_name_color.ini`

7. **INI loader (`0x0047e425..0x0047ea95`, global struct `0x00b7f8e4`):**
   - Path (`0x00867118`): `\settings\npcres\character_name_color.ini`, read via `KIniFile::GetString` (first matching key in section wins) and parsed with `strtoul(buf, end, 0)` as `0xAARRGGBB`.
   - `[NPC]` keys: `DEFAULT` (`+0x104`, default `0`), `TARGET` (`+0x108`, default `0`), `BOSS_NORMAL` (`+0x10c`, default `0`), `BOSS_POWERFUL` (`+0x110`, default `0`), `LEVEL_DIFF_1`..`LEVEL_DIFF_32` (`+0x00..+0xff` pairs `(i32 threshold, u32 argb)`, count at `+0x100`, parsed as `<int>,<hex_u32>` at `0x0047e65c..0x0047e753`).
   - `[PLAYER]` keys and hardcoded binary fallbacks (`0x00867260..0x00867378`):
     - `FACTION_NONE` (`+0x114`, fallback `0`)
     - `FACTION_BELONG` (`+0x118`, fallback `0`)
     - `TEAM_MEMBER` (`+0x11c`, fallback `0`)
     - `PK_FIGHT_1` (`+0x120`, fallback `0xFFFF0000`)
     - `PK_FIGHT_2` (`+0x124`, fallback `0xFFFF00FF`)
     - `PK_FIGHT_3` (`+0x128`, fallback `0xFF0000FF`)
     - `TONG_FIGHT` (`+0x12c`, fallback `0xFF0000FF`)
     - `ENEMY` (`+0x130`, fallback `0xFFFF0000`)
     - `FRIEND` (`+0x134`, fallback `0xFF0000FF`)
     - `FRIENDTEAMMATE` (`+0x138`, fallback `0xFFFF6103`)

8. **Shipped archive entries for `\settings\npcres\character_name_color.ini` (hash `0x049f95b9`):**

| Archive | Index offset | Data offset | Decoded bytes | Compressed flag+len | Decoded SHA-256 | Notable values |
| :--- | ---: | ---: | ---: | :---: | :--- | :--- |
| `settings.pak` | 2489174 | 1648827 | 797 | `0x200001be` | `dee52e7c49352c61d7cacd645f5440b2e389d97f4c24f5c1e5bf4f57cae68966` | `DEFAULT=0xFF00FF00`, `BOSS_NORMAL=0xFF5e88FF`, `BOSS_POWERFUL=0xFFFFEE00`, `LEVEL_DIFF_1=-9999999,0xFFC8C8C8`, `LEVEL_DIFF_2=-8,0xFFFFFFFF`, `LEVEL_DIFF_3=5,0xFFF22123`, `FACTION_NONE=0xFFFFFFFF`, `FACTION_BELONG=0xFF95FF95`, `TEAM_MEMBER=0xFF7197FF`, `PK_FIGHT_1=0xFFFFCE15`, `PK_FIGHT_2=0xFFFF82FF`, `PK_FIGHT_3=0xFF00E4FF`, `TONG_FIGHT=0xFF9400D3`, `FRIEND=0xFF7197FF`, `ENEMY=0xFFFF0000`, `FRIENDTEAMMATE=0xFFFFCE15` |
| `shiina.pak` | 38465898 | 1534613 | 1078 | `0x20000223` | `3b33f949842e5b0961efb5978f4e081475cf6349f584701668bff66fd3940020` | `BOSS_POWERFUL=0xFFFF8000`, `TONG_FIGHT=0xFF95FF95`, `ENEMY=0xFFFF3333`, duplicate `FRIEND` (`0xFF7197FF` first, `0xFF95FF95` second; first-key-wins selects `0xFF7197FF`) |

9. **Name color dispatch (`0x004f9dac..0x004f9f82` & `0x004fa006`):**
   - **`kind in 0..=4` (`0x004f9dac..0x004f9e60`):**
     - If `(entity_flags & 0x4000) != 0 || (entity_flags & 0x200000) != 0`: calls `0x0047eb10(signed [KNpc+0xa8])` -> returns `BOSS_POWERFUL` iff `series == 2` else `BOSS_NORMAL`.
     - Else: calls `0x0047eb40(target.level - local.level)` -> walks `LEVEL_DIFF_*` from last entry down to `0`, returning the first entry with `diff >= threshold`, else entry `0`'s color.
   - **`kind == 5` (Player, `0x004f9e65..0x004f9ef1`):**
     - If `(entity_flags & 0x8000) != 0`: `0xFFFFFFFF`.
     - Else calls `0x0047eba0(current_camp [+0xab], mode [+0x211], submode [+0x212], is_teammate, flag_0x8000000, flag_0x40000)`:
       1. `flag_0x8000000 != 0` -> `ENEMY`
       2. `flag_0x40000 != 0` -> `FRIENDTEAMMATE` if `is_teammate` else `FRIEND`
       3. `current_camp == 0` -> `TEAM_MEMBER` if `is_teammate` else `FACTION_NONE` (**verified consumer of `KNpc+0xab` `current_camp`!**)
       4. `mode == 1` -> `submode == 0 => PK_FIGHT_1`, `1 => PK_FIGHT_2`, `2 => PK_FIGHT_3`, else `0`
       5. `mode == 2` -> `ENEMY`
       6. `mode == 3` -> `TONG_FIGHT`
       7. Otherwise -> `TEAM_MEMBER` if `is_teammate` else `FACTION_BELONG`
   - **All other kinds (including Dialoger `6`, Pet `7`, Kind `13`, etc.):** `0x0047ead0()` -> `NPC::DEFAULT`. (Kind `13` with flag `0x4000_0000` overrides color to `0xFFFF0000` at `0x004fa006`.)

---

## 4. Text Stack Order (`0x004f9f82..0x004faf47`) and U-7 Resolution (`+0x2ac`, `+0x1ec`, `+0x33f4`)

10. **Bottom-to-top text stack in `0x004f9d30` (all text calls use font size `12` / `0xc`):**
    - **Line 1 — Primary Name (`0x004f9f82..0x004fa395`):** drawn at current `height`. If `entity_flags & 0x2000_0000 != 0`, uses masked string at `0x0090a3a8` instead of `KNpc+0x84`. If `entity_flags & 0x4000 != 0` (boss/elite), appends `format!("  {}%", life)` (`0x00875790: "  %d%%"`).
    - **Line 2 — Kind-13 Master Name (`0x004fa395..0x004fa4bc`):** when `kind == 13` and `master` resolves with matching `dw_id`, `height += 20` (`0x14`), draws `format!("({})", master_name)` (`0x00875798`/`0x008757a0: "(%s)"`).
    - **Line 3 — Tong Line (`0x004faa56..0x004fac39`):** when `tong_name_len > 0` (`[KNpc+0x234] > 0`) and `(entity_flags & 0x2000_0000) == 0`: `height += 20` (`0x14`), draws `tong_name` (`+0x214`), appending `"-"` (`0x008757e4`) + `tong_title` (`+0x238`) when `tong_title[0] != 0`.
    - **Line 4 — Custom Text Title (`0x004fac39..0x004faf38`):** when `(entity_flags & 0x2000_0000) == 0` and `[KNpc+0x1d8] == -1 && [KNpc+0x20c] != 0`: `height += 20` (`0x14`), draws `[KNpc+0x1ec]` (`len = [KNpc+0x20c]`).
    - **Tail advance (`0x004faf38`):** `height += 15` (`0xf`).

11. **U-7 RESOLVED — Exact Binary Roles of `KNpc+0x2ac`, `KNpc+0x1ec`, `KNpc+0x1d8`, and `KNpc+0x33f4`:**
    - **`KNpc+0x2ac` (`secondary_name` in Rust `0x23 +0xcc` / `0x24 +0xcb`, writer `0x004abc00`) IS the Stall Banner Name:**
      - `0x004abb50` reads `DWORD [KNpc+0x2a8]` (`stall_state`), written by `0x25` `flags1` `hint == 1` (`0x004e4ad2..0x004e4aea -> 0x004abb70`).
      - `0x004abba0` returns `KNpc+0x2ac`.
      - `KNpcRes::PaintStall` (`0x004f98d0..0x004f9d25`, called at `0x004f7c9e`) returns early if `0x004abb50() <= 0`; otherwise adds `height += 5`, renders the 3-piece stall banner sprite, and if `strlen(0x004abba0()) != 0`, adds `height += 8` and draws `KNpc+0x2ac` at `font_size = 12` with color `0x0ffcc662` (RGB `0xFC, 0xC6, 0x62`), then adds `height += 15`.
    - **`KNpc+0x1ec` (`stall_name` in Rust `0x23 +0x8c` / `0x24 +0xeb`, length `+0x20c`) IS the Custom Text Title:**
      - Written by `0x23` (`0x004e2eb6..0x004e2ee6`) and `0x24` (`0x004e3942..0x004e3972`).
      - Drawn by `0x004f9d30` at `0x004faece..0x004faf38` when `[KNpc+0x1d8] == -1 && [KNpc+0x20c] != 0`.
      - `[KNpc+0x1d8]` is zero-initialized at `0x0049c523`. On kind-5 `0x24` (`0x004e384e..0x004e3942`), packet `+0x76` (`tong_banner_raw`: `genre = (raw >> 16) as u8`, `detail = raw as u16`) queries the sprite-title table `0x005b20f0`; on miss with `genre == 0xff && detail == 0xffff` (`(raw & 0x00ff_ffff) == 0x00ff_ffff`), it sets `[KNpc+0x1d8] = -1` (enabling custom text title); otherwise `0`.
    - **`KNpc+0x33f4` (`title` in Rust `0x24 +0x10b`) is NOT an overhead title:**
      - `0x004e3225..0x004e3255` copies `0x24 +0x10b` into `KNpc+0x33f4` and passes it to `0x004f6900 -> 0x004f67a0 -> 0x005efee0` (NPC model resource override).
      - Full scan of `+0x33f4` (`f4 33 00 00`) in `0x00490000..0x00520000` returns 7 hits (`0x49c5c7`, `0x4adedd`, `0x4e322a`, `0x4e3247`, `0x4edd47`, `0x4edf0a`, `0x4fca44`): zero hits in `0x004f7680..0x004faf60`. Must NEVER be emitted as overhead text.

---

## 5. Recorded Open Items (Non-Blocking for `TASK-11-06-07`)

- **`U-7-1` (`TASK-11-06-08`):** Model stature height lookup (`0x005f3a90` + `0x005f3b40`) and `+0x23` mounted stature offset; `TASK-11-06-07` consumes `entity.stature_offset` directly.
- **`U-7-2` (`TASK-11-06-09`):** Non-local player secondary bar (`0x004faf60`, `50x3`, `0x00ff00ff` / `0x00a0a0a0`) and sprite-title table (`0x005b20f0`, `[KNpc+0x1d8] > 0`).
- **`U-7-3` (`FEAT-17`):** Overhead chat bubble (`0x004f91c0`, suppresses nameplate + adds `height += 45` when active); no chat producer exists in `FEAT-11`.
- **`U-7-4` (`TASK-11-06-09`):** Doing-specific Z animation offsets (`0x004f78e2..0x004f7a3d` for `doing` `0xd..0x10`, `0x14`) and pet custom overhead caption (`0x004fa8b3..0x004faa56`, `KNpc+0x33e4`).
- **`U-7-5` (`TASK-11-06-09`):** Optional protocol field renames (`S2cPlayerNormalSync`/`S2cNpcNormalSync` `stall_name`/`secondary_name`/`title`) deferred to avoid churn across existing codec/test suites; wire offsets remain byte-identical.


---

## Addendum (2026-12-05 — FEAT-17 Resolution of `U-7-3` Overhead Chat Bubble & Stall Banner Hit-Box)

- **`U-7-3` resolved (`0x006308a2` -> `KNpcRes::PaintChatBubble` `0x004f91c0..0x004f9335`):** Nearby channel (`ChatChannelKind::Nearby`) arrivals write bubble text and `spawn_tick` onto the speaker's `KNpcRes` (`+0x2030..+0x213c`). While active (`current_tick - spawn_tick < bubble_seconds * 20`), `0x004f7b80` calls `0x004f91c0` (font `12`, box width `(max_line_chars + 6) * 12`, height `13 * line_count + 6`, Z advance `+15`) and suppresses the normal nameplate stack. Full details in [chat-commands-itemlinks-and-news.md](chat-commands-itemlinks-and-news.md) §6 (`TASK-17-04`).
- **Stall banner click hit-box (`0x004f98d0`, `0x0067681e..0x0067687c`):** World `LeftClick` hit-tests the projected `StallBanner` overhead region (`height + 8`, golden `0x0ffcc662`) to trigger `C2S 0x44` (`C2sStallViewStall`). Full details in [party-hud-and-world-social-interaction.md](party-hud-and-world-social-interaction.md) §3 (`TASK-17-10`).

---

## Addendum (2026-12-13 — FEAT-22 Root Cause for `U-7-1`, `U-7-4`, and `represent3.dll` Z-Projection Parity)

- **`U-7-1` (`WorldEntity::stature_offset` hardcoded to `0`) & `U-7-4` (doing `extra_z`):** Full disassembly of `人物类型.txt` (`0x0047c000..0x0047c435`), `特殊坐骑动作路径表.txt` (`0x0047da3b..0x0047dc08`), `KNpcRes::GetHeight` (`0x005f3a90..0x005f3b37`, `+35` mounted), `KNpcRes::GetHorseHeightOffset` (`0x005f3b40..0x005f3b63`), and the coupled 2x Z-elevation projection bug in `crates/jx2-render/src/coords.rs` vs `represent3.dll` (`0x10029f58`, `0x1002a442`) are documented in [overhead-nameplate-stature-height.md](overhead-nameplate-stature-height.md) (`TASK-22-89A`, `TASK-22-89B`).
