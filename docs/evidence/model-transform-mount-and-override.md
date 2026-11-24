# Evidence: 3D Model Transform, Peer-Slot Mount Composition, and Title Model Override

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (JX2-VIP-2022 private-server repack; observations are specific to this artifact).
- **Companion Binary:** `D:\Games\Volam\Client-2021-Offline-Original\represent3.dll` (unpacked).
- **Date:** 2026-11-24
- **Confidence:** Observed x86 instructions, `.rdata` floating-point constants, and unpacked string scans. Algebraic equivalence to `jx2_render::build_entity_world_transform` is derived from observed formulas and `crates/jx2-world/src/movement.rs` / `crates/jx2-render/src/coords.rs`. Open items (`U-7-1`, `U-8-1`, `U-8-2`) are explicitly labeled.
- **Reproduce:**
  - Verify binary: `(Get-Item C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe).Length; Get-FileHash -Algorithm SHA256 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - Disassemble cited VA ranges: `objdump -d -M intel --start-address=<start> --stop-address=<end> C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - Read IEEE-754 `f64` constants at file offsets `VA - 0x400000`: `0x00860e60` (`100.0`), `0x00888710` (`32.0`), `0x00888718` (`3.1415926`), `0x00888760` (`0.5`).
- **Used by:** [TASK-11-06-65](../tasks/FEAT-11/Task-11-06-65.md), [TASK-11-06-66](../tasks/FEAT-11/Task-11-06-66.md), [TASK-11-06-67](../tasks/FEAT-11/Task-11-06-67.md), [TASK-11-06-08](../tasks/FEAT-11/Task-11-06-08.md), [TASK-11-06-09](../tasks/FEAT-11/Task-11-06-09.md).

---

## 1. Peer-Slot Mount Composition — AC-7 Resolution (`0x005f2e80..0x005f3624`, `0x005f40b0..0x005f415c`)

1. **Four peer `IModel` part slots (`0x005ef9c0..0x005efb18`, `0x005f2e80..0x005f2f8d`, `0x005f40b0..0x005f415c`):**
   - On the 3D resource object at `KNpcRes+0x11ac`, body parts occupy a contiguous array of four `0x3c`-byte `KRUModel` entries starting at `+0xdc` (`slot 0 = head`, `slot 1 = body`, `slot 2 = leg`, `slot 3 = mount`; `IModel*` at `+0xdc + slot*0x3c + 0x38` = `+0x114 + slot*0x3c`).
   - Weapons occupy separate slots at `+0x64` (`IModel*` `+0x9c`) and `+0xa0` (`IModel*` `+0xd8`). When slot `1` (body) changes (`0x005f0dc1..0x005f0e11`), the engine explicitly invokes `IModel::Unbind` (`vtable+0x38`) on both weapon handles, confirming socket attachment is used for weapons (`S_HL`/`S_HR`).
2. **`SetHorse` (`0x005f2f90..0x005f3424`) attaches NO rider socket:**
   - `0x005f2fa3` fixes `slot = 3` (`[this+0x1c8]`), loads the mount `.mesh` (`vtable+0x10` at `0x005f3174`) and `.mtl` (`vtable+0x0c` at `0x005f3243`), sets mounted flag `[this+0x608] = 1` (`0x005f332b`), sets max active slot `[this+0x61c] = 3` (`0x005f33ec`; unmounted `2` at `0x005f3405`), and calls `ApplyTransformToSlot(3)` (`0x005f33fb -> 0x005f2e80`).
   - Zero socket-bind calls (`vtable+0x34`/`+0x38`) occur between mount slot `3` and rider slots `0..2`.
   - ASCII string scan of unpacked `represent3.dll` confirms zero occurrences of `s_rider` or `Bone01` as hardcoded rider-socket names (only RTTI `_mesh_socket_t` / `mesh_socket_t`).
3. **Identical root world transform across slots `0..=3` (`0x005f2e80..0x005f2f8d`):**
   - `ApplyTransformToSlot(slot)` copies the exact same root position `[this+0x58]`, `[this+0x5c]`, `[this+0x60]` into `[this + slot*0x3c + 0xdc..+0xe4]`, calls `IModel::SetScale([this+0x614], [this+0x614], [this+0x614])` (`vtable+0x30`), and calls `IModel::SetRotation(yaw, 0.0, 0.0)` (`vtable+0x2c`).
   - **Conclusion (resolves AC-7):** `PlayerMountComposition::rider_anchor_is_root = true` is the verified JX2 engine behavior. Mount (`slot 3`) and rider (`slots 0..2`) are peer models sharing the same root world transform; mounted rider posture/elevation is authored directly in the mounted body `.ani` clip (`有坐骑行为关联表`).

---

## 2. Scale and 64-Direction Rotation (`0x005f2c80..0x005f2f8d`)

4. **Uniform scale (`SetScale`, `0x005f2d80..0x005f2e74`):**
   - Computes `[this+0x614] = (f32)((f64)scale_pct / 100.0)` using `*(f64*)0x00860e60 = 100.0` (`0x005f2d89..0x005f2d95`), then applies `IModel::SetScale(s, s, s)` across all active slots `[this+0x618]..=[this+0x61c]`.
   - Matches `jx2_render::build_entity_world_transform` (`s = (scale_pct / 100.0).max(0.01)`).
5. **64-direction yaw rotation (`SetDirection`, `0x005f2c80..0x005f2d74`; `ApplyTransformToSlot`, `0x005f2f3e..0x005f2f88`):**
   - Stores `dir` (`0..63`) at `[this+0x610]` and passes `yaw_d3d = (f32)((f64)dir * 3.1415926 / 32.0 + 3.1415926)` (`0x00888718 = 3.1415926`, `0x00888710 = 32.0`) to `IModel::SetRotation(yaw_d3d, 0.0, 0.0)` across all active slots `0..=[this+0x61c]`.
   - **Derived mapping to `jx2_render::build_entity_world_transform(mps, yaw_radians, scale_pct)`:**
     - `build_entity_world_transform` maps model forward `(0, 0, -1)` to world MPS `(+s * sin(yaw), +s * cos(yaw), 0)` (where `yaw = 0.0` faces South `(0, +1)`).
     - `movement.rs` defines `dir` clockwise from South: `0 = South (0, +1)`, `16 = West (-1, 0)`, `32 = North (0, -1)`, `48 = East (+1, 0)`, with `DIR64_COS_Q10[d] / 1024 ≈ -sin(d * π / 32)` and `DIR64_SIN_Q10[d] / 1024 ≈ cos(d * π / 32)`.
     - Therefore `yaw_radians = -((dir & 63) as f32) * (std::f32::consts::PI / 32.0)` aligns model forward `(0, 0, -1)` identically with `(DIR64_COS_Q10[dir], DIR64_SIN_Q10[dir])` across all 64 directions.

---

## 3. NPC Title Model-Override Lookup (`0x004f6900..0x004f6964`, `0x004f67a0..0x004f68f1`, `0x005efee0..0x005eff60`)

6. **`KNpc+0x33f4` (`WorldEntity.title`) template-name override (`0x004f6900..0x004f6964`):**
   - `0x004e3225..0x004e3255` passes `KNpc+0x33f4` (`0x24 +0x10b`) to `0x004f6900`.
   - `0x004f6916..0x004f6927` queries NPC template index by template name (`0x00405e40` on `0x00a64ed0`); returns `0` if not found (`eax == 0`).
   - `0x004f6929..0x004f695b` validates index in `0x00b80708` (`0x004ae560`), fetches the `KNpcTemplate*` via `0x005b3e50`, reads `npc_res_type` at `[template + 0x60]`, and forwards it to `0x004f67a0 -> 0x005efee0` (`SetNpcResByName`).
   - When `title` is empty or does not match a known template name, no override applies and the entity keeps its base `npc_res_type`.

---

## 4. Recorded Open Items (Deferred Beyond `TASK-11-06-08`)

- **`U-7-1` (`TASK-11-06-09`):** Stature height lookup (`0x005f3a90..0x005f3b63`): reads `i16` height from `0xb66f3c` (player `type < 4`) or `[0xb67348]+0x52` (normal NPC), adds `+0x23` (`35`) when `[this+0x608] != 0` (mounted), plus `[this+0xe04]` from `0x005f3b40`. Currently `nameplate::build_overhead` consumes `WorldEntity::stature_offset` directly.
- **`U-8-1` (`TASK-11-06-09`):** Clear-side `KNpc+0x3914` setter (`0x004eed00..0x004eed16`: `mov [ecx+0x3914], arg1`) called on U-8 sleep-bit clear; downstream readers remain unaudited.
- **`U-8-2` (`TASK-11-06-09`):** `KNpc+0x33dc` (`WorldEntity::aux_33dc`) part-pass floor (`0x004f7055..0x004f70f7 -> 0x005ef9c0`): under `entity_flags & 0x8000`, passes `min_slot` (`0` if player && `aux_33dc == 1`, `(aux_33dc - 1) >> 1` if player, `aux_33dc >> 1` otherwise) to `0x005ef9c0`, restricting rendered part slots and suppressing weapons when `min_slot > 1` (`0x005efb33`).
- **`U-8-3` (`FEAT-14-EQUIP`):** `KNpc+0x3a18` (`WorldEntity::hidden_by_state_flag`, `0x23` mask `0x1000`) alternate part-slot selector (`0x005f1cc0`) depends on numeric equipment part-slot resolution (`TODO(FEAT-14-EQUIP)`).

---

## Addendum (2026-11-24) — `0x004f6900` Name Hash Is ASCII Case-Insensitive (`0x00405e40` -> `shiina.dll::k_strlwr`)

- **Companion Binary Verified:** `D:\Games\Volam\Client-2021-Offline-Original\shiina.dll` — 2,185,728 bytes — SHA-256 `4ed822383bcaf499f9daa996e7a16720d8702374e8665488179670d4e3365d92`.
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x00405e40 --stop-address=0x00405f4c C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x005b2e70 --stop-address=0x005b4020 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x100e3ef0 --stop-address=0x100e3f18 D:/Games/Volam/Client-2021-Offline-Original/shiina.dll`
- **Refinement of Claim 6 (observed):**
  1. `0x00405e40(const char* name, int case_sensitive)` on `0x00a64ed0` is a 32-bit string hasher (`((h + (i8)c * idx) % 0x8000000b) * 0xffffffef`, final `^ 0x12345678`), returning `0` on `NULL` or empty string (`0x00405e59..0x00405e6b`, `0x00405f3b`), not a direct template-index lookup.
  2. When `case_sensitive == 0` (`0x00405e7f..0x00405ee9`), `0x00405e40` copies `name` into a stack buffer and calls `IAT[0x0085f1f8]` (`shiina.dll` export ordinal 421 `k_strlwr`, RVA `0x000e3ef0` / VA `0x100e3ef0..0x100e3f17`), which folds only ASCII `'A'..='Z'` (`0x41..=0x5a`) to `'a'..='z'` (`+0x20`) and leaves non-ASCII bytes unchanged.
  3. Both the `\settings\npcs.txt` loader `0x005b2e70` (`0x005b3016..0x005b3024`, hashing column 1 name) and `0x004f6900` (`0x004f6910..0x004f691b`, hashing `KNpc+0x33f4`) pass `arg2 = 0` (ASCII case-insensitive).
  4. `0x00b80708` is a `std::map<uint32_t, KNpcTemplate>` keyed by that ASCII-lowercased name hash. `0x005b2e70` reads `\settings\npcs.txt` rows sequentially (`2..=N`), stores column `0xb` (11, 1-based; `NpcResType`) at `[entry + 0x60]` (`[ebp-0x1d4]` relative to entry base `[ebp-0x234]`, `0x005b321d..0x005b3237`), and inserts via `0x005b3ec0` (`std::_Tree::insert`), which preserves the first inserted row (lowest `template_id`) on duplicate keys.
  5. **Consequence for Rust:** `NpcTemplateTable::find_by_name` must match names with `str::eq_ignore_ascii_case` (retaining lowest `template_id` across case-variant duplicates) rather than case-sensitive `==`.
