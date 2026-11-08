//! Probe tạm (sẽ xoá): vì sao tiêu đề cột `[txtRankColumn]` chỉ hiện 1 glyph.

mod common;

use common::open_ui_pak;
use jx2_text::{
    layout, AdvanceMode, AsfAlphaMode, AsfMeasurer, FontSet, LayoutOptions, RichText, TextContext,
};
use jx2_ui::load_all_layouts_from_pak;
use jx2_ui::render::build_draw_list;
use jx2_ui::widgets::text::text_spec;

#[test]
fn probe_rank_column() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let doc = layouts.iter().find(|doc| doc.hash == 0x76CB_E8C8).unwrap();
    let mut tree = jx2_ui::UiTree::from_layout(doc);
    let root = tree.root().unwrap();
    tree.set_local_rect(root, jx2_ui::RectI::new(10, 10, 600, 360));
    tree.apply_layout(jx2_ui::LayoutViewport::new(1280, 720));

    let id = tree.find("txtRankColumn").expect("thiếu txtRankColumn");
    let widget = tree.widget(id).unwrap();
    let spec = text_spec(widget).unwrap();
    println!(
        "rect={:?} font={} multiline={}",
        widget.absolute, spec.font, spec.multiline
    );
    println!(
        "text ({} chars): {:?}",
        spec.text.chars().count(),
        spec.text
    );
    println!(
        "codepoints: {:?}",
        spec.text
            .chars()
            .take(12)
            .map(|c| c as u32)
            .collect::<Vec<_>>()
    );

    let fonts = FontSet::load_from_dir(
        std::path::Path::new(common::CLIENT_DATA_DIR),
        AsfAlphaMode::Exact,
    )
    .expect("fonts");
    let font = fonts
        .by_height(spec.font)
        .or_else(|| fonts.by_height(12))
        .unwrap();
    println!("font height thực tế: {}", font.line_height());

    let rich = RichText::parse(&spec.text, &TextContext::default());
    let measurer = AsfMeasurer::new(font, AdvanceMode::InkFit);

    for (label, options) in [
        (
            "bản vẽ dùng (max_width=rect.width, word_wrap=false)",
            LayoutOptions {
                max_width: Some(widget.absolute.width as f32),
                word_wrap: spec.multiline,
                ..LayoutOptions::default()
            },
        ),
        ("không giới hạn", LayoutOptions::default()),
    ] {
        let laid = layout(&rich, &measurer, &options);
        println!(
            "{label}: lines={} width={:.1} height={:.1} truncated={}",
            laid.lines.len(),
            laid.width,
            laid.height,
            laid.truncated
        );
        for (index, line) in laid.lines.iter().enumerate() {
            let glyphs: Vec<String> = line
                .glyphs
                .iter()
                .take(14)
                .map(|glyph| format!("{:.0}:{:.0}", glyph.x, glyph.y))
                .collect();
            println!(
                "   line {index}: {} glyph, x:y = {:?}",
                line.glyphs.len(),
                glyphs
            );
        }
    }

    let list = build_draw_list(&tree);
    for cmd in list.texts() {
        if cmd.widget == id {
            println!(
                "draw cmd: rect={:?} font={} h_align={} multiline={} text={:?}",
                cmd.rect,
                cmd.font,
                cmd.h_align,
                cmd.multiline,
                cmd.text.chars().take(30).collect::<String>()
            );
        }
    }
}
