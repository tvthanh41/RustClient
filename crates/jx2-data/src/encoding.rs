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

/// Chuyển đổi một ký tự Unicode sang byte TCVN3 (ABC / VNTIME) tương ứng.
/// Trả về `Some(byte)` nếu ký tự nằm trong bảng mã TCVN3 hoặc ASCII, `None` nếu không hỗ trợ.
#[inline]
pub fn char_to_tcvn3_byte(c: char) -> Option<u8> {
    if c.is_ascii() {
        return Some(c as u8);
    }
    match c {
        // Chữ Đ hoa và đ thường
        'Đ' => Some(0xA7),
        'đ' => Some(0xAE),

        // Nguyên âm A, Ă, Â thường
        'á' => Some(0xB8),
        'à' => Some(0xB5),
        'ả' => Some(0xB6),
        'ã' => Some(0xB7),
        'ạ' => Some(0xB9),

        'ă' => Some(0xA8),
        'ắ' => Some(0xBE),
        'ằ' => Some(0xBB),
        'ẳ' => Some(0xBC),
        'ẵ' => Some(0xBD),
        'ặ' => Some(0xC6),

        'â' => Some(0xA9),
        'ấ' => Some(0xCA),
        'ầ' => Some(0xC7),
        'ẩ' => Some(0xC8),
        'ẫ' => Some(0xC9),
        'ậ' => Some(0xCB),

        // Nguyên âm E, Ê thường
        'é' => Some(0xD0),
        'è' => Some(0xCC),
        'ẻ' => Some(0xCD),
        'ẽ' => Some(0xCE),
        'ẹ' => Some(0xCF),

        'ê' => Some(0xAA),
        'ế' => Some(0xD5),
        'ề' => Some(0xD1),
        'ể' => Some(0xD2),
        'ễ' => Some(0xD4),
        'ệ' => Some(0xD6),

        // Nguyên âm I thường
        'í' => Some(0xDD),
        'ì' => Some(0xD7),
        'ỉ' => Some(0xD8),
        'ĩ' => Some(0xDC),
        'ị' => Some(0xDE),

        // Nguyên âm O, Ô, Ơ thường
        'ó' => Some(0xE3),
        'ò' => Some(0xDF),
        'ỏ' => Some(0xE0),
        'õ' => Some(0xE1),
        'ọ' => Some(0xE2),

        'ô' => Some(0xAB),
        'ố' => Some(0xE8),
        'ồ' => Some(0xE5),
        'ổ' => Some(0xE6),
        'ỗ' => Some(0xE7),
        'ộ' => Some(0xE9),

        'ơ' => Some(0xAC),
        'ớ' => Some(0xED),
        'ờ' => Some(0xEA),
        'ở' => Some(0xEB),
        'ỡ' => Some(0xEC),
        'ợ' => Some(0xEE),

        // Nguyên âm U, Ư thường
        'ú' => Some(0xF5),
        'ù' => Some(0xEF),
        'ủ' => Some(0xF1),
        'ũ' => Some(0xF2),
        'ụ' => Some(0xF4),

        'ư' => Some(0xAD),
        'ứ' => Some(0xF8),
        'ừ' => Some(0xF6),
        'ử' => Some(0xF7),
        'ữ' => Some(0xF3),
        'ự' => Some(0xFA),

        // Nguyên âm Y thường
        'ý' => Some(0xFD),
        'ỳ' => Some(0xFB),
        'ỷ' => Some(0xFC),
        'ỹ' => Some(0xFE),

        // Ký tự mở rộng hoa TCVN3
        'À' => Some(0x80),
        'Ả' => Some(0x81),
        'Ã' => Some(0x82),
        'Á' => Some(0x83),
        'Ạ' => Some(0x84),
        'Ằ' => Some(0x85),
        'Ẳ' => Some(0x86),
        'Ẵ' => Some(0x87),
        'Ắ' => Some(0x88),
        'Ặ' => Some(0x89),
        'Ầ' => Some(0x8A),
        'Ẩ' => Some(0x8B),
        'Ẫ' => Some(0x8C),
        'Ấ' => Some(0x8D),
        'Ậ' => Some(0x8E),
        'È' => Some(0x8F),
        'Ẻ' => Some(0x90),
        'Ẽ' => Some(0x91),
        'É' => Some(0x92),
        'Ẹ' => Some(0x93),
        'Ề' => Some(0x94),
        'Ể' => Some(0x95),
        'Ễ' => Some(0x96),
        'Ế' => Some(0x97),
        'Ệ' => Some(0x98),
        'Ì' => Some(0x99),
        'Ỉ' => Some(0x9A),
        'Ĩ' => Some(0x9B),
        'Í' => Some(0x9C),
        'Ị' => Some(0x9D),
        'Ò' => Some(0x9E),
        'Ỏ' => Some(0x9F),
        'Õ' => Some(0xA0),

        _ => None,
    }
}

/// Chuyển đổi một chuỗi Unicode UTF-8 sang luồng byte TCVN3 (ABC).
/// Các ký tự không nằm trong bảng mã TCVN3 sẽ được thay thế bằng ký tự `?` (0x3F).
pub fn utf8_to_tcvn3(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for c in s.chars() {
        if let Some(b) = char_to_tcvn3_byte(c) {
            out.push(b);
        } else {
            out.push(b'?');
        }
    }
    out
}


