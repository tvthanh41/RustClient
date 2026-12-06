# Evidence: Headless wgpu Teardown Crash on AMD OpenGL ICD (`atio6axx.dll`)

- **Artifact:** `crates/jx2-render/src/context.rs` (`GraphicsContext::new_headless`), `wgpu` `30.0.1` (`src/api/instance.rs`, `Cargo.toml`), `wgpu-types` `30.0.1` (`src/instance.rs`, `src/backend.rs`), and AMD OpenGL ICD `atio6axx.dll` (`32.0.32015.7029`, recorded in [Task-20-01.md](../tasks/FEAT-20/Task-20-01.md)).
- **Date:** 2026-12-06
- **Confidence:** `observed` for pre-fix crash logs/baseline (`Task-20-01.md`), `wgpu` 30.0.1 source inspection, post-fix adapter info, and post-fix stress test results; `derived` for GL ICD loading chain via `Instance::default()`; `inferred` for driver-internal unload timing at fault offset `0x288ffa9`.
- **Reproduce:**
  - `cargo test -p jx2-render --lib test_headless_graphics_context_init_clear_and_resize -- --nocapture`
  - `powershell -ExecutionPolicy Bypass -File scripts/stress-headless-wgpu.ps1 -Iterations 300 -TestTarget terrain_tests`
  - `powershell -ExecutionPolicy Bypass -File scripts/stress-headless-wgpu.ps1 -Iterations 30 -TestTarget atlas_tests`
- **Used by:** [TASK-20-01](../tasks/FEAT-20/Task-20-01.md)

## 1. Symptom & Pre-Fix Baseline (from `Task-20-01.md`)

- **Observed failure (`2026-11-08`, [Task-20-01.md](../tasks/FEAT-20/Task-20-01.md) §1–§2):**
  - Headless test binaries (`terrain_tests`, `atlas_tests`) and `map_demo.exe` intermittently exited with **`0xC0000409`** (`STATUS_STACK_BUFFER_OVERRUN` / fast-fail) **after** the Rust test harness printed `test ... ok` (during process teardown / instance drop).
  - Pre-fix baseline measured in `Task-20-01.md` §2.4: **`1/146`** failed runs under default settings (`Backends::all()`).
  - Windows Application Event Log (Event ID 1000) recorded 3 crashes across two build hashes of `terrain_tests` (`terrain_tests-1d08670864edf146.exe` ×2, `terrain_tests-b226596fbf7e11ee.exe` ×1), all faulting in **`atio6axx.dll`** (`32.0.32015.7029`) at identical fault offset **`0x288ffa9`** with exception `0xc0000409`.
  - `%LOCALAPPDATA%\CrashDumps` also contained crash dumps for `atlas_tests-*.dmp` (4 files), `map_demo.exe.16508.dmp`, and `terrain_tests-18dcd7e5d21d1d68.exe.20400.dmp`.

## 2. Root Cause (`derived` from `wgpu` 30.0.1 source)

1. `crates/jx2-render/Cargo.toml:15` depends on `wgpu = "30.0.1"` with default features enabled.
2. `wgpu-30.0.1/Cargo.toml:52-61` includes `"gles"` in `default` features alongside `"vulkan"`, `"dx12"`, `"metal"`, and `"webgpu"`.
3. Before the fix, `GraphicsContext::new_headless` (`crates/jx2-render/src/context.rs:205`) constructed `wgpu::Instance::default()`.
4. `wgpu-30.0.1/src/api/instance.rs:40-53` implements `Instance::default()` via `InstanceDescriptor::new_without_display_handle()`, whose `backends` defaults to `Backends::all()` (`wgpu-types-30.0.1/src/backend.rs:140-144`).
5. Consequently, even though `request_adapter` selected the discrete **Vulkan** adapter, `Instance` initialization probed all enabled backends—loading the AMD OpenGL ICD (`atio6axx.dll`) into the test process and triggering the intermittent `0xC0000409` fast-fail at `0x288ffa9` when unloading at process exit.

## 3. Fix Implemented (`TASK-20-01` Option 2)

- **Headless-only backend scoping (`crates/jx2-render/src/context.rs:205-211, 418-422`):**
  - Added pure helper `headless_backends(env_backends: Option<wgpu::Backends>) -> wgpu::Backends`, returning `env_backends.unwrap_or(wgpu::Backends::PRIMARY)`.
  - `wgpu::Backends::PRIMARY` (`wgpu-types-30.0.1/src/backend.rs:127-130`) enables `VULKAN | METAL | DX12 | BROWSER_WEBGPU` and excludes `GL`.
  - Replaced `wgpu::Instance::default()` in `GraphicsContext::new_headless` with:
    ```rust
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: headless_backends(wgpu::Backends::from_env()),
        flags: wgpu::InstanceFlags::from_env_or_default(),
        backend_options: wgpu::BackendOptions::from_env_or_default(),
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    ```
    This reads `WGPU_BACKEND` once, preserves `WGPU_*` environment defaults (`flags`, `backend_options`), and allows explicit `WGPU_BACKEND` overrides (e.g., `WGPU_BACKEND=gl`).
  - `GraphicsContext::new_windowed` (`crates/jx2-render/src/context.rs:128`) was intentionally left untouched.
- **Unit & seam coverage (`crates/jx2-render/src/context.rs:479-538`):**
  - `test_headless_backends_default_excludes_gl_and_respects_override` verifies `PRIMARY` default excludes `GL` and `Some(GL)` / `Some(VULKAN)` overrides are honored.
  - `test_headless_graphics_context_init_clear_and_resize` asserts `info.backend != wgpu::Backend::Gl` whenever `WGPU_BACKEND` is unset.
- **Reusable stress harness (`scripts/stress-headless-wgpu.ps1`):**
  - Windows PowerShell 5.1 script that compiles a test target once (`cargo test -p <Package> --test <TestTarget> --no-run --message-format=json`), clears `WGPU_BACKEND` unless `-KeepBackendEnv` is passed (restoring any prior value in `finally`), runs the test executable `N` times, and reports `pass/fail/total` plus decimal and `0x{0:X8}` exit codes on failure.

## 4. Post-Fix Verification & Stress Results (`observed`, `2026-12-06`)

### 4.1. Post-Fix Adapter Info

Observed from `cargo test -p jx2-render --lib test_headless_graphics_context_init_clear_and_resize -- --nocapture`:

```text
headless adapter: name="AMD Radeon RX 9060 XT" backend=Vulkan device_type=DiscreteGpu driver="AMD proprietary driver" driver_info="26.10.1 (LLPC)"
```

### 4.2. Scoped Cargo Verification

| Command | Result |
| :--- | :--- |
| `cargo fmt -p jx2-render -- --check` | Exit 0 (clean) |
| `cargo clippy -p jx2-render --lib --tests -- -D warnings` | Exit 0 (clean) |
| `cargo check -p jx2-screens --bin jx2-client` | Exit 0 (clean) |
| `cargo test -p jx2-render --lib` | `69 passed; 0 failed; 0 ignored` |
| `cargo test -p jx2-render --test terrain_tests --test atlas_tests --test map_render_integration --test scene_pipeline_tests --test text_render_tests --test bianjing_perf_test` | `atlas_tests`: `1 passed`; `bianjing_perf_test`: `1 passed`; `map_render_integration`: `1 passed`; `scene_pipeline_tests`: `4 passed`; `terrain_tests`: `1 passed`; `text_render_tests`: `9 passed` (`0 failed`) |

### 4.3. Stress Runs (`WGPU_BACKEND` unset)

| Command | Result |
| :--- | :--- |
| `powershell -ExecutionPolicy Bypass -File scripts/stress-headless-wgpu.ps1 -Iterations 300 -TestTarget terrain_tests` | `Summary: 300/0/300 (pass/fail/total)`, exit `0` |
| `powershell -ExecutionPolicy Bypass -File scripts/stress-headless-wgpu.ps1 -Iterations 30 -TestTarget atlas_tests` | `Summary: 30/0/30 (pass/fail/total)`, exit `0` |
