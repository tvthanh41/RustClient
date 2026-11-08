//! Parser định dạng layout DawnUI (INI) — `data\ui.pak`.
//!
//! Đặc tả đầy đủ: `docs/tasks/FEAT-10/RE-FINDINGS.md` §6.
//!
//! ## Quy tắc parse (bắt buộc)
//!
//! 1. Dòng `[Ten]` bắt đầu một widget; tên section giữ nguyên, tra cứu không
//!    phân biệt hoa thường.
//! 2. `._WndType` quyết định lớp; thiếu khoá này ⇒ `WndWindow` mặc định.
//! 3. Tiền tố `#` = khoá bị vô hiệu, bỏ hoàn toàn.
//! 4. Chú thích `;` bị cắt khỏi giá trị, **trừ** các khoá văn bản (`$…`, `Script`,
//!    `Action`, …) vì nội dung có thể chứa dấu `;`.
//! 5. Khoá bắt đầu bằng `$` được giải mã ngay (`jx2_text::decode_mixed`); mọi khoá
//!    khác giữ **byte gốc** (đường dẫn GBK phải được băm đúng byte).
//! 6. `._prototype` kế thừa thuộc tính từ section mẫu; `._Parent` nối quan hệ cha.
//! 7. Parser chạy **hai lượt**: thu thập toàn bộ section rồi mới resolve, nên
//!    `._Parent`/`._prototype` được phép trỏ tới section khai báo phía sau.
//!
//! Mọi bất thường trở thành [`LayoutWarning`], không bao giờ panic.

use std::collections::HashMap;
use std::sync::Arc;

use super::model::{LayoutDoc, PropertyBag, RawValue, WidgetDef, WndClass};
use super::warning::LayoutWarning;

/// Các khoá nội bộ của engine, không được kế thừa qua `._prototype`.
const INTERNAL_KEYS: [&str; 3] = ["._wndtype", "._parent", "._prototype"];

/// Các khoá văn bản có thể chứa dấu `;` nên **không** cắt chú thích.
const TEXT_LIKE_KEYS: [&str; 12] = [
    "script",
    "action",
    "menutext",
    "deactivemenutext",
    "detail",
    "formatname",
    "formatstring_id1",
    "formatstring_id2",
    "text",
    "tip",
    "title",
    "url",
];

fn is_internal_key(key: &str) -> bool {
    INTERNAL_KEYS.contains(&key.to_ascii_lowercase().as_str())
}

fn keeps_semicolons(key: &str) -> bool {
    key.starts_with('$') || TEXT_LIKE_KEYS.contains(&key.to_ascii_lowercase().as_str())
}

fn trim_ascii(bytes: &[u8]) -> &[u8] {
    let mut start = 0;
    let mut end = bytes.len();
    while start < end && bytes[start].is_ascii_whitespace() {
        start += 1;
    }
    while end > start && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    &bytes[start..end]
}

/// Chỉ bỏ khoảng trắng **đầu dòng** và CR/LF cuối dòng, giữ space cuối giá trị.
fn trim_line_prefix(bytes: &[u8]) -> &[u8] {
    let mut start = 0;
    let mut end = bytes.len();
    while start < end && bytes[start].is_ascii_whitespace() {
        start += 1;
    }
    while end > start && matches!(bytes[end - 1], b'\r' | b'\n') {
        end -= 1;
    }
    &bytes[start..end]
}

/// Chỉ bỏ CR/LF ở cuối — dùng cho giá trị chuỗi hiển thị (`$…`).
///
/// Dữ liệu thật có 77 giá trị bắt đầu bằng space và 156 giá trị kết thúc bằng space
/// (ví dụ `$PrefixText=Tên: `); những space này là một phần nội dung nên phải giữ.
fn trim_line_ending(bytes: &[u8]) -> &[u8] {
    let mut end = bytes.len();
    while end > 0 && matches!(bytes[end - 1], b'\r' | b'\n') {
        end -= 1;
    }
    &bytes[..end]
}

fn decode_display(bytes: &[u8]) -> Arc<str> {
    let decoded = jx2_text::decode_mixed(bytes, jx2_text::MixedPolicy::LineLevel);
    Arc::from(decoded.text)
}

fn decode_name(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_string()
}

/// Parse một file layout. `hash` là mã băm entry trong PAK (định danh duy nhất
/// vì định dạng PAK không lưu tên tệp).
///
/// Hàm không trả `Result`: dữ liệu sai chỉ sinh [`LayoutWarning`].
pub fn parse_layout(bytes: &[u8], hash: u32) -> LayoutDoc {
    let mut doc = LayoutDoc::new(hash);

    // Bỏ BOM UTF-8 nếu có.
    let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);

    let mut current: Option<usize> = None;
    let mut name_to_index: HashMap<String, usize> = HashMap::new();

    for (line_index, raw_line) in body.split(|byte| *byte == b'\n').enumerate() {
        let line_no = (line_index + 1) as u32;
        let line = trim_line_prefix(raw_line);

        if line.is_empty() || line.starts_with(b";") || line.starts_with(b"//") {
            continue;
        }

        // Section header.
        if line.starts_with(b"[") && line.ends_with(b"]") && line.len() >= 2 {
            let name_bytes = trim_ascii(&line[1..line.len() - 1]);
            if name_bytes.is_empty() {
                doc.warnings
                    .push(LayoutWarning::EmptySectionName { line: line_no });
                continue;
            }
            let name: Arc<str> = Arc::from(decode_name(name_bytes));
            let lowered = name.to_ascii_lowercase();
            if let Some(&existing) = name_to_index.get(&lowered) {
                // Giữ section đầu cho tra cứu cha, vẫn thêm section mới vào danh sách.
                doc.warnings.push(LayoutWarning::DuplicateSection {
                    name: existing.to_string(),
                    line: line_no,
                });
            }
            let index = doc.sections.len();
            name_to_index.entry(lowered).or_insert(index);
            doc.sections.push(WidgetDef {
                name,
                class: WndClass::WndWindow,
                type_declared: false,
                parent: None,
                prototype: None,
                explicit: PropertyBag::new(),
                resolved: None,
                parent_index: None,
                implicit_parent: false,
            });
            current = Some(index);
            continue;
        }

        let Some(equals_at) = line.iter().position(|byte| *byte == b'=') else {
            // Dòng không phải section, không phải khoá: bỏ qua (dữ liệu thật có
            // dòng ghi chú không dấu ';', ví dụ các dòng trống trang trí).
            continue;
        };

        let Some(section_index) = current else {
            // Khoá nằm ngoài section nào — bỏ qua an toàn.
            continue;
        };

        let key_bytes = trim_ascii(&line[..equals_at]);
        if key_bytes.is_empty() {
            doc.warnings.push(LayoutWarning::EmptyKey { line: line_no });
            continue;
        }
        let key = String::from_utf8_lossy(key_bytes).to_string();

        // Khoá bị vô hiệu bằng '#' — bỏ hoàn toàn.
        if key.starts_with('#') {
            continue;
        }

        let mut value_bytes = &line[equals_at + 1..];
        if !keeps_semicolons(&key) {
            if let Some(semicolon) = value_bytes.iter().position(|byte| *byte == b';') {
                value_bytes = &value_bytes[..semicolon];
            }
        }
        // Chuỗi hiển thị (`$…`) giữ nguyên khoảng trắng; khoá khác được trim.
        let value_bytes = if key.starts_with('$') {
            trim_line_ending(value_bytes)
        } else {
            trim_ascii(value_bytes)
        };

        let lowered_key = key.to_ascii_lowercase();
        let value = if key.starts_with('$') {
            RawValue::Text(decode_display(value_bytes))
        } else {
            RawValue::Raw(value_bytes.to_vec().into_boxed_slice())
        };

        let section = &mut doc.sections[section_index];
        match lowered_key.as_str() {
            "._wndtype" => {
                let raw = String::from_utf8_lossy(value_bytes).trim().to_string();
                if raw.is_empty() {
                    section.class = WndClass::WndWindow;
                    section.type_declared = true;
                    let name = section.name.to_string();
                    doc.warnings
                        .push(LayoutWarning::EmptyType { section: name });
                } else if raw.contains('=') {
                    section.class = WndClass::Unknown(Arc::from(raw.as_str()));
                    section.type_declared = true;
                    let name = section.name.to_string();
                    doc.warnings
                        .push(LayoutWarning::MalformedType { section: name, raw });
                } else {
                    let class = WndClass::from_name(&raw);
                    if !class.is_known() {
                        let name = section.name.to_string();
                        doc.warnings.push(LayoutWarning::UnknownType {
                            section: name,
                            raw: raw.clone(),
                            class: class.clone(),
                        });
                    }
                    section.class = class;
                    section.type_declared = true;
                }
            }
            "._parent" => {
                let raw = String::from_utf8_lossy(value_bytes).trim().to_string();
                section.parent = if raw.is_empty() {
                    None
                } else {
                    Some(Arc::from(raw.as_str()))
                };
            }
            "._prototype" => {
                let raw = String::from_utf8_lossy(value_bytes).trim().to_string();
                section.prototype = if raw.is_empty() {
                    None
                } else {
                    Some(Arc::from(raw.as_str()))
                };
            }
            _ => {}
        }

        section.explicit.insert(key, value);
    }

    resolve_prototypes(&mut doc);
    resolve_parents(&mut doc);

    doc.root = doc.index_of("Main").or_else(|| doc.roots().next());
    doc
}

/// Áp `._prototype`: thuộc tính của section mẫu trở thành nền, giá trị khai báo
/// trực tiếp trong section thắng.
fn resolve_prototypes(doc: &mut LayoutDoc) {
    let count = doc.sections.len();
    if count == 0 {
        return;
    }

    let mut name_to_index: HashMap<String, usize> = HashMap::new();
    for (index, section) in doc.sections.iter().enumerate() {
        name_to_index
            .entry(section.name.to_ascii_lowercase())
            .or_insert(index);
    }

    // Liên kết prototype đã kiểm tra tồn tại.
    let mut links: Vec<Option<usize>> = vec![None; count];
    let mut warnings: Vec<LayoutWarning> = Vec::new();
    for (index, section) in doc.sections.iter().enumerate() {
        let Some(prototype) = section.prototype.as_ref() else {
            continue;
        };
        match name_to_index.get(&prototype.to_ascii_lowercase()) {
            Some(&target) => links[index] = Some(target),
            None => warnings.push(LayoutWarning::PrototypeNotFound {
                section: section.name.to_string(),
                prototype: prototype.to_string(),
            }),
        }
    }

    let explicit: Vec<PropertyBag> = doc.sections.iter().map(|s| s.explicit.clone()).collect();
    let names: Vec<Arc<str>> = doc.sections.iter().map(|s| s.name.clone()).collect();
    let mut memo: Vec<Option<PropertyBag>> = vec![None; count];
    let mut visiting: Vec<usize> = Vec::new();
    let mut resolved: Vec<Option<PropertyBag>> = vec![None; count];

    for index in 0..count {
        if links[index].is_none() {
            continue;
        }
        let bag = merged_props(
            index,
            &links,
            &explicit,
            &names,
            &mut memo,
            &mut visiting,
            &mut warnings,
        );
        resolved[index] = Some(bag);
    }

    for (index, bag) in resolved.into_iter().enumerate() {
        doc.sections[index].resolved = bag;
    }
    doc.warnings.extend(warnings);
}

fn merged_props(
    index: usize,
    links: &[Option<usize>],
    explicit: &[PropertyBag],
    names: &[Arc<str>],
    memo: &mut Vec<Option<PropertyBag>>,
    visiting: &mut Vec<usize>,
    warnings: &mut Vec<LayoutWarning>,
) -> PropertyBag {
    if let Some(cached) = memo[index].as_ref() {
        return cached.clone();
    }
    if visiting.contains(&index) {
        warnings.push(LayoutWarning::PrototypeCycle {
            section: names[index].to_string(),
        });
        return inheritable(explicit[index].clone());
    }
    if visiting.len() > 64 {
        return inheritable(explicit[index].clone());
    }

    visiting.push(index);
    let bag = match links[index] {
        Some(parent) => {
            let mut base = merged_props(parent, links, explicit, names, memo, visiting, warnings);
            overlay_inheritable(&mut base, &explicit[index]);
            base
        }
        None => inheritable(explicit[index].clone()),
    };
    visiting.pop();

    memo[index] = Some(bag.clone());
    bag
}

fn inheritable(bag: PropertyBag) -> PropertyBag {
    let mut out = PropertyBag::new();
    for entry in bag.iter() {
        if !is_internal_key(&entry.key) {
            out.insert(entry.key.clone(), entry.value.clone());
        }
    }
    out
}

fn overlay_inheritable(base: &mut PropertyBag, overlay: &PropertyBag) {
    for entry in overlay.iter() {
        if !is_internal_key(&entry.key) {
            base.insert(entry.key.clone(), entry.value.clone());
        }
    }
}

/// Nối `._Parent` thành `parent_index`, phát hiện chu trình.
fn resolve_parents(doc: &mut LayoutDoc) {
    let count = doc.sections.len();
    if count == 0 {
        return;
    }

    let mut name_to_index: HashMap<String, usize> = HashMap::new();
    for (index, section) in doc.sections.iter().enumerate() {
        name_to_index
            .entry(section.name.to_ascii_lowercase())
            .or_insert(index);
    }

    let mut warnings: Vec<LayoutWarning> = Vec::new();
    for index in 0..count {
        let Some(parent_name) = doc.sections[index].parent.clone() else {
            continue;
        };
        match name_to_index.get(&parent_name.to_ascii_lowercase()) {
            Some(&parent_index) if parent_index == index => {
                warnings.push(LayoutWarning::ParentCycle {
                    section: doc.sections[index].name.to_string(),
                });
            }
            Some(&parent_index) => {
                doc.sections[index].parent_index = Some(parent_index);
            }
            None => warnings.push(LayoutWarning::ParentNotFound {
                section: doc.sections[index].name.to_string(),
                parent: parent_name.to_string(),
            }),
        }
    }

    // Phát hiện chu trình dài (A→B→C→A) và cắt liên kết tại nút đóng vòng.
    for index in 0..count {
        let mut current = doc.sections[index].parent_index;
        let mut steps = 0usize;
        while let Some(parent) = current {
            if parent == index {
                warnings.push(LayoutWarning::ParentCycle {
                    section: doc.sections[index].name.to_string(),
                });
                doc.sections[index].parent_index = None;
                break;
            }
            steps += 1;
            if steps > count {
                doc.sections[index].parent_index = None;
                break;
            }
            current = doc.sections[parent].parent_index;
        }
    }

    doc.warnings.extend(warnings);

    // Suy ra cha mặc định: section không khai báo `._Parent` (hoặc trỏ tới cha
    // không tồn tại) được gắn vào cửa sổ chính `[Main]` nếu file có section này.
    //
    // Bằng chứng dữ liệu: 27 file có `[Main]` mà control con không khai báo
    // `._Parent`; nếu không gắn, mọi control sẽ thành cửa sổ độc lập ở gốc (sai).
    // Đây là hành vi **suy luận** — xem RE-FINDINGS §10-U1.
    if let Some(main_index) = doc.index_of("Main") {
        if doc.sections[main_index].parent_index.is_none() {
            for index in 0..count {
                if index == main_index || doc.sections[index].parent_index.is_some() {
                    continue;
                }
                doc.sections[index].parent_index = Some(main_index);
                doc.sections[index].implicit_parent = true;
            }
        }
    }
}
