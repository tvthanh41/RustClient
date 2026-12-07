# TASK-22-08A: Parse `connectings.ini` `[List]` regions and `[TopServers]` into `RealmCatalog` and wire `main.rs` startup

- **Status:** `[x]` Completed
- **Severity:** `MEDIUM`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Audit Track 2 `T2-03`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** `TASK-22-07B` (must be Completed)
- **Evidence:** [docs/evidence/login-server-select-and-connect-info.md](../../evidence/login-server-select-and-connect-info.md) — §3 (`connectings.ini` structure) and Addendum §5 (`[TopRegion_*]` ignored)

## Goal
Add `RealmCatalog` (`RealmRegion` + `TopServerEntry`), implement byte-level TCVN3-safe `parse_connectings_catalog` and `load_login_catalog` in `install_root.rs`, and wire `ScreenHost::with_login_catalog*` and `main.rs::init_login` so production startup loads real regions and top servers.

## STOP — report back, do not improvise, if:
- Any `RealmEntry` field (`id`, `name`, `addr`) would need to change (keep `RealmEntry` untouched for all existing tests).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-screens/src/{bishop_session.rs, install_root.rs, host.rs, main.rs}` and `crates/jx2-screens/tests/install_root_tests.rs`.

## Steps
### Step 1 — `crates/jx2-screens/src/bishop_session.rs`, add `RealmRegion`, `TopServerEntry`, `RealmCatalog`
Keep `RealmEntry { pub id: u32, pub name: String, pub addr: String }` unchanged. Add and re-export from `crates/jx2-screens/src/lib.rs`:
- `pub struct RealmRegion { pub index: usize, pub name: String, pub servers: Vec<RealmEntry> }`
- `pub struct TopServerEntry { pub region_index: usize, pub server_index: usize, pub entry: RealmEntry }`
- `pub struct RealmCatalog { pub regions: Vec<RealmRegion>, pub top_servers: Vec<TopServerEntry> }`
- `impl RealmCatalog`: `pub fn from_flat(realms: Vec<RealmEntry>) -> Self` (wraps `realms` in 1 default region named `"Cụm máy chủ"` so existing flat tests remain compatible), `pub fn all_realms(&self) -> Vec<RealmEntry>`.

### Step 2 — `crates/jx2-screens/src/install_root.rs`, add byte-level `parse_connectings_catalog` & `load_login_catalog`
1. Implement `pub fn parse_connectings_catalog(bytes: &[u8], default_port: u16) -> RealmCatalog`:
   - Decode raw `&[u8]` directly (using UTF-8 when valid, otherwise `jx2_text::tcvn3_to_utf8` — do **NOT** call `String::from_utf8_lossy`, which corrupts TCVN3 bytes!).
   - Parse `[List]` (`RegionCount`, `Region_0..N`) and each `[Region_i]` (`Count`, `<j>_Title`, `<j>_Address`).
   - Explicitly ignore `[TopRegion_*]` (`TopRegionCount`, `TopRegion_0`).
   - Parse `[TopServers]` (`Count`, `<k>_Server=region_idx,server_idx`) matching by `(region_idx, server_idx)`, safely dropping dangling references.
2. Implement `pub fn load_login_catalog(install_root: Option<&Path>, bishop_addr_override: Option<&str>) -> RealmCatalog` passing raw `&bytes` from `settings\connectings.ini` into `parse_connectings_catalog` (handling `BISHOP_ADDR` override / localhost fallback identically to `load_login_realms`). Keep `parse_connectings_ini` / `load_login_realms` intact for callers.

### Step 3 — `crates/jx2-screens/src/{host.rs, main.rs}`, add `with_login_catalog*` & wire `main.rs::init_login`
1. Add `ScreenHost::with_login_catalog` and `ScreenHost::with_login_catalog_and_paks` taking `RealmCatalog` (existing `with_login` / `with_login_and_paks` delegate via `RealmCatalog::from_flat(realms)`). Store `RealmCatalog` on `LoginScreen` (populated in `TASK-22-08B` UI rendering).
2. In `crates/jx2-screens/src/main.rs` (`init_login`, `~lines 193-211`): switch from `load_login_realms` + `with_login_and_paks` to `load_login_catalog` + `with_login_catalog_and_paks`.

### Step 4 — `crates/jx2-screens/tests/install_root_tests.rs`, add catalog parsing tests
Add tests verifying TCVN3 region/server decoding from raw bytes, `[TopServers]` resolution (and dangling-ref drop), `[TopRegion_0]` ignoring, and `RealmCatalog::from_flat`.

Run: `cargo test -p jx2-screens --test install_root_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `KUiSelServer` multi-column grid rendering & double-click in `login.rs` (owned by `TASK-22-08B`)
- `pak_skin_atlas_tests.rs` (updated in `TASK-22-08B` if needed)

## Done when
- [x] `parse_connectings_catalog` decodes TCVN3 `[List]` regions and `[TopServers]` from raw bytes and `main.rs::init_login` calls `load_login_catalog` -> `with_login_catalog_and_paks`
- [x] `install_root_tests` passes (production caller: `main.rs::init_login` -> `load_login_catalog` -> `parse_connectings_catalog`)
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test install_root_tests --test login_flow_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --bin jx2-client --test install_root_tests --test login_flow_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-07: Completed and approved (RealmCatalog + TCVN3-safe parse_connectings_catalog/load_login_catalog wired into ScreenHost & main.rs; scoped tests/clippy/fmt green).
