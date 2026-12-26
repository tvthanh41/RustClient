//! Kiểm thử bộ phân tích rich-text, bảng 44 màu và encoded text (Task-08-03).

use std::path::PathBuf;

use jx2_text::{
    decode_mixed, CharSetMode, LinkTarget, MixedPolicy, ParseWarning, Rgba8, RichText, Sex,
    SexText, SpanKind, TagStats, TextContext, TextPalette, KINGSOFT_PALETTE,
};
use jx2_vfs::PakArchive;

// ---------------------------------------------------------------------------
// Bảng màu
// ---------------------------------------------------------------------------

/// Bảng kỳ vọng khai báo độc lập (44 mục, đúng thứ tự trong `Shiina.dll`).
#[rustfmt::skip]
const EXPECTED_PALETTE: [(&str, (u8, u8, u8)); 44] = [
    ("Black",  (  0,   0,   0)), ("White",  (255, 255, 255)), ("Gray",   (192, 192, 192)),
    ("Red",    (255,   0,   0)), ("Red0",   (255, 223, 223)), ("Red1",   (255, 170, 144)),
    ("Red2",   (255,  71,  71)), ("Red3",   (156,  17,  17)), ("Green",  (  0, 255,   0)),
    ("Green0", (244, 248, 225)), ("Green1", (180, 251, 218)), ("Green2", ( 95, 240, 102)),
    ("Green3", ( 39, 168,  45)), ("Blue",   (  0,   0, 255)), ("Blue0",  (128, 244, 255)),
    ("Blue1",  (140, 198, 255)), ("Blue2",  ( 76, 151, 255)), ("Blue3",  ( 56,  77, 237)),
    ("Yellow", (255, 255,   0)), ("Pink",   (255,   0, 255)), ("Cyan",   (  0, 255, 255)),
    ("Metal",  (246, 255, 117)), ("Wood",   (  0, 255, 120)), ("Water",  ( 78, 124, 255)),
    ("Fire",   (255,  90,   0)), ("Earth",  (254, 207, 179)), ("DBlue",  (120, 120, 120)),
    ("HBlue",  (100, 100, 255)), ("BAttr",  ( 72, 141, 255)), ("SAttr",  (102, 104, 215)),
    ("Nor",    (245, 245, 245)), ("Sock",   (225, 207, 226)), ("Beset",  ( 72, 141, 255)),
    ("Series", (179, 254, 155)), ("Gold",   (249, 193,  21)), ("Purple", (239,  79, 184)),
    ("CYellow",(255, 204,   0)), ("Orange", (212,  88,   0)), ("JGreen", (175, 223,  72)),
    ("AGreen", (147, 183,  34)), ("Silver", (153, 153, 153)), ("Brick",  (169,  71,  88)),
    ("Navy",   (150, 161, 206)), ("Earth",  ( 88,  46,  32)),
];

#[test]
fn ac3_palette_matches_kingsoft_table() {
    assert_eq!(KINGSOFT_PALETTE.len(), 44);
    for (i, (name, (r, g, b))) in EXPECTED_PALETTE.iter().enumerate() {
        let (actual_name, actual) = KINGSOFT_PALETTE[i];
        assert_eq!(actual_name, *name, "tên tại index {i}");
        assert_eq!(
            (actual.r, actual.g, actual.b),
            (*r, *g, *b),
            "RGB của {name} tại index {i}"
        );
        assert_eq!(actual.a, 255);
    }
}

#[test]
fn ac4_palette_lookup_is_case_insensitive_and_first_match() {
    let palette = TextPalette::new();

    assert_eq!(palette.lookup("GOLD"), Some(Rgba8::rgb(249, 193, 21)));
    assert_eq!(palette.lookup("WhItE"), Some(Rgba8::WHITE));
    assert_eq!(palette.lookup(" metal "), Some(Rgba8::rgb(246, 255, 117)));
    assert_eq!(palette.lookup("green1"), Some(Rgba8::rgb(180, 251, 218)));

    // `Earth` có 2 bản ghi → phải lấy bản ghi ĐẦU (index 25).
    assert_eq!(palette.lookup("Earth"), Some(Rgba8::rgb(254, 207, 179)));
    assert_eq!(palette.lookup("earth"), Some(Rgba8::rgb(254, 207, 179)));

    // Các tên không tồn tại trong bảng gốc
    assert_eq!(palette.lookup("Glod"), None);
    assert_eq!(palette.lookup("yelow"), None);
    assert_eq!(palette.lookup("grey"), None);
    assert_eq!(palette.lookup("restore"), None);
    assert_eq!(palette.lookup(""), None);
}

// ---------------------------------------------------------------------------
// Parser dạng nguồn
// ---------------------------------------------------------------------------

fn ctx() -> TextContext {
    TextContext::default()
}

#[test]
fn ac_parse_color_change_and_reset() {
    let rich = RichText::parse("<color=Gold>A<color>B", &ctx());
    assert_eq!(rich.stats.color, 1);
    assert_eq!(rich.stats.color_reset, 1);
    assert_eq!(rich.spans.len(), 2);
    assert_eq!(rich.spans[0].text, "A");
    assert_eq!(rich.spans[0].style.color, Rgba8::rgb(249, 193, 21));
    assert_eq!(rich.spans[1].text, "B");
    assert_eq!(rich.spans[1].style.color, Rgba8::WHITE);
    assert!(rich.warnings.is_empty());

    // `<color=restore>` cũng là reset
    let rich = RichText::parse("<color=Red>A<color=restore>B", &ctx());
    assert_eq!(rich.stats.color, 1);
    assert_eq!(rich.stats.color_reset, 1);
    assert_eq!(rich.spans[1].style.color, Rgba8::WHITE);
}

#[test]
fn ac_parse_enter_variants() {
    for src in ["A<enter>B", "A<enter/>B", "A<enter />B"] {
        let rich = RichText::parse(src, &ctx());
        assert_eq!(rich.stats.enter, 1, "{src}");
        assert_eq!(rich.plain_text(), "A\nB", "{src}");
    }
}

#[test]
fn ac_parse_links_and_nesting() {
    let src = "<ActionPoint=Dã Tẩu,talk>Ta là Dã Tẩu</ActionPoint> \
               <URL=www.xoyo.com>đường chéo</URL> <item=2,2,2>vật phẩm</item>";
    let rich = RichText::parse(src, &ctx());
    assert_eq!(rich.stats.action_point, 1);
    assert_eq!(rich.stats.action_point_end, 1);
    assert_eq!(rich.stats.url, 1);
    assert_eq!(rich.stats.item, 1);

    let link_spans: Vec<_> = rich
        .spans
        .iter()
        .filter(|s| !matches!(s.kind, SpanKind::Text))
        .collect();
    assert_eq!(link_spans.len(), 3);

    assert_eq!(
        link_spans[0].kind,
        SpanKind::Link {
            target: LinkTarget::ActionPoint {
                name: "Dã Tẩu".to_string(),
                kind: "talk".to_string()
            }
        }
    );
    assert!(link_spans[0].clickable);
    assert!(link_spans[1].clickable);
    assert!(link_spans[1].style.underlined, "URL phải gạch chân");
    assert_eq!(
        link_spans[2].kind,
        SpanKind::Link {
            target: LinkTarget::Item {
                id: "2,2,2".to_string()
            }
        }
    );

    // ActionPoint thiếu dấu phẩy → kind rỗng + warning
    let rich = RichText::parse("<ActionPoint=abc>x</ActionPoint>", &ctx());
    assert!(rich.warnings.iter().any(|w| matches!(
        w,
        ParseWarning::MissingParameter { tag, .. } if tag == "actionpoint"
    )));
    assert!(matches!(
        rich.spans[0].kind,
        SpanKind::Link {
            target: LinkTarget::ActionPoint { .. }
        }
    ));
}

#[test]
fn ac_parse_border_and_style() {
    let rich = RichText::parse("<border=255,0,0>A</border>B", &ctx());
    assert_eq!(rich.stats.border, 1);
    assert_eq!(rich.stats.border_end, 1);
    assert_eq!(rich.spans[0].style.border, Some(Rgba8::rgb(255, 0, 0)));
    assert_eq!(rich.spans[1].style.border, None);

    // Giá trị hỏng → bỏ qua + warning, không panic
    for bad in [
        "<border=999,0,0>x</border>",
        "<border=1,2>x</border>",
        "<border=>x</border>",
    ] {
        let rich = RichText::parse(bad, &ctx());
        assert_eq!(rich.plain_text(), "x", "{bad}");
        assert!(!rich.warnings.is_empty(), "{bad}");
    }
}

#[test]
fn ac_parse_sex_placeholder() {
    let mut context = ctx();
    context.sex_text = SexText {
        male: "công tử".to_string(),
        female: "cô nương".to_string(),
    };

    context.sex = Sex::Male;
    let rich = RichText::parse("NpcName: <sex> ngài không sợ sao?", &context);
    assert_eq!(rich.stats.sex, 1);
    assert_eq!(rich.plain_text(), "NpcName: công tử ngài không sợ sao?");
    assert!(rich
        .spans
        .iter()
        .any(|s| matches!(s.kind, SpanKind::SexAddress)));

    context.sex = Sex::Female;
    let rich = RichText::parse("NpcName: <sex>!", &context);
    assert_eq!(rich.plain_text(), "NpcName: cô nương!");

    // Mặc định không cấu hình → span rỗng nhưng vẫn giữ vị trí
    let rich = RichText::parse("A<sex>B", &ctx());
    assert_eq!(rich.plain_text(), "AB");
    assert!(rich
        .spans
        .iter()
        .any(|s| matches!(s.kind, SpanKind::SexAddress)));
}

#[test]
fn ac_parse_embedded_pic_and_key_hints() {
    let rich = RichText::parse("<embedpic=0/><embedpic=4/><pic=2>", &ctx());
    assert_eq!(rich.stats.embedpic, 3);
    let pics: Vec<u16> = rich
        .spans
        .iter()
        .filter_map(|s| match s.kind {
            SpanKind::EmbeddedPic { index } => Some(index),
            _ => None,
        })
        .collect();
    assert_eq!(pics, vec![0, 4, 2]);

    let rich = RichText::parse("nhấn <F3> hoặc <F5> hoặc <PageUp> hoặc <V>", &ctx());
    assert_eq!(rich.stats.key_hint, 4);
    let labels: Vec<&str> = rich
        .spans
        .iter()
        .filter_map(|s| match &s.kind {
            SpanKind::KeyHint { label } => Some(label.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(labels, vec!["F3", "F5", "PageUp", "V"]);

    // Nhãn phím được giữ làm text (để layout cấp advance) và có style "key cap".
    assert_eq!(rich.plain_text(), "nhấn F3 hoặc F5 hoặc PageUp hoặc V");
    for span in rich
        .spans
        .iter()
        .filter(|s| matches!(s.kind, SpanKind::KeyHint { .. }))
    {
        assert!(!span.text.is_empty(), "nhãn phím phải có text");
        assert!(span.style.background.is_some(), "key cap có nền");
        assert!(span.style.border.is_some(), "key cap có viền");
    }
}

#[test]
fn ac_key_hint_style_can_be_customised() {
    let mut context = ctx();
    context.key_hint = jx2_text::KeyHintStyle {
        background: Some(jx2_text::Rgba8::rgb(1, 2, 3)),
        border: None,
    };
    let rich = RichText::parse("<F3>", &context);
    let span = &rich.spans[0];
    assert_eq!(span.text, "F3");
    assert_eq!(span.style.background, Some(jx2_text::Rgba8::rgb(1, 2, 3)));
    assert_eq!(span.style.border, None);
    assert_eq!(jx2_text::KEY_HINT_PADDING, 2.0);
}

#[test]
fn ac_parse_unknown_and_malformed_are_safe() {
    // Mặc định (Literal) giống Shiina.dll: thẻ lạ được in nguyên văn.
    let rich = RichText::parse("A<script>B<condition>C", &ctx());
    assert_eq!(rich.stats.unknown, 2);
    assert_eq!(rich.plain_text(), "A<script>B<condition>C");
    assert_eq!(rich.warnings.len(), 2);

    // Chính sách Drop (hành vi cũ) vẫn dùng được khi cần.
    let mut drop_ctx = ctx();
    drop_ctx.unknown_tag_policy = jx2_text::UnknownTagPolicy::Drop;
    let dropped = RichText::parse("A<script>B<condition>C", &drop_ctx);
    assert_eq!(dropped.plain_text(), "ABC");

    // Thẻ hỏng: giữ nguyên '<' như chữ, không panic
    for src in ["<color=", "<", "a < b", "<<>>", "<color=>>>"] {
        let rich = RichText::parse(src, &ctx());
        assert!(!rich.plain_text().is_empty() || src == "<", "{src}");
    }

    // Màu không tồn tại → giữ màu cũ + warning, không đổi style
    let rich = RichText::parse("<color=Glod>A", &ctx());
    assert_eq!(rich.spans[0].style.color, Rgba8::WHITE);
    assert!(rich.warnings.iter().any(|w| matches!(
        w,
        ParseWarning::UnknownColor { name } if name == "Glod"
    )));

    // Chuỗi rỗng
    let rich = RichText::parse("", &ctx());
    assert!(rich.spans.is_empty());
    assert!(rich.is_empty());
}

#[test]
fn ac_parse_plain_text_of_ui_pak_112() {
    let Some(bytes) = read_pak_entry("ui.pak", 0x3fe8_b771) else {
        return;
    };
    let mixed = decode_mixed(&bytes, MixedPolicy::LineLevel);
    let rich = RichText::parse(&mixed.text, &ctx());

    let plain = rich.plain_text();
    assert!(plain.contains("Ta là nội dung chính"));
    assert!(
        !plain.contains("<color"),
        "không còn thẻ màu trong plain text"
    );
    assert!(plain.contains('\n'), "các `<enter/>` phải thành xuống dòng");
    assert_eq!(rich.stats.embedpic, 5);
    assert!(
        rich.spans
            .iter()
            .filter(|s| matches!(s.kind, SpanKind::EmbeddedPic { .. }))
            .count()
            >= 5
    );
}

// ---------------------------------------------------------------------------
// Encoded text
// ---------------------------------------------------------------------------

#[test]
fn ac_parse_encoded_control_codes() {
    let mut bytes = vec![0u8; 4]; // header
    bytes.extend_from_slice(&[0x02, 0xFF, 0x00, 0x00]); // đỏ
    bytes.push(b'A');
    bytes.push(0x03); // xuống dòng
    bytes.push(b'B');
    bytes.extend_from_slice(&[0x06, 0x01, 0x00]); // pic 1
    bytes.push(b'C');
    bytes.push(0x05); // reset màu
    bytes.push(b'D');
    bytes.push(0x0A); // LF

    let rich = RichText::parse_encoded(&bytes, &ctx());
    assert_eq!(rich.stats.color, 1);
    assert_eq!(rich.stats.color_reset, 1);
    assert_eq!(rich.stats.enter, 2);
    assert_eq!(rich.stats.embedpic, 1);
    assert_eq!(rich.plain_text(), "A\nBCD\n");

    // Span đầu màu đỏ, span cuối về màu mặc định
    assert_eq!(rich.spans[0].style.color, Rgba8::rgb(255, 0, 0));
    assert_eq!(rich.spans.last().unwrap().style.color, Rgba8::WHITE);
    assert!(rich
        .spans
        .iter()
        .any(|s| s.kind == SpanKind::EmbeddedPic { index: 1 }));
}

#[test]
fn ac_parse_encoded_truncated_and_is_encoded() {
    // Cụt giữa màu
    let bytes = [0u8, 0, 0, 0, 0x02, 0xFF];
    let rich = RichText::parse_encoded(&bytes, &ctx());
    assert!(rich.spans.is_empty());
    assert!(rich
        .warnings
        .iter()
        .any(|w| matches!(w, ParseWarning::TruncatedControl { at: 4 })));

    // Ngắn hơn header
    let rich = RichText::parse_encoded(&[0u8, 0, 0], &ctx());
    assert!(rich
        .warnings
        .iter()
        .any(|w| matches!(w, ParseWarning::TruncatedControl { .. })));

    assert!(RichText::is_encoded(&[0u8, 0, 0, 0, 0x02, 1, 2, 3, b'A']));
    assert!(!RichText::is_encoded(b"<color=Gold>A"));
    assert!(RichText::has_tags("<color=Gold>A"));
    assert!(!RichText::has_tags("plain text"));
}

// ---------------------------------------------------------------------------
// Dữ liệu thật: thống kê thẻ (khóa hồi quy)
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

fn read_pak_entry(pak: &str, hash: u32) -> Option<Vec<u8>> {
    let dir = client_data_dir()?;
    let path = dir.join(pak);
    if !path.exists() {
        return None;
    }
    PakArchive::open(&path).ok()?.read_file_by_hash(hash).ok()
}

fn is_text_like(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    let control = bytes
        .iter()
        .filter(|&&b| b < 9 || (13 < b && b < 32))
        .count();
    (control as f64) / (bytes.len() as f64) <= 0.05
}

#[test]
fn ac1_parse_all_real_entries_without_panic_and_exact_stats() {
    let Some(dir) = client_data_dir() else {
        return;
    };
    let context = ctx();
    let mut total = TagStats::default();
    let mut warnings = 0usize;
    let mut malformed = 0usize;
    let mut unknown_tags = 0usize;
    let mut unknown_colors = 0usize;
    let mut missing = 0usize;
    let mut parsed = 0usize;

    for pak in ["ui.pak", "settings.pak"] {
        let path = dir.join(pak);
        if !path.exists() {
            continue;
        }
        let archive = PakArchive::open(path).expect("mở pak");
        for entry in archive.entries() {
            if entry.uncompressed_size as usize > 6_000_000 {
                continue;
            }
            let Ok(bytes) = archive.read_entry(entry) else {
                continue;
            };
            if !is_text_like(&bytes) {
                continue;
            }
            let mixed = decode_mixed(&bytes, MixedPolicy::LineLevel);
            let rich = RichText::parse(&mixed.text, &context);
            parsed += 1;
            warnings += rich.warnings.len();
            for warning in &rich.warnings {
                match warning {
                    ParseWarning::MalformedTag { .. } => malformed += 1,
                    ParseWarning::UnknownTag { .. } => unknown_tags += 1,
                    ParseWarning::UnknownColor { .. } => unknown_colors += 1,
                    ParseWarning::MissingParameter { .. } => missing += 1,
                    ParseWarning::InvalidValue { .. } | ParseWarning::TruncatedControl { .. } => {}
                }
            }
            total.color += rich.stats.color;
            total.color_reset += rich.stats.color_reset;
            total.background += rich.stats.background;
            total.background_reset += rich.stats.background_reset;
            total.enter += rich.stats.enter;
            total.sex += rich.stats.sex;
            total.action_point += rich.stats.action_point;
            total.action_point_end += rich.stats.action_point_end;
            total.url += rich.stats.url;
            total.url_end += rich.stats.url_end;
            total.border += rich.stats.border;
            total.border_end += rich.stats.border_end;
            total.item += rich.stats.item;
            total.item_end += rich.stats.item_end;
            total.embedpic += rich.stats.embedpic;
            total.key_hint += rich.stats.key_hint;
            total.unknown += rich.stats.unknown;
        }
    }

    assert_eq!(parsed, 824, "số entry văn bản đã phân tích");
    assert_eq!(
        total,
        TagStats {
            color: 35_820,
            color_reset: 8_486,
            background: 0,
            background_reset: 0,
            enter: 9_936,
            sex: 556,
            action_point: 467,
            action_point_end: 466,
            url: 3,
            url_end: 3,
            border: 3,
            border_end: 3,
            item: 3,
            item_end: 3,
            embedpic: 17,
            key_hint: 19,
            unknown: 9,
        }
    );
    assert_eq!(warnings, 178);
    assert_eq!(
        (malformed, unknown_tags, unknown_colors, missing),
        (153, 9, 15, 1)
    );
}

/// Đối chiếu chéo: số lần gặp thẻ đếm thô (substring) phải khớp `TagStats`.
#[test]
fn ac2_tag_stats_match_raw_tag_counts() {
    let Some(dir) = client_data_dir() else {
        return;
    };
    let context = ctx();
    let mut raw = std::collections::BTreeMap::new();
    let mut stats = TagStats::default();

    for pak in ["ui.pak", "settings.pak"] {
        let path = dir.join(pak);
        if !path.exists() {
            continue;
        }
        let archive = PakArchive::open(path).expect("mở pak");
        for entry in archive.entries() {
            if entry.uncompressed_size as usize > 6_000_000 {
                continue;
            }
            let Ok(bytes) = archive.read_entry(entry) else {
                continue;
            };
            if !is_text_like(&bytes) {
                continue;
            }
            let text = decode_mixed(&bytes, MixedPolicy::LineLevel).text;
            for key in [
                "<color=",
                "<color>",
                "<enter",
                "<sex>",
                "<ActionPoint=",
                "</ActionPoint>",
                "<URL=",
                "</URL>",
                "<border=",
                "</border>",
                "<item=",
                "</item>",
                "<embedpic",
                "<pic=",
            ] {
                *raw.entry(key).or_insert(0usize) += text.matches(key).count();
            }
            let rich = RichText::parse(&text, &context);
            stats.color += rich.stats.color;
            stats.color_reset += rich.stats.color_reset;
            stats.enter += rich.stats.enter;
            stats.sex += rich.stats.sex;
            stats.action_point += rich.stats.action_point;
            stats.action_point_end += rich.stats.action_point_end;
            stats.url += rich.stats.url;
            stats.url_end += rich.stats.url_end;
            stats.border += rich.stats.border;
            stats.border_end += rich.stats.border_end;
            stats.item += rich.stats.item;
            stats.item_end += rich.stats.item_end;
            stats.embedpic += rich.stats.embedpic;
        }
    }

    let raw = |key: &str| *raw.get(key).unwrap_or(&0);
    assert_eq!(raw("<color="), 35_825);
    assert_eq!(raw("<color>"), 8_483);
    assert_eq!(raw("<enter"), 9_936);
    assert_eq!(raw("<sex>"), 556);
    assert_eq!(raw("<ActionPoint="), 467);
    assert_eq!(raw("</ActionPoint>"), 466);
    assert_eq!(raw("<URL="), 3);
    assert_eq!(raw("</URL>"), 3);
    assert_eq!(raw("<border="), 3);
    assert_eq!(raw("</border>"), 3);
    assert_eq!(raw("<item="), 3);
    assert_eq!(raw("</item>"), 3);
    assert_eq!(raw("<embedpic") + raw("<pic="), 17);

    // `<color=restore>` (3) được tính vào reset, 2 thẻ `<color=` hỏng bị bỏ qua.
    assert_eq!(stats.color + 3 + 2, raw("<color=") as u32);
    assert_eq!(stats.color_reset, raw("<color>") as u32 + 3);
    assert_eq!(stats.enter, raw("<enter") as u32);
    assert_eq!(stats.sex, raw("<sex>") as u32);
    assert_eq!(stats.embedpic, (raw("<embedpic") + raw("<pic=")) as u32);
}

#[test]
fn encoded_gbk_mode_decodes_double_byte_and_preserves_tcvn3_default() {
    let bytes = [
        0, 0, 0, 0, // 4-byte header
        0x02, 255, 0, 0, // Red color
        0xD6, 0xD0, // GBK "中"
        0x05, // reset color
        b'A',
    ];
    let context = ctx();

    let gbk = RichText::parse_encoded_with_charset(&bytes, &context, CharSetMode::Gbk);
    assert_eq!(gbk.plain_text(), "中A");
    assert_eq!(gbk.spans.len(), 2);
    assert_eq!(gbk.spans[0].text, "中");
    assert_eq!(gbk.spans[0].style.color, Rgba8::rgb(255, 0, 0));
    assert_eq!(gbk.spans[1].text, "A");
    assert_eq!(gbk.spans[1].style.color, context.default_color);

    let default_parsed = RichText::parse_encoded(&bytes, &context);
    let tcvn3 = RichText::parse_encoded_with_charset(&bytes, &context, CharSetMode::Tcvn3);
    assert_eq!(default_parsed, tcvn3);
    assert_ne!(tcvn3.spans[0].text, "中");
    assert_eq!(tcvn3.spans[0].text.chars().count(), 2);
    assert_eq!(tcvn3.spans[1].text, "A");

    let invalid_trail = [0, 0, 0, 0, 0x81, 0x7F];
    let fallback = RichText::parse_encoded_with_charset(&invalid_trail, &context, CharSetMode::Gbk);
    assert_eq!(fallback.plain_text().chars().count(), 2);
}

#[test]
fn color_and_background_stacks_pop_nested_tags_and_reject_numeric_rgb() {
    let context = ctx();
    let red = Rgba8::rgb(255, 0, 0);
    let blue = Rgba8::rgb(0, 0, 255);
    let default = context.default_color;

    let color_rich = RichText::parse(
        "<color=Red>R<color=Blue>B<color>R2<color>D<color>D2",
        &context,
    );
    let colors: Vec<Rgba8> = color_rich.spans.iter().map(|s| s.style.color).collect();
    assert_eq!(colors, vec![red, blue, red, default, default]);

    let bg_rich = RichText::parse("<bclr=Red>A<bclr=Blue>B<bclr>C<bclr>D", &context);
    let bgs: Vec<Option<Rgba8>> = bg_rich.spans.iter().map(|s| s.style.background).collect();
    assert_eq!(bgs, vec![Some(red), Some(blue), Some(red), None]);

    let numeric_rgb = RichText::parse("<color=255,0,0>X<bclr=1,2,3>Y", &context);
    assert_eq!(numeric_rgb.spans.len(), 2);
    assert_eq!(numeric_rgb.spans[0].style.color, default);
    assert_eq!(numeric_rgb.spans[1].style.background, None);
    assert!(numeric_rgb.warnings.iter().any(|w| matches!(
        w,
        ParseWarning::UnknownColor { name } if name == "255,0,0"
    )));
    assert!(numeric_rgb.warnings.iter().any(|w| matches!(
        w,
        ParseWarning::UnknownColor { name } if name == "1,2,3"
    )));
}
