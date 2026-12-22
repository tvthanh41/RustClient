//! Kiểm thử dàn trang: đo, ngắt dòng, căn lề, ellipsis (Task-08-05).

use std::path::PathBuf;

use jx2_text::{
    layout, layout_with_inline_pics, measure, AdvanceMode, AsfMeasurer, FontSet, HAlign,
    InlinePicMetrics, LaidOutInlinePic, LayoutOptions, RichText, TextContext, TextJustification,
    TextMeasurer, VAlign,
};

// ---------------------------------------------------------------------------
// Measurer giả để kiểm tra thuật toán độc lập với font thật
// ---------------------------------------------------------------------------

struct Fake;

impl TextMeasurer for Fake {
    fn advance(&self, code: u32) -> f32 {
        match char::from_u32(code) {
            Some('W') => 10.0,
            Some(' ') => 5.0,
            Some(ch) if (0x3400..=0x9FFF).contains(&(ch as u32)) => 16.0,
            Some(_) => 5.0,
            None => 0.0,
        }
    }

    fn line_height(&self) -> f32 {
        10.0
    }

    fn glyph_present(&self, code: u32) -> bool {
        char::from_u32(code) != Some('Ø')
    }
}

fn rich(text: &str) -> RichText {
    RichText::parse(text, &TextContext::default())
}

// ---------------------------------------------------------------------------
// Logic dàn trang
// ---------------------------------------------------------------------------

#[test]
fn ac_measures_single_line() {
    let (width, height) = measure(&rich("WWW"), &Fake, &LayoutOptions::default());
    assert_eq!(width, 30.0);
    assert_eq!(height, 10.0);

    let result = layout(&rich("WWW"), &Fake, &LayoutOptions::default());
    assert_eq!(result.lines.len(), 1);
    let xs: Vec<f32> = result.lines[0].glyphs.iter().map(|g| g.x).collect();
    assert_eq!(xs, vec![0.0, 10.0, 20.0]);
    assert_eq!(result.plain_text(), "WWW");
}

#[test]
fn ac_enter_splits_lines() {
    let result = layout(
        &rich("A<enter>B<enter/>C"),
        &Fake,
        &LayoutOptions::default(),
    );
    assert_eq!(result.lines.len(), 3);
    assert_eq!(result.plain_text(), "ABC");
    assert_eq!(result.height, 30.0);
    // Neon: mỗi dòng có đúng 1 glyph
    assert!(result.lines.iter().all(|l| l.glyphs.len() == 1));
}

#[test]
fn ac_word_wrap_does_not_exceed_max_width() {
    let options = LayoutOptions {
        max_width: Some(17.0),
        ..LayoutOptions::default()
    };
    let result = layout(&rich("W W W W W"), &Fake, &options);
    assert!(result.lines.len() >= 3, "phải ngắt thành nhiều dòng");
    for line in &result.lines {
        assert!(
            line.width <= 17.0 + 0.01,
            "dòng rộng {} vượt 17",
            line.width
        );
    }
    // Không mất ký tự (khoảng trắng ở điểm ngắt bị bỏ)
    assert_eq!(result.plain_text().replace(' ', ""), "WWWWW");
}

#[test]
fn ac_long_word_breaks_at_character() {
    let options = LayoutOptions {
        max_width: Some(17.0),
        ..LayoutOptions::default()
    };
    let result = layout(&rich("WWWWW"), &Fake, &options);
    assert!(result.lines.len() >= 3);
    for line in &result.lines {
        assert!(
            line.width <= 20.0 + 0.01,
            "1 glyph/từ dài vẫn có thể tràn nhẹ"
        );
    }
    assert_eq!(result.plain_text(), "WWWWW");
}

#[test]
fn ac_alignment_and_justification() {
    let base = LayoutOptions {
        max_width: Some(100.0),
        ..LayoutOptions::default()
    };
    let text = rich("WW");

    let centered = layout(
        &text,
        &Fake,
        &LayoutOptions {
            h_align: HAlign::Center,
            ..base.clone()
        },
    );
    assert_eq!(centered.lines[0].glyphs[0].x, 40.0);

    let right = layout(
        &text,
        &Fake,
        &LayoutOptions {
            h_align: HAlign::Right,
            ..base.clone()
        },
    );
    assert_eq!(right.lines[0].glyphs[0].x, 80.0);

    // `text_justification` ưu tiên khi khác Left
    let justified = layout(
        &text,
        &Fake,
        &LayoutOptions {
            h_align: HAlign::Left,
            justification: TextJustification::Center,
            ..base
        },
    );
    assert_eq!(justified.lines[0].glyphs[0].x, 40.0);
}

#[test]
fn ac_row_space_and_valign() {
    let options = LayoutOptions {
        row_space: 4.0,
        v_align: VAlign::Middle,
        box_height: Some(100.0),
        ..LayoutOptions::default()
    };
    let result = layout(&rich("A<enter>B"), &Fake, &options);
    // line_height = 10 + 4 = 14, 2 dòng = 28 → lệch (100-28)/2 = 36
    assert_eq!(result.lines[0].y, 36.0);
    assert_eq!(result.lines[1].y, 50.0);
    assert_eq!(result.height, 28.0);
}

#[test]
fn ac_max_lines_and_ellipsis() {
    let options = LayoutOptions {
        max_width: Some(17.0),
        max_lines: Some(2),
        ellipsis: true,
        ..LayoutOptions::default()
    };
    let result = layout(&rich("W W W W W W"), &Fake, &options);
    assert_eq!(result.lines.len(), 2);
    assert!(result.truncated);
    // Bản gốc cắt bằng HAI dấu chấm (`TGetLimitLenEncodedString`).
    assert!(result.plain_text().ends_with(".."));
    for line in &result.lines {
        assert!(line.width <= 17.0 + 0.01, "dòng {} vượt", line.width);
    }

    // Không bật ellipsis → không thêm dấu chấm
    let result = layout(
        &rich("W W W W W W"),
        &Fake,
        &LayoutOptions {
            ellipsis: false,
            ..options
        },
    );
    assert!(result.truncated);
    assert!(!result.plain_text().ends_with('.'));
}

#[test]
fn ac_missing_glyphs_counted() {
    let result = layout(&rich("AØØB"), &Fake, &LayoutOptions::default());
    assert_eq!(result.missing_glyphs, 2);
    // Vẫn giữ chữ trong layout
    assert_eq!(result.plain_text(), "AØØB");
}

#[test]
fn ac_wrap_cjk_without_spaces() {
    let options = LayoutOptions {
        max_width: Some(48.0),
        ..LayoutOptions::default()
    };
    let result = layout(&rich("第三版通用图素"), &Fake, &options);
    assert!(result.lines.len() >= 2);
    for line in &result.lines {
        assert!(line.width <= 48.0 + 0.01);
    }
    assert_eq!(result.plain_text(), "第三版通用图素");
}

// ---------------------------------------------------------------------------
// Đo bằng font ASF thật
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

fn load_font16() -> Option<jx2_text::AsfFont> {
    let dir = client_data_dir()?;
    let set = FontSet::load_from_dir(&dir, jx2_text::AsfAlphaMode::Exact).ok()?;
    set.by_height(16).cloned()
}

#[test]
fn ac_inkfit_advances_match_research_numbers() {
    let Some(set) = load_all_fonts() else { return };
    let font = set.by_height(16).expect("font 16");
    let measurer = AsfMeasurer::new(font, AdvanceMode::InkFit);

    let width = |text: &str| {
        let result = layout(&rich(text), &measurer, &LayoutOptions::default());
        result.width
    };

    assert_eq!(width("ệ"), 8.0);
    assert_eq!(width("AB"), 19.0);
    assert_eq!(width("Võ Lâm 2"), 65.0);
    assert_eq!(width(" "), 6.0, "khoảng trắng = round(16*0.4)");
    assert_eq!(width("Hoàn thành chuỗi nhiệm vụ"), 207.0);

    // Role-select labels at font 12 must fit single-line within 112.0 px.
    let font12 = set.by_height(12).expect("font 12");
    let measurer12 = AsfMeasurer::new(font12, AdvanceMode::InkFit);
    let width12 = |text: &str| layout(&rich(text), &measurer12, &LayoutOptions::default()).width;
    let date_w = width12("2026-12-14 13:27");
    let sect_w = width12("Dương Gia Thương");
    assert!(
        date_w <= 112.0,
        "\"2026-12-14 13:27\" at font 12 was {date_w}px (> 112.0px)"
    );
    assert!(
        sect_w <= 112.0,
        "\"Dương Gia Thương\" at font 12 was {sect_w}px (> 112.0px)"
    );
}

/// Nạp cả 3 font (12/14/16) để kiểm tra bất biến trên toàn bộ.
fn load_all_fonts() -> Option<FontSet> {
    let dir = client_data_dir()?;
    FontSet::load_from_dir(&dir, jx2_text::AsfAlphaMode::Exact).ok()
}

#[test]
fn ac_inkfit_never_overlaps_glyphs() {
    let Some(set) = load_all_fonts() else { return };

    for font in set.fonts() {
        let measurer = AsfMeasurer::new(font, AdvanceMode::InkFit);
        let mut overlaps = 0u32;
        for byte in 0u8..=0xFF {
            if font.is_blank(u16::from(byte)) {
                continue;
            }
            let ink = font.ink_width(u16::from(byte));
            let ch = jx2_text::tcvn3_byte_to_char(byte);
            let advance = measurer.advance(ch as u32);
            if ink > 0 && advance < f32::from(ink) {
                overlaps += 1;
            }
        }
        assert_eq!(
            overlaps,
            0,
            "InkFit không được chồng lấn glyph (font {}x{})",
            font.header().cell_width,
            font.header().cell_height
        );
    }
}

#[test]
fn ac_halfcell_overlap_count_is_known() {
    let Some(set) = load_all_fonts() else { return };

    // Foreground-only ink widths: count of ASCII glyphs wider than half-cell under HalfCell.
    let expected: [(u16, u32); 3] = [(12, 0), (14, 0), (16, 3)];

    for (height, expected_overlaps) in expected {
        let font = set.by_height(height).expect("có font");
        let measurer = AsfMeasurer::new(font, AdvanceMode::HalfCell);

        let mut overlaps = 0u32;
        for byte in 0u8..=0xFF {
            if font.is_blank(u16::from(byte)) {
                continue;
            }
            let ink = font.ink_width(u16::from(byte));
            let ch = jx2_text::tcvn3_byte_to_char(byte);
            let advance = measurer.advance(ch as u32);
            if ink > 0 && advance < f32::from(ink) {
                overlaps += 1;
            }
        }
        assert_eq!(
            overlaps, expected_overlaps,
            "HalfCell chồng lấn {expected_overlaps} glyph ở font {height}px"
        );
    }
}

#[test]
fn ac_wrap_real_vietnamese_text_fits() {
    let Some(font) = load_font16() else { return };
    let measurer = AsfMeasurer::new(&font, AdvanceMode::InkFit);

    let text = "Hoàn thành chuỗi nhiệm vụ: hãy đến gặp trưởng lão ở Long Môn Trấn để nhận thưởng.";
    let options = LayoutOptions {
        max_width: Some(240.0),
        ..LayoutOptions::default()
    };
    let result = layout(&rich(text), &measurer, &options);

    assert!(result.lines.len() >= 3, "phải ngắt nhiều dòng");
    for line in &result.lines {
        assert!(
            line.width <= 240.0 + 16.0,
            "dòng rộng {} (cho phép tràn 1 glyph với từ dài)",
            line.width
        );
    }
    assert!(result.height > 40.0);
}

#[test]
fn ac_missing_glyphs_for_cjk() {
    let Some(font) = load_font16() else { return };
    let measurer = AsfMeasurer::new(&font, AdvanceMode::InkFit);

    let result = layout(&rich("第三版"), &measurer, &LayoutOptions::default());
    assert_eq!(result.missing_glyphs, 3);
    // CJK chiếm full ô để không đè chữ khác
    assert_eq!(result.width, 48.0);
}

#[test]
fn ac_layout_of_real_ui_entry() {
    let Some(dir) = client_data_dir() else { return };
    let Some(font) = load_font16() else { return };
    let measurer = AsfMeasurer::new(&font, AdvanceMode::InkFit);

    let pak = jx2_vfs::PakArchive::open(dir.join("ui.pak")).expect("mở ui.pak");
    let bytes = pak.read_file_by_hash(0x3fe8_b771).expect("entry 112");
    let mixed = jx2_text::decode_mixed(&bytes, jx2_text::MixedPolicy::LineLevel);
    let rich = RichText::parse(&mixed.text, &TextContext::default());

    let options = LayoutOptions {
        max_width: Some(240.0),
        ..LayoutOptions::default()
    };
    let result = layout(&rich, &measurer, &options);

    assert!(result.lines.len() > 10);
    // Không dòng nào vượt quá max_width + 1 glyph (từ dài không ngắt được)
    for line in &result.lines {
        assert!(line.width <= 256.0, "dòng rộng {}", line.width);
    }
    // Tiếng Việt hiển thị đúng (kiểm tra theo từng dòng vì wrap đã bỏ khoảng trắng ở điểm ngắt)
    let line_texts: Vec<String> = result
        .lines
        .iter()
        .map(|line| {
            line.glyphs
                .iter()
                .filter_map(|g| char::from_u32(g.code))
                .collect::<String>()
        })
        .collect();
    assert!(
        line_texts.iter().any(|line| line.starts_with("Ta là")),
        "phải có dòng bắt đầu bằng \"Ta là\": {line_texts:?}"
    );
    assert!(
        line_texts.iter().any(|line| line.contains("nội dung")),
        "phải có dòng chứa \"nội dung\""
    );
    assert!(
        line_texts.iter().any(|line| line.contains("第三版")),
        "phải có đường dẫn GBK"
    );
    assert_eq!(
        result.missing_glyphs,
        count_missing_glyphs(&rich),
        "chỉ chữ Hán trong đường dẫn là thiếu glyph (Task-08-08 sẽ xử lý CJK)"
    );
}

/// Đếm ký tự không ánh xạ được sang TCVN3 (chữ Hán, ký hiệu lạ).
fn count_missing_glyphs(rich: &RichText) -> u32 {
    rich.spans
        .iter()
        .flat_map(|span| span.text.chars())
        .filter(|ch| *ch != '\n' && !ch.is_whitespace())
        .filter(|ch| jx2_text::char_to_tcvn3(*ch).is_none())
        .count() as u32
}

#[test]
fn ac_kingsoft_unit_wrap_matches_original_model() {
    // Fake: line_height 10 → 1 đơn vị = 5 px; max_width 50 px = 10 đơn vị.
    let options = LayoutOptions {
        max_width: Some(50.0),
        wrap_mode: jx2_text::WrapMode::KingsoftUnits,
        ..LayoutOptions::default()
    };
    let result = layout(&rich("WWWWWWWWWWWW"), &Fake, &options);
    assert_eq!(result.lines.len(), 2, "12 ASCII = 12 đơn vị > 10");
    assert_eq!(result.lines[0].glyphs.len(), 10, "10 đơn vị/dòng");
}

#[test]
fn ac_punctuation_stays_off_line_head() {
    let options = LayoutOptions {
        max_width: Some(25.0),
        ..LayoutOptions::default()
    };
    let result = layout(&rich("AAAA ,BB"), &Fake, &options);
    let first: String = result.lines[0]
        .glyphs
        .iter()
        .filter_map(|g| char::from_u32(g.code))
        .collect();
    assert!(
        first.contains(','),
        "dấu phẩy phải nằm ở dòng trước, không đứng đầu dòng sau: {first:?}"
    );
    assert_eq!(jx2_text::ELLIPSIS_TEXT, "..");
    assert!(jx2_text::is_forbidden_at_line_head(','));
    assert!(!jx2_text::is_forbidden_at_line_head('A'));
}

struct FakePics;

impl InlinePicMetrics for FakePics {
    fn pic_size(&self, index: u16) -> Option<(f32, f32)> {
        match index {
            61 => Some((24.0, 24.0)),
            _ => None,
        }
    }
}

#[test]
fn embedded_pic_layout_reserves_spr_size_and_zero_on_missing() {
    let text = rich("A<pic=61>B<pic=999>");
    let result = layout_with_inline_pics(&text, &Fake, &LayoutOptions::default(), &FakePics);
    assert_eq!(result.lines.len(), 1);
    assert_eq!(result.lines[0].width, 34.0);
    assert_eq!(result.lines[0].height, 24.0);
    assert_eq!(result.height, 24.0);
    assert_eq!(result.lines[0].inline_pics.len(), 1);
    assert_eq!(
        result.lines[0].inline_pics[0],
        LaidOutInlinePic {
            span_index: 1,
            index: 61,
            x: 5.0,
            y: 0.0,
            width: 24.0,
            height: 24.0,
        }
    );
    let b = result.lines[0]
        .glyphs
        .iter()
        .find(|g| g.code == b'B' as u32)
        .expect("glyph B");
    assert_eq!(b.x, 29.0);

    let default_layout = layout(&text, &Fake, &LayoutOptions::default());
    assert!(default_layout.lines[0].inline_pics.is_empty());
    assert_eq!(default_layout.lines[0].width, 10.0);
}

#[test]
fn embedded_pic_layout_wraps_and_aligns_with_tall_line_height() {
    let text = rich("WW<pic=61><enter>W");
    let options = LayoutOptions {
        max_width: Some(30.0),
        h_align: HAlign::Center,
        ..LayoutOptions::default()
    };
    let result = layout_with_inline_pics(&text, &Fake, &options, &FakePics);
    assert_eq!(result.lines.len(), 3);
    assert_eq!(result.lines[0].height, 10.0);
    assert_eq!(result.lines[0].y, 0.0);
    assert_eq!(result.lines[0].glyphs.len(), 2);
    assert_eq!(result.lines[1].inline_pics.len(), 1);
    assert_eq!(result.lines[1].height, 24.0);
    assert_eq!(result.lines[1].y, 10.0);
    assert_eq!(result.lines[1].inline_pics[0].x, 3.0);
    assert_eq!(result.lines[1].inline_pics[0].y, 10.0);
    assert_eq!(result.lines[2].height, 10.0);
    assert_eq!(result.lines[2].y, 34.0);
    assert_eq!(result.lines[2].glyphs.len(), 1);
    assert_eq!(result.height, 44.0);
}
