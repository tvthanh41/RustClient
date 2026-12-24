# TASK-22-54B: Fix `Effect3eFile` `+0x44` `.SPR` parsing across all 6 emitter types, resolve `\image\effect\sfx\` & comma-delimited SFX paths, and remove synthetic cyan `BladeTrail`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, skill/missile placeholder square & cyan blade-trail remediation)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** TASK-22-54A (must be Completed)
- **Evidence:** [docs/evidence/skill-animation-and-3e-sfx-rendering.md](../../evidence/skill-animation-and-3e-sfx-rendering.md) — §2, §3, §4, §5

## Goal
Parse `.3e` `+0x44` `.SPR` paths on all 6 emitter types (plus common fields and type-6 `.Mesh`/`.Ani`), resolve relative comma-delimited `missle_res.txt` `.3e` paths under `\image\effect\sfx\`, and remove the hardcoded synthetic cyan `BladeTrail` placeholder.

## STOP — report back, do not improvise, if:
- Any real `.3e` file in `image.pak` / `update_c.pak` / `shiina.pak` fails `Effect3eFile::parse` after reading `+0x44` for types `1..=6`.
- Existing `world_gpu_composite_tests` rely on `inputs.local_attacking` emitting a hardcoded cyan `BladeTrail` without `skill_res.txt` `Blade` metadata (update or migrate that test assertion explicitly if present).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `crates/jx2-render/src/fx.rs` `Effect3eFile::parse` currently checks `if emitter_type == 6` before reading `+0x44`.

## Steps
### Step 1 — `crates/jx2-render/src/fx.rs`, symbols `EffectEmitterDef`, `Effect3eFile::parse`
- Extend `EffectEmitterDef` with `base_offset: [f32; 3]` (`+0x24`), `base_size: [f32; 2]` (`+0x30`), `flags: u32` (`+0x84`), `mesh_path: Option<String>` (`+0x90`, type `6`), and `ani_path: Option<String>` (`+0x130`, type `6`).
- Update `Effect3eFile::parse` so **all emitter types `1..=6`** read `spr_path` at `offset + 0x44` (bounded by `offset + def_size`, where `def_size` is `440` for `emitter_type == 6` and `144` for `1..=5`, matching `represent3.dll 0x10012570..0x10012dc8`), plus `mesh_path`/`ani_path` when `emitter_type == 6`.

### Step 2 — `crates/jx2-screens/src/world_renderer.rs`, symbols `resolve_sfx_virtual_path` *(new)*, `resolve_missile_texture`, `WorldGpuRenderer::render_world`
- Add `pub fn resolve_sfx_virtual_path(raw: &[u8], crit_variant: bool) -> Option<Vec<u8>>`: trim ASCII whitespace, split on `b','`, select token `1` if `crit_variant` and non-empty else token `0`, and prepend `b"\\image\\effect\\sfx\\"` unless rooted with `\\` or `/` (`z_unpacked.exe 0x0045d021..0x0045d3b5`).
- Route `resolve_missile_texture` through `resolve_sfx_virtual_path` before extension check and `read_raw_vfs_bytes`.
- Remove the hardcoded synthetic cyan spinning `BladeTrail` generation (`if inputs.local_attacking { ... }` in `WorldGpuRenderer::render_world`, lines ~274–286); pass `&[]` for `trail_verts` until real `.blade` rendering is implemented (`U-SFX-3`).

### Step 3 — `crates/jx2-render/tests/fx_tests.rs` & `crates/jx2-screens/tests/skill_vfx_gpu_tests.rs` *(new per rule 2.7; `world_gpu_composite_tests.rs` > 1,500 lines)*
- In `fx_tests.rs`: test `+0x44` `spr_path` decoding for emitter types `1, 2, 3, 4, 5, 6`, type-6 `.Mesh`/`.Ani` fields, and parsing real PAK `.3e` files without type-6 emitters.
- In `skill_vfx_gpu_tests.rs`: test `resolve_sfx_virtual_path` (relative + comma-delimited `normal,crit`), headless rendering of real `missle_res.txt` `.3e` entries producing textured non-fallback pixels, and `local_attacking` producing zero synthetic cyan `BladeTrail` ribbon.

Run: `cargo test -p jx2-render --test fx_tests && cargo test -p jx2-screens --test skill_vfx_gpu_tests --test world_gpu_composite_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-world/src/world.rs` and multi-emitter `.3e` animation playback (owned by `TASK-22-54C`).

## Done when
- [x] `Effect3eFile::parse` extracts `spr_path` at `+0x44` across all emitter types `1..=6` and type-6 `.Mesh`/`.Ani`.
- [x] Relative and comma-delimited `missle_res.txt` `.3e` entries resolve under `\image\effect\sfx\` to real `.SPR` textures instead of fallback colored squares.
- [x] Synthetic cyan `BladeTrail` placeholder is removed from `WorldGpuRenderer::render_world`.
- [x] Scoped tests pass: `cargo test -p jx2-render --lib --test fx_tests` and `cargo test -p jx2-screens --lib --test skill_vfx_gpu_tests --test world_gpu_composite_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render -p jx2-screens --lib --test fx_tests --test skill_vfx_gpu_tests --test world_gpu_composite_tests -- -D warnings` and `cargo fmt -p jx2-render -p jx2-screens -- --check`.
- [x] Sweep: `rg "blade_trail\.push_sample" crates/` returns 0 synthetic spinning-circle calls.

## Log (one line per work session, maximum 5)
- 2026-12-10: Completed `Effect3eFile` `+0x44`/common/type-6 fields, `resolve_sfx_virtual_path` & `WorldGpuRenderer` `BladeTrail` removal, and `fx_tests` + `skill_vfx_gpu_tests`; `jx2-render` 69+6 ok, `jx2-screens` 39+4+8 ok, clippy/fmt clean.
