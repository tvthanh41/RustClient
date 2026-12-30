use super::controller::has_legacy_image;
use super::ItemScreenController;
use crate::geometry::{PointI, RectI};
use crate::render::draw_list::{DrawItem, DrawList, UiTextCmd};
use crate::shell::OpenScreen;
use crate::tree::WidgetFlags;
use crate::widgets::TextMetrics;
use jx2_app::GameSession;
use std::sync::Arc;

const LEGACY_TEXT_ATTR_ROWS: usize = 25;

const HP_COLOR: [u8; 3] = [239, 95, 95];
const MP_COLOR: [u8; 3] = [68, 151, 232];
const DEFAULT_PREFIX_COLOR: [u8; 3] = [79, 142, 101];
const DEFAULT_ATTR_TEXT_COLOR: [u8; 3] = [205, 205, 205];
const DEFAULT_POTENTIAL_COLOR: [u8; 3] = [255, 206, 0];
const DRAFT_COLOR: [u8; 3] = [148, 224, 168];
impl ItemScreenController {
    pub(super) fn append_f3_legacy_text_attrs(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        session: &GameSession,
        metrics: &dyn TextMetrics,
    ) {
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

        let row_value = self.attribute_values(session, attr_text_color, potential_color);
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

            let (value, value_color) = row_value(i);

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

    fn attribute_values<'a>(
        &'a self,
        session: &'a GameSession,
        attr_text_color: [u8; 3],
        potential_color: [u8; 3],
    ) -> impl Fn(usize) -> (String, [u8; 3]) + 'a {
        let vitals = session.local_vitals();
        let combat = session.local_combat_attributes();
        let dmg = session.local_character_damage();
        let stat_state = session.local_stat_allocation_state();
        let drafting = self.stat_draft.draft_remain.is_some();
        let dash = || "-".to_string();

        move |i| match i {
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
        }
    }
    pub(super) fn append_f3_character_stats(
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
}
pub(super) fn push_f3_widget_text(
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

pub(super) fn append_f3_exp_labels(
    screen: &OpenScreen,
    part: &mut DrawList,
    session: &GameSession,
) {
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

pub(super) fn append_f3_identity(screen: &OpenScreen, part: &mut DrawList, session: &GameSession) {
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

pub(super) fn append_f3_elements(screen: &OpenScreen, part: &mut DrawList, session: &GameSession) {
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
