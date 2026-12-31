use std::sync::Arc;

use jx2_app::{GameSession, LifeSkillEntry};
use jx2_item::CraftCatalog;
use jx2_text::layout::{layout, LayoutOptions, TextMeasurer, WrapMode};
use jx2_text::{RichText, TextContext};
use jx2_ui::render::append_solid_box;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    DawnUiShell, DrawItem, DrawList, OpenScreen, RectI, SpriteKey, UiQuad, UiTextCmd, WidgetFlags,
    WidgetId,
};

use super::{
    is_widget_tree_visible, push_skill_cooldown_sweep, LiveSkillRecipeOpen, SkillUiState,
    LEGACY_F5_FRAME_HASH,
};

const GATHER_SKILLS_PER_PAGE: usize = 3;

#[derive(Default)]
pub(crate) struct PartitionedLiveSkills<'a> {
    pub base: Option<&'a LifeSkillEntry>,
    pub production: Option<&'a LifeSkillEntry>,
    pub gather: Vec<&'a LifeSkillEntry>,
}

impl<'a> PartitionedLiveSkills<'a> {
    pub(crate) fn max_page(&self) -> usize {
        self.gather
            .len()
            .div_ceil(GATHER_SKILLS_PER_PAGE)
            .saturating_sub(1)
    }

    fn gather_page(&self, page: usize) -> &[&'a LifeSkillEntry] {
        let start = page.min(self.max_page()) * GATHER_SKILLS_PER_PAGE;
        let end = (start + GATHER_SKILLS_PER_PAGE).min(self.gather.len());
        &self.gather[start..end]
    }
}

pub(crate) fn partition_live_skills<'a>(
    entries: &'a [LifeSkillEntry],
    catalog: Option<&CraftCatalog>,
) -> PartitionedLiveSkills<'a> {
    let mut skills = PartitionedLiveSkills::default();
    for entry in entries {
        match entry.skill_type {
            0 => skills.gather.push(entry),
            1 => {
                let is_base = catalog.map_or(entry.skill_id == 1, |catalog| {
                    catalog
                        .compose_skill(u32::from(entry.skill_id))
                        .is_some_and(|skill| skill.belong == 1)
                });
                let slot = if is_base {
                    &mut skills.base
                } else {
                    &mut skills.production
                };
                slot.get_or_insert(entry);
            }
            _ => {}
        }
    }
    skills
}

/// Resolves F5 Tab 1 recipe buttons for callers without a crafting catalog.
pub fn resolve_live_skill_recipe_open(
    session: &GameSession,
    live_skill_page: usize,
    widget_name: &str,
) -> Option<LiveSkillRecipeOpen> {
    resolve_live_skill_recipe_open_with_catalog(session, live_skill_page, widget_name, None)
}

pub(crate) fn resolve_live_skill_recipe_open_with_catalog(
    session: &GameSession,
    live_skill_page: usize,
    widget_name: &str,
    catalog: Option<&CraftCatalog>,
) -> Option<LiveSkillRecipeOpen> {
    let normalized = widget_name
        .strip_prefix("TabPage_1_")
        .unwrap_or(widget_name);
    let skills = partition_live_skills(session.life_skills(), catalog);
    let entry = if normalized.eq_ignore_ascii_case("btnBaseSkill1") {
        skills.base
    } else {
        let slot = normalized.strip_prefix("btnSkill")?.parse::<usize>().ok()?;
        match slot {
            1 => skills.production,
            2..=4 => skills.gather_page(live_skill_page).get(slot - 2).copied(),
            _ => return None,
        }
    };
    Some(LiveSkillRecipeOpen {
        widget_name: widget_name.to_owned(),
        target_screen: "crafting",
        skill_type: entry.map(|e| e.skill_type),
        skill_id: entry.map(|e| e.skill_id),
        level: entry.map(|e| e.level),
    })
}

pub(super) fn legacy_f5_use_level_label_spec(screen: &OpenScreen) -> (i32, i32, u16, [u8; 3]) {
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
    let multiline = text.contains('\n');
    part.items.push(DrawItem::Text(UiTextCmd {
        widget: wid,
        text: Arc::from(text),
        font,
        color,
        border: Some([0, 0, 0]),
        rect,
        h_align,
        v_align: 1,
        multiline,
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

fn draw_live_skill_icon(ctx: TabDrawCtx<'_>, part: &mut DrawList, button: &str, icon: &str) {
    if icon.is_empty() {
        return;
    }
    let Some(id) = ctx.screen.tree.find(button) else {
        return;
    };
    let Some(widget) = ctx
        .screen
        .tree
        .widget(id)
        .filter(|_| is_widget_tree_visible(&ctx.screen.tree, id))
    else {
        return;
    };
    let bounds = ctx
        .page_rect_and_clip
        .map_or(ctx.viewport_rect, |(_, clip)| clip);
    let scissor = widget.absolute.intersect(&widget.clip).intersect(&bounds);
    if !scissor.is_empty() {
        let path = jx2_render::encode_gbk_bytes(icon);
        draw_sprite_or_solid_box(part, id, widget.absolute, scissor, Some(&path), [255; 4]);
    }
}

pub(super) fn draw_legacy_f5_live_skill_tab(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport_rect: RectI,
    session: &GameSession,
    live_skill_page: usize,
    catalog: Option<&CraftCatalog>,
) {
    let ctx = TabDrawCtx {
        screen,
        viewport_rect,
        page_rect_and_clip: tab_page_rect_and_clip(screen, viewport_rect, 1),
    };
    let skills = partition_live_skills(session.life_skills(), catalog);
    let gather_page = skills.gather_page(live_skill_page);
    let mut empty_widgets = Vec::new();
    if let Some(entry) = skills.base {
        let skill = catalog.and_then(|c| c.compose_skill(u32::from(entry.skill_id)));
        let description = skill.map_or_else(
            || format!("Kỹ năng #1-{}", entry.skill_id),
            |skill| {
                draw_live_skill_icon(ctx, part, "TabPage_1_btnBaseSkill1", &skill.icon);
                if skill.desc.is_empty() {
                    skill.name.clone()
                } else {
                    format!("{}\n{}", skill.name, skill.desc)
                }
            },
        );
        emit_tab_widget_text(
            ctx,
            part,
            "TabPage_1_txtBaseSkillDesc1",
            description,
            0,
            &|rect| rect,
        );
    } else {
        empty_widgets.extend(screen.tree.find("TabPage_1_imgBaseSkill1"));
    }

    let entries = std::iter::once(skills.production)
        .chain((0..GATHER_SKILLS_PER_PAGE).map(|idx| gather_page.get(idx).copied()));
    for (index, entry) in entries.enumerate() {
        let slot = index + 1;
        let progress = format!("TabPage_1_ExpProgress{slot}");
        let Some(entry) = entry else {
            empty_widgets.extend(screen.tree.find(&format!("TabPage_1_imgExpProgress{slot}")));
            empty_widgets.extend(screen.tree.find(&progress));
            continue;
        };
        let id = u32::from(entry.skill_id);
        let level = u16::from(entry.level);
        let (details, up_exp) = match (catalog, entry.skill_type) {
            (Some(catalog), 0) => (
                catalog
                    .gather_skill(id)
                    .map(|skill| (&skill.name, &skill.icon)),
                catalog.gather_up_exp(level),
            ),
            (Some(catalog), _) => (
                catalog
                    .compose_skill(id)
                    .map(|skill| (&skill.name, &skill.icon)),
                catalog.compose_up_exp(level),
            ),
            (None, _) => (None, None),
        };
        let name = details.map_or_else(
            || format!("Kỹ năng #{}-{}", entry.skill_type, entry.skill_id),
            |(name, icon)| {
                draw_live_skill_icon(ctx, part, &format!("TabPage_1_btnSkill{slot}"), icon);
                name.clone()
            },
        );
        let level_text = if entry.max_level == 0 {
            "-/-".to_owned()
        } else {
            format!("{}/{}", entry.level, entry.max_level)
        };
        let (exp_text, ratio) = up_exp.filter(|&exp| exp > 0).map_or_else(
            || (entry.exp.to_string(), 0.0),
            |up_exp| {
                (
                    format!("{}/{up_exp}", entry.exp),
                    entry.exp as f32 / up_exp as f32,
                )
            },
        );
        emit_tab_widget_text(
            ctx,
            part,
            &format!("TabPage_1_txtName{slot}"),
            name,
            0,
            &|abs| RectI::new(abs.x, abs.y, abs.width.max(96), abs.height.max(14)),
        );
        emit_tab_widget_text(
            ctx,
            part,
            &format!("TabPage_1_txtLevel{slot}"),
            level_text,
            1,
            &|abs| RectI::new(abs.x, abs.y, abs.width.max(40), abs.height.max(14)),
        );
        emit_tab_widget_text(
            ctx,
            part,
            &format!("TabPage_1_txtExp{slot}"),
            exp_text,
            1,
            &|abs| RectI::new(abs.x, abs.y, abs.width.max(48), abs.height.max(14)),
        );
        draw_tab_progress_bar(ctx, part, &progress, ratio);
    }
    strip_widgets_from_draw_list(part, &empty_widgets);
}

pub(super) fn book_equip_slot_for_tab(tab: u8) -> Option<u8> {
    match tab {
        2 => Some(11),
        3 => Some(9),
        _ => None,
    }
}

pub(super) fn is_sub_book_article_mode(tab: u8, view: Option<&jx2_app::EquippedBookView>) -> bool {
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

pub(super) fn wrap_sub_book_article_lines(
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

pub(super) fn book_tab_max_scroll(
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

pub(super) fn draw_legacy_f5_book_tab(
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

pub(super) struct MetricsTextMeasurer<'a> {
    pub(super) metrics: &'a dyn TextMetrics,
    pub(super) font: u16,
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
