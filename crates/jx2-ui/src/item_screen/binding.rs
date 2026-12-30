use super::constants::SCRIPT_F3_TABS;
use super::{
    LEGACY_F3_FRAME_HASH, LEGACY_F4_EXT_BAG_HASH, LEGACY_F4_INVENTORY_HASH, LEGACY_F4_LOCK_OP_HASH,
    LEGACY_PROMPT_HASH, SCRIPT_F3_CLOSE, SCRIPT_F3_CLOSE_ATTR2, SCRIPT_F3_FORCE_UNLOCK,
    SCRIPT_F3_ITEM_UNLOCKING, SCRIPT_F3_LEVEL_UP, SCRIPT_F3_LEVEL_UP_FAIR,
    SCRIPT_F3_MP_CHANGE_WORDS, SCRIPT_F3_MP_CREATE_TASK, SCRIPT_F3_OPEN_ATTR2,
    SCRIPT_F3_OPEN_LEFT_PEARL, SCRIPT_F3_TITLE_DROPDOWN, SCRIPT_F3_TOGGLE_COAT,
    SCRIPT_F3_TURN_LEFT, SCRIPT_F3_TURN_RIGHT, SCRIPT_F4_CLOSE, SCRIPT_F4_EXT_CLOSE,
    SCRIPT_F4_EXT_NEXT_PAGE, SCRIPT_F4_EXT_PREV_PAGE, SCRIPT_F4_EX_BAG, SCRIPT_F4_LOCK,
    SCRIPT_F4_LOCK_OP_CLOSE, SCRIPT_F4_LOCK_OP_CONFIRM_UNLOCK, SCRIPT_F4_LOCK_OP_UNLOCK,
    SCRIPT_F4_OPEN_F3, SCRIPT_F4_PASSWORD, SCRIPT_F4_SEPARATE_ITEM, SCRIPT_F4_SORT,
    SCRIPT_F4_SORT_CANCEL, SCRIPT_F4_SORT_CONFIRM, SCRIPT_F4_STALL,
};
use crate::geometry::RectI;
use crate::layout::{RawValue, WndClass};
use crate::shell::OpenScreen;
use crate::tree::{WidgetFlags, WidgetId};

pub(super) fn set_widget_class_and_script(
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

pub(super) fn hide_widget_by_name(screen: &mut OpenScreen, name: &str) {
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

pub(super) fn set_f3_attr2_open(screen: &mut OpenScreen, tab0_active: bool, open: bool) {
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
pub(super) fn apply_f3_tab_gating(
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
pub fn bind_legacy_f3_widgets(screen: &mut OpenScreen, sprite_exists: impl FnMut(u32) -> bool) {
    if screen.hash != LEGACY_F3_FRAME_HASH {
        return;
    }
    bind_f3_frame(screen);
    bind_f3_base_info(screen);
    bind_f3_equipment(screen);
    bind_f3_model_views(screen);
    bind_f3_social(screen);
    strip_missing_f3_sprites(screen, sprite_exists);
    set_f3_attr2_open(screen, true, false);
}
fn bind_f3_frame(screen: &mut OpenScreen) {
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
}
fn bind_f3_base_info(screen: &mut OpenScreen) {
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
}
fn bind_f3_equipment(screen: &mut OpenScreen) {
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
}
fn bind_f3_model_views(screen: &mut OpenScreen) {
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
}
fn bind_f3_social(screen: &mut OpenScreen) {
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
}
fn strip_missing_f3_sprites(screen: &mut OpenScreen, mut sprite_exists: impl FnMut(u32) -> bool) {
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
        bind_inventory(screen);
    } else {
        bind_extension(screen);
    }
}
fn bind_inventory(screen: &mut OpenScreen) {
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
}
fn bind_extension(screen: &mut OpenScreen) {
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
