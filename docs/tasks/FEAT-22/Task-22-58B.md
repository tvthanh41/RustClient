# TASK-22-58B: Wire S2C 0x27 cmd_state=0x0b buff PersistSFX_1/2 add/remove lifecycle in jx2-world

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, `U-SFX-5` resolution: buff skill persistent VFX)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** TASK-22-58A (must be Completed)
- **Evidence:** [docs/evidence/skill-animation-and-3e-sfx-rendering.md](../../evidence/skill-animation-and-3e-sfx-rendering.md) — §2, Addendum (2026-12-11) §2

## Goal
Handle `S2C 0x27` (`S2cNpcSecondarySync`) `cmd_state = 0x0b` (`param1 = skill_id | (level << 16)`, `param2 != 0` add / `== 0` remove) so buff skills spawn and clear looping `SkillResourceEntry::persist_sfx` effects on local and remote entities.

## STOP — report back, do not improvise, if:
- `S2cNpcSecondarySync` (`crates/jx2-protocol`) does not expose the packet's `flag` byte (`[pkt+0x16]`) needed for the `0x004e52b1` local-player skip check.
- `WorldState::remove_entity` or `NpcDoing::Death`/`Corpse` transition anchor has changed.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Verify `SkillResourceEntry::persist_sfx` (`crates/jx2-combat/src/data/skill_def.rs`) is already populated for `Skill 26` (`Kim Chung Tráo`), `Skill 111` (`Túy Điệp`), and `Skill 105` (`Thông Tý Quyền`).

## Steps
### Step 1 — `crates/jx2-world/src/world.rs`, symbols `ActiveSkillEffect`, `WorldState::{add_persist_skill_effect, remove_persist_skill_effect, clear_entity_persist_effects}`
1. Add `pub persist_owner: Option<(u32, u16)>` (`(dw_id, skill_id)`) to `ActiveSkillEffect` (default `None` for burst/end/target/missile effects).
2. Add `add_persist_skill_effect(&mut self, dw_id: u32, skill_id: u16)`:
   - Look up entity `mps` by `dw_id` and `SkillResourceEntry::persist_sfx` for `skill_id`; return early if already active for `(dw_id, skill_id)`.
   - Push a looping `ActiveSkillEffect` (`anchor_dw_id: Some(dw_id)`, `persist_owner: Some((dw_id, skill_id))`, `looping: true`, `wait_ticks: 0`, `start_tick: self.current_tick`) for each non-empty `persist_sfx` slot (`0x004aa8e0` stage=2).
3. Add `remove_persist_skill_effect(&mut self, dw_id: u32, skill_id: u16)` (`0x004aadb0`) and `clear_entity_persist_effects(&mut self, dw_id: u32)`; call `clear_entity_persist_effects` on `remove_entity` and on transition to `NpcDoing::Death` / `NpcDoing::Corpse`.

Run: `cargo test -p jx2-world --lib`
Expect: lib tests pass.

### Step 2 — `crates/jx2-world/src/sync.rs`, symbol `WorldSyncHandler::on_npc_secondary_sync`
1. Enforce the `0x004e52b1` local-player gate: skip when `is_local && p.flag == 0`.
2. Add `0x0b` arm (`0x0049dab4..0x0049dbce`): `let skill_id = (p.param1 & 0xffff) as u16;` — if `p.param2 != 0` call `world.add_persist_skill_effect(p.npc_id, skill_id)`, else call `world.remove_persist_skill_effect(p.npc_id, skill_id)`.

### Step 3 — `crates/jx2-world/tests/persist_sfx_tests.rs` *(new)*
Test: `S2C 0x27` `cmd_state = 0x0b` with `param2 != 0` spawns looping `PersistSFX_1` descriptors for Skills `26`, `111`, and `105` on local (`flag != 0`) and remote NPCs; duplicate `0x0b` does not duplicate entries; `param2 == 0`, entity death, and `remove_entity` clear them; `flag == 0` skips local player (`0x004e52b1`).

Run: `cargo test -p jx2-world --test persist_sfx_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/world_renderer.rs` (`TASK-22-58C`), `WorldState::sync_world` (`TASK-22-60A`).

## Done when
- [x] `S2C 0x27` `cmd_state = 0x0b` (`param2 != 0` / `== 0`) adds and removes looping `PersistSFX_1/2` descriptors, and death/`remove_entity` purge them.
- [x] Test `persist_sfx_tests` passes (production caller: `WorldSyncHandler::on_npc_secondary_sync -> WorldState::add_persist_skill_effect -> WorldRenderBridge::collect_skill_effects`).
- [x] Scoped tests pass: `cargo test -p jx2-world --lib --test persist_sfx_tests --test missile_presentation_tests --test network_sync_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-world --lib --test persist_sfx_tests -- -D warnings` and `cargo fmt -p jx2-world -- --check`.
- [x] Sweep: `persist_sfx` in `crates/jx2-world/src/` has callers in `add_persist_skill_effect`; `TODO(U-SFX-5)` resolved.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: Completed and reviewed (approved on first pass); scoped tests, clippy, and fmt passed.
