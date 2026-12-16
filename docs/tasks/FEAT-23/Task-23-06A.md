# TASK-23-06A: [SUBAGENT-06] Wire BladeTrail, AfterimageTrail, PointLights, StatusTints, Day/Night, Weather, Shadows & Ambient Audio

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-23)
- **Branch:** feat/FEAT-23-full-legacy-parity
- **Estimate:** 5h — stop and re-plan before exceeding 7h
- **Depends on:** TASK-23-00C
- **Evidence:** [docs/evidence/parity-audit-gameplay-configs-and-lua.md](../../evidence/parity-audit-gameplay-configs-and-lua.md) §2–3; [docs/evidence/parity-audit-stubs-todos-and-unknowns.md](../../evidence/parity-audit-stubs-todos-and-unknowns.md) §4

## Goal
Connect the orphaned rendering and audio subsystems: wire `BladeTrail` (`TODO(U-SFX-3)`), `AfterimageTrail` (`TODO(U-SFX-6)`), missile point lights (`U-VFX-2`), status tints (`TODO(FEAT-13-15-TINT)`), live `[TIMEAMBIENT]` day/night cycle (`U-22-AMBIENT-1`), `SubWorld.weather` particles, entity ground shadows (`shadow_*.ini`), DDS `.spr`/paletted TGA support, and `Bus::Ambient` + `U-AUDIO-1` SFX.

## STOP — report back, do not improvise, if:
- `U-VFX-1`/`U-VFX-2` (`BladeMtl` VFS paths or `AddLight` radius attenuation) requires new binary inspection of `represent3.dll` beyond `fx.rs`.
- Shader binding layout change in `skinned_mesh.wgsl` breaks `shader_parity_tests`.

## Pre-flight
1. `git status` clean; `TASK-23-00C` is Completed.
2. Inspect `crates/jx2-render/src/{fx.rs,terrain.rs,scene.rs,spr.rs,tga.rs}`, `crates/jx2-world/src/render_bridge.rs`, and `crates/jx2-audio/src/mixer.rs`.

## Steps
### Step 1 — `crates/jx2-render/src/{fx.rs,terrain.rs,scene.rs,npcres.rs,spr.rs,tga.rs}` & `shaders/skinned_mesh.wgsl`
1. Add dynamic point-light uniform support in `skinned_mesh.wgsl` + `scene.rs` (`MissileResDef.{light_radius, light_color_raw}`), load `shadow_*.ini`/`DecorateModelInfo.ini` (`npcres.rs`), and decode DDS `.spr` (`spr.rs`) + paletted/grayscale TGA (`tga.rs`).
2. Wire `BladeTrail` & `AfterimageTrail` emitters into `scene.rs`/`world_renderer.rs` frame submission, and add `TimeAmbientTable` live hour sampling (`scene.rs`, removing hardcoded `12.0`).

Run: `cargo test -p jx2-render --test fx_tests --test shader_parity_tests --test scene_pipeline_tests`
Expect: render pipeline, fx, and shader tests pass.

### Step 2 — `crates/jx2-world/src/{subworld.rs,render_bridge.rs,overhead_color.rs}`, `crates/jx2-audio/src/**`, `crates/jx2-screens/src/{world_renderer.rs,audio_director.rs}`
1. Consume `SubWorld.weather` + `TimeAmbientTable` from `config.ini` in `world_renderer.rs`, apply status tints & event `0x87` hooks in `render_bridge.rs` (removing `TODO(FEAT-13-15-TINT)` / `TODO(FEAT-13-15-EVENT87)`), and apply `NameColorPalette.npc_target`.
2. Activate `Bus::Ambient` map/weather loops and `U-AUDIO-1` ground-object/level-up/learn-skill SFX in `jx2-audio` + `audio_director.rs`.

Run: `cargo test -p jx2-audio --test audio_system_tests --test mixer_tests` & `cargo test -p jx2-world --test combat_status_render_tests --test world_audio_events_tests`
Expect: audio and world render bridge tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-combat/**`, `crates/jx2-world/src/{entity.rs,sync.rs,world.rs}`, `crates/jx2-screens/src/host.rs`.

## Done when
- [x] `BladeTrail`, `AfterimageTrail`, missile point lights, status tints, `[TIMEAMBIENT]` day/night cycle, `SubWorld.weather`, ground shadows, and `Bus::Ambient` are active in `world_renderer.rs` & `audio_director.rs`
- [x] `TODO(FEAT-13-15-TINT)` and `TODO(FEAT-13-15-EVENT87)` removed from `render_bridge.rs`
- [x] Scoped tests pass: `cargo test -p jx2-render --lib`, `cargo test -p jx2-render --test fx_tests --test shader_parity_tests --test scene_pipeline_tests`, `cargo test -p jx2-audio --test audio_system_tests --test mixer_tests`, `cargo test -p jx2-world --test combat_status_render_tests --test world_audio_events_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render -p jx2-audio -p jx2-screens --lib -- -D warnings` and `cargo fmt -p jx2-render -p jx2-audio -p jx2-screens -- --check`
- [x] Sweep: `TODO(FEAT-13-15-TINT)` and `hour_of_day = 12.0` hardcodes in `jx2-render`/`jx2-screens` return 0 hits

## Log (one line per work session, maximum 5)
- 2026-12-16: Completed via Swarm (`exec-14-r` / `fix-14-1` `gemini-4-hydrogen-high`, `review-14-2` `gemini-4-neon-high` APPROVED).
