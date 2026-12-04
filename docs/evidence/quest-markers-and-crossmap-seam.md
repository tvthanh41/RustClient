# Evidence: Quest Catalogs, Abandon (`KUiTaskCancel`), Overhead NPC Markers (`client_trigger.txt`) & Cross-Map `WayOutNPC`/`WayOutScroll`

- **Binaries & Archives:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (`file_offset = VA - 0x00400000`, REA `ev_183a939a2ba44c6ce3835c6390d20e8b4be06819d03a84766c018dd22607c886`)
  - `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin` — `25,399,296` bytes — SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`
  - `D:\Games\Volam\Client-2021-Offline-Original\data\ui.pak` — `7,174,838` bytes — SHA-256 `be00f3ec6cd1674b59cb5860e2f3169358ef3ae92d48e407a7fa7438d9f7444e`
  - `D:\Games\Volam\Client-2021-Offline-Original\data\settings.pak` — `2,494,662` bytes — SHA-256 `8ec328874c16c1c8bb1f9aa32e5f2e70e23cbe96e637a4087437e7adff249154`
  - `D:\Games\Volam\Client-2021-Offline-Original\data\settings_c.pak` — `11,354,567` bytes — SHA-256 `883907ad39fb1133243a46839918ecd45fc488a8a5f0bac619b0e94b5fa61d23`
  - `D:\Games\Volam\Client-2021-Offline-Original\data\image.pak` — `1,048,615,358` bytes — SHA-256 `51a03212acd2ab5138691c07791c52bd4ae692b5312d58e53edd3e91b33fa5db`
  - `D:\Games\Volam\Client-2021-Offline-Original\data\update_c.pak` — `1,448,394,196` bytes — SHA-256 `436da66229483b34ef0f70e0499a3bcc37e993883de42b56446e71f3206e25f9`
- **Date:** 2026-12-04
- **Confidence:** `observed` for all PAK paths, `g_FileNameHash` digests, decompressed TSV headers, client/server VAs, wire layouts, and SFX IDs; `derived` for Rust `jx2-quest` / `jx2-nav` / `jx2-app` / `jx2-screens` seam design
- **Reproduce:** See §5 PowerShell + `objdump` + Python `g_FileNameHash` / NRV2B commands
- **Used by:** TASK-16-04, TASK-16-04-01, TASK-16-04-02, TASK-16-04-03, TASK-16-06, TASK-16-06-01, TASK-16-06-02

---

## 1. Shipped Quest Catalogs, PAK Hashes & Column Schemas (`observed`)

Decompressing the actual archives in `Client-2021-Offline-Original\data\` (with `update_c.pak` taking highest VFS precedence) and cross-checking `z_unpacked.exe` string xrefs (`0x0089543c` = `\ui\Common\task`) resolves all catalog paths and headers:

| Virtual Path (GBK) | `g_FileNameHash` | Highest-Precedence PAK (`offset`, `usz`) | Loader VA (`z_unpacked.exe`) | Literal TSV Header Row (`\t`-delimited) |
| :--- | :---: | :--- | :--- | :--- |
| `\ui\Common\task\MainEventDesc.txt` | `0x1b23c774` | `ui.pak` (`130072`, `1,401` B, 14 lines) | `0x006f57a3`, `0x00783978` | `EventID\tEventName\tEventDesc` |
| `\ui\Common\task\SubEventDesc.txt` | `0xb8bbb39c` | `ui.pak` (`131005`, `1,800` B, 34 lines) | `0x006f592f`, `0x00783b0b` | `SubTask\tEventID\tTaskDesc` (`SubTask` in `2051..=2551`, e.g., `2053..`) |
| `\ui\Common\task\F11_left.txt` | `0xd200ad3f` | `update_c.pak` (`522618082`, `23,560` B, 698 lines; overrides `ui.pak`) | `0x006f74eb`, `0x00767a5f` | `ID\tName\tMother\tChildren\tValue\t\tRemark` (tree hierarchy: `Mother == 0` root category) |
| `\ui\Common\task\F11_right.txt` | `0xd0edb4c0` | `update_c.pak` (`522578323`, `134,165` B, 672 lines; overrides `ui.pak`) | `0x006f565a`, `0x00767640` | `Task_ID\tMotherID\tTask_Target\tTask_Describe\tPrize_ID\tLevel\tTop\tValue2\tRemark` (contains `<ActionPoint=NpcName,talk>...</ActionPoint>` tags) |
| `\settings\gtask\gtask_main.txt` | `0x26031f28` | `update_c.pak` (`517577211`, `65,066` B, 711 lines; row 2 comment, data starts at row 3 per `0x004c390a`) | `0x004c38b4`, `0x005cc7df`, `0x007675d0` | `Task_Name\tTask_ID\tTask_Flag\tFrom_NPC\tTo_NPC\tEx_Condition\tFinish_Condition\tTask_Action\tTask_Prize\tAction_Room_Weight\tPrize_Room_Weight\tCancel_Task\tSkip_Task\tSkip_Consume` |
| `\settings\gtask\gtask_dialog.txt` | `0x12ce973c` | `update_c.pak` (`517452728`, `321,314` B) | `0x004c3cca` | `Task_ID` + dialogue strings + `Description` (`0x00874268`) |
| `\settings\gtask\gtask_prize.txt` | `0x53d7bd2a` / `0x00887664` | `settings.pak` / `GameServer2021\settings\gtask\gtask_prize.txt` (812 lines) | `0x005cc806` | `Prize_ID\tType\tValue_1\tValue_2\tValue_3\tValue_4\tValue_5\tValue_6\tRemark` (`Type`: `Exp`, `Item`, `Tv`, `Trigger`, etc.) |
| `\settings\player\taskid_status.txt` | `0x9fe063f4` | `update_c.pak` (`1447812216`, `114,004` B; overrides `settings.pak`) | `0x00446c4a` | `TaskId\tRecycleVersion\tAccessCode\tClientModify\tClearFlag\t_belong_system\t_remark` |
| `\settings\task\task_info.txt` | `0x53641b03` | `settings_c.pak` (`11149612`, `65,414` B, 333 lines) | — | `Index\tLevel\tTaskID\tTaskValue\tTaskInfo` |

### `KGTaskClient::IsTaskFinished` Bitfield (`0x005475f0..0x0054769d`, `observed`)
- Checks `0 <= task_id <= 0x4d8` (`1240`), matching `script\task\global_task\gtask_head.lua` (`L61–69`) bit-for-bit:
  - `quot = task_id / 31`, `rem = task_id % 31`; if `rem == 0`, `(quot - 1, bit = 30)` else `(quot, bit = rem - 1)`.
  - Reads `KPlayerTask` variable **`3008 + quot`** (`0xbc0 + quot` via `GetGameData(0x12, 0xbc0 + quot, 0)` at `0x0054766c..0x00547680`) and tests `(val >> bit) & 1 != 0`.

---

## 2. Live Quest Progress (`S2C 0x51`/`0x98`) & Quest Abandon (`KUiTaskCancel` -> `C2S 0x26/0x33`)

1. **`S2C 0x51` (`0x004eb470..0x004eb549`) & `S2C 0x98` (`0x004eb560..0x004eb704`) (`observed`):**
   - Both `VariableU32AtOffset1` frames carry `i16 msg_id` at `+0x05..+0x07` and store into `0x00a658e8` (`0x004bfa00`).
   - **`S2C 0x51`**: NUL-terminated text at `+0x07..`. When `msg_id == 0x21` (`33`), parses `"%s %d/%d"` (`0x008751ac` via `sscanf`), hashes target label via `g_FileNameHash` (`0x0085f0e0`), packs `(target << 16) | (cur & 0xffff)`, and updates `KGTaskClient` (`[player_npc+0x11f48]`, `0x00547160`).
   - **`S2C 0x98`**: `+0x07..+0x0b = u32 packed_counts` (`cur = packed & 0xffff`, `target = packed >> 16`), `+0x0b.. = label_cstr`. Formats `<label> <cur>/<target>` (clamping `cur` to `target` with completion tag `0x0090cfa8` when `cur >= target`), hashes `label_cstr` (`0x0085f0e0`), and updates `KGTaskClient` (`0x00547160` -> fires `CoreDataChanged(0x8e)` at `0x00546fcf`/`0x00547043` -> refreshes `KUiTaskNote` `0x006f7100` & `KUiTaskTrace` `0x00707300`).
2. **`KUiTaskCancel` & Outbound Abandon Wire Contract (`C2S 0x26` sub `0x33`, NOT `C2S 0x4a`, `observed`):**
   - **Critical Binary Finding:** `KUiTaskCancel` (RTTI `0x008ff1b0`, vtable `0x0089a4b0`, singleton `ds:0x00b8f408`, `LoadScheme` `0x0073cb10`, `WndProc` `0x0073ccd0`, `OnClick` `0x0073ca30`) loads **`\ui\第三版\cancel_task.ini`** (`hash = 0x425c3f5d` in `ui.pak`, `off=290709, usz=1107`; widgets `Main`, `Info`, `BtnConfirm` `+0x284`, `BtnCancel` `+0x288`).
   - Clicking `BtnConfirm` (`0x0073ca3e..0x0073ca65`) computes `param = (task_id << 16) | 0x2a` (checking `gtask_main.txt` `Cancel_Task == 1`) and invokes **`OperationRequest(0x96, (task_id << 16) | 0x2a, 0)`** (`0x0041ca88[0x95] = 0x0041ba11 -> 0x0050bd80`).
   - `0x0050bd80..0x0050bde3` emits **6-byte `C2S 0x26` (`Notify`) sub `0x33`**:
     - **`[0x26, 0x33, 0x2a, 0x00, task_id_lo, task_id_hi]`** (`u32 LE = (task_id << 16) | 0x2a` at `+0x02..+0x06`).
   - Clicking `BtnCancel` (`0x0073ca36`) closes `KUiTaskCancel` locally with **0 C2S bytes**.
   - Separate **`C2S 0x4a` (`RandomTaskCallBack`)** (`Fixed(9)`, `0x0041a295..0x0041a2f3`) encodes **`[0x4a, task_id: u32 LE (@ +0x01), param1: u32 LE (@ +0x05)]`** (server `0x0066a3c6` reads `u32 task_id` at `+0x01` for RandomTask script callbacks).

---

## 3. Overhead NPC Quest Markers (`\settings\npcres\client_trigger.txt` -> SFX `906` / `907`, `observed`)

Disassembly of `0x0045c1a0..0x0045c802` in `z_unpacked.exe` reveals the exact client-driven NPC overhead quest marker engine:

1. **Rule Table (`0x0045c1de`):** Loads **`\settings\npcres\client_trigger.txt`** (`hash = 0x54cb5a21` in `settings.pak`, `off=1649273, usz=20672`, 473 lines; max `8,500` rows at `0x0045c23c`).
   - Columns (`0x0045c292..0x0045c461`): `NpcName\tLevel\tReputation\tExp\tMoney\tTaskID1\tTaskValue1\tTaskID2\tTaskValue2\tTaskID3\tTaskValue3\tEventType\t说明`.
   - `NpcName` is hashed at load (`0x0045c2ba`, stored at row `+0x20`) and compared against `[npc+0xa4]` (`0x0045c4fc`, `0x0045c589`).
2. **Condition Evaluation (`0x0045c592..0x0045c7a7`):**
   - Evaluates all three `(TaskIDk, TaskValuek)` pairs (`k = 1..=3`, `-1` = wildcard at `0x0045c5c9`):
     - If `0x803 <= TaskIDk <= 0x9f7` (`2051..=2551`, `0x0045c5cf..0x0045c6a6`): unpacks the 2-bit sub-task value `(KPlayerTask[0x803 + (id - 0x803)/16] >> ((15 - (id - 0x803)%16) * 2)) & 0x3` and compares `== TaskValuek`.
     - Otherwise (`0x0045c5e1..0x0045c611`): compares `KPlayerTask::GetSaveVal(TaskIDk) == TaskValuek`.
   - Checks local player thresholds (`0x0045c709..0x0045c7a7`): `player.level >= Level`, `player.reputation >= Reputation`, `player.exp >= Exp`, and `player.money >= Money`.
3. **Overhead SFX Attachment / Removal (`0x0045c6c7..0x0045c7f8` & `\settings\npcres\角色特效.txt` `hash = 0x39e856ea`):**
   - `EventType == 0` (Accept / Available Quest `!`): attaches **`SFX 906` (`0x038a`, `push 0x038a0102` -> `0x004aa8e0`, detaches via `0x004aadb0` when unmatched)** = **`\Image\effect\sfx\其他\接任务状态.3e`** (`hash = 0x83337704` in `image.pak`, `off=8990026, usz=232`).
   - `EventType == 1` (Turn-In / Complete Quest `?`): attaches **`SFX 907` (`0x038b`, `push 0x038b0102` -> `0x004aa8e0`, detaches via `0x004aadb0` when unmatched)** = **`\Image\effect\sfx\其他\完成任务状态.3e`** (`hash = 0x1aa1cee3` in `image.pak`, `off=8942817, usz=496`).
   - Additional script-driven quest SFX entries in `角色特效.txt` (`L74–77`): `974` `任务叹号.3e` (`0x31565148`), `975` `任务问号.3e` (`0xac52e82c`), `976` `问号_灰色.3e` (`0x7546bbde`), `977` `叹号_金色.3e` (`0x70bde44a`).

---

## 4. Cross-Map `WayOutNPC` & `WayOutScroll` Execution Seam (Resolves `U-12-2` / `TODO(FEAT-16-CROSSMAP)`, `observed`)

1. **Graph & Eligibility Tables (`0x00616650..0x006175c0`):**
   - **`\settings\PathFinder\WorldPathInfo.txt`** (`hash = 0xa4c9dd8c` in `settings.pak` & `settings_c.pak`, `65,111` B, 618 lines). Jump table `0x00617890` dispatches `Type` in `1..=5`:
     - `Type 1` (`0x00616777`, `WayOutFactionNPC`): `SourceMapId`, `TargetMapId`, `Position_0` (`x;y` cell coords), `NpcName_0`, per-faction 1-based `SelIndexs_%d` (`;` delimited chain), `SourceScriptFile`.
     - `Type 2` (`0x00616b31`, `WayOutNPC`): general multi-NPC / multi-select teleporter (`Position_%d`, `NpcName_%d`, `SelIndexs_0`, `SourceScriptFile`).
     - `Type 3` (`0x00616efa`, `WayOutTrap`): map boundary trap walk (`Position_0`, offset `±32` MPS at `0x00506e40..0x00506ec4`).
     - `Type 4` (`0x0061712d`, `WayOutRapid`) & `Type 5` (`0x00617362`, `WayOutScroll`: `TargetMapId`, `ScrollType`).
   - **`\settings\PathFinder\WorldPathLimits.txt`** (`hash = 0x98c656ee` in `settings.pak` & `settings_c.pak`, `1,815` B): `ScriptFiles`, `TargetMapIds` level/silver eligibility limits (`0x006174b8`).
2. **Arrival & `Say` Auto-Select Interceptor (`KPlayerAutoMove` `0x00506c9d..0x00506e37` on global `0x00b80e78`):**
   - Upon reaching a `Type 1` or `Type 2` waypoint (`0x00506cf4..0x00506d62`), looks up the NPC by `NpcName` via `0x0040ea10(..., 6)` and calls `ProcessPeople(6, npc_dw_id, 0)` -> `C2S 0x23` (`cmd = 4`).
   - When `S2C 0x28` (`action_type == 1`, `Say`) arrives (`0x004bef22`), it calls **`KPlayerAutoMove::OnNpcSay` (`0x00506d70..0x00506e37`)** *before* `CoreDataChanged(0x1f)`:
     - Verifies active cross-map state `[this+0x3e7c] != 0` and matching step/NPC context (`0x00506d7c..0x00506db6`).
     - Reads the 1-based `SelIndexs` entry `[step + sub_idx*4 + 0x10]`, subtracts `1` (`sub eax, 1` at `0x00506dea`) to form 0-based `select_index`, increments `sub_idx` (`[this+0x3e88]`), immediately dispatches **`OperationRequest(0x15, dialog_param, select_index)`** (`C2S 0x55` sub `0x01`), and returns `1` — **suppressing `KUiMsgSel` from flashing on screen**.
   - For `Type 5` (`WayOutScroll`), locates the matching portal scroll in `ROOM_BAG` (`2`) and emits `C2S 0x26/0x02` (`UseItem`). On `S2C 0x22`/`0x23` map transition into `TargetMapId`, advances to the next hop (or local A* goal); manual `MoveTo` (`0x0049d678`) or `Esc` cancels `[this+0x3e7c]`.

---

## 5. Reproduction Commands

```powershell
$obj = 'C:\msys64\ucrt64\bin\objdump.exe'
$z   = 'C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe'

& $obj -d -M intel --start-address=0x0045c1a0 --stop-address=0x0045c805 $z  # client_trigger.txt -> SFX 906/907
& $obj -d -M intel --start-address=0x004c3840 --stop-address=0x004c3eb0 $z  # gtask_main.txt & gtask_dialog.txt
& $obj -d -M intel --start-address=0x004eb470 --stop-address=0x004eb705 $z  # S2C 0x51 & S2C 0x98 handlers
& $obj -d -M intel --start-address=0x00506c80 --stop-address=0x00506ec5 $z  # WayOutNPC arrival & 0x506d70 Say hook
& $obj -d -M intel --start-address=0x0050bd80 --stop-address=0x0050bde5 $z  # C2S 0x26 sub 0x33 (KUiTaskCancel)
& $obj -d -M intel --start-address=0x00546de0 --stop-address=0x00547845 $z  # KGTaskClient & IsTaskFinished (3008+q)
& $obj -d -M intel --start-address=0x00616650 --stop-address=0x006178a5 $z  # WorldPathInfo.txt & WorldPathLimits.txt
& $obj -d -M intel --start-address=0x0073ca30 --stop-address=0x0073cd80 $z  # KUiTaskCancel (cancel_task.ini)
```


## Addendum (2026-12-04 — RE Review Corrections & Refinements)

1. **`\settings\gtask\gtask_prize.txt` actual `g_FileNameHash` (`observed`):** **`0x5661e694`** (`update_c.pak` `off=523684524, usz=29150`, `shiina.pak`, `settings_c.pak`, `settings.pak`), superseding `0x53d7bd2a` in §1.
2. **Additional shipped GTask table `\settings\gtask\gtask_condition.txt` (`observed`):** `g_FileNameHash = 0x0f584165` (`settings_c.pak`, `48,180` B, `667` lines; `z_unpacked.exe` string VA `0x008740bc`), header: `Condition_ID\tType\tValue_1\tValue_2\tValue_3\tValue_4\tValue_5\tValue_6\tRemark`. (`gtask_string.txt` and `gtask_cond.txt` do not exist in any PAK or binary.)
3. **Server `C2S 0x26` sub `0x33` dispatch (`KUiTaskCancel`, `observed`):** `SO2GameSvrD` jump table `0x013ab0c0[0x33]` -> **`0x0066716c`** executes `\script\global\c2s_execute_func.lua` (`0x013aafb8`) function `main` (`0x013aafdc`) with `param = (task_id << 16) | 0x2a`, which invokes `tGtNpcMain:cancel_main(nTaskID)` (`c2s_execute_func.lua:263-264`).
4. **`WorldPathInfo.txt` / `WorldPathLimits.txt` & `0x00506d70` refinements (§4, `observed`):**
   - `WorldPathInfo.txt` (`\settings\PathFinder\WorldPathInfo.txt`, `0xa4c9dd8c`) is a **TSV** with columns `SourceMapId`, `SourceMapString`, `TargetMapId`, `TargetMapString`, `Type` (`1..=5`), `SourceScriptFile`, `ScrollType` (`G;D;P`, e.g. `1;5;1` for `Type 5`), `NpcName_0..3`, `Position_0..3` (`x;y`), `SelIndexs_0..10` (`;`-delimited 1-based option chains).
   - `WorldPathLimits.txt` (`\settings\PathFinder\WorldPathLimits.txt`, `0x98c656ee`) is a **TSV** with columns `ScriptFiles`, `TargetMapIds`, `TargetMapString`, `Limit_0`, `Limit_1`, where each `Limit_k` is `<max_level>;<copper_cost>` (e.g. `14;0`, `99;300`, or `14;-1` meaning blocked at `level <= 14`).
   - `KPlayerAutoMove::OnNpcSay` (`0x00506d70..0x00506e37`) checks `[this+0x3e7c] != 0`, matches `dialog_param == [step+0x0c]` (`0x00506d95`), rejects identical repeat `Say` text via `strcmp(say_text, [this+0x3e8c]) == 0` (`0x00506dac`), and selects 0-based `SelIndexs[sub_idx] - 1` via `OperationRequest(0x15, dialog_param, idx)` (`C2S 0x55` sub `0x01`).
