use std::num::NonZeroU16;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_combat::format_skill_tooltip_with_context;
use jx2_item::ItemTemplate;
use jx2_text::layout::{layout, LayoutOptions, TextMeasurer, WrapMode};
use jx2_text::{RichText, TextContext};
use jx2_ui::render::append_solid_box;
use jx2_ui::widgets::tooltip::{
    measure_tooltip_size, place_tooltip, TOOLTIP_PADDING_X, TOOLTIP_PADDING_Y,
};
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, QuickBarHudModel,
    RawValue, RectI, ScreenId, SpriteKey, UiCooldownSweep, UiQuad, UiTextCmd, UiTree, WidgetFlags,
    WidgetId, WndClass,
};
use jx2_vfs::VirtualFileSystem;

pub(crate) const F5_SKILLS_HASH: u32 = 0x4A58_3505;
pub(crate) const F5_INFO_HASH: u32 = 0x4A58_3524;

pub const LEGACY_F5_FRAME_HASH: u32 = 0xc6f2_4499;
pub const LEGACY_F5_LIVE_SKILL_HASH: u32 = 0x2af9_7e06;
pub const LEGACY_F5_BOOK_HASH: u32 = 0xe615_0d9f;
pub(crate) const LEGACY_F5_NO_ROUTE_HASH: u32 = 0xdb79_3830;
pub const LEGACY_QUICKBAR_HASH: u32 = 0xf6ac_8088;
pub const LEGACY_SKILL_BAR_HASH: u32 = 0xbf32_c1af;
pub const LEGACY_SKILL_TREE_POPUP_HASH: u32 = 0x49ed_0636;
pub const LEGACY_SELECT_SKILL_LEVEL_HASH: u32 = 0xbf24_03f6;

const SKILL_BAR_CHILD_SECTIONS: [&str; 5] = [
    "ImediaRightSkill",
    "RightUseLevelNum",
    "ImediaLeftSkill",
    "LeftUseLevelNum",
    "txtCurBooks",
];

pub(crate) const SCRIPT_F5_CLOSE: &str = "SkillF5Close()";
pub const SCRIPT_F5_TABS: [&str; 4] = ["SkillF5Tab0", "SkillF5Tab1", "SkillF5Tab2", "SkillF5Tab3"];
pub const SCRIPT_F5_LIVE_FORWARD: &str = "SkillF5LiveForward()";
pub const SCRIPT_F5_LIVE_BACK: &str = "SkillF5LiveBack()";
pub const SCRIPT_F5_BOOK_ADD_POINT: &str = "SkillF5BookAddPoint()";
pub const SCRIPT_F5_SUB_BOOK_ADD_POINT: &str = "SkillF5SubBookAddPoint()";
pub const SCRIPT_F5_BOOK_UP: &str = "SkillF5BookUp()";
pub const SCRIPT_F5_BOOK_DOWN: &str = "SkillF5BookDown()";
pub const SCRIPT_F5_SUB_BOOK_UP: &str = "SkillF5SubBookUp()";
pub const SCRIPT_F5_SUB_BOOK_DOWN: &str = "SkillF5SubBookDown()";
const F5_TAB_TITLES: [&str; 4] = ["Võ công", "Kỹ năng sống", "Mật tịch", "Phó Mật tịch"];
pub(crate) const SCRIPT_LEVEL_PICKER_CLOSE: &str = "SkillLevelPickerClose()";
pub(crate) const SCRIPT_QB_PREV_PAGE: &str = "QuickBarPrevPage()";
pub(crate) const SCRIPT_QB_NEXT_PAGE: &str = "QuickBarNextPage()";
pub(crate) const SCRIPT_SKILLBAR_LEFT: &str = "Open([[leftskill]])";
pub(crate) const SCRIPT_SKILLBAR_RIGHT: &str = "Open([[rightskill]])";

const SKILL_TREE_COLS_PER_ROW: usize = 6;
const DEFAULT_SKILL_TREE_LEFT_POS: (i32, i32) = (740, 400);
const DEFAULT_SKILL_TREE_RIGHT_POS: (i32, i32) = (740, 400);
const DEFAULT_SKILL_TREE_BTN_SIZE: (i32, i32) = (40, 40);

pub(crate) const fn is_f5_skills_hash(hash: u32) -> bool {
    matches!(hash, F5_SKILLS_HASH | LEGACY_F5_FRAME_HASH)
}

const MAX_VISIBLE_ROWS: usize = 8;
const HUD_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 0);

const F5_SKILLS_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=330\n\
Top=96\n\
Width=256\n\
Height=240\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=12\n\
Top=8\n\
Width=232\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=LEARNED SKILLS\n";

const F5_INFO_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=190\n\
Top=170\n\
Width=420\n\
Height=260\n";

pub(crate) fn skill_layout() -> LayoutDoc {
    parse_layout(F5_SKILLS_INI, F5_SKILLS_HASH)
}

pub(crate) fn skill_info_layout() -> LayoutDoc {
    parse_layout(F5_INFO_INI, F5_INFO_HASH)
}

fn find_section_ci(doc: &LayoutDoc, name: &str) -> Option<usize> {
    doc.sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(name))
}

fn reparent_unlinked_in_doc(doc: &mut LayoutDoc, target: usize) {
    for (idx, sec) in doc.sections.iter_mut().enumerate() {
        if idx == target || sec.parent_index.is_some() {
            continue;
        }
        sec.parent_index = Some(target);
        sec.implicit_parent = false;
    }
}

/// Composes the legacy F5 frame (`0xc6f24499`) with the active route skill tree and jump skill (`0xedd10ced`).
pub fn compose_legacy_f5_layout(
    frame: &LayoutDoc,
    pad: &LayoutDoc,
    jump: Option<&LayoutDoc>,
) -> LayoutDoc {
    compose_legacy_f5_layout_with_tabs(frame, pad, jump, [None, None, None])
}

/// Composes the legacy F5 frame (`0xc6f24499`) with Tab 0's route pad, jump skill (`0xedd10ced`),
/// and optional secondary tab layouts (`TabPage_1..TabPage_3`).
pub fn compose_legacy_f5_layout_with_tabs(
    frame: &LayoutDoc,
    pad: &LayoutDoc,
    jump: Option<&LayoutDoc>,
    tab_docs: [Option<&LayoutDoc>; 3],
) -> LayoutDoc {
    let mut doc = frame.clone();
    doc.hash = LEGACY_F5_FRAME_HASH;
    let Some(frame_head) = find_section_ci(&doc, "MainHead").or(doc.root) else {
        return doc;
    };
    reparent_unlinked_in_doc(&mut doc, frame_head);

    let jump_skill_sec =
        jump.and_then(|j| find_section_ci(j, "SkillBox_Jump").map(|i| &j.sections[i]));
    let offset = doc.sections.len();
    let pad_main_local = find_section_ci(pad, "Main").or(pad.root);
    let mut pad_main_in_doc = None;
    let mut pad_main0_in_doc = None;
    let mut jump_found_in_pad = false;

    for (i, sec) in pad.sections.iter().enumerate() {
        let mut cloned = sec.clone();
        if ["TxtSubTitle", "Info"]
            .iter()
            .any(|n| cloned.name.eq_ignore_ascii_case(n))
            && !cloned.type_declared
        {
            cloned.class = WndClass::WndText;
            cloned.type_declared = true;
        }
        if Some(i) == pad_main_local {
            cloned.parent_index = Some(frame_head);
            cloned.implicit_parent = false;
            pad_main_in_doc = Some(offset + i);
        } else if let Some(parent_idx) = cloned.parent_index {
            cloned.parent_index = Some(offset + parent_idx);
        } else {
            cloned.parent_index = pad_main_local.map(|m| offset + m);
        }

        if cloned.name.eq_ignore_ascii_case("Main0") {
            pad_main0_in_doc = Some(offset + i);
        }
        if cloned.name.eq_ignore_ascii_case("SkillBox_Jump") {
            jump_found_in_pad = true;
            if let Some(jsec) = jump_skill_sec {
                for entry in jsec.explicit.iter() {
                    let missing = cloned
                        .explicit
                        .get_bytes(&entry.key)
                        .is_none_or(|v| v.iter().all(|b| b.is_ascii_whitespace()));
                    if missing && !entry.key.eq_ignore_ascii_case("._Parent") {
                        cloned
                            .explicit
                            .insert(entry.key.clone(), entry.value.clone());
                        if let Some(resolved) = cloned.resolved.as_mut() {
                            resolved.insert(entry.key.clone(), entry.value.clone());
                        }
                    }
                }
            }
        }
        doc.sections.push(cloned);
    }

    if !jump_found_in_pad {
        if let Some(jsec) = jump_skill_sec {
            let mut cloned = jsec.clone();
            cloned.parent_index = Some(pad_main0_in_doc.or(pad_main_in_doc).unwrap_or(frame_head));
            cloned.implicit_parent = false;
            doc.sections.push(cloned);
        }
    }

    apply_pad_header_text(&mut doc, pad, pad_main_local);

    let frame_head_name = doc.sections[frame_head].name.clone();
    for (slot, maybe_tab) in tab_docs.into_iter().enumerate() {
        let Some(tab_doc) = maybe_tab else {
            continue;
        };
        let tab_idx = slot + 1;
        let tab_offset = doc.sections.len();
        let tab_main_local = find_section_ci(tab_doc, "Main")
            .or_else(|| find_section_ci(tab_doc, "wndMain"))
            .or(tab_doc.root);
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
                    || cloned.parent.as_deref().is_some_and(|p| {
                        p.eq_ignore_ascii_case("Main") || p.eq_ignore_ascii_case("wndMain")
                    }) {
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
    doc
}

// Header text comes from active pad `[Main]` `$WndSubTitle`/`$WndLabel`; see docs/evidence/f5-route-sync-and-chat-sysmsg.md §2.
fn apply_pad_header_text(doc: &mut LayoutDoc, pad: &LayoutDoc, pad_main: Option<usize>) {
    for name in ["WndSubTitle", "WndLabel"] {
        let Some(idx) = find_section_ci(doc, name) else {
            continue;
        };
        let value = pad_main
            .and_then(|m| pad.sections[m].explicit.get(&format!("${name}")))
            .cloned()
            .unwrap_or_else(|| RawValue::text(""));
        let section = &mut doc.sections[idx];
        if let Some(resolved) = section.resolved.as_mut() {
            resolved.insert("$Text", value.clone());
        }
        section.explicit.insert("$Text", value);
    }
}

/// Normalizes a legacy QuickBar (`0xf6ac8088`) layout document.
pub fn prepare_legacy_quickbar_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_QUICKBAR_HASH;
    if let Some(main_idx) = find_section_ci(&doc, "Main").or(doc.root) {
        reparent_unlinked_in_doc(&mut doc, main_idx);
        doc.root = Some(main_idx);
    }
    doc
}

/// Normalizes a legacy F5 skill level-picker (`0xbf2403f6`) layout document.
pub fn prepare_legacy_select_skill_level_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_SELECT_SKILL_LEVEL_HASH;
    if let Some(main_idx) = find_section_ci(&doc, "ImgMain").or(doc.root) {
        let root_sec = &mut doc.sections[main_idx];
        root_sec.class = WndClass::WndImage;
        root_sec.type_declared = true;
        reparent_unlinked_in_doc(&mut doc, main_idx);
        doc.root = Some(main_idx);
    }
    doc
}

// See docs/evidence/minimap-radar-and-world-hud-assembly.md Addendum §4.
pub fn prepare_legacy_skill_bar_layout(doc: &mut LayoutDoc) {
    doc.hash = LEGACY_SKILL_BAR_HASH;
    let Some(wnd_main_idx) = find_section_ci(doc, "wndMain").or(doc.root) else {
        return;
    };
    let wnd_main_name = Arc::clone(&doc.sections[wnd_main_idx].name);
    for (idx, sec) in doc.sections.iter_mut().enumerate() {
        if idx == wnd_main_idx || sec.parent_index.is_some() {
            continue;
        }
        if SKILL_BAR_CHILD_SECTIONS
            .iter()
            .any(|name| sec.name.eq_ignore_ascii_case(name))
        {
            sec.parent = Some(Arc::clone(&wnd_main_name));
            sec.parent_index = Some(wnd_main_idx);
            sec.implicit_parent = false;
            sec.explicit
                .insert("._Parent", RawValue::text(wnd_main_name.as_ref()));
            if let Some(resolved) = sec.resolved.as_mut() {
                resolved.insert("._Parent", RawValue::text(wnd_main_name.as_ref()));
            }
        }
    }
    doc.root = Some(wnd_main_idx);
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
            | WndClass::WndObjectBox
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

fn strip_missing_sprites(screen: &mut OpenScreen, mut sprite_exists: impl FnMut(u32) -> bool) {
    let missing: Vec<(WidgetId, bool)> = screen
        .tree
        .arena()
        .iter()
        .filter_map(|w| {
            let path = w.props.get_bytes("Image")?;
            if path.is_empty() {
                return None;
            }
            let hash = jx2_vfs::hash_bytes(path);
            (!sprite_exists(hash)).then(|| (w.id, screen.tree.children(w.id).next().is_none()))
        })
        .collect();
    for (id, is_leaf) in missing {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.props.insert("Image", RawValue::text(""));
            if is_leaf {
                w.flags.insert(WidgetFlags::HIDDEN);
                w.flags.remove(WidgetFlags::INTERACTIVE);
            }
        }
    }
}

/// Binds native widget classes, scripts, and missing-`.spr` guards on the legacy F5 skill screen.
pub(crate) fn bind_legacy_f5_widgets(
    screen: &mut OpenScreen,
    mut sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash != LEGACY_F5_FRAME_HASH {
        return;
    }
    set_widget_class_and_script(
        screen,
        "BtnClose",
        WndClass::WndButton,
        Some(SCRIPT_F5_CLOSE),
    );
    set_widget_class_and_script(screen, "BtnHelp", WndClass::WndButton, None);
    if let Some(id) = screen.tree.find("BtnHelp") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.insert(WidgetFlags::DISABLED);
        }
    }
    for (i, script) in SCRIPT_F5_TABS.iter().enumerate() {
        let name = format!("BtnInfoPad_{i}");
        set_widget_class_and_script(screen, &name, WndClass::WndLabeledBtn, Some(script));
        if let Some(id) = screen.tree.find(&name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::DISABLED);
            }
            screen.set_button_checked(id, i == 0);
        }
    }
    if let Some(id) = screen.tree.find("WndTitle") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.props.insert("$Text", RawValue::text(F5_TAB_TITLES[0]));
        }
    }
    set_widget_class_and_script(screen, "BGBtn_10", WndClass::WndButton, None);
    set_widget_class_and_script(screen, "BGBtn_11", WndClass::WndButton, None);

    let skill_box_ids: Vec<WidgetId> = screen
        .tree
        .arena()
        .iter()
        .filter(|w| w.name.starts_with("SkillBox_"))
        .map(|w| w.id)
        .collect();
    for id in skill_box_ids {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.class = WndClass::WndObjectBox;
            w.flags.insert(WidgetFlags::INTERACTIVE);
            w.flags.remove(WidgetFlags::DUMMY);
        }
    }

    for template in [
        "LearnSkillBtn",
        "UseLevelCtrlBtn",
        "UseLevelLabelBtn",
        "Book",
    ] {
        hide_widget_by_name(screen, template);
    }

    if let Some(id) = screen.tree.find("LearnSkillBtn") {
        let strip_learn = screen
            .tree
            .widget(id)
            .and_then(|w| w.props.get_bytes("LearnSkill_Image"))
            .filter(|p| !p.is_empty())
            .is_some_and(|p| !sprite_exists(jx2_vfs::hash_bytes(p)));
        let strip_level_up = screen
            .tree
            .widget(id)
            .and_then(|w| w.props.get_bytes("LevelUpSkill_Image"))
            .filter(|p| !p.is_empty())
            .is_some_and(|p| !sprite_exists(jx2_vfs::hash_bytes(p)));
        if let Some(w) = screen.tree.widget_mut(id) {
            if strip_learn {
                w.props.insert("LearnSkill_Image", RawValue::text(""));
            }
            if strip_level_up {
                w.props.insert("LevelUpSkill_Image", RawValue::text(""));
            }
        }
    }

    strip_missing_sprites(screen, sprite_exists);
    for (btn_name, script) in [
        ("TabPage_1_btnForward", SCRIPT_F5_LIVE_FORWARD),
        ("TabPage_1_btnBack", SCRIPT_F5_LIVE_BACK),
        ("TabPage_2_BtnAddPoint", SCRIPT_F5_BOOK_ADD_POINT),
        ("TabPage_3_BtnAddPoint", SCRIPT_F5_SUB_BOOK_ADD_POINT),
        ("TabPage_2_BtnUp", SCRIPT_F5_BOOK_UP),
        ("TabPage_2_BtnDown", SCRIPT_F5_BOOK_DOWN),
        ("TabPage_3_BtnUp", SCRIPT_F5_SUB_BOOK_UP),
        ("TabPage_3_BtnDown", SCRIPT_F5_SUB_BOOK_DOWN),
    ] {
        set_widget_class_and_script(screen, btn_name, WndClass::WndButton, Some(script));
        if let Some(id) = screen.tree.find(btn_name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::HIDDEN);
                w.flags.remove(WidgetFlags::DISABLED);
            }
        }
    }
    for obj_skill in ["TabPage_2_ObjSkill", "TabPage_3_ObjSkill"] {
        set_widget_class_and_script(screen, obj_skill, WndClass::WndObjectBox, None);
        if let Some(id) = screen.tree.find(obj_skill) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::DUMMY);
            }
        }
    }
    for hidden_article in [
        "TabPage_2_ListArticle",
        "TabPage_2_ListArticle_List",
        "TabPage_2_ListArticle_Scroll",
        "TabPage_3_ListArticle_List",
        "TabPage_3_ListArticle_Scroll",
    ] {
        hide_widget_by_name(screen, hidden_article);
    }
    if let Some(id) = screen.tree.find("TabPage_3_ListArticle") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.class = WndClass::WndList;
            w.flags.remove(WidgetFlags::DUMMY);
            w.flags.insert(WidgetFlags::HIDDEN);
        }
    }
    for bar_name in [
        "TabPage_1_ExpProgress1",
        "TabPage_1_ExpProgress2",
        "TabPage_1_ExpProgress3",
        "TabPage_1_ExpProgress4",
        "TabPage_2_Progress",
        "TabPage_3_Progress",
    ] {
        if let Some(id) = screen.tree.find(bar_name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::HIDDEN);
            }
        }
    }
    clean_legacy_f5_secondary_tab_placeholders(screen);
}

fn is_legacy_f5_dummy_text_widget(name: &str) -> bool {
    if let Some(rest) = name.strip_prefix("TabPage_1_") {
        return matches!(
            rest,
            "txtName1"
                | "txtName2"
                | "txtName3"
                | "txtName4"
                | "txtExp1"
                | "txtExp2"
                | "txtExp3"
                | "txtExp4"
                | "txtLevel1"
                | "txtLevel2"
                | "txtLevel3"
                | "txtLevel4"
        );
    }
    if let Some(rest) = name
        .strip_prefix("TabPage_2_")
        .or_else(|| name.strip_prefix("TabPage_3_"))
    {
        return matches!(
            rest,
            "TxtSecretName"
                | "TxtProgress"
                | "TxtPractice"
                | "TxtDescrib_0"
                | "TxtDescrib_1"
                | "TxtDescrib_2"
        );
    }
    false
}

fn clean_legacy_f5_secondary_tab_placeholders(screen: &mut OpenScreen) {
    let tab_widget_ids: Vec<WidgetId> = screen
        .tree
        .arena()
        .iter()
        .filter(|w| {
            w.name.starts_with("TabPage_1_")
                || w.name.starts_with("TabPage_2_")
                || w.name.starts_with("TabPage_3_")
        })
        .map(|w| w.id)
        .collect();
    for id in tab_widget_ids {
        let Some(w) = screen.tree.widget_mut(id) else {
            continue;
        };
        let clear_text = is_legacy_f5_dummy_text_widget(w.name.as_ref())
            || w.props.get_bytes("$Text").is_some_and(|raw| {
                let s = String::from_utf8_lossy(raw);
                s.contains("%d") || s.contains("%s") || s.trim() == "999" || s.contains("999/")
            });
        if clear_text {
            w.props.insert("$Text", RawValue::text(""));
        }
    }
}

/// Binds native widget classes, scripts, and collapsed sub-bar visibility on the legacy QuickBar (`0xf6ac8088`).
pub fn bind_legacy_quickbar_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash != LEGACY_QUICKBAR_HASH {
        return;
    }
    if let Some(main_id) = screen.tree.find("Main").or(Some(screen.root)) {
        if let Some(w) = screen.tree.widget_mut(main_id) {
            w.flags.remove(WidgetFlags::DUMMY);
            w.flags.insert(WidgetFlags::INTERACTIVE);
        }
    }
    set_widget_class_and_script(
        screen,
        "BtnMainPrePage",
        WndClass::WndButton,
        Some(SCRIPT_QB_PREV_PAGE),
    );
    set_widget_class_and_script(
        screen,
        "BtnMainNextPage",
        WndClass::WndButton,
        Some(SCRIPT_QB_NEXT_PAGE),
    );
    set_widget_class_and_script(screen, "BtnMainExpand", WndClass::WndButton, None);
    if let Some(id) = screen.tree.find("BtnMainExpand") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.insert(WidgetFlags::DISABLED);
        }
    }

    for hidden in [
        "SubBar",
        "SubBarImg",
        "BarPageNum",
        "BarBox_0",
        "BarSpecialNum_0",
        "BarLock",
        "BarUnlock",
        "BtnClose",
        "BtnHelp",
        "BtnMainPand",
        "MainBox_0",
        "ShortKeyNum_0",
        "SpecialNum_0",
    ] {
        hide_widget_by_name(screen, hidden);
    }

    strip_missing_sprites(screen, sprite_exists);
}

// See docs/evidence/minimap-radar-and-world-hud-assembly.md Addendum §4.
// See docs/evidence/mount-sync-skillbar-and-cast-gates.md §2.
pub fn bind_legacy_skill_bar_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_SKILL_BAR_HASH {
        return;
    }
    if let Some(root) = screen.tree.widget_mut(screen.root) {
        root.flags.remove(WidgetFlags::DUMMY);
        root.flags.insert(WidgetFlags::PENETRABLE);
    }
    hide_widget_by_name(screen, "txtCurBooks");
    for name in ["LeftUseLevelNum", "RightUseLevelNum"] {
        if let Some(id) = screen.tree.find(name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndText;
                w.flags.remove(WidgetFlags::DUMMY);
                w.flags.insert(WidgetFlags::PENETRABLE);
                w.props.insert("$Text", RawValue::text(""));
            }
        }
    }
    for (name, script) in [
        ("ImediaLeftSkill", SCRIPT_SKILLBAR_LEFT),
        ("ImediaRightSkill", SCRIPT_SKILLBAR_RIGHT),
    ] {
        set_widget_class_and_script(screen, name, WndClass::WndButton, Some(script));
        if let Some(id) = screen.tree.find(name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::DUMMY);
            }
        }
    }
}

/// Binds `ImgMain` (`Image` vs `BigImage` at `0x006d426a`), `SkillBox_0..19`, and buttons on `0xbf2403f6`.
pub(crate) fn bind_legacy_select_skill_level_widgets(
    screen: &mut OpenScreen,
    max_level: u8,
    mut sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash != LEGACY_SELECT_SKILL_LEVEL_HASH {
        return;
    }
    let max_slots = usize::from(max_level.min(20));
    if let Some(root_local) = screen.tree.widget(screen.root).map(|w| w.local) {
        if max_slots > 10 {
            let big_img = screen
                .tree
                .widget(screen.root)
                .and_then(|w| w.props.get_bytes("BigImage"))
                .filter(|b| !b.is_empty())
                .map(Vec::from);
            if let Some(big) = big_img {
                if let Some(w) = screen.tree.widget_mut(screen.root) {
                    w.props.insert("Image", RawValue::raw(big));
                }
            }
            if root_local.width < 229 || root_local.height < 217 {
                screen.tree.set_local_rect(
                    screen.root,
                    RectI::new(
                        root_local.x,
                        root_local.y,
                        root_local.width.max(229),
                        root_local.height.max(217),
                    ),
                );
            }
        } else {
            screen.tree.set_local_rect(
                screen.root,
                RectI::new(root_local.x, root_local.y, root_local.width.max(228), 128),
            );
        }
    }

    set_widget_class_and_script(
        screen,
        "CloseBtn",
        WndClass::WndButton,
        Some(SCRIPT_LEVEL_PICKER_CLOSE),
    );
    set_widget_class_and_script(screen, "BtnHelp", WndClass::WndButton, None);
    if let Some(id) = screen.tree.find("BtnHelp") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.insert(WidgetFlags::DISABLED);
        }
    }

    for i in 0..20usize {
        let box_name = format!("SkillBox_{i}");
        if i < max_slots {
            if let Some(id) = screen.tree.find(&box_name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.class = WndClass::WndObjectBox;
                    w.flags.remove(WidgetFlags::HIDDEN | WidgetFlags::DUMMY);
                    w.flags.insert(WidgetFlags::INTERACTIVE);
                }
            }
        } else {
            hide_widget_by_name(screen, &box_name);
        }
        hide_widget_by_name(screen, &format!("TxtLevel_{i}"));
    }

    strip_missing_sprites(screen, &mut sprite_exists);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PendingSkillDrag {
    pub screen_id: ScreenId,
    pub local_dw_id: u32,
    pub skill_id: u16,
    pub chosen_level: u8,
    pub start: PointI,
    pub sticky: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SkillLevelPickerState {
    pub skill_id: u16,
    pub max_level: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillBarSelectorMode {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillBarSelectorCell {
    pub skill_id: u16,
    pub level: u8,
    pub rect: RectI,
}

/// State and layout metrics for `KUiSkillTree` (`0x49ed0636`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillBarSelectorState {
    pub left_btn_pos: (i32, i32),
    pub right_btn_pos: (i32, i32),
    pub btn_size: (i32, i32),
    pub active: Option<SkillBarSelectorMode>,
}

impl Default for SkillBarSelectorState {
    fn default() -> Self {
        Self {
            left_btn_pos: DEFAULT_SKILL_TREE_LEFT_POS,
            right_btn_pos: DEFAULT_SKILL_TREE_RIGHT_POS,
            btn_size: DEFAULT_SKILL_TREE_BTN_SIZE,
            active: None,
        }
    }
}

impl SkillBarSelectorState {
    /// Parses `LeftBtnPos`, `RightBtnPos`, and `BtnSize` from `0x49ed0636`.
    pub fn from_layout(doc: &LayoutDoc) -> Self {
        let mut state = Self::default();
        state.apply_layout(doc);
        state
    }

    /// Updates layout metrics from `0x49ed0636` while preserving `active`.
    pub fn apply_layout(&mut self, doc: &LayoutDoc) {
        let Some(sec_idx) = find_section_ci(doc, "Main").or(doc.root) else {
            return;
        };
        let sec = &doc.sections[sec_idx];
        if let Some(vals) = sec.get_csv("LeftBtnPos").filter(|v| v.len() >= 2) {
            self.left_btn_pos = (vals[0], vals[1]);
        }
        if let Some(vals) = sec.get_csv("RightBtnPos").filter(|v| v.len() >= 2) {
            self.right_btn_pos = (vals[0], vals[1]);
        }
        if let Some(vals) = sec.get_csv("BtnSize").filter(|v| v.len() >= 2) {
            self.btn_size = (vals[0].max(1), vals[1].max(1));
        }
    }

    /// Returns whether `mode` currently has at least one selectable skill candidate.
    #[must_use]
    pub fn has_candidates(session: &GameSession, mode: SkillBarSelectorMode) -> bool {
        match mode {
            SkillBarSelectorMode::Left => !session.left_skill_candidates().is_empty(),
            SkillBarSelectorMode::Right => !session.right_skill_candidates().is_empty(),
        }
    }

    /// Computes popup bounding rect and 6-per-row above-left skill cells (`0x00703b00..0x007044a0`).
    #[must_use]
    pub fn layout_cells(
        &self,
        session: &GameSession,
        viewport: (i32, i32),
    ) -> Option<(RectI, Vec<SkillBarSelectorCell>)> {
        let mode = self.active?;
        let candidates = match mode {
            SkillBarSelectorMode::Left => session.left_skill_candidates(),
            SkillBarSelectorMode::Right => session.right_skill_candidates(),
        };
        if candidates.is_empty() {
            return None;
        }
        let (base_x, base_y) = match mode {
            SkillBarSelectorMode::Left => self.left_btn_pos,
            SkillBarSelectorMode::Right => self.right_btn_pos,
        };
        let anchor_x = base_x + (viewport.0 - 800);
        let anchor_y = base_y + (viewport.1 - 600);
        let btn_w = self.btn_size.0.max(1);
        let btn_h = self.btn_size.1.max(1);
        let cols = candidates.len().min(SKILL_TREE_COLS_PER_ROW);
        let rows = candidates.len().div_ceil(SKILL_TREE_COLS_PER_ROW);
        let width = (cols as i32) * btn_w;
        let height = (rows as i32) * btn_h;
        let win_left = anchor_x - width + btn_w;
        let win_top = anchor_y - height + btn_h;
        let window_rect = RectI::new(win_left, win_top, width, height);
        let cells = candidates
            .into_iter()
            .enumerate()
            .map(|(idx, (skill_id, level))| {
                let row = idx / SKILL_TREE_COLS_PER_ROW;
                let col = idx % SKILL_TREE_COLS_PER_ROW;
                let x = anchor_x - (col as i32) * btn_w;
                let y = win_top + (row as i32) * btn_h;
                SkillBarSelectorCell {
                    skill_id,
                    level,
                    rect: RectI::new(x, y, btn_w, btn_h),
                }
            })
            .collect();
        Some((window_rect, cells))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SkillHoverTarget {
    pub skill_id: u16,
    pub level: u8,
    pub show_next_level: bool,
    pub anchor_rect: RectI,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BookAppendixHoverTarget {
    pub slot_index: usize,
    pub description: String,
}

#[derive(Debug, Default)]
pub(crate) struct SkillUiState {
    pub scroll_offset: usize,
    pub pending_drag: Option<PendingSkillDrag>,
    pub pending_drag_right_cancel: bool,
    pub level_picker: Option<SkillLevelPickerState>,
    pub info_target: Option<(u32, u16)>,
    pub quickbar_page: u8,
    pub active_f5_route: Option<u8>,
    pub active_tab: u8,
    pub live_skill_page: usize,
    pub book_scroll_offset: [usize; 2],
    pub selector: SkillBarSelectorState,
    pub learn_mode: bool,
    pub hovered_skill: Option<SkillHoverTarget>,
    pub hovered_book_appendix: Option<BookAppendixHoverTarget>,
}

/// Switches the active legacy F5 tab (`0..=3`), toggling `BtnInfoPad_0..3` check states,
/// Tab 0 vs `TabPage_1..3` visibility, and `WndTitle`.
pub(crate) fn set_f5_tab(state: &mut SkillUiState, screen: &mut OpenScreen, tab: u8) {
    let tab = tab.min(3);
    state.active_tab = tab;
    state.hovered_book_appendix = None;
    if tab != 0 {
        state.learn_mode = false;
        state.level_picker = None;
        state.hovered_skill = None;
    }
    if screen.hash != LEGACY_F5_FRAME_HASH {
        return;
    }
    for (i, script) in SCRIPT_F5_TABS.iter().enumerate() {
        let name = format!("BtnInfoPad_{i}");
        set_widget_class_and_script(screen, &name, WndClass::WndLabeledBtn, Some(script));
        if let Some(id) = screen.tree.find(&name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::DISABLED);
            }
            screen.set_button_checked(id, i as u8 == tab);
        }
    }
    let show_tab0 = tab == 0;
    for name in ["Main", "WndSubTitle", "WndLabel"] {
        if let Some(id) = screen.tree.find(name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.set(WidgetFlags::HIDDEN, !show_tab0);
            }
        }
    }
    for idx in 1..=3u8 {
        let name = format!("TabPage_{idx}");
        if let Some(id) = screen.tree.find(&name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.set(WidgetFlags::HIDDEN, idx != tab);
            }
        }
    }
    if let Some(id) = screen.tree.find("WndTitle") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.props
                .insert("$Text", RawValue::text(F5_TAB_TITLES[usize::from(tab)]));
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SkillRow {
    pub skill_id: u16,
    pub learned_level: u16,
    pub rect: RectI,
    pub scissor: RectI,
    pub label_rect: RectI,
    pub learn_rect: Option<RectI>,
    pub info_rect: Option<RectI>,
    pub label: String,
}

fn is_skill_in_active_route(session: &GameSession, skill_id: u16) -> bool {
    session
        .sim
        .world
        .local_equip_context()
        .and_then(|local| session.sim.world.skills.branch_skill_ids(local.route))
        .is_some_and(|ids| ids.contains(&skill_id))
}

fn listed_skills(session: &GameSession) -> Vec<(u16, u16)> {
    let local_skills = &session.sim.world.local_skills;
    let Some(branch_ids) = session
        .sim
        .world
        .local_equip_context()
        .and_then(|local| session.sim.world.skills.branch_skill_ids(local.route))
    else {
        return local_skills.learned_levels().collect();
    };
    let mut ordered = Vec::new();
    let mut push_unique = |skill_id: u16| {
        if !ordered.iter().any(|&(id, _)| id == skill_id) {
            ordered.push((skill_id, local_skills.base_level(skill_id).unwrap_or(0)));
        }
    };
    for &skill_id in branch_ids {
        push_unique(skill_id);
    }
    if let Some(move_id) = session.sim.world.skills.common_movement_skill_id() {
        push_unique(move_id);
    }
    for (skill_id, _) in local_skills.learned_levels() {
        push_unique(skill_id);
    }
    ordered
}

pub(crate) fn visible_rows(
    root_rect: RectI,
    viewport: (i32, i32),
    session: &GameSession,
    scroll_offset: usize,
    learn_mode: bool,
) -> Vec<SkillRow> {
    let skills = listed_skills(session);
    let max_scroll = skills.len().saturating_sub(MAX_VISIBLE_ROWS);
    let start = scroll_offset.min(max_scroll);
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));

    skills
        .into_iter()
        .skip(start)
        .take(MAX_VISIBLE_ROWS)
        .enumerate()
        .filter_map(|(idx, (skill_id, base_level))| {
            let rect = RectI::new(
                root_rect.x + 12,
                root_rect.y + 36 + (idx as i32) * 24,
                232,
                24,
            );
            let scissor = rect.intersect(&root_rect).intersect(&viewport_rect);
            if scissor.is_empty() {
                return None;
            }
            let mut label = match session.sim.world.skills.display_name(skill_id) {
                Some(name) => format!("{name} LV {base_level}"),
                None => format!("SKILL {skill_id} LV {base_level}"),
            };
            if let Some(def) = session.sim.world.skills.get(skill_id) {
                if def.max_expand_level > 0 {
                    label.push_str(&format!(" MAX {}", def.max_expand_level));
                }
            }
            let has_details = session
                .sim
                .world
                .skills
                .learning_details(skill_id)
                .is_some();
            let learn_rect = (learn_mode && is_skill_in_active_route(session, skill_id))
                .then(|| RectI::new(rect.x + rect.width - 72, rect.y, 24, rect.height));
            let info_rect =
                has_details.then(|| RectI::new(rect.x + rect.width - 44, rect.y, 44, rect.height));
            let label_rect = if learn_rect.is_some() {
                RectI::new(rect.x, rect.y, rect.width - 76, rect.height)
            } else if info_rect.is_some() {
                RectI::new(rect.x, rect.y, rect.width - 48, rect.height)
            } else {
                rect
            };
            Some(SkillRow {
                skill_id,
                learned_level: base_level,
                rect,
                scissor,
                label_rect,
                learn_rect,
                info_rect,
                label,
            })
        })
        .collect()
}

pub(crate) fn slot_rects(viewport_height: i32) -> [RectI; 8] {
    let y = viewport_height.saturating_sub(52).max(0);
    std::array::from_fn(|col| RectI::new(16 + col as i32 * 44, y, 40, 40))
}

pub(crate) fn clipped_slot_rects(viewport: (i32, i32)) -> [RectI; 8] {
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    slot_rects(viewport.1).map(|rect| rect.intersect(&viewport_rect))
}

pub(crate) fn quickbar_slot_at(viewport: (i32, i32), pos: PointI) -> Option<u8> {
    clipped_slot_rects(viewport)
        .into_iter()
        .position(|rect| !rect.is_empty() && rect.contains(pos))
        .map(|col| col as u8)
}

pub(crate) fn legacy_quickbar_slot_rects(
    screen: &OpenScreen,
    viewport: (i32, i32),
) -> Option<[RectI; 8]> {
    if screen.hash != LEGACY_QUICKBAR_HASH {
        return None;
    }
    let main_w = screen.tree.widget(screen.root)?;
    if main_w.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let _ = viewport;
    let interval_x = main_w.props.get_i32("BoxIntervalX").unwrap_or(42);
    let base = screen
        .tree
        .find("MainBox_0")
        .and_then(|id| screen.tree.widget(id))
        .map(|w| {
            RectI::new(
                w.absolute.x,
                w.absolute.y,
                w.absolute.width.max(36),
                w.absolute.height.max(36),
            )
        })
        .unwrap_or_else(|| RectI::new(main_w.absolute.x + 50, main_w.absolute.y + 4, 36, 36));
    Some(std::array::from_fn(|col| {
        RectI::new(
            base.x + (col as i32) * interval_x,
            base.y,
            base.width,
            base.height,
        )
    }))
}

pub(crate) fn legacy_quickbar_slot_at(shell: &DawnUiShell, pos: PointI) -> Option<u8> {
    let viewport = shell.viewport();
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == LEGACY_QUICKBAR_HASH && shell.accepts_input(s.id))?;
    let rects = legacy_quickbar_slot_rects(screen, viewport)?;
    rects
        .into_iter()
        .position(|rect| {
            let clipped = rect.intersect(&viewport_rect);
            !clipped.is_empty() && clipped.contains(pos)
        })
        .map(|col| col as u8)
}

pub(crate) fn local_player_dw_id(session: &GameSession) -> Option<u32> {
    let key = session.sim.world.local_player?;
    session.sim.world.get(key).map(|entity| entity.dw_id)
}

struct LegacyF5SkillBox {
    widget: WidgetId,
    skill_id: u16,
    rect: RectI,
    clip: RectI,
    scissor: RectI,
}

struct LegacyF5LearnBox {
    widget: WidgetId,
    skill_id: u16,
    rect: RectI,
    scissor: RectI,
    level: u16,
    sprite: Option<SpriteKey>,
}

struct LegacyLeadLine {
    lead_type: i32,
    to_skill: usize,
    active: bool,
}

fn legacy_f5_use_level_label_spec(screen: &OpenScreen) -> (i32, i32, u16, [u8; 3]) {
    let Some(w) = screen
        .tree
        .find("UseLevelLabelBtn")
        .and_then(|id| screen.tree.widget(id))
    else {
        return (37, 15, 12, [255, 255, 0]);
    };
    let width = if w.local.width > 0 { w.local.width } else { 37 };
    let height = if w.local.height > 0 {
        w.local.height
    } else {
        15
    };
    let font = w
        .props
        .get_i32("FontSize")
        .or_else(|| w.props.get_i32("Font"))
        .unwrap_or(12)
        .clamp(1, 64) as u16;
    (width, height, font, [255, 255, 0])
}

fn is_widget_tree_visible(tree: &UiTree, id: WidgetId) -> bool {
    let mut cur = Some(id);
    let mut guard = 0usize;
    while let Some(wid) = cur {
        let Some(w) = tree.widget(wid) else {
            return false;
        };
        if w.flags.intersects(WidgetFlags::HIDDEN | WidgetFlags::DUMMY) {
            return false;
        }
        cur = w.parent;
        guard += 1;
        if guard > 4096 {
            return false;
        }
    }
    true
}

fn widget_matches_top_hit(tree: &UiTree, wid: WidgetId, pt: PointI) -> bool {
    if !is_widget_tree_visible(tree, wid) {
        return false;
    }
    if tree.hit_test(pt) != Some(wid) {
        return false;
    }
    if tree
        .widget(wid)
        .is_some_and(|w| w.flags.contains(WidgetFlags::INTERACTIVE))
    {
        return tree.hit_test_interactive(pt) == Some(wid);
    }
    tree.hit_test_interactive(pt).is_none_or(|hit| hit == wid)
}

fn legacy_f5_skill_boxes(screen: &OpenScreen, viewport_rect: RectI) -> Vec<LegacyF5SkillBox> {
    screen
        .tree
        .arena()
        .iter()
        .filter_map(|w| {
            if !w.name.starts_with("SkillBox_") || !is_widget_tree_visible(&screen.tree, w.id) {
                return None;
            }
            let skill_id = w
                .props
                .get_i32("SkillId")
                .and_then(|v| u16::try_from(v).ok())
                .filter(|&id| id > 0)?;
            let scissor = w.absolute.intersect(&w.clip).intersect(&viewport_rect);
            (!scissor.is_empty()).then_some(LegacyF5SkillBox {
                widget: w.id,
                skill_id,
                rect: w.absolute,
                clip: w.clip,
                scissor,
            })
        })
        .collect()
}

// See docs/evidence/f5-skill-tree-tooltip-and-level-picker.md §2 (0x006d64b0..0x006d67ab).
fn legacy_f5_learn_boxes(
    screen: &OpenScreen,
    viewport_rect: RectI,
    session: &GameSession,
    learn_mode: bool,
) -> Vec<LegacyF5LearnBox> {
    if !learn_mode {
        return Vec::new();
    }
    let learn_btn = screen
        .tree
        .find("LearnSkillBtn")
        .and_then(|id| screen.tree.widget(id));
    let tmpl = learn_btn.map(|w| w.local);
    let learn_sprite = learn_btn
        .and_then(|w| w.props.get_bytes("LearnSkill_Image"))
        .filter(|p| !p.is_empty())
        .map(|p| SpriteKey::from_path_bytes(p, 0));
    let level_up_sprite = learn_btn
        .and_then(|w| w.props.get_bytes("LevelUpSkill_Image"))
        .filter(|p| !p.is_empty())
        .map(|p| SpriteKey::from_path_bytes(p, 0));

    let declared_skill_num = screen
        .tree
        .find("Main")
        .and_then(|id| screen.tree.widget(id))
        .and_then(|w| w.props.get_i32("SkillNum"))
        .and_then(|n| usize::try_from(n).ok());

    let mut indexed_boxes = Vec::new();
    let mut max_idx = 0usize;
    for w in screen.tree.arena().iter() {
        let Some(idx) = w
            .name
            .strip_prefix("SkillBox_")
            .and_then(|s| s.parse::<usize>().ok())
        else {
            continue;
        };
        if declared_skill_num.is_some_and(|n| idx >= n) {
            continue;
        }
        max_idx = max_idx.max(idx + 1);
        let skill_id = w
            .props
            .get_i32("SkillId")
            .and_then(|v| u16::try_from(v).ok())
            .filter(|&id| id > 0);
        indexed_boxes.push((idx, w, skill_id));
    }
    let skill_num = declared_skill_num.unwrap_or(max_idx);
    let mut levels_by_idx = vec![0u16; skill_num];
    for &(idx, _, skill_id) in &indexed_boxes {
        if let (Some(sid), Some(slot)) = (skill_id, levels_by_idx.get_mut(idx)) {
            *slot = session.sim.world.local_skills.base_level(sid).unwrap_or(0);
        }
    }

    let mut lead_lines: Vec<LegacyLeadLine> = screen
        .tree
        .arena()
        .iter()
        .filter(|w| w.name.starts_with("LeadLine_"))
        .map(|w| {
            let raw_type = w.props.get_i32("LeadType").unwrap_or(1);
            let lead_type = if (0..=2).contains(&raw_type) {
                raw_type
            } else {
                1
            };
            let from_skill = w
                .props
                .get_i32("FromSkill")
                .and_then(|v| usize::try_from(v).ok())
                .filter(|&i| i < skill_num)
                .unwrap_or(0);
            let to_skill = w
                .props
                .get_i32("ToSkill")
                .and_then(|v| usize::try_from(v).ok())
                .filter(|&i| i < skill_num)
                .unwrap_or(0);
            let level_require = w.props.get_i32("LevelRequire").unwrap_or(1);
            let from_level = levels_by_idx.get(from_skill).copied().unwrap_or(0);
            let active = lead_type == 2 || i32::from(from_level) >= level_require;
            LegacyLeadLine {
                lead_type,
                to_skill,
                active,
            }
        })
        .collect();
    for i in 0..lead_lines.len() {
        if lead_lines[i].lead_type == 2 {
            let target = lead_lines[i].to_skill;
            if lead_lines
                .iter()
                .any(|other| other.lead_type == 1 && other.to_skill == target && !other.active)
            {
                lead_lines[i].active = false;
            }
        }
    }

    let player_level = i32::from(
        session
            .sim
            .world
            .local_equip_context()
            .map(|ctx| ctx.level)
            .unwrap_or(0),
    );

    indexed_boxes
        .into_iter()
        .filter_map(|(idx, w, skill_id)| {
            if !is_widget_tree_visible(&screen.tree, w.id) {
                return None;
            }
            let skill_id = skill_id?;
            if !is_skill_in_active_route(session, skill_id) {
                return None;
            }
            let level = session
                .sim
                .world
                .local_skills
                .base_level(skill_id)
                .unwrap_or(0);
            let unlocked = level > 0
                || lead_lines
                    .iter()
                    .any(|l| l.to_skill == idx && l.lead_type != 1 && l.active);
            if !unlocked {
                return None;
            }

            let def = session.sim.world.skills.get(skill_id);
            let max_level = def.map(|d| d.max_level).unwrap_or(i32::MAX);
            let skill_type = def.map(|d| d.skill_type).unwrap_or(0);
            let top_learnable_level = w.props.get_i32("TopLearnableLevel").unwrap_or(max_level);
            let req_player_level = w.props.get_i32("PlayerLevel").unwrap_or(-1);
            let level_interval = w.props.get_i32("LevelInterval").unwrap_or(0);
            let level_eligible = if level == 0 {
                player_level >= req_player_level
            } else {
                let required_level = if skill_type == 15 && level == 1 {
                    req_player_level + 1
                } else {
                    req_player_level + i32::from(level) * level_interval
                };
                i32::from(level) < top_learnable_level
                    && (player_level >= required_level || top_learnable_level > max_level)
            };
            if !level_eligible {
                return None;
            }

            let btn_rect = match tmpl {
                Some(t) if t.width > 0 && t.height > 0 => {
                    RectI::new(w.absolute.x + t.x, w.absolute.y + t.y, t.width, t.height)
                }
                _ => RectI::new(w.absolute.x + w.absolute.width - 14, w.absolute.y, 14, 14),
            };
            let scissor = btn_rect.intersect(&w.clip).intersect(&viewport_rect);
            if scissor.is_empty() {
                return None;
            }
            let sprite = if level > 0 {
                level_up_sprite
            } else {
                learn_sprite
            };
            Some(LegacyF5LearnBox {
                widget: w.id,
                skill_id,
                rect: btn_rect,
                scissor,
                level,
                sprite,
            })
        })
        .collect()
}

fn hit_f5_row(
    shell: &DawnUiShell,
    session: &GameSession,
    cursor: PointI,
    scroll_offset: usize,
    learn_mode: bool,
) -> Option<(ScreenId, SkillRow)> {
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|screen| screen.tree.hit_test(cursor).is_some())?;
    if screen.hash != F5_SKILLS_HASH || !shell.accepts_input(screen.id) {
        return None;
    }
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    visible_rows(
        root.absolute,
        shell.viewport(),
        session,
        scroll_offset,
        learn_mode,
    )
    .into_iter()
    .find(|row| row.scissor.contains(cursor))
    .map(|row| (screen.id, row))
}

pub(crate) struct LegacyF5SkillHit {
    pub screen_id: ScreenId,
    pub skill_id: u16,
    pub learned_level: u8,
}

pub(crate) fn hit_legacy_f5_active_skill(
    shell: &DawnUiShell,
    session: &GameSession,
    cursor: PointI,
    learn_mode: bool,
    active_tab: u8,
) -> Option<LegacyF5SkillHit> {
    if learn_mode {
        return None;
    }
    let top_screen = shell
        .screens()
        .iter()
        .rev()
        .find(|screen| screen.tree.hit_test(cursor).is_some())?;
    if top_screen.hash != LEGACY_F5_FRAME_HASH || !shell.accepts_input(top_screen.id) {
        return None;
    }
    let viewport = shell.viewport();
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    if let Some(slot_idx) = book_equip_slot_for_tab(active_tab) {
        let wid = top_screen
            .tree
            .find(&format!("TabPage_{active_tab}_ObjSkill"))?;
        if !widget_matches_top_hit(&top_screen.tree, wid, cursor) {
            return None;
        }
        let w = top_screen.tree.widget(wid)?;
        let scissor = w.absolute.intersect(&w.clip).intersect(&viewport_rect);
        if scissor.is_empty() || !scissor.contains(cursor) {
            return None;
        }
        let view = session.equipped_book_view(slot_idx)?;
        if view.book_skill_id == 0 || view.book_skill_level == 0 {
            return None;
        }
        let is_active = view.book_skill_id == 20
            || session
                .sim
                .world
                .skills
                .get(view.book_skill_id)
                .is_none_or(|def| def.skill_type % 100 != 3);
        return is_active.then_some(LegacyF5SkillHit {
            screen_id: top_screen.id,
            skill_id: view.book_skill_id,
            learned_level: view.book_skill_level,
        });
    }
    if active_tab != 0 {
        return None;
    }
    legacy_f5_skill_boxes(top_screen, viewport_rect)
        .into_iter()
        .find_map(|sbox| {
            if !sbox.scissor.contains(cursor)
                || !widget_matches_top_hit(&top_screen.tree, sbox.widget, cursor)
            {
                return None;
            }
            let learned_level = session
                .sim
                .world
                .local_skills
                .base_level(sbox.skill_id)
                .filter(|&lvl| lvl > 0)?;
            let is_active = sbox.skill_id == 20
                || session
                    .sim
                    .world
                    .skills
                    .get(sbox.skill_id)
                    .is_none_or(|def| def.skill_type % 100 != 3);
            is_active.then_some(LegacyF5SkillHit {
                screen_id: top_screen.id,
                skill_id: sbox.skill_id,
                learned_level: learned_level.min(u16::from(u8::MAX)) as u8,
            })
        })
}

pub(crate) fn hit_level_picker_slot(
    shell: &DawnUiShell,
    skill_ui: &SkillUiState,
    cursor: PointI,
) -> Option<(u8, RectI)> {
    let picker = skill_ui.level_picker?;
    let max_slots = picker.max_level.min(20);
    if max_slots == 0 || shell.has_modal() {
        return None;
    }
    let viewport = shell.viewport();
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    if !viewport_rect.contains(cursor) {
        return None;
    }
    let screen = shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH)?;
    if !shell.accepts_input(screen.id) {
        return None;
    }
    let top_at_cursor = shell
        .screens()
        .iter()
        .rev()
        .find(|s| !shell.accepts_input(s.id) || s.tree.hit_test(cursor).is_some())?;
    if top_at_cursor.id != screen.id {
        return None;
    }
    for i in 0..max_slots {
        let name = format!("SkillBox_{i}");
        let Some(wid) = screen.tree.find(&name) else {
            continue;
        };
        if !is_widget_tree_visible(&screen.tree, wid) {
            continue;
        }
        let Some(w) = screen.tree.widget(wid) else {
            continue;
        };
        let scissor = w.absolute.intersect(&w.clip).intersect(&viewport_rect);
        if scissor.contains(cursor) && widget_matches_top_hit(&screen.tree, wid, cursor) {
            return Some((i, w.absolute));
        }
    }
    None
}

pub(crate) fn hit_f5_skill_row(
    shell: &DawnUiShell,
    session: &GameSession,
    cursor: PointI,
    scroll_offset: usize,
    learn_mode: bool,
) -> Option<(ScreenId, u16)> {
    if learn_mode {
        return None;
    }
    let (id, row) = hit_f5_row(shell, session, cursor, scroll_offset, learn_mode)?;
    session
        .sim
        .world
        .local_skills
        .base_level(row.skill_id)
        .is_some()
        .then_some((id, row.skill_id))
}

pub(crate) fn hit_f5_learn(
    shell: &DawnUiShell,
    session: &GameSession,
    cursor: PointI,
    scroll_offset: usize,
    learn_mode: bool,
    active_tab: u8,
) -> Option<(ScreenId, u16)> {
    if !learn_mode {
        return None;
    }
    let top_screen = shell
        .screens()
        .iter()
        .rev()
        .find(|screen| screen.tree.hit_test(cursor).is_some())?;
    if !shell.accepts_input(top_screen.id) {
        return None;
    }
    if top_screen.hash == LEGACY_F5_FRAME_HASH {
        if active_tab != 0 {
            return None;
        }
        let viewport = shell.viewport();
        let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
        return legacy_f5_learn_boxes(top_screen, viewport_rect, session, learn_mode)
            .into_iter()
            .find(|lbox| lbox.scissor.contains(cursor))
            .map(|lbox| (top_screen.id, lbox.skill_id));
    }
    if top_screen.hash != F5_SKILLS_HASH {
        return None;
    }
    let root = top_screen.tree.widget(top_screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    visible_rows(
        root.absolute,
        shell.viewport(),
        session,
        scroll_offset,
        learn_mode,
    )
    .into_iter()
    .find(|row| {
        row.learn_rect
            .is_some_and(|r| r.intersect(&row.scissor).contains(cursor))
    })
    .map(|row| (top_screen.id, row.skill_id))
}

pub(crate) fn hit_f5_info(
    shell: &DawnUiShell,
    session: &GameSession,
    cursor: PointI,
    scroll_offset: usize,
    active_tab: u8,
) -> Option<(ScreenId, u16)> {
    let top_screen = shell
        .screens()
        .iter()
        .rev()
        .find(|screen| screen.tree.hit_test(cursor).is_some())?;
    if top_screen.hash == LEGACY_F5_FRAME_HASH && shell.accepts_input(top_screen.id) {
        if active_tab != 0 {
            return None;
        }
        let viewport = shell.viewport();
        let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
        return legacy_f5_skill_boxes(top_screen, viewport_rect)
            .into_iter()
            .find(|sbox| {
                sbox.scissor.contains(cursor)
                    && session
                        .sim
                        .world
                        .local_skills
                        .base_level(sbox.skill_id)
                        .is_none()
                    && session
                        .sim
                        .world
                        .skills
                        .learning_details(sbox.skill_id)
                        .is_some()
            })
            .map(|sbox| (top_screen.id, sbox.skill_id));
    }

    let (screen_id, row) = hit_f5_row(shell, session, cursor, scroll_offset, false)?;
    row.info_rect
        .is_some_and(|r| r.intersect(&row.scissor).contains(cursor))
        .then_some((screen_id, row.skill_id))
}

pub(crate) fn draw_f5_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    session: &GameSession,
    skill_ui: &SkillUiState,
    metrics: &dyn TextMetrics,
) {
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }

    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    if screen.hash == LEGACY_F5_FRAME_HASH {
        if skill_ui.active_tab == 1 {
            draw_legacy_f5_live_skill_tab(
                screen,
                part,
                viewport_rect,
                session,
                skill_ui.live_skill_page,
            );
            return;
        }
        if skill_ui.active_tab == 2 || skill_ui.active_tab == 3 {
            draw_legacy_f5_book_tab(screen, part, viewport_rect, session, skill_ui, metrics);
            return;
        }
        if skill_ui.active_tab != 0 {
            return;
        }
        let (label_w, label_h, label_font, label_color) = legacy_f5_use_level_label_spec(screen);
        for sbox in legacy_f5_skill_boxes(screen, viewport_rect) {
            let learned_level = session.sim.world.local_skills.base_level(sbox.skill_id);
            let icon_key = session
                .sim
                .world
                .skills
                .icon_path_bytes(sbox.skill_id)
                .filter(|path| !path.is_empty())
                .map(|path| SpriteKey::from_path_bytes(path, 0))
                .unwrap_or(SpriteKey::SOLID);
            if icon_key == SpriteKey::SOLID {
                append_solid_box(
                    part,
                    sbox.widget,
                    sbox.rect,
                    [36, 42, 56, 200],
                    [92, 102, 120, 255],
                    sbox.scissor,
                );
            } else {
                let tint = if learned_level.is_some() {
                    [255, 255, 255, 255]
                } else {
                    [110, 110, 120, 210]
                };
                part.items.push(DrawItem::Quad(UiQuad {
                    widget: sbox.widget,
                    key: icon_key,
                    dst: sbox.rect,
                    tint,
                    scissor: sbox.scissor,
                    stretch: true,
                    src: None,
                }));
                part.stats.quads += 1;
            }
            push_skill_cooldown_sweep(
                part,
                sbox.widget,
                sbox.rect,
                sbox.scissor,
                session,
                sbox.skill_id,
            );
            if let Some(level) = learned_level.filter(|&lvl| lvl > 0) {
                let label_rect = RectI::new(
                    sbox.rect.x - label_w / 2 + 6,
                    sbox.rect.y + sbox.rect.height - label_h - 4,
                    label_w,
                    label_h,
                );
                let label_scissor = label_rect.intersect(&sbox.clip).intersect(&viewport_rect);
                if !label_scissor.is_empty() {
                    part.items.push(DrawItem::Text(UiTextCmd {
                        widget: sbox.widget,
                        text: Arc::from(level.to_string()),
                        font: label_font,
                        color: label_color,
                        border: Some([0, 0, 0]),
                        rect: label_rect,
                        h_align: 1,
                        v_align: 1,
                        multiline: false,
                        row_space: 0,
                        scissor: label_scissor,
                    }));
                    part.stats.texts += 1;
                }
            }
        }
        for lbox in legacy_f5_learn_boxes(screen, viewport_rect, session, skill_ui.learn_mode) {
            if let Some(key) = lbox.sprite {
                part.items.push(DrawItem::Quad(UiQuad {
                    widget: lbox.widget,
                    key,
                    dst: lbox.rect,
                    tint: [255, 255, 255, 255],
                    scissor: lbox.scissor,
                    stretch: true,
                    src: None,
                }));
                part.stats.quads += 1;
            } else {
                let (fill, border) = if lbox.level > 0 {
                    ([48, 86, 62, 235], [120, 196, 145, 255])
                } else {
                    ([44, 54, 74, 235], [120, 140, 175, 255])
                };
                append_solid_box(part, lbox.widget, lbox.rect, fill, border, lbox.scissor);
                part.items.push(DrawItem::Text(UiTextCmd {
                    widget: lbox.widget,
                    text: Arc::from("+"),
                    font: 11,
                    color: [240, 244, 250],
                    border: Some([0, 0, 0]),
                    rect: lbox.rect,
                    h_align: 1,
                    v_align: 1,
                    multiline: false,
                    row_space: 0,
                    scissor: lbox.scissor,
                }));
                part.stats.texts += 1;
            }
        }
        return;
    }

    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if !panel_clip.is_empty() {
        let mut bg = DrawList::default();
        append_solid_box(
            &mut bg,
            screen.root,
            root.absolute,
            [20, 24, 34, 224],
            [120, 130, 150, 255],
            panel_clip,
        );
        // DawnUiShell emits widget text before calling screen overlays, so prepend the background.
        part.items.splice(0..0, bg.items);
        part.stats.quads += bg.stats.quads;
    }

    for row in visible_rows(
        root.absolute,
        viewport,
        session,
        skill_ui.scroll_offset,
        skill_ui.learn_mode,
    ) {
        append_solid_box(
            part,
            screen.root,
            row.rect,
            [30, 36, 48, 220],
            [82, 92, 112, 255],
            row.scissor,
        );
        part.items.push(DrawItem::Text(UiTextCmd {
            widget: screen.root,
            text: Arc::from(row.label.as_str()),
            font: 12,
            color: [240, 240, 240],
            border: None,
            rect: row.label_rect,
            h_align: 0,
            v_align: 1,
            multiline: false,
            row_space: 0,
            scissor: row.label_rect.intersect(&row.scissor),
        }));
        part.stats.texts += 1;

        if let Some(learn_rect) = row.learn_rect {
            let learn_scissor = learn_rect.intersect(&row.scissor);
            if !learn_scissor.is_empty() {
                let (fill, border) = if row.learned_level > 0 {
                    ([48, 86, 62, 235], [120, 196, 145, 255])
                } else {
                    ([44, 54, 74, 235], [120, 140, 175, 255])
                };
                append_solid_box(part, screen.root, learn_rect, fill, border, learn_scissor);
                part.items.push(DrawItem::Text(UiTextCmd {
                    widget: screen.root,
                    text: Arc::from("+"),
                    font: 12,
                    color: [240, 244, 250],
                    border: None,
                    rect: learn_rect,
                    h_align: 1,
                    v_align: 1,
                    multiline: false,
                    row_space: 0,
                    scissor: learn_scissor,
                }));
                part.stats.texts += 1;
            }
        }

        if let Some(info_rect) = row.info_rect {
            let info_scissor = info_rect.intersect(&row.scissor);
            if !info_scissor.is_empty() {
                append_solid_box(
                    part,
                    screen.root,
                    info_rect,
                    [44, 54, 74, 235],
                    [120, 140, 175, 255],
                    info_scissor,
                );
                part.items.push(DrawItem::Text(UiTextCmd {
                    widget: screen.root,
                    text: Arc::from("Info"),
                    font: 12,
                    color: [240, 244, 250],
                    border: None,
                    rect: info_rect,
                    h_align: 1,
                    v_align: 1,
                    multiline: false,
                    row_space: 0,
                    scissor: info_scissor,
                }));
                part.stats.texts += 1;
            }
        }
    }
}

#[derive(Clone, Copy)]
struct TabDrawCtx<'a> {
    screen: &'a OpenScreen,
    viewport_rect: RectI,
    page_rect_and_clip: Option<(RectI, RectI)>,
}

fn emit_tab_widget_text(
    ctx: TabDrawCtx<'_>,
    part: &mut DrawList,
    widget_name: &str,
    text: String,
    h_align: u8,
    compute_rect: &dyn Fn(RectI) -> RectI,
) {
    let Some(wid) = ctx.screen.tree.find(widget_name) else {
        return;
    };
    if !is_widget_tree_visible(&ctx.screen.tree, wid) {
        return;
    }
    let Some(w) = ctx.screen.tree.widget(wid) else {
        return;
    };
    let rect = compute_rect(w.absolute);
    let bounds = ctx
        .page_rect_and_clip
        .map(|(_, clip)| clip)
        .unwrap_or_else(|| w.clip.intersect(&ctx.viewport_rect));
    let scissor = rect.intersect(&bounds);
    if scissor.is_empty() {
        return;
    }
    let font = w
        .props
        .get_i32("Font")
        .and_then(|v| u16::try_from(v).ok())
        .filter(|&f| f > 0)
        .unwrap_or(12);
    let color = w.props.get_color("Color").unwrap_or([240, 240, 240]);
    part.items.push(DrawItem::Text(UiTextCmd {
        widget: wid,
        text: Arc::from(text),
        font,
        color,
        border: Some([0, 0, 0]),
        rect,
        h_align,
        v_align: 1,
        multiline: false,
        row_space: 0,
        scissor,
    }));
    part.stats.texts += 1;
}

fn draw_tab_progress_bar(ctx: TabDrawCtx<'_>, part: &mut DrawList, widget_name: &str, ratio: f32) {
    let Some(wid) = ctx.screen.tree.find(widget_name) else {
        return;
    };
    if !is_widget_tree_visible(&ctx.screen.tree, wid) {
        return;
    }
    let Some(w) = ctx.screen.tree.widget(wid) else {
        return;
    };
    if w.absolute.is_empty() {
        return;
    }
    let bounds = ctx
        .page_rect_and_clip
        .map(|(_, clip)| clip)
        .unwrap_or_else(|| w.clip.intersect(&ctx.viewport_rect));
    let scissor = w.absolute.intersect(&bounds);
    if scissor.is_empty() {
        return;
    }
    append_solid_box(
        part,
        wid,
        w.absolute,
        [24, 28, 38, 220],
        [84, 96, 118, 255],
        scissor,
    );
    let clamped = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let fill_w = ((w.absolute.width as f32) * clamped).round() as i32;
    let fill_w = fill_w.clamp(0, w.absolute.width);
    if fill_w > 0 {
        let fill_rect = RectI::new(w.absolute.x, w.absolute.y, fill_w, w.absolute.height);
        let fill_scissor = fill_rect.intersect(&scissor);
        if !fill_scissor.is_empty() {
            part.items.push(DrawItem::Quad(UiQuad {
                widget: wid,
                key: SpriteKey::SOLID,
                dst: fill_rect,
                tint: [86, 178, 108, 235],
                scissor: fill_scissor,
                stretch: true,
                src: None,
            }));
            part.stats.quads += 1;
        }
    }
}

fn tab_page_rect_and_clip(
    screen: &OpenScreen,
    viewport_rect: RectI,
    tab: u8,
) -> Option<(RectI, RectI)> {
    let page_name = format!("TabPage_{tab}");
    screen
        .tree
        .find(&page_name)
        .filter(|&id| is_widget_tree_visible(&screen.tree, id))
        .and_then(|id| screen.tree.widget(id))
        .map(|w| {
            (
                w.absolute,
                w.absolute.intersect(&w.clip).intersect(&viewport_rect),
            )
        })
}

fn draw_legacy_f5_live_skill_tab(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport_rect: RectI,
    session: &GameSession,
    live_skill_page: usize,
) {
    const PAGE_SIZE: usize = 4;
    let ctx = TabDrawCtx {
        screen,
        viewport_rect,
        page_rect_and_clip: tab_page_rect_and_clip(screen, viewport_rect, 1),
    };
    let entries = session.life_skills();
    let total_pages = entries.len().div_ceil(PAGE_SIZE).max(1);
    let page = live_skill_page.min(total_pages.saturating_sub(1));
    let start = page * PAGE_SIZE;

    for slot_idx in 0..PAGE_SIZE {
        let Some(entry) = entries.get(start + slot_idx) else {
            continue;
        };
        let slot_num = slot_idx + 1;
        emit_tab_widget_text(
            ctx,
            part,
            &format!("TabPage_1_txtName{slot_num}"),
            format!("Kỹ năng #{}-{}", entry.skill_type, entry.skill_id),
            0,
            &|abs| RectI::new(abs.x, abs.y, abs.width.max(96), abs.height.max(14)),
        );
        emit_tab_widget_text(
            ctx,
            part,
            &format!("TabPage_1_txtLevel{slot_num}"),
            format!("{}/{}", entry.level, entry.max_level),
            1,
            &|abs| RectI::new(abs.x, abs.y, abs.width.max(40), abs.height.max(14)),
        );
        emit_tab_widget_text(
            ctx,
            part,
            &format!("TabPage_1_txtExp{slot_num}"),
            entry.exp.to_string(),
            1,
            &|abs| RectI::new(abs.x, abs.y, abs.width.max(48), abs.height.max(14)),
        );
        let ratio = if entry.exp > 0 {
            (entry.exp as f32 / 100.0).clamp(0.05, 1.0)
        } else if entry.max_level > 0 {
            (f32::from(entry.level) / f32::from(entry.max_level)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        draw_tab_progress_bar(
            ctx,
            part,
            &format!("TabPage_1_ExpProgress{slot_num}"),
            ratio,
        );
    }
}

fn book_equip_slot_for_tab(tab: u8) -> Option<u8> {
    match tab {
        2 => Some(11),
        3 => Some(9),
        _ => None,
    }
}

fn is_sub_book_article_mode(tab: u8, view: Option<&jx2_app::EquippedBookView>) -> bool {
    tab == 3
        && view
            .and_then(|v| v.sub_book_article.as_deref())
            .is_some_and(|s| !s.is_empty())
}

fn list_article_style(screen: &OpenScreen, tab: u8) -> (u16, [u8; 3], i32) {
    let list_w = screen
        .tree
        .find(&format!("TabPage_{tab}_ListArticle_List"))
        .and_then(|id| screen.tree.widget(id));
    let outer_w = screen
        .tree
        .find(&format!("TabPage_{tab}_ListArticle"))
        .and_then(|id| screen.tree.widget(id));
    let font = list_w
        .or(outer_w)
        .and_then(|w| w.props.get_i32("Font"))
        .and_then(|v| u16::try_from(v).ok())
        .filter(|&f| f > 0)
        .unwrap_or(12);
    let color = list_w
        .and_then(|w| {
            w.props
                .get_color("MsgColor")
                .or_else(|| w.props.get_color("Color"))
        })
        .or_else(|| {
            outer_w.and_then(|w| {
                w.props
                    .get_color("MsgColor")
                    .or_else(|| w.props.get_color("Color"))
            })
        })
        .unwrap_or([130, 202, 156]);
    let row_space = list_w
        .or(outer_w)
        .and_then(|w| {
            w.props
                .get_i32("RowSpace")
                .or_else(|| w.props.get_i32("RowSpacing"))
        })
        .unwrap_or(0)
        .max(0);
    (font, color, row_space)
}

fn wrap_sub_book_article_lines(
    article: &str,
    font: u16,
    max_width: i32,
    metrics: &dyn TextMetrics,
) -> Vec<String> {
    let trimmed = article.strip_suffix('$').unwrap_or(article);
    let measurer = MetricsTextMeasurer { metrics, font };
    let options = LayoutOptions {
        max_width: Some(max_width.max(1) as f32),
        word_wrap: true,
        wrap_mode: WrapMode::Pixels,
        ..LayoutOptions::default()
    };
    let mut lines = Vec::new();
    for segment in trimmed.split('$') {
        if segment.is_empty() {
            lines.push(String::new());
            continue;
        }
        let rich = RichText::parse(segment, &TextContext::default());
        let laid_out = layout(&rich, &measurer, &options);
        if laid_out.lines.is_empty() {
            lines.push(String::new());
            continue;
        }
        for line in laid_out.lines {
            let text: String = line
                .glyphs
                .iter()
                .filter_map(|g| char::from_u32(g.code))
                .collect();
            lines.push(text);
        }
    }
    lines
}

fn book_tab_max_scroll(
    screen: &OpenScreen,
    session: &GameSession,
    tab: u8,
    metrics: &dyn TextMetrics,
) -> usize {
    let Some(slot_idx) = book_equip_slot_for_tab(tab) else {
        return 0;
    };
    let Some(view) = session.equipped_book_view(slot_idx) else {
        return 0;
    };
    if is_sub_book_article_mode(tab, Some(&view)) {
        let Some(article) = view.sub_book_article.as_deref() else {
            return 0;
        };
        let list_rect = screen
            .tree
            .find("TabPage_3_ListArticle")
            .and_then(|id| screen.tree.widget(id))
            .map(|w| w.absolute)
            .unwrap_or_else(|| RectI::new(0, 0, 196, 123));
        let (font, _, row_space) = list_article_style(screen, 3);
        let line_height = (i32::from(font) + row_space).max(1);
        let visible_lines = (list_rect.height / line_height).max(1) as usize;
        let lines = wrap_sub_book_article_lines(article, font, list_rect.width, metrics);
        return lines.len().saturating_sub(visible_lines);
    }
    view.appendices.len().saturating_sub(3)
}

fn collect_book_tab_scroll_updates(
    screen: &mut OpenScreen,
    session: &GameSession,
    skill_ui: &mut SkillUiState,
    metrics: Option<&dyn TextMetrics>,
) -> Vec<(WidgetId, i32, i32)> {
    let mut updates = Vec::new();
    for tab in [2u8, 3u8] {
        let Some(slot_idx) = book_equip_slot_for_tab(tab) else {
            continue;
        };
        let view = session.equipped_book_view(slot_idx);
        let article_mode = is_sub_book_article_mode(tab, view.as_ref());
        if tab == 3 {
            for i in 0..3 {
                for prefix in ["ImgKeyBack_", "ImgKey_", "TxtDescrib_"] {
                    if let Some(id) = screen.tree.find(&format!("TabPage_3_{prefix}{i}")) {
                        if let Some(w) = screen.tree.widget_mut(id) {
                            w.flags.set(WidgetFlags::HIDDEN, article_mode);
                        }
                    }
                }
            }
            if let Some(id) = screen.tree.find("TabPage_3_ListArticle") {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.flags.set(WidgetFlags::HIDDEN, !article_mode);
                }
            }
        }
        let max_scroll = if article_mode {
            metrics.map(|m| book_tab_max_scroll(screen, session, tab, m))
        } else {
            Some(
                view.as_ref()
                    .map_or(0, |v| v.appendices.len().saturating_sub(3)),
            )
        };
        if let Some(max_scroll) = max_scroll {
            let tab_slot = usize::from(tab - 2);
            let clamped = skill_ui.book_scroll_offset[tab_slot].min(max_scroll);
            skill_ui.book_scroll_offset[tab_slot] = clamped;
            if let Some(scroll_id) = screen.tree.find(&format!("TabPage_{tab}_Scroll")) {
                let target_max = max_scroll as i32;
                let target_pos = clamped as i32;
                let needs_sync = match (
                    jx2_ui::widgets::scroll::scroll_bar_spec(&screen.tree, scroll_id),
                    screen.scrolls().model(scroll_id),
                    jx2_ui::widgets::scroll::thumb_button(&screen.tree, scroll_id)
                        .and_then(|btn| screen.tree.widget(btn)),
                ) {
                    (Some(spec), Some(model), Some(btn)) => {
                        let expect_hidden = !(target_max > 0 || !spec.auto_hide_slide_button);
                        spec.min != 0
                            || spec.max != target_max
                            || spec.page != 0
                            || model.min != 0
                            || model.max != target_max
                            || model.page != 0
                            || model.pos != target_pos
                            || btn.flags.contains(WidgetFlags::HIDDEN) != expect_hidden
                            || screen.scrolls().thumb_hit(scroll_id).is_none()
                    }
                    _ => true,
                };
                if needs_sync {
                    updates.push((scroll_id, target_max, target_pos));
                }
            }
        }
    }
    updates
}

pub(crate) fn sync_legacy_f5_book_widgets(
    shell: &mut DawnUiShell,
    session: &GameSession,
    skill_ui: &mut SkillUiState,
    metrics: Option<&dyn TextMetrics>,
) {
    let Some((screen_id, updates)) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
        .map(|screen| {
            let id = screen.id;
            let updates = collect_book_tab_scroll_updates(screen, session, skill_ui, metrics);
            (id, updates)
        })
    else {
        return;
    };
    for (scroll_id, max_scroll, pos) in updates {
        shell.set_scroll_range(screen_id, scroll_id, 0, max_scroll, 0, pos);
    }
}

pub(crate) fn sync_book_scroll_from_scrollbar(
    shell: &mut DawnUiShell,
    session: &GameSession,
    skill_ui: &mut SkillUiState,
    metrics: &dyn TextMetrics,
) -> bool {
    let tab = skill_ui.active_tab;
    if tab != 2 && tab != 3 {
        return false;
    }
    let Some(screen) = shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
    else {
        return false;
    };
    let Some(scroll_id) = screen.tree.find(&format!("TabPage_{tab}_Scroll")) else {
        return false;
    };
    let Some(model) = screen.scrolls().model(scroll_id) else {
        return false;
    };
    let max_scroll = book_tab_max_scroll(screen, session, tab, metrics);
    let pos = model.pos.clamp(0, max_scroll as i32) as usize;
    let slot = &mut skill_ui.book_scroll_offset[usize::from(tab - 2)];
    let changed = *slot != pos || model.pos != pos as i32;
    *slot = pos;
    if changed {
        sync_legacy_f5_book_widgets(shell, session, skill_ui, Some(metrics));
    }
    changed
}

pub(crate) fn step_book_scroll(
    shell: &mut DawnUiShell,
    session: &GameSession,
    skill_ui: &mut SkillUiState,
    tab: u8,
    down: bool,
    metrics: &dyn TextMetrics,
) {
    if tab != 2 && tab != 3 {
        return;
    }
    let max_scroll = shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
        .map(|s| book_tab_max_scroll(s, session, tab, metrics))
        .unwrap_or(0);
    let slot = &mut skill_ui.book_scroll_offset[usize::from(tab - 2)];
    let cur = (*slot).min(max_scroll);
    *slot = if down {
        cur.saturating_add(1).min(max_scroll)
    } else {
        cur.saturating_sub(1)
    };
    sync_legacy_f5_book_widgets(shell, session, skill_ui, Some(metrics));
}

fn strip_widgets_from_draw_list(part: &mut DrawList, blocked: &[WidgetId]) {
    if blocked.is_empty() {
        return;
    }
    let mut removed_quads = 0usize;
    let mut removed_texts = 0usize;
    part.items.retain(|item| {
        let widget = match item {
            DrawItem::Quad(q) => Some((q.widget, true)),
            DrawItem::Text(t) => Some((t.widget, false)),
            DrawItem::CooldownSweep(s) => Some((s.widget, false)),
            DrawItem::ExternalQuad { .. } => None,
        };
        if let Some((wid, is_quad)) = widget {
            if blocked.contains(&wid) {
                if is_quad {
                    removed_quads += 1;
                } else if matches!(item, DrawItem::Text(_)) {
                    removed_texts += 1;
                }
                return false;
            }
        }
        true
    });
    part.stats.quads = part.stats.quads.saturating_sub(removed_quads);
    part.stats.texts = part.stats.texts.saturating_sub(removed_texts);
}

fn draw_sprite_or_solid_box(
    part: &mut DrawList,
    widget: WidgetId,
    dst: RectI,
    scissor: RectI,
    sprite_path: Option<&[u8]>,
    tint: [u8; 4],
) {
    let icon_key = sprite_path
        .filter(|p| !p.is_empty())
        .map(|p| SpriteKey::from_path_bytes(p, 0))
        .unwrap_or(SpriteKey::SOLID);
    if icon_key == SpriteKey::SOLID {
        append_solid_box(
            part,
            widget,
            dst,
            [36, 42, 56, 200],
            [92, 102, 120, 255],
            scissor,
        );
    } else {
        part.items.push(DrawItem::Quad(UiQuad {
            widget,
            key: icon_key,
            dst,
            tint,
            scissor,
            stretch: true,
            src: None,
        }));
        part.stats.quads += 1;
    }
}

fn draw_legacy_f5_book_tab(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport_rect: RectI,
    session: &GameSession,
    skill_ui: &SkillUiState,
    metrics: &dyn TextMetrics,
) {
    let active_tab = skill_ui.active_tab;
    let Some(slot_idx) = book_equip_slot_for_tab(active_tab) else {
        return;
    };
    let view = session.equipped_book_view(slot_idx);
    let page_rect_and_clip = tab_page_rect_and_clip(screen, viewport_rect, active_tab);
    let bounds = page_rect_and_clip
        .map(|(_, clip)| clip)
        .unwrap_or(viewport_rect);
    let ctx = TabDrawCtx {
        screen,
        viewport_rect,
        page_rect_and_clip,
    };

    if let Some(ref view) = view {
        let obj_name = format!("TabPage_{active_tab}_ObjSecret");
        if let Some(obj_id) = screen.tree.find(&obj_name) {
            if is_widget_tree_visible(&screen.tree, obj_id) {
                if let Some(w) = screen.tree.widget(obj_id) {
                    let scissor = w.absolute.intersect(&w.clip).intersect(&bounds);
                    if !scissor.is_empty() {
                        draw_sprite_or_solid_box(
                            part,
                            obj_id,
                            w.absolute,
                            scissor,
                            view.icon.as_deref(),
                            [255, 255, 255, 255],
                        );
                    }
                }
            }
        }
    }

    let title_text = view
        .as_ref()
        .map_or_else(|| "Chưa trang bị mật tịch".to_string(), |v| v.name.clone());
    let txt_name = format!("TabPage_{active_tab}_TxtSecretName");
    emit_tab_widget_text(ctx, part, &txt_name, title_text, 1, &|abs| {
        if let Some((page_abs, _)) = page_rect_and_clip {
            let inset_w = (page_abs.width - 8).max(abs.width);
            RectI::new(page_abs.x + 4, abs.y, inset_w, abs.height.max(14))
        } else {
            abs
        }
    });

    let article_mode = is_sub_book_article_mode(active_tab, view.as_ref());
    if article_mode {
        let mut hidden_ids = Vec::with_capacity(9);
        for i in 0..3 {
            for prefix in ["ImgKeyBack_", "ImgKey_", "TxtDescrib_"] {
                if let Some(id) = screen.tree.find(&format!("TabPage_3_{prefix}{i}")) {
                    hidden_ids.push(id);
                }
            }
        }
        strip_widgets_from_draw_list(part, &hidden_ids);

        if let (Some(article), Some(list_id)) = (
            view.as_ref().and_then(|v| v.sub_book_article.as_deref()),
            screen.tree.find("TabPage_3_ListArticle"),
        ) {
            if let Some(w) = screen.tree.widget(list_id) {
                let list_clip = w.absolute.intersect(&w.clip).intersect(&bounds);
                if !list_clip.is_empty() && !w.flags.contains(WidgetFlags::DUMMY) {
                    let (font, color, row_space) = list_article_style(screen, 3);
                    let lines =
                        wrap_sub_book_article_lines(article, font, w.absolute.width, metrics);
                    let line_height = (i32::from(font) + row_space).max(1);
                    let visible_lines = (w.absolute.height / line_height).max(1) as usize;
                    let max_scroll = lines.len().saturating_sub(visible_lines);
                    let scroll = skill_ui.book_scroll_offset[1].min(max_scroll);
                    for (row_idx, line) in lines.iter().skip(scroll).take(visible_lines).enumerate()
                    {
                        let row_rect = RectI::new(
                            w.absolute.x,
                            w.absolute.y + (row_idx as i32) * line_height,
                            w.absolute.width,
                            line_height,
                        );
                        let row_scissor = row_rect.intersect(&list_clip);
                        if row_scissor.is_empty() {
                            continue;
                        }
                        part.items.push(DrawItem::Text(UiTextCmd {
                            widget: list_id,
                            text: Arc::from(line.as_str()),
                            font,
                            color,
                            border: Some([0, 0, 0]),
                            rect: row_rect,
                            h_align: 0,
                            v_align: 0,
                            multiline: false,
                            row_space: 0,
                            scissor: row_scissor,
                        }));
                        part.stats.texts += 1;
                    }
                }
            }
        }
    } else {
        if let Some(list_id) = screen
            .tree
            .find(&format!("TabPage_{active_tab}_ListArticle"))
        {
            strip_widgets_from_draw_list(part, &[list_id]);
        }
        // Ensure ImgKeyBack_0..2 frames render even if draw_list runs before tick() updates HIDDEN.
        for i in 0..3 {
            let back_name = format!("TabPage_{active_tab}_ImgKeyBack_{i}");
            if let Some(back_id) = screen.tree.find(&back_name) {
                let already_drawn = part
                    .items
                    .iter()
                    .any(|item| matches!(item, DrawItem::Quad(q) if q.widget == back_id));
                if !already_drawn {
                    if let Some(w) = screen.tree.widget(back_id) {
                        if let Some(path) = w.props.get_bytes("Image").filter(|p| !p.is_empty()) {
                            let scissor = w.absolute.intersect(&w.clip).intersect(&bounds);
                            if !scissor.is_empty() {
                                part.items.push(DrawItem::Quad(UiQuad {
                                    widget: back_id,
                                    key: SpriteKey::from_path_bytes(path, 0),
                                    dst: w.absolute,
                                    tint: [255, 255, 255, 255],
                                    scissor,
                                    stretch: w.props.get_bool("Strentch").unwrap_or(false),
                                    src: None,
                                }));
                                part.stats.quads += 1;
                            }
                        }
                    }
                }
            }
        }
        if let Some(ref view) = view {
            let tab_slot = usize::from(active_tab - 2);
            let max_scroll = view.appendices.len().saturating_sub(3);
            let scroll = skill_ui.book_scroll_offset[tab_slot].min(max_scroll);
            for i in 0..3usize {
                let Some(appendix) = view.appendices.get(scroll + i) else {
                    continue;
                };
                if let Some(img_id) = screen
                    .tree
                    .find(&format!("TabPage_{active_tab}_ImgKey_{i}"))
                {
                    if let Some(w) = screen.tree.widget(img_id) {
                        let scissor = w.absolute.intersect(&w.clip).intersect(&bounds);
                        if !scissor.is_empty() {
                            draw_sprite_or_solid_box(
                                part,
                                img_id,
                                w.absolute,
                                scissor,
                                appendix.icon_path.as_deref(),
                                [255, 255, 255, 255],
                            );
                        }
                    }
                }
                if let Some(txt_id) = screen
                    .tree
                    .find(&format!("TabPage_{active_tab}_TxtDescrib_{i}"))
                {
                    if let Some(w) = screen.tree.widget(txt_id) {
                        let scissor = w.absolute.intersect(&w.clip).intersect(&bounds);
                        if !scissor.is_empty() && !appendix.description.trim().is_empty() {
                            let font = w
                                .props
                                .get_i32("Font")
                                .and_then(|v| u16::try_from(v).ok())
                                .filter(|&f| f > 0)
                                .unwrap_or(12);
                            let color = w.props.get_color("Color").unwrap_or([255, 255, 255]);
                            let row_space = w.props.get_i32("RowSpace").unwrap_or(0).max(0);
                            part.items.push(DrawItem::Text(UiTextCmd {
                                widget: txt_id,
                                text: Arc::from(appendix.description.as_str()),
                                font,
                                color,
                                border: Some([0, 0, 0]),
                                rect: w.absolute,
                                h_align: 0,
                                v_align: 0,
                                multiline: true,
                                row_space,
                                scissor,
                            }));
                            part.stats.texts += 1;
                        }
                    }
                }
            }
        }
    }

    if let Some(ref view) = view {
        if view.book_skill_id > 0 {
            if let Some(obj_skill_id) = screen.tree.find(&format!("TabPage_{active_tab}_ObjSkill"))
            {
                if is_widget_tree_visible(&screen.tree, obj_skill_id) {
                    if let Some(w) = screen.tree.widget(obj_skill_id) {
                        let scissor = w.absolute.intersect(&w.clip).intersect(&bounds);
                        if !scissor.is_empty() {
                            let icon_bytes =
                                session.sim.world.skills.icon_path_bytes(view.book_skill_id);
                            let tint = if view.book_skill_level > 0 {
                                [255, 255, 255, 255]
                            } else {
                                [110, 110, 120, 210]
                            };
                            draw_sprite_or_solid_box(
                                part,
                                obj_skill_id,
                                w.absolute,
                                scissor,
                                icon_bytes,
                                tint,
                            );
                            push_skill_cooldown_sweep(
                                part,
                                obj_skill_id,
                                w.absolute,
                                scissor,
                                session,
                                view.book_skill_id,
                            );
                            if view.book_skill_level > 0 {
                                let (_, label_h, label_font, label_color) =
                                    legacy_f5_use_level_label_spec(screen);
                                let label_rect = RectI::new(
                                    w.absolute.x,
                                    w.absolute.y + w.absolute.height - label_h,
                                    (w.absolute.width - 2).max(1),
                                    label_h,
                                );
                                let label_scissor = label_rect.intersect(&scissor);
                                if !label_scissor.is_empty() {
                                    part.items.push(DrawItem::Text(UiTextCmd {
                                        widget: obj_skill_id,
                                        text: Arc::from(view.book_skill_level.to_string()),
                                        font: label_font,
                                        color: label_color,
                                        border: Some([0, 0, 0]),
                                        rect: label_rect,
                                        h_align: 2,
                                        v_align: 2,
                                        multiline: false,
                                        row_space: 0,
                                        scissor: label_scissor,
                                    }));
                                    part.stats.texts += 1;
                                }
                            }
                        }
                    }
                }
            }
        }

        let txt_progress = format!("TabPage_{active_tab}_TxtProgress");
        let next = view.next_level_practice;
        emit_tab_widget_text(
            ctx,
            part,
            &txt_progress,
            format!("Mức luyện: {}/{next}", view.practice),
            0,
            &|abs| {
                let max_w = page_rect_and_clip
                    .map(|(page_abs, _)| (page_abs.right() - abs.x - 4).max(1))
                    .unwrap_or(168);
                let width = if abs.width > 0 {
                    abs.width
                } else {
                    max_w.min(168)
                };
                RectI::new(abs.x, abs.y, width, abs.height.max(14))
            },
        );

        let txt_practice = format!("TabPage_{active_tab}_TxtPractice");
        emit_tab_widget_text(
            ctx,
            part,
            &txt_practice,
            format!("Tu luyện: {}", view.practice),
            0,
            &|abs| {
                let max_w = page_rect_and_clip
                    .map(|(page_abs, _)| (page_abs.right() - abs.x - 4).max(1))
                    .unwrap_or(95);
                let width = if abs.width > 0 {
                    abs.width
                } else {
                    max_w.min(95)
                };
                RectI::new(abs.x, abs.y, width, abs.height.max(14))
            },
        );

        let ratio = if next > 0 {
            (view.practice as f32 / next as f32).clamp(0.0, 1.0)
        } else if view.level >= 100 {
            (f32::from(view.level.min(100)) / 100.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        draw_tab_progress_bar(ctx, part, &format!("TabPage_{active_tab}_Progress"), ratio);
    }
}

pub(crate) fn draw_f5_level_picker_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    session: &GameSession,
    picker: SkillLevelPickerState,
) {
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let icon_key = session
        .sim
        .world
        .skills
        .icon_path_bytes(picker.skill_id)
        .filter(|path| !path.is_empty())
        .map(|path| SpriteKey::from_path_bytes(path, 0))
        .unwrap_or(SpriteKey::SOLID);
    let max_slots = picker.max_level.min(20);
    for i in 0..max_slots {
        let box_name = format!("SkillBox_{i}");
        let Some(wid) = screen.tree.find(&box_name) else {
            continue;
        };
        if !is_widget_tree_visible(&screen.tree, wid) {
            continue;
        }
        let Some(w) = screen.tree.widget(wid) else {
            continue;
        };
        let scissor = w.absolute.intersect(&w.clip).intersect(&viewport_rect);
        if scissor.is_empty() {
            continue;
        }
        if icon_key == SpriteKey::SOLID {
            append_solid_box(
                part,
                wid,
                w.absolute,
                [36, 42, 56, 220],
                [110, 124, 148, 255],
                scissor,
            );
        } else {
            part.items.push(DrawItem::Quad(UiQuad {
                widget: wid,
                key: icon_key,
                dst: w.absolute,
                tint: [255, 255, 255, 255],
                scissor,
                stretch: true,
                src: None,
            }));
            part.stats.quads += 1;
        }
        push_skill_cooldown_sweep(part, wid, w.absolute, scissor, session, picker.skill_id);
        let label_rect = RectI::new(
            w.absolute.x,
            w.absolute.y + w.absolute.height - 15,
            (w.absolute.width - 2).max(1),
            14,
        );
        let label_scissor = label_rect.intersect(&w.clip).intersect(&viewport_rect);
        if !label_scissor.is_empty() {
            part.items.push(DrawItem::Text(UiTextCmd {
                widget: wid,
                text: Arc::from((i + 1).to_string()),
                font: 12,
                color: [166, 255, 202],
                border: Some([0, 0, 0]),
                rect: label_rect,
                h_align: 2,
                v_align: 2,
                multiline: false,
                row_space: 0,
                scissor: label_scissor,
            }));
            part.stats.texts += 1;
        }
    }
}

pub(crate) fn draw_pending_skill_drag_cursor(
    part: &mut DrawList,
    viewport: (i32, i32),
    session: &GameSession,
    pending: PendingSkillDrag,
    cursor: PointI,
) {
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let dst = RectI::new(cursor.x - 18, cursor.y - 18, 36, 36);
    let scissor = dst.intersect(&viewport_rect);
    if scissor.is_empty() {
        return;
    }
    let icon_key = session
        .sim
        .world
        .skills
        .icon_path_bytes(pending.skill_id)
        .filter(|path| !path.is_empty())
        .map(|path| SpriteKey::from_path_bytes(path, 0))
        .unwrap_or(SpriteKey::SOLID);
    if icon_key == SpriteKey::SOLID {
        append_solid_box(
            part,
            HUD_DRAW_TAG,
            dst,
            [42, 54, 74, 220],
            [166, 255, 202, 255],
            scissor,
        );
    } else {
        part.items.push(DrawItem::Quad(UiQuad {
            widget: HUD_DRAW_TAG,
            key: icon_key,
            dst,
            tint: [255, 255, 255, 220],
            scissor,
            stretch: true,
            src: None,
        }));
        part.stats.quads += 1;
    }
}

pub(crate) fn draw_f5_info_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    session: &GameSession,
    skill_id: u16,
) {
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }

    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if panel_clip.is_empty() {
        return;
    }

    let mut bg = DrawList::default();
    append_solid_box(
        &mut bg,
        screen.root,
        root.absolute,
        [20, 24, 36, 245],
        [136, 154, 184, 255],
        panel_clip,
    );
    part.items.splice(0..0, bg.items);
    part.stats.quads += bg.stats.quads;

    let title = session
        .sim
        .world
        .skills
        .display_name(skill_id)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("SKILL {skill_id}"));
    let title_rect = RectI::new(
        root.absolute.x + 16,
        root.absolute.y + 12,
        root.absolute.width - 32,
        20,
    );
    part.items.push(DrawItem::Text(UiTextCmd {
        widget: screen.root,
        text: Arc::from(title.as_str()),
        font: 12,
        color: [240, 244, 250],
        border: None,
        rect: title_rect,
        h_align: 0,
        v_align: 1,
        multiline: false,
        row_space: 0,
        scissor: panel_clip,
    }));
    part.stats.texts += 1;

    if let Some(body) = session.sim.world.skills.learning_details(skill_id) {
        let body_rect = RectI::new(
            root.absolute.x + 16,
            root.absolute.y + 40,
            root.absolute.width - 32,
            root.absolute.height - 56,
        );
        part.items.push(DrawItem::Text(UiTextCmd {
            widget: screen.root,
            text: Arc::from(body),
            font: 12,
            color: [240, 244, 250],
            border: None,
            rect: body_rect,
            h_align: 0,
            v_align: 0,
            multiline: true,
            row_space: 2,
            scissor: panel_clip,
        }));
        part.stats.texts += 1;
    }
}

pub(crate) fn draw_quickbar_hud(viewport: (i32, i32), session: &GameSession) -> DrawList {
    let mut list = DrawList::default();
    let rects = slot_rects(viewport.1);
    let clipped = clipped_slot_rects(viewport);

    for (rect, scissor) in rects.into_iter().zip(clipped) {
        if !scissor.is_empty() {
            append_solid_box(
                &mut list,
                HUD_DRAW_TAG,
                rect,
                [24, 28, 38, 210],
                [110, 120, 140, 255],
                scissor,
            );
        }
    }

    let views = session.quickbar_page_views(0);
    let model = QuickBarHudModel {
        slot_rects: rects,
        widget: HUD_DRAW_TAG,
    };
    for sweep in model.build_cooldown_sweeps(&views, &clipped) {
        list.items.push(DrawItem::CooldownSweep(sweep));
    }

    for view in &views {
        let Some(entry) = view.entry else {
            continue;
        };
        if entry.entry_type == 0 {
            continue;
        }
        let Some(&rect) = rects.get(usize::from(view.col)) else {
            continue;
        };
        let Some(&scissor) = clipped.get(usize::from(view.col)) else {
            continue;
        };
        if scissor.is_empty() {
            continue;
        }
        list.items.push(DrawItem::Text(UiTextCmd {
            widget: HUD_DRAW_TAG,
            text: Arc::from(entry.entry_id.to_string()),
            font: 12,
            color: [255, 255, 255],
            border: Some([0, 0, 0]),
            rect,
            h_align: 1,
            v_align: 1,
            multiline: false,
            row_space: 0,
            scissor,
        }));
        list.stats.texts += 1;
    }

    list
}

pub(crate) fn draw_legacy_quickbar_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    session: &GameSession,
    page: u8,
) {
    let Some(rects) = legacy_quickbar_slot_rects(screen, viewport) else {
        return;
    };
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let main_clip = screen
        .tree
        .widget(screen.root)
        .map(|w| w.absolute.intersect(&viewport_rect))
        .unwrap_or(viewport_rect);
    let special_spec = {
        let base_box = screen
            .tree
            .find("MainBox_0")
            .and_then(|id| screen.tree.widget(id));
        let sn = screen
            .tree
            .find("SpecialNum_0")
            .and_then(|id| screen.tree.widget(id));
        match (base_box, sn) {
            (Some(b), Some(s)) => {
                let w = if s.local.width > 0 { s.local.width } else { 13 };
                let h = s
                    .props
                    .get_i32("Height")
                    .or_else(|| s.props.get_i32("Heigh"))
                    .filter(|&h| h > 0)
                    .unwrap_or(12);
                let color = s.props.get_color("Color").unwrap_or([130, 202, 156]);
                let h_align = s.props.get_i32("HAlign").unwrap_or(2).clamp(0, 2) as u8;
                (
                    s.local.x - b.local.x,
                    s.local.y - b.local.y,
                    w,
                    h,
                    color,
                    h_align,
                )
            }
            _ => (5, 27, 13, 12, [130, 202, 156], 2),
        }
    };
    let clipped = rects.map(|rect| rect.intersect(&viewport_rect));
    let views = session.quickbar_page_views(page);

    let mut stack_counts = [None; 8];
    let mut skill_levels = [None; 8];
    for view in &views {
        let Some(entry) = view.entry else {
            continue;
        };
        if entry.entry_type == 0 {
            continue;
        }
        let col = usize::from(view.col);
        let Some(&rect) = rects.get(col) else {
            continue;
        };
        let Some(&scissor) = clipped.get(col) else {
            continue;
        };
        if scissor.is_empty() {
            continue;
        }
        let icon_key = if entry.entry_type == 4 {
            if entry.sub_param > 0 {
                skill_levels[col] = Some(entry.sub_param);
            }
            u16::try_from(entry.entry_id)
                .ok()
                .and_then(|skill_id| session.sim.world.skills.icon_path_bytes(skill_id))
                .filter(|path| !path.is_empty())
                .map(|path| SpriteKey::from_path_bytes(path, 0))
                .unwrap_or(SpriteKey::SOLID)
        } else if entry.entry_type == 5 {
            let placed = u32::try_from(entry.entry_id)
                .ok()
                .and_then(|id| session.inventory()?.item(id));
            if let Some(qty) = placed
                .and_then(|p| p.item.quantity())
                .map(NonZeroU16::get)
                .filter(|&q| q > 1)
            {
                stack_counts[col] = Some(qty);
            }
            placed
                .and_then(|p| session.item_catalog()?.get(p.item.key))
                .and_then(ItemTemplate::resource_path)
                .filter(|path| !path.is_empty())
                .map(|path| SpriteKey::from_path_bytes(path, 0))
                .unwrap_or(SpriteKey::SOLID)
        } else {
            SpriteKey::SOLID
        };
        if icon_key == SpriteKey::SOLID {
            append_solid_box(
                part,
                screen.root,
                rect,
                [48, 58, 76, 210],
                [120, 130, 150, 255],
                scissor,
            );
            part.items.push(DrawItem::Text(UiTextCmd {
                widget: screen.root,
                text: Arc::from(entry.entry_id.to_string()),
                font: 11,
                color: [255, 255, 255],
                border: Some([0, 0, 0]),
                rect,
                h_align: 1,
                v_align: 1,
                multiline: false,
                row_space: 0,
                scissor,
            }));
            part.stats.texts += 1;
        } else {
            part.items.push(DrawItem::Quad(UiQuad {
                widget: screen.root,
                key: icon_key,
                dst: rect,
                tint: [255, 255, 255, 255],
                scissor,
                stretch: true,
                src: None,
            }));
            part.stats.quads += 1;
        }
        if entry.entry_type == 4 {
            if let Ok(skill_id) = u16::try_from(entry.entry_id) {
                push_skill_cooldown_sweep(part, screen.root, rect, scissor, session, skill_id);
            }
        }
    }

    for (col, (&rect, &scissor)) in rects.iter().zip(clipped.iter()).enumerate() {
        if scissor.is_empty() {
            continue;
        }
        part.items.push(DrawItem::Text(UiTextCmd {
            widget: screen.root,
            text: Arc::from((col + 1).to_string()),
            font: 11,
            color: [170, 170, 170],
            border: Some([0, 0, 0]),
            rect: RectI::new(rect.x + 2, rect.y + 1, rect.width - 2, 12),
            h_align: 0,
            v_align: 0,
            multiline: false,
            row_space: 0,
            scissor,
        }));
        part.stats.texts += 1;
        if let Some(qty) = stack_counts[col] {
            part.items.push(DrawItem::Text(UiTextCmd {
                widget: screen.root,
                text: Arc::from(qty.to_string()),
                font: 11,
                color: [255, 255, 255],
                border: Some([0, 0, 0]),
                rect,
                h_align: 2,
                v_align: 2,
                multiline: false,
                row_space: 0,
                scissor,
            }));
            part.stats.texts += 1;
        }
        if let Some(chosen_level) = skill_levels[col] {
            let (dx, dy, w, h, color, h_align) = special_spec;
            let special_rect = RectI::new(rect.x + dx, rect.y + dy, w, h);
            let special_scissor = special_rect.intersect(&main_clip);
            if !special_scissor.is_empty() {
                part.items.push(DrawItem::Text(UiTextCmd {
                    widget: screen.root,
                    text: Arc::from(chosen_level.to_string()),
                    font: 11,
                    color,
                    border: Some([0, 0, 0]),
                    rect: special_rect,
                    h_align,
                    v_align: 1,
                    multiline: false,
                    row_space: 0,
                    scissor: special_scissor,
                }));
                part.stats.texts += 1;
            }
        }
    }

    if let Some(page_id) = screen.tree.find("MainPageNum") {
        if let Some(w) = screen.tree.widget(page_id) {
            if !w.flags.contains(WidgetFlags::HIDDEN) {
                let page_rect = RectI::new(
                    w.absolute.x,
                    w.absolute.y,
                    w.absolute.width.max(18),
                    w.absolute.height.max(12),
                );
                let scissor = page_rect.intersect(&viewport_rect);
                if !scissor.is_empty() {
                    part.items.push(DrawItem::Text(UiTextCmd {
                        widget: page_id,
                        text: Arc::from((page + 1).to_string()),
                        font: 11,
                        color: [255, 255, 255],
                        border: Some([0, 0, 0]),
                        rect: page_rect,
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
}

pub fn draw_legacy_skill_bar_overlay(
    screen: &OpenScreen,
    session: &GameSession,
    part: &mut DrawList,
) {
    if screen.hash != LEGACY_SKILL_BAR_HASH {
        return;
    }
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }
    draw_skill_bar_slot(
        screen,
        session,
        part,
        "ImediaLeftSkill",
        "LeftUseLevelNum",
        session.left_skill,
    );
    draw_skill_bar_slot(
        screen,
        session,
        part,
        "ImediaRightSkill",
        "RightUseLevelNum",
        session.right_skill,
    );
}

fn push_skill_cooldown_sweep(
    part: &mut DrawList,
    widget: WidgetId,
    dst: RectI,
    scissor: RectI,
    session: &GameSession,
    skill_id: u16,
) {
    let progress = session.skill_cooldown_progress(skill_id);
    if progress.is_finite() && progress < 1.0 && !dst.is_empty() && !scissor.is_empty() {
        part.items.push(DrawItem::CooldownSweep(UiCooldownSweep {
            widget,
            dst,
            progress: progress.max(0.0),
            tint: [0, 0, 0, 128],
            scissor,
        }));
    }
}

fn draw_skill_bar_slot(
    screen: &OpenScreen,
    session: &GameSession,
    part: &mut DrawList,
    slot_name: &str,
    level_name: &str,
    selected: Option<(u16, u8)>,
) {
    let Some((skill_id, level)) = selected else {
        return;
    };

    let icon_key = session
        .sim
        .world
        .skills
        .icon_path_bytes(skill_id)
        .filter(|path| !path.is_empty())
        .map(|path| SpriteKey::from_path_bytes(path, 0))
        .unwrap_or(SpriteKey::SOLID);

    if let Some(wid) = screen.tree.find(slot_name) {
        if let Some(widget) = screen.tree.widget(wid) {
            if !widget.flags.contains(WidgetFlags::HIDDEN)
                && !widget.absolute.is_empty()
                && !widget.clip.is_empty()
            {
                if icon_key == SpriteKey::SOLID {
                    append_solid_box(
                        part,
                        wid,
                        widget.absolute,
                        [48, 58, 76, 210],
                        [120, 130, 150, 255],
                        widget.clip,
                    );
                } else {
                    part.items.push(DrawItem::Quad(UiQuad {
                        widget: wid,
                        key: icon_key,
                        dst: widget.absolute,
                        tint: [255, 255, 255, 255],
                        scissor: widget.clip,
                        stretch: true,
                        src: None,
                    }));
                    part.stats.quads += 1;
                }
                push_skill_cooldown_sweep(
                    part,
                    wid,
                    widget.absolute,
                    widget.clip,
                    session,
                    skill_id,
                );
            }
        }
    }

    let level_text: Arc<str> = Arc::from(format!("{level}"));
    if let Some(wid) = screen.tree.find(level_name) {
        if let Some(widget) = screen.tree.widget(wid) {
            if !widget.flags.contains(WidgetFlags::HIDDEN)
                && !widget.absolute.is_empty()
                && !widget.clip.is_empty()
            {
                let font = widget.props.get_i32("Font").unwrap_or(12).clamp(1, 64) as u16;
                let color = widget.props.get_color("Color").unwrap_or([255, 255, 255]);
                let border = widget.props.get_color("BorderColor").or(Some([0, 0, 0]));
                let h_align = widget.props.get_i32("HAlign").unwrap_or(1).clamp(0, 2) as u8;
                let v_align = widget.props.get_i32("VAlign").unwrap_or(1).clamp(0, 2) as u8;
                part.items.push(DrawItem::Text(UiTextCmd {
                    widget: wid,
                    text: Arc::clone(&level_text),
                    font,
                    color,
                    border,
                    rect: widget.absolute,
                    h_align,
                    v_align,
                    multiline: false,
                    row_space: 0,
                    scissor: widget.clip,
                }));
                part.stats.texts += 1;
            }
        }
    }
}

/// Hit-tests `KUiSkillTree` (`0x49ed0636`) popup cells and returns `(skill_id, level)`.
#[must_use]
pub fn skill_tree_popup_skill_at(
    state: &SkillBarSelectorState,
    session: &GameSession,
    viewport: (i32, i32),
    point: PointI,
) -> Option<(u16, u8)> {
    let (_, cells) = state.layout_cells(session, viewport)?;
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    cells
        .into_iter()
        .find(|cell| cell.rect.intersect(&viewport_rect).contains(point))
        .map(|cell| (cell.skill_id, cell.level))
}

/// Draws the `KUiSkillTree` (`0x49ed0636`) popup backdrop, skill icons, and level texts.
pub fn draw_skill_tree_popup_overlay(
    state: &SkillBarSelectorState,
    session: &GameSession,
    viewport: (i32, i32),
    part: &mut DrawList,
) {
    let Some((window_rect, cells)) = state.layout_cells(session, viewport) else {
        return;
    };
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let window_clip = window_rect.intersect(&viewport_rect);
    if window_clip.is_empty() {
        return;
    }
    append_solid_box(
        part,
        HUD_DRAW_TAG,
        window_rect,
        [18, 22, 32, 220],
        [108, 122, 148, 255],
        window_clip,
    );
    let selected_id = match state.active {
        Some(SkillBarSelectorMode::Left) => session.left_skill.map(|(id, _)| id),
        Some(SkillBarSelectorMode::Right) => session.right_skill.map(|(id, _)| id),
        None => None,
    };
    for cell in cells {
        let scissor = cell.rect.intersect(&viewport_rect);
        if scissor.is_empty() {
            continue;
        }
        let icon_key = session
            .sim
            .world
            .skills
            .icon_path_bytes(cell.skill_id)
            .filter(|path| !path.is_empty())
            .map(|path| SpriteKey::from_path_bytes(path, 0))
            .unwrap_or(SpriteKey::SOLID);
        if icon_key == SpriteKey::SOLID {
            append_solid_box(
                part,
                HUD_DRAW_TAG,
                cell.rect,
                [42, 50, 68, 220],
                [120, 134, 160, 255],
                scissor,
            );
        } else {
            part.items.push(DrawItem::Quad(UiQuad {
                widget: HUD_DRAW_TAG,
                key: icon_key,
                dst: cell.rect,
                tint: [255, 255, 255, 255],
                scissor,
                stretch: true,
                src: None,
            }));
            part.stats.quads += 1;
        }
        push_skill_cooldown_sweep(
            part,
            HUD_DRAW_TAG,
            cell.rect,
            scissor,
            session,
            cell.skill_id,
        );
        if selected_id == Some(cell.skill_id) {
            let border = [255, 224, 112, 255];
            for edge in [
                RectI::new(cell.rect.x, cell.rect.y, cell.rect.width, 1),
                RectI::new(
                    cell.rect.x,
                    cell.rect.y + cell.rect.height - 1,
                    cell.rect.width,
                    1,
                ),
                RectI::new(cell.rect.x, cell.rect.y, 1, cell.rect.height),
                RectI::new(
                    cell.rect.x + cell.rect.width - 1,
                    cell.rect.y,
                    1,
                    cell.rect.height,
                ),
            ] {
                part.items.push(DrawItem::Quad(UiQuad {
                    widget: HUD_DRAW_TAG,
                    key: SpriteKey::SOLID,
                    dst: edge,
                    tint: border,
                    scissor,
                    stretch: true,
                    src: None,
                }));
                part.stats.quads += 1;
            }
        }
        part.items.push(DrawItem::Text(UiTextCmd {
            widget: HUD_DRAW_TAG,
            text: Arc::from(cell.level.to_string()),
            font: 11,
            color: [255, 232, 128],
            border: Some([0, 0, 0]),
            rect: RectI::new(
                cell.rect.x + 2,
                cell.rect.y + 2,
                (cell.rect.width - 4).max(1),
                (cell.rect.height - 4).max(1),
            ),
            h_align: 2,
            v_align: 2,
            multiline: false,
            row_space: 0,
            scissor,
        }));
        part.stats.texts += 1;
    }
}

fn top_f5_scroll_screen(shell: &DawnUiShell, cursor: PointI) -> Option<&OpenScreen> {
    for screen in shell.screens().iter().rev() {
        if !shell.accepts_input(screen.id) {
            break;
        }
        if screen.tree.hit_test(cursor).is_some() {
            return is_f5_skills_hash(screen.hash).then_some(screen);
        }
    }
    None
}

fn book_scroll_region_contains(screen: &OpenScreen, tab: u8, cursor: PointI) -> bool {
    let mut region_widgets = vec![
        format!("TabPage_{tab}_BtnUp"),
        format!("TabPage_{tab}_BtnDown"),
        format!("TabPage_{tab}_Scroll"),
        format!("TabPage_{tab}_ListArticle"),
    ];
    for i in 0..3 {
        region_widgets.push(format!("TabPage_{tab}_ImgKeyBack_{i}"));
        region_widgets.push(format!("TabPage_{tab}_ImgKey_{i}"));
        region_widgets.push(format!("TabPage_{tab}_TxtDescrib_{i}"));
    }
    let page_clip = screen
        .tree
        .find(&format!("TabPage_{tab}"))
        .filter(|&id| is_widget_tree_visible(&screen.tree, id))
        .and_then(|id| screen.tree.widget(id))
        .map(|w| w.absolute.intersect(&w.clip));
    let Some(page_clip) = page_clip else {
        return false;
    };
    region_widgets.iter().any(|name| {
        screen
            .tree
            .find(name)
            .and_then(|id| screen.tree.widget(id))
            .is_some_and(|w| {
                !w.absolute.is_empty() && w.absolute.intersect(&page_clip).contains(cursor)
            })
    })
}

fn apply_scroll_delta_max(scroll_offset: &mut usize, max_scroll: usize, delta_y: f32) -> bool {
    if !delta_y.is_finite() {
        return false;
    }
    let current = (*scroll_offset).min(max_scroll);
    let steps = delta_y.round() as i32;
    let delta = steps.unsigned_abs() as usize;
    *scroll_offset = if steps < 0 {
        current.saturating_add(delta).min(max_scroll)
    } else if steps > 0 {
        current.saturating_sub(delta)
    } else {
        current
    };
    true
}

fn apply_scroll_delta(scroll_offset: &mut usize, total_skills: usize, delta_y: f32) -> bool {
    apply_scroll_delta_max(
        scroll_offset,
        total_skills.saturating_sub(MAX_VISIBLE_ROWS),
        delta_y,
    )
}

pub(crate) fn handle_f5_scroll(
    shell: &DawnUiShell,
    session: &GameSession,
    cursor: PointI,
    delta_y: f32,
    skill_ui: &mut SkillUiState,
    metrics: &dyn TextMetrics,
) -> bool {
    let Some(screen) = top_f5_scroll_screen(shell, cursor) else {
        return false;
    };
    if screen.hash == F5_SKILLS_HASH {
        let total = listed_skills(session).len();
        return apply_scroll_delta(&mut skill_ui.scroll_offset, total, delta_y);
    }
    if screen.hash == LEGACY_F5_FRAME_HASH
        && (skill_ui.active_tab == 2 || skill_ui.active_tab == 3)
        && book_scroll_region_contains(screen, skill_ui.active_tab, cursor)
    {
        let max_scroll = book_tab_max_scroll(screen, session, skill_ui.active_tab, metrics);
        let tab_slot = usize::from(skill_ui.active_tab - 2);
        return apply_scroll_delta_max(
            &mut skill_ui.book_scroll_offset[tab_slot],
            max_scroll,
            delta_y,
        );
    }
    false
}

pub(crate) fn resolve_hovered_skill(
    shell: &DawnUiShell,
    session: &GameSession,
    skill_ui: &SkillUiState,
    logical_pt: PointI,
) -> Option<SkillHoverTarget> {
    if shell.has_modal() {
        return None;
    }
    let viewport = shell.viewport();
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    if !viewport_rect.contains(logical_pt) {
        return None;
    }

    // 1. KUiSkillTree selector popup (top-most when open).
    if let Some((window_rect, cells)) = skill_ui.selector.layout_cells(session, viewport) {
        if let Some(cell) = cells
            .into_iter()
            .find(|c| c.rect.intersect(&viewport_rect).contains(logical_pt))
        {
            return Some(SkillHoverTarget {
                skill_id: cell.skill_id,
                level: cell.level,
                show_next_level: false,
                anchor_rect: cell.rect,
            });
        }
        if window_rect.intersect(&viewport_rect).contains(logical_pt) {
            return None;
        }
    }

    let top_screen = shell
        .screens()
        .iter()
        .rev()
        .find(|s| !shell.accepts_input(s.id) || s.tree.hit_test(logical_pt).is_some())?;
    if !shell.accepts_input(top_screen.id) {
        return None;
    }

    // 1b. KUiSelectSkillLevel popup (`0xbf2403f6`) SkillBox_0..19.
    if let Some(picker) = skill_ui.level_picker {
        if top_screen.hash == LEGACY_SELECT_SKILL_LEVEL_HASH {
            if let Some((slot_idx, box_rect)) = hit_level_picker_slot(shell, skill_ui, logical_pt) {
                return Some(SkillHoverTarget {
                    skill_id: picker.skill_id,
                    level: slot_idx + 1,
                    show_next_level: false,
                    anchor_rect: box_rect,
                });
            }
            return None;
        }
    }

    // 2. F5 (LEGACY_F5_FRAME_HASH) visible SkillBox_* / SkillBox_Jump or Tab 2/3 ObjSkill.
    if top_screen.hash == LEGACY_F5_FRAME_HASH {
        if let Some(slot_idx) = book_equip_slot_for_tab(skill_ui.active_tab) {
            let wid = top_screen
                .tree
                .find(&format!("TabPage_{}_ObjSkill", skill_ui.active_tab))?;
            if !widget_matches_top_hit(&top_screen.tree, wid, logical_pt) {
                return None;
            }
            let w = top_screen.tree.widget(wid)?;
            let scissor = w.absolute.intersect(&w.clip).intersect(&viewport_rect);
            if scissor.is_empty() || !scissor.contains(logical_pt) {
                return None;
            }
            let view = session
                .equipped_book_view(slot_idx)
                .filter(|v| v.book_skill_id > 0)?;
            return Some(SkillHoverTarget {
                skill_id: view.book_skill_id,
                level: view.book_skill_level,
                show_next_level: false,
                anchor_rect: w.absolute,
            });
        }
        if skill_ui.active_tab != 0 {
            return None;
        }
        let sbox = legacy_f5_skill_boxes(top_screen, viewport_rect)
            .into_iter()
            .find(|b| {
                b.scissor.contains(logical_pt)
                    && widget_matches_top_hit(&top_screen.tree, b.widget, logical_pt)
            })?;
        let level = session
            .sim
            .world
            .local_skills
            .base_level(sbox.skill_id)
            .unwrap_or(0)
            .min(u16::from(u8::MAX)) as u8;
        return Some(SkillHoverTarget {
            skill_id: sbox.skill_id,
            level,
            show_next_level: true,
            anchor_rect: sbox.rect,
        });
    }

    // 3. QuickBar (LEGACY_QUICKBAR_HASH) slots where entry_type == 4.
    if top_screen.hash == LEGACY_QUICKBAR_HASH {
        if !is_widget_tree_visible(&top_screen.tree, top_screen.root) {
            return None;
        }
        let rects = legacy_quickbar_slot_rects(top_screen, viewport)?;
        let col = rects.iter().position(|rect| {
            let clipped = rect.intersect(&viewport_rect);
            !clipped.is_empty() && clipped.contains(logical_pt)
        })?;
        let views = session.quickbar_page_views(skill_ui.quickbar_page);
        let entry = views
            .into_iter()
            .find(|v| usize::from(v.col) == col)
            .and_then(|v| v.entry)
            .filter(|e| e.entry_type == 4)?;
        let skill_id = u16::try_from(entry.entry_id).ok().filter(|&id| id > 0)?;
        let base_level = session
            .sim
            .world
            .local_skills
            .base_level(skill_id)
            .unwrap_or(0)
            .min(u16::from(u8::MAX)) as u8;
        let level = if entry.sub_param > 0 {
            entry.sub_param
        } else {
            base_level
        };
        return Some(SkillHoverTarget {
            skill_id,
            level,
            show_next_level: false,
            anchor_rect: rects[col],
        });
    }

    // 4. KUiSkillBar (LEGACY_SKILL_BAR_HASH) ImediaLeftSkill / ImediaRightSkill.
    if top_screen.hash == LEGACY_SKILL_BAR_HASH {
        for (slot_name, selected) in [
            ("ImediaLeftSkill", session.left_skill),
            ("ImediaRightSkill", session.right_skill),
        ] {
            let Some((skill_id, chosen_level)) = selected else {
                continue;
            };
            let Some(wid) = top_screen.tree.find(slot_name) else {
                continue;
            };
            if !widget_matches_top_hit(&top_screen.tree, wid, logical_pt) {
                continue;
            }
            let Some(widget) = top_screen.tree.widget(wid) else {
                continue;
            };
            let scissor = widget
                .absolute
                .intersect(&widget.clip)
                .intersect(&viewport_rect);
            if !scissor.is_empty() && scissor.contains(logical_pt) {
                let base_level = session
                    .sim
                    .world
                    .local_skills
                    .base_level(skill_id)
                    .unwrap_or(0)
                    .min(u16::from(u8::MAX)) as u8;
                let level = if chosen_level > 0 {
                    chosen_level
                } else {
                    base_level
                };
                return Some(SkillHoverTarget {
                    skill_id,
                    level,
                    show_next_level: false,
                    anchor_rect: widget.absolute,
                });
            }
        }
    }

    None
}

/// Returns `(col, item_id)` when `cursor` hovers a QuickBar item slot (`entry_type == 5`)
/// backed by an exact owned item instance in `session.inventory()`.
pub(crate) fn hovered_quickbar_item(
    screen: &OpenScreen,
    session: &GameSession,
    skill_ui: &SkillUiState,
    viewport: (i32, i32),
    logical_pt: PointI,
) -> Option<(u8, u32)> {
    if screen.hash != LEGACY_QUICKBAR_HASH || !is_widget_tree_visible(&screen.tree, screen.root) {
        return None;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let rects = legacy_quickbar_slot_rects(screen, viewport)?;
    let col = rects.iter().position(|rect| {
        let clipped = rect.intersect(&viewport_rect);
        !clipped.is_empty() && clipped.contains(logical_pt)
    })?;
    let views = session.quickbar_page_views(skill_ui.quickbar_page);
    let entry = views
        .into_iter()
        .find(|v| usize::from(v.col) == col)
        .and_then(|v| v.entry)
        .filter(|e| e.entry_type == 5)?;
    let item_id = u32::try_from(entry.entry_id).ok()?;
    let placed = session.inventory()?.item(item_id)?;
    Some((col as u8, placed.item.id))
}

struct MetricsTextMeasurer<'a> {
    metrics: &'a dyn TextMetrics,
    font: u16,
}

impl TextMeasurer for MetricsTextMeasurer<'_> {
    fn advance(&self, code: u32) -> f32 {
        let Some(ch) = char::from_u32(code) else {
            return 0.0;
        };
        let mut buf = [0u8; 4];
        self.metrics.advance(ch.encode_utf8(&mut buf), self.font) as f32
    }

    fn line_height(&self) -> f32 {
        f32::from(self.font.max(1))
    }

    fn glyph_present(&self, _code: u32) -> bool {
        true
    }
}

const MIN_SKILL_TOOLTIP_WIDTH: i32 = 156;
const MAX_SKILL_TOOLTIP_WIDTH: i32 = 300;
const SKILL_TOOLTIP_PAD_X: i32 = 6;
const SKILL_TOOLTIP_ROW_SPACE: i32 = 1;

fn measure_wrapped_tooltip_size(
    text: &str,
    font: u16,
    max_box_width: i32,
    metrics: &dyn TextMetrics,
) -> (i32, i32) {
    let raw_size = measure_tooltip_size(text, font, metrics);
    let max_w = max_box_width.max(1);
    let min_w = MIN_SKILL_TOOLTIP_WIDTH.min(max_w);
    let padded_raw_w = raw_size.0 + (SKILL_TOOLTIP_PAD_X - TOOLTIP_PADDING_X) * 2;
    let clamped_w = padded_raw_w.min(max_w).max(min_w).max(1);
    let max_text_w = (clamped_w - SKILL_TOOLTIP_PAD_X * 2).max(1) as f32;
    let rich = RichText::parse(text, &TextContext::default());
    let measurer = MetricsTextMeasurer { metrics, font };
    let laid_out = layout(
        &rich,
        &measurer,
        &LayoutOptions {
            max_width: Some(max_text_w),
            word_wrap: true,
            wrap_mode: WrapMode::Pixels,
            row_space: SKILL_TOOLTIP_ROW_SPACE as f32,
            ..LayoutOptions::default()
        },
    );
    let lines = laid_out.lines.len().max(1) as i32;
    let line_height = i32::from(font.max(1)) + SKILL_TOOLTIP_ROW_SPACE;
    (clamped_w, lines * line_height + TOOLTIP_PADDING_Y * 2)
}

pub(crate) fn resolve_hovered_book_appendix(
    shell: &DawnUiShell,
    session: &GameSession,
    skill_ui: &SkillUiState,
    logical_pt: PointI,
) -> Option<BookAppendixHoverTarget> {
    if shell.has_modal() {
        return None;
    }
    let slot_idx = book_equip_slot_for_tab(skill_ui.active_tab)?;
    let viewport = shell.viewport();
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    if !viewport_rect.contains(logical_pt) {
        return None;
    }
    let top_screen = shell
        .screens()
        .iter()
        .rev()
        .find(|s| !shell.accepts_input(s.id) || s.tree.hit_test(logical_pt).is_some())?;
    if !shell.accepts_input(top_screen.id) || top_screen.hash != LEGACY_F5_FRAME_HASH {
        return None;
    }
    let view = session.equipped_book_view(slot_idx)?;
    if is_sub_book_article_mode(skill_ui.active_tab, Some(&view)) {
        return None;
    }
    let max_scroll = view.appendices.len().saturating_sub(3);
    let scroll = skill_ui.book_scroll_offset[usize::from(skill_ui.active_tab - 2)].min(max_scroll);
    for i in 0..3usize {
        let Some(appendix) = view.appendices.get(scroll + i) else {
            continue;
        };
        if appendix.description.trim().is_empty() {
            continue;
        }
        let Some(wid) = top_screen
            .tree
            .find(&format!("TabPage_{}_TxtDescrib_{i}", skill_ui.active_tab))
        else {
            continue;
        };
        if !is_widget_tree_visible(&top_screen.tree, wid)
            || !widget_matches_top_hit(&top_screen.tree, wid, logical_pt)
        {
            continue;
        }
        let Some(w) = top_screen.tree.widget(wid) else {
            continue;
        };
        let scissor = w.absolute.intersect(&w.clip).intersect(&viewport_rect);
        if !scissor.is_empty() && scissor.contains(logical_pt) {
            return Some(BookAppendixHoverTarget {
                slot_index: i,
                description: appendix.description.clone(),
            });
        }
    }
    None
}

fn draw_rich_text_tooltip_box(
    tooltip_text: &str,
    cursor: PointI,
    viewport: (i32, i32),
    part: &mut DrawList,
    metrics: &dyn TextMetrics,
) {
    const TOOLTIP_FONT: u16 = 12;
    if tooltip_text.trim().is_empty() {
        return;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let wrapped_size = measure_wrapped_tooltip_size(
        tooltip_text,
        TOOLTIP_FONT,
        MAX_SKILL_TOOLTIP_WIDTH.min(viewport_rect.width),
        metrics,
    );
    let clamped_size = (
        wrapped_size.0.min(viewport_rect.width).max(1),
        wrapped_size.1.min(viewport_rect.height).max(1),
    );
    let rect = place_tooltip(cursor, clamped_size, viewport_rect);
    let scissor = rect.intersect(&viewport_rect);
    if scissor.is_empty() {
        return;
    }

    append_solid_box(
        part,
        HUD_DRAW_TAG,
        rect,
        [18, 20, 28, 235],
        [130, 140, 160, 255],
        scissor,
    );

    let text_rect = rect.deflate(
        SKILL_TOOLTIP_PAD_X,
        TOOLTIP_PADDING_Y,
        SKILL_TOOLTIP_PAD_X,
        TOOLTIP_PADDING_Y,
    );
    let text_clip = text_rect.intersect(&scissor);
    if text_clip.is_empty() {
        return;
    }

    part.items.push(DrawItem::Text(UiTextCmd {
        widget: HUD_DRAW_TAG,
        text: Arc::from(tooltip_text),
        font: TOOLTIP_FONT,
        color: [235, 235, 235],
        border: None,
        rect: text_rect,
        h_align: 0,
        v_align: 0,
        multiline: true,
        row_space: SKILL_TOOLTIP_ROW_SPACE,
        scissor: text_clip,
    }));
    part.stats.texts += 1;
}

/// Renders the `KMouseOver`-style unclipped rich-text tooltip when hovering a book appendix description.
pub(crate) fn draw_book_appendix_tooltip_overlay(
    description: &str,
    cursor: PointI,
    viewport: (i32, i32),
    part: &mut DrawList,
    metrics: &dyn TextMetrics,
) {
    draw_rich_text_tooltip_box(description, cursor, viewport, part, metrics);
}

/// Renders the rich-text skill hover tooltip above HUDs when a skill slot is hovered.
pub(crate) fn draw_skill_tooltip_overlay(
    session: &GameSession,
    vfs: Option<&VirtualFileSystem>,
    hovered: SkillHoverTarget,
    cursor: PointI,
    viewport: (i32, i32),
    part: &mut DrawList,
    metrics: &dyn TextMetrics,
) {
    let skills = &session.sim.world.skills;
    let max_level = skills.get(hovered.skill_id).map_or(0, |d| d.max_level);
    let Some(tooltip_text) = format_skill_tooltip_with_context(
        skills,
        vfs,
        hovered.skill_id,
        hovered.level,
        max_level,
        hovered.show_next_level,
        &session.local_skill_tooltip_context(),
    ) else {
        return;
    };
    draw_rich_text_tooltip_box(&tooltip_text, cursor, viewport, part, metrics);
}

#[cfg(test)]
fn is_f5_scroll_target(shell: &DawnUiShell, cursor: PointI) -> bool {
    top_f5_scroll_screen(shell, cursor).is_some_and(|s| s.hash == F5_SKILLS_HASH)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::LayoutLoader;

    const OVERLAY_HASH: u32 = 0x4A58_9901;
    const MODAL_HASH: u32 = 0x4A58_9902;

    fn make_shell(extra_docs: Vec<LayoutDoc>, viewport: (i32, i32)) -> DawnUiShell {
        let mut docs = vec![skill_layout()];
        docs.extend(extra_docs);
        DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            viewport,
            Box::new(MemoryClipboard::default()),
        )
    }

    #[test]
    fn scroll_delta_clamps_before_upward_scroll_and_handles_extreme_deltas() {
        let mut offset = 4;
        assert!(apply_scroll_delta(&mut offset, 9, 1.0));
        assert_eq!(offset, 0);

        let mut offset = 0;
        assert!(apply_scroll_delta(&mut offset, 12, -1e12));
        assert_eq!(offset, 4);

        assert!(!apply_scroll_delta(&mut offset, 12, f32::NEG_INFINITY));
        assert!(!apply_scroll_delta(&mut offset, 12, f32::NAN));
        assert_eq!(offset, 4);
    }

    #[test]
    fn f5_scroll_target_respects_penetrable_overlap_and_modal_floor() {
        let overlay = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=340\nTop=110\nWidth=100\nHeight=100\n",
            OVERLAY_HASH,
        );
        let penetrable_hash: u32 = 0x4A58_9903;
        let penetrable = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=340\nTop=110\nWidth=100\nHeight=100\nPenetrable=1\n",
            penetrable_hash,
        );
        let modal = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=10\nTop=10\nWidth=60\nHeight=60\n",
            MODAL_HASH,
        );

        let mut shell = make_shell(vec![overlay, penetrable, modal], (800, 600));
        assert!(shell.open(F5_SKILLS_HASH));
        assert!(is_f5_scroll_target(&shell, PointI::new(360, 138)));

        // Non-modal window overlapping the cursor blocks F5 beneath it.
        assert!(shell.open(OVERLAY_HASH));
        assert!(!is_f5_scroll_target(&shell, PointI::new(360, 138)));
        assert!(is_f5_scroll_target(&shell, PointI::new(500, 138)));

        // Penetrable overlay lets hit-testing fall through to F5 beneath.
        let overlay_id = shell
            .screens()
            .iter()
            .find(|s| s.hash == OVERLAY_HASH)
            .unwrap()
            .id;
        assert!(shell.close(overlay_id).is_some());
        assert!(shell.open(penetrable_hash));
        assert!(is_f5_scroll_target(&shell, PointI::new(360, 138)));

        // Modal above F5 blocks F5 even outside the modal bounds.
        assert!(shell.open_modal(MODAL_HASH));
        assert!(!is_f5_scroll_target(&shell, PointI::new(500, 138)));
    }

    #[test]
    fn sub_book_article_splits_on_dollar_and_wraps_long_segments() {
        let metrics = jx2_ui::widgets::FixedMetrics { per_char: 7 };
        let lines = wrap_sub_book_article_lines("Alpha$Beta Gamma Delta$", 12, 60, &metrics);
        assert_eq!(lines[0], "Alpha");
        assert!(lines.len() >= 3, "long segment must wrap: {lines:?}");
    }
}
