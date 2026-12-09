use std::cell::RefCell;
use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use bytes::BytesMut;
use jx2_app::GameSession;
use jx2_audio::AudioEngine;
use jx2_nav::BarrierResult;
use jx2_net::build_account_begin;
use jx2_net::codec::framer::{encode_frame, PacketFramer};
use jx2_net::transport::{FramedReader, FramedWriter};
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BISHOP_LOGIN_BODY_LENGTH, BISHOP_LOGIN_PACKET_SIZE, BISHOP_LOGIN_SUCCESS,
    BISHOP_OPCODE_ENTER_GAME, BISHOP_OPCODE_LOGIN, BISHOP_OPCODE_ROLE_LIST, BISHOP_ROLE_ENTRY_SIZE,
    BISHOP_ROLE_LIST_HEADER_SIZE, BISHOP_ROLE_NAME_SIZE,
};
use jx2_protocol::game_login::{GAME_LOGIN_BODY_SIZE, GAME_LOGIN_OPCODE};
use jx2_protocol::npc::{PackedNpcPosition, S2cNpcPosMinSync, S2cSyncWorld};
use jx2_protocol::obj::{S2cObjAddSync, S2cObjSyncPayload};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::social::{C2sNotify, C2sNotifyEnvelope, S2cPlayerShowChat};
use jx2_protocol::{C2sExtendChat, ClientPacket, ProtocolDispatcher, ServerPacket};
use jx2_render::coords::RegionCoord;
use jx2_render::map_data::ObstacleKind;
use jx2_screens::bishop_session::RealmEntry;
use jx2_screens::host::{startup_fonts, world_item_layouts, ScreenHost, WorldBootstrap};
use jx2_screens::login::LOGIN_SCREEN_HASH;
use jx2_screens::role_select::ROLE_SELECT_HASH;
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{DawnUiShell, LayoutLoader};
use jx2_vfs::{
    hash_bytes, FindFileMode, PakArchive, VirtualFileSystem, MAGIC_PACK, PAK_HEADER_SIZE,
};
use jx2_world::{
    build_overhead_with_offset, NpcCommand, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const LOCAL_PLAYER_ID: u32 = 7001;
const TEST_SEND_KEY: u32 = 0x1122_3344;
const TEST_RECV_KEY: u32 = 0x5566_7788;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "jx2_world_tick_map_{tag}_{}_{}",
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn tiny_wav(sample_rate: u32, num_samples: u32) -> Vec<u8> {
    let data_size = num_samples * 2;
    let riff_size = 36 + data_size;
    let mut wav = Vec::with_capacity((44 + data_size) as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_size.to_le_bytes());
    wav.resize((44 + data_size) as usize, 0);
    wav
}

fn build_synthetic_pak(entries: &[(&[u8], Vec<u8>)]) -> PakArchive {
    let mut records: Vec<(u32, Vec<u8>)> = entries
        .iter()
        .map(|(path, data)| (hash_bytes(path), data.clone()))
        .collect();
    records.sort_by_key(|(hash, _)| *hash);

    let data_offset = PAK_HEADER_SIZE as u32;
    let mut blob = vec![0u8; PAK_HEADER_SIZE];
    let mut index_entries: Vec<(u32, u32, u32)> = Vec::with_capacity(records.len());

    for (hash, data) in &records {
        let offset = blob.len() as u32;
        blob.extend_from_slice(data);
        index_entries.push((*hash, offset, data.len() as u32));
    }

    let index_offset = blob.len() as u32;
    for (hash, offset, size) in &index_entries {
        blob.extend_from_slice(&hash.to_le_bytes());
        blob.extend_from_slice(&offset.to_le_bytes());
        blob.extend_from_slice(&size.to_le_bytes());
        blob.extend_from_slice(&size.to_le_bytes());
    }

    blob[0..4].copy_from_slice(&MAGIC_PACK.to_le_bytes());
    blob[4..8].copy_from_slice(&(records.len() as u32).to_le_bytes());
    blob[8..12].copy_from_slice(&index_offset.to_le_bytes());
    blob[12..16].copy_from_slice(&data_offset.to_le_bytes());

    PakArchive::from_bytes(blob).expect("valid synthetic PAK")
}

fn build_region_c_bytes(blocked_cells: &[(usize, usize, i32)]) -> Vec<u8> {
    let mut section0 = vec![0u8; 16 * 32 * 4];
    for &(cx, cy, raw) in blocked_cells {
        let idx = (cx * 32 + cy) * 4;
        section0[idx..idx + 4].copy_from_slice(&raw.to_le_bytes());
    }

    let mut out = Vec::with_capacity(4 + 8 + section0.len());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(section0.len() as u32).to_le_bytes());
    out.extend_from_slice(&section0);
    out
}

fn synthetic_map_vfs() -> Arc<VirtualFileSystem> {
    let map_list_ini =
        b"[List]\r\n100=test_small\r\n100_name=Small\r\n200=test_other\r\n200_name=Other\r\n"
            .to_vec();
    let small_wor = b"[MAIN]\r\nrect=0,0,2,2\r\nIsInDoor=0\r\n".to_vec();
    let other_wor = b"[MAIN]\r\nrect=0,0,1,1\r\nIsInDoor=0\r\n".to_vec();

    let region_0_0 = build_region_c_bytes(&[(2, 3, 1)]);
    let region_2_0 = build_region_c_bytes(&[(1, 1, 1), (4, 6, 3)]);
    let other_0_0 = build_region_c_bytes(&[(5, 5, 1)]);

    let pak = build_synthetic_pak(&[
        (br"\maps\map_list.ini", map_list_ini),
        (br"\maps\test_small.wor", small_wor),
        (br"\maps\test_other.wor", other_wor),
        (br"\maps\test_small\v_000\000_Region_C.dat", region_0_0),
        (br"\maps\test_small\v_000\002_Region_C.dat", region_2_0),
        (br"\maps\test_other\v_000\000_Region_C.dat", other_0_0),
    ]);

    let mut vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    vfs.add_package(pak);
    Arc::new(vfs)
}

fn setup_audio_fixture(tag: &str) -> (TempDir, Arc<VirtualFileSystem>, Rc<RefCell<AudioEngine>>) {
    let tmp = TempDir::new(tag);
    let bgm_wav = tiny_wav(44_100, 4_410);
    let pak = build_synthetic_pak(&[
        (
            br"\settings\sound_list.txt",
            b"[Ui]\n2=\\Sound\\click.wav\n".to_vec(),
        ),
        (
            br"\settings\music_list.ini",
            b"[LIST]\nMusic_001=music\\map100.wav\nMusic_002=music\\map200.wav\n\n[MAP]\nMap_100=1\nMap_200=2\n"
                .to_vec(),
        ),
        (
            b"\\ui\\\xd4\xd3\xbb\xe2.ini",
            b"[JustLaunched]\nTitleMusicCount=1\nTitleMusic_0=\\music\\title.wav\n".to_vec(),
        ),
        (br"\Sound\click.wav", tiny_wav(48_000, 8)),
        (br"\music\title.wav", bgm_wav.clone()),
        (br"\music\map100.wav", bgm_wav.clone()),
        (br"\music\map200.wav", bgm_wav),
    ]);

    let mut vfs = VirtualFileSystem::new(tmp.path(), FindFileMode::PakFirst);
    vfs.add_package(pak);
    let vfs = Arc::new(vfs);
    let engine = AudioEngine::mock(Arc::clone(&vfs))
        .expect("mock audio engine")
        .with_config_root(tmp.path())
        .expect("audio config root");
    (tmp, vfs, Rc::new(RefCell::new(engine)))
}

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

fn world_host_with_synthetic_map(
    audio: Option<(Rc<RefCell<AudioEngine>>, &Arc<VirtualFileSystem>)>,
) -> ScreenHost {
    let base_vfs = base_client_vfs();
    let sim = WorldSimulation::new(Arc::clone(&base_vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    if let Some((engine, audio_vfs)) = audio {
        host.set_audio_engine(engine, Some(audio_vfs));
    }
    host.attach_world_items(session, &base_vfs, None)
        .expect("attach_world_items should succeed");
    host.set_world_vfs(synthetic_map_vfs());
    host
}

fn encode_s2c(packet: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec()
}

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let bytes = encode_s2c(packet);
    let session = host
        .world_session_mut()
        .expect("world session must be attached");
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly"
    );
}

fn sync_world_packet(subworld_id: u32) -> ServerPacket {
    ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id,
        region_id: 0,
        weather: 0,
        reserved: [0u8; 4],
    })
}

fn player_normal_packet(player_id: u32, map_x: i32, map_y: i32) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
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
        map_x,
        map_y,
        state_flags: 0x0001,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: "TickHero".to_string(),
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
    }))
}

#[test]
fn sync_world_and_player_sync_populate_obstacle_grid_and_stream_regions() {
    let mut host = world_host_with_synthetic_map(None);

    feed_s2c(&mut host, &sync_world_packet(100));
    feed_s2c(&mut host, &player_normal_packet(LOCAL_PLAYER_ID, 64, 64));

    assert_eq!(
        host.world_map_runtime()
            .expect("map runtime")
            .active_map_id(),
        None
    );
    assert!(host
        .world_session()
        .expect("session")
        .sim
        .world
        .obstacle_grid
        .is_none());
    assert!(host.last_render_frame().is_none());

    host.tick(100);

    assert_eq!(
        host.world_map_runtime()
            .expect("map runtime")
            .active_map_id(),
        Some(100)
    );
    assert!(host.last_render_frame().is_some());
    {
        let grid = host
            .world_session()
            .expect("session")
            .sim
            .world
            .obstacle_grid
            .as_ref()
            .expect("ObstacleGrid must be populated after S2C 0x22 + 0x23 + tick");
        assert_eq!(
            grid.get_cell_barrier(RegionCoord::new(0, 0), 2, 3),
            BarrierResult::Blocked(ObstacleKind::Normal)
        );
        assert_eq!(
            grid.get_cell_barrier(RegionCoord::new(0, 0), 4, 5),
            BarrierResult::Clear
        );
        assert!(!grid.has_region(RegionCoord::new(2, 0)));
    }

    // Move local player into region (2, 0) and tick -> update_focus_regions streams it into ObstacleGrid.
    feed_s2c(
        &mut host,
        &player_normal_packet(LOCAL_PLAYER_ID, 2 * 512 + 64, 64),
    );
    host.tick(156);
    {
        let grid = host
            .world_session()
            .expect("session")
            .sim
            .world
            .obstacle_grid
            .as_ref()
            .expect("ObstacleGrid must stay populated after region crossing");
        assert!(grid.has_region(RegionCoord::new(2, 0)));
        assert_eq!(
            grid.get_cell_barrier(RegionCoord::new(2, 0), 1, 1),
            BarrierResult::Blocked(ObstacleKind::Normal)
        );
        assert_eq!(
            grid.get_cell_barrier(RegionCoord::new(2, 0), 4, 6),
            BarrierResult::Blocked(ObstacleKind::Jump)
        );
    }

    // Switch map via S2C 0x22 -> map 200 replaces ObstacleGrid cleanly.
    feed_s2c(&mut host, &sync_world_packet(200));
    feed_s2c(&mut host, &player_normal_packet(LOCAL_PLAYER_ID, 64, 64));
    host.tick(212);
    assert_eq!(
        host.world_map_runtime()
            .expect("map runtime")
            .active_map_id(),
        Some(200)
    );
    let grid = host
        .world_session()
        .expect("session")
        .sim
        .world
        .obstacle_grid
        .as_ref()
        .expect("map 200 ObstacleGrid must be populated");
    assert_eq!(
        grid.get_cell_barrier(RegionCoord::new(0, 0), 5, 5),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );
    assert_eq!(
        grid.get_cell_barrier(RegionCoord::new(0, 0), 2, 3),
        BarrierResult::Clear
    );
}

#[test]
fn tick_steps_18_tps_single_clock_advance_camera_visual_mps_frame_cache_and_map_bgm() {
    let (_tmp, audio_vfs, audio) = setup_audio_fixture("tick_18tps");
    let mut host = world_host_with_synthetic_map(Some((Rc::clone(&audio), &audio_vfs)));

    let title_hash = hash_bytes(b"\\music\\title.wav");
    let map100_hash = hash_bytes(b"\\music\\map100.wav");
    let map200_hash = hash_bytes(b"\\music\\map200.wav");

    assert!(host.audio_director().expect("audio").is_in_title_mode());
    assert_eq!(audio.borrow().current_music_hash(), Some(title_hash));

    feed_s2c(&mut host, &sync_world_packet(100));
    feed_s2c(&mut host, &player_normal_packet(LOCAL_PLAYER_ID, 512, 512));
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(2, 0xFFFF_FFFF, "Clock probe")),
    );

    let initial_remaining_ms = host
        .world_session()
        .expect("session")
        .news_marquee_view()
        .expect("news marquee active")
        .remaining_ms;

    // First tick initializes last_tick_ms (dt = 0): triggers map 100 load + BGM switch + initial RenderFrame.
    host.tick(1000);
    assert_eq!(host.world_session().unwrap().sim.loop_rate, 0);
    assert_eq!(host.world_session().unwrap().game_loop.total_ticks(), 0);
    assert_eq!(
        host.world_session()
            .unwrap()
            .news_marquee_view()
            .unwrap()
            .remaining_ms,
        initial_remaining_ms,
        "initial baseline tick must advance session_clock_ms by 0ms"
    );
    assert!(host.last_render_frame().is_some());
    assert_eq!(host.audio_director().unwrap().active_map_id(), Some(100));
    assert!(!host.audio_director().unwrap().is_in_title_mode());
    assert_eq!(audio.borrow().current_music_hash(), Some(map100_hash));

    // Inject a small S2C 0x25 position drift on local player -> creates SmoothDrift visual offset.
    feed_s2c(
        &mut host,
        &ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: LOCAL_PLAYER_ID,
            position: PackedNpcPosition {
                mps_x: 552,
                mps_y: 488,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            flags1: 0,
            flags2: 0,
        }),
    );

    // Step 1 frame of 16ms: verify camera follows visual_entity_mps (not raw authoritative mps_pos).
    host.tick(1016);
    {
        let session = host.world_session().unwrap();
        let local_key = session.sim.world.local_player.expect("local player");
        let raw_mps = session.sim.world.get(local_key).unwrap().mps_pos();
        let visual_mps = session
            .visual_entity_mps(LOCAL_PLAYER_ID)
            .expect("visual_entity_mps");
        assert_ne!(
            visual_mps.0.round() as i32,
            raw_mps.x,
            "S2C 0x25 smooth drift must produce a nonzero visual offset"
        );
        let cam = host.world_camera().expect("world camera");
        assert_eq!(cam.focus_x, visual_mps.0.round() as i32);
        assert_eq!(cam.focus_y, visual_mps.1.round() as i32);
        assert_eq!(audio.borrow().listener().x, visual_mps.0);
        assert_eq!(audio.borrow().listener().y, visual_mps.1);
    }

    // Step 9 more frames of 56ms each -> total clamped elapsed = 16 + 9 * 56 = 520ms.
    // At 18 TPS (55.555... ms/tick), floor(520 / 55.555...) == 9 simulation ticks.
    let mut now_ms = 1016u32;
    for _ in 0..9 {
        now_ms += 56;
        host.tick(now_ms);
    }

    let expected_elapsed_ms = 16 + 9 * 56;
    let session = host.world_session().unwrap();
    assert_eq!(session.sim.loop_rate, 9);
    assert_eq!(session.game_loop.total_ticks(), 9);
    let actual_clock_advance = initial_remaining_ms
        - session
            .news_marquee_view()
            .expect("marquee still active")
            .remaining_ms;
    assert_eq!(
        actual_clock_advance, expected_elapsed_ms,
        "session_clock_ms must advance exactly once by total clamped dt (no double-advance)"
    );
    assert!(host.last_render_frame().is_some());

    // Map transition to map 200 switches map BGM automatically during ScreenHost::tick.
    feed_s2c(&mut host, &sync_world_packet(200));
    feed_s2c(&mut host, &player_normal_packet(LOCAL_PLAYER_ID, 128, 128));
    now_ms += 56;
    host.tick(now_ms);
    assert_eq!(host.audio_director().unwrap().active_map_id(), Some(200));
    assert_eq!(audio.borrow().current_music_hash(), Some(map200_hash));
}

#[test]
fn dt_2000ms_spike_clamps_to_250ms_cleanly() {
    let mut host = world_host_with_synthetic_map(None);

    feed_s2c(&mut host, &sync_world_packet(100));
    feed_s2c(&mut host, &player_normal_packet(LOCAL_PLAYER_ID, 256, 256));
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(2, 0xFFFF_FFFF, "Spike probe")),
    );

    let initial_remaining_ms = host
        .world_session()
        .unwrap()
        .news_marquee_view()
        .expect("marquee active")
        .remaining_ms;

    host.tick(1000);
    assert_eq!(host.world_session().unwrap().sim.loop_rate, 0);

    // 2000ms frame spike advances wall-clock timers accurately while GameLoop caps 18 TPS steps at 5.
    host.tick(3000);

    let session = host.world_session().unwrap();
    let elapsed_clock_ms = initial_remaining_ms
        - session
            .news_marquee_view()
            .expect("marquee still active")
            .remaining_ms;
    assert_eq!(
        elapsed_clock_ms, 2000,
        "dt = 2000ms spike must advance wall-clock session_clock_ms by full 2000ms"
    );
    assert_eq!(
        session.sim.loop_rate, 5,
        "2000ms delta at 18 TPS must cap at DEFAULT_MAX_TICKS_PER_FRAME (5 ticks)"
    );
    assert_eq!(session.game_loop.total_ticks(), 5);
    assert!(host.last_render_frame().is_some());
}

fn build_verify_result(result_code: u32, account: &str) -> [u8; BISHOP_LOGIN_PACKET_SIZE] {
    let mut bytes = [0u8; BISHOP_LOGIN_PACKET_SIZE];
    bytes[0] = BISHOP_OPCODE_LOGIN;
    bytes[1..3].copy_from_slice(&BISHOP_LOGIN_BODY_LENGTH.to_le_bytes());
    bytes[3..7].copy_from_slice(&result_code.to_le_bytes());
    let acct_bytes = account.as_bytes();
    let len = acct_bytes.len().min(32);
    bytes[7..7 + len].copy_from_slice(&acct_bytes[..len]);
    bytes[0x6B..0x6F].copy_from_slice(&309u32.to_le_bytes());
    bytes[0x6F..0x73].copy_from_slice(&2u32.to_le_bytes());
    bytes
}

fn build_role_list_body(name: &str) -> Vec<u8> {
    let mut body = vec![0u8; BISHOP_ROLE_LIST_HEADER_SIZE + BISHOP_ROLE_ENTRY_SIZE];
    body[0] = BISHOP_OPCODE_ROLE_LIST;
    body[0x0A] = 1;
    let bytes = name.as_bytes();
    let len = bytes.len().min(BISHOP_ROLE_NAME_SIZE);
    body[BISHOP_ROLE_LIST_HEADER_SIZE..BISHOP_ROLE_LIST_HEADER_SIZE + len]
        .copy_from_slice(&bytes[..len]);
    body
}

fn build_enter_game_info_body(name: &str, game_port: u16) -> [u8; 59] {
    let mut body = [0u8; 59];
    body[0] = BISHOP_OPCODE_ENTER_GAME;
    let bytes = name.as_bytes();
    let len = bytes.len().min(32);
    body[1..1 + len].copy_from_slice(&bytes[..len]);
    body[33..37].copy_from_slice(&1u32.to_le_bytes());
    body[37..41].copy_from_slice(&7u32.to_le_bytes());
    body[41..45].copy_from_slice(&0x1111_2222u32.to_le_bytes());
    body[45..51].copy_from_slice(&[0x00, 0x0C, 0x29, 0x11, 0x22, 0x33]);
    body[53..57].copy_from_slice(&[127, 0, 0, 1]);
    body[57..59].copy_from_slice(&game_port.to_le_bytes());
    body
}

async fn send_bishop_handshake(stream: &mut TcpStream) -> std::io::Result<()> {
    let handshake = build_account_begin(TEST_SEND_KEY, TEST_RECV_KEY);
    let frame = encode_frame(FramerMode::Standard, None, &handshake).expect("encode handshake");
    stream.write_all(&frame).await?;
    stream.flush().await
}

async fn read_next_c2s_frame(stream: &mut TcpStream, framer: &mut PacketFramer) -> Option<Vec<u8>> {
    let mut buf = [0u8; 1024];
    loop {
        if let Some(frame) = framer.poll_next().expect("valid frame") {
            return Some(frame.payload.to_vec());
        }
        let n = stream.read(&mut buf).await.ok()?;
        if n == 0 {
            return None;
        }
        framer.feed(&buf[..n]);
    }
}

fn spawn_mock_game_server(
    rt: &Runtime,
    initial_frame: Vec<u8>,
    extra_s2c_frames: Vec<Vec<u8>>,
) -> (SocketAddr, mpsc::Receiver<ClientPacket>) {
    let listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind mock game server");
    let addr = listener.local_addr().expect("game server local_addr");
    let (c2s_tx, c2s_rx) = mpsc::channel();

    rt.spawn(async move {
        let Ok((stream, _)) = listener.accept().await else {
            return;
        };
        let (read_half, write_half) = stream.into_split();
        let mut reader = FramedReader::new(read_half, FramerMode::WithIdentify4, 65535);
        let mut writer = FramedWriter::new(write_half, FramerMode::Standard);

        let handshake = build_account_begin(TEST_SEND_KEY, TEST_RECV_KEY);
        if writer
            .write_packet(BytesMut::from(&handshake[..]))
            .await
            .is_err()
        {
            return;
        }
        writer.set_framer_mode(FramerMode::Standard4);

        let Ok(login_frame) = reader.read_packet().await else {
            return;
        };
        assert_eq!(login_frame.len(), GAME_LOGIN_BODY_SIZE);
        assert_eq!(login_frame[0], GAME_LOGIN_OPCODE);

        if writer
            .write_packet(BytesMut::from(&initial_frame[..]))
            .await
            .is_err()
        {
            return;
        }
        for payload in extra_s2c_frames {
            if writer
                .write_packet(BytesMut::from(&payload[..]))
                .await
                .is_err()
            {
                return;
            }
        }

        let mut dispatcher = ProtocolDispatcher::new();
        while let Ok(frame) = reader.read_packet().await {
            if let Ok(pkt) = dispatcher.decode_c2s(&frame) {
                if matches!(pkt, ClientPacket::SyncTime { .. }) {
                    continue;
                }
                let _ = c2s_tx.send(pkt);
            }
        }
    });

    (addr, c2s_rx)
}

fn spawn_mock_bishop_server(rt: &Runtime, game_port: u16) -> SocketAddr {
    let listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind mock bishop");
    let addr = listener.local_addr().expect("bishop local_addr");

    rt.spawn(async move {
        let Ok((mut stream, _)) = listener.accept().await else {
            return;
        };
        if send_bishop_handshake(&mut stream).await.is_err() {
            return;
        }
        let mut framer = PacketFramer::new(FramerMode::WithIdentify4);

        let Some(_login_payload) = read_next_c2s_frame(&mut stream, &mut framer).await else {
            return;
        };

        let verify = build_verify_result(BISHOP_LOGIN_SUCCESS, "tester");
        let f1 = encode_frame(FramerMode::Standard4, None, &verify).unwrap();
        let _ = stream.write_all(&f1).await;

        let roles = build_role_list_body("hero_a");
        let f2 = encode_frame(FramerMode::Standard4, None, &roles).unwrap();
        let _ = stream.write_all(&f2).await;
        let _ = stream.flush().await;

        while let Some(payload) = read_next_c2s_frame(&mut stream, &mut framer).await {
            if payload.first().copied() == Some(BISHOP_OPCODE_ENTER_GAME) {
                let enter_info = build_enter_game_info_body("hero_a", game_port);
                let f3 = encode_frame(FramerMode::Standard4, None, &enter_info).unwrap();
                let _ = stream.write_all(&f3).await;
                let _ = stream.flush().await;
                break;
            }
        }

        tokio::time::sleep(Duration::from_secs(2)).await;
    });

    addr
}

fn click_at(host: &mut ScreenHost, x: f64, y: f64, now_ms: u32, metrics: &FontMetrics<'_>) {
    let device_id = DeviceId::dummy();
    let _ = host.handle_window_event(
        &WindowEvent::CursorMoved {
            device_id,
            position: PhysicalPosition::new(x, y),
        },
        now_ms,
        metrics,
    );
    let _ = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Pressed,
            button: MouseButton::Left,
        },
        now_ms,
        metrics,
    );
    let _ = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Released,
            button: MouseButton::Left,
        },
        now_ms,
        metrics,
    );
}

fn type_ascii(host: &mut ScreenHost, text: &str, start_ms: u32, metrics: &FontMetrics<'_>) {
    for (idx, ch) in text.chars().enumerate() {
        let key = PhysicalKey::Code(match ch {
            'a'..='z' => match ch {
                'a' => WinitKeyCode::KeyA,
                'e' => WinitKeyCode::KeyE,
                'r' => WinitKeyCode::KeyR,
                's' => WinitKeyCode::KeyS,
                't' => WinitKeyCode::KeyT,
                _ => WinitKeyCode::KeyA,
            },
            '1' => WinitKeyCode::Digit1,
            '2' => WinitKeyCode::Digit2,
            '3' => WinitKeyCode::Digit3,
            _ => WinitKeyCode::Space,
        });
        let s = ch.to_string();
        let now_ms = start_ms + idx as u32;
        let _ = host.handle_keyboard_input(
            key,
            ElementState::Pressed,
            false,
            Some(&s),
            now_ms,
            metrics,
        );
        let _ =
            host.handle_keyboard_input(key, ElementState::Released, false, None, now_ms, metrics);
    }
}

#[test]
fn connected_tick_flushes_outbound_packets_after_tick_and_return_to_login_resets_runtime() {
    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");

    let base_vfs = base_client_vfs();
    let item_data_id = {
        let raw = base_vfs
            .read_file(jx2_world::OBJ_DATA_TABLE_PATH)
            .expect(r"\settings\object.txt must exist in base_client_vfs");
        raw.split(|&b| b == b'\n')
            .skip(1)
            .find_map(|line| {
                let line = line.strip_suffix(b"\r").unwrap_or(line);
                let mut cols = line.split(|&b| b == b'\t');
                let col0 = cols.next()?.trim_ascii();
                let col1 = cols.next()?.trim_ascii();
                (!col0.is_empty() && col1 == b"Item").then(|| hash_bytes(col0) as i32)
            })
            .expect(r"\settings\object.txt must contain at least one Item row")
    };

    let first_sync = encode_s2c(&sync_world_packet(100));
    let player_sync = encode_s2c(&player_normal_packet(LOCAL_PLAYER_ID, 64, 64));
    let ground_obj = encode_s2c(&ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(
        S2cObjSyncPayload {
            dir: 0,
            obj_id: 4242,
            data_id: item_data_id,
            map_x: 320,
            map_y: 64,
            param1: 0,
            param0: 1,
            state: 0,
            color_or_flag: 0,
            sound_flag: false,
            have_name: true,
            raw_name: b"TestDrop".to_vec(),
        },
    ))));

    let sync_end = encode_s2c(&ServerPacket::SyncEnd);

    let (game_addr, c2s_rx) =
        spawn_mock_game_server(&rt, first_sync, vec![player_sync, ground_obj, sync_end]);
    let bishop_addr = spawn_mock_bishop_server(&rt, game_addr.port());

    let (_tmp, audio_vfs, audio) = setup_audio_fixture("connected_flush");
    let title_hash = hash_bytes(b"\\music\\title.wav");
    let map100_hash = hash_bytes(b"\\music\\map100.wav");

    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TestRealm".to_string(),
        addr: bishop_addr,
    }];
    let mut host = ScreenHost::with_login(VIEWPORT, realms, None).expect("login host");
    host.set_audio_engine(Rc::clone(&audio), Some(&audio_vfs));
    host.set_world_bootstrap(WorldBootstrap {
        vfs: base_vfs,
        tables: None,
    });
    host.set_world_vfs(synthetic_map_vfs());

    assert_eq!(audio.borrow().current_music_hash(), Some(title_hash));

    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);

    // Log in via synthetic login screen and enter role "hero_a".
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LOGIN_SCREEN_HASH));
    click_at(&mut host, 400.0, 241.0, 10, &metrics);
    type_ascii(&mut host, "tester", 20, &metrics);
    click_at(&mut host, 400.0, 281.0, 30, &metrics);
    type_ascii(&mut host, "123", 40, &metrics);
    click_at(&mut host, 306.0, 328.0, 50, &metrics);

    let mut now_ms = 60u32;
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        now_ms += 16;
        host.tick(now_ms);
        if host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == ROLE_SELECT_HASH)
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == ROLE_SELECT_HASH),
        "role select screen must open"
    );

    // Select row 0 ("hero_a" at x=220+16..+160, y=140+44..+24) and click EnterBtn center.
    now_ms += 16;
    click_at(&mut host, 250.0, 196.0, now_ms, &metrics);
    let (enter_x, enter_y) = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == ROLE_SELECT_HASH)
            .expect("role select screen");
        let id = screen.tree.find("EnterBtn").expect("EnterBtn");
        let rect = screen.tree.widget(id).expect("EnterBtn widget").absolute;
        (
            f64::from(rect.x + rect.width / 2),
            f64::from(rect.y + rect.height / 2),
        )
    };
    now_ms += 16;
    click_at(&mut host, enter_x, enter_y, now_ms, &metrics);

    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        now_ms += 16;
        host.tick(now_ms);
        if host.is_in_world()
            && host.world_session().is_some_and(|s| {
                s.sim.world.ground_objects.get(4242).is_some() && s.sync_end_received()
            })
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(host.is_in_world(), "host must enter live world");
    assert_eq!(host.world_map_runtime().unwrap().active_map_id(), Some(100));
    assert!(host
        .world_session()
        .unwrap()
        .sim
        .world
        .obstacle_grid
        .is_some());
    assert!(host.last_render_frame().is_some());
    assert_eq!(audio.borrow().current_music_hash(), Some(map100_hash));

    // Drain initial C2S packets sent during login (SyncEnd + BoxOperation + 38 SubscribeChannel).
    now_ms += 16;
    host.tick(now_ms);
    let mut sub_count = 0usize;
    while sub_count < 38 {
        let pkt = c2s_rx
            .recv_timeout(Duration::from_secs(3))
            .expect("expected initial SubscribeChannel C2S packet");
        if matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::SubscribeChannel { .. })
        ) {
            sub_count += 1;
        }
    }
    while c2s_rx.try_recv().is_ok() {}

    // Request pickup of out-of-range object 4242 (distance = 256 > 200): sets pending_pickup_obj_id
    // and emits initial move command; drain it, then step 18 TPS tick which approaches and/or emits
    // outbound packets during update_simulated and flushes them to game_transport in the SAME tick.
    {
        let session = host.world_session_mut().unwrap();
        assert_eq!(
            session
                .sim
                .world
                .ground_objects
                .get(4242)
                .expect("obj 4242 synced")
                .kind,
            2,
            "obj 4242 must resolve to Item (kind == 2) from \\settings\\object.txt"
        );
        assert!(session.request_pick_obj(4242));
        let _ = session.drain_outbound_packets();
        // Move local player within 200 MPS of obj 4242 so the very next 18 TPS tick inside
        // update_simulated triggers check_pending_obj_pickup -> C2S 0x26/0x03(4242).
        let local_key = session.sim.world.local_player.expect("local player");
        session
            .sim
            .world
            .set_entity_mps_pos(local_key, jx2_render::WorldMpsCoord::new_2d(240, 64))
            .expect("reposition local player within pickup range");
        assert!(
            session.drain_outbound_packets().is_empty(),
            "no outbound packets should be queued before ScreenHost::tick runs 18 TPS update_simulated"
        );
    }

    now_ms += 56;
    host.tick(now_ms);

    // Outbound C2S 0x26/0x03(4242) produced inside update_simulated must be flushed in the SAME tick.
    let mut received_pickup = false;
    let flush_deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < flush_deadline {
        if let Ok(ClientPacket::Notify(C2sNotifyEnvelope::Standard(notify))) =
            c2s_rx.recv_timeout(Duration::from_millis(20))
        {
            if notify.sub_opcode == C2sNotify::SUB_PICK_OBJ && notify.param == 4242 {
                received_pickup = true;
                break;
            }
        }
    }
    assert!(
        received_pickup,
        "ScreenHost::tick must flush outbound C2S 0x26/0x03 produced during update_simulated in the same tick"
    );

    // return_to_login_from_world resets map runtime, clears last_render_frame, and restores Title BGM.
    host.return_to_login_from_world();
    assert!(!host.is_in_world());
    assert!(host.world_map_runtime().is_none());
    assert!(host.last_render_frame().is_none());
    assert!(host.audio_director().unwrap().is_in_title_mode());
    assert_eq!(host.audio_director().unwrap().active_map_id(), None);
    assert_eq!(audio.borrow().current_music_hash(), Some(title_hash));
}

#[test]
fn moving_frame_reprojects_cached_overlays_against_post_tick_camera() {
    let mut host = world_host_with_synthetic_map(None);

    feed_s2c(&mut host, &sync_world_packet(100));
    feed_s2c(&mut host, &player_normal_packet(LOCAL_PLAYER_ID, 512, 512));

    host.tick(1000);
    let pre_drift_cam = host.world_camera().expect("world camera").clone();

    // Inject S2C 0x25 drift so reconciler.advance moves visual_entity_mps during update_simulated.
    feed_s2c(
        &mut host,
        &ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: LOCAL_PLAYER_ID,
            position: PackedNpcPosition {
                mps_x: 552,
                mps_y: 488,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            flags1: 0,
            flags2: 0,
        }),
    );

    host.tick(1016);
    {
        let session = host.world_session().expect("session");
        let local_key = session.sim.world.local_player.expect("local player");
        let post_drift_cam = host.world_camera().expect("post-tick camera");
        assert_ne!(
            (
                post_drift_cam.focus_x,
                post_drift_cam.focus_y,
                post_drift_cam.focus_z
            ),
            (
                pre_drift_cam.focus_x,
                pre_drift_cam.focus_y,
                pre_drift_cam.focus_z
            ),
            "post-tick camera focus must advance with visual_entity_mps"
        );

        let offset = session.reconciler.offset(LOCAL_PLAYER_ID);
        let expected_post = build_overhead_with_offset(
            &session.sim.world,
            local_key,
            post_drift_cam,
            &session.sim.palette,
            &session.sim.overhead_options,
            offset,
        )
        .expect("local player overhead descriptor");
        let stale_pre = build_overhead_with_offset(
            &session.sim.world,
            local_key,
            &pre_drift_cam,
            &session.sim.palette,
            &session.sim.overhead_options,
            offset,
        )
        .expect("stale pre-tick overhead descriptor");
        assert_ne!(
            expected_post.anchor, stale_pre.anchor,
            "camera movement must change projected overlay anchor"
        );

        let cached_overlay = host
            .last_render_frame()
            .expect("cached render frame")
            .overlays
            .iter()
            .find(|ov| ov.entity_id == LOCAL_PLAYER_ID)
            .expect("cached local player overlay");
        assert_eq!(
            cached_overlay, &expected_post,
            "cached last_render_frame.overlays must align with the post-tick world.camera"
        );
    }

    // Issue a run command and step 1 simulation tick (56ms) to verify overlay alignment under 18 TPS movement.
    let pre_move_cam = host.world_camera().expect("camera before run").clone();
    {
        let session = host.world_session_mut().expect("session");
        let local_key = session.sim.world.local_player.expect("local player");
        session
            .sim
            .world
            .send_command(
                local_key,
                NpcCommand::Run {
                    target_mps_x: 700,
                    target_mps_y: 512,
                },
            )
            .expect("send run command");
    }

    host.tick(1072);
    {
        let session = host.world_session().expect("session");
        let local_key = session.sim.world.local_player.expect("local player");
        let post_move_cam = host.world_camera().expect("post-move camera");
        assert_ne!(
            (
                post_move_cam.focus_x,
                post_move_cam.focus_y,
                post_move_cam.focus_z
            ),
            (
                pre_move_cam.focus_x,
                pre_move_cam.focus_y,
                pre_move_cam.focus_z
            ),
            "18 TPS run tick must move camera focus"
        );
        let expected_post = build_overhead_with_offset(
            &session.sim.world,
            local_key,
            post_move_cam,
            &session.sim.palette,
            &session.sim.overhead_options,
            session.reconciler.offset(LOCAL_PLAYER_ID),
        )
        .expect("post-move local player overlay");
        let cached_overlay = host
            .last_render_frame()
            .expect("cached render frame")
            .overlays
            .iter()
            .find(|ov| ov.entity_id == LOCAL_PLAYER_ID)
            .expect("cached local player overlay");
        assert_eq!(
            cached_overlay, &expected_post,
            "cached overlay after 18 TPS movement must match post-tick camera projection"
        );
    }
}

#[test]
fn set_world_vfs_clears_map_runtime_and_last_render_frame_and_reloads_on_next_tick() {
    let mut host = world_host_with_synthetic_map(None);

    feed_s2c(&mut host, &sync_world_packet(100));
    feed_s2c(&mut host, &player_normal_packet(LOCAL_PLAYER_ID, 64, 64));
    host.tick(100);

    assert_eq!(
        host.world_map_runtime()
            .expect("map runtime")
            .active_map_id(),
        Some(100)
    );
    assert!(host
        .world_map_runtime()
        .expect("map runtime")
        .region_grid()
        .is_some());
    assert!(host.last_render_frame().is_some());
    {
        let grid = host
            .world_session()
            .expect("session")
            .sim
            .world
            .obstacle_grid
            .as_ref()
            .expect("initial ObstacleGrid");
        assert_eq!(
            grid.get_cell_barrier(RegionCoord::new(0, 0), 2, 3),
            BarrierResult::Blocked(ObstacleKind::Normal)
        );
        assert_eq!(
            grid.get_cell_barrier(RegionCoord::new(0, 0), 4, 5),
            BarrierResult::Clear
        );
    }

    // Build replacement VFS where map 100 has cell (4, 5) blocked instead of (2, 3).
    let replacement_pak = build_synthetic_pak(&[
        (
            br"\maps\map_list.ini",
            b"[List]\r\n100=test_small\r\n100_name=Small\r\n".to_vec(),
        ),
        (
            br"\maps\test_small.wor",
            b"[MAIN]\r\nrect=0,0,2,2\r\nIsInDoor=0\r\n".to_vec(),
        ),
        (
            br"\maps\test_small\v_000\000_Region_C.dat",
            build_region_c_bytes(&[(4, 5, 1)]),
        ),
    ]);
    let mut replacement_vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    replacement_vfs.add_package(replacement_pak);
    let replacement_vfs = Arc::new(replacement_vfs);

    host.set_world_vfs(replacement_vfs);

    // Replacing world VFS while in-world must immediately clear map runtime and cached frame.
    assert_eq!(
        host.world_map_runtime()
            .expect("map runtime")
            .active_map_id(),
        None
    );
    assert!(host
        .world_map_runtime()
        .expect("map runtime")
        .region_grid()
        .is_none());
    assert!(host.last_render_frame().is_none());

    // Next tick reloads map 100 from the replacement VFS and refreshes ObstacleGrid + RenderFrame.
    host.tick(156);
    assert_eq!(
        host.world_map_runtime()
            .expect("map runtime")
            .active_map_id(),
        Some(100)
    );
    assert!(host.last_render_frame().is_some());
    let grid = host
        .world_session()
        .expect("session")
        .sim
        .world
        .obstacle_grid
        .as_ref()
        .expect("reloaded ObstacleGrid");
    assert_eq!(
        grid.get_cell_barrier(RegionCoord::new(0, 0), 4, 5),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );
    assert_eq!(
        grid.get_cell_barrier(RegionCoord::new(0, 0), 2, 3),
        BarrierResult::Clear
    );
}

#[test]
fn sync_world_without_local_player_loads_center_region_and_clamps_camera_to_wor() {
    let mut host = world_host_with_synthetic_map(None);

    let custom_pak = build_synthetic_pak(&[
        (
            br"\maps\map_list.ini",
            b"[List]\r\n200=bianjing_test\r\n200_name=BianJing\r\n".to_vec(),
        ),
        (
            br"\maps\bianjing_test.wor",
            b"[MAIN]\r\nrect=67,77,105,100\r\nIsInDoor=0\r\n".to_vec(),
        ),
        (
            br"\maps\bianjing_test\v_088\073_Region_C.dat",
            build_region_c_bytes(&[(3, 4, 1)]),
        ),
    ]);
    let mut custom_vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    custom_vfs.add_package(custom_pak);
    host.set_world_vfs(Arc::new(custom_vfs));

    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 200,
            region_id: 0x0058_0049,
            weather: 0,
            reserved: [0u8; 4],
        }),
    );

    host.tick(100);

    let runtime = host.world_map_runtime().expect("map runtime");
    assert_eq!(runtime.active_map_id(), Some(200));
    let region_grid = runtime.region_grid().expect("region grid loaded");
    assert!(
        region_grid
            .active_coords()
            .contains(&RegionCoord::new(73, 88)),
        "expected region (73, 88) in active_coords, got {:?}",
        region_grid.active_coords()
    );
    assert!(
        !region_grid
            .active_coords()
            .contains(&RegionCoord::new(0, 0)),
        "region (0, 0) must not be active for rect=67,77,105,100"
    );

    let obstacle_grid = host
        .world_session()
        .expect("session")
        .sim
        .world
        .obstacle_grid
        .as_ref()
        .expect("ObstacleGrid populated from SyncWorld center_region");
    assert_eq!(
        obstacle_grid.get_cell_barrier(RegionCoord::new(73, 88), 3, 4),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );

    let cam = host.world_camera().expect("world camera");
    let min_x = 67 * 512;
    let max_x = (105 + 1) * 512 - 1;
    let min_y = 77 * 1024;
    let max_y = (100 + 1) * 1024 - 1;
    assert!(
        (min_x..=max_x).contains(&cam.focus_x) && (min_y..=max_y).contains(&cam.focus_y),
        "camera focus ({}, {}) must fall inside rect=67,77,105,100 ({min_x}..={max_x}, {min_y}..={max_y})",
        cam.focus_x,
        cam.focus_y
    );
    assert_eq!(cam.focus_x, 73 * 512 + 256);
    assert_eq!(cam.focus_y, 88 * 1024 + 512);
}

fn bianjing_offset_rect_vfs() -> Arc<VirtualFileSystem> {
    let custom_pak = build_synthetic_pak(&[
        (
            br"\maps\map_list.ini",
            b"[List]\r\n200=bianjing_test\r\n200_name=BianJing\r\n".to_vec(),
        ),
        (
            br"\maps\bianjing_test.wor",
            b"[MAIN]\r\nrect=67,77,105,100\r\nIsInDoor=0\r\n".to_vec(),
        ),
        (
            br"\maps\bianjing_test\v_077\067_Region_C.dat",
            build_region_c_bytes(&[(1, 2, 1)]),
        ),
    ]);
    let mut custom_vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    custom_vfs.add_package(custom_pak);
    Arc::new(custom_vfs)
}

#[test]
fn sync_world_out_of_bounds_region_zero_clamps_active_regions_and_camera_to_wor() {
    let mut host = world_host_with_synthetic_map(None);
    host.set_world_vfs(bianjing_offset_rect_vfs());

    feed_s2c(&mut host, &sync_world_packet(200));

    host.tick(100);

    let runtime = host.world_map_runtime().expect("map runtime");
    assert_eq!(runtime.active_map_id(), Some(200));
    let region_grid = runtime.region_grid().expect("region grid loaded");
    assert_eq!(region_grid.center_region(), Some(RegionCoord::new(67, 77)));
    assert!(
        region_grid
            .active_coords()
            .contains(&RegionCoord::new(67, 77)),
        "expected clamped corner region (67, 77) in active_coords, got {:?}",
        region_grid.active_coords()
    );
    assert!(!region_grid
        .active_coords()
        .contains(&RegionCoord::new(0, 0)));

    let obstacle_grid = host
        .world_session()
        .expect("session")
        .sim
        .world
        .obstacle_grid
        .as_ref()
        .expect("ObstacleGrid populated from clamped region (67, 77)");
    assert_eq!(
        obstacle_grid.get_cell_barrier(RegionCoord::new(67, 77), 1, 2),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );

    let cam = host.world_camera().expect("world camera");
    assert_eq!(cam.focus_x, 67 * 512);
    assert_eq!(cam.focus_y, 77 * 1024);
}

#[test]
fn tick_without_local_player_or_center_region_uses_wor_center_camera_fallback() {
    let mut host = world_host_with_synthetic_map(None);
    host.set_world_vfs(bianjing_offset_rect_vfs());

    {
        let world = &mut host.world_session_mut().expect("session").sim.world;
        world.subworld.reset(200, 0);
        assert!(world.local_player.is_none());
        assert!(world.subworld.center_region.is_none());
    }

    host.tick(100);

    let runtime = host.world_map_runtime().expect("map runtime");
    assert_eq!(runtime.active_map_id(), Some(200));
    let region_grid = runtime.region_grid().expect("region grid loaded");
    assert_eq!(region_grid.center_region(), Some(RegionCoord::new(67, 77)));
    assert!(region_grid
        .active_coords()
        .contains(&RegionCoord::new(67, 77)));

    let obstacle_grid = host
        .world_session()
        .expect("session")
        .sim
        .world
        .obstacle_grid
        .as_ref()
        .expect("ObstacleGrid populated via clamped initial_mps fallback");
    assert_eq!(
        obstacle_grid.get_cell_barrier(RegionCoord::new(67, 77), 1, 2),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );

    let cam = host.world_camera().expect("world camera");
    let expected_center_x = ((67 + 105) / 2) * 512 + 256;
    let expected_center_y = ((77 + 100) / 2) * 1024 + 512;
    assert_eq!(cam.focus_x, expected_center_x);
    assert_eq!(cam.focus_y, expected_center_y);
}
