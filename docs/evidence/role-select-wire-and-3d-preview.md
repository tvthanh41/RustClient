# Evidence: Role Select 88-Byte Wire Map, Card Rules, `$PrefixText`, Delete Role (`C2S 0x22`) & 3D Preview

- **Binary / Artifacts:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - `D:\Games\Volam\Client-2021-Offline-Original\data\{shiina,update_c,image,update}.pak` (`0xfb1b47c4`, `0xa88348cf`, `0x9080eb56`)
- **Date:** 2026-12-07
- **Confidence:** `observed` (x86 disassembly of `z_unpacked.exe`, PAK INI/asset extraction, Rust source inspection)
- **Reproduce:**
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x00628440 --stop-address=0x00629a60 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x0065b3b0 --stop-address=0x0065fa90 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
- **Used by:** [TASK-22-10](../tasks/FEAT-22/Task-22-10.md), [TASK-22-10-01](../tasks/FEAT-22/Task-22-10-01.md), [TASK-22-11A](../tasks/FEAT-22/Task-22-11A.md), [TASK-22-11B](../tasks/FEAT-22/Task-22-11B.md), [TASK-22-11C](../tasks/FEAT-22/Task-22-11C.md), [TASK-22-12](../tasks/FEAT-22/Task-22-12.md), [TASK-22-13](../tasks/FEAT-22/Task-22-13.md), [TASK-22-22A](../tasks/FEAT-22/Task-22-22A.md), [TASK-22-22B](../tasks/FEAT-22/Task-22-22B.md), R-15B, TASK-15-46-01..03

---

## 1. `BishopRoleEntry` Exact 88-Byte Wire Map (`z_unpacked.exe`)

Source functions: `KLogin::ProcessRoleList` (`0x00629970..0x00629a5f`, header `0x0b` B, count at `buf[0x0a]` clamped `0..=12`, wire stride `0x58` = 88 B, internal `KRoleChiefInfo` stride `0x38` = 56 B), `KUiSelPlayer::UpdateRoleList` (`0x0065f580..0x0065fa80`), `KUiSelPlayer::SelectRole` (`0x0065dd80..0x0065df69`), `KUiSelPlayer::GetPartModelPath` (`0x0065e6f0..0x0065e805`), `KUiSelPlayer::OnEnter` (`0x0065d4b0..0x0065d503`).

| Wire Offset | Size | Type | `KRoleChiefInfo` | Meaning & Consumer VA |
| :--- | :--- | :--- | :--- | :--- |
| `0x00..0x20` | 32 | `[u8; 32]` | `+0x00` | `name`: NUL-terminated TCVN3/ASCII (`0x6299d9`, `0x65f68b` -> `Name0..2`) |
| `0x20` | 1 | `u8` | `+0x20` | `body_type` (`0`=ManNormal, `1`=ManStrong, `2`=WomanSexy, `3`=WomanAmoretto; `0x6299e9`, `0x65f813`, `0x65e71a`) |
| `0x21` | 1 | `u8` | `+0x22` | `level` (zero-extended `movzx` at `0x6299f0` -> `Level0..2` at `0x65f6ae`) |
| `0x22` | 1 | `u8` | `+0x24` | `route` (`0..=32` indexed into `g_RouteNames` at `0x0096a2a8` stride 256 at `0x65f6a9..0x65f6b6`; mapped to `FactionBg` `0..=10` via `0x008fc978`) |
| `0x23` | 1 | `u8` | `+0x21` | `flags` (`0x6299fe`): bit `0x01` = Frozen (`Freeze0..2` shown at `0x65f7f7`; blocks enter at `0x65d4ef`); bit `0x04` = Pending Delete (`SelDeleteRoleTip` shown at `0x65def8`) |
| `0x24..0x26` | 2 | `u16` LE | `+0x26` | `head_res_id` — base Head part row index (`0x629a05`, `0x65f77a`) |
| `0x26..0x28` | 2 | `u16` LE | `+0x28` | `body_res_id` — base Body/Armor part row index (`0x629a0d`, `0x65f77f`) |
| `0x28..0x2a` | 2 | `u16` LE | `+0x2a` | `leg_res_id` — base Leg/Pants part row index (`0x629a15`, `0x65f784`) |
| `0x2a..0x2c` | 2 | `u16` LE | `+0x2c` | `coat_head_res_id` — outerwear Head part row index (`0x629a1d`, overrides base when non-zero & coat visible at `0x65e74f..0x65e766`) |
| `0x2c..0x2e` | 2 | `u16` LE | `+0x2e` | `coat_body_res_id` — outerwear Body part row index (`0x629a25`) |
| `0x2e..0x30` | 2 | `u16` LE | `+0x30` | `coat_leg_res_id` — outerwear Leg part row index (`0x629a2d`) |
| `0x30..0x32` | 2 | `u16` LE | `+0x32` | `extra_res_id` (`0x65f7b8`) |
| `0x32..0x54` | 34 | `[u8; 34]` | — | Skipped by client `ProcessRoleList` |
| `0x54..0x58` | 4 | `u32` LE | `+0x34` | `last_login_or_delete_time` (`time_t` UNIX seconds; `0x629a3d`; if `!= 0`, formatted `%d-%d-%d %02d:%02d` at `0x65f6e5..0x65f765` -> `LoginOrDeleteTime0..2`) |

- **Role card `Level0..2` format (`0x009638a8`):** `"{route_name} \ncấp {level}"` (TCVN3 `b"%s \nc\xcap %d"`).
- **`g_RouteNames[0..=32]` (`0x0096a2a8`, stride 256, TCVN3 -> UTF-8):**
  `0` Vô môn phái, `1` Thiếu Lâm, `2` Thiếu Lâm Đao, `3` Thiếu Lâm Trượng, `4` Thiếu Lâm Quyền, `5` Đường Môn, `6` Đường Môn Châm, `7` Nga My, `8` Nga Mi Kiếm, `9` Nga Mi Đàn, `10` Cái Bang, `11` Cái Bang Quyền, `12` Cái Bang Bổng, `13` Võ Đang, `14` Võ Đang Kiếm, `15` Võ Đang Bút, `16` Dương Môn, `17` Dương Gia Thương, `18` Dương Gia Cung, `19` Ngũ Độc, `20` Ngũ Độc Tà Hiệp, `21` Ngũ Độc Cổ Sư, `22` Côn Lôn, `23` Côn Lôn, `24` Minh giáo, `25` Thánh Chiến, `26` Trận Binh, `27` Huyết Nhân, `28` Thúy Yên, `29` Vũ Tiên, `30` Linh Nữ, `31` Nhậm Hiệp, `32` Kiếm Tôn.
- **`RouteToFaction[0..=32]` (`0x008fc978`):** `[0, 1, 1, 1, 1, 5, 5, 3, 3, 3, 4, 4, 4, 2, 2, 2, 6, 6, 6, 7, 7, 7, 8, 8, 9, 9, 9, 9, 10, 10, 10, 5, 8]`.

---

## 2. Role Card Limits, Auto-Select, Paging, `C2S 0x21`, & `C2S 0x22` Delete Role

- **`New` button limit (`KUiSelPlayer::UpdateRoleList` `0x0065fa10..0x0065fa22`):** `cmp word [esi+0x57a8], 3; setl dl` -> `New` is enabled whenever `role_count < 3` (not `roles.is_empty()` as in `role_select.rs:239,351,413`). `KLogin::CreateRole` (`0x00628471`) allows up to `12` (`0x0c`).
- **Auto-select, `Ok`, & Paging:**
  - `0x0065f5b3..0x0065f5da`, `0x0065f884..0x0065f8e0`: automatically selects last-used or slot `0` when roles arrive, sets `ImgSelected`, and loads 3D preview.
  - `0x0065fa53..0x0065fa80`: `Ok` disabled when no role selected (`roles.is_empty() || selected_name.is_none()`).
  - `0x0065f974`, `0x0065e099..0x0065e0d9`: `ScrollUp`/`ScrollDown` hidden when `roles.len() <= 3`; scrolling pages by 3 and updates `RoleIndex0..2` `$Label` to `(page * 3 + slot + 1)`.
- **`C2S 0x21` Create Role (`KLogin::CreateRole`, `0x00628440..0x00628505`):**
  - Body (`name.len() + 5` bytes): `[0x21, body_type (u8, 0..=3), 0x00, 0x00, name_bytes..., 0x00]`.
  - Rust `bishop_session.rs:244` currently hardcodes `BishopCreateRoleRequest::new(&name)` (`params = [3, 0, 0]`), ignoring `self.body_type`.
- **`C2S 0x22` Delete Role (`KLogin::DeleteRole`, `0x00628db0..0x00628ecc`):**
  - Fixed `0x81` (129 bytes), pre-filled with PRNG padding (`0x6282c0`):
    - `[0x00]`: `0x22` (`BISHOP_OPCODE_DELETE_ROLE`)
    - `[0x01..0x21]` (32 B): account name (`KLogin::GetAccount`, `0x628c40`)
    - `[0x21..0x61]` (64 B): password / secondary-password buffer (`rep movsd` 16 dwords at `0x628e22..0x628e2b`)
    - `[0x61..0x81]` (32 B): role name (`strncpy(..., 0x20)`, `buf[0x80] = 0` at `0x628e33..0x628e5c`).
  - **`S2C 0x22` response (`0x00629294`):** opcode `0x22`, byte `[+0x25] != 0` = success.

---

## 3. `$PrefixText` Native Rule (`Name0..2` Jammed `"Têncbtest"` Bug)

- In `0xfb1b47c4` (`SelPlayer`, `shiina.pak` off `0x24920c1`, 6,867 B), `[Name0..2]` declare `$PrefixText=Tªn` with no trailing space/colon.
- In `z_unpacked.exe`, `Name0..2` are instantiated as `KWndTextLenT<32>` (`0x0065da01..0x0065da23`), whose `KWndText::Init` (`0x0068a240`) **never reads `$PrefixText`** — only `KWndPrefixText::Init` (`0x0068b4a0`/`0x0068b71a`) reads `$PrefixText`.
- Rust `crates/jx2-ui/src/widgets/text.rs:82-88` (`text_spec`) unconditionally reads `$PrefixText` for all `WndText` widgets and formats `format!("{prefix}{main}")`, causing `"Têncbtest"`. Restricting `$PrefixText` prepending in `text_spec` to `WndClass::WndPrefixText` fixes this (`item_screen.rs:2390` already formats its prefix manually).

---

## 4. Legacy 3D Character Preview Pipeline (`role_resource.ini`, `0xfb1b47c4`, `0xa88348cf`)

- **`\ui\common\role_resource.ini` (`0x9080eb56`, `shiina.pak` off `0x1a4d6a7`, 2,337 B):**
  - `[Camera]`: `Position=0,200,-400`, `LookAt=0,130,0`
  - `[RoleDetail]`: `Height=300`, `Scale=1.9`, `ShadowHeight=225`
  - `[RoleAction]`: `ActionNormal=已建站立00`, `ActionSelected=已建站立01`
  - `[NewRoleAction]`: `ActionNormal=新建站立00`, `ActionSelected=新建站立01`
  - `[3DEffect]`: `File=\image\effect\sfx\其他\脚底光环.3e`, `Height=-150`, `Scale=1.0`
  - `[ManNormal]` / `[ManStrong]` / `[WomanSexy]` / `[WomanAmoretto]`: `AniPath` (`\Image\player\{MA_STD,MA_SUP,FM_SEX,FM_EFF}`), `MeshBody`/`MtlBody` (`\Image\player\{标准男,魁梧男,性感女,娇小女}.{mesh,mtl}`), `Width=256, Height=384`
  - `[FactionBg]`: keys `0..10` -> `\UImage\门派背景图\{小白,少林,武当,峨嵋,丐帮,唐门,杨门,五毒,昆仑,明教,翠烟}.jpg`.
- **Model assembly & render (`KUiSelPlayer` `0x0065efe0`, `0x0065e6f0`, `0x0065d280`; `KUiNewPlayer` `0x0065c2b0`, `0x0065b650`):**
  - `KUiSelPlayer` loads **3 skinned mesh parts** (`0=Head`, `1=Body`, `2=Leg`) per role from the 12 NpcRes tables at `0x008fc940` (`\settings\npcres\{标准男,魁梧男,性感女,娇小女}主角{头部,躯体,下身}.txt`), looking up 1-based TabFile row **`part_id + 2`** (`-1`/`0xffff` = empty), col 2 `.mesh` / col 3 `.mtl`, prepending `\image\player`, using `coat_*_res_id` when non-zero; animates `{AniPath}\{ActionNormal}.Ani` (`ActionSelected` on click).
  - `KUiNewPlayer` loads the 4 single-mesh preview models (`MeshBody`/`MtlBody`, `{AniPath}\{NewRoleAction.ActionNormal}.Ani`).
  - Screen anchor: `ModelPos[_01..03]` `(Left, Top, EffTop, Scale)` (`800x600`: `365,240, EffTop=360, Scale=1.8`).
  - Initial yaw `PI` (`3.1415925` at `0x0088cf54`, facing camera); `btnTurnLeft` (`+0.05` rad/tick) / `btnTurnRight` (`-0.05` rad/tick, `0x0088514c`); `VirtualBtn` double-click enters (`0x0065dfb5`).
  - Verified present in `image.pak`, `shiina.pak`, and `update.pak`: all 20 probed preview assets (`标准男/魁梧男/性感女/娇小女.{mesh,mtl}`, `MA_STD/MA_SUP/FM_SEX/FM_EFF/{新建,已建}站立00/01.Ani`, `脚底光环.3e`, `门派背景图/*.jpg`, `标准男主角{头部,躯体,下身}.txt`).


---

## Addendum (2026-12-07) — `C2S/S2C 0x22` Delete Role, `NpcRes` Row Numbering, and `0xfb1b47c4[ImgBg]`

### 1. `C2S 0x22` Delete Role (`z_unpacked.exe VA 0x00628db0..0x00628ece`, `KG_BishopD 0x423034`)
- **Total body size:** `129` bytes (`0x81`).
- **Layout:**
  - `[0x00]` (`1` B): opcode `0x22` (`BISHOP_OPCODE_DELETE_ROLE`).
  - `[0x01..0x21]` (`32` B): `Account[32]`, NUL-padded ASCII (`KG_BishopD` forces `[0x20] = 0`).
  - `[0x21..0x61]` (`64` B): `Password[64]` (`KSG_PASSWORD`) — **uppercase 32-char MD5 hex + NUL** via `Shiina.dll!?KG_EDStringToMD5String@@YAHQADQBD@Z` (`0x100c2bb0`, format `"%02X...%02X"` at `0x101008a8`), matching existing `md5_upper_hex` in `crates/jx2-protocol/src/bishop.rs:164`. When password is empty (auto-delete loop `0x00629210`), `[0x21] = 0x00`.
  - `[0x61..0x81]` (`32` B): `RoleName[32]`, NUL-padded (`buf[0x80] = 0x00`).
  - Unused tail bytes: `z_unpacked.exe` pre-fills with LCG PRNG (`0x006282c0`), while `KG_BishopD` (`0x423078..0x42308b`) NUL-terminates `[0x20]`, `[0x60]`, `[0x80]` and uses `strlen`/`strcpy`, so zero-padding in Rust is wire-compatible.

### 2. `S2C 0x22` Delete Role Result (`z_unpacked.exe VA 0x00629280..0x006293c2`, `KG_BishopD 0x429073/0x42971e/0x429cc6`)
- **Exact packet length:** `39` bytes (`0x27`).
  - `[0x00]`: `0x22`
  - `[0x25]` (`u8`): `succeeded` (`!= 0` = success, `0` = failure)
  - `[0x26]` (`u8`): `error_code` (`2` = role locked / delete disabled -> `InfoString[31]`; `0`/`1` = wrong password / delete failed -> `InfoString[20]`).
- **Client success behavior (`0x6292b0..0x62939e`):** Directly **removes** the deleted role from `m_RoleList` by matching `RoleName` and shifts remaining entries left (does NOT mark `pending_delete` and does NOT re-fetch the role list).
- **UI flow (`KUiConnectInfo::SetStatus(0x0d)`, `0x00659b74..0x00659be9`):** Shows `DelRoleBgImg`, `DelRole`, `CancelDelRole`, `Password`, `RoleName` (`InfoString[13]`), focuses `Password`. `DelRole`/Enter hashes via MD5, sends `C2S 0x22`, and transitions to `InfoString[9]` (`DeletingRole`); empty password shows error returning to `ConfirmDeleteRole`; `CancelDelRole`/Esc returns to `KUiSelPlayer`.

### 3. `NpcRes` Row Numbering (`z_unpacked.exe VA 0x0065e700..0x0065e805`, pointer table `0x008fc940`)
- `part_id == 0xFFFF` (`-1` as `i16`) => empty (`None`).
- Otherwise `KTabFile::GetString(part_id + 2, 2/3)` (1-based; line 1 is header `装备显示类型\t模型\t贴图`) maps **1:1 to 0-based `TabDocument` data row `part_id`**.
- **Row 0 is a real default mesh** (identical to row 1 in `标准男主角{头部,躯体,下身}.txt`, e.g., row 0 `m2_hd_mod001.mesh` / `m2_hd_mod001a.mtl`).
- Coat override (`0x0065e72d..0x0065e766`): when coat display is enabled and `coat_*_res_id != 0`, use coat `part_id`; else fall back to base `head/body/leg_res_id`.

### 4. `0xfb1b47c4` (`KUiSelPlayer`) `[ImgBg]` & `[ModelPos]`
- `[ImgBg]` has `;Image=` commented out in `shiina.pak`/`ui.pak` and is absent in `update_c.pak` — it is **not** an opaque full-screen blocker.
- `[ModelPos]`: `Left=365, Top=240, EffTop=360, Scale=1.8`.

---

## Addendum (2026-12-08) — `KUiSelPlayer::OnEnter` Frozen-Role Guard (`0x0065d4ef`)

- **`KUiSelPlayer::OnEnter` (`z_unpacked.exe VA 0x0065d4b0..0x0065d559`, observed via `objdump -d -M intel`):**
  - Copies selected `KRoleChiefInfo` (`0x65d4ea`) and tests `BYTE PTR [esp+0x25], 0x1` (`KRoleChiefInfo+0x21` `flags & 0x01`, frozen bit) at `0x65d4ef`.
  - When frozen (`!= 0`), skips `g_LoginLogic::SelectRole` (`0x628350` at `0x65d51b`, no `C2S 0x23` sent) and invokes `KUiConnectInfo::OpenWindow(0x29 /* 41 */, 0x3ed /* return to SelPlayer */, 0, 0)` at `0x65d4f6..0x65d548`.

---

## Addendum (2026-12-08) — Live 3D Rendering Defects (`.mtl` Block Length, Multi-Subset Alpha, Preview Yaw, Skinning Spike) & `KUiSelPlayer` Card Overflow

- **Used by:** [TASK-22-24A](../tasks/FEAT-22/Task-22-24A.md), [TASK-22-24B](../tasks/FEAT-22/Task-22-24B.md), [TASK-22-26](../tasks/FEAT-22/Task-22-26.md)
- **Confidence:** `observed` (direct binary inspection of live PAK `.mtl`/`.mesh` files in `D:\Games\Volam\Client-2021-Offline-Original\data\`, live screenshots, and Rust source)

1. **Modern/coat `.mtl` files rejected by `MaterialFile::parse` (`crates/jx2-render/src/material.rs:175-184`):**
   - Real `.mtl` files (`\image\player\f2_hd_001a.Mtl`, `f2_hd_022.Mtl`, `f1_bd_011a.Mtl`, `f2_bd_029a.Mtl`) store an in-memory struct/block size in `bytes[4..8]` (`2320` for 1 subset, `4632` for 2 subsets) while the serialized file is `380` or `744` bytes.
   - `MaterialFile::parse` fails whenever `bytes.len() < total_length`, and `RolePreviewRenderer::load_mesh_and_material` (`role_preview.rs:639`) silently converts `Err` to `None`, falling back to the 4×4 white texture. Removing the bogus `bytes.len() < total_length` check parses 100% of probed files cleanly (`cur=376/380`, `cur=740/744` ending at the 4-byte EOF marker).
2. **Multi-subset meshes & per-subset textures / `*MAP_OPACITY` blend modes:**
   - Real player meshes contain multiple subsets with distinct textures and opacity stages (e.g. `f2_hd_022.Mesh` subsets `[0, 1]`; `性感女.mesh` subsets `[0, 1, 2, 3]` with `*MAP_OPACITY` on subsets 1 & 3 even when `flags == 0x0`).
   - `EntityRenderPipeline::render_models_inner` (`entity_pipeline.rs:741-791`) and `render_scene_queue` (`entity_pipeline.rs:997-1031`) issue a single draw call over `0..mesh.indices.len()` using only one `texture_hash` and `material.subsets.first()`'s blend mode, turning alpha-masked wings/hair/ornaments into solid gray/white geometry.
   - Fix: resolve one diffuse texture hash per subset (and treat any subset having a `*MAP_OPACITY` stage or `AlphaTest`/`AlphaBlend`/`Additive` flag accordingly), and emit one indexed draw per `MeshSubset` (`subset.index_start..(subset.index_start + subset.index_count)`).
3. **Preview character facing 180° backwards (`crates/jx2-screens/src/role_preview.rs:24`):**
   - `DEFAULT_PREVIEW_YAW_RAD = PI` with camera `[0, 200, -400]` looking toward `[0, 130, 0]` (`+Z`) rotates Kingsoft meshes (which naturally face `-Z` toward the camera) 180° backwards. Setting `DEFAULT_PREVIEW_YAW_RAD = 0.0` faces the character toward the camera.
4. **Skeletal skinning diagonal vertex spike & bone palette overflow:**
   - In `Model3D::evaluate_skeletal_pose` (`crates/jx2-render/src/model.rs:235-251`), unmapped secondary/cloth bones (`FL_Bone*` — e.g. `FL_Bone03` parented to `Bip01 R Thigh` in `f2_le_mod017.mesh` with `base_transform` translation `(-9.9, 63.3, -11.1)`, or `FL_Bone02` parented to `FL_Bone01` with `(0.0, -19.7, 16.3)`) are absent from `.ani` clips and fall back to `anim_m = bone.base_transform`. Because `base_transform` is a **parent-relative local** matrix while `offset_matrix` is a **model-space** inverse bind matrix, `offset_matrix * base_transform` pulls weighted vertices toward the origin below the right foot. Unmapped bones must evaluate recursively against their parent's model-space animated matrix (`local_m * parent_anim_m` in row-vector order, or `MAT4_IDENTITY` final matrix when no animated ancestor exists).
   - Real JX2 meshes exceed `MAX_BONES_PER_PALETTE = 64` (`entity_pipeline.rs:231`, `skinned_mesh.wgsl:25`): `f2_bd_029.Mesh` has `68` bones, `f2_hd_001.Mesh`/`f2_le_001.Mesh` have `69`, `性感女.mesh` has `110` bones with 2 weighted vertices on bone index `64`, and 5 real NPC meshes in `EopiVip.ini`'s PAK corpus reach `135..171` bones (`\image\enemy\162\162.mesh` = `171`, `077.mesh` = `151`, `090.mesh` = `142`, `173b.mesh` = `138`, `522.mesh` = `135`). Raising `MAX_BONES_PER_PALETTE` to `192` (`12,288 B < 16,384 B` wgpu guaranteed minimum) and clamping `min(bone_idx, 191u)` in `skinned_mesh.wgsl` covers 100% of player and NPC meshes.
5. **`KUiSelPlayer` (`0xfb1b47c4`) `Level0..2` text overflow into `LoginOrDeleteTime0..2`:**
   - In `0xfb1b47c4`, `Level1` has `Top=135, Width=112, Height=30` and `LoginOrDeleteTime1` starts at `Top=161` (26px gap). Writing `"{route}\ncấp {level}"` (`role_select.rs:573`) wraps long route names (`Dương Gia Thương`) to 2 lines + `\ncấp 90` = 3 lines (~36px), colliding with `2026-11-7 19:18`. Clamping/single-line route truncation or keeping total rendered height within `Level{slot}`'s `26px` budget prevents overlap.


---

## Addendum 2 (2026-12-08) — Rust Symbol Correction

- **Used by:** [TASK-22-24-02](../tasks/FEAT-22/Task-22-24-02.md)
- **Confidence:** `observed` (`crates/jx2-render/src/model.rs`)

1. Addendum (2026-12-08) §4 names `Model3D::evaluate_skeletal_pose`. The real method is `Model3D::evaluate_pose(&self) -> SkeletalPose` (`model.rs`, `~line 196`). No symbol named `evaluate_skeletal_pose` exists in `crates/`.

---

## Addendum 3 (2026-12-09) — Legacy Orthographic 3D Preview Projection & Bottom-Anchored `ModelPos.Top` (`represent3.dll` `0x100278b1`)

- **Binaries / Artifacts:** `z_unpacked.exe` (`19,681,280` B, SHA-256 `83ba1862…`), `D:\Games\Volam\Client-2021-Offline-Original\represent3.dll` (`1,379,840` B), `D:\Games\Volam\Client-2021-Offline-Original\data\{shiina,update_c,ui,image}.pak`
- **Confidence:** `observed` (`objdump -d -M intel` on `z_unpacked.exe` & `represent3.dll`, real PAK `.ini`/`.mesh` inspection)
- **Reproduce:** `objdump -d -M intel --start-address=0x0065d280 --stop-address=0x0065d37e z_unpacked.exe`; `--start-address=0x0065e885 --stop-address=0x0065ed20 z_unpacked.exe`; `--start-address=0x100278b1 --stop-address=0x10027f8c represent3.dll`
- **Used by:** [TASK-22-42A](../tasks/FEAT-22/Task-22-42A.md), [TASK-22-42B](../tasks/FEAT-22/Task-22-42B.md)

1. **Legacy INI parameters (`shiina.pak` / `update_c.pak`):**
   - `\ui\common\role_resource.ini` (`0x9080eb56`): `[Camera]` `Position=0,200,-400`, `LookAt=0,130,0`; `[RoleDetail]` `Height=300, Scale=1.9, ShadowHeight=225`.
   - `KUiSelPlayer` (`0xfb1b47c4`): `[ModelPos]` `(Left=365, Top=240, EffTop=360, Scale=1.8)`, `_01` (`1024×768`: `500, 270, 500, 2.5`), `_02` (`1280×800`: `650, 270, 540, 2.5`), `_03` (`1920×1080`: `1000, 350, 730, 3`).
   - `KUiNewPlayer` (`0xa88348cf`): `[ModelPos]` `(365, 240, 360, 1.8)`, `_01` (`480, 270, 500, 2.5`), `_02` (`650, 270, 500, 2.5`), `_03` (`1000, 300, 800, 3.5`).
2. **Measured `.mesh` vertex bounds in `image.pak` (origin at feet `Y = 0`):**
   - `标准男.mesh`: `X=[-37.5, 41.6], Y=[0.1, 177.0]`; `魁梧男.mesh`: `X=[-39.7, 31.4], Y=[-0.3, 192.5]`; `性感女.mesh`: `Y=[0.4, 172.7]`; `娇小女.mesh`: `Y=[-0.1, 156.2]`.
   - 3-part bodies: `m2_*_mod001` (`ManNormal`) `X=[-62.9, 62.9], Y=[0.0, 184.6]`; `m1_*_mod001` (`ManStrong`) `X=[-70.2, 70.2], Y=[-0.1, 200.6]`.
3. **Exact `represent3.dll` `DrawPrimitives` `case 0x0c` (`0x100278b1..0x10027f8c`) projection & anchor math:**
   - View (`0x10027929..0x100279e0`): `D3DXMatrixLookAtLH` (`cos(pitch) = 400 / hypot(400, 70) = 0.98504`).
   - Projection (`0x10027a6a..0x10027b29`, `flags & 4 == 0`): **`D3DXMatrixOrthoLH(&matProj, viewport.Width, viewport.Height, 0.1f, 10000.0f)`** (`1` world unit = `1` pixel; `ModelPos.Scale` = pixels per mesh unit).
   - Foot screen-Y (`0x10027bb1..0x10027c09`): `feet_y = windowHeight - (ModelPos.Top - LookAt.y)` (`LookAt.y = 130.0`). Resulting legacy screen bounds (`head_y = feet_y - Y_max * Scale * cos(pitch)`):
     - `800×600` (`Scale=1.8`): `head 162/134 .. feet 490`; `1024×768` (`Scale=2.5`): `head 172/133 .. feet 628`; `1280×800` (`Scale=2.5`): `head 204/165 .. feet 660`; `1920×1080` (`Scale=3.0`): `head 313/266 .. feet 860`.
4. **Two compounding Rust bugs:**
   - **2A (`crates/jx2-screens/src/role_preview.rs` `RolePreviewRenderer::render_to_view`):** Uses 45° perspective (`build_preview_view_proj([0,200,-400], [0,130,0])`) with scaled mesh (`×1.8`/`×1.9`), whose visible Y span is `[-38..+298]` while scaled mesh heights reach `333..382`. Thus `ndc_y(head) = +1.30..+1.49 > 1.0`, clipping the head on `KUiSelPlayer`, `KUiNewPlayer`, AND F3 `158×280` paperdoll.
   - **2B (`crates/jx2-screens/src/host.rs` `compute_role_preview_viewport`):** Treats `ModelPos.Top` as the top-down center of a `256×384*(H/600)` box instead of bottom-anchored `feet_y = H - (ModelPos.Top - 130.0)` and ignores `ModelPos.Scale`. At `1024×768`, `viewport_y = 24.2`, placing `ManNormal`/`ManStrong` at `head_y = -49.7..-96.8 .. feet_y = 447.3` (`181 px` too high, head cut off).
5. **Target orthographic constants:** unscaled mesh (`scale = 1.0`), `PREVIEW_FRAME_CENTER_Y = 100.0` (`look_at = [0, 100, 0]`, `eye = [0, 170, -400]`), `PREVIEW_ORTHO_WORLD_HEIGHT = 250.0`, `PREVIEW_ORTHO_WORLD_WIDTH = 180.0`, `LEGACY_CAMERA_LOOK_AT_Y = 130.0`, `PREVIEW_FEET_FRAC_FROM_TOP = (1.0 - (-100.0 * (400.0 / hypot(400.0, 70.0)) / 125.0)) * 0.5 ≈ 0.8940`. At `250.0` world height, `ndc_y(feet) = -0.7880` and `ndc_y(ManStrong head 201) = +0.7959`, fitting both `KUiSelPlayer`/`KUiNewPlayer` and F3 `158×280` (`ortho_w = 141.1 > 140.4`) with zero clipping.

---

## Addendum (2026-12-16) — `KUiSelPlayer::PaintWindow` Z-Order & `m_ImgBg` Screen-Space Cover Rect (`z_unpacked.exe`)

- **Confidence:** `observed` (`objdump -d -M intel` on `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`).
- **Reproduce:** `objdump -d -M intel --start-address=0x0065d280 --stop-address=0x0065d37e z_unpacked.exe`; `--start-address=0x0074bf30 --stop-address=0x0074c0b0 z_unpacked.exe`.
1. **`m_ImgBg` (`KUiSelPlayer+0x2c8`, vtable `0x0088cf0c`) is NOT a child of `SelRole`:**
   - `AddChild` is never called on `m_ImgBg`, so its rect is in full-screen coordinates and is never offset by `[SelRole]` (`Left_1024=224, Top_1024=166`, etc.).
2. **`m_ImgBg::Init` (`0x0074bf30..0x0074bf94`) & `m_ImgBg::PaintWindow` (`0x0074bfe0..0x0074c0ab`):**
   - `Init` sets `stretch = 1` (`[esi+0x18c] = 1`) and reads `ImageWidth` (`+0x194`) and `ImageHeight` (`+0x198`).
   - `PaintWindow` queries viewport dimensions (`0x6386d0`), computes an aspect-preserving cover rect centered in the viewport using `ImageWidth`/`ImageHeight`, and draws stretched to fill the screen.
3. **`KUiSelPlayer::PaintWindow` (`0x0065d280..0x0065d37c`) Z-order:**
   1. `m_ImgBg->PaintWindow()` (`0x65d283..0x65d293`) — faction `.jpg` backdrop (`bg` layer)
   2. `KWndImage::PaintWindow(this)` (`0x65d295..0x65d297`) — `SelRole` frame
   3. 3D character model (`DrawPrimitives` `0xc`, `0x65d29c..0x65d339`) and ground ring (`0xd`, `0x65d33f..0x65d37c`)
   4. Child controls of `SelRole` (`Player0..2`, `Ok`, `Cancel`, `New`, `Del`, etc.) — `fg` layer.
