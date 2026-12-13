use std::fmt::Write as _;

use jx2_app::GameSession;
use jx2_render::map_data::WorFile;
use jx2_ui::{
    DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI, SpriteKey, UiQuad,
    UiTextCmd, WidgetFlags, WidgetId, WndClass,
};
use jx2_world::{EntityKey, EntityVisibility, NpcKind, VisibilityOutcome, WorldMpsCoord};

pub const LEGACY_MINIMAP_HASH: u32 = 0xa1b1_d57c;
pub const LEGACY_TIME_SETTING_INI_HASH: u32 = 0x16b2_be43;
pub(crate) const SCRIPT_MINIMAP_LARGE: &str = "MinimapLarge()";
pub(crate) const SCRIPT_WORLD_MAP_OPEN: &str = "WorldMapOpen()";

const DEFAULT_SHICHEN_NAMES: [&str; 12] = [
    "Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi", "Thân", "Dậu", "Tuất", "Hợi",
];

pub(crate) fn default_shichen_names() -> [String; 12] {
    DEFAULT_SHICHEN_NAMES.map(str::to_owned)
}

// See docs/evidence/minimap-radar-and-world-hud-assembly.md Addendum §2.
pub fn parse_shichen_names(bytes: &[u8]) -> [String; 12] {
    for raw_line in bytes.split(|&b| b == b'\n') {
        let line = trim_ascii_whitespace(raw_line);
        if line.is_empty()
            || line[0] == b';'
            || line[0] == b'#'
            || line.starts_with(b"//")
            || (line[0] == b'[' && line[line.len() - 1] == b']')
        {
            continue;
        }
        let Some(eq_pos) = line.iter().position(|&b| b == b'=') else {
            continue;
        };
        let key = trim_ascii_whitespace(&line[..eq_pos]);
        if !key.eq_ignore_ascii_case(b"HourName") {
            continue;
        }
        let val = trim_ascii_whitespace(&line[eq_pos + 1..]);
        let decoded = jx2_text::tcvn3_to_utf8(val);
        let trimmed = decoded.trim().trim_end_matches('/');
        let parts: Vec<String> = trimmed
            .split('/')
            .map(str::trim)
            .map(str::to_owned)
            .collect();
        if parts.len() == 12 && parts.iter().all(|s| !s.is_empty()) {
            if let Ok(arr) = parts.try_into() {
                return arr;
            }
        }
    }
    default_shichen_names()
}

fn trim_ascii_whitespace(mut bytes: &[u8]) -> &[u8] {
    while let Some(&first) = bytes.first() {
        if first.is_ascii_whitespace() {
            bytes = &bytes[1..];
        } else {
            break;
        }
    }
    while let Some(&last) = bytes.last() {
        if last.is_ascii_whitespace() {
            bytes = &bytes[..bytes.len() - 1];
        } else {
            break;
        }
    }
    bytes
}

pub(crate) struct StackStr<const N: usize = 48> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> StackStr<N> {
    pub(crate) const fn new() -> Self {
        Self {
            buf: [0; N],
            len: 0,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.len = 0;
    }

    pub(crate) fn as_str(&self) -> &str {
        std::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

impl<const N: usize> std::fmt::Write for StackStr<N> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let bytes = s.as_bytes();
        let end = self.len.checked_add(bytes.len()).ok_or(std::fmt::Error)?;
        if end > N {
            return Err(std::fmt::Error);
        }
        self.buf[self.len..end].copy_from_slice(bytes);
        self.len = end;
        Ok(())
    }
}

pub(crate) fn set_widget_prop_text_if_changed(
    screen: &mut OpenScreen,
    name: &str,
    key: &str,
    text: &str,
) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    let Some(w) = screen.tree.widget_mut(id) else {
        return;
    };
    if matches!(w.props.get(key), Some(RawValue::Text(existing)) if existing.as_ref() == text) {
        return;
    }
    w.props.insert(key, RawValue::text(text));
}

fn set_widget_text(screen: &mut OpenScreen, name: &str, text: &str) {
    set_widget_prop_text_if_changed(screen, name, "$Text", text);
}

pub fn sync_minimap_widgets(
    screen: &mut OpenScreen,
    map_name: &str,
    player_mps: Option<WorldMpsCoord>,
    flag_mps: Option<WorldMpsCoord>,
    shichen: Option<&str>,
) {
    set_widget_text(screen, "txtSceneName", map_name);

    let mut buf = StackStr::<48>::new();
    let scene_pos = match player_mps {
        Some(mps) => {
            let _ = write!(buf, "{}/{}", mps.x / 256, mps.y / 512);
            buf.as_str()
        }
        None => "-/-",
    };
    set_widget_text(screen, "txtScenePos", scene_pos);

    buf.clear();
    let flag_pos = match flag_mps {
        Some(f) => {
            let _ = write!(buf, "{}/{}", f.x / 256, f.y / 512);
            buf.as_str()
        }
        None => "",
    };
    set_widget_text(screen, "txtFlagPos", flag_pos);

    if let Some(shichen) = shichen {
        set_widget_text(screen, "txtTime", shichen);
    } else {
        hide_widget(screen, "txtTime");
    }
}

// See docs/evidence/minimap-radar-and-world-hud-assembly.md §2.
const MINIMAP_PX_PER_MPS_X: f32 = 1.0 / 16.0;
const MINIMAP_PX_PER_MPS_Y: f32 = 1.0 / 32.0;
const MINIMAP_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 0);
const MAP_BUTTON_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 3);

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct RadarMapOverlay<'a> {
    pub jpg_hash: Option<u32>,
    pub jpg_size: Option<(u32, u32)>,
    pub active_wor: Option<&'a WorFile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RadarCrop {
    pub src: RectI,
    pub dst: RectI,
}

pub(crate) fn compute_minimap_radar_crop(
    panel: RectI,
    local_mps: (f32, f32),
    wor: &WorFile,
    jpg_size: (u32, u32),
) -> Option<RadarCrop> {
    if panel.is_empty()
        || jpg_size.0 == 0
        || jpg_size.1 == 0
        || !local_mps.0.is_finite()
        || !local_mps.1.is_finite()
    {
        return None;
    }
    let jpg_w = i32::try_from(jpg_size.0).ok()?;
    let jpg_h = i32::try_from(jpg_size.1).ok()?;
    let wor_min_x = f64::from(wor.rect_left) * 512.0;
    let wor_min_y = f64::from(wor.rect_top) * 1024.0;
    let player_px_x =
        ((f64::from(local_mps.0) - wor_min_x) * f64::from(MINIMAP_PX_PER_MPS_X)).round();
    let player_px_y =
        ((f64::from(local_mps.1) - wor_min_y) * f64::from(MINIMAP_PX_PER_MPS_Y)).round();
    if !player_px_x.is_finite()
        || !player_px_y.is_finite()
        || player_px_x < f64::from(i32::MIN / 2)
        || player_px_x > f64::from(i32::MAX / 2)
        || player_px_y < f64::from(i32::MIN / 2)
        || player_px_y > f64::from(i32::MAX / 2)
    {
        return None;
    }

    let raw_src_x = (player_px_x as i32).saturating_sub(panel.width / 2);
    let raw_src_y = (player_px_y as i32).saturating_sub(panel.height / 2);
    let raw_src = RectI::new(raw_src_x, raw_src_y, panel.width, panel.height);
    let jpg_bounds = RectI::new(0, 0, jpg_w, jpg_h);
    let src = raw_src.intersect(&jpg_bounds);
    if src.is_empty() {
        return None;
    }

    let dx = src.x.saturating_sub(raw_src.x);
    let dy = src.y.saturating_sub(raw_src.y);
    let dst = RectI::new(
        panel.x.saturating_add(dx),
        panel.y.saturating_add(dy),
        src.width,
        src.height,
    )
    .intersect(&panel);
    if dst.is_empty() {
        return None;
    }
    Some(RadarCrop { src, dst })
}

pub(crate) fn wor_mps_bounds(wor: &WorFile) -> Option<((i32, i32), (i32, i32))> {
    if wor.rect_right < wor.rect_left || wor.rect_bottom < wor.rect_top {
        return None;
    }
    let min_x = wor
        .rect_left
        .checked_mul(jx2_render::coords::REGION_MPS_WIDTH)?;
    let min_y = wor
        .rect_top
        .checked_mul(jx2_render::coords::REGION_MPS_HEIGHT)?;
    let max_x = wor
        .rect_right
        .checked_add(1)?
        .checked_mul(jx2_render::coords::REGION_MPS_WIDTH)?;
    let max_y = wor
        .rect_bottom
        .checked_add(1)?
        .checked_mul(jx2_render::coords::REGION_MPS_HEIGHT)?;
    (max_x > min_x && max_y > min_y).then_some(((min_x, min_y), (max_x, max_y)))
}

/// Converts a click `point` inside compact minimap `MapRect` (`panel`) into world MPS.
// See docs/evidence/minimap-input-and-fullmap-automove.md
pub(crate) fn screen_to_mps_compact_minimap(
    point: PointI,
    panel: RectI,
    local_mps: (f32, f32),
    wor: &WorFile,
) -> Option<WorldMpsCoord> {
    if panel.is_empty()
        || !panel.contains(point)
        || !local_mps.0.is_finite()
        || !local_mps.1.is_finite()
    {
        return None;
    }
    let ((min_x, min_y), (max_x_excl, max_y_excl)) = wor_mps_bounds(wor)?;
    let max_x = max_x_excl.checked_sub(1)?;
    let max_y = max_y_excl.checked_sub(1)?;
    let dx = point.x - (panel.x + panel.width / 2);
    let dy = point.y - (panel.y + panel.height / 2);
    let mps_x = (f64::from(local_mps.0) + f64::from(dx) / f64::from(MINIMAP_PX_PER_MPS_X))
        .round()
        .clamp(f64::from(min_x), f64::from(max_x)) as i32;
    let mps_y = (f64::from(local_mps.1) + f64::from(dy) / f64::from(MINIMAP_PX_PER_MPS_Y))
        .round()
        .clamp(f64::from(min_y), f64::from(max_y)) as i32;
    Some(WorldMpsCoord::new_2d(mps_x, mps_y))
}

pub(crate) fn radar_splice_index(screen: &OpenScreen, part: &DrawList) -> usize {
    let item_widget = |item: &DrawItem| item.widget();
    let matches_any = |wid: WidgetId, targets: &[Option<WidgetId>]| {
        targets.iter().flatten().any(|&target| target == wid)
    };

    let bg_widgets = [screen.tree.find("MapRect"), screen.tree.find("ImgShadow")];
    let text_widgets = [
        screen.tree.find("txtScenePos"),
        screen.tree.find("txtFlagPos"),
    ];

    let after_bg = part
        .items
        .iter()
        .rposition(|item| matches_any(item_widget(item), &bg_widgets))
        .map(|idx| idx + 1);
    let before_text = part
        .items
        .iter()
        .position(|item| matches_any(item_widget(item), &text_widgets));

    match (after_bg, before_text) {
        (Some(bg), Some(text)) => bg.min(text),
        (Some(bg), None) => bg,
        (None, Some(text)) => text,
        (None, None) => 0,
    }
}

pub(crate) fn splice_draw_list(part: &mut DrawList, index: usize, overlay: DrawList) {
    let idx = index.min(part.items.len());
    part.items.splice(idx..idx, overlay.items);
    part.stats.quads += overlay.stats.quads;
    part.stats.texts += overlay.stats.texts;
}

pub(crate) fn reparent_unlinked_to_root(doc: &mut LayoutDoc, root_name: &str) {
    let Some(root_idx) = doc
        .sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(root_name))
        .or(doc.root)
    else {
        return;
    };
    for (idx, sec) in doc.sections.iter_mut().enumerate() {
        if idx == root_idx || sec.parent_index.is_some() {
            continue;
        }
        sec.parent_index = Some(root_idx);
        sec.implicit_parent = false;
    }
    doc.root = Some(root_idx);
}

pub(crate) fn set_widget_button(screen: &mut OpenScreen, name: &str, script: Option<&str>) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    let Some(w) = screen.tree.widget_mut(id) else {
        return;
    };
    w.class = WndClass::WndButton;
    w.flags.insert(WidgetFlags::INTERACTIVE);
    w.flags.remove(WidgetFlags::DUMMY);
    if let Some(script) = script {
        w.props.insert("Script", RawValue::text(script));
    }
}

pub(crate) fn hide_widget(screen: &mut OpenScreen, name: &str) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    if let Some(w) = screen.tree.widget_mut(id) {
        if !w.flags.contains(WidgetFlags::HIDDEN) || w.flags.contains(WidgetFlags::INTERACTIVE) {
            w.flags.insert(WidgetFlags::HIDDEN);
            w.flags.remove(WidgetFlags::INTERACTIVE);
        }
    }
}

pub(crate) fn hide_exact_case_widgets(screen: &mut OpenScreen, exact_name: &str) {
    let ids: Vec<WidgetId> = screen
        .tree
        .arena()
        .iter()
        .filter(|w| w.name.as_ref() == exact_name)
        .map(|w| w.id)
        .collect();
    for id in ids {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.insert(WidgetFlags::HIDDEN);
            w.flags.remove(WidgetFlags::INTERACTIVE);
        }
    }
}

pub(crate) fn strip_missing_sprites(
    screen: &mut OpenScreen,
    mut sprite_exists: impl FnMut(u32) -> bool,
) {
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

/// Normalizes the legacy compact minimap layout (`0xa1b1d57c`).
pub(crate) fn prepare_legacy_minimap_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_MINIMAP_HASH;
    reparent_unlinked_to_root(&mut doc, "wndMain");
    doc
}

/// Binds interactive buttons and hides collapsed-mode chrome on `0xa1b1d57c`.
pub(crate) fn bind_legacy_minimap_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash != LEGACY_MINIMAP_HASH {
        return;
    }
    set_widget_button(screen, "btnLargeMap", Some(SCRIPT_MINIMAP_LARGE));
    set_widget_button(screen, "btnWorldMap", Some(SCRIPT_WORLD_MAP_OPEN));
    for btn in ["btnFlag", "btnDesPos", "btnPandMap"] {
        set_widget_button(screen, btn, None);
    }
    hide_exact_case_widgets(screen, "BtnFlag");
    for hidden in ["ImgPosBar", "ImgHideBtnBar", "btnExpandMap", "Arrow"] {
        hide_widget(screen, hidden);
    }
    strip_missing_sprites(screen, sprite_exists);
}

pub(crate) fn legacy_minimap_map_rect(screen: &OpenScreen, viewport: (i32, i32)) -> Option<RectI> {
    if screen.hash != LEGACY_MINIMAP_HASH {
        return None;
    }
    if screen
        .tree
        .widget(screen.root)
        .is_some_and(|root| root.flags.contains(WidgetFlags::HIDDEN))
    {
        return None;
    }
    let map_id = screen.tree.find("MapRect")?;
    let w = screen.tree.widget(map_id)?;
    if w.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let rect = w
        .absolute
        .intersect(&RectI::new(0, 0, viewport.0.max(0), viewport.1.max(0)));
    (!rect.is_empty()).then_some(rect)
}

pub(crate) fn draw_legacy_minimap_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    session: &GameSession,
    viewport: (i32, i32),
    radar: RadarMapOverlay<'_>,
) {
    if screen
        .tree
        .widget(screen.root)
        .is_some_and(|root| root.flags.contains(WidgetFlags::HIDDEN))
    {
        return;
    }
    let Some(panel) = legacy_minimap_map_rect(screen, viewport) else {
        return;
    };

    let mut overlay = DrawList::default();
    if let (Some(jpg_hash), Some(jpg_size), Some(wor), Some((_, local_mps))) = (
        radar.jpg_hash,
        radar.jpg_size,
        radar.active_wor,
        minimap_player_position(session),
    ) {
        if let Some(crop) = compute_minimap_radar_crop(panel, local_mps, wor, jpg_size) {
            overlay.items.push(DrawItem::Quad(UiQuad {
                widget: MINIMAP_DRAW_TAG,
                key: SpriteKey::new(jpg_hash, 0),
                dst: crop.dst,
                tint: [255, 255, 255, 255],
                scissor: panel,
                stretch: true,
                src: Some(crop.src),
            }));
            overlay.stats.quads += 1;
        }
    }
    draw_minimap_entities(session, panel, &mut overlay);

    if !overlay.is_empty() {
        let splice_idx = radar_splice_index(screen, part);
        splice_draw_list(part, splice_idx, overlay);
    }
}

pub(crate) fn draw_minimap(session: &GameSession, viewport: (i32, i32)) -> DrawList {
    let mut list = DrawList::default();
    if minimap_player_position(session).is_none() {
        return list;
    }
    let (width, height) = viewport;
    let panel = minimap_bounds(viewport).intersect(&RectI::new(0, 0, width, height));
    if panel.is_empty() {
        return list;
    }

    push_quad(&mut list, MINIMAP_DRAW_TAG, panel, panel, [21, 34, 48, 224]);
    draw_minimap_entities(session, panel, &mut list);
    list
}

fn draw_minimap_entities(session: &GameSession, panel: RectI, list: &mut DrawList) {
    let world = &session.sim.world;
    let Some((local_key, (local_x, local_y))) = minimap_player_position(session) else {
        return;
    };
    let center = panel.center();
    for (key, entity) in world.active_entities() {
        if key == local_key
            || !matches!(
                world.evaluate_visibility(key),
                VisibilityOutcome::Decided(EntityVisibility { model: true, .. })
            )
        {
            continue;
        }
        let Some((x, y)) = session.visual_entity_mps(entity.dw_id) else {
            continue;
        };
        let point = PointI::from((
            center.x as f32 + (x - local_x) * MINIMAP_PX_PER_MPS_X,
            center.y as f32 + (y - local_y) * MINIMAP_PX_PER_MPS_Y,
        ));
        if !panel.contains(point) {
            continue;
        }
        let tint = match entity.kind {
            NpcKind::Player => [116, 170, 235, 255],
            NpcKind::Monster | NpcKind::MonsterLow => [247, 162, 107, 255],
            NpcKind::Dialoger => [215, 183, 244, 255],
            _ => [160, 174, 187, 255],
        };
        push_quad(
            list,
            MINIMAP_DRAW_TAG,
            RectI::new(point.x - 1, point.y - 1, 3, 3),
            panel,
            tint,
        );
    }
    push_quad(
        list,
        MINIMAP_DRAW_TAG,
        RectI::new(center.x - 2, center.y - 2, 5, 5),
        panel,
        [124, 233, 205, 255],
    );
}

pub(crate) fn minimap_player_position(session: &GameSession) -> Option<(EntityKey, (f32, f32))> {
    let world = &session.sim.world;
    let key = world.local_player?;
    let player = world.get(key)?;
    player.region_slot?;
    Some((key, session.visual_entity_mps(player.dw_id)?))
}

fn minimap_bounds(viewport: (i32, i32)) -> RectI {
    RectI::new(viewport.0.saturating_sub(116).max(0), 16, 100, 100)
}

pub(crate) fn map_button_rect(session: &GameSession, viewport: (i32, i32)) -> Option<RectI> {
    minimap_player_position(session)?;
    let minimap = minimap_bounds(viewport);
    let rect = RectI::new(minimap.x, minimap.bottom() + 4, minimap.width, 24)
        .intersect(&RectI::new(0, 0, viewport.0, viewport.1));
    (!rect.is_empty()).then_some(rect)
}

pub(crate) fn append_map_button(
    list: &mut DrawList,
    session: &GameSession,
    viewport: (i32, i32),
    map_open: bool,
) {
    let Some(rect) = map_button_rect(session, viewport) else {
        return;
    };
    let tint = if map_open {
        [47, 91, 83, 255]
    } else {
        [34, 52, 68, 240]
    };
    push_quad(list, MAP_BUTTON_DRAW_TAG, rect, rect, tint);
    list.items.push(DrawItem::Text(UiTextCmd {
        widget: MAP_BUTTON_DRAW_TAG,
        text: "Map".into(),
        font: 12,
        color: [255, 255, 255],
        border: None,
        rect,
        h_align: 1,
        v_align: 1,
        multiline: false,
        row_space: 0,
        scissor: rect,
    }));
    list.stats.texts += 1;
}

fn push_quad(list: &mut DrawList, widget: WidgetId, dst: RectI, panel: RectI, tint: [u8; 4]) {
    let dst = dst.intersect(&panel);
    list.items.push(DrawItem::Quad(UiQuad {
        widget,
        key: SpriteKey::SOLID,
        dst,
        tint,
        scissor: panel,
        stretch: true,
        src: None,
    }));
    list.stats.quads += 1;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_wor(left: i32, top: i32, right: i32, bottom: i32) -> WorFile {
        WorFile {
            rect_left: left,
            rect_top: top,
            rect_right: right,
            rect_bottom: bottom,
            is_indoor: false,
            ambient_color: [255, 255, 255, 255],
            wind_speed: [0.0, 0.0, 0.0],
        }
    }

    #[test]
    fn screen_to_mps_compact_minimap_inverts_radar_scale_and_clamps() {
        let panel = RectI::new(653, 41, 127, 127);
        let wor = test_wor(67, 77, 105, 100);
        let local = (67.0 * 512.0 + 400.0 * 16.0, 77.0 * 1024.0 + 300.0 * 32.0);
        let center = PointI::new(panel.x + panel.width / 2, panel.y + panel.height / 2);

        assert_eq!(
            screen_to_mps_compact_minimap(center, panel, local, &wor),
            Some(WorldMpsCoord::new_2d(local.0 as i32, local.1 as i32))
        );
        assert_eq!(
            screen_to_mps_compact_minimap(
                PointI::new(center.x + 10, center.y - 5),
                panel,
                local,
                &wor,
            ),
            Some(WorldMpsCoord::new_2d(
                local.0 as i32 + 160,
                local.1 as i32 - 160,
            ))
        );

        // Near top-left corner: clamp to wor minimum bounds.
        let near_tl = (67.0 * 512.0 + 16.0, 77.0 * 1024.0 + 32.0);
        assert_eq!(
            screen_to_mps_compact_minimap(PointI::new(panel.x, panel.y), panel, near_tl, &wor),
            Some(WorldMpsCoord::new_2d(67 * 512, 77 * 1024))
        );

        // Near bottom-right corner: clamp to wor inclusive maximum bounds.
        let near_br = (106.0 * 512.0 - 16.0, 101.0 * 1024.0 - 32.0);
        assert_eq!(
            screen_to_mps_compact_minimap(
                PointI::new(panel.right() - 1, panel.bottom() - 1),
                panel,
                near_br,
                &wor,
            ),
            Some(WorldMpsCoord::new_2d(106 * 512 - 1, 101 * 1024 - 1))
        );

        // Outside panel or invalid inputs return None.
        assert_eq!(
            screen_to_mps_compact_minimap(PointI::new(panel.x - 1, center.y), panel, local, &wor),
            None
        );
        assert_eq!(
            screen_to_mps_compact_minimap(center, RectI::new(0, 0, 0, 0), local, &wor),
            None
        );
        assert_eq!(
            screen_to_mps_compact_minimap(center, panel, (f32::NAN, local.1), &wor),
            None
        );
    }
}
