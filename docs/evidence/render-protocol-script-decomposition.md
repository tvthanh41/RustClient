# Evidence: Render, Protocol & Script Module Decomposition

- **Source Artifact(s):**
  - `crates/jx2-render/src/npcres.rs` — `110,389` bytes — `2,868` total (`2,713` prod / `155` inline test) — SHA-256 `28275d5a34c8e7fab1758948fd3115079a52ed9e7cdacff81e365508ef3141d2`
  - `crates/jx2-render/src/entity_pipeline.rs` — `147,002` bytes — `3,674` total (`3,460` prod / `214` inline test) — SHA-256 `8a6df47d8426685321d50429d60912ff5a6f31b978cf68d22dda37c0cd4d8e08`
  - `crates/jx2-screens/src/world_renderer.rs` — `166,744` bytes — `4,291` total (`3,156` prod / `1,135` inline test) — SHA-256 `4227d635ecd96bcc78e006077ccc0e60de45bf8c62a5386dd35b6ab4f7414f85`
  - `crates/jx2-protocol/src/chat.rs` — `103,212` bytes — `2,705` total (`2,705` prod / `0` inline test; ~71% Tong codecs) — SHA-256 `c2884cf46ec98c5d723c60fc0bababdd28a4314a043d65c756000d5c75bec138`
  - `crates/jx2-protocol/src/social.rs` — `131,922` bytes — `3,827` total (`3,809` prod / `18` inline test) — SHA-256 `ae3a436a9574cf8a41c5d6980fddbe80535f455565c28310ffb26c4f7328756d`
  - `crates/jx2-protocol/src/item.rs` — `123,530` bytes — `4,070` total (`4,070` prod / `0` inline test) — SHA-256 `063c8468896cac0fda8e1fb29ab0cce09884b8d0a783845dd18cb6d4439acf52`
  - `crates/jx2-script/src/runtime.rs` — `56,791` bytes — `1,664` total (`1,506` prod / `158` inline test) — SHA-256 `4fec7106e6ae2eecc4f2039e6d0ee3fd49f8ef49bbd7fe409ceb493159484031`
- **Baseline Commit:** `79681bd39797fcdd40226f5d02b527ba169f97f0`
- **Date:** 2026-12-29
- **Confidence:**
  - *Observed:* byte sizes, SHA-256 hashes, line counts, `include_str!` shader anchors (`L26`, `L29`, `L32`), `Box<S2cTongBaseInfo>`, `pub type C2sReplyStartTrade = C2sTradeReplyStart;`, `crate::vm::is_safe_vfs_path` call site (`runtime.rs:L196`, defined in `vm.rs:L13`), and exact integration test names.
  - *Derived:* submodule partition names and line estimates.
- **Reproduce:** `git rev-parse HEAD; Get-FileHash -Algorithm SHA256 crates/jx2-render/src/npcres.rs,crates/jx2-render/src/entity_pipeline.rs,crates/jx2-screens/src/world_renderer.rs,crates/jx2-protocol/src/chat.rs,crates/jx2-protocol/src/social.rs,crates/jx2-protocol/src/item.rs,crates/jx2-script/src/runtime.rs`
- **Used by:** `TASK-24-22`, `TASK-24-23`, `TASK-24-24`, `TASK-24-25`, `TASK-24-26`, `TASK-24-27`, `TASK-24-28`

---

## 1. Symbol Movement Maps

### 1.1 `crates/jx2-render/src/npcres/` (`TASK-24-22`)

| File | Primary Owned Symbols / Responsibility |
| :--- | :--- |
| `mod.rs` *(~360L)* | Module declarations and `pub use` re-exports preserving all **49** `pub` items (incl. `hash_gbk_path`, `read_vfs_gbk`, `decode_gbk_text`, `encode_gbk_bytes`, `shadow_ini_path_for_size`) and `pub(crate) vfs_gbk_exists`. |
| `types.rs` | `CharacterBodyType`, `LogicalAction`, `PlayerPartKind`, `PartMeshRef`, `NormalNpcWeaponRef`, `NormalNpcMountEntry`, `NormalNpcMountRef`, `NormalNpcResolvedRes`, `PlayerEquipmentQuery`, `PlayerEquipmentIds`, `PlayerWeaponRes`, `PlayerPaperdollResolvedRes`, `PlayerActionResolvedRes`, `CharacterTypeEntry`, `NormalNpcEntry`, `WeaponEntry`. |
| `aux_configs.rs` | `DECORATE_MODEL_INFO_INI_PATH`, `NPC_*_TABLE_PATH`, `BloodPopConfig`, `StallModelEntry`, `NpcWuxingEntry`, `parse_blood_pop_configs`, `shadow_ini_path_for_size`, `ShadowConfig`, `DecorateModelEntry`, `parse_decorate_model_info_ini`, `COLOR_ADJUSTMENT_INI_PATH`, `StatusTintKind`, `ColorAdjustmentTable`, `DECORATE_EFFECT_INFO_INI_PATH`, `DecorateEffectEntry`, `decorate_trans_matrix`, `parse_decorate_effect_info_ini`, `WEAPON_EFFECT_ACTIVE_INFO_PATH`, `PORTRAIT_INI_PATH`, `WeaponEffectActiveEntry`, `PortraitConfig`, `parse_weapon_effect_active_info`, `parse_portrait_ini`, `encode_gbk_bytes`. |
| `tables.rs` | `NpcResRegistry` table loading (KTabFile 0-based rows, GBK hashing). |
| `resolve.rs` | Normal NPC & player paperdoll/action resolution (`select_slot_row` coat override). |
| `tests.rs` | Inline unit tests (`155` lines). |

### 1.2 `crates/jx2-render/src/entity_pipeline/` (`TASK-24-23`)

| File | Primary Owned Symbols / Responsibility |
| :--- | :--- |
| `mod.rs` *(~370L)* | `EntityRenderPipeline` struct/re-exports, top-level pass coordination. |
| `types.rs` | `SPRITE_SHADER_WGSL`, `SKINNED_MESH_SHADER_WGSL`, `BLADE_TRAIL_SHADER_WGSL` *(must update `include_str!("shaders/*.wgsl")` at baseline `L26`/`L29`/`L32` to `include_str!("../shaders/*.wgsl")`)*, `BladeTrailDraw`, `MAX_BONES_PER_PALETTE`, `resolve_subset_blend_mode`, `resolve_material_slot`, `EntityPipelineCacheStats`, `GpuSpriteVertex`, `GpuSkinnedVertex`, `MAX_POINT_LIGHTS`, `GpuPointLight`, `PointLightsUniform`, `SkinnedSceneUniforms`, `ModelUniforms`. |
| `buffers.rs` | `DEFAULT_MESH_GPU_CACHE_CAPACITY`, `MeshGpuCache`, GPU vertex/index/uniform buffer management. |
| `init.rs` | Pipeline layout, shader module, bind-group layout, sampler, and render-pipeline creation. |
| `scene_pass.rs` | Instanced sprite/billboard/shadow/trail pass encoding. |
| `model_pass.rs` | Skinned mesh, subset blend-mode, and socket attachment pass encoding. |
| `preview_math.rs` | `build_preview_view_proj`, `build_preview_ortho_view_proj`, `build_preview_world_transform`, `downsample_rgba8_2x2`. |
| `texture_cache.rs` | `EntityTextureCache`, mipmap upload, eviction counters. |
| `tests.rs` | Inline unit tests (`214` lines). |

### 1.3 `crates/jx2-screens/src/world_renderer/` (`TASK-24-24`)

| File | Primary Owned Symbols / Responsibility |
| :--- | :--- |
| `mod.rs` *(~600L)* | `DEFAULT_ENTITY_TEX_LOAD_BUDGET_PER_FRAME`, `WorldCacheStatsForTest`, `TerrainStreamingMode`, `WorldGpuRenderer`, core frame/render entry points (`target_cleared` single-encoder path). |
| `cache.rs` | Entity mesh/texture/visual cache loading, budgeting, and eviction. |
| `vfx_3e.rs` | `.3e` emitter/effect resource loading and draw submission. |
| `vfx_math.rs` | `build_3e_world_transform`, `build_3e_socket_world_transform`, `resolve_sfx_virtual_path`. |
| `trails.rs` | Blade-trail and missile-blur GPU submission. |
| `afterimage_shadow.rs` | Afterimage ghosting and ground shadow decal submission. |
| `environment.rs` | `weather_lightning_flash_boost`, `resolve_world_hour_of_day`, `world_entity_lighting`, weather/day-night parameters. |
| `tests.rs` | Inline `mod tests` (`1,135` lines, **14** `#[test]` functions) moved verbatim — **no production visibility widening** beyond child-module access (`super::*` / `pub(super)` only). |

### 1.4 `crates/jx2-protocol/src/chat/` (`TASK-24-25`)

| File | Primary Owned Symbols / Responsibility |
| :--- | :--- |
| `mod.rs` *(~140L)* | Module declarations and `pub use` re-exports preserving `jx2_protocol::chat::*`. |
| `channel.rs` | `S2cChatChannel`, `S2cDynChannelSync`, `C2sExtendChat`. |
| `tong_types.rs` | `S2cTongBaseInfo`, `S2cTongMemberEntry`, `S2cTongEventEntry`, `S2cTongSummaryPayload`, `S2cTongFullInitPayload`, `S2cTongSub25Payload`, `C2sTongChatSend`, `C2sTongCreatePayload`, `C2sTongSub0bPayload`, `C2sTongSub1cPayload`, `S2cTongBaseRefresh`. |
| `tong_s2c.rs` *(~1,150L exception)* | `S2cNewTongHandler` (including `BaseInfo(Box<S2cTongBaseInfo>)`). Single-enum wire codec exception documented here — keep `encode` and `decode` cleanly factored into private helper functions if desired, without breaking enum exhaustiveness. |
| `tong_c2s.rs` | `C2sNewTongHandler` encode/decode. |

### 1.5 `crates/jx2-protocol/src/social/` (`TASK-24-26`)

| File | Primary Owned Symbols / Responsibility |
| :--- | :--- |
| `mod.rs` *(~110L)* | Module declarations, `pub use` re-exports, inline tests (`18` lines). |
| `team.rs` | `TeamSubCmd`, `C2sTeamCmd`, `S2cTeamSync`, `S2cTeamSnapshotMember`, `S2cTeamMemberPos`, `S2cTeamSyncEvent`. |
| `dialog_sysmsg.rs` | `S2cPlayerShowChat`, `C2sPlayerSelectResult`, `S2cSystemMessageText`, `S2cSystemMessageParam`, `S2cSystemMessageFormat2`, `S2cServerGateMessageSync`. |
| `notify.rs` | `C2sNotifySubKind`, `C2sNotifySubOpcode`, `C2sNotify`, `C2sNotifyBig`, `C2sNotifyEnvelope`, `C2sOnNotifyString`, `S2cNotifyBig`. |
| `friends.rs` | `S2cFriendRelationMember`, `S2cFriendRelationGroup`, `S2cFriendRelationSync`. |
| `master_prentice.rs` | `C2sMasterPrentice`, `MasterPrenticeMapEntry`, `MasterPrenticeChild`, `MasterPrenticeNode`, `MasterPrenticePendingEntry`, `S2cMasterPrenticeSync`. |
| `interactive.rs` | `C2sInteractiveApply`, `C2sInteractiveReply`, `C2sInteractiveClean`, `S2cInteractiveRequest`, `S2cInteractiveResponse`, `S2cInteractiveCleanSync`, `S2cInteractiveFlagSync`. |
| `mail.rs` | `C2sMailOperation`, `S2cMailOperation`, `C2sActCdkGetAward`, `C2sActiveCode`. |

### 1.6 `crates/jx2-protocol/src/item/` (`TASK-24-27`)

| File | Primary Owned Symbols / Responsibility |
| :--- | :--- |
| `mod.rs` *(~110L)* | Module declarations and `pub use` re-exports preserving all **75** `pub` items (71 structs/enums + `C2sReplyStartTrade` alias + 3 MD5 password helper fns) under `jx2_protocol::item::*`. |
| `inventory.rs` | `ItemGridCoord`, `S2cItemSync`, `C2sPlayerMoveItem`, `S2cItemRemove`, `S2cItemMoveRejected`, `S2cItemSessionReset`, `S2cItemMoved`, `C2sSeparateItem`, `S2cItemCountSync`, `S2cItemDurabilitySync`, `S2cQuickBarSync`. |
| `trade.rs` | `C2sTradeApplyStart`, `C2sTradeReplyStart`, `C2sTradePutItem`, `C2sTradeGetItem`, `C2sTradeMoneySync`, `C2sTradeStateChange`, `C2sTradeCmd`, **`pub type C2sReplyStartTrade = C2sTradeReplyStart;`** (`L1097`), `S2cTradeApplySync`, `S2cTradeStartSync`, `S2cTradeStateSync`, `S2cTradeMoneySync`. |
| `economy.rs` | `C2sPlayerBuyCmd`, `S2cIdentifyItemSync`, `S2cSystemMessageId`, `S2cBagSilverSync`, `S2cStorageSilverSync`, `S2cOpenUiSync`, `C2sExchangeMoney`, `S2cExchangeMoney`, `S2cOpenSaleSync`, `S2cOpenStoreBoxSync`, `S2cBoxOperationSync`, `box_password_md5_hex`, `encode_box_password_slot`, `encode_item_lock_password_slot`. |
| `stall.rs` | `StallItemPrice`, `C2sStallSetSellAdv`, `C2sStallMarkPrice`, `C2sStallSetSellState`, `C2sStallViewStall`, `C2sStallBuy`, `S2cStallAdvSync`, `S2cStallRestoreSync`. |
| `lifeskill.rs` | Life-skill / gathering / crafting packet codecs (lines after `L2300` in baseline `item.rs`). |
| `enhance_craft.rs` | Enhancement, Bagua, gem/refine, and equip-evolution packet codecs (tail of baseline `item.rs`). |

### 1.7 `crates/jx2-script/src/runtime/` (`TASK-24-28`)

| File | Primary Owned Symbols / Responsibility |
| :--- | :--- |
| `mod.rs` *(~230L)* | `ShortcutRuntime` struct/entry points, module declarations, `pub use` re-exports. |
| `state.rs` | `EmoteBinding`, `PlayedSfxEvent`, `RuntimeUiState`, `LuaScriptWorldState`. |
| `bindings_shortcut.rs` | `ShortcutRuntime` command handlers and key-shortcut script dispatch. |
| `bindings_kluascript.rs` | `KLuaScript` client-side bindings (`crate::vm::is_safe_vfs_path` guard at baseline `runtime.rs:L196`, helper defined in `vm.rs:L13`). |
| `value_conv.rs` | Lua value conversion helpers preserving raw TCVN3 byte sequences. |
| `tests.rs` | Inline unit tests (`158` lines). |

---

## 2. Key Behavior-Preservation Invariants

1. **Relative shader paths (`entity_pipeline`):** `include_str!("shaders/{sprite,skinned_mesh,blade_trail}.wgsl")` at baseline `L26`/`L29`/`L32` must change to `include_str!("../shaders/*.wgsl")` when moved into `entity_pipeline/types.rs`.
2. **5-phase render pass order & depth/blend parity:** Preserve exact pass ordering, `resolve_subset_blend_mode` routing, bind-group generation/cache invalidation counters, and single-encoder `target_cleared` semantics.
3. **Reserved namespaces:** Keep entity-ID and texture-key namespaces disjoint between world entities, 3D UI previews, shadows, and VFX.
4. **No test-driven visibility widening:** Moving the 1,135-line `mod tests` block into `world_renderer/tests.rs` must keep internals private (child module has access to parent private items).
5. **`npcres` lookup parity:** Preserve GBK byte encoding/hashing, 0-based KTabFile row indexing, and `select_slot_row` coat-override priority.
6. **Wire exactness (`jx2-protocol`):** Preserve `#pragma pack(1)` byte layout, field order, `Box<S2cTongBaseInfo>` boxing (keeps `ServerPacket <= 64 B`), and the `pub type C2sReplyStartTrade = C2sTradeReplyStart;` alias.
7. **Lua sandbox & encoding (`jx2-script`):** Preserve `crate::vm::is_safe_vfs_path` path checks and raw TCVN3 byte preservation across Lua↔Rust string boundaries.

---

## 3. Exclusions & Deferrals (Out of Scope for `FEAT-24`)

| File | Disposition | Reason |
| :--- | :--- | :--- |
| `crates/jx2-render/src/fx.rs` | Deferred | Cohesive VFX parser/decoder; below split priority. |
| `crates/jx2-render/src/mesh.rs` | Deferred | Binary mesh decoder with tight format invariants. |
| `crates/jx2-screens/src/role_preview.rs` | Deferred | Dedicated preview renderer; below top-tier LOC threshold. |
| `crates/jx2-screens/src/login.rs` | Deferred | Cohesive login flow state machine. |
| `crates/jx2-protocol/src/opcode.rs` | Excluded | Single flat opcode enum/table; splitting hurts lookup clarity. |
| `crates/jx2-protocol/src/dispatcher.rs` | Excluded | Flat central dispatch match table. |
| `crates/jx2-protocol/src/player.rs` | Deferred | Moderate size; doc-comment links `jx2_world::sync::apply_player_state_flags` (`L168`). |
| `crates/jx2-protocol/src/npc.rs` | Deferred | Below split priority. |
| `crates/jx2-item/src/enhance.rs` | Deferred | Cohesive item enhancement tables/logic. |
| `crates/jx2-combat/src/skill_def.rs` | Deferred | Single skill-definition schema/parser. |
| `crates/jx2-combat/src/missile/engine.rs` | Deferred | Already isolated under `missile/` submodule. |

---

## 4. Scoped Verification Test Targets

- **`jx2-render` (24):** `atlas_tests`, `bianjing_perf_test`, `blade_trail_pipeline_tests`, `color_adjustment_tests`, `decorate_info_tests`, `entity_cache_eviction_tests`, `entity_mipmap_tests`, `entity_pipeline_cache_tests`, `fx_tests`, `map_data_tests`, `map_render_integration`, `material_anim_tests`, `mesh_tests`, `model_tests`, `npc_config_tables_tests`, `npcres_tests`, `region_grid_tests`, `scene_pipeline_tests`, `shader_parity_tests`, `spr_anim_tests`, `spr_tests`, `terrain_tests`, `text_render_tests`, `weapon_effect_portrait_tests`.
- **`jx2-screens` render/world subset:** `world_cache_eviction_tests`, `world_gpu_composite_tests`, `world_overlays_seam_tests`, `world_tick_and_map_tests`, `render_frame_perf_tests`, `skill_vfx_3d_tests`, `skill_vfx_gpu_tests`, `skill_vfx_parity_tests`, `skill_vfx_socket_tests`, `stationary_camera_reconcile_tests`, `role_preview_ortho_tests`, `role_preview_subset_tests`, `role_preview_tests`.
- **`jx2-app` downstream seam (`item.rs`):** `equipped_book_skills_tests` *(lives in `jx2-app`, not `jx2-screens`)*.
- **`jx2-world` downstream spot checks (`npcres` / `entity_pipeline`):** `world_resource_corpus_tests`, `world_visual_resource_tests`, `player_equip_appearance_tests`, `render_bridge_tests`, `world_visual_assembly_tests`, `combat_feedback_render_tests`.
- **`jx2-protocol` (34):** `c2s_notify_registry_tests`, `c2s_opcode_parity_tests`, `c2s_subtable_tests`, `character_progression_codecs_tests`, `chat_protocol_tests`, `codec_tests`, `combat_cast_packet_tests`, `combat_feedback_wire_tests`, `combat_learned_skill_wire_tests`, `combat_status_wire_tests`, `combat_tests`, `dialog_protocol_tests`, `dispatcher_integration_tests`, `guild_protocol_tests`, `ib_shop_protocol_tests`, `item_tests`, `missile_wire_tests`, `npc_tests`, `obj_wire_tests`, `opcode_tests`, `parity_protocol_tests`, `player_tests`, `quest_protocol_tests`, `s2c_0x62_tong_tests`, `s2c_burst_demux_tests`, `s2c_mail_tests`, `s2c_opaque_tail_tests`, `s2c_opcode_table_tests`, `s2c_remaining_tests`, `server_driven_ui_tests`, `social_tests`, `sysmsg_protocol_tests`, `team_protocol_tests`, `trade_stall_protocol_tests`.
- **`jx2-script` (5):** `lua_parity_tests`, `shortcut_registry_tests`, `shortcut_runtime_tests`, `vm_compat_tests`, `vm_sandbox_tests`.

## 2026-12-30 TASK-24-22 module visibility

`PlayerPartKind::table_suffix` uses `pub(super)` in `npcres/types.rs` so `resolve_player_part_by_row` in `npcres/resolve.rs` can call it. This preserves the original visibility within `npcres`. The registry keeps `normal_npc_rows` private. The host load sites now live in `jx2-screens/src/host/mod.rs` and `host/world_lifecycle.rs`. Verify with `git grep -n -E 'table_suffix|NpcResRegistry::load_from_vfs' -- crates/jx2-render/src/npcres crates/jx2-screens/src/host`.

## 2026-12-30 TASK-24-23 module boundaries

The task's steps 7 and 9 refine the movement map in §1.2. The material resolvers stay in `entity_pipeline/mod.rs` and `downsample_rgba8_2x2` stays with its caller in `texture_cache.rs`. Shared internals use `pub(super)` within `entity_pipeline`. The skinned pipeline helper creates its no-depth variants alongside the depth-tested variants, before trail pipeline creation. This changes initialization order only. The five draw phases still share a single render pass and binding state in `scene_pass.rs`. Compare `create_skinned_pipelines`, `create_trail_pipelines`, `prepare_scene_phases` and `record_scene_phases` against baseline lines 1222–1325 and 2461–2742 of the source identified in §1.2. Both downstream call sites are in `crates/jx2-screens/src/world_renderer.rs` at lines 805 and 820.

## 2026-12-30 TASK-24-24 renderer module boundaries

The task refines §1.3 by placing the public budget and cache snapshot in `cache.rs` and re-exporting both from `mod.rs`. Texture prioritization and shared sprite, mesh and animation cache lookups live with the caches. Eviction and bind-group invalidation remain paired in `mod.rs`. Compare baseline lines 495–860 with `record_world`, `record_terrain`, `prepare_vfx_scene`, `upload_entity_textures`, `frame_environment` and `entity_uniforms`.

`EmitterContext` carries the shared placement and timing inputs for one effect. `evaluate_3e_emitter_quads` records sprite resolution before sampling and counts a mesh without a sprite only after successful submission. Compare baseline lines 1124–1446 with `sample_emitter`, `primitive_mesh` and `emit_3e_item`. Shared helpers and fields use at most `pub(super)` within the renderer. Test-only imports in `mod.rs` preserve existing `super::` paths.

## 2026-12-30 TASK-24-25 chat codec grouping

The task's movement map places `C2sTongChatSend` in `tong_c2s.rs` with its codec. Shared character-name length and chat sentinel constants stay in `chat/mod.rs`. `write_tong_c2s_header` has chat-module visibility so the entry-list encoder in `tong_types.rs` uses the same header writer as the C2S codec.

The S2C codec routes known variants and sub-opcodes into four groups covering base data, members and titles, events and board messages, and notices and other data. The encode dispatcher matches every enum variant. Group helpers retain the original length checks, read/write order, and error propagation. The top-level dispatchers handle passthrough packets using the original binary framing. Compare the encode and decode match arms at baseline lines 891–1334 and 1350–1767 with `chat/tong_s2c.rs`.

## 2026-12-30 TASK-24-26 social codec grouping

`social/mod.rs` declares the seven private domain submodules (`dialog_sysmsg`, `friends`, `interactive`, `mail`, `master_prentice`, `notify`, `team`), keeps the five shared framing helpers as `pub(super)`, and re-exports all 39 `pub` items verbatim. `decode_event_parts` in `social/team.rs` delegates to five private helpers (`decode_member_attributes`, `decode_fixed_member_notice`, `decode_full_snapshot`, `decode_variable_member_notice`, `decode_member_positions`) preserving every sub-command arm, length check, offset, and error message. The inline `c2s_notify_learn_skill_encodes_exact_wire_bytes` test moves to `social/team.rs` as `social::team::tests`. Submodule line counts: `mod.rs` 109, `team.rs` 625, `dialog_sysmsg.rs` 538, `notify.rs` 772, `friends.rs` 342, `master_prentice.rs` 741, `interactive.rs` 305, `mail.rs` 476.

## 2026-12-30 TASK-24-27 item codec grouping

`item/mod.rs` declares the six private domain submodules (`economy`, `enhance_craft`, `inventory`, `lifeskill`, `stall`, `trade`), keeps the five shared framing/MD5 helpers as `pub(super)` (`read_fixed_header`, `read_s2c_0x32_sub`, `encode_exchange_money`, `decode_exchange_money`, `encode_md5_password_slot`), and re-exports all 75 `pub` items verbatim (including `pub type C2sReplyStartTrade = C2sTradeReplyStart;` and `box_password_md5_hex`, `encode_box_password_slot`, `encode_item_lock_password_slot`). This follows Task-24-27 Steps 1–7, which refine §1.6 by placing `C2sPlayerBuyCmd` and `S2cIdentifyItemSync` in `inventory.rs` and the password helpers in `mod.rs`. `write_stall_items` and `read_stall_items` remain private in `stall.rs`. Submodule line counts: `mod.rs` 158, `inventory.rs` 1,101, `trade.rs` 548, `economy.rs` 662, `stall.rs` 420, `lifeskill.rs` 444, `enhance_craft.rs` 795.

## 2026-12-30 TASK-24-28 runtime script grouping

`runtime/mod.rs` declares `bindings_kluascript`, `bindings_shortcut`, `state`, `value_conv`, and `#[cfg(test)] tests`, keeps `ShortcutRuntime` with verbatim outbox clear-on-error semantics, and re-exports all 5 `pub` types (`EmoteBinding`, `PlayedSfxEvent`, `RuntimeUiState`, `LuaScriptWorldState`, `ShortcutRuntime`). `register_kluascript_globals` in `runtime/bindings_kluascript.rs` delegates in original order to four private helpers (`register_tab_ini_globals`, `register_dialog_pos_sfx_globals`, `register_bit_byte_globals`, `register_world_ui_task_globals`). `crate::vm::is_safe_vfs_path` guards, `lua_bytes_to_string` raw TCVN3 bytes, `TextColorTarget` parsing, and the 2 inline unit tests moved verbatim to `runtime/tests.rs` (`use super::*;`). Submodule line counts: `mod.rs` 231, `state.rs` 203, `value_conv.rs` 71, `bindings_shortcut.rs` 490, `bindings_kluascript.rs` 593, `tests.rs` 155. Downstream `lua_console_and_automation_tests` (which hit the known `TASK-15-48-04` 15s recv idle timeout in `economy_legacy_common/mod.rs:409` under concurrent PAK load, identical on baseline `d2d6d706`) passed 10/10 in an isolated serial run (`-- --test-threads=1`).
