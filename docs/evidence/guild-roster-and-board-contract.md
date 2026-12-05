# Evidence: Guild Roster (`95 B`), Rule/Notice Boards, `BaseInfo` Fields, and Bulk Event Log (`C2S 0x48` / `S2C 0x62`)

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Archives:** `D:\Games\Volam\Client-2021-Offline-Original\data\ui.pak` (`帮会主界面.ini` hash `0xf428b83a`, `2,594` B; `帮会成员列表面板.ini` hash `0xc568dd1f`, `6,953` B)
- **Date:** 2026-12-05
- **Confidence:** observed (`z_unpacked.exe` `CTongRetProcessor` `0x005a1fb0` + UI consumers `0x006d21c0..0x006d3590`, `0x0077ab80..0x0077e800` + extracted PAK INIs); derived only in §6 Rust seam summary
- **Reproduce:** `C:\msys64\ucrt64\bin\objdump.exe -d --start-address=0x005a39a0 --stop-address=0x005a3eb0 "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"`
- **Used by:** [Task-17-07](../tasks/FEAT-17/Task-17-07.md), [Task-17-08](../tasks/FEAT-17/Task-17-08.md), [Task-17-09](../tasks/FEAT-17/Task-17-09.md)

---

## 1. `S2C 0x62` Sub `0x28` (`BaseInfo`, Fixed `107` B) Exact Field Mapping (Observed)

Resolves `party-guild-screen-contract.md` Guild `U-2` (`0x005a5760..0x005a5906` -> `CDC 0x5e` -> `0x006d2620`):

| Packet Offset | Size | Type | Local Struct Offset (`-0x58(%ebp)`) | Verified UI / Core Consumer & Meaning |
| :---: | :---: | :---: | :---: | --- |
| `+0x06` | `32` | `char[32]` | `+0x00` | `tong_name` (`[KNpc + 0x214]`, header text `+0x1a0` in `KUiTongManageMain`) |
| `+0x26` | `32` | `char[32]` | — | `duty_title` (`[KNpc + 0x238]`) |
| `+0x46` | `4` | `u32` | `+0x20` | `role_slot_index` (`1..=20`, clamped to `1` if `0` at `0x006d262d`; `[CMemberTongInfo]` duty slot) |
| `+0x4a` | `4` | `u32` | `+0x24` | `member_right_flags` (`0x005a58d7 -> 0x005a5cf0`) |
| `+0x4e` | `4` | `u32` | `+0x28` | `member_population` (`0x006d2689 -> 0x00bc569c`, same global written by `CDC 0x63` `Population` at `0x006d2244`) |
| `+0x52` | `1` | `u8` | `+0x2c` | `tong_flag` / `camp` (`[KNpc + 0x260]`, `0x006d2692 -> 0x00bc56a0`) |
| `+0x53` | `4` | `u32` | `+0x30` | `active_tab_or_duty_rank` (`0x006d2678 -> 0x008fdbdc`) |
| `+0x57` | `4` | `u32` | `+0x34` | `tong_figure` (`[KNpc + 0x25c]`, `0x006d2680 -> 0x008fdbe0`) |
| `+0x5b` | `4` | `u32` | `+0x38` | `manage_status_flags` (`0x006d269a -> 0x00bc5664`, arg 1 to `KUiTongManagePad` `0x0077e770`) |
| `+0x5f` | `4` | `u32` | `+0x3c` | `tong_level` (`1..=10`, `0x006d26a2 -> 0x00bc5668`, arg 2 to `0x0077e770` at `0x0077e7c6`) |
| `+0x63` | `4` | `u32` | `+0x40` | **`cash` (`txtTongCash`)** (`0x006d26c7 -> 0x00778bc0` writing `[KUiTongMemberListPad + 0x2d80]`, initialized as `"txtTongCash"` at `0x0077ac6d`) |
| `+0x67` | `4` | `u32` | `+0x44` | **`personal_liveness` (`txtLiveness`)** (`0x006d26ab` / `0x006d270b -> 0x00778be0` writing `[KUiTongMemberListPad + 0x33fc]`, initialized as `"txtLiveness"` at `0x0077ac7e` = `"Tích cực cá nhân:"`) |

---

## 2. Two-Step Relay List Pull & `C2S 0x48` Read Queries (`0x005a46c0`, `0x006d2730`, Observed)

Resolves `party-guild-screen-contract.md` Guild `U-3` request/pull handshake:

1. **Client Query Requests (`C2S 0x48`, envelope `[0x48, wLen:u32 LE, sub:u8, ...]`):**
   - `sub 0x03` (`c2sGetTongList`, fixed **`12` B**, `wLen = 11`): `+0x06 u8 rank_kind` (`1..=6`), `+0x07 u8 reserved` (`0`), `+0x08 u16 start_index` (`0`), `+0x0a u16 count` (`30` = `0x001e`, `0x006d2757..0x006d2786`).
   - `sub 0x04` (`c2sGetTongRule`, fixed **`6` B**, `wLen = 5`): empty body.
   - `sub 0x05` (`c2sGetTongPostInfo`, fixed **`6` B**, `wLen = 5`): empty body.
   - `sub 0x1d` (`c2sGetEventMsg`, fixed **`6` B**, `wLen = 5`): empty body.
2. **Relay Ready Notification (`S2C 0x62 sub 0x08`, fixed `11` B, `wLen = 10`, `0x005a46c0`):**
   - Layout: `+0x06 u8 list_kind` (`1..=6` = member roster ranks, `8` = guild rule, `9` = guild notice/post, `10` = tong info list, `11` = city list), `+0x07 u32 list_id`.
   - Client immediately replies with **`C2S 0x48 sub 0x06`** (`c2sGetListOperatorID`, fixed **`11` B**, `wLen = 10`: `+0x06 u8 list_kind`, `+0x07 u32 list_id`, `0x00559910`) to pull the cached payload from `SO2GameSvrD` (`0x00830d84`).

---

## 3. `S2C 0x62` Sub `0x05` Member Roster Page (`95` B Stride, Observed)

Disassembled at `0x005a39a0..0x005a3d1f` (`CDC 0x5b` -> `0x006d3500` -> `KUiTongMemberListPad` `0x0077caf0`):

- **Header (`18` B before entries):**
  - `+0x00`: `0x62`
  - `+0x01..+0x05`: `u32 wLength` (`total_len - 1`)
  - `+0x05`: `0x05`
  - `+0x06`: `u8 rank_kind` (`1`=Master cap `1`, `2`=ViceMaster cap `1`, `3`=Director/Elder cap `4`, `4`=Manager cap `21`, `5..=6`=Member cap `30` per page; `0x005a3b4b..0x005a3b9a`)
  - `+0x07..+0x0a`: `u8[3]` header pad
  - `+0x0a..+0x10`: `u8[6]` list metadata (`total_count` / `start_index`)
  - `+0x10..+0x12`: `u16 entry_count`
- **Repeated Member Entry (`pkt + 0x12 + i * 95`, exact stride `0x5f` = `95` B at `0x005a3cf3`):**

| Entry Offset | Size | Type | Copied To (`88` B UI Struct) | Meaning (`0x005a3be2..0x005a3cea`, `0xc568dd1f`) |
| :---: | :---: | :---: | :---: | --- |
| `+0x00` | `32` | `char[32]` | `+0x00` | `name` (NUL-terminated TCVN3) |
| `+0x20` | `32` | `char[32]` | `+0x20` | `title` (duty/custom title, NUL-terminated TCVN3) |
| `+0x40` | `1` | `u8` | `+0x40` | `sex_or_route` (faction/route filter column) |
| `+0x41` | `1` | `u8` | `+0x41` | `online` (`!= 0` online `Color=246,246,246`; `0` offline `OffLineColor=140,140,140`) |
| `+0x42` | `1` | `u8` | `+0x42` | `level` (`BtnLevel` sort column) |
| `+0x43` | `4` | `u32` | `+0x44` | `join_time` |
| `+0x47` | `4` | `u32` | `+0x48` | `weekly_liveness` (`FilterItemName_1` = `"Tích cực tuần"`) |
| `+0x4b` | `4` | `u32` | `+0x4c` | `contribution` (`TextGXD` column) |
| `+0x4f` | `4` | `u32` | `+0x50` | `salary_or_score` |
| `+0x53` | `8` | `u8[8]` | *(unread)* | Reserved server fields |
| `+0x5b` | `4` | `u32` | `+0x54` | `last_logout_or_id` |

- **`S2C 0x62 sub 0x32` (`Liveness`, fixed `42` B, `wLen = 0x29`, `0x005a5420`):** `+0x06 char[32] member_name`, `+0x26 u32 liveness` — updates matching member's `weekly_liveness` (and local `personal_liveness` when `member_name == local_player_name`).

---

## 4. `S2C 0x62` Subs `0x06`, `0x07`, and `0x34` (Rule, Notice Board, Bulk Event Log, Observed)

Resolves `party-guild-screen-contract.md` Guild `U-3` boards and `U-4` bulk events:

1. **Guild Rule (`S2C 0x62 sub 0x06`, variable, `0x005a3d40..0x005a3dec` -> `CDC 0x5c` -> `0x006d2200`):**
   - `+0x06 u16 len_plus_5`, `+0x08..+0x0d u8[5]` metadata, `+0x0d..+0x0d+(len_plus_5 - 5)` TCVN3 rule string (`len_plus_5 >= 5`; empty when `<= 5`). Stored into `0x00bc58e1`.
2. **Guild Notice / Post (`S2C 0x62 sub 0x07`, variable, `0x005a3df0..0x005a3ec0` -> `CDC 0x5d` -> `0x006d21c0`):**
   - `+0x06..+0x0d u8[7]`, `+0x0d u8 has_post`: if `has_post == 0`, clears notice board; if `has_post > 0`, reads `+0x0e..+0x12 u8[4]`, `+0x12 u8 text_len`, `+0x13..+0x13+text_len` TCVN3 notice string. Stored into `0x00bc56e0`.
3. **Bulk Event History (`S2C 0x62 sub 0x34`, fixed `5,210` B, `wLen = 0x1459`, `0x005a52d0..0x005a5350` -> `CDC 0x6a`):**
   - `+0x06 u32 count` (clamped `<= 20`), `+0x0a` array of `20` fixed **`260`-byte (`0x104`)** entries: `+0x00 u32 timestamp_or_id`, `+0x04 char[256] message` (`10 + 20 * 260 = 5,210` bytes). Triggered on demand by `C2S 0x48 sub 0x1d`.

---

## 5. `KUiTongManageMain` (`0xf428b83a`) & `KUiTongMemberListPad` (`0xc568dd1f`) Widgets (Observed)

- `KUiTongManageMain` (`0xf428b83a`) defines top-level tab buttons `BtnTongMainPad_0` (Overview/Board), `BtnTongMainPad_1` (Members, hosting `KUiTongMemberListPad` at `+0x102c0`), `BtnTongMainPad_2` (`Quản lý`, hosting `KUiTongManagePad` at `+0x15648`), `BtnTongMainPad_3` (Diplomacy/Events).
- `KUiTongMemberListPad` (`0xc568dd1f`) defines `[ListMember]` (`8, 30, 555x240`, `Color=246,246,246`, `OffLineColor=140,140,140`, `SelColor=245,230,100`), sort buttons `BtnName`, `BtnLevel`, `BtnTitle`, `TextGXD`, online toggle `BtnOnLine` (`9, 280, 15x15`), `TxtTongMemberCount`, `txtTongLevel`, `txtTongCash`, `txtLiveness`, and `BtnRefresh` (`NormalRefreshInterval=60000` ms, `"Không thể làm mới nhiều lần, xin đợi 1 phút!"`). Clicking a member row (`0x00779f2d`) invokes `InputNameMsg` (`0x00675880`) to whisper.

---

## 6. Rust Ownership Seam (Derived)

- Local guild identity (`tong_name`, `tong_title`, `tong_name_id`, `tong_figure`, `tong_flag`) remains exclusively on local `WorldEntity` (`jx2-world`).
- `jx2-protocol` extends `S2cTongBaseInfo`, `S2cNewTongHandler` (`MemberList`, `RuleText`, `PostNoticeText`, `RelayListReady`, `MemberLiveness`, `AllEvents`), and `C2sNewTongHandler` (`QueryMemberList`, `QueryRule`, `QueryNotice`, `FetchRelayList`, `QueryAllEvents`).
- `GuildStore` (`jx2-social`) owns the rank-keyed roster cache, `rule_text`, `notice_text`, `personal_liveness`, and 20-entry `recent_events`; `GameSession` automatically emits `C2S 0x48 sub 0x06` when `RelayListReady` arrives; `jx2-screens` renders the Member Roster, Rule/Notice boards, and Event Log tabs inside `KUiTongManageMain`.


---

## Addendum (2026-12-05): `0xf428b83a` Tab Ownership & `0xc568dd1f[TextGXD]` Correction

- **Correction to §5 line 95 (`ui.pak` verified, see `kui-legacy-skin-widget-bindings.md:350-364`):**
  - `BtnTongMainPad_0` -> `0x1dd8769d` (`KUiTongMemberTreePad`): hosts `TreeMember`, `MsgBox` (Notice), `BtnUpdateMsg` (PostNotice), `BtnTongKick`, `BtnTongExit` (Leave), `TxtTongMemberCount`.
  - `BtnTongMainPad_1` -> `0xc568dd1f` (`KUiTongMemberListPad`): hosts `ListMember`, `BtnName`, `BtnLevel`, `BtnTitle`, `BtnFaction`, `Filter_listFilter`, `BtnOnLine`, `BtnRefresh`, `TxtTongMemberCount`, `txtTongLevel`, `txtTongCash`, `txtLiveness`.
  - `BtnTongMainPad_2` -> `0x311672b3` (`KUiTongManagePad`): hosts `MsgBox` (Rule), `BtnUpdateMsg` (UpdateRule), `BtnUpdateLimit`, `TxtTongManageLimit_0..11`.
  - `BtnTongMainPad_3` -> `0x8ab9408f` (`UiTongTotem`): hosts `TotemView`, `MsgList`, `BtnChangeTotem`, `BtnShop`.
- **Correction to §5 line 96:** `0xc568dd1f[TextGXD]` has dangling `._Parent=AttributePad` and static `$PrefixText="Độ cống hiến cá nhân:"` (`$Text="0"`) and is **not** a sort button (it remains hidden in Rust). `KUiTongMemberListPad::Initialize` (`0x0077ab80..0x0077ad50`) column buttons are `BtnName`, `BtnLevel`, `BtnTitle`, and `BtnFaction`.
