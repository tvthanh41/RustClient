# Evidence: Cosmetics, DDS `.spr` Pipeline & 3D UI Preview Widgets Contract (`R-15B`)

- **Date:** `2026-12-16`
- **Sources:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`19,681,280` bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`), `D:\Games\Volam\Client-2021-Offline-Original\represent3.dll` (`1,379,840` bytes, SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`), `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` (`15` PAKs: `font, image, maps, music, resource, script, settings, settings_c, shiina, sound, spr, ui, uimage, update, update_c`), RustClient workspace @ `2ea8aaf` (`feat/FEAT-23-full-legacy-parity`)
- **Confidence:** `observed` (disassembly of `z_unpacked.exe`, PAK corpus/hash inspection, Rust workspace source audit); `derived` for task boundary assignments
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  objdump -d -M intel --start-address=0x0049a3c0 --stop-address=0x0049ac50 $exe
  objdump -d -M intel --start-address=0x004fb180 --stop-address=0x004fb660 $exe
  objdump -d -M intel --start-address=0x005c150e --stop-address=0x005c1800 $exe
  objdump -d -M intel --start-address=0x00650416 --stop-address=0x00650520 $exe
  objdump -d -M intel --start-address=0x00763be0 --stop-address=0x00764760 $exe
  objdump -d -M intel --start-address=0x00761d8b --stop-address=0x00761ef0 $exe
  ```
- **Used by:** `R-15B`, `TASK-07-11-01`, `TASK-07-11-02`, `TASK-07-11-03`, `TASK-07-11-04`, `TASK-10-19-01`, `TASK-10-19-02`, `TASK-15-46-01`, `TASK-15-46-02`, `TASK-15-46-03`

---

## 1. Resolved Unknowns

| Unknown | Status | Resolution |
| :--- | :---: | :--- |
| **`U-GAP-6` (final cosmetics/DDS/3D-UI-preview slice)** | **Resolved** | **100% CLOSED across `R-15A` + `R-15B`.** All 6 claims validated against `z_unpacked.exe`, `represent3.dll`, shipped 2021 `data/*.pak`, and workspace @ `2ea8aaf`. Claim 6's 16 hero body-part tables are refuted (already dynamically loaded); `portrait.ini` is confirmed absent from all 15 shipped PAKs; `packed_23` and `extra_slots`/`mount_aura_*` legacy schemas are corrected to `weapon_effect_active_info.txt` and `DecorateEffectInfo.ini`. |
| **`U-2` (`3d-skinning-material-and-player-equip-sync.md` §6 `S2C 0x34` tag `0x0b` / `extra_slots`)** | **Resolved** | `extra_slots[0..6]` (`S2C 0x24` / `S2C 0x34` tag `0x0b`, `0x4a9a60 -> 0x4fb180 -> 0x5f19d0`) are NOT cloak meshes; they store `3 x 2` decorative `.3e` effect slots formatted via `0x8fb000..0x8fb040` as `Cap_%d`, `Cloth_%d`, `Foot_%d` in `\settings\npcres\DecorateEffectInfo.ini` (`0xfddb46aa`). |

---

## 2. Claim Validation Summary

| Claim | Verdict | Key Anchors |
| :--- | :--- | :--- |
| **Claim 1** — `decode_dds` has 0 production callers | **Confirmed** (with PAK corpus nuance) | `crates/jx2-render/src/spr.rs:570-649, 658-778`; 2021 PAK census: `4,355` `.spr` sampled (`0` DDS `.spr`, `0` `.dds`). |
| **Claim 2** — 4 DDS `.spr` rejection sites | **Confirmed** | `world_renderer.rs:1335-1341, 1363-1370`; `jx2-ui/src/render/sprites.rs:214-217`; `jx2-render/src/scene.rs:59-73`. |
| **Claim 3** — `decoded_mantle`/cloak/wings/`mount_aura_*` unrendered | **Confirmed** (with major legacy schema corrections) | `z_unpacked.exe` `0x49a3c0 -> 0x49ab70 -> 0x4fb590`, `0x4a9a60 -> 0x4fb180 -> 0x5f19d0`, `0x5c150e`, `0x8fb000..0x8fb060`. |
| **Claim 4** — `RolePreviewRenderer` partial + 3× `NpcResRegistry` duplication | **Confirmed** (plus F3 live-equip bug) | `role_preview.rs:247-261, 335, 350, 524-595`; `main.rs:62-63, 455, 684`; `jx2-world/src/render_bridge.rs:565-572`; `host.rs:4265-4317`. |
| **Claim 5** — 3D UI preview widgets unimplemented | **Partially Confirmed** | `WndNpcView` exists in `jx2-ui` with 0 prod callers; `KWndModel`/`KWndModel_Dice`/`KWndEffect` absent in `jx2-ui`; `KUiIbPreview`/F3 `PetView` lack 3D renderers in `jx2-screens`. |
| **Claim 6** — 16 hero body-part tables & `portrait.ini` unreferenced | **Partially Confirmed** (`16` tables **Refuted**; `portrait.ini` **Confirmed**) | `npcres.rs:703-728` loads all 16 tables dynamically; `portrait.ini` (`0x650416`) has `0` hits in all 15 shipped PAKs. |

---

## 3. Claim 1 & Claim 2 — DDS `.spr` Pipeline, 2021 PAK Corpus Census & 4 Rejection Sites

### 3.1 Workspace DDS Implementation Status (`observed`)

- `SprFile::external_dds_path` (`crates/jx2-render/src/spr.rs:570-599`) and `SprFile::decode_external_dds_frame` (`:602-649`) and `decode_dds` (`:658-778`, supports DXT1/DXT3/DXT5 and 24/32-bit RGB/RGBA) have **0 external production callers** across `crates/` (4 unit tests only).

### 3.2 Shipped 2021 PAK Corpus Census (`observed`)

Sampled across shipped PAKs in `D:\Games\Volam\Client-2021-Offline-Original\data\`:

| PAK | Sampled `.spr` (`bNewSpr == 0`) | DDS `.spr` (`bNewSpr != 0`) | Standalone `.dds` |
| :--- | ---: | ---: | ---: |
| `ui.pak` (491 entries) | — | `0` | `0` |
| `uimage.pak` (3,679 entries) | — | `0` | `0` |
| `spr.pak` (211 entries) | — | `0` | `0` |
| `image.pak` (27,245 entries) | — | `0` | `0` |
| `resource.pak` (3,570 entries) | — | `0` | `0` |
| `maps.pak` (68,865 entries) | — | `0` | `0` |
| `update_c.pak` (17,182 entries) | — | `0` | `0` |
| `shiina.pak` (1,385 entries) | — | `0` | `0` |
| **Total sampled** | **`4,355`** | **`0`** | **`0`** |

**Nuance:** Shipped 2021 content contains `0` DDS-atlas `.spr` and `0` standalone `.dds` files. Wiring a unified `decode_frame_with_vfs` seam closes all 4 rejection sites cleanly for completeness/legacy compatibility without adding unneeded 16-bit or DX10 DDS bloat.

### 3.3 The 4 DDS `.spr` Rejection Sites (`observed`)

| # | Workspace Anchor | Current Behavior | Required Seam |
| :---: | :--- | :--- | :--- |
| 1 | `crates/jx2-screens/src/world_renderer.rs:1335-1341` (`resolve_spr_frame_raw`) | `.filter(\|s\| s.frame_count() > 0 && !s.is_dds_spr())` rejects DDS `.spr` | Call unified `SprFile::decode_frame_with_vfs`; pass optional path/stem if known. |
| 2 | `crates/jx2-screens/src/world_renderer.rs:1363-1370` (`resolve_spr_frame_gbk`) | `.filter(\|s\| s.frame_count() > 0 && !s.is_dds_spr())` rejects DDS `.spr` | Call unified `SprFile::decode_frame_with_vfs` with `spr_path`. |
| 3 | `crates/jx2-ui/src/render/sprites.rs:214-217` (`PakSpriteSource::frame`) | `if sprite.is_dds_spr() { return None; }` | Call unified seam; resolve optional path/stem from `spr_hash` archive entry name when available. |
| 4 | `crates/jx2-render/src/scene.rs:59-73` (`decode_terrain_tile`) | Calls `spr.decode_frame(frame_idx)`, which fails for `is_dds_spr()` | Call unified seam; resolve optional path/stem from `key.path_hash` archive entry name when available. |

Sites 3 and 4 take only a `u32` hash and require optional path/stem resolution from archive entry metadata for external `.dds` loading.

---

## 4. Claim 3 — `decoded_mantle`, `extra_slots`, `mount_aura_*`, Wings & `weapon_effect_active_info.txt`

All decoded fields (`WorldEntity::decoded_mantle`, `equipment.extra_slots`, `WorldState::mount_aura`) have **0 production render callers** in `crates/`; `wings` has **0 decoders and 0 renderers**.

### 4.1 Exact Legacy Contracts (`z_unpacked.exe`, `observed`)

| Rust Field / Concept | Legacy VA Chain | Exact Legacy Semantics | Data Table / Slots |
| :--- | :--- | :--- | :--- |
| `packed_23` / `WorldEntity::decoded_mantle` | `0x49a3c0 -> 0x49ab70 -> 0x4fb590` | **NOT a cloth mantle mesh.** Resolves **Weapon Effect Active** and attaches the `.3e` effect to `KNpcRes+0xe64` (`0x4fb590`). | `\settings\weaponeffect\weapon_effect_active_info.txt` (`0x5c150e`: `WeaponDetailType`, `ActiveAniOnHorse`, `ActiveAniNotOnHorse`, `ActiveSoundDelay`, `ActiveEffectDelay`, table at `0xb8aef0`). |
| `equipment.extra_slots[0..6]` (`S2C 0x24` / `S2C 0x34` tag `0x0b`) | `0x4a9a60 -> 0x4fb180 -> 0x5f19d0` | **NOT a cloak.** Stores `3 x 2` decorative `.3e` effect slots (`kind = 0..2`, `slot = 0..1`), formatted via `0x8fb000..0x8fb040` as **`Cap_%d`, `Cloth_%d`, `Foot_%d`**. Resolves `U-2`. | `\settings\npcres\DecorateEffectInfo.ini` (`0xfddb46aa`, parsed by `TASK-07-10-03`). |
| `WorldState::mount_aura` (`S2C 0x24` `+0xc3..+0xc7`) | `0x8fb060` | Mount aura decorative `.3e` effect slot formatted as **`Horse_%d`**. | `\settings\npcres\DecorateEffectInfo.ini` (`0xfddb46aa`, parsed by `TASK-07-10-03`). |
| Wings (`翅膀`) | `0` hits in `z_unpacked.exe` and `represent3.dll` | **No separate wing subsystem.** Any wing visual is data-driven via `DecorateEffectInfo.ini` / `DecorateModelInfo.ini` slots. | — |

---

## 5. Claim 4 — `RolePreviewRenderer`, 3× `NpcResRegistry` Duplication & F3 Live-Equip Bug

### 5.1 `RolePreviewRenderer` Gaps (`observed`)

- `RolePreviewTarget` and `load_target_models` (`crates/jx2-screens/src/role_preview.rs:247-261, 524-595`) load ONLY `[Leg, Body, Head]` (and `CreateRole` body only). Missing:
  - Weapon sockets `S_HL`/`S_HR` (main/off-hand).
  - Mount model/socket.
  - `Cap_%d`, `Cloth_%d`, `Foot_%d`, `Horse_%d` decorative `.3e` effects from `DecorateEffectInfo.ini`.
  - `role_resource.ini` `[3DEffect]` ground ring (`脚底光环.3e`).
- `RoleResourceConfig::{role_detail_height, role_detail_scale, model_pos_*}` have **0 production readers** (`compute_role_preview_viewport` reads `[ModelPos]` from the screen layout INI instead).
- **3× `NpcResRegistry::load_from_vfs` duplication:**
  1. `crates/jx2-screens/src/role_preview.rs:350` (`RolePreviewRenderer::new`, invoked by `main.rs:684` for `role_preview_renderer`)
  2. `crates/jx2-screens/src/main.rs:455` (`f3_paperdoll_renderer`, `RolePreviewRenderer::new`)
  3. `crates/jx2-world/src/render_bridge.rs:565-572` (`WorldRenderBridge::new` -> `load_npc_registry` -> `NpcResRegistry::load_from_vfs`)
- **F3 Tab 0 live-equip bug:** `crates/jx2-screens/src/host.rs:4265-4317` builds the F3 preview target from the static Bishop `cached_role` instead of live `local_entity.equipment.ids` (`S2C 0x34`), so equipment changes do not refresh the F3 paperdoll.

---

## 6. Claim 5 — 3D UI Preview Widgets (`Partially Confirmed`, `observed`)

| Widget / Screen | Legacy Anchor | Workspace State |
| :--- | :--- | :--- |
| `KWndNpcView` | `WndClass::WndNpcView`, `Behavior::ModelView` | Exists in `jx2-ui` (`model_view.rs`, `set_model_view`) with **0 production callers** in `jx2-screens`; F3 splices `F3_PAPERDOLL_TEXTURE_ID` directly in `crates/jx2-ui/src/item_screen.rs:3164-3196`. |
| `KWndModel` | vtable `0x89cde4`; `Init 0x764660` (`MeshFile`, `MtlFile`, `AniFile`, `DefaultAni`, `Scale`, `Rotate`, `Translate`, `CameraPos`, `CameraLookAt`); `Paint 0x764310` | **0 implementation** in `jx2-ui` (`WndClass::Unknown`). |
| `KWndModel_Dice` | vtable `0x89cc7c`; `Init 0x763be0` (`RollAni_%d`) | **0 implementation** in `jx2-ui`. |
| `KWndEffect` | `0x761d8b` (`AniPath`, `AniSpeed`); deferred from `R-05B` `TASK-10-18` | **0 implementation** in `jx2-ui`. |
| `KUiIbPreview` | vtable `0x892484`; `\ui\第三版\IB_试衣间.ini` (`0xe497f5d8`); `0x6bf44d` loads `\ui\common\role_resource.ini` `ActionNormal`/`ActionSelected` | 2D layout shell tasked in `R-01` `TASK-15-26`; **0 3D renderer** in `jx2-screens`. |
| F3 Tab 2 `PetView` | RTTI `0x89529c` | Hidden in `item_screen.rs:867, 886` (`PetView`, `TabPage_2_PetViewBg`); `host.rs:12524` gates preview inputs to `tab == 0`; **0 3D renderer** in `jx2-screens`. |

---

## 7. Claim 6 — 16 Hero Body-Part Tables (REFUTED) & `portrait.ini` (CONFIRMED Absent)

### 7.1 16 Hero Body-Part Tables — REFUTED (`observed`, catalog false positive)

- All 16 tables (`{标准男,魁梧男,性感女,娇小女}主角{头部,躯体,下身,坐骑}.txt`) are present in `settings/shiina/update_c.pak`, listed in `settings.pak:\settings\npcres\人物类型.txt`, and **already dynamically loaded** by `NpcResRegistry::load_from_vfs` (`crates/jx2-render/src/npcres.rs:703-728`).
- The catalog's string-grep flagged them as unreferenced only because Rust builds the path dynamically from `entry.{head,body,leg,mount}_table` instead of embedding literal filenames.

### 7.2 `\settings\portrait.ini` — CONFIRMED Absent in Code AND Shipped 2021 PAKs (`observed`)

- `z_unpacked.exe` loads `\settings\portrait.ini` at `0x650416` (caller `0x622f46`), parsing `[Main]` `Count`, `Width`, `Height` plus numbered `Image=` entries.
- The file has **0 hits across all 15 shipped `data/*.pak` archives** and 0 references in `crates/`.
- Implementation requires an **optional** parser with graceful fallback when the file is absent (never fail/panic on missing `portrait.ini`).

---

## 8. Task Allocation (`derived`)

| Task | Feature | Scope |
| :--- | :--- | :--- |
| [`TASK-07-11-01`](../tasks/FEAT-07/Task-07-11-01.md) .. [`TASK-07-11-04`](../tasks/FEAT-07/Task-07-11-04.md) | `FEAT-07` | Unified `SprFile::decode_frame_with_vfs` + 4 rejection sites (`01`); `weapon_effect_active_info.txt` + optional `portrait.ini` (`02`); `packed_23` + `Cap/Cloth/Foot/Horse` `DecorateEffectInfo` wiring (`03`); shared `Arc<NpcResRegistry>` (`04`). |
| [`TASK-10-19-01`](../tasks/FEAT-10/Task-10-19-01.md) .. [`TASK-10-19-02`](../tasks/FEAT-10/Task-10-19-02.md) | `FEAT-10` | Register `KWndModel`, `KWndModel_Dice`, `KWndEffect` classes + `ModelViewSpec`/`EffectViewSpec` parsers (`01`); wire `UiTree::effect_view_states`, `OpenScreen::set_model_view`/`set_effect_view`, and `EffectView` `ExternalQuad` emission (`02`). |
| [`TASK-15-46-01`](../tasks/FEAT-15/Task-15-46-01.md) | `FEAT-15` | Upgrade `RolePreviewRenderer` (weapons, mount, cosmetics, `[3DEffect]`, `ActionSelected`) and live F3 Tab 0 equipment sync. |
| [`TASK-15-46-02`](../tasks/FEAT-15/Task-15-46-02.md) | `FEAT-15` | Migrate F3 Tab 0 to `KWndNpcView` (`set_model_view`) and wire F3 Tab 2 `TabPage_2_PetView` 3D preview. |
| [`TASK-15-46-03`](../tasks/FEAT-15/Task-15-46-03.md) | `FEAT-15` | Wire `KUiIbPreview` (`0xe497f5d8`) 3D try-on and generic `KWndModel`/`KWndModel_Dice`/`KWndEffect` preview bindings. |


---

## Decision — 2026-12-27 — `TASK-07-11-04`: Stale `tick_tests.rs` unknown-opcode fixture

- **Decision:** Update `crates/jx2-world/tests/tick_tests.rs:605-609` in `TASK-07-11-04` to feed the sole remaining `ServerPacket::RawUnknown` wire frame `&[0xa6, 5, 0, 0, 0, 0]` (`S2cOpcode::MailOperation`, 6-byte variable frame) instead of `&[0x78]`, because `0x78` (`S2cOpcode::TongBaseRefresh`, Fixed 1 B) was registered by `TASK-05-18-01`.
- **Alternatives:**
  1. Leave `tick_tests.rs` untouched and waive the `Done when` requirement (`cargo test -p jx2-world --test tick_tests`) — rejected because `tick_tests` is an explicit `Done when` check and the test's premise (`0x78` unknown) was invalidated by an upstream completed task.
  2. Use an out-of-table opcode such as `0xFE` — rejected because `validate_s2c_frame` rejects opcodes outside `0x20..=0xac` as `error_count` rather than `unknown_s2c_opcodes` (`ServerPacket::RawUnknown`).
  3. Call `apply_decoded_server_packet(&ServerPacket::RawUnknown { .. })` directly — rejected because it bypasses `ProtocolDispatcher::decode_s2c` and therefore does not increment `unknown_s2c_opcodes`.
- **Rationale:** `0xa6` (`MailOperation`) is the only remaining `0x20..=0xac` slot hitting `ServerPacket::RawUnknown` until `TASK-05-18-03`; updating the test fixture keeps the exact `feed_network_frame -> decode_s2c -> unknown_s2c_opcodes + 1 -> returns false` contract intact and unblocks `TASK-07-11-04` without touching production code.


---

## Decision — 2026-12-29 — `TASK-15-46-02`: Normal NPC animation loading, pet view rect gating, and RoleImg geometry assertions

- **Decision:**
  1. For `RolePreviewTarget::NpcTemplate` in `RolePreviewRenderer::load_target_models`, parse `resolved.ani_path` directly via `read_vfs_gbk` + `AnimationSetFile::parse` and bind `resolved.clip_name` (falling back to `set.clips.first()`), rather than calling `load_looping_animation`.
  2. In `f3_pet_view_rect`, check `TabPage_2` `HIDDEN` (the container toggled by `set_f3_tab`) and `TabPage_2_PetView`'s own `HIDDEN` / size / scissor flags; do not unhide `TabPage_2_PetViewBg` or Tab 0 `PetView`.
  3. In `f3_tab0_uses_wnd_npc_view_and_pet_view_tab2`, assert `RoleImg` `dst == role_img_rect` with `(dst.width, dst.height) == (158, 280)` (width/height 158x280, matching existing `f3_paperdoll_tests.rs` geometry) and assert `TabPage_2_PetView` class/visibility via its `Widget` and `f3_pet_view_inputs` `Some((_, _, (130, 155)))`.
- **Alternatives:**
  1. Call `load_looping_animation(vfs, &resolved.ani_path, &resolved.clip_name)` verbatim — rejected because `resolve_normal_npc` returns `ani_path` as a concrete `.Ani` file path (e.g. `\image\enemy\001\001a.Ani`, see `npcres_tests.rs:73`) and `clip_name` as a resolved GBK clip name (`站立01`), so `load_looping_animation` appends `\站立01.Ani` and fails to read.
  2. Treat `(158, 280)` in the test brief as screen `(x, y)` coordinates — rejected because `RoleImg` has size `158x280` (`f3_paperdoll_tests.rs:211` asserts `(dst.width, dst.height) == (158, 280)`), and `dst == role_img_rect` already verifies exact position and size.
- **Rationale:** Matches the live `NormalNpcResolvedRes` contract (`ani_path` is the full `.Ani` path; `clip_name` is resolved from `basic_actions` for `LogicalAction::NormalStand`), keeps `TabPage_2` container gating consistent with `f3_paperdoll_rect`'s `Main` gating, and asserts exact observable geometry without conflating width/height with `x`/`y`.
