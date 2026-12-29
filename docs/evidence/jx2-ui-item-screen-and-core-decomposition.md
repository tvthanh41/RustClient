# Evidence: `jx2-ui` Item Screen & Core Module Decomposition

- **Source Artifact(s):**
  - `crates/jx2-ui/src/item_screen.rs` — `242,733` bytes — `6,438` total lines (`5,527` prod / `911` inline test) — SHA-256 `638a719d6fa0ec920b5025b65114f46d8804b1ab0264e68880f76276f1b54681`
  - `crates/jx2-ui/src/render/draw_list.rs` — `55,966` bytes — `1,547` total lines (`1,520` prod / `27` inline test; manual boundary `1,521` / `26`) — SHA-256 `115068e22d2732fb413d36f2c0337b4b26bb5099dac1047f623869c7884a936d`
  - `crates/jx2-ui/src/shell/mod.rs` — `87,081` bytes — `2,212` total lines (`2,007` prod / `205` inline test; manual boundary `2,008` / `204`) — SHA-256 `ddb92e0e0153d7b4f9440eec9f4fa48164efe9fe2ffedf830cede9984c3917e4`
  - Excluded / Deferred neighbors:
    - `crates/jx2-ui/src/tree/mod.rs` — `67,338` bytes — `1,764` prod — SHA-256 `5255d3949c3648db3c8e5df04bc295eaea9ffd260861cfae2152cfe46541bd82` *(Deferred)*
    - `crates/jx2-ui/src/render/renderer.rs` — `48,130` bytes — `1,107` prod — SHA-256 `d5d329c47901ce944f0b4e6f39941a5fea10df803bc5d826d0069862faef68f0` *(Excluded)*
    - `crates/jx2-ui/src/layout/engine.rs` — `39,475` bytes — `1,093` prod — SHA-256 `d4509d703c05a5a1d23145d49ed623274b79ba9b8c847f5f7e1f6994c9d2f062` *(Excluded)*
- **Baseline Commit:** `79681bd39797fcdd40226f5d02b527ba169f97f0`
- **Date:** 2026-12-29
- **Confidence:**
  - *Observed:* byte sizes, SHA-256 hashes, line counts, `pub` / `pub(crate)` item inventories, `Cargo.toml` dependencies, function sizes, and integration test target names.
  - *Derived:* per-submodule line estimates and decomposition boundaries from contiguous symbol ownership.
  - *Recommended:* `U-24-2` Option A (in-place folder module `crates/jx2-ui/src/item_screen/`).
- **Reproduce:** `git rev-parse HEAD; Get-FileHash -Algorithm SHA256 crates/jx2-ui/src/item_screen.rs,crates/jx2-ui/src/render/draw_list.rs,crates/jx2-ui/src/shell/mod.rs,crates/jx2-ui/src/tree/mod.rs,crates/jx2-ui/src/render/renderer.rs,crates/jx2-ui/src/layout/engine.rs`
- **Used by:** `TASK-24-16`, `TASK-24-17`, `TASK-24-18`

---

## 1. Large Function Inventory (`>= 150` Lines)

| File | Function | Line Count | Decomposition Target |
| :--- | :--- | ---: | :--- |
| `item_screen.rs` | `build_item_tooltip_lines` | 403 | `item_screen/tooltip.rs` |
| `item_screen.rs` | `bind_legacy_f3_widgets` | 366 | `item_screen/binding.rs` |
| `item_screen.rs` | `append_f3_tab2_pet_info` | 327 | `item_screen/f3_tab2_pet.rs` |
| `item_screen.rs` | `append_f3_tab1_base_info` | 270 | `item_screen/f3_tab1_base.rs` |
| `item_screen.rs` | `append_f3_legacy_text_attrs` | 263 | `item_screen/f3_tab0.rs` |
| `item_screen.rs` | `append_f3_tab3_master_prentice_info` | 255 | `item_screen/f3_tab3_4_social.rs` |
| `item_screen.rs` | `compose_legacy_f3_layout` | 216 | `item_screen/layouts.rs` |
| `item_screen.rs` | `handle_input` | 207 | `item_screen/controller.rs` |
| `item_screen.rs` | `append_f3_stat_allocation` | 205 | `item_screen/stat_alloc.rs` |
| `item_screen.rs` | `draw_f4_overlay` | 185 | `item_screen/controller.rs` |
| `item_screen.rs` | `bind_legacy_f4_widgets` | 159 | `item_screen/binding.rs` |
| `render/draw_list.rs` | `emit_widget` | 511 | `render/draw_list/emit.rs` |
| `shell/mod.rs` | `handle_with` | 301 | `shell/dispatch.rs` |

*Note:* Minor 1-line variance between automated and manual test-block boundary counts in `render/draw_list.rs` (`1,520/27` vs `1,521/26`) and `shell/mod.rs` (`2,007/205` vs `2,008/204`) stems from whether the `#[cfg(test)]` attribute line itself is tallied as prod or test.

---

## 2. Crate-Boundary Evaluation (`U-24-2`)

| Option | Design | Cargo.toml Churn | Caller Edits | Risk / Verdict |
| :--- | :--- | :--- | :--- | :--- |
| **Option A (Recommended)** | In-place folder module `crates/jx2-ui/src/item_screen/` | 0 | 0 across 55 caller files | Keeps exact `jx2_ui::item_screen::*` and `jx2_ui::*` paths intact; avoids reverse dev-dependency cycles that would pull `jx2-screens` into `jx2-app` tests. **Selected for `TASK-24-16`.** |
| **Option B (Deferred)** | Move F3/F4 screen code out of `jx2-ui` into a higher crate | Workspace + downstream manifests | 55+ caller files | Premature while `crates/jx2-ui/Cargo.toml` still carries domain deps (`jx2-app` at L16 for `InputEvent`, `jx2-combat` at L18 via `widgets/quickbar.rs`, `jx2-item` at L19). Revisit only in a dedicated crate-layering RFC. |

---

## 3. Public & Crate-Internal API Surface to Preserve

### 3.1 `item_screen` Top-Level `pub` Items (80 total)

- **69 items** are re-exported at the crate root in `crates/jx2-ui/src/lib.rs` (`pub mod item_screen;` at L117, `pub use item_screen::{ ... };` at L135). All 69 must remain re-exported verbatim via `item_screen/mod.rs`.
- **11 items** are accessed **only** through `jx2_ui::item_screen::*` (must stay `pub` in `item_screen/mod.rs`):
  1. `SCRIPT_F3_LEVEL_UP` (`"__jx2_f3_level_up"`)
  2. `SCRIPT_F3_LEVEL_UP_FAIR` (`"__jx2_f3_level_up_fair"`)
  3. `SCRIPT_F3_OPEN_LEFT_PEARL` (`"__jx2_f3_open_left_pearl"`)
  4. `SCRIPT_F3_OPEN_ATTR2` (`"__jx2_f3_open_attr2"`)
  5. `SCRIPT_F3_CLOSE_ATTR2` (`"__jx2_f3_close_attr2"`)
  6. `SCRIPT_F3_PET_ACTION_PREFIX` (`"__jx2_f3_pet_action:"`)
  7. `SCRIPT_F3_MP_CREATE_TASK` (`"__jx2_f3_mp_create_task"`)
  8. `SCRIPT_F3_MP_CHANGE_WORDS` (`"__jx2_f3_mp_change_words"`)
  9. `format_vietnamese_price`
  10. `split_affix_rich_text`
  11. `f3_tab2_pet_button_rects`
- **`pub(crate)` items (5 prod + 2 test-only):**
  - `INVENTORY_GRID_COLS`, `INVENTORY_GRID_ROWS`, `EXT_BAG_BASE_ROW`
  - `equipment_slot_rect`, `topmost_item_screen`
  - `#[cfg(test)] pub(crate) inventory_cell_rect`, `inventory_cell_at`

### 3.2 `render/draw_list` & `shell`

- `render/draw_list/mod.rs` preserves every existing `pub` / `pub(crate)` export (`SpriteKey`, `UiQuad`, `UiTextCmd`, `UiCooldownSweep`, `cooldown_sweep_fan_points`, `ExternalTextureId`, `F3_PAPERDOLL_TEXTURE_ID`, `F3_PET_VIEW_TEXTURE_ID`, `IB_PREVIEW_TEXTURE_ID`, `DYNAMIC_VIEW_TEXTURE_ID_BASE`, `DrawItem`, `DrawStats`, `DrawList`, `append_matrix_cells`, `append_scroll_thumb`, `append_list_rows`, `append_edit_overlay`, `append_solid_box`, `append_tooltip`, `append_open_popups`, `TextMetricsMeasurer`, `rich_text_layout_options`, `rich_text_vertical_offset`, `build_draw_list_at`, `build_draw_list_with_inline_pics`, `build_draw_list`, `collect_sprite_keys`).
- `shell/mod.rs` preserves every existing `pub` export (`DEFAULT_CHAR_WIDTH`, `ScreenLayer`, `TooltipContext`, `DynamicTooltipFn`, `PageSetBinding`, `OpenScreen`, `ShellResult`, `DawnUiShell`, `handle_with`, `draw_list_with_overlays`).

---

## 4. Symbol Movement Maps (Derived Line Estimates)

### 4.1 `crates/jx2-ui/src/item_screen/` (`TASK-24-16`)

| New File | Est. Lines | Primary Owned Symbols / Responsibility |
| :--- | ---: | :--- |
| `mod.rs` | ~140 | Module declarations, `pub use` re-exports preserving all 80 `pub` + 5 `pub(crate)` items, hash predicates (`is_f3_screen_hash`, `is_f4_screen_hash`, `is_f4_primary_hash`) if not placed in `constants.rs`. |
| `constants.rs` | ~120 | `F3_EQUIPMENT_HASH`, `F4_INVENTORY_HASH`, `LEGACY_F3_*_HASH`, `LEGACY_F4_*_HASH`, `LEGACY_PROMPT_HASH`, all `SCRIPT_F3_*` / `SCRIPT_F4_*` constants, `INVENTORY_GRID_COLS`, `INVENTORY_GRID_ROWS`, `EXT_BAG_BASE_ROW`, `DEFAULT_STAT_CAP`, `FATIGUE_LOCK_SECS`. |
| `layouts.rs` | ~360 | `item_screen_layouts`, `compose_legacy_f3_layout`, `prepare_legacy_f4_layout`. |
| `binding.rs` | ~630 | `set_f3_attr2_open`, `bind_legacy_f3_widgets`, `bind_legacy_f4_widgets`, `bind_legacy_f4_sort_prompt`, `bind_legacy_f4_lock_op_widgets`. |
| `geometry.rs` | ~370 | `equipment_slot_rect`, `topmost_item_screen`, `f3_paperdoll_rect`, `f3_pet_view_rect`, inventory/ext-bag slot geometry, plus small co-located `#[cfg(test)]` helpers (`inventory_cell_rect`, `inventory_cell_at`). |
| `stat_alloc.rs` | ~520 | `StatAllocationAction`, `StatAllocationDraft`, `append_f3_stat_allocation`, stat-draft mutation/apply helpers. |
| `tooltip.rs` | ~730 | `TooltipSpan`, `TooltipLine`, `ItemTooltipInput`, `build_item_tooltip_lines`, `measure_tooltip_lines_size`, `draw_item_tooltip_lines`, `format_vietnamese_price`, `split_affix_rich_text`, `split_affix_rich_text_spans`, plus small co-located `#[cfg(test)]` helper. |
| `f3_tab0.rs` | ~470 | `append_f3_legacy_text_attrs` and F3 Tab 0 equipment/attribute overlay drawing. |
| `f3_tab1_base.rs` | ~330 | `append_f3_tab1_base_info` and Tab 1 base-info rendering helpers. |
| `f3_tab2_pet.rs` | ~440 | `append_f3_tab2_pet_info`, `f3_tab2_pet_button_rects`, pet panel overlay logic. |
| `f3_tab3_4_social.rs` | ~340 | `append_f3_tab3_master_prentice_info` and Tab 4 marriage overlay helpers. |
| `controller.rs` | ~680 | `ItemScreenInput`, `ItemScreenController`, `handle_input`, `draw_f4_overlay`, top-level F3/F4 overlay orchestration. |
| `tests.rs` | ~880 *(test)* | Inline `mod tests` block from `item_screen.rs`. Keep 3 scattered small `#[cfg(test)]` helpers inside `tooltip.rs` and `geometry.rs` so test-only visibility stays narrow. |

### 4.2 `crates/jx2-ui/src/render/draw_list/` (`TASK-24-17`)

| New File | Est. Lines | Primary Owned Symbols / Responsibility |
| :--- | ---: | :--- |
| `mod.rs` | ~430 | `SpriteKey`, `UiQuad`, `UiTextCmd`, `UiCooldownSweep`, `cooldown_sweep_fan_points`, `ExternalTextureId` constants, `DrawItem`, `DrawStats`, `DrawList`, `build_draw_list*`, `collect_sprite_keys`, small inline tests. |
| `overlays.rs` | ~460 | `append_matrix_cells`, `append_scroll_thumb`, `append_list_rows`, `append_edit_overlay`, `append_solid_box`, `append_tooltip`, `append_open_popups`. |
| `emit.rs` | ~540 | `TextMetricsMeasurer`, `rich_text_layout_options`, `rich_text_vertical_offset`, `emit_widget` and its helper routines split by widget class while preserving dispatch order. |

### 4.3 `crates/jx2-ui/src/shell/` (`TASK-24-18`)

| New File | Est. Lines | Primary Owned Symbols / Responsibility |
| :--- | ---: | :--- |
| `mod.rs` | ~680 | `DEFAULT_CHAR_WIDTH`, `ScreenLayer`, `TooltipContext`, `DynamicTooltipFn`, `PageSetBinding`, `ShellResult`, `DawnUiShell` struct & core lifecycle/window/layer management, `refresh_cursor`. |
| `screen.rs` | ~280 | `OpenScreen` struct and its widget/binding/state methods. |
| `dispatch.rs` | ~580 | `handle_with` and input routing (Esc, popup preemption, mouse hover/click, drag-drop, focus transitions). |
| `draw.rs` | ~160 | `draw_list_with_overlays` and overlay/tooltip composition. |
| `tests.rs` | ~205 *(test)* | Inline `mod tests` block extracted from `shell/mod.rs`. |

---

## 5. Behavior-Preservation Invariants

1. **Tooltip z-order:** Item tooltips are emitted **after** `shell.draw_list_with_overlays` so tooltips always render on top of open screens and popups.
2. **Tooltip section ordering:** `build_item_tooltip_lines` section sequence (title, base props, requirements, affixes, set/bagua, price/hints) must remain byte-for-byte identical.
3. **F3 layout composition:** `compose_legacy_f3_layout` must preserve `MainHead` parenting and the top-frame button tail reorder (controls draw order and hit-test priority).
4. **F3 widget binding order:** `bind_legacy_f3_widgets` must preserve `TabPage_4` `Strentch=1` clamp, missing-sprite stripping via `sprite_exists`, and invoking `set_f3_attr2_open` **at the end**.
5. **F4 widget binding:** `bind_legacy_f4_widgets` must keep `HaveBgColor=0`.
6. **Input interception order:** `handle_input` must keep Shift-bulk actions **pre-shell** and Attr2 panel intercept order unchanged.
7. **`emit_widget` class dispatch:** `is_sprite_class(&widget.class)` must continue to **fall through** after emitting the sprite quad, whereas `Progress`, `ModelView`, `EffectView`, and model branches retain early-return semantics.
8. **`shell::handle_with` arbitration:** Preserve `had_edit_focus` Escape guard (Esc clears edit focus without closing the screen), popup preemption, B7b `MouseMove` hover sync, and B5a `refresh_cursor()` call points.

---

## 6. Scoped Verification Test Targets

- **`jx2-ui` (36 targets):** `button_tests`, `combat_quickbar_ui_tests`, `dock_measure_tests`, `drag_drop_tests`, `draw_list_tests`, `edit_ime_tests`, `edit_tests`, `hit_test_alloc_tests`, `hit_test_tests`, `ini_tests`, `item_screen_geometry_tests`, `item_tooltip_tests`, `kwnd_class_registry_tests`, `kwnd_framework_tests`, `layout_engine_tests`, `layout_real_data_tests`, `model_view_widget_tests`, `parity_invariants_tests`, `parity_widgets_tests`, `popup_zorder_tests`, `real_ui_pak_tests`, `render_f3_f4_f5_demo`, `render_real_tests`, `rich_text_inline_pic_tests`, `rich_text_link_hit_test_tests`, `script_action_tests`, `scroll_tests`, `shell_resize_tests`, `shell_tests`, `sprite_atlas_dirty_rect_tests`, `tooltip_parity_tests`, `tooltip_tests`, `tree_tests`, `untyped_layout_loader_tests`, `widgets_real_tests`, `window_drag_tests` *(scope each task to its crate/affected tests per `ENGINEERING_QUALITY_GATE.md` §8)*.
- **`jx2-app` item integration tests:** `item_ui_integration_tests`, `item_equipment_effects_tests`.
- **`jx2-screens` downstream tests (34 key UI/item/shell targets):** `f3_character_sheet_tests`, `f3_paperdoll_tests`, `f3_secondary_tabs_tests`, `f3_stat_allocation_tests`, `item_hover_across_panels_tests`, `item_lock_op_modal_tests`, `item_screen_ext_bag_tests`, `item_screen_help_and_weight_tests`, `item_screens_tests`, `hud_resolution_anchoring_tests`, `hud_zorder_layering_tests`, `screen_host_tests`, `screen_layout_geometry_tests`, `script_bridge_tests`, `shop_screen_tests`, `storage_screen_tests`, `storage_separate_modal_tests`, `trade_screen_tests`, `stall_screen_tests`, `equip_shop_screen_tests`, `ib_shop_screen_tests`, `offline_trade_screen_tests`, `economy_legacy_interactions_tests`, `economy_legacy_skin_tests`, `skill_screen_tests`, `skill_screen_parity_tests`, `skill_bar_hud_tests`, `skill_cooldown_sweep_tests`, `quickbar_expand_lock_tests`, `quickbar_item_icons_tests`, `npc_dialog_layout_scroll_tests`, `npc_dialog_screen_tests`, `role_status_hud_tests`, `role_status_parity_tests`.
