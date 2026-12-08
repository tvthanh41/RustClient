# TASK-22-15A: Load, normalize, open, and bind top-left persistent player HUD `KUiRoleStatus` (`0x96211aae`) vitals & bars

- **Status:** `[x]` Completed
- **Severity:** `HIGH`
- **Complexity:** `[Complexity: High]`
- **Origin:** Planned (FEAT-22, Live Audit Track 4 `T4-04`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** `TASK-22-14B` (must be Completed)
- **Evidence:** [docs/evidence/minimap-radar-and-world-hud-assembly.md](../../evidence/minimap-radar-and-world-hud-assembly.md) — §3 and Addendum §3 (`0x96211aae` INI quirks, `BtnRank_01..03`, `._Parent=[Life]`, `Img18`, `ShadowColor` bars)

## Goal
Create `crates/jx2-screens/src/host/role_status_hud.rs`, normalize all real `0x96211aae` INI quirks (stripping `BtnRank_01..03`, fixing bracketed parents, hiding `Img18` & `StatusPic*`, retyping `*Txt`), open `KUiRoleStatus` on world entry, and render live HP/MP/Stamina/Exp bars and level.

## STOP — report back, do not improvise, if:
- Opening `0x96211aae` causes `pak_skin_atlas_tests` to report `missing > 0` after hiding `Img18` and `StatusPic*`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-screens/src/host.rs` (`ensure_persistent_hud_open`, `bind_legacy_screen_widgets`, `draw_list`), `crates/jx2-screens/src/host/mod.rs` (or module declarations in `host.rs`), and `crates/jx2-app/src/game_session.rs:2646` (`local_vitals`, `local_experience`).

## Steps
### Step 1 — `crates/jx2-screens/src/host/role_status_hud.rs`, layout normalization, widget binding & bar overlay
Create `crates/jx2-screens/src/host/role_status_hud.rs` (`pub const LEGACY_ROLE_STATUS_HASH: u32 = 0x9621_1aae;`):
1. `prepare_legacy_role_status_layout(doc: &mut LayoutDoc)`:
   - Strip `[BtnRank_01]`, `[BtnRank_02]`, `[BtnRank_03]` (since `[BtnRank]` lacks `AutoAglin=1`).
   - Normalize bracketed `._Parent=[Life]` / `[Mana]` / `[Sta]` -> `Life` / `Mana` / `Sta` (trim `[` and `]`).
2. `bind_legacy_role_status_widgets(screen: &mut OpenScreen)`:
   - Hide `Img18` (unsupported `18_32.png` — clear `Image` prop too so atlas never loads it), all `StatusPic*` (`StatusPic0..209`, `StatusPic1000..1021`), `LifeOuterWoundTxt`, `LifeInnerWoundTxt`, `txtStatusLeftTime`, `txtStatusLeftTime1`, `HealthExp`, `CustomStatePic`, `CustomStateDesc`, `StatusPicOffset`, `VirtualWnd`.
   - Set `w.class = WndClass::WndText` on `LifeTxt`, `ManaTxt`, `StaminaTxt`, `ExpTxt` (they omit `._WndType`).
   - Set `BtnRank` `$Label` = `"0"` (`// TODO(FEAT-22-15A): wire player rank once synced`).
3. `sync_role_status_hud(screen: &mut OpenScreen, session: &GameSession)`:
   - From `session.local_vitals()`: set `$Text` on `LifeTxt` (`"{hp}/{max_hp}"`), `ManaTxt` (`"{mp}/{max_mp}"`), `StaminaTxt` (`"{sta}/{max_sta}"`).
   - From `session.local_experience()`: set `$Label` on `BtnLevel` (`"{level}"`), `$Text` on `ExpTxt` (`"{exp}"`, `// TODO(FEAT-22-15A): wire next_level_exp table for %`), `$Label` on `Ico-Exp` (`"0%"`).
4. `draw_legacy_role_status_overlay(screen: &OpenScreen, session: &GameSession, part: &mut DrawList)`:
   - For `[Life]`, `[Mana]`, `[Sta]`, `[Exp]`: compute fill ratio `cur / max` (`0.0` for `Exp` until `next_level_exp` exists), and emit a right-to-left dark mask quad (`[0, 0, 0, 128]` from `ShadowColor`/`ShadowColorAlpha`) covering `[rect.x + fill_w .. rect.x + rect.w]` spliced behind `*Txt` labels.

### Step 2 — `crates/jx2-screens/src/host.rs`, load, open & draw `KUiRoleStatus`
Wire `LEGACY_ROLE_STATUS_HASH` into legacy layout loading (`prepare_legacy_role_status_layout`), `bind_legacy_screen_widgets`, `ensure_persistent_hud_open`, `ScreenHost::tick` (`sync_role_status_hud`), and `ScreenHost::draw_list` (`draw_legacy_role_status_overlay`).

### Step 3 — `crates/jx2-screens/tests/role_status_hud_tests.rs`, add normalization & vitals binding tests
Create `crates/jx2-screens/tests/role_status_hud_tests.rs` verifying:
- `BtnRank_01..03` stripped, `Ico-Life`/`Ico-Mana`/`Ico-Sta` parented under `Life`/`Mana`/`Sta`, `Img18` and all `StatusPic*` hidden.
- Live `local_vitals()` / `local_experience()` update `LifeTxt`, `ManaTxt`, `StaminaTxt`, `BtnLevel`, `ExpTxt`, and half-HP emits a `50%`-width right-aligned `ShadowColor` mask quad on `[Life]`.

Run: `cargo test -p jx2-screens --test role_status_hud_tests --test pak_skin_atlas_tests`
Expect: all tests pass, 0 failed (`missing == 0` in `pak_skin_atlas_tests`).

## Do NOT touch
- Buff/status icon display from `RenderFrame::local_statuses` (owned by `TASK-22-15B`)
- `ScreenLayer::Hud` layering (owned by `TASK-22-19`)

## Done when
- [x] `KUiRoleStatus` (`0x96211aae`) opens on world entry with all real INI quirks normalized, `Img18`/`StatusPic*` hidden, vitals/level bound, and `ShadowColor` masks rendered
- [x] `role_status_hud_tests` passes (production caller: `ScreenHost::ensure_persistent_hud_open`, `tick`, `draw_list`)
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test role_status_hud_tests --test pak_skin_atlas_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test role_status_hud_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-08: Completed and approved (loaded, normalized, opened, and bound KUiRoleStatus 0x96211aae vitals, level, and spliced ShadowColor bars; 46 scoped tests with missing==0 + clippy + fmt green).
