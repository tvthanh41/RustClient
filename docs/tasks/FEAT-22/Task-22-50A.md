# TASK-22-50A: Add F3 Tab 1 protocol codecs (`S2C 0x5e`/`0x87`/`0xa4`/`0x32`/`0x33`, `C2S 0x46` framing fix, `0x26/0x0d`), `title.txt` loader, and `U-3` Reborn sync

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, `U-F3T-1` & `U-3` resolution: missing F3 Tab 1 & reborn sync)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** TASK-22-49B (must be Completed)
- **Evidence:** [docs/evidence/f3-attribute-pad-and-hud-zorder.md](../../evidence/f3-attribute-pad-and-hud-zorder.md) — Addendum 5 (2026-12-09) §1

## Goal
Fix `C2sOpcode::SetMoodPhrase` (`0x46`) `VariableU32AtOffset1` framing, add codecs/handlers for `C2S 0x46`, `C2S 0x26 sub=0x0d`, `S2C 0x5e` (nickname), `S2C 0x87` (reborn 6..10 & cultural, resolving `U-3`), `S2C 0xa4` (charm), `S2C 0x34` tags `0x1c`/`0x1d` (reputation), and `S2C 0x32`/`0x33` title sync + `\settings\player\title.txt`.

## STOP — report back, do not improvise, if:
- Any `opcode_tests.rs` or `s2c_opcode_table_tests.rs` test asserts `C2sOpcode::SetMoodPhrase` uses `VariableU16AtOffset1` (update that test to `VariableU32AtOffset1 { min_size: 6, max_size: 37 }` citing `z_unpacked.exe 0x0050b650` / `SO2GameSvrD 0x0066a186`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "SetMoodPhrase\|S2cOpcode::ChatChannel" -- crates/jx2-protocol/src/` locates `0x46` and `S2cOpcode` insertion points.

## Steps
### Step 1 — `crates/jx2-protocol/src/{opcode.rs,dispatcher.rs,player.rs,social.rs}`, symbols `C2sOpcode::SetMoodPhrase`, `S2cOpcode`, `ServerPacket`, `ClientPacket`
- Fix `C2sOpcode::SetMoodPhrase` (`0x46`) to `PacketLengthSpec::VariableU32AtOffset1 { min_size: 6, max_size: 37 }`, and add `C2sSetMoodPhrase` (`[0x46, wLen:u32 (n+4), nick_nul[n]]`) + `C2sNotify::select_title(genre: u8, detail: u16)` (`[0x26, 0x0d, genre:u16_le, detail:u16_le]`, `0x0050b5e0`).
- Add `S2cNpcNicknameSync` (`0x5e`, `VariableU32AtOffset1`, `[0x5e, wLen:u32 (n+8), npc_dw_id:u32, nick_nul[n]]`), `S2cPlayerRebornSync` (`0x87`, Fixed 65 B, `reborn_hi = pkt[1]`, `cultural_hi = pkt[2]`), and `S2cPlayerCharmSync` (`0xa4`, Fixed 29 B, `charm: i32` at `+0x15..+0x19`), plus `S2C 0x32 sub=0x0f/0x10` & `S2C 0x33 sub=0x00` title payload helpers.

### Step 2 — `crates/jx2-world/src/{entity.rs,sync.rs,world.rs}` & `crates/jx2-app/src/game_session.rs`
- Add `reputation: i32`, `charm: i32`, `reborn_hi: u8`, `cultural_hi: u8`, `owned_titles: Vec<(u8, u16)>`, `active_title: Option<(u8, u16)>` on `WorldEntity` / `GameSession`.
- Handle `S2C 0x34` tags `0x1c` (lo16) / `0x1d` (hi16) -> `reputation`, `S2C 0x5e` -> update entity nickname (`stall_name`), `S2C 0x87` -> `reborn_hi`/`cultural_hi` (and wire effective `reborn = if reborn_hi != 0 { reborn_hi + 5 } else { task(0x602) & 0xff }` into `GameSession` / `local_equip_context` / `uplevel.txt` / Dodge & Accuracy, resolving `U-3`!), `S2C 0xa4` -> `charm`, `S2C 0x32 sub=0x0f/0x10` -> add/remove title, `S2C 0x33 sub=0x00` -> active title & `(0xff, 0xffff)` `custom_text_title_enabled`.
- Add `\settings\player\title.txt` loader resolving `(genre, detail)` -> title display text.

### Step 3 — `crates/jx2-protocol/tests/player_tests.rs` (937 lines), `crates/jx2-world/tests/vital_and_pk_sync_tests.rs`, `crates/jx2-app/tests/combat_session_tests.rs`
Add round-trip wire tests for `S2C 0x5e`/`0x87`/`0xa4`/`0x32(0x0f,0x10)`/`0x33(0x00)` & `C2S 0x46`/`0x26(0x0d)`, and `WorldState`/`GameSession` sync tests including `reborn` 0..10 (`task 0x602` vs `S2C 0x87`) and `S2C 0x34` tags `0x1c`/`0x1d`.

Run: `cargo test -p jx2-protocol --test player_tests --test opcode_tests && cargo test -p jx2-world --test vital_and_pk_sync_tests && cargo test -p jx2-app --lib`
Expect: all tests pass, 0 failed.

## Do NOT touch
- F3 Tab 1 widget binding & UI clicks (`crates/jx2-ui/src/item_screen.rs`, owned by TASK-22-50B).

## Done when
- [x] `C2S 0x46` (`VariableU32AtOffset1`), `C2S 0x26/0x0d`, `S2C 0x5e`, `S2C 0x87`, `S2C 0xa4`, `S2C 0x34` `0x1c`/`0x1d`, and `S2C 0x32`/`0x33` title packets decode/encode and update state.
- [x] Effective `reborn` (`0..=10`) resolves `U-3` across F3 EXP / Dodge / Accuracy and `title.txt` resolves `(genre, detail)`.
- [x] Scoped tests pass: `cargo test -p jx2-protocol --lib --test player_tests --test opcode_tests`, `cargo test -p jx2-world --lib --test vital_and_pk_sync_tests`, and `cargo test -p jx2-app --lib`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-protocol -p jx2-world -p jx2-app --lib --test player_tests --test opcode_tests -- -D warnings` and `cargo fmt -p jx2-protocol -p jx2-world -p jx2-app -- --check`.

## Log
- `2026-12-10`: `jx2-protocol` (`18+13+18+17+6=72` passed), `jx2-world` (`11+6+3=20` passed), `jx2-app` (`6+9+5=20` passed), `clippy -D warnings` & `fmt --check` & `jx2-ui`/`jx2-screens` check clean.
