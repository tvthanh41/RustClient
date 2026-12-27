//! Kiểm thử parser trên **dữ liệu thật** `data\ui.pak` của client 2021.
//!
//! Số đo kỳ vọng lấy từ `docs/tasks/FEAT-10/RE-FINDINGS.md` §6 (nghiên cứu trực tiếp
//! trên gói PAK). Test tự bỏ qua khi không thấy thư mục client.

use std::path::{Path, PathBuf};

use jx2_ui::{load_all_layouts_from_pak, load_layout_from_pak, summarize, WndClass};
use jx2_vfs::PakArchive;

const CLIENT_DATA_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data";

fn ui_pak_path() -> PathBuf {
    Path::new(CLIENT_DATA_DIR).join("ui.pak")
}

fn open_ui_pak() -> Option<PakArchive> {
    let path = ui_pak_path();
    if !path.exists() {
        eprintln!("Bỏ qua test vì không thấy {}", path.display());
        return None;
    }
    Some(PakArchive::open(&path).expect("phải mở được ui.pak"))
}

#[test]
fn ui_pak_entry_count_is_491() {
    let Some(pak) = open_ui_pak() else { return };
    assert_eq!(pak.header().file_count, 491, "số entry đo được của ui.pak");
    assert_eq!(pak.entries().len(), 491);
}

#[test]
fn layout_inventory_matches_measured_counts() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    assert!(layouts.len() >= 221, "phải nạp ít nhất 221 layout");
    assert_eq!(summarize(&layouts).severe_warnings, 0);
    for doc in &layouts {
        assert!(
            doc.root.is_some(),
            "layout 0x{:08X} không có section gốc",
            doc.hash
        );
    }

    let typed_layouts: Vec<_> = layouts
        .iter()
        .filter(|d| d.stats().typed > 0)
        .cloned()
        .collect();
    let stats = summarize(&typed_layouts);

    println!("thống kê corpus typed: {stats:?}");

    // Số đo **chốt lại từ parser** (xem đính chính trong Task-10-01 §6).
    assert_eq!(stats.layouts, 221, "số entry là layout typed");
    assert_eq!(stats.sections, 5657, "tổng số section của 221 layout");
    assert_eq!(stats.typed, 3705, "số section khai báo ._WndType");
    assert_eq!(stats.prototypes, 24, "số section dùng ._prototype");
    assert_eq!(stats.linked_parents, 1104, "số cha do ._Parent chỉ định");
    assert_eq!(
        stats.implicit_parents, 3665,
        "số section suy ra cha là [Main]"
    );
    assert_eq!(stats.max_depth, 7, "độ sâu cây lớn nhất");
    assert_eq!(stats.severe_warnings, 0, "không có cảnh báo nghiêm trọng");

    // Phân loại cảnh báo đo được trên dữ liệu thật.
    let mut duplicates = 0;
    let mut empty_types = 0;
    let mut parent_not_found = 0;
    for doc in &typed_layouts {
        for warning in &doc.warnings {
            match warning {
                jx2_ui::LayoutWarning::DuplicateSection { .. } => duplicates += 1,
                jx2_ui::LayoutWarning::EmptyType { .. } => empty_types += 1,
                jx2_ui::LayoutWarning::ParentNotFound { .. } => parent_not_found += 1,
                other => panic!("cảnh báo lạ trong dữ liệu thật: {other}"),
            }
        }
    }
    assert_eq!(duplicates, 3, "3 section trùng tên");
    assert_eq!(empty_types, 1, "1 section có ._WndType rỗng");
    assert_eq!(
        parent_not_found, 32,
        "32 ._Parent trỏ tới section không tồn tại"
    );

    // Không có chu trình cha trong dữ liệu thật.
    let parent_cycles: usize = typed_layouts
        .iter()
        .flat_map(|doc| doc.warnings.iter())
        .filter(|warning| matches!(warning, jx2_ui::LayoutWarning::ParentCycle { .. }))
        .count();
    assert_eq!(parent_cycles, 0, "dữ liệu thật không có chu trình ._Parent");
}

#[test]
fn parse_specific_window_layout() {
    let Some(pak) = open_ui_pak() else { return };
    // Entry "Lucky enhance" — mẫu có [Main] thiếu ._WndType + nhiều ._Parent.
    let doc = load_layout_from_pak(&pak, 0x002F_184F).expect("phải đọc được entry");

    let main = doc.section("Main").expect("phải có section [Main]");
    assert_eq!(
        main.class,
        WndClass::WndWindow,
        "root thiếu type ⇒ WndWindow"
    );
    assert!(!main.type_declared);
    assert_eq!(main.get_i32("Left"), Some(1));
    assert_eq!(main.get_i32("Top"), Some(56));
    assert_eq!(main.get_i32("Width"), Some(232));
    assert_eq!(main.get_i32("Height"), Some(391));

    let img_back = doc.section("ImgBack").expect("phải có [ImgBack]");
    assert_eq!(img_back.class, WndClass::WndImage);
    // File này không khai báo `._Parent` cho control con ⇒ cha được suy ra là [Main].
    assert_eq!(img_back.parent, None);
    assert!(img_back.implicit_parent);
    assert_eq!(img_back.parent_index, doc.index_of("Main"));
    assert_eq!(img_back.get_i32("Left"), Some(5));
    assert_eq!(img_back.get_i32("Height"), Some(352));

    // Đường dẫn sprite giữ byte gốc (GBK) và có thể băm để tra cứu PAK.
    let image = img_back.props().get_bytes("Image").expect("có Image=");
    assert!(image.starts_with(b"\\UImage\\"));
    let decoded = img_back.get_text("Image").unwrap();
    assert!(
        decoded.contains("第三版"),
        "đường dẫn phải chứa tên thư mục Trung"
    );
    assert!(jx2_vfs::hash_bytes(image) != 0);

    let confirm = doc.section("Confirm").expect("phải có [Confirm]");
    assert_eq!(confirm.class, WndClass::WndLabeledBtn);
    assert_eq!(confirm.get_text("$Label").as_deref(), Some("go"));
    assert_eq!(confirm.get_color("Color"), Some([255, 255, 255]));

    println!("layout 0x002F184F: {:?}", doc.stats());
}

#[test]
fn mixed_encoding_entry_decodes_display_text() {
    let Some(pak) = open_ui_pak() else { return };
    // Entry trộn GBK (đường dẫn) + TCVN3 (chữ Việt) — FEAT-08 §1.
    let doc = load_layout_from_pak(&pak, 0x3FE8_B771).expect("phải đọc được entry");

    let mut found = false;
    for section in &doc.sections {
        if let Some(text) = section.get_text("$Text") {
            if text.contains("Ta là nội dung chính") {
                found = true;
                assert!(text.contains("<enter/>"), "phải giữ nguyên tag rich-text");
            }
        }
        if let Some(image) = section.get_text("Image") {
            if image.contains("第三版") {
                // Khoá Image là Raw: byte gốc phải là GBK hợp lệ.
                let raw = section.props().get_bytes("Image").unwrap();
                assert!(jx2_text::is_valid_gbk(raw), "Image phải là GBK hợp lệ");
            }
        }
    }
    assert!(
        found,
        "entry 0x3FE8B771 phải có chuỗi 'Ta là nội dung chính'"
    );
}

#[test]
fn asset_hash_from_layout_resolves_in_asset_paks() {
    let Some(pak) = open_ui_pak() else { return };
    let doc = load_layout_from_pak(&pak, 0x3FE8_B771).expect("phải đọc được entry");

    // Lấy một khoá Image thật (đường dẫn GBK trong layout).
    let image = doc
        .sections
        .iter()
        .find_map(|section| {
            section
                .props()
                .get_bytes("Image")
                .map(|bytes| (bytes.to_vec(), section))
        })
        .expect("entry 0x3FE8B771 phải có Image=");
    let (raw, owner) = image;
    let hash = jx2_vfs::hash_bytes(&raw);

    let data_dir = Path::new(CLIENT_DATA_DIR);
    let mut matched: Vec<&str> = Vec::new();
    for name in ["uimage.pak", "image.pak", "resource.pak"] {
        let path = data_dir.join(name);
        if !path.exists() {
            continue;
        }
        let asset_pak = PakArchive::open(&path).expect("mở được gói tài nguyên");
        if asset_pak.contains_hash(hash) {
            matched.push(name);
        }
    }
    println!(
        "Image {:?} -> hash 0x{hash:08X} khớp gói: {matched:?}",
        owner.get_text("Image").unwrap_or_default()
    );
    assert!(
        !matched.is_empty(),
        "hash đường dẫn sprite phải tồn tại trong gói tài nguyên thật (hash 0x{hash:08X})"
    );
}

#[test]
fn prototype_invariants_hold_on_real_data() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);

    let mut checked = 0usize;
    for doc in &layouts {
        for section in &doc.sections {
            let Some(prototype) = section.prototype.as_deref() else {
                continue;
            };
            checked += 1;
            let prototype_section = doc
                .section(prototype)
                .unwrap_or_else(|| panic!("prototype {prototype:?} phải tồn tại"));
            let resolved = section
                .resolved
                .as_ref()
                .expect("section có ._prototype phải có props đã resolve");

            // Mọi khoá khai báo trực tiếp phải giữ đúng giá trị trong props đã resolve.
            for entry in section.explicit.iter() {
                let key = entry.key.to_ascii_lowercase();
                if matches!(key.as_str(), "._wndtype" | "._parent" | "._prototype") {
                    continue;
                }
                assert_eq!(
                    resolved.get(&entry.key),
                    Some(&entry.value),
                    "{}: khoá {:?} bị prototype ghi đè",
                    section.name,
                    entry.key
                );
            }
            // Khoá của prototype không bị con khai báo phải xuất hiện trong props.
            for entry in prototype_section.explicit.iter() {
                let key = entry.key.to_ascii_lowercase();
                if matches!(key.as_str(), "._wndtype" | "._parent" | "._prototype") {
                    continue;
                }
                if !section.explicit.contains(&entry.key) {
                    assert!(
                        resolved.contains(&entry.key),
                        "{}: thiếu khoá {:?} kế thừa từ {}",
                        section.name,
                        entry.key,
                        prototype
                    );
                }
            }
        }
    }
    assert_eq!(checked, 24, "phải kiểm tra đủ 24 section dùng prototype");
}

#[test]
fn all_layouts_parse_without_severe_type_errors() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);

    // ĐÍNH CHÍNH so với bản nháp RE: dữ liệu thật **không** có dòng
    // `._WndType=Left=550`; con số đó là lỗi của script thống kê cũ. Parser vẫn
    // hỗ trợ cú pháp lỗi (test tổng hợp `malformed_type_is_warned_and_preserved`).
    let malformed: usize = layouts
        .iter()
        .flat_map(|doc| doc.warnings.iter())
        .filter(|warning| matches!(warning, jx2_ui::LayoutWarning::MalformedType { .. }))
        .count();
    assert_eq!(malformed, 0, "dữ liệu thật không có ._WndType lỗi cú pháp");

    let unknown_types: usize = layouts
        .iter()
        .flat_map(|doc| doc.warnings.iter())
        .filter(|warning| matches!(warning, jx2_ui::LayoutWarning::UnknownType { .. }))
        .count();
    assert_eq!(
        unknown_types, 0,
        "mọi lớp dùng trong dữ liệu phải nhận diện được (23 giá trị đo được)"
    );
}
