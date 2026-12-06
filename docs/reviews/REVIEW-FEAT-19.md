# Feature Review: FEAT-19 Cross-Platform Builds, Standalone Client Binary & Release Packaging
- **Date:** 2026-12-06
- **Scope:** `crates/jx2-vfs`, `crates/jx2-audio`, `crates/jx2-text`, `crates/jx2-ui`, `crates/jx2-app`, `crates/jx2-render`, `crates/jx2-screens`, `crates/jx2-xtask`, `.cargo/config.toml`, `.github/workflows/release-matrix.yml`; tasks `TASK-19-01` through `TASK-19-07`
- **Verdict:** Pass with remediation
- **Merge recommendation:** Zero P0/P1 blockers; resolve Medium (`TASK-19-06-01`) and Low (`TASK-19-07-01`) remediations (or explicitly waive) before AGENTS.md Step 6 merge approval. Live Linux/macOS CI verification (`U-19-1`, `U-19-2`) is **skipped for now** (user decision `2026-12-06`).

## Triage
| Finding | Severity | Evidence | Disposition |
| :--- | :--- | :--- | :--- |
| F-01 | Medium | [cross-platform-build-and-packaging.md](../evidence/cross-platform-build-and-packaging.md) §5; `crates/jx2-xtask/src/lib.rs` (`verify_client_install`) calls `VirtualFileSystem::init` -> `crates/jx2-vfs/src/vfs.rs` (`load_package_ini`), which catches `PakArchive::open` errors with `eprintln!` and returns `Ok(())`. If a listed on-disk PAK (e.g. `maps.pak`, `settings.pak`) is corrupted alongside valid `font.pak` + `ui.pak`, `verify-install` silently skips it and exits `0` instead of failing per §5 (*"every listed existing PAK opens via `jx2-vfs::PakArchive::open`"*). | [TASK-19-06-01](../tasks/FEAT-19/Task-19-06-01.md) |
| F-02 | Low | Batch of 3 minor seam/consistency items: (1) `crates/jx2-screens/src/main.rs` (`ScreenApp::init_window`) computes `let pak_dir = font_dir.clone().or_else(|| install_root.legacy_pak_dir())`, letting a root-level `font.pak` shadow `data/ui.pak`/`data/shiina.pak` instead of checking `legacy_pak_dir()` first; (2) `crates/jx2-xtask/src/lib.rs` (`install_side_by_side`) omits the `target.trim().is_empty()` guard enforced by `package_release`, silently defaulting to Unix `"jx2-client"` on empty `--target`; (3) `.github/workflows/release-matrix.yml` (`Run native host tests`) runs `cargo test -p jx2-xtask --test package_release_tests` without `--bin jx2-xtask`, skipping the 2 CLI argument-parser unit tests in `crates/jx2-xtask/src/main.rs`. | [TASK-19-07-01](../tasks/FEAT-19/Task-19-07-01.md) |

**Closure (2026-12-06):** Findings F-01 (`TASK-19-06-01`, `6b35558`) and F-02 (`TASK-19-07-01`, `feabbe7`) are completed and verified with zero new findings; full workspace gate passes (`cargo nextest run --workspace --no-fail-fast`: `1,772 passed, 0 failed, 8 skipped` across `260` binaries; `cargo test --workspace --doc`: `6 passed, 0 failed`; `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit `0`; `cargo run -p jx2-xtask -- verify-install "D:\Games\Volam\Client-2021-Offline-Original"` passes strictly with `EopiVip.ini`, 14 PAKs mounted). FEAT-19 is cleared for merge to `main` (live Linux/macOS CI verification `U-19-1`/`U-19-2` remains skipped for now per user decision `2026-12-06`).

## Notes
- **Full workspace gate snapshot (`2026-12-06`):**
  - `cargo fmt --all -- --check`: **clean**.
  - `cargo clippy --workspace --all-targets -- -D warnings`: **clean**.
  - `cargo nextest run --workspace --no-fail-fast`: **1,770 passed, 0 failed, 8 skipped** (an earlier fail-fast run hit a transient parallel-CPU timing dip in untouched `jx2-net::crypto_tests::test_crypto_throughput` at `95.99 MB/s < 100 MB/s`; full rerun passed 1,770/1,770).
  - `cargo test --workspace --doc`: **6 passed, 0 failed**.
- **Release binary & install checks (`2026-12-06`, Windows host):**
  - `target/x86_64-pc-windows-msvc/release/jx2-client.exe`: `9,298,944` B (8.87 MiB < 15 MiB), PE `machine=0x8664`, `subsystem=2` (`WINDOWS_GUI`).
  - `target/i686-pc-windows-msvc/release/jx2-client.exe`: `8,333,824` B (7.95 MiB < 15 MiB), PE `machine=0x014C`, `subsystem=2` (`WINDOWS_GUI`).
  - `cargo run -p jx2-xtask -- verify-install "D:\Games\Volam\Client-2021-Offline-Original"`: **PASS** (`EopiVip.ini`, 14 PAKs mounted, read-only).
- **Audit summary:**
  - **Coverage & reconciliation:** Every reconciled `SUB-19.1`..`SUB-19.3` AC has an owning task and tests; open unknowns `U-19-1` (Linux ELF/`ldd`/`--lib` tests) and `U-19-2` (macOS Mach-O/`otool -L`/`--lib` tests) are tracked on `TASK-19-07` with live GitHub Actions CI verification **skipped for now** per user decision (`2026-12-06`).
  - **End-to-end wiring & single source of truth:** All new public APIs in `jx2-vfs`, `jx2-screens::install_root`, and `jx2-xtask` have verified production callers; `PACKAGE_INI_CANDIDATES` / `resolve_package_ini` live solely in `jx2-vfs`; zero hardcoded asset-requiring `--lib` tests remain in `crates/*/src/`.
  - **Binary & status truth:** All 8 binary/config SHA-256 hashes and byte lengths in FEAT-19 evidence headers match disk bit-for-bit; `FEAT-19/INDEX.md` (7/7) and `MASTER_TASK_INDEX.md` (412 total / 411 completed / 1 in progress) matched prior to allocating `TASK-19-06-01` and `TASK-19-07-01`.
  - **Remediation sequencing:** Execute `TASK-19-06-01` before `TASK-19-07-01` because both touch `crates/jx2-xtask/src/lib.rs` and `crates/jx2-xtask/tests/package_release_tests.rs`.
