//! Kiểm thử bộ giải mã font bitmap `ASF` (Task-08-04).
//!
//! Art kỳ vọng được sinh **độc lập** bằng script Python nghiên cứu (không dùng code
//! Rust trong `src/`) nên phép so khớp thực sự phát hiện hồi quy RLE.

use std::collections::BTreeSet;
use std::path::PathBuf;

use jx2_text::{AsfAlphaMode, AsfFont, FontSet, MissingGlyphPolicy, TextError};

// ---------------------------------------------------------------------------
// Art kỳ vọng (nguồn: script nghiên cứu Python, font 16×16)
// ---------------------------------------------------------------------------

type Art = [&'static str; 16];

#[rustfmt::skip]
const ART_A: Art = [
    "                ", "                ", "   %%%          ", "   %@%          ",
    "  %%@%%         ", "  %@%@%         ", "  %@%@%         ", " %%@%@%%        ",
    " %@%%%@%        ", " %@@@@@%        ", "%%@%%%@%%       ", "%@%% %%@%       ",
    "%@%% %%@%%      ", "@@@% %@@@%      ", "%%%% %%%%%      ", "                ",
];

#[rustfmt::skip]
const ART_B: Art = [
    "                ", "                ", "%%%%%%%         ", "@@@@@@%%        ",
    "%@%%%%@%        ", "%@%  %@%        ", "%@%%%%@%        ", "%@@@@@%%        ",
    "%@%%%%@%%       ", "%@%  %%@%       ", "%@%   %@%       ", "%@%   %@%       ",
    "%@%%%%%@%       ", "@@@@@@@%%       ", "%%%%%%%%        ", "                ",
];

#[rustfmt::skip]
const ART_LOWER_A: Art = [
    "                ", "                ", "                ", "                ",
    "                ", "                ", " %%%%%%         ", "%%@@@@%%        ",
    "%@%%%%@%        ", "%%%@@@@%        ", "%%@%%%@%        ", "%@%% %@%        ",
    "%@%%%%@%%       ", "%%@@@@@@%       ", " %%%%%%%%       ", "                ",
];

#[rustfmt::skip]
const ART_LOWER_G: Art = [
    "                ", "                ", "                ", "                ",
    "                ", " %%%%%%%        ", "%%@@@@@%        ", "%@%%%@%%        ",
    "%@%%%@%         ", "%%@@@%%         ", "%@%%%%%         ", "%%@@@@%%        ",
    "%@%%%%@%        ", "%@%%%%@%        ", "%%@@@@%%        ", " %%%%%%         ",
];

#[rustfmt::skip]
const ART_QUESTION: Art = [
    "                ", "  %%%%%         ", " %%@@@%%        ", "%%@%%%@%%       ",
    "%@%% %%@%       ", "%@@%  %@%       ", "%%%% %%@%       ", "   %%%@%%       ",
    "   %@@%%        ", "   %@%%         ", "   %@%          ", "  %%%%          ",
    "  %@@%          ", "  %@@%          ", "  %%%%          ", "                ",
];

/// Ánh xạ `(alpha, border)` → ký tự art (`(255, 0) => '@'`, `(0, 255) => '%'`, `(0, 0) => ' '`).
fn art_of(font: &AsfFont, code: u16) -> Option<Vec<String>> {
    let bitmap = font.glyph(code).expect("giải mã glyph")?;
    let width = bitmap.width as usize;
    let mut lines = Vec::with_capacity(bitmap.height as usize);
    for (alpha_row, border_row) in bitmap
        .alpha
        .chunks_exact(width)
        .zip(bitmap.border.chunks_exact(width))
    {
        let line: String = alpha_row
            .iter()
            .zip(border_row.iter())
            .map(|(&a, &b)| match (a, b) {
                (255, 0) => '@',
                (0, 255) => '%',
                (0, 0) => ' ',
                _ => '!',
            })
            .collect();
        lines.push(line);
    }
    Some(lines)
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn client_data_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("JX2_CLIENT_DIR") {
        let dir = PathBuf::from(dir);
        if dir.exists() {
            return Some(dir);
        }
    }
    let default = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data");
    default.exists().then_some(default)
}

fn load_fonts() -> Option<FontSet> {
    let dir = client_data_dir()?;
    FontSet::load_from_dir(&dir, AsfAlphaMode::Exact).ok()
}

fn font16(set: &FontSet) -> &AsfFont {
    set.by_height(16).expect("có font 16")
}

// ---------------------------------------------------------------------------
// Header & tính toàn vẹn
// ---------------------------------------------------------------------------

#[test]
fn ac1_font_set_headers_and_sizes() {
    let Some(set) = load_fonts() else { return };

    assert_eq!(set.len(), 3, "font.pak phải có đúng 3 font");
    let heights: Vec<u16> = set.fonts().iter().map(|f| f.header().cell_height).collect();
    assert_eq!(heights, vec![12, 14, 16], "sắp xếp theo cell_height");

    for font in set.fonts() {
        let header = font.header();
        assert_eq!(header.glyph_count, 512);
        assert_eq!(header.cell_width, header.cell_height);
        assert_eq!(
            font.raw_len(),
            16 + header.glyph_count as usize * 4 + header.data_size as usize,
            "công thức kích thước của loader gốc"
        );
        // 2064 = 16 + 512*4
        assert_eq!(font.raw_len() - header.data_size as usize, 2064);
        assert_eq!(font.line_height(), header.cell_height);
    }
}

#[test]
fn ac2_all_glyphs_decode_to_full_cell() {
    let Some(set) = load_fonts() else { return };

    for font in set.fonts() {
        let width = font.header().cell_width as usize;
        let height = font.header().cell_height as usize;
        let mut decoded = 0usize;
        let mut blank = 0usize;

        for code in 0u16..512 {
            if font.is_blank(code) {
                blank += 1;
                assert!(font.glyph(code).expect("blank không lỗi").is_none());
                continue;
            }
            let bitmap = font
                .glyph(code)
                .unwrap_or_else(|e| panic!("glyph 0x{code:02X} lỗi: {e}"))
                .expect("có bitmap");
            assert_eq!(bitmap.width as usize, width);
            assert_eq!(bitmap.height as usize, height);
            assert_eq!(bitmap.alpha.len(), width * height, "glyph 0x{code:02X}");
            assert_eq!(bitmap.border.len(), width * height, "glyph 0x{code:02X}");
            assert!(
                bitmap
                    .alpha
                    .iter()
                    .zip(bitmap.border.iter())
                    .all(|(&a, &b)| (a == 0 || a == 255) && (b == 0 || b == 255) && (a & b) == 0),
                "glyph 0x{code:02X}: alpha and border must be disjoint 0|255"
            );
            decoded += 1;
        }

        // Hai trang 256 glyph; mỗi trang có 193 glyph có dữ liệu và 63 blank.
        assert_eq!(
            decoded, 386,
            "font {}x{}: 193 glyph/trang × 2 trang",
            width, height
        );
        assert_eq!(blank, 512 - 386);
    }
}

#[test]
fn ac3_golden_ascii_art_matches_research_renderer() {
    let Some(set) = load_fonts() else { return };
    let font = font16(&set);

    for (code, expected) in [
        (0x41u16, &ART_A),
        (0x42, &ART_B),
        (0x61, &ART_LOWER_A),
        (0x67, &ART_LOWER_G),
        (0x3F, &ART_QUESTION),
    ] {
        let actual = art_of(font, code).expect("glyph có dữ liệu");
        assert_eq!(actual.len(), 16);
        for (row, (got, want)) in actual.iter().zip(expected.iter()).enumerate() {
            assert_eq!(got, want, "glyph 0x{code:02X} dòng {row}");
        }
    }
}

#[test]
fn ac4_vietnamese_glyphs_present() {
    let Some(set) = load_fonts() else { return };

    for font in set.fonts() {
        for code in [
            0xA1u16, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xA9, 0xAB, 0xAC, 0xAD, 0xAE, 0xD6,
            0xE2,
        ] {
            assert!(!font.is_blank(code), "glyph 0x{code:02X} phải tồn tại");
            assert!(
                font.ink_width(code) > 0,
                "glyph 0x{code:02X} phải có mực (font {}x{})",
                font.header().cell_width,
                font.header().cell_height
            );
        }
    }
}

#[test]
fn ac5_blank_codes_are_exact() {
    let Some(set) = load_fonts() else { return };

    let expected: BTreeSet<u16> = {
        let mut set = BTreeSet::new();
        for code in 0u16..=0x20 {
            set.insert(code);
        }
        set.insert(0x7F);
        for code in [
            0x80u16, 0x81, 0x82, 0x83, 0x84, 0x87, 0x8C, 0x8D, 0x8E, 0x8F, 0x90, 0x98, 0x99, 0x9E,
            0x9F, 0xA0, 0xAF, 0xB1, 0xB2, 0xB3, 0xB4, 0xBA, 0xBF, 0xC5, 0xCD, 0xD9, 0xE0, 0xF0,
            0xFF,
        ] {
            set.insert(code);
        }
        set
    };

    for font in set.fonts() {
        let actual: BTreeSet<u16> = (0u16..=0xFF).filter(|&c| font.is_blank(c)).collect();
        assert_eq!(
            actual,
            expected,
            "tập blank của font {}x{}",
            font.header().cell_width,
            font.header().cell_height
        );
    }
}

// ---------------------------------------------------------------------------
// Alpha mode, chính sách thiếu glyph, chọn font
// ---------------------------------------------------------------------------

#[test]
fn binarize_alpha_mode() {
    let Some(dir) = client_data_dir() else { return };
    let Some(exact) = FontSet::load_from_dir(&dir, AsfAlphaMode::Exact).ok() else {
        return;
    };
    let Some(binarized) = FontSet::load_from_dir(&dir, AsfAlphaMode::Binarize).ok() else {
        return;
    };

    let exact_bitmap = font16(&exact).glyph(0x41).unwrap().unwrap();
    assert!(exact_bitmap.alpha.iter().all(|&a| a == 0 || a == 255));
    assert!(exact_bitmap.border.iter().all(|&b| b == 0 || b == 255));
    assert!(exact_bitmap
        .alpha
        .iter()
        .zip(exact_bitmap.border.iter())
        .all(|(&a, &b)| (a & b) == 0));

    let binary_bitmap = font16(&binarized).glyph(0x41).unwrap().unwrap();
    assert!(binary_bitmap.alpha.iter().all(|&a| a == 0 || a == 255));
    assert!(binary_bitmap.border.iter().all(|&b| b == 0 || b == 255));
    assert_eq!(exact_bitmap.alpha, binary_bitmap.alpha);
    assert_eq!(exact_bitmap.border, binary_bitmap.border);
}

#[test]
fn missing_glyph_policies() {
    let Some(set) = load_fonts() else { return };
    let font = font16(&set);

    // Á (0x83) là blank trong font
    assert!(font.is_blank(0x83));
    assert_eq!(MissingGlyphPolicy::Blank.resolve(font, 0x83).unwrap(), None);

    // BaseLetter: Á → A
    let substituted = MissingGlyphPolicy::BaseLetter
        .resolve(font, 0x83)
        .unwrap()
        .expect("phải có glyph A");
    let base_a = font.glyph(0x41).unwrap().unwrap();
    assert_eq!(substituted.alpha, base_a.alpha);

    // Ố (0xFF) → O
    let substituted = MissingGlyphPolicy::BaseLetter
        .resolve(font, 0xFF)
        .unwrap()
        .expect("phải có glyph O");
    assert_eq!(substituted.alpha, font.glyph(0x4F).unwrap().unwrap().alpha);

    // Dấu tổ hợp (0xB1) không có gốc → None
    assert_eq!(
        MissingGlyphPolicy::BaseLetter.resolve(font, 0xB1).unwrap(),
        None
    );

    // Substitute('?')
    let substituted = MissingGlyphPolicy::Substitute('?')
        .resolve(font, 0x83)
        .unwrap()
        .expect("phải có glyph ?");
    assert_eq!(substituted.alpha, font.glyph(0x3F).unwrap().unwrap().alpha);

    // Ký tự có glyph thật → trả chính nó
    let normal = MissingGlyphPolicy::BaseLetter
        .resolve(font, 0xA9)
        .unwrap()
        .expect("â tồn tại");
    assert_eq!(normal.alpha, font.glyph(0xA9).unwrap().unwrap().alpha);
}

#[test]
fn font_selection_by_requested_size() {
    let Some(set) = load_fonts() else { return };

    for (requested, expected) in [
        (12u16, 12u16),
        (13, 12),
        (14, 14),
        (15, 14),
        (16, 16),
        (8, 12),
        (32, 16),
    ] {
        let font = set.select(requested).expect("có font");
        assert_eq!(
            font.header().cell_height,
            expected,
            "yêu cầu {requested}px phải chọn font {expected}px"
        );
    }
    assert!(set.by_height(13).is_none());
}

// ---------------------------------------------------------------------------
// Dữ liệu hỏng
// ---------------------------------------------------------------------------

fn build_asf(offsets: &[u32], data_size: u32, cell: u16) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"ASF\0");
    bytes.extend_from_slice(&data_size.to_le_bytes());
    bytes.extend_from_slice(&(offsets.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&cell.to_le_bytes());
    bytes.extend_from_slice(&cell.to_le_bytes());
    for offset in offsets {
        bytes.extend_from_slice(&offset.to_le_bytes());
    }
    bytes.resize(bytes.len() + data_size as usize, 0x10);
    bytes
}

#[test]
fn invalid_asf_data_is_rejected() {
    // Magic sai
    let mut bad = build_asf(&[0, 0], 8, 16);
    bad[0] = b'X';
    assert!(matches!(
        AsfFont::parse(&bad, AsfAlphaMode::Exact),
        Err(TextError::InvalidAsf {
            reason: "bad-magic"
        })
    ));

    // Quá ngắn
    assert!(matches!(
        AsfFont::parse(&[0u8; 8], AsfAlphaMode::Exact),
        Err(TextError::InvalidAsf {
            reason: "header-too-short"
        })
    ));

    // Ô ký tự 0
    assert!(matches!(
        AsfFont::parse(&build_asf(&[0, 0], 8, 0), AsfAlphaMode::Exact),
        Err(TextError::InvalidAsf {
            reason: "zero-cell-size"
        })
    ));

    // Kích thước sai (thừa 1 byte)
    let mut bad = build_asf(&[0, 0], 8, 16);
    bad.push(0);
    assert!(matches!(
        AsfFont::parse(&bad, AsfAlphaMode::Exact),
        Err(TextError::InvalidAsf {
            reason: "size-mismatch"
        })
    ));

    // Offset vượt vùng dữ liệu
    assert!(matches!(
        AsfFont::parse(&build_asf(&[0, 9], 8, 16), AsfAlphaMode::Exact),
        Err(TextError::InvalidAsf {
            reason: "offset-out-of-range"
        })
    ));

    // Offset không tăng dần
    assert!(matches!(
        AsfFont::parse(&build_asf(&[4, 2], 8, 16), AsfAlphaMode::Exact),
        Err(TextError::InvalidAsf {
            reason: "offsets-not-ascending"
        })
    ));

    // glyph_count = 0
    let mut bytes = build_asf(&[], 0, 16);
    bytes[8..12].copy_from_slice(&0u32.to_le_bytes());
    assert!(matches!(
        AsfFont::parse(&bytes, AsfAlphaMode::Exact),
        Err(TextError::InvalidAsf {
            reason: "zero-glyphs"
        })
    ));
}

#[test]
fn corrupted_rle_is_reported() {
    // Font 2×2 (cần 4 pixel/glyph), 1 glyph bắt đầu tại offset 1; byte dữ liệu là
    // `0x8F` = run 15 pixel → vượt khung.
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"ASF\0");
    bytes.extend_from_slice(&2u32.to_le_bytes()); // data_size
    bytes.extend_from_slice(&1u32.to_le_bytes()); // glyph_count
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&1u32.to_le_bytes()); // offset[0] = 1
    bytes.push(0x10); // pad ở offset 0
    bytes.push(0x8F); // glyph 0: class 4, len 15 (> 4 pixels)

    let font = AsfFont::parse(&bytes, AsfAlphaMode::Exact).expect("header hợp lệ");
    assert!(!font.is_blank(0));
    assert!(matches!(
        font.glyph(0),
        Err(TextError::CorruptedGlyph { code: 0 })
    ));
}

fn build_single_glyph_asf(cell_w: u16, cell_h: u16, run_data: &[u8]) -> AsfFont {
    let data_size = (1 + run_data.len()) as u32;
    let mut bytes = Vec::with_capacity(16 + 4 + data_size as usize);
    bytes.extend_from_slice(b"ASF\0");
    bytes.extend_from_slice(&data_size.to_le_bytes());
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&cell_w.to_le_bytes());
    bytes.extend_from_slice(&cell_h.to_le_bytes());
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.push(0x00); // offset 0 sentinel pad
    bytes.extend_from_slice(run_data);
    AsfFont::parse(&bytes, AsfAlphaMode::Exact).expect("valid synthetic ASF")
}

#[test]
fn rle_3_plus_5_bit_class_and_length_boundaries() {
    // class == 0: len = 1..=31 advances the cursor by exactly `len` transparent pixels.
    for len in 1u8..=31 {
        let font = build_single_glyph_asf(u16::from(len) + 1, 1, &[len, 0xE1]);
        let bmp = font.glyph(0).unwrap().unwrap();
        let n = len as usize;
        assert!(
            bmp.alpha[..n].iter().all(|&a| a == 0),
            "len {len}: prefix must be transparent"
        );
        assert_eq!(
            bmp.alpha[n], 255,
            "len {len}: trailing 0xE1 must land at index {n}"
        );
        assert_eq!(
            bmp.border,
            vec![0u8; n + 1],
            "len {len}: border must stay 0"
        );
    }

    // class in 1..=6: emits border = 255, alpha = 0 for len pixels.
    for class in 1u8..=6 {
        let byte = (class << 5) | 3;
        let font = build_single_glyph_asf(4, 1, &[byte, 0x01]);
        let bmp = font.glyph(0).unwrap().unwrap();
        assert_eq!(bmp.alpha, vec![0, 0, 0, 0], "class {class}");
        assert_eq!(bmp.border, vec![255, 255, 255, 0], "class {class}");
    }

    // class == 7: emits alpha = 255, border = 0 for len pixels (including max len = 31).
    let font = build_single_glyph_asf(31, 1, &[(7 << 5) | 31]);
    let bmp = font.glyph(0).unwrap().unwrap();
    assert_eq!(bmp.alpha, vec![255u8; 31]);
    assert_eq!(bmp.border, vec![0u8; 31]);

    // len == 0 in any class is rejected as CorruptedGlyph.
    for class in 0u8..=7 {
        let font = build_single_glyph_asf(4, 1, &[class << 5]);
        assert!(
            matches!(font.glyph(0), Err(TextError::CorruptedGlyph { code: 0 })),
            "class {class} with len == 0 must fail"
        );
    }
}

fn build_pak_bytes(mut entries: Vec<(u32, Vec<u8>)>) -> Vec<u8> {
    entries.sort_by_key(|(hash, _)| *hash);
    let data_offset = jx2_vfs::PAK_HEADER_SIZE as u32;
    let mut payloads = Vec::new();
    let mut index = Vec::with_capacity(entries.len());
    for (hash, data) in entries {
        let offset = data_offset + payloads.len() as u32;
        let size = data.len() as u32;
        payloads.extend_from_slice(&data);
        index.push((hash, offset, size));
    }
    let index_offset = data_offset + payloads.len() as u32;
    let mut buf = Vec::with_capacity(index_offset as usize + index.len() * 16);
    buf.extend_from_slice(&jx2_vfs::MAGIC_PACK.to_le_bytes());
    buf.extend_from_slice(&(index.len() as u32).to_le_bytes());
    buf.extend_from_slice(&index_offset.to_le_bytes());
    buf.extend_from_slice(&data_offset.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&[0u8; 12]);
    buf.extend_from_slice(&payloads);
    for (hash, offset, size) in index {
        buf.extend_from_slice(&hash.to_le_bytes());
        buf.extend_from_slice(&offset.to_le_bytes());
        buf.extend_from_slice(&size.to_le_bytes());
        buf.extend_from_slice(&size.to_le_bytes());
    }
    buf
}

#[test]
fn load_from_vfs_reads_font_hashes_in_pak_priority_order() {
    let hashes = jx2_text::font::FONT_HASHES;
    let high_pak = jx2_vfs::PakArchive::from_bytes(build_pak_bytes(vec![
        (hashes[0], build_asf(&[0], 4, 16)),
        (hashes[1], build_asf(&[0], 4, 12)),
        (hashes[2], build_asf(&[0], 4, 14)),
    ]))
    .expect("valid high-priority pak");
    let low_pak = jx2_vfs::PakArchive::from_bytes(build_pak_bytes(vec![
        (hashes[0], build_asf(&[0], 4, 10)),
        (hashes[1], build_asf(&[0], 4, 10)),
        (hashes[2], build_asf(&[0], 4, 10)),
    ]))
    .expect("valid low-priority pak");

    let mut vfs = jx2_vfs::Vfs::new(".", jx2_vfs::FindFileMode::PakFirst);
    vfs.add_package(high_pak);
    vfs.add_package(low_pak);

    let set = FontSet::load_from_vfs(&vfs, AsfAlphaMode::Exact).expect("load fonts from vfs");
    let heights: Vec<u16> = set.fonts().iter().map(|f| f.header().cell_height).collect();
    assert_eq!(heights, vec![12, 14, 16]);

    let empty_vfs = jx2_vfs::Vfs::new(".", jx2_vfs::FindFileMode::PakFirst);
    assert!(matches!(
        FontSet::load_from_vfs(&empty_vfs, AsfAlphaMode::Exact),
        Err(TextError::AssetSource { .. })
    ));

    if let Some(dir) = client_data_dir() {
        if let Some(font_pak) = jx2_vfs::resolve_case_insensitive_child(&dir, "font.pak") {
            let mut real_vfs = jx2_vfs::Vfs::new(&dir, jx2_vfs::FindFileMode::PakFirst);
            real_vfs
                .load_package(&font_pak)
                .expect("load real font.pak");
            let real_set =
                FontSet::load_from_vfs(&real_vfs, AsfAlphaMode::Exact).expect("load real fonts");
            let real_heights: Vec<u16> = real_set
                .fonts()
                .iter()
                .map(|f| f.header().cell_height)
                .collect();
            assert_eq!(real_heights, vec![12, 14, 16]);
        }
    }
}
