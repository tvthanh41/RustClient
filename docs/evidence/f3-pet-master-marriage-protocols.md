# Evidence: F3 Tabs 2–4 Protocols — Pet (`U-F3T-2`), Master/Prentice (`U-F3T-3`), and Marriage (`U-F3T-4`)

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Date:** 2026-12-09
- **Confidence:** `observed` (`objdump -d -M intel` disassembly + `.rdata` table dumps)
- **Reproduce:** `objdump -d -M intel --start-address=0x0051bf20 --stop-address=0x0051cb80 z_unpacked.exe`; `--start-address=0x005e5c10 --stop-address=0x005e6680`; `--start-address=0x0050c0a0 --stop-address=0x0050c2c0`; `--start-address=0x00788cd0 --stop-address=0x007895c0`
- **Used by:** [TASK-22-51A](../tasks/FEAT-22/Task-22-51A.md), [TASK-22-51B](../tasks/FEAT-22/Task-22-51B.md), [TASK-22-51C](../tasks/FEAT-22/Task-22-51C.md)

---

## 1. `U-F3T-2`: F3 Tab 2 (`KUiPlayerPetPad`, `0x8c1b9a5e`) — Pet / Bạn đồng hành

1. **No dedicated Pet S2C opcode:** 100% of pet state inside `KPlayerPet` (`KPlayer+0x13648`) is stored in **`KPlayerTask`** (`S2C 0x50` `SyncTaskValue`, Fixed 9 B, `0x004ebe00`), passive skill `0x75c5` (`30149`, `S2C 0x6e`), and `\settings\player\pet\pets.txt` (`0x00863e70`):
   - `2560` (`0x0a00`): `val / 100` (lingli stat `[out+0x98]`).
   - `1535` (`0x05ff`): `val / 100` (secondary stat `[out+0xa0]`).
   - `2912` (`0x0b60`): active/summoned slot (`0..4`, `< 0` = none).
   - `2861 + 4*s ..= 2864 + 4*s` (`s ∈ 0..4`, table `0x00876060`): 16-byte pet name packed as 4×`u32_le` (`<`, `>`, `=` replaced by `' '`).
   - `2882 + 4*s ..= 2885 + 4*s` (`0x008760b0`): 4 assist skills packed as `(skill_id << 8) | level`.
   - `2902 + s` (`0x00876100`): `lo16` = stat 0, `hi16` = stat 1.
   - `2907 + s` (`0x00876114`): `lo16` = pet template ID (`> 0` occupied, key in `pets.txt`), `(val >> 16) & 2 != 0` = `bLocked`.
2. **C2S Pet Actions (`KUiPlayerPetPad` `0x00725480..0x00725860`):**
   - Dismiss (`OpReq 0xba` -> `0x0051c880`): **`C2S 0x26`** (`Notify`, 6 B) `[0x26, 0x3f, slot:u32_le]`.
   - Summon / Rest (`OpReq 0xbc` -> `0x0051cb80`): **`C2S 0x26`** `[0x26, 0x40, slot_or_neg1:i32_le]`.
   - Auxiliary (`0x0051cca0`): **`C2S 0x26`** `[0x26, 0x41, param:u32_le]`.
   - Call / Recall (`OpReq 0xbe` -> `0x0051ccc0`): **`C2S 0x26`** `[0x26, 0x42, slot:u32_le]`.
   - Lock / Unlock (`OpReq 0xbd` -> `0x0051d4f0`): **`C2S 0x26`** `[0x26, 0x67, slot:u32_le]` (or safe-lock **`C2S 0x54` `ItemLockOp`** `op=0x0d/0x0e`).
   - Rename (`OpReq 0xbb` -> `0x0051bff0`): **`C2S 0x63`** (`OnNotifyString`, Fixed **38 B**): `[0x63, sub=0x00, slot:u32_le, name:[u8; 32]]`.

---

## 2. `U-F3T-3`: F3 Tab 3 (`KUiMasterPrentice`, `0xe88e6ea9`) — Master/Prentice (Sư đồ)

1. **Tab 3 Enable Gate (`GetGameData2(0x21)` @ `0x004174bf`, called at `0x00706afc`):**
   - Checks `g_MasterPrentice != NULL && (*(i32*)(g_MasterPrentice + 0x28) & 4) > 0`; else if `*(u8*)0x00b855c0 != 0` sends **`C2S 0x57 sub=0x0e`** (6 B) and disables Tab 3 until `S2C 0x7f` arrives.
2. **Dedicated S2C Protocol: `S2C 0x7f` (`0x005e65d0`, `VariableU32AtOffset1` `[0x7f, wLen:u32, sub_cmd:u8, ...]`):**
   - **`sub = 0x15` (`0x0053e410 -> 0x0053eb20`, `CoreDataChanged(0x80)`):** full lineage tree: NUL-term `words` (`<= 128 B`), NUL-term `root_name`, root `KMasterPrenticeNode` (`0x00540150`: **105-byte** fixed header with `+0x00 u32 flags` [bit 2 = gate], `+0x04 i32 rel_time`, `+0x5c u16 map_count`, `+0x5e u16 str_count`, `+0x64 i32 expire_offset`, `+0x68 u8 online`, then `str_count` NUL strings and `map_count` `(NUL key + 17 B)` entries), followed recursively by `i16 child_count` × `(NUL name + node + children)`.
   - **`sub = 0x16` (`0x0053e470 -> 0x0053e9e0`):** `i16 count`, entries `(NUL name + u32 rel_time + u16 val)`.
   - **`sub = 0x17` (`0x0053e450 -> 0x0053ee30`):** incremental update `[+0x06]` (`0x00..0x19`).
   - **`sub = 0x18` (`0x0053e490`):** control/event `[+0x06]` (`0x00`, `0x0d`, `0x0e`, `0x14`).
3. **C2S Protocol: `C2S 0x57` (`0x0050c0a0..0x0050c254`):**
   - **Framing (`VariableU32AtOffset1`, 6..=134 B):** `[0x57, wLen:u32_le (total_len - 1), sub_cmd:u8, ...]`.
   - Sub sizes: `0x03/0x05/0x0e` = **6 B**; `0x00/0x04/0x0b` = **10 B** (`+0x06: u32`); `0x01` = **11 B** (`+0x06: u32, +0x0a: u8`); `0x02/0x07/0x08/0x09` = **38 B** (`+0x06: [u8;32]`); `0x0a/0x0c/0x0d` = **42 B** (`+0x06: [u8;32], +0x26: u32`); `0x06` = **134 B** (`+0x06: [u8;128]` master words).
   - `BtnCreateTask` sends `C2S 0x26 sub=0x33 param=1`.

---

## 3. `U-F3T-4`: F3 Tab 4 (`KUiMarriageInfo`, `0x7da8d02b`) — Marriage (Kết hôn)

1. **No dedicated Marriage opcode.** Gate (`0x00706b3c -> 0x00683000("Phối ngẫu") -> 0x006886f0`) reads global relation manager (`0x00bb90e8`), populated by **`S2C 0x3e`** (`0x005e5fd0`, `VariableU32AtOffset1` `[0x3e, wLen:u32, sub_cmd:u8, ...]`):
   - **`sub = 0x04` (`0x005e5c10`):** relation stream starting at `+0x07`: tag `0x00` = end; tag `0x01` + NUL `"unit\ngroup"` (`"Phối ngẫu"` at `0x009561a8`); tag `0x02` + `u8 online` + NUL `name` + `u32_le friendliness`.
   - **`sub = 0x09` (`0x005e6007`):** single update (`+0x06 u8 rel_type`: `1=Hảo hữu, 2=Thân nhân, 3=Phối ngẫu, 4=Thù`; `+0x07 i32 state`; `+0x0c` NUL `name`).
   - **`sub = 0x00/0x01/0x0a/0x0c`:** offline (`+0x0b` name) / online (`+0x06` state, `+0x0b` name) / batch online / delete.
2. **Marriage date, Đồng tâm, portraits & skills (`0x007890e0..0x007895c0`):**
   - `KPlayerTask` (`S2C 0x50`): `2015` (Đồng tâm), `2016` (packed date: `year = v / 600`, `month = (v % 600) / 40`, `day = (v % 600) % 40`), `2017` (spouse portrait `1..4` -> `Pic{val-1}`), `2023` (max Đồng tâm).
   - `SkillBox0..4` (`SkillID=865..869`): read `KSkillList` (`S2C 0x6e`).

---

## 4. `crates/jx2-protocol` Coverage Audit

| Dir | Opcode | Legacy Meaning | Wire Framing | `crates/jx2-protocol` Status |
| :--- | :---: | :--- | :--- | :--- |
| S2C | `0x50` | `SyncTaskValue` (Pet + Marriage tasks) | Fixed 9 B | Implemented (`quest.rs:11`) |
| S2C | `0x6e` | `SkillModifierSync` (Pet/Marriage skills) | Fixed 14 B | Implemented |
| S2C | `0x3e` | Relay Friend/Relation Sync | `VariableU32AtOffset1` | Size `-1` only; no `S2cOpcode` variant/codec |
| S2C | `0x7f` | Master/Prentice Sync | `VariableU32AtOffset1` | Size `-1` only; no `S2cOpcode` variant/codec |
| C2S | `0x26` | `C2sNotify` (Pet `0x3f/0x40/0x41/0x42/0x67`, MP `0x33`) | Fixed 6 B | Implemented (`social.rs:830`); add pet sub constants |
| C2S | `0x54` | `C2sItemLockOp` (Pet safe-lock `0x0d/0x0e`) | Fixed 130 B | Implemented (`item.rs:2742`) |
| C2S | `0x63` | `C2sOnNotifyString` (Pet rename `sub=0x00`) | Fixed 38 B | Enum + size only (`opcode.rs:214,325`); no codec |
| C2S | `0x57` | `C2sMasterPrentice` | **`VariableU32AtOffset1` (`6..=134`)** | **Framing bug:** `opcode.rs:312` uses `VariableU16AtOffset1`; no codec |
