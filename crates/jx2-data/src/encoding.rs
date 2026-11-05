/// Chuyển đổi một byte trong bảng mã TCVN3 (ABC / VNTIME) sang ký tự Unicode tương ứng
#[inline]
pub fn tcvn3_byte_to_char(b: u8) -> char {
    match b {
        // Ký tự ASCII thông thường (0x00 .. 0x7F)
        0x00..=0x7F => b as char,

        // Chữ Đ hoa và đ thường
        0xA7 => 'Đ',
        0xAE => 'đ',

        // Nguyên âm A, Ă, Â
        0xB8 => 'á',
        0xB5 => 'à',
        0xB6 => 'ả',
        0xB7 => 'ã',
        0xB9 => 'ạ',

        0xA8 => 'ă',
        0xBE => 'ắ',
        0xBB => 'ằ',
        0xBC => 'ẳ',
        0xBD => 'ẵ',
        0xC6 => 'ặ',

        0xA9 => 'â',
        0xCA => 'ấ',
        0xC7 => 'ầ',
        0xC8 => 'ẩ',
        0xC9 => 'ẫ',
        0xCB => 'ậ',

        // Nguyên âm E, Ê
        0xD0 => 'é',
        0xCC => 'è',
        0xCD => 'ẻ',
        0xCE => 'ẽ',
        0xCF => 'ẹ',

        0xAA => 'ê',
        0xD5 => 'ế',
        0xD1 => 'ề',
        0xD2 => 'ể',
        0xD3 => 'ể',
        0xD4 => 'ễ',
        0xD6 => 'ệ',

        // Nguyên âm I
        0xDD => 'í',
        0xD7 => 'ì',
        0xD8 => 'ỉ',
        0xDC => 'ĩ',
        0xDE => 'ị',

        // Nguyên âm O, Ô, Ơ
        0xE3 => 'ó',
        0xDF => 'ò',
        0xE0 => 'ỏ',
        0xE1 => 'õ',
        0xE2 => 'ọ',
        0xE4 => 'ọ',

        0xAB => 'ô',
        0xE8 => 'ố',
        0xE5 => 'ồ',
        0xE6 => 'ổ',
        0xE7 => 'ỗ',
        0xE9 => 'ộ',

        0xAC => 'ơ',
        0xED => 'ớ',
        0xEA => 'ờ',
        0xEB => 'ở',
        0xEC => 'ỡ',
        0xEE => 'ợ',

        // Nguyên âm U, Ư
        0xF5 => 'ú',
        0xEF => 'ù',
        0xF1 => 'ủ',
        0xF2 => 'ũ',
        0xF4 => 'ụ',

        0xAD => 'ư',
        0xF8 => 'ứ',
        0xF6 => 'ừ',
        0xF7 => 'ử',
        0xF3 => 'ữ',
        0xFA => 'ự',

        // Nguyên âm Y
        0xFD => 'ý',
        0xFB => 'ỳ',
        0xFC => 'ỷ',
        0xFE => 'ỹ',

        // Các ký tự mở rộng hoa TCVN3
        0x80 => 'À',
        0x81 => 'Ả',
        0x82 => 'Ã',
        0x83 => 'Á',
        0x84 => 'Ạ',
        0x85 => 'Ằ',
        0x86 => 'Ẳ',
        0x87 => 'Ẵ',
        0x88 => 'Ắ',
        0x89 => 'Ặ',
        0x8A => 'Ầ',
        0x8B => 'Ẩ',
        0x8C => 'Ẫ',
        0x8D => 'Ấ',
        0x8E => 'Ậ',
        0x8F => 'È',
        0x90 => 'Ẻ',
        0x91 => 'Ẽ',
        0x92 => 'É',
        0x93 => 'Ẹ',
        0x94 => 'Ề',
        0x95 => 'Ể',
        0x96 => 'Ễ',
        0x97 => 'Ế',
        0x98 => 'Ệ',
        0x99 => 'Ì',
        0x9A => 'Ỉ',
        0x9B => 'Ĩ',
        0x9C => 'Í',
        0x9D => 'Ị',
        0x9E => 'Ò',
        0x9F => 'Ỏ',
        0xA0 => 'Õ',

        // Ký tự khác không nằm trong bảng chuẩn, fallback sang char
        _ => b as char,
    }
}

/// Giải mã toàn bộ luồng byte TCVN3 sang chuỗi chuẩn UTF-8
pub fn tcvn3_to_utf8(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(tcvn3_byte_to_char(b));
    }
    out
}

/// Tự động nhận diện và chuyển đổi bảng mã của dữ liệu văn bản:
/// 1. Kiểm tra UTF-8 BOM (`[0xEF, 0xBB, 0xBF]`)
/// 2. Kiểm tra chuỗi UTF-8 hợp lệ
/// 3. Nếu chứa ký tự byte mở rộng (> 0x7F) không hợp lệ UTF-8, chuyển đổi từ TCVN3 sang UTF-8
pub fn decode_text(bytes: &[u8]) -> String {
    // 1. Kiểm tra UTF-8 BOM
    let data = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        &bytes[3..]
    } else {
        bytes
    };

    // 2. Thử giải mã UTF-8
    if let Ok(utf8_str) = std::str::from_utf8(data) {
        return utf8_str.to_string();
    }

    // 3. Fallback sang TCVN3
    tcvn3_to_utf8(data)
}

