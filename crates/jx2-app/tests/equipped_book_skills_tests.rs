//! `TASK-22-73C`: Integration tests for equipped Main Book (`0x0b` / `0x6b`) and
//! Sub-Book (`0x09` / `0x70`) skill grants in effective roster, selection, sync and casting.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

use jx2_app::game_loop::TICK_DURATION;
use jx2_app::{CombatAction, CombatInputOutcome, GameSession};
use jx2_combat::{AdmittedCast, CastDecision, CastRejection, CastTarget, SkillDef};
use jx2_item::{default_profile_rooms, EquipmentSlot, ItemKey, ROOM_BAG, ROOM_EQUIP};
use jx2_protocol::combat::S2cSkillModifierRecord;
use jx2_protocol::item::{S2cIdentifyItemSync, S2cItemMoved};
use jx2_protocol::npc::{
    NpcCommandKind, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcTagValueSync,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync, S2cPlayerRebornSync};
use jx2_protocol::quest::S2cSyncTaskValue;
use jx2_protocol::{
    ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cItemRemove, S2cItemSync, S2cSyncWorld,
    ServerPacket, WireAttackTarget,
};
use jx2_render::{IsometricCamera, RegionCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcDoing, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;
const OTHER_PLAYER_ID: u32 = 0x1002;
const HOSTILE_NPC_ID: u32 = 0x2001;

static TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("{prefix}_{}_{}", std::process::id(), id));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn real_vfs() -> Arc<VirtualFileSystem> {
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
        .chain(["script.pak"])
    {
        let pak_path = data_dir.join(pak_name);
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn overlay_vfs(temp: &TempDirGuard) -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(&temp.path, FindFileMode::DiskFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        .chain(["script.pak"])
    {
        let pak_path = data_dir.join(pak_name);
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn all_equipment_slots() -> Vec<EquipmentSlot> {
    (0u8..=20).map(EquipmentSlot::new).collect()
}

fn encode_s2c(packet: &ServerPacket) -> Vec<u8> {
    let mut encoder = ProtocolDispatcher::new();
    encoder
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec()
}

fn feed_s2c(session: &mut GameSession, packet: &ServerPacket) {
    assert!(
        session.feed_network_frame(&encode_s2c(packet)),
        "S2C packet must apply cleanly"
    );
}

fn feed_learned_skill(session: &mut GameSession, skill_id: u16, level: u16) {
    let mut frame = [0x32u8, 3, 0, 0, 0, 0];
    frame[2..4].copy_from_slice(&skill_id.to_le_bytes());
    frame[4..6].copy_from_slice(&level.to_le_bytes());
    assert!(
        session.feed_network_frame(&frame),
        "0x32/3 learned skill frame must apply cleanly"
    );
}

fn sync_world_packet(subworld_id: u32, center: RegionCoord) -> ServerPacket {
    ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id,
        region_id: center.region_id(),
        weather: 0,
        reserved: [0; 4],
    })
}

fn player_sync_packet(player_id: u32, level: u8, route: u8, mps: (i32, i32)) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
        sex: 1,
        figure: 1,
        level,
        camp: route,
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
        life: 500,
        field_27: 0,
        mana: 500,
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
        name: format!("Hero{player_id}"),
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

fn npc_sync_packet(id: u32, mps: (i32, i32), kind: u8, camp: u8) -> ServerPacket {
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
        name: format!("Npc{id}"),
    }))
}

fn make_book_sync(
    item_id: u32,
    detail: u8,
    particular: u16,
    book_skill_level: u8,
    equip_slot: u8,
) -> ServerPacket {
    let mut pkt = S2cItemSync::new(
        item_id,
        0,
        detail,
        particular,
        50,
        10,
        ItemGridCoord::new(ROOM_EQUIP, 0, equip_slot),
    );
    pkt.magic_level = [
        u16::from_le_bytes([90, 90]),
        u16::from_le_bytes([90, 90]),
        u16::from_le_bytes([4, book_skill_level]),
    ];
    ServerPacket::ItemSync(Box::new(pkt))
}

fn make_book_row(
    name: &str,
    detail: u8,
    particular: u16,
    skill_col: &str,
    req_level: u8,
    req_route: u8,
) -> Vec<u8> {
    let mut cols: Vec<String> = vec![String::new(); 30];
    cols[0] = name.to_string();
    cols[1] = "0".to_string();
    cols[2] = detail.to_string();
    cols[3] = particular.to_string();
    cols[7] = skill_col.to_string();
    cols[24] = req_level.to_string();
    cols[27] = req_route.to_string();
    let mut line = cols.join("\t").into_bytes();
    line.extend_from_slice(b"\r\n");
    line
}

fn write_synthetic_book_table(temp: &TempDirGuard, rows: &[Vec<u8>]) {
    let item_dir = temp.path.join("settings").join("item");
    std::fs::create_dir_all(&item_dir).expect("create settings/item dir");
    let mut bytes = Vec::new();
    let header: Vec<String> = (0..30).map(|i| format!("Col{i}")).collect();
    bytes.extend_from_slice(header.join("\t").as_bytes());
    bytes.extend_from_slice(b"\r\n");
    for row in rows {
        bytes.extend_from_slice(row);
    }
    std::fs::write(item_dir.join("book.txt"), bytes).expect("write book.txt");
}

fn setup_session(vfs: &Arc<VirtualFileSystem>, level: u8, route: u8) -> GameSession {
    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    session
        .configure_items(vfs, &default_profile_rooms(), &all_equipment_slots())
        .expect("configure_items must succeed");
    feed_s2c(&mut session, &sync_world_packet(100, ACTIVE_CENTER));
    feed_s2c(
        &mut session,
        &player_sync_packet(LOCAL_PLAYER_ID, level, route, ACTIVE_MPS),
    );
    let _ = session.drain_outbound_packets();
    session
}

#[test]
fn book_template_grants_two_skills() {
    // 1. Real client data: (0, 0x6b, 30051) has col[7] = "30235;30236", req level 90, route 11.
    let vfs = real_vfs();
    let mut session = setup_session(&vfs, 90, 11);

    let tpl = session
        .item_catalog()
        .expect("catalog")
        .get(ItemKey {
            genre: 0,
            detail: 0x6b,
            particular: 30051,
        })
        .expect("book (0, 0x6b, 30051) must exist in real book.txt");
    assert_eq!(tpl.miji_skill_id(), Some(30235));
    assert_eq!(tpl.miji_secondary_skill_id(), Some(30236));

    // Equip without any learned-skill packet.
    feed_s2c(&mut session, &make_book_sync(9001, 0x6b, 30051, 7, 0x0b));

    // Learned roster remains empty; effective roster contains both IDs at mastery 7.
    assert!(session.sim.world.local_skills.base_level(30235).is_none());
    assert!(session.sim.world.local_skills.base_level(30236).is_none());
    let effective = session.effective_skill_roster();
    assert_eq!(effective.base_level(30235), Some(7));
    assert_eq!(effective.base_level(30236), Some(7));

    // 30235 (active, CastInLeftKey=0) reaches right selector only; 30236 (passive, Type=3) reaches neither.
    let left = session.left_skill_candidates();
    let right = session.right_skill_candidates();
    assert!(
        !left.iter().any(|&(id, _)| id == 30235 || id == 30236),
        "neither CastInLeftKey=0 30235 nor passive 30236 may appear in left_skill_candidates"
    );
    assert!(
        right.contains(&(30235, 7)),
        "eligible active book skill 30235 must appear in right_skill_candidates at level 7"
    );
    assert!(
        !right.iter().any(|&(id, _)| id == 30236),
        "passive book skill 30236 must not appear in right_skill_candidates"
    );

    // 2. Missing or zero primary (";30236" and "0;30236") must not suppress a valid secondary.
    let temp = TempDirGuard::new("jx2_book_missing_primary");
    write_synthetic_book_table(
        &temp,
        &[
            make_book_row("EmptyPrimary", 0x6b, 501, ";30236", 1, 0),
            make_book_row("ZeroPrimary", 0x6b, 502, "0;30236", 1, 0),
        ],
    );
    let ovfs = overlay_vfs(&temp);
    let mut osession = setup_session(&ovfs, 90, 11);

    feed_s2c(&mut osession, &make_book_sync(9011, 0x6b, 501, 5, 0x0b));
    assert_eq!(osession.effective_skill_level(30236), Some(5));

    feed_s2c(
        &mut osession,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 9011 }),
    );
    feed_s2c(&mut osession, &make_book_sync(9012, 0x6b, 502, 6, 0x0b));
    assert_eq!(osession.effective_skill_level(30236), Some(6));
}

#[test]
fn subbook_style_and_route_gates() {
    let temp = TempDirGuard::new("jx2_subbook_gates");
    write_synthetic_book_table(
        &temp,
        &[
            // Sub-book whose primary has Type=20, Style1=3 (requires prereq >= 10, delta mode).
            make_book_row("SubStyle3", 0x70, 601, "40001;40002", 1, 0),
            // Sub-book whose primary has Type=3, Style1=14 (NOT Style1 3/7 -> no prereq >= 10).
            make_book_row("SubType3Style14", 0x70, 602, "40003", 1, 0),
            // Main book with route-gated skill 40004 (Route=11).
            make_book_row("MainRouteGated", 0x6b, 603, "40004", 1, 0),
        ],
    );
    let vfs = overlay_vfs(&temp);
    let mut session = setup_session(&vfs, 90, 11);

    session.sim.world.skills.insert(SkillDef {
        id: 40001,
        skill_type: 20,
        style1: 3,
        route: 0,
        max_level: 10,
        max_expand_level: 15,
    });
    session.sim.world.skills.insert(SkillDef {
        id: 40002,
        skill_type: 20,
        style1: 2,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    });
    session.sim.world.skills.insert(SkillDef {
        id: 40003,
        skill_type: 3,
        style1: 14,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    });
    session.sim.world.skills.insert(SkillDef {
        id: 40004,
        skill_type: 20,
        style1: 2,
        route: 11,
        max_level: 10,
        max_expand_level: 10,
    });

    // 1. Style1=3 primary unlearned: must NOT self-bootstrap, whole sub-book ineligible.
    feed_s2c(&mut session, &make_book_sync(9101, 0x70, 601, 3, 0x09));
    assert_eq!(session.effective_skill_level(40001), None);
    assert_eq!(session.effective_skill_level(40002), None);

    // 2. Prerequisite base level 9 -> still blocked (< 10).
    feed_learned_skill(&mut session, 40001, 9);
    assert_eq!(session.effective_skill_level(40001), Some(9));
    assert_eq!(session.effective_skill_level(40002), None);

    // 3. Prerequisite base level 10 -> eligible; Style1=3 primary gets delta (+3 => 13), secondary gets 3.
    feed_learned_skill(&mut session, 40001, 10);
    assert_eq!(session.effective_skill_level(40001), Some(13));
    assert_eq!(session.effective_skill_level(40002), Some(3));

    // 4. Invalid delta level (10 + 6 = 16 > max_expand_level 15): primary delta rejected, secondary (6 <= 10) still applies.
    feed_s2c(&mut session, &make_book_sync(9101, 0x70, 601, 6, 0x09));
    assert_eq!(session.effective_skill_level(40001), Some(10));
    assert_eq!(session.effective_skill_level(40002), Some(6));

    // 5. Type=3, Style1=14 is NOT Style1 3/7: eligible even when unlearned.
    feed_s2c(
        &mut session,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 9101 }),
    );
    feed_s2c(&mut session, &make_book_sync(9102, 0x70, 602, 4, 0x09));
    assert_eq!(session.effective_skill_level(40003), Some(4));

    // 6. Zero mastery grants nothing.
    feed_s2c(&mut session, &make_book_sync(9102, 0x70, 602, 0, 0x09));
    assert_eq!(session.effective_skill_level(40003), None);

    // 7. Invalid replace level (mastery 11 > max_expand_level 10) grants nothing.
    feed_s2c(&mut session, &make_book_sync(9102, 0x70, 602, 11, 0x09));
    assert_eq!(session.effective_skill_level(40003), None);

    // 8. Mismatched route blocks grant; matching route allows grant.
    feed_s2c(&mut session, &make_book_sync(9103, 0x6b, 603, 5, 0x0b));
    assert_eq!(session.effective_skill_level(40004), Some(5));
    feed_s2c(
        &mut session,
        &player_sync_packet(LOCAL_PLAYER_ID, 90, 2, ACTIVE_MPS),
    );
    assert_eq!(session.effective_skill_level(40004), None);

    // 9. Unpopulated book sync (no book mastery / default zero details) grants nothing.
    feed_s2c(
        &mut session,
        &player_sync_packet(LOCAL_PLAYER_ID, 90, 11, ACTIVE_MPS),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 9103 }),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9104,
            0,
            0x6b,
            603,
            0,
            0,
            ItemGridCoord::new(ROOM_EQUIP, 0, 0x0b),
        ))),
    );
    assert_eq!(session.effective_skill_level(40004), None);
}

#[test]
fn book_grants_follow_equipment_and_sync() {
    let temp = TempDirGuard::new("jx2_book_sync_lifecycle");
    write_synthetic_book_table(
        &temp,
        &[
            // Primary 31101 (Style1=7 -> delta), Secondary 31102 (Style1=7 -> replace, NOT delta!).
            make_book_row("DeltaVsReplace", 0x6b, 701, "31101;31102", 1, 0),
            // Active book skill 30235 for replacement / clamping / unequip / reset checks.
            make_book_row("ActiveBook", 0x6b, 702, "30235", 1, 0),
        ],
    );
    let vfs = overlay_vfs(&temp);
    let mut session = setup_session(&vfs, 90, 11);

    session.sim.world.skills.insert(SkillDef {
        id: 31101,
        skill_type: 20,
        style1: 7,
        route: 0,
        max_level: 10,
        max_expand_level: 20,
    });
    session.sim.world.skills.insert(SkillDef {
        id: 31102,
        skill_type: 20,
        style1: 7,
        route: 0,
        max_level: 10,
        max_expand_level: 20,
    });

    // Server-authoritative learned levels and a skill modifier record on 31101.
    feed_learned_skill(&mut session, 1, 1);
    feed_learned_skill(&mut session, 31101, 6);
    feed_learned_skill(&mut session, 31102, 8);
    let modifier = S2cSkillModifierRecord {
        skill_id: 31101,
        field_0: 2,
        timing_adjust: -3,
        field_4: 1,
        field_6: 2,
        field_2: 4,
        completion_byte: 5,
        field_c: 6,
    };
    feed_s2c(&mut session, &ServerPacket::SkillModifierSync(modifier));
    assert!(session.select_left_skill(1, None));
    assert_eq!(session.left_skill, Some((1, 1)));

    // 1. Primary Style1=7 adds delta (6 + 4 = 10); Secondary Style1=7 replaces (4, NOT 8 + 4 = 12 and NOT max(8, 4) = 8).
    feed_s2c(&mut session, &make_book_sync(9201, 0x6b, 701, 4, 0x0b));
    assert_eq!(session.effective_skill_level(31101), Some(10));
    assert_eq!(session.effective_skill_level(31102), Some(4));

    // 2. Repeated sync must NOT accumulate duplicate delta grants.
    feed_s2c(&mut session, &make_book_sync(9201, 0x6b, 701, 4, 0x0b));
    assert_eq!(session.effective_skill_level(31101), Some(10));
    assert_eq!(session.effective_skill_level(31102), Some(4));

    // 3. S2C 0x43 IdentifyItemSync updates book_skill_level (magic_id[5]) in place.
    feed_s2c(
        &mut session,
        &ServerPacket::IdentifyItemSync(S2cIdentifyItemSync::new(
            9201,
            0,
            [0, 0, 0, 0, 0, 2],
            [0; 6],
        )),
    );
    assert_eq!(session.effective_skill_level(31101), Some(8));
    assert_eq!(session.effective_skill_level(31102), Some(2));

    // 4. Unequip via ItemMoved to bag restores server-synced learned levels & preserves modifier.
    feed_s2c(
        &mut session,
        &ServerPacket::ItemMoved(S2cItemMoved {
            item_id: 9201,
            coord: ItemGridCoord::new(ROOM_BAG, 0, 0),
        }),
    );
    assert_eq!(session.effective_skill_level(31101), Some(6));
    assert_eq!(session.effective_skill_level(31102), Some(8));
    assert_eq!(session.sim.world.local_skills.base_level(31101), Some(6));
    assert_eq!(session.sim.world.local_skills.base_level(31102), Some(8));
    assert_eq!(
        session.sim.world.local_skills.modifier(31101),
        Some(&modifier)
    );

    // 5. Equip active book (level 8), select right_skill at 8 & bind shortcut, then replace with lower level 3.
    feed_s2c(&mut session, &make_book_sync(9202, 0x6b, 702, 8, 0x0b));
    assert!(session.select_right_skill(30235, None));
    assert_eq!(session.selected_right_skill(), Some((30235, 8)));
    assert!(session.skill_shortcuts.bind_direct(0, 30235));
    assert_eq!(session.skill_shortcuts.get(0), Some(30235));

    // In-place sync with lower mastery 3 lowers effective level (no highest-level merge) and clamps right_skill.
    feed_s2c(&mut session, &make_book_sync(9202, 0x6b, 702, 3, 0x0b));
    assert_eq!(session.effective_skill_level(30235), Some(3));
    assert_eq!(session.selected_right_skill(), Some((30235, 3)));

    // Replacing with a different book item at an even lower mastery 2 also lowers effective level.
    feed_s2c(
        &mut session,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 9202 }),
    );
    feed_s2c(&mut session, &make_book_sync(9203, 0x6b, 702, 2, 0x0b));
    assert_eq!(session.effective_skill_level(30235), Some(2));
    assert!(session.select_right_skill(30235, None));
    assert!(session.skill_shortcuts.bind_direct(0, 30235));

    // 6. Removal clears stale right_skill and shortcut while preserving default left attack.
    feed_s2c(
        &mut session,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 9203 }),
    );
    assert_eq!(session.effective_skill_level(30235), None);
    assert_eq!(session.selected_right_skill(), None);
    assert_eq!(session.skill_shortcuts.get(0), None);
    assert_eq!(session.left_skill, Some((1, 1)));

    // 7. Session reset (local player switch) clears book grants and stale selections.
    feed_s2c(&mut session, &make_book_sync(9204, 0x6b, 702, 6, 0x0b));
    assert!(session.select_right_skill(30235, None));
    assert_eq!(session.effective_skill_level(30235), Some(6));
    feed_s2c(
        &mut session,
        &player_sync_packet(OTHER_PLAYER_ID, 90, 11, ACTIVE_MPS),
    );
    assert_eq!(session.effective_skill_level(30235), None);
    assert_eq!(session.selected_right_skill(), None);
}

#[test]
fn book_skill_cast_and_cooldown() {
    let vfs = real_vfs();
    let mut session = setup_session(&vfs, 90, 11);

    // Equip real Main Book (0, 0x6b, 30051) at mastery 6 granting active skill 30235 (no learned packet).
    feed_s2c(&mut session, &make_book_sync(9301, 0x6b, 30051, 6, 0x0b));
    assert!(session.sim.world.local_skills.base_level(30235).is_none());
    assert_eq!(session.effective_skill_level(30235), Some(6));

    // Spawn hostile NPC in range.
    let target_pos = (ACTIVE_MPS.0 + 48, ACTIVE_MPS.1);
    feed_s2c(
        &mut session,
        &npc_sync_packet(HOSTILE_NPC_ID, target_pos, 0, 2),
    );
    let _ = session.drain_outbound_packets();

    // Unarmed cast is still rejected by normal weapon gates.
    assert_eq!(
        session.request_cast(30235, CastTarget::Entity(HOSTILE_NPC_ID)),
        CastDecision::Rejected(CastRejection::UnarmedForbidden)
    );
    assert!(session.drain_outbound_packets().is_empty());

    // Equip a weapon in slot 2 with positive durability so normal weapon gates pass.
    let mut weapon = S2cItemSync::new(9300, 0, 0, 1, 1, 0, ItemGridCoord::new(ROOM_EQUIP, 0, 2));
    weapon.max_durability = 100;
    weapon.cur_durability = 100;
    feed_s2c(&mut session, &ServerPacket::ItemSync(Box::new(weapon)));
    let _ = session.drain_outbound_packets();

    // 1. Cast book-granted skill via request_cast -> Admitted + queued C2S 0x23 with ID 30235 & level 6.
    let decision = session.request_cast(30235, CastTarget::Entity(HOSTILE_NPC_ID));
    assert_eq!(
        decision,
        CastDecision::Admitted(AdmittedCast {
            skill_id: 30235,
            skill_level: 6,
            target: CastTarget::GroundMps {
                x: target_pos.0,
                y: target_pos.1,
            },
            distance_mps: 48,
        })
    );
    let outbound = session.drain_outbound_packets();
    assert_eq!(
        outbound.len(),
        1,
        "admitted book cast must queue one 0x23 packet"
    );
    let attack = match &outbound[0] {
        ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack().expect("attack command"),
        other => panic!("expected NpcCommandSync, got {other:?}"),
    };
    assert_eq!(attack.cmd_kind, NpcCommandKind::Attack);
    assert_eq!(attack.skill_id, 30235);
    assert_eq!(attack.skill_level, 6);
    assert_eq!(attack.target, WireAttackTarget::EntityId(HOSTILE_NPC_ID));

    // 2. Immediate recast while actor is back in Stand -> rejected OnCooldown, no second packet.
    let local_key = session.sim.world.local_player.expect("local player");
    session.sim.world.get_mut(local_key).unwrap().doing = NpcDoing::Stand;
    assert!(matches!(
        session.request_cast(30235, CastTarget::Entity(HOSTILE_NPC_ID)),
        CastDecision::Rejected(CastRejection::OnCooldown { remaining_ticks }) if remaining_ticks > 0
    ));
    assert!(
        session.drain_outbound_packets().is_empty(),
        "cooldown-rejected cast must not queue a second attack packet"
    );

    // Verify skill_cooldown_progress reads effective_skill_level (not learned-only) when a cooldown is active.
    let tick = session.sim.world.current_tick;
    session
        .sim
        .world
        .cooldowns
        .record_cooldown(30235, tick, 0, 20, 0, 0);
    assert!(
        session.skill_cooldown_progress(30235) < 1.0,
        "equipped book skill with active cooldown must report progress < 1.0"
    );

    // 3. Advance past cooldown and unequip book -> rejected SkillNotLearned, no further attack packet.
    session.sim.loop_rate += 10_000;
    session.sim.world.current_tick += 10_000;
    feed_s2c(
        &mut session,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 9301 }),
    );
    assert_eq!(session.effective_skill_level(30235), None);
    assert_eq!(session.skill_cooldown_progress(30235), 1.0);
    assert_eq!(
        session.request_cast(30235, CastTarget::Entity(HOSTILE_NPC_ID)),
        CastDecision::Rejected(CastRejection::SkillNotLearned)
    );
    assert!(
        session.drain_outbound_packets().is_empty(),
        "unequipped book skill cast must not queue an attack packet"
    );
}

#[test]
fn book_mouse_cast_uses_invoking_slot_level() {
    const SKILL_ID: u16 = 451;
    const BOOK_ID: u32 = 9301;

    let vfs = real_vfs();
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let left_click = CombatAction::MouseAction {
        logical: (640.0, 360.0),
    };
    let right_click = CombatAction::MouseForce1 {
        logical: (688.0, 360.0),
    };
    let entity_target = WireAttackTarget::EntityId(HOSTILE_NPC_ID);
    let setup = |left, right, target_dx| {
        let mut session = setup_session(&vfs, 50, 11);
        feed_s2c(&mut session, &make_book_sync(BOOK_ID, 0x6b, 52, 6, 0x0b));
        let mut gloves =
            S2cItemSync::new(9300, 0, 0, 1, 1, 0, ItemGridCoord::new(ROOM_EQUIP, 0, 2));
        gloves.cur_durability = 100;
        gloves.max_durability = 100;
        feed_s2c(&mut session, &ServerPacket::ItemSync(Box::new(gloves)));
        assert_eq!(session.sim.world.local_skills.base_level(SKILL_ID), None);
        assert_eq!(session.effective_skill_level(SKILL_ID), Some(6));
        assert!(session.select_left_skill(SKILL_ID, Some(left)));
        assert!(session.select_right_skill(SKILL_ID, Some(right)));
        feed_s2c(
            &mut session,
            &npc_sync_packet(
                HOSTILE_NPC_ID,
                (ACTIVE_MPS.0 + target_dx, ACTIVE_MPS.1),
                0,
                2,
            ),
        );
        feed_s2c(&mut session, &ServerPacket::SyncEnd);
        let _ = session.drain_sendable_outbound_packets();
        session
    };
    let attacks = |packets: Vec<ClientPacket>| {
        packets
            .into_iter()
            .filter_map(|packet| match packet {
                ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::Attack => {
                    let attack = cmd.decode_attack().expect("attack command");
                    Some((attack.skill_id, attack.skill_level, attack.target))
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    for (left, right) in [(2, 5), (5, 2)] {
        for (action, expected_level) in [(left_click, left), (right_click, right)] {
            let mut session = setup(left, right, 48);
            let outcome = session.handle_combat_action(action, &camera, Some(HOSTILE_NPC_ID), None);
            assert!(
                matches!(outcome, CombatInputOutcome::Cast(CastDecision::Admitted(_))),
                "{outcome:?}"
            );
            assert_eq!(
                attacks(session.drain_sendable_outbound_packets()),
                [(SKILL_ID, expected_level, entity_target)]
            );
        }
    }

    let mut ground = setup(5, 2, 48);
    let outcome = ground.handle_combat_action(right_click, &camera, None, None);
    assert!(
        matches!(outcome, CombatInputOutcome::Cast(CastDecision::Admitted(_))),
        "{outcome:?}"
    );
    assert!(matches!(
        attacks(ground.drain_sendable_outbound_packets()).as_slice(),
        [(SKILL_ID, 2, WireAttackTarget::GroundMps { .. })]
    ));

    let start_chase = |session: &mut GameSession| {
        assert_eq!(
            session.handle_combat_action(left_click, &camera, Some(HOSTILE_NPC_ID), None),
            CombatInputOutcome::Moved(true),
        );
        let packets = session.drain_sendable_outbound_packets();
        assert!(packets.iter().any(|packet| matches!(packet, ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::MoveTo)));
        assert!(attacks(packets).is_empty());
    };
    let advance_chase = |session: &mut GameSession| {
        let mut now = Instant::now();
        for _ in 0..180 {
            now += TICK_DURATION;
            let _ = session.update_simulated(TICK_DURATION, now, &camera);
            let emitted = attacks(session.drain_sendable_outbound_packets());
            if !emitted.is_empty() {
                return emitted;
            }
        }
        Vec::new()
    };

    let mut chase = setup(2, 5, 700);
    start_chase(&mut chase);
    let emitted = advance_chase(&mut chase);
    let player = chase
        .sim
        .world
        .get(chase.sim.world.local_player.unwrap())
        .unwrap();
    assert_eq!(
        emitted,
        [(SKILL_ID, 2, entity_target)],
        "chase ended at {:?} ({:?}, walk {}, run {}, tick {}), check: {:?}",
        player.mps_pos(),
        player.doing,
        player.walk_speed,
        player.run_speed,
        chase.sim.loop_rate,
        chase.check_cast(SKILL_ID, CastTarget::Entity(HOSTILE_NPC_ID))
    );
    assert_eq!(chase.selected_right_skill(), Some((SKILL_ID, 5)));

    let mut reduced = setup(5, 2, 700);
    start_chase(&mut reduced);
    feed_s2c(&mut reduced, &make_book_sync(BOOK_ID, 0x6b, 52, 3, 0x0b));
    assert_eq!(reduced.effective_skill_level(SKILL_ID), Some(3));
    assert_eq!(advance_chase(&mut reduced), [(SKILL_ID, 3, entity_target)]);

    let mut removed = setup(5, 2, 700);
    start_chase(&mut removed);
    feed_s2c(
        &mut removed,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: BOOK_ID }),
    );
    assert_eq!(removed.effective_skill_level(SKILL_ID), None);
    assert!(advance_chase(&mut removed).is_empty());
}

#[test]
fn eligibility_drop_packets_reconcile_book_skill_selections() {
    // Real book (0, 0x6b, 30051) requires level 90 and route 11, granting active skill 30235.
    let vfs = real_vfs();
    let mut session = setup_session(&vfs, 85, 11);
    feed_s2c(&mut session, &make_book_sync(9401, 0x6b, 30051, 7, 0x0b));
    // Establish reborn = 0 so level 85 < 90 is ineligible.
    feed_s2c(
        &mut session,
        &ServerPacket::PlayerRebornSync(Box::new(S2cPlayerRebornSync::new(0, 0))),
    );
    assert_eq!(session.effective_skill_level(30235), None);

    // 1. NpcTagValueSync (tag 0x4f equip_level_reduction): 5 grants eligibility, 0 drops it.
    feed_s2c(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x4f, 5)],
        }),
    );
    assert_eq!(session.effective_skill_level(30235), Some(7));
    assert!(session.select_right_skill(30235, Some(7)));
    assert!(session.skill_shortcuts.bind_direct(0, 30235));
    assert_eq!(session.selected_right_skill(), Some((30235, 7)));
    assert_eq!(session.skill_shortcuts.get(0), Some(30235));

    feed_s2c(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x4f, 0)],
        }),
    );
    assert_eq!(session.effective_skill_level(30235), None);
    assert_eq!(session.selected_right_skill(), None);
    assert_eq!(session.skill_shortcuts.get(0), None);

    // 2. PlayerRebornSync: reborn_hi 1 -> effective level 685 >= 90; reborn_hi 0 drops it.
    feed_s2c(
        &mut session,
        &ServerPacket::PlayerRebornSync(Box::new(S2cPlayerRebornSync::new(1, 0))),
    );
    assert_eq!(session.effective_skill_level(30235), Some(7));
    assert!(session.select_right_skill(30235, Some(7)));
    assert!(session.skill_shortcuts.bind_direct(0, 30235));

    feed_s2c(
        &mut session,
        &ServerPacket::PlayerRebornSync(Box::new(S2cPlayerRebornSync::new(0, 0))),
    );
    assert_eq!(session.effective_skill_level(30235), None);
    assert_eq!(session.selected_right_skill(), None);
    assert_eq!(session.skill_shortcuts.get(0), None);

    // 3. SyncTaskValue (task_id 0x602): reborn 1 -> effective level 185 >= 90; 0 drops it.
    feed_s2c(
        &mut session,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 0x602,
            value: 1,
        }),
    );
    assert_eq!(session.effective_skill_level(30235), Some(7));
    assert!(session.select_right_skill(30235, Some(7)));
    assert!(session.skill_shortcuts.bind_direct(0, 30235));

    feed_s2c(
        &mut session,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 0x602,
            value: 0,
        }),
    );
    assert_eq!(session.effective_skill_level(30235), None);
    assert_eq!(session.selected_right_skill(), None);
    assert_eq!(session.skill_shortcuts.get(0), None);

    // 4. NpcNormalSync for local player (camp/route mismatch): non-local NPC is ignored, local drops it.
    feed_s2c(
        &mut session,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 0x602,
            value: 1,
        }),
    );
    assert_eq!(session.effective_skill_level(30235), Some(7));
    assert!(session.select_right_skill(30235, Some(7)));
    assert!(session.skill_shortcuts.bind_direct(0, 30235));

    feed_s2c(
        &mut session,
        &npc_sync_packet(OTHER_PLAYER_ID, ACTIVE_MPS, 0, 2),
    );
    assert_eq!(session.selected_right_skill(), Some((30235, 7)));
    assert_eq!(session.skill_shortcuts.get(0), Some(30235));

    feed_s2c(
        &mut session,
        &npc_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS, 0, 2),
    );
    assert_eq!(session.effective_skill_level(30235), None);
    assert_eq!(session.selected_right_skill(), None);
    assert_eq!(session.skill_shortcuts.get(0), None);
}
