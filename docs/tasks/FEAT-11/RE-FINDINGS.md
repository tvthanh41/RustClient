# FEAT-11 Reverse Engineering Findings (`KSubWorld`, `KRegion`, `KNpcSet`, `KNpc`, `KPlayer` & S2C Sync)

> **Status:** Complete â€” corrected 2026-11-10 (remaining unknowns tracked in Â§9)
> **Scope:** Authoritative binary and asset reverse engineering for [`FEAT-11: World Entity Simulation & State Machine`](../../features/FEAT-11-ENTITY-AND-WORLD-SIM.md).
> **Compliance:** Strictly follows [`docs/REVERSE_ENGINEERING_WORKFLOW.md`](../../REVERSE_ENGINEERING_WORKFLOW.md) and [`AGENTS.md`](../../../AGENTS.md).

---

## 1. Binary & Asset Inventory (Reproducible Evidence)

| Artifact | Path | Format | Size (Bytes) | SHA-256 | Base / Segment Mapping |
| :--- | :--- | :--- | :---: | :--- | :--- |
| **GameServer (Unpacked)** | `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin` | ELF64 x86-64 (UPX unpacked) | `25,399,296` | `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224` | `LOAD0`: `vaddr 0x400000..0x1a1c72e -> foff 0x0`<br/>`LOAD1`: `vaddr 0x1c1c740..0x1f5af40 -> foff 0x161c740` |
| **Client Core (Unpacked)** | `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` *(unpacked from `D:\Games\Volam\Client-2021-Offline-Original\z.exe`)* | PE32 x86 | `19,681,280` | `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` | `ImageBase = 0x00400000` (`foff = VA - 0x00400000`) |
| **Settings Archive** | `D:\Games\Volam\Client-2021-Offline-Original\data\settings.pak` | Kingsoft PAK | `8,452 entries` | *(Verified via `jx2-vfs`)* | Contains `\settings\npcs.txt`, `\settings\npc_wuxing.txt`, `\settings\player\player_setting.ini`, `\settings\npc\npc_settings.ini`, `\settings\npcres\*.txt` |

### Reproduction Commands
```powershell
# Disassemble GameServer (ELF64)
C:\msys64\ucrt64\bin\objdump.exe -b binary -m i386:x86-64 --adjust-vma=0x400000 -D -M intel `
  --start-address=0x00649000 --stop-address=0x0064c500 `
  D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin

# Disassemble Client (PE32)
C:\msys64\ucrt64\bin\objdump.exe -d -M intel `
  --start-address=0x004e1760 --stop-address=0x004e6500 `
  C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe
```

---

## 2. Client `KProtocolProcess` S2C Dispatch Table (`z_unpacked.exe`)

Initialized in `KProtocolProcess::KProtocolProcess` at **`VA 0x004e1760..0x004e1eea`**:

| Opcode | Handler VA | Wire Size (`g_nProtocolSize`) | Symbolic Name | Purpose & Key Side Effects |
| :---: | :---: | :---: | :--- | :--- |
| `0x20` | `0x004e28e0` | `9` (`0x09`) | `s2c_synctime` *(previously mislabelled `s2c_login`, corrected 2026-11-10)* | Echoes C2S `0x20` RTT ping/sync tick (`SO2GameSvrD` `0x00487eb6..0x00487f84` -> client `0x00489aa0` updates `[KPlayer+0x66c8]`) |
| `0x21` | `0x004e2980` | `1` | `s2c_syncend` | Initial world sync complete |
| `0x22` | `0x004e2830` | `14` (`0x0e`) | `s2c_syncworld` | Reads `dwSubWorldID` (`+0x01`), `dwRegionIdx` (`+0x05`), `btWeather` (`+0x09`); invokes `SubWorld[0].LoadMap(dwSubWorldID, dwRegionIdx)` (`0x0052cf50`) |
| `0x23` | `0x004e2a90` | `273` (`0x111`) | `s2c_playernormalsync` | Initializes local `Player` (`0x00cad0c0`) and allocates/binds the local player's `KNpc` slot (`Player.m_nIndex` at `0x00cad188`) |
| `0x24` | `0x004e3050` | `-1` (`u32` len at `+1`, `300 + name_len`) | `s2c_npcnormalsync` | Full spawn/update sync for an NPC or remote player (`u32 wLength` at `+1`, `300` header bytes + NUL-terminated `m_szName`) |
| `0x25` | `0x004e47b0` | **`17` (`0x11`)** | `s2c_npcplayertypenormalsync` / `s2c_npcposminsync` | **Fixed 17-byte** position, HP%, direction, camp, and mode update for an existing NPC/player |
| `0x26` | `0x004e50e0` | `-1` (`u32` len at `+1`, `23` or `31`) | `s2c_npccommandsync` | Command/action sync (`23` bytes normally; `31` bytes when `cmd == 3` (`DO_SKILL`) or `cmd == 0x19` (`25`)) |
| `0x27` | `0x004e5270` | **`23` (`0x17`)** | `s2c_npcsecondarysync` | Secondary **command-state** sync (face-source `9`, forced-move `0x0e`; dispatches to `KNpc` handler at `0x0049d170`, only `cmd_state 1..=0x14` valid) |
| `0x28` | `0x004e5390` | `-1` (`u32` len at `+1`) | `s2c_npcchat` *(corrected 2026-11-10: `u32` len at `+1`, `msg_type` at `+0x05`)* | Overhead chat bubble & local/system chat message (`SO2GameSvrD` `0x00652256`, client `0x004be830`) |
| `0x29` | `0x004e5300` | **`9` (`0x09`)** *(handler reads `+0x01..+0x05`)* | `s2c_npcremovesync` | `[0x29, dwID: u32, pad: [u8; 4]]`: removes entity from region and `NpcSet` (`NpcSet.Remove(idx, 1)` at `0x004944e0`) if `idx != Player.m_nIndex` |
| `0x2a` | `0x004e5480` | **`9` (`0x09`)** | `s2c_npcdeathsync` | `[0x2a, dwID: u32, dwParam: u32]`: triggers `SendCommand(DO_DEATH = 8)` on target `KNpc` |
| `0x2b` | `0x004e5b60` | `21` (`0x15`) | `s2c_misslesync` | Spawns/updates a projectile missile |
| `0x2c` | `0x004e5e10` | `-1` (`u32` len at `+1`) | `s2c_objaddsync` | Spawns a ground object (`KObj`) into a region |
| `0x2d` | `0x004e6040` | `6` (`0x06`) | `s2c_objsyncstate` | Updates ground object state (`+0x01: u8 state, +0x02: u32 id`) |
| `0x2e` | `0x004e6140` | `-1` (`u32` len at `+1`) | `s2c_objsynctrap` | Triggers ground trap animation (reads `[ecx+1] - 0x20` tail string at `0x004e61e1`) |
| `0x2f` | `0x004e6350` | `6` (`0x06`) | `s2c_objremove` | Removes ground object (`+0x01: u32 id, +0x05: u8 sound_flag`) |
| `0x40` | `0x004e54f0` | `25` (`0x19`) | `s2c_npcsyncwithoutpos` | Updates NPC doing/camp/state flags without modifying MPS coordinates |
| `0x6d` | `0x004e4270` | **`9` (`0x09`)** | `s2c_npcminsync` | `[0x6d, dwID: u32, packed_bits: u32]`: state-only min sync (`life_pct`, `dir`, camp/flags). **No position delta** (see Â§3.3). |
| `0x7e` | `0x004e5640` | **`21` (`0x15`)** | `s2c_npcmedsync` | Medium NPC state & position sync (`21` bytes, updates or spawns entity) |

---

## 3. Critical Protocol Corrections Discovered via Cross-Binary Verification

Cross-referencing the server packers in `SO2GameSvrD_unpacked.bin` with the client handlers in `z_unpacked.exe` uncovered **three critical discrepancies** in earlier FEAT-05 assumptions that **must** be corrected in `crates/jx2-protocol` and `crates/jx2-world`:

### 3.1. Correction 1 â€” `PackedNpcPosition` Encodes 24-Bit `(mps_x, mps_y)` Pixel Coordinates, NOT `(map_x, off_x, map_y)`

- **Previous Assumption (`crates/jx2-protocol/src/npc.rs`):** Treated `dw1` and `dw2` as `(map_x: u16, off_x: u8, map_y: u16, life_per: u8, dir: u8)`.
- **Observed Binary Truth (Confidence: `observed`, 100%):**
  - **GameServer (`KNpc::NormalSync` at `VA 0x006493ac..0x006493df` & `KNpc::BroadCastState` at `VA 0x0064971a..0x00649763`):**
    1. Calls `KNpc::GetMpsPos(&mps_x, &mps_y)` (`VA 0x004ae10e`).
    2. Packs `dw1` and `dw2`:
       ```c
       uint32_t dw1 = (mps_x & 0x00FFFFFFu) | ((mps_y & 0xFFu) << 24);
       uint32_t dw2 = ((mps_y >> 8) & 0xFFFFu)
                    | ((life_percent & 0xFFu) << 16)
                    | ((dir & 0x3Fu) << 24)
                    | ((flag_bit30 & 0x1u) << 30);
       ```
  - **Client (`KProtocolProcess::s2c_NpcNormalSync` at `VA 0x004e3122..0x004e3163` & `s2c_NpcPosMinSync` at `VA 0x004e4800..0x004e4855`):**
    ```c
    // 0x24 layout: id at +0x05, dw1 at +0x09, dw2 at +0x0D.
    // 004e3122: mov edx, [ebp-0xc]
    // 004e3125: mov eax, [edx+0x9]   ; dw1
    // 004e3128: and eax, 0x00FFFFFF  ; mps_x = dw1 & 0x00FFFFFF
    // 004e3133: mov edx, [ecx+0x9]   ; dw1
    // 004e3136: and edx, 0xFF000000
    // 004e313c: shr edx, 0x18        ; (dw1 >> 24) & 0xFF
    // 004e3145: mov ecx, [eax+0xD]   ; dw2
    // 004e3148: and ecx, 0x0000FFFF
    // 004e314e: shl ecx, 0x8
    // 004e3151: add ecx, edx         ; mps_y = ((dw2 & 0xFFFF) << 8) + ((dw1 >> 24) & 0xFF)
    // 004e315A: mov eax, [edx+0xD]   ; dw2
    // 004e315D: and eax, 0x3F
    // 004e3160: sar eax, 0x18        ; dir = (dw2 >> 24) & 0x3F
    ```

### 3.2. Correction 2 â€” Opcode `0x25` (`S2C_NpcPosMinSync`) Is Fixed 17 Bytes (`0x11`), NOT Variable-Length

- **Previous Assumption (`crates/jx2-protocol/src/opcode.rs`):** Classified `0x25` as `PacketFraming::VariableU16` (`S2cPlayerSync`).
- **Observed Binary Truth (Confidence: `observed`, 100%):**
  - Server builds `0x25` in `KNpc::BroadCastState` (`VA 0x00649704..0x0064995d`) with `mov edx, 0x11` (`17` bytes) passed to `SendData`.
  - Client handler `VA 0x004e47b0` reads a **fixed 17-byte struct**:
    | Offset | Type | Field | Description |
    | :---: | :---: | :--- | :--- |
    | `+0x00` | `u8` | `opcode` | `0x25` |
    | `+0x01` | `u32` | `dw_id` | Network entity ID (`m_dwID`) |
    | `+0x05` | `u32` | `dw1` | `PackedNpcPosition` word 1 (`mps_x[23:0] \| (mps_y[7:0] << 24)`) |
    | `+0x09` | `u32` | `dw2` | `PackedNpcPosition` word 2 (`mps_y[23:8] \| (life_pct << 16) \| (dir << 24) \| (bit30 << 30)`) |
    | `+0x0d` | `u16` | `flags1` | Bits `0..2`: `camp`, Bit `3`: `flag3`, Bit `4`: `is_sit`, Bit `5`: `flag5`, Bit `6`: `flag6`, Bit `7`: `flag7`, Bits `8..11`: `val8`, Bits `12..15`: `doing_hint` |
    | `+0x0f` | `u16` | `flags2` | Bit `0`: `flag0`, Bits `1..4`: `mode_val` |
  - **Handler semantics re-verified `2026-11-10` (LongCat review F7/F8/F15/F16):**
    - **Entry gate:** `VA 0x004e4906 cmp dword [entity+0x50], 0` / `jge` â€” a negative region value makes the handler **skip the entity entirely** (no life, no movement, no snap).
    - **Non-local gate:** `0x004e4938 call 0x409ee0` / `cmp eax,1` / `jz 0x004e4a29` â€” `life_percent` (attribute `2`, plus a forced attribute `1 = 100`) is **not** applied to the local player.
    - **`dir` gate:** `0x004e4be2 call 0x409ee0` / `cmp eax,1` / `jz 0x004e4c0f`, **and** `0x004e4be7`/`0x004e4bf5` require `m_Doing != 5` and `!= 6`, so `SetDir` (`0x48fa90`) runs only for a non-local entity that is not casting/magic.
    - **Sit/stand correction (`0x004e4a29..0x004e4aa4`):** `not_casting = !(m_Doing == 5 || m_Doing == 6)`; when `flags1` bit `4` (`is_sit`) disagrees with `not_casting`, the client issues local `SendCommand(8, â€¦)` (`is_sit == 0`) or `SendCommand(9, â€¦)` (`is_sit != 0`). The `8`/`9` â†” sit/stand polarity is unresolved (`TODO(FEAT-11-05D)`).
    - **Camp ordering (`0x004e4e9d..0x004e4eb8`):** `movzx edx, word [packet+0x0d]` / `and edx, 7` / `push 0x9b` / `call 0x514520` â€” attribute `0x9b` (`flags1 & 0x7`) is applied **after** the interpolation block, not together with `life`/`dir`.

### 3.3. Correction 3 â€” Unknown Entity Recovery via `C2S 0x26` sub-opcode 0 and Remove/Death/Min State Syncs (`0x29`, `0x2a`, `0x6d`)

- **Unknown Entity Recovery (`C2S_Notify` = `0x26`, sub-opcode `0`, 6 bytes `[0x26, 0x00, dwID: u32]`):**
  - In `s2c_NpcMinSync` (`0x6d`, `VA 0x004e46e6..0x004e478d`) and `s2c_NpcPosMinSync` (`0x25`, `VA 0x004e4ffa..0x004e50c3`), when `NpcSet.SearchID(dwID)` (`VA 0x00493020`) returns `0` (entity not yet spawned on client):
  - `SendNpcRequest` (`VA 0x00507c90`) writes `opcode = 0x26`, `sub_opcode = 0x00`, then the `u32` ID at `+0x02`, for a total length of **6 bytes**.
  - It is the existing `C2sNotify { sub_opcode: 0x00, param: dwID }` packet (`C2sOpcode::Notify = 0x26`, `Fixed(6)`). It is **not** `0x31`; `0x31` is `C2sOpcode::CleanEnhance2Room` (`Fixed(4)`).
  - The client refuses to send while the local `NpcSet` count is `>= 254` (`cmp eax, 0xfe` at `VA 0x004e5011`) and uses a timestamp cache at `0xa64e4c` / `[+0x36d2d0]` for per-ID throttling.
  - The server responds with a full `0x24` (`S2C_NpcNormalSync`) packet.
- **`0x29` (`S2C_NpcRemoveSync` at `VA 0x004e5300`):**
  - Wire size is **fixed `9` bytes** in both `z_unpacked.exe` (`g_nProtocolSize[0x29] = 9` at `VA 0x008F7630`) and `SO2GameSvrD_unpacked.bin` (`mov ecx, 0x9` at `VA 0x006403fe`/`0x00640c0b`): `+0x00` `u8 = 0x29`, `+0x01` `u32 dwID`, `+0x05..+0x09` 4 trailing padding bytes (uninspected by handler; earlier `5`-byte note reflected only the 5 bytes read by `0x004e5300`, corrected 2026-11-10).
  - Calls `idx = NpcSet.SearchID(dwID)`. If `idx > 0 && idx != Player.m_nIndex`, calls `NpcSet.Remove(idx, 1)` (`VA 0x004944e0`) and clears the request entry (`VA 0x00492f70`).
- **`0x2a` (`S2C_NpcDeathSync` at `VA 0x004e5480`):**
  - Fixed `9` bytes: `+0x00` `u8 = 0x2a`, `+0x01` `u32 dwID`, `+0x05` `u32 dwParam`.
  - Looks up `idx = NpcSet.SearchID(dwID)` and transitions the NPC into `DO_DEATH` (`8`).
- **`0x6d` (`S2C_NpcMinSync` at `VA 0x004e4270`) â€” state-only sync, no position:**
  - Fixed `9` bytes: `+0x00` `u8 = 0x6d`, `+0x01` `u32 dwID`, `+0x05` `u32 packed`.
  - The earlier `dx/dy/doing/life/dir` layout was a mis-disassembly starting mid-instruction at `VA 0x004e42b9`. The real extraction starts at `VA 0x004e42bc`:
    | Mask (`packed`) | Observed use |
    | :--- | :--- |
    | `packed & 0xFF` | `life_percent`; written as current life (max 100) into `KNpcRes` at `VA 0x004e4376` |
    | `(packed >> 8) & 0x3F` | `dir` (`0..63`); passed to `0x48fa90` when `m_Doing != 5` and `!= 6` (`Death`/`Corpse`; historically mislabeled `do_skill`/`do_magic` prior to `TASK-11-06-29`, `VA 0x004e4572`) |
    | `(packed >> 14) & 1` | flag bit 14 (`VA 0x004e42e0`) |
    | `(packed >> 15) & 1` | flag bit 15 (`VA 0x004e42ef`) |
    | `(packed >> 16) & 0x7` | 3-bit value passed to `KNpcRes` param `0x9b` (`VA 0x004e4319`) |
    | `(packed >> 19) & 0x3` | 2-bit flag for `0x200000` (`VA 0x004e4307`) |
    | `(packed >> 20) & 0xFF` | 8-bit value read through `0x4abb50` / written through `0x4abb70` (camp-like; semantics **not yet confirmed**, `VA 0x004e4316`) |
    | `(packed >> 28) & 1` | flag applied via `0x48a0d0(..., 4, ...)` (`VA 0x004e432e`) |
    | `(packed >> 29) & 1` | flag `0x8000000` (`VA 0x004e433a`) |
    | `(packed >> 30) & 1` | flag `0x40000` (`VA 0x004e4346`) |
  - **`0x6d` contains no `(mps_x, mps_y)` and must not drive interpolation.** `dx/dy`-based interpolation is only valid for `0x25` (see Â§4).

### 3.4. Correction 4 â€” Opcode `0x7e` (`S2C_NpcMedSync`) Fixed 21 Bytes (`0x15`, `VA 0x004e5640`)
- **Observed Binary Truth (Confidence: `observed`, 100%):**
  - In `z_unpacked.exe` at `VA 0x004e5640`, reads fixed 21 bytes:
    | Offset | Type | Field | Description / Handler Logic |
    | :---: | :---: | :--- | :--- |
    | `+0x00` | `u8` | `opcode` | `0x7e` |
    | `+0x01` | `u32` | `dw_id` | Target entity network ID |
    | `+0x05` | `u32` | `dw_pos_x` | Lower 24 bits = `mps_x & 0x00FFFFFF` (`VA 0x004e5689`); upper 8 bits = `life_percent` (`(dw >> 24) & 0xFF` -> `0x00514520(2, life)` at `VA 0x004e56a6`) |
    | `+0x09` | `u32` | `dw_pos_y` | Lower 24 bits = `mps_y & 0x00FFFFFF` (`VA 0x004e5698`); upper 8 bits = `dir` (`(dw >> 24) & 0xFF` -> `0x0048fa90(dir)` at `VA 0x004e56b8`) |
    | `+0x0d` | `u32` | `dw_param` | Auxiliary parameter (skill/action id query at `VA 0x004e5668`) |
    | `+0x11` | `u16` | `word_param` | Setting index / animation frame count (`VA 0x004e56c7`) |
    | `+0x13` | `u8` | `byte_param1` | Action or camp modifier (`VA 0x004e56d1`) |
    | `+0x14` | `u8` | `byte_param2` | Reserved / flags (completing 21-byte frame) |
  - If target `dw_id` is not present in local `NpcSet` (`VA 0x004e5722`), spawns a provisional entity via `KNpcSet::Add` (`VA 0x004955b0`) at `(mps_x, mps_y)`; otherwise updates position and state.

### 3.5. Correction 5 â€” Opcode `0x27` (`S2C_NpcSecondarySync`) Fixed 23 Bytes (`0x17`, `VA 0x004e5270`)
- **Observed Binary Truth (Confidence: `observed`, re-verified `2026-11-10`):**
  - Fixed 23-byte secondary **command** sync. `+0x01..+0x04` is **padding, not a header**: the server packer (`SO2GameSvrD_unpacked.bin` `VA 0x00649541..0x00649570`, length argument `0x17` at `VA 0x00649585`) writes only the fields listed below, and the client handler never reads `+0x01..+0x04`. *(Corrected 2026-11-10: the previous `dw_len` / "Packet header length" row was fabricated.)*
    | Offset | Type | Field | Description |
    | :---: | :---: | :--- | :--- |
    | `+0x00` | `u8` | `opcode` | `0x27` |
    | `+0x01` | `[u8; 4]` | `padding` | **Never written by the server**, never read by the client â€” not a length/header |
    | `+0x05` | `u32` | `dw_id` | Target entity network ID |
    | `+0x09` | `u8` | `cmd_state` | Secondary command state; **only `1..=0x14` are dispatched** (see below) |
    | `+0x0a` | `i32` | `param1` | Command-specific (state `9`: source entity `dw_id`; state `0x0e`: target `mps_x`) |
    | `+0x0e` | `i32` | `param2` | Command-specific (state `0x0e`: target `mps_y`) |
    | `+0x12` | `i32` | `param3` | Command-specific; **unused** by states `9` and `0x0e` |
    | `+0x16` | `u8` | `flag` | When non-zero, the local player is also processed |
  - **Dispatch path:** `VA 0x004e5270` looks up `dw_id`; if the entity is the local player **and** `flag == 0`, the packet is ignored. Otherwise it calls `FUN_0049d170(cmd_state, param1, param2, param3, flag, 0)` (`VA 0x0049d170`), which range-checks `cmd_state` (`cmp dword [ebp-0x894],0x13` / `ja` at `VA 0x0049d299`/`0x0049d2a0`) and jumps through the 20-entry table at `VA 0x0049eb70`, indexed by `cmd_state - 1`. **`cmd_state = 0x17` (23) is out of range and falls through to the epilogue: it does nothing.**
  - **Verified states:**
    - `9` (`VA 0x0049d957`): **face / turn toward the entity** named by `param1` â€” entity lookup `0x50ff90` â†’ `GetMpsPos` `0x48f030` Ã—2 â†’ `GetDirIndex` `0x4afbc0` â†’ `GetDir` `0x48fa70` â†’ `SetDir` `0x48fa90`. There is **no hurt-frame write**; `param1` is an entity id, not a frame count.
    - `0x0e` (14, `VA 0x0049e026`): **forced position move** via `SetMpsPos` (`VA 0x0050f2e0`), the same helper used by `0x25`.
  - `0x27` therefore does **not** drive `NpcCommand::Hurt` / `NpcCommand::KnockBack`; both were unsupported inferences. Remaining states `1..=0x14` are tracked in `TODO(FEAT-11-05H)`.

### 3.6. Correction 6 â€” Authoritative S2C Opcode Table Discrepancies & Debt Tracking (`0x2b..0x2f`)
Cross-referencing the client handler registration function `KProtocolProcess::KProtocolProcess` at `VA 0x004e181a` (`0xe0b60`) and `g_nProtocolSize` (`VA 0x008F758C`) with `crates/jx2-protocol/src/opcode.rs` revealed major semantic misnomers introduced during earlier exploratory work:
1. **`0x22` is `s2c_syncworld` (14 bytes), NOT `CurPlayerSync`:**
   - Handler at `VA 0x004e2830` reads `subworld_id: u32` (`+1`), `region_id: u32` (`+5`), and `weather: u8` (`+9`). The legacy `S2cCurPlayerSync` with `player_id/status/camp` was semantically wrong and must be replaced by `S2cSyncWorld`.
2. **`0x25` is `s2c_npcposminsync` (17 bytes fixed), NOT variable min 200:**
   - Handler at `VA 0x004e47b0` expects exactly 17 bytes (`[0x25, dw_id: u32, PackedNpcPosition: 8B, flags1: u16, flags2: u16]`). No form with `min_size = 200` exists.
3. **`0x29` is `s2c_npcremovesync` (9 bytes fixed on wire), NOT `SysMsgSync`:**
   - Framed as `9` bytes in `z_unpacked.exe` (`VA 0x008F7630`) and `SO2GameSvrD` (`VA 0x006403fe`); handler at `VA 0x004e5300` reads `dw_id: u32` (`+1`) and removes the entity via `NpcSet.Remove(idx, 1)` at `VA 0x004944e0` (bytes `+5..+9` are padding).
4. **`0x2a` is `s2c_npcdeathsync` (9 bytes fixed), NOT `PlayerDeathSync` 6 bytes (nor `0x67`):**
   - Handler at `VA 0x004e5480` reads `dw_id: u32` (`+1`) and `dw_param: u32` (`+5`), issuing `DO_DEATH = 8` to the target NPC. Note: legacy `opcode.rs` also held a placeholder `NpcDeathSync = 0x67`, whereas `z_unpacked.exe` routes `0x67` to variable handler `VA 0x004ecf60` (`g_nProtocolSize[0x67] = -1`); `0x67` is renamed `Unverified0x67` under `TODO(FEAT-11-04A)`.
5. **`0x2b..0x2f` Object / Missile Handlers (Tracked as `// TODO(FEAT-12-OBJECTS-MISSILES)`):**
   - In `opcode.rs`: legacy `ObjAddSync = 0x2b Fixed(21)`, `ObjRemoveSync = 0x2c Fixed(6)`, `ObjStateSync = 0x2d Fixed(10)` were inconsistent with `z_unpacked.exe`.
   - In `z_unpacked.exe` (`VA 0x008F7638..0x008F7648`): `0x2b` (`VA 0x004e5b60`) is `s2c_misslesync` (`21` bytes); `0x2c` (`VA 0x004e5e10`) is `s2c_objaddsync` (`-1`, variable `u32` len at `+1`); `0x2d` (`VA 0x004e6040`) is `s2c_objsyncstate` (`6` bytes); `0x2e` (`VA 0x004e6140`) is `s2c_objsynctrap` (`-1`, variable `u32` len at `+1`, corrected from earlier `9`-byte estimate); `0x2f` (`VA 0x004e6350`) is `s2c_objremove` (`6` bytes, corrected from earlier `5`-byte estimate).
   - Per Anti-Recurrence Rule (c), these are tracked with explicit `// TODO(FEAT-12-OBJECTS-MISSILES)` comments in `crates/jx2-protocol/src/opcode.rs` and documented in `INDEX.md`. Until FEAT-12, these variants stay `RawUnknown`/`Unsupported`.

### 3.7. Verified `0x24`, `0x40`, `0x7e` & `0x23` Field Offsets (`FEAT-11` scope, corrected `2026-11-10`)

The following offsets were re-verified from both `z_unpacked.exe` and `SO2GameSvrD_unpacked.bin`. Fields not listed are explicitly deferred to Â§9.

**`0x24` `S2C_NpcNormalSync` (minimum `300 + name_len` bytes, `VA 0x004e3050` / `0x006495a0`):**

| Offset | Type | Field | Evidence / Consumer |
| :---: | :---: | :--- | :--- |
| `+0x01` | `u32` | `wLength` (`total_len - 1`) | Client S2C framer `0x0040eb38`; server `0x006496fe` |
| `+0x05` | `u32` | `dw_id` | `NpcSet.Add` / `SearchID` key (`VA 0x004e3172`) |
| `+0x09` | `u32` | `dw1` | Packed position word 1 (`VA 0x004e3122`) |
| `+0x0d` | `u32` | `dw2` | Packed position word 2 (`VA 0x004e3142`; carries `life_percent` & `dir`) |
| `+0x13` | `u32` | `npc_setting_idx` | Upper 16 = template id, lower 16 = level; passed to `NpcSet.Add` (`VA 0x004e3172`) |
| `+0x17` | `u8` | `kind` | Stored to `KNpc +0x108` (`VA 0x004e325a`) |
| `+0x18` | `i8` | `figure_or_series` | Stored to `KNpc +0xa8` (`VA 0x004e326a`). Same slot that `0x23` `+0x08` fills with the `0..3` body-figure id; whether NPC `+0x18` is a figure or a five-element series is **U-4** — do not label it `series` until settled. |
| `+0x19..+0x23` | `[i16; 5]` | `equipment.slots_19_21` | Raw appearance/slot words (`0x4a9820(0..=1)`, `0x4a9930(0..=1)`, `0x4a99f0`; item-slot mapping deferred) |
| `+0x23` | `u16` | `equipment.packed_23` | Bitfield `& 0x7FF` / `(& 0xF800) >> 11` -> `0x0049a3c0` |
| `+0x25` | `i16` | `equipment.param_25` | Appearance param -> `0x004eeb60` |
| `+0x27` | `u8` | `equipment.equip_byte_27` | Appearance/slot byte -> `0x004e33eb -> 0x004a99f0` (`0x00649c82`) |
| `+0x28` | `i16` | `equipment.equip_word_28` | `movsx ecx, word ptr [eax+0x28]` at `0x004e3389 -> 0x004a9820(2)` (`0x00649b12`) |
| `+0x2a` | `i16` | `equipment.equip_word_2a` | `0x004e33b3 -> 0x004a9930(2)` (`0x00649b00`) |
| `+0x2c` | `i16` | `equipment.equip_word_2c` | `0x004e343a -> 0x004a9820(3)` (`0x00649c93`) |
| `+0x2e..+0x3a` | `[u16; 6]` | `equipment.extra_slots` | 2-iteration loop at `0x004e34c7..0x004e352d` reading `+0x2e` (`0x4e34e5`), `+0x32` (`0x4e34ff`), `+0x36` (`0x4e3519`) -> `0x004a9a60` |
| `+0x3a` | `u16` | `state_flags` | Client `MOVZX EDX, word [EBP+0x3a]` (`0x004e35eb`) |
| `+0x3c` | `u8` | `state_byte` | Initial doing table index `0x00875200` -> `KNpc::SendCommand` (`0x004e3665` / `0x00649978`) |
| `+0x3d..+0x42` | `[u8; 5]` | `stats_3d_41` | Speed/radius/action modifiers |
| `+0x42` | `u8` | `camp` | `m_Camp` (`[KNpc+0xAA]`, `0x004e3535` / `0x00649942`) |
| `+0x43..+0x57` | `[i32; 5]` | `command_params` | Arguments 0..4 passed to `KNpc::SendCommand` (`0x004e367d..0x004e36f7`) |
| `+0x57..+0x5e` | `[u8; 7]` | `aux_flags_57_5d` | Mixed block: `+0x57` `u8`, `+0x58` nibble-packed `u8`, `+0x59` `i8`, `+0x5a..+0x5e` 32-bit dword (`cmp eax, [ecx+0x5a]` at `0x004e35b6` -> `0x004fb870`) |
| `+0x5e..+0x72` | `[u32; 5]` | `linked_npc_ids` | Companion/pet/linked entity IDs (`0x004e3a3b`) |
| `+0x72` | `u32` | `master_id` | Master/owner ID |
| `+0x76` | `u32` | `tong_banner_raw` | Guild banner/emblem word (`0x004e3851..0x004e393f`) |
| `+0x7a` | `u32` | `tong_name_id` | `[KNpc+0x264]` (`0x004e397e`) |
| `+0x7e..+0x9e` | `[u8; 32]` | `tong_name` | `m_szTongName` (`[KNpc+0x214]`, `0x004e398a` / `0x00649e00`) |
| `+0x9e..+0xbe` | `[u8; 32]` | `tong_title` | `m_szTongTitle` (`[KNpc+0x238]`, `0x004e39bb` / `0x00649e9b`) |
| `+0xbe` | `u32` | `tong_figure` | `[KNpc+0x25c]` (`0x004e39f4`) |
| `+0xc2` | `u8` | `tong_flag` | `[KNpc+0x260]` (`0x004e3a06`) |
| `+0xc3..+0xc7` | `u8, u8, u16` | `mount_aura_*` | Mount/aura effect params (`0x004e3726` / `0x004e37fd -> 0x005500b0`) |
| `+0xc7..+0xcb` | `u32` | `aux_c7` | `[KNpc+0xb0]` (`0x004e373a`) |
| `+0xcb..+0xeb` | `[u8; 32]` | `secondary_name` | Copied via `0x004abc00` -> `[KNpc+0x2ac]` (`0x004e3a15`) |
| `+0xeb..+0x10b` | `[u8; 32]` | `stall_name` | `m_szStallName` (`[KNpc+0x1ec]`, `0x004e3945` / `0x00649dc5`) |
| `+0x10b` | `[u8; 32]` | `title` | Copied to `KNpc +0x33f4` (`VA 0x004e320b`) |
| `+0x12b` | `[u8]` (variable) | `name` | Copied to `KNpc +0x84` (`VA 0x004e31c3`); length = `total_len - 0x12b` |

- **Correction `2026-11-10`:** ~~Previously wrote *"Not in 0x24 (verified): camp, life, doing, tong/stall strings."*~~ That claim was **false**: `0x24` explicitly carries `camp` (`+0x42`), `state_byte` (`+0x3c` -> table `0x00875200`), `command_params` (`+0x43..+0x57`), `tong_name`/`tong_title`/`stall_name` (`+0x7e`/`+0x9e`/`+0xeb`), `secondary_name` (`+0xcb`), the full paperdoll region `+0x19..+0x3a` (including `+0x27/+0x28/+0x2a/+0x2c` and `+0x2e..+0x3a`), and `life_percent`/`dir` in `PackedNpcPosition::dw2`. Residual TODOs in `TODO(FEAT-11-05A)` cover only high-level slot-to-item semantics and minor speed/flag bytes (`stats_3d_41`, `aux_flags_57_5d`, `aux_c7`).
- **`INITIAL_DOING_TABLE` caveat (`2026-11-10`):** the 29-entry `INITIAL_DOING_TABLE` at `VA 0x00875200` holds **`KNpc` command ids**, not `NpcDoing` values. Entry `27` is `30` (dword at `VA 0x0087526C` = `1E 00 00 00`), which is **outside** the `NpcDoing` range `0..=28` and would silently collapse to `Stand` if routed through `NpcDoing::from_u8`. See `TODO(FEAT-11-05I)`.
- **Duplicate-`dw_id` behaviour:** the handler never searches for an existing entity â€” it resolves the template and unconditionally calls `KNpcSet::Add` (`VA 0x004955b0`) then `SetID` (`VA 0x00470a20`). Any Rust-side "update on duplicate" is a deliberate robustness deviation, not client behaviour.

**`0x40` `S2C_NpcSyncWithoutPos` (25 bytes, `SO2GameSvrD` `VA 0x0064abca..0x0064acdc`, `z_unpacked.exe` `VA 0x004e54f0..0x004e5540`):**

Corrected 2026-11-10: `+0x09` and `+0x0d` pack **per-axis 24-bit coordinates** rather than `PackedNpcPosition` (`dw1`/`dw2`):

| Offset | Type | Field |
| :---: | :---: | :--- |
| `+0x01` | `u32` | `dw_id` |
| `+0x05` | `u32` | `npc_setting_idx` (provisional spawn) |
| `+0x09` | `u32` | `(mps_x & 0x00FF_FFFF) \| ((life_percent as u32) << 24)` |
| `+0x0d` | `u32` | `(mps_y & 0x00FF_FFFF) \| ((duration_s as u32) << 24)` (`client_ticks = duration_s * 18`) |
| `+0x11..+0x18` | `[u8; 8]` | state/flags, field map **deferred** (Â§9) |

**`0x7e` `S2C_NpcMedSync` (21 bytes, `VA 0x004e5640`):**

| Offset | Type | Field |
| :---: | :---: | :--- |
| `+0x01` | `u32` | `dw_id` |
| `+0x05` | `u32` | `(mps_x & 0x00FF_FFFF) \| ((life_percent as u32) << 24)` (`0x004e56a6 -> 0x00514520(2, life)`) |
| `+0x09` | `u32` | `(mps_y & 0x00FF_FFFF) \| ((dir as u32) << 24)` (`0x004e56b8 -> 0x0048fa90(dir)`) |
| `+0x0d` | `u32` | `related_id` (looked up through `NpcSet.SearchID`, `VA 0x004e5668`) |
| `+0x11` | `u16` | `word_param` (opaque, Â§9) |
| `+0x13` | `u8` | `byte_param1` (opaque, Â§9) |
| `+0x14` | `u8` | `byte_param2` (opaque, Â§9) |

**`0x23` `S2C_PlayerNormalSync` (273 bytes, `VA 0x004e2a90`):**

> **Correction `2026-11-11` (third review):** the earlier bullet below claimed `0x23` never calls
> `SetMpsPos` and that `+0x07`/`+0x08` were a packed sex/series byte and a level. Both claims were
> wrong. The handler reads distinct identity bytes and applies `+0x35/+0x39` through
> `FUN_0050f6f0` → `FUN_0050f2e0`; see the table and the `§3.10` evidence.
> **Remediated `2026-11-11` (`Task-11-05-04`):** the Rust `WorldSyncHandler` now applies the login
> position through `WorldState::set_entity_mps_pos` when both axes are non-negative; the
> `[npc+0x4c] == method` gate stays an open deviation (U-2).

| Offset | Type | Field | Client consumer / evidence |
| :---: | :---: | :--- | :--- |
| `+0x03` | `u32` | `player_id` | `KNpcSet::SearchID` / local-player bind |
| `+0x07` | `u8` | `sex` | `KNpc+0xa9` (`0x004e2bde..0x004e2be1`); wire `1 = male`, `2 = female` |
| `+0x08` | `u8` | `figure` | `KNpc+0xa8` (`0x004e2bcf..0x004e2bd2`); `0..3` body-template selector |
| `+0x09` | `u8` | `level` | `KNpc+0xae` word (`0x004e2bea..0x004e2bf2`) |
| `+0x0a` | `u8` | `camp` | `KNpc+0xaa` (`0x004e2bff..0x004e2c02`) |
| `+0x0b` | `u8` | unread | never dereferenced by `FUN_004e2a90` |
| `+0x0c` | `u8` | `aux_0c` | `FUN_0053cdc0(player+0x5da0)` + `KNpc+0x210` (`0x004e2dc4..0x004e2de0`) |
| `+0x0d` | `u32` | `exp_low` | `KNpc+0x38a0` (`0x004e2c5e`) |
| `+0x11` | `u32` | `exp_high` | `KNpc+0x38a4` (`0x004e2c67`) |
| `+0x15..+0x1f` | `5 × u16` | stat words | five `u16` reads (`VA 0x004e2c90..0x004e2cb0` region) |
| `+0x1f` | `u32` | `field_1f` | `KNpc+0x38a8` (`0x004e2c76..0x004e2c79`); later recomputed by `FUN_004aa1d0` |
| `+0x23` | `u32` | `life` | attribute 2 (`0x004e2d5b..0x004e2d6f`) |
| `+0x27` | `u32` | `field_27` | player-stat block |
| `+0x2b` | `u32` | `mana` | attribute `0xf` |
| `+0x2f` / `+0x31` / `+0x33` | `u16` | `field_2f` / `attr_11_raw` / `field_33` | `+0x31` → attribute `0x11` (`0x004e2d8f..0x004e2d99`) |
| `+0x35` / `+0x39` | `i32` | `map_x` / `map_y` | position applied when both `>= 0` (`0x004e2e70..0x004e2eb1`) |
| `+0x3d` | `u16` | `state_flags` | One-hot player state word (corrected `2026-11-12`, `Task-11-05-13`): expanded by `FUN_0050ab70` (`VA 0x004e2daa..0x004e2dbc` → `VA 0x0050ab70..0x0050adb3`) into 13 `KNpc+0x3598` masks, the `KNpc+0xa9` sex byte (bit `0x1`, last write wins over `+0x07`) and the `KNpc+0x3a18` render bit (bit `0x1000`); built by the server in `FUN_0064e624` (`VA 0x0064907a`). **Not** a subworld selector (`0x22` owns that role) |
| `+0x3f` / `+0x43` | `u32` | attribute payloads 2 / 3 | `FUN_00500da0(player+0x200, 2/3, …)` (`0x004e2e3f..0x004e2e68`); semantics **U-1** |
| `+0x47..+0x67` / `+0x67..+0x87` | `[u8;32]` | `tong_name` / `tong_title` | `KNpc+0x214` / `+0x238` |
| `+0x87` / `+0x8b` | `u32` / `u8` | `tong_field` / `tong_flag` | `KNpc+0x25c` / `+0x260` |
| `+0x8c..+0xac` | `[u8;32]` | `stall_name` | `KNpc+0x1ec` (`0x004e2eb9..0x004e2ee6`); same slot as `0x24` `+0xeb` |
| `+0xac..+0xcc` | `[u8;32]` | `name` | `KNpc+0x84` (`0x004e2b8f..0x004e2bc3`) |
| `+0xcc..+0xec` | `[u8;32]` | `secondary_name` | `KNpc+0x2ac` via `FUN_004abc00` (`0x004e2eec..0x004e2ef8`) |
| `+0xec` | `u16` | `feature_flags` | seven global booleans (bits 0,1,2,4,5,6,7) |
| `+0xee` | `u16` | `player_word_ee` | `[player+0x6660]` (`0x004e2de9..0x004e2df3`) |
| `+0xf0` | `u8` | money-candidate tag | `FUN_005a6d50(player+0x65f0, …)` (`0x004e2df9..0x004e2e21`); **U-6** |
| `+0xf1` / `+0xf5` | `u32` | money-candidate values | same call; **U-6** |
| `+0xf9` | `u32` | `stat_f9` | `KNpc+0x38cc` (`0x004e2d04`) |
| `+0xfd` / `+0x101` | `u32` | stat dwords (same target) | `KNpc+0x38d4` (`0x004e2d16`, `0x004e2d28`) |
| `+0x105` / `+0x109` | `u32` | stat dwords (same target) | `KNpc+0x38d8` (`0x004e2d3a`, `0x004e2d4c`) |
| `+0x10d` | `u32` | `tong_name_id` | `KNpc+0x264` (`0x004e2f00`); same slot as `0x24` `+0x7a` |

- The handler **does** apply `map_x`/`map_y` to the local player when both are non-negative
  via `FUN_0050f6f0`. The gate selects the applier — matching `method == [npc+0x4c]`
  teleports via `FUN_0050f2e0`, non-matching walks via `0x50f805..0x50fafc` — and
  **both branches position the entity** (corrected `2026-11-12` by `Task-11-05-14`
  L-1; the earlier "only when the gate matches" wording was wrong). The `map_x`/`map_y`
  names are MPS pixel coordinates, not cell indices: `FUN_00553840` converts with
  `x >> 9` / `y >> 10`.
- The `[npc+0x4c] == method` applier selection inside `FUN_0050f6f0` remains **U-2**
  (owned by `Task-11-05-14`): both branches also set entity flag `0x1000000` and call
  `FUN_0049d170(npc, 0xd, …)`; the walk branch additionally sets `0x800000` and binds
  `KNpc+0x50/+0x4c/+0x58`. Rust teleports unconditionally and models none of these
  side effects.
- `0x23` carries **no** five-element series and **no** custom title; title arrives only through
  `0x24` `+0x10b`.
- **Remediated `2026-11-11` (`Task-11-05-03`):** the Rust `S2cPlayerNormalSync` now names `+0x8c`
  `stall_name`, `+0xac` `name` and `+0xcc` `secondary_name` (no `title`/`nick_name` field remains);
  `WorldEntity.secondary_name` is filled by both producers (`0x23` `+0xcc` and `0x24` `+0xcb`, the
  same `KNpc+0x2ac` slot), and no `0x23` code path writes `entity.title` — a `0x24` title survives
  later `0x23` updates.

---

## 4. Client Rubber-Banding & Position Interpolation Thresholds (`VA 0x004e4c3a..0x004e4e9d`)

Inside `s2c_NpcPosMinSync` (`0x25`, `VA 0x004e4c3a..0x004e4e9d`). `s2c_NpcMinSync` (`0x6d`) does **not** carry position and is excluded from interpolation (see Â§3.3).

1. **Current Position Query:**
   - Calls `KNpc::GetMpsPos(&cur_mps_x, &cur_mps_y)` (`VA 0x0049d460`).
   - Computes `abs_dx = |cur_mps_x - target_mps_x|` and `abs_dy = |cur_mps_y - target_mps_y|`.
2. **Common snap gates (evaluated for both local and remote, `VA 0x004e4c71..0x004e4c9e`):**
   - `cmp dword [entity+0x58], 0` / `jl snap` (`VA 0x004e4c74`) â€” negative region index.
   - `push 0x10; call 0x422620` (`VA 0x004e4c7f`) â€” `0x422620(mask)` returns `(*(u32 *)(entity+0x3598) & mask) != 0`, so this is `[entity+0x3598] & 0x10`.
   - `push 0xc1; mov ecx,[entity]; add ecx,0x2f4; call 0x421fc0; and eax,8` (`VA 0x004e4c96`) â€” attribute `0xc1` reads `*(u32 *)(attribute_base + 0xc1*4)`, i.e. the **word at `entity+0x5f8`, bit `0x8`**.
   - Any failed gate routes to the snap path (`0x004e4ca4`), never to the walk path.
3. **Remote Entities (`KNpc::IsPlayer()` != local player, `VA 0x004e4c3a..0x004e4d96`):**
   - **Hard Snap Threshold (`> 200` MPS units = `0xc8`):**
     - If `abs_dx > 200 || abs_dy > 200`, calls `KNpc::SetMpsPos(target_mps_x, target_mps_y)` (`VA 0x004a5bf0`) to teleport immediately to the server coordinate and rebind the `KRegion`.
   - **Walk Interpolation Threshold (`50 < delta <= 200` MPS units = `0x32`..`0xc8` at `VA 0x004e4d29..0x004e4d96`):**
     - Requires **`m_Doing == 0` (`do_none`)**: `push 0x0` / `call 0x422660` at `VA 0x004e4d55`. `0x422660` returns `*(u32 *)(entity+0xfc) == arg`, so `do_none` (`0`) â€” **not** `do_stand` (`1`) â€” is the walk gate. Any other doing state (including `do_stand`) jumps to `0x004e4d96` and **skips movement** (does not interrupt an ongoing attack, cast, or hurt).
     - If `m_Doing == 0`, pushes constant `0x2` (`DO_WALK`) at `VA 0x004e4d8c`:
       ```x86asm
       4e4d84: mov  ecx, [ebp-0x28] ; target_mps_y
       4e4d87: push ecx
       4e4d88: mov  edx, [ebp-0x38] ; target_mps_x
       4e4d8b: push edx
       4e4d8c: push 0x2             ; cmd = 2 (DO_WALK) - NEVER DO_RUN!
       4e4d8e: mov  ecx, [ebp-0x24] ; this (KNpc*)
       4e4d91: call 0x49ebd0        ; KNpc::SendCommand(DO_WALK, target_x, target_y)
       ```
     - Remote character **always walks** smoothly toward `(target_mps_x, target_mps_y)`. It **never** issues `DO_RUN` for delta interpolation.
     - Equal-position fast path (`VA 0x004e4cc6`): when the requested position equals the cached last position (`+0x7c`/`+0x80`), the region is valid, and `m_Doing == 1` (`do_stand`), the client re-applies `SetMpsPos(..., 1)` instead of snapping.
4. **Local Player (`idx == Player.m_nIndex`, `VA 0x004e4d9b..0x004e4e91`):**
   - The same three snap gates apply (`0x004e4dd4`, `0x004e4dda`, `0x004e4de8`); **any** of them failing snaps the local player.
   - **Rubber-Band Snap Threshold (`> 400` MPS units = `0x190`):**
     - Tolerates up to `400` MPS units of client-side prediction drift (`cmp eax,0x190` at `VA 0x004e4da1`).
     - Only when `abs_dx > 400 || abs_dy > 400` (or a gate fails) does the client snap the local player via `SetMpsPos(target_mps_x, target_mps_y)` and update the active region (`region_x = target_mps_x >> 9`, `region_y = target_mps_y >> 10` at `VA 0x004e4e20..0x004e4e3d`, followed by `LoadMap` `0x005541f0` when the region changed).
   - The local player never walks from `0x25`: when it is within `400` MPS units and all gates pass, the handler leaves the position untouched.

---

## 5. `KSubWorld` & `KRegion` Spatial Partitioning (`z_unpacked.exe`)

### 5.1. Coordinate Hierarchy & Fixed-Point Sub-Cell Representation
- **Cell Dimensions:** `1 Cell = 32 x 32` MPS units (`1 << 5`).
- **Region Dimensions:** `1 Region = 16 Cells (W) x 32 Cells (H) = 512 x 1024` MPS units (`region_x = mps_x >> 9`, `region_y = mps_y >> 10`).
- **Region ID Encoding:** `dwRegionID = (region_y << 16) | region_x` (`MAKELONG(region_x, region_y)`).
- **Sub-Cell Fixed-Point Offset (`m_OffX`, `m_OffY`):**
  - Stored in `Q16.10` fixed-point within a cell: `1 MPS unit = 1024 (0x400)` sub-cell units (`<< 10`).
  - Full cell width/height (`32` MPS units) = `32 * 1024 = 32,768 (0x8000)` sub-cell units.
  - Reconstructed from `KNpc::MoveOneStep` (`VA 0x004A5A00`: the cell wrap is `m_MapX Â± 16`,
    `m_MapY Â± 32`, `m_OffX/m_OffY Â± 0x8000`) and `KRegion::Init` (`VA 0x005AD3B0`: origin
    `(rx << 9, ry << 10)`):
    > **Correction (2026-11-09):** the earlier citations `KSubWorld::Mps2Map (VA 0x0052BC60)` /
    > `Map2Mps (VA 0x0052BC00)` are **not** function entries in `z_unpacked.exe`; that address range
    > is `KItemAttribute` code. The formulas below are the verified reconstruction, not a single
    > client function.
    ```c
    // Mps2Map (reconstructed):
    cell_x = mps_x >> 5;
    cell_y = mps_y >> 5;
    region_x = cell_x >> 4;          // mps_x >> 9
    region_y = cell_y >> 5;          // mps_y >> 10
    map_x = cell_x & 0x0F;           // 0..15
    map_y = cell_y & 0x1F;           // 0..31
    off_x = (mps_x & 0x1F) << 10;    // 0..0x7C00
    off_y = (mps_y & 0x1F) << 10;    // 0..0x7C00
    ```
    And inverse `Map2Mps`:
    ```c
    mps_x = ((region_x * 16 + map_x) << 5) + (off_x >> 10);
    mps_y = ((region_y * 32 + map_y) << 5) + (off_y >> 10);
    ```

### 5.2. `KRegion` Layout (`sizeof = 0xef4` = `3,828` Bytes, Constructor at `VA 0x005AD1C0`)
- **`KSubWorld` Region Window & Pool:** `KSubWorld::LoadMap` (`VA 0x005541F0`) allocates a **15-slot `KRegion` pool** (`push 0xe050` = $4 + 15 \times 0xEF4$ bytes at `0x00554241`), and maintains an active `3x3` (9-region) window pointing into pool slots. Inactive slots are evicted only when $|x - \text{cx}| > 2$ or $|y - \text{cy}| > 1$ (`FUN_00553530`).
- **Verified `KRegion` Struct Fields:**
  - `+0x00`: `m_nIndex` (slot index $0..14$ within `SubWorld.m_Region`)
  - `+0x04`: `m_RegionID` (`(region_y << 16) | (region_x & 0xffff)`)
  - `+0x08`: `m_NpcList` (`KList` doubly linked list of `KNpc` nodes in this region)
  - `+0x18`: `m_ObjList` (`KList` of ground objects `KObj`)
  - `+0x28`: `m_MissleList` (`KList` of active projectiles `KMissle`)
  - `+0x38`: `m_PlayerList` (`KList` of player references)
  - `+0x98`, `+0xA0`, `+0xA8`, `+0xB0`: `m_nConnectRegion[4]` (orthogonal neighbor slot indices: South `+0x98`, West `+0xA0`, North `+0xA8`, East `+0xB0`; `-1` if unloaded)
  - `+0xB8`..`+0xD4`: `m_nRegionID[8]` (8 adjacent Region IDs in order S, SW, W, NW, N, NE, E, SE, populated by `FUN_005AD3B0`)
  - `+0xD8`: `m_OriginMpsX` (`region_x << 9` MPS origin X = $512 \times rx$)
  - `+0xDC`: `m_OriginMpsY` (`region_y << 10` MPS origin Y = $1024 \times ry$)
  - Grids (cleared in ctor and `FUN_005AFF10`):
    - `+0x0E0`: `npc_ref` ($16 \times 32$ byte matrix, normal NPC cell occupancy)
    - `+0x2E0`: secondary grid ($16 \times 32$ byte matrix)
    - `+0x4E0`: `monster_ref` ($16 \times 32$ byte matrix, monster 3x3 dilation exclusion zone)
    - `+0x6E0`: obstacle/collision dwords ($16 \times 32 \times 4$ bytes = 2,048 bytes)
- **Functions:**
  - `AddNpcRef`: `FUN_005AEB60` (`VA 0x005AEB60`, mode 0 for normal NPC, mode 2 with 3x3 footprint for Monster; called by `KNpc::AddToRegion` at `VA 0x004AC0D0`).
  - `DecNpcRef`: `FUN_005AF2E0` (`VA 0x005AF2E0`, called by `KNpc::RemoveFromRegion` at `VA 0x004AC030`).
  - `CellCollision`: `FUN_005AEA50` (`VA 0x005AEA50`: checks `+0x4E0 > 0` $\to$ returns 5; `+0x0E0 > 0` $\to$ returns 4; else 0).
  - Rollback in `KNpc::MoveOneStep` (`VA 0x004A5A00`, the `m_RegionIndex == -1` branch): restores `m_RegionIndex`, `m_MapX`, `m_MapY`, `m_OffX`, `m_OffY` and re-increments the old cell before returning `0`. (The earlier `0x004A5EA0..0x004A5ED0` range is not instruction-aligned and is removed.)
  - Map teardown: Packet `0x22` handler (`VA 0x004E2830`) calls `FUN_00494430` to remove all active NPCs via `KNpcSet::Remove(idx, 1)` at `VA 0x004944E0` before calling `LoadMap`.

---

## 6. `KNpcSet`, `\settings\npcs.txt` Template Loader & `KNpc` Struct (`z_unpacked.exe`)

### 6.1. `KNpcSet::Init` (`VA 0x004926a0`) & `KNpcTemplate::Init` (`VA 0x005b2e70`)
- `KNpcSet::Init` (`VA 0x004926a0`) loads:
  1. `\settings\npcs.txt` (`VA 0x00872dbc`) and `\settings\npc_wuxing.txt` (`VA 0x00872da0`) via `KNpcTemplate::Init` (`VA 0x005b2e70`).
  2. `\settings\player\player_setting.ini` (`VA 0x00872dec`): reads `[Main] Walk` (default `8`) and `[Main] Run` (default `8`). The shipped 2021 client has **`Walk=5`, `Run=14`**; `8/8` are only the fallback values.
  3. `\settings\npc\npc_settings.ini` (`VA 0x00872f20`), `\settings\npc\npc_replace_name_old.txt` (`VA 0x008730e4`), and `\settings\npc\npc_replace_name_new.txt` (`VA 0x0087310c`).

**Data source (verified from the shipped PAKs):**
- `settings_c.pak` â†’ `\settings\npcs.txt` = **54 columns**, 635,528 bytes (newer localized table; priority 3 in `package.ini`, and the highest readable copy once the `update_c.pak` hex payload is deferred).
- `settings.pak` â†’ `\settings\npcs.txt` = **53 columns**, 621,395 bytes (not listed in `package.ini`; legacy/localized copy).
- `update_c.pak` â†’ `\settings\npcs.txt` = 1,278,944 bytes of **ASCII hex text** (`1F8B01CFâ€¦`), not a plain TSV. The current VFS returns it verbatim; decoding it is **deferred** (see Â§9).
- The file is **mixed-encoding**: Vietnamese names/headers are TCVN3; `NpcResType`/`ReplaceRes` cells are GBK Chinese. Whole-file `decode_auto` will mangle one side; decode per column.

**KTabFile row semantics (verified from `KNpcTemplate::Init`):**
- Physical layout: 1 header line + **7 value-legend rows** (`0=NPC chiáº¿n Ä‘áº¥u`, `1=Kim`, â€¦) + data rows. Data starts at physical line 9 (1-based).
- `KTabFile::GetValue` uses **1-based columns**; the legends are part of the column definition block and are **not** data rows.
- `KNpcTemplate::Init` iterates KTabFile data rows starting at **row 2** and assigns `TemplateId = row_index - 1`; row 1 is never loaded. A Rust parser must reproduce this, not treat every physical TSV line as a template.

**Verified `KNpcTemplate` column map for FEAT-11 (1-based columns, `VA 0x005b2e70`):**

| 1-Based Col | Actual Header (shipped table) | Template Offset | Type | Verified Use |
| :---: | :--- | :---: | :---: | :--- |
| `1` | `Name` (may be `STR_*` key) | `+0x04` | `[char; 64]` | Display-name key / name; some rows are localization keys, not literal text |
| `2` | `Loáº¡i hÃ¬nh NPC` (Kind) | `+0x44` | `i8` | `NpcKind` (see Â§6.2) |
| `3` | `NgÅ© hÃ nh phÃ²ng ngá»±` | `+0x4c` | `i8` | Defense five-element series |
| `4` | `NgÅ© hÃ nh táº¥n cÃ´ng` | `+0x4d` | `i8` | Attack five-element series |
| `5` | `Sinh lá»±c` | `+0x48` | `i32` | Max HP |
| `6` | `Tá»‘c Ä‘á»™ di chuyá»ƒn` | `+0x4e` | `u8` | Walk speed |
| `7` | `Thá»i gian phá»¥c há»“i` | `+0x4f` | `u8` | Timing value (semantic deferred) |
| `8` | `Duy trÃ¬ thá»i gian ná»™ trÃ¡nh` | `+0x50` | `u8` | Timing value (semantic deferred) |
| `9` | `Duy trÃ¬ thá»i gian phÃ²ng ngá»±` | `+0x51` | `u8` | Timing value (semantic deferred) |
| `11` | `NpcResType` | `+0x60` | `[char; 80]` | **GBK** body/monster type passed to `KNpcRes` |
| `12` | `æ›´æ¢èµ„æºç±»åž‹` / ReplaceRes | `+0xb0` | `[char; 80]` | Optional secondary resource override (**GBK**) |
| `13` | `ChÃ­ máº¡ng` | `+0x102` | `i16` | Combat stat, not walk speed |
| `14..20` | `Ná»™ trÃ¡nh`, `Tá»•ng táº¥n cÃ´ng váº­t lÃ½`, â€¦ | `+0x104..+0x114` | `i16` | Combat stats; **not** walk/run/jump speeds |
| `24` | `Loáº¡i AI` | â€” | â€” | Not parsed by FEAT-11 (deferred) |
| `38` | `Sá»‘ lÆ°á»£ng váº­t rÆ¡i` | â€” | â€” | Not parsed by FEAT-11 (deferred) |

- **Correction:** the previous claim that `+0x106/+0x108/+0x10a` are Walk/Run/Jump speeds was wrong. Those offsets are combat stats (`ChÃ­ máº¡ng`, `Ná»™ trÃ¡nh`, physical attack, â€¦). The template walk speed is **`+0x4e` (col 6)**. Run/jump speeds are not present in `npcs.txt`; use `player_setting.ini` for the local player and engine fallbacks (`12/20`) for NPCs, with a tracked TODO.
- `+0x100` `Stature` and `+0x10c..+0x110` attack/cast/hurt frames from the earlier table are **not verified** against the shipped table; FEAT-11 must use safe defaults and not claim them.

### 6.2. `KNpc` Key Field Offsets (`z_unpacked.exe`)
| Offset | Field Name | Type | Description |
| :---: | :--- | :---: | :--- |
| `+0x08` | `m_Index` | `i32` | Slot index in `NpcSet` |
| `+0x4c..+0x6f` | `m_Node` (`KSceneObjectNode`) | `struct` | `+0x50`: `m_SubWorldIndex`, `+0x54`: `m_RegionID`, `+0x58`: `m_RegionIndex` (`0..8` or `-1`), `+0x5c`: `m_MapX` (`0..15`), `+0x60`: `m_MapY` (`0..31`), `+0x64`: `m_MapZ`, `+0x68`: `m_OffX` (`0..0x8000`), `+0x6c`: `m_OffY` (`0..0x8000`) |
| `+0x70` | `m_Dir` | `i32` | Facing direction (`0..63` in 64-direction circle) |
| `+0x84` | `m_szName` | `[char; 32]` | Entity display name (TCVN3/GBK bytes decoded to UTF-8 in Rust) |
| `+0xa8` | `m_FigureOrSeries` | `i8` | **Unresolved (U-4, corrected `2026-11-11`):** `0x23` `+0x08` writes a `0..3` body-figure id here, while `0x24` `+0x18` also writes this slot. A five-element series is **not** confirmed; do not label it `m_Series` until the NPC path is settled. |
| `+0xa9` | `m_Sex` | `i8` | Sex byte written by `0x23` `+0x07` (`0x004e2bde`): `1 = male`, `2 = female` (not a bitfield). |
| `+0xaa` | `m_Camp` | `i8` | Base camp (`0..7`), `+0xab`: `m_CurrentCamp` |
| `+0xac` | `m_WalkSpeed` | `u8` | Current walk speed |
| `+0xad` | `m_RunSpeed` | `u8` | Current run speed |
| `+0xae` | `m_Level` | `u16` | Entity level |
| `+0xc8` | `m_dwID` | `u32` | Server-assigned unique entity ID |
| `+0xfc` | `m_Doing` | `u32` | Active FSM state (`NpcDoing`, `0..28`) |
| `+0x100` | `m_ProcessState` | `fn ptr` | Bound state handler from `0x008733f8[m_Doing]` |
| `+0x108` | `m_Kind` | `i32` | `3`/`4` monster-type, `5 = Player`, `6 = Dialoger`, `7 = Pet` (verified against `npcs.txt` legend and relation matrix; `3`/`4` exact names still inferred) |
| `+0x1b4` | `m_CurrentLifeMax` | `i32` | Max HP (or `100` when synced as percentage) |
| `+0x1bc` | `m_CurrentLife` | `i32` | Current HP (or `0..100` percentage) |
| `+0x1ec` | `m_szStallName` | `[char; 40]` | Player stall advertisement text |
| `+0x214` | `m_szTongName` | `[char; 36]` | Guild/Tong name |
| `+0x238` | `m_szTongTitle` | `[char; 36]` | Guild/Tong rank title |
| `+0x294..+0x2ac` | **unmapped** | — | No verified writer; keep as an explicit unknown (see correction note below; tracked by `Task-11-05-11`, consumer probe owned by `Task-11-05-12` U-7 for the adjacent slot) |
| `+0x2ac..+0x2cc` | secondary-name slot (`KNpc+0x2ac`) | `[char; 32]` | Written by `FUN_004abc00` from both `0x23` `+0xcc` (`VA 0x004e2eec..0x004e2ef8`) and `0x24` `+0xcb` (`VA 0x004e3a15`); `strncpy(32)` + forced NUL at `+0x2cb` ⇒ ≤31 encoded bytes |
| `+0x2cc..+0x2f2` | `m_HelmType..m_HorseType` (paperdoll IDs) & `m_bRideHorse` | `u16` / `u8` / `u16` | Paperdoll equipment IDs starting at `+0x2cc`, forwarded to `m_DataRes` via `KNpc::SetEquipItem` (`VA 0x004abc40`): `FUN_004a9820` writes `+0x2cc`/`+0x2ce`/`+0x2d0`/`+0x2dc` (`VA 0x004a986f..0x004a98a1`), `FUN_004a9930` writes `+0x2d2`/`+0x2d4`/`+0x2d6` (`VA 0x004a9976..0x004a9998`), `FUN_004a99f0` writes `+0x2d8` (word) / `+0x2da` (byte) (`VA 0x004a9a0c..0x004a9a1c`), `FUN_004a9a60` writes `+0x2e0+2i`/`+0x2e4+2i`/`+0x2e8+2i` (`VA 0x004a9aab..0x004a9adc`), `KNpc::SetEquipItem` writes `+0x2ee` (byte) / `+0x2ef` (byte) / `+0x2f0` (word) (`VA 0x004abc65..0x004abc7e`) |

- **Correction `2026-11-11` (`Task-11-05-11`, M-2):** ~~the previous row claimed the paperdoll block was `+0x294..+0x2f0` (`m_HelmType..m_HorseType`).~~ That lower bound was **wrong**: it swallowed the verified 32-byte secondary-name buffer at `+0x2ac..+0x2cb` (written by `FUN_004abc00`, `VA 0x004abc0f..0x004abc33`, forced NUL at `+0x2cb`), while every paperdoll setter starts at `+0x2cc` (see the five setter `VA`s above). The equipment block is therefore `+0x2cc..+0x2f2`; `+0x294..+0x2ac` has no verified writer and stays an explicit unknown. `§3.7` (the `0x23`/`0x24` string slots) is unchanged and remains the authority for `+0x2ac`.
| `+0xe64` | `m_DataRes` | `KNpcRes` | Visual paperdoll/sprite renderer instance |
| `+0x3598` | entity flag word | `u32` | Target of the `0x23` `+0x3d` state-flags expansion (13 masks via `FUN_0050ab70`, `VA 0x0050ab70..0x0050adb3`; corrected `2026-11-11/12`, `Task-11-05-13`): `0x0002→0x4`, `0x0004→0x100`, `0x0008→0x2`, `0x0010→0x2000`, `0x0020→0x800`, `0x0040→0x4000`, `0x0080→0x20`, `0x0100→0x8`, `0x0200→0x40`, `0x0400→0x200000`, `0x0800→0x800000`, `0x2000→0x8000`, `0x4000→0x20000000` (boolean set/clear, `FUN_0049bc70`); bit `0x1` rewrites `KNpc+0xa9` (sex, last write wins) and bit `0x1000` writes `KNpc+0x3a18` (+ `FUN_004fc9d0(KNpc+0xe64, 1/0)`). Bits `0x8`/`0x1000` are inside the `KNpc+0x108 == 5` player-kind gate; bit `0x8000` is unobserved by both binaries; the `0x1000` polarity is unverified (`TODO(FEAT-11-06A)`) |
| `+0x33a0..+0x33af` | `m_Command` | `KCommand` | `CmdKind: u32`, `Param_X: i32`, `Param_Y: i32`, `Param_Z: i32` |
| `+0x33f4` | `m_szTitle` | `[char; 32]` | Custom overhead title |
| `+0x3414` | `m_NpcSettingIdx` | `u32` | Upper 16 bits = `TemplateId` in `\settings\npcs.txt`; lower 16 bits = level (`VA 0x0049f470`) |
| `+0x38f4` | `m_TotalFrames` | `i32` | Total frames for current state action. Compared once per simulation tick against `m_CurFrame` (`VA 0x004a08c3`, `VA 0x004a0933`), so it is a **frame budget**, not a millisecond timer. Constant writers: `0x004a2e7d` = `0x36` (cmd 8), `0x004a4058` = `0x36` (cmd 11), `0x004a40ba` = `0x1b`; command 10 copies the full `param_y` dword (`VA 0x004a400b..0x004a4011`). **Not every command uses a frame count or a constant:** `FUN_004a3f30` (cmd 9, `SetDoing(6)`) writes `[+0x3908] + [singleton+0x36d2d0]` (`VA 0x004a3f60..0x004a3f6f`), and the `0x51a6a0`-calling handler sums two percent-scaled maxima `(a*100/[+0x3424]) + (b*100/[+0x3428])` (`VA 0x004a3aab..0x004a3b16`); `FUN_004a40b0` (defense, `SetDoing(11)`) writes `0x1b` (`VA 0x004a40ba`). The source/meaning of those maxima and of `+0x3908`/`0x36d2d0` is **unresolved** (`TODO(FEAT-11-06-04)`) |
| `+0x38f8` | `m_CurFrame` | `i32` | Current elapsed ticks in active state |
| `+0x3918` | `m_LastActiveTime` | `u32` | Last simulation tick counter (`m_nLoopRate`) that activated this NPC (prevents double-ticking across region boundaries!) |
| `+0x391c` / `+0x391d` / `+0x391e` / `+0x391f` | per-action frame budgets | `i8` (read `movsx`) | Read as single bytes by the command-14/15/16 handlers (`VA 0x004a46ce`, `VA 0x004a472a`, `VA 0x004a4800`) into `[+0x38f4]`. Their only writer is `0x004aa59d` (`+0x391f`), `0x004aa5a9` (`+0x391c`), `0x004aa5b5` (`+0x391d`) and `0x004aa5c1` (`+0x391e`), inside a `KNpcRes` action scaler that resolves action slots via `0x422de0` and a direction via `0x4afbc0`; the `+0x391f` byte receives the resolved interval and the other slots receive `value / (2 * interval) + 5` or the remainder branch `((resolved - (slot-5)*interval) / interval) + 1` (`VA 0x004aa52c..0x004aa594`). Resource-derived frame counts, never a clock. What the `0x0e`/`0x10`/`0x11` slots name is **unresolved** (`TODO(FEAT-11-06-04)`) |

---

## 7. Character Finite State Machine (`NpcDoing`, `NPCCMD` & Sub-Cell Movement)

### 7.1. State Dispatch Table (`VA 0x008733f8`) & Comprehensive 29-State Behavior Matrix

In `z_unpacked.exe`, `KNpc` uses a 29-entry `NpcDoing` (`0..28`) state machine. The function pointer table is located at `VA 0x008733f8` (file offset `0x4733f8`), and state transition priority guards are enforced by `CanChangeDoing` (`VA 0x0049ee20`).

#### 7.1.1. Detailed 29-State Behavior Matrix (Simulation Semantics + Binary Handler Notes)
> **RE Clarification (2026-11-10):** State handlers in `0x008733f8` such as `0x004a6b60`, `0x004a6700`, `0x004a6720`, and `0x004a6730` contain no movement stepping code themselvesâ€”they only advance animation frames (`0x4a08b0`) or call `OnStand` (`0x4a25f0`). Actual per-tick movement stepping is executed via `0x004a5830` â†’ `0x0048f090` â†’ `0x005b0670` (or direct `KNpc::MoveOneStep` calls at `0x004a5a00` during special dashes/walks).
>
> **Correction (2026-11-13, TASK-11-06-29 — RE Rule 9):** Rows `5..=12` in the earlier matrix mislabeled `m_Doing` `5/6/8/10/11/12` as `do_skill`/`do_magic`/`do_sit`/`do_death`/`do_defense`/`do_idle` and misread `CanChangeDoing` (`VA 0x0049ee3f..0x0049ee75`) as `5 -> Hurt only`. Re-disassembly of `z_unpacked.exe` (`SendCommand` handlers, `OnDoing` table `0x008733f8`, `CanChangeDoing` `0x0049ee20`, `KNpc::Paint` `0x004a2574`) and `\settings\npcres\基本动作表.txt` establishes: `5` = `do_death` (`cmd 8`, `0x004a2a60`, `0x36` frames, paint `0xa` `死亡` at `0.0f`, `IsDoing(5)` skips `OnStand`, `CanChangeDoing` admits only `cmd 9`), `6` = `do_corpse` (`cmd 9`, `0x004a3f30`, paint `0xa` `死亡` at `1.0f`, `CanChangeDoing` returns `0` until `OnDoing(6)` `0x004a6ca0` timer `0x4a08e0` revives), `7` = `do_attack` (calls `0x004a3e50` at release frame), `8` = `do_cast` (`0x004a3e50` `KSkill::Cast` + `SetDoing(8)`, paint `0xc` `攻击1`), `9` = `do_hurt` (`cmd 10`, `0x004a3ff0`, paint `0x5` `被击`), `10` = `do_knockdown` (`cmd 11`, `0x004a4040`, `0x36` frames, paint `0x9` `击倒`, transitions via `0x004a6c75` to `0x004a40b0` when `[+0x33a0] == 0xb` else `OnStand`), `11` = `do_getup` (`0x004a40b0`, `0x1b = 27` frames, paint `0xb` `爬起`), `12` = `do_hurt2` (`0x004a56e0`, `(i16)[+0x3902]` frames, paint `0x5` `被击`).

| Wire `m_Doing` | Identifier | Handler VA | Category | Entry Behavior | Per-Tick (18 TPS) Simulation Behavior | Exit Condition | Interruptibility / Priority |
| :---: | :--- | :---: | :--- | :--- | :--- | :--- | :--- |
| `0` | `do_none` | `0x004a6010` | Inactive | None | Idle timer / no-op (note: `OnStand` `0x4a25f0` passes `0` to `SetDoing` `0x49d090`) | None | Replaced on any valid command |
| `1` | `do_stand` | `0x004a60f0` | Loop | Set idle action, `cur_frame = 0` | Loops breathing animation (binary handler `0x4a60f0` also invokes `0x4a5830`) | Persists until interrupted | Freely interrupted by any command |
| `2` | `do_walk` | `0x004a6b60` | Movement | Set walk action, target coords | Movement path `0x004a5830 -> 0x0048f090 -> 0x005b0670`; `0x4a6b60` advances frame / `OnStand` | Target reached $\implies$ `do_stand` | Interrupted by `Hurt`, `Death`, `KnockBack`, or new movement |
| `3` | `do_run` | `0x004a6b60` | Movement | Set run action, target coords | Movement path `0x004a5830 -> 0x0048f090 -> 0x005b0670`; `0x4a6b60` advances frame / `OnStand` | Target reached $\implies$ `do_stand` | Interrupted by `Hurt`, `Death`, `KnockBack`, or new movement |
| `4` | `do_jump` | `0x004a6b60` | Movement | Set jump action, target coords | Movement path `0x004a5830 -> 0x0048f090 -> 0x005b0670`; `0x4a6b60` advances frame / `OnStand` | Target reached $\implies$ `do_stand` | Uninterruptible by voluntary commands; `Death` overrides |
| `5` | `do_death` | `0x004a6b80` | Terminal (Dying) | `cmd 8` (`0x004a2a60`): `[+0x38f4] = 0x36`, life `= 1`, paint `0xa` (`死亡`) `0.0f` | Advances `cur_frame`; `IsDoing(5)` at `0x004a6c62` skips `OnStand` (clamped terminal) | Only `cmd 9` (`Corpse`) transitions out | Permits ONLY `cmd 9` (`do_corpse`, `VA 0x0049ee3f..0x0049ee4c`); rejects all other commands |
| `6` | `do_corpse` | `0x004a6ca0` | Terminal (Corpse/Wait) | `cmd 9` (`0x004a3f30`): `[+0x38f4]` revive timestamp (`IsPlayer()`) or `0`, paint `0xa` (`死亡`) `1.0f` | Holds corpse pose until `0x4a08e0` (`[+0x38f4] < [world+0x36d2d0]`) | Timer/sync revive clears effects (`0x5c5ab0`) and calls `OnStand` (`0x4a25f0`) | Rejects ALL external commands (`VA 0x0049ee4e..0x0049ee5d` returns `0`) |
| `7` | `do_attack` | `0x004a6780` | Timed Combat | `cmd 3/0x19` (`0x004a3d00`), paint `0xc` (`攻击1`) | `cur_frame += 1`; at half-frame triggers melee damage (`0x004a67f9`); at release frame calls `0x004a3e50` (`SetDoing(8)`) | Release $\implies$ `do_cast (8)` or `cur_frame >= total_frames` $\implies$ `do_stand` | Interrupted by `Hurt`, `Knockdown`, or `Death` |
| `8` | `do_cast` | `0x004a6780` | Timed Combat | `0x004a3e50` (`KSkill::Cast` `0x51a7b0` + `SetDoing(8)`), shares paint `0xc` (`攻击1`) | Advances frame (`0x4a08b0`); skips `m_Doing == 7` melee trigger (`VA 0x004a67f9`) | `cur_frame >= total_frames` $\implies$ `do_stand` | Interrupted by `Hurt`, `Knockdown`, or `Death` |
| `9` | `do_hurt` | `0x004a6b80` | Timed Stagger | `cmd 10` (`0x004a3ff0`): `[+0x38f4] = param_y`, paint `0x5` (`被击`) | `cur_frame += 1` | `cur_frame >= hurt_frames` $\implies$ `do_stand` | Blocks voluntary movement; `Hurt`/`Knockdown`/`Death` override |
| `10` | `do_knockdown` | `0x004a6b80` | Timed Stagger | `cmd 11` (`0x004a4040`): `[+0x38f4] = 0x36`, paint `0x9` (`击倒`) | `cur_frame += 1` | `cur_frame >= total_frames`: if `[+0x33a0] == 0xb` (`0x004a6c75`) $\implies$ `do_getup (11)` (`0x004a40b0`), else `do_stand` | Blocks voluntary movement; `Death` (`cmd 8`/`9`) overrides |
| `11` | `do_getup` | `0x004a6b60` | Timed Recovery | `0x004a40b0`: `[+0x38f4] = 0x1b (27)`, paint `0xb` (`爬起`) | `cur_frame += 1` | `cur_frame >= 0x1b` $\implies$ `do_stand` | Blocks voluntary movement; `Death` (`cmd 8`/`9`) overrides |
| `12` | `do_hurt2` | `0x004a6b60` | Timed Stagger | `0x004a56e0`: `[+0x38f4] = (i16)[+0x3902]`, paint `0x5` (`被击`) | `cur_frame += 1` | `cur_frame >= total_frames` $\implies$ `do_stand` | Blocks voluntary movement; `Death` (`cmd 8`/`9`) overrides |
| `13` | `do_specialskill` | `0x004a61c0` | Timed Combat | Set channel action, `total_frames` | `cur_frame += 1` | `cur_frame >= total_frames` $\implies$ `do_stand` | Protected from `Hurt`; `Death` overrides |
| `14` | `do_special1` | `0x004a61d0` | Timed Action | Set special action 1, `frames` | `cur_frame += 1`; also calls `MoveOneStep` (`0x4a5a00`) after frame 5 | `cur_frame >= frames` $\implies$ `do_stand` | Interrupted by `Hurt` or `Death` |
| `15` | `do_special2` | `0x004a62c0` | Timed Action | Set special action 2, `frames` | `cur_frame += 1`; also calls `MoveOneStep` (`0x4a5a00`) | `cur_frame >= frames` $\implies$ `do_stand` | Interrupted by `Hurt` or `Death` |
| `16` | `do_special3` | `0x004a6390` | Timed Action | Set special action 3, `frames` | `cur_frame += 1`; also calls `MoveOneStep` (`0x4a5a00`) | `cur_frame >= frames` $\implies$ `do_stand` | Interrupted by `Hurt` or `Death` |
| `17` | `do_runattack` | `0x004a6530` | Mobile Combat | Set run-attack action, target | Advance position + strike | Target reached or frames end $\implies$ `do_stand` | Interrupted by `Hurt` or `Death` |
| `18` | `do_manyattack` | `0x004a6670` | Timed Combat | Multi-strike action, `frames` | `cur_frame += 1`, periodic hit triggers | `cur_frame >= frames` $\implies$ `do_stand` | Interrupted by `Hurt` or `Death` |
| `19` | `do_jumpattack` | `0x004a6680` | Mobile Combat | Leaping strike action, target | Move along leap arc + strike | Landing reached $\implies$ `do_stand` | Interrupted by `Death` |
| `20` | `do_revive` | `0x004a66b0` | Timed Action | Resurrection action, `frames` | `cur_frame += 1` | `cur_frame >= frames` $\implies$ `do_stand` | Uninterruptible until stand |
| `21` | `do_stall` | `0x004a6750` | Loop | Set vending stall posture | Loops stall pose | Stall closed $\implies$ `do_stand` | Blocked while stall open |
| `22` | `do_movepos` | `0x004a6700` | Forced Move | Linear interpolation target | Simulation slides towards target (`0x4a6700` itself only calls `OnStand` `0x4a25f0`) | Coordinate reached $\implies$ `do_stand` | Forced movement; `Death` overrides |
| `23` | `do_knockback` | `0x004a6720` | Forced Move | Impulse target away from attacker | Simulation slides backward (`0x4a6720` itself is an empty `ret`) | End of impulse $\implies$ `do_stand` | Blocks voluntary commands; `Death` overrides |
| `24` | `do_drag` | `0x004a6730` | Forced Move | Pull target towards attacker | Simulation slides forward (`0x4a6730` itself only calls `OnStand` `0x4a25f0`) | End of pull $\implies$ `do_stand` | Blocks voluntary commands; `Death` overrides |
| `25` | `do_special4` | `0x004a6620` | Timed Action | Set special action 4, `frames` | `cur_frame += 1` | `cur_frame >= frames` $\implies$ `do_stand` | Interrupted by `Hurt` or `Death` |
| `26` | `do_none2` | `0x00000000` | Inactive | Null pointer in table | No-op fallback | Immediately `do_stand` | Replaced immediately |
| `27` | `do_runattackmagic`| `0x004ace30`| Mobile Combat | Mobile magic strike, target | Advance position + cast | Cast finished $\implies$ `do_stand` | Interrupted by `Death` |
| `28` | `do_pet` | `0x004a6540` | AI Loop | Set pet posture (`Kind == 7`) | AI follow step | Persists until master unsummons | Controlled by master state |

#### 7.1.2. Legacy Dispatch Aliasing & Paint Switch Table Disassembly Evidence
- **`do_cast` (8) & `do_attack` (7) share `VA 0x004a6780` (corrected `2026-11-13`, `TASK-11-06-29` — previously mislabeled `do_sit`):**
  - In `z_unpacked.exe`, both entries 7 and 8 point to `0x004a6780`.
  - At `VA 0x004a67f9`, the function explicitly checks:
    ```assembly
    4a67f9: cmp DWORD PTR [ecx+0xfc], 0x7   ; is m_Doing == 7 (do_attack)?
    4a6800: jne 0x4a6818                    ; if NOT 7 (i.e. do_cast = 8), skip melee damage trigger!
    4a6802: ... call 0x5b5980               ; triggers melee damage packet & sound
    4a6818: call 0x4a08b0                   ; advance frame
    ```
  - `do_attack` (7) triggers `0x004a3e50` (`KSkill::Cast` `0x51a7b0` + `SetDoing(8)`) at its release frame (`VA 0x004a6b32`), and `do_cast` (8) advances the shared attack/cast animation without re-triggering the `m_Doing == 7` melee damage path.
- **Frame-advance handler aliasing (`VA 0x004a6b60`):**
  - States 2 (`Walk`), 3 (`Run`), 4 (`Jump`), 11 (`GetUp`, previously mislabeled `Defense`), and 12 (`Hurt2`, previously mislabeled `Idle`) share `0x004a6b60`.
  - The function advances animation frames (`call 0x4a08b0`) and calls `OnStand` (`call 0x4a25f0`) when the animation cycle completes; it contains no movement stepping code itself.
- **`KNpc::Paint` switch table (`VA 0x004a2574`) & `0x24` Spawn Command Table (`VA 0x00875200`):**
  - `VA 0x004a2574` is an internal 29-entry switch jump table inside `KNpc::Paint` (jumping via `0x004a0ed6`). Many branches leave the local action-ID variable `[ebp-0x88]` at its default `0x0f` (`0x004a0e61`) or call sub-helpers; thus it reflects paint-handler grouping (e.g., 7/8 sharing `0x4a1827`, 20/22 sharing `0x4a1567`, 23/24 sharing `0x4a15fc`, 13/27 sharing `0x4a1697`, 18/26 sharing `0x4a21c0`), not a direct `LogicalAction` enum lookup table.
  - `VA 0x00875200` is referenced exclusively in the `0x24` spawn handler (`0x004e3669..0x004e36ec`) to translate the entity state byte at `+0x3c` into a command code for `KNpc::SendCommand` (`0x49ebd0`); it is **not** a state transition guard table. The authoritative guard is `CanChangeDoing` at `VA 0x0049ee20`.

---

### 7.2. 64-Direction Trigonometry Table & Sub-Cell Stepping (`VA 0x004a5a00`)

#### 7.2.1. Authoritative 64-Direction Table (`g_DirSin` at `0x008F79B0`, `g_DirCos` at `0x008F7AB0`)
In `z_unpacked.exe`, direction vectors are indexed by a 64-step circle (`0..63`).
- **Orientation & Sign Convention:**
  - Clockwise rotation starting from **Due South ($0$)**:
    - `0`  = **Due South** ($\Delta x = 0, \Delta y = +1024$)
    - `8`  = **South-West** ($\Delta x = -724, \Delta y = +724$)
    - `16` = **Due West** ($\Delta x = -1024, \Delta y = 0$)
    - `24` = **North-West** ($\Delta x = -724, \Delta y = -724$)
    - `32` = **Due North** ($\Delta x = 0, \Delta y = -1024$)
    - `40` = **North-East** ($\Delta x = +724, \Delta y = -724$)
    - `48` = **Due East** ($\Delta x = +1024, \Delta y = 0$)
    - `56` = **South-East** ($\Delta x = +724, \Delta y = +724$)
  - Sign convention in Map Pixel Space (MPS):
    - $+X$ = East (Right), $-X$ = West (Left)
    - $+Y$ = South (Down), $-Y$ = North (Up)
  - Fixed-point scaling: base $1024$ (`Q10`).

- **Dumped Binary Values (`dir = 0..63`):**
  ```rust
  pub const DIR64_COS_Q10: [i32; 64] = [
         0,  -100,  -199,  -297,  -391,  -482,  -568,  -649,
      -724,  -791,  -851,  -903,  -946,  -979, -1004, -1019,
     -1024, -1019, -1004,  -979,  -946,  -903,  -851,  -791,
      -724,  -649,  -568,  -482,  -391,  -297,  -199,  -100,
         0,   100,   199,   297,   391,   482,   568,   649,
       724,   791,   851,   903,   946,   979,  1004,  1019,
      1024,  1019,  1004,   979,   946,   903,   851,   791,
       724,   649,   568,   482,   391,   297,   199,   100,
  ];

  pub const DIR64_SIN_Q10: [i32; 64] = [
      1024,  1019,  1004,   979,   946,   903,   851,   791,
       724,   649,   568,   482,   391,   297,   199,   100,
         0,  -100,  -199,  -297,  -391,  -482,  -568,  -649,
      -724,  -791,  -851,  -903,  -946,  -979, -1004, -1019,
     -1024, -1019, -1004,  -979,  -946,  -903,  -851,  -791,
      -724,  -649,  -568,  -482,  -391,  -297,  -199,  -100,
         0,   100,   199,   297,   391,   482,   568,   649,
       724,   791,   851,   903,   946,   979,  1004,  1019,
  ];
  ```

#### 7.2.2. Sub-Cell Stepping Math (`KNpc::MoveOneStep` at `VA 0x004a5a00` & Movement Controller `0x004a5830`)
1. **Units & Parameters:** `KNpc::MoveOneStep` (`VA 0x004a5a00`) takes `dir` (`[ebp+0x8]`, sign-extended `0..63`) and `speed` (`[ebp+0xc]`, clamped to `0x1F = 31` at `VA 0x004a5a4f`). It does **not** compute `dir` or clamp to remaining target distance; heading is computed by the caller via `g_GetDirIndex` (`VA 0x004afbc0`) and stored via `SetDir` (`VA 0x0048fa90`, `+0x72`). `DIR64_COS_Q10` / `DIR64_SIN_Q10` are `Q10` (`1024 = 1.0`), and `m_OffX` / `m_OffY` are `Q16.10` sub-cell units (`1024` units = `1 MPS`). Therefore the per-tick step **in offset units** is directly:
   $$\text{step\_off\_x} = \text{DIR64\_COS\_Q10}[\text{dir}] \times \text{speed}$$
   $$\text{step\_off\_y} = \text{DIR64\_SIN\_Q10}[\text{dir}] \times \text{speed}$$
   If working in MPS instead, divide by `1024` **and** shift back by `10` when writing the offset:
   $$\text{step\_mps} = \frac{\text{DIR64\_COS\_Q10}[\text{dir}] \times \text{speed}}{1024},\qquad \text{new\_off} = m\_OffX + (\text{step\_mps} \ll 10)$$
   The previous spec mixed these two forms (`/1024` then adding to `m_OffX`), which would make movement **1024Ã— too slow**. Do not repeat that.
2. **Arrival & Destination Snap (Rust `move_one_step` wrapper / controller layer):** Distance comparison is performed in squared MPS (`dist_sq <= speed_sq`); if within one step, the Rust wrapper snaps directly to `(target_mps_x, target_mps_y)` (preventing residual error from 64-direction quantized trigonometry on diagonal walks) and transitions to `Stand`. (In `z_unpacked.exe`, the movement path `0x004a5830 -> 0x0048f090 -> 0x005b0670` checks arrival proximity via `0x005b0cb0` and invokes `OnStand` `0x004a25f0` when within threshold).
3. Add `(step_off_x, step_off_y)` to `(m_OffX, m_OffY)` (`0..0x7FFF` per cell):
   - `m_MapX += new_off_x >> 15`, `m_OffX = new_off_x & 0x7FFF`.
   - `m_MapY += new_off_y >> 15`, `m_OffY = new_off_y & 0x7FFF`.
4. **Region Boundary Handover (`VA 0x004a5bfb..0x004a5ca8`):**
   - If `m_MapX < 0 || m_MapX >= 16 || m_MapY < 0 || m_MapY >= 32`:
     - Calls `DecNpcRef(old_map_x, old_map_y)` and `RemoveFromRegion` on the old `KRegion`.
     - Wraps `m_MapX` into `0..15` (`& 0x0F`) and `m_MapY` into `0..31` (`& 0x1F`), advancing `region_x` / `region_y` by `-1` or `+1`.
     - Binds to the neighbor `KRegion` in `SubWorld.m_Region[0..8]` (if loaded) and calls `AddNpcRef(new_map_x, new_map_y)`.
   - Because `m_LastActiveTime` (`+0x3918`) was already set to `g_SubWorldSet.m_nLoopRate` at the start of `KNpc::Activate` (`VA 0x0049c690`), moving into a later-visited `KRegion` in the same tick **never double-ticks** the NPC!

---

## 8. 18 TPS Simulation Tick Loop (`VA 0x004f1900`) & Overhead Nameplates (`VA 0x00493450`, `VA 0x004ab530`)

### 8.1. Fixed-Step 18 TPS Simulation Loop (`KSubWorldSet::MainLoop` at `VA 0x004f1900`)
- Increments `m_nLoopRate` (`+0x00`) by `1` every simulation tick (`1000 / 18 â‰ˆ 55.555 ms`, `GAME_FPS = 18`).
- Calls `Player.Activate()` (`VA 0x00501b90`) and `KSubWorld::Activate()` (`VA 0x0052bf70`), which iterates `m_Region[0..8]` calling `KRegion::Activate()` (`VA 0x005af0f0`).

### 8.2. Authoritative Entity Relation & Overhead Nameplate Colors (`VA 0x00493390`, `VA 0x00493450`, `VA 0x004f6dc0`)

#### 8.2.1. Static 16Ã—16 Kind Relation Table (`VA 0x008f8160`, File Offset `0x4f8160`)
- In `z_unpacked.exe`, base relation between entities is governed by a static 16Ã—16 matrix of `u32` flags located in `.data` at `VA 0x008f8160` (file offset **`0x4f8160`**, i.e. `VA - 0x400000`; the earlier `0x4f7560` was a typo).
- Accessed at `VA 0x00493432`: `eax = kind1 << 6` (stride `64` bytes = `16` `u32`s), `edx = kind2`, resulting in `Table[kind1 * 16 + kind2]`.
- Dumped binary table (`16 x 16` matrix):
  ```
  Kind:                0  1  2  3  4  5  6  7  8  9 10 11 12 13 14 15
  Row  0 (Monster):    1  1  1  1  1  8  1  8  8  1  1  1  8  1  1  1
  Row  1 (Monster):    1  1  1  1  1  8  1  8  8  1  1  1  8  1  1  1
  Row  2 (Monster):    1  1  1  1  1  8  1  8  8  1  1  1  8  1  1  1
  Row  3 (Dummy):      1  1  1  1  1  8  1  8  8  1  1  1  8  1  1  1
  Row  4 (Monster):    1  1  1  1  1  8  1  8  8  1  1  1  8  1  1  1
  Row  5 (Player):     8  8  8  8  8  1  1  1  1  1  1  1  1  1  1  1
  Row  6 (Dialoger):   1  1  1  1  1  1  1  1  1  1  1  1  1  1  1  1
  Row  7 (Pet):        8  8  8  8  8  1  1  1  1  1  1  1  1  1  1  1
  Row  8 (Guard):      1  1  1  1  1  1  1  1  1  1  1  1  1  1  1  1
  Row  9:              1  1  1  1  1  1  1  1  1  1  1  1  1  1  1  1
  Row 10:              1  1  1  1  1  1  1  1  1  1  1  1  1  1  1  1
  Row 11:              1  1  1  1  1  1  1  1  1  1  1  1  1  1  1  1
  Row 12 (Summon):     8  8  8  8  8  1  1  1  1  1  1  1  1  1  1  1
  Row 13..15:          1  1  1  1  1  1  1  1  1  1  1  1  1  1  1  1
  ```
- **Interpretation:**
  - `1`: Peaceful / Neutral base interaction.
  - `8`: Hostile combat interaction (Monster $\leftrightarrow$ Player/Pet).
  - Row 6 (`Dialoger` / Town NPC): All columns are `1` (strictly peaceful).
  - Rows 0..4 (Monsters): Mutually peaceful (`1` between monsters), but hostile (`8`) to Players (Col 5) and Pets (Col 7).
  - Row 5 (Player): Hostile (`8`) to Monsters (Cols 0..4); base `1` to Players (further evaluated by PK / Camp / Party).

#### 8.2.2. Base Kind Relation Lookup (`KNpc::GetRelation` at `VA 0x00493390`)
```c++
// VA 0x00493390 (called by client nameplate renderer at VA 0x004f6e02)
int KNpc::GetRelation(KNpc* pNpc1, KNpc* pNpc2) {
    if (pNpc1 && pNpc1->m_Kind == 7) // Pet
        pNpc1 = KNpcSet::GetNpc(pNpc1->m_dwMasterId); // resolve master at +0xb4
    if (pNpc2 && pNpc2->m_Kind == 7) // Pet
        pNpc2 = KNpcSet::GetNpc(pNpc2->m_dwMasterId); // resolve master at +0xb4
    if (!pNpc1 || !pNpc2)
        return 1;
    return g_RelationTable[pNpc1->m_Kind * 16 + pNpc2->m_Kind];
}
```

#### 8.2.3. Full Gameplay Relation Evaluation (`KNpcSet::GetRelation` at `VA 0x00493450`)

> **Correction 2026-11-12, Task-11-06 planning review:** The six-label summary below is historical and is **not an executable relation specification**. Fresh canonical disassembly shows either-kind-6 gate `0x004934ff..0x0049351f` reaches `0x00493fcb`; target doing 5/6 returns `0x10`, otherwise `0x00493ff3` returns **0x40**, not the listed Dialoger `0x8`. Self returns `0x2` at `0x00493ed3`; other branches return `0x8`, so labels/precedence cannot be inferred from numeric overlap. Preserve raw returns and re-derive relevant callers/branches in [Task-11-06-05](Task-11-06-05.md). [Reproduction/evidence limits](REVIEW-Task-11-06.md#2-binary-evidence-and-reproduction). This corrects a prior conclusion without claiming full relation semantics are resolved.

- Computes comprehensive 32-bit relation flags between viewer (`nIdx1`) and target (`nIdx2`):
  - `self == target` $\implies$ `0x2` (`Relation::SelfEntity`).
  - Target dead / dying (`IsDoing(DO_DEATH)`) $\implies$ `0x10` (`Relation::Dead`).
  - Peace mode active on either entity (`m_bPeaceMode` at `+0x39a5`) $\implies$ `0x1` (`Relation::Neutral`).
  - Target is `Kind == 6` (`Dialoger`) $\implies$ `0x8` (`Relation::Dialoger`).
  - Same non-zero camp or party member $\implies$ `0x20` (`Relation::Ally`).
  - Hostile camp / monster (`Table == 8` or opposing battle camps) $\implies$ `0x4` (`Relation::Enemy`).
  - Battlefield / PK flags $\implies$ `0x40`, `0x100`, `0x200`, `0x400`, `0x2000`, `0x40000`, `0x80000`.

#### 8.2.4. Overhead Nameplate Color Rules in Client Renderer (`VA 0x004f6dc0..0x004f6fb9`)
- If the **base table value** is `8` (hostile), or the final relation bit is `0x4` (`Enemy`):
  - Level difference determines red hue (`VA 0x004f6eb0..0x004f6f04`):
    - `target.level >= viewer.level + 5`: `<color=Red>` (`0xffa02020` deep red)
    - `target.level <= viewer.level - 13`: `<color=Gray>` (`0xff000000` dark / non-threatening)
    - Default enemy: `<color=Red1>` / bright red
- If `target.kind == 6` (`Dialoger`): `<color=Gold>` (`[255, 215, 0, 255]`)
- If relation is `0x20` (`Ally`) or `SelfEntity`: `<color=Green2>` (`[64, 255, 64, 255]`)
- If relation is `0x1` (`Neutral`): `<color=Blue2>` (`0xffa0a0a0` / `[120, 200, 255, 255]`)
- **Overhead Nameplate & HP Bar Formatting (`VA 0x004ab530..0x004abb4a` & `VA 0x004f7a50..0x004fb050`):**
  - **Coordinate Space Correction (Anti-Recurrence Rule b):**
    - The legacy JX1 diamond conversion formula (`x_screen = mps_x - mps_y, y_screen = ((mps_x + mps_y) >> 1) - z`) is **NOT** used in JX2.
    - In JX2's 3D isometric engine (`Represent3.dll` & `z_unpacked.exe`), Map Pixel Space (MPS) coordinates are ALREADY axis-aligned to the isometric world.
    - Overhead elements are anchored at character head elevation `WorldMpsCoord::new(mps_x, mps_y, map_z + stature_offset)` and projected using the single source of truth: `IsometricCamera::world_to_screen` (`crates/jx2-render/src/coords.rs:343`):
      - `dx = (world.x - cam_x) as f32`
      - `dy = (world.y - cam_y) as f32`
      - `screen_x = center_x + dx * scale`
      - `screen_y = center_y + (dy * 0.5 - elevation_px) * scale`
    - Health bar is rendered as a centered 50x3px (or 36x4px) quad at `(screen_x - width / 2, screen_y - 10)` (`VA 0x004fafe1..0x004fb04f`).
  - **Rich-Text Color Tags (`VA 0x004ab9cd..0x004aba8b` & `VA 0x004b63d3`):**
    - Dialoger / Interactive NPC (`Kind == 6`): `<color=Gold>` (or `<color=Yellow>`)
    - Hostile / Enemy Monster or PK Enemy: `<color=Red>` / `<color=Red1>`
    - Friendly / Ally / Party Member: `<color=Green2>` / `<color=Green3>`
    - Neutral Player / Entity: `<color=Blue2>` / `<color=White>`
  - **Overhead Stack Order (Bottom to Top above character head):**
    1. Health bar (`36 x 4` px bar with `1px` dark border; fill width proportional to `life_percent / 100.0`).
    2. Primary Nameplate (`m_szName`, optionally suffixed with `(%d%%)` when HP display is enabled).
    3. Guild / Tong line (`m_szTongName` + `m_szTongTitle`) or Custom Title (`m_szTitle`).
    4. Stall Banner (`m_szStallName`) or Chat Bubble (`m_szChatBuffer`).

---

## 9. Tracked Unknowns & Deferred Work (must stay as code TODOs)

These are intentionally **not** guessed into the specs; FEAT-11 scopes them out and tracks them:

| TODO Code | Unknown | FEAT-11 Handling |
| :--- | :--- | :--- |
| `TODO(FEAT-11-05A)` | `0x24` high-level equipment slot-to-item mapping & remaining `stats_3d_41`/`aux_*` bytes *(camp, `state_byte`, `command_params`, `tong_name`/`tong_title`/`stall_name`, `secondary_name`, and full `+0x19..+0x3a` equipment bytes decoded 2026-11-10)* | Apply decoded `camp`/guild/stall/initial doing/`NpcNormalEquipRaw` in Task-11-05; map visual slot IDs in FEAT-14/16 |
| `TODO(FEAT-11-05B)` | `0x40` bytes `+0x11..+0x18` state flags | Provisional spawn only; do not apply unknown state bits |
| `TODO(FEAT-11-05C)` | `0x7e` `related_id`/`word_param`/`byte_param1/2` semantics *(note: `life_percent` & `dir` in `+0x05`/`+0x09` MSBs decoded 2026-11-10)* | Position + `life_percent` + `dir` + provisional spawn; aux fields opaque |
| `TODO(FEAT-11-05D)` | `0x6d` bits `16..18`, `20..27`, `28..30` semantics (camp-like value unresolved â€” the client **does** apply `camp_raw` through `0x4abb50`/`0x4abb70`, but the target attribute is unconfirmed), `0x25` sit/stand `8`/`9` polarity, and the 18-tick cooldown interval | Apply `life_percent`, `dir`; enforce bit-20 invariant; keep `camp_raw` raw *(documented deviation from the client, not a client absence)*; record the sit/stand discrepancy without issuing a command |
| `TODO(FEAT-11-05E)` | **Superseded `2026-11-11` (third review):** `0x23` *does* apply `+0x35/+0x39` through `FUN_0050f6f0` → `FUN_0050f2e0`. The remaining unknown is the `[npc+0x4c] == method` gate (U-2) | **Remediated `2026-11-11` (`Task-11-05-04`):** the local player is positioned at login through `set_entity_mps_pos` when both axes are `>= 0`; U-2 stays an open documented deviation |
| `TODO(FEAT-11-05F)` | Direct `Run` command source (`0x26`/`0x60`/`0x61`) | `0x26` cmd 2 maps to `Walk`; `Run` remains synthetic-only until verified |
| `TODO(FEAT-11-05G)` | `0x26` `NpcCommandKind` numeric table (client `SendCommand` `VA 0x0049ebd0` / pre-check `VA 0x0049ee20`): only `1 Stand`, `2 Walk`, `3`/`0x19` `Skill`, and `5`+`param1 == -1` (skill encoding, rewritten to `3`) have evidence; the server also emits `0x16` (`VA 0x005bb91d`) and `0x17` (`VA 0x005bb9e2`), and the client itself uses `8`/`9` for sit/stand toggling (so `8 => Attack` is unsupported) | Map only the verified subset in `WorldSyncHandler`; count everything else in `stats.unhandled_subcommands` |
| `TODO(FEAT-11-05H)` | `0x27` secondary states `1..=0x14` other than `9` (face-source) and `0x0e` (forced move), plus the `GetDirIndex` (`VA 0x004afbc0`) argument order and the role of `param3` | Apply only `9`/`0x0e`; ignore `0x17` (out of range) and count the rest |
| `TODO(FEAT-11-05I)` | `INITIAL_DOING_TABLE[27] = 30` (`VA 0x0087526C`) is outside `NpcDoing` (`0..=28`) and collapses to `Stand` through `NpcDoing::from_u8`; the table stores **command ids**, not doing states | Keep the raw command id from `initial_doing_from_state_byte`; do not pass entry `27` through `from_u8`; resolve commandâ†’doing translation in FEAT-11-06 |
| `TODO(FEAT-11-04A)` | `0x21`/`0x39` sub-commands `0..=13` / `0x48` (`Fixed(5)`) / `0x55` (`Fixed(25)`) / `0x60..=0x69` (`0x67` -> `Unverified0x67`) residual opcode audit *(`0x20` `SyncTime` 9B, `0x28` `u32` len + `msg_type`, `0x31` `u32` len resolved 2026-11-10)* | Framing & verified fields aligned (`0x28`/`0x31`/`0x39` `u32`, `0x48`=5B, `0x55`=25B); residual payloads deferred |
| `TODO(FEAT-11-06-ANIM)` / `TODO(FEAT-11-06A/B)` | Missing `LogicalAction` clips; pet master resolution; peace-mode source | Approximate actions, base table for pets, treat peace mode as Neutral |
| ~~`TODO(FEAT-11-02A)`~~ | **Resolved 2026-11-09:** `0x22` `dwRegionIdx` is the packed `RegionId`. `LoadMap` (`VA 0x005541F0`) unpacks `rx = id & 0xFFFF`, `ry = id >> 16`; `FUN_005AD3B0` repacks `(ry << 16) \| (rx & 0xFFFF)`. | Closed; covered by `golden_test_packed_region_id_matches_disassembly` (Task-11-02 AC-12). |
| `TODO(FEAT-12-OBJECTS-MISSILES)` | `0x2b..0x2f` object/missile codecs | Tracked framing (`0x2b` 21B, `0x2c` var `u32`, `0x2d` 6B, `0x2e` var `u32`, `0x2f` 6B); routed to `RawUnknown` |
| `TODO(FEAT-11-01A)` | `update_c.pak` `npcs.txt` is ASCII-hex/encoded; VFS returns it verbatim | Load `settings_c.pak` â†’ `settings.pak`; defer `update_c` decoding |
| `TODO(FEAT-11-01B)` | `npcs.txt` columns `7..9` timing semantics, col 24 AI type, col 38 drop count, `STR_*` name resolution via `npc_replace_name_*.txt` | Parse only verified columns; leave others unparsed |
| `TODO(FEAT-11-01C)` | Run/jump speeds, stature, attack/cast/hurt frames for NPC templates | Use engine fallbacks (`12/20`, `0`, `12/10/20`) and document them |
| `Task-11-05-11 gap` | `KNpc +0x294..+0x2ac` (24 bytes) has no verified writer; the adjacent `+0x2ac..+0x2cc` secondary-name slot and `+0x2cc..+0x2f2` paperdoll block are verified (§6.2 correction `2026-11-11`) | Keep `+0x294..+0x2ac` as an explicit unknown; FEAT-14/16 must not read it as paperdoll data |

### 9.1 Open Unknowns from the Third Review & Fix Reviews (`2026-11-11`)

These are evidence-backed but not yet concluded. Each is owned by the indicated remediation task;
none may be guessed into code.

| # | Question | Evidence so far | Next probe | Owner |
| :---: | :--- | :--- | :--- | :--- |
| **U-1** | What are attributes 2/3 on the player-template `+0x200` container (`0x23` `+0x3f`/`+0x43`)? | `0x004e2e3f..0x004e2e68` writes; `0x48e320`/`0x500da0` container API | Dump `FUN_00500da0`/`FUN_0048e320` readers; compare with the `SO2GameSvrD` packer | `Task-11-05-02` |
| **U-2** | Does the `[npc+0x4c] == method` gate in `FUN_0050f6f0` hold for a freshly created local player? | `0x0050f7c8` compare; `0x00495660`→`FUN_00494f90` constructor sets `+0x4c` | Dump `FUN_00494f90` `+0x4c` initialization and determine whether a fresh local player takes the teleport (`FUN_0050f2e0`) or the walk (`0x50f805..0x50fafc`) branch; do not guess | `Task-11-05-14` |
| **U-3** | Is attr 2 "current life" in absolute units (`0x23`) or percent (`0x25`/`0x6d` byte)? | `0x25`: attr 1 = 100 + attr 2 = byte; `0x23`: attr 2 = dword, no attr 1 | HP-bar getter that reads attr 2 / attr 1 | `Task-11-05-07` |
| **U-4** | `0x24` `+0x18`: figure id or five-element series for NPCs? | Same `npc+0xa8` slot; `FUN_00495660` figure writer; `0x004f0904` appearance-table reader; `0x51e0c2` stores `figure+1` into a resource lookup | Server-side `0x24` packer or the full `npc+0xa8` reader set | `Task-11-05-07` |
| **U-5** | Semantics of `FUN_004aa8a0` / `FUN_004aa660(npc,4,-1)` (cmd 8) | Call sites only (`0x004a2d2c`, `0x004a2d3b`) | Disassemble both helpers | `Task-11-05-06` |
| **U-6** | Is the `+0xf0` byte / `+0xf1` dword / `+0xf5` dword triple the money block? | Applied to `player+0x65f0` via `FUN_005a6d50` (`0x004e2df9..0x004e2e21`); no money-specific reader observed yet | Disassemble `FUN_005a6d50` and the `player+0x65f0` container; cross-check the `SO2GameSvrD` packer | `Task-11-05-02` |
| **U-7** | Does the client render `KNpc+0x2ac` (the secondary-name slot filled by `0x23` `+0xcc` and `0x24` `+0xcb`), and where? | `FUN_004abc00` (`VA 0x004abc07..0x004abc2b`: NULL early return, `strncpy(32)`, forced `+0x2cb` NUL) has five writers: `0x4e2ef8` (`0x23`), `0x4e3a1e` (`0x24`), `0x4ece09`, `0x4ece71`, `0x50eb8c` (`Task-11-05-12` probe `2026-11-12`, `ev_ba901d4ed2ff8c0f5ad9569cbd6c009f77fdceba489ace7354b57d5c65bf09fa` + `ev_02d7383faaf8c1d52eb6958024e07bbfa1bd72a5233f70c42a80d3efbb472d`); title helper `FUN_004f6900` has direct call sites `0x4e3255`/`0x4edd61`/`0x4edf2f` (correction `2026-11-12`: the former two-address list named containing functions) while `+0x2ac` has no sampled overhead reader | Trace callers of the `KNpc+0xe64` renderer setters and compare with the title path `0x004e3255 → FUN_004f6900(npc+0xe64, npc+0x33f4)`; name the draw site or record "no consumer observed" | planned `Task-11-06` (`TODO(FEAT-11-06A)`) owns the remaining reader probe; `Task-11-05-12` completed the initial probe |
| **U-8** | What do `0x25` bit 3 / `0x6d` bit28, `KPlayer+0x668c` mask `4`, and `KNpcRes` mode `0x3a60102` mean? | Player-only guarded setter/mode blocks: `0x004e4f3a..0x004e4ff0` (`0x25`) and `0x004e4626..0x004e46dc` (`0x6d`). Rust counts only eligible `0x25` packets; `0x6d` only mirrors `min_flags` | **Correction 2026-11-12 (Task-11-05-15 fix review):** mask-4 getter reader observed at `0x004117e8..0x00411807`; enclosing dispatch semantics remain unproven. Earlier 15/6/13/4 caller figures lacked a counting definition; an E8 scan yields 32/17/15/4 candidate call sites (not unique functions). Hypothesis remains a player visual state; trace the reader case and mode resource before naming it. U-8 probe and eventual shared consumer are deferred to planned Task-11-06 (`TODO(FEAT-11-06A)`); reporting parity is Task-11-05-18 | `Task-11-06` (U-8); `Task-11-05-18` (reporting parity) |
| **U-9** | What consumes `KNpc+0xf8` (the `0x25` mirror slot)? | `0x25` stores `(flags2 >> 1) & 0xf` — the 4-bit `mode_val` nibble — there as a WORD (`VA 0x004e4918`), a reset/cleanup path zeroes it (`VA 0x0049bf56`), and the only observed readers are three WORD loads in a comparison helper (`VA 0x004ae240..0x004ae26f`; guarded fallback compares non-zero equal modes); the raw `flags2` word is never persisted by the client | **Correction `2026-11-12` (Task-11-05-17 fix review, RE rule 9):** `0x4ae230` is not an entry point. Probe callers of `FUN_004ae130` and its `FUN_004ae2b0` guard (`0x4ae234`); earlier paths also return true, so the old whole-body "true iff" claim was incorrect. Do not model this in `sync.rs` | `Task-11-06` (deferred from completed `Task-11-05-17`) |



### 3.8. Review Re-verification (`2026-11-10`) â€” `0x24`/`0x25`/`0x26`/`0x2a`/`0x6d`

All addresses below were re-derived from the canonical `z_unpacked.exe` (Ghidra 12.1.4) during the Task-11-05 review; decompiled evidence is retained under `rea_work/feat11_review_*`.

- **`0x24` initial `state_byte` is a `SendCommand` id, not an `NpcDoing` value (`VA 0x004e3662..0x004e36f7`).** The 29-entry table at `0x00875200` stores ids; `SendCommand` (dispatcher `0x0049f6b0`) maps ids to doing via each handler's `FUN_0049d090(n)`: `1->0`, `2->1`, `3/0x19->7`, `5->2`, `6->3`, `7->4`, `8->5`, `9->6`, `10->9`, `11->10`, `14->13`, `15->17`, `17->19`, `19->20`, `20->21`, `21->22`, `22->23`, `23->24`, `26->25`, `27->28`, `29->26`, `30->27`; `4` changes no doing and `0x0c/0x0d/0x10/0x1c` reach the default `SetDoing(0)` handler. `command_params[0..4]` are forwarded and are command-specific.
- **`0x24` ignores the packed `life_percent` (`VA 0x004e3050`)**: only `mps_x`/`mps_y`/`dir` are extracted; the equipment block `+0x19..+0x3a` is applied only when `m_Kind == 5` (`VA 0x004e32d0`), while kind `13` latches `+0x57 & 1` into entity flag `0x40000000`.
- **`0x24`/`0x23` camp mapping**: `FUN_00495fc0` (`VA 0x00495fc0`, table `0x00873134`) derives `m_CurrentCamp` from `m_Camp`; `FUN_00496230` (`VA 0x00496230`, table `0x00873158`, values `0..3`) writes `+0xac`, which is **not** a walk speed.
- **`0x25` review additions**: `+0x50` (`m_SubWorldIndex`) `< 0` skips the whole handler (`VA 0x004e4903`); `dw2` bit 30 primes entity flag `0x10` (`VA 0x004e4c0f`); `flags2` is stored at `+0xf8` (`VA 0x004e4914`) and drives attr `0xc1` bits `0x2`/`0x4000` (`VA 0x004e49a3..0x004e4a24`); `doing_hint` (`flags1 >> 12`) applies `val8` (hint 1) or sets flag `0x8000` + `[+0x33dc]` (hint 2) at `VA 0x004e4aa4..0x004e4bda`. `0x25` never writes attr bit `0x8`, so the claim that it â€œrefreshesâ€ that gate bit is not confirmed. **(Corrected `2026-11-11`, second `Task-11-05-05` fix-review pass — RE rule 9: the `+0xf8` store at `VA 0x004e4918` writes only the 4-bit `mode_val` nibble `(flags2 >> 1) & 0xf` as a WORD, not the raw `flags2` word; wire bit 0 (`flag0`) is transient and drives only the attr `0xc1` bit `0x2` gate. The original "`flags2` word → `[npc+0xf8]`" wording here and in `REVIEW-Task-11-05.md` §5 was a mis-read; tracked as `Task-11-05-17` + U-9.)**
- **`0x26` command semantics (`VA 0x004e50e0`, `VA 0x0049ebd0`)**: the local player only forwards ids `{1,5,6,7,0x0a,0x0b,0x0e,0x11,0x12,0x15,0x16,0x17,0x18,0x19}`; `5` + `param1 == -1` is a local-only skill encoding rewritten to id `3`; skill id/level for id `3`/`0x19` come from `param_z` (`+0x12`, low 16 bits / bits `16..23`), while `+0x17`/`+0x1b` feed other fields. Id `2` is the move-to command, `5/6/7` are Walk/Run/Jump animations, `8` is the local death-like command, `10` Hurt, `11` Death, `14` SpecialSkill.
- **`0x2a` (`VA 0x004e5480`)**: local-player only; it calls `SendCommand(8,...)`, whose handler (`FUN_004a2a60`) sets `SetDoing(5)`, `total_frames = 0x36`, life attribute `2 = 1` and attribute `0xc1 = 0`. It does not send command `11` (`Death`); remote NPC death must arrive as `0x26` id `11`.
- **`0x6d` (`VA 0x004e4270`)**: life/flags are non-local only (`VA 0x004e4355`); `dir` requires non-local + `doing != 5/6` + `kind != 6` (`VA 0x004e453d`); bit 14 primes entity flag `0x10`; `value3` (bits `16..18`) writes attribute `0x9b`, not `camp_raw`.

### 3.9. Second Review Re-verification (`2026-11-10`) — Ordering, Flags, Command Handlers & `0x23` Layout

- **`0x25` `flag_bit30` is same-packet.** `VA 0x004e4c18..0x004e4c24` sets flag `0x10` through `FUN_0049bc70(0x10,1)`; the gate check `VA 0x004e4c74..0x004e4c86` reads that same flag afterwards. A packet with bit 30 set therefore snaps immediately, and the snap path consumes the flag.
- **`FUN_0049bc70` is boolean.** Its body is `if (param_2 == 0) flags &= ~param_1; else flags |= param_1;`; `0x6d` passes the full 2-bit `flag2` (`VA 0x004e438c`), so any non-zero value (including `2`/`3`) sets flag `0x200000`.
- **Command 2 net doing is Stand.** `FUN_004a2650` (`VA 0x004a2944..0x004a2949`) is the only `SetDoing` call and passes `1`; the pathfinding helper `FUN_005b0670` never calls `SetDoing`. `0x25`'s move-to command therefore sets a target while the doing state remains Stand; movement is driven by the separate path controller.
- **Command 8 does not restore doing.** `FUN_004a2a60` saves `m_Doing` at `[ebp-4]` (`VA 0x004a2a93`) but the function never reads that slot back; the only `SetDoing` is `5` (`VA 0x004a2c05`). It also does `FUN_0048ef80(2,1)` -> `[entity+0xf0] |= 2`, `FUN_0049bc70(0x80,1)`, life attr `2 = 1`, attr `0xc1 = 0` (`VA 0x004a2d01`) and attr `0xc2 = 0` (`VA 0x004a2d12`). The claimed `SetDoing(saved)` at `0x004a2ee4` is outside the function (it ends at `0x004a2ef2`) and does not exist.
- **`0x24` extra-slot loop is unbounded by kind.** The paperdoll block `+0x19..+0x2c` is guarded by `m_Kind == 5` (`VA 0x004e32d0`), but the `+0x2e..+0x3a` loop (`VA 0x004e34c7..0x004e352d`) runs for every kind.
- **`0x23` layout is now confirmed from `FUN_004e2a90`:** `+0x0a` byte is `m_Camp`; five `u16` stats occupy `+0x15..+0x1f`; `+0x1f`, `+0x23`, `+0x27`, `+0x2b` are 32-bit fields; `+0x23` is applied as attribute 2 (life) at `VA 0x004e2d5b`, `+0x2b` as attribute `0xf` (mana); `+0x2f`/`+0x31`/`+0x33` are `u16`; `+0x35`/`+0x39` are `map_x`/`map_y`; `+0x87` is a dword and `+0x8b` a byte before the `+0x8c` string. The previous Rust struct split (`remain_point` + ten `u16` stats + PK fields) was misaligned; `+0x23` is a dedicated life dword, not `cur_dexterity`.
- **Command 10 frames:** `FUN_004a3ff0` copies the full `param_y` dword to `[entity+0x38f4]` (`VA 0x004a400b..0x004a4011`), without narrowing.

### 3.10. Third Review Re-verification (`2026-11-11`) — `0x23` Identity/Tail, `0x25` Flags, `0x23` Strings/Position, cmd 8 & LOWs

All addresses below were independently re-disassembled from the canonical `z_unpacked.exe` with
`objdump -d -M intel --start-address=… --stop-address=…` during the third-review validation.

- **`0x23` identity bytes are `sex` / `figure` / `level` (`VA 0x004e2bcf..0x004e2c02`).**
  `mov dl,[ecx+0x8]` → `mov [eax+0xa8],dl` (figure id); `mov dl,[ecx+0x7]` → `mov [eax+0xa9],dl`
  (sex, `1 = male` / `2 = female`); `movsx cx,[eax+0x9]` → `mov [edx+0xae],cx` (level);
  `mov dl,[ecx+0xa]` → `mov [eax+0xaa],dl` (camp). `FUN_00495660` is the 4-way body-template
  factory, and `0x0049aab3` (`cmp ecx,1; sete dl`) proves the sex convention. No five-element series
  is read by `FUN_004e2a90`.
- **`0x23` `+0x3f/+0x43` are attribute payloads, not currency (`VA 0x004e2e3f..0x004e2e68`).**
  `push 0x2` / `call 0x500da0` on `player+0x200` for `+0x3f`; `push 0x3` for `+0x43`. The
  container-like block is `+0xf0` byte / `+0xf1` dword / `+0xf5` dword, applied to `player+0x65f0`
  through `FUN_005a6d50` (`0x004e2df9..0x004e2e21`). `+0xee` goes to `[player+0x6660]`
  (`0x004e2de9..0x004e2df3`); `+0xf9/+0xfd/+0x101/+0x105/+0x109` are stat dwords and `+0x10d` is
  `tong_name_id` → `npc+0x264` (`0x004e2f00`).
- **`0x23` string slots are stall / name / secondary (`VA 0x004e2eb9..0x004e2ef8`).** `+0x8c` →
  `npc+0x1ec` (`strcpy`, length at `+0x20c`); `+0xac` → `npc+0x84` (`strcpy`, length at `+0xa4`);
  `+0xcc` → `FUN_004abc00` (`npc+0x2ac`). There is no title slot in `0x23`; `0x24` `+0x10b` owns the
  title.
- **`0x23` applies the login position (`VA 0x004e2e70..0x004e2eb1`).** Both axes are checked
  `>= 0`, then `FUN_0050f6f0(npc, method, map_x, map_y, 0)` is called. Inside
  `FUN_0050f6f0` the method is compared with `[npc+0x4c]` (`0x0050f7c8`) and
  `FUN_0050f2e0(npc, x, y, 1)` is called (`0x0050f7de`). `FUN_00553840` converts the arguments with
  `x >> 9` / `y >> 10`, so `map_x`/`map_y` are **MPS pixel coordinates**, not cell indices. The
  `[npc+0x4c]` gate remains U-2.
- **`0x25` non-local flag trio (`VA 0x004e48a6..0x004e4996`).** The non-local branch forces
  attr 1 = 100 (`push 0x1 / push 0x64 / push 0x0 / call 0x514520`) and applies `0x200000`,
  `0x8000000`, `0x40000` through three `FUN_0049bc70` calls. The sources are confirmed:
  `[ebp-0x4] = (flags1 >> 6) & 1` (`0x004e48a6..0x004e48ba`),
  `[ebp-0x10] = (flags1 >> 5) & 1` (`0x004e48bd..0x004e48ca`), and
  `[ebp-0x20] = (flags1 >> 7) & 1` (`0x004e48cd..0x004e48da`).
- **`0x25` `flags1` bit 3 is a player-only state bit (`VA 0x004e4858..0x004e486c` → `VA 0x004e4f3a..0x004e4ff0`).**
  Gate `FUN_00409ec0(npc)` = `(*(u32*)(npc+0xf0) & 0x200) != 0`; the 4-way player factory sets both
  `+0xf0` bit `0x200` (`VA 0x004957e2..0x004957ec`) and `+0x108 = 5` (`VA 0x004957f4`), so the block runs
  for local **and** remote players, unlike the index-1-only trio/life/`dir` block. It sets/clears
  `KPlayer+0x668c` bit `0x4` via `FUN_0048a0d0(player, 4, bit3)` and toggles
  `FUN_0054f780`/`FUN_00550000(npc+0xe64, 0x3a60102)` on `KNpcRes`. Rust does not model the bit (U-8).
- **cmd 8 side effects (`VA 0x004a2a60..0x004a2ef2`).** Entry gate `[npc+0x58] < 0` → `OnStand` +
  return 0; `[npc+0xf0] |= 2`; flag `0x80`; `SetDoing(5)`; misc clears `+0xbb4..+0xc20` and
  `memset(+0xc24, 0, 0x1c)`; `[npc+0x64] = 0` (map_z); attr 2 = 1; attr `0xc1 = 0`; attr `0xc2 = 0`;
  buff purge `0x96..0x9a` and `0x9b..0xa3` (level > 0); `[npc+0x38f4] = 0x36`; `[npc+0x38f8] = 0`.
  `FUN_004aa8a0` / `FUN_004aa660(npc,4,-1)` remain U-5.
- **LOW-1 (`VA 0x004e2d8d..0x004e2de0`).** `+0x31` is applied as attribute `0x11`; `+0x0c` is passed
  to `FUN_0053cdc0(player+0x5da0)` and stored at `npc+0x210`; `+0x0b` is unread.
- **LOW-2 (`VA 0x004e2c5e..0x004e2c6a`).** `+0x0d` → `npc+0x38a0` and `+0x11` → `npc+0x38a4`: two
  independent 32-bit experience dwords, not a single `i64`.
- **LOW-3 (`VA 0x004aa1d0..0x004aa20d`).** `FUN_004aa1d0` recomputes `npc+0x38a8` from a
  `(camp, level)` `u16` table (`imul edx,edx,0xc8` then `movsx eax, WORD PTR [eax+edx*2]`), so the
  `+0x1f` value is overwritten; `0x511c59` / `0x511cb3` consume it as a base value. The
  `life / +0x1f` percent conversion stays **inferred** (U-3).
- **LOW-4.** Repo-wide non-test scan: `current_camp`, `min_flags`, `initial_command_id` and
  `initial_command_params` have no production reader. TODO anchors must stay visible.
- **LOW-5 (`VA 0x004e3270..0x004e3273`, `VA 0x004f0904..0x004f0911`).** `0x24` `+0x18` is written to
  `npc+0xa8`, the same slot `0x23` fills with the figure id; the reader multiplies by `0x50` to index
  the appearance table. Figure-vs-series remains **U-4**.

### 9.2 Task-11-06 Ownership Correction (2026-11-12)

The [parent ownership table](Task-11-06.md#4-inherited-unknown-and-todo-ownership) assigns U-7 to Task-11-06-07, U-8/visibility to Task-11-06-06, U-9 and pet/peace relation inputs to Task-11-06-05, playback to Task-11-06-03, FSM durations to Task-11-06-04 and identity/default appearance to Task-11-06-02. Broad 11-06A/B/ANIM anchors remain traceable and migrate in those implementation tasks. These remain open unknowns, not new verified behavior.

### 9.3 Raw `m_Doing` `5`/`6` Verdict (TASK-11-06-28, 2026-11-13)

- **Canonical Binaries Inspected:**
  - Client executable: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`19,681,280` bytes, `SHA-256 = 83BA1862E3D9ADC0651ED794B7F22F1BAA4A55E207C362ABCE6E1CCB8EC5421E`).
  - Client PAK resources (`D:\Games\Volam\Client-2021-Offline-Original\data\`): `settings.pak` and `shiina.pak`.
  - Server binary: `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin` (`25,399,296` bytes ELF64, `SHA-256 = CA9FB6EC6FD71F004840F4D5CA6D68518DC3796BB737E5621044AD6C3A9AE224`).
- **Paint Action ID Verification (**Observed**):**
  - `objdump -d -M intel --start-address=0x004a0e00 --stop-address=0x004a2571` (`KNpc::Paint`, jump table `0x004a2574`):
    - `m_Doing == 5` (`VA 0x004a151b`) sets paint action index `0xa` (`10`) and start ratio `[ebp-0x8c] = 0.0f` (`fldz` at `0x004a0e52`).
    - `m_Doing == 6` (`VA 0x004a153d`) sets paint action index `0xa` (`10`) and start ratio `[ebp-0x8c] = 1.0f` (`fld1` at `0x004a155a`).
    - By comparison: `m_Doing == 7`/`8` (`0x004a1827`) -> action `0xc` (`12`); `m_Doing == 9` (`0x004a2058`) -> action `0x5` (`5`); `m_Doing == 10` (`0x004a207a`) -> action `0x9` (`9`).
  - Action table loader (`VA 0x0047cdc0`) opens `\settings\npcres\基本动作表.txt` (`VA 0x00866e80`), maps action strings against `\settings\npcres\动作编号表.txt` (`VA 0x00866ea0`), and populates `WORD [0xaec4a8 + 0x200c0 + i*2]` = `0xb0c568`. `KNpc::Paint` (`0x004a2369..0x004a23a8`) forwards `(id, 0, [ebp-0x8c])` through `0x004fb330` -> `0x005f2540`/`0x005f2990`, where `0x005f25e0` reads `WORD [eax*2 + 0xb0c568]` into 32-byte records at `0xaec4d8` and passes `ebp+0x10` (`[ebp-0x8c]`) directly to animation playback vtable `+0x1c` (`VA 0x005f284e`/`0x005f28d4`/`0x005f2947`).
  - Client PAK extraction (Python NRV2B-8 decompressor matching `jx2-vfs` on `settings.pak` and `shiina.pak`, `\settings\npcres\基本动作表.txt`): row `5` = `被击` (Hurt), row `9` = `击倒` (Knockdown), row `10` (`0xa`) = **`死亡`** (`被击03` / `骑马死亡`, Death), row `12` (`0xc`) = `攻击1` (Attack1).
- **Client & Server Command / State-Machine Trace (**Observed**):**
  - `cmd 8` (`VA 0x004a2a60`) calls `SetDoing(5)` and starts the 54-tick (`0x36`) death animation (`OnDoing(5)` at `VA 0x004a6b80`); `CanChangeDoing` (`VA 0x0049ee3f..0x0049ee5d`) admits only `cmd 9` while in state `5` and nothing in state `6`.
  - `cmd 9` (`VA 0x004a3f30`) calls `SetDoing(6)` and sets `[npc+0x38f4]` (`[npc+0x3908] + [world+0x36d2d0]` if `IsPlayer()` else `0`). `OnDoing(6)` (`VA 0x004a6ca0`) checks `0x4a08e0` (`[npc+0x38f4] < [world+0x36d2d0]`) and, once satisfied, clears buffs/effects and transitions out via `0x4a25f0` (`OnStand` / revive) and `0x4ac0a0` (if `[npc+0x108] != 4`).
  - Client remote callers of `SendCommand(9, ...)` (`VA 0x0049ebd0`):
    - `0x25` `S2cNpcPosMinSync` (`VA 0x004e47b0`, `0x004e4a29..0x004e4aa4`): when `flags1` bit 4 == `1` (`[ebp-0x18] != 0`) and entity is in `IsDoing(5)||IsDoing(6)`, calls `SendCommand(9, 0, ...)` (`VA 0x004e4a85`); when `flags1` bit 4 == `0` and entity is not in `5`/`6`, calls `SendCommand(8, 0, ...)` (`VA 0x004e4a9f`).
    - `0x26` `s2c_npccommand` (`VA 0x004e50e0`): forwards server command byte `[packet+0x9]` to `SendCommand` (`VA 0x004e5233`/`0x004e525f`) unconditionally for non-local entities (`IsPlayer() != 1`) and through an allowlist for the local player (`cmd 9` is excluded from the local-player allowlist).
    - Local player revive action (`VA 0x0048a850`, called from `0x0040b14e`): checks `IsDoing(5)||IsDoing(6)` (`0x0048a8f7..0x0048a90a`), calls `SendCommand(9, param1, 0, ...)` (`VA 0x0048a941`), and sends C2S `[0x26, 0x05, param1]` (`VA 0x0048a946..0x0048a984`, matching `KProtocolProcess::C2S_NpcImmedCommandSync` in `SO2GameSvrD_unpacked.bin` at ELF VA `0x663d08`).
  - Server `SO2GameSvrD_unpacked.bin` (`0x25` builder at ELF VA `0x64a280` -> `0x64a47e..0x64a4c3`, and `0x6d` builder inside `0x64a790` -> `0x64a9cf..0x64aa11`): calls `KNpc::IsDoing` (`ELF VA 0x4d4906`, `DWORD [npc+0x140] == arg`) for `5` and `6`, and sets the alive sync bit (`0x10` in `0x25` `flags1`, `0x8000` in `0x6d`) **if and only if** `!(IsDoing(5) || IsDoing(6))`.
- **Verdict (**Observed**, high confidence):** Raw `m_Doing == 5` is **Death** (active dying sequence, `cmd 8` -> `SetDoing(5)`, painting `死亡` from `0.0f`), and raw `m_Doing == 6` is **Post-Death Corpse / Revive Wait** (`cmd 9` -> `SetDoing(6)`, painting `死亡` at end-of-clip `1.0f`, transitioning out on timer/sync). Neither `5` nor `6` is `Skill` or `Magic` (`7`/`8` paint `攻击1`; `9` paints `被击`/Hurt; `10` paints `击倒`/Knockdown).
- **New Audit Finding (`HIGH`, allocated to `TASK-11-06-29` under `TASK-11-06-05` triage, NOT edited in `11-06-28`) — `fsm.rs` `NpcDoing`/`NpcCommand` Audit:**
  - At `11-06-28`, `crates/jx2-world/src/fsm.rs` mapped `NpcDoing::Skill = 5`, `NpcDoing::Magic = 6`, `NpcDoing::Hurt = 9`, `NpcDoing::Death = 10` and treated `NpcCommand::Hurt` as `cmd 9` / `NpcCommand::Death` as `cmd 8` (while binary `cmd 8 -> SetDoing(5)` Death, `cmd 9 -> SetDoing(6)` Corpse/Revive, `cmd 10 -> SetDoing(9)` Hurt, `cmd 11 -> SetDoing(10)` Knockdown).
  - **Blast radius (`git grep` across `crates/`):** `crates/jx2-world/src/{fsm.rs,entity.rs,sync.rs,world.rs,visual_action.rs,action_duration.rs}` and tests `crates/jx2-world/tests/{fsm_and_movement_tests.rs,network_sync_tests.rs,world_action_duration_tests.rs,world_relation_tests.rs}`. Left untouched under `11-06-28`; tracked by `TODO(FEAT-11-06-05)` for allocation during `TASK-11-06-05` re-review.
  - **Resolution (`2026-11-13`, `TASK-11-06-29` + `TASK-11-06-30`):** Remediated in `TASK-11-06-29` (`a6b3cd7`: `NpcDoing` `5..=12` realigned to `Death/Corpse/Attack/Cast/Hurt/Knockdown/GetUp/Hurt2`, `NpcCommand` + `jx2_protocol::NpcCommandKind` `8..=11` realigned to `Death/Corpse/Hurt/Knockdown`, `can_change_doing` aligned to `VA 0x0049ee3f..0x0049ee75`, `step_entity_fsm` keeps `Death`/`Corpse` terminal and transitions `Knockdown -> GetUp (0x1b = 27) -> Stand`, `sync.rs` alive/command handlers updated, `visual_action.rs` `5..=12` promoted to `MappingAssurance::Verified`), with the follow-on `action_duration.rs` test repair completed in `TASK-11-06-30` (`da3192b`) and §7.1.1/§7.1.2/§9.3 documentation updated in `TASK-11-06-29`.
