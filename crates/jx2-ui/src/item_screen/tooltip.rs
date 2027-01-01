use crate::geometry::{PointI, RectI};
use crate::render::draw_list::{append_solid_box, DrawItem, DrawList, UiTextCmd};
use crate::tree::WidgetId;
#[cfg(test)]
use crate::widgets::tooltip::measure_tooltip_size;
use crate::widgets::tooltip::{place_tooltip, TOOLTIP_PADDING_X, TOOLTIP_PADDING_Y};
use crate::widgets::TextMetrics;
use jx2_app::GameSession;
use jx2_item::{
    evaluate_item_permissions, resolve_item_attributes, BookAppendixCatalog, BookItemDetails,
    DurabilityCondition, EnhanceCatalog, EquipEligibilityContext, ItemAffixState,
    ItemAttributeContext, ItemAttributeTables, ItemCatalog, ItemDurability, ItemInstance, ItemKey,
    ItemPermissionContext, ItemPermissionState, ItemTemplate, ResolvedItemAttributes,
};
use std::sync::Arc;

pub(super) const TOOLTIP_FONT: u16 = 12;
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
pub(super) fn place_tooltip_clamped(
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
const TOOLTIP_COLOR_RED1: [u8; 3] = [255, 170, 144];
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
    let is_book = input.key.genre == 0 && matches!(input.key.detail, 0x6b | 0x70);
    let mut lines = Vec::new();
    append_title(&mut lines, input, enhance);
    if is_book {
        append_book_header(&mut lines, input);
    }
    append_base_stats(&mut lines, input, resolved.as_ref());
    append_requirements(&mut lines, input);
    if is_book {
        append_book_mastery(&mut lines, input);
    }
    if let Some(resolved) = resolved {
        append_affixes_and_suit(&mut lines, input, resolved);
    }
    append_description_permissions_and_price(&mut lines, input);
    lines
}
fn append_title(lines: &mut Vec<TooltipLine>, input: &ItemTooltipInput<'_>, enhance: Option<u8>) {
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
    lines.push(TooltipLine::solid(title, title_color));
}
fn append_book_header(lines: &mut Vec<TooltipLine>, input: &ItemTooltipInput<'_>) {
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
fn append_base_stats(
    lines: &mut Vec<TooltipLine>,
    input: &ItemTooltipInput<'_>,
    resolved: Option<&ResolvedItemAttributes>,
) {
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

    if let (Some(inst), Some(res)) = (input.instance, resolved) {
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
}
fn append_requirements(lines: &mut Vec<TooltipLine>, input: &ItemTooltipInput<'_>) {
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
}
fn append_book_mastery(lines: &mut Vec<TooltipLine>, input: &ItemTooltipInput<'_>) {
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

fn format_item_expiry_utc(ts: u32) -> Option<String> {
    if ts == 0 || ts > i32::MAX as u32 {
        return None;
    }

    // Howard Hinnant's civil_from_days uses a March-based Gregorian year.
    let days = ts / 86_400 + 719_468;
    let era = days / 146_097;
    let day_of_era = days % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * march_month + 2) / 5 + 1;
    let month = if march_month < 10 {
        march_month + 3
    } else {
        march_month - 9
    };
    let year = year_of_era + era * 400 + u32::from(month <= 2);
    let hour = ts % 86_400 / 3_600;

    Some(format!("Có hiệu lực đến {year}-{month}-{day} {hour} giờ"))
}

fn append_affixes_and_suit(
    lines: &mut Vec<TooltipLine>,
    input: &ItemTooltipInput<'_>,
    resolved: ResolvedItemAttributes,
) {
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
        // Stage 1 Meta expiry branch (z_unpacked.exe 0x004b72f2..0x004b73b7, 0x9130a8).
        if let Some(text) = resolved.expire_time.and_then(format_item_expiry_utc) {
            lines.push(TooltipLine::solid(text, TOOLTIP_COLOR_RED1));
        }
    }
}
fn append_description_permissions_and_price(
    lines: &mut Vec<TooltipLine>,
    input: &ItemTooltipInput<'_>,
) {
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
}
