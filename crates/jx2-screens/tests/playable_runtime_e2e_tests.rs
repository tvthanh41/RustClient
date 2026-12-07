use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_app::config::{AppConfig, WindowMode};
use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::GameSession;
use jx2_audio::{AudioEngine, Bus};
use jx2_nav::BarrierResult;
use jx2_protocol::combat::S2cPlayerPkSync;
use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcTagValueSync, S2cSyncWorld,
    WireAttackTarget,
};
use jx2_protocol::obj::{S2cObjAddSync, S2cObjSyncPayload};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{C2sNotifyEnvelope, ClientPacket, ProtocolDispatcher, ServerPacket};
use jx2_render::coords::RegionCoord;
use jx2_render::map_data::ObstacleKind;
use jx2_render::{hash_gbk_path, WorldMpsCoord};
use jx2_screens::host::{world_item_layouts, ScreenHost};
use jx2_screens::options::{LiveSettingsSink, SettingsSink};
use jx2_screens::world_overlays::{
    CHAT_BUBBLE_DRAW_TAG, COMBAT_FEEDBACK_DRAW_TAG, GROUND_OBJECT_LABEL_DRAW_TAG,
    HOVER_SELECT_RING_DRAW_TAG, HP_BAR_DRAW_TAG, NAMEPLATE_DRAW_TAG, QUEST_MARKER_DRAW_TAG,
    STALL_BANNER_DRAW_TAG,
};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{parse_layout, DawnUiShell, DrawItem, LayoutLoader, WidgetId};
use jx2_vfs::{
    hash_bytes, FindFileMode, PakArchive, VirtualFileSystem, MAGIC_PACK, PAK_HEADER_SIZE,
};
use jx2_world::{LocalVitalSync, NpcKind, WorldSimulation};
use winit::event::ElementState;
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const VIEWPORT: (u32, u32) = (800, 600);
const LOCAL_PLAYER_ID: u32 = 9001;
const SKILL_NORMAL_ATTACK: u16 = 1;
const TEST_HUD_HASH: u32 = 0x5A58_9E2E;

const OBSTACLE_WALL_COL: usize = 6;
const OBSTACLE_WALL_ROWS: std::ops::RangeInclusive<usize> = 2..=6;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "jx2_playable_e2e_{tag}_{}_{}",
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

fn build_synthetic_pak_by_hash(mut records: Vec<(u32, Vec<u8>)>) -> PakArchive {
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

fn build_synthetic_vfs(root: &Path) -> Arc<VirtualFileSystem> {
    let npcs_txt = concat!(
        "Name\tKind\tSeriesDef\tSeriesAtk\tLifeMax\tNpcResType\tWalkSpeed\r\n",
        "STR_G_MAN_STD\t5\t0\t0\t1000\tManStd\t8\r\n",
        "TestMob\t0\t0\t0\t500\tTestRes\t8\r\n",
    )
    .as_bytes()
    .to_vec();

    let player_setting_ini = b"[Main]\r\nWalk=8\r\nRun=16\r\n".to_vec();

    let skills_txt = concat!(
        "ID\tName\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\tMissleNum\tMisslesForm\r\n",
        "1\tNormalAttack\t1\t20\t20\t80\t0\t0\t0\t0\t0\r\n",
    )
    .as_bytes()
    .to_vec();

    let name_color_ini = concat!(
        "[NPC]\r\n",
        "LEVEL_DIFF_1=-100,0xFFFFFFFF\r\n",
        "DEFAULT=0xFFFFFFFF\r\n",
        "TARGET=0xFFFF0000\r\n",
        "[PLAYER]\r\n",
        "FACTION_NONE=0xFFFFFFFF\r\n",
    )
    .as_bytes()
    .to_vec();

    let minimal_tab = b"Name\tDir\r\n".to_vec();

    let object_txt = concat!(
        "Name\tKind\r\n",
        "TestItemDrop\tItem\r\n",
        "TestMoneyDrop\tMoney\r\n",
    )
    .as_bytes()
    .to_vec();

    let map_list_ini = concat!(
        "[List]\r\n",
        "100=test_city\r\n",
        "100_name=TestCity\r\n",
        "101=test_suburb\r\n",
        "101_name=TestSuburb\r\n",
        "200=test_field\r\n",
        "200_name=TestField\r\n",
    )
    .as_bytes()
    .to_vec();

    let city_wor = b"[MAIN]\r\nrect=0,0,2,2\r\nIsInDoor=0\r\n".to_vec();
    let suburb_wor = b"[MAIN]\r\nrect=0,0,1,1\r\nIsInDoor=0\r\n".to_vec();
    let field_wor = b"[MAIN]\r\nrect=0,0,1,1\r\nIsInDoor=0\r\n".to_vec();

    let wall_cells: Vec<(usize, usize, i32)> = OBSTACLE_WALL_ROWS
        .map(|cy| (OBSTACLE_WALL_COL, cy, 1))
        .collect();
    let city_region_0_0 = build_region_c_bytes(&wall_cells);
    let suburb_region_0_0 = build_region_c_bytes(&[(3, 3, 1)]);
    let field_region_0_0 = build_region_c_bytes(&[(9, 9, 1)]);

    let music_list_ini = concat!(
        "[LIST]\r\n",
        "Music_001=music\\map100.wav\r\n",
        "Music_002=music\\map200.wav\r\n",
        "\r\n",
        "[MAP]\r\n",
        "Map_100=1\r\n",
        "Map_101=1\r\n",
        "Map_200=2\r\n",
    )
    .as_bytes()
    .to_vec();

    let sound_list_txt = concat!(
        "[Ui]\r\n",
        "1=\\Sound\\sound_i014.wav\r\n",
        "2=\\Sound\\sound_i002.wav\r\n",
    )
    .as_bytes()
    .to_vec();

    let title_music_ini =
        b"[JustLaunched]\r\nTitleMusicCount=1\r\nTitleMusic_0=\\music\\title.wav\r\n".to_vec();

    let sfx_wav = tiny_wav(48_000, 8);
    let bgm_wav = tiny_wav(44_100, 4_410);

    let records = vec![
        (hash_bytes(br"\settings\npcs.txt"), npcs_txt),
        (
            hash_bytes(br"\settings\player\player_setting.ini"),
            player_setting_ini,
        ),
        (hash_bytes(br"\settings\skill\skills.txt"), skills_txt),
        (
            hash_bytes(br"\settings\npcres\character_name_color.ini"),
            name_color_ini,
        ),
        (
            hash_gbk_path(r"\settings\npcres\人物类型.txt"),
            minimal_tab.clone(),
        ),
        (
            hash_gbk_path(r"\settings\npcres\普通npc资源.txt"),
            minimal_tab.clone(),
        ),
        (
            hash_gbk_path(r"\settings\npcres\普通npc资源信息.txt"),
            minimal_tab.clone(),
        ),
        (
            hash_gbk_path(r"\settings\npcres\基本动作表.txt"),
            minimal_tab.clone(),
        ),
        (
            hash_gbk_path(r"\settings\npcres\武器图形类型表.txt"),
            minimal_tab.clone(),
        ),
        (
            hash_gbk_path(r"\settings\npcres\无坐骑行为关联表.txt"),
            minimal_tab.clone(),
        ),
        (
            hash_gbk_path(r"\settings\npcres\有坐骑行为关联表.txt"),
            minimal_tab,
        ),
        (hash_bytes(br"\settings\object.txt"), object_txt),
        (hash_bytes(br"\maps\map_list.ini"), map_list_ini),
        (hash_bytes(br"\maps\test_city.wor"), city_wor),
        (hash_bytes(br"\maps\test_suburb.wor"), suburb_wor),
        (hash_bytes(br"\maps\test_field.wor"), field_wor),
        (
            hash_bytes(br"\maps\test_city\v_000\000_Region_C.dat"),
            city_region_0_0,
        ),
        (
            hash_bytes(br"\maps\test_suburb\v_000\000_Region_C.dat"),
            suburb_region_0_0,
        ),
        (
            hash_bytes(br"\maps\test_field\v_000\000_Region_C.dat"),
            field_region_0_0,
        ),
        (hash_bytes(br"\settings\music_list.ini"), music_list_ini),
        (hash_bytes(br"\settings\sound_list.txt"), sound_list_txt),
        // `\ui\杂烩.ini` in raw GBK bytes (hash 0x7a1db3e6).
        (hash_bytes(b"\\ui\\\xd4\xd3\xbb\xe2.ini"), title_music_ini),
        (hash_bytes(br"\Sound\sound_i014.wav"), sfx_wav.clone()),
        (hash_bytes(br"\Sound\sound_i002.wav"), sfx_wav),
        (hash_bytes(br"\music\title.wav"), bgm_wav.clone()),
        (hash_bytes(br"\music\map100.wav"), bgm_wav.clone()),
        (hash_bytes(br"\music\map200.wav"), bgm_wav),
    ];

    let pak = build_synthetic_pak_by_hash(records);
    let mut vfs = VirtualFileSystem::new(root, FindFileMode::PakFirst);
    vfs.add_package(pak);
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
        "S2C packet must apply cleanly: {packet:?}"
    );
}

fn sync_world_packet(subworld_id: u32) -> ServerPacket {
    ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id,
        region_id: RegionCoord::new(0, 0).region_id(),
        weather: 0,
        reserved: [0u8; 4],
    })
}

fn player_normal_packet(player_id: u32, map_x: i32, map_y: i32) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
        sex: u8::from(RoleSex::Male),
        figure: 0,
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
        field_1f: 1000,
        life: 1000,
        field_27: 500,
        mana: 500,
        field_2f: 0,
        attr_11_raw: 200,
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
        name: "E2EHero".to_string(),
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

fn spawn_npc(
    host: &mut ScreenHost,
    dw_id: u32,
    kind: u8,
    camp: u8,
    life_percent: u8,
    name: &str,
    mps: (i32, i32),
) {
    feed_s2c(
        host,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id: dw_id,
            position: PackedNpcPosition {
                mps_x: mps.0 as u32,
                mps_y: mps.1 as u32,
                life_percent,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: 1,
            kind,
            series: 0,
            equipment: NpcNormalEquipRaw::default(),
            state_flags: 0,
            state_byte: 0,
            stats_3d_41: [0; 5],
            camp,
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
            name: name.to_owned(),
        })),
    );
}

fn spawn_ground_obj(
    host: &mut ScreenHost,
    obj_id: u32,
    obj_key_name: &[u8],
    display_name: &[u8],
    mps: (i32, i32),
) {
    feed_s2c(
        host,
        &ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(S2cObjSyncPayload {
            dir: 0,
            obj_id,
            data_id: hash_bytes(obj_key_name) as i32,
            map_x: mps.0,
            map_y: mps.1,
            param1: 0,
            param0: 100,
            state: 0,
            color_or_flag: 0,
            sound_flag: false,
            have_name: true,
            raw_name: display_name.to_vec(),
        }))),
    );
}

fn left_down(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseDown {
        button: MouseButton::Left,
        logical: pos,
    }
}

fn left_up(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseUp {
        button: MouseButton::Left,
        logical: pos,
    }
}

fn right_down(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseDown {
        button: MouseButton::Right,
        logical: pos,
    }
}

fn is_world_overlay_tag(widget: WidgetId) -> bool {
    matches!(
        widget,
        QUEST_MARKER_DRAW_TAG
            | CHAT_BUBBLE_DRAW_TAG
            | HP_BAR_DRAW_TAG
            | NAMEPLATE_DRAW_TAG
            | STALL_BANNER_DRAW_TAG
            | COMBAT_FEEDBACK_DRAW_TAG
            | GROUND_OBJECT_LABEL_DRAW_TAG
            | HOVER_SELECT_RING_DRAW_TAG
    )
}

fn local_mps(host: &ScreenHost) -> (i32, i32) {
    let world = &host.world_session().expect("world session").sim.world;
    let key = world.local_player.expect("local player");
    let entity = world.get(key).expect("local entity");
    let pos = entity.mps_pos();
    (pos.x, pos.y)
}

fn mps_distance(a: (i32, i32), b: (i32, i32)) -> i32 {
    let dx = f64::from(a.0 - b.0);
    let dy = f64::from(a.1 - b.1);
    (dx * dx + dy * dy).sqrt() as i32
}

#[test]
fn full_playable_runtime_loop_e2e_synthetic_vfs_and_mock_audio() {
    let tmp = TempDir::new("full_loop");
    let vfs = build_synthetic_vfs(tmp.path());
    let engine = AudioEngine::mock(Arc::clone(&vfs))
        .expect("mock audio engine")
        .with_config_root(tmp.path())
        .expect("audio config root");
    let audio = Rc::new(RefCell::new(engine));

    let title_hash = hash_bytes(br"\music\title.wav");
    let map100_hash = hash_bytes(br"\music\map100.wav");
    let map200_hash = hash_bytes(br"\music\map200.wav");

    // Phase 1: Login title BGM and LiveSettingsSink shared AudioEngine mutation.
    let config_path = tmp.path().join("config.ini");
    fs::write(&config_path, "[Client]\nFullScreen=0\n").expect("write config.ini");
    let config = AppConfig::from_file(&config_path).expect("load config.ini");

    let mut login_host = ScreenHost::with_login(VIEWPORT, Vec::new(), Some(config_path.clone()))
        .expect("login host");
    login_host.set_audio_engine(Rc::clone(&audio), Some(&vfs));

    {
        let director = login_host
            .audio_director()
            .expect("audio director attached on login");
        assert!(Rc::ptr_eq(&audio, director.audio()));
        assert!(director.is_in_title_mode());
        assert!(audio.borrow().is_music_playing());
        assert_eq!(audio.borrow().current_music_hash(), Some(title_hash));
    }

    let mut sink = LiveSettingsSink::new(
        config,
        config_path,
        Rc::clone(&audio),
        |_mode: WindowMode| {},
    );
    sink.apply_and_save(WindowMode::Windowed, 42)
        .expect("apply_and_save");
    assert_eq!(
        login_host
            .audio_director()
            .unwrap()
            .audio()
            .borrow()
            .volume(Bus::Master),
        42,
        "LiveSettingsSink must mutate the exact AudioEngine owned by ScreenHost"
    );

    // Phase 2: World entry sync (0x22, 0x23, 0x24, 0x2c, 0x34 vitals, 0x3A PK mode).
    let hud_panel_ini = concat!(
        "[Main]\n._WndType=WndWindow\nLeft=16\nTop=16\nWidth=160\nHeight=80\n\n",
        "[HudBtn]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=12\nTop=12\nWidth=120\nHeight=32\n$Label=Bag\n",
    );
    let mut docs = world_item_layouts();
    docs.push(parse_layout(hud_panel_ini.as_bytes(), TEST_HUD_HASH));
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(TEST_HUD_HASH));

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation from synthetic VFS");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.set_audio_engine(Rc::clone(&audio), Some(&vfs));
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items from synthetic VFS");
    host.set_world_vfs(Arc::clone(&vfs));

    // Spawn local player on the west side of the obstacle wall at cell (4, 4) = (128, 128).
    let start_mps = (4 * 32, 4 * 32);
    feed_s2c(&mut host, &sync_world_packet(100));
    feed_s2c(
        &mut host,
        &player_normal_packet(LOCAL_PLAYER_ID, start_mps.0, start_mps.1),
    );
    {
        let session = host.world_session_mut().expect("world session");
        session
            .sim
            .world
            .local_skills
            .apply_learned_level(SKILL_NORMAL_ATTACK, 1);
        assert!(session.select_skill(SKILL_NORMAL_ATTACK));
        let _ = session.drain_outbound_packets();
    }

    let hostile_id = 3001;
    let hostile_mps = (start_mps.0 + 260, start_mps.1 + 260);
    spawn_npc(&mut host, hostile_id, 0, 2, 60, "WolfBoss", hostile_mps);

    let friendly_id = 3002;
    let friendly_mps = (start_mps.0 - 64, start_mps.1 + 32);
    spawn_npc(
        &mut host,
        friendly_id,
        6,
        1,
        100,
        "VillageElder",
        friendly_mps,
    );

    let drop_obj_id = 5001;
    let drop_mps = (start_mps.0 - 16, start_mps.1 + 260);
    spawn_ground_obj(
        &mut host,
        drop_obj_id,
        b"TestItemDrop",
        b"JadeRing",
        drop_mps,
    );

    // S2C 0x34 tags 0x10..=0x19: HP/MP/Stamina absolute vitals.
    let expected_max_life: u32 = 0x0001_2345;
    let expected_life: u32 = 0x0001_0010;
    let expected_max_mana: u32 = 0x0002_1000;
    let expected_mana: u32 = 0x0001_0500;
    let expected_max_stamina: i16 = 350;
    let expected_stamina: i16 = 275;
    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![
                (0x10, (expected_max_life >> 16) as u16),
                (0x11, (expected_max_life & 0xffff) as u16),
                (0x12, (expected_life >> 16) as u16),
                (0x13, (expected_life & 0xffff) as u16),
                (0x14, (expected_max_mana >> 16) as u16),
                (0x15, (expected_max_mana & 0xffff) as u16),
                (0x16, (expected_mana >> 16) as u16),
                (0x17, (expected_mana & 0xffff) as u16),
                (0x18, expected_max_stamina as u16),
                (0x19, expected_stamina as u16),
            ],
        }),
    );

    // S2C 0x3A sub-cmd 1: authoritative PK mode (primary=1 Combat, secondary=2).
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerPkSync(S2cPlayerPkSync::new(1, vec![0x21])),
    );

    let mut now_ms = 100u32;
    host.tick(now_ms);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();

    // Verify Phase 2 spawned entities and ground drop landed in world state.
    {
        let world = &host.world_session().unwrap().sim.world;
        let hostile = world
            .get(world.get_by_dw_id(hostile_id).expect("hostile NPC spawned"))
            .expect("hostile NPC entity");
        assert_eq!(hostile.name, "WolfBoss");
        assert_eq!(hostile.kind, NpcKind::CombatNpc);
        assert_eq!(hostile.camp, 2);

        let friendly = world
            .get(
                world
                    .get_by_dw_id(friendly_id)
                    .expect("friendly NPC spawned"),
            )
            .expect("friendly NPC entity");
        assert_eq!(friendly.name, "VillageElder");
        assert_eq!(friendly.kind, NpcKind::Dialoger);
        assert_eq!(friendly.camp, 1);

        let drop_obj = world
            .ground_objects
            .get(drop_obj_id)
            .expect("ground drop spawned");
        assert_eq!(drop_obj.kind, 2);
        assert_eq!(drop_obj.name, "JadeRing");
    }

    // Verify ObstacleGrid populated with our wall.
    {
        let grid = host
            .world_session()
            .unwrap()
            .sim
            .world
            .obstacle_grid
            .as_ref()
            .expect("ObstacleGrid must be populated after world entry + tick");
        for cy in OBSTACLE_WALL_ROWS {
            assert_eq!(
                grid.get_cell_barrier(RegionCoord::new(0, 0), OBSTACLE_WALL_COL as i32, cy as i32),
                BarrierResult::Blocked(ObstacleKind::Normal),
                "wall cell ({OBSTACLE_WALL_COL}, {cy}) must be blocked"
            );
        }
        assert_eq!(
            grid.get_cell_barrier(RegionCoord::new(0, 0), OBSTACLE_WALL_COL as i32, 1),
            BarrierResult::Clear
        );
    }

    // Verify map BGM switched from Title BGM to Map 100 BGM.
    {
        let director = host.audio_director().unwrap();
        assert!(!director.is_in_title_mode());
        assert_eq!(director.active_map_id(), Some(100));
        assert_eq!(audio.borrow().current_music_hash(), Some(map100_hash));
    }

    // Verify local_vitals, local_mana_values, and LocalEquipContext.pk_mode.
    {
        let session = host.world_session().unwrap();
        assert_eq!(
            session.local_vitals(),
            Some(LocalVitalSync {
                max_life: Some(expected_max_life as i32),
                life: Some(expected_life as i32),
                max_mana: Some(expected_max_mana as i32),
                mana: Some(expected_mana as i32),
                max_stamina: Some(expected_max_stamina),
                stamina: Some(expected_stamina),
            })
        );
        assert_eq!(
            session.local_mana_values(),
            Some((expected_mana as i32, expected_max_mana as i32))
        );
        assert_eq!(
            session
                .sim
                .world
                .local_equip_context()
                .expect("LocalEquipContext")
                .pk_mode,
            Some(1)
        );
    }

    // Phase 3a: Left-click ground A* detour around obstacle wall and camera sync.
    let metrics = FixedMetrics { per_char: 7 };
    let initial_cam_focus = {
        let inputs = host.world_render_inputs().expect("world_render_inputs");
        (inputs.camera.focus_x, inputs.camera.focus_y)
    };
    // Target on east side of the obstacle wall at cell (8, 4) = (256, 128).
    let east_goal = (8 * 32, 4 * 32);
    let east_screen = {
        let inputs = host.world_render_inputs().expect("world_render_inputs");
        inputs
            .camera
            .world_to_screen(WorldMpsCoord::new(east_goal.0, east_goal.1, 0))
    };

    let move_click =
        host.handle_input(&left_down((east_screen.x, east_screen.y)), now_ms, &metrics);
    assert!(move_click.redraw);
    let _ = host.handle_input(
        &left_up((east_screen.x, east_screen.y)),
        now_ms + 10,
        &metrics,
    );

    let mut emitted_move_packet = false;
    let mut moved_around_wall = false;
    let mut crossed_wall_x = false;
    for _ in 0..80 {
        let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
        if outbound
            .iter()
            .any(|p| matches!(p, ClientPacket::NpcImmedCommandSync(_)))
        {
            emitted_move_packet = true;
        }
        now_ms += 56;
        host.tick(now_ms);
        let pos = local_mps(&host);
        let cell_x = (pos.0 / 32) as usize;
        let cell_y = (pos.1 / 32) as usize;
        if cell_x == OBSTACLE_WALL_COL && OBSTACLE_WALL_ROWS.contains(&cell_y) {
            panic!("local player stepped onto blocked obstacle wall cell ({cell_x}, {cell_y})");
        }
        if !OBSTACLE_WALL_ROWS.contains(&cell_y) {
            moved_around_wall = true;
        }
        if cell_x > OBSTACLE_WALL_COL {
            crossed_wall_x = true;
            break;
        }
    }
    assert!(emitted_move_packet, "left-click ground must emit C2S 0x24");
    assert!(
        moved_around_wall && crossed_wall_x,
        "local player must detour around obstacle wall (col {OBSTACLE_WALL_COL}, rows {OBSTACLE_WALL_ROWS:?}) and reach east side, ended at {:?}",
        local_mps(&host)
    );

    {
        let inputs = host.world_render_inputs().expect("world_render_inputs");
        let after_focus = (inputs.camera.focus_x, inputs.camera.focus_y);
        assert_ne!(
            after_focus, initial_cam_focus,
            "world.camera focus must track moved local player"
        );
        let render_pos = inputs.local_pos_mps.expect("local_pos_mps");
        assert!(
            (render_pos.0 - start_mps.0 as f32).abs() > 1.0
                || (render_pos.1 - start_mps.1 as f32).abs() > 1.0,
            "world_render_inputs().local_pos_mps must reflect moved local player, got {render_pos:?}"
        );
    }

    // Phase 3b: Right-click out-of-range hostile mob chases then emits C2S 0x23 attack.
    // Position player south of the wall at (128, 320) and hostile mob 220 MPS east at (348, 320).
    let combat_start = (128, 320);
    let chase_mob_mps = (combat_start.0 + 220, combat_start.1);
    feed_s2c(
        &mut host,
        &player_normal_packet(LOCAL_PLAYER_ID, combat_start.0, combat_start.1),
    );
    let chase_mob_id = 3003;
    spawn_npc(
        &mut host,
        chase_mob_id,
        0,
        2,
        80,
        "ChaseWolf",
        chase_mob_mps,
    );
    // Advance past any prior movement debounce window from phase 3a.
    for _ in 0..4 {
        now_ms += 56;
        host.tick(now_ms);
    }
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();

    let mob_screen = {
        let inputs = host.world_render_inputs().expect("world_render_inputs");
        inputs
            .camera
            .world_to_screen(WorldMpsCoord::new(chase_mob_mps.0, chase_mob_mps.1, 0))
    };
    let right_res = host.handle_input(
        &right_down((mob_screen.x, mob_screen.y - 20.0)),
        now_ms,
        &metrics,
    );
    assert!(right_res.consumed);

    let initial_chase_out = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        initial_chase_out
            .iter()
            .any(|p| matches!(p, ClientPacket::NpcImmedCommandSync(_))),
        "right-click on out-of-range hostile mob must initiate chase move, got {initial_chase_out:?}"
    );
    assert!(
        !initial_chase_out
            .iter()
            .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))),
        "out-of-range hostile mob must not emit immediate C2S 0x23 attack before chasing, got {initial_chase_out:?}"
    );

    let initial_mob_dist = mps_distance(local_mps(&host), chase_mob_mps);
    assert!(
        initial_mob_dist > 80,
        "mob must start out of normal-attack range (80 MPS), got {initial_mob_dist}"
    );
    let mut chase_ticks = 0u32;
    let mut emitted_attack_after_chase = false;
    for _ in 0..80 {
        now_ms += 56;
        host.tick(now_ms);
        chase_ticks += 1;
        let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
        if outbound.iter().any(|p| match p {
            ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack().is_some_and(|atk| {
                atk.skill_id == SKILL_NORMAL_ATTACK
                    && atk.target == WireAttackTarget::EntityId(chase_mob_id)
            }),
            _ => false,
        }) {
            emitted_attack_after_chase = true;
            break;
        }
    }
    assert!(
        emitted_attack_after_chase,
        "chasing out-of-range hostile mob over 18 TPS ticks must emit C2S 0x23 Attack upon entering range"
    );
    let final_mob_dist = mps_distance(local_mps(&host), chase_mob_mps);
    assert!(
        chase_ticks > 1 && final_mob_dist < initial_mob_dist,
        "chase must close distance across ticks before C2S 0x23 fires (ticks={chase_ticks}, initial={initial_mob_dist}, final={final_mob_dist})"
    );

    // Phase 3c: Left-click KObj and PickNearest approach <= 200 MPS then emit C2S 0x26/0x03.
    let pickup_start = (128, 400);
    feed_s2c(
        &mut host,
        &player_normal_packet(LOCAL_PLAYER_ID, pickup_start.0, pickup_start.1),
    );
    let click_obj_id = 5002;
    let click_obj_mps = (pickup_start.0 + 240, pickup_start.1 + 120);
    spawn_ground_obj(
        &mut host,
        click_obj_id,
        b"TestItemDrop",
        b"SilverSword",
        click_obj_mps,
    );
    now_ms += 56;
    host.tick(now_ms);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();

    let obj_screen = {
        let inputs = host.world_render_inputs().expect("world_render_inputs");
        inputs
            .camera
            .world_to_screen(WorldMpsCoord::new(click_obj_mps.0, click_obj_mps.1, 0))
    };
    let obj_click = host.handle_input(&left_down((obj_screen.x, obj_screen.y)), now_ms, &metrics);
    assert!(obj_click.consumed);
    let _ = host.handle_input(
        &left_up((obj_screen.x, obj_screen.y)),
        now_ms + 10,
        &metrics,
    );
    assert_eq!(
        host.world_session().unwrap().pending_pickup_obj_id(),
        Some(click_obj_id)
    );
    let initial_click_out = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        !initial_click_out.contains(&ClientPacket::Notify(C2sNotifyEnvelope::pick_obj(
            click_obj_id,
        ))),
        "out-of-range KObj click must not emit C2S 0x26/0x03 before approaching"
    );
    let initial_click_dist = mps_distance(local_mps(&host), click_obj_mps);
    assert!(initial_click_dist > 200);

    let mut click_approach_ticks = 0u32;
    let mut picked_by_click = false;
    for _ in 0..60 {
        now_ms += 56;
        host.tick(now_ms);
        click_approach_ticks += 1;
        let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
        if outbound.contains(&ClientPacket::Notify(C2sNotifyEnvelope::pick_obj(
            click_obj_id,
        ))) {
            picked_by_click = true;
            break;
        }
    }
    assert!(
        picked_by_click,
        "left-clicking far KObj must approach <= 200 MPS and emit C2S 0x26/0x03"
    );
    let final_click_dist = mps_distance(local_mps(&host), click_obj_mps);
    assert!(
        click_approach_ticks > 1
            && final_click_dist <= 200
            && final_click_dist < initial_click_dist,
        "left-click KObj must close distance to <= 200 MPS across ticks (ticks={click_approach_ticks}, initial={initial_click_dist}, final={final_click_dist})"
    );

    // Now test PickNearest (Space key) on a newly spawned far pickable Money drop.
    let current = local_mps(&host);
    let nearest_obj_id = 5003;
    let nearest_obj_mps = (current.0, current.1 + 240);
    // Remove earlier drops so nearest_obj_id is unambiguously the closest drop.
    feed_s2c(
        &mut host,
        &ServerPacket::ObjRemove(jx2_protocol::obj::S2cObjRemove {
            obj_id: drop_obj_id,
            pad: 0,
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::ObjRemove(jx2_protocol::obj::S2cObjRemove {
            obj_id: click_obj_id,
            pad: 0,
        }),
    );
    spawn_ground_obj(
        &mut host,
        nearest_obj_id,
        b"TestMoneyDrop",
        b"GoldCoins",
        nearest_obj_mps,
    );
    now_ms += 56;
    host.tick(now_ms);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();

    let space_res = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::Space),
        ElementState::Pressed,
        false,
        None,
        now_ms,
        &metrics,
    );
    assert!(space_res.consumed);
    assert_eq!(
        host.world_session().unwrap().pending_pickup_obj_id(),
        Some(nearest_obj_id)
    );
    let initial_space_out = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        !initial_space_out.contains(&ClientPacket::Notify(C2sNotifyEnvelope::pick_obj(
            nearest_obj_id,
        ))),
        "out-of-range PickNearest must not emit C2S 0x26/0x03 before approaching"
    );
    let initial_space_dist = mps_distance(local_mps(&host), nearest_obj_mps);
    assert!(initial_space_dist > 200);

    let mut space_approach_ticks = 0u32;
    let mut picked_by_shortcut = false;
    for _ in 0..60 {
        now_ms += 56;
        host.tick(now_ms);
        space_approach_ticks += 1;
        let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
        if outbound.contains(&ClientPacket::Notify(C2sNotifyEnvelope::pick_obj(
            nearest_obj_id,
        ))) {
            picked_by_shortcut = true;
            break;
        }
    }
    assert!(
        picked_by_shortcut,
        "PickNearest (Space) must approach <= 200 MPS and emit C2S 0x26/0x03"
    );
    let final_space_dist = mps_distance(local_mps(&host), nearest_obj_mps);
    assert!(
        space_approach_ticks > 1
            && final_space_dist <= 200
            && final_space_dist < initial_space_dist,
        "PickNearest must close distance to <= 200 MPS across ticks (ticks={space_approach_ticks}, initial={initial_space_dist}, final={final_space_dist})"
    );

    // Phase 3d: UI click consumption, [Ui] 2 SFX playback, and voice/clip cleanup.
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();
    let hud_btn_pos = (16.0 + 12.0 + 40.0, 16.0 + 12.0 + 16.0);
    let ui_down = host.handle_input(&left_down(hud_btn_pos), now_ms, &metrics);
    assert!(ui_down.consumed, "UI window click must be consumed by UI");
    let _ = host.handle_input(&left_up(hud_btn_pos), now_ms + 16, &metrics);
    assert!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "clicking UI window must emit zero world move packets"
    );
    assert!(
        audio.borrow_mut().is_sfx_playing(r"\Sound\sound_i002.wav"),
        "clicking UI button must play [Ui] 2 SFX"
    );
    assert!(audio.borrow().sfx().active_voices() >= 1);
    assert!(audio.borrow().sfx().bank().pinned_count() >= 1);

    for _ in 0..64 {
        now_ms += 16;
        host.tick(now_ms);
    }
    assert_eq!(
        audio.borrow().sfx().active_voices(),
        0,
        "audio.update(dt) via ScreenHost::tick must release finished UI SFX voices"
    );
    assert_eq!(
        audio.borrow().sfx().bank().pinned_count(),
        0,
        "audio.update(dt) via ScreenHost::tick must unpin finished UI SFX clips"
    );

    // Phase 3e: World overlays emit ahead of 2D HUD panels in ScreenHost::draw_list.
    let overlay_anchor = local_mps(&host);
    let overlay_mob_id = 3004;
    spawn_npc(
        &mut host,
        overlay_mob_id,
        0,
        2,
        50,
        "OverlayBandit",
        (overlay_anchor.0 + 64, overlay_anchor.1),
    );
    spawn_ground_obj(
        &mut host,
        5004,
        b"TestItemDrop",
        b"VisibleLoot",
        (overlay_anchor.0 - 48, overlay_anchor.1 + 16),
    );
    {
        let session = host.world_session_mut().unwrap();
        let tick = session.sim.world.current_tick;
        let key = session.sim.world.get_by_dw_id(overlay_mob_id).unwrap();
        session
            .sim
            .world
            .get_mut(key)
            .unwrap()
            .overhead_feedback
            .push(188, 0, tick);
    }
    now_ms += 56;
    host.tick(now_ms);

    let draw_list = host.draw_list(now_ms, &metrics);
    assert!(
        draw_list.quads().any(|q| q.widget == HP_BAR_DRAW_TAG),
        "draw_list must emit HP bars"
    );
    assert!(
        draw_list
            .texts()
            .any(|t| t.widget == NAMEPLATE_DRAW_TAG && t.text.as_ref() == "OverlayBandit"),
        "draw_list must emit entity nameplates"
    );
    assert!(
        draw_list
            .texts()
            .any(|t| t.widget == GROUND_OBJECT_LABEL_DRAW_TAG && t.text.as_ref() == "VisibleLoot"),
        "draw_list must emit ground object labels"
    );
    assert!(
        draw_list
            .texts()
            .any(|t| t.widget == COMBAT_FEEDBACK_DRAW_TAG && t.text.as_ref() == "-188"),
        "draw_list must emit combat feedback popups"
    );

    let mut max_overlay_idx: Option<usize> = None;
    let mut min_hud_idx: Option<usize> = None;
    for (idx, item) in draw_list.items.iter().enumerate() {
        let widget = match item {
            DrawItem::Quad(q) => q.widget,
            DrawItem::Text(t) => t.widget,
        };
        if is_world_overlay_tag(widget) {
            max_overlay_idx = Some(idx);
        } else if min_hud_idx.is_none() {
            min_hud_idx = Some(idx);
        }
    }
    let last_overlay_idx = max_overlay_idx.expect("world overlays must emit draw items");
    let first_hud_idx = min_hud_idx.expect("2D HUD panel must emit draw items");
    assert!(
        last_overlay_idx < first_hud_idx,
        "all world overlays (last={last_overlay_idx}) must emit ahead of 2D HUD panels (first={first_hud_idx})"
    );

    // Phase 4: Map transitions (0x22) and return_to_login_from_world teardown.
    assert!(!host
        .world_session()
        .unwrap()
        .sim
        .world
        .ground_objects
        .is_empty());

    let slot_before = audio.borrow().music().active_slot();
    assert!(
        !audio.borrow().music().is_crossfading(),
        "prior map BGM crossfade must finish before testing 100 -> 101 deduplication"
    );

    // Transition 100 -> 101: shares Music_001 (deduplicates BGM), clears KObj, reloads ObstacleGrid.
    feed_s2c(&mut host, &sync_world_packet(101));
    now_ms += 56;
    host.tick(now_ms);
    assert!(
        host.world_session()
            .unwrap()
            .sim
            .world
            .ground_objects
            .is_empty(),
        "S2C 0x22 map transition must clear GroundObjectTable"
    );
    {
        let grid = host
            .world_session()
            .unwrap()
            .sim
            .world
            .obstacle_grid
            .as_ref()
            .expect("ObstacleGrid reloaded for map 101");
        assert_eq!(
            grid.get_cell_barrier(RegionCoord::new(0, 0), 3, 3),
            BarrierResult::Blocked(ObstacleKind::Normal)
        );
        assert_eq!(
            grid.get_cell_barrier(RegionCoord::new(0, 0), OBSTACLE_WALL_COL as i32, 2),
            BarrierResult::Clear
        );
    }
    {
        let director = host.audio_director().unwrap();
        assert_eq!(director.active_map_id(), Some(101));
        assert_eq!(audio.borrow().current_music_hash(), Some(map100_hash));
        assert!(audio.borrow().is_music_playing());
        assert_eq!(
            audio.borrow().music().active_slot(),
            slot_before,
            "shared BGM transition 100 -> 101 must keep active slot without restarting"
        );
        assert!(
            !audio.borrow().music().is_crossfading(),
            "shared BGM transition 100 -> 101 must not start a crossfade"
        );
    }

    // Transition 101 -> 200: switches to Music_002 and reloads ObstacleGrid for map 200.
    feed_s2c(&mut host, &sync_world_packet(200));
    now_ms += 56;
    host.tick(now_ms);
    {
        let grid = host
            .world_session()
            .unwrap()
            .sim
            .world
            .obstacle_grid
            .as_ref()
            .expect("ObstacleGrid reloaded for map 200");
        assert_eq!(
            grid.get_cell_barrier(RegionCoord::new(0, 0), 9, 9),
            BarrierResult::Blocked(ObstacleKind::Normal)
        );
        assert_eq!(
            grid.get_cell_barrier(RegionCoord::new(0, 0), 3, 3),
            BarrierResult::Clear
        );
    }
    {
        let director = host.audio_director().unwrap();
        assert_eq!(director.active_map_id(), Some(200));
        assert_eq!(audio.borrow().current_music_hash(), Some(map200_hash));
        assert!(audio.borrow().is_music_playing());
        assert_ne!(
            audio.borrow().music().active_slot(),
            slot_before,
            "new BGM transition 101 -> 200 must swap active music slot"
        );
        assert!(
            audio.borrow().music().is_crossfading(),
            "new BGM transition 101 -> 200 must initiate crossfade"
        );
    }

    // Return to login: clears world runtime state and restores Title BGM.
    host.return_to_login_from_world();
    assert!(!host.is_in_world());
    assert!(host.world_session().is_none());
    assert!(host.world_map_runtime().is_none());
    assert!(host.last_render_frame().is_none());
    assert!(host.world_render_inputs().is_none());
    {
        let director = host.audio_director().unwrap();
        assert!(director.is_in_title_mode());
        assert_eq!(director.active_map_id(), None);
        assert_eq!(audio.borrow().current_music_hash(), Some(title_hash));
        assert!(audio.borrow().is_music_playing());
    }
}
