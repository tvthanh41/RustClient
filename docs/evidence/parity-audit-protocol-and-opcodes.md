# Evidence: Parity Audit — Network Protocol & Opcodes (`S2C` & `C2S`)

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (paired with workspace HEAD `crates/jx2-protocol/src/{opcode.rs,dispatcher.rs}`, `crates/jx2-app/src/game_session.rs`, `crates/jx2-world/src/sync.rs`)
- **Date:** 2026-12-15
- **Confidence:** observed (`objdump` disassembly of `KProtocolProcess` `0x004e0f00..0x004e1fa0`, `G_N_S2C_PROTOCOL_SIZE` `0x008f760c`, and Rust source inspection)
- **Reproduce:** `objdump -d -M intel --start-address=0x004e0f00 --stop-address=0x004e1fa0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` and `objdump -d -M intel --start-address=0x0040eae0 --stop-address=0x0040eb6c C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
- **Used by:** TASK-23-00A, TASK-23-00C, TASK-23-01A, TASK-23-02A, TASK-23-03A, TASK-23-04A, TASK-23-04B, TASK-23-05A

---

## 1. Legacy Wire Tables & Rust Protocol Coverage Summary

1. **`KCoreShell::ProcessNetMsg` (`0x0040eae0..0x0040eb6c`) & `KProtocolProcess::ProcessNetMsg` (`0x004e1fa0..0x004e2139`):**
   - `G_N_S2C_PROTOCOL_SIZE` at `0x008f760c` defines **141** S2C slots (`0x20..=0xac`), with `-1` denoting a 4-byte `u32` length at `+1` (`VarU32@+1`).
   - `KProtocolProcess` constructor (`0x004e0f00..0x004e1fa0`) registers **136 / 141** active S2C handler VAs; only 5 slots (`0x3c`, `0x3f`, `0x5a`, `0x6f`, `0x8a`) are `NULL`.
2. **Rust S2C Coverage (`crates/jx2-protocol/src/opcode.rs:544-673`, `dispatcher.rs:576-834`):**
   - `S2cOpcode` defines **81 / 141** variants (`71` have typed `ProtocolDispatcher::decode_s2c` decoders expanding to `81` `ServerPacket` variants; `10` fall back to `ServerPacket::RawUnknown` and are warned once & dropped in `game_session.rs:4447-4455`).
   - **60 / 141** slots are completely absent from `S2cOpcode` (framed via `s2c_spec_for_opcode` fallback and dropped as `RawUnknown`).
3. **Rust C2S Coverage (`crates/jx2-protocol/src/opcode.rs:35-228`, `dispatcher.rs:425-575`):**
   - `G_N_PROTOCOL_SIZE` covers **84** usable slots (`0x20..=0x73`).
   - `C2sOpcode` defines **74 / 84** variants: **38** have typed encoders (**36** `ClientPacket` variants), **36** have no encoder (`RawUnknown` only), and **10** slots are absent from `C2sOpcode` (`0x21` is `GameServerLoginRequest` in `game_login.rs`; **9** slots `0x2f, 0x4e, 0x4f, 0x56, 0x5d, 0x5e, 0x70, 0x72, 0x73` are completely absent).
4. **Bishop Pre-Game (`crates/jx2-protocol/src/bishop.rs`, `crates/jx2-screens/src/bishop_session.rs`):**
   - C2S `0x20..=0x23` and S2C `0x20..=0x23` are wired. `BishopRoleEntry` bytes `0x32..0x54` remain unparsed opaque tail; `BishopEnterGameInfo.server_group` has 0 non-test reads.

---

## 2. Live-Dropped & `RawUnknown` S2C Opcodes (`z_unpacked.exe` Handler VAs)

| Opcode | Wire Size | `KProtocolProcess` VA | Rust Status | Observed Binary / Live Behavior |
| :--- | ---: | :--- | :--- | :--- |
| `0x41` | `2` | `0x004eb3c0` | `S2cOpcode::PlayerFactionSync` -> `RawUnknown` | Reads local player `[KNpc+0xf4]` via `0x00496b30` |
| `0x4c` | `6` | `0x004e2760` | Missing from `S2cOpcode` -> `RawUnknown` | Observed live in `enter_world` frame 3; switches on `byte[+5]` (`0 \| 1`) with `u32[+1]` |
| `0x55` | `25` | `0x004ec6b0` | `S2cOpcode::NotifyBig` -> `RawUnknown` | Calls `0x00558950` on `0x00b85618` with `u32[+0x11]`, `u16[+0x15]`, `&buf[+1]` (`TODO(FEAT-11-04A)`) |
| `0x70` | `13` | `0x004eab70` | `S2cOpcode::Unverified0x70` -> `RawUnknown` | Observed **33x live** on `cbtest`; resolves `u32[+1]` via `KNpcSet` (`0x004ef720`) |
| `0x78` | `1` | `0x004e2940` | Missing from `S2cOpcode` -> `RawUnknown` | Observed live in `enter_world` frame 3; dispatches CDC `0x78` (`0x0040a900`), calls `0x0055a1a0` & `0x0050c030` |
| `0x80` | `-1` | `0x004e40c0` | Missing from `S2cOpcode` -> `RawUnknown` | Observed live in `enter_world` frame 3; branches on `i8[+5]`, reads `u8[+0x17]` |
| `0x8d` | `13` | `0x004ed6d0` | Missing from `S2cOpcode` -> `RawUnknown` | Observed live on out-of-range NPC Talk & Team Dismiss; pushes `u32[+9]` & `u32[+5]` on local player |
| `0x92` | `1028` | `0x004ed8e0` | Missing from `S2cOpcode` -> `RawUnknown` | Observed **5x live** in `enter_world` frame 1 (5 KB initial state); operates on local player + `u8[+1]` |
| `0x9b` | `-1` | `0x004ee030` | Missing from `S2cOpcode` -> `RawUnknown` | Observed **2x live** in `enter_world` frame 3; routes `u8[+5]` to subsystem `0x004416d0`/`0x00441960` |
| `0x9d` | `41` | `0x004ee0c0` | Missing from `S2cOpcode` -> `RawUnknown` | Observed live in `enter_world` frame 3; copies 32-byte string at `+1` into `0x00a64eae` |

Additional `RawUnknown` S2C slots in `S2cOpcode`: `0x61(-1)`, `0x63(-1)`, `0x68(2)`, `0x71(-1)`, `0x72(9)`, `0x73(9)`, `0x74(-1)`. Remaining 53 missing `S2cOpcode` slots (`0x30`, `0x3c`, `0x3f`, `0x49`, `0x4e`, `0x52..0x54`, `0x56..0x58`, `0x5a`, `0x5c`, `0x5f`, `0x6b`, `0x6f`, `0x77`, `0x79`, `0x7b`, `0x7d`, `0x83..0x86`, `0x8a..0x8c`, `0x8e..0x91`, `0x93..0x97`, `0x99..0x9a`, `0x9c`, `0x9e..0xac`) all frame via `G_N_S2C_PROTOCOL_SIZE` and drop.

---

## 3. Decoded-But-Ignored / Partial S2C Handlers & Fields

| Opcode | Rust Handler | Ignored / Unwired Payload |
| :--- | :--- | :--- |
| `0x20` `SyncTime` | `game_session.rs:4521` | `server_tick` ignored (only RTT logged) |
| `0x23` `PlayerNormalSync` | `sync.rs:2334` | `PlayerNormalSyncMirror`: `feature_flags`, `player_word_ee`, `stat_f9`, `stat_d4`, `stat_d8` have **0** production reads; `raw_0b`, `field_2f`, `field_33`, `stat_fd`, `stat_105` ignored |
| `0x24` `NpcNormalSync` | `sync.rs:1028` | `p.state_flags` **never applied**; `position.life_percent`, `position.flag_bit30`, `stats_3d_41`, `aux_flags_57_5d[2..7]`, `mount_aura_byte_c3`/`c4`/`c5`, non-kind-5 `linked_npc_ids[1..5]`, `equipment.packed_23` (mantle), `equipment.param_25` ignored |
| `0x2c`/`0x2e` `ObjAddSync`/`Data` | `obj.rs:130,176` | `sound_flag`, `have_name`, `color_or_flag` stored on `GroundObject` with **0** non-test reads |
| `0x60` `SyncFrame` | `game_session.rs:4525` | **No-op** (`frame` discarded); `host.rs:11235` fakes shichen clock from `sim_elapsed_ms` (`TODO(FEAT-22-14B)`) |
| `0x66` `SystemMessageParam` | `game_session.rs:5048` | `p.param` only `tracing::debug!`-logged, never formatted/shown |
| `0x6e` `SkillModifierSync` | `sync.rs:312`, `roster.rs:28` | Only `skill_id` & `timing_adjust` read; `field_0`, `field_2`, `field_4`, `field_6`, `completion_byte`, `field_c` unread |
| `0x76` `MissileStateSync` | `sync.rs:330` | **No-op** (`tracing::debug!` only, never mutates `world.missiles`) |
| `0x7a` `DoScript` | `game_session.rs:4709` | Only parses `OpenEquipShop`; all other server Lua scripts dropped |
| `0x7c` `CountDownDialog` | `npc_dialog.rs:208` | Stored in `NpcDialogState::countdown`, but `countdown_dialog_view()` has **0** callers in `jx2-screens/src` |
| `0x81`/`0x82` `CombatStatus*` | `status.rs:43` | `word_9`, `dword_7`, and tail bytes have **0** production reads |
| `0x87` `PlayerRebornSync` | `sync.rs:556` | `tail: [u8; 62]` ignored |
| `0xa4` `PlayerCharmSync` | `sync.rs:560` | `head: [u8; 20]` and `tail: [u8; 4]` ignored |

---

## 4. Multiplexed S2C Sub-Opcode Gaps

1. **`S2C 0x34` (`NpcTagValueSync`, `sync.rs:581-773`):** 63 tags handled; ~70 tags (incl. `0x0b` cloak per `U-22-33B-2`, `0x0c..=0x0d`, `0x1b`, `0x20..=0x23`, `0x2d..=0x2e`, `0x39..=0x3a`, `0x40..=0x41`, `0x43..=0x47`, `0x49..=0x4e`, `0x53..=0x62`, `0x64..=0x71`, `0x7c..=0x81`, `0x88`, `0x8b+`) fall into `_ => {}`.
2. **`S2C 0x28` (`PlayerShowChat`, `game_session.rs:4661-4708`):** `msg_type 0..=4, 9` handled; `msg_type == 8` (UI open command) debug-logged & dropped; `5..=7, 10+` dropped at `sync.rs:353`; `color`, `str_id`, `b_str_id`, `b_callback` ignored.
3. **`S2C 0x26` (`NpcCommandSync`, `sync.rs:72-101, 1727-1923`):** `0x04` and `0x1f+` unmapped (`unhandled_subcommands += 1`); `0x0f, 0x11, 0x13..=0x17, 0x1a, 0x1b, 0x1d, 0x1e` drop `param_x/y/z` (knockback/drag target coords); `extra`/`param5` ignored.
4. **`S2C 0x27` (`NpcSecondarySync`, `sync.rs:1628-1721`):** 11 `cmd_state` values unmapped (`1, 2, 7, 8, 0x0a, 0x0d, 0x0f..=0x14`, `TODO(FEAT-11-05H)`).
5. **`S2C 0x39` (`TeamSync`, `team.rs:231-512`):** All 14 subtypes `0..=13` handled; `sub 13` ignores `online` & `name`.
6. **`S2C 0x3a` (`PlayerPkSync`, `combat.rs:399-456`, `pk.rs:146-220`):** Untyped `Vec<u8>` payload; `sub_cmd == 2` (`0x0053c520`) ignored; `sub_cmd == 4` drops `payload[1..5]` spar target NPC ID.
7. **`S2C 0x62` (`NewTongHandler`, `chat.rs:622-1190`, `guild.rs:221-387`):** **21 / 54** sub-cmds decoded; **33** (`0x02..=0x04, 0x09..=0x0a, 0x0d..=0x0e, 0x10, 0x12..=0x14, 0x17..=0x1a, 0x1d..=0x27, 0x29, 0x2b..=0x2d, 0x30, 0x33, 0x36`) drop as `UnknownSub`; `0x08` ignores `list_kind` 10 & 11; 9 decoded fields have 0 reads (`role_slot_index`, `member_right_flags`, `duty_rank`, `manage_status_flags`, `join_time`, `salary_or_score`, `last_logout_or_id`, `header_meta`, `post_meta`).
8. **`S2C 0x31` (`ItemSync`, `item.rs:56-249`, `game_session.rs:5648`):** `fields[0x05..0x09]` (`luck`), non-book `[0x1e..0x22]` (stack/lingqi/suit), `[0x22..0x26]` (`expire_time`), `[0x2b..0x47]` (`generator_param`), `[0x47..0x4b]` (`random_seed`), `[0x4b..0x51]` (`extra_param`), `custom_tail`, and Gu `(2,0x10)` / LingShi `(2,0x12)` / Pet `(2,0x14)` / Armory `(0,0x71..=0x75)` remaps unused.
9. **`S2C 0x32` & `0x33` (`dispatcher.rs:601-642`, `game_session.rs:4912,5058`):** `0x32` handles 16 `attr_id`s (`0x07` `OpenUiSync` only wires `0x0e` Stall & `0x02`/`0x01` Skill; `0x2b` `ItemProtection` skips kinds `3,4,7,9,0x0a,0x0c`). `0x33` handles 3 `sub_type`s (`0x00, 0x0b, 0x18`), dropping `0x17` (GTask aux).
10. **`S2C 0x3e` (`FriendRelationSync`, `social.rs:1642`, `game_session.rs:8207`):** Only 6 sub-cmds (`0x00, 0x01, 0x04, 0x09, 0x0a, 0x0c`) handled; marriage/sworn/blacklist/group updates drop.
11. **`S2C 0x7f` (`MasterPrenticeSync`, `social.rs:2175`, `game_session.rs:8386`):** `0x18` (`Control`) ignored; `0x17` skips 13 `update_kind`s (`0x04, 0x05, 0x09, 0x0c..=0x14, 0x17, 0x18`).

---

## 5. C2S Opcodes — Missing Codecs & Orphaned Encoders

1. **5 Completely Orphaned Typed C2S Encoders (0 production callers):**
   - `0x2b Pk` (`ClientPacket::Pk`)
   - `0x4a RandomTaskCallBack` (`game_session.rs:2603` has 0 callers)
   - `0x51 CatchLifeSkill` (`game_session.rs:2536` has 0 callers)
   - `0x63 OnNotifyString` (pet rename)
   - `0x65 PlayerSelectResult` (`npc_dialog.rs:308` gated on `open_extended_say_dialog`, which has 0 callers)
2. **4 Partially Orphaned C2S Multiplexers:**
   - `0x26 Notify`: `0x0d` (`select_player_title`), `0x33` (`master_prentice_create_task`), `0x3f..=0x42, 0x67` (5 pet ops) have 0 UI callers.
   - `0x48 NewTongHandler`: encodes **11 / 31** server sub-cmds; missing **20** (`0x01, 0x02, 0x07, 0x08, 0x0b, 0x0c, 0x0f, 0x10, 0x11, 0x13..=0x1a, 0x1c, 0x1e, 0x1f`).
   - `0x54 ItemLockOp`: only `0x01` & `0x06` emitted; `0x02, 0x03, 0x04, 0x0b, 0x0d, 0x0e` unused.
   - `0x57 MasterPrentice`: only `0x0e` (`query_tree`) called; `0x00..=0x0d` unused.
3. **36 `C2sOpcode` Variants With NO Codec (`RawUnknown` only):**
   `0x2c ItemBeset(17)`, `0x2d IdentifyItem(5)`, `0x2e ItemCompose(5)`, `0x30 ItemEnhance2(2)`, `0x31 CleanEnhance2Room(4)`, `0x32 StoneEpurate(13)`, `0x33 StuffEpurate(4)`, `0x3a ViewEquip(5)`, `0x3d InteractiveApply(6)`, `0x3e InteractiveReply(6)`, `0x3f InteractiveClean(1)`, `0x47 SyncCompList(6)`, `0x49 GamePlugAnti(-1)`, `0x4b DynChannelMsg(-1)`, `0x50 LingShiCompose(41)`, `0x52 RollAItem(10)`, `0x53 CountDownChoice(6)`, `0x58 BaGuaSuit(66)`, `0x59 SwordCollectorUpgrade(1)`, `0x5a SwordCollectorClean(1)`, `0x5b GestConventionOperation(6)` *(sent on login)*, `0x5c GestConventionRankOp(10)`, `0x5f QueryPlayerPos(33)`, `0x60 GetNewbieGift(5)`, `0x61 ComposeSilingMountBegin(1)`, `0x62 ComposeSilingMountCancel(1)`, `0x64 CollectionOper(40)`, `0x66 SyncRequire(-1)`, `0x67 AgentRequire(-1)`, `0x68 FightTeamNotify(-1)`, `0x69 MailOperation(-1)`, `0x6a WantedBossHandler(-1)`, `0x6b IdentifyLeftPearl(5)`, `0x6c QuenchLeftPearl(5)`, `0x6d DisassembleLeftPearl(-1)`, `0x6e ActCdkGetAward(5)`, `0x6f ActiveCode(33)`.
4. **9 Slots Missing From `C2sOpcode` Completely:** `0x2f(-1)`, `0x4e(-1)`, `0x4f(9)`, `0x56(-1)`, `0x5d(1)`, `0x5e(33)`, `0x70(-1)`, `0x72(-1)` *(sent 2x on login)*, `0x73(-1)`.

---

## 6. Recorded Unknowns (`U-23-PROTO-*`)

- **`U-23-PROTO-1`:** Exact field structs inside the 53 uncaptured S2C opcodes and 9 uncaptured C2S opcodes require Ghidra/pcap disassembly of each `KProtocolProcess` handler VA beyond `0x41, 0x4c, 0x55, 0x70, 0x78, 0x80, 0x8d, 0x92, 0x9b, 0x9d` before `Task-23-00A` writes wire codecs for any opcode not yet captured live.
- **`U-23-PROTO-2`:** Exact C2S friend/relation/marriage opcodes (whether multiplexed over `0x71`/`0x4b` or dedicated `0x4e`/`0x72`/`0x73`) must be confirmed from `z_unpacked.exe` before wiring `KUiChatCentre` mutations (`Task-23-04A`).

---

## Addendum 2026-12-15 — `TASK-23-00A` Disassembly & Codec Implementation Notes

1. **Added `S2cOpcode` & `C2sOpcode` Table Coverage (`opcode.rs`):**
   - Registered the 7 missing `S2cOpcode` variants (`0x4c NpcBattleStateSync`, `0x78 TongBaseRefresh`, `0x80 ServerGateMessageSync`, `0x8d AntiAddictionSync`, `0x92 PlayerSaveBlobSync`, `0x9b SubsystemDataSync`, `0x9d UiNoticeSync`) matching `G_N_S2C_PROTOCOL_SIZE`.
   - Registered the 9 missing `C2sOpcode` placeholder variants (`Unverified0x2f`, `Unverified0x4e`, `Unverified0x4f`, `Unverified0x56`, `Unverified0x5d`, `Unverified0x5e`, `Unverified0x70`, `Unverified0x72`, `Unverified0x73`) matching `G_N_PROTOCOL_SIZE` (`-1` except `0x4f=9`, `0x5d=1`, `0x5e=33`), dispatching as `ClientPacket::RawUnknown`.
2. **Verified S2C Codecs Implemented:**
   - `0x3a` (`S2cPlayerPkSync`): preserved `pub sub_cmd: u8` + `pub payload: Vec<u8>` and added typed `S2cPlayerPkSubCmd` (`sub_cmd 1..=5`), verifying `sub_cmd = 2` at `z_unpacked.exe 0x0053c520` (`+0x06 reserved:u8, +0x07 challenger_npc_id:u32 LE`).
   - `0x41` (`S2cPlayerFactionSync`, `0x004eb3c0`, 2 B), `0x4c` (`S2cNpcBattleStateSync`, `0x004e2760`, 6 B), `0x55` (`S2cNotifyBig`, `0x004ec6b0`, 25 B), `0x70` (`S2cAttributeSetSync`, `0x004eab70`, 13 B), `0x78` (`S2cTongBaseRefresh`, `0x004e2940`, 1 B), `0x80` (`S2cServerGateMessageSync`, `0x004e40c0`, sub `0..=3`), `0x8d` (`S2cAntiAddictionSync`, `0x004ed6d0`, 13 B), `0x92` (`S2cPlayerSaveBlobSync`, `0x004ed8e0`, 1028 B), `0x9b` (`S2cSubsystemDataSync`, `0x004ee030 -> 0x0051d6a0`, `entry_count x 68 B` + tail), `0x9d` (`S2cUiNoticeSync`, `0x004ee0c0`, 41 B), and `0x33/0x17` (`S2cGTaskNotify`, 10 B).
   - Live `enter_world_frame1.bin` (`5x PlayerSaveBlobSync`) and `enter_world_frame3.bin` (`0x4c, 0x78, 0x80/3, 0x9b, 0x9d`) now decode with `unknown_s2c_opcodes == 0` and round-trip byte-for-byte.
3. **Verified C2S Codecs & `C2S 0x48` Tong Sub-Commands Implemented:**
   - Implemented typed codecs for `0x2c..=0x2e, 0x30..=0x33, 0x3a, 0x3d..=0x3f, 0x50, 0x53, 0x58..=0x5c, 0x61..=0x62, 0x64, 0x69, 0x6b..=0x6f` from `z_unpacked.exe` client builders (`0x00507de0..0x005d80c0`). Excluded `0x2f` and `0x4b` (blocked by `U-2` in `chat-screen-contract.md`).
   - Added the 20 verified `C2S 0x48` Tong sub-commands (`0x01, 0x02, 0x07, 0x08, 0x0b, 0x0c, 0x0f..=0x11, 0x13..=0x1a, 0x1c, 0x1e, 0x1f`) verified in `z_unpacked.exe 0x00559420..0x0055aa15`; boxed the 3 large multi-string variants (`CreateTong`, `Sub0b`, `Sub1c`) so `size_of::<ClientPacket>() <= 64` bytes.
4. **Remaining Unknowns (`U-23-PROTO-3`):**
   - **`U-23-PROTO-3`:** Standalone top-level `C2S 0x68` (`FightTeamNotify`) and `C2S 0x6a` (`WantedBossHandler`) were not observed in `z_unpacked.exe 0x00508300..0x0050d500` (`0x005086c0` and `0x0050d120` instead emit `[0x26, 0x68]` and `[0x26, 0x6a]` under `C2S 0x26` `Notify`). Top-level `0x68` and `0x6a` remain `ClientPacket::RawUnknown` until server-side `SO2GameSvrD` dispatch handlers are disassembled. `S2C 0x3e` stays at its 6 decoded sub-cmds (`0x00, 0x01, 0x04, 0x09, 0x0a, 0x0c`), and `S2C 0x62` / `S2C 0x7f` non-UI sub-cmds remain `UnknownSub` / `IncrementalUpdate` / `Control` until consuming feature tasks verify them (`U-23-PROTO-1`).

---

## Addendum (2026-12-16) — `S2C 0x8d / 0x9d / 0x80 / 0x55` UI Behavior (`z_unpacked.exe`, observed)

- **Confidence:** `observed` (`objdump -d -M intel` on `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`).
- **Reproduce:** `objdump -d -M intel --start-address=0x005a6d50 --stop-address=0x005a6df0 z_unpacked.exe`; `--start-address=0x00678b00 --stop-address=0x00679050 z_unpacked.exe`.
1. **`S2C 0x8d` (`0x004ed6d0 -> 0x005a6d50`) & `KUiAntiEnthrallment` (vtable `0x0088eb04`, INI `防沉迷系统界面.ini`):**
   - `0x005a6d50` only stores `(kind, value_lo, value_hi)` into `local_player+0x65f0..0x65f8` without calling `g_CoreDataChanged` (`0x0040a900`) or opening any dialog.
   - `KUiAntiEnthrallment` is a non-modal HUD icon group (`BtnStatusNormal`, `BtnStatusTired`, `BtnStatusForbid`) created once at world start (`0x0062336a -> 0x00678ff0`). `KUiAntiEnthrallment::Breathe` (`0x00678b00..0x00678c5f`) polls `KCoreShell::GetGameData(0x1b)` (`0x0040fb29`): when `kind == 0` (`0x00678b2b`), all 3 icon buttons remain hidden; when `kind != 0`, it toggles one status badge (`< 3h`, `3h..5h`, `>= 5h`).
2. **`S2C 0x9d` (`0x004ee0c0 -> CDC 0xae` at `0x0063573d`):** stores a 32-byte string (`0x00a64eae`), two dwords, and a 1-byte flag (`ds:0x00b8f4f8`); opens no alert dialog.
3. **`S2C 0x80` (`0x004e40c0 -> CDC 0x81` at `0x00634c57`):** updates non-modal timer gauge `KUiTimeGuage` (`0x00655690`/`0x00657730`, vtable `0x0088c9b4`), not a modal alert dialog.
4. **`S2C 0x55` (`0x004ec6b0 -> 0x00558950 -> 0x00602b50`):** invokes `CreateProcessA` (`"PIP_CHILD"` at `0x00888878`), not a UI alert dialog.

---

## Addendum (2026-12-16) — U-23-PROTO-1/2/3 Closure (R-06B)

See [`docs/evidence/c2s-opcode-and-action-subtable-parity.md`](c2s-opcode-and-action-subtable-parity.md) for full binary/source anchors (`SO2GameSvrD` `KProtocolProcess` ctor `0x00663124..0x00663a70`: `71` handlers + `13` NULL slots; `z_unpacked.exe` builders).

1. **`U-23-PROTO-1` closed:** `0x4f` is active 9 B gateway/network ping-echo of `S2C 0x73` (`z_unpacked.exe 0x004e41f0..0x004e4265`); `0x72` is active Friend/Relation Relay protocol (`VarU32`, `z_unpacked.exe 0x00418e7c`, `0x00418fa8`, `0x0041983c`); the remaining `7` C2S slots (`0x2f, 0x4e, 0x56, 0x5d, 0x5e, 0x70, 0x73`) are `NULL` in `SO2GameSvrD` `KProtocolProcess` with `0` top-level `SendPackToServer` builders in `z_unpacked.exe` (`0x00507d00` is `[0x26, 0x2f]`, not top-level `0x2f`) -> `UnusedNullSlot`. Framing fix: `opcode.rs:357,361,365,373,393` wrongly declared `0x66, 0x67, 0x68, 0x6a, 0x72` as `VariableU16AtOffset1`; both binaries prove `VariableU32AtOffset1`.
2. **`U-23-PROTO-2` closed:** `C2S 0x72` is a typed `C2sFriendRelation` (`VariableU32AtOffset1`) carrying subs `0x00, 0x01, 0x02, 0x03, 0x08, 0x0d` (production `friends.rs:375-467` emits `0x02/0x03/0x08` as `RawUnknown`; UI/domain handoff -> `R-12A`).
3. **`U-23-PROTO-3` closed:** Both `[0x26, 0x68]`/`[0x26, 0x6a]` (`0x005086c0`/`0x0050d120`, 6 B -> server `0x0066582b`/`0x00667e7b`) **and** top-level `C2S 0x68` (`0x0043df00..0x0043eb65`, 11 builders -> server `0x0066c09c -> 0x00c9ec4e`, `VarU32`, 17 subs `0x00..=0x10`) / top-level `C2S 0x6a` (`0x00559360`, 20 B -> server `0x0066a264 -> 0x00de8a5c`, `VarU32`, 6 subs `0x00..=0x05`) exist independently.
4. **Orphan & sub-table corrections (§5.2):** `C2S 0x26` (`0x006648f8`) has `111` slots (`107` active + `4` no-op `0x09,0x0a,0x0b,0x13`); the previously noted orphaned mapped sub-commands (`0x0d, 0x33, 0x3f..=0x42, 0x67`) all have live production callers (`0` of `28` orphaned), leaving `77` active unmapped (`+2` `TASK-05-14`: `0x21, 0x23`). `C2S 0x48` (`0x0082f906`) already has `31/31` codecs (`30` `C2sNewTongHandler` + `0x12` `C2sTongChatSend`); remaining gap is `18` `SubXX` names + `3` `Unsupported` returns (`guild.rs:1015,1036,1039`). Output tasks: `TASK-05-19`, `TASK-05-20`, `TASK-05-21`.
