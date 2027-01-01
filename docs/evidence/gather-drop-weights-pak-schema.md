# Evidence: Gather Drop-Weight Data Schema (PAK) & `OperationRequest(0x80)` Routing

- **Artifact:** `D:\Games\Volam\Client-2021-Offline-Original\data\settings.pak` (also `settings_c.pak` and `shiina.pak` carry identical entries with identical sizes). Binary routing: `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`.
- **Date:** 2027-01-01
- **Confidence:** schema **observed** (two independent methods: PAK index walk + NRV2B decode with output size equal to recorded uncompressed size); routing **partial** (handler arm not located).
- **Reproduce:** PAK index walk over `settings.pak` using the `jx2-vfs` hash algorithm (`crates/jx2-vfs/src/hash.rs`; magic `0x49504F45` "EOPI"); decompress with the NRV2B decoder in `crates/jx2-vfs/src/decompress.rs`; `objdump -d -M intel --start-address=0x40aef8 --stop-address=0x40af60 <z_unpacked.exe>`.
- **Used by:** [R-19](../tasks/RESEARCH/R-19.md), [R-19B](../tasks/RESEARCH/R-19B.md)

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
