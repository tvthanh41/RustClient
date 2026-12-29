# Evidence: Social Friends, Blacklist, Mail, Chat & Emotes Parity (`R-12A`)

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; all client `.exe`/`.dll` in `D:\Games\Volam\Client-2021-Offline-Original\`; `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` (`settings.pak`, `settings_c.pak`, `shiina.pak`, `ui.pak`, `update_c.pak`); workspace HEAD `ed8657b`.
- **Date:** `2026-12-16`
- **Confidence:** `observed` (disassembly of `z_unpacked.exe`, PAK extraction via UCL NRV2B-8, all-binary Voice Chat Rule 1 + Rule 8 scan, and Rust source inspection).
- **Reproduce:** `objdump -d -M intel` on `S2C 0xa6` (`0x004ed9d0..0x004edb58`, jt `0x004edb30`, callees `0x00455900..0x00456140`), `C2S 0x69` (`0x0050c6a0..0x0050cc15`, serializer `0x00456ee0..0x00457140`), Blacklist (`0x00630620..0x00630730`, `ChannelMessageArrival 0x00630730 @ 0x00630875`, `MSNMessageArrival 0x006308f0 @ 0x00630963`, `std::set` at `0x00b99cf8`), plus multi-encoding (`ASCII`/`GBK`/`UTF-16LE`) scan across all client binaries and PAK extraction.
- **Used by:** `R-12A`, `TASK-17-12-01..03`, `TASK-15-42-01`, `TASK-15-42-02`.

---

## Claim Validation Summary (`R-12A`)

| Claim | Verdict | Key evidence anchors |
| :--- | :--- | :--- |
| 1 — Friends split-brain, `C2S 0x72` `RawUnknown`, `BtnHaoYou` unhandled | **Confirmed** | `GameSession.relations` (`FriendRelationStore`, `game_session.rs:3648, 4951`) vs `FriendsUiState.store` (`FriendListStore`, `host/friends.rs:97, 251`, missing `on_parity_s2c`); `jx2-social/src/friends.rs:375-467` emits `RawUnknown`; `SCRIPT_CHAT_TOGGLE_FRIENDS` (`chat.rs:45, 241, 517`) has 0 callers in `host.rs` |
| 2 — Blacklist local-only; `apply_chat_channel_filtered` 0 prod callers | **Confirmed / Corrected** | Legacy `0x00630620` checks client-local `std::set<std::string>` at `0x00b99cf8` from BOTH `ChannelMessageArrival` (`0x00630730 @ 0x00630875`) AND `MSNMessageArrival` (`0x006308f0 @ 0x00630963`); Rust symbol is `ChatStore::apply_chat_channel_with_blacklist` (`store.rs:289-301`, NOT `apply_chat_channel_filtered`), 0 prod callers, filters only `Whisper` |
| 3 — Mail unreachable, no `S2C 0xa6`, `SendRaw` unverified, no attachments/postage | **Confirmed / Corrected** | `S2C 0xa6` subs `1,2,3,5,8,10` (`0x004ed9d0..0x004edb58`, jt `0x004edb30`; subs `4,6,7,9` no-op); `C2S 0x69` `sub 0` (`0x0050c6a0`, caller `0x0045713c`, serializer `0x00456ee0..0x00457140` `0x78`-byte attachment records) + fixed 36 B ops `4,6,7,9`; INI `邮件系统-收件箱/发件箱/单封邮件.ini`; reachability `Open("MailBox")` (`0x008fbba0[0x26]`) |
| 4 — 8 bound Chat HUD buttons unhandled; hidden controls | **Confirmed** | `chat.rs:234-250` 8 buttons + `chat.rs:251-276` hidden controls; overlaps: `BtnMeridian`/`BtnHaoYou` -> `TASK-15-41-01`, `SwitchTarget::Pk` -> `TASK-18-09`, `SwitchTarget::Run/Sit` already in `host.rs:9588-9595` |
| 5 — `load_sent_filter`/`load_cost_table`/`prepare_send_with_cost` orphaned; City read-only; `C2S 0x4b` no encoder | **Confirmed / Corrected** | `\settings\chatsentfilter.txt` (`0xb96c19e4`, 1,052 B), `\settings\player\chat_cost.ini` (`0x8d3b21c2`, 686 B — NOT absent `chatcost.ini`), `store.rs:482-515`, bonus orphan `ban_channel`/`set_banned_channels` (`store.rs:182-206`); City nuance: `chat_cost.ini [2]` `Level=20, ManaPercent=20` vs `0x181bce67` `SendMsgInterval = 1_000_000_000`; `C2S 0x4b` raw codec owned by `TASK-05-19`, live DynChannel say uses `C2S 0x71 sub 0x0a` |
| 6 — Emotes 0% / Voice Chat 0% | **Partially Confirmed / Voice Chat Refuted** | Emote tables present in PAKs (`0x84453009`, `0x02a39b43`, `0x5f81df5e`, `0xca5da844`) + `KUiFaceSelector` (`0xd210026c`) / `玩家交互动作界面.ini` (`0xce713405`); `NeedOther=1` dispatches `C2S 0x3d..0x3f` (`send_interactive_*` 0 prod callers); Voice Chat **Refuted** via RE Rule 1 + Rule 8 (0 hits across all client binaries) |

---

## 1. Friends & Blacklist (`S2C 0x3e`, `C2S 0x72`, `0x00630620`, Claims 1–2)

| Area | Observed state / legacy contract | Rust seam & owner |
| :--- | :--- | :--- |
| **Friends split-brain** | Two independent `S2C 0x3e` stores: `GameSession.relations` (`FriendRelationStore`, `game_session.rs:3648, 4951`) vs `FriendsUiState.store` (`FriendListStore`, `host/friends.rs:97, 251`, missing `on_parity_s2c`). `S2C 0x3e` updates only `GameSession.relations`; `FriendsUiState` stays empty on live sync. | `TASK-17-12` makes `GameSession` own `FriendListStore` as single source of truth and exposes `friend_view()` / `prepare_friend_action()`; `TASK-15-42-01` wires `FriendsUiState` (`on_parity_s2c` / view) to `GameSession`. |
| **`C2S 0x72` typing** | `jx2-social/src/friends.rs:375-467` emits `ClientPacket::RawUnknown` for subs `0x03` (`build_friend_sync_request_packet`), `0x08` (`build_add_friend_relation_packet`), and `0x02` (`build_friend_group_batch_packet`). Legacy framing is `VariableU32AtOffset1` (`wLength` u32 at `+0x01..+0x04`), subs `0x00, 0x01, 0x02, 0x03, 0x08, 0x0d`. | `R-06B` `TASK-05-19` owns `VariableU32AtOffset1` fix, rename `Unverified0x72 -> FriendRelation`, and typed `C2sFriendRelation` codec; `TASK-17-12` migrates `friends.rs` builders onto the typed variant. |
| **Chat `BtnHaoYou`** | `BtnHaoYou` (`chat.rs:241`) bound to `SCRIPT_CHAT_TOGGLE_FRIENDS` (`ChatToggleFriends()`), handled by `handle_chat_script_action` (`chat.rs:471-521`) -> `ChatButtonAction::OpenTarget("friend")`; `handle_chat_script_action` has 0 callers in `host.rs` (`TODO(FEAT-23-STAGE2)` at `chat.rs:292,306,470`). | Shared script-dispatch hook with `TASK-15-41-01` (`BtnMeridian`/`BtnHaoYou`); `TASK-15-42-01` wires `FriendsUiState` / `OpenTarget::Friends` UI. |
| **Blacklist legacy scope** | `0x00630620..0x00630730` checks client-local `std::set<std::string>` at `0x00b99cf8` from BOTH `ChannelMessageArrival` (`0x00630730 @ 0x00630875`) AND `MSNMessageArrival` (`0x006308f0 @ 0x00630963`). No server wire sync; persisted client-locally per role. | `TASK-17-12` wires `ChatStore::apply_chat_channel_with_blacklist` (`store.rs:289-301`) into `GameSession` `ServerPacket::ChatChannel`, expands it to drop blacklisted `ChannelMessage` senders in addition to `Whisper`, and persists blacklist per role via local INI. |
| **Rust blacklist status** | `FriendListStore` holds client-local `blacklist: Vec<String>` (`friends.rs:197-236`). Method is `ChatStore::apply_chat_channel_with_blacklist` (`store.rs:289-301`, NOT `apply_chat_channel_filtered`), has 0 production callers, and currently filters only `S2cChatChannel::Whisper`. | `TASK-17-12` (production caller: `GameSession` `ServerPacket::ChatChannel`). |

---

## 2. Mail Protocol (`S2C 0xa6` & `C2S 0x69`, `KUiPostOffice*`, Claim 3 — `U-GAP-5` Resolved)

### 2.1 `S2C 0xa6` (`0x004ed9d0..0x004edb58`, jump table `0x004edb30`)

Framing: `VariableU32AtOffset1` (`VarU32` length at `+0x01..+0x04`, `sub_cmd` byte at `+0x05`); jump table `0x004edb30` covers `1..=10`.

| `sub_cmd` | Dispatch / callee | Vtable slot | Payload / semantics |
| :---: | :--- | :---: | :--- |
| `1` | `0x4edaee -> 0x455930` | `vtbl+0x1c` | Send/Op Result (`32 B` string at `+0x06`, `u32` `+0x26`, `u32` `+0x2a`, `u32` `+0x2e`) |
| `2` | `0x4eda5a -> 0x455900` | `vtbl+0x20` | NewMailNotify |
| `3` | `0x4eda11 -> 0x455b40` | `vtbl+0x2c` | MailListSync |
| `5` | `0x4eda2d -> 0x455ba0` | `vtbl+0x40` | MailContentSync |
| `8` | `0x4eda76 -> 0x455f20` | `vtbl+0x48` | Attachment/Bounce Result (`32 B` string + 3×`u32`) |
| `10` | `0x4edab2 -> 0x4560a0` | `vtbl+0x34` | Delete Result (`32 B` string + 3×`u32`) |
| `4, 6, 7, 9` | jump to `0x4edb2a` | — | Client no-op; C2S-only ops |

### 2.2 `C2S 0x69` (`0x0050c6a0..0x0050cc15`) & Mail INI Controls

| Item | Anchor / layout | Notes |
| :--- | :--- | :--- |
| `C2S 0x69 sub 0` | `0x0050c6a0`, caller `0x0045713c`, serializer `0x00456ee0..0x00457140` | Send mail payload with `0x78`-byte attachment records (attachments/postage/bounce). Existing `MailStore::build_send_mail` (`mail.rs:465-516`) omits attachments/postage/bounce and sends `SendRaw`. |
| `C2S 0x69 subs 4, 6, 7, 9` | `sub 4` `0x0050c7e0`, `sub 6` `0x0050c8f0`, `sub 7` `0x0050ca00`, `sub 9` `0x0050cb10` | Fixed 36 B ops (`C2sMailOperation::Action` in `social.rs:2738-2757`). |
| `邮件系统-收件箱.ini` | `0x4e3316fa` (`LEGACY_POST_OFFICE_INBOX_HASH`) | Exposes `btnClearMail`, `btnDelete`, `btnReplay`, `btnBounce`, `FilterList`. |
| `邮件系统-发件箱.ini` | `0x88156f48` (`LEGACY_POST_OFFICE_OUTBOX_HASH`) | Exposes `FilterList`, `PlayerList`, `btnSend`. |
| `邮件系统-单封邮件.ini` | `0x04fe6191` (`LEGACY_POST_OFFICE_MAIL_HASH`) | Compose body, attachments, and postage fields. |
| Reachability | Lua `Open("MailBox")` (`0x008fbba0[0x26]`) | Omitted from `TASK-15-31` Step 6.2; `script_bridge.rs:272` already maps `"mailbox"` -> `OpenTarget::Mail`; `TASK-15-42-01` wires the route and `MailUiState` to `GameSession`. |

---

## 3. Chat HUD Controls, Tables, City Channel & `C2S 0x4b` (Claims 4–5)

### 3.1 8 Bound Unhandled HUD Buttons (`chat.rs:234-250`) & Hidden Controls (`chat.rs:251-276`)

| Widget | Script | Legacy/current behavior & overlap |
| :--- | :--- | :--- |
| `SizeBtn` | `ChatToggleSize()` | Toggles `expanded_log`; unhandled in `host.rs` -> `TASK-15-42-02` |
| `ChatRoom_Scroll_Btn` | `ChatScrollThumb()` | Cycles `scroll_offset`; unhandled in `host.rs` -> `TASK-15-42-02` |
| `BtnBiaoQing` | `ChatToggleEmotes()` | Opens PAK-backed `KUiFaceSelector` (`0xd210026c`); unhandled -> `TASK-15-42-02` |
| `BtnZhiTiDongZhuo` | `ChatToggleMotions()` | Opens PAK-backed `玩家交互动作界面.ini` (`0xce713405`); unhandled -> `TASK-15-42-02` |
| `BtnFightMode_Normal` | `ChatToggleFightMode()` | Dispatches `SwitchTarget::Pk` -> overlap `TASK-18-09`; script hook in `TASK-15-42-02` |
| `BtnMotionState_Run` | `ChatToggleMotionState()` | Dispatches `SwitchTarget::Run` (already in `host.rs:9588`); script hook in `TASK-15-42-02` |
| `BtnHaoYou` | `ChatToggleFriends()` | `OpenTarget::Friends`; script dispatch shared with `TASK-15-41-01`, UI in `TASK-15-42-01` |
| `BtnMeridian` | `ChatToggleMeridian()` | `OpenTarget::Meridian`; owned by `TASK-15-41-01` |

Hidden controls (`chat.rs:251-276`): `TabButton`, `BtnBattleGround`, `BtnFightMode_Compare_1..3`, `BtnFightMode_Death`, `BtnFightMode_Tong`, `BtnListFightMode`, `BtnListFightMode_List`, `BtnListCombatState`, `BtnListCombatState_List`, `BtnListCombatState_Battle`, `BtnListCombatState_GestConvention`, `BtnList3V3Info`, `BtnListCombatState_pvp`, `BtnListMotionState`, `BtnListMotionState_List`, `BtnMotionState_Walk`, `BtnMotionState_Sit`, `WndMain_01..03`. (`SwitchTarget::Run`/`Sit` already wired in `host.rs:9588-9595`.)

### 3.2 Orphaned Chat Tables, City Channel Nuance & `C2S 0x4b`

| Item | Anchor / file | Status & correction |
| :--- | :--- | :--- |
| `ChatStore::load_sent_filter` | `store.rs:160-162`, `grammar.rs:10` -> `\settings\chatsentfilter.txt` (`0xb96c19e4`, 1,052 B) | 0 production callers (`TASK-17-12`). |
| `ChatStore::load_cost_table` | `store.rs:173-175` -> `\settings\player\chat_cost.ini` (`0x8d3b21c2`, 686 B) | 0 production callers (`TASK-17-12`); catalog filename `chatcost.ini` is absent — corrected to `\settings\player\chat_cost.ini`. |
| `ChatStore::prepare_send_with_cost` | `store.rs:482-515` | 0 production callers; validates level/money/mana%/stamina% against `ChatCostTable` (`TASK-17-12`). |
| `ChatStore::ban_channel` / `set_banned_channels` | `store.rs:182-206` | Bonus orphan (0 production callers); wire in `TASK-17-12`. |
| `ChatChannelKind::City` nuance | `chat_cost.ini [2]` (`Level=20, ManaPercent=20`) vs `\ui\第三版\消息集合面板_右.ini` (`0x181bce67`, `SendMsgInterval = 1_000_000_000`) | `chat_cost.ini [2]` defines City send cost, while shipped `0x181bce67` disables City via `SendMsgInterval = 1_000_000_000` (config-gated read-only; `store.rs:673` hardcodes `ChannelReadOnly`). |
| `C2S 0x4b` (`DynChannelMsg`) | Raw codec owned by `R-06B` `TASK-05-19` | Live DynChannel say uses `C2S 0x71 sub 0x0a` (`store.rs:551-558`). |

---

## 4. Emotes (`情绪互动动作表.txt`, `\ui\表情大全.ini`, `\ui\肢体动作大全.ini`) & Voice Chat Refutation (Claim 6)

### 4.1 Emote / Gesture PAK Inventory

| VFS path | Hash | Size | Schema / role |
| :--- | :---: | ---: | :--- |
| `\settings\npcres\情绪互动动作表.txt` | `0x84453009` | 2,180 B | 60 rows, 9 cols `ID..LevelLimit` |
| `\ui\表情大全.ini` | `0x02a39b43` | 10,810 B | Emote face definitions |
| `\ui\肢体动作大全.ini` | `0x5f81df5e` | 1,093 B | 25 buttons with `Index`, `Spr`, `NeedOther=0\|1` |
| `\ui\聊天动作.ini` | `0xca5da844` | 26,504 B | Chat motion definitions |
| `\ui\第三版\主界面聊天表情框.ini` | `0xd210026c` | — | `KUiFaceSelector` layout |
| `\ui\第三版\玩家交互动作界面.ini` | `0xce713405` | — | Player interactive motion UI layout |

- `NeedOther=1` buttons dispatch `C2S 0x3d..0x3f` (`send_interactive_apply`/`send_interactive_reply`/`send_interactive_clean` in `game_session.rs:612-620`, currently 0 prod callers; target handshake UI coordinated with `R-12B`).
- `TASK-17-12` loads all 4 tables (`EmoteCatalog`); `TASK-15-42-02` replaces the dead synthetic chat picker overlay with PAK-backed `KUiFaceSelector` (`0xd210026c`) and `玩家交互动作界面.ini` (`0xce713405`).

### 4.2 Voice Chat Refutation (RE Rule 1 + Rule 8)

- **Verdict:** **Refuted** — `0` hits across `z_unpacked.exe` AND all client `.exe`/`.dll` files in `D:\Games\Volam\Client-2021-Offline-Original\` for `KUiVoice`, `DirectSoundCapture`, `waveInOpen`, `语音` (GBK + UTF-16LE), `麦克风` (GBK), `voicechat`.
- Legacy JX2-2021 has no voice chat subsystem; zero tasks created for voice chat.

---

## Addendum (2026-12-25)

Live PAK extraction (`cargo run -q -p jx2-vfs --bin pak_hash_audit -- "D:\Games\Volam\Client-2021-Offline-Original" ...` + UCL NRV2B-8 dump) and `objdump -d -M intel` on `z_unpacked.exe` (`0x6775c0..0x677680`, `0x70bc70..0x70bd30`) established two corrections to §3.1 and §4.1:

1. **`\ui\第三版\玩家交互动作界面.ini` (`0xce713405`, `ui.pak` offset `541028`, 284 B) is a cancel-interaction button, NOT a motion picker layout.**
   - Sections: `[Main]` `(380,500,36,36)` and `[btnClose]` `(0,0,36,36)` with `$Tip` (TCVN3) `"hiện đang trạng thái tương tác, hãy hủy trạng thái trước"`. Loaded at `0x70bca0` (`z_unpacked.exe`) as a floating cancel button (`C2S 0x3f` `send_interactive_clean`) while an interactive 2-player motion is active.
   - `BtnZhiTiDongZhuo` does **not** open `0xce713405` as a picker grid. `KUiPlayerBar` (`0x6775eb`) loads `\ui\肢体动作大全.ini` (`0x5f81df5e`, `ui.pak`, 1,093 B, 25 `[Button0]..[Button24]` entries) directly to build a dynamic gesture popup menu.
2. **`\settings\npcres\情绪互动动作表.txt` (`0x84453009`) is absent from `package.ini`-mounted archives.**
   - `pak_hash_audit` against shipped `package.ini` returns `0x84453009 missing`. Linear scan of all `data/*.pak` shows `0x84453009` exists only in unmounted `settings.pak` (2,180 B, 60 data rows) and `shiina.pak` (2,178 B, 60 data rows). `EmoteCatalog` consumers must tolerate `emotion_actions` being empty when only `package.ini` archives are mounted.
   - All other §4.1 emote tables (`0x02a39b43` `update_c.pak` 10,810 B shadowing `ui.pak` 10,639 B; `0x5f81df5e` `ui.pak` 1,093 B; `0xca5da844` `ui.pak` 26,504 B) and `KUiFaceSelector` (`0xd210026c`, `ui.pak`, 831 B: `[wndMain]` `290,432,277,106`, `ColumnCount=11, Row=4, BtnWidth=20, BtnHeight=20, IndentH=9, IndentV=7, Interval=4, ShowPicCount=84`, `[Obj]` `6,4,20,20`, paging buttons `[btnJianTouShang]` `223,76,26,26` and `[btnJianTouXia]` `245,76,26,26` overlapping by 4 px and over row 3 cols 9–10) are present and readable via `package.ini`.

---

## Addendum 2026-12-28 — TASK-17-12-02 Implementation Notes

Non-critical implementation decisions recorded during `TASK-17-12-02`:

1. **`CHAT_PANEL_LEFT_INI_HASH` (`0x181bce67`) vs historical filename label:** GBK byte hashing (`hash_bytes` over CP936) confirms `0x181bce67` is the PAK hash of `\ui\第三版\消息集合面板_左.ini` (whereas `\ui\第三版\消息集合面板_右.ini` hashes to `0xd0d93fcd`); earlier evidence docs (`chat-commands-itemlinks-and-news.md` §1.2, §3.2 above) labeled `0x181bce67` as `_右.ini`, but the left-panel INI hash `0x181bce67` does carry the verified `[Gần]..[Mặc định]` sections and `SendMsgInterval` values in §1.2.
2. **`load_channel_intervals` comment handling:** In addition to `//` inline comments, lines starting with `;` are skipped as INI comments.
3. **Live vitals mana recovery in `request_chat_send` tests:** Local mana (`entity.vital_sync.mana`) is updated via `S2C 0x34` (`NpcTagValueSync`) tag `0x17` rather than `S2C 0x32` (`PlayerAttrSync`), which drives cooldown/skill attributes; the `InsufficientMana` allowed-path test feeds `NpcTagValueSync { npc_id, pairs: [(0x17, 800)] }`.
4. **`cargo fmt --all -- --check` environment limit (Windows `os error 206`):** On this Windows workspace, `cargo fmt --all -- --check` fails to invoke `rustfmt` with `The filename or extension is too long. (os error 206)` due to workspace-wide crate argument length. Scoped `cargo fmt -p jx2-social -p jx2-app -- --check` passes cleanly with exit code 0.



## Addendum 2026-12-29 — TASK-15-42-02 Non-Critical Implementation Decisions

Non-critical implementation choices made during `TASK-15-42-02`:

1. **Face/gesture cell activation on left `MouseDown` vs paging/`btnClose` on widget script (`MouseUp`):**
   - *Choice:* `handle_face_selector_click` (on face cells) and `handle_gesture_popup_click` run once per left `MouseDown` in the `MouseDown { button: MouseButton::Left, .. }` `if / else if` chain immediately before `hit_channel_tab` in `handle_input_inner`, without early `return` so pre-chain cleanup (`clear_pending_skill_drag`, `active_item_link_tooltip.take()`), F5/F11 hit-tests (while `0xd210_026c` is still open), the post-`match` tail, and `handle_world_ui_scripts` still run, while the `else if` chain from `hit_channel_tab` onward is skipped on a handled overlay click; `apply_chat_button_action` sets `result.consumed = true; result.redraw = true;` so the click does not fall through to world left-click. `handle_face_selector_click` returns `None` over `btnJianTouShang`/`btnJianTouXia` so `DawnUiShell` dispatches their bound scripts on `MouseUp`, and `btnClose` on `0xce71_3405` sits over a `36×36` interior point so `ButtonInteraction` dispatches `SCRIPT_INTERACT_CANCEL`.
   - *Alternatives considered:* Deferring all face-cell handling to post-`handle_with` `MouseUp` (breaks when `InputEdit` holds focus: `EditInteraction` blurs on `MouseDown` with an empty `TextCommitted` and `DawnUiShell` press capture diverges between down and up targets, preventing activation on `MouseUp`), or handling it in a separate pre-`match` block with early `return result;` (skips cleanup, post-`match` tail, and chat script dispatch).
   - *Rationale:* Avoids split `MouseDown`/`MouseUp` capture between `InputEdit` focus blur and `PENETRABLE` root interior, while preserving native DawnUiShell button script flow for paging and cancel controls.
2. **Face cell sprite rendering & gesture popup label visibility:**
   - *Choice:* `draw_face_selector_overlay` draws each cell's highlight quad + `SpriteKey::new(jx2_vfs::hash_bytes(&face.spr_raw), 0)` when `spr_raw` is non-empty and falls back to `push_text` of `face.text` otherwise. `draw_gesture_popup_overlay` uses a 5-column grid (`86×22` cells) above the toolbar inside `panel_clip`, drawing `hash_bytes(&entry.spr_raw)` (16×16 icon, when non-empty) and always emitting the resolved label (`entry.tip` -> `emotion_action(action_index).desc_name` -> `format!("/emote {}", entry.action_index)`) via `push_text`.
   - *Alternatives considered:* Sprite-only gesture cells without text labels (untestable via `draw_list.texts()` lookup named in Step 4 and invisible when gesture `.spr` entries are missing, as in `Button0`).
   - *Rationale:* Satisfies both sprite-backed rendering and text-label observability, and tolerates empty `EmoteCatalog::emotion_actions` when only `package.ini` PAKs are mounted.

## 2026-12-29 addendum — GM send policy

`KUiPlayerBar::OnSend` in the JX2-VIP-2022 unpacked client checks the GM prefix first (VA `0x00677151..0x006771f6`). GM messages require `?` or `[gm]`, and other channels reject `?gm`. The next block (`0x006771f7..0x00677219`) skips `CheckText` only for GM (`IsThisChannel(ebx, 4)`). Whispers still pass through the filter. This explains why the shipped `@+gm` rule must allow `?gm heal` on GM.

Observed in the clarification disassembly. Reproduce with `objdump -d -Mintel --start-address=0x00677151 --stop-address=0x00677230 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`).
