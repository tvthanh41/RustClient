# Evidence: Live NPC Render Pipeline (`基本动作表.txt`, `.ani` Clip Fallback, Multi-Subset GPU Upload, Weapons & Mounts)

- **Binary / Artifacts:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - `D:\Games\Volam\Client-2021-Offline-Original\data\` (all 14 `EopiVip.ini` PAKs: `shiina.pak`, `settings.pak`, `image.pak`, `update_c.pak`, etc.)
  - `D:\Games\Volam\Client-2021-Offline-Original\logs\jx2-client.log`
- **Date:** 2026-12-08
- **Confidence:** `observed` (full 3,855-row `npcs.txt` / 732-mesh / 938-mtl / 790-ani / 1,136-tga corpus audit + `z_unpacked.exe` disassembly + Rust source)
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x005f02ef --stop-address=0x005f0700 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - Inspect `shiina.pak:\settings\npcres\{基本动作表,普通npc资源,普通npc资源信息}.txt`
- **Used by:** [TASK-22-24A](../tasks/FEAT-22/Task-22-24A.md), [TASK-22-24B](../tasks/FEAT-22/Task-22-24B.md), [TASK-22-28A](../tasks/FEAT-22/Task-22-28A.md), [TASK-22-28B](../tasks/FEAT-22/Task-22-28B.md)

---

## 1. Live Logged NPCs Verified in `shiina.pak:\settings\npcs.txt`

`Luu Tri Thôn` is a server-supplied `S2C 0x24` `p.name` override (`sync.rs:742-744`) on one of the 3 live logged NPCs. All 3 resolve cleanly once 32-bit `g_FileName2Id` lookup lands (`TASK-22-27`), and all of their `.mesh`/`.mtl`/`.ani`/`.tga` assets exist and have 100% mapped bones:
- `0x58e37c65` (`Cái Bang chưởng môn`, line 306) → `NpcResType = 丐帮掌门` → `\image\passby\029\{029.mesh (33b), 029a.Mtl (2 subsets), 029a.Ani (站立01, 站立02), texture\npc_tex029a.tga + npc_tex029aw.tga}`
- `0xf399f100` (`Cái Bang phó chưởng môn`, line 307) → `NpcResType = 丐帮副掌门` → `\image\passby\029\{029.mesh, 029b.Mtl (2 subsets), 029b.Ani, texture\npc_tex029b.tga + npc_tex029aw.tga}`
- `0x618cdd24` (`Chưởng dược Tây Nam`, line 214) → `NpcResType = 西南药店掌柜` → `\image\passby\001\{001.mesh (21b), 001b.Mtl (1 subset), 001b.Ani, texture\npc_tex001b.tga}`

---

## 2. Corpus Audit & Downstream Defects Blocking Live NPC Rendering

1. **Multi-subset GPU texture upload gap (`crates/jx2-screens/src/world_renderer.rs:190-227`):**
   - `204 / 938` existing NPC `.mtl` files (including `029a.Mtl` and `029b.Mtl`) have multiple subsets; `293` have `*MAP_OPACITY` (`246` same-file 32-bit RGBA TGA, `4` separate opacity TGA); `125` diffuse stages have `map_type == ""`.
   - `WorldGpuRenderer::render_world` (`world_renderer.rs:195`) only uploads `mesh_item.texture_hash` and ignores `subset_texture_hashes`, leaving subset 1+ flat white unless `world_renderer.rs` uploads every hash in `subset_texture_hashes` and `WorldRenderBridge::resolved_texture_paths` registers per-subset paths.
2. **`parse_basic_actions` wrong headers + `UnknownClip` permanently deletes NPC visuals (`crates/jx2-render/src/npcres.rs:1081-1097`, `crates/jx2-world/src/visual_resources.rs:615-623`, `render_bridge.rs:409-435`):**
   - `shiina.pak:\settings\npcres\基本动作表.txt` uses headers `['基础动作', '马下动作名', '马上动作名']` (15 rows: `普通站立 -> 站立01`, `行走 -> 行走01`, `奔跑 -> 行走02`, `被击 -> 被击01`, `击倒/死亡 -> 被击03`, `攻击1 -> 攻击00`, `攻击2/暴击 -> 攻击01`, `爬起 -> 爬起01`). `parse_basic_actions` searches for nonexistent `"Doing"` and `"动画名"`, leaving `basic_actions` permanently empty.
   - Across all `790` existing unique NPC `.ani` files: `742` (94%) lack `"行走02"`, `343` (43%, including `001b.Ani`, `029a.Ani`, `029b.Ani`) lack `"行走01"`, `380` lack `"攻击00"`, `340` lack `"被击01"`, `369` lack `"被击03"`, and `8` lack `"站立01"` (using `骑马空手站立`, `待机`, `Animation01`, `火堆`).
   - Because `assemble_validated_model` returns `Err(UnknownClip)` and `reconcile_active_entities` calls `self.visuals.remove(&key)` + permanently blacklists (`MAX_VISUAL_LOAD_ATTEMPTS = 1`), any NPC entering a state whose clip is missing vanishes permanently. Deterministic fallback (`行走02 -> 行走01 -> 站立01 -> 待机 -> clips[0]`, or mounted equivalents) prevents deletion.
3. **NPC bone count ceiling:** `98` unique NPC meshes exceed `64` bones; `5` exceed `128` (`162.mesh`=171, `077.mesh`=151, `090.mesh`=142, `173b.mesh`=138, `522.mesh`=135) — covered by raising `MAX_BONES_PER_PALETTE` to `192` in `TASK-22-24A`.
4. **NPC weapon attachments & mounts (`z_unpacked.exe 0x005f04f1..0x005f0670`, `npcres.rs:1039-1042`):**
   - `1,567 / 3,855` NPCs (40.6%) declare `插槽1`/`武器名称1` or `插槽2`/`武器名称2` in `普通npc资源.txt`; `NormalNpcEntry` parses them into `slot1/weapon1/slot2/weapon2` but `WorldRenderBridge` never attaches them.
   - `4` mounted NPCs (`杨乐心`, `杨铠`, etc.) declare `坐骑` in `普通npc资源.txt` and use `马上动作名` (`骑马空手站立`, `骑马空手行走`, `骑马空手奔跑`).
5. **Non-blocking observations recorded as `U-22-1` / `U-22-2`:**
   - `U-22-1`: `63` `普通npc资源.txt` entries (e.g. `maptrap1..8`, `\image\effect\sfx\其他\切换.3e`) reference `.3e` effects or empty mesh paths instead of `.mesh`.
   - `U-22-2`: `S2C 0x24` remote players (`p.kind == 5`) do not populate `entity.figure`/`entity.sex` from `S2C 0x24` in `apply_npc_normal` (`sync.rs:733-771`), defaulting to `StandardMale`.


---

## Addendum (2026-12-08) — Unknowns `U-22-3` & `U-22-4` (Normal-NPC Weapons & Mounts)

- **Used by:** [TASK-22-28-03](../tasks/FEAT-22/Task-22-28-03.md), [TASK-22-28-04](../tasks/FEAT-22/Task-22-28-04.md)
- **Confidence:** `observed` for the call shape; everything else is a recorded gap.

1. **`U-22-3` (weapon lookup):** `z_unpacked.exe 0x005f04f1..0x005f0538` reads two 16-bit slot/weapon indices from the NPC record (`+0x5a4`, `+0x5a6`) and calls `0x005f0670(index, name_ptr, 1)`. That function bounds-checks `index < 0x200` and indexes a `0x1e0`-byte-stride table at `0x00b0cde8`. The source PAK table, its columns, and the rule mapping `(插槽N, 武器名称N)` to a left/right `(mesh, mtl)` pair are **not yet observed**. Not resolvable from the Rust `NpcResRegistry::weapons` (`武器图形类型表.txt`) alone.
2. **`U-22-4` (mount lookup):** the table that resolves `坐骑` to `(mesh, mtl, ani)`, the mount clip name, and the rider attachment socket (`s_rider` / `Bone01` / root) are **not yet observed**. Only the 4 mounted NPCs and their `马上动作名` clips (`骑马空手站立/行走/奔跑`) are recorded in §2.4.
3. **Verification plan (owner: the Architect, before `TASK-22-28-03`):** disassemble `0x005f0670..0x005f0964`, dump 3 armed rows plus the 4 mounted rows of `普通npc资源.txt`, and append the table schema and sockets here as a dated addendum.
