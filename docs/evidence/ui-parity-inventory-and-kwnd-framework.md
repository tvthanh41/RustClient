# Evidence: UI Element Parity Inventory and `KWnd*` Framework Audit

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` (14 PAKs mounted in `EopiVip.ini` priority order: `0=shiina.pak` through `15=UpdateP_c.pak`); workspace `HEAD 0a38f025`
- **Date:** 2026-12-31
- **Confidence:** observed (PE RTTI census of `z_unpacked.exe`, direct PAK extraction of 166 legacy INIs and 1,707 uncompressed SPR headers, headless WGPU renders via `render_f3_f4_f5_demo`, live `jx2-screens` parity tests); derived (disjoint verdict rollup across all 5 audit files)
- **Reproduce:**
  - `cargo test -p jx2-ui --test render_f3_f4_f5_demo -- --nocapture`
  - `cargo test -p jx2-screens --test hud_resolution_anchoring_tests --test hud_zorder_layering_tests --test screen_layout_geometry_tests -- --nocapture`
  - Python PAK & RTTI audit scripts against `D:\Games\Volam\Client-2021-Offline-Original\EopiVip.ini` and `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`255` Rust hash constants scanned: `166` legacy PAK INIs, `4` legacy SPRs, `85` synthetic/absent hashes; `249` `KUi*` and `57` `KWnd*` RTTI classes verified)
- **Used by:** `TASK-15-50-01`, `TASK-15-50-02`, `TASK-15-50-03`, `TASK-15-50-04`

## 1. Scope and Cross-File Verdict Rollup

This audit covers every UI element across `crates/jx2-ui/src/**`, `crates/jx2-screens/src/**`, all `57` legacy `KWnd*` RTTI classes, and all `249` legacy `KUi*` RTTI classes in `z_unpacked.exe` at commit `0a38f025`. Detailed element-level tables are split across five disjoint evidence files:

1. `ui-parity-inventory-and-kwnd-framework.md` (this file) — `jx2-ui` framework, layout engine, text/font pipeline, sprite/DDS loader, modal/Esc/tooltip/z-order, and `KWnd*` widgets (`15` audited rows).
2. `ui-parity-login-role-options.md` — Startup, Logo, Loading, LoginBG, Login, RealmSelect, ConnectInfo, DynamicPassword (2FA), AntiPlug, RoleSelect, RoleCreate, Esc/SystemMenu, Options (`13` audited rows).
3. `ui-parity-hud-minimap-chat-social.md` — All 18 world-entry persistent HUDs, Regional/WorldMap/InputPos, FaceSelector, PlayerInteract, Party, Guild, Friends, Mail (`27` audited rows).
4. `ui-parity-character-inventory-skills.md` — F3 Character Sheet (frame + 5 tabs + 3D previews), F4 Inventory (bag + ext bag + lock op + sort prompt), F5 Skills (frame + 22 route trees + live skill + book + appendix + popup + level picker), and item tooltip (`17` audited rows).
5. `ui-parity-economy-quests-and-parity-screens.md` — Storage, Shop, EquipShop, OfflineTrade, Trade, Stall, IBShop, F11 Quest Log, NPC Dialogs, 20 `ParityHostStates` modules, and the 24 unimplemented legacy `KUi*` screens (`59` audited rows).

Total audited inventory rows across all five files: **131** (`87 MATCH`, `17 MISMATCH`, `25 MISSING`, `2 NOT_VERIFIED`).

## 2. `jx2-ui` Framework & `KWnd*` Element Inventory

| ElementID | Screen | Rust source | Legacy source | Status |
| :--- | :--- | :--- | :--- | :--- |
| `UI-FW-01` | Core 2D `KWnd*` Widgets (14 base + 24 extended) | `crates/jx2-ui/src/widgets/registry.rs:49-147` | `z_unpacked.exe` RTTI (`57` `KWnd*` classes; `22` `._WndType` values in active INIs) | `MATCH` |
| `UI-FW-02` | `KWndChessBoard` / `KWndChessInfo` | `crates/jx2-ui/src/widgets/registry.rs:95-98` | `z_unpacked.exe` RTTI `KWndChessBoard`, `KWndChessInfo` | `MISMATCH` |
| `UI-FW-03` | `KWndIE` (Embedded Browser Control) | *(none — falls through to `WndClass::Unknown`)* | `z_unpacked.exe` RTTI `KWndIE` | `MISSING` |
| `UI-FW-04` | Internal `KWnd*` Infrastructure (4 non-widget classes) | *(non-widget engine internals)* | `z_unpacked.exe` RTTI `KWndTypeManager`, `KWndHelpCenterData`, `KWndDefaultHelpResponder`, `KWndMsgPeeker` | `MATCH` |
| `UI-FW-05` | `KWndWindow::AutoAlignAxis` (`XAglinType=0,1,3` + `_01..03`) | `crates/jx2-ui/src/layout/engine.rs:869-923` | `z_unpacked.exe` `0x00639f90..0x0063a048`, `0x0063a840..0x0063ab42` | `MATCH` |
| `UI-FW-06` | `KWndWindow::AutoAlignAxis` Type-2 Proportional Scaling | `crates/jx2-ui/src/layout/engine.rs:873-876` | `z_unpacked.exe` `0x00639fd0` (scale table `0x008fbaf8`) | `MISMATCH` |
| `UI-FW-07` | Multi-Resolution INI Overrides (`Left_1024/1280/1920`) | `crates/jx2-ui/src/layout/engine.rs:933-999` | `z_unpacked.exe` `0x0063a94e..0x0063a9f5` | `MATCH` |
| `UI-FW-08` | WPF-style Panel Layout (`Dock`/`Stack`/`Canvas`) | `crates/jx2-ui/src/layout/engine.rs:627-865` | `ui.pak` (`62` sections with `LayOut_Type`) | `MATCH` |
| `UI-FW-09` | INI Parser (inline `;` comments, `$` TCVN3/GBK decode, `._prototype`) | `crates/jx2-ui/src/layout/ini.rs:1-120` | `shiina.pak`/`ui.pak` (e.g. `Top=515;683` in `0xf9a4d907`) | `MATCH` |
| `UI-FW-10` | Runtime Font Loading (`font.pak` ASF `AsfAlphaMode::Exact`) | `crates/jx2-screens/src/host/mod.rs:1975-2003` | `D:\Games\Volam\Client-2021-Offline-Original\data\font.pak` | `MATCH` |
| `UI-FW-11` | Built-in Bitmap Fallback Font (`startup_fonts()`) | `crates/jx2-screens/src/host/mod.rs:2005-2041` | `data\font.pak` (full Vietnamese/TCVN3 + CJK glyph coverage) | `MISMATCH` |
| `UI-FW-12` | External DDS-in-SPR Frame Decoding (`is_dds_spr()`) | `crates/jx2-ui/src/render/sprites.rs:205-219`, `renderer.rs:19` | `PakSpriteSource` hash-only lookup (`decode_frame_with_reader(..., None, |_| None)`) | `NOT_VERIFIED` |
| `UI-FW-13` | `WndEffect` / `.3e` UI 3D Effect Pass | `crates/jx2-screens/src/role_preview.rs:709`, `crates/jx2-ui/src/render/draw_list/emit.rs:323-338` | `z_unpacked.exe` `KWndEffect` (`0x00761a80`, `RU_T_3D_EFFECT 0x0d`) | `MISMATCH` |
| `UI-FW-14` | Modal Blocking, SmartEsc, Click-Through & Z-Order Partition | `crates/jx2-ui/src/shell/dispatch.rs:87-129`, `crates/jx2-ui/src/shell/modal.rs` | `z_unpacked.exe` `KUiBase` modal/HUD/normal z-order & Esc stack | `MATCH` |
| `UI-FW-15` | Tooltip Engine (`KMouseOver` 400ms, 156..300px wrap, rich-text) | `crates/jx2-ui/src/widgets/tooltip.rs:15-211` | `z_unpacked.exe` `KMouseOver` (`0x007156f0`, `0x00715800..0x007162b8`) | `MATCH` |

## 3. Detailed Findings & Measured Values

### `UI-FW-02` (`MISMATCH`) — `KWndChessBoard` / `KWndChessInfo`
- **Rust:** `crates/jx2-ui/src/widgets/registry.rs:95-98` maps both `WndClass::WndChessBoard` and `WndClass::WndChessInfo` to `Behavior::Window` (draws only an optional static `Image=`, with no board grid, piece placement, or chess state rendering).
- **Legacy:** `z_unpacked.exe` defines dedicated `KWndChessBoard` and `KWndChessInfo` widget classes with custom paint/input behavior.
- **Confidence:** `observed` (Rust source & PE RTTI).

### `UI-FW-03` (`MISSING`) — `KWndIE`
- **Rust:** No `WndIE` variant or embedded web-view handler exists in `crates/jx2-ui/src/layout/model.rs` or `registry.rs`.
- **Legacy:** `z_unpacked.exe` RTTI includes `KWndIE` (Win32 ActiveX/IE host used for in-client web announcements).
- **Confidence:** `observed` (PE RTTI + full crate source scan).

### `UI-FW-06` (`MISMATCH`) — `AutoAlignAxis` Type-2 Scaling Formula
- **Rust:** `crates/jx2-ui/src/layout/engine.rs:873-876` computes `((coord + size/2.0) * current / base - size/2.0) as i32` using continuous `current / base` (`1.28` for `1024/800` and `768/600`; `1.6` for `1280/800`).
- **Legacy:** `z_unpacked.exe` `0x00639fd0` indexes discrete scale table `0x008fbaf8 = [1.0, 1.1816666, 1.3333334, 1.8]` for display modes `0..3` (`800×600`, `1024×768`, `1280×800`, `1920×1080`). At `1920×1080` (`1080/600 = 1.8`) Y matches exactly, while at `1024×768` (`1.28` vs `1.1816666`) and `1280×800` (`1.6` vs `1.3333334`) Type-2 widgets (`KUiNewsMessage`, `KUiTrade`, `KUiWorldmap`, and 27 default-type sections) shift by up to ~30–100 px compared to legacy.
- **Confidence:** `observed` (`docs/evidence/hud-autoalign-and-client-logging.md` §1.3 & `engine.rs:873-876`).

### `UI-FW-11` (`MISMATCH`) — Built-in Fallback Bitmap Font Coverage
- **Rust:** When `font.pak` is available, `load_runtime_fonts_from_vfs` (`crates/jx2-screens/src/host/mod.rs:1975-2003`) loads legacy ASF fonts with `AsfAlphaMode::Exact` (`MATCH`). When `font.pak` is absent, `startup_fonts()` (`mod.rs:2005-2041`) synthesizes only ASCII codes `37..=122` at `12×12` (`AsfAlphaMode::Binarize`), dropping space-adjacent punctuation (`33..36`, `123..126`), all Vietnamese diacritics, and all CJK glyphs.
- **Legacy:** Always requires `data\font.pak` (`EopiVip.ini` slot `1=font.pak`) with full TCVN3/GBK ASF glyph tables.
- **Confidence:** `observed` (`mod.rs:2005-2041`).

### `UI-FW-12` (`NOT_VERIFIED`) — External DDS-in-SPR Frame Decoding
- **Rust:** `PakSpriteSource::frame` (`crates/jx2-ui/src/render/sprites.rs:212`) calls `sprite.decode_frame_with_reader(index, None, |_| None)`, so any `.spr` referencing external `.dds` frames returns `None` and is tallied in `RenderStats::quads_missing` (`renderer.rs:19`).
- **Legacy:** `1,707` uncompressed SPR headers scanned across `shiina.pak`, `update.pak`, `update_c.pak`, `ui.pak`, and `uimage.pak` showed `0` with `colors == 0` (DDS-SPR), but NRV2B-compressed SPR entries and `spr.pak`/`image.pak` were not exhaustively decoded for DDS-SPR headers.
- **Verification Plan:** Decode headers of all compressed SPR entries referenced by active UI INIs across all 14 mounted PAKs to confirm whether any UI widget actually references a DDS-backed `.spr`.
- **Confidence:** `observed` (Rust limitation & uncompressed scan); `inferred` (compressed UI SPRs).

### `UI-FW-13` (`MISMATCH`) — `WndEffect` / `.3e` UI 3D Effect Pass
- **Rust:** `crates/jx2-ui/src/render/draw_list/emit.rs:323-338` can emit `ExternalQuad` for `Behavior::EffectView`, but `crates/jx2-screens/src/role_preview.rs:709` (`TODO(FEAT-15-46-03): Render cached effects in a .3e pass`) and `crates/jx2-screens/src/host/battlefield.rs:663` do not render `.3e` particle/glow effects into those textures.
- **Legacy:** `KWndEffect` (`z_unpacked.exe 0x00761a80`, `RU_T_3D_EFFECT 0x0d`) renders live `.3e` effects inside UI widgets.
- **Confidence:** `observed` (`role_preview.rs:709`, `battlefield.rs:663`, `kwnd-widget-framework-and-layout-parity.md` §1.1 #44).

## 4. Visual Evidence Captured (Headless WGPU)

Executed `cargo test -p jx2-ui --test render_f3_f4_f5_demo -- --nocapture` (4/4 passed in 1.23s; scratch copies saved to `%TEMP%\ui_parity_review\`):
- `render_f3_role_equip_0x3C652479.png` (`420×490`, `107,303` bytes): `quads=22, texts=5, batches=7, vertices=708`.
- `render_f4_bag_0x2B542C79.png` (`510×480`, `275,173` bytes): `quads=22, texts=4, batches=8, vertices=372`.
- `render_f5_skills_0x0A535919.png` (`420×490`, `221,674` bytes): `quads=24, texts=0, batches=1, vertices=144`.
- `render_f3_f4_combined_1024x768.png` (`1024×768`, `385,595` bytes): `quads=284, texts=9, batches=14, vertices=2,520`.

## Addendum (2027-01-01) — Independent Re-Verification

Re-verification against `HEAD 0a38f025` and `docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md` refines two framework findings:
- **`UI-FW-12` (External DDS-in-SPR) -> `FALSE_POSITIVE` (not a parity gap):** `docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md` audited `4,355` `.spr` files across the 2021 shipped PAKs and confirmed `0` DDS `.spr` and `0` `.dds` entries. No remediation task is needed.
- **`UI-FW-03` (`KWndIE`) -> `OUT_OF_SCOPE_OR_OBSOLETE`:** Win32 ActiveX Internet Explorer host; non-portable and not required for the cross-platform Rust client. No remediation task is created.
- **`UI-FW-06`, `UI-FW-11`, `UI-FW-13`, `UI-FW-02` -> `VALID`:** Each confirmed against exact source lines and split into individual tasks `TASK-15-50-01`..`TASK-15-50-04`.

## Addendum (2027-01-01 — Task Review)

Independent code/binary review of `TASK-15-50-01`..`TASK-15-50-04` refines all four framework verdicts:

- **`UI-FW-06` (`TASK-15-50-01` retracted -> `NOT_A_BUG / INTENTIONAL_IMPROVEMENT`):** Continuous `current / base` scaling was intentionally chosen in `TASK-22-40A` (`U-22-40-1`, locked in `crates/jx2-ui/tests/layout_engine_tests.rs:271-294`) because `0x008fbaf8 = [1.0, 1.1816666 (709/600), 1.3333334 (800/600), 1.8 (1080/600)]` bakes in the rejected Win32 windowed height `709` and applies `1.8` uniformly to X at `1920×1080` (shifting an `x=400` center 240 px left).
- **`UI-FW-02` (`TASK-15-50-04` retracted -> `INVALID / DEFERRED_TO_R-21`):** `0x3fe8_b771` is an unrelated rich-text INI (real `KUiStateChess` `\ui\第三版\山河社稷图.ini` hash is `0x6135_72f2`, see `legacy-pak-ui-replacement-and-hash-recovery.md` Addendum 2027-01-01). `KWndChessBoard::Init` (`0x00762fad..0x00763140`) delegates to `KWndImage::Init` and composes child widgets rather than custom-drawing a chess grid, and `KUiStateChess` has 0 callers in `crates/`.
- **`UI-FW-11` (`TASK-15-50-02` updated):** `glyph_rows` (`crates/jx2-screens/src/host/mod.rs:1917-1973`) is missing 23 printable ASCII characters (`32..=36`, `123..=126`, plus 14 interior codes `38, 39, 40, 41, 44, 59, 61, 64, 91..=96`). OS font fallback for Vietnamese/CJK when `font.pak` is absent is blocked in `crates/jx2-render/src/text/renderer.rs:386-399` (`resolve_glyph_slot_with_fallback` early-returns `None` on TCVN3 glyphs blank in `startup_fonts()`) and `crates/jx2-ui/src/render/renderer.rs:144-169, 485` (`UiRenderer` owns no `FallbackFont`/`glyph_texture` and calls `emit_text_vertices`), not `FontSet::from_fonts`.
- **`UI-FW-13` (`TASK-15-50-03` updated):** Actual method is `RolePreviewRenderer::render_to_view` (`crates/jx2-screens/src/role_preview.rs:663`). Requires sub-viewport/scissor + depth-preserving (`LoadOp::Load`) support on `EntityRenderPipeline` (`crates/jx2-render/src/entity_pipeline/scene_pass.rs:50-190`) and extracting camera-independent `.3e` evaluator helpers from `crates/jx2-screens/src/world_renderer/vfx_3e.rs`.
