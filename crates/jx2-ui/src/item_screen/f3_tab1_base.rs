use super::ItemScreenController;
use crate::geometry::{PointI, RectI};
use crate::layout::WndClass;
use crate::render::draw_list::{DrawItem, DrawList, SpriteKey, UiQuad, UiTextCmd};
use crate::shell::OpenScreen;
use crate::tree::{WidgetFlags, WidgetId};
use crate::widgets::TextMetrics;
use jx2_app::{GameSession, LocalPlayerBaseInfo};
use std::sync::Arc;

const DEFAULT_PREFIX_COLOR: [u8; 3] = [130, 202, 156];
const DEFAULT_VALUE_COLOR: [u8; 3] = [255, 255, 255];
pub(super) fn title_list_row_height(widget: &crate::tree::Widget) -> i32 {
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

pub(super) fn append_f3_tab1_base_info(
    screen: &OpenScreen,
    part: &mut DrawList,
    session: &GameSession,
    metrics: &dyn TextMetrics,
    title_dropdown_open: bool,
) {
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
    let entries = base_info_entries(&info);
    let bound_ids: Vec<(WidgetId, String)> = entries
        .into_iter()
        .filter_map(|(name, value)| Some((screen.tree.find(name)?, value)))
        .collect();
    if bound_ids.is_empty() {
        return;
    }

    append_base_fields(screen, part, metrics, bound_ids);
    if title_dropdown_open {
        append_title_list(screen, part, info);
    }
}
fn base_info_entries(info: &Option<LocalPlayerBaseInfo>) -> [(&'static str, String); 18] {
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
    entries
}
fn append_base_fields(
    screen: &OpenScreen,
    part: &mut DrawList,
    metrics: &dyn TextMetrics,
    bound_ids: Vec<(WidgetId, String)>,
) {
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
}
fn append_title_list(screen: &OpenScreen, part: &mut DrawList, info: Option<LocalPlayerBaseInfo>) {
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

impl ItemScreenController {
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
        if self.active_f3_tab() != 1 || !self.title_dropdown_open {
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
}
