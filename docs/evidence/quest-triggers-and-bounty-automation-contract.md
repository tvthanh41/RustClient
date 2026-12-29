# Evidence: Quest Triggers, Bounty/Activity Tables, NPC Dialog Seams & Client Automation Contract (`R-13`)

- **Date:** `2026-12-16`
- **Sources:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`19,681,280` bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`), `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` (`settings.pak`, `settings_c.pak`, `shiina.pak`, `update_c.pak`, `ui.pak`), RustClient workspace @ `479b778` (`feat/FEAT-23-full-legacy-parity`)
- **Confidence:** `observed` (disassembly of `z_unpacked.exe`, PAK hash/row verification via `PACK`/`EOPI` + method `0x2000_0000` Kingsoft 8-bit UCL NRV2B, and Rust workspace source scans); `derived` for task boundary assignments
- **Reproduce:** See §8 PowerShell + `objdump` + PAK verification commands
- **Used by:** `R-13`, `TASK-16-09-01`, `TASK-16-09-02`, `TASK-18-10`, `TASK-15-44-01..04`

---

## Claim Validation Summary (`R-13`)

| Claim | Verdict | Key evidence anchors |
| :--- | :--- | :--- |
| 1 — `QuestTriggerTables` (`trigger.rs:257-559`, 5 `\settings\trigger\*.txt`) has 0 production callers | **Confirmed** | 0 production callers in `crates/` (tests only in `quest_catalog_tests.rs:463,526`); legacy loader `0x004bb180` (called from `0x00472c8a`) loads all 5 tables at `0x004bb188..0x004bb1bc` |
| 2 — `QuestStore::project_acceptable_quests` & `KUiTaskCan` have 0 production callers and check only `"Lv"` | **Confirmed** | `store.rs:263-329` (0 prod callers; `:285` checks only `cond.kind.eq_ignore_ascii_case("Lv")`); `host/quest_log.rs:326,344-385` (0 prod callers; `bind_legacy_quest_log_widgets` `:297-306` hides all 6 `KUiTaskCan` widgets); `gtask_condition.txt` (`0x0f584165`, 48,180 B, loader `0x004c0fc3`) has **14 real `Type` values** |
| 3 — `set_task_value_checked`, `clear_by_period`, `apply_recycle_version`, `GTaskDialogEntry`, `TaskEventEntry::can_share`, F11 `SCRIPT_QUEST_*` orphaned | **Partially Confirmed** | Checked mutations & F11 `SCRIPT_QUEST_*` confirmed orphaned; `GTaskDialogEntry` is **partially live** (`description` + `get_talk.first()` read in prod; only `finish_talk` & `get_talk[1..]` unread); `TaskEventEntry::can_share` **Refuted as client gap** (`task_event.txt`/`CanShare` 0 hits in `z_unpacked.exe`) |
| 4 — `npc_dialog.rs` helpers & `KUiCountDown` `0x9d3133c1` orphaned | **Confirmed (mostly already tasked; 2 untasked seams)** | Countdown helpers -> `R-03` `TASK-15-32`; `KUiCountDown` -> `R-05A` `TASK-15-34`; `open_talk_extended` -> `R-03` `TASK-16-07`. **Untasked:** `[NpcPic]`/`[ImgHead]` talk portrait (`0x6c932e86`/`0x9e4a9744`; `sync_talk_portrait_widget` `npc_dialog_panel.rs:967`) and `open_say_extended` (`C2S 0x65`, `npc_dialog.rs:174` / `game_session.rs:2503`) + dead duplicate `build_random_task_callback` (`:300`) |
| 5 — `host/bounty.rs` Killer/MonthlyGoals/Dice unreachable; `WantedBoss`/`RollAItem` `RawUnknown`; 4 unreferenced tables | **Partially Confirmed** | Overlaps already tasked (`TASK-15-31`, `TASK-15-37`, `TASK-05-19`/`20`); **untasked:** `"DiceWeave"` (`0x008fbba0[0x15]`) missing from `script_bridge.rs:291-299`, `#[cfg(test)]`-gated `active_bounty_id`/`active_roll_id`/`active_roll_item_id` setters (`bounty.rs:306-314`), `C2S 0x6a` (`0x00559360`, 6 subs `0x00..=0x05`)/`0x52`/`0x55/0x09` UI payload wiring. All **4 tables verified present** (`large_msg_info.txt` path corrected to `\settings\datacfg\large_msg_info.txt` `0x0d9c3283`) |
| 6 — `automation.rs` `evaluate_auto_buff` & `evaluate_auto_pickup` unwired; no auto-skill rotation or anti-autoplay | **Partially Confirmed** | Auto-buff (`automation.rs:88-102`) & auto-pickup (`:107-134`) confirmed 0 prod callers (`game_session.rs:1520-1648` handles HP/MP/target only; `/auto` `script_bridge.rs:504-559` omits buff/pickup); `U-18-3` resolved (`:1510-1518`). Auto-skill rotation **Refuted as legacy gap** (`client-automation-and-pickup-seam.md` §1). Anti-autoplay (`C2S 0x49`) owned by `R-18A` |

---

## 1. Claim 1 — `QuestTriggerTables` & 5 `\settings\trigger\*.txt` Tables (Observed)

- `QuestTriggerTables` (`crates/jx2-quest/src/trigger.rs:257-559`) has **0 production callers** in `crates/` (referenced only by `quest_catalog_tests.rs:463,526`; `GameSession` loads only `QuestCatalog` + `ClientTriggerTable`).
- Legacy `z_unpacked.exe` loader at `0x004bb180` (called from `0x00472c8a`) loads all 5 tables via references at `0x004bb188..0x004bb1bc`:

| Path | Hash | Size | Archive |
| :--- | :--- | ---: | :--- |
| `\settings\trigger\command.txt` | `0x765c2cfe` | 25,834 B | `settings/settings_c/shiina.pak` |
| `\settings\trigger\kill.txt` | `0xe1546d4b` | 32,998 B | `settings/settings_c/shiina/update_c.pak` |
| `\settings\trigger\log.txt` | `0x2a9d9771` | 2,439 B | `settings/settings_c/shiina.pak` |
| `\settings\trigger\rect.txt` | `0x6ec029f3` | 9,922 / 10,036 B | `settings/settings_c/shiina/update_c.pak` |
| `\settings\trigger\time.txt` | `0xc87ee725` | 4,948 B | `settings/settings_c/shiina.pak` |

---

## 2. Claim 2 — `project_acceptable_quests`, `KUiTaskCan` & 14-Type `gtask_condition.txt` (Observed)

- `QuestStore::project_acceptable_quests` (`crates/jx2-quest/src/store.rs:263-329`): **0 production callers**; line `:285` checks **only** `cond.kind.eq_ignore_ascii_case("Lv")`.
- `KUiTaskCan` helpers (`crates/jx2-screens/src/host/quest_log.rs:326, 344-385`): **0 production callers**; `bind_legacy_quest_log_widgets` (`:297-306`) explicitly hides all 6 `KUiTaskCan` widgets.
- Legacy `settings_c.pak:\settings\gtask\gtask_condition.txt` (`0x0f584165`, 48,180 B, loader `0x004c0fc3`):
  - Header: `Condition_ID | Type | Value_1..Value_6 | Remark`
  - **14 real `Type` (`col[1]`) values** (plus 1 Vietnamese descriptive row `'Loại'`):

| `Type` | Row count |
| :--- | ---: |
| `Item` | 293 |
| `Killer` | 240 |
| `Tv` | 72 |
| `TaskID` | 25 |
| `Lv` | 16 |
| `Script` | 5 |
| `Meridian` | 4 |
| `Sex` | 2 |
| `Reborn` | 2 |
| `Money` | 2 |
| `ExTask` | 1 |
| `CheckPlayerRoute` | 1 |
| `Exp` | 1 |
| `JunGong` | 1 |

---

## 3. Claim 3 — Orphaned Quest Helpers, `GTaskDialogEntry`, `TaskEventEntry::can_share` & F11 `SCRIPT_QUEST_*` (Observed)

1. **Checked task-value mutations confirmed orphaned:**
   - `set_task_value_checked` (`crates/jx2-quest/src/store.rs:68-102`), `clear_by_period` (`:105-121`), `apply_recycle_version` (`:124-139`) have **0 production callers** (`game_session.rs:4945` calls unchecked `set_task_value`).
   - Legacy `KPlayerTask::SetSaveVal` (`0x00446900`, callers `0x446b30`, `0x48bbd3`, `0x48c476`, `0x53d274`) enforces bounds `< 0x10000`, `AccessCode` (`0x446b40` + `0x446f10`), and `ClientModify` (`0x446e80`) client-side using `\settings\player\taskid_status.txt` (`0x9fe063f4`, loaded at `0x00446c4b`).
2. **`GTaskDialogEntry` partially live (refutes "fully orphaned"):**
   - Source table: `gtask_dialog.txt` (`0x12ce973c`, loader `0x004c3ccb`).
   - `gtask_description` (`crates/jx2-quest/src/catalog.rs:918-931`) and `gtask_matches_progress` (`crates/jx2-quest/src/store.rs:563-566`) **do read** `description` and `get_talk.first()` in production.
   - Only `finish_talk` (`crates/jx2-quest/src/catalog.rs:90`) and `get_talk[1..]` have **0 production readers**.
3. **`TaskEventEntry::can_share` refuted as client gap:**
   - `task_event.txt` and `CanShare` have **0 hits** in `z_unpacked.exe` (server/legacy table only; no client quest-sharing UI or consumer). Do not add a quest-sharing feature to the client.
4. **F11 `SCRIPT_QUEST_*` confirmed orphaned:**
   - All 6 bound buttons (`SCRIPT_QUEST_HELP`, `DETAIL_SCROLL_UP`, `DETAIL_SCROLL_DOWN`, `SCROLL_INDEX`, `LIST_SCROLL`, `STEP_SCROLL` at `crates/jx2-screens/src/host/quest_log.rs:26-37, 272-281`) and `QuestLogUiState::{toggle_help, toggle_acceptable_tab, step_detail_scroll, reset_detail_scroll}` (`:320-341`) have **0 callers** in `crates/jx2-screens/src/host.rs`.

---

## 4. Claim 4 — `npc_dialog.rs`, `KUiCountDown` & Untasked Portrait / Extended-Say Seams (Observed)

### 4.1 Already Tasked (Do Not Duplicate)

| Seam | Owner task |
| :--- | :--- |
| Countdown helpers (`remaining_ms`, `tick_countdown`, `confirm_countdown_choice`, `cancel_countdown_local`) | `R-03` `TASK-15-32` |
| `KUiCountDown` real layout (`0x9d3133c1`) | `R-05A` `TASK-15-34` |
| `open_talk_extended` (`b_callback`, `dw_param`, `speaker`, `portrait`) in `game_session.rs` | `R-03` `TASK-16-07` |

### 4.2 Untasked Seam #1 — Talk Portrait Widgets (`[NpcPic]` / `[ImgHead]`)

- Both `\ui\第三版\提示.ini` (`0x6c932e86`) and `\ui\第三版\提示2.ini` (`0x9e4a9744`) contain `[NpcPic]` and `[ImgHead]` portrait widgets.
- `npc_dialog_panel::sync_talk_portrait_widget` (`crates/jx2-screens/src/npc_dialog_panel.rs:967`) and `talk_portrait_spr` / `talk_speaker_npc_id` have **0 production callers** (not covered by `TASK-16-07`).

### 4.3 Untasked Seam #2 — Extended `Say` (`C2S 0x65`) & Dead Duplicate `build_random_task_callback`

- `open_say_extended` (`crates/jx2-app/src/npc_dialog.rs:174`) and `GameSession::open_extended_say_dialog` (`crates/jx2-app/src/game_session.rs:2503`) have **0 production callers**.
- Wire path for extended `Say` reply `C2S 0x65` (`PlayerSelectResult`): client wrapper `0x004f6000 -> 0x0050cc20`; typed codec handed off by `R-06B` `TASK-05-20`.
- Duplicate orphaned `build_random_task_callback` (`crates/jx2-app/src/npc_dialog.rs:300`) has **0 production callers**; `send_random_task_callback` IS live-wired at `bounty.rs:438`.

---

## 5. Claim 5 — `host/bounty.rs`, `WantedBoss`/`RollAItem` & 4 Unreferenced Config Tables (Observed)

### 5.1 Overlaps Already Tasked

| Seam | Owner task |
| :--- | :--- |
| Fabricated `on_open_ui 0x001a` removal & `YunBiao`/`S2C 0x33`/`0x17` routing | `R-03` `TASK-15-31` |
| Synthetic overlay removal on 4 present INIs (`0xe925_94e2`, `0x10cf_3152`, `0x3d74_8f3b`, `0x8679_bd61`) & Rule-8 absence of 4 Killer/DiceWeaveBingo INIs | `R-05A` `TASK-15-37` |
| Raw `C2S 0x6a` / `0x52` typed codecs | `R-06B` `TASK-05-19` |

### 5.2 Untasked Reachability & Payload Gaps

- `"DiceWeave"` (`0x008fbba0[0x15]`) is missing from `crates/jx2-screens/src/script_bridge.rs:291-299`.
- `BountyUiState` `active_bounty_id` / `active_roll_id` / `active_roll_item_id` setters (`crates/jx2-screens/src/host/bounty.rs:306-314`) are gated with `#[cfg(test)]` and have no live S2C writers.
- `C2S 0x6a` (`0x00559360`, caller `0x0041d3e6`, 6 sub-opcodes `0x00..=0x05`), `C2S 0x52` (`RollAItem`), and `C2S 0x55/0x09` (`mg_GetTaskAward`) lack live UI payload wiring.

### 5.3 4 Unreferenced Config Tables — Verified Present in Binary & PAKs

| Path | Hash | Size | Lines | Loader / Consumer VA | Columns |
| :--- | :--- | ---: | ---: | :--- | :--- |
| `\settings\online\monthly_goals\task_main.txt` | `0xff7b5864` | 26,087 B | 130 | `0x0073a1c1` (inside `KUiMonthlyGoals`) | `TaskIndex, TaskType, Title, TaskDes, IsGet, IsFinished, IsAwarded, NeedRoom, Award1..` |
| `\settings\activity_interface\activity_interface_condition.txt` | `0x605164bc` | 36,113 B | 544 | Loader `0x00428df0`; callers `0x428e80`, `0x428ffd`, `0x42901e` | `ID, ConditionDes, Comment, Type, Value1..Value5` |
| `\settings\pop\pop_family.txt` | `0x204ae9fc` | 60 B | 3 | `0x0069cdcc` | `ID, Name, Mother` |
| `\settings\pop\pop_data.txt` | `0xd942d96c` | 212 B | 8 | `0x0069cf4c` | `ID, TaskID, Name, Mother, Rwxxxx` |
| `\settings\datacfg\large_msg_info.txt` | `0x0d9c3283` | 9,242 B | 11 | Loader `0x00447030`; caller `0x0040456d` | `msg_id, pre_msg_id, next_msg_id, msg_info` |

- **Path correction:** catalog `\settings\large_msg_info.txt` (`0x74f128f2`) is absent from all PAKs; the canonical path is `\settings\datacfg\large_msg_info.txt` (`0x0d9c3283`).

---

## 6. Claim 6 — `automation.rs` & `step_automation` (Observed)

1. **Confirmed unwired:**
   - `evaluate_auto_buff` (`crates/jx2-app/src/automation.rs:88-102`) and `evaluate_auto_pickup` (`:107-134`) have **0 production callers**.
   - `GameSession::step_automation` (`crates/jx2-app/src/game_session.rs:1520-1648`) handles only auto-HP, auto-MP, and auto-target.
   - `/auto` command parsing in `crates/jx2-screens/src/script_bridge.rs:504-559` omits `buff` and `pickup`.
   - `U-18-3` (`KObj` sync + `find_nearest_pickable` / `request_pick_obj` at `game_session.rs:1510-1518`) is already resolved.
2. **Auto-skill rotation refuted as legacy client parity gap:**
   - `client-automation-and-pickup-seam.md` §1 already proved across 29 binaries that the legacy client has 0 built-in auto-attack/skill-rotation bot (`Open("neigua")` at `0x0064bfe7` is a dead stub; `autovl2.exe` is external).
3. **Anti-autoplay out of scope:**
   - `C2S 0x49` / `KUiAntiPlug` / `f反外挂.ini` is owned by `R-18A`.

---

## 7. Overlap Deduplication Matrix & Output Tasks

| Domain | Already owned by | Remaining R-13 output task |
| :--- | :--- | :--- |
| `S2C 0x28`/`0x7c` dispatcher, `OpenUiSync`, `KUiCountDown` state, synthetic overlays | `R-03` (`TASK-15-31`, `TASK-15-32`, `TASK-16-07`), `R-05A` (`TASK-15-34`, `TASK-15-37`) | — |
| Raw `C2S 0x6a`/`0x52`/`0x65` codecs | `R-06B` (`TASK-05-19`, `TASK-05-20`) | — |
| Anti-autoplay (`C2S 0x49` / `KUiAntiPlug`) | `R-18A` | — |
| Quest triggers, 14-type `gtask_condition`, checked task values, 4 config tables, `C2S 0x65` extended `Say` | — | **`TASK-16-09-01`** (evaluator & config tables), **`TASK-16-09-02`** (triggers, checked values, `C2S 0x65` in `GameSession`) (`FEAT-16`) |
| Auto-buff & auto-pickup wiring + `/auto` sub-toggles | — | **`TASK-18-10`** (`FEAT-18`) |
| F11 `KUiTaskCan` & `SCRIPT_QUEST_*`, talk portrait binding, `"DiceWeave"`/bounty/roll payloads, `KUiPopFrame`/`KUiLargeMsg` | — | **`TASK-15-44-01`** (F11 `KUiTaskCan`/`SCRIPT_QUEST_*`), **`TASK-15-44-02`** (talk portrait), **`TASK-15-44-03`** (`"DiceWeave"`/bounty/roll/monthly goals), **`TASK-15-44-04`** (`KUiPopFrame`/`KUiLargeMsg`) (`FEAT-15`) |

---

## 8. Reproduction Commands

Run from the repository root in PowerShell:

```powershell
# 1. Pin binary digest
(Get-FileHash "$env:TEMP\z_unpacked.exe" -Algorithm SHA256).Hash

# 2. Verify quest trigger loader & gtask_condition loader
objdump -d -M intel --start-address=0x004bb180 --stop-address=0x004bb1d0 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x004c0fc3 --stop-address=0x004c1040 "$env:TEMP\z_unpacked.exe"

# 3. Verify SetSaveVal bounds/AccessCode/ClientModify
objdump -d -M intel --start-address=0x00446900 --stop-address=0x00446f30 "$env:TEMP\z_unpacked.exe"

# 4. Verify C2S 0x6a WantedBoss builder
objdump -d -M intel --start-address=0x00559360 --stop-address=0x00559450 "$env:TEMP\z_unpacked.exe"

# 5. Verify config table loaders (task_main, activity_interface_condition, pop, large_msg_info)
objdump -d -M intel --start-address=0x0073a1c1 --stop-address=0x0073a220 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x00428df0 --stop-address=0x00428e50 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x0069cdcc --stop-address=0x0069ce20 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x00447030 --stop-address=0x00447090 "$env:TEMP\z_unpacked.exe"
```

---

## Addendum (2026-12-25)

Live VFS verification against `D:\Games\Volam\Client-2021-Offline-Original` (`package.ini` mounts `2=update_c.pak` before `3=settings_c.pak`) via `cargo run --quiet -p jx2-vfs --bin pak_hash_audit` and UCL NRV2B extraction identified two corrections/clarifications for §2 and §5.3:

1. **`update_c.pak` shadowing changes active sizes and `activity_interface_condition.txt` line count (§2, §5.3):**
   - `\settings\activity_interface\activity_interface_condition.txt` (`0x605164bc`): selected `update_c.pak` is **`36,329 B`, `548 lines`** (1 header + 9 legend/comment rows + **537 data rows** IDs `1..537` + 1 trailing blank line), shadowing `settings_c.pak` (`36,113 B`, `544 lines` cited in §5.3).
   - `\settings\online\monthly_goals\task_main.txt` (`0xff7b5864`): selected `update_c.pak` is **`26,083 B`, `130 lines`** (1 header + 7 TCVN3 comment rows + 2 blank lines + **120 data rows**), shadowing `settings_c.pak` (`26,087 B`).
   - `\settings\gtask\gtask_condition.txt` (`0x0f584165`): selected `update_c.pak` is **`48,164 B`, `667 lines`** (same 14 `Type` values & counts + 1 `'Lo¹i'` row), shadowing `settings_c.pak` (`48,180 B`).
   - `\settings\player\taskid_status.txt` (`0x9fe063f4`): selected `update_c.pak` is **`114,004 B`, `4,610 lines`** (4,608 data rows; row 2 blank), shadowing `settings_c.pak` (`132,161 B`).
   - `\settings\gtask\gtask_dialog.txt` (`0x12ce973c`): selected `update_c.pak` is **`321,314 B`, `1,108 lines`** (544 `get_talk` + 544 `finish_talk`), shadowing `settings_c.pak` (`321,350 B`).
   - `\settings\large_msg_info.txt` (`0x74f128f2`) re-verified `missing` across all 16 PAKs; `\settings\datacfg\large_msg_info.txt` (`0x0d9c3283`, `9,242 B`, `11 lines`, 10 data rows) is present in both `update_c.pak` (selected) and `settings_c.pak`.

2. **`gtask_condition.txt` (`0x0f584165`) per-`Type` `Value_1..Value_6` column schemas (§2):**
   - `Item` (293): `Value_1=Genre`, `Value_2=Detail`, `Value_3=Particular`, `Value_4=Count`, `Value_5=ItemName` (TCVN3), `Value_6=ProgressFmt` (4-int item key + count, not 2 ints).
   - `Killer` (240): `Value_1=NpcName` (TCVN3 string, e.g. `'Gi¸o ®å'`), `Value_2=Count`, `Value_6=ProgressFmt` (`Value_1` is a string, not an integer ID).
   - `Tv` (72): `Value_1=TaskId`, `Value_2=TargetValue`, `Value_3=OpOrMode` (`'1'`=56, `''`=8, `'3'`=4, `'6'`=2, `'2'`=1, `'5'`=1).
   - `TaskID` (25): `Value_1=TaskId`, `Value_2=RequiredState` (`'1'` in all 25 rows).
   - `Lv` (16): `Value_1=MinLevel`, `Value_2=OptionalRebornCount` (`''`=8, `'5'..'10'`=8).
   - `Script` (5): `Value_1..Value_5` empty, `Value_6=DisplayText` (server-authority only).
   - `Meridian` (4): `Value_1=Level (1..4)`, `Value_2=3`; `Reborn` (2): `Value_1=RebornCount (5..6)`, `Value_2=3`; `Sex` (2): `Value_1=Sex (1|2)`; `Money` (2): `Value_1=Copper (10000000|5000000)`; `Exp` (1): `Value_1=2000000000`; `JunGong` (1): `Value_1=800000`; `CheckPlayerRoute` (1): `Value_1=1`; `ExTask` (1): `Value_1..Value_6` all empty.

3. **Extended `Say` `C2S 0x65` wrapper re-verified live (§4.3):**
   - `objdump -d -M intel --start-address=0x004f6000 --stop-address=0x004f6045` + `0x0050cc20..0x0050cc70` on `z_unpacked.exe` (`83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) confirms `0x004f6028: call 0x50cc20` and `0x0050cc4c: mov BYTE PTR [ebp-0x38], 0x65`.

4. **UI INI widget types, overlaps & `update_c.pak` shadowing for `TASK-15-44` (§2, §4.2, §5.3):**
   - **F11 `KUiTaskCan` (`ui.pak` `0x617a4d01`, `3,976 B`, child page of `0x30cd8627` `任务记事.ini`):** All 5 `Txt*` widgets (`TxtCanBeReceivedTip`, `TxtNoCanBeReceivedTask`, `TxtCanNotBeReceivedTip`, `TxtNoCanNotBeReceivedTask`, `TxtLevelLimitTip`) share the identical template rect `(16, 37, 120, 12)` and overlap `TxtTitleTaskList` `(75, 38, 120, 12)` (`x=[75..136], y=[38..49]`); unhiding them in-place without dynamic Y-repositioning / hiding `TxtTitleTaskList` causes 5-way text collision. `ScrollIndex` `(113, 30, 9, 260)` is untyped (`WndWindow`) and overlaps `ListIndex` `(10, 56, 183, 270)` and `TxtTitleTaskList`. `BtnScrollUp1/Down1/Up2/Down2` and `ListTaskStep_Scroll_Btn` are untyped (`WndWindow`).
   - **NPC talk portrait (`0x6c932e86` `提示.ini` `1,210 B` & `0x9e4a9744` `提示2.ini` `837 B`):** Both are selected from `update_c.pak` (shadowing `ui.pak` `1,185 B` / `812 B`). `[NpcPic]` `(0, -220, 220, 220)` is untyped (`WndWindow`, negative `Top=-220` above `[Main]`); `[ImgHead]` `WndWindow` `(10, -145, 180, 150)` overlaps `[NpcPic]` (`x=[10..190], y=[-145..0]`) and `[Main]` top 5px (`y=[0..5]`).
   - **`KUiPopFrame` (`ui.pak` `0x3c63d8e0`, `2,635 B`):** `[bigBtn]`, `[bigTitle]`, `[popTitle]`, `[popValue]`, `[popBtnPrize]` omit `._WndType` (default `WndWindow`, no `DrawItem::Text` unless promoted); template row widgets `[bigTitle]`/`[popTitle]`/`[popValue]`/`[popProgressBack]`/`[popProgress]` overlap at `Top=58`; `[intTable]` and `[strTable]` are config sections, not widgets; `[popListScroll]` `(257, 38, 15, 300)` overlaps `[btnListScrollUp]` `(257, 25, 15, 15)` and `[btnListScrollDown]` `(257, 317, 15, 15)`.
   - **`KUiLargeMsg` (`ui.pak` `0x75dd6f86`, `1,844 B`):** `[Main]`, `[m_MainBg]`, `[m_txtTitle]`, and `[m_msgDetailInfo]` `(10, 40, 300, 365)` (inside `[m_MainBg]` `(5, 25, 329, 390)`) omit `._WndType`; `[m_btnPreMsg]` `(85, 410, 67, 21)` and `[m_btnNextMsg]` `(188, 410, 67, 21)` are `WndButton` (not `WndLabeledBtn`) with `$Label=Tr­íc` / `$Label=Sau`.
   - **`pop_family.txt` (`0x204ae9fc`, `settings_c.pak`, `60 B`, 3 lines, 2 data rows) & `pop_data.txt` (`0xd942d96c`, `settings_c.pak`, `212 B`, 8 lines, 7 data rows):** TCVN3-encoded; `pop_data.txt` `Rwxxxx` column is populated only on row 1 (`3281 b¾t ®Çu`), empty on rows 2–7. `large_msg_info.txt` (`0x0d9c3283`, `update_c.pak` `9,242 B`, 11 lines, 10 data rows) uses TCVN3 with `<enter/>` and `<color=green>...<color>` tags (standalone IDs `1`, `2`; linked chain `3 <-> 4 <-> ... <-> 10`).

## Addendum (2026-12-29) — TASK-15-44-04 implementation decisions

1. **`m_msgDetailInfo` / `m_txtTitle` shipped flags vs normalizer scope:** Shipped `KUiLargeMsg` (`0x75dd_6f86`) sets `Disable=1` on `[m_txtTitle]` and `.DummyWnd=1` on `[m_msgDetailInfo]`. Per task specification, `prepare_legacy_large_msg_layout` promotes classes (`WndText` with `MultiLine=1` on `m_msgDetailInfo`, `WndLabeledBtn` on `m_btnPreMsg`/`m_btnNextMsg`) and reparents to `Main` without stripping raw INI flags; `bind_large_msg_widgets` binds buttons and `sync_large_msg_screen` writes `$Text` props.
2. **`SCRIPT_LARGE_MSG_HELP` action:** Set to `Open("help")` so `jx2_ui::parse_script` emits `UiAction::OpenScreen("help")`, which `HelpUiState::handle_ui_action` handles (`HelpUiState::handle_ui_action` handles both `UiAction::OpenScreen` and `UiAction::RunScript("Open(...)")` via `parse_open_script_target`; corrected 2026-12-29). `PopLargeMsgUiState::handle_ui_action` intentionally does not intercept it so it reaches `HelpUiState`.
3. **Overlay row clipping and scroll clamp:** `draw_screen_overlay` draws `collect_pop_rows` via `crate::host::enhance::push_overlay_text` clipped to `[main.x .. popListScroll.absolute.x)` below `y = main.y + 40` (keeping clear of `popListScroll` at `x = 257`), showing up to `floor((277 - 18) / 20) = 12` visible rows per page; `SCRIPT_POP_SCROLL_DOWN` clamps `pop_scroll_offset` to `rows.len().saturating_sub(1)` per spec.
4. **Root-relative `Image` normalization before `strip_missing_sprites`:** Shipped `KUiLargeMsg` (`Main`, `m_btnPreMsg`, `m_btnNextMsg`) and several other INIs store relative `Image` paths (`UImage\...` without leading `\`), whereas `PakArchive` keys sprite hashes under root-relative `\UImage\...` (`hash_bytes` converts `/` to `\` and lowercases ASCII, but does not prepend `\`). Without prepending `\` to relative `Image` props in `bind_pop_widgets` / `bind_large_msg_widgets`, `strip_missing_sprites` falsely strips valid button/background sprites (`m_btnPreMsg`, `m_btnNextMsg`, `Main`) and hides leaf buttons, breaking click hit-testing. Choice: prepend a single leading `\` on non-rooted `Image` byte props in memory at bind time before calling `strip_missing_sprites` (alternatives rejected: skipping `strip_missing_sprites` leaves genuinely missing sprites unhandled; modifying shared `minimap::strip_missing_sprites` touches out-of-scope code).
