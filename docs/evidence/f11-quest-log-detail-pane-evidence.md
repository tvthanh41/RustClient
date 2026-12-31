# Evidence: F11 Quest Log Detail Pane Missing Current Quest Details

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (`file_offset = VA - 0x00400000`)
- **PAK Corpus:** `D:\Games\Volam\Client-2021-Offline-Original\data\` (`ui.pak`, `update_c.pak`, `settings_c.pak`, `EopiVip.ini`, `package.ini`)
- **Date:** 2026-12-31
- **Confidence:** **observed** (binary disassembly, PAK extraction/hashing, live screenshot `image_261df9.png`, and Rust source audit)
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x006f5af0 --stop-address=0x006f6260 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x006f6ca0 --stop-address=0x006f6d40 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x007827a0 --stop-address=0x00782900 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x00783270 --stop-address=0x00783e50 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x00784400 --stop-address=0x00784660 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `cargo run -p jx2-vfs --bin pak_hash_audit -- "D:\Games\Volam\Client-2021-Offline-Original" 0x1b23c774 0x53641b03 0x2083717d 0xc9f6f2c6 0xc492be12 0xd0edb4c0 0xd5f04d37`
- **Used by:** [TASK-22-108A](../tasks/FEAT-22/Task-22-108A.md), [TASK-22-108B](../tasks/FEAT-22/Task-22-108B.md)

## 1. Observed Live Symptom (`image_261df9.png`)

Opening F11 (`KUiTaskNote` / `0x617a4d01`) shows two entries in the left list (`Danh sách nhiệm vụ`) and a stripped 4-line stub in the right detail pane (`Nội dung nhiệm vụ`):

| Pane | Observed Content | Expected Legacy Content |
| :--- | :--- | :--- |
| Left — `WORLD QUESTS` (selected) | `Không thể nhìn thấy tàn phiến - IN PROGRESS` | `Nhiệm vụ hướng dẫn Tân Thủ` (Beginner Guide Quest, `TaskID = 1000002`) |
| Left — `REPEATABLE QUESTS` | `Nhiệm vụ tuần hoàn #1 - ACTIVE` | Chain title from `任务链描述.ini` (e.g., `Nhiệm vụ Thương hội`, `Nhiệm vụ sư môn`, `Nhiệm vụ võ lâm đại sự`) |
| Right — `Nội dung nhiệm vụ` | `Không thể nhìn thấy tàn phiến` / `STATUS: IN PROGRESS` / `STEP 100/0` / `ID: 1` (no description, steps, objectives, or prize) | Quest brief (`$brief`), step list (`$step_0` highlighted in yellow: `*Bái kiến Dã Tẩu.`), progress `0/25` |

## 2. Full-Chain Root Cause Matrix

| Layer | Status | Exact Rust Anchor | Root Cause |
| :--- | :--- | :--- | :--- |
| **1. Data Projection (Primary)** | **Broken** | `crates/jx2-quest/src/catalog.rs:9-22, 276-321, 347-383`; `crates/jx2-quest/src/store.rs:480-516, 562-626`; `crates/jx2-quest/src/view.rs` | `QuestCatalog` never loads `\ui\Common\task\任务列表.ini`, `\ui\Common\task\任务变量步骤对照表.txt`, per-quest `\ui\Common\task\<ini>`, or `\ui\Common\task\任务链描述.ini` + `[TaskNodeBrief]` `.ini` files. `push_main_event_entries` indexes `MainEventDesc.txt` directly by raw `VarID` (`1`) instead of mapping `(VarID=1, VarValue=100) -> (TaskID=1000002, Step=0)`. `push_repeatable_entries` queries `random/task_*.txt` + `task_event.txt` instead of `任务链描述.ini`. |
| **2. Live Wiring & PAK Precedence** | **Partial / Silent Failure** | `crates/jx2-screens/src/host/world_lifecycle.rs:157`; `crates/jx2-app/src/game_session/network_dispatch.rs:437-508`; `EopiVip.ini` | S2C packets (`0x50`, `0x33/0x18`, `0x51`, `0x98`) populate `QuestStore` correctly. However, `EopiVip.ini` mounts `ui.pak` and `settings.pak` (NOT `settings_c.pak`), so `task_info.txt` (`0x53641b03`) and `task_event.txt` (`0xd5f04d37`) are absent at runtime (`Ok(None)`), leaving `finish_step = 0` and `hint = ""`. Meanwhile all legacy F11 INI/TXT files live in `ui.pak`. Also `world_lifecycle.rs:157` silently discards errors via `let _ = session.attach_quest_catalog_from_vfs(vfs);`. |
| **3. UI State (Auto-Selection)** | **Broken** | `crates/jx2-screens/src/host/script_commands.rs:453`; `crates/jx2-screens/src/host/input_post_shell.rs:531-534`; `crates/jx2-screens/src/host/quest_log.rs:798-800` | Opening F11 resets `world.social.quest_ui = QuestLogUiState::default()` (`selected: None`) in both `script_commands.rs` and `input_post_shell.rs`. `draw_quest_log_overlay` returns early when `ui.selected` is `None`, leaving the right detail pane completely blank until the user clicks a list row. |
| **4. Layout & Draw** | **Broken** | `crates/jx2-screens/src/host/quest_log.rs:41, 897-1020` | `DETAIL_MULTILINE_HEIGHT = 26` clips `description` and `hint` to a fixed 26 px scissor rect (~2 lines) regardless of wrapped line count. `QuestEntryView` has no `steps` field, so `build_detail_layout_with_scroll` cannot render `$step_0..$step_n`. Inline `<color=...>` tags in legacy quest text are emitted verbatim without parsing/stripping. |
| **5. Input & Scrolling** | **Partial** | `crates/jx2-screens/src/host/input_social_skill_clicks.rs:198-218`; `crates/jx2-screens/src/host/input_post_shell.rs:610-619`; `crates/jx2-screens/src/host/world_ui_scripts.rs:973-979` | Left-list row click selection works. Mouse wheel only scrolls left `scroll_offset` and never routes to `detail_scroll_offset` when cursor is over `MsgBox_TaskStep`. Detail scroll buttons hardcode `max_offset = 8` instead of computing overflow rows from laid-out content height. |

## 3. Binary Verification (`z_unpacked.exe`)

### 3.1 Legacy Task Manager Initialization (`KUiTaskNote + 0x12e78`)

`0x00783c00` initializes the task data tables under base directory `\ui\Common\task` (`0x0089543c`):

| Loader VA | Virtual Path (GBK) | String VA | Parsed Schema & Struct Layout |
| :--- | :--- | :--- | :--- |
| `0x00783270` | `\ui\Common\task\任务列表.ini` | `0x0089e798` | `[List]` `Count` (`0x00889fb4`/`0x00889fbc`), `MainCount` (`0x0089e78c`); per `i = 0..Count-1`: `%d_VarID` (`0x0089e780`), `%d_TaskID` (`0x0089e774`), `%d_TaskFinishStep` (`0x0089e760`), `$%d_Name` (`0x0089e754`), `%d_Ini` (`0x0089570c`), `%d_LevelLimit` (`0x0089e744`), `%d_Direction` (`0x0089e734`). Stored at `[this+0x00]`, stride `0xa8` B (`+0x00: task_id`, `+0x04: finish_step`, `+0x08: char[32] name`, `+0x28: char[128] ini_filename`). |
| `0x00783780` | `\ui\Common\task\任务变量步骤对照表.txt` | `0x0089e7a8` | Requires `>= 4` columns (`cmp eax, 4` at `0x00783836`). Populates `[this+0x18]`, stride `0x10` B: `(col1: var_id, col2: var_value) -> (col3: task_id, col4: step_index)`. |
| `0x00783920` | `\ui\Common\task\MainEventDesc.txt` | `0x00895468` | Reads `EventID`, `EventName`. |
| `0x00783ab0` | `\ui\Common\task\SubEventDesc.txt` | `0x00895488` | Reads `EventID`, `SubTask`. |
| `0x00784400` | `\ui\Common\task\任务链描述.ini` | `0x008954a8` | `[List]` `Count`; per `i`: `%d_TaskID`, `$%d_Name` / `$<TaskID>_Name`, `$<TaskID>_Brief`, `<TaskID>_Ini`. |

### 3.2 Live Projection & Detail Rendering (`z_unpacked.exe`)

1. **Main-Event resolution (`0x00783c30` -> `0x007827a0`):**
   - Queries `GetGameData(0x42)` for active `(var_id, var_value)` pairs.
   - Maps `(var_id, var_value)` through `[ebp+0x18]` (`任务变量步骤对照表.txt`) to `(task_id, step_index)`.
   - Looks up `task_id` in `[ebp+0x00]` (`任务列表.ini`) to obtain `finish_step`, `name`, and `ini_filename`.
   - Marks completed when `step_index == finish_step` (`0x00782823`).
2. **Main-Event detail pane (`0x006f60e0` `kind == 1` -> `0x006f5df0`):**
   - Opens `\ui\Common\task\<ini_filename>` and reads section `[<task_id>]`:
     - Key `$brief` (`0x008954d4`) -> quest overview/description.
     - Loop `i = 0..step_index - 1`: key `$step_%d` (`0x008954c8`) -> completed steps (default text color).
     - At `i = step_index`: key `$step_%d` (`0x008954c8`) rendered with `yellow` (`0x00895418`) -> current active step.
3. **Repeatable detail pane (`0x006f60e0` `kind == 2` -> `0x006f5d60`):**
   - `0x006f5af0`: opens `\ui\Common\task\任务链描述.ini`, reads `$<TaskID>_Brief`.
   - `0x006f5c20`: opens `\ui\Common\task\<ini>` (from `<TaskID>_Ini`), reads section `[TaskNodeBrief]` key `$<node_id>`.
4. **Auto-selection on F11 refresh (`0x006f6ca0..0x006f6d05`):**
   - `KUiTaskNote::UpdateData` restores the saved selection index (`ds:0x8fe1f4`) and invokes `OnListItemSel` (`0x006f60e0`), immediately populating the right-hand detail pane on open.

## 4. PAK Corpus Verification (`Client-2021-Offline-Original`)

Verified via `pak_hash_audit` and direct PAK decompression against `EopiVip.ini` (active runtime mount list: `shiina.pak`, `font.pak`, `update.pak`, `update_c.pak`, `settings.pak`, `maps.pak`, `resource.pak`, `ui.pak`, `image.pak`, `uimage.pak`, `spr.pak`, `sound.pak`, `script.pak`, `music.pak`):

| Virtual Path | `g_FileNameHash` | Shipped PAK | Mounted in `EopiVip.ini`? | Key Observed Content |
| :--- | :--- | :--- | :--- | :--- |
| `\ui\Common\task\MainEventDesc.txt` | `0x1b23c774` | `ui.pak` (1,401 B) | Yes | Row 1: `1\tKhông thể nhìn thấy tàn phiến\t` (**empty `EventDesc`**, no `FinishStep` column). |
| `\ui\Common\task\SubEventDesc.txt` | `0xb8bbb39c` | `ui.pak` (1,800 B) | Yes | `SubTask\tEventID\tTaskDesc` (contains `<color=yellow>...<color>` tags). |
| `\ui\Common\task\任务列表.ini` | `0x2083717d` | `ui.pak` (15,332 B) | Yes | `[List] Count=159`. Entry `0`: `$0_Name=Nhiệm vụ hướng dẫn Tân Thủ`, `0_TaskID=1000002`, `0_TaskFinishStep=25`, `0_Ini=新手指引任务.ini`. |
| `\ui\Common\task\任务变量步骤对照表.txt` | `0xc9f6f2c6` | `ui.pak` (12,042 B) | Yes | Row 1: `1\t100\t1000002\t0`; Row 2: `1\t1\t1000002\t1` ... (`VarID=1, VarValue=100` -> `TaskID=1000002, Step=0`). |
| `\ui\Common\task\新手指引任务.ini` | `0xf17c5d6e` | `ui.pak` (1,705 B) | Yes | `[1000002]`: `$brief=Nhiệm vụ hướng dẫn tân thủ dành cho người mới gia nhập giang hồ...`, `$step_0=*Bái kiến Dã Tẩu.`, `$step_1`..`$step_25`. |
| `\ui\Common\task\任务链描述.ini` | `0xc492be12` | `ui.pak` (754 B) | Yes | `[List] Count=3`: `341` (`Nhiệm vụ Thương hội`, `任务链节点描述311.ini` `0x0c9ed4c1`, 122,883 B), `337` (`Nhiệm vụ sư môn`, `师门任务链节点描述.ini` `0xe6de0fa6`, 211,510 B), `345` (`Nhiệm vụ võ lâm đại sự`, `师门大事件节点描述.ini`). |
| `\ui\Common\task\F11_right.txt` | `0xd0edb4c0` | `update_c.pak` (134,165 B) | Yes | GTask `Task_Target` / `Task_Describe` with `<ActionPoint=...>` links. |
| `\settings\task\task_info.txt` | `0x53641b03` | `settings_c.pak` (65,414 B) | **No** | Has `(TaskID=1, TaskValue=100)` hint, but `settings_c.pak` is absent from `EopiVip.ini`. |
| `\settings\task\task_event.txt` | `0xd5f04d37` | `settings_c.pak` (129 B) | **No** | Absent under `EopiVip.ini`. |
| F11 Frame (`0x617a4d01`) | `0x617a4d01` | `ui.pak` (3,976 B) | Yes | `[ListIndex]` `10, 56, 183×270`; `[MsgBox_TaskStep]` `268, 54, 248×272`; `[BtnScrollUp2]`/`[BtnScrollDown2]` at `x=521`. |

## 5. Exact Explanation of the Screenshot (`nSave[1] = 100`)

1. Server sends `S2C 0x50` (`SyncTaskValue`) with `task_id = 1`, `value = 100` (Beginner Guide Quest initial state) plus an active repeatable chain variable in `337..=348`.
2. `QuestStore::push_main_event_entries` (`store.rs:480-516`) does not map `(1, 100)` through `任务变量步骤对照表.txt` (`-> TaskID 1000002, Step 0`). Instead it looks up `1` directly in `MainEventDesc.txt`, matching `EventID = 1` (`"Không thể nhìn thấy tàn phiến"`, empty `EventDesc`).
3. Because `EopiVip.ini` does not mount `settings_c.pak`, `task_info.txt` is missing (`Ok(None)`), so `resolve_main_event_finish_steps` leaves `finish_step = 0` and `hint = ""`.
4. `QuestStore::push_repeatable_entries` (`store.rs:562-626`) does not load `任务链描述.ini` or `[TaskNodeBrief]` `.ini` files, so the repeatable slot falls back to `"Nhiệm vụ tuần hoàn #1"` with empty description/hint/prize.
5. Clicking row 1 sets `ui.selected = Some((MainEvent, 1))`, and `build_detail_layout_with_scroll` emits only the 4 non-empty lines (`Không thể nhìn thấy tàn phiến`, `STATUS: IN PROGRESS`, `STEP 100/0`, `ID: 1`).

## 6. Recorded Unknowns

- **`U-22-108-1`:** Exact `nSave` slot-to-`node_id` extraction formula for Repeatable chains (`341`, `337`, `345`) in `0x00782920` (which `nSave[base + k]` offset carries the `[TaskNodeBrief]` `$<node_id>` key for each of the 3 chains). Owned by `TASK-22-108A` (verify `0x00782920` before wiring node-brief lookup; chain title + `$<TaskID>_Brief` already verified via `任务链描述.ini`).


---

## Addendum (2026-12-31) — Resolution of `U-22-108-1`, Chain INI Verification, and `UiRenderer` Rich-Text Correction

1. **`U-22-108-1` resolved (`observed`, `z_unpacked.exe` SHA-256 `83ba1862…5421e`):**
   - `GetGameData(0x44)` (`0x0040f0be..0x0040f212`) emits four `(base + k, nSave[base + k])` pairs (`0x20` B) for each active repeatable `base` in `[0x151, 0x155, 0x159]` (`337`, `341`, `345`) when `nSave[base] != 0`.
   - `0x00782920..0x00782a08` unpacks each `0x20` B record into a `0x14` B record (`rec+0x00 = base`, `rec+0x04 = nSave[base]`, `rec+0x08/0x0a = hi/lo u16(nSave[base+1])`, `rec+0x0c = nSave[base+2]`, `rec+0x12 = lo u16(nSave[base+3])`).
   - `0x00782620` -> `0x007825c0` looks up `rec+0x00` (`base`) in the `任务链描述.ini` table (`0x00784400`), populating each `0x2c` B entry with `+0x00 = base`, `+0x04 = nSave[base]`, `+0x08 = name`, `+0x28 = ini_ptr`.
   - `0x006f5d60` calls `0x006f5af0` (reads `[List]` `$<base>_Brief` from `任务链描述.ini`) and `0x006f5c20` (reads `[TaskNodeBrief]` `$<entry+0x04>` from `\ui\Common\task\<ini>`).
   - **Conclusion:** **`nSave[base]` (`val0`) itself is the `[TaskNodeBrief]` `$<node_id>` key.** `U-22-108-1` is closed.
2. **Exact key indexing & third repeatable chain hash (`observed`):**
   - In `任务列表.ini` (`0x00783270`), all per-row keys (`%d_TaskID`, `%d_TaskFinishStep`, `$%d_Name`, `%d_Ini`) are indexed by loop index `0..Count-1`.
   - In `任务链描述.ini` (`0x00784400` at `0x00784553..0x00784605`, plus `0x006f5af0`), `%d_TaskID` is indexed by loop index `0..Count-1`, whereas `$<TaskID>_Name`, `<TaskID>_Ini`, and `$<TaskID>_Brief` are keyed by **`TaskID`** (`341`, `337`, `345`).
   - In `任务变量步骤对照表.txt` (`0x00783780` at `0x00783872..0x007838d0`), columns are read positionally (1-based columns `1..4`, starting at row 2 after the header row).
   - Verified third repeatable chain file hash via `pak_hash_audit`: `\ui\Common\task\师门大事件节点描述.ini` = `0x5ff69569` (`ui.pak`, offset `235762`, size `1,733` B, `read=ok`).
3. **Mixed-encoding INI parsing invariant (`observed`):** `任务列表.ini` and `任务链描述.ini` combine TCVN3 Vietnamese values (`$%d_Name`, `$<TaskID>_Name`, `$<TaskID>_Brief`) with raw GBK Chinese filenames (`%d_Ini`, `<TaskID>_Ini`). Decoding the whole file as TCVN3 before parsing corrupts `*_Ini` filenames. Parsers must split sections/keys on raw `&[u8]` lines, decode only `$`-prefixed values via `decode_tcvn3_or_utf8`, and hash `b"\\ui\\common\\task\\"` + normalized raw GBK `*_Ini` bytes with `jx2_vfs::hash_bytes` -> `Vfs::read_file_by_hash` (note `Vfs::read_file(&str)` hashes UTF-8 bytes and will miss non-ASCII PAK entries).
4. **Correction to §2 Row 4 (`UiRenderer` rich-text pipeline — `observed`):** `crates/jx2-ui/src/render/renderer.rs` (`UiRenderer::text_vertices` -> `styled_rich_text` -> `jx2_text::rich_text::RichText::parse`) already parses `<color=...>`, `<color>`, `<enter>`, and `<ActionPoint=...>` on every `UiTextCmd` (matching legacy `0x006f5250` calling `TEncodeText`). Inline color tags are NOT emitted verbatim on screen and must NOT be stripped from `UiTextCmd.text`; instead, `quest_log.rs` must compute wrapped line heights on the visible text extracted via `RichText::parse` so invisible tags do not inflate width and `<enter>` counts as a line break.


## Addendum (2026-12-31) — Shipped quest rows and node fixtures

- **Observed:** `ui.pak` SHA-256 `be00f3ec6cd1674b59cb5860e2f3169358ef3ae92d48e407a7fa7438d9f7444e`. Its task list (`0x2083717d`) declares `[List] Count=159` and supplies 158 `*_TaskID` keys. Slot `52` is absent. The parser continues through slot `158`.
- **Observed:** The `[TaskNodeBrief]` tables contain non-empty values for `nSave[337] = 20010101` (`0xe6de0fa6`), `nSave[341] = 10010001` (`0x0c9ed4c1`), and `nSave[345] = 1` (`0x5ff69569`).
- **Reproduce:** `cargo test -p jx2-quest --test quest_catalog_tests eopi_vip_archives_project_legacy_f11_quest_details` with the `Client-2021-Offline-Original` PAK set from §4.
