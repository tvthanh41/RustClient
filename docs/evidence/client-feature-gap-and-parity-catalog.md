# Evidence: Client Feature Gap & Discrepancy Catalog (Post-FEAT-23)

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (paired with `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` — 15 PAKs, 124,422 unique entries — and workspace HEAD `5d01fb7` on `feat/FEAT-23-full-legacy-parity`)
- **Date:** 2026-12-16
- **Confidence:** observed (PE RTTI / world-entry `objdump` disassembly + 15-PAK hash verification + exhaustive source audit across all 18 Rust crates; individual deeper mechanics marked as `U-GAP-*` for follow-up research)
- **Reproduce:**
  - World-entry HUD census: `objdump -d -M intel --start-address=0x00623310 --stop-address=0x006233c5 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (follow `call 0x7aa768` -> ctor -> RTTI vtable).
  - PAK hash verification: scan `const LEGACY_*_HASH` in `crates/jx2-screens/src/**` against all 15 `PACK`/`KAPK`/`EOPI` archives in `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak`.
  - Settings diff: extract literal `\settings\*.{txt,ini,tab,cfg}` strings from `z_unpacked.exe` (255 paths) and diff against `crates/**/src/**/*.rs` (203 referenced; 90 missing).
  - Workspace marker & parity audit: scan `crates/**/src/**/*.rs` for `TODO(FEAT-23-STAGE2)`, `#[allow(dead_code)]`, `ParityScreenModule`, `ServerPacket::RawUnknown`, `ClientPacket::RawUnknown`, and `OpenTarget`/`SwitchTarget`.
- **Used by:** [docs/tasks/RESEARCH/INDEX.md](../tasks/RESEARCH/INDEX.md) (`R-01` through `R-18B`, 25 research tasks)

---

## 1. Executive Summary & 5 Systemic Root Causes

Even after FEAT-23 (`655/655` tasks marked completed at HEAD `5d01fb7`), the client remains far from legacy feature parity. The gap is **not** isolated missing widgets—it is systemic across world HUD spawning, UI rendering, live reachability, S2C/C2S wiring, settings tables, Lua bindings, and rendering/text/audio fidelity.

### Headline Metrics
- **World-entry persistent HUDs:** Legacy `z_unpacked.exe` spawns **17 `OpenWindow` KUi HUD classes** at `0x00623338..0x0062338d`; Rust `host.rs:1637-1658` spawns only **8** (`QuickBar`, `SkillBar`, `Minimap`, `PartyHud`, `RoleStatus`, `SystemStatus`, `GatherProgress`, `InteractiveBar`). **`KUiIbMainButton` ("Ngự Các" / Imperial Bureau) and 8 other persistent HUDs are never spawned.**
- **FEAT-23 `ParityScreenModule` screens (`14/14`):** Every single module in `crates/jx2-screens/src/host/` paints synthetic dark boxes/text over legacy layouts (`prepend_panel_background` / `append_solid_box` / `push_overlay_text`) instead of wiring real PAK widgets. **5 of 14 are completely unreachable in live play** (`ib_shop`, `enhance`, `mail`, `bounty` sub-screens, `collection` except via F3 Pet tab).
- **Fabricated / missing PAK hashes:** Of `131` `LEGACY_*_HASH` constants in `jx2-screens`, **`15` are absent from all 15 PAKs** (`7` fabricated sequential placeholders in `alerts.rs`/`help.rs`, `8` absent NVN/Killer/Dice hashes in `arena.rs`/`bounty.rs`), plus `2` intentional synthetic prompt clones (`0x6c932e88`, `0x6c932e87`).
- **Stage-2 integration debt / dead code:** Workspace scan finds **`227` markers across `38` files** (`jx2-screens: 140`, `jx2-world: 46`, `jx2-app: 14`, `jx2-combat: 9`, `jx2-protocol: 8`, `jx2-social: 8`, `jx2-audio: 1`, `jx2-ui: 1`), dominated by `TODO(FEAT-23-STAGE2)` and `#[allow(dead_code)]` helpers written in FEAT-23 but never called from `host.rs` or `game_session.rs`.
- **Protocol coverage:** **`60/141` S2C** opcodes and **`20/84` C2S** opcodes still dispatch as `RawUnknown`; many decoded packets/sub-opcodes are dropped or opaque (`S2C 0x7a`, `0x28 5..=8`, `0x32/0x07`, `0x34`, `0x3e`, `0x62`, `0x7c`, `0x7f`, `0x31`, `0xa6`, `C2S 0x26/0x55/0x57/0x68/0x6a/0x49`).
- **Config tables:** **`90/255` literal `\settings\*` paths** in `z_unpacked.exe` are unreferenced in Rust source; `EnhanceCatalog` loads `33` tables but reads `1`; `CraftCatalog` loads `12` but reads `1`.
- **UI widget framework:** Out of `57` legacy `KWnd*` RTTI classes, **`14`** are wired, **`16`** are declared-but-orphaned/incomplete, and **`21`** are unimplemented.
- **Lua scripting:** **`67/275`** legacy `KLuaScript` bindings registered (`208` missing); `ShortcutRuntime` VFS/world/UI state is never bound in `host.rs`, leaving `14` core globals + `9` `ScriptAuto` compat globals as live no-ops.

### 5 Systemic Root Causes
1. **Missing World-Entry HUD Spawning:** `host.rs` only opens 8 persistent HUDs, omitting `KUiIbMainButton`, `KUiPlayerBar`+`KUiRoleButton`, `KUiAntiEnthrallment`, `KUiNewsMessage`, `KUiNoticeFuncZone`, `KUiMsgCentrePad`, `KUiComposeProgress`, `KUiEquipmentRepairAlert`, and `KUiCarryAlert`.
2. **Synthetic Debug-Overlay UI + Unreachable Triggers:** All 14 FEAT-23 parity screens draw text/boxes over PAK layouts, use synthetic button names, and/or have no live trigger (hotkey, HUD button, `on_open_ui`, or NPC dialog). `ib_shop.rs` even opens `LEGACY_IB_OTHER_TYPE_HASH` instead of `LEGACY_IB_FRAME_HASH`.
3. **Stage-2 Integration Debt (Orphaned Helpers):** FEAT-23 added rich logic modules (`jx2-item`, `jx2-combat`, `jx2-social`, `jx2-quest`, `jx2-app`, `jx2-screens`) without wiring them into `host.rs`, `game_session.rs`, or `world.rs` (`TODO(FEAT-23-STAGE2)`).
4. **Protocol, Config, Widget & Lua Coverage Ceilings:** `60` S2C / `20` C2S `RawUnknown`, `90` unreferenced settings tables, `21` unimplemented `KWnd*` classes, `208` missing `KLuaScript` bindings, and `5` unhandled `SwitchTarget`s (including F9/Ctrl+H PK) / `6` unhandled `OpenTarget`s.
5. **Placeholder / Incorrect Visual, Text, Audio & Options Wiring:** Blade trails, weather, shadows, `DecorateModelInfo`, DDS `.spr`, mantle/wing/aura, `<pic=N>` emotes, clickable item links, `AudioDirector::on_weather_changed`/`play_game_audio_events`, `adjust_volume` double attenuation, and `OptionsScreen` toggles are unwired, stubbed, or visibly wrong.

---

## 2. World-Entry Persistent HUD Audit (`z_unpacked.exe 0x00623338..0x0062338d` vs `host.rs:1637-1658`)

Observed via `objdump` on `0x00623338..0x0062338d` (following `call 0x7aa768` -> ctor -> RTTI vtable):

| Call VA | Ctor VA | Legacy `KUi*` Class(es) | Legacy Role | RustClient Status |
| :--- | :--- | :--- | :--- | :--- |
| `0x00682080` | `0x00681930` | `KUiMiniMap` | Minimap HUD (`0xa1b1d57c`) | Spawned (`host.rs:1643`); pan/flag/despos orphaned |
| `0x0067f940` | `0x0067eb60` | `KUiRoleStatus`, `KUiRoleStatusVirtualWnd` | Character status HUD (`0x96211aae`) | Spawned (`host.rs:1645`); wounds/exp/rank/buff tooltips missing |
| `0x0067fa10` | `0x0067ea60` | `KUiRoleStatus`, `KUiRoleStatusVirtualWnd`, `KUiSystemStatus` | System status HUD (`0x3c92c2b5`) | Spawned (`host.rs:1646`); realm title only |
| `0x0067d980` | `0x0067d890` | `KUiTeamOverview` | Party HUD (`0x0fd376e4`) | Spawned (`host.rs:1644`); click-menu/scroll orphaned |
| `0x0067c850` | `0x0067c5b0` | `KUiGatherProgress` | Gather progress HUD (`0xcef6b2cb`) | Spawned (`host.rs:1647`) |
| `0x0067c470` | `0x0067c140` | `KUiComposeProgress` | Craft/Compose progress HUD | **Missing** (no spawn, no layout) |
| `0x0067bdb0` | `0x0067b950` | `KUiSkillBar` | Left/Right skill slot bar (`0xbf32c1af`) | Spawned (`host.rs:1642`); `txtCurBooks` hidden |
| `0x00669d80` | `0x00667d10` | `KUiMsgCentrePad` | Message centre / HUD chat pad | **Missing** as separate HUD (chat panel composed separately at `host.rs:1461`) |
| `0x00677ec0` | `0x00676180` | `KUiPlayerBar`, `KUiRoleButton` | Player status/role bar (`0x0c294e41` composed with chat) | Partially composed (`host.rs:1461`); `KUiRoleButton` missing |
| `0x0067b4c0` | `0x0067a720` | `KUiQuickBar` | QuickBar (`0xf6ac8088`) | Spawned (`host.rs:1641`); expand/lock buttons orphaned |
| `0x00678ff0` | `0x00678d50` | `KUiAntiEnthrallment` | Anti-addiction icon badges (`防沉迷系统界面.ini`) | **Missing** (spawned/hidden in `alerts.rs` only as synthetic panel) |
| `0x00675790` | `0x00673b60` | `KUiInteractiveBar` | Collapsible social/interaction bar (`0xf9a4d907`) | Spawned (`host.rs:1648`); `BntJiaoHu8/10` broken, 3 buttons mismapped |
| `0x00672550` | `0x00671ed0` | `KUiNewsMessage` | Marquee/news HUD | **Missing** (news queue exists in `game_session.rs`, no HUD screen) |
| `0x00671370` | `0x00671140` | `KUiEquipmentRepairAlert` | Equipment durability repair alert HUD | **Missing** (synthetic `alerts.rs` only, fabricated hash `0x710a3302`) |
| `0x00670f50` | `0x00670d90` | `KUiCarryAlert` | Carry-weight / overweight alert HUD | **Missing** (synthetic `alerts.rs` only, fabricated hash `0x710a3301`) |
| `0x0066d490` | `0x0066c4b0` | `KUiIbMainButton` | **IBShop ("Ngự Các") main HUD button (`0xafbd6ec0`)** | **Missing** — never opened anywhere in `host.rs`; `ib_shop.rs` unreachable |
| `0x0066bbb0` | `0x0066b510` | `KUiNoticeFuncZone` | System notice / function zone HUD | **Missing** |

---

## 3. Audit Matrix of All 14 FEAT-23 `ParityScreenModule` Implementations

Cross-cutting defect: all 14 modules unconditionally draw `prepend_panel_background` + `append_solid_box` / `push_overlay_text` in `draw_screen_overlay`, obscuring legacy PAK widgets and bypassing native list/grid/edit controls.

| Module (`crates/jx2-screens/src/host/`) | Legacy PAK Hash Status | UI Rendering Fidelity | Live Gameplay Reachability | Wire Protocol / S2C Status |
| :--- | :--- | :--- | :--- | :--- |
| **`alerts.rs`** | **4 fabricated sequential hashes** (`0x710a3301..04`, `TODO(FEAT-23-STAGE2)`); 100% synthetic `ALERTS_PANEL_INI` | Painted text/box only (`454-545`); duplicates real `LEGACY_COUNTDOWN_DIALOG_HASH` | Auto-opens on `S2cCountDownDialog`; `BntJiaoHu6`; provisional `ui_id 1002/1003` | `C2sCountDownChoice` typed; Carry/Repair/CancelFollow/Follow local-only (no C2S) |
| **`arena.rs`** | 18 real hashes (`25-42`) | Synthetic fallback buttons (`203-243`) + painted overlay (`540-577`) | Hotkeys `K` / `Ctrl+K`; `on_open_ui 0x0019`; no HUD button (chat buttons hidden) | `0x5b`/`0x5c` typed; FightTeam `C2S 0x68` emits **`RawUnknown` zero-filled bodies** (`263-294`); `SetFullWindow`/`Set3D`/`SwitchScreen`/`HoldCursor`/`PrintScreen` local-only stubs (`391-416`) |
| **`battlefield.rs`** | 5 real hashes (`26-30`) | Synthetic fallback buttons + painted overlay (`542-603`) | Hotkey `B`; `BntJiaoHu9`; `on_open_ui 0x0018`; `ShowTopScore()` unhandled; chat buttons hidden | `BtnRefresh`/`BtnTogglePk` typed; `TurnTo` local; `MouseAction` `MoveTo/Menu/EmoteMenu/Say` no-ops; `WeaponEffectActive` local stub |
| **`bounty.rs`** | 8 real hashes (`24-31`) | Synthetic fallback buttons + painted overlay (`517-552`) | **`on_open_ui 0x001a` only (DailyGuide)**; Killer/MonthlyGoals/Dice **unreachable** | WantedBoss (`0x6a`) & RollAItem (`0x52`) emit **`RawUnknown`** (`222-269`); `SwitchPrivateMsgMode` local stub |
| **`collection.rs`** | 3 real hashes (`29-31`) | PAK layout loaded/composed, but painted overlay + synthetic `< Prev`/`Next >`/`Collect` boxes (`877-973`) | No hotkey/HUD/`on_open_ui`; only via F3 Tab 2 Pet Book action (`653-658`) | `C2sCollectionOper` (`0x64`) typed, but `sub_cmd` hardcoded `0` & `tail_32` zeroed |
| **`crafting.rs`** | 6 real hashes (`32-37`); `BaguaCompose` passes `(HASH, HASH)` never loading PAK (`206`); `LifeSkillIcon` unused | Painted overlay (`544-623`); no recipe/material widgets | `BntJiaoHu8` & F5 LifeSkill buttons all open `ComposeItem` (`402-408`); **`NewGather`, `BaguaCompose`, `SwordCollector`, `ComposeMount` unreachable** | Typed sends (`0x2e`, `0x51`, `0x58`, `0x59/0x5a`, `0x61/0x62`) with hardcoded params (`params: [0; 4]`); `BtnStopGather` local-only |
| **`enhance.rs`** | 9 real hashes (`31-39`) | Painted overlay (`825-953`); no item drag-drop slots (cycles bag blindly) | **Completely unreachable** (no hotkey, HUD, `on_open_ui`, or NPC trigger) | Typed sends (`0x26` subs, `0x30`, `0x31`, `0x2c`, `0x32`, `0x33`, `0x50`, `0x58`), but `EnhanceItem2 { param: 1 }` and `StuffEpurate { param1: 1, 0, 0 }` hardcoded |
| **`friends.rs`** | 1 real hash (`0x701d2957`) | Painted overlay over `MemberList` (`612-739`); no row select/edit/group UI | `F6` & `BntJiaoHu3`; `Chat` `BtnHaoYou` (`SCRIPT_CHAT_TOGGLE_FRIENDS`) **unhandled in `host.rs`** | `prepare_action` emits `C2S 0x72` as `RawUnknown`; **`on_parity_s2c` NOT implemented (`251`)** -> live `S2C 0x3e` never populates `FriendListStore` |
| **`help.rs`** | **3 fabricated sequential hashes** (`0x5d9210a1`, `0x5d9210a2`, `0x6b214401`, `TODO(FEAT-23-STAGE2)`); 100% synthetic `HELP_PANEL_INI` | Painted overlay with 4 hardcoded topics (`378-454`) | `F1`/`/Help`/`/bz`; ESC Trusteeship; F5 `BtnHelp`; `on_open_ui 1001` provisional. **`BntJiaoHu10` & Options `BtnHelp` swallowed by `host.rs:10959` into `OptionsScreen::show_help`** | CD-Key typed (`0x6e`, `0x6f`); Trusteeship toggle local-only |
| **`ib_shop.rs`** | 5 real hashes (`27-31`); opens `IB_OTHER_TYPE` instead of `IB_FRAME`, never opens `IB_NAV`/`IB_PREVIEW` | Painted overlay (`527-615`) | **Completely unreachable** (`KUiIbMainButton` never opened; no hotkey/`on_open_ui`; `Open("equipshop")` rejected at `358`) | Checkout sends `C2S 0x55 sub 0x00` via `send_notify_envelope` (unverified); no `on_parity_s2c` |
| **`left_pearl.rs`** | 3 real hashes (`24-26`); `LEFT_PEARL_FILTER` never opened | Painted overlay (`410-504`); no slot grid/drag-drop | F3 Tab 0 `btnLeftPearl` (`item_screen.rs:803`); no hotkey/`on_open_ui`; `Bag`/`Filter` unreachable | Typed sends `0x6b`/`0x6c`/`0x6d`; pearl catalog rules minimal/unverified |
| **`mail.rs`** | 5 real hashes (`28-32`); only opens `POST_OFFICE_FRAME`, never sub-panels | Painted overlay (`492-638`); **no compose input widgets** (fields only set in tests/Reply) | **Completely unreachable** (no hotkey, HUD, or `on_open_ui`) | Outbound `C2S 0x69` via `SendRaw` unverified, no attachments/postage; **`on_parity_s2c` NOT implemented (`169`)** & `S2C 0xa6` missing from `S2cOpcode` |
| **`meridian.rs`** | 1 real hash (`0xe044acb4`) | Painted overlay (`835-935`) + painted boxes on F3 (`787-830`); no acupoint node graph | Hotkey `J` & F3 `LevelUpFairBtn`; `Chat` `BtnMeridian` (`SCRIPT_CHAT_TOGGLE_MERIDIAN`) **unhandled in `host.rs`** | **Meridian panel sends 0 C2S packets** (`BtnTypeNext`/`BtnNodeNext` local-only); only piggybacks F3/Pet/MP callbacks |
| **`parade_item.rs`** | 1 real hash (`0x69000935`) | Painted overlay (`301-369`); never renders equipment icons/tooltips or model preview; `eft`/`left` only change yaw step | `BntJiaoHu5` (`Open([[viewequip]])`); not in right-click menu | `C2sViewEquip` (`0x3a`) typed, but **ignores `selected_entity()`** and always inspects `remote_player_ids().first()` (`79-84`) |

---

## 4. Completely Missing Features (0% Implemented)

### 4.1 Economy & Items
- **Auction House (`auctionpad.ini`)**: 0% (no protocol, domain state, or UI; only a VFS hash test at `jx2-vfs/tests/hash_tests.rs:38`).
- **Offline Trade / Offline Stall (`KUiOfflineTrade`)**: 0% across all crates.
- **EquipFeed (Equipment Feeding)**: 0% (`\settings\item\equip_feed\*.txt` 8 tables unreferenced).
- **Dedicated EquipEvolution**: 0% (`equip_evolution.txt` unreferenced; routed as alias to generic `EnhanceItem` at `host/enhance.rs:404`).
- **Mail Item Attachments / Postage / COD / Return Mail**: 0% in `build_send_mail` (`jx2-social/src/mail.rs:465-516`); `C2sMailOperation` covers only subs `0, 4, 6, 7, 9`.
- **Yinpiao / Special Trade Currency Server Sync**: 0% (`trade.rs:340-390, 502-520` local-only orphaned; `U-1`).
- **VIP Card Runtime Effects (`\settings\vip_card.txt`)**: loaded in `IbShopCatalog::vip_cards` (`shop_catalog.rs:420, 504`), 0 production callers.

### 4.2 UI Screens & HUDs
- **Unimplemented `KUi*` screens** (from 249 RTTI classes; 186 were missing in pre-FEAT-23 audit, and FEAT-23 only covered subsets via synthetic modules):
  - **IBShop sub-windows**: `KUiIbPreview` (try-on 3D preview), `KUiNavigationPad`, `KUiResultPad`, `KUiSilverPad`, `KUiPersonInfo`, plus `IB_交易结果.ini` / `IB_碎银.ini`.
  - **Guild / City**: `KUiCityManager`, `KUiTongMelee`, `KUiTongSalary`, `KUiTongCreateSheet`, `KUiTongCreateConfirm`, `KUiTongAssignBox`, `KUiTongAssignTitle`, `KUiTongAttributes`, `KUiTongMember`, `KUiTongGetString`, `KUiTongUpdateTitleName`, `KUiJbz`.
  - **Progression / Activities**: `KUiCharmFrame`/`Main`/`Page`/`Rank`, `KUiFair`/`KUiFairHelp`, `KUiStateChess` (HUD `BntStateChess`), `KUiYunBiao`, `KUiFyjh`, `KUiOtherPlane`, `KUiPopFrame`/`KUiPopPage`, `KUiRegAward`/`KUiRegDialog`, `KUi3EElf`/`KUiSprElf`, `KUiCdkeyActivity`, `KUiLuckyBox`, `KUiMissionAward`.
  - **Bag / Lock / Security**: `KUiExtendBox`, `KUiForceUnlock`, `KUiInputDynamicPassword`, `KUiTradeConfirmSeparate`, `KUiOfflineTrade`, `KUiEquipShopList`.
  - **System / Startup / HUD Aux**: `KUiNoticeFuncZone`, `KUiRoleButton`, `KUiLogo`, `KUiPlayVideo`, `KUiLoading`, `KUiAntiPlug`, `KUiAntiEnthrallment` (real badges), `KUiTrusteeship`, `KUiKeyboard`/`KUiKeyboardButton`, `KUiInformation2`/`KUiInformation3`/`KUiInformationTimeCount`, `KUiMessageBox`, `KUiMidDlgMsgWnd`, `KUiLargeMsg`, `KUiFloatMsgWnd`, `KUiSysMsgCentre`, `KUiCarryAlert`, `KUiEquipmentRepairAlert`, `KUiCountDown` (real PAK layout), `KUiFollowCountDown`, `KUiTimeGuage`, `KUiFollowInfo*`, `KUiInputPos`, `KUiInteractiveBox`, `KUiQuickSubBar`, `KUiRoleStatusVirtualWnd`, `KUiWorldmapButton`, `KUiFlashButton`, `KUiAnchor`, `KUiMask`, `KUiInit`, `KUiHealthGame`, `KUiGetMoneyWndEdit32`, `KUiNumberWndEdit32`, `KUiSetNewPasswordWndEdit32`.

### 4.3 Social & Progression
- **Interactive Marriage**: read-only `MarriageInfoView` only; 0% propose/ceremony/divorce actions or C2S packets.
- **Emotes & Interactive Player Actions**: 0% emote picker/sprite/code parser (`情绪互动动作表.txt` unreferenced) and 0% UI for `C2S 0x3d..0x3f` interactive actions (`send_interactive_*` orphaned).
- **Voice Chat**: 0% capture/codec/protocol/UI.
- **Pet Full Lifecycle**: no S2C pet roster/stat/book/feed/level-up/compose state machine or client AI; `\settings\item\{pet_feed,pet_feed_interactive,pet_level_up,pet_settings.ini}` and `\settings\player\pet\pet_{book_consume_speed,compose_rate,compose_rate_level}.txt` unreferenced.
- **Gu System (`Cổ`)**: `gu_setting.ini`, `gu_matrix_title.txt` unreferenced; no state/protocol.
- **Momentum (`Sát khí`)**: exists only as unwired checks in `jx2-combat/src/validator.rs:58,520,614`; no state storage or S2C sync.
- **Guild Storage (`ROOM_GUILD_BOX = 19`) / Guild Melee / CityManager / Salary Payout**: no dedicated actions, state, or S2C decoders.
- **Server-Synced Blacklist**: 100% client-local `Vec<String>` (`jx2-social/src/friends.rs:197-236`), no persistence or wire sync.

### 4.4 Rendering, Typography, Audio & Platform
- **3D UI Preview Widgets**: `KUiIbPreview`, F3 Tab 2 `PetView` 3D model, `KWndNpcView`, `KWndModel`, `KWndModel_Dice`.
- **CJK / Non-TCVN3 Fallback Font**: only `NoFallbackFont` exists (`jx2-text/src/font/fallback.rs:35-50`); `jx2-render/src/text/renderer.rs:260-267` maps only TCVN3 bytes.
- **Environment / Post-FX**: `color_adjustment.ini` color grading, water reflections/animation, skybox/cloud layer, distance fog, camera rotation/smooth zoom, mesh/texture LOD, map-transition fade/loading overlay.
- **Startup / Video Screens**: `KUiLogo`, `KUiPlayVideo`, `KUiLoading` absent; `main.rs` boots directly to Login.
- **Auth Security & Network Resilience**: no Bishop Dynamic Password / Matrix Card / SRD (2FA) flow, no Anti-Plug / Anti-Bot (`C2S 0x49`), no Bishop/GameServer auto-reconnect, no DNS hostname support in `connectings.ini` (`install_root.rs:236-273`).
- **Config Persistence**: `UiConfig.ini` unimplemented (`combat_input.rs:116` hardcoded defaults); window positions/chat filters/Options toggles not persisted.
- **Platform / Packaging**: no macOS `.app` bundle/Info.plist/signing, no Linux `.desktop`/AppImage/archive packaging (`jx2-xtask/src/lib.rs:160-208`); no `WindowEvent::Ime` handling in `main.rs`/`host.rs` for Vietnamese Telex/VNI or CJK input.

### 4.5 Unreferenced `\settings\*` Config Corpus (`90/255` Literal Paths)
Unreferenced in `crates/**/src/**/*.rs`:
- **Equip Feed (8)**: `item\equip_feed\{common_enhance_ef_feed,common_enhance_ef_reset_grow,common_enhance_ef_reset_unlock,equip_evolution,equip_feed_attr_group,equip_feed_exp,equip_feed_grow,equip_feed_unlock}.txt`.
- **Pet & Gu (7)**: `item\{pet_feed,pet_feed_interactive,pet_level_up,pet_settings.ini,gu_matrix_title,gu_setting.ini}`, `player\pet\{pet_book_consume_speed,pet_compose_rate,pet_compose_rate_level}.txt`.
- **Item Rules & Display (12)**: `item\{abrade_rate.ini,addendasfx,book_appendix,fu_info,item_attr_match,item_effect,item_extend_display,item_inhesion_attr,item_knife_stone,item_setting.ini,itemattr_ext,itemvalue,surface}.txt`, `missle_res.txt`.
- **Progression / Rank / Activities (10)**: `fair.txt`, `fair_star.txt`, `player\{charm_level,charm_rank,faction_bounce,life_level_inc,muti_exp_info,reputation,reputationlevellimit,route_uniform,xvx_rank}.txt`, `online\{cdkey_activity,invite}.txt`, `online\monthly_goals\task_main.txt`, `activity_interface\activity_interface_condition.txt`, `pop\{pop_data,pop_family}.txt`, `datacfg\large_msg_info.txt`.
- **NPC / NPCRes (24)**: `npc\npc_settings.ini`, `npc_wuxing.txt`, `npcres\{decorateeffectinfo.ini,冒血相关.txt,动作特效表.txt,动作编号表.txt,变身后动作表.txt,图形常用动画名称.txt,情绪互动动作表.txt,摆摊模型级别表.txt}` and the 16 `{标准,魁梧,性感,娇小}女主角/男主角{头部,躯体,下身,坐骑}.txt` body-part tables.
- **System / Object / UI (5)**: `color_adjustment.ini`, `game_setting.ini`, `portrait.ini`, `obj\money_obj.txt`, `obj\obj_name_color.ini`.

---

## 5. Implemented-but-Incorrect, Partial, or Orphaned Features (10 Research Domains)

### 5.1 IBShop ("Ngự Các"), Economy, Merchant/Repair, Trade, Stall, Storage & Item Progression
- **IBShop (`host/ib_shop.rs`)**: `KUiIbMainButton` (`0xafbd6ec0`) is never spawned; `ib_shop.rs` opens `LEGACY_IB_OTHER_TYPE_HASH` (`0x17d567eb`) instead of `LEGACY_IB_FRAME_HASH` (`0x7049267f`), never opens `IB_NAV`/`IB_PREVIEW`, draws painted overlay, has no `on_parity_s2c`, and rejects `Open("equipshop")` (`358`). Checkout `C2S 0x55 sub 0x00` is hand-built (`shop.rs:1194-1199`) and unverified against server; `C2S 0x55` subs `0x02, 0x04..=0x09` unmapped.
- **Enhancement / Bagua / Gem / Suit / WeaponEffect**: `EnhanceCatalog` (`jx2-item/src/enhance.rs:506-540`) loads **33 tables**; only `equip_enhance` is read (`host/enhance.rs:886`). **32 tables have 0 production callers** (lucky/armory/cut_block/pet_sword, all 10 Bagua/LingShi/Epurate/TwinDiagram, all 6 Gem/CommonEnhance/AttrTransform, suit bonuses, `magic_desc`, all 6 WeaponEffect tables). `ItemAttributeTables` (`attributes.rs:68-162`) loads 6 armor/accessory enhance tables + `magicdesc.ini`, but `equip_enhancement()` and `magic_desc()` have 0 callers. `ItemTooltipAttributes` decodes `expire_time`/`bagua_suit_id` with 0 `jx2-ui` callers.
- **Crafting**: `CraftCatalog` (`craft.rs:140-154`) loads 12 tables; `host/crafting.rs:141-147, 470` only reads `recipes` and first `gather_skills` key. Remaining 10 tables unwired.
- **Merchant Shop / Repair / Coin / EquipShop**:
  - `GameSession::shop_buy` rejects `entry.coin > 0` with `ShopError::CoinCurrencyUnsupported` (`shop.rs:491-492`), while `validate_buy_with_coin` (`shop.rs:505`) has 0 prod callers.
  - Repair modal shows hardcoded `"0"` (`host/shop.rs:380`, `TODO(FEAT-23-STAGE2)`); `JudgeBtn`/`BtnHelp` disabled; sell modal disables quantity steppers.
  - `EquipShop` (`equip_shop_panel.rs:259-366`) uses painted overlay geometry instead of native item matrix.
- **Trade / Stall / Storage / F4 Split & Lock**:
  - Trade: Yinpiao hidden/disabled (`host/trade.rs:488, 1367`); `BtnHelp` disabled; carry fields hidden.
  - Stall: `BtnViewMessage`/`BtnLeftMessage`/`BtnHelp` disabled; partial-stack purchase hides qty steppers (`host/stall.rs:309-346`).
  - Storage/F4: `BtnSeparate`/`BtnSortOut`/`BtnHelp` disabled (`host/storage.rs:274-277`); `KUiTradeConfirmSeparate` (`host/storage.rs:1846-1999`) and `KUiItemLockOp` (`host/item_protection.rs:512-718`) are entirely orphaned (`#[allow(dead_code)]`). F4 ext-bag (`0x0fd2045a`, `item_screen.rs:1088-1100`) has `BtnPrevPage`/`BtnNextPage`/`BtnSeparateItem`/`BtnHelp` bound with `script = None`.
  - `ItemPermissionContext::from_item` (`permissions.rs:278-320`) leaves `player_state_ae`, `item_flag_c00`, `can_split` as `None`; `EquipRecycleTable` never passed into tooltips.

### 5.2 Persistent HUDs, Core UI Screens & `jx2-ui` Widget Framework
- **`KUiInteractiveBar` (`host/world_huds.rs`)**:
  - `BntJiaoHu8` (`k快捷采集按钮.spr`) is mismapped to `Open([[crafting]])` (`24,53`) -> opens `ComposeItem` instead of `NewGather`.
  - `BntJiaoHu10` (`b帮助按钮.spr`) emits `Open([[help]])` (`26,55`), swallowed by `host.rs:10959, 10993, 11005-11006` into `OptionsScreen::show_help` and never reaching `HelpUiState`.
  - `BntJiaoHu3` opens Friends list instead of AddFriend on selected target; `BntJiaoHu5` inspects lowest `dw_id` remote player instead of selected entity; `BntJiaoHu6` opens synthetic follow banner (no follow command).
  - Legacy buttons `BtnJXDailyGuide`, `BntStateChess`, `BtnEnergy` (`kui-legacy-skin-widget-bindings.md:498,510,597`) are unbound; `ImgEnergyProcess` hardcoded `100` (`world_huds.rs:271`) and `energy_pct_from_session`/`sync_interactive_bar_energy_from_session` are orphaned (`275,292`).
- **`KUiRoleStatus` (`host/role_status_hud.rs`)**: `LifeOuterWoundTxt`, `LifeInnerWoundTxt`, `HealthExp`, `CustomStateDesc`, `VirtualWnd` hidden (`17-27, 182-184`); buff/status icons (`453-518`) lack hover tooltips (`status.title`/`status.payload` unread); `BtnLevel`/`BtnRank`/`Ico-Exp` unbound; `BtnRank` hardcoded `"0"`, `Ico-Exp` `"0%"`.
- **F3 (`item_screen.rs:673-961`)**: `BtnHelp`/`TabPage_3_BtnHelp` disabled; `BtnInfoPad_5` hidden; `BtnForceUnlock`/`BtnItemUnlocking`, `AddAttrBtns`/`DecAttrBtns`, `RoleImg`/`ChangeModelView`/`SelfImage`/`RoleDetail`/`PageBook`/`ImgBook`/`BookTxt`/`txt*Wounding`/`PetView` hidden; Tab 1 `Brother`/`FightTeam`/`Mate*`/`TitleList_Scroll` hidden; Tab 2 `PetViewBg`/`ImgPetLocks`/`imgSkillBacks`/`btnButtons`/`AttrTxts`/`txtPetTitle` hidden; Tab 4 read-only.
- **F4 (`item_screen.rs:1042-1062, 2088`)**: `BtnSeparateItem`/`BtnHelp` disabled; currency/page/lock info widgets hidden; max carry cap not appended (`TODO(FEAT-23-STAGE2)`).
- **F5 & QuickBar (`host/skill_screen.rs`)**: `BGBtn_10`/`BGBtn_11` (`672-673`) and QuickBar `BtnMainExpand`/`BarLock`/`BarUnlock` (`845-872`) bound to scripts **unhandled in `host.rs`**; orphaned helpers `F5BgBtnInfo`, `quickbar_expanded/locked`, `sync_legacy_quickbar_state`, `toggle_legacy_quickbar_expand`, `set_legacy_quickbar_locked`, `LiveSkillRecipeOpen`; standalone `KUiBookAppendix` (`0xe4627a9b`) 100% orphaned.
- **Chat (`host/chat.rs`)**: 8 bound buttons **unhandled in `host.rs`** (`234-250`, `TODO(FEAT-23-STAGE2)`): `SizeBtn`, `ChatRoom_Scroll_Btn`, `BtnBiaoQing`, `BtnZhiTiDongZhuo`, `BtnFightMode_Normal`, `BtnMotionState_Run`, `BtnHaoYou` (Friends), `BtnMeridian`. Hidden HUD controls include `TabButton`, `BtnBattleGround`, `BtnFightMode_*`, `BtnListCombatState*`, `BtnList3V3Info`, `BtnListMotionState*`.
- **Guild & Party (`host/guild.rs`, `host/party.rs`)**: Guild `GuildSubOverlay` (`512`) lacks text editing & `tongtotem.txt` projection; Party `BtnHelp`/`ScrollUp`/`ScrollDown`/`ScrollNearby_Btn` have `script = None` (`151-156`); `handle_party_scroll` & `KUiTeamOverview` click-menu orphaned (`285-297, 2174-2333`).
- **Options (`options.rs`)**: 7 write-only toggles (`hide_near_player`, `allow_exchange`, `light_switch`, `show_outfits`, `show_enhance`, `game_help`, `show_help`, `345-351, 485-491, 602-614`) never read by renderer/host or persisted; `BtnHelp` swallowed; resolution dropdown `handle_resolution_dropdown_click` (`648`) orphaned.
- **Login / ConnectInfo / RoleSelect**: `login.rs` `BtnNextPage`/`BtnPreviousPage` step `±1` instead of `page_realms` (`644`); `handle_mini_keyboard_click` (`1208`) never called; `connect_info.rs` `AccountAction` (`163`) & unlock/active/continue/web scripts unhandled; `role_select.rs` `SCRIPT_ROLE_TRANSFER` (`474`), `set_create_city`, `set_create_appearance`, `update_hover` orphaned.
- **`jx2-ui` Widget Framework**:
  - `16/57` declared-but-orphaned/incomplete: `KWndProcess`, `KWndProcessShadowMask`, `KWndNpcView`, `KWndList`/`2`/`3`, `KWndDropDownList`, `KWndPopupButtonMenu`/`List`, `KWndTreeList`/`KWndScrollTreeList`/`KWndTreeItem`, `KWndPageSet`/`KWndPage`, `KWndValueImage`, `KWndShadow` (0 callers in `jx2-screens`); `KWndScrollPanel` wheel/drag never routed (`shell/mod.rs`); `KWndFadeOutText` aliased to plain text with no alpha (`UiTextCmd.color` is `[u8; 3]`); `KWndImageEffect` & `KWndHelpButton` aliased to plain image/button.
  - `21/57` completely unimplemented: `KWndButtonList`, `KWndStackList`, `KWndListTong`, `KWndMessageListBox`, `KWndMsgPeeker`, `KWndShadowMaskValueImage`, `KWndPicFrameShadow`, `KWndEffect`, `KWndShowAnimate`, `KWndPrefixText32`, `KWndImage_Piece`, `KWndInvisibleBoundaryImage`, `KWndModel`, `KWndModel_Dice`, `KWndChessBoard`, `KWndChessInfo`, `KWndHelpCenterData`, `KWndDefaultHelpResponder`, `KWndIE`, `KWndTypeManager`, `KWndJigsawSingle`.
  - Rendering/shell bugs: DDS `.spr` returns `None` (`render/sprites.rs:214-217`); inline popup z-order/clipping bug (`draw_list.rs:1079-1178`); `set_dynamic_tooltip_resolver` 0 callers (`shell/mod.rs:88`); single `ALPHA_BLENDING` pipeline (`render/renderer.rs:306-310`); tooltip delay `500 ms` unverified & no word-wrap (`widgets/tooltip.rs:3, 127-141`); `LayoutLoader::from_pak` still skips `typed == 0` by default (`loader.rs:50-76`).

### 5.3 Network Protocol (`S2C`/`C2S` Opcodes, Multiplexers & Server-Driven UI)
- **Coverage**: `60/141` S2C still `RawUnknown` (53 absent: `0x30, 0x3c, 0x3f, 0x49, 0x4e, 0x52..0x54, 0x56..0x58, 0x5a, 0x5c, 0x5f, 0x6b, 0x6f, 0x77, 0x79, 0x7b, 0x7d, 0x83..0x86, 0x8a..0x8c, 0x8e..0x91, 0x93..0x97, 0x99..0x9a, 0x9c, 0x9e..0xa3, 0xa5..0xac` [incl. `0xa6` Mail]; 7 `Unverified*`: `0x61, 0x63, 0x68, 0x71..0x74`; `0x70` decoded as `AttributeSetSync` but still named `Unverified0x70`). `20/84` C2S `RawUnknown` (1 absent `0x21`; 9 `Unverified*`: `0x2f, 0x4e, 0x4f, 0x56, 0x5d, 0x5e, 0x70, 0x72, 0x73`; 10 named no-codec: `0x47, 0x49, 0x4b, 0x52, 0x5f, 0x60, 0x66, 0x67, 0x68, 0x6a`).
- **Server-Driven UI & Multiplexers**:
  - `S2C 0x7a` (`DoScript`, `game_session.rs:4925-4935`): only parses `Open("EquipShop", ...)`; `parse_do_script_command` (`news_and_sysmsg.rs:240`) orphaned (`TODO(FEAT-23-STAGE2)`).
  - `S2C 0x28` (`PlayerShowChat`): `Talk` `b_str_id`/`b_callback` ignored; `msg_type 5..=8` dropped/orphaned (`news_and_sysmsg.rs:185`).
  - `S2C 0x32` (`PlayerAttrSyncShort`): only 13 `attr_id`s handled; `OpenUiSync` (`0x32/0x07`) uses provisional `ui_id`s (`1001` help, `1002/1003` alerts) alongside verified `0x0018..0x001a`.
  - `S2C 0x33`: only 4 subtypes handled (`0x00, 0x16, 0x17, 0x18`).
  - `S2C 0x34`: ~75 tags handled; `0x0c, 0x0d, 0x1b, 0x2d, 0x2e, 0x7e, 0x7f` unmapped; tags `0x41,0x46,0x47,0x59..0x61,0x69,0x80,0x81` stored under synthetic `0x1_0000+tag` with 0 consumers; `0x18a` `TODO(U-BK-1)`.
  - `S2C 0x3e`: 6 subs (`0x00,0x01,0x04,0x09,0x0a,0x0c`), others `UnknownSub`; only updates `GameSession.relations`, never `FriendListStore`.
  - `S2C 0x62`: 20 typed + 5 raw-parsed subs; ~28 subs `UnknownSub`; `0x08` `list_kind 10/11` unwired; `S2C 0x78` (`TongBaseRefresh`) orphaned.
  - `S2C 0x7f`: `Control` (`0x18`) and `UnknownSub` ignored.
  - `S2C 0x7c`: `tick_countdown`, `remaining_ms`, `confirm_countdown_choice`, `cancel_countdown_local` orphaned (`npc_dialog.rs:258-295`); `host/alerts.rs` bypasses `NpcDialogState`.
  - `S2C 0x31`: `padding_37`, `generator_param`, `extra_param`, `custom_tail` opaque; `handle_item_sync:5945` reads `cur_durability` as stack count for `genre != 0`, ignoring `pkt.stack_count`/`max_stack_count`; `expire_time`/`luck`/`random_seed` not projected.
  - `S2C 0x70`: only `attr_id == 0x62` consumed (`battlefield.rs:468`).
  - `S2C 0x87`/`0xa4`/`0x92`/`0x9b`/`0x9d`/`0x80`/`0x55`/`0x4c`: opaque tails/prefixes (`0x87` 62 B tail, `0xa4` `head[12..20]`, `0x92` 1024 B blob with only categories `1..5` consumed, `0x9b` 68 B entries, `0x55` `TODO(FEAT-11-04A)`).
  - `C2S 0x26`: ~90+ of 111 sub-opcodes unmapped; `C2S 0x55`: subs `0x02, 0x04..=0x09` unmapped (`0x00` hand-built); `C2S 0x57`: only `0x0e` & `0x06` called, subs `0x00..0x05, 0x07..0x0d` unwired; `C2S 0x68`/`0x6a`/`0x49`/`0x52`/`0x66`/`0x67` emit `RawUnknown`; `C2S 0x72` built as `RawUnknown` (`jx2-social/src/friends.rs:375-466`); orphaned `GameSessionParityExt` senders `0x2d, 0x3d..0x3f, 0x65, 0x48, 0x54`.

### 5.4 Combat, Skills, Missiles, Buffs & PK
- **Orphaned Stage-2 wiring**:
  - `CooldownEquipmentModifiers`, `record_cooldown_with_equipment` (`jx2-combat/src/cooldown.rs:80-219`): 0 prod callers (`world.rs:2688,2982` pass `0`).
  - `SecondarySpeedModifiers`, `compute_scaled_burst_or_ankylose_with_modifiers` (`missile/engine.rs:1324-1450`): 0 prod callers.
  - `LocalSkillRoster` extra fields (`roster.rs:62-95`), `ActiveStatusEntry` payload (`status.rs:25-52,168-175`): 0 prod callers.
  - `validate_cast_extended` (`validator.rs:439-700`): 0 prod callers (`game_session.rs:7955` calls legacy `validate_cast`), leaving non-mana costs (`mana_percent`, `gas_*`, `spirit`, `momentum`, `lingli`, `tianzi`, `love_degree`), reagents, and traps unchecked; `target_type == 3` trap state/tracking absent.
  - `SkillTable::resolve_next_skill_chain`/`resolve_sub_skills` (`skill_def.rs:838-942`): 0 prod callers; `NextSkillID`/`SubSkill1..2ID` never executed.
  - `pk.rs` spar/enmity/pk-mode builders (`pk.rs:108-136,270-286`): 0 prod callers; `SwitchTarget::Pk` (F9/Ctrl+H) is a silent no-op.
- **Procedural Lua `GetSkillLevelData` (`skill_level.rs:344-466,942-2945`)**: custom `ProcVm` ignores `Include` (`2685` silent `Nil`), lacks `%upvalue`, `:` method calls, Lua 4.0 `for k,v in tbl`, and standard string/table/math builtins.
- **Status visuals & tooltips**: `resolve_entity_status_tint` (`render_bridge.rs:2196-2208`) only handles `immobilize_root` + local `sleep_active`; `role_status_hud.rs:453-518` ignores `status.title`/`status.payload`; `skill_tooltip.rs:477-482` returns hardcoded `"0"` for `&ss_` tokens.
- **Skipped config / VFX**: `skill_adjust.txt` unparsed; `FollowingSkillBurstMode` supports only `0|1` (`world.rs:2710`); `active_local_effect_resource_ids`/`loaded_local_effect_3e_path` (`world.rs:2109-2115`) never rendered; `blade`/`blur` TODOs (`U-SFX-3`, `U-SFX-6`).

### 5.5 World Entities, FSM, Sync & Character Progression
- **`46` `TODO(...)` markers in `jx2-world/src/*.rs`** spanning `FEAT-11`, `FEAT-12`, `FEAT-13`, `FEAT-14` (timestamp cache, aux death helpers, remote `KPlayer` counterparts `FEAT-11-06-51`, login teleport fidelity, `0x25` Run/direct resync, `0x23`/`0x24`/`0x25` unread fields, `min_flags` camp flags, detached subworld producer, skill-parameterized timings, buff purge, leap durations, attr/equip consumers).
- **Ignored S2C fields**:
  - `0x23`: `raw_0b`, `field_2f`, `field_33`, `stat_fd`, `stat_105`; `PlayerNormalSyncMirror` `feature_flags`/`player_word_ee`/`stat_f9`/`stat_d4`/`stat_d8` unread.
  - `0x24`: `stats_3d_41` ignored; `aux_flags_57_5d[2..7]` ignored; `tong_banner_raw` genre/detail not applied to `active_title`; `command_params[3..5]` ignored; `slots_19_21` item-type mapping unverified (`TODO(FEAT-11-05A)`).
  - `0x25`: `flags2 >> 5` unread; `doing_hint`/`hint_value` cases beyond 1/2 unread; alive mismatch `flags1 & 0x10` not resynced; large non-local delta uses `Walk`.
  - `0x26`: `0x16 KnockBack` & `0x17 Drag` set `doing` without displacement/trajectory; `0x0f, 0x11, 0x13..0x15, 0x1a, 0x1b, 0x1d, 0x1e` discard `param_x/y/z`.
  - `0x27`: `param3` unread; `cmd_state 7, 8, 0x0a, 0x10..=0x12, 0x14` dumped to `0x2_0007..0x2_0014` with 0 consumers; `cmd_state 2` ignores `param2`/`active_cast`.
- **`NpcDoing 13..=28` (`fsm.rs:121-161`)**: collapsed onto coarse `LogicalAction`s (`Attack1`/`Attack2`/`CritAttack`/`NormalStand`/`GetUp`/`Knockback`); `render_bridge.rs:2216-2224` only resolves per-skill `.ani` for `Attack|Cast|SpecialSkill|Special1..3`.
- **`npcs.txt` (`template.rs:66-125`)**: AES-256-CBC wired, but only 14 of 53 columns parsed (skips run/jump speed, stature, level, exp, ranges, skills, resistances, drop table paths); `ai_drop_configs` has no client consumer.
- **`KObj` (`obj.rs:133-147,209-280`)**: `dir`/`state`/`param0`/`param1` stored but unused; `object.txt`/`objdata.txt` parses only hash + kind prefix (skips sprite/model/sound/light/bar/script); `0x2d` creates stub at `(0,0)`.
- **Progression gaps**: no Pet S2C state; Meridian/Fair only read `0x92` byte 0 / task fallback; Collection has `0x64` send but no S2C/container; Momentum has no state/S2C; `S2C 0x87`/`0xa4`/`0x92` opaque tails unread.

### 5.6 Social Systems (Friends, Mail, Guild, Party, Marriage, Master-Prentice, Chat)
- **Friends/Blacklist**: split-brain `GameSession.relations` vs `FriendListStore`; `C2S 0x72` untyped `RawUnknown`; `Blacklist` local-only and `ChatStore::apply_chat_channel_filtered` (`store.rs:288-292`) has 0 prod callers so blocked whispers aren't dropped.
- **Mail**: `S2C 0xa6` missing (`RawUnknown`); `S2cMailEvent` in `jx2-social/src/mail.rs` has 0 callers; `C2S 0x69` `SendRaw` unverified; no attachments/postage.
- **Guild/Tong**: `tongtotem.txt` (`parse_tong_totem_tsv`) 0 callers; `AppointMember` `right_mask_a/b` & `ModifyMemberTitle` `Sub1c` params unverified (`guild.rs:223, 269`); `list_kind 10/11` unwired (`698`); ~28 `S2C 0x62` subs unknown (`766`); `DismissTong`/`TransRes*` rejected as unsupported/no-ops (`236-254, 1015-1040`); `S2C 0x78` orphaned.
- **Party**: `apply_member_attr_overrides` (`party.rs:172-185`) orphaned; `on_team_sync_event_at`/`expire_stale_prompts` 0 callers (stale invites never expire); `handle_party_scroll` & `KUiTeamOverview` click-menu orphaned; right-click `player_interact.rs` 11-action menu orphaned (live menu still 4 actions, `229-252`).
- **Master-Prentice**: only `0x57/0x0e`, `0x57/0x06`, `0x26/0x33` wired; remaining 13 `C2S 0x57` subs unnamed/unwired; `S2C 0x7f` `Control`/`UnknownSub` ignored.
- **Chat**: `load_sent_filter` (`chatsentfilter.txt`) & `load_cost_table` (`chatcost.ini`) + `prepare_send_with_cost` all 0 prod callers (`store.rs:43-110,160-173`); `ChatChannelKind::City` read-only (`673`); `C2S 0x4b` `DynChannelMsg` no encoder; emotes & voice chat 0%.

### 5.7 Quests, Dialogs, Triggers & Automation
- **Quests**: `QuestTriggerTables` (`trigger.rs:257-450`, 5 `\settings\trigger\*.txt`) 0 prod callers; `QuestStore::project_acceptable_quests` (`store.rs:263-329`) / `KUiTaskCan` 0 prod callers & only checks `cond.kind == "Lv"`; `set_task_value_checked`, `clear_by_period`, `apply_recycle_version` 0 prod callers; `GTaskDialogEntry`/`TaskEventEntry::can_share` unused; F11 `SCRIPT_QUEST_*` & `KUiTaskCan` rendering orphaned (`host/quest_log.rs:26-37,320-379`).
- **Dialogs (`npc_dialog.rs`)**: `open_talk_with_portrait` (`205`), `remaining_ms` (`258`), `tick_countdown` (`266`), `confirm_countdown_choice` (`280`), `cancel_countdown_local` (`291`), `build_random_task_callback` (`299`) all orphaned; `open_say_extended` (`C2S 0x65`) 0 prod callers; `KUiCountDown` real layout (`0x9d3133c1`, `npc_dialog_panel.rs:33-50,260-312,979-1049`) orphaned.
- **Automation (`automation.rs`)**: `evaluate_auto_buff` (`85-102`) and `evaluate_auto_pickup` (`104-134`) `TODO(FEAT-23-STAGE2)` unwired from `GameSession::step_automation` (`game_session.rs:1520`); no auto-skill rotation / anti-autoplay handling.

### 5.8 Maps, Minimap, World Map, Search & Navigation
- **Search & Links**: `WorldSearchCatalog` (`jx2-nav/src/search.rs:54-314` for `map_search.ini`, `npc_search.ini`, `map_traffic.ini`) 100% orphaned; `WorldMapSearchState` & `sync_world_map_search_widgets` (`world_map.rs:476-525`) `TODO(FEAT-23-STAGE2)`; `MapTrafficEntry` 0 consumers; regional `map_links.ini` sections (`parse_regional_map_links_ini`, `world_map.rs:338-345`) test-only (`host.rs:3731` parses `[0]` only).
- **Minimap / Regional Map controls**: `MinimapControlState` & `btnFlag`/`btnDesPos`/`btnPandMap` (`minimap.rs:15-32,562-564`) and regional arrows/`KUiInputPos` (`world_map.rs:23-32,109-115,154,337,438-447`) all `TODO(FEAT-23-STAGE2)` orphaned/unhandled in `host.rs`.
- **Navigation**: `ObstacleGrid::set_dynamic_obstacle`/`clear_dynamic_obstacle` (`obstacle.rs:460-490`) 0 prod callers; `AStarPathfinder::is_walkable_cached` (`astar.rs:313-327`) ignores sub-cell triangles & dynamic entity occupancy; `ExtractedMap::parse` (`extracted_map.rs:24`) skips trailing hierarchical region graph.

### 5.9 3D Rendering, VFX, Cosmetics, Typography & Audio
- **`BladeTrail` (`entity_pipeline.rs:2626-2675`, `world_renderer.rs:1668-1673`)**: flat cyan `[0.4,0.85,1.0,0.85]`, discards per-vertex color alpha, untextured (`effective_tex_key: None`), lit (`unlit: false`), allocates VB/IB every frame, hardcoded `75.0` tip offset; `BladeBinaryFile`/`resolve_blade_*` (`fx.rs:610-618,689-744`) orphaned.
- **`DecorateModelInfo.ini` (`npcres.rs:366,490-564`)**: parsed but never read (no weapon glow/aura/decorate models).
- **DDS `.spr`**: `decode_dds` (`spr.rs:570-720`) 0 prod callers; `world_renderer.rs:1337,1366`, `jx2-ui/src/render/sprites.rs:214-217`, and `scene.rs:59-73` reject/fail DDS `.spr`.
- **Shadows (`world_renderer.rs:1709-1798`)**: flat 2D ellipse; only loads `.tga` (`.png`/`.spr` fallback to radial blob); `ShadowConfig::rotation`/`shadow_type` unused (`npcres.rs:384-386`).
- **Weather (`world_renderer.rs:2019-2064`)**: up to 256 flat white rain streaks only; ignores weather kind (snow/petals/fog), `life_time_*`, `flare_time` lightning.
- **Day/Night (`world_renderer.rs:2068-2072`, `scene.rs:643-649`)**: unsynced local tick offset; `WorldMapScene::set_hour_from_tick` still jumps noon->midnight at tick 0->1 (`5d01fb7` missed it).
- **`PointLights`**: 3D meshes only; absent on terrain (`terrain.wgsl:6-59`) and 2D sprites; ignores `dynamic_light` & `light_switch`.
- **`AfterimageTrail` (`world_renderer.rs:1800-2017`)**: entity ghosts strip `ghost.material = None` (`1841`); missile blur only samples first `.3e` emitter `.spr` or radial blob.
- **`.3e` VFX**: types `1..=6` only; no true multi-particle velocity/gravity/lifetime/emission simulation (Track 3 reused as scale, Track 5 pivot only); Type-6 passes `material: None` (`1557`).
- **Cosmetics & Previews**: `decoded_mantle`/cloak/wings/`mount_aura_*` decoded but never rendered; `RolePreviewRenderer` (`role_preview.rs:247-261,531-594`) supports only Head/Body/Leg (no weapon/mount/mantle/wing/VFX), ignores `role_detail_height`/`scale`/`model_pos_*`, duplicates `NpcResRegistry` (`main.rs:62-63`).
- **Typography (`jx2-text` + `jx2-render/src/text`)**: `<pic=N>`/`<embedpic=N>`/`0x06` parsed as `EmbeddedPic` but reserves `0 px` and emits nothing (`layout.rs:225-226`); `<item=...>`/`<url=...>`/`<actionpoint=...>` `SpanKind::Link` has 0 UI hit-test/tooltip/click callers; `<color=R,G,B>`/`<bclr=R,G,B>` numeric RGB unsupported & no color stack (`parser.rs:195-211`); `FONT_HASHES` loaded from `font.pak` directly (`font/mod.rs:23,87-112`); GBK double-byte encoded strings unsupported (`encoded.rs:76-78`); no drop-shadow offset style.
- **Audio (`jx2-audio`, `audio_director.rs`, `options.rs`)**: `on_weather_changed` & `play_game_audio_events` (`audio_director.rs:118-148`) **never invoked** from `host.rs:11585-11587` (`TODO(FEAT-23-STAGE2)`); `flare_sounds` unused; `options.rs:497-502` `adjust_volume` sets both `Bus::Master` and `Bus::Sfx` -> double quadratic attenuation `(v/100)^4`; no `Bus::Ambient` slider; static 2D pan (no Z/3D, looping SFX never update); `SfxName::Hover` no-op (`360`); title screen plays `tracks().first()` only (`91`).

### 5.10 Lua VM, Shortcuts, Network/VFS & Config Persistence
- **Lua (`jx2-script`, `script_bridge.rs`, `host.rs`)**: `67/275` `KLuaScript` bindings registered (`51/111` UI `0x008fbce8`, `16/127` core `0x008fa040`, `0/37` other 5 tables). `ShortcutRuntime` VFS/player_pos/recent/current_channel/world_state/ui_state/load_vfs_script **never wired in `host.rs`**, making 14 core globals (`TabFile_*`, `IniFile_*`, `Say`, `Talk`, `GetPos`, `PlaySFX`, `AddLocalNews`) and 9 `ScriptAuto` globals no-ops. Lua 4.0 compat: `%upvalue` lexical-ref vs snapshot mismatch (`compat.rs:254-264`), missing `foreach`/`foreachi`/`dostring`/`call`/`str*`/math/date, primitive `tag()` returns type string, `gettable`/`index` & `settable`/`newindex` overwrite same metamethod, blocking client `.lua` scripts (`gmscript.lua`, `mail.lua`, `collection.lua`, `ktabfile.lua`, `globalfunctions.lua`).
- **Shortcuts & `ScriptHostCommand`**: `OpenTarget` 6 unhandled (`Chat`, `Stall`, `Trade`, `Storage`, `GmConsole`, `equipshop`); `SwitchTarget` 5 unhandled (`Pk`, `ShowPlayerMana`, `ShowPlayerNumber`, `SwitchAssist`, `Combat`) — zero modules implement `handle_switch_target`; `ScriptHostCommand` stubs for `SetFullWindow`/`Set3D`/`SwitchScreen`/`HoldCursor`/`PrintScreen` (`arena.rs:391-416`), `WeaponEffectActive` (`battlefield.rs:404`), `SwitchPrivateMsgMode` (`bounty.rs:405`), `MouseAction` (`battlefield.rs:283-308`); `key_event_to_shortcut` drops `PrintScreen`/`BracketLeft`/`Right`/`Backslash`/`Quote`/`F13..F24`/`NumpadDecimal`/mouse buttons (`script_bridge.rs:447-460`).
- **Network (`jx2-net`, `bishop_session.rs`, `install_root.rs`)**: `handshake.rs:126-132,167-173` rejects `Mode != 0` despite `Mode1..3` in `crypto.rs`; heartbeat `TimedOut` leaks reader/writer tasks (`session.rs:385-389`); no Bishop heartbeat/reconnect; `enable_identify_only` hardcoded (`bishop_session.rs:570`).
- **VFS & Config (`main.rs`, `host.rs`, `config.rs`, `vfs.rs`)**: `main.rs:494` mounts `PakFirst` instead of `DiskFirst`; `open_legacy_sprite_source` (`host.rs:2215-2241`) hardcodes PAK order ignoring `EopiVip.ini`/`package.ini`; `read_file_by_hash` ignores loose files; `resolve_case_insensitive_child` skips non-UTF8 GBK names on Linux; `AppConfig::to_ini_string` lowercases keys in `HashMap` order & drops unknown `[Client]` keys (`config.rs:135-273`); `vsync` never read; `PrintScreen`/`cap_path` stubbed.

---

## 6. Verified PAK Hash Gaps & `TODO(FEAT-23-STAGE2)` File Heatmap

### 6.1 `LEGACY_*_HASH` Constants Absent from All 15 PAKs (`15` Total)
- **7 Fabricated Sequential Placeholders (`TODO(FEAT-23-STAGE2)`):**
  - `alerts.rs:21-25`: `LEGACY_CARRY_ALERT_HASH = 0x710a_3301`, `LEGACY_EQUIP_REPAIR_ALERT_HASH = 0x710a_3302`, `LEGACY_FOLLOW_INFO_HASH = 0x710a_3303`, `LEGACY_COUNTDOWN_HASH = 0x710a_3304`.
  - `help.rs:19-22`: `LEGACY_HELPER_HASH = 0x5d92_10a1`, `LEGACY_HELPER2_HASH = 0x5d92_10a2`, `LEGACY_TRUSTEESHIP_HASH = 0x6b21_4401`.
- **8 Absent from All 15 PAKs:**
  - `arena.rs`: `LEGACY_NVN_HALL_HASH = 0x0ac7_fe49`, `LEGACY_NVN_CREATE_ROOM_HASH = 0x90c7_9dbc`, `LEGACY_NVN_INPUT_ROOM_HASH = 0x49f4_c93f`, `LEGACY_NVN_ROOM_HASH = 0x8866_39f0`.
  - `bounty.rs`: `LEGACY_KILLER_ALL_TASK_HASH = 0x347a_d87a`, `LEGACY_KILLER_CREATE_TASK_HASH = 0x83b1_ce10`, `LEGACY_KILLER_OWN_TASK_HASH = 0x3b32_1436`, `LEGACY_DICE_WEAVE_BINGO_HASH = 0xc887_4358`.
- **2 Intentional Synthetic Prompt Clones Absent from PAKs:** `npc_dialog_panel.rs:LEGACY_NPC_TALK_INFO_HASH = 0x6c93_2e88`, `trade.rs:LEGACY_TRADE_INVITE_HASH = 0x6c93_2e87` (both derived from `LEGACY_PROMPT_HASH`).

### 6.2 `TODO(FEAT-23-STAGE2)` / `#[allow(dead_code)]` Hotspots (`227` Total Markers)
| File | `TODO(FEAT-23-STAGE2)` | `#[allow(dead_code)]` | Primary Orphaned Areas |
| :--- | ---: | ---: | :--- |
| `jx2-screens/src/host/skill_screen.rs` | 23 | 23 | `BGBtn_10/11`, QuickBar expand/lock, `KUiBookAppendix`, `LiveSkillRecipeOpen` |
| `jx2-screens/src/host/storage.rs` | 2 | 13 | `KUiTradeConfirmSeparate`, sort/split, storage helpers |
| `jx2-screens/src/world_map.rs` | 11 | 11 | `WorldMapSearchState`, regional links, `KUiInputPos`, arrow pan |
| `jx2-screens/src/npc_dialog_panel.rs` | 9 | 9 | `KUiCountDown` real layout, talk portrait |
| `jx2-screens/src/host/quest_log.rs` | 9 | 9 | `KUiTaskCan`, F11 scroll/help scripts |
| `jx2-screens/src/host/item_protection.rs` | 1 | 10 | `KUiItemLockOp` ext modal + ops `0x02/0x03/0x04/0x0b` |
| `jx2-screens/src/host/party.rs` | 6 | 10 | `KUiTeamOverview` click menu, scroll |
| `jx2-screens/src/host/chat.rs` | 4 | 6 | 8 unhandled HUD/chat buttons |
| `jx2-screens/src/minimap.rs` | 5 | 5 | `MinimapControlState` pan/flag/despos |
| `jx2-screens/src/host/player_interact.rs` | 3 | 5 | 11-action right-click menu |
| `jx2-screens/src/host/world_huds.rs` | 2 | 2 | `ImgEnergyProcess` live stamina sync |
| `jx2-screens/src/host/{arena,bounty,battlefield,alerts,help}.rs` | 13 | 0 | `ScriptHostCommand` stubs, `RawUnknown` `0x68`/`0x6a`/`0x52`, provisional `ui_id`s |
| `jx2-screens/src/host/{crafting,enhance,ib_shop,friends,mail,meridian,collection,left_pearl,parade_item,guild,shop,trade,alerts,role_status_hud}.rs` | 17 | 0 | Missing S2C routing, unreachable panels, hardcoded packet params |
| `jx2-screens/src/{login,connect_info,role_select,options,audio_director}.rs` | 9 | 0 | Mini-keyboard, realm paging, transfer/appearance, resolution dropdown, weather/game audio |
| `jx2-app/src/{automation,news_and_sysmsg,npc_dialog}.rs` | 12 | 8 | Auto-buff/pickup, `S2C 0x7a`/`0x28`, countdown tick/confirm, talk portrait |
| `jx2-combat/src/{cooldown,missile/engine,roster,status}.rs` | 4 | 0 | Equipment CD/speed modifiers, roster/status payload consumers |
| `jx2-social/src/{friends,guild,mail,party}.rs` | 8 | 0 | `C2S 0x72` typing, Tong flags/list kinds, Mail S2C, party attr overrides |
| `jx2-world/src/*.rs` | 6 | 0 | `pk.rs` spar/enmity + 40 legacy `TODO(FEAT-11..14)` markers |
| `jx2-ui/src/{item_screen.rs,layout/engine.rs,shell/mod.rs}` | 3 | 0 | F4 carry cap, layout/tooltip hooks |

---

## 7. Prioritized Candidate Areas for Follow-Up Deep Research (`R-01` .. `R-18`)

| ID | Research Area | Scope / Starting Evidence |
| :--- | :--- | :--- |
| **R-01** | **IBShop ("Ngự Các") End-to-End Parity** | `KUiIbMainButton` (`0x66d490`/`0x66c4b0`), `KUiIbFrame`/`OtherType`/`Nav`/`Preview`/`ResultPad`/`SilverPad`/`PersonInfo`, `IB_*.ini`, `ib.txt`/`ibsort.ini`, real checkout C2S (`0x55` sub `0x00`) & S2C responses. |
| **R-02** | **Missing World-Entry Persistent HUDs & `KUiInteractiveBar`** | 8 missing HUDs from §2 (`KUiComposeProgress`, `KUiPlayerBar`+`KUiRoleButton`, `KUiAntiEnthrallment`, `KUiNewsMessage`, `KUiNoticeFuncZone`, `KUiMsgCentrePad`, `KUiCarryAlert`, `KUiEquipmentRepairAlert`); fix `BntJiaoHu3/5/6/8/10`, `BtnJXDailyGuide`, `BntStateChess`, `BtnEnergy`, `ImgEnergyProcess`; `KUiRoleStatus` wounds/exp/buff tooltips. |
| **R-03** | **Server-Driven UI & Multiplexed Dispatch** | `S2C 0x7a` DoScript, `S2C 0x28` `msg_type 5..=8` & Talk portrait/callback, `S2C 0x32/0x07` `OpenUiSync` authoritative `ui_id` table, `S2C 0x7c` countdown tick/confirm/cancel, `S2C 0x33` subtypes, `S2C 0x34` unmapped/synthetic tags. |
| **R-04** | **FEAT-23 Stage-2 Integration Closure Sweep** | Wire all `TODO(FEAT-23-STAGE2)` / `#[allow(dead_code)]` orphans in `host.rs`, `game_session.rs`, `world.rs`, `options.rs`, `minimap.rs`, `world_map.rs`, `quest_log.rs`, `npc_dialog.rs`, `automation.rs`, `audio_director.rs`, `player_interact.rs`. |
| **R-05** | **Legacy PAK UI Replacement for 14 Synthetic Screens + `KWnd*` Framework** | Replace painted debug overlays across all 14 `ParityScreenModule`s with real PAK widgets; recover real hashes for 7 fabricated (`alerts.rs`/`help.rs`) & 8 missing (`arena.rs`/`bounty.rs`) layouts; implement/wire remaining `37/57` `KWnd*` classes, scroll wheel/drag, popup z-order, tooltips, DDS `.spr` UI. |
| **R-06** | **Remaining S2C/C2S Opcodes & Multiplexer Sub-Tables** | `60` S2C / `20` C2S `RawUnknown` incl. `S2C 0xa6` Mail, `C2S 0x72` FriendRelation, `C2S 0x68`/`0x6a`/`0x49`/`0x52`/`0x66`/`0x67`, `S2C 0x62` ~28 Tong subs, `C2S 0x26` ~90 subs, `C2S 0x55` subs `0x02/0x04..0x09`, `C2S 0x57` subs `0x00..0x0d`, `S2C 0x31` item fields. |
| **R-07** | **Enhancement, Bagua/LingShi, Gem, EquipFeed/Evolution, Suit & WeaponEffect** | Wire `32/33` unwired `EnhanceCatalog` tables, 6 armor enhance tables, `magicdesc.ini`, `suit_*`, `weapon_effect`/`weaponeffect/*`, `equip_feed/*`, `equip_evolution.txt`, `attrtransform.txt`, `equip_recycle*`, `EnhanceItem2`/`StuffEpurate`/`BaguaSuit` params. |
| **R-08** | **Life Skills, Crafting, Gather & Economy Systems** | Wire `11/12` unwired `CraftCatalog` tables, `NewGather`/`BaguaCompose`/`SwordCollector`/`ComposeMount`, `KUiComposeProgress`, coin/Yinpiao validation (`validate_buy_with_coin`), repair cost, F4 split/lock/ext-bag, stall partial-stack/messages, EquipShop native matrix, Auction House, Offline Trade/Stall. |
| **R-09** | **Combat Modifiers, Extended Cast Costs, Skill Chaining, Traps, PK & Procedural Lua** | Wire `CooldownEquipmentModifiers`, `SecondarySpeedModifiers`, `validate_cast_extended` (reagents/non-mana/traps), `NextSkillID`/`SubSkill1..2ID`, `pk.rs` spar/enmity/F9 `SwitchTarget::Pk`, unify `ProcVm` (`Include`/Lua 4.0) with `ScriptVm`, `skill_adjust.txt`, status tints & tooltips (`&ss_`). |
| **R-10** | **World Entity Sync, `NpcDoing 13..=28`, Remote `KPlayer` & Tables** | Resolve `0x23`/`0x24`/`0x25`/`0x26`/`0x27`/`0x34` ignored fields (`KnockBack`/`Drag` displacement, `stats_3d_41`, `flags2>>5`), remote `KPlayer` counterparts (`FEAT-11-06-51`), `NpcDoing` per-skill `.ani`, remaining `npcs.txt` 39 cols, `object.txt` full columns, `KObj` states. |
| **R-11** | **Character Progression Systems** | Pet full lifecycle (S2C roster/AI/feed/level/book/compose + 9 pet tables), Meridian acupoint graph + C2S, Fair dedicated system, LeftPearl catalog/room 24, Momentum (`Sát khí`) sync, Collection S2C/state, Charm (`KUiCharm*`), Gu (`gu_setting.ini`), Reborn/Title tails. |
| **R-12** | **Social Systems (Friends, Mail, Guild, Party, Marriage, Master-Prentice, Chat)** | Fix Friends split-brain & `0x72` typing, server Blacklist + `apply_chat_channel_filtered`, Mail `S2C 0xa6` + attachments/postage, Guild `tongtotem.txt`/`right_mask`/`list_kind 10/11`/CityManager/Melee/Salary/Storage, Party attr overrides/TTL/scroll/click menu, interactive Marriage, remaining `0x57` Master-Prentice subs, Chat filter/cost/City/emotes/voice. |
| **R-13** | **Quests, Triggers, Bounty/Guides/Dice & Client Automation** | Wire `QuestTriggerTables` (5 trigger files), `project_acceptable_quests`/`KUiTaskCan` & full `gtask_condition.txt`, period/recycle task resets, quest sharing/dialogs, Bounty Killer/MonthlyGoals/Dice triggers, `automation.rs` auto-buff/pickup/anti-autoplay. |
| **R-14** | **Map Search, Regional Links, Dynamic Obstacles & Pathfinding** | Wire `WorldSearchCatalog` (`map_search.ini`, `npc_search.ini`, `map_traffic.ini`), `WorldMapSearchState`, `KUiInputPos`, regional `map_links.ini`, `MinimapControlState`, regional arrow pan, `ObstacleGrid` dynamic barriers, `AStarPathfinder` sub-cell triangles & occupancy, `ExtractedMap` region graph. |
| **R-15** | **3D Rendering, VFX, Cosmetics & 3D UI Previews** | Re-do `BladeTrail` (texture/alpha/unlit/persistent buffers/`BladeBinaryFile`), `DecorateModelInfo.ini`, DDS `.spr`, `shadow_*.ini` `.png`/`.spr`/rotation/type, `weather.ini` types/lightning, `TimeAmbientTable` server sync & `scene.rs:643` fix, `PointLights` on terrain/sprites, `.3e` multi-particle & Type-6 `.mtl`, mantle/cloak/wing/aura, `RolePreviewRenderer` full gear + `KUiIbPreview`/`PetView`/`KWndModel`/`KWndNpcView`, `color_adjustment.ini`/water/sky/fog/LOD/camera. |
| **R-16** | **Typography, Rich-Text & Audio** | `<pic=N>`/`<embedpic=N>` sprite rendering, `<item=...>`/`<url=...>`/`<actionpoint=...>` click hit-testing & tooltips, `<color=R,G,B>` & color stack, GBK encoded strings, VFS font loading, CJK fallback rasterizer, drop-shadow; wire `AudioDirector::on_weather_changed`/`play_game_audio_events`, thunder `flare_sounds`, fix `options.rs` `adjust_volume` `(v/100)^4` bug, `Bus::Ambient`, 3D/dynamic looping pan, hover SFX, BGM playlist. |
| **R-17** | **Lua 4.0 VM, `KLuaScript` Bindings, Shortcuts & `ScriptHostCommand`** | Wire `ShortcutRuntime` VFS/world/UI state in `host.rs`; register/verify high-value missing `KLuaScript` functions from the `208` gap so client `.lua` scripts execute; implement remaining `OpenTarget` (6) / `SwitchTarget` (5 incl. `Pk` F9/Ctrl+H); implement `ScriptHostCommand` stubs; fix keycode mapping (`PrintScreen`/brackets/quotes/F13..24/mouse); Lua 4.0 `%upvalue`/tag-method/stdlib fixes. |
| **R-18** | **Startup/Video, Auth Security, VFS Precedence, `UiConfig.ini` & Cross-Platform/IME** | `KUiLogo`/`KUiPlayVideo`/`KUiLoading`; Bishop SRD/2FA/Dynamic Password & AntiPlug (`C2S 0x49`); `jx2-net` Cipher Modes `1..3`, heartbeat timeout leak, reconnect/backoff, DNS hostnames; VFS `DiskFirst` + `EopiVip.ini`/`package.ini` + loose files + non-UTF8 Linux; `UiConfig.ini` & `config.ini` preservation (`vsync`, unknown keys, `PrintScreen`); `WindowEvent::Ime`; macOS `.app`/Linux packaging. |

---

## 8. Open Unknowns (`U-GAP-1` .. `U-GAP-8`)

- **`U-GAP-1` (IBShop / "Ngự Các" Wire & Server Flow):** Exact server opcode(s) and payloads for IBShop catalog sync, checkout (`C2S 0x55 sub 0x00` vs another sub/opcode), balance/result responses (`IB_交易结果.ini`, `IB_碎银.ini`), and item-limit handling (`TimeLimit`/`DayLimit`). Owned by `R-01`.
- **`U-GAP-2` (Server-Driven UI & Multiplexed Tables):** Authoritative `S2cOpenUiSync` (`0x32/0x07`) `ui_id` table (confirming provisional `1001..1003`), full `S2C 0x7a` DoScript command set, `S2C 0x28` `msg_type 5..=8` semantics, and `S2C 0x34` unmapped tags (`0x0c,0x0d,0x1b,0x2d,0x2e,0x7e,0x7f`). Owned by `R-03`.
- **`U-GAP-3` (Missing/Fabricated UI Layout Hashes):** Exact PAK paths & real 32-bit hashes for the 8 absent NVN/Killer/Dice INIs (`arena.rs`, `bounty.rs`) and real INI names/hashes for `KUiHelper`, `KUiHelper2`, `KUiTrusteeship`, `KUiCarryAlert`, `KUiEquipmentRepairAlert`, `KUiCountDown`, `KUiComposeProgress`, `KUiNoticeFuncZone`, `KUiIbPreview`/`ResultPad`/`SilverPad`/`PersonInfo`. Owned by `R-02`/`R-05`.
- **`U-GAP-4` (Remaining Protocol Schemas):** Exact S2C/C2S field layouts for `S2C 0xa6` (Mail), `C2S 0x72` (FriendRelation sub-table), `S2C 0x62` ~28 Tong subs, `C2S 0x68`/`0x6a`/`0x49`/`0x52`/`0x66`/`0x67`, `C2S 0x26` ~90 subs, `C2S 0x55` subs `0x02,0x04..0x09`, `C2S 0x57` subs `0x00..0x0d`, and `S2C 0x31` raw item blobs. Owned by `R-06`.
- **`U-GAP-5` (Progression & Social S2C Schemas):** Server sync packets for Pet roster/stats/book/feed/level/compose, Meridian acupoints & Fair, Momentum (`Sát khí`), Collection, Charm, interactive Marriage, Guild City/Melee/Salary/Totem, and `S2C 0x92`/`0x9b` internal sub-schemas. Owned by `R-11`/`R-12`.
- **`U-GAP-6` (Native Rendering & VFX Contracts):** `represent3.dll`/`z_unpacked.exe` draw contracts for `.blade`, `DecorateModelInfo.ini`, `shadow_*.ini` (`rotation`/`shadow_type`/non-TGA), `weather.ini` particle/lightning parameters, `color_adjustment.ini`, and `.3e` multi-particle tracks / Type-6 material binding. Owned by `R-15`.
- **`U-GAP-7` (Rich-Text Sprite & Click Payloads):** Mapping of `<pic=N>`/`<embedpic=N>`/`0x06` indices to sprite atlases and the exact wire/client payload emitted when clicking `<item=...>`, `<url=...>`, and `<actionpoint=...>`. Owned by `R-16`.
- **`U-GAP-8` (Security, Cipher & Client Lua Reach):** Bishop SRD/Dynamic Password/AntiPlug (`C2S 0x49`) packet formats, `KingsoftCipher` Mode `1..3` handshake semantics (`rainbow.dll`), and which subset of the `208` unregistered `KLuaScript` bindings are actually invoked by shipped client `.lua` scripts. Owned by `R-17`/`R-18`.

---

## Addendum (2026-12-16) — `R-01` IBShop Findings & Corrections

See [`docs/evidence/ibshop-end-to-end-parity.md`](ibshop-end-to-end-parity.md) for full binary/PAK anchors.

1. **`U-GAP-1` resolved (protocol & limits):**
   - Legacy client (`z_unpacked.exe`) does **not** load `ib.txt`/`ibsort.ini` locally (`0x00484850` has 0 callers). Instead it fetches IBShop sorts via **`C2S 0x26 sub 0x23`** -> **`S2C 0x74`** (`Unverified0x74`, `0x004e3e80`) and page items via **`C2S 0x26 sub 0x21`** -> **`S2C 0x71`** (`Unverified0x71`, `0x004e3e40`). Server-triggered open uses **`S2C 0x32 sub 0x24`** (`0x004e8545 -> CDC 0x72`).
   - **`C2S 0x55 sub 0x00`** (`[0x55, 0x00, u8 sort, u8 page, u16 pos_le, u32 expected_price_le]`): `param2` is `expected_price` (`== WantItem1Count`), **not** quantity; client sends one packet per unit (`0x006703f1..0x00670449`).
   - **`WantItem1Type == 10`** (159/159 rows in shipped `ib.txt`) is **Account Gold Coin (`IB Xu`)**, synced via **`S2C 0x34` tags `0x59` (lo16) / `0x5a` (hi16)** (`KPlayer+0x65e4` client, `+0x6828` server) — not bag item `(2,1,198)`. `S2C 0x34` tags `0x5b`/`0x5c` sync `CollectionCoin` (`+0x682c`).
   - `TimeLimit` is days (`* 86400`s); `DayLimit` (`YYYY,MM,DD`) requires `DayLimit > now + 1800`s.
   - Two narrow follow-ups remain recorded in `ibshop-end-to-end-parity.md` §6: `U-IB-1` (Yinpiao client wire sync, 0/159 shipped rows affected) and `U-IB-2` (3D try-on renderer internals, owned by `R-15B`).
2. **`KUiPersonInfo` misclassified in §7 `R-01` & §8 `U-GAP-3`:** `KUiPersonInfo` (`VT 0x0089eec4`, `0x0078abd0`) loads `"XvX-各种排名.ini"` (XvX PvP Ranking), **not** an IBShop sub-window.
3. **IBShop PAK hashes verified (`U-GAP-3` partial closure):** `IB_主界面按钮.ini` (`0xafbd6ec0`), `IB_信息分页.ini` (`0x7049267f`), `IB_导航.ini` (`0xe5a4fab7`), `IB_其他类型.ini` (`0x17d567eb`), `IB_试衣间.ini` (`0xe497f5d8`), `IB_交易结果.ini` (`0x0af7e814`), and `IB_碎银.ini` (`0x8a8b42ee`) are all present in `data/*.pak`.
4. **`vip_card.txt` scope correction:** `KVipCardConfig` (`KPlayer+0x151a8`, task `0xca4` = `3236`) is evaluated by `KActivityCondition::Check` (`0x00429460` -> Lua `ActCheckCondition` `0x0057fe20`), separate from `KUiIbFrame` VIP display (`KPlayerTask 0xc3f`/`0xc40`).
5. **Crate-path corrections for §5.1 / `R-01`:** `shop.rs:1194-1199` lives in `crates/jx2-app/src/shop.rs`; `shop_catalog.rs:420,504` lives in `crates/jx2-item/src/shop_catalog.rs`; `script_bridge.rs:239` wrongly maps `"equipshop"` to `OpenTarget::IbShop` (`Open([[EquipShop]], ...)` opens `KUiEquipShop`, `R-08B`).

---

## Addendum (2026-12-16) — `R-02` World-Entry HUDs, `KUiInteractiveBar` & `KUiRoleStatus` Corrections

See [`docs/evidence/world-entry-huds-and-status-bar-parity.md`](world-entry-huds-and-status-bar-parity.md) for full binary/PAK anchors.

1. **World-entry HUD count is 18, not 17 (§2):** `z_unpacked.exe 0x00623338..0x0062338d` also calls **`0x00623374 -> 0x00638090` (`KUiSysMsgCentre`, `VT 0x0088a83c`, `\ui\第三版\系统消息.ini` `0x10a1c4b0`)** — the persistent floating system notification & invite icon queue (which dispatches `KUiFollowInfo*` confirmation boxes, not follow banners). Conversely, **`KUiRoleButton` (`VT 0x0088e624`) is not a standalone HUD**: it is the embedded `BtnRoleInfo` widget inside `KUiPlayerBar`, swapping its sprite from `\ui\Common\role_resource.ini` (`0x9080eb56`) `[RoleButton]` `ButtonName0..3`. Because `host.rs:11473` spawns composed `KUiMsgCentrePad`+`KUiPlayerBar` alongside the 8 HUDs at `host.rs:1637-1658`, Rust spawns **9 screens covering 10/18** legacy world-entry HUDs, omitting **8** (`KUiComposeProgress`, `KUiAntiEnthrallment`, `KUiSysMsgCentre`, `KUiNewsMessage`, `KUiEquipmentRepairAlert`, `KUiCarryAlert`, `KUiIbMainButton`, `KUiNoticeFuncZone`) plus `KUiRoleButton` portrait swapping.
2. **`U-GAP-3` HUD INI slice 100% resolved (§6.1, §8):** All 7 missing HUD INIs and 100% of their `.spr` assets exist in `data/*.pak`: `KUiComposeProgress` (`0x0d8efa20`), `KUiAntiEnthrallment` (`0x36ef9c50`), `KUiNewsMessage` (`0xffdaff4f` + `DefaultMessage.ini` `0x50fdb2f3`), `KUiEquipmentRepairAlert` (`0xc406d7c3`, replacing fabricated `0x710a3302`), `KUiCarryAlert` (`0x2be1a9ab`, replacing fabricated `0x710a3301`), `KUiNoticeFuncZone` (`0xd0b47632`), and `KUiSysMsgCentre` (`0x10a1c4b0`).
3. **`KUiInteractiveBar` corrections (§5.2):**
   - `ImgEnergyProcess` (`0xd8056635`, `18` frames) represents **Tinh Lực / Life-Skill Energy (`精力`)**, **not** Stamina (`体力`). Driven by `S2C 0x50` `SyncTaskValue` **`0x0c44`** (`max = val & 0xffff`, `cur = val >> 16`) and `S2C 0x32` **`attr_id = 0x44`** (recovery countdown ticks at 18 TPS).
   - `BntJiaoHu8` is **absent** from `KUiInteractiveBar`'s 14-button table (`0x008fcde8..0x008fce20`) and has `DummyWnd=1` at `(19,15)` beneath `BntStateChess` in `update_c.pak` (`0xf9a4d907`); `BtnEnergy` click is intentionally a no-op (`0x00676950`).
4. **`KUiRoleStatus` corrections (§5.2):**
   - `BtnRank` and `Ico-Exp` are **not** hardcoded in live sync (`role_status_hud.rs:223-244` updates both every tick, and `BtnRank` reading `player_word_ee` matches legacy `0x0067e9eb -> 0x00414bf8 -> 0x004e2df3`). However, `BtnRank` uses `"0"` instead of `"?"` when `<= 0` and lacks width right-align and `KUiStrengthRank` click toggle; `Ico-Exp` wrongly formats `"{exp_pct}%"` instead of **banked level-up count `"%d"`** (`0x0067db76..0x0067dcab`); and `ExpTxt` omits `"(%.2f%%)"`.
   - `LifeOuterWoundTxt`/`LifeInnerWoundTxt` (dead INI sections) and `HealthExp`/`CustomStateDesc` (string-config sections) are **correctly hidden** in Rust; `VirtualWnd` (`0x0067da70 -> 0x0067e2c0` bar-text overlay toggle), `Ico-Life/Mana/Sta` sliding/blinking (`<= 0.20`), and buff hover tooltips (`0x0067de80..0x0067e274`) are the true `KUiRoleStatus` parity gaps.

---

## Addendum (2026-12-16) — `R-03` Server-Driven UI & Multiplexed S2C Dispatch (`U-GAP-2`)

See [`docs/evidence/server-driven-ui-and-s2c-multiplexers.md`](server-driven-ui-and-s2c-multiplexers.md) for full binary/script anchors.

1. **`U-GAP-2` resolved (protocol & table corrections):**
   - **`S2C 0x7a` vs `S2C 0x28/08`:** `S2C 0x7a` is **`BattleReportSync`** (`SO2GameSvrD 0x006505a2` / `0x00a2c976` `_PlayerBattleRankS` -> client `0x004e3fa0 -> CDC 0x7c -> KUiBattle 0x0072c880`), **not** `DoScript`. Actual `SendScript2Client` / UI Lua execution routes through **`S2C 0x28 msg_type == 8`** (`0x004e543c -> CDC 0x8d -> KShortcutKeyCentre::ExcuteScript 0x00644770` -> 70-entry Lua `Open(...)` table `0x008fbba0`, including `0x2e: "EquipShop"`, `0x34: "EquipEvolution"`, `0x3b: "luckybox"`, `0x3c: "EquipRecycle"`, `0x3f: "JbzBox"`).
   - **`S2C 0x28` `msg_type 5..=8` & `Talk`/`Say`:** `5 = NO-OP`, `6 = PlayMusic` (`g_pSound+0x1c`), `7 = PlaySound` (`g_pSound+0x08`), `8 = ExcuteScript` (`CDC 0x8d -> 0x00644770`); `>= 9` is no-op in `z_unpacked.exe`. `Talk` `b_callback == 1` emits `C2S 0x55/0x01` (`param1=0, param2=dw_param`) on final-page close (`0x00650900 -> OperationRequest(0x14)`); `Say` `b_str_id != 0` reads `u32 str_id` at `+0x0e..+0x12` with options at `+0x12`.
   - **`S2C 0x32` & `OpenUiSync` (`0x32/0x07`):** Rust handles **16** `attr_id`s (not 13: 12 in `dispatcher.rs:724-755`, `0x2b` in `game_session.rs:5335`, `0x03/0x0f/0x10` in `sync.rs:504-522`; `0x24` & `0x44` already tasked by `R-01`/`R-02`). Legacy `S2C 0x32` jump table `0x004e9594` covers `0x00..=0x51` (82 entries). Legacy `OpenUiSync` (`0x004bf7a0`, jump table `0x004bf980`) bounds `cmp ui_id, 0x15; ja ret` -> **only `0x00..=0x15` (22 entries)**; invalidates provisional `1001` (`help.rs`) & `1002/1003` (`alerts.rs`) **and** `0x0018` (`battlefield.rs`), `0x0019` (`arena.rs`), `0x001a` (`bounty.rs`). Authoritative: Battlefield `0x06`, Arena `0x0a`, Help Lua `Open("help")` (`0x07`), Alerts client-polled HUDs (per `R-02`), Bounty `S2C 0x33/0x17` (`CDC 0x8f`) / Lua `Open("YunBiao")`.
   - **`S2C 0x33` typo correction:** Rust handles 4 subtypes: `0x00`, **`0x0b`** (`ItemMoved`, **not** `0x16`), `0x17`, `0x18`; legacy `0x004e9740` jump table `0x004eaacc` covers `0x00..=0x1e` (31 entries).
   - **`S2C 0x34` & `U-BK-1`:** 7 unmapped tags resolved (`0x0c/0x0d` -> `KNpc::0x4a9a60`; `0x1b` -> `attr[0x04]`/`attr[0x03]` + `CDC(2,0,0)`; `0x2d` -> `attr[0x50]`; `0x2e` -> `attr[0xc3]`; `0x7e/0x7f` verified NO-OP `0x0050a4e1`). Synthetic `0x1_0000+tag` sink has **13** tags (not 14; `0x5d/0x5e` separate, `0x59..0x5c` tasked by `R-01` `TASK-14-09`), leaving **9** tags resolved to exact offsets (`0x41`, `0x46/0x47`, `0x5f/0x60`, `0x61`, `0x69`, `0x80`, `0x81`). `U-BK-1` closed: tag `0x70` (`0x0050a1be`) writes `attr 0x18a` (`sync.rs:875` already stores it; `0x00421fc0` is `GetAttr`).
   - **`S2C 0x7c` `KUiCountDown`:** `duration_or_flag` is in **seconds** (`_time64`); expiry closes locally (`0x006555c0(0)`) **without** `C2S 0x53`; `FirstBtn` = `choice 1`, `BtnClose` = `choice 0` via `OperationRequest(0x87)` (`0x0041b164`) -> 6-byte `C2S 0x53`, guarded by one-shot `[+0xb30]`.
2. **Output tasks:** `TASK-05-15`, `TASK-16-07`, `TASK-15-31`, `TASK-15-32`.

---

## Addendum (2026-12-16) — `R-04` Core UI & Session Stage-2 Integration Closure Corrections

See [`docs/evidence/core-ui-stage2-integration-closure.md`](core-ui-stage2-integration-closure.md) for full binary/source anchors.

1. **Crate-path correction (§5.2, §6.2):** F3/F4 `item_screen.rs` lives in **`crates/jx2-ui/src/item_screen.rs`**, not `crates/jx2-screens/src/item_screen.rs` (which does not exist).
2. **F4 carry cap source correction (§5.2):** The max carry cap (`item_screen.rs:2088`, currently `"{carry_weight}/?"`) comes from local player **`attr[0x17]`** (`S2C 0x34` tag `0x40`, already synced at `crates/jx2-world/src/sync.rs:841`), **not** `S2C 0x33/0x04`. `TASK-21-19` and `TASK-14-11` share this accessor.
3. **`KUiConnectInfo` widget scope (§5.2):** Legacy `KUiConnectInfo` (`0x00659a40..0x0065b2b0`) has only `ContinueBtn` (`0x0065a89c`) and `BtnActive` (`0x0065a8ca`) dispatching to `0x0065af50`/`0x0065a5a0`/`0x006599f0`/`ShellExecute` (`0x0065b0bb`). `WebBtn` and `ActiveCountUrl` have **0 hits** in `z_unpacked.exe` (ASCII + UTF-16LE verified); `BtnUnlock` (`0x008926bc`) belongs to item protection (`R-08B`), not `KUiConnectInfo`.
4. **`KUiNewPlayer` has no city/appearance controls (§5.2):** `KUiNewPlayer` (`0x0065bfb0..0x0065cd00`, `0xa88348cf`) has no City/Appearance widgets and `C2S 0x21` sends `[0x21, body_type, 0, 0, name..., 0]`; `set_create_city`/`set_create_appearance` in `role_select.rs` are non-legacy dead scaffolding to prune.
5. **`host.rs` / `game_session.rs` Stage-2 marker correction (§6.2, `R-04` Claim 7):** `0` direct `TODO(FEAT-23-STAGE2)` or `#[allow(dead_code)]` markers exist in `host.rs` or `game_session.rs`. All `129` workspace `TODO(FEAT-23-STAGE2)` markers are partitioned: `32` `R-04`-owned (`options.rs` 1, `login.rs` 2, `connect_info.rs` 1, `role_select.rs` 4, `skill_screen.rs` 23, `item_screen.rs` 1), `11` already tasked by `R-01..R-03`, and `86` owned by `R-05A..R-18B`.
6. **Output tasks:** `TASK-15-33` (FEAT-15), `TASK-13-20` (FEAT-13), `TASK-14-11` (FEAT-14).

---

## Addendum (2026-12-16) — R-05B KWnd* Widget Framework & Layout Corrections

See [`docs/evidence/kwnd-widget-framework-and-layout-parity.md`](kwnd-widget-framework-and-layout-parity.md) for full binary/PAK/source anchors.

1. **57-class `KWnd*` partition (§1, §5.2):** The `57` RTTI classes partition disjointly as **`14 + 2 + 4 + 16 + 21 = 57`** — `14` wired end-to-end; `2` wired in `jx2-ui` draw list (`KWndJigsaw` missing `"WndJigsaw"` alias; `KWndFlashLabeledButton`); `4` aliased/incomplete (`KWndScrollPanel`, `KWndFadeOutText`, `KWndImageEffect`, `KWndHelpButton`); `16` declared with FEAT-23 models/rendering but `0` callers in `jx2-screens` (missing auto-scrollbar binding / `WndValueImage` setter / tab wiring / popup z-order); `21` unimplemented, split into `5` internal non-widget/ActiveX (`KWndTypeManager`, `KWndHelpCenterData`, `KWndDefaultHelpResponder`, `KWndMsgPeeker`, `KWndIE`), `3` 3D/effect deferred to `R-15A/B` (`KWndModel`, `KWndModel_Dice`, `KWndEffect` `0x00761a80` `RU_T_3D_EFFECT 0x0d`), and `13` pure 2D widgets (`KWndButtonList`, `KWndStackList`, `KWndListTong`, `KWndMessageListBox`, `KWndShadowMaskValueImage`, `KWndPicFrameShadow`, `KWndShowAnimate`, `KWndPrefixText32`, `KWndImage_Piece`, `KWndInvisibleBoundaryImage`, `KWndChessBoard`, `KWndChessInfo`, `KWndJigsawSingle`).
2. **`KWndFadeOutText` & `KWndImageEffect` behavior corrections (Claim 2):** Legacy `KWndFadeOutText::PaintWindow` (`0x00761f70`) does **not** fade alpha — it checks `start_ms + duration_ms < now` (`0x006222c0`), calls `SetText("")` (`0x00689ff0`), and tail-jumps to `KWndText::PaintWindow` (`0x0068b190`). Legacy `KWndImageEffect` (`Init 0x0077f3d0 -> KWndImage::Init`, `PaintWindow = KWndImage::PaintWindow 0x00691370`, update `0x0077f3f0`) is a timed auto-hide wrapper (`_time64 - start > duration => Hide()`), not a custom blend shader. `KWndScrollPanel::WndProc` (`0x00796f50`) handles `WM_MOUSEWHEEL 0x20a -> 0x00796d80` & `WND_N_SCORLLBAR_POS_CHANGED 0x5c9 -> 0x00796dd0`, confirming missing wheel/drag/auto-scrollbar wiring. `KWndHelpButton::Init` (`0x0074f7b0`) reads `"Script"` (`0x00898e28`) into `[+0x22c]`.
3. **`ALPHA_BLENDING` sufficiency (Claim 6 reframed):** Single `ALPHA_BLENDING` pipeline (`renderer.rs:306-310`) is sufficient for 2D `jx2-ui`: `represent3.dll` has `0` `D3DRS_DESTBLEND` switches in 2D UI, `KWndFadeOutText`/`KWndImageEffect` use timed clear/hide, and `KWndEffect` `.3e` (`RU_T_3D_EFFECT 0x0d`) belongs to `R-15A/B`.
4. **Tooltip `WM_MOUSEHOVER` & wrapping (Claims 5, 7):** `KMouseOver` (`0x007156f0`, `0x00638e77`) triggers on Win32 `WM_MOUSEHOVER` (`0x02a1`, Windows `HOVER_DEFAULT = 400 ms`), replacing unverified `500 ms` (`U13`), with `MIN=156 / MAX=300` wrapping (`f5-skill-tree-tooltip-and-level-picker.md`). `append_tooltip` (`draw_list.rs:606`) strips rich-text tags via `plain_tip_text`, and `DynamicTooltipFn` lacks `WndObjectMatrix` `(col, row)` / `WndObjectBox` slot context.
5. **Popup z-order/clipping & `LayoutLoader::from_pak` (Claims 4, 8):** `draw_list.rs:1079-1178` emits open popups inline in DFS (overpainted by later siblings, skipped when parent `clip` is empty) and `DropDownListModel::popup_rect` never clamps/flips to viewport. `LayoutLoader::from_pak` (`shell/loader.rs:50-76`) skips `270/491` untyped-or-config `ui.pak` entries while production `jx2-screens` uses `from_archive_hashes` (which keeps non-empty untyped layouts).
6. **Already-resolved audit items & remaining gap:** `Dock` measure pass (`TASK-10-13`), CSV `Pos`/`Size`, `PAK_NAMES`, `Jigsaw` 9-slice, `WndRichText`, and `PageChanged` are already resolved; `KWndImage::PtInWindow` (`0x00691230..0x0069129d`) pixel-alpha hit-test for `Trans != 0` remains unwired (`ImageSpec::trans` has 0 prod readers).
7. **Output tasks:** `TASK-10-15`, `TASK-10-16`, `TASK-10-17`, `TASK-10-18` (`FEAT-10`).

---

## Addendum (2026-12-16) — R-05A U-GAP-3 Hash Recovery & Synthetic Overlay Audit

See [`docs/evidence/legacy-pak-ui-replacement-and-hash-recovery.md`](legacy-pak-ui-replacement-and-hash-recovery.md) for full 15-PAK hash, RTTI, and source anchors.

1. **`U-GAP-3` closed (hash recovery & double-negation):** All `7` fabricated sequential hashes in `alerts.rs`/`help.rs` resolve to real shipped PAK INIs: `0x710a3301` -> `0x2be1a9ab` (`\ui\第三版\负重警报.ini`, `ui.pak`, already tasked `TASK-15-29`), `0x710a3302` -> `0xc406d7c3` (`\ui\第三版\修理警报.ini`, `ui.pak`, `TASK-15-29`), `0x710a3303` -> `0x99104a54` (`\ui\第三版\提示3.ini`, `shiina.pak`, plus `KUiFollowInfo2` `0xd89bd846` `提示2小.ini` & `KUiFollowInfoRepair` `0xc77207d1` `修理提示.ini`), `0x710a3304` -> `0x9d3133c1` (`\ui\第三版\倒计时.ini`, `ui.pak`), `0x5d9210a1` -> `0xba1949a7` (`简单帮助界面.ini`), `0x5d9210a2` -> `0xf8f517a8` (`详细帮助界面.ini`), `0x6b214401` -> `0x97e470c1` (`离线托管.ini`), plus `KUiCdkeyActivity` `0x7cb7808d` (`cdkey.ini`). All `8` NVN/Killer/DiceWeaveBingo hashes (`arena.rs`: `0x0ac7fe49`, `0x90c79dbc`, `0x49f4c93f`, `0x886639f0`, plus `nvnroomlist.ini` `0x67fe82c4`; `bounty.rs`: `0x347ad87a`, `0x83b1ce10`, `0x3b321436`, `0xc8874358`) are confirmed genuinely absent across all `15` shipped PAKs and loose `ui/` (RE Rule 8 double-negation).
2. **Hash collision found:** `npc_dialog_panel.rs:21` `COUNTDOWN_DIALOG_HASH` and `equip_shop_panel.rs:18` `EQUIP_SHOP_PANEL_HASH` both use `0x4A58_352B`; fixed in `TASK-15-34`.
3. **14-module overlay & seam partition:** All `14` `ParityScreenModule`s paint synthetic overlays; `alerts.rs`/`help.rs` lack `load_layouts()`; `crafting.rs:206` passes `BAGUA_COMPOSE_PANEL_HASH` twice instead of `0x14f2_0c20`; `left_pearl.rs` never opens `0x17b7_46ac`; `mail.rs` never mounts `InBox`/`OutBox`/`MailList`/`Mail` and gates `set_compose_draft` to `#[cfg(test)]`. Already tasked: `ib_shop.rs` (`TASK-15-26`), `parade_item.rs` `selected_entity` (`TASK-15-27`), `help.rs` swallow (`TASK-15-27`/`TASK-15-33`), `alerts.rs` carry/repair (`TASK-15-29`) & countdown state (`TASK-15-32`).
4. **Output tasks:** `TASK-15-34`, `TASK-15-35`, `TASK-15-36`, `TASK-15-37` (`FEAT-15`).

---

## Addendum (2026-12-16) — R-06A S2C Opcode & Opaque-Tail Parity Corrections

See [`docs/evidence/s2c-opcode-and-opaque-tail-parity.md`](s2c-opcode-and-opaque-tail-parity.md) for full binary/source anchors.

1. **`U-GAP-4` S2C slice closed (`R-06A`; C2S slice remains open for `R-06B`):** `60/141` S2C `RawUnknown` confirmed (`53` absent + `7` `Unverified*`; `0x70` already decoded). `0x71`/`0x74` overlap with `TASK-05-14` (`R-01`), leaving **58 untasked S2C opcodes**: `5` untasked `Unverified*` (`0x61, 0x63, 0x68, 0x72, 0x73`) + `53` absent (`47` active handlers, `1` binary no-op `0x6b`, `2` NULL-slot special-case handlers `0x3c`/`0x8a`, `3` unused NULL slots `0x3f`/`0x5a`/`0x6f`).
2. **`S2C 0x62` typed count corrected `20 -> 21`:** `CTongRetProcessor` (`0x005a1fb0..0x005a3172`) registers exactly **54** sub-commands (`0x01..=0x36`): `21` typed in `chat.rs:622-715` (catalog off-by-1 "20" corrected), `5` raw-parsed in `guild.rs:712-772`, `5` binary-verified empty no-ops (`0x04, 0x13, 0x21, 0x22, 0x23`), and `23` active unhandled. `0x08` `RelayListReady` `list_kind 10/11` confirmed unwired (`game_session.rs:5072-5073`, `guild.rs:698`).
3. **`S2C 0x70` consumption refutation:** Variant is still named `S2cOpcode::Unverified0x70` (`opcode.rs:710`), but "only `attr_id == 0x62` consumed" is refuted: `crates/jx2-world/src/sync.rs:593-612` (`on_attribute_set_sync`) already stores every `(npc_id, attr_id, value)` into `world.set_entity_attr` and explicitly handles `0xa2`, `0xa8`, and `0x177`.
4. **`S2C 0x31` field-label inversion + `+0x37/+0x54/+0x61` verified:** `handle_item_sync` (`game_session.rs:5945`) reading `cur_durability` (wire `+0x29`) as stack count for `genre != 0` uses the correct wire offset; the defect is mislabeled fields at `item.rs:70-71` (`+0x2b`/`+0x2d` named `stack_count`/`max_stack_count` instead of `lingqi`/`max_lingqi`, or hi/lo suit ID when `flags & 0x10000`). Static RE of `0x004e6450` proves `+0x37` is a live boolean flag via `0x0052ee20` -> `0x004b3a00(item, 0x4888a6ff)` (`[item+0xc18]`), `+0x54` is `u32` timeout/expiration via `0x004b3a00` (`[item+0xc18]`), and `+0x61..` is `custom_tail` via `0x004b39b0` -> `[item+0xbe8]`.
5. **Opaque-tail verdicts (`0x4c, 0x55, 0x80, 0x87, 0x92, 0x9b, 0x9d, 0xa4`):** `0x4c`, `0x9d`, and `0xa4` have 0 opaque bytes (fully typed); `0x87` (`65` B) and `0x92` (`1028` B) have **intentionally opaque tails** (`0x87` copies only 2 B and ignores 62 B; `0x92` `memcpy`s a `0x400`-clamped 1024 B block verbatim); `0x9b` is `count < 100` of 68 B `(name: [u8; 66], kind: u16)` records; `0x80` dispatches UI `sub_cmd 0..=3`; `0x55` forwards to `PIP_CHILD` anti-cheat IPC.
6. **Output tasks:** `TASK-05-16`, `TASK-05-17`, `TASK-05-18` (`FEAT-05`).

---

## Addendum (2026-12-16) — R-06B C2S Opcode & Action Sub-Table Corrections

See [`docs/evidence/c2s-opcode-and-action-subtable-parity.md`](c2s-opcode-and-action-subtable-parity.md) for full binary/source anchors.

1. **`U-GAP-4` 100% CLOSED (`R-06A` S2C + `R-06B` C2S):** `20/84` C2S `RawUnknown` confirmed (`1` pre-game `0x21`, `1` Out-of-Scope `0x49 GamePlugAnti` -> `R-18A`, `9` named no-codec `0x47, 0x4b, 0x52, 0x5f, 0x60, 0x66, 0x67, 0x68, 0x6a`, and `9` `Unverified*`). Complete 84-slot `SO2GameSvrD` `KProtocolProcess` table recovered (`71` handlers + `13` NULL slots).
2. **`U-23-PROTO-1..3` resolved:**
   - **`U-23-PROTO-1`:** `0x4f` is active 9 B gateway/network ping-echo of `S2C 0x73` (`z_unpacked.exe 0x004e41f0..0x004e4265`); `0x72` is active Friend/Relation Relay protocol (`VarU32`); remaining `7` slots (`0x2f, 0x4e, 0x56, 0x5d, 0x5e, 0x70, 0x73`) are `NULL` in server `KProtocolProcess` with `0` top-level client builders -> `UnusedNullSlot`.
   - **Framing bug:** `opcode.rs:357,361,365,373,393` wrongly declare `0x66, 0x67, 0x68, 0x6a, 0x72` as `VariableU16AtOffset1`; both binaries prove **`VariableU32AtOffset1`**.
   - **`U-23-PROTO-2`:** `C2S 0x72` typed `C2sFriendRelation` (`VariableU32AtOffset1`) with subs `0x00, 0x01, 0x02, 0x03, 0x08, 0x0d` (`friends.rs:375-467` emits `0x02/0x03/0x08` as `RawUnknown`).
   - **`U-23-PROTO-3`:** Both `[0x26, 0x68]`/`[0x26, 0x6a]` (`0x005086c0`/`0x0050d120`) **and** top-level `C2S 0x68` (`0x0043df00..0x0043eb65`, 11 builders, 17 subs) / top-level `C2S 0x6a` (`0x00559360`, 20 B, 6 subs) exist independently.
3. **Sub-table corrections:**
   - **`C2S 0x26` (`0x006648f8`):** `111` slots (`0x00..=0x6e`: `107` active + `4` no-op `0x09,0x0a,0x0b,0x13`); Rust maps `28` (all called — **`0` orphaned**, refuting `parity-audit-protocol-and-opcodes.md` §5.2), plus `2` owned by `TASK-05-14` (`0x21, 0x23`), leaving `77` active unmapped.
   - **`C2S 0x48` (`0x0082f906`):** all `31/31` sub-command codecs ALREADY exist (`30` `C2sNewTongHandler` + `0x12` `C2sTongChatSend`, refuting "missing 20"); remaining gap is `18` `SubXX` placeholder names + `3` `Unsupported` returns (`guild.rs:1015,1036,1039` -> `R-12B`).
   - **`C2S 0x55` (`0x00663e8e`):** `10` active cases (`0x00` `TASK-05-14`, `0x01`/`0x03` mapped, `7` unmapped -> `TASK-05-20`).
   - **`C2S 0x57` (`0x0066b164`):** `15` cases (`0x06`/`0x0e` named/called, `13` unnamed/unwired -> `TASK-05-20`; UI -> `R-12B`).
   - **`C2S 0x54` (`0x0066aaa6`):** `8` active ops + `7` default no-ops; all 8 defined in `C2sItemLockOp`, only `0x01`/`0x06` emitted (UI -> `R-08B`).
4. **Output tasks:** `TASK-05-19`, `TASK-05-20`, `TASK-05-21` (`FEAT-05`).



---

## Addendum (2026-12-16) — R-07 Enhance, Bagua/LingShi, Gem & EquipFeed Corrections

See [`docs/evidence/enhance-bagua-gem-equipfeed-parity.md`](enhance-bagua-gem-equipfeed-parity.md) for full binary/PAK/source anchors.

1. **`EnhanceCatalog` loads 38 VFS files into 33 struct fields (Claim 2 correction):** Production code reads only **2 methods / 8 files / 3 fields** — `enhance_step` (`equip_enhance`, 7 `*_enhance.txt` files, called at unreachable `host/enhance.rs:886`) and `gem_by_key` (`\settings\item\gem\item_gem.txt`, `gems` + `gems_by_key`, called at `host/enhance.rs:295`). The remaining **30 files / 30 struct fields** plus helper methods `enhance_step_by_kind` and `suit_name` have **0** production callers.
2. **`ItemAttributeTables` duplicate parsing & `ResolvedItemAttributes` (Claims 3–4 corrections):** `ItemAttributeTables` duplicates VFS parsing of `\settings\magicdesc.ini` and all 7 `*_enhance.txt` tables; `equip_enhancement()` and `magic_desc()` have **0** production callers. The struct holding `expire_time`/`has_expire_flag`/`bagua_suit_id` is `ResolvedItemAttributes` (`crates/jx2-item/src/attributes.rs:471-490`), **not** `ItemTooltipAttributes`, and all three fields have **0** production readers. `EquipRecycleTable` has **0** callers outside unreachable `host/enhance.rs:127,167,452`; tooltip entrypoints (`item_screen.rs:3428`, `host.rs:6982`) still pass `permission_ctx: None`.
3. **`WeaponEffectActive` anchor & legacy contract (Claim 1 correction):** Anchor moved from `host.rs:9364` to `host.rs:9861` (`ScriptHostCommand::WeaponEffectActive` at `:9857-9889`) -> `crates/jx2-screens/src/host/battlefield.rs:404-408` (local bool toggle only; `weapon_effect_active()` at `:316` has 0 production callers). Legacy `z_unpacked.exe 0x00644280` (Lua table `0x008fc010`) queries the equipped weapon via `GetGameData(0x18)` (`[esp+0x40]`), checks `OperationRequest(0x39, weapon_id, 5, 0)` and `OperationRequest(0x3a, weapon_id, 0, 0)`, then sends `OperationRequest(0x37, weapon_id, !active, 0)`.
4. **`equip_evolution.txt` location & `surface.txt` exclusion (Claim 5 correction):** `equip_evolution.txt` lives inside `\settings\item\equip_feed\` — there are **8** `equip_feed` tables total (not 8 + 1), plus **12** unreferenced `\settings\item\*` display/rule tables. `surface.txt` (`0x008744c4`) is intentionally excluded per `TASK-14-01-02` (`crates/jx2-item/src/catalog.rs:279`).
5. **Catalog §4.5 false positives:** `missle_res.txt` **IS** loaded (`crates/jx2-combat/src/data/missile_def.rs:9,216`) and `coin.txt` **IS** loaded (`crates/jx2-item/src/shop_catalog.rs:25,436`).
6. **Output tasks:** `TASK-14-12`, `TASK-14-13` (`FEAT-14`), `TASK-15-38` (`FEAT-15`).


---

## Addendum (2026-12-16) — R-08A Life Skills, Crafting & Gathering Corrections

See [`docs/evidence/life-skills-crafting-and-gathering-parity.md`](life-skills-crafting-and-gathering-parity.md) for full binary/PAK/source anchors.

1. **`LifeSkillIcon` (`0x2af9_7e06`) is already live as F5 Tab 1 (`KUiLiveSkill`):** `skill_screen::LEGACY_F5_LIVE_SKILL_HASH` (`skill_screen.rs:25`, `host.rs:1298,1303-1308`) opens `\ui\第三版\生活技能.ini` in production; `crafting.rs:35,162,365` (`LEGACY_LIFE_SKILL_ICON_HASH`) is a dead duplicate load to prune (not a missing screen).
2. **Already-tasked overlaps (`R-02` / `R-04` / `R-05A`):** `BntJiaoHu8` (`world_huds.rs:24,41,53`) was already removed/hidden by `TASK-15-27` (`R-02`, `DummyWnd=1` at `(19,15)` beneath `BntStateChess`); `crafting.rs:206` duplicate `(BAGUA_COMPOSE_PANEL_HASH, BAGUA_COMPOSE_PANEL_HASH)` (`0x4A58_3615`) is already fixed to `0x14f2_0c20` by `TASK-15-36` (`R-05A`, Step 1, dual-owned with `enhance.rs`); F5 `KUiLiveSkill` button rebind is owned by `TASK-13-20` (`R-04`).
3. **`C2sBaGuaSuit::Sub2` (`0x58`) is the sole hardcoded `[0; 4]` send:** `crafting.rs:255-261` (and `enhance.rs:495-502` under `TASK-15-38`) hardcodes `params: [0; 4]`; client builder `z_unpacked.exe 0x0050c450` (66 B `0x42`) proves `[0x58, 0x02, reserved_02:u32, arg1..arg4:4*u32 (+6..+21), reserved_16:u32, item_ids:10*u32 (+26..+65)]`. `0x2e` `C2sItemCompose` matches `0x00507e40` / server `0x00669114`; `0x51` `C2sCatchLifeSkill` matches `0x005085e0` / server `0x006695de` (but `selected_gather_skill_id` is pinned to min key); `0x59/0x5a/0x61/0x62` (`SwordCollectorUpgrade`/`Clean`, `ComposeSilingMountBegin`/`Cancel`) are verified 1-byte zero-payload unit packets (server `0x0066b712`/`0x0066b778`/`0x0066b7de`/`0x0066b844`).
4. **`BtnStopGather` and legacy gather lifecycle:** legacy `KUiNewGather` (`z_unpacked.exe 0x006cb4a0` polls `GetGameData(0x26)` to toggle `BtnStartGather +0x3518` vs `BtnStopGather +0x378c`) uses `OperationRequest(0x2a, 0, 1)` start (`0x006c9574`), `OperationRequest(0x18, 0, 0, 0)` stop (`0x006c9656`), and `OperationRequest(0x07, 0, 0, 1)` close (`0x006ca0d9`); Rust `crafting.rs:327-328,456-460` only clears display-only `gathering_active` locally.
5. **Crafting sub-screen reachability:** `CraftingUiState` does not implement `on_open_ui` for `S2cOpenUiSync` `0x0c` (`UpgradeSwordCollectorEquipment.ini`) or `0x10` (`ComposeMount.ini`, with `0x0f` fallthrough); `"gather"`/`"newgather"` are absent from `script_bridge.rs:230-235` `OPEN_TARGET_TABLE`, and `"compose"` (`:229`) routes to `Enhance`. `KUiComposeProgress` (`0x0d8e_fa20`) is spawned by `TASK-15-29` (`R-02`) awaiting `R-08A` producer wiring; `KUiGatherProgress` (`0xcef6_b2cb`) is mount-channel only.
6. **Output tasks:** `TASK-14-14` (`FEAT-14`), `TASK-15-39` (`FEAT-15`); **no `FEAT-16` task needed** (`TASK-16-07` owns Lua `Open(...)` parsing). `OpenUiSync 0x0c` (`SwordCollector`) is reassigned from `TASK-15-38` (`13` enhance IDs) to `TASK-15-39`.

---

## Addendum (2026-12-16) — R-08B Economy Shop, Trade, Stall, Storage & Offline Trade Corrections

See [`docs/evidence/economy-shop-trade-stall-storage-offline-parity.md`](economy-shop-trade-stall-storage-offline-parity.md) for full binary/source anchors.

1. **Auction House (`§4.1`) REFUTED via RE Rule 8:** Scanning all 28 client binaries in `D:\Games\Volam\Client-2021-Offline-Original\*.{exe,dll}` (ASCII + UTF-16LE), `z_unpacked.exe`, and `SO2GameSvrD_unpacked.bin` yields **0 hits** for `auction` / `auctionpad` / `KUiAuction`. `\ui\ui3_800\auctionpad.ini` (`0x0937_E586`) at `crates/jx2-vfs/tests/hash_tests.rs:38` is a synthetic hash test vector alongside non-existent `\ui\ui3_800\*.ini` paths (no tasks created).
2. **`KUiOfflineTrade` live in legacy binaries (`§4.1` / `§4.2`):** RTTI `.?AVKUiOfflineTrade@@` (`0x008fd820`), opened by `S2cOpenUiSync 0x0f` -> `CDC 0x8c` (`0x00634ed0`, `OpenWindow 0x006b9a10` / `CloseWindow 0x006b8b50`), loading layout `\ui\第三版\提交物品框_小.ini` (`0x008920bc`), emitting `OperationRequest(0x37, item_id_or_0, sub: 0|1|2)` (`0x006b8bae`/`0x006b91cb`/`0x006b92ac`/`0x006b9a8a`), backed on `SO2GameSvrD` by `KPlayerOfflineTrade::dwOfflineTradeScriptID` (`0x00432023`) and Lua `ListOfflineTradeItem`/`AddOfflineTradeItem`/`GetOfflineTradeItem`/`Want2AddOfflineTradeItem` (`0x01363f01..0x0154d112`).
3. **Repair modal renders `""`/`"--"` (not `"0"`):** `host/shop.rs:374-384` (fallback `"--"` `:1260-1266`) leaves `TxtPriceGold`/`TxtPriceSilver`/`TxtPriceCopper` empty because `host.rs:4966-4989` never sets `pending_repair_cost_copper`, despite `estimate_repair_price`/`estimate_item_repair_price` (`shop.rs:116, 174`) implementing `KItem::GetRepairPrice` (`SO2GameSvrD 0x0074d6dc..0x0074da99`, `item_setting.ini` `DestroyRepair`/`Repair`/`NoDecRepair` at `z_unpacked.exe 0x00874970..0x00874994`) with `0` production callers. `JudgeBtn` (`z_unpacked.exe 0x006fb51a`) and `C2S 0x2d` (`send_identify_item`, `game_session.rs:591`) are likewise orphaned.
4. **Sell/Stall count steppers match fixed-item wire protocols:** `C2S 0x26/0x04` (`[0x26, 0x04, u32 item_id]`, `storage-merchant-screen-contract.md:155`) and `C2S 0x45` (`[0x45, seller_dw_id:u32, item_id:u32, expected_price:u32]`, `trade-stall-screen-contract.md:182`) have no count field, so disabled/hidden steppers on Sell and Stall modals are correct parity.
5. **Output tasks:** `TASK-14-15` (`FEAT-14`), `TASK-15-40` (`FEAT-15`), `TASK-16-08` (`FEAT-16`), `TASK-17-11-01..02` (`FEAT-17`).

---

## Addendum (2026-12-16) — R-09 Combat Modifiers, Chaining, PK & ProcVm Audit

See [`docs/evidence/combat-modifiers-chaining-pk-and-proc-lua-parity.md`](combat-modifiers-chaining-pk-and-proc-lua-parity.md) for full binary/source anchors.

1. **Claims 1–9 validated (`7` Confirmed, `2` Partially Confirmed):** Claims 1 (`CooldownEquipmentModifiers`/`record_cooldown_with_equipment` orphaned), 2 (`SecondarySpeedModifiers`/`compute_scaled_burst_or_ankylose_with_modifiers` orphaned), 4 (`validate_cast_extended` orphaned), 5 (`resolve_next_skill_chain`/`resolve_sub_skills` orphaned), 6 (`pk.rs` builders orphaned; `SwitchTarget::Pk` silent no-op), 7 (`ProcVm` Lua 4.0 gaps vs `jx2-script::ScriptVm`), 8 (status tint, `&ss_` tokens, `skill_adjust.txt` gaps) are **Confirmed**. Claim 3 is **Partially Confirmed** (`render_bridge.rs:1594-1610` already reads `word_7` via `ActiveStatusEntry.payload`; `word_9`/`tail_bytes` and `LocalSkillRoster` extra fields have 0 prod readers). Claim 9 is **Partially Confirmed** (see item 4 below; `.3e` local effects remain `R-15A`).
2. **`skill_timing_adjust` sign bug (`0x0051a8e4`):** legacy `0x0051a8dd..0x0051a8e6` executes `sub edx, ecx` (`flat_adjust -= skill_timing_adjust`), while all 4 live Rust callers (`world.rs:2688, 2982`, `game_session.rs:4544, 8176`) pass `pct_modifier = 0` and `+timing_adjust` (inverted sign). Orphaned `aggregate_equipment_cooldown_adjustments` (`cooldown.rs:115`) uses the correct `-`.
3. **`TargetType == 3` correction (`0x00598520`):** legacy `KSkill::CanCast` jump table (`0x00598bf4`) treats `TargetType == 3` as **trap-targeting** (`nParamX == -2`, resolved via `KSubWorld::GetTrapPos` `0x00553750` / `0x004ae4f0`), not a trap-placement count limit. `crates/jx2-combat/src/validator.rs:691-697` conflated `target_type == 3` with `TrapLimitReached`; fix in `TASK-13-22`.
4. **`FollowingSkillBurstMode` proof:** exhaustive `.text` census of `GetParam(0x14)` yields only 2 callers (`0x004a6939` completion check `0 | 1`; `0x004a02df` command-interrupt check `== 1` calling `EndRushAndSnapToRelease` `0x004ac150`); `skills.txt` has `{'1': 2}` (IDs `44 -> 519`, `1942 -> 1943`) and **no values `>= 2` exist**. The real gap is the `burst_mode == 1` interrupt snap at `0x004a02df`.
5. **Output tasks:** `TASK-13-21`, `TASK-13-22`, `TASK-13-23` (`FEAT-13`), `TASK-18-09` (`FEAT-18`).

---

## Addendum (2026-12-16) — R-10 Validation Corrections

See [`docs/evidence/world-entity-sync-fsm-and-tables-parity.md`](world-entity-sync-fsm-and-tables-parity.md) for full binary/PAK/source anchors.

1. **`S2C 0x23` field corrections (§5.5, `R-10` Claim 2):** `raw_0b` (`+0x0b`) is unread padding; `stat_fd` (`+0xfd`) and `stat_105` (`+0x105`) are legacy double-writes into `KNpc+0x38d4` / `KNpc+0x38d8` overwritten by `stat_101`/`stat_109` (`stat_d4`/`stat_d8`); `player_word_ee` (`+0xee`) is already read at `crates/jx2-screens/src/host/role_status_hud.rs:253`. Confirmed unread: `field_2f`, `field_33`, `feature_flags` (7 bits with live readers), `stat_f9`, `stat_d4`/`stat_d8`.
2. **`S2C 0x25` field refutations (§5.5):** `flags2 >> 5` has no legacy client consumer (`0x4e48dd..0x4e48f6` reads only bit `0` and `(flags2 >> 1) & 0x0f`); `doing_hint > 2` has no legacy client consumer (`0x4e4ab7..0x4e4acd` handles only `1` and `2`, default no-op). Confirmed gaps: `flags1 & 0x10` alive-mismatch resync (`SendCommand(9)` `Revive` / `SendCommand(8, force=1)` `Death`), and non-local `51..=200` MPS catch-up must respect `entity.run_mode`.
3. **`S2C 0x26` `cmd 0x16`/`0x17` (`doing 23/24`) refutation (§5.5, `R-10` Claim 2):** `0x4a53d0` (`doing 23`) and `0x4a54b0` (`doing 24`) do **not** compute KnockBack/Drag displacement trajectories; `OnDoing[23]` (`0x4a6720`) is a no-op and `OnDoing[24]` (`0x4a6730`) calls `DoStand`. Rust `world.rs:3064-3097` wrongly requires `target_mps` for `doing 22/23/24` and immediately resets `doing 23` to `Stand`. `S2C 0x24` `slots_19_21` (`equipment_from_raw`) is already partially mapped; remaining refinements are `flags_3a & 0x1000` head/body/bottom passes, unmasked weapon `+0x21` with `byte[+0x27]`, and horse `+0x23 & 0xf800`.
4. **`jx2-world` TODO census (§6.2, `R-10` Claim 1):** `46` matching lines / `48` tokens; `4` stale markers (`action_duration.rs:196`, `player_effect.rs:57,148`, `entity.rs:204`) plus `world.rs:3176` (`FEAT-13-07-LEAP` stale, leap already wired at `entity.rs:260` & `sync.rs:2035-2053`); `2` already tasked by `R-09` (`pk.rs:108,270` -> `TASK-13-23`); `1` out of scope (`player_effect.rs:107` -> `R-15A`); `6` `TODO(FEAT-11-06-51)` remote `KPlayer` `S2C 0x58` (`0x004ec8c0`, registered at `0x004e1b13`).
5. **Claim 6 unreferenced table corrections (§4.5):** `动作特效表.txt` (`0xe940cca2`), `money_obj.txt` (`0x4e83b7eb`), and `obj_name_color.ini` (`0x95c38bd1`) are absent from all 15 PAKs and loose disk (RE Rule 8 double-negation; `obj.rs:120` already matches fallback palette `0x008f9494`). `npc_settings.ini` (`0x5f5b326b`, `shiina.pak`) is server-only AI config (`KNpcSet+0x1277e4..+0x1277fc`) with no client runtime consumer. `6` client-active tables (`冒血相关.txt`, `动作编号表.txt`, `变身后动作表.txt`, `图形常用动画名称.txt`, `摆摊模型级别表.txt`, `npc_wuxing.txt`) are present and wired by `TASK-11-09`.
6. **Output tasks:** `TASK-11-08`, `TASK-11-09` (`FEAT-11`), `TASK-12-06` (`FEAT-12`).

---

## Addendum (2026-12-16) — R-11 Validation & U-GAP-5 (Progression) Resolution

See [`docs/evidence/character-progression-systems-parity.md`](character-progression-systems-parity.md) for full binary/PAK/source anchors.

1. **`U-GAP-5` (progression slice) resolved:**
   - **Momentum (`Sát khí`):** `S2C 0x34` tag `0x32` (`50`, `0x004e78d6 -> 0x004e965c -> 0x004e7cf6`, `u32` at `+0x02`) -> `KPlayer+0x6678` `KPlayerMomentum::SetMomentum` (`0x005aa600`) -> `CDC 0x0f` (`0x005aa686`) -> `0x00632f45` opens `KUiMomentum::OpenWindow` (`0x0070a620`, `\ui\第三版\杀气值界面.ini` `0x4023ae09`) when `> 0` and closes (`0x0070a070`) when `== 0` (`0x00632f6a`).
   - **Meridian:** reads `KPlayerTask` (`S2C 0x50`) `2933` (`0xb75`, level @ `0x0051da00`), `2934` (`0xb76`, ZhenQi @ `0x0051dd80`), and node slots `2947..=2950` (`0xb83..=0xb86`, table `0x876170`, `0x0051dc30` `1..=4` via `0x0048bb70`); queries `GetGameData 0x76/0x77/0x78` (`0x0051e020/0x0051e050/0x0051dfc0`); emits `C2S 0x26` sub `0x65` (`0x0050bd80(0x65, (arg1 << 16) | arg2)`) via `GetGameData 0x7c` (`0x00413350`).
   - **Fair:** `KFairManager` (`0x005b10f0`) / `KUiFair` reads `KPlayerTask 3510` (`0xdb6`) & `3230` (`0xc9e`) (`vtbl+0x2c 0x12`) plus `GetGameData 0x89` (`0x004139e7`, `[eax+0x36d2dc]`); emits `C2S 0x55` sub `0x06` (`0x0050bdf0(0x06, p1, p2)`, 10 B) via `OperationRequest 0xc8` (`0x0041c836`); tables `\settings\fair.txt` (`0x735a4e64`), `\settings\fair_star.txt` (`0xe5ae34dd`).
   - **Collection:** `S2C 0x92` (`0x005cb900`, `[KPlayer+0x13658 + (slot << 10)]`, `<= 0x400` B/slot) is exclusively Collection; `C2S 0x64` (`0x00507f80..0x0050815e`, fixed 40 B) has 4 subcommands: `0x00` Collect (`0x00507f80`, caller `0x005cb280`, `mode`, `target_id`, `extra_flag`, optional 32 B `tail_32` when `mode == 1`; 12 B copied), `0x01` Withdraw (`0x00508000`, caller `0x005cb42c`, `mode`, `target_id`, optional `tail_32` when `mode == 1`; 12 B copied), `0x02` Exhibit/Convert (`0x00508080`, callers `0x0056836f`/`0x005cb4fe`, `mode`, `target_id`), `0x03` Rename/Tag (`0x005080e0`, caller `0x005cb67a`, `mode`, `target_id`, 32 B NUL-term string).
   - **Charm:** `S2C 0xa4` (`0x004ee390 -> 0x0053d2d0`, 29 B) writes 5 category scores (`+0x01..+0x14`, clamped `0..=99_999_999` at `0x0053cf60`), total charm (`+0x15`, clamped `0..=99_999_999` at `0x0053d060`), charm rank/level (`+0x19`, clamped `0..=9_999` at `0x0053d120`), and notifies `CDC 0xc0` (`0x0053d35f`); emits `C2S 0x26` sub `0x33` (`0x0050bd80(0x33, param)`, e.g. `0x59`) via `OperationRequest 0x96` (`0x0041ba11`); tables `\settings\player\charm_level.txt` (`0xac2b50b0`), `\settings\player\charm_rank.txt` (`0x2dc7a126`).
2. **Refutations / corrections:**
   - `S2C 0x92` belongs exclusively to Collection (`KPlayer+0x13658`), not Meridian or LeftPearl; `S2C 0x9b` is `(name: [u8; 66], tag: u16)` records (per `R-06A`), not Meridian/Collection/LeftPearl.
   - `S2C 0xa4` is `KPlayerCharm` (not `reborn_attr_tails`; Rust `world.rs:2226` `local_reborn_attr_tails` and `sync.rs:567-585` mislabel and truncate it).
   - Pet roster S2C uses `KPlayerTask` (already implemented at `game_session.rs:3775`, 6 F3 C2S ops wired); Claim 1 lists 7 pet tables (catalog §4.5 counts 7 Pet + 2 Gu = 9); missing Pet UI is `KUiPetBook`/`KUiPetCompose`.
   - No `KUiGu*` RTTI screen exists in `z_unpacked.exe`; `gu_setting.ini` & `gu_matrix_title.txt` are loaded at startup (`0x00557390`, caller `0x004cd22d`).
   - `0x6890f23a` (`m魅力-排名.ini`) is `KUiCharmRank` (not `KUiCharmPage`, which is the abstract base class).
3. **Output tasks:** `TASK-11-10` (`FEAT-11`), `TASK-14-16` (`FEAT-14`), `TASK-15-41-01..03` (`FEAT-15`).

---

## Addendum (2026-12-16) — R-12A Validation & U-GAP-5 (Social Messaging) Resolution

See [`docs/evidence/social-friends-mail-chat-and-emotes-parity.md`](social-friends-mail-chat-and-emotes-parity.md) for full binary/PAK/source anchors.

1. **Voice Chat refuted (RE Rule 1 + Rule 8):** `0` hits across `z_unpacked.exe` and all client binaries in `D:\Games\Volam\Client-2021-Offline-Original\` (`KUiVoice`, `DirectSoundCapture`, `waveInOpen`, `语音` GBK/UTF-16LE, `麦克风`, `voicechat`). Zero tasks created for voice chat.
2. **Path & symbol corrections:**
   - Chat cost table path is `\settings\player\chat_cost.ini` (`0x8d3b21c2`, 686 B), NOT `chatcost.ini` (absent from PAKs).
   - Blacklist filter symbol is `ChatStore::apply_chat_channel_with_blacklist` (`store.rs:289-301`, NOT `apply_chat_channel_filtered`), and legacy `0x00630620` filters BOTH channel messages (`0x00630730 @ 0x00630875`) AND whispers (`0x006308f0 @ 0x00630963`).
3. **`ChatChannelKind::City` nuance:** `chat_cost.ini [2]` defines City send cost (`Level=20, ManaPercent=20`) while `0x181bce67` disables City via `SendMsgInterval = 1_000_000_000` (config-gated read-only).
4. **`U-GAP-5` social messaging slice resolved:** `S2C 0xa6` subs `1,2,3,5,8,10` (`0x004ed9d0`, jt `0x004edb30`; subs `4,6,7,9` are C2S-only no-ops), `C2S 0x69` `sub 0` (`0x00456ee0` `0x78`-byte attachment serializer) + `subs 4,6,7,9`; Mail INI controls in `邮件系统-收件箱.ini` (`0x4e3316fa`), `邮件系统-发件箱.ini` (`0x88156f48`), `邮件系统-单封邮件.ini` (`0x04fe6191`); reachability via Lua `Open("MailBox")` (`0x008fbba0[0x26]`).
5. **Output tasks:** `TASK-17-12` (`FEAT-17`), `TASK-15-42-01..02` (`FEAT-15`).

---

## Addendum (2026-12-16) — R-12B Validation & U-GAP-5 (Guild/Marriage) Closure

See [`docs/evidence/guild-tong-city-melee-salary-contract.md`](guild-tong-city-melee-salary-contract.md) and [`docs/evidence/party-marriage-master-interaction-contract.md`](party-marriage-master-interaction-contract.md) for full binary/PAK/source anchors.

1. **`U-GAP-5` fully closed (Guild/Marriage final slice):**
   - **Marriage:** only 1 read-only RTTI class exists (`KUiMarriageInfo`, F3 Tab 4 `主界面-玩家信息分页-婚姻.ini`); `0` `KUiWed*`/`KUiDivorce*`/`离婚`/`婚礼` strings in `z_unpacked.exe` (RE Rule 8). Propose (`求婚`/`被求婚`) uses interactive action `C2S 0x3d..0x3f`/`S2C 0x52..0x54`; Ceremony & Divorce are server NPC Lua dialogs (`S2C 0x28`/NpcSay) — no dedicated Marriage C2S opcode or UI screen exists.
   - **Guild:** `\settings\tongsetting\tongtotem.txt` (`0xef4d02bb`, 457 B, 8 cols, 10 rows `1..=10`) matches `parse_tong_totem_tsv` 100%; `C2S 0x48` `0x0b` (`AppointMember`, 150 B `4×32 B + 4×u32`), `0x1c` (`ModifyMemberTitle`, 78 B `2×32 B + 2×u32`), and `0x14`/`0x15` (`Put/GetResToTong`, `count:u8` + 5-byte `{res_type:u8, amount:u32}` entries) verified (`U-5`/`U-6` resolved).
2. **Corrections:**
   - `KUiJbz` (`vt 0x890a90`, `\ui\第三版\jbz.ini` `0xa6b25939`, 3,960 B) is **Tụ Bảo Trai** (IBShop treasure draw: `btnStartFree`/`btnStartIB`/`btnStartIB10`, `"Số lần dùng Thiên Kiều Lệnh"`), NOT a Guild/Tong screen.
   - 4 Guild INIs (`城市管理界面.ini` `KUiCityManager`, `帮会发钱界面.ini` `KUiTongSalary`, `帮会职位任命.ini` `KUiTongAssignBox`, `帮会指派称号.ini` `KUiTongAssignTitle`) are absent from all 15 PAKs + loose disk (RE Rule 8 double-negation); the remaining 7 Tong screens + `UiTongTotem` are present in `ui.pak`.
   - `KUiTongBox` has `0` RTTI hits in `z_unpacked.exe`; guild storage (`ROOM_GUILD_BOX = 19`) reuses the storage container UI/flow.
   - `DismissTong` (`0x11`) & `TransRes*` (`0x16`/`0x17`) are confirmed 20 B server NO-OP stubs (`SO2GameSvrD` `leave; ret`); rejecting them matches the 2021 server.
   - Party `BtnHelp`/`ScrollUp`/`ScrollDown`/`ScrollNearby_Btn` (`host/party.rs:151-156`) having `script = None` is NOT a defect — they are live-wired via `legacy_widget_hits` (`:1971-1994`); `KUiTeamOverview::WndProc` (`0x0067d460..0x0067d570`) only handles LeftClick whisper (`0x68a160`/`0x675880`) and Ctrl+LeftClick (`0x67d150`), with no legacy right-click context menu.
3. **Output tasks:** `TASK-17-13-01..02`, `TASK-17-14` (`FEAT-17`), `TASK-15-43-01..03` (`FEAT-15`).

---

## Addendum (2026-12-16) — R-13 Validation Corrections

See [`docs/evidence/quest-triggers-and-bounty-automation-contract.md`](quest-triggers-and-bounty-automation-contract.md) for full binary/PAK/source anchors.

1. **`TaskEventEntry::can_share` refuted as client gap (§5.7):** `task_event.txt` and `CanShare` have 0 hits in `z_unpacked.exe` (server/legacy table only; no client quest-sharing UI or consumer). `GTaskDialogEntry` is partially live: `gtask_description` (`catalog.rs:918-931`) and `gtask_matches_progress` (`store.rs:563-566`) read `description` and `get_talk.first()` in production; only `finish_talk` (`catalog.rs:90`) and `get_talk[1..]` are unread.
2. **Path correction — `large_msg_info.txt` (§4.5):** Canonical path is `\settings\datacfg\large_msg_info.txt` (`0x0d9c3283`, 9,242 B, 11 lines, loader `0x00447030`, caller `0x0040456d`); `\settings\large_msg_info.txt` (`0x74f128f2`) is absent from all PAKs. All 4 listed config tables (`task_main.txt` `0xff7b5864`, `activity_interface_condition.txt` `0x605164bc`, `pop_family.txt` `0x204ae9fc` + `pop_data.txt` `0xd942d96c`, `large_msg_info.txt` `0x0d9c3283`) are verified present in `z_unpacked.exe` and `data/*.pak`.
3. **Already-tasked overlaps:** `TASK-15-31` (`R-03`), `TASK-15-32` (`R-03`), `TASK-15-34` (`R-05A`), `TASK-15-37` (`R-05A`), `TASK-16-07` (`R-03`), `TASK-05-19` (`R-06B`), and `TASK-05-20` (`R-06B`) already own `OpenUiSync`/`YunBiao`, countdown state, `KUiCountDown` `0x9d3133c1`, synthetic overlay removal on 4 present INIs, `S2C 0x28`/`0x7c` dispatch, and raw `C2S 0x6a`/`0x52`/`0x65` codecs.
4. **Auto-skill rotation & anti-autoplay:** Auto-skill rotation is refuted as a legacy client parity gap (`client-automation-and-pickup-seam.md` §1: 29-binary census found 0 built-in auto-attack/skill-rotation bot; `Open("neigua")` `0x0064bfe7` is a dead stub; `autovl2.exe` is external). Anti-autoplay (`C2S 0x49` / `KUiAntiPlug` / `f反外挂.ini`) is owned by `R-18A`.
5. **Output tasks:** `TASK-16-09` (`FEAT-16`), `TASK-18-10` (`FEAT-18`), `TASK-15-44-01..04` (`FEAT-15`).

---

## Addendum (2026-12-16) — R-14 Validation Corrections

See [`docs/evidence/map-search-minimap-controls-dynamic-obstacles-contract.md`](map-search-minimap-controls-dynamic-obstacles-contract.md) for full binary/PAK/source anchors.

1. **Claim 7 refuted as a legacy parity defect (§5.8):** Legacy global A* (`0x5f76b0..0x5f8550`) makes **0 calls** to `KSubWorld::TestBarrier*` (`0x553980..0x554100`), `KRegion::GetBarrier` (`0x5aea00`/`0x5aea50`), or dynamic entity occupancy. It operates solely on `Extracted_Map_%d.map` cells + clearance weights `(val & 0x0f) + 0x20` (`((w1+w2)*14)/2` diag @ `0x5f82ef`, `((w1+w2)*10)/2` cardinal @ `0x5f8339`). Sub-cell triangles (`nKind=2..5`) and `EntityOccupancyQuery` live at `LocalPathFinder`/`KFindPath`, already implemented in `crates/jx2-nav/src/find_path.rs` and `crates/jx2-world/src/world.rs:3101`. Do NOT add sub-cell triangles or `EntityOccupancyQuery` to global A*.
2. **Claim 8 nuance (§5.8):** `ExtractedMap::parse` (`crates/jx2-nav/src/extracted_map.rs:24`) IS actively used in production (`crates/jx2-screens/src/world_map_runtime.rs:349, 355`), but skips per-cell `region_id = val >> 4` / `weight = (val & 0x0f) + 0x20` and ignores the entire trailing hierarchical region graph (`0x5f9890` centroids + `0x5f8f10` `N x N` next-hop routing matrix), verified with `0` trailing bytes leftover on 5 maps (`100, 150, 200, 300, 350`).
3. **`KUiWorldmapButton` & `KUiFlashButton` resolution (handed off from `R-05A`):** Neither is a standalone screen INI. `KUiWorldmapButton` (RTTI `0x8fe658`, vtable `0x896d74`, `WndProc 0x70e1a0`) is a `KWndButton` subclass for `KUiWorldmap` locus markers displaying hover tooltips (`0x506 -> 0x70d8a0 -> 0x716040/0x716070`); `KUiFlashButton` (RTTI `0x8fcb68`, vtable `0x88da2c`, single ref `0x6676d4`) is an animated HUD `KWndButton` subclass. `KUiInputPos` PAK INI is `\ui\第三版\坐标输入框.ini` (`ui.pak`, hash `0xbbf575a6`, 766 B; `[Main]`, `[txtX]`, `[txtY]`, `[editX]`/`[editY]` `MaxLen=3`, `[btnOk]`).
4. **Additional confirmed contract gaps (§5.8):** `WorldSearchCatalog` (`search.rs:54-314`) & `WorldMapSearchState` (`world_map.rs:476-525`) have 0 production callers; `search.rs:29-43` buckets `map_traffic.ini` `Type=2` (`1,202` `.spr` markers) into `Other` instead of a typed `Sprite`; `host.rs:3731` parses `[0]` only from `map_links.ini` (`0x637af7ec`, 16,421 B) which has **118 sections** (`[0]` + 117 per-map `20x20` portal hotspot sections); all 8 bound minimap/regional/world-map scripts (`SCRIPT_MINIMAP_FLAG/DES_POS/PAN`, `SCRIPT_REGIONAL_PAN_{UP,DOWN,LEFT,RIGHT}`, `SCRIPT_WORLD_MAP_INPUT_POS`) have 0 handlers in `host.rs`; `ObstacleGrid::set_dynamic_obstacle`/`clear_dynamic_obstacle` have 0 production callers vs legacy `KRegion::AddObj` (`0x5ae741`) / `KRegion::RemoveObj` (`0x5ae9be`) passing `KObj+0x218` (`object.txt` col 2 `Obstacle`).
5. **Output tasks:** `TASK-12-07` (`FEAT-12`), `TASK-15-45-01..03` (`FEAT-15`).

---

## Addendum (2026-12-16) — R-15A Validation Corrections & U-GAP-6 (VFX/Environment) Resolution

See [`docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md`](vfx-trails-lighting-shadows-weather-environment-contract.md) for full binary/PAK/source anchors.

1. **`U-GAP-6` (VFX/environment slice), `U-VFX-2`, and `U-22-AMBIENT-1` resolved:**
   - **`U-VFX-2`:** `represent3.dll` concrete `shell_t` singleton `0x10148680` (vtable `0x1011d914`), slot `[29]`/`+0x74` `AddLight` = `0x1006dd00` is an empty no-op stub (`ret 0x14`), with `0` `IDirect3DDevice9::SetLight`/`LightEnable` calls in `0x10001000..0x10040000`. Legacy JX2 2021 has no dynamic missile point lights on terrain, sprites, or meshes.
   - **`U-22-AMBIENT-1`:** `z_unpacked.exe 0x4e0890` (`KScenePlaceC::SetCurrentTime`) -> `0x4dadf0` (`KAmbient::GetAmbient`) computes `game_minute = (dwCurrentTime / 100) % 1440` (stored at `KScenePlaceC+0x7dbc0`, matching `100 * 1440 = 144,000 == TICKS_PER_GAME_DAY`), driven by `S2C 0x60` (`SyncFrame`) -> `GameSession::server_frame`.
   - **`U-GAP-6` cosmetics/DDS/3D-UI-preview slice** remains owned by `R-15B`.
2. **Refuted non-legacy claims:**
   - **Claim 5 petals/fog weather:** `z_unpacked.exe` has only 2 weather classes — `KWeatherRain` (`0x5e3f84`) and snow (`0x5e4ade`); petals and fog do not exist, and `\settings\weather\weather.ini` is absent from all shipped 2021 PAKs (`0` hits).
   - **Claim 7 terrain/sprite point lights:** `represent3.dll` `AddLight` (`0x1006dd00`) is a no-op (`ret 0x14`); legacy has no terrain/sprite point lights. Existing 3D mesh `PointLights` already exceed legacy parity and only need gating on `RenderConfig::dynamic_light && light_switch`.
   - **Claim 9 `.3e` multi-particle sim & Type-6 `.mtl`:** Existing `represent3.dll` RE (`skill-animation-and-3e-sfx-rendering.md`, `skill-missile-spawn-collision-and-3e-parity.md`) proved Tracks 1/3/4/5 are Y-rotation / 3D scale / step visibility / rotation pivot (`1, 2`) with no particle physics simulation, and Type-6 uses `+0x44` `.SPR` exclusively (`0` `.mtl` loads). Catalog misread stale field names in `fx.rs:38-55`; action is field renaming only.
   - **Claim 10 (5 of 7 items):** Water reflections/animation, skybox/cloud layer, distance fog (`D3DRS_FOGENABLE=TRUE` 0 hits in renderer `0x10001000..0x10040000`, only dead D3DX9 stub `0x100a496f`), camera rotation/smooth zoom (`0x64f780`/`0x64f8bc` discrete step commands on fixed isometric projection), and mesh LOD (`0` hits; texture mipmaps/anisotropy handled in `TASK-22-83`) are non-legacy and refuted.
3. **Corrections:**
   - **`color_adjustment.ini` (`0x915953a5`, 145 B, loader `0x4044af`):** Is **NPC status-effect RGB tinting** (`None`, `Palsy`, `Fetter`, `Poison`, `MoveSlow`, `AttackSlow`, `OverLap` divided by `256.0`), NOT post-process color grading.
   - **`BladeBinaryFile::parse` (`fx.rs:695`):** Header offset bug caught against `represent3.dll 0x100130b0..0x100131f2` (`blade_media_t::load`): `num_frames` is at `+0x08` (not `+0x1c`) and `data_offset` is at `+0x0c`, with `0x94` (148 B) stride (`+0x00` frame time/flag, `+0x28` tip, `+0x34` base).
   - **Shadows:** `\image\player\Texture\Shadow.png` (`0x5952fa62`, 4,005 B PNG) IS present in `image.pak` & `shiina.pak`, and all 5 `shadow_{s,m,l,xl,long}.ini` point to it; `ensure_shadow_texture` (`world_renderer.rs:1776-1780`) rejects `.png` (`.tga`-only), forcing 100% radial blob fallback.
   - **`DecorateEffectInfo.ini` (`0xfddb46aa`):** Present at 255 KB (`settings.pak`), 304 KB (`update_c.pak`), and **388 KB (`shiina.pak`)**; loaded in `z_unpacked.exe` with 0 hits in `crates/`.
4. **Output tasks:** `TASK-06-08-01..04` (`FEAT-06`), `TASK-07-10-01..05` (`FEAT-07`).

---

## Addendum (2026-12-16) — R-15B Validation Corrections & Final U-GAP-6 Closure

See [`docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md`](cosmetics-dds-spr-and-3d-ui-preview-contract.md) for full binary/PAK/source anchors.

1. **`U-GAP-6` is now 100% RESOLVED across `R-15A` + `R-15B` (and `U-2` resolved):**
   - `R-15B` closes the final cosmetics/DDS/3D-UI-preview slice of `U-GAP-6`.
   - `U-2` (`3d-skinning-material-and-player-equip-sync.md` §6 `S2C 0x34` tag `0x0b` / `extra_slots` rendering) is resolved: `extra_slots[0..6]` map to `Cap_%d`, `Cloth_%d`, `Foot_%d` in `DecorateEffectInfo.ini` (`0xfddb46aa`).
2. **Claim 6 refutation & `portrait.ini` absence:**
   - All 16 hero body-part tables (`{标准男,魁梧男,性感女,娇小女}主角{头部,躯体,下身,坐骑}.txt`) are **already dynamically loaded** by `NpcResRegistry::load_from_vfs` (`npcres.rs:703-728`) via `人物类型.txt`; the catalog's "unreferenced" flag was a string-grep false positive.
   - `\settings\portrait.ini` (`0x650416`, caller `0x622f46`) is **absent from all 15 shipped 2021 PAKs** (`0` hits) and `crates/`; it requires an optional parser with graceful fallback.
3. **Claim 3 schema corrections:**
   - `packed_23` (`WorldEntity::decoded_mantle`, `0x49a3c0 -> 0x49ab70 -> 0x4fb590`) is **NOT a cloth mantle mesh** — it resolves **Weapon Effect Active** from `\settings\weaponeffect\weapon_effect_active_info.txt` (`0x5c150e`) and attaches the `.3e` effect to `KNpcRes+0xe64`.
   - `equipment.extra_slots[0..6]` (`S2C 0x24` / `S2C 0x34` tag `0x0b`, `0x4a9a60 -> 0x4fb180 -> 0x5f19d0`) are **NOT a cloak** — they store `3 x 2` decorative `.3e` effect slots formatted via `0x8fb000..0x8fb040` as **`Cap_%d`, `Cloth_%d`, `Foot_%d`** in `\settings\npcres\DecorateEffectInfo.ini` (`0xfddb46aa`).
   - `WorldState::mount_aura` (`S2C 0x24` `+0xc3..+0xc7`) resolves via `0x8fb060` as **`Horse_%d`** in `\settings\npcres\DecorateEffectInfo.ini`.
   - Wings (`翅膀`) have `0` dedicated binary subsystem hits in `z_unpacked.exe` and `represent3.dll` (data-driven via `DecorateEffectInfo.ini` / `DecorateModelInfo.ini` slots).
4. **Claim 1/2 DDS `.spr` corpus census:**
   - `decode_dds` (`crates/jx2-render/src/spr.rs:658-778`), `external_dds_path` (`:570-599`), and `decode_external_dds_frame` (`:602-649`) have `0` external production callers; all 4 production `.spr` decode sites reject/fail `is_dds_spr()`.
   - Shipped 2021 PAK census across 8 archives (`ui`, `uimage`, `spr`, `image`, `resource`, `maps`, `update_c`, `shiina`) sampled **`4,355` classic `.spr` (`bNewSpr == 0`)**, **`0` DDS `.spr` (`bNewSpr != 0`)**, and **`0` standalone `.dds` files**. A unified `decode_frame_with_vfs` seam closes the 4 rejection sites cleanly.
5. **Output tasks:** `TASK-07-11` (`FEAT-07`), `TASK-10-19` (`FEAT-10`), `TASK-15-46-01..03` (`FEAT-15`).

---

## Addendum (2026-12-16) — R-16A Validation Corrections & U-GAP-7 Resolution

See [`docs/evidence/rich-text-typography-and-cjk-fallback.md`](rich-text-typography-and-cjk-fallback.md) for full binary/PAK/source anchors.

1. **`U-GAP-7` is now 100% RESOLVED (and `U-10-17-1` clarified):**
   - **Inline pictures (`<pic=N>`, `<embedpic=N/>`, `0x06` `EmbeddedPic`):** `z_unpacked.exe` `KInlinePicSink` (RTTI `0x8fb8dc`, vtable `0x889f8c`, `Init 0x627220`, `DrawPic 0x6260e0`, `GetPicSize 0x626500`) loads `\ui\表情大全.ini` (`0x02a39b43`, `10,639` B in `ui.pak`, `10,810` B in `shiina.pak`/`update_c.pak`; `[List] Count=159`, sections `[Face1]`..`[Face159]` with `Spr=` and optional `Frame=`). Index split (`0x6260f3..0x626148`): `index < 0x1000` indexes the static `表情大全.ini` table, `index >= 0x1000` indexes dynamic runtime pictures (`this+0x38`); missing/out-of-range returns `0` (`0x626122`, safe `0 px` no-op). Layout reserves natural `.spr` canvas `(width, height)`. `[Face61]` (`铜板.spr`) and `[Face62]` (`银两.spr`) match `%d<pic=60>`/`%d<pic=61>`/`%d<pic=62>` (`0x89fddc..0x89fe00`) and `<embedpic=\d{1,3}/>` (`0x89acf8`).
   - **Link click payloads (`KRichText` `0x7450cf`, `0x74519e`, regexes `0x89ac18..0x89ad80`):** `<ActionPoint=.*?>.*?</ActionPoint>` (`0x89ac44`) executes Lua `ActionPoint('%s')` (`0x7450cf`) / `ActionPoint('%s,talk')` (`0x89b3e0`); `<URL=.*?>.*?</URL>` (`0x89ad80`) executes Lua `Open([[%s]])` (`0x74519e -> 0x644770`, in-game UI opener, NOT blind `ShellExecuteA`); `<item=\d{1,5},\d{1,5},\d{1,5}>.*?</item>` (`0x89ac18`) opens the item catalog inspection/tooltip (`chat-commands-itemlinks-and-news.md` §3).
2. **Claim 2 nuance (§5.9):** `jx2-ui` ALREADY implements `RichSpec::link_at` (`crates/jx2-ui/src/widgets/rich_text.rs:44-81`, called at `shell/mod.rs:1776-1789`), but it is a naive single-line cursor walk ignoring word-wrap/alignment/inline-pics with no hover feedback; `link_target_script` (`OpenUrl`, `OpenItem`, `ActionPoint`) has `0` handlers in `jx2-script`/`jx2-screens` (dead-end Lua error). Chat `<item>` (`jx2-social/src/grammar.rs:191` + `host/chat.rs:1588`) and F11 `<ActionPoint>` (`jx2-quest/src/catalog.rs:979` + `game_session.rs:2942`) use separate ad-hoc parsers.
3. **Claim 3 refuted on numeric RGB (§5.9):** `Shiina.dll 0x100e314a..0x100e324d` rejects any `<color=...>` (`0x100e3162: cmp $0x8, %esi; jge fail`) or `<bclr=...>` (`0x100e31d1: cmp $0x8, %esi; jge fail`) value of length `>= 8` and strictly looks up the 44-entry named color table at `0x10102f00..0x101030e4`; `<color>`/`<bclr>` emit flat restore bytes `0x03`/`0x05`. PAK corpus scan (`ui.pak` + `settings.pak`) finds **`0` occurrences** of `<color=R,G,B>` and **`0` occurrences** of `<bclr=R,G,B>`. Do NOT add numeric RGB tags; adding a backwards-compatible color stack (pop on `<color>`/`<bclr>`, fallback to default) resolves `U-10-17-1` for nested tooltip color tags without breaking flat tags.
4. **Claim 7 refuted as non-legacy (§5.9):** Exhaustive audit of all `49` `represent3.dll` config keys (`0x101174c0..0x10117900`) and `show_text_border` (`0x100017d5 -> 0x101485c0`) confirms legacy JX2 has **`0` text drop-shadow `(dx, dy)` offset pass** — glyph contrast uses solely the baked-in 0-offset ASF border (`show_text_border` + `BorderColor`, already fixed in `TASK-22-91`), while `KUiNewsMessage` `ShadowColor` is a backdrop rectangle. Do NOT add drop-shadow passes.
5. **Confirmed remaining typography/fallback gaps (§5.9):** `FONT_HASHES` (`font/mod.rs:23, 87-112`) loaded from `font.pak` directly at `host.rs:12960-12971` bypassing `Vfs`; `encoded.rs:76-79` decodes non-control bytes unconditionally as 1-byte TCVN3 (legacy `Shiina.dll` `LOC_SetLocalCharacterSet` `0x100E2DA0` switches DBCS GBK mode 0 vs single-byte TCVN3 mode 2/3); `NoFallbackFont` only in production (`CompositeFont` 0 callers), `GlyphAtlas` packs TCVN3 `0..512` only, `TextRenderer::glyph_slot`/`emit_glyph` (`renderer.rs:229-267`) hardcode `char_to_tcvn3`, vs `represent3.dll` `CreateFontIndirectA` (`0x10138d06`) + `install_fonts` (`0x10117764`).
6. **Output tasks:** `TASK-08-10` (`FEAT-08`), `TASK-10-20` (`FEAT-10`).

---

## Addendum (2026-12-16) — R-16B Audio Validation & Legacy Counter-Evidence

See [`docs/evidence/audio-director-bus-and-positional-sfx.md`](audio-director-bus-and-positional-sfx.md) for full binary/PAK/source anchors.

1. **Claim 1 Confirmed:** `WorldAudioDirector::on_weather_changed` and `play_game_audio_events` (`audio_director.rs:118-148`) have `0` production callers; `host.rs:11581-11588` omits both (`TODO(FEAT-23-STAGE2)` at `audio_director.rs:118`). `RenderFrame::weather` (`render_bridge.rs:1319`) and `RenderFrame::game_audio_events` (`render_bridge.rs:1623-1688`) are already populated. Adjacent orphan: `crates/jx2-app/src/news_and_sysmsg.rs:175-200, 214, 260-263` (`ShowChatSideEffect::PlayMusic`/`PlaySound` `S2C 0x28` `msg_type 6/7` and `DoScriptAction::PlaySound`).
2. **Claim 2 Partially Confirmed (legacy audio stripped):** Rust `WeatherAudioEntry::flare_sounds`/`flare_time_ms` (`crates/jx2-audio/src/ambient.rs:14-19`) have `0` production readers and `crates/jx2-render/src/fx.rs:1012-1142` ignores `flare_time`. However, legacy `KWeatherRain::ReadInfoFromIniFile` (`z_unpacked.exe:0x5e3f84..0x5e4251`) parses `RainSound` `+0x74`, `FlareSound1..3` `+0xc4/+0x114/+0x164`, `FlareTime` `+0x50`, and `Breath` (`0x5e4290..0x5e47bf`) ramps `m_nSoundVolume` `+0x1b4`, yet byte-scanning `0x5e3cb0..0x5e5300` proves none of those fields reach `g_pSoundShell` (`PlaySound` `0x5e3dd0..0x5e3e12`). `\settings\weather\weather.ini` has `0` hits across all 15 shipped 2021 PAKs. Engine/server-driven INI support remains valid when supplied on disk/custom PAK.
3. **Claim 3 Confirmed (plus worse wiring bug):** `options.rs:497-502` `adjust_volume` sets both `draft_volume` and `draft_sfx_volume`, and with `slider_to_gain = (v/100)^2` (`mixer.rs:139-142`) × Master multiplication (`mixer.rs:217-223`) yields `(v/100)^4`. `bind_legacy_options_widgets` (`options.rs:804-815`) misroutes legacy `BtnSoundDown`/`BtnSoundUp` to `adjust_volume` instead of orphaned `adjust_sfx_volume` (`options.rs:475-479`). `tests/system_huds_parity_tests.rs:263-318` (`sfx: 60` coinciding with `80 - 20`) masked the overwrite; `tests/options_tests.rs:740-754` locks `BtnSoundDown` mutating `VolLabel`. Legacy `KUiOptions` (`0x6ff800..0x701100`) uses independent `GOI_OPTION_SETTING` `0x36` sub-op `2` (Music) and `3` (SFX -> `ds:0xa64e38 = vol == 0 ? -10000 : vol * 30 - 3000`) with no Master bus.
4. **Claim 4 Partially Confirmed (refuted as legacy UI parity gap):** Confirmed in Rust (`options.rs`, `mixer.rs:31, 66, 82`, `config.rs:51, 66, 69`, `lib.rs:384-438`), but legacy `\ui\第三版\系统菜单.ini` (`0xa6e77a63`) and `KUiOptions` (`0x6ffc28..0x6ffcc9`) contain **only 2 audio sliders**: `ScrollMusic`/`BtnMusicDown`/`BtnMusicUp` and `ScrollSound`/`BtnSoundDown`/`BtnSoundUp`. `Bus::Master` and `Bus::Ambient` are Rust-modern buses; optional Ambient fallback controls must not alter the legacy 2-slider layout.
5. **Claim 5 Partially Confirmed (3D/Z legacy sub-claim Refuted):** Rust `spatial.rs:66-71, 115-163`, `backend.rs:112-167, 365-366`, `sfx.rs:46-60, 261-276`, `lib.rs:511-513, 544-594`, and `audio_director.rs:44-45, 219-222, 281-284, 315-321` confirm static 2D pan with inferred `800`/`320` MPS defaults and no live loop updates. Legacy `z_unpacked.exe:0x45d7f3..0x45d935` and `0x4672f0..0x4673a1` read `(x, y, z)` via `GetMpsPos` (`0x406b80 -> 0x4c0af0 + 0x36d310 -> 0x4ddf60`), ignore `z`, compute 2D Euclidean distance (`0x422de0`), `pan = clamp((ex - lx) * 5, -10000, 10000)` -> **`pan_radius = 2000` MPS**, `factor = max(0.0, (5000 - dist_2d) / 5000.0)` -> **`max_distance = 5000` MPS** (`0x1388` at `0x45d85d`, `5000.0` double at `0x864908`), and `vol_db = max(-10000, int((base_vol < 0 ? base_vol : -1) / factor))`. `sound.dll` concrete `ISoundShell` vtable `0x1000f780` (`CreateSoundShell` `0x10003030`, ctor `0x100030e0`) only calls 2D `IDirectSoundBuffer` `SetVolume`/`SetPan`/`Play` with `0` DirectSound3D references (`3D` byte hit at `sound.dll` offset `0x1733f` is a frequency float lookup table).
6. **Claim 6 Confirmed (slot swap):** Legacy `KWndButton` (`0x71a0e7..0x71a0f9`) checks `NoOverSound` (`[esi+0x194] & 0x8 == 0`) and calls `UiSoundPlay(2)` (`0x64e4a0`, `[Ui] 2 = \Sound\sound_i002.wav` = **Hover**), while 100+ UI click/panel actions call `UiSoundPlay(0)` (`[Ui] 0 = \Sound\sound_i001.wav` = **Click**) or `UiSoundPlay(1)` (`\Sound\sound_i014.wav`). Rust swaps them (`Click -> [Ui] 2`, `Hover -> no-op`) despite `ButtonInteraction::update_hover` (`crates/jx2-ui/src/interaction.rs:280-282`) gating on `no_over_sound`.
7. **Claim 7 Confirmed:** `audio_director.rs:91` plays `tracks().first()`. Legacy `z_unpacked.exe:0x658680..0x658760` reads `\ui\杂烩.ini` `[JustLaunched]` `TitleMusicCount` (`2`), computes `rand() % TitleMusicCount` (`0x6586d3..0x6586e9`), formats `TitleMusic_%d`, stops current music (`+0x20`), and calls `ISoundShell::PlayMusic(path, /*loop=*/1)` (`ui.pak`: `\music\越语三生三世.mp3` & `\music\越语剑侠情缘.mp3`; `shiina.pak`: `\music\eopi1.mp3` & `\music\eopi2.mp3`). Shipped `\settings\music_list.ini` `[MAP]` has `0` multi-ID rows, matching `MusicTable::parse`.
8. **Output tasks:** `TASK-09-05` (`FEAT-09`), `TASK-15-47` (`FEAT-15`). Evidence: [`audio-director-bus-and-positional-sfx.md`](audio-director-bus-and-positional-sfx.md).

---

## Addendum (2026-12-16) — R-17 Lua 4.0, KLuaScript Bindings & U-GAP-8 (Lua Slice) Resolution

See [`docs/evidence/lua-4-runtime-shortcuts-and-script-host-commands.md`](lua-4-runtime-shortcuts-and-script-host-commands.md) for full binary/PAK/source anchors.

1. **`U-GAP-8` (Lua slice) is RESOLVED:**
   - Exact legacy census across all 7 `TLua_Funcs` tables (`0x008f9dc8` SkillApp 2, `0x008f9dd8` FightTeam 3, `0x008f9e60` Npc 1, `0x008f9ed8` MissionEx 8, `0x008f9f18` ItemSubData 23, `0x008fa040` Core 127, `0x008fbce8` UI 111) = **275 raw slots / 270 unique names** (5 duplicates: `AddLocalNews` x2, `AddLocalCountNews` x2 in Core; `Include`, `EnableConsole`, `Say2SomeOne` in Core & UI).
   - Rust (`crates/jx2-script/src/{vm.rs,runtime.rs}`) registers **67** non-stdlib globals, of which **3** (`Set3D`, `SwitchPrivateMsgMode`, `ShowTopScore`) do NOT exist in `0x008fbce8` (`Set3D`/`SwitchPrivateMsgMode` have **0 hits** in `z_unpacked.exe`; `ShowTopScore` is a Lua function in `topscore.lua`). True legacy match: **`49/111`** UI (`48` permanent + transient `Include`), **`16/125`** unique Core (`17/127` raw), **`0/37`** other 5 tables -> **`64/270` unique legacy matched (`206` missing)**.
   - Scanning all `2,112` `script.pak` scripts + all `10` `z_unpacked.exe` client entry `.lua` paths and their transitive `Include`/`Import` closure (`14` files: `10` present, `4` server-only/missing: `gmscript.lua`, `common_event.lua`, `meridian_exp_exchg_zhenqi.lua`, `pet_book.lua`) + `45` `ui.pak`/`update_c.pak` `Script=` lines shows only **70/270** legacy bindings are called anywhere in shipped PAKs and only **52** in the live client transitive closure: **37 already registered** + **15 missing client-reachable `KLuaScript` bindings** (`CL_GetWorldPos`, `Chat`, `UpdateWindow`, `ReloadUI`, `SendScript2VM`, `IsSubSystemOpen`, `IsSpecialSystemOpen`, `nothing`, `no`, `GetTask`, `GetPopur`, `AskClientForNumber`, `ReadBook`, `ReadBookApp`, `ExchangePopurPoint`; `nothing`/`no` share handler `0x0057fbc0`), plus `unpack` (Lua 4.0 stdlib global missing from `compat.rs`) and `5` `script.pak` bindings (`GetWorldPos`, `GetBit`, `GetByte`, `SetBit`, `SetByte`). Remaining ~190+ server-only/MissionEx/FightTeam/Trigger bindings have `0` client callers.
2. **Claim 2 corrected (`13` core globals, not `14`):** `register_kluascript_globals` has `13` unwired no-ops (`TabFile_*` x5, `IniFile_*` x3, `Say`, `Talk`, `GetPos`, `PlaySFX`, `AddLocalNews`); the 14th (`OpenUi`) IS wired via `outbox`. `register_script_auto_compat` has `9` unwired no-ops (`GetRecentPlayerName`, `GetCurrentChannelName`, `SetEmote`, `ShowWindow`, `SetChatFontSize`, `SetChannelTextColor`, `SetMeTextColor`, `SetFriendTextColor`, `SetStrangerTextColor`); `ShowTopScore` IS wired. Confirmed `0` production callers for `bind_vfs`/`unbind_vfs`, `set_player_pos`, `set_recent_player_name`, `set_current_channel_name`, `world_state`/`ui_state`, `load_vfs_script`, `register_tab_file_bytes`, `register_ini_file_bytes`, and `ShortcutRegistry::banned_channels()`.
3. **Claim 3 Confirmed (with load-time nuance):** `%upvalue` mutable-ref bug + newline reset (`compat.rs:212-217, 254-264`), missing Lua 4.0 stdlib globals (`:7-155`), `tag()` type string (`:145-153`), and `gettable`/`index` & `settable`/`newindex` overwrite (`:94-98, 124-137`). Corpus: `%upvalue` in `13` PAK scripts (client closure: `book_function.lua`, `system_switch_config.lua`, `uimanage.lua`, `ktabfile.lua`); `str*` in `15` files; `math*` in `8` files; `date()` in `3` files; `gmscript.lua` absent from 2021 shipped PAKs. `lua_parity_tests.rs:249-279` only chunk-loads `ktabfile.lua`/`globalfunctions.lua` without executing functions.
4. **Claims 4–6 Confirmed (with overlaps & non-legacy counter-evidence):**
   - `OpenTarget`: 5 unowned (`Chat`, `Stall`, `Trade`, `Storage`, `GmConsole`) + `"equipshop"` (`TASK-15-25`/`TASK-16-07`). `SwitchTarget`: 4 unowned (`ShowPlayerMana`, `ShowPlayerNumber`, `SwitchAssist`, `Combat`) + `Pk` (`TASK-18-09`); 11-entry `Switch` table at `0x008fbcb8..0x008fbce4`; `0/14` modules implement `handle_switch_target`; `host.rs:9585` drops `mode: Option<i32>`.
   - `ScriptHostCommand` stubs confirmed; `Set3D` and `SwitchPrivateMsgMode` have `0` hits in `z_unpacked.exe`; `WeaponEffectActive` owned by `TASK-15-38`; `PrintScreen` encoding/`cap_path` owned by `R-18B`; `SayEmote` (`host/bounty.rs:271-303`) ignores `ui_state().emotes`.
   - `key_event_to_shortcut` 3-layer gap confirmed against `0x008fc080` VK table (`0x2C`, `0x6E`, `0x70..0x87`, `0xDB..0xDE`) and `7` `autoexec.lua` mouse bindings.
5. **Output tasks:** `TASK-18-11` (`FEAT-18`), `TASK-18-12` (`FEAT-18`). Evidence: [`lua-4-runtime-shortcuts-and-script-host-commands.md`](lua-4-runtime-shortcuts-and-script-host-commands.md).

---

## Addendum (2026-12-16) — R-18A Startup, Auth Security, Cipher & Network Resilience Validation (U-GAP-8 100% Closed)

See [`docs/evidence/startup-auth-cipher-and-network-resilience.md`](startup-auth-cipher-and-network-resilience.md) for full binary/PAK/source anchors.

1. **Claim 1 Partially Confirmed:** `KUiLogo`, `KUiPlayVideo`, and `KUiLoading` are absent in `crates/` (`0` hits); refinement: legacy PAK mode boots to `KUiSelServer` (`0x2a89_b2eb`) + `KUiLoginBackGround` (`0x46ef_3b3b`), not `KUiLogin` (`host.rs:3013-3014`). Legacy `z_unpacked.exe` has `KUiLogo` (`\ui\第三版\logo.ini` `0x10858ae1`), `KUiLoading` (`\ui\第三版\载入中.ini` `0xf1a61d4b`), `KUiInit` (`\ui\第三版\开始.ini`), and `KUiPlayVideo` (`KLVideo.dll` at `0x74b6b3`). Counter-evidence: `KLVideo.dll`, `video\`, `\video\logo.avi` (`0x70627e4c`), and `\video\open.avi` (`0xf771d607`) have `0` hits in the 2021 shipped client & PAKs, so legacy 2021 skips video playback automatically.
2. **Claim 2 Partially Confirmed (2FA/AntiPlug Confirmed; SRD Refuted as 2FA; `U-GAP-8` Auth/Cipher Wire Contracts Resolved):**
   - Bishop 2FA (`KUiInputDynamicPassword`, `\ui\第三版\动态密码.ini` `0xedfa442b`): triggered by **`S2C 0x8a`** (`0x622e26 -> 0x639ca0`, exact `10` B: `[0]=0x8a`, `[1]=show_last_error`, `[2]=try_times_left`, `[7..10]=series` copied up to 8 B); `Confirm` (`0x639400..0x639457`) sends **`C2S 0x5e`** (`33` B `0x21`: `[0x5e, sprintf("%s%s", series, input)[0..32]]`); `ReSend` (`0x6394a0..0x6394b4`) sends **`C2S 0x5d`** (`1` B `[0x5d]`); `Cancel` (`0x639768..0x6397a2`) returns to Login.
   - SRD refuted as 2FA: `SRD\ogsldr.dll` (`0x658302`, `CreateLseClient`, `LocalResourceCheck`, `CRCcode`) is Kingsoft's anti-cheat/local-resource CRC checker (NOT 2FA) and is absent from the 2021 client; hiding `*_SRD` widgets in `login.rs:1035-1049` is correct.
   - AntiPlug (`KUiAntiPlug`, `\ui\第三版\f反外挂.ini` `0x5a8f1093`): `8` radio choices (`Select1..Select8`) + confirm (`0x70b2f0 -> OperationRequest2(0x22, idx+1, 0)`). **`C2S 0x49`** (`0x0050bba0..0x0050bbf6`) is an `8`-byte `VariableU16AtOffset1` packet: `[0]=0x49`, `[1..3]=7u16 LE` (`wLength=7`), `[3]=1-byte align pad`, `[4..8]=u32 LE ((param0 << 20) + (answer_1_to_8 << 16) + param2)` with `answer in 1..=8`.
3. **Claim 3 Refuted as Legacy Parity Defect:** `rainbow.dll` itself rejects `Mode != 0` across all 3 handshake paths (`CSocketClient::WaitForCipher` `0x100035bc` -> `"Server send cliper mode error!"`; `KG_SocketConnector::ConnectSecurity` `ACCOUNT_BEGIN` `0x1000b178` -> `"pACCOUNT_BEGIN->Mode == 0"`; `EASYCRYPT_ACCOUNT_BEGIN` `0x1000b358` -> `"pEASYCRYPT_ACCOUNT_BEGIN->Mode == 0"`). Rust `handshake.rs:126-132,167-173` rejection is 100% legacy-faithful; no code change required.
4. **Claim 4 Confirmed (plus `Drop` refcount bug):** Heartbeat `TimedOut` (`session.rs:385-389`) breaks without signalling `shutdown_tx` or `SessionState::Closed`; `Drop for NetworkSession` (`session.rs:462-468`) checks `Arc::strong_count(&self.state) <= 2` while live reader/writer tasks hold refcount `3..4`, leaking tasks even on drop (`NetworkSession` currently has `0` production callers outside `jx2-net` tests).
5. **Claim 5 Partially Confirmed:** No Bishop heartbeat (`BishopSession`) and no pong/idle timeout detection on `GameServerTransport` (sends `SyncTime` `0x20` every 3s at `host.rs:11861-11880`; `on_game_transport_disconnected` `host.rs:3322-3335` only resets world + logs chat). Legacy `z_unpacked.exe` (`KLogin` / `KUiConnectInfo`) also has no auto-reconnect/backoff loop — it shows a disconnect modal and returns to Login.
6. **Claim 6 Partially Confirmed:** `enable_identify_only` is hardcoded at `bishop_session.rs:570` and `game_transport.rs:256`, but legacy `rainbow.dll:0x100037ee` also hardcodes `IdentifyMode = 1` (`0x1000a779`: client-to-server `IdentifyCode` generator `0x10009280`, `verify = NULL`) on `CSocketClient::WaitForCipher`; exact 2021 repack parity.
7. **Claim 7 Confirmed:** `install_root.rs:236-273, 496-497, 584` (`RealmEntry.addr: SocketAddr`), `BishopSession`, and `NetworkSession::connect` reject DNS hostnames (`0` `ToSocketAddrs` uses in `crates/`); legacy `rainbow.dll` imports `WS2_32.dll` ordinal 52 (`gethostbyname`, `6` xrefs `0x100087a4..0x10015ee8`) alongside ordinal 11 (`inet_addr`).
8. **`U-GAP-8` is 100% CLOSED across `R-17` (Lua slice) + `R-18A` (Auth/Cipher slice).**
9. **Output tasks:** `TASK-04-07-01`, `TASK-04-07-02` (`FEAT-04`), `TASK-15-48-01..04` (`FEAT-15`). Evidence: [`startup-auth-cipher-and-network-resilience.md`](startup-auth-cipher-and-network-resilience.md).

---

## Addendum (2026-12-16) — R-18B VFS, Config Persistence, IME & Packaging Validation

See [`docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md`](vfs-precedence-config-persistence-ime-and-packaging.md) for full binary/INI/source anchors.

1. **Claim 1 Confirmed (`DiskFirst` default):** Legacy `Shiina.dll` `g_OpenFile` (`0x100c3f3f..0x100c3f77`) reads `g_nFindFileMode` (`ds:0x101fbcdc`, default `0`) -> order `[1 (Disk), 2 (Pak)]` (`DiskFirst`); `z_unpacked.exe` never calls `g_SetFindFileMode`. Rust `crates/jx2-screens/src/main.rs:494` (`load_world_bootstrap`) hardcodes `FindFileMode::PakFirst`, overriding `VfsConfig::default()` and blocking loose-file overrides (`crates/jx2-world/src/visual_resources.rs:338`).
2. **Claim 2 Confirmed:** `host.rs:2215-2242` (`LEGACY_CLIENT_PAKS`, 9 PAKs) and `sprites.rs:64-73` (`PakSpriteSource::PAK_NAMES`, 8 PAKs in a conflicting order) ignore `EopiVip.ini` (`update_c2.pak`, `UpdateP_c.pak`) and `package.ini` (`thuong1..3.pak`, `eopi.pak`), despite `InstallRoot::package_ini()` and private `vfs.rs:424-459` `parse_package_ini_content()` already existing.
3. **Claim 3 Confirmed:** `vfs.rs:326-343` (`read_file_by_hash`/`contains_hash`) scan `&self.packages` only, ignoring `root_dir`/`find_mode` across 18+ production callers.
4. **Claim 4 Confirmed:** `vfs.rs:371-385` uses `entry.file_name().into_string()` (returns `Err` on raw GBK bytes on Unix); `settings/npcres/` ships 6 non-ASCII files.
5. **Claim 5 Partially Confirmed:** `[ScriptAuto]` is persisted to `UserData/shortcuts.ini` (audio to `UserData/audio.ini`), not per-role `UserData/<role_dir>/UiConfig.ini`; `host.rs:3736` passes empty `ShortcutProfile::new()`. Real 2021 `UserData/uiCommon.ini` persists `[Login]` (`LastSelRegion0..6`, `LastSelServer0..6`, `LastSelName0..6`, `SelServerRegion`, `LastGameServer`) and `[Options]` (`option_00..option_10`), and real per-role `UiConfig.ini` persists `[Main]` (`Scheme`), `[Player]` (`ShowLife`/`ShowName`/`PK`/`RightSkillId`/`RightSkillLevel`/`LeftSkillId`/`LeftSkillLevel`), `[QuickBar]` (`CurLine`/`bar1..bar3`), `[ScriptAuto]`, `[ShortSkill]`, `[AutoMove]`, `[IbLastPay]`, `[UIMaster]`. **Counter-evidence:** legacy `UiConfig.ini` does NOT persist arbitrary window positions or chat filters; per-role `UiConfig.ini` + `uiCommon.ini` are the real legacy persistence targets.
6. **Claim 6 Confirmed:** Live smoking gun in `Client-2021-Offline-Original\config.ini` (`[server]`, `[timeambient]`, `[dumper]`, `[login]` already lowercased/scrambled); unknown `[Client]` keys dropped by `if sec_name.eq_ignore_ascii_case("client") { continue; }`.
7. **Claim 7 Partially Confirmed (Codebase Confirmed; Non-Legacy Config Key):** `AppConfig.vsync` has 0 parse/serialize/read sites, `main.rs:228` passes `RenderConfig::default()` (`RenderConfig::from_ini_bytes` has 0 production callers), and `select_present_mode` ignores `vsync`. Legacy counter-evidence: `z_unpacked.exe`, `represent3.dll`, and legacy `config.ini` have 0 `VSync` references (`VSync` is a modern Rust setting).
8. **Claim 8 Confirmed:** `AppConfig.cap_path` has 0 readers; `host/arena.rs:412-416` only increments `print_screen_requests`; surface lacks `COPY_SRC`. Legacy `PrintScreen` (`0x641fa0 -> 0x714580(1, 80)`) creates `CapPath` (default `screenshot\`), formats `%Y-%m-%d_%H-%M-%S` (`0x71455d`), and writes `.jpg` (quality 80; `.bmp` if type 0).
9. **Claim 9 Refuted as Legacy Client Parity Defect:** Codebase 0 hits confirmed; HOWEVER shipped `\settings\game_setting.ini` (`settings_c.pak`/`shiina.pak`, 141 B) contains ONLY `[ServerConfig]` static C++ server pool limits (`MaxSubWorldCount=400`, `MaxPlayerCount=1800`, `MaxNpcCount=60000`, `MaxItemCount=300000`, `MaxObjCount=20000`, `MaxMissileCount=50000`) and has 0 code xrefs in `z_unpacked.exe` (`0x00860456`). Rust uses dynamic `SlotMap`/`HashMap`. No task needed.
10. **Claim 10 Partially Confirmed (Refuted as phrased — Plumbing Exists, Activation Missing):** `WindowEvent::Ime(Commit/Preedit)` is already wired end-to-end (`jx2-app/src/input.rs:327` -> `host.rs:4157` -> `EditInteraction` + `draw_list.rs:498`). HOWEVER IME is dead at runtime because `window.set_ime_allowed(true)` has 0 calls anywhere in `crates/` (`winit 0.30` disables IME by default), plus `set_ime_cursor_area`, `set_ime_purpose`, and `Ime::Disabled` preedit clearing (`input.rs:338`) are missing.
11. **Claim 11 Confirmed:** `package_release` stages only flat `dist/<target>/{jx2-client[.exe], README.txt, SHA256SUMS.txt}`; `.app`/`Info.plist` and `.desktop`/AppDir were intentionally deferred in FEAT-19.
12. **Output tasks:** `TASK-01-05-01`, `TASK-01-05-02`, `TASK-01-05-03` (`FEAT-01`), `TASK-03-04-01`..`TASK-03-04-05` (`FEAT-03`), `TASK-02-04-01`..`TASK-02-04-03` (`FEAT-02`), `TASK-19-08` (`FEAT-19`). Evidence: [`vfs-precedence-config-persistence-ime-and-packaging.md`](vfs-precedence-config-persistence-ime-and-packaging.md).
