# TASK-23-04A: [SUBAGENT-04] Implement Friends (`KUiChatCentre`), Mail (`KUiPostOffice*`) & full Player Context Menu

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-23)
- **Branch:** feat/FEAT-23-full-legacy-parity
- **Estimate:** 4h — stop and re-plan before exceeding 6h
- **Depends on:** TASK-23-00C
- **Evidence:** [docs/evidence/parity-audit-protocol-and-opcodes.md](../../evidence/parity-audit-protocol-and-opcodes.md) §4–5 (`U-23-PROTO-2`); [docs/evidence/parity-audit-ui-screens-and-widgets.md](../../evidence/parity-audit-ui-screens-and-widgets.md) §1–2

## Goal
Build the missing Friends/Enemy/Blacklist store and `KUiChatCentre` (`0x701d_2957`, `F6`), implement the Mail subsystem (`KUiPostOffice*`, `C2S 0x69`), and expand `host/player_interact.rs` from 4 to all 11 legacy right-click player actions (`AddFriend`, `ViewEquip`, `Follow`, `GuildInvite`, `Duel`, `Blacklist`, `CopyName`).

## STOP — report back, do not improvise, if:
- `U-23-PROTO-2` (C2S friend add/remove wire layout) is missing from `jx2-protocol` (`TASK-23-00A`).
- `KUiChatCentre` (`0x701d_2957`) or `KUiPostOffice*` INI hashes are missing from `ui.pak`/`update_c.pak`.

## Pre-flight
1. `git status` clean; `TASK-23-00C` is Completed.
2. Confirm `host/friends.rs` and `host/mail.rs` stubs exist from `TASK-23-00C`.

## Steps
### Step 1 — `crates/jx2-social/src/{store.rs,view.rs}` (+ new `friends.rs`/`mail.rs` modules in `jx2-social/src/`)
1. Add `FriendListStore` consuming all `S2C 0x3e` relation sub-cmds (groups, online/offline, sworn/marriage, blacklist) and emitting C2S friend requests.
2. Add `MailStore` (inbox, outbox, read/claim attachments, send/delete) paired with `C2S 0x69 MailOperation`.

Run: `cargo test -p jx2-social --lib`
Expect: friend and mail store unit tests pass.

### Step 2 — `crates/jx2-screens/src/host/{friends.rs,mail.rs,player_interact.rs}` & `crates/jx2-social/tests/friends_mail_parity_tests.rs`
1. Implement `KUiChatCentre` (`host/friends.rs`) and `KUiPostOfficeFrame`/`InBox`/`OutBox`/`Mail`/`MailList` (`host/mail.rs`).
2. Expand `PlayerSocialMenuState` (`host/player_interact.rs`) with `AddFriend`, `ViewEquip`, `Follow`, `GuildInvite`, `Duel`, `Blacklist`, `CopyName` and add integration tests in `crates/jx2-social/tests/friends_mail_parity_tests.rs`.

Run: `cargo test -p jx2-social --test friends_mail_parity_tests`
Expect: all friends, mail, and context menu tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/host.rs`, `crates/jx2-app/src/game_session.rs`, `crates/jx2-protocol/**`.

## Done when
- [x] `KUiChatCentre` (`F6`), `KUiPostOffice*` mail system, and 11-action Player Context Menu are wired via `jx2-social` & `host/{friends,mail,player_interact}.rs`
- [x] Test `friends_mail_parity_tests` passes in `crates/jx2-social/tests/friends_mail_parity_tests.rs`
- [x] Scoped tests pass: `cargo test -p jx2-social --lib`, `cargo test -p jx2-social --test friends_mail_parity_tests`, `cargo test -p jx2-screens --lib`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-social -p jx2-screens --lib -- -D warnings` and `cargo fmt -p jx2-social -p jx2-screens -- --check`
- [x] Sweep: `PlayerSocialMenuState` covers all 11 actions cleanly

## Log (one line per work session, maximum 5)
- 2026-12-16: Completed via Swarm (`exec-10-r` / `fix-10-1` `gemini-4-hydrogen-high`, `review-10-2` `gemini-4-neon-high` APPROVED).
