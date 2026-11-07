//! Giải mã dữ liệu âm thanh (WAV/MP3) nằm trong bộ nhớ — nguồn luôn là byte đọc từ PAK.
//!
//! Bản gốc `sound.dll` mở tệp qua `g_OpenFile` (VFS của `shiina.dll`) rồi tự giải mã MP3/WAV.
//! Ở bản Rust, byte PAK được đưa thẳng cho `symphonia` (qua `kira::StaticSoundData::from_cursor`)
//! nên không cần tệp tạm trên đĩa và không phụ thuộc đường dẫn vật lý.

pub mod probe;

use std::io::Cursor;

use kira::sound::static_sound::StaticSoundData;

use crate::error::AudioError;

/// Thông tin mô tả một đoạn âm thanh đã giải mã.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioInfo {
    /// Tần số lấy mẫu (Hz).
    pub sample_rate: u32,
    /// Tổng số frame stereo (`kira::Frame` luôn là stereo).
    pub frames: u64,
    /// Thời lượng.
    pub duration: std::time::Duration,
    /// Số kênh **gốc** khai báo trong header WAV (chỉ biết được với WAV; MP3 ⇒ `None`).
    pub source_channels: Option<u16>,
}

/// Âm thanh đã giải mã, sẵn sàng phát.
#[derive(Debug, Clone)]
pub struct DecodedAudio {
    /// Dữ liệu của `kira` (clone rẻ — mẫu nằm trong `Arc<[Frame]>`).
    pub sound: StaticSoundData,
    /// Thông tin mô tả.
    pub info: AudioInfo,
}

/// Giải mã một khối byte (WAV hoặc MP3) thành [`DecodedAudio`].
///
/// `label` chỉ dùng cho thông báo lỗi (thường là đường dẫn ảo hoặc hash hex).
///
/// # Lỗi
/// - [`AudioError::EmptyAudio`] nếu `bytes` rỗng.
/// - [`AudioError::Decode`] nếu `symphonia` không nhận dạng/giải mã được.
pub fn decode_bytes(bytes: Vec<u8>, label: &str) -> Result<DecodedAudio, AudioError> {
    if bytes.is_empty() {
        return Err(AudioError::EmptyAudio {
            path: label.to_string(),
        });
    }

    let wav = probe::inspect_wav(&bytes);

    // MP3 bọc trong WAV (tag 0x0055): symphonia từ chối, nhưng chunk `data` là luồng MP3 hợp lệ.
    // Đã kiểm chứng: `sound.pak` có đúng 2 entry như vậy (RE-FINDINGS §4.5).
    let sound = if matches!(wav, Some(info) if info.format_tag == 0x0055) {
        match StaticSoundData::from_cursor(Cursor::new(bytes.clone())) {
            Ok(sound) => Ok(sound),
            Err(direct_err) => match probe::wav_data_chunk(&bytes) {
                Some(payload) => StaticSoundData::from_cursor(Cursor::new(payload.to_vec()))
                    .map_err(|err| AudioError::Decode {
                        path: label.to_string(),
                        reason: format!("MP3-in-WAV: {err:?} (gốc: {direct_err:?})"),
                    }),
                None => Err(AudioError::Decode {
                    path: label.to_string(),
                    reason: format!("MP3-in-WAV nhưng không có chunk `data`: {direct_err:?}"),
                }),
            },
        }
    } else {
        StaticSoundData::from_cursor(Cursor::new(bytes)).map_err(|err| AudioError::Decode {
            path: label.to_string(),
            reason: format!("{err:?}"),
        })
    }?;

    let info = AudioInfo {
        sample_rate: sound.sample_rate,
        frames: sound.frames.len() as u64,
        duration: sound.duration(),
        source_channels: wav.map(|w| w.channels),
    };

    Ok(DecodedAudio { sound, info })
}

/// Đọc header WAV mà không giải mã (dùng cho thống kê/chẩn đoán).
#[must_use]
pub fn inspect_header(bytes: &[u8]) -> Option<probe::WavProbe> {
    probe::inspect_wav(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav_pcm16_mono(rate: u32, samples: &[i16]) -> Vec<u8> {
        let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&((36 + data.len()) as u32).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // PCM
        out.extend_from_slice(&1u16.to_le_bytes()); // mono
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&data);
        out
    }

    #[test]
    fn decodes_pcm16_mono() {
        let bytes = wav_pcm16_mono(22_050, &[0, 1000, -1000, 0]);
        let audio = decode_bytes(bytes, "test").expect("phải giải mã được");
        assert_eq!(audio.info.sample_rate, 22_050);
        assert_eq!(audio.info.frames, 4);
        assert_eq!(audio.info.source_channels, Some(1));
        // 4 frame @ 22050 Hz ≈ 181 µs
        assert!(audio.info.duration.as_micros() >= 150);
    }

    #[test]
    fn rejects_empty_payload() {
        let err = decode_bytes(Vec::new(), "empty.wav").unwrap_err();
        assert!(matches!(err, AudioError::EmptyAudio { .. }));
    }

    #[test]
    fn rejects_garbage() {
        let err = decode_bytes(vec![0u8; 64], "garbage.wav").unwrap_err();
        assert!(matches!(err, AudioError::Decode { .. }));
    }
}
