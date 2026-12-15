# TASK-23-00B: [SUBAGENT-00] Complete `jx2-ui` widget behaviors, layout engine & loader parity

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-23)
- **Branch:** feat/FEAT-23-full-legacy-parity
- **Estimate:** 5h — stop and re-plan before exceeding 7h
- **Depends on:** None
- **Evidence:** [docs/evidence/parity-audit-ui-screens-and-widgets.md](../../evidence/parity-audit-ui-screens-and-widgets.md) — section 3

## Goal
Implement the missing core `KWnd*` behaviors and layout/loader fixes in `jx2-ui` (`WndProcess`, `WndNpcView`, `WndPageSet`, multi-column `WndList`, `WndScrollPanel`, `WndRichText`, `WndDropDownList`/`WndPopupButtonMenu`/`WndTreeList`, `Trans` alpha, `Jigsaw` 9-slice, `Pos`/`Size` CSV, `Dock` Measure `TODO(FEAT-10-13)`, untyped INI loading, and update PAK order) so Stage 1 screen packages build on standard widgets.

## STOP — report back, do not improvise, if:
- Any `KWnd*` layout property in `ui.pak` conflicts with existing `layout_real_data_tests` or `real_ui_pak_tests` invariants.
- A public API change in `jx2-ui` breaks `crates/jx2-screens` without an additive default.

## Pre-flight
1. `git status` clean; on branch `feat/FEAT-23-full-legacy-parity`.
2. Confirm `cargo test -p jx2-ui --lib` passes before edits.

## Steps
### Step 1 — `crates/jx2-ui/src/{layout/model.rs,tree/mod.rs,layout/engine.rs}`
1. Register missing `WndClass` variants (`WndDropDownList`, `WndPopupButtonList`, `WndPopupButtonMenu`, `WndTreeList`, `WndTreeItem`, `WndScrollTreeList`, `WndProcessShadowMask`, `WndValueImage`, `WndShadow`, `WndFadeOutText`, `WndFlashLabeledButton`, `WndHelpButton`).
2. Parse `Pos=x,y` / `Size=w,h` CSV properties in `local_rect` (`tree/mod.rs`).
3. Implement content/9-slice/sprite `DesiredSize` Measure pass before Arrange in `LayOut_Type=Dock` (`layout/engine.rs`, resolving `TODO(FEAT-10-13)`).

Run: `cargo test -p jx2-ui --test dock_measure_tests --test layout_engine_tests`
Expect: all layout and dock measure tests pass.

### Step 2 — `crates/jx2-ui/src/widgets/{registry.rs,mod.rs,list.rs,page_set.rs,rich_text.rs,scroll.rs,image.rs,jigsaw.rs,button.rs}` & `render/draw_list.rs`
1. Wire `Behavior::Progress` (`WndProcess`), `Behavior::ModelView` (`WndNpcView`), `PageSetModel`/`UiAction::PageChanged`, multi-column `ListModel` (`NumColumn`/`ColumnFirst`), `ScrollPanel` child offset clipping, and `rich_text_spec` interactive tags.
2. Implement `WndDropDownList`, `WndPopupButtonMenu`, and `WndTreeList` models + draw emission in `draw_list.rs`.
3. Honor `Trans` alpha in `tint_of` (`widgets/image.rs`) and 9-slice `AnchorX`/`AnchorY` tiling in `draw_list.rs` (`widgets/jigsaw.rs`).

Run: `cargo test -p jx2-ui --test draw_list_tests --test scroll_tests --test tree_tests`
Expect: all widget rendering & interaction tests pass.

### Step 3 — `crates/jx2-ui/src/{shell/mod.rs,shell/loader.rs,render/sprites.rs}` & `crates/jx2-ui/tests/parity_widgets_tests.rs`
Allow `LayoutLoader::from_pak` to optionally retain `typed == 0` entries, include `shiina.pak`/`update.pak`/`update_c.pak` in `PakSpriteSource::PAK_NAMES`, wire `UiAction::PageChanged` & dynamic item/skill tooltip hook (`TODO(FEAT-14)`) in `DawnUiShell`, and add coverage in `crates/jx2-ui/tests/parity_widgets_tests.rs`.

Run: `cargo test -p jx2-ui --test parity_widgets_tests --test shell_tests`
Expect: all shell & widget parity tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-ui/src/item_screen.rs` (owned by `SUBAGENT-03`, `TASK-23-03B`).
- `crates/jx2-screens/**`, `crates/jx2-app/**`, `crates/jx2-world/**`.

## Done when
- [x] `WndProcess`, `WndPageSet`, `WndList`, `WndScrollPanel`, `WndRichText`, `WndDropDownList`, `WndPopupButtonMenu`, `WndTreeList`, `Trans`, `Jigsaw` 9-slice, and `Dock` Measure emit/handle in `DawnUiShell` & `draw_list.rs`
- [x] `TODO(FEAT-10-13)` removed from `layout/engine.rs` with passing measure tests
- [x] Test `parity_widgets_tests` passes in `crates/jx2-ui/tests/parity_widgets_tests.rs`
- [x] Scoped tests pass: `cargo test -p jx2-ui --lib`, `cargo test -p jx2-ui --test parity_widgets_tests --test dock_measure_tests --test draw_list_tests --test shell_tests --test layout_real_data_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-ui --lib --test parity_widgets_tests --test dock_measure_tests --test draw_list_tests --test shell_tests -- -D warnings`, `cargo check -p jx2-screens`, and `cargo fmt -p jx2-ui -- --check`
- [x] Sweep: `TODO(FEAT-10-13)` in `crates/` returns 0 hits

## Log (one line per work session, maximum 5)
- 2026-12-15: Completed via Swarm (`exec-2-r` / `fix-2-1b` `gemini-4-hydrogen-high`, `review-2-2` `gemini-4-neon-high` APPROVED).
