# TASK-22-56A: Evaluate `CalcMagicAttrib` damage/probability factors and format `SubSkillOwnerID` proc rate in `jx2-combat`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** TASK-22-55C
- **Evidence:** [docs/evidence/f5-skill-tree-tooltip-and-level-picker.md](../../evidence/f5-skill-tree-tooltip-and-level-picker.md) — Addendum (2026-12-10) §1–§3

## Goal
Fix `resolve_magic_slot` so tooltip expressions evaluate `damage_factor_{a..f,x,y,z,m}` and `probability_factor_{a,c,d,x}` using `DamageType` and player stats, and fix `append_sub_skill` to display legacy sub-skill proc rates (`SubSkillOwnerID` + `fatal_strike`), `"* "` vs `"Chiêu 1: "`, and `sub_prob <= 0` hiding.

## STOP — report back, do not improvise, if:
- `z_unpacked.exe` SHA-256 differs from `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` or a symbol anchor below is missing.
- Any downstream crate besides `jx2-combat`, `jx2-app`, and `jx2-screens` fails `cargo check` after adding `SkillTooltipPlayerContext` or the new fields on `SkillCombatRow`/`SkillResourceEntry` (all fields keep `Default`).

## Pre-flight
1. `git status` clean; on branch `feat/FEAT-22-live-client-playability-remediation`.
2. Verify `crates/jx2-combat/src/data/skill_def.rs` contains `SkillCombatRow` and `SkillResourceEntry`.

## Steps
### Step 1 — `crates/jx2-combat/src/data/skill_def.rs`, `SkillCombatRow`, `HeaderColumns`, `SkillResourceEntry`, `parse_skill_res`
Add `pub damage_type: i32` (`DamageType`, default `0`) and `pub valid_object: u32` (`ValidObject`, default `0`) to `SkillCombatRow` (and `HeaderColumns` + `parse_raw_bytes`), and `pub sub_skill_owner_id: u16` (`SubSkillOwnerID`, default `0`) to `SkillResourceEntry` (and `parse_skill_res`):
```rust
/// Col 12 (`DamageType`): 0=Outer, 1=Inner, 2=Fixed (`0x004a9f10`).
pub damage_type: i32,
/// Col 40 (`ValidObject`): target bitmask (`0x00465bfe`).
pub valid_object: u32,
// ...
/// Col 43 (`SubSkillOwnerID`): owner skill ID for sub-skill proc attributes (`0x004635cc`).
pub sub_skill_owner_id: u16,
```
Run: `cargo test -p jx2-combat --lib`
Expect: lib unit tests pass with 0 failures.

### Step 2 — `crates/jx2-combat/src/data/skill_tooltip.rs`, `SkillTooltipPlayerContext`, `format_skill_tooltip_with_context`, `resolve_magic_slot`, `append_sub_skill`, `resolve_row_fallback_attr`
1. Define `SkillTooltipPlayerContext` (`#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]`) with `effective_stats: [i32; 5]` (`[Str, Dex, Eng, Vit, Ins]`), `outer_attack: (i32, i32)`, `inner_attack: (i32, i32)`, `weapon_outer_attack: (i32, i32)`, `weapon_inner_attack: (i32, i32)`, `fatal_strike: i32`. Re-export it from `crates/jx2-combat/src/data/mod.rs` and `crates/jx2-combat/src/lib.rs`.
2. Add `pub fn format_skill_tooltip_with_context(..., player: &SkillTooltipPlayerContext) -> Option<String>` and have `format_skill_tooltip(...)` delegate with `&SkillTooltipPlayerContext::default()`.
3. Update `resolve_magic_slot(suffix, entries, eval_level, target_row, player)` using **target** skill's `damage_type` (`0x004a9f10` + `0x004a0950`):
```rust
let (base_atk, weapon_atk) = match target_row.map_or(0, |r| r.damage_type) {
    0 => ((player.outer_attack.0 + player.outer_attack.1) / 2, (player.weapon_outer_attack.0 + player.weapon_outer_attack.1) / 2),
    1 => ((player.inner_attack.0 + player.inner_attack.1) / 2, (player.weapon_inner_attack.0 + player.weapon_inner_attack.1) / 2),
    _ => (0, 0),
};
if is_prob {
    let term = (base_atk * pa) / 100 + (i32::from(eval_level) * pc) / 100;
    return Some(((term * pd) / 100 + px).max(0));
}
// Exact `0x004a0978` permutation: a=Str[0], b=Vit[3], c=Dex[1], d=Eng[2], e=Ins[4].
let stat_sum = (s[0] * a) / 100 + (s[3] * b) / 100 + (s[1] * c) / 100 + (s[2] * d) / 100 + (s[4] * e) / 100;
let total = ((base_atk * x) / 100) as f64
    + (1.0 + (f64::from(eval_level) * f64::from(y)) / 100.0) * (stat_sum as f64)
    + ((weapon_atk * f) / 100) as f64
    + (z as f64);
let val = total as i32;
Some(if m > 0 { val.min(m) } else { val })
```
4. Add `"skill_valid_object" => i32::try_from(row.valid_object).unwrap_or(i32::MAX)` in `resolve_row_fallback_attr`.
5. Update `append_sub_skill` (`0x00463d96..0x0046418d`): look up `skill_sub_skill{1,2}_{probability,factor}` on `owner_id = if entry.sub_skill_owner_id > 0 { entry.sub_skill_owner_id } else { skill_id }`, compute `sub_prob = (prob as f64 + (player.fatal_strike as f64 / 100.0) * (factor as f64)) as i32`, skip block if `sub_prob <= 0`, prefix `"* "` when `sub_skill2_name.is_empty()` else `"Chiêu 1: "` (`"Chiêu 2: "` for slot 2), and format `\n\n<color=Gold>{prefix}<color={name_color}>{sub_name}<color=Blue0>\n{sub_desc}\n<color=White>Tỷ lệ xuất hiện <color=Blue0>{sub_prob}%`.

Run: `cargo test -p jx2-combat --lib`
Expect: all unit tests pass.

### Step 3 — `crates/jx2-combat/tests/skill_tooltip_tests.rs`
1. Update the two stale assertions in `skill_tooltip_tests.rs` (`~line 48` `"Chiêu 1:"` -> `"* "` for Sub1-only, and `~line 119` `probability_factor_d` -> `probability_factor_x` for `imme_0p`).
2. Add synthetic tests for `DamageType` 0/1/2, all 5 stat factors `a..e`, `f`, `y`, `m` cap, `probability_factor_{a,c,d,x}`, and `sub_prob <= 0` suppression + `"* "` vs `"Chiêu 1: "`.
3. Add real-PAK tests for ID `105` (`Thông Tý Quyền` lv5 with `outer_attack: (100, 120), fatal_strike: 50` -> `Lực tấn công cơ bản <color=Blue1>165`, `* <color=Gold>Tí Tảo Tứ Hải`, `Tỷ lệ xuất hiện <color=Blue0>47%`), ID `112` (`Túy Quyền` `[=damage_1p]%`), and ID `742` (`Huyễn Thần quyết` lv1/3/6 sub-skill gating).

Run: `cargo test -p jx2-combat --test skill_tooltip_tests --test skill_level_parser_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-app`, `crates/jx2-screens`, `U-TT-1` (`&ss_1`), `U-TT-2` (gas-rate bonus / practice), unlearned `level == 0` section layout, `SkillCombatRow.target_type`/`ankylose_time` (`TASK-22-57A`).

## Done when
- [x] `SkillTooltipPlayerContext` evaluates `damage_N`/`state_N`/`imme_N` and `-p` probabilities via `0x004a0950`/`0x004a9f10`, and `append_sub_skill` formats `SubSkillOwnerID` + `fatal_strike` proc rates via `0x00463d96`
- [x] Real-PAK test passes for Skill `105` lv5 (`Lực tấn công cơ bản <color=Blue1>165`, `Tỷ lệ xuất hiện <color=Blue0>47%`) and Skill `742` lv1/3/6 (caller: `format_skill_tooltip_with_context -> resolve_magic_slot, append_sub_skill`)
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib --test skill_tooltip_tests --test skill_level_parser_tests --test skill_res_visual_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat --lib --test skill_tooltip_tests --test skill_level_parser_tests --test skill_res_visual_tests -- -D warnings`, `cargo check -p jx2-app -p jx2-screens`, and `cargo fmt -p jx2-combat -- --check`
- [x] Sweep: `probability_factor_d` only appears in `resolve_magic_slot` formula (`pd`) and tests, never as the sole probability source
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-10: Completed `CalcMagicAttrib` damage/probability evaluation and `SubSkillOwnerID` proc-rate formatting (`jx2-combat` lib/tests/clippy/fmt + `jx2-app`/`jx2-screens` check green; `review-1-2` approved).
