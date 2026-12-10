# TASK-22-55A: Fix `DoCast` cooldown `action_offset`, linked-skill max-deadline progress, `S2C 0x34` tag `0x63` clear, and `GameSession::skill_cooldown_progress`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, skill cooldown timing & session query remediation)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** TASK-22-53 (must be Completed), TASK-22-54C (must be Completed)
- **Evidence:** [docs/evidence/skill-cooldown-clock-sweep.md](../../evidence/skill-cooldown-clock-sweep.md) — §3, §5, §6

## Goal
Fix `WorldState::step_entity_fsm` double-counted `action_offset` on `DoCast` release (`0x004a3e96`), compute `KSkillList::GetSkillCooldownProgress` (`0x0051a360`) across max-deadline linked skills, handle `S2C 0x34` tag `0x63`, and expose `GameSession::skill_cooldown_progress`.

## STOP — report back, do not improvise, if:
- `crates/jx2-world/tests/combat_cast_fsm_tests.rs` has tests outside `~150..154` that hardcode the double-counted `action_deadline = release_frame + release_frame` bug (verify every failing assertion against `0x004a3e96`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `TASK-22-53` (`sync.rs`) and `TASK-22-54C` (`world.rs`) are Completed.

## Steps
### Step 1 — `crates/jx2-combat/src/cooldown.rs`, symbols `CombatCooldowns::cooldown_progress` *(new)*, `active_blocking_cooldown`, `clear_skill_ids` *(new)*
- Update `active_blocking_cooldown` to pick the entry with the **maximum** `cooldown_deadline` across `skill_id` and all `mutex.linked_cd_skills(skill_id)` (`0x0051a360`), not the first positive link.
- Add `pub fn cooldown_progress(&self, skill_id: u16, now_tick: u64, mutex: &SkillMutexTable) -> f32`: using the max-deadline entry's `start_tick` (`action_deadline`) and `end_tick` (`cooldown_deadline`), return `(now_tick - start_tick) as f32 / (end_tick - start_tick) as f32` when `end_tick > now_tick && now_tick >= start_tick`, else `1.0` (`0x0051a360`).
- Add `pub fn clear_skill_ids<I: IntoIterator<Item = u16>>(&mut self, ids: I)` to support `S2C 0x34` tag `0x63` (`0x0051adc0`).

### Step 2 — `crates/jx2-world/src/world.rs` & `crates/jx2-world/src/sync.rs`
- In `WorldState::step_entity_fsm` (`world.rs`, `Attack -> Cast` release): pass `0` for `action_offset` to `self.cooldowns.record_cooldown(...)` (`0x004a3e96`), so 0-cooldown normal attacks (`ID=1,2`) stay ready and cooldowns are not stretched by `release_frame`.
- In `WorldSyncHandler::on_npc_med_sync` (`sync.rs`): handle `S2C 0x34` tag `0x63` (`i16` bitmask -> `clear_skill_ids` by `skill_type` ranges matching `0x00509ea9..0x00509f10`). In `apply_attack_cast_state`, resolve `skill_cast_interval` when `key == world.local_player`.

### Step 3 — `crates/jx2-app/src/game_session.rs`, symbols `GameSession::skill_cooldown_progress` *(new)*, `trigger_quickbar_slot`
- Add `pub fn skill_cooldown_progress(&self, skill_id: u16) -> f32` returning `1.0` if `!self.sim.world.local_skills.is_learned(skill_id)` (`0x00466a11`), otherwise `self.sim.world.cooldowns.cooldown_progress(skill_id, self.sim.world.current_tick, &self.sim.world.skill_mutex)`.
- In `trigger_quickbar_slot` (Type-25 immediate skill branch), record the skill's `skill_cast_interval` cooldown (`action_offset = 0`, `0x0049e58c`).

### Step 4 — `crates/jx2-combat/tests/combat_cooldown_tests.rs`, `crates/jx2-world/tests/combat_cast_fsm_tests.rs`, `crates/jx2-app/tests/combat_quickbar_tests.rs`
Update `combat_cast_fsm_tests.rs` (`~150..154`) to assert legacy `DoCast` parity (`action_deadline == Some(3)`, `remaining_ticks == 10`), and test max-deadline `[SkillCDShare]` progress, 0-cooldown normal attack (`ID=1`) having `progress == 1.0`, `S2C 0x34` tag `0x63` clear, and `GameSession::skill_cooldown_progress`.

Run: `cargo test -p jx2-combat --test combat_cooldown_tests && cargo test -p jx2-world --test combat_cast_fsm_tests && cargo test -p jx2-app --test combat_quickbar_tests --test combat_cast_stages_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-ui/**` and `crates/jx2-screens/src/host/skill_screen.rs` (owned by `TASK-22-55B` / `TASK-22-55C`).

## Done when
- [x] `DoCast` release passes `action_offset = 0`; 0-cooldown normal attacks (`ID=1,2`) never enter cooldown.
- [x] `GameSession::skill_cooldown_progress` returns `0.0..1.0` across self and `[SkillCDShare]` max-deadline mutex skills and `1.0` when ready or unlearned.
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib --test combat_cooldown_tests --test combat_validator_tests`, `cargo test -p jx2-world --lib --test combat_cast_fsm_tests`, and `cargo test -p jx2-app --lib --test combat_quickbar_tests --test combat_cast_stages_tests --test combat_session_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat -p jx2-world -p jx2-app --lib --test combat_cooldown_tests --test combat_cast_fsm_tests --test combat_quickbar_tests --test combat_cast_stages_tests -- -D warnings` and `cargo fmt -p jx2-combat -p jx2-world -p jx2-app -- --check`.
- [x] No unread field/state added.

## Log (one line per work session, maximum 5)
- 2026-12-10: Fixed `DoCast` `action_offset = 0`, max-deadline `cooldown_progress`, `Style1`-filtered `S2C 0x34` tag `0x63` clear, `GameSession::skill_cooldown_progress`, and Type-25 quickbar cooldown guard; scoped tests/clippy/fmt clean and Neon review approved.
