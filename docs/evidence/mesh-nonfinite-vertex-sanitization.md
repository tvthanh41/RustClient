# Evidence: Legacy `.mesh` Non-Finite Vertex Sanitization & NPC Visual Failure Caching

- **Binary:** `represent3.dll` (`1,379,840` bytes, SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`) and `z_unpacked.exe` (`19,681,280` bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`)
- **PAK Assets:** `shiina.pak:\settings\npcs.txt` (`621,395` B, SHA-256 `2d61bb7a0cddbacbc56c52c9dc8982565e6442e7535e544da6412a59b5f2196a`), `image.pak:\image\enemy\022\022.mesh` (`84,338` B, hash `0xdc82769c`, SHA-256 `7c49a4e2ae4d0bcdb0e00d24c91215f1101f0a280c46296082ad05c6e32c2d89`), `image.pak:\image\player\f2_hd_mod027.mesh` (SHA-256 `823af4c8c81826f6fc1a50dcaa4f099e5e402d7a342654a413bdf5c670f9f64c`), `image.pak:\image\player\f2_hd_mod028.mesh` (SHA-256 `0f3bfcb042a9bf47150635b4a61fc95f3f57a6454ce689ab52bd448824b1b7f0`)
- **Date:** 2026-12-11
- **Confidence:** `observed` (live log, PAK binary inspection, Rust loader trace, and PE disassembly)
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  $dll = "D:\Games\Volam\Client-2021-Offline\represent3.dll"
  objdump -d -M intel --start-address=0x1000e010 --stop-address=0x1000e0d5 $dll
  objdump -d -M intel --start-address=0x1000ea70 --stop-address=0x1000ebd0 $dll
  objdump -d -M intel --start-address=0x005f02ef --stop-address=0x005f04b0 $exe
  ```
- **Used by:** [TASK-22-66A](../tasks/FEAT-22/Task-22-66A.md), [TASK-22-66B](../tasks/FEAT-22/Task-22-66B.md)

---

## 1. Live Log & End-to-End Trace (`Đãng Đao Khách` & `Đao Khách`)

1. **Live session log (`D:\Games\Volam\Client-2021-Offline-Original\logs\jx2-client.log`):**
   - `257×` `WARN jx2_world::render_bridge: visual resource load failed ... error=NPC '荡刀客': invalid geometry: non-finite uv at vertex 349 lane 0: NaN`
   - `165×` `WARN jx2_world::render_bridge: visual resource load failed ... error=NPC '刀客': invalid geometry: non-finite uv at vertex 349 lane 0: NaN`
2. **Template & `NpcRes` resolution (`shiina.pak`):**
   - `\settings\npcs.txt` row 69: raw TCVN3 col 0 `b'\xa7\xb7ng \xa7ao Kh\xb8ch'` (`Đãng Đao Khách`), `g_FileName2Id` hash `0xd2173ea0`, col 10 `NpcResType = "荡刀客"`. Row 67 (`Đao Khách`, hash `0x9996eb72`, `NpcResType = "刀客"`). Lookup succeeds; overhead nameplate renders from `WorldEntity` independently of 3D model loading.
   - `人物类型.txt` row 62 (`\image\enemy\022`, scale `60%`); `普通npc资源.txt` row 58 (`022.mesh`, `022c.Mtl`, `022c.Ani`, socket `022c`, weapon `WQ022c`).
3. **`.mesh` binary defect (`image.pak:\image\enemy\022\022.mesh`):**
   - Header: `num_vertices = 638`, `num_faces = 564` (`552` `material_id = 0`, `12` `material_id = 1`), `num_subsets = 2`, `num_bones = 23`, `num_sockets = 2` (`022a`, `022c` on `Bip01 R Hand`).
   - Section offsets: `pos=0x114`, `norm=0x1f00`, `diff=0x0`, `uv1=0x3cec`, `idx=0x5ad8`, `attr=0x754c`, `bone=0x7e20`.
   - Six vertices (`349, 350, 351, 361, 362, 363`, used by faces `44` and `103` in `material_id = 0`) have valid finite positions, normals, and bone weights, but raw 12-byte `[u, v, w]` entries at file offsets `0x4d48, 0x4d54, 0x4d60, 0x4dd8, 0x4de4, 0x4df0` are `fe ff ff ff  fe ff ff ff  00 00 00 00` (`u = qNaN`, `v = qNaN`, `w = 0.0`).
   - All downstream assets (`022c.Mtl` `1,028` B SHA-256 `d7e31bed5e808003bbca1919fa37c9e4566ed5d905354e60873456073b789f8b`, `mon_tex022c.tga` `128×128`, `mon_tex022aw.tga` `32×32`, `022c.Ani` `345,026` B SHA-256 `045975f2f1557d0a5f3804c9f9bc73413900c5077c29a2b2ad61cc0075371ef3` with 7 valid clips, and `WQ022c.mesh`/`WQ022c.mtl`) are 100% valid.
4. **Rust rejection chain:** `MeshFile::parse` (`crates/jx2-render/src/mesh.rs`) preserves raw `NaN` floats → `NpcVisualCache::mesh` → `validate_geometry_finite` → `mesh_nonfinite_reason` (`crates/jx2-world/src/visual_validation.rs`) rejects the entire mesh → `WorldRenderBridge::reconcile_active_entities` (`crates/jx2-world/src/render_bridge.rs`) removes the visual while `collect_scene_inner` still emits the nameplate.

---

## 2. Legacy Binary Contracts (`represent3.dll` & `z_unpacked.exe`)

| Binary / VA Range | Observed Behavior |
| :--- | :--- |
| `represent3.dll 0x1000e010..0x1000e0ce` | Validates only `'HSEM'` magic at `+0x54` (`0x1000e071`) and non-zero `pos_offset` (`+0x9c`), `uv1_offset` (`+0xa8`), `index_offset` (`+0xb4`) (`0x1000e095..0x1000e0b4`). |
| `represent3.dll 0x1000eb08..0x1000ebb2` | Fills D3D9 VB (`FVF = 0x112`, 32 B stride): raw 3-DWORD `pos` (`0x1000eb2c..0x1000eb4b`), raw `fld`/`fstp` `u,v` (`0x1000eb4e..0x1000eb7d`), raw `normal` (`0x1000eb81..0x1000ebad`) — **zero `NaN`/`Inf` rejection**. |
| `z_unpacked.exe 0x005f0353..0x005f04af` | Normal-NPC (`type >= 4`) loader calls `LoadMesh` (`0x005f03aa`), `LoadMtl` (`0x005f040e`), `LoadAni` (`0x005f046e`); any `0` return jumps to `0x005f0479`, freeing the `IModel` and zeroing `[this+0x150]` (no missing-`.ani` fallback). |

---

## 3. Full PAK Corpus Census (`3,861` `npcs.txt` Rows, `4,412` Unique `.mesh` Files)

| Class | Scope & Counts | Root Cause & Disposition |
| :--- | :--- | :--- |
| **Class A (`CRITICAL`, Rust bug)** | **Normal NPCs (`1` `.mesh`, `3` `npcres` entries):** `022.mesh` (`刀客`, `中级刀客`, `荡刀客`, 6 referenced `NaN` UV vertices).<br>**Player Heads (`2 / 2,973` `.mesh`):** `f2_hd_mod027.mesh`, `f2_hd_mod028.mesh` (`性感女主角头部.txt` rows 33–34, IDs 31–32) contain **8 unreferenced vertices** (`19,20,21,38,55,56,57,72`, 0 faces) with `0xffffffff` `NaN` positions.<br>**Weapons (`567`) / Mounts (`6`):** `0` `NaN` meshes. | **Sanitize in `MeshFile::parse` (`TASK-22-66A`):** replace non-finite `uv` → `0.0`, non-finite `normal` → `[0.0, 1.0, 0.0]`, non-finite `bone_weight` → `0.0` before normalization, and non-finite `position` on **unreferenced** vertices → `[0.0, 0.0, 0.0]`. Keep non-finite **referenced** positions rejected by `mesh_nonfinite_reason`. |
| **Class B (`MEDIUM`, Rust bug)** | `422×` repeated `WARN` log lines and continuous PAK re-decompression on stance transitions (`Stand`/`Walk`/`Run`/`Attack`/`Hurt`) for failing NPCs. | **`FailedVisualEntry` key (`TASK-22-66B`):** `WorldRenderBridge` keys `FailedVisualEntry` by `request_key` (including `action`), bypassing `MAX_VISUAL_LOAD_ATTEMPTS` on every action change. Suppress retries across actions for action-independent failures (`display_type` key). |
| **Class C (Legacy Data Parity)** | `335 / 2,577` `普通npc资源.txt` entries (`294 / 3,832` templates): `63` empty mesh (`maptrap1..8`/ambient), `1` `.3e` in mesh cell (`切换.3e`, `U-22-1`), `170` missing `.mesh` (incl. `37` intentional `透明人*`), `74` missing `.mtl`, `5` missing `.ani` (`恶狼`, `白鸦`, `浪人`, `普通泼妇`, `透明人打不动` + `中级刀客` `022b.Ani`). | Matches `z_unpacked.exe 0x005f0353..0x005f04af` (`0` MTL parse errors across `1,194` NPC / `576` weapon / `3,427` player MTLs; `0` ANI parse errors across `1,042` NPC ANIs; `0` bone count > `192`). |
