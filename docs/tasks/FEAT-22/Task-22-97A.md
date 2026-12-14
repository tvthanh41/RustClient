# TASK-22-97A: Parse `\maps\<folder>.ini` `[Main] MapLTRegionIndex` and Cache Minimap Origin in `WorldMapRuntime`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1h — stop and re-plan before exceeding 2h
- **Complexity:** `[Complexity: Low]` (`Neon - Low`)
- **Depends on:** [TASK-22-14A](Task-22-14A.md), [TASK-22-86C](Task-22-86C.md)
- **Evidence:** [docs/evidence/minimap-origin-mapltregionindex-and-bounds.md](../../evidence/minimap-origin-mapltregionindex-and-bounds.md) — §1, §2

## Goal
Load and cache the authoritative minimap top-left region origin (`\maps\<folder>.ini` `[Main] MapLTRegionIndex`) in `jx2-render` and `WorldMapRuntime` (`minimap_lt_region()`), so `TASK-22-97B` stops assuming `wor.rect_left/top` (which disagrees on 247 / 638 maps, including Map 116 `Vương Mẫu động-3` by `-2` regions = `-64 px`).

## STOP — report back, do not improvise, if:
- Any map `.ini` file in real PAKs uses a section other than `[Main]` (case-insensitive) or key other than `MapLTRegionIndex` (case-insensitive) — report the exact map ID and raw line.
- `jx2_vfs::VirtualFileSystem::read_file_by_hash` fails to resolve raw GBK `.ini` paths that exist in `maps.pak` / `shiina.pak` — report before adding workarounds.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-render/src/map_data.rs` (`MapListEntry::wor_file_path_bytes`, `WorFile::parse`, `trim_bytes`, `#[cfg(test)] mod tests`) and `crates/jx2-render/tests/map_data_tests.rs`.
3. Inspect `crates/jx2-screens/src/world_map_runtime.rs` (`WorldMapRuntime`, `load_map_if_changed`, `clear`, `reset_active_map`, `compute_minimap_jpg_hash`) and `crates/jx2-screens/tests/world_map_runtime_tests.rs`.

## Steps
### Step 1 — `crates/jx2-render/src/map_data.rs` & `tests/map_data_tests.rs`: `ini_file_path_bytes` and `parse_map_lt_region_index`
1. Right below `MapListEntry::wor_file_path_bytes`, add `ini_file_path_bytes(&self) -> Vec<u8>` and add `parse_map_lt_region_index` + `parse_atoi_prefix` (reusing `trim_bytes`, GBK-safe byte scanning, matching `z_unpacked.exe 0x005dc0bc..0x005dc1b2`):

```rust
    /// Constructs the VFS virtual path bytes for `\maps\<folder_raw_bytes>.ini`.
    pub fn ini_file_path_bytes(&self) -> Vec<u8> {
        let mut path = Vec::with_capacity(16 + self.folder_raw_bytes.len());
        path.extend_from_slice(b"\\maps\\");
        path.extend_from_slice(&self.folder_raw_bytes);
        path.extend_from_slice(b".ini");
        path
    }
```

```rust
fn parse_atoi_prefix(bytes: &[u8]) -> Option<i32> {
    let s = trim_bytes(bytes);
    if s.is_empty() {
        return None;
    }
    let sign_len = usize::from(matches!(s[0], b'+' | b'-'));
    let mut idx = sign_len;
    while idx < s.len() && s[idx].is_ascii_digit() {
        idx += 1;
    }
    if idx == sign_len {
        return None;
    }
    std::str::from_utf8(&s[..idx]).ok()?.parse::<i32>().ok()
}

/// Parses `[Main] MapLTRegionIndex=lt_rx,lt_ry` from `\maps\<folder>.ini`.
/// Legacy anchor: `z_unpacked.exe 0x005dc0bc..0x005dc1b2` (`KIniFile::GetInteger2`).
/// See docs/evidence/minimap-origin-mapltregionindex-and-bounds.md.
pub fn parse_map_lt_region_index(raw_bytes: &[u8]) -> Option<(i32, i32)> {
    let mut in_main = false;
    for raw_line in raw_bytes.split(|&b| b == b'\n') {
        let line = trim_bytes(raw_line);
        if line.is_empty() || line.starts_with(b";") || line.starts_with(b"//") {
            continue;
        }
        if line.starts_with(b"[") {
            if let Some(close) = line.iter().position(|&b| b == b']') {
                in_main = trim_bytes(&line[1..close]).eq_ignore_ascii_case(b"Main");
            }
            continue;
        }
        if !in_main {
            continue;
        }
        let Some(eq_pos) = line.iter().position(|&b| b == b'=') else {
            continue;
        };
        if !trim_bytes(&line[..eq_pos]).eq_ignore_ascii_case(b"MapLTRegionIndex") {
            continue;
        }
        let mut parts = line[eq_pos + 1..].split(|&b| b == b',');
        let lt_rx = parse_atoi_prefix(parts.next()?)?;
        if lt_rx == -1 {
            return None;
        }
        let lt_ry = parse_atoi_prefix(parts.next()?)?;
        return Some((lt_rx, lt_ry));
    }
    None
}
```

2. In `crates/jx2-render/src/map_data.rs` (`#[cfg(test)] mod tests`), add:
   - `parse_map_lt_region_index_reads_standard_and_gbk_commented_ini` (`[Main]\r\n;GBK\xb5\xd8\xcd\xbc\r\nMapLTRegionIndex=96,92\r\n` -> `Some((96, 92))`, plus lowercase `[main]`/`mapltregionindex`).
   - `parse_map_lt_region_index_handles_trailing_semicolon_and_four_values` (`95,96;` -> `Some((95, 96))`; `93,98,118,114` -> `Some((93, 98))`).
   - `parse_map_lt_region_index_rejects_missing_or_sentinel` (missing key, wrong section, `-1,92`, non-numeric -> `None`).
3. In `crates/jx2-render/tests/map_data_tests.rs`, add `test_read_real_map_116_lt_region_index` (guarded by `MAPS_PAK_PATH` existence): reads Map 116 `.wor` (`rect_left == 98`) and `.ini` via `ini_file_path_bytes()`, asserting `parse_map_lt_region_index` returns `Some((96, 92))`.

Run: `cargo test -p jx2-render --lib map_data` and `cargo test -p jx2-render --test map_data_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-screens/src/world_map_runtime.rs` & `tests/world_map_runtime_tests.rs`: Cache and Expose `minimap_lt_region`
1. Add `cached_minimap_lt_region: Option<(i32, i32)>` (default `None`) to `WorldMapRuntime`.
2. Add helper in `world_map_runtime.rs` and call it right beside `compute_minimap_jpg_hash(entry)` in `load_map_if_changed`, storing `self.cached_minimap_lt_region = minimap_lt_region;` right beside `self.cached_minimap_jpg_hash = minimap_jpg_hash;`:

```rust
fn load_minimap_lt_region(vfs: &VirtualFileSystem, entry: &MapListEntry) -> Option<(i32, i32)> {
    if entry.folder_raw_bytes.is_empty() {
        return None;
    }
    let bytes = vfs
        .read_file_by_hash(jx2_vfs::hash_bytes(&entry.ini_file_path_bytes()))
        .ok()?;
    jx2_render::map_data::parse_map_lt_region_index(&bytes)
}
```

3. Set `self.cached_minimap_lt_region = None;` in both `clear(&mut self)` and `reset_active_map(&mut self, world)`.
4. Expose `#[inline] pub const fn minimap_lt_region(&self) -> Option<(i32, i32)> { self.cached_minimap_lt_region }`.
5. In `crates/jx2-screens/tests/world_map_runtime_tests.rs`, add `load_map_caches_and_clears_minimap_lt_region_index`: builds a synthetic PAK with `.wor` (`rect=98,92,111,105`) + `\maps\<folder>.ini` (`MapLTRegionIndex=96,92`), asserts `minimap_lt_region() == Some((96, 92))`, asserts `None` on a map without `.ini`, and asserts `clear()` resets to `None`.

Run: `cargo test -p jx2-screens --test world_map_runtime_tests --test minimap_radar_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/minimap.rs`, `world_map.rs`, or `host.rs` (`RadarMapOverlay.lt_region`, crop math, entity dots, click projection, and regional map projection are owned by `TASK-22-97B`).
- `ActiveRegionGrid`, `ObstacleGrid`, or `WorFile::parse`.

## Done when
- [x] `MapListEntry::ini_file_path_bytes` and `parse_map_lt_region_index` implemented in `crates/jx2-render/src/map_data.rs` with GBK-safe scanning and C `atoi` tolerance (`95,96;`, `93,98,118,114`, `-1` rejection).
- [x] `WorldMapRuntime` caches `cached_minimap_lt_region`, clears it on `clear()` / `reset_active_map()`, and exposes `minimap_lt_region()`.
- [x] Scoped tests pass: `cargo test -p jx2-render --lib`, `cargo test -p jx2-render --test map_data_tests --test region_grid_tests`, `cargo test -p jx2-screens --lib`, and `cargo test -p jx2-screens --test world_map_runtime_tests --test minimap_radar_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render --lib --test map_data_tests --test region_grid_tests -- -D warnings`, `cargo clippy -p jx2-screens --lib --test world_map_runtime_tests --test minimap_radar_tests -- -D warnings`, and `cargo fmt -p jx2-render -p jx2-screens -- --check`.
- [x] No unread dead state (`WorldMapRuntime::minimap_lt_region()` is the `pub` API seam consumed by `TASK-22-97B`; clippy passes with `-D warnings`).

## Log (one line per work session, maximum 5)
- 2026-12-14: Architect — Created and reviewed task from `z_unpacked.exe 0x004dda30`/`0x005dc040` disassembly and 663-map PAK census (`247/638` mismatches; Map 116 `-64 px` X offset).
- 2026-12-14: 4 Neon — Added `MapListEntry::ini_file_path_bytes`, `parse_map_lt_region_index`, and `WorldMapRuntime::minimap_lt_region()` caching/reset + unit/PAK/runtime tests; tests 170 passed; clippy/fmt clean.
