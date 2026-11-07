//! Soi header RIFF/WAVE **chỉ để thống kê & chẩn đoán** (không dùng để giải mã).
//!
//! Việc giải mã thực sự do `symphonia` (qua `kira`) đảm nhận — module này tồn tại để:
//! 1. In bảng phân bố định dạng của `sound.pak` (AC-2 của `Task-09-01`);
//! 2. Phát hiện sớm các định dạng "lạ" trong dữ liệu gốc: `0x55` (MP3‑in‑WAV),
//!    `0x03` (IEEE float), `0x11` (IMA‑ADPCM) — xem `docs/tasks/FEAT-09/RE-FINDINGS.md` §4.5.

/// Thông tin header WAV đọc được (không bao gồm mẫu âm thanh).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WavProbe {
    /// `wFormatTag`: 1 = PCM, 3 = IEEE float, 0x11 = IMA‑ADPCM, 0x55 = MPEG Layer‑3.
    pub format_tag: u16,
    /// `nChannels`.
    pub channels: u16,
    /// `nSamplesPerSec`.
    pub sample_rate: u32,
    /// `wBitsPerSample`.
    pub bits_per_sample: u16,
    /// `nBlockAlign`.
    pub block_align: u16,
    /// Kích thước khai báo của chunk `data` (byte).
    pub data_len: Option<u32>,
}

const FMT_PCM: u16 = 0x0001;
const FMT_IEEE_FLOAT: u16 = 0x0003;
const FMT_IMA_ADPCM: u16 = 0x0011;
const FMT_MPEG: u16 = 0x0055;

impl WavProbe {
    /// `true` nếu là PCM 8/16‑bit — định dạng chiếm đa số trong `sound.pak`.
    #[must_use]
    pub fn is_pcm_8_or_16(&self) -> bool {
        self.format_tag == FMT_PCM && matches!(self.bits_per_sample, 8 | 16)
    }

    /// `true` nếu là một trong các định dạng "lạ" đã ghi nhận trong dữ liệu gốc.
    #[must_use]
    pub fn is_unusual(&self) -> bool {
        matches!(
            self.format_tag,
            FMT_IEEE_FLOAT | FMT_IMA_ADPCM | FMT_MPEG
        ) || !matches!(self.bits_per_sample, 8 | 16)
    }
}

/// Đọc header RIFF/WAVE. Trả `None` nếu không phải WAV hợp lệ.
///
/// Hàm thuần, không cấp phát, chịu được dữ liệu hỏng (không panic, không đọc tràn).
#[must_use]
pub fn inspect_wav(bytes: &[u8]) -> Option<WavProbe> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }

    let mut fmt: Option<(u16, u16, u32, u16, u16)> = None;
    let mut data_len: Option<u32> = None;
    let mut pos = 12usize;

    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let body_start = pos + 8;
        let body_end = body_start.saturating_add(size).min(bytes.len());
        let body = &bytes[body_start..body_end];

        if id == b"fmt " && body.len() >= 16 {
            fmt = Some((
                u16::from_le_bytes([body[0], body[1]]),
                u16::from_le_bytes([body[2], body[3]]),
                u32::from_le_bytes([body[4], body[5], body[6], body[7]]),
                u16::from_le_bytes([body[12], body[13]]),
                u16::from_le_bytes([body[14], body[15]]),
            ));
        } else if id == b"data" {
            data_len = Some(size as u32);
            // Không `break`: vẫn cần `fmt ` nếu nó nằm sau `data` (hiếm nhưng có).
        }

        // Chunk luôn được đệm chẵn (RIFF quy ước 2 byte).
        let advance = size.saturating_add(size & 1);
        if advance == 0 {
            break;
        }
        pos = body_start.saturating_add(advance);
    }

    let (format_tag, channels, sample_rate, block_align, bits_per_sample) = fmt?;
    Some(WavProbe {
        format_tag,
        channels,
        sample_rate,
        bits_per_sample,
        block_align,
        data_len,
    })
}

/// Nhận dạng MP3 thô (frame sync `0xFFEx` hoặc thẻ `ID3`).
#[must_use]
pub fn looks_like_mp3(bytes: &[u8]) -> bool {
    if bytes.len() >= 3 && &bytes[0..3] == b"ID3" {
        return true;
    }
    bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0
}

/// Trích nội dung chunk `data` của WAV (dùng cho trường hợp MP3‑in‑WAV, tag `0x0055`).
///
/// `symphonia` từ chối WAV chứa codec MP3 (`"wav: unsupported wave format"`), nhưng dữ liệu
/// bên trong chunk `data` lại chính là luồng MP3 hợp lệ — chỉ cần bóc header rồi đưa cho bộ
/// giải mã MP3. Đã kiểm chứng: `sound.pak` có đúng 2 entry như vậy.
#[must_use]
pub fn wav_data_chunk(bytes: &[u8]) -> Option<&[u8]> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut pos = 12usize;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let body_start = pos + 8;
        if id == b"data" {
            let end = body_start.saturating_add(size).min(bytes.len());
            return Some(&bytes[body_start..end]);
        }
        let advance = size.saturating_add(size & 1);
        if advance == 0 {
            break;
        }
        pos = body_start.saturating_add(advance);
    }
    None
}

/// Nhận dạng AIFF (`FORM....AIFF`) — 1 entry trong `sound.pak` là AIFF dù tên gọi là âm thanh.
#[must_use]
pub fn looks_like_aiff(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[0..4] == b"FORM" && (&bytes[8..12] == b"AIFF" || &bytes[8..12] == b"AIFC")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dựng WAV PCM tối thiểu để test (header 44 byte + mẫu).
    fn wav(format_tag: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
        let block_align = channels * bits / 8;
        let byte_rate = rate * u32::from(block_align);
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&((36 + data.len()) as u32).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&format_tag.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&byte_rate.to_le_bytes());
        out.extend_from_slice(&block_align.to_le_bytes());
        out.extend_from_slice(&bits.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
        out
    }

    #[test]
    fn parses_pcm16_mono() {
        let bytes = wav(1, 1, 22_050, 16, &[0, 0, 1, 0]);
        let p = inspect_wav(&bytes).expect("phải đọc được header");
        assert_eq!(p.format_tag, 1);
        assert_eq!(p.channels, 1);
        assert_eq!(p.sample_rate, 22_050);
        assert_eq!(p.bits_per_sample, 16);
        assert_eq!(p.block_align, 2);
        assert_eq!(p.data_len, Some(4));
        assert!(p.is_pcm_8_or_16());
        assert!(!p.is_unusual());
    }

    #[test]
    fn flags_unusual_formats() {
        let mp3_in_wav = wav(0x55, 2, 22_050, 0, &[0; 4]);
        let p = inspect_wav(&mp3_in_wav).expect("header");
        assert!(p.is_unusual());

        let float = wav(3, 2, 44_100, 32, &[0; 16]);
        let p = inspect_wav(&float).expect("header");
        assert!(p.is_unusual());
    }

    #[test]
    fn rejects_non_wav_and_truncated() {
        assert!(inspect_wav(b"").is_none());
        assert!(inspect_wav(b"RIFF").is_none());
        assert!(inspect_wav(b"RIFF\x00\x00\x00\x00WAVE").is_none());
        assert!(inspect_wav(b"JUNK\x10\x00\x00\x00WAVEfmt ").is_none());
    }

    #[test]
    fn tolerates_unknown_chunks_before_fmt() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&100u32.to_le_bytes());
        bytes.extend_from_slice(b"WAVE");
        bytes.extend_from_slice(b"LIST");
        bytes.extend_from_slice(&4u32.to_le_bytes());
        bytes.extend_from_slice(b"INFO");
        let inner = wav(1, 2, 44_100, 16, &[0; 8]);
        bytes.extend_from_slice(&inner[12..]);
        let p = inspect_wav(&bytes).expect("phải bỏ qua chunk lạ");
        assert_eq!(p.channels, 2);
        assert_eq!(p.sample_rate, 44_100);
    }

    #[test]
    fn detects_mp3() {
        assert!(looks_like_mp3(b"ID3\x03\x00"));
        assert!(looks_like_mp3(&[0xFF, 0xFB, 0x90, 0x00]));
        assert!(!looks_like_mp3(b"RIFF"));
    }
}
