# Evidence: GameServer S2C Burst Demuxing, 141-Opcode Table, SyncEnd Handshake & Keepalive

- **Binary / Artifacts:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - `ServerFiles/enter_world.pcap` — 65,979 bytes — SHA-256 `B6B330A9E912EC5E0C1276003908BEB9A04793B39CDDE3E76331E5F7197A9E7D`
  - `SO2GameSvrD_unpacked.bin`
- **Date:** 2026-12-07
- **Confidence:** `observed` (x86 disassembly of `z_unpacked.exe` & `SO2GameSvrD_unpacked.bin`, live packet capture replay on `ServerFiles/enter_world.pcap`, Rust workspace source inspection)
- **Reproduce:**
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x00622df0 --stop-address=0x00622e70 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x0040eae0 --stop-address=0x0040eb70 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x004e28e0 --stop-address=0x004e3050 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
- **Used by:** [TASK-22-01](../tasks/FEAT-22/Task-22-01.md), [TASK-22-02](../tasks/FEAT-22/Task-22-02.md), [TASK-22-03A](../tasks/FEAT-22/Task-22-03A.md), [TASK-22-03B](../tasks/FEAT-22/Task-22-03B.md), [TASK-22-04A](../tasks/FEAT-22/Task-22-04A.md), [TASK-22-04B](../tasks/FEAT-22/Task-22-04B.md)

---

## 1. Multi-Packet S2C Burst Demuxing (`z_unpacked.exe`)

- `SO2GameSvrD` concatenates 1..N S2C packets back-to-back inside each plaintext `Standard4` TCP frame payload (no inner compression, encryption, or sub-frame header).
- **`KNetConnectAgent::Breathe` (`VA 0x00622df3..0x00622e6c`):**
  1. Calls `m_pClient->GetPackFromServer(&uSize)` (`vtable+0x20` at `0x00622dfe..0x00622e01`), receiving `(pBuffer, uSize)`.
  2. Sets `pCur = pBuffer`, `pEnd = pBuffer + uSize` (`0x00622e11..0x00622e14`) and loops `while (pCur < pEnd)` (`0x00622e20..0x00622e4e`).
  3. Special-cases `opcode == 0x3c` (`0x00622e22 -> call 0x622c10; break`) and `opcode == 0x8a` (`0x00622e26 -> call 0x639ca0; break`).
  4. Otherwise invokes `g_pCoreShell->ProcessNetMsg(pCur, &nConsumed)` (`0x0040eae0` at `0x00622e2e..0x00622e39`) and advances `pCur += nConsumed` (`0x00622e3b`).
- **`KCoreShell::ProcessNetMsg` (`VA 0x0040eae0..0x0040eb69`):**
  - Rejects `opcode <= 0x1f || opcode >= 0xad` (`0x0040eaf5..0x0040eb03`). Valid S2C opcode range is strictly `0x20..=0xac` (141 opcodes).
  - Looks up `i32 sz = *(i32*)(0x008f758c + opcode * 4)` (`0x0040eb0b..0x0040eb32`):
    - If `sz > 0`: `*pLengthOut = sz` (fixed size).
    - If `sz == -1`: `*pLengthOut = *(u32*)(pCur + 1) + 1` (`0x0040eb38`: `mov ecx, [eax+0x1]; add ecx, 1`). Every variable-length S2C opcode uses `u32` at `+0x01` (`total_len = wLength + 1`).
  - Dispatches `(pCur, *pLengthOut)` to `KProtocolProcess::ProcessNetMsg` (`VA 0x004e1fa0`).
- **Rust defect (`crates/jx2-screens/src/host.rs:7524,7538`, `crates/jx2-app/src/game_session.rs:2891`):**
  - `ScreenHost::tick` feeds raw multi-packet TCP frames directly to `GameSession::feed_network_frame` -> `ProtocolDispatcher::decode_s2c` -> `validate_s2c_frame` -> `validate_exact_packet_frame`, which rejects any frame where `raw.len() > expected` with `ProtocolError::LengthMismatch`. As a result, Frame #1 (`6,464` B) and every multi-packet frame are dropped in their entirety.
  - `feed_network_frame` (`game_session.rs:2898-2904`) swallows decode errors silently (`Err(_) => return false`), and `host.rs:7524,7538` discards the bool via `let _ = ...`.

---

## 2. Authoritative 141-Entry S2C Size Table (`0x20..=0xac`)

Table at `z_unpacked.exe` `VA 0x008f760c..0x008f783f` (`141` `i32` entries, index `opcode - 0x20`):

```rust
pub const G_N_S2C_PROTOCOL_SIZE: [i32; 141] = [
    9, 1, 14, 273, -1, 17, -1, 23, -1, 9, 9, 21, -1, 6, -1, 6,       // 0x20..=0x2f
    7, -1, 6, 10, -1, 10, 10, 10, 9, -1, -1, 7, 23, -1, -1, -1,     // 0x30..=0x3f
    25, 2, 3, 21, 9, 6, 5, 2, 5, 3591, 7, 10, 6, 7, 6, 15,          // 0x40..=0x4f
    9, -1, 6, 11, 9, 25, 1, 21, 77, 37, -1, -1, 45, 135, -1, 7,     // 0x50..=0x5f
    5, -1, -1, -1, -1, 78, 135, -1, 2, 5, 5, 11, 78, 9, 14, -1,     // 0x60..=0x6f
    13, -1, 9, 9, -1, 5, 4, -1, 1, 96, -1, 1, -1, 9, 21, -1,        // 0x70..=0x7f
    -1, 11, 41, -1, -1, 7, 7, 65, 13, 9, 10, 45, -1, 13, 11, 262,   // 0x80..=0x8f
    6, 5, 1028, 61, 721, 134, 58, 1, -1, -1, -1, -1, -1, 41, 721, 45, // 0x90..=0x9f
    449, 449, 41, -1, 29, -1, -1, -1, 5, 5, 5, 9, 101,              // 0xa0..=0xac
];
```

### 2.1 Eight Mismatched Sizes in `crates/jx2-protocol/src/opcode.rs`

| Opcode | `z_unpacked.exe` VA | Actual Size | Handler VA | Rust `S2cOpcode` | Rust `length_spec()` | Seen in `enter_world.pcap` |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `0x41` | `0x008f7690` | `Fixed(2)` | `0x004eb3c0` | `PlayerFactionSync` | `Fixed(6)` | No |
| `0x60` | `0x008f770c` | `Fixed(5)` (`s2c_syncframe`) | `0x004eb830` (`0x004e2056`) | `NpcWalkSync` | `Fixed(14)` | **Yes (244x — byte 0 of every 55ms tick)** |
| `0x61` | `0x008f7710` | `VariableU32AtOffset1` (`-1`) | `0x004eb8b0` | `NpcRunSync` | `Fixed(14)` | No |
| `0x63` | `0x008f7718` | `VariableU32AtOffset1` (`-1`) | `0x004eba00` | `NpcStandSync` | `Fixed(10)` | No |
| `0x64` | `0x008f771c` | `VariableU32AtOffset1` (`-1`) | `0x004eb710` | `NpcAttackSync` | `Fixed(18)` | No |
| `0x66` | `0x008f7724` | `Fixed(135)` | `0x004ecf30` | `NpcHurtSync` | `Fixed(10)` | No |
| `0x68` | `0x008f772c` | `Fixed(2)` | `0x004ed030` | `NpcSitSync` | `Fixed(10)` | No |
| `0x69` | `0x008f7730` | `Fixed(5)` | `0x004ebc70` | `NpcRideSync` | `Fixed(10)` | **Yes (2x in login burst #1)** |

### 2.2 Out-of-Range & Missing Opcodes

- **Out-of-range in Rust:** `S2cOpcode::PingResponse = 0xe6` (`Fixed(5)` at `opcode.rs:612,771`) is outside `0x20..=0xac` and rejected by `z_unpacked.exe` (`0x0040eafe`). Actual server ping response is `S2C 0x20` (`SyncTime`, 9 bytes).
- **69 missing opcodes in `0x20..=0xac`** (bold = observed live in `enter_world.pcap`, including Frame #1):
  `0x30(7)`, `0x3c(23)`, **`0x3e(-1)`**, `0x3f(-1)`, `0x49(3591)`, **`0x4c(6)`**, `0x4e(6)`, **`0x4f(15)`**, `0x52(6)`, `0x53(11)`, `0x54(9)`, `0x56(1)`, `0x57(21)`, `0x58(77)`, `0x5a(-1)`, `0x5c(45)`, `0x5d(135)`, `0x5e(-1)`, `0x5f(7)`, `0x6a(5)`, `0x6b(11)`, `0x6f(-1)`, `0x76(4)`, `0x77(-1)`, **`0x78(1)`**, `0x79(96)`, `0x7b(1)`, `0x7d(9)`, **`0x7f(-1)`**, **`0x80(-1)`**, `0x83(-1)`, `0x84(-1)`, `0x85(7)`, `0x86(7)`, **`0x87(65)`**, `0x8a(10)`, `0x8b(45)`, `0x8c(-1)`, **`0x8d(13)`**, `0x8e(11)`, `0x8f(262)`, `0x90(6)`, `0x91(5)`, **`0x92(1028)`**, `0x93(61)`, `0x94(721)`, `0x95(134)`, `0x96(58)`, `0x97(1)`, `0x99(-1)`, `0x9a(-1)`, **`0x9b(-1)`**, `0x9c(-1)`, **`0x9d(41)`**, `0x9e(721)`, `0x9f(45)`, `0xa0(449)`, `0xa1(449)`, `0xa2(41)`, `0xa3(-1)`, **`0xa4(29)`**, `0xa5(-1)`, `0xa6(-1)`, `0xa7(-1)`, `0xa8(5)`, `0xa9(5)`, `0xaa(5)`, `0xab(9)`, `0xac(101)`.

---

## 3. `S2C 0x23` (`S2cPlayerNormalSync`) Header Byte Defect

- `z_unpacked.exe` (`VA 0x004e2a90..0x004e3050`) decodes `S2C 0x23` as a fixed 273-byte packet and has **0 instructions reading `+0x01` or `+0x02`**.
- Live `enter_world.pcap` `S2C 0x23` begins with `+0x00 = 0x23`, `+0x01..+0x03 = 8b 74` (`u16 LE = 29835`), `+0x03 = 0x0000b52e` (`player_id`), `+0x35..+0x3d = (37813, 90639)` (MPS), `+0xac = "testabc"`.
- `crates/jx2-protocol/src/player.rs:323-330` reads `w_len = reader.read_u16_le()?` and errors with `ProtocolError::LengthMismatch { expected: 272, actual: 29835 }`, rejecting 100% of live `0x23` packets.

---

## 4. `S2C 0x21` -> `C2S 0x22` `SyncEnd` Handshake & 3s `C2S 0x20` Keepalive

| Side | VA / Location | Observed Behavior |
| :--- | :--- | :--- |
| Client `S2C 0x21` | `z_unpacked.exe` `0x004e2980..0x004e29d4` | On receiving 1-byte `0x21` (`s2c_syncend`), immediately sends 1-byte **`C2S 0x22` (`[0x22]`)** via `m_pClient->SendPackToServer` (`vtable+0x1c`), then initializes local ping state. |
| Client `C2S 0x20` | `z_unpacked.exe` `0x0048a038..0x0048a056` -> `0x00489a30..0x00489a9b` | In `KPlayer::Active`, when `now_ms - m_dwLastPingTime > 3000` (`0xbb8`), sends 5-byte **`C2S 0x20`** (`[0x20, u32 now_ms]`). |
| Client `S2C 0x20` | `z_unpacked.exe` `0x004e28e0..0x004e293d` -> `0x00489aa0` | Reads `*(u32*)(pMsg + 1)` from 9-byte `S2C 0x20` (`[0x20, u32 tick_ms, 0u32]`), computes RTT = `now_ms - echoed_tick`. |
| Server `NetStatus` | `SO2GameSvrD_unpacked.bin` `0x135b098` (`0x486a82`) | State `0` (`0x486fb2`): processes 97B `C2S 0x21`, sends initial sync burst + 1B `S2C 0x21` (`0x487104`), transitions to `NetStatus = 2` (`PlayerSyncEnd`, `0x487172`). |
| Server `NetStatus=2` | `SO2GameSvrD_unpacked.bin` `0x486c18` -> `0x4880b4` | Strictly requires `pMsg[0] == 0x22` (`0x4880d6`). Until `C2S 0x22` arrives: transitions never advance to `NetStatus = 3`, `AddPlayerToWorld` (`0x6745d6`) is never called, all gameplay C2S packets are dropped, and `KickTimeoutPlayers` (`0x4540c2`) kicks the client (`Login Timeout leave game!`). |
| Server `NetStatus=3` | `SO2GameSvrD_unpacked.bin` `0x486a9a` -> `0x487eb6` | Handles 5B `C2S 0x20`, updates `LastPingTime` (`KickTimeoutPlayers` disconnects if silent), echoes 9B `S2C 0x20`, routes gameplay C2S to `0x674fc0`. |

- **Rust gap:** `G_N_PROTOCOL_SIZE` (`opcode.rs:37-39`) records `0x20 => 5` and `0x22 => 1`, but `C2sOpcode` starts at `0x23`; neither `C2S 0x22` nor `C2S 0x20` is ever sent; `jx2-net/src/heartbeat.rs:29` defines bogus `JX2_PONG_OPCODE_RESPONSE = 0xe6`; `GameTransportEvent::Disconnected` (`host.rs:7547-7551`) only resets `guild_ui.initial_sync_sent` with no logging or UI feedback; `GameTransportEvent::Connected { first_sync_world }` (`game_transport.rs:26`) implies a single packet rather than a multi-packet initial frame.

---

## 5. Live Capture Demux Proof (`ServerFiles/enter_world.pcap`)

Applying `G_N_S2C_PROTOCOL_SIZE` (`0x008f760c`) sequentially consumes **100.0% of bytes with zero remainder across all 222+ S2C TCP frames**:
- **S2C Frame #1 (`6,464` B, 41 packets):** `0x22(14B)`, `0x23(273B)`, `12x 0x32(6B)`, `2x 0x4f(15B)`, `7x 0x31(97B)`, `0x34(65B)`, `0x5b(41B)`, `2x 0x69(5B)`, `3x 0x50(9B)`, `0x87(65B)`, `5x 0x92(1028B)`, `2x 0x33(10B)`, `0x34(13B)`, `0x32(6B)`, `0x50(9B)`.
- **S2C Frame #2 (`1` B, 1 packet):** `0x21(1B)` (`s2c_syncend`).
- **C2S Reply (`1` B):** `[0x22]` (`c2s_syncend`).
- **S2C Frame #3 (`626` B, 55 packets):** `0x32`, `0x4c(6B)`, `4x 0x4d`, `0x33`, `0x50`, `0x34`, `2x 0x9b(9B)`, `0x80(7B)`, `0x28`, `0x51(8B)`, `0x9d(41B)`, `0x78(1B)`, `0x60(5B)`, `0xa4(29B)`, `0x25(17B)`, etc.
- **Steady-state 55ms tick frames (`31` B, 3 packets):** `0x60(5B) + 0x25(17B) + 0x50(9B)`.


---

## Addendum (2026-12-07) — `enter_world.pcap` Exact Frame Fixtures & `0x3c`/`0x8a` Split Contract

### 1. `ServerFiles/enter_world.pcap` Metadata & GameServer S2C Stream
- **File:** `ServerFiles/enter_world.pcap` (`65,979` B, SHA-256 `b6b330a9e912ec5e0c1276003908beb9a04793b39cdde3e76331e5f7197a9e7d`).
- **PCAP Header:** Little-endian v2.4 (`d4 c3 b2 a1`), linktype `276` (`DLT_LINUX_SLL2`, 20-byte header, big-endian EtherType `0x0800` at `[0..2]`).
- **GameServer Stream (`192.168.45.130:6666 -> 192.168.45.1:61454`):** `19,540` B reassembled S2C (SHA-256 `150977a2adc316cbf710a2ae4e709d632f1b593cd1e6f575f3a40919f4844950`), consisting of 1 initial handshake frame (`u16 LE total_len = 44`) followed by **246 `Standard4` frames** (`u32 LE total_len`, payload = `total_len - 4` bytes). Parsing all 246 frames with `g_nProtocolSize` consumes `19,540 / 19,540` B (`1,129` total subpackets, `0` remainder).
- **Corrections to earlier notes:**
  - There is no single 169-packet frame; Frame #1 has **41** subpackets, Frame #2 has **1** subpacket, and Frame #3 has **55** subpackets.
  - Opcode `0x5e` never appears in `enter_world.pcap`. The **`7` `ItemSync` packets are opcode `0x31`** (`S2cOpcode::ItemSync`, 97 B each, `wLength=0x60`) inside **Frame #1** alongside `SyncWorld (0x22)` and `PlayerNormalSync (0x23)`.

| Fixture | Payload Len | Wire Len (`Standard4`) | Payload SHA-256 | Subpackets | Key Contents |
| :--- | ---: | ---: | :--- | ---: | :--- |
| `enter_world_frame1.bin` | `6,464` B | `6,468` B | `d0f3d023fe9acfb2a9f854222ccaffafc0441884ef433f25e1d497dbbba3e50b` | **41** | `SyncWorld (0x22, 14B)`, `PlayerNormalSync (0x23, 273B)`, `7x ItemSync (0x31, 97B)`, `13x 0x32`, `2x 0x4f`, `2x 0x34`, `1x 0x5b`, `2x 0x69(5B)`, `4x 0x50`, `1x 0x87(65B)`, `5x 0x92(1028B)`, `2x 0x33` |
| `enter_world_frame2.bin` | `1` B | `5` B | `bb7208bc9b5d7c04f1236a82a0093a5e33f40423d5ba8d4266f7092c3ba43b62` | **1** | `SyncEnd (0x21)` (`[0x21]`) |
| `enter_world_frame3.bin` | `626` B | `630` B | `289cf91c6471bc266ffdc7121d8d12dea8c07a9e919ab2741fc66ec5e14877de` | **55** | Post-`SyncEnd` burst (`3x 0x32`, `0x4c`, `4x 0x4d`, `0x33`, `30x 0x50`, `4x 0x34`, `2x 0x9b`, `0x80`, `3x 0x28`, `0x51`, `0x9d`, `0x78`, `0x60(5B)`, `0xa4`, `0x25`) |

#### Reproducible Fixture Extraction Command (stdlib-only Python)
```powershell
C:\msys64\ucrt64\bin\python.exe -c "
import os, struct
data = open(r'ServerFiles\enter_world.pcap', 'rb').read()
off, segs = 24, []
while off + 16 <= len(data):
    _, _, incl, _ = struct.unpack_from('<IIII', data, off); pkt = data[off+16:off+16+incl]; off += 16 + incl
    if struct.unpack_from('>H', pkt, 0)[0] != 0x0800 or pkt[29] != 6: continue
    ihl, tot = (pkt[20] & 0xf) * 4, struct.unpack_from('>H', pkt, 22)[0]
    tcp = pkt[20+ihl:20+tot]; sp, _, seq = struct.unpack_from('>HHI', tcp, 0); pl = tcp[(tcp[12]>>4)*4:]
    if sp == 6666 and pl: segs.append((seq, pl))
base, buf = min(s for s, _ in segs), bytearray()
for seq, pl in segs:
    r = (seq - base) & 0xffffffff; buf.extend(b'\x00' * max(0, r + len(pl) - len(buf))); buf[r:r+len(pl)] = pl
pos, frames = struct.unpack_from('<H', buf, 0)[0], []
while pos + 4 <= len(buf): n = struct.unpack_from('<I', buf, pos)[0]; frames.append(bytes(buf[pos+4:pos+n])); pos += n
os.makedirs(r'crates\jx2-protocol\tests\fixtures', exist_ok=True)
for i in (1, 2, 3): open(fr'crates\jx2-protocol\tests\fixtures\enter_world_frame{i}.bin', 'wb').write(frames[i-1])
"
```

### 2. `0x3c` / `0x8a` Burst Splitter Contract (`z_unpacked.exe VA 0x00622e22` / `0x00622e26`)
- When `split_s2c_tcp_frame` encounters opcode `0x3c` (table size `23`) or `0x8a` (table size `10`):
  - If `offset + len <= frame.len()`: push `&frame[offset..offset + len]`, advance `offset += len`, and `break` cleanly (`error: None`, `unconsumed_offset: offset`).
  - Otherwise: set `error: Some(ProtocolError::UnexpectedEof { needed: len, available: frame.len() - offset })` and `break`.

## Addendum (2026-12-16) — R-18A `rainbow.dll` Mode==0 & IdentifyMode==1 Verification & `C2S 0x49` AntiPlug Layout

See [`startup-auth-cipher-and-network-resilience.md`](startup-auth-cipher-and-network-resilience.md) for full binary/PAK/source anchors.

- **`Mode != 0` rejection is legacy parity:** `rainbow.dll` (`156,264` B, SHA-256 `48243611ccf4605ce10d2d63224b6763a029eaac4b2b6460869f1d237e7f69b7`) rejects `Mode != 0` across all 3 handshake paths: `CSocketClient::WaitForCipher` (`0x100035bc`, `"Server send cliper mode error!"`), `KG_SocketConnector::ConnectSecurity` `ACCOUNT_BEGIN` (`0x1000b178`, `"pACCOUNT_BEGIN->Mode == 0"`), and `EASYCRYPT_ACCOUNT_BEGIN` (`0x1000b358`, `"pEASYCRYPT_ACCOUNT_BEGIN->Mode == 0"`). Rust `crates/jx2-net/src/handshake.rs:126-132, 167-173` must keep rejecting `Mode != 0` (`TASK-04-07-01` adds only a comment).
- **`IdentifyMode = 1` hardcoded in legacy:** `CSocketClient::WaitForCipher` (`rainbow.dll:0x100037ee`) hardcodes `IdentifyMode = 1` (`0x1000a779`: client-to-server `IdentifyCode` generator `0x10009280`, `verify = NULL`), matching Rust `bishop_session.rs:570` / `game_transport.rs:256` `writer.enable_identify_only(keys.send_key)`.
- **`C2S 0x49` AntiPlug layout:** `z_unpacked.exe` `0x0050bba0..0x0050bbf6` emits an `8`-byte `VariableU16AtOffset1` packet: `[0]=0x49`, `[1..3]=7u16 LE` (`wLength=7`), `[3]=1-byte align pad`, `[4..8]=u32 LE ((param0 << 20) + (answer_1_to_8 << 16) + param2)` with `answer in 1..=8`. Wired as `C2sGamePlugAnti` in `TASK-04-07-02` and `KUiAntiPlug` (`\ui\第三版\f反外挂.ini` `0x5a8f1093`) in `TASK-15-48-03`.
- **GameServer keepalive vs timeout:** `GameServerTransport` sends `SyncTime` `0x20` every 3s (`host.rs:11861-11880`, matching §4) but has no pong/idle timeout; legacy `z_unpacked.exe` has no auto-reconnect/backoff loop (shows a disconnect modal and returns to Login). `TASK-15-48-04` adds receive-idle timeout + `KUiConnectInfo` disconnect modal.
- **Used by:** [R-18A](../tasks/RESEARCH/R-18A.md), [TASK-04-07-01](../tasks/FEAT-04/Task-04-07-01.md), [TASK-04-07-02](../tasks/FEAT-04/Task-04-07-02.md), [TASK-15-48-03](../tasks/FEAT-15/Task-15-48-03.md), [TASK-15-48-04](../tasks/FEAT-15/Task-15-48-04.md).
