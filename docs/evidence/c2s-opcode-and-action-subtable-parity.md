# Evidence: C2S Opcode & Action Sub-Table Parity

- **Binaries:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `SO2GameSvrD_unpacked.bin` (`D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin`) — SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`
- **Date:** 2026-12-16
- **Confidence:** `observed` for all `SO2GameSvrD` `KProtocolProcess` handler VAs, `C2S 0x26/0x55/0x57/0x54/0x48/0x68/0x6a` jump tables and case VAs, and `z_unpacked.exe` C2S builder VAs; `derived` for Rust anchor reconciliation (`opcode.rs`, `dispatcher.rs`, `game_login.rs`, `chat.rs`, `friends.rs`, `guild.rs`, `game_session.rs`, `shop.rs`, `arena.rs`, `bounty.rs`); `inferred` for downstream UI/domain wiring delegated to `R-08A`, `R-08B`, `R-12A`, `R-12B`, `R-13`, `R-18A`
- **Reproduce:**
  ```powershell
  $obj = 'C:\msys64\ucrt64\bin\objdump.EXE'
  $z = 'C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe'
  $s = 'D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin'
  & $obj -d -M intel --start-address=0x00663124 --stop-address=0x00663a70 $s  # KProtocolProcess C2S ctor (71 handlers + 13 NULL)
  & $obj -d -M intel --start-address=0x004e41f0 --stop-address=0x004e4265 $z  # C2S 0x4f ping-echo of S2C 0x73
  & $obj -d -M intel --start-address=0x00418e7c --stop-address=0x00419880 $z  # C2S 0x72 Friend/Relation builders (0x00, 0x01, 0x0d)
  & $obj -d -M intel --start-address=0x006648f8 --stop-address=0x00668140 $s  # C2S_Notify (0x26) jump table 0x013ab0c0
  & $obj -d -M intel --start-address=0x00663e8e --stop-address=0x006648f8 $s  # C2S_NotifyBig (0x55) jump table 0x013aa9d4
  & $obj -d -M intel --start-address=0x0066b164 --stop-address=0x0066b57a $s  # C2S_MasterPrentice (0x57) jump table 0x013ab4f8
  & $obj -d -M intel --start-address=0x0066aaa6 --stop-address=0x0066b0bc $s  # C2S_ItemLockOp (0x54) jump table 0x013ab3e8
  & $obj -d -M intel --start-address=0x0082f906 --stop-address=0x00830000 $s  # C2S 0x48 NewTongHandler 31 subs
  & $obj -d -M intel --start-address=0x005086c0 --stop-address=0x00508720 $z  # [0x26, 0x68] FightTeam
  & $obj -d -M intel --start-address=0x0050d120 --stop-address=0x0050d180 $z  # [0x26, 0x6a] WantedBoss
  & $obj -d -M intel --start-address=0x0043df00 --stop-address=0x0043eb65 $z  # top-level C2S 0x68 builders (11)
  & $obj -d -M intel --start-address=0x00559360 --stop-address=0x00559420 $z  # top-level C2S 0x6a builder (20 B)
  & $obj -d -M intel --start-address=0x0066c09c --stop-address=0x0066c106 $s  # C2S 0x68 -> 0x00c9ec4e
  & $obj -d -M intel --start-address=0x0066a264 --stop-address=0x0066a328 $s  # C2S 0x6a -> 0x00de8a5c
  ```
- **Used by:** `R-06B`, `TASK-05-19-01`, `TASK-05-19-02`, `TASK-05-19-03`, `TASK-05-20-01`, `TASK-05-20-02`, `TASK-05-20-03`, `TASK-05-21-01`, `TASK-05-21-02`

---

## 1. Claim Validation Matrix (`R-06B`) & Unknowns Resolved

### Claim 1 — `20/84` C2S `RawUnknown` Breakdown & `U-23-PROTO-1`

**Verdict:** **Confirmed** (with line-anchor drift and `VarU32` framing bug discovery).

- `G_N_PROTOCOL_SIZE` (`crates/jx2-protocol/src/opcode.rs:35-121`) has 85 entries (`0x1F..=0x73`, `84` usable `0x20..=0x73`); `C2sOpcode` (`opcode.rs:153-237`, stale doc `:149` says `71`) has `83` variants (`0x21` absent, handled pre-game by `GameServerLoginRequest` in `crates/jx2-protocol/src/game_login.rs:34,53-83`, 97 B).
- `ProtocolDispatcher::decode_c2s` (`crates/jx2-protocol/src/dispatcher.rs:1002-1252`) dispatches `20` slots as `ClientPacket::RawUnknown`:
  - `1` pre-game `0x21`;
  - `1` Out-of-Scope `0x49 GamePlugAnti` (`R-18A`);
  - `9` in-scope named no-codec (`0x47, 0x4b, 0x52, 0x5f, 0x60, 0x66, 0x67, 0x68, 0x6a`);
  - `9` `Unverified*` (`0x2f, 0x4e, 0x4f, 0x56, 0x5d, 0x5e, 0x70, 0x72, 0x73`).
- **`U-23-PROTO-1` RESOLVED:** `SO2GameSvrD` `KProtocolProcess` ctor (`0x00663124..0x00663a70`, `71` registered handlers + `13` NULL slots) plus `z_unpacked.exe` `[+0x242b10]` scan prove:
  - **`0x4f`** (`9` B): active ping-echo of `S2C 0x73` (`z_unpacked.exe 0x004e41f0..0x004e4265`: `[0x4f, param1:u32, param2:u32, flag:u8]`), handled at gateway/network layer (not in server `KProtocolProcess`).
  - **`0x72`** (`VarU32`): active Friend/Relation Relay protocol (`z_unpacked.exe 0x00418e7c`, `0x00418fa8`, `0x0041983c`; routed to Relay like `0x71`).
  - Remaining **`7`** slots (`0x2f, 0x4e, 0x56, 0x5d, 0x5e, 0x70, 0x73`) are `NULL` in `SO2GameSvrD` `KProtocolProcess` with `0` top-level `SendPackToServer` builders in `z_unpacked.exe` (`0x00507d00` is `[0x26, 0x2f]`, not top-level `0x2f`) -> `UnusedNullSlot`.
- **Framing Bug Found:** `crates/jx2-protocol/src/opcode.rs:357,361,365,373,393` wrongly declare `0x66, 0x67, 0x68, 0x6a, 0x72` as `VariableU16AtOffset1`; both binaries prove all 5 use **`VariableU32AtOffset1`** (`u32_le` length at `+1..+5`).
- **Line-anchor drift noted:** `opcode.rs:35-237`, `dispatcher.rs:427-498` (`ClientPacket`) & `1002-1252` (`decode_c2s`), `crates/jx2-app/src/shop.rs:1193-1199` (not `jx2-item`), `game_session.rs:2503` (`open_extended_say_dialog`), `:2745` (`0x51`), `:2812` (`0x4a`).

### Claim 2 — `C2S 0x26` (`C2S_Notify`)

**Verdict:** **Partially Confirmed (zero-caller sub-claim REFUTED).**

- Server `C2S_Notify` (`0x006648f8`, jump table `0x013ab0c0`, `cmp eax, 0x6e`) has **`111`** slots (`0x00..=0x6e`): **`107` active** + **`4` default no-ops** (`0x09, 0x0a, 0x0b, 0x13`).
- Rust maps/emits **`28 / 111`**:
  - `7` dedicated structs: `0x00, 0x02, 0x04, 0x0c, 0x10..=0x12`;
  - `10` named `C2sNotify` constants: `0x03, 0x07, 0x0d, 0x14, 0x33, 0x3f..=0x42, 0x67`;
  - `11` inline raw sub-opcodes: `0x06, 0x0e, 0x0f, 0x2b..=0x2d, 0x48, 0x49, 0x4c, 0x4d, 0x50`.
- Plus `2` owned by `TASK-05-14` (`0x21, 0x23`), leaving **`77` active unmapped `0x26` sub-opcodes**.
- **`0` of the 28 mapped sub-opcodes are orphaned** (`0x0d, 0x33, 0x3f..=0x42, 0x67` all have live production callers).

### Claim 3 — `C2S 0x55` (`C2S_NotifyBig`)

**Verdict:** **Confirmed** (crate path `crates/jx2-app/src/shop.rs:1193-1199`).

- Server `C2S_NotifyBig` (`0x00663e8e`, jump table `0x013aa9d4`, `cmp eax, 0x9`) has `10` active cases (`0x00..=0x09`):
  - `0x00` (`R-01`/`TASK-05-14`), `0x01` (Talk/Say callback `0x00664141`), `0x03` (`equip_shop.lua` `0x00664225`) mapped;
  - **`7` unmapped**: `0x02` (`0x00664175`), `0x04` (`0x006643f1`), `0x05` (`0x00664424`), `0x06` (`0x0066458e`, `\settings\static_script\global\daliy_reg_award.lua`), `0x07` (`0x006646ea`, Common Enhance), `0x08` (`0x00664765`, `\script\function\invite_code\ic_head.lua::GetInviteAward`), `0x09` (`0x006647cb`, `\script\isolate\online_activites\monthly_goals\mg_head.lua::mg_GetTaskAward`).

### Claim 4 — `C2S 0x57` (`C2S_MasterPrentice`)

**Verdict:** **Confirmed.**

- Server `C2S_MasterPrentice` (`0x0066b164`, jump table `0x013ab4f8`, `cmp eax, 0xe`) has `15` cases (`0x00..=0x0e`): `0x06` & `0x0e` named/called; `13` unnamed/unwired (`0x00..=0x05, 0x0a, 0x0c/0x0d` Relay ops via `0xa840a0`/`0xa85dde`/`0xa84322`, `0x07` `\script\master_prentice\some_op.lua::_master_transfer`, `0x08` `_master_lalala`, `0x09` `_prentice_transfer`, and `0x0b` empty server no-op `0x0066b56f`).
- Wire naming in `FEAT-05`; UI/domain wiring handed off to `R-12B`.

### Claim 5 — `C2S 0x72` & `U-23-PROTO-2` RESOLVED

**Verdict:** **Confirmed.**

- `crates/jx2-social/src/friends.rs:375-467` builds `RawUnknown { opcode: 0x72 }` with `u32_le` length (`VarU32`) for subs `0x02, 0x03, 0x08` (called in production via `host/friends.rs:252`).
- `z_unpacked.exe` also builds `VarU32` `0x72` for subs `0x00` (`0x00418e7c`), `0x01` (`0x00418fa8`), and `0x0d` (`0x0041983c`, 7 B).
- Replace with typed `C2sFriendRelation` (`VariableU32AtOffset1`).

### Claim 6 — `GameSessionParityExt`, `0x48`, `0x54`, `0x65`

**Verdict:** **Partially Confirmed (`0x48` missing-20-codecs REFUTED).**

- `29/36` `GameSessionParityExt` methods ARE called in production; `5` opcodes are truly orphaned (`0x2d` IdentifyItem, `0x3d..=0x3f` Interactive*, `0x65` PlayerSelectResult gated on unwired `open_extended_say_dialog`); `send_new_tong_handler` (`0x48`) & `send_item_lock_op` (`0x54`) are unused trait duplicates (emitted via direct `GameSession` methods); `request_catch_life_skill` (`:2745`) & `request_random_task_callback` (`:2812`) are unused duplicate wrappers.
- **`C2S 0x48`** (`SO2GameSvrD 0x0082f906`, `0x01..=0x1f` = 31 subs): All `31/31` codecs are ALREADY implemented (`30` `C2sNewTongHandler` in `crates/jx2-protocol/src/chat.rs:1371-1595` + `0x12` `C2sTongChatSend`). Remaining gap is `18` `SubXX` placeholder names + `3` `Unsupported` returns in `crates/jx2-social/src/guild.rs:1015,1036,1039` (`0x11, 0x16, 0x17`, domain state -> `R-12B`).
- **`C2S 0x54`** (`SO2GameSvrD 0x0066aaa6`, jump table `0x013ab3e8`, `0x00..=0x0e`): Server has `8` active ops (`0x01, 0x02, 0x03, 0x04 [CancelForceUnlock], 0x06, 0x0b, 0x0d [shares 0x06], 0x0e [shares 0x01]`) + `7` default no-ops (`0x00, 0x05, 0x07..=0x0a, 0x0c`); Rust defines all 8 in `C2sItemLockOp`, emits only `0x01`/`0x06` in production (UI wiring -> `R-08B`).

### Claim 7 — `C2S 0x68`/`0x6a`/`0x52` & `U-23-PROTO-3` RESOLVED

**Verdict:** **Partially Confirmed (Both top-level and `0x26` sub-commands exist independently!).**

- `z_unpacked.exe` emits `[0x26, 0x68]` (`0x005086c0`, 6 B -> server `0x0066582b`) and `[0x26, 0x6a]` (`0x0050d120`, 6 B -> server `0x00667e7b`), **AND** also emits top-level **`C2S 0x68`** (`0x0043df00..0x0043eb65`, 11 builders -> server `0x0066c09c -> 0x00c9ec4e`, `VarU32`, `17` subs `0x00..=0x10`) and top-level **`C2S 0x6a`** (`0x00559360`, 20 B `[0x6a, 0x13:u32_le, sub_cmd:u8, 0u16, param1..3:u32_le]` -> server `0x0066a264 -> 0x00de8a5c`, `VarU32`, `6` subs `0x00..=0x05`).
- `crates/jx2-screens/src/host/arena.rs:264-294` (`0x68`, passing zero-filled Create/Join bodies) and `crates/jx2-screens/src/host/bounty.rs:223-269` (`0x6a`, `0x52` `C2S_RollAItem` 10 B) emit `RawUnknown`; migrate them to typed codecs (`TASK-05-19`), with Create/Join UI payload fields handed off to `R-13`.

---

## 2. Complete 84-Slot `SO2GameSvrD` C2S Dispatch Table (`0x20..=0x73`)

All server VAs observed in `SO2GameSvrD_unpacked.bin` `KProtocolProcess` ctor (`0x00663124..0x00663a70`: `71` registered handlers + `13` NULL slots). Rust status reflects current `C2sOpcode` / `decode_c2s`.

| Opcode | Server Handler (`SO2GameSvrD` VA + Symbol) | Rust `C2sOpcode` Status | Notes / Handoffs |
| :---: | :--- | :--- | :--- |
| `0x20` | `NULL` | `SyncTime` (typed, 5 B) | Server NULL; client keepalive |
| `0x21` | `NULL` | absent from `C2sOpcode` | Pre-game `GameServerLoginRequest` (`game_login.rs:34,53-83`, 97 B) |
| `0x22` | `NULL` | `SyncEnd` (typed, 1 B) | Server NULL; handshake sync-end |
| `0x23` | `0x00663bd4 C2S_NpcCommandSync` | `NpcCommandSync` (typed) | — |
| `0x24` | `0x00663d08 C2S_NpcImmedCommandSync` | `NpcImmedCommandSync` (typed) | — |
| `0x25` | `0x00663dce C2S_PlayerMoveItem` | `PlayerMoveItem` (typed) | — |
| `0x26` | `0x006648f8 C2S_Notify` | `Notify` (envelope + 7 structs) | 111 subs: `28` mapped, `2` `TASK-05-14`, `77` unmapped -> `TASK-05-21` |
| `0x27` | `0x00668140 C2S_PlayerBuyCmd` | `PlayerBuyCmd` (typed) | — |
| `0x28` | `0x006681d8 C2S_PlayerAddProperty` | `PlayerAddProperty` (typed) | — |
| `0x29` | `0x006682d0 C2S_SetQuickBar` | `SetQuickBar` (typed) | — |
| `0x2a` | `0x00668b88 C2S_Team` | `Team` (typed) | — |
| `0x2b` | `0x00668a2a C2S_PK` | `Pk` (typed) | — |
| `0x2c` | `0x00668da4 C2S_ItemBeset` | `ItemBeset` (typed) | — |
| `0x2d` | `0x00669582 C2S_IdentifyItem` | `IdentifyItem` (typed) | Orphaned sender `0x2d` -> `TASK-05-20`; UI `R-08A` |
| `0x2e` | `0x00669114 C2S_ItemCompose` | `ItemCompose` (typed) | — |
| `0x2f` | `NULL` | `Unverified0x2f` (`RawUnknown`) | `UnusedNullSlot` |
| `0x30` | `0x006691a4 C2S_ItemEnhance2` | `ItemEnhance2` (typed) | — |
| `0x31` | `0x0066923a C2S_CleanEnhance2Room` | `CleanEnhance2Room` (typed) | — |
| `0x32` | `0x006694ca C2S_StoneEpurate` | `StoneEpurate` (typed) | — |
| `0x33` | `0x00669520 C2S_StuffEpurate` | `StuffEpurate` (typed) | — |
| `0x34` | `0x006696be C2S_TradeApplyStart` | `TradeApplyStart` (typed) | — |
| `0x35` | `0x00669716 C2S_TradeReplyStart` | `TradeReplyStart` (typed) | — |
| `0x36` | `0x0066976e C2S_TradePutItem` | `TradePutItem` (typed) | — |
| `0x37` | `0x006697c6 C2S_TradeGetItem` | `TradeGetItem` (typed) | — |
| `0x38` | `0x0066981e C2S_TradeMonySync` | `TradeMonySync` (typed) | — |
| `0x39` | `0x00669876 C2S_TradeStateChange` | `TradeStateChange` (typed) | — |
| `0x3a` | `0x00669ca4 C2S_ViewEquip` | `ViewEquip` (typed) | — |
| `0x3b` | `0x006698ce C2S_ExchangeMoney` | `ExchangeMoney` (typed) | — |
| `0x3c` | `0x0066999e C2S_BoxOperation` | `BoxOperation` (typed) | — |
| `0x3d` | `0x00669e22 C2S_InteractiveApply` | `InteractiveApply` (typed) | Orphaned sender -> `TASK-05-20`; UI `R-12B` |
| `0x3e` | `0x00669e90 C2S_InteractiveReply` | `InteractiveReply` (typed) | Orphaned sender -> `TASK-05-20`; UI `R-12B` |
| `0x3f` | `0x00669efe C2S_InteractiveClean` | `InteractiveClean` (typed) | Orphaned sender -> `TASK-05-20`; UI `R-12B` |
| `0x40` | `0x00669f4e C2S_SepxxxxxxItem` | `SeparateItem` (typed) | — |
| `0x41` | `0x00669fde C2S_StallSetSellAdv` | `StallSetSellAdv` (typed) | — |
| `0x42` | `0x0066a014 C2S_StallMarkPrice` | `StallMarkPrice` (typed) | — |
| `0x43` | `0x0066a0b0 C2S_StallSetSellState` | `StallSetSellState` (typed) | — |
| `0x44` | `0x0066a0f2 C2S_StallViewStall` | `StallViewStall` (typed) | — |
| `0x45` | `0x0066a12c C2S_StallBuy` | `StallBuy` (typed) | — |
| `0x46` | `0x0066a186 C2S_SetMoodPhrase` | `SetMoodPhrase` (typed) | — |
| `0x47` | `0x0066a1ea C2S_SyncCompList` | `SyncCompList` (named, no codec) | `RawUnknown` -> typed codec in `TASK-05-19` |
| `0x48` | `0x0066a230 C2S_NewTongHanlder` | `NewTongHandler` (typed, 31/31 subs) | Placeholder `SubXX` names -> `TASK-05-20`; `3` domain `Unsupported` -> `R-12B` |
| `0x49` | `0x0066a298 C2S_GamePlugAnti` | `GamePlugAnti` (named, no codec) | Out of Scope -> `R-18A` |
| `0x4a` | `0x0066a3c6 C2S_RandomTaskCallBack` | `RandomTaskCallBack` (typed) | Duplicate wrapper `:2812` -> `TASK-05-20` |
| `0x4b` | `0x0066a434 C2S_DynChannelMsg` | `DynChannelMsg` (named, no codec) | `RawUnknown` -> typed codec in `TASK-05-19` |
| `0x4c` | `0x0066a4b0 C2S_CommonInputString` | `CommonInputString` (typed) | — |
| `0x4d` | `0x0066a552 C2S_CommonInputNumber` | `CommonInputNumber` (typed) | — |
| `0x4e` | `NULL` | `Unverified0x4e` (`RawUnknown`) | `UnusedNullSlot` |
| `0x4f` | `NULL` in server `KProtocolProcess` | `Unverified0x4f` (`RawUnknown`) | Gateway/network ping-echo of `S2C 0x73` (`z_unpacked.exe 0x004e41f0..0x004e4265`, 9 B) -> rename `PingEcho` (`TASK-05-19`) |
| `0x50` | `0x0066a328 C2S_LingShiCompose` | `LingShiCompose` (typed) | — |
| `0x51` | `0x006695de C2S_CatchLifeSkill` | `CatchLifeSkill` (typed) | Duplicate wrapper `:2745` -> `TASK-05-20` |
| `0x52` | `0x0066a5f4 C2S_RollAItem` | `RollAItem` (named, no codec) | `RawUnknown` (`bounty.rs:240-269`) -> typed codec `TASK-05-19`; UI `R-13` |
| `0x53` | `0x0066a6ee C2S_CountDownChoice` | `CountDownChoice` (typed) | — |
| `0x54` | `0x0066aaa6 C2S_ItemLockOp` | `ItemLockOp` (typed, 8/15 active ops) | Only `0x01`/`0x06` emitted; UI wiring -> `R-08B` |
| `0x55` | `0x00663e8e C2S_NotifyBig` | `NotifyBig` (envelope + constants) | 10 subs: `0x00` `TASK-05-14`, `0x01`/`0x03` mapped, `7` unmapped -> `TASK-05-20` |
| `0x56` | `NULL` | `Unverified0x56` (`RawUnknown`) | `UnusedNullSlot` |
| `0x57` | `0x0066b164 C2S_MasterPrentice` | `MasterPrentice` (typed, 2/15 subs) | `0x06`/`0x0e` named/called; `13` subs -> `TASK-05-20`; UI `R-12B` |
| `0x58` | `0x0066b57a C2S_BaGuaSuit` | `BaGuaSuit` (typed) | — |
| `0x59` | `0x0066b712 C2S_UpgradeSwordCollectorEquipmentUpgrade` | `SwordCollectorUpgrade` (typed) | — |
| `0x5a` | `0x0066b778 C2S_UpgradeSwordCollectorEquipmentClean` | `SwordCollectorClean` (typed) | — |
| `0x5b` | `0x0066ad3c C2S_GestConventionOperation` | `GestConventionOperation` (typed) | — |
| `0x5c` | `0x0066b0bc C2S_GestConventionRankOp` | `GestConventionRankOp` (typed) | — |
| `0x5d` | `NULL` | `Unverified0x5d` (`RawUnknown`) | `UnusedNullSlot` |
| `0x5e` | `NULL` | `Unverified0x5e` (`RawUnknown`) | `UnusedNullSlot` |
| `0x5f` | `0x0066b948 C2S_QueryPlayerPos` | `QueryPlayerPos` (named, no codec) | `RawUnknown` -> typed codec in `TASK-05-19` |
| `0x60` | `0x0066b8aa C2S_GetNewbieGift` | `GetNewbieGift` (named, no codec) | `RawUnknown` -> typed codec in `TASK-05-19` |
| `0x61` | `0x0066b7de C2S_ComposeSilingMountBegin` | `ComposeSilingMountBegin` (typed) | — |
| `0x62` | `0x0066b844 C2S_ComposeSilingMountCancel` | `ComposeSilingMountCancel` (typed) | — |
| `0x63` | `0x0066c018 C2S_OnNotifyString` | `OnNotifyString` (typed) | — |
| `0x64` | `0x006692ce C2S_CollectionOper` | `CollectionOper` (typed) | — |
| `0x65` | `0x0066bd94 C2S_PlayerSelectResult` | `PlayerSelectResult` (typed) | Orphaned sender -> `TASK-05-20`; UI `R-13` |
| `0x66` | `0x0066be72 C2S_Sync_Require` | `SyncRequire` (named, no codec) | `RawUnknown` + `VarU32` fix -> `TASK-05-19` |
| `0x67` | `0x0066bf76 C2S_Agent_Require` | `AgentRequire` (named, no codec) | `RawUnknown` + `VarU32` fix -> `TASK-05-19` |
| `0x68` | `0x0066c09c C2S_FightTeamNotify` | `FightTeamNotify` (named, no codec) | `RawUnknown` + `VarU32` fix -> `TASK-05-19`; UI `R-13` |
| `0x69` | `0x0066b9d2 C2S_Mail_Operation` | `MailOperation` (typed) | — |
| `0x6a` | `0x0066a264 C2S_WantedBossHandler` | `WantedBossHandler` (named, no codec) | `RawUnknown` + `VarU32` fix -> `TASK-05-19`; UI `R-13` |
| `0x6b` | `0x0066c106 C2S_IdentifyLeftPearl` | `IdentifyLeftPearl` (typed) | — |
| `0x6c` | `0x0066c28c C2S_QuenchLeftPearl` | `QuenchLeftPearl` (typed) | — |
| `0x6d` | `0x0066c426 C2S_DisassembleLeftPearl` | `DisassembleLeftPearl` (typed) | — |
| `0x6e` | `0x0066c5be C2S_ActCDKGetAward` | `ActCdkGetAward` (typed) | — |
| `0x6f` | `0x0066c6c4 C2S_ActiveCode` | `ActiveCode` (typed) | — |
| `0x70` | `NULL` | `Unverified0x70` (`RawUnknown`) | `UnusedNullSlot` |
| `0x71` | `NULL` | `ExtendChat` (typed) | Server NULL; `0x71` relay opcodes (`UnusedNullSlot` server-side) |
| `0x72` | `NULL` | `Unverified0x72` (`RawUnknown`) | Active Friend/Relation Relay protocol `VarU32` -> rename `FriendRelation` (`TASK-05-19`); UI `R-12A` |
| `0x73` | `NULL` | `Unverified0x73` (`RawUnknown`) | `UnusedNullSlot` |

---

## 3. Sub-Command Tables

### 3.1 `C2S 0x55` (`C2S_NotifyBig`, `SO2GameSvrD 0x00663e8e`, jump table `0x013aa9d4`, `cmp eax, 0x9`)

| Sub | Server Case VA | Callee / Script | Rust Mapping Status |
| :---: | :--- | :--- | :--- |
| `0x00` | `0x00663e8e` | IBShop checkout (`shop.rs:1193-1199`) | Mapped / owned by `TASK-05-14` (`R-01`) |
| `0x01` | `0x00664141` | Talk / Say callback (`S2C 0x28`) | Mapped |
| `0x02` | `0x00664175` | Active server case | Unmapped -> `TASK-05-20` |
| `0x03` | `0x00664225` | `equip_shop.lua` | Mapped |
| `0x04` | `0x006643f1` | Active server case | Unmapped -> `TASK-05-20` |
| `0x05` | `0x00664424` | Active server case | Unmapped -> `TASK-05-20` |
| `0x06` | `0x0066458e` | `\settings\static_script\global\daliy_reg_award.lua` | Unmapped -> `TASK-05-20` |
| `0x07` | `0x006646ea` | Common Enhance | Unmapped -> `TASK-05-20` |
| `0x08` | `0x00664765` | `\script\function\invite_code\ic_head.lua::GetInviteAward` | Unmapped -> `TASK-05-20` |
| `0x09` | `0x006647cb` | `\script\isolate\online_activites\monthly_goals\mg_head.lua::mg_GetTaskAward` | Unmapped -> `TASK-05-20` |

### 3.2 `C2S 0x57` (`C2S_MasterPrentice`, `SO2GameSvrD 0x0066b164`, jump table `0x013ab4f8`, `cmp eax, 0xe`)

| Sub | Server Case VA | Callee / Script | Rust Mapping Status |
| :---: | :--- | :--- | :--- |
| `0x00` | `0x0066b164` | Relay op (`0xa840a0`/`0xa85dde`/`0xa84322`) | Unnamed/unwired -> `TASK-05-20` (UI `R-12B`) |
| `0x01` | `0x0066b164` case `0x01` | Relay op (`0xa840a0`/`0xa85dde`/`0xa84322`) | Unnamed/unwired -> `TASK-05-20` (UI `R-12B`) |
| `0x02` | `0x0066b164` case `0x02` | Relay op (`0xa840a0`/`0xa85dde`/`0xa84322`) | Unnamed/unwired -> `TASK-05-20` (UI `R-12B`) |
| `0x03` | `0x0066b164` case `0x03` | Relay op (`0xa840a0`/`0xa85dde`/`0xa84322`) | Unnamed/unwired -> `TASK-05-20` (UI `R-12B`) |
| `0x04` | `0x0066b164` case `0x04` | Relay op (`0xa840a0`/`0xa85dde`/`0xa84322`) | Unnamed/unwired -> `TASK-05-20` (UI `R-12B`) |
| `0x05` | `0x0066b164` case `0x05` | Relay op (`0xa840a0`/`0xa85dde`/`0xa84322`) | Unnamed/unwired -> `TASK-05-20` (UI `R-12B`) |
| `0x06` | `0x0066b164` case `0x06` | Named/called server case | Named/called |
| `0x07` | `0x0066b164` case `0x07` | `\script\master_prentice\some_op.lua::_master_transfer` | Unnamed/unwired -> `TASK-05-20` (UI `R-12B`) |
| `0x08` | `0x0066b164` case `0x08` | `\script\master_prentice\some_op.lua::_master_lalala` | Unnamed/unwired -> `TASK-05-20` (UI `R-12B`) |
| `0x09` | `0x0066b164` case `0x09` | `\script\master_prentice\some_op.lua::_prentice_transfer` | Unnamed/unwired -> `TASK-05-20` (UI `R-12B`) |
| `0x0a` | `0x0066b164` case `0x0a` | Relay op (`0xa840a0`/`0xa85dde`/`0xa84322`) | Unnamed/unwired -> `TASK-05-20` (UI `R-12B`) |
| `0x0b` | `0x0066b56f` | Empty server no-op | Unnamed/unwired -> `TASK-05-20` |
| `0x0c` | `0x0066b164` case `0x0c` | Relay op (`0xa840a0`/`0xa85dde`/`0xa84322`) | Unnamed/unwired -> `TASK-05-20` (UI `R-12B`) |
| `0x0d` | `0x0066b164` case `0x0d` | Relay op (`0xa840a0`/`0xa85dde`/`0xa84322`) | Unnamed/unwired -> `TASK-05-20` (UI `R-12B`) |
| `0x0e` | `0x0066b164` case `0x0e` | Named/called server case (`query_tree`) | Named/called |

### 3.3 `C2S 0x54` (`C2S_ItemLockOp`, `SO2GameSvrD 0x0066aaa6`, jump table `0x013ab3e8`, `0x00..=0x0e`)

| Sub | Server Behavior | Rust Mapping Status |
| :---: | :--- | :--- |
| `0x00` | Default no-op | Defined in `C2sItemLockOp` |
| `0x01` | Active op | Defined & emitted in production |
| `0x02` | Active op | Defined; UI wiring -> `R-08B` |
| `0x03` | Active op | Defined; UI wiring -> `R-08B` |
| `0x04` | Active op (`CancelForceUnlock`) | Defined; UI wiring -> `R-08B` |
| `0x05` | Default no-op | Defined in `C2sItemLockOp` |
| `0x06` | Active op | Defined & emitted in production |
| `0x07` | Default no-op | Defined in `C2sItemLockOp` |
| `0x08` | Default no-op | Defined in `C2sItemLockOp` |
| `0x09` | Default no-op | Defined in `C2sItemLockOp` |
| `0x0a` | Default no-op | Defined in `C2sItemLockOp` |
| `0x0b` | Active op | Defined; UI wiring -> `R-08B` |
| `0x0c` | Default no-op | Defined in `C2sItemLockOp` |
| `0x0d` | Active op (shares `0x06` handler) | Defined; UI wiring -> `R-08B` |
| `0x0e` | Active op (shares `0x01` handler) | Defined; UI wiring -> `R-08B` |

### 3.4 `C2S 0x26` (`C2S_Notify`, `SO2GameSvrD 0x006648f8`, jump table `0x013ab0c0`, `0x00..=0x6e`)

- Total slots: `111` (`0x00..=0x6e`): **`107` active** + **`4` default no-ops** (`0x09, 0x0a, 0x0b, 0x13`).
- Rust coverage (`28` mapped/called + `2` `TASK-05-14`):
  - `7` dedicated structs: `0x00, 0x02, 0x04, 0x0c, 0x10..=0x12`;
  - `10` named `C2sNotify` constants: `0x03, 0x07, 0x0d, 0x14, 0x33, 0x3f..=0x42, 0x67`;
  - `11` inline raw sub-opcodes: `0x06, 0x0e, 0x0f, 0x2b..=0x2d, 0x48, 0x49, 0x4c, 0x4d, 0x50`;
  - `2` owned by `TASK-05-14` (`R-01`): `0x21, 0x23`.
- Unmapped: **`77` active sub-opcodes** -> complete registry & typed builders in `TASK-05-21`.
- Orphaned mapped sub-opcodes: **`0`** (`0x0d, 0x33, 0x3f..=0x42, 0x67` all have live production callers).

---

## 4. Cross-Task Ownership & Handoffs

| Scope | Owning Task / Research | Notes |
| :--- | :--- | :--- |
| `C2S 0x55/0x00` & `0x26/{0x21,0x23}` | `TASK-05-14` (`R-01`) | IBShop checkout & catalog list/sort codecs |
| `C2S 0x49` (`GamePlugAnti`) | `R-18A` | AntiPlug / auth anti-bot flow (Out of Scope) |
| `C2S 0x54` (`ItemLockOp`) UI wiring | `R-08B` | Wire `KUiItemLockOp` UI to ops `0x02, 0x03, 0x04, 0x0b, 0x0d, 0x0e` |
| `C2S 0x72` (`FriendRelation`) UI/domain | `R-12A` | Wire typed `C2sFriendRelation` into `host/friends.rs` |
| `C2S 0x48` / `0x57` / `0x3d..=0x3f` UI/domain | `R-12B` | Guild `3` `Unsupported` domain state, Master-Prentice UI, Interactive UI |
| `C2S 0x65` / `0x68` / `0x6a` / `0x52` UI/domain | `R-13` | `PlayerSelectResult` dialog, FightTeam Create/Join payload fields, Bounty/WantedBoss, RollAItem UI |
| `C2S 0x2d` (`IdentifyItem`) UI | `R-08A` | Life-skill / item identification UI trigger |

---

## Addendum (2026-12-17)

Direct `objdump -d -M intel` verification on canonical `z_unpacked.exe` (`SHA-256 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) clarifies exact byte layouts for `C2S 0x4f` and `C2S 0x72` subs `0x00, 0x01, 0x0d`:

- **`C2S 0x4f` (`PingEcho`, `0x004e41f0..0x004e4265`):** Copies 9 bytes from the incoming `S2C 0x73` buffer (`[ecx+0..+9]`), overwrites byte `0` with `0x4f` (`4e4219: mov byte ptr [ebp-0x10], 0x4f`), and sends `0x9` bytes (`4e422f: mov dword ptr [ebp-0x14], 0x9`). Exact 9-byte wire layout is `[0x4f, payload: [u8; 8]]` (corrects the 10-byte prose typo in §1 Claim 1).
- **`C2S 0x72` (`FriendRelation`, `VariableU32AtOffset1`):**
  - `sub 0x00` (`0x00418e7c..0x00418efd`): `[0x72, wLen:u32_le(11 + name_len), 0x00, param:u32_le(0), name_len:u8, name[name_len], 0x00]` (total `12 + name_len` B; `+0x05 = 0x00`, `+0x06..+0x0a = 0u32`, `+0x0a = strlen(name)`, `+0x0b.. = memcpy(name, len + 1)`).
  - `sub 0x01` (`0x00418fa8..0x0041902f`): `[0x72, wLen:u32_le(11 + name_len), 0x01, reply_flag:u32_le, name_len:u8, name[name_len], 0x00]` (total `12 + name_len` B; `+0x06..+0x0a = (arg != 0 ? 1 : 2)` via `neg eax; sbb eax, eax; add eax, 2`).
  - `sub 0x0d` (`0x0041983c..0x0041988f`): `[0x72, wLen:u32_le(6), 0x0d, flag:u8(0|1)]` (total `7` B; `419859: mov dword ptr [ebp-0x1394], 0x7`, `+0x05 = 0x0d`, `+0x06 = setne dl`).

## TASK-05-19-02 Decision (2026-12-28)

The `0x72/0x02` decoder follows the error conventions of `S2cFriendRelationSync::Snapshot` and `read_nul_tcvn3_str` in `crates/jx2-protocol/src/social.rs`. A frame under nine bytes yields `LengthMismatch`. Invalid start or member tags yield `InvalidField`. A missing string NUL or batch terminator yields `UnexpectedEof`. Bytes following the batch terminator yield `LengthMismatch` with the consumed length as `expected`.

The task's initial alternative classified an invalid start tag or a nonzero last byte as `LengthMismatch` before parsing the body. Parsing the markers in order distinguishes malformed fields, missing input, and trailing input consistently with the existing social codec. This decision changes local error classification only. The wire layout is unchanged.

## TASK-05-20-02 Sweep Scope Decision (2026-12-28)

The rename sweep checks for C2S-qualified placeholder references across `crates/` and checks the `chat.rs` section beginning at `C2sTongSub0bPayload` for numeric variant and constant names. Only the two existing C2S payload type names may match in that section. The diff verifies the existing S2C definitions separately.

A file-wide zero-hit rule would flag S2C definitions from `TASK-05-17-02` and `TASK-05-17-03`. Renaming those definitions would expand the public API changes beyond this task. Using only the qualified search would miss unqualified declarations and `Self::` references. The two checks together cover C2S declarations and uses while preserving the existing S2C API.
