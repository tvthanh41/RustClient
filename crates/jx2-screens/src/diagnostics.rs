//! Client log setup. See docs/evidence/hud-autoalign-and-client-logging.md §3.
use std::time::{SystemTime, UNIX_EPOCH};
use std::{
    ffi::OsStr,
    fs::{self, File, OpenOptions},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::{
    filter::Targets,
    fmt::writer::{BoxMakeWriter, MakeWriter, MakeWriterExt},
    prelude::*,
};

const NOISY: &str = "wgpu=warn,wgpu_hal=warn,wgpu_core=warn,naga=warn,winit=warn,symphonia_core=warn,symphonia_bundle_mp3=warn,audio_thread_priority=warn";
#[derive(Debug, Default, Clone)]
pub struct LogOptions {
    pub level: Option<String>,
    pub file: Option<PathBuf>,
}
#[derive(Debug)]
pub struct LogFilter {
    pub targets: Targets,
    pub directives: String,
    pub source: &'static str,
    pub invalid: Option<String>,
}
#[derive(Debug)]
pub struct ActiveLog {
    pub path: PathBuf,
    pub filter: LogFilter,
    pub warnings: Vec<String>,
    flush_guard: Option<BufferedLogWriter>,
}

impl ActiveLog {
    #[must_use]
    pub fn flusher(&self) -> Option<BufferedLogWriter> {
        self.flush_guard.clone()
    }
}

impl Drop for ActiveLog {
    fn drop(&mut self) {
        if let Some(writer) = &self.flush_guard {
            writer.flush();
        }
    }
}

/// Buffered file writer that skips per-event OS flushes on `INFO`/`DEBUG` and flushes on `WARN`/`ERROR` or `Drop`.
#[derive(Debug, Clone)]
pub struct BufferedLogWriter {
    inner: Arc<Mutex<BufWriter<File>>>,
}

pub struct BufferedLogGuard<'a> {
    guard: MutexGuard<'a, BufWriter<File>>,
    flush_on_drop: bool,
}

impl BufferedLogWriter {
    pub fn new(file: File) -> Self {
        Self {
            inner: Arc::new(Mutex::new(BufWriter::new(file))),
        }
    }

    pub fn flush(&self) {
        if let Ok(mut writer) = self.inner.lock() {
            let _ = writer.flush();
        }
    }
}

impl Drop for BufferedLogWriter {
    fn drop(&mut self) {
        self.flush();
    }
}

impl Write for BufferedLogGuard<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.guard.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.guard.flush()
    }
}

impl Drop for BufferedLogGuard<'_> {
    fn drop(&mut self) {
        if self.flush_on_drop {
            let _ = self.guard.flush();
        }
    }
}

impl<'a> MakeWriter<'a> for BufferedLogWriter {
    type Writer = BufferedLogGuard<'a>;

    fn make_writer(&'a self) -> Self::Writer {
        BufferedLogGuard {
            guard: self.inner.lock().unwrap_or_else(|e| e.into_inner()),
            flush_on_drop: false,
        }
    }

    fn make_writer_for(&'a self, meta: &tracing::Metadata<'_>) -> Self::Writer {
        let flush_on_drop = matches!(*meta.level(), tracing::Level::WARN | tracing::Level::ERROR);
        BufferedLogGuard {
            guard: self.inner.lock().unwrap_or_else(|e| e.into_inner()),
            flush_on_drop,
        }
    }
}

fn default_filter() -> String {
    format!("info,{NOISY}")
}
// A bare level keeps GPU/audio crates at warn so `--log-level debug` stays readable.
fn expand_bare_level(raw: &str) -> String {
    match raw.parse::<LevelFilter>() {
        Ok(l) if l != LevelFilter::OFF => format!("{raw},{NOISY}"),
        _ => raw.to_string(),
    }
}
pub fn build_log_filter(
    cli: Option<&str>,
    jx2_log: Option<&str>,
    rust_log: Option<&str>,
) -> LogFilter {
    let picked = [
        (cli, "--log-level"),
        (jx2_log, "JX2_LOG"),
        (rust_log, "RUST_LOG"),
    ]
    .into_iter()
    .find_map(|(v, src)| {
        v.map(str::trim)
            .filter(|v| !v.is_empty())
            .map(|v| (expand_bare_level(v), src))
    });
    let (directives, source) = picked.unwrap_or_else(|| (default_filter(), "default"));
    match directives.parse::<Targets>() {
        Ok(targets) => LogFilter {
            targets,
            directives,
            source,
            invalid: None,
        },
        Err(err) => LogFilter {
            targets: default_filter().parse().expect("default filter is valid"),
            directives: default_filter(),
            source: "default",
            invalid: Some(format!("{source}={directives}: {err}")),
        },
    }
}
pub fn resolve_log_path(cli_file: Option<&Path>, logs_dir: &Path) -> PathBuf {
    cli_file.map_or_else(|| logs_dir.join("jx2-client.log"), Path::to_path_buf)
}
/// `YYYYMMDD-HHMMSS` UTC via civil-from-days (the workspace has no date crate).
pub fn format_utc_stamp(unix_secs: u64) -> String {
    let z = (unix_secs / 86_400) as i64 + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let (doy, s) = (doe - (365 * yoe + yoe / 4 - yoe / 100), unix_secs % 86_400);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (
        doy - (153 * mp + 2) / 5 + 1,
        if mp < 10 { mp + 3 } else { mp - 9 },
    );
    format!(
        "{:04}{month:02}{day:02}-{:02}{:02}{:02}",
        yoe + era * 400 + i64::from(month <= 2),
        s / 3600,
        s % 3600 / 60,
        s % 60
    )
}
/// Renames a non-empty `log_path` to `<stem>-<stamp>.<ext>`, then keeps the newest `keep` rotated siblings.
pub fn rotate_logs(log_path: &Path, stamp: &str, keep: usize) -> std::io::Result<()> {
    let (Some(stem), Some(ext)) = (
        log_path.file_stem().and_then(OsStr::to_str),
        log_path.extension().and_then(OsStr::to_str),
    ) else {
        return Ok(());
    };
    let dir = log_path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if fs::metadata(log_path).is_ok_and(|m| m.len() > 0) {
        fs::rename(log_path, dir.join(format!("{stem}-{stamp}.{ext}")))?;
    }
    let (prefix, suffix) = (format!("{stem}-"), format!(".{ext}"));
    let mut rotated: Vec<String> = fs::read_dir(dir)?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.starts_with(&prefix) && n.ends_with(&suffix))
        .collect();
    rotated.sort_unstable_by(|a, b| b.cmp(a));
    rotated.into_iter().skip(keep).for_each(|old| {
        let _ = fs::remove_file(dir.join(old));
    });
    Ok(())
}
pub fn build_subscriber(
    writer: BoxMakeWriter,
    targets: Targets,
) -> impl tracing::Subscriber + Send + Sync + 'static {
    tracing_subscriber::registry().with(
        tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_writer(writer)
            .with_filter(targets),
    )
}
pub fn append_log_line(log_path: &Path, line: &str) {
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log_path) {
        let _ = writeln!(file, "{line}");
    }
}
/// Rotates and opens the active log, installs the subscriber, and points the panic hook at the same path.
pub fn init_diagnostics(options: &LogOptions, logs_dir: &Path) -> ActiveLog {
    let env = |key| std::env::var(key).ok();
    let filter = build_log_filter(
        options.level.as_deref(),
        env("JX2_LOG").as_deref(),
        env("RUST_LOG").as_deref(),
    );
    let (path, mut warnings) = (
        resolve_log_path(options.file.as_deref(), logs_dir),
        Vec::new(),
    );
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        let _ = fs::create_dir_all(dir);
    }
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if let Err(err) = rotate_logs(&path, &format_utc_stamp(secs), 10) {
        warnings.push(format!("log rotation failed: {err}"));
    }
    let mut flush_guard = None;
    let writer = match OpenOptions::new().create(true).append(true).open(&path) {
        Ok(file) => {
            let buffered = BufferedLogWriter::new(file);
            flush_guard = Some(buffered.clone());
            if cfg!(debug_assertions) {
                BoxMakeWriter::new(buffered.and(std::io::stderr))
            } else {
                BoxMakeWriter::new(buffered)
            }
        }
        Err(err) => {
            warnings.push(format!("cannot open {}: {err}", path.display()));
            BoxMakeWriter::new(std::io::stderr)
        }
    };
    let _ = build_subscriber(writer, filter.targets.clone()).try_init();
    let hook_path = path.clone();
    let panic_flush = flush_guard.clone();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(writer) = &panic_flush {
            writer.flush();
        }
        append_log_line(&hook_path, &format!("PANIC: {info}"));
        if cfg!(debug_assertions) {
            eprintln!("PANIC: {info}");
        }
    }));
    ActiveLog {
        path,
        filter,
        warnings,
        flush_guard,
    }
}
