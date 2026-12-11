# TASK-22-65A: Parse `skill_res.txt` audio columns, add `\sound\技能音效\` path/variant resolvers, load `人物动作声音表.txt`, and add looping spatial SFX in `jx2-audio`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** [TASK-22-62A](Task-22-62A.md) (must be Completed)
- **Evidence:** [docs/evidence/combat-skill-and-npc-action-sfx.md](../../evidence/combat-skill-and-npc-action-sfx.md) (§1–§4)

## Goal
Parse `skill_res.txt` audio columns 25–30, implement legacy `\sound\技能音效\` prefix and `,`/`+`/`-` (`%d.wav`) path resolution in `jx2-combat`, load `\settings\music\人物动作声音表.txt` (`0x5542078b`) in `jx2-audio`, and support looping spatial SFX (`play_sfx_at_raw_with`).

## STOP — report back, do not improvise, if:
- Real `skill_res.txt` or `人物动作声音表.txt` column headers in `shiina.pak` / `settings.pak` differ from the documented names.
- `AudioEngine::play_sfx_at_raw_with` signature breaks existing `jx2-audio` callers (keep `play_sfx_at_raw` delegating with `looping: false`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Read `crates/jx2-combat/src/data/skill_def.rs` `parse_skill_res` (`~line 910`) and `crates/jx2-audio/src/lib.rs` `play_sfx_at_raw` (`~line 497`).

## Steps
### Step 1 — `crates/jx2-combat/src/data/skill_def.rs` & `crates/jx2-combat/src/data/missile_def.rs`
1. Add `pub struct SkillSoundSlot { pub raw_path: Vec<u8>, pub waittime_ticks: i16 }` (`Default`). Add fields to `SkillResourceEntry`: `launcher_burst_sound: [SkillSoundSlot; 2]`, `target_sound: SkillSoundSlot`, `persist_sound: SkillSoundSlot`, parsed from cols 25–30 (`LauncherBurstSound_1`, `LauncherBurstSoundWaittime_1`, `LauncherBurstSound_2`, `LauncherBurstSoundWaittime_2`, `TargetSound`, `PersistSound`).
2. Add `pub fn resolve_combat_sound_path(raw_cell: &[u8], crit: bool, variant_seed: usize) -> Option<(Vec<u8>, bool)>`:
   - Splits on `,` (`crit` selects token 1 if present else token 0); trims ASCII whitespace.
   - Detects & strips trailing `+` (`looping = true`).
   - Detects & strips trailing `-` (`0x00467163`): parses count `N` from preceding byte(s) and replaces the trailing 6 bytes with `format!("{}.wav", variant_seed % N)`.
   - Prepends `b"\\sound\\\xbc\xbc\xc4\xdc\xd2\xf4\xd0\xa7\\"` (`\sound\技能音效\`) unless already rooted with `\` or `/`.

### Step 2 — NEW `crates/jx2-audio/src/npc_sound.rs` & `crates/jx2-audio/src/lib.rs`
1. In `crates/jx2-audio/src/npc_sound.rs`, add `NpcActionSoundTable`: parses `\settings\music\人物动作声音表.txt` (raw GBK bytes, skipping header row, storing `rows: Vec<[Vec<u8>; 15]>` for `LogicalAction` indices `0..=14`), `load_from_vfs(vfs)` (`hash 0x5542078b`), and `action_sound_raw(&self, row_idx: usize, action_idx: usize) -> Option<Vec<u8>>` prepending `b"\\Sound\\"` (`0x00886724`).
2. In `crates/jx2-audio/src/lib.rs`, add `pub fn play_sfx_at_raw_with(&mut self, raw_name: &[u8], x: f32, y: f32, looping: bool) -> Result<PlayOutcome, AudioError>` (returning handle or voice hash if needed, and keeping `play_sfx_at_raw` calling `play_sfx_at_raw_with(..., false)`). Export `NpcActionSoundTable`.

### Step 3 — `crates/jx2-combat/tests/skill_res_visual_tests.rs` & `crates/jx2-audio/tests/gbk_and_sound_list_tests.rs`
Test `skill_res.txt` cols 25–30 parsing, `resolve_combat_sound_path` (plain relative, `,` crit split, `+` loop flag, `-` `%d.wav` variant, `\sound\技能音效\` GBK bytes), `NpcActionSoundTable::parse` (`\Sound\` prefix), and `play_sfx_at_raw_with(..., true)` spatial looping.

Run: `cargo test -p jx2-combat --test skill_res_visual_tests` and `cargo test -p jx2-audio --test gbk_and_sound_list_tests --test spatial_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-world/**` and `crates/jx2-screens/**` (owned by `TASK-22-65B` / `TASK-22-65C`).

## Done when
- [x] `SkillResourceEntry` parses cols 25–30 and `resolve_combat_sound_path` resolves `\sound\技能音效\` + `,`/`+`/`-` (`crates/jx2-combat/src/data/skill_def.rs`).
- [x] `NpcActionSoundTable` loads `\settings\music\人物动作声音表.txt` and `AudioEngine::play_sfx_at_raw_with` supports spatial looping (`crates/jx2-audio/src/{npc_sound.rs, lib.rs}`).
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib --test skill_res_visual_tests --test missile_definition_tests` and `cargo test -p jx2-audio --lib --test gbk_and_sound_list_tests --test spatial_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat --lib --test skill_res_visual_tests --test missile_definition_tests -- -D warnings`, `cargo clippy -p jx2-audio --lib --test gbk_and_sound_list_tests --test spatial_tests -- -D warnings`, and `cargo fmt -p jx2-combat -p jx2-audio -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: 4 Neon — Parsed `skill_res.txt` cols 25–30 (`SkillSoundSlot`), added `resolve_combat_sound_path` (`\sound\技能音效\` + `,`/`+`/`-`), added `NpcActionSoundTable` (`0x5542078b`, `\Sound\` prefix) and `AudioEngine::play_sfx_at_raw_with`; tests 88 passed; clippy/fmt clean.
- 2026-12-11: 4 Neon — fix iteration 1: fixed `resolve_combat_sound_path` leading-slash handling to preserve only `\sound\`/`/sound/` roots, strip leading slashes, reject bare `/` or `\`, and prepend `COMBAT_SOUND_PREFIX_GBK` with unit + real-PAK tests; tests 88 passed
