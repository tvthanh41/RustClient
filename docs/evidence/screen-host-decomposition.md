# Evidence: `ScreenHost` Decomposition (`host.rs`)

- **Source Artifact(s):**
  - `crates/jx2-screens/src/host.rs` — `899,814` bytes — SHA-256 `b04c05d2c991f89153e8876f301b01d58dfdf3bba8f35e81a0f7b3f7cd30ef1b` (`20,038` total / `18,566` prod / `1,472` cfg-test; contiguous split `L1–18582` prod vs `L18583–20038` test + `16`L `#[cfg(test)]` branch inside `open_external_url` at `L2809–2824`).
  - Related (not decomposed): `crates/jx2-screens/src/main.rs` (`1,247` prod, SHA-256 `39242f8d2052ba31d7da847c0c539a8d8bf9e45d0b0ab00f4702b0a2c17eab82`, deferred) and `crates/jx2-screens/src/script_bridge.rs` (`793` prod, SHA-256 `7307b0ed8aec9241045c7627925a93f7fa21c9e5cb26bf72527e77782698695b`, excluded).
- **Baseline Commit:** `79681bd39797fcdd40226f5d02b527ba169f97f0`
- **Date:** 2026-12-29
- **Confidence:** **Observed** (hashes, line counts, struct field inventories, existing child module census, functions `>= 150L`, ordering/drop invariants); **Derived** (estimated resulting module line counts and 10-phase dissection sizes); **Recommended** (Phase A/B module layout and characterization tests).
- **Reproduce:** `Get-FileHash -Algorithm SHA256 crates/jx2-screens/src/host.rs`; inspect `struct ScreenHost` (`L3758`), `struct WorldItems` (`L904`), `open_external_url` (`L2804–2825`), `attach_world_items` (`L4774`), `handle_input_inner` (`L5881–11731`), `reconcile_closed_world_screen` (`L11837`), `drain_shortcut_runtime_outputs` (`L12035`), `tick_with` (`L14916–15954`), `draw_list` (`L15956–16705`).
- **Used by:** `TASK-24-06` through `TASK-24-11`

---

## 1. Existing Child Module Census

`crates/jx2-screens/src/host/` contains **33** existing `.rs` child modules:
- **20** `ParityScreenModule` implementations
- **13** non-parity helper/screen modules
- **0** child modules currently contain `impl ScreenHost`

All 33 existing child modules depend on `super::*` items defined in `host.rs` (see Invariant 7).

---

## 2. Struct Field Inventories

### 2.1 `ScreenHost` (`22` fields, `host.rs:L3758–3781`, **Observed**)

1. `shell: DawnUiShell`
2. `input: InputPipeline`
3. `last_cursor: PointI`
4. `world: Option<WorldItems>`
5. `world_bootstrap: Option<WorldBootstrap>`
6. `world_vfs_override: Option<Arc<Vfs>>`
7. `game_transport: GameServerTransport` *(MUST precede `login` — see Invariant 1)*
8. `protocol_dispatcher: ProtocolDispatcher`
9. `login: Option<LoginState>`
10. `options: OptionsScreen`
11. `settings: Option<Box<dyn SettingsSink>>`
12. `audio: Option<WorldAudioDirector>`
13. `last_audio_tick_ms: Option<u32>`
14. `pak_source: Option<Rc<RefCell<PakSpriteSource>>>`
15. `shichen_names: Option<[String; 12]>`
16. `legacy_f5_assets: Option<LegacyF5Assets>`
17. `shortcut_ini_path: Option<PathBuf>`
18. `role_ui_config_path: Option<PathBuf>`
19. `shared_npc_res: std::sync::OnceLock<Arc<NpcResRegistry>>`
20. `exit_requested: bool`
21. `loading: KUiLoadingState`
22. `world_entry_loading: bool`

### 2.2 `WorldItems` (`62` fields, `host.rs:L904–967`, **Observed**)

Grouped by their Phase B target sub-struct (keeping `parity: ParityHostStates` unchanged):

| Phase B sub-struct | Fields (`62` total) |
| :--- | :--- |
| `WorldSimState` | `session`, `controller`, `router`, `tables`, `last_common_input_prompt`, `last_tick_ms`, `last_ping_sent_ms`, `last_render_frame`, `sim_clock_base`, `sim_elapsed_ms`, `last_friend_relation_epoch`, `last_master_prentice_epoch` (12) |
| `WorldMapState` | `map_runtime`, `world_map`, `map_links_by_id`, `search_catalog`, `minimap_ctrl` (`pub(crate)`), `input_pos_modal`, `world_map_search`, `world_map_tooltips`, `cached_radar_meta` (9) |
| `WorldPreviewState` | `f3_preview`, `f3_pet_preview`, `ib_preview`, `dynamic_views`, `role_resource`, `last_role_button_body_type` (6) |
| `WorldShortcutState` | `shortcuts`, `shortcuts_modified`, `initial_shortcut_bytes`, `last_automation_outcome` (4) |
| `WorldViewportState` | `camera`, `left_world_move_held`, `last_hold_move_ms`, `last_cast_rejection_notice`, `hovered_world_target`, `panel_item_tooltips` (6) |
| `WorldHudMiscState` | `sys_msg_centre`, `anti_plug`, `interactive_bar_expanded`, `role_status_show_bar_text`, `compose_progress`, `show_coat`, `switch_assist`, `combat_stance` (8) |
| `WorldEconomyUi` | `trade_ui`, `stall_ui`, `storage_ui`, `shop_ui`, `equip_shop_ui`, `offline_trade_ui`, `protect_ui`, `lock_op_ext_ui` (8) |
| `WorldSocialSkillUi` | `skill_ui`, `book_appendix_ui`, `quest_ui`, `chat_ui`, `party_ui`, `guild_ui`, `player_menu` (`pub(crate)`), `cached_chat_view` (8) |
| *(unchanged)* | `parity: ParityHostStates` (1) |

Count check: `12 + 9 + 6 + 4 + 6 + 8 + 8 + 8 + 1 = 62`.

---

## 3. Functions `>= 150` Lines (**Observed**)

Brace-depth scan of `host.rs` identifies **11 production functions `>= 150L`** (plus 2 inline test functions >= 150L: `draw_list_emits_chat_bubble_primitives_on_nearby_message` 175L and `game_transport_disconnected_clears_mount_channel_and_hides_gather_progress` 178L):

| Function | Line span | Lines |
| :--- | :---: | ---: |
| `handle_input_inner` | `L5881–11731` | 5,851 |
| `handle_world_ui_scripts` | `L13144–14726` | 1,583 |
| `tick_with` | `L14916–15954` | 1,039 |
| `apply_script_commands` | `L12192–12991` | 800 |
| `draw_list` | `L15956–16705` | 750 |
| `load_legacy_world_layouts` | `L1509–1805` | 297 |
| `handle_pre_game_keyboard_shortcut` | `L4468–4753` | 286 |
| `sync_ib_preview_and_generic_3d_views` | `L5659–5859` | 201 |
| `handle_system_and_options_actions` | `L14728–14907` | 180 |
| `draw_panel_item_tooltip_overlay` | `L1160–1316` | 157 |
| `attach_world_items` | `L4774–4925` | 152 |

### 3.1 10-Phase Dissection of `handle_input_inner` (`5,851` L)

| Phase | Responsibility | Target module (Phase A) |
| ---: | :--- | :--- |
| 1 | IME preedit snapshot & pre-shell keyboard/system intercepts | `input_pre_shell.rs` |
| 2 | Modal / login / anti-plug / `InputPos` pre-shell dispatch | `input_pre_shell.rs` |
| 3 | `initial_topmost_hit_screen_hash` capture + `shell.handle_with` | `input_pre_shell.rs` / `mod.rs` |
| 4 | Post-shell `result.closed` cascade & generic script dispatch | `input_post_shell.rs` |
| 5 | HUD / minimap / world-map / options post-shell actions | `input_post_shell.rs` |
| 6 | Social (Chat / Guild / Party / PlayerMenu) & Skill/Book (F5/QuickBar) clicks | `input_social_skill_clicks.rs` |
| 7 | Storage & Stall panel clicks | `input_storage_stall_clicks.rs` |
| 8 | Shop / EquipShop / OfflineTrade / F4 / Trade clicks | `input_shop_f4_clicks.rs` |
| 9 | World viewport hover/tooltip/drag-drop/cursor targeting | `input_viewport.rs` |
| 10 | World viewport left/right click movement, cast, NPC/object interact | `input_viewport.rs` |

---

## 4. Behavioral & Ownership Invariants (**Observed**)

1. **`ScreenHost` field drop order:** `game_transport` MUST remain declared before `login` (`host.rs:L3765–3768`) so TCP tasks abort before `BishopSession`'s Tokio `Runtime` shuts down.
2. **`attach_world_items` init order (`host.rs:L4774–4925`):** `role_ui_config_path` overrides `shortcut_ini_path`, followed immediately by `drain_shortcut_runtime_outputs()`.
3. **18-stage input-routing priority in `handle_input_inner`:**
   - Capture IME preedit snapshot **before** `shell.handle_with`.
   - Capture `initial_topmost_hit_screen_hash` **before** earlier panel handlers can close/reorder screens.
   - Pre-shell intercepts return `Option<ShellResult>` (early-return on consume); mid-pipeline click handlers return `bool` and fall through to tail phases when unconsumed.
4. **`tick_with` ordering (`host.rs:L14916–15954`):** Sync camera **before** `collect_snapshot`; run outbound C2S packet drain and 3s `SyncTime` keepalive **last**.
5. **`draw_list` 3-layer z-order (`host.rs:L15956–16705`):**
   - Layer 1: pre-shell world / HUD
   - Layer 2: shell screen stack overlay closure
   - Layer 3: post-shell tooltips, menus, world map, and drag icon
6. **Borrow-splitting discipline:** Re-borrow `self.world.as_mut()` per phase OR pass explicit split refs (`&mut self.shell, world, ...`). Never pass both `&mut self` and `world: &mut WorldItems`. Keep `make_parity_ctx(...)` as a free constructor.
7. **`super::*` re-exports in `host/mod.rs`:** Preserve visibility for all 33 existing `host/*.rs` child modules, including `open_preferred_world_screen`, `close_screen_by_hash`, `sprite_exists_in_pak`, `ParityModuleCtx`, `ParityScreenModule`, `ParityHostStates`, and `pub(crate) mod trade;`.

---

## 5. Phase A Symbol Movement Map (`host/mod.rs` + 20 Prod Submodules + `tests.rs`)

Line estimates are **Derived** from current `host.rs` spans plus module header/import overhead (`~20–40` L per file). Three large cohesive groups are pre-split so all 20 prod modules stay `<= 1,150` L:
- `world_ui_scripts.rs` splits into `world_ui_scripts.rs` (~850 L: F3/F4/F5/Map/Quest) + `world_social_scripts.rs` (~770 L: Chat/Guild/Party/NPC/Interactive/Stall).
- `input_economy_clicks.rs` splits into `input_storage_stall_clicks.rs` (~750 L) + `input_shop_f4_clicks.rs` (~470 L).
- `script_commands.rs` splits into `script_commands.rs` (~960 L) + `world_panel_openers.rs` (~320 L).

| Target file | Est. lines | Primary contents / symbols |
| :--- | ---: | :--- |
| `host/mod.rs` | ~620 | `ScreenHost`, `WorldItems`, `super::*` re-exports, thin orchestration entrypoints |
| `host/parity_registry.rs` | ~510 | `ParityHostStates`, `make_parity_ctx`, parity module dispatch table |
| `host/layouts.rs` | ~890 | `load_legacy_world_layouts`, layout hashes, PAK sprite existence helpers |
| `host/previews.rs` | ~740 | `sync_ib_preview_and_generic_3d_views`, `RolePreviewState`, dynamic 3D views |
| `host/tooltips_and_f4_draw.rs` | ~510 | `draw_panel_item_tooltip_overlay`, `PanelItemHoverKey`, F4 item overlay draw |
| `host/login_flow.rs` | ~1,120 | Login / server select / role select / connect-info state transitions |
| `host/login_input.rs` | ~1,150 | `handle_pre_game_keyboard_shortcut`, pre-game input routing |
| `host/options_menu.rs` | ~560 | `handle_system_and_options_actions`, `OptionsScreen` bridge |
| `host/draw.rs` | ~920 | `draw_list` (3-layer z-order) & draw helpers |
| `host/world_lifecycle.rs` | ~950 | `attach_world_items`, `drain_shortcut_runtime_outputs`, world teardown/loading |
| `host/world_panel_sync.rs` | ~1,060 | `tick_with` panel sync, `reconcile_closed_world_screen`, camera/keepalive hooks |
| `host/script_commands.rs` | ~960 | `apply_script_commands` & core script command handlers |
| `host/world_panel_openers.rs` | ~320 | `open_preferred_world_screen`, `close_screen_by_hash`, panel open/close helpers |
| `host/world_ui_scripts.rs` | ~850 | `handle_world_ui_scripts` slice: F3/F4/F5/Map/Quest |
| `host/world_social_scripts.rs` | ~770 | `handle_world_ui_scripts` slice: Chat/Guild/Party/NPC/Interactive/Stall |
| `host/input_pre_shell.rs` | ~1,080 | `handle_input_inner` phases 1–3 (IME snapshot, pre-shell intercepts, `Option<ShellResult>`) |
| `host/input_post_shell.rs` | ~1,120 | `handle_input_inner` phases 4–5 (`result.closed`, HUD/minimap/map/options) |
| `host/input_social_skill_clicks.rs` | ~820 | `handle_input_inner` phase 6 (Chat/Guild/Party/PlayerMenu/F5/QuickBar) |
| `host/input_storage_stall_clicks.rs` | ~750 | `handle_input_inner` phase 7 (Storage & Stall clicks) |
| `host/input_shop_f4_clicks.rs` | ~470 | `handle_input_inner` phase 8 (Shop/EquipShop/OfflineTrade/F4/Trade clicks) |
| `host/input_viewport.rs` | ~1,140 | `handle_input_inner` phases 9–10 (viewport hover/drag/move/cast/interact) |
| `host/tests.rs` | 1,456 (test) | Contiguous inline test suite moved from `host.rs:L18583–20038` |

---

## 6. Phase B Structural Refinement

1. Group the 62 `WorldItems` fields into the 8 cohesive private sub-structs listed in §2.2, keeping `parity: ParityHostStates` unchanged.
2. Unify the duplicated `result.closed` cascade with `reconcile_closed_world_screen` (`host.rs:L11837`).

---

## 7. Verification Scope & Open Unknowns

- **Integration test blast radius (Observed):** `106/122` integration test targets in `crates/jx2-screens/tests/` touch `host`.
- **Inline tests:** `15` inline tests move to `host/tests.rs`.
- **Recommended characterization tests (pre-split guardrails):**
  1. `initial_topmost_hit_screen_hash` non-fallthrough across overlapping panels.
  2. IME preedit snapshot guard taken before `shell.handle_with`.
  3. Escape layering priority order across modals/panels.

### Open Unknowns

- **`U-24-4` (owned by `TASK-24-06` / `TASK-24-11`):** Exact visibility/re-export boundary for `host/tests.rs` vs `106/122` integration test targets, and whether `open_external_url`'s 16L `#[cfg(test)]` branch (`L2809–2824`) should stay inline inside its target submodule or move behind a `#[cfg(test)]` seam.

---

## Addendum 2026-12-29 — TASK-24-06 Post-TASK-24-05 Baseline SHA-256

### Decision (TASK-24-06)
The pre-`TASK-24-06` SHA-256 of `crates/jx2-screens/src/host.rs` at `main` (`7fa2a16e`) is `21bd55b6f3cbad2d20826315e2f09d7981c085bba0d3c7d8305d31f22428be1f` (`20,039` lines via `Get-Content`), not `b04c05d2c991f89153e8876f301b01d58dfdf3bba8f35e81a0f7b3f7cd30ef1b` (`20,038` lines).

**Cause:** Two prior WS-A tasks intentionally modified `crates/jx2-screens/src/host.rs`:
- `6bd29a1c` (`TASK-24-01`): added `pub(crate) mod ui_helpers;` (+1 line).
- `eac100b3` (`TASK-24-05`): narrowed `pub(crate) mod trade;` to `mod trade;` (1 line replaced).

**Chosen option:** Accept `21bd55b6f3cbad2d20826315e2f09d7981c085bba0d3c7d8305d31f22428be1f` as the verified baseline for `TASK-24-06` and proceed with the `host.rs` -> `host/mod.rs` pivot and Phase A foundation split.

**Alternatives considered:** Halting for manual intervention on the stale pre-WS-A SHA-256 — rejected because the exact 2-line diff from `TASK-24-01`/`TASK-24-05` is verified in git history and contains no unrelated changes.

**Rationale:** The hash mismatch is solely from documented prerequisite task edits; continuing preserves the exact 20,038-line baseline plus the 1 `ui_helpers` declaration and narrowed `trade` visibility.

## Addendum 2026-12-29 — TASK-24-07 login_flow_tests Mock Lifecycle Fix

**Decision.** Allow a test-only exception for `crates/jx2-screens/tests/login_flow_tests.rs`. Both loading mocks drain client packets until shutdown with a 30-second bound. While waiting for the test to release `SyncEnd`, the first mock sends `SyncTime` every three seconds. Assert that the connect-info modal is absent before clicking `BtnRoleInfo` and retain the F3 frame assertion.

**Rationale.** The click also failed on `ab78d516`. The mock returned after reading the client's `SyncEnd`, causing EOF. The intended TASK-15-48-04 disconnect modal then intercepted the click. Slow debug PAK loads can also exceed the 15-second receive idle timeout while the test holds back `SyncEnd`.

**Alternatives.** Increasing the single-read timeout still lets the first packet close the connection. Dismissing the modal or suppressing production disconnect handling would conceal the premature EOF and weaken the test.

## Addendum 2026-12-29 — TASK-24-10 host size

**Decision.** Use approximately 2,140–2,440 lines for `host/mod.rs` after Phase A. The earlier 620-line estimate omitted retained code. At `432fb406`, `git show 432fb406:crates/jx2-screens/src/host/mod.rs` has 7,303 lines. `handle_input_inner` spans lines 1,655–6,638, leaving 2,319 lines outside the method. The six-module extraction keeps constructors, accessors, fonts and shared imports in place. `Get-Content crates/jx2-screens/src/host/mod.rs | Measure-Object` reports 2,356 lines including the final two test-module lines, with a 107-line coordinator.

## Addendum 2026-12-30 — TASK-24-11 WorldItems Grouping & Test-Only Exceptions

### Decision (TASK-24-11)
1. **WorldItems grouping:** Partition `WorldItems` verbatim per `Task-24-11.md` Step 1 into the 8 private sub-structs (`WorldSimState` 12, `WorldMapState` 9, `WorldPreviewState` 7, `WorldShortcutState` 4, `WorldViewportState` 5, `WorldHudMiscState` 7, `WorldEconomyUi` 9, `WorldSocialSkillUi` 8) plus unchanged `parity: ParityHostStates` (62/62 fields). This supersedes the earlier draft grouping in §2.2.
2. **Close reconciliation unification:** Make `pub(super) fn reconcile_closed_world_screen(&mut self, closed_hash: u32) -> ClosedPanel` the single authoritative handler for all 5 shared close hashes (`LEGACY_SELECT_SKILL_LEVEL_HASH`, `is_f5_skills_hash`, `F4_LOCK_OP_EXT_MODAL_HASH`, `F4_PROTECTION_MODAL_HASH`, `is_f4_primary_hash`), called by both `reconcile_escape_close` and `input_post_shell`. Returning a private `ClosedPanel` classification lets post-shell retain its input-only F4/shop/sort cleanup without duplicating the 5-hash cascade.
3. **Test-only exception (`item_screens_tests.rs`):** Update `crates/jx2-screens/tests/item_screens_tests.rs` (`f4_consumable_use_reconciles_server_inventory`) bag key `304` from `(0, 0, 1)` to `(0, 99, 9999)`.
   - **Alternatives considered:** Leaving `item_screens_tests.rs` untouched and deferring to a separate follow-up subtask — rejected because the scoped test suite required by `TASK-24-11` cannot pass on `main` otherwise; weakening or deleting the test — rejected.
   - **Rationale:** `TASK-22-38` (`9277d895`) intentionally admitted equippable `genre == 0` items (including `(0, 0, 1)` whose slot requirements evaluate to `Unknown != Unmet`), so the stale `(0, 0, 1)` expectation deterministically failed on `main`. Using `(0, 99, 9999)` preserves the test's client-rejected right-click zero-outbound-packet assertion and inventory reconciliation check.
4. **Test-only exception (`render_frame_perf_tests.rs`):** Set `阴影大小` from `2` to `0` for `masked_npc` and `far_npc` in `crates/jx2-screens/tests/render_frame_perf_tests.rs` (`record_world_defers_then_resolves_masked_textures`).
   - **Alternatives considered:** Bumping the 5 `tex_cache_len` assertions (`1, 2, 2, 3, 3` -> `2, 3, 3, 4, 4`) — rejected as a broader edit that mixes ground-shadow cache entries into an entity-mesh budget test.
   - **Rationale:** `TASK-23-06A` (`3111fed6`) and `TASK-07-10-04` (`41a52d4e`) wired ground shadows, which upload `SHADOW_TEX_KEY_BASE | 2` into `tex_cache` without incrementing entity mesh load attempts, deterministically offsetting the fixture's `tex_cache_len` assertions on `main`. `entity_shadow_size` filters `(1..=5)`, so `0` keeps `frame.entity_shadows` empty and preserves the test's exact non-VFX entity-budget scope.
