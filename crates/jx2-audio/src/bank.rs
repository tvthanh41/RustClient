//! Kho âm thanh hiệu ứng (SFX) — tương ứng `KObjCache` + `KWavSound` trong `sound.dll`.
//!
//! **Bằng chứng gốc** (`docs/tasks/FEAT-09/RE-FINDINGS.md` §4.1–§4.4):
//! - Mỗi tên âm thanh được cache theo **tên tệp**; lần đầu gặp thì nạp **toàn bộ PCM vào RAM**
//!   (`Lock`/`memcpy`/`Unlock`) ⇒ phát với độ trễ ≈ 0.
//! - Đối tượng chỉ bị giải phóng khi **không còn voice nào đang phát** (`isFree = !IsPlaying`).
//!
//! Bản Rust dùng **LRU có hạn mức** (tổng RAM có trần, tránh phình khi đi qua nhiều bản đồ) và
//! cho phép **ghim** (pin) các clip đang phát để không bị đuổi khỏi cache.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use jx2_vfs::{hash_bytes, hash_virtual_path, VfsError, VirtualFileSystem};

use crate::{decode::DecodedAudio, error::AudioError};

/// Một đoạn âm thanh đã giải mã, dùng lại được nhiều lần (mẫu nằm trong `Arc<[Frame]>`).
#[derive(Debug, Clone)]
pub struct SoundClip {
    /// Hash `g_FileNameHash` của đường dẫn ảo (khoá cache).
    pub hash: u32,
    /// Tên hiển thị (đã chuẩn hoá với ASCII; tên CJK/GBK có thể bị thay thế khi hiển thị).
    pub name: Arc<str>,
    /// Dữ liệu đã giải mã.
    pub audio: DecodedAudio,
    /// Ước lượng RAM của mẫu đã giải mã (`frames × 8 byte`, stereo `f32`).
    pub bytes: usize,
    /// Kích thước entry gốc trong PAK (byte) — chỉ để chẩn đoán.
    pub source_bytes: usize,
}

impl SoundClip {
    /// Tạo clip từ dữ liệu đã giải mã.
    #[must_use]
    pub fn new(
        hash: u32,
        name: impl Into<Arc<str>>,
        audio: DecodedAudio,
        source_bytes: usize,
    ) -> Self {
        let bytes = (audio.info.frames as usize).saturating_mul(8);
        Self {
            hash,
            name: name.into(),
            audio,
            bytes,
            source_bytes,
        }
    }

    /// Tần số lấy mẫu.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.audio.info.sample_rate
    }

    /// Thời lượng.
    #[must_use]
    pub fn duration(&self) -> Duration {
        self.audio.info.duration
    }
}

/// Thống kê cache (dùng cho log/đo hiệu năng).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BankStats {
    /// Số lần tìm thấy clip trong cache.
    pub hits: u64,
    /// Số lần không có trong cache (phải nạp).
    pub misses: u64,
    /// Số clip đã nạp thành công từ VFS.
    pub loads: u64,
    /// Số clip bị đuổi khỏi cache do vượt hạn mức.
    pub evictions: u64,
    /// Số lần nạp thất bại (thiếu tệp / giải mã lỗi).
    pub failures: u64,
}

/// Kết quả nạp trước một lô âm thanh.
#[derive(Debug, Default)]
pub struct PreloadReport {
    /// Tổng số tên được yêu cầu.
    pub requested: usize,
    /// Các tên nạp thành công.
    pub ok: Vec<String>,
    /// Các tên thất bại kèm lý do.
    pub failed: Vec<(String, AudioError)>,
}

impl PreloadReport {
    /// Số tên nạp thành công.
    #[must_use]
    pub fn success_count(&self) -> usize {
        self.ok.len()
    }

    /// `true` nếu mọi tên đều nạp được.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.failed.is_empty()
    }
}

/// Một dòng trong `\settings\sound_list.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundListEntry {
    /// Tên section (`Ui`, `Game`…).
    pub section: String,
    /// Chỉ số trong section (khoá `0`, `1`, …).
    pub index: u32,
    /// **Byte gốc** của đường dẫn (giữ nguyên GBK để băm đúng — xem `RE-FINDINGS` §8.2).
    pub raw_name: Vec<u8>,
    /// Chuỗi hiển thị (lossy) để log.
    pub display: String,
}

/// Phân tích `\settings\sound_list.txt` ở mức **byte** (không decode UTF-8/GBK).
///
/// Lý do không dùng parser INI của `jx2-data`: 7 tiếng UI có tên CJK mã hoá GBK
/// (`\Sound\IB\上锁.wav`…). Hash `g_FileNameHash` phải tính trên **byte gốc**, nên nếu
/// decode sang `String` rồi băm lại sẽ sai.
#[must_use]
pub fn parse_sound_list(bytes: &[u8]) -> Vec<SoundListEntry> {
    let mut out = Vec::new();
    let mut section = String::from("");

    for raw_line in bytes.split(|&b| b == b'\n') {
        let line = trim_ascii(raw_line);
        if line.is_empty() || line[0] == b';' || line[0] == b'#' {
            continue;
        }
        if line[0] == b'[' && line.ends_with(b"]") {
            section = String::from_utf8_lossy(&line[1..line.len() - 1])
                .trim()
                .to_string();
            continue;
        }
        let Some(eq) = line.iter().position(|&b| b == b'=') else {
            continue;
        };
        let key = trim_ascii(&line[..eq]);
        let value = trim_ascii(&line[eq + 1..]);
        if value.is_empty() {
            continue;
        }
        let index = std::str::from_utf8(key)
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0);
        out.push(SoundListEntry {
            section: section.clone(),
            index,
            raw_name: value.to_vec(),
            display: String::from_utf8_lossy(value).to_string(),
        });
    }

    out
}

/// Lookup table for `[Ui]` (`0..=15`) and `[Game]` (`0..=13`) entries in `\settings\sound_list.txt`.
///
/// Stores raw GBK path bytes verbatim so callers can pass them straight to
/// [`crate::AudioEngine::play_sfx_raw`] without lossy UTF-8 conversion.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoundListTable {
    ui: HashMap<u32, Vec<u8>>,
    game: HashMap<u32, Vec<u8>>,
}

impl SoundListTable {
    /// Parse `\settings\sound_list.txt` bytes into `[Ui]` and `[Game]` index tables.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Self {
        let mut ui = HashMap::new();
        let mut game = HashMap::new();
        for entry in parse_sound_list(bytes) {
            if entry.section.eq_ignore_ascii_case("Ui") {
                ui.insert(entry.index, entry.raw_name);
            } else if entry.section.eq_ignore_ascii_case("Game") {
                game.insert(entry.index, entry.raw_name);
            }
        }
        Self { ui, game }
    }

    /// Load and parse `\settings\sound_list.txt` from VFS.
    pub fn load_from_vfs(vfs: &VirtualFileSystem) -> Result<Self, AudioError> {
        let path = crate::sfx::SOUND_LIST_PATH;
        match vfs.read(path) {
            Ok(bytes) => Ok(Self::parse(&bytes)),
            Err(VfsError::FileNotFound(_)) => Err(AudioError::NotFound {
                path: path.to_string(),
            }),
            Err(other) => Err(AudioError::Vfs(other)),
        }
    }

    /// Resolve a raw GBK SFX path from `[Ui]` (indices `0..=15`).
    #[must_use]
    pub fn ui_raw(&self, index: u32) -> Option<&[u8]> {
        self.ui.get(&index).map(Vec::as_slice)
    }

    /// Resolve a raw GBK SFX path from `[Game]` (indices `0..=13`).
    #[must_use]
    pub fn game_raw(&self, index: u32) -> Option<&[u8]> {
        self.game.get(&index).map(Vec::as_slice)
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

/// Kho SFX có cache LRU.
pub struct SoundBank {
    vfs: Arc<VirtualFileSystem>,
    clips: HashMap<u32, Arc<SoundClip>>,
    missing: HashSet<u32>,
    last_use: HashMap<u32, u64>,
    pinned: HashSet<u32>,
    clock: u64,
    capacity: usize,
    stats: BankStats,
}

impl SoundBank {
    /// Tạo kho với hạn mức `capacity` clip (mặc định khuyến nghị: 128).
    #[must_use]
    pub fn new(vfs: Arc<VirtualFileSystem>, capacity: usize) -> Self {
        Self {
            vfs,
            clips: HashMap::new(),
            missing: HashSet::new(),
            last_use: HashMap::new(),
            pinned: HashSet::new(),
            clock: 0,
            capacity,
            stats: BankStats::default(),
        }
    }

    /// Hạn mức clip.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// VFS mà kho đang đọc.
    #[must_use]
    pub fn vfs(&self) -> &Arc<VirtualFileSystem> {
        &self.vfs
    }

    /// Số clip đang giữ trong cache.
    #[must_use]
    pub fn len(&self) -> usize {
        self.clips.len()
    }

    /// Cache rỗng?
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.clips.is_empty()
    }

    /// Thống kê cache.
    #[must_use]
    pub fn stats(&self) -> BankStats {
        self.stats
    }

    /// Ước lượng RAM của các clip đang giữ.
    #[must_use]
    pub fn estimated_bytes(&self) -> usize {
        self.clips.values().map(|c| c.bytes).sum()
    }

    /// Số clip đang bị ghim.
    #[must_use]
    pub fn pinned_count(&self) -> usize {
        self.pinned.len()
    }

    /// Đường dẫn ảo đã có trong cache chưa.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.clips.contains_key(&hash_virtual_path(name))
    }

    /// Lấy clip theo tên, nạp nếu chưa có.
    ///
    /// # Lỗi
    /// [`AudioError::NotFound`] nếu không có trong PAK, [`AudioError::Decode`] nếu hỏng.
    pub fn clip(&mut self, name: &str) -> Result<Arc<SoundClip>, AudioError> {
        let hash = hash_virtual_path(name);
        self.clip_by_hash(hash, name)
    }

    /// Lấy clip theo hash đã tính sẵn (dùng cho tên GBK).
    ///
    /// # Lỗi
    /// Như [`SoundBank::clip`].
    pub fn clip_by_hash(&mut self, hash: u32, label: &str) -> Result<Arc<SoundClip>, AudioError> {
        if let Some(clip) = self.clips.get(&hash).cloned() {
            self.stats.hits += 1;
            self.touch(hash);
            return Ok(clip);
        }
        // Negative-cache missing/corrupt hashes to avoid repeated PAK scans and error String allocs.
        if self.missing.contains(&hash) {
            return Err(AudioError::NotFound {
                path: String::new(),
            });
        }

        self.stats.misses += 1;
        let clip = match self.load(hash, label) {
            Ok(clip) => clip,
            Err(err) => {
                self.missing.insert(hash);
                self.stats.failures += 1;
                return Err(err);
            }
        };
        let clip = Arc::new(clip);
        self.stats.loads += 1;
        self.remember(hash, Arc::clone(&clip));
        Ok(clip)
    }

    /// Nạp trước một lô tên (không dừng khi một tên lỗi).
    pub fn preload<'a>(&mut self, names: impl IntoIterator<Item = &'a str>) -> PreloadReport {
        let names: Vec<&str> = names.into_iter().collect();
        let mut report = PreloadReport {
            requested: names.len(),
            ..Default::default()
        };
        for name in names {
            match self.clip(name) {
                Ok(_) => report.ok.push(name.to_string()),
                Err(err) => report.failed.push((name.to_string(), err)),
            }
        }
        report
    }

    /// Nạp trước bằng **byte gốc** (tên GBK trong `sound_list.txt`).
    pub fn preload_raw<'a>(&mut self, names: impl IntoIterator<Item = &'a [u8]>) -> PreloadReport {
        let names: Vec<&[u8]> = names.into_iter().collect();
        let mut report = PreloadReport {
            requested: names.len(),
            ..Default::default()
        };
        for raw in names {
            let hash = hash_bytes(raw);
            let display = String::from_utf8_lossy(raw).to_string();
            match self.clip_by_hash(hash, &display) {
                Ok(_) => report.ok.push(display),
                Err(err) => report.failed.push((display, err)),
            }
        }
        report
    }

    /// Nạp toàn bộ `\settings\sound_list.txt` (đã đọc sẵn) cho các section chỉ định.
    ///
    /// Trả `(entries_đã_phân_tích, report)` để caller log được số dòng tìm thấy.
    pub fn load_sound_list(&mut self, bytes: &[u8], sections: &[&str]) -> (usize, PreloadReport) {
        let entries = parse_sound_list(bytes);
        let selected: Vec<&SoundListEntry> = entries
            .iter()
            .filter(|entry| {
                sections
                    .iter()
                    .any(|s| entry.section.eq_ignore_ascii_case(s))
            })
            .collect();
        let names: Vec<&[u8]> = selected.iter().map(|e| e.raw_name.as_slice()).collect();
        let report = self.preload_raw(names);
        (selected.len(), report)
    }

    /// Ghim một clip để LRU không đuổi (dùng khi đang phát).
    pub fn pin(&mut self, hash: u32) {
        self.pinned.insert(hash);
    }

    /// Bỏ ghim.
    pub fn unpin(&mut self, hash: u32) {
        self.pinned.remove(&hash);
    }

    /// Bỏ ghim toàn bộ (dùng cho `stop_all`).
    pub fn unpin_all(&mut self) {
        self.pinned.clear();
    }

    fn load(&self, hash: u32, label: &str) -> Result<SoundClip, AudioError> {
        let bytes = match self.vfs.read_file_by_hash(hash) {
            Ok(bytes) => bytes,
            Err(VfsError::FileNotFound(_)) => {
                return Err(AudioError::NotFound {
                    path: label.to_string(),
                });
            }
            Err(other) => return Err(AudioError::Vfs(other)),
        };
        let source_bytes = bytes.len();
        let audio = crate::decode::decode_bytes(bytes, label)?;
        Ok(SoundClip::new(hash, label, audio, source_bytes))
    }

    fn touch(&mut self, hash: u32) {
        self.clock += 1;
        self.last_use.insert(hash, self.clock);
    }

    fn remember(&mut self, hash: u32, clip: Arc<SoundClip>) {
        self.touch(hash);
        self.clips.insert(hash, clip);
        self.evict_if_needed();
    }

    fn evict_if_needed(&mut self) {
        while self.clips.len() > self.capacity {
            let victim = self
                .clips
                .keys()
                .copied()
                .filter(|hash| !self.pinned.contains(hash))
                .min_by_key(|hash| self.last_use.get(hash).copied().unwrap_or(0));
            match victim {
                Some(hash) => {
                    self.clips.remove(&hash);
                    self.last_use.remove(&hash);
                    self.stats.evictions += 1;
                }
                None => {
                    // Mọi clip đều đang phát ⇒ chấp nhận vượt hạn mức thay vì làm mất âm thanh.
                    tracing::warn!(
                        capacity = self.capacity,
                        pinned = self.pinned.len(),
                        "SoundBank: mọi clip đều đang phát, tạm vượt hạn mức cache"
                    );
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sound_list_keeping_raw_bytes() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"; comment\r\n[Ui]\r\n0=\\Sound\\sound_i001.wav\r\n");
        bytes.extend_from_slice(b"9=\\Sound\\IB\\\xd2\xf4\xd1\xd4.wav\r\n");
        bytes.extend_from_slice(b"[Game]\n1=\\Sound\\sound_i003.wav\n");

        let entries = parse_sound_list(&bytes);
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].section, "Ui");
        assert_eq!(entries[0].index, 0);
        assert_eq!(entries[0].raw_name, b"\\Sound\\sound_i001.wav");
        assert_eq!(entries[1].index, 9);
        assert_eq!(
            entries[1].raw_name,
            vec![
                b'\\', b'S', b'o', b'u', b'n', b'd', b'\\', b'I', b'B', b'\\', 0xD2, 0xF4, 0xD1,
                0xD4, b'.', b'w', b'a', b'v'
            ]
        );
        assert_eq!(entries[2].section, "Game");
    }

    #[test]
    fn ignores_malformed_lines() {
        let entries = parse_sound_list(b"no-equals\n[Bad\n=\n; x=y\n");
        assert!(entries.is_empty());
    }

    #[test]
    fn missing_hash_is_cached_and_skips_repeat_lookup() {
        let vfs = Arc::new(VirtualFileSystem::new(
            std::path::Path::new("."),
            jx2_vfs::FindFileMode::PakFirst,
        ));
        let mut bank = SoundBank::new(vfs, 8);
        let hash_a = hash_virtual_path(r"\sound\missing_sfx_a.wav");
        let hash_b = hash_virtual_path(r"\sound\missing_sfx_b.wav");

        let err1 = bank
            .clip_by_hash(hash_a, r"\sound\missing_sfx_a.wav")
            .expect_err("first lookup must fail");
        assert!(matches!(err1, AudioError::NotFound { ref path } if !path.is_empty()));
        assert_eq!(bank.stats().misses, 1);
        assert_eq!(bank.stats().failures, 1);
        assert!(bank.missing.contains(&hash_a));

        // Repeat lookup for hash_a short-circuits via negative cache without re-scanning VFS.
        let err2 = bank
            .clip_by_hash(hash_a, r"\sound\missing_sfx_a.wav")
            .expect_err("cached missing lookup must fail");
        assert!(matches!(err2, AudioError::NotFound { ref path } if path.is_empty()));
        assert_eq!(bank.stats().misses, 1);
        assert_eq!(bank.stats().failures, 1);

        // Distinct uncached hash still performs a VFS lookup.
        let err3 = bank
            .clip_by_hash(hash_b, r"\sound\missing_sfx_b.wav")
            .expect_err("uncached hash must fail");
        assert!(matches!(err3, AudioError::NotFound { ref path } if !path.is_empty()));
        assert_eq!(bank.stats().misses, 2);
        assert_eq!(bank.stats().failures, 2);
    }
}
