# TASK-22-32B: Stop reading `.mtl` flag `0x0004` as alpha blend; pick subset texture and material by legacy rules

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Remediation — issue #1 semi-transparent legs, grey neck, flat grey subsets)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** TASK-22-32A (must be Completed; `crates/jx2-render/tests/model_tests.rs` / `mesh_tests.rs` are not touched here, but `entity_pipeline.rs` consumes its pose)
- **Evidence:** [docs/evidence/3d-skinning-material-and-player-equip-sync.md](../../evidence/3d-skinning-material-and-player-equip-sync.md) — §3 (rows 1–5)

## Goal
Standard player subsets draw opaque with depth write ON (only a `*MAP_OPACITY` stage cuts out), each subset picks its color texture by the legacy stage order from one shared helper, and subsets index materials by `MeshSubset::material_id`. This removes semi-transparent legs and flat-grey subsets.

## STOP — report back, do not improvise, if:
- A snippet below does not match the code at its anchor symbol.
- `git grep -n "is_alpha_blend\|ALPHA_BLEND" -- crates` shows a user outside the files listed in Steps 1, 2, 6.
- `U-1` (below) turns out to matter: a player `.mtl` subset sets `0x0001_0000` or `0x0008` and renders wrong — report, do not change those bits here.

## Unknowns
- **U-1** Bits `0x0001_0000` (`ADDITIVE_BLEND`) and `0x0008` (`ALPHA_TEST`) are not evidenced: the legacy loader never reads `flags` (evidence §3 row 1). Both mappings stay unchanged; not owned by FEAT-22 playtest scope.
- **U-2** `cull_mode` of `skinned_opaque` (`build_skinned_pipeline`, currently `None`) vs legacy `CULLMODE=CCW` (evidence §3 row 2): winding after the Rust view transform is unverified, so it stays `None`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "fn has_opacity_stage" -- crates/jx2-render/src/material.rs` returns 1 hit (already present; do not re-add).
3. `git grep -n "select_subset_texture_path" -- crates` returns 0 hits (the evidence name no longer exists; the two real sites are `RolePreviewRenderer::upload_subset_texture` and `resolve_subset_textures_from_mtl`).

## Steps
### Step 1 — `crates/jx2-render/src/material.rs`, symbols `MaterialSubsetFlags`, `MaterialSubset`
Delete `MaterialSubsetFlags::ALPHA_BLEND`, `MaterialSubsetFlags::is_alpha_blend` and `MaterialSubset::is_alpha_blend`. Keep `TWO_SIDED`, `LIGHTING`, `ALPHA_TEST`, `ADDITIVE_BLEND` and the raw `pub flags: MaterialSubsetFlags(pub u32)` field. Add to `impl MaterialSubset` (next to `has_opacity_stage`):

```rust
    /// Stage bound as the subset's color map: empty/`*MAP_DIFFUSE`, else `*MAP_OPACITY`, else the first named stage.
    ///
    /// Legacy loads stage 0 regardless of `map_type` (represent3.dll `0x1000fa7c..0x1000fb5b`).
    #[must_use]
    pub fn primary_texture_stage(&self) -> Option<&MaterialTextureStage> {
        let named = || self.stages.iter().filter(|s| !s.texture_filename.is_empty());
        named()
            .find(|s| {
                s.map_type.is_empty() || s.map_type.to_ascii_uppercase().ends_with("MAP_DIFFUSE")
            })
            .or_else(|| named().find(|s| s.map_type.to_ascii_uppercase().ends_with("MAP_OPACITY")))
            .or_else(|| named().next())
    }
```
Run: `cargo check -p jx2-render`
Expect: fails only in `entity_pipeline.rs` (`ALPHA_BLEND`), fixed in Step 2.

### Step 2 — `crates/jx2-render/src/entity_pipeline.rs`, symbol `resolve_subset_blend_mode`
Replace the function (and drop the `ALPHA_BLEND` branch); `skinned_opaque` / `skinned_alpha_test` already build with depth write ON, so pipelines stay unchanged:

```rust
/// Picks the draw blend mode for one subset; legacy default is `ZWRITE=1`, `ALPHABLEND=0` (represent3.dll `0x1000451f..0x10004606`).
#[must_use]
pub fn resolve_subset_blend_mode(subset: &MaterialSubset) -> BlendMode {
    if subset.flags.0 & MaterialSubsetFlags::ADDITIVE_BLEND != 0 {
        BlendMode::Additive
    } else if subset.flags.0 & MaterialSubsetFlags::ALPHA_TEST != 0 || subset.has_opacity_stage() {
        BlendMode::AlphaTest
    } else {
        BlendMode::Opaque
    }
}
```

### Step 3 — `crates/jx2-render/src/entity_pipeline.rs`, symbol `resolve_material_slot` (new, directly below `resolve_subset_blend_mode`) and `EntityRenderPipeline::build_subset_draws`
```rust
/// Material slot for one mesh subset: `material_id`, or the enumeration index when `material_id` is out of range.
#[must_use]
pub fn resolve_material_slot(material_id: u32, enumeration_index: usize, slot_count: usize) -> usize {
    let id = material_id as usize;
    if id < slot_count {
        id
    } else {
        enumeration_index
    }
}
```
In `build_subset_draws`, before `let ranges`, add `let slot_count = inputs.subset_texture_hashes.len().max(inputs.material.map_or(0, |m| m.subsets.len()));`. In the `filter_map` closure replace the last expression with `(count > 0).then_some((subset.index_start, count, resolve_material_slot(subset.material_id, mat_idx, slot_count)))`. Export `resolve_material_slot` in `lib.rs` (`pub use entity_pipeline::{ ... }`).

Run: `cargo check -p jx2-render`
Expect: compiles.

### Step 4 — `crates/jx2-screens/src/role_preview.rs`, symbol `RolePreviewRenderer::upload_subset_texture`
Replace the `let diffuse_stage = subset.stages.iter().find(..)?;` block (the one ending `.ends_with("MAP_DIFFUSE"))`) with `let diffuse_stage = subset.primary_texture_stage()?;`. Keep `opacity_stage` and the same-filename filter unchanged (an opacity-only subset resolves to a single path).

### Step 5 — `crates/jx2-world/src/visual_resources.rs`, symbol `resolve_subset_textures_from_mtl`
Replace the `let (diffuse_stage, diffuse_path) = subset.stages.iter().find_map(..)?;` block with:

```rust
            let diffuse_stage = subset.primary_texture_stage()?;
            let diffuse_path = resolve_first_existing_texture_path(vfs, mtl_path, diffuse_stage)?;
```
Update the fn doc to `None` when the subset has no named texture stage.

Run: `cargo check -p jx2-screens -p jx2-world --tests`
Expect: fails only in tests migrated by Step 6.

### Step 6 — tests (exact files)
1. `crates/jx2-render/tests/material_anim_tests.rs`: in `test_synthetic_material_parse_success` use `let flags_val = MaterialSubsetFlags::TWO_SIDED | 0x0004;` (fix the `// flags:` comment), replace `assert!(subset.is_alpha_blend())` with `assert_eq!(subset.flags.0, flags_val)`. Add `primary_texture_stage_prefers_diffuse_then_opacity_then_first`: stages `[opacity "a.tga", diffuse "b.tga"]` → `b.tga`; `[opacity "a.tga"]` → `a.tga`; `[("*MAP_BUMP","c.tga")]` → `c.tga`; `[]` → `None`.
2. `crates/jx2-render/tests/scene_pipeline_tests.rs` (1250 lines): in the blend-mode test replace the `alpha_blend_sub` case with `MaterialSubsetFlags(0x6944)`, `stages: Vec::new()` → `BlendMode::Opaque`; `additive_sub` flags `MaterialSubsetFlags::ADDITIVE_BLEND` only. In `opacity_stage_subset_cuts_out_and_opaque_draws_before_transparent` set subset-0 flags to `MaterialSubsetFlags::ADDITIVE_BLEND`. Add `material_slot_prefers_material_id_with_enumeration_fallback`: `resolve_material_slot(1, 0, 2) == 1`, `resolve_material_slot(5, 0, 2) == 0`, `resolve_material_slot(0, 1, 2) == 0`.
3. `crates/jx2-screens/tests/role_preview_subset_tests.rs` (514 lines): add `preview_opacity_only_subset_uses_opacity_tga_as_color` modeled on `preview_uploads_one_texture_per_subset`: mtl subsets `[[("*MAP_OPACITY","only_op.tga")], [("*MAP_DIFFUSE","sub1.tga")]]`; assert `model.subset_texture_hashes[0] == Some(hash_gbk_path(r"\image\player\texture\only_op.tga"))`.
4. `crates/jx2-world/tests/visual_texture_hash_tests.rs` (631 lines), `npc_029a_resolves_one_hash_per_subset` boundary block: the opacity-only subset now resolves — change its expected `None` to `Some(ResolvedTextureSource { diffuse_path: r"\image\passby\029\texture\npc_tex029a_alpha.tga".to_string(), opacity_path: None })` and fix the comment.

Run: `cargo test -p jx2-render --test material_anim_tests --test scene_pipeline_tests`; `cargo test -p jx2-screens --test role_preview_subset_tests`; `cargo test -p jx2-world --test visual_texture_hash_tests`
Expect: all pass, 0 failed.

## Do NOT touch
- Pose/socket math (`model.rs`, `mesh.rs`: TASK-22-32A) and the `skinned_*` pipeline cull/depth state (U-2).
- `ADDITIVE_BLEND` / `ALPHA_TEST` semantics (U-1); sprite pipelines; effect/blade trails.

## Done when
- [x] Flags `0x6944` resolve `Opaque` (depth write ON); an opacity-only subset resolves its texture path and draws `AlphaTest`; a mesh subset with `material_id = 1` selects material/texture slot 1.
- [x] Tests `primary_texture_stage_prefers_diffuse_then_opacity_then_first`, `material_slot_prefers_material_id_with_enumeration_fallback`, `preview_opacity_only_subset_uses_opacity_tga_as_color` pass (production caller: `RolePreviewRenderer::upload_subset_texture`; `NpcVisualCache`/`build_player_visual -> resolve_subset_texture_entries -> resolve_subset_textures_from_mtl`; `EntityRenderPipeline::build_subset_draws`).
- [x] Scoped tests pass: `cargo test -p jx2-render --lib` and `cargo test -p jx2-render --test material_anim_tests --test scene_pipeline_tests`; `cargo test -p jx2-screens --test role_preview_subset_tests --test world_gpu_composite_tests`; `cargo test -p jx2-world --test visual_texture_hash_tests --test world_player_visual_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render --lib --test material_anim_tests --test scene_pipeline_tests -- -D warnings`; `cargo clippy -p jx2-screens -p jx2-world --lib -- -D warnings`; `cargo fmt -p jx2-render -p jx2-screens -p jx2-world -- --check`
- [x] Sweep: `git grep -n -E "is_alpha_blend|ALPHA_BLEND\b" -- crates` returns 0 hits (`wgpu::BlendState::ALPHA_BLENDING` is a different token); `git grep -n "MAP_DIFFUSE" -- "crates/*/src/*"` returns only `material.rs`; `select_subset_texture_path` in `crates/` returns 0 hits.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-09: Removed `0x0004` `ALPHA_BLEND` flag interpretation, added `MaterialSubset::primary_texture_stage` and `resolve_material_slot`, wired `RolePreviewRenderer` and `visual_resources`, and updated/added subset tests; `review-4-1` approved.
