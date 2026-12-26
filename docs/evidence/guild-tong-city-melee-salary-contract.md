# Evidence: Guild (Tong), City, Melee, Salary & Totem Contract (`R-12B`)

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` (`settings.pak`, `settings_c.pak`, `shiina.pak`, `ui.pak`); workspace HEAD `7bd66af`.
- **Date:** `2026-12-16`
- **Confidence:** `observed` (disassembly of `z_unpacked.exe`, RTTI vtable/INI recovery, PAK extraction via UCL NRV2B-8, Rule 8 loose/PAK absence verification, and Rust source inspection).
- **Reproduce:** `objdump -d -M intel` on `0x00559b80..0x00559cf0` (`C2S 0x48` `0x1c`/`0x0b`), `0x0055a220..0x0055a2c0` (`0x14`), RTTI vtable scan for all 12 screens + `UiTongTotem`/`KUiTongBox`, plus PAK extraction of `\settings\tongsetting\tongtotem.txt` (`0xef4d02bb`) and `\ui\第三版\jbz.ini` (`0xa6b25939`).
- **Used by:** `R-12B`, `TASK-17-13-01`, `TASK-17-13-02`, `TASK-15-43-01`.

---

## Claim Validation Summary (`R-12B` Guild Slice)

| Claim | Verdict | Key evidence anchors |
| :--- | :--- | :--- |
| 1 — `parse_tong_totem_tsv` 0 callers; `GuildSubOverlay` lacks `WndEdit` & `tongtotem.txt` projection | **Confirmed** | `\settings\tongsetting\tongtotem.txt` (`0xef4d02bb`, 457 B, 8 cols, 10 rows `1..=10`) matches `TongTotemEntry`/`parse_tong_totem_tsv` (`guild.rs:31`) 100%; `GuildStore::set_totem_catalog` (`guild.rs:414`) 0 prod callers; `GuildSubOverlay` (`host/guild.rs:489-512`) has 0 `WndEdit` inputs & 0 totem projection |
| 2 — `AppointMember` `right_mask_a/b` & `ModifyMemberTitle` `Sub1c` params unverified | **Confirmed / Resolved (`U-5`/`U-6`)** | `0x0b` `0x00559c40` 150 B (`4×32 B` strings + `4×u32`); `0x1c` `0x00559b80` 78 B (`2×32 B` strings + `2×u32` at `+0x46`/`+0x4a`); `0x14` `0x0055a220` / `0x15` `0x0055a370` 5-byte entry records verified against client + `SO2GameSvrD 0x00832ff0` |
| 3 — `list_kind 10/11` unwired, `DismissTong`/`TransRes*` rejected, `S2C 0x78` orphaned | **Confirmed** | `pending_relay_lists` (`guild.rs:697-703`) & `ParityS2cEvent::TongBaseRefresh` (`S2C 0x78`, `game_session.rs:5295`) have 0 prod consumers; `DismissTong` (`0x11`) & `TransRes*` (`0x16`/`0x17`) confirmed 20 B server NO-OP stubs (`party-guild-screen-contract.md` §3.4B) |
| 4 — 12 legacy Guild screens & `ROOM_GUILD_BOX = 19` 0% implemented | **Confirmed / Corrected** | 7 Tong screens + `UiTongTotem` present in `ui.pak`; 4 screens absent from all 15 PAKs + loose disk (RE Rule 8); `KUiJbz` is Tụ Bảo Trai (IBShop), not Guild; `KUiTongBox` has 0 RTTI hits; `ROOM_GUILD_BOX = 19` (`inventory.rs:19,228`) |

---

## 1. `tongtotem.txt` & `GuildSubOverlay` (Claim 1 — Confirmed)

| Artifact / Symbol | Observed value | Rust anchor & gap |
| :--- | :--- | :--- |
| `\settings\tongsetting\tongtotem.txt` | 32-bit hash `0xef4d02bb`, `457` B (PAK extraction via UCL NRV2B-8 from `settings.pak`/`shiina.pak`); header `ID, Name, ShopLevel, Templete, OffsetX, OffsetY, Scale, CashCostPerWeek` (8 columns); `10` totem rows `1..=10` | `parse_tong_totem_tsv` (`crates/jx2-social/src/guild.rs:31`) parses all 8 columns into `TongTotemEntry` (`guild.rs:18-27`) **100%**; **0 production callers** (only `guild_chat_party_parity_tests.rs:30,49`) |
| `GuildStore::set_totem_catalog` | `crates/jx2-social/src/guild.rs:414-420` stores `totem_catalog: Vec<TongTotemEntry>` (preserved across `clear_telemetry` at `:774`) | **0 production callers**; `GuildPanelView` (`guild.rs:150-176`) does not expose `totem_catalog`/`totem_id`/`totem_param`/`totem_materials` |
| `GuildSubOverlay` | `crates/jx2-screens/src/host/guild.rs:489-512` enum `None, Create, Appoint, Demise, Title, Operation, Permissions, Salary, Totem` + `GuildUiState` draft fields (`draft_tong_name`, `draft_faction_or_title`, `draft_declaration`, `draft_target_name`, `draft_title`, `draft_duty`, `draft_right_mask`, `draft_amount`, `draft_treasury_withdraw`, `draft_totem_btn_id`, `~:505-523`) | **0 `WndEdit` inputs** bound to `GuildSubOverlay` draft fields and **0 `tongtotem.txt` projection** in `host/guild.rs`/`host.rs`; overlay draws synthetic boxes (`guild_sub_overlay_buttons`, `draw_button_box`) only |

---

## 2. `C2S 0x48` `0x0b` / `0x1c` / `0x14` Payloads (`U-5` / `U-6`, Claim 2 — Confirmed)

All `C2S 0x48` (`C2sNewTongHandler`) frames use `VariableU32AtOffset1` framing: `+0x00 0x48`, `+0x01..+0x04 wLen:u32_le` (`total_len - 1`), `+0x05 sub_cmd:u8`.

| Sub | Symbol / Client VA | Exact wire layout | Rust codec / domain anchor |
| :--- | :--- | :--- | :--- |
| `0x0b` | `AppointMember` (`c2sAppointMember` srv `0x00831d8e`; client `0x00559c40`) | Fixed **150 B** (`wLen = 0x95 = 149`): `+0x06 name_a[32]`, `+0x26 name_b[32]`, `+0x46 old_title[32]`, `+0x66 new_title[32]`, `+0x86 duty:u32` (`param1`), `+0x8a prev_duty:u32` (`param2`), `+0x8e right_mask_a:u32` (`param3`), `+0x92 right_mask_b:u32` (`param4`) | `C2sTongSub0bPayload` (`chat.rs:1458-1467`), `Sub0b` encode (`chat.rs:1694-1708`), `GuildActionRequest::AppointMember` (`guild.rs:223-235`); `right_mask_a/b` are the two `u32` right bitmasks (`param3`/`param4`), resolving the `U-5` TODO |
| `0x1c` | `ModifyMemberTitle` (`c2sMemberTitleModify` srv `0x00831b6c`; client `0x00559b80`) | Fixed **78 B** (`wLen = 0x4d = 77`): `+0x06 member_name[32]`, `+0x26 new_title[32]`, `+0x46 param1:u32`, `+0x4a param2:u32` | `C2sTongSub1cPayload` (`chat.rs:1470-1475`), `Sub1c` encode (`chat.rs:1746-1752`), `GuildActionRequest::ModifyMemberTitle` (`guild.rs:269-276`); `param1`/`param2` sit at `+0x46`/`+0x4a`, resolving the `U-5` TODO |
| `0x14` | `PutResToTong` (`c2sPutResToTong` srv `0x00832ff0`; client `0x0055a220`) | `[0x48, u32 len, 0x14, 0x00, repeated (u32 amount, u8 res_type)]` — exact byte layout verified client + server: `+0x00 0x48`, `+0x01..+0x04 wLen = 6 + 5*count`, `+0x05 0x14`, `+0x06 count:u8` (`1..=2`), `+0x07 + i*5 { res_type:u8, amount:u32_le }` (`0x55a2ab..0x55a2b2` copies packed `{res_type:u8, amount:u32}`; server `0x83312e`/`0x833157` reads `res_type` at `+0x00`, `amount` at `+0x01`, enforces `res_type in {0,1}` and `amount <= 0x4c4b40` = `5_000_000`) | `C2sNewTongHandler::Sub14 { entries: Vec<(u8, u32)> }` (`chat.rs:1533-1535`), `encode_tong_entries` (`chat.rs:1969-1987`), `validate_treasury_entries` (`guild.rs`); paired `0x15` `GetResFromTong` (`0x0055a370`) has the identical record layout |
| `0x15` | `GetResFromTong` (`c2sGetResFromTong` srv `0x00833298`; client `0x0055a370`) | Same variable layout with sub `0x15` (`+0x05 0x15`), `count:u8` at `+0x06`, `count × 5`-byte `{res_type:u8, amount:u32_le}` records | `C2sNewTongHandler::Sub15 { entries }`, `GuildActionRequest::GetResFromTong` (`guild.rs` `~:1017-1028`) |

Server NO-OP confirmations (`party-guild-screen-contract.md` §3.4B):

- `0x11` `DismissTong` (`c2sDismissTong` `0x00832bae`, 20 B, `leave; ret` at `0x00832bc0`).
- `0x16` `TransResTongToCity` (`c2sTransResTongToCity` `0x00833574`, 20 B, `leave; ret` at `0x00833586`).
- `0x17` `TransResCityToTong` (`c2sTransResCityToTong` `0x00833588`, 20 B, `leave; ret` at `0x0083359a`).

Rejecting `DismissTong`/`TransRes*` in `validate_guild_action_packets` (`guild.rs:1015,1036,1039`) as `GuildActionError::Unsupported` with zero packets matches the 2021 server.

---

## 3. `list_kind 10/11`, `S2C 0x78` & Server Stubs (Claim 3 — Confirmed)

| Seam | Observed state | Owner / disposition |
| :--- | :--- | :--- |
| `S2C 0x62 sub 0x08` `RelayListReady` (`list_kind 10/11`) | `GuildStore::apply_telemetry_or_notice` pushes `(list_kind, list_id)` into `pending_relay_lists` (`guild.rs:697-703`); `GameSession::feed_network_frame` (`game_session.rs:5072-5073`) auto-pulls only `list_kind in 1..=6 | 8 | 9` via `C2sNewTongHandler::FetchRelayList`, leaving `10` (tong info directory) and `11` (city list) un-pulled with **0 production consumers** of `pending_relay_lists()`/`take_pending_relay_lists()` | `R-06A` `TASK-05-17` owns raw `S2C 0x62` sub-commands & auto-pull trigger; `R-12B` `TASK-17-13-01` owns `list_kind 10/11` domain/UI consumption & pull wiring |
| `S2C 0x78` `TongBaseRefresh` | Decoded as 1-byte `S2cTongBaseRefresh` (`chat.rs:2014`, client `0x004e2940`); `game_session.rs:5295-5299` pushes `ParityS2cEvent::TongBaseRefresh` to `parity_s2c_events`; **0 production consumers** in `jx2-screens` (`host/guild.rs`/`host.rs`) | `TASK-17-13-01` wires refresh (`request_initial_guild_sync()`/base refresh) on `TongBaseRefresh`; `TASK-15-43-01` consumes refresh epoch |
| `C2S 0x48` `0x11` `DismissTong` & `0x16`/`0x17` `TransRes*` | Confirmed 20-byte server NO-OP stubs in `SO2GameSvrD` (`party-guild-screen-contract.md` §3.4B): `0x00832bae` (`leave; ret` `0x00832bc0`), `0x00833574` (`0x00833586`), `0x00833588` (`0x0083359a`) | Rejecting them (`guild.rs:1015,1036,1039`) matches the 2021 server; keep `GuildActionError::Unsupported` and emit zero packets |

---

## 4. Complete 12-Screen + `ROOM_GUILD_BOX = 19` Census (Claim 4 — Confirmed / Corrected)

### 4.1 Present in `ui.pak` (7 Tong screens + `UiTongTotem`)

| Class | Vtable VA | PAK INI (`\ui\第三版\`) & 32-bit hash | Notes |
| :--- | :--- | :--- | :--- |
| `KUiTongMelee` | `0x8968cc` | `帮派大乱斗排名.ini` (`0x8f82d309`) | Guild Melee ranking screen |
| `KUiTongCreateSheet` | `0x894b44` | `帮会创建单.ini` (`0xc8c1573c`) | Guild creation form (`Open("tongcreate")`) |
| `KUiTongCreateConfirm` | `0x893104` | `帮会创建确认单.ini` (`0xee5d918d`) | Guild creation confirm modal |
| `KUiTongAttributes` | `0x8931d4` | `帮会属性查看单.ini` (`0xf9b89e74`) | Guild attributes viewer |
| `KUiTongMember` | `0x89de6c` | `帮会结构面板.ini` (`0x1dd8769d`), `帮会成员列表面板.ini` (`0xc568dd1f`), `帮会权限管理面板.ini` (`0x311672b3`) | 3 member/permission panel layouts |
| `UiTongTotem` | `0x89e3dc` | `帮会图腾面板.ini` (`0x8ab9408f`) | Totem panel projecting `tongtotem.txt` |
| `KUiTongGetString` | `0x89e554` | `输入字串界面2.ini` (`0x64efb63d`) | String input modal |
| `KUiTongUpdateTitleName` | `0x893054` | `帮会名称修改单.ini` (`0x3d9b1bbc`) | Guild name/title rename modal |

### 4.2 Absent from All 15 PAKs & Loose Disk (RE Rule 8 Double-Negation)

| Class | Vtable VA | Expected INI | Verification |
| :--- | :--- | :--- | :--- |
| `KUiCityManager` | `0x894084` | `城市管理界面.ini` | 0 hits across all 15 `data/*.pak` archives and loose disk (ASCII/GBK filename + 32-bit hash scan) |
| `KUiTongSalary` | `0x893f74` | `帮会发钱界面.ini` | 0 hits across all 15 `data/*.pak` archives and loose disk |
| `KUiTongAssignBox` | `0x894a34` | `帮会职位任命.ini` | 0 hits across all 15 `data/*.pak` archives and loose disk |
| `KUiTongAssignTitle` | `0x89e5b4` | `帮会指派称号.ini` | 0 hits across all 15 `data/*.pak` archives and loose disk |

### 4.3 Misclassification Correction (`KUiJbz`)

`KUiJbz` (`vt 0x890a90`) loads `\ui\第三版\jbz.ini` (`0xa6b25939`, 3,960 B). Its controls `btnStartFree` / `btnStartIB` / `btnStartIB10` and label `"Số lần dùng Thiên Kiều Lệnh"` belong to **Tụ Bảo Trai** (IBShop treasure draw), **not** a Guild/Tong screen; remove it from the Guild screen list.

### 4.4 Guild Storage (`ROOM_GUILD_BOX = 19`)

- `KUiTongBox` has **0 RTTI hits** in `z_unpacked.exe` (no dedicated Guild storage window class exists).
- Guild storage reuses the storage container UI/flow with inventory room **`ROOM_GUILD_BOX = 19`** (`crates/jx2-item/src/inventory.rs:19,228`, `5×12` grid already present in `default_profile_rooms`).
- Wiring `ROOM_GUILD_BOX` into `GameSession` item/storage flow is owned by `TASK-17-13-02`; PAK-backed Tong sub-screens & `UiTongTotem` (`0x8ab9408f`) are owned by `TASK-15-43-01`.
