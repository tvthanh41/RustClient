use std::path::Path;
use std::sync::Arc;

use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_protocol::npc::{S2cNpcTagValueSync, S2cSyncWorld};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_screens::host::{
    compose_legacy_f5_layout, world_item_layouts, ScreenHost, LEGACY_F5_FRAME_HASH,
};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{DawnUiShell, LayoutLoader};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, WorldSimulation};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const REAL_DISK_DIR: &str = r"D:\Games\Volam\Client-2021-Offline";
const VIEWPORT: (u32, u32) = (800, 600);

fn pak_vfs(pak_names: &[&str]) -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(REAL_DISK_DIR, FindFileMode::PakFirst);
    for pak_name in pak_names {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "required pak missing: {}",
            pak_path.display()
        );
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    let session = host
        .world_session_mut()
        .expect("world session must be attached");
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly"
    );
}

fn feed_learned_skill_raw(host: &mut ScreenHost, skill_id: u16, level: u16) {
    let mut frame = [0x32u8, 3, 0, 0, 0, 0];
    frame[2..4].copy_from_slice(&skill_id.to_le_bytes());
    frame[4..6].copy_from_slice(&level.to_le_bytes());
    let session = host
        .world_session_mut()
        .expect("world session must be attached");
    assert!(
        session.feed_network_frame(&frame),
        "0x32/3 frame must apply cleanly"
    );
}

#[test]
fn f5_skill_tooltip_renders_live_attack_and_fatal_strike_proc_rate_within_wrapped_bounds() {
    let vfs = pak_vfs(&[
        "settings.pak",
        "script.pak",
        "update_c.pak",
        "shiina.pak",
        "ui.pak",
        "image.pak",
        "uimage.pak",
    ]);
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    let archives = vec![
        PakArchive::open(data_dir.join("shiina.pak")).unwrap(),
        PakArchive::open(data_dir.join("update_c.pak")).unwrap(),
        PakArchive::open(data_dir.join("ui.pak")).unwrap(),
    ];
    let frame_doc = LayoutLoader::from_archive_hashes(&[LEGACY_F5_FRAME_HASH], &archives)
        .unwrap()
        .by_hash(LEGACY_F5_FRAME_HASH)
        .unwrap()
        .clone();
    let pad_doc = LayoutLoader::from_archive_hashes(&[0xf2ac_33c8], &archives)
        .unwrap()
        .by_hash(0xf2ac_33c8)
        .unwrap()
        .clone();
    let jump_doc = LayoutLoader::from_archive_hashes(&[0xedd1_0ced], &archives)
        .unwrap()
        .by_hash(0xedd1_0ced)
        .unwrap()
        .clone();
    let composed_f5 = compose_legacy_f5_layout(&frame_doc, &pad_doc, Some(&jump_doc));
    let mut docs = world_item_layouts();
    docs.push(composed_f5);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.set_world_vfs(Arc::clone(&vfs));
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items should succeed");

    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 42,
            camp: 11,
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
            map_x: 0,
            map_y: 0,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Hero".to_string(),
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
    // Sync S2C 0x34 outer attack (100, 120) and fatal_strike = 50.
    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1001,
            pairs: vec![
                (0x14, 0),
                (0x15, 100),
                (0x16, 0),
                (0x17, 100),
                (0x24, 0),
                (0x25, 120),
                (0x26, 0),
                (0x27, 100),
                (0x3c, 50 << 8),
            ],
        }),
    );
    // Route 11: SkillBox_2 is Thông Tý Quyền (ID = 105) at level 5.
    feed_learned_skill_raw(&mut host, 105, 5);

    let metrics = FixedMetrics { per_char: 7 };
    let open_res = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F5,
            is_repeat: false,
        },
        10,
        &metrics,
    );
    assert_eq!(open_res.opened, Some(LEGACY_F5_FRAME_HASH));

    let box2_rect = {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("legacy F5 open");
        let id = f5.tree.find("SkillBox_2").expect("missing SkillBox_2");
        f5.tree.widget(id).unwrap().absolute
    };

    let move_res = host.handle_input(
        &InputEvent::MouseMove {
            logical: (box2_rect.center().x as f32, box2_rect.center().y as f32),
            physical: (box2_rect.center().x as f64, box2_rect.center().y as f64),
        },
        20,
        &metrics,
    );
    assert!(move_res.redraw);

    let draw = host.draw_list(20, &metrics);
    let tip = draw
        .texts()
        .find(|t| t.text.as_ref().contains("Thông Tý Quyền"))
        .expect("tooltip for Thông Tý Quyền must render");

    assert!(
        tip.text
            .as_ref()
            .contains("Lực tấn công cơ bản <color=Blue1>165"),
        "expected live outer_attack 165 in {:?}",
        tip.text
    );
    assert!(
        tip.text
            .as_ref()
            .contains("Tỷ lệ xuất hiện <color=Blue0>47%"),
        "expected live fatal_strike proc rate 47% in {:?}",
        tip.text
    );

    let box_width = tip.rect.width + 12;
    assert!(
        (156..=300).contains(&box_width),
        "tooltip box width {box_width} must be in 156..=300"
    );
    assert_eq!(tip.row_space, 1);
    assert!(tip.rect.height > 0);
    assert_eq!(
        tip.scissor.height, tip.rect.height,
        "tooltip text height must not be clipped"
    );
}
