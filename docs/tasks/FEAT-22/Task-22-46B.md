# TASK-22-46B: Parse `skill_res.txt` tooltip metadata and implement `format_skill_tooltip` (`0x004638d0` / `0x004642f0`)

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Issue #3 sub-issue #2: skill hover description missing)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3h — stop and re-plan before exceeding 4.5h
- **Depends on:** TASK-22-44A (must be Completed)
- **Evidence:** [docs/evidence/f5-skill-tree-tooltip-and-level-picker.md](../../evidence/f5-skill-tree-tooltip-and-level-picker.md) — §3 & Addendum (2026-12-09) §2 (`U-F5-2` resolved)

## Goal
Extend `SkillTable` to retain `skill_res.txt` tooltip fields (`Name`, `Type`, `EffectDesc`, `Desc`, `NameColor`, `SubSkill1/2Name/Desc`) and implement `format_skill_tooltip` matching `KSkillResManager::GetSkillDesc` (`0x004638d0`) and its `[=...]` / `{...}` evaluator (`0x004642f0`) with optional `Cấp kế tiếp` preview.

## STOP — report back, do not improvise, if:
- Real PAK `skill_res.txt` contains an expression operator outside `&`, `*`, `/`, `+`, `-`, `<`, `>`, `?` or an identifier missing from the 58-identifier census.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "SKILL_RES_WIN\|parse_skill_res" -- crates/jx2-combat/src/` locates `skill_res.txt` parsing in `crates/jx2-combat/src/data/skill_def.rs`.

## Steps
### Step 1 — `crates/jx2-combat/src/data/skill_def.rs`, symbols `SkillResourceEntry`, `SkillTable`
- Add `pub struct SkillResourceEntry` storing decoded UTF-8 strings from `skill_res.txt`: `name`, `skill_type_text`, `effect_desc`, `desc`, `name_color`, `sub_skill1_name`, `sub_skill1_desc`, `sub_skill2_name`, `sub_skill2_desc`.
- Parse columns `[1] Name`, `[2] Type`, `[3] EffectDesc`, `[37] Desc`, `[38] NameColor`, `[39..42] SubSkill1/2Name/Desc` alongside col `36` (`Icon`) during `SkillTable::from_vfs` (TCVN3 -> UTF-8 using existing project transcoder).
- Expose `pub fn resource_entry(&self, skill_id: u16) -> Option<&SkillResourceEntry>`.

### Step 2 — `crates/jx2-combat/src/data/skill_tooltip.rs` *(new)* & `crates/jx2-combat/src/data/mod.rs`, `crates/jx2-combat/src/lib.rs`
Implement `pub fn format_skill_tooltip(skills: &SkillTable, vfs: Option<&VirtualFileSystem>, skill_id: u16, level: u8, max_level: i32, show_next_level: bool) -> Option<String>`:
- Resolve `SkillLevelData` for `level` (and `level + 1` when `show_next_level && i32::from(level) < max_level`) using `resolve_level_from_script`.
- Build rich-text tooltip string matching `0x004638d0` (`f5-skill-tree-tooltip-and-level-picker.md` §3):
  1. `<color={NameColor}>{Name}\t{Type}`
  2. `\n\n<color=White>{Desc}` (when non-empty)
  3. Level header: if `level == 0` -> `\n\n<color=Red>Chưa lĩnh hội được`; if `level > 0` -> `\n\nLuyện đến: cấp {level}` + optional ` <color=Red>(Cao nhất)` when `i32::from(level) >= max_level`.
  4. Interpolate `EffectDesc` via `0x004642f0` (`f5-skill-tree-tooltip-and-level-picker.md` Addendum §2):
     - Split `{...}` optional blocks (depth 1): drop the whole block if any inner `[=...]` evaluates to `0` (`0.0`) or is missing.
     - Handle cross-skill prefix `[=OtherSkillID=expr]` (`665` hits in corpus) by resolving `OtherSkillID` at the same `level`.
     - Handle 16-bit unpack operators `<` (`(val >> 16) & 0xFFFF`, hi16 unsigned) and `>` (`(val as i16) as i32`, lo16 signed), then one integer RHS arithmetic (`* > / > + > -`, negative constants allowed, `f32` math).
     - Handle `?k1:text1,k2:text2,...` integer-keyed string lookup maps (`87` hits).
     - Resolve `damage_N` / `state_N` / `imme_N` (`0..9`), optional trailing `p` (probability `+0x40` as `%d`), optional `&ss_N` (graceful `0` fallback if state table absent), plus `skill_*`, `cost_*`, and `missle_*` attributes; format fractional results as `%.1f`, integers as `%d`.
     - *(Note: `0x00466480` unlearnable file `\ui\common\skill\技能学习条件说明.txt` is absent from all client PAKs -> graceful no-op.)*
  5. Append `Chiêu 1:` / `Chiêu 2:` (`SubSkill1/2Name/Desc`) when non-empty.
  6. When `show_next_level && level > 0 && i32::from(level) < max_level`, append `<color=Gray>\n\nCấp kế tiếp\n\n` + interpolated `EffectDesc(level + 1)` with `<color=White>` replaced by `<color=Gray>`.
- Re-export `SkillResourceEntry` and `format_skill_tooltip` from `jx2-combat`.

### Step 3 — `crates/jx2-combat/tests/skill_tooltip_tests.rs` *(new)*
Add unit tests + real-PAK `skill_res.txt` tests on IDs `20` (`Khinh công`), `26`, `103` (`Cái Bang nhập môn`), `104`, `107` (`Bá Vương Quyền`), and `2328`:
- Unlearned (`level == 0`) includes `Chưa lĩnh hội được` and omits `Cấp kế tiếp`.
- Learned (`level = 1 < max_level`) includes `Luyện đến: cấp 1`, interpolated numeric stats (no raw `[=...]` or `{...}` braces left behind), and `<color=Gray>` `Cấp kế tiếp` preview; add synthetic tests covering `[=OtherSkillID=expr]`, `<` / `>` 16-bit unpack, `?k:v,k:v` map lookup, `imme_N`, trailing `p`, and `%.1f` float formatting.
- Max level includes `(Cao nhất)` and omits `Cấp kế tiếp`.

Run: `cargo test -p jx2-combat --lib --test skill_tooltip_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/` UI hover/render wiring (owned by TASK-22-46C).

## Done when
- [x] `SkillTable` stores `SkillResourceEntry` fields decoded from `skill_res.txt`.
- [x] `format_skill_tooltip` produces rich-text tooltips with `[=expr]` / `{...}` evaluation, unlearned/max-level headers, and `Cấp kế tiếp` preview.
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib --test skill_tooltip_tests --test skill_level_parser_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat --lib --test skill_tooltip_tests --test skill_level_parser_tests -- -D warnings` and `cargo fmt -p jx2-combat -- --check`.
- [x] Downstream compile check clean: `cargo check -p jx2-world -p jx2-app -p jx2-screens`.

## Log
- 2026-12-10: Completed and approved (Executor: `gemini-4-hydrogen-medium` / Fix: `gemini-4-hydrogen-high` | Reviewer: `gemini-4-neon-high`).
