# Evidence: World-Entry Persistent HUDs, `KUiInteractiveBar` & `KUiRoleStatus` Parity (`R-02`)

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Archives:** `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` (`shiina.pak`, `ui.pak`, `uimage.pak`, `spr.pak`, `update_c.pak`)
- **Workspace Baseline:** `feat/FEAT-23-full-legacy-parity` (`ce4bc12`, zero Rust source changes since catalog baseline `5d01fb7`)
- **Date:** 2026-12-16
- **Confidence:** **observed** for all VAs, RTTI, PAK hashes, INI sections, SPR headers, and Rust source anchors; **derived** for Rust-to-legacy gap mapping
- **Reproduce:** `objdump -d -M intel --start-address=0x623338 --stop-address=0x623392 z_unpacked.exe` (world-entry HUD census), `0x673b60..0x675be0` (`KUiInteractiveBar`), `0x67da70..0x680100` (`KUiRoleStatus`), `0x636980..0x638120` (`KUiSysMsgCentre`), `0x40eb70` / `0x40ae60` / `0x414990` (`KCoreShell` VT `0x00860d84`), `0x5a6b90..0x5a6df0` (`KEnergy` / `KAntiEnthrallment`); Kingsoft `g_FileName2Id` (`crates/jx2-vfs/src/hash.rs`) over `data/*.pak`
- **Used by:** `TASK-21-19-01`, `TASK-21-19-02`, `TASK-15-27`, `TASK-15-28-01`, `TASK-15-28-02`, `TASK-15-29-01`, `TASK-15-29-02`, `TASK-15-30-01`, `TASK-15-30-02`, `TASK-15-30-03`, `TASK-05-23`, `TASK-15-52`

---

## 1. Per-Claim Validation Summary (`R-02.md`)

| Claim | Verdict | Primary Anchors |
| :---: | :--- | :--- |
| **1** | **Partially Confirmed** | `z_unpacked.exe 0x00623338..0x0062338d` executes **18** `OpenWindow` calls (not 17 — catalog missed **`KUiSysMsgCentre`** at `0x00623374 -> 0x00638090`, `0x10a1c4b0`). `KUiRoleButton` (`0x00759bf0`) is an embedded `KWndButton` (`BtnRoleInfo`) inside `KUiPlayerBar`, not a standalone HUD. Rust spawns **9** screens covering **10/18** legacy HUDs (`host.rs:11473` composed `KUiMsgCentrePad`+`KUiPlayerBar` + `host.rs:1637-1658` 8 HUDs), omitting **8**: `KUiComposeProgress`, `KUiAntiEnthrallment`, `KUiSysMsgCentre`, `KUiNewsMessage` (synthetic marquee at `host.rs:12376`), `KUiEquipmentRepairAlert`, `KUiCarryAlert`, `KUiIbMainButton` (`R-01`), and `KUiNoticeFuncZone` — plus `KUiRoleButton` portrait swap. |
| **2** | **Confirmed** *(with legacy precision on `BntJiaoHu8` & `BtnEnergy`)* | `world_huds.rs:19,21,22,24,26` vs `z_unpacked.exe 0x008fcde8..0x008fce20` (14 buttons), `OnButtonClick` (`0x00674c40`), `OnTargetClick` (`0x00675ad0`). Confirmed bugs on `BntJiaoHu3`/`5`/`6`/`10` (`host.rs:9028 -> 10959` swallows `Open([[help]])`) and unbound `BtnJXDailyGuide` / `BntStateChess`. **Correction:** `BntJiaoHu8` is **not** in the 14-button table and has `DummyWnd=1` at `(19,15)` beneath `BntStateChess` in `update_c.pak` (`0xf9a4d907`); `BtnEnergy` click is intentionally a no-op (`0x00676950`). |
| **3** | **Confirmed** *(with critical semantic correction)* | `world_huds.rs:271` hardcodes `100`; `275-296` are `#[allow(dead_code)]` orphaned. **Correction:** `ImgEnergyProcess` (`0xd8056635`, `135×16`, `18` frames) represents **Tinh Lực / Life-Skill Energy (`精力`)**, **not** Stamina (`体力`) — driven by `S2C 0x50` `SyncTaskValue` **`0x0c44`** (`3140`, `0x005a6bf0`) and `S2C 0x32` **`attr_id = 0x44`** (`0x004e928e -> 0x005a6c40`), not `vitals.stamina`. |
| **4** | **Partially Confirmed** *(with refutation & deeper defects)* | **Refuted sub-claim:** `BtnRank` and `Ico-Exp` are NOT hardcoded in live sync (`role_status_hud.rs:223-244`, called every tick at `host.rs:11816`), and `BtnRank` reading `player_word_ee as i16` matches legacy (`0x0067e9eb -> 0x00414bf8 -> 0x004e2df3`). **Confirmed/refined:** `LifeOuterWoundTxt`/`LifeInnerWoundTxt`/`HealthExp`/`CustomStateDesc` are correctly hidden (dead/config sections), whereas `VirtualWnd` (`0x0067da70 -> 0x0067e2c0` bar-text toggle), `Ico-Exp` banked level count (`0x0067db76..0x0067dcab`), `BtnRank` `"?"` fallback/right-align/click (`KUiStrengthRank`), `Ico-Life/Mana/Sta` sliding/blinking markers (`<= 0.20`), and buff hover tooltips (`0x0067de80..0x0067e274`) are genuine gaps. |
| **5** | **Confirmed** | **100% of the `U-GAP-3` HUD INI slice resolved:** all 7 missing HUD INIs (`0x0d8efa20`, `0x36ef9c50`, `0xffdaff4f`, `0xc406d7c3`, `0x2be1a9ab`, `0xd0b47632`, `0x10a1c4b0`), `DefaultMessage.ini` (`0x50fdb2f3`), `role_resource.ini` (`0x9080eb56`), and 100% of their referenced `.spr` files exist in `data/*.pak`. |

---

## 2. Authoritative 18-HUD World-Entry Census (`0x00623338..0x0062338d`)

`KUiShell` spawns 18 persistent HUD singletons sequentially on world entry (`0x00623338..0x0062338d`):

| # | Call VA | `OpenWindow` | Ctor / VT | Class | PAK INI Hash & Path (`\ui\第三版\...`) | Rust Status (`ce4bc12`) |
| -: | :--- | :--- | :--- | :--- | :--- | :--- |
| 1 | `0x623338` | `0x682080` | `0x681930` / `0x88f5fc` | `KUiMiniMap` | `0x37f929f0` (`主界面-地图小窗口.ini`) | Spawned (`host.rs:1645`) |
| 2 | `0x62333d` | `0x67f940` | `0x67eb60` / `0x88f18c` | `KUiRoleStatus` | `0x96211aae` (`主界面-头像血条小窗口.ini`) | Spawned (`host.rs:1647`) — see §5 |
| 3 | `0x623342` | `0x67fa10` | `0x67ea60` / `0x88f13c` | `KUiSystemStatus` | `0xbf32c1af` (`主界面-左上角时间框.ini`) | Spawned (`host.rs:1649`) |
| 4 | `0x623347` | `0x67d980` | `0x67d890` / `0x88f02c` | `KUiTeamOverview` | `0x0fd376e4` (`主界面-队伍状态框.ini`) | Spawned (`host.rs:1646`, `R-12B`) |
| 5 | `0x62334c` | `0x67c850` | `0x67c5b0` / `0x88ef54` | `KUiGatherProgress` | `0xcef6b2cb` (`主界面-采集进度条.ini`) | Spawned (`host.rs:1651`) |
| 6 | `0x623351` | `0x67c470` | `0x67c140` / `0x88ee84` | `KUiComposeProgress` | **`0x0d8efa20`** (`主界面-合成进度条.ini`) | **Missing** (`TASK-15-29`) |
| 7 | `0x623356` | `0x67bdb0` | `0x67b950` / `0x88edc4` | `KUiSkillBar` | `0x3c92c2b5` (`主界面-快捷键条.ini`) | Spawned (`host.rs:1655`) |
| 8 | `0x62335b` | `0x669d80` | `0x667d10` / `0x88db3c` | `KUiMsgCentrePad` | `0x181bce67` (`主界面-消息区.ini`) | Composed w/ #9 (`host.rs:1461,11473`) |
| 9 | `0x623360` | `0x677ec0` | `0x676180` / `0x88e86c` | `KUiPlayerBar` *(+ `KUiRoleButton`)* | `0x0c294e41` (`主界面-功能栏.ini`) | Composed w/ #8; `KUiRoleButton` portrait swap missing (`TASK-15-30`) |
| 10 | `0x623365` | `0x67b4c0` | `0x67a720` / `0x88ec04` | `KUiQuickBar` | `0x2084d7cb` (`主界面-快捷物品栏.ini`) | Spawned (`host.rs:1641`, `R-04`) |
| 11 | `0x62336a` | `0x678ff0` | `0x678d50` / `0x88eb04` | `KUiAntiEnthrallment` | **`0x36ef9c50`** (`防沉迷系统界面.ini`) | **Missing** (synthetic `alerts.rs:332`; `TASK-15-29`) |
| 12 | `0x62336f` | `0x675790` | `0x673b60` / `0x88e704` | `KUiInteractiveBar` | `0xf9a4d907` (`主界面-交互区.ini`) | Spawned (`host.rs:1653`) — see §4 |
| 13 | `0x623374` | `0x638090` | `0x636980` / `0x88a83c` | **`KUiSysMsgCentre`** *(missed by catalog)* | **`0x10a1c4b0`** (`系统消息.ini`) | **Missing** (`TASK-15-30`) |
| 14 | `0x623379` | `0x672550` | `0x671ed0` / `0x88e4b4` | `KUiNewsMessage` | **`0xffdaff4f`** (`新闻消息来了.ini`) | **Missing** (synthetic `chat::draw_news_marquee` at `host.rs:12376`; `TASK-15-30`) |
| 15 | `0x62337e` | `0x671370` | `0x671140` / `0x88e42c` | `KUiEquipmentRepairAlert` | **`0xc406d7c3`** (`修理警报.ini`) | **Missing** (fabricated `0x710a3302` in `alerts.rs:22`; `TASK-15-29`) |
| 16 | `0x623383` | `0x670f50` | `0x670d90` / `0x88e3ac` | `KUiCarryAlert` | **`0x2be1a9ab`** (`负重警报.ini`) | **Missing** (fabricated `0x710a3301` in `alerts.rs:21`; `TASK-15-29`) |
| 17 | `0x623388` | `0x66d490` | `0x66c4b0` / `0x88e04c` | `KUiIbMainButton` | `0xafbd6ec0` (`IB_主界面按钮.ini`) | **Missing** (owned by `R-01` / `TASK-15-25`) |
| 18 | `0x62338d` | `0x66bbb0` | `0x66b510` / `0x88deec` | `KUiNoticeFuncZone` | **`0xd0b47632`** (`窗口信息提示区.ini`) | **Missing** (`TASK-15-29`) |

**Note on `KUiMsgCentrePad` + `KUiPlayerBar` + `KUiRoleButton` composition:**
- `KUiPlayerBar::OpenWindow` (`0x00677ec0`) also pre-opens hidden `KUiChatCentre::OpenWindow(0)` (`0x00688900`, ctor `0x006878f0`).
- `KUiMsgCentrePad` (`0x181bce67`) and `KUiPlayerBar` (`0x0c294e41`) are separate top-level HUD windows in legacy, composed into a single bottom-left screen in Rust (`chat::compose_legacy_chat_layout`, `host.rs:1461-1466`) and opened on world entry at `host.rs:11473` (`ensure_chat_panel_open`). All core `KUiMsgCentrePad` widgets (`ChatTab`, `SizeBtn`, `ChatRoom*`, `MSNRoom`) and `KUiPlayerBar` widgets (`BtnPinDao`, `InputEdit`, `BtnRoleInfo`, `BtnDaoJu`, `BtnSkill`, `BtnRenWu`, `BtnZuDui`, `BtnBangPai`, `BtnHaoYou`, `BtnXiTong`, `BtnListFightMode`, `BtnListMotionState`) are preserved in the composed layout (remaining unwired chat/bar buttons are owned by `R-04` / `R-12A`).
- **`KUiRoleButton` (`VT 0x0088e624`)** is NOT a separate HUD window: it is the embedded `BtnRoleInfo` member inside `KUiPlayerBar` (`0x00676229`). Its `Init` (`0x00759bf0..0x00759d82`) reads `\ui\Common\role_resource.ini` (`0x9080eb56`, `shiina.pak`/`ui.pak`) `[RoleButton]` `ButtonName0..3` (`ManNormal`, `ManStrong`, `WomanSexy`, `WomanAmoretto`) and binds the matching sprite by local player `body_type` (`0..=3`):
  - `0` `ManNormal` -> `\UImage\第三版\t通用\a按钮\b标准男_a.spr` (`0xa4cb5670`, `shiina.pak`/`uimage.pak`)
  - `1` `ManStrong` -> `\UImage\第三版\t通用\a按钮\k槐梧男_a.spr` (`0x139b4ef9`, `uimage.pak`)
  - `2` `WomanSexy` -> `\UImage\第三版\t通用\a按钮\b标准女_a.spr` (`0xd3bcbaf5`, `uimage.pak`)
  - `3` `WomanAmoretto` -> `\UImage\第三版\t通用\a按钮\j娇小女头像_a.spr` (`0x06b9a199`, `uimage.pak`)

---

## 3. Recovered Missing HUD PAK Layouts, Assets & Runtime Contracts (`U-GAP-3` HUD Slice)

All 7 missing HUD INIs, `DefaultMessage.ini`, and 100% of referenced `.spr` files exist in `data/*.pak`:

### 3.1 `KUiComposeProgress` (`0x0d8efa20`)
- **INI:** `\ui\第三版\主界面-合成进度条.ini` (`0x0d8efa20`, 505 B in `shiina.pak`, `ui.pak`, `update_c.pak`).
- **Geometry & Align:** `Main` `(340, 500) 158×12`, `AutoAglin=1, XAglinType=3, YAglinType=1`.
- **Widgets & Assets:** `[ProgressBar]` (`\UImage\第三版\t通用\t图素\j进度条.spr` `0xd672cb18` in `uimage.pak`), `ShadowBeginColor=0,255,0`, `ShadowEndColor=255,0,0`; `[txtLabel]` (`Font=12`).
- **Runtime Contract (`0x0067be70` `SetProgress`, `0x0067bf60` color lerp):** Initially hidden on world entry. `SetProgress(cur, max, label)`: if `cur <= 0 || cur > max`, hides window; otherwise shows window, sets `ProgressBar` fill `cur / max`, lerps bar RGB linearly from `ShadowBeginColor` (`(0,255,0)`) to `ShadowEndColor` (`(255,0,0)`), and formats `[txtLabel]` as `"%s(%d%%)"`. Has 53 crafting/life-skill/item callers (`0x644247..0x7710ae`; crafting producer callers wired by `R-08A`).

### 3.2 `KUiAntiEnthrallment` (`0x36ef9c50`)
- **INI:** `\ui\第三版\防沉迷系统界面.ini` (`0x36ef9c50`, 465 B in `shiina.pak`, `ui.pak`).
- **Geometry & Align:** `Main` `(781, 150) 19×19`, `AutoAglin=1, XAglinType=1, YAglinType=0`.
- **Widgets & Assets:**
  - `[BtnStatusNormal]` (`\UImage\第三版\f防沉迷\防沉迷系统按钮-绿.spr` `0x3b4600a9` in `uimage.pak`)
  - `[BtnStatusTired]` (`\UImage\第三版\f防沉迷\防沉迷系统按钮-黄.spr` `0x26c90b73` in `uimage.pak`)
  - `[BtnStatusForbid]` (`\UImage\第三版\f防沉迷\防沉迷系统按钮-红.spr` `0x6e0a522c` in `uimage.pak`)
- **Wire & Runtime Contract (`0x00678d50..0x00679100`, `KCoreShell::GetGameData(0x1b)` `0x0040fb29`, `KAntiEnthrallment` `0x005a6d50`):**
  - Data source: `S2C 0x23` (`S2cPlayerNormalSync` `+0xf0..+0xf9`, `0x004e2e21`) and live updates `S2C 0x8d` (`S2cAntiAddictionSync`, `0x004ed6d0 -> 0x005a6d50`) — **both already decoded into `entity.player_normal_sync_mirror.anti_addiction`** (`crates/jx2-world/src/sync.rs:615`).
  - Visibility: hidden when `enabled == 0`. When `enabled != 0`, shows exactly one badge by `online_secs` (`0x005a6d80`, `0x005a6dc0`):
    - `online_secs < 10800` (`< 3h`, `0x2a30`): `BtnStatusNormal` (green)
    - `10800 <= online_secs < 18000` (`3h..5h`, `0x4650`): `BtnStatusTired` (yellow)
    - `online_secs >= 18000` (`>= 5h`): `BtnStatusForbid` (red)
  - Hover tooltip (`0x0095f1a8`): `"Đã Online: %d giờ %d phút\n Rời mạng: %d giờ %d phút"` (`online_secs / 3600`, `(online_secs % 3600) / 60`, same for `offline_secs`).
  - Click: posts a localized status string (`0x0095eea8` / `0x0095efa8` / `0x0095f0a8`) to local chat/system messages — **never opens a modal dialog** (unlike synthetic `alerts.rs:332`).

### 3.3 `KUiEquipmentRepairAlert` (`0xc406d7c3`)
- **INI:** `\ui\第三版\修理警报.ini` (`0xc406d7c3`, 186 B in `shiina.pak`, `ui.pak`) — **replaces fabricated `0x710a3302` in `alerts.rs:22`**.
- **Geometry & Align:** `Main` `(553, 3) 24×24`, `AutoAglin=1, XAglinType=1, YAglinType=0`, `Yellow=15`, `Red=5`.
- **Assets:** `\UImage\第三版\t通用\23x26按钮\z装备受损图标_a.spr` (`0x455f4142` in `uimage.pak`).
- **Runtime Contract (`0x0067363d`, `KCoreShell::GetGameData(0x35)` `0x00411340..0x00411550`):**
  - Scans equipped slots `0..36` (`0x24`), skipping non-equippable, `detail_type == 0x6b` (`107`) or `0x70` (`112`), indestructible items (`0x004b40a0`/`0x004b40f0`), and items with `cur_dur == max_dur` or `max_dur == 0`.
  - Computes `pct = cur_dur * 100 / max_dur` and tracks `(min_pct, item_name)` (returns `-1` if no damaged equipped item).
  - Visibility & frame: hidden if `min_pct < 0 || min_pct > 15`; shows frame `0` (yellow) for `6..=15` with hover tip `0x00956da8`; shows frame `1` (red) for `0..=5` with hover tip `0x00956ca8`. Hover-tooltip HUD icon only (no modal popup).

### 3.4 `KUiCarryAlert` (`0x2be1a9ab`)
- **INI:** `\ui\第三版\负重警报.ini` (`0x2be1a9ab`, 214 B in `shiina.pak`, `ui.pak`) — **replaces fabricated `0x710a3301` in `alerts.rs:21`**.
- **Geometry & Align:** `Main` `(579, 3) 24×24`, `AutoAglin=1, XAglinType=1, YAglinType=0`, `Percent=95`, `Tip=Hành trang đã đầy, không thể thi triển võ công!`.
- **Assets:** `\Uimage\Ui3\系统提示图标\超重.spr` (`0x434255f7` in `shiina.pak`, `uimage.pak`).
- **Runtime Contract (`0x0067366d`, `KCoreShell::GetGameData(0x36)` `0x004115e2` -> `KItemList::GetCurWeightRatio` `0x004fdd20`):**
  - `cur_weight`: sum over bag/carried items of `item.weight` (or `item.weight * stack_count` for stackables; already parsed in `crates/jx2-item/src/catalog.rs:104`).
  - `max_weight`: local `KNpc` attribute index **`0x17`** (already synced via `S2C 0x34` tag `0x40 -> attr 0x17` at `crates/jx2-world/src/sync.rs:841`).
  - Ratio: `pct = (cur_weight * 100_000 / max_weight) / 1000` (if `max_weight <= 0`, `pct = 100`).
  - Visibility: visible when `pct >= 95` (`Percent` from INI), hidden otherwise. Hover-tooltip icon only (no modal popup).

### 3.5 `KUiNoticeFuncZone` (`0xd0b47632`)
- **INI:** `\ui\第三版\窗口信息提示区.ini` (`0xd0b47632`, 985 B in `shiina.pak`, `ui.pak`).
- **Geometry & Align:** `Main` `(575, 65) 66×60`, `AutoAglin=1, XAglinType=1, YAglinType=0`.
- **Assets:** All 4 buttons use `\UImage\第三版\t通用\a按钮\奖杯按钮1.spr` (`0x67465dc2` in `uimage.pak`).
- **Runtime Contract (`0x0066b670`, `KCoreShell::GetGameData(0x88)` `0x004139a1` -> `[KNpc+0x4c]` map template ID):**
  - Hidden outside matching maps; enables/shows the matching button by local `map_id`:
    - `Btn3V3`: `map_id == 8000` (`0x1f40`) or `6068` (`0x17b4`) -> toggles `KUI3V3` (`0x006496f0`) and draws `mm:ss` countdown via `OperationRequest(0xc6)`
    - `BtnTongMelee`: `map_id == 6074` (`0x17ba`) -> toggles `KUiTongMelee` (`0x00708df0`)
    - `BtnTianMenZhen`: `map_id == 6006` (`0x1776`) -> toggles `KUiTopScore` (`0x006b3490`)
    - `BtnOneRoadBattle`: `map_id == 8907` (`0x22cb`) -> toggles `KUiTopScore` (`0x006b3490`)

### 3.6 `KUiNewsMessage` (`0xffdaff4f` + `0x50fdb2f3`)
- **INI:** `\ui\第三版\新闻消息来了.ini` (`0xffdaff4f`, 556 B in `shiina.pak`, `ui.pak`, `update_c.pak`) + optional `\Ui\DefaultMessage.ini` (`0x50fdb2f3`, 1,700 B in `shiina.pak`, `ui.pak`, `Count=0`).
- **Geometry & Align:** `Main` `(200, 38) 400×16`, `AutoAglin=1, XAglinType=2, YAglinType=0`, `IndentH=11, IndentV=2, Font=14, ShadowColor=0,0,0, ShadowColorAlpha=100, TextColor=166,255,202`.
- **Rust Seam:** Replaces the synthetic overlay painted by `chat::draw_news_marquee` at `crates/jx2-screens/src/host.rs:12376-12378` while keeping `NewsStore` (`S2C 0x28` types `2..=4`) as its data producer.

### 3.7 `KUiSysMsgCentre` (`0x10a1c4b0` — Missed by Catalog)
- **INI:** `\ui\第三版\系统消息.ini` (`0x10a1c4b0`, 1,171 B in `shiina.pak`, `ui.pak`).
- **Geometry & Align:** `Main` `(384, 498) 80×50`, `AutoAglin=1, XAglinType=0, YAglinType=1`.
- **Widgets & Assets:**
  - `[MsgText]` (`Left=-90, Top=8, 250×14`, `Color=166,255,202`, `Font=12`, hover preview)
  - `[MsgIcon_1]`, `[MsgIcon_3]`, `[MsgIcon_7]`: `\UImage\第三版\t通用\23x26按钮\x系统提示_a.spr` (`0x6a691dd5`, `uimage.pak`)
  - `[MsgIcon_2]`: `\UImage\第三版\t通用\23x26按钮\s升级提示a.spr` (`0xe79a6a6e`, `uimage.pak`)
  - `[MsgIcon_4]`: `\Spr\Ui\系统消息图标\聊天.spr` (`0xc211d46b`, `spr.pak`)
  - `[MsgIcon_5]`: `\UImage\第三版\t通用\23x26按钮\r任务图标_a.spr` (`0xd87c8822`, `uimage.pak`)
  - `[MsgIcon_6]`: `\Spr\Ui\系统消息图标\帮会.spr` (`0x3ce0a868`, `spr.pak`)
- **Runtime Contract (`0x00636b40` `AddAMessage`, `0x006376a0` `Breathe`, `0x00637760` `PopupConfirmWindow`, `0x00637df0` `WndProc`):**
  - 6 queued icon slots; incoming icon animates left (`SysMsgMoveInterval=20ms`, step `-24px`); timed messages expire after `SysMsgDisappearInterval=30000ms` (`0x7530`).
  - Immediate modal types (`byConfirmType` `[+0x185]` = `3` Revive, `0x11`/`0x13`/`0x19` Accept/Decline, `0x17`/`0x18` OK/Cancel, `0x1a` Tianjiao Revive) invoke `KUiFollowInfo*` (`VT 0x0088c394..0x0088c524` — confirmation popup boxes, **not** `alerts.rs` follow banners).
  - Queued types show icon; hover populates `[MsgText]`; left-click opens the confirm dialog (party invite/apply, friend invite, trade invite, guild apply/ally, duel/spar, mentor task); right-click (`0x567`) dismisses the icon.

---

## 4. `KUiInteractiveBar` Contract (`0x00673b60..0x00675be0`, `0xf9a4d907`)

### 4.1 14-Button Dispatch Table (`0x008fcde8..0x008fce20`, `OnButtonClick` `0x00674c40`, `OnTargetClick` `0x00675ad0`)

| Idx | INI Button | Legacy Action / Cursor Mode | CoreShell / Target Call | Rust Gap (`world_huds.rs`) |
| -: | :--- | :--- | :--- | :--- |
| 0 | `BtnExpand` | Expand bar | Local toggle | Works |
| 1 | `BtnUnexpand` | Collapse bar | Local toggle | Works |
| 2 | `BntJiaoHu` | Hidden on init (`0x00674040(2,1)`) | Hidden | Not hidden on init |
| 3 | `BntJiaoHu1` | Cursor Trade (`0x8000`) | `vtable+0x60` (`C2S 0x34`) | Works on target |
| 4 | `BntJiaoHu2` | Cursor Party (`0x10000`) | `vtable+0x40` sub `4/5/7` | Works on target |
| 5 | `BntJiaoHu3` | Cursor AddFriend (`0x20000`) | `OperationRequest(0x30)` (`0x0040beb4` -> `0x0050bf40(0xb, name, 0)`) | Mismapped to `Open([[friend]])` (`world_huds.rs:19`) |
| 6 | `BntJiaoHu4` | Cursor ViewStall (`0x400000`) | `OperationRequest(0x1e)` (`0x0040bc57` -> `0x0050f120(1, dwID)`) | Works (`viewstall`) |
| 7 | `BntJiaoHu5` | Cursor ViewEquip (`0x80000`) | `OperationRequest(0x3f)` (`0x0040c2dd` -> `0x0050bd80(0x58, dwID)` / `C2S 0x3b`) | `parade_item.rs:79-84` ignores `selected_entity()`, picks `remote_player_ids().first()` |
| 8 | `BntJiaoHu6` | Cursor Follow (`0x100000`) | `OperationRequest(0x10)` (`0x0040b28f` -> client-side `[local_KNpc+0xbb4] = target_dwID`, `[+0xbb8] = target_idx`, requires target kind `== 5`) | Opens synthetic banner (`alerts.rs:281-304`) with 0 movement |
| 9 | `BntJiaoHu7` | Cursor Whisper (`0x200000`) | `0x00675880` (focus chat `/target `) | Works |
| 10 | `BntJiaoHu9` | Toggle `KUiTopScore` (`0x006b3490`, `[B]`) | Hidden on init (`0x00674040(10,1)`), shown/hidden by `KUiTopScore` (`0x006b2fd9..0x006b30e8`) | Always visible; not gated |
| 11 | `BntJiaoHu10` | Toggle `KUiHelper2` (`0x006f9370`, `[F1]`) | Opens Help window | Emits `Open([[help]])`, collides with `options.rs:41` `SCRIPT_OPT_HELP` and is swallowed at `host.rs:9028 -> 10959/11005` before `handle_parity_actions` (`9029`) |
| 12 | `BtnJXDailyGuide` | Toggle `KUiDailyGuide` (`0x00664350`) | Opens Daily Guide (`$Tip=Hướng dẫn hàng ngày`) | Unbound |
| 13 | `BntStateChess` | Toggle `KUiStateChess` (`0x006a3350`) | Opens State Chess (`$Tip=Sơn Hà Xã Tắc Đồ`) | Unbound; obscured by obsolete `BntJiaoHu8` |
| — | `BntJiaoHu8` | **Absent from 14-button table** (`DummyWnd=1` at `(19,15)` in `update_c.pak`) | Dead legacy quick-gather button replaced by `BntStateChess` at `(19,15)` | Rust binds `BntJiaoHu8 -> Open([[crafting]])` (`world_huds.rs:24`), shadowing `BntStateChess` |
| — | `BtnEnergy` | Tooltip container (`+0x1f2c`, `0xf1d63b5b`) | Click is intentional no-op (`0x00676950`) | Correctly no-op on click; needs visibility coupling with `ImgEnergyProcess` |

### 4.2 `ImgEnergyProcess` — Tinh Lực (`精力`) Wire & Render Contract
- **Assets:** `BtnEnergy` (`\UImage\第三版\x精力\精力值底图.spr`, `0xf1d63b5b`, `$Tip=Mỗi 10 phút hồi phục 1 điểm Tinh Lực`); `ImgEnergyProcess` (`\UImage\第三版\x精力\精力值条.spr`, `0xd8056635`, `135×16`, **`18` frames**, `256` colors, `1` dir).
- **Wire Sources (both already decoded in `jx2-protocol`!):**
  1. **Current & Max Tinh Lực:** `S2C 0x50` (`SyncTaskValue`) **`task_id = 0x0c44` (`3140`)** -> `0x004ebf79 -> KEnergy::OnTaskChanged (0x005a6bf0) -> CoreDataChanged(0xa1, 1, val) -> 0x00635525 -> KUiInteractiveBar::SetEnergy (0x006742a0)`:
     - `max_energy = (val & 0xffff) as i32`
     - `cur_energy = ((val >> 16) & 0xffff) as i32`
     - Already stored in `session.quest.task_value(0x0c44)` (`crates/jx2-app/src/game_session.rs:4944`).
  2. **Recovery Countdown Ticks:** `S2C 0x32` (`PlayerAttrSyncShort`) **`attr_id = 0x44`** (`68`, jump table `0x004e9594 + 68*4 -> 0x004e928e -> KEnergy::SetRecoverTime (0x005a6c40) -> CoreDataChanged(0xa1, 0, ticks) -> 0x006354f3 -> KUiInteractiveBar::SetEnergyRecoverTime (0x00674320)`):
     - Decremented by `1` per tick at 18 TPS (`KEnergy::Active` `0x005a6b90`); re-notifies UI every 18 ticks (`ticks % 18 == 0 && cur < max`).
     - Already decoded as `ServerPacket::PlayerAttrSync(S2cPlayerAttrSync { attr_id: 0x44, value })` (`crates/jx2-protocol/src/dispatcher.rs:754`).
- **Rendering (`KUiInteractiveBar::Paint` `0x00674080..0x00674282`):**
  - Hides both `BtnEnergy` and `ImgEnergyProcess` when `max_energy <= 0 || cur_energy < 0 || !expanded`.
  - Sets `ImgEnergyProcess` sprite frame via `SetFrame` (`0x006912a0`):
    - `clamped = cur_energy.min(max_energy)`
    - `frame = ((clamped as f64 / max_energy as f64) * 18.0 - 1.0).floor() as i32`; if `cur_energy > 0 && frame < 1 { frame = 1 }`; clamped to `0..=17`.
  - Draws `"%d/%d"` (`cur_energy`, `max_energy`) right-aligned on the bar, and `"%02d:%02d"` (`(ticks / 18) / 60`, `(ticks / 18) % 60`) when `[UiConfig] IsShowCounter == 1 && cur_energy < max_energy`.

---

## 5. `KUiRoleStatus` Contract (`0x0067da70..0x00680100`, `0x96211aae`)

| Widget / Section | Legacy Behavior (`z_unpacked.exe`) | Rust Reality (`role_status_hud.rs`) | Gap Verdict |
| :--- | :--- | :--- | :--- |
| `LifeOuterWoundTxt`, `LifeInnerWoundTxt` | Never loaded (`0x0067ef90` has 0 references; dead INI sections). | Hidden (`role_status_hud.rs:19-20`). | **Correct in Rust** |
| `LifeOuterWound`, `LifeInnerWound` | Loaded (`0x0067f15c`, `0x0067f179`), always passed `SetPart(max_life, max_life)` (`0x0067e86d..0x0067e89c`). | Kept full/hidden overlay. | **No functional gap** |
| `HealthExp`, `CustomStateDesc` | String-config INI sections (`0x0067f286` `HealthExp.$Label` -> `+0x2884`; `0x0067f44e` `CustomStateDesc.Desc_0..19` -> `+0x24ba8`), NOT visual widgets. | Hidden (`role_status_hud.rs:21,24`). | **Correctly hidden**; `CustomStateDesc` strings needed for custom buff tooltips |
| `VirtualWnd` (`KUiRoleStatusVirtualWnd`) | `WndProc` (`0x0067da70`): click (`0x201`/`0x203`) emits button click -> `0x0067e2c0` **toggles visibility of `LifeTxt`, `ManaTxt`, `StaminaTxt`, `ExpTxt`**; non-click mouse events temporarily disable `VirtualWnd` and forward via `0x00638e40` so bar hover tooltips (`0x0067e310`) still trigger (`"%.16s %.64s"` when text hidden, `"%.16s"` when visible; Exp shows `"%.16s %.32s/%I64d"`). | Unconditionally hidden (`role_status_hud.rs:26`); bars cannot toggle text overlay or show hover tips. | **Gap (`TASK-15-28`)** |
| `Ico-Exp` & `ExpTxt` | `0x0067db76..0x0067dcab`: loops `GetGameData(0xe, level+1)` subtracting `next_exp` while `exp >= next_exp` -> **`Ico-Exp` shows banked level-up count `"%d"`** (and posts F3 level-up `KUiSysMsgCentre` tip when count rises). `ExpTxt` (`0x0067e946..0x0067e982`) formats **`"%I64d(%.2f%%)"`** (`exp`, `rem / next * 100.0`). | `Ico-Exp` displays `"{exp_pct}%"` (`241-243`); `ExpTxt` displays raw `"{exp}"` (`238-240`). | **Semantic bug (`TASK-15-28`)** |
| `BtnRank` | `0x0067e9eb`: reads `KUiPlayerBaseInfo + 0xc8` <- `[KPlayer + 0x6660]` (`0x00414bf8`) <- `S2C 0x23 +0xee` (`player_word_ee`, `0x004e2df3`). Displays `"%d"` if `> 0`, else **`"?"`** (`0x008893dc`). `LoadScheme` (`0x0067f0f4..0x0067f145`) shifts X by `screen_w - 800`. Click (`0x0067fb9e`) toggles `KUiStrengthRank` (`0x006f30a0`). | Live-synced from `player_word_ee as i16` (`223-255`), but shows `"0"` on `<= 0`, no width shift, click unbound. | **Partial gap (`TASK-15-28`)** |
| `Ico-Life`, `Ico-Mana`, `Ico-Sta` | `0x0067dd2b..0x0067de56`: horizontally slide along bar right fill edge (`bar_left + floor(bar_w * ratio) - ico_w / 2`) and blink (`frame 0/1`) when `ratio <= 0.20` (`0x00875a38`). | Static positions; never blink. | **Gap (`TASK-15-28`)** |
| Buff / Status Hover Tooltips | `0x0067de80..0x0067e274` + `0x0067e4f0..0x0067e598`: hovering `StatusPic*` registers with `g_MouseOver` (`0x00bd63f0`) and formats title (from `[0x008f70d8]` = `0x0098dba8` 164×256 table / `StatusPic*` `$` / `CustomStateDesc`) + remaining duration (`"%s\nCòn lại: %d giờ %d phút %d giây"` / `"%d phút %d giây"` / `" còn: %d giây"` / `"N/A giây"`). | `role_status_hud.rs:453-518` draws icons & countdowns only; `LocalStatusDescriptor.title` & `payload` unread. | **Gap (`TASK-15-28`)** |

---

## 6. Remaining Open Unknowns

- **`U-HUD-1` (`KUiNoticeFuncZone` `Btn3V3` `OperationRequest(0xc6)` countdown wire source):** `Btn3V3` draws a `mm:ss` timer via `OperationRequest(0xc6)` (`0x0066b670`), whose backing 3v3 arena server packet is part of the unverified `S2C`/`C2S` arena protocol (`R-06A`/`R-06B`). **Impact:** `TASK-15-29` implements map-ID gating (`8000 | 6068`) and toggle dispatch for `Btn3V3` and leaves the `mm:ss` countdown label anchored to `TODO(FEAT-15-29)` / `U-HUD-1` until `R-06A` resolves the arena timer packet.
- **`U-GAP-3` remaining non-HUD slice:** The 8 absent NVN/Killer/Dice INIs (`arena.rs`, `bounty.rs`) and `KUiHelper`/`KUiHelper2`/`KUiTrusteeship`/`KUiCountDown` remain owned by `R-05A`.

---

## Addendum (2026-12-17)

Exact `z_unpacked.exe` disassembly checks (`objdump -d -M intel`, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) pinning two sub-contracts for `TASK-21-19-01` and `TASK-21-19-02`:

1. **Equipped durability filters (`GetGameData 0x35`, `0x00411340..0x00411540`):**
   - `0x004113eb`: calls `GetGenre` (`0x004b3820`) and skips items where `genre != 0`.
   - `0x004113fa..0x00411412`: skips `detail == 0x6b` (`107`) or `detail == 0x70` (`112`).
   - `0x0041141a..0x00411436`: the two indestructible/exempt helpers are `0x004b40a0` (`genre == 0 && (0x71..=0x75)`, armory/coats) and `0x004b40f0` (`genre == 0 && (0x77..=0x79)`), not a bitflag.
   - `0x004114c5`: tracks the minimum percentage with strict `<` (`jge skip`) over slots `0..36`, so equal minimum percentages retain the lower slot index.
2. **Client-side player follow threshold (`OperationRequest 0x10` `0x0040b28f` & `KNpc` follow loop `0x0058fcde..0x0058fe8f`):**
   - `0x0040b314..0x0040b31e` sets NPC flag `0x20000` alongside `[local+0xbb4] = target_dwID` and `[local+0xbb8] = target_idx` after confirming target `kind == 5` (`NpcKind::Player`).
   - When flag `0x20000` is active (`0x0058fdc1`), `0x0058fe06..0x0058fe28` checks Euclidean MPS distance `dist > 0x46` (**`70` MPS**) for non-kind-6 targets (players have `kind == 5`) before computing the step via `0x00510820` and issuing `SendCommand` (`0x0049ebd0`).
   - `0x0058fd23`/`0x0058fd3a`: clears/stops when the target entity is missing or its `dwID` no longer matches `[local+0xbb4]`.

## Addendum (2026-12-28) — TASK-15-30-01

`DawnUiShell::draw_list_with_overlays` builds each screen's draw list from its own `UiTree` and then merges the parts. `UiTextCmd::widget` carries the tree-local `WidgetId` after the merge. The first `cargo test -p jx2-screens --test chat_commands_links_news_tests` run matched the chat tab text `Tổng hợp` when it looked up the news root by `WidgetId` alone.

Use `build_draw_list_at` on the mounted news screen's tree to verify the root's emitted text and its absence while hidden. Check the assembled host frame for the expected text command and the absence of the retired synthetic widget ID. A combined-list lookup by text could match a duplicate from another screen, and a lookup by rectangle would mask changes in the geometry being tested. The per-tree renderer preserves the widget ownership information needed by these assertions.

## Addendum (2026-12-28) — TASK-15-30-02: Deferred by KUiLoading baseline regression

- **Decision:** Skip `TASK-15-30-02` in this batch until the `TASK-15-48-02` (`f5a2b0af`) `KUiLoading` cached-`VfsFailure` regression is remediated on `main` (recommended as its own task `TASK-15-48-05`) and the task branch is rebased.
- **Alternatives considered:** (1) pause until the upstream regression is fixed; (2) implement without touching `KUiLoading` and document 7 baseline failures; (3) fix the out-of-scope `KUiLoading` guard inside `TASK-15-30-02`.
- **Rationale:** `Task-15-30-02.md` Pre-flight #2, Step 4, and `Done when` #3 require all five HUD suites green, and STOP #3 gates `BtnRoleInfo` clicks. Seven pre-existing failures on clean `main` `c5e83b86` (including two direct `BtnRoleInfo` click tests) stem from `host.rs:13855-13943` opening `LEGACY_LOADING_HASH` on cached `VfsFailure(200)` and never closing it while `region_grid` is `None`. `docs/ENGINEERING_QUALITY_GATE.md` §8.2 requires 100% pass on affected targets, and `docs/02_TASK_EXECUTION_FRAMEWORK.md` §2.1/§6 forbids folding out-of-scope fixes into an unrelated task.

## Addendum (2026-12-28) — TASK-15-48-05: KUiLoading `VfsFailure` Guard Resolved (`TASK-15-30-02` Unblocked)

- **Fix:** Exposed `WorldMapRuntime::has_failed_vfs_load(map_id)` (`crates/jx2-screens/src/world_map_runtime.rs`) and updated `ScreenHost::tick_with` (`crates/jx2-screens/src/host.rs`) so map-transition `KUiLoading` (`LEGACY_LOADING_HASH`) is neither opened when `vfs_ref.is_none()` / `has_failed_vfs_load(subworld_id)` nor left stuck open after a fresh `VfsFailure` or `subworld_id == 0`.
- **Verification:** All 7 previously failing HUD tests (`chat_legacy_layout_tests`, `hud_resolution_anchoring_tests`, `hud_zorder_layering_tests`, `social_legacy_interactions_tests`) plus `role_preview_tests`, `login_flow_tests` (extended with cached `VfsFailure(200)`, fresh `VfsFailure(9999)`, and post-failure `BtnRoleInfo` click assertions), `map_change_f3_and_visual_tests`, `world_entry_tests`, and `jx2-screens --lib` pass (200/200 green). `TASK-15-30-02` is unblocked.

## Addendum (2027-01-02 — R-20B: `KUiNoticeFuncZone` §3.5 `Btn3V3` Countdown Producer)

- **Clarification to §3.5 (`KUiNoticeFuncZone` `0xd0b47632`):** `OperationRequest(0xC6)` (`0x41C807 -> 0x548110`) is a client-local getter on `TSingleton<K3V3Hall_Client>` (`0x547E40`), not a wire send. Its network producer is **`S2C 0x9A`** (`0x4EDFD0`, `module_id == 0`) -> `K3V3Hall_Client::Require` (`0x547F80`: `op=0x64` active state, `op=0x66` remaining frames, `op=0x69` `CoreDataChanged(0xAF)` refresh, `op=1` `CoreDataChanged(0xB0)` clear), ticked `-1/tick` at 18 TPS by `0x547ED0` and drawn at `(btn_x - 41, btn_y + 5)` in yellow (`0xFFFFFF00`, border `0xFFFF8001`, font `16`) for `1..=5400` frames (`"mm:ss"`). See [`world-hud-3v3-weapon-effect-worldmap-re.md`](world-hud-3v3-weapon-effect-worldmap-re.md) Addendum (2027-01-02) (`TASK-05-23`, `TASK-15-52`).
