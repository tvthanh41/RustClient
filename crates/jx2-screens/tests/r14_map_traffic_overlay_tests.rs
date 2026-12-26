#[allow(dead_code)]
mod economy_legacy_common;

use std::path::Path;
use std::sync::Arc;

use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode;
use jx2_nav::{MapRegionRect, MapTrafficKind, ObstacleGrid, WorldPathGraph};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{S2cSyncWorld, ServerPacket};
use jx2_screens::host::{LEGACY_MINIMAP_HASH, LEGACY_REGIONAL_MAP_HASH, LEGACY_WORLD_MAP_HASH};
use jx2_ui::{DrawItem, DrawList, PointI, RectI, SpriteKey, UiQuad};
use jx2_vfs::{hash_bytes, FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const MAP_300_JPG_SIZE: (i32, i32) = (1184, 672);
const MAP_300_HOTSPOT_RECT: RectI = RectI::new(217, 228, 20, 20);
const MAP_300_PLAYER_MPS: (i32, i32) = (52_272, 108_672);
const WORLD_MAP_DRAW_TAG_INDEX: u32 = u32::MAX;

fn mount_maps_vfs(data_dir: &Path) -> Arc<VirtualFileSystem> {
    let client_root = data_dir.parent().unwrap_or(data_dir);
    let mut vfs = VirtualFileSystem::new(client_root, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak", "maps.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let path = data_dir.join(pak_name);
        if path.is_file() {
            if let Ok(archive) = PakArchive::open(&path) {
                vfs.add_package(archive);
            }
        }
    }
    Arc::new(vfs)
}

fn press_key(
    h: &mut economy_legacy_common::LegacyEconomyHarness,
    code: KeyCode,
    metrics: &jx2_ui::render::FontMetrics,
) {
    h.now_ms += 16;
    let _ = h.host.handle_input(
        &InputEvent::KeyDown {
            code,
            is_repeat: false,
        },
        h.now_ms,
        metrics,
    );
    h.now_ms += 16;
    let _ = h
        .host
        .handle_input(&InputEvent::KeyUp { code }, h.now_ms, metrics);
    h.host.tick(h.now_ms);
}

fn feed_player_on_map_300(h: &mut economy_legacy_common::LegacyEconomyHarness, mps: (i32, i32)) {
    economy_legacy_common::feed_world_s2c(
        &mut h.host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: economy_legacy_common::LOCAL_DW_ID,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 40,
            camp: 1,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 0,
            stat_17: 0,
            stat_19: 0,
            stat_1b: 0,
            stat_1d: 0,
            field_1f: 100,
            life: 100,
            field_27: 0,
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: mps.0,
            map_y: mps.1,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Hero".to_owned(),
            secondary_name: String::new(),
            feature_flags: 0,
            player_word_ee: 0,
            anti_addiction: AntiAddictionState::default(),
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        })),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
}

fn screen_widget_rect(host: &jx2_screens::host::ScreenHost, hash: u32, name: &str) -> RectI {
    let screen = host
        .shell()
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("screen 0x{hash:08x} not open"));
    let id = screen
        .tree
        .find(name)
        .unwrap_or_else(|| panic!("widget {name} missing on 0x{hash:08x}"));
    screen.tree.widget(id).unwrap().absolute
}

fn map_overlay_quads(list: &DrawList, panel: RectI) -> Vec<&UiQuad> {
    list.items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Quad(q)
                if q.widget.index() == WORLD_MAP_DRAW_TAG_INDEX && q.scissor == panel =>
            {
                Some(q)
            }
            _ => None,
        })
        .collect()
}

fn hotspot_pt_from_regional_panel(panel: RectI, rect: RectI) -> PointI {
    let x = panel.x
        + ((i64::from(rect.x) * i64::from(panel.width)) / i64::from(MAP_300_JPG_SIZE.0)) as i32;
    let y = panel.y
        + ((i64::from(rect.y) * i64::from(panel.height)) / i64::from(MAP_300_JPG_SIZE.1)) as i32;
    let w = (((i64::from(rect.width) * i64::from(panel.width)) / i64::from(MAP_300_JPG_SIZE.0))
        as i32)
        .max(6);
    let h = (((i64::from(rect.height) * i64::from(panel.height)) / i64::from(MAP_300_JPG_SIZE.1))
        as i32)
        .max(6);
    RectI::new(x, y, w, h).intersect(&panel).center()
}

#[test]
fn map_traffic_counts_and_regional_overlay_renders_portal_label_sprite() {
    let Some(data_dir) = economy_legacy_common::legacy_data_dir() else {
        eprintln!("skipping real PAK test: legacy data dir missing");
        return;
    };
    let mut h = economy_legacy_common::enter_legacy_economy_world(&data_dir);
    let fonts = h.fonts.clone();
    let metrics = jx2_ui::render::FontMetrics::new(&fonts);

    let (portals, labels, sprites, others) = {
        let catalog = h.host.world_search_catalog().expect("world_search_catalog");
        let (mut p, mut l, mut s, mut o) = (0usize, 0usize, 0usize, 0usize);
        for entry in (0..=u16::MAX).flat_map(|id| catalog.traffic_for_map(id)) {
            match &entry.kind {
                MapTrafficKind::Portal { .. } => p += 1,
                MapTrafficKind::Label { .. } => l += 1,
                MapTrafficKind::Sprite { .. } => s += 1,
                MapTrafficKind::Other { .. } => o += 1,
            }
        }
        (p, l, s, o)
    };
    assert_eq!(portals, 125);
    assert_eq!(labels, 1_225);
    assert_eq!(sprites, 1_191);
    assert_eq!(others, 0);

    let (expected_sprite_hashes, expected_labels): (Vec<u32>, Vec<String>) = {
        let catalog = h.host.world_search_catalog().expect("world_search_catalog");
        let mut sprite_hashes = Vec::new();
        let mut label_texts = Vec::new();
        for entry in catalog.traffic_for_map(300) {
            match &entry.kind {
                MapTrafficKind::Sprite { path } if !path.is_empty() => {
                    sprite_hashes.push(hash_bytes(path.as_bytes()));
                }
                MapTrafficKind::Label { content } if !content.is_empty() => {
                    label_texts.push(content.clone());
                }
                _ => {}
            }
        }
        (sprite_hashes, label_texts)
    };

    let vfs = mount_maps_vfs(&data_dir);
    h.host.set_world_vfs(vfs);
    economy_legacy_common::feed_world_s2c(
        &mut h.host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 300,
            region_id: RegionCoord::new(102, 106).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_player_on_map_300(&mut h, MAP_300_PLAYER_MPS);

    press_key(&mut h, KeyCode::Tab, &metrics);
    let panel = screen_widget_rect(&h.host, LEGACY_REGIONAL_MAP_HASH, "MapRect");
    let list = h.host.draw_list(h.now_ms, &metrics);
    let quads = map_overlay_quads(&list, panel);

    let has_hotspot_quad = quads
        .iter()
        .any(|q| q.key == SpriteKey::SOLID && q.tint == [255, 214, 102, 120]);
    assert!(
        has_hotspot_quad,
        "expected [300] map_links hotspot quad inside MapRect"
    );

    assert!(
        !expected_sprite_hashes.is_empty(),
        "expected [300] to contain Sprite traffic entries with non-empty path"
    );
    let has_sprite_quad = quads
        .iter()
        .any(|q| expected_sprite_hashes.contains(&q.key.hash));
    assert!(
        has_sprite_quad,
        "expected [300] hashed SpriteKey marker quad inside MapRect"
    );

    assert!(
        !expected_labels.is_empty(),
        "expected [300] to contain Label traffic entries with non-empty content"
    );
    let has_label_text = list.items.iter().any(|item| match item {
        DrawItem::Text(t) => {
            t.widget.index() == WORLD_MAP_DRAW_TAG_INDEX
                && t.scissor == panel
                && expected_labels.iter().any(|l| l == t.text.as_ref())
        }
        _ => false,
    });
    assert!(has_label_text, "expected [300] Label text inside MapRect");
}

#[test]
fn regional_and_compact_minimap_portal_click_routes_cross_map_automove() {
    let Some(data_dir) = economy_legacy_common::legacy_data_dir() else {
        eprintln!("skipping real PAK test: legacy data dir missing");
        return;
    };
    let mut h = economy_legacy_common::enter_legacy_economy_world(&data_dir);
    let fonts = h.fonts.clone();
    let metrics = jx2_ui::render::FontMetrics::new(&fonts);

    let vfs = mount_maps_vfs(&data_dir);
    h.host.set_world_vfs(vfs);
    economy_legacy_common::feed_world_s2c(
        &mut h.host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 300,
            region_id: RegionCoord::new(102, 106).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_player_on_map_300(&mut h, MAP_300_PLAYER_MPS);

    let info_tsv = concat!(
        "SourceMapId\tSourceMapString\tTargetMapId\tTargetMapString\tType\tSourceScriptFile\tScrollType\tNpcName_0\tPosition_0\tNpcName_1\tPosition_1\tSelIndexs_0\tSelIndexs_1\tSelIndexs_2\n",
        "300\tMap300\t301\tMap301\t3\t\\script\\trap\\300_to_301.lua\t\t\t1637;3396\t\t\t\t\t\n",
    );
    let graph = WorldPathGraph::parse(info_tsv, None).expect("parse WorldPathGraph");
    {
        let session = h.host.world_session_mut().expect("world session");
        let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(94, 99, 131, 119));
        for rx in 101..=103 {
            for ry in 105..=107 {
                grid.insert_raw_region(RegionCoord::new(rx, ry), [[0u8; 32]; 16]);
            }
        }
        session.sim.world.obstacle_grid = Some(grid);
        session.attach_world_path(graph);
    }

    // 1. Open regional map (Tab) and click [300] 1_pos=217,228 hotspot -> 301.
    press_key(&mut h, KeyCode::Tab, &metrics);
    let reg_panel = screen_widget_rect(&h.host, LEGACY_REGIONAL_MAP_HASH, "MapRect");
    let reg_click = hotspot_pt_from_regional_panel(reg_panel, MAP_300_HOTSPOT_RECT);
    economy_legacy_common::click_point_no_tick(
        &mut h.host,
        reg_click.x,
        reg_click.y,
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(
        h.host
            .world_session_mut()
            .unwrap()
            .auto_move
            .cross_map_plan()
            .and_then(|p| p.expected_next_map_id()),
        Some(301),
        "regional hotspot click should route cross-map auto-move to 301"
    );

    // 2. Cancel automove, close regional map (Tab -> compact minimap visible), re-sync player, click hotspot on compact minimap.
    h.host.world_session_mut().unwrap().cancel_automove();
    press_key(&mut h, KeyCode::Tab, &metrics);
    feed_player_on_map_300(&mut h, MAP_300_PLAYER_MPS);

    let mini_panel = screen_widget_rect(&h.host, LEGACY_MINIMAP_HASH, "MapRect");
    let mini_list = h.host.draw_list(h.now_ms, &metrics);
    let radar_quad = mini_list
        .items
        .iter()
        .find_map(|item| match item {
            DrawItem::Quad(q)
                if q.widget.index() == WORLD_MAP_DRAW_TAG_INDEX
                    && q.scissor == mini_panel
                    && q.src.is_some() =>
            {
                Some(q)
            }
            _ => None,
        })
        .expect("compact minimap radar crop quad");
    let crop_src = radar_quad.src.unwrap();
    let crop_dst = radar_quad.dst;
    let mini_hotspot = RectI::new(
        crop_dst.x + MAP_300_HOTSPOT_RECT.x - crop_src.x,
        crop_dst.y + MAP_300_HOTSPOT_RECT.y - crop_src.y,
        MAP_300_HOTSPOT_RECT.width,
        MAP_300_HOTSPOT_RECT.height,
    )
    .intersect(&mini_panel);
    assert!(
        !mini_hotspot.is_empty(),
        "[300] hotspot should be visible on compact minimap"
    );
    let mini_click = mini_hotspot.center();
    economy_legacy_common::click_point_no_tick(
        &mut h.host,
        mini_click.x,
        mini_click.y,
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(
        h.host
            .world_session_mut()
            .unwrap()
            .auto_move
            .cross_map_plan()
            .and_then(|p| p.expected_next_map_id()),
        Some(301),
        "compact minimap hotspot click should route cross-map auto-move to 301"
    );
}

#[test]
fn world_map_button_hover_tooltip_renders_after_delay_and_clears_on_leave() {
    let Some(data_dir) = economy_legacy_common::legacy_data_dir() else {
        eprintln!("skipping real PAK test: legacy data dir missing");
        return;
    };
    let mut h = economy_legacy_common::enter_legacy_economy_world(&data_dir);
    let fonts = h.fonts.clone();
    let metrics = jx2_ui::render::FontMetrics::new(&fonts);

    let expected_name = h
        .host
        .world_search_catalog()
        .expect("world_search_catalog")
        .map_by_id(506)
        .expect("map 506 in catalog")
        .name
        .clone();

    press_key(&mut h, KeyCode::KeyG, &metrics);
    let root = h
        .host
        .shell()
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == LEGACY_WORLD_MAP_HASH)
        .expect("world map open");
    let root_rect = root.tree.widget(root.root).unwrap().absolute;
    let hover_pt = ((root_rect.x + 208) as f32, (root_rect.y + 75) as f32);

    let t = h.now_ms + 16;
    let _ = h.host.handle_input(
        &InputEvent::MouseMove {
            logical: hover_pt,
            physical: (f64::from(hover_pt.0), f64::from(hover_pt.1)),
        },
        t,
        &metrics,
    );

    let has_tooltip = |list: &DrawList| {
        list.items.iter().any(|item| match item {
            DrawItem::Text(cmd) => cmd.text.as_ref() == expected_name,
            _ => false,
        })
    };

    assert!(
        !has_tooltip(&h.host.draw_list(t, &metrics)),
        "tooltip should not render before hover delay"
    );
    assert!(
        has_tooltip(&h.host.draw_list(t + 600, &metrics)),
        "tooltip for map 506 ({expected_name}) should render after 600ms hover"
    );

    let _ = h.host.handle_input(
        &InputEvent::MouseMove {
            logical: (5.0, 5.0),
            physical: (5.0, 5.0),
        },
        t + 650,
        &metrics,
    );
    assert!(
        !has_tooltip(&h.host.draw_list(t + 650, &metrics)),
        "tooltip should clear after pointer leaves hotspot"
    );
}
