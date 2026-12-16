# TASK-23-04B: [SUBAGENT-04] Complete Guild (`0x62`/`0x48`/Totem), Chat Filter/Emote/Menus & Party HUD

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-23)
- **Branch:** feat/FEAT-23-full-legacy-parity
- **Estimate:** 4h — stop and re-plan before exceeding 6h
- **Depends on:** TASK-23-04A
- **Evidence:** [docs/evidence/parity-audit-protocol-and-opcodes.md](../../evidence/parity-audit-protocol-and-opcodes.md) §4–5; [docs/evidence/parity-audit-ui-screens-and-widgets.md](../../evidence/parity-audit-ui-screens-and-widgets.md) §2

## Goal
Complete Guild (`jx2-social/src/guild.rs`, `host/guild.rs`), Chat (`grammar.rs`, `store.rs`, `host/chat.rs`), and Party (`party.rs`, `host/party.rs`) parity: wire all remaining `S2C 0x62` / `C2S 0x48` subcommands, `tongtotem.txt`, 13 disabled guild buttons & sub-dialogs, Chat profanity/cost/`BanChannel`/6 unwired `PlayerBar` buttons, and Party scrolling + `KUiTeamOverview` HP bars & menu.

## STOP — report back, do not improvise, if:
- Any `C2S 0x48` guild sub-opcode (`0x01, 0x0b, 0x0f, 0x13..0x1f`) is absent from `jx2-protocol` (`TASK-23-00A`).
- `tongtotem.txt` or `chatsentfilter.txt` uses an unlisted AES tab path.

## Pre-flight
1. `git status` clean; `TASK-23-04A` is Completed.
2. Confirm `cargo test -p jx2-social --lib` passes.

## Steps
### Step 1 — `crates/jx2-social/src/{guild.rs,party.rs,store.rs,grammar.rs}`
1. Handle all remaining `S2C 0x62` sub-cmds & `list_kind` 10/11, consume the 9 unread guild metadata fields, load `\settings\tongsetting\tongtotem.txt`, and wire `C2S 0x48` Create/Appoint/Demise/Dismiss/Title/Operation/Permissions/Totem/Treasury builders (`guild.rs`).
2. Load `\settings\chatsentfilter.txt` & `\settings\player\chat_cost.ini` in `grammar.rs`/`store.rs`, enforce `BanChannel` in `ChatStore`, and auto-expire stale invites + store `online`/`name` (`S2C 0x39 sub 13`) in `party.rs`.

Run: `cargo test -p jx2-social --test chat_grammar_and_tabs_tests --test chat_store_tests`
Expect: chat grammar, filter, and store tests pass.

### Step 2 — `crates/jx2-screens/src/host/{guild.rs,chat.rs,party.rs}` & `crates/jx2-social/tests/guild_chat_party_parity_tests.rs`
1. Enable the 13 `LEGACY_UNSUPPORTED_GUILD_BUTTONS` & `"Create"` (`KUiTongCreateSheet`/`Assign*`/`Salary`) in `host/guild.rs`.
2. Wire the 6 `script = None` buttons (`SizeBtn`, `ChatRoom_Scroll_Btn`, `BtnBiaoQing` `KUiFaceSelector`, `BtnZhiTiDongZhuo`, `BtnFightMode_Normal`, `BtnMotionState_Run`) + `BtnHaoYou`/`BtnMeridian` in `host/chat.rs`.
3. Wire Party `ScrollUp`/`ScrollDown`/`ScrollNearby_Btn` and interactive `KUiTeamOverview` HP bars + click menu in `host/party.rs`; add tests in `crates/jx2-social/tests/guild_chat_party_parity_tests.rs`.

Run: `cargo test -p jx2-social --test guild_chat_party_parity_tests`
Expect: guild, chat, and party parity tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/host.rs`, `crates/jx2-app/src/game_session.rs`, `crates/jx2-protocol/**`.

## Done when
- [x] All 13 disabled guild buttons + Guild Create, 8 chat/playerbar buttons + filter/ban, and party scroll/HP bars are active
- [x] Test `guild_chat_party_parity_tests` passes in `crates/jx2-social/tests/guild_chat_party_parity_tests.rs`
- [x] Scoped tests pass: `cargo test -p jx2-social --lib`, `cargo test -p jx2-social --test guild_chat_party_parity_tests --test chat_store_tests`, `cargo test -p jx2-app --test guild_session_tests --test party_session_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-social -p jx2-screens --lib -- -D warnings` and `cargo fmt -p jx2-social -p jx2-screens -- --check`
- [x] Sweep: `LEGACY_UNSUPPORTED_GUILD_BUTTONS` in `host/guild.rs` is empty or removed

## Log (one line per work session, maximum 5)
- 2026-12-16: Completed via Swarm (`exec-11-r` / `fix-11-2` `gemini-4-hydrogen-high`, `review-11-3` `gemini-4-neon-high` APPROVED).
