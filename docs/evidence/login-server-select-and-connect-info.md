# Evidence: Startup Server-Select Order, `KUiConnectInfo` Status Modal, `connectings.ini` & Login Ergonomics

- **Binary / Artifacts:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - `D:\Games\Volam\Client-2021-Offline-Original\data\{shiina,update_c,ui,uimage}.pak` (`EopiVip.ini` mount order)
  - `D:\Games\Volam\Client-2021-Offline-Original\settings\connectings.ini`
- **Date:** 2026-12-07
- **Confidence:** `observed` (x86 disassembly of `z_unpacked.exe`, direct PAK INI/sprite extraction, Rust source inspection)
- **Reproduce:**
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x006599f0 --stop-address=0x0065b2b0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x0065fe80 --stop-address=0x00662cd0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
- **Used by:** [TASK-22-06](../tasks/FEAT-22/Task-22-06.md), [TASK-22-06-01](../tasks/FEAT-22/Task-22-06-01.md), [TASK-22-07A](../tasks/FEAT-22/Task-22-07A.md), [TASK-22-07B](../tasks/FEAT-22/Task-22-07B.md), [TASK-22-07-01](../tasks/FEAT-22/Task-22-07-01.md), [TASK-22-08A](../tasks/FEAT-22/Task-22-08A.md), [TASK-22-08B](../tasks/FEAT-22/Task-22-08B.md), [TASK-22-09](../tasks/FEAT-22/Task-22-09.md), [TASK-22-09-01](../tasks/FEAT-22/Task-22-09-01.md)

---

## 1. Legacy Startup & Pre-Game Screen State Machine (`z_unpacked.exe`)

| Class / Method | VA in `z_unpacked.exe` | Observed Legacy Behavior |
| :--- | :--- | :--- |
| `UiStart` | `0x00622fc0..0x00623015` | Opens `KUiLoginBackGround("Init")` (`0x6598f0`), `KUiLogo` (`0x659830`), then `KUiInit::OpenWindow(1, 1)` (`0x658de0`). |
| `KUiInit::OnClickButton` | `0x006589e0..0x00658a69` | If `LastSelRegion0 == -1` or `LoadLoginChoice() == -1`, opens **`KUiSelServer::OpenWindow()` (`0x661240`)**; else opens `KUiLogin::OpenWindow()` (`0x662840`). |
| `KUiSelServer::OnLogin` | `0x00660710..0x00660790` | Saves selected region/server (`0x65ff70`), opens **`KUiLogin::OpenWindow()` (`0x662840`)**, closes `KUiSelServer` (`0x65fe80`). |
| `KUiSelServer::OnCancel` | `0x00660190..0x006601aa` | Closes `KUiSelServer` (`0x65fe80`) and returns to `KUiInit` (`0x658de0`). |
| `KUiLogin::WndProc` | `0x006624a0..0x00662cc4` | **Both** `Cancel` (`0x6629de`) and `btnBackSvrSel` (`0x6629f4`) and `Esc` (`0x662823`) call `OnCancel` (`0x6618e0`), closing `KUiLogin` and opening **`KUiSelServer` (`0x661240`)**. |
| `KUiSelPlayer::OnCancel` | `0x0065d5e0..0x0065d5f1` | Closes `KUiSelPlayer`, disconnects `g_LoginLogic`, and opens **`KUiSelServer` (`0x661240`)**. |
| `KUiSelPlayer::OnOk` | `0x0065d503..0x0065d559` | Closes `KUiSelPlayer` and calls `KUiConnectInfo::OpenWindow(11, 11, 0, 0)` (`"Đang đăng nhập vào trò chơi..."`). |

- **Rust defects (`host.rs:1309-1318, 2721-2725, 2877-2927, 3004-3009`):**
  - `build_login_shell` opens `LEGACY_LOGIN_HASH` (`0x7676fac8`) directly on startup instead of `LEGACY_REALM_SELECT_HASH` (`0x2a89b2eb`, `KUiSelServer`).
  - `SCRIPT_REALM_CONFIRM` and `SCRIPT_REALM_CANCEL` both fall into `close_realm_select = true` over an already-open `LEGACY_LOGIN_HASH`.
  - `SCRIPT_LOGIN_CANCEL` sets `self.exit_requested = true` instead of returning to `KUiSelServer`.
  - `role_select_cancel` calls `return_to_login_on_disconnect(..., "")` returning to `KUiLogin` with `"DISCONNECTED: "` instead of `KUiSelServer`.

---

## 2. `KUiConnectInfo` Status Modal (`0x83a1ad7d`) & `\ui\Setting.ini` (`0x6fcaa162`)

- **Confirmed absent widget on `0x7676fac8` (`\ui\第三版\登陆.ini`):** Zero `StatusText` widget exists anywhere in `0x7676fac8`; `LoginScreen::sync_widgets` (`login.rs:286-292`) writes to `None`, making all status/error messages invisible in legacy PAK mode.
- **`KUiConnectInfo` (`\ui\第三版\登陆过程提示.ini`, hash `0x83a1ad7d`, `shiina.pak` off `0x195b759`, 2,220 B):**
  - `[Main]` `0,0,800x600`.
  - `[RuningImgBg]` `0,0,800x600`, `Image=\UImage\第三版\JOJO1\登陆界面\登陆信息提示窗.spr` (`0xae6b9ddd`, present in `shiina.pak` + `uimage.pak`), `LoginBg=Init`, `AutoAglin=1`.
  - `[Message]` **`Pos=234,293`, `Size=338,18`**, `Font=14`, `HAlign=1`, `VAlign=1` (uses `Pos`/`Size`, not `Left`/`Top`/`Width`/`Height`).
  - `[ConfirmBtn]` `340,344,119x21`, `Image=...\选服务器-取消.spr` (`0x8d750fa2`).
  - `[ContinueBtn]` `261,344,119x26` (`0x7f32cc23`), `[CancelBtn]` `420,344,119x26` (`0x8d750fa2`).
  - Delete/activation widgets that must stay hidden during normal connect/error modals: `DelRoleBgImg`, `DelRole`, `CancelDelRole`, `Password`, `RoleName`, `BtnUnlock`, `BtnActive`, `ActiveCountUrl`.
- **Background quirk (`KUiLoginBackGround` `0x46ef3b3b` in `shiina.pak`):** `[Init]` declares `Width=800, Height=400`, whereas `[Login]`/`[Login2..6]` are `800x600`. Opening `KUiConnectInfo` and blindly applying `LoginBg=Init` shrinks the background to `800x400`. Preserve the underlying screen's `LoginBg` (or use `"Login"` `800x600`) while `KUiConnectInfo` is open.
- **State machine (`KUiConnectInfo::Breathe` / `SetInfoMsg` / `WndProc`, `VA 0x00659a40..0x0065b29f`):**
  - Empty `Account` or `Password` (`0x00661900..0x00661959`): closes `KUiLogin`, opens `KUiConnectInfo` with msg `15` + `ConfirmBtn` -> returns to `KUiLogin`.
  - Login submit (`0x00661d50..0x00661e4a`): closes `KUiLogin`, opens `KUiConnectInfo` with msg `1` + `CancelBtn`.
  - Auth verified (`0x00659d40` status `4/5`): updates `KUiConnectInfo` to msg `10` + `CancelBtn`.
  - Role list ready (`0x00659d93` status `6`): closes `KUiConnectInfo`, opens `KUiSelPlayer`.
  - Creating role (`0x00659e04` status `7`): msg `8` + `CancelBtn`.
  - Entering world (`0x00659cfe` status `10/11`): msg `11` + **NO buttons visible**.
  - Error (`0x00659e4c..0x0065a013`): displays error msg + `ConfirmBtn` returning to prior screen (`KUiSelServer`, `KUiLogin`, `KUiSelPlayer`, or `KUiNewPlayer`). `CancelBtn` (`0x6599f0`) disconnects and returns to `KUiLogin` (or `KUiSelPlayer`). `Enter`/`Esc` trigger the visible button (`0x65b224..0x65b299`).
- **Decoded `[InfoString]` messages from `\ui\Setting.ini` (`0x6fcaa162`, `shiina.pak`):**
  - `1`: `Đang liên kết server!...`
  - `2`: `Liên kết máy chủ thất bại, xin kiểm tra lại đường truyền!`
  - `3`: `Server đã đầy, xin đợi giây lát!...`
  - `4`: `Liên kết máy chủ thất bại!`
  - `5`: `Lỗi nhập tài khoản hoặc mật mã!`
  - `6`: `Tài khoản hiện đang sử dụng!`
  - `7`: `Tên nhân vật đã có hoặc không đúng quy tắc!`
  - `8`: `Đang tạo nhân vật, xin đợi……`
  - `9`: `Đang xóa nhân vật, xin đợi……`
  - `10`: `Đang lấy thông tin nhân vật...`
  - `11`: `Đang đăng nhập vào trò chơi...`
  - `12`: `Server đang bảo trì!`
  - `15`: `Xin nhập tài khoản và mật mã!`
  - `30`: `Tài khoản đã bị khóa!`
  - `42`: `Đăng nhập thất bại, xin liên hệ nhà phân phối!`

---

## 3. `connectings.ini` Structure & `KUiSelServer` (`0x2a89b2eb`) Lists

- **Real `settings\connectings.ini` sections:**
  - `[List]`: `RegionCount=1`, `Region_0=Jx2 2021`, `TopRegionCount=1`, `TopRegion_0=<color=green>Jx2 Shiina<color>`.
  - `[Region_0]`: `Count=2`, `0_Title=Shiina Eopi`, `0_Address=192.168.45.130`.
  - `[TopServers]`: `Count=1`, `0_Title=<color=green>Localhost (Offline)`, `0_Server=0,0` (`region_idx,server_idx`).
- **`KUiSelServer` (`0x2a89b2eb`, `shiina.pak` off `0x685f0e`, 2,578 B) & `WndProc` (`0x00660560..0x00661237`):**
  - `[NewList]` (`20,40,750x50`, `NumColumn=4`): displays `[TopServers]`; click resolves `(region_idx, server_idx)` (`0x660850`); double-click triggers `OnLogin` (`0x660710`).
  - `[RegionList]` (`10,130,556x420`, `NumColumn=3`, `ColumnFirst=1`): displays `[List] Region_0..N`; click calls `OnClickRegion` (`0x6604b0`), updating `[SelRegionText]` (`580,131,186x14`) and filtering `[ServerList]` (`587,160,187x380`) to that region's servers.
  - Double-click on `[ServerList]` triggers `OnLogin` (`0x661154..0x661185`).
- **Rust defect:** `parse_connectings_ini` (`install_root.rs:191-256`) ignores `[List]` and `[TopServers]`; `login.rs:194,312` hardcodes `"Cụm máy chủ"`, leaves `NewList` empty, ignores clicks on `RegionList`/`NewList`, and has no double-click confirm.

---

## 4. `Remember` Account Persistence & Keyboard Focus Rules

- **`Remember` & Auto-Focus (`KUiLogin::Show` `0x006613a0..0x006615fa`, `KLoginLogic::SaveAccount` `0x00629580..0x0062964b`):**
  - When `Remember` is checked, `SaveAccount` persists `LastAccount`; when unchecked, clears it.
  - On opening `KUiLogin`, prefills `Account` with `LastAccount` and sets `Remember` checked; if `Account` is non-empty, focuses `Password` (`0x66145c`), else focuses `Account` (`0x66146d`).
  - Rust (`login.rs:204-227,361-370`) only persists `remember_account` and `last_realm_id` in `config.ini`, never storing/prefilling the account name and never calling `screen.focus_edit`.
- **Keyboard navigation (`z_unpacked.exe`):**
  - `KUiLogin::OnKeyDown` (`0x00662ae4..0x00662c4b`): `Tab` cycles `Account -> Password -> Remember`; `Shift+Tab` returns `Password -> Account`; `Enter` in `Account` focuses `Password`; `Enter` in `Password` or unfocused (`0x66255d`) submits login; `Esc` (`0x662823`) returns to `KUiSelServer`.
  - `KUiSelServer::OnKeyDown` (`0x00660d40..0x00660eee`): `Enter` confirms selected server (`OnLogin`); `Esc` cancels (`OnCancel`); `Up`/`Down` step selection.
  - Rust (`crates/jx2-ui/src/widgets/edit.rs:844-850`, `host.rs:2666-2761`): `Tab` only blurs the edit; `Enter` in `Account` is ignored; unfocused `Enter`/`Esc` on `KUiLogin` and `Enter` on `KUiSelServer` do nothing.


---

## Addendum (2026-12-07) — `KUiConnectInfo` `[Message]`, Complete `[InfoString]`, and `BishopVerifyResult` Mapping

### 1. PAK Precedence
- Per `package.ini`, `update_c.pak` overrides `ui.pak` for `0x83a1ad7d` (`KUiConnectInfo`, `2,234` B vs `2,220` B; adds `AutoAglin=1/XAglinType=3/YAglinType=3` on `[Main]` and removes `LoginBg=Init` from `[RuningImgBg]`). `\ui\Setting.ini` (`0x6fcaa162`, `2,808` B) comes from `ui.pak`.

### 2. Complete `[InfoString]` Entries (`\ui\Setting.ini`, `0x6fcaa162`, TCVN3 decoded)
- Confirmed `13` and `14` both exist; `8` and `9` contain raw Win-1252 `0x85` ellipsis byte before `...` (which Shiina TCVN3 decodes as `Ặ` unless normalized):
  - `1=Đang liên kết server!...`
  - `2=Liên kết máy chủ thất bại, xin kiểm tra lại đường truyền!`
  - `3=Server đã đầy, xin đợi giây lát!...`
  - `4=Liên kết máy chủ thất bại!`
  - `5=Lỗi nhập tài khoản hoặc mật mã!`
  - `6=Tài khoản hiện đang sử dụng!`
  - `7=Tên nhân vật đã có hoặc không đúng quy tắc!`
  - `8=Đang tạo nhân vật, xin đợi...`
  - `9=Đang xóa nhân vật, xin đợi...`
  - `10=Đang lấy thông tin nhân vật...`
  - `11=Đang đăng nhập vào trò chơi...`
  - `12=Server đang bảo trì!`
  - `13=Xin nhập mật mã cấp 2 để xóa nhân vật`
  - `14=Client cần phải update, nhấn *Đồng ý* để tiến hành update`
  - `15=Xin nhập tài khoản và mật mã!`
  - `20=Mật mã không đúng!` *(delete-role / secondary-password mismatch)*
  - `30=Tài khoản đã bị khóa!`
  - `31=Không thể xóa nhân vật này!` *(delete-role disabled/locked)*
  - `42=Đăng nhập thất bại, xin liên hệ nhà phân phối!`

### 3. `0x83a1ad7d` `[Message]` Section (Identical in `update_c.pak` & `ui.pak`)
```ini
[Message]
Pos=234,293
Size=338,18
Font=14
HAlign=1
VAlign=1
MsgColor=0,0,0
MsgBorderColor=202,230,171
MsgColor2=255,253,122
MsgBorderColor2=59,39,21
MsgRedColor=255,0,0
MsgRedBorderColor=0,0,0
ColorChangeInterval=200
```
- **Parser note:** `jx2-ui` `local_rect` (`crates/jx2-ui/src/tree/mod.rs:1214`) only reads `Left`/`Top`/`Width`/`Height`, so `[Message]` has rect `(0,0,0,0)` and `DATA_SECTION = true`. `connect_info.rs` must parse `Pos` and `Size` via `widget.props.get_csv("Pos")` / `get_csv("Size")` with fallback `RectI::new(234, 293, 338, 18)` offset by root origin.

### 4. `BishopVerifyResult` -> `LOGIN_R_*` -> `[InfoString]` Mapping (`z_unpacked.exe`)
Verified across `KLoginLogic::ProcessAccountLoginResponse` (`VA 0x00628f50..0x00629111`) and `KUiConnectInfo::Breathe` (`VA 0x00659e00..0x0065a013`, jump table `0x0065a014`):

| Wire `result_code` (`code & 0xFF00FFFF`) | `LOGIN_R` | `[InfoString]` ID | Meaning |
| :--- | :---: | :---: | :--- |
| `0x03` | `4` | `5` | Wrong account or password |
| `0x04`, `0x0f` | `6` | `6` | Account currently in use |
| `0x0a` | `9` | `14` | Client update required |
| `0x0b` | `5` | `30` | Account locked / banned |
| `0x14` | `8` | `12` | Server under maintenance |
| Connect error / disconnect | `1` | `2` | Connect failed, check line |
| Server full (`0x6293d0` status 3) | `2` | `3` | Server full |
| Other / unknown error | `21` | `42` | Login failed, contact distributor |

### 5. `settings\connectings.ini` Note
- Real `settings\connectings.ini:13-16` contains `[List] TopRegionCount=1`, `TopRegion_0=...`, and `[TopRegion_0]`. `[TopRegion_*]` is explicitly ignored by `TASK-22-08A`.

---

## Addendum (2026-12-08) — `KUiConnectInfo::OnCancel` (`0x006599f0`) & `KUiSelPlayer::OnCancel` (`0x0065d5e0`) Exact Targets

- **`KUiConnectInfo::OnCancel` (`z_unpacked.exe VA 0x006599f0..0x00659a34`, observed via `objdump -d -M intel`):**
  - Reads `edi = g_LoginLogic.m_Status` (`ds:0xb95e94`), calls `g_LoginLogic::ReturnToIdle` (`0x00628ed0` at `0x659a0c`, disconnecting Bishop), closes `KUiConnectInfo` (`call [eax+0x34]`), then checks `cmp edi, 0x6` (`LOGIN_S_ROLE_LIST_READY`) at `0x659a24`.
  - Only `m_Status == 6` jumps to `KUiSelPlayer::OpenWindow` (`0x0065fd70`); any other status — including `m_Status == 7` (`CreatingRole`) — jumps to `KUiLogin::OpenWindow` (`0x00662840`). Returning to `KUiSelPlayer` after `disconnect()` leaves the player stranded on a dead Bishop link.
- **`KUiSelPlayer::OnCancel` (`z_unpacked.exe VA 0x0065d5e0..0x0065d5f5`, observed via `objdump -d -M intel`):**
  - Calls `CloseWindow` (`[eax+0x34]`), calls `g_LoginLogic::ReturnToIdle` (`0x00628ed0` at `0x65d5ec`), and jumps directly to `KUiSelServer::OpenWindow` (`0x00661240` at `0x65d5f1`), never to `KUiLogin`.

---

## Addendum (2026-12-09) — `KUiConnectInfo` (`0x83a1ad7d`) `[RuningImgBg]` Root `AutoAglin`, Solo `CancelBtn`, and 491-INI `AutoAglin` Census

- **Binary / Artifacts:** `z_unpacked.exe` (`19,681,280` B, SHA-256 `83ba1862…`); `D:\Games\Volam\Client-2021-Offline-Original\data\{shiina,update_c,ui,uimage}.pak`
- **Confidence:** `observed` (`objdump -d -M intel` + PAK extraction across all 491 `ui.pak` hashes in `LEGACY_CLIENT_PAKS` order)
- **Reproduce:** `objdump -d -M intel --start-address=0x0065a076 --stop-address=0x0065ab14 z_unpacked.exe`; `--start-address=0x00659a40 --stop-address=0x00659d34`; `--start-address=0x00639f90 --stop-address=0x0063a048`; `--start-address=0x0063a840 --stop-address=0x0063ab42`
- **Used by:** [TASK-22-41](../tasks/FEAT-22/Task-22-41.md)

1. **`KUiConnectInfo::LoadScheme` (`0x0065a7f3..0x0065ab14`) initializes `this` from `[RuningImgBg]`, never `[Main]`:**
   - `0x0065a7f8`: `push 0x88ce64 ("RuningImgBg"); push esi; mov ecx, edi; call [edx+0xc]` (`this->Init(pIni, "RuningImgBg")`). `[Main]` is never read.
   - `KUiConnectInfo::SetInfoMsg` (`0x00659b79..0x00659d14`) attaches child controls via `KWndWindow::AddChild` (`0x0063add0`) under `this` (`RuningImgBg`).
   - `KUiConnectInfo::PaintWindow` (`0x0065a11f..0x0065a156`) draws `[Message]` at `(this->m_nAbsoluteLeft + m_nMsgX, this->m_nAbsoluteTop + m_nMsgY)`.
2. **Solo `m_CancelBtn` (`this+0xbd8`) initializes from `[ConfirmBtn]`, not `[CancelBtn]` (`0x0065a8a3..0x0065a8e6`):**
   - `this+0x328` (`m_ConfirmBtn`) and `this+0xbd8` (`m_CancelBtn`, shown solo during `ConnectingAccount`/`FetchingRoles`/`CreatingRole` at `0x00659d03`) BOTH init from `"ConfirmBtn"` (`0x88ce58` at `0x0065a8b2`: `Left=340, Top=344, Width=119`, centered in box `[223..577]`).
   - `this+0x1030` (`Left=420, Top=344`) inits from `"CancelBtn"` (`0x88cdf4` at `0x0065a8e0`) and is paired with `ContinueBtn` (`Left=261, Top=344`) in 2-button dialogs (`0x00659cb9..0x00659cd5`).
3. **Real PAK INI divergence in `0x83a1ad7d` (`\ui\第三版\登陆过程提示.ini`) & `1024×768` failure math:**
   - `shiina.pak` (`LEGACY_CLIENT_PAKS[0]`, 2,220 B) omits `AutoAglin` on `[Main]` (`Left=0, Top=0, 800x600`) and declares `AutoAglin=1, XAglinType=3, YAglinType=3` on `[RuningImgBg]` (`登陆信息提示窗.spr` `0xae6b9ddd`, `800×600`, visible dialog artwork `[223..577, 215..384]`).
   - `update_c.pak` (2,234 B) declares `AutoAglin=1, XAglinType=3, YAglinType=3` on BOTH `[Main]` and `[RuningImgBg]`.
   - In Rust (`parse_layout` picks `[Main]` as root and reparents `[RuningImgBg]` underneath): at `1024×768` in `shiina.pak`, `[Main]` stays at `(0, 0)`, `[RuningImgBg]` shifts `(+112, +84)` so the visible box moves to `[335..689, 299..468]`, while `ConnectInfoModal::draw_overlay` draws `[Message]` at `(234, 293, 338, 18)` — shifted `(-112, -84)` outside the top-left of the dialog box. (`update_c.pak` double-shifts `[RuningImgBg]` to `(+224, +168)` for the exact same `(-112, -84)` split.)
4. **491-INI `AutoAglin` PAK census (`shiina > update > update_c > ui`):**
   - `KWndWindow::Init` (`0x0063a840..0x0063ab42`) genuinely runs `AutoAlignAxis` in parent-relative coords on both roots and children (confirming `TASK-22-40A` engine behavior; e.g. `KUiNewPlayer` `[imgbackname_03]` sets `Left=-200` to offset parent `[NewPlayer]` `XAglinType=1`).
   - Across all active Rust screens, **`0x83a1ad7d` (`KUiConnectInfo`) is the unique root-vs-child `AutoAglin` mismatch** (resolving `U-22-40-2`). Note `0xd89bd846` (`shiina.pak`, not mounted) has alternate root `[Main2]` alongside `[Main]` that would need stripping if ever mounted.
