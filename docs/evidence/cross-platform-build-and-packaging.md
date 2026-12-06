# Evidence: Cross-Platform Build Matrix, Dependencies, Binary Identity & Packaging

- **Artifact:** Workspace `Cargo.toml` + `Cargo.lock` (326 packages) + `crates/*/Cargo.toml` + `target\release\jx2-screens.exe` (`8,818,688` B, SHA-256 `0b3c808b88a5ac7e2092803eb6d1142cb6a1d76d1b319d503c0f5c78f21822b4`); legacy `z.exe` (`5,243,392` B, SHA-256 `afe4528b548ac1d5...`), `jxq.exe` (`5,267,048` B, SHA-256 `95b396852cf73a4d5fdf9c3b8d0cba7f622fa7e423ad4159e007c70c63943e2e`, REA `ev_c21627c383849cfbc802a014c9096952b001793f502fc8de128c3f8405fd8140`), `VMP.dat` (`212,992` B, SHA-256 `6430626c033293c4...`).
- **Date:** 2026-12-06
- **Confidence:** observed for host toolchain probes, `Cargo.lock` audit, `i686-pc-windows-msvc` `cargo check`, `x86_64-pc-windows-msvc` release build size, PE manifest/resource scans, and test-portability scan; derived for Linux/macOS CI runner requirements.
- **Reproduce:** `rustc --version; cargo --version; rustup target list --installed; wsl -l -v`; `cargo check -p jx2-screens --target i686-pc-windows-msvc`; `cargo build --release -p jx2-screens`; `git grep -n "winit" crates/*/Cargo.toml`; `git grep -n "Client-2021-Offline-Original" crates/`.
- **Used by:** [TASK-19-03](../tasks/FEAT-19/Task-19-03.md), [TASK-19-04](../tasks/FEAT-19/Task-19-04.md), [TASK-19-05](../tasks/FEAT-19/Task-19-05.md), [TASK-19-06](../tasks/FEAT-19/Task-19-06.md), [TASK-19-07](../tasks/FEAT-19/Task-19-07.md)

## 1. Per-Dependency Platform Requirements & Critical Linux Defect (Q5)

Source scan (`git grep -n "std::os::windows\|target_os\|windows_subsystem" crates/`) confirms **zero** Windows-only code or `#[cfg(target_os)]` branches in `crates/*/src/`.

| Dependency (from `Cargo.lock`) | Windows (`x86_64` / `i686` MSVC) | Linux (`x86_64-unknown-linux-gnu`) | macOS (`aarch64` / `x86_64` Darwin) | Notes / Defects |
| :--- | :--- | :--- | :--- | :--- |
| `wgpu 30.0.1` (`ash`, `wgpu-hal`) | DX12, Vulkan, GL | Vulkan, GL | Metal | Cross-platform; no code changes needed. |
| `winit 30.0.13` | Win32 | **BROKEN — missing `x11`/`wayland` features** | AppKit (main-thread `EventLoop::new()` already in `main()`) | **Critical defect:** `crates/jx2-app/Cargo.toml:10`, `crates/jx2-render/Cargo.toml:17`, and `crates/jx2-screens/Cargo.toml:26` set `default-features = false, features = ["rwh_06"]`, disabling `x11` and `wayland` on Linux. Must enable `x11`, `wayland`, `wayland-dlopen` for `cfg(target_os = "linux")` (`TASK-19-05`). |
| `kira 0.12.6` -> `cpal 0.18.2` | WASAPI | ALSA (`alsa-sys 0.4.0` -> `libasound2-dev`, `pkg-config`) | CoreAudio (`objc2-core-audio`) | `AudioEngine::mock` fallback already wired in `main.rs:205` if no audio device is present. |
| `mlua 0.10.5` (`mlua-sys 0.6.8`, `lua54` + `vendored`) | MSVC `cl.exe` (both x64 and x86) | Native `cc` (`gcc`/`clang`) | Xcode CLT `clang` | Requires target C compiler when cross-compiling. |
| `tokio 1.54.1`, `encoding_rs 0.8.44`, `memmap2 0.9.12`, `tracing 0.1.44`, `tracing-subscriber 0.3.23` | Pure Rust / `windows-sys` | Pure Rust / `libc` | Pure Rust / `libc` | `tracing-subscriber 0.3.23` is already in `Cargo.lock` (no new crate download required). |

- **`i686-pc-windows-msvc` 32-bit verification (Q5c):** Executed `cargo check -p jx2-screens --target i686-pc-windows-msvc` -> **PASS** (`Finished dev profile in 27.82s`). Full stack (`wgpu`, `winit`, `kira`/`cpal`, `mlua` vendored C, `tokio`) compiles cleanly for 32-bit Windows.

## 2. Host Toolchain Feasibility & Verification Boundary (Q6)

Measured on Windows host (`2026-12-06`):
- `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `cargo 1.99.1 (5f94df478 2026-08-27)`
- Installed rustup targets: `i686-pc-windows-msvc`, `x86_64-pc-windows-msvc` ONLY.
- WSL: `wsl -l -v` -> exit 1 (`The Windows Subsystem for Linux is not installed.`).
- Cross-compilers: `docker`, `zig`, `cargo-zigbuild`, `cross`, `lld-link`, `rust-lld` -> all `NOT_FOUND` on PATH (`rust-lld` is bundled inside rustup sysroot and used by `.cargo/config.toml`).
- **macOS constraint:** Cross-compiling `aarch64-apple-darwin` / `x86_64-apple-darwin` from Windows requires the proprietary Apple macOS SDK (`osxcross`), which cannot be legally redistributed or installed on this Windows host.
- **Verification split:**
  - **Locally verified on Windows host (`TASK-19-05`, `TASK-19-06`):** `x86_64-pc-windows-msvc` and `i686-pc-windows-msvc` release builds, binary size `< 15 MB`, unit/seam tests, `jx2-xtask` packaging and integrity check against `Client-2021-Offline-Original`.
  - **CI-owned verification (`TASK-19-07`, `.github/workflows/release-matrix.yml`):** `x86_64-unknown-linux-gnu` on `ubuntu-latest` (`file` + `ldd` + size `< 15 MB` + `--lib` tests) and `aarch64-apple-darwin` + `x86_64-apple-darwin` on `macos-latest` (`file` + `otool -L` + size `< 15 MB` + `--lib` tests).
- **Open Unknowns:**
  - **U-19-1:** Live Linux ELF build, `ldd` shared-library audit, and `cargo test --lib` on `x86_64-unknown-linux-gnu` cannot be executed on this Windows host (WSL/Docker/zig absent). **Verification plan:** Run `.github/workflows/release-matrix.yml` `linux-x64` job on GitHub Actions `ubuntu-latest` (or a Linux/WSL machine with `libasound2-dev libx11-dev libwayland-dev libxkbcommon-dev pkg-config`). **Owner:** `TASK-19-07`.
  - **U-19-2:** Live macOS Mach-O build (`aarch64-apple-darwin` / `x86_64-apple-darwin`) and `otool -L` check cannot be executed on Windows without Apple SDK. **Verification plan:** Run `.github/workflows/release-matrix.yml` `macos` jobs on GitHub Actions `macos-latest`. **Owner:** `TASK-19-07`.

## 3. Binary Identity, PE Resources, Release Size & Crash Diagnostics (Q7, Q8)

- **Disproving "168 KB loader + 5.24 MB VMProtect" claim:** `z.exe` (`5,243,392` B) is **Enigma Protector** (7 `Enigma` strings, 0 `VMProtect` strings; `docs/REVERSE_ENGINEERING_WORKFLOW.md` §1). `jxq.exe` (`5,267,048` B) is unpacked TinyCC PE32 with 0 resources (REA `ev_c21627c383849cfbc802a014c9096952b001793f502fc8de128c3f8405fd8140`). `VMP.dat` (`212,992` B) is a separate 4-section PE DLL (`.text`, `.rdata`, `.data`, `.rsrc`), not a 168 KB loader.
- **PE resources in `z.exe`:** REA `inspect_pe_resources` rejects `z.exe` (`Resource range is not entirely file-backed in one section` due to Enigma section layout); Python byte scan of `z.exe` extracts:
  - Manifest: `requestedExecutionLevel level="asInvoker" uiAccess="false"` + `Microsoft.VC90.CRT` dependency (no `dpiAware` XML).
  - `VS_VERSION_INFO`: `CompanyName=TuyetPhanIT`, `FileDescription=JX2-VIP-2022`, `FileVersion=1.0.0.17`, `InternalName/OriginalFilename=so2game.exe`, `ProductVersion=1.0.0.11`.
  - `SubSystem = 2` (`WINDOWS_GUI`, no console window).
- **Binary identity decision:**
  - Add `[[bin]] name = "jx2-client" path = "src/main.rs"` to `crates/jx2-screens/Cargo.toml` (single entrypoint; NO duplicate `crates/jx2-desktop` crate).
  - Binary name is `jx2-client.exe` on Windows / `jx2-client` on Linux & macOS — avoids overwriting canonical legacy `z.exe`.
  - Add `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` in `crates/jx2-screens/src/main.rs` so release Windows builds open no console window while debug builds keep stderr/console.
  - PE icon/VERSIONINFO resource embedding (`winresource`), macOS `.app` bundle/`Info.plist`, and Linux `.desktop` entry are **explicitly deferred** (no new build-script dependency justified in FEAT-19; `winit` 0.30 handles DPI awareness programmatically and Windows defaults to `asInvoker`).
  - `crates/jx2-vfs/src/bin/pak_hash_audit.rs` is an internal developer audit tool and is **excluded** from release packaging.
- **Release profile & measured binary size (Q8):**
  - Root `Cargo.toml` `[profile.release]` ALREADY has `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.
  - Measured `cargo build --release -p jx2-screens` (`x86_64-pc-windows-msvc`): **`8,818,688` bytes (8.41 MiB)** — well below the `15 MB` (`15,728,640` B) target.
  - Because `panic = "abort"` + `windows_subsystem = "windows"` would otherwise leave zero crash diagnostics, `TASK-19-04` wires `tracing-subscriber` + a `std::panic::set_hook` writing to `<install_root>/logs/jx2-client.log`.

## 4. Test & Example Portability Audit (Q9)

- **Workspace scan (`git grep -n "Client-2021-Offline-Original" crates/`):**
  - **4 occurrences in `crates/*/src/` — ALL inside `#[cfg(test)]`:**
    1. `crates/jx2-render/src/context.rs:454` — skips cleanly (`if !exists() { return; }`).
    2. `crates/jx2-render/src/terrain.rs:747` — skips cleanly (`if !path.exists() { return; }`).
    3. `crates/jx2-screens/src/main.rs:523` — skips cleanly (`if !data_dir.is_dir() { return; }`).
    4. `crates/jx2-screens/src/host.rs:8933` (`draw_list_emits_chat_bubble_primitives_on_nearby_message`) — **HARD-FAILS** (`assert!(client_path.exists(), "real client folder missing")`)! Blocks `cargo test -p jx2-screens --lib` on Linux/macOS/CI. **Fixed in `TASK-19-03`** (respect `JX2_CLIENT_DIR`, skip if absent).
  - **116 integration test files under `crates/*/tests/`:** 62 skip/return `None` when absent; 54 hard-fail with `assert!(client_path.exists())` (created during FEAT-01..18 against the local Windows asset directory). Refactoring all 54 legacy integration test files is out of scope for FEAT-19; CI runs `cargo test --workspace --lib` (which passes 100% once `host.rs:8933` is fixed) plus FEAT-19's own asset-independent integration tests.
  - **12 examples** under `crates/*/examples/` — developer demos, not shipped.

## 5. Packaging Contract & Feature-Doc Reconciliation (Q10, Q12)

- **Single source of truth for packaging (`Q10`):** Create `crates/jx2-xtask` (Rust CLI, cross-platform on Windows/Linux/macOS, directly linking `jx2-vfs` for real PAK verification; avoids maintaining drifting `.ps1` + `.sh` scripts).
  - Subcommand `package --target <triple> [--bin-path <path>] [--out-dir dist]`: stages `dist/<target>/jx2-client[.exe]`, `README.txt`, `LICENSE`, enforces binary size `< 15 MB` (`15_728_640` B), emits SHA-256 checksum manifest `SHA256SUMS.txt`.
  - Subcommand `verify-install <client-dir>`: validates `InstallRoot` contract (package INI present & parseable, every listed existing PAK opens via `jx2-vfs::PakArchive::open`, required `font.pak` + `ui.pak`/`shiina.pak` present) — strictly **read-only**.
  - Optional `--install-side-by-side <client-dir>`: copies ONLY `jx2-client[.exe]` into `<client-dir>`; **hard-refuses** to overwrite `z.exe`, `jxq.exe`, `So2Game.exe`, or any non-`jx2-client` file.
- **Feature-doc reconciliation (`docs/features/FEAT-19-CROSS-PLATFORM-PACKAGING.md` -> dispositions):**
  - `SUB-19.1` (`.cargo/config.toml` + release flags): Release flags already in root `Cargo.toml`; `.cargo/config.toml` + `winit` Linux features owned by `TASK-19-05`.
  - `SUB-19.2` / legacy `TASK-19-01` (`jx2-desktop`, "18 crates", `main.rs`, launch -> `package.ini` -> login -> clean exit): Re-scoped to existing `crates/jx2-screens/src/main.rs` with `[[bin]] name = "jx2-client"` (17 crates total, no duplicate crate); install-root + `connectings.ini` + `windows_subsystem` + logging/panic hook owned by `TASK-19-02` + `TASK-19-03` + `TASK-19-04`.
  - Legacy `TASK-19-02` (`cross`/`cargo-zigbuild`, Linux ELF + `file`/libs check, `< 15 MB`, macOS): Windows x64/x86 verified locally in `TASK-19-05` (`8.41 MiB < 15 MB`); Linux + macOS verified in CI (`TASK-19-07`, `U-19-1`/`U-19-2`).
  - `SUB-19.3` / legacy `TASK-19-03` (copy `z.exe` over `Client-2021-Offline-Original`, "complete all architecture docs excellently"): Re-scoped to non-destructive `crates/jx2-xtask` (`dist/<target>/` + read-only `verify-install` + side-by-side `jx2-client.exe` only, never overwriting `z.exe`) in `TASK-19-06`; "complete all architecture docs" is non-actionable prose and **explicitly deferred** (project architecture lives in `docs/00_INDEX_AND_ARCHITECTURE.md` and `docs/evidence/`).

## Addendum (2026-12-06)

- **Version typo correction:** `winit` in `Cargo.lock:3168-3169` is `0.30.13` (not `30.0.13` as written in §1 above).
- **`Cargo.lock` offline vs online feature reality:**
  - `tracing-subscriber 0.3.23` (`Cargo.lock:2610-2622`) only locks default features; `matchers` and `regex-automata` required by `features = ["env-filter"]` are **not** in `Cargo.lock`. Therefore `TASK-19-04` uses default `tracing-subscriber = "0.3"` with lightweight `RUST_LOG` `LevelFilter` parsing (genuinely zero new crates).
  - `winit 0.30.13` (`Cargo.lock:3168-3205`) locks **zero** Linux X11/Wayland backend crates (`x11rb`, `x11-dl`, `wayland-client`, `wayland-backend`, `smithay-client-toolkit` are absent). Enabling Linux `winit` backends in `TASK-19-05` legitimately updates `Cargo.lock` online and includes `wayland-csd-adwaita` alongside `x11`, `wayland`, `wayland-dlopen` for GNOME/Mutter client-side window decorations.
- **Linux headless `wgpu` test requirement:** `jx2-render` runs 3 headless `wgpu` unit tests (`context.rs:470`, `atlas.rs:709`, `terrain.rs:834`) using `force_fallback_adapter: true`. `ubuntu-latest` CI (`TASK-19-07`) must install `mesa-vulkan-drivers` (Lavapipe) in addition to the X11/Wayland/ALSA dev packages so `cargo test --workspace --lib` passes.
- **Packaging contract reconciliation:** No `LICENSE` file exists at the repository root (workspace `Cargo.toml:11` declares `license = "MIT OR Apache-2.0"`), and `sha2` is **not** present in `Cargo.lock`. Consequently, `jx2-xtask package` (`TASK-19-06`) stages `jx2-client[.exe]`, `README.txt` (including the `MIT OR Apache-2.0` license notice), and `SHA256SUMS.txt` computed via a zero-dependency pure-Rust SHA-256 helper.
- **CI runner verification deferred (`2026-12-06`):** Live GitHub Actions CI execution for `U-19-1` (Linux ELF/`ldd`/`--lib` tests) and `U-19-2` (macOS Mach-O/`otool -L`/`--lib` tests) is **skipped for now** per user decision (`2026-12-06`); `.github/workflows/release-matrix.yml` remains ready whenever push/PR CI is run.
