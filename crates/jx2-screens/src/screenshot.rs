use std::fs::{self, File};
use std::io::{self, BufWriter, ErrorKind};
use std::path::{Path, PathBuf};

/// Resolves the `[Client] CapPath` screenshot output directory against `install_root`.
/// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §5.
#[must_use]
pub fn screenshot_dir(install_root: &Path, cap_path: &str) -> PathBuf {
    let trimmed = cap_path.trim().trim_end_matches(['\\', '/']);
    let rel = if trimmed.is_empty() {
        "screenshot"
    } else {
        trimmed
    };
    let path = PathBuf::from(rel);
    if path.is_absolute() {
        path
    } else {
        install_root.join(path)
    }
}

/// Formats a UTC Unix timestamp as `YYYY-MM-DD_HH-MM-SS.png` (Howard Hinnant's civil-from-days).
/// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §5.
#[must_use]
pub fn format_screenshot_stamp(unix_secs: u64) -> String {
    let days = unix_secs / 86_400;
    let secs_of_day = unix_secs % 86_400;
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(month <= 2);

    format!("{year:04}-{month:02}-{day:02}_{hour:02}-{minute:02}-{second:02}.png")
}

/// Writes an 8-bit RGBA framebuffer to `<dir>/<YYYY-MM-DD_HH-MM-SS>.png`.
/// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §5.
pub fn write_screenshot_png(
    dir: &Path,
    unix_secs: u64,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> io::Result<PathBuf> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4));
    if width == 0 || height == 0 || expected != Some(rgba.len()) {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "invalid screenshot dimensions or RGBA buffer length",
        ));
    }
    fs::create_dir_all(dir)?;
    let path = dir.join(format_screenshot_stamp(unix_secs));
    let file = File::create(&path)?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| io::Error::other(e.to_string()))?;
    writer
        .write_image_data(rgba)
        .map_err(|e| io::Error::other(e.to_string()))?;
    Ok(path)
}
