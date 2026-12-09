//! Configuration parser for JX2 `config.ini`.
//!
//! Provides parsing and serialization for client display settings, graphics parameters,
//! and arbitrary INI sections with safe fallbacks and validation.

use std::collections::HashMap;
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
    /// Raw key-value pairs grouped by section name for any custom INI sections.
    pub extra_sections: HashMap<String, HashMap<String, String>>,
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
            extra_sections: HashMap::new(),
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
        let mut sections: HashMap<String, HashMap<String, String>> = HashMap::new();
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
                current_section = line[1..line.len() - 1].trim().to_ascii_lowercase();
                continue;
            }

            // Parse key=value
            if let Some(eq_idx) = line.find('=') {
                let key = line[..eq_idx].trim().to_ascii_lowercase();
                let val = line[eq_idx + 1..].trim().to_string();
                if !key.is_empty() {
                    sections
                        .entry(current_section.clone())
                        .or_default()
                        .insert(key, val);
                }
            }
        }

        let mut config = Self::default();

        // Extract settings from the [Client] section (case-insensitive)
        if let Some(client_sec) = sections.get("client") {
            // FullScreen
            if let Some(fs_val) = client_sec.get("fullscreen") {
                config.mode = match fs_val.trim() {
                    "1" | "true" | "yes" => WindowMode::ExclusiveFullscreen,
                    "2" | "borderless" => WindowMode::Borderless,
                    _ => WindowMode::Windowed,
                };
            }

            // PaintFps
            if let Some(fps_val) = client_sec.get("paintfps") {
                if let Ok(fps) = fps_val.trim().parse::<u32>() {
                    // 0 means uncapped; otherwise clamp to [15, 360]
                    config.paint_fps = if fps == 0 { 0 } else { fps.clamp(15, 360) };
                }
            }

            // Width & Height (if specified)
            if let Some(w_val) = client_sec.get("width") {
                if let Ok(w) = w_val.trim().parse::<u32>() {
                    config.width = w.clamp(MIN_WIDTH, MAX_WIDTH);
                }
            }
            if let Some(h_val) = client_sec.get("height") {
                if let Ok(h) = h_val.trim().parse::<u32>() {
                    config.height = h.clamp(MIN_HEIGHT, MAX_HEIGHT);
                }
            }

            // PrerenderGround
            if let Some(val) = client_sec.get("prerenderground") {
                config.prerender_ground = parse_bool(val, true);
            }

            // DynamicLight
            if let Some(val) = client_sec.get("dynamiclight") {
                config.dynamic_light = parse_bool(val, true);
            }

            // CapPath
            if let Some(val) = client_sec.get("cappath") {
                if !val.trim().is_empty() {
                    config.cap_path = val.trim().to_string();
                }
            }

            // Represent
            if let Some(val) = client_sec.get("represent") {
                if let Ok(r) = val.trim().parse::<u32>() {
                    config.represent = r;
                }
            }
        }

        // Store any remaining sections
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

        // Append any extra sections
        for (sec_name, kvs) in &self.extra_sections {
            if sec_name.eq_ignore_ascii_case("client") {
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
        let sec_lower = section.to_ascii_lowercase();
        let key_lower = key.to_ascii_lowercase();
        self.extra_sections
            .get(&sec_lower)
            .and_then(|kvs| kvs.get(&key_lower))
            .map(|s| s.as_str())
    }

    /// Inserts or updates a value in an arbitrary section, normalizing names to ASCII lowercase.
    pub fn set_extra_value(&mut self, section: &str, key: &str, value: impl Into<String>) {
        self.extra_sections
            .entry(section.to_ascii_lowercase())
            .or_default()
            .insert(key.to_ascii_lowercase(), value.into());
    }
}

fn parse_bool(val: &str, default: bool) -> bool {
    match val.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => true,
        "0" | "false" | "no" | "off" => false,
        _ => default,
    }
}
