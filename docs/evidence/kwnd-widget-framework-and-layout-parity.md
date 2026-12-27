# Evidence: `KWnd*` Widget Framework, Scroll/Popup/Tooltip Parity & Layout Loader Audit

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `represent3.dll`; `data/ui.pak` — SHA-256 `be00f3ec6cd1674b59cb5860e2f3169358ef3ae92d48e407a7fa7438d9f7444e` (491 entries: 221 typed / 270 untyped-or-config); workspace HEAD `9dc5a6b` on `feat/FEAT-23-full-legacy-parity` (zero Rust drift from `5d01fb7`)
- **Date:** 2026-12-16
- **Confidence:** observed (PE RTTI census across all `57` `KWnd*` classes + `objdump`/Ghidra disassembly of `z_unpacked.exe` & `represent3.dll`, `ui.pak` 491-entry audit, source scan across `crates/jx2-ui` and `crates/jx2-screens`); derived (`14 + 2 + 4 + 16 + 21 = 57` partition and 3-way split of the 21 unimplemented classes); inferred (none without explicit `U-` marker)
- **Reproduce:**
  - `KWnd*` RTTI scan: search `\.\?AV(KWnd[A-Za-z0-9_]+)@@` in `z_unpacked.exe` (`57` matches) and cross-reference vtables/constructors/`Init`/`WndProc`/`PaintWindow`/`Breathe`.
  - Disassembly proofs: `objdump -d -M intel --start-address=<va_start> --stop-address=<va_stop> C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (VAs in §1–§4); inspect `represent3.dll` 2D UI `D3DRS_DESTBLEND` state usage (§5).
  - PAK & loader audit: parse all `491` `ui.pak` entries against `LayoutLoader::from_pak` (`crates/jx2-ui/src/shell/loader.rs:50-81`) and `load_all_layouts_from_pak` (`crates/jx2-ui/src/layout/loader.rs:28-44`).
  - Source census: scan `crates/jx2-ui/src/{layout/model.rs,widgets/registry.rs,widgets/scroll.rs,widgets/tooltip.rs,widgets/menus.rs,render/draw_list.rs,render/renderer.rs,shell/mod.rs,shell/loader.rs}` and `crates/jx2-screens/src/**`.
- **Used by:** R-05B, TASK-10-15-01, TASK-10-15-02, TASK-10-15-03, TASK-10-15-04, TASK-10-16, TASK-10-17-01, TASK-10-17-02, TASK-10-18-01, TASK-10-18-02

---

## 1. Complete 57-Class `KWnd*` RTTI Vtable/Method Census & Disjoint Partition

All `57` legacy `KWnd*` RTTI classes in `z_unpacked.exe` partition cleanly and disjointly into `14 + 2 + 4 + 16 + 21 = 57`:

| Bucket | Count | Meaning | Output Task |
| :--- | ---: | :--- | :--- |
| Wired end-to-end | 14 | Declared in `jx2-ui` and used in `jx2-screens` production layouts | — |
| Wired in `jx2-ui` draw list | 2 | Implemented in `jx2-ui` renderer (`KWndJigsaw` missing `"WndJigsaw"` alias; `KWndFlashLabeledButton`) | `TASK-10-18` (alias) |
| Aliased / incomplete | 4 | Present as `WndClass` variants but missing core legacy behavior (Claim 2) | `TASK-10-15` |
| Declared, FEAT-23 models/render, 0 `jx2-screens` callers | 16 | Models & rendering exist in `jx2-ui`; missing auto-scrollbar binding / `WndValueImage` setter / tab wiring / popup z-order | `TASK-10-15`, `TASK-10-16` |
| Unimplemented (`WndClass::Unknown(_)` → `Behavior::Window`) | 21 | 5 internal non-widget/ActiveX + 3 3D/effect (`R-15A/B`) + 13 pure 2D widgets | `TASK-10-18` (13 2D; exclude 5 internal + 3 3D) |

### 1.1 Full 57-Class Census

Method columns (`vt`, `Init`, `WndProc`, `PaintWindow`, `Breathe`) list verified VA anchors from the RTTI/vtable/method pass; `—` marks slots not separately disassembled for that class in this pass (class confirmed via RTTI vtable).

| # | `KWnd*` Class | `vt` / `Init` / `WndProc` / `PaintWindow` / `Breathe` (verified VAs) | Bucket | Rust `WndClass` / `Behavior` | Notes |
| ---: | :--- | :--- | :--- | :--- | :--- |
| 1 | `KWndWindow` | `vt 0x008FB6D0`; `AutoAlignAxis 0x00639f90`; `Init 0x0063a840`; `SetPosition 0x0063a6d0` | Wired (14) | `WndWindow` / `Window` | Root container, `Moveable`, `AutoAglin` |
| 2 | `KWndButton` | — | Wired (14) | `WndButton` / `Button` | 4-state button |
| 3 | `KWndLabeledButton` | — | Wired (14) | `WndLabeledButton` (`WndLabeledBtn`) / `Button` | Labeled button (both INI spellings) |
| 4 | `KWndPureTextBtn` | — | Wired (14) | `WndPureTextBtn` / `Button` | Text-only button |
| 5 | `KWndText` | `SetText 0x00689ff0`; `PaintWindow 0x0068b190` | Wired (14) | `WndText` / `Text` | Base text paint target of `KWndFadeOutText` |
| 6 | `KWndPrefixText` | — | Wired (14) | `WndPrefixText` / `PrefixText` | `$PrefixText` + `$Text` |
| 7 | `KWndImage` | `Init 0x00690f06..0x00690f8e`; `PtInWindow 0x00691230..0x0069129d`; `PaintWindow 0x00691370..0x00691469` | Wired (14) | `WndImage` / `Image` | `Trans != 0` pixel-alpha hit-test (`PtInWindow`) unwired |
| 8 | `KWndImageBg` | — | Wired (14) | `WndImageBg` / `Image` | Static background image |
| 9 | `KWndMovingImage` | — | Wired (14) | `WndMovingImage` / `MovingImage` | `_ImageNN` + `_ImageSpeed` |
| 10 | `KWndEdit` | — | Wired (14) | `WndEdit` / `Edit` | Caret, selection, IME, `MaxLen`/`Password` |
| 11 | `KWndScrollBar` | ctor `0x00717100..0x00717199`; `Init 0x007171c0..0x00717394`; `SetSlideBtnPos 0x00717020..0x007170db`; `SetValueRange 0x00717740..0x007177be` | Wired (14) | `WndScrollBar` / `ScrollBar` | Embedded `m_SlideBtn` at `+0x1b0`; `AutoHideSlideButton` default `1` |
| 12 | `KWndObjectBox` | — | Wired (14) | `WndObjectBox` / `ObjectGrid` | Single item/skill slot |
| 13 | `KWndObjectMatrix` | — | Wired (14) | `WndObjectMatrix` / `ObjectGrid` | Item grid (`MatrixGeometry`); needs cell-aware tooltip context |
| 14 | `KWndRoomMatrix` | — | Wired (14) | `WndRoomMatrix` / `ObjectGrid` | Room/storage grid |
| 15 | `KWndJigsaw` | — | Draw-list wired (2) | `Jigsaw` / `Jigsaw` | Missing `"WndJigsaw"` alias in `WndClass::from_name`; 9-slice & `Segment` done |
| 16 | `KWndFlashLabeledButton` | — | Draw-list wired (2) | `WndFlashLabeledButton` / `Button` | `Flash` / `_FlashSpeed` alternation in `draw_list.rs:940-961` |
| 17 | `KWndScrollPanel` | `WndProc 0x00796f50` (`WM_MOUSEWHEEL 0x20a -> 0x00796d80`, `WND_N_SCORLLBAR_POS_CHANGED 0x5c9 -> 0x00796dd0`) | Aliased/incomplete (4) | `WndScrollPanel` / `ScrollPanel` | `scroll_panel_spec` & `ScrollInteraction::bind` have 0 prod callers; wheel/drag/auto-scrollbar unwired |
| 18 | `KWndFadeOutText` | `PaintWindow 0x00761f70` (tail-jumps `KWndText::PaintWindow 0x0068b190`) | Aliased/incomplete (4) | `WndFadeOutText` / `Text` | Timed clear via `SetText("")` (`0x00689ff0`), **not** alpha fade (§2.2) |
| 19 | `KWndImageEffect` | `Init 0x0077f3d0 -> KWndImage::Init`; update `0x0077f3f0`; `PaintWindow = KWndImage::PaintWindow 0x00691370` | Aliased/incomplete (4) | `WndImageEffect` / `Image` | Timed auto-hide (`Hide()` after duration), **not** custom blend (§2.3) |
| 20 | `KWndHelpButton` | `Init 0x0074f7b0` (reads `"Script"` `0x00898e28` into `[+0x22c]`) | Aliased/incomplete (4) | `WndHelpButton` / `Button` | Help script property path unwired (§2.4) |
| 21 | `KWndProcess` | — | Declared / 0 callers (16) | `WndProcess` / `Progress` | Model + draw (`progress.rs`, `draw_list.rs:789-872`); 0 prod callers |
| 22 | `KWndProcessShadowMask` | — | Declared / 0 callers (16) | `WndProcessShadowMask` / `Progress` | Draw (`draw_list.rs:830-850`); 0 prod callers |
| 23 | `KWndNpcView` | — | Declared / 0 callers (16) | `WndNpcView` / `ModelView` | Model/draw (`model_view.rs`, `draw_list.rs:999-1025`); 3D GPU preview deferred `R-15B` |
| 24 | `KWndList` | — | Declared / 0 callers (16) | `WndList` / `List` | `ListModel` + draw (`draw_list.rs:1028-1047`); 0 prod callers, no auto-scrollbar binding |
| 25 | `KWndList2` | — | Declared / 0 callers (16) | `WndList2` / `List` | Same as `KWndList` |
| 26 | `KWndList3` | — | Declared / 0 callers (16) | `WndList3` / `List` | Same as `KWndList` |
| 27 | `KWndDropDownList` | `0x007880f0` | Declared / 0 callers (16) | `WndDropDownList` / `List` | `DropDownListModel` + inline draw (`draw_list.rs:1049-1132`); popup z-order/clipping bug (§3) |
| 28 | `KWndPopupButtonMenu` | `0x0075a4c0` | Declared / 0 callers (16) | `WndPopupButtonMenu` / `List` | `PopupButtonMenuModel` + inline draw (`draw_list.rs:1134-1178`); popup z-order/clipping bug (§3) |
| 29 | `KWndPopupButtonList` | — | Declared / 0 callers (16) | `WndPopupButtonList` / `List` | Same model/draw as `KWndPopupButtonMenu` |
| 30 | `KWndTreeList` | — | Declared / 0 callers (16) | `WndTreeList` / `List` | `TreeListModel` + draw (`draw_list.rs:1180-1222`); 0 prod callers, no auto-scrollbar binding |
| 31 | `KWndScrollTreeList` | `Init 0x0076d779` (creates `"%s_Scroll"` `0x0089b948`) | Declared / 0 callers (16) | `WndScrollTreeList` / `List` | Same model/draw; 0 prod callers, no auto-scrollbar binding |
| 32 | `KWndTreeItem` | — | Declared / 0 callers (16) | `WndTreeItem` / `List` | Draw (`draw_list.rs:1199-1221`); 0 prod callers |
| 33 | `KWndPageSet` | — | Declared / 0 callers (16) | `WndPageSet` / `PageSet` | `PageSetModel` + `route_actions(PageChanged)` wired in shell; 0 prod callers (`0/3,705` in `ui.pak`, `U15`) |
| 34 | `KWndPage` | — | Declared / 0 callers (16) | `WndPage` / `Page` | Same; 0 prod callers (`U15`) |
| 35 | `KWndValueImage` | — | Declared / 0 callers (16) | `WndValueImage` / `Image` | `image_spec` reads `Value`/`Frame`; missing `OpenScreen::set_value_image_frame` setter |
| 36 | `KWndShadow` | `0x00737e60` | Declared / 0 callers (16) | `WndShadow` / `Image` | SOLID tinted quad fallback (`draw_list.rs:972-995`); 0 prod callers |
| 37 | `KWndTypeManager` | — | Unimplemented — internal (5) | `Unknown("KWndTypeManager")` / `Window` | Class registration infrastructure; not a widget |
| 38 | `KWndHelpCenterData` | — | Unimplemented — internal (5) | `Unknown("KWndHelpCenterData")` / `Window` | Help center data store; not a widget |
| 39 | `KWndDefaultHelpResponder` | — | Unimplemented — internal (5) | `Unknown("KWndDefaultHelpResponder")` / `Window` | Help callback responder; not a widget |
| 40 | `KWndMsgPeeker` | — | Unimplemented — internal (5) | `Unknown("KWndMsgPeeker")` / `Window` | Message peeker infrastructure; not a widget |
| 41 | `KWndIE` | — | Unimplemented — internal (5) | `Unknown("KWndIE")` / `Window` | ActiveX/IE embedded control; non-2D-widget |
| 42 | `KWndModel` | — | Unimplemented — 3D/effect (3) | `Unknown("KWndModel")` / `Window` | 3D model preview; deferred to `R-15B` |
| 43 | `KWndModel_Dice` | — | Unimplemented — 3D/effect (3) | `Unknown("KWndModel_Dice")` / `Window` | 3D dice model preview; deferred to `R-15B` |
| 44 | `KWndEffect` | `0x00761a80` (`RU_T_3D_EFFECT 0x0d`) | Unimplemented — 3D/effect (3) | `Unknown("KWndEffect")` / `Window` | 3D effect widget; deferred to `R-15A/B` |
| 45 | `KWndButtonList` | — | Unimplemented — 2D widget (13) | `Unknown("KWndButtonList")` / `Window` | Pure 2D widget (`TASK-10-18`) |
| 46 | `KWndStackList` | — | Unimplemented — 2D widget (13) | `Unknown("KWndStackList")` / `Window` | Pure 2D widget (`TASK-10-18`) |
| 47 | `KWndListTong` | — | Unimplemented — 2D widget (13) | `Unknown("KWndListTong")` / `Window` | Pure 2D widget (`TASK-10-18`) |
| 48 | `KWndMessageListBox` | — | Unimplemented — 2D widget (13) | `Unknown("KWndMessageListBox")` / `Window` | Pure 2D widget (`TASK-10-18`) |
| 49 | `KWndShadowMaskValueImage` | — | Unimplemented — 2D widget (13) | `Unknown("KWndShadowMaskValueImage")` / `Window` | Pure 2D widget (`TASK-10-18`) |
| 50 | `KWndPicFrameShadow` | — | Unimplemented — 2D widget (13) | `Unknown("KWndPicFrameShadow")` / `Window` | Pure 2D widget (`TASK-10-18`) |
| 51 | `KWndShowAnimate` | — | Unimplemented — 2D widget (13) | `Unknown("KWndShowAnimate")` / `Window` | Pure 2D widget (`TASK-10-18`) |
| 52 | `KWndPrefixText32` | — | Unimplemented — 2D widget (13) | `Unknown("KWndPrefixText32")` / `Window` | Pure 2D widget (`TASK-10-18`) |
| 53 | `KWndImage_Piece` | — | Unimplemented — 2D widget (13) | `Unknown("KWndImage_Piece")` / `Window` | Pure 2D widget (`TASK-10-18`) |
| 54 | `KWndInvisibleBoundaryImage` | — | Unimplemented — 2D widget (13) | `Unknown("KWndInvisibleBoundaryImage")` / `Window` | Pure 2D widget (`TASK-10-18`) |
| 55 | `KWndChessBoard` | — | Unimplemented — 2D widget (13) | `Unknown("KWndChessBoard")` / `Window` | Pure 2D widget (`TASK-10-18`) |
| 56 | `KWndChessInfo` | — | Unimplemented — 2D widget (13) | `Unknown("KWndChessInfo")` / `Window` | Pure 2D widget (`TASK-10-18`) |
| 57 | `KWndJigsawSingle` | — | Unimplemented — 2D widget (13) | `Unknown("KWndJigsawSingle")` / `Window` | Pure 2D widget (`TASK-10-18`) |

---

## 2. Framework Behavior Proofs (Claim 2 Legacy Corrections)

### 2.1 `KWndScrollPanel::WndProc` (`0x00796f50`)
- Handles `WM_MOUSEWHEEL` (`0x020a`) via `0x00796d80` and `WND_N_SCORLLBAR_POS_CHANGED` (`0x05c9`) via `0x00796dd0`.
- Rust gap:
  - `scroll_panel_spec` (`crates/jx2-ui/src/widgets/scroll.rs:364`) and `ScrollInteraction::bind` (`:419`) have `0` production callers (`bind` is only called internally by `set_range` at `:486` and tests; `DawnUiShell` only calls `rebind`, which binds each bar `target: bar`).
  - `ScrollInteraction::handle` (`:685`) handles `UiEvent::Wheel` only against bound bars/targets; a wheel over a `WndScrollPanel` (or a `WndList*`/`WndScrollTreeList` with sibling/parent `_Scroll` bar) is never routed when no explicit binding exists.
  - `UiTree::compute_geometry` (`crates/jx2-ui/src/tree/mod.rs:628-631`) and `reflow_subtree` (`:572-574`) already translate `WndScrollPanel` children by `scroll_offset`, and `class_clips` (`:1502-1515`) clips them. The missing seam is auto-binding panels/lists/trees to their sibling/parent scrollbars and wiring `WheelDelta` + drag through `scroll_panel_spec`.

### 2.2 `KWndFadeOutText::PaintWindow` (`0x00761f70`)
- Legacy behavior: checks `start_ms + duration_ms < now` via `_time64` (`0x006222c0`); once elapsed, calls `SetText("")` (`0x00689ff0`) and then tail-jumps to `KWndText::PaintWindow` (`0x0068b190`).
- **Correction:** `KWndFadeOutText` does **not** fade alpha (so `UiTextCmd.color: [u8; 3]` is not a blocker). It is a **timed text clear** (`FadeOutTextState` timer that clears text after duration, ticked from `DawnUiShell::tick`).

### 2.3 `KWndImageEffect` (`0x0077f3d0..0x0077f450`)
- `Init` (`0x0077f3d0`) delegates to `KWndImage::Init`; `PaintWindow` is `KWndImage::PaintWindow` (`0x00691370`); update (`0x0077f3f0`) checks `_time64 - start > duration => Hide()`.
- **Correction:** `KWndImageEffect` is a **timed auto-hide wrapper**, not a custom additive/blend shader. Rust needs `ImageEffectState` timed hide ticked in `DawnUiShell::tick`.

### 2.4 `KWndHelpButton::Init` (`0x0074f7b0`)
- Reads `"Script"` (`0x00898e28`) into `[+0x22c]`. Rust `button_spec` already parses `Script`, but `WndHelpButton` currently aliases to plain button without exposing the dedicated help-script behavior path.

### 2.5 `KWndImage::PtInWindow` (`0x00691230..0x0069129d`)
- Tests bit `0x1` of `m_Style` (`0x00691266: test $0x1, %cl`, set in `KWndImage::Init` `0x00690f14..0x00690f35` when `Trans != 0`) and delegates to `g_pRepresentShell` `vtable +0x40` (`0x00691283`) for pixel-alpha hit-testing.
- Rust `ImageSpec::trans` (`crates/jx2-ui/src/widgets/image.rs:28, 163`) is populated from `Trans != 0` but has **0 production readers** (confirmed via source scan). Pixel-alpha hit-testing needs to wire through `UiTree` hit-testing (e.g. via `SpriteDimensions` / pixel sampler).

### 2.6 `KWndShadow` (`0x00737e60`)
- Legacy shadow widget; Rust `draw_list.rs:972-995` renders a SOLID tinted quad fallback (`Color`, `Alpha`/`Trans`, default alpha 128), but `WndShadow` has 0 callers in `jx2-screens`.

---

## 3. Popup Z-Order/Clipping Diagnosis & Legacy Popup Anchors (Claim 4)

- **Rust defect (`crates/jx2-ui/src/render/draw_list.rs:1079-1178`):**
  - `emit_widget` emits expanded `WndDropDownList` popups (`:1079-1129`) and open `WndPopupButtonMenu`/`WndPopupButtonList` menus (`:1140-1175`) **inline during the DFS `visit()`** (`:716-750`).
  - **Z-order bug:** any later sibling or higher-Z overlay painted after the dropdown widget in DFS paints **over** the open popup.
  - **Clipping bug:** `visit()` returns early at `:729-732` when `widget.clip.is_empty()`, so a dropdown inside a clipped/collapsed region skips popup rendering entirely even if the popup rect should be visible.
  - **Viewport overflow:** `DropDownListModel::popup_rect` (`crates/jx2-ui/src/widgets/menus.rs:110-121`) always places the popup below `header.bottom()` with no viewport clamp/flip; `popup_scissor = popup` / `scissor = menu_rect` is not intersected with the viewport.
- **Legacy anchors:** `KWndDropDownList` (`0x007880f0`) and `KWndPopupButtonMenu` (`0x0075a4c0`) draw popup lists at top overlay z-order with screen-bounds clamping.
- **Rust hit-test counterpart:** `DawnUiShell::handle_with` (`crates/jx2-ui/src/shell/mod.rs:955-967`), `screen_has_open_popup_at` (`:1573-1590`), `handle_open_popups_on_move` (`:1616-1647`), `handle_open_popups_on_click` (`:1649-1700`), and dropdown header toggle (`:1716-1739`).
- **Required fix (`TASK-10-16`):** Move open popup draw emission out of inline `visit()` into a dedicated post-tree/post-overlay pre-tooltip pass, and share one viewport-clamped/flipped popup rect helper between draw and `handle_open_popups_*` hit-testing.

---

## 4. Tooltip Engine (`KMouseOver`, `WM_MOUSEHOVER`, Wrapping, Rich-Text & Dynamic Resolver)

- **Legacy behavior (`z_unpacked.exe`):**
  - `KMouseOver` (`0x007156f0`, `0x00638e77`) triggers on Win32 `WM_MOUSEHOVER` (`0x02a1`), whose Windows default hover timeout is `HOVER_DEFAULT = 400 ms`.
  - Wrapping (`0x00715800..0x007162b8`): `MIN = 156 px` (`0x1a * 12 / 2` at `0x00715f67`), `MAX = 300 px`, `PAD_X = 6`, `Indent = 6`, `row_space = 1` (`font_size + 1 = 13 px/line` at `0x00715f88`); see [`f5-skill-tree-tooltip-and-level-picker.md`](f5-skill-tree-tooltip-and-level-picker.md) §4 (Addendum 2026-12-10).
- **Rust defects:**
  1. `crates/jx2-ui/src/widgets/tooltip.rs:3,13`: `DEFAULT_TOOLTIP_DELAY_MS = 500` (`U13`, unverified); must be `400` matching `HOVER_DEFAULT`.
  2. `widgets/tooltip.rs:127-141`: `measure_tooltip_size` measures `plain.split('\n')` with no `max_width` word-wrap; needs word-wrap using `MIN=156 / MAX=300 / PAD_X=6 / ROW_SPACE=1`.
  3. `crates/jx2-ui/src/render/draw_list.rs:595-638`: `append_tooltip` calls `plain_tip_text(&text)` at `:606`, stripping rich-text `<color=...>` tags; must preserve rich-text tags for styled rendering while measuring plain text.
  4. `crates/jx2-ui/src/shell/mod.rs:88, 381`: `set_dynamic_tooltip_resolver` / `DynamicTooltipFn` has `0` production callers (test-only; old `TODO(FEAT-14)` at `:1352-1353` was removed, but `jx2-screens` still maintains parallel `panel_item_tooltips` because `append_tooltip` strips rich text, lacks word-wrap, and the resolver lacks cell coordinates).
  5. `shell/mod.rs:1070, 1806-1832`: `tip_target` passes `(&OpenScreen, WidgetId, PointI)` to the resolver; `WndObjectMatrix` cell-aware hover needs `(col, row)` and `WndObjectBox` slot context.

---

## 5. Blend Pipeline, `LayoutLoader::from_pak` Audit & Bonus Audit Closure

### 5.1 Blend Pipeline (`ALPHA_BLENDING` Sufficiency — Claim 6 Reframed)
- `crates/jx2-ui/src/render/renderer.rs:306-310` uses a single `wgpu::BlendState::ALPHA_BLENDING` pipeline.
- **Verdict:** Sufficient for 2D `jx2-ui`:
  - `represent3.dll` has `0` `D3DRS_DESTBLEND` switches in 2D UI painting.
  - `KWndFadeOutText` (`0x00761f70`) uses timed `SetText("")` clear, not alpha fade.
  - `KWndImageEffect` (`0x0077f3d0..0x0077f450`) uses timed `Hide()`, not additive blending.
  - `KWndEffect` (`0x00761a80`) uses `RU_T_3D_EFFECT 0x0d` and is deferred to `R-15A/B`.

### 5.2 `LayoutLoader::from_pak` `typed == 0` Audit (Claim 8)
- `ui.pak` (`SHA-256 be00f3ec…`) contains `491` entries: `221` with `typed > 0` (typed layouts) and `270` untyped-or-config entries.
- `crates/jx2-ui/src/shell/loader.rs:50-81`:
  - `LayoutLoader::from_pak` calls `from_pak_filtered(pak, false)`, which keeps only `doc.stats().typed > 0` (`:68-72`) — skipping `270/491` entries in bulk load.
  - `LayoutLoader::from_pak_with_untyped` (`:56-58`) keeps all `!doc.sections.is_empty()` docs, which would also ingest non-layout config `.ini` files if used indiscriminately.
  - Production `jx2-screens` uses `from_archive_hashes` (`:26-47`), which already keeps non-empty untyped layouts (`!doc.sections.is_empty()`).
  - `crates/jx2-ui/src/layout/loader.rs:28-44` (`load_all_layouts_from_pak`) has the same `doc.stats().typed > 0` filter.
- **Resolution (`TASK-10-18`):** Add/wire an untyped-layout detection helper keeping `[Main]` layouts with geometry/image keys without loading non-layout config files, and use it consistently in both loaders.

### 5.3 Bonus Audit Closure Table

| Audit Item | Source Anchor | Status | Evidence / Resolution |
| :--- | :--- | :--- | :--- |
| `Dock` Measure pass | `crates/jx2-ui/src/layout/engine.rs` (`measure_node`, `apply_layout`) | Already resolved (`TASK-10-13`) | Bottom-up `desired_size` pass implemented; `TODO(FEAT-10-13)` removed |
| CSV `Pos`/`Size` | `crates/jx2-ui/src/tree/mod.rs:1401-1423` (`local_rect`) | Already resolved | Reads `Pos`/`Size` CSV fallback |
| `PAK_NAMES` | `crates/jx2-ui/src/render/sprites.rs:64-70` | Already resolved | Includes `shiina.pak`, `update.pak`, `update_c.pak` |
| `Jigsaw` 9-slice | `crates/jx2-ui/src/widgets/jigsaw.rs` (`nine_slice_quads`), `render/draw_list.rs:891-938` | Already resolved | 9-slice + `Segment` UV implemented |
| `WndRichText` | `crates/jx2-ui/src/widgets/rich_text.rs`, `render/draw_list.rs:1274-1293` | Already resolved | `rich_text_spec` wired in draw list |
| `PageChanged` | `crates/jx2-ui/src/shell/mod.rs:203-260, 1509-1532` | Already resolved | `route_actions` handles `UiAction::PageChanged` |
| `KWndImage::PtInWindow` (`0x00691230..0x0069129d`) | `crates/jx2-ui/src/widgets/image.rs:28, 163` (`ImageSpec::trans`) | **Unwired** | `ImageSpec::trans` has 0 prod readers → assigned to `TASK-10-15` |

## Addendum (2026-12-27)

### U-10-18-1 — `is_untyped_layout` Tightened to Exclude Item-Tooltip Skin Config (`0x22BFD3F7`)
- **Finding (observed during `TASK-10-18-02` execution):** With the draft key list in §5.2's implementation plan (including `"Image"`), 20 untyped entries in `ui.pak` matched `is_untyped_layout`.
  One of them — entry `0x22BFD3F7` — is a non-layout item-tooltip skin configuration file (`[Main] Image=\Spr\Ui\物品装备说明菜单\物品装备说明菜单边条3.spr`, `ImgWidth=12`, `ImgHeight=9`, `Indent=6`, `Font=12`, `*BgColor`, plus `[Menu]`/`[PicFrame]` color/border-slice sections), with **no `Width`/`Height`/`Left`/`Top` on `[Main]`** (`L=None T=None W=None H=None`).
- **Impact:** Including `0x22BFD3F7` caused `parity_invariants_tests.rs` (`no_image_widget_keeps_a_zero_axis_after_resolving`) to fail because its `[Main]` `Image` strip is a 9-slice border texture, not a widget canvas whose natural size fills the root.
- **Resolution:** Removed `"Image"` from `is_untyped_layout`'s accepted layout-key list (keeping `"Left"`, `"Top"`, `"Width"`, `"Height"`, `"Heigh"`, `"Pos"`, `"Size"`, `"LayOut_Type"`, `"$Text"`, `"$PrefixText"`). All remaining 19 matched untyped entries are genuine geometry HUD/window layouts (e.g., `0x0AF7E814`, `0x0FD376E4`, `0x10A1C4B0`, `0x7676FAC8`), and both default loaders load `221 + 19 = 240` layouts (`load_all_layouts_from_pak` and `LayoutLoader::from_pak` remain identical, `typed` subset remains exactly `221`, and `from_pak_with_untyped` remains a superset).
