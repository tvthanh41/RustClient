use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_protocol::npc::S2cSyncWorld;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_render::{GraphicsContext, RenderConfig};
use jx2_screens::host::{
    load_runtime_fonts, open_legacy_sprite_source, ScreenHost, LEGACY_CLIENT_PAKS,
    LEGACY_MINIMAP_HASH, LEGACY_REGIONAL_MAP_HASH,
};
use jx2_ui::render::{
    FontMetrics, PakSpriteSource, SpriteDimensions, SpriteKey, SpriteSource, UiRenderer,
    UiSpriteAtlas, DEFAULT_ATLAS_SIZE,
};
use jx2_ui::widgets::FixedMetrics;
use jx2_ui::{DrawItem, DrawList, RectI, WidgetId};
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
$Text=-/-\r\n";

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
$Text=-/-\r\n";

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
    let flag_pos_idx = find_item_index(
        &list_center,
        |item| matches!(item, DrawItem::Text(t) if t.widget == txt_flag_pos_id),
    )
    .expect("txtFlagPos text must be emitted");

    assert!(
        shadow_idx < radar_idx && radar_idx < local_dot_idx,
        "expected ImgShadow ({shadow_idx}) < *24.jpg ({radar_idx}) < local dot ({local_dot_idx})"
    );
    assert!(
        local_dot_idx < scene_pos_idx && local_dot_idx < flag_pos_idx,
        "radar + dots ({radar_idx}, {local_dot_idx}) must splice before txtScenePos ({scene_pos_idx}) and txtFlagPos ({flag_pos_idx})"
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

    // 3. Top-left corner border clamp: player at JPEG pixel (10, 12) -> src clamped to (0, 0), dst shifted right/down.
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
    assert_eq!(tl_src.x, 0);
    assert_eq!(tl_src.y, 0);
    assert!(tl_src.right() <= jpg_w && tl_src.bottom() <= jpg_h);
    assert_eq!(tl_quad.dst.width, tl_src.width);
    assert_eq!(tl_quad.dst.height, tl_src.height);
    assert!(map_rect.contains_rect(&tl_quad.dst));
    assert!(tl_quad.dst.x > map_rect.x && tl_quad.dst.y > map_rect.y);
    assert_eq!(tl_quad.dst.right(), map_rect.right());
    assert_eq!(tl_quad.dst.bottom(), map_rect.bottom());
    assert_eq!(tl_quad.dst.x + (10 - tl_src.x), map_rect.center().x);
    assert_eq!(tl_quad.dst.y + (12 - tl_src.y), map_rect.center().y);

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
    assert!(br_src.x >= 0 && br_src.y >= 0);
    assert_eq!(br_src.right(), jpg_w);
    assert_eq!(br_src.bottom(), jpg_h);
    assert_eq!(br_quad.dst.x, map_rect.x);
    assert_eq!(br_quad.dst.y, map_rect.y);
    assert_eq!(br_quad.dst.width, br_src.width);
    assert_eq!(br_quad.dst.height, br_src.height);
    assert!(map_rect.contains_rect(&br_quad.dst));
    assert_eq!(br_quad.dst.x + (br_px_x - br_src.x), map_rect.center().x);
    assert_eq!(br_quad.dst.y + (br_px_y - br_src.y), map_rect.center().y);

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
    let flag_pos_idx = find_item_index(
        &list,
        |item| matches!(item, DrawItem::Text(t) if t.widget == txt_flag_pos_id),
    )
    .expect("txtFlagPos text must be emitted");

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
        marker_idx < scene_pos_idx && marker_idx < flag_pos_idx,
        "regional map radar + markers must splice before txtScenePos ({scene_pos_idx}) and txtFlagPos ({flag_pos_idx})"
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
