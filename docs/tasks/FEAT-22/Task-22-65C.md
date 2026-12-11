# TASK-22-65C: Wire spatial missile, skill, and character/monster/NPC SFX playback and loop lifecycle in `WorldAudioDirector` and `ScreenHost`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3.5h
- **Depends on:** [TASK-22-63B](Task-22-63B.md), [TASK-22-64C](Task-22-64C.md), [TASK-22-65B](Task-22-65B.md) (must be Completed)
- **Evidence:** [docs/evidence/combat-skill-and-npc-action-sfx.md](../../evidence/combat-skill-and-npc-action-sfx.md) (§1–§4)

## Goal
Fix `WorldAudioDirector::play_missile_events` to resolve `\sound\技能音效\` and play spatially via `play_sfx_at_raw`, add `play_skill_audio_events` and `play_npc_action_audio_events` with loop tracking (`PersistSound` + footsteps), and wire them in `ScreenHost::tick_with`.

## STOP — report back, do not improvise, if:
- `AudioEngine::stop_sfx_raw` stops all voices of the same path globally when two players share a `PersistSound` — track active loop keys `(owner_dw_id, skill_id) -> raw_path` with reference count before calling `stop_sfx_raw`.
- Any test in `live_audio_seam_tests.rs` uses synthetic rooted `\Sound\missile_fly.wav` and fails once `\sound\技能音效\` prefix resolution applies.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `TASK-22-65A` (`resolve_combat_sound_path`, `NpcActionSoundTable`, `play_sfx_at_raw_with`) and `TASK-22-65B` (`RenderFrame` audio events) are present.

## Steps
### Step 1 — `crates/jx2-screens/src/audio_director.rs`, symbol `WorldAudioDirector`
1. Load `NpcActionSoundTable::load_from_vfs(fs)` in `WorldAudioDirector::new` and track `active_persist_loops: HashMap<(u32, u16), Vec<u8>>` + `active_npc_loops: HashMap<u32, Vec<u8>>`.
2. Fix `play_missile_events`: resolve `&event.sound_raw` through `jx2_combat::resolve_combat_sound_path(&event.sound_raw, false, 0)` (handles `\sound\技能音效\` prefix and `,` split) and call `audio.play_sfx_at_raw(&path, event.world_mps.0 as f32, event.world_mps.1 as f32)`, logging `tracing::debug!` on `Err`.
3. Add `play_skill_audio_events(&mut self, events: &[SkillAudioEvent])`:
   - On `stop`: remove `(owner_dw_id, skill_id)` from `active_persist_loops` and call `stop_sfx_raw` if no other owner holds that path.
   - Otherwise resolve `resolve_combat_sound_path(&e.raw_cell, e.crit, e.variant_seed)` and play via `play_sfx_at_raw_with(&path, e.world_mps.0 as f32, e.world_mps.1 as f32, e.looping || has_plus)`, recording active loop when looping.
4. Add `play_npc_action_audio_events(&mut self, events: &[NpcActionAudioEvent])`:
   - On `stop_loop`: stop & clear `active_npc_loops.remove(&e.entity_dw_id)`.
   - Otherwise look up `self.npc_sounds.action_sound_raw(e.sound_table_row, e.action_index)`, stop previous loop for that entity if `e.looping`, and call `audio.play_sfx_at_raw_with(&path, e.world_mps.0 as f32, e.world_mps.1 as f32, e.looping)`.
5. Add `stop_world_loops(&mut self)` clearing both maps and stopping active world loops.

### Step 2 — `crates/jx2-screens/src/host.rs`, symbol `ScreenHost::tick_with`
Beside `audio.play_missile_events(&frame.missile_audio_events)` (`~line 10439`), call `audio.play_skill_audio_events(&frame.skill_audio_events)` and `audio.play_npc_action_audio_events(&frame.npc_action_audio_events)`. Call `audio.stop_world_loops()` on `on_map_changed` / `return_to_login_from_world`.

### Step 3 — `crates/jx2-screens/tests/live_audio_seam_tests.rs`
Replace synthetic rooted `\\Sound\\missile_fly.wav` missile fixture with real relative `missle_res.txt` (`普通\棍b.wav` -> `\sound\技能音效\普通\棍b.wav`), `skill_res.txt` (`LauncherBurstSound_1` / `PersistSound` start+stop), and `人物动作声音表.txt` player footstep loop + monster attack one-shot spatial tests.

Run: `cargo test -p jx2-screens --test live_audio_seam_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `U-AUDIO-1` items (`GroundObject.sound_flag`, `[Game]` 9/10, `S2C 0x28` msg_type 6/7 — deferred).

## Done when
- [x] `WorldAudioDirector::play_missile_events` resolves `\sound\技能音效\` and plays spatially via `play_sfx_at_raw` (`crates/jx2-screens/src/audio_director.rs`).
- [x] `WorldAudioDirector::{play_skill_audio_events, play_npc_action_audio_events, stop_world_loops}` are wired in `ScreenHost::tick_with` (`crates/jx2-screens/src/host.rs`).
- [x] `live_audio_seam_tests` passes with relative `missle_res.txt`, `skill_res.txt`, and `人物动作声音表.txt` paths (production caller: `ScreenHost::tick_with -> WorldAudioDirector`).
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test live_audio_seam_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test live_audio_seam_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: 4 Neon — Wired spatial missile (`\sound\技能音效\`), skill (`PersistSound` refcounted loops), and NPC/player action SFX + `stop_world_loops` in `WorldAudioDirector` and `ScreenHost`; 48 tests passed (43 lib + 5 live_audio_seam_tests); clippy/fmt clean.
- 2026-12-11: 4 Neon — fix iteration 1: synced 2D listener via `audio.tick` before spatial SFX dispatch in `ScreenHost::tick_with`, and added offline `ScreenHost::tick` seam test covering relative missile/skill/NPC action SFX at `(40_000, 40_000)` + `S2C 0x22` `stop_world_loops()`; tests 58 passed
