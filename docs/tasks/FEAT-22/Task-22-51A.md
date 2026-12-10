# TASK-22-51A: Add F3 Tabs 2..4 protocol codecs (`S2C 0x3e`, `S2C 0x7f`, `C2S 0x57` framing fix, `C2S 0x63`, `C2S 0x26` pet subs)

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, `U-F3T-2`/`U-F3T-3`/`U-F3T-4` protocol codecs)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** TASK-22-50A (must be Completed)
- **Evidence:** [docs/evidence/f3-pet-master-marriage-protocols.md](../../evidence/f3-pet-master-marriage-protocols.md) — §1..4

## Goal
Fix `C2sOpcode::MasterPrentice` (`0x57`) `VariableU32AtOffset1` framing, and implement typed wire codecs in `jx2-protocol` for `S2C 0x3e` (`S2cFriendRelationSync`), `S2C 0x7f` (`S2cMasterPrenticeSync`), `C2S 0x57` (`C2sMasterPrentice`), `C2S 0x63` (`C2sOnNotifyString`), and `C2S 0x26` pet sub-op constants.

## STOP — report back, do not improvise, if:
- Any `opcode_tests.rs` test asserts `C2sOpcode::MasterPrentice` uses `VariableU16AtOffset1` (update that test to `VariableU32AtOffset1 { min_size: 6, max_size: 134 }` citing `0x0050c0a0`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "MasterPrentice\|OnNotifyString" -- crates/jx2-protocol/src/` confirms existing enum variants and `social.rs` structure.

## Steps
### Step 1 — `crates/jx2-protocol/src/{opcode.rs,dispatcher.rs,social.rs}`, symbols `C2sOpcode`, `S2cOpcode`, `ServerPacket`, `ClientPacket`
1. Fix `C2sOpcode::MasterPrentice` (`0x57`) in `opcode.rs:312` to `PacketLengthSpec::VariableU32AtOffset1 { min_size: 6, max_size: 134 }`.
2. Add `S2cOpcode::FriendRelationSync = 0x3e` and `S2cOpcode::MasterPrenticeSync = 0x7f` (`VariableU32AtOffset1`) + `ServerPacket` variants and dispatcher entries:
   - `S2cFriendRelationSync`: decode `sub 0x04` tag stream (`0x00` end, `0x01` `"unit\ngroup"`, `0x02` `u8 online + NUL name + u32 friendliness`), `sub 0x09` single relation (`u8 rel_type + i32 state + NUL name`), and `sub 0x00/0x01/0x0a/0x0c`.
   - `S2cMasterPrenticeSync`: decode `sub 0x15` (`words`, `root_name`, recursive `105 B` `KMasterPrenticeNode` + `str_count` NUL strings + `map_count` `(NUL key + 17 B)` + `i16 child_count` children), `sub 0x16` pending list, `sub 0x17` incremental update, `sub 0x18` control.
3. Add `C2sMasterPrentice` (`C2S 0x57`, `sub 0x00..0x0e` with exact lengths `6/10/11/38/42/134`), `C2sOnNotifyString` (`C2S 0x63`, Fixed 38 B: `[0x63, sub=0, slot:u32, name:[u8;32]]`), and `C2sNotify` pet/MP constants (`0x3f`, `0x40`, `0x41`, `0x42`, `0x67`, `0x33`).

### Step 2 — `crates/jx2-protocol/tests/social_tests.rs` (169 lines) & `crates/jx2-protocol/tests/opcode_tests.rs` (931 lines)
Add round-trip encode/decode tests for every `S2C 0x3e`, `S2C 0x7f` (including recursive `KMasterPrenticeNode` tree), `C2S 0x57`, `C2S 0x63`, and `C2S 0x26` pet sub-op, plus `C2sOpcode::MasterPrentice` length-spec check.

Run: `cargo test -p jx2-protocol --lib --test social_tests --test opcode_tests --test dispatcher_integration_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-app/` and `crates/jx2-ui/` session/UI handlers (owned by TASK-22-51B and TASK-22-51C).

## Done when
- [x] `S2C 0x3e`, `S2C 0x7f`, `C2S 0x57` (`VariableU32AtOffset1`), `C2S 0x63`, and `C2S 0x26` pet subs encode/decode cleanly.
- [x] Scoped tests pass: `cargo test -p jx2-protocol --lib --test social_tests --test opcode_tests --test dispatcher_integration_tests --test s2c_opcode_table_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-protocol --lib --test social_tests --test opcode_tests -- -D warnings` and `cargo fmt -p jx2-protocol -- --check`.
- [x] Downstream compile check clean: `cargo check -p jx2-app -p jx2-screens`.

## Log
- 2026-12-10: Completed via auto-task-runner (`exec-13` / `fix-13-1` `gemini-4-hydrogen-high`, `review-13-2` `gemini-4-neon-high` APPROVED).
