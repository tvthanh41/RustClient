//! Configuration parser for JX2 `config.ini`.
//!
//! Provides parsing and serialization for client display settings, graphics parameters,
//! and arbitrary INI sections with safe fallbacks and validation.

use std::fs;
use std::path::Path;
use tracing::{debug, warn};

/// Window display mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindowMode {
    /// Windowed mode with border and title bar.
    #[default]
    Windowed,
    /// Borderless window matching desktop resolution.
    Borderless,
    /// Exclusive full screen mode.
    ExclusiveFullscreen,
}

/// Standard predefined resolutions in JX2.
pub const RESOLUTION_800X600: (u32, u32) = (800, 600);
pub const RESOLUTION_1024X768: (u32, u32) = (1024, 768);
pub const RESOLUTION_1280X720: (u32, u32) = (1280, 720);
/// Legacy `[Resolutions]` entry `Name_2=1280x960` (`0xa6e77a63`).
pub const RESOLUTION_1280X960: (u32, u32) = (1280, 960);
pub const RESOLUTION_1920X1080: (u32, u32) = (1920, 1080);

/// Resolutions offered by the legacy options screen, in `[Resolutions]` order.
pub const LEGACY_RESOLUTIONS: [(u32, u32); 4] = [
    RESOLUTION_800X600,
    RESOLUTION_1024X768,
    RESOLUTION_1280X960,
    RESOLUTION_1920X1080,
];

/// Parses `"WxH"` (case-insensitive `x`) and rejects values outside `MIN_*..=MAX_*`.
#[must_use]
pub fn parse_resolution(raw: &str) -> Option<(u32, u32)> {
    let (w, h) = raw.trim().split_once(['x', 'X'])?;
    let width = w.trim().parse::<u32>().ok()?;
    let height = h.trim().parse::<u32>().ok()?;
    if !(MIN_WIDTH..=MAX_WIDTH).contains(&width) || !(MIN_HEIGHT..=MAX_HEIGHT).contains(&height) {
        return None;
    }
    Some((width, height))
}

pub const MIN_WIDTH: u32 = 640;
pub const MIN_HEIGHT: u32 = 480;
pub const MAX_WIDTH: u32 = 7680;
pub const MAX_HEIGHT: u32 = 4320;

/// Parsed client application configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct AppConfig {
    /// Window title.
    pub title: String,
    /// Window client area width in pixels.
    pub width: u32,
    /// Window client area height in pixels.
    pub height: u32,
    /// Window display mode (Windowed, Borderless, ExclusiveFullscreen).
    pub mode: WindowMode,
    /// Target rendering FPS limit from `PaintFps` (0 = Uncapped).
    pub paint_fps: u32,
    /// Whether ground prerendering is enabled (`PrerenderGround`).
    pub prerender_ground: bool,
    /// Whether dynamic lighting is enabled (`DynamicLight`).
    pub dynamic_light: bool,
    /// Screenshot save path (`CapPath`).
    pub cap_path: String,
    /// Representation engine version (`Represent`), typically 3.
    pub represent: u32,
    /// Whether VSync should be enabled (if target_fps is 0 or matches display).
    pub vsync: bool,
    /// Ordered, case-preserving INI sections: `(section_name, [(key, value), ...])`.
    /// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §4.1.
    pub extra_sections: Vec<(String, Vec<(String, String)>)>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            title: "Võ Lâm Truyền Kỳ 2 - Rust Client".to_string(),
            width: 800,
            height: 600,
            mode: WindowMode::Windowed,
            paint_fps: 60,
            prerender_ground: true,
            dynamic_light: true,
            cap_path: "screenshot".to_string(),
            represent: 3,
            vsync: true,
            extra_sections: Vec::new(),
        }
    }
}

impl AppConfig {
    /// Creates a configuration with default values and a specific title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Default::default()
        }
    }

    /// Loads configuration from an INI file. If the file does not exist or fails to read,
    /// returns default configuration with a logged warning.
    pub fn from_file_or_default<P: AsRef<Path>>(path: P) -> Self {
        let p = path.as_ref();
        if !p.exists() {
            debug!("Config file {:?} does not exist, using defaults", p);
            return Self::default();
        }

        match fs::read_to_string(p) {
            Ok(content) => Self::parse_ini_str(&content),
            Err(e) => {
                warn!("Failed to read config file {:?}: {}, using defaults", p, e);
                Self::default()
            }
        }
    }

    /// Loads configuration from an INI file. Returns `Err` on I/O error.
    pub fn from_file<P: AsRef<Path>>(path: P) -> std::io::Result<Self> {
        let content = fs::read_to_string(path)?;
        Ok(Self::parse_ini_str(&content))
    }

    /// Parses an INI formatted string into `AppConfig`.
    pub fn parse_ini_str(ini_text: &str) -> Self {
        let mut sections: Vec<(String, Vec<(String, String)>)> = Vec::new();
        let mut current_section = String::new();

        for line in ini_text.lines() {
            let mut line = line.trim();

            // Strip trailing comments (starting with ; or #)
            if let Some(pos) = line.find(';') {
                line = line[..pos].trim();
            }
            if let Some(pos) = line.find('#') {
                line = line[..pos].trim();
            }

            if line.is_empty() {
                continue;
            }

            // Check for section header [SectionName]
            if line.starts_with('[') && line.ends_with(']') && line.len() >= 2 {
                current_section = line[1..line.len() - 1].trim().to_string();
                if !current_section.is_empty()
                    && !sections
                        .iter()
                        .any(|(sec, _)| sec.eq_ignore_ascii_case(&current_section))
                {
                    sections.push((current_section.clone(), Vec::new()));
                }
                continue;
            }

            // Parse key=value
            if let Some(eq_idx) = line.find('=') {
                let key = line[..eq_idx].trim();
                let val = line[eq_idx + 1..].trim().to_string();
                if !key.is_empty() && !current_section.is_empty() {
                    upsert_extra(&mut sections, &current_section, key, val);
                }
            }
        }

        let mut config = Self::default();

        // Extract settings from the [Client] section (case-insensitive)
        if let Some(fs_val) = lookup_extra(&sections, "Client", "fullscreen") {
            config.mode = match fs_val.trim() {
                "1" | "true" | "yes" => WindowMode::ExclusiveFullscreen,
                "2" | "borderless" => WindowMode::Borderless,
                _ => WindowMode::Windowed,
            };
        }

        if let Some(fps_val) = lookup_extra(&sections, "Client", "paintfps") {
            if let Ok(fps) = fps_val.trim().parse::<u32>() {
                // 0 means uncapped; otherwise clamp to [15, 360]
                config.paint_fps = if fps == 0 { 0 } else { fps.clamp(15, 360) };
            }
        }

        if let Some(w_val) = lookup_extra(&sections, "Client", "width") {
            if let Ok(w) = w_val.trim().parse::<u32>() {
                config.width = w.clamp(MIN_WIDTH, MAX_WIDTH);
            }
        }
        if let Some(h_val) = lookup_extra(&sections, "Client", "height") {
            if let Ok(h) = h_val.trim().parse::<u32>() {
                config.height = h.clamp(MIN_HEIGHT, MAX_HEIGHT);
            }
        }

        if let Some(val) = lookup_extra(&sections, "Client", "prerenderground") {
            config.prerender_ground = parse_bool(val, true);
        }

        if let Some(val) = lookup_extra(&sections, "Client", "dynamiclight") {
            config.dynamic_light = parse_bool(val, true);
        }

        if let Some(val) = lookup_extra(&sections, "Client", "cappath") {
            if !val.trim().is_empty() {
                config.cap_path = val.trim().to_string();
            }
        }

        if let Some(val) = lookup_extra(&sections, "Client", "represent") {
            if let Ok(r) = val.trim().parse::<u32>() {
                config.represent = r;
            }
        }

        // Non-legacy Rust setting; defaults to true when absent.
        // See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §4.4.
        if let Some(val) = lookup_extra(&sections, "Client", "vsync") {
            config.vsync = parse_bool(val, true);
        }

        config.extra_sections = sections;

        config
    }

    /// Serializes the current configuration into INI format string.
    pub fn to_ini_string(&self) -> String {
        let mut out = String::new();
        out.push_str("[Client]\n");
        let fs_int = match self.mode {
            WindowMode::Windowed => 0,
            WindowMode::ExclusiveFullscreen => 1,
            WindowMode::Borderless => 2,
        };
        out.push_str(&format!("FullScreen={}\n", fs_int));
        out.push_str(&format!("PaintFps={}\n", self.paint_fps));
        out.push_str(&format!("Width={}\n", self.width));
        out.push_str(&format!("Height={}\n", self.height));
        out.push_str(&format!(
            "PrerenderGround={}\n",
            if self.prerender_ground { 1 } else { 0 }
        ));
        out.push_str(&format!(
            "DynamicLight={}\n",
            if self.dynamic_light { 1 } else { 0 }
        ));
        out.push_str(&format!("CapPath={}\n", self.cap_path));
        out.push_str(&format!("Represent={}\n", self.represent));
        out.push_str(&format!("VSync={}\n", if self.vsync { 1 } else { 0 }));
        if let Some((_, client_kvs)) = self
            .extra_sections
            .iter()
            .find(|(sec, _)| sec.eq_ignore_ascii_case("client"))
        {
            for (k, v) in client_kvs {
                if !KNOWN_CLIENT_KEYS
                    .iter()
                    .any(|known| k.eq_ignore_ascii_case(known))
                {
                    out.push_str(&format!("{}={}\n", k, v));
                }
            }
        }

        // Append any extra sections
        for (sec_name, kvs) in &self.extra_sections {
            if sec_name.is_empty() || sec_name.eq_ignore_ascii_case("client") {
                continue;
            }
            out.push_str(&format!("\n[{}]\n", sec_name));
            for (k, v) in kvs {
                out.push_str(&format!("{}={}\n", k, v));
            }
        }

        out
    }

    /// Saves the configuration to a file on disk.
    pub fn save_to_file<P: AsRef<Path>>(&self, path: P) -> std::io::Result<()> {
        let content = self.to_ini_string();
        fs::write(path, content)
    }

    /// Looks up a value from an arbitrary section by section and key names.
    pub fn get_extra_value(&self, section: &str, key: &str) -> Option<&str> {
        lookup_extra(&self.extra_sections, section, key)
    }

    /// Inserts or updates a value in an arbitrary section, matching names case-insensitively while preserving stored casing.
    pub fn set_extra_value(&mut self, section: &str, key: &str, value: impl Into<String>) {
        upsert_extra(&mut self.extra_sections, section, key, value.into());
    }
}

const KNOWN_CLIENT_KEYS: [&str; 9] = [
    "fullscreen",
    "paintfps",
    "width",
    "height",
    "prerenderground",
    "dynamiclight",
    "cappath",
    "represent",
    "vsync",
];

fn lookup_extra<'a>(
    sections: &'a [(String, Vec<(String, String)>)],
    section: &str,
    key: &str,
) -> Option<&'a str> {
    sections
        .iter()
        .find(|(sec, _)| sec.eq_ignore_ascii_case(section))
        .and_then(|(_, kvs)| {
            kvs.iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v.as_str())
        })
}

fn upsert_extra(
    sections: &mut Vec<(String, Vec<(String, String)>)>,
    section: &str,
    key: &str,
    value: String,
) {
    if let Some((_, kvs)) = sections
        .iter_mut()
        .find(|(sec, _)| sec.eq_ignore_ascii_case(section))
    {
        if let Some((_, existing)) = kvs.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(key)) {
            *existing = value;
        } else {
            kvs.push((key.to_string(), value));
        }
    } else {
        sections.push((section.to_string(), vec![(key.to_string(), value)]));
    }
}

fn parse_bool(val: &str, default: bool) -> bool {
    match val.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => true,
        "0" | "false" | "no" | "off" => false,
        _ => default,
    }
}
