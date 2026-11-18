//! Test giải mã WAV/MP3 từ bộ nhớ (Task-09-01, AC-4).

use jx2_audio::decode::{decode_bytes, probe};
use jx2_audio::AudioError;

/// Dựng WAV PCM với danh sách mẫu thô đã đóng gói sẵn.
fn build_wav(
    format_tag: u16,
    channels: u16,
    sample_rate: u32,
    bits_per_sample: u16,
    data: &[u8],
) -> Vec<u8> {
    let block_align = channels * bits_per_sample / 8;
    let byte_rate = sample_rate * u32::from(block_align);
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((36 + data.len()) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&format_tag.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    out
}

/// WAV 8-bit mono: mẫu không dấu (unsigned), 128 = im lặng.
fn wav_8bit_mono(rate: u32, frames: usize) -> Vec<u8> {
    let data: Vec<u8> = (0..frames)
        .map(|i| 128u8.wrapping_add((i % 32) as u8))
        .collect();
    build_wav(1, 1, rate, 8, &data)
}

/// WAV 16-bit stereo.
fn wav_16bit_stereo(rate: u32, frames: usize) -> Vec<u8> {
    let mut data = Vec::with_capacity(frames * 4);
    for i in 0..frames {
        let v = ((i % 100) as i16) * 100;
        data.extend_from_slice(&v.to_le_bytes());
        data.extend_from_slice(&(-v).to_le_bytes());
    }
    build_wav(1, 2, rate, 16, &data)
}

#[test]
fn decodes_8bit_mono() {
    let bytes = wav_8bit_mono(8_000, 400);
    let audio = decode_bytes(bytes, "8bit.wav").expect("phải giải mã được WAV 8-bit");
    assert_eq!(audio.info.sample_rate, 8_000);
    assert_eq!(audio.info.frames, 400);
    assert_eq!(audio.info.source_channels, Some(1));
}

#[test]
fn decodes_16bit_stereo() {
    let bytes = wav_16bit_stereo(44_100, 220);
    let audio = decode_bytes(bytes, "16bit.wav").expect("phải giải mã được WAV 16-bit stereo");
    assert_eq!(audio.info.sample_rate, 44_100);
    assert_eq!(audio.info.frames, 220);
    assert_eq!(audio.info.source_channels, Some(2));
    assert!(audio.info.duration.as_millis() >= 4);
}

#[test]
fn rejects_wav_without_data_chunk() {
    let mut bytes = build_wav(1, 1, 22_050, 16, &[0u8; 16]);
    // Cắt bỏ chunk `data` (8 byte header + 16 byte body).
    bytes.truncate(bytes.len() - 24);
    // Vá lại kích thước RIFF cho khớp phần còn lại.
    let len = (bytes.len() - 8) as u32;
    bytes[4..8].copy_from_slice(&len.to_le_bytes());
    let err = decode_bytes(bytes, "nodata.wav").unwrap_err();
    assert!(
        matches!(err, AudioError::Decode { .. }),
        "kỳ vọng lỗi Decode, nhận được {err:?}"
    );
}

#[test]
fn rejects_empty_file() {
    let err = decode_bytes(Vec::new(), "empty.wav").unwrap_err();
    assert!(matches!(err, AudioError::EmptyAudio { .. }));
}

#[test]
fn skips_unknown_chunks() {
    // Chèn chunk `LIST` ngay sau `WAVE` rồi mới tới `fmt `/`data`.
    let inner = wav_16bit_stereo(22_050, 40);
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&inner[0..12]); // RIFF....WAVE
    bytes.extend_from_slice(b"LIST");
    bytes.extend_from_slice(&6u32.to_le_bytes());
    bytes.extend_from_slice(b"INFOxx");
    bytes.extend_from_slice(&inner[12..]);
    let total = (bytes.len() - 8) as u32;
    bytes[4..8].copy_from_slice(&total.to_le_bytes());

    let audio = decode_bytes(bytes, "list.wav").expect("phải bỏ qua chunk lạ");
    assert_eq!(audio.info.sample_rate, 22_050);
    assert_eq!(audio.info.frames, 40);
}

#[test]
fn probe_classifies_fixtures() {
    let p = probe::inspect_wav(&wav_8bit_mono(11_025, 10)).expect("header 8-bit");
    assert!(p.is_pcm_8_or_16());
    assert_eq!(p.bits_per_sample, 8);
    assert!(!p.is_unusual());

    let p = probe::inspect_wav(&wav_16bit_stereo(22_050, 10)).expect("header 16-bit");
    assert_eq!(p.channels, 2);
    assert_eq!(p.block_align, 4);

    let mp3_in_wav = build_wav(0x0055, 2, 22_050, 0, &[0u8; 8]);
    let p = probe::inspect_wav(&mp3_in_wav).expect("header mp3-in-wav");
    assert!(p.is_unusual(), "tag 0x55 phải bị đánh dấu là định dạng lạ");

    assert!(probe::inspect_wav(b"").is_none());
    assert!(probe::inspect_wav(&[0xFF, 0xFB, 0x90, 0x00]).is_none());
    assert!(probe::looks_like_mp3(&[0xFF, 0xFB, 0x90, 0x00]));
    assert!(probe::looks_like_mp3(b"ID3\x03\x00\x00"));
}
