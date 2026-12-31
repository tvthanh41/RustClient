use std::sync::Arc;

use jx2_app::GameSession;
use jx2_combat::SkillTable;
use jx2_item::CraftCatalog;
use jx2_ui::render::append_solid_box;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    DrawItem, DrawList, OpenScreen, RawValue, RectI, SpriteKey, UiQuad, UiTextCmd, WidgetFlags,
    WidgetId, WndClass,
};

use super::f5_book::{
    draw_legacy_f5_book_tab, draw_legacy_f5_live_skill_tab, legacy_f5_use_level_label_spec,
};
use super::f5_layout::{is_skill_in_active_route, visible_rows};
use super::{
    hide_widget_by_name, is_widget_tree_visible, push_skill_cooldown_sweep,
    set_widget_class_and_script, strip_missing_sprites, F5BgBtnInfo, SkillUiState, F5_TAB_TITLES,
    LEGACY_F5_FRAME_HASH, SCRIPT_F5_BGBTN_10, SCRIPT_F5_BGBTN_11, SCRIPT_F5_BOOK_ADD_POINT,
    SCRIPT_F5_BOOK_DOWN, SCRIPT_F5_BOOK_UP, SCRIPT_F5_CLOSE, SCRIPT_F5_HELP, SCRIPT_F5_LIVE_BACK,
    SCRIPT_F5_LIVE_CRAFT_BASE, SCRIPT_F5_LIVE_CRAFT_SLOTS, SCRIPT_F5_LIVE_FORWARD,
    SCRIPT_F5_SUB_BOOK_ADD_POINT, SCRIPT_F5_SUB_BOOK_DOWN, SCRIPT_F5_SUB_BOOK_UP, SCRIPT_F5_TABS,
};

fn normalize_legacy_f5_frame_width(screen: &mut OpenScreen, native_width: Option<u16>) {
    let Some(width) = native_width.filter(|&width| width > 0).map(i32::from) else {
        return;
    };
    let rect = {
        let Some(root) = screen.tree.widget_mut(screen.root) else {
            return;
        };
        if root.props.get_i32("Width").unwrap_or(root.local.width) <= width {
            return;
        }
        // Resize reads Width again, while the current viewport may already be narrower.
        root.props
            .insert("Width", RawValue::text(width.to_string()));
        RectI::new(
            root.local.x,
            root.local.y,
            root.local.width.min(width).max(1),
            root.local.height,
        )
    };
    screen.tree.set_local_rect(screen.root, rect);
}

pub(crate) fn bind_legacy_f5_widgets(
    screen: &mut OpenScreen,
    mut sprite_exists: impl FnMut(u32) -> bool,
    native_frame_width: Option<u16>,
) {
    if screen.hash != LEGACY_F5_FRAME_HASH {
        return;
    }
    normalize_legacy_f5_frame_width(screen, native_frame_width);
    set_widget_class_and_script(
        screen,
        "BtnClose",
        WndClass::WndButton,
        Some(SCRIPT_F5_CLOSE),
    );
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
        ("BtnHelp", SCRIPT_F5_HELP),
        ("BGBtn_10", SCRIPT_F5_BGBTN_10),
        ("BGBtn_11", SCRIPT_F5_BGBTN_11),
        ("TabPage_1_btnBaseSkill1", SCRIPT_F5_LIVE_CRAFT_BASE),
        ("TabPage_1_btnSkill1", SCRIPT_F5_LIVE_CRAFT_SLOTS[0]),
        ("TabPage_1_btnSkill2", SCRIPT_F5_LIVE_CRAFT_SLOTS[1]),
        ("TabPage_1_btnSkill3", SCRIPT_F5_LIVE_CRAFT_SLOTS[2]),
        ("TabPage_1_btnSkill4", SCRIPT_F5_LIVE_CRAFT_SLOTS[3]),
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
                w.flags.insert(WidgetFlags::INTERACTIVE);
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
            "txtBaseSkillDesc1"
                | "txtName1"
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

/// Resolves an F5 `BGBtn_*` button (e.g. `"BGBtn_10"`, `"BGBtn_11"`) to its owning `SkillBox_*`
/// `SkillId`s and `SkillTable::learning_details(skill_id)` for the `F5_INFO_HASH` panel.
pub(crate) fn resolve_f5_bg_btn_info(
    screen: &OpenScreen,
    skills: &SkillTable,
    btn_name: &str,
) -> Option<F5BgBtnInfo> {
    if screen.hash != LEGACY_F5_FRAME_HASH || screen.tree.find(btn_name).is_none() {
        return None;
    }
    let mut matches: Vec<(usize, u16)> = screen
        .tree
        .arena()
        .iter()
        .filter_map(|w| {
            let suffix = w.name.strip_prefix("SkillBox_")?;
            let box_idx = suffix.parse::<usize>().unwrap_or(usize::MAX);
            let bg_btn = w
                .props
                .get_bytes("BGBtn")
                .map(|b| String::from_utf8_lossy(b).trim().to_string())?;
            if !bg_btn.eq_ignore_ascii_case(btn_name) {
                return None;
            }
            let skill_id = w
                .props
                .get_i32("SkillId")
                .and_then(|v| u16::try_from(v).ok())
                .filter(|&id| id > 0)?;
            Some((box_idx, skill_id))
        })
        .collect();
    if matches.is_empty() {
        if let Some(idx_str) = btn_name.strip_prefix("BGBtn_") {
            let box_name = format!("SkillBox_{idx_str}");
            if let Some(skill_id) = screen
                .tree
                .find(&box_name)
                .and_then(|id| screen.tree.widget(id))
                .and_then(|w| w.props.get_i32("SkillId"))
                .and_then(|v| u16::try_from(v).ok())
                .filter(|&id| id > 0)
            {
                matches.push((idx_str.parse::<usize>().unwrap_or(0), skill_id));
            }
        }
    }
    matches.sort_by_key(|&(idx, sid)| (idx, sid));
    let owner_skill_ids: Vec<u16> = matches.into_iter().map(|(_, sid)| sid).collect();
    let skill_id = *owner_skill_ids.first()?;
    let title = skills
        .display_name(skill_id)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("SKILL {skill_id}"));
    let details = skills.learning_details(skill_id).map(str::to_owned);
    Some(F5BgBtnInfo {
        btn_name: btn_name.to_owned(),
        skill_id,
        owner_skill_ids,
        title,
        details,
    })
}

pub(super) struct LegacyF5SkillBox {
    pub(super) widget: WidgetId,
    pub(super) skill_id: u16,
    pub(super) rect: RectI,
    clip: RectI,
    pub(super) scissor: RectI,
}

pub(super) struct LegacyF5LearnBox {
    widget: WidgetId,
    pub(super) skill_id: u16,
    rect: RectI,
    pub(super) scissor: RectI,
    level: u16,
    sprite: Option<SpriteKey>,
}

struct LegacyLeadLine {
    lead_type: i32,
    to_skill: usize,
    active: bool,
}

pub(super) fn legacy_f5_skill_boxes(
    screen: &OpenScreen,
    viewport_rect: RectI,
) -> Vec<LegacyF5SkillBox> {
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
pub(super) fn legacy_f5_learn_boxes(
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

pub(crate) fn draw_f5_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    session: &GameSession,
    skill_ui: &SkillUiState,
    craft_catalog: Option<&CraftCatalog>,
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
                craft_catalog,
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
            let learned_level = session.effective_skill_level(sbox.skill_id);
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

#[cfg(test)]
#[path = "f5_frame_width_tests.rs"]
mod f5_frame_width_tests;
