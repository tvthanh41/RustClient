# TASK-22-30A: Decode remaining `S2C 0x34` combat/speed/element/EXP tags and load `gblvar_cfg.ini` & `uplevel.txt` in `jx2-world` / `jx2-app`

- **Status:** `[ ]` Planned
- **Severity:** `HIGH`
- **Complexity:** `[Complexity: High]`
- **Origin:** Planned (FEAT-22, Live Client Playtest Remediation — F3 Character Attributes, Layer A)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 2.5h — stop and re-plan before exceeding 4.0h
- **Depends on:** `TASK-22-22-01` (must be Completed)
- **Evidence:** [docs/evidence/f3-attribute-pad-and-hud-zorder.md](../../evidence/f3-attribute-pad-and-hud-zorder.md) — Addendum 2 (2026-12-08) §§1–4 (`S2C 0x34` tags, `gblvar_cfg.ini`, `uplevel.txt`)

## Goal
Decode all remaining F3 combat, speed, 5-element, and 64-bit EXP tags from `S2C 0x34`, zero-initialize `unspent_stat_points` on `S2C 0x23` (matching server delta-sync omission of `0`), load `\settings\datacfg\gblvar_cfg.ini` and `\settings\uplevel.txt` from VFS to compute client-side `Né tránh` (Dodge), `Chính xác` (Accuracy), and `TxtNextLevelExp`, and expose them via `GameSession`.

## STOP — report back, do not improvise, if:
- `S2C 0x34` tag `0x0a`/`0x0e`/`0x0f` 64-bit EXP combination bit widths differ from `z_unpacked.exe 0x508bf8..0x508d6b` — inspect those exact instructions before implementing `0x0a/0x0e/0x0f`.
- `gblvar_cfg.ini` (`[GlovalVariable]`) uses a different key spelling (`Desterity` vs `Dexterity`, `Doge` vs `Dodge`) — match the exact shipped spelling `gblvar{TransLife,Level,Strength,Desterity,Energy,Vitality,Observe}2{Doge,Hit}Para`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-world/src/{entity.rs, sync.rs, world.rs}` and `crates/jx2-app/src/game_session.rs` (`local_player_identity`).

## Steps
### Step 1 — `crates/jx2-world/src/{entity.rs, sync.rs}`, add `CombatAttrSync` & decode all F3 `S2C 0x34` tags
1. In `entity.rs`: add `#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)] pub struct CombatAttrSync` on `WorldEntity` storing zero-initialized fields: `fixed_damage: i32`, `outer_def_pct: i32`, `outer_def_flat: i32`, `inner_def_pct: i32`, `inner_def_flat: i32`, `fatal_strike: i32`, `crit_rate: i32`, `crit_def: i32`, `crit_dmg_bonus: i32`, `crit_dmg_red: i32`, `armor_pierce: i32`, `dmg_negation: i32`, `cast_speed: i32`, `attack_speed: i32`, `dodge_bonus: i32`, `accuracy_bonus: i32`, `element_attack: [i32; 5]`, `element_defend: [i32; 5]`, `walk_speed_attr: Option<u8>`, `run_speed_attr: Option<u8>`.
2. In `sync.rs`:
   - On `S2C 0x23` (`apply_player_fields`), initialize `entity.unspent_stat_points.get_or_insert(0)` so a server-omitted `0` tag `0x1a` reports `Some(0)` rather than `None`.
   - In `on_npc_tag_value_sync`: decode tags `0x0a`/`0x0e`/`0x0f` (EXP), `0x1f` (`attack_speed`), `0x2c` (`walk = lo8`, `run = hi8`, updating `walk_speed_attr`/`run_speed_attr` and `entity.walk_speed`/`entity.run_speed`), `0x3b` (`fixed_damage`), `0x3c` (`fatal_strike = (v as i16) >> 8`), `0x3d` (`outer_def_pct = (v as i16) >> 8`, `inner_def_pct = (v & 0xff) as i32`), `0x3e` (`outer_def_flat`), `0x3f` (`inner_def_flat`), `0x42` (`cast_speed`), `0x72..=0x7b` (`element_attack[i]` on even tags, `element_defend[i]` on odd tags), `0x82` (`crit_rate`), `0x83` (`crit_dmg_bonus`), `0x84` (`crit_def`), `0x85` (`crit_dmg_red`), `0x86` (`dodge_bonus`), `0x87` (`accuracy_bonus`), `0x89` (`armor_pierce`), `0x8a` (`dmg_negation`).

Run: `cargo test -p jx2-world --lib --test stat_equip_sync_tests --test vital_and_pk_sync_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-world/src/{attr_tables.rs, world.rs}` & `crates/jx2-app/src/game_session.rs`, load `gblvar_cfg.ini` / `uplevel.txt` and expose getters
1. Create `crates/jx2-world/src/attr_tables.rs`:
   - `GlobalCombatFormulaConfig::from_vfs(vfs)` loading `\settings\datacfg\gblvar_cfg.ini` (`[GlovalVariable]`, falling back to verified legacy defaults if absent) + `calc_player_dodge(...) -> i32` and `calc_player_accuracy(...) -> i32` using exact `f32` accumulation + truncation (`as i32`) matching `z_unpacked.exe 0x516260` / `0x5165e0`.
   - `LevelExpTable::from_vfs(vfs)` loading `\settings\uplevel.txt` (`col[3 + reborn*4] * 2_000_000_000i64 + col[2 + reborn*4]` for `level in 1..=99`).
2. Store both tables on `WorldState` (loaded in `WorldSimulation::new` / VFS init), expose `WorldState::local_combat_attributes() -> Option<LocalCombatAttributes>` (with computed `dodge`, `accuracy`, `walk_speed`, `run_speed`, all 14 combat stats, and 5-element arrays) and `WorldState::local_next_level_exp() -> Option<i64>`, and forward both through `GameSession`.
3. Add unit & pcap-replay tests in `crates/jx2-world/tests/stat_equip_sync_tests.rs` verifying `enter_world_frame*.bin` (`0x1f=100`, `0x2c=5/14`, `0x3c -> fatal_strike=1`, `0x3f -> inner_def_flat=1`, `unspent_stat_points == Some(0)`), synthetic `0x72..=0x7b` / `0x82..=0x8a`, `calc_player_dodge`/`calc_player_accuracy`, and `LevelExpTable`.

Run: `cargo test -p jx2-world --test stat_equip_sync_tests`; `cargo test -p jx2-app --test stat_allocation_session_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `LEGACY_STAT_WIRE_ORDER` permutation fix (owned by `TASK-22-30B`)
- F3 UI widget rendering in `crates/jx2-ui/src/item_screen.rs` (owned by `TASK-22-30C`)

## Done when
- [ ] All F3 `S2C 0x34` tags (`0x1f`, `0x2c`, `0x3b..0x3f`, `0x42`, `0x72..0x7b`, `0x82..0x87`, `0x89`, `0x8a`, EXP `0x0a/0x0e/0x0f`) are decoded into `WorldEntity`
- [ ] `unspent_stat_points` defaults to `Some(0)` once `S2C 0x23` arrives; `GlobalCombatFormulaConfig` computes `Né tránh` & `Chính xác`; `LevelExpTable` computes `next_level_exp`
- [ ] Scoped tests pass: `cargo test -p jx2-world --lib --test stat_equip_sync_tests --test vital_and_pk_sync_tests`; `cargo test -p jx2-app --lib --test stat_allocation_session_tests`
- [ ] Scoped lint & format clean: `cargo clippy -p jx2-world -p jx2-app --lib --test stat_equip_sync_tests --test stat_allocation_session_tests -- -D warnings`; `cargo fmt -p jx2-world -p jx2-app -- --check`
- [ ] No field/state is written but never read

## Log (one line per work session, maximum 5)
