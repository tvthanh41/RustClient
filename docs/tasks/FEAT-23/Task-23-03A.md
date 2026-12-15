# TASK-23-03A: [SUBAGENT-03] Resolve `jx2-world` sync gaps, `npcs.txt` AES/names & `NpcDoing 13..=28`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-23)
- **Branch:** feat/FEAT-23-full-legacy-parity
- **Estimate:** 4h — stop and re-plan before exceeding 6h
- **Depends on:** TASK-23-00C
- **Evidence:** [docs/evidence/parity-audit-protocol-and-opcodes.md](../../evidence/parity-audit-protocol-and-opcodes.md) §3–4; [docs/evidence/parity-audit-stubs-todos-and-unknowns.md](../../evidence/parity-audit-stubs-todos-and-unknowns.md) §1–2

## Goal
Close remaining `jx2-world` protocol/entity gaps: apply `S2C 0x24 state_flags` & mantle/aura slots, map remaining `S2C 0x26`/`0x27` subcommands (`TODO(FEAT-11-05G/H/I)`), consume `S2C 0x34` remaining tags (incl. `0x0b` cloak) and `0x87`/`0xa4` tails, load `npcs.txt` via AES + `npc_replace_name_*` (`TODO(FEAT-11-01A/B)`), and refine `NpcDoing 13..=28` (`TODO(FEAT-11-06-ANIM)`).

## STOP — report back, do not improvise, if:
- Any `S2C 0x34` tag above `0x8a` conflicts with `WorldEntity` field invariants in `entity.rs`.
- `npcs.txt` AES decryption causes any regression in `npc_template_hash_sync_tests`.

## Pre-flight
1. `git status` clean; `TASK-23-00C` is Completed.
2. Inspect `crates/jx2-world/src/{sync.rs,entity.rs,fsm.rs,template.rs}`.

## Steps
### Step 1 — `crates/jx2-world/src/{template.rs,fsm.rs,visual_action.rs,obj.rs}`
1. Switch `NpcTemplateTable::from_vfs` to `jx2_data::load_tab_bytes_from_vfs` (`TODO(FEAT-11-01A)`), load `npc_replace_name_{new,old}.txt` for `STR_*` keys (`TODO(FEAT-11-01B)`), and parse col 24 AI type / col 38 drop count + `series_atk`/`life_max`/`replace_res` usage.
2. Refine `NpcDoing 13..=28` `LogicalAction` mapping in `fsm.rs` (`TODO(FEAT-11-06-ANIM)`) and consume `GroundObject.{sound_flag, have_name, color_or_flag}` in `obj.rs` (`U-AUDIO-1`).

Run: `cargo test -p jx2-world --test template_and_entity_tests --test fsm_and_movement_tests --test ground_object_sync_tests`
Expect: template, FSM, and ground object tests pass.

### Step 2 — `crates/jx2-world/src/{entity.rs,sync.rs,world.rs,attr_tables.rs}`
1. Apply `S2C 0x24` `state_flags`, `packed_23` (mantle), `mount_aura_*`, and `life_percent`; route knockback/drag target coords (`0x26`), `0x27` `cmd_state`s (`TODO(FEAT-11-05H)`), and `initial_command_id` (`TODO(FEAT-11-05I)`).
2. Wire `S2C 0x34` tag `0x0b` cloak + remaining tags, `0x87`/`0xa4` tails, `player_reborn.txt` stat-cap table (`world.rs:1831`), `attr_tables.rs` full `title.txt` columns, and newly decoded S2C packets (`0x41, 0x70, 0x8d, 0x92`) into `WorldState`.

Run: `cargo test -p jx2-world --test network_sync_tests --test s2c_0x26_combat_reaction_tests --test world_npc_doing_sync_tests`
Expect: all world sync tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-world/src/{pk.rs,player_effect.rs,action_duration.rs}` (owned by `SUBAGENT-01`), `crates/jx2-world/src/{subworld.rs,render_bridge.rs,overhead_color.rs}` (owned by `SUBAGENT-06`).

## Done when
- [x] `S2C 0x24 state_flags`, `0x26`/`0x27` subcommands, `0x34` tag `0x0b`, `npcs.txt` AES + `npc_replace_name_*`, and `NpcDoing 13..=28` are wired in `jx2-world`
- [x] `TODO(FEAT-11-01A)`, `TODO(FEAT-11-01B)`, `TODO(FEAT-11-05G/H/I)`, `TODO(FEAT-11-06-ANIM)` removed cleanly
- [x] Scoped tests pass: `cargo test -p jx2-world --lib`, `cargo test -p jx2-world --test template_and_entity_tests --test network_sync_tests --test s2c_0x26_combat_reaction_tests --test fsm_and_movement_tests --test attr_tables_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-world --lib --test template_and_entity_tests --test network_sync_tests --test attr_tables_tests -- -D warnings` and `cargo fmt -p jx2-world -- --check`
- [x] Sweep: `TODO(FEAT-11-01A)` and `TODO(FEAT-11-06-ANIM)` in `crates/jx2-world/` return 0 hits

## Log (one line per work session, maximum 5)
- 2026-12-15: Completed via Swarm (`exec-8` / `fix-8-2` `gemini-4-hydrogen-high`, `review-8-3` `gemini-4-neon-high` APPROVED).
