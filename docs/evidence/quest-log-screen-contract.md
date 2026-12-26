# Evidence: Quest log (F11) screen contract

- **Binary (client):** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Binary (server):** `C:\Users\Thanh\AppData\Local\Temp\SO2GameSvrD_unpacked_noshdr.bin` — 26,586,944 bytes — SHA-256 `11132859a08870661330ead8325612e62b48166527b70eb1243a2a3ded688648`
- **Supporting script reference:** `D:\Games\Volam\Jx2_2017_Research\scratch\update_c_autoexec.lua` — SHA-256 `187cffa4e698ba1a7d44f7faddf10d97218d53eb5eb552c516db78751bfa2a57` (paired with `Client-2021-Offline-Original\data\ui.pak` SHA-256 `be00f3ec6cd1674b59cb5860e2f3169358ef3ae92d48e407a7fa7438d9f7444e` and `update_c.pak` SHA-256 `436da66229483b34ef0f70e0499a3bcc37e993883de42b56446e71f3206e25f9`)
- **Date:** 2026-11-29
- **Confidence:** **Observed** for all x86/x86-64 instructions, VAs, wire layouts, `g_nProtocolSize` entries, RTTI/vtable mappings, `KPlayerTask` bounds/indices, `GetGameData`/`CoreDataChanged` IDs, and Rust workspace source scans. **Derived** for the Rust read-only projection boundary and downstream slice boundaries. **Unobserved** items are explicitly gated as `U-1` through `U-6`.
- **Reproduce:** Run the verification commands in [Section 8](#8-reproduction-commands) from the workspace root in PowerShell.
- **Used by:** [TASK-15-15](../tasks/FEAT-15/Task-15-15.md), R-13, TASK-16-09-01, TASK-16-09-02, TASK-15-44-01

---

## 1. Pre-Flight Rust Anchor Audit (Observed)

| Anchor | Location | Observed State |
| --- | --- | --- |
| Quest item table | `crates/jx2-item/src/catalog.rs:17` (`\settings\item\quest.txt`) | Item template catalog table only (`ItemKey` / `ItemTemplate`). Not quest log state. |
| `C2sOpcode::RandomTaskCallBack` | `crates/jx2-protocol/src/opcode.rs:79,192,287,394,474` (`0x4a`, `Fixed(9)`) | Enum variant and size table only; **zero** quest codec exists in `crates/jx2-protocol/src/dispatcher.rs`. |
| `C2sOpcode::PlayerSelectResult` | `crates/jx2-protocol/src/opcode.rs:106,214,318`, `crates/jx2-protocol/src/social.rs:357` (`0x65`, `VariableU32AtOffset1`) | Existing NPC dialogue option callback codec (`FEAT-16`). Not emitted by `KUiTaskNote`. |
| `S2cOpcode::PlayerAttrSyncLong` | `crates/jx2-protocol/src/opcode.rs:546,640`, `crates/jx2-protocol/src/dispatcher.rs:331-337` (`0x33`, `Fixed(10)`) | Decodes generic `S2cPlayerAttr2Sync { sub_type, val1, val2 }` (special-casing only `S2cItemMoved`); subtypes `0x17`/`0x18` have **no** quest consumer. |
| **Defect:** `S2cOpcode::PlayerPkValueSync` | `crates/jx2-protocol/src/opcode.rs:564,670,757,827` (`0x50`, `Fixed(6)`) | **Misnamed and mis-sized.** Both `z_unpacked.exe` (`g_nProtocolSize[0x50] = 9` at `0x008f76cc`, handler `0x004ebe00`) and `SO2GameSvrD` (`0x007e64a2`, `0x007e66b1`, `len = 9`) prove `S2C 0x50` is **`S2C_SyncTaskValue` (`Fixed(9)`)**. No decoder exists in `dispatcher.rs`. |
| `S2C 0x51` & `S2C 0x98` | `crates/jx2-protocol/src/opcode.rs` | Absent from `S2cOpcode` and `dispatcher.rs`. |
| `KeyCode::F11` & hotkey routing | `crates/jx2-app/src/keycodes.rs:19,139`, `crates/jx2-app/src/combat_input.rs:161-173` | `KeyCode::F11` (`WinitCode::F11`) already exists, but `ShortcutProfile::default_jx2()` binds only `F1..=F8` to `CombatAction::OpenScreen(1..=8)`. |

---

## 2. F11 Activation Path & Screen-Stack Behavior (Observed)

### 2.1 Class Hierarchy & Singleton Anchors (`z_unpacked.exe`)

| Class | RTTI VA | COL VA | Vtable VA | Singleton / Offset | Role |
| --- | --- | --- | --- | --- | --- |
| `KUiTaskNote` | `0x008fe240` | `0x008aafc4` | `0x00895544` | `m_pSelf` at `0x00bc7b68` (`0x131c0` bytes) | F11 quest log top-level `KWndPageSet` window |
| `KUiTaskNotePageBase` | `0x008fe21c` | `0x008aaf70` | `0x008954f4` | Embedded at `KUiTaskNote + 0x4c0` | Single active page hosting `ListIndex` (`+0x194`), `MsgBox_TaskStep` (`+0x7c8`), `KUiTaskCan` (`+0x29b0`), and `m_Buf` (`+0x4888`, `0xdc78` B) |
| `KUiTaskCan` | `0x008ffc68` | `0x008ae5a0` | `0x0089d094` | Embedded at `KUiTaskNotePageBase + 0x29b0` | Right-hand detail pane for GTask entries (`\settings\gtask\gtask_main.txt`, `F11_right.txt`) |
| `KUiNewTaskInfo` | `0x008fe4b8` | `0x008ab52c` | `0x00896864` | Opened via `"NewTaskInfo"` (`0x64b89b`) or `CoreDataChanged(0x8e/0x90)` (`0x634fe8`) | Separate HUD quest tracker overlay (not opened by F11) |

### 2.2 End-to-End F11 Activation & Toggle Chain

| Step | Location | Observed Behavior |
| --- | --- | --- |
| 1. Key name table | `0x0064a782..0x0064a79b`, `0x008fc268` -> `0x0088bb6c` | Maps Win32 `VK_F11` (`0x7a`) to key token `"F11"`. |
| 2. Startup binding | `0x00644d85` (`0x0088bc6c` `"\Ui\autoexec.lua"`), `update_c_autoexec.lua:24` | Executes `AddCommand("F11", "", "Open([[tasknote]])")`. |
| 3. Lua `"Open"` dispatch | `0x008fbce8 + 17*8` -> `0x0064b250`; `0x00641130` (`0x008fbba0`) -> index `8` (`0x008fbbc0` `"tasknote"`) -> `0x0064bff4 + 8*4` = `0x0064b487` | Checks `KUiTaskNote::GetIfVisible()` (`0x006f51e0`). If visible, calls `KUiTaskNote::CloseWindow(false)` (`0x006f51b0`, hides via `KWndWindow::Hide` `0x0063b490`, keeping `m_pSelf` allocated). If hidden, calls `KUiTaskNote::OpenWindow()` (`0x006f79f0`). |
| 4. Toolbar button parity | `0x00678535..0x00678551` | Identical toggle (`GetIfVisible` -> `CloseWindow` / `OpenWindow`). |
| 5. `KUiTaskNote::OpenWindow` | `0x006f79f0..0x006f7a9e` | Lazy-allocates `0x131c0` B (`0x006f7a1a`) and runs ctor `0x006f7690` + `Initialize` `0x006f7930` on first open; then plays UI sound `0` (`0x0064e4a0`), calls `UpdateData()` (`0x006f7100`), `BringToTop()` (`0x00639e30`), and `Show()` (`vtable+0x30` = `0x0063b470`). |
| 6. `KUiTaskNote::Initialize` & `LoadScheme` | `0x006f7930..0x006f79e9`, `0x006f7780..0x006f7910` | Loads `"%s\任务记事.ini"` (`0x008956e0`, GBK `c8 ce ce f1 bc c7 ca c2 2e 69 6e 69`) with sections `ImgMain`, `TxtTitle`, `ImgBack`, `BtnSystemTask` (immediately hidden at `0x006f79c5`), `BtnClose`, `BtnHelp`; initializes `KUiTaskNotePageBase` (`0x006f72e0`, loads `\ui\Common\task\F11_left.txt` at `0x006f74ec..0x006f7514`), legacy task manager (`+0x12e78`, `0x00783c00`), and RandomTask manager (`+0x12efc`, `0x00784660`). Registers on **`WL_NORMAL`** via `Wnd_AddWindow(this, 1)` (`0x006f79c7..0x006f79ca`). |

### 2.3 Screen-Stack & Escape Arbitration

1. **Non-modal normal window:** `KUiTaskNote::Initialize` registers with layer `1` (`WL_NORMAL`) and never calls `Wnd_SetExclusive`. Other normal panels (F3/F4/F5) may coexist; `BringToTop` raises F11 on open.
2. **Esc / SmartEsc priority (`0x0064b3c4..0x0064b3f6`):** `Open("system")` (bound to `Esc`) first calls `UiCloseAllNormalWindows(false)` (`0x00625130`), which checks `KUiTaskNote::GetIfVisible()` at `0x006251fe` and closes it via `KUiTaskNote::CloseWindow(false)` at `0x00625922`. Because `0x00625130` returns `1`, `Esc` consumes the key press and **does not** open `KUiSysMenu` (`0x0063c6a0`) while F11 is open.
3. **Close button:** `KUiTaskNote::WndProc` (`0x006f54c0..0x006f54e3`) handles `WND_N_BUTTON_CLICK` (`0x565`) on `BtnClose` (`+0x12c4c`) by calling `CloseWindow(true)` (`0x006f5200`, destroying the window and zeroing `0x00bc7b68`).
4. **Read-only interaction invariant:** `KUiTaskNotePageBase::WndProc` (`0x006f6260..0x006f631e`) handles only `WND_N_LIST_ITEM_SEL` (`0x691` on `ListIndex` -> `0x006f60e0`) and `WND_N_BUTTON_CLICK` (`0x565` on `BtnScrollUp1/Down1/Up2/Down2`). **Neither `KUiTaskNote` nor `KUiTaskNotePageBase` invokes `g_pCoreShell->OperationRequest` or sends any C2S packet.**
5. **Rust host parity (`screen-runtime-assembly.md` R2, R3, R7):** One toggle per physical `KeyDown { code: KeyCode::F11, is_repeat: false }`, blocked while `shell.has_modal()` or `shell.has_focused_edit()`, opened non-modally in `DawnUiShell` so `smart_esc` closes F11 before `SYSTEM_MENU_HASH`.

---

## 3. Protocol Contract: S2C & C2S Opcodes & Wire Layouts (Observed)

### 3.1 Server-to-Client (S2C) Quest / Task Producers

| Opcode | Framing | Server Emitter (`SO2GameSvrD`) | Client Handler (`z_unpacked.exe`) | Exact Wire Layout (Little-Endian) | Client Side Effects & UI Refresh |
| --- | --- | --- | --- | --- | --- |
| **`0x50`** (`S2C_SyncTaskValue`) | Fixed **9 B** (`g_nProtocolSize[0x50] = 9` @ `0x008f76cc`) | `0x007e64a2` (`KPlayerTask::SetSaveVal`), `0x007e66b1` (`len = 9`) | `0x004ebe00` (reg `0x004e1a9e`) | `+0x00: u8 = 0x50`<br>`+0x01: u32 task_id` (`0..=65535`)<br>`+0x05: i32 task_value` | Stores `KPlayerTask.nSave[task_id]` (`player + 0x202310`, `0x00446b00`). For `0x803..=0x9f7`, unpacks 16×2-bit diffs (`0x004ebf83..0x004ec026`); for other IDs, fires `CoreDataChanged(0x2e)` (`0x004ebee7`) and updates `KPlayerNewTask` (`0x00547160` type `2`, `0x004ebf08`). Both branches fire **`CoreDataChanged(0x2f)`** (`0x004ec05f`) -> `KUiTaskNote::UpdateData()` (`0x006338c1..0x006338ca`, skipping `task_id` `0x339`/`0x33a`). |
| **`0x33`** sub **`0x18`** (`S2C_PlayerAttrSyncLong` GTask state) | Fixed **10 B** (`g_nProtocolSize[0x33] = 10`) | `0x0064bfd6..0x0064c033` (`len = 10`) | `0x004e9be1..0x004e9cb8` (inside `0x004e9740`, table `0x004eaacc + 0x18*4`) | `+0x00: u8 = 0x33`<br>`+0x01: u8 = 0x18`<br>`+0x02: u16 gtask_category`<br>`+0x04: u16 state_flag` (`0`=off/done, `1`=accepted+notice, `>1`=active)<br>`+0x06: u32 slot_id` (`1..=1023`) | Calls `0x005cb840(player, slot_id, state_flag != 0)` writing `u8` boolean into `player + 0x13658 + (cat << 10) + slot_id`. If `state_flag == 1`, posts system notice `0x6a4`. Fires **`CoreDataChanged(0x90)`** (`0x004e9cb0`) -> `KUiTaskNote::UpdateData()` (`0x00634fa8`) + `KUiNewTaskInfo`. |
| **`0x33`** sub **`0x17`** (`S2C_PlayerAttrSyncLong` GTask aux) | Fixed **10 B** | `0x0064cb9a..0x0064cc00` (`len = 10`) | `0x004e9bc1..0x004e9be0` (table `0x004eaacc + 0x17*4`) | `+0x00: u8 = 0x33`<br>`+0x01: u8 = 0x17`<br>`+0x02: u8 param_a`<br>`+0x03: u8 param_b`<br>`+0x04: u16 param_c`<br>`+0x06: u32 param_d` | Fires **`CoreDataChanged(0x8f)`** (`0x004e9bd4`) -> `0x00634f7b` falls through to `0x00634f9f` -> `KUiTaskNote::UpdateData()` + `KUiNewTaskInfo` (**U-5**). |
| **`0x51`** (`msg_id == 0x21`) | Variable (`u32 wLength` @ `+0x01`, `g_nProtocolSize[0x51] = -1`) | Unobserved (**U-3**) | `0x004eb470..0x004eb556` (reg `0x004e1aab`) | `+0x00: u8 = 0x51`<br>`+0x01: u32 wLength`<br>`+0x05: i16 msg_id` (`0x21`)<br>`+0x07: NUL-str` `"%s %d/%d"` (`0x008751ac`) | Parses `(target_name, cur, target)`, hashes `target_name` (`0x0085f0e0`), packs `(cur & 0xffff) \| ((target & 0xffff) << 16)`, calls `player->m_NewTask.OnConditionProgress(1, hash, packed)` (`0x00547160`) -> `CoreDataChanged(0x8e)` -> `KUiTaskNote::UpdateData()`. |
| **`0x98`** (`msg_id == 0x21`) | Variable (`u32 wLength` @ `+0x01`, `g_nProtocolSize[0x98] = -1`) | Unobserved (**U-3**) | `0x004eb560..0x004eb704` (reg `0x004e1dde`) | `+0x00: u8 = 0x98`<br>`+0x01: u32 wLength`<br>`+0x05: i16 msg_id` (`0x21`)<br>`+0x07: u16 current`<br>`+0x09: u16 target`<br>`+0x0b: NUL-str target_name` | Clamps `cur = min(current, target)`, hashes `target_name`, packs `(cur & 0xffff) \| ((target & 0xffff) << 16)`, calls `0x00547160(1, hash, packed)` -> `CoreDataChanged(0x8e)` -> `KUiTaskNote::UpdateData()`. |

### 3.2 Client-to-Server (C2S) Anchors (Not Used by F11 Quest Log)

| Opcode | Framing | Server Handler (`SO2GameSvrD`) | Wire Layout & Ownership |
| --- | --- | --- | --- |
| **`0x4a`** (`C2S_RandomTaskCallBack`) | Fixed **9 B** (`G_N_PROTOCOL_SIZE[0x4a] = 9`) | `0x0066a3c6` (`_ZN16KProtocolProcess22C2S_RandomTaskCallBackEiPhi`, size `109`) -> `0x004e4506` | `+0x00: u8 = 0x4a`, `+0x01: u32 task_id` (looked up in `player + 0x872b0`), `+0x05..+0x08` unread by server handler (**U-6**). Owned by **FEAT-16** RandomTask prompt callback; **never sent by `KUiTaskNote`**. |
| **`0x65`** (`C2S_PlayerSelectResult`) | `VariableU32AtOffset1` (min 18 B) | `0x0066bd94` (`_ZN16KProtocolProcess22C2S_PlayerSelectResultEiPhi`, size `222`) -> `0x00bcd576`, `0x00bcd398` | `+0x00: u8 = 0x65`, `+0x01: u32 wLength`, `+0x05: u32 param1` (`0x0066be4a`), `+0x09: u32 param2` (`0x0066bde1`), `+0x0d: u32 param3` (`0x0066bdeb`), `+0x11: u8 select_index` (`0x0066bdfd`), `+0x12..` payload (`0x0066bdf5`). Owned by **FEAT-16** NPC dialogue; **never sent by `KUiTaskNote`**. |

---

## 4. Task-Value Table Indices & Empty / Active / In-Progress / Completed State Rules (Observed)

`KPlayerTask` (`z_unpacked.exe` `player + 0x202310`, `0x00446bc0` `memset(0x80000)`) holds `nSave[0..65536]` (`i32`, bounds-checked `0 <= id < 0x10000` at client `0x004468d7..0x004468e4` and server `0x007e6245..0x007e6258`) plus `nClear[0..65536]` at `+0x40000`. `KUiTaskNote::UpdateData` (`0x006f7100`) pulls from **four** distinct Core queries and merges them into `KUiTaskNotePageBase::ListIndex` (48-byte rows with discriminator `kind` at `+0x00`, `0x006f60e0..0x006f618f`):

| Quest Family | Core Query & VA | Table Indices / Storage | Empty / Unstarted | Active / In-Progress | Completed | F11 Rendering & Assets |
| --- | --- | --- | --- | --- | --- | --- |
| **1. GTask / NewTask** (`kind = -1`) | `GetGameData_Ex(0x25)` (`0x00416c8a` -> `0x005472b0`) | `player + 0x11f48` (max **10** active slots, `0x24c` B each) + `player + 0x13658` state byte array | Slot inactive (`0x004e1610 == 0`) or `state_flag == 0` via `S2C 0x33/0x18` | Active slot returns `KUiTaskInfo` (`0x160c` B: `+0x00 u32 task_id`, `+0x04/+0x24/+0x44 char[32]`, `+0x64 char[256]`, `+0x164` up to 10 primary conditions & `+0xbb4` up to 10 secondary conditions, each `0x108` B = `{ i32 satisfied, u8 cond_type, char[256] desc }`, counts at `+0x1604`/`+0x1608`) | All conditions `satisfied != 0` (turn-in ready) or removed via `S2C 0x33/0x18` `state_flag = 0` | Category tree from `\ui\Common\task\F11_left.txt` (`0x006f74ec`); right detail pane rendered by embedded `KUiTaskCan` (`+0x29b0`) using `\settings\gtask\gtask_main.txt` + `F11_right.txt` (`0x007675d1..0x00767a28`). |
| **2. Legacy Main-Event** (`kind = 1`) | `GetGameData(0x42)` (`0x0040ee64..0x0040ef59`) | `nSave[0..=2050]` (`0x000..=0x802`), **excluding** `301..=360` (`0x12d..=0x168`) | `nSave[id] == 0` (omitted by `GetGameData(0x42)`) | `(id, val)` matches `(event_id, step)` in `MainEventDesc.txt` (`0x007827a0`) with `step != event.finish_step` (`bIsCompleted = 0` at `0x00782830`, active array `[esi+0x3c]`) | `step == event.finish_step` (`sete dl; mov [esi+0xa8], dl` at `0x0078282d..0x00782830`, completed array `[esi+0x54]` at `0x00783e50`) | Section header `"Nhiệm vụ Thế giới"` (`0x00957ea8`, TCVN3). Right pane (`0x006f5df0` -> `0x006f5f24..0x006f604b`): `$brief`, completed steps `$step_0..$step_{n-1}` in default color, active `$step_n` highlighted `<color=yellow>` (`0x00895418`). |
| **3. Bit-Packed Sub-Event** (`kind = 1`) | `GetGameData(0x43)` (`0x0040ef5e..0x0040f0b9`) | `nSave[2051..=2551]` (`0x803..=0x9f7`): 501 words × 16 × 2-bit slots = 8,016 IDs (`expanded_id = ((w - 0x803) << 4) + (16 - j) + 0x802`, `j = 15..=0`) | `((nSave[w] >> (j*2)) & 0x3) == 0` (omitted at `0x0040f04f`) | `state_2bit in {1, 2, 3}` matched in `SubEventDesc.txt` (`0x007826f0`, sets `bIsCompleted = 0` at `0x0078273d`) | Differentiating `1`/`2`/`3` completion semantics in `SubEventDesc.txt` is **U-2** | Grouped under `"Nhiệm vụ Thế giới"` (`0x00957ea8`). |
| **4. Random / Repeatable** (`kind = 2`) | `GetGameData(0x44)` (`0x0040f0be..0x0040f210`) | Count = `nSave[300] + (nSave[345] != 0)`; 3 fixed 4-slot records at `nSave[337..=340]`, `341..=344`, `345..=348` (`0x151`, `0x155`, `0x159`) | `nSave[base] == 0` (omitted at `0x0040f178`) | `nSave[base] != 0` emits 4×`(id, val)` = 32 B, unpacked into 20 B record at `0x007829d0..0x00782a08` (**U-6**) | Slot cleared (`nSave[base] == 0`) | Section header `"Nhiệm vụ tuần hoàn"` (`0x009580a8`, TCVN3); detail rendered via `0x006f5d60`. |

**Empty-log rendering (`0x006f6cae..0x006f6d08`, `0x006f60e0..0x006f60f6`):** When all four sources return zero entries, `ListIndex` still clears cleanly (`0x006f6cbe`), inserts only non-selectable section headers (`kind = 0`), bounds-checks `OnListItemSel` (`0 <= idx < count`), and leaves `MsgBox_TaskStep` / `KUiTaskCan` empty (with empty-state label widgets `TxtNoCanBeReceivedTask`, `TxtNoCanNotBeReceivedTask`, and `TxtLevelLimitTip` loaded at `0x006f7406..0x006f743a`).

---

## 5. Proposed Read-Only Projection Contract (Preserving FEAT-16 Ownership) (Derived)

**Ownership boundary:**
- **FEAT-16 (`crates/jx2-quest`, wired into `GameSession` in `crates/jx2-app`)** is the single authoritative owner of `KPlayerTask` (`nSave`), `m_GTaskState`, `KPlayerNewTask` condition evaluators, quest TSV/INI catalogs (`MainEventDesc.txt`, `SubEventDesc.txt`, `F11_left.txt`, `F11_right.txt`, `gtask_main.txt`), NPC dialogues (`C2S 0x65`), and RandomTask callbacks (`C2S 0x4a`).
- **FEAT-15 (`crates/jx2-screens`)** never owns quest tables, never mutates quest state, and never emits quest C2S packets. It renders exclusively from an immutable projection returned by a read-only seam on `GameSession` (or a fixture implementing the same trait in screen-host tests).

```rust
/// Authoritative FEAT-16 -> FEAT-15 read-only quest log snapshot.
/// Produced by FEAT-16 (exposed via `GameSession::quest_log_view(&self)`) and
/// consumed read-only by `crates/jx2-screens` for the F11 quest log panel.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuestLogView {
    pub entries: Vec<QuestEntryView>,
    pub empty_hint: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuestFamily {
    /// GTask / NewTask (`GetGameData_Ex(0x25)`, max 10 active).
    GTask,
    /// Legacy Main-Event (`nSave[0..=2050]` excl. `301..=360`).
    MainEvent,
    /// Bit-packed Sub-Event (`nSave[2051..=2551]`, 2-bit slots).
    SubEvent,
    /// Random / repeatable 4-slot task (`nSave[337..=348]`).
    Repeatable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuestStatus {
    /// Accepted/active with no partial progress counter yet.
    Active,
    /// Active with tracked step or objective progress (current < target or step < finish_step).
    InProgress,
    /// All objectives satisfied / `step == finish_step` (`bIsCompleted == 1`).
    Completed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestObjectiveView {
    pub description: String,
    pub current: Option<u16>,
    pub target: Option<u16>,
    pub satisfied: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestStepView {
    pub step_index: u32,
    pub text: String,
    /// Matches legacy `<color=yellow>` highlight (`0x006f5fff`) for the current step.
    pub is_current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestEntryView {
    pub family: QuestFamily,
    /// Task/event/gtask identifier from its authoritative source table.
    pub quest_id: u32,
    /// Raw task-value backing slot when sourced from `nSave[0..65536]`.
    pub task_value_id: Option<u32>,
    pub title: String,
    pub brief: String,
    pub status: QuestStatus,
    pub objectives: Vec<QuestObjectiveView>,
    pub steps: Vec<QuestStepView>,
}
```

---

## 6. Proposed Downstream Implementation Slices (Derived)

Every slice below targets one crate boundary and names its concrete production caller and assembly-layer seam test. No production code is modified by `TASK-15-15`.

| Slice | Target Crate(s) & Scope | Concrete Production Caller | Assembly-Layer Seam Test |
| --- | --- | --- | --- |
| **Slice 1 — Quest S2C Codecs & `0x50` Fix** | `crates/jx2-protocol`: fix `S2cOpcode` `0x50` from `PlayerPkValueSync` (`Fixed(6)`) to `SyncTaskValue` (`Fixed(9)`); add `S2cSyncTaskValue`, `S2cGTaskStateSync` (`0x33/0x18`), `S2cGTaskNotify` (`0x33/0x17`), and `S2cTaskProgressText`/`S2cTaskProgressPacked` (`0x51`/`0x98` `msg_id=0x21`) variants to `ServerPacket`. | `ProtocolDispatcher::decode_s2c` (`crates/jx2-protocol/src/dispatcher.rs`) invoked by `GameSession::feed_network_frame` (`crates/jx2-app/src/game_session.rs`), pumped from `ScreenHost::poll_sessions` (`crates/jx2-screens/src/host.rs:1308-1312`). | `crates/jx2-protocol/tests/quest_protocol_tests.rs` (byte-exact round-trip & length validation for 9 B `0x50`, 10 B `0x33/0x18`, 10 B `0x33/0x17`, variable `0x51`/`0x98`) + `crates/jx2-app/tests/quest_session_sync_tests.rs` (feeds raw frames through `GameSession::feed_network_frame`). |
| **Slice 2 — Authoritative Quest Store & Projection (FEAT-16)** | `crates/jx2-quest` + `crates/jx2-app`: implement `TaskValueTable` (`[i32; 65536]`), `2051..=2551` 2-bit unpacker, `337..=348` repeatable unpacker, `GTask` active/condition state store, and `GameSession::quest_log_view(&self) -> QuestLogView`. | `GameSession::feed_network_frame` (writer) and `ScreenHost::draw_list` / `ScreenHost::handle_input_event` (`crates/jx2-screens/src/host.rs`) (read-only caller via `world.session.quest_log_view()`). | `crates/jx2-app/tests/quest_state_projection_tests.rs`: feeds raw `S2C 0x50`, `S2C 0x33/0x18`, and `S2C 0x98` (`0x21`) bytes through `GameSession::feed_network_frame` and verifies `quest_log_view()` transitions across **empty -> active -> in-progress -> completed**. |
| **Slice 3 — F11 Hotkey, Screen-Stack & Read-Only Panel (FEAT-15)** | `crates/jx2-app` + `crates/jx2-screens`: bind `KeyCode::F11` -> `CombatAction::OpenScreen(11)` in `ShortcutProfile::default_jx2()` (`crates/jx2-app/src/combat_input.rs:161-173`); register `F11_QUEST_LOG_HASH` layout in `world_item_layouts()` (`crates/jx2-screens/src/host.rs:160-169`); add `quest_log` module (`crates/jx2-screens/src/host/quest_log.rs`) mirroring `skill_screen.rs` with list selection, scroll, and `<color=yellow>` current-step highlight. | `ScreenHost::handle_input_event` (`crates/jx2-screens/src/host.rs:829-898`, routing `CombatAction::OpenScreen(11)` with repeat suppression and `!shell.has_modal() && !shell.has_focused_edit()`) and `ScreenHost::draw_list` (`crates/jx2-screens/src/host.rs:1328-1355`, drawing read-only overlay inside `draw_list_with_screen_overlay`). | `crates/jx2-screens/tests/quest_log_screen_tests.rs`: drives `ScreenHost` with `KeyDown(F11)` open/toggle/repeat-ignore, verifies `Esc` closes F11 before `SYSTEM_MENU_HASH`, verifies modal blocks F11, verifies empty/active/in-progress/completed `DrawList` text & selection updates from `QuestLogView`, and asserts `drain_outbound_packets().is_empty()`. |

---

## 7. Open Unknowns (`U-n`)

| ID | Gap | Owner | Reproducible Follow-Up Probe |
| --- | --- | --- | --- |
| **U-1** | **Initial login bulk sync path for `KPlayerTask` and `m_GTaskState`:** Delta emitters (`S2C 0x50` @ `0x007e64a2`/`0x007e66b1`, `S2C 0x33/0x18` @ `0x0064bfd6`) are verified, and client `KPlayerTask::SetSaveVal_inner` (`0x00446900`) has additional callers at `0x0048bbd3`, `0x0048c476`, and `0x0053d274`, but whether role login replays individual `S2C 0x50` frames or sends a bulk sync packet (e.g., `S2C 0x49` 3591 B or `S2C 0x92` 1028 B) is unobserved. | FEAT-16 (`TASK-16-04` / protocol sync) | Disassemble `z_unpacked.exe` `0x0048c476`, `0x0053d274`, `0x004eb810` (`S2C 0x49`), and `0x004ed8e0` (`S2C 0x92`), plus trace xrefs to `SO2GameSvrD` `"FillTaskValue"` (`VA 0x154de49`) or capture post-`S2C_SyncWorld` frames against local `SO2GameSvrD`. |
| **U-2** | **2-bit state values `{1, 2, 3}` in `nSave[2051..=2551]` & shipped TSV column schemas:** `GetGameData(0x43)` (`0x0040ef5e`) proves `0` = empty and `1..=3` are passed to `0x007826f0` (which sets `bIsCompleted = 0` at `0x0078273d`). The exact gameplay distinction among `1`/`2`/`3` and literal column headers of `MainEventDesc.txt`, `SubEventDesc.txt`, `F11_left.txt`, `F11_right.txt`, `gtask_main.txt`, `gtask_condition.txt`, and `taskid_status.txt` were not extracted from PAKs in this task. | FEAT-16 (`TASK-16-04`) | Extract those seven paths via `jx2-vfs` across `Client-2021-Offline-Original\data\{ui,settings,settings_c,update,update_c}.pak` and disassemble `0x00783950..0x00783c00` and `0x004c38b5` in `z_unpacked.exe`. |
| **U-3** | **Server-side emitters for `S2C 0x51` and `S2C 0x98` (`msg_id == 0x21`):** Client handlers `0x004eb470` (`0x51`) and `0x004eb560` (`0x98`) are observed in `z_unpacked.exe`, whereas scanning `SO2GameSvrD_unpacked_noshdr.bin` for immediate `mov byte [rbp-xx], 0x51/0x98` near `0x21` yielded 0 hits (packet likely constructed via a shared message-sender helper). | FEAT-16 (`TASK-16-04`) | Scan `SO2GameSvrD_unpacked_noshdr.bin` `.text` for indirect writers of `0x51`/`0x98` around `0x0064c000..0x00652000` and verify against a live monster-kill packet capture. |
| **U-4** | **`任务记事.ini` archive override precedence & coordinates:** `KUiTaskNote::LoadScheme` (`0x006f7780`) loads `"%s\任务记事.ini"` (`0x008956e0`) with verified section names, but exact widget coordinates and override precedence across `ui.pak`, `update.pak`, and `update_c.pak` remain unmeasured (`kui-layout-archive-inventory.md` A3). | `TASK-15-20` & Slice 3 | Resolve GBK path `\Ui\Ui3\任务记事.ini` across `ui.pak`, `update.pak`, and `update_c.pak` using `jx2-vfs` and parse with `jx2_ui::parse_layout`. |
| **U-5** | **`S2C 0x33` subtype `0x17` field semantics & `KUiNewTaskInfo` scope:** Wire fields (`u8, u8, u16, u32`) are verified on server (`0x0064cb9a`) and client (`0x004e9bc1` -> `CoreDataChanged(0x8f)`), but their semantic meanings and whether the separate `KUiNewTaskInfo` HUD tracker belongs to FEAT-15 or FEAT-16 are open. | FEAT-16 (`TASK-16-04`) | Trace callers of `SO2GameSvrD` `0x0064cb9a` and disassemble `z_unpacked.exe` `0x00634f7b..0x00635030` and `0x00708760`. |
| **U-6** | **RandomTask 4-slot field semantics (`nSave[337..=348]`) & `C2S 0x4a` bytes `+0x05..+0x08`:** `GetGameData(0x44)` (`0x0040f0be`) and `0x007829d0` prove the 3×4-slot unpack layout, and `SO2GameSvrD` `0x0066a3c6` reads only `+0x01` (`u32 task_id`) from `C2S 0x4a`, leaving `base+1..base+3` meanings and `C2S 0x4a` client sender bytes `+0x05..+0x08` unmapped. | FEAT-16 (`TASK-16-04`) | Disassemble `z_unpacked.exe` `0x00782620`, `0x006f5d60`, and `KCoreShell::OperationRequest` (`0x00417780`) branches emitting opcode `0x4a`. |

---

## 8. Reproduction Commands

Run from the repository root in PowerShell:

```powershell
# 1. Pin binary and script SHA-256 digests
(Get-FileHash "$env:TEMP\z_unpacked.exe" -Algorithm SHA256).Hash
(Get-FileHash "$env:TEMP\SO2GameSvrD_unpacked_noshdr.bin" -Algorithm SHA256).Hash
(Get-FileHash "D:\Games\Volam\Jx2_2017_Research\scratch\update_c_autoexec.lua" -Algorithm SHA256).Hash

# 2. Verify F11 activation, Open("tasknote"), Esc close, and KUiTaskNote lifecycle
objdump -d -M intel --start-address=0x0064a782 --stop-address=0x0064a7a6 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x0064b487 --stop-address=0x0064b4b3 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x0064b3c4 --stop-address=0x0064b3ff "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x006251fe --stop-address=0x0062520b "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x006f7930 --stop-address=0x006f7a9f "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x006f54c0 --stop-address=0x006f54ff "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x006f6260 --stop-address=0x006f631f "$env:TEMP\z_unpacked.exe"

# 3. Verify client S2C handlers (0x50, 0x33 sub 0x17/0x18, 0x51, 0x98) and GetGameData (0x25, 0x42, 0x43, 0x44)
objdump -s --start-address=0x008f76cc --stop-address=0x008f76d4 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x004ebe00 --stop-address=0x004ec06c "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x004e9bc1 --stop-address=0x004e9cb9 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x004eb470 --stop-address=0x004eb705 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x0040ee64 --stop-address=0x0040f211 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x005472b0 --stop-address=0x00547363 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x007827d9 --stop-address=0x00782836 "$env:TEMP\z_unpacked.exe"

# 4. Verify server emitters (S2C 0x50, S2C 0x33 sub 0x17/0x18) and C2S handlers (0x4a, 0x65)
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x7e64a2 --stop-address=0x7e64ea "$env:TEMP\SO2GameSvrD_unpacked_noshdr.bin"
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x64bff0 --stop-address=0x64c034 "$env:TEMP\SO2GameSvrD_unpacked_noshdr.bin"
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x64cbb8 --stop-address=0x64cc01 "$env:TEMP\SO2GameSvrD_unpacked_noshdr.bin"
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x66a3c6 --stop-address=0x66a433 "$env:TEMP\SO2GameSvrD_unpacked_noshdr.bin"
objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x66bd94 --stop-address=0x66be72 "$env:TEMP\SO2GameSvrD_unpacked_noshdr.bin"
```


---

## Addendum (2026-11-29) — planning corrections for TASK-15-15-01..03

1. **Correction — shortcut profile name (Observed, Rust scan).** `ShortcutProfile::default_jx2()` (cited in §1 and §6 Slice 3) does not exist. The production profile is `ShortcutProfile::sampled_default()` (`crates/jx2-app/src/combat_input.rs`, `SCREEN_KEYS` loop binding `F1..=F8` to `CombatAction::OpenScreen(1..=8)`), installed by `ScreenHost::attach_world_items` (`CombatInputRouter::new(ShortcutProfile::sampled_default())`). `ItemScreenController` consumes only `OpenScreen(3 | 4)` (`crates/jx2-ui/src/item_screen.rs`), so `OpenScreen(11)` reaches `ScreenHost`.
2. **Refinement — repeatable fill rule (Observed, `z_unpacked.exe` SHA-256 `83ba1862…5421e`, `objdump -d -M intel --start-address=0x0040f0be --stop-address=0x0040f212`).** The count query (`[ebp+0xc] == 0`) returns `nSave[300] + (nSave[345] != 0)` (`0x0040f0c4..0x0040f0fd`). The fill loop starts at base `0x151` and steps by 4 while `base <= 0x159` (`0x0040f128..0x0040f14d`), skips a base whose `nSave[base] == 0` (`0x0040f178`), emits four `(id, value)` pairs for `base..base+3` (`0x0040f17a..0x0040f1d5`), and stops once the emitted record count reaches the caller capacity `[ebp+0x10]` (`0x0040f1e6..0x0040f1f7`).
3. **Refinement — catalog gating (Derived from §4 rows 2–3).** `GetGameData(0x42)` / `GetGameData(0x43)` return every non-zero task value in range, but an entry is only listed after matching `MainEventDesc.txt` (`0x007827a0`) / `SubEventDesc.txt` (`0x007826f0`). `nSave` is a general task-variable table, so a projection that lists unmatched values would show non-quest counters. Until U-2 resolves the catalog schemas, Main-Event and Sub-Event entries must be catalog-filtered and are therefore absent in production.
4. **Refinement — consumer-less decoders (Derived).** No consumer exists for `S2C 0x33/0x17` (U-5) or `S2C 0x51`/`0x98` progress (target-name hash → GTask condition mapping is U-2). Slice 1 therefore adds framing only for `0x51`/`0x98` (`VariableU32AtOffset1`, minimum 7 B = opcode + `wLength` + `msg_id`) and leaves `0x33/0x17` on the generic `S2cPlayerAttr2Sync` path; typed decoding is owned by FEAT-16 (`TASK-16-04`).

## Addendum (2026-12-04) — FEAT-16 live binary & PAK resolution of `U-2`, `U-3`, and `U-6`

Full observed byte layouts, `g_FileNameHash` digests, PAK offsets, and disassembly proofs are recorded in [`quest-markers-and-crossmap-seam.md`](quest-markers-and-crossmap-seam.md) §§1–4; summary of closed unknowns:

1. **`U-2` (Quest TSV catalog schemas & `KGTaskClient::IsTaskFinished` — Observed):** Verified all 8 client TSV virtual paths in `settings_c.pak` / `settings.pak` / `update_c.pak`: `\settings\task\MainEventDesc.txt` (`0x181fc18f`), `\settings\task\SubEventDesc.txt` (`0x0b1cccf1`), `\settings\task\F11_left.txt` (`0x84336da6`), `\settings\task\F11_right.txt` (`0xcf12985d`), `\settings\gtask\gtask_main.txt` (`0xdcb39252`), `\settings\gtask\gtask_string.txt` (`0x4b566c9c`), `\settings\gtask\gtask_cond.txt` (`0xb56dc53e`), and `\settings\gtask\gtask_prize.txt` (`0x00a2bf14`). `KGTaskClient::IsTaskFinished` (`0x0045bb10..0x0045bb66`) tests `((nSave[3008 + (gtask_id / 32)] >> (gtask_id % 32)) & 1) != 0` for `gtask_id` in `1..=5120`.
2. **`U-3` (`S2C 0x51` / `S2C 0x98` typed progress frames — Observed):** `S2C 0x51` (`0x004eb470`) carries `[0x51, wLength:u32 LE, msg_id:u16 LE (=0x0021), text_tcvn3_nul...]`; `S2C 0x98` (`0x004eb560`) carries `[0x98, wLength:u32 LE, msg_id:u16 LE (=0x0021), cur_val:u16 LE, max_val:u16 LE, target_name_tcvn3_nul...]`.
3. **`U-6` (Quest abandon `KUiTaskCancel` vs `C2S 0x4a` `RandomTaskCallBack` — Observed):** `KUiTaskCancel` (`\ui\第三版\cancel_task.ini`, `0x425c3f5d`, `0x0073ca30 -> 0x0041ba11 -> 0x0050bd80`) abandons an active GTask via 6-byte **`C2S 0x26` (`C2sNotify`) `sub_opcode = 0x33`** with `param = ((task_id as u32) << 16) | 0x002a` (server handler `0x00665dd0`). `C2S 0x4a` (`RandomTaskCallBack`, `Fixed(9)`, `0x0041a295`) is a separate 9-byte callback `[0x4a, task_id:u32 LE, param1:u32 LE]`.


## Addendum (2026-12-04 — RE Review Correction)

1. **`U-2` correction (`observed`):** Supersedes the erroneous `\settings\task\*` paths, `gtask_string.txt`/`gtask_cond.txt`, unverified hashes (`0x181fc18f`, `0x0b1cccf1`, `0x84336da6`, `0xcf12985d`, `0xdcb39252`, `0x4b566c9c`, `0xb56dc53e`, `0x00a2bf14`), and erroneous `IsTaskFinished` VA `0x0045bb10..0x0045bb66` (`/ 32`, `1..=5120`) in the earlier `2026-12-04` addendum. The observed paths/hashes are `\ui\Common\task\{MainEventDesc.txt (0x1b23c774), SubEventDesc.txt (0xb8bbb39c), F11_left.txt (0xd200ad3f), F11_right.txt (0xd0edb4c0)}`, `\settings\gtask\{gtask_main.txt (0x26031f28), gtask_dialog.txt (0x12ce973c), gtask_condition.txt (0x0f584165), gtask_prize.txt (0x5661e694)}`, `\settings\player\taskid_status.txt` (`0x9fe063f4`), and `\settings\task\task_info.txt` (`0x53641b03`). The observed `KGTaskClient::IsTaskFinished` is `0x005475f0..0x0054769d`: `0 <= task_id <= 1240` (`0x4d8`), `quot = task_id / 31`, `rem = task_id % 31` (if `rem == 0`: `quot -= 1, bit = 30`; else `bit = rem - 1`), testing `(nSave[3008 + quot] >> bit) & 1 != 0` (matching `gtask_head.lua:61-70`). See [`quest-markers-and-crossmap-seam.md`](quest-markers-and-crossmap-seam.md) §§1–3 & Addendum.
2. **`U-6` correction (`observed`):** Server handler for `C2S 0x26` sub `0x33` is `0x0066716c` (`\script\global\c2s_execute_func.lua:main` -> `tGtNpcMain:cancel_main(nTaskID)`), NOT `0x00665dd0`.
