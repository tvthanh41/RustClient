//! Kiểm thử parser layout DawnUI trên dữ liệu tổng hợp (mọi edge case E1..E10
//! trong `docs/tasks/FEAT-10/RE-FINDINGS.md` §6.8).

use std::sync::Arc;

use jx2_ui::{parse_layout, LayoutWarning, RawValue, WndClass};

fn parse(text: &str) -> jx2_ui::LayoutDoc {
    parse_layout(text.as_bytes(), 0xDEAD_BEEF)
}

#[test]
fn parses_basic_sections_and_classes() {
    let doc = parse(
        "[Main]\n\
         ._WndType=WndImage\n\
         Left=1\n\
         Top=56\n\
         Width=232\n\
         Height=391\n\
         Image=\\UImage\\第三版\\t通用\\t图素\\x小面版底图.spr\n\
         Trans=0\n\
         UseLayout=1\n\
         \n\
         [BtnClose]\n\
         ._WndType=WndButton\n\
         ._Parent=Main\n\
         Left=207\n",
    );

    assert_eq!(doc.sections.len(), 2);
    assert_eq!(doc.sections[0].name.as_ref(), "Main");
    assert_eq!(doc.sections[0].class, WndClass::WndImage);
    assert!(doc.sections[0].type_declared);
    assert_eq!(doc.sections[0].get_i32("Left"), Some(1));
    assert_eq!(doc.sections[0].get_i32("Height"), Some(391));
    assert_eq!(doc.sections[0].get_bool("UseLayout"), Some(true));

    assert_eq!(doc.sections[1].class, WndClass::WndButton);
    assert_eq!(doc.sections[1].parent.as_deref(), Some("Main"));
    assert_eq!(doc.sections[1].parent_index, Some(0));

    assert_eq!(doc.root, Some(0));
    let stats = doc.stats();
    assert_eq!(stats.sections, 2);
    assert_eq!(stats.typed, 2);
    assert_eq!(stats.linked_parents, 1);
    assert_eq!(stats.max_depth, 2);
}

#[test]
fn missing_type_defaults_to_window() {
    // Dữ liệu thật: 202 file có [Main], chỉ 175 có cả ._WndType.
    let doc = parse("[Main]\nLeft=1\nWidth=10\n");
    assert_eq!(doc.sections[0].class, WndClass::WndWindow);
    assert!(!doc.sections[0].type_declared);
    assert_eq!(doc.stats().typed, 0);
}

#[test]
fn hash_prefixed_keys_are_disabled() {
    let doc = parse("[Main]\n#Left=10\n#$Text=hidden\n#Image=x.spr\nLeft=5\n");
    let section = &doc.sections[0];
    assert!(section.explicit.contains("Left"));
    assert!(!section.explicit.contains("#Left"));
    // Khoá bị vô hiệu không ghi đè giá trị thật.
    assert_eq!(section.get_i32("Left"), Some(5));
    assert!(!section.explicit.contains("$Text"));
    assert!(!section.explicit.contains("Image"));
}

#[test]
fn semicolon_comment_is_stripped_for_plain_keys() {
    // Edge case E8: chú thích dán sau giá trị, có tab.
    let doc = parse("[Main]\nMoveable=0\t;Không cho kéo chuột\n");
    let section = &doc.sections[0];
    assert_eq!(section.get_i32("Moveable"), Some(0));
    assert_eq!(
        section.get_text("Moveable").as_deref(),
        Some("0"),
        "giá trị phải được cắt tại dấu ';' đầu tiên"
    );
}

#[test]
fn semicolon_is_kept_inside_text_keys() {
    let doc = parse("[Main]\n$Text=a;b;c\nScript=Open(\"help\", \"x;y\")\n");
    let section = &doc.sections[0];
    assert_eq!(section.get_text("$Text").as_deref(), Some("a;b;c"));
    assert_eq!(
        section.get_text("Script").as_deref(),
        Some("Open(\"help\", \"x;y\")")
    );
}

#[test]
fn typo_keys_are_retained() {
    // Edge case E1: dữ liệu thật có 'Heigh=23' (31 lần).
    let doc = parse("[Book]\nHeigh=23\nHeight=25\n");
    let section = &doc.sections[0];
    assert_eq!(section.get_i32("Heigh"), Some(23));
    assert_eq!(section.get_i32("Height"), Some(25));
    assert_eq!(
        section.get_i32("heigh"),
        Some(23),
        "tra cứu không phân biệt hoa thường"
    );
}

#[test]
fn malformed_type_is_warned_and_preserved() {
    // Edge case E2: dữ liệu thật có '._WndType=Left=550'.
    let doc = parse("[X]\n._WndType=Left=550\n");
    match &doc.sections[0].class {
        WndClass::Unknown(raw) => assert_eq!(raw.as_ref(), "Left=550"),
        other => panic!("phải là Unknown, nhận {other:?}"),
    }
    assert!(doc
        .warnings
        .iter()
        .any(|warning| matches!(warning, LayoutWarning::MalformedType { .. })));
}

#[test]
fn empty_type_is_warned() {
    let doc = parse("[X]\n._WndType=\n");
    assert_eq!(doc.sections[0].class, WndClass::WndWindow);
    assert!(doc.sections[0].type_declared);
    assert!(doc
        .warnings
        .iter()
        .any(|warning| matches!(warning, LayoutWarning::EmptyType { .. })));
}

#[test]
fn unknown_class_is_preserved_with_warning() {
    let doc = parse("[X]\n._WndType=WndSomethingNew\n");
    assert_eq!(
        doc.sections[0].class,
        WndClass::Unknown(Arc::from("WndSomethingNew"))
    );
    assert!(doc
        .warnings
        .iter()
        .any(|warning| matches!(warning, LayoutWarning::UnknownType { .. })));
}

#[test]
fn class_lookup_is_case_insensitive() {
    let doc = parse("[X]\n._WndType=wndlabeledbtn\n[Y]\n._WndType=WNDLABELEDBUTTON\n");
    assert_eq!(doc.sections[0].class, WndClass::WndLabeledBtn);
    assert_eq!(doc.sections[1].class, WndClass::WndLabeledButton);
}

#[test]
fn sections_without_parent_attach_to_main() {
    // 27 file thật có [Main] mà control con không khai báo ._Parent.
    let doc = parse("[Main]\n._WndType=WndWindow\n[BtnClose]\n._WndType=WndButton\n[Title]\n._WndType=WndText\n");
    assert_eq!(doc.sections[1].parent_index, Some(0));
    assert!(doc.sections[1].implicit_parent);
    assert_eq!(doc.sections[2].parent_index, Some(0));
    assert_eq!(doc.roots().collect::<Vec<_>>(), vec![0]);
    assert_eq!(doc.stats().linked_parents, 0);
    assert_eq!(doc.stats().implicit_parents, 2);
}

#[test]
fn parent_can_be_declared_after_child() {
    // Edge case E4: section con khai báo trước section cha.
    let doc = parse("[Child]\n._WndType=WndText\n._Parent=Parent\n[Parent]\n._WndType=WndWindow\n");
    assert_eq!(doc.sections[0].parent_index, Some(1));
    assert_eq!(doc.root, Some(1));
}

#[test]
fn parent_not_found_is_warned() {
    let doc = parse("[Child]\n._Parent=Ghost\n");
    assert_eq!(doc.sections[0].parent_index, None);
    assert!(doc.warnings.iter().any(|warning| matches!(
        warning,
        LayoutWarning::ParentNotFound { parent, .. } if parent == "Ghost"
    )));
}

#[test]
fn parent_cycle_is_broken() {
    let doc = parse(
        "[A]\n._Parent=B\n\
         [B]\n._Parent=A\n",
    );
    assert!(doc
        .warnings
        .iter()
        .any(|warning| matches!(warning, LayoutWarning::ParentCycle { .. })));
    // Không được treo khi tính thống kê (stats có lan dọc cây).
    let stats = doc.stats();
    assert!(stats.max_depth <= 2);
    assert!(doc.roots().count() >= 1);
}

#[test]
fn self_parent_is_warned() {
    let doc = parse("[A]\n._Parent=A\n");
    assert_eq!(doc.sections[0].parent_index, None);
    assert!(doc
        .warnings
        .iter()
        .any(|warning| matches!(warning, LayoutWarning::ParentCycle { .. })));
}

#[test]
fn prototype_inherits_and_child_overrides() {
    let doc = parse(
        "[ImgKeyBack_0]\n\
         ._WndType=WndButton\n\
         Width=209\n\
         Height=34\n\
         Image=back.spr\n\
         Frame=0\n\
         \n\
         [ImgKeyBack_1]\n\
         ._WndType=WndButton\n\
         ._prototype=ImgKeyBack_0\n\
         Left=10\n\
         Image=override.spr\n",
    );

    let child = &doc.sections[1];
    assert_eq!(child.prototype.as_deref(), Some("ImgKeyBack_0"));
    let resolved = child.resolved.as_ref().expect("phải có props đã resolve");

    // Kế thừa khoá không khai báo.
    assert_eq!(resolved.get_i32("Width"), Some(209));
    assert_eq!(resolved.get_i32("Height"), Some(34));
    assert_eq!(resolved.get_i32("Frame"), Some(0));
    // Giá trị khai báo trực tiếp thắng prototype.
    assert_eq!(resolved.get_text("Image").as_deref(), Some("override.spr"));
    assert_eq!(resolved.get_i32("Left"), Some(10));
    // Khoá nội bộ không bị kế thừa.
    assert!(!resolved.contains("._WndType"));
    assert!(!resolved.contains("._prototype"));
    // Lớp của con giữ nguyên.
    assert_eq!(child.class, WndClass::WndButton);
}

#[test]
fn prototype_chain_is_resolved() {
    let doc = parse(
        "[A]\nWidth=1\nColor=1,2,3\n\
         [B]\n._prototype=A\nHeight=2\n\
         [C]\n._prototype=B\nLeft=3\n",
    );
    let c = &doc.sections[2];
    let props = c.props();
    assert_eq!(props.get_i32("Width"), Some(1));
    assert_eq!(props.get_i32("Height"), Some(2));
    assert_eq!(props.get_i32("Left"), Some(3));
    assert_eq!(props.get_color("Color"), Some([1, 2, 3]));
}

#[test]
fn prototype_missing_and_cycle_are_warned() {
    let doc = parse("[A]\n._prototype=Ghost\n");
    assert!(doc
        .warnings
        .iter()
        .any(|warning| matches!(warning, LayoutWarning::PrototypeNotFound { .. })));

    let doc = parse("[A]\n._prototype=B\n[B]\n._prototype=A\n");
    assert!(doc
        .warnings
        .iter()
        .any(|warning| matches!(warning, LayoutWarning::PrototypeCycle { .. })));
}

#[test]
fn duplicate_section_is_warned() {
    let doc = parse("[Main]\nLeft=1\n[Main]\nLeft=2\n");
    assert_eq!(doc.sections.len(), 2);
    assert_eq!(doc.index_of("Main"), Some(0), "tra cứu lấy section đầu");
    assert!(doc
        .warnings
        .iter()
        .any(|warning| matches!(warning, LayoutWarning::DuplicateSection { .. })));
}

#[test]
fn negative_numbers_and_csv_variants() {
    let doc = parse(
        "[X]\nLeft=-3\nTop=-13\n\
         LayOut_Padding=30,30,30,5\n\
         LayOut_Margin=0,2\n\
         One=7\n",
    );
    let section = &doc.sections[0];
    assert_eq!(section.get_i32("Left"), Some(-3));
    assert_eq!(section.get_i32("Top"), Some(-13));
    assert_eq!(
        section.props().get_csv("LayOut_Padding"),
        Some(vec![30, 30, 30, 5])
    );
    assert_eq!(section.props().get_csv("LayOut_Margin"), Some(vec![0, 2]));
    assert_eq!(section.props().get_csv("One"), Some(vec![7]));
}

#[test]
fn color_forms_and_clamping() {
    let doc = parse("[X]\nA=255,255,255\nB=255\nC=300,-5,10\n");
    let section = &doc.sections[0];
    assert_eq!(section.props().get_color("A"), Some([255, 255, 255]));
    assert_eq!(section.props().get_color("B"), Some([255, 255, 255]));
    assert_eq!(section.props().get_color("C"), Some([255, 0, 10]));
}

#[test]
fn crlf_and_bom_are_handled() {
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(b"[Main]\r\nLeft=1\r\n$Text=x\r\n");
    let doc = parse_layout(&bytes, 1);
    assert_eq!(doc.sections.len(), 1);
    assert_eq!(doc.sections[0].class, WndClass::WndWindow);
    assert_eq!(doc.sections[0].get_i32("Left"), Some(1));
    assert_eq!(doc.sections[0].get_text("$Text").as_deref(), Some("x"));
}

#[test]
fn empty_and_garbage_input_does_not_panic() {
    for text in ["", "\n\n", "không có gì ở đây\n", "[]\n", "=5\n"] {
        let doc = parse(text);
        assert!(doc.sections.is_empty() || doc.sections[0].name.as_ref() != "");
        assert!(doc.root.is_none() || doc.root.unwrap() < doc.sections.len());
    }
}

#[test]
fn display_text_keeps_surrounding_spaces() {
    // Dữ liệu thật: 77 giá trị có space đầu, 156 có space cuối (đo trên ui.pak).
    let doc = parse("[X]\n$PrefixText=Tên: \n$Text= Kiếm \nPlain= 7 \n");
    let section = &doc.sections[0];
    assert_eq!(section.get_text("$PrefixText").as_deref(), Some("Tên: "));
    assert_eq!(section.get_text("$Text").as_deref(), Some(" Kiếm "));
    assert_eq!(
        section.get_text("Plain").as_deref(),
        Some("7"),
        "khoá không phải chuỗi hiển thị vẫn được trim"
    );
}

#[test]
fn display_text_with_crlf_drops_line_ending_only() {
    let doc = parse("[X]\r\n$Text=abc \r\n");
    assert_eq!(doc.sections[0].get_text("$Text").as_deref(), Some("abc "));
}

#[test]
fn text_keys_are_decoded_from_tcvn3() {
    // Bảng TCVN3 của FEAT-08: mã hoá rồi parse lại phải ra đúng chuỗi Unicode.
    let original = "Ta là nội dung chính";
    let encoded = jx2_text::utf8_to_tcvn3(original, jx2_text::TcvnEncodeMode::Strict)
        .expect("chuỗi thật từ ui.pak phải mã hoá được TCVN3");
    let mut file = Vec::new();
    file.extend_from_slice(b"[X]\n$Text=");
    file.extend_from_slice(encoded.as_ref());
    file.extend_from_slice(b"\n");
    let doc = parse_layout(&file, 2);
    assert_eq!(
        doc.sections[0].get_text("$Text").as_deref(),
        Some(original),
        "chuỗi TCVN3 trong $Text phải được giải mã"
    );
}

#[test]
fn raw_bytes_are_preserved_for_asset_paths() {
    // Đường dẫn GBK phải giữ nguyên byte để băm đúng.
    let path = "\\UImage\\第三版\\t通用\\t图素\\x.spr";
    let gbk = jx2_text::utf8_to_gbk(path).expect("đường dẫn tài nguyên phải mã hoá được GBK");
    let mut file = Vec::new();
    file.extend_from_slice(b"[X]\nImage=");
    file.extend_from_slice(&gbk);
    file.extend_from_slice(b"\n");
    let doc = parse_layout(&file, 3);
    let raw = doc.sections[0].props().get_bytes("Image").unwrap();
    assert_eq!(raw, gbk.as_slice());
    let expected = jx2_vfs::hash_bytes(&gbk);
    assert_eq!(jx2_vfs::hash_bytes(raw), expected);
}

#[test]
fn property_bag_keeps_order_and_updates_duplicates() {
    let doc = parse("[X]\nA=1\nB=2\nA=3\n");
    let section = &doc.sections[0];
    let keys: Vec<&str> = section.explicit.iter().map(|e| e.key.as_ref()).collect();
    assert_eq!(keys, vec!["A", "B"]);
    assert_eq!(section.get_i32("A"), Some(3), "khoá trùng lấy giá trị cuối");
    assert_eq!(section.explicit.len(), 2);
}

#[test]
fn values_are_typed_raw_or_text() {
    let doc = parse("[X]\n$Text=abc\nPlain=1\n");
    let section = &doc.sections[0];
    assert!(matches!(
        section.explicit.get("$Text"),
        Some(RawValue::Text(_))
    ));
    assert!(matches!(
        section.explicit.get("Plain"),
        Some(RawValue::Raw(_))
    ));
}

#[test]
fn children_of_returns_direct_children_in_file_order() {
    let doc = parse(
        "[Main]\n\
         [A]\n._Parent=Main\n\
         [B]\n._Parent=Main\n\
         [C]\n._Parent=A\n",
    );
    let children: Vec<usize> = doc.children_of(0).collect();
    assert_eq!(children, vec![1, 2]);
    assert_eq!(doc.children_of(1).collect::<Vec<_>>(), vec![3]);
    assert_eq!(doc.children_of(2).count(), 0);
}

#[test]
fn property_bag_case_insensitive_lookup_covers_stack_boundary_and_heap_fallback() {
    let mut bag = jx2_ui::PropertyBag::new();
    let key_64 = format!("K{}", "aB".repeat(31) + "c");
    assert_eq!(key_64.len(), 64);
    let key_65 = format!("L{}", "xY".repeat(32));
    assert_eq!(key_65.len(), 65);

    bag.insert("Image", RawValue::raw(b"panel.spr".to_vec()));
    bag.insert(key_64.as_str(), RawValue::text("at_64"));
    bag.insert(key_65.as_str(), RawValue::text("at_65"));

    assert_eq!(bag.get_bytes("image"), Some(b"panel.spr".as_slice()));
    assert_eq!(bag.get_bytes("IMAGE"), Some(b"panel.spr".as_slice()));
    assert_eq!(
        bag.get_text(&key_64.to_ascii_uppercase()).as_deref(),
        Some("at_64")
    );
    assert_eq!(
        bag.get_text(&key_64.to_ascii_lowercase()).as_deref(),
        Some("at_64")
    );
    assert_eq!(
        bag.get_text(&key_65.to_ascii_uppercase()).as_deref(),
        Some("at_65")
    );
    assert_eq!(
        bag.get_text(&key_65.to_ascii_lowercase()).as_deref(),
        Some("at_65")
    );
    assert!(bag.get("MISSING_KEY").is_none());
}
