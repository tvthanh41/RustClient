# Evidence: Party, Interactive Marriage, Master-Prentice & Interactive Player Actions Contract (`R-12B`)

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; workspace HEAD `7bd66af`.
- **Date:** `2026-12-16`
- **Confidence:** `observed` (disassembly of `z_unpacked.exe` and Rust source inspection).
- **Reproduce:** `objdump -d -M intel` on `KUiTeamOverview::WndProc` (`0x0067d460..0x0067d570`), `S2C 0x7f sub 0x18` (`0x0053e490..0x0053e590`), `S2C 0x52..0x54`/`0x7d` (`0x004ec240..0x004ec600`), plus Marriage RTTI/GBK sweep across `z_unpacked.exe`.
- **Used by:** `R-12B`, `TASK-17-14-01..03`, `TASK-15-43-02`, `TASK-15-43-03`.

---

## Claim Validation Summary (`R-12B` Party / Marriage / Master-Prentice / Interactive Slice)

| Claim | Verdict | Key evidence anchors |
| :--- | :--- | :--- |
| 5 — Party helpers orphaned; `BtnHelp`/`Scroll*` `script = None`; `KUiTeamOverview` click menu | **Partially Confirmed (2 refutations)** | Confirmed orphans: `apply_member_attr_overrides` (`party.rs:172-185`), `on_team_sync_event_at`/`expire_stale_prompts` (`:193-203`), `handle_party_scroll` (`host/party.rs:2178`). Refuted: `BtnHelp`/`ScrollUp`/`ScrollDown`/`ScrollNearby_Btn` (`:151-156`) are live-wired via `legacy_widget_hits` (`:1971-1994`); `KUiTeamOverview::WndProc` (`0x0067d460..0x0067d570`) has no right-click menu |
| 6 — 11-action player context menu orphaned while live menu has 4 actions | **Confirmed** | Live `host.rs:4778-4826` uses 4-action `PlayerSocialMenuState`; `ExtendedPlayerSocialMenuState` (`host/player_interact.rs:47-70, 254-266, 370-398` + `jx2-social/src/player_menu.rs:22-149`) is `#[allow(dead_code)]`; `player_menu.rs:131-133` `AddFriend` emits `RawUnknown` |
| 7 — Interactive Marriage read-only; 0 propose/ceremony/divorce packets | **Partially Confirmed / `U-GAP-5` Marriage slice resolved** | Only 1 RTTI class (`KUiMarriageInfo`, F3 Tab 4 `主界面-玩家信息分页-婚姻.ini`, read-only); 0 `KUiWed*`/`KUiDivorce*`/`离婚`/`婚礼` strings in `z_unpacked.exe`. Propose (`求婚`/`被求婚`) is an interactive action (`C2S 0x3d..0x3f`/`S2C 0x52..0x54`); Ceremony & Divorce are server NPC Lua dialogs (`S2C 0x28`/NpcSay) |
| 8 — Master-Prentice wires 3 actions; `S2C 0x7f` `Control`/`UnknownSub` ignored | **Confirmed** | `S2C 0x7f sub 0x18` (`0x0053e490`) dispatches `sub_op 0..=0x14` via `0x53e080`/`0x53e290`/`0x53e370` and emits `CDC 0x80` (`0x0053e4f3`); `MasterPrenticeState::apply_packet` (`game_session.rs:8684`) ignores `Control`/`UnknownSub` & several `IncrementalUpdate` kinds; `script_bridge.rs:268` routes `Open("masterprentice")` -> `OpenTarget::Friends` |
| 9 — `C2S 0x3d..0x3f` interactive actions 0% UI; `情绪互动动作表.txt` unreferenced | **Partially Confirmed (coordinated with `R-12A`)** | `R-12A` (`TASK-17-12`, `TASK-15-42-02`) owns `情绪互动动作表.txt` + Chat `BtnZhiTiDongZhuo` picker; `R-12B` resolves incoming `S2C 0x52..0x54`/`0x7d` handshake paired with `C2S 0x3d..0x3f` |

---

## 1. Party Wiring Audit (Claim 5 — Partially Confirmed, 2 Refutations)

### 1.1 Confirmed Orphans

| Symbol / Anchor | Observed gap | Wiring target |
| :--- | :--- | :--- |
| `PartySocialState::apply_member_attr_overrides` (`crates/jx2-social/src/party.rs:172-185`) | 0 production callers; `GameSession::party_view` (`game_session.rs:3086-3125`) builds `members` from `WorldState.local_team` and never applies `member_attr_overrides` | Apply overrides (`online`/`camp`/`attr`/`route`/`name`) to projected `members` in `party_view()` (`TASK-17-14-02`) |
| `PartySocialState::on_team_sync_event_at` / `expire_stale_prompts` (`party.rs:193-203`) | 0 production callers; `apply_party_team_sync_event` (`game_session.rs:8244-8345`) calls timestamp-less `on_team_sync_event(ev, local_dw_id)` and returns `should_apply = false` for `MemberAttrSync` (`S2C 0x39 sub 13`) and `MemberPosSync` (`sub 11`); stale invites/applies never expire | Call `on_team_sync_event_at(ev, local_dw_id, session_clock_ms)` including `MemberAttrSync`, and call `expire_stale_prompts(session_clock_ms)` on tick (`TASK-17-14-02`) |
| `handle_party_scroll` (`crates/jx2-screens/src/host/party.rs:2178`) | `#[allow(dead_code)] // TODO(FEAT-23-STAGE2): hook into host.rs scroll dispatch`; 0 callers in `host.rs` | Hook mouse-wheel dispatch into `host.rs` for the Party panel (`TASK-15-43-02`) |

### 1.2 Refutations

1. **`BtnHelp` / `ScrollUp` / `ScrollDown` / `ScrollNearby_Btn` having `script = None` is NOT a defect (refuted sub-claim):** `host/party.rs:151-156` clears widget scripts (`set_widget_button(screen, btn, None)`) for the 4 buttons, but all Party buttons dispatch via `legacy_widget_hits` (`host/party.rs:1971-1994`): `ScrollUp`/`ScrollDown`/`ScrollNearby_Btn` adjust `ui.nearby_scroll`, and `BtnHelp` toggles `ui.help_open`. They are already live-wired; do not "fix" them by adding scripts.
2. **No legacy right-click context menu on `KUiTeamOverview` (refuted sub-claim):** `KUiTeamOverview::WndProc` (`z_unpacked.exe 0x0067d460..0x0067d570`) only handles:
   - **LeftClick** on a member row (`0x0067d4a0..0x0067d521`): calls `0x68a160` (whisper name prefill) and `0x675880`.
   - **Ctrl+LeftClick** (`GetKeyState(0xa2)` -> `test dx, 0x8000` at `0x0067d52b..0x0067d53e`): calls `0x67d150` (target member).
   There is no right-click menu branch on `KUiTeamOverview`. `KUiTeamOverview` must keep its legacy LeftClick whisper + Ctrl+LeftClick target behavior; the player context menu belongs to the world `Ctrl+RightClick` menu (§2).

---

## 2. Extended 11-Action Player Context Menu (Claim 6 — Confirmed)

- **Live menu (4 actions):** `host.rs:4778-4826` (`hit_player_social_menu`) and `host.rs:12441` (`draw_player_social_menu`) operate on `PlayerSocialMenuState` (`host/player_interact.rs:34-45`): `Whisper`, `Party`, `InviteTrade`, `InspectStall` (plus `can_inspect_stall` gating).
- **Orphaned extended menu (11 actions):** `ExtendedPlayerSocialMenuState` (`host/player_interact.rs:47-70`), `extended_menu_layout` (`:254-266`), `draw_extended_player_social_menu`/`hit_extended_player_social_menu` (`:370-398`), and `jx2-social/src/player_menu.rs:22-149` (`ExtendedPlayerSocialAction`: `Whisper`, `InviteParty`, `Trade`, `Follow`, `AddFriend`, `ViewEquip`, `GuildInvite`, `Duel`, `Blacklist`, `CopyName`, `Cancel` + optional `InspectStall`) are `#[allow(dead_code)]` with 0 production callers.
- **Packet mapping:** `build_extended_player_social_packet` (`player_menu.rs:130-149`) maps `AddFriend` -> `build_add_friend_relation_packet(RelationKind::Friend, name)`, `ViewEquip` -> `C2sViewEquip`, `GuildInvite` -> `C2sNewTongHandler::Sub07`, `Duel` -> `C2sPkCommand::apply_enmity`. `build_add_friend_relation_packet` (`friends.rs:375-410`) still returns `ClientPacket::RawUnknown`; after `TASK-05-19` it must return typed `C2sFriendRelation` (`player_menu.rs:131-133` -> typed, no `RawUnknown`).

---

## 3. Interactive Marriage (`U-GAP-5` Marriage Slice Resolved, Claim 7)

- **Only 1 Marriage RTTI class:** `KUiMarriageInfo` (F3 Tab 4 `主界面-玩家信息分页-婚姻.ini`, read-only; Rust `MarriageInfoView` + `GameSession::marriage_info()` `game_session.rs:3715`, driven by `S2C 0x3e` `"Phối ngẫu"` + `KPlayerTask` `2015..2017`, `2023`).
- **Zero dedicated screens/opcodes:** `0` `KUiWed*`/`KUiDivorce*`/`离婚`/`婚礼` strings in `z_unpacked.exe` (RTTI + GBK/UTF-16LE/ASCII sweep, RE Rule 8). No dedicated Marriage C2S opcode or UI screen exists.
- **Propose (`求婚`/`被求婚`):** `4` string hits + `\Image\effect\sfx\其他\结婚特效1/2.3e` — implemented as an interactive player action using `C2S 0x3d..0x3f` / `S2C 0x52..0x54` (§5).
- **Ceremony & Divorce:** server NPC Lua dialogs (`S2C 0x28` `PlayerShowChat` / NpcSay), not dedicated client screens or C2S opcodes.

---

## 4. Master-Prentice `S2C 0x7f` & `C2S 0x57` (Claim 8 — Confirmed)

- **`S2C 0x7f sub 0x18` (`0x0053e490..0x0053e590`):** reads `control_kind = byte[+0x06]` (`0x00`, `0x0d`, `0x0e`, `0x14`), dispatches `sub_op 0..=0x14` through jump table `0x0053e508` to `0x53e080` / `0x53e290` / `0x53e370`, and calls `CDC 0x80` (`0x0053e4f3`: `push 0x80; push pkt+0xb; push 1; call 0x40a900`) to refresh `KUiMasterPrentice`.
- **Rust state gaps:** `MasterPrenticeState::apply_packet` (`game_session.rs:8664-8684`) ignores `Control` and `UnknownSub`; `apply_incremental` (`:8687-8782`) handles `0x00|0x01`, `0x02|0x03`, `0x06|0x07|0x0b`, `0x08`, `0x09` (no-op), `0x0a`, `0x15|0x16`, `0x19`, ignoring remaining `IncrementalUpdate` kinds (`0x04`, `0x05`, `0x0c..=0x14`, `0x17`, `0x18`, `0x1a+`).
- **Routing defect:** `crates/jx2-screens/src/script_bridge.rs:268` maps `("masterprentice", OpenTarget::Friends)` (and `"shitu"` at `:269` -> `OpenTarget::Friends`); it must open the Master-Prentice UI (F3 Tab 3 `LEGACY_F3_TAB3_MASTER_PRENTICE_HASH` / `KUiMasterPrentice`).
- **`C2S 0x57`:** `R-06B` `TASK-05-20` names all 15 subs (`0x00..=0x0e`); only `0x06` (`change_words`, `host/meridian.rs:601-620`) and `0x0e` (`request_master_prentice_sync`, `host.rs:13905-13906`) are called. Relay ops `0x00..0x05, 0x0a, 0x0c, 0x0d` and transfer ops `0x07` `MasterTransfer`, `0x08` `MasterLalala`, `0x09` `PrenticeTransfer` (`0x0b` server no-op) need domain emitters (`TASK-17-14-02`) and UI actions (`TASK-15-43-03`).

---

## 5. Interactive Player Actions `S2C 0x52..0x54`/`0x7d` & `C2S 0x3d..0x3f` (Claim 9 — Partially Confirmed, Coordinated with `R-12A`)

- `R-12A` (`TASK-17-12`, `TASK-15-42-02`) already owns loading `情绪互动动作表.txt` & Chat `BtnZhiTiDongZhuo` picker.
- `R-12B` resolves the incoming S2C handshake:

| S2C Opcode | Client VA / Size | Exact payload layout | Legacy effect / Rust gap |
| :--- | :--- | :--- | :--- |
| `0x52` | `0x004ec240`, 6 B (`G_N_S2C_PROTOCOL_SIZE[0x52] = 6`) | `action_id: u8` (`+0x01`), `requester_id: u32_le` (`+0x02..+0x06`) | Calls `0x5112c0` incoming request prompt; absent from `S2cOpcode` (`RawUnknown`) |
| `0x53` | `0x004ec2a0`, 11 B (`size = 11`) | `action_id: u8` (`+0x01`), `requester_id: u32_le` (`+0x02`), `target_id: u32_le` (`+0x06`), `reply: u8` (`+0x0a`) | Calls `0x511420`, special `action_id == 4` branch; absent from `S2cOpcode` |
| `0x54` | `0x004ec540`, 9 B (`size = 9`) | `id1: u32_le` (`+0x01`), `id2: u32_le` (`+0x05`) | Calls `0x510ef0` + `CDC 0x1c`/`0x1e` cancel/end; absent from `S2cOpcode` |
| `0x7d` | `0x004ec470`, 9 B (`size = 9`) | `entity_id: u32_le` (`+0x01`), `flag_val: u32_le` (`+0x05`) | Sets/clears `KNpc` flag `0x20000000` via `0x49bc70` (`0x004ec4e6`/`0x004ec51f`); absent from `S2cOpcode` |

- **Paired outbound `C2S 0x3d..0x3f`:** `C2sInteractiveApply` (`0x3d`, Fixed 6 B `{kind: i8, target_id: u32}`, `social.rs:2551`), `C2sInteractiveReply` (`0x3e`, Fixed 6 B `{reply: u8, target_id: u32}`, `social.rs:2601`), `C2sInteractiveClean` (`0x3f`, Fixed 1 B, `social.rs:2651`). `GameSessionParityExt::{send_interactive_apply, send_interactive_reply, send_interactive_clean}` (`game_session.rs:612-618`) have 0 production callers.
- **Ownership:** `TASK-17-14` adds typed `S2cOpcode`/`ServerPacket` decoders + `GameSession` interactive-handshake state & `C2S 0x3d..0x3f` emitters; `TASK-15-43-03` adds the incoming prompt UI (`S2C 0x52` prompt -> `C2S 0x3e` accept/decline, `C2S 0x3f` cancel).
