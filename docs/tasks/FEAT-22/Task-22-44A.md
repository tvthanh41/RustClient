# TASK-22-44A: Parse `WeaponLimit`, `HorseLimit`, `CastInLeftKey`, and weapon-default normal skills in `SkillTable`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Issues #5 & #6: missing `skills.txt` L/R, horse, and weapon limit metadata)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** TASK-22-40B (must be Completed)
- **Evidence:** [docs/evidence/mount-sync-skillbar-and-cast-gates.md](../../evidence/mount-sync-skillbar-and-cast-gates.md) — §2, §3 & Addendum (2026-12-09) §2

## Goal
Extend `SkillCombatRow` and `SkillTable` in `crates/jx2-combat/src/data/skill_def.rs` to parse `WeaponLimit`, `HorseLimit`, `CastInCity`, and `CastInLeftKey` from `skills.txt`, and expose Left/Right selectable queries plus `default_normal_skill_for_weapon`.

## STOP — report back, do not improvise, if:
- Real PAK `\settings\skill\skills.txt` column names differ from `"WeaponLimit"`, `"HorseLimit"`, `"CastInCity"`, `"CastInLeftKey"`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "struct SkillCombatRow" -- crates/` confirms `SkillCombatRow` has `Default` and is constructed cleanly across tests.

## Steps
### Step 1 — `crates/jx2-combat/src/data/skill_def.rs`, symbols `SkillCombatRow`, `HeaderColumns`, `SkillTable`
1. Add fields to `SkillCombatRow` (keeping `#[derive(Default)]`; `Default` gives `weapon_limit = 0` or store `Option<i32>` / explicit `Default` impl where `weapon_limit = -1`!):
   - Implement `Default` manually for `SkillCombatRow` with `weapon_limit: -1`, `horse_limit: 0`, `cast_in_city: true`, `cast_in_left_key: false` (and `..Default::default()` semantics for existing fields) so synthetic tests using `SkillCombatRow::default()` allow all weapons/foot/city casts without breaking!
   - Parse `"WeaponLimit"` (`i32`, fallback `-1`), `"HorseLimit"` (`u8`, fallback `0`), `"CastInCity"` (col `[17]`, `bool`: `val != 0`, fallback `true`), `"CastInLeftKey"` (`bool`: `val != 0`, fallback `false`) in `HeaderColumns::from_header_line` and `SkillTable::from_vfs`.
2. Build `default_normal_skills: [Option<u16>; 16]` while ingesting rows in `SkillTable`:
   - For each row with `def.skill_type == -1`, check `weapon_limit`: for `dt in 0..16u32`, if `weapon_limit == (1i32 << dt)`, set `default_normal_skills[dt as usize].get_or_insert(def.id)` (index `15` corresponds to `0x8000` unarmed -> `ID 1`, index `0` corresponds to `1` gloves -> `ID 2`, matching `0x005058b0` / `0x00503e22` / `0x005041df`).
3. Add public methods on `SkillTable`:
   - `pub fn is_left_selectable(&self, skill_id: u16) -> bool`: `Type % 100 ∉ {0, 3, 6, 25}` (and `Type != -1`, since normal attack is added separately from slot 0) AND `cast_in_left_key == true` (`0x0051a510`).
   - `pub fn is_right_selectable(&self, skill_id: u16) -> bool`: `Type % 100 ∉ {-1, 0, 3, 6, 25}` (`0x0051a270`).
   - `pub fn cast_in_city(&self, skill_id: u16) -> bool`: returns `combat_row.cast_in_city` (default `true`).
   - `pub fn default_normal_skill_for_weapon(&self, weapon_detail_type: Option<u16>) -> u16`: maps `None` to slot `15` (`unarmed`), `Some(dt)` to slot `dt as usize` (when `< 16`), returning stored ID or falling back to `1`.

### Step 2 — `crates/jx2-combat/tests/skill_level_parser_tests.rs` (469 lines) & `crates/jx2-world/tests/combat_skill_catalog_tests.rs`
Add unit tests (and real-PAK assertions if real PAK fixture exists in `jx2-world`/`jx2-combat`) verifying:
- `ID 1`: `WeaponLimit == 32768`, `HorseLimit == 1`, `CastInCity == false`, `CastInLeftKey == true`, `default_normal_skill_for_weapon(None) == 1`.
- `ID 2`: `WeaponLimit == 1`, `HorseLimit == 1`, `CastInCity == false`, `CastInLeftKey == true`, `default_normal_skill_for_weapon(Some(0)) == 2`.
- Cái Bang Quyền `ID 107`: `is_left_selectable == true`, `is_right_selectable == true`, `HorseLimit == 1`, `WeaponLimit == 1`, `CastInCity == false`; `ID 105`: `CastInCity == true`.
- `ID 105`, `113`: `is_left_selectable == false`, `is_right_selectable == true`.
- `ID 103` (`Type=3` passive): both `is_left_selectable` and `is_right_selectable` are `false`.

Run: `cargo test -p jx2-combat --lib --test skill_level_parser_tests && cargo test -p jx2-world --test combat_skill_catalog_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-combat/src/validator.rs` (owned by TASK-22-44B).

## Done when
- [x] `SkillCombatRow` parses `WeaponLimit` (default `-1`), `HorseLimit` (default `0`), `CastInCity` (default `true`), and `CastInLeftKey` (default `false`).
- [x] `SkillTable` exposes `is_left_selectable`, `is_right_selectable`, and `default_normal_skill_for_weapon`.
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib --test skill_level_parser_tests` and `cargo test -p jx2-world --test combat_skill_catalog_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat -p jx2-world --lib --test skill_level_parser_tests --test combat_skill_catalog_tests -- -D warnings` and `cargo fmt -p jx2-combat -p jx2-world -- --check`.
- [x] Downstream compile check clean: `cargo check -p jx2-app -p jx2-screens`.

## Log
- 2026-12-09: Completed via auto-task-runner (Executor: gemini-4-hydrogen-medium | Reviewer: gemini-4-neon-high); scoped tests, real settings.pak assertions, clippy, fmt, and downstream checks passed.
