use super::super::ui_helpers::find_section_ci;
use jx2_app::GameSession;
use jx2_ui::{parse_layout, LayoutDoc, OpenScreen, RawValue, RectI, WidgetFlags, WndClass};

use super::{
    hide_widget_by_name, set_widget_class_and_script, strip_missing_sprites, SkillUiState,
    F5_INFO_HASH, F5_SKILLS_HASH, F5_TAB_TITLES, LEGACY_F5_FRAME_HASH,
    LEGACY_SELECT_SKILL_LEVEL_HASH, MAX_VISIBLE_ROWS, SCRIPT_F5_TABS, SCRIPT_LEVEL_PICKER_CLOSE,
};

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

pub(super) fn reparent_unlinked_in_doc(doc: &mut LayoutDoc, target: usize) {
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
    let pad_main0_origin = find_section_ci(pad, "Main0").and_then(|idx| {
        let props = pad.sections[idx]
            .resolved
            .as_ref()
            .unwrap_or(&pad.sections[idx].explicit);
        props.get_bytes("Image").filter(|b| !b.is_empty()).map(|_| {
            (
                props.get_i32("Left").unwrap_or(0),
                props.get_i32("Top").unwrap_or(0),
            )
        })
    });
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
        if let Some(origin) = pad_main0_origin {
            snap_right_column_skill_box(&mut cloned, pad.hash, origin);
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

const RIGHT_COL_SLOT_YS: [i32; 3] = [54, 145, 235];
const RIGHT_COL_SNAP_TOLERANCE: i32 = 3;
const RIGHT_COL_SHIFTED_X_ROUTE_HASH: u32 = 0xe5b7_2c74;

// Snap right-column SkillBox_* to the painted 36x36 Main0 frame openings without modifying shiina.pak.
// See docs/evidence/f5-skill-slot-alignment-evidence.md.
fn snap_right_column_skill_box(
    sec: &mut jx2_ui::WidgetDef,
    pad_hash: u32,
    main0_origin: (i32, i32),
) {
    if !sec.name.starts_with("SkillBox_") || sec.name.eq_ignore_ascii_case("SkillBox_Jump") {
        return;
    }
    let props = sec.resolved.as_ref().unwrap_or(&sec.explicit);
    let (Some(left), Some(top), Some(36), Some(36)) = (
        props.get_i32("Left"),
        props.get_i32("Top"),
        props.get_i32("Width"),
        props.get_i32("Height"),
    ) else {
        return;
    };
    let target_spr_x = if pad_hash == RIGHT_COL_SHIFTED_X_ROUTE_HASH {
        253
    } else {
        254
    };
    let spr_x = left - main0_origin.0;
    let spr_y = top - main0_origin.1;
    if (spr_x - target_spr_x).abs() > RIGHT_COL_SNAP_TOLERANCE {
        return;
    }
    let Some(&target_spr_y) = RIGHT_COL_SLOT_YS
        .iter()
        .find(|&&y| (spr_y - y).abs() <= RIGHT_COL_SNAP_TOLERANCE)
    else {
        return;
    };
    let snapped_left = target_spr_x + main0_origin.0;
    let snapped_top = target_spr_y + main0_origin.1;
    if snapped_left != left {
        let val = RawValue::text(snapped_left.to_string());
        sec.explicit.insert("Left", val.clone());
        if let Some(resolved) = sec.resolved.as_mut() {
            resolved.insert("Left", val);
        }
    }
    if snapped_top != top {
        let val = RawValue::text(snapped_top.to_string());
        sec.explicit.insert("Top", val.clone());
        if let Some(resolved) = sec.resolved.as_mut() {
            resolved.insert("Top", val);
        }
    }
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

pub(super) fn is_skill_in_active_route(session: &GameSession, skill_id: u16) -> bool {
    session
        .sim
        .world
        .local_equip_context()
        .and_then(|local| session.sim.world.skills.branch_skill_ids(local.route))
        .is_some_and(|ids| ids.contains(&skill_id))
}

pub(super) fn listed_skills(session: &GameSession) -> Vec<(u16, u16)> {
    let effective_skills = session.effective_skill_roster();
    let Some(branch_ids) = session
        .sim
        .world
        .local_equip_context()
        .and_then(|local| session.sim.world.skills.branch_skill_ids(local.route))
    else {
        return effective_skills.learned_levels().collect();
    };
    let mut ordered = Vec::new();
    let mut push_unique = |skill_id: u16| {
        if !ordered.iter().any(|&(id, _)| id == skill_id) {
            ordered.push((skill_id, effective_skills.base_level(skill_id).unwrap_or(0)));
        }
    };
    for &skill_id in branch_ids {
        push_unique(skill_id);
    }
    if let Some(move_id) = session.sim.world.skills.common_movement_skill_id() {
        push_unique(move_id);
    }
    for (skill_id, _) in effective_skills.learned_levels() {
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
