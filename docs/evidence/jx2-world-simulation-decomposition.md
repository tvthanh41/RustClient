# Evidence: `jx2-world` Simulation Module Decomposition

- **Source Artifact(s):**
  - `crates/jx2-world/src/world.rs` — `204,235` bytes — `4,973` total lines (`4,775` prod / `198` inline test) — SHA-256 `56af51140a3177dfc707cdfd688a5d3e76c725d2593b1bab69b42fb3839e302e`
  - `crates/jx2-world/src/sync.rs` — `135,408` bytes — `3,134` total lines (`3,134` prod / `0` inline test) — SHA-256 `697d9b48553882efa4db786de160ffbe2533da4e026a3433243ff6293d434141`
  - `crates/jx2-world/src/render_bridge.rs` — `142,487` bytes — `3,530` total lines (`3,050` prod / `480` inline test) — SHA-256 `e398e7681e47274becf76ad4a571fddb5d57283da4ae660beb65fc429d696bf0`
  - Shared helper target: `crates/jx2-world/src/entity.rs` (`978` lines; adds `WorldEntity::new_baseline(dw_id)` to remove ~380L of repeated 95-field struct literals across `world.rs` and `sync.rs`).
  - Excluded / Deferred neighbors:
    - `crates/jx2-world/src/relation.rs` — `39,584` bytes — `910` prod — SHA-256 `3e1cd1f818acd629389b9676554cf7db9952629a5e244c3d83fce71d8237022c` *(Excluded — 556L VA-by-VA `KNpc::GetRelation` matrix must stay contiguous)*
    - `crates/jx2-world/src/visual_resources.rs` — `63,141` bytes — `1,437` prod — SHA-256 `773d56e95ef865fd0d0fdc863d5e8052c0828a4fe04eaca2eabd75f31d4c66c1` *(Deferred)*
    - `crates/jx2-world/src/player_visual.rs` — `56,725` bytes — `1,193` prod — SHA-256 `8c3f73a6cd8f4df37afb17bdda777b77e5814b39060c1056796d5515d0898e97` *(Deferred)*
- **Baseline Commit:** `79681bd39797fcdd40226f5d02b527ba169f97f0`
- **Date:** 2026-12-29
- **Confidence:**
  - *Observed:* byte sizes, SHA-256 hashes, line counts, all 19 `pub` fields on `WorldState`, public/crate-internal symbol anchors, `player.rs:168` doc-comment cross-reference, and all 76 `jx2-world` integration test targets.
  - *Derived:* per-submodule line estimates, private state-component groupings, and test-to-module mapping.
- **Reproduce:** `git rev-parse HEAD; Get-FileHash -Algorithm SHA256 crates/jx2-world/src/world.rs,crates/jx2-world/src/sync.rs,crates/jx2-world/src/render_bridge.rs,crates/jx2-world/src/relation.rs,crates/jx2-world/src/visual_resources.rs,crates/jx2-world/src/player_visual.rs`
- **Used by:** `TASK-24-19`, `TASK-24-20`, `TASK-24-21`

---

## 1. Large Function Inventory (`>= 150` Lines)

| File | Function | Line Count | Decomposition Target |
| :--- | :--- | ---: | :--- |
| `world.rs` | `step_entity_fsm` | 315 | `world/fsm.rs` |
| `world.rs` | `build_missile_form_placements` | 167 | `world/missiles.rs` |
| `world.rs` | `spawn_from_setting_idx_with_kind` | 162 | `world/lifecycle.rs` |
| `world.rs` | `try_chain_following_skill` | 156 | `world/fsm.rs` |
| `sync.rs` | `on_npc_tag_value_sync` | 340 | `sync/tags.rs` |
| `sync.rs` | `on_npc_secondary_sync` | 336 | `sync/entity_sync.rs` |
| `sync.rs` | `on_npc_command_sync` | 315 | `sync/commands.rs` |
| `sync.rs` | `apply_npc_normal` | 278 | `sync/entity_sync.rs` |
| `sync.rs` | `on_player_normal_sync` | 163 | `sync/entity_sync.rs` |
| `sync.rs` | `on_npc_pos_min_sync` | 152 | `sync/commands.rs` |
| `render_bridge.rs` | `reconcile_active_entities_slice` | 453 | `render_bridge/reconcile.rs` |
| `render_bridge.rs` | `collect_scene_reconciled_into` | 387 | `render_bridge/scene_collect.rs` |

---

## 2. Public API & Cross-Module Contracts (`U-24-3`)

### 2.1 `WorldState` Direct `pub` Fields (all 19 preserved verbatim; `1,568` external hits)

`templates`, `skills`, `subworld`, `local_player`, `local_skills`, `local_statuses`, `status_titles`, `cooldowns`, `skill_mutex`, `missile_table`, `missiles`, `ground_objects`, `obstacle_grid`, `current_tick`, `combat_formula`, `level_exp`, `title_table`, `reborn_table`, `npc_effects`.

All private fields on `WorldState` may be grouped into 4 private component structs (`EntitySideTables`, `CounterpartRegistry`, `AudioEventQueue`, `LocalProgressionState`) without affecting any external caller.

### 2.2 Re-exported Symbols & `pub(crate)` Contracts

- `jx2_world::world::{decode_feature_flags, FEATURE_FLAG_MASKS}` must remain exported at module root.
- `jx2_world::render_bridge::{MissileAudioEvent, NpcActionAudioEvent, SkillAudioEvent}` must remain exported at module root.
- **Tracked unknown `U-24-3` (bidirectional intra-crate import):** `world` imports `render_bridge::MissileAudioEvent`, and `render_bridge` imports `world::{SkillAudioCommand, WorldState}`. Keep both imports valid and compatible across `TASK-24-19` and `TASK-24-21`; do not combine a module-split task with an event-type relocation.
- External doc-comment reference to preserve: `crates/jx2-protocol/src/player.rs:168` cites `jx2_world::sync::apply_player_state_flags` (keep the function path `sync::apply_player_state_flags` or re-export it inside `sync/mod.rs`).
- Preserve existing `pub(crate)` contracts shared across `world`, `sync`, `render_bridge`, and `tick` (e.g., `spawn_from_setting_idx_with_kind`, `resolve_reaction_frames`, `resolve_npc_normal_initial_total_frames`, `duration_identity`, `stature_identity`, `reconcile_active_entities_slice`, `collect_scene_reconciled_into`).

---

## 3. Shared Baseline Helper (`crates/jx2-world/src/entity.rs`)

Add `WorldEntity::new_baseline(dw_id: u32) -> Self` in `crates/jx2-world/src/entity.rs` to centralize the ~95-field entity initialization literal currently duplicated across `world.rs` and `sync.rs` (~380 lines eliminated). Callers override only packet/template-specific fields.

---

## 4. Symbol Movement Maps (Derived Line Estimates)

### 4.1 `crates/jx2-world/src/world/` (`TASK-24-19`)

| New File | Est. Lines | Primary Owned Symbols / Responsibility |
| :--- | ---: | :--- |
| `mod.rs` | ~340 | `WorldState` (all 19 `pub` fields preserved), 4 private state structs (`EntitySideTables`, `CounterpartRegistry`, `AudioEventQueue`, `LocalProgressionState`), `FEATURE_FLAG_MASKS`, `decode_feature_flags`, `step_single_tick`, re-exports. |
| `lifecycle.rs` | ~690 | `spawn_from_setting_idx_with_kind`, `sync_world`, `remove_entity` (9 side-map cleanup), entity lookup/iteration helpers. |
| `fsm.rs` | ~1,040 | `step_entity_fsm`, `try_chain_following_skill`, `CastReleaseEvent`, `MAX_SUB_SKILL_CAST_EVENTS`, `ResolvedSubSkillCast`, cast/movement/reaction ticking. |
| `missiles.rs` | ~790 | `build_missile_form_placements`, missile spawning, flight stepping, collision & follow-up chains. |
| `effects_audio.rs` | ~680 | `DEFAULT_ONE_SHOT_SKILL_EFFECT_LIFETIME_TICKS`, `SkillAudioCommand`, `ActiveSkillEffect`, audio event queuing & persist SFX lifetimes. |
| `attributes.rs` | ~610 | `LocalEquipContext`, `LocalStatAllocationState`, `LocalCombatAttributes`, `COLLECTION_SLOT_COUNT`, `COLLECTION_SLOT_MAX_BYTES`, `MeridianState`, `FairState`, `CharmState`. |
| `social.rs` | ~560 | `OverheadBubbleTrigger`, custom camp wrapper/updates (`CustomCampTable`), team/relation/PK/social state helpers. |
| `ground_objects.rs` | ~120 | `GroundObjectTable` world integration helpers. |
| `tests.rs` | ~200 *(test)* | Inline unit tests from `world.rs`. |

### 4.2 `crates/jx2-world/src/sync/` (`TASK-24-20`)

| New File | Est. Lines | Primary Owned Symbols / Responsibility |
| :--- | ---: | :--- |
| `mod.rs` | ~420 | `REQUEST_COOLDOWN_TICKS`, `MAX_REQUESTED_ENTITY_COUNT`, `TICKS_PER_SECOND`, `current_camp_from_camp`, `doing_from_command_id`, `local_player_accepts_command`, `SyncStats`, `WorldSyncHandler`, packet dispatch (`apply_decoded_server_packet` snapshot routing), re-exports incl. `apply_player_state_flags`. |
| `entity_sync.rs` | ~1,090 | `on_player_normal_sync`, `apply_npc_normal`, `on_npc_secondary_sync`, `resolve_reaction_frames`, `resolve_npc_normal_initial_total_frames`, `apply_player_state_flags` (uses `WorldEntity::new_baseline`). |
| `commands.rs` | ~800 | `on_npc_command_sync`, `on_npc_pos_min_sync`, movement/doing sync handlers. |
| `tags.rs` | ~370 | `on_npc_tag_value_sync` and `S2C 0x34` tag handlers. |
| `attributes.rs` | ~195 | Progression, vital, stat, equip, and status attribute sync helpers. |
| `combat_packets.rs` | ~135 | Skill, missile, damage-tag, and combat-feedback packet handlers. |

### 4.3 `crates/jx2-world/src/render_bridge/` (`TASK-24-21`)

| New File | Est. Lines | Primary Owned Symbols / Responsibility |
| :--- | ---: | :--- |
| `mod.rs` | ~240 | Constants (`MAX_VISUAL_LOAD_ATTEMPTS`, `DEFAULT_VISUAL_LOAD_BUDGET_PER_SNAPSHOT`, `DEFAULT_PLAYER_SCALE_PCT`, `DEFAULT_NPC_SCALE_PCT`), `WorldRenderBridge`, 2 private structs (`FrameScratch`, `AudioTransitionState`), `render_snapshot_into_inner`, re-exports. |
| `descriptors.rs` | ~565 | `VisualRequestKey`, `EntityVisualModel`, `EntityVisualInstance`, `FailedVisualEntry`, `MissileRenderDescriptor`, `SkillEffectRenderDescriptor`, `MissileAudioEvent`, `SkillAudioEvent`, `NpcActionAudioEvent`, `LocalStatusDescriptor`, `CombatFeedbackDescriptor`, `GameAudioEvent`, `BladeTrailRenderDescriptor`, `AfterimageTargetDescriptor`, `MissileBlurDescriptor`, `EntityShadowDescriptor`, `DecorateEffectRenderDescriptor`, `GroundObjectRenderDescriptor`, `RenderFrame`. |
| `reconcile.rs` | ~790 | `reconcile_active_entities_slice`, visual load budgeting, cache/eviction reconciliation. |
| `scene_collect.rs` | ~830 | `collect_scene_reconciled_into`, `duration_identity`, `stature_identity`, scene descriptor assembly. |
| `cosmetics.rs` | ~290 | `resolve_entity_status_tint_with_table`, `resolve_entity_status_tint`, `decorate_effect_slot_key`, `mount_aura_decorate_key`. |
| `audio.rs` | ~260 | Audio transition emission for entity actions, skills, and missiles. |
| `durations.rs` | ~130 | `DurationIdentity`, `StatureIdentity`, action duration & stature height cache helpers. |
| `tests.rs` | ~485 *(test)* | Inline unit tests from `render_bridge.rs`. |

---

## 5. Behavior-Preservation Invariants

1. **`apply_decoded_server_packet` snapshots:** Pre-handler entity/player state snapshots passed to downstream listeners or diagnostics must stay identical in timing and field coverage.
2. **`step_single_tick` 9-step order:** Preserve the exact sequential phase order across FSM stepping, missile updates, effect expiry, cooldown/status ticking, audio queue updates, and cleanup.
3. **`render_snapshot_into_inner` 5-step order:** Preserve the exact order from entity reconciliation through scene collection, cosmetic/tint resolution, audio transition diffing, and frame output finalization.
4. **`sync_world` (`0x22`) non-local wipe:** Must remove non-local entities while preserving `custom_camps` and local persistent effects (see `map-transition-local-player-lifecycle.md`).
5. **`remove_entity` 9 side-map cleanup:** Removing an entity must clear all 9 side tables inside `EntitySideTables` atomically with slot removal so no stale `EntityKey` leaks into subsequent ticks or snapshots.
6. **Disjoint-field borrows:** `step_single_tick`, `reconcile_active_entities_slice`, and `collect_scene_reconciled_into` rely on Rust disjoint struct-field borrows; any private sub-struct grouping (`EntitySideTables`, `FrameScratch`, `AudioTransitionState`, etc.) must not merge fields borrowed under conflicting `&` / `&mut` lifetimes inside those loops.

---

## 6. Integration Test Mapping (All 76 `jx2-world` Targets)

| Owning Sub-area | `crates/jx2-world/tests/*` Targets |
| :--- | :--- |
| **`world/` lifecycle, spatial, templates, tick** (11) | `map_change_local_player_tests`, `movement_obstacle_tests`, `position_reconciliation_tests`, `spatial_region_tests`, `team_roster_tests`, `template_and_entity_tests`, `tick_tests`, `world_mode_sync_tests`, `world_quest_marker_tests`, `world_tick_guard_tests`, `world_visibility_tests` |
| **`world/` combat, FSM, missiles, attributes** (17) | `attr_tables_tests`, `combat_archive_profile_tests`, `combat_cast_fsm_tests`, `combat_cooldown_equipment_tests`, `combat_following_burst_mode_tests`, `combat_learned_skill_sync_tests`, `combat_secondary_speed_tests`, `combat_skill_catalog_tests`, `combat_skill_chain_tests`, `combat_skill_parameters_tests`, `combat_status_sync_tests`, `fsm_and_movement_tests`, `leap_skill_tests`, `missile_forms_and_chains_tests`, `missile_simulation_tests`, `missile_vfx_remediation_tests`, `progression_tables_tests` |
| **`world/` relations** (8 — *verify `relation.rs` untouched*) | `world_relation_custom_camp_tests`, `world_relation_master_tests`, `world_relation_mode_tests`, `world_relation_packet_tests`, `world_relation_pk_tests`, `world_relation_social_tests`, `world_relation_tail_tests`, `world_relation_tests` |
| **`sync/`** (16) | `character_progression_sync_tests`, `damage_tag_sync_tests`, `ground_object_sync_tests`, `ib_shop_balance_sync_tests`, `missile_npc_sync_tests`, `network_sync_tests`, `npc_template_hash_sync_tests`, `route_vs_camp_sync_tests`, `s2c_0x26_combat_reaction_tests`, `s2c_0x34_tag_sync_tests`, `stat_equip_sync_tests`, `vital_and_pk_sync_tests`, `world_entity_sync_extras_tests`, `world_npc_doing_sync_tests`, `world_pk_sync_tests`, `world_sleep_effect_tests` |
| **`render_bridge/` & visuals** (24) | `combat_feedback_render_tests`, `combat_status_render_tests`, `missile_presentation_tests`, `npc_animation_loop_tests`, `npc_doing_paint_parity_tests`, `overhead_stature_height_tests`, `persist_sfx_tests`, `player_equip_appearance_tests`, `player_missing_ani_fallback_tests`, `render_bridge_cache_tests`, `render_bridge_tests`, `render_frame_reuse_tests`, `visual_texture_hash_tests`, `world_action_duration_tests`, `world_audio_events_tests`, `world_overhead_color_tests`, `world_overhead_inputs_tests`, `world_overhead_tests`, `world_player_visual_tests`, `world_resource_corpus_tests`, `world_visual_animation_tests`, `world_visual_assembly_tests`, `world_visual_resource_tests`, `world_visual_transform_tests` |

- **Downstream smoke tests:** `jx2-screens`: `world_tick_and_map_tests`, `world_cache_eviction_tests`, `world_overlays_seam_tests`, `map_change_f3_and_visual_tests`, `playable_runtime_e2e_tests`; `jx2-app`: `item_session_tests`.

### 2026-12-30 TASK-24-21 render bridge extraction

The original `render_bridge.rs` lines 901–1212 visit players and normal NPCs in one ordered traversal. `reconcile.rs` keeps that traversal and dispatches to one helper per entity. Each returns an optional load kind. A single queue retains the original priority sort and `drain(..).take(budget)` limit. Verify with `cargo test -p jx2-world --test render_bridge_cache_tests snapshot_prioritizes_current_visual_requests`.

`scene_collect.rs` passes `FrameScratch` and the borrowed visual separately to `collect_model`. The model helper computes the read-only tint only when a visible model exists. `audio.rs` implements transitions on `AudioTransitionState` and borrows active keys and the registry as needed. Missile phase tracking stays on the bridge. Verify with `cargo test -p jx2-world --test render_frame_reuse_tests --test world_audio_events_tests`.
