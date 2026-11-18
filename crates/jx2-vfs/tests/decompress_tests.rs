use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use jx2_vfs::{decompress_entry, decompress_frame, decompress_nrv2b, CompressionMethod, VfsError};

const FONT_PAK_PATH: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data\font.pak";
const RESOURCE_PAK_PATH: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data\resource.pak";

#[test]
fn test_decompress_font_pak_entries() {
    if !Path::new(FONT_PAK_PATH).exists() {
        eprintln!("Bỏ qua test thực tế vì không tìm thấy file font.pak");
        return;
    }

    let mut file = File::open(FONT_PAK_PATH).expect("Mở font.pak thất bại");

    // Entry 0: Hash=0xc4a456c, Offset=0x176a, uSize=27747, cSize=3793
    file.seek(SeekFrom::Start(0x176A)).unwrap();
    let mut chunk0 = vec![0u8; 3793];
    file.read_exact(&mut chunk0).unwrap();

    let dec0 = decompress_nrv2b(&chunk0, 27747).expect("Giải nén Entry 0 font.pak thất bại");
    assert_eq!(dec0.len(), 27747);
    assert_eq!(&dec0[0..4], b"ASF\0");

    // Entry 1: Offset=0x20, uSize=19483, cSize=2814
    file.seek(SeekFrom::Start(0x20)).unwrap();
    let mut chunk1 = vec![0u8; 2814];
    file.read_exact(&mut chunk1).unwrap();

    let dec1 = decompress_nrv2b(&chunk1, 19483).expect("Giải nén Entry 1 font.pak thất bại");
    assert_eq!(dec1.len(), 19483);

    // Entry 2: Offset=0xb1e, uSize=22905, cSize=3148
    file.seek(SeekFrom::Start(0x0B1E)).unwrap();
    let mut chunk2 = vec![0u8; 3148];
    file.read_exact(&mut chunk2).unwrap();

    let dec2 = decompress_nrv2b(&chunk2, 22905).expect("Giải nén Entry 2 font.pak thất bại");
    assert_eq!(dec2.len(), 22905);
}

#[test]
fn test_decompress_type_frame_real_pak() {
    if !Path::new(RESOURCE_PAK_PATH).exists() {
        eprintln!("Bỏ qua test thực tế vì không tìm thấy file resource.pak");
        return;
    }

    let mut file = File::open(RESOURCE_PAK_PATH).expect("Mở resource.pak thất bại");

    // Entry 2 trong resource.pak: Hash=0xfc809, Offset=0x337e6e0, uSize=255200, cSize=241475 (FLAG_TYPE_FRAME)
    file.seek(SeekFrom::Start(0x337E6E0)).unwrap();
    let mut chunk = vec![0u8; 241475];
    file.read_exact(&mut chunk).unwrap();

    let dec = decompress_frame(&chunk, 255200).expect("Giải nén TYPE_FRAME thất bại");
    assert_eq!(dec.len(), 255200);

    // Test qua decompress_entry
    let dec_entry = decompress_entry(&chunk, 255200, CompressionMethod::MultiFrame)
        .expect("decompress_entry MultiFrame thất bại");
    assert_eq!(dec_entry.len(), 255200);
}

#[test]
fn test_decompress_type_none() {
    let raw = b"Hello Kingsoft JX2 Virtual File System in Rust!";
    let dec = decompress_entry(raw, raw.len(), CompressionMethod::None)
        .expect("Giải nén TYPE_NONE thất bại");
    assert_eq!(dec, raw);
}

#[test]
fn test_decompress_empty_data() {
    let dec = decompress_nrv2b(&[], 0).expect("Giải nén dữ liệu rỗng thất bại");
    assert!(dec.is_empty());
}

#[test]
fn test_corrupted_data_returns_error_not_panic() {
    // Luồng dữ liệu ngẫu nhiên bị hỏng
    let junk = [0xFF, 0x00, 0xAA, 0x55, 0x12, 0x34];
    let res = decompress_nrv2b(&junk, 1000);
    assert!(res.is_err());
    match res.unwrap_err() {
        VfsError::CorruptedBitstream
        | VfsError::DecompressSizeMismatch { .. }
        | VfsError::InvalidMatchOffset { .. } => {}
        other => panic!("Kiểu lỗi không mong đợi: {:?}", other),
    }
}

#[test]
fn test_truncated_data_returns_error() {
    if !Path::new(FONT_PAK_PATH).exists() {
        return;
    }

    let mut file = File::open(FONT_PAK_PATH).unwrap();
    file.seek(SeekFrom::Start(0x176A)).unwrap();
    let mut truncated_chunk = vec![0u8; 100]; // Cắt cụt chỉ lấy 100 bytes thay vì 3793
    file.read_exact(&mut truncated_chunk).unwrap();

    let res = decompress_nrv2b(&truncated_chunk, 27747);
    assert!(res.is_err());
}

#[test]
fn test_compression_method_flags() {
    assert_eq!(
        CompressionMethod::from_flag(0x0000_0000),
        CompressionMethod::None
    );
    assert_eq!(
        CompressionMethod::from_flag(0x2000_0000),
        CompressionMethod::Nrv2b
    );
    assert_eq!(
        CompressionMethod::from_flag(0x1000_0000),
        CompressionMethod::MultiFrame
    );
    assert_eq!(
        CompressionMethod::from_flag(0x3000_0000),
        CompressionMethod::Unknown(0x3000_0000)
    );

    // Kèm theo kích thước nén
    assert_eq!(
        CompressionMethod::from_flag(0x2000_0EA1),
        CompressionMethod::Nrv2b
    );
    assert_eq!(
        CompressionMethod::from_flag(0x1003_AC5B),
        CompressionMethod::MultiFrame
    );
}
