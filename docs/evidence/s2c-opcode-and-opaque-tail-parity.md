# Evidence: S2C Opcode & Opaque-Tail Parity

- **Binaries:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `SO2GameSvrD_unpacked.bin` (`D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin`) — SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`
- **Date:** 2026-12-16
- **Confidence:** `observed` for all `z_unpacked.exe` handler VAs, `G_N_S2C_PROTOCOL_SIZE` slots, `KProtocolProcess` dispatch entries, `S2C 0x62` 54-subcommand table, `S2C 0x31` field handlers, and `S2C 0x70`/`0x87`/`0x92`/`0x9b`/`0x9d`/`0xa4`/`0x80`/`0x55`/`0x4c` disassembly; `derived` for Rust anchor reconciliation (`opcode.rs`, `dispatcher.rs`, `item.rs`, `sync.rs`, `game_session.rs`, `guild.rs`, `chat.rs`, `mail.rs`); `inferred` for domain state/UI semantics delegated to downstream tasks (`R-07..R-18B`)
- **Reproduce:**
  ```powershell
  $obj = 'C:\msys64\ucrt64\bin\objdump.EXE'
  $z = 'C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe'
  $s = 'D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin'
  & $obj -d -M intel --start-address=0x004e0f00 --stop-address=0x004e1fa0 $z  # KProtocolProcess ctor (141 S2C slots)
  & $obj -s --start-address=0x008f760c --stop-address=0x008f7840 $z       # G_N_S2C_PROTOCOL_SIZE table (0x20..=0xac)
  & $obj -d -M intel --start-address=0x004eab70 --stop-address=0x004eac10 $z  # S2C 0x70 AttributeSetSync
  & $obj -d -M intel --start-address=0x004e6450 --stop-address=0x004e6e00 $z  # S2C 0x31 s2cSyncItem
  & $obj -d -M intel --start-address=0x0052ee20 --stop-address=0x0052ef00 $z  # S2C 0x31 +0x37 helper
  & $obj -d -M intel --start-address=0x004b3a00 --stop-address=0x004b3a80 $z  # [item+0xc18] setter
  & $obj -d -M intel --start-address=0x004b39b0 --stop-address=0x004b3a00 $z  # [item+0xbe8] custom_tail setter
  & $obj -d -M intel --start-address=0x005a1fb0 --stop-address=0x005a3172 $z  # CTongRetProcessor (54 S2C 0x62 subs)
  & $obj -d -M intel --start-address=0x004e2760 --stop-address=0x004e2840 $z  # S2C 0x4c
  & $obj -d -M intel --start-address=0x004ec6b0 --stop-address=0x004ec710 $z  # S2C 0x55 -> 0x558950 -> 0x602b50
  & $obj -d -M intel --start-address=0x004e40c0 --stop-address=0x004e4200 $z  # S2C 0x80
  & $obj -d -M intel --start-address=0x004ed440 --stop-address=0x004ed560 $z  # S2C 0x87
  & $obj -d -M intel --start-address=0x004ed8e0 --stop-address=0x004ed970 $z  # S2C 0x92 -> 0x56fdc0 / 0x5cb900
  & $obj -d -M intel --start-address=0x005cb900 --stop-address=0x005cba00 $z  # S2C 0x92 1024B memcpy
  & $obj -d -M intel --start-address=0x004ee030 --stop-address=0x004ee0c0 $z  # S2C 0x9b -> 0x51d6a0
  & $obj -d -M intel --start-address=0x0051d8d0 --stop-address=0x0051d9a4 $z  # S2C 0x9b 68B record reader
  & $obj -d -M intel --start-address=0x004ee0c0 --stop-address=0x004ee130 $z  # S2C 0x9d
  & $obj -d -M intel --start-address=0x004ee390 --stop-address=0x004ee440 $z  # S2C 0xa4 -> 0x53d2d0
  ```
- **Used by:** `R-06A`, `TASK-05-16-01`, `TASK-05-16-02`, `TASK-05-16-03`, `TASK-05-17-01`, `TASK-05-17-02`, `TASK-05-17-03`, `TASK-05-17-04`, `TASK-05-18-01`, `TASK-05-18-02`, `TASK-05-18-03`

---

## 1. Claim Validation Matrix (`R-06A`)

### Claim 1 — `60/141` S2C `RawUnknown` Breakdown

**Verdict:** **Confirmed** (with overlap and line-anchor corrections).

- Rust `S2cOpcode` (`crates/jx2-protocol/src/opcode.rs:638-734`) is missing **53** of the `141` `G_N_S2C_PROTOCOL_SIZE` slots (`0x20..=0xac`), and has **7** `Unverified*` variants (`0x61, 0x63, 0x68, 0x71..0x74`). (`0x70` is also named `Unverified0x70`, but is already decoded as `AttributeSetSync` — see Claim 2.)
- **Overlap correction:** `0x71` (`0x004e3e40`) and `0x74` (`0x004e3e80`) are already tasked in `TASK-05-14` (`R-01`), leaving **58 untasked S2C opcodes**:
  - **5** untasked `Unverified*`: `0x61, 0x63, 0x68, 0x72, 0x73`;
  - **53** absent:
    - **47** active non-NULL handlers (`KProtocolProcess` ctor VAs in §2);
    - **1** binary no-op: `0x6b` (`0x004ed140`, `ret 8`);
    - **2** NULL-slot special-case handlers: `0x3c` (`23` B at `0x00622c10`) and `0x8a` (`10` B at `0x00639ca0`);
    - **3** genuinely unused NULL slots: `0x3f` (`-1`), `0x5a` (`-1`), `0x6f` (`-1`).
- **Line-anchor drift noted:** `S2cOpcode` is at `opcode.rs:638-734`, `decode_s2c` is at `dispatcher.rs:682-999`, `RawUnknown` warn-once is at `game_session.rs:4656-4664`, and `on_player_reborn_sync` / `on_player_charm_sync` are at `sync.rs:561-585`.

### Claim 2 — `S2C 0x70`

**Verdict:** **Partially Confirmed.**

- **Confirmed:** The enum variant is still named `S2cOpcode::Unverified0x70` (`crates/jx2-protocol/src/opcode.rs:710`), even though it decodes as `AttributeSetSync` (`0x004eab70`, 13 B).
- **Refuted ("only `attr_id == 0x62` consumed"):** `crates/jx2-world/src/sync.rs:322, 593-612` (`on_attribute_set_sync`) already stores every `(npc_id, attr_id, value)` into `world.set_entity_attr` and explicitly handles `0xa2`, `0xa8`, and `0x177` in addition to `0x62` (`battlefield.rs:468`).

### Claim 3 — `S2C 0x31` (`S2cItemSync`)

**Verdict:** **Partially Confirmed (Field-Label Inversion).**

- `handle_item_sync` (`crates/jx2-app/src/game_session.rs:5945`) reading `pkt.cur_durability` (wire `+0x29`) as stack count for `genre != 0` reads the **correct** wire offset (consistent with `docs/evidence/item-sync-and-move-protocol.md` Addendum).
- The actual defect is mislabeled fields at `crates/jx2-protocol/src/item.rs:70-71`, where wire `+0x2b`/`+0x2d` are named `stack_count`/`max_stack_count` instead of `lingqi`/`max_lingqi` (or hi/lo suit ID when `flags & 0x10000`).
- Static RE of `KProtocolProcess::s2cSyncItem` (`0x004e6450`) further proves:
  - `+0x37` (`padding_37`) is a **live boolean flag** passed to `0x0052ee20(&item, pkt[0x37])`: if nonzero, calls `0x004b3a00(item, 0x4888a6ff)`; else `0x004b3a00(item, 0)`. Stored at `[item+0xc18]`.
  - `+0x54` (`u32`) is passed to `0x004b3a00(item, DWORD [pkt+0x54])`, stored at `[item+0xc18]` (timeout/expiration).
  - `+0x61..` (`custom_tail`, len `pkt_len - 0x60`) is passed to `0x004b39b0(item, pkt+0x61, len)`, which formats non-empty strings into `[item+0xbe8]` via `ds:0x85f168` (`0x873658`).
  - `generator_param` (`+0x38..+0x54`) and `extra_param` (`+0x58..+0x5e`) remain raw arrays with no separate field-level consumer found in `0x004e6450`.

### Claim 4 — `S2C 0x62` (`NewTongHandler`)

**Verdict:** **Confirmed (Exact 54-Subcommand Reconciliation).**

- `CTongRetProcessor` (`0x005a1fb0..0x005a3172`, 16-byte member-pointer slots `[this + 0x08 + sub*0x10]`) registers **54** sub-commands (`0x01..=0x36`).
- `crates/jx2-protocol/src/chat.rs:622-715` types **21** sub-commands (`0x01, 0x05, 0x06, 0x07, 0x08, 0x0b, 0x0c, 0x0f, 0x11, 0x15, 0x16, 0x1b, 0x1c, 0x28, 0x2a, 0x2e, 0x2f, 0x31, 0x32, 0x34, 0x35`, correcting the catalog off-by-1 count of "20") -> **33 untyped**:
  - **5** already raw-parsed in `crates/jx2-social/src/guild.rs:712-772`: `0x0a` (`0x5a4400`), `0x0e` (`0x5a45d0`), `0x18` (`0x5a48d0`), `0x30` (`0x5a5530`, CDC `0x66`), `0x36` (`0x5a5250`);
  - **5** binary-verified empty no-ops in `z_unpacked.exe`: `0x04` (`0x5a3960`), `0x13` (`0x5a46b0`), `0x21` (`0x5a4ed0`), `0x22` (`0x5a4ef0`), `0x23` (`0x5a3980`);
  - **23** active unhandled sub-commands: `0x02, 0x03, 0x09, 0x0d, 0x10, 0x12, 0x14, 0x17, 0x19, 0x1a, 0x1d, 0x1e, 0x1f, 0x20, 0x24, 0x25, 0x26, 0x27` (CDC `0x28`), `0x29, 0x2b, 0x2c, 0x2d, 0x33` (CDC `0x69`).
- `0x08` (`RelayListReady`) `list_kind 10/11` confirmed unwired: `game_session.rs:5072-5073` matches only `1..=6 | 8 | 9`, and `guild.rs:698` queues `pending_relay_lists` with 0 callers.

### Claim 5 — 8 Opaque-Tail Opcodes

**Verdict:** **Partially Confirmed** — exact binary verdict per opcode:

- **`0x4c` (`0x004e2760`, 6 B):** **0 opaque bytes** — `npc_id: u32 (+1)`, `state: u8 (+5)`. If NPC found, calls `0x54f780([npc+0xe64], 0x3890001)` (sets NPC flag/bit); otherwise updates MRU cache `0x9be694` (`0x45c080`).
- **`0x55` (`0x004ec6b0 -> 0x00558950 -> 0x00602b50`, 25 B):** Forwards `(a, b: u16, c)` to `PIP_CHILD` anti-cheat IPC pipe helper (`TODO(FEAT-11-04A)`).
- **`0x80` (`0x004e40c0 -> CDC 0x81` at `0x00634c57`, VarU32):** Dispatches `uParam` (`sub_cmd`) `0..=3` to UI methods `0x6567d0` (`1`), `0x656b40` (`2`), `0x656890` (`3`).
- **`0x87` (`0x004ed440`, 65 B):** **Intentionally opaque tail** — client only `memcpy`s **2 bytes** (`pkt+1..+3`) into `[player+0x1c8]`; trailing 62 bytes are genuinely ignored by `z_unpacked.exe`.
- **`0x92` (`0x004ed8e0 -> 0x0056fdc0` slot `1..5` + `0x005cb900`, 1028 B):** **Intentionally opaque 1024-byte block** — `0x005cb900` clamps length to `0x400` (`0x400` on invalid length `-1`/`>0x400`) and `memcpy`s verbatim into `[player + 0x13658 + slot*0x400]`.
- **`0x9b` (`0x004ee030 -> 0x0051d6a0`, VarU32):** `count = BYTE [pkt+6]` (clamped `< 100`), followed by `count` records of `0x44` (68 B) copied to `[this + 0x0c + i*0x44]`. Reader at `0x0051d8d0..0x0051d9a4` proves each 68 B record is `(name: [u8; 66], kind_or_tag: u16)` (matched against `[npc+0x84]` and global `0xa64eae`, paired with `0x9d`).
- **`0x9d` (`0x004ee0c0`, 41 B):** **0 opaque bytes** — copies 32 B string (`+1..+33`) to `0xa64eae`, stores `param1: u32 (+0x21)` -> `0x9bcbb8` & `param2: u32 (+0x25)` -> `0x9bcbbc`, fires `CDC 0xae(param1, param2)`.
- **`0xa4` (`0x004ee390 -> 0x0053d2d0`, 29 B):** Reads `values: [u32; 3]` (`+0x01, +0x05, +0x09` -> `0x53cf60`), skips **8 unused bytes** (`+0x0d..+0x14`), reads `u32` at `+0x15` (`0x53d060`) and `u32` at `+0x19` (`0x53d120`), fires `CDC 0xc0(0, 0)`.

---

## 2. Complete 58-Opcode Table (53 Absent + 5 Untasked `Unverified*`)

All handler VAs and `G_N_S2C_PROTOCOL_SIZE` entries observed in `z_unpacked.exe` (`KProtocolProcess` ctor `0x004e0f00..0x004e1fa0`, `G_N_S2C_PROTOCOL_SIZE` `0x008f760c`).

| Opcode | Status | `G_N_S2C_PROTOCOL_SIZE` | `KProtocolProcess` VA / Special | CDCs | Primary Callees | Classification / Notes |
| :---: | :--- | :---: | :--- | :--- | :--- | :--- |
| `0x30` | `ABSENT` | `7` | `0x4e63b0` | — | `496b30, 5001f0, 501770` | Active non-NULL handler |
| `0x3c` | `ABSENT` | `23` | `handler=NULL` | — | — | Special-case handler at `0x00622c10` |
| `0x3f` | `ABSENT` | `-1` | `handler=NULL` | — | — | Genuinely unused NULL slot |
| `0x49` | `ABSENT` | `3591` | `0x4eb810` | — | `51f580` | Active non-NULL handler |
| `0x4e` | `ABSENT` | `6` | `0x4ebbe0` | — | `496b30, 4abce0` | Active non-NULL handler |
| `0x52` | `ABSENT` | `6` | `0x4ec240` | — | `496b30, 5112c0` | Active non-NULL handler |
| `0x53` | `ABSENT` | `11` | `0x4ec2a0` | — | `496b30, 49bc70, 49ebd0, 4ef720` | Active non-NULL handler |
| `0x54` | `ABSENT` | `9` | `0x4ec540` | `0x1c, 0x1e` | `496b30, 49bc70, 49d170, 4ef720` | Active non-NULL handler |
| `0x56` | `ABSENT` | `1` | `0x4ec6f0` | — | `558990` | Active non-NULL handler |
| `0x57` | `ABSENT` | `21` | `0x4ec710` | — | `421d30, 496b30, 496fd0, 4975a0` | Active non-NULL handler |
| `0x58` | `ABSENT` | `77` | `0x4ec8c0` | — | `421d30, 470a20, 496b30, 496fd0` | Active non-NULL handler |
| `0x5a` | `ABSENT` | `-1` | `handler=NULL` | — | — | Genuinely unused NULL slot |
| `0x5c` | `ABSENT` | `45` | `0x4ecb60` | — | `496b30, 514520` | Active non-NULL handler |
| `0x5f` | `ABSENT` | `7` | `0x4eb7e0` | — | `4bfa00` | Active non-NULL handler |
| `0x61` | `Unverified0x61` | `-1` | `0x4eb8b0` | — | `421d30, 4eeac0` | Active non-NULL handler (untyped variant) |
| `0x63` | `Unverified0x63` | `-1` | `0x4eba00` | — | `496b30, 5ecd80, 7aaa20` | Active non-NULL handler (untyped variant) |
| `0x68` | `Unverified0x68` | `2` | `0x4ed030` | — | `4e0910` | Active non-NULL handler (untyped variant) |
| `0x6b` | `ABSENT` | `11` | `0x4ed140` | — | — | **NOOP** (`ret 8`) |
| `0x6f` | `ABSENT` | `-1` | `handler=NULL` | — | — | Genuinely unused NULL slot |
| `0x72` | `Unverified0x72` | `9` | `0x4e3ec0` | — | `496b30, 5a92f0` | Active non-NULL handler (untyped variant) |
| `0x73` | `Unverified0x73` | `9` | `0x4e41f0` | — | — | Active non-NULL handler (untyped variant) |
| `0x77` | `ABSENT` | `-1` | `0x4e3f30` | `0x75` | — | Active non-NULL handler |
| `0x79` | `ABSENT` | `96` | `0x4e3f60` | `0x7b` | `53b540` | Active non-NULL handler |
| `0x7b` | `ABSENT` | `1` | `0x4e3fd0` | — | `496b30, 4bf3f0` | Sets `[player+0x662c]=0x1518`, `[+0x6650]=2` |
| `0x7d` | `ABSENT` | `9` | `0x4ec470` | — | `496b30, 49bc70, 4ef720, 7b4a60` | Active non-NULL handler |
| `0x83` | `ABSENT` | `-1` | `0x4ed150` | `0x88` | `5230f0` | Active non-NULL handler |
| `0x84` | `ABSENT` | `-1` | `0x4ed1a0` | `0x89` | `496b30, 499cd0, 4eeaf0, 4eeb10` | Active non-NULL handler |
| `0x85` | `ABSENT` | `7` | `0x4ed310` | — | `496b30, 49a3c0, 49a720, 4ef770` | Active non-NULL handler |
| `0x86` | `ABSENT` | `7` | `0x4ed3c0` | — | `496b30, 4eeb60, 4ef770` | Active non-NULL handler |
| `0x8a` | `ABSENT` | `10` | `handler=NULL` | — | — | Special-case handler at `0x00639ca0` |
| `0x8b` | `ABSENT` | `45` | `0x4ed690` | — | `507570` | Active non-NULL handler |
| `0x8c` | `ABSENT` | `-1` | `0x4ed560` | `0x8b, 0x1, 0x8b, 0x3` | — | Active non-NULL handler |
| `0x8e` | `ABSENT` | `11` | `0x4ed830` | `0x9e, 0x3` | `496b30, 5700e0` | Active non-NULL handler |
| `0x8f` | `ABSENT` | `262` | `0x4ed730` | — | `4eeb30, 5eda60` | Active non-NULL handler |
| `0x90` | `ABSENT` | `6` | `0x4ed7d0` | — | `4eeb30, 5edb80` | Active non-NULL handler |
| `0x91` | `ABSENT` | `5` | `0x4ed800` | — | `4eeb30, 5edbf0` | Active non-NULL handler |
| `0x93` | `ABSENT` | `61` | `0x4ed970` | — | `5eec10, 5eed00` | Active non-NULL handler |
| `0x94` | `ABSENT` | `721` | `0x4ed9a0` | — | `5eedf0, 5eeee0` | Active non-NULL handler |
| `0x95` | `ABSENT` | `134` | `0x4edb60` | `0x9c` | — | Active non-NULL handler |
| `0x96` | `ABSENT` | `58` | `0x4edb90` | `0x9d` | — | Active non-NULL handler |
| `0x97` | `ABSENT` | `1` | `0x4e4030` | — | `496b30, 4bf3f0` | Same as `0x7b`: `[player+0x662c]=0x1518`, `[+0x6650]=2` |
| `0x99` | `ABSENT` | `-1` | `0x4edbc0` | `0xad` | `4eeb40, 549490, 549500, 549520` | Active non-NULL handler |
| `0x9a` | `ABSENT` | `-1` | `0x4edfd0` | — | `4eeba0, 4eeea0` | Active non-NULL handler |
| `0x9c` | `ABSENT` | `-1` | `0x4ee080` | — | `406aa0, 43c440` | Active non-NULL handler |
| `0x9e` | `ABSENT` | `721` | `0x4ee130` | `0xb1` | `496b30` | Active non-NULL handler |
| `0x9f` | `ABSENT` | `45` | `0x4ee1a0` | `0xb7` | — | Active non-NULL handler |
| `0xa0` | `ABSENT` | `449` | `0x4ee230` | — | `496b30, 51b960` | Active non-NULL handler |
| `0xa1` | `ABSENT` | `449` | `0x4ee290` | — | `496b30, 51b7f0` | Active non-NULL handler |
| `0xa2` | `ABSENT` | `41` | `0x4edcd0` | — | `405e40, 497520, 4ef720, 4f6900` | Active non-NULL handler |
| `0xa3` | `ABSENT` | `-1` | `0x4ee2f0` | — | `422000, 496b30, 4ba540, 4ef770` | Active non-NULL handler |
| `0xa5` | `ABSENT` | `-1` | `0x4ee3e0` | — | `406b30, 434d60, 51b5a0` | Active non-NULL handler |
| `0xa6` | `ABSENT` | `-1` | `0x4ed9d0` | — | `455900, 455930, 455b40, 455ba0` | **Mail** — `crates/jx2-social/src/mail.rs:17-108` `S2cMailEvent` with 0 callers; handoff to `R-12A` |
| `0xa7` | `ABSENT` | `-1` | `0x4ee420` | `0xc3` | — | Active non-NULL handler |
| `0xa8` | `ABSENT` | `5` | `0x4ee440` | `0xc4` | `4ef770` | Active non-NULL handler |
| `0xa9` | `ABSENT` | `5` | `0x4ee4b0` | `0xc5` | `4ef770` | Active non-NULL handler |
| `0xaa` | `ABSENT` | `5` | `0x4ee520` | `0xc6` | — | Active non-NULL handler |
| `0xab` | `ABSENT` | `9` | `0x4ee560` | `0xc8` | — | Active non-NULL handler |
| `0xac` | `ABSENT` | `101` | `0x4ee5a0` | `0xc9` | — | Active non-NULL handler |

---

## 3. Complete 54-Subcommand `S2C 0x62` Table

`CTongRetProcessor` (`0x005a1fb0..0x005a3172`, 16-byte member-pointer slots `[this + 0x08 + sub*0x10]`) registers all **54** sub-commands `0x01..=0x36`:

- **Typed-21 (`21`):** `crates/jx2-protocol/src/chat.rs:622-715`
- **RawParsed-5 (`5`):** already raw-parsed in `crates/jx2-social/src/guild.rs:712-772`
- **BinaryNoOp-5 (`5`):** empty no-ops verified in `z_unpacked.exe`
- **ActiveUnhandled-23 (`23`):** active handlers with no Rust decoder yet

| Sub | Handler VA | Classification | CDCs |
| :---: | :--- | :--- | :--- |
| `0x01` | `0x5a31a0` | `Typed-21` | — |
| `0x02` | `0x5a3610` | `ActiveUnhandled-23` | — |
| `0x03` | `0x5a3740` | `ActiveUnhandled-23` | — |
| `0x04` | `0x5a3960` | `BinaryNoOp-5` | — |
| `0x05` | `0x5a39a0` | `Typed-21` | — |
| `0x06` | `0x5a3d40` | `Typed-21` | — |
| `0x07` | `0x5a3df0` | `Typed-21` | — |
| `0x08` | `0x5a46c0` | `Typed-21` | `0x5f` |
| `0x09` | `0x5a3ed0` | `ActiveUnhandled-23` | — |
| `0x0a` | `0x5a4400` | `RawParsed-5` | — |
| `0x0b` | `0x5a4490` | `Typed-21` | — |
| `0x0c` | `0x5a4510` | `Typed-21` | — |
| `0x0d` | `0x5a4110` | `ActiveUnhandled-23` | — |
| `0x0e` | `0x5a45d0` | `RawParsed-5` | — |
| `0x0f` | `0x5a3fd0` | `Typed-21` | — |
| `0x10` | `0x5a41b0` | `ActiveUnhandled-23` | — |
| `0x11` | `0x5a43b0` | `Typed-21` | — |
| `0x12` | `0x5a4690` | `ActiveUnhandled-23` | — |
| `0x13` | `0x5a46b0` | `BinaryNoOp-5` | — |
| `0x14` | `0x5a4710` | `ActiveUnhandled-23` | — |
| `0x15` | `0x5a4780` | `Typed-21` | — |
| `0x16` | `0x5a4800` | `Typed-21` | — |
| `0x17` | `0x5a4880` | `ActiveUnhandled-23` | — |
| `0x18` | `0x5a48d0` | `RawParsed-5` | — |
| `0x19` | `0x5a4920` | `ActiveUnhandled-23` | — |
| `0x1a` | `0x5a4990` | `ActiveUnhandled-23` | — |
| `0x1b` | `0x5a4bf0` | `Typed-21` | — |
| `0x1c` | `0x5a4cb0` | `Typed-21` | — |
| `0x1d` | `0x5a4d50` | `ActiveUnhandled-23` | — |
| `0x1e` | `0x5a4da0` | `ActiveUnhandled-23` | — |
| `0x1f` | `0x5a4e10` | `ActiveUnhandled-23` | — |
| `0x20` | `0x5a4e40` | `ActiveUnhandled-23` | — |
| `0x21` | `0x5a4ed0` | `BinaryNoOp-5` | — |
| `0x22` | `0x5a4ef0` | `BinaryNoOp-5` | — |
| `0x23` | `0x5a3980` | `BinaryNoOp-5` | — |
| `0x24` | `0x5a4090` | `ActiveUnhandled-23` | — |
| `0x25` | `0x5a5920` | `ActiveUnhandled-23` | — |
| `0x26` | `0x5a4f10` | `ActiveUnhandled-23` | — |
| `0x27` | `0x5a5a10` | `ActiveUnhandled-23` | `0x28` |
| `0x28` | `0x5a5760` | `Typed-21` | — |
| `0x29` | `0x5a56e0` | `ActiveUnhandled-23` | — |
| `0x2a` | `0x5a55a0` | `Typed-21` | `0x62` |
| `0x2b` | `0x5a4a00` | `ActiveUnhandled-23` | — |
| `0x2c` | `0x5a4aa0` | `ActiveUnhandled-23` | — |
| `0x2d` | `0x5a4b50` | `ActiveUnhandled-23` | — |
| `0x2e` | `0x5a5090` | `Typed-21` | `0x63` |
| `0x2f` | `0x5a4f70` | `Typed-21` | — |
| `0x30` | `0x5a5530` | `RawParsed-5` | `0x66` |
| `0x31` | `0x5a54c0` | `Typed-21` | `0x67` |
| `0x32` | `0x5a5420` | `Typed-21` | — |
| `0x33` | `0x5a53d0` | `ActiveUnhandled-23` | `0x69` |
| `0x34` | `0x5a52d0` | `Typed-21` | — |
| `0x35` | `0x5a51c0` | `Typed-21` | — |
| `0x36` | `0x5a5250` | `RawParsed-5` | — |

---

## 4. Cross-Task Ownership & Handoffs

| Scope | Owning Task / Research | Notes |
| :--- | :--- | :--- |
| `S2C 0x71` / `0x74` | `TASK-05-14` (`R-01`) | IBShop page/sort-list codecs already tasked |
| `S2C 0x7a` / `0x28(8)` / `0x32(0x07)` | `TASK-05-15` (`R-03`) | BattleReportSync, `SendScript2Client`, OpenUiSync IDs |
| `S2C 0x70` rename, `0x31` field labels, opaque tails (`0x4c, 0x55, 0x80, 0x87, 0x92, 0x9b, 0x9d, 0xa4`) | `TASK-05-16` | Protocol & world seam (`jx2-protocol`, `jx2-world`) |
| `S2C 0x62` 54-subcommand parity & `0x08` `RelayListReady` `list_kind 10/11` | `TASK-05-17` | Protocol & social seam (`jx2-protocol`, `jx2-social`) |
| Remaining 58 untasked S2C opcodes (`53` absent + `5` `Unverified*`) incl. `0xa6` Mail wire codec | `TASK-05-18` | Protocol & social seam; handoff `0xa6` state/UI to `R-12A` |
| Mail state/UI consumers (`0xa6` `S2cMailEvent`) | `R-12A` | Domain state & UI parity |
| Guild/party `0x62` domain state consumers | `R-12B` | Domain state & UI parity |
| Domain consumers of newly typed S2C packets | `R-07..R-18B` | Per-domain state/UI wiring |

---

## Addendum (2026-12-17) — `S2C 0x62` Wire Layouts for `ActiveUnhandled-23` & `BinaryNoOp-5`

Disassembly of all 23 `ActiveUnhandled-23` handlers (`0x005a3610..0x005a5b20`), their callees (`0x005a5bd0..0x005a5f80`, `0x00603290..0x00603320`, `0x005a87c0`), and all 5 `BinaryNoOp-5` handlers in `z_unpacked.exe` (`SHA-256 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) establishes exact client-read wire layouts (all frames use the 6-byte `VariableU32AtOffset1` header: `+0x00 0x62`, `+0x01..+0x05 wLen`, `+0x05 sub_cmd`):

### `BinaryNoOp-5` (`0x04, 0x13, 0x21, 0x22, 0x23`)

- `0x04` (`0x005a3960`), `0x13` (`0x005a46b0`), `0x22` (`0x005a4ef0`), `0x23` (`0x005a3980`): ignore packet body and immediately `ret 4`.
- `0x21` (`0x005a4ed0`): reads `BYTE [pkt+6]` into an unused local `[ebp-0xc]` and `ret 4`.
- All 5 are losslessly represented as `S2cNewTongHandler::BinaryNoOp { sub_cmd: u8, payload: Vec<u8> }` (`total_len = 6 + payload.len()`).

### `ActiveUnhandled-23` Wire Layouts (Observed in `z_unpacked.exe`)

Shared helper sizes verified by `rep movsd`/`movsb` and struct offsets: `0x5a5ee0` copies `0x17*4 + 1 = 93` B (`tong_info: [u8; 93]`); `0x5a5d10` / `0x5a5d80` copy `0xb*4 = 44` B (`duty_entry: [u8; 44]`, `0x2c` stride in `0x03` loop at `0x5a385c`); `0x5a5bd0` copies `3*4 = 12` B (`[u32; 3]`); `0x5a5e50` / `0x5a5d60` / `0x6032c0` / `0x6032e0` copy 32-byte `char[32]` strings; `0x603290` copies `0x51*4 = 324` B; `0x603300` copies `0x39*4 = 228` B.

| Sub | Handler VA | Total Len (B) | Exact Wire Body (`+0x06..`) | CDC / Notes |
| :---: | :--- | :--- | :--- | :--- |
| `0x02` | `0x005a3610` | `101 + count*44` | `+0x06` `tong_info: [u8; 93]` (`0x5a5ee0`), `+0x63` `count: u16_le`, `+0x65` `duties: [u8; 44] * count` (`0x5a5d10`) | CDC `0x28` ×2 |
| `0x03` | `0x005a3740` | `146 + count*44` | `+0x06` `reason: u8`, `+0x07` `header_triad: [u32; 3]` (`0x5a5bd0`), `+0x13` `tong_info: [u8; 93]` (`0x5a5ee0`), `+0x70` `extra_name: char[32]` (`0x5a5e50`), `+0x90` `count: u16_le`, `+0x92` `duties: [u8; 44] * count` (`0x2c` stride) | Switches `reason` `2/3/4` |
| `0x09` | `0x005a3ed0` | `101 + count*44` | Identical to `0x02`: `+0x06` `[u8; 93]`, `+0x63` `count: u16_le`, `+0x65` `[u8; 44] * count` | CDC `0x28` |
| `0x0d` | `0x005a4110` | `42` | `+0x06` `param: u32_le`, `+0x0a` `name: char[32]` | CDC `0x60`, `0x28` |
| `0x10` | `0x005a41b0` | `51` | `+0x06` `duty_entry: [u8; 44]` (`0x5a5d80`), `+0x32` `action: u8` (switch `1..=4`) | CDC `0x60`, `0x28` |
| `0x12` | `0x005a4690` | `6` | Empty body | CDC `0x58` |
| `0x14` | `0x005a4710` | `38` | `+0x06` `name: char[32]` (`0x6032c0` & `0x5a5d60`) | — |
| `0x17` | `0x005a4880` | `38` | `+0x06` `title: char[32]` (`0x5a5e50`) | — |
| `0x19` | `0x005a4920` | `50` | `+0x06` `duty_entry: [u8; 44]` (`0x5a5d10`; `+0x26` is `duty_id` at entry `+0x20`) | — |
| `0x1a` | `0x005a4990` | `42` | `+0x06` `duty_id: u32_le`, `+0x0a` `title: char[32]` (`0x5a87c0`) | — |
| `0x1d` | `0x005a4d50` | `6` | Empty body (calls `0x5a5e80`) | — |
| `0x1e` | `0x005a4da0` | `334` | `+0x06` `param: u32_le`, `+0x0a` `data: [u8; 324]` (`0x603290`; `+0x4a` passed to `0x5a5d60`) | — |
| `0x1f` | `0x005a4e10` | `238` | `+0x06` `param: u32_le`, `+0x0a` `data: [u8; 228]` (`0x603300`) | — |
| `0x20` | `0x005a4e40` | `38` | `+0x06` `name: char[32]` (`0x6032e0`) | CDC `0x60`, `0x28` |
| `0x24` | `0x005a4090` | `6` | Empty body | CDC `0x60`, `0x28` |
| `0x25` | `0x005a5920` | `175 + count*32` | `+0x06` `param: u32_le`, `+0x0a` `text_a: char[129]`, `+0x8b` `text_b: char[32]`, `+0xab` `count: u32_le`, `+0xaf` `entries: char[32] * count` | CDC `0x59` |
| `0x26` | `0x005a4f10` | `46` | `+0x06` `param1: u32_le`, `+0x0a` `name: char[32]`, `+0x2a` `param2: u32_le` | CDC `0x5a` |
| `0x27` | `0x005a5a10` | `42` | `+0x06` `name: char[32]`, `+0x26` `param: u32_le` | CDC `0x28` |
| `0x29` | `0x005a56e0` | `70` | `+0x06` `name_a: char[32]`, `+0x26` `name_b: char[32]` | CDC `0x28` |
| `0x2b` | `0x005a4a00` | `6` | Empty body | CDC `0x60`, `0x28` |
| `0x2c` | `0x005a4aa0` | `6` | Empty body | CDC `0x60`, `0x28` |
| `0x2d` | `0x005a4b50` | `41` | `+0x06` `name: char[32]`, `+0x26` `flags: [u8; 3]` | CDC `0x65` |
| `0x33` | `0x005a53d0` | `10` | `+0x06` `param: u32_le` | CDC `0x69` |

---

## Addendum (2026-12-17) — `S2C 0xa6` Mail Wire Layout Verification (`0x004ed9d0..0x004edb58`)

Disassembly of `KProtocolProcess` handler `0x004ed9d0..0x004edb58` (jump table `0x004edb30`, `sub_cmd = BYTE [pkt+5]` in `1..=10`) and wrapper callees `0x00455900`, `0x00455b40`, `0x00455ba0` in `z_unpacked.exe` (`SHA-256 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) establishes the exact `S2C 0xa6` (`VariableU32AtOffset1`, `[0xa6, wLen:u32_le, sub_cmd:u8]`) wire layouts:

| `sub_cmd` | Jump Target -> Callee | Total Len (B) | Exact Wire Body (`+0x06..`) | Notes |
| :---: | :--- | :--- | :--- | :--- |
| `1` | `0x4edaee -> 0x455930` | `50` | `+0x06` `char[32]` recipient, `+0x26` `u32`, `+0x2a` `u32`, `+0x2e` `u32` | `SendResult` (`vtbl+0x1c`) |
| `2` | `0x4eda5a -> 0x455900` | `>= 6` | Raw buffer pointer `pkt+0x06` forwarded to `vtbl+0x20` | `MailBodyRaw` (matches `mail.rs:18`; `social-friends-mail-chat-and-emotes-parity.md` §2.1 swapped `sub 2`/`sub 5` labels) |
| `3` | `0x4eda11 -> 0x455b40` | `>= 10` | `+0x06` `u32` + `+0x0a` NUL-terminated string passed with `pkt+0x06` to `vtbl+0x2c` | `MailListRaw` |
| `5` | `0x4eda2d -> 0x455ba0` | `>= 7` | `+0x06` single NUL-terminated `std::string` (`ds:0x85f54c`) passed to `vtbl+0x40` | `NewMailAnnounce` (matches `mail.rs:20`) |
| `8` | `0x4eda76 -> 0x455f20` | `50` | `+0x06` `char[32]` item_or_sender, `+0x26` `u32`, `+0x2a` `u32`, `+0x2e` `u32` | `TakeOutAttachmentResult` (`vtbl+0x48`) |
| `10` | `0x4edab2 -> 0x4560a0` | `50` | `+0x06` `char[32]` info, `+0x26` `u32`, `+0x2a` `u32`, `+0x2e` `u32` | `DeleteMailResult` (`vtbl+0x34`) |
| `4, 6, 7, 9` (or `0` / `>10`) | `0x4edb2a` (`ret 8`) | `>= 6` | Ignored | Client no-op (C2S-only ops) |


---

## Addendum (2026-12-26) — TASK-05-16-03 Decision: `S2C 0xa4` 3-Value Layout & `CharmState` Compatibility (Option a)

- **Decision (chosen by user delegation on 2026-12-26):** **Option (a)** — type `S2cPlayerCharmSync` (`0xa4`, fixed 29 B) per §1 Claim 5's verified layout (`values: [i32; 3]` at `+0x01/+0x05/+0x09`, `reserved: [u8; 8]` at `+0x0d..+0x14` skipped by `0x0053d2d0`, `charm: i32` at `+0x15`, `tail_value: i32` at `+0x19`), **superseding** `character-progression-systems-parity.md` §1/§1.1's 5-category layout.
- **Binary confirmation (observed in `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`, SHA-256 `83ba1862…`):**
  - `0x0053d313` loops `0..3` over the 3 values via `0x53cf60` (`idx >= 3` rejected at `0x0053d5c0`); `0x0053d3e4` exports only 3 slots.
  - `+0x0d..+0x14` (8 bytes) is skipped by `0x0053d2d0` and is therefore wire padding (`reserved`), never charm categories.
  - `+0x15` (`charm` field) is clamped by `0x0053d060` to `0..=0x05f5_e0ff` (`99_999_999`) before being stored/read as `KPlayerCharm` total charm (`entity.charm`).
  - `+0x19` (`tail_value`) is clamped by `0x0053d120` to `0..=9_999` (`rank`).
- **Compatibility shim & `TASK-11-10-02` reconciliation:**
  - `categories() -> [u32; 5]` is **retained** so `CharmState { categories: [u32; 5], total, rank }`, `WorldState::local_charm_state()`, `TASK-11-10-03`, and `TASK-15-41-02` remain source-compatible, but returns `[clamped(values[0]), clamped(values[1]), clamped(values[2]), 0, 0]` — indices `3..5` are **always `0`** (never populated from `reserved`).
  - `WorldState` handler `on_player_charm_sync` **keeps** `world.set_local_charm_state(...)` and `entity.charm = state.total as i32` (clamped `0..=99_999_999`) from `TASK-11-10-02`. It does **NOT** call `set_local_reborn_attr_tails` (superseded by `TASK-11-10-02`), nor write raw `p.charm` to `entity.charm`.
  - STOP-condition override authorized for `crates/jx2-protocol/tests/character_progression_codecs_tests.rs` and `crates/jx2-world/tests/character_progression_sync_tests.rs` (plus `network_sync_tests.rs`), which are updated to assert `values` and `[0, 0]` tail categories.
- **Impact / review note if future issues arise:** Downstream UI (`TASK-15-41-02` `DetailView_txtPoint` formatting `c[0]/c[1]/c[2]/c[3]/c[4]`) will display `.../0/0` for the last two slots — accurate to the binary's 3-value `KPlayerCharm` model. If `TASK-15-41-02` or another UI later wants to drop the 2 trailing zero columns and shrink `CharmState`/`categories()` to `[u32; 3]`, that is a separate deliberate UI/API cleanup (`Option (b)` deferred to avoid churning completed `TASK-11-10` code and downstream task docs in this slice).