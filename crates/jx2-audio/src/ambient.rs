//! Weather ambient audio table parsed from `\settings\weather\weather.ini`.

use std::collections::HashMap;

use jx2_vfs::{VfsError, VirtualFileSystem};

use crate::error::AudioError;

/// VFS path for weather audio/particle configuration (`z_unpacked.exe 0x004e0910`).
pub const WEATHER_INI_PATH: &str = r"\settings\weather\weather.ini";

/// Audio configuration for a `[Weather{:03}]` entry in `\settings\weather\weather.ini`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WeatherAudioEntry {
    pub weather_id: u8,
    pub rain_sound: Vec<u8>,
    pub flare_sounds: [Vec<u8>; 3],
    pub flare_time_ms: u32,
}

/// Lookup table of weather ambient loop and thunder/flare SFX paths.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WeatherAudioTable {
    entries: HashMap<u8, WeatherAudioEntry>,
}

impl WeatherAudioTable {
    /// Parses `\settings\weather\weather.ini` raw bytes preserving GBK path bytes.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Self {
        let mut entries = HashMap::new();
        let mut current_id: Option<u8> = None;

        for raw_line in bytes.split(|&b| b == b'\n') {
            let line = trim_ascii(raw_line.strip_suffix(b"\r").unwrap_or(raw_line));
            if line.is_empty() || line.starts_with(b";") || line.starts_with(b"//") {
                continue;
            }
            if line.starts_with(b"[") {
                current_id = None;
                if let Some(close) = line.iter().position(|&b| b == b']') {
                    let sec = trim_ascii(&line[1..close]);
                    if sec.len() > 7 && sec[..7].eq_ignore_ascii_case(b"Weather") {
                        if let Ok(s) = std::str::from_utf8(trim_ascii(&sec[7..])) {
                            if let Ok(id) = s.parse::<u8>() {
                                if id < 0xff {
                                    current_id = Some(id);
                                    entries.entry(id).or_insert_with(|| WeatherAudioEntry {
                                        weather_id: id,
                                        ..WeatherAudioEntry::default()
                                    });
                                }
                            }
                        }
                    }
                }
                continue;
            }
            let Some(id) = current_id else {
                continue;
            };
            let Some(eq_pos) = line.iter().position(|&b| b == b'=') else {
                continue;
            };
            let key = trim_ascii(&line[..eq_pos]);
            let val = strip_comment(trim_ascii(&line[eq_pos + 1..]));
            let Some(entry) = entries.get_mut(&id) else {
                continue;
            };
            if key.eq_ignore_ascii_case(b"RainSound") {
                entry.rain_sound = val.to_vec();
            } else if key.eq_ignore_ascii_case(b"FlareSound1") {
                entry.flare_sounds[0] = val.to_vec();
            } else if key.eq_ignore_ascii_case(b"FlareSound2") {
                entry.flare_sounds[1] = val.to_vec();
            } else if key.eq_ignore_ascii_case(b"FlareSound3") {
                entry.flare_sounds[2] = val.to_vec();
            } else if key.eq_ignore_ascii_case(b"FlareTime") {
                if let Ok(s) = std::str::from_utf8(val) {
                    if let Ok(ms) = s.parse::<u32>() {
                        entry.flare_time_ms = ms;
                    }
                }
            }
        }

        Self { entries }
    }

    /// Loads `\settings\weather\weather.ini` from `vfs`.
    pub fn load_from_vfs(vfs: &VirtualFileSystem) -> Result<Self, AudioError> {
        match vfs.read(WEATHER_INI_PATH) {
            Ok(bytes) => Ok(Self::parse(&bytes)),
            Err(VfsError::FileNotFound(_)) => Err(AudioError::NotFound {
                path: WEATHER_INI_PATH.to_string(),
            }),
            Err(other) => Err(AudioError::Vfs(other)),
        }
    }

    #[must_use]
    pub fn get(&self, weather_id: u8) -> Option<&WeatherAudioEntry> {
        if weather_id == 0xff {
            return None;
        }
        self.entries.get(&weather_id)
    }
}

fn trim_ascii(mut bytes: &[u8]) -> &[u8] {
    while let [first, rest @ ..] = bytes {
        if first.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    while let [rest @ .., last] = bytes {
        if last.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    bytes
}

fn strip_comment(bytes: &[u8]) -> &[u8] {
    let mut end = bytes.len();
    if let Some(pos) = bytes.iter().position(|&b| b == b';') {
        end = end.min(pos);
    }
    if let Some(pos) = bytes.windows(2).position(|w| w == b"//") {
        end = end.min(pos);
    }
    trim_ascii(&bytes[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_weather_audio_ini() {
        let ini = b"[Weather001]\nRainSound=\\Sound\\weather\\rain.wav ; loop\nFlareSound1=\\Sound\\weather\\thunder1.wav\nFlareTime=2500\n";
        let table = WeatherAudioTable::parse(ini);
        assert!(table.get(0xff).is_none());
        let w1 = table.get(1).expect("Weather001");
        assert_eq!(w1.rain_sound, br"\Sound\weather\rain.wav");
        assert_eq!(w1.flare_sounds[0], br"\Sound\weather\thunder1.wav");
        assert_eq!(w1.flare_time_ms, 2500);
    }
}
