use std::path::Path;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_protocol::npc::{PackedNpcPosition, S2cNpcPosMinSync, S2cSyncWorld};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_screens::host::{world_item_layouts, ScreenHost};
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{DawnUiShell, LayoutLoader};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const LOCAL_PLAYER_ID: u32 = 0x1001;
const VIEWPORT: (u32, u32) = (1024, 768);

fn base_client_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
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

fn setup_world_host() -> ScreenHost {
    let base_vfs = base_client_vfs();
    let sim = WorldSimulation::new(Arc::clone(&base_vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &base_vfs, None)
        .expect("attach_world_items should succeed");
    host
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

fn pos_min_packet(id: u32, mps_x: u32, mps_y: u32) -> ServerPacket {
    ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
        id,
        position: PackedNpcPosition {
            mps_x,
            mps_y,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        flags1: 0,
        flags2: 0,
    })
}

#[test]
fn stationary_local_player_repeated_pos_min_keeps_camera_focus_invariant() {
    let mut host = setup_world_host();

    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: 0,
            weather: 0,
            reserved: [0u8; 4],
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_PLAYER_ID,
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
            field_27: 100,
            mana: 100,
            field_2f: 0,
            attr_11_raw: 100,
            field_33: 0,
            map_x: 512,
            map_y: 512,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "StationaryHero".to_string(),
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

    let mut now_ms = 1000u32;
    host.tick(now_ms);
    let baseline_cam = host.world_camera().expect("world camera").clone();

    // Simulate 6-tick (333 ms) periodic S2C 0x25 packets with residual delta = 3 and delta = 400.
    for &(dx, dy) in &[(3i32, -3i32), (3, -3), (3, -3), (400, -400), (3, -3)] {
        feed_s2c(
            &mut host,
            &pos_min_packet(LOCAL_PLAYER_ID, (512 + dx) as u32, (512 + dy) as u32),
        );
        for _ in 0..10 {
            now_ms += 33;
            host.tick(now_ms);
            let session = host.world_session().expect("session");
            assert_eq!(session.reconciler.offset(LOCAL_PLAYER_ID), (0.0, 0.0));
            let cam = host.world_camera().expect("world camera");
            assert_eq!(
                (cam.focus_x, cam.focus_y, cam.focus_z),
                (
                    baseline_cam.focus_x,
                    baseline_cam.focus_y,
                    baseline_cam.focus_z
                ),
                "camera focus must remain strictly invariant for stationary local player"
            );
        }
    }
}
