# TASK-22-40B: Normalize the HUD `AutoAglin` quirks and prove every persistent HUD and modal follows its legacy anchor across resolutions

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Remediation — user issue #5: minimap and 12-icon toolbar keep 800x600 positions after a resolution change)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 3.5h
- **Depends on:** TASK-22-40A, TASK-22-34B (must be Completed; `crates/jx2-screens/src/host/chat.rs` is shared with other FEAT-22 tasks)
- **Evidence:** [docs/evidence/hud-autoalign-and-client-logging.md](../../evidence/hud-autoalign-and-client-logging.md) — §1.3, §2 (HUD audit table)

## Goal
Make `KUiInteractiveBar` right-anchored like its `_01..03` sections and keep the `KUiPlayerBar` toolbar glued to the bottom-anchored `KUiMsgCentrePad`. Add one seam test that walks 800x600 → 1024x768 → 1280x720 → 1280x800 → 1280x960 → 1920x1080 → 2560x1440 → 800x600 over every audited HUD.

## STOP — report back, do not improvise, if:
- A snippet below does not match the code at its anchor symbol, or `fn auto_align_widget` is missing from `crates/jx2-ui/src/layout/engine.rs` (TASK-22-40A not done).
- **U-22-40B-1:** `Tab` does not open `LEGACY_REGIONAL_MAP_HASH` (the test's `root_rect` panics): report the actual key; do not drop the row.
- **U-22-40B-2:** `Escape` + `Options` do not open `LEGACY_OPTIONS_HASH`, or the modal is off-centre at the first 800x600 step: the evidence row is wrong; report, do not loosen the assertion.
- **U-22-40-2:** a HUD child with `AutoAglin=1` under an aligned ancestor is shifted twice (toolbar `y` differs from `baseline + dy`): report the section name; do not special-case it.
- A HUD root differs from the table because `ScreenHost` repositions it after resize: report the writer.

## Pre-flight
1. `git status` clean; on branch above; `git grep -n "fn auto_align_widget" -- crates/jx2-ui/src` returns 1 hit.
2. `git grep -n "fn prepare_legacy_interactive_bar_layout\|fn compose_legacy_chat_layout" -- crates/jx2-screens/src` returns 2 hits.
3. `D:\Games\Volam\Client-2021-Offline-Original\data\ui.pak` exists (tests skip silently without it); `cargo fmt -p jx2-screens` may reflow.

## Steps
### Step 1 — `crates/jx2-screens/src/host/world_huds.rs`, symbol `prepare_legacy_interactive_bar_layout`
In `if let Some(root_idx) = find_section_ci(doc, "WndMain") {`, before `let main_name = ...`, add:
```rust
        // PAK authors XAglinType=0 but hardcodes 544+(W-800) in _01..03; right-anchor it (evidence §2).
        let root = &mut doc.sections[root_idx];
        for bag in std::iter::once(&mut root.explicit).chain(root.resolved.iter_mut()) {
            bag.insert("XAglinType", RawValue::text("1"));
        }
```
Run: `cargo test -p jx2-screens --test world_huds_tests interactive_bar` — Expect: passes (`_03` at 1920x1080 stays `y=1000`).

### Step 2 — `crates/jx2-screens/src/host/chat.rs`, symbol `compose_legacy_chat_layout`
`KUiMsgCentrePad` `[Main]` keeps authored `AutoAglin=1, XAglinType=0, YAglinType=1`. Replace the two-line `apply_auto_align_children` comment above `for bag in` with: `// Main carries the bottom anchor; a second AutoAglin on WndMain would shift the toolbar twice (evidence §1.3).`

### Step 3 — NEW `crates/jx2-screens/tests/hud_resolution_anchoring_tests.rs`
(New file: `world_huds_tests.rs` is 1,583 lines; reuses `enter_legacy_economy_world` in `tests/economy_legacy_common/mod.rs`.)
```rust
#[allow(dead_code)]
mod economy_legacy_common;
use economy_legacy_common::{click_widget, enter_legacy_economy_world, legacy_data_dir, press_key};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_screens::host::{ScreenHost, LEGACY_CHAT_PANEL_HASH, LEGACY_GATHER_PROGRESS_HASH, LEGACY_INTERACTIVE_BAR_HASH, LEGACY_MINIMAP_HASH, LEGACY_PARTY_HUD_HASH, LEGACY_QUICKBAR_HASH, LEGACY_REGIONAL_MAP_HASH, LEGACY_ROLE_STATUS_HASH, LEGACY_SKILL_BAR_HASH, LEGACY_SYSTEM_STATUS_HASH};
use jx2_screens::options::{LEGACY_OPTIONS_HASH, LEGACY_SYSTEM_MENU_HASH};
use jx2_ui::{render::FontMetrics, RectI, LEGACY_F4_INVENTORY_HASH};
use winit::{dpi::PhysicalSize, event::WindowEvent};

const SIZES: [(i32, i32); 8] = [(800, 600), (1024, 768), (1280, 720), (1280, 800), (1280, 960), (1920, 1080), (2560, 1440), (800, 600)];
const EXACT_SIZES: [(i32, i32); 3] = [(1024, 768), (1280, 800), (1920, 1080)];
#[derive(Clone, Copy)] enum Anchor { Fixed, Far, Center }
type HudRow = (&'static str, u32, Anchor, Anchor, Option<[(i32, i32); 3]>);
impl Anchor { fn shift(self, d: i32) -> i32 { match self { Self::Fixed => 0, Self::Far => d, Self::Center => d / 2 } } }
fn resize(h: &mut ScreenHost, ms: u32, m: &FontMetrics, (w, ht): (i32, i32)) { h.handle_window_event(&WindowEvent::Resized(PhysicalSize::new(w as u32, ht as u32)), ms, m); }
fn widget_rect(host: &ScreenHost, hash: u32, name: Option<&str>) -> RectI {
    let s = host.shell().screens().iter().find(|s| s.hash == hash).unwrap_or_else(|| panic!("0x{hash:08x} not open"));
    s.tree.widget(name.map_or(s.root, |n| s.tree.find(n).unwrap_or_else(|| panic!("{n} missing")))).unwrap().absolute
}
fn assert_inside(label: &str, r: RectI, (w, h): (i32, i32)) { assert!(r.x >= -2 && r.y >= 0 && r.right() <= w && r.bottom() <= h, "{label} {r:?} outside {w}x{h}"); }

#[test]
fn persistent_huds_follow_their_legacy_anchor_across_resolutions() {
    let Some(data_dir) = legacy_data_dir() else { return };
    let mut world = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&world.fonts);
    press_key(&mut world.host, AppKeyCode::F4, &mut world.now_ms, &metrics);
    press_key(&mut world.host, AppKeyCode::Tab, &mut world.now_ms, &metrics);
    use Anchor::{Center, Far, Fixed};
    let huds: [HudRow; 11] = [
        ("MiniMap", LEGACY_MINIMAP_HASH, Far, Fixed, None), ("SystemStatus", LEGACY_SYSTEM_STATUS_HASH, Far, Fixed, None),
        ("MsgCentrePad", LEGACY_CHAT_PANEL_HASH, Fixed, Far, None), ("GatherProgress", LEGACY_GATHER_PROGRESS_HASH, Center, Far, None),
        ("QuickBar", LEGACY_QUICKBAR_HASH, Fixed, Far, Some([(-2, 721), (-2, 753), (-2, 1033)])),
        ("SkillBar", LEGACY_SKILL_BAR_HASH, Fixed, Far, Some([(396, 715), (396, 747), (396, 1027)])),
        ("InteractiveBar", LEGACY_INTERACTIVE_BAR_HASH, Far, Far, Some([(768, 680), (1024, 756), (1664, 1036)])),
        ("RoleStatus", LEGACY_ROLE_STATUS_HASH, Fixed, Fixed, None), ("TeamOverview", LEGACY_PARTY_HUD_HASH, Fixed, Fixed, None),
        ("RegionalMap", LEGACY_REGIONAL_MAP_HASH, Far, Fixed, None), ("F4Inventory", LEGACY_F4_INVENTORY_HASH, Far, Far, None),
    ];
    let base: Vec<RectI> = huds.iter().map(|h| widget_rect(&world.host, h.1, None)).collect();
    assert_eq!(((base[0].x, base[0].y), base[2].y), ((649, 0), 354));
    let tb = ["WndMain", "BtnRoleInfo", "BtnXiTong"];
    let tb_base: Vec<RectI> = tb.iter().map(|n| widget_rect(&world.host, LEGACY_CHAT_PANEL_HASH, Some(*n))).collect();
    for size in SIZES {
        resize(&mut world.host, world.now_ms, &metrics, size);
        let (dx, dy) = (size.0 - 800, size.1 - 600);
        for (h, b) in huds.iter().zip(&base) {
            let exact = EXACT_SIZES.iter().position(|s| *s == size).and_then(|i| h.4.map(|t| t[i]));
            let got = widget_rect(&world.host, h.1, None);
            assert_eq!((got.x, got.y), exact.unwrap_or((b.x + h.2.shift(dx), b.y + h.3.shift(dy))), "{} at {size:?}", h.0);
            assert_inside(h.0, got, size);
        }
        for (n, b) in tb.iter().zip(&tb_base) {
            let got = widget_rect(&world.host, LEGACY_CHAT_PANEL_HASH, Some(*n));
            assert_eq!((got.x, got.y), (b.x, b.y + dy), "toolbar {n} at {size:?}");
            assert_inside(n, got, size);
        }
    }
}

#[test]
fn centered_options_modal_stays_centered_across_resolutions() {
    let Some(data_dir) = legacy_data_dir() else { return };
    let mut world = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&world.fonts);
    press_key(&mut world.host, AppKeyCode::Escape, &mut world.now_ms, &metrics);
    click_widget(&mut world.host, LEGACY_SYSTEM_MENU_HASH, "Options", &mut world.now_ms, &metrics);
    for size in SIZES {
        resize(&mut world.host, world.now_ms, &metrics, size);
        let got = widget_rect(&world.host, LEGACY_OPTIONS_HASH, None);
        assert!((got.x + got.width / 2 - size.0 / 2).abs() <= 1 && (got.y + got.height / 2 - size.1 / 2).abs() <= 1, "Options {got:?} at {size:?}");
        assert_inside("Options", got, size);
    }
}
```
Run: `cargo test -p jx2-screens --test hud_resolution_anchoring_tests` — Expect: 2 passed (~1 min).

## Do NOT touch
- `crates/jx2-ui/**` (TASK-22-40A); `_01..03` sections and authored `Left/Top`; `compose_legacy_chat_layout` width/height/`WndMain_NN`; `world_huds_tests.rs`, `hud_zorder_layering_tests.rs`, `INDEX.md`, `docs/evidence/**`.

## Done when
- [x] All 11 HUDs (`MiniMap x=649+(W-800)`; toolbar `y=base+(H-600)`; `_01..03` at 1024x768, 1280x800, 1920x1080) and `Options` stay in-bounds and return to authored rects on 800x600.
- [x] `KUiInteractiveBar` `[WndMain]` has `XAglinType=1` after `prepare_legacy_interactive_bar_layout`.
- [x] Both Step 3 tests pass (production caller: `ScreenHost::handle_window_event -> DawnUiShell::resize -> UiTree::apply_layout`).
- [x] Scoped tests pass: `cargo test -p jx2-screens --test hud_resolution_anchoring_tests --test world_huds_tests --test chat_legacy_layout_tests --test hud_zorder_layering_tests --test skill_bar_hud_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test hud_resolution_anchoring_tests -- -D warnings`; `cargo fmt -p jx2-screens -- --check`
- [x] Sweep: `git grep -n "apply_auto_align_children" -- crates/jx2-screens` = 0 hits; `git grep -n "AutoAglin\|XAglinType" -- crates/jx2-screens/src` hits only `chat.rs` and `world_huds.rs`; no write-only fields.

## Log (one line per work session, maximum 5)
- 2026-12-09: Set `KUiInteractiveBar` `XAglinType=1`, updated `chat.rs` comment, and added `hud_resolution_anchoring_tests.rs` verifying 11 HUDs, `KUiPlayerBar`, and `Options` across 8 resolutions; `review-19-1` approved.
