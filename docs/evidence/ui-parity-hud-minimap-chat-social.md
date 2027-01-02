# Evidence: UI Parity Audit — World HUDs, Minimap, Chat, Party, Guild, Friends & Mail

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `D:\Games\Volam\Client-2021-Offline-Original\data\{shiina,update_c,ui,uimage}.pak` (EopiVip.ini mount order); workspace `HEAD 0a38f025`
- **Date:** 2026-12-31
- **Confidence:** observed (PAK INI extraction of all 18 world-entry HUDs + map/social layouts, `hud_resolution_anchoring_tests`, `hud_zorder_layering_tests`, `role_status_parity_tests`, `chat_legacy_layout_tests`, `system_huds_parity_tests`, and source inspection)
- **Reproduce:**
  - `cargo test -p jx2-screens --test hud_resolution_anchoring_tests --test hud_zorder_layering_tests --test role_status_parity_tests --test chat_legacy_layout_tests --test system_huds_parity_tests -- --nocapture`
  - Python PAK audit across all 27 legacy hashes in this group against `D:\Games\Volam\Client-2021-Offline-Original\EopiVip.ini`
- **Used by:** `TASK-15-50-01`, `TASK-15-50-02`, `TASK-15-50-05`, `TASK-05-23`, `TASK-15-52`

## 1. Element Inventory

| ElementID | Screen | Rust source | Legacy source | Status |
| :--- | :--- | :--- | :--- | :--- |
| `UI-HUD-01` | `KUiMiniMap` (Small Radar) | `crates/jx2-screens/src/minimap.rs` (`LEGACY_MINIMAP_HASH`) | `shiina.pak` `0xa1b1d57c` (`19` secs, `649,0 150×170`, `AutoAglin=1,1,0`) | `MATCH` |
| `UI-HUD-02` | `KUiRegionalMap` (Tab Map) | `crates/jx2-screens/src/world_map.rs` (`LEGACY_REGIONAL_MAP_HASH`) | `shiina.pak` `0x7d4f1e51` (`25` secs, `526,0 274×294`, `AutoAglin=1,1,0`) | `MATCH` |
| `UI-HUD-03` | `KUiWorldmap` (World Map) | `crates/jx2-screens/src/world_map.rs` (`LEGACY_WORLD_MAP_HASH`) | `ui.pak` `0xbeade0c7` (`35` secs, `0,0 800×600`, `AutoAglin=1`, default Type-2) | `MATCH` |
| `UI-HUD-04` | `KUiInputPos` (Coord Jump) | `crates/jx2-screens/src/world_map.rs` (`LEGACY_INPUT_POS_HASH`) | `ui.pak` `0xbbf575a6` (`6` secs, `676,170 124×18`, `AutoAglin=1,1,0`) | `MATCH` |
| `UI-HUD-05` | `KUiRoleStatus` (HP/MP/SP/EXP/Buffs) | `crates/jx2-screens/src/host/role_status_hud.rs` (`LEGACY_ROLE_STATUS_HASH`) | `shiina.pak` `0x96211aae` (`240` secs, `28,0 348×43`, `6` missing legacy buff SPRs) | `MATCH` |
| `UI-HUD-06` | `KUiSystemStatus` (Realm Title/Clock) | `crates/jx2-screens/src/host/world_huds.rs:253` (`LEGACY_SYSTEM_STATUS_HASH`) | `shiina.pak` `0x3c92c2b5` (`2` secs, `660,2 132×22`, `AutoAglin=1,1,0`) | `MATCH` |
| `UI-HUD-07` | `KUiTeamOverview` (Party HUD & Click Menu) | `crates/jx2-screens/src/host/party/hud.rs`, `hud_menu.rs:10-146` | `shiina.pak` `0x0fd376e4` (`28` secs, `5,36 126×228`) | `MISMATCH` |
| `UI-HUD-08` | `KUiGatherProgress` (Gather Bar) | `crates/jx2-screens/src/host/world_huds.rs:254` (`LEGACY_GATHER_PROGRESS_HASH`) | `shiina.pak` `0xcef6b2cb` (`3` secs, `354,510 146×17`, `AutoAglin=1,3,1`) | `MATCH` |
| `UI-HUD-09` | `KUiComposeProgress` (Compose Bar) | `crates/jx2-screens/src/host/world_huds.rs:260` (`LEGACY_COMPOSE_PROGRESS_HASH`) | `shiina.pak` `0x0d8efa20` (`3` secs, `340,500 158×12`, `AutoAglin=1,3,1`) | `MATCH` |
| `UI-HUD-10` | `KUiSkillBar` (LMB/RMB Skill Slots) | `crates/jx2-screens/src/host/skill_screen/skill_bar.rs` (`LEGACY_SKILL_BAR_HASH`) | `shiina.pak` `0xbf32c1af` (`9` secs, `395,548 103×44`, `AutoAglin=1,0,1`) | `MATCH` |
| `UI-HUD-11` | `KUiMsgCentrePad` (Chat Message Pad) | `crates/jx2-screens/src/host/chat.rs` (`LEGACY_CHAT_PANEL_HASH`) | `shiina.pak` `0x181bce67` (`61` secs, `0,354 313×0`, `AutoAglin=1,0,1`) | `MATCH` |
| `UI-HUD-12` | `KUiPlayerBar` (12-Icon Toolbar + RoleButton) | `crates/jx2-screens/src/host/chat.rs` (`LEGACY_PLAYER_BAR_HASH`) | `shiina.pak` `0x0c294e41` (`40` secs, `13,530 800×63`, `AutoAglin=1,0,1`) | `MATCH` |
| `UI-HUD-13` | `KUiQuickBar` (Hotbar 1..0) | `crates/jx2-screens/src/host/skill_screen/quickbar.rs` (`LEGACY_QUICKBAR_HASH`) | `shiina.pak` `0xf6ac8088` (`21` secs, `-1,554 380×44`, `AutoAglin=1,0,1`) | `MATCH` |
| `UI-HUD-14` | `KUiAntiEnthrallment` (Fatigue Icon) | `crates/jx2-screens/src/host/world_huds.rs:256` (`LEGACY_ANTI_ENTHRALLMENT_HASH`) | `shiina.pak` `0x36ef9c50` (`4` secs, `781,150 19×19`, `AutoAglin=1,1,0`) | `MATCH` |
| `UI-HUD-15` | `KUiInteractiveBar` (10-Button Action Bar) | `crates/jx2-screens/src/host/world_huds.rs:255` (`LEGACY_INTERACTIVE_BAR_HASH`) | `shiina.pak` `0xf9a4d907` (`23` secs, `544,515 248×23`, `AutoAglin=1,0,1`) | `MATCH` |
| `UI-HUD-16` | `KUiSysMsgCentre` (System Alert Icons) | `crates/jx2-screens/src/host/world_huds.rs`, `input_pre_shell.rs:962`, `world_panel_sync.rs:438` | `shiina.pak` `0x10a1c4b0` (`9` secs, `384,498 80×50`, `AutoAglin=1,0,1`) | `MISMATCH` |
| `UI-HUD-17` | `KUiNewsMessage` (Scrolling News Ticker) | `crates/jx2-screens/src/host/world_huds.rs:263` (`LEGACY_NEWS_MESSAGE_HASH`) | `shiina.pak` `0xffdaff4f` (`1` sec, `200,38 400×16`, `AutoAglin=1,2,0`) | `MATCH` |
| `UI-HUD-18` | `KUiEquipmentRepairAlert` (Durability Alert) | `crates/jx2-screens/src/host/world_huds.rs:257` (`LEGACY_EQUIP_REPAIR_ALERT_HASH`) | `shiina.pak` `0xc406d7c3` (`1` sec, `553,3 24×24`, `AutoAglin=1,1,0`) | `MATCH` |
| `UI-HUD-19` | `KUiCarryAlert` (Overweight Alert) | `crates/jx2-screens/src/host/world_huds.rs:258` (`LEGACY_CARRY_ALERT_HASH`) | `shiina.pak` `0x2be1a9ab` (`1` sec, `579,3 24×24`, `AutoAglin=1,1,0`) | `MATCH` |
| `UI-HUD-20` | `KUiIbMainButton` (Cash Shop HUD Button) | `crates/jx2-screens/src/host/ib_shop.rs` (`LEGACY_IB_MAIN_BUTTON_HASH`) | `shiina.pak` `0xafbd6ec0` (`5` secs, `575,3 66×60`, `AutoAglin=1,1,0`) | `MATCH` |
| `UI-HUD-21` | `KUiNoticeFuncZone` (3v3/Battlefield/TMZ Icons) | `crates/jx2-screens/src/host/world_huds.rs:261, 1172` (`LEGACY_NOTICE_FUNC_ZONE_HASH`) | `shiina.pak` `0xd0b47632` (`5` secs, `575,65 66×60`, `AutoAglin=1,1,0`) | `MISMATCH` |
| `UI-SOC-01` | `KUiFaceSelector` (Chat Emote Picker) | `crates/jx2-screens/src/host/chat.rs` (`LEGACY_FACE_SELECTOR_HASH`) | `ui.pak` `0xd210026c` (`4` secs, `290,432 277×106`, `AutoAglin=1,0,1`) | `MATCH` |
| `UI-SOC-02` | `KUiPlayerInteract` (Target Context Bar) | `crates/jx2-screens/src/host/player_interact.rs` (`LEGACY_PLAYER_INTERACT_HASH`) | `ui.pak` `0xce713405` (`2` secs, `380,500 36×36`, `AutoAglin=1,0,1`) | `MATCH` |
| `UI-SOC-03` | `KUiTeamManage` (Party Management Panel) | `crates/jx2-screens/src/host/party/panel_legacy.rs` (`LEGACY_PARTY_PANEL_HASH`) | `ui.pak` `0xff78f807` (`41` secs, `1,55 285×386`, `AutoAglin=1,3,3`) | `MATCH` |
| `UI-SOC-04` | `KUiTongManageMain` (Guild + 4 Tabs + Subscreens) | `crates/jx2-screens/src/host/guild/` (`7` PAK INIs, `LEGACY_GUILD_PANEL_HASH`) | `ui.pak` `0xf428b83a` (`8` secs, `1,55 600×453`) + 6 sub-INIs | `MATCH` |
| `UI-SOC-05` | `KUiChatCentre` (F6 Friends / Blacklist) | `crates/jx2-screens/src/host/friends.rs` (`LEGACY_CHAT_CENTRE_HASH`) | `ui.pak` `0x701d2957` (`\ui\第三版\好友界面.ini`) | `MATCH` |
| `UI-SOC-06` | `KUiPostOffice*` (Mailbox Frame/Inbox/Outbox/List/Mail) | `crates/jx2-screens/src/host/mail.rs` (`5` PAK INIs) | `ui.pak` `0xde6a8fb0`, `0x4e3316fa`, `0x88156f48`, `0xe996ef01`, `0x04fe6191` | `MATCH` |

## 2. Detailed Mismatches & Measured Evidence

### `UI-HUD-07` (`MISMATCH`) — `KUiTeamOverview` Click Context Menu Unwired
- **Rust:** `crates/jx2-screens/src/host/party/hud_menu.rs:10-146` implements `PartyHudMenuAction`, `open_party_hud_menu`, and `draw_party_hud_menu_overlay` (Whisper, Target, Trade, Inspect Stall, Appoint Leader, Kick, Leave Party), but every function is marked `#[allow(dead_code)]` with `TODO(FEAT-23-STAGE2): wire into host.rs KUiTeamOverview click dispatch` and `TODO(FEAT-24-04): U-24-1 orphaned party HUD menu surface`. Clicking a party member row on `KUiTeamOverview` (`0x0fd376e4`) does not open or draw the context menu.
- **Legacy:** `KUiTeamOverview` opens a member action menu on click to whisper, target, trade, kick, or transfer leadership.
- **Confidence:** `observed` (`hud_menu.rs:10-146`, `host/party/mod.rs:73`).

### `UI-HUD-16` (`MISMATCH`) — `KUiSysMsgCentre` Missing Notification Confirm Hooks
- **Rust:** `crates/jx2-screens/src/host/input_pre_shell.rs:962` (`TODO(FEAT-15-30-03): FriendRequest / LevelUp / QuestNotice / GuildNotice / Other confirm hooks`) and `crates/jx2-screens/src/host/world_panel_sync.rs:438` (`TODO(FEAT-15-30-03): wire FriendRequest ... and LevelUp`) leave `FriendRequest`, `LevelUp`, `QuestNotice`, `GuildNotice`, and `Other` system-message icon categories unpopulated/unconfirmed when clicked.
- **Legacy:** `KUiSysMsgCentre` (`0x10a1c4b0`, `shiina.pak`, 8 icon slots) queues and dispatches confirm dialogs for friend requests, banked level-ups, quest notices, and guild notices.
- **Confidence:** `observed` (`input_pre_shell.rs:962`, `world_panel_sync.rs:438`).

### `UI-HUD-21` (`MISMATCH`) — `KUiNoticeFuncZone` Missing `Btn3V3` Countdown Timer
- **Rust:** `crates/jx2-screens/src/host/world_huds.rs:1172` (`TODO(FEAT-15-29-02): render Btn3V3 mm:ss countdown from OperationRequest(0xc6) once R-06A resolves U-HUD-1`) gates `Btn3V3` visibility and click dispatch (`Open([[3v3]])`), but does not render the `mm:ss` countdown label on the button.
- **Legacy:** `KUiNoticeFuncZone` (`0xd0b47632`, `shiina.pak`) renders the active 3v3 queue/match `mm:ss` countdown over `Btn3V3`.
- **Confidence:** `observed` (`world_huds.rs:1172`).

## 3. Overlap & Layering Notes (Observed)

- **HUD vs. Normal Panel Z-Order (`MATCH`):** `hud_zorder_layering_tests` (5/5 passed) confirms all persistent HUDs reside in `ScreenLayer::Hud` strictly below F3/F4/F5/F11 (`ScreenLayer::Normal`), and clicking `KUiPlayerBar` never raises it above normal panels or blocks `KUiSkillBar` slots.
- **Legacy Shipped Overlap (`shiina.pak`):** At `800×600`, `KUiCarryAlert` (`579..603, y=3..27`) and `KUiEquipRepairAlert` (`553..577, y=3..27`) overlap `KUiIbMainButton` (`575..641, y=3..63`) in the original `shiina.pak` coordinates; Rust reproduces the exact legacy coordinates and visibility gating.
- **Legacy Shipped Missing Sprites (`MATCH` with legacy PAK):** `KUiRoleStatus` (`0x96211aae`, `shiina.pak`) has 6 buff icon sections (`StatusPic111/123/130/187/188/189`) and `KUiWorldmap` (`0xbeade0c7`, `ui.pak`) has 4 view-mode buttons (`BtnViewMode_*_x`) referencing `.spr` paths absent from all 14 mounted PAKs.

## Addendum (2027-01-01) — Independent Re-Verification

Re-verification against `docs/evidence/party-marriage-master-interaction-contract.md` §1.2 and `HEAD 0a38f025` refines HUD findings:
- **`UI-HUD-07` (`KUiTeamOverview` click context menu) -> `FALSE_POSITIVE` (refuted by legacy binary):** `KUiTeamOverview::WndProc` (`z_unpacked.exe 0x0067d460..0x0067d570`) has **no** right-click context menu branch (only LeftClick whisper + Ctrl+LeftClick target). `crates/jx2-screens/src/host/party/hud_menu.rs` is orphaned dead code (`U-24-1`), not a missing legacy feature. No parity wiring task is created.
- **`UI-HUD-16` (`KUiSysMsgCentre` confirm hooks) -> `VALID` (`TASK-15-50-05`):** Confirmed at `input_pre_shell.rs:962-963` (`_ => {}`) and `world_panel_sync.rs:436-438` (notably `mail_badge` already pushes `SysMsgCategory::Other`, which currently no-ops on click).
- **`UI-HUD-21` (`KUiNoticeFuncZone` `Btn3V3` `mm:ss` countdown) -> `VALID` (`TASK-15-50-06`):** Confirmed at `world_huds.rs:1172` (`TODO(FEAT-15-29-02)`).

## Addendum (2027-01-01 — Task Review)

Independent code/binary review refines `UI-HUD-16` and `UI-HUD-21`:

- **`UI-HUD-16` (`TASK-15-50-05` refined):** Actual symbols are `ScreenHost::sync_sys_msg_centre` (`crates/jx2-screens/src/host/world_panel_sync.rs:369`) and `ScreenHost::input_pre_shell` (`crates/jx2-screens/src/host/input_pre_shell.rs:4`). Banked `LevelUp` (`role_status_hud::compute_banked_exp_progress`), click-confirm open-not-toggle arms, and `SysMsgCentreState::expire` (`crates/jx2-screens/src/host/world_huds.rs:103-110`) dedup for `Other`/`LevelUp` are actionable now. `FriendRequest` incoming queue does not exist on `FriendListStore` (`S2C 0x3e`) and remains deferred.
- **`UI-HUD-21` (`TASK-15-50-06` moved to `R-20`):** `U-HUD-1` (`OperationRequest(0xc6)` & backing S2C producer) remains unresolved (`S2C 0xaa` undecoded). In addition, `KUiNoticeFuncZone::PaintWindow` (`z_unpacked.exe 0x0066b770..0x0066b855`) renders `"%02d:%02d"` (`0x0088df34`) in yellow (`0xffffff00`, border `0xffff8001`) via `OutputText` at `(btn_x - 41, btn_y + 5)`, not by mutating `Btn3V3`'s `$Label`.

## Addendum (2027-01-02 — R-20B)

- **`UI-HUD-21` (`U-HUD-1` RESOLVED -> `TASK-05-23`, `TASK-15-52`):** `S2C 0xAA` (`0x4EE520`) is refuted as the 3v3 producer (it routes `CoreDataChanged(0xC6)` to `c沧海遗珠.ini` at `0x635C07`). The authoritative producer is **`S2C 0x9A`** (`0x4EDFD0`, `module_id == 0`) -> `K3V3Hall_Client::Require` (`0x547F80`, ops `1, 0x64, 0x66, 0x69`) -> `CoreDataChanged(0xAF/0xB0)` -> `KUiNoticeFuncZone` (`0x66B5E0`/`0x66B650`/`0x66B920`), rendering yellow `"%02d:%02d"` at `(btn_x - 41, btn_y + 5)` for `1..=5400` frames (`18` TPS). See [`world-hud-3v3-weapon-effect-worldmap-re.md`](world-hud-3v3-weapon-effect-worldmap-re.md) Addendum (2027-01-02).
