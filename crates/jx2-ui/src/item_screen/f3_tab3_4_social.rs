use super::f3_tab0::push_f3_widget_text;
use super::f3_tab1_base::title_list_row_height;
use super::f3_tab2_pet::{push_tab2_text, Tab2TextStyle};
use crate::geometry::RectI;
use crate::render::draw_list::{DrawItem, DrawList, UiTextCmd};
use crate::shell::OpenScreen;
use crate::tree::{WidgetFlags, WidgetId};
use jx2_app::{GameSession, MasterPrenticeView};
use std::sync::Arc;

const DEFAULT_COLOR: [u8; 3] = [255, 255, 255];
pub(super) fn append_f3_tab3_master_prentice_info(
    screen: &OpenScreen,
    part: &mut DrawList,
    session: &GameSession,
) {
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

    let edit_words_custom = prepare_master_fields(screen, part);
    append_master_details(screen, part, &view, edit_words_custom);
    append_master_list(screen, part, &view, page_clip);
}
fn prepare_master_fields(screen: &OpenScreen, part: &mut DrawList) -> bool {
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

    edit_words_custom
}
fn append_master_details(
    screen: &OpenScreen,
    part: &mut DrawList,
    view: &MasterPrenticeView,
    edit_words_custom: bool,
) {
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
}
fn append_master_list(
    screen: &OpenScreen,
    part: &mut DrawList,
    view: &MasterPrenticeView,
    page_clip: RectI,
) {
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

pub(super) fn append_f3_tab4_marriage_info(
    screen: &OpenScreen,
    part: &mut DrawList,
    session: &GameSession,
) {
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
