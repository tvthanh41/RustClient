use jx2_app::GameSession;
use jx2_ui::{
    DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI, SpriteKey, UiQuad,
    UiTextCmd, WidgetFlags, WidgetId, WndClass,
};
use jx2_world::{EntityKey, EntityVisibility, NpcKind, VisibilityOutcome};

pub const LEGACY_MINIMAP_HASH: u32 = 0xa1b1_d57c;
pub(crate) const SCRIPT_MINIMAP_LARGE: &str = "MinimapLarge()";
pub(crate) const SCRIPT_WORLD_MAP_OPEN: &str = "WorldMapOpen()";

const PIXELS_PER_MPS: f32 = 1.0;
const MINIMAP_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 0);
const MAP_BUTTON_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 3);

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
        w.flags.insert(WidgetFlags::HIDDEN);
        w.flags.remove(WidgetFlags::INTERACTIVE);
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
    draw_minimap_entities(session, panel, part);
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
            center.x as f32 + (x - local_x) * PIXELS_PER_MPS,
            center.y as f32 + (y - local_y) * PIXELS_PER_MPS,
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
