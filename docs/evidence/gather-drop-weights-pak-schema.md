# Evidence: Gather Drop-Weight Data Schema (PAK) & `OperationRequest(0x80)` Routing

- **Artifact:** `D:\Games\Volam\Client-2021-Offline-Original\data\settings.pak` (also `settings_c.pak` and `shiina.pak` carry identical entries with identical sizes). Binary routing: `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`.
- **Date:** 2027-01-01
- **Confidence:** schema **observed** (two independent methods: PAK index walk + NRV2B decode with output size equal to recorded uncompressed size); routing **partial** (handler arm not located).
- **Reproduce:** PAK index walk over `settings.pak` using the `jx2-vfs` hash algorithm (`crates/jx2-vfs/src/hash.rs`; magic `0x49504F45` "EOPI"); decompress with the NRV2B decoder in `crates/jx2-vfs/src/decompress.rs`; `objdump -d -M intel --start-address=0x40aef8 --stop-address=0x40af60 <z_unpacked.exe>`.
- **Used by:** [R-19](../tasks/RESEARCH/R-19.md), [R-19B](../tasks/RESEARCH/R-19B.md), [TASK-05-22](../tasks/FEAT-05/Task-05-22.md), [TASK-15-51](../tasks/FEAT-15/Task-15-51.md)

## 1. PAK entries (verified)

| Path (VFS) | Hash | `settings.pak` offset | Compressed | Uncompressed | Flag |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `\settings\skill\gather\skill_famu_gather_list.ini` | `0x2EC864D1` | `2102293` | `258` | `4141` | `0x2000_0000` (NRV2B) |
| `\settings\skill\gather\skill_famu_drop_rate.txt` | `0xF278A14A` | `2102126` | `167` | `425` | NRV2B |
| `\settings\skill\gather_map.ini` | `0xD0B8E03B` | `2105179` | `1309` | `3818` | NRV2B |

### 1.1 `skill_famu_gather_list.ini`

- Sections `[Level1]`..`[Level10]` (+ more).
- Keys: `Count`, `Idx_n`, `CanGather_n` for `n = 1..Count`.
- Example: `[Level1] Count=14 Idx_1=13 CanGather_1=1 Idx_2=14 CanGather_2=0 ...`.

### 1.2 `skill_famu_drop_rate.txt` (TSV)

- Header: `maplevel<TAB>item1..item16`.
- Rows: `maplevel` 1..10, integer weights; blank cell = no entry.
- Example: row 1 `item1=8000`, `item14=800`.

### 1.3 `gather_map.ini`

- `[Data]`, `Count=15`.
- Per index `n`: `mapid<n>`, `maplevel<n>_1..4`, `originX<n>`, `originY<n>`, `maptype<n>` (bitmask: bit 0 woodcutting, 1 hide-skinning, 2 farming, 3 herbalism, 4 mining, 5 silk-reeling), optional `FailEndureCost<n>_<lv>`.
- Example: `mapid1=710`, `originX1=1707`, `originY1=3386`, `maptype1=65`.

## 2. Rust seams (observed)

- `crates/jx2-item/src/craft.rs:14` — `GATHER_MAP_INI_PATH`; `:60-61` `gather_list_file` / `drop_rate_file` columns; `:182-183`, `:275-278` `gather_map_for_map_id`; `:495-496` CSV columns; `:533-560` `parse_gather_map_ini` reads `Data/Count`, `mapid{idx}`, `originX/Y{idx}`, `maplevel{idx}_{1..8}`, `FailEndureCost{idx}_{lv}` — consistent with section 1.3.
- `crates/jx2-screens/src/host/crafting.rs:1006` — `TODO(FEAT-22-109B)`.
- **Not found:** a parser for `Idx_n` / `CanGather_n` or for the drop-rate TSV in `craft.rs`. The drop-rate TSV appears **unwired** in the Rust code. To be confirmed by a targeted grep in R-19B.

## 3. `OperationRequest(0x80)` routing

- The `CoreShell::OperationRequest` jump table at `0x40C394` is indexed by `(id-2)*4` with bound check `cmp [ebp-0x11b8], 0x45` at `0x40AF46` (`ja` → default `0x40C380`).
- Ids `0x80` and `0x85` exceed the table range (`0x7E` and `0x83` > `0x45`), so they are **not** dispatched by `0x40C394`.
- They are routed by the pre-switch gate in `0x40AF14..0x40AF29` (`cmp [ebp+8], 0x09/0x0a/0x47`, `cmp [ebp+8], 0x47` at `0x40AF20`).
- The exact `0x80` arm is **not located**. No C2S emitter has been observed on that path; this is not yet proven.
- Correction: the earlier plan named jump table `0x0040ae60`; the table is `0x40C394`, and `0x40AE60` is the function that holds the bounds check.

## 4. Unknowns

- **U-22-109-2:** schema **RESOLVED** (section 1). Network vs. client-local routing **OPEN**. Hypothesis: client-local (`craft.rs` loads all three files from VFS; no S2C involved). Verification plan (owned by [R-19B](../tasks/RESEARCH/R-19B.md)): locate the `0x80` arm in `0x40AEF8..0x40AF29`, grep for C2S emitters (`push 0x26` and similar), and confirm the Rust drop-rate TSV parser gap.

## Addendum (2027-01-01)

- None yet.

## Addendum (2027-01-02 — R-19B Resolution of `U-22-109-2`: `C2S 0x26/0x24` -> `S2C 0x77` Server Round-Trip)

- **Comparison binary:** `D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin` — `25,399,296` bytes — SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`.
- **Confidence:** **observed** for all client and server VAs, wire framing, and `KUiNewGather` display math.
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x41B0B6 --stop-address=0x41B0C9 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` (`OperationRequest 0x80`)
  - `objdump -d -M intel --start-address=0x50BE60 --stop-address=0x50BEC4 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` (`C2S 0x26/0x24`)
  - `objdump -d -M intel --start-address=0x4E3F30 --stop-address=0x4E3F5E C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` (`S2C 0x77`)
  - `objdump -d -M intel --start-address=0x6CD200 --stop-address=0x6CD26D C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` (`KUiNewGather::OnGatherListSync`)
  - `objdump -d -M intel --start-address=0x6CA610 --stop-address=0x6CA6A5 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` (`CanGather`/`MayGather` array scans)
  - `objdump -d -M intel --start-address=0x6CB5F2 --stop-address=0x6CB7A5 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` (`KUiNewGather::OnSelectRecipe` percentage math)
  - `objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x666072 --stop-address=0x666131 D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin` (`C2S 0x26/0x24`)
  - `objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x650458 --stop-address=0x65051D D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin` (`S2C 0x77` builder)

### 1. Refutation of Client-Local `OperationRequest(0x80)` Hypothesis

1. **Wrong function checked in R-19:** `0x40AE60` is `ICoreShell::vtable[+0x30]`. `KUiNewGather` (`0x6CE3C8`, `0x6CE52D`) calls **`ICoreShell::OperationRequest`** (`vtable[+0x0c]` = `0x417780`, jump table `0x41CA88` indexed by `uOper - 1`, valid `1..=0xD6`).
2. **`OperationRequest(0x80, gather_skill_id, 0)` emits 6-byte `C2S 0x26/0x24`:**
   - `0x41CA88[0x7F]` = **`0x41B0B6`** -> calls `0x50BE60(gather_skill_id)` -> sends **`[0x26, 0x24, gather_skill_id:u32 LE]`** (6 bytes).
3. **Server handler (`SO2GameSvrD 0x00666072..0x0066612C`) replies with `S2C 0x77` (`0x00650458..0x0065051C`):**
   - Server looks up `KGatherSkill(gather_skill_id)` via `0x6C0140`, invokes `vtable[+0x30](mode=6, player->map_id [0x4DCEF4], out_buf)`, and calls `0x650458` to send **`S2C 0x77`** (variable `u32` length at `+1`):
     - `+0x00`: `u8 opcode = 0x77`
     - `+0x01..+0x05`: `u32 LE w_len = 5 + count * 4` (`total_len = w_len + 1 = 6 + count * 4`)
     - `+0x05`: `u8 count` (`0..=255`, client clamps to `<= 256` u32 entries)
     - `+0x06..`: `count` × `u32 LE` entries
4. **Client `S2C 0x77` (`0x4E1C4D -> 0x4E3F30..0x4E3F5B`) -> `CoreDataChanged(0x75)` -> `KUiNewGather` (`0x6CD200..0x6CD26A`):**
   - `0x4E3F30` forwards `CoreDataChanged(0x75, &pkt[6], pkt[5])` -> `0x634861..0x634873` -> `0x6CD200`, which zeroes `[this+0x3abc]` (`u32[256]`) and copies `min(count, 256)` entries from the packet, then refreshes `ListRecipe_List` (`0x6CCAF0`) or current selection (`0x6CBE00`).
5. **Exact `S2C 0x77` payload semantics & `KUiNewGather` percentage math (`0x6CA610`, `0x6CA660`, `0x6CCBD5`, `0x6CB5F2..0x6CB79F`):**
   - Packed key format (`0x6CCBD5..0x6CCBE2`, `0x6CB634..0x6CB642`): `((genre as u32) << 24) | ((detail as u32) << 16) | (particular as u32 & 0xFFFF)`.
   - `entries[0] = split_idx` (`u32`).
   - `entries[1..split_idx]` (`0x6CA610`, stopping at first `0`): packed keys gatherable on the **current map**.
   - `entries[split_idx..count]` (`0x6CA660`, stopping at first `0`): packed keys gatherable by this skill on **other maps / levels**.
   - **`KUiNewGather::OnSelectRecipe` (`0x6CB62D..0x6CB766`) does NOT read `skill_*_drop_rate.txt`:** For each recipe ingredient `Stuff[i]`:
     - If `0x6CA610(packed_gdp) != 0` (gatherable on current map): stores `weight[i] = Stuff[i].count` (the recipe's required ingredient count). After scanning all 4 ingredients, `sum = sum(weight[j] for weight[j] > 0)`, and displays `CommonString.CanGather` with `pct = (weight[i] * 100) / sum` (or `CommonString.QuestItemGather` if `recipe.belong_skill_id == 50`).
     - Else if `0x6CA660(packed_gdp) != 0` (gatherable on another map/level): displays `CommonString.MayGather` (`weight[i] = -1`).
     - Else: displays `CommonString.CanNotGather` formatted with `gather_skill.name` (`weight[i] = -2`).
   - Client `KGatherSkill::Init` (`0x59E180..0x59E856`) loads `GatherListFile` and `DropRateFile` purely from shared client/server C++ class code (`0x59E4C4..0x59E839`), and `0x403ACE` loads `gather_map.ini`; `KUiNewGather` never queries those client-side arrays for drop percentages.
   - Rust gap confirmed: `crates/jx2-protocol` maps `S2C 0x77` to untyped `S2cOpcode::ActiveS2c0x77` (`S2cActiveVariable`), `C2S 0x26/0x24` is `ActiveUnwired`, and `crates/jx2-screens/src/host/crafting.rs:1006` (`TODO(FEAT-22-109B)`) lacks the `C2S 0x26/0x24` -> `S2C 0x77` consumer. `U-22-109-2` is **CLOSED**.
