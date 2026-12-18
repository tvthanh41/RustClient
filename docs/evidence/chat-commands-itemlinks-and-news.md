# Evidence: Chat Slash Grammar, Channel Timing, Item Links, System Strings, News Marquee, and Overhead Bubbles

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Archives:** `D:\Games\Volam\Client-2021-Offline-Original\data\shiina.pak` (`消息集合面板_右.ini` hash `0x181bce67`, `22,289` B; `新闻消息来了.ini` hash `0xffdaff4f`, `556` B; `\settings\string_resource.txt` hash `0xd9b99a00`, `4,308` B)
- **Date:** 2026-12-05
- **Confidence:** observed (`z_unpacked.exe` disassembly + extracted PAK files); derived only in §7 Rust seam summary
- **Reproduce:** `C:\msys64\ucrt64\bin\objdump.exe -d --start-address=0x00676f30 --stop-address=0x0067744b "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"`
- **Used by:** [Task-17-01](../tasks/FEAT-17/Task-17-01.md), [Task-17-02](../tasks/FEAT-17/Task-17-02.md), [Task-17-03](../tasks/FEAT-17/Task-17-03.md), [Task-17-04](../tasks/FEAT-17/Task-17-04.md), R-16A, TASK-10-20-03

---

## 1. Chat Tab Filters & Per-Channel `SendMsgInterval` (`0x181bce67`, Observed)

Extracted from `\ui\第三版\消息集合面板_右.ini` (archive hash `0x181bce67` in `shiina.pak`, `22,289` bytes; resolves `chat-screen-contract.md` `U-1`):

### 1.1 Five Chat Filter Tabs (`[ChatTab]`)

| Tab Index | TCVN3->UTF-8 Label | `ChatTabType` | `ChannelType` | Matching Messages |
| :---: | --- | :---: | :---: | --- |
| `0` | `Tổng hợp` | `3` | `0` | All subscribed channel messages, whispers, and system messages |
| `1` | `Mật` | `2` | `0` | Private whispers (`ChatMessageSource::Whisper`) only |
| `2` | `Hệ thống` | `0` | `0` | System notices (`ChatMessageSource::System`) and GM channel (`ChatChannelKind::Gm`) |
| `3` | `Môn phái` | `1` | `2` | Faction channel (`ChatChannelKind::Faction`) only |
| `4` | `Bang phái` | `1` | `4` | Guild & Union channels (`ChatChannelKind::Tong` / `TongUnion`) only |

### 1.2 Core Channel Palette, Short-Name Aliases, and Cooldowns (`[Channels]` & `[MSNRoom]`)

`[ChatRoom_List]` sets `MaxMsgCount=120`, `Font=14`, default `MsgColor=255,249,148`. `[SendInterval]` sets throttle warning template `"Không thể gửi tin liên tục, hãy đợi %d giây thử lại"`.

| Channel Section | `ChatChannelKind` | `ShortName0` / `ShortName1` | `FormatName` | `TextColor` (`R,G,B`) | `TextBorderColor` (`R,G,B`) | `SendMsgInterval` (ms) |
| --- | --- | --- | --- | --- | --- | :---: |
| `[Gần]` (`Channel0`) | `Nearby` | `chửi` | `Cận` | `255, 255, 255` | `49, 21, 0` | `3_000` |
| `[Tổ]` (`Channel1`) | `Team` | `Đội` / `T` | `Tổ` | `64, 190, 255` | `11, 0, 134` | `1_000` |
| `[Thế giới]` (`Channel2`) | `Other` (`World`) | `Cung` / `SJ` | `Thế giới` | `146, 255, 143` | `0, 45, 0` | `10_000` |
| `[Môn]` (`Channel3`) | `Faction` | `Phái` | `\F<Faction#>` | `255, 244, 0` | `73, 0, 0` | `10_000` |
| `[Hệ thống]` (`Channel4`) | `Gm` | `GM` / `Hệ thống` | `GM` | `255, 0, 0` | `0, 0, 0` | `15_000` |
| `[Thành]` (`Channel5`) | `Other` (`City`) | `C` / `Thành` / `CS` | `Thành` | `169, 255, 224` | `19, 19, 19` | `1_000_000_000` (send disabled) |
| `[Bang]` (`Channel6`) | `Tong` | `Đồng ý` | `Bang hội` | `0, 255, 255` | `22, 22, 22` | `10_000` |
| `[Liên minh bang hội]` (`Channel7`) | `TongUnion` | `Minh` | `\U<TongUnion#>` | `0, 255, 255` | `22, 22, 22` | `10_000` |
| `[Mặc định]` (`Channel8`) | `Dynamic` | `Tự` | `Custom` | `0, 255, 255` | `22, 22, 22` | `2_000` |
| `[MSNRoom]` (Whisper self) | — | — | — | `255, 226, 168` | `204, 88, 0` | `1_000` |
| `[MSNRoom]` (Whisper peer) | — | — | — | `252, 151, 255` (`Friend`: `255, 202, 255`) | `80, 17, 117` | — |

---

## 2. Slash/Prefix Grammar, Whisper Ring, and Click-to-Whisper (`0x00676f30`, `0x0066b3a4`, Observed)

 Resolves `chat-screen-contract.md` `U-5`:

1. **`KUiPlayerBar::OnSend` (`0x00676f30..0x0067744b`):**
   - Reads `InputEdit` (`+0x648`) up to `512` B (`0x200`); rejects `<= 0` or `> 300` (`0x12c`, `0x00676f63..0x00676f6e`).
   - **Leading `'/'` (`0x2f` at `0x0067704c`):** First checks built-in client commands (`0x0075af90`); otherwise splits `/TargetName message` at the first `' '` (`0x20`, `target_name` length `1..=31` B at `0x00677065..0x006770b3`), requires non-empty `message`, records `TargetName` into the recent-whisper ring, and dispatches `SendWhisper` (`0x006750b0` -> `C2S 0x71 sub 0x07`).
   - **Leading `'&'` (`0x26` at `0x00677050`):** Splits `&ChannelAlias message` at the first `' '`, normalizes `ChannelAlias` (`0x006739f0`), matches against subscribed channel names and `ShortName*` aliases (`0x00673310`), and dispatches `SendChannelMessage` (`0x006731b0 -> 0x00674f50`).
   - **GM Channel Guard (`0x00677151..0x006771f5`):** When sending on `GM` (`channel_id == 0`, `ChatChannelKind::Gm`), body MUST start with `'?'` (`0x3f`) or `"[gm]"` / `"[GM]"`, otherwise send aborts with `"Tần số GM: Xin nhập \[gm]\""` (`0x009502a8`). Conversely, non-GM channels reject leading `"?gm"` / `"?GM"`.
2. **Recent-Whisper Ring & Channel Cycle (`0x00676660..0x00676754`):**
   - `KUiPlayerBar` stores up to `10` recent whisper partner names (`char[10][32]` at `[this + 0x5150]`, count at `[this + 0x5290]`).
   - `SwitchChannel` (`0x006766d0`) cycles across `[0 .. subscribed_channels + recent_whispers)`: indices `< subscribed_channels` select a channel; indices `>= subscribed_channels` prefill `/RecentName ` via `InputNameMsg(0, name, ...)` (`0x006766bb`).
3. **`Ctrl + LeftClick` Sender Prefill (`KUiMsgCentrePad::WndProc` `0x0066b3a4..0x0066b3fa`):**
   - Checks `GetKeyState(VK_CONTROL = 0x11) & 0x8000` (`0x0066b3a4..0x0066b3b4`), extracts clicked message sender (`0x00666400`), and calls `KUiPlayerBar::InputNameMsg` (`0x00675880`), pre-filling `"/<SenderName> "` and focusing `InputEdit`.

---

## 3. Rich-Text Item Links (`<item=g,d,p>...</item>`, Observed)

1. **Tag & Regex Registration (`0x0084b719`, `0x0084bd00`, `.rdata` `0x0089ab60..0x0089ac43`):**
   - Open tag literal `0x0089ab60` = `"<item="` (`std::string` at `0x00bf101c`, tag type `5` at `0x00bf103c`, open len `6`, close len `7`).
   - Validation regex `0x0089ac18` = `"<item=\\d{1,5},\\d{1,5},\\d{1,5}>.*?</item>"` (`std::string` at `0x00bf113c`, consumed by rich-text sanitizer `0x00748f6b`).
   - Zero `SO2GameSvrD` string hits for `<item=`: item links are purely client-side template tags embedded inside ordinary chat strings (`(genre, detail, particular)` decimal triple + display text `[ItemName]`).
2. **Rich-Text Element & Format (`0x00741d30`, `0x00741690`, `0x0074598a`):**
   - Tag type `5` constructs element vtable `0x0089a878` (`0x00741d30`); formatter/parser uses `"%d,%d,%d"` (`0x0088aa88`, xref `0x0074598a`) to encode/decode `(genre, detail, particular)` against `ItemCatalog`.

---

## 4. System String Resource Table (`\settings\string_resource.txt`, Observed)

Resolves `chat-screen-contract.md` `U-7` and `trade-stall-screen-contract.md` `U-2`:

- `0x004044f3` loads `\settings\string_resource.txt` (`0x008605e4`, archive hash `0xd9b99a00` in `shiina.pak`, `4,308` B) into `0x00aeaf50`; `0x00457b40` looks up row ID (`"%d"`, `0x008641f0`) and reads column `"STRING"` (`0x008641f4`).
- The file is a 3-column TSV (`Số thứ tự\tĐộ trường thành max\tSTRING`, TCVN3-encoded, rows `1..=106`):
  - Trade/inventory rows: `4` = `"<color> Bạn nhận được <color=Gold> %s<color>"`, `7` = `"Giao dịch thành công!"`, `10` = `"Bạn hủy bỏ giao dịch!"`, `11` = `"Đối phương hủy bỏ giao dịch!"`, `12` = `"Sức lực của bạn không đủ!"`, `13` = `"Sức lực đối phương không đủ!"`, `14` = `"Hành trang của bạn không đủ chỗ trống!"`, `15` = `"Hành trang của đối phương không đủ chỗ trống!"`, `27` = `"%s này không thể giao dịch"`.
- `S2C 0x42` (`S2cSystemMessageId`, `0x004eb440`) resolves `msg_id` via `0x00457b40`; if missing (e.g. `1102` / `0x44e` outside the 106-row client table), legacy `0x00457b40` returns empty string without crashing, while trade-specific `on_system_message` keeps its explicit fallback notice.

---

## 5. System News Marquee (`S2C 0x28` Modes `2..=4` -> `KUiNewsMessage`, Observed)

1. **`S2C 0x28` (`s2c_showmsg`, `0x004e5390`, jump table `0x004e5458`):**
   - `[pkt + 0x05] == 0`: NPC dialogue (`0x004be830` -> `CDC 0x1a`, FEAT-16).
   - `[pkt + 0x05] == 1`: System chat line (`0x004bebe0` -> `SystemMessageArrival`).
   - **`[pkt + 0x05] == 2 | 3 | 4`:** Dispatches `0x004bff10` (`s2cNewsMessage`):
     - Reads `u16 text_len` at `+0x0c` (clamped `< 511`) and `u8 from_table` at `+0x0a` (`0` = inline TCVN3 text at `+0x0e..+0x0e+text_len`; `!= 0` = `u32 str_id` at `+0x0e` resolved via `0x00457b40`).
     - Mode `2` (`nType = 0`): immediate marquee push (`CDC 0x29`, `param = 0`).
     - Mode `4` (`nType = 1`): countdown marquee (`u16` parameter at `+0x0a + text_len`, `CDC 0x29`).
     - Mode `3` (`nType = 2`): scheduled `SYSTEMTIME` marquee (`16` B at `+0x0e + text_len - 16`, `CDC 0x29`).
2. **`KUiNewsMessage` (`0x00671ab0..0x006725ed`, singleton `0x00bb54e0`):**
   - Loads `\ui\第三版\新闻消息来了.ini` (`0x0088e53c`, hash `0xffdaff4f` in `shiina.pak`, `556` B): `Left=200`, `Top=38`, `Width=400`, `Height=16`, `Font=14`, `TextColor=166,255,202`, `ShadowColor=0,0,0` (`Alpha=100`), `ShowInterval=30000` ms, `ScrollInterval=250` ms, `ScrollLineInterval=8000` ms, `ShowTimeLong=10000` ms.

---

## 6. Nearby Overhead Chat Bubble (`0x006308a2` -> `0x004f91c0`, Observed)

Resolves `chat-screen-contract.md` `U-7-3`:

1. **Arrival Producer (`KClientCallback::ChannelMessageArrival` `0x006308a2..0x006308c8`):**
   - When an incoming message arrives on channel type `3` (`ChatChannelKind::Nearby`, `[Gần]`), calls `g_pCoreShell->vtable[+0x48](0, sender_name, msg, msg_len)` to attach the chat bubble text and current world tick (`[KNpcRes + 0x213c]`) to the matching AOI player entity.
2. **Overhead Renderer (`KNpcRes::PaintChatBubble` `0x004f91c0..0x004f9335`, called from `0x004f7b80`):**
   - Active while `text_len > 0 && line_count > 0` (`+0x2130`, `+0x2134`) and `current_tick - spawn_tick < bubble_seconds * 20` (`*(0x009bcbc8) * 20`, default `5` s = `90`–`100` ticks).
   - Font size `12` px (`0x0c`), centered dark translucent backdrop (`half_w = ((max_line_chars + 6) * 12) / 2`, `box_h = 13 * line_count + 6`), advances overhead Z cursor by `+15` (`0x0f`) plus bubble height, and suppresses the standard nameplate stack while the bubble is active (`0x004f7b80`).

---

## 7. Rust Ownership Seam (Derived)

- `jx2-social` owns pure input prefix parsing (`parse_chat_input`), per-`ChatChannelKind` `SendMsgInterval` rate-limiting, 5-tab `ChatTabFilter`, and the 10-slot recent-whisper ring.
- `jx2-app` (`GameSession`) owns `\settings\string_resource.txt` lookup (`StringResourceTable`), routes `S2C 0x42` and `S2C 0x28(msg_type = 1 | 9)` into `ChatStore`, routes `S2C 0x28(msg_type = 2..=4)` into `NewsMarqueeState`, and writes `ChatBubbleState` onto the matching `WorldEntity` on `Nearby` chat arrival.
- `jx2-screens` wires `ScreenHost` Enter/Tab/`Ctrl+Click`, `<item=g,d,p>` link insertion/preview against `ItemCatalog`, `KUiNewsMessage` top marquee rendering, and world-canvas `ChatBubbleDescriptor` rendering.


---

## Addendum (2026-12-05): `S2C 0x28` `msg_type == 1` Correction & `flag1 != 0` Wire Truncation

- **Correction to §5 line 89 & §7:** Disassembly of `z_unpacked.exe` `0x004e5390..0x004e547c` (jump table `0x004e5458`) confirms `[pkt + 0x05] == 1` (`0x004e53d0 -> push 0; call 0x4bebe0`) is **NPC `Say`** (`KUiMsgSel`, `CDC 0x1f`, matching `docs/evidence/npc-dialogue-and-input-contract.md` §3 and `S2cPlayerShowChat::as_dialog_view()`), **NOT** system chat. Server-originated system chat lines over `S2C 0x28` use **`msg_type == 9`** (`SO2GameSvrD` `KPlayerChat::SendSystemInfo`, `0x00652292`, `crates/jx2-protocol/src/social.rs:15`).
- **Rust codec note for `flag1 != 0` (`S2cPlayerShowChat::decode`):** `S2cPlayerShowChat::decode` (`crates/jx2-protocol/src/social.rs`) trims a single trailing `0x00` byte before `tcvn3_to_utf8`, so a 4-byte LE `u32` ID `< 0x0100_0000` (e.g. `[0x07, 0x00, 0x00, 0x00]`) survives as 3 bytes after `utf8_to_tcvn3(&p.msg)`. Consumers decoding `flag1 != 0` must zero-pad the surviving `1..=4` bytes into `[0u8; 4]` before `u32::from_le_bytes`.
