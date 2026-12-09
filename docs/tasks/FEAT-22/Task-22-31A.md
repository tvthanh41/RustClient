# TASK-22-31A: Write a rotated, filter-controlled file log (debug and release) with startup banner and panic/fatal capture

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Remediation — diagnostics)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** TASK-22-30C (must be Completed; `CliOptions` in `main.rs` comes from TASK-22-29-02)
- **Evidence:** [docs/evidence/hud-autoalign-and-client-logging.md](../../evidence/hud-autoalign-and-client-logging.md) — §3 items 1, 2, 4

## Goal
Make every `jx2-client` run write `<install_root>/logs/jx2-client.log` (debug and release) with a startup banner, per-start rotation, and directive-string filtering. The setup moves into a testable `jx2_screens::diagnostics` module (the crate already has `lib.rs`).

## STOP — report back, do not improvise, if:
- A snippet does not match its anchor in `main.rs` (`init_diagnostics`, `parse_rust_log_level`, `append_log_line`, `CliOptions::parse_from`).
- `tracing_subscriber::filter::Targets` / `fmt::writer::{BoxMakeWriter, MakeWriterExt}` is not importable, or a `Cargo.toml`/`Cargo.lock` edit seems necessary. (`env-filter` is deliberately NOT enabled: it adds `matchers`/`regex-automata` to `Cargo.lock`; `Targets` parses the same `info,wgpu=warn` strings with default features.)

## Pre-flight
1. `git status` clean (except docs); on the branch above; `git grep -n "fn init_diagnostics\|fn parse_rust_log_level\|fn append_log_line" -- crates/jx2-screens/src/main.rs` returns 3 hits.

## Steps
### Step 1 — `crates/jx2-screens/src/lib.rs` (add `pub mod diagnostics;` after `pub mod connect_info;`) and NEW `crates/jx2-screens/src/diagnostics.rs`
Create `diagnostics.rs` with this content, then run `cargo fmt -p jx2-screens` (rustfmt re-wraps the long lines):

```rust
//! Client log setup. See docs/evidence/hud-autoalign-and-client-logging.md §3.
use std::{ffi::OsStr, fs::{self, OpenOptions}, io::Write, path::{Path, PathBuf}, sync::Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::{filter::Targets, fmt::writer::{BoxMakeWriter, MakeWriterExt}, prelude::*};

const NOISY: &str = "wgpu=warn,wgpu_hal=warn,wgpu_core=warn,naga=warn,winit=warn,symphonia_core=warn,symphonia_bundle_mp3=warn,audio_thread_priority=warn";
#[derive(Debug, Default, Clone)] pub struct LogOptions { pub level: Option<String>, pub file: Option<PathBuf> }
#[derive(Debug)] pub struct LogFilter { pub targets: Targets, pub directives: String, pub source: &'static str, pub invalid: Option<String> }
#[derive(Debug)] pub struct ActiveLog { pub path: PathBuf, pub filter: LogFilter, pub warnings: Vec<String> }

fn default_filter() -> String { format!("info,{NOISY}") }
// A bare level keeps GPU/audio crates at warn so `--log-level debug` stays readable.
fn expand_bare_level(raw: &str) -> String { match raw.parse::<LevelFilter>() { Ok(l) if l != LevelFilter::OFF => format!("{raw},{NOISY}"), _ => raw.to_string() } }
pub fn build_log_filter(cli: Option<&str>, jx2_log: Option<&str>, rust_log: Option<&str>) -> LogFilter {
    let picked = [(cli, "--log-level"), (jx2_log, "JX2_LOG"), (rust_log, "RUST_LOG")].into_iter()
        .find_map(|(v, src)| v.map(str::trim).filter(|v| !v.is_empty()).map(|v| (expand_bare_level(v), src)));
    let (directives, source) = picked.unwrap_or_else(|| (default_filter(), "default"));
    match directives.parse::<Targets>() {
        Ok(targets) => LogFilter { targets, directives, source, invalid: None },
        Err(err) => LogFilter { targets: default_filter().parse().expect("default filter is valid"), directives: default_filter(), source: "default", invalid: Some(format!("{source}={directives}: {err}")) },
    }
}
pub fn resolve_log_path(cli_file: Option<&Path>, logs_dir: &Path) -> PathBuf { cli_file.map_or_else(|| logs_dir.join("jx2-client.log"), Path::to_path_buf) }
/// `YYYYMMDD-HHMMSS` UTC via civil-from-days (the workspace has no date crate).
pub fn format_utc_stamp(unix_secs: u64) -> String {
    let z = (unix_secs / 86_400) as i64 + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let (doy, s) = (doe - (365 * yoe + yoe / 4 - yoe / 100), unix_secs % 86_400);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}{month:02}{day:02}-{:02}{:02}{:02}", yoe + era * 400 + i64::from(month <= 2), s / 3600, s % 3600 / 60, s % 60)
}
/// Renames a non-empty `log_path` to `<stem>-<stamp>.<ext>`, then keeps the newest `keep` rotated siblings.
pub fn rotate_logs(log_path: &Path, stamp: &str, keep: usize) -> std::io::Result<()> {
    let (Some(stem), Some(ext)) = (log_path.file_stem().and_then(OsStr::to_str), log_path.extension().and_then(OsStr::to_str)) else { return Ok(()) };
    let dir = log_path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    if fs::metadata(log_path).is_ok_and(|m| m.len() > 0) { fs::rename(log_path, dir.join(format!("{stem}-{stamp}.{ext}")))?; }
    let (prefix, suffix) = (format!("{stem}-"), format!(".{ext}"));
    let mut rotated: Vec<String> = fs::read_dir(dir)?.filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.starts_with(&prefix) && n.ends_with(&suffix)).collect();
    rotated.sort_unstable_by(|a, b| b.cmp(a));
    rotated.into_iter().skip(keep).for_each(|old| { let _ = fs::remove_file(dir.join(old)); });
    Ok(())
}
pub fn build_subscriber(writer: BoxMakeWriter, targets: Targets) -> impl tracing::Subscriber + Send + Sync + 'static {
    tracing_subscriber::registry().with(tracing_subscriber::fmt::layer().with_ansi(false).with_writer(writer).with_filter(targets))
}
pub fn append_log_line(log_path: &Path, line: &str) {
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log_path) { let _ = writeln!(file, "{line}"); }
}
/// Rotates and opens the active log, installs the subscriber, and points the panic hook at the same path.
pub fn init_diagnostics(options: &LogOptions, logs_dir: &Path) -> ActiveLog {
    let env = |key| std::env::var(key).ok();
    let filter = build_log_filter(options.level.as_deref(), env("JX2_LOG").as_deref(), env("RUST_LOG").as_deref());
    let (path, mut warnings) = (resolve_log_path(options.file.as_deref(), logs_dir), Vec::new());
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) { let _ = fs::create_dir_all(dir); }
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if let Err(err) = rotate_logs(&path, &format_utc_stamp(secs), 10) { warnings.push(format!("log rotation failed: {err}")); }
    let writer = match OpenOptions::new().create(true).append(true).open(&path) {
        Ok(file) if cfg!(debug_assertions) => BoxMakeWriter::new(Mutex::new(file).and(std::io::stderr)),
        Ok(file) => BoxMakeWriter::new(Mutex::new(file)),
        Err(err) => { warnings.push(format!("cannot open {}: {err}", path.display())); BoxMakeWriter::new(std::io::stderr) }
    };
    let _ = build_subscriber(writer, filter.targets.clone()).try_init();
    let hook_path = path.clone();
    std::panic::set_hook(Box::new(move |info| { append_log_line(&hook_path, &format!("PANIC: {info}")); if cfg!(debug_assertions) { eprintln!("PANIC: {info}"); } }));
    ActiveLog { path, filter, warnings }
}
```

### Step 2 — `crates/jx2-screens/src/main.rs`, symbols `CliOptions::parse_from`, `main`
1. Add `use jx2_screens::diagnostics::{append_log_line, init_diagnostics, ActiveLog, LogOptions};`.
2. `CliOptions`: add field `log: LogOptions`; in `parse_from` add `let mut log = LogOptions::default();`, return `Self { display, preview, log }`, add `[--log-level <directive>] [--log-file <path>]` to `usage`, and two arms before `_ =>`:
```rust
                "--log-level" => log.level = Some(args.next().and_then(|v| v.into_string().ok()).ok_or(usage)?),
                "--log-file" => log.file = Some(PathBuf::from(args.next().ok_or(usage)?)),
```
3. Delete `parse_rust_log_level`, `append_log_line`, `init_diagnostics` and their unit tests (`parse_rust_log_level_maps_known_levels_and_defaults_to_info`, `append_log_line_creates_dir_and_appends_lines`). Add unit test `cli_parses_log_flags` (`--log-level debug --log-file x.log` → `log.level == Some("debug")`, `log.file == Some(PathBuf::from("x.log"))`; lone `--log-file` → `Err`).
4. Replace `main` and add `log_startup`:
```rust
fn log_startup(active: &ActiveLog, install_root: &InstallRoot) {
    let c = AppConfig::from_file_or_default(install_root.config_ini_path());
    let (profile, argv) = (if cfg!(debug_assertions) { "debug" } else { "release" }, std::env::args_os().skip(1).collect::<Vec<_>>());
    append_log_line(&active.path, &format!(
        "=== jx2-client {} ({profile}) argv={argv:?} install_root={} display=[mode={:?} size={}x{} paint_fps={}] filter={} (from {}) log={} ===",
        env!("CARGO_PKG_VERSION"), install_root.root_dir().display(), c.mode, c.width, c.height, c.paint_fps, active.filter.directives, active.filter.source, active.path.display()));
    for w in active.warnings.iter().chain(active.filter.invalid.iter()) { tracing::warn!("diagnostics setup: {w}"); }
}
fn main() -> Result<(), Box<dyn Error>> {
    let cli = CliOptions::parse_from(std::env::args_os().skip(1))?;
    let install_root = InstallRoot::from_process_env();
    let active_log = init_diagnostics(&cli.log, &install_root.logs_dir());
    log_startup(&active_log, &install_root);
    if let Err(err) = run(cli.preview, cli.display, install_root) {
        tracing::error!("Fatal error: {err}");
        append_log_line(&active_log.path, &format!("FATAL: {err}"));
        return Err(err);
    }
    Ok(())
}
```
Run: `cargo test -p jx2-screens --bin jx2-client` — Expect: all pass (incl. `cli_parses_log_flags`, `cli_still_parses_preview_ui`), 0 warnings.

### Step 3 — `crates/jx2-screens/tests/client_bootstrap_tests.rs` (100 lines; reuse `TempDirGuard`; `use jx2_screens::diagnostics::*;`)
- `log_filter_precedence_is_cli_then_jx2_then_rust_log`: `(Some("warn"),Some("debug"),Some("trace"))` → `source == "--log-level"`; `(None,Some("debug"),Some("trace"))` → `"JX2_LOG"`; `(None,None,Some("trace"))` → `"RUST_LOG"`; `(None,Some("  "),None)` → `"default"` and `directives` starts with `"info,wgpu=warn"`.
- `log_filter_bare_level_keeps_noisy_targets_warn_and_invalid_falls_back`: `Some("debug")` → `targets.would_enable("jx2_screens::host", &Level::DEBUG)` true and `("wgpu_core::device", &Level::INFO)` false; `Some("a=nope")` → `invalid.is_some()`, `source == "default"`.
- `format_utc_stamp_matches_known_epochs`: `0`→`19700101-000000`; `951_782_400+3661`→`20000229-010101`; `1_700_000_000`→`20231114-221320`; `4_102_444_800`→`21000101-000000`.
- `rotate_logs_renames_nonempty_and_keeps_newest_ten`: temp dir with `jx2-client.log` (`"x"`) + `jx2-client-20200101-0000NN.log`, NN=00..11; after `rotate_logs(&log, "20261209-010203", 10)`: live log gone, `jx2-client-20261209-010203.log` exists, 10 `jx2-client-*.log` remain, `-000000/-000001/-000002` gone; an empty live log is not renamed. Also assert `resolve_log_path(Some("a/b.log".as_ref()), dir)` is `a/b.log` and `None` gives `<dir>/jx2-client.log`.
- `file_log_keeps_game_info_and_drops_gpu_info_noise`: `build_subscriber(BoxMakeWriter::new(Mutex::new(file)), build_log_filter(None,None,None).targets)` under `tracing::subscriber::with_default`; emit `info!("mine")`, `info!(target: "wgpu_core::device", "noisy")`, `warn!(target: "wgpu_core::device", "loud")`; file has `mine` and `loud`, not `noisy`.

Run: `cargo test -p jx2-screens --test client_bootstrap_tests` — Expect: 7 passed (2 existing + 5 new), 0 failed.

## Do NOT touch
- `tracing::*!` call sites outside `main.rs` (TASK-22-31B); any `Cargo.toml`/`Cargo.lock`; `--windowed`/`--resolution`/`--preview-ui` semantics (CLI parse still precedes log-dir creation).

## Done when
- [x] Each start writes `<install_root>/logs/jx2-client.log` (debug and release) starting with the `=== jx2-client … ===` banner; the prior non-empty log becomes `jx2-client-YYYYMMDD-HHMMSS.log`; only the newest 10 rotated files remain.
- [x] Precedence `--log-level` > `JX2_LOG` > `RUST_LOG`; `--log-file` overrides the path; panic hook and `FATAL:` line write to `ActiveLog.path`.
- [x] Test `file_log_keeps_game_info_and_drops_gpu_info_noise` passes (production caller: `main -> init_diagnostics -> build_subscriber`).
- [x] Scoped tests pass: `cargo test -p jx2-screens --test client_bootstrap_tests` and `cargo test -p jx2-screens --bin jx2-client`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --bin jx2-client --test client_bootstrap_tests -- -D warnings`; `cargo fmt -p jx2-screens -- --check`.
- [x] Sweep: `git grep -n "parse_rust_log_level" -- crates` returns 0 hits; `LogFilter.invalid`/`ActiveLog.warnings` are read by `log_startup`.

## Log (one line per work session, maximum 5)
- 2026-12-09: Completed `jx2_screens::diagnostics` rotated file logging, `--log-level`/`--log-file` CLI flags, startup banner, panic/FATAL capture, and 5 new bootstrap tests; `review-1-1` approved.
