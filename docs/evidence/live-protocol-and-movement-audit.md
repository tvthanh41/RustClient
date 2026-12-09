# Evidence: Live Protocol, Movement Reconciliation, and Session Init Audit

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; server `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin` (SHA-256 prefix `ca9fb6ec`); `ServerFiles/enter_world.pcap`, `role_ops.pcap`, `login_ok.pcap`; live GameServer `192.168.45.130:6666` (account `thanh`, roles `cbtest`/`test1234`/`testabc`, state restored after probes)
- **Date:** 2026-12-09
- **Confidence:** observed (pcap decode of 79 C2S + 246 S2C frames, live probes, server disassembly); derived (Rust mapping at `HEAD b98ae60`)
- **Reproduce:** decode `ServerFiles/enter_world.pcap` with the Standard4/WithIdentify4 framer (`crates/jx2-net/src/codec/framer.rs`); `objdump -d -M intel --start-address=0x005ab1b0 --stop-address=0x005ab900 SO2GameSvrD_unpacked.bin`; live probe sequence `C2S 0x21` → `S2C 0x22..0x21` → `C2S 0x22` then command under test.
- **Used by:** TASK-22-31B, TASK-22-34A, TASK-22-34B, TASK-22-34C, TASK-22-35A

## 1. Transport, framing, and crypto are NOT the defect (observed)

- `GameServerTransport` (`crates/jx2-screens/src/game_transport.rs`), `FramedReader/FramedWriter` (`crates/jx2-net/src/transport.rs`), `decode_account_begin_key` (`handshake.rs`), `ksg_gen_identify_code` (`codec/identify.rs`) and `Standard4/WithIdentify4` are byte-exact: **79/79 C2S frames** (0 identify mismatches) and **246/246 S2C frames** (0 split errors) in `enter_world.pcap`; live `C2S 0x20/0x23/0x24/0x26/0x2a/0x2b/0x3c/0x71` accepted by the server.
- Deployed `jx2-client.exe` equals `target/release` at `HEAD b98ae60` (SHA-256 `F0F715BE…A612`); `jx2-client.log` on 2026-12-09 has zero disconnect/framer/decode warnings.

## 2. Movement (Issue #3)

| # | Finding | Evidence |
| :-- | :-- | :-- |
| M-1 | Historical snap-back: before commit `70cc217` (2026-12-08) `MovementCommandEmitter::try_emit_move_to` sent `C2S 0x24` (`cmd=2` = Sit, server `0x005ab432`), so the server never moved the player while local prediction walked until the `>400` MPS hard snap (`crates/jx2-world/src/sync.rs` ~1009-1024, `on_npc_pos_min_sync`). At `HEAD`, `C2sNpcCommandSync::encode` (`crates/jx2-protocol/src/npc.rs` ~349-364) emits the correct 18 bytes `23 11 00 00 00 02 <x:i32><y:i32><subworld&0xFFFF:i32>`; live `cbtest` on map `209` was moved (`+200`/`+1200` MPS) via `0x00663bd4 → 0x005aca52 → 0x005ad3d8` with `S2C 0x26` echo. | live probe |
| M-2 | **Two sources of truth for run mode.** Server `KNpc` flag `0x100` = `bRunMode` (`0x005ab7ca`, `0x005ab835`): `C2S 0x24 cmd=3` sets it (Run), `cmd=4` clears it (Walk). Live `S2C 0x23 +0x3d state_flags` is `0x0006` (`cbtest`,`testabc`) / `0x0105` (`test1234`): bit `0x0004` set = Run. Measured server speed: **28 MPS/tick** Run vs **10 MPS/tick** Walk (`S2C 0x25` every 2 ticks, `+56` MPS). `cbtest` receives zero `S2C 0x34` tag `0x2c` speed sync at login. Rust: `on_player_normal_sync` hardcodes `run_mode: false` (`sync.rs` ~666) while `apply_player_state_flags` sets `entity_flags |= 0x100` from `flags & 0x0004` (`sync.rs` ~1698) without touching `entity.run_mode`; local prediction uses `walk_speed = 8` MPS/tick (144 MPS/s) vs server 504 MPS/s → delta passes `400` MPS in ~1.1 s. | live probe, `sync.rs` |
| M-3 | `GameSession::toggle_run_mode` (`game_session.rs` ~2750, `host.rs` ~7648) flips local state only; never emits `C2S 0x24 cmd=3/4`. `C2sNpcImmedCommandSync` has 0 callers outside `jx2-protocol`. | codegraph/grep |
| M-4 | Local-player hard snap in `on_npc_pos_min_sync` (`sync.rs` ~1012-1024) calls `world.set_entity_mps_pos` but leaves `entity.doing`/`target_mps` active → endless walk-then-snap loop when the server blocks/rejects. | `sync.rs` |
| M-5 | `on_npc_secondary_sync` (`S2C 0x27`, `sync.rs` ~1248-1297) drops `local_player && flag == 0` and ignores `cmd_state 1..=6` (Stand/Sit/Run/Walk/Mount/Dismount); only `9` and `0x0e` handled. | `sync.rs` |

## 3. Session init and unwired actions (Issue #9)

| # | Finding | Evidence |
| :-- | :-- | :-- |
| P-1 | After `C2S 0x22 SyncEnd`, the official client sends `0x72` (7B, 8B), `0x3c` (130B), `0x55 sub=6` (10B), **38× `0x71 sub=2`** (`SubscribeChannel`: `Cận`, `Thế giới`, `GM`, `Thành`, `Bang hội`, …; pcap #05..#42), **3× `0x71 sub=6`** (#49..#51), `0x57` (6B), `0x48 sub=0x13` (10B), `0x5b` (6B). `jx2-client` sends none (`SubscribeChannel` has 0 callers in `jx2-app`/`jx2-screens`), so `chat_view.channels` stays empty and every submit fails locally with `ChatSendError::ChannelNotSubscribed` (`host.rs` ~1165-1171, ~7839-7850). Live: `0x71 sub=2 "Cận"` → `S2C 0x3d sub=3` (44B, `channel_id=1, cost=0, flag=1`). Server `0x00487664..0x0048789c`: level `<= 9` limited to `msg_len <= 16` (`0x48772c`). | pcap, live |
| P-2 | `host.rs` ~9485-9491 drains `outbound_packets` as soon as `game_transport.is_connected()`, before `sync_end_received()`. Server in `NetStatus=2` ignores non-`0x22` packets (`0x486a82`) while still enforcing `CheckProtocolSize` (`0x67b834`). | `host.rs`, server |
| P-3 | QuickBar hotkeys `1..=8`: `GameSession::handle_combat_action` (`game_session.rs` ~2936-2941) returns `QuickBarTriggered(slot)` + SFX 13 only; never resolves the slot, never calls `request_use_bag_item` (`C2S 0x26/0x02`) or casts a skill. | `game_session.rs` |
| P-4 | `Switch("Sit")` (`C2S 0x24 cmd=2/1`) and `Switch("Horse")` (`cmd=5/6`, server `0x5ab8a0/0x5ab8bf`) hit `SwitchTarget::Unsupported` (`host.rs` ~7666). `C2sPkCommand` (`C2S 0x2b`, live-verified `S2C 0x3a`+`0x26`) has 0 callers. `ScriptHostCommand::MoveTo/TurnTo/SayEmote` are no-ops (`host.rs` ~7801-7875). | `host.rs` |
| P-5 | `S2C 0x60 SyncFrame` (5B, 244× in pcap) decodes as `RawUnknown`; `host.rs` ~9452 runs a fake local clock (`TODO(FEAT-22-14B)`). `S2C 0x28 msg_type == 8` (`Open('nvnHall',0)`, `Open([[DailyGuide]],1)`) is ignored by `as_dialog_view` (`crates/jx2-protocol/src/dialog.rs` ~33). | pcap |
| P-6 | Live opcodes still `RawUnknown`: `0x3e, 0x4c, 0x4f, 0x69, 0x70 (33× on cbtest), 0x78, 0x7f, 0x80, 0x87, 0x8d (returned on out-of-range Talk & Team Dismiss), 0x92 (1028B ×5 at login), 0x9b, 0x9d, 0xa4`. Misnamed placeholders `opcode.rs` ~633-641: `0x61 NpcRunSync` (actually variable), `0x63 NpcStandSync` (variable), `0x64 NpcAttackSync` (variable), `0x66 NpcHurtSync` (135B), `0x68 NpcSitSync` (2B), `0x69 NpcRideSync` (5B, fires 2× at login). | `opcode.rs`, live |

## 4. C2S matrix (server `G_N_PROTOCOL_SIZE` `0x486894`/`0x663124`/`0x67b834`)

| Opcode | Size | Layout | Rust codec | Runtime wiring |
| :-- | :-- | :-- | :-- | :-- |
| `0x20` | 5 | `[0x20,tick:u32]` | match | OK (3 s after SyncEnd) |
| `0x22` | 1 | SyncEnd | match | OK |
| `0x23` | var(u16@+1) | 18B MoveTo/Talk, 26B Attack | match | OK; movement desync M-2..M-5 |
| `0x24` | 18 | `[0x24,u32,cmd,p1,p2,p3]` 1=Stand 2=Sit 3=Run 4=Walk 5=Mount 6=Dismount | match | **orphaned** |
| `0x26` | 6 | `[0x26,sub,param]` `0x02` UseItem | match | bag OK; QuickBar not wired |
| `0x2b` | var | PK `7/11/14B` | match | **orphaned** |
| `0x71` | var | `sub=2` subscribe, `6` cost toggle, `7`, `8`, `0x0a` | match | **sub 2/6 never sent** |
| `0x72`, `0x57`, `0x5b` | var/var/6 | login init | none | not sent |

## 5. Unknowns

- **U-22-35-1** Payload layouts of live S2C `0x69, 0x70, 0x8d, 0x92` are not decoded; reverse them before coding codecs (owner TASK-22-35A: record result as addendum; do not guess).
- **U-22-34-1** Exact meaning of `C2S 0x72`/`0x57`/`0x5b` init payloads is not needed for chat; replay the pcap bytes only if a later task proves the server needs them.
- **U-22-34-2** Whether `player_setting.ini` Walk/Run speeds (10/28) match `GameSession` prediction constants is not yet measured; owned by TASK-22-34A step 1.

## Addendum (2026-12-09) — U-22-34-2 speed audit (TASK-22-34A Step 1)

- **Confidence:** observed (`template_and_entity_tests::player_setting_ini_loads_walk_and_run_speeds`, `stat_equip_sync_tests::enter_world_frame_populates_combat_tags`, live probe M-2).
- **Measured values:** Real-PAK `\settings\player_setting.ini` yields **Walk = 5** and **Run = 14** (overriding `NpcTableParser` standalone defaults `8`/`8`), matching `S2C 0x34` tag `0x2c` in `enter_world_frame*.bin` (`walk_speed_attr = Some(5)`, `run_speed_attr = Some(14)`). Live-measured server per-tick displacement (M-2) is **10 MPS/tick** Walk and **28 MPS/tick** Run (ratio **2.0×**).
- **Resolution:** `S2C 0x34` tag `0x2c` is never sent to `cbtest` at login; local speeds are not changed in `TASK-22-34A` (delta scaling remains a separate follow-up).
