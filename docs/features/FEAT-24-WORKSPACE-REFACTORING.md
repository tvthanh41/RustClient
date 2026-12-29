# FEAT-24: Workspace Structural Refactoring & Maintainability Decomposition
## Conflict-Free Folder-Module Decomposition Across 18 Oversized Production Files (81,491 Prod Lines)

> **Metadata:**
> - **Feature ID:** `FEAT-24`
> - **Priority:** `P1 (Internal Maintainability & Decomposition)`
> - **Complexity:** `8/10`
> - **Branch:** `feat/FEAT-24-workspace-refactoring` *(create off `main` only after user approval)*
> - **Legacy Kingsoft Module:** `N/A` (internal Rust maintainability refactoring; zero gameplay or wire changes)
> - **Target Rust Crates:** `jx2-screens`, `jx2-app`, `jx2-ui`, `jx2-world`, `jx2-render`, `jx2-protocol`, `jx2-script`
> - **Baseline Commit:** `79681bd39797fcdd40226f5d02b527ba169f97f0`
> - **Evidence Baseline (7 files under `docs/evidence/`):**
>   - [`workspace-refactoring-inventory.md`](../evidence/workspace-refactoring-inventory.md)
>   - [`screen-host-decomposition.md`](../evidence/screen-host-decomposition.md)
>   - [`host-submodules-and-ui-helpers.md`](../evidence/host-submodules-and-ui-helpers.md)
>   - [`game-session-decomposition.md`](../evidence/game-session-decomposition.md)
>   - [`jx2-ui-item-screen-and-core-decomposition.md`](../evidence/jx2-ui-item-screen-and-core-decomposition.md)
>   - [`jx2-world-simulation-decomposition.md`](../evidence/jx2-world-simulation-decomposition.md)
>   - [`render-protocol-script-decomposition.md`](../evidence/render-protocol-script-decomposition.md)

---

## 1. High-Level Overview & Scope

`FEAT-24` decomposes **18 oversized Rust production files** totaling **81,491 production lines** (**35.7%** of `crates/` production code at baseline `79681bd39797fcdd40226f5d02b527ba169f97f0`) into focused folder-module trees (`<module>/mod.rs` + cohesive domain submodules), plus one targeted shared-helper extraction (`crates/jx2-screens/src/host/ui_helpers.rs` from `host/trade.rs` and `host/enhance.rs`) and one baseline initializer helper (`WorldEntity::new_baseline(dw_id)` in `crates/jx2-world/src/entity.rs`).

Every transformation is **strictly behavior-preserving**: zero public API breaks, zero wire/protocol/INI changes, and zero gameplay or parity edits. Mechanical file moves are separated from any private state-struct ownership grouping so git diffs stay reviewable.

---

## 2. Quantified Before / After Scope (18 Refactored Files + Shared Helper)

> **Estimate Notice:** Projected `mod.rs` line counts below are **estimates derived from current source line counts plus module declarations and re-export overhead**, not measured post-refactor outputs.

| # | Crate | Baseline File | Baseline Prod Lines | Target Folder Entry (`mod.rs`) | Est. `mod.rs` Lines | Workstream |
| ---: | :--- | :--- | ---: | :--- | ---: | :--- |
| 1 | `jx2-screens` | `src/host.rs` | 18,566 | `src/host/mod.rs` | ~620 | WS-B |
| 2 | `jx2-app` | `src/game_session.rs` | 10,645 | `src/game_session/mod.rs` | ~560 | WS-C |
| 3 | `jx2-ui` | `src/item_screen.rs` | 5,527 | `src/item_screen/mod.rs` | ~140 | WS-D |
| 4 | `jx2-screens` | `src/host/skill_screen.rs` | 5,048 | `src/host/skill_screen/mod.rs` | ~335 | WS-A |
| 5 | `jx2-world` | `src/world.rs` | 4,775 | `src/world/mod.rs` | ~340 | WS-E |
| 6 | `jx2-protocol` | `src/item.rs` | 4,070 | `src/item/mod.rs` | ~110 | WS-F |
| 7 | `jx2-protocol` | `src/social.rs` | 3,809 | `src/social/mod.rs` | ~110 | WS-F |
| 8 | `jx2-render` | `src/entity_pipeline.rs` | 3,460 | `src/entity_pipeline/mod.rs` | ~370 | WS-F |
| 9 | `jx2-screens` | `src/host/guild.rs` | 3,429 | `src/host/guild/mod.rs` | ~605 | WS-A |
| 10 | `jx2-screens` | `src/world_renderer.rs` | 3,156 | `src/world_renderer/mod.rs` | ~600 | WS-F |
| 11 | `jx2-world` | `src/sync.rs` | 3,134 | `src/sync/mod.rs` | ~420 | WS-E |
| 12 | `jx2-world` | `src/render_bridge.rs` | 3,050 | `src/render_bridge/mod.rs` | ~240 | WS-E |
| 13 | `jx2-render` | `src/npcres.rs` | 2,713 | `src/npcres/mod.rs` | ~360 | WS-F |
| 14 | `jx2-protocol` | `src/chat.rs` | 2,705 | `src/chat/mod.rs` | ~140 | WS-F |
| 15 | `jx2-screens` | `src/host/party.rs` | 2,371 | `src/host/party/mod.rs` | ~235 | WS-A |
| 16 | `jx2-ui` | `src/shell/mod.rs` | 2,007 | `src/shell/mod.rs` | ~680 | WS-D |
| 17 | `jx2-ui` | `src/render/draw_list.rs` | 1,520 | `src/render/draw_list/mod.rs` | ~430 | WS-D |
| 18 | `jx2-script` | `src/runtime.rs` | 1,506 | `src/runtime/mod.rs` | ~230 | WS-F |
| — | `jx2-screens` | `src/host/{trade,enhance}.rs` *(helper)* | *(dedup)* | `src/host/ui_helpers.rs` | *(shared)* | WS-A |
| | **Total** | **18 refactored files** | **81,491** | **18 folder modules** | **~6,525** | |

---

## 3. Size Targets, Documented Exceptions & Exclusions

- **Target ceiling:** Leaf submodules aim for `<= ~800–1,000` prod lines; `mod.rs` entry files stay thin (declarations, re-exports, and top-level state struct/orchestration only).
- **Documented exceptions:**
  - `crates/jx2-protocol/src/chat/tong_s2c.rs` (~1,150L): single-enum `S2cNewTongHandler` wire codec kept together for exhaustive `match` safety (see [`render-protocol-script-decomposition.md`](../evidence/render-protocol-script-decomposition.md) §1.4).
  - `crates/jx2-world/src/world/fsm.rs` (~1,040L) and `crates/jx2-world/src/sync/entity_sync.rs` (~1,090L): tight FSM / entity-sync cohesion around large single handlers.
  - `crates/jx2-screens/src/world_renderer/tests.rs` (~1,135L test-only): moved verbatim to avoid widening production visibility.
- **Excluded / Deferred files:** Recorded in [`workspace-refactoring-inventory.md`](../evidence/workspace-refactoring-inventory.md) and the per-domain evidence files (e.g., `relation.rs`, `visual_resources.rs`, `player_visual.rs`, `tree/mod.rs`, `render/renderer.rs`, `layout/engine.rs`, `fx.rs`, `mesh.rs`, `role_preview.rs`, `login.rs`, `opcode.rs`, `dispatcher.rs`, `player.rs`, `npc.rs`, `enhance.rs`, `skill_def.rs`, `missile/engine.rs`).

---

## 4. 6-Workstream Exclusive File Ownership & Parallelism Matrix

Tasks within each sequential chain execute in order; workstreams touch **disjoint files** and can run in parallel with zero merge collision once any stated prerequisite completes. Final gate `TASK-24-29` depends on all terminal tasks (`TASK-24-05, 11, 15, 16, 17, 18, 20, 21, 22, 24, 25, 26, 27, 28`).

| Workstream | Tasks | Exclusive File Ownership | Parallelism / Serialization Notes |
| :--- | :--- | :--- | :--- |
| **WS-A: `host/*` & `ui_helpers`** | `TASK-24-01..05` | `crates/jx2-screens/src/host/ui_helpers.rs`, `host/skill_screen.rs` -> `host/skill_screen/**`, `host/guild.rs` -> `host/guild/**`, `host/party.rs` -> `host/party/**`, `host/{trade,enhance}.rs` + duplicate-helper sweep across `jx2-screens/src/` | `24-01` -> `{24-02, 24-03, 24-04}` (parallel) -> `24-05`. |
| **WS-B: `host.rs` Decomposition** | `TASK-24-06..11` | `crates/jx2-screens/src/host.rs` -> `host/{mod,parity_registry,layouts,previews,tooltips_and_f4_draw,login_flow,login_input,options_menu,draw,world_lifecycle,world_panel_sync,script_commands,world_panel_openers,world_ui_scripts,world_social_scripts,input_pre_shell,input_post_shell,input_social_skill_clicks,input_storage_stall_clicks,input_shop_f4_clicks,input_viewport,tests}.rs` | Strictly sequential after `TASK-24-05`. `24-11` is Phase B (`WorldItems` grouping + close dedup). |
| **WS-C: `game_session.rs`** | `TASK-24-12..15` | `crates/jx2-app/src/game_session.rs` -> `game_session/**` | Sequential `24-12 -> 24-13 -> 24-14 -> 24-15`; parallel with all other workstreams. |
| **WS-D: `jx2-ui` Core & Item Screen** | `TASK-24-16..18` | `crates/jx2-ui/src/item_screen.rs` -> `item_screen/**` (`TASK-24-16`), `render/draw_list.rs` -> `render/draw_list/**` (`TASK-24-17`), `shell/mod.rs` -> `shell/**` (`TASK-24-18`) | All 3 disjoint and parallelizable. |
| **WS-E: `jx2-world` Simulation** | `TASK-24-19..21` | `crates/jx2-world/src/entity.rs` + `world.rs` -> `world/**` (`TASK-24-19`), `sync.rs` -> `sync/**` (`TASK-24-20`), `render_bridge.rs` -> `render_bridge/**` (`TASK-24-21`) | `24-19 -> 24-20`; `24-21` parallel; preserve `U-24-3`. |
| **WS-F: Render, Protocol & Script** | `TASK-24-22..28` | `jx2-render/src/npcres.rs` (`24-22`), `jx2-render/src/entity_pipeline.rs` (`24-23`) -> `jx2-screens/src/world_renderer.rs` (`24-24`), `jx2-protocol/src/{chat,social,item}.rs` (`24-25..27`), `jx2-script/src/runtime.rs` (`24-28`) | `24-23 -> 24-24`; all others parallelizable and disjoint from WS-A..WS-E. |
| **Integration Gate** | `TASK-24-29` | Verification-only + post-refactor addendum in `workspace-refactoring-inventory.md` | Full workspace gate after all terminal tasks land on `feat/FEAT-24-workspace-refactoring`. |

---

## 5. Behavior-Preservation Contract

1. **Zero public API breaks:** Every `pub` struct, field, enum, const, type alias, function, and crate-root re-export remains accessible at its exact pre-refactor path (e.g., all 80 `item_screen` `pub` items, all 32 `jx2_app` `game_session` re-exports, all 49 `npcres` `pub` items, all 75 `item` `pub` items, all 19 `WorldState` `pub` fields, `C2sReplyStartTrade`, `Box<S2cTongBaseInfo>`, `sync::apply_player_state_flags`).
2. **Zero feature, wire, or parity changes:** No bug fixes, no `#pragma pack(1)` layout tweaks, no shader/WGSL edits (only relative `include_str!("../shaders/*.wgsl")` path updates), no gameplay tuning, and no test-logic rewrites.
3. **Separate mechanical moves from ownership grouping:** When private fields are grouped into helper structs (e.g., `EntitySideTables`, `FrameScratch`, `AudioTransitionState`, Phase B `WorldItems` sub-structs, Phase 2 `GameSession` sub-structs), isolate that grouping cleanly from verbatim symbol relocation so diffs are auditable.
4. **No production visibility widening for tests:** Inline `#[cfg(test)] mod tests` moved to sibling `tests.rs` submodules use Rust child-module visibility (`super::*`) instead of making private helpers `pub`.

---

## 6. Tracked Unknowns

| ID | Summary | Owner | Disposition |
| :--- | :--- | :--- | :--- |
| **`U-24-1`** | Orphaned 158L `party_hud_menu` in `crates/jx2-screens/src/host/party.rs` (0 prod callers, 1 inline test) | `TASK-24-04` | Isolated in `host/party/hud_menu.rs`; retirement deferred (see [`host-submodules-and-ui-helpers.md`](../evidence/host-submodules-and-ui-helpers.md)). |
| **`U-24-2`** | `item_screen.rs` crate placement (`jx2-ui` vs higher crate) | `TASK-24-16` | **Option A recommended** (in-place `jx2-ui/src/item_screen/`); Option B deferred (see [`jx2-ui-item-screen-and-core-decomposition.md`](../evidence/jx2-ui-item-screen-and-core-decomposition.md) §2). |
| **`U-24-3`** | Bidirectional intra-crate import `jx2_world::world` ↔ `jx2_world::render_bridge` (`MissileAudioEvent` ↔ `SkillAudioCommand`/`WorldState`) | `TASK-24-19`, `TASK-24-21` | Keep both imports compatible in place; do not relocate event types during structural split (see [`jx2-world-simulation-decomposition.md`](../evidence/jx2-world-simulation-decomposition.md) §2). |
| **`U-24-4`** | `host/tests.rs` vs `106/122` integration test visibility & `open_external_url` 16L `#[cfg(test)]` seam | `TASK-24-06`, `TASK-24-11` | Preserve exact visibility via `pub(super)` re-exports (see [`screen-host-decomposition.md`](../evidence/screen-host-decomposition.md) §7). |
| **`U-24-5`** | `OfflineTradeState::pending_s2c_sync` & 3-way economy-panel reset convergence pending wire observation | `TASK-24-14` / `FEAT-15-40-02` | Preserve exact 3-mode `close_or_reset_economy_panels` matrix (see [`game-session-decomposition.md`](../evidence/game-session-decomposition.md) §7). |

---

## 7. Completion Criteria & References

1. All tasks `TASK-24-01` through `TASK-24-28` complete with scoped verification passing on their affected crates/tests (`ENGINEERING_QUALITY_GATE.md` §8).
2. **`TASK-24-29` full workspace gate** passes on `feat/FEAT-24-workspace-refactoring`:
   - `cargo nextest run --workspace` + `cargo test --workspace --doc` *(fallback: `cargo test --workspace`)*
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo fmt --all -- --check`
3. Feature review completes per [`docs/04_FEATURE_REVIEW_PROCESS.md`](../04_FEATURE_REVIEW_PROCESS.md) and awaits explicit user approval before merging into `main`.
4. Task index: [`docs/tasks/FEAT-24/INDEX.md`](../tasks/FEAT-24/INDEX.md).
