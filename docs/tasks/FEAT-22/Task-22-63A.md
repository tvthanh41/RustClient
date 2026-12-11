# TASK-22-63A: Resolve `SFXPos 0..=6` bone sockets (`S_HL`/`S_HR`), dual-hand duplication, orbit, facing `dir`, and reconciler offset in `WorldRenderBridge`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** [TASK-22-62B](Task-22-62B.md) (must be Completed)
- **Evidence:** [docs/evidence/skill-animation-and-3e-sfx-rendering.md](../../evidence/skill-animation-and-3e-sfx-rendering.md) — Addendum (2026-12-11) `U-SFX-1`

## Goal
Replace `sfx_pos_height_tier` with legacy `SFXPos 0..=6` placement: attach `pos == 3` to `"S_HL"`, `pos == 4` to `"S_HR"`, duplicate `pos == 6` (Thông Tý Quyền) onto both `"S_HL"` and `"S_HR"` sockets, compute `pos == 2` overhead / `pos == 5` orbit / `pos == 0` under-entity flag, and pass entity `dir` + `reconciler.offset` into `SkillEffectRenderDescriptor`.

## STOP — report back, do not improvise, if:
- A test target in `jx2-world` constructs `SkillEffectRenderDescriptor` with struct literal syntax outside `render_bridge.rs` and `persist_sfx_tests.rs` (check `rg SkillEffectRenderDescriptor crates/` before editing).
- `PaperdollCharacter::body` socket world matrices are not yet updated when `collect_skill_effects` runs inside `collect_scene_inner`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Verify `rg -n "SkillEffectRenderDescriptor" crates/` call sites.

## Steps
### Step 1 — `crates/jx2-world/src/render_bridge.rs`, symbol `SkillEffectRenderDescriptor`
Add fields to `SkillEffectRenderDescriptor`:
- `pub socket_world_transform: Option<[[f32; 4]; 4]>`
- `pub dir: u8`
- `pub render_below_entity: bool`
Remove `sfx_pos_height_tier` (`TODO(U-SFX-1)`).

### Step 2 — `crates/jx2-world/src/render_bridge.rs`, symbols `collect_scene_inner` and `collect_skill_effects`
1. During `collect_scene_inner`, after posing each active entity's `EntityVisualInstance` and applying `apply_player_world_transform` / `apply_normal_npc_world_transform`, capture per-`dw_id` `(socket_hl: Option<[[f32; 4]; 4]>, socket_hr: Option<[[f32; 4]; 4]>, stature_height: i32, dir: u8, visual_mps: (i32, i32))` where `visual_mps` applies `reconciler.offset(entity.dw_id)` and `socket_hl`/`socket_hr` read `get_socket_world_matrix("S_HL")` / `get_socket_world_matrix("S_HR")` (with lowercase `s_hand_l`/`s_hand_r` fallback).
2. In `collect_skill_effects`, resolve `pos_slot` (`0..=6`) per `0x00550140..0x0055117f`:
   - `0`: `height = 0`, `render_below_entity = true`, `socket_world_transform = None`.
   - `1`: `height = 0`, `render_below_entity = false`.
   - `2`: `height = stature_height + 5`, `render_below_entity = false`.
   - `3`: `socket_world_transform = socket_hl` (fallback `height = stature_height / 2` if socket absent).
   - `4`: `socket_world_transform = socket_hr` (fallback `height = stature_height / 2` if socket absent).
   - `5`: orbit `(x + cos(angle) * r, y + sin(angle) * r)` at `height = stature_height / 2` using elapsed time (`0x00550f03..0x005510de`).
   - `6`: emit **TWO** descriptors — one with `socket_world_transform = socket_hl` and one with `socket_world_transform = socket_hr` (both `height = 0`, `render_below_entity = false`).

### Step 3 — `crates/jx2-world/tests/persist_sfx_tests.rs`
Update/add tests verifying:
- `Thông Tý Quyền` (`skill_id = 105`, `PersistSFXPos_1 = 6`) emits **two** `SkillEffectRenderDescriptor` items bound to `S_HL` and `S_HR` socket matrices (or dual-hand fallback), never a single `height = 96` descriptor.
- `SFXPos` `0, 1, 2, 3, 4, 5` map to `render_below_entity`, feet `0`, overhead `stature + 5`, `S_HL`, `S_HR`, and circular orbit respectively, and `world_mps` tracks `reconciler.offset`.

Run: `cargo test -p jx2-world --test persist_sfx_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/world_renderer.rs` (owned by `TASK-22-63B`).

## Done when
- [x] `sfx_pos_height_tier` is deleted and `SkillEffectRenderDescriptor` carries `socket_world_transform`, `dir`, and `render_below_entity` (`crates/jx2-world/src/render_bridge.rs`).
- [x] `SFXPos == 6` emits 2 descriptors on `S_HL` and `S_HR`, and `SFXPos 0..=5` match `0x00550be0..0x0055117f` (`collect_skill_effects`).
- [x] `persist_sfx_tests` passes (production caller: `WorldRenderBridge::collect_scene -> collect_skill_effects`).
- [x] Scoped tests pass: `cargo test -p jx2-world --lib --test persist_sfx_tests --test render_bridge_tests` and `cargo check -p jx2-screens`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-world --lib --test persist_sfx_tests --test render_bridge_tests -- -D warnings` and `cargo fmt -p jx2-world -- --check`
- [x] Sweep: `sfx_pos_height_tier` in `crates/` returns 0 hits.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: 4 Neon — Replaced `sfx_pos_height_tier` with `SFXPos 0..=6` socket/orbit/overhead/under-entity placement, `dir`, and reconciler offset in `WorldRenderBridge`; tests 24 passed (11 lib, 4 persist_sfx, 9 render_bridge); `jx2-screens` check + clippy/fmt clean.
- 2026-12-11: 4 Neon — fix iteration 1: initialized new `SkillEffectRenderDescriptor` fields in `jx2-screens` VFX tests and verified `missile_presentation_tests` + `jx2-screens` VFX targets; tests 44 passed (30 jx2-world, 14 jx2-screens).
