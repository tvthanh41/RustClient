#[allow(dead_code)]
mod economy_legacy_common;

use std::io::{self, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use economy_legacy_common::{
    enter_legacy_economy_world, feed_world_s2c, full_world_vfs_from_data_dir,
};
use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::{CombatAction, CombatInputOutcome, GameSession};
use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cSyncWorld};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ClientPacket, ServerPacket, WireAttackTarget};
use jx2_render::{IsometricCamera, WorldMpsCoord};
use jx2_screens::host::{world_item_layouts, ScreenHost};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{DawnUiShell, LayoutLoader};
use jx2_vfs::VirtualFileSystem;
use jx2_world::{RegionCoord, WorldSimulation};
use tracing_subscriber::{filter::Targets, fmt, prelude::*};

const DATA_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data";
const VIEWPORT: (u32, u32) = (800, 600);
const LOCAL_PLAYER_ID: u32 = 1001;
const LOCAL_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const NEAR_NPC_ID: u32 = 3201;
const FAR_NPC_ID: u32 = 3202;
const NEAR_MPS: (i32, i32) = (LOCAL_MPS.0 + 40, LOCAL_MPS.1 + 20);
const FAR_MPS: (i32, i32) = (LOCAL_MPS.0 + 280, LOCAL_MPS.1 + 120);
const SKILL_NORMAL_ATTACK: u16 = 1;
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

fn trace_events(filter: &str, event: &str, run: impl FnOnce()) -> Vec<String> {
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
        .filter(|line| line.contains(event))
        .map(str::to_owned)
        .collect()
}

fn world_host() -> ScreenHost {
    static VFS: OnceLock<Arc<VirtualFileSystem>> = OnceLock::new();
    let vfs = VFS.get_or_init(|| full_world_vfs_from_data_dir(Path::new(DATA_DIR)));
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("world simulation");
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(GameSession::new(sim), vfs, None)
        .expect("attach world");

    feed_world_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(3, 3).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_world_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_PLAYER_ID,
            sex: u8::from(RoleSex::Male),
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
            field_1f: 100,
            life: 100,
            field_27: 100,
            mana: 100,
            field_2f: 0,
            attr_11_raw: 100,
            field_33: 0,
            map_x: LOCAL_MPS.0,
            map_y: LOCAL_MPS.1,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "LocalHero".to_owned(),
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
    select_attack_skills(&mut host);
    host.tick(10);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();
    host
}

fn select_attack_skills(host: &mut ScreenHost) {
    let session = host.world_session_mut().expect("world session");
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(SKILL_NORMAL_ATTACK, 1);
    assert!(session.select_skill(SKILL_NORMAL_ATTACK));
    assert!(session.select_left_skill(SKILL_NORMAL_ATTACK, Some(1)));
}

fn spawn_npc(host: &mut ScreenHost, dw_id: u32, mps: (i32, i32)) {
    feed_world_s2c(
        host,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id: dw_id,
            position: PackedNpcPosition {
                mps_x: mps.0 as u32,
                mps_y: mps.1 as u32,
                life_percent: 100,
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
            name: "Hostile".to_owned(),
        })),
    );
}

fn camera_at(mps: (i32, i32)) -> IsometricCamera {
    IsometricCamera::with_focus(mps.0, mps.1, VIEWPORT.0, VIEWPORT.1)
}

fn click_npc(host: &mut ScreenHost, button: MouseButton, mps: (i32, i32), now_ms: u32) {
    let point = camera_at(LOCAL_MPS).world_to_screen(WorldMpsCoord::new_2d(mps.0, mps.1));
    let click = InputEvent::MouseDown {
        button,
        logical: (point.x, point.y - 20.0),
    };
    let result = host.handle_input(&click, now_ms, &FixedMetrics { per_char: 7 });
    assert!(result.consumed, "hostile click must reach the viewport");
}

fn assert_input(event: &str, slot: &str, tick: u64, id: u32, outcome: &str) {
    for field in [
        format!("slot=\"{slot}\""),
        format!("tick={tick}"),
        "selected=Some((1, 1))".to_owned(),
        format!("picked=Some({id})"),
        "shift=false".to_owned(),
        format!("outcome={outcome}"),
    ] {
        assert!(event.contains(&field), "missing {field}: {event}");
    }
}

#[test]
fn combat_input_trace_logs_right_and_left_click_outcomes_and_respects_filter() {
    let mut near = world_host();
    spawn_npc(&mut near, NEAR_NPC_ID, NEAR_MPS);
    let tick = near.world_session().unwrap().sim.world.current_tick;
    let right = trace_events(TRACE_DEBUG, "combat_input", || {
        click_npc(&mut near, MouseButton::Right, NEAR_MPS, 100);
        click_npc(&mut near, MouseButton::Right, NEAR_MPS, 101);
    });
    assert_eq!(right.len(), 2, "{right:?}");
    assert_input(&right[0], "right", tick, NEAR_NPC_ID, "Cast(Admitted(");
    assert_input(
        &right[1],
        "right",
        tick,
        NEAR_NPC_ID,
        "Cast(Rejected(OnCooldown",
    );

    let mut far = world_host();
    spawn_npc(&mut far, FAR_NPC_ID, FAR_MPS);
    let tick = far.world_session().unwrap().sim.world.current_tick;
    let chase = trace_events(TRACE_DEBUG, "combat_input", || {
        click_npc(&mut far, MouseButton::Right, FAR_MPS, 200);
    });
    assert_eq!(chase.len(), 1, "{chase:?}");
    assert_input(&chase[0], "right", tick, FAR_NPC_ID, "Moved(true)");

    let mut left = world_host();
    spawn_npc(&mut left, NEAR_NPC_ID, NEAR_MPS);
    let tick = left.world_session().unwrap().sim.world.current_tick;
    let events = trace_events(TRACE_DEBUG, "combat_input", || {
        click_npc(&mut left, MouseButton::Left, NEAR_MPS, 300);
    });
    assert_eq!(events.len(), 1, "{events:?}");
    assert_input(&events[0], "left", tick, NEAR_NPC_ID, "Cast(Admitted(");

    let mut silent = world_host();
    spawn_npc(&mut silent, NEAR_NPC_ID, NEAR_MPS);
    let events = trace_events("info", "combat_input", || {
        click_npc(&mut silent, MouseButton::Right, NEAR_MPS, 400);
    });
    assert!(events.is_empty(), "{events:?}");
    assert!(silent
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .iter()
        .any(is_attack));
}

fn is_attack(packet: &ClientPacket) -> bool {
    matches!(packet, ClientPacket::NpcCommandSync(cmd) if cmd.decode_attack().is_some())
}

fn attack_after_sync_end(host: &mut ScreenHost, player_mps: (i32, i32), target_mps: (i32, i32)) {
    select_attack_skills(host);
    spawn_npc(host, NEAR_NPC_ID, target_mps);
    let session = host.world_session_mut().expect("world session");
    assert!(session.sync_end_received());
    let camera = camera_at(player_mps);
    let point = camera.world_to_screen(WorldMpsCoord::new_2d(target_mps.0, target_mps.1));
    let outcome = session.handle_combat_action(
        CombatAction::MouseForce1 {
            logical: (point.x, point.y),
        },
        &camera,
        Some(NEAR_NPC_ID),
        None,
    );
    assert!(
        matches!(
            outcome,
            CombatInputOutcome::Cast(jx2_combat::CastDecision::Admitted(_))
        ),
        "{outcome:?}"
    );
}

#[test]
fn combat_attack_enqueued_trace_correlates_with_mock_game_server_frame() {
    let mut connected = enter_legacy_economy_world(Path::new(DATA_DIR));
    let player_mps = (128, 128);
    attack_after_sync_end(&mut connected.host, player_mps, (168, 148));
    let events = trace_events(TRACE_DEBUG, "combat_attack_enqueued", || {
        connected.host.tick(connected.now_ms + 16);
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    let attack = loop {
        let packet = connected
            .c2s_rx
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("mock GameServer receives attack after SyncEnd");
        if let ClientPacket::NpcCommandSync(cmd) = packet {
            if let Some(attack) = cmd.decode_attack() {
                break attack;
            }
        }
        assert!(Instant::now() < deadline, "timed out waiting for attack");
    };
    assert_eq!(attack.target, WireAttackTarget::EntityId(NEAR_NPC_ID));
    assert_eq!(
        (attack.skill_id, attack.skill_level),
        (SKILL_NORMAL_ATTACK, 1)
    );
    assert_eq!(events.len(), 1, "{events:?}");
    let event = &events[0];
    for field in [
        format!("skill_id={}", attack.skill_id),
        format!("skill_level={}", attack.skill_level),
        format!("target={:?}", attack.target),
        format!(
            "tick={}",
            connected
                .host
                .world_session()
                .unwrap()
                .sim
                .world
                .current_tick
        ),
    ] {
        assert!(event.contains(&field), "missing {field}: {event}");
    }

    let mut disconnected = world_host();
    feed_world_s2c(&mut disconnected, &ServerPacket::SyncEnd);
    attack_after_sync_end(&mut disconnected, LOCAL_MPS, NEAR_MPS);
    let events = trace_events(TRACE_DEBUG, "combat_attack_enqueued", || {
        disconnected.tick(26)
    });
    assert!(events.is_empty(), "{events:?}");
    assert!(disconnected
        .world_session_mut()
        .unwrap()
        .drain_sendable_outbound_packets()
        .iter()
        .any(is_attack));
}
