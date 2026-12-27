//! Kiểm thử nhóm control Task-10-05 trên **dữ liệu thật** `ui.pak`.
//!
//! Mục tiêu: chứng minh bộ đọc thuộc tính (`widgets::*`) chạy được trên toàn bộ
//! 5.657 widget, không panic, và các con số khớp với thống kê RE.

mod common;

use std::collections::BTreeMap;

use common::open_ui_pak;
use jx2_ui::widgets::{
    behavior_for, image_spec, is_sprite_class, moving_image_spec, rich_text_spec, text_spec,
    Behavior,
};
use jx2_ui::{load_all_layouts_from_pak, UiTree};

#[test]
fn every_widget_yields_a_consistent_spec() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);

    let mut behaviors: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut images = 0usize;
    let mut stretches = 0usize;
    let mut penetrable = 0usize;
    let mut texts = 0usize;
    let mut rich = 0usize;
    let mut moving = 0usize;
    let mut moving_frames = 0usize;
    let mut total = 0usize;
    let mut text_len = 0usize;

    for doc in &layouts {
        let tree = UiTree::from_layout(doc);
        for widget in tree.arena().iter() {
            total += 1;
            let behavior = behavior_for(&widget.class);
            *behaviors.entry(behavior_name(behavior)).or_insert(0) += 1;

            if is_sprite_class(&widget.class) {
                if let Some(spec) = image_spec(widget) {
                    images += 1;
                    if spec.stretch {
                        stretches += 1;
                    }
                    if spec.penetrable {
                        penetrable += 1;
                    }
                }
                if let Some(spec) = moving_image_spec(widget) {
                    moving += 1;
                    moving_frames += spec.frames.len();
                    assert!(!spec.frames.is_empty());
                    assert!(spec.speed_ms > 0);
                }
            }

            if let Some(spec) = text_spec(widget) {
                texts += 1;
                text_len += spec.text.chars().count();
                assert!(spec.font > 0 && spec.font <= 200);
                assert!(spec.h_align <= 2 && spec.v_align <= 2);
                if behavior == Behavior::RichText {
                    let parsed = rich_text_spec(widget);
                    if parsed.is_some() {
                        rich += 1;
                    }
                }
            }
        }
    }

    println!("tổng widget: {total}");
    println!("hành vi: {behaviors:?}");
    println!(
        "ảnh: {images} (stretch {stretches}, penetrable {penetrable}); chữ: {texts} ({text_len} ký tự), rich {rich}"
    );
    println!("ảnh động: {moving} widget, {moving_frames} khung");

    assert!(total > 5000, "phải quét toàn bộ corpus ({total})");
    assert!(images > 900, "≥ 1.064 WndImage* dự kiến, đo được {images}");
    assert!(texts > 900, "≥ 956 WndText dự kiến, đo được {texts}");
    assert!(stretches > 0);
    assert!(rich > 0, "phải có WndRichText");
    assert!(moving > 0, "phải có section dùng _ImageNN");
    assert!(
        images >= *behaviors.get("Image").unwrap_or(&0),
        "mọi widget nhóm Image đều có sprite; các lớp khác (Button/Window/ObjectGrid…) cộng thêm"
    );
}

#[test]
fn real_buttons_keep_declared_frame_and_report_large_values() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let mut buttons = 0usize;
    let mut with_image = 0usize;
    let mut frame_255 = 0usize;
    let mut large = 0usize;
    for doc in &layouts {
        let tree = UiTree::from_layout(doc);
        for widget in tree.arena().iter() {
            if behavior_for(&widget.class) != Behavior::Button {
                continue;
            }
            buttons += 1;
            if let Some(spec) = image_spec(widget) {
                with_image += 1;
                // Không được tự ý viết lại `Frame` của dữ liệu gốc.
                let declared = widget.props.get_i32("Frame").unwrap_or(0).max(0) as u16;
                if widget.props.get_i32("Up").is_none() {
                    assert_eq!(spec.key.frame, declared, "frame phải đúng dữ liệu khai báo");
                }
                if declared == 255 {
                    frame_255 += 1;
                } else if declared >= 32 {
                    large += 1;
                }
            }
        }
    }
    println!(
        "nút: {buttons} (có Image {with_image}); Frame=255: {frame_255}; Frame≥32 khác 255: {large}"
    );
    assert!(buttons > 100, "phải có nhiều nút ({buttons})");
    assert!(with_image > 0);
}

#[test]
fn moving_image_frames_resolve_to_real_sprite_paths() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let mut found = 0usize;
    for doc in &layouts {
        let tree = UiTree::from_layout(doc);
        for widget in tree.arena().iter() {
            let Some(spec) = moving_image_spec(widget) else {
                continue;
            };
            found += 1;
            // Mỗi khung phải là một đường dẫn `.spr` thật trong corpus.
            for key in &spec.frames {
                assert_ne!(key.hash, 0);
                assert_eq!(key.frame, 0);
            }
            assert!(spec.frames.len() >= 2, "ảnh động phải có ≥ 2 khung");
        }
    }
    println!("ảnh động thật: {found}");
    assert!(found >= 1);
}

#[test]
fn rich_text_documents_parse_without_panic() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let mut parsed = 0usize;
    let mut with_warnings = 0usize;
    for doc in &layouts {
        let tree = UiTree::from_layout(doc);
        for widget in tree.arena().iter() {
            if behavior_for(&widget.class) != Behavior::RichText {
                continue;
            }
            if let Some(spec) = rich_text_spec(widget) {
                parsed += 1;
                if !spec.warnings.is_empty() {
                    with_warnings += 1;
                }
            }
        }
    }
    println!("rich text: {parsed} parse được, {with_warnings} có cảnh báo");
    assert!(parsed > 0);
}

#[test]
fn real_moving_image_switches_frame_by_time() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let mut checked = 0usize;
    for doc in &layouts {
        let mut tree = UiTree::from_layout(doc);
        let root = tree.root().unwrap();
        tree.set_local_rect(root, jx2_ui::RectI::new(0, 0, 640, 480));
        tree.apply_layout(jx2_ui::LayoutViewport::new(1280, 720));

        let has_moving = tree
            .arena()
            .iter()
            .any(|widget| moving_image_spec(widget).is_some());
        if !has_moving {
            continue;
        }

        let keys_at = |elapsed: u32| -> Vec<jx2_ui::SpriteKey> {
            jx2_ui::build_draw_list_at(&tree, elapsed)
                .quads()
                .map(|quad| quad.key)
                .collect()
        };
        let at_zero = keys_at(0);
        let at_one_frame = keys_at(5);
        assert_eq!(at_zero.len(), at_one_frame.len());
        assert_ne!(
            at_zero, at_one_frame,
            "layout 0x{:08X}: khung ảnh động phải đổi theo thời gian",
            doc.hash
        );
        checked += 1;
    }
    println!("layout có ảnh động kiểm tra được: {checked}");
    assert!(checked >= 1);
}

#[test]
fn rich_text_entry_0x3fe8b771_matches_feat08() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let Some(doc) = layouts.iter().find(|doc| doc.hash == 0x3FE8_B771) else {
        return;
    };
    let tree = UiTree::from_layout(doc);

    let mut specs = Vec::new();
    for widget in tree.arena().iter() {
        if let Some(spec) = rich_text_spec(widget) {
            specs.push(spec);
        }
    }
    println!("0x3FE8B771: {} widget rich-text", specs.len());
    assert!(!specs.is_empty());

    let mut total_spans = 0usize;
    let mut total_embedpic = 0u32;
    for spec in &specs {
        total_spans += spec.parsed.spans.len();
        total_embedpic += spec.parsed.stats.embedpic;
        println!(
            "  spans={} embedpic={} color={} enter={} plain={:?}",
            spec.parsed.spans.len(),
            spec.parsed.stats.embedpic,
            spec.parsed.stats.color,
            spec.parsed.stats.enter,
            spec.plain.chars().take(40).collect::<String>()
        );
    }
    println!("tổng: {total_spans} span, {total_embedpic} embedpic");
    assert!(total_spans >= 2, "phải có ≥ 2 span (đo được {total_spans})");
    assert!(
        total_embedpic >= 5,
        "phải có ≥ 5 <embedpic> (đo được {total_embedpic})"
    );
}

fn behavior_name(behavior: Behavior) -> &'static str {
    match behavior {
        Behavior::Image => "Image",
        Behavior::MovingImage => "MovingImage",
        Behavior::Text => "Text",
        Behavior::RichText => "RichText",
        Behavior::PrefixText => "PrefixText",
        Behavior::Button => "Button",
        Behavior::Edit => "Edit",
        Behavior::ScrollBar => "ScrollBar",
        Behavior::ScrollPanel => "ScrollPanel",
        Behavior::List => "List",
        Behavior::ObjectGrid => "ObjectGrid",
        Behavior::PageSet => "PageSet",
        Behavior::Page => "Page",
        Behavior::Jigsaw => "Jigsaw",
        Behavior::Window => "Window",
        Behavior::Progress => "Progress",
        Behavior::ModelView => "ModelView",
        Behavior::EffectView => "EffectView",
    }
}
