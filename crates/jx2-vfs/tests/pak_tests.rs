use std::path::Path;

use jx2_vfs::{
    hash_file_name, CompressionMethod, PakArchive, VfsError, MAGIC_EOPI, MAGIC_PACK,
    PAK_HEADER_SIZE,
};

const FONT_PAK_PATH: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data\font.pak";
const SETTINGS_PAK_PATH: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data\settings.pak";

#[test]
fn test_open_real_font_pak() {
    if !Path::new(FONT_PAK_PATH).exists() {
        eprintln!("Bỏ qua test vì không tìm thấy file: {FONT_PAK_PATH}");
        return;
    }

    let archive = PakArchive::open(FONT_PAK_PATH).expect("Mở font.pak thất bại");

    // 1. Kiểm tra Header
    assert_eq!(archive.header().magic, MAGIC_EOPI);
    assert_eq!(archive.header().file_count, 3);
    assert_eq!(archive.len(), 3);
    assert!(!archive.is_empty());

    // 2. Kiểm tra các bản ghi
    let entries = archive.entries();
    assert_eq!(entries[0].hash, 0x0C4A_456C);
    assert_eq!(entries[0].uncompressed_size, 27747);
    assert_eq!(entries[0].compressed_size, 3793);
    assert_eq!(entries[0].compression_method, CompressionMethod::Nrv2b);

    assert_eq!(entries[1].hash, 0x310F_02B4);
    assert_eq!(entries[1].uncompressed_size, 19483);
    assert_eq!(entries[1].compressed_size, 2814);

    assert_eq!(entries[2].hash, 0x32E8_E588);
    assert_eq!(entries[2].uncompressed_size, 22905);
    assert_eq!(entries[2].compressed_size, 3148);

    // 3. Đọc và giải nén tệp bằng mã hash
    let data = archive
        .read_file_by_hash(0x0C4A_456C)
        .expect("Đọc entry 0 thất bại");
    assert_eq!(data.len(), 27747);
    assert_eq!(&data[0..4], b"ASF\0");

    // 4. Tìm kiếm mã hash không tồn tại
    assert!(archive.find_entry(0xDEAD_BEEF).is_none());
    assert!(!archive.contains_hash(0xDEAD_BEEF));
}

#[test]
fn test_open_real_settings_pak_and_binary_search() {
    if !Path::new(SETTINGS_PAK_PATH).exists() {
        eprintln!("Bỏ qua test vì không tìm thấy file: {SETTINGS_PAK_PATH}");
        return;
    }

    let archive = PakArchive::open(SETTINGS_PAK_PATH).expect("Mở settings.pak thất bại");

    // 1. Kiểm tra số lượng entry
    assert_eq!(archive.header().magic, MAGIC_EOPI);
    assert_eq!(archive.header().file_count, 351);
    assert_eq!(archive.len(), 351);

    // 2. Kiểm tra tính sắp xếp tuyệt đối của Index Table
    let entries = archive.entries();
    for i in 1..entries.len() {
        assert!(
            entries[i - 1].hash < entries[i].hash,
            "Bảng chỉ mục không được sắp xếp tăng dần tại vị trí {i}: 0x{:08X} >= 0x{:08X}",
            entries[i - 1].hash,
            entries[i].hash
        );
    }

    // 3. Tra cứu tệp \settings\skill\skills.txt có mã băm 0x0DE8_E5E0
    let skills_hash = hash_file_name(r"\settings\skill\skills.txt");
    assert_eq!(skills_hash, 0x0DE8_E5E0);
    assert!(archive.contains_hash(skills_hash));

    let skill_entry = archive
        .find_entry(skills_hash)
        .expect("Không tìm thấy skills.txt trong settings.pak");
    assert_eq!(skill_entry.uncompressed_size, 420046);

    // 4. Đọc nội dung skills.txt
    let skills_data = archive
        .read_file(r"\settings\skill\skills.txt")
        .expect("Đọc skills.txt thất bại");
    assert_eq!(skills_data.len(), 420046);
}

#[test]
fn test_synthetic_pak_with_pack_magic() {
    // Tạo gói PAK giả lập dùng chữ ký gốc MAGIC_PACK
    let file_data = b"Hello, Kingsoft PACK Magic!";
    let u_size = file_data.len() as u32;
    let c_size = u_size; // không nén: cờ 0x0
    let hash = 0x1122_3344u32;

    let data_offset = PAK_HEADER_SIZE as u32; // 32
    let index_offset = data_offset + u_size; // 32 + 27 = 59

    let mut buf = Vec::new();
    // Header 32 bytes
    buf.extend_from_slice(&MAGIC_PACK.to_le_bytes()); // magic "PACK"
    buf.extend_from_slice(&1u32.to_le_bytes()); // count = 1
    buf.extend_from_slice(&index_offset.to_le_bytes()); // index_offset
    buf.extend_from_slice(&data_offset.to_le_bytes()); // data_offset
    buf.extend_from_slice(&0u32.to_le_bytes()); // crc32
    buf.extend_from_slice(&[0u8; 12]); // reserved

    // Data block
    buf.extend_from_slice(file_data);

    // Index Table 16 bytes
    buf.extend_from_slice(&hash.to_le_bytes());
    buf.extend_from_slice(&data_offset.to_le_bytes());
    buf.extend_from_slice(&u_size.to_le_bytes());
    buf.extend_from_slice(&c_size.to_le_bytes()); // cờ 0x0

    let archive = PakArchive::from_bytes(buf).expect("Parse synthetic PAK thất bại");
    assert_eq!(archive.header().magic, MAGIC_PACK);
    assert_eq!(archive.len(), 1);

    let read_back = archive
        .read_file_by_hash(hash)
        .expect("Đọc dữ liệu thất bại");
    assert_eq!(read_back, file_data);
}

#[test]
fn test_header_too_small_returns_error() {
    let small_data = vec![0u8; 20];
    let res = PakArchive::from_bytes(small_data);
    assert!(res.is_err());
    match res.unwrap_err() {
        VfsError::HeaderTooSmall(len) => assert_eq!(len, 20),
        other => panic!("Lỗi không mong đợi: {:?}", other),
    }
}

#[test]
fn test_unsupported_magic_returns_error() {
    let mut data = vec![0u8; 64];
    data[0..4].copy_from_slice(&0xDEAD_BEEFu32.to_le_bytes());
    let res = PakArchive::from_bytes(data);
    assert!(res.is_err());
    match res.unwrap_err() {
        VfsError::UnsupportedMagic(m) => assert_eq!(m, 0xDEAD_BEEF),
        other => panic!("Lỗi không mong đợi: {:?}", other),
    }
}

#[test]
fn test_index_out_of_bounds_returns_error() {
    let mut data = vec![0u8; 40];
    data[0..4].copy_from_slice(&MAGIC_PACK.to_le_bytes());
    data[4..8].copy_from_slice(&10u32.to_le_bytes()); // count = 10 -> cần 160 bytes
    data[8..12].copy_from_slice(&32u32.to_le_bytes()); // index_offset = 32
    data[12..16].copy_from_slice(&32u32.to_le_bytes());

    let res = PakArchive::from_bytes(data);
    assert!(res.is_err());
    match res.unwrap_err() {
        VfsError::IndexOutOfBounds { .. } => {}
        other => panic!("Lỗi không mong đợi: {:?}", other),
    }
}
