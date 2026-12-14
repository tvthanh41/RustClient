use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_nav::{MapRegionRect, ObstacleGrid};
use jx2_protocol::npc::{
    C2sNpcCommandSync, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ClientPacket, ProtocolDispatcher, ServerPacket};
use jx2_render::{GraphicsContext, RenderConfig};
use jx2_screens::host::{
    load_runtime_fonts, open_legacy_sprite_source, parse_shichen_names, ScreenHost,
    LEGACY_CLIENT_PAKS, LEGACY_MINIMAP_HASH, LEGACY_REGIONAL_MAP_HASH,
    LEGACY_TIME_SETTING_INI_HASH,
};
use jx2_ui::render::{
    FontMetrics, PakSpriteSource, SpriteDimensions, SpriteKey, SpriteSource, UiRenderer,
    UiSpriteAtlas, DEFAULT_ATLAS_SIZE,
};
use jx2_ui::widgets::FixedMetrics;
use jx2_ui::{DrawItem, DrawList, PointI, RectI, WidgetFlags, WidgetId};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem, MAGIC_PACK, PAK_HEADER_SIZE};
use jx2_world::{RegionCoord, WorldMpsCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const MAP_100_JPG_HASH: u32 = 0xcef0_e970;
const MAP_200_JPG_HASH: u32 = 0x5456_1714;
const MINIMAP_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 0);
const WORLD_MAP_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 2);

const TEST_MINIMAP_LAYOUT: &[u8] = b"\
[wndMain]\r\n\
._WndType=WndWindow\r\n\
Left=649\r\n\
Top=0\r\n\
Width=150\r\n\
Height=170\r\n\
\r\n\
[ImgShadow]\r\n\
._WndType=WndImage\r\n\
._Parent=wndMain\r\n\
Left=0\r\n\
Top=35\r\n\
Width=135\r\n\
Height=135\r\n\
Image=\\UImage\\\xb5\xda\xc8\xfd\xb0\xe6\\l\xc0\xcf\xb0\xe6\xb1\xbe\\x\xd0\xa1\xb5\xd8\xcd\xbc_\xb1\xdf\xbf\xf2.spr\r\n\
\r\n\
[MapRect]\r\n\
._WndType=WndWindow\r\n\
._Parent=wndMain\r\n\
Left=4\r\n\
Top=41\r\n\
Width=127\r\n\
Height=127\r\n\
\r\n\
[txtSceneName]\r\n\
._WndType=WndText\r\n\
._Parent=wndMain\r\n\
Left=35\r\n\
Top=25\r\n\
Width=110\r\n\
Height=8\r\n\
$Text=\r\n\
\r\n\
[txtScenePos]\r\n\
._WndType=WndText\r\n\
._Parent=wndMain\r\n\
Left=39\r\n\
Top=41\r\n\
Width=56\r\n\
Height=8\r\n\
$Text=159/172\r\n\
\r\n\
[txtFlagPos]\r\n\
._WndType=WndText\r\n\
._Parent=wndMain\r\n\
Left=39\r\n\
Top=156\r\n\
Width=56\r\n\
Height=8\r\n\
$Text=-/-\r\n\
\r\n\
[txtTime]\r\n\
._WndType=WndText\r\n\
._Parent=wndMain\r\n\
Left=132\r\n\
Top=60\r\n\
Width=12\r\n\
Height=14\r\n\
$Text=\r\n";

const TEST_REGIONAL_MAP_LAYOUT: &[u8] = b"\
[wndMain]\r\n\
._WndType=WndWindow\r\n\
Left=526\r\n\
Top=0\r\n\
Width=274\r\n\
Height=294\r\n\
\r\n\
[ImgShadow]\r\n\
._WndType=WndImage\r\n\
._Parent=wndMain\r\n\
Left=0\r\n\
Top=35\r\n\
Width=256\r\n\
Height=259\r\n\
Image=\\UImage\\\xb5\xda\xc8\xfd\xb0\xe6\\l\xc0\xcf\xb0\xe6\xb1\xbe\\d\xb4\xf3\xb5\xd8\xcd\xbc_\xb1\xdf\xbf\xf2.spr\r\n\
\r\n\
[MapRect]\r\n\
._WndType=WndWindow\r\n\
._Parent=wndMain\r\n\
Left=2\r\n\
Top=40\r\n\
Width=252\r\n\
Height=252\r\n\
\r\n\
[txtSceneName]\r\n\
._WndType=WndText\r\n\
._Parent=wndMain\r\n\
Left=35\r\n\
Top=25\r\n\
Width=110\r\n\
Height=8\r\n\
$Text=\r\n\
\r\n\
[txtScenePos]\r\n\
._WndType=WndText\r\n\
._Parent=wndMain\r\n\
Left=161\r\n\
Top=41\r\n\
Width=56\r\n\
Height=8\r\n\
$Text=181/187\r\n\
\r\n\
[txtFlagPos]\r\n\
._WndType=WndText\r\n\
._Parent=wndMain\r\n\
Left=161\r\n\
Top=276\r\n\
Width=56\r\n\
Height=8\r\n\
$Text=-/-\r\n\
\r\n\
[txtTime]\r\n\
._WndType=WndText\r\n\
._Parent=wndMain\r\n\
Left=254\r\n\
Top=60\r\n\
Width=12\r\n\
Height=14\r\n\
$Text=stale\r\n";

fn legacy_data_dir() -> Option<PathBuf> {
    let path = std::env::var_os("JX2_TEST_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(REAL_CLIENT_DIR).join("data"));
    path.is_dir().then_some(path)
}

fn patch_archive(hash: u32, payload: &[u8]) -> PakArchive {
    let data_offset = PAK_HEADER_SIZE as u32;
    let size = payload.len() as u32;
    let mut pak = Vec::new();
    for value in [MAGIC_PACK, 1, data_offset + size, data_offset] {
        pak.extend(value.to_le_bytes());
    }
    pak.resize(PAK_HEADER_SIZE, 0);
    pak.extend(payload);
    for value in [hash, data_offset, size, size] {
        pak.extend(value.to_le_bytes());
    }
    PakArchive::from_bytes(pak).unwrap()
}

fn sprite_source_with_override(
    data_dir: &Path,
    layout_hash: u32,
    layout_bytes: &[u8],
    include_maps_pak: bool,
) -> Rc<RefCell<PakSpriteSource>> {
    let mut archives = vec![("override", patch_archive(layout_hash, layout_bytes))];
    for &pak_name in LEGACY_CLIENT_PAKS.iter() {
        if !include_maps_pak && pak_name.eq_ignore_ascii_case("maps.pak") {
            continue;
        }
        if let Some(path) =
            jx2_vfs::resolve_case_insensitive_child(data_dir, pak_name).filter(|p| p.is_file())
        {
            if let Ok(archive) = PakArchive::open(&path) {
                archives.push((pak_name, archive));
            }
        }
    }
    Rc::new(RefCell::new(PakSpriteSource::from_archives(archives)))
}

fn world_vfs_with_maps(data_dir: &Path) -> Arc<VirtualFileSystem> {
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

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher.encode_s2c(packet).expect("encode S2C").to_vec();
    assert!(
        host.world_session_mut()
            .expect("world session")
            .feed_network_frame(&bytes),
        "apply S2C"
    );
}

fn enter_map(
    host: &mut ScreenHost,
    map_id: u32,
    region: RegionCoord,
    player_mps: (i32, i32),
    now_ms: &mut u32,
) {
    feed_s2c(
        host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: map_id,
            region_id: region.region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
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
            map_x: player_mps.0,
            map_y: player_mps.1,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "RadarTester".into(),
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
    *now_ms += 16;
    host.tick(*now_ms);
}

fn open_radar_world_host(
    data_dir: &Path,
    source: Rc<RefCell<PakSpriteSource>>,
    layout_hash: u32,
) -> ScreenHost {
    let vfs = world_vfs_with_maps(data_dir);
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::with_archived_layout(VIEWPORT, source, layout_hash)
        .expect("archived layout host");
    host.set_world_vfs(Arc::clone(&vfs));
    host.attach_world_items(session, &vfs, None)
        .expect("attach world items");
    host
}

fn find_item_index(list: &DrawList, predicate: impl Fn(&DrawItem) -> bool) -> Option<usize> {
    list.items.iter().position(predicate)
}

#[test]
fn atlas_default_4096_and_maps_pak_load_real_minimap_jpegs() {
    assert_eq!(DEFAULT_ATLAS_SIZE, 4096);
    assert!(
        LEGACY_CLIENT_PAKS.contains(&"maps.pak"),
        "LEGACY_CLIENT_PAKS must include maps.pak"
    );

    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping real client test: data dir not found");
        return;
    };
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open legacy PAKs")
        .expect("legacy PAKs present");

    assert_eq!(
        source.borrow_mut().canvas_size(MAP_100_JPG_HASH),
        Some((960, 576))
    );
    assert_eq!(
        source.borrow_mut().canvas_size(MAP_200_JPG_HASH),
        Some((1248, 768))
    );

    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    let keys = [
        SpriteKey::new(MAP_100_JPG_HASH, 0),
        SpriteKey::new(MAP_200_JPG_HASH, 0),
    ];
    let added = atlas.fill_from(&mut source.clone(), &keys);
    assert_eq!(added, 2);
    assert!(atlas.overflow().is_empty(), "4096 atlas must fit *24.jpg");
}

#[test]
fn minimap_radar_emits_edge_clamped_crop_1_16_by_1_32_scale_and_splices_before_coords() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping real client test: data dir not found");
        return;
    };
    let mut source =
        sprite_source_with_override(&data_dir, LEGACY_MINIMAP_HASH, TEST_MINIMAP_LAYOUT, true);
    let mut host = open_radar_world_host(&data_dir, source.clone(), LEGACY_MINIMAP_HASH);
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;

    // Map 200 (Biện Kinh): .wor rect 67,77,105,100 -> origin MPS (34304, 78848), JPEG 1248x768.
    let wor_min_x = 67 * 512;
    let wor_min_y = 77 * 1024;
    let jpg_w = 1248i32;
    let jpg_h = 768i32;

    let center_mps_x = wor_min_x + 400 * 16;
    let center_mps_y = wor_min_y + 300 * 32;
    enter_map(
        &mut host,
        200,
        RegionCoord::new(center_mps_x / 512, center_mps_y / 1024),
        (center_mps_x, center_mps_y),
        &mut now_ms,
    );

    let runtime = host.world_map_runtime().expect("world map runtime");
    assert_eq!(runtime.active_map_entry().map(|e| e.id), Some(200));
    let wor = runtime.active_wor().expect("active .wor");
    assert_eq!((wor.rect_left, wor.rect_top), (67, 77));
    assert_eq!(runtime.minimap_jpg_hash(), Some(MAP_200_JPG_HASH));

    let (map_rect, img_shadow_id, txt_scene_pos_id, txt_flag_pos_id) = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_MINIMAP_HASH)
            .expect("0xa1b1d57c open");
        let map_rect = screen
            .tree
            .widget(screen.tree.find("MapRect").expect("MapRect"))
            .unwrap()
            .absolute;
        (
            map_rect,
            screen.tree.find("ImgShadow").expect("ImgShadow"),
            screen.tree.find("txtScenePos").expect("txtScenePos"),
            screen.tree.find("txtFlagPos").expect("txtFlagPos"),
        )
    };

    // 1. Interior crop: full 1:1 panel centered on (400, 300) and z-ordered after ImgShadow, before txtScenePos/txtFlagPos.
    let list_center = host.draw_list(now_ms, &metrics);
    let shadow_idx = find_item_index(
        &list_center,
        |item| matches!(item, DrawItem::Quad(q) if q.widget == img_shadow_id),
    )
    .expect("ImgShadow quad must be emitted");
    let radar_idx = find_item_index(&list_center, |item| {
        matches!(item, DrawItem::Quad(q) if q.widget == MINIMAP_DRAW_TAG && q.key == SpriteKey::new(MAP_200_JPG_HASH, 0))
    })
    .expect("minimap *24.jpg quad must be emitted");
    let local_dot_idx = find_item_index(&list_center, |item| {
        matches!(
            item,
            DrawItem::Quad(q)
                if q.widget == MINIMAP_DRAW_TAG
                    && q.key == SpriteKey::SOLID
                    && q.tint == [124, 233, 205, 255]
                    && q.scissor == map_rect
        )
    })
    .expect("minimap local dot quad must be emitted");
    let scene_pos_idx = find_item_index(
        &list_center,
        |item| matches!(item, DrawItem::Text(t) if t.widget == txt_scene_pos_id),
    )
    .expect("txtScenePos text must be emitted");
    assert!(
        find_item_index(
            &list_center,
            |item| matches!(item, DrawItem::Text(t) if t.widget == txt_flag_pos_id),
        )
        .is_none(),
        "txtFlagPos must be empty when no destination is set"
    );

    assert!(
        shadow_idx < radar_idx && radar_idx < local_dot_idx,
        "expected ImgShadow ({shadow_idx}) < *24.jpg ({radar_idx}) < local dot ({local_dot_idx})"
    );
    assert!(
        local_dot_idx < scene_pos_idx,
        "radar + dots ({radar_idx}, {local_dot_idx}) must splice before txtScenePos ({scene_pos_idx})"
    );

    let DrawItem::Quad(center_quad) = &list_center.items[radar_idx] else {
        unreachable!()
    };
    let center_src = center_quad
        .src
        .expect("minimap radar quad must specify src");
    assert_eq!(center_quad.dst, map_rect);
    assert_eq!(center_quad.scissor, map_rect);
    assert_eq!(
        center_src,
        RectI::new(
            400 - map_rect.width / 2,
            300 - map_rect.height / 2,
            map_rect.width,
            map_rect.height,
        )
    );

    // 2. Verify 1/16 x 1/32 scale: shifting player by (+160, +320) MPS shifts crop by (+10, +10) px.
    {
        let world = &mut host.world_session_mut().unwrap().sim.world;
        let local_key = world.local_player.unwrap();
        world
            .set_entity_mps_pos(
                local_key,
                WorldMpsCoord::new_2d(center_mps_x + 160, center_mps_y + 320),
            )
            .unwrap();
    }
    let list_shifted = host.draw_list(now_ms + 16, &metrics);
    let shifted_quad = list_shifted
        .quads()
        .find(|q| q.key == SpriteKey::new(MAP_200_JPG_HASH, 0))
        .expect("shifted radar quad");
    let shifted_src = shifted_quad.src.expect("shifted src");
    assert_eq!(shifted_src.x, center_src.x + 10);
    assert_eq!(shifted_src.y, center_src.y + 10);

    // 3. Top-left corner border clamp: player at JPEG pixel (10, 12) -> src clamped to (0, 0), dst stays map_rect, dot moves off-center.
    {
        let world = &mut host.world_session_mut().unwrap().sim.world;
        let local_key = world.local_player.unwrap();
        world
            .set_entity_mps_pos(
                local_key,
                WorldMpsCoord::new_2d(wor_min_x + 10 * 16, wor_min_y + 12 * 32),
            )
            .unwrap();
    }
    let list_tl = host.draw_list(now_ms + 32, &metrics);
    let tl_quad = list_tl
        .quads()
        .find(|q| q.key == SpriteKey::new(MAP_200_JPG_HASH, 0))
        .expect("top-left clamped radar quad");
    let tl_src = tl_quad.src.expect("top-left src");
    assert_eq!(tl_src, RectI::new(0, 0, map_rect.width, map_rect.height));
    assert_eq!(tl_quad.dst, map_rect);
    let tl_dot = list_tl
        .quads()
        .find(|q| {
            q.widget == MINIMAP_DRAW_TAG
                && q.key == SpriteKey::SOLID
                && q.tint == [124, 233, 205, 255]
                && q.scissor == map_rect
        })
        .expect("top-left clamped local dot");
    assert_eq!(
        tl_dot.dst.center(),
        PointI::new(map_rect.x + 10, map_rect.y + 12)
    );

    // 4. Bottom-right corner border clamp: player at JPEG pixel (jpg_w - 10, jpg_h - 12).
    let br_px_x = jpg_w - 10;
    let br_px_y = jpg_h - 12;
    {
        let world = &mut host.world_session_mut().unwrap().sim.world;
        let local_key = world.local_player.unwrap();
        world
            .set_entity_mps_pos(
                local_key,
                WorldMpsCoord::new_2d(wor_min_x + br_px_x * 16, wor_min_y + br_px_y * 32),
            )
            .unwrap();
    }
    let list_br = host.draw_list(now_ms + 48, &metrics);
    let br_quad = list_br
        .quads()
        .find(|q| q.key == SpriteKey::new(MAP_200_JPG_HASH, 0))
        .expect("bottom-right clamped radar quad");
    let br_src = br_quad.src.expect("bottom-right src");
    assert_eq!(
        br_src,
        RectI::new(
            jpg_w - map_rect.width,
            jpg_h - map_rect.height,
            map_rect.width,
            map_rect.height,
        )
    );
    assert_eq!(br_quad.dst, map_rect);
    let br_dot = list_br
        .quads()
        .find(|q| {
            q.widget == MINIMAP_DRAW_TAG
                && q.key == SpriteKey::SOLID
                && q.tint == [124, 233, 205, 255]
                && q.scissor == map_rect
        })
        .expect("bottom-right clamped local dot");
    assert_eq!(
        br_dot.dst.center(),
        PointI::new(map_rect.right() - 10, map_rect.bottom() - 12)
    );

    // 5. GPU seam check: pack 1248x768 *24.jpg + minimap chrome into 4096 atlas with 0 missing quads.
    if let Ok(context) =
        GraphicsContext::new_headless(VIEWPORT.0, VIEWPORT.1, RenderConfig::default())
    {
        if let Ok(fonts) = load_runtime_fonts(Some(&data_dir)) {
            let font_metrics = FontMetrics::new(&fonts);
            let gpu_draw = host.draw_list(now_ms + 64, &font_metrics);
            let keys = host.collect_active_sprite_keys(&gpu_draw);
            assert!(keys.contains(&SpriteKey::new(MAP_200_JPG_HASH, 0)));
            let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
            atlas.fill_from(&mut source, &keys);
            assert!(atlas.overflow().is_empty());
            let mut renderer = UiRenderer::new(
                context.device(),
                context.queue(),
                context.texture_format,
                &atlas,
                &fonts,
                VIEWPORT,
            )
            .expect("UiRenderer with 4096 atlas");
            let stats = renderer.draw(
                context.device(),
                context.queue(),
                context.offscreen_view.as_ref().unwrap(),
                &gpu_draw,
                &atlas,
                Some(wgpu::Color::BLACK),
            );
            assert_eq!(stats.quads_missing, 0);
        }
    }
}

#[test]
fn regional_map_splices_full_radar_jpg_behind_markers_and_coords() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping real client test: data dir not found");
        return;
    };
    let source = sprite_source_with_override(
        &data_dir,
        LEGACY_REGIONAL_MAP_HASH,
        TEST_REGIONAL_MAP_LAYOUT,
        true,
    );
    let mut host = open_radar_world_host(&data_dir, source, LEGACY_REGIONAL_MAP_HASH);
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;

    // Map 100 (Tuyền Châu): .wor rect 76,85,105,102, JPEG 0xcef0e970 (960x576).
    let mps_x = 90 * 512 + 256;
    let mps_y = 93 * 1024 + 512;
    enter_map(
        &mut host,
        100,
        RegionCoord::new(90, 93),
        (mps_x, mps_y),
        &mut now_ms,
    );

    let (map_rect, img_shadow_id, txt_scene_pos_id, txt_flag_pos_id) = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_REGIONAL_MAP_HASH)
            .expect("0x7d4f1e51 open");
        let map_rect = screen
            .tree
            .widget(screen.tree.find("MapRect").expect("MapRect"))
            .unwrap()
            .absolute;
        (
            map_rect,
            screen.tree.find("ImgShadow").expect("ImgShadow"),
            screen.tree.find("txtScenePos").expect("txtScenePos"),
            screen.tree.find("txtFlagPos").expect("txtFlagPos"),
        )
    };

    let list = host.draw_list(now_ms + 16, &metrics);
    let shadow_idx = find_item_index(
        &list,
        |item| matches!(item, DrawItem::Quad(q) if q.widget == img_shadow_id),
    )
    .expect("ImgShadow quad must be emitted");
    let radar_idx = find_item_index(&list, |item| {
        matches!(item, DrawItem::Quad(q) if q.widget == WORLD_MAP_DRAW_TAG && q.key == SpriteKey::new(MAP_100_JPG_HASH, 0))
    })
    .expect("regional map *24.jpg quad must be emitted");
    let marker_idx = find_item_index(&list, |item| {
        matches!(item, DrawItem::Quad(q) if q.widget == WORLD_MAP_DRAW_TAG && q.key == SpriteKey::SOLID)
    })
    .expect("regional map player marker quad must be emitted");
    let scene_pos_idx = find_item_index(
        &list,
        |item| matches!(item, DrawItem::Text(t) if t.widget == txt_scene_pos_id),
    )
    .expect("txtScenePos text must be emitted");
    assert!(
        find_item_index(
            &list,
            |item| matches!(item, DrawItem::Text(t) if t.widget == txt_flag_pos_id),
        )
        .is_none(),
        "txtFlagPos must be empty when no destination is set"
    );

    let DrawItem::Quad(radar_quad) = &list.items[radar_idx] else {
        unreachable!()
    };
    assert_eq!(radar_quad.dst, map_rect);
    assert_eq!(radar_quad.scissor, map_rect);
    assert_eq!(radar_quad.src, None);
    assert!(radar_quad.stretch);
    assert!(
        shadow_idx < radar_idx && radar_idx < marker_idx,
        "expected ImgShadow ({shadow_idx}) < *24.jpg ({radar_idx}) < player marker ({marker_idx})"
    );
    assert!(
        marker_idx < scene_pos_idx,
        "regional map radar + markers must splice before txtScenePos ({scene_pos_idx})"
    );
}

#[test]
fn missing_maps_pak_omits_radar_jpg_quad_without_missing_sprites() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping real client test: data dir not found");
        return;
    };
    let source =
        sprite_source_with_override(&data_dir, LEGACY_MINIMAP_HASH, TEST_MINIMAP_LAYOUT, false);
    let mut host = open_radar_world_host(&data_dir, source.clone(), LEGACY_MINIMAP_HASH);
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;

    enter_map(
        &mut host,
        100,
        RegionCoord::new(90, 93),
        (90 * 512 + 256, 93 * 1024 + 512),
        &mut now_ms,
    );

    let list = host.draw_list(now_ms + 16, &metrics);
    assert!(
        !list
            .quads()
            .any(|q| q.key == SpriteKey::new(MAP_100_JPG_HASH, 0)),
        "minimap must omit *24.jpg quad when maps.pak is absent from PakSpriteSource"
    );
    for key in host.collect_active_sprite_keys(&list) {
        if key != SpriteKey::SOLID {
            assert!(
                source.borrow_mut().frame(key).is_some(),
                "active sprite key {key:?} must resolve when maps.pak is absent"
            );
        }
    }
}

#[test]
fn parse_shichen_names_splits_slash_and_rejects_pipe_delimiter() {
    let expected = [
        "Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi", "Thân", "Dậu", "Tuất", "Hợi",
    ];

    // Synthetic slash-delimited ASCII values with trailing `/` must parse directly.
    let slash_ini = b"[Time]\r\nHourName=A/B/C/D/E/F/G/H/I/J/K/L/\r\n";
    let parsed_slash = parse_shichen_names(slash_ini);
    assert_eq!(parsed_slash[0], "A");
    assert_eq!(parsed_slash[11], "L");

    // Pipe-delimited input must NOT split on `|` and must fall back cleanly to built-in 12 shichen.
    let pipe_ini = b"[Time]\r\nHourName=A|B|C|D|E|F|G|H|I|J|K|L|\r\n";
    let parsed_pipe = parse_shichen_names(pipe_ini);
    assert_eq!(parsed_pipe.each_ref().map(String::as_str), expected);
    assert_eq!(parsed_pipe[0], "Tý");
    assert_eq!(parsed_pipe[11], "Hợi");

    // Real `\ui\common\time_setting.ini` (`0x16b2be43` in `ui.pak`) must decode all 12 Vietnamese shichen names.
    if let Some(data_dir) = legacy_data_dir() {
        let source = open_legacy_sprite_source(&data_dir)
            .expect("open legacy PAKs")
            .expect("legacy PAKs present");
        let raw = source
            .borrow()
            .archives()
            .iter()
            .find_map(|pak| pak.read_file_by_hash(LEGACY_TIME_SETTING_INI_HASH).ok())
            .expect("0x16b2be43 must exist in legacy PAKs");
        let real_names = parse_shichen_names(&raw);
        assert_eq!(real_names[0], "Tý");
        assert_eq!(real_names[11], "Hợi");
        assert_eq!(real_names.each_ref().map(String::as_str), expected);
    }
}

#[test]
fn tick_binds_minimap_and_regional_map_text_widgets_and_keeps_regional_time_hidden() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping real client test: data dir not found");
        return;
    };
    let metrics = FixedMetrics { per_char: 7 };

    // 1. Compact minimap (`0xa1b1d57c`): txtSceneName, txtScenePos, txtFlagPos, txtTime.
    let minimap_source =
        sprite_source_with_override(&data_dir, LEGACY_MINIMAP_HASH, TEST_MINIMAP_LAYOUT, true);
    let mut minimap_host = open_radar_world_host(&data_dir, minimap_source, LEGACY_MINIMAP_HASH);
    let mut now_ms = 100u32;
    let mps_x = 67 * 512 + 400 * 16;
    let mps_y = 77 * 1024 + 300 * 32;
    enter_map(
        &mut minimap_host,
        200,
        RegionCoord::new(mps_x / 512, mps_y / 1024),
        (mps_x, mps_y),
        &mut now_ms,
    );

    let read_widget_text = |host: &ScreenHost, hash: u32, name: &str| -> String {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .expect("screen open");
        let id = screen.tree.find(name).expect("widget exists");
        screen
            .tree
            .widget(id)
            .unwrap()
            .props
            .get_text("$Text")
            .map(|s| s.into_owned())
            .unwrap_or_default()
    };

    assert_eq!(
        read_widget_text(&minimap_host, LEGACY_MINIMAP_HASH, "txtSceneName"),
        "Biện Kinh"
    );
    assert_eq!(
        read_widget_text(&minimap_host, LEGACY_MINIMAP_HASH, "txtScenePos"),
        format!("{}/{}", mps_x / 256, mps_y / 512)
    );
    assert_eq!(
        read_widget_text(&minimap_host, LEGACY_MINIMAP_HASH, "txtFlagPos"),
        ""
    );
    assert_eq!(
        read_widget_text(&minimap_host, LEGACY_MINIMAP_HASH, "txtTime"),
        "Tý"
    );

    // Advance simulated clock by 120_000 ms (1 shichen) -> "Sửu".
    now_ms += 120_000;
    minimap_host.tick(now_ms);
    assert_eq!(
        read_widget_text(&minimap_host, LEGACY_MINIMAP_HASH, "txtTime"),
        "Sửu"
    );

    // 2. Regional map (`0x7d4f1e51`): txtSceneName, txtScenePos, txtFlagPos on click, txtTime stays hidden.
    let regional_source = sprite_source_with_override(
        &data_dir,
        LEGACY_REGIONAL_MAP_HASH,
        TEST_REGIONAL_MAP_LAYOUT,
        true,
    );
    let mut regional_host =
        open_radar_world_host(&data_dir, regional_source, LEGACY_REGIONAL_MAP_HASH);
    let mut reg_now_ms = 100u32;
    let reg_mps_x = 90 * 512 + 256;
    let reg_mps_y = 93 * 1024 + 512;
    enter_map(
        &mut regional_host,
        100,
        RegionCoord::new(90, 93),
        (reg_mps_x, reg_mps_y),
        &mut reg_now_ms,
    );

    assert_eq!(
        read_widget_text(&regional_host, LEGACY_REGIONAL_MAP_HASH, "txtSceneName"),
        "Tuyền Châu"
    );
    assert_eq!(
        read_widget_text(&regional_host, LEGACY_REGIONAL_MAP_HASH, "txtScenePos"),
        format!("{}/{}", reg_mps_x / 256, reg_mps_y / 512)
    );
    assert_eq!(
        read_widget_text(&regional_host, LEGACY_REGIONAL_MAP_HASH, "txtFlagPos"),
        ""
    );

    let (map_rect, txt_time_id, txt_flag_pos_id) = {
        let screen = regional_host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_REGIONAL_MAP_HASH)
            .expect("0x7d4f1e51 open");
        let txt_time_id = screen.tree.find("txtTime").expect("txtTime");
        assert!(
            screen
                .tree
                .widget(txt_time_id)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "txtTime must remain hidden on regional map 0x7d4f1e51"
        );
        let map_rect = screen
            .tree
            .widget(screen.tree.find("MapRect").expect("MapRect"))
            .unwrap()
            .absolute;
        (
            map_rect,
            txt_time_id,
            screen.tree.find("txtFlagPos").expect("txtFlagPos"),
        )
    };

    let list_before_click = regional_host.draw_list(reg_now_ms, &metrics);
    assert!(
        find_item_index(
            &list_before_click,
            |item| matches!(item, DrawItem::Text(t) if t.widget == txt_time_id),
        )
        .is_none(),
        "hidden txtTime must not emit a text draw item on 0x7d4f1e51"
    );

    // Click inside MapRect to set a destination flag and verify txtFlagPos updates on tick.
    let click_x = map_rect.x + map_rect.width / 2;
    let click_y = map_rect.y + map_rect.height / 2;
    let click_res = regional_host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (click_x as f32, click_y as f32),
        },
        reg_now_ms,
        &metrics,
    );
    assert!(click_res.consumed);
    reg_now_ms += 16;
    regional_host.tick(reg_now_ms);

    let flag_text = read_widget_text(&regional_host, LEGACY_REGIONAL_MAP_HASH, "txtFlagPos");
    let (fx, fy) = flag_text
        .split_once('/')
        .expect("txtFlagPos must format as x/y after setting destination");
    assert!(
        fx.parse::<i32>().is_ok() && fy.parse::<i32>().is_ok(),
        "txtFlagPos must contain numeric display coordinates, got {flag_text:?}"
    );
    let list_after_click = regional_host.draw_list(reg_now_ms, &metrics);
    assert!(
        find_item_index(
            &list_after_click,
            |item| matches!(item, DrawItem::Text(t) if t.widget == txt_flag_pos_id && t.text.as_ref() == flag_text),
        )
        .is_some(),
        "txtFlagPos must be emitted with formatted destination coordinates"
    );
}

#[test]
fn compact_minimap_click_starts_automove_and_outside_regional_map_moves_character() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping real client test: data dir not found");
        return;
    };
    let metrics = FixedMetrics { per_char: 7 };

    // 1. Compact minimap (0xa1b1d57c) MapRect click starts auto-move (C2S 0x23) and updates txtFlagPos.
    let minimap_source =
        sprite_source_with_override(&data_dir, LEGACY_MINIMAP_HASH, TEST_MINIMAP_LAYOUT, true);
    let mut minimap_host = open_radar_world_host(&data_dir, minimap_source, LEGACY_MINIMAP_HASH);
    let mut now_ms = 100u32;
    let mps_x = 90 * 512 + 256;
    let mps_y = 93 * 1024 + 512;
    enter_map(
        &mut minimap_host,
        100,
        RegionCoord::new(90, 93),
        (mps_x, mps_y),
        &mut now_ms,
    );
    let _ = minimap_host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets();

    let compact_map_rect = {
        let screen = minimap_host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_MINIMAP_HASH)
            .expect("0xa1b1d57c open");
        screen
            .tree
            .widget(screen.tree.find("MapRect").expect("MapRect"))
            .unwrap()
            .absolute
    };

    // Click +10px east, +5px south of MapRect center -> (+160, +160) MPS from player.
    let center_x = compact_map_rect.x + compact_map_rect.width / 2;
    let center_y = compact_map_rect.y + compact_map_rect.height / 2;
    let click_x = center_x + 10;
    let click_y = center_y + 5;
    let compact_click = minimap_host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (click_x as f32, click_y as f32),
        },
        now_ms,
        &metrics,
    );
    assert!(compact_click.consumed);
    assert!(compact_click.redraw);
    let compact_packets = minimap_host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets();
    assert_eq!(
        compact_packets.len(),
        1,
        "compact minimap MapRect click must emit C2S 0x23 auto-move"
    );
    assert!(matches!(
        compact_packets[0],
        ClientPacket::NpcCommandSync(C2sNpcCommandSync { .. })
    ));

    now_ms += 16;
    minimap_host.tick(now_ms);
    let flag_text = {
        let screen = minimap_host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_MINIMAP_HASH)
            .unwrap();
        let id = screen.tree.find("txtFlagPos").unwrap();
        screen
            .tree
            .widget(id)
            .unwrap()
            .props
            .get_text("$Text")
            .map(|s| s.into_owned())
            .unwrap_or_default()
    };
    let expected_flag = format!("{}/{}", (mps_x + 160) / 256, (mps_y + 160) / 512);
    assert_eq!(
        flag_text, expected_flag,
        "compact minimap click must update last_dest / txtFlagPos"
    );

    // 2. Expanded regional map (0x7d4f1e51): clicking outside 0x7d4f1e51 bounds reaches world
    // click-to-move (C2S 0x23), hold-move, and wheel zoom without setting txtFlagPos.
    let regional_source = sprite_source_with_override(
        &data_dir,
        LEGACY_REGIONAL_MAP_HASH,
        TEST_REGIONAL_MAP_LAYOUT,
        true,
    );
    let mut regional_host =
        open_radar_world_host(&data_dir, regional_source, LEGACY_REGIONAL_MAP_HASH);
    let mut reg_now_ms = 100u32;
    enter_map(
        &mut regional_host,
        100,
        RegionCoord::new(90, 93),
        (mps_x, mps_y),
        &mut reg_now_ms,
    );
    let _ = regional_host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets();

    // Toggle Tab closed then open so `open_legacy_regional_map` sets `world.world_map.set_open(true)`.
    let tab_close = regional_host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Tab,
            is_repeat: false,
        },
        reg_now_ms + 8,
        &metrics,
    );
    assert!(tab_close.consumed);
    let tab_open = regional_host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Tab,
            is_repeat: false,
        },
        reg_now_ms + 12,
        &metrics,
    );
    assert!(tab_open.consumed);
    assert!(regional_host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_REGIONAL_MAP_HASH));

    // Verify world click outside 0x7d4f1e51 (which is at x=526..800, y=0..294) triggers C2S 0x23.
    let outside_pos = (120.0f32, 420.0f32);
    let _ = regional_host.handle_input(
        &InputEvent::MouseMove {
            physical: (f64::from(outside_pos.0), f64::from(outside_pos.1)),
            logical: outside_pos,
        },
        reg_now_ms + 14,
        &metrics,
    );
    let outside_click = regional_host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: outside_pos,
        },
        reg_now_ms + 16,
        &metrics,
    );
    assert!(!outside_click.consumed);
    assert!(outside_click.redraw);
    let outside_packets = regional_host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets();
    assert_eq!(
        outside_packets.len(),
        1,
        "left-click outside 0x7d4f1e51 must trigger world click-to-move (C2S 0x23)"
    );
    assert!(matches!(
        outside_packets[0],
        ClientPacket::NpcCommandSync(C2sNpcCommandSync { .. })
    ));

    // Holding left mouse outside 0x7d4f1e51 re-issues world move on tick after debounce.
    reg_now_ms += 400;
    regional_host.tick(reg_now_ms);
    let hold_packets = regional_host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets();
    assert_eq!(
        hold_packets.len(),
        1,
        "left-hold outside 0x7d4f1e51 must keep re-issuing world move"
    );
    let _ = regional_host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: outside_pos,
        },
        reg_now_ms + 16,
        &metrics,
    );

    // Mouse wheel outside 0x7d4f1e51 zooms the world camera.
    let zoom_before = regional_host.world_camera().expect("world camera").zoom;
    let wheel_res = regional_host.handle_input(
        &InputEvent::MouseWheel {
            delta_x: 0.0,
            delta_y: 1.0,
        },
        reg_now_ms + 32,
        &metrics,
    );
    assert!(wheel_res.consumed);
    assert_ne!(
        regional_host.world_camera().expect("world camera").zoom,
        zoom_before,
        "wheel zoom outside 0x7d4f1e51 must adjust camera zoom"
    );

    // txtFlagPos must still be empty because outside clicks did not trigger minimap auto-move.
    let reg_flag_text = {
        let screen = regional_host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_REGIONAL_MAP_HASH)
            .unwrap();
        let id = screen.tree.find("txtFlagPos").unwrap();
        screen
            .tree
            .widget(id)
            .unwrap()
            .props
            .get_text("$Text")
            .map(|s| s.into_owned())
            .unwrap_or_default()
    };
    assert_eq!(reg_flag_text, "");
}

#[test]
fn radar_metadata_follows_map_changes() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping: real client data dir not present");
        return;
    };

    let source =
        sprite_source_with_override(&data_dir, LEGACY_MINIMAP_HASH, TEST_MINIMAP_LAYOUT, true);
    let mut host = open_radar_world_host(&data_dir, Rc::clone(&source), LEGACY_MINIMAP_HASH);
    let metrics = FixedMetrics { per_char: 8 };
    let mut now_ms = 100u32;

    // Before entering a map, no radar JPG quad is emitted.
    let dl_empty = host.draw_list(now_ms, &metrics);
    assert!(
        !dl_empty
            .quads()
            .any(|q| q.widget == MINIMAP_DRAW_TAG && q.key.hash != SpriteKey::SOLID.hash),
        "before map entry, radar overlay must emit no JPG quad"
    );

    // Enter map 100: first draw_list resolves and caches map 100 radar metadata.
    enter_map(
        &mut host,
        100,
        RegionCoord::new(6, 12),
        (48_000, 96_000),
        &mut now_ms,
    );
    let dl_map100_first = host.draw_list(now_ms, &metrics);
    let quad_100_first = dl_map100_first
        .quads()
        .find(|q| q.widget == MINIMAP_DRAW_TAG && q.key.hash == MAP_100_JPG_HASH)
        .cloned()
        .expect("map 100 radar JPG quad");
    assert!(quad_100_first.src.is_some());
    assert!(!quad_100_first.dst.is_empty());

    // Second draw_list on unchanged map 100 must hit cached_radar_meta without borrowing pak_source mutably.
    {
        let _active_ref = source.borrow();
        let dl_map100_cached = host.draw_list(now_ms + 16, &metrics);
        let quad_100_cached = dl_map100_cached
            .quads()
            .find(|q| q.widget == MINIMAP_DRAW_TAG && q.key.hash == MAP_100_JPG_HASH)
            .cloned()
            .expect("cached map 100 radar JPG quad");
        assert_eq!(quad_100_cached.src, quad_100_first.src);
        assert_eq!(quad_100_cached.dst, quad_100_first.dst);
    }

    // Switch to map 200: cache invalidates on map_generation/active_map_id/jpg_hash change.
    enter_map(
        &mut host,
        200,
        RegionCoord::new(6, 12),
        (48_000, 96_000),
        &mut now_ms,
    );
    let dl_map200_first = host.draw_list(now_ms, &metrics);
    let quad_200_first = dl_map200_first
        .quads()
        .find(|q| q.widget == MINIMAP_DRAW_TAG && q.key.hash == MAP_200_JPG_HASH)
        .cloned()
        .expect("map 200 radar JPG quad after map transition");
    assert!(
        !dl_map200_first
            .quads()
            .any(|q| q.widget == MINIMAP_DRAW_TAG && q.key.hash == MAP_100_JPG_HASH),
        "stale map 100 radar quad must not remain after switching to map 200"
    );

    // Subsequent draw_list on map 200 hits cache without mutable pak_source borrow.
    {
        let _active_ref = source.borrow();
        let dl_map200_cached = host.draw_list(now_ms + 16, &metrics);
        let quad_200_cached = dl_map200_cached
            .quads()
            .find(|q| q.widget == MINIMAP_DRAW_TAG && q.key.hash == MAP_200_JPG_HASH)
            .cloned()
            .expect("cached map 200 radar JPG quad");
        assert_eq!(quad_200_cached.src, quad_200_first.src);
        assert_eq!(quad_200_cached.dst, quad_200_first.dst);
    }
}

#[test]
fn map_116_compact_minimap_aligns_lt_region_crop_entities_and_edge_click() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping real client test: data dir not found");
        return;
    };
    let source =
        sprite_source_with_override(&data_dir, LEGACY_MINIMAP_HASH, TEST_MINIMAP_LAYOUT, true);
    let mut host = open_radar_world_host(&data_dir, source, LEGACY_MINIMAP_HASH);
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;

    // Map 116 (Vương Mẫu động-3): .wor 98,92,111,105, .ini MapLTRegionIndex 96,92, JPEG 576x480.
    // Player at 203/196 = (51968, 100352) MPS.
    let player_mps = (51968i32, 100352i32);
    enter_map(
        &mut host,
        116,
        RegionCoord::new(player_mps.0 / 512, player_mps.1 / 1024),
        player_mps,
        &mut now_ms,
    );

    let (jpg_hash, lt_region, wor_left, wor_top) = {
        let runtime = host.world_map_runtime().expect("world map runtime");
        let wor = runtime.active_wor().expect("map 116 .wor");
        (
            runtime.minimap_jpg_hash().expect("map 116 *24.jpg hash"),
            runtime.minimap_lt_region(),
            wor.rect_left,
            wor.rect_top,
        )
    };
    assert_eq!((wor_left, wor_top), (98, 92));
    assert_eq!(lt_region, Some((96, 92)));

    let map_rect = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_MINIMAP_HASH)
            .expect("0xa1b1d57c open");
        screen
            .tree
            .widget(screen.tree.find("MapRect").expect("MapRect"))
            .unwrap()
            .absolute
    };

    // Spawn a monster NPC at (+10px, +8px) from the player in minimap pixel space.
    let npc_mps = (player_mps.0 + 10 * 16, player_mps.1 + 8 * 32);
    feed_s2c(
        &mut host,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id: 2002,
            position: PackedNpcPosition {
                mps_x: npc_mps.0 as u32,
                mps_y: npc_mps.1 as u32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: 1,
            kind: 4, // NpcKind::Monster
            series: 0,
            equipment: NpcNormalEquipRaw::default(),
            state_flags: 0,
            state_byte: 0,
            stats_3d_41: [0; 5],
            camp: 1,
            command_params: [0; 5],
            aux_flags_57_5d: [0; 7],
            linked_npc_ids: [0; 5],
            master_id: 0,
            tong_banner_raw: 0,
            tong_name_id: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_figure: 0,
            tong_flag: 0,
            mount_aura_byte_c3: 0,
            mount_aura_flag_c4: 0,
            mount_aura_word_c5: 0,
            aux_c7: 0,
            secondary_name: String::new(),
            stall_name: String::new(),
            title: String::new(),
            name: "IceGuard".into(),
        })),
    );
    now_ms += 16;
    host.tick(now_ms);

    // 1. Interior position: +64 px X correction relative to .wor rect_left=98.
    let list_interior = host.draw_list(now_ms, &metrics);
    let radar_quad = list_interior
        .quads()
        .find(|q| q.widget == MINIMAP_DRAW_TAG && q.key == SpriteKey::new(jpg_hash, 0))
        .expect("map 116 radar quad");
    let expected_px_x = (player_mps.0 - 96 * 512) / 16; // 176 (vs 112 with wor_left=98)
    let expected_px_y = (player_mps.1 - 92 * 1024) / 32; // 192
    assert_eq!(expected_px_x, 176);
    assert_eq!(expected_px_y, 192);
    assert_eq!(
        radar_quad.src,
        Some(RectI::new(
            expected_px_x - map_rect.width / 2,
            expected_px_y - map_rect.height / 2,
            map_rect.width,
            map_rect.height,
        ))
    );
    assert_eq!(radar_quad.dst, map_rect);

    let local_dot = list_interior
        .quads()
        .find(|q| {
            q.widget == MINIMAP_DRAW_TAG
                && q.key == SpriteKey::SOLID
                && q.tint == [124, 233, 205, 255]
        })
        .expect("local dot");
    let npc_dot = list_interior
        .quads()
        .find(|q| {
            q.widget == MINIMAP_DRAW_TAG
                && q.key == SpriteKey::SOLID
                && q.tint == [247, 162, 107, 255]
        })
        .expect("monster dot");
    assert_eq!(local_dot.dst.center(), map_rect.center());
    assert_eq!(
        npc_dot.dst.center(),
        PointI::new(map_rect.center().x + 10, map_rect.center().y + 8)
    );

    // 2. Clamped top edge: move player to JPEG pixel (176, 12) and NPC to (186, 20).
    let edge_player = (96 * 512 + 176 * 16, 92 * 1024 + 12 * 32);
    let edge_npc = (96 * 512 + 186 * 16, 92 * 1024 + 20 * 32);
    {
        let world = &mut host.world_session_mut().unwrap().sim.world;
        let local_key = world.local_player.unwrap();
        let npc_key = world.get_by_dw_id(2002).expect("npc 2002");
        world
            .set_entity_mps_pos(
                local_key,
                WorldMpsCoord::new_2d(edge_player.0, edge_player.1),
            )
            .unwrap();
        world
            .set_entity_mps_pos(npc_key, WorldMpsCoord::new_2d(edge_npc.0, edge_npc.1))
            .unwrap();
    }
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();

    let list_edge = host.draw_list(now_ms + 16, &metrics);
    let edge_quad = list_edge
        .quads()
        .find(|q| q.widget == MINIMAP_DRAW_TAG && q.key == SpriteKey::new(jpg_hash, 0))
        .expect("edge radar quad");
    assert_eq!(
        edge_quad.src,
        Some(RectI::new(
            176 - map_rect.width / 2,
            0,
            map_rect.width,
            map_rect.height,
        ))
    );
    assert_eq!(edge_quad.dst, map_rect);

    let edge_local_dot = list_edge
        .quads()
        .find(|q| {
            q.widget == MINIMAP_DRAW_TAG
                && q.key == SpriteKey::SOLID
                && q.tint == [124, 233, 205, 255]
        })
        .expect("edge local dot");
    let edge_npc_dot = list_edge
        .quads()
        .find(|q| {
            q.widget == MINIMAP_DRAW_TAG
                && q.key == SpriteKey::SOLID
                && q.tint == [247, 162, 107, 255]
        })
        .expect("edge npc dot");
    assert_eq!(
        edge_local_dot.dst.center(),
        PointI::new(map_rect.x + map_rect.width / 2, map_rect.y + 12)
    );
    assert_eq!(
        edge_npc_dot.dst.center(),
        PointI::new(map_rect.x + map_rect.width / 2 + 10, map_rect.y + 20)
    );

    // Clicking the NPC dot on the clamped viewport round-trips to edge_npc MPS.
    // Ensure obstacle grid covers Map 116's .wor bounds so edge automove emits C2sNpcCommandSync.
    {
        let session = host.world_session_mut().unwrap();
        let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(98, 92, 111, 105));
        for rx in 98..=111 {
            for ry in 92..=105 {
                grid.insert_raw_region(RegionCoord::new(rx, ry), [[0u8; 32]; 16]);
            }
        }
        session.sim.world.obstacle_grid = Some(grid);
    }
    let click_pt = edge_npc_dot.dst.center();
    let click_res = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (click_pt.x as f32, click_pt.y as f32),
        },
        now_ms + 32,
        &metrics,
    );
    assert!(click_res.consumed);
    let packets = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(packets.len(), 1);
    assert!(matches!(
        packets[0],
        ClientPacket::NpcCommandSync(C2sNpcCommandSync { .. })
    ));

    now_ms += 48;
    host.tick(now_ms);
    let flag_text = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_MINIMAP_HASH)
            .unwrap();
        let id = screen.tree.find("txtFlagPos").unwrap();
        screen
            .tree
            .widget(id)
            .unwrap()
            .props
            .get_text("$Text")
            .map(|s| s.into_owned())
            .unwrap_or_default()
    };
    assert_eq!(
        flag_text,
        format!("{}/{}", edge_npc.0 / 256, edge_npc.1 / 512)
    );
}
