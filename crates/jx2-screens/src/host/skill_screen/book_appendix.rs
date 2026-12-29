use std::sync::Arc;

use super::super::ui_helpers::find_section_ci;
use jx2_app::GameSession;
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI, SpriteKey,
    UiQuad, UiTextCmd, WidgetFlags, WidgetId, WndClass,
};

use super::f5_book::{book_equip_slot_for_tab, is_sub_book_article_mode};
use super::f5_hit::widget_matches_top_hit;
use super::f5_layout::reparent_unlinked_in_doc;
use super::{
    hide_widget_by_name, is_widget_tree_visible, set_widget_class_and_script,
    strip_missing_sprites, BookAppendixHoverTarget, BookAppendixUiState, SkillUiState,
    LEGACY_BOOK_APPENDIX_HASH, LEGACY_F5_FRAME_HASH, SCRIPT_BOOK_APPENDIX_ADD_POINT,
    SCRIPT_BOOK_APPENDIX_AUTO_READ, SCRIPT_BOOK_APPENDIX_CLOSE,
    SCRIPT_BOOK_APPENDIX_EXCHANGE_POINT, SCRIPT_BOOK_APPENDIX_SELECT_NEW,
    SCRIPT_BOOK_APPENDIX_SELECT_PREFIX, SCRIPT_BOOK_APPENDIX_SPEED_PREFIX,
};

/// Normalizes standalone `KUiBookAppendix` (`\ui\第三版\m秘笈附页.ini`, `0xe462_7a9b`) layout.
pub fn prepare_legacy_book_appendix_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_BOOK_APPENDIX_HASH;
    for meta in ["Settings", "Data"] {
        if let Some(idx) = find_section_ci(&doc, meta) {
            let sec = &mut doc.sections[idx];
            sec.explicit.insert("Hide", RawValue::text("1"));
            if let Some(resolved) = sec.resolved.as_mut() {
                resolved.insert("Hide", RawValue::text("1"));
            }
        }
    }
    if let Some(main_idx) = find_section_ci(&doc, "Main").or(doc.root) {
        reparent_unlinked_in_doc(&mut doc, main_idx);
        doc.root = Some(main_idx);
    }
    doc
}

fn enable_widget_button(screen: &mut OpenScreen, name: &str, script: &str) {
    let target_class = screen
        .tree
        .find(name)
        .and_then(|id| screen.tree.widget(id))
        .map(|w| match w.class {
            WndClass::WndLabeledBtn | WndClass::WndLabeledButton => w.class.clone(),
            _ => WndClass::WndButton,
        })
        .unwrap_or(WndClass::WndButton);
    set_widget_class_and_script(screen, name, target_class, Some(script));
    if let Some(id) = screen.tree.find(name) {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.remove(WidgetFlags::HIDDEN | WidgetFlags::DISABLED);
            w.flags.insert(WidgetFlags::INTERACTIVE);
        }
    }
}

/// Binds standalone `KUiBookAppendix` (`0xe462_7a9b`) buttons, slots, and placeholder texts.
pub(crate) fn bind_legacy_book_appendix_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash != LEGACY_BOOK_APPENDIX_HASH {
        return;
    }
    if let Some(main_id) = screen.tree.find("Main").or(Some(screen.root)) {
        if let Some(w) = screen.tree.widget_mut(main_id) {
            w.flags.remove(WidgetFlags::DUMMY);
            w.flags.insert(WidgetFlags::INTERACTIVE);
        }
    }
    for meta in ["Settings", "Data"] {
        hide_widget_by_name(screen, meta);
    }

    strip_missing_sprites(screen, sprite_exists);

    enable_widget_button(screen, "BtnClose", SCRIPT_BOOK_APPENDIX_CLOSE);
    enable_widget_button(screen, "BtnAddPoint", SCRIPT_BOOK_APPENDIX_ADD_POINT);
    enable_widget_button(
        screen,
        "BtnExchangePoint",
        SCRIPT_BOOK_APPENDIX_EXCHANGE_POINT,
    );
    enable_widget_button(screen, "BtnAutoRead", SCRIPT_BOOK_APPENDIX_AUTO_READ);
    for i in 0..4u8 {
        let btn_name = format!("BtnSpeed_{i}");
        let script = format!("{SCRIPT_BOOK_APPENDIX_SPEED_PREFIX}{i}()");
        enable_widget_button(screen, &btn_name, &script);
        if let Some(id) = screen.tree.find(&btn_name) {
            screen.set_button_checked(id, i == 0);
        }
    }
    for i in 0..8usize {
        let name = format!("ImgKeyBack_{i}");
        let script = format!("{SCRIPT_BOOK_APPENDIX_SELECT_PREFIX}{i}()");
        enable_widget_button(screen, &name, &script);
    }
    set_widget_class_and_script(
        screen,
        "ImgKeyBack_New",
        WndClass::WndButton,
        Some(SCRIPT_BOOK_APPENDIX_SELECT_NEW),
    );

    let clear_ids: Vec<WidgetId> = screen
        .tree
        .arena()
        .iter()
        .filter(|w| {
            w.name.eq_ignore_ascii_case("TxtPractice")
                || w.name.eq_ignore_ascii_case("TxtProgress")
                || w.name.starts_with("TxtDescrib_")
                || w.props.get_bytes("$Text").is_some_and(|raw| {
                    let s = String::from_utf8_lossy(raw);
                    s.contains("%d") || s.contains("%s") || s.trim() == "999" || s.contains("999/")
                })
        })
        .map(|w| w.id)
        .collect();
    for id in clear_ids {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.props.insert("$Text", RawValue::text(""));
            w.props.insert("$PrefixText", RawValue::text(""));
        }
    }
}

/// Synchronizes `BtnAutoRead` and `BtnSpeed_0..3` check states from `BookAppendixUiState`.
pub(crate) fn sync_book_appendix_button_states(
    state: &BookAppendixUiState,
    screen: &mut OpenScreen,
) {
    if screen.hash != LEGACY_BOOK_APPENDIX_HASH {
        return;
    }
    if let Some(id) = screen.tree.find("BtnAutoRead") {
        screen.set_button_checked(id, state.auto_read_enabled);
    }
    let speed = state.selected_speed.min(3);
    for i in 0..4u8 {
        if let Some(id) = screen.tree.find(&format!("BtnSpeed_{i}")) {
            screen.set_button_checked(id, i == speed);
        }
    }
}

/// Applies a `KUiBookAppendix` button/slot script action to `state` and `screen` check states.
pub(crate) fn handle_book_appendix_script(
    state: &mut BookAppendixUiState,
    screen: &mut OpenScreen,
    script: &str,
) -> bool {
    let trimmed = script.trim();
    if trimmed == SCRIPT_BOOK_APPENDIX_ADD_POINT {
        if state.max_practice_points == 0 || state.practice_points < state.max_practice_points {
            state.practice_points = state.practice_points.saturating_add(1);
        }
        return true;
    }
    if trimmed == SCRIPT_BOOK_APPENDIX_EXCHANGE_POINT {
        if state.jingli > 0 {
            state.jingli = state.jingli.saturating_sub(1);
            state.practice_points = state.practice_points.saturating_add(1);
        }
        return true;
    }
    if trimmed == SCRIPT_BOOK_APPENDIX_AUTO_READ {
        state.auto_read_enabled = !state.auto_read_enabled;
        if let Some(id) = screen.tree.find("BtnAutoRead") {
            screen.set_button_checked(id, state.auto_read_enabled);
        }
        return true;
    }
    if let Some(rest) = trimmed
        .strip_prefix(SCRIPT_BOOK_APPENDIX_SPEED_PREFIX)
        .and_then(|s| s.strip_suffix("()"))
    {
        if let Ok(speed) = rest.parse::<u8>() {
            if speed < 4 {
                state.selected_speed = speed;
                for i in 0..4u8 {
                    if let Some(id) = screen.tree.find(&format!("BtnSpeed_{i}")) {
                        screen.set_button_checked(id, i == speed);
                    }
                }
                return true;
            }
        }
    }
    if trimmed == SCRIPT_BOOK_APPENDIX_SELECT_NEW {
        state.selected_slot = Some(8);
        return true;
    }
    if let Some(rest) = trimmed
        .strip_prefix(SCRIPT_BOOK_APPENDIX_SELECT_PREFIX)
        .and_then(|s| s.strip_suffix("()"))
    {
        if let Ok(slot) = rest.parse::<usize>() {
            if slot < 8 {
                state.selected_slot = Some(slot);
                return true;
            }
        }
    }
    false
}

/// Renders standalone `KUiBookAppendix` (`0xe462_7a9b`) progress, practice counts, and appendix slots.
pub(crate) fn draw_legacy_book_appendix_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    state: &BookAppendixUiState,
    session: &GameSession,
) {
    if screen.hash != LEGACY_BOOK_APPENDIX_HASH {
        return;
    }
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

    let emit_widget_text = |part: &mut DrawList, name: &str, text: String, h_align: u8| {
        let Some(wid) = screen.tree.find(name) else {
            return;
        };
        if !is_widget_tree_visible(&screen.tree, wid) {
            return;
        }
        let Some(w) = screen.tree.widget(wid) else {
            return;
        };
        let rect = RectI::new(
            w.absolute.x,
            w.absolute.y,
            w.absolute.width.max(40),
            w.absolute.height.max(14),
        );
        let scissor = rect.intersect(&panel_clip);
        if scissor.is_empty() {
            return;
        }
        part.items.push(DrawItem::Text(UiTextCmd {
            widget: wid,
            text: Arc::from(text.as_str()),
            font: 12,
            color: [236, 240, 248],
            border: Some([0, 0, 0]),
            rect,
            h_align,
            v_align: 1,
            multiline: false,
            row_space: 0,
            scissor,
        }));
        part.stats.texts += 1;
    };

    emit_widget_text(
        part,
        "TxtPractice",
        format!("{}/{}", state.practice_points, state.max_practice_points),
        1,
    );
    emit_widget_text(
        part,
        "TxtProgress",
        format!("{}/{}", state.jingli, state.max_jingli),
        1,
    );

    if let Some(bar_id) = screen.tree.find("prcJingli") {
        if let Some(bar) = screen.tree.widget(bar_id) {
            let scissor = bar.absolute.intersect(&panel_clip);
            if !scissor.is_empty() {
                append_solid_box(
                    part,
                    bar_id,
                    bar.absolute,
                    [28, 34, 46, 220],
                    [92, 106, 132, 255],
                    scissor,
                );
                let ratio = if state.max_jingli > 0 {
                    (state.jingli as f32 / state.max_jingli as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let fill_w = ((bar.absolute.width as f32) * ratio).round() as i32;
                if fill_w > 0 {
                    let fill_rect = RectI::new(
                        bar.absolute.x,
                        bar.absolute.y,
                        fill_w.min(bar.absolute.width),
                        bar.absolute.height,
                    );
                    let fill_scissor = fill_rect.intersect(&scissor);
                    if !fill_scissor.is_empty() {
                        part.items.push(DrawItem::Quad(UiQuad {
                            widget: bar_id,
                            key: SpriteKey::SOLID,
                            dst: fill_rect,
                            tint: [72, 176, 128, 255],
                            scissor: fill_scissor,
                            stretch: true,
                            src: None,
                        }));
                        part.stats.quads += 1;
                    }
                }
            }
        }
    }

    if let Some(view) = session.equipped_book_view(11) {
        for i in 0..8usize {
            let Some(appendix) = view.appendices.get(i) else {
                continue;
            };
            if !appendix.description.trim().is_empty() {
                emit_widget_text(
                    part,
                    &format!("TxtDescrib_{i}"),
                    appendix.description.clone(),
                    0,
                );
            }
        }
    }
    if let Some(selected) = state.selected_slot {
        let slot_name = if selected >= 8 {
            "ImgKeyBack_New".to_owned()
        } else {
            format!("ImgKeyBack_{selected}")
        };
        if let Some(wid) = screen.tree.find(&slot_name) {
            if let Some(w) = screen.tree.widget(wid) {
                let scissor = w.absolute.intersect(&panel_clip);
                if !scissor.is_empty() {
                    append_solid_box(
                        part,
                        wid,
                        w.absolute,
                        [0, 0, 0, 0],
                        [245, 208, 96, 255],
                        scissor,
                    );
                }
            }
        }
    }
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
