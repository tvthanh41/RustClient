# FEAT-15 Task Index — UI Screens

| Total | Completed | In Progress | Planned |
| ---: | ---: | ---: | ---: |
| 178 | 170 | 0 | 8 |

| Task | Title | Status | Depends on |
| --- | --- | --- | --- |
| [TASK-15-01](Task-15-01.md) | Assemble the headless screen host and startup fixture | [x] Completed | — |
| [TASK-15-02](Task-15-02.md) | Wire the screen host into the winit and wgpu window loop | [x] Completed | [TASK-15-01](Task-15-01.md) |
| [TASK-15-03](Task-15-03.md) | Open the system menu through the existing Esc dispatcher | [x] Completed | [TASK-15-02](Task-15-02.md) |
| [TASK-15-04](Task-15-04.md) | Route F3 and F4 to the item controller | [x] Completed | [TASK-15-03](Task-15-03.md) |
| [TASK-15-05](Task-15-05.md) | Render the F5 learned-skill panel and page-zero QuickBar HUD | [x] Completed | [TASK-15-04](Task-15-04.md) |
| [TASK-15-06](Task-15-06.md) | Bind F5-to-QuickBar drag-drop and Escape arbitration | [x] Completed | [TASK-15-05](Task-15-05.md) |
| [TASK-15-07](Task-15-07.md) | Show world positions in the minimap | [x] Completed | [TASK-15-06](Task-15-06.md) |
| [TASK-15-08](Task-15-08.md) | Connect the TAB map to same-map auto-move | [x] Completed | [TASK-15-07](Task-15-07.md) |
| [TASK-15-09](Task-15-09.md) | Fix password edit state and add the async Bishop auth session | [x] Completed | [TASK-15-08](Task-15-08.md) |
| [TASK-15-10](Task-15-10.md) | Build the realm selection and sign-in screen in ScreenHost | [x] Completed | [TASK-15-09](Task-15-09.md) |
| [TASK-15-11](Task-15-11.md) | Add Bishop role selection and EnterGame flow | [x] Completed | [TASK-15-10](Task-15-10.md) |
| [TASK-15-11-01](Task-15-11-01.md) | Fit every decodable role row inside the role-select panel | [x] Completed | [TASK-15-11](Task-15-11.md) |
| [TASK-15-11-02](Task-15-11-02.md) | Return to sign-in when the Bishop link is lost on role select | [x] Completed | [TASK-15-11-01](Task-15-11-01.md) |
| [TASK-15-11-03](Task-15-11-03.md) | Keep sign-in locked while the role list is loading | [x] Completed | [TASK-15-11-02](Task-15-11-02.md) |
| [TASK-15-12-01](Task-15-12-01.md) | Implement 2021 GameServer async transport (`GameServerTransport`) | [x] Completed | [TASK-15-11](Task-15-11.md) |
| [TASK-15-12-02](Task-15-12-02.md) | Wire GameServer world handoff, packet pump, and `main.rs` bootstrap | [x] Completed | [TASK-15-12-01](Task-15-12-01.md), [TASK-15-11-03](Task-15-11-03.md) |
| [TASK-15-13](Task-15-13.md) | Create a role through the verified Bishop request | [x] Completed | [TASK-15-12-02](Task-15-12-02.md) |
| [TASK-15-14-01](Task-15-14-01.md) | Add `SettingsSink`, `LiveSettingsSink`, and `OptionsScreen` model | [x] Completed | [TASK-15-13](Task-15-13.md) |
| [TASK-15-14-02](Task-15-14-02.md) | Wire system menu Options/Exit into `ScreenHost` and `main.rs` | [x] Completed | [TASK-15-14-01](Task-15-14-01.md) |
| [TASK-15-15](Task-15-15.md) | Establish the F11 quest log contract *(RE)* | [x] Completed | — |
| [TASK-15-15-01](Task-15-15-01.md) | Decode task-value and GTask-state packets and fix S2C 0x50 framing | [x] Completed | [TASK-15-15](Task-15-15.md) |
| [TASK-15-15-02](Task-15-15-02.md) | Store quest state in `jx2-quest` and expose `GameSession::quest_log_view` | [x] Completed | [TASK-15-15-01](Task-15-15-01.md) |
| [TASK-15-15-03](Task-15-15-03.md) | Open the read-only F11 quest log from the live quest projection | [x] Completed | [TASK-15-15-02](Task-15-15-02.md) |
| [TASK-15-16](Task-15-16.md) | Establish the chat panel contract *(RE)* | [x] Completed | — |
| [TASK-15-16-01](Task-15-16-01.md) | Add chat protocol opcodes, framing fixes, and wire codecs | [x] Completed | [TASK-15-16](Task-15-16.md) |
| [TASK-15-16-02](Task-15-16-02.md) | Create `jx2-social` ChatStore and wire GameSession chat receive/send | [x] Completed | [TASK-15-16-01](Task-15-16-01.md) |
| [TASK-15-16-03](Task-15-16-03.md) | Propagate `ImePreedit` through `jx2-ui` and guard edit Enter/Escape | [x] Completed | [TASK-15-16](Task-15-16.md) |
| [TASK-15-16-04](Task-15-16-04.md) | Add multichannel chat panel and Enter/IME/retry arbitration in `ScreenHost` | [x] Completed | [TASK-15-16-02](Task-15-16-02.md), [TASK-15-16-03](Task-15-16-03.md) |
| [TASK-15-17](Task-15-17.md) | Establish the party and guild screen contracts *(RE)* | [x] Completed | — |
| [TASK-15-17-01](Task-15-17-01.md) | Repair Party `C2S 0x2a`/`S2C 0x39` codecs, `sub 2` authority, and rich roster | [x] Completed | [TASK-15-17](Task-15-17.md) |
| [TASK-15-17-02](Task-15-17-02.md) | Add `PartySocialState` and `GameSession` party view and emitter seam | [x] Completed | [TASK-15-17-01](Task-15-17-01.md) |
| [TASK-15-17-03](Task-15-17-03.md) | Wire `KUiTeamManage` Party screen and `P` hotkey in `ScreenHost` | [x] Completed | [TASK-15-17-02](Task-15-17-02.md) |
| [TASK-15-17-04](Task-15-17-04.md) | Rename `S2C 0x48`, raise `S2C 0x62` framing cap, and add Guild codecs | [x] Completed | [TASK-15-17](Task-15-17.md) |
| [TASK-15-17-05](Task-15-17-05.md) | Store Guild identity on `WorldEntity`, add `GuildStore`, and wire `GameSession` | [x] Completed | [TASK-15-17-04](Task-15-17-04.md), [TASK-15-17-02](Task-15-17-02.md) |
| [TASK-15-17-06](Task-15-17-06.md) | Add Guild overview screen and unsupported-action gating in `ScreenHost` | [x] Completed | [TASK-15-17-05](Task-15-17-05.md), [TASK-15-17-03](Task-15-17-03.md) |
| [TASK-15-18](Task-15-18.md) | Establish the trade and stall screen contracts *(RE)* | [x] Completed | — |
| [TASK-15-18-01](Task-15-18-01.md) | Retire `MoneyCandidate` (`U-6`), fix Trade/Stall opcodes and framing, and add wire codecs | [x] Completed | [TASK-15-18](Task-15-18.md) |
| [TASK-15-18-02](Task-15-18-02.md) | Add Trade/Stall inventory rooms, Silver ledger, and `GameSession` Trade state machine | [x] Completed | [TASK-15-18-01](Task-15-18-01.md) |
| [TASK-15-18-03](Task-15-18-03.md) | Wire `KUiTrade` screen, invite prompt, and 6s confirm gate in `ScreenHost` | [x] Completed | [TASK-15-18-02](Task-15-18-02.md) |
| [TASK-15-18-04](Task-15-18-04.md) | Add Seller/Buyer Stall domain state, banner sync, and `GameSession` Stall seam | [x] Completed | [TASK-15-18-02](Task-15-18-02.md) |
| [TASK-15-18-05](Task-15-18-05.md) | Wire `KUiStallManage`, `KUiStall`, price modal, and bag/inspect triggers in `ScreenHost` | [x] Completed | [TASK-15-18-03](Task-15-18-03.md), [TASK-15-18-04](Task-15-18-04.md) |
| [TASK-15-19](Task-15-19.md) | Establish the storage and merchant screen contracts *(RE)* | [x] Completed | — |
| [TASK-15-19-01](Task-15-19-01.md) | Fix `S2C 0x43`/`C2S 0x27` and add Storage/Merchant wire codecs | [x] Completed | [TASK-15-19](Task-15-19.md) |
| [TASK-15-19-02](Task-15-19-02.md) | Add Storage domain state (`ROOM_STORAGE`), silver transfer, and `GameSession` Storage seam | [x] Completed | [TASK-15-19-01](Task-15-19-01.md) |
| [TASK-15-19-03](Task-15-19-03.md) | Wire `KUiStoreBox` screen, silver transfer, and password/lock modals in `ScreenHost` | [x] Completed | [TASK-15-19-02](Task-15-19-02.md) |
| [TASK-15-19-04](Task-15-19-04.md) | Add `buysell.txt`/`goods.txt` catalog loader and `GameSession` Merchant shop seam | [x] Completed | [TASK-15-19-01](Task-15-19-01.md) |
| [TASK-15-19-05](Task-15-19-05.md) | Wire `KUiShop` screen, confirm buy/sell/repair modals, and `ScreenHost` wiring | [x] Completed | [TASK-15-19-04](Task-15-19-04.md) |
| [TASK-15-20](Task-15-20.md) | Map legacy screen reachability and layout coverage *(RE)* | [x] Completed | — |
| [TASK-15-21](Task-15-21.md) | Resolve F3 equip eligibility and stat-point contracts *(RE)* | [x] Completed | [TASK-15-04](Task-15-04.md) |
| [TASK-15-21-01](Task-15-21-01.md) | Parse `ItemTemplate` equip columns and implement `evaluate_equip_requirements` in `jx2-item` | [x] Completed | [TASK-15-21](Task-15-21.md) |
| [TASK-15-21-02](Task-15-21-02.md) | Decode `S2C 0x34` stat/equip tags and expose `WorldState` equip and stat-allocation projections | [x] Completed | [TASK-15-21](Task-15-21.md) |
| [TASK-15-21-03](Task-15-21-03.md) | Wire live `EquipRequirements` evaluation into `GameSession`, `ItemScreenController`, and `ScreenHost` | [x] Completed | [TASK-15-21-01](Task-15-21-01.md), [TASK-15-21-02](Task-15-21-02.md) |
| [TASK-15-21-04](Task-15-21-04.md) | Fix `C2sPlayerAddProperty` guard and add `GameSession` `C2S 0x28` / `C2S 0x26/0x0e` stat dispatch | [x] Completed | [TASK-15-21-02](Task-15-21-02.md), [TASK-15-21-03](Task-15-21-03.md) |
| [TASK-15-21-05](Task-15-21-05.md) | Add F3 two-phase `StatAllocationDraft` UI and wire Confirm/Cancel in `ScreenHost` | [x] Completed | [TASK-15-21-03](Task-15-21-03.md), [TASK-15-21-04](Task-15-21-04.md) |
| [TASK-15-22](Task-15-22.md) | Resolve F4 bag actions and F5 skill-spending contracts *(RE)* | [x] Completed | [TASK-15-06](Task-15-06.md) |
| [TASK-15-22-01](Task-15-22-01.md) | Show F5 skill names and learning descriptions | [x] Completed | [TASK-15-22](Task-15-22.md) |
| [TASK-15-22-02](Task-15-22-02.md) | Load F5 branch membership from the selected route | [x] Completed | [TASK-15-22-01](Task-15-22-01.md) |
| [TASK-15-22-03](Task-15-22-03.md) | Show server-reported F4 protection status | [x] Completed | [TASK-15-22-02](Task-15-22-02.md) |
| [TASK-15-22-04](Task-15-22-04.md) | Sort F4 inventory through confirmed item moves | [x] Completed | [TASK-15-22-03](Task-15-22-03.md) |
| [TASK-15-22-05](Task-15-22-05.md) | Wire confirmed F4 lock and unlock controls | [x] Completed | [TASK-15-22-04](Task-15-22-04.md) |
| [TASK-15-22-06](Task-15-22-06.md) | Wire a verified F4 consumable-use action | [x] Completed | [TASK-15-22-05](Task-15-22-05.md) |
| [TASK-15-20-01](Task-15-20-01.md) | Report package membership and lookup priority by hash | [x] Completed | [TASK-15-20](Task-15-20.md) |
| [TASK-15-20-02](Task-15-20-02.md) | Open the regional map from the minimap HUD | [x] Completed | [TASK-15-20](Task-15-20.md), [TASK-15-08](Task-15-08.md) |
| [TASK-15-20-03](Task-15-20-03.md) | Show a read-only party roster in the world HUD | [x] Completed | [TASK-15-20](Task-15-20.md), [TASK-15-20-02](Task-15-20-02.md), [TASK-15-17-03](Task-15-17-03.md) |
| [TASK-15-23-01](Task-15-23-01.md) | Add opaque panel backdrops to storage, shop, login, item, and menu screens | [x] Completed | — |
| [TASK-15-23-02](Task-15-23-02.md) | Resolve 800x600 HUD, chat, and panel layout collisions | [x] Completed | [TASK-15-23-01](Task-15-23-01.md) |
| [TASK-15-23-03](Task-15-23-03.md) | Load client font.pak in jx2-screens runtime with startup_fonts fallback | [x] Completed | — |
| [TASK-15-24](Task-15-24.md) | Audit legacy ui.pak widget bindings and sprite assets for all 13 screen groups *(RE)* | [x] Completed | [TASK-15-20](Task-15-20.md) |
| [TASK-15-24-01](Task-15-24-01.md) | Wire archive-backed UI layouts and images into ScreenHost | [x] Completed | [TASK-15-24](Task-15-24.md), [TASK-15-23-03](Task-15-23-03.md) |
| [TASK-15-24-02](Task-15-24-02.md) | Skin Login, Role Select, Create Role, System Menu, and Options with legacy ui.pak layouts | [x] Completed | [TASK-15-24-01](Task-15-24-01.md) |
| [TASK-15-24-03](Task-15-24-03.md) | Skin F3 Equipment, F4 Inventory, F5 Skills, and QuickBar with legacy ui.pak layouts and .spr icons | [x] Completed | [TASK-15-24-01](Task-15-24-01.md) |
| [TASK-15-24-04](Task-15-24-04.md) | Skin Minimap, Regional/World Map, and F11 Quest Log with legacy ui.pak layouts | [x] Completed | [TASK-15-24-01](Task-15-24-01.md) |
| [TASK-15-24-05](Task-15-24-05.md) | Skin Multichannel Chat, Party HUD/Manage, and Guild panels with legacy ui.pak layouts | [x] Completed | [TASK-15-24-01](Task-15-24-01.md) |
| [TASK-15-24-06](Task-15-24-06.md) | Skin Trade, Stall, Storage, and Merchant Shop panels with legacy ui.pak layouts and item icons | [x] Completed | [TASK-15-24-01](Task-15-24-01.md), [TASK-15-24-03](Task-15-24-03.md) |
| [TASK-15-24-07](Task-15-24-07.md) | Update F4-Shop and F4-Storage seam assertions in pak_skin_atlas_tests for legacy economy panels | [x] Completed | [TASK-15-24-06](Task-15-24-06.md) |
| [TASK-15-24-08](Task-15-24-08.md) | Reparent 0xd869935d Storage children onto ImgMain and promote untyped text widgets | [x] Completed | [TASK-15-24-07](Task-15-24-07.md) |
| [TASK-15-24-09](Task-15-24-09.md) | Promote untyped text/disabled-button widgets on Trade, Stall, and Shop and clear Trade double frame | [x] Completed | [TASK-15-24-08](Task-15-24-08.md) |
| [TASK-15-24-10](Task-15-24-10.md) | Sync legacy economy modals on open and fix modal idle button frames and placeholder widgets | [x] Completed | [TASK-15-24-09](Task-15-24-09.md) |
| [TASK-15-24-11](Task-15-24-11.md) | Remove silent if-skips in economy_legacy_skin_tests and add legacy edit, F4-to-Trade, and F4-sort-confirm tests | [x] Completed | [TASK-15-24-10](Task-15-24-10.md) |
| [TASK-15-24-12](Task-15-24-12.md) | Preserve height overrides across reflow and check hidden ancestors in economy widget helpers | [x] Completed | [TASK-15-24-11](Task-15-24-11.md) |
| [TASK-15-24-13](Task-15-24-13.md) | Scope Shop ItemBox and legacy skin draw-list assertions to the owning screen/rect | [x] Completed | [TASK-15-24-11](Task-15-24-11.md) |
| [TASK-15-24-14](Task-15-24-14.md) | Assert Trade Invite decline packet in legacy F4 sort coexistence test | [x] Completed | [TASK-15-24-11](Task-15-24-11.md) |
| [TASK-15-24-15](Task-15-24-15.md) | Promote untyped TxtTitle to WndText in legacy F11 Quest Log | [x] Completed | [TASK-15-24-04](Task-15-24-04.md) |
| [TASK-15-24-16](Task-15-24-16.md) | Hide exact-case BtnFlag config section in legacy Minimap and Regional Map | [x] Completed | [TASK-15-24-15](Task-15-24-15.md) |
| [TASK-15-24-17](Task-15-24-17.md) | Promote ListIndex and ListIndex_List to interactive WndList in legacy F11 Quest Log | [x] Completed | [TASK-15-24-16](Task-15-24-16.md) |
| [TASK-15-24-18](Task-15-24-18.md) | Scope SCR-06 to SCR-08 sprite assertions to owning screen trees and test pan-arrow isolation | [x] Completed | [TASK-15-24-17](Task-15-24-17.md) |
| [TASK-15-24-19](Task-15-24-19.md) | Pin idle frame Up=0 on legacy Party Management action buttons | [x] Completed | [TASK-15-24-18](Task-15-24-18.md), [TASK-15-24-05](Task-15-24-05.md) |
| [TASK-15-24-20](Task-15-24-20.md) | Promote untyped Party and Guild headers to WndText and hide Guild placeholders | [x] Completed | [TASK-15-24-19](Task-15-24-19.md) |
| [TASK-15-24-21](Task-15-24-21.md) | Sync legacy Party HUD visibility live, gate non-leader loot radios, and check hidden ancestors | [x] Completed | [TASK-15-24-20](Task-15-24-20.md) |
| [TASK-15-24-22](Task-15-24-22.md) | Fix Guild cross-tree WidgetId assertion and add legacy Chat, Party, and Guild interaction tests | [x] Completed | [TASK-15-24-21](Task-15-24-21.md) |
| [TASK-15-24-23](Task-15-24-23.md) | Polish legacy Chat BtnPinDao and BtnBattleGround chrome and Guild active tab sprite frame | [x] Completed | [TASK-15-24-22](Task-15-24-22.md) |
| [TASK-15-24-24](Task-15-24-24.md) | Fix vacuous Guild TextGXD/BtnUpdateTitleName assertions and sync Party HUD on public panel toggles | [x] Completed | [TASK-15-24-20](Task-15-24-20.md), [TASK-15-24-21](Task-15-24-21.md) |
| [TASK-15-12-03](Task-15-12-03.md) | Resolve client root from JX2_DATA_DIR parent and prefer EopiVip.ini in WorldBootstrap | [x] Completed | [TASK-15-12-02](Task-15-12-02.md) |
| [TASK-15-24-25](Task-15-24-25.md) | Return to Login screen and tear down world shell on ExitToSelGame | [x] Completed | [TASK-15-24-02](Task-15-24-02.md), [TASK-15-12-02](Task-15-12-02.md) |
| [TASK-15-24-26](Task-15-24-26.md) | Wire legacy KUiPlayerBar bottom HUD shortcuts for F3, F4, F5, F11, and System Menu | [x] Completed | [TASK-15-24-25](Task-15-24-25.md) |
| [TASK-15-24-27](Task-15-24-27.md) | Hide Party HUD when Trade, F5 Skills, F11 Quest Log, or World Map is open | [x] Completed | [TASK-15-24-26](Task-15-24-26.md) |
| [TASK-15-25](Task-15-25.md) | Spawn KUiIbMainButton (0xafbd6ec0) on world entry with CanOpenIbShop gating and fix Open("equipshop") routing | [x] Completed | [TASK-14-09-03](../FEAT-14/Task-14-09-03.md) |
| [TASK-15-26-01](Task-15-26-01.md) | Mount legacy KUiIbFrame (0x7049267f) with [MainHead] normalization and child-pad switching (Nav, Silver, OtherType, Result, Preview shell) | [x] Completed | [TASK-15-25](Task-15-25.md) |
| [TASK-15-26-02](Task-15-26-02.md) | Bind live IBShop PAK widgets, on_parity_s2c (S2C 0x74/0x71), VIP/balances, Cart & [IbLastPay] persistence, and remove synthetic overlay | [x] Completed | [TASK-15-26-01](Task-15-26-01.md) |
| [TASK-15-27-01](Task-15-27-01.md) | Fix KUiInteractiveBar 14-button layout, visibility (BntJiaoHu/BntJiaoHu8/BntJiaoHu9), BtnJXDailyGuide/BntStateChess bindings, and BntJiaoHu10 Help collision | [x] Completed | — |
| [TASK-15-27-02](Task-15-27-02.md) | Fix KUiInteractiveBar target-player dispatch (BntJiaoHu3 AddFriend, BntJiaoHu5 ViewEquip, BntJiaoHu6 Follow) | [x] Completed | [TASK-15-27-01](Task-15-27-01.md), [TASK-21-19-02](../FEAT-21/Task-21-19-02.md) |
| [TASK-15-27-03](Task-15-27-03.md) | Render live 18-frame Tinh Lực (ImgEnergyProcess) and recovery timer on KUiInteractiveBar | [x] Completed | [TASK-15-27-02](Task-15-27-02.md), [TASK-21-19-01](../FEAT-21/Task-21-19-01.md) |
| [TASK-15-28-01](Task-15-28-01.md) | Fix KUiRoleStatus Ico-Exp banked levels, ExpTxt percentage, BtnRank, and Ico-* bar markers | [x] Completed | [TASK-15-27-03](Task-15-27-03.md) |
| [TASK-15-28-02](Task-15-28-02.md) | Wire KUiRoleStatus VirtualWnd bar-text toggle and bar/buff hover tooltips | [x] Completed | [TASK-15-28-01](Task-15-28-01.md) |
| [TASK-15-29-01](Task-15-29-01.md) | Load and spawn PAK-backed KUiAntiEnthrallment, KUiEquipmentRepairAlert, and KUiCarryAlert HUDs on world entry | [x] Completed | [TASK-15-25](Task-15-25.md), [TASK-15-28-02](Task-15-28-02.md), [TASK-21-19-01](../FEAT-21/Task-21-19-01.md) |
| [TASK-15-29-02](Task-15-29-02.md) | Load and spawn PAK-backed KUiComposeProgress and KUiNoticeFuncZone HUDs on world entry | [x] Completed | [TASK-15-29-01](Task-15-29-01.md) |
| [TASK-15-30-01](Task-15-30-01.md) | Spawn PAK-backed KUiNewsMessage (0xffda_ff4f) and replace synthetic chat::draw_news_marquee | [x] Completed | [TASK-15-29-02](Task-15-29-02.md) |
| [TASK-15-30-02](Task-15-30-02.md) | Wire KUiRoleButton (0x9080_eb56) dynamic portrait swap on KUiPlayerBar[BtnRoleInfo] | [x] Completed | [TASK-15-30-01](Task-15-30-01.md) |
| [TASK-15-30-03](Task-15-30-03.md) | Spawn KUiSysMsgCentre (0x10a1_c4b0) floating system-notification icon queue | [x] Completed | [TASK-15-30-02](Task-15-30-02.md) |
| [TASK-15-31-01](Task-15-31-01.md) | Wire `DoScriptAction::OpenWindow` drain & migrate `bounty`/`help`/`alerts` off fabricated `OpenUiSync` IDs (`0x001a`, `1001..=1003`) (`Origin: R-03`) | [x] Completed | [TASK-16-07-02](../FEAT-16/Task-16-07-02.md), [TASK-16-07-03](../FEAT-16/Task-16-07-03.md) |
| [TASK-15-31-02](Task-15-31-02.md) | Enforce authoritative `OpenUiSync` (`0x00..=0x15`) bounds & migrate `battlefield`/`arena` off fabricated `0x0018..=0x0019` (`Origin: R-03`) | [x] Completed | [TASK-05-15-01](../FEAT-05/Task-05-15-01.md), [TASK-15-31-01](Task-15-31-01.md) |
| [TASK-15-32](Task-15-32.md) | Unify S2C 0x7c KUiCountDown on NpcDialogState (seconds unit, FirstBtn=1/BtnClose=0, silent timeout) (`Origin: R-03`) | [x] Completed | [TASK-15-31-02](Task-15-31-02.md) |
| [TASK-15-33-01](Task-15-33-01.md) | Close `KUiOptions` Stage-2 Integration Debt (`OptionsRuntimeToggles`, `BtnHelp`, Resolution Dropdown) (`Origin: R-04`) | [x] Completed | [TASK-15-31-02](Task-15-31-02.md) |
| [TASK-15-33-02](Task-15-33-02.md) | Wire `KUiSelServer` Realm Paging, `KUiLogin` Mini-Keyboard Clicks & `KUiSelPlayer`/`KUiNewPlayer` Stage-2 Debt (`Origin: R-04`) | [x] Completed | [TASK-15-33-01](Task-15-33-01.md) |
| [TASK-15-33-03](Task-15-33-03.md) | Wire `KUiConnectInfo` `AccountAction` (`0x0a`/`0x0b`) and `SCRIPT_CONNECT_INFO_*` Handlers (`Origin: R-04`) | [x] Completed | [TASK-15-33-02](Task-15-33-02.md) |
| [TASK-15-34-01](Task-15-34-01.md) | Fix `COUNTDOWN_DIALOG_HASH` Collision & Wire `KUiCountDown` (`0x9d31_33c1`) in `npc_dialog_panel.rs` and `host.rs` (`Origin: R-05A`) | [x] Completed | [TASK-10-15-02](../FEAT-10/Task-10-15-02.md), [TASK-10-15-03](../FEAT-10/Task-10-15-03.md), [TASK-15-32](Task-15-32.md) |
| [TASK-15-34-02](Task-15-34-02.md) | Replace Synthetic `alerts.rs` (`KUiFollowInfo*`) with Real Shipped PAK Layouts (`0x9910_4a54`, `0xd89b_d846`, `0xc772_07d1`) (`Origin: R-05A`) | [x] Completed | [TASK-15-29-01](Task-15-29-01.md), [TASK-15-34-01](Task-15-34-01.md) |
| [TASK-15-34-03](Task-15-34-03.md) | Replace Synthetic `help.rs` (`KUiHelper/2/Trusteeship/Cdkey`) with Real Shipped PAK Layouts (`0xba19_49a7`, `0xf8f5_17a8`, `0x97e4_70c1`, `0x7cb7_808d`) (`Origin: R-05A`) | [x] Completed | [TASK-15-33-01](Task-15-33-01.md), [TASK-15-34-02](Task-15-34-02.md) |
| [TASK-15-35-01](Task-15-35-01.md) | Replace synthetic overlay on `parade_item.rs` with real `0x6900_0935` `WndObjectBox` equip slots, icons & tooltips (`Origin: R-05A`) | [x] Completed | [TASK-10-17-02](../FEAT-10/Task-10-17-02.md), [TASK-15-27-02](Task-15-27-02.md) |
| [TASK-15-35-02](Task-15-35-02.md) | Replace synthetic overlay on `friends.rs` with native `0x701d_2957` `MemberList` `WndList` & `FriendScroll` `WndScrollBar` (`Origin: R-05A`) | [x] Completed | [TASK-15-27-02](Task-15-27-02.md) |
| [TASK-15-35-03](Task-15-35-03.md) | Replace synthetic overlay on `mail.rs`, compose `InBox`/`OutBox`/`MailList`/`Mail` sub-layouts & bind `WndEdit` compose fields (`Origin: R-05A`) | [x] Completed | [TASK-10-16](../FEAT-10/Task-10-16.md), [TASK-10-17-02](../FEAT-10/Task-10-17-02.md) |
| [TASK-15-36-01](Task-15-36-01.md) | Replace synthetic overlays on `crafting.rs` with real PAK widgets & fix `BaguaCompose` (`0x14f2_0c20`) (`Origin: R-05A`) | [x] Completed | [TASK-10-16](../FEAT-10/Task-10-16.md), [TASK-10-17-02](../FEAT-10/Task-10-17-02.md) |
| [TASK-15-36-02](Task-15-36-02.md) | Replace synthetic overlays on `enhance.rs` with real PAK widgets (`Origin: R-05A`) | [x] Completed | [TASK-10-16](../FEAT-10/Task-10-16.md), [TASK-10-17-02](../FEAT-10/Task-10-17-02.md) |
| [TASK-15-36-03](Task-15-36-03.md) | Replace synthetic overlays & fake action boxes on `collection.rs` with real PAK widgets (`Origin: R-05A`) | [x] Completed | [TASK-10-16](../FEAT-10/Task-10-16.md), [TASK-10-17-02](../FEAT-10/Task-10-17-02.md), [TASK-15-35-01](Task-15-35-01.md) |
| [TASK-15-36-04](Task-15-36-04.md) | Replace synthetic overlays on `left_pearl.rs` & wire `KUiLeftPearlBagFilter` (`0x17b7_46ac`) (`Origin: R-05A`) | [x] Completed | [TASK-10-16](../FEAT-10/Task-10-16.md), [TASK-10-17-02](../FEAT-10/Task-10-17-02.md), [TASK-15-36-03](Task-15-36-03.md) |
| [TASK-15-36-05](Task-15-36-05.md) | Replace synthetic overlays on `meridian.rs` (`0xe044_acb4` & F3 overlay bar) with real PAK widgets (`Origin: R-05A`) | [x] Completed | [TASK-10-16](../FEAT-10/Task-10-16.md), [TASK-10-17-02](../FEAT-10/Task-10-17-02.md), [TASK-15-36-04](Task-15-36-04.md) |
| [TASK-15-37-01](Task-15-37-01.md) | Replace Synthetic Overlays & Fallback Buttons on `arena.rs` (14 Present PAK Layouts & 4 Absent NVN Fallbacks) (`Origin: R-05A`) | [x] Completed | [TASK-10-16](../FEAT-10/Task-10-16.md), [TASK-15-31-02](Task-15-31-02.md) |
| [TASK-15-37-02](Task-15-37-02.md) | Replace Synthetic Overlays & Fallback Buttons on `battlefield.rs` (5 Present PAK Layouts) (`Origin: R-05A`) | [x] Completed | [TASK-10-16](../FEAT-10/Task-10-16.md), [TASK-15-31-02](Task-15-31-02.md) |
| [TASK-15-37-03](Task-15-37-03.md) | Replace Synthetic Overlays & Fallback Buttons on `bounty.rs` (4 Present PAK Layouts & 4 Absent Killer/Dice Fallbacks) (`Origin: R-05A`) | [x] Completed | [TASK-10-16](../FEAT-10/Task-10-16.md), [TASK-15-31-02](Task-15-31-02.md) |
| [TASK-15-38-01](Task-15-38-01.md) | Wire EnhanceUiState on_open_ui (13 IDs), Shipped PAK Layouts (0x09/0x0b/0x14) & Lua DoScript Routing (`Origin: R-07`) | [x] Completed | [TASK-05-15-01](../FEAT-05/Task-05-15-01.md), [TASK-15-31-01](Task-15-31-01.md), [TASK-15-31-02](Task-15-31-02.md), [TASK-15-36-02](Task-15-36-02.md), [TASK-16-07-02](../FEAT-16/Task-16-07-02.md), [TASK-16-07-03](../FEAT-16/Task-16-07-03.md) |
| [TASK-15-38-02](Task-15-38-02.md) | Typed EnhanceItem2, StuffEpurate & CommonEnhance/EquipEvolution (C2S 0x55/0x07) Packet Submission (`Origin: R-07`) | [x] Completed | [TASK-05-20-01](../FEAT-05/Task-05-20-01.md), [TASK-15-38-01](Task-15-38-01.md) |
| [TASK-15-38-03](Task-15-38-03.md) | Consume EnhanceCatalog, EquipFeedCatalog, ItemRuleTables & EquipRecycleTable Tooltips in EnhanceUiState (`Origin: R-07`) | [x] Completed | [TASK-14-13-01](../FEAT-14/Task-14-13-01.md), [TASK-14-13-02](../FEAT-14/Task-14-13-02.md), [TASK-15-38-02](Task-15-38-02.md) |
| [TASK-15-38-04](Task-15-38-04.md) | Wire WeaponEffectActive Legacy OperationRequest(0x37/0x39/0x3a) Toggle in BattlefieldUiState (STOP on U-1) (`Origin: R-07`) | [x] Completed | — |
| [TASK-15-39-01](Task-15-39-01.md) | Wire Crafting/Gather Reachability (`OpenUiSync 0x0c/0x0f/0x10`, `OPEN_TARGET_TABLE`, F5 `LiveSkillRecipeOpen`) & Prune Dead `LifeSkillIcon` (`Origin: R-08A`) | [x] Completed | [TASK-05-15-01](../FEAT-05/Task-05-15-01.md), [TASK-13-20-01](../FEAT-13/Task-13-20-01.md), [TASK-14-14](../FEAT-14/Task-14-14.md), [TASK-15-31-02](Task-15-31-02.md), [TASK-15-36-01](Task-15-36-01.md), [TASK-15-38-03](Task-15-38-03.md), [TASK-16-07-02](../FEAT-16/Task-16-07-02.md), [TASK-16-07-03](../FEAT-16/Task-16-07-03.md) |
| [TASK-15-39-02](Task-15-39-02.md) | Live `CraftCatalog` Consumers, PAK Widget Text/Occlusion Sync & `ScreenHost::set_compose_progress` (`Origin: R-08A`) | [x] Completed | [TASK-14-14](../FEAT-14/Task-14-14.md), [TASK-15-29-02](Task-15-29-02.md), [TASK-15-36-01](Task-15-36-01.md), [TASK-15-39-01](Task-15-39-01.md) |
| [TASK-15-39-03](Task-15-39-03.md) | Typed `C2sBaGuaSuit::Sub2` (`BaGuaComposeArgs`) & Legacy `NewGather` Lifecycle (`OperationRequest` `0x2a`/`0x18`/`0x07`) (`Origin: R-08A`) | [x] Completed | [TASK-14-14](../FEAT-14/Task-14-14.md), [TASK-15-27-01](Task-15-27-01.md), [TASK-15-36-01](Task-15-36-01.md), [TASK-15-39-02](Task-15-39-02.md) |
| [TASK-15-40-01](Task-15-40-01.md) | Replace `EquipShop` Synthetic Overlay with Native `\ui\第三版\黑店.ini` (`0x6d50_8f6f`) Bindings (`Origin: R-08B`) | [x] Completed | [TASK-15-34-01](Task-15-34-01.md) |
| [TASK-15-40-02](Task-15-40-02.md) | Implement `KUiOfflineTrade` (`OpenUiSync 0x0f`, `提交物品框_小.ini` `0xdd76_7221`) & `C2S 0x26` (`0x39`/`0x3a`) Wiring (`Origin: R-08B`) | [x] Completed | [TASK-05-15-01](../FEAT-05/Task-05-15-01.md), [TASK-15-31-02](Task-15-31-02.md), [TASK-15-39-03](Task-15-39-03.md), [TASK-15-40-01](Task-15-40-01.md) |
| [TASK-15-41-01](Task-15-41-01.md) | Wire Chat/Progression Routing & Implement `KUiMomentum` + `KUiFair`/`KUiFairHelp` (`Origin: R-11`) | [x] Completed | [TASK-11-10-03](../FEAT-11/Task-11-10-03.md), [TASK-15-36-05](Task-15-36-05.md) |
| [TASK-15-41-02](Task-15-41-02.md) | Implement PAK-Backed `KUiCharmFrame`/`Main`/`Rank` & `KUiPetBook`/`KUiPetCompose` (`Origin: R-11`) | [x] Completed | [TASK-14-16-04](../FEAT-14/Task-14-16-04.md), [TASK-15-41-01](Task-15-41-01.md) |
| [TASK-15-41-03](Task-15-41-03.md) | Bind `KUiMeridian`, `KUiLeftPearl*` & `KUiCollection*` to R-11 State/Actions and Remove Speculative `S2C 0x92`/`0x9b` Reads (`Origin: R-11`) | [x] Completed | [TASK-14-16-04](../FEAT-14/Task-14-16-04.md), [TASK-15-36-03](Task-15-36-03.md), [TASK-15-36-04](Task-15-36-04.md), [TASK-15-36-05](Task-15-36-05.md), [TASK-15-41-02](Task-15-41-02.md) |
| [TASK-15-42-01](Task-15-42-01.md) | Wire `FriendsUiState` (`S2C 0x3e`) & `MailUiState` (`S2C 0xa6`, `Open("MailBox")`, `KUiSysMsgCentre` Badge) onto `GameSession` (`Origin: R-12A`) | [x] Completed | [TASK-15-30-03](Task-15-30-03.md), [TASK-15-31-02](Task-15-31-02.md), [TASK-15-35-02](Task-15-35-02.md), [TASK-15-35-03](Task-15-35-03.md), [TASK-15-41-01](Task-15-41-01.md), [TASK-17-12-01](../FEAT-17/Task-17-12-01.md), [TASK-17-12-02](../FEAT-17/Task-17-12-02.md) |
| [TASK-15-42-02](Task-15-42-02.md) | Wire Remaining 6 Chat HUD Buttons, Hidden Dropdowns & PAK-Backed `KUiFaceSelector` (`0xd210_026c`), Gesture Popup (`0x5f81_df5e`) & Cancel-Interaction (`0xce71_3405`) (`Origin: R-12A`) | [x] Completed | [TASK-15-41-01](Task-15-41-01.md), [TASK-15-42-01](Task-15-42-01.md), [TASK-17-12-03](../FEAT-17/Task-17-12-03.md), [TASK-18-09](../FEAT-18/Task-18-09.md) |
| [TASK-15-43-01](Task-15-43-01.md) | Wire PAK-Backed Tong Sub-Screens, `WndEdit` Inputs & `UiTongTotem` (`tongtotem.txt` / `S2C 0x78`) (`Origin: R-12B`) | [x] Completed | [TASK-15-42-02](Task-15-42-02.md), [TASK-17-13-01](../FEAT-17/Task-17-13-01.md) |
| [TASK-15-43-02](Task-15-43-02.md) | Wire Party Wheel Scroll (`handle_party_scroll`) & Activate 11-Action `ExtendedPlayerSocialMenuState` (`Origin: R-12B`) | [x] Completed | [TASK-15-42-01](Task-15-42-01.md), [TASK-15-43-01](Task-15-43-01.md) |
| [TASK-15-43-03](Task-15-43-03.md) | Wire Master-Prentice Routing & `CDC 0x80` Refresh and Incoming `S2C 0x52` Interactive Prompt (`Origin: R-12B`) | [x] Completed | [TASK-15-43-02](Task-15-43-02.md), [TASK-17-14-02](../FEAT-17/Task-17-14-02.md), [TASK-17-14-03](../FEAT-17/Task-17-14-03.md) |
| [TASK-15-44-01](Task-15-44-01.md) | Wire F11 KUiTaskCan (Non-Overlapping Layout) & All 6 SCRIPT_QUEST_* Controls (`Origin: R-13`) | [x] Completed | [TASK-16-09-02](../FEAT-16/Task-16-09-02.md) |
| [TASK-15-44-02](Task-15-44-02.md) | Wire NPC Talk Portrait [NpcPic]/[ImgHead] on `提示.ini` (`0x6c932e86`) & `提示2.ini` (`0x9e4a9744`) (`Origin: R-13`) | [x] Completed | [TASK-15-44-01](Task-15-44-01.md), [TASK-16-07-01](../FEAT-16/Task-16-07-01.md), [TASK-16-09-02](../FEAT-16/Task-16-09-02.md) |
| [TASK-15-44-03](Task-15-44-03.md) | Route DiceWeave, Promote BountyUiState Setters & Wire C2S 0x6a/0x52/0x55/0x09 + MonthlyGoals/Activity Tables (`Origin: R-13`) | [x] Completed | [TASK-05-19-03](../FEAT-05/Task-05-19-03.md), [TASK-05-20-01](../FEAT-05/Task-05-20-01.md), [TASK-15-31-02](Task-15-31-02.md), [TASK-15-37-03](Task-15-37-03.md), [TASK-16-09-02](../FEAT-16/Task-16-09-02.md) |
| [TASK-15-44-04](Task-15-44-04.md) | Implement PAK-Backed KUiPopFrame (`0x3c63d8e0`) & KUiLargeMsg (`0x75dd6f86`) Table Consumers (`Origin: R-13`) | [x] Completed | [TASK-15-41-02](Task-15-41-02.md), [TASK-15-44-02](Task-15-44-02.md), [TASK-16-09-02](../FEAT-16/Task-16-09-02.md) |
| [TASK-15-45-01](Task-15-45-01.md) | Wire WorldSearchCatalog, All-118 map_links.ini Sections & WorldMapSearchState on KUiWorldmap (`Origin: R-14`) | [x] Completed | [TASK-12-07-01](../FEAT-12/Task-12-07-01.md) |
| [TASK-15-45-02](Task-15-45-02.md) | Render & Hit-Test MapTrafficEntry, Regional map_links Hotspots & KUiWorldmapButton Tooltips (`Origin: R-14`) | [x] Completed | [TASK-15-45-01](Task-15-45-01.md) |
| [TASK-15-45-03](Task-15-45-03.md) | Wire MinimapControlState, 8 Orphaned Map Scripts & PAK-Backed KUiInputPos (0xbbf575a6) (`Origin: R-14`) | [x] Completed | [TASK-15-45-02](Task-15-45-02.md) |
| [TASK-15-46-01](Task-15-46-01.md) | Upgrade `RolePreviewRenderer` (Weapons, Mount, Cosmetics, `[3DEffect]`, `ActionSelected`) & Live F3 Tab 0 Equipment Sync (`Origin: R-15B`) | [x] Completed | [TASK-07-11-02](../FEAT-07/Task-07-11-02.md), [TASK-07-11-03](../FEAT-07/Task-07-11-03.md), [TASK-07-11-04](../FEAT-07/Task-07-11-04.md) |
| [TASK-15-46-02](Task-15-46-02.md) | Migrate F3 Tab 0 to `KWndNpcView` (`set_model_view`) & Wire F3 Tab 2 `TabPage_2_PetView` 3D Preview (`Origin: R-15B`) | [x] Completed | [TASK-10-19-02](../FEAT-10/Task-10-19-02.md), [TASK-15-41-02](Task-15-41-02.md), [TASK-15-46-01](Task-15-46-01.md) |
| [TASK-15-46-03](Task-15-46-03.md) | Wire `KUiIbPreview` (`0xe497f5d8`) 3D Try-On & Generic `KWndModel` / `KWndModel_Dice` / `KWndEffect` Preview Bindings (`Origin: R-15B`) | [x] Completed | [TASK-15-26-02](Task-15-26-02.md), [TASK-15-46-02](Task-15-46-02.md) |
| [TASK-15-47-01](Task-15-47-01.md) | Decouple Options Master/SFX Buses, Rewire Legacy Sound Buttons & Add Ambient Controls (`Origin: R-16B`) | [x] Completed | — |
| [TASK-15-47-02](Task-15-47-02.md) | Wire Weather/Game Audio Events, Thunder Flares, UI Hover/Click Slots & Multi-Track Title BGM (`Origin: R-16B`) | [x] Completed | [TASK-15-47-01](Task-15-47-01.md) |
| [TASK-15-47-03](Task-15-47-03.md) | Track Live Looping Voice IDs in `WorldAudioDirector` for Per-Voice Position Updates and Stops (`Origin: R-16B`) | [x] Completed | [TASK-09-05](../FEAT-09/Task-09-05.md), [TASK-15-47-02](Task-15-47-02.md) |
| [TASK-15-48-01](Task-15-48-01.md) | Wire DNS `ServerEndpoint` & `SessionSecurityMode` in Login Catalog, Bishop & GameServer Transport (`Origin: R-18A`) | [x] Completed | [TASK-04-07-01](../FEAT-04/Task-04-07-01.md), [TASK-04-07-02](../FEAT-04/Task-04-07-02.md) |
| [TASK-15-48-02](Task-15-48-02.md) | Wire PAK-Backed `KUiLogo` Boot Splash & `KUiLoading` World-Entry Overlay (`Origin: R-18A`) | [x] Completed | [TASK-15-48-01](Task-15-48-01.md), [TASK-06-08-04](../FEAT-06/Task-06-08-04.md) |
| [TASK-15-48-03](Task-15-48-03.md) | Wire Bishop 2FA (`KUiInputDynamicPassword`) & AntiPlug (`KUiAntiPlug` -> `C2S 0x49`) (`Origin: R-18A`) | [x] Completed | [TASK-15-48-02](Task-15-48-02.md) |
| [TASK-15-48-04](Task-15-48-04.md) | Add GameServer Receive-Idle Timeout & `KUiConnectInfo` World-Disconnect Modal (`Origin: R-18A`) | [x] Completed | [TASK-15-48-03](Task-15-48-03.md) |
| [TASK-15-48-05](Task-15-48-05.md) | Guard `KUiLoading` Map-Transition Overlay Against Missing VFS & `VfsFailure` (`Origin: TASK-15-48-02`) | [x] Completed | [TASK-15-48-02](Task-15-48-02.md) |
| [TASK-15-49-01](Task-15-49-01.md) | Fix `ComposeItem` Recipe Selection, Overlapping Text, Item Icons & Vietnamese Labels | [x] Completed | — |
| [TASK-15-50-02](Task-15-50-02.md) | Fix `startup_fonts()` Printable ASCII Coverage (`32..=126`) & Wire OS Font Fallback in `TextRenderer` / `UiRenderer` | [x] Completed | — |
| [TASK-15-50-03](Task-15-50-03.md) | Wire `.3e` Preview Render Pass for `WndEffect` & `RolePreviewRenderer::cached_effects` | [x] Completed | — |
| [TASK-15-50-05](Task-15-50-05.md) | Wire `KUiSysMsgCentre` Banked `LevelUp` Producer, Click-Confirm Dispatch & Expiry Dedup | [x] Completed | — |
| [TASK-15-50-07](Task-15-50-07.md) | Add `KUiInformation2` (`0x9e4a_9744`) & `KUiMsgSel` (`0xd7a9_5ff2`) to `can_open_ib_shop` Mutual-Exclusion Guard | [x] Completed | — |
| [TASK-15-50-14](Task-15-50-14.md) | Match Legacy Item Tooltip Expiry Formatting (`0x004b72f2..0x004b73b7`, `0x9130a8`) | [x] Completed | — |
| [TASK-15-51](Task-15-51.md) | Wire `KUiNewGather` `C2S 0x26/0x24` Query & `S2C 0x77` Per-Map Gather Filter / Ingredient Share Display (`Origin: R-19B`) | [ ] Planned | [TASK-05-22](../FEAT-05/Task-05-22.md) |
| [TASK-15-52](Task-15-52.md) | Wire `S2C 0x9A` `K3V3Hall` Countdown & Render `Btn3V3` `"%02d:%02d"` on `KUiNoticeFuncZone` (`Origin: R-20B`) | [ ] Planned | [TASK-05-23](../FEAT-05/Task-05-23.md), [TASK-15-51](Task-15-51.md) |
| [TASK-15-53](Task-15-53.md) | Wire `WeaponEffectActive` (`C2S 0x26/0x34`) & `S2C 0x85` Live `packed_23` Sync (`Origin: R-20B`) | [ ] Planned | [TASK-05-23](../FEAT-05/Task-05-23.md), [TASK-15-52](Task-15-52.md) |
| [TASK-15-54](Task-15-54.md) | Wire `KUiWorldmap` `BtnOption1..3` Pathfinding Checkboxes & `WorldPathOptions` Sync (`Origin: R-20B`) | [ ] Planned | [TASK-12-08](../FEAT-12/Task-12-08.md) |
| [TASK-15-55](Task-15-55.md) | Implement PAK-Backed `KUiStrengthRank` (`0xEEE4EEC9`/`0xC815A842`), Wire `C2S 0x47`/`S2C 0x61`/`S2C 0x32/0x24` & Re-Route `BtnRank` (`Origin: R-21B`) | [ ] Planned | [TASK-05-24](../FEAT-05/Task-05-24.md), [TASK-18-13](../FEAT-18/Task-18-13.md), [TASK-15-53](Task-15-53.md) |
| [TASK-15-56](Task-15-56.md) | Implement PAK-Backed `KUiJbz` (`0xA6B25939`, Tụ Bảo Trai) & Wire `C2S 0x26/0x62,0x63,0x33` / `S2C 0xA1` / `S2C 0x32/0x4D` (`Origin: R-21B`) | [ ] Planned | [TASK-05-24](../FEAT-05/Task-05-24.md), [TASK-18-13](../FEAT-18/Task-18-13.md), [TASK-15-55](Task-15-55.md) |
| [TASK-15-57](Task-15-57.md) | Implement PAK-Backed `KUiFloatMsgWnd` (`0xC754FAE4`, `S2C 0x42` IDs `1500..=1598`) & `KUiInformationTimeCount` (`0x9BFD2164`, 15 s Logout Countdown) (`Origin: R-21B`) | [ ] Planned | [TASK-05-24](../FEAT-05/Task-05-24.md), [TASK-15-56](Task-15-56.md) |
| [TASK-15-58](Task-15-58.md) | Implement PAK-Backed `KUiStateChess` (`0x613572F2`) & `KWndChessBoard`/`KWndChessInfo` Protocol (`C2S 0x26/0x54..0x5F,0x65`, `S2C 0x9F`, `S2C 0x32/0x49..0x4B`) (`Origin: R-21B`) | [ ] Planned | [TASK-05-24](../FEAT-05/Task-05-24.md), [TASK-18-13](../FEAT-18/Task-18-13.md), [TASK-15-57](Task-15-57.md) |
