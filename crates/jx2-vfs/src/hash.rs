//! Module tính mã băm đường dẫn tệp ảo (Virtual Path Hashing).
//!
//! Thuật toán trích xuất từ `g_FileNameHash` trong `Engine.dll` (VA `0x10002C20`)
//! và `Shiina.dll` của Kingsoft Swordsman II (Võ Lâm Truyền Kỳ 2).

/// Hằng số Modulo nguyên tố của thuật toán băm Kingsoft: `2147483659` (`0x8000000B`).
pub const HASH_MODULO: u32 = 0x8000_000B;

/// Khóa XOR cuối cùng để tạo mã băm 32-bit: `0x12345678`.
pub const HASH_XOR_KEY: u32 = 0x1234_5678;

/// Tính mã băm 32-bit từ một chuỗi byte (raw byte slice).
///
/// # Đặc tả kỹ thuật
/// 1. Tự động chuyển ký tự in hoa `'A'..'Z'` thành in thường `'a'..'z'`.
/// 2. Tự động chuyển ký tự gạch chéo xuôi `'/'` thành gạch chéo ngược `'\\'`.
/// 3. Ép kiểu byte sang signed char (`i8` -> `i32`) tương thích với lệnh x86 `movsx edx, dl`.
/// 4. Chỉ số vị trí bắt đầu từ 1 (`1-based index`): `idx = i + 1`.
/// 5. Công thức cuốn vòng:
///    - `val = (idx * sc + esi) & 0xFFFFFFFF`
///    - `rem = val % 0x8000000B`
///    - `esi = ((-rem * 16) - rem) & 0xFFFFFFFF` (tương đương `rem * -17`)
/// 6. Kết quả cuối: `esi ^ 0x12345678`.
///
/// # Hiệu năng
/// Hàm là hàm thuần túy (pure function), **Zero Allocation** (không cấp phát bộ nhớ heap),
/// tận dụng tối đa instruction pipeline của CPU và wrapping integer arithmetic.
#[inline]
pub fn hash_bytes(bytes: &[u8]) -> u32 {
    let mut esi: u32 = 0;

    for (i, &raw_byte) in bytes.iter().enumerate() {
        let mut b = raw_byte;
        if b.is_ascii_uppercase() {
            b = b.to_ascii_lowercase();
        } else if b == b'/' {
            b = b'\\';
        }

        // Ép kiểu signed char như assembly movsx edx, dl
        let sc = b as i8 as i32;
        let idx = (i as i32).wrapping_add(1);

        let product = idx.wrapping_mul(sc) as u32;
        let val = product.wrapping_add(esi);

        let rem = val % HASH_MODULO;
        let neg_rem = rem.wrapping_neg();
        esi = (neg_rem << 4).wrapping_sub(rem);
    }

    esi ^ HASH_XOR_KEY
}

/// Tính mã băm 32-bit của đường dẫn tệp dạng chuỗi `&str`.
///
/// Hàm này nhận trực tiếp chuỗi ký tự mà không cấp phát chuỗi mới.
#[inline]
pub fn hash_file_name(path: &str) -> u32 {
    hash_bytes(path.as_bytes())
}

/// Chuẩn hóa đường dẫn ảo theo chuẩn quy ước Kingsoft JX2.
///
/// - Đổi toàn bộ dấu gạch chéo xuôi `/` thành gạch chéo ngược `\`.
/// - Khử các dấu gạch chéo lặp liên tiếp `\\` thành `\`.
/// - Đảm bảo chuỗi luôn bắt đầu bằng dấu gạch chéo gốc `\`.
/// - Chuyển toàn bộ ký tự ASCII sang chữ thường.
///
/// # Ví dụ
/// ```
/// use jx2_vfs::normalize_virtual_path;
///
/// assert_eq!(normalize_virtual_path("settings/serverlist.ini"), "\\settings\\serverlist.ini");
/// assert_eq!(normalize_virtual_path("/UI/UI32//base.ini"), "\\ui\\ui32\\base.ini");
/// ```
pub fn normalize_virtual_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return String::from("\\");
    }

    let mut result = String::with_capacity(trimmed.len() + 1);
    if !trimmed.starts_with('/') && !trimmed.starts_with('\\') {
        result.push('\\');
    }

    let mut last_was_slash = false;
    for ch in trimmed.chars() {
        if ch == '/' || ch == '\\' {
            if !last_was_slash {
                result.push('\\');
                last_was_slash = true;
            }
        } else {
            result.push(ch.to_ascii_lowercase());
            last_was_slash = false;
        }
    }

    // Nếu đường dẫn dài hơn 1 và kết thúc bằng '\', bỏ dấu '\' thừa ở cuối
    if result.len() > 1 && result.ends_with('\\') {
        result.pop();
    }

    result
}

/// Tính mã băm của đường dẫn ảo sau khi đã tự động chuẩn hóa dấu gạch chéo gốc `\`.
///
/// Tiện ích này đảm bảo các chuỗi như `"settings/serverlist.ini"`, `"/settings/serverlist.ini"`,
/// và `"\\settings\\serverlist.ini"` đều cho ra cùng một mã hash `0x769629ac`.
pub fn hash_virtual_path(path: &str) -> u32 {
    let normalized = normalize_virtual_path(path);
    hash_file_name(&normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_string_hash() {
        assert_eq!(hash_file_name(""), HASH_XOR_KEY);
    }

    #[test]
    fn test_serverlist_hash() {
        assert_eq!(hash_file_name(r"\settings\serverlist.ini"), 0x7696_29AC);
        assert_eq!(hash_file_name("/settings/serverlist.ini"), 0x7696_29AC);
        assert_eq!(hash_file_name(r"\SETTINGS\SERVERLIST.INI"), 0x7696_29AC);
    }

    #[test]
    fn test_virtual_path_normalization() {
        assert_eq!(
            hash_virtual_path("settings/serverlist.ini"),
            0x7696_29AC
        );
        assert_eq!(
            hash_virtual_path(r"\settings\serverlist.ini"),
            0x7696_29AC
        );
    }
}
