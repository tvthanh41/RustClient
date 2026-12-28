# Evidence: Core UI & Session Stage-2 Integration Closure (`KUiOptions`, `KUiSelServer`, `KUiConnectInfo`, `KUiSelPlayer`, `KUiFightSkill`, `KUiQuickBar`, F3/F4)

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Date:** 2026-12-16
- **Confidence:** `observed` for all client VAs, widget offsets, script handlers, and the `129`-marker workspace `TODO(FEAT-23-STAGE2)` census; `derived` for Rust host/controller seam mapping (`crates/jx2-screens`, `crates/jx2-ui`, `crates/jx2-app`)
- **Reproduce:**
  ```powershell
  $obj = 'C:\msys64\ucrt64\bin\objdump.EXE'
  $z = 'C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe'
  & $obj -d -M intel --start-address=0x006ffb90 --stop-address=0x00701600 $z  # KUiOptions
  & $obj -d -M intel --start-address=0x0070119b --stop-address=0x007011e0 $z  # WND_N_MENU_CLICK 0x502 (resolution popup)
  & $obj -d -M intel --start-address=0x00660f58 --stop-address=0x00660fa8 $z  # KUiSelServer paging
  & $obj -d -M intel --start-address=0x00659a40 --stop-address=0x0065b2b0 $z  # KUiConnectInfo
  & $obj -d -M intel --start-address=0x0065ea10 --stop-address=0x0065ea60 $z  # KUiSelPlayer Transfer/ImgHover
  & $obj -d -M intel --start-address=0x0065bfb0 --stop-address=0x0065cd00 $z  # KUiNewPlayer
  & $obj -d -M intel --start-address=0x0067a4d8 --stop-address=0x0067a512 $z  # KUiQuickBar BtnMainExpand
  & $obj -d -M intel --start-address=0x006797f7 --stop-address=0x00679846 $z  # KUiQuickBar BarLock/BarUnlock
  & $obj -d -M intel --start-address=0x0070511c --stop-address=0x00705180 $z  # KUiSkillTree loading KUiBookAppendix
  & $obj -d -M intel --start-address=0x007068e0 --stop-address=0x00706958 $z  # KUiPlayerInfoFrame F3 tabs
  & $obj -d -M intel --start-address=0x006ff005 --stop-address=0x006ff058 $z  # KUiExBag paging
  ```
- **Used by:** `R-04`, `TASK-15-33-01`, `TASK-15-33-02`, `TASK-15-33-03`, `TASK-13-20-01`, `TASK-13-20-02`, `TASK-13-20-03`, `TASK-14-11-01`, `TASK-14-11-02`

---

## 0. Scope & Baseline

- **Workspace HEAD:** `d8ae68b` on `feat/FEAT-23-full-legacy-parity` (zero Rust drift from `5d01fb7`).
- **Canonical client binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`19,681,280` B, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`).
- **Per-claim verdicts:**

| Claim | Area | Verdict | Summary |
| :---: | :--- | :--- | :--- |
| 1 | `options.rs` | Confirmed | 7 write-only toggles, swallowed `BtnHelp`, orphaned resolution dropdown click (`R-18B` owns disk persistence). |
| 2 | `login.rs` | Confirmed | Realm paging uses `step_realm(±1)` instead of `page_realms`; `handle_mini_keyboard_click` has 0 production callers. |
| 3 | `connect_info.rs` | Partially Confirmed | `AccountAction` + scripts unhandled, but legacy `KUiConnectInfo` has only `ContinueBtn`/`BtnActive` (no `WebBtn`/`ActiveCountUrl`); `BtnUnlock` is item protection. |
| 4 | `role_select.rs` | Partially Confirmed | `SCRIPT_ROLE_TRANSFER` and `update_hover` are confirmed orphans; `set_create_city`/`set_create_appearance` are non-legacy dead scaffolding to prune. |
| 5 | `skill_screen.rs` | Confirmed | `23` `TODO(FEAT-23-STAGE2)` / `23` `#[allow(dead_code)]`; `BGBtn_10/11`, QuickBar expand/lock, `LiveSkillRecipeOpen`, and `KUiBookAppendix` have 0 production callers. |
| 6 | F3/F4 `item_screen.rs` | Partially Confirmed | Real file is `crates/jx2-ui/src/item_screen.rs`; carry cap comes from `attr[0x17]` (`S2C 0x34` tag `0x40`), not `S2C 0x33/0x04`; template/3D anchors and `BtnInfoPad_5` are intentionally hidden/unused; `BtnSeparateItem` + protection buttons belong to `R-08B`. |
| 7 | `host.rs` & `game_session.rs` | Refuted as stated | `0` direct `TODO(FEAT-23-STAGE2)` or `#[allow(dead_code)]` markers in either file; all `129` workspace markers are partitioned across `R-04`, `R-01..R-03`, and `R-05A..R-18B`. |

---

## 1. `KUiOptions` (`0x006ffb90..0x00701600`)

**Confidence:** `observed` (`objdump` + Rust source anchors).

1. **Confirmed workspace orphans:**
   - 7 write-only toggles at `crates/jx2-screens/src/options.rs:345-351, 485-491, 602-614`: `hide_near_player`, `allow_exchange`, `light_switch`, `show_outfits`, `show_enhance`, `game_help`, `show_help`. They are toggled and synced to check state but never read by a production consumer or persisted (`UiConfig.ini` / `config.ini` persistence is deferred to `R-18B`).
   - `SCRIPT_OPT_HELP` (`"Open([[help]])"`, `options.rs:41`) is listed in the token filter (`host.rs:10959`) and `is_handled` closure (`host.rs:10993`) but has no `match` arm in `host.rs:11010-11095`; it falls through to `other => self.options.handle_script_token(other)` (`host.rs:11090-11094`), flipping `show_help` and swallowing the script instead of opening Help.
   - `toggle_resolution_dropdown` (`options.rs:440`) and `handle_resolution_dropdown_click` (`options.rs:648`, with `TODO(FEAT-23-STAGE2)` at `:647`) have 0 production callers in `host.rs`.
2. **Legacy `KUiOptions` widget/option table (`observed`):**

| Widget | Offset / VA | Option index | Legacy action |
| :--- | :--- | :---: | :--- |
| `BtnAllowExchange` | `+0x43e0` | `1` | `OperationRequest(0x65, 1, !val)` |
| `BtnHideNearPlayer` | — | `2` | `OperationRequest(0x64, 1, val)` |
| `BtnLightSwitch` | `+0x3c70` | `7` | `g_pRepresent->vt[+0x8c](0xe, val, 0)` |
| `BtnShowOutfits` | `+0x3500` | `9` | checkbox toggle |
| `BtnShowEnhance` | `+0x38b8` | `10` | checkbox toggle |
| `BtnGameHelp` | `+0x4f94` | — | checkbox toggle |
| `BtnHelp` | — | — | opens Lua `Open("help")` (matches `SCRIPT_OPT_HELP = "Open([[help]])"`) |
| `BtnResolution` / `BtnPopMenu` | `+0x5208` / `+0x4d68` | — | open 4-item popup menu; `WND_N_MENU_CLICK 0x502` at `0x0070119b`, selection `0..=3` -> `0x006ff890(6, sel)` |

3. **Rust wiring contract:** stop swallowing `SCRIPT_OPT_HELP` so `BtnHelp` opens `HelpUiState`; wire `BtnPopMenu`/`BtnResolution` to `toggle_resolution_dropdown` + pre-shell `MouseDown(Left)` -> `handle_resolution_dropdown_click`; expose live runtime readers for the 6 checkbox options (`hide_near_player`, `allow_exchange`, `light_switch`, `show_outfits`, `show_enhance`, `game_help`) and consume them in `host.rs` / `GameSession` / renderer settings. Disk persistence remains out of scope (`R-18B`).

---

## 2. `KUiSelServer` (`0x00660f58..0x00660fa8`) & `KUiLogin` Mini-Keyboard Click Seam

**Confidence:** `observed` (`objdump` + Rust source anchors).

1. **Confirmed workspace orphans:**
   - `host.rs:5527-5538` calls `login.screen.step_realm(realm_delta)` (`±1`) on `SCRIPT_REALM_PREV`/`SCRIPT_REALM_NEXT` instead of `page_realms` (`crates/jx2-screens/src/login.rs:645`, `TODO(FEAT-23-STAGE2)` at `:644`).
   - `LoginScreen::handle_mini_keyboard_click` (`login.rs:1208`, `TODO(FEAT-23-STAGE2)` at `:1208`) has 0 production callers, while the mini-keyboard overlay is drawn at `login.rs:215-216`.
2. **Legacy `KUiSelServer` paging (`observed`):**
   - `BtnNextPage` (`+0x1304`) advances `cur_page` when `(cur_page + 1) * page_size < total_count`.
   - `BtnPreviousPage` (`+0x1578`) decrements `cur_page` when `cur_page > 0`.
3. **Rust wiring contract:** dispatch `BtnNextPage`/`BtnPreviousPage` on `LEGACY_REALM_SELECT_HASH` to `page_realms` (keep keyboard arrows on `step_realm`); forward `MouseDown(Left)` when `is_mini_keyboard_open()` to `handle_mini_keyboard_click` before `shell.handle_with`.

---

## 3. `KUiConnectInfo` (`0x00659a40..0x0065b2b0`)

**Confidence:** `observed` (`objdump` + Rule 8 ASCII/UTF-16LE scan + Rust source anchors).

1. **Partially Confirmed:**
   - `ConnectInfoStage::AccountAction` (`crates/jx2-screens/src/connect_info.rs:163-167`, `TODO(FEAT-23-STAGE2)` at `:163`) and `SCRIPT_CONNECT_INFO_{UNLOCK,ACTIVE,CONTINUE,WEB}` (`connect_info.rs:18-21`) have 0 production handlers in `host.rs` (`host.rs:5378-5389` only handles `CONFIRM`/`CANCEL`/`DEL_ROLE`/`CANCEL_DEL_ROLE`; `host.rs:11117-11133` only constructs `ConnectInfoStage::Error`).
   - Legacy `KUiConnectInfo` (`0x00659a40..0x0065b2b0`) has `ContinueBtn` (`0x0065a89c`) and `BtnActive` (`0x0065a8ca`), which dispatch to `0x0065af50`, `0x0065a5a0`, `0x006599f0`, and `ShellExecute` (`0x0065b0bb`).
2. **Refuted widget scope (Rule 8 double-checked ASCII + UTF-16LE):**
   - `WebBtn` and `ActiveCountUrl` have **0 hits** in `z_unpacked.exe`.
   - `BtnUnlock` (`0x008926bc`) belongs to item protection (`R-08B`), not `KUiConnectInfo`.
3. **Rust wiring contract:** construct `ConnectInfoStage::AccountAction` on account-lock (`0x0b`) / activation (`0x0a`) auth failures in `host.rs:11117-11133`, and dispatch `SCRIPT_CONNECT_INFO_{CONTINUE,ACTIVE,UNLOCK,WEB}` in `host.rs:5378-5389` (URL open / retry / return to login).

---

## 4. `KUiSelPlayer` & `KUiNewPlayer`

**Confidence:** `observed` (`objdump` + Rust source anchors).

1. **Confirmed orphans (Partially Confirmed claim):**
   - `SCRIPT_ROLE_TRANSFER` (`crates/jx2-screens/src/role_select.rs:47, 474`; legacy `KUiSelPlayer` `Transfer` `+0x2bd4` at `0x0065ea10`, gated by `TransferMinLevel`/`TransferMaxLevel`) is unhandled in `host.rs:5346-5377`.
   - `update_hover` (`role_select.rs:433-472`, legacy `ImgHover` `+0x4d20` at `0x0065ea3e`) is never invoked from pre-world `MouseMove` (`host.rs:5244-5275`).
2. **Non-legacy scaffolding to prune:**
   - Legacy `KUiNewPlayer` (`0x0065bfb0..0x0065cd00`, layout hash `0xa88348cf`) has **no** City or Appearance controls.
   - `C2S 0x21` (create role) sends `[0x21, body_type, 0, 0, name..., 0]`; the city and appearance bytes are always `0`.
   - Therefore `set_create_city` (`role_select.rs:404`) and `set_create_appearance` (`role_select.rs:409`) with `TODO(FEAT-23-STAGE2)` at `:403, :408` are dead non-legacy scaffolding to remove (update `system_huds_parity_tests.rs:426-427`).

---

## 5. `KUiFightSkill`, `KUiLiveSkill`, `KUiQuickBar`, `KUiBookAppendix`

**Confidence:** `observed` (`objdump` + Rust source anchors).

1. **Confirmed (`23` `TODO(FEAT-23-STAGE2)` / `23` `#[allow(dead_code)]` in `crates/jx2-screens/src/host/skill_screen.rs`), all with 0 production callers in `host.rs`:**
   - **`BGBtn_10` / `BGBtn_11`:** scripts `SCRIPT_F5_BGBTN_10` / `SCRIPT_F5_BGBTN_11` bound at `skill_screen.rs:672-673`; `F5BgBtnInfo` and `resolve_f5_bg_btn_info` (`skill_screen.rs:1153-1226`) resolve owning `SkillBox_*` skills and `F5_INFO_HASH` (`0x4A58_3524`) learning details.
   - **QuickBar expand/lock:** legacy `BtnMainExpand` (`+0x778`) sets `[+0x9ef4] = 1` and shows `SubBar` at `0x0067a4d8..0x0067a512`; `BarUnlock` / `BarLock` (`+0x550` / `+0x324`) toggle `[+0x77c]` at `0x006797f7..0x00679846`. Rust helpers: `quickbar_expanded`/`quickbar_locked` (`skill_screen.rs:1138-1141`), `sync_legacy_quickbar_state` (`:1274`), `toggle_legacy_quickbar_expand` (`:1315`), `set_legacy_quickbar_locked` (`:1326`), `legacy_quickbar_subbar_slot_rects` (`:1337`), and `host.rs:1797` `legacy_quickbar_slot_at`.
   - **`LiveSkillRecipeOpen`:** `resolve_live_skill_recipe_open` (`skill_screen.rs:1229-1270`) for `TabPage_1_btnBaseSkill1` / `TabPage_1_btnSkill1..4`.
   - **Standalone `KUiBookAppendix`:** hash `LEGACY_BOOK_APPENDIX_HASH = 0xe462_7a9b` (`\ui\第三版\m秘笈附页.ini`, loaded inside `KUiSkillTree` at `0x0070511c`); `prepare_legacy_book_appendix_layout` (`:3882`), `BookAppendixUiState` (`:3904`), `bind_legacy_book_appendix_widgets` (`:3936`), `handle_book_appendix_script` (`:4008`), `draw_legacy_book_appendix_overlay` (`:4070`), and `SCRIPT_BOOK_APPENDIX_*` (`:67-80`).
2. **Rust wiring contract:** dispatch `SCRIPT_F5_BGBTN_10/11` -> `resolve_f5_bg_btn_info` -> open `F5_INFO_HASH`; dispatch `SCRIPT_QB_EXPAND`/`SCRIPT_QB_LOCK`/`SCRIPT_QB_UNLOCK` -> toggle/sync + hit-test visible `SubBar` slots in `legacy_quickbar_slot_at` while enforcing `quickbar_locked` to block drag-out/rebind (activation still allowed); bind distinct `TabPage_1_btn*` scripts -> `resolve_live_skill_recipe_open`; load/bind/trigger/dispatch/draw `LEGACY_BOOK_APPENDIX_HASH` in `host.rs` with mutations routed through `GameSession` (`C2sBookPractice` where applicable).

---

## 6. F3 (`KUiPlayerInfoFrame`) & F4 (`KUiInventory` / `KUiExBag`)

**Confidence:** `observed` (`objdump` + Rust source anchors).

1. **Path & carry-cap corrections (Partially Confirmed claim):**
   - Real file is `crates/jx2-ui/src/item_screen.rs` (not `jx2-screens`).
   - `TxtWeight` at `item_screen.rs:2088` formats `"{carry_weight}/?"` (`TODO(FEAT-23-STAGE2)`). Max carry cap comes from local player `attr[0x17]` (`S2C 0x34` tag `0x40`, already synced at `crates/jx2-world/src/sync.rs:841`), **not** `S2C 0x33/0x04`.
   - `TASK-21-19` exposes `GameSession::carry_weight_pct()` using the same `attr[0x17]` accessor; `TASK-14-11` shares it for `TxtWeight`.
2. **Confirmed `R-04` gaps:**
   - `BtnHelp` disabled/scriptless (`None`) on F3 (`item_screen.rs:673-674`), F3 Tab 3 (`:921-927`), F4 (`:1042-1045`), and F4 Ext-Bag (`:1088-1090`) — wire `"Open([[help]])"`.
   - F4 `TxtWeight` max carry cap from `attr[0x17]` (`item_screen.rs:2088`).
   - F4 Ext-Bag (`0x0fd2045a`) `BtnPrevPage` / `BtnNextPage` / `TxtPageIndex` (`item_screen.rs:1088-1093, 3864-3880`) — bind scripts, track page `0..ext_bag_pages`, render `TxtPageIndex`, shift ext-bag rows per page matching legacy `KUiExBag` (`0x006ff005..0x006ff058`).
3. **Intentionally hidden / deferred:**
   - Template/3D-anchor sections (`AddAttrBtns`, `RoleImg`, `TxtWeight` static placeholder, etc.) are intentionally hidden for custom overlay rendering.
   - `BtnInfoPad_5` is unused in legacy 5-tab `KUiPlayerInfoFrame` (`0x007068e0..0x00706958`).
   - `BtnSeparateItem` (`storage.rs`) and `BtnForceUnlock`/`BtnItemUnlocking` (`item_protection.rs`) belong to `R-08B`.

---

## 7. Workspace `TODO(FEAT-23-STAGE2)` 129-Marker Ownership Partition

**Confidence:** `observed` (workspace scan of `crates/**/*.rs` at `d8ae68b`).

- **Claim 7 refuted as stated:** `crates/jx2-screens/src/host.rs` and `crates/jx2-app/src/game_session.rs` contain **0** direct `TODO(FEAT-23-STAGE2)` or `#[allow(dead_code)]` markers.
- Total workspace `TODO(FEAT-23-STAGE2)` markers: **129** = **32** `R-04`-owned + **11** already tasked by `R-01..R-03` + **86** owned by `R-05A..R-18B`.

| File | Count | Owner |
| :--- | :---: | :--- |
| `crates/jx2-screens/src/host/skill_screen.rs` | 23 | **R-04** (`TASK-13-20`) |
| `crates/jx2-screens/src/role_select.rs` | 4 | **R-04** (`TASK-15-33`) |
| `crates/jx2-screens/src/login.rs` | 2 | **R-04** (`TASK-15-33`) |
| `crates/jx2-screens/src/options.rs` | 1 | **R-04** (`TASK-15-33`) |
| `crates/jx2-screens/src/connect_info.rs` | 1 | **R-04** (`TASK-15-33`) |
| `crates/jx2-ui/src/item_screen.rs` | 1 | **R-04** (`TASK-14-11`) |
| `crates/jx2-app/src/news_and_sysmsg.rs` | 2 | `R-03` (`TASK-16-07`) |
| `crates/jx2-app/src/npc_dialog.rs` | 5 | `R-03` (`TASK-15-32`) |
| `crates/jx2-app/src/npc_dialog.rs` (line 205 speaker/portrait) | 1 | `R-13` / `R-05A` |
| `crates/jx2-screens/src/host/alerts.rs` (line 310) | 1 | `R-03` (`TASK-15-31`) |
| `crates/jx2-screens/src/host/alerts.rs` (line 21) | 1 | `R-05A` |
| `crates/jx2-screens/src/host/help.rs` (line 353) | 1 | `R-03` (`TASK-15-31`) |
| `crates/jx2-screens/src/host/help.rs` (line 19) | 1 | `R-05A` |
| `crates/jx2-screens/src/host/world_huds.rs` | 2 | `R-02` (`TASK-15-27` / `TASK-15-28`) |
| `crates/jx2-screens/src/world_map.rs` | 11 | `R-14` |
| `crates/jx2-screens/src/npc_dialog_panel.rs` | 9 | `R-05A` / `R-13` |
| `crates/jx2-screens/src/host/quest_log.rs` | 9 | `R-13` |
| `crates/jx2-screens/src/host/party.rs` | 6 | `R-12B` |
| `crates/jx2-screens/src/host/arena.rs` | 6 | `R-06B` (1) / `R-18B` (5) |
| `crates/jx2-screens/src/minimap.rs` | 5 | `R-14` |
| `crates/jx2-screens/src/host/chat.rs` | 4 | `R-12A` |
| `crates/jx2-app/src/automation.rs` | 4 | `R-13` |
| `crates/jx2-social/src/friends.rs` | 3 | `R-12A` |
| `crates/jx2-screens/src/host/player_interact.rs` | 3 | `R-12B` |
| `crates/jx2-social/src/guild.rs` | 3 | `R-12B` |
| `crates/jx2-screens/src/host/bounty.rs` | 3 | `R-06B` (2) / `R-12A` (1) |
| `crates/jx2-screens/src/host/storage.rs` | 2 | `R-08B` |
| `crates/jx2-screens/src/host/trade.rs` | 2 | `R-08B` |
| `crates/jx2-combat/src/roster.rs` | 1 | `R-09` |
| `crates/jx2-combat/src/cooldown.rs` | 1 | `R-09` |
| `crates/jx2-combat/src/missile/engine.rs` | 1 | `R-09` |
| `crates/jx2-combat/src/status.rs` | 1 | `R-09` |
| `crates/jx2-social/src/mail.rs` | 1 | `R-12A` |
| `crates/jx2-social/src/party.rs` | 1 | `R-12B` |
| `crates/jx2-screens/src/host/guild.rs` | 1 | `R-12B` |
| `crates/jx2-screens/src/host/friends.rs` | 1 | `R-12A` |
| `crates/jx2-screens/src/host/mail.rs` | 1 | `R-12A` |
| `crates/jx2-screens/src/host/item_protection.rs` | 1 | `R-08B` |
| `crates/jx2-screens/src/host/shop.rs` | 1 | `R-08B` |
| `crates/jx2-screens/src/audio_director.rs` | 1 | `R-16B` |
| `crates/jx2-screens/src/host/battlefield.rs` | 1 | `R-07` / `R-15A` |

---

## Addendum (2026-12-18)

**Confidence:** `observed` (`z_unpacked.exe` SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`, `objdump -d -M intel`).

- **`KUiBookAppendix` (`0xe4627a9b`, `m秘笈附页.ini`) trigger lifecycle inside `KUiSkillTree`:**
  - `KUiBookAppendix::OpenWindow` (`0x007058d0`, allocating `0x3650` bytes and calling `0x00705640 -> 0x007050c0` with `"m秘笈附页.ini"` at `0x00896534`) has a single caller: `KUiSkillTree::Initialize` at `0x00705aba`. The instance pointer is stored at `KUiSkillTree+0xcd1c` (`0x00705abf`), attached via `AddChild` (`0x00705ad1`), and hidden initially (`[edx+0x34]` at `0x00705aeb`).
  - `KUiSkillTree::SwitchPage(int nPage)` (`0x007048b0..0x007048ef`) compares `nPage == 2` (`0x007048c3`, F5 Tab 2 `KUiBook`): on Tab 2 it calls `Show()` (`[eax+0x30]` at `0x007048d5`) and refreshes `[eax+0x04]` (`0x007048ed`); on Tabs `0`, `1`, or `3` it calls `Hide()` (`[eax+0x34]` at `0x007048ea`).
  - `KUiSkillTree::CloseWindow(bool bDestroy)` (`0x00705560..0x00705596`) closes `KUiBookAppendix` (`call 0x00705060` at `0x00705578`) whenever F5 closes.
  - There is no standalone `BtnAppendix` / `BtnBookAppendix` button in `0xe6150d9f` (`\ui\第三版\秘笈.ini`); visibility is driven by F5 Tab 2 switching and F5 closing.

---

## Addendum (2026-12-27) — TASK-14-11-02 pre-existing scoped test failures decision

**Task:** TASK-14-11-02 (Wire F4 Ext-Bag `0x0fd2045a` paging).
**Decision type:** Non-critical (Coordinator auto-selected recommended option per batch workflow).

- **Context:** TASK-14-11-02 `Done when` requires `cargo test -p jx2-screens --lib --test item_screen_ext_bag_tests --test item_screens_tests --test pak_skin_atlas_tests --test character_progression_parity_tests`. On `feat/TASK-14-11-02`, the task's owned tests pass (`jx2-ui --lib`: 156 passed; `jx2-screens --lib`: 153 passed; `item_screen_ext_bag_tests`: 2 passed; `character_progression_parity_tests`: 4 passed; `item_screens_tests`: 7/8 passed; `pak_skin_atlas_tests`: 5/7 passed), with 3 failures in unrelated tests:
  - `item_screens_tests::f4_consumable_use_reconciles_server_inventory` (`crates/jx2-screens/tests/item_screens_tests.rs:1810`: `assertion failed: encode_outbound(&mut host).is_empty()` for `equip_key`).
  - `pak_skin_atlas_tests::legacy_scr01_02_10_bindings_interactions_and_screenshot_gate` (`0xfb1b47c4 must have SelRole as single root`, left: 2, right: 1).
  - `pak_skin_atlas_tests::legacy_scr09_12_bindings_interactions_and_screenshot_gate` (`Unsupported Tab0/BtnTongAgent must have WidgetFlags::DISABLED`).
- **Verification:** All 3 failures were reproduced identically on clean `main` (`c6d40011`) with the task changes temporarily stashed, confirming they are pre-existing base failures unrelated to F4 Ext-Bag paging.
- **Choice:** Accept scoped verification for TASK-14-11-02 as passing for the task's owned behavior and leave the 3 pre-existing unrelated base failures untouched.
- **Alternatives considered:**
  1. Fix the 3 pre-existing failures inside TASK-14-11-02 — rejected: unrelated modules (`item_screens_tests` right-click equip admission, `SelRole` PAK roots, `Tab0/BtnTongAgent` disabled flag), out of scope and violates `Do NOT touch` / scope boundary.
  2. Block or skip TASK-14-11-02 — rejected: task behavior is fully verified by passing new and affected scoped tests, and the 3 failures predate this task on `main`.
- **Rationale:** Keep the task diff scoped to F4 Ext-Bag paging for clean reviewability; pre-existing base failures belong to their owning tasks/fixes.

## Addendum (2026-12-28) TASK-13-20-03

The user selected the main-derived branch `feat/TASK-13-20-03` for this task, superseding the shared feature branch in the original preflight. The six F5 close anchors remain identifiable by symbol despite shifted line numbers. The separate `F5_INFO_HASH` cleanup on player identity changes leaves F5 open, so it also leaves the appendix open.

The host test `book_appendix_opens_on_f5_tab2_draws_handles_scripts_and_closes` uses a synthetic panel with visible close and new-slot buttons to exercise both scripts. The shipped layout omits the close button and hides the new slot. `real_pak_book_appendix_bind_script_and_overlay_preserve_controls` covers the original layout. Only AddPoint requests a `C2sNotify::book_add_point` through `GameSession`. Other controls use local state.
