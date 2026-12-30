# Evidence: F5 Invisible Right-Hand Input Blocker

- **Artifacts:** Rust workspace at `07585a453b0df8da52b0cdfbfcc4321948b4d664`; original-client PAK layouts and sprites under `D:\Games\Volam\Client-2021-Offline-Original\data`; [user screenshot](assets/f5-input-dead-zone.png), 416 × 385 pixels, 265,992 bytes, SHA-256 `f5bca5654ddd39a3ab93bd588a2ed48c77b3cb0ddc3a1e7e0a978caaf143b305`.
- **Date:** 2026-12-29
- **Confidence:** **Observed** for PAK properties, decoded sprite dimensions, headless shell/host click results, and existing test results; **derived** for the production movement suppression from the input call chain; **inferred** for exact correspondence between the cropped screenshot and absolute client coordinates. No new live game or network capture was performed.
- **Reproduce:** Run the retained diagnostic described in §5 against the workspace and original-client archives; inspect the public-API reproduction in §6.
- **Used by:** [TASK-22-100](../tasks/FEAT-22/Task-22-100.md).

## 1. Finding and reported symptom

**Confirmed current Rust defect:** F5's non-modal `MainHead` container keeps a 460 × 391 hit rectangle even where it draws no panel artwork. A left click in that empty extension hits `MainHead`, sets `ShellResult.consumed = true`, and fails the host's world-input gate before click-to-move is called. It needs neither an interactive control nor an emitted UI action to block the click.

The user reports that opening F5 makes the red-marked area unresponsive, including left-click movement. The screenshot's red border has long vertical edges around image x = 321–325 and x = 411–415, covering almost the full image height; its outer width is approximately 95 pixels. These are **crop coordinates**, not full-client coordinates. The image alone does not establish viewport size or F5 origin. The resource and input results below independently reproduce an empty right-hand blocker consistent with that report.

The defect is a mismatch between the F5 container's input geometry and the space occupied by its artwork/controls. The observed suppression happens in UI routing; the blocked event never reaches movement/pathfinding admission. This establishes a cause for this failure without asserting that every possible movement failure has the same cause.

## 2. Resource and geometry evidence

Layout precedence used for the probe was `shiina.pak`, then `update_c.pak`, then `ui.pak`, matching the existing F5 fixtures. Sprite lookup used `PakSpriteSource::from_data_dir`, including the installation's configured archive precedence.

| Artifact | Selected archive / uncompressed member | Observed properties |
| :--- | :--- | :--- |
| F5 common frame `0xc6f24499` | `update_c.pak`, offset `96,464,104` (`0x05bfece8`), compressed 905 B, decoded 2,770 B, NRV2B | `[MainHead]` is `WndImage`, `Left=1`, `Top=55`, `Width=460`, `Height=391`, `Moveable=1`. `Trans`, `Penetrable`, `Virtual`, `Stretch`, and `Strentch` are not declared on this section. |
| Common frame image `0xc21e8c53` | Resolved through the real sprite source | Decoded canvas/frame is **233 × 392**, frame offset `(0,0)`, substantially narrower than the container. |
| Route 11 pad `0xf2ac33c8` | `shiina.pak`, offset `37,871,958`, decoded 6,985 B, uncompressed | `[Main]` is `WndWindow`, local `(8,55,320,324)`; `[Main0]` is `WndImage`, local `(-2,-6,220,331)`. |
| Route 11 pad image `0xa887089a` | Resolved through the real sprite source | Decoded canvas/frame is **320 × 331**, frame offset `(0,0)`. The image is wider than its declared 220-pixel widget width; visual extent cannot be inferred from widget width alone. |
| Life-skill tab `0x2af97e06` | `ui.pak`, offset `542,953`, decoded 6,588 B | `[wndMain]` local `(6,49,220,331)`. |
| Book/sub-book tab `0xe6150d9f` | `ui.pak`, offset `552,168`, decoded 3,526 B | `[Main]` local `(6,49,220,333)`. |

Decoded-member SHA-256 values:

- Frame `0xc6f24499`: `7543037f0391d14e647eeb16dbeab439f48bd154094bd38789dd87366ed50369`.
- Route pad `0xf2ac33c8`: `99ee730fb0f78b203004789a95869fb4e9bba16f38850a28fd326be5723cf24c`.
- Life-skill tab `0x2af97e06`: `58148382c2ca258ecf0c5a7058e01c61f7b6820e1513f32439efeb666b68c2b5`.
- Book tab `0xe6150d9f`: `1f3341656ce066f2e1354f7c2cd6f0f2f653e2ff2af76b64f12b6071adc90abf`.

At a 1024 × 768 viewport, the composed route 11 shell has:

| Widget | Absolute rectangle `(x,y,width,height)` | Input properties |
| :--- | :--- | :--- |
| `MainHead` | `(1,55,460,391)` | `WidgetFlags(32)` = `MOVEABLE`; not penetrable, virtual, hidden, or disabled |
| `Main` | `(9,110,320,324)` | Normal window background |
| `Main0` | `(7,104,220,331)` | Normal image; renders its native 320-pixel sprite width |

Both decoded frame offsets were measured as `(0,0)`. At y = 155, the route pad's native image ends at x = 327 (exclusive), and `Main` ends at x = 329. The common frame's hit rectangle continues to x = 461. Points x = 331–460 sampled below therefore hit the empty root extension. This is a measured sample band, not a claim that the entire root-minus-artwork area has identical contents at every y.

The common frame geometry was already catalogued in [the legacy skin bindings evidence](kui-legacy-skin-widget-bindings.md). This investigation adds its current input consequences rather than changing the resource specification.

## 3. Why the click is swallowed

All source anchors refer to the workspace commit in the header.

| Stage | Source anchor | Consequence |
| :--- | :--- | :--- |
| Compose F5 | [skill_screen.rs](../../crates/jx2-screens/src/host/skill_screen.rs#L154), `compose_legacy_f5_layout_with_tabs`, especially lines 160–165 and 294 | Clones the frame and keeps `MainHead` as the root. Reparenting the pads does not restrict that root's hit rectangle to artwork. |
| Bind F5 | [skill_screen.rs](../../crates/jx2-screens/src/host/skill_screen.rs#L591), `bind_legacy_f5_widgets` | Binds controls and hides templates; it does not resize or make `MainHead` penetrable. Runtime host observations confirm the root remains `(1,55,460,391)` with flags 32 after opening and tab changes. |
| Resolve sizes | [tree/mod.rs](../../crates/jx2-ui/src/tree/mod.rs#L973), `resolve_natural_sizes`, especially lines 982–985 and 1001–1019 | Positive explicit dimensions are preserved. Installing real sprite dimensions does not shrink the 460-pixel root to the 233-pixel artwork. |
| Render images | [image.rs](../../crates/jx2-ui/src/widgets/image.rs#L134), `stretch_of`; [renderer.rs](../../crates/jx2-ui/src/render/renderer.rs#L1026), `quad_destination` | Non-stretched sprites use native frame dimensions/offsets. Rendering a narrower sprite does not change CPU hit geometry. |
| Hit-test backgrounds | [tree/mod.rs](../../crates/jx2-ui/src/tree/mod.rs#L1094), `hit_subtree`, lines 1111–1126 | Checks descendants first, then returns the containing parent unless excluded by flags. `INTERACTIVE` and presence of drawn pixels are not required. |
| Alpha-aware hit-test | [tree/mod.rs](../../crates/jx2-ui/src/tree/mod.rs#L1185), `widget_passes_alpha`; [image.rs](../../crates/jx2-ui/src/widgets/image.rs#L143), `image_spec` | Pixel alpha only excludes a hit when `Trans != 0` and the sample is known transparent. F5 root defaults to `Trans=0`, so installing the production sprite source does not remove the blocker. |
| Mark UI ownership | [shell/mod.rs](../../crates/jx2-ui/src/shell/mod.rs#L1052), `DawnUiShell::handle_with`; lines 1492–1499, `screen_at` | Any normal/alpha tree hit can consume pointer input, even with no interactive target or generated action. |
| Query UI ownership again | [shell/mod.rs](../../crates/jx2-ui/src/shell/mod.rs#L615), `is_input_consumed_at` | Returns `has_modal() || screen_at(point).is_some()`. F5 is non-modal, but its root still makes this true. |
| Gate world movement | [host.rs](../../crates/jx2-screens/src/host.rs#L11157), `ScreenHost::handle_input_inner` | Requires both `!result.consumed` and `!shell.is_input_consumed_at(pointer)`, plus other guards. Either F5 ownership result prevents world picking and empty-ground movement. |
| Begin empty-ground movement | [host.rs](../../crates/jx2-screens/src/host.rs#L11222) | Only after that gate does the host engage `left_world_move_held` and call `handle_combat_action(CombatAction::MouseAction { ... })`. |

Production order is `ScreenHost::handle_input` → `handle_input_inner` → `ItemScreenController::handle_input` → `DawnUiShell::handle_with` → later world-input admission. The controller call is at [host.rs](../../crates/jx2-screens/src/host.rs#L7009), and its shell dispatch is at [item_screen.rs](../../crates/jx2-ui/src/item_screen.rs#L1923).

## 4. Reproduced observations

The shell probe loaded the actual common frame, route 11 pad, jump section, life-skill page, and both book pages. It installed the real `PakSpriteSource` before opening F5. No modal was open.

| Pointer relative to root | Absolute pointer | Normal hit | Interactive hit | `is_input_consumed_at` | Left-down consumed |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `(330,100)` | `(331,155)` | `MainHead` | None | true | true |
| `(350,100)` | `(351,155)` | `MainHead` | None | true | true |
| `(400,100)` | `(401,155)` | `MainHead` | None | true | true |
| `(450,100)` | `(451,155)` | `MainHead` | None | true | true |
| `(459,100)` | `(460,155)` | `MainHead` | None | true | true |
| `(460,100)` | `(461,155)` | None | None | false | false |
| `(350,390)` | `(351,445)` | `MainHead` | None | true | true |
| `(350,391)` | `(351,446)` | None | None | false | false |

Every sampled blocking shell click emitted `actions=[]`.

A second phase exercised the production host API: `WorldSimulation::new` → `GameSession::new` → `ScreenHost::attach_world_items` → `attach_legacy_f5_assets` → `handle_input(F5)`. It used the real sprite source and switched tabs through real tab-button mouse-down/up events. The probe asserted that each requested tab's button actually became `CHECKED`.

| Host state | Observation at `(351,155)` |
| :--- | :--- |
| Tab 0 active | `MainHead` hit, ownership true, left-down consumed, no actions/scripts returned |
| Tab 1 active | Same |
| Tab 2 active | Same |
| Tab 3 active | Same |
| F5 closed by hotkey | Ownership false; left-down not consumed |

The host phase did not bind a live local-player/network session; its tab 0 uses the no-route pad. The separate route 11 shell phase establishes the same blocker with the route pad. Together they confirm the shared frame/host-input failure, without claiming a new observed character trajectory or C2S movement capture.

**Isolation control:** Changing only `MainHead` to `PENETRABLE` in the disposable shell's memory changed `(351,155)` from owned to unowned. Closing that shell's F5 also made the point unowned. This identifies the root's contribution; it is not a selected fix and does not establish safe dragging or interior click behavior after such a change. No tracked source was altered for the control.

## 5. Reproduction artifacts and verification

The full diagnostic is retained with this conversation:

- [Probe source](file:///C:/Users/Thanh/.gemini/antigravity/brain/821b9c60-99ca-4cc1-95b3-3ca2dae33434/scratch/f5-probe/src/main.rs)
- [Probe manifest](file:///C:/Users/Thanh/.gemini/antigravity/brain/821b9c60-99ca-4cc1-95b3-3ca2dae33434/scratch/f5-probe/Cargo.toml)
- [Final raw output](file:///C:/Users/Thanh/.gemini/antigravity/brain/821b9c60-99ca-4cc1-95b3-3ca2dae33434/scratch/f5-probe/final.log)

From the workspace, reproduce with PowerShell:

```powershell
cargo run --offline --manifest-path 'C:/Users/Thanh/.gemini/antigravity/brain/821b9c60-99ca-4cc1-95b3-3ca2dae33434/scratch/f5-probe/Cargo.toml' --target-dir 'D:/Games/Volam/RustClient/target' -- 'C:/Users/Thanh/.gemini/antigravity/brain/821b9c60-99ca-4cc1-95b3-3ca2dae33434/scratch/f5-probe/assets'
```

The probe only reads original archives, writes diagnostic outputs in conversation scratch storage, and changes disposable objects in memory. It does not edit production code, test code, original resources, or client settings. It builds current workspace source through path dependencies; its own Cargo lock is separate from the workspace lock.

These existing scoped checks were executed successfully:

```powershell
cargo test -p jx2-ui --test combat_quickbar_ui_tests shell_handle_transparent_widgets_pass_through_except_opaque_children -- --exact
cargo test -p jx2-screens --test viewport_left_click_tests empty_ground_click_and_left_hold_move_reissue_until_mouse_up -- --exact
```

Each command ran one test and passed. They establish the intended penetrable-container behavior and the baseline empty-ground click/held-movement path. They do **not** serve as an F5 regression test; the real-asset diagnostic supplies the defect reproduction. The §6 code block was also extracted verbatim into a separate scratch executable, compiled, and executed successfully with its assertions intact.

## 6. Minimal public-API reproduction

For an independent diagnostic crate with path dependencies on `jx2-ui`, `jx2-screens`, `jx2-vfs`, and `jx2-app`, the following core reproduces the shell defect with actual sprite dimensions installed. The full retained probe additionally records member identities, checks all tabs through the host, and exercises the controls in §4.

```rust
use jx2_app::input::MouseButton;
use jx2_screens::host::{compose_legacy_f5_layout, LEGACY_F5_FRAME_HASH};
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{DawnUiShell, LayoutLoader, PointI, UiEvent};
use jx2_vfs::PakArchive;

fn main() {
    let data = std::path::Path::new(
        "D:/Games/Volam/Client-2021-Offline-Original/data",
    );
    let archives: Vec<_> = ["shiina.pak", "update_c.pak", "ui.pak"]
        .iter()
        .map(|name| PakArchive::open(data.join(name)).unwrap())
        .collect();
    let loader = LayoutLoader::from_archive_hashes(
        &[LEGACY_F5_FRAME_HASH, 0xf2ac33c8, 0xedd10ced], &archives,
    ).unwrap();
    let doc = compose_legacy_f5_layout(
        loader.by_hash(LEGACY_F5_FRAME_HASH).unwrap(),
        loader.by_hash(0xf2ac33c8).unwrap(),
        loader.by_hash(0xedd10ced),
    );
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]), (1024, 768),
        Box::new(MemoryClipboard::default()),
    );
    shell.set_sprite_dimensions(Box::new(
        PakSpriteSource::from_data_dir(data).unwrap(),
    ));
    assert!(shell.open(LEGACY_F5_FRAME_HASH));
    let point = PointI::new(351, 155);
    let screen = &shell.screens()[0];
    let hit = screen.tree.hit_test(point).unwrap();
    assert_eq!(screen.tree.widget(hit).unwrap().name.as_ref(), "MainHead");
    assert!(screen.tree.hit_test_interactive(point).is_none());
    assert!(shell.is_input_consumed_at(point));
    assert!(shell.handle(&UiEvent::MouseDown {
        pos: point, button: MouseButton::Left,
    }, 10).consumed);
    assert!(!shell.is_input_consumed_at(PointI::new(461, 155)));
}
```

## 7. Boundaries for the later fix discussion

The input contract to preserve is: **empty world space beside F5 must remain available to world interaction, while visible panel backgrounds and controls continue to own their clicks.** The current shared frame violates the first part.

A later task needs to validate the boundary through `ScreenHost`, including a real local player and observable movement/hold behavior. It must also preserve F5 header dragging, close/help, all four tabs, route changes, modal behavior, skill picking/dragging, and QuickBar drops. Changing all UI hit tests to interactive-only would expose ordinary panel backgrounds to world clicks. Making the whole F5 tree hidden/dummy would prune its controls. Changing root penetrability alone can affect drag initiation; the isolation control is insufficient to select that implementation.

- **U-F5-HIT-1 — Screenshot alignment:** The crop lacks full-client viewport/origin metadata. Confirm the exact original red-zone boundaries in the running client during later acceptance testing; do not treat crop coordinates as absolute input coordinates.
- **U-F5-HIT-2 — Legacy runtime policy:** Original-client runtime hit behavior and any `KUiSkill` post-load root resizing were not newly investigated. The evidence proves the current Rust defect against the requested interaction, not that the legacy executable uses the unmodified 460-pixel INI rectangle at runtime.

These are review/acceptance boundaries for subsequent planning. No remediation task, production patch, task status, or task-index count was created by this investigation.

## Addendum (2026-12-29) — Width persistence and sprite-provider ownership

- **Artifacts / confidence:** Current Rust source at `25e8c12c12305f64e52b0c4dfe01dff51ea78096`; observed source behavior. The intervening commit changes evidence documents/assets only; the production source investigated above is unchanged.
- **Reproduce:** Inspect `DawnUiShell::resize`, `ScreenHost::with_archived_layout`, `bind_legacy_world_screen`, `sync_legacy_f5_route_layout`, and the three callers of `bind_legacy_f5_widgets` using CodeGraph or source search.
- **Used by:** [TASK-22-100](../tasks/FEAT-22/Task-22-100.md).

1. [DawnUiShell::resize](../../crates/jx2-ui/src/shell/mod.rs#L630) reads a positive `root.props["Width"]` when rebuilding root geometry. A correction to `root.local.width` alone is therefore temporary: resize can restore the authored 460-pixel width. `UiTree::set_local_rect` reflows the subtree but does not update properties.
2. [sync_legacy_f5_route_layout](../../crates/jx2-screens/src/host.rs#L2237) recomposes/upserts the layout, reloads an open F5, and immediately calls `bind_legacy_world_screen`. `DawnUiShell::reload_open_screen` preserves root position, not a prior runtime width correction. Rebinding is a required lifecycle boundary.
3. [ScreenHost::with_archived_layout](../../crates/jx2-screens/src/host.rs#L4114) installs both `shell.sprite_dimensions` and `host.pak_source`. Calling only `shell.set_sprite_dimensions` does not set the host's source field. The original headless probe did the latter, which sufficed to reproduce the unfixed defect but is insufficient to verify a future correction that queries the host's source. A production-provider regression must construct the host with the source as well.
4. [bind_legacy_world_screen](../../crates/jx2-screens/src/host.rs#L1818) has access to the optional source and calls the F5 binder. The other two direct F5-binder callers are unit fixtures `f5_bg_btn_and_live_skill_recipe_helpers_resolve_real_widgets` and `real_pak_f5_bg_btn_10_11_resolve_from_real_f5_layout` in the skill-screen module. Existing F5 bindings do not change root width.
5. [UiTree::hit_subtree](../../crates/jx2-ui/src/tree/mod.rs#L1094) traverses children before testing the parent and only prunes children outside the parent's rectangle when `CLIPS_CHILDREN` is set. The observed F5 root has no such flag, so narrowing its own rectangle need not remove the route pad's independent input area. Header/background hits still reach the `MOVEABLE` root through [drag_candidate](../../crates/jx2-ui/src/event/window_drag.rs#L31).

No behavior of the original executable was newly inferred from these lifecycle facts. The absent-provider case remains a degraded rendering/input configuration; retaining authored geometry there is a distinct fallback policy, not proof that the blocker has been corrected without sprite metadata.

## Addendum (2026-12-30) — Post-FEAT-24 re-verification, updated source anchors, and static `KUiSkillFrame` check

- **Artifacts / confidence:** Current Rust workspace at `10145fa3ad8f75fe16e48e7b2c8c4df3c7c9628a` (post-`FEAT-24` / `TASK-24-29`); canonical `z_unpacked.exe` (`19,681,280` bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`). **Observed** for real-PAK probe reproduction, refactored source anchors, and static `z_unpacked.exe` disassembly; no dynamic run of `z.exe` was performed.
- **Reproduce:** Re-run the §5 probe command against `10145fa3ad8f75fe16e48e7b2c8c4df3c7c9628a`; inspect `KUiSkillFrame` (`0x00704a40`, `0x00704c00`, `0x007059a0`, vtable `0x008965b4`) and `KWndImage` (`0x00690ed0`, `0x00691230`) with `objdump -d -M intel` / `objdump -s`.
- **Used by:** [TASK-22-100](../tasks/FEAT-22/Task-22-100.md).

1. **Defect still reproduces identically after `FEAT-24`:** Running the §5 real-PAK probe against `10145fa3` produced the exact same geometry and input results: `MainHead` (`0xc6f24499`, native sprite `0xc21e8c53` `233 × 392`, offset `(0, 0)`) still opens at `(1, 55, 460, 391)` with `WidgetFlags(32)` (`MOVEABLE`), route 11 pad `0xf2ac33c8` `Main` is `(9, 110, 320, 324)` with `Main0` sprite `0xa887089a` `320 × 331` offset `(0, 0)`, and `(351, 155)` (`rel=(350, 100)`) is still hit by `MainHead` and consumed (`actions=[]`, `scripts=[]`) across all four F5 tabs (`0..=3`).
2. **Post-`FEAT-24` source anchors** (superseding the pre-refactor file paths and line numbers in §3 and the 2026-12-29 addendum):
   - `compose_legacy_f5_layout_with_tabs`: [f5_layout.rs](../../crates/jx2-screens/src/host/skill_screen/f5_layout.rs#L67)
   - `bind_legacy_f5_widgets`: [f5_panel.rs](../../crates/jx2-screens/src/host/skill_screen/f5_panel.rs#L26) (re-exported at [skill_screen/mod.rs](../../crates/jx2-screens/src/host/skill_screen/mod.rs#L48)); the two direct unit-fixture callers (`f5_bg_btn_and_live_skill_recipe_helpers_resolve_real_widgets`, `real_pak_f5_bg_btn_10_11_resolve_from_real_f5_layout`) are in [skill_screen/tests.rs](../../crates/jx2-screens/src/host/skill_screen/tests.rs#L134) and [line 691](../../crates/jx2-screens/src/host/skill_screen/tests.rs#L691).
   - `bind_legacy_world_screen` (`pub(super)`): [layouts.rs](../../crates/jx2-screens/src/host/layouts.rs#L557) (calls `skill_screen::bind_legacy_f5_widgets` at line 563; `SpriteDimensions` is already imported via `use super::*;` from [host/mod.rs](../../crates/jx2-screens/src/host/mod.rs#L158)).
   - `sync_legacy_f5_route_layout` (`pub(super)`): [layouts.rs](../../crates/jx2-screens/src/host/layouts.rs#L890) (reloads F5 and rebinds via `bind_legacy_world_screen` at line 938).
   - `ScreenHost::with_archived_layout`: [host/mod.rs](../../crates/jx2-screens/src/host/mod.rs#L1136) (still installs both `shell.sprite_dimensions` at line 1147 and `host.pak_source` at line 1150).
   - `ScreenHost::handle_input_inner`: [host/mod.rs](../../crates/jx2-screens/src/host/mod.rs#L1676) (calls `ItemScreenController::handle_input` at line 1701 and `input_left_viewport` at line 1783); `try_reissue_left_hold_move` is at [host/mod.rs](../../crates/jx2-screens/src/host/mod.rs#L565); `handle_window_event` is at [host/mod.rs](../../crates/jx2-screens/src/host/mod.rs#L1526).
   - World-input gate & empty-ground click/hold dispatch: [input_viewport.rs](../../crates/jx2-screens/src/host/input_viewport.rs#L516-L590) (`input_left_viewport`).
   - `ItemScreenController::handle_input`: [controller.rs](../../crates/jx2-ui/src/item_screen/controller.rs#L312) (dispatches `shell.handle_with` at line 355).
   - `DawnUiShell::handle_with`: [dispatch.rs](../../crates/jx2-ui/src/shell/dispatch.rs#L70); `is_input_consumed_at`, `resize`, `reload_open_screen`, and `screen_at`: [shell/mod.rs](../../crates/jx2-ui/src/shell/mod.rs#L325), [L340](../../crates/jx2-ui/src/shell/mod.rs#L340), [L475](../../crates/jx2-ui/src/shell/mod.rs#L475), and [L693](../../crates/jx2-ui/src/shell/mod.rs#L693).
   - `UiTree::resolve_natural_sizes`, `hit_subtree`, and `widget_passes_alpha`: [tree/mod.rs](../../crates/jx2-ui/src/tree/mod.rs#L969), [L1093](../../crates/jx2-ui/src/tree/mod.rs#L1093), and [L1185](../../crates/jx2-ui/src/tree/mod.rs#L1185); `drag_candidate`: [window_drag.rs](../../crates/jx2-ui/src/event/window_drag.rs#L30); `stretch_of` / `image_spec`: [image.rs](../../crates/jx2-ui/src/widgets/image.rs#L134-L143) (`image_spec` re-exported at `jx2_ui::widgets::image_spec`); `quad_destination`: [renderer.rs](../../crates/jx2-ui/src/render/renderer.rs#L1026).
3. **Production F5 open/reload coverage:** Every production path that opens or reloads `LEGACY_F5_FRAME_HASH` routes through `bind_legacy_world_screen(screen, pak_source)`: [script_commands.rs](../../crates/jx2-screens/src/host/script_commands.rs#L387) (`OpenTarget::SkillsF5`), [world_social_scripts.rs](../../crates/jx2-screens/src/host/world_social_scripts.rs#L311) (`SCRIPT_CHAT_TOGGLE_F5`), [world_panel_sync.rs](../../crates/jx2-screens/src/host/world_panel_sync.rs#L510) (`PendingSkillUiCommand::Open`), [layouts.rs](../../crates/jx2-screens/src/host/layouts.rs#L938) (`sync_legacy_f5_route_layout`), and [input_post_shell.rs](../../crates/jx2-screens/src/host/input_post_shell.rs#L48) (`apply_world_shell_result`). No `skill_screen/` hit-test or draw path for `LEGACY_F5_FRAME_HASH` relies on the oversized `460` root width.
4. **Static binary note on `U-F5-HIT-2`:** In canonical `z_unpacked.exe`, `KUiSkillFrame` ctor (`0x00704a40`) installs vtable `0x008965b4`, which inherits `KWndImage::Init` (`0x00690ed0`) at `+0x0c` and `KWndImage::PtInWindow` (`0x00691230`) at `+0x14`. `KUiSkillFrame::LoadScheme` (`0x00704c00..0x00704e34`), `Initialize` (`0x007059a0..0x00705b19`), and `ActivePage` (`0x007048b0..0x007049cf`) contain no post-load `SetSize` call on `MainHead`; `KWndImage::Init` (`0x006910dc..0x0069113b`) only fills zero axes from `GetImageParam`, and `KWndImage::PtInWindow` checks pixel alpha only when `Trans != 0` (`m_Style & 1`, read at `0x00690f14..0x00690f32`). Dynamic runtime behavior of the original executable remains out of scope (`U-F5-HIT-2`) and does not block the Rust input fix.

## Addendum (2026-12-30) — TASK-22-100 Rust host verification

- **Artifacts and confidence** — Observed headlessly on the TASK-22-100 working tree based on `1d88d853e04c0edb22238397fb26585b1eee906b`. The four decoded layout hashes match §2. Read each member with `PakArchive::read_file_by_hash` from its selected archive and compute SHA-256 on the returned bytes to reproduce the comparison.
- **Reproduction** — Run `cargo test -p jx2-screens --lib f5_frame_` and `cargo test -p jx2-screens --test f5_input_geometry_tests` with the §2 archives installed. The [unit contracts](../../crates/jx2-screens/src/host/skill_screen/f5_frame_width_tests.rs) check the `233 × 392` sprite canvas, a synthetic 197-pixel width, a 120-pixel viewport clamp, and lookup fallbacks. The [host tests](../../crates/jx2-screens/tests/f5_input_geometry_tests.rs) exercise [the real session fixture](../../crates/jx2-screens/tests/f5_input_geometry_common/mod.rs).
- **Observed** — At 1024 × 768, `MainHead` stores and uses width 233 with height 391. The route 11 pad retains its 320-pixel width and owns relative `(300,100)`. On each tab, relative `(350,100)` produces a `MoveTo` at 100 ms. Ticks at 160 and 190 ms emit nothing. Motion to `(410,140)` at 280 ms reissues a move. Both destinations match the camera projection. After release at 290 ms, ticks at 410 and 470 ms and further motion emit nothing. Dragging by `(40,25)`, resizing to 1280 × 800 and back, switching routes 11 → 0 → 11, and reopening preserve the width correction. Without a sprite source the authored 460-pixel root still owns the same point.
- **Modal control** — A second source-backed host loads the archived input prompt `0x951c85d8` as its initial layout. At 1500 × 800, an S2C input prompt covers a tested point inside the former extension. The click emits no packet while the modal is present. Escape dismisses it and the same point emits `MoveTo`.
- **U-F5-HIT-1 remains open** — `Get-Process -Name jx2-client` found no running Rust client. This session has no interactive in-world client or desktop input tool to verify the original crop against live movement and controls. The packet tests use root-relative points. They do not establish the crop's absolute coordinates. Original-executable runtime parity (`U-F5-HIT-2`) remains outside [TASK-22-100](../tasks/FEAT-22/Task-22-100.md).
