# Ground Objects (`S2C 0x2c..=0x2f`), Local Absolute Vitals (`S2C 0x23`/`0x34`), Attack Chase, and Authoritative PK Mode (`S2C 0x3A`)

- **Subject:** Complete legacy wire and state contracts for the four FEAT-21 deferred gameplay TODOs: `S2C 0x2c..=0x2f` `KObj` sync & `PickNearest` (`U-18-3`), local absolute HP/MP/Stamina (`U-18-2`, `TODO(FEAT-18-05)` / `TODO(FEAT-13-05-MANA)`), out-of-range targeted attack chase (`TODO(FEAT-13-17-CHASE)`), and authoritative PK mode sync (`KPlayer+0x5da0`, `TODO(FEAT-13-PK)`)
- **Binary / artifact:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`19,681,280` bytes, `SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`, REA `ev_ca83732577de2fbb32d96004257aff27a3515d7b313e23254b28b33261f28752`)
- **Date:** 2026-12-06
- **Confidence:** `observed` (direct x86 disassembly of `KProtocolProcess` registration, `g_nProtocolSize`, `0x23`/`0x2c..=0x2f`/`0x34`/`0x3a` handlers, `KObjSet`, `KPlayer` tick loop, and `KItemList::CanEquip`)
- **Used by:** TASK-21-01, TASK-21-04, TASK-21-05, TASK-21-07, TASK-21-08, TASK-21-09, TASK-21-11
- **Reproduce:**
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x004e5e10 --stop-address=0x004e63b0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`S2C 0x2c..=0x2f`)
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x00510710 --stop-address=0x00510e4c C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`KObjSet::FindNearestObj`)
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x00590000 --stop-address=0x005903c0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (pickup & attack chase tick)
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x004e2c70 --stop-address=0x004e2de6 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`S2C 0x23` vitals & PK value)
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x00508e80 --stop-address=0x00509120 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`S2C 0x34` tags `0x10..=0x19`)
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x004eb0d0 --stop-address=0x004eb1e0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`S2C 0x3A`)
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x0053c070 --stop-address=0x0053c245 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` & `0x0053c4b0..0x0053c4c0` & `0x0053cdc0..0x0053ce50` (`KPlayerPK`)
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x004fe9c0 --stop-address=0x004fea65 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`KItemList::CanEquip` PK gate)

---

## 1. `S2C 0x2b..=0x2f` Ground Object (`KObj`) Sync & `PickNearest` (Q6a — Resolves `U-18-3`)

### 1.1 `KProtocolProcess` Handler & Size Table (`0x004e18a3..0x004e18f8`, `g_nProtocolSize` file offset `0x004f7638`)

| Opcode | `g_nProtocolSize` | Handler VA | Name & Role |
| :--- | :--- | :--- | :--- |
| `0x2b` | `21` (Fixed) | `0x004e5b60` | `S2cMissileSync` (already wired in `jx2-protocol/src/dispatcher.rs:529`) |
| `0x2c` | `-1` (VarU32, min 33B) | `0x004e5e10` | `ObjAddSync` — adds a new `KObj` if `SearchID(obj_id) <= 0` (`0x004f2d90` -> `KObjSet::ClientAdd` `0x004f2280`) |
| `0x2d` | `6` (Fixed) | `0x004e6040` | `ObjSyncState` — updates state (`KObj::SetState` `0x005eaa80`), or inserts stub and requests full object sync (`0x00507d70`) if missing |
| `0x2e` | `-1` (VarU32, min 33B) | `0x004e6140` | `ObjSyncData` (client refresh, previously mislabeled `ObjSyncTrap` in `opcode.rs`) — updates an **existing** `KObj` (`SearchID >= 1` -> `KObjSet::ClientRefresh` `0x004f28a0`) |
| `0x2f` | `6` (Fixed) | `0x004e6350` | `ObjRemove` — removes `KObj` via `KObjSet::RemoveIfClientOnly` (`0x004f2ed0(idx, sound_flag=1)`) |

### 1.2 Exact Wire Layouts

- **`S2C 0x2c` (`ObjAddSync`) and `S2C 0x2e` (`ObjSyncData`):** Identical 33-byte header + variable name tail (`0x004e5e5a..0x004e5f18`, `0x004e618a..0x004e623d`):
  - `+0x00` (`u8`): opcode (`0x2c` or `0x2e`)
  - `+0x01` (`u32 LE`): VarU32 payload size (`total_wire_len = 1 + len_u32`; handler copies `len_u32 - 0x20` bytes from `+0x21` into an 80-byte zeroed name buffer, matching `total_wire_len - 0x21` bytes)
  - `+0x05` (`u8`): `dir` (`nDir`; only passed on `0x2c` `ClientAdd`, ignored on `0x2e` `ClientRefresh`)
  - `+0x06` (`u32 LE`): `obj_id` (`m_nID`)
  - `+0x0a` (`i32 LE`): `data_id` (`nDataID`, template/kind table index)
  - `+0x0e` (`i32 LE`): `map_x` (MPS X)
  - `+0x12` (`i32 LE`): `map_y` (MPS Y)
  - `+0x16` (`i32 LE`): `item_data_id` / `param1` (`ebp-0x6c`)
  - `+0x1a` (`i32 LE`): `item_num` / `param0` (`ebp-0x70`, count/money amount; when `kind == 3` and `> 0`, legacy formats `"%d%s"` into display name at `0x004e5f7b..0x004e5fe2`)
  - `+0x1e` (`u8`): `state` (`nState`)
  - `+0x1f` (`u8`): `color_or_flag` (`ebp-0x68`)
  - `+0x20` (`u8`): `flags` — bit 0 (`& 0x01`) = `sound_flag` (`ebp-0x60`), bit 1 (`& 0x02`) = `have_name` (`ebp-0x64`)
  - `+0x21..`: raw name bytes (NUL-terminated / trimmed, max 80 bytes, TCVN3/GBK)
- **`S2C 0x2d` (`ObjSyncState`, Fixed 6 bytes, `0x004e605b..0x004e6124`):**
  - `+0x00` (`u8`): `0x2d`
  - `+0x01` (`u8`): `state`
  - `+0x02` (`u32 LE`): `obj_id`
- **`S2C 0x2f` (`ObjRemove`, Fixed 6 bytes, `0x004e635f..0x004e63a9`):**
  - `+0x00` (`u8`): `0x2f`
  - `+0x01` (`u32 LE`): `obj_id`
  - `+0x05` (`u8`): reserved/sound pad byte (handler passes literal `1` to `0x004f2ed0`, but framing consumes 6 bytes per `g_nProtocolSize[0x2f] == 6`)

### 1.3 `KObjSet::FindNearestObj` & Approach-Then-Pickup (`0x00510710`, `0x00510d70`, `0x00590000..0x0059015e`)

- `FindNearestObj` (`0x00510710` -> `0x00510d70`) scans the local player's active region plus its 8 neighbors (`0..8`), filters strictly for pickable drops **`kind == 2 || kind == 3`** (`0x00510dcd..0x00510dd6`; 2 = Item, 3 = Money), and selects the minimum **Manhattan distance** `|px - ox| + |py - oy|` strictly `< max_dist` (`0xffff` initial best).
- Pending pickup tick (`0x00590000..0x0059015e`):
  - Local player stores `pending_obj_id` (`[npc+0xbbc]`) and `pending_obj_idx` (`[npc+0xbc0]`).
  - Each tick verifies the `KObj` still exists and computes Euclidean distance `dist = (i32)sqrt((ox - px)^2 + (oy - py)^2)` (`0x00590083..0x005900c0`).
  - If `dist > 200` (`0xc8`, `0x005900c3`): queues move command `cmd = 2` toward `(ox, oy)` (`0x005900e8`).
  - If `dist <= 200` (`0x005900ef..0x0059015b`): emits 6-byte **`C2S 0x26` `[0x26, 0x03, obj_id_le32]`** and clears `pending_obj_id = 0`.

---

## 2. Local Absolute Vitals & Mana Projection (Q6b — Resolves `U-18-2`, `TODO(FEAT-18-05)`, `TODO(FEAT-13-05-MANA)`)

Earlier FEAT-13/FEAT-18 notes looked for mana inside `S2C 0x32` (`0x004e7850`) and `S2C 0x33` (`0x004e9740`). Full switch-table disassembly of `0x32` (`0x004e9594`, cases `0..=0x51`) and `0x33` (`0x004eaacc`, cases `0..=0x1e`) proves **neither** carries local HP/MP/Stamina. Instead, legacy `z_unpacked.exe` delivers local absolute vitals via two already-decoded packets:

1. **Initial login snapshot — `S2C 0x23` (`S2cPlayerNormalSync`, `0x004e2c70..0x004e2da7`):**
   - `+0x1f` (`u32`, `life_max`) -> `[npc + 0x38a8]` (`m_LifeMax`)
   - `+0x23` (`u32`, `life`) -> `KAttrTable::Set(attr=0x02, value, add=0)` (`0x004e2d5b -> 0x00514520`)
   - `+0x27` (`u32`, `field_27` = `mana_max`) -> `[npc + 0x38ac]` (`m_ManaMax`)
   - `+0x2b` (`u32`, `mana`) -> `KAttrTable::Set(attr=0x0f, value, add=0)` (`0x004e2d74 -> 0x00514520`)
   - `+0x31` (`i16`, `stamina`) -> `KAttrTable::Set(attr=0x11, (i32)stamina, add=0)` (`0x004e2d8d -> 0x00514520`)
2. **Authoritative live deltas — `S2C 0x34` (`S2cNpcTagValueSync`, `0x004eab50 -> 0x005087b0`, jump table `0x0050a644`):**

| `S2C 0x34` Tag | Handler VA | Target `KNpc.attr[id]` | Semantics |
| :--- | :--- | :--- | :--- |
| `0x10` | `0x00508e85` | `attr[0x01]` (`max_life`) | Merge **high 16 bits** (`(u16 << 16) | (cur & 0xffff)`) |
| `0x11` | `0x00508eca` | `attr[0x01]` (`max_life`) | Merge **low 16 bits** (`(cur & 0xffff0000) | u16`) |
| `0x12` | `0x00508f0c` | `attr[0x02]` (`life`) | Merge **high 16 bits** |
| `0x13` | `0x00508f50` | `attr[0x02]` (`life`) | Merge **low 16 bits** |
| `0x14` | `0x00508f92` | `attr[0x0e]` (`max_mana`) | Merge **high 16 bits** |
| `0x15` | `0x00508fd7` | `attr[0x0e]` (`max_mana`) | Merge **low 16 bits** |
| `0x16` | `0x00509018` | `attr[0x0f]` (`mana`) | Merge **high 16 bits** |
| `0x17` | `0x0050905d` | `attr[0x0f]` (`mana`) | Merge **low 16 bits** |
| `0x18` | `0x0050909f` | `attr[0x10]` (`max_stamina`) | Set signed `i16` |
| `0x19` | `0x005090bd` | `attr[0x11]` (`stamina`) | Set signed `i16` + notify UI (`CoreDataChanged(0x0b, 1, 3)`) |

---

## 3. Out-of-Range Targeted Attack Chase (Q6c — Resolves `TODO(FEAT-13-17-CHASE)`)

- **Command initiation (`0x0040c8df..0x0040c951`):** When casting a targeted skill on an NPC (`vtable +0x34`, op `0x2`), if the skill requires closing distance (skill type `== 9` at `0x0040c8ed`, or out-of-range targeted cast), legacy stores `pending_chase_target = target_idx` at `[npc + 0xbc4]` (`0x0040c8f8`) and enters chase (`0x004a7fd0`); otherwise clears `[npc + 0xbc4] = -1` and queues `cmd = 3` (`Attack`) directly.
- **Per-tick chase-then-recheck (`0x00590163..0x005903b1`):**
  - If `[npc + 0xbc4] > 0`: computes `radius = max(target.byte_12 << 5, target.byte_13 << 5)` (`0x0059019c..0x0059024f`) and `threshold = radius + 50` (`0x32`, `0x005902d1`) — or the skill's effective attack range in Rust (`skill.attack_range_mps.max(radius + 50)`).
  - Computes squared Euclidean distance `(px - tx)^2 + (py - ty)^2` (`0x005902a2..0x005902cc`).
  - If `dist_sq > threshold_sq` (`0x005902dd..0x00590305`): queues movement (`cmd = 2`) toward `(target_x, target_y)`.
  - If `dist_sq <= threshold_sq` (`0x0059030a..0x005903b1`): issues `Stand` (`cmd = 1`), packs `(skill_level << 16) + skill_id`, emits targeted `Attack` (`cmd = 3`) on `target.dw_id`, and clears `[npc + 0xbc4] = -1`.
  - Manual ground click, local/target death, target removal, or `SyncWorld` (`0x22`) cancels the pending chase.

---

## 4. Authoritative PK Mode Sync (`KPlayer+0x5da0`) (Q6d — Resolves `TODO(FEAT-13-PK)`)

- **`S2C 0x3A` (`PlayerPkSync`, VA `0x004eb0d0..0x004eb1e0`, jump table `0x004eb1e0`):** reads `sub_cmd = packet[5]` (`1..=5`) and operates on `KPlayerPK` at `player + 0x5da0`:
  - `sub_cmd == 1` (`0x004eb12d -> 0x0053c070`, `KPlayerPK::SetNormalPKState`):
    - `primary_mode = packet[6] & 0x0f` (`0..=3`: `0` = Practice/Peaceful, `1` = Combat, `2` = Slaughter, `3` = Faction/Camp) written to `[pk + 0x0]` (`0x0053c16a`).
    - `secondary_mode = packet[6] >> 4` written to `[pk + 0x4]` (`0x0053c176`).
    - Posts UI notification `CoreDataChanged(0x30, secondary_mode, primary_mode)` (`0x0053c22c`).
  - `sub_cmd == 2` (`0x004eb1c8 -> 0x0053c520`): PK state batch sync.
  - `sub_cmd == 3` (`0x004eb158 -> 0x0053c960`): Enmity PK (`already handled in crates/jx2-world/src/pk.rs`).
  - `sub_cmd == 4` (`0x004eb184 -> 0x0053cd40`): Exercise PK (`already handled in crates/jx2-world/src/pk.rs`).
  - `sub_cmd == 5` (`0x004eb1b0 -> 0x0053cdc0`, `KPlayerPK::SetPKValue`): writes `pk_value` to `[pk + 0x64]` clamped into `0..=10` (`0x0053cdfe..0x0053ce13`).
- **`S2C 0x23` (`PlayerNormalSync`, `0x004e2dc1..0x004e2dd6`):** passes signed `packet[0x0c]` (`aux_0c`) to `KPlayerPK::SetPKValue` (`0x0053cdc0`), initializing `[pk + 0x64]` on login.
- **`KItemList::CanEquip` PK Gate (`0x004fe9de..0x004fea15`):** for PK-gated items (`0x00422710` returns true), calls `KPlayerPK::GetNormalPKState` (`0x0053c4b0`: `mov eax, [ecx]`, reading `[player + 0x5da0 + 0x0]`). Nonzero `normal_pk_mode` blocks equipping (`0x004fe9f2: test eax, eax; je 0x4fea1a`), directly supplying `LocalEquipContext.pk_mode` at `crates/jx2-world/src/world.rs:907`.


## Addendum (2026-12-06): `KObjData` (`\settings\obj\objdata.txt`) Kind Resolution & Verified Rust Seams

- **Used by:** TASK-21-01, TASK-21-04, TASK-21-05, TASK-21-07, TASK-21-08, TASK-21-12, TASK-21-13, TASK-21-15, TASK-21-18
- **Confidence:** `observed` (direct x86 disassembly of `z_unpacked.exe` `0x004f28a0..0x004f299c` and `0x005f4430..0x005f4800`, plus live Rust crate inspection)
- **KObj `kind` lookup (`KObjSet::ClientRefresh` -> `KObjData`):**
  - `S2C 0x2c` / `0x2e` carry no `kind` byte on the wire; `KObjSet::ClientRefresh` (`0x004f28a0`) looks up `data_id` (`+0x0a`) in `KObjData` (`0xb80db4`, loader `0x005f4430..0x005f4773`, lookup `0x005f47a0`) loaded from `\settings\obj\objdata.txt` (1-based rows `2..=N`):
    - Col 1 (0-based col 0) is hashed via `0x00405e40(str, case_sensitive=0)` (`jx2_vfs::hash_bytes` on ASCII/raw bytes cast to `i32`) = `data_id`.
    - Col 2 (0-based col 1, `Kind` string) has its first 4 bytes matched against the 11-entry table at `VA 0x008f9468`: `0 = "MapO"`, `1 = "Box\0"`, `2 = "Item"`, `3 = "Mone"`, `4 = "Loop"`, `5 = "Rand"`, `6 = "Ligh"`, `7 = "Door"`, `8 = "Trap"`, `9 = "Prop"`, `10 = "\xcf\x62\x73\x74"`; unmatched rows default to `0`.
- **Verified Rust struct/method names (superseding draft guesses):**
  - `S2cPlayerNormalSync` (`crates/jx2-protocol/src/player.rs:99`): `field_1f: u32` (`+0x1f`, max life), `life: u32` (`+0x23`), `field_27: u32` (`+0x27`, max mana), `mana: u32` (`+0x2b`), `attr_11_raw: u16` (`+0x31`, signed `i16` stamina), `aux_0c: u8` (`+0x0c`).
  - `S2cNpcTagValueSync` (`crates/jx2-protocol/src/npc.rs:1113`): `npc_id: u32`, `pairs: Vec<(u16, u16)>`.
  - `S2cPlayerPkSync` (`crates/jx2-protocol/src/combat.rs:399`): `sub_cmd: u8`, `payload: Vec<u8>`.
  - `C2sOpcode::Notify = 0x26` (`crates/jx2-protocol/src/social.rs:830`): `C2sNotifyEnvelope::standard(0x03, obj_id)` encodes exact 6-byte `[0x26, 0x03, obj_id_le32]`.
  - `LocalPkState` (`crates/jx2-world/src/pk.rs:34`) is an `enum` (`Unowned | Owned { .. }`); `LocalEquipContext.pk_mode` (`crates/jx2-world/src/world.rs:74`) has type `Option<u8>`, and `TODO(FEAT-13-PK)` appears in both `world.rs:907` and `pk.rs:9`.
  - `GameSession::request_cast` returns `CastDecision` (`Admitted | Rejected(CastRejection)`); `CastRejection::OutOfRange { distance_mps, max_range_mps }`.
  - `AutomationConfig` (`crates/jx2-app/src/automation.rs:8`) and `ItemTemplate` (`crates/jx2-item/src/catalog.rs:83`) currently only support HP potions (`restores_life`); MP potions (`usable.txt` cols `7, 9, 11, 13`, see `client-automation-and-pickup-seam.md` Addendum 2026-12-06) use `state_neili_restore_per8f` / `state_neili_per_per8f`.

## Addendum (2026-12-06, Correction): `KObjData` VFS Path Is `\settings\object.txt` (Not `\settings\obj\objdata.txt`)

- **Used by:** TASK-21-04
- **Confidence:** `observed` (direct x86 disassembly + section dump of `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` and real-asset verification against `Client-2021-Offline-Original\data\settings_c.pak`)
- **Reproduce:**
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x004f2235 --stop-address=0x004f2244 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `C:\msys64\ucrt64\bin\objdump.exe -s --start-address=0x008754c0 --stop-address=0x008754e0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x005f4755 --stop-address=0x005f4773 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
- **Correction to previous Addendum (2026-12-06):**
  - `KObjSet::Init` (`0x004f2235..0x004f223f`) calls `KObjData::Load` (`0x005f4430`) on `g_ObjData` (`0xb80db4`) with `VA 0x008754c8 = "\settings\object.txt"`, **not** `\settings\obj\objdata.txt`.
  - In `Client-2021-Offline-Original`:
    - `\settings\object.txt` (`hash_file_name = 0xae71ff87`) is present in `data\settings_c.pak` and contains real `Item` (`kind == 2`) and `RandSound` (`kind == 5`) entries.
    - `\settings\obj\objdata.txt` (`hash_file_name = 0x40344f1a`) is absent from all shipped PAK archives.
  - `KObjData::Load` (`0x005f4769 -> 0x005f48b0`) inserts parsed rows via `std::map::insert`, keeping the first entry when duplicate `data_id` keys occur rather than overwriting.


## Addendum (2026-12-07): `KObjSet::SearchObjAt` (`0x004f30c0`) Selectable Kind Filter

- **Used by:** TASK-21-13-01
- **Confidence:** `observed` (direct x86 disassembly of `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`, `SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`)
- **Reproduce:**
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x0040e8e0 --stop-address=0x0040e9b3 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`FindSelectObj`)
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x0050fe10 --stop-address=0x0050fe5c C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`0x0050fe10 -> 0x004f30c0`)
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x004f30c0 --stop-address=0x004f3200 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`KObjSet::SearchObjAt`)
- **Finding:**
  - `KCoreShell::FindSelectObj` (`0x0040e8e0`, called by `Mouse_Action` at `0x00642e55`) delegates via `0x0050fe10` (radius `0x28`) to `KObjSet::SearchObjAt` (`0x004f30c0`).
  - Before hit-testing screen/world bounds, `0x004f317e..0x004f31f5` requires `m_nRegionIdx >= 0` (`[obj + 0x18] >= 0`) and filters `m_nKind` (`[obj + 0x08]`) strictly to **`{1 (Box), 2 (Item), 3 (Money), 7 (Door), 9 (Prop)}`**.
  - All non-interactive kinds (`0 = MapObj` / provisional `0x2d` stubs, `4 = LoopSound`, `5 = RandSound`, `6 = Light`, `8 = Trap`, `10 = Obst`) are skipped (`jmp 0x4f3152`) and must never be returned by cursor picking or accepted as pickup targets.
