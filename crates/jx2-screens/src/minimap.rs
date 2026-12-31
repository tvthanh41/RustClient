use std::fmt::Write as _;

use jx2_app::GameSession;
use jx2_nav::{MapTrafficEntry, MapTrafficKind};
use jx2_render::map_data::WorFile;
use jx2_ui::{
    DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI, SpriteKey, UiQuad,
    UiTextCmd, WidgetFlags, WidgetId, WndClass,
};
use jx2_world::{EntityKey, EntityVisibility, NpcKind, VisibilityOutcome, WorldMpsCoord};

use crate::host::ui_helpers::set_widget_visible;
use crate::world_map::{push_traffic_and_hotspots, WorldMapHotspot};

pub const LEGACY_MINIMAP_HASH: u32 = 0xa1b1_d57c;
pub const LEGACY_TIME_SETTING_INI_HASH: u32 = 0x16b2_be43;
pub(crate) const SCRIPT_MINIMAP_LARGE: &str = "MinimapLarge()";
pub(crate) const SCRIPT_WORLD_MAP_OPEN: &str = "WorldMapOpen()";
pub(crate) const SCRIPT_MINIMAP_FLAG: &str = "MinimapToggleFlag()";
pub(crate) const SCRIPT_MINIMAP_DES_POS: &str = "MinimapToggleDesPos()";
pub(crate) const SCRIPT_MINIMAP_PAN: &str = "MinimapTogglePan()";
pub(crate) const MINIMAP_PAN_STEP_PX: i32 = 8;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct MinimapControlState {
    pub pan_offset_px: (i32, i32),
    pub flag_mode: bool,
    pub pan_enabled: bool,
    pub des_pos_input_open: bool,
    pub flag_mps: Option<(i32, i32)>,
}

impl MinimapControlState {
    pub(crate) fn toggle_flag_mode(&mut self) -> bool {
        self.flag_mode = !self.flag_mode;
        self.flag_mode
    }

    pub(crate) fn toggle_pan(&mut self) -> bool {
        self.pan_enabled = !self.pan_enabled;
        if !self.pan_enabled {
            self.pan_offset_px = (0, 0);
        }
        self.pan_enabled
    }

    pub(crate) fn toggle_des_pos(&mut self) -> bool {
        self.des_pos_input_open = !self.des_pos_input_open;
        self.des_pos_input_open
    }

    pub(crate) fn step_pan(&mut self, dx: i32, dy: i32) {
        self.pan_offset_px.0 = self.pan_offset_px.0.saturating_add(dx);
        self.pan_offset_px.1 = self.pan_offset_px.1.saturating_add(dy);
    }

    pub(crate) fn reset_pan(&mut self) {
        self.pan_offset_px = (0, 0);
    }

    pub(crate) fn set_flag_mps(&mut self, mps: Option<(i32, i32)>) {
        self.flag_mps = mps;
    }
}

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
    pub lt_region: Option<(i32, i32)>,
    pub pan_offset_px: (i32, i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RadarCrop {
    pub src: RectI,
    pub dst: RectI,
}

// See docs/evidence/minimap-origin-mapltregionindex-and-bounds.md
pub(crate) fn minimap_origin_mps(lt_region: Option<(i32, i32)>, wor: &WorFile) -> (f64, f64) {
    let (rx, ry) = lt_region.unwrap_or((wor.rect_left, wor.rect_top));
    (f64::from(rx) * 512.0, f64::from(ry) * 1024.0)
}

pub(crate) fn minimap_jpg_mps_bounds(
    lt_region: Option<(i32, i32)>,
    wor: Option<&WorFile>,
    jpg_size: (u32, u32),
) -> Option<((i32, i32), (i32, i32))> {
    let (rx, ry) = lt_region.or_else(|| wor.map(|w| (w.rect_left, w.rect_top)))?;
    let min_x = rx.checked_mul(jx2_render::coords::REGION_MPS_WIDTH)?;
    let min_y = ry.checked_mul(jx2_render::coords::REGION_MPS_HEIGHT)?;
    let max_x = min_x.checked_add(i32::try_from(jpg_size.0).ok()?.checked_mul(16)?)?;
    let max_y = min_y.checked_add(i32::try_from(jpg_size.1).ok()?.checked_mul(32)?)?;
    (max_x > min_x && max_y > min_y).then_some(((min_x, min_y), (max_x, max_y)))
}

impl RadarCrop {
    pub(crate) fn entity_to_panel(
        &self,
        origin_mps: (f64, f64),
        mps: (f32, f32),
    ) -> Option<PointI> {
        if !mps.0.is_finite() || !mps.1.is_finite() {
            return None;
        }
        let px = ((f64::from(mps.0) - origin_mps.0) * f64::from(MINIMAP_PX_PER_MPS_X)).round();
        let py = ((f64::from(mps.1) - origin_mps.1) * f64::from(MINIMAP_PX_PER_MPS_Y)).round();
        if !px.is_finite()
            || !py.is_finite()
            || px < f64::from(i32::MIN / 2)
            || px > f64::from(i32::MAX / 2)
            || py < f64::from(i32::MIN / 2)
            || py > f64::from(i32::MAX / 2)
        {
            return None;
        }
        Some(PointI::new(
            self.dst.x + px as i32 - self.src.x,
            self.dst.y + py as i32 - self.src.y,
        ))
    }

    pub(crate) fn jpg_px_to_panel(&self, px: (i32, i32)) -> PointI {
        PointI::new(
            self.dst.x + px.0 - self.src.x,
            self.dst.y + px.1 - self.src.y,
        )
    }
}

/// Hit-tests regional `map_links.ini` hotspots and `MapTrafficKind::Portal` markers on `0xa1b1d57c` (`0x681dc0..0x681fa4`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn hit_compact_minimap_portal(
    pointer: PointI,
    panel: RectI,
    local_mps: (f32, f32),
    wor: &WorFile,
    lt_region: Option<(i32, i32)>,
    jpg_size: Option<(u32, u32)>,
    hotspots: &[WorldMapHotspot],
    traffic: &[MapTrafficEntry],
) -> Option<u16> {
    if !panel.contains(pointer) {
        return None;
    }
    let crop = compute_minimap_radar_crop(panel, local_mps, wor, lt_region, jpg_size?)?;
    if let Some(h) = hotspots.iter().find(|h| {
        let r = RectI::new(
            crop.dst.x + h.rect.x - crop.src.x,
            crop.dst.y + h.rect.y - crop.src.y,
            h.rect.width,
            h.rect.height,
        )
        .intersect(&panel);
        !r.is_empty() && r.contains(pointer)
    }) {
        return Some(h.target_map_id);
    }
    traffic.iter().find_map(|e| match &e.kind {
        MapTrafficKind::Portal { target_map_id, .. } => {
            let pt = crop.jpg_px_to_panel(e.point);
            (panel.contains(pt) && RectI::new(pt.x - 6, pt.y - 6, 12, 12).contains(pointer))
                .then_some(*target_map_id)
        }
        _ => None,
    })
}

// See docs/evidence/minimap-origin-mapltregionindex-and-bounds.md
pub(crate) fn compute_minimap_radar_crop(
    panel: RectI,
    local_mps: (f32, f32),
    wor: &WorFile,
    lt_region: Option<(i32, i32)>,
    jpg_size: (u32, u32),
) -> Option<RadarCrop> {
    compute_minimap_radar_crop_with_pan(panel, local_mps, wor, lt_region, jpg_size, (0, 0))
}

/// Computes the minimap JPG crop shifted by `pan_offset_px` (`0x680080`/`0x67ff10`).
pub(crate) fn compute_minimap_radar_crop_with_pan(
    panel: RectI,
    local_mps: (f32, f32),
    wor: &WorFile,
    lt_region: Option<(i32, i32)>,
    jpg_size: (u32, u32),
    pan_offset_px: (i32, i32),
) -> Option<RadarCrop> {
    if panel.is_empty()
        || jpg_size.0 == 0
        || jpg_size.1 == 0
        || !local_mps.0.is_finite()
        || !local_mps.1.is_finite()
    {
        return None;
    }
    let (jpg_w, jpg_h) = (
        i32::try_from(jpg_size.0).ok()?,
        i32::try_from(jpg_size.1).ok()?,
    );
    let (origin_x, origin_y) = minimap_origin_mps(lt_region, wor);
    let px = ((f64::from(local_mps.0) - origin_x) * f64::from(MINIMAP_PX_PER_MPS_X)).round();
    let py = ((f64::from(local_mps.1) - origin_y) * f64::from(MINIMAP_PX_PER_MPS_Y)).round();
    let (lo, hi) = (f64::from(i32::MIN / 2), f64::from(i32::MAX / 2));
    if !px.is_finite() || !py.is_finite() || !(lo..=hi).contains(&px) || !(lo..=hi).contains(&py) {
        return None;
    }
    let (src_x, src_w, dst_x) = if jpg_w >= panel.width {
        (
            (px as i32)
                .saturating_add(pan_offset_px.0)
                .saturating_sub(panel.width / 2)
                .clamp(0, jpg_w - panel.width),
            panel.width,
            panel.x,
        )
    } else {
        (0, jpg_w, panel.x + (panel.width - jpg_w) / 2)
    };
    let (src_y, src_h, dst_y) = if jpg_h >= panel.height {
        (
            (py as i32)
                .saturating_add(pan_offset_px.1)
                .saturating_sub(panel.height / 2)
                .clamp(0, jpg_h - panel.height),
            panel.height,
            panel.y,
        )
    } else {
        (0, jpg_h, panel.y + (panel.height - jpg_h) / 2)
    };
    let (src, dst) = (
        RectI::new(src_x, src_y, src_w, src_h),
        RectI::new(dst_x, dst_y, src_w, src_h).intersect(&panel),
    );
    (!src.is_empty() && !dst.is_empty()).then_some(RadarCrop { src, dst })
}

/// Syncs `txtFlagPos` (`0x6826a9..0x6826e7`) and compact-vs-expanded chrome (`0x67fdd0`) on `0xa1b1d57c`/`0x7d4f1e51`.
pub(crate) fn sync_minimap_control_chrome(
    screen: &mut OpenScreen,
    ctrl: &MinimapControlState,
    has_flag_pos: bool,
) {
    set_widget_visible(screen, "txtFlagPos", ctrl.flag_mode || has_flag_pos);
    set_widget_visible(screen, "btnPandMap", !ctrl.pan_enabled);
    set_widget_visible(screen, "btnExpandMap", ctrl.pan_enabled);
    for btn in ["btnFlag", "btnDesPos", "btnWorldMap"] {
        set_widget_visible(screen, btn, !ctrl.pan_enabled);
    }
    if screen.hash == LEGACY_MINIMAP_HASH {
        set_widget_visible(screen, "btnLargeMap", !ctrl.pan_enabled);
    }
    if screen.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH {
        set_widget_visible(screen, "btnSmallMap", !ctrl.pan_enabled);
    }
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
// See docs/evidence/minimap-origin-mapltregionindex-and-bounds.md
pub(crate) fn screen_to_mps_compact_minimap(
    point: PointI,
    panel: RectI,
    local_mps: (f32, f32),
    wor: &WorFile,
    lt_region: Option<(i32, i32)>,
    jpg_size: Option<(u32, u32)>,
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
    if let Some(size) = jpg_size {
        if let Some(crop) = compute_minimap_radar_crop(panel, local_mps, wor, lt_region, size) {
            if !crop.dst.contains(point) {
                return None;
            }
            let (rx, ry) = lt_region.unwrap_or((wor.rect_left, wor.rect_top));
            let mps_x = (i64::from(rx) * 512 + i64::from(point.x - crop.dst.x + crop.src.x) * 16)
                .clamp(i64::from(min_x), i64::from(max_x)) as i32;
            let mps_y = (i64::from(ry) * 1024 + i64::from(point.y - crop.dst.y + crop.src.y) * 32)
                .clamp(i64::from(min_y), i64::from(max_y)) as i32;
            return Some(WorldMpsCoord::new_2d(mps_x, mps_y));
        }
    }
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
    if !matches!(
        w.class,
        WndClass::WndLabeledBtn | WndClass::WndLabeledButton | WndClass::WndFlashLabeledButton
    ) {
        w.class = WndClass::WndButton;
    }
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
    for (btn, script) in [
        ("btnFlag", SCRIPT_MINIMAP_FLAG),
        ("btnDesPos", SCRIPT_MINIMAP_DES_POS),
        ("btnPandMap", SCRIPT_MINIMAP_PAN),
        ("btnExpandMap", SCRIPT_MINIMAP_PAN),
    ] {
        set_widget_button(screen, btn, Some(script));
    }
    hide_exact_case_widgets(screen, "BtnFlag");
    for hidden in ["ImgPosBar", "ImgHideBtnBar", "Arrow"] {
        hide_widget(screen, hidden);
    }
    set_widget_visible(screen, "btnExpandMap", false);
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

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_legacy_minimap_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    session: &GameSession,
    viewport: (i32, i32),
    radar: RadarMapOverlay<'_>,
    traffic: &[MapTrafficEntry],
    hotspots: &[WorldMapHotspot],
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
    let mut active_crop = None;
    if let (Some(jpg_hash), Some(jpg_size), Some(wor), Some((_, local_mps))) = (
        radar.jpg_hash,
        radar.jpg_size,
        radar.active_wor,
        minimap_player_position(session),
    ) {
        if let Some(crop) = compute_minimap_radar_crop_with_pan(
            panel,
            local_mps,
            wor,
            radar.lt_region,
            jpg_size,
            radar.pan_offset_px,
        ) {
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
            active_crop = Some((crop, minimap_origin_mps(radar.lt_region, wor)));
        }
    }
    if let Some((crop, _)) = active_crop {
        push_traffic_and_hotspots(
            &mut overlay,
            MINIMAP_DRAW_TAG,
            panel,
            traffic,
            hotspots,
            |p| {
                let pt = crop.jpg_px_to_panel(p);
                panel.contains(pt).then_some(pt)
            },
            |r| {
                let m = RectI::new(
                    crop.dst.x + r.x - crop.src.x,
                    crop.dst.y + r.y - crop.src.y,
                    r.width,
                    r.height,
                )
                .intersect(&panel);
                (!m.is_empty()).then_some(m)
            },
        );
    }
    draw_minimap_entities(session, panel, active_crop, &mut overlay);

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
    draw_minimap_entities(session, panel, None, &mut list);
    list
}

fn draw_minimap_entities(
    session: &GameSession,
    panel: RectI,
    active_crop: Option<(RadarCrop, (f64, f64))>,
    list: &mut DrawList,
) {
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
        let Some(point) = (match active_crop {
            Some((crop, origin_mps)) => crop.entity_to_panel(origin_mps, (x, y)),
            None => Some(PointI::from((
                center.x as f32 + (x - local_x) * MINIMAP_PX_PER_MPS_X,
                center.y as f32 + (y - local_y) * MINIMAP_PX_PER_MPS_Y,
            ))),
        }) else {
            continue;
        };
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
    let local_point = match active_crop {
        Some((crop, origin_mps)) => crop
            .entity_to_panel(origin_mps, (local_x, local_y))
            .filter(|p| panel.contains(*p)),
        None => Some(center),
    };
    if let Some(point) = local_point {
        push_quad(
            list,
            MINIMAP_DRAW_TAG,
            RectI::new(point.x - 2, point.y - 2, 5, 5),
            panel,
            [124, 233, 205, 255],
        );
    }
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
            screen_to_mps_compact_minimap(center, panel, local, &wor, None, None),
            Some(WorldMpsCoord::new_2d(local.0 as i32, local.1 as i32))
        );
        assert_eq!(
            screen_to_mps_compact_minimap(
                PointI::new(center.x + 10, center.y - 5),
                panel,
                local,
                &wor,
                None,
                None,
            ),
            Some(WorldMpsCoord::new_2d(
                local.0 as i32 + 160,
                local.1 as i32 - 160,
            ))
        );

        // Near top-left corner: clamp to wor minimum bounds.
        let near_tl = (67.0 * 512.0 + 16.0, 77.0 * 1024.0 + 32.0);
        assert_eq!(
            screen_to_mps_compact_minimap(
                PointI::new(panel.x, panel.y),
                panel,
                near_tl,
                &wor,
                None,
                None,
            ),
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
                None,
                None,
            ),
            Some(WorldMpsCoord::new_2d(106 * 512 - 1, 101 * 1024 - 1))
        );

        // Outside panel or invalid inputs return None.
        assert_eq!(
            screen_to_mps_compact_minimap(
                PointI::new(panel.x - 1, center.y),
                panel,
                local,
                &wor,
                None,
                None,
            ),
            None
        );
        assert_eq!(
            screen_to_mps_compact_minimap(center, RectI::new(0, 0, 0, 0), local, &wor, None, None,),
            None
        );
        assert_eq!(
            screen_to_mps_compact_minimap(center, panel, (f32::NAN, local.1), &wor, None, None),
            None
        );
    }

    #[test]
    fn map_116_lt_region_shifts_crop_origin_by_plus_64_px() {
        let panel = RectI::new(653, 41, 127, 127);
        let wor = test_wor(98, 92, 111, 105);
        let jpg_size = (576, 480);
        // Player at 203/196 => (51968, 100352) MPS.
        let local = (51968.0f32, 100352.0f32);

        let crop_wor = compute_minimap_radar_crop(panel, local, &wor, None, jpg_size)
            .expect("wor fallback crop");
        let crop_ini = compute_minimap_radar_crop(panel, local, &wor, Some((96, 92)), jpg_size)
            .expect("ini lt_region crop");

        assert_eq!(crop_ini.src.x - crop_wor.src.x, 64);
        assert_eq!(crop_ini.src.y, crop_wor.src.y);
        assert_eq!(crop_ini.dst, panel);
        assert_eq!(
            crop_ini.entity_to_panel(minimap_origin_mps(Some((96, 92)), &wor), local),
            Some(PointI::new(
                panel.x + panel.width / 2,
                panel.y + panel.height / 2,
            ))
        );
    }

    #[test]
    fn edge_clamped_entity_projection_round_trips_compact_click() {
        let panel = RectI::new(653, 41, 127, 127);
        let wor = test_wor(98, 92, 111, 105);
        let lt_region = Some((96, 92));
        let jpg_size = (576, 480);
        let origin = minimap_origin_mps(lt_region, &wor);

        // Near top-left of .wor (which is 64px right of JPEG left, 12px below top): Y clamps to 0.
        let tl_player = (98.0 * 512.0 + 160.0, 92.0 * 1024.0 + 12.0 * 32.0);
        let crop_tl = compute_minimap_radar_crop(panel, tl_player, &wor, lt_region, jpg_size)
            .expect("top-left clamped crop");
        assert_eq!(crop_tl.src.y, 0);
        assert_eq!(crop_tl.dst, panel);

        let player_pt = crop_tl
            .entity_to_panel(origin, tl_player)
            .expect("player point");
        assert_eq!(player_pt.y, panel.y + 12);
        assert_eq!(
            screen_to_mps_compact_minimap(
                player_pt,
                panel,
                tl_player,
                &wor,
                lt_region,
                Some(jpg_size)
            ),
            Some(WorldMpsCoord::new_2d(
                tl_player.0 as i32,
                tl_player.1 as i32
            ))
        );

        // Near bottom-right of JPEG: both X and Y clamp to jpg_size - panel.size.
        let br_player = (
            (96 * 512 + (576 - 20) * 16) as f32,
            (92 * 1024 + (480 - 20) * 32) as f32,
        );
        let crop_br = compute_minimap_radar_crop(panel, br_player, &wor, lt_region, jpg_size)
            .expect("bottom-right clamped crop");
        assert_eq!(
            crop_br.src,
            RectI::new(
                576 - panel.width,
                480 - panel.height,
                panel.width,
                panel.height
            )
        );
        assert_eq!(crop_br.dst, panel);
        let br_pt = crop_br
            .entity_to_panel(origin, br_player)
            .expect("br player point");
        assert_eq!(br_pt, PointI::new(panel.right() - 20, panel.bottom() - 20));
        // Clicking an entity inside both the clamped viewport and .wor bounds round-trips exactly.
        let target_mps = ((96 * 512 + 496 * 16) as f32, (92 * 1024 + 440 * 32) as f32);
        let target_pt = crop_br
            .entity_to_panel(origin, target_mps)
            .expect("target point inside clamped viewport");
        assert_eq!(
            screen_to_mps_compact_minimap(
                target_pt,
                panel,
                br_player,
                &wor,
                lt_region,
                Some(jpg_size)
            ),
            Some(WorldMpsCoord::new_2d(
                target_mps.0 as i32,
                target_mps.1 as i32
            ))
        );
    }

    #[test]
    fn small_map_centers_jpg_and_rejects_margin_clicks() {
        let panel = RectI::new(653, 41, 127, 127);
        let wor = test_wor(10, 20, 12, 22);
        let jpg_size = (64, 64);
        let local = ((10 * 512 + 32 * 16) as f32, (20 * 1024 + 32 * 32) as f32);

        let crop = compute_minimap_radar_crop(panel, local, &wor, Some((10, 20)), jpg_size)
            .expect("small map crop");
        assert_eq!(crop.src, RectI::new(0, 0, 64, 64));
        assert_eq!(
            crop.dst,
            RectI::new(
                panel.x + (panel.width - 64) / 2,
                panel.y + (panel.height - 64) / 2,
                64,
                64,
            )
        );

        // Margin click inside panel but outside crop.dst returns None.
        assert_eq!(
            screen_to_mps_compact_minimap(
                PointI::new(panel.x + 2, panel.y + 2),
                panel,
                local,
                &wor,
                Some((10, 20)),
                Some(jpg_size),
            ),
            None
        );
        // Click inside crop.dst maps accurately to world MPS.
        assert_eq!(
            screen_to_mps_compact_minimap(
                PointI::new(crop.dst.x + 32, crop.dst.y + 32),
                panel,
                local,
                &wor,
                Some((10, 20)),
                Some(jpg_size),
            ),
            Some(WorldMpsCoord::new_2d(local.0 as i32, local.1 as i32))
        );
    }

    #[test]
    fn minimap_jpg_mps_bounds_prefers_lt_region_and_falls_back_to_wor() {
        let wor = test_wor(98, 92, 111, 105);
        assert_eq!(
            minimap_jpg_mps_bounds(Some((96, 92)), Some(&wor), (576, 480)),
            Some((
                (96 * 512, 92 * 1024),
                (96 * 512 + 576 * 16, 92 * 1024 + 480 * 32)
            ))
        );
        assert_eq!(
            minimap_jpg_mps_bounds(None, Some(&wor), (576, 480)),
            Some((
                (98 * 512, 92 * 1024),
                (98 * 512 + 576 * 16, 92 * 1024 + 480 * 32)
            ))
        );
        assert_eq!(minimap_jpg_mps_bounds(None, None, (576, 480)), None);
        assert_eq!(
            minimap_jpg_mps_bounds(Some((96, 92)), Some(&wor), (0, 480)),
            None
        );
        assert_eq!(
            minimap_jpg_mps_bounds(Some((96, 92)), Some(&wor), (576, 0)),
            None
        );
    }

    #[test]
    fn legacy_minimap_binds_flag_des_pos_and_pan_scripts() {
        let doc = jx2_ui::parse_layout(
            b"[wndMain]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=200\nHeight=200\n\
              [btnLargeMap]\n._WndType=WndButton\n._Parent=wndMain\n\
              [btnWorldMap]\n._WndType=WndButton\n._Parent=wndMain\n\
              [btnFlag]\n._WndType=WndButton\n._Parent=wndMain\n\
              [btnDesPos]\n._WndType=WndButton\n._Parent=wndMain\n\
              [btnPandMap]\n._WndType=WndButton\n._Parent=wndMain\n",
            LEGACY_MINIMAP_HASH,
        );
        let doc = prepare_legacy_minimap_layout(&doc);
        let mut shell = jx2_ui::DawnUiShell::new(
            jx2_ui::LayoutLoader::from_docs(vec![doc]),
            (800, 600),
            Box::new(jx2_ui::widgets::MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_MINIMAP_HASH));
        let screen = &mut shell.screens_mut()[0];
        bind_legacy_minimap_widgets(screen, |_| true);

        for (name, script) in [
            ("btnFlag", SCRIPT_MINIMAP_FLAG),
            ("btnDesPos", SCRIPT_MINIMAP_DES_POS),
            ("btnPandMap", SCRIPT_MINIMAP_PAN),
        ] {
            let id = screen.tree.find(name).unwrap();
            assert_eq!(
                screen
                    .tree
                    .widget(id)
                    .and_then(|w| w.props.get_text("Script"))
                    .as_deref(),
                Some(script)
            );
        }

        let mut state = MinimapControlState::default();
        assert!(state.toggle_flag_mode());
        state.set_flag_mps(Some((1024, 2048)));
        assert!(state.toggle_des_pos());
        assert!(state.toggle_pan());
        state.step_pan(16, -32);
        assert_eq!(state.pan_offset_px, (16, -32));
        assert!(!state.toggle_pan());
        assert_eq!(state.pan_offset_px, (0, 0));
    }

    #[test]
    fn hit_compact_minimap_portal_matches_hotspot_inside_panel_only() {
        let wor = test_wor(94, 99, 131, 119);
        let panel = RectI::new(600, 20, 180, 140);
        let jpg_size = (1184, 672);
        let local_mps = (52_272.0, 108_672.0);
        let hotspots = [WorldMapHotspot {
            rect: RectI::new(217, 228, 20, 20),
            target_map_id: 301,
        }];
        let crop =
            compute_minimap_radar_crop(panel, local_mps, &wor, Some((94, 99)), jpg_size).unwrap();
        let pt = crop.jpg_px_to_panel((227, 238));
        assert_eq!(
            hit_compact_minimap_portal(
                pt,
                panel,
                local_mps,
                &wor,
                Some((94, 99)),
                Some(jpg_size),
                &hotspots,
                &[]
            ),
            Some(301)
        );
        assert_eq!(
            hit_compact_minimap_portal(
                PointI::new(panel.x - 1, pt.y),
                panel,
                local_mps,
                &wor,
                Some((94, 99)),
                Some(jpg_size),
                &hotspots,
                &[]
            ),
            None
        );
        assert_eq!(
            hit_compact_minimap_portal(
                PointI::new(pt.x + 60, pt.y + 50),
                panel,
                local_mps,
                &wor,
                Some((94, 99)),
                Some(jpg_size),
                &hotspots,
                &[]
            ),
            None
        );
    }

    #[test]
    fn pan_crop_and_minimap_control_chrome_toggle_expected_widgets() {
        let panel = RectI::new(653, 41, 127, 127);
        let wor = test_wor(10, 20, 200, 200);
        let jpg_size = (1184, 672);
        let origin = minimap_origin_mps(None, &wor);
        let local = (
            origin.0 as f32 + 500.0 * 16.0,
            origin.1 as f32 + 500.0 * 32.0,
        );

        let base = compute_minimap_radar_crop_with_pan(panel, local, &wor, None, jpg_size, (0, 0))
            .expect("base crop");
        let shifted =
            compute_minimap_radar_crop_with_pan(panel, local, &wor, None, jpg_size, (8, -8))
                .expect("panned crop");
        assert_eq!(shifted.src.x - base.src.x, 8);
        assert_eq!(shifted.src.y - base.src.y, -8);

        let near_tl = (origin.0 as f32 + 10.0 * 16.0, origin.1 as f32 + 10.0 * 32.0);
        let clamped_lo = compute_minimap_radar_crop_with_pan(
            panel,
            near_tl,
            &wor,
            None,
            jpg_size,
            (-1000, -1000),
        )
        .expect("clamped top-left");
        assert_eq!((clamped_lo.src.x, clamped_lo.src.y), (0, 0));

        let near_br = (
            origin.0 as f32 + 1100.0 * 16.0,
            origin.1 as f32 + 650.0 * 32.0,
        );
        let clamped_hi =
            compute_minimap_radar_crop_with_pan(panel, near_br, &wor, None, jpg_size, (1000, 1000))
                .expect("clamped bottom-right");
        assert_eq!(
            (clamped_hi.src.x, clamped_hi.src.y),
            (
                jpg_size.0 as i32 - panel.width,
                jpg_size.1 as i32 - panel.height
            )
        );

        let doc = jx2_ui::parse_layout(
            b"[wndMain]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=200\nHeight=200\n\
              [txtFlagPos]\n._WndType=WndText\n._Parent=wndMain\n\
              [btnFlag]\n._WndType=WndButton\n._Parent=wndMain\n\
              [btnDesPos]\n._WndType=WndButton\n._Parent=wndMain\n\
              [btnWorldMap]\n._WndType=WndButton\n._Parent=wndMain\n\
              [btnLargeMap]\n._WndType=WndButton\n._Parent=wndMain\n\
              [btnPandMap]\n._WndType=WndButton\n._Parent=wndMain\n\
              [btnExpandMap]\n._WndType=WndButton\n._Parent=wndMain\n",
            LEGACY_MINIMAP_HASH,
        );
        let mut shell = jx2_ui::DawnUiShell::new(
            jx2_ui::LayoutLoader::from_docs(vec![doc]),
            (800, 600),
            Box::new(jx2_ui::widgets::MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_MINIMAP_HASH));
        let screen = &mut shell.screens_mut()[0];
        bind_legacy_minimap_widgets(screen, |_| true);

        let visible = |s: &OpenScreen, name: &str| {
            let id = s.tree.find(name).unwrap();
            !s.tree
                .widget(id)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN)
        };
        let mut ctrl = MinimapControlState::default();
        sync_minimap_control_chrome(screen, &ctrl, false);
        assert!(!visible(screen, "txtFlagPos"));
        assert!(!visible(screen, "btnExpandMap"));
        assert!(visible(screen, "btnPandMap"));

        ctrl.toggle_flag_mode();
        sync_minimap_control_chrome(screen, &ctrl, false);
        assert!(visible(screen, "txtFlagPos"));

        ctrl.toggle_flag_mode();
        sync_minimap_control_chrome(screen, &ctrl, true);
        assert!(visible(screen, "txtFlagPos"));

        ctrl.toggle_pan();
        sync_minimap_control_chrome(screen, &ctrl, false);
        assert!(!visible(screen, "txtFlagPos"));
        assert!(!visible(screen, "btnPandMap"));
        assert!(!visible(screen, "btnFlag"));
        assert!(visible(screen, "btnExpandMap"));
    }
}
