//! Probe tạm: byte gốc của dòng `$Text=Tên...` trong entry `0x76CBE8C8`.

mod common;

use common::open_ui_pak;

#[test]
fn probe_raw_bytes() {
    let Some(pak) = open_ui_pak() else { return };
    let entry = pak
        .entries()
        .iter()
        .find(|entry| entry.hash == 0x76CB_E8C8)
        .expect("entry");
    let bytes = pak.read_entry(entry).expect("read");
    println!("entry 0x{:08X}: {} bytes", entry.hash, bytes.len());

    // Tìm mọi vị trí có 'T' + byte >= 0x80 (đầu chuỗi "Tên").
    let mut hits = 0;
    for index in 0..bytes.len().saturating_sub(8) {
        if bytes[index] == b'T' && bytes[index + 1] >= 0x80 {
            let window = &bytes[index..(index + 14).min(bytes.len())];
            let hex: Vec<String> = window.iter().map(|b| format!("{b:02X}")).collect();
            println!("@{index}: {}", hex.join(" "));
            // Thử 3 cách giải mã.
            println!("   utf8: {:?}", std::str::from_utf8(window));
            hits += 1;
            if hits >= 6 {
                break;
            }
        }
    }
    println!("số vị trí: {hits}");

    // In thử decode_mixed theo dòng cho đúng dòng chứa "Tên".
    let text = jx2_text::decode_mixed(&bytes, jx2_text::MixedPolicy::LineLevel);
    for line in text.text.lines() {
        if line.contains("T\u{7332}") || line.contains("Tên") || line.starts_with("$Text=T") {
            println!(
                "decoded line: {:?}",
                line.chars().take(60).collect::<String>()
            );
        }
    }
}
