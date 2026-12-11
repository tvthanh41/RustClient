# TASK-22-65B: Emit spatial missile, skill (Burst/Target/Persist), and character/monster/NPC action audio events into `RenderFrame`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** [TASK-22-63A](Task-22-63A.md), [TASK-22-65A](Task-22-65A.md) (must be Completed)
- **Evidence:** [docs/evidence/combat-skill-and-npc-action-sfx.md](../../evidence/combat-skill-and-npc-action-sfx.md) (§1–§4)

## Goal
Attach `world_mps` to `MissileAudioEvent` (including single-tick terminal phases), schedule skill burst/target/persist sound events in `WorldState`, and emit character/monster/NPC action transition audio events into `RenderFrame` per `0x004a2351..0x004a2443`.

## STOP — report back, do not improvise, if:
- `RenderFrame` or `MissileAudioEvent` struct literal construction exists in test files outside `render_bridge_tests.rs` and `missile_presentation_tests.rs` (check `rg "MissileAudioEvent|RenderFrame" crates/`).
- Normal-NPC `人物动作声音表.txt` row index (`4 + npc_res_row_idx`) cannot be read from `NpcResRegistry` without adding a small getter on `NpcResRegistry`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Verify `rg -n "MissileAudioEvent|RenderFrame" crates/` and check `NpcResRegistry` normal-NPC row index visibility.

## Steps
### Step 1 — `crates/jx2-world/src/world.rs`, symbols `WorldState`, `spawn_cast_burst_effects`, `add_persist_skill_effect`, `remove_persist_skill_effect`, `spawn_target_sfx`, `consume_missile_phase_sfx_events`
1. Add pending audio event buffers on `WorldState`: `pending_skill_audio: Vec<SkillAudioCommand>` (with `Start { owner_dw_id, skill_id, raw_cell, world_mps, wait_ticks, looping, crit, seed }` and `StopPersist { owner_dw_id, skill_id }`) and `pending_missile_audio: Vec<MissileAudioEvent>` (capturing `world_mps` from `consume_missile_phase_sfx_events` so single-tick `Collision`/`Vanish` sounds are never dropped).
2. Emit `SkillAudioCommand::Start` from `spawn_cast_burst_effects` (`launcher_burst_sound[0..2]` respecting `waittime_ticks`), `spawn_target_sfx` (`target_sound`), and `add_persist_skill_effect` (`persist_sound`, `looping = true`); emit `StopPersist` in `remove_persist_skill_effect` and `clear_entity_persist_effects` (on death/despawn).
3. Tick delayed `wait_ticks` skill audio in `WorldState::step_tick` so `LauncherBurstSound_1/2` fires at the exact wait tick.

### Step 2 — `crates/jx2-world/src/render_bridge.rs`, symbols `MissileAudioEvent`, `SkillAudioEvent`, `NpcActionAudioEvent`, `RenderFrame`, `WorldRenderBridge`
1. Add `pub world_mps: (i32, i32)` to `MissileAudioEvent` (populated in `collect_missiles` and drained `pending_missile_audio`).
2. Add `SkillAudioEvent` (`owner_dw_id: u32, skill_id: u16, raw_cell: Vec<u8>, world_mps: (i32, i32), crit: bool, variant_seed: usize, looping: bool, stop: bool`) and `NpcActionAudioEvent` (`entity_dw_id: u32, sound_table_row: usize, action_index: usize, world_mps: (i32, i32), looping: bool, stop_loop: bool`), and expose `pub skill_audio_events: Vec<SkillAudioEvent>` and `pub npc_action_audio_events: Vec<NpcActionAudioEvent>` on `RenderFrame`.
3. In `collect_scene_inner`, track each entity's previous `(NpcDoing, LogicalAction)` in `WorldRenderBridge`:
   - `row = if entity.kind == NpcKind::Player { player_body_row(entity) /* 0..=3 */ } else { 4 + normal_npc_res_row }`.
   - Local player `Walk | Run`: emit `looping = true`; local player `Stand | FightStand` or skill cast start: emit `stop_loop = true` (`0x004a2351`, `0x005b59ae`).
   - Non-local entities skip `None | Stand | Walk | Run` (`0x004a23f6..0x004a2414`); all entities entering non-idle/non-corpse states (`Attack | Cast | Hurt | Hurt2 | Death | Knockdown | GetUp | Jump | Special1..=3 | Sit`) emit one-shot `looping = false`.

### Step 3 — NEW `crates/jx2-world/tests/world_audio_events_tests.rs`
Test:
- Single-tick missile `Collision`/`Vanish` emits `MissileAudioEvent` with `world_mps`.
- Skill burst audio respects `Waittime`, target sound fires on hit, and `S2C 0x27` `PersistSound` emits start and stop events.
- Local player Walk -> Stand emits loop start then stop; monsters/NPCs skip Walk/Stand and emit Attack/Hurt/Death one-shots with `sound_table_row = 4 + res_row`.

Run: `cargo test -p jx2-world --test world_audio_events_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/audio_director.rs` & `host.rs` (owned by `TASK-22-65C`).

## Done when
- [x] `MissileAudioEvent` carries `world_mps`, and `RenderFrame` exposes `skill_audio_events` and `npc_action_audio_events` (`crates/jx2-world/src/render_bridge.rs`).
- [x] `WorldState` schedules burst/target/persist skill audio and `WorldRenderBridge` emits player/monster/NPC action audio transitions (`world.rs`, `render_bridge.rs`).
- [x] `world_audio_events_tests` passes (production caller: `ScreenHost::tick -> GameSession::step_and_render -> WorldRenderBridge::collect_scene`).
- [x] Scoped tests pass: `cargo test -p jx2-world --lib --test world_audio_events_tests --test missile_presentation_tests --test render_bridge_tests --test persist_sfx_tests` and `cargo check -p jx2-screens`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-world --lib --test world_audio_events_tests --test missile_presentation_tests --test render_bridge_tests --test persist_sfx_tests -- -D warnings` and `cargo fmt -p jx2-world -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: 4 Neon — Added `normal_npc_row` on `NpcResRegistry`, `world_mps` on `MissileAudioEvent`, pending skill/missile audio scheduling on `WorldState`, `SkillAudioEvent`/`NpcActionAudioEvent` on `RenderFrame`, §2 evidence addendum, and `world_audio_events_tests`; tests 133 passed; clippy/fmt clean
- 2026-12-11: 4 Neon — fix iteration 1: clear stale audio queues & stop remote persists in `sync_world`, emit local footstep `stop_loop` on detach/remove, suppress duplicate `Attack -> Cast` release audio, fix `WildWolf` comment; tests 136 passed
