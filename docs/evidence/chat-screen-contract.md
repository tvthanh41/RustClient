# Evidence: Chat panel contract (`KUiChatCentre`, `KUiMsgCentrePad`, `KUiPlayerBar`)

- **Binary (client):** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Binary (server):** `C:\Users\Thanh\AppData\Local\Temp\SO2GameSvrD_unpacked_noshdr.bin` — 26,586,944 bytes — SHA-256 `11132859a08870661330ead8325612e62b48166527b70eb1243a2a3ded688648`
- **Supporting DLLs inspected (RE Rules 1–2):**
  - `D:\Games\Volam\Client-2021-Offline-Original\Shiina.dll` — 2,185,728 bytes — SHA-256 `4ed822383bcaf499f9daa996e7a16720d8702374e8665488179670d4e3365d92`
  - `D:\Games\Volam\Client-2021-Offline-Original\represent3.dll` — 1,379,840 bytes — SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`
  - `D:\Games\Volam\Client-2021-Offline-Original\Engine.dll` — 227,840 bytes — SHA-256 `696d9051906fee0ca36f336be31e12902f10afcfba7cddc6a752f44e0395a3de`
- **Supporting script reference:** `D:\Games\Volam\Jx2_2017_Research\scratch\update_c_autoexec.lua` — 19,483 bytes — SHA-256 `187cffa4e698ba1a7d44f7faddf10d97218d53eb5eb552c516db78751bfa2a57`
- **Date:** 2026-11-29
- **Confidence:** **Observed** for all x86/x86-64 instructions, VAs, RTTI/COL/vtable mappings, `g_nProtocolSize` entries, wire offsets, built-in channel-type string tables, IMM32 imports, `update_c_autoexec.lua` bindings, and Rust workspace anchors. **Derived** for the FEAT-15 / FEAT-17 Rust ownership split, read-only projection boundary, deterministic Rust Enter/IME arbitration contract, redaction-safe synthetic wire fixtures, and downstream implementation slices. **Unobserved** items are explicitly gated as `U-1` through `U-7`.
- **Reproduce:** Run the PowerShell verification commands in [Section 8](#8-reproduction-commands) from the workspace root.
- **Used by:** [TASK-15-16](../tasks/FEAT-15/Task-15-16.md)

---

## 1. Pre-Flight Rust Anchor Audit (Observed)

| Anchor | Location | Observed State & Binary Comparison |
| --- | --- | --- |
| `S2cPlayerShowChat` (`0x28`) | `crates/jx2-protocol/src/social.rs:22` *(note: file is `social.rs`, not `packets/social.rs`)*; `crates/jx2-protocol/src/dispatcher.rs:427-429` | Decoded to `ServerPacket::PlayerShowChat`, **zero consumers** in `jx2-world`, `jx2-app`, or `jx2-screens`. **Binary mismatch:** `z_unpacked.exe` (`0x004e5390`, registered at `0x004e186f`) handles `msg_type` `0..=8` (`0..=4` NPC `Say`/`Talk` dialog, `5` no-op, `6` music, `7` sound, `8` `CoreDataChanged(0x8d)` UI script trigger) and **drops `msg_type > 8`** (`cmp 8; ja 0x4e5452` at `0x004e53a9`), even though `SO2GameSvrD` `0x00652256` (`SendSystemInfo`) emits `msg_type = 9`. Multichannel chat does **not** arrive on `S2C 0x28`. |
| `C2sOpcode::DynChannelMsg` (`0x4b`) | `crates/jx2-protocol/src/opcode.rs:80,193,288,395,475` | Enum variant and size table only; **no codec** in `social.rs` or `dispatcher.rs`. **Framing nuance:** `opcode.rs:288` declares `VariableU16AtOffset1 { min_size: 3, max_size: 512 }`, whereas `SO2GameSvrD` `CheckProtocolSize` (`0x0067b892`) reads `u16` at `+0x01` **and** `KChannelProtocol::OnMessage` (`0x0087ee82..0x0087ee8e`) validates `u32` at `+0x01` + `1 == nSize` (upper two bytes must be `0x0000`; `OnSay` at `0x0087f71c` requires `min_size = 11`, while its `m_fnOnMessages` `sub_cmd` index — `2` vs `3` — is gated on **U-2**; observed client `z_unpacked.exe 0x00674faf` sends DynChannel Say via `C2S 0x71 sub 0x0a` with `[+0x06] = 0x02`). |
| `C2sOpcode::NewTongHandler` (`0x48`) | `crates/jx2-protocol/src/opcode.rs:77,190,279,392,472` | Enum variant and size table only; **no Tong chat codec**. **Framing mismatch:** `opcode.rs:279` declares `VariableU16AtOffset1 { min_size: 3, max_size: 512 }`, whereas `z_unpacked.exe 0x0055a111` writes `u32 wLength` at `+0x01` (`msg_len + 0x0b`, upper 16 bits `0x0000`; min `12 B` for `sub 0x12`, validated by `SO2GameSvrD` `CTongProcess::c2sSendChatMsg` at `0x00832bee..0x00832c2a`). |
| **Missing:** `C2S 0x71` (`c2s_extendchat`) | `crates/jx2-protocol/src/opcode.rs:118` (`-1, // 0x71`), absent from `C2sOpcode` and `dispatcher.rs` | Primary client-to-server opcode for standard channel chat (`sub 0x08`), whisper (`sub 0x07`), channel subscribe (`sub 0x02`), channel cost/toggle (`sub 0x06`), and dynamic channel say (`sub 0x0a`). Intercepted in `SO2GameSvrD` at `0x004874d6` **before** `CheckProtocolSize` (`0x0048691b`). |
| **Missing:** `S2C 0x3d` (`S2C_ChatChannel`) | Absent from `crates/jx2-protocol/src/opcode.rs` and `dispatcher.rs` | Primary server-to-client chat opcode (`g_nProtocolSize[0x3d] = -1` at `0x008f7680`, handler `0x005e57f0`, `SO2GameSvrD` `P_ProcessChatChannel` `0x0065b5d4` and local broadcast `0x00487c89`): delivers `NotifyChannelID` (`sub 3`), whisper (`sub 7`), channel message (`sub 8`), delivery receipt (`sub 11`), and offline-forward status (`sub 12`). |
| **Unverified:** `S2C 0x67` (`Unverified0x67`) | `crates/jx2-protocol/src/opcode.rs:577,693` | Confirmed as **DynChannel S2C** (`g_nProtocolSize[0x67] = -1` at `0x008f7728`, handler `0x004ecf60` -> `0x005e67a0`; `SO2GameSvrD` `0x0087f0cc`, `0x0087f196`, `0x0087f9..`): open (`sub 0`), close (`sub 1`), no-op (`sub 2`), say (`sub 3`). |
| **Defect:** `S2C 0x62` (`NpcJumpSync`) | `crates/jx2-protocol/src/opcode.rs:569,686` (`Fixed(14)`) | **Misnamed and mis-sized.** `z_unpacked.exe` has `g_nProtocolSize[0x62] = -1` (`0x008f7714`) and registers `0x004eb910` (`0x004e1ba2`) -> `0x00481770` -> `0x00481be0` (`KTongHandler`), whose sub-command `0x1c` (`0x005a4cb0`) delivers Tong chat (`channel_id = 0x2710`). |
| `S2cOpcode::TaskProgressText` (`0x51`) | `crates/jx2-protocol/src/opcode.rs:565,675,768,840`; `dispatcher.rs` (no arm -> `RawUnknown`) | Framing-only (`VariableU32AtOffset1`, `min_size = 7`); typed decoding is owned by FEAT-16 (`TASK-16-04`, per `quest-log-screen-contract.md` Addendum #4). Client handler `0x004eb470` -> `0x004bfa00` expands `msg_id` via `0x00457b40` into `CoreDataChanged(0x28)` -> `SystemMessageArrival`; deferred out of Slice 2 and tracked in **U-7**. |
| `InputEvent::{ImeCommit, ImePreedit}` | `crates/jx2-app/src/input.rs:74-76,327-339` | `InputPipeline::handle_window_event` emits both `InputEvent::ImeCommit(String)` and `InputEvent::ImePreedit(String, Option<(usize, usize)>)`. |
| **Drop:** `ImePreedit` in `jx2-ui` | `crates/jx2-ui/src/event/mod.rs:105-106` | `UiEvent::from_input_with_modifiers` maps `ImeCommit(text)` to `Some(UiEvent::TextInput(text))` and **unconditionally drops `InputEvent::ImePreedit(_, _) => None`**. |
| `EditInteraction::handle_key` (`Enter`) | `crates/jx2-ui/src/widgets/edit.rs:750-759` | Emits `UiAction::TextCommitted { widget, text }` on `KeyCode::Enter \| KeyCode::NumpadEnter` without IME composition checks, without blurring, and without clearing text. |
| `DawnUiShell` & `ScreenHost` seams | `crates/jx2-ui/src/shell/mod.rs:318-322,536-725`; `crates/jx2-screens/src/host.rs:458-896,1355-1373`; `crates/jx2-screens/src/game_transport.rs:66-101` | `DawnUiShell::has_focused_edit()` and `has_modal()` gate shortcuts and `Escape`; `ScreenHost::poll_sessions` pumps `feed_network_frame` and flushes `drain_outbound_packets()` when `game_transport.is_connected()`. |

---

## 2. Legacy UI Class Roles & Existing Separation of Owners (Observed)

Disassembly of `z_unpacked.exe` proves that Kingsoft's client already separates **social friend management**, **delivered chat history / channel registry**, and **text editing / send submission** into distinct classes:

| Class | RTTI VA | COL VA | Vtable VA | Singleton / Key Fields | Observed Role |
| --- | --- | --- | --- | --- | --- |
| **`KUiChatCentre`** | `0x008fd074` | `0x008a8ef0` | `0x0088f7dc` | `WndProc` `0x00689bc0`; ctor/dtor refs `0x00686f1a`, `0x00687940` | **Friends / Enemies / Blacklist panel** (`Open([[friend]])`, bound to `F6` in `update_c_autoexec.lua`). Loads `BtnFriend`, `BtnEnemy`, `BtnReject`, `UnitBtnBrother`, `UnitBtnEnemy`, `MemberList`, `FriendScroll`, `BtnCheckInvisible`, `SendBtn` (`0x00683c63..0x00683fc0`). **Not** the chat history or chat input bar; initiates whispers into `KUiPlayerBar` via `SendBtn`. |
| **`KUiMsgCentrePad`** | `0x008fcb84` | `0x008a863c` | `0x0088db3c` | `m_pSelf` `0x00bafa2c`; channel table `0x00bafa34` (stride `0x289c`); channel count `0x00bafa30`; `WndProc` `0x0066b150`; `Breathe` `0x00666380` | **Authoritative UI owner of delivered chat history, channel registry, tab filters, and per-channel rate-limit queue.** Loads `"%s\%s"` with `0x0088da98` (`消息集合面板_右.ini`) / `0x0088daac` (`消息集合面板_左.ini`) (`0x006678c1..0x006678ef`). Manages `ChatRoom`, `MSNRoom`, `ChatTab`, `ChatTabType_%d`, `ChannelType_%d`, `Channels`, `SendMsgInterval` (`+0x3138`), `SendMsgNum` (`+0x313c`), `SystemMessageArrival` (`0x0066a710`), and `CheckChannelSend` (`0x0066a8f0`). |
| **`KUiPlayerBar`** | `0x008fce28` | `0x008a8a9c` | `0x0088e86c` | `m_pSelf` `0x00bb54e8`; `m_InputEdit` at `+0x2aa4`; 8-slot input recall ring at `+0x414a` (stride `0x200`, index `+0x4149`); `WndProc` `0x006780b0` | **Authoritative UI owner of text editing, channel switcher (`BtnPinDao`), and send submission.** Handles `InputEdit` (`0x00677af7`), `BtnSendMessage` (`0x0067799e`), `InputNameMsg` / `Focus([[commandline]])` (`0x00675880`), `OnSend` (`0x00676f30`), `SendChannelMessage` (`0x00674f50`), and whisper send (`0x006750b0`). |
| **`KClientCallback`** | `0x008fb650` | — | `0x00889718` | Global `ds:0x00a65a08` (set at `0x0040ae12`) | Protocol-to-UI bridge: `[+0x00] 0x006360a0` `CoreDataChanged` (`0x28` -> `0x006319c2` -> `SystemMessageArrival`), `[+0x04] 0x00630730` `ChannelMessageArrival`, `[+0x08] 0x006308f0` `MSNMessageArrival`, `[+0x0c] 0x0062e660` `NotifyChannelID`. |
| **`KWndEdit`** | `0x008fbac0` | `0x008ab948` | `0x00897114` | `WndProc` `0x00713fe0`; `OnKeyDown` `0x00713ab0`; `SetText` `0x00712e00`; `GetText` `0x00712ec0` | Single/multi-line edit widget handling `WM_KEYDOWN` (`0x100`), `WM_CHAR` (`0x102`), and `WM_IME_CHAR` (`0x286` at `0x007140e5`). Emits `WND_N_EDIT_SPECIAL_KEY_DOWN` (`0x62e`) to parent on `VK_RETURN` (`0x00713dff`), `VK_ESCAPE`, `VK_TAB` (`0x00713dda`). |

---

## 3. Authoritative Receive & Send Ownership with FEAT-17 (Derived)

To enforce a single source of truth and keep text editing strictly separate from delivered chat history:

| Responsibility | Authoritative Owner | Crate / Seam | Rules & Invariants |
| --- | --- | --- | --- |
| **Delivered history & channel registry (Receive owner)** | **FEAT-17** (`ChatStore` hosted inside `GameSession`) | `crates/jx2-social` (types & store) + `crates/jx2-app` (`GameSession::feed_network_frame`, `GameSession::chat_view(&self)`) | Sole writer to subscribed channel metadata (`channel_id -> ChannelEntry`), delivered channel messages, delivered whispers, delivery receipts, and system notices. Exposes an immutable `ChatPanelView` snapshot to FEAT-15. Cleared/reset on role/world session reset. |
| **Outbound validation, throttling & packet queueing (Send owner)** | **FEAT-17** (`ChatStore` + `GameSession`) | `crates/jx2-social` + `crates/jx2-app` (`GameSession::request_chat_send(&mut self, req) -> Result<(), ChatSendError>`) | Validates active target channel subscription (`channel_id != 0xffffffff` for channel sends), message byte limits (Tong `<= 64 B`, standard/whisper `u8` length `<= 255 B`, dyn channel `u16`), per-channel cooldown (`SendMsgInterval`), and encodes a typed `ClientPacket` into `GameSession::outbound_packets`. **Never** injects a fake delivered message into `ChatStore` on send. |
| **Text editing, focus, IME preedit, recall ring & draft retry (UI owner)** | **FEAT-15** (`ChatPanelController` + `EditInteraction`) | `crates/jx2-ui` (`UiEvent::ImePreedit`, `EditInteraction`) + `crates/jx2-screens` (`ScreenHost`, `crates/jx2-screens/src/host/chat.rs`) | Sole owner of the active edit buffer, IME preedit string/cursor, focused state, 8-slot input recall buffer (matching `KUiPlayerBar+0x414a`), active chat tab/channel selector UI index, scroll offset, and transient local send-failure status banner. Reads delivered history exclusively via `world.session.chat_view()`. |
| **Transport framing & connection gate** | **FEAT-15** (`ScreenHost` + `GameServerTransport`) | `crates/jx2-screens/src/host.rs:1355-1373`, `game_transport.rs:66-101` | Pumps inbound `GameTransportEvent::Frame` into `GameSession::feed_network_frame` and drains `GameSession::drain_outbound_packets()` into `GameServerTransport::send_frame`. Checks `game_transport.is_connected()` **before** clearing the chat draft so disconnected sends fail deterministically and retain the user's text. |

### Proposed Read-Only Projection & Send Intent Seam (`FEAT-17 <-> FEAT-15`)

```rust
/// Authoritative FEAT-17 -> FEAT-15 read-only snapshot of subscribed channels and delivered history.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatPanelView {
    pub channels: Vec<ChatChannelInfo>,
    pub messages: Vec<DeliveredChatMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatChannelInfo {
    pub channel_id: u32,
    pub kind: ChatChannelKind,
    pub name: String,
    pub cost: u8,
    pub flag: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChatChannelKind {
    Team,       // ChannelType[0] "Tổ" (Relay-assigned u32)
    Faction,    // ChannelType[1] "Faction#" (Relay-assigned u32)
    Tong,       // ChannelType[2] "Bang hội" (fixed 0x2710)
    Nearby,     // ChannelType[3] "Cận" (Relay-assigned u32, SO2GameSvrD local intercept)
    Gm,         // ChannelType[4] "GM" (fixed 0)
    TongUnion,  // ChannelType[5] "TongUnion#" (Relay-assigned u32)
    Dynamic,    // S2C 0x67 / C2S 0x71 sub 0x0a / C2S 0x4b (u16 ID, cost = 0xf0)
    Other,      // Other Relay-assigned channels (World/City/etc., U-1/U-3)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatMessageSource {
    Channel { channel_id: u32, sender: String, succeeded: bool },
    Whisper { source: String, sender: String, status: u8 },
    System,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveredChatMessage {
    pub seq: u64,
    pub source: ChatMessageSource,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatSendRequest {
    Channel { channel_id: u32, text: String },
    Whisper { target: String, text: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatSendError {
    Disconnected,
    EmptyMessage,
    ChannelNotSubscribed,
    MessageTooLong { max_bytes: usize },
    RateLimited { retry_after_ms: u32 },
    SelfWhisper,
    InvalidTarget,
}
```

---

## 4. Exact Channel IDs, Wire Formats, and Redaction-Safe Fixtures

### 4.1 Channel IDs & Built-In Type Table (Observed)

`KUiMsgCentrePad::IsChannelType(idx, type_id)` (`z_unpacked.exe` `0x006670b0..0x006670f5`) indexes a 256-byte-stride string table pointed to by `*(0x008f709c) = 0x0099bda8` for `type_id in 0..=5`:

| `type_id` | Table VA (`z_unpacked.exe`) | Raw TCVN3 / ASCII | Meaning | Wire `channel_id` | Transport Path |
| --- | --- | --- | --- | --- | --- |
| `0` | `0x0099bda8` | `"Tæ"` (`54 e6`, *Tổ*) | Team / Party | Runtime `u32` via `S2C 0x3d sub 3` (**U-3**) | `C2S 0x71 sub 8` -> `S3Relay` -> `S2C 0x3d sub 8` |
| `1` | `0x0099bea8` | `"Faction#"` | Faction (*Môn phái*) | Runtime `u32` via `S2C 0x3d sub 3` (**U-3**) | `C2S 0x71 sub 8` -> `S3Relay` -> `S2C 0x3d sub 8` |
| `2` | `0x0099bfa8` | `"Bang héi"` (*Bang hội*) | Tong / Guild | **Fixed `0x00002710` (`10000`)** (`0x005a5acb`, `0x00674fc6`) | `C2S 0x48 sub 0x12` (`0x0055a0e0`) <-> `S2C 0x62 sub 0x1c` (`0x005a4cb0`) |
| `3` | `0x0099c0a8` | `"CËn"` (`43 cb 6e`, *Cận*) | Nearby / Local | Runtime `u32` via `S2C 0x3d sub 3`, registered in `SO2GameSvrD` `0x01f5ba00` (max 3 entries, `0x00466098`) | `C2S 0x71 sub 8` -> locally broadcast as `S2C 0x3d sub 8` by `SO2GameSvrD` `0x00487b46..0x00487d00` |
| `4` | `0x0099c1a8` | `"GM"` | GM / Admin | **Fixed `0x00000000` (`0`)** (`SO2GameSvrD` `0x004877c2`) | `C2S 0x71 sub 8` (`channel_id = 0`) -> `SO2GameSvrD` `0x0048791f` (`0x007f3d8c` if `?gm`) |
| `5` | `0x0099c2a8` | `"TongUnion#"` | Tong Union | Runtime `u32` via `S2C 0x3d sub 3` (**U-3**) | `C2S 0x71 sub 8` -> `S3Relay` -> `S2C 0x3d sub 8` |
| — | `0x006751bc`, `0x005e59cc` | `MSNRoom` | Whisper (1-on-1) | **Sentinel `0xffffffff` (`-1`)** | `C2S 0x71 sub 7` (`0x006751b2`) <-> `S2C 0x3d sub 7` (`0x005e590f`) & `sub 11` (`0x005e59cc`) |
| — | `0x005e686d`, `0x00674f79` | Dynamic channel (`cost = 0xf0`) | User / Activity DynChannel | Runtime **`u16`** via `S2C 0x67 sub 0` | `C2S 0x71 sub 0x0a` (`0x00674f9d`) & `C2S 0x4b` (`0x0066a434`) <-> `S2C 0x67 sub 0/1/3` (`0x005e67a0`) |
| — | `0x004eb49f`, `0x00630766` | System notice | System / Server notice | None (routed to `SystemMessageArrival` `0x0066a710`) | `S2C 0x3d sub 8` with `sender[0] == 0 && channel_id != 0x2710` & `S2C 0x3d sub 12`; or `S2C 0x51` -> `0x004bfa00` -> `CoreDataChanged(0x28)` (deferred to FEAT-16 / **U-7**) |

**Cost tiers (`cost` byte at `C2S 0x71[+0x0f]`):** `0` = free (`SO2GameSvrD` `0x0067c99d`); `1..=4` = server cost table `g_SubWorldSet + 0x126f90 + cost * 16` (`0x0067c9b7..0x0067ca50`); `0xf0` = dynamic channel tag (`z_unpacked.exe` `0x005e686d`, `0x00674f79`).

### 4.2 Server-to-Client (S2C) Chat Wire Formats (Observed)

All variable-length S2C packets below use `VariableU32AtOffset1` (`u32 wLength` at `+0x01`, `total_len = wLength + 1`, verified in `z_unpacked.exe` `0x0040eb38`). All multi-byte integers are Little-Endian; strings are TCVN3.

| Opcode & Sub | Framing (`z_unpacked.exe`) | Server Emitter (`SO2GameSvrD`) | Client Handler (`z_unpacked.exe`) | Exact Wire Layout |
| --- | --- | --- | --- | --- |
| **`0x3d` sub `3`** (`NotifyChannelID`) | `g_nProtocolSize[0x3d] = -1` (`0x008f7680`), min `44 B` | `P_ProcessChatChannel` (`0x0065b584`, `0x0065b5d4` sets `[+0x00]=0x3d`) | `0x005e58ba..0x005e590a` -> `KClientCallback::NotifyChannelID` (`0x0062e660`) | `+0x00: u8 = 0x3d`<br>`+0x01: u32 wLength`<br>`+0x05: u8 = 0x03`<br>`+0x06: char[32] channel_name`<br>`+0x26: u32 channel_id`<br>`+0x2a: u8 cost`<br>`+0x2b: u8 flag` |
| **`0x3d` sub `7`** (`MSNMessageArrival`) | `VariableU32AtOffset1`, min `43 B` | `P_ProcessChatChannel` (`0x0065b584`) | `0x005e590f..0x005e5959` -> `KClientCallback::MSNMessageArrival` (`0x006308f0`) | `+0x00: u8 = 0x3d`<br>`+0x01: u32 wLength`<br>`+0x05: u8 = 0x07`<br>`+0x06: u32 reserved` (`0xffffffff`)<br>`+0x0a: char[32] sender_name`<br>`+0x2a: u8 msg_len`<br>`+0x2b: u8[msg_len] msg_bytes` |
| **`0x3d` sub `8`** (`ChannelMessageArrival`) | `VariableU32AtOffset1`, min `47 B` | `P_ProcessChatChannel` (`0x0065b584`); local broadcast `0x00487c85..0x00487d00` | `0x005e595e..0x005e59a9` -> `KClientCallback::ChannelMessageArrival` (`0x00630730`) | `+0x00: u8 = 0x3d`<br>`+0x01: u32 wLength` (`msg_len + 0x2e`)<br>`+0x05: u8 = 0x08`<br>`+0x06: u32 reserved` (`0xffffffff`)<br>`+0x0a: char[32] sender_name`<br>`+0x2a: u32 channel_id`<br>`+0x2e: u8 msg_len`<br>`+0x2f: u8[msg_len] msg_bytes` |
| **`0x3d` sub `11`** (Send receipt / echo) | `VariableU32AtOffset1`, min `16 B` | `P_ProcessChatChannel` (`0x0065b584`) | `0x005e59ae..0x005e5aef` | `+0x00: u8 = 0x3d`, `+0x01: u32 wLength`, `+0x05: u8 = 0x0b`, `+0x06..+0x09: u32`, `+0x0a: u8 status`, `+0x0b: u32 channel_id`:<br>- If `channel_id == 0xffffffff` (whisper): `+0x0f: char[32] target`, `+0x2f: u8 msg_len`, `+0x30: u8[msg_len]`; maps `status` (`2->1`, `0->0`, else `2`) -> `MSNMessageArrival`.<br>- Else (channel): `+0x0f: u8 msg_len`, `+0x10: u8[msg_len]`; `bSucc = (status != 1)` -> `ChannelMessageArrival`. |
| **`0x3d` sub `12`** (Offline-forward status) | `VariableU32AtOffset1`, min `9 B` | `P_ProcessChatChannel` (`0x0065b584`) | `0x005e5af3..0x005e5bd0` -> `CoreDataChanged(0x28)` | `+0x00: u8 = 0x3d`, `+0x01: u32 wLength`, `+0x05: u8 = 0x0c`, `+0x06: u8 name_len` (`1..=31`; `z_unpacked.exe 0x005e5b1f` writes NUL at `[pkt + 0x07 + name_len]` while `target_name` starts at `+0x08` per `0x005e5b2a`/`0x005e5b5c`, so `name_len` includes the trailing NUL and `0` overwrites `mode` at `+0x07`), `+0x07: u8 mode`, `+0x08: char[name_len] target_name` (NUL-terminated). Formats system notice (`0x0092bea8..0x0092c1a8`). |
| **`0x67` sub `0`** (DynChannel Open) | `g_nProtocolSize[0x67] = -1` (`0x008f7728`), fixed `267 B` (`wLength = 0x10a`) | `SO2GameSvrD` `0x0087f0cc..0x0087f120` | `0x004ecf60` -> `0x005e67a0` -> `0x005e6830` (`table 0x008faeac[0]`) | `+0x00: u8 = 0x67`<br>`+0x01: u32 wLength` (`0x10a`)<br>`+0x05: u8 = 0x00`<br>`+0x06: u8 = 0x00` (sub)<br>`+0x07: u16 channel_id`<br>`+0x09: u16 flag`<br>`+0x0b: char[256] channel_name` (passes `cost = 0xf0` to `NotifyChannelID`, posts join notice `0x00930da8`). |
| **`0x67` sub `1`** (DynChannel Close) | `VariableU32AtOffset1`, fixed `9 B` (`wLength = 8`) | `SO2GameSvrD` `0x0087f196..0x0087f1d5` | `0x005e6920` (`table 0x008faeac[1]`) | `+0x00: u8 = 0x67`, `+0x01: u32 wLength` (`8`), `+0x05: u8`, `+0x06: u8 = 0x01` (sub), `+0x07: u16 channel_id`. Removes channel & posts leave notice (`0x00930ea8`). |
| **`0x67` sub `3`** (DynChannel Say) | `VariableU32AtOffset1`, min `43 B` | `SO2GameSvrD` `0x0087f9bf..0x0087fa36` | `0x005e6a50` (`table 0x008faeac[3]`) -> `ChannelMessageArrival` | `+0x00: u8 = 0x67`<br>`+0x01: u32 wLength`<br>`+0x05: u8`<br>`+0x06: u8 = 0x03` (sub)<br>`+0x07: u16 channel_id`<br>`+0x09: char[32] sender_name`<br>`+0x29: u16 msg_len`<br>`+0x2b: u8[msg_len] msg_bytes` |
| **`0x62` sub `0x1c`** (Tong Chat Arrival) | `g_nProtocolSize[0x62] = -1` (`0x008f7714`), min `44 B` | `CTongProcess::r2sNotifyChatMsg` (**U-4**) | `0x004eb910` -> `0x00481770` -> `0x00481be0` -> `0x005a4cb0` (slot `+0x1c8`, reg `0x005a2893`) | `+0x00: u8 = 0x62`<br>`+0x01: u32 wLength`<br>`+0x05: u8 = 0x1c`<br>`+0x06..+0x09: 4 B` (unread on client, **U-4**)<br>`+0x0a: char[32] sender_name`<br>`+0x2a: u16 msg_len`<br>`+0x2c: u8[msg_len] msg_bytes` -> `ChannelMessageArrival(0x2710, ...)` |
| **`0x51`** (System / Message Notice) | `g_nProtocolSize[0x51] = -1` (`0x008f76d0`), min `7 B` | Unobserved (`quest-log-screen-contract.md` U-3) | `0x004eb470` -> `0x004bfa00` -> `CoreDataChanged(0x28)` -> `SystemMessageArrival` (`0x0066a710`) | `+0x00: u8 = 0x51`, `+0x01: u32 wLength`, `+0x05: i16 msg_id`, `+0x07: NUL-str param`. Resolves template via `0x00457b40` and posts system message. Currently decodes to `RawUnknown` in `dispatcher.rs`; typed decoding owned by FEAT-16 (`TASK-16-04`, `quest-log-screen-contract.md` Addendum #4) and template table tracked in **U-7**. |
| **`0x28`** (`S2C_PlayerShowChat` — **NOT chat**) | `g_nProtocolSize[0x28] = -1` (`0x008f762c`), min `14 B` | `0x0065228b` (`type=9`, dropped by client), `0x00674b8d`/`0x00e75afb` (`type=8`), `0x00e37d56` (`type=0`) | `0x004e5390` (jump table `0x004e5458`, `0..=8` only) | NPC dialog (`0..=4`), no-op (`5`), music/sound (`6`/`7`), UI script (`8`). **`type == 9` is rejected by `z_unpacked.exe` `0x004e53a9` (`cmp 8; ja`).** Do not route `0x28` into `ChatStore`. |

### 4.3 Client-to-Server (C2S) Chat Wire Formats (Observed)

All chat C2S packets traverse the **GameServer TCP socket** (`KNetConnectAgent::SendMsg(..., 1)` at `0x00622790` or `g_pClient->SendPackToServer` at `0x0055a189`).

| Opcode & Sub | Client Emitter (`z_unpacked.exe`) | Server Handler (`SO2GameSvrD`) | Exact Wire Layout & Bounds |
| --- | --- | --- | --- |
| **`0x71` sub `0x08`** (Standard Channel Chat) | `KUiPlayerBar::SendChannelMessage` (`0x00674fde..0x00675077`) | `0x004874d6` -> `0x00487664` (`0x004877ae..0x00487a42`); local intercept `0x00487b46` or Relay forward `0x00465b0c` | `+0x00: u8 = 0x71`<br>`+0x01: u32 wLength` (`total_len - 1`, `= msg_len + 0x11`)<br>`+0x05: u8 = 0x08`<br>`+0x06: u32 = 0xffffffff`<br>`+0x0a: u8 = 0x01`<br>`+0x0b: u32 channel_id`<br>`+0x0f: u8 cost`<br>`+0x10: u8 msg_len` (includes optional 2 B `0x1b <color>` prefix from `0x00674980`; level `<= 9` server cap `<= 16 B` when `channel_id != 0` at `0x00487730`)<br>`+0x11: u8 flag`<br>`+0x12: u8[msg_len] msg_bytes` |
| **`0x71` sub `0x07`** (Whisper / Private) | `KUiPlayerBar::SendWhisper` (`0x006750b0..0x0067520d`) | `0x004874d6` -> `0x00487664` (`0x00487a43..`) -> Relay forward `0x00465b0c` | `+0x00: u8 = 0x71`<br>`+0x01: u32 wLength` (`msg_len + 0x2a`)<br>`+0x05: u8 = 0x07`<br>`+0x06: u32 = 0xffffffff`<br>`+0x0a: char[32] target_name` (NUL-terminated)<br>`+0x2a: u8 msg_len` (client level `< 10` cap `<= 14 B` at `0x00675149`; server level `<= 9` cap `<= 16 B` at `0x00487751`)<br>`+0x2b: u8[msg_len] msg_bytes` |
| **`0x71` sub `0x02`** (Subscribe / Query Channel ID) | `KUiMsgCentrePad` (`0x0066626d..0x006662a2`) | `0x004874d6` -> Relay forward `0x00465b0c` | Fixed `38 B` (`wLength = 0x25`): `+0x00: u8 = 0x71`, `+0x01: u32 = 0x25`, `+0x05: u8 = 0x02`, `+0x06: char[32] channel_name`. |
| **`0x71` sub `0x06`** (Channel Cost / Toggle) | `KUiMsgCentrePad` (`0x006662df..0x00666312`) | `0x004874d6` -> Relay forward `0x00465b0c` | Fixed `14 B` (`wLength = 0x0d`): `+0x00: u8 = 0x71`, `+0x01: u32 = 0x0d`, `+0x05: u8 = 0x06`, `+0x06: u32 channel_id`, `+0x0a: u32 param`. |
| **`0x71` sub `0x0c`** (Offline-Forward Toggle) | Lua handler (`0x006421b7..0x006421ce`) | `0x004874d6` -> Relay forward `0x00465b0c` | `+0x00: u8 = 0x71`, `+0x01: u32 wLength`, `+0x05: u8 = 0x0c`, `+0x06: u8 flag`, `+0x07..`. |
| **`0x71` sub `0x0a`** (DynChannel Say via `0x71`) | `KUiPlayerBar::SendChannelMessage` when `cost == 0xf0` (`0x00674f79..0x00674fc1`) | `0x0048776e..0x0048778f` -> `0x0067d4b4` -> `KChannelProtocol::OnMessage` (`0x0087ee30`, passes unmodified packet buffer) | `+0x00: u8 = 0x71`, `+0x01: u32 wLength` (`msg_len + 0x0a`), `+0x05: u8 = 0x0a`, `+0x06: u8 = 0x02` (observed at `0x00674faf`; server `m_fnOnMessages` slot gated on **U-2**), `+0x07: u16 channel_id`, `+0x09: u16 msg_len` (level `<= 9` server cap `<= 14 B` at `0x00487702`), `+0x0b: u8[msg_len] msg_bytes`. |
| **`0x4b` (`C2S_DynChannelMsg`)** | Direct DynChannel C2S (`KChannelProtocol`) | `KProtocolProcess::C2S_DynChannelMsg` (`0x0066a434`) -> `KChannelProtocol::OnMessage` (`0x0087ee30`) -> `OnSay` (`0x0087f71c`) | `+0x00: u8 = 0x4b`, `+0x01: u32 wLength` (`msg_len + 0x0a`, upper 16 bits `0x0000` for `CheckProtocolSize` `0x0067b892` AND `0x0087ee82`), `+0x05: u8 = 0x00`, `+0x06: u8 sub_cmd` (`0..=3`, `OnSay` at `0x0087f71c` validates `u16 [0x09] + 0x0b == nSize`; exact table index gated on **U-2**), `+0x07: u16 channel_id`, `+0x09: u16 msg_len`, `+0x0b: u8[msg_len] msg_bytes`. |
| **`0x48` sub `0x12`** (Tong / Guild Chat) | `KUiPlayerBar` (`channel_id == 0x2710`) -> `KCoreShell::vtable[+0x3c]` (`0x0041d400`) -> `0x0055a0e0` | `CTongProcess::c2sSendChatMsg` (`0x00832bc2..0x00832cf0`) | `+0x00: u8 = 0x48`, `+0x01: u32 wLength` (`msg_len + 0x0b`, upper 16 bits `0x0000`; min `12 B` validated at `0x00832bee..0x00832c2a`), `+0x05: u8 = 0x12`, `+0x06: u32 sub_channel` (`<= 6` at `0x00832ccf`; client sends `0`), `+0x0a: u16 msg_len` (`<= 64` at client `0x0055a0e9` and server `0x00832c34`), `+0x0c: u8[msg_len] msg_bytes`. |

### 4.4 Redaction-Safe Synthetic Wire Fixtures (Derived from Observed Layouts)

All fixtures use synthetic placeholder identifiers (`"PlayerA"`, `"PlayerB"`, `"Nearby"`, `"Hello"`, `"Hi"`, `"Yo"`) and contain zero real user/account/server data (`C2S 0x4b` Say `sub_cmd` is gated on **U-2**, so Fixture 7 uses the confirmed client DynChannel Say frame `C2S 0x71 sub 0x0a` with `[+0x06] = 0x02` from `z_unpacked.exe 0x00674faf`):

```text
1. S2C 0x3d sub 3 — NotifyChannelID (44 B, wLength = 43, name="Nearby", channel_id=1, cost=0, flag=0):
   3d 2b 00 00 00 03 4e 65 61 72 62 79 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 01 00 00 00 00 00

2. S2C 0x3d sub 8 — ChannelMessageArrival (52 B, wLength = 51, sender="PlayerA", channel_id=1, msg="Hello"):
   3d 33 00 00 00 08 ff ff ff ff 50 6c 61 79 65 72 41 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 01 00 00 00 05 48 65 6c 6c 6f

3. S2C 0x3d sub 7 — MSNMessageArrival Whisper (45 B, wLength = 44, sender="PlayerB", msg="Hi"):
   3d 2c 00 00 00 07 ff ff ff ff 50 6c 61 79 65 72 42 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 02 48 69

4. S2C 0x67 sub 3 — DynChannel Say (45 B, wLength = 44, channel_id=7, sender="PlayerA", msg="Yo"):
   67 2c 00 00 00 00 03 07 00 50 6c 61 79 65 72 41 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 02 00 59 6f

5. C2S 0x71 sub 8 — Standard Channel Send (23 B, wLength = 22, channel_id=1, cost=0, flag=0, msg="Hello"):
   71 16 00 00 00 08 ff ff ff ff 01 01 00 00 00 00 05 00 48 65 6c 6c 6f

6. C2S 0x71 sub 7 — Whisper Send (45 B, wLength = 44, target="PlayerB", msg="Hi"):
   71 2c 00 00 00 07 ff ff ff ff 50 6c 61 79 65 72 42 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 02 48 69

7. C2S 0x71 sub 0x0a — DynChannel Say (13 B, wLength = 12, [+0x06]=0x02 per 0x00674faf, channel_id=7, msg="Yo"):
   71 0c 00 00 00 0a 02 07 00 02 00 59 6f

8. C2S 0x48 sub 0x12 — Tong Chat Send (14 B, wLength = 13, sub_channel=0, msg="Hi"):
   48 0d 00 00 00 12 00 00 00 00 02 00 48 69
```

---

## 5. Deterministic Input Arbitration Order for `Enter`, Focus, `ImePreedit`, and Failed Send Retry

### 5.1 Observed Legacy Win32 / DawnUI Chain (`z_unpacked.exe`)

1. **OS IME layer:** `z_unpacked.exe`, `Shiina.dll`, and `Engine.dll` import `IMM32.dll` (`ImmGetCompositionStringA`, `ImmSetCompositionWindow`, `ImmAssociateContext`, `ImmNotifyIME`; `represent3.dll` has 0 IMM imports). During active IME composition, Win32 routes candidate confirmation `Enter` to the IME rather than `WM_KEYDOWN(VK_RETURN)` and delivers committed text via `WM_IME_CHAR` (`0x286` at `0x00792374` -> `0x0078f2f0` -> `KWndEdit::WndProc` `0x007140e5` -> `0x00713860`).
2. **DawnUI keyboard priority (`Wnd_ProcessInput`, `0x00639194..0x00639279`):**
   - Step A (`0x006391a3`): `s_pMsgPeeker` (popup menu) — if consumed, return.
   - Step B (`0x006391b3`): `s_pFocusWnd` (`ds:0x00b9bb74`, focused `KWndEdit`) — receives `WM_KEYDOWN`/`WM_CHAR`/`WM_IME_CHAR`. On `VK_RETURN` (`0x0d`), `KWndEdit::OnKeyDown` (`0x00713dff`) sends `WND_N_EDIT_SPECIAL_KEY_DOWN` (`0x62e`) to `KUiPlayerBar::WndProc` (`0x006786ec`), which runs `OnSend` (`0x00676f30`), calls `Wnd_SetFocusWnd(NULL)` (`0x00678728`), and returns `1` (stopping dispatch before `KShortcutKeyCentre`).
   - Step C (`0x006391cf`): `s_pExclusiveWnd` (`ds:0x00b9bb80`, modal screen) — receives input and returns, **blocking `Enter -> Focus([[commandline]])` while a modal is open**.
   - Step D (`0x006391eb..0x00639279`): `KShortcutKeyCentre` — `update_c_autoexec.lua` binds `AddCommand("Enter", "", "Focus([[commandline]])")`, which executes `0x00641440` -> `KUiPlayerBar::InputNameMsg(0, "", 1)` (`0x00675880`) -> `Wnd_SetFocusWnd(&m_InputEdit)` (`0x006758e4`).
3. **Draft retention on failed / rejected send (`KUiPlayerBar::OnSend`, `0x00676f30..0x0067744b`):**
   - Empty input (`len <= 0`, `0x00676f9f`): skips send, returns; `WndProc` blurs `InputEdit` (`0x00678728`).
   - Pre-send failure (null `g_pCoreShell` `0x00677033`, script return `0` `0x006772da`, unsubscribed `channel_id == -1` `0x0067735e`, channel mute `0x0067737a..0x006773c4`, self-whisper `0x00677409`): exits to `0x0067744a` **without calling `KWndEdit::SetText(NULL)` (`0x00712e00`)**, preserving the user's draft text.
   - Successful queue/send (`0x006773dc` / `0x0067741b`): clears `InputEdit` via `0x00712e00` (`0x006773f0` / `0x0067743b`) after saving the raw text to the 8-slot recall ring (`+0x414a`).

### 5.2 Normative Rust Arbitration Order (Accounting for `jx2-ui` `ImePreedit` Drop)

Because `crates/jx2-ui/src/event/mod.rs:106` currently drops `InputEvent::ImePreedit(_, _) => None`, `EditInteraction` cannot tell whether an IME composition is active and would prematurely emit `UiAction::TextCommitted` on an `Enter` press that confirms an IME candidate. Downstream implementation MUST add `UiEvent::ImePreedit { text: String, cursor: Option<(usize, usize)> }` and store `preedit: Option<(String, Option<(usize, usize)>)>` on `EditInteraction` (cleared on `TextInput` / `ImeCommit`, empty `ImePreedit("", _)`, `blur`, or `FocusLost`), then enforce this exact arbitration order for `ScreenHost::handle_input_with_equip_requirements`:

| Priority | State Condition | Event | Deterministic Action |
| --- | --- | --- | --- |
| **1** | Any state | `KeyDown { code: Enter \| NumpadEnter, is_repeat: true }` | **Consume and ignore.** Prevents repeat-focus flicker and duplicate sends (`screen-runtime-assembly.md` R7). |
| **2** | `shell.has_modal()` | `KeyDown { code: Enter \| NumpadEnter, is_repeat: false }` | Route strictly inside the modal screen (`DawnUiShell::handle_with`). **Never** focus or submit the world chat bar (`0x006391cf`). |
| **3** | Non-chat edit focused (`focused != Some(chat_input_id)`) | `ImePreedit`, `ImeCommit`, `KeyDown(Enter)` | Route exclusively to the focused non-chat edit (e.g., login/role-create/trade). Chat bar ignores the event. |
| **4** | Chat `InputEdit` focused **and** `edit.has_active_preedit()` (`!preedit_text.is_empty()`) | `ImePreedit(text, cursor)` | Update `EditInteraction` preedit state (`redraw = true`, `consumed = true`); render composition underline without mutating committed buffer. If `text.is_empty()`, clear preedit state. |
| **4a** | Chat `InputEdit` focused **and** `edit.has_active_preedit()` | `KeyDown { code: Enter \| NumpadEnter, is_repeat: false }` | **Consume without committing or sending chat.** Hold focus and await platform `ImeCommit(text)` (which inserts text and clears preedit) or `ImePreedit("", None)` (**U-6**). |
| **4b** | Chat `InputEdit` focused **and** `edit.has_active_preedit()` | `KeyDown { code: Escape, is_repeat: false }` | Clear active preedit only (`redraw = true`, `consumed = true`); do **not** blur `InputEdit` or close any window. |
| **5** | Chat `InputEdit` focused **and** `!edit.has_active_preedit()` | `KeyDown { code: Escape, is_repeat: false }` | Blur `InputEdit` without clearing draft and without closing any window (`0x0067871f..0x00678729`, `shell/mod.rs:711`). |
| **5a** | Chat `InputEdit` focused **and** `!edit.has_active_preedit()` **and** draft is empty/whitespace | `KeyDown { code: Enter \| NumpadEnter, is_repeat: false }` | Blur `InputEdit`; do **not** queue a C2S packet (`0x00676f9f`, `0x00678728`). |
| **5b** | Chat `InputEdit` focused **and** `!edit.has_active_preedit()` **and** draft non-empty **and** send **succeeds** (`game_transport.is_connected()` and `session.request_chat_send(...) == Ok(())`) | `KeyDown { code: Enter \| NumpadEnter, is_repeat: false }` | Push raw text to FEAT-15's 8-slot recall ring, clear `InputEdit`, clear any prior local error banner, and blur `InputEdit` (`0x006773e8..0x006773f0`, `0x00678728`). Delivered history updates only upon authoritative S2C arrival. |
| **5c** | Chat `InputEdit` focused **and** `!edit.has_active_preedit()` **and** draft non-empty **and** send **fails** (`!game_transport.is_connected()` or `session.request_chat_send(...) == Err(err)`) | `KeyDown { code: Enter \| NumpadEnter, is_repeat: false }` | **Preserve draft text in `InputEdit`**, keep `InputEdit` focused with caret at end for immediate retry (no data loss, no retyping), record transient local error status on `ChatUiState`, and emit zero C2S packets (`0x0067735e..0x0067744a`). Subsequent `Enter` retries cleanly once the failure condition clears. |
| **6** | `!shell.has_modal()` **and** `!shell.has_focused_edit()` (world mode active) | `KeyDown { code: Enter \| NumpadEnter, is_repeat: false }` | Focus chat `InputEdit` (`consumed = true`, `redraw = true`), matching `AddCommand("Enter", "", "Focus([[commandline]])")` (`0x00641440` -> `0x006758e4`). World/combat input never receives the `Enter` press. |

*(Note: `Up`/`Down` while chat `InputEdit` is focused and `!has_active_preedit()` cycles the 8-slot recall ring without `Ctrl`, or steps the active channel with `Ctrl`, matching `0x0067875c..0x006787cd`.)*

---

## 6. Proposed Downstream Implementation Slices (Derived)

No production code is modified by `TASK-15-16`. Each slice below maps directly to one atomic implementation task (`Task-15-16-01`..`04`) with a named production caller and assembly-layer seam test:

| Slice | Target Crate(s) & File Seams | Concrete Production Caller | Assembly-Layer Seam Test |
| --- | --- | --- | --- |
| **Slice 1 — Chat Protocol Codecs & Opcode Fixes (`Task-15-16-01`)** | `crates/jx2-protocol/src/{opcode.rs, social.rs, dispatcher.rs}`: add `S2cOpcode::ChatChannel` (`0x3d`, `VariableU32AtOffset1`), promote `S2cOpcode::Unverified0x67` -> `DynChannelSync` (`0x67`), fix `S2cOpcode` `0x62` from `NpcJumpSync` (`Fixed(14)`) to `NewTongHandler` (`VariableU32AtOffset1`), add `C2sOpcode::ExtendChat` (`0x71`, `VariableU32AtOffset1`), align `C2sOpcode::NewTongHandler` (`0x48`, `opcode.rs:279`) and `C2sOpcode::DynChannelMsg` (`0x4b`, `opcode.rs:288`) framing checks (`u32` at `+0x01` with upper 16 bits zero; min `12 B` for `0x48 sub 0x12`), and implement codecs for `S2C 0x3d` (subs `3, 7, 8, 11, 12` enforcing `name_len in 1..=31` on `sub 12`), `S2C 0x67` (subs `0, 1, 3`), `S2C 0x62` (`sub 0x1c`), `C2S 0x71` (subs `2, 6, 7, 8, 0x0a` with observed `[+0x06] = 0x02`), and `C2S 0x48` (`sub 0x12`). Gate `C2S 0x4b` Say `sub_cmd` encoding on **U-2** (do not hardcode `sub 3` until `m_fnOnMessages` is verified). Leave `S2cPlayerShowChat` (`0x28`) out of chat routing and leave `S2C 0x51` typed decoding to FEAT-16 (`TASK-16-04`, **U-7**). | `ProtocolDispatcher::decode_s2c` & `ProtocolDispatcher::encode_c2s` (`crates/jx2-protocol/src/dispatcher.rs`), called by `GameSession::feed_network_frame` (`crates/jx2-app/src/game_session.rs:403`) and `ScreenHost::poll_sessions` (`crates/jx2-screens/src/host.rs:1367`). | `crates/jx2-protocol/tests/chat_protocol_tests.rs`: byte-exact decode/encode round-trips against all 8 redaction-safe fixtures in §4.4 (including observed `C2S 0x71 sub 0x0a` with `[+0x06] = 0x02`), boundary-length rejection tests (Tong `> 64 B` / `< 12 B`, `0x48` & `0x4b` non-zero upper length bytes, `0x3d sub 12` `name_len == 0` or `>= 32`), and `S2C 0x28` non-chat regression assertion. |
| **Slice 2 — Authoritative Chat Store & Session Seam — FEAT-17 (`Task-15-16-02`)** | `crates/jx2-social` (new/owning `ChatStore`, `ChatPanelView`, `ChatSendRequest`, `ChatSendError`) + `crates/jx2-app/src/game_session.rs`: wire `S2C 0x3d`, `S2C 0x67`, and `S2C 0x62/0x1c` into `GameSession::feed_network_frame` (`S2C 0x51` / `S2cOpcode::TaskProgressText` remains `RawUnknown` and is deferred pending FEAT-16 `TASK-16-04` typed decoding and **U-7** template-table extraction); expose read-only `GameSession::chat_view(&self) -> ChatPanelView` and validated `GameSession::request_chat_send(&mut self, req, now_ms) -> Result<(), ChatSendError>` queuing `ClientPacket` into `outbound_packets`. | `ScreenHost::poll_sessions` (`crates/jx2-screens/src/host.rs:1357,1366`) for inbound feed & outbound drain; `ScreenHost::handle_input_with_equip_requirements` & `ScreenHost::draw_list` (`host.rs`) as send/view callers. | `crates/jx2-app/tests/chat_session_sync_tests.rs`: feeds raw §4.4 `S2C 0x3d` (subs `3, 7, 8, 11`), `0x67` (subs `0, 1, 3`), and `0x62/0x1c` bytes through `GameSession::feed_network_frame`, verifies `chat_view()` ordering/channel registry, verifies `request_chat_send` queues exact C2S bytes without mutating delivered history, and verifies `S2C 0x28` does not pollute `chat_view()`. |
| **Slice 3 — `ImePreedit` Propagation & Composition Guard (`Task-15-16-03`)** | `crates/jx2-ui/src/event/mod.rs`, `crates/jx2-ui/src/widgets/edit.rs`, `crates/jx2-ui/src/shell/mod.rs`: replace `InputEvent::ImePreedit(_, _) => None` (`event/mod.rs:106`) with `UiEvent::ImePreedit { text, cursor }`; track active composition in `EditInteraction` (`has_active_preedit()`, `preedit_text()`), suppress `Enter` -> `UiAction::TextCommitted` while preedit is non-empty, clear preedit on `ImeCommit`/`TextInput`/empty `ImePreedit`/`Escape`/`FocusLost`, and render composition preview in `EditOverlay`. | `ItemScreenController::handle_input` (`crates/jx2-ui/src/item_screen.rs:198`) and `ScreenHost::handle_input_with_equip_requirements` (`crates/jx2-screens/src/host.rs:539`) via `UiEvent::from_input_with_modifiers` -> `DawnUiShell::handle_with`. | `crates/jx2-ui/tests/edit_ime_tests.rs`: drives `InputEvent::ImePreedit` -> `KeyDown(Enter)` (asserts **zero** `TextCommitted` emitted) -> `ImeCommit` -> `KeyDown(Enter)` (asserts single `TextCommitted` with committed Vietnamese text) -> `Escape` cancels preedit without blurring -> second `Escape` blurs edit. |
| **Slice 4 — Multichannel Chat Panel & Enter/Retry Arbitration — FEAT-15 (`Task-15-16-04`)** | `crates/jx2-screens/src/host/chat.rs` + `crates/jx2-screens/src/host.rs`: register chat panel layout in `world_item_layouts()`, render delivered history/channel tabs strictly from `world.session.chat_view()`, implement §5.2 Enter/focus/IME/modal arbitration, 8-slot recall ring, channel selector, scrollback, and failed-send draft retention + retry when disconnected or rejected by `GameSession::request_chat_send`. | `ScreenHost::handle_input_with_equip_requirements` (`host.rs:458`), `ScreenHost::poll_sessions` (`host.rs:1276`), and `ScreenHost::draw_list` (`host.rs:1375`). | `crates/jx2-screens/tests/chat_screen_tests.rs`: end-to-end `ScreenHost` tests covering (1) `Enter` with no focus focuses `InputEdit`, (2) `Enter` during `ImePreedit` does not send, (3) `ImeCommit` + `Enter` sends C2S and clears/blurs edit while delivered history waits for S2C, (4) failed send (disconnected transport or unsubscribed channel) retains draft and retries cleanly on next `Enter`, (5) `Esc` blurs edit without closing screens and modal blocks chat focus, (6) repeat `Enter` is ignored. |

---

## 7. Open Unknowns (`U-n`)

| ID | Gap | Owner | Reproducible Follow-Up Probe |
| --- | --- | --- | --- |
| **U-1** | **Shipped `消息集合面板_右.ini` / `消息集合面板_左.ini` channel definitions & override precedence:** `KUiMsgCentrePad::LoadScheme` (`0x006678c1..0x00668f69`) reads `Channels`, `Channel%d`, `ChatTab`, `ChatTabType_%d`, `ChannelType_%d`, `SendMsgInterval`, `SendMsgNum`, and `TextColor` from those two GBK INI paths, but exact channel names, colors, cooldowns, and override precedence across `ui.pak`, `update.pak`, and `update_c.pak` were not extracted in this task. | `TASK-15-20` & Slice 4 (`Task-15-16-04`) | Resolve GBK paths `\Ui\Ui3\消息集合面板_右.ini` and `\Ui\Ui3\消息集合面板_左.ini` across `Client-2021-Offline-Original\data\{ui,update,update_c}.pak` via `jx2-vfs` (`g_FileNameHash`) and parse with `jx2_ui::parse_layout`. |
| **U-2** | **Runtime table mapping of `KChannelProtocol::m_fnOnMessages[0..3]` (`SO2GameSvrD` `0x01e96a20`) & `C2S 0x4b` Say `sub_cmd`:** `KChannelProtocol::OnMessage` (`0x0087ee30`) dispatches `[+0x06] in 0..=3` via `m_fnOnMessages`, and the 4 candidate methods sit at `0x0087f6e6`, `0x0087f6f8`, `0x0087f70a` (3 stubs) and `0x0087f71c` (`OnSay`). Observed client `z_unpacked.exe 0x00674faf` writes `[+0x06] = 0x02` on `C2S 0x71 sub 0x0a`, which `SO2GameSvrD 0x0048776e..0x0048778f` passes unmodified into `0x0067d4b4` -> `KChannelProtocol::OnMessage` (`0x0087ee30`). Because `SO2GameSvrD_unpacked_noshdr.bin` is zeroed from file offset `0x1840000` onwards (covering GOT `0x01e8ab38` at `0x188ab38` and `.data` `0x01e96a20` at `0x1896a20` under `PT_LOAD[1]` `vaddr - off = 0x600000`), the exact `m_fnOnMessages` index (`2` vs `3`) for `OnSay` — and therefore any direct `C2S 0x4b` Say `sub_cmd` — remains unobserved. | FEAT-17 / Slice 1 (`Task-15-16-01`) | Inspect live memory of `SO2GameSvrD` at `0x01e96a20` (64 B) after startup or dump the unzeroed `.data` segment from a running `SO2GameSvrD` process, and capture a live DynChannel say frame. |
| **U-3** | **Runtime `S3Relay`-assigned `channel_id` values & local-intercept registration (`SO2GameSvrD` `0x01f5ba00`):** `S3Relay` dynamically assigns `u32` channel IDs via `S2C 0x3d sub 3` (`NotifyChannelID`) and pushes up to 3 local-intercept `(channel_id, cost)` records into `SO2GameSvrD` `0x01f5ba00` (`0x0046603e..0x004660de`). Concrete numeric IDs for World, City, Nearby, Faction, Team, and TongUnion depend on the running `S3Relay` instance and are not hardcoded in `z_unpacked.exe` or `SO2GameSvrD`. | FEAT-17 / Slice 2 (`Task-15-16-02`) | Capture `S2C 0x3d sub 3` frames during login against a local `SO2GameSvrD` + `S3Relay` stack or inspect `S3Relay` config/binary (`RelayChannel` definitions). |
| **U-4** | **`S2C 0x62 sub 0x1c` (Tong chat arrival) header bytes `+0x06..+0x09` and `CTongProcess::r2sNotifyChatMsg` emitter layout:** Client handler `0x005a4cb0` reads `sender` (`+0x0a`), `msg_len` (`+0x2a`), and `msg` (`+0x2c`), leaving `+0x06..+0x09` unread; `CTongProcess::r2sNotifyChatMsg` had no non-zero `.dynsym` `st_value` in `SO2GameSvrD_unpacked_noshdr.bin`. | FEAT-17 / Slice 1 (`Task-15-16-01`) | Disassemble `SO2GameSvrD` `0x008368c0..0x00837800` for `mov byte [rbp-..], 0x62` paired with `0x1c` at `+0x05`, and confirm against a live Tong chat capture. |
| **U-5** | **Slash/prefix command grammar & inline item-link wire encoding in `KUiPlayerBar::OnSend` (`0x0067704c..0x00677160`):** `OnSend` checks leading `'/'` (`0x2f`) and `'&'` (`0x26`) at `0x0067704c..0x00677052` and invokes `0x0064d6b0` / `0x0061d1a6` (`TEncodeText`), but the full channel-prefix lookup, `/name msg` whisper parsing, emote alias expansion, and item-link escape bytes were not fully traced. | FEAT-17 (`TASK-17-01`) | Disassemble `z_unpacked.exe` `0x00677054..0x00677160`, `0x00675924..0x00675aa6`, and `0x0064d6b0` (and cross-check `Shiina.dll` `TEncodeText`). |
| **U-6** | **Cross-platform `winit` `Ime::Preedit` / `Ime::Commit` / `KeyboardInput(Enter)` event ordering:** Some OS IMEs suppress `KeyDown(Enter)` while composing, whereas others deliver `Ime::Preedit("")` + `Ime::Commit(...)` and `KeyDown(Enter)` within the same event batch. Exact platform-specific ordering on Windows (Unikey/MS-IME), macOS, and Linux (IBus/Fcitx) is not verifiable from static Win32 binaries alone. | Slice 3 (`Task-15-16-03`) & FEAT-19 | Run interactive `jx2-app` input probe (`crates/jx2-app/examples/test_input.rs`) on Windows/Linux/macOS recording exact `WindowEvent` timestamps for Vietnamese/CJK composition confirm and cancel, and add regression cases to `edit_ime_tests.rs`. |
| **U-7** | **`S2C 0x51` (`TaskProgressText`) typed decoder coordination & `z_unpacked.exe 0x00457b40` system-message template table:** `S2cOpcode::TaskProgressText` (`0x51`) currently decodes to `RawUnknown` in `dispatcher.rs` (typed decoding owned by FEAT-16 `TASK-16-04` per `quest-log-screen-contract.md` Addendum #4). Client handler `0x004eb470` -> `0x004bfa00` resolves `msg_id` + NUL-str `param` via `0x00457b40` (reading the message table anchored at `0x00a658e8`) before posting `CoreDataChanged(0x28)` -> `SystemMessageArrival`, but the backing table resource and `msg_id` format strings have not been extracted. | FEAT-16 (`TASK-16-04`) & FEAT-17 (post-Slice 2 follow-up) | Disassemble `z_unpacked.exe 0x00457b40` and `0x004bfa00..0x004bfb20` to identify the table file loaded into `0x00a658e8`, extract it via `jx2-vfs`, and wire `S2C 0x51` into `ChatStore` once `TASK-16-04` lands typed decoding. |

---

## 8. Reproduction Commands

Run from the repository root in PowerShell:

```powershell
# 1. Pin binary, DLL, and script SHA-256 digests
(Get-FileHash "$env:TEMP\z_unpacked.exe" -Algorithm SHA256).Hash
(Get-FileHash "$env:TEMP\SO2GameSvrD_unpacked_noshdr.bin" -Algorithm SHA256).Hash
(Get-FileHash "D:\Games\Volam\Client-2021-Offline-Original\Shiina.dll" -Algorithm SHA256).Hash
(Get-FileHash "D:\Games\Volam\Client-2021-Offline-Original\represent3.dll" -Algorithm SHA256).Hash
(Get-FileHash "D:\Games\Volam\Client-2021-Offline-Original\Engine.dll" -Algorithm SHA256).Hash
(Get-FileHash "D:\Games\Volam\Jx2_2017_Research\scratch\update_c_autoexec.lua" -Algorithm SHA256).Hash

# 2. Verify client S2C size table & handlers (0x28, 0x3d, 0x51, 0x62, 0x67) and Tong arrival (0x5a4cb0)
objdump -s --start-address=0x008f762c --stop-address=0x008f7630 "$env:TEMP\z_unpacked.exe"
objdump -s --start-address=0x008f7680 --stop-address=0x008f7688 "$env:TEMP\z_unpacked.exe"
objdump -s --start-address=0x008f7714 --stop-address=0x008f772c "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x004e5390 --stop-address=0x004e5458 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x005e57f0 --stop-address=0x005e5bd5 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x004ecf60 --stop-address=0x004ecf91 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x005e67a0 --stop-address=0x005e6ab0 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x004eb910 --stop-address=0x004eb92b "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x00481be0 --stop-address=0x00481c45 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x005a4cb0 --stop-address=0x005a4d4b "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x004eb470 --stop-address=0x004eb4b4 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x004bfa00 --stop-address=0x004bfa70 "$env:TEMP\z_unpacked.exe"

# 3. Verify client C2S senders (0x71 subs 2/6/7/8/0x0a, 0x48 sub 0x12) and built-in channel table *(0x008f709c)
objdump -d -M intel --start-address=0x0066626d --stop-address=0x0066631d "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x00674f79 --stop-address=0x00675099 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x006750b0 --stop-address=0x0067522d "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x0055a0e0 --stop-address=0x0055a191 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x006670b0 --stop-address=0x006670f6 "$env:TEMP\z_unpacked.exe"
objdump -s --start-address=0x0099bda8 --stop-address=0x0099c2c0 "$env:TEMP\z_unpacked.exe"

# 4. Verify client Enter/Focus/IME/OnSend arbitration (Wnd_ProcessInput, KWndEdit, KUiPlayerBar, Win32 WM_IME_CHAR)
objdump -d -M intel --start-address=0x00639194 --stop-address=0x00639220 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x00713fe0 --stop-address=0x00714142 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x00713dda --stop-address=0x00713e45 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x006786b4 --stop-address=0x0067873e "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x00676f30 --stop-address=0x00677460 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x00641440 --stop-address=0x00641484 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x00675880 --stop-address=0x00675918 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x00792374 --stop-address=0x007923ae "$env:TEMP\z_unpacked.exe"

# 5. Verify server handlers (SO2GameSvrD: C2S 0x71, C2S 0x4b, C2S 0x48/0x12, S2C 0x3d, S2C 0x67, S2C 0x28)
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x4874d6 --stop-address=0x487d00 "$env:TEMP\SO2GameSvrD_unpacked_noshdr.bin"
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x66a434 --stop-address=0x66a4b0 "$env:TEMP\SO2GameSvrD_unpacked_noshdr.bin"
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x67d4b4 --stop-address=0x67d52c "$env:TEMP\SO2GameSvrD_unpacked_noshdr.bin"
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x87ee30 --stop-address=0x87ef0a "$env:TEMP\SO2GameSvrD_unpacked_noshdr.bin"
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x87f71c --stop-address=0x87fa4d "$env:TEMP\SO2GameSvrD_unpacked_noshdr.bin"
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x65b584 --stop-address=0x65b604 "$env:TEMP\SO2GameSvrD_unpacked_noshdr.bin"
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x652256 --stop-address=0x652345 "$env:TEMP\SO2GameSvrD_unpacked_noshdr.bin"
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x832bc2 --stop-address=0x832cf0 "$env:TEMP\SO2GameSvrD_unpacked_noshdr.bin"
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x46603e --stop-address=0x4660f8 "$env:TEMP\SO2GameSvrD_unpacked_noshdr.bin"
```


---

## Addendum (2026-12-05 — FEAT-17 Resolution of `U-1`, `U-5`, `U-7`, Item Links, and News Marquee)

Resolved in [chat-commands-itemlinks-and-news.md](chat-commands-itemlinks-and-news.md) (`TASK-17-01`..`TASK-17-04`):

- **`U-1` resolved (`0x181bce67` in `shiina.pak`, `22,289` B):** Extracted all 5 `[ChatTab]` definitions (`Tổng hợp`, `Mật`, `Hệ thống`, `Môn phái`, `Bang phái`) and all 45 `[Channels]` sections with exact `ShortName*` aliases, `TextColor`/`TextBorderColor`, and `SendMsgInterval` (`Nearby` `3_000` ms, `Team` `1_000` ms, `World`/`Faction`/`Tong`/`TongUnion` `10_000` ms, `GM` `15_000` ms, `City` `1_000_000_000` ms disabled).
- **`U-5` resolved (`0x00676f30..0x0067744b`, `0x0066b3a4`, `0x00741d30`):** Traced `/TargetName msg` (`C2S 0x71 sub 0x07`), `&Alias msg` (`0x00673310`), GM channel `?`/`[gm]` guard (`0x00677151`), 10-slot recent-whisper ring (`[this + 0x5150]`), `Ctrl+Click` sender whisper prefill (`0x0066b3a4 -> 0x00675880`), and `<item=g,d,p>...</item>` client rich-text item links (`0x0089ac18`, `0x0074598a`).
- **`U-7` & News Marquee resolved (`0x00457b40`, `0x004e5390 -> 0x004bff10 -> CDC 0x29`):** Extracted `\settings\string_resource.txt` (`0xd9b99a00` in `shiina.pak`, rows `1..=106`) and verified `S2C 0x28` `msg_type == 2..=4` feeding `KUiNewsMessage` (`0xffdaff4f`, `0x00671ab0`), plus Nearby chat overhead bubbles (`0x006308a2 -> 0x004f91c0`).
