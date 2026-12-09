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

## Addendum (2026-12-09) — U-22-3: normal-NPC weapon selection

**Scope:** static consumer and shipped data for the JX2-VIP-2022 repack, not an observation of an official VNG build or a rendered frame. No lookup code was changed. The canonical unpacked executable measured 19,681,280 bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`.

### Selector and table coordinates

**Observed in disassembly; correction to the 2026-12-08 addendum:** at `0x005f04f1..0x005f0538`, the first call reads a signed word at record `+0x5a4` and passes the **address** at `+0x5a6`, not a second index. At `0x005f053d..0x005f0583` the second call reads the word at `+0x5c6` and passes the address at `+0x5c8`. Both skip index `-1`. The respective third arguments are the constants 1 and 0. At `0x005f0677..0x005f0691` the consumer requires signed `0 <= i < 512`, then branches on that argument. Its base is `0x00b0cde8 + i * 0x1e0`:

| NPC pair | Flag | Record offsets used | Weapon table columns (1-based) |
|---|---:|---|---|
| 插槽1 / 武器名称1 | 1 | +0x00, +0x50, +0xa0 | 2, 3, 4: left mesh, material, action |
| 插槽2 / 武器名称2 | 0 | +0xf0, +0x140, +0x190 | 5, 6, 7: right mesh, material, action |

The **socket string** is a separate attachment argument, not the hand selector. The six address constants occur at `0x005f06f0/074b/07b1/0856/08b1/0917` (all in the `0x005fxxxx` range). The guard applies to the zero-based **data index**, not the physical line number: with one header, row 513 is index 511; row 514 is index 512 and is rejected. It does not prove the table has only 512 rows.

### Literal rows and file identities

**Observed:** the first configured archive, `shiina.pak`, contains both tables. The manifest declares numbered keys 0 through 15 inclusive (16 configured names; not proof every archive was opened). All row numbers below count the header as row 1. SHA-256 covers the **decompressed entry bytes**, before decoding GBK.

| Exact virtual path | PAK entry ID | Payload offset | Bytes | SHA-256 |
|---|---|---:|---:|---|
| `\settings\npcres\普通npc资源.txt` | c8f8f9d8 | 0x1e59633 | 138280 | d69b1cbb8e622161fdc3c7a5b3d96c28eb9df26e6e4064cffd91cd93ea73917b |
| `\settings\npcres\武器图形类型表.txt` | 7595bfee | 0x17dadc1 | 83876 | d7b608ce6febc882e2fd865c4d28cc46a6ea669b6cf75cfd41d8ff5a291c584c |

The weapon header in physical order is `Weapon | 左手模型文件 | 左手贴图文件 | 左手动作 | 右手模型文件 | 左手贴图文件 | 右手动作`. Column 6 literally repeats the column 3 header; a unique-header lookup cannot identify the right material. Preserve its position. The normal-NPC columns 6–9 are `插槽1 | 武器名称1 | 插槽2 | 武器名称2`.

| NPC row / key | Slot 1 / weapon | Slot 2 / weapon | Exact matching weapon row(s) and selected columns |
|---|---|---|---|
| 35 流氓 | 017a / 短木棒01 | empty / empty | 410 (i=408), c2–4 |
| 39 山贼 | 017e / WQ017e | empty / empty | 411 (i=409), c2–4 |
| 41 刀匪 | 018a_1 / WQ018a弓 | 018a_2 / WQ018a箭筒 | 468 (i=466), c2–4; 469 (i=467), c5–7 |

Each listed weapon name matched exactly one data row. The selected action cell is empty in all four cases. The two variants of each row contain identical values: these assets verify the lookup results, **not** which branch was taken. The selector evidence comes from the consumer.

| Weapon row | Selected literal cell / virtual path | First matching configured PAK | Entry ID | Bytes | SHA-256 |
|---|---|---|---|---:|---|
| 410 c2 | `\image\enemy\017\短木棒01.mesh` | image.pak | b0f44dd4 | 2124 | 2f298b609118a78c999d7ca76cbccbb9ca7e6f246881decadf7977e4fbbf2c71 |
| 410 c3 | `\image\enemy\017\短木棒01.mtl` | image.pak | efc2d8f6 | 380 | 52b30b0be0090de66c6e6314bec732754de53af97c6686b51e4e6d80e8aa48ed |
| 411 c2 | `\image\enemy\017\WQ017e.mesh` | image.pak | 040548f4 | 2292 | e9d514b8a965ddecf3aee83feeed20419ada8d91430f985231e0298faa57991f |
| 411 c3 | `\image\enemy\017\WQ017e.mtl` | image.pak | 39d4e1df | 380 | f136a74b413d451c2d94ca09e6f2c3690f72fae755c7e6f3d9df0fecd8727e78 |
| 468 c2 | `\image\enemy\018\WQ018a弓.Mesh` | image.pak | b5b67da8 | 4700 | ad532f99dbe24c73819ef5fe70dd7ffb30480087e951c722deb17776c148fc46 |
| 468 c3 | `\image\enemy\018\WQ018a弓.mtl` | image.pak | 2057cae7 | 380 | 44ba9210da0af259b1d23d7fca97deca7e8cab78de6ceed1115976045a2163f0 |
| 469 c5 | `\image\enemy\018\WQ018a箭筒.Mesh` | image.pak | 9bd7f3d4 | 2464 | b22fd7843d2a4c56830cef893b9667c36f87f8435accace4076f0802da8b6c5b |
| 469 c6 | `\image\enemy\018\WQ018a箭筒.mtl` | image.pak | a61590f2 | 380 | 44ba9210da0af259b1d23d7fca97deca7e8cab78de6ceed1115976045a2163f0 |

**Reproduce:** run the following in PowerShell against the canonical executable. For the data check use `D:\Games\Volam\Client-2021-Offline-Original\data`, search the existing PAKs in ascending numeric order from `EopiVip.ini`, match the IDs above in their index, decompress the entry, assert its declared length, and compute SHA-256. The independent probe read the count and index offset from header words 2 and 3 (little-endian); each 16-byte index record is four little-endian u32s (ID, offset, output size, packed length/flags). It used the low 27 bits for packed length and `decompress_jx2` for flag nibble 2. Split raw table lines on tabs, preserving empty and duplicate columns. To recompute IDs, pass the GBK bytes of the **entire rooted virtual path** to [hash_bytes](../../crates/jx2-vfs/src/hash.rs#L29-L52).

```powershell
$p = "$env:TEMP\z_unpacked.exe"
(Get-Item -LiteralPath $p).Length
(Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash
objdump -d -M intel --start-address=0x005f04f1 --stop-address=0x005f0965 $p
```

**Rust crosscheck and limits:** [NormalNpcEntry and WeaponEntry](../../crates/jx2-render/src/npcres.rs#L247-L281) distinguish the two NPC pairs and two mesh/material variants; the Rust weapon record shown does not retain the action columns. Player paperdoll behavior is not evidence of a normal-NPC consumer. The joins above are static, not an observation of socket transforms, animation playback or rendering. This addendum does not resolve U-22-4.

## Addendum (2026-12-09) — Normal-NPC mount declarations versus client behavior

**Disposition:** U-22-3 is resolved for the weapon table and hand selector. U-22-4 is resolved for the shipped mount data, **not** for whether or how this client renders a normal-NPC mount. A successful table join is not a draw call. The observations below concern the repack identified above.

### Weapon lookup: loader and file precedence

**Observed:** the normal-NPC loader at VA 0x0047c440 reads columns 7 and 9 and calls 0x0051f290, which searches 32-byte name records in order and returns the first matching index or -1. The weapon loader at 0x0047cb50 reads physical columns 2–7 from row i+2. Combined with the two call sites and the consumer above, this proves the selector without inferring handedness from a socket spelling.

**Observed:** the loose client file **settings/npcres/武器图形类型表.txt** (98,688 bytes, SHA-256 8bfb1338db9838e3f167d9bf53994f650a0192bb1363dd6425590adc3c6a9c36) has the same positional header, but the four weapons in the preceding addendum occur at physical rows 498, 499, 556 and 557. **Derived:** the last two indices (554, 555) fail the consumer's signed 0..511 test, whereas their PAK counterparts pass. Resolve by name in the selected table; do not hardcode the sample indices or promise that 刀匪 renders both weapons under every installation. Runtime loose-versus-PAK precedence was not measured here.

### Mount data and scope of the four-template count

**Observed:** the following entries are in the first configured archive, shiina.pak (SHA-256 d7b30c79486689b0d2fe1b668b5d41124a241e1261b6d0db5107e8896eaaff8b). Offsets are archive file offsets; hashes and sizes identify the decoded member bytes. The normal-NPC table identity is in the preceding addendum.

| Rooted virtual path | ID / offset | Bytes | SHA-256 |
|---|---|---:|---|
| \settings\npcres\普通npc坐骑类型表.txt | c1ac422a / 0x1d683c5 | 2,144 | ca66545de2f984617add4d074baf0d763418e7f05a3e944f470a005376298196 |
| \settings\npcs.txt | 38ebcb17 / 0x10045ba | 621,395 | 2d61bb7a0cddbacbc56c52c9dc8982565e6442e7535e544da6412a59b5f2196a |
| \settings\npcres\基本动作表.txt | b531ab8c / 0x1ca268c | 382 | fedb2ca85cecbe28bcae5828d9f6e80161d63edc9c06263dcd4f03f1b076cad9 |

The mount table header is **horse, mesh, mtl, ani**. The last field is a directory, not a clip file. **Derived join:** match template column 11 to normal-NPC column 1, then normal-NPC column 11 (坐骑) to horse. Physical row numbers include the header. All mesh and material cells below are rooted under \image\player\ and all four ani cells are \image\player\RD_HORSE\.

| Template row / resource key | Normal-NPC row(s) | Mount row / horse | Mesh / material leaf |
|---|---|---|---|
| 3213 杨门弓骑首座 | 2190, 2397 | 11 / Npc专用马10 | RD_HORSE_001.mesh / RD_HORSE_001j.mtl |
| 3214 杨门枪骑首座 | 2189, 2396 | 10 / Npc专用马09 | RD_HORSE_001.mesh / RD_HORSE_001i.mtl |
| 3824 杨铠 | 2616 | 14 / Npc专用马13 | RD_HORSE_002a.mesh / RD_HORSE_002a3.mtl |
| 3825 杨乐心 | 2617 | 22 / Npc专用马20 | zuoji-zs01.Mesh / zuoji-zs01.Mtl |

There are **nine nonempty declarations, seven distinct NPC resource keys and five distinct mount values**, not four nonempty resource rows. Rows 2294 战马, 2438 沈卿然 and 2627 尹继伦 account for the other three keys. 沈卿然 references mount row 21 青莲放歌. None of those three keys occurs in the template join above. The four joined templates are not four observed spawns.

### Candidate mount clips and mesh sockets

**Observed:** physical rows 4–6 of the basic-action table give the mounted names below. Appending each name and .ani to the four horses' ani directory yields a shipped MINA file in image.pak (archive SHA-256 51a03212acd2ab5138691c07791c52bd4ae692b5312d58e53edd3e91b33fa5db). The embedded name at decoded offset +0x10 matches the filename stem. Each file is 45,384 bytes, with one type-10 clip, 43 tracks and 16 frames. This identifies compatible assets, not a playback or fallback rule.

| Action / candidate clip | Entry ID / archive offset | Member SHA-256 |
|---|---|---|
| 普通站立 / 骑马空手站立 | bd20f9c8 / 0x34b09430 | 91b830e7da785978073a7aa7c8adf8e44018f88107f1d3987dfd5f6aa2e2a149 |
| 行走 / 骑马空手行走 | 824412bb / 0x34b0cc08 | 20d4a66877e1cf94badf912294a212a795e9faee14a6b9d8202a39328b226bda |
| 奔跑 / 骑马空手奔跑 | 9bdae3f9 / 0x34afd861 | 51b97ad088a5a54d9822ad0a13042b3cfc8fc4d09ff3de6549809bec813b8546 |

**Observed:** each of the three different horse meshes used by the four templates declares zero sockets in its first skeletal section. The decoded offsets below point to the little-endian socket count, not the bone count.

| Mesh | image.pak ID / archive offset | Socket count offset | Member SHA-256 |
|---|---|---|---|
| RD_HORSE_001.mesh | 9e290767 / 0x34b1728a | 0xda10 | 3034a9092f27bf823f1a6120fa3e0269a422f5a4157a87f33c571613c963acc4 |
| RD_HORSE_002a.mesh | 9be4a0bb / 0x34b1e3d7 | 0x15c00 | bbc9eb40bac7e8d4d45eed3bc91948365877c7331e59f8a297da36b8e94fd803 |
| zuoji-zs01.Mesh | b69d0f80 / 0x3c8ff983 | 0xec14 | 8c605df98a96dd424cf82c949e1ecb4f58146c785255a17c6bc247a5fb6c859e |

A zero count rules out a declared rider socket in those sections; it does **not** prove root placement. Do not generalize to all mount rows: the separate lotus mesh (image.pak ID 2480bcbf, member SHA-256 7fa326e8f6635ee59973cb4ab9721f42c8efaf98976d5354546f1be366c9b5db) has a count of one at +0xa53e, S_mid on Dummy01. That record does not prove a rider binds there either.

### What the normal-NPC code actually consumes

| Observed in the canonical executable | Consequence for U-22-4 |
|---|---|
| 0x0047c47f opens the normal-NPC resource table. At 0x0047c794..0x0047c7b5 the reader takes column 11 into a 32-byte stack buffer, then jumps directly to the loop increment at 0x0047c4fc. Unlike the preceding weapon reads, this path does not resolve the name or store it in the resource record. | The cell is read. This is **not** a traced mount lookup. |
| In the type >= 4 branch of 0x005eff70, 0x005f02ef sets the last part slot to 2. The branch creates the body at +0x150, loads its assets and processes the two weapons. The subsequent object at +0x244 is initialized from pointer table 0x008f7dbc (shadow_s.ini and related shadow INIs), at 0x005f05f4..0x005f0620. | The post-weapon object is a shadow, not evidence of a second horse model. |
| In 0x005f2f90 the slot-3 transform call at 0x005f33fb is guarded by type < 4. | The [player peer-slot finding](model-transform-mount-and-override.md) is not an attachment rule for the type >= 4 branch. |

**Not yet observed:** a normal-NPC consumer that selects and draws a separate mount, its action-to-clip rule, or a rider placement transform. Two explanations still fit: the declaration is unused on this build's normal-NPC path, or a different reader supplies the mount. No global absence or official-VNG claim is made.

**Verification plan:** in a controlled session of this repack, observe one identified joined template (e.g. 杨铠) from resource lookup through draw submission; compare an unmounted normal NPC. Record the source of any horse selection, mesh/material loads, actual idle/walk clip requests, and the rider and mount transforms or bind arguments. Distinguish the body, weapons and shadow by object identity. A loaded asset elsewhere or a horse visible in a screenshot alone is not that trace. If no second draw is observed, record the scene/build coverage and re-plan rather than prescribing a socket or a two-model parity test.

**Reproduce:** use the archive procedure above with the listed IDs (these archives have EOPI magic). Decode the tab-separated tables as GBK, preserve duplicate rows, and perform the two joins above. For each mesh, follow the bone block offset at +0xbc, walk its declared variable-length bone records, then read the socket-count DWORD. For each MINA entry read count/type at +8/+12 and the 30-byte name at +16. For the executable, use the following VA ranges on the hash-verified image; compare the column-11 loop exit to the preceding column-9 lookup and store.

~~~powershell
$p = "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x47c440 --stop-address=0x47c7ec $p
objdump -d -M intel --start-address=0x47cb50 --stop-address=0x47ceee $p
objdump -d -M intel --start-address=0x51f290 --stop-address=0x51f2f2 $p
objdump -d -M intel --start-address=0x5f02ef --stop-address=0x5f066b $p
objdump -d -M intel --start-address=0x5f33cb --stop-address=0x5f3411 $p
~~~

Ghidra 12.1.4 REA evidence: normal-NPC loader ev_e3315e30941687cfb5ba0805b93b97dee9f9ea80af1d054ac67044ee827dd094; model initializer ev_9ba2114b8f85a5b635efe9abd247e382798171dc235e59e02491d84599119891; slot-3 routine ev_db5284bcfe5dc8e57422132246e0629ac52b09a0e84392eafcaf2805a6077782.


## Addendum (2026-12-09) — U-22-4 Resolution: Dead Normal-NPC Mount Subsystem, Shared-Root Peer Composition & `shiina.pak` vs `settings.pak` Divergence

**Disposition:** `U-22-4` is **resolved**. Both the legacy `z_unpacked.exe` repack behavior (unwired/dead normal-NPC mount path) and the complete Kingsoft normal-NPC mount design (`普通npc坐骑类型表.txt` → peer slot 3 at shared root transform → `<ani_dir>\<mounted_clip>.Ani`) are now established by disassembly and shipped 3D asset inspection.

### 1. Normal-NPC mount table, setter, and slot-3 animation loader in `z_unpacked.exe`

- **Observed (`KNpcResList` at `0x00aec4a8`):** Immediately after `WeaponTable[512]` (`+0x20940`, size `512 * 0x1e0 = 0x3c000`) sits a 512-entry `NormalNpcMountTable` at **`+0x5c940` (`0x00b48de8`, size `0x1e000 = 512 * 0xf0`, ending at `+0x7a940` `PlayerTypeTable`)**:
  - `+0x00` (`0x00b48de8 + idx*0xf0`): `mtl[80]`
  - `+0x50` (`0x00b48e38 + idx*0xf0`): `mesh[80]`
  - `+0xa0` (`0x00b48e88 + idx*0xf0`): `ani_dir[80]`
- `KNpcResList::Clear` (`0x0047b881..0x0047b897`) zeroes `0x1e000` bytes at `this + 0x5c940`. Full-binary 4-byte scan across all 19,681,280 bytes finds **0 writers** to `+0x5c940` / `0x00b48de8..0x00b48e88`; `KNpcResList::Init` (`0x0047ba00..0x0047bb52`) never loads `普通npc坐骑类型表.txt`; GBK and UTF-16LE scans across `z_unpacked.exe` and all companion `.dll`/`.exe` binaries return **0 hits** for `普通npc坐骑类型表`.
- **Observed (`KNpcRes::SetNpcHorse`, `0x005f3430..0x005f3622`; wrapper `KNpc::SetNpcHorse`, `0x004fb2d0..0x004fb2ee`):**
  - Computes `normal_npc_idx = [this+0x20] - 4` (`0x005f344a`), destroys existing slot 3 (`[this+0x1c8]`), bounds-checks `0 < horse_idx < 0x200` (`0x005f349f..0x005f34ac`), creates an `IModel` in **peer slot 3 (`[this+0x1c8]`)**, loads `.mesh` from `0x00b48e38 + horse_idx*0xf0` (`0x005f3507`) and `.mtl` from `0x00b48de8 + horse_idx*0xf0` (`0x005f3544`), sets `[this+0x61c] = 3` (`0x005f356c`), calls `SetScale` (`0x005f2d80`) using `[0xb67348] + (type-4)*0x56 + 0x54` (`0x005f357c..0x005f358b`), sets mounted flag `[this+0x608] = 1` (`0x005f35e5`), sets `[this+0x61c] = 3` (`0x005f3600`), and stores `horse_idx` at `[this+0x44]` (`0x005f3619`).
  - Full-binary `E8`/`E9` and 4-byte pointer scan confirms `0x005f3430` is called only from `0x004fb2e4`, and `0x004fb2d0` has **0 callers / 0 pointer references** in `z_unpacked.exe`.
- **Observed (`KNpcRes::SetAction`, `0x005f2540`, `type >= 4` slot-3 branch `0x005f2701..0x005f27ce`):**
  - For `slot == 3`, reads `horse_idx = [this+0x44]` (`0 < horse_idx < 0x200`), builds `JoinPath(0x00b48e88 + horse_idx*0xf0, anim_name) + ".Ani"` (`0x00888750 = ".Ani"`), calls `IModel::LoadAni` (`vtable+0x14`) on slot 3 (`[this+0x1c8]`), sets speed from `普通npc资源信息.txt` (`[res_node + action_id*2 + 0x1a4]`), and calls `IModel::PlayAnimation(anim_name)` (`vtable+0x1c`).

### 2. Rider placement — shared root transform (`rider_anchor_is_root = true`, NO socket)

- **Code proof:** `0x005f3430` performs **zero socket-bind calls** (`vtable+0x04`/`+0x34`). `Draw` (`0x005ef9c0`), `SetDirection` (`0x005f2c80`), `SetScale` (`0x005f2d80`), `ApplyTransformToSlot` (`0x005f2e80`), and `GetModelList` (`0x005f40b0`) all iterate `[this+0x618]..=[this+0x61c]` (`0..=3` when mounted) without a `type < 4` guard, giving slot 1 (rider) and slot 3 (mount) the exact same world transform.
- **Asset proof (`image.pak` `Bip01 Pelvis` frame-0 `Y` elevation):**
  - Unmounted normal NPC `029a.Ani` (`站立01`): `Y = 94.8`
  - Horse `RD_HORSE\骑马空手站立.Ani`: `Y = 125.8`
  - Player mounted `MA_STD\骑马空手站立.Ani`: `Y = 158.6`
  - Normal NPCs: `杨铠` (`535.Ani`) `Y = 172.8`, `杨乐心` (`536.Ani`) `Y = 165.4`, `尹继伦` (`544.Ani`) `Y = 176.9`, `沈卿然` (`453\骑马空手站立.Ani`) `Y = 227.5` (lotus `lianhuazuo.Mesh`).
  - Saddle elevation is authored directly inside the rider’s mounted `.ani` clips; no rider socket exists.

### 3. `shiina.pak` vs `settings.pak` divergence & mount clip inventory

- **Observed:** `settings.pak:\settings\npcres\基本动作表.txt` (223 bytes) has only 2 columns (`Doing | 动画名`), and `settings.pak` has no `普通npc坐骑类型表.txt`. That matches `0x0047cda0` in `z_unpacked.exe`, which reads only column 2 into `0x00b0c568` (`+0x200c0`, 64 WORDs, contiguous with `动作编号表` at `+0x20140`). `shiina.pak` (priority 0 in `EopiVip.ini`) adds `普通npc坐骑类型表.txt` (21 rows) and column 3 (`马上动作名`) to `基本动作表.txt`.
- **Observed (`image.pak` mount `.Ani` inventory):**
  - `\image\player\RD_HORSE\` has **zero** `站立01`/`行走01` clips and contains `骑马空手战斗站立.Ani`, `骑马空手站立.Ani`, `骑马空手行走.Ani`, `骑马空手奔跑.Ani`, `骑马被击.Ani`, `骑马死亡.Ani` (lacks `骑马空手攻击.Ani` and `骑马空手格档.Ani`, so missing mount `.Ani` files must fall back to `骑马空手站立.Ani`).
  - `\image\player\lianhuazuo\` contains `骑马空手站立.Ani`, `骑马空手行走.Ani`, `骑马空手奔跑.Ani`, `骑马死亡.Ani`.
  - Rider `.ani` clips: `杨铠` (`535.Ani`), `杨乐心` (`536.Ani`), `尹继伦` (`544.Ani`), `沈卿然` (`453\骑马空手站立.Ani`) contain **only `骑马*` clips**; `杨门枪骑首座` (`486.Ani`) and `杨门弓骑首座` (`487.Ani`) contain both unmounted and `骑马*` clips; `战马` (`452.Ani`) contains only unmounted clips.

### 4. Rust implementation notes for `U-22-3` & `U-22-4`

1. **Active duplicate-header bug in `parse_weapons`:** `TabDocument::parse` (`crates/jx2-data/src/tab.rs:66-70`) overwrites duplicate column names in `col_map`, so `tab.find_column("左手贴图文件")` in `npcres.rs:1149` currently resolves to column 5 (right material) instead of column 2 (left material). `parse_weapons` must use positional columns `0..=6` matching `0x0047cb50`.
2. **No `< 512` weapon cap in Rust:** `0x0047cb50` has no 512-row write bound (the 690-line loose `武器图形类型表.txt` overflows rows 512..688 into the dead `+0x5c940` mount buffer while `0x005f0670` rejects `index >= 512`). Rust resolves weapons by name with dynamic bounds so all 689 rows resolve.
3. **Optional `普通npc坐骑类型表.txt` load:** Because `settings.pak`-only test fixtures lack `普通npc坐骑类型表.txt`, `NpcResRegistry::load_from_vfs` must load it optionally (`if let Ok(...)`).

**Reproduce:**

~~~powershell
$p = "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x47b881 --stop-address=0x47b8a0 $p
objdump -d -M intel --start-address=0x47ba00 --stop-address=0x47bb53 $p
objdump -d -M intel --start-address=0x4fb2d0 --stop-address=0x4fb2f0 $p
objdump -d -M intel --start-address=0x5f2540 --stop-address=0x5f2890 $p
objdump -d -M intel --start-address=0x5f3430 --stop-address=0x5f3625 $p
~~~
