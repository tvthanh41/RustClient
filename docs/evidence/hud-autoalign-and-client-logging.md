# Evidence: Legacy `AutoAglin` HUD Anchoring and `jx2-client` Diagnostic Logging

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `D:\Games\Volam\Client-2021-Offline-Original\data\{shiina,update_c,ui}.pak` (491 `ui.pak` entries scanned); live log `D:\Games\Volam\Client-2021-Offline-Original\logs\jx2-client.log` (75 lines, 9 sessions)
- **Date:** 2026-12-09
- **Confidence:** observed (disassembly, INI census, log); derived (Rust mapping at `HEAD b98ae60`)
- **Reproduce:** `objdump -d -M intel --start-address=0x00639f90 --stop-address=0x0063a048 z_unpacked.exe`; `objdump -d -M intel --start-address=0x0063a840 --stop-address=0x0063ab42 z_unpacked.exe`; extract UI INIs by hash from the PAKs.
- **Used by:** TASK-22-31A, TASK-22-31B, TASK-22-40A, TASK-22-40B

## 1. Legacy anchoring algorithm (observed)

1. `KWndWindow::Init` (`0x0063a840..0x0063ab42`) reads authored `Left/Top/Width/Height` (800×600 space), then `Wnd_GetScreenSize` (`0x006386d0`) applies exact-size overrides `Left_1024/Top_1024` (w=`0x400`), `Left_1280/Top_1280` (`0x500`), `Left_1920/Top_1920` (`0x780`).
2. `AutoAglin` (`0x0063aa00`, default `0`): when non-zero, mode = `1` for `h ∈ {768,709}`, `2` for `w==1280`, `3` for `h ∈ {1080,999}`; reads `XAglinType` (default **2**, `0x0063aa75`) and `YAglinType` (default **2**, `0x0063aaab`); calls `AutoAlignAxis(&left,width,mode,xType,800,screen_w)` (`0x0063aa9c`) and `AutoAlignAxis(&top,height,mode,yType,600,screen_h)` (`0x0063aad2`); then formats `%s_%02d` (`0x0063aae0`) and overrides `Left/Top` from `[<section>_01|_02|_03]` when present.
3. `KWndWindow::AutoAlignAxis` (`0x00639f90..0x0063a048`, jump table `0x0063a038`), runs on **roots and children**, always relative to the **viewport** `(800,600) → (screen_w,screen_h)` (not parent size):

| Type | Behavior | VA |
| :-- | :-- | :-- |
| `0` | unchanged (left/top anchor) | `0x0063a026` |
| `1` | `coord += cur - base` (right/bottom anchor) | `0x00639fb3` |
| `2` (default) | `center = coord + size/2; coord = trunc(center*scale - size/2)`; legacy scale table `0x008fbaf8` = `[1.0, 1.1816666, 1.3333334, 1.8]`, continuous equivalent `scale = cur/base` | `0x00639fd0` |
| `3` | `coord += (cur - base)/2` (center) | `0x0063a011` |

4. `KUiPlayerBar::LoadScheme` (`0x00677822..0x006778ac`) inits `[WndMain]` (`0x0c294e41`); windowed (`[0xb8f4cc]==0`) subtracts `0x3b` (59) for mode 1 and `0x51` (81) for mode 3 from the hardcoded fullscreen `Top`.
5. `ui.pak` census: 77 root + 42 child sections use `AutoAglin=1`; `XAglinType` 0=26, 1=16, 2=1, 3=49, default=27; `YAglinType` 0=30, 1=16, 3=46, default=27.

## 2. Persistent HUD audit (Rust `LEGACY_*_HASH` vs behavior at `HEAD`)

| HUD / hash | Root `(L,T WxH)` | Auto/X,Y | `_01..03` | Behavior on resize |
| :-- | :-- | :-- | :-- | :-- |
| `KUiMiniMap` `0xa1b1d57c` | `[wndMain]` `(649,0 150x170)` | 1 / 1,0 | none | stuck at `x=649` |
| `KUiSystemStatus` `0x3c92c2b5` | `[Main]` `(660,2 132x22)` | 1 / 1,0 | none | stuck |
| `KUiMsgCentrePad` `0x181bce67` + `KUiPlayerBar` `0x0c294e41` (12-icon toolbar) | `[Main]` `(0,354 800x246)` | 1 / 0,1 | none (`WndMain_01..03` zeroed by `compose_legacy_chat_layout`, `crates/jx2-screens/src/host/chat.rs` ~124-172) | chat + toolbar stuck at `y=354` (icons `y=572`) |
| `KUiGatherProgress` `0xcef6b2cb` | `(354,510 146x17)` | 1 / 3,1 | none | stuck |
| `KUiQuickBar` `0xf6ac8088` | `(-1,554 380x44)` | 1 / 0,1 | 3 (`-2, 721/753/1033`) | OK at 1024×768/1920×1080; wrong at 1280×960, 1280×720, 2560×1440 |
| `KUiSkillBar` `0xbf32c1af` | `(395,548 103x44)` | 1 / 0,1 | 3 (`396, 715/747/1027`) | same as QuickBar |
| `KUiInteractiveBar` `0xf9a4d907` | `[WndMain]` `(544,515 248x23)` | 1 / **0**,1 | 3 (`768/1024/1664, 680/756/1036`) | INI quirk: `XAglinType=0` but `_01..03` hardcode `544+(W-800)` → must be `1` |
| `KUiRoleStatus` `0x96211aae`, `KUiTeamOverview` `0x0fd376e4` | top-left | 0 | none | OK |
| `KUiRegionalMap` `0x7d4f1e51` | `(526,0 274x294)` | 1 / 1,0 | none | stuck |
| `KUiF4Inventory` `0x4b7593bb` | `[MainHead]` `(571,160 228x400)` | 1 / 1,1 | none | stuck |
| Centered modals (`Options 0xa6e77a63`, `SystemMenu 0xb2b0d28a`, `Prompt 0x6c932e86`, `NpcMsgSel 0xd7a95ff2`, `GetString 0x951c85d8`, `EquipShop 0x6d508f6f`, `PartyPanel 0xff78f807`, `TaskCancel 0x425c3f5d`, `Login 0x7676fac8`, `RealmSelect 0x2a89b2eb`, `WorldMap 0xbeade0c7`) | 800×600 | 1 / 3,3 or 2,2 | none | stuck top-left |

Rust root causes (observed): (1) `apply_auto_align_children` (`crates/jx2-ui/src/layout/engine.rs` ~840-881) implements an unverified guess (`1=center, 2=bottom-right, 3=stretch in parent`, default none) pinned by `crates/jx2-ui/tests/layout_engine_tests.rs` ~246-257; (2) it visits only children — roots never run `AutoAglin` (`engine.rs` ~548-555; `crates/jx2-ui/src/shell/mod.rs` ~409-449, 579-600; pinned by `shell_resize_tests.rs` ~33-54); (3) recomputation must start from authored `widget.props` `Left/Top` to be idempotent; (4) `select_resolution_variants` (`crates/jx2-ui/src/tree/mod.rs` ~628-668) uses one tier match for both `Image=` selection and `_NN` `Left/Top` overrides, so `(1280,_)` applies the `_02` (1280×800) coordinates to 1280×960/1280×720 (both offered by `LEGACY_RESOLUTIONS`, `crates/jx2-app/src/config.rs` ~32-37); (5) `prepare_legacy_interactive_bar_layout` (`crates/jx2-screens/src/host/world_huds.rs` ~143-170) does not normalize the `XAglinType=0` quirk. Overlays read `widget.absolute`/viewport live (no stale rect caches).

## 3. Client logging (observed)

1. `crates/jx2-screens/src/main.rs` ~711-728: `cfg!(debug_assertions)` sends logs to stderr only; only release opens `<install_root>/logs/jx2-client.log` (append, unbounded, no session banner).
2. `crates/jx2-screens/Cargo.toml` `tracing-subscriber = "0.3"` lacks `env-filter`; `parse_rust_log_level()` (`main.rs` ~677-693) accepts only a bare level and silently falls back to `INFO` for directive strings.
3. Tracing call census: `jx2-net` 0, `jx2-protocol` 0, `jx2-combat` 0, `jx2-item` 0, `jx2-social` 0, `jx2-quest` 0, `jx2-nav` 0, `jx2-vfs` 0, `jx2-ui` 1, `jx2-render` 4, `jx2-app` 10 (2 `warn!` in `game_session.rs`), `jx2-screens` 38, `jx2-world` 36. A full live session wrote 7 lines (no login, connect, map, packet, item, NPC, movement, skill, or resize lines).
4. `tracing-subscriber 0.3.23` is already in `Cargo.lock`; no new external crate is required. Choke points: Bishop/GS lifecycle (`crates/jx2-screens/src/host.rs` ~8830-9214, `game_transport.rs` ~72-160), C2S drain (`host.rs` ~9485-9514), S2C dispatch (`crates/jx2-app/src/game_session.rs` ~2994-3060), item use (`game_session.rs` ~3734-3807), click-move (`game_session.rs` ~4574-4613), resize (`main.rs` ~477-503, `host.rs` ~3089-3099), asset fallbacks (`world_renderer.rs` ~196-255, ~394-466; `role_preview.rs` ~640-665).

## 4. Unknowns

- **U-22-40-1** Windowed-mode `Top` adjustments (`0x3b`/`0x51`, §1.4) apply to the client's window decoration model; Rust renders to the full inner size, so they are not ported (owner TASK-22-40A: confirm against the live window before closing).
- **U-22-40-2** *(Resolved 2026-12-09 -> [TASK-22-41](../tasks/FEAT-22/Task-22-41.md))*: 491-INI `AutoAglin` PAK census confirmed `KWndWindow::Init` (`0x0063a840`) applies `AutoAlignAxis` to both roots and children, and `KUiConnectInfo` (`0x83a1ad7d`) is the sole active-screen root-vs-child mismatch (`[RuningImgBg]` is the real legacy root while `[Main]` is unused). See [login-server-select-and-connect-info.md](login-server-select-and-connect-info.md) Addendum (2026-12-09).
