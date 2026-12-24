# Evidence: Startup/Video Screens, Auth Security (2FA/AntiPlug), Cipher Modes & Network Resilience (R-18A)

- **Status:** Observed + Derived
- **Created:** 2026-12-16
- **Research Task:** [R-18A](../tasks/RESEARCH/R-18A.md)
- **Owned Unknown:** `U-GAP-8` (Auth/Cipher slice) — **RESOLVED; `U-GAP-8` 100% CLOSED** (Lua slice closed by `R-17`, Auth/Cipher slice closed here)
- **Binaries / Assets analyzed:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` B — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - `D:\Games\Volam\Client-2021-Offline-Original\rainbow.dll` — `156,264` B — SHA-256 `48243611ccf4605ce10d2d63224b6763a029eaac4b2b6460869f1d237e7f69b7`
  - Shipped PAK & loose assets:
    - `\ui\第三版\logo.ini` (`0x10858ae1`, `update_c.pak` `1,310` B / `shiina.pak` `1,570` B / `ui.pak` `1,570` B)
    - `\ui\第三版\载入中.ini` (`0xf1a61d4b`, `update_c.pak` `4,710` B / `shiina.pak` `4,677` B / `ui.pak` `4,677` B)
    - `\ui\第三版\动态密码.ini` (`0xedfa442b`, `ui.pak` `1,803` B)
    - `\ui\第三版\f反外挂.ini` (`0x5a8f1093`, `ui.pak` `3,553` B)
    - `settings\connectings.ini` (`325` B)
  - Absent from 2021 client & PAKs (`0` hits): `KLVideo.dll`, `SRD\ogsldr.dll`, `video\`, `\video\logo.avi` (`0x70627e4c`), `\video\open.avi` (`0xf771d607`)
- **Confidence:** observed for legacy handler VAs, packet byte layouts, `rainbow.dll` Mode/IdentifyMode/DNS import proof, PAK hash/size/absence scans, and Rust source audit; derived for client-side UI transition behavior and task decomposition.
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x00622E26 --stop-address=0x00639D00 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`S2C 0x8a` -> `0x00639CA0`, `KUiInputDynamicPassword` Confirm/ReSend/Cancel)
  - `objdump -d -M intel --start-address=0x0050BBA0 --stop-address=0x0050BC00 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`C2S 0x49` AntiPlug builder)
  - `objdump -d -M intel --start-address=0x0070B280 --stop-address=0x0070B340 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`KUiAntiPlug` confirm)
  - `objdump -d -M intel --start-address=0x0074B680 --stop-address=0x0074B6E0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`KUiPlayVideo` / `KLVideo.dll`)
  - `objdump -d -M intel --start-address=0x10003580 --stop-address=0x10003840 D:\Games\Volam\Client-2021-Offline-Original\rainbow.dll` (`CSocketClient::WaitForCipher`)
  - `objdump -d -M intel --start-address=0x1000B140 --stop-address=0x1000B3C0 D:\Games\Volam\Client-2021-Offline-Original\rainbow.dll` (`ConnectSecurity` `ACCOUNT_BEGIN` / `EASYCRYPT_ACCOUNT_BEGIN`)
  - `objdump -p D:\Games\Volam\Client-2021-Offline-Original\rainbow.dll` (`WS2_32.dll` ordinal imports `11` `inet_addr`, `52` `gethostbyname`)
- **Used by:** [R-18A](../tasks/RESEARCH/R-18A.md), [TASK-04-07-01](../tasks/FEAT-04/Task-04-07-01.md), [TASK-04-07-02](../tasks/FEAT-04/Task-04-07-02.md), [TASK-15-48-01](../tasks/FEAT-15/Task-15-48-01.md), [TASK-15-48-02](../tasks/FEAT-15/Task-15-48-02.md), [TASK-15-48-03](../tasks/FEAT-15/Task-15-48-03.md), [TASK-15-48-04](../tasks/FEAT-15/Task-15-48-04.md)

## Claim-by-Claim Verdict Summary

| # | Claim | Verdict | Key Evidence |
| :---: | :--- | :--- | :--- |
| 1 | `KUiLogo`, `KUiPlayVideo`, `KUiLoading` absent; `main.rs` boots directly to Login | **Partially Confirmed** | Confirmed absent in `crates/` (`0` hits). Refinement: legacy PAK mode boots to `KUiSelServer` (`0x2a89_b2eb`) + `KUiLoginBackGround` (`0x46ef_3b3b`), not `KUiLogin` (`host.rs:3013-3014`). Legacy `z_unpacked.exe` has `KUiLogo` (`\ui\第三版\logo.ini` `0x10858ae1`), `KUiLoading` (`\ui\第三版\载入中.ini` `0xf1a61d4b`), `KUiInit` (`\ui\第三版\开始.ini`), and `KUiPlayVideo` (`KLVideo.dll` at `0x74b6b3`). Counter-evidence: `KLVideo.dll`, `video\`, `\video\logo.avi` (`0x70627e4c`), and `\video\open.avi` (`0xf771d607`) have `0` hits in the 2021 shipped client & PAKs, so legacy 2021 skips video playback automatically. |
| 2 | No Bishop Dynamic Password / Matrix Card / SRD 2FA, no `KUiInputDynamicPassword`, no AntiPlug (`C2S 0x49`) | **Partially Confirmed** (2FA/AntiPlug confirmed; **SRD refuted as 2FA**; `U-GAP-8` wire contracts resolved) | Confirmed absent in Rust (`bishop.rs`, `bishop_session.rs`, `dispatcher.rs`). Bishop 2FA (`KUiInputDynamicPassword`, `\ui\第三版\动态密码.ini` `0xedfa442b`): triggered by **`S2C 0x8a`** (`0x622e26 -> 0x639ca0`, exact `10` B: `[0]=0x8a`, `[1]=show_last_error`, `[2]=try_times_left`, `[7..10]=series` copied up to 8 B); `Confirm` (`0x639400..0x639457`) sends **`C2S 0x5e`** (`33` B `0x21`: `[0x5e, sprintf("%s%s", series, input)[0..32]]`); `ReSend` (`0x6394a0..0x6394b4`) sends **`C2S 0x5d`** (`1` B `[0x5d]`); `Cancel` (`0x639768..0x6397a2`) returns to Login. **SRD refuted as 2FA:** `SRD\ogsldr.dll` (`0x658302`, `CreateLseClient`, `LocalResourceCheck`, `CRCcode`) is Kingsoft's anti-cheat/local-resource CRC checker, NOT 2FA, and is absent from the 2021 client; hiding `*_SRD` widgets in `login.rs:1035-1049` is correct. AntiPlug (`KUiAntiPlug`, `\ui\第三版\f反外挂.ini` `0x5a8f1093`): `8` radio choices (`Select1..Select8`) + confirm (`0x70b2f0 -> OperationRequest2(0x22, idx+1, 0)`); **`C2S 0x49`** (`0x0050bba0..0x0050bbf6`) is an `8`-byte `VariableU16AtOffset1` packet: `[0]=0x49`, `[1..3]=7u16 LE` (`wLength=7`), `[3]=1-byte align pad`, `[4..8]=u32 LE ((param0 << 20) + (answer_1_to_8 << 16) + param2)` with `answer in 1..=8`. |
| 3 | `handshake.rs:126-132,167-173` rejects `Mode != 0` despite `Mode1..3` in `crypto.rs` | **Refuted as Legacy Parity Defect** | `rainbow.dll` itself rejects `Mode != 0` across all 3 handshake paths: `CSocketClient::WaitForCipher` (`0x100035bc`, `"Server send cliper mode error!"`), `KG_SocketConnector::ConnectSecurity` `ACCOUNT_BEGIN` (`0x1000b178`, `"pACCOUNT_BEGIN->Mode == 0"`), `EASYCRYPT_ACCOUNT_BEGIN` (`0x1000b358`, `"pEASYCRYPT_ACCOUNT_BEGIN->Mode == 0"`). Rust's rejection is 100% legacy-faithful; no code change required. |
| 4 | Heartbeat `TimedOut` leaks reader/writer tasks (`session.rs:385-389`) | **Confirmed** (plus bonus `Drop` refcount bug) | Heartbeat task breaks without signalling `shutdown_tx` or `SessionState::Closed`; AND `Drop for NetworkSession` (`session.rs:462-468`) checks `Arc::strong_count(&self.state) <= 2` while live reader/writer tasks hold refcount `3..4`, leaking tasks even on drop. Note `NetworkSession` currently has `0` production callers outside `jx2-net` tests. |
| 5 | No Bishop heartbeat or Bishop/GameServer auto-reconnect/backoff | **Partially Confirmed** | Confirmed in Rust: `BishopSession` has no keepalive; `GameServerTransport` sends `SyncTime` `0x20` every 3s (`host.rs:11861-11880`) but has no pong/idle timeout detection, and `on_game_transport_disconnected` (`host.rs:3322-3335`) only resets world + logs chat. Legacy `z_unpacked.exe` (`KLogin` / `KUiConnectInfo`) also has **no auto-reconnect/backoff loop** — it cleanly shows a disconnect modal and returns to Login. |
| 6 | `enable_identify_only` hardcoded (`bishop_session.rs:570`) | **Partially Confirmed** | Confirmed hardcoded in both `bishop_session.rs:570` and `game_transport.rs:256`; however legacy `rainbow.dll:0x100037ee` **also hardcodes `IdentifyMode = 1`** (`0x1000a779`: client-to-server `IdentifyCode` generator `0x10009280`, `verify = NULL`) on `CSocketClient::WaitForCipher`. Thus `IdentifyOnly` is exact 2021 repack parity; making it a configurable default (not an unchangeable hardcode) is clean engineering. |
| 7 | `install_root.rs:236-273` lacks DNS hostname support in `connectings.ini` | **Confirmed** | Legacy `rainbow.dll` imports `WS2_32.dll` ordinal 52 (`gethostbyname`, `6` xrefs `0x100087a4..0x10015ee8`) alongside ordinal 11 (`inet_addr`). Rust `install_root.rs:236-273, 496-497, 584`, `RealmEntry.addr` (`SocketAddr`), `BishopSession`, and `NetworkSession::connect` reject all DNS hostnames (`0` uses of `ToSocketAddrs` in `crates/`). |

## 1. Startup, Logo, Loading & Video Screens

- **Legacy classes in `z_unpacked.exe`:**
  - `KUiLogo` -> `\ui\第三版\logo.ini` (`0x10858ae1`; `update_c.pak` `1,310` B / `shiina.pak` `1,570` B / `ui.pak` `1,570` B).
  - `KUiLoading` -> `\ui\第三版\载入中.ini` (`0xf1a61d4b`; `update_c.pak` `4,710` B / `shiina.pak` `4,677` B / `ui.pak` `4,677` B); widgets include `_TipTxtCount` / `_TipTxt%d` tips + progress.
  - `KUiInit` -> `\ui\第三版\开始.ini`.
  - `KUiPlayVideo` loads `KLVideo.dll` at `0x74b6b3`.
- **Video playback absent in 2021 shipped client:** `KLVideo.dll`, `video\`, `\video\logo.avi` (`0x70627e4c`), and `\video\open.avi` (`0xf771d607`) have `0` hits in the 2021 client directory and all shipped PAKs. Legacy 2021 therefore skips video playback automatically.
- **Rust state:**
  - `crates/` has `0` hits for `KUiLogo`, `KUiPlayVideo`, and `KUiLoading`.
  - Legacy PAK boot opens `LEGACY_LOGIN_BG_HASH` (`KUiLoginBackGround`, `0x46ef_3b3b`) and `LEGACY_REALM_SELECT_HASH` (`KUiSelServer`, `0x2a89_b2eb`) directly (`host.rs:3013-3014`), not `KUiLogin` (`0x7676fac8`).
  - `crates/jx2-screens/src/main.rs` boots directly into Login via `ScreenHost::with_login_catalog*` (`main.rs:205-309`).
- **Parity action:** load PAK-backed `KUiLogo` (`0x10858ae1`) as a brief skippable boot splash (key/click or timeout -> `KUiSelServer`) and `KUiLoading` (`0xf1a61d4b`) during world-entry / map-change transitions (dismiss on `SyncEnd` / map load); skip video automatically when `KLVideo.dll` / `video\*.avi` are absent.

## 2. Bishop Dynamic Password 2FA, SRD Clarification & AntiPlug

### 2.1 Bishop Dynamic Password (`KUiInputDynamicPassword`)

- **Screen / layout:** `KUiInputDynamicPassword` loads `\ui\第三版\动态密码.ini` (`0xedfa442b`, `ui.pak` `1,803` B); widgets: `Description`, `Series`, `TryTimes`, `Input`, `LastError`, `Confirm`, `ReSend`, `Cancel`.
- **Server trigger `S2C 0x8a`** (`z_unpacked.exe` `0x622e26 -> 0x639ca0`, exact length `10` bytes):
  - `[0] = 0x8a` (opcode)
  - `[1] = show_last_error`
  - `[2] = try_times_left`
  - `[3..7]` padding
  - `[7..10] = series` copied up to `8` B
- **Client responses:**
  - `Confirm` (`0x639400..0x639457`): sends **`C2S 0x5e`** — `33` bytes (`0x21`): `[0x5e, sprintf("%s%s", series, input)[0..32]]`.
  - `ReSend` (`0x6394a0..0x6394b4`): sends **`C2S 0x5d`** — `1` byte: `[0x5d]`.
  - `Cancel` (`0x639768..0x6397a2`): returns to Login.
- **Rust state:** absent in `crates/jx2-protocol/src/bishop.rs`, `crates/jx2-protocol/src/dispatcher.rs`, and `crates/jx2-screens/src/bishop_session.rs` (`0` constants/codecs/handlers).

### 2.2 SRD Refuted as 2FA

- `SRD\ogsldr.dll` (`0x658302`: `CreateLseClient`, `LocalResourceCheck`, `CRCcode`) is Kingsoft's anti-cheat / local-resource CRC checker — NOT a 2FA mechanism — and has `0` hits in the 2021 shipped client & PAKs.
- Hiding `*_SRD` widgets (`Main_SRD`, `Remember_SRD`, `MiniKeyboard_SRD`, `btnUpdateDetector`, `btnDetectSecurityRisk`, `droplistDetectionFrequency*`) in `login.rs:1035-1049` is correct and must remain hidden.

### 2.3 AntiPlug (`KUiAntiPlug`)

- **Screen / layout:** `KUiAntiPlug` loads `\ui\第三版\f反外挂.ini` (`0x5a8f1093`, `ui.pak` `3,553` B); widgets: `Title`, `Question`, `ClewTxt`, `Picture`, `Select1..Select8`, `Qure`.
- **Interaction:** `8` radio choices (`Select1..Select8`) + confirm (`0x70b2f0 -> OperationRequest2(0x22, idx+1, 0)`).
- **Wire packet `C2S 0x49`** (`z_unpacked.exe` `0x0050bba0..0x0050bbf6`), `8`-byte `VariableU16AtOffset1`:
  - `[0] = 0x49`
  - `[1..3] = 7u16 LE` (`wLength = 7`)
  - `[3] = 1-byte align pad` (`0`)
  - `[4..8] = u32 LE ((param0 << 20) + (answer_1_to_8 << 16) + param2)` with `answer in 1..=8`.
- **Rust state:** `C2sOpcode::GamePlugAnti = 0x49` exists (`opcode.rs:194`, `VariableU16AtOffset1` `:304`), but `dispatcher.rs` has no typed decode/encode arm (`ClientPacket::RawUnknown`).

## 3. `rainbow.dll` Handshake Mode, IdentifyMode & DNS Resolution

- **Binary:** `D:\Games\Volam\Client-2021-Offline-Original\rainbow.dll` — `156,264` B — SHA-256 `48243611ccf4605ce10d2d63224b6763a029eaac4b2b6460869f1d237e7f69b7`.
- **`Mode != 0` rejected on all 3 handshake paths:**
  1. `CSocketClient::WaitForCipher` (`0x100035bc`) -> error string `"Server send cliper mode error!"`.
  2. `KG_SocketConnector::ConnectSecurity` `ACCOUNT_BEGIN` (`0x1000b178`) -> `"pACCOUNT_BEGIN->Mode == 0"`.
  3. `KG_SocketConnector::ConnectSecurity` `EASYCRYPT_ACCOUNT_BEGIN` (`0x1000b358`) -> `"pEASYCRYPT_ACCOUNT_BEGIN->Mode == 0"`.
  - Rust `crates/jx2-net/src/handshake.rs:126-132, 167-173` rejects `mode != CIPHER_MODE_STREAM` (`0`) — 100% legacy-faithful. Do NOT relax.
- **`IdentifyMode = 1` hardcoded in legacy:** `CSocketClient::WaitForCipher` (`0x100037ee`) hardcodes `IdentifyMode = 1` (`0x1000a779`: client-to-server `IdentifyCode` generator `0x10009280`, `verify = NULL`).
  - Rust `bishop_session.rs:570` and `game_transport.rs:256` call `writer.enable_identify_only(keys.send_key)` — exact 2021 repack parity; exposing it via an explicit `SessionSecurityMode` defaulting to `IdentifyOnly` is clean engineering.
- **DNS hostname support:** `rainbow.dll` imports `WS2_32.dll` ordinal 52 (`gethostbyname`, `6` xrefs `0x100087a4..0x10015ee8`) alongside ordinal 11 (`inet_addr`). `settings\connectings.ini` is `325` B.
  - Rust `install_root.rs:236-273` parses only `SocketAddr` or `IpAddr`; `:496-497` and `:584` (`BISHOP_ADDR` env) likewise require `SocketAddr`; `RealmEntry.addr` (`bishop_session.rs:28`) is `SocketAddr`; `NetworkSession::connect` takes `SocketAddr`. `0` uses of `ToSocketAddrs` exist in `crates/`.

## 4. Rust Network Resilience Audit

### 4.1 `NetworkSession` Heartbeat `TimedOut` Leak (`crates/jx2-net/src/session.rs:385-389`)

- Heartbeat loop matches `HeartbeatStatus::TimedOut => { let _ = heartbeat_event_tx.send(SessionEvent::HeartbeatStatus(status)).await; break; }`.
- It does NOT store `SessionState::Closed` and does NOT broadcast `shutdown_tx`; reader and writer tasks remain parked on their sockets/channels forever (leaking tasks + socket halves).

### 4.2 `Drop for NetworkSession` Refcount Bug (`session.rs:462-468`)

- `impl Drop for NetworkSession` checks `if Arc::strong_count(&self.state) <= 2 { self.disconnect(); }`.
- `state` is cloned into the reader task (`reader_state`), writer task (`writer_state`), and heartbeat task (`heartbeat_state`), plus `NetworkSession` itself — so live tasks hold `strong_count` at `3..4` while the handle exists and `3` after dropping the last handle. The condition `<= 2` is never true, so even dropping the last `NetworkSession` handle never sends `shutdown_tx` and leaks all 3 background tasks.
- `NetworkSession` currently has `0` production callers outside `jx2-net` tests (not yet wired into `jx2-screens`).

### 4.3 GameServer Keepalive, Timeout & Disconnect UX

- `GameServerTransport` (`crates/jx2-screens/src/game_transport.rs`) reads frames in a `select!` loop and emits `GameTransportEvent::Disconnected { attempt_id, reason }` on EOF/write/channel failure, but has no receive-idle / pong timeout.
- `ScreenHost::tick` sends `ClientPacket::SyncTime { client_tick }` (`C2S 0x20`) every `KEEPALIVE_INTERVAL_MS` (`3s`) after `sync_end_received` (`host.rs:11861-11880`), matching `gameserver-s2c-demux-and-handshake.md` §4.
- `on_game_transport_disconnected` (`host.rs:3322-3335`) only calls `reset_world_on_disconnect` and pushes a system chat message; it does not show a `KUiConnectInfo` modal or return cleanly to Login.
- Legacy `z_unpacked.exe` (`KLogin` / `KUiConnectInfo`) has **no auto-reconnect/backoff loop** — it shows a disconnect modal and returns to Login upon dismiss.

### 4.4 Bishop Keepalive

- `BishopSession` (`crates/jx2-screens/src/bishop_session.rs`) has no keepalive; legacy `rainbow.dll`/`z_unpacked.exe` defines none for the Bishop link beyond request/response timeouts.

## 5. Overlap Boundary Table

| Area | Owner Task / Slice | Disposition |
| :--- | :--- | :--- |
| `NetworkSession` heartbeat/Drop leaks & `connect_host` DNS | `TASK-04-07-01` (`FEAT-04`) | In scope |
| Bishop 2FA (`0x8a`/`0x5d`/`0x5e`) & AntiPlug (`C2S 0x49`) codecs | `TASK-04-07-02` (`FEAT-04`) | In scope |
| DNS `ServerEndpoint` & `SessionSecurityMode` (`TASK-15-48-01`), `KUiLogo`/`KUiLoading` (`TASK-15-48-02`), `KUiInputDynamicPassword` & `KUiAntiPlug` (`TASK-15-48-03`), GameServer timeout + disconnect modal (`TASK-15-48-04`) | `TASK-15-48-01..04` (`FEAT-15`) | In scope |
| `handshake.rs` `Mode != 0` rejection | Legacy parity (no task) | Keep as-is (`TASK-04-07-01` adds only a comment) |
| `*_SRD` hidden widgets in `login.rs:1035-1049` | Legacy parity (no task) | Keep hidden |
| `ConnectInfoStage::AccountAction`, realm paging, mini-keyboard | `TASK-15-33` (`R-04`) | Excluded |
| GameServer `S2C 0x49` | `TASK-05-18` (`R-06A`) | Excluded (distinct from `C2S 0x49`) |
| GameServer `S2C 0x55` | `TASK-05-16` (`R-06A`) | Excluded |
| `UiConfig.ini` / `config.ini` persistence, VFS precedence, IME, packaging | `R-18B` | Excluded |

## 6. Used By / Output Tasks

- [R-18A](../tasks/RESEARCH/R-18A.md) — research record (`U-GAP-8` Auth/Cipher slice resolved; `U-GAP-8` 100% closed across `R-17` + `R-18A`).
- [TASK-04-07-01](../tasks/FEAT-04/Task-04-07-01.md) — `jx2-net` heartbeat/Drop task cleanup, `NetworkSession::connect_host` DNS connect, and `handshake.rs` `Mode != 0` parity comment.
- [TASK-04-07-02](../tasks/FEAT-04/Task-04-07-02.md) — `jx2-protocol` Bishop 2FA (`0x8a`/`0x5d`/`0x5e`) & AntiPlug (`C2S 0x49`) protocol codecs.
- [TASK-15-48-01](../tasks/FEAT-15/Task-15-48-01.md) — DNS endpoints (`connectings.ini`) and `SessionSecurityMode`.
- [TASK-15-48-02](../tasks/FEAT-15/Task-15-48-02.md) — `KUiLogo` boot splash and `KUiLoading` world-entry overlay.
- [TASK-15-48-03](../tasks/FEAT-15/Task-15-48-03.md) — Bishop 2FA (`KUiInputDynamicPassword`) and AntiPlug (`KUiAntiPlug`).
- [TASK-15-48-04](../tasks/FEAT-15/Task-15-48-04.md) — GameServer receive-idle timeout and disconnect resilience.
