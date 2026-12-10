# TASK-22-48B: Add F5 Life Skill (`S2C 0x4f`/`0x69`/`0x6a`/`0x32`, `C2S 0x51`) & Book practice (`S2C 0x32/0x11`, `C2S 0x26/0x14`) sync

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, `U-F5-1` resolution: live F5 Tabs 1–3 data & practice actions)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** TASK-22-48 (must be Completed)
- **Evidence:** [docs/evidence/f5-skill-tree-tooltip-and-level-picker.md](../../evidence/f5-skill-tree-tooltip-and-level-picker.md) — Addendum (2026-12-09) §1 (`U-F5-1`)

## Goal
Implement protocol codecs and `GameSession` state for F5 Tab 1 Life Skills (`S2C 0x4f`, `0x69`, `0x6a`, `0x32` subs `0x0a..0x0c`, `C2S 0x51`) and Tabs 2–3 Book practice (`S2C 0x32` sub `0x11`, `C2S 0x26` sub `0x14`), and bind live values into F5 Tabs 1–3.

## STOP — report back, do not improvise, if:
- `S2cOpcode` or `opcode_tests.rs` relies on `Unverified0x69` by exact identifier outside `crates/jx2-protocol` (grep before renaming to `LifeSkillRecipeAdd`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "Unverified0x69\|CatchLifeSkill" -- crates/` lists all existing references.

## Steps
### Step 1 — `crates/jx2-protocol/src/{opcode.rs,dispatcher.rs,item.rs}`, symbols `S2cOpcode`, `ServerPacket`, `ClientPacket`
- Add `LifeSkillSync = 0x4f` (`Fixed(15)`), rename `Unverified0x69` -> `LifeSkillRecipeAdd = 0x69` (`Fixed(5)`), add `LifeSkillRecipeRemove = 0x6a` (`Fixed(5)`), and add decode helpers for `S2C 0x32` subs `0x0a`/`0x0b`/`0x0c` (life skill learn/update) and `0x11` (book practice `+1` for `item_id: u32`).
- Add `C2sCatchLifeSkill` (`C2S 0x51`, Fixed 9 B: `[0x51, op:u32, skill_id:u32]`, `0x005085e0`) and `C2sNotify::book_add_point(equip_slot: u8, target_slot: u8, amount: u16)` (`C2S 0x26 sub=0x14`, `0x00508640`).

### Step 2 — `crates/jx2-app/src/game_session.rs`, symbols `LifeSkillStore`, `GameSession`
- Add `LifeSkillEntry { skill_type: u8, skill_id: u8, level: u8, max_level: u8, exp: u32, flag: u8 }` + `recipes: Vec<u32>` on `GameSession`.
- Handle `S2C 0x4f`, `0x69`, `0x6a`, and `0x32` subs `0x0a`/`0x0b`/`0x0c` (upsert/remove/update life skills) and `0x32` sub `0x11` (increment equipped Book/SubBook `level` practice `+1`). Expose `life_skills()`, `request_catch_life_skill(skill_id)`, and `request_book_add_point(equip_slot, target_slot, amount)`.

### Step 3 — `crates/jx2-screens/src/host/skill_screen.rs` & `crates/jx2-screens/src/host.rs`
- Bind F5 Tab 1 (`TabPage_1_*`) `txtName1..4`, `txtLevel1..4`, `ExpProgress1..4`, `txtExp1..4` (plus `btnForward`/`btnBack` paging) from `session.life_skills()`, and Tab 2/3 `TxtPractice`/`TxtProgress`/`Progress` from equipped Book/SubBook (`S2C 0x31` + `0x32/0x11`) with `BtnAddPoint` emitting `C2S 0x26 sub=0x14`.

### Step 4 — `crates/jx2-protocol/tests/opcode_tests.rs` (931 lines) & `crates/jx2-screens/tests/skill_screen_tests.rs` (1,188 lines)
Round-trip encode/decode `S2C 0x4f`/`0x69`/`0x6a`/`0x32(0x0a..0x0c,0x11)` and `C2S 0x51`/`0x26(0x14)`, and verify F5 Tab 1 renders synced life skills and Tab 2 updates practice on `S2C 0x32/0x11`.

Run: `cargo test -p jx2-protocol --test opcode_tests && cargo test -p jx2-app --lib && cargo test -p jx2-screens --test skill_screen_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- F3 secondary tabs (`crates/jx2-ui/src/item_screen.rs`, owned by TASK-22-49A/49B/50A..51C).

## Done when
- [x] `S2C 0x4f`/`0x69`/`0x6a`/`0x32(0x0a..0x0c, 0x11)` and `C2S 0x51`/`0x26(0x14)` decode/encode cleanly and update `GameSession`.
- [x] F5 Tab 1 renders live life skills and Tabs 2–3 render live book practice + `BtnAddPoint`.
- [x] Scoped tests pass: `cargo test -p jx2-protocol --lib --test opcode_tests --test dispatcher_integration_tests`, `cargo test -p jx2-app --lib`, and `cargo test -p jx2-screens --lib --test skill_screen_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-protocol -p jx2-app -p jx2-screens --lib --test opcode_tests --test skill_screen_tests -- -D warnings` and `cargo fmt -p jx2-protocol -p jx2-app -p jx2-screens -- --check`.

## Log
- 2026-12-10: Completed via auto-task-runner (`exec-8` / `fix-8-1` `gemini-4-hydrogen-high`, `review-8-2` `gemini-4-neon-high` APPROVED).
