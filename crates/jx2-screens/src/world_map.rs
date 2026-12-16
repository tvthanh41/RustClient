use std::collections::{BTreeMap, HashMap};

use jx2_app::GameSession;
use jx2_nav::{MapSearchEntry, NpcSearchEntry, WorldSearchCatalog};
use jx2_ui::{
    DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RectI, SpriteKey, UiQuad, WidgetFlags,
    WidgetId, WndClass,
};
use jx2_world::WorldMpsCoord;

use crate::host::trade::{set_text_prop, set_widget_visible};
use crate::minimap::{
    hide_exact_case_widgets, hide_widget, minimap_jpg_mps_bounds, radar_splice_index,
    reparent_unlinked_to_root, set_widget_button, splice_draw_list, strip_missing_sprites,
    RadarMapOverlay, SCRIPT_MINIMAP_DES_POS, SCRIPT_MINIMAP_FLAG, SCRIPT_MINIMAP_PAN,
    SCRIPT_WORLD_MAP_OPEN,
};

pub const LEGACY_REGIONAL_MAP_HASH: u32 = 0x7d4f_1e51;
pub const LEGACY_WORLD_MAP_HASH: u32 = 0xbeade0c7;
pub(crate) const SCRIPT_MINIMAP_SMALL: &str = "MinimapSmall()";
pub(crate) const SCRIPT_WORLD_MAP_CLOSE: &str = "WorldMapClose()";
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): route regional arrow pan scripts through ScreenHost.
pub(crate) const SCRIPT_REGIONAL_PAN_UP: &str = "RegionalMapPanUp()";
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): route regional arrow pan scripts through ScreenHost.
pub(crate) const SCRIPT_REGIONAL_PAN_DOWN: &str = "RegionalMapPanDown()";
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): route regional arrow pan scripts through ScreenHost.
pub(crate) const SCRIPT_REGIONAL_PAN_LEFT: &str = "RegionalMapPanLeft()";
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): route regional arrow pan scripts through ScreenHost.
pub(crate) const SCRIPT_REGIONAL_PAN_RIGHT: &str = "RegionalMapPanRight()";
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): route KUiInputPos open script through ScreenHost.
pub(crate) const SCRIPT_WORLD_MAP_INPUT_POS: &str = "WorldMapInputPos()";

const WORLD_MAP_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 2);
const PANEL_TINT: [u8; 4] = [18, 28, 42, 236];
const LOCAL_TINT: [u8; 4] = [124, 233, 205, 255];
const DEST_TINT: [u8; 4] = [255, 214, 102, 255];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WorldMapProjection {
    display: RectI,
    mps_min: (i32, i32),
    mps_max: (i32, i32),
}

impl WorldMapProjection {
    pub(crate) fn new(display: RectI, mps_min: (i32, i32), mps_max: (i32, i32)) -> Option<Self> {
        if display.is_empty() || mps_max.0 <= mps_min.0 || mps_max.1 <= mps_min.1 {
            return None;
        }
        Some(Self {
            display,
            mps_min,
            mps_max,
        })
    }

    pub(crate) fn screen_to_mps(&self, point: PointI) -> Option<(i32, i32)> {
        if !self.display.contains(point) {
            return None;
        }
        let dx = i64::from(point.x - self.display.x);
        let dy = i64::from(point.y - self.display.y);
        let span_x = i64::from(self.mps_max.0) - i64::from(self.mps_min.0);
        let span_y = i64::from(self.mps_max.1) - i64::from(self.mps_min.1);
        let mps_x =
            (i64::from(self.mps_min.0) + dx * span_x / i64::from(self.display.width)) as i32;
        let mps_y =
            (i64::from(self.mps_min.1) + dy * span_y / i64::from(self.display.height)) as i32;
        Some((mps_x, mps_y))
    }

    pub(crate) fn mps_to_screen(&self, mps: (f32, f32)) -> Option<PointI> {
        let span_x = (i64::from(self.mps_max.0) - i64::from(self.mps_min.0)) as f64;
        let span_y = (i64::from(self.mps_max.1) - i64::from(self.mps_min.1)) as f64;
        let px = f64::from(self.display.x)
            + ((f64::from(mps.0) - f64::from(self.mps_min.0)) * f64::from(self.display.width))
                / span_x;
        let py = f64::from(self.display.y)
            + ((f64::from(mps.1) - f64::from(self.mps_min.1)) * f64::from(self.display.height))
                / span_y;
        if !px.is_finite() || !py.is_finite() {
            return None;
        }
        let point = PointI::new(px.round() as i32, py.round() as i32);
        self.display.contains(point).then_some(point)
    }
}

/// Normalizes the legacy TAB regional map layout (`0x7d4f1e51`).
pub(crate) fn prepare_legacy_regional_map_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_REGIONAL_MAP_HASH;
    reparent_unlinked_to_root(&mut doc, "wndMain");
    doc
}

/// Binds interactive buttons and hides collapsed-mode chrome on `0x7d4f1e51`.
pub(crate) fn bind_legacy_regional_map_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash != LEGACY_REGIONAL_MAP_HASH {
        return;
    }
    set_widget_button(screen, "btnSmallMap", Some(SCRIPT_MINIMAP_SMALL));
    set_widget_button(screen, "btnWorldMap", Some(SCRIPT_WORLD_MAP_OPEN));
    for (btn, script) in [
        ("btnArrowUp", SCRIPT_REGIONAL_PAN_UP),
        ("btnArrowDown", SCRIPT_REGIONAL_PAN_DOWN),
        ("btnArrowLeft", SCRIPT_REGIONAL_PAN_LEFT),
        ("btnArrowRight", SCRIPT_REGIONAL_PAN_RIGHT),
        ("btnFlag", SCRIPT_MINIMAP_FLAG),
        ("btnDesPos", SCRIPT_MINIMAP_DES_POS),
        ("btnPandMap", SCRIPT_MINIMAP_PAN),
    ] {
        set_widget_button(screen, btn, Some(script));
    }
    hide_exact_case_widgets(screen, "BtnFlag");
    for hidden in [
        "ImgPosBar",
        "ImgHideBtnBar",
        "btnExpandMap",
        "btnLargeMap",
        "Arrow",
        "ArrowSpeed",
        "txtTime",
    ] {
        hide_widget(screen, hidden);
    }
    strip_missing_sprites(screen, sprite_exists);
}

/// Normalizes the legacy `G` world map layout (`0xbeade0c7`).
pub(crate) fn prepare_legacy_world_map_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_WORLD_MAP_HASH;
    reparent_unlinked_to_root(&mut doc, "WorldMap");
    doc
}

/// Binds world map controls, hides unpositioned template overlays, and guards missing `BtnViewMode_*` `.spr`s.
pub(crate) fn bind_legacy_world_map_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash != LEGACY_WORLD_MAP_HASH {
        return;
    }
    if let Some(root) = screen.tree.widget_mut(screen.root) {
        root.class = WndClass::WndImage;
    }
    set_widget_button(screen, "BtnClose", Some(SCRIPT_WORLD_MAP_CLOSE));
    set_widget_button(screen, "BtnInputPos", Some(SCRIPT_WORLD_MAP_INPUT_POS));
    for edit_name in ["MapEdit", "NpcEdit"] {
        if let Some(id) = screen.tree.find(edit_name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndEdit;
                w.flags.insert(WidgetFlags::INTERACTIVE);
                w.flags.remove(WidgetFlags::HIDDEN | WidgetFlags::DUMMY);
            }
        }
    }
    for hidden in [
        "ShadowOptions",
        "BtnOption1",
        "BtnOption2",
        "BtnOption3",
        "TxtOption1",
        "TxtOption2",
        "TxtOption3",
        "TxtAlert",
        "BtnOptions",
        "MapShadow",
        "MapList",
        "NpcShadow",
        "NpcList",
        "BtnListViewMode_X",
        "BtnListViewMode_List",
        "LocusNameMode_x",
        "LocusViewType",
        "Locus",
        "Sign",
        "InfoText",
        "MapNameText",
        "btnWorldMap",
        "BtnLocusNameMode_x",
        "bianjing",
        "quanzhou",
    ] {
        hide_widget(screen, hidden);
    }
    strip_missing_sprites(screen, sprite_exists);
}

pub(crate) fn legacy_regional_map_rect(screen: &OpenScreen, viewport: (i32, i32)) -> Option<RectI> {
    if screen.hash != LEGACY_REGIONAL_MAP_HASH {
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

#[derive(Debug, Default)]
pub(crate) struct WorldMapOverlay {
    open: bool,
    last_dest_mps: Option<(u16, (i32, i32))>,
}

impl WorldMapOverlay {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    pub(crate) fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub(crate) fn set_last_dest(&mut self, dest: Option<(u16, (i32, i32))>) {
        self.last_dest_mps = dest;
    }

    pub(crate) fn last_dest_mps(&self, current_map_id: u32) -> Option<WorldMpsCoord> {
        self.last_dest_mps.and_then(|(dest_map_id, (x, y))| {
            (u32::from(dest_map_id) == current_map_id).then_some(WorldMpsCoord::new_2d(x, y))
        })
    }

    pub(crate) fn panel_rect(viewport: (i32, i32)) -> RectI {
        let (vw, vh) = viewport;
        let w = vw.saturating_sub(32).clamp(0, 400);
        let h = vh.saturating_sub(32).clamp(0, 200);
        let x = (vw - w) / 2;
        let y = (vh - h) / 2;
        RectI::new(x, y, w, h).intersect(&RectI::new(0, 0, vw.max(0), vh.max(0)))
    }

    pub(crate) fn draw_markers(&self, session: &GameSession, panel: RectI, list: &mut DrawList) {
        let Some(mps_bounds) = session.active_map_mps_bounds() else {
            return;
        };
        self.draw_markers_with_bounds(session, panel, mps_bounds, list);
    }

    pub(crate) fn draw_markers_with_bounds(
        &self,
        session: &GameSession,
        panel: RectI,
        (mps_min, mps_max): ((i32, i32), (i32, i32)),
        list: &mut DrawList,
    ) {
        let Some(proj) = WorldMapProjection::new(panel, mps_min, mps_max) else {
            return;
        };

        if let Some((lx, ly)) = session
            .sim
            .world
            .local_player
            .and_then(|key| session.sim.world.get(key))
            .filter(|entity| entity.region_slot.is_some())
            .and_then(|entity| session.visual_entity_mps(entity.dw_id))
        {
            if let Some(point) = proj.mps_to_screen((lx, ly)) {
                push_quad(
                    list,
                    RectI::new(point.x - 2, point.y - 2, 5, 5),
                    panel,
                    LOCAL_TINT,
                );
            }
        }

        if let Some((dest_map_id, (dx, dy))) = self.last_dest_mps {
            if u32::from(dest_map_id) == session.sim.world.subworld.subworld_id {
                if let Some(point) = proj.mps_to_screen((dx as f32, dy as f32)) {
                    push_quad(
                        list,
                        RectI::new(point.x - 2, point.y - 2, 5, 5),
                        panel,
                        DEST_TINT,
                    );
                }
            }
        }
    }

    pub(crate) fn draw(&self, session: &GameSession, viewport: (i32, i32)) -> DrawList {
        let mut list = DrawList::default();
        if !self.open {
            return list;
        }
        let panel = Self::panel_rect(viewport);
        if panel.is_empty() {
            return list;
        }

        push_quad(&mut list, panel, panel, PANEL_TINT);
        self.draw_markers(session, panel, &mut list);
        list
    }
}

/// Clickable world-map hotspot from `\settings\map_links.ini` `[0]` (`z_unpacked.exe 0x897014..0x897047`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WorldMapHotspot {
    pub rect: RectI,
    pub target_map_id: u16,
}

/// Parses `[0]` world-map clickable hotspots (`<n>_pos`, `<n>_size`, `<n>_target`) from `\settings\map_links.ini`.
pub(crate) fn parse_world_map_links_ini(bytes: &[u8]) -> Vec<WorldMapHotspot> {
    parse_all_map_links_ini(bytes)
        .remove(&0)
        .unwrap_or_default()
}

/// Parses clickable hotspots for a specific regional map section (`[<map_id>]`) in `\settings\map_links.ini`.
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): wire regional map links overlay and clicks in ScreenHost.
pub(crate) fn parse_regional_map_links_ini(bytes: &[u8], map_id: u16) -> Vec<WorldMapHotspot> {
    parse_all_map_links_ini(bytes)
        .remove(&map_id)
        .unwrap_or_default()
}

/// Parses all `[<map_id>]` sections (`[0]` world map + regional map sections) in `\settings\map_links.ini`.
pub(crate) fn parse_all_map_links_ini(bytes: &[u8]) -> BTreeMap<u16, Vec<WorldMapHotspot>> {
    #[derive(Default)]
    struct PartialHotspot {
        pos: Option<(i32, i32)>,
        size: Option<(i32, i32)>,
        target: Option<u16>,
    }

    #[derive(Default)]
    struct SectionBuilder {
        order: Vec<String>,
        entries: HashMap<String, PartialHotspot>,
    }

    let mut current_section: Option<u16> = None;
    let mut sections: BTreeMap<u16, SectionBuilder> = BTreeMap::new();

    for raw_line in bytes.split(|&b| b == b'\n') {
        let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
        let Ok(text) = std::str::from_utf8(line) else {
            continue;
        };
        let trimmed = text.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            current_section = trimmed[1..trimmed.len() - 1].trim().parse::<u16>().ok();
            continue;
        }
        let Some(sec_id) = current_section else {
            continue;
        };
        let Some((raw_key, raw_val)) = trimmed.split_once('=') else {
            continue;
        };
        let key = raw_key.trim();
        let val = raw_val.trim();
        let Some((prefix, suffix)) = key.rsplit_once('_') else {
            continue;
        };
        let prefix = prefix.trim();
        if prefix.is_empty() {
            continue;
        }
        let sec = sections.entry(sec_id).or_default();
        let entry = sec.entries.entry(prefix.to_owned()).or_insert_with(|| {
            sec.order.push(prefix.to_owned());
            PartialHotspot::default()
        });
        if suffix.eq_ignore_ascii_case("pos") {
            if let Some((xs, ys)) = val.split_once(',') {
                if let (Ok(x), Ok(y)) = (xs.trim().parse::<i32>(), ys.trim().parse::<i32>()) {
                    entry.pos = Some((x, y));
                }
            }
        } else if suffix.eq_ignore_ascii_case("size") {
            if let Some((ws, hs)) = val.split_once(',') {
                if let (Ok(w), Ok(h)) = (ws.trim().parse::<i32>(), hs.trim().parse::<i32>()) {
                    entry.size = Some((w, h));
                }
            }
        } else if suffix.eq_ignore_ascii_case("target") {
            if let Ok(target) = val.parse::<u16>() {
                if target > 0 {
                    entry.target = Some(target);
                }
            }
        }
    }

    sections
        .into_iter()
        .map(|(sec_id, sec)| {
            let hotspots = sec
                .order
                .into_iter()
                .filter_map(|prefix| {
                    let p = sec.entries.get(&prefix)?;
                    let (x, y) = p.pos?;
                    let (w, h) = p.size?;
                    let target_map_id = p.target?;
                    (w > 0 && h > 0).then_some(WorldMapHotspot {
                        rect: RectI::new(x, y, w, h),
                        target_map_id,
                    })
                })
                .collect();
            (sec_id, hotspots)
        })
        .collect()
}

#[allow(dead_code)] // TODO(FEAT-23-STAGE2): wire KUiInputPos coordinate prompt state into ScreenHost.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct InputPosModalState {
    pub open: bool,
    pub map_id: u16,
    pub x_text: String,
    pub y_text: String,
}

#[allow(dead_code)] // TODO(FEAT-23-STAGE2): wire KUiInputPos coordinate prompt actions into ScreenHost.
impl InputPosModalState {
    pub(crate) fn open_for_map(&mut self, map_id: u16) {
        self.open = true;
        self.map_id = map_id;
        self.x_text.clear();
        self.y_text.clear();
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
    }

    pub(crate) fn parse_target_mps(&self) -> Option<(u16, WorldMpsCoord)> {
        if self.map_id == 0 {
            return None;
        }
        let x: i32 = self.x_text.trim().parse().ok()?;
        let y: i32 = self.y_text.trim().parse().ok()?;
        if x < 0 || y < 0 {
            return None;
        }
        Some((
            self.map_id,
            WorldMpsCoord::new_2d(x.checked_mul(256)?, y.checked_mul(512)?),
        ))
    }
}

#[allow(dead_code)] // TODO(FEAT-23-STAGE2): wire WorldMapSearchState into ScreenHost world map panel.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct WorldMapSearchState {
    pub map_query: String,
    pub npc_query: String,
    pub selected_map_id: Option<u16>,
}

#[allow(dead_code)] // TODO(FEAT-23-STAGE2): wire WorldMapSearchState filtering and navigation into ScreenHost.
impl WorldMapSearchState {
    pub(crate) fn filter_maps<'a>(
        &self,
        catalog: &'a WorldSearchCatalog,
    ) -> Vec<&'a MapSearchEntry> {
        catalog.search_maps(&self.map_query)
    }

    pub(crate) fn filter_npcs<'a>(
        &self,
        catalog: &'a WorldSearchCatalog,
    ) -> Vec<&'a NpcSearchEntry> {
        catalog.search_npcs(self.selected_map_id, &self.npc_query)
    }

    pub(crate) fn npc_target_mps(entry: &NpcSearchEntry) -> Option<WorldMpsCoord> {
        // `npc_search.ini` stores map cell coordinates (`cell * 32` MPS).
        Some(WorldMpsCoord::new_2d(
            entry.cell.0.checked_mul(32)?,
            entry.cell.1.checked_mul(32)?,
        ))
    }
}

#[allow(dead_code)] // TODO(FEAT-23-STAGE2): sync MapEdit/NpcEdit and MapList/NpcList visibility in ScreenHost.
pub(crate) fn sync_world_map_search_widgets(
    screen: &mut OpenScreen,
    state: &WorldMapSearchState,
    show_map_results: bool,
    show_npc_results: bool,
) {
    if screen.hash != LEGACY_WORLD_MAP_HASH {
        return;
    }
    set_text_prop(screen, "MapEdit", &state.map_query);
    set_text_prop(screen, "NpcEdit", &state.npc_query);
    set_widget_visible(screen, "MapList", show_map_results);
    set_widget_visible(screen, "MapShadow", show_map_results);
    set_widget_visible(screen, "NpcList", show_npc_results);
    set_widget_visible(screen, "NpcShadow", show_npc_results);
}

/// Hit-tests `\settings\map_links.ini` `[0]` hotspots on an open legacy `0xbeade0c7` World Map screen.
pub(crate) fn hit_legacy_world_map_entry(
    screen: &OpenScreen,
    hotspots: &[WorldMapHotspot],
    pointer: PointI,
) -> Option<u16> {
    if screen.hash != LEGACY_WORLD_MAP_HASH {
        return None;
    }
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) || !root.absolute.contains(pointer) {
        return None;
    }
    let hit_button = screen
        .tree
        .hit_test(pointer)
        .and_then(|wid| screen.tree.widget(wid))
        .is_some_and(|w| {
            matches!(
                w.class,
                WndClass::WndButton | WndClass::WndLabeledBtn | WndClass::WndLabeledButton
            )
        });
    if hit_button {
        return None;
    }

    let local = PointI::new(pointer.x - root.absolute.x, pointer.y - root.absolute.y);
    hotspots
        .iter()
        .find(|h| h.rect.contains(local))
        .map(|h| h.target_map_id)
}

pub(crate) fn draw_legacy_regional_map_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    overlay: &WorldMapOverlay,
    session: &GameSession,
    viewport: (i32, i32),
    radar: RadarMapOverlay<'_>,
) {
    let Some(panel) = legacy_regional_map_rect(screen, viewport) else {
        return;
    };

    let mut radar_overlay = DrawList::default();
    let mut jpg_bounds = None;
    if let (Some(jpg_hash), Some((jpg_w, jpg_h)), Some(wor)) =
        (radar.jpg_hash, radar.jpg_size, radar.active_wor)
    {
        if jpg_w > 0 && jpg_h > 0 && wor.region_width() > 0 && wor.region_height() > 0 {
            radar_overlay.items.push(DrawItem::Quad(UiQuad {
                widget: WORLD_MAP_DRAW_TAG,
                key: SpriteKey::new(jpg_hash, 0),
                dst: panel,
                tint: [255, 255, 255, 255],
                scissor: panel,
                stretch: true,
                src: None,
            }));
            radar_overlay.stats.quads += 1;
            jpg_bounds = minimap_jpg_mps_bounds(radar.lt_region, Some(wor), (jpg_w, jpg_h));
        }
    }
    if let Some(bounds) = jpg_bounds {
        overlay.draw_markers_with_bounds(session, panel, bounds, &mut radar_overlay);
    } else {
        overlay.draw_markers(session, panel, &mut radar_overlay);
    }

    if !radar_overlay.is_empty() {
        let splice_idx = radar_splice_index(screen, part);
        splice_draw_list(part, splice_idx, radar_overlay);
    }
}

fn push_quad(list: &mut DrawList, dst: RectI, panel: RectI, tint: [u8; 4]) {
    let dst = dst.intersect(&panel);
    if dst.is_empty() {
        return;
    }
    list.items.push(DrawItem::Quad(UiQuad {
        widget: WORLD_MAP_DRAW_TAG,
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

    #[test]
    fn projection_maps_and_rejects_invalid_inputs() {
        assert!(WorldMapProjection::new(RectI::new(0, 0, 0, 100), (0, 0), (2048, 1024)).is_none());
        assert!(
            WorldMapProjection::new(RectI::new(0, 0, 200, 100), (2048, 0), (2048, 1024)).is_none()
        );
        assert!(
            WorldMapProjection::new(RectI::new(0, 0, 200, 100), (0, 1024), (2048, 1024)).is_none()
        );

        let proj = WorldMapProjection::new(RectI::new(0, 0, 200, 100), (0, 0), (2048, 1024))
            .expect("valid projection");
        assert_eq!(proj.screen_to_mps(PointI::new(50, 25)), Some((512, 256)));
        assert_eq!(proj.screen_to_mps(PointI::new(200, 25)), None);
        assert_eq!(
            proj.mps_to_screen((512.0, 256.0)),
            Some(PointI::new(50, 25))
        );
        assert_eq!(proj.mps_to_screen((2048.0, 256.0)), None);
    }

    #[test]
    fn parses_world_map_links_ini_section_zero_only() {
        let raw = b"[0]\r\n\
            ;Comment\r\n\
            1_pos=170,66\r\n\
            1_size=76,19\r\n\
            1_target=506\r\n\
            2_pos=367,21\r\n\
            2_size=79,21\r\n\
            2_target=600\r\n\
            [100]\r\n\
            1_pos=10,10\r\n\
            1_size=20,20\r\n\
            1_target=999\r\n";
        let hotspots = parse_world_map_links_ini(raw);
        assert_eq!(
            hotspots,
            vec![
                WorldMapHotspot {
                    rect: RectI::new(170, 66, 76, 19),
                    target_map_id: 506,
                },
                WorldMapHotspot {
                    rect: RectI::new(367, 21, 79, 21),
                    target_map_id: 600,
                },
            ]
        );
        assert_eq!(
            parse_regional_map_links_ini(raw, 100),
            vec![WorldMapHotspot {
                rect: RectI::new(10, 10, 20, 20),
                target_map_id: 999,
            }]
        );
        assert_eq!(parse_all_map_links_ini(raw).len(), 2);
    }

    #[test]
    fn regional_and_world_map_bind_controls_and_search_input_pos() {
        let reg_doc = jx2_ui::parse_layout(
            b"[wndMain]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=400\nHeight=400\n\
              [btnSmallMap]\n._WndType=WndButton\n._Parent=wndMain\n\
              [btnWorldMap]\n._WndType=WndButton\n._Parent=wndMain\n\
              [btnArrowUp]\n._WndType=WndButton\n._Parent=wndMain\n\
              [btnArrowDown]\n._WndType=WndButton\n._Parent=wndMain\n\
              [btnArrowLeft]\n._WndType=WndButton\n._Parent=wndMain\n\
              [btnArrowRight]\n._WndType=WndButton\n._Parent=wndMain\n\
              [btnFlag]\n._WndType=WndButton\n._Parent=wndMain\n\
              [btnDesPos]\n._WndType=WndButton\n._Parent=wndMain\n\
              [btnPandMap]\n._WndType=WndButton\n._Parent=wndMain\n",
            LEGACY_REGIONAL_MAP_HASH,
        );
        let reg_doc = prepare_legacy_regional_map_layout(&reg_doc);
        let mut reg_shell = jx2_ui::DawnUiShell::new(
            jx2_ui::LayoutLoader::from_docs(vec![reg_doc]),
            (800, 600),
            Box::new(jx2_ui::widgets::MemoryClipboard::default()),
        );
        assert!(reg_shell.open(LEGACY_REGIONAL_MAP_HASH));
        let reg_screen = &mut reg_shell.screens_mut()[0];
        bind_legacy_regional_map_widgets(reg_screen, |_| true);
        for (name, script) in [
            ("btnArrowUp", SCRIPT_REGIONAL_PAN_UP),
            ("btnArrowDown", SCRIPT_REGIONAL_PAN_DOWN),
            ("btnArrowLeft", SCRIPT_REGIONAL_PAN_LEFT),
            ("btnArrowRight", SCRIPT_REGIONAL_PAN_RIGHT),
            ("btnFlag", SCRIPT_MINIMAP_FLAG),
            ("btnDesPos", SCRIPT_MINIMAP_DES_POS),
            ("btnPandMap", SCRIPT_MINIMAP_PAN),
        ] {
            let id = reg_screen.tree.find(name).unwrap();
            assert_eq!(
                reg_screen
                    .tree
                    .widget(id)
                    .and_then(|w| w.props.get_text("Script"))
                    .as_deref(),
                Some(script)
            );
        }

        let wm_doc = jx2_ui::parse_layout(
            b"[WorldMap]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n\
              [BtnClose]\n._WndType=WndButton\n._Parent=WorldMap\n\
              [BtnInputPos]\n._WndType=WndButton\n._Parent=WorldMap\n\
              [MapEdit]\n._WndType=WndEdit\n._Parent=WorldMap\n\
              [NpcEdit]\n._WndType=WndEdit\n._Parent=WorldMap\n\
              [MapList]\n._WndType=WndList\n._Parent=WorldMap\n\
              [NpcList]\n._WndType=WndList\n._Parent=WorldMap\n",
            LEGACY_WORLD_MAP_HASH,
        );
        let wm_doc = prepare_legacy_world_map_layout(&wm_doc);
        let mut wm_shell = jx2_ui::DawnUiShell::new(
            jx2_ui::LayoutLoader::from_docs(vec![wm_doc]),
            (800, 600),
            Box::new(jx2_ui::widgets::MemoryClipboard::default()),
        );
        assert!(wm_shell.open(LEGACY_WORLD_MAP_HASH));
        let wm_screen = &mut wm_shell.screens_mut()[0];
        bind_legacy_world_map_widgets(wm_screen, |_| true);
        assert_eq!(
            wm_screen
                .tree
                .widget(wm_screen.tree.find("BtnInputPos").unwrap())
                .and_then(|w| w.props.get_text("Script"))
                .as_deref(),
            Some(SCRIPT_WORLD_MAP_INPUT_POS)
        );
        assert!(!wm_screen
            .tree
            .widget(wm_screen.tree.find("MapEdit").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));

        let mut modal = InputPosModalState::default();
        modal.open_for_map(200);
        modal.x_text = "192".to_string();
        modal.y_text = "193".to_string();
        assert_eq!(
            modal.parse_target_mps(),
            Some((200, WorldMpsCoord::new_2d(192 * 256, 193 * 512)))
        );

        let mut catalog = WorldSearchCatalog::default();
        catalog.parse_map_search_bytes(b"[List]\r\n0id=200\r\n0cn=Bien Kinh\r\n0py=bk\r\n");
        catalog.parse_npc_search_bytes(b"[200]\r\n0cn=Elder\r\n0py=eld\r\n0pos=192,193\r\n");
        let search = WorldMapSearchState {
            map_query: "bk".to_string(),
            npc_query: "eld".to_string(),
            selected_map_id: Some(200),
        };
        assert_eq!(search.filter_maps(&catalog).len(), 1);
        let npcs = search.filter_npcs(&catalog);
        assert_eq!(npcs.len(), 1);
        assert_eq!(
            WorldMapSearchState::npc_target_mps(npcs[0]),
            Some(WorldMpsCoord::new_2d(192 * 32, 193 * 32))
        );
        sync_world_map_search_widgets(wm_screen, &search, true, false);
        assert!(!wm_screen
            .tree
            .widget(wm_screen.tree.find("MapList").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
    }
}
