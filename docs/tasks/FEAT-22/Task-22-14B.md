# TASK-22-14B: Bind minimap & regional map `txtSceneName`, `txtScenePos`, `txtFlagPos`, and `txtTime` (`time_setting.ini`)

- **Status:** `[x]` Completed
- **Severity:** `HIGH`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Audit Track 4 `T4-02`, `T4-03`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1h — stop and re-plan before exceeding 2h
- **Depends on:** `TASK-22-14A` (must be Completed)
- **Evidence:** [docs/evidence/minimap-radar-and-world-hud-assembly.md](../../evidence/minimap-radar-and-world-hud-assembly.md) — §2 and Addendum §2 (`0x16b2be43` `/` delimiter TCVN3 `HourName`)

## Goal
Populate `txtSceneName`, `txtScenePos`, `txtFlagPos`, and `txtTime` (from `\ui\common\time_setting.ini` `0x16b2be43` split on `/`) every tick on `KUiMiniMap` (`0xa1b1d57c`) and `KUiMap` (`0x7d4f1e51`), replacing `-/-` placeholders with live map coordinates.

## STOP — report back, do not improvise, if:
- `0x16b2be43` is missing from test PAKs without falling back cleanly to the 12 built-in shichen strings.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-screens/src/{minimap.rs, world_map.rs, host.rs}` (`WorldMapOverlay::last_dest_mps` at `world_map.rs:197`, `txtTime` hidden at `world_map.rs:110`).

## Steps
### Step 1 — `crates/jx2-screens/src/{world_map.rs, minimap.rs}`, expose `last_dest_mps`, parse `0x16b2be43`, and add `sync_minimap_widgets`
1. In `world_map.rs`: add `pub(crate) fn last_dest_mps(&self) -> Option<WorldMpsCoord> { self.last_dest_mps }`. Keep `txtTime` hidden on `0x7d4f1e51` (regional map does not display shichen clock).
2. In `minimap.rs`:
   - Add `pub const LEGACY_TIME_SETTING_INI_HASH: u32 = 0x16b2_be43;` and `parse_shichen_names(bytes: &[u8]) -> [String; 12]` decoding TCVN3 via `jx2_text::tcvn3_to_utf8` and splitting `HourName=` on **`/`** (NOT `|`), ignoring the trailing empty segment, with built-in fallback `["Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi", "Thân", "Dậu", "Tuất", "Hợi"]`.
   - Implement `pub fn sync_minimap_widgets(screen: &mut OpenScreen, map_name: &str, player_mps: Option<WorldMpsCoord>, flag_mps: Option<WorldMpsCoord>, shichen: Option<&str>)`:
     - `txtSceneName`: `map_name` (fallback `""`).
     - `txtScenePos`: `format!("{}/{}", mps.x / 256, mps.y / 512)` (JX2 display coords) when `Some(mps)` else `"-/-"`.
     - `txtFlagPos`: `format!("{}/{}", f.x / 256, f.y / 512)` when `Some(f)` else `""`.
     - `txtTime`: `shichen` when `Some(s)` (only on `0xa1b1d57c`).

### Step 2 — `crates/jx2-screens/src/host.rs`, call `sync_minimap_widgets` in `ScreenHost::tick`
In `ScreenHost::tick`: load `shichen_names: [String; 12]` once from `PakSpriteSource::archives()` (`LEGACY_TIME_SETTING_INI_HASH`, fallback built-in), compute deterministic shichen index `((world.session.sim_elapsed_ms() / 120_000) % 12) as usize` (`// TODO(FEAT-22-14B): replace with server-synced game clock`), and call `sync_minimap_widgets` for open `LEGACY_MINIMAP_HASH` (`0xa1b1d57c`, with `Some(shichen)`) and `LEGACY_WORLD_MAP_HASH` (`0x7d4f1e51`, with `None`).

### Step 3 — `crates/jx2-screens/tests/minimap_radar_tests.rs`, add text-binding & `time_setting.ini` tests
Add tests verifying:
- `parse_shichen_names` splits `/` (not `|`) and yields all 12 Vietnamese shichen names (`[0] == "Tý"`, `[11] == "Hợi"`).
- `ScreenHost::tick` updates `txtSceneName`, `txtScenePos` (`x/256, y/512`), `txtFlagPos` (when destination is set), and `txtTime` on `0xa1b1d57c`, while keeping `txtTime` hidden on `0x7d4f1e51`.

Run: `cargo test -p jx2-screens --test minimap_radar_tests --test minimap_tests --test world_map_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `DEFAULT_ATLAS_SIZE` / `*24.jpg` rendering (completed in `TASK-22-14A`)
- `KUiRoleStatus` (owned by `TASK-22-15A`)

## Done when
- [x] `txtSceneName`, `txtScenePos`, `txtFlagPos`, and `txtTime` (`0x16b2be43` `/` delimiter) update live on `ScreenHost::tick`
- [x] `minimap_radar_tests` passes (production caller: `ScreenHost::tick` -> `sync_minimap_widgets`)
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test minimap_radar_tests --test minimap_tests --test world_map_tests --test pak_skin_atlas_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test minimap_radar_tests --test minimap_tests --test world_map_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-08: Completed and approved (parsed 0x16b2be43 TCVN3 shichen names with '/' delimiter, bound txtSceneName/txtScenePos/txtFlagPos/txtTime in ScreenHost::tick while keeping regional txtTime hidden; scoped tests + clippy + fmt green).
