# Evidence: Server-Driven UI & Multiplexed S2C Dispatch (`0x7a`, `0x28`, `0x32/0x07`, `0x33`, `0x34`, `0x7c`)

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin` — SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`; `D:\Games\Volam\Dev2021\GameServer2021\script\**\*.lua`
- **Date:** 2026-12-16
- **Confidence:** `observed` for all client/server VAs, jump tables, wire layouts, Lua `Open(...)` table entries, `KUiCountDown` behavior, and `S2C 0x34` tag targets (individual section tags below); `derived` for Rust seam mapping and server-side semantics of non-UI `S2C 0x32`/`0x33` cases deferred to `R-06A` or domain tasks
- **Reproduce:**
  ```powershell
  $obj = 'C:\msys64\ucrt64\bin\objdump.EXE'
  $z = 'C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe'
  $s = 'D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin'
  & $obj -d -M intel --start-address=0x004e3fa0 --stop-address=0x004e4010 $z  # S2C 0x7a -> CDC 0x7c
  & $obj -d -M intel --start-address=0x0063491e --stop-address=0x00634990 $z  # CDC 0x7c -> KUiBattle 0x006c4210(1)
  & $obj -d -M intel --start-address=0x0072c880 --stop-address=0x0072ca80 $z  # KUiBattle::UpdateRank / BattleReportSync
  & $obj -d -M intel --start-address=0x004e5390 --stop-address=0x004e5480 $z  # S2C 0x28 jump table 0x004e5458 (0..=8)
  & $obj -d -M intel --start-address=0x00634f14 --stop-address=0x00634f90 $z  # CDC 0x8d -> KShortcutKeyCentre::ExcuteScript
  & $obj -d -M intel --start-address=0x00644770 --stop-address=0x00644a00 $z  # ExcuteScript
  & $obj -d -M intel --start-address=0x00641130 --stop-address=0x00641250 $z  # Lua Open dispatcher
  & $obj -d -M intel --start-address=0x0064b250 --stop-address=0x0064bb00 $z  # Lua Open target table (70 names @ 0x008fbba0)
  & $obj -d -M intel --start-address=0x004be830 --stop-address=0x004bf1c0 $z  # Talk / Say parsers
  & $obj -d -M intel --start-address=0x004bebe0 --stop-address=0x004bef60 $z  # Say parser (b_str_id != 0)
  & $obj -d -M intel --start-address=0x00650830 --stop-address=0x00650a30 $z  # KUiInformation2 close -> OperationRequest(0x14)
  & $obj -d -M intel --start-address=0x004bf1e0 --stop-address=0x004bf2c0 $z  # OperationRequest -> C2S 0x55 / 0x65
  & $obj -d -M intel --start-address=0x004bf7a0 --stop-address=0x004bfa80 $z  # OpenUiSync jump table 0x004bf980 (0x00..=0x15)
  & $obj -d -M intel --start-address=0x004e7850 --stop-address=0x004e7a20 $z  # S2C 0x32 sub 0x07 -> OpenUiSync
  & $obj -d -M intel --start-address=0x004e9594 --stop-address=0x004e9740 $z  # S2C 0x32 jump table (0x00..=0x51, 82 entries)
  & $obj -d -M intel --start-address=0x004e9740 --stop-address=0x004e9900 $z  # S2C 0x33 dispatch
  & $obj -d -M intel --start-address=0x004eaacc --stop-address=0x004eab80 $z  # S2C 0x33 jump table (0x00..=0x1e, 31 entries)
  & $obj -d -M intel --start-address=0x005087b0 --stop-address=0x00508900 $z  # S2C 0x34 dispatch
  & $obj -d -M intel --start-address=0x0050a644 --stop-address=0x0050a820 $z  # S2C 0x34 jump table (0x00..=0x8a)
  & $obj -d -M intel --start-address=0x0050a1be --stop-address=0x0050a240 $z  # tag 0x70 -> attr 0x18a
  & $obj -d -M intel --start-address=0x0050a4e1 --stop-address=0x0050a4f0 $z  # tag 0x7e/0x7f NO-OP
  & $obj -d -M intel --start-address=0x00421fc0 --stop-address=0x00422040 $z  # GetAttr(int) (state_add_book_attribute_value)
  & $obj -d -M intel --start-address=0x004bef70 --stop-address=0x004bf1d0 $z  # S2C 0x7c parser -> CDC 0x7e
  & $obj -d -M intel --start-address=0x00655600 --stop-address=0x00656780 $z  # KUiCountDown
  & $obj -d -M intel --start-address=0x0041b164 --stop-address=0x0041b1e0 $z  # OperationRequest(0x87) -> C2S 0x53
  & $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x006505a2 --stop-address=0x00650660 $s  # S2C 0x7a BattleReportSync
  & $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x00a2c976 --stop-address=0x00a2cb00 $s  # _PlayerBattleRankS emitter
  & $obj -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x01476880 --stop-address=0x014768a0 $s  # "_PlayerBattleRankS" string
  ```
- **Used by:** `R-03`, `TASK-05-15-01`, `TASK-05-15-02`, `TASK-05-15-03`, `TASK-05-15-04`, `TASK-16-07-01`, `TASK-16-07-02`, `TASK-16-07-03`, `TASK-15-31-01`, `TASK-15-31-02`, `TASK-15-32`

---

## 1. `S2C 0x7a` (`BattleReportSync`) vs `S2C 0x28/08` (`SendScript2Client` / UI Lua Execution)

**Confidence:** `observed` (client/server `objdump` + server Lua script corpus scan) — **Major protocol correction.**

1. **`S2C 0x7a` is NOT `DoScript` (`observed`):**
   - Client `0x004e3fa0` (dispatched from `KProtocolProcess` for opcode `0x7a`) copies payload to `CDC(0x7c)` -> `0x0063491e` -> `KUiBattle::0x006c4210(1)` -> `0x0072c880` (battlefield rank/report binary sync).
   - Server `SO2GameSvrD` `0x006505a2` -> `0x00a2c976` formats `_PlayerBattleRankS` (`0x01476880`) and emits `S2C 0x7a` (`[0x7a, wLength:u32 LE, payload...]`).
   - Therefore `game_session.rs:4925-4935` parsing `Open("EquipShop", ...)` from `ServerPacket::DoScript` (`0x7a`) was routing a battlefield report opcode to `EquipShop`; `S2cOpcode::DoScript` (`0x7a`) should be reclassified/typed as `BattleReportSync` (or routed to battlefield state in `TASK-16-07`).
2. **Actual `SendScript2Client` / UI Lua execution uses `S2C 0x28` `msg_type == 8` (`observed`):**
   - Client `0x004e5390` -> jump table `0x004e5458[8] = 0x004e543c` -> `CDC(0x8d)` -> `0x00634f14` -> `KShortcutKeyCentre::ExcuteScript` (`0x00644770`).
   - Runs in `\Ui\autoexec.lua` with `PlayerIndex = 1`; exposes the full Lua `Open(...)` target table at `0x008fbba0` (70 names, `0x00..=0x45`, dispatched through `0x00641130` / `0x0064b250`).
   - Server scripts (`GameServer2021\script\**\*.lua`) call `SendScript2Client` / `Open(...)` / `format("URL(...)")` / `Open[[EquipRecycle]]` / `Open[[JbzBox]]` / `Open[[luckybox]]` / `Add3EElf` / `SyncClear`, all arriving on `S2C 0x28` `msg_type == 8`.
   - Key `EquipShop` path: `script\equip_shop\equip_shop_head.lua:89,93` emits `Open([[EquipShop]], %d, [[%s]])` via `SendScript2Client` -> `S2C 0x28 msg_type == 8` -> `CDC 0x8d` -> `ExcuteScript` -> Lua `Open` (`0x0064b250`) index `0x2e` (`"EquipShop"`) -> `KUiEquipShop::OpenWindow` `0x006652a0`.
3. **Complete 70-entry Lua `Open(...)` target table (`0x008fbba0`, `0x00..=0x45`) (`observed`):**

| Idx | Name | Idx | Name | Idx | Name |
| :---: | :--- | :---: | :--- | :---: | :--- |
| `0x00` | `team` | `0x17` | `UiTip` | `0x2e` | `EquipShop` |
| `0x01` | `map` | `0x18` | `lifeskill` | `0x2f` | `meridian` |
| `0x02` | `status` | `0x19` | `compose` | `0x30` | `TaskFace` |
| `0x03` | `Items` | `0x1a` | `DynamicPass` | `0x31` | `TaskCancel` |
| `0x04` | `skills` | `0x1b` | `WorldMap` | `0x32` | `LargeMsg` |
| `0x05` | `system` | `0x1c` | `SceneMap` | `0x33` | `PetBook` |
| `0x06` | `friend` | `0x1d` | `Fairy` | `0x34` | `EquipEvolution` |
| `0x07` | `help` | `0x1e` | `neigua` | `0x35` | `ma` |
| `0x08` | `tasknote` | `0x1f` | `topscore` | `0x36` | `3v3` |
| `0x09` | `leftskill` | `0x20` | `SeriesPlate` | `0x37` | `XvxRank` |
| `0x0a` | `rightskill` | `0x21` | `BookCompose` | `0x38` | `nvnRoom` |
| `0x0b` | `commandline` | `0x22` | `CommonEnhanceItem` | `0x39` | `SysNotice` |
| `0x0c` | `options` | `0x23` | `NewTaskInfo` | `0x3a` | `chess` |
| `0x0d` | *(empty)* | `0x24` | `currency` | `0x3b` | `luckybox` |
| `0x0e` | *(empty)* | `0x25` | `Collection` | `0x3c` | `EquipRecycle` |
| `0x0f` | `chatroom` | `0x26` | `MailBox` | `0x3d` | `pop` |
| `0x10` | `newsmessage` | `0x27` | `Dumplings` | `0x3e` | `pvp` |
| `0x11` | `tongcreate` | `0x28` | `WLZB` | `0x3f` | `JbzBox` |
| `0x12` | `tongmanager` | `0x29` | `YunBiao` | `0x40` | `Charm` |
| `0x13` | `beset` | `0x2a` | `nvnHall` | `0x41` | `FightTeam` |
| `0x14` | `portrait` | `0x2b` | `DailyGuide` | `0x42` | `Fair` |
| `0x15` | `DiceWeave` | `0x2c` | `EquipGuide` | `0x43` | `EnhanceItem2` |
| `0x16` | `equrate` | `0x2d` | `MessageBox` | `0x44` | `LeftPearlBag` |
| — | — | — | — | `0x45` | `MonthlyGoals` |

---

## 2. `S2C 0x28` (`PlayerShowChat`, `msg_type 0..=8`)

**Confidence:** `observed` (`z_unpacked.exe` `0x004e5390..0x004e547c`, jump table `0x004e5458`; parsers `0x004be830`, `0x004bebe0`, `0x00650830..0x00650a30`, `0x004bf1e0`).

- Header (from `npc-dialogue-and-input-contract.md` §3 + Addendum 2026-12-04): `+0x00 = 0x28`, `+0x01..+0x05 = u32 wLength`, `+0x05 = u8 msg_type`, `+0x06..+0x0a = u32 color/dw_param`, `+0x0a = u8 flag1/b_str_id`, `+0x0b = u8 flag2/page_count`, `+0x0c = u8 b_callback_flag`, `+0x0d = u8 reserved`, `+0x0e.. = payload`.
- Dispatch (`0x004e5390`; `jmp 0x004e5458`; `cmp eax, 8; ja -> ret` so `>= 9` is dropped in `z_unpacked.exe`, while Rust `game_session.rs:4903-4908` handles `9` as system chat):

| `msg_type` | Legacy Handler VA | Behavior (`observed`) | Rust Status / Contract |
| :---: | :--- | :--- | :--- |
| `0` (`Talk`) | `0x004be830` | Sequential `KUiInformation2` pages (`+0x0e..` pipe-separated). `b_str_id != 0` resolves text via `0x00457b40`. `b_callback == 1` sets `[+0x482] = 1` and `[+0x484] = dw_param` (`+0x06..+0x0a`); closing `KUiInformation2` (`0x00650900`) calls `OperationRequest(0x14, dw_param, 0)` -> `0x00419044` -> `0x004bf1e0` -> 10-byte `C2S 0x55` (`sub_opcode = 0x01`, `param1 = 0`, `param2 = dw_param`). | Rust ignores `b_str_id`/`b_callback`; `TASK-05-15` preserves raw bytes/fields, `TASK-16-07` emits `C2S 0x55/0x01` on final-page close when `b_callback == 1`. |
| `1` (`Say`) | `0x004bebe0` | Branching `KUiMsgSel`. `b_str_id != 0` (`0x004bed4f`) reads `u32 str_id` at `+0x0e..+0x12` (resolved via `0x00457b40`), then pipe-separated options at `+0x12..`. Standard reply = `C2S 0x55/0x01`. | Rust ignores `str_id`; `TASK-05-15`/`TASK-16-07` decode `str_id` and options at `+0x12`. |
| `2..=4` (`News`) | `0x004bff10` | News marquee/announcement. | Handled (`game_session.rs:4909-4914`). |
| `5` (`NO-OP`) | `0x004e5452` | No-op (`jmp` to ret). | Currently dropped; `TASK-16-07` routes `Noop`. |
| `6` (`PlayMusic`) | `0x004e543c`? (case 6) | `g_pSound` (`[0x9bcbb0]`) vtable `[+0x1c](msg, flag1)`. | Currently dropped; `TASK-16-07` routes `PlayMusic { path, looped }`. |
| `7` (`PlaySound`) | case 7 | `g_pSound` (`[0x9bcbb0]`) vtable `[+0x08](msg, 0, [0xa64e38], 0)`. | Currently dropped; `TASK-16-07` routes `PlaySound { path }`. |
| `8` (`ExcuteScript`) | `0x004e543c` | `CDC(0x8d)` -> `0x00634f14` -> `KShortcutKeyCentre::ExcuteScript` (`0x00644770`), running `\Ui\autoexec.lua` Lua (`PlayerIndex = 1`). | Currently dropped (`U-22-35-3`); `TASK-16-07` routes `DoScript(script)` via `parse_do_script_command` against the 70-name `0x008fbba0` table. |
| `>= 9` | — | No-op (`cmp eax, 8; ja`). | Rust handles `9` separately as system chat. |

---

## 3. `S2C 0x32` (`0x00..=0x51`) & `OpenUiSync` (`0x32/0x07`, `0x00..=0x15`)

**Confidence:** `observed` for `OpenUiSync` (`0x004bf7a0`, jump table `0x004bf980`) and `S2C 0x32` jump table (`0x004e9594`); `derived` / `R-06A` for non-UI `0x32` subtypes.

1. **Authoritative `OpenUiSync` (`S2C 0x32` sub `0x07`) table (`0x004bf7a0`, jump table `0x004bf980`) (`observed`):**
   - Bounds check: `cmp ui_id, 0x15; ja ret` -> **only `0x00..=0x15` (22 entries) are valid**.
   - **Invalidated provisional/fabricated IDs:**
     - `0x0018` (`battlefield.rs`), `0x0019` (`arena.rs`), `0x001a` (`bounty.rs`) are **all `> 0x15`** and unreachable in `z_unpacked.exe`.
     - `1001` (`help.rs`), `1002`/`1003` (`alerts.rs`) are fabricated and invalid.
   - Authoritative replacements: Battlefield = `0x06` (`CDC 0x7a`, `主界面-战场-公用底图.ini`), Arena = `0x0a` (`CDC 0x83`, `比武大会-公用底图.ini`), Help = Lua `Open("help")` (`0x07`), Alerts = client-polled HUDs (per `R-02`), Bounty = `S2C 0x33/0x17` (`CDC 0x8f`) / Lua `Open("YunBiao")`.

| `ui_id` | Legacy `CDC` / Action | Target Layout / Screen (`observed`) |
| :---: | :--- | :--- |
| `0x00` | `CDC 0x39` | `镶嵌界面.ini` |
| `0x01` | `CDC 0x3d` | `主界面-技能分页-公用底图.ini` / `m秘籍附页.ini` |
| `0x02` | `CDC 0x3b` | `爻石合成.ini` |
| `0x03` | `CDC 0x3c` | `材料提炼.ini` |
| `0x04` | `CDC 0x3a(param, 0)` | `物品强化.ini` |
| `0x05` | `CDC 0x79` | `玄秘提取.ini` |
| `0x06` | `CDC 0x7a` | `主界面-战场-公用底图.ini` (**Battlefield**) |
| `0x07` | `CDC 0x3a(param, 1)` | `物品强化.ini` |
| `0x08` | `CDC 0x3a(param, -1)` | `物品强化.ini` |
| `0x09` | `CDC 0x82` | `八卦-打散.ini` |
| `0x0a` | `CDC 0x83` | `比武大会-公用底图.ini` (**Arena**) |
| `0x0b` | `CDC 0x84` | `LuckyEnhanceEquipment.ini` |
| `0x0c` | `CDC 0x85` | `UpgradeSwordCollectorEquipment.ini` |
| `0x0d` | `CDC 0x86` | NO-OP |
| `0x0e` | `CDC 0x3e` | `摆摊管理界面.ini` (**Stall**) |
| `0x0f` | `CDC 0x8c` + fallthrough `CDC 0x91` | `线下交易.ini` + `ComposeMount.ini`/`NewbieGift.ini` |
| `0x10` | `CDC 0x91` | `ComposeMount.ini` / `NewbieGift.ini` |
| `0x11` | NO-OP | NO-OP |
| `0x12` | `CDC 0x3a(param, -3)` | `物品强化.ini` |
| `0x13` | `CDC 0x3a(param, 3)` | `物品强化.ini` |
| `0x14` | `CDC 0x9f` | `磨刀石.ini` |
| `0x15` | `CDC 0x3a(param, -4)` | `物品强化.ini` |

2. **`S2C 0x32` jump table `0x004e9594` (`0x00..=0x51`, 82 entries) (`observed`; non-UI semantics `derived` / `R-06A`):**
   - **Handled in Rust (16 `attr_id`s, not 13):** 12 in `dispatcher.rs:724-755`, `0x2b` in `game_session.rs:5335`, `0x03/0x0f/0x10` in `sync.rs:504-522`.
   - **Already tasked:** `0x24` (IBShop `S2cOpenIbShopSync`, `TASK-05-14`/`TASK-14-09`) and `0x44` (`Tinh Lực`, `TASK-15-27`).
   - **Verified NO-OPs in `z_unpacked.exe`:** `0x04`, `0x06`, `0x09`, `0x25`.
   - **Remaining entries (`R-06A` / domain handoffs):** all other `0x00..=0x51` sub-opcodes route to `CDC` notifications or domain handlers (`0x00`, `0x01`, `0x02`, `0x05`, `0x07` `OpenUiSync` handled via `S2cOpenUiSync`, `0x08`, `0x0a..=0x0e`, `0x11..=0x23`, `0x26..=0x2a`, `0x2c..=0x43`, `0x45..=0x51`) — see jump table `0x004e9594` for exact VAs.

---

## 4. `S2C 0x33` (`0x00..=0x1e`, 31 entries)

**Confidence:** `observed` (`z_unpacked.exe` `0x004e9740`, jump table `0x004eaacc`); non-handled domain semantics `derived` / deferred to domain tasks.

- **Rust status (4 handled subtypes):** `0x00`, `0x0b` (**`ItemMoved`**, NOT `0x16` — claim typo correction), `0x17`, `0x18`.
- **Legacy jump table `0x004eaacc` covers `0x00..=0x1e` (31 entries):**
  - `0x00`: handled (`Exp` sync / existing).
  - `0x03`: emits `CDC 0x28`.
  - `0x04`: emits `CDC 0x02`.
  - `0x0b`: `ItemMoved` (handled).
  - `0x17`: handled (`CDC 0x8f`, bounty/`YunBiao` trigger).
  - `0x18`: handled.
  - `0x1e`: emits `CDC 0xcb`.
  - Other entries (`0x01, 0x02, 0x05..=0x0a, 0x0c..=0x16, 0x19..=0x1d`) dispatch to domain handlers/CDC; non-UI/domain semantics deferred to domain tasks and `R-06A`.

---

## 5. `S2C 0x34` (`0x00..=0x8a`) & `U-BK-1` Closure

**Confidence:** `observed` (`z_unpacked.exe` `0x005087b0`, jump table `0x0050a644`, `0x0050a1be`, `0x0050a4e1`, `0x00421fc0`).

1. **All 7 previously unmapped tags resolved (`observed`):**

| Tag | Legacy Handler / Effect (`observed`) | Rust `sync.rs` Action (`TASK-05-15`) |
| :---: | :--- | :--- |
| `0x0c` | `KNpc::0x4a9a60(1, (v >> 12) & 0xf, v & 0xfff)` writing `[npc+0x2e4 + slot*2]` | Store extra slot 0/1 (tag `0x0c` slot table `+0x2e4`) |
| `0x0d` | `KNpc::0x4a9a60(2, (v >> 12) & 0xf, v & 0xfff)` writing `[npc+0x2e8 + slot*2]` | Store extra slot 2/3 (tag `0x0d` slot table `+0x2e8`) |
| `0x1b` | `attr[0x04] = (v as i16) >> 8`, `attr[0x03] = v & 0xff`, fires `CDC(2, 0, 0)` | Write `attr 0x04` (signed `(v as i16) >> 8`) and `attr 0x03` (`v & 0xff`) |
| `0x2d` | `attr[0x50]` | `attr_writes.push((0x50, ...))` |
| `0x2e` | `attr[0xc3]` | `attr_writes.push((0xc3, ...))` |
| `0x7e` | NO-OP (`0x0050a4e1`) | Keep no-op (`0x7e | 0x7f => {}`) |
| `0x7f` | NO-OP (`0x0050a4e1`) | Keep no-op |

2. **Synthetic `0x1_0000+tag` sink audit (13 tags, not 14) (`observed`):**
   - `0x5d`/`0x5e` are handled separately (`attr 0x142` / `0x144`); `0x59..=0x5c` are already tasked by `R-01` (`TASK-14-09`, Account Gold Coin & `CollectionCoin`).
   - Remaining **9 tags** currently dumped to `0x1_0000 + tag` (`sync.rs:877-882`) resolve to exact offsets:

| Tag | Legacy Target (`observed`) | `GetGameData` Index / Rust Contract (`TASK-05-15`) |
| :---: | :--- | :--- |
| `0x41` | `[npc+0x35e0]::0x51a6a0(0, v & 0x7ff, v >> 11)` | Typed field / attr (`0x51a6a0` call arguments) |
| `0x46` | hi16 of `KPlayer+0x1519c` | `GetGameData` idx `0x00` (hi16) |
| `0x47` | lo16 of `KPlayer+0x1519c` | `GetGameData` idx `0x00` (lo16) |
| `0x5f` | hi16 of `KPlayer+0x6668` | `GetGameData` idx `0x01` (hi16) |
| `0x60` | lo16 of `KPlayer+0x6668` | `GetGameData` idx `0x01` (lo16) |
| `0x61` | `KPlayer+0x6674` | `GetGameData` idx `0x11` |
| `0x69` | `KPlayer+0x200` | Typed field / attr |
| `0x80` | `KNpc+0x3a1c = (v > 0)` | Typed bool/attr |
| `0x81` | `KNpc+0x3a20` | `GetGameData` idx `0x2b` |

3. **`U-BK-1` CLOSED (`observed`):**
   - `S2C 0x34` tag `0x70` (`0x0050a1be`) writes `attr 0x18a` and fires `CDC(0x53, 0xb/0x9, 0)`.
   - `0x00421fc0` is `GetAttr(int)` (`state_add_book_attribute_value`).
   - `crates/jx2-world/src/sync.rs:875` already stores `attr_writes.push((0x18a, i32::from(value as i16)))`.
   - `crates/jx2-app/src/game_session.rs:1145` only needs to read `self.world.entity_attr(local_npc, 0x18a).unwrap_or(0)` instead of `const BONUS_0X18A: i32 = 0`.

---

## 6. `S2C 0x7c` (`CountDownDialog` / `KUiCountDown`)

**Confidence:** `observed` (`z_unpacked.exe` `0x004bef70`, `0x00655600..0x00656780`, `0x0041b164`).

1. **Wire layout (`0x004bef70`):** `+0x00 = 0x7c`, `+0x01..+0x05 = u32 wLength`, `+0x05..+0x07 = u16 duration_or_flag` (seconds), `+0x07..+0x0b = u32 callback_id`, `+0x0b.. = question|opt0|opt1|opt2` (up to 3 options) -> fires `CDC(0x7e)`.
2. **`KUiCountDown` (`0x00655600..0x00656780`, `倒计时.ini`):**
   - Widgets: `Info`, `FirstBtn` (`+0x430`), `BtnClose` (`+0x6a4`).
   - `duration_or_flag` (`+0x05 u16`) is in **seconds** (`[+0x918]`), ticked via `_time64` at `0x006558c0..0x00655954`.
   - **Expiry closes locally** (`0x006555c0(0)`) **without sending `C2S 0x53`** (current `npc_dialog.rs:267-277` wrongly emits choice `0` on timeout).
   - **`FirstBtn` (`+0x430`) sends `choice = 1`; `BtnClose` (`+0x6a4`) sends `choice = 0`** via `OperationRequest(0x87)` (`0x0041b164`) -> 6-byte `C2S 0x53` `[0x53, choice:u8, callback_id:u32 LE]`, guarded by one-shot `[+0xb30]`.
3. **Rust seam:** `NpcDialogState` (`crates/jx2-app/src/npc_dialog.rs:258-295`) is the single source of truth (`TASK-15-32`); `host/alerts.rs` must stop duplicating countdown state and inverting choices (`FirstBtn`/`BtnClose`).

---

## Addendum (2026-12-17)

1. **`KNpc::0x4a9a60` (`S2C 0x34` tags `0x0b`, `0x0c`, `0x0d`) exact slot indices (`observed`, `z_unpacked.exe` `0x004a9a60..0x004a9b00`, `0x00508b1b..0x00508bf3`):**
   - `arg0 = 0` (tag `0x0b`, `0x00508b43`): writes `[npc + clamped_slot*2 + 0x2e0]` -> `EntityEquipment::extra_slots[clamped_slot]` (`0..=1`).
   - `arg0 = 1` (tag `0x0c`, `0x00508b8d`): writes `[npc + clamped_slot*2 + 0x2e4]` -> `EntityEquipment::extra_slots[2 + clamped_slot]` (`2..=3`, correcting §5 table note `0/1`).
   - `arg0 = 2` (tag `0x0d`, `0x00508bd7`): writes `[npc + clamped_slot*2 + 0x2e8]` -> `EntityEquipment::extra_slots[4 + clamped_slot]` (`4..=5`, correcting §5 table note `2/3`).
   - In all three cases, `slot = ((value >> 12) & 0xf) as usize`, `clamped_slot = if slot >= 2 { 0 } else { slot }` (`0x004a9a84..0x004a9a8a`), and the stored 16-bit value is `value & 0x0fff`.
2. **`S2C 0x28` `Talk` (`0x004be830`) vs `Say` (`0x004bebe0`) `b_str_id != 0` encoding (`observed`, `z_unpacked.exe` `0x004be97c..0x004be99b`, `0x004bea91..0x004beab0`, `0x004bed4f..0x004bedbe`):**
   - `Talk` (`msg_type == 0`): splits the NUL-terminated string at `+0x0e..` on `'|'` (`0x7c`) and, when `b_str_id != 0`, converts each page token with `atoi` (`call DWORD PTR ds:0x85f718`) before passing the integer ID to `0x00457b40`.
   - `Say` (`msg_type == 1`): when `b_str_id != 0`, reads a raw 4-byte LE `u32 str_id` directly at `+0x0e..+0x12` (`mov ecx, DWORD PTR [eax+0xe]` at `0x004bed63`), then reads pipe-separated options starting at `+0x12` (`add eax, 0x12` at `0x004bedb3`).
