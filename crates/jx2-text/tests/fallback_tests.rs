//! Kiểm thử fallback CJK theo phương án D+ (Task-08-08).
//!
//! Không cần font hệ thống, không cần CJK font — chạy được trên mọi CI.

use std::path::PathBuf;

use jx2_text::{
    layout, AdvanceMode, AsfAlphaMode, CompositeFont, FallbackFont, FontSet, GlyphBitmap,
    LayoutOptions, RichText,
};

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

fn composite16() -> Option<CompositeFont> {
    let dir = client_data_dir()?;
    let fonts = FontSet::load_from_dir(&dir, AsfAlphaMode::Exact).ok()?;
    fonts.by_height(16).cloned().map(CompositeFont::new)
}

/// Fallback giả: trả glyph 1×1 và advance 7.5 cho mọi codepoint.
struct FakeFallback;

impl FallbackFont for FakeFallback {
    fn glyph(&self, _code: u32) -> Option<GlyphBitmap> {
        Some(GlyphBitmap {
            width: 1,
            height: 1,
            alpha: vec![255],
            border: vec![0],
        })
    }

    fn advance(&self, _code: u32) -> Option<f32> {
        Some(7.5)
    }

    fn name(&self) -> &str {
        "fake"
    }
}

#[test]
fn ac1_cjk_is_missing_but_advance_is_cell() {
    let Some(font) = composite16() else { return };
    let cell = f32::from(font.primary().header().cell_width);

    for ch in "经脉系统".chars() {
        let code = ch as u32;
        assert_eq!(font.glyph(code), None, "CJK không có glyph");
        assert_eq!(font.advance(code), cell, "advance = cell cho {ch}");
        assert!(font.missing(code));
    }

    let report = font.report("经脉系统");
    assert_eq!(report.total, 4);
    assert_eq!(report.missing_count, 4);
    assert_eq!(report.missing_sample, vec!['经', '脉', '系', '统']);
    assert!(!report.is_complete());
}

#[test]
fn ac2_mixed_vietnamese_and_cjk_layout() {
    let Some(font) = composite16() else { return };
    let cell = f32::from(font.primary().header().cell_width);

    let options = LayoutOptions::default();
    let mixed = RichText::parse("Võ Lâm 2 - 第三版", &Default::default());
    let prefix = RichText::parse("Võ Lâm 2 - ", &Default::default());

    let mixed_layout = layout(&mixed, &font, &options);
    let prefix_layout = layout(&prefix, &font, &options);

    assert_eq!(mixed_layout.missing_glyphs, 3);
    assert_eq!(prefix_layout.missing_glyphs, 0);
    assert!(
        (mixed_layout.width - (prefix_layout.width + 3.0 * cell)).abs() < 0.01,
        "phần CJK phải chiếm đúng 3×cell: {} vs {}",
        mixed_layout.width,
        prefix_layout.width + 3.0 * cell
    );

    // Phần Việt vẫn vẽ được
    assert_eq!(font.report("Võ Lâm 2 - ").missing_count, 0);
}

#[test]
fn ac3_report_and_single_line_log_do_not_panic() {
    let Some(font) = composite16() else { return };

    let text = "A 经 B 脉 C";
    let report = font.report(text);
    assert_eq!(report.total, 5, "A, 经, B, 脉, C");
    assert_eq!(report.missing_count, 2);
    assert_eq!(report.missing_sample, vec!['经', '脉']);

    // Log một dòng; chỉ cần không panic và không phụ thuộc subscriber.
    font.log_report(&report);
    font.log_report(&Default::default());
}

#[test]
fn ac4_no_new_dependency() {
    // Kiểm tra tĩnh: fallback chỉ dùng std + crate hiện có.
    // (Lệnh `cargo tree -p jx2-text` được chạy thủ công trong báo cáo task.)
    let manifest =
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
            .expect("đọc Cargo.toml");
    for forbidden in ["ab_glyph", "fontdb", "rusttype", "swash"] {
        assert!(
            !manifest.contains(forbidden),
            "không được thêm dependency {forbidden}"
        );
    }
}

#[test]
fn ac5_fallback_plugin_works() {
    let Some(primary) = composite16() else { return };
    let primary = primary.primary().clone();
    let cell = f32::from(primary.header().cell_width);

    let composite = CompositeFont::with_fallback(primary, Box::new(FakeFallback));
    assert_eq!(composite.fallback_name(), "fake");

    // CJK lấy glyph từ fallback
    let glyph = composite.glyph('经' as u32).expect("fallback có glyph");
    assert_eq!((glyph.width, glyph.height), (1, 1));
    assert!(!composite.missing('经' as u32));
    assert_eq!(
        composite.advance('经' as u32),
        7.5,
        "ưu tiên advance của fallback"
    );

    // Ký tự Việt vẫn dùng font chính (không bị fallback thay)
    let viet = composite.glyph('ệ' as u32).expect("glyph ệ");
    assert!(viet.width > 1);
    assert!(composite.advance('ệ' as u32) < cell);
    assert!(!composite.missing('ệ' as u32));
    assert_eq!(composite.report("ệ第三版").missing_count, 0);
}

#[test]
fn edge_cases_do_not_panic() {
    let Some(font) = composite16() else { return };
    let cell = f32::from(font.primary().header().cell_width);

    // Emoji ngoài BMP
    let emoji = '😀' as u32;
    assert_eq!(font.glyph(emoji), None);
    assert_eq!(font.advance(emoji), cell);
    assert!(font.missing(emoji));

    // Khoảng trắng: không thiếu, advance = round(cell*0.4)
    assert!(!font.missing(' ' as u32));
    assert_eq!(font.advance(' ' as u32), 6.0);

    // 63 mã blank TCVN3 (Á) → không có glyph (Blank), advance = chữ gốc 'A'
    let a_advance = font.advance('A' as u32);
    assert_eq!(font.glyph('Á' as u32), None);
    assert_eq!(font.advance('Á' as u32), a_advance);

    // Ký tự điều khiển / ngoài BMP bất kỳ
    for code in [0u32, 0x1F600, 0x10FFFF, 0xD800, 0xFFFD] {
        let _ = font.glyph(code);
        let _ = font.advance(code);
        let _ = font.missing(code);
    }

    let report = font.report("😀\u{1F601}");
    assert_eq!(report.missing_count, 2);
}

#[test]
fn advance_mode_is_respected() {
    let Some(font) = composite16() else { return };
    let primary = font.primary().clone();
    let cell = f32::from(primary.header().cell_width);

    let half = CompositeFont::with_fallback(primary.clone(), Box::new(FakeFallback))
        .with_advance_mode(AdvanceMode::HalfCell);

    // ASCII = cell/2 ở HalfCell
    assert_eq!(half.advance('A' as u32), (cell * 0.5).round());
    assert_eq!(half.advance_mode(), AdvanceMode::HalfCell);
}
