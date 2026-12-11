//! `TASK-13-19`: Headless deterministic combat replay and 2,000-projectile benchmark.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jx2_app::game_loop::TICK_DURATION;
use jx2_app::{CombatAction, CombatInputOutcome, GameSession};
use jx2_combat::{CastDecision, MissileDef, MissileSpawnParams};
use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerAttrSync, S2cPlayerNormalSync};
use jx2_protocol::{
    ClientPacket, CombatStatusPayload, MissileSyncPhase, ProtocolDispatcher, S2cCombatFeedback,
    S2cCombatStatus, S2cMissileRemove, S2cMissileSync, S2cSyncWorld, ServerPacket,
};
use jx2_render::coords::mps_to_map;
use jx2_render::{IsometricCamera, RegionCoord, WorldMpsCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcDoing, RenderFrame, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;
const ENEMY_NPC_ID: u32 = 0x2001;
const SKILL_ID: u16 = 1;
const SKILL_LEVEL: u8 = 1;
const BENCH_PROJECTILE_COUNT: usize = 2_000;
const BENCH_TICKS: usize = 100;

fn real_vfs() -> Result<Arc<VirtualFileSystem>, Box<dyn std::error::Error>> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        return Err(format!("real client folder missing: {REAL_CLIENT_DIR}").into());
    }
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        if !pak_path.exists() {
            return Err(format!("required pak missing: {}", pak_path.display()).into());
        }
        let archive = PakArchive::open(&pak_path)?;
        vfs.add_package(archive);
    }
    Ok(Arc::new(vfs))
}

fn encode_s2c(packet: &ServerPacket) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut dispatcher = ProtocolDispatcher::new();
    Ok(dispatcher.encode_s2c(packet)?.to_vec())
}

fn encode_c2s(packet: &ClientPacket) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut dispatcher = ProtocolDispatcher::new();
    Ok(dispatcher.encode_c2s(packet)?.to_vec())
}

fn feed_s2c(
    session: &mut GameSession,
    label: &str,
    packet: &ServerPacket,
) -> Result<(), Box<dyn std::error::Error>> {
    let bytes = encode_s2c(packet)?;
    let applied = session.feed_network_frame(&bytes);
    if !applied {
        return Err(format!("failed to apply S2C frame {label}").into());
    }
    println!(
        "  [S2C {label}] {} bytes -> {:02x?}",
        bytes.len(),
        &bytes[..bytes.len().min(16)]
    );
    Ok(())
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

fn enemy_npc_sync_packet(id: u32, mps: (i32, i32)) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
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
        name: format!("Enemy{id}"),
    }))
}

fn life_percent_of(session: &GameSession, dw_id: u32) -> Result<u8, Box<dyn std::error::Error>> {
    let key = session
        .sim
        .world
        .get_by_dw_id(dw_id)
        .ok_or_else(|| format!("missing entity {dw_id:#x}"))?;
    Ok(session
        .sim
        .world
        .get(key)
        .ok_or_else(|| format!("missing entity slot {dw_id:#x}"))?
        .life_percent)
}

fn print_overhead_descriptors(label: &str, frame: &RenderFrame) {
    println!(
        "{label}: overlays={}, local_statuses={}, combat_feedback={}",
        frame.overlays.len(),
        frame.local_statuses.len(),
        frame.combat_feedback.len()
    );
    for ov in &frame.overlays {
        let life_pct = ov.health_bar.as_ref().map(|hb| hb.life_percent);
        println!(
            "  overlay: entity={:#x}, lines={}, health_bar_life_pct={life_pct:?}, anchor=({:.1}, {:.1})",
            ov.entity_id,
            ov.lines.len(),
            ov.anchor.x,
            ov.anchor.y
        );
    }
    for st in &frame.local_statuses {
        println!(
            "  local_status: status_id={:#x}, remaining_seconds={}, title={:?}",
            st.status_id, st.remaining_seconds, st.title
        );
    }
    for fb in &frame.combat_feedback {
        println!(
            "  feedback: entity={:#x}, amount={}, kind={}, remaining_ticks={}, world_mps={:?}",
            fb.entity_dw_id, fb.amount, fb.kind, fb.remaining_ticks, fb.world_mps
        );
    }
}

/// Runs the deterministic combat scenario through public client entry points. Legacy anchor: 0x004eabe0.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let vfs = real_vfs()?;
    let sim = WorldSimulation::new(vfs)?;
    let mut session = GameSession::new(sim);
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let mut now = Instant::now();

    println!("=== 1. Feeding initial S2C frames (0x22, 0x23, 0x24, 0x32/3, 0x4d, 0x35) ===");
    feed_s2c(
        &mut session,
        "0x22 SyncWorld",
        &sync_world_packet(100, ACTIVE_CENTER),
    )?;
    feed_s2c(
        &mut session,
        "0x23 PlayerNormalSync",
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS),
    )?;
    let enemy_mps = (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1);
    feed_s2c(
        &mut session,
        "0x24 NpcNormalSync",
        &enemy_npc_sync_packet(ENEMY_NPC_ID, enemy_mps),
    )?;
    let skill_val = (u32::from(SKILL_ID) | (u32::from(SKILL_LEVEL) << 16)) as i32;
    feed_s2c(
        &mut session,
        "0x32/3 PlayerAttrSync(skill)",
        &ServerPacket::PlayerAttrSync(S2cPlayerAttrSync {
            attr_id: 3,
            value: skill_val,
        }),
    )?;
    feed_s2c(
        &mut session,
        "0x4d CombatStatus(0x96)",
        &ServerPacket::CombatStatus(S2cCombatStatus {
            status_id: 0x96,
            active: true,
            duration_ticks: 37,
            payload: CombatStatusPayload::None,
        }),
    )?;
    feed_s2c(
        &mut session,
        "0x35 CombatFeedbackHit",
        &ServerPacket::CombatFeedback(S2cCombatFeedback {
            opcode: S2cCombatFeedback::HIT_OPCODE,
            target_dw_id: ENEMY_NPC_ID,
            amount: 250,
            raw_kind: 0,
        }),
    )?;

    let local_life_before = life_percent_of(&session, LOCAL_PLAYER_ID)?;
    let enemy_life_before = life_percent_of(&session, ENEMY_NPC_ID)?;
    println!("Initial life_percent: local={local_life_before}%, enemy={enemy_life_before}%");

    let initial_frame = session.update_simulated(Duration::ZERO, now, &camera);
    print_overhead_descriptors("Initial overhead descriptors", &initial_frame);

    println!("\n=== 2. Driving ShortcutSkill + MouseForce1 -> update_simulated -> drain_outbound_packets -> 0x2b/0x75 ===");
    let bind_outcome = session.handle_combat_action(
        CombatAction::DirectShortcutSkill(0),
        &camera,
        None,
        Some(SKILL_ID),
    );
    let select_outcome =
        session.handle_combat_action(CombatAction::ShortcutSkill(0), &camera, None, None);
    let cast_outcome = session.handle_combat_action(
        CombatAction::MouseForce1 {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(ENEMY_NPC_ID),
        None,
    );
    println!(
        "Input outcomes: bind={bind_outcome:?}, select={select_outcome:?}, cast={cast_outcome:?}"
    );
    if !matches!(
        cast_outcome,
        CombatInputOutcome::Cast(CastDecision::Admitted(_))
    ) {
        return Err(format!("expected admitted cast, got {cast_outcome:?}").into());
    }

    let outbound = session.drain_outbound_packets();
    for (idx, pkt) in outbound.iter().enumerate() {
        let bytes = encode_c2s(pkt)?;
        println!("  [C2S #{idx}] {} bytes -> {:02x?}", bytes.len(), bytes);
    }

    let mut last_frame = session.update_simulated(Duration::ZERO, now, &camera);
    let mut cast_ticks = 0usize;
    for _ in 0..32 {
        let local_key = session
            .sim
            .world
            .get_by_dw_id(LOCAL_PLAYER_ID)
            .ok_or("missing local player during cast")?;
        let local = session
            .sim
            .world
            .get(local_key)
            .ok_or("missing local player slot during cast")?;
        if local.doing == NpcDoing::Stand && local.active_cast.is_none() {
            break;
        }
        now += TICK_DURATION;
        last_frame = session.update_simulated(TICK_DURATION, now, &camera);
        cast_ticks += 1;
    }
    let local_key = session
        .sim
        .world
        .get_by_dw_id(LOCAL_PLAYER_ID)
        .ok_or("missing local player after cast")?;
    let local = session
        .sim
        .world
        .get(local_key)
        .ok_or("missing local player slot after cast")?;
    if local.doing != NpcDoing::Stand || local.active_cast.is_some() {
        return Err(format!(
            "expected cast to complete to Stand, got doing={:?}, active_cast={:?}",
            local.doing, local.active_cast
        )
        .into());
    }
    println!(
        "Cast completed after {cast_ticks} ticks: doing={:?}, active_cast={:?}",
        local.doing, local.active_cast
    );

    print_overhead_descriptors("Post-cast overhead descriptors", &last_frame);

    feed_s2c(
        &mut session,
        "0x2b MissileSync(Fly)",
        &ServerPacket::MissileSync(S2cMissileSync {
            phase: MissileSyncPhase::Fly,
            skill_level: SKILL_LEVEL,
            skill_id: SKILL_ID,
            mps_x: ACTIVE_MPS.0,
            mps_y: ACTIVE_MPS.1,
            missile_id: 9001,
            launcher_dw_id: LOCAL_PLAYER_ID,
        }),
    )?;
    for tick_idx in 0..3 {
        now += TICK_DURATION;
        let frame = session.update_simulated(TICK_DURATION, now, &camera);
        let coords: Vec<(i32, i32)> = frame.missiles.iter().map(|m| m.world_mps).collect();
        println!(
            "  tick +{tick_idx}: active_missiles={}, coords={coords:?}",
            frame.missiles.len()
        );
    }
    feed_s2c(
        &mut session,
        "0x75 MissileRemove",
        &ServerPacket::MissileRemove(S2cMissileRemove { missile_id: 9001 }),
    )?;
    now += TICK_DURATION;
    let after_remove_frame = session.update_simulated(TICK_DURATION, now, &camera);
    println!(
        "After 0x75 MissileRemove: active_missiles={}",
        after_remove_frame.missiles.len()
    );

    let local_life_after = life_percent_of(&session, LOCAL_PLAYER_ID)?;
    let enemy_life_after = life_percent_of(&session, ENEMY_NPC_ID)?;
    println!("Post-replay life_percent: local={local_life_after}%, enemy={enemy_life_after}%");
    if local_life_after != local_life_before || enemy_life_after != enemy_life_before {
        return Err(format!(
            "STOP: client-side cast/missile mutated HP without authoritative S2C entity sync (local {local_life_before}->{local_life_after}, enemy {enemy_life_before}->{enemy_life_after})"
        )
        .into());
    }

    println!(
        "\n=== 3. Benchmarking {BENCH_PROJECTILE_COUNT} active projectiles over {BENCH_TICKS} ticks ==="
    );
    let bench_def = MissileDef {
        id: 1,
        name_raw: Vec::new(),
        missile_type: 2,
        lifetime: 200,
        height: 60,
        speed: 4,
        z_speed: 0,
        z_acceleration: 0,
        collid_range_w: 0,
        collid_range_h: 0,
        damage_range_w: 0,
        damage_range_h: 0,
        param1: 0,
        param2: 0,
        auto_explode: 0,
        move_kind: 1,
        damage_num_limit: 0,
    };
    let current_tick = session.sim.loop_rate;
    for i in 0..BENCH_PROJECTILE_COUNT {
        let mps_x = ACTIVE_MPS.0 + (i as i32 % 32);
        let mps_y = ACTIVE_MPS.1 + (i as i32 / 32);
        session.sim.world.missiles.spawn(
            &bench_def,
            MissileSpawnParams {
                net_id: Some(20_000 + i as u32),
                skill_id: SKILL_ID,
                skill_level: SKILL_LEVEL,
                launcher_dw_id: LOCAL_PLAYER_ID,
                target_dw_id: None,
                wait_ticks: 0,
                dir: (i % 64) as u8,
                valid_object: 0,
                spatial: mps_to_map(WorldMpsCoord::new_2d(mps_x, mps_y)),
                last_sync_tick: current_tick,
                spawn_tick: current_tick,
                ..Default::default()
            },
        );
    }
    println!(
        "Spawned {} active missiles in WorldState.",
        session.sim.world.missiles.len()
    );

    let mut total_us: f64 = 0.0;
    let mut max_us: f64 = 0.0;
    for _ in 0..BENCH_TICKS {
        now += TICK_DURATION;
        let t0 = Instant::now();
        let _frame = session.update_simulated(TICK_DURATION, now, &camera);
        let dt_us = t0.elapsed().as_secs_f64() * 1_000_000.0;
        total_us += dt_us;
        if dt_us > max_us {
            max_us = dt_us;
        }
    }
    let remaining_missiles = session.sim.world.missiles.len();
    if remaining_missiles != BENCH_PROJECTILE_COUNT {
        return Err(format!(
            "expected {BENCH_PROJECTILE_COUNT} active missiles after {BENCH_TICKS} ticks, got {remaining_missiles}"
        )
        .into());
    }
    let mean_us = total_us / BENCH_TICKS as f64;
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(0);
    let cpu_id = std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| "unknown".to_string());
    println!(
        "Benchmark ({BENCH_PROJECTILE_COUNT} active projectiles x {BENCH_TICKS} ticks, remaining={remaining_missiles}, profile={profile}, OS={}, ARCH={}, CPUs={cpus}, CPU={cpu_id}): mean={mean_us:.2} us/tick, max={max_us:.2} us/tick",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    if mean_us > 1_000.0 {
        return Err(format!(
            "STOP: 2,000-projectile tick benchmark exceeded 1.0 ms/tick (mean={mean_us:.2} us/tick)"
        )
        .into());
    }

    Ok(())
}
