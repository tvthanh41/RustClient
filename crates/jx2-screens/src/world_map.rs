use std::collections::{BTreeMap, HashMap};

use jx2_app::GameSession;
use jx2_nav::{
    MapSearchEntry, MapTrafficEntry, MapTrafficKind, NpcSearchEntry, WorldSearchCatalog,
};
use jx2_ui::{
    list_spec, DrawItem, DrawList, LayoutDoc, ListModel, OpenScreen, PointI, RawValue, RectI,
    SpriteKey, UiQuad, UiTextCmd, WidgetFlags, WidgetId, WndClass,
};
use jx2_world::WorldMpsCoord;

use crate::host::ui_helpers::{set_edit_text, set_widget_visible};
use crate::minimap::{
    hide_exact_case_widgets, hide_widget, minimap_jpg_mps_bounds, radar_splice_index,
    reparent_unlinked_to_root, set_widget_button, splice_draw_list, strip_missing_sprites,
    RadarMapOverlay, SCRIPT_MINIMAP_DES_POS, SCRIPT_MINIMAP_FLAG, SCRIPT_MINIMAP_PAN,
    SCRIPT_WORLD_MAP_OPEN,
};

pub const LEGACY_REGIONAL_MAP_HASH: u32 = 0x7d4f_1e51;
pub const LEGACY_WORLD_MAP_HASH: u32 = 0xbeade0c7;
pub const LEGACY_INPUT_POS_HASH: u32 = 0xbbf5_75a6;
pub(crate) const SCRIPT_INPUT_POS_OK: &str = "InputPosConfirm()";
pub(crate) const SCRIPT_MINIMAP_SMALL: &str = "MinimapSmall()";
pub(crate) const SCRIPT_WORLD_MAP_CLOSE: &str = "WorldMapClose()";
pub(crate) const SCRIPT_REGIONAL_PAN_UP: &str = "RegionalMapPanUp()";
pub(crate) const SCRIPT_REGIONAL_PAN_DOWN: &str = "RegionalMapPanDown()";
pub(crate) const SCRIPT_REGIONAL_PAN_LEFT: &str = "RegionalMapPanLeft()";
pub(crate) const SCRIPT_REGIONAL_PAN_RIGHT: &str = "RegionalMapPanRight()";
pub(crate) const SCRIPT_WORLD_MAP_INPUT_POS: &str = "WorldMapInputPos()";
pub(crate) const SCRIPT_WORLD_MAP_OPTIONS: &str = "WorldMapToggleOptions()";
pub(crate) const SCRIPT_WORLD_MAP_OPTION_1: &str = "WorldMapOption1()";
pub(crate) const SCRIPT_WORLD_MAP_OPTION_2: &str = "WorldMapOption2()";
pub(crate) const SCRIPT_WORLD_MAP_OPTION_3: &str = "WorldMapOption3()";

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
        ("btnExpandMap", SCRIPT_MINIMAP_PAN),
    ] {
        set_widget_button(screen, btn, Some(script));
    }
    hide_exact_case_widgets(screen, "BtnFlag");
    for hidden in [
        "ImgPosBar",
        "ImgHideBtnBar",
        "btnLargeMap",
        "Arrow",
        "ArrowSpeed",
        "txtTime",
    ] {
        hide_widget(screen, hidden);
    }
    set_widget_visible(screen, "btnExpandMap", false);
    strip_missing_sprites(screen, sprite_exists);
}

/// Normalizes `KUiWorldmap` (`0xbeade0c7`) and places controls whose INI omits `Left`/`Top` (`U-1`).
pub(crate) fn prepare_legacy_world_map_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_WORLD_MAP_HASH;
    reparent_unlinked_to_root(&mut doc, "WorldMap");
    let defaults: &[(&str, i32, i32, i32, i32)] = &[
        ("BtnInputPos", 176, 5, 19, 19),
        ("BtnOptions", 198, 5, 19, 19),
        ("ShadowOptions", 198, 26, 120, 66),
        ("TxtAlert", 224, 7, 260, 14),
        ("BtnOption1", 202, 30, 16, 16),
        ("TxtOption1", 222, 30, 92, 16),
        ("BtnOption2", 202, 50, 16, 16),
        ("TxtOption2", 222, 50, 92, 16),
        ("BtnOption3", 202, 70, 16, 16),
        ("TxtOption3", 222, 70, 92, 16),
    ];
    for sec in &mut doc.sections {
        let Some(&(_, l, t, w, h)) = defaults.iter().find(|d| sec.name.eq_ignore_ascii_case(d.0))
        else {
            continue;
        };
        if sec.explicit.contains("Left") || sec.explicit.contains("Top") {
            continue;
        }
        for (k, v) in [("Left", l), ("Top", t), ("Width", w), ("Height", h)] {
            let raw = RawValue::raw(v.to_string().into_bytes());
            sec.explicit.insert(k, raw.clone());
            if let Some(res) = sec.resolved.as_mut() {
                res.insert(k, raw);
            }
        }
    }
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
    set_widget_button(screen, "BtnOptions", Some(SCRIPT_WORLD_MAP_OPTIONS));
    set_widget_button(screen, "BtnOption1", Some(SCRIPT_WORLD_MAP_OPTION_1));
    set_widget_button(screen, "BtnOption2", Some(SCRIPT_WORLD_MAP_OPTION_2));
    set_widget_button(screen, "BtnOption3", Some(SCRIPT_WORLD_MAP_OPTION_3));
    for edit_name in ["MapEdit", "NpcEdit"] {
        if let Some(id) = screen.tree.find(edit_name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndEdit;
                w.flags.insert(WidgetFlags::INTERACTIVE);
                w.flags.remove(WidgetFlags::HIDDEN | WidgetFlags::DUMMY);
            }
        }
    }
    for list_name in ["MapList", "NpcList"] {
        if let Some(id) = screen.tree.find(list_name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndList;
                w.flags.insert(WidgetFlags::INTERACTIVE);
                w.flags.remove(WidgetFlags::DUMMY);
            }
        }
    }
    for hidden in [
        "ShadowOptions",
        "TxtOption1",
        "TxtOption2",
        "TxtOption3",
        "TxtAlert",
        "MapShadow",
        "NpcShadow",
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
    for name in [
        "BtnOption1",
        "BtnOption2",
        "BtnOption3",
        "MapList",
        "NpcList",
    ] {
        set_widget_visible(screen, name, false);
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
#[cfg(test)]
pub(crate) fn parse_world_map_links_ini(bytes: &[u8]) -> Vec<WorldMapHotspot> {
    parse_all_map_links_ini(bytes)
        .remove(&0)
        .unwrap_or_default()
}

/// Parses clickable hotspots for a specific regional map section (`[<map_id>]`) in `\settings\map_links.ini`.
#[cfg(test)]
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

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct InputPosModalState {
    pub open: bool,
    pub map_id: u16,
    pub x_text: String,
    pub y_text: String,
}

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

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct WorldMapSearchState {
    pub map_query: String,
    pub npc_query: String,
    pub selected_map_id: Option<u16>,
    pub options_open: bool,
    pub show_map_results: bool,
    pub show_npc_results: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WorldMapSearchPick {
    Map,
    Npc { map_id: u16, mps: WorldMpsCoord },
}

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

    /// Converts `npc_search.ini` global grid cell `(x, y)` to MPS `(x * 32, y * 32)` (`0x711f02..0x711f41`).
    pub(crate) fn npc_target_mps(entry: &NpcSearchEntry) -> Option<WorldMpsCoord> {
        Some(WorldMpsCoord::new_2d(
            entry.cell.0.checked_mul(32)?,
            entry.cell.1.checked_mul(32)?,
        ))
    }

    pub(crate) fn toggle_options(&mut self) {
        self.options_open = !self.options_open;
        if self.options_open {
            self.show_map_results = false;
            self.show_npc_results = false;
        }
    }
}

fn populate_search_list(screen: &mut OpenScreen, name: &str, items: Vec<String>) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    let Some((spec, h)) = screen
        .tree
        .widget(id)
        .and_then(|w| list_spec(w).map(|s| (s, w.absolute.height.max(1))))
    else {
        return;
    };
    if let Some(m) = screen.tree.list_model_mut(id) {
        if m.items != items {
            m.items = items;
            m.refresh_range(h);
        }
    } else {
        screen.set_list_model(id, ListModel::new(spec, items, h));
    }
}

/// Syncs `MapEdit`/`NpcEdit`, populates `MapList`/`NpcList`, and enforces mutually exclusive dropdowns (`0x70eb48..0x70ed7d`).
pub(crate) fn sync_world_map_search_widgets(
    screen: &mut OpenScreen,
    state: &WorldMapSearchState,
    catalog: &WorldSearchCatalog,
) {
    if screen.hash != LEGACY_WORLD_MAP_HASH {
        return;
    }
    set_edit_text(screen, "MapEdit", &state.map_query);
    set_edit_text(screen, "NpcEdit", &state.npc_query);
    populate_search_list(
        screen,
        "MapList",
        state
            .filter_maps(catalog)
            .into_iter()
            .map(|m| m.name.clone())
            .collect(),
    );
    populate_search_list(
        screen,
        "NpcList",
        state
            .filter_npcs(catalog)
            .into_iter()
            .map(|n| n.name.clone())
            .collect(),
    );
    let show_npc = state.show_npc_results && !state.show_map_results;
    set_widget_visible(screen, "MapList", state.show_map_results);
    set_widget_visible(screen, "MapShadow", state.show_map_results);
    set_widget_visible(screen, "NpcList", show_npc);
    set_widget_visible(screen, "NpcShadow", show_npc);
    for w in [
        "ShadowOptions",
        "BtnOption1",
        "BtnOption2",
        "BtnOption3",
        "TxtOption1",
        "TxtOption2",
        "TxtOption3",
    ] {
        set_widget_visible(screen, w, state.options_open);
    }
}

/// Pulls `MapEdit`/`NpcEdit` text changes into `WorldMapSearchState`.
pub(crate) fn poll_world_map_search_edits(
    screen: &OpenScreen,
    state: &mut WorldMapSearchState,
) -> bool {
    if screen.hash != LEGACY_WORLD_MAP_HASH {
        return false;
    }
    let mut changed = false;
    for (name, is_map) in [("MapEdit", true), ("NpcEdit", false)] {
        let Some(id) = screen.tree.find(name) else {
            continue;
        };
        let val = screen.edit_value(id);
        let cur = if is_map {
            &mut state.map_query
        } else {
            &mut state.npc_query
        };
        if val != *cur {
            *cur = val;
            state.show_map_results = is_map && !state.map_query.trim().is_empty();
            state.show_npc_results = !is_map && !state.npc_query.trim().is_empty();
            state.options_open = false;
            changed = true;
        }
    }
    changed
}

/// Hit-tests visible `MapList`/`NpcList` rows on `0xbeade0c7` (`0x711f02..0x711f41`).
pub(crate) fn handle_world_map_search_click(
    screen: &OpenScreen,
    pointer: PointI,
    state: &mut WorldMapSearchState,
    catalog: &WorldSearchCatalog,
) -> Option<WorldMapSearchPick> {
    if screen.hash != LEGACY_WORLD_MAP_HASH {
        return None;
    }
    let hit_row = |name: &str| -> Option<usize> {
        let id = screen.tree.find(name)?;
        let w = screen.tree.widget(id)?;
        if w.flags.contains(WidgetFlags::HIDDEN) || !w.absolute.contains(pointer) {
            return None;
        }
        screen
            .tree
            .list_model(id)?
            .visible_rows(w.absolute)
            .into_iter()
            .find(|r| r.rect.contains(pointer))
            .map(|r| r.index)
    };
    if let Some(idx) = state.show_map_results.then(|| hit_row("MapList")).flatten() {
        let entry = *state.filter_maps(catalog).get(idx)?;
        state.selected_map_id = Some(entry.map_id);
        state.map_query = entry.name.clone();
        state.show_map_results = false;
        return Some(WorldMapSearchPick::Map);
    }
    if let Some(idx) = state.show_npc_results.then(|| hit_row("NpcList")).flatten() {
        let entry = *state.filter_npcs(catalog).get(idx)?;
        let mps = WorldMapSearchState::npc_target_mps(entry)?;
        state.npc_query = entry.name.clone();
        state.show_npc_results = false;
        return Some(WorldMapSearchPick::Npc {
            map_id: entry.map_id,
            mps,
        });
    }
    None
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
                WndClass::WndButton
                    | WndClass::WndLabeledBtn
                    | WndClass::WndLabeledButton
                    | WndClass::WndEdit
                    | WndClass::WndList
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

const PORTAL_TINT: [u8; 4] = [255, 196, 64, 210];
const HOTSPOT_TINT: [u8; 4] = [255, 214, 102, 120];
const SPRITE_FALLBACK_TINT: [u8; 4] = [110, 214, 255, 220];
const LABEL_COLOR: [u8; 3] = [255, 240, 180];

pub(crate) fn jpg_px_to_panel(
    panel: RectI,
    jpg_size: (u32, u32),
    px: (i32, i32),
) -> Option<PointI> {
    if panel.is_empty() || jpg_size.0 == 0 || jpg_size.1 == 0 {
        return None;
    }
    let x = panel.x + ((i64::from(px.0) * i64::from(panel.width)) / i64::from(jpg_size.0)) as i32;
    let y = panel.y + ((i64::from(px.1) * i64::from(panel.height)) / i64::from(jpg_size.1)) as i32;
    let pt = PointI::new(x, y);
    panel.contains(pt).then_some(pt)
}

pub(crate) fn jpg_rect_to_panel(panel: RectI, jpg_size: (u32, u32), rect: RectI) -> Option<RectI> {
    if panel.is_empty() || jpg_size.0 == 0 || jpg_size.1 == 0 || rect.is_empty() {
        return None;
    }
    let x = panel.x + ((i64::from(rect.x) * i64::from(panel.width)) / i64::from(jpg_size.0)) as i32;
    let y =
        panel.y + ((i64::from(rect.y) * i64::from(panel.height)) / i64::from(jpg_size.1)) as i32;
    let w =
        (((i64::from(rect.width) * i64::from(panel.width)) / i64::from(jpg_size.0)) as i32).max(6);
    let h = (((i64::from(rect.height) * i64::from(panel.height)) / i64::from(jpg_size.1)) as i32)
        .max(6);
    let mapped = RectI::new(x, y, w, h).intersect(&panel);
    (!mapped.is_empty()).then_some(mapped)
}

fn push_keyed_quad(
    list: &mut DrawList,
    widget: WidgetId,
    dst: RectI,
    panel: RectI,
    key: SpriteKey,
    tint: [u8; 4],
) {
    let dst = dst.intersect(&panel);
    if dst.is_empty() {
        return;
    }
    list.items.push(DrawItem::Quad(UiQuad {
        widget,
        key,
        dst,
        tint,
        scissor: panel,
        stretch: true,
        src: None,
    }));
    list.stats.quads += 1;
}

/// Renders `MapTrafficEntry` (`0x681dcc`, `0x710aec`) and `map_links.ini` hotspots clipped to `panel`.
pub(crate) fn push_traffic_and_hotspots(
    list: &mut DrawList,
    widget: WidgetId,
    panel: RectI,
    traffic: &[MapTrafficEntry],
    hotspots: &[WorldMapHotspot],
    map_point: impl Fn((i32, i32)) -> Option<PointI>,
    map_rect: impl Fn(RectI) -> Option<RectI>,
) {
    for h in hotspots {
        if let Some(dst) = map_rect(h.rect) {
            push_keyed_quad(list, widget, dst, panel, SpriteKey::SOLID, HOTSPOT_TINT);
        }
    }
    for entry in traffic {
        let Some(pt) = map_point(entry.point) else {
            continue;
        };
        match &entry.kind {
            MapTrafficKind::Portal { .. } => push_keyed_quad(
                list,
                widget,
                RectI::new(pt.x - 5, pt.y - 5, 10, 10),
                panel,
                SpriteKey::SOLID,
                PORTAL_TINT,
            ),
            MapTrafficKind::Sprite { path } => {
                let (key, tint) = if path.is_empty() {
                    (SpriteKey::SOLID, SPRITE_FALLBACK_TINT)
                } else {
                    (
                        SpriteKey::new(jx2_vfs::hash_bytes(path.as_bytes()), 0),
                        [255, 255, 255, 255],
                    )
                };
                push_keyed_quad(
                    list,
                    widget,
                    RectI::new(pt.x - 5, pt.y - 5, 10, 10),
                    panel,
                    key,
                    tint,
                );
            }
            MapTrafficKind::Label { content } if !content.is_empty() => {
                list.items.push(DrawItem::Text(UiTextCmd {
                    widget,
                    text: content.as_str().into(),
                    font: 12,
                    color: LABEL_COLOR,
                    border: Some([0, 0, 0]),
                    rect: RectI::new(pt.x - 40, pt.y - 6, 80, 14),
                    h_align: 1,
                    v_align: 1,
                    multiline: false,
                    row_space: 0,
                    scissor: panel,
                }));
                list.stats.texts += 1;
            }
            _ => {}
        }
    }
}

/// Hit-tests regional `map_links.ini` `[<map_id>]` hotspots and `MapTrafficKind::Portal` markers on `0x7d4f1e51`.
pub(crate) fn hit_regional_map_portal(
    panel: RectI,
    jpg_size: (u32, u32),
    hotspots: &[WorldMapHotspot],
    traffic: &[MapTrafficEntry],
    pointer: PointI,
) -> Option<u16> {
    if !panel.contains(pointer) {
        return None;
    }
    if let Some(h) = hotspots
        .iter()
        .find(|h| jpg_rect_to_panel(panel, jpg_size, h.rect).is_some_and(|r| r.contains(pointer)))
    {
        return Some(h.target_map_id);
    }
    traffic.iter().find_map(|e| match &e.kind {
        MapTrafficKind::Portal { target_map_id, .. } => {
            let pt = jpg_px_to_panel(panel, jpg_size, e.point)?;
            RectI::new(pt.x - 6, pt.y - 6, 12, 12)
                .contains(pointer)
                .then_some(*target_map_id)
        }
        _ => None,
    })
}

/// Resolves `KUiWorldmapButton` (`0x70e1a0`) hover tooltip target and map name on `0xbeade0c7`.
pub(crate) fn hit_legacy_world_map_hover_tooltip(
    screen: &OpenScreen,
    hotspots: &[WorldMapHotspot],
    catalog: &WorldSearchCatalog,
    pointer: PointI,
) -> Option<(u16, String)> {
    let target_map_id = hit_legacy_world_map_entry(screen, hotspots, pointer)?;
    let label = catalog
        .map_by_id(target_map_id)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| format!("Map {target_map_id}"));
    Some((target_map_id, label))
}

/// Draws `[0]` hotspots and map-`0` `MapTrafficEntry` markers onto `0xbeade0c7` (`0x710aec`).
pub(crate) fn draw_legacy_world_map_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    hotspots: &[WorldMapHotspot],
    traffic: &[MapTrafficEntry],
) {
    if screen.hash != LEGACY_WORLD_MAP_HASH {
        return;
    }
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) || root.absolute.is_empty() {
        return;
    }
    let origin = root.absolute;
    push_traffic_and_hotspots(
        part,
        WORLD_MAP_DRAW_TAG,
        origin,
        traffic,
        hotspots,
        |p| {
            let pt = PointI::new(origin.x + p.0, origin.y + p.1);
            origin.contains(pt).then_some(pt)
        },
        |r| {
            let m =
                RectI::new(origin.x + r.x, origin.y + r.y, r.width, r.height).intersect(&origin);
            (!m.is_empty()).then_some(m)
        },
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_legacy_regional_map_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    overlay: &WorldMapOverlay,
    session: &GameSession,
    viewport: (i32, i32),
    radar: RadarMapOverlay<'_>,
    traffic: &[MapTrafficEntry],
    hotspots: &[WorldMapHotspot],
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
            let src = if radar.pan_offset_px != (0, 0) {
                let sw = panel.width.min(jpg_w as i32).max(1);
                let sh = panel.height.min(jpg_h as i32).max(1);
                let sx = ((jpg_w as i32 - sw) / 2)
                    .saturating_add(radar.pan_offset_px.0)
                    .clamp(0, jpg_w as i32 - sw);
                let sy = ((jpg_h as i32 - sh) / 2)
                    .saturating_add(radar.pan_offset_px.1)
                    .clamp(0, jpg_h as i32 - sh);
                Some(RectI::new(sx, sy, sw, sh))
            } else {
                None
            };
            radar_overlay.items.push(DrawItem::Quad(UiQuad {
                widget: WORLD_MAP_DRAW_TAG,
                key: SpriteKey::new(jpg_hash, 0),
                dst: panel,
                tint: [255, 255, 255, 255],
                scissor: panel,
                stretch: true,
                src,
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
    if let Some(jpg_size) = radar.jpg_size {
        push_traffic_and_hotspots(
            &mut radar_overlay,
            WORLD_MAP_DRAW_TAG,
            panel,
            traffic,
            hotspots,
            |p| jpg_px_to_panel(panel, jpg_size, p),
            |r| jpg_rect_to_panel(panel, jpg_size, r),
        );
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

/// Normalizes `KUiInputPos` (`\ui\第三版\坐标输入框.ini`, `0xbbf575a6`, `WndProc 0x75b280`):
/// reparents unlinked children to `Main` and gives zero-height `editX`/`editY` a `14`px height.
pub(crate) fn prepare_legacy_input_pos_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_INPUT_POS_HASH;
    reparent_unlinked_to_root(&mut doc, "Main");
    for sec in &mut doc.sections {
        if sec.name.eq_ignore_ascii_case("editX") || sec.name.eq_ignore_ascii_case("editY") {
            let h = RawValue::raw(b"14".to_vec());
            sec.explicit.insert("Height", h.clone());
            if let Some(res) = sec.resolved.as_mut() {
                res.insert("Height", h);
            }
        }
    }
    doc
}

/// Promotes `editX`/`editY` on `0xbbf575a6` from `WndText` to interactive `WndEdit` and binds `btnOk`.
pub(crate) fn bind_legacy_input_pos_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash != LEGACY_INPUT_POS_HASH {
        return;
    }
    for name in ["editX", "editY"] {
        if let Some(w) = screen
            .tree
            .find(name)
            .and_then(|id| screen.tree.widget_mut(id))
        {
            w.class = WndClass::WndEdit;
            w.flags.insert(WidgetFlags::INTERACTIVE);
            w.flags.remove(WidgetFlags::HIDDEN | WidgetFlags::DUMMY);
        }
    }
    set_widget_button(screen, "btnOk", Some(SCRIPT_INPUT_POS_OK));
    strip_missing_sprites(screen, sprite_exists);
}

pub(crate) fn sync_input_pos_widgets(screen: &mut OpenScreen, state: &InputPosModalState) {
    if screen.hash != LEGACY_INPUT_POS_HASH {
        return;
    }
    set_edit_text(screen, "editX", &state.x_text);
    set_edit_text(screen, "editY", &state.y_text);
}

pub(crate) fn poll_input_pos_edits(screen: &OpenScreen, state: &mut InputPosModalState) {
    if screen.hash != LEGACY_INPUT_POS_HASH {
        return;
    }
    if let Some(id) = screen.tree.find("editX") {
        state.x_text = screen.edit_value(id);
    }
    if let Some(id) = screen.tree.find("editY") {
        state.y_text = screen.edit_value(id);
    }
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
        catalog.parse_npc_search_bytes(b"[200]\r\n0cn=Elder\r\n0py=eld\r\n0pos=1447,2800\r\n");
        let search = WorldMapSearchState {
            map_query: "bk".to_string(),
            npc_query: "eld".to_string(),
            selected_map_id: Some(200),
            show_map_results: true,
            ..Default::default()
        };
        assert_eq!(search.filter_maps(&catalog).len(), 1);
        let npcs = search.filter_npcs(&catalog);
        assert_eq!(npcs.len(), 1);
        assert_eq!(
            WorldMapSearchState::npc_target_mps(npcs[0]),
            Some(WorldMpsCoord::new_2d(1447 * 32, 2800 * 32))
        );
        sync_world_map_search_widgets(wm_screen, &search, &catalog);
        assert!(!wm_screen
            .tree
            .widget(wm_screen.tree.find("MapList").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
    }

    #[test]
    fn traffic_hotspots_and_hover_tooltip_helpers_work() {
        let panel = RectI::new(100, 50, 296, 168);
        let jpg_size = (1184, 672);
        let hotspots = [WorldMapHotspot {
            rect: RectI::new(217, 228, 20, 20),
            target_map_id: 301,
        }];
        let traffic = [
            MapTrafficEntry {
                map_id: 300,
                index: 1,
                point: (400, 300),
                kind: MapTrafficKind::Portal {
                    target_point: (10, 20),
                    target_map_id: 302,
                },
            },
            MapTrafficEntry {
                map_id: 300,
                index: 2,
                point: (500, 300),
                kind: MapTrafficKind::Label {
                    content: "Gate".to_string(),
                },
            },
            MapTrafficEntry {
                map_id: 300,
                index: 3,
                point: (600, 300),
                kind: MapTrafficKind::Sprite {
                    path: r"\spr\ui\flag.spr".to_string(),
                },
            },
        ];
        let mut list = DrawList::default();
        push_traffic_and_hotspots(
            &mut list,
            WORLD_MAP_DRAW_TAG,
            panel,
            &traffic,
            &hotspots,
            |p| jpg_px_to_panel(panel, jpg_size, p),
            |r| jpg_rect_to_panel(panel, jpg_size, r),
        );
        assert_eq!(list.stats.quads, 3);
        assert_eq!(list.stats.texts, 1);

        let hotspot_pt = jpg_rect_to_panel(panel, jpg_size, hotspots[0].rect)
            .unwrap()
            .center();
        assert_eq!(
            hit_regional_map_portal(panel, jpg_size, &hotspots, &traffic, hotspot_pt),
            Some(301)
        );
        let portal_pt = jpg_px_to_panel(panel, jpg_size, traffic[0].point).unwrap();
        assert_eq!(
            hit_regional_map_portal(panel, jpg_size, &hotspots, &traffic, portal_pt),
            Some(302)
        );
        assert_eq!(
            hit_regional_map_portal(panel, jpg_size, &hotspots, &traffic, PointI::new(0, 0)),
            None
        );

        let wm_doc = jx2_ui::parse_layout(
            b"[WorldMap]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n\
              [MapEdit]\n._WndType=WndEdit\n._Parent=WorldMap\nLeft=170\nTop=66\nWidth=40\nHeight=19\n",
            LEGACY_WORLD_MAP_HASH,
        );
        let mut wm_shell = jx2_ui::DawnUiShell::new(
            jx2_ui::LayoutLoader::from_docs(vec![wm_doc]),
            (800, 600),
            Box::new(jx2_ui::widgets::MemoryClipboard::default()),
        );
        assert!(wm_shell.open(LEGACY_WORLD_MAP_HASH));
        let wm_screen = &wm_shell.screens()[0];
        let mut catalog = WorldSearchCatalog::default();
        catalog.parse_map_search_bytes(b"[List]\r\n0id=506\r\n0cn=City506\r\n0py=c506\r\n");
        let wm_hotspots = [WorldMapHotspot {
            rect: RectI::new(170, 66, 76, 19),
            target_map_id: 506,
        }];
        // Occluded by MapEdit at (180, 72)
        assert_eq!(
            hit_legacy_world_map_hover_tooltip(
                wm_screen,
                &wm_hotspots,
                &catalog,
                PointI::new(180, 72)
            ),
            None
        );
        // Unoccluded region of hotspot
        assert_eq!(
            hit_legacy_world_map_hover_tooltip(
                wm_screen,
                &wm_hotspots,
                &catalog,
                PointI::new(220, 72)
            ),
            Some((506, "City506".to_string()))
        );
    }

    #[test]
    fn input_pos_layout_prep_and_binding_promote_edits_to_wndedit() {
        let raw = jx2_ui::parse_layout(
            b"[Main]\n._WndType=WndImage\nLeft=676\nTop=170\nWidth=124\nHeight=18\n\
              [editX]\n._WndType=WndText\nLeft=15\nTop=2\nWidth=30\nHeight=0\n\
              [editY]\n._WndType=WndText\nLeft=76\nTop=2\nWidth=30\nHeight=0\n\
              [btnOk]\n._WndType=WndButton\nLeft=103\nTop=1\nWidth=22\nHeight=15\n",
            0x1234_5678,
        );
        let prepared = prepare_legacy_input_pos_layout(&raw);
        assert_eq!(prepared.hash, LEGACY_INPUT_POS_HASH);
        let mut shell = jx2_ui::DawnUiShell::new(
            jx2_ui::LayoutLoader::from_docs(vec![prepared]),
            (800, 600),
            Box::new(jx2_ui::widgets::MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_INPUT_POS_HASH));
        let screen = &mut shell.screens_mut()[0];
        bind_legacy_input_pos_widgets(screen, |_| true);

        for name in ["editX", "editY"] {
            let id = screen.tree.find(name).unwrap();
            let w = screen.tree.widget(id).unwrap();
            assert_eq!(w.class, WndClass::WndEdit);
            assert_eq!(w.absolute.height, 14);
            assert!(w.flags.contains(WidgetFlags::INTERACTIVE));
        }
        let ok_id = screen.tree.find("btnOk").unwrap();
        assert_eq!(
            screen
                .tree
                .widget(ok_id)
                .and_then(|w| w.props.get_text("Script"))
                .as_deref(),
            Some(SCRIPT_INPUT_POS_OK)
        );
    }
}
