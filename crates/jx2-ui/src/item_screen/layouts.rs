use super::constants::EQUIP_COLUMNS;
use super::{F3_EQUIPMENT_HASH, F4_INVENTORY_HASH, LEGACY_F3_FRAME_HASH};
use crate::layout::ini::parse_layout;
use crate::layout::{LayoutDoc, RawValue, WidgetDef};
use jx2_item::EquipmentSlot;
use std::fmt::Write;

/// Builds `[F3, F4]` DawnUI layout documents for the equipment and inventory screens.
pub fn item_screen_layouts(slots: &[EquipmentSlot]) -> [LayoutDoc; 2] {
    [build_f3_layout(slots), build_f4_layout()]
}

fn build_f4_layout() -> LayoutDoc {
    let ini = "\
[Main]
._WndType=WndWindow
Left=20
Top=40
Width=150
Height=342

[Title]
._WndType=WndText
._Parent=Main
Left=16
Top=10
Width=118
Height=20
$Text=Inventory

[ItemGrid]
._WndType=WndRoomMatrix
._Parent=Main
Left=16
Top=38
Width=118
Height=286
HUnits=5
VUnits=12
UnitBorder=2
";
    parse_layout(ini.as_bytes(), F4_INVENTORY_HASH)
}

fn build_f3_layout(slots: &[EquipmentSlot]) -> LayoutDoc {
    let mut indices: Vec<u8> = slots.iter().map(|slot| slot.index()).collect();
    indices.sort_unstable();
    indices.dedup();

    let rows = indices.len().div_ceil(EQUIP_COLUMNS) as i32;
    let stats_top = 46 + 36 * rows;
    let alloc_top = stats_top + 74;
    let root_height = stats_top + 178;

    let mut ini = String::new();
    let _ = writeln!(
        ini,
        "[Main]\n._WndType=WndWindow\nLeft=200\nTop=40\nWidth=278\nHeight={root_height}\n\n\
         [Title]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=246\nHeight=20\n$Text=Equipment\n"
    );

    for (i, index) in indices.iter().enumerate() {
        let col = (i % EQUIP_COLUMNS) as i32;
        let row = (i / EQUIP_COLUMNS) as i32;
        let left = 16 + col * 60;
        let top = 38 + row * 36;
        let _ = writeln!(
            ini,
            "[EquipSlot{index}]\n._WndType=WndObjectBox\n._Parent=Main\nLeft={left}\nTop={top}\nWidth=52\nHeight=30\n"
        );
    }

    let _ = writeln!(
        ini,
        "[CharacterStats]\n._WndType=WndWindow\n._Parent=Main\nLeft=16\nTop={stats_top}\nWidth=246\nHeight=72\n\n\
         [StatAllocation]\n._WndType=WndWindow\n._Parent=Main\nLeft=16\nTop={alloc_top}\nWidth=246\nHeight=96"
    );

    parse_layout(ini.as_bytes(), F3_EQUIPMENT_HASH)
}

fn find_section_ci(doc: &LayoutDoc, name: &str) -> Option<usize> {
    doc.sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(name))
}

fn reparent_unlinked_in_doc(doc: &mut LayoutDoc, root_idx: usize) {
    for idx in 0..doc.sections.len() {
        if idx == root_idx || doc.sections[idx].parent_index.is_some() {
            continue;
        }
        doc.sections[idx].parent_index = Some(root_idx);
        doc.sections[idx].implicit_parent = true;
    }
}

/// Header band above `BtnInfoPad_0..4` (`Top=31`); see docs/evidence/f3-attribute-pad-and-hud-zorder.md Addendum 3 §3.
const F3_HEADER_RECTS: [(&str, i32, i32, i32, i32); 3] = [
    ("WndTitle", 8, 8, 140, 16),
    ("WndSubTitle", 152, 8, 132, 16),
    ("WndLabel", 288, 8, 48, 16),
];

fn place_f3_header_widgets(doc: &mut LayoutDoc) {
    for (name, left, top, width, height) in F3_HEADER_RECTS {
        let Some(idx) = find_section_ci(doc, name) else {
            continue;
        };
        let sec = &mut doc.sections[idx];
        for (key, value) in [
            ("Left", left),
            ("Top", top),
            ("Width", width),
            ("Height", height),
        ] {
            sec.explicit.insert(key, RawValue::text(value.to_string()));
            if let Some(resolved) = sec.resolved.as_mut() {
                resolved.insert(key, RawValue::text(value.to_string()));
            }
        }
    }
}

/// Composes legacy F3 frame (`0x7a35dec6`) with equipment/attribute pad (`0x3c652479`)
/// and optional secondary tab layouts (`TabPage_1..TabPage_4`).
pub fn compose_legacy_f3_layout(
    frame: &LayoutDoc,
    equip: &LayoutDoc,
    tab_docs: [Option<&LayoutDoc>; 4],
) -> LayoutDoc {
    let mut doc = frame.clone();
    doc.hash = LEGACY_F3_FRAME_HASH;
    let Some(frame_head) = find_section_ci(&doc, "MainHead").or(doc.root) else {
        return doc;
    };
    reparent_unlinked_in_doc(&mut doc, frame_head);
    place_f3_header_widgets(&mut doc);

    append_equipment(&mut doc, frame_head, equip);
    append_tab_pages(&mut doc, frame_head, tab_docs);
    doc.root = Some(frame_head);
    move_header_buttons_to_tail(&mut doc);
    doc
}
fn append_equipment(doc: &mut LayoutDoc, frame_head: usize, equip: &LayoutDoc) {
    let offset = doc.sections.len();
    let equip_main_local = find_section_ci(equip, "Main").or(equip.root);
    let equip_pad_local = find_section_ci(equip, "EquipPad");
    let page_book_local = find_section_ci(equip, "PageBook");
    let attr_pad_local = find_section_ci(equip, "AttributePad");
    let attr_pad2_local = find_section_ci(equip, "AttributePad2");

    let equip_main_left = equip_main_local
        .and_then(|i| equip.sections[i].explicit.get_i32("Left"))
        .unwrap_or(0);
    let equip_main_top = equip_main_local
        .and_then(|i| equip.sections[i].explicit.get_i32("Top"))
        .unwrap_or(0);

    let is_lifted_equip_btn = |name: &str| {
        name.eq_ignore_ascii_case("LevelUpBtn")
            || name.eq_ignore_ascii_case("LevelUpFairBtn")
            || name.eq_ignore_ascii_case("btnLeftPearl")
    };
    let is_attr_pad_child = |name: &str| {
        name.eq_ignore_ascii_case("AttributePad2")
            || name.eq_ignore_ascii_case("btnOpenAttr2")
            || name.eq_ignore_ascii_case("btnCloseAttr2")
    };

    for (i, sec) in equip.sections.iter().enumerate() {
        let mut cloned = sec.clone();
        if Some(i) == attr_pad_local
            || (is_lifted_equip_btn(&cloned.name)
                && (cloned.parent_index == equip_main_local || cloned.parent_index.is_none()))
        {
            // Keep `AttributePad` and lifted Tab 0 buttons parented to `MainHead` so window drag moves them
            // and lifted buttons hit-test above `AttributePad` even in `update_c` expanded layouts.
            let attr_left = cloned.explicit.get_i32("Left").unwrap_or(0);
            let attr_top = cloned.explicit.get_i32("Top").unwrap_or(0);
            let rel_left = equip_main_left + attr_left;
            let rel_top = equip_main_top + attr_top;
            cloned.parent = Some(doc.sections[frame_head].name.clone());
            cloned.parent_index = Some(frame_head);
            cloned.implicit_parent = false;
            cloned
                .explicit
                .insert("Left", RawValue::text(rel_left.to_string()));
            cloned
                .explicit
                .insert("Top", RawValue::text(rel_top.to_string()));
            if let Some(resolved) = cloned.resolved.as_mut() {
                resolved.insert("Left", RawValue::text(rel_left.to_string()));
                resolved.insert("Top", RawValue::text(rel_top.to_string()));
            }
        } else if is_attr_pad_child(&cloned.name)
            && (cloned.parent_index == equip_main_local || cloned.parent_index.is_none())
        {
            // Anchor AttributePad2 and its open/close toggle buttons relative to AttributePad.
            let target_parent = attr_pad_local.or(equip_main_local);
            if let Some(p) = target_parent {
                let pname = equip.sections[p].name.clone();
                cloned.parent = Some(pname);
                cloned.parent_index = Some(offset + p);
                cloned.implicit_parent = false;
            }
        } else if cloned.name.eq_ignore_ascii_case("TextAttrs2")
            && (cloned.parent_index == equip_main_local || cloned.parent_index.is_none())
        {
            let target_parent = attr_pad2_local.or(attr_pad_local).or(equip_main_local);
            if let Some(p) = target_parent {
                let pname = equip.sections[p].name.clone();
                cloned.parent = Some(pname);
                cloned.parent_index = Some(offset + p);
                cloned.implicit_parent = false;
            }
        } else if Some(i) == equip_main_local {
            cloned.parent_index = Some(frame_head);
            cloned.implicit_parent = false;
        } else if let Some(parent_idx) = cloned.parent_index {
            cloned.parent_index = Some(offset + parent_idx);
        } else if cloned
            .parent
            .as_deref()
            .is_some_and(|p| p.eq_ignore_ascii_case("EquiptPad"))
        {
            cloned.parent_index = equip_pad_local.map(|p| offset + p);
        } else if cloned
            .parent
            .as_deref()
            .is_some_and(|p| p.eq_ignore_ascii_case("Book"))
        {
            cloned.parent_index = page_book_local.map(|p| offset + p);
        } else {
            cloned.parent_index = equip_main_local.map(|p| offset + p);
        }
        doc.sections.push(cloned);
    }
}
fn append_tab_pages(doc: &mut LayoutDoc, frame_head: usize, tab_docs: [Option<&LayoutDoc>; 4]) {
    let frame_head_name = doc.sections[frame_head].name.clone();
    for (slot, maybe_tab) in tab_docs.into_iter().enumerate() {
        let Some(tab_doc) = maybe_tab else {
            continue;
        };
        let tab_idx = slot + 1;
        let tab_offset = doc.sections.len();
        let tab_main_local = find_section_ci(tab_doc, "Main").or(tab_doc.root);
        let page_name = format!("TabPage_{tab_idx}");
        let child_prefix = format!("TabPage_{tab_idx}_");

        for (i, sec) in tab_doc.sections.iter().enumerate() {
            let mut cloned = sec.clone();
            if Some(i) == tab_main_local {
                cloned.name = page_name.clone().into();
                cloned.parent = Some(frame_head_name.clone());
                cloned.parent_index = Some(frame_head);
                cloned.implicit_parent = false;
                cloned
                    .explicit
                    .insert("._Parent", RawValue::text(frame_head_name.as_ref()));
                cloned.explicit.insert("Hide", RawValue::text("1"));
                if let Some(resolved) = cloned.resolved.as_mut() {
                    resolved.insert("._Parent", RawValue::text(frame_head_name.as_ref()));
                    resolved.insert("Hide", RawValue::text("1"));
                }
            } else {
                cloned.name = format!("{child_prefix}{}", cloned.name).into();
                let (new_parent_name, new_parent_idx) = if cloned.parent_index == tab_main_local
                    || cloned
                        .parent
                        .as_deref()
                        .is_some_and(|p| p.eq_ignore_ascii_case("Main"))
                {
                    (
                        page_name.clone(),
                        tab_main_local.map(|p| tab_offset + p).or(Some(frame_head)),
                    )
                } else if let Some(parent_idx) = cloned.parent_index {
                    (
                        format!("{child_prefix}{}", tab_doc.sections[parent_idx].name),
                        Some(tab_offset + parent_idx),
                    )
                } else {
                    (
                        page_name.clone(),
                        tab_main_local.map(|p| tab_offset + p).or(Some(frame_head)),
                    )
                };
                cloned.parent = Some(new_parent_name.clone().into());
                cloned.parent_index = new_parent_idx;
                cloned.implicit_parent = false;
                cloned
                    .explicit
                    .insert("._Parent", RawValue::text(new_parent_name.clone()));
                if let Some(resolved) = cloned.resolved.as_mut() {
                    resolved.insert("._Parent", RawValue::text(new_parent_name));
                }
            }
            doc.sections.push(cloned);
        }
    }
}
fn move_header_buttons_to_tail(doc: &mut LayoutDoc) {
    // Keep frame header buttons (BtnClose, BtnHelp, BtnInfoPad_*) after AttributePad and tab pages
    // so they render and hit-test above AttributePad's 6px overlap at x=378..384 (Addendum 4 §1).
    let is_top_frame_btn = |name: &str| {
        name.eq_ignore_ascii_case("BtnClose")
            || name.eq_ignore_ascii_case("BtnHelp")
            || name.eq_ignore_ascii_case("LevelUpBtn")
            || name.eq_ignore_ascii_case("LevelUpFairBtn")
            || name.eq_ignore_ascii_case("btnLeftPearl")
            || name.eq_ignore_ascii_case("btnOpenAttr2")
            || name.eq_ignore_ascii_case("btnCloseAttr2")
            || name
                .get(..11)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("BtnInfoPad_"))
    };
    let mut new_order = Vec::with_capacity(doc.sections.len());
    let mut tail = Vec::new();
    for idx in 0..doc.sections.len() {
        if is_top_frame_btn(&doc.sections[idx].name) {
            tail.push(idx);
        } else {
            new_order.push(idx);
        }
    }
    if !tail.is_empty() {
        new_order.extend(tail);
        let mut old_to_new = vec![0usize; doc.sections.len()];
        for (new_idx, &old_idx) in new_order.iter().enumerate() {
            old_to_new[old_idx] = new_idx;
        }
        let mut old_slots: Vec<Option<WidgetDef>> = std::mem::take(&mut doc.sections)
            .into_iter()
            .map(Some)
            .collect();
        doc.sections = new_order
            .into_iter()
            .map(|old_idx| {
                let mut sec = old_slots[old_idx].take().unwrap();
                sec.parent_index = sec.parent_index.map(|p| old_to_new[p]);
                sec
            })
            .collect();
        doc.root = doc.root.map(|r| old_to_new[r]);
    }
}

/// Normalizes orphan sections (`._Parent=Main` or missing `._Parent`) under `MainHead` for legacy F4 layouts.
pub fn prepare_legacy_f4_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    if let Some(head) = find_section_ci(&doc, "MainHead") {
        reparent_unlinked_in_doc(&mut doc, head);
        doc.root = Some(head);
    }
    doc
}
