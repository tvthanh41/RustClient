# Evidence: Parity Audit — UI Windows, Layouts & Widget Bindings (`KUi*` & `KWnd*`)

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (paired with `crates/jx2-ui/src/**`, `crates/jx2-screens/src/**`)
- **Date:** 2026-12-15
- **Confidence:** observed (PE RTTI scan across `0x008fb9d0..0x00901224` + full `crates/jx2-ui` and `crates/jx2-screens` source audit)
- **Reproduce:** Scan `z_unpacked.exe` for `\.\?AV(KUi[A-Za-z0-9_]+)@@` (`249` matches) and `\.\?AV(KWnd[A-Za-z0-9_]+)@@` (`57` matches); cross-reference `crates/jx2-screens/src/host.rs`, `crates/jx2-screens/src/script_bridge.rs`, `crates/jx2-ui/src/item_screen.rs`, `crates/jx2-ui/src/layout/model.rs`, and `crates/jx2-ui/src/widgets/registry.rs`.
- **Used by:** TASK-23-00B, TASK-23-01B, TASK-23-02A, TASK-23-02B, TASK-23-03B, TASK-23-04A, TASK-23-04B, TASK-23-05A, TASK-23-05B, TASK-23-06B

---

## 1. `KUi*` Screen Coverage Census (`63 / 249` Implemented, `186 / 249` Missing)

`jx2-ui::shell::modal::ScreenId(u64)` is a runtime instance handle; screens are keyed by `u32` layout hashes (`LEGACY_*_HASH`) and routed via `OpenTarget` (`crates/jx2-screens/src/script_bridge.rs:146-161`, only 12 active targets + `NoopStub` + `Unsupported`), `load_legacy_world_layouts()` (`crates/jx2-screens/src/host.rs:976-1183`), and `LEGACY_LOGIN_SHELL_HASHES` (`host.rs:2628-2637`).

- **Implemented (`63 / 249`, 25.3%):** `53` PAK-backed windows/tabs/modals + `8` composed sub-classes (`KUiPlayerAttributePad`, `KUiPlayerBaseInfoPad`, `KUiPlayerBar`, `KUiTaskNotePageBase`, `KUiTongMemberTreePad`, `KUiTongMemberListPad`, `KUiTongManagePad`, `KUiGameSpace`) + `2` synthetic-only overlays (`KUiNewsMessage`, `KUiSysNoticeWnd`).
- **Missing (`186 / 249`, 74.7%) across 8 domains:**

| Domain | Count | Missing `KUi*` Classes |
| :--- | ---: | :--- |
| **1. Enhancement, Crafting, Socket, Bagua & Equip Progression** | 25 | `KUiBaguaCompose`, `KUiBaguaDepose`, `KUiBesetItem`, `KUiCoatEnchants`, `KUiCommonEnhance`, `KUiCommonEnhanceLarge`, `KUiComposeItem`, `KUiComposeLingShi`, `KUiComposeProgress`, `KUiComposeSilingMount`, `KUiEnhanceItem`, `KUiEnhanceItem2`, `KUiEpurateStone`, `KUiEpurateStuff`, `KUiEquipEvolution`, `KUiEquipObject`, `KUiEquipRecycle`, `KUiKnifeStone`, `KUiLifeSkillIconButton`, `KUiLuckyEnhanceEquipment`, `KUiNewGather`, `KUiPutInItemBoxSmall`, `KUiTransformItemAttr`, `KUiTrembleItem`, `KUiUpgradeSwordCollectorEquipment` |
| **2. Friends, Mail, Social, Charm, Inspect & Master-Prentice** | 18 | `KUiChatCentre` (`0x701d_2957`), `KUiFaceSelector`, `KUiParadeItem`, `KUiPlayerSelector`, `KUiSelPlayerNearby`, `KUiPortrait`, `KUiPostOfficeFrame`, `KUiPostOfficeInBox`, `KUiPostOfficeOutBox`, `KUiPostOfficeMail`, `KUiPostOfficeMailList`, `KUiPostOfficePage`, `KUiCharmFrame`, `KUiCharmMain`, `KUiCharmPage`, `KUiCharmRank`, `KUiMasterPrenticeDetail`, `KUiMasterPrenticeFund` |
| **3. IBShop, Offline Trade, Split & Bag/Lock Extensions** | 16 | `KUiIbFrame`, `KUiIbMainButton`, `KUiIbOtherTypePad`, `KUiIbPreview`, `KUiNavigationPad`, `KUiResultPad`, `KUiSilverPad`, `KUiPersonInfo`, `KUiOfflineTrade`, `KUiEquipShopList`, `KUiTradeConfirmSeparate`, `KUiExtendBox`, `KUiBag`, `KUiRoomBag`, `KUiForceUnlock`, `KUiInputDynamicPassword` |
| **4. Pet, Meridian, LeftPearl, Collection, Book & Character** | 20 | `KUiPetBook`, `KUiPetCompose`, `KUiMeridian`, `KUiLeftPearlMain`, `KUiLeftPearlBag`, `KUiLeftPearlBagFilter`, `KUiCollectionFrame`, `KUiCollectionCollect`, `KUiCollectionExhibit`, `KUiCollectionPage`, `KUiBookAppendix`, `KUiGreatSecretSkillPad`, `KUiFair`, `KUiFairHelp`, `KUiEquipUnderwear`, `KUiMomentum`, `KUiStatus`, `KUiItemDetail`, `KUiNpcExhibit`, `KUiPlayerExhibit` |
| **5. Guild Sub-Dialogs & City Management** | 13 | `KUiTongManager`, `KUiTongCreateSheet`, `KUiTongCreateConfirm`, `KUiTongAssignBox`, `KUiTongAssignTitle`, `KUiTongAttributes`, `KUiTongGetString`, `KUiTongMember`, `KUiTongSalary`, `KUiTongUpdateTitleName`, `KUiTongMelee`, `KUiCityManager`, `KUiJbz` |
| **6. Battlefield, PvP, 3v3, NvN, FightTeam & Rankings** | 31 | `KUiBattleInfoFrame`, `KUiBattleInfoPad`, `KUiBattleFieldInfo`, `KUiBattlePlayerInfo`, `KUiBattleRankInfo`, `KUiFightTeamFrame`, `KUiFightTeamMain`, `KUiFightTeamPage`, `KUiFightTeamCreate`, `KUiFightTeamJoin`, `KUiFightTeamRank`, `KUiFightTeamSearch`, `KUiGestConventionFrame`, `KUiGestConvention`, `KUiGestConventionRank`, `KUiGestInfoPad`, `KUiNVNHall`, `KUiNvnCreateRoom`, `KUiNvnInputRoom`, `KUiNvnRoom`, `KUiXvXFrame`, `KUiXvXPage`, `KUiXvXRank`, `KUiPVP`, `KUi3P`, `KUiTopScore`, `KUiStrengthRank`, `KUiOtherPlane`, `KUiStateChess`, `KUiFyjh`, `KUiYunBiao` |
| **7. Quests, Bounty/Killer, Daily Guides, Events & Dice** | 21 | `KUiTaskCan`, `KUiNewTaskFace`, `KUiNewTaskInfo`, `KUiKillerAllTask`, `KUiKillerCreateTask`, `KUiKillerOwnTask`, `KUiDailyGuide`, `KUiDailyGuideList`, `KUiMonthlyGoals`, `KUiMissionAward`, `KUiLuckyBox`, `KUiDice`, `KUiDiceFrame`, `KUiDiceWeaveBingo`, `KUiCdkeyActivity`, `KUiRegAward`, `KUiRegDialog`, `KUiPopFrame`, `KUiPopPage`, `KUi3EElf`, `KUiSprElf` |
| **8. System, Popups, Help, Tutorials & HUD Auxiliaries** | 42 | `KUiHelper`, `KUiHelper2`, `KUiAntiPlug`, `KUiAntiEnthrallment`, `KUiTrusteeship`, `KUiKeyboard`, `KUiKeyboardButton`, `KUiInformation2`, `KUiInformation3`, `KUiInformationTimeCount`, `KUiMessageBox`, `KUiMidDlgMsgWnd`, `KUiLargeMsg`, `KUiFloatMsgWnd`, `KUiSysMsgCentre`, `KUiNoticeFuncZone`, `KUiCarryAlert`, `KUiEquipmentRepairAlert`, `KUiCountDown`, `KUiFollowCountDown`, `KUiTimeGuage`, `KUiFollowInfo`, `KUiFollowInfo2`, `KUiFollowInfoDeath`, `KUiFollowInfoRepair`, `KUiInputPos`, `KUiInteractiveBox`, `KUiQuickSubBar`, `KUiRoleButton`, `KUiRoleStatusVirtualWnd`, `KUiWorldmapButton`, `KUiFlashButton`, `KUiAnchor`, `KUiMask`, `KUiInit`, `KUiLogo`, `KUiLoading`, `KUiHealthGame`, `KUiPlayVideo`, `KUiGetMoneyWndEdit32`, `KUiNumberWndEdit32`, `KUiSetNewPasswordWndEdit32` |

---

## 2. Implemented Screen Completeness Audit (Disconnected / Disabled / Stub Controls)

| Screen / File | Disconnected (`script = None`) / Disabled / Stub Controls |
| :--- | :--- |
| **Login & Realm (`login.rs`, `connect_info.rs`)** | `MiniKeyboard`/`txtMiniKeyboardBtn` prints `"VIRTUAL KEYBOARD NOT SUPPORTED"` (`login.rs:340-347`); `KUiSelServer` `Scroll`/`Scroll_Btn` unbound; `BtnNextPage`/`BtnPreviousPage` step `±1` instead of paging; SRD controls hidden (`login.rs:841-853`); `KUiConnectInfo` hides `ActiveCountUrl`, `BtnUnlock`, `BtnActive`, `ContinueBtn`, `WebBtn` (`connect_info.rs:58-64`). |
| **Role Select / Create (`role_select.rs`)** | `Transfer` button has `script = None` (`role_select.rs:910`); `KUiNewPlayer` hardcodes city/appearance params `[body_type, 0, 0]` (`role_select.rs:466`). |
| **F3 Character (`jx2-ui/src/item_screen.rs`)** | Tab 0: `LevelUpBtn`, `LevelUpFairBtn`, `btnLeftPearl` have `script = None` (`item_screen.rs:705-707`), `BtnHelp` disabled, `BtnForceUnlock`/`BtnItemUnlocking`/`PetView`/`PageBook`/`AttributePad2`/`btnIncuse`/`btnArtifact` unwired. Tab 1: `Brother`/`Mate`/`TitleList_Scroll`/`btnCharmDetail` hidden/unbound. **Tab 2 (`KUiPlayerPetPad`)**: all 7 action buttons rendered as disabled gray text (`DISABLED_BTN_COLOR`, `item_screen.rs:4679-4723`). **Tab 3 (`KUiMasterPrentice`)**: `CreateTask` & `ConfirmChangeWords` hidden, `EditMasterWords` read-only. **Tab 4 (`KUiMarriageInfo`)**: read-only. |
| **F4 Inventory & Lock (`item_screen.rs`, `host/item_protection.rs`)** | Primary: `BtnSeparateItem` & `BtnHelp` disabled (`item_screen.rs:918-921`), `TxtWeight` shows `0/60` slots (`LOW-22-04`), `txtLowYinPiao`/`JinJuan`/`YinJuan` hidden. Extension Bag (`0x0fd2_045a`): **`BtnPrevPage`, `BtnNextPage`, `BtnSeparateItem`, `BtnHelp` bound with `script = None`** (`item_screen.rs:964-966`). `KUiItemLockOp`: `BtnLock`, `BtnViewLockItem`, `BtnConfirmUnlock` disabled (`item_screen.rs:1042-1045`). |
| **F5 Skills & QuickBar (`host/skill_screen.rs`)** | F5 Frame: **`BGBtn_10`, `BGBtn_11` have `script = None`** (`skill_screen.rs:451-452`), `BtnHelp` disabled. Tab 1 (`LifeSkill`): read-only, no craft/gather opener. **QuickBar**: `BtnMainExpand` disabled (`skill_screen.rs:649-654`), `SubBar`/`BarLock`/`BarUnlock` hidden (`656-672`). |
| **Maps (`minimap.rs`, `world_map.rs`, `host.rs`)** | Minimap: **`btnFlag`, `btnDesPos`, `btnPandMap` have `script = None`** (`minimap.rs:511-513`); `txtTime` uses fake local clock (`host.rs:11235`). Regional Map: **`btnArrowUp/Down/Left/Right`, `btnFlag`, `btnDesPos`, `btnPandMap` have `script = None`** (`world_map.rs:93-103`). World Map: 28 controls hidden (`MapEdit`, `NpcEdit`, `BtnInputPos`, `BtnOptions`, etc., `world_map.rs:139-170`). |
| **F11 Quest Log (`host/quest_log.rs`)** | **`BtnHelp`, `BtnScrollUp2`, `BtnScrollDown2`, `ListIndex_Scroll_Btn`, `ListTaskStep_Scroll_Btn`, `ScrollIndex_Btn` have `script = None`** (`quest_log.rs:256-265`); `KUiTaskCan` controls hidden (`281-290`); hardcoded English strings (`LOW-22-04`). |
| **Chat & PlayerBar (`host/chat.rs`, `script_bridge.rs`)** | **6 buttons with `script = None`**: `SizeBtn`, `ChatRoom_Scroll_Btn`, `BtnBiaoQing`, `BtnZhiTiDongZhuo`, `BtnFightMode_Normal`, `BtnMotionState_Run` (`chat.rs:219-228`). **2 disabled**: `BtnHaoYou`, `BtnMeridian` (`229-236`). `/auto mp` returns stale blocked banner (`script_bridge.rs:358,393`). |
| **Options & ESC (`options.rs`)** | `Trusteeship` disabled (`options.rs:521-526`). **7 Options buttons disabled**: `BtnHideNearPlayer`, `BtnAllowExchange`, `BtnLightSwitch`, `BtnShowOutfits`, `BtnShowEnhance`, `BtnGameHelp`, `BtnHelp` (`options.rs:617-632`). Music & Sound sliders collapse onto single `Bus::Master` (`386,463,579`). |
| **Trade, Stall, Storage, Shop (`host/{trade,stall,storage,shop}.rs`, `equip_shop_panel.rs`)** | Trade: special currencies (`Yinpiao`) disabled (`trade.rs:1273-1280`). Stall: `BtnViewMessage`/`BtnLeftMessage` disabled, confirm modals hide stack qty steppers (`stall.rs:278-346`). Storage: `BtnSeparate`, `BtnSortOut`, `BtnHelp` disabled (`storage.rs:274-276`). Shop: `JudgeBtn` disabled, `CoinCurrencyUnsupported` (`shop.rs:495`), `BtnIncrease`/`Decrease` disabled on sell, **repair modal hardcodes `"0"` price** (`shop.rs:374-376`). EquipShop: `count` hardcoded to `1` (`equip_shop_panel.rs:108`). |
| **Party & Guild (`host/party.rs`, `host/guild.rs`)** | Party: **`BtnHelp`, `ScrollUp`, `ScrollDown`, `ScrollNearby_Btn` have `script = None`** (`party.rs:151-156`), capped at 8 rows; `KUiTeamOverview` lacks HP bars & click menu. Guild: **13 `LEGACY_UNSUPPORTED_GUILD_BUTTONS` disabled** (`guild.rs:170-184` — Appoint, Demise, Dismiss, Title, Operation, Permissions, Totem, Treasury, 5x TotemMaterial) + `"Create"` disabled (`826`). |
| **World HUDs & Context Menu (`host/{role_status_hud,world_huds,player_interact}.rs`)** | `KUiRoleStatus`: `BtnRank` hardcoded `"0"`, `Ico-Exp` `"0%"`, `Exp` bar `0.0_f32` (`role_status_hud.rs:195,229,365`). `KUiInteractiveBar`: 5 buttons disabled (`BntJiaoHu3/5/6/9/10`, `world_huds.rs:44-51`), **`BntJiaoHu8` visible yet completely unbound/unhandled** (`34`), `ImgEnergyProcess` unsynced. Context Menu: only 4 actions (`Mật`, `Tổ đội`, `Giao dịch`, `Xem sạp`); missing AddFriend, ViewEquip, Follow, GuildInvite, Duel, Blacklist, CopyName. |

---

## 3. Widget Framework & Layout Engine Gaps (`crates/jx2-ui`)

1. **`KWnd*` RTTI Coverage (`57` classes in `z_unpacked.exe` vs `layout/model.rs:255-395`, `widgets/registry.rs:48-75`):**
   - **14 / 57 wired end-to-end:** `KWndWindow`, `KWndImage`, `KWndImageBg`, `KWndMovingImage`, `KWndText`, `KWndPrefixText`, `KWndButton`, `KWndLabeledButton`, `KWndPureTextBtn`, `KWndEdit`, `KWndScrollBar`, `KWndObjectBox`, `KWndObjectMatrix`, `KWndRoomMatrix`.
   - **13 / 57 declared-but-orphaned / stub / aliased** (+ `WndRichText`):
     - `KWndProcess` (`Behavior::Progress`): 0 non-test callers; `draw_list.rs` emits nothing.
     - `KWndNpcView` (`Behavior::ModelView`): 0 non-test callers; no widget draw/rotate handler.
     - `KWndPageSet` / `KWndPage`: `PageSetModel` has 0 production callers; `DawnUiShell::route_actions` ignores `UiAction::PageChanged` (`shell/mod.rs:1312`).
     - `KWndScrollPanel`: `scroll_panel_spec` (`widgets/scroll.rs:364`) has 0 production callers; no child scroll translation.
     - `KWndList` / `2` / `3`: `ListModel` (`widgets/list.rs:158`) has 0 production callers; `draw_list.rs` never renders rows.
     - `KWndFlashLabeledButton`, `KWndHelpButton`, `KWndImageEffect`: aliased to plain `Button`/`Image` with no flash/help/effect behavior.
     - `KWndJigsaw` / `KWndJigsawSingle`: `draw_list.rs:743-753` ignores `spec.anchor` (`AnchorX`/`AnchorY`) and draws 1 stretched rect instead of 9-slice tiling.
     - `WndRichText`: `rich_text_spec` (`widgets/rich_text.rs:29`) has 0 production callers; `draw_list.rs:822` falls back to plain `text_spec`.
   - **30 / 57 unimplemented (`WndClass::Unknown(_)` -> `Behavior::Window`):** `KWndDropDownList`, `KWndPopupButtonList`, `KWndPopupButtonMenu`, `KWndButtonList`, `KWndTreeList`, `KWndTreeItem`, `KWndScrollTreeList`, `KWndStackList`, `KWndListTong`, `KWndMessageListBox`, `KWndMsgPeeker`, `KWndProcessShadowMask`, `KWndShadowMaskValueImage`, `KWndValueImage`, `KWndShadow`, `KWndPicFrameShadow`, `KWndEffect`, `KWndShowAnimate`, `KWndFadeOutText`, `KWndPrefixText32`, `KWndImage_Piece`, `KWndInvisibleBoundaryImage`, `KWndModel`, `KWndModel_Dice`, `KWndChessBoard`, `KWndChessInfo`, `KWndHelpCenterData`, `KWndDefaultHelpResponder`, `KWndIE`, `KWndTypeManager`.
2. **Layout & Loader Defects (`jx2-ui`):**
   - `widgets/image.rs:113-118`: `Trans` opacity ignored (always `[255, 255, 255, 255]`).
   - `layout/engine.rs:612-620`: `Dock` missing content/9-slice/sprite Measure pass (`TODO(FEAT-10-13)`).
   - `tree/mod.rs`: `local_rect` ignores `Pos=x,y` / `Size=w,h` CSV properties (forcing `connect_info.rs:251` hand-parsing).
   - `shell/loader.rs:58-61`: `LayoutLoader::from_pak` drops `typed == 0` archive entries.
   - `render/sprites.rs:62`: `PakSpriteSource::PAK_NAMES` omits `shiina.pak`, `update.pak`, `update_c.pak`.
   - `shell/mod.rs:1352-1353`: dynamic tooltip on `WndObjectMatrix` deferred (`TODO(FEAT-14)`).

---

## Addendum (2026-12-15) — `KWndImage` `Trans` Semantics in `z_unpacked.exe`

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Confidence:** observed (`objdump -d` across `KWndImage::Init` `0x00690f06..0x00690f8e`, `KWndImage::PtInWindow` `0x00691230..0x0069129d`, and `KWndImage::PaintWindow` `0x00691370..0x00691469`)
- **Reproduce:** `objdump -d --start-address=0x00690ee0 --stop-address=0x00690f90 z_unpacked.exe` and `objdump -d --start-address=0x00691230 --stop-address=0x00691480 z_unpacked.exe`
- **Findings:**
  1. `KWndImage::Init` reads `"Trans"` (`VA 0x0088fe68`, default `0`) at `0x00690f14..0x00690f35`: when `Trans != 0`, it sets bit `0x1` (`orl $0x1, 0x4(%esi)`) on `m_Style`; when `Trans == 0`, it clears bit `0x1`.
  2. `KWndImage::Init` initializes `m_Image.Color.Color_b.a` (`[esi+0xdf]`) to `0xff` (`255`, opaque) at `0x00690f87` whenever `ImgType != 1`, and `KWndImage::PaintWindow` passes `m_Image` (`0xc4(%ebx)`) to `g_pRepresentShell->DrawPrimitives` (`vtable +0x50`) without modulating alpha by `Trans`.
  3. `KWndImage::PtInWindow` tests bit `0x1` of `m_Style` (`0x00691266: test $0x1, %cl`) and, when set (`Trans != 0`), delegates to `g_pRepresentShell` `vtable +0x40` (`0x00691283`) for pixel-alpha hit-testing.
  4. **Conclusion:** `Trans=0` and `Trans=1` both render fully opaque (`alpha = 255`); `Trans != 0` enables pixel-alpha hit-testing (`ImageSpec::trans`), while `Trans in 2..=255` (or explicit `Alpha`) maps to `[255, 255, 255, a]` in `tint_of`.

## Addendum (2026-12-16) — `R-01` IBShop Screen Reclassification

- **Domain 3 (`IBShop`) correction:** `KUiPersonInfo` (`z_unpacked.exe` VT `0x0089eec4`, `LoadScheme` `0x0078abd0`) loads `"XvX-各种排名.ini"` (`0x0089eea0`) and belongs to **Domain 6 (PvP / XvX Ranking)**, not Domain 3 (IBShop). See [`docs/evidence/ibshop-end-to-end-parity.md`](ibshop-end-to-end-parity.md) §3 and §4.2 for the verified 7-window IBShop inventory and PAK hashes (`0xafbd6ec0`, `0x7049267f`, `0xe5a4fab7`, `0x17d567eb`, `0xe497f5d8`, `0x0af7e814`, `0x8a8b42ee`).

