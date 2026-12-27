#[allow(dead_code)]
mod economy_legacy_common;

use std::sync::Arc;

use economy_legacy_common::{
    click_point_no_tick, enter_legacy_economy_world, feed_world_s2c, legacy_data_dir, press_key,
    type_ascii,
};
use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_protocol::npc::{C2sNpcCommandSync, S2cSyncWorld};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ClientPacket, ServerPacket};
use jx2_screens::host::{
    ScreenHost, LEGACY_INPUT_POS_HASH, LEGACY_MINIMAP_HASH, LEGACY_REGIONAL_MAP_HASH,
    LEGACY_WORLD_MAP_HASH,
};
use jx2_ui::render::{FontMetrics, SpriteDimensions};
use jx2_ui::{DrawItem, RectI, ShellResult, SpriteKey, WidgetFlags, WndClass};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

fn widget_rect(host: &ScreenHost, hash: u32, name: &str) -> RectI {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("screen 0x{hash:08x} must be open"));
    let id = screen
        .tree
        .find(name)
        .unwrap_or_else(|| panic!("widget {name} missing on 0x{hash:08x}"));
    screen.tree.widget(id).unwrap().absolute
}

fn widget_visible(host: &ScreenHost, hash: u32, name: &str) -> bool {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("screen 0x{hash:08x} must be open"));
    let id = screen
        .tree
        .find(name)
        .unwrap_or_else(|| panic!("widget {name} missing on 0x{hash:08x}"));
    !screen
        .tree
        .widget(id)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN)
}

fn click_point(
    host: &mut ScreenHost,
    x: i32,
    y: i32,
    now_ms: &mut u32,
    metrics: &FontMetrics,
) -> ShellResult {
    *now_ms += 16;
    let down = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (x as f32, y as f32),
        },
        *now_ms,
        metrics,
    );
    if down.opened.is_some() || down.closed.is_some() {
        return down;
    }
    *now_ms += 16;
    host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (x as f32, y as f32),
        },
        *now_ms,
        metrics,
    )
}

fn regional_jpg_quad_raw_src(host: &ScreenHost, metrics: &FontMetrics) -> (u32, Option<RectI>) {
    let panel = widget_rect(host, LEGACY_REGIONAL_MAP_HASH, "MapRect");
    host.draw_list(0, metrics)
        .items
        .into_iter()
        .find_map(|item| match item {
            DrawItem::Quad(q) if q.key != SpriteKey::SOLID && q.dst == panel => {
                Some((q.key.hash, q.src))
            }
            _ => None,
        })
        .expect("regional JPG quad must be drawn")
}

#[test]
fn minimap_flag_and_pan_scripts_toggle_chrome_visibility() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy data/ directory not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    assert!(h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_MINIMAP_HASH));
    assert!(!widget_visible(&h.host, LEGACY_MINIMAP_HASH, "txtFlagPos"));

    click_point_no_tick(&mut h.host, 790, 86, &mut h.now_ms, &metrics);
    h.host.tick(h.now_ms);
    assert!(widget_visible(&h.host, LEGACY_MINIMAP_HASH, "txtFlagPos"));

    click_point_no_tick(&mut h.host, 790, 86, &mut h.now_ms, &metrics);
    h.host.tick(h.now_ms);
    assert!(!widget_visible(&h.host, LEGACY_MINIMAP_HASH, "txtFlagPos"));

    click_point_no_tick(&mut h.host, 790, 47, &mut h.now_ms, &metrics);
    h.host.tick(h.now_ms);
    assert!(!widget_visible(&h.host, LEGACY_MINIMAP_HASH, "btnPandMap"));
    assert!(!widget_visible(&h.host, LEGACY_MINIMAP_HASH, "btnFlag"));
    assert!(widget_visible(&h.host, LEGACY_MINIMAP_HASH, "btnExpandMap"));

    click_point_no_tick(&mut h.host, 790, 47, &mut h.now_ms, &metrics);
    h.host.tick(h.now_ms);
    assert!(widget_visible(&h.host, LEGACY_MINIMAP_HASH, "btnPandMap"));
    assert!(widget_visible(&h.host, LEGACY_MINIMAP_HASH, "btnFlag"));
    assert!(!widget_visible(
        &h.host,
        LEGACY_MINIMAP_HASH,
        "btnExpandMap"
    ));
}

#[test]
fn regional_pan_arrows_step_8px_and_shift_radar_quad_src() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy data/ directory not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    let client_root = data_dir.parent().expect("data dir parent");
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
    h.host.set_world_vfs(Arc::new(vfs));

    let mps_x = 300 * 512 + 256;
    let mps_y = 300 * 1024 + 512;
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 300,
            region_id: RegionCoord::new(mps_x / 512, mps_y / 1024).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: economy_legacy_common::LOCAL_DW_ID,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 42,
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
            field_1f: 0,
            life: 100,
            field_27: 0,
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: mps_x,
            map_y: mps_y,
            state_flags: 0x0001,
            bag_silver: 100_000,
            storage_silver: 50_000,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "ThanhLong".to_string(),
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
    h.host.tick(h.now_ms);

    press_key(&mut h.host, KeyCode::Tab, &mut h.now_ms, &metrics);
    assert!(h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_REGIONAL_MAP_HASH));

    let (jpg_hash, initial_src) = regional_jpg_quad_raw_src(&h.host, &metrics);
    assert_eq!(initial_src, None);
    let (jpg_w, jpg_h) = h
        .source
        .borrow_mut()
        .canvas_size(jpg_hash)
        .expect("map 300 jpg canvas size");
    let panel = widget_rect(&h.host, LEGACY_REGIONAL_MAP_HASH, "MapRect");
    let center_x = ((jpg_w as i32) - panel.width) / 2;
    let center_y = ((jpg_h as i32) - panel.height) / 2;

    click_point_no_tick(&mut h.host, 771, 160, &mut h.now_ms, &metrics);
    click_point_no_tick(&mut h.host, 771, 160, &mut h.now_ms, &metrics);
    click_point_no_tick(&mut h.host, 653, 48, &mut h.now_ms, &metrics);

    let (src2_hash, src_after) = regional_jpg_quad_raw_src(&h.host, &metrics);
    assert_eq!(src2_hash, jpg_hash);
    let src = src_after.expect("panned regional map uses explicit src crop");
    assert_eq!(
        (src.x, src.y, src.width, src.height),
        (center_x + 16, center_y - 8, panel.width, panel.height),
        "expected (+16, -8) shift from center ({center_x}, {center_y}), got {src:?}"
    );

    press_key(&mut h.host, KeyCode::Escape, &mut h.now_ms, &metrics);
    assert!(!h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_REGIONAL_MAP_HASH));

    press_key(&mut h.host, KeyCode::Tab, &mut h.now_ms, &metrics);
    assert!(h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_REGIONAL_MAP_HASH));
    assert_eq!(regional_jpg_quad_raw_src(&h.host, &metrics).1, None);
}

#[test]
fn minimap_des_pos_opens_pak_input_pos_and_routes_256_512_automove() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy data/ directory not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    let opened = click_point(&mut h.host, 790, 104, &mut h.now_ms, &metrics);
    assert_eq!(opened.opened, Some(LEGACY_INPUT_POS_HASH));

    for name in ["editX", "editY"] {
        let id = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_INPUT_POS_HASH)
            .unwrap()
            .tree
            .find(name)
            .unwrap();
        let screen = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_INPUT_POS_HASH)
            .unwrap();
        let w = screen.tree.widget(id).unwrap();
        assert_eq!(w.class, WndClass::WndEdit);
        assert_eq!(w.absolute.height, 14);
    }

    let rx = widget_rect(&h.host, LEGACY_INPUT_POS_HASH, "editX");
    click_point_no_tick(
        &mut h.host,
        rx.center().x,
        rx.center().y,
        &mut h.now_ms,
        &metrics,
    );
    type_ascii(&mut h.host, "192", &mut h.now_ms, &metrics);

    let ry = widget_rect(&h.host, LEGACY_INPUT_POS_HASH, "editY");
    click_point_no_tick(&mut h.host, ry.x + 10, ry.y + 7, &mut h.now_ms, &metrics);
    type_ascii(&mut h.host, "193", &mut h.now_ms, &metrics);

    let ok_r = widget_rect(&h.host, LEGACY_INPUT_POS_HASH, "btnOk");
    let ok_center = ok_r.center();
    let closed = click_point(
        &mut h.host,
        ok_center.x,
        ok_center.y,
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(closed.closed, Some(LEGACY_INPUT_POS_HASH));

    let packets = h
        .host
        .world_session_mut()
        .expect("world session")
        .drain_outbound_packets();
    assert!(
        packets.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(C2sNpcCommandSync {
                param_x: 49_152,
                param_y: 98_816,
                ..
            })
        )),
        "expected MoveTo MPS (49152, 98816) before tick, got {packets:?}"
    );

    h.host.tick(h.now_ms);
    let screen = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_MINIMAP_HASH)
        .unwrap();
    let flag_id = screen.tree.find("txtFlagPos").unwrap();
    assert_eq!(
        screen
            .tree
            .widget(flag_id)
            .and_then(|w| w.props.get_text("$Text"))
            .as_deref(),
        Some("192/193")
    );
}

#[test]
fn world_map_input_pos_button_opens_and_confirms_coordinate_prompt() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy data/ directory not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    press_key(&mut h.host, KeyCode::KeyG, &mut h.now_ms, &metrics);
    assert!(h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_WORLD_MAP_HASH));

    let opened = click_point(&mut h.host, 185, 14, &mut h.now_ms, &metrics);
    assert_eq!(opened.opened, Some(LEGACY_INPUT_POS_HASH));

    let rx = widget_rect(&h.host, LEGACY_INPUT_POS_HASH, "editX");
    click_point_no_tick(
        &mut h.host,
        rx.center().x,
        rx.center().y,
        &mut h.now_ms,
        &metrics,
    );
    type_ascii(&mut h.host, "150", &mut h.now_ms, &metrics);

    let ry = widget_rect(&h.host, LEGACY_INPUT_POS_HASH, "editY");
    click_point_no_tick(&mut h.host, ry.x + 10, ry.y + 7, &mut h.now_ms, &metrics);
    type_ascii(&mut h.host, "200", &mut h.now_ms, &metrics);

    let ok_r = widget_rect(&h.host, LEGACY_INPUT_POS_HASH, "btnOk");
    let ok_center = ok_r.center();
    let closed = click_point(
        &mut h.host,
        ok_center.x,
        ok_center.y,
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(closed.closed, Some(LEGACY_INPUT_POS_HASH));

    let packets = h
        .host
        .world_session_mut()
        .expect("world session")
        .drain_outbound_packets();
    assert!(
        packets.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(C2sNpcCommandSync {
                param_x: 38_400,
                param_y: 102_400,
                ..
            })
        )),
        "expected MoveTo MPS (38400, 102400) before tick, got {packets:?}"
    );
}
