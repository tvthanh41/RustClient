# TASK-22-54A: Parse `skill_res.txt` animation/SFX/blade columns and wire caster skill `.ani` clip playback

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, skill animation placeholder remediation)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3h — stop and re-plan before exceeding 4.5h
- **Depends on:** TASK-22-52B (must be Completed)
- **Evidence:** [docs/evidence/skill-animation-and-3e-sfx-rendering.md](../../evidence/skill-animation-and-3e-sfx-rendering.md) — §1, §4, §5

## Goal
Parse `skill_res.txt` animation, SFX, and blade columns into `SkillResourceEntry`, implement `KSkillRes::GetAniName` / `UpdateAction` clip selection (`*`, `0N`, `|`, `,`, `:`), and wire active-cast clip overrides into player paperdoll visuals with safe fallback.

## STOP — report back, do not improvise, if:
- `PlayerVisualRequest` or `VisualRequestKey::Player` is constructed in public tests outside `crates/jx2-world/` that would break without defaultable fields (provide `..` / `Default` or update in-crate callers cleanly).
- A missing skill `.ani` deletes/blacklists the player entity instead of falling back to weapon `Attack1` / `空手攻击00` / `普通站立`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `TASK-22-52B` is Completed so non-looping skill casts and `Attack -> Cast` transitions respect `LogicalAction::is_looping()`.

## Steps
### Step 1 — `crates/jx2-combat/src/data/skill_def.rs`, symbols `SkillResourceEntry`, `SkillSfxSlot`, `parse_skill_res`, `resolve_skill_ani_name` *(new)*
- Extend `SkillResourceEntry` with: `ani_play_speed: i32` (default `100`), `ani_burst_on_horse: String`, `ani_end_on_horse: String`, `ani_burst_not_on_horse: String`, `ani_end_not_on_horse: String`, `launcher_burst_sfx: [SkillSfxSlot; 2]`, `launcher_end_sfx: SkillSfxSlot`, `target_sfx: SkillSfxSlot`, `persist_sfx: [SkillSfxSlot; 2]` (carrying `raw_path: Vec<u8>`, `pos: u8`, `waittime_ticks: u16`), and `blade` / `blade_ani` / `blade_mtl` / `blur_num` / `blur_interval`.
- Update `parse_skill_res` to bind columns by header name (`AniPlaySpeed`, `AniBurstSkill*`, `AniEndSkill*`, `LauncherBurstSFX*`, `LauncherEndSFX*`, `TargetSFX*`, `PersistSFX*`, `Blade*`, `Blur*`).
- Implement `resolve_skill_ani_name(entry: &SkillResourceEntry, mounted: bool, is_end_stage: bool, weapon_variant: usize, is_crit: bool, is_self_target: bool, style: i32, combo_index: usize, variant_seed: usize) -> Option<String>` matching `0x00463760` + `0x004a1aaa..0x004a1f77`.

### Step 2 — `crates/jx2-render/src/npcres.rs`, symbol `NpcResRegistry::resolve_player_paperdoll_with_clip_override` *(new)*
Add `resolve_player_paperdoll_with_clip_override(..., clip_override: Option<&str>)` (delegated to by `resolve_player_paperdoll_by_ids` with `None`), resolving `<base_dir><action_dir>\<clip_override>.ani` and falling back cleanly to the standard weapon `Attack1` / `空手攻击00` / `普通站立` (or `骑马空手站立` when mounted) if the skill `.ani` is absent for that body type (`0x005f4290`, `0x004fb645`).

### Step 3 — `crates/jx2-world/src/player_visual.rs` & `crates/jx2-world/src/render_bridge.rs`
- Add `cast_seq: u32` (monotonic per-entity counter incremented on each cast start) on `ActiveCastState` (`crates/jx2-world/src/fsm.rs` / `world.rs`).
- Extend `PlayerVisualRequest` with `skill_clip: Option<String>` and `speed_percent_override: Option<u32>`; pass `skill_clip.as_deref()` to `resolve_player_paperdoll_with_clip_override` and multiply speed by `(ani_play_speed / 100.0)` when provided.
- In `VisualRequestKey::Player` (`render_bridge.rs`), track `(skill_id, stage, cast_seq)` (so `Attack -> Cast` switches `AniBurst* -> AniEnd*` and consecutive casts of the same skill reset `elapsed_ms = 0.0`). Resolve the active skill clip from `world.skills` (`SkillTable::resource_entry(skill_id)`).

### Step 4 — `crates/jx2-combat/tests/skill_res_visual_tests.rs` *(new)* & `crates/jx2-world/tests/world_player_visual_tests.rs`
Test `skill_res.txt` parsing of animation/SFX/blade columns, `resolve_skill_ani_name` (`*`, `0N`, `|`, `,`, `:`), and real-PAK player casts (Skill 20 `轻功`, Skill 26 `金钟罩`, Skill 44 `如来神掌`, Skill 1 `空手`) resolving their distinct `.ani` clips without deleting/blacklisting the caster on missing body-type clips.

Run: `cargo test -p jx2-combat --test skill_res_visual_tests && cargo test -p jx2-world --test world_player_visual_tests --test render_bridge_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-render/src/fx.rs` and `crates/jx2-screens/src/world_renderer.rs` (owned by `TASK-22-54B` / `TASK-22-54C`).

## Done when
- [x] `SkillResourceEntry` parses all animation, SFX, and blade columns from `skill_res.txt`.
- [x] Casting a skill resolves and plays the skill's `AniBurst*`/`AniEnd*` `.ani` clip and `AniPlaySpeed`, resetting on consecutive casts and safely falling back if absent.
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib --test skill_res_visual_tests --test skill_tooltip_tests`, `cargo test -p jx2-render --lib --test npcres_tests`, and `cargo test -p jx2-world --lib --test world_player_visual_tests --test combat_cast_fsm_tests --test render_bridge_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat -p jx2-render -p jx2-world --lib --test skill_res_visual_tests --test npcres_tests --test world_player_visual_tests --test render_bridge_tests -- -D warnings` and `cargo fmt -p jx2-combat -p jx2-render -p jx2-world -- --check`.
- [x] No unread field/state added (all SFX slots consumed in `TASK-22-54C`, or marked `TODO(TASK-22-54C)` if temporary).

## Log (one line per work session, maximum 5)
- 2026-12-10: Extended `SkillResourceEntry`/`parse_skill_res`, added `resolve_skill_ani_name` + `resolve_player_paperdoll_with_clip_override`, wired `cast_seq` & active skill `.ani` playback into `PlayerVisualRequest`/`render_bridge.rs`; scoped tests/clippy/fmt clean and Neon review approved.
