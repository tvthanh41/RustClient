use super::{
    topmost_item_screen, ItemScreenController, LEGACY_F3_FRAME_HASH, SCRIPT_F3_PET_ACTION_PREFIX,
};
use crate::geometry::{PointI, RectI};
use crate::render::draw_list::{DrawItem, DrawList, UiTextCmd};
use crate::shell::{DawnUiShell, OpenScreen, ShellResult};
use crate::tree::{WidgetFlags, WidgetId};
use jx2_app::GameSession;
use std::sync::Arc;

use jx2_app::{PetEntryView, PetRosterView};
const DEFAULT_LABEL_COLOR: [u8; 3] = [130, 202, 156];
const DEFAULT_VALUE_COLOR: [u8; 3] = [255, 255, 255];
const ACTIVE_BTN_COLOR: [u8; 3] = [235, 224, 196];
pub(super) struct Tab2TextStyle {
    pub(super) font: u16,
    pub(super) color: [u8; 3],
    pub(super) border: Option<[u8; 3]>,
    pub(super) h_align: u8,
    pub(super) v_align: u8,
}

pub(super) fn push_tab2_text(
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

    pub(super) fn handle_f3_tab2_pet_click(
        &mut self,
        shell: &DawnUiShell,
        session: &GameSession,
        pointer: PointI,
        result: &mut ShellResult,
    ) -> bool {
        if self.active_f3_tab() != 2 {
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

pub(super) fn append_f3_tab2_pet_info(
    screen: &OpenScreen,
    part: &mut DrawList,
    session: &GameSession,
    selected_slot: Option<usize>,
) {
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

    append_pet_attributes(
        screen,
        part,
        page_id,
        page_clip,
        page.absolute.x,
        &roster,
        display_pet,
    );
    append_pet_title(screen, part, page_id, page_clip);
    append_pet_list(screen, part, page_id, page_clip, &roster, display_pet);
    append_pet_buttons(screen, part, page_id, page_clip);
}
fn append_pet_attributes(
    screen: &OpenScreen,
    part: &mut DrawList,
    page_id: WidgetId,
    page_clip: RectI,
    page_left: i32,
    roster: &PetRosterView,
    display_pet: Option<&PetEntryView>,
) {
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
            .map(|left| page_left + left)
            .or_else(|| attr_vals.map(|w| w.absolute.x))
            .unwrap_or(page_left + 300);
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

    append_pet_skills(
        screen,
        part,
        page_id,
        page_clip,
        display_pet,
        val_color,
        attr_vals,
    );
}
fn append_pet_title(screen: &OpenScreen, part: &mut DrawList, page_id: WidgetId, page_clip: RectI) {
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
}
fn append_pet_list(
    screen: &OpenScreen,
    part: &mut DrawList,
    page_id: WidgetId,
    page_clip: RectI,
    roster: &PetRosterView,
    display_pet: Option<&PetEntryView>,
) {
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
}
fn append_pet_buttons(
    screen: &OpenScreen,
    part: &mut DrawList,
    page_id: WidgetId,
    page_clip: RectI,
) {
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
fn append_pet_skills(
    screen: &OpenScreen,
    part: &mut DrawList,
    page_id: WidgetId,
    page_clip: RectI,
    display_pet: Option<&PetEntryView>,
    val_color: [u8; 3],
    attr_vals: Option<&crate::tree::Widget>,
) {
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
}
