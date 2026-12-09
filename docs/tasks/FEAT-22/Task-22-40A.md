# TASK-22-40A: Replace the `AutoAglin` guess with legacy-exact `AutoAlignAxis` for roots and children, and split `_01..03` offsets from `Image=` tiers

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Remediation — user issue #5: minimap and 12-icon toolbar keep 800x600 positions after a resolution change)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** TASK-22-36B (must be Completed; shares `crates/jx2-ui/src/shell/mod.rs`)
- **Evidence:** [docs/evidence/hud-autoalign-and-client-logging.md](../../evidence/hud-autoalign-and-client-logging.md) — §1.2, §1.3 (algorithm), §2 (HUD audit), §4 U-22-40-1

## Goal
Re-anchor every `AutoAglin=1` widget (roots and children) from its immutable authored `Left/Top` with legacy `AutoAlignAxis` types 0/1/2/3 against the viewport at every open and resize. Apply `_01/_02/_03` `Left/Top` only at the exact authored sizes 1024x768, 1280x800, 1920x1080.

## STOP — report back, do not improvise, if:
- A snippet below does not match the code at its anchor symbol.
- **U-22-40-1 (decision: NOT ported):** windowed `Top` adjustments (`0x3b`/`0x51`) and windowed heights 709/999; the renderer uses the full inner size. If the live window needs them, report; do not add them.
- **U-22-40-2:** a real-PAK child with `AutoAglin=1` under an `AutoAglin=1` ancestor ends outside the viewport (double shift). Owned by TASK-22-40B's audit; do not special-case it here.
- A test other than those in Steps 5-7 fails on a position at a non-800x600 viewport: list it, do not weaken it.

## Pre-flight
1. `git status` clean; on the branch above; `git grep -n "fn apply_auto_align_children\|fn select_resolution_variants" -- crates/jx2-ui/src` returns 2 hits.
2. Snippets may be reflowed by `cargo fmt -p jx2-ui -p jx2-screens`; semantics must not change.

## Steps
### Step 1 — `crates/jx2-ui/src/tree/mod.rs`, `UiTree`, `from_layout_with_resolution_overrides`, `select_resolution_variants`
Add `pub(crate) position_variant: Option<usize>,` after `exact_width_overrides` (`Self` init: `None`). In `select_resolution_variants`, delete `previous_x`, `previous_y` and their two `if` blocks (keep `previous_image` reset); right after `let selected = match .. ;` insert:
```rust
        // `_01..03` Left/Top are hardcoded for these exact sizes only (evidence §1.2, §2).
        self.position_variant = match (viewport.width, viewport.height) {
            (1024, 768) => Some(0), (1280, 800) => Some(1), (1920, 1080) => Some(2), _ => None,
        };
```

### Step 2 — `crates/jx2-ui/src/layout/engine.rs`, symbol `apply_resolution_overrides`
Replace `let variant = widget.resolution_variant();` with `let variant = tree.position_variant.and_then(|slot| widget.resolution_variants[slot].as_ref());`.

### Step 3 — `crates/jx2-ui/src/layout/engine.rs`, `apply_auto_align_children`, `layout_node`, `apply_layout`
Replace `apply_auto_align_children` with:
```rust
const DEFAULT_AUTO_ALIGN_TYPE: u8 = 2;

/// Legacy `KWndWindow::AutoAlignAxis` (`0x00639f90`); scale is continuous `current / base`.
fn auto_align_axis(coord: i32, size: i32, kind: u8, base: i32, current: i32) -> i32 {
    match kind {
        1 => coord + (current - base),
        2 => ((f64::from(coord) + f64::from(size) / 2.0) * f64::from(current) / f64::from(base) - f64::from(size) / 2.0) as i32,
        3 => coord + (current - base) / 2,
        _ => coord,
    }
}

/// Recomputes `local.x/y` from authored props so repeated resizes never accumulate (evidence §1.3).
fn auto_align_widget(tree: &mut UiTree, id: WidgetId, viewport: LayoutViewport) {
    let Some(widget) = tree.widget(id) else { return };
    let config = LayoutConfig::from_props(&widget.props);
    if !config.auto_align { return; }
    let exact = tree.exact_width_overrides;
    let axis = |name: &str, kind: Option<u8>, size: i32, base: i32, current: i32| {
        let sized = if exact { exact_width_value(&widget.props, name, viewport.width) } else { pick_resolution_value(&widget.props, name, viewport.width) };
        let authored = sized.or_else(|| widget.props.get_i32(name)).unwrap_or_default();
        auto_align_axis(authored, size, kind.unwrap_or(DEFAULT_AUTO_ALIGN_TYPE), base, current)
    };
    let local = widget.local;
    let mut x = axis("Left", config.x_aglin, local.width, 800, viewport.width);
    let mut y = axis("Top", config.y_aglin, local.height, 600, viewport.height);
    if let Some(variant) = tree.position_variant.and_then(|s| widget.resolution_variants[s].as_ref()) {
        x = variant.get_i32("Left").unwrap_or(x);
        y = variant.get_i32("Top").unwrap_or(y);
    }
    if let Some(widget) = tree.widget_mut(id) { widget.local.x = x; widget.local.y = y; }
}

fn apply_auto_align_children(tree: &mut UiTree, parent: WidgetId, viewport: LayoutViewport) {
    let children: Vec<WidgetId> = tree.children(parent).map(|c| c.id).collect();
    for child in children { auto_align_widget(tree, child, viewport); }
}
```
In `layout_node` use `LayoutMode::Absolute => apply_auto_align_children(tree, id, report.viewport),`. In `apply_layout` change the final loop to `for root in roots { auto_align_widget(tree, root, viewport); layout_node(tree, root, &mut report); }`.
Run: `cargo check -p jx2-ui` — Expect: compiles, 0 warnings.

### Step 4 — `crates/jx2-ui/src/shell/mod.rs`, symbol `DawnUiShell::resize`
No behavior change (`resize` skips clamp for auto-align roots; `build_tree_from_doc` calls `apply_layout`). Add above `let (x, y) = if auto_align {`: `// Auto-aligned roots are re-anchored from authored props in apply_layout (evidence §1.3).`

### Step 5 — `crates/jx2-ui/tests/layout_engine_tests.rs` (357 lines)
Replace `auto_align_positions_child_inside_absolute_parent` (`~246-257`) with (`VP` = 1280x720 ⇒ dx=480, dy=120):
```rust
#[test]
fn auto_align_applies_legacy_axis_math_against_the_viewport() {
    let mut ini = String::from("[Main]\nWidth=200\nHeight=100\n");
    for (name, left, top, kind) in [("Fixed", 10, 20, 0), ("Right", 10, 20, 1), ("Scaled", 100, 50, 2), ("Centered", 10, 20, 3)] {
        ini += &format!("[{name}]\n._Parent=Main\nLeft={left}\nTop={top}\nWidth=50\nHeight=20\nAutoAglin=1\nXAglinType={kind}\nYAglinType={kind}\n");
    }
    let mut tree = tree_from(&ini);
    tree.apply_layout(VP);
    for (name, x, y) in [("Fixed", 10, 20), ("Right", 490, 140), ("Scaled", 175, 62), ("Centered", 250, 80)] {
        assert_eq!(rect_of(&tree, name), RectI::new(x, y, 50, 20), "{name}");
    }
}

#[test]
fn auto_align_reanchors_roots_from_authored_position_on_every_resize() {
    let mut bar = tree_from("[Main]\nLeft=649\nTop=554\nWidth=150\nHeight=44\nAutoAglin=1\nXAglinType=1\nYAglinType=1\n");
    let mut scaled = tree_from("[Main]\nLeft=100\nTop=50\nWidth=50\nHeight=20\nAutoAglin=1\n");
    for (w, h, scaled_at) in [(800, 600, (100, 50)), (1024, 768, (135, 66)), (1280, 960, (175, 86)), (1920, 1080, (275, 98)), (2560, 1440, (375, 134)), (800, 600, (100, 50))] {
        bar.apply_layout(LayoutViewport::new(w, h));
        scaled.apply_layout(LayoutViewport::new(w, h));
        let (b, s) = (rect_of(&bar, "Main"), rect_of(&scaled, "Main"));
        assert_eq!(((b.x, b.y), (s.x, s.y)), ((649 + w - 800, 554 + h - 600), scaled_at), "{w}x{h}");
    }
}
```
Run: `cargo test -p jx2-ui --test layout_engine_tests` — Expect: all pass.

### Step 6 — `crates/jx2-ui/tests/shell_resize_tests.rs` (84 lines)
Replace `resize_keeps_autoalign_root_origin` (`~33-54`) with:
```rust
#[test]
fn resize_applies_exact_size_overrides_only_on_authored_resolutions() {
    let ini = "[Main]\nLeft=0\nTop=554\nWidth=380\nHeight=44\nAutoAglin=1\nXAglinType=0\nYAglinType=1\n\
[Main_01]\nLeft=-2\nTop=721\n[Main_02]\nLeft=-2\nTop=753\n[Main_03]\nLeft=-2\nTop=1033\n";
    let mut shell = synthetic(vec![doc(0xA5, ini)]);
    assert!(shell.open(0xA5));
    for (vp, at) in [((1024, 768), (-2, 721)), ((1280, 800), (-2, 753)), ((1280, 960), (0, 914)), ((1920, 1080), (-2, 1033)), ((1280, 720), (0, 674)), ((800, 600), (0, 554))] {
        shell.resize(vp);
        let local = shell.screens()[0].tree.widget(shell.screens()[0].root).unwrap().local;
        assert_eq!((local.x, local.y), at, "{vp:?}");
    }
}
```
Run: `cargo test -p jx2-ui --test shell_resize_tests` — Expect: 4 passed.

### Step 7 — `crates/jx2-screens/tests/pak_skin_atlas_tests.rs` (`viewport_selects_the_same_image_for_bounds_draw_commands_and_atlas`)
`Photo` (`AutoAglin=1` type 2, `Left_1024=400,Top_1024=115`): at 1024x700 `trunc(607*1024/800-207)=569, trunc(253*700/600-138)=157`. Replace `((1024, 700), base, RectI::new(400, 115, 414, 276)),` with `RectI::new(569, 157, 414, 276)`. Run: `cargo test -p jx2-screens --test pak_skin_atlas_tests viewport_` — Expect: pass.

## Do NOT touch
- `crates/jx2-screens/src/**` (TASK-22-40B); `docs/evidence/**`; `INDEX.md`; `LayoutConfig::from_props`; `resolution_sections`.

## Done when
- [x] Type-1 bar returns to `(649,554)` and type-2 widget to `(100,50)` after 800x600→…→2560x1440→800x600; `_01..03` apply only at 1024x768, 1280x800, 1920x1080 (`1280x960` → `y=914`, `1280x720` → `y=674`).
- [x] `resize_applies_exact_size_overrides_only_on_authored_resolutions` and `auto_align_reanchors_roots_from_authored_position_on_every_resize` pass (caller: `DawnUiShell::resize -> UiTree::apply_layout -> engine::apply_layout -> auto_align_widget`).
- [x] Scoped tests pass: `cargo test -p jx2-ui --lib --test layout_engine_tests --test shell_resize_tests --test shell_tests --test layout_real_data_tests --test dock_measure_tests --test parity_invariants_tests`; `cargo test -p jx2-screens --test pak_skin_atlas_tests --test world_huds_tests --test skill_bar_hud_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-ui --lib --test layout_engine_tests --test shell_resize_tests -- -D warnings`; `cargo fmt -p jx2-ui -p jx2-screens -- --check`.
- [x] Sweep: `git grep -n "apply_auto_align_children" -- crates` returns 2 hits in `engine.rs` + stale comment in `chat.rs` (TASK-22-40B); `position_variant` written in `select_resolution_variants` and read in `apply_resolution_overrides`/`auto_align_widget`.

## Log (one line per work session, maximum 5)
- 2026-12-09: Implemented legacy `AutoAlignAxis` (types 0–3, continuous `current/base`, authored `props`) for roots & children, split exact-size `position_variant` (`_01..03`), updated `layout_engine_tests`/`shell_resize_tests`/`shell_tests`/`pak_skin_atlas_tests`; `review-18-1` approved.
