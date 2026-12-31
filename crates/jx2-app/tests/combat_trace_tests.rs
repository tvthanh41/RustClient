use std::io::{self, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};

use jx2_app::GameSession;
use jx2_protocol::npc::{
    NpcMinFlags, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcMedSync, S2cNpcMinSync,
    S2cNpcNormalSync, S2cNpcPosMinSync, S2cNpcSyncWithoutPos, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_render::RegionCoord;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use tracing_subscriber::{filter::Targets, fmt, prelude::*};

const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;
const ENEMY_NPC_ID: u32 = 0x2001;
const ENEMY_MPS: (i32, i32) = (ACTIVE_MPS.0 + 40, ACTIVE_MPS.1 + 20);
const TRACE_DEBUG: &str = "jx2::combat_trace=debug";

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl Write for Capture {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> fmt::MakeWriter<'a> for Capture {
    type Writer = Self;

    fn make_writer(&'a self) -> Self {
        self.clone()
    }
}

fn trace_health(filter: &str, run: impl FnOnce()) -> Vec<String> {
    let capture = Capture::default();
    let subscriber = tracing_subscriber::registry()
        .with(
            fmt::layer()
                .with_ansi(false)
                .without_time()
                .with_writer(capture.clone()),
        )
        .with(filter.parse::<Targets>().expect("valid trace filter"));
    tracing::subscriber::with_default(subscriber, run);
    let log = String::from_utf8(capture.0.lock().unwrap().clone()).expect("UTF-8 log");
    log.lines()
        .filter(|line| line.contains("combat_hp_sync"))
        .map(str::to_owned)
        .collect()
}

fn real_vfs() -> Arc<VirtualFileSystem> {
    let root = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    let mut vfs = VirtualFileSystem::new(root, FindFileMode::PakFirst);
    for name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak = root.join("data").join(name);
        vfs.add_package(
            PakArchive::open(&pak).unwrap_or_else(|err| panic!("{}: {err}", pak.display())),
        );
    }
    Arc::new(vfs)
}

fn feed_s2c(session: &mut GameSession, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let frame = dispatcher
        .encode_s2c(packet)
        .expect("encode typed NPC sync");
    assert!(session.feed_network_frame(&frame), "dispatch {packet:?}");
}
fn sync_world_packet(subworld_id: u32, center: RegionCoord) -> ServerPacket {
    ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id,
        region_id: center.region_id(),
        weather: 0,
        reserved: [0; 4],
    })
}

fn local_player_sync_packet(player_id: u32, mps: (i32, i32)) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
        sex: 1,
        figure: 0,
        level: 30,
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
        mana: 100,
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
        name: "HeroLocal".to_string(),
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

fn enemy_npc_sync_packet(id: u32, mps: (i32, i32), life_percent: u8) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: mps.0 as u32,
            mps_y: mps.1 as u32,
            life_percent,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: 1,
        kind: 0,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_flags: 0,
        state_byte: 0,
        stats_3d_41: [0; 5],
        camp: 2,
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
        name: format!("Enemy{id}"),
    }))
}

fn entity_life_percent(session: &GameSession, dw_id: u32) -> u8 {
    let key = session
        .sim
        .world
        .get_by_dw_id(dw_id)
        .expect("entity must exist");
    session
        .sim
        .world
        .get(key)
        .expect("entity slot must exist")
        .life_percent
}

fn health_session(vfs: &Arc<VirtualFileSystem>) -> GameSession {
    let mut session = GameSession::new(WorldSimulation::new(Arc::clone(vfs)).expect("world"));
    feed_s2c(&mut session, &sync_world_packet(100, ACTIVE_CENTER));
    feed_s2c(
        &mut session,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS),
    );
    feed_s2c(
        &mut session,
        &enemy_npc_sync_packet(ENEMY_NPC_ID, ENEMY_MPS, 100),
    );
    assert_eq!(entity_life_percent(&session, ENEMY_NPC_ID), 100);
    session
}

fn position_sync(id: u32, mps: (i32, i32), life_percent: u8) -> ServerPacket {
    ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
        id,
        position: PackedNpcPosition {
            mps_x: mps.0 as u32,
            mps_y: mps.1 as u32,
            life_percent,
            dir: 0,
            flag_bit30: false,
        },
        flags1: (1 << 4) | 2,
        flags2: 0,
    })
}

fn min_sync(id: u32, life_percent: u8) -> ServerPacket {
    ServerPacket::NpcMinSync(S2cNpcMinSync {
        id,
        life_percent,
        dir: 0,
        flags: NpcMinFlags {
            bit15: true,
            value3: 2,
            ..NpcMinFlags::default()
        },
    })
}

fn med_sync(word_param: u16, byte_param1: u8) -> ServerPacket {
    ServerPacket::NpcMedSync(S2cNpcMedSync {
        id: ENEMY_NPC_ID,
        mps_x: ENEMY_MPS.0 as u32,
        mps_y: ENEMY_MPS.1 as u32,
        life_percent: 75,
        dir: 0,
        related_id: 0,
        word_param,
        byte_param1,
        byte_param2: 0,
    })
}

#[test]
fn combat_trace_reports_authoritative_npc_health() {
    let vfs = real_vfs();
    let cases = [
        ("0x25", position_sync(ENEMY_NPC_ID, ENEMY_MPS, 75)),
        ("0x6d", min_sync(ENEMY_NPC_ID, 75)),
        ("0x7e", med_sync(1, 1)),
        (
            "0x40",
            ServerPacket::NpcSyncWithoutPos(S2cNpcSyncWithoutPos {
                id: ENEMY_NPC_ID,
                npc_setting_idx: 1,
                mps_x: ENEMY_MPS.0 as u32,
                mps_y: ENEMY_MPS.1 as u32,
                life_percent: 75,
                duration_s: 0,
                state_raw: [0; 8],
            }),
        ),
    ];
    for (opcode, packet) in &cases {
        let mut session = health_session(&vfs);
        let events = trace_health(TRACE_DEBUG, || {
            for _ in 0..2 {
                feed_s2c(&mut session, packet);
                assert_eq!(entity_life_percent(&session, ENEMY_NPC_ID), 75);
            }
        });
        assert_eq!(events.len(), 2, "{opcode}: {events:?}");
        for (event, previous) in events.iter().zip([100, 75]) {
            for field in [
                format!("opcode={opcode}"),
                format!("target_id={ENEMY_NPC_ID}"),
                format!("prev_life_percent=Some({previous})"),
                "wire_life_percent=75".to_owned(),
                "applied_life_percent=75".to_owned(),
            ] {
                assert!(event.contains(&field), "missing {field}: {event}");
            }
        }
    }

    let mut session = health_session(&vfs);
    let local_life = entity_life_percent(&session, LOCAL_PLAYER_ID);
    for packet in [
        position_sync(LOCAL_PLAYER_ID, ACTIVE_MPS, 75),
        min_sync(LOCAL_PLAYER_ID, 75),
        position_sync(ENEMY_NPC_ID + 1, ENEMY_MPS, 75),
        med_sync(0, 0),
    ] {
        let events = trace_health(TRACE_DEBUG, || feed_s2c(&mut session, &packet));
        assert!(
            events.is_empty(),
            "unexpected trace for {packet:?}: {events:?}"
        );
    }
    assert_eq!(entity_life_percent(&session, LOCAL_PLAYER_ID), local_life);
    assert_eq!(entity_life_percent(&session, ENEMY_NPC_ID), 100);

    let events = trace_health("info", || feed_s2c(&mut session, &cases[0].1));
    assert_eq!(entity_life_percent(&session, ENEMY_NPC_ID), 75);
    assert!(events.is_empty(), "unexpected INFO trace: {events:?}");
}
