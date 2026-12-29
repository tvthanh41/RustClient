use std::fmt::Write;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::{
    CombatAction, CombatInputOutcome, CombatInputRouter, GameSession, LocalStatAllocationState,
};
use jx2_item::{
    evaluate_item_permissions, resolve_item_attributes, BookAppendixCatalog, BookItemDetails,
    DurabilityCondition, EnhanceCatalog, EquipEligibilityContext, EquipRequirements, EquipmentSlot,
    InventoryLocation, ItemAffixState, ItemAttributeContext, ItemAttributeTables, ItemCatalog,
    ItemDurability, ItemInstance, ItemKey, ItemPermissionContext, ItemPermissionState,
    ItemTemplate, PlacedItem, ROOM_BAG, ROOM_EQUIP,
};
use jx2_render::coords::IsometricCamera;

use crate::drag_drop::DRAG_THRESHOLD;
use crate::event::{Modifiers, UiEvent};
use crate::geometry::{PointI, RectI};
use crate::layout::{ini::parse_layout, LayoutDoc, RawValue, WidgetDef, WndClass};
use crate::render::draw_list::{
    append_solid_box, DrawItem, DrawList, SpriteKey, UiQuad, UiTextCmd,
};
use crate::shell::{modal::ScreenId, DawnUiShell, OpenScreen, ShellResult};
use crate::tree::{UiTree, WidgetFlags, WidgetId};
use crate::widgets::object_matrix::{matrix_spec, MatrixGeometry};
#[cfg(test)]
use crate::widgets::tooltip::measure_tooltip_size;
use crate::widgets::tooltip::{place_tooltip, TOOLTIP_PADDING_X, TOOLTIP_PADDING_Y};
use crate::widgets::{TextMetrics, TooltipManager};

/// Layout hash for the synthetic F3 Equipment window.
pub const F3_EQUIPMENT_HASH: u32 = 0x4a58_3203;
/// Layout hash for the synthetic F4 Inventory window.
pub const F4_INVENTORY_HASH: u32 = 0x4a58_3204;

/// Legacy F3 parent frame layout (`\ui\第三版\主界面-玩家信息分页-公用底图.ini`).
pub const LEGACY_F3_FRAME_HASH: u32 = 0x7a35_dec6;
/// Legacy F3 equipment/attributes tab (`\ui\第三版\主界面-玩家信息分页-属性装备.ini`).
pub const LEGACY_F3_EQUIP_HASH: u32 = 0x3c65_2479;
/// Legacy F3 base info tab (`\ui\第三版\主界面-玩家信息分页-基本.ini`).
pub const LEGACY_F3_TAB1_BASE_INFO_HASH: u32 = 0xc755_37f6;
/// Legacy F3 pet tab (`\ui\第三版\主界面-玩家信息分页-宠物.ini`).
pub const LEGACY_F3_TAB2_PET_HASH: u32 = 0x8c1b_9a5e;
/// Legacy F3 master/prentice tab (`\ui\第三版\主界面-玩家信息分页-师徒.ini`).
pub const LEGACY_F3_TAB3_MASTER_PRENTICE_HASH: u32 = 0xe88e_6ea9;
/// Legacy F3 marriage tab (`\ui\第三版\主界面-玩家信息分页-婚姻.ini`).
pub const LEGACY_F3_TAB4_MARRIAGE_HASH: u32 = 0x7da8_d02b;
/// Legacy F4 primary inventory (`\ui\第三版\主界面-物品栏.ini`).
pub const LEGACY_F4_INVENTORY_HASH: u32 = 0x4b75_93bb;
/// Legacy F4 extension bag (`\ui\第三版\主界面-物品栏-扩展.ini`).
pub const LEGACY_F4_EXT_BAG_HASH: u32 = 0x0fd2_045a;
/// Legacy F4 item lock selector modal (`\ui\第三版\物品锁定选择.ini`).
pub const LEGACY_F4_LOCK_OP_HASH: u32 = 0xb080_9fc5;
/// Legacy prompt confirmation modal (`\ui\第三版\提示.ini`).
pub const LEGACY_PROMPT_HASH: u32 = 0x6c93_2e86;

pub const SCRIPT_F3_CLOSE: &str = "ItemF3Close()";
pub const SCRIPT_F3_TAB_0: &str = "__jx2_f3_tab_0";
pub const SCRIPT_F3_TAB_1: &str = "__jx2_f3_tab_1";
pub const SCRIPT_F3_TAB_2: &str = "__jx2_f3_tab_2";
pub const SCRIPT_F3_TAB_3: &str = "__jx2_f3_tab_3";
pub const SCRIPT_F3_TAB_4: &str = "__jx2_f3_tab_4";
pub const SCRIPT_F3_TURN_LEFT: &str = "__jx2_f3_turn_left";
pub const SCRIPT_F3_TURN_RIGHT: &str = "__jx2_f3_turn_right";
pub const SCRIPT_F3_TOGGLE_COAT: &str = "__jx2_f3_toggle_coat";
pub const SCRIPT_F3_TITLE_DROPDOWN: &str = "__jx2_f3_title_dropdown";
pub const SCRIPT_F3_LEVEL_UP: &str = "__jx2_f3_level_up";
pub const SCRIPT_F3_LEVEL_UP_FAIR: &str = "__jx2_f3_level_up_fair";
pub const SCRIPT_F3_OPEN_LEFT_PEARL: &str = "__jx2_f3_open_left_pearl";
pub const SCRIPT_F3_OPEN_ATTR2: &str = "__jx2_f3_open_attr2";
pub const SCRIPT_F3_CLOSE_ATTR2: &str = "__jx2_f3_close_attr2";
pub const SCRIPT_F3_PET_ACTION_PREFIX: &str = "__jx2_f3_pet_action:";
pub const SCRIPT_F3_MP_CREATE_TASK: &str = "__jx2_f3_mp_create_task";
pub const SCRIPT_F3_MP_CHANGE_WORDS: &str = "__jx2_f3_mp_change_words";
pub const SCRIPT_F3_FORCE_UNLOCK: &str = "OpenForceUnlock()";
pub const SCRIPT_F3_ITEM_UNLOCKING: &str = "ItemUnlocking()";
const SCRIPT_F3_TABS: [&str; 5] = [
    SCRIPT_F3_TAB_0,
    SCRIPT_F3_TAB_1,
    SCRIPT_F3_TAB_2,
    SCRIPT_F3_TAB_3,
    SCRIPT_F3_TAB_4,
];
pub const SCRIPT_F4_CLOSE: &str = "ItemF4Close()";
pub const SCRIPT_F4_OPEN_F3: &str = "ItemF4OpenF3()";
pub const SCRIPT_F4_EX_BAG: &str = "ItemF4ExBag()";
pub const SCRIPT_F4_SORT: &str = "ItemF4Sort()";
pub const SCRIPT_F4_SORT_CONFIRM: &str = "ItemF4SortConfirm()";
pub const SCRIPT_F4_SORT_CANCEL: &str = "ItemF4SortCancel()";
pub const SCRIPT_F4_STALL: &str = "ItemF4Stall()";
pub const SCRIPT_F4_LOCK: &str = "ItemF4Lock()";
pub const SCRIPT_F4_LOCK_OP_CLOSE: &str = "ItemF4LockOpClose()";
pub const SCRIPT_F4_LOCK_OP_UNLOCK: &str = "ItemF4LockOpUnlock()";
pub const SCRIPT_F4_LOCK_OP_CONFIRM_UNLOCK: &str = "ConfirmUnlock()";
pub const SCRIPT_F4_PASSWORD: &str = "ItemF4Password()";
pub const SCRIPT_F4_EXT_CLOSE: &str = "ItemF4ExtClose()";
pub const SCRIPT_F4_SEPARATE_ITEM: &str = "SeparateItem()";
pub const SCRIPT_F4_EXT_PREV_PAGE: &str = "ExBagPrevPage()";
pub const SCRIPT_F4_EXT_NEXT_PAGE: &str = "ExBagNextPage()";

/// Returns `true` when `hash` identifies a synthetic or legacy F3 equipment window.
pub const fn is_f3_screen_hash(hash: u32) -> bool {
    matches!(
        hash,
        F3_EQUIPMENT_HASH | LEGACY_F3_FRAME_HASH | LEGACY_F3_EQUIP_HASH
    )
}

/// Returns `true` when `hash` identifies a synthetic or legacy F4 inventory or extension bag window.
pub const fn is_f4_screen_hash(hash: u32) -> bool {
    matches!(
        hash,
        F4_INVENTORY_HASH | LEGACY_F4_INVENTORY_HASH | LEGACY_F4_EXT_BAG_HASH
    )
}

/// Returns `true` when `hash` identifies the primary F4 inventory window.
pub const fn is_f4_primary_hash(hash: u32) -> bool {
    matches!(hash, F4_INVENTORY_HASH | LEGACY_F4_INVENTORY_HASH)
}

pub(crate) const INVENTORY_GRID_COLS: u16 = 5;
pub(crate) const INVENTORY_GRID_ROWS: u16 = 12;
pub(crate) const EXT_BAG_BASE_ROW: u16 = 6;

const EQUIP_COLUMNS: usize = 4;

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

    doc.root = Some(frame_head);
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
    doc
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

fn set_widget_class_and_script(
    screen: &mut OpenScreen,
    name: &str,
    class: WndClass,
    script: Option<&str>,
) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    let Some(w) = screen.tree.widget_mut(id) else {
        return;
    };
    w.class = class;
    let interactive = matches!(
        w.class,
        WndClass::WndButton
            | WndClass::WndLabeledBtn
            | WndClass::WndLabeledButton
            | WndClass::WndPureTextBtn
            | WndClass::WndHelpButton
            | WndClass::WndEdit
            | WndClass::WndList
            | WndClass::WndScrollBar
            | WndClass::WndObjectBox
            | WndClass::WndObjectMatrix
            | WndClass::WndRoomMatrix
    );
    w.flags.set(WidgetFlags::INTERACTIVE, interactive);
    if matches!(
        w.class,
        WndClass::WndButton | WndClass::WndLabeledBtn | WndClass::WndLabeledButton
    ) && w.props.get_i32("Up").is_none()
    {
        w.props.insert("Up", RawValue::text("0"));
    }
    if let Some(s) = script {
        w.props.insert("Script", RawValue::text(s));
    }
}

fn hide_widget_by_name(screen: &mut OpenScreen, name: &str) {
    if let Some(id) = screen.tree.find(name) {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.insert(WidgetFlags::HIDDEN);
            w.flags.remove(WidgetFlags::INTERACTIVE);
        }
    }
}

fn enable_widget_flags(screen: &mut OpenScreen, name: &str) {
    if let Some(id) = screen.tree.find(name) {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.remove(
                WidgetFlags::HIDDEN
                    | WidgetFlags::DISABLED
                    | WidgetFlags::DUMMY
                    | WidgetFlags::PENETRABLE,
            );
            w.flags.insert(WidgetFlags::INTERACTIVE);
        }
    }
}

fn set_f3_attr2_open(screen: &mut OpenScreen, tab0_active: bool, open: bool) {
    let show_pad2 = tab0_active && open;
    if show_pad2 {
        enable_widget_flags(screen, "AttributePad2");
    } else {
        hide_widget_by_name(screen, "AttributePad2");
    }
    if tab0_active && !open {
        enable_widget_flags(screen, "btnOpenAttr2");
    } else {
        hide_widget_by_name(screen, "btnOpenAttr2");
    }
    if show_pad2 {
        enable_widget_flags(screen, "btnCloseAttr2");
    } else {
        hide_widget_by_name(screen, "btnCloseAttr2");
    }
}

fn disable_widget_by_name(screen: &mut OpenScreen, name: &str) {
    if let Some(id) = screen.tree.find(name) {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.insert(WidgetFlags::DISABLED);
        }
    }
}

const F3_TAB1_PREFIX_FIELDS: [&str; 18] = [
    "TabPage_1_Name",
    "TabPage_1_Id",
    "TabPage_1_Level",
    "TabPage_1_Faction",
    "TabPage_1_Title",
    "TabPage_1_Cultural",
    "TabPage_1_Reputation",
    "TabPage_1_FactionContri",
    "TabPage_1_WinCount",
    "TabPage_1_LoseCount",
    "TabPage_1_State",
    "TabPage_1_Tong",
    "TabPage_1_TongTitle",
    "TabPage_1_PKValue",
    "TabPage_1_Attrib",
    "TabPage_1_FactionPrestige",
    "TabPage_1_txtCharm",
    "TabPage_1_txtFightTeam",
];

/// Applies legacy `KUiPlayerInfoFrame` tab gating (`0x00706afc..0x00706c1e`) and shifts visible tabs contiguously.
fn apply_f3_tab_gating(
    screen: &mut OpenScreen,
    master_prentice_enabled: bool,
    marriage_enabled: bool,
) {
    let mut base_slots: [Option<(i32, i32)>; 5] = [None; 5];
    for (i, slot) in base_slots.iter_mut().enumerate() {
        let name = format!("BtnInfoPad_{i}");
        let Some(id) = screen.tree.find(&name) else {
            continue;
        };
        let Some(w) = screen.tree.widget_mut(id) else {
            continue;
        };
        let base_left = w.props.get_i32("_BaseLeft").unwrap_or(w.local.x);
        let base_top = w.props.get_i32("_BaseTop").unwrap_or(w.local.y);
        if !w.props.contains("_BaseLeft") {
            w.props
                .insert("_BaseLeft", RawValue::text(base_left.to_string()));
            w.props
                .insert("_BaseTop", RawValue::text(base_top.to_string()));
        }
        *slot = Some((base_left, base_top));
    }

    let mut next_slot = 0usize;
    for i in 0..5 {
        let name = format!("BtnInfoPad_{i}");
        let Some(id) = screen.tree.find(&name) else {
            continue;
        };
        let enabled = match i {
            3 => master_prentice_enabled,
            4 => marriage_enabled,
            _ => true,
        };
        if enabled {
            let slot_pos = base_slots.get(next_slot).copied().flatten();
            next_slot += 1;
            let current_rect = screen.tree.widget(id).map(|w| w.local);
            if let (Some((slot_x, slot_y)), Some(rect)) = (slot_pos, current_rect) {
                if rect.x != slot_x || rect.y != slot_y {
                    screen
                        .tree
                        .set_local_rect(id, RectI::new(slot_x, slot_y, rect.width, rect.height));
                }
            }
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::HIDDEN | WidgetFlags::DISABLED);
                w.flags.insert(WidgetFlags::INTERACTIVE);
            }
        } else {
            hide_widget_by_name(screen, &name);
        }
    }
}

/// Binds native `KWnd*` widget classes, scripts, and missing-`.spr` guards on a legacy F3 screen.
pub fn bind_legacy_f3_widgets(screen: &mut OpenScreen, mut sprite_exists: impl FnMut(u32) -> bool) {
    if screen.hash != LEGACY_F3_FRAME_HASH {
        return;
    }
    for clear_dummy in ["Main", "AttributePad"] {
        if let Some(id) = screen.tree.find(clear_dummy) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::DUMMY);
                if clear_dummy == "AttributePad" {
                    w.flags.insert(WidgetFlags::INTERACTIVE);
                }
            }
        }
    }
    for tab_idx in 1..=4 {
        let name = format!("TabPage_{tab_idx}");
        if let Some(id) = screen.tree.find(&name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                if w.class == WndClass::WndWindow && w.image_path().is_some_and(|p| !p.is_empty()) {
                    w.class = WndClass::WndImage;
                }
                w.flags.remove(WidgetFlags::DUMMY);
                w.flags.insert(WidgetFlags::HIDDEN);
            }
        }
    }

    set_widget_class_and_script(screen, "WndTitle", WndClass::WndText, None);
    set_widget_class_and_script(
        screen,
        "BtnClose",
        WndClass::WndButton,
        Some(SCRIPT_F3_CLOSE),
    );
    // See docs/evidence/core-ui-stage2-integration-closure.md (§6).
    set_widget_class_and_script(
        screen,
        "BtnHelp",
        WndClass::WndButton,
        Some("Open([[help]])"),
    );
    enable_widget_flags(screen, "BtnHelp");

    for (i, script) in SCRIPT_F3_TABS.iter().enumerate() {
        let name = format!("BtnInfoPad_{i}");
        set_widget_class_and_script(screen, &name, WndClass::WndLabeledBtn, Some(script));
        if let Some(id) = screen.tree.find(&name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::DISABLED);
            }
            screen.set_button_checked(id, i == 0);
        }
    }
    for (name, short_label) in [("BtnInfoPad_3", "Sư đồ"), ("BtnInfoPad_4", "Kết hôn")] {
        if let Some(id) = screen.tree.find(name) {
            let current_rect = screen.tree.widget(id).map(|w| w.local);
            if let Some(rect) = current_rect {
                if rect.width < 75 {
                    screen
                        .tree
                        .set_local_rect(id, RectI::new(rect.x, rect.y, 75, rect.height));
                }
            }
            if let Some(w) = screen.tree.widget_mut(id) {
                if w.props.get_text("$Tip").is_none_or(|t| t.trim().is_empty()) {
                    if let Some(old_label) = w.props.get_text("$Label").map(|s| s.into_owned()) {
                        w.props.insert("$Tip", RawValue::text(old_label));
                    }
                }
                w.props.insert("$Label", RawValue::text(short_label));
                w.props.insert("Font", RawValue::text("12"));
                w.props.insert("HAlign", RawValue::text("1"));
                w.props.insert("LabelXOffset", RawValue::text("0"));
            }
        }
    }
    apply_f3_tab_gating(screen, false, false);
    set_widget_class_and_script(screen, "BtnInfoPad_5", WndClass::WndLabeledBtn, None);
    hide_widget_by_name(screen, "BtnInfoPad_5");

    set_widget_class_and_script(screen, "TabPage_1_EditNickName", WndClass::WndEdit, None);
    if let Some(id) = screen.tree.find("TabPage_1_EditNickName") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.remove(
                WidgetFlags::DUMMY
                    | WidgetFlags::HIDDEN
                    | WidgetFlags::DISABLED
                    | WidgetFlags::PENETRABLE
                    | WidgetFlags::VIRTUAL,
            );
            w.flags.insert(WidgetFlags::INTERACTIVE);
            if !w.props.contains("MaxLen") {
                w.props.insert("MaxLen", RawValue::text("31"));
            }
        }
    }
    set_widget_class_and_script(
        screen,
        "TabPage_1_TitleList",
        WndClass::WndLabeledBtn,
        Some(SCRIPT_F3_TITLE_DROPDOWN),
    );
    if let Some(id) = screen.tree.find("TabPage_1_TitleList") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.remove(
                WidgetFlags::DUMMY
                    | WidgetFlags::HIDDEN
                    | WidgetFlags::DISABLED
                    | WidgetFlags::PENETRABLE
                    | WidgetFlags::VIRTUAL,
            );
            w.flags.insert(WidgetFlags::INTERACTIVE);
        }
    }
    for name in F3_TAB1_PREFIX_FIELDS {
        set_widget_class_and_script(screen, name, WndClass::WndPrefixText, None);
    }
    for clear_placeholder in [
        "TabPage_1_Name",
        "TabPage_1_Level",
        "TabPage_1_Faction",
        "TabPage_1_State",
        "TabPage_1_EditNickName",
    ] {
        if let Some(id) = screen.tree.find(clear_placeholder) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.props.insert("$Text", RawValue::text(""));
            }
        }
    }
    if let Some(id) = screen.tree.find("TabPage_1_TitleList_List") {
        let fallback_rect = screen.tree.widget(id).and_then(|w| {
            if w.local.width <= 0 || w.local.height <= 0 {
                Some(RectI::new(
                    w.local.x,
                    w.local.y,
                    w.local.width.max(160),
                    w.local.height.max(90),
                ))
            } else {
                None
            }
        });
        if let Some(rect) = fallback_rect {
            screen.tree.set_local_rect(id, rect);
        }
    }
    for hidden_tab1 in [
        "TabPage_1_Brother",
        "TabPage_1_____txtFightTeam",
        "TabPage_1_____btnFightTeam",
        "TabPage_1_MatePic",
        "TabPage_1_TxtMate",
        "TabPage_1_ImgMate_0",
        "TabPage_1_ImgMate_1",
        "TabPage_1_ImgMate_2",
        "TabPage_1_ImgMate_3",
        "TabPage_1_ImgMate_4",
        "TabPage_1_BtnScrollUp",
        "TabPage_1_BtnScrollDown",
        "TabPage_1_TitleList_List",
        "TabPage_1_TitleList_Scroll",
        "TabPage_1_TitleList_Scroll_Btn",
    ] {
        hide_widget_by_name(screen, hidden_tab1);
    }

    for (name, script) in [
        ("LevelUpBtn", SCRIPT_F3_LEVEL_UP),
        ("LevelUpFairBtn", SCRIPT_F3_LEVEL_UP_FAIR),
        ("btnLeftPearl", SCRIPT_F3_OPEN_LEFT_PEARL),
    ] {
        set_widget_class_and_script(screen, name, WndClass::WndLabeledBtn, Some(script));
        enable_widget_flags(screen, name);
    }
    for (name, script) in [
        ("btnOpenAttr2", SCRIPT_F3_OPEN_ATTR2),
        ("btnCloseAttr2", SCRIPT_F3_CLOSE_ATTR2),
    ] {
        if screen.tree.find(name).is_some() {
            set_widget_class_and_script(screen, name, WndClass::WndButton, Some(script));
        }
    }
    set_f3_attr2_open(screen, true, false);
    set_widget_class_and_script(
        screen,
        "Bntzouzuang",
        WndClass::WndButton,
        Some(SCRIPT_F3_TURN_LEFT),
    );
    set_widget_class_and_script(
        screen,
        "Bntyouzuang",
        WndClass::WndButton,
        Some(SCRIPT_F3_TURN_RIGHT),
    );
    set_widget_class_and_script(
        screen,
        "CheckButton",
        WndClass::WndButton,
        Some(SCRIPT_F3_TOGGLE_COAT),
    );
    if let Some(id) = screen.tree.find("CheckButton") {
        screen.set_button_checked(id, true);
    }
    set_widget_class_and_script(
        screen,
        "BtnForceUnlock",
        WndClass::WndButton,
        Some(SCRIPT_F3_FORCE_UNLOCK),
    );
    set_widget_class_and_script(
        screen,
        "BtnItemUnlocking",
        WndClass::WndButton,
        Some(SCRIPT_F3_ITEM_UNLOCKING),
    );
    for name in ["BtnAttribPointModifyOK", "BtnAttribPointModifyCancel"] {
        set_widget_class_and_script(screen, name, WndClass::WndButton, None);
    }
    for name in ["AddAttrBtns", "DecAttrBtns"] {
        set_widget_class_and_script(screen, name, WndClass::WndButton, None);
        hide_widget_by_name(screen, name);
    }

    for idx in (0..=12).chain(17..=28) {
        let name = format!("Obj_{idx}");
        set_widget_class_and_script(screen, &name, WndClass::WndObjectBox, None);
    }

    for hidden in [
        "ChangeModelView",
        "RoleDetail",
        "PageBook",
        "ImgBook",
        "BookTxt",
        "txtOuterWounding",
        "txtInnerWounding",
        "txtBothWounding",
        "PetView",
        "TextAttrs",
        "TextAttrs2",
        "TxtCurLevelExp",
        "TxtNextLevelExp",
    ] {
        hide_widget_by_name(screen, hidden);
    }
    let paperdoll_widget = if screen.tree.find("RoleImg").is_some() {
        "RoleImg"
    } else {
        "SelfImage"
    };
    set_widget_class_and_script(screen, paperdoll_widget, WndClass::WndNpcView, None);
    if paperdoll_widget == "RoleImg" {
        hide_widget_by_name(screen, "SelfImage");
    }
    set_widget_class_and_script(screen, "TabPage_2_PetView", WndClass::WndNpcView, None);
    if let Some(id) = screen.tree.find("TextAttrs2") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.class = WndClass::WndText;
            w.props.insert("$PrefixText", RawValue::text(""));
            w.props.insert("$Text", RawValue::text(""));
        }
    }

    for hidden_tab2 in [
        "TabPage_2_PetViewBg",
        "TabPage_2_ImgPetLocks",
        "TabPage_2_imgSkillBacks",
        "TabPage_2_btnButtons",
        "TabPage_2_AttrTxts",
        "TabPage_2_AttrTxtValues",
        "TabPage_2_txtPetTitle",
    ] {
        hide_widget_by_name(screen, hidden_tab2);
    }

    for (tab3_widget, clean_text) in [
        ("TabPage_3_EditMasterWords", ""),
        ("TabPage_3_txtTaskInfo", ""),
        ("TabPage_3_txtTaskContent", "Chưa thông báo Nhiệm vụ Sư đồ"),
        ("TabPage_3_txtTaskAward", ""),
        ("TabPage_3_txtTaskAwardEx", ""),
        ("TabPage_3_txtMasterPoint", "0"),
        ("TabPage_3_txtMoral", "0"),
    ] {
        if let Some(id) = screen.tree.find(tab3_widget) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.props.insert("$Text", RawValue::text(clean_text));
            }
        }
    }
    set_widget_class_and_script(screen, "TabPage_3_EditMasterWords", WndClass::WndEdit, None);
    enable_widget_flags(screen, "TabPage_3_EditMasterWords");
    for (btn_name, script) in [
        ("TabPage_3_BtnCreateTask", SCRIPT_F3_MP_CREATE_TASK),
        ("TabPage_3_BtnConfirmChangeWords", SCRIPT_F3_MP_CHANGE_WORDS),
    ] {
        set_widget_class_and_script(screen, btn_name, WndClass::WndLabeledBtn, Some(script));
        enable_widget_flags(screen, btn_name);
    }
    set_widget_class_and_script(
        screen,
        "TabPage_3_BtnHelp",
        WndClass::WndLabeledBtn,
        Some("Open([[help]])"),
    );
    enable_widget_flags(screen, "TabPage_3_BtnHelp");

    for (tab4_widget, clean_text) in [
        ("TabPage_4_FemaleName", ""),
        ("TabPage_4_MaleName", ""),
        ("TabPage_4_TxtDate", ""),
        ("TabPage_4_TxtValue", ""),
    ] {
        if let Some(id) = screen.tree.find(tab4_widget) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.props.insert("$Text", RawValue::text(clean_text));
            }
        }
    }
    let main_head_width = screen
        .tree
        .find("MainHead")
        .and_then(|id| screen.tree.widget(id))
        .map(|w| w.local.width.max(0))
        .unwrap_or(380);
    if let Some(id) = screen.tree.find("TabPage_4") {
        let mut needs_reflow = false;
        if let Some(w) = screen.tree.widget_mut(id) {
            // Stretch within clamped bounds so 388px `j结婚_底图.spr` never overflows `MainHead` (380px).
            w.props.insert("Strentch", RawValue::text("1"));
            let max_width = (main_head_width - w.local.x.max(0)).max(0);
            if w.local.width <= 0 || w.local.width > max_width {
                w.local.width = max_width;
                needs_reflow = true;
            }
        }
        if needs_reflow {
            screen.tree.reflow();
        }
    }

    // Clear missing `.spr` references (`btnPopSys` 0xdb5910d3, etc.) so atlas checks report 0 missing quads.
    let missing_img_ids: Vec<WidgetId> = screen
        .tree
        .arena()
        .iter()
        .filter_map(|w| {
            let path = w.image_path()?;
            if path.is_empty() {
                return None;
            }
            let hash = jx2_vfs::hash_bytes(path);
            (!sprite_exists(hash)).then_some(w.id)
        })
        .collect();
    for id in missing_img_ids {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.props.insert("Image", RawValue::text(""));
            w.flags.insert(WidgetFlags::HIDDEN);
            w.flags.remove(WidgetFlags::INTERACTIVE);
        }
    }
    set_f3_attr2_open(screen, true, false);
}

/// Binds native `KWnd*` widget classes and scripts on a legacy F4 inventory/extension screen.
pub fn bind_legacy_f4_widgets(screen: &mut OpenScreen) {
    if !matches!(
        screen.hash,
        LEGACY_F4_INVENTORY_HASH | LEGACY_F4_EXT_BAG_HASH
    ) {
        return;
    }
    if let Some(id) = screen.tree.find("ItemBox") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.class = WndClass::WndObjectMatrix;
            w.flags.insert(WidgetFlags::INTERACTIVE);
            // Suppress opaque HaveBgColor=200,200,200 fill over the legacy slot artwork.
            w.props.insert("HaveBgColor", RawValue::text("0"));
        }
    }

    if screen.hash == LEGACY_F4_INVENTORY_HASH {
        set_widget_class_and_script(
            screen,
            "CloseBtn",
            WndClass::WndButton,
            Some(SCRIPT_F4_CLOSE),
        );
        set_widget_class_and_script(
            screen,
            "OpenStatusBtn",
            WndClass::WndButton,
            Some(SCRIPT_F4_OPEN_F3),
        );
        set_widget_class_and_script(
            screen,
            "BtnExBag",
            WndClass::WndButton,
            Some(SCRIPT_F4_EX_BAG),
        );
        set_widget_class_and_script(
            screen,
            "SortOutItem",
            WndClass::WndButton,
            Some(SCRIPT_F4_SORT),
        );
        set_widget_class_and_script(
            screen,
            "MakeStallBtn",
            WndClass::WndButton,
            Some(SCRIPT_F4_STALL),
        );
        set_widget_class_and_script(screen, "BtnLock", WndClass::WndButton, Some(SCRIPT_F4_LOCK));
        set_widget_class_and_script(
            screen,
            "BtnPassword",
            WndClass::WndButton,
            Some(SCRIPT_F4_PASSWORD),
        );
        set_widget_class_and_script(
            screen,
            "BtnSeparateItem",
            WndClass::WndButton,
            Some(SCRIPT_F4_SEPARATE_ITEM),
        );
        enable_widget_flags(screen, "BtnSeparateItem");
        set_widget_class_and_script(
            screen,
            "BtnHelp",
            WndClass::WndButton,
            Some("Open([[help]])"),
        );
        enable_widget_flags(screen, "BtnHelp");
        for name in [
            "TxtPageIndex",
            "TxtExBagID",
            "otherinfo",
            "ItemLockinfo",
            "txtLowYinPiao",
            "txtJinJuan",
            "txtYinJuan",
            "btnJinJuan",
            "btnYinJuan",
            "TxtWeight",
            "TxtGold",
            "TxtSilver",
            "TxtCopper",
        ] {
            hide_widget_by_name(screen, name);
        }
    } else {
        set_widget_class_and_script(
            screen,
            "CloseBtn",
            WndClass::WndButton,
            Some(SCRIPT_F4_EXT_CLOSE),
        );
        set_widget_class_and_script(
            screen,
            "BtnExBag",
            WndClass::WndButton,
            Some(SCRIPT_F4_EX_BAG),
        );
        set_widget_class_and_script(
            screen,
            "OpenStatusBtn",
            WndClass::WndButton,
            Some(SCRIPT_F4_OPEN_F3),
        );
        set_widget_class_and_script(
            screen,
            "MakeStallBtn",
            WndClass::WndButton,
            Some(SCRIPT_F4_STALL),
        );
        set_widget_class_and_script(
            screen,
            "BtnPrevPage",
            WndClass::WndButton,
            Some(SCRIPT_F4_EXT_PREV_PAGE),
        );
        enable_widget_flags(screen, "BtnPrevPage");
        set_widget_class_and_script(
            screen,
            "BtnNextPage",
            WndClass::WndButton,
            Some(SCRIPT_F4_EXT_NEXT_PAGE),
        );
        enable_widget_flags(screen, "BtnNextPage");
        set_widget_class_and_script(
            screen,
            "BtnSeparateItem",
            WndClass::WndButton,
            Some(SCRIPT_F4_SEPARATE_ITEM),
        );
        enable_widget_flags(screen, "BtnSeparateItem");
        set_widget_class_and_script(screen, "TxtPageIndex", WndClass::WndText, None);
        if let Some(w) = screen
            .tree
            .find("TxtPageIndex")
            .and_then(|id| screen.tree.widget_mut(id))
        {
            w.flags.remove(WidgetFlags::HIDDEN);
            w.props.insert("$Text", RawValue::text(""));
        }
        set_widget_class_and_script(
            screen,
            "BtnHelp",
            WndClass::WndButton,
            Some("Open([[help]])"),
        );
        enable_widget_flags(screen, "BtnHelp");
        for name in [
            "otherinfo",
            "TxtExBagID",
            "TxtWeight",
            "TxtGold",
            "TxtSilver",
            "TxtCopper",
        ] {
            hide_widget_by_name(screen, name);
        }
    }
}

/// Binds `0x6c932e86` (`提示.ini`) as the F4 inventory sort confirmation modal.
pub fn bind_legacy_f4_sort_prompt(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_PROMPT_HASH {
        return;
    }
    for hidden in ["NpcPic", "ImgHead"] {
        hide_widget_by_name(screen, hidden);
    }
    if let Some(id) = screen.tree.find("Info") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.class = WndClass::WndText;
            w.flags
                .remove(WidgetFlags::HIDDEN | WidgetFlags::INTERACTIVE);
            w.props
                .insert("$Text", RawValue::text("Sort inventory items?"));
            w.props.insert("HAlign", RawValue::text("1"));
            w.props.insert("VAlign", RawValue::text("1"));
            w.local.height = 64;
        }
    }
    set_widget_class_and_script(
        screen,
        "FirstBtn",
        WndClass::WndLabeledBtn,
        Some(SCRIPT_F4_SORT_CONFIRM),
    );
    if let Some(id) = screen.tree.find("FirstBtn") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.props.insert("$Label", RawValue::text("Confirm"));
        }
    }
    set_widget_class_and_script(
        screen,
        "SecondBtn",
        WndClass::WndLabeledBtn,
        Some(SCRIPT_F4_SORT_CANCEL),
    );
    if let Some(id) = screen.tree.find("SecondBtn") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.props.insert("$Label", RawValue::text("Cancel"));
        }
    }
    screen.tree.reflow();
}

/// Binds `0xb0809fc5` (`KUiItemLockOp`) widgets and scripts for the F4 lock-action selector modal.
pub fn bind_legacy_f4_lock_op_widgets(screen: &mut OpenScreen, protection_enabled: Option<bool>) {
    if screen.hash != LEGACY_F4_LOCK_OP_HASH {
        return;
    }
    set_widget_class_and_script(
        screen,
        "BtnClose",
        WndClass::WndButton,
        Some(SCRIPT_F4_LOCK_OP_CLOSE),
    );
    set_widget_class_and_script(
        screen,
        "BtnUnlock",
        WndClass::WndLabeledBtn,
        Some(SCRIPT_F4_LOCK_OP_UNLOCK),
    );
    set_widget_class_and_script(
        screen,
        "BtnConfirmUnlock",
        WndClass::WndLabeledBtn,
        Some(SCRIPT_F4_LOCK_OP_CONFIRM_UNLOCK),
    );
    enable_widget_flags(screen, "BtnConfirmUnlock");
    // TODO(FEAT-14-15-02): defer BtnLock (0x0 shipped rect) & BtnViewLockItem until cursor-click/U-2 verified.
    for name in ["BtnLock", "BtnViewLockItem"] {
        set_widget_class_and_script(screen, name, WndClass::WndLabeledBtn, None);
        disable_widget_by_name(screen, name);
    }
    if let Some(id) = screen.tree.find("ShowInfo") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.class = WndClass::WndText;
            w.flags
                .remove(WidgetFlags::HIDDEN | WidgetFlags::INTERACTIVE);
            if w.local.height <= 0 {
                w.local.height = 16;
            }
            let status = if protection_enabled == Some(true) {
                "Protection on"
            } else {
                "Protection off"
            };
            w.props.insert("$Text", RawValue::text(status));
        }
    }
    screen.tree.reflow();
}

/// Default per-stat allocation cap for non-reborn characters (`0x15e`).
pub const DEFAULT_STAT_CAP: i32 = 350;
/// Anti-addiction fatigue threshold in seconds blocking stat allocation (`0x4650` = 18,000 s).
pub const FATIGUE_LOCK_SECS: u32 = 0x4650;

const STAT_COUNT: usize = 5;
const STAT_LABELS: [&str; STAT_COUNT] = ["Str", "Dex", "Eng", "Vit", "Ins"];
const LEGACY_TEXT_ATTR_ROWS: usize = 25;

/// Action emitted by [`StatAllocationDraft`] for screen host dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatAllocationAction {
    #[default]
    None,
    FatigueBlocked,
    Confirm {
        deltas: [i16; STAT_COUNT],
    },
    Cancel,
}

/// Two-phase local draft state machine matching `KUiPlayerAttributePad` (`0x007337c0..0x007345e1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StatAllocationDraft {
    /// `None` when idle (`-1` in legacy); `Some(n)` when staging points locally.
    pub draft_remain: Option<i32>,
    pub draft_base: [i32; STAT_COUNT],
    pub fatigue_warning: bool,
    pub shift_bulk_stat: Option<usize>,
}

impl StatAllocationDraft {
    /// Returns `true` when `+`/`-` allocation controls are visible (`0x00733900`).
    #[must_use]
    pub fn controls_visible(state: &LocalStatAllocationState) -> bool {
        state.external_injury <= 0 && state.internal_injury <= 0
    }

    /// Returns `true` when anti-addiction fatigue blocks client stat staging (`0x00734160`).
    #[must_use]
    pub fn is_fatigued(state: &LocalStatAllocationState) -> bool {
        state.anti_addiction.kind != 0 && state.anti_addiction.value_lo >= FATIGUE_LOCK_SECS
    }

    /// Effective per-stat allocation cap (`350` default or positive reborn override).
    #[must_use]
    pub fn stat_cap(state: &LocalStatAllocationState) -> i32 {
        state
            .reborn_stat_cap
            .filter(|&cap| cap > 0)
            .unwrap_or(DEFAULT_STAT_CAP)
    }

    /// Stages `+count` points onto stat `idx` locally without mutating confirmed stats or sending packets.
    pub fn on_add(
        &mut self,
        state: &LocalStatAllocationState,
        idx: usize,
        count: i32,
    ) -> StatAllocationAction {
        if idx >= STAT_COUNT || count <= 0 || !Self::controls_visible(state) {
            return StatAllocationAction::None;
        }
        if Self::is_fatigued(state) {
            self.fatigue_warning = true;
            return StatAllocationAction::FatigueBlocked;
        }
        self.fatigue_warning = false;
        let Some(confirmed_remain) = state.confirmed_remain_points.filter(|&r| r > 0) else {
            return StatAllocationAction::None;
        };

        let current_remain = self.draft_remain.unwrap_or(confirmed_remain);
        let current_stat = if self.draft_remain.is_some() {
            self.draft_base[idx]
        } else {
            state.confirmed_base_stats[idx]
        };
        let cap = Self::stat_cap(state);
        let room_to_cap = (cap - current_stat).max(0);
        let add = count.min(current_remain).min(room_to_cap);
        if add > 0 {
            if self.draft_remain.is_none() {
                self.draft_base = state.confirmed_base_stats;
            }
            self.draft_remain = Some(current_remain - add);
            self.draft_base[idx] += add;
        }
        self.shift_bulk_stat = None;
        StatAllocationAction::None
    }

    /// Unstages 1 point from stat `idx`; cancels the draft if all staged points are undone (`0x007342e0`).
    pub fn on_sub(&mut self, state: &LocalStatAllocationState, idx: usize) -> StatAllocationAction {
        if idx >= STAT_COUNT || !Self::controls_visible(state) {
            return StatAllocationAction::None;
        }
        if Self::is_fatigued(state) {
            self.fatigue_warning = true;
            return StatAllocationAction::FatigueBlocked;
        }
        self.fatigue_warning = false;
        let Some(remain) = self.draft_remain else {
            return StatAllocationAction::None;
        };
        let Some(confirmed_remain) = state.confirmed_remain_points else {
            return StatAllocationAction::None;
        };
        if self.draft_base[idx] > state.confirmed_base_stats[idx] {
            self.draft_base[idx] -= 1;
            let next_remain = remain + 1;
            self.draft_remain = Some(next_remain);
            if next_remain >= confirmed_remain {
                return self.on_cancel();
            }
        }
        StatAllocationAction::None
    }

    /// Clears any active local draft and returns [`StatAllocationAction::Cancel`] when drafting (`0x00734080`).
    pub fn on_cancel(&mut self) -> StatAllocationAction {
        self.shift_bulk_stat = None;
        self.fatigue_warning = false;
        if self.draft_remain.take().is_some() {
            self.draft_base = [0; STAT_COUNT];
            StatAllocationAction::Cancel
        } else {
            StatAllocationAction::None
        }
    }

    /// Finalizes staged positive deltas and clears local draft (`0x00734400`).
    pub fn on_confirm(&mut self, state: &LocalStatAllocationState) -> StatAllocationAction {
        let Some(draft_remain) = self.draft_remain.take() else {
            return StatAllocationAction::None;
        };
        let draft_base = std::mem::take(&mut self.draft_base);
        self.fatigue_warning = false;
        self.shift_bulk_stat = None;

        let Some(confirmed_remain) = state.confirmed_remain_points.filter(|&r| r > 0) else {
            return StatAllocationAction::None;
        };
        if draft_remain >= confirmed_remain {
            return StatAllocationAction::None;
        }
        let mut deltas = [0i16; STAT_COUNT];
        for (idx, delta) in deltas.iter_mut().enumerate() {
            let diff =
                (draft_base[idx] - state.confirmed_base_stats[idx]).clamp(0, i32::from(i16::MAX));
            *delta = diff as i16;
        }
        if deltas.iter().any(|&d| d > 0) {
            StatAllocationAction::Confirm { deltas }
        } else {
            StatAllocationAction::None
        }
    }
}

/// Per-frame input context passed to [`ItemScreenController::handle_input`].
#[derive(Debug, Clone, Copy)]
pub struct ItemScreenInput<'a> {
    pub event: &'a InputEvent,
    pub modifiers: Modifiers,
    pub cursor: PointI,
    pub now_ms: u32,
    pub equip_requirements: Option<EquipRequirements>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingPress {
    screen_id: ScreenId,
    source: InventoryLocation,
    item_id: u32,
    origin: PointI,
}

const TOOLTIP_FONT: u16 = 12;
const FALLBACK_ITEM_MARKER_TINT: [u8; 4] = [208, 176, 96, 255];

/// Controller routing F3/F4 hotkeys, item hover tooltips, and drag-and-drop move intents.
#[derive(Debug)]
pub struct ItemScreenController {
    primary_room: u8,
    ext_bag_page: usize,
    active_f3_tab: u8,
    f3_master_prentice_enabled: bool,
    f3_marriage_enabled: bool,
    tooltips: TooltipManager<(ScreenId, InventoryLocation, u32)>,
    active_press: Option<PendingPress>,
    last_cursor: Option<PointI>,
    stat_draft: StatAllocationDraft,
    pending_stat_action: StatAllocationAction,
    shift_bulk_input: String,
    title_dropdown_open: bool,
    selected_f3_pet_slot: Option<usize>,
}

impl ItemScreenController {
    /// Creates a controller bound to `primary_room` for the F4 inventory grid.
    pub fn new(primary_room: u8) -> Self {
        Self {
            primary_room,
            ext_bag_page: 0,
            active_f3_tab: 0,
            f3_master_prentice_enabled: false,
            f3_marriage_enabled: false,
            tooltips: TooltipManager::default(),
            active_press: None,
            last_cursor: None,
            stat_draft: StatAllocationDraft::default(),
            pending_stat_action: StatAllocationAction::None,
            shift_bulk_input: String::new(),
            title_dropdown_open: false,
            selected_f3_pet_slot: None,
        }
    }

    /// Returns the currently active legacy F3 tab index (`0..=4`).
    pub fn active_f3_tab(&self) -> u8 {
        self.active_f3_tab
    }

    /// Sets whether F3 Tab 3 (`Sư đồ`) is enabled, updating `BtnInfoPad_3` gating on `screen`.
    pub fn set_f3_master_prentice_enabled(
        &mut self,
        screen: Option<&mut OpenScreen>,
        enabled: bool,
    ) {
        self.f3_master_prentice_enabled = enabled;
        self.refresh_f3_tab_gating(screen, 3, enabled);
    }

    /// Returns whether F3 Tab 4 (`Kết hôn`) is enabled.
    pub fn f3_marriage_enabled(&self) -> bool {
        self.f3_marriage_enabled
    }

    /// Sets whether F3 Tab 4 (`Kết hôn`) is enabled, updating `BtnInfoPad_4` gating on `screen`.
    pub fn set_f3_marriage_enabled(&mut self, screen: Option<&mut OpenScreen>, enabled: bool) {
        self.f3_marriage_enabled = enabled;
        self.refresh_f3_tab_gating(screen, 4, enabled);
    }

    fn refresh_f3_tab_gating(
        &mut self,
        screen: Option<&mut OpenScreen>,
        gated_tab: u8,
        enabled: bool,
    ) {
        let was_gated_tab = self.active_f3_tab == gated_tab;
        if !enabled && was_gated_tab {
            self.active_f3_tab = 0;
        }
        if let Some(screen) = screen {
            if screen.hash == LEGACY_F3_FRAME_HASH {
                apply_f3_tab_gating(
                    screen,
                    self.f3_master_prentice_enabled,
                    self.f3_marriage_enabled,
                );
                if !enabled && was_gated_tab {
                    self.set_f3_tab(screen, 0);
                }
            }
        }
    }

    /// Switches the active legacy F3 tab (`0..=4`), toggling `BtnInfoPad_0..4` check states,
    /// `WndTitle` text from the active pad's `$WndTitle`, and Tab 0 vs `TabPage_1..4` visibility.
    pub fn set_f3_tab(&mut self, screen: &mut OpenScreen, tab: u8) {
        let mut tab = tab.min(4);
        if (tab == 3 && !self.f3_master_prentice_enabled) || (tab == 4 && !self.f3_marriage_enabled)
        {
            tab = 0;
        }
        self.active_f3_tab = tab;
        if tab != 0 {
            self.stat_draft.shift_bulk_stat = None;
            self.shift_bulk_input.clear();
            hide_widget_by_name(screen, "AttributePad2");
        }
        if tab != 1 {
            self.set_title_dropdown_open(screen, false);
        }
        if screen.hash != LEGACY_F3_FRAME_HASH {
            return;
        }
        for (i, script) in SCRIPT_F3_TABS.iter().enumerate() {
            let name = format!("BtnInfoPad_{i}");
            set_widget_class_and_script(screen, &name, WndClass::WndLabeledBtn, Some(script));
            if let Some(id) = screen.tree.find(&name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.flags.remove(WidgetFlags::DISABLED);
                }
                screen.set_button_checked(id, i as u8 == tab);
            }
        }
        apply_f3_tab_gating(
            screen,
            self.f3_master_prentice_enabled,
            self.f3_marriage_enabled,
        );
        let show_tab0 = tab == 0;
        let attr2_open = show_tab0
            && screen
                .tree
                .find("AttributePad2")
                .and_then(|id| screen.tree.widget(id))
                .is_some_and(|w| !w.flags.contains(WidgetFlags::HIDDEN));
        for name in [
            "Main",
            "AttributePad",
            "LevelUpBtn",
            "LevelUpFairBtn",
            "btnLeftPearl",
        ] {
            if let Some(id) = screen.tree.find(name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.flags.set(WidgetFlags::HIDDEN, !show_tab0);
                }
            }
        }
        set_f3_attr2_open(screen, show_tab0, attr2_open);
        for idx in (0..=12).chain(17..=28) {
            let name = format!("Obj_{idx}");
            if let Some(id) = screen.tree.find(&name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.flags.set(WidgetFlags::HIDDEN, !show_tab0);
                }
            }
        }
        for idx in 1..=4u8 {
            let name = format!("TabPage_{idx}");
            if let Some(id) = screen.tree.find(&name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.flags.set(WidgetFlags::HIDDEN, idx != tab);
                }
            }
        }
        let tab_root_name = match tab {
            0 => "Main",
            1 => "TabPage_1",
            2 => "TabPage_2",
            3 => "TabPage_3",
            _ => "TabPage_4",
        };
        let active_title = screen
            .tree
            .find(tab_root_name)
            .and_then(|id| screen.tree.widget(id))
            .and_then(|w| w.props.get_text("$WndTitle"))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if let Some(title) = active_title {
            if let Some(id) = screen.tree.find("WndTitle") {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.props.insert("$Text", RawValue::text(title));
                }
            }
        }
    }

    /// Returns whether the F3 Tab 1 `TitleList` dropdown is currently open.
    pub fn title_dropdown_open(&self) -> bool {
        self.title_dropdown_open
    }

    /// Opens or closes the F3 Tab 1 `TitleList_List` dropdown widget.
    pub fn set_title_dropdown_open(&mut self, screen: &mut OpenScreen, open: bool) {
        self.title_dropdown_open = open;
        if let Some(list_id) = screen.tree.find("TabPage_1_TitleList_List") {
            if let Some(w) = screen.tree.widget_mut(list_id) {
                w.class = WndClass::WndList;
                w.flags.remove(
                    WidgetFlags::DUMMY
                        | WidgetFlags::DISABLED
                        | WidgetFlags::PENETRABLE
                        | WidgetFlags::VIRTUAL,
                );
                w.flags.set(WidgetFlags::HIDDEN, !open);
                w.flags.set(WidgetFlags::INTERACTIVE, open);
            }
        }
    }

    /// Toggles the F3 Tab 1 `TitleList` dropdown open/closed.
    pub fn toggle_title_dropdown(&mut self, screen: &mut OpenScreen) {
        self.set_title_dropdown_open(screen, !self.title_dropdown_open);
    }

    /// Refreshes `TabPage_1_EditNickName` text from `session.local_nickname()`.
    pub fn sync_f3_tab1_edit_nickname(&mut self, screen: &mut OpenScreen, session: &GameSession) {
        if let Some(edit_id) = screen.tree.find("TabPage_1_EditNickName") {
            let nick = session.local_nickname().unwrap_or("");
            screen.edits.set_text(&mut screen.tree, edit_id, nick);
        }
    }

    /// Handles a left click while F3 Tab 1's `TitleList` dropdown is open.
    /// Returns `true` if the click selected a title row inside `TabPage_1_TitleList_List`.
    pub fn handle_f3_tab1_title_list_click(
        &mut self,
        screen: &mut OpenScreen,
        pos: PointI,
        session: &mut GameSession,
    ) -> bool {
        if self.active_f3_tab != 1 || !self.title_dropdown_open {
            return false;
        }
        let Some(list_id) = screen.tree.find("TabPage_1_TitleList_List") else {
            self.set_title_dropdown_open(screen, false);
            return false;
        };
        let Some(list_widget) = screen.tree.widget(list_id) else {
            self.set_title_dropdown_open(screen, false);
            return false;
        };
        let list_abs = list_widget.absolute;
        if list_abs.contains(pos) {
            let row_h = title_list_row_height(list_widget);
            let idx = ((pos.y - list_abs.y) / row_h).max(0) as usize;
            if let Some(info) = session.local_player_base_info() {
                if let Some((packed_id, _)) = info.titles.get(idx) {
                    session.select_player_title(*packed_id);
                    self.set_title_dropdown_open(screen, false);
                    return true;
                }
            }
            self.set_title_dropdown_open(screen, false);
            return true;
        }
        let clicked_toggle = screen
            .tree
            .find("TabPage_1_TitleList")
            .and_then(|id| screen.tree.widget(id))
            .is_some_and(|w| w.absolute.contains(pos));
        if !clicked_toggle {
            self.set_title_dropdown_open(screen, false);
        }
        false
    }

    /// Drains the queued F3 stat-allocation action for host packet dispatch.
    pub fn take_stat_action(&mut self) -> StatAllocationAction {
        std::mem::take(&mut self.pending_stat_action)
    }

    /// Stages a Shift-bulk `+count` stat increment into `stat_draft` against the session's confirmed state without mutating confirmed stats.
    pub fn apply_shift_bulk(&mut self, session: &GameSession, idx: usize, count: i32) {
        self.shift_bulk_input.clear();
        let Some(state) = session.local_stat_allocation_state() else {
            self.stat_draft.shift_bulk_stat = None;
            return;
        };
        let action = self.stat_draft.on_add(&state, idx, count);
        self.queue_stat_action(action);
    }

    fn queue_stat_action(&mut self, action: StatAllocationAction) {
        if action != StatAllocationAction::None {
            self.pending_stat_action = action;
        }
    }

    /// Returns the currently selected F4 inventory room ID.
    pub fn primary_room(&self) -> u8 {
        self.primary_room
    }

    /// Returns the currently hovered item target, if any.
    pub fn hovered_item(&self) -> Option<(ScreenId, InventoryLocation, u32)> {
        self.tooltips.hovered()
    }

    /// Returns the item target whose delayed tooltip is visible at `now_ms`.
    pub fn visible_tooltip(&self, now_ms: u32) -> Option<(ScreenId, InventoryLocation, u32)> {
        self.tooltips.visible(now_ms)
    }

    /// Switches the F4 primary room to a configured `5×12` room, rejecting `ROOM_EQUIP`.
    pub fn select_bag_room(&mut self, session: &GameSession, room: u8) -> bool {
        if room == ROOM_EQUIP {
            return false;
        }
        let Some(view) = session.inventory().and_then(|inv| inv.room_view(room)) else {
            return false;
        };
        if u16::from(view.width) != INVENTORY_GRID_COLS
            || u16::from(view.height) != INVENTORY_GRID_ROWS
        {
            return false;
        }
        if self.primary_room != room {
            self.primary_room = room;
            self.ext_bag_page = 0;
            self.tooltips.hide();
            self.active_press = None;
        }
        true
    }

    /// Total ext-bag pages (`KUiExBag` `0x006ff005..0x006ff058`; `core-ui-stage2-integration-closure.md` §6).
    #[must_use]
    pub fn ext_bag_pages(&self, session: &GameSession, visible_rows: usize) -> usize {
        let rows = visible_rows.max(1);
        session
            .inventory()
            .and_then(|inv| inv.room_view(self.primary_room))
            .map(|v| {
                usize::from(v.height)
                    .saturating_sub(usize::from(EXT_BAG_BASE_ROW))
                    .div_ceil(rows)
                    .max(1)
            })
            .unwrap_or(1)
    }

    pub fn step_ext_bag_page(&mut self, delta: isize, pages: usize) -> bool {
        let next = (self.ext_bag_page as isize + delta).clamp(0, pages.saturating_sub(1) as isize)
            as usize;
        let changed = next != self.ext_bag_page;
        self.ext_bag_page = next;
        changed
    }

    #[must_use]
    pub fn ext_bag_page(&self) -> usize {
        self.ext_bag_page
    }

    fn handle_shift_bulk_input(
        &mut self,
        session: &GameSession,
        event: &InputEvent,
    ) -> Option<ShellResult> {
        let mut result = ShellResult {
            consumed: true,
            ..ShellResult::default()
        };
        match event {
            InputEvent::CharReceived(ch) if ch.is_ascii_digit() => {
                if self.shift_bulk_input.len() < 4 {
                    self.shift_bulk_input.push(*ch);
                }
                result.redraw = true;
                Some(result)
            }
            InputEvent::KeyDown {
                code:
                    KeyCode::Num0
                    | KeyCode::Num1
                    | KeyCode::Num2
                    | KeyCode::Num3
                    | KeyCode::Num4
                    | KeyCode::Num5
                    | KeyCode::Num6
                    | KeyCode::Num7
                    | KeyCode::Num8
                    | KeyCode::Num9
                    | KeyCode::Numpad0
                    | KeyCode::Numpad1
                    | KeyCode::Numpad2
                    | KeyCode::Numpad3
                    | KeyCode::Numpad4
                    | KeyCode::Numpad5
                    | KeyCode::Numpad6
                    | KeyCode::Numpad7
                    | KeyCode::Numpad8
                    | KeyCode::Numpad9,
                ..
            } => Some(result),
            InputEvent::KeyDown {
                code: KeyCode::Backspace,
                ..
            } => {
                self.shift_bulk_input.pop();
                result.redraw = true;
                Some(result)
            }
            InputEvent::KeyDown {
                code: KeyCode::Enter | KeyCode::NumpadEnter,
                is_repeat,
            } => {
                if !is_repeat {
                    if let Some(idx) = self.stat_draft.shift_bulk_stat.take() {
                        if let Ok(count) = self.shift_bulk_input.parse::<i32>() {
                            if count > 0 {
                                self.apply_shift_bulk(session, idx, count);
                            }
                        }
                        self.shift_bulk_input.clear();
                    }
                    result.redraw = true;
                }
                Some(result)
            }
            InputEvent::KeyDown {
                code: KeyCode::Escape,
                is_repeat,
            } => {
                if !is_repeat {
                    self.stat_draft.shift_bulk_stat = None;
                    self.shift_bulk_input.clear();
                    result.redraw = true;
                }
                Some(result)
            }
            _ => None,
        }
    }

    /// Routes F3, F4 and item pointer intents for the app host.
    pub fn handle_input(
        &mut self,
        shell: &mut DawnUiShell,
        session: &mut GameSession,
        router: &CombatInputRouter,
        camera: &IsometricCamera,
        metrics: &dyn TextMetrics,
        input: ItemScreenInput<'_>,
    ) -> ShellResult {
        let ui_event =
            UiEvent::from_input_with_modifiers(input.event, input.cursor, input.modifiers);
        let pointer = ui_event
            .as_ref()
            .and_then(UiEvent::position)
            .unwrap_or(input.cursor);

        if matches!(input.event, InputEvent::WindowFocusChanged(false)) {
            let mut result = match &ui_event {
                Some(ev) => shell.handle_with(ev, input.now_ms, metrics),
                None => ShellResult::default(),
            };
            let prev_hover = self.tooltips.hovered();
            self.tooltips.hide();
            self.active_press = None;
            self.last_cursor = None;
            self.stat_draft.shift_bulk_stat = None;
            self.shift_bulk_input.clear();
            result.redraw |= prev_hover != self.tooltips.hovered();
            return result;
        }
        self.last_cursor = Some(pointer);

        // Intercept bulk key/char input before shell.handle_with so SmartEsc cannot close F3.
        if self.stat_draft.shift_bulk_stat.is_some() {
            if !f3_stat_accepts_input(shell) {
                self.stat_draft.shift_bulk_stat = None;
                self.shift_bulk_input.clear();
            } else if let Some(result) = self.handle_shift_bulk_input(session, input.event) {
                return result;
            }
        }

        let mut result = match &ui_event {
            Some(ev) => shell.handle_with(ev, input.now_ms, metrics),
            None => ShellResult::default(),
        };

        if result
            .scripts
            .iter()
            .any(|s| s == SCRIPT_F3_OPEN_ATTR2 || s == SCRIPT_F3_CLOSE_ATTR2)
        {
            let mut open_attr2 = None;
            result.scripts.retain(|s| {
                if s == SCRIPT_F3_OPEN_ATTR2 {
                    open_attr2 = Some(true);
                    false
                } else if s == SCRIPT_F3_CLOSE_ATTR2 {
                    open_attr2 = Some(false);
                    false
                } else {
                    true
                }
            });
            if let Some(show) = open_attr2 {
                if let Some(screen) = shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
                {
                    set_f3_attr2_open(screen, self.active_f3_tab == 0, show);
                }
                result.consumed = true;
                result.redraw = true;
            }
        }

        if matches!(
            input.event,
            InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. }
        ) {
            if let Some(action @ CombatAction::OpenScreen(3 | 4)) =
                router.route(input.event, input.modifiers, result.consumed)
            {
                if let CombatInputOutcome::ScreenRequested(screen) =
                    session.handle_combat_action(action, camera, None, None)
                {
                    let hash = match screen {
                        3 => {
                            if shell.loader().by_hash(LEGACY_F3_FRAME_HASH).is_some() {
                                LEGACY_F3_FRAME_HASH
                            } else {
                                F3_EQUIPMENT_HASH
                            }
                        }
                        4 => {
                            if shell.loader().by_hash(LEGACY_F4_INVENTORY_HASH).is_some() {
                                LEGACY_F4_INVENTORY_HASH
                            } else {
                                F4_INVENTORY_HASH
                            }
                        }
                        _ => unreachable!(),
                    };
                    if shell.open(hash) {
                        if hash == LEGACY_F3_FRAME_HASH {
                            self.active_f3_tab = 0;
                        }
                        result.opened = Some(hash);
                        result.redraw = true;
                        result.consumed = true;
                    }
                }
            }
        }

        match input.event {
            InputEvent::MouseDown {
                button: MouseButton::Left,
                ..
            } => {
                if self.handle_f3_stat_click(shell, session, pointer, input.modifiers)
                    || self.handle_f3_tab2_pet_click(shell, session, pointer, &mut result)
                {
                    self.active_press = None;
                    result.consumed = true;
                    result.redraw = true;
                } else if let Some((screen_id, source, item_id)) =
                    self.item_hit_at(shell, session, pointer)
                {
                    self.active_press = Some(PendingPress {
                        screen_id,
                        source,
                        item_id,
                        origin: pointer,
                    });
                    result.consumed = true;
                } else {
                    self.active_press = None;
                }
            }
            InputEvent::MouseUp {
                button: MouseButton::Left,
                ..
            } => {
                if let Some(press) = self.active_press.take() {
                    let dx = (pointer.x - press.origin.x).abs();
                    let dy = (pointer.y - press.origin.y).abs();
                    if (dx >= DRAG_THRESHOLD || dy >= DRAG_THRESHOLD)
                        && shell.accepts_input(press.screen_id)
                        && confirmed_item_at(session, press.source) == Some(press.item_id)
                    {
                        if let Some((_, target)) = self.location_at(shell, pointer) {
                            if target != press.source {
                                let requirements = if target.room == ROOM_EQUIP {
                                    input.equip_requirements.unwrap_or_else(|| {
                                        session.evaluate_equip_requirements(
                                            press.item_id,
                                            EquipmentSlot::new(target.y),
                                        )
                                    })
                                } else {
                                    EquipRequirements::Unknown
                                };
                                let _ =
                                    session.request_item_move(press.item_id, target, requirements);
                                result.consumed = true;
                            }
                        }
                    }
                }
            }
            InputEvent::MouseUp {
                button: MouseButton::Right,
                ..
            } if self.active_press.is_none() && !input.modifiers.shift => {
                if let Some((_, loc, item_id)) = self.item_hit_at(shell, session, pointer) {
                    if loc.room == ROOM_BAG
                        && topmost_item_screen(shell, pointer)
                            .is_some_and(|screen| is_f4_screen_hash(screen.hash))
                        && session.request_use_bag_item(item_id)
                    {
                        result.redraw = true;
                    }
                }
            }
            _ => {}
        }

        if self
            .active_press
            .is_some_and(|press| !shell.accepts_input(press.screen_id))
        {
            self.active_press = None;
        }

        let hit = if self.active_press.is_some() {
            None
        } else {
            self.item_hit_at(shell, session, pointer)
        };
        let prev_hover = self.tooltips.hovered();
        self.tooltips.update(hit, input.now_ms);
        result.redraw |= prev_hover != self.tooltips.hovered();

        result
    }

    /// Builds the combined UI draw list with F4 bag cells, F3 equipment slots, and delayed item tooltips.
    pub fn draw_list(
        &self,
        shell: &DawnUiShell,
        session: &GameSession,
        tables: Option<&ItemAttributeTables>,
        now_ms: u32,
        metrics: &dyn TextMetrics,
    ) -> DrawList {
        self.draw_list_with_screen_overlay(shell, session, tables, now_ms, metrics, |_, _| {})
    }

    /// Builds the combined UI draw list, invoking `overlay` once per open screen in shell z-order.
    pub fn draw_list_with_screen_overlay(
        &self,
        shell: &DawnUiShell,
        session: &GameSession,
        tables: Option<&ItemAttributeTables>,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        mut overlay: impl FnMut(&OpenScreen, &mut DrawList),
    ) -> DrawList {
        let mut list = shell.draw_list_with_overlays(now_ms, metrics, |screen, part| {
            if is_f4_screen_hash(screen.hash) {
                self.draw_f4_overlay(screen, part, session);
            } else if is_f3_screen_hash(screen.hash) {
                self.draw_f3_overlay(screen, part, session, metrics);
                self.append_f3_character_stats(screen, session, part);
                self.append_f3_stat_allocation(screen, session, part);
            }
            overlay(screen, part);
        });
        self.append_item_tooltip(&mut list, shell, session, tables, now_ms, metrics);
        list
    }

    fn draw_f4_overlay(&self, screen: &OpenScreen, part: &mut DrawList, session: &GameSession) {
        prepend_item_panel_background(screen, part);
        let Some((_, _, base_rows)) = inventory_grid_info_for_page(&screen.tree, screen.hash, 0)
        else {
            return;
        };
        let pages = if screen.hash == LEGACY_F4_EXT_BAG_HASH {
            self.ext_bag_pages(session, usize::from(base_rows))
        } else {
            1
        };
        let page = if screen.hash == LEGACY_F4_EXT_BAG_HASH {
            self.ext_bag_page.min(pages.saturating_sub(1))
        } else {
            0
        };
        let Some((grid_id, y_offset, visible_rows)) =
            inventory_grid_info_for_page(&screen.tree, screen.hash, page)
        else {
            return;
        };
        let Some(grid_widget) = screen.tree.widget(grid_id) else {
            return;
        };
        if grid_widget.flags.contains(WidgetFlags::HIDDEN) {
            return;
        }
        let Some(view) = session
            .inventory()
            .and_then(|inv| inv.room_view(self.primary_room))
        else {
            return;
        };
        let catalog = session.item_catalog();

        let y_end = y_offset
            .saturating_add(visible_rows)
            .min(u16::from(view.height));
        for y in y_offset..y_end {
            for x in 0..u16::from(view.width) {
                let idx = usize::from(y) * usize::from(view.width) + usize::from(x);
                let Some(placed) = view.cells.get(idx).copied().flatten() else {
                    continue;
                };
                let Some(dst) = inventory_cell_rect_for_page(&screen.tree, screen.hash, x, y, page)
                else {
                    continue;
                };
                let template = catalog.and_then(|c| c.get(placed.item.key));
                push_item_marker_quad(part, grid_id, dst, template);

                if let Some(qty) = placed.item.quantity() {
                    part.items.push(DrawItem::Text(UiTextCmd {
                        widget: grid_id,
                        text: Arc::from(qty.get().to_string()),
                        font: TOOLTIP_FONT,
                        color: [255, 255, 255],
                        border: Some([0, 0, 0]),
                        rect: dst,
                        h_align: 2,
                        v_align: 2,
                        multiline: false,
                        row_space: 0,
                        scissor: dst,
                    }));
                    part.stats.texts += 1;
                }
            }
        }

        if screen.hash == LEGACY_F4_INVENTORY_HASH {
            let denom = session.silver_ledger().bag_denomination();
            let mut seen_ids = std::collections::HashSet::new();
            let mut carry_weight: i64 = 0;
            for placed in view.cells.iter().flatten() {
                if !seen_ids.insert(placed.item.id) {
                    continue;
                }
                let unit_weight = catalog
                    .and_then(|c| c.get(placed.item.key))
                    .and_then(|t| t.weight())
                    .unwrap_or(0)
                    .max(0);
                let qty = i64::from(placed.item.quantity().map_or(1, |q| q.get()));
                carry_weight += i64::from(unit_weight) * qty;
            }
            let low_yin_piao = session.quest_store().task_value(14);
            // See docs/evidence/core-ui-stage2-integration-closure.md (§6, attr[0x17]).
            let max_carry_weight = session.max_carry_weight().unwrap_or(0).max(0);
            let weight_text = if max_carry_weight > 0 {
                format!("{carry_weight}/{max_carry_weight}")
            } else {
                carry_weight.to_string()
            };
            let fields = [
                ("TxtWeight", weight_text, [190, 190, 190], 0u8),
                (
                    "txtLowYinPiao",
                    low_yin_piao.to_string(),
                    [255, 255, 255],
                    2u8,
                ),
                ("TxtGold", denom.gold.to_string(), [255, 188, 0], 2u8),
                ("TxtSilver", denom.silver.to_string(), [255, 255, 255], 2u8),
                ("TxtCopper", denom.copper.to_string(), [167, 203, 140], 2u8),
            ];
            for (name, value, color, h_align) in fields {
                let Some(wid) = screen.tree.find(name) else {
                    continue;
                };
                let Some(w) = screen.tree.widget(wid) else {
                    continue;
                };
                let scissor = w.absolute.intersect(&w.clip);
                if scissor.is_empty() {
                    continue;
                }
                part.items.push(DrawItem::Text(UiTextCmd {
                    widget: wid,
                    text: Arc::from(value),
                    font: 12,
                    color,
                    border: Some([0, 0, 0]),
                    rect: w.absolute,
                    h_align,
                    v_align: 1,
                    multiline: false,
                    row_space: 0,
                    scissor,
                }));
                part.stats.texts += 1;
            }
        } else if screen.hash == F4_INVENTORY_HASH {
            if let Some(main_widget) = screen.tree.widget(screen.root) {
                let label_rect = RectI::new(
                    grid_widget.absolute.x,
                    grid_widget.absolute.bottom(),
                    grid_widget.absolute.width,
                    (main_widget.absolute.bottom() - grid_widget.absolute.bottom()).max(12),
                )
                .intersect(&main_widget.clip);
                if !label_rect.is_empty() {
                    part.items.push(DrawItem::Text(UiTextCmd {
                        widget: screen.root,
                        text: Arc::from(format!("Free: {}", view.free_cells())),
                        font: TOOLTIP_FONT,
                        color: [220, 220, 220],
                        border: None,
                        rect: label_rect,
                        h_align: 0,
                        v_align: 1,
                        multiline: false,
                        row_space: 0,
                        scissor: label_rect,
                    }));
                    part.stats.texts += 1;
                }
            }
        } else if screen.hash == LEGACY_F4_EXT_BAG_HASH {
            let label = format!("{}/{}", page + 1, pages);
            if let Some((wid, w)) = screen
                .tree
                .find("TxtPageIndex")
                .and_then(|wid| screen.tree.widget(wid).map(|w| (wid, w)))
            {
                let scissor = w.absolute.intersect(&w.clip);
                if !scissor.is_empty() {
                    part.items.push(DrawItem::Text(UiTextCmd {
                        widget: wid,
                        text: Arc::from(label),
                        font: 12,
                        color: [255, 255, 255],
                        border: Some([0, 0, 0]),
                        rect: w.absolute,
                        h_align: 1,
                        v_align: 1,
                        multiline: false,
                        row_space: 0,
                        scissor,
                    }));
                    part.stats.texts += 1;
                }
            }
        }
    }

    fn draw_f3_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        session: &GameSession,
        metrics: &dyn TextMetrics,
    ) {
        prepend_item_panel_background(screen, part);
        if has_legacy_image(screen) {
            append_f3_identity(screen, part, session);
            if self.active_f3_tab == 1 {
                append_f3_tab1_base_info(screen, part, session, metrics, self.title_dropdown_open);
                return;
            }
            if self.active_f3_tab == 2 {
                append_f3_tab2_pet_info(screen, part, session, self.selected_f3_pet_slot);
                return;
            }
            if self.active_f3_tab == 3 {
                append_f3_tab3_master_prentice_info(screen, part, session);
                return;
            }
            if self.active_f3_tab == 4 {
                append_f3_tab4_marriage_info(screen, part, session);
                return;
            }
            if self.active_f3_tab != 0 {
                return;
            }
            append_f3_exp_labels(screen, part, session);
            append_f3_elements(screen, part, session);
            self.append_f3_legacy_text_attrs(screen, part, session, metrics);
        }
        let Some(equip) = session.equipment_view() else {
            return;
        };
        let catalog = session.item_catalog();

        for (slot, placed) in equip.iter() {
            let Some(widget_id) = equipment_slot_widget_id(&screen.tree, slot) else {
                continue;
            };
            let Some(widget) = screen.tree.widget(widget_id) else {
                continue;
            };
            if widget.flags.contains(WidgetFlags::HIDDEN) {
                continue;
            }
            let Some(dst) = equipment_slot_rect(&screen.tree, slot) else {
                continue;
            };
            let template = catalog.and_then(|c| c.get(placed.item.key));
            push_item_marker_quad(part, widget_id, dst, template);
        }
    }

    fn append_f3_legacy_text_attrs(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        session: &GameSession,
        metrics: &dyn TextMetrics,
    ) {
        const HP_COLOR: [u8; 3] = [239, 95, 95];
        const MP_COLOR: [u8; 3] = [68, 151, 232];
        const DEFAULT_PREFIX_COLOR: [u8; 3] = [79, 142, 101];
        const DEFAULT_ATTR_TEXT_COLOR: [u8; 3] = [205, 205, 205];
        const DEFAULT_POTENTIAL_COLOR: [u8; 3] = [255, 206, 0];
        const DRAFT_COLOR: [u8; 3] = [148, 224, 168];

        let Some(attr_id) = screen.tree.find("AttributePad") else {
            return;
        };
        let Some(attr_pad) = screen.tree.widget(attr_id) else {
            return;
        };
        if attr_pad.flags.contains(WidgetFlags::HIDDEN) {
            return;
        }
        let panel_clip = attr_pad.absolute.intersect(&attr_pad.clip);
        if panel_clip.is_empty() {
            return;
        }
        let Some(text_attrs_id) = screen.tree.find("TextAttrs") else {
            return;
        };
        let Some(text_attrs) = screen.tree.widget(text_attrs_id) else {
            return;
        };

        let base_left = text_attrs.absolute.x;
        let base_top = text_attrs.absolute.y;
        let font = text_attrs
            .props
            .get_i32("Font")
            .map(|f| f.clamp(1, 200) as u16)
            .unwrap_or(12);
        let row_height = text_attrs.absolute.height.max(i32::from(font));
        let row_width = text_attrs.absolute.width.max(0);
        // Rows span the full `TextAttrs.Width` horizontally; only the vertical bound is the pad (evidence Addendum 2 §6).
        let text_clip = RectI::new(base_left, panel_clip.y, row_width, panel_clip.height)
            .intersect(&text_attrs.clip);
        if text_clip.is_empty() {
            return;
        }
        let y_offset = text_attrs.props.get_i32("_YOffset").unwrap_or(16);
        let add1 = text_attrs.props.get_i32("_YOffset_Add1").unwrap_or(5);
        let add2 = text_attrs.props.get_i32("_YOffset_Add2").unwrap_or(12);
        let prefix_color = text_attrs
            .props
            .get_color("PrefixColor")
            .unwrap_or(DEFAULT_PREFIX_COLOR);
        let prefix_border = text_attrs.props.get_color("PrefixBorderColor");
        let attr_text_color = attr_pad
            .props
            .get_color("AttributeTextClr")
            .unwrap_or(DEFAULT_ATTR_TEXT_COLOR);
        let potential_color = attr_pad
            .props
            .get_color("PotentialPointColor")
            .unwrap_or(DEFAULT_POTENTIAL_COLOR);

        let vitals = session.local_vitals();
        let combat = session.local_combat_attributes();
        let dmg = session.local_character_damage();
        let stat_state = session.local_stat_allocation_state();
        let drafting = self.stat_draft.draft_remain.is_some();
        let dash = || "-".to_string();

        for i in 0..LEGACY_TEXT_ATTR_ROWS {
            // Exact cumulative Y formula from KUiPlayerAttributePad::LoadScheme (see docs/evidence/f3-attribute-pad-and-hud-zorder.md).
            let extra = (if i >= 19 { add1 } else { 0 }) + (if i >= 24 { add2 } else { 0 });
            let y = base_top + (i as i32) * y_offset + extra;
            let row_rect = RectI::new(base_left, y, row_width, row_height);
            let row_scissor = row_rect.intersect(&text_clip);
            if row_scissor.is_empty() {
                continue;
            }

            let row_num = i + 1;
            let prefix = text_attrs
                .props
                .get_text(&format!("$_txt{row_num}"))
                .or_else(|| text_attrs.props.get_text(&format!("_txt{row_num}")))
                .map(|s| s.trim_end().to_string())
                .unwrap_or_default();

            let (value, value_color) = match i {
                0 => {
                    let val = match vitals.and_then(|v| Some((v.life?, v.max_life?))) {
                        Some((hp, max_hp)) => format!("{hp}/{max_hp}"),
                        None => "-".to_string(),
                    };
                    (val, HP_COLOR)
                }
                1 => {
                    let val = match vitals.and_then(|v| Some((v.mana?, v.max_mana?))) {
                        Some((mp, max_mp)) => format!("{mp}/{max_mp}"),
                        None => "-".to_string(),
                    };
                    (val, MP_COLOR)
                }
                2 => {
                    let val = match dmg.outer {
                        Some((min, max)) => format!("{min}-{max}"),
                        None => "-".to_string(),
                    };
                    (val, attr_text_color)
                }
                3 => {
                    let val = match dmg.inner {
                        Some((min, max)) => format!("{min}-{max}"),
                        None => "-".to_string(),
                    };
                    (val, attr_text_color)
                }
                4 => (
                    combat.map_or_else(dash, |c| c.fixed_damage.to_string()),
                    attr_text_color,
                ),
                5 => (
                    combat.map_or_else(dash, |c| c.accuracy.to_string()),
                    attr_text_color,
                ),
                6 => (
                    combat.map_or_else(dash, |c| {
                        format!("{}%+{}", c.outer_def_pct, c.outer_def_flat)
                    }),
                    attr_text_color,
                ),
                7 => (
                    combat.map_or_else(dash, |c| {
                        format!("{}%+{}", c.inner_def_pct, c.inner_def_flat)
                    }),
                    attr_text_color,
                ),
                8 => (
                    combat.map_or_else(dash, |c| c.dodge.to_string()),
                    attr_text_color,
                ),
                9 => (
                    combat.map_or_else(dash, |c| c.fatal_strike.to_string()),
                    attr_text_color,
                ),
                10 => (
                    combat.map_or_else(dash, |c| c.crit_rate.to_string()),
                    attr_text_color,
                ),
                11 => (
                    combat.map_or_else(dash, |c| c.crit_def.to_string()),
                    attr_text_color,
                ),
                12 => (
                    combat.map_or_else(dash, |c| c.crit_dmg_bonus.to_string()),
                    attr_text_color,
                ),
                13 => (
                    combat.map_or_else(dash, |c| c.crit_dmg_red.to_string()),
                    attr_text_color,
                ),
                14 => (
                    combat.map_or_else(dash, |c| c.armor_pierce.to_string()),
                    attr_text_color,
                ),
                15 => (
                    combat.map_or_else(dash, |c| c.dmg_negation.to_string()),
                    attr_text_color,
                ),
                16 => (
                    combat.map_or_else(dash, |c| c.cast_speed.to_string()),
                    attr_text_color,
                ),
                17 => (
                    combat.map_or_else(dash, |c| c.attack_speed.to_string()),
                    attr_text_color,
                ),
                18 => (
                    combat.map_or_else(dash, |c| format!("{}/{}", c.walk_speed, c.run_speed)),
                    attr_text_color,
                ),
                19..=23 => {
                    let wire_idx = i - 19;
                    let val = if drafting {
                        self.stat_draft.draft_base[wire_idx].to_string()
                    } else if let Some(s) = stat_state.as_ref() {
                        s.effective_stats[wire_idx].to_string()
                    } else {
                        "-".to_string()
                    };
                    let color = if drafting {
                        DRAFT_COLOR
                    } else {
                        attr_text_color
                    };
                    (val, color)
                }
                24 => {
                    let remain = self
                        .stat_draft
                        .draft_remain
                        .or_else(|| stat_state.as_ref().and_then(|s| s.confirmed_remain_points));
                    let val = match remain {
                        Some(r) => r.to_string(),
                        None => "-".to_string(),
                    };
                    let color = if remain.is_some_and(|r| r > 0) {
                        potential_color
                    } else {
                        attr_text_color
                    };
                    (val, color)
                }
                _ => unreachable!(),
            };

            let visible_right = row_rect.right().min(text_clip.right());
            let value_x = if prefix.is_empty() {
                base_left
            } else {
                let prefix_advance = metrics.advance(&format!("{prefix} "), font).max(0);
                let prefix_rect =
                    RectI::new(base_left, y, (visible_right - base_left).max(0), row_height);
                part.items.push(DrawItem::Text(UiTextCmd {
                    widget: text_attrs_id,
                    text: Arc::from(prefix),
                    font,
                    color: prefix_color,
                    border: prefix_border,
                    rect: prefix_rect,
                    h_align: 0,
                    v_align: 0,
                    multiline: false,
                    row_space: 0,
                    scissor: row_scissor,
                }));
                part.stats.texts += 1;
                base_left + prefix_advance
            };

            let value_rect = RectI::new(value_x, y, (visible_right - value_x).max(0), row_height);
            let value_scissor = value_rect.intersect(&text_clip);
            if !value_scissor.is_empty() {
                part.items.push(DrawItem::Text(UiTextCmd {
                    widget: text_attrs_id,
                    text: Arc::from(value),
                    font,
                    color: value_color,
                    border: prefix_border,
                    rect: value_rect,
                    h_align: 0,
                    v_align: 0,
                    multiline: false,
                    row_space: 0,
                    scissor: value_scissor,
                }));
                part.stats.texts += 1;
            }
        }
    }

    fn append_f3_character_stats(
        &self,
        screen: &OpenScreen,
        session: &GameSession,
        part: &mut DrawList,
    ) {
        if has_legacy_image(screen) {
            return;
        }
        const STATS_FONT: u16 = 12;
        const STATS_COLOR: [u8; 3] = [238, 224, 196];
        const STATS_ROW_HEIGHT: i32 = 14;

        let (stats_id, origin, width, panel_clip) =
            if let Some(stats_id) = screen.tree.find("CharacterStats") {
                let Some(widget) = screen.tree.widget(stats_id) else {
                    return;
                };
                if widget.flags.contains(WidgetFlags::HIDDEN) {
                    return;
                }
                let panel_clip = widget.absolute.intersect(&widget.clip);
                if panel_clip.is_empty() {
                    return;
                }
                (
                    stats_id,
                    PointI::new(widget.absolute.x, widget.absolute.y),
                    widget.absolute.width,
                    panel_clip,
                )
            } else if let Some(attr_id) = screen.tree.find("AttributePad") {
                let Some(widget) = screen.tree.widget(attr_id) else {
                    return;
                };
                if widget.flags.contains(WidgetFlags::HIDDEN) {
                    return;
                }
                let panel_clip = widget.absolute.intersect(&widget.clip);
                if panel_clip.is_empty() {
                    return;
                }
                (
                    attr_id,
                    PointI::new(widget.absolute.x + 18, widget.absolute.y + 13),
                    (widget.absolute.width - 28).max(0),
                    panel_clip,
                )
            } else {
                return;
            };

        let dmg = session.local_character_damage();
        let rows = [("Outer damage", dmg.outer), ("Inner damage", dmg.inner)];

        for (idx, (label, range)) in rows.into_iter().enumerate() {
            let row_rect = RectI::new(
                origin.x,
                origin.y + (idx as i32) * STATS_ROW_HEIGHT,
                width,
                STATS_ROW_HEIGHT,
            );
            let scissor = row_rect.intersect(&panel_clip);
            if scissor.is_empty() {
                continue;
            }
            let text = match range {
                Some((min, max)) => format!("{label} {min}-{max}"),
                None => format!("{label} -"),
            };
            part.items.push(DrawItem::Text(UiTextCmd {
                widget: stats_id,
                text: Arc::from(text),
                font: STATS_FONT,
                color: STATS_COLOR,
                border: None,
                rect: row_rect,
                h_align: 0,
                v_align: 0,
                multiline: false,
                row_space: 0,
                scissor,
            }));
            part.stats.texts += 1;
        }
    }

    fn handle_f3_stat_click(
        &mut self,
        shell: &DawnUiShell,
        session: &GameSession,
        pointer: PointI,
        modifiers: Modifiers,
    ) -> bool {
        let Some(screen) = topmost_item_screen(shell, pointer) else {
            return false;
        };
        if !is_f3_screen_hash(screen.hash) {
            return false;
        }
        let Some((_, panel_rect)) = f3_stat_panel(screen) else {
            return false;
        };
        if !panel_rect.contains(pointer) {
            return false;
        }
        let state = session.local_stat_allocation_state();
        let controls_visible = state
            .as_ref()
            .is_some_and(StatAllocationDraft::controls_visible);
        let geom = StatAllocationGeometry::for_screen(screen, panel_rect);
        let Some(hit) = stat_allocation_hit(&geom, controls_visible, pointer) else {
            return false;
        };

        match hit {
            StatHit::Add(row_idx) => {
                let idx = row_idx;
                if modifiers.shift {
                    if let Some(state) = state.as_ref() {
                        if StatAllocationDraft::is_fatigued(state) {
                            self.stat_draft.fatigue_warning = true;
                            self.pending_stat_action = StatAllocationAction::FatigueBlocked;
                        } else {
                            self.stat_draft.fatigue_warning = false;
                            self.stat_draft.shift_bulk_stat = Some(idx);
                            self.shift_bulk_input.clear();
                        }
                    }
                } else {
                    self.stat_draft.shift_bulk_stat = None;
                    self.shift_bulk_input.clear();
                    if let Some(state) = state.as_ref() {
                        let action = self.stat_draft.on_add(state, idx, 1);
                        self.queue_stat_action(action);
                    }
                }
            }
            StatHit::Sub(row_idx) => {
                let idx = row_idx;
                self.stat_draft.shift_bulk_stat = None;
                self.shift_bulk_input.clear();
                if let Some(state) = state.as_ref() {
                    let action = self.stat_draft.on_sub(state, idx);
                    self.queue_stat_action(action);
                }
            }
            StatHit::Confirm => {
                self.stat_draft.shift_bulk_stat = None;
                self.shift_bulk_input.clear();
                if let Some(state) = state.as_ref() {
                    let action = self.stat_draft.on_confirm(state);
                    self.queue_stat_action(action);
                }
            }
            StatHit::Cancel => {
                self.stat_draft.shift_bulk_stat = None;
                self.shift_bulk_input.clear();
                let action = self.stat_draft.on_cancel();
                self.queue_stat_action(action);
            }
        }
        true
    }

    fn append_f3_stat_allocation(
        &self,
        screen: &OpenScreen,
        session: &GameSession,
        part: &mut DrawList,
    ) {
        const STAT_COLOR: [u8; 3] = [238, 224, 196];
        const DRAFT_COLOR: [u8; 3] = [148, 224, 168];
        const WARN_COLOR: [u8; 3] = [240, 110, 110];
        const BTN_FILL: [u8; 4] = [28, 34, 48, 255];
        const BTN_DISABLED_FILL: [u8; 4] = [20, 24, 34, 255];
        const BTN_BORDER: [u8; 4] = [104, 118, 142, 255];
        const BTN_TEXT: [u8; 3] = [235, 235, 235];
        const BTN_DISABLED_TEXT: [u8; 3] = [120, 128, 140];

        let Some((alloc_id, panel_clip)) = f3_stat_panel(screen) else {
            return;
        };
        let legacy_mode = has_legacy_image(screen);
        let geom = StatAllocationGeometry::for_screen(screen, panel_clip);
        let state = session.local_stat_allocation_state();
        let drafting = self.stat_draft.draft_remain.is_some();

        if !legacy_mode {
            let remain_text = match (self.stat_draft.draft_remain, state.as_ref()) {
                (Some(r), _) => format!("Remain: {r}"),
                (None, Some(s)) => match s.confirmed_remain_points {
                    Some(r) => format!("Remain: {r}"),
                    None => "Remain: -".to_string(),
                },
                (None, None) => "Remain: -".to_string(),
            };
            push_stat_text(
                part,
                alloc_id,
                &remain_text,
                if drafting { DRAFT_COLOR } else { STAT_COLOR },
                geom.header_remain,
                0,
                panel_clip,
            );
        }

        if self.stat_draft.fatigue_warning {
            push_stat_text(
                part,
                alloc_id,
                "Fatigue lock",
                WARN_COLOR,
                geom.header_status,
                2,
                panel_clip,
            );
        } else if let Some(bulk_idx) = self.stat_draft.shift_bulk_stat {
            let label = STAT_LABELS.get(bulk_idx).copied().unwrap_or("?");
            let bulk_text = format!("Bulk {label}: {}_", self.shift_bulk_input);
            push_stat_text(
                part,
                alloc_id,
                &bulk_text,
                DRAFT_COLOR,
                geom.header_status,
                2,
                panel_clip,
            );
        }

        let controls_visible = state
            .as_ref()
            .is_some_and(StatAllocationDraft::controls_visible);
        let label_color = if drafting { DRAFT_COLOR } else { STAT_COLOR };
        for (i, label) in STAT_LABELS.iter().enumerate() {
            if !legacy_mode {
                let line = if drafting {
                    format!("{label}: {}", self.stat_draft.draft_base[i])
                } else if let Some(s) = state.as_ref() {
                    format!("{label}: {}", s.effective_stats[i])
                } else {
                    format!("{label}: -")
                };
                push_stat_text(
                    part,
                    alloc_id,
                    &line,
                    label_color,
                    geom.stat_labels[i],
                    0,
                    panel_clip,
                );
            }

            if controls_visible {
                if legacy_mode {
                    let add_key = widget_image_sprite(screen, "AddAttrBtns");
                    let sub_key = widget_image_sprite(screen, "DecAttrBtns");
                    for (btn_rect, key, fallback_label) in [
                        (geom.sub_buttons[i], sub_key, "-"),
                        (geom.add_buttons[i], add_key, "+"),
                    ] {
                        if let Some(key) = key {
                            let scissor = btn_rect.intersect(&panel_clip);
                            if !scissor.is_empty() {
                                part.items.push(DrawItem::Quad(UiQuad {
                                    widget: alloc_id,
                                    key,
                                    dst: btn_rect,
                                    tint: [255, 255, 255, 255],
                                    scissor,
                                    stretch: false,
                                    src: None,
                                }));
                                part.stats.quads += 1;
                            }
                        } else {
                            append_solid_box(
                                part, alloc_id, btn_rect, BTN_FILL, BTN_BORDER, panel_clip,
                            );
                            push_stat_text(
                                part,
                                alloc_id,
                                fallback_label,
                                BTN_TEXT,
                                btn_rect,
                                1,
                                panel_clip,
                            );
                        }
                    }
                } else {
                    for (btn_rect, btn_label) in
                        [(geom.sub_buttons[i], "-"), (geom.add_buttons[i], "+")]
                    {
                        append_solid_box(
                            part, alloc_id, btn_rect, BTN_FILL, BTN_BORDER, panel_clip,
                        );
                        push_stat_text(
                            part, alloc_id, btn_label, BTN_TEXT, btn_rect, 1, panel_clip,
                        );
                    }
                }
            }
        }

        if !legacy_mode {
            let can_confirm = matches!(
                (self.stat_draft.draft_remain, state.as_ref().and_then(|s| s.confirmed_remain_points)),
                (Some(draft), Some(confirmed)) if confirmed > 0 && draft < confirmed
            );
            let confirm_fill = if can_confirm {
                BTN_FILL
            } else {
                BTN_DISABLED_FILL
            };
            let confirm_text = if can_confirm {
                BTN_TEXT
            } else {
                BTN_DISABLED_TEXT
            };
            append_solid_box(
                part,
                alloc_id,
                geom.confirm_button,
                confirm_fill,
                BTN_BORDER,
                panel_clip,
            );
            push_stat_text(
                part,
                alloc_id,
                "Confirm",
                confirm_text,
                geom.confirm_button,
                1,
                panel_clip,
            );

            let cancel_fill = if drafting {
                BTN_FILL
            } else {
                BTN_DISABLED_FILL
            };
            let cancel_text = if drafting {
                BTN_TEXT
            } else {
                BTN_DISABLED_TEXT
            };
            append_solid_box(
                part,
                alloc_id,
                geom.cancel_button,
                cancel_fill,
                BTN_BORDER,
                panel_clip,
            );
            push_stat_text(
                part,
                alloc_id,
                "Cancel",
                cancel_text,
                geom.cancel_button,
                1,
                panel_clip,
            );
        }
    }

    fn append_item_tooltip(
        &self,
        list: &mut DrawList,
        shell: &DawnUiShell,
        session: &GameSession,
        tables: Option<&ItemAttributeTables>,
        now_ms: u32,
        metrics: &dyn TextMetrics,
    ) {
        let Some((screen_id, loc, item_id)) = self.tooltips.visible(now_ms) else {
            return;
        };
        let Some(cursor) = self.last_cursor else {
            return;
        };
        let Some(screen) = shell.screens().iter().find(|s| s.id == screen_id) else {
            return;
        };
        if !shell.accepts_input(screen_id) {
            return;
        }
        if topmost_item_screen(shell, cursor).is_none_or(|top| top.id != screen_id) {
            return;
        }

        let (tooltip_widget, cell_rect) =
            if is_f4_screen_hash(screen.hash) && loc.room == self.primary_room {
                let Some((widget_id, _, _)) =
                    inventory_grid_info_for_page(&screen.tree, screen.hash, self.ext_bag_page)
                else {
                    return;
                };
                let Some(rect) = inventory_cell_rect_for_page(
                    &screen.tree,
                    screen.hash,
                    u16::from(loc.x),
                    u16::from(loc.y),
                    self.ext_bag_page,
                ) else {
                    return;
                };
                (widget_id, rect)
            } else if is_f3_screen_hash(screen.hash) && loc.room == ROOM_EQUIP && loc.x == 0 {
                let slot = EquipmentSlot::new(loc.y);
                let Some(widget_id) = equipment_slot_widget_id(&screen.tree, slot) else {
                    return;
                };
                let Some(rect) = equipment_slot_rect(&screen.tree, slot) else {
                    return;
                };
                (widget_id, rect)
            } else {
                return;
            };
        if !cell_rect.contains(cursor) {
            return;
        }

        let Some(placed) = confirmed_placed_at(session, loc) else {
            return;
        };
        if placed.item.id != item_id {
            return;
        }

        let lines = build_item_tooltip_lines_for_session(
            session,
            placed.item.key,
            Some(&placed.item),
            loc.room == ROOM_EQUIP,
            tables,
            None,
        );
        draw_item_tooltip_lines(
            list,
            tooltip_widget,
            cursor,
            shell.viewport(),
            &lines,
            [130, 140, 160, 255],
            metrics,
        );
    }

    fn location_at(
        &self,
        shell: &DawnUiShell,
        cursor: PointI,
    ) -> Option<(ScreenId, InventoryLocation)> {
        let screen = topmost_item_screen(shell, cursor)?;
        let loc = if is_f4_screen_hash(screen.hash) {
            let (x, y) =
                inventory_cell_at_for_page(&screen.tree, screen.hash, cursor, self.ext_bag_page)?;
            InventoryLocation {
                room: self.primary_room,
                x: x as u8,
                y: y as u8,
            }
        } else if is_f3_screen_hash(screen.hash) {
            equipment_slot_at(&screen.tree, cursor)?.location()
        } else {
            return None;
        };
        Some((screen.id, loc))
    }

    fn item_hit_at(
        &self,
        shell: &DawnUiShell,
        session: &GameSession,
        cursor: PointI,
    ) -> Option<(ScreenId, InventoryLocation, u32)> {
        let (screen_id, loc) = self.location_at(shell, cursor)?;
        let item_id = confirmed_item_at(session, loc)?;
        Some((screen_id, loc, item_id))
    }
}

/// One colored text run inside a [`TooltipLine`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TooltipSpan {
    pub text: String,
    pub color: [u8; 3],
}

/// One visual row in a shared item tooltip, supporting multiple inline colors without literal markup.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TooltipLine {
    pub spans: Vec<TooltipSpan>,
}

impl TooltipLine {
    /// Creates a single-color tooltip row.
    #[must_use]
    pub fn solid(text: impl Into<String>, color: [u8; 3]) -> Self {
        Self {
            spans: vec![TooltipSpan {
                text: text.into(),
                color,
            }],
        }
    }

    /// Creates a multi-span tooltip row.
    #[must_use]
    pub fn from_spans(spans: Vec<TooltipSpan>) -> Self {
        Self { spans }
    }

    /// Concatenated plain text of all spans in this row.
    #[must_use]
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for span in &self.spans {
            out.push_str(&span.text);
        }
        out
    }

    /// Returns the first span's RGB color, if any.
    #[must_use]
    pub fn first_color(&self) -> Option<[u8; 3]> {
        self.spans.first().map(|s| s.color)
    }
}

/// Inputs for formatting a shared Vietnamese item or book tooltip.
pub struct ItemTooltipInput<'a> {
    pub key: ItemKey,
    pub template: Option<&'a ItemTemplate>,
    pub instance: Option<&'a ItemInstance>,
    pub equipped: bool,
    pub tables: Option<&'a ItemAttributeTables>,
    pub item_catalog: Option<&'a ItemCatalog>,
    pub book_appendices: Option<&'a BookAppendixCatalog>,
    pub player: Option<&'a EquipEligibilityContext>,
    pub permission_ctx: Option<ItemPermissionContext>,
    pub skill_name: Option<&'a dyn Fn(u16) -> Option<&'a str>>,
    pub panel_price: Option<i32>,
    /// Equipped-only book affinity bonus from `S2C 0x34` tag `0x70` (`0x0050a1be`) -> `attr 0x18a`.
    /// See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §5.
    pub book_affinity_bonus: Option<i32>,
    pub enhance_catalog: Option<&'a EnhanceCatalog>,
}

/// Measures the bounding box `(width, height)` of `lines` including tooltip padding.
#[must_use]
pub fn measure_tooltip_lines_size(lines: &[TooltipLine], metrics: &dyn TextMetrics) -> (i32, i32) {
    let mut max_w = 0i32;
    for line in lines {
        let span_sum: i32 = line
            .spans
            .iter()
            .map(|s| metrics.advance(&s.text, TOOLTIP_FONT).max(0))
            .sum();
        let full_w = metrics.advance(&line.plain_text(), TOOLTIP_FONT).max(0);
        max_w = max_w.max(span_sum.max(full_w));
    }
    let line_height = i32::from(TOOLTIP_FONT);
    let raw_w = (max_w + TOOLTIP_PADDING_X * 2).max(8);
    let raw_h = (lines.len().max(1) as i32) * line_height + TOOLTIP_PADDING_Y * 2;
    (raw_w, raw_h)
}

/// Measures, clamps, and draws `lines` with inline per-span colors and zero literal markup.
pub fn draw_item_tooltip_lines(
    list: &mut DrawList,
    widget: WidgetId,
    cursor: PointI,
    viewport: (i32, i32),
    lines: &[TooltipLine],
    border: [u8; 4],
    metrics: &dyn TextMetrics,
) -> RectI {
    let vp_w = viewport.0.max(1);
    let vp_h = viewport.1.max(1);
    let (raw_w, raw_h) = measure_tooltip_lines_size(lines, metrics);
    let clamped_size = (raw_w.min(vp_w), raw_h.min(vp_h));
    let tooltip_rect = place_tooltip(cursor, clamped_size, RectI::new(0, 0, vp_w, vp_h));
    if lines.is_empty() {
        return tooltip_rect;
    }

    append_solid_box(
        list,
        widget,
        tooltip_rect,
        [18, 20, 28, 235],
        border,
        tooltip_rect,
    );
    let line_height = i32::from(TOOLTIP_FONT);
    let max_x = tooltip_rect.x + tooltip_rect.width - TOOLTIP_PADDING_X;
    for (row_idx, line) in lines.iter().enumerate() {
        let mut cur_x = tooltip_rect.x + TOOLTIP_PADDING_X;
        let row_y = tooltip_rect.y + TOOLTIP_PADDING_Y + (row_idx as i32) * line_height;
        for span in &line.spans {
            if span.text.is_empty() {
                continue;
            }
            let span_w = metrics.advance(&span.text, TOOLTIP_FONT).max(0);
            let avail_w = (max_x - cur_x).max(0);
            if avail_w <= 0 {
                break;
            }
            let draw_w = span_w.max(1).min(avail_w);
            list.items.push(DrawItem::Text(UiTextCmd {
                widget,
                text: Arc::from(span.text.as_str()),
                font: TOOLTIP_FONT,
                color: span.color,
                border: None,
                rect: RectI::new(cur_x, row_y, draw_w, line_height),
                h_align: 0,
                v_align: 0,
                multiline: false,
                row_space: 0,
                scissor: tooltip_rect,
            }));
            list.stats.texts += 1;
            cur_x += span_w;
        }
    }
    tooltip_rect
}

#[cfg(test)]
fn place_tooltip_clamped(
    cursor: PointI,
    viewport: (i32, i32),
    text: &str,
    metrics: &dyn TextMetrics,
) -> RectI {
    let (raw_w, raw_h) = measure_tooltip_size(text, TOOLTIP_FONT, metrics);
    let vp_w = viewport.0.max(1);
    let vp_h = viewport.1.max(1);
    // place_tooltip assumes size fits inside viewport and clamps coordinates against max - size.
    let clamped_size = (raw_w.min(vp_w), raw_h.min(vp_h));
    place_tooltip(cursor, clamped_size, RectI::new(0, 0, vp_w, vp_h))
}

fn item_sprite_key(template: Option<&ItemTemplate>) -> SpriteKey {
    template
        .and_then(ItemTemplate::resource_path)
        .filter(|path| !path.is_empty())
        .map(|path| SpriteKey::from_path_bytes(path, 0))
        .unwrap_or(SpriteKey::SOLID)
}

/// Returns `(widget_id, dst_rect, scissor_rect)` for the legacy F3 3D paperdoll viewport
/// (`RoleImg`, falling back to `SelfImage`) when Tab 0 `[Main]` is visible.
#[must_use]
pub fn f3_paperdoll_rect(tree: &UiTree) -> Option<(WidgetId, RectI, RectI)> {
    if let Some(main_id) = tree.find("Main") {
        if tree
            .widget(main_id)
            .is_some_and(|w| w.flags.contains(WidgetFlags::HIDDEN))
        {
            return None;
        }
    }
    for name in ["RoleImg", "SelfImage"] {
        let Some(id) = tree.find(name) else {
            continue;
        };
        let Some(w) = tree.widget(id) else {
            continue;
        };
        if w.absolute.width <= 0 || w.absolute.height <= 0 {
            continue;
        }
        let scissor = w.absolute.intersect(&w.clip);
        if scissor.is_empty() {
            continue;
        }
        return Some((id, w.absolute, scissor));
    }
    None
}

/// Returns `(widget_id, dst_rect, scissor_rect)` for F3 Tab 2 `TabPage_2_PetView` when visible.
#[must_use]
pub fn f3_pet_view_rect(tree: &UiTree) -> Option<(WidgetId, RectI, RectI)> {
    if tree
        .find("TabPage_2")
        .and_then(|id| tree.widget(id))
        .is_some_and(|w| w.flags.contains(WidgetFlags::HIDDEN))
    {
        return None;
    }
    let id = tree.find("TabPage_2_PetView")?;
    let w = tree.widget(id)?;
    if w.flags.contains(WidgetFlags::HIDDEN) || w.absolute.width <= 0 || w.absolute.height <= 0 {
        return None;
    }
    let scissor = w.absolute.intersect(&w.clip);
    (!scissor.is_empty()).then_some((id, w.absolute, scissor))
}

fn has_legacy_image(screen: &OpenScreen) -> bool {
    matches!(
        screen.hash,
        LEGACY_F3_FRAME_HASH | LEGACY_F4_INVENTORY_HASH | LEGACY_F4_EXT_BAG_HASH
    )
}

fn widget_image_sprite(screen: &OpenScreen, name: &str) -> Option<SpriteKey> {
    let id = screen.tree.find(name)?;
    let path = screen.tree.widget(id)?.image_path()?;
    (!path.is_empty()).then(|| SpriteKey::from_path_bytes(path, 0))
}

fn prepend_item_panel_background(screen: &OpenScreen, part: &mut DrawList) {
    if has_legacy_image(screen) {
        return;
    }
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    let clip = root.absolute.intersect(&root.clip);
    if clip.is_empty() || root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }

    let mut background = DrawList::default();
    let border = [104, 118, 142, 255];
    append_solid_box(
        &mut background,
        root.id,
        root.absolute,
        [20, 24, 34, 255],
        border,
        clip,
    );
    if screen.hash == F3_EQUIPMENT_HASH {
        for slot in screen.tree.arena().iter().filter(|widget| {
            widget.name.starts_with("EquipSlot") && !widget.flags.contains(WidgetFlags::HIDDEN)
        }) {
            let clip = slot.absolute.intersect(&slot.clip).intersect(&clip);
            if !clip.is_empty() {
                append_solid_box(
                    &mut background,
                    slot.id,
                    slot.absolute,
                    [12, 16, 24, 255],
                    border,
                    clip,
                );
            }
        }
    }
    part.items.splice(0..0, background.items);
    part.stats.quads += background.stats.quads;
}

fn push_item_marker_quad(
    part: &mut DrawList,
    widget: WidgetId,
    dst: RectI,
    template: Option<&ItemTemplate>,
) {
    let key = item_sprite_key(template);
    let tint = if key == SpriteKey::SOLID {
        FALLBACK_ITEM_MARKER_TINT
    } else {
        [255, 255, 255, 255]
    };
    part.items.push(DrawItem::Quad(UiQuad {
        widget,
        key,
        dst,
        tint,
        scissor: dst,
        stretch: true,
        src: None,
    }));
    part.stats.quads += 1;
}

fn raw_enhancement_level(item: &ItemInstance) -> Option<u8> {
    let details = item.details.as_ref()?;
    let flags = u32::from_le_bytes([
        details.fields[0x15],
        details.fields[0x16],
        details.fields[0x17],
        details.fields[0x18],
    ]);
    let identified = (flags & 0x1) != 0;
    let enhance = details.fields[0x19];
    (identified && enhance > 0).then_some(enhance)
}

/// `10_000` copper = 1 vàng, `100` = 1 bạc (`jx2_item::split_copper`); e.g. `12_345` -> `Giá: 1 vàng 23 bạc 45 đồng`.
#[must_use]
pub fn format_vietnamese_price(copper: i32) -> String {
    let d = jx2_item::split_copper(copper);
    let mut parts = Vec::new();
    if d.gold > 0 {
        parts.push(format!("{} vàng", d.gold));
    }
    if d.silver > 0 {
        parts.push(format!("{} bạc", d.silver));
    }
    if d.copper > 0 || parts.is_empty() {
        parts.push(format!("{} đồng", d.copper));
    }
    format!("Giá: {}", parts.join(" "))
}

/// Splits a rich-text affix on `<enter>`; each non-empty row takes its first span's colour, else `fallback`.
#[must_use]
pub fn split_affix_rich_text(text: &str, fallback: [u8; 3]) -> Vec<(String, [u8; 3])> {
    split_affix_rich_text_spans(text, fallback)
        .into_iter()
        .map(|line| {
            let color = line
                .spans
                .iter()
                .find(|s| !s.text.trim().is_empty())
                .map_or(fallback, |s| s.color);
            (line.plain_text(), color)
        })
        .collect()
}

// Legacy KItem::GetDesc durability display gate (0x004b4f42..0x004b5076);
// see docs/evidence/item-tooltip-formatting.md.
fn should_display_durability(item: &ItemInstance) -> bool {
    if item.key.genre != 0 || matches!(item.key.detail, 0x69 | 0x6b | 0x70 | 0x77..=0x79 | 0x7a) {
        return false;
    }
    let Some(details) = item.details.as_ref() else {
        return false;
    };
    let flags = u32::from_le_bytes([
        details.fields[0x15],
        details.fields[0x16],
        details.fields[0x17],
        details.fields[0x18],
    ]);
    (flags & 0x1) != 0 && (flags & 0x10000) == 0
}

const TOOLTIP_COLOR_TITLE: [u8; 3] = [238, 224, 196];
const TOOLTIP_COLOR_UNIDENTIFIED: [u8; 3] = [72, 141, 255];
const TOOLTIP_COLOR_NORMAL: [u8; 3] = [220, 220, 220];
const TOOLTIP_COLOR_UNMET: [u8; 3] = [235, 90, 90];
const TOOLTIP_COLOR_GRAY: [u8; 3] = [156, 161, 170];
const TOOLTIP_COLOR_AFFIX_ACTIVE: [u8; 3] = [130, 214, 165];
const TOOLTIP_COLOR_DESC: [u8; 3] = [210, 200, 170];
const TOOLTIP_COLOR_PRICE: [u8; 3] = [220, 200, 140];
const TOOLTIP_COLOR_HBLUE: [u8; 3] = [100, 100, 255];
const TOOLTIP_COLOR_GOLD: [u8; 3] = [249, 193, 21];

const BOOK_AFFINITY_LABELS: [&str; 4] = [
    "Công kích ngoại công chủ động tăng",
    "Công kích nội công chủ động tăng",
    "Hỗ trợ tấn công tăng",
    "Hỗ trợ phòng ngự tăng",
];

fn figure_display_name(figure: i16) -> Option<&'static str> {
    match figure {
        0 => Some("Nam tiêu chuẩn"),
        1 => Some("Nam khôi ngô"),
        2 => Some("Nữ gợi cảm"),
        3 => Some("Nữ kiều nữ"),
        _ => None,
    }
}

fn split_affix_rich_text_spans(text: &str, fallback: [u8; 3]) -> Vec<TooltipLine> {
    use jx2_text::rich_text::{Rgba8, RichText, TextContext};
    let ctx = TextContext {
        default_color: Rgba8::rgb(fallback[0], fallback[1], fallback[2]),
        ..Default::default()
    };
    let rich = RichText::parse(text, &ctx);
    let mut rows: Vec<Vec<TooltipSpan>> = vec![Vec::new()];
    for span in &rich.spans {
        let color = [span.style.color.r, span.style.color.g, span.style.color.b];
        for (i, piece) in span.text.split('\n').enumerate() {
            if i > 0 {
                rows.push(Vec::new());
            }
            if piece.is_empty() {
                continue;
            }
            let row = rows.last_mut().expect("rows is never empty");
            if let Some(last) = row.last_mut().filter(|s| s.color == color) {
                last.text.push_str(piece);
            } else {
                row.push(TooltipSpan {
                    text: piece.to_string(),
                    color,
                });
            }
        }
    }
    rows.into_iter()
        .filter(|spans| spans.iter().any(|s| !s.text.trim().is_empty()))
        .map(TooltipLine::from_spans)
        .collect()
}

/// Builds Vietnamese tooltip lines for any item instance or template preview using `GameSession` context.
#[must_use]
pub fn build_item_tooltip_lines_for_session(
    session: &GameSession,
    key: ItemKey,
    instance: Option<&ItemInstance>,
    equipped: bool,
    tables: Option<&ItemAttributeTables>,
    panel_price: Option<i32>,
) -> Vec<TooltipLine> {
    let item_catalog = session.item_catalog();
    let template = item_catalog.and_then(|catalog| catalog.get(key));
    let book_appendices = session.book_appendix_catalog();
    let player = session.local_equip_context();
    let skill_lookup = |skill_id: u16| session.skill_display_name(skill_id);
    let permission_ctx = instance.map(|inst| {
        ItemPermissionContext::from_item_with_recycle_table(inst, session.equip_recycle_table())
    });
    build_item_tooltip_lines(&ItemTooltipInput {
        key,
        template,
        instance,
        equipped,
        tables,
        item_catalog,
        book_appendices,
        player: player.as_ref(),
        permission_ctx,
        skill_name: Some(&skill_lookup),
        panel_price,
        book_affinity_bonus: None,
        enhance_catalog: session.enhance_catalog(),
    })
}

/// Formats Vietnamese tooltip lines for either a concrete item instance or a template-only preview.
/// See `docs/evidence/item-tooltip-formatting.md` and `docs/evidence/f5-book-appendices-and-subbook.md`.
#[must_use]
pub fn build_item_tooltip_lines(input: &ItemTooltipInput<'_>) -> Vec<TooltipLine> {
    let resolved = match (input.instance, input.tables) {
        (Some(inst), Some(tables)) => Some(resolve_item_attributes(
            tables,
            input.template,
            inst,
            ItemAttributeContext {
                equipped: input.equipped,
                trigger_active: None,
            },
        )),
        _ => None,
    };
    let enhance = match &resolved {
        Some(r) => r.enhancement_level,
        None => input.instance.and_then(raw_enhancement_level),
    };
    let base_name = input
        .template
        .map(ItemTemplate::name)
        .filter(|name| !name.is_empty())
        .unwrap_or("Unknown item");
    let title = match enhance {
        Some(level) => format!("[+{level}] {base_name}"),
        None => base_name.to_string(),
    };
    // See docs/evidence/item-tooltip-formatting.md (U-22-25-1: BAttr when unidentified).
    let unidentified = input
        .instance
        .and_then(|inst| inst.details.as_ref())
        .is_some_and(|d| (d.fields[0x15] & 0x1) == 0);
    let title_color = if unidentified {
        TOOLTIP_COLOR_UNIDENTIFIED
    } else {
        TOOLTIP_COLOR_TITLE
    };
    let mut lines = vec![TooltipLine::solid(title, title_color)];

    // Book-specific header and appendix listing for main (0x6b) and sub-books (0x70) with instance details.
    let is_book = input.key.genre == 0 && matches!(input.key.detail, 0x6b | 0x70);
    if is_book {
        if let Some(book_details) = input
            .instance
            .and_then(|inst| inst.details.as_ref())
            .map(BookItemDetails::from_raw)
        {
            lines.push(TooltipLine::solid(
                format!("Cấp: {}", book_details.level),
                TOOLTIP_COLOR_NORMAL,
            ));
            if let Some(book_catalog) = input.book_appendices {
                let next_practice =
                    book_catalog.next_level_practice(input.key.particular, book_details.level);
                lines.push(TooltipLine::solid(
                    format!("Luyện: {}/{next_practice}", book_details.practice),
                    TOOLTIP_COLOR_NORMAL,
                ));
            }
            if book_details.page_count > 0 {
                // Used pages = last positive signed socket's 1-based index (including after gaps);
                // see docs/evidence/item-tooltip-formatting.md (`0x00571620..0x00571849`).
                let mut used_pages: u8 = 0;
                for (slot, &raw_p) in book_details.socketed_jue_particulars.iter().enumerate() {
                    if (raw_p as i16) > 0 {
                        used_pages = (slot as u8) + 1;
                    }
                }
                lines.push(TooltipLine::solid(
                    format!(
                        "Bảng phụ lục: {}/{}",
                        used_pages % 10,
                        book_details.page_count % 10
                    ),
                    TOOLTIP_COLOR_NORMAL,
                ));
            }
        }
    }

    // Template stats remain independent of attribute tables.
    if let Some(tmpl) = input.template {
        if let Some((outer, inner)) = tmpl.defense() {
            if outer > 0 {
                lines.push(TooltipLine::solid(
                    format!("Ngoại phòng: +{outer}"),
                    TOOLTIP_COLOR_NORMAL,
                ));
            }
            if inner > 0 {
                lines.push(TooltipLine::solid(
                    format!("Nội phòng: +{inner}"),
                    TOOLTIP_COLOR_NORMAL,
                ));
            }
        }
        if let Some((min, max)) = tmpl.outer_damage().filter(|&(_, max)| max > 0) {
            lines.push(TooltipLine::solid(
                format!("Ngoại công: {min}-{max}"),
                TOOLTIP_COLOR_NORMAL,
            ));
        }
        if let Some((min, max)) = tmpl.inner_damage().filter(|&(_, max)| max > 0) {
            lines.push(TooltipLine::solid(
                format!("Nội công: {min}-{max}"),
                TOOLTIP_COLOR_NORMAL,
            ));
        }
        if let Some(secs) = tmpl.consumable_duration_secs().filter(|&s| s > 0) {
            lines.push(TooltipLine::solid(
                format!("Thời gian duy trì: {secs} giây"),
                TOOLTIP_COLOR_NORMAL,
            ));
        }
        if let Some(weight) = tmpl.weight() {
            lines.push(TooltipLine::solid(
                format!("Nặng: {weight}"),
                TOOLTIP_COLOR_NORMAL,
            ));
        }
    }

    if let (Some(inst), Some(res)) = (input.instance, resolved.as_ref()) {
        if should_display_durability(inst) {
            if let ItemDurability::Known {
                current,
                maximum,
                condition,
            } = res.durability
            {
                let color = if condition == DurabilityCondition::Broken {
                    TOOLTIP_COLOR_UNMET
                } else {
                    TOOLTIP_COLOR_NORMAL
                };
                lines.push(TooltipLine::solid(
                    format!("Độ bền: {current}/{maximum}"),
                    color,
                ));
            }
        }
    }

    // Requirements (independent of attribute tables).
    if let Some(tmpl) = input.template {
        if let Some(base_lv) = tmpl.required_level().filter(|&lv| lv > 0) {
            let (effective_req, unmet) = match input.player {
                Some(player) => {
                    let eff = (base_lv - i32::from(player.equip_level_reduction)).max(1);
                    let unmet = player.reborn_count.is_some_and(|reborn| {
                        let combined = i32::from(player.level) + i32::from(reborn) * 100;
                        combined < eff
                    });
                    (eff, unmet)
                }
                None => (base_lv.max(1), false),
            };
            let color = if unmet {
                TOOLTIP_COLOR_UNMET
            } else {
                TOOLTIP_COLOR_NORMAL
            };
            lines.push(TooltipLine::solid(
                format!(
                    "Cần: {} chuyển {} cấp",
                    effective_req / 100,
                    effective_req % 100
                ),
                color,
            ));
        }
        match tmpl.required_sex() {
            Some(1) => {
                let color = if input.player.is_some_and(|p| p.sex != 1) {
                    TOOLTIP_COLOR_UNMET
                } else {
                    TOOLTIP_COLOR_NORMAL
                };
                lines.push(TooltipLine::solid("Yêu cầu giới tính: Nam", color));
            }
            Some(2) => {
                let color = if input.player.is_some_and(|p| p.sex != 2) {
                    TOOLTIP_COLOR_UNMET
                } else {
                    TOOLTIP_COLOR_NORMAL
                };
                lines.push(TooltipLine::solid("Yêu cầu giới tính: Nữ", color));
            }
            _ => {}
        }
        let req_figure = tmpl.required_figure();
        if let Some(fig_name) = figure_display_name(req_figure) {
            let color = if input
                .player
                .is_some_and(|p| i16::from(p.figure) != req_figure)
            {
                TOOLTIP_COLOR_UNMET
            } else {
                TOOLTIP_COLOR_NORMAL
            };
            lines.push(TooltipLine::solid(
                format!("Yêu cầu hình thể: {fig_name}"),
                color,
            ));
        }
        if let Some(req_route) = tmpl.required_route().filter(|&r| (1..=32).contains(&r)) {
            match input.player {
                Some(player) => {
                    // Legacy `0x004b58d6..0x004b596a` shows route only on mismatch when player context is present.
                    if i16::from(player.route) != req_route {
                        lines.push(TooltipLine::solid(
                            format!("Yêu cầu lưu phái: {}", jx2_app::route_name(req_route as u8)),
                            TOOLTIP_COLOR_UNMET,
                        ));
                    }
                }
                None => {
                    lines.push(TooltipLine::solid(
                        format!("Yêu cầu lưu phái: {}", jx2_app::route_name(req_route as u8)),
                        TOOLTIP_COLOR_NORMAL,
                    ));
                }
            }
        }
    }

    // Book mastery, four affinity rows, and grouped Gold socketed `yếu quyết` names (`0x00571890`).
    if is_book {
        if let Some(book_details) = input
            .instance
            .and_then(|inst| inst.details.as_ref())
            .map(BookItemDetails::from_raw)
        {
            if book_details.book_skill_level > 0 {
                if let Some(skill_id) = input
                    .template
                    .and_then(ItemTemplate::miji_skill_id)
                    .and_then(|id| u16::try_from(id).ok())
                    .filter(|&id| id > 0)
                {
                    if let Some(skill_name) = input
                        .skill_name
                        .and_then(|lookup| lookup(skill_id))
                        .filter(|name| !name.is_empty())
                    {
                        lines.push(TooltipLine::from_spans(vec![
                            TooltipSpan {
                                text: "Tâm pháp võ công ".to_string(),
                                color: TOOLTIP_COLOR_NORMAL,
                            },
                            TooltipSpan {
                                text: skill_name.to_string(),
                                color: TOOLTIP_COLOR_GOLD,
                            },
                            TooltipSpan {
                                text: " lĩnh hội được ".to_string(),
                                color: TOOLTIP_COLOR_NORMAL,
                            },
                            TooltipSpan {
                                text: book_details.book_skill_level.to_string(),
                                color: TOOLTIP_COLOR_HBLUE,
                            },
                            TooltipSpan {
                                text: " thành.".to_string(),
                                color: TOOLTIP_COLOR_NORMAL,
                            },
                        ]));
                    }
                }
            }

            if book_details.page_count > 0 {
                let bonus = if input.equipped {
                    input.book_affinity_bonus.filter(|&b| b != 0)
                } else {
                    None
                };
                for (idx, label) in BOOK_AFFINITY_LABELS.iter().enumerate() {
                    let pct = book_details.affinities[idx];
                    let text = match bonus {
                        Some(b) => format!("{label} {pct}%{b:+}%"),
                        None => format!("{label} {pct}%"),
                    };
                    lines.push(TooltipLine::solid(text, TOOLTIP_COLOR_HBLUE));

                    let target_type = (idx as i32) + 1;
                    if let (Some(item_catalog), Some(book_catalog)) =
                        (input.item_catalog, input.book_appendices)
                    {
                        for &raw_p in &book_details.socketed_jue_particulars {
                            if (raw_p as i16) <= 0 {
                                continue;
                            }
                            let Some(jue_tmpl) = item_catalog.get(ItemKey {
                                genre: 2,
                                detail: 6,
                                particular: raw_p,
                            }) else {
                                continue;
                            };
                            let Some(addenda_id) = jue_tmpl.addenda_id() else {
                                continue;
                            };
                            let Some(addenda) = book_catalog.get_addenda(addenda_id) else {
                                continue;
                            };
                            if addenda.addenda_type == target_type && !jue_tmpl.name().is_empty() {
                                lines.push(TooltipLine::solid(jue_tmpl.name(), TOOLTIP_COLOR_GOLD));
                            }
                        }
                    }
                }
            }
        }
    }

    if let Some(resolved) = resolved {
        for affix in resolved.formatted_affixes {
            let fallback = match affix.state {
                ItemAffixState::Active => TOOLTIP_COLOR_AFFIX_ACTIVE,
                ItemAffixState::Inactive | ItemAffixState::Unknown => TOOLTIP_COLOR_GRAY,
            };
            lines.extend(split_affix_rich_text_spans(&affix.text, fallback));
        }
        if let Some(suit_id) = resolved.bagua_suit_id {
            if let Some(suit_name) = input
                .enhance_catalog
                .and_then(|cat| cat.suit_name(suit_id))
                .filter(|name| !name.is_empty())
            {
                lines.push(TooltipLine::solid(suit_name, TOOLTIP_COLOR_GOLD));
            }
        }
        if resolved.has_expire_flag {
            // Legacy expiry date format string is not yet anchored in docs/evidence/item-tooltip-formatting.md.
            // TODO(FEAT-14-15): verify exact legacy expiry formatting at 0x004b6f60.
            if let Some(ts) = resolved.expire_time {
                lines.push(TooltipLine::solid(
                    format!("Hết hạn: {ts}"),
                    TOOLTIP_COLOR_UNMET,
                ));
            }
        }
    }

    // Flavor text (`Thuyết minh`), independent of attribute tables.
    if let Some(desc) = input
        .template
        .and_then(ItemTemplate::description)
        .filter(|d| !d.is_empty())
    {
        lines.push(TooltipLine::solid(desc, TOOLTIP_COLOR_DESC));
    }

    // Permissions in legacy order (`Bán tiệm`, `Giao dịch`, `Vứt bỏ`, `Tách`), with disabled tokens gray.
    let perm_ctx = input.permission_ctx.unwrap_or_else(|| {
        input
            .instance
            .map(ItemPermissionContext::from_item)
            .unwrap_or_default()
    });
    let perms = evaluate_item_permissions(input.template, perm_ctx);
    let perm_tokens = [
        ("Bán tiệm", perms.sell),
        ("Giao dịch", perms.trade),
        ("Vứt bỏ", perms.drop),
        ("Tách", perms.split),
    ];
    let mut perm_spans = Vec::new();
    for (label, state) in perm_tokens {
        let color = match state {
            ItemPermissionState::Allowed => TOOLTIP_COLOR_NORMAL,
            ItemPermissionState::Denied => TOOLTIP_COLOR_GRAY,
            ItemPermissionState::Unknown => continue,
        };
        if !perm_spans.is_empty() {
            perm_spans.push(TooltipSpan {
                text: ", ".to_string(),
                color: TOOLTIP_COLOR_NORMAL,
            });
        }
        perm_spans.push(TooltipSpan {
            text: label.to_string(),
            color,
        });
    }
    if !perm_spans.is_empty() {
        lines.push(TooltipLine::from_spans(perm_spans));
    }

    // Panel offer price overrides template price; independent of attribute tables.
    if let Some(price) = input
        .panel_price
        .or_else(|| input.template.and_then(ItemTemplate::price))
        .filter(|&p| p > 0)
    {
        lines.push(TooltipLine::solid(
            format_vietnamese_price(price),
            TOOLTIP_COLOR_PRICE,
        ));
    }

    lines
}

fn confirmed_placed_at(session: &GameSession, loc: InventoryLocation) -> Option<&PlacedItem> {
    if loc.room == ROOM_EQUIP {
        if loc.x != 0 {
            return None;
        }
        return session
            .equipment_view()?
            .equipped(EquipmentSlot::new(loc.y));
    }
    let view = session.inventory()?.room_view(loc.room)?;
    if loc.x >= view.width || loc.y >= view.height {
        return None;
    }
    let idx = usize::from(loc.y) * usize::from(view.width) + usize::from(loc.x);
    view.cells.get(idx).copied().flatten()
}

fn confirmed_item_at(session: &GameSession, loc: InventoryLocation) -> Option<u32> {
    confirmed_placed_at(session, loc).map(|placed| placed.item.id)
}

fn equipment_slot_widget_id(tree: &UiTree, slot: EquipmentSlot) -> Option<WidgetId> {
    let idx = slot.index();
    tree.find(&format!("EquipSlot{idx}"))
        .or_else(|| tree.find(&format!("Obj_{idx}")))
}

fn equipment_slot_at(tree: &UiTree, cursor: PointI) -> Option<EquipmentSlot> {
    let hit = tree.hit_test(cursor)?;
    let name = tree.widget(hit)?.name.as_ref();
    let idx = name
        .strip_prefix("EquipSlot")
        .or_else(|| name.strip_prefix("Obj_"))?
        .parse::<u8>()
        .ok()?;
    let slot = EquipmentSlot::new(idx);
    equipment_slot_rect(tree, slot)?
        .contains(cursor)
        .then_some(slot)
}

fn inventory_grid_info_for_page(
    tree: &UiTree,
    screen_hash: u32,
    ext_bag_page: usize,
) -> Option<(WidgetId, u16, u16)> {
    let id = tree.find("ItemGrid").or_else(|| tree.find("ItemBox"))?;
    let grid = tree.widget(id)?;
    if grid.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let spec = matrix_spec(grid)?;
    if screen_hash == LEGACY_F4_EXT_BAG_HASH {
        let visible_rows = spec.v_units;
        let page_rows = u16::try_from(ext_bag_page)
            .unwrap_or(u16::MAX)
            .saturating_mul(visible_rows);
        Some((id, EXT_BAG_BASE_ROW.saturating_add(page_rows), visible_rows))
    } else {
        Some((id, 0, spec.v_units.min(INVENTORY_GRID_ROWS)))
    }
}

#[must_use]
pub fn ext_bag_visible_rows(tree: &UiTree) -> Option<usize> {
    inventory_grid_info_for_page(tree, LEGACY_F4_EXT_BAG_HASH, 0)
        .map(|(_, _, rows)| usize::from(rows))
}

fn inventory_cell_rect_for_page(
    tree: &UiTree,
    screen_hash: u32,
    x: u16,
    y: u16,
    ext_bag_page: usize,
) -> Option<RectI> {
    if x >= INVENTORY_GRID_COLS {
        return None;
    }
    let (id, y_offset, visible_rows) =
        inventory_grid_info_for_page(tree, screen_hash, ext_bag_page)?;
    if y < y_offset || y >= y_offset.saturating_add(visible_rows) {
        return None;
    }
    let grid = tree.widget(id)?;
    let spec = matrix_spec(grid)?;
    let rect = MatrixGeometry::new(grid.absolute, &spec)?
        .slot_rect(x, y - y_offset)?
        .intersect(&grid.clip);
    (rect.width > 0 && rect.height > 0).then_some(rect)
}

fn inventory_cell_at_for_page(
    tree: &UiTree,
    screen_hash: u32,
    cursor: PointI,
    ext_bag_page: usize,
) -> Option<(u16, u16)> {
    let (_, y_offset, visible_rows) =
        inventory_grid_info_for_page(tree, screen_hash, ext_bag_page)?;
    for y in y_offset..y_offset.saturating_add(visible_rows) {
        for x in 0..INVENTORY_GRID_COLS {
            if inventory_cell_rect_for_page(tree, screen_hash, x, y, ext_bag_page)
                .is_some_and(|r| r.contains(cursor))
            {
                return Some((x, y));
            }
        }
    }
    None
}

/// Returns the clipped screen-space rect for F4 inventory cell `(x, y)`.
#[cfg(test)]
pub(crate) fn inventory_cell_rect(tree: &UiTree, x: u16, y: u16) -> Option<RectI> {
    let hash = if tree.find("ItemBox").is_some() {
        LEGACY_F4_INVENTORY_HASH
    } else {
        F4_INVENTORY_HASH
    };
    inventory_cell_rect_for_page(tree, hash, x, y, 0)
}

/// Returns the F4 inventory cell `(x, y)` containing `cursor`, excluding border gaps.
#[cfg(test)]
pub(crate) fn inventory_cell_at(tree: &UiTree, cursor: PointI) -> Option<(u16, u16)> {
    let hash = if tree.find("ItemBox").is_some() {
        LEGACY_F4_INVENTORY_HASH
    } else {
        F4_INVENTORY_HASH
    };
    inventory_cell_at_for_page(tree, hash, cursor, 0)
}

/// Returns the clipped screen-space rect for an F3 `EquipSlot{index}` or `Obj_{index}` widget.
pub(crate) fn equipment_slot_rect(tree: &UiTree, slot: EquipmentSlot) -> Option<RectI> {
    let id = equipment_slot_widget_id(tree, slot)?;
    let widget = tree.widget(id)?;
    if widget.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let rect = widget.absolute.intersect(&widget.clip);
    (rect.width > 0 && rect.height > 0).then_some(rect)
}

#[derive(Debug, Clone, Copy)]
struct StatAllocationGeometry {
    header_remain: RectI,
    header_status: RectI,
    stat_labels: [RectI; STAT_COUNT],
    sub_buttons: [RectI; STAT_COUNT],
    add_buttons: [RectI; STAT_COUNT],
    confirm_button: RectI,
    cancel_button: RectI,
}

impl StatAllocationGeometry {
    fn for_screen(screen: &OpenScreen, panel: RectI) -> Self {
        if !has_legacy_image(screen) {
            return Self::new(panel);
        }
        let widget_rect = |name: &str| {
            screen
                .tree
                .find(name)
                .and_then(|id| screen.tree.widget(id))
                .map(|w| w.absolute)
        };
        let Some(add_rect) = widget_rect("AddAttrBtns") else {
            return Self::new(panel);
        };
        let Some(sub_rect) = widget_rect("DecAttrBtns") else {
            return Self::new(panel);
        };
        let confirm_button = widget_rect("BtnAttribPointModifyOK")
            .unwrap_or_else(|| RectI::new(panel.x + 16, panel.bottom() - 48, 60, 22));
        let cancel_button = widget_rect("BtnAttribPointModifyCancel")
            .unwrap_or_else(|| RectI::new(confirm_button.right() + 8, confirm_button.y, 60, 22));

        let btn_h = add_rect.height.max(14);
        let btn_w = add_rect.width.max(14);
        let sub_w = sub_rect.width.max(14);
        let step = screen
            .tree
            .find("TextAttrs")
            .and_then(|id| screen.tree.widget(id))
            .and_then(|w| w.props.get_i32("_YOffset"))
            .filter(|&y| y > 0)
            .unwrap_or_else(|| {
                ((confirm_button.y - add_rect.y - 6) / (STAT_COUNT as i32)).clamp(btn_h + 2, 26)
            });
        let label_left = panel.x + 16;
        let label_right = sub_rect.x.min(add_rect.x) - 4;
        let label_w = (label_right - label_left).max(60);

        let mut stat_labels = [RectI::default(); STAT_COUNT];
        let mut sub_buttons = [RectI::default(); STAT_COUNT];
        let mut add_buttons = [RectI::default(); STAT_COUNT];
        for i in 0..STAT_COUNT {
            let row_y = add_rect.y + (i as i32) * step;
            stat_labels[i] = RectI::new(label_left, row_y, label_w, btn_h);
            sub_buttons[i] = RectI::new(sub_rect.x, row_y, sub_w, btn_h);
            add_buttons[i] = RectI::new(add_rect.x, row_y, btn_w, btn_h);
        }

        let header_remain = widget_rect("AttribPoint")
            .map(|r| {
                RectI::new(
                    r.x.max(panel.x + 16),
                    r.y,
                    r.width.max(76),
                    r.height.max(16),
                )
            })
            .unwrap_or_else(|| RectI::new(label_left, add_rect.y - 22, 84, 16));
        let header_status = RectI::new(
            panel.x + 16,
            confirm_button.bottom() + 4,
            (panel.width - 28).max(40),
            16,
        );

        Self {
            header_remain,
            header_status,
            stat_labels,
            sub_buttons,
            add_buttons,
            confirm_button,
            cancel_button,
        }
    }

    fn new(panel: RectI) -> Self {
        let mut stat_labels = [RectI::default(); STAT_COUNT];
        let mut sub_buttons = [RectI::default(); STAT_COUNT];
        let mut add_buttons = [RectI::default(); STAT_COUNT];
        for i in 0..STAT_COUNT {
            let row_y = panel.y + 14 + (i as i32) * 13;
            stat_labels[i] = RectI::new(panel.x + 4, row_y, 184, 13);
            sub_buttons[i] = RectI::new(panel.x + 194, row_y, 20, 12);
            add_buttons[i] = RectI::new(panel.x + 218, row_y, 20, 12);
        }
        Self {
            header_remain: RectI::new(panel.x + 4, panel.y, 92, 14),
            header_status: RectI::new(panel.x + 98, panel.y, (panel.width - 102).max(0), 14),
            stat_labels,
            sub_buttons,
            add_buttons,
            confirm_button: RectI::new(panel.x + 4, panel.y + 80, 114, 15),
            cancel_button: RectI::new(panel.x + 128, panel.y + 80, 114, 15),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StatHit {
    Add(usize),
    Sub(usize),
    Confirm,
    Cancel,
}

fn stat_allocation_hit(
    geom: &StatAllocationGeometry,
    controls_visible: bool,
    cursor: PointI,
) -> Option<StatHit> {
    if controls_visible {
        for i in 0..STAT_COUNT {
            if geom.sub_buttons[i].contains(cursor) {
                return Some(StatHit::Sub(i));
            }
            if geom.add_buttons[i].contains(cursor) {
                return Some(StatHit::Add(i));
            }
        }
    }
    if geom.confirm_button.contains(cursor) {
        return Some(StatHit::Confirm);
    }
    if geom.cancel_button.contains(cursor) {
        return Some(StatHit::Cancel);
    }
    None
}

fn f3_stat_panel(screen: &OpenScreen) -> Option<(WidgetId, RectI)> {
    let id = screen
        .tree
        .find("StatAllocation")
        .or_else(|| screen.tree.find("AttributePad"))?;
    let widget = screen.tree.widget(id)?;
    if widget.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let rect = widget.absolute.intersect(&widget.clip);
    (!rect.is_empty()).then_some((id, rect))
}

fn f3_stat_accepts_input(shell: &DawnUiShell) -> bool {
    if shell.has_focused_edit() {
        return false;
    }
    shell.screens().iter().rev().any(|screen| {
        shell.accepts_input(screen.id)
            && is_f3_screen_hash(screen.hash)
            && f3_stat_panel(screen).is_some()
    })
}

fn push_stat_text(
    part: &mut DrawList,
    widget: WidgetId,
    text: &str,
    color: [u8; 3],
    rect: RectI,
    h_align: u8,
    panel_clip: RectI,
) {
    let scissor = rect.intersect(&panel_clip);
    if scissor.is_empty() {
        return;
    }
    part.items.push(DrawItem::Text(UiTextCmd {
        widget,
        text: Arc::from(text),
        font: TOOLTIP_FONT,
        color,
        border: None,
        rect,
        h_align,
        v_align: 1,
        multiline: false,
        row_space: 0,
        scissor,
    }));
    part.stats.texts += 1;
}

/// Returns the topmost F3 or F4 screen hit at `cursor`, respecting modals and overlapping windows.
pub(crate) fn topmost_item_screen(shell: &DawnUiShell, cursor: PointI) -> Option<&OpenScreen> {
    for screen in shell.screens().iter().rev() {
        if !shell.accepts_input(screen.id) {
            break;
        }
        if screen.tree.hit_test(cursor).is_some() {
            return (is_f3_screen_hash(screen.hash) || is_f4_screen_hash(screen.hash))
                .then_some(screen);
        }
    }
    None
}

/// Returns the bag cell `(x, y)` under `cursor` on the topmost visible F4 inventory or extension bag screen.
pub fn f4_bag_cell_at_for_page(
    shell: &DawnUiShell,
    cursor: PointI,
    ext_bag_page: usize,
) -> Option<(u8, u8)> {
    let screen = topmost_item_screen(shell, cursor)?;
    if !is_f4_screen_hash(screen.hash) {
        return None;
    }
    let (x, y) = inventory_cell_at_for_page(&screen.tree, screen.hash, cursor, ext_bag_page)?;
    Some((x as u8, y as u8))
}

/// Returns the bag cell `(x, y)` under `cursor` on page `0` of the topmost visible F4 screen.
pub fn f4_bag_cell_at(shell: &DawnUiShell, cursor: PointI) -> Option<(u8, u8)> {
    f4_bag_cell_at_for_page(shell, cursor, 0)
}

/// Returns the equipment slot under `cursor` on the topmost visible F3 equipment screen.
pub fn f3_equip_slot_at(shell: &DawnUiShell, cursor: PointI) -> Option<EquipmentSlot> {
    let screen = topmost_item_screen(shell, cursor)?;
    if !is_f3_screen_hash(screen.hash) {
        return None;
    }
    equipment_slot_at(&screen.tree, cursor)
}

fn push_f3_widget_text(
    screen: &OpenScreen,
    part: &mut DrawList,
    widget_name: &str,
    text: String,
    default_color: [u8; 3],
) {
    let Some(wid) = screen.tree.find(widget_name) else {
        return;
    };
    let Some(w) = screen.tree.widget(wid) else {
        return;
    };
    let scissor = w.absolute.intersect(&w.clip);
    if scissor.is_empty() {
        return;
    }
    let color = w.props.get_color("Color").unwrap_or(default_color);
    let border = w.props.get_color("BorderColor");
    let font = w
        .props
        .get_i32("Font")
        .map(|f| f.clamp(1, 200) as u16)
        .unwrap_or(12);
    let h_align = w
        .props
        .get_i32("HAlign")
        .map(|v| v.clamp(0, 2) as u8)
        .unwrap_or(0);
    let v_align = w
        .props
        .get_i32("VAlign")
        .map(|v| v.clamp(0, 2) as u8)
        .unwrap_or(0);
    part.items.push(DrawItem::Text(UiTextCmd {
        widget: wid,
        text: Arc::from(text),
        font,
        color,
        border,
        rect: w.absolute,
        h_align,
        v_align,
        multiline: false,
        row_space: 0,
        scissor,
    }));
    part.stats.texts += 1;
}

fn append_f3_exp_labels(screen: &OpenScreen, part: &mut DrawList, session: &GameSession) {
    let exp_info = session.local_experience();
    let cur_value = exp_info
        .map(|(_, exp)| exp.to_string())
        .unwrap_or_else(|| "-".to_string());
    let next_value = session
        .local_next_level_exp()
        .map_or_else(|| "-".to_string(), |v| v.to_string());
    for (name, value, default_prefix, default_color) in [
        ("TxtCurLevelExp", cur_value, "Current:", [232, 223, 84]),
        ("TxtNextLevelExp", next_value, "Next:", [255, 255, 255]),
    ] {
        let Some(wid) = screen.tree.find(name) else {
            continue;
        };
        let Some(w) = screen.tree.widget(wid) else {
            continue;
        };
        let prefix = w
            .props
            .get_text("$PrefixText")
            .filter(|p| !p.trim().is_empty())
            .unwrap_or(std::borrow::Cow::Borrowed(default_prefix));
        let text = format!("{prefix} {value}");
        push_f3_widget_text(screen, part, name, text, default_color);
    }
}

fn append_f3_identity(screen: &OpenScreen, part: &mut DrawList, session: &GameSession) {
    let identity = session.local_player_identity();
    let player_name = identity
        .as_ref()
        .map(|id| id.name.as_str())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or("-")
        .to_string();
    let sex_label = match identity.as_ref().map(|id| id.sex) {
        Some(1) => "Nam",
        Some(2) => "Nữ",
        _ => "-",
    }
    .to_string();
    push_f3_widget_text(screen, part, "WndSubTitle", player_name, [255, 255, 255]);
    push_f3_widget_text(screen, part, "WndLabel", sex_label, [255, 255, 255]);
}

fn title_list_row_height(widget: &crate::tree::Widget) -> i32 {
    let font = widget
        .props
        .get_i32("Font")
        .map(|f| f.clamp(1, 200))
        .unwrap_or(12);
    let row_space = widget
        .props
        .get_i32("RowSpace")
        .or_else(|| widget.props.get_i32("RowSpacing"))
        .unwrap_or(2);
    (font + 2 + row_space).max(14)
}

fn append_f3_tab1_base_info(
    screen: &OpenScreen,
    part: &mut DrawList,
    session: &GameSession,
    metrics: &dyn TextMetrics,
    title_dropdown_open: bool,
) {
    const DEFAULT_PREFIX_COLOR: [u8; 3] = [130, 202, 156];
    const DEFAULT_VALUE_COLOR: [u8; 3] = [255, 255, 255];

    let Some(page_id) = screen.tree.find("TabPage_1") else {
        return;
    };
    if screen
        .tree
        .widget(page_id)
        .is_none_or(|w| w.flags.contains(WidgetFlags::HIDDEN))
    {
        return;
    }

    let info = session.local_player_base_info();
    let name_val = info
        .as_ref()
        .map(|i| i.name.as_str())
        .filter(|n| !n.trim().is_empty())
        .unwrap_or("-")
        .to_string();
    let id_val = info
        .as_ref()
        .map_or_else(|| "0".to_string(), |i| i.school_points.to_string());
    let level_val = info.as_ref().map_or_else(
        || "-".to_string(),
        |i| format!("{} chuyển {} cấp", i.reborn, i.level),
    );
    let faction_val = info
        .as_ref()
        .map_or_else(|| "-".to_string(), |i| i.faction.clone());
    let cultural_val = info
        .as_ref()
        .map_or_else(|| "Không".to_string(), |i| i.cultural.clone());
    let realm_stars_val = info
        .as_ref()
        .map_or_else(|| "0 Sao".to_string(), |i| format!("{} Sao", i.realm_stars));
    let military_rank_val = info
        .as_ref()
        .map_or_else(|| "Chưa".to_string(), |i| i.military_rank.clone());
    let merit_val = info
        .as_ref()
        .map_or_else(|| "0".to_string(), |i| i.merit.to_string());
    let pk_val = info
        .as_ref()
        .map_or_else(|| "0".to_string(), |i| i.pk_value.to_string());
    let rep_val = info
        .as_ref()
        .map_or_else(|| "0".to_string(), |i| i.reputation.to_string());
    let tong_val = info
        .as_ref()
        .map_or_else(|| "Chưa".to_string(), |i| i.tong_name.clone());
    let tong_title_val = info
        .as_ref()
        .map_or_else(|| "Chưa".to_string(), |i| i.tong_title.clone());
    let true_qi_val = info
        .as_ref()
        .map_or_else(|| "0".to_string(), |i| i.true_qi.to_string());
    let prestige_val = info
        .as_ref()
        .map_or_else(|| "0".to_string(), |i| i.school_prestige.to_string());
    let charm_val = info
        .as_ref()
        .map_or_else(|| "0".to_string(), |i| i.charm.to_string());

    let entries: [(&str, String); 18] = [
        ("TabPage_1_Name", name_val),
        ("TabPage_1_Id", id_val),
        ("TabPage_1_Level", level_val),
        ("TabPage_1_Faction", faction_val),
        ("TabPage_1_Title", "-".to_string()),
        ("TabPage_1_Cultural", cultural_val),
        ("TabPage_1_Reputation", realm_stars_val),
        ("TabPage_1_FactionContri", military_rank_val),
        ("TabPage_1_WinCount", merit_val),
        ("TabPage_1_LoseCount", pk_val),
        ("TabPage_1_State", rep_val),
        ("TabPage_1_Tong", tong_val),
        ("TabPage_1_TongTitle", tong_title_val),
        ("TabPage_1_PKValue", true_qi_val),
        ("TabPage_1_Attrib", "-".to_string()),
        ("TabPage_1_FactionPrestige", prestige_val),
        ("TabPage_1_txtCharm", charm_val),
        ("TabPage_1_txtFightTeam", "-".to_string()),
    ];

    let bound_ids: Vec<(WidgetId, String)> = entries
        .into_iter()
        .filter_map(|(name, value)| Some((screen.tree.find(name)?, value)))
        .collect();
    if bound_ids.is_empty() {
        return;
    }

    let mut removed_texts = 0usize;
    part.items.retain(|item| {
        let remove = matches!(item, DrawItem::Text(cmd) if bound_ids.iter().any(|(id, _)| *id == cmd.widget));
        if remove {
            removed_texts += 1;
        }
        !remove
    });
    part.stats.texts = part.stats.texts.saturating_sub(removed_texts);

    for (wid, value) in bound_ids {
        let Some(w) = screen.tree.widget(wid) else {
            continue;
        };
        if w.flags.contains(WidgetFlags::HIDDEN) {
            continue;
        }
        let scissor = w.absolute.intersect(&w.clip);
        if scissor.is_empty() {
            continue;
        }
        let font = w
            .props
            .get_i32("Font")
            .map(|f| f.clamp(1, 200) as u16)
            .unwrap_or(12);
        let color = w.props.get_color("Color").unwrap_or(DEFAULT_VALUE_COLOR);
        let border = w.props.get_color("BorderColor");
        let h_align = w
            .props
            .get_i32("HAlign")
            .map(|v| v.clamp(0, 2) as u8)
            .unwrap_or(0);
        let v_align = w
            .props
            .get_i32("VAlign")
            .map(|v| v.clamp(0, 2) as u8)
            .unwrap_or(0);
        let prefix = w
            .props
            .get_text("$PrefixText")
            .map(|s| s.trim_end().to_string())
            .unwrap_or_default();

        if !prefix.is_empty() {
            let prefix_color = w
                .props
                .get_color("PrefixColor")
                .unwrap_or(DEFAULT_PREFIX_COLOR);
            let prefix_border = w.props.get_color("PrefixBorderColor").or(border);
            let prefix_advance = metrics.advance(&format!("{prefix} "), font).max(0);
            part.items.push(DrawItem::Text(UiTextCmd {
                widget: wid,
                text: Arc::from(prefix),
                font,
                color: prefix_color,
                border: prefix_border,
                rect: w.absolute,
                h_align: 0,
                v_align,
                multiline: false,
                row_space: 0,
                scissor,
            }));
            part.stats.texts += 1;

            let val_width =
                (w.absolute.width - prefix_advance).max(metrics.advance(&value, font).max(40));
            let val_rect = RectI::new(
                w.absolute.x + prefix_advance,
                w.absolute.y,
                val_width,
                w.absolute.height,
            );
            let val_scissor = val_rect.intersect(&w.clip);
            if !val_scissor.is_empty() && !value.is_empty() {
                part.items.push(DrawItem::Text(UiTextCmd {
                    widget: wid,
                    text: Arc::from(value),
                    font,
                    color,
                    border,
                    rect: val_rect,
                    h_align: 0,
                    v_align,
                    multiline: false,
                    row_space: 0,
                    scissor: val_scissor,
                }));
                part.stats.texts += 1;
            }
        } else if !value.is_empty() {
            part.items.push(DrawItem::Text(UiTextCmd {
                widget: wid,
                text: Arc::from(value),
                font,
                color,
                border,
                rect: w.absolute,
                h_align,
                v_align,
                multiline: false,
                row_space: 0,
                scissor,
            }));
            part.stats.texts += 1;
        }
    }

    if title_dropdown_open {
        if let (Some(list_id), Some(info)) = (screen.tree.find("TabPage_1_TitleList_List"), info) {
            if let Some(w) = screen.tree.widget(list_id) {
                if !w.flags.contains(WidgetFlags::HIDDEN) {
                    let scissor = w.absolute.intersect(&w.clip);
                    if !scissor.is_empty() {
                        part.items.push(DrawItem::Quad(UiQuad {
                            widget: list_id,
                            key: SpriteKey::SOLID,
                            dst: w.absolute,
                            src: None,
                            tint: [18, 18, 22, 235],
                            scissor,
                            stretch: true,
                        }));
                        part.stats.quads += 1;

                        let font = w
                            .props
                            .get_i32("Font")
                            .map(|f| f.clamp(1, 200) as u16)
                            .unwrap_or(12);
                        let row_h = title_list_row_height(w);
                        let color = w.props.get_color("Color").unwrap_or(DEFAULT_VALUE_COLOR);
                        let sel_color = w.props.get_color("SelColor").unwrap_or([255, 255, 0]);
                        let border = w.props.get_color("BorderColor");

                        for (idx, (packed_id, label)) in info.titles.iter().enumerate() {
                            let row_y = w.absolute.y + (idx as i32) * row_h;
                            let row_rect = RectI::new(w.absolute.x, row_y, w.absolute.width, row_h);
                            let row_scissor = row_rect.intersect(&scissor);
                            if row_scissor.is_empty() {
                                continue;
                            }
                            let row_color = if *packed_id == info.active_title_id {
                                sel_color
                            } else {
                                color
                            };
                            part.items.push(DrawItem::Text(UiTextCmd {
                                widget: list_id,
                                text: Arc::from(label.as_str()),
                                font,
                                color: row_color,
                                border,
                                rect: row_rect,
                                h_align: 0,
                                v_align: 1,
                                multiline: false,
                                row_space: 0,
                                scissor: row_scissor,
                            }));
                            part.stats.texts += 1;
                        }
                    }
                }
            }
        }
    }
}

struct Tab2TextStyle {
    font: u16,
    color: [u8; 3],
    border: Option<[u8; 3]>,
    h_align: u8,
    v_align: u8,
}

fn push_tab2_text(
    part: &mut DrawList,
    widget: WidgetId,
    text: String,
    rect: RectI,
    clip: RectI,
    style: Tab2TextStyle,
) {
    let scissor = rect.intersect(&clip);
    if scissor.is_empty() || text.is_empty() {
        return;
    }
    part.items.push(DrawItem::Text(UiTextCmd {
        widget,
        text: Arc::from(text),
        font: style.font,
        color: style.color,
        border: style.border,
        rect,
        h_align: style.h_align,
        v_align: style.v_align,
        multiline: false,
        row_space: 0,
        scissor,
    }));
    part.stats.texts += 1;
}

impl ItemScreenController {
    /// Returns the currently selected F3 Tab 2 pet slot, if any.
    pub fn selected_f3_pet_slot(&self) -> Option<usize> {
        self.selected_f3_pet_slot
    }

    fn handle_f3_tab2_pet_click(
        &mut self,
        shell: &DawnUiShell,
        session: &GameSession,
        pointer: PointI,
        result: &mut ShellResult,
    ) -> bool {
        if self.active_f3_tab != 2 {
            return false;
        }
        let Some(screen) = topmost_item_screen(shell, pointer) else {
            return false;
        };
        if screen.hash != LEGACY_F3_FRAME_HASH {
            return false;
        }
        let Some(page) = screen
            .tree
            .find("TabPage_2")
            .and_then(|id| screen.tree.widget(id))
        else {
            return false;
        };
        if page.flags.contains(WidgetFlags::HIDDEN) {
            return false;
        }
        let page_clip = page.absolute.intersect(&page.clip);
        let roster = session.pet_summary();

        if let Some(list_pet) = screen
            .tree
            .find("TabPage_2_listPet")
            .and_then(|id| screen.tree.widget(id))
        {
            let list_clip = list_pet.absolute.intersect(&page_clip);
            if !list_pet.flags.contains(WidgetFlags::HIDDEN)
                && list_clip.contains(pointer)
                && !roster.pets.is_empty()
            {
                let row_stride = f3_tab2_pet_list_row_stride(list_pet);
                let idx = ((pointer.y - list_pet.absolute.y) / row_stride).max(0) as usize;
                if let Some(pet) = roster.pets.get(idx) {
                    self.selected_f3_pet_slot = Some(pet.slot);
                    return true;
                }
            }
        }

        for (btn_idx, _, rect) in f3_tab2_pet_button_rects(screen) {
            let hit = rect.intersect(&page_clip);
            if hit.contains(pointer) {
                let target_slot = self
                    .selected_f3_pet_slot
                    .filter(|slot| roster.pets.iter().any(|p| p.slot == *slot))
                    .or_else(|| roster.active_pet().map(|p| p.slot))
                    .or_else(|| roster.pets.first().map(|p| p.slot));
                let slot_token = target_slot.map_or_else(|| "none".to_string(), |s| s.to_string());
                result.actions.push(crate::UiAction::RunScript(format!(
                    "{SCRIPT_F3_PET_ACTION_PREFIX}{btn_idx}:{slot_token}"
                )));
                return true;
            }
        }

        false
    }
}

fn f3_tab2_pet_list_row_stride(list_pet: &crate::tree::Widget) -> i32 {
    let font = list_pet
        .props
        .get_i32("Font")
        .map(|f| f.clamp(1, 200))
        .unwrap_or(14);
    (font + 4) + 2
}

/// Computes the 7 F3 Tab 2 (`KUiPlayerPetPad`) action button hit/draw rects in screen space.
pub fn f3_tab2_pet_button_rects(screen: &OpenScreen) -> Vec<(usize, String, RectI)> {
    let Some(btns) = screen
        .tree
        .find("TabPage_2_btnButtons")
        .and_then(|id| screen.tree.widget(id))
    else {
        return Vec::new();
    };
    let btn_w = btns.local.width.max(67);
    let btn_h = btns.local.height.max(21);
    let h_dist = btns.props.get_i32("_HDist").unwrap_or(10);
    let v_dist = btns.props.get_i32("_VDist").unwrap_or(8);
    let base_x = btns.absolute.x;
    let base_y = btns.absolute.y;

    let mut out = Vec::with_capacity(7);
    for i in 0..7usize {
        let Some(label) = btns.props.get_text(&format!("_Label{i:02}")) else {
            continue;
        };
        let i_i32 = i as i32;
        let (x, y) = if i_i32 < 4 {
            (base_x, base_y - i_i32 * (btn_h + v_dist))
        } else {
            (base_x - (i_i32 - 3) * (btn_w + h_dist), base_y)
        };
        out.push((i, label.trim().to_string(), RectI::new(x, y, btn_w, btn_h)));
    }
    out
}

fn append_f3_tab2_pet_info(
    screen: &OpenScreen,
    part: &mut DrawList,
    session: &GameSession,
    selected_slot: Option<usize>,
) {
    const DEFAULT_LABEL_COLOR: [u8; 3] = [130, 202, 156];
    const DEFAULT_VALUE_COLOR: [u8; 3] = [255, 255, 255];
    const ACTIVE_BTN_COLOR: [u8; 3] = [235, 224, 196];

    let roster = session.pet_summary();
    let display_pet = selected_slot
        .and_then(|slot| roster.pets.iter().find(|p| p.slot == slot))
        .or_else(|| roster.active_pet())
        .or_else(|| roster.pets.first());

    let Some(page_id) = screen.tree.find("TabPage_2") else {
        return;
    };
    let Some(page) = screen.tree.widget(page_id) else {
        return;
    };
    if page.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }
    let page_clip = page.absolute.intersect(&page.clip);
    if page_clip.is_empty() {
        return;
    }

    let attr_vals = screen
        .tree
        .find("TabPage_2_AttrTxtValues")
        .and_then(|id| screen.tree.widget(id));
    let val_color = attr_vals
        .and_then(|w| w.props.get_color("Color"))
        .unwrap_or(DEFAULT_VALUE_COLOR);

    if let Some(attr_txts) = screen
        .tree
        .find("TabPage_2_AttrTxts")
        .and_then(|id| screen.tree.widget(id))
    {
        let label_font = attr_txts
            .props
            .get_i32("Font")
            .map(|f| f.clamp(1, 200) as u16)
            .unwrap_or(14);
        let label_color = attr_txts
            .props
            .get_color("Color")
            .unwrap_or(DEFAULT_LABEL_COLOR);
        let row_h = attr_txts.absolute.height.max(i32::from(label_font));
        let row_stride = row_h + attr_txts.props.get_i32("_TxtLineDist").unwrap_or(3);
        let h_txt_offset_len = attr_txts.props.get_i32("_HTxtOffsetLen").unwrap_or(0);

        let val_font = attr_vals
            .and_then(|w| w.props.get_i32("Font"))
            .map(|f| f.clamp(1, 200) as u16)
            .unwrap_or(label_font);
        let val_x = attr_vals
            .and_then(|w| w.props.get_i32("_ValueLeft"))
            .map(|left| page.absolute.x + left)
            .or_else(|| attr_vals.map(|w| w.absolute.x))
            .unwrap_or(page.absolute.x + 300);
        let val_w = (page_clip.x + page_clip.width - val_x).max(0);

        for i in 0..10 {
            let Some(label) = attr_txts.props.get_text(&format!("_Text{i:02}")) else {
                continue;
            };
            let label = label.trim();
            if label.is_empty() {
                continue;
            }
            let y = attr_txts.absolute.y + i * row_stride;
            let indent = if i != 0 && i != 9 {
                h_txt_offset_len * i32::from(label_font) / 2
            } else {
                0
            };
            let label_x = attr_txts.absolute.x + indent;
            let label_w = (val_x - label_x).max(attr_txts.absolute.width).max(0);
            let label_rect = RectI::new(label_x, y, label_w, row_h);
            push_tab2_text(
                part,
                page_id,
                label.to_string(),
                label_rect,
                page_clip,
                Tab2TextStyle {
                    font: label_font,
                    color: label_color,
                    border: None,
                    h_align: 0,
                    v_align: 1,
                },
            );
            if i != 0 {
                let val_rect = RectI::new(val_x, y, val_w, row_h);
                let val_text = match display_pet {
                    Some(pet) => match i {
                        1 => pet.display_name(),
                        5 => format!("{}/{}", pet.stat0, pet.stat1),
                        6 => roster.lingli.to_string(),
                        7 => roster.secondary_stat.to_string(),
                        9 => format!("Lv.{}", roster.innate_skill_level),
                        _ => "-".to_string(),
                    },
                    None => "-".to_string(),
                };
                push_tab2_text(
                    part,
                    page_id,
                    val_text,
                    val_rect,
                    page_clip,
                    Tab2TextStyle {
                        font: val_font,
                        color: val_color,
                        border: None,
                        h_align: 0,
                        v_align: 1,
                    },
                );
            }
        }
    }

    if let Some(pet) = display_pet {
        if !pet.assist_skills.is_empty() {
            if let Some(skill_backs) = screen
                .tree
                .find("TabPage_2_imgSkillBacks")
                .and_then(|id| screen.tree.widget(id))
            {
                let h_dist = screen
                    .tree
                    .find("TabPage_2_objSkills")
                    .and_then(|id| screen.tree.widget(id))
                    .and_then(|w| w.props.get_i32("_HDist"))
                    .unwrap_or(51);
                let slot_w = skill_backs.absolute.width.max(76);
                let slot_stride = h_dist.max(slot_w + 4);
                let row_h = skill_backs.absolute.height.max(18);
                let font = attr_vals
                    .and_then(|w| w.props.get_i32("Font"))
                    .map(|f| f.clamp(1, 200) as u16)
                    .unwrap_or(12)
                    .min(12);
                for (idx, skill) in pet.assist_skills.iter().take(4).enumerate() {
                    let x = skill_backs.absolute.x + (idx as i32) * slot_stride;
                    let rect = RectI::new(x, skill_backs.absolute.y, slot_w, row_h);
                    push_tab2_text(
                        part,
                        page_id,
                        format!("{} Lv.{}", skill.skill_id, skill.level),
                        rect,
                        page_clip,
                        Tab2TextStyle {
                            font,
                            color: val_color,
                            border: None,
                            h_align: 0,
                            v_align: 1,
                        },
                    );
                }
            }
        }
    }

    if let Some(title) = screen
        .tree
        .find("TabPage_2_txtPetTitle")
        .and_then(|id| screen.tree.widget(id))
    {
        let font = title
            .props
            .get_i32("Font")
            .map(|f| f.clamp(1, 200) as u16)
            .unwrap_or(14);
        let color = title
            .props
            .get_color("Color")
            .unwrap_or(DEFAULT_VALUE_COLOR);
        let h = title.absolute.height.max(i32::from(font));
        let columns = [("_Text0", 0, 135), ("_Text1", 135, 65), ("_Text2", 200, 70)];
        for (key, dx, w) in columns {
            if let Some(text) = title.props.get_text(key) {
                let rect = RectI::new(title.absolute.x + dx, title.absolute.y, w, h);
                push_tab2_text(
                    part,
                    page_id,
                    text.trim().to_string(),
                    rect,
                    page_clip,
                    Tab2TextStyle {
                        font,
                        color,
                        border: None,
                        h_align: 0,
                        v_align: 1,
                    },
                );
            }
        }
    }

    if let Some(list_pet) = screen
        .tree
        .find("TabPage_2_listPet")
        .and_then(|id| screen.tree.widget(id))
    {
        if !list_pet.flags.contains(WidgetFlags::HIDDEN) {
            let font = list_pet
                .props
                .get_i32("Font")
                .map(|f| f.clamp(1, 200) as u16)
                .unwrap_or(14);
            let color = list_pet
                .props
                .get_color("MsgColor")
                .unwrap_or(DEFAULT_LABEL_COLOR);
            let border = list_pet.props.get_color("MsgBorderColor");
            let list_clip = list_pet.absolute.intersect(&page_clip);
            if roster.pets.is_empty() {
                let rect = RectI::new(
                    list_pet.absolute.x,
                    list_pet.absolute.y,
                    list_pet.absolute.width,
                    i32::from(font) + 4,
                );
                push_tab2_text(
                    part,
                    page_id,
                    "Chưa có bạn đồng hành".to_string(),
                    rect,
                    list_clip,
                    Tab2TextStyle {
                        font,
                        color,
                        border,
                        h_align: 0,
                        v_align: 0,
                    },
                );
            } else {
                let row_h = f3_tab2_pet_list_row_stride(list_pet) - 2;
                let row_stride = row_h + 2;
                let value_color = [255, 255, 255];
                let selected_slot = display_pet.map(|p| p.slot);
                for (row_idx, pet) in roster.pets.iter().enumerate() {
                    let y = list_pet.absolute.y + (row_idx as i32) * row_stride;
                    let is_selected = selected_slot == Some(pet.slot);
                    let status_col = if pet.active {
                        "Xuất chiến"
                    } else {
                        "Nghỉ"
                    };
                    let stat_col = if pet.locked {
                        format!("Khóa {}/{}", pet.stat0, pet.stat1)
                    } else {
                        format!("{}/{}", pet.stat0, pet.stat1)
                    };
                    let cols = [
                        (0, 135, pet.display_name()),
                        (135, 65, status_col.to_string()),
                        (200, 70, stat_col),
                    ];
                    for (dx, w, text) in cols {
                        let rect = RectI::new(list_pet.absolute.x + dx, y, w, row_h);
                        push_tab2_text(
                            part,
                            page_id,
                            text,
                            rect,
                            list_clip,
                            Tab2TextStyle {
                                font,
                                color: if is_selected {
                                    [255, 215, 112]
                                } else if pet.active {
                                    color
                                } else {
                                    value_color
                                },
                                border,
                                h_align: 0,
                                v_align: 0,
                            },
                        );
                    }
                }
            }
        }
    }

    if let Some(btns) = screen
        .tree
        .find("TabPage_2_btnButtons")
        .and_then(|id| screen.tree.widget(id))
    {
        let font = btns
            .props
            .get_i32("Font")
            .map(|f| f.clamp(1, 200) as u16)
            .unwrap_or(12);
        let border = btns.props.get_color("BorderColor");
        for (_, label, rect) in f3_tab2_pet_button_rects(screen) {
            push_tab2_text(
                part,
                page_id,
                label,
                rect,
                page_clip,
                Tab2TextStyle {
                    font,
                    color: ACTIVE_BTN_COLOR,
                    border,
                    h_align: 1,
                    v_align: 1,
                },
            );
        }
    }
}

fn append_f3_tab3_master_prentice_info(
    screen: &OpenScreen,
    part: &mut DrawList,
    session: &GameSession,
) {
    const DEFAULT_COLOR: [u8; 3] = [255, 255, 255];

    let Some(view) = session.master_prentice_view() else {
        return;
    };
    let Some(page_id) = screen.tree.find("TabPage_3") else {
        return;
    };
    let Some(page) = screen.tree.widget(page_id) else {
        return;
    };
    if page.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }
    let page_clip = page.absolute.intersect(&page.clip);
    if page_clip.is_empty() {
        return;
    }

    let edit_words_custom = screen
        .tree
        .find("TabPage_3_EditMasterWords")
        .is_some_and(|words_id| {
            screen.edits.focused() == Some(words_id)
                || screen
                    .tree
                    .widget(words_id)
                    .and_then(|w| w.props.get_text("$Text"))
                    .is_some_and(|t| !t.is_empty())
        });
    let bound_names: &[&str] = if edit_words_custom {
        &[
            "TabPage_3_txtTaskInfo",
            "TabPage_3_txtTaskContent",
            "TabPage_3_txtTaskAward",
            "TabPage_3_txtTaskAwardEx",
            "TabPage_3_txtMasterPoint",
            "TabPage_3_txtMoral",
        ]
    } else {
        &[
            "TabPage_3_EditMasterWords",
            "TabPage_3_txtTaskInfo",
            "TabPage_3_txtTaskContent",
            "TabPage_3_txtTaskAward",
            "TabPage_3_txtTaskAwardEx",
            "TabPage_3_txtMasterPoint",
            "TabPage_3_txtMoral",
        ]
    };
    let bound_ids: Vec<WidgetId> = bound_names
        .iter()
        .filter_map(|name| screen.tree.find(name))
        .collect();
    if !bound_ids.is_empty() {
        let mut removed_texts = 0usize;
        part.items.retain(|item| {
            let remove = matches!(item, DrawItem::Text(cmd) if bound_ids.contains(&cmd.widget));
            if remove {
                removed_texts += 1;
            }
            !remove
        });
        part.stats.texts = part.stats.texts.saturating_sub(removed_texts);
    }

    if !edit_words_custom && !view.words.is_empty() {
        if let Some(words_id) = screen.tree.find("TabPage_3_EditMasterWords") {
            if let Some(w) = screen.tree.widget(words_id) {
                if !w.flags.contains(WidgetFlags::HIDDEN) {
                    let scissor = w.absolute.intersect(&w.clip);
                    if !scissor.is_empty() {
                        let font = w
                            .props
                            .get_i32("Font")
                            .map(|f| f.clamp(1, 200) as u16)
                            .unwrap_or(12);
                        let color = w.props.get_color("Color").unwrap_or(DEFAULT_COLOR);
                        let border = w.props.get_color("BorderColor");
                        let multiline = w.props.get_i32("MultiLine").is_some_and(|v| v != 0)
                            || w.absolute.height >= i32::from(font) * 2;
                        part.items.push(DrawItem::Text(UiTextCmd {
                            widget: words_id,
                            text: Arc::from(view.words.as_str()),
                            font,
                            color,
                            border,
                            rect: w.absolute,
                            h_align: 0,
                            v_align: 0,
                            multiline,
                            row_space: 0,
                            scissor,
                        }));
                        part.stats.texts += 1;
                    }
                }
            }
        }
    }

    push_f3_widget_text(
        screen,
        part,
        "TabPage_3_txtMasterPoint",
        view.master_points.to_string(),
        DEFAULT_COLOR,
    );
    push_f3_widget_text(
        screen,
        part,
        "TabPage_3_txtMoral",
        view.moral_points.to_string(),
        DEFAULT_COLOR,
    );

    let (task_info, task_content) = if view.task_id > 0 {
        (
            format!("Nhiệm vụ #{}", view.task_id),
            format!(
                "Nhiệm vụ Sư đồ #{} (tiến độ {})",
                view.task_id, view.task_progress
            ),
        )
    } else {
        (String::new(), "Chưa thông báo Nhiệm vụ Sư đồ".to_string())
    };
    if !task_info.is_empty() {
        push_f3_widget_text(
            screen,
            part,
            "TabPage_3_txtTaskInfo",
            task_info,
            DEFAULT_COLOR,
        );
    }
    push_f3_widget_text(
        screen,
        part,
        "TabPage_3_txtTaskContent",
        task_content,
        DEFAULT_COLOR,
    );

    if let Some(list_id) = screen.tree.find("TabPage_3_ListContent") {
        if let Some(list_w) = screen.tree.widget(list_id) {
            if !list_w.flags.contains(WidgetFlags::HIDDEN) {
                let list_clip = list_w.absolute.intersect(&page_clip);
                if !list_clip.is_empty() {
                    let font = list_w
                        .props
                        .get_i32("Font")
                        .map(|f| f.clamp(1, 200) as u16)
                        .unwrap_or(12);
                    let color = list_w
                        .props
                        .get_color("MsgColor")
                        .or_else(|| list_w.props.get_color("Color"))
                        .unwrap_or(DEFAULT_COLOR);
                    let border = list_w
                        .props
                        .get_color("MsgBorderColor")
                        .or_else(|| list_w.props.get_color("BorderColor"));
                    let row_h = title_list_row_height(list_w);
                    let total_w = list_w.absolute.width.max(1);
                    let name_w = (total_w * 40 / 100).max(1);
                    let role_w = (total_w * 22 / 100).max(1);
                    let lvl_w = (total_w * 16 / 100).max(1);
                    let status_w = (total_w - name_w - role_w - lvl_w).max(1);

                    let mut row_idx = 0i32;
                    for member in &view.members {
                        let y = list_w.absolute.y + row_idx * row_h;
                        if y >= list_clip.bottom() {
                            break;
                        }
                        let role_str = if member.is_master {
                            "Sư phụ"
                        } else {
                            "Đồ đệ"
                        };
                        let lvl_str = if member.level > 0 {
                            format!("Lv.{}", member.level)
                        } else {
                            "-".to_string()
                        };
                        let status_str = if member.online {
                            "Trực tuyến"
                        } else {
                            "Rời mạng"
                        };
                        for (dx, w, text) in [
                            (0, name_w, member.name.as_str()),
                            (name_w, role_w, role_str),
                            (name_w + role_w, lvl_w, lvl_str.as_str()),
                            (name_w + role_w + lvl_w, status_w, status_str),
                        ] {
                            let rect = RectI::new(list_w.absolute.x + dx, y, w, row_h);
                            push_tab2_text(
                                part,
                                list_id,
                                text.to_string(),
                                rect,
                                list_clip,
                                Tab2TextStyle {
                                    font,
                                    color,
                                    border,
                                    h_align: 0,
                                    v_align: 0,
                                },
                            );
                        }
                        row_idx += 1;
                    }
                    for entry in &view.pending {
                        let y = list_w.absolute.y + row_idx * row_h;
                        if y >= list_clip.bottom() {
                            break;
                        }
                        let val_str = entry.value.to_string();
                        for (dx, w, text) in [
                            (0, name_w, entry.name.as_str()),
                            (name_w, role_w, "Chờ"),
                            (name_w + role_w, lvl_w, val_str.as_str()),
                            (name_w + role_w + lvl_w, status_w, "Chờ xác nhận"),
                        ] {
                            let rect = RectI::new(list_w.absolute.x + dx, y, w, row_h);
                            push_tab2_text(
                                part,
                                list_id,
                                text.to_string(),
                                rect,
                                list_clip,
                                Tab2TextStyle {
                                    font,
                                    color,
                                    border,
                                    h_align: 0,
                                    v_align: 0,
                                },
                            );
                        }
                        row_idx += 1;
                    }
                }
            }
        }
    }
}

fn append_f3_tab4_marriage_info(screen: &OpenScreen, part: &mut DrawList, session: &GameSession) {
    let Some(info) = session.marriage_info() else {
        return;
    };
    push_f3_widget_text(
        screen,
        part,
        "TabPage_4_MaleName",
        info.male_name,
        [255, 255, 255],
    );
    push_f3_widget_text(
        screen,
        part,
        "TabPage_4_FemaleName",
        info.female_name,
        [255, 255, 255],
    );
    push_f3_widget_text(
        screen,
        part,
        "TabPage_4_TxtDate",
        info.date_text,
        [255, 255, 255],
    );
    push_f3_widget_text(
        screen,
        part,
        "TabPage_4_TxtValue",
        info.dong_tam_text,
        [255, 255, 255],
    );
    for (idx, level) in info.skill_levels.iter().copied().enumerate() {
        if level == 0 {
            continue;
        }
        let primary = format!("TabPage_4_SkillBox{idx}");
        let fallback = format!("TabPage_4_SkillBox_{idx}");
        let widget_name = if screen.tree.find(&primary).is_some() {
            primary
        } else {
            fallback
        };
        push_f3_widget_text(
            screen,
            part,
            &widget_name,
            level.to_string(),
            [255, 255, 255],
        );
    }
}

fn append_f3_elements(screen: &OpenScreen, part: &mut DrawList, session: &GameSession) {
    let combat = session.local_combat_attributes();
    for idx in 0..5 {
        let (attack, defend) =
            combat.map_or((0, 0), |c| (c.element_attack[idx], c.element_defend[idx]));
        push_f3_widget_text(
            screen,
            part,
            &format!("txtElementDefend_{idx}"),
            defend.to_string(),
            [255, 255, 255],
        );
        push_f3_widget_text(
            screen,
            part,
            &format!("txtElementAttack_{idx}"),
            attack.to_string(),
            [255, 255, 255],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::loader::LayoutLoader;
    use crate::widgets::MemoryClipboard;

    fn test_shell() -> DawnUiShell {
        let [f3, f4] = item_screen_layouts(&[EquipmentSlot::new(2), EquipmentSlot::new(12)]);
        let extra = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=10\nTop=30\nWidth=200\nHeight=200\n",
            0x9999_0001,
        );
        let loader = LayoutLoader::from_docs(vec![f3, f4, extra]);
        DawnUiShell::new(loader, (1024, 768), Box::new(MemoryClipboard::default()))
    }

    #[test]
    fn f4_cell_rect_and_gap_hit_testing() {
        let [_, f4] = item_screen_layouts(&[]);
        let tree = UiTree::from_layout(&f4);
        assert_eq!(
            inventory_cell_rect(&tree, 0, 0),
            Some(RectI::new(36, 78, 22, 22))
        );
        assert_eq!(
            inventory_cell_rect(&tree, 4, 11),
            Some(RectI::new(132, 342, 22, 22))
        );
        assert_eq!(inventory_cell_at(&tree, PointI::new(36, 78)), Some((0, 0)));
        assert_eq!(inventory_cell_at(&tree, PointI::new(58, 79)), None);
        assert_eq!(inventory_cell_rect(&tree, 5, 0), None);
    }

    #[test]
    fn f3_slot_rects_sorted_and_deduped() {
        let [f3, _] = item_screen_layouts(&[
            EquipmentSlot::new(12),
            EquipmentSlot::new(2),
            EquipmentSlot::new(12),
        ]);
        let tree = UiTree::from_layout(&f3);
        assert_eq!(
            equipment_slot_rect(&tree, EquipmentSlot::new(2)),
            Some(RectI::new(216, 78, 52, 30))
        );
        assert_eq!(
            equipment_slot_rect(&tree, EquipmentSlot::new(12)),
            Some(RectI::new(276, 78, 52, 30))
        );
    }

    #[test]
    fn topmost_item_screen_respects_overlapping_windows_and_modals() {
        let mut shell = test_shell();
        shell.open(F4_INVENTORY_HASH);
        shell.open(F3_EQUIPMENT_HASH);

        assert_eq!(
            topmost_item_screen(&shell, PointI::new(40, 80)).map(|s| s.hash),
            Some(F4_INVENTORY_HASH)
        );
        assert_eq!(
            topmost_item_screen(&shell, PointI::new(220, 80)).map(|s| s.hash),
            Some(F3_EQUIPMENT_HASH)
        );

        // Non-modal window overlapping F4 blocks hits under it.
        shell.open(0x9999_0001);
        assert_eq!(
            topmost_item_screen(&shell, PointI::new(40, 80)).map(|s| s.hash),
            None
        );
        assert_eq!(
            topmost_item_screen(&shell, PointI::new(220, 80)).map(|s| s.hash),
            Some(F3_EQUIPMENT_HASH)
        );

        // Modal blocks all screens below it.
        shell.open_modal(0x9999_0001);
        assert_eq!(
            topmost_item_screen(&shell, PointI::new(220, 80)).map(|s| s.hash),
            None
        );
    }

    #[test]
    fn clamped_tooltip_rect_stays_within_tiny_viewport() {
        let vp = (40, 20);
        let metrics = crate::widgets::FixedMetrics { per_char: 7 };
        let text = "Very long item title\nSecond line";
        let (raw_w, raw_h) = measure_tooltip_size(text, TOOLTIP_FONT, &metrics);
        assert!(raw_w > vp.0 && raw_h > vp.1);

        let rect = place_tooltip_clamped(PointI::new(10, 10), vp, text, &metrics);
        assert!(rect.x >= 0 && rect.right() <= vp.0);
        assert!(rect.y >= 0 && rect.bottom() <= vp.1);
        assert_eq!((rect.width, rect.height), vp);

        let zero_rect = place_tooltip_clamped(PointI::new(10, 10), (0, -5), text, &metrics);
        assert_eq!(zero_rect, RectI::new(0, 0, 1, 1));
    }

    #[test]
    fn hidden_grid_and_equip_slot_return_no_rect() {
        let [f3, f4] = item_screen_layouts(&[EquipmentSlot::new(2)]);
        let mut f4_tree = UiTree::from_layout(&f4);
        let grid_id = f4_tree.find("ItemGrid").expect("ItemGrid");
        f4_tree
            .widget_mut(grid_id)
            .expect("grid widget")
            .flags
            .insert(WidgetFlags::HIDDEN);
        assert_eq!(inventory_cell_rect(&f4_tree, 0, 0), None);
        assert_eq!(inventory_cell_at(&f4_tree, PointI::new(40, 80)), None);

        let mut f3_tree = UiTree::from_layout(&f3);
        let slot_id = f3_tree.find("EquipSlot2").expect("EquipSlot2");
        f3_tree
            .widget_mut(slot_id)
            .expect("slot widget")
            .flags
            .insert(WidgetFlags::HIDDEN);
        assert_eq!(equipment_slot_rect(&f3_tree, EquipmentSlot::new(2)), None);
        assert_eq!(equipment_slot_at(&f3_tree, PointI::new(220, 80)), None);
    }

    #[test]
    fn f3_stat_allocation_panel_geometry_and_hitboxes_fit() {
        let slots: Vec<EquipmentSlot> = (0..36).map(EquipmentSlot::new).collect();
        let [f3, _] = item_screen_layouts(&slots);
        let tree = UiTree::from_layout(&f3);
        let root = tree.widget(tree.find("Main").expect("Main")).unwrap();
        let stats = tree
            .widget(tree.find("CharacterStats").expect("CharacterStats"))
            .unwrap();
        let alloc = tree
            .widget(tree.find("StatAllocation").expect("StatAllocation"))
            .unwrap();

        assert_eq!(root.absolute.height, 548);
        assert_eq!(root.absolute.bottom(), 588);
        assert_eq!(stats.absolute.height, 72);
        assert_eq!(alloc.absolute.y, stats.absolute.bottom() + 2);
        assert_eq!(alloc.absolute.width, 246);
        assert_eq!(alloc.absolute.height, 96);
        assert!(alloc.absolute.bottom() <= root.absolute.bottom());

        let geom = StatAllocationGeometry::new(alloc.absolute);
        assert_eq!(
            stat_allocation_hit(&geom, true, geom.add_buttons[0].center()),
            Some(StatHit::Add(0))
        );
        assert_eq!(
            stat_allocation_hit(&geom, true, geom.sub_buttons[1].center()),
            Some(StatHit::Sub(1))
        );
        assert_eq!(
            stat_allocation_hit(&geom, false, geom.add_buttons[0].center()),
            None
        );
        assert_eq!(
            stat_allocation_hit(&geom, false, geom.confirm_button.center()),
            Some(StatHit::Confirm)
        );
        assert_eq!(
            stat_allocation_hit(&geom, false, geom.cancel_button.center()),
            Some(StatHit::Cancel)
        );
    }

    #[test]
    fn legacy_f3_drag_keeps_attribute_pad_attached_and_hittable() {
        let frame = parse_layout(
            b"[MainHead]\n._WndType=WndImage\nLeft=1\nTop=55\nWidth=380\nHeight=500\nMoveable=1\n",
            LEGACY_F3_FRAME_HASH,
        );
        let equip = parse_layout(
            b"[Main]\n._WndType=WndImage\nLeft=10\nTop=57\nWidth=360\nHeight=400\nDummyWnd=1\n\
              [AttributePad]\nLeft=368\nTop=-58\nWidth=178\nHeight=506\nDummyWnd=1\n\
              [AddAttrBtns]\n._WndType=WndButton\n._Parent=AttributePad\nLeft=124\nTop=320\nWidth=13\nHeight=13\n\
              [BtnAttribPointModifyOK]\n._WndType=WndButton\n._Parent=AttributePad\nLeft=135\nTop=410\nWidth=22\nHeight=15\n\
              [TxtCurLevelExp]\n._WndType=WndText\nLeft=18\nTop=388\nWidth=255\nHeight=14\n$PrefixText=Cur:\n\
              [TxtNextLevelExp]\n._WndType=WndText\nLeft=18\nTop=406\nWidth=255\nHeight=14\n$PrefixText=Next:\n",
            LEGACY_F3_EQUIP_HASH,
        );
        let composed = compose_legacy_f3_layout(&frame, &equip, [None; 4]);
        let loader = LayoutLoader::from_docs(vec![composed]);
        let mut shell = DawnUiShell::new(loader, (1024, 768), Box::new(MemoryClipboard::default()));
        assert!(shell.open(LEGACY_F3_FRAME_HASH));
        {
            let screen = &mut shell.screens_mut()[0];
            bind_legacy_f3_widgets(screen, |_| true);
            assert_eq!(screen.tree.roots().len(), 1);
            let head = screen.tree.find("MainHead").unwrap();
            let attr = screen.tree.find("AttributePad").unwrap();
            assert_eq!(screen.tree.root_of(attr), Some(head));
            assert_eq!(
                screen.tree.widget(attr).unwrap().absolute,
                RectI::new(379, 54, 178, 506)
            );
        }

        // Drag MainHead by (+40, +25) and verify AttributePad + AddAttrBtns follow and stay hittable.
        let metrics = crate::widgets::FixedMetrics { per_char: 7 };
        shell.handle_with(
            &UiEvent::MouseDown {
                pos: PointI::new(20, 70),
                button: MouseButton::Left,
            },
            10,
            &metrics,
        );
        shell.handle_with(
            &UiEvent::MouseMove {
                pos: PointI::new(60, 95),
            },
            20,
            &metrics,
        );
        shell.handle_with(
            &UiEvent::MouseUp {
                pos: PointI::new(60, 95),
                button: MouseButton::Left,
            },
            30,
            &metrics,
        );

        let screen = &shell.screens()[0];
        let head_abs = screen
            .tree
            .widget(screen.tree.find("MainHead").unwrap())
            .unwrap()
            .absolute;
        let attr_abs = screen
            .tree
            .widget(screen.tree.find("AttributePad").unwrap())
            .unwrap()
            .absolute;
        let add_abs = screen
            .tree
            .widget(screen.tree.find("AddAttrBtns").unwrap())
            .unwrap()
            .absolute;
        let ok_abs = screen
            .tree
            .widget(screen.tree.find("BtnAttribPointModifyOK").unwrap())
            .unwrap()
            .absolute;
        assert_eq!(head_abs, RectI::new(41, 80, 380, 500));
        assert_eq!(attr_abs, RectI::new(419, 79, 178, 506));
        assert_eq!(add_abs, RectI::new(543, 399, 13, 13));
        assert_eq!(
            screen.tree.hit_test(add_abs.center()),
            screen.tree.find("AttributePad")
        );
        assert_eq!(
            screen.tree.hit_test(ok_abs.center()),
            screen.tree.find("BtnAttribPointModifyOK")
        );
    }

    #[test]
    fn shared_f4_bag_cell_at_handles_legacy_primary_and_ext_bag() {
        let primary = prepare_legacy_f4_layout(&parse_layout(
            b"[MainHead]\nWidth=228\nHeight=400\nLeft=100\nTop=100\n\
              [ItemBox]\n._Parent=MainHead\nLeft=12\nTop=68\nWidth=205\nHeight=246\nHUnits=5\nVUnits=6\nUnitBorder=3\n",
            LEGACY_F4_INVENTORY_HASH,
        ));
        let ext = prepare_legacy_f4_layout(&parse_layout(
            b"[MainHead]\nWidth=223\nHeight=310\nLeft=350\nTop=100\n\
              [ItemBox]\n._Parent=MainHead\nLeft=12\nTop=34\nWidth=205\nHeight=246\nHUnits=5\nVUnits=6\nUnitBorder=3\n",
            LEGACY_F4_EXT_BAG_HASH,
        ));
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![primary, ext]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_F4_INVENTORY_HASH));
        assert!(shell.open(LEGACY_F4_EXT_BAG_HASH));
        for screen in shell.screens_mut() {
            bind_legacy_f4_widgets(screen);
        }

        // Primary ItemBox cell (0, 0) at (112+10, 168+10) = (122, 178)
        assert_eq!(f4_bag_cell_at(&shell, PointI::new(122, 178)), Some((0, 0)));
        // Extension bag ItemBox cell (0, 6) at (362+10, 134+10) = (372, 144)
        assert_eq!(f4_bag_cell_at(&shell, PointI::new(372, 144)), Some((0, 6)));
    }

    #[test]
    fn shared_f3_equip_slot_at_returns_slot_and_respects_overlap() {
        let [f3, mut f4] = item_screen_layouts(&[EquipmentSlot::new(2), EquipmentSlot::new(5)]);
        let f4_root = f4.root.expect("F4 root section");
        f4.sections[f4_root]
            .explicit
            .insert("Left", RawValue::text("200"));
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![f3, f4]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(F3_EQUIPMENT_HASH));
        let slot2_center = {
            let f3_screen = shell
                .screens()
                .iter()
                .find(|s| s.hash == F3_EQUIPMENT_HASH)
                .expect("F3 open");
            let id = f3_screen.tree.find("EquipSlot2").expect("EquipSlot2");
            f3_screen.tree.widget(id).unwrap().absolute.center()
        };
        assert_eq!(
            f3_equip_slot_at(&shell, slot2_center),
            Some(EquipmentSlot::new(2))
        );
        assert_eq!(f3_equip_slot_at(&shell, PointI::new(10, 10)), None);

        assert!(shell.open(F4_INVENTORY_HASH));
        let f4_root_rect = shell
            .screens()
            .iter()
            .find(|s| s.hash == F4_INVENTORY_HASH)
            .and_then(|s| s.tree.widget(s.root))
            .expect("F4 open")
            .absolute;
        assert!(
            f4_root_rect.contains(slot2_center),
            "F4 must overlap EquipSlot2 center to verify occlusion"
        );
        assert_eq!(f3_equip_slot_at(&shell, slot2_center), None);
    }

    #[test]
    fn build_item_tooltip_lines_renders_vietnamese_equipment_fixture() {
        use jx2_item::{ItemCatalog, ItemKey, RawItemDetails};
        use jx2_vfs::{FindFileMode, VirtualFileSystem};

        let tmp =
            std::env::temp_dir().join(format!("jx2_ui_tooltip_fixture_{}", std::process::id()));
        let item_dir = tmp.join("settings").join("item");
        let enhance_dir = item_dir.join("enhance");
        std::fs::create_dir_all(&enhance_dir).expect("create temp enhance dir");

        let mut header: Vec<&str> = vec!["Col"; 30];
        header[1] = "ID";
        header[20] = "Mi\u{00ea}u t\u{00b6}";
        let mut row: Vec<&str> = vec!["0"; 30];
        row[1] = "1";
        row[9] = "0";
        row[10] = "state_stamina_max_point_add";
        row[11] = "50;10";
        row[20] = "The luc +/1";
        row[28] = "1;10";
        row[29] = "1";
        let attr_tsv = format!("{}\n{}\n", header.join("\t"), row.join("\t"));
        std::fs::write(item_dir.join("item_attribute.txt"), attr_tsv.as_bytes())
            .expect("write item_attribute.txt");
        std::fs::write(
            enhance_dir.join("weapon_enhance.txt"),
            b"EnhanceNum\tOutEnhance\tInterEnhance\n1\t5\t5\n",
        )
        .expect("write weapon_enhance.txt");

        let vfs = VirtualFileSystem::new(&tmp, FindFileMode::DiskFirst);
        let tables = ItemAttributeTables::from_vfs(&vfs).expect("load fixture tables");
        let _ = std::fs::remove_dir_all(&tmp);

        let mut cap_cols: Vec<&str> = vec![""; 28];
        cap_cols[0] = "Chien Cuong Than Du Can";
        cap_cols[1] = "0";
        cap_cols[2] = "103";
        cap_cols[3] = "30157";
        cap_cols[5] = "40000";
        cap_cols[7] = "200";
        cap_cols[8] = "25;17";
        cap_cols[14] = "79";
        cap_cols[15] = "1";
        cap_cols[20] = "Flavor text";
        cap_cols[27] = "2";
        let cap_tsv = format!("{}\n{}\n", vec!["Col"; 28].join("\t"), cap_cols.join("\t"));
        let mut catalog = ItemCatalog::default();
        catalog.parse_table_bytes(cap_tsv.as_bytes());
        let key = ItemKey {
            genre: 0,
            detail: 103,
            particular: 30157,
        };
        let template = catalog.get(key).expect("cap template");

        let mut fields = [0u8; 81];
        fields[0x09..0x0b].copy_from_slice(&1u16.to_le_bytes()); // magic_id[0] = 1
        fields[0x0f..0x11].copy_from_slice(&(5u16 << 11).to_le_bytes()); // magic_level[0] = 5
        fields[0x15] = 0x1; // identified
        fields[0x19] = 15; // +15 enhancement
        fields[0x1a..0x1c].copy_from_slice(&200u16.to_le_bytes());
        fields[0x1c..0x1e].copy_from_slice(&199u16.to_le_bytes());
        let item = ItemInstance::new(
            1,
            key,
            None,
            None,
            Some(RawItemDetails {
                fields,
                custom_tail: Vec::new(),
            }),
        )
        .expect("item instance");
        let placed = PlacedItem {
            item,
            location: InventoryLocation {
                room: ROOM_EQUIP,
                x: 0,
                y: 0,
            },
        };

        let call_tooltip = |p: &PlacedItem, tmpl: Option<&ItemTemplate>, eq: bool| {
            build_item_tooltip_lines(&ItemTooltipInput {
                key: p.item.key,
                template: tmpl,
                instance: Some(&p.item),
                equipped: eq,
                tables: Some(&tables),
                item_catalog: Some(&catalog),
                book_appendices: None,
                player: None,
                permission_ctx: None,
                enhance_catalog: None,
                skill_name: None,
                panel_price: None,
                book_affinity_bonus: None,
            })
        };

        let lines = call_tooltip(&placed, Some(template), true);
        let texts: Vec<String> = lines.iter().map(TooltipLine::plain_text).collect();
        let text_refs: Vec<&str> = texts.iter().map(String::as_str).collect();
        assert_eq!(texts[0], "[+15] Chien Cuong Than Du Can");
        assert_eq!(lines[0].first_color(), Some([238, 224, 196]));
        assert!(text_refs.contains(&"Ngoại phòng: +25"));
        assert!(text_refs.contains(&"Nội phòng: +17"));
        assert!(text_refs.contains(&"Độ bền: 199/200"));
        assert!(text_refs.contains(&"Cần: 0 chuyển 79 cấp"));
        assert!(text_refs.contains(&"Yêu cầu giới tính: Nam"));
        assert!(
            text_refs.contains(&format!("Yêu cầu lưu phái: {}", jx2_app::route_name(2)).as_str())
        );
        assert!(text_refs.contains(&"Flavor text"));
        assert!(text_refs.contains(&"Giá: 4 vàng"));
        assert!(
            text_refs.iter().all(|t| !t.contains("state_")),
            "tooltip must not expose raw state_* key: {text_refs:?}"
        );
        assert!(lines
            .iter()
            .any(|l| l.plain_text().starts_with("The luc +")
                && l.first_color() == Some([130, 214, 165])));

        // Unidentified item uses BAttr title colour and hides both affixes and durability.
        let mut unid = placed.clone();
        let unid_fields = &mut unid.item.details.as_mut().unwrap().fields;
        unid_fields[0x15] = 0x0;
        unid_fields[0x1c..0x1e].copy_from_slice(&0u16.to_le_bytes());
        let unid_lines = call_tooltip(&unid, Some(template), false);
        let unid_texts: Vec<String> = unid_lines.iter().map(TooltipLine::plain_text).collect();
        assert_eq!(unid_lines[0].first_color(), Some([72, 141, 255]));
        assert!(
            !unid_texts.iter().any(|t| t.starts_with("Độ bền:")),
            "unidentified item must hide durability: {unid_texts:?}"
        );
        assert!(
            !unid_texts.iter().any(|t| t.starts_with("The luc +")),
            "unidentified item must hide affixes: {unid_texts:?}"
        );

        // Identified broken ordinary equipment preserves red broken durability.
        let mut broken = placed.clone();
        broken.item.details.as_mut().unwrap().fields[0x1c..0x1e]
            .copy_from_slice(&0u16.to_le_bytes());
        let broken_lines = call_tooltip(&broken, Some(template), true);
        assert!(broken_lines
            .iter()
            .any(|l| l.plain_text() == "Độ bền: 0/200" && l.first_color() == Some([235, 90, 90])));
    }

    #[test]
    fn build_item_tooltip_lines_descriptions_books_and_durability_exclusions() {
        use jx2_item::{ItemCatalog, ItemKey, RawItemDetails};
        use jx2_vfs::{FindFileMode, VirtualFileSystem};

        let tmp = std::env::temp_dir().join(format!(
            "jx2_ui_tooltip_durability_exclusions_{}",
            std::process::id()
        ));
        let item_dir = tmp.join("settings").join("item");
        let enhance_dir = item_dir.join("enhance");
        std::fs::create_dir_all(&enhance_dir).expect("create temp enhance dir");

        let mut header: Vec<&str> = vec!["Col"; 30];
        header[1] = "ID";
        header[20] = "Mi\u{00ea}u t\u{00b6}";
        let mut row: Vec<&str> = vec!["0"; 30];
        row[1] = "1";
        row[9] = "0";
        row[10] = "state_stamina_max_point_add";
        row[11] = "50;10";
        row[20] = "The luc +/1";
        row[28] = "1;10";
        row[29] = "1";
        let attr_tsv = format!("{}\n{}\n", header.join("\t"), row.join("\t"));
        std::fs::write(item_dir.join("item_attribute.txt"), attr_tsv.as_bytes())
            .expect("write item_attribute.txt");
        std::fs::write(
            enhance_dir.join("weapon_enhance.txt"),
            b"EnhanceNum\tOutEnhance\tInterEnhance\n1\t5\t5\n",
        )
        .expect("write weapon_enhance.txt");

        let vfs = VirtualFileSystem::new(&tmp, FindFileMode::DiskFirst);
        let tables = ItemAttributeTables::from_vfs(&vfs).expect("load fixture tables");
        let _ = std::fs::remove_dir_all(&tmp);

        let make_catalog_row = |name: &str, genre: u8, detail: u8, desc: &str| -> String {
            let mut cols: Vec<String> = vec![String::new(); 21];
            cols[0] = name.to_string();
            cols[1] = genre.to_string();
            cols[2] = detail.to_string();
            cols[3] = "1".to_string();
            cols[20] = desc.to_string();
            cols.join("\t")
        };
        let mut catalog_tsv = format!("{}\n", vec!["Col"; 21].join("\t"));
        for (name, genre, detail, desc) in [
            ("HorseItem", 0u8, 0x69u8, "Swift steed"),
            ("MainBook", 0, 0x6b, "Ancient main manual"),
            ("Detail6cEquip", 0, 0x6c, "Eligible detail 0x6c"),
            ("Detail6dEquip", 0, 0x6d, "Eligible detail 0x6d"),
            ("Detail6eEquip", 0, 0x6e, "Eligible detail 0x6e"),
            ("SubBook", 0, 0x70, "Ancient sub manual"),
            ("Coat77", 0, 0x77, "Ornament 0x77"),
            ("Coat78", 0, 0x78, "Ornament 0x78"),
            ("Coat79", 0, 0x79, "Ornament 0x79"),
            ("LeftPearl", 0, 0x7a, "Left pearl flavor"),
            ("CapEquip", 0, 103, "Cap flavor"),
            ("RingEquip", 0, 102, "Ring flavor"),
            ("UsablePill", 1, 0, "Consumable flavor"),
        ] {
            catalog_tsv.push_str(&make_catalog_row(name, genre, detail, desc));
            catalog_tsv.push('\n');
        }
        let mut catalog = ItemCatalog::default();
        catalog.parse_table_bytes(catalog_tsv.as_bytes());

        let make_placed = |genre: u8, detail: u8, flags: u32, cur: u16, max: u16| -> PlacedItem {
            let mut fields = [0u8; 81];
            fields[0x09..0x0b].copy_from_slice(&1u16.to_le_bytes()); // magic_id[0] = 1
            fields[0x0f..0x11].copy_from_slice(&(5u16 << 11).to_le_bytes()); // magic_level[0] = 5
            fields[0x15..0x19].copy_from_slice(&flags.to_le_bytes());
            fields[0x1a..0x1c].copy_from_slice(&max.to_le_bytes());
            fields[0x1c..0x1e].copy_from_slice(&cur.to_le_bytes());
            PlacedItem {
                item: ItemInstance::new(
                    1,
                    ItemKey {
                        genre,
                        detail,
                        particular: 1,
                    },
                    None,
                    None,
                    Some(RawItemDetails {
                        fields,
                        custom_tail: Vec::new(),
                    }),
                )
                .expect("item"),
                location: InventoryLocation {
                    room: ROOM_EQUIP,
                    x: 0,
                    y: 0,
                },
            }
        };

        let call_tooltip = |p: &PlacedItem, tmpl: Option<&ItemTemplate>, eq: bool| {
            build_item_tooltip_lines(&ItemTooltipInput {
                key: p.item.key,
                template: tmpl,
                instance: Some(&p.item),
                equipped: eq,
                tables: Some(&tables),
                item_catalog: Some(&catalog),
                book_appendices: None,
                player: None,
                permission_ctx: None,
                enhance_catalog: None,
                skill_name: None,
                panel_price: None,
                book_affinity_bonus: None,
            })
        };

        // Positive controls: eligible equipment including detail 0x6c..=0x6e and cap show description, durability, and affix.
        for (detail, desc) in [
            (0x6cu8, "Eligible detail 0x6c"),
            (0x6d, "Eligible detail 0x6d"),
            (0x6e, "Eligible detail 0x6e"),
            (103, "Cap flavor"),
            (102, "Ring flavor"),
        ] {
            let placed = make_placed(0, detail, 0x1, 199, 200);
            let tmpl = catalog.get(placed.item.key);
            let lines = call_tooltip(&placed, tmpl, true);
            let texts: Vec<String> = lines.iter().map(TooltipLine::plain_text).collect();
            assert!(
                texts.iter().any(|t| t == desc),
                "detail 0x{detail:x} must show description: {texts:?}"
            );
            assert!(
                texts.iter().any(|t| t == "Độ bền: 199/200"),
                "detail 0x{detail:x} must show durability: {texts:?}"
            );
            assert!(
                texts.iter().any(|t| t.starts_with("The luc +")),
                "detail 0x{detail:x} must resolve affix: {texts:?}"
            );
        }

        // Books (0x6b and 0x70) with the exact same bytes show description but suppress durability and affixes.
        for (detail, desc) in [
            (0x6bu8, "Ancient main manual"),
            (0x70, "Ancient sub manual"),
        ] {
            let placed = make_placed(0, detail, 0x1, 199, 200);
            let tmpl = catalog.get(placed.item.key);
            let lines = call_tooltip(&placed, tmpl, true);
            let texts: Vec<String> = lines.iter().map(TooltipLine::plain_text).collect();
            assert!(
                texts.iter().any(|t| t == desc),
                "book 0x{detail:x} must show description: {texts:?}"
            );
            assert!(
                !texts.iter().any(|t| t.starts_with("Độ bền:")),
                "book 0x{detail:x} must suppress durability: {texts:?}"
            );
            assert!(
                !texts.iter().any(|t| t.starts_with("The luc +")),
                "book 0x{detail:x} must suppress spurious affixes: {texts:?}"
            );
        }

        // All documented durability-excluded details hide durability while keeping descriptions visible.
        for (detail, desc) in [
            (0x69u8, "Swift steed"),
            (0x77, "Ornament 0x77"),
            (0x78, "Ornament 0x78"),
            (0x79, "Ornament 0x79"),
            (0x7a, "Left pearl flavor"),
        ] {
            let placed = make_placed(0, detail, 0x1, 199, 200);
            let tmpl = catalog.get(placed.item.key);
            let lines = call_tooltip(&placed, tmpl, true);
            let texts: Vec<String> = lines.iter().map(TooltipLine::plain_text).collect();
            assert!(
                texts.iter().any(|t| t == desc),
                "detail 0x{detail:x} must show description: {texts:?}"
            );
            assert!(
                !texts.iter().any(|t| t.starts_with("Độ bền:")),
                "detail 0x{detail:x} must suppress durability: {texts:?}"
            );
        }

        // Flag 0x10000 suppresses durability even on identified ordinary equipment, while keeping affixes and description.
        let masked = make_placed(0, 103, 0x1 | 0x10000, 199, 200);
        let masked_lines = call_tooltip(&masked, catalog.get(masked.item.key), true);
        let masked_texts: Vec<String> = masked_lines.iter().map(TooltipLine::plain_text).collect();
        assert!(masked_texts.iter().any(|t| t == "Cap flavor"));
        assert!(masked_texts.iter().any(|t| t.starts_with("The luc +")));
        assert!(
            !masked_texts.iter().any(|t| t.starts_with("Độ bền:")),
            "flags & 0x10000 must suppress durability: {masked_texts:?}"
        );

        // Usable consumable (genre 1) shows description and no durability.
        let usable = make_placed(1, 0, 0x1, 199, 200);
        let usable_lines = call_tooltip(&usable, catalog.get(usable.item.key), false);
        assert!(usable_lines
            .iter()
            .any(|l| l.plain_text() == "Consumable flavor"));
        assert!(!usable_lines
            .iter()
            .any(|l| l.plain_text().starts_with("Độ bền:")));

        // Identified broken detail 0x6c shows red durability.
        let broken_6c = make_placed(0, 0x6c, 0x1, 0, 200);
        let broken_6c_lines = call_tooltip(&broken_6c, catalog.get(broken_6c.item.key), true);
        assert!(broken_6c_lines
            .iter()
            .any(|l| l.plain_text() == "Độ bền: 0/200" && l.first_color() == Some([235, 90, 90])));
    }

    #[test]
    fn f3_tab_overlap_gating_wndtitle_and_tab1_prefix_promotion() {
        let frame = parse_layout(
            b"[MainHead]\n._WndType=WndImage\nLeft=1\nTop=55\nWidth=380\nHeight=500\n\
              [WndTitle]\n._Parent=MainHead\nLeft=0\nTop=8\nWidth=340\nHeight=16\n$Text=OldTitle\n\
              [BtnInfoPad_0]\n._WndType=WndLabeledBtn\nLeft=5\nTop=31\nWidth=75\nHeight=20\n$Label=Trang b\xE1\xBB\x8B\n\
              [BtnInfoPad_1]\n._WndType=WndLabeledBtn\nLeft=81\nTop=31\nWidth=75\nHeight=20\n$Label=Tin t\xE1\xBB\xA9c\n\
              [BtnInfoPad_2]\n._WndType=WndLabeledBtn\nLeft=158\nTop=31\nWidth=75\nHeight=20\n$Label=Th\xC3\xBA nu\xC3\xB4i\n\
              [BtnInfoPad_3]\n._WndType=WndLabeledBtn\nLeft=232\nTop=31\nWidth=75\nHeight=20\n$Tip=Th\xC3\xB4ng tin s\xC6\xB0 \xC4\x91\xE1\xBB\x93\n$Label=Th\xC3\xB4ng tin s\xC6\xB0 \xC4\x91\xE1\xBB\x93\n\
              [BtnInfoPad_4]\n._WndType=WndLabeledBtn\nLeft=309\nTop=31\nWidth=75\nHeight=20\n$Tip=Th\xC3\xB4ng tin k\xE1\xBA\xBFt h\xC3\xB4n\n$Label=Th\xC3\xB4ng tin k\xE1\xBA\xBFt h\xC3\xB4n\n",
            LEGACY_F3_FRAME_HASH,
        );
        let equip = parse_layout(
            b"[Main]\n._WndType=WndImage\nLeft=10\nTop=57\nWidth=360\nHeight=400\nDummyWnd=1\n$WndTitle=Nh\xC3\xA2n v\xE1\xBA\xADt\n\
              [AttributePad]\nLeft=368\nTop=-58\nWidth=178\nHeight=506\nDummyWnd=1\n",
            LEGACY_F3_EQUIP_HASH,
        );
        let tab1 = parse_layout(
            b"[Main]\n._WndType=WndImage\nLeft=0\nTop=53\nWidth=0\nHeight=0\n$WndTitle=Nh\xC3\xA2n v\xE1\xBA\xADt\n\
              [Name]\n._WndType=WndText\nLeft=118\nTop=166\nWidth=100\nHeight=12\n$Text=T\xC3\xAAn\n\
              [Level]\n._WndType=WndText\nLeft=22\nTop=260\nWidth=170\nHeight=14\n$PrefixText=C\xE1\xBA\xA5p:\n$Text=C\xE1\xBA\xA5p:\n\
              [Tong]\n._WndType=WndText\nLeft=22\nTop=365\nWidth=170\nHeight=15\n$PrefixText=Bang ph\xC3\xA1i:\n$Text=Ch\xC6\xB0a\n\
              [Brother]\n._WndType=WndText\nLeft=39\nTop=308\nWidth=170\nHeight=15\n$PrefixText=K\xE1\xBA\xBFt ngh\xC4\xA9a:\n\
              [TitleList_List]\n._WndType=WndList\nLeft=0\nTop=0\nWidth=50\nHeight=90\n",
            LEGACY_F3_TAB1_BASE_INFO_HASH,
        );
        let tab2 = parse_layout(
            b"[Main]\n._WndType=WndImage\nLeft=0\nTop=57\nWidth=390\nHeight=388\n$WndTitle=Th\xC3\xB4ng tin b\xE1\xBA\xA1n \xC4\x91\xE1\xBB\x93ng h\xC3\xA0nh\n",
            LEGACY_F3_TAB2_PET_HASH,
        );
        let composed =
            compose_legacy_f3_layout(&frame, &equip, [Some(&tab1), Some(&tab2), None, None]);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![composed]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_F3_FRAME_HASH));

        let mut controller = ItemScreenController::new(ROOM_BAG);
        {
            let screen = &mut shell.screens_mut()[0];
            bind_legacy_f3_widgets(screen, |_| true);
            controller.set_f3_tab(screen, 0);

            // Unsynced & unmarried: BtnInfoPad_3 and BtnInfoPad_4 are hidden; WndTitle updated from Tab 0 $WndTitle.
            let btn3 = screen.tree.find("BtnInfoPad_3").unwrap();
            let btn4 = screen.tree.find("BtnInfoPad_4").unwrap();
            assert!(screen
                .tree
                .widget(btn3)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN));
            assert!(screen
                .tree
                .widget(btn4)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN));
            let title_id = screen.tree.find("WndTitle").unwrap();
            assert_eq!(
                screen.tree.widget(title_id).unwrap().class,
                WndClass::WndText
            );
            assert_eq!(
                screen
                    .tree
                    .widget(title_id)
                    .unwrap()
                    .props
                    .get_text("$Text")
                    .as_deref(),
                Some("Nhân vật")
            );

            // BtnInfoPad_3/4 disambiguated labels + preserved $Tip.
            assert_eq!(
                screen
                    .tree
                    .widget(btn3)
                    .unwrap()
                    .props
                    .get_text("$Label")
                    .as_deref(),
                Some("Sư đồ")
            );
            assert_eq!(
                screen
                    .tree
                    .widget(btn4)
                    .unwrap()
                    .props
                    .get_text("$Label")
                    .as_deref(),
                Some("Kết hôn")
            );
            assert_eq!(
                screen
                    .tree
                    .widget(btn3)
                    .unwrap()
                    .props
                    .get_text("$Tip")
                    .as_deref(),
                Some("Thông tin sư đồ")
            );
            assert_eq!(
                screen
                    .tree
                    .widget(btn4)
                    .unwrap()
                    .props
                    .get_text("$Tip")
                    .as_deref(),
                Some("Thông tin kết hôn")
            );

            // Tab 1 promotion & colliding/internal hiding.
            for promoted in ["TabPage_1_Name", "TabPage_1_Level", "TabPage_1_Tong"] {
                let id = screen.tree.find(promoted).unwrap();
                assert_eq!(
                    screen.tree.widget(id).unwrap().class,
                    WndClass::WndPrefixText
                );
            }
            for hidden in ["TabPage_1_Brother", "TabPage_1_TitleList_List"] {
                let id = screen.tree.find(hidden).unwrap();
                assert!(screen
                    .tree
                    .widget(id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::HIDDEN));
            }

            // Enable marriage only -> BtnInfoPad_4 compacts to slot 3 (Left=232); then enable Master/Prentice -> BtnInfoPad_4 shifts to slot 4 where MainHead + (380, 40) -> (381, 95) hits it.
            controller.set_f3_marriage_enabled(Some(screen), true);
            assert_eq!(screen.tree.widget(btn4).unwrap().local.x, 232);
            controller.set_f3_master_prentice_enabled(Some(screen), true);
            assert!(!screen
                .tree
                .widget(btn3)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN));
            assert!(!screen
                .tree
                .widget(btn4)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN));
            assert_eq!(screen.tree.widget(btn4).unwrap().local.x, 309);
            assert_eq!(
                screen.tree.hit_test_interactive(PointI::new(381, 95)),
                Some(btn4)
            );

            // Switching to Tab 2 updates WndTitle.
            controller.set_f3_tab(screen, 2);
            assert_eq!(
                screen
                    .tree
                    .widget(title_id)
                    .unwrap()
                    .props
                    .get_text("$Text")
                    .as_deref(),
                Some("Thông tin bạn đồng hành")
            );
        }
    }
}
