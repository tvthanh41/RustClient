use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use jx2_data::load_tab_bytes_from_vfs;
use jx2_protocol::npc::S2cSyncWorld;
use jx2_protocol::{
    C2sObjStateRequest, ProtocolDispatcher, S2cObjAddSync, S2cObjRemove, S2cObjSyncData,
    S2cObjSyncPayload, S2cObjSyncState, ServerPacket,
};
use jx2_vfs::{hash_bytes, hash_file_name, FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    NpcTemplateTable, ObjDataKindTable, ObjVisualMetrics, RegionCoord, WorldState,
    WorldSyncHandler, OBJ_DATA_TABLE_PATH,
};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_ground_obj_{prefix}_{}_{}",
            std::process::id(),
            seq
        ));
        if root.exists() {
            let _ = fs::remove_dir_all(&root);
        }
        fs::create_dir_all(&root).expect("create temp VFS root");
        Self { root }
    }

    fn write_file(&self, rel: &str, bytes: &[u8]) {
        let path = self.root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(&path, bytes).expect("write temp VFS file");
    }
}

impl Drop for TempVfsDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn deliver(
    world: &mut WorldState,
    handler: &mut WorldSyncHandler,
    packet: ServerPacket,
    tick: u64,
) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher.encode_s2c(&packet).expect("encode S2C packet");
    let decoded = dispatcher.decode_s2c(&bytes).expect("decode S2C packet");
    handler.handle_packet(world, &decoded, tick);
}

fn make_payload(
    obj_id: u32,
    data_id: i32,
    map_x: i32,
    map_y: i32,
    dir: u8,
    state: u8,
    name: &[u8],
) -> S2cObjSyncPayload {
    S2cObjSyncPayload {
        dir,
        obj_id,
        data_id,
        map_x,
        map_y,
        param1: 11,
        param0: 22,
        state,
        color_or_flag: 3,
        sound_flag: true,
        have_name: !name.is_empty(),
        raw_name: name.to_vec(),
    }
}

#[test]
fn obj_data_kind_table_parses_col0_hashes_and_maps_kinds() {
    let mut raw = Vec::new();
    raw.extend_from_slice(b"Name\tKind\r\n");
    raw.extend_from_slice(b"\tItem\r\n");
    raw.extend_from_slice(b"Sword\tItem\r\n");
    raw.extend_from_slice(b"Gold\tMoney\r\n");
    raw.extend_from_slice(b"Statue\tMapObj\r\n");
    raw.extend_from_slice(b"Chest\tBox\r\n");
    raw.extend_from_slice(b"Torch\tLight\r\n");
    raw.extend_from_slice(b"Gate\tDoor\r\n");
    raw.extend_from_slice(b"Spike\tTrap\r\n");
    raw.extend_from_slice(b"Barrel\tProp\r\n");
    raw.extend_from_slice(b"Cycle\tLoop\r\n");
    raw.extend_from_slice(b"Dice\tRand\r\n");
    raw.extend_from_slice(b"\xbd\xa3\xc6\xf7\t\xcf\x62\x73\x74\r\n");
    raw.extend_from_slice(b"Other\tUnknownKind\r\n");
    // Duplicate key must keep the first entry (legacy std::map::insert at 0x005f48b0).
    raw.extend_from_slice(b"Sword\tBox\r\n");

    let table = ObjDataKindTable::parse(&raw);

    assert_eq!(table.kind_for(hash_bytes(b"Sword") as i32), 2);
    assert_eq!(table.kind_for(hash_bytes(b"Gold") as i32), 3);
    assert_eq!(table.kind_for(hash_bytes(b"Statue") as i32), 0);
    assert_eq!(table.kind_for(hash_bytes(b"Chest") as i32), 1);
    assert_eq!(table.kind_for(hash_bytes(b"Torch") as i32), 6);
    assert_eq!(table.kind_for(hash_bytes(b"Gate") as i32), 7);
    assert_eq!(table.kind_for(hash_bytes(b"Spike") as i32), 8);
    assert_eq!(table.kind_for(hash_bytes(b"Barrel") as i32), 9);
    assert_eq!(table.kind_for(hash_bytes(b"Cycle") as i32), 4);
    assert_eq!(table.kind_for(hash_bytes(b"Dice") as i32), 5);
    assert_eq!(table.kind_for(hash_bytes(b"\xbd\xa3\xc6\xf7") as i32), 10);
    assert_eq!(table.kind_for(hash_bytes(b"Other") as i32), 0);
    assert_eq!(table.kind_for(hash_bytes(b"") as i32), 0);
    assert_eq!(table.kind_for(0x1234_5678), 0);
}

#[test]
fn obj_data_kind_table_loads_from_vfs_and_world_state_from_vfs() {
    let dir_missing = TempVfsDir::new("missing");
    let vfs_missing = VirtualFileSystem::new(&dir_missing.root, FindFileMode::DiskFirst);
    let empty_table = ObjDataKindTable::load_from_vfs(&vfs_missing);
    assert_eq!(empty_table.kind_for(hash_bytes(b"Sword") as i32), 0);

    let dir = TempVfsDir::new("present");
    dir.write_file(
        "settings/npcs.txt",
        concat!(
            "Name\tKind\tSeriesDef\tSeriesAtk\tLife\tWalkSpeed\tC6\tC7\tC8\tC9\tNpcResType\tReplaceRes\n",
            "STR_G_MAN_STD\t5\t0\t0\t100\t6\t0\t0\t0\t0\tPlayer\t\n",
        )
        .as_bytes(),
    );
    dir.write_file(
        "settings/player/player_setting.ini",
        b"[Main]\nWalk=6\nRun=12\n",
    );
    dir.write_file("settings/skill/skills.txt", b"ID\tType\n");
    dir.write_file(
        "settings/object.txt",
        b"Name\tKind\nJadeSword\tItem\nSilverCoin\tMoney\n",
    );

    let vfs = VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst);
    let mut world = WorldState::from_vfs(&vfs).expect("WorldState::from_vfs must load");
    let mut sync = WorldSyncHandler::new();

    let sword_id = hash_bytes(b"JadeSword") as i32;
    let coin_id = hash_bytes(b"SilverCoin") as i32;
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(make_payload(
            101,
            sword_id,
            1000,
            2000,
            4,
            1,
            b"Jade Sword",
        )))),
        1,
    );
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(make_payload(
            102,
            coin_id,
            1050,
            2050,
            0,
            0,
            b"500 Silver",
        )))),
        2,
    );

    let sword = world.ground_objects.get(101).expect("sword must exist");
    assert_eq!(sword.kind, 2);
    assert!(sword.is_pickable());
    let coin = world.ground_objects.get(102).expect("coin must exist");
    assert_eq!(coin.kind, 3);
    assert!(coin.is_pickable());

    // Synthetic fixtures using legacy fallback path \settings\obj\objdata.txt still load.
    let dir_fallback = TempVfsDir::new("fallback");
    dir_fallback.write_file(
        "settings/obj/objdata.txt",
        b"Name\tKind\nLegacyDrop\tItem\n",
    );
    let vfs_fallback = VirtualFileSystem::new(&dir_fallback.root, FindFileMode::DiskFirst);
    let fallback_table = ObjDataKindTable::load_from_vfs(&vfs_fallback);
    assert_eq!(fallback_table.kind_for(hash_bytes(b"LegacyDrop") as i32), 2);
}

#[test]
fn ground_object_sync_0x2c_0x2d_0x2e_0x2f_and_0x22_clear() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(1, RegionCoord::new(0, 0).region_id(), 0);
    let item_data_id = hash_bytes(b"DropItem") as i32;
    let box_data_id = hash_bytes(b"TreasureBox") as i32;
    world.ground_objects.register_data_kind(item_data_id, 2);
    world.ground_objects.register_data_kind(box_data_id, 1);

    let mut sync = WorldSyncHandler::new();

    // 0x2c adds new object and resolves kind from table.
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(make_payload(
            10,
            item_data_id,
            3200,
            4800,
            7,
            1,
            b"Iron Sword",
        )))),
        1,
    );
    let obj10 = world.ground_objects.get(10).expect("obj 10 added");
    assert_eq!(obj10.kind, 2);
    assert_eq!(obj10.mps_x, 3200);
    assert_eq!(obj10.dir, 7);
    assert_eq!(obj10.name, "Iron Sword");

    // Duplicate 0x2c for same obj_id must be ignored.
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(make_payload(
            10,
            box_data_id,
            9999,
            9999,
            2,
            9,
            b"OverwriteAttempt",
        )))),
        2,
    );
    let obj10 = world.ground_objects.get(10).expect("obj 10 still exists");
    assert_eq!(obj10.data_id, item_data_id);
    assert_eq!(obj10.mps_x, 3200);
    assert_eq!(obj10.state, 1);
    assert_eq!(obj10.name, "Iron Sword");

    // 0x2d updates existing object's state.
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjSyncState(S2cObjSyncState {
            state: 5,
            obj_id: 10,
        }),
        3,
    );
    assert_eq!(world.ground_objects.get(10).unwrap().state, 5);

    // 0x2d for unknown obj_id inserts provisional kind=0 stub.
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjSyncState(S2cObjSyncState {
            state: 3,
            obj_id: 20,
        }),
        4,
    );
    let stub20 = world.ground_objects.get(20).expect("stub 20 created");
    assert_eq!(stub20.kind, 0);
    assert_eq!(stub20.state, 3);
    assert!(!stub20.is_pickable());

    // 0x2e refreshes existing object (including provisional stub) and preserves dir.
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjSyncData(Box::new(S2cObjSyncData(make_payload(
            10,
            box_data_id,
            3300,
            4900,
            99,
            6,
            b"Refreshed Box",
        )))),
        5,
    );
    let obj10 = world.ground_objects.get(10).unwrap();
    assert_eq!(obj10.kind, 1);
    assert_eq!(obj10.mps_x, 3300);
    assert_eq!(obj10.state, 6);
    assert_eq!(obj10.dir, 7);
    assert_eq!(obj10.name, "Refreshed Box");

    // 0x2e also upgrades provisional stub20 (created by 0x2d) and preserves its dir == 0.
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjSyncData(Box::new(S2cObjSyncData(make_payload(
            20,
            item_data_id,
            3400,
            5000,
            55,
            2,
            b"Upgraded Stub",
        )))),
        6,
    );
    let stub20 = world.ground_objects.get(20).expect("stub 20 refreshed");
    assert_eq!(stub20.data_id, item_data_id);
    assert_eq!(stub20.kind, 2);
    assert!(stub20.is_pickable());
    assert_eq!(stub20.mps_x, 3400);
    assert_eq!(stub20.mps_y, 5000);
    assert_eq!(stub20.state, 2);
    assert_eq!(stub20.dir, 0);
    assert_eq!(stub20.name, "Upgraded Stub");

    // 0x2e for absent obj_id is ignored.
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjSyncData(Box::new(S2cObjSyncData(make_payload(
            999,
            item_data_id,
            100,
            100,
            0,
            0,
            b"Ghost",
        )))),
        7,
    );
    assert!(world.ground_objects.get(999).is_none());

    // 0x2f removes object.
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjRemove(S2cObjRemove { obj_id: 10, pad: 1 }),
        8,
    );
    assert!(world.ground_objects.get(10).is_none());
    assert_eq!(world.ground_objects.len(), 1);

    // 0x22 SyncWorld clears all remaining ground objects while preserving ObjDataKindTable.
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 2,
            region_id: RegionCoord::new(1, 1).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
        9,
    );
    assert!(world.ground_objects.is_empty());

    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(make_payload(
            30,
            item_data_id,
            1200,
            1400,
            1,
            0,
            b"PostSyncWorldItem",
        )))),
        10,
    );
    let obj30 = world
        .ground_objects
        .get(30)
        .expect("obj 30 added after SyncWorld");
    assert_eq!(obj30.kind, 2);
    assert!(obj30.is_pickable());
}

#[test]
fn find_nearest_pickable_skips_non_pickable_and_enforces_strict_max_manhattan() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.ground_objects.register_data_kind(1, 0); // MapObj
    world.ground_objects.register_data_kind(2, 1); // Box
    world.ground_objects.register_data_kind(3, 9); // Prop
    world.ground_objects.register_data_kind(4, 2); // Item
    world.ground_objects.register_data_kind(5, 3); // Money

    let origin = (1000, 1000);

    // Closer non-pickable objects must be skipped.
    world
        .ground_objects
        .apply_add(&make_payload(1, 1, 1001, 1000, 0, 0, b"MapObj"));
    world
        .ground_objects
        .apply_add(&make_payload(2, 2, 1002, 1000, 0, 0, b"Box"));
    world
        .ground_objects
        .apply_add(&make_payload(3, 3, 1000, 1003, 0, 0, b"Prop"));

    assert!(world
        .ground_objects
        .find_nearest_pickable(origin, 500)
        .is_none());

    // Item at exact boundary distance == 100 must be excluded when max_manhattan == 100.
    world
        .ground_objects
        .apply_add(&make_payload(4, 4, 1060, 1040, 0, 0, b"BoundaryItem"));
    assert!(world
        .ground_objects
        .find_nearest_pickable(origin, 100)
        .is_none());

    // Money at distance 80 and Item at distance 50: Item wins.
    world
        .ground_objects
        .apply_add(&make_payload(5, 5, 1050, 1030, 0, 0, b"Coins"));
    world
        .ground_objects
        .apply_add(&make_payload(6, 4, 1020, 1030, 0, 0, b"NearItem"));

    let nearest = world
        .ground_objects
        .find_nearest_pickable(origin, 100)
        .expect("should pick nearest pickable within max_manhattan");
    assert_eq!(nearest.obj_id, 6);
    assert_eq!(nearest.kind, 2);

    // Remove NearItem -> Money (distance 80) becomes nearest.
    assert!(world.ground_objects.remove(6));
    let next_nearest = world
        .ground_objects
        .find_nearest_pickable(origin, 100)
        .expect("money should now be nearest");
    assert_eq!(next_nearest.obj_id, 5);
    assert_eq!(next_nearest.kind, 3);
}

fn resolve_real_client_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("JX2_CLIENT_DIR") {
        let p = PathBuf::from(dir);
        if p.exists() {
            return Some(p);
        }
    }
    let default_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Client-2021-Offline-Original");
    if default_path.exists() {
        return Some(default_path);
    }
    let fallback = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
    fallback.exists().then_some(fallback)
}

#[test]
fn real_settings_c_pak_loads_object_txt_item_and_rand_sound_kinds() {
    assert_eq!(OBJ_DATA_TABLE_PATH, r"\settings\object.txt");
    assert_eq!(hash_file_name(OBJ_DATA_TABLE_PATH), 0xae71_ff87);
    assert_eq!(hash_file_name(r"\settings\obj\objdata.txt"), 0x4034_4f1a);

    let Some(client_dir) = resolve_real_client_dir() else {
        return;
    };
    let settings_c_pak = client_dir.join("data").join("settings_c.pak");
    if !settings_c_pak.exists() {
        return;
    }

    let mut vfs = VirtualFileSystem::new(&client_dir, FindFileMode::PakFirst);
    let archive = PakArchive::open(&settings_c_pak).expect("open settings_c.pak");
    vfs.add_package(archive);

    assert!(
        vfs.read_file(r"\settings\obj\objdata.txt").is_err(),
        r"\settings\obj\objdata.txt must be absent from settings_c.pak"
    );

    let raw = load_tab_bytes_from_vfs(&vfs, OBJ_DATA_TABLE_PATH)
        .expect(r"\settings\object.txt must exist in settings_c.pak");
    let table = ObjDataKindTable::load_from_vfs(&vfs);

    let mut item_ids = Vec::new();
    let mut rand_sound_ids = Vec::new();
    for line in raw.split(|&b| b == b'\n').skip(1) {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let mut cols = line.split(|&b| b == b'\t');
        let Some(col0) = cols.next() else {
            continue;
        };
        let col0 = col0.trim_ascii();
        if col0.is_empty() {
            continue;
        }
        let col1 = cols.next().unwrap_or(b"").trim_ascii();
        let data_id = hash_bytes(col0) as i32;
        if col1 == b"Item" {
            item_ids.push(data_id);
        } else if col1 == b"RandSound" {
            rand_sound_ids.push(data_id);
        }
    }

    assert!(
        !item_ids.is_empty(),
        r"\settings\object.txt in settings_c.pak must contain Item rows"
    );
    assert!(
        !rand_sound_ids.is_empty(),
        r"\settings\object.txt in settings_c.pak must contain RandSound rows"
    );

    let resolved_items = item_ids
        .iter()
        .filter(|&&id| table.kind_for(id) == 2)
        .count();
    let resolved_rand_sounds = rand_sound_ids
        .iter()
        .filter(|&&id| table.kind_for(id) == 5)
        .count();
    assert!(
        resolved_items > 0,
        "at least one Item row must resolve to kind == 2"
    );
    assert!(
        resolved_rand_sounds > 0,
        "at least one RandSound row must resolve to kind == 5"
    );

    let sample_item_id = item_ids
        .iter()
        .copied()
        .find(|&id| table.kind_for(id) == 2)
        .expect("sample Item data_id");
    let sample_rand_sound_id = rand_sound_ids
        .iter()
        .copied()
        .find(|&id| table.kind_for(id) == 5)
        .expect("sample RandSound data_id");

    // Verify full WorldSyncHandler path marks a real Item row as pickable and RandSound as non-pickable.
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.ground_objects.set_kind_table(table);
    let mut sync = WorldSyncHandler::new();
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(make_payload(
            777,
            sample_item_id,
            1000,
            1000,
            0,
            0,
            b"RealItem",
        )))),
        1,
    );
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(make_payload(
            778,
            sample_rand_sound_id,
            1010,
            1000,
            0,
            0,
            b"RealRandSound",
        )))),
        2,
    );
    let obj = world.ground_objects.get(777).expect("real Item added");
    assert_eq!(obj.kind, 2);
    assert!(obj.is_pickable());
    let sound_obj = world.ground_objects.get(778).expect("real RandSound added");
    assert_eq!(sound_obj.kind, 5);
    assert!(!sound_obj.is_pickable());
    assert!(!sound_obj.is_selectable());
}

#[test]
fn ground_object_is_selectable_matches_search_obj_at_kinds() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = WorldSyncHandler::new();

    for kind in 0u8..=10 {
        let data_id = 500 + i32::from(kind);
        let obj_id = 900 + u32::from(kind);
        world.ground_objects.register_data_kind(data_id, kind);
        deliver(
            &mut world,
            &mut sync,
            ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(make_payload(
                obj_id,
                data_id,
                1000 + i32::from(kind) * 10,
                1000,
                0,
                0,
                b"KindProbe",
            )))),
            u64::from(kind) + 1,
        );
        let obj = world
            .ground_objects
            .get(obj_id)
            .expect("probe object must exist");
        let expected_selectable = matches!(kind, 1 | 2 | 3 | 7 | 9);
        assert_eq!(
            obj.is_selectable(),
            expected_selectable,
            "kind {kind} selectable mismatch"
        );
        assert_eq!(
            obj.is_pickable(),
            matches!(kind, 2 | 3),
            "kind {kind} pickable mismatch"
        );
    }

    // Provisional S2C 0x2d stub (kind = 0) is also non-selectable.
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjSyncState(S2cObjSyncState {
            state: 1,
            obj_id: 999,
        }),
        20,
    );
    let stub = world.ground_objects.get(999).expect("stub must exist");
    assert_eq!(stub.kind, 0);
    assert!(!stub.is_selectable());
}

#[test]
fn ground_object_consumes_sound_flag_have_name_and_color_palette() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(0, RegionCoord::new(0, 0).region_id(), 0);
    let mut sync = WorldSyncHandler::default();
    world.ground_objects.register_data_kind(101, 2); // Item
    world.ground_objects.register_data_kind(102, 1); // Box

    let mut p_item = make_payload(501, 101, 1000, 1000, 1, 1, b"DropSword");
    p_item.color_or_flag = 2;
    p_item.sound_flag = true;
    p_item.have_name = true;
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(p_item))),
        1,
    );

    let mut p_hidden = make_payload(502, 102, 1020, 1000, 1, 3, b"SilentBox");
    p_hidden.sound_flag = true;
    p_hidden.have_name = false;
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(p_hidden))),
        2,
    );

    let item = world.ground_objects.get(501).unwrap();
    assert_eq!(item.display_name(), Some("DropSword"));
    assert_eq!(
        item.name_color_argb(),
        Some(jx2_world::OBJ_NAME_COLOR_PALETTE[2])
    );
    assert!(item.should_play_drop_sound());

    let hidden_box = world.ground_objects.get(502).unwrap();
    assert_eq!(hidden_box.display_name(), None);
    assert_eq!(hidden_box.name_color_argb(), None);
    assert!(!hidden_box.should_play_drop_sound());

    // Drop sound drains once per spawn/refresh transition (m_nSoundFlag 1 -> 2).
    assert_eq!(world.ground_objects.take_pending_drop_sounds(), vec![501]);
    assert!(!world
        .ground_objects
        .get(501)
        .unwrap()
        .should_play_drop_sound());
    assert!(world.ground_objects.take_pending_drop_sounds().is_empty());
}

#[test]
fn obj_data_table_parses_all_11_columns_scale_default_100_and_skips_script() {
    let raw = concat!(
        "Name\tKind\tObstacle\tLifeTime\tLayer\tHeight\tScale\tMesh\tMtl\tImage/SFX\tSound\tScript\r\n",
        "ChestA\tBox\t1\t90\t2\t15\t\tchest.mesh\tchest.mtl\tchest.3e\tchest.wav\t\\script\\ignored.lua\r\n",
        "PropB\tProp\t0\t120\t3\t25\t125\tprop.mesh\tprop.mtl\tprop.3e\tprop.wav\t\\script\\ignored2.lua\r\n",
        "ChestA\tDoor\t9\t999\t9\t99\t200\tother.mesh\tother.mtl\tother.3e\tother.wav\t\\script\\dup.lua\r\n",
    );

    let table = ObjDataKindTable::parse(raw.as_bytes());
    let chest_id = hash_bytes(b"ChestA") as i32;
    let prop_id = hash_bytes(b"PropB") as i32;

    let chest = table.entry_for(chest_id).expect("ChestA entry");
    assert_eq!(chest.data_id, chest_id);
    assert_eq!(chest.name, "ChestA");
    assert_eq!(chest.kind, 1);
    assert_eq!(chest.obstacle, 1);
    assert_eq!(chest.lifetime, 90);
    assert_eq!(chest.layer, 2);
    assert_eq!(chest.height, 15);
    assert_eq!(chest.scale, 100);
    assert_eq!(chest.mesh, "chest.mesh");
    assert_eq!(chest.mtl, "chest.mtl");
    assert_eq!(chest.image_or_sfx, "chest.3e");
    assert_eq!(chest.sound, "chest.wav");

    let prop = table.entry_for(prop_id).expect("PropB entry");
    assert_eq!(prop.data_id, prop_id);
    assert_eq!(prop.name, "PropB");
    assert_eq!(prop.kind, 9);
    assert_eq!(prop.obstacle, 0);
    assert_eq!(prop.lifetime, 120);
    assert_eq!(prop.layer, 3);
    assert_eq!(prop.height, 25);
    assert_eq!(prop.scale, 125);
    assert_eq!(prop.mesh, "prop.mesh");
    assert_eq!(prop.mtl, "prop.mtl");
    assert_eq!(prop.image_or_sfx, "prop.3e");
    assert_eq!(prop.sound, "prop.wav");
}

#[test]
fn real_pak_object_txt_parses_11_columns_with_non_zero_scale_defaults() {
    let Some(client_dir) = resolve_real_client_dir() else {
        return;
    };
    let settings_c_pak = client_dir.join("data").join("settings_c.pak");
    if !settings_c_pak.exists() {
        return;
    }

    let mut vfs = VirtualFileSystem::new(&client_dir, FindFileMode::PakFirst);
    let archive = PakArchive::open(&settings_c_pak).expect("open settings_c.pak");
    vfs.add_package(archive);

    let raw = load_tab_bytes_from_vfs(&vfs, OBJ_DATA_TABLE_PATH)
        .expect(r"\settings\object.txt must exist in settings_c.pak");
    let table = ObjDataKindTable::load_from_vfs(&vfs);

    let mut checked = 0usize;
    for line in raw.split(|&b| b == b'\n').skip(1) {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let col0 = line
            .split(|&b| b == b'\t')
            .next()
            .unwrap_or(b"")
            .trim_ascii();
        if col0.is_empty() {
            continue;
        }
        let data_id = hash_bytes(col0) as i32;
        let entry = table
            .entry_for(data_id)
            .expect("every non-empty row must exist in ObjDataKindTable");
        assert!(!entry.name.is_empty(), "entry name must be non-empty");
        assert!(entry.scale > 0, "entry {} must have scale > 0", entry.name);
        checked += 1;
    }
    assert!(checked > 0, "expected non-empty rows in object.txt");
}

#[test]
fn ground_object_formatted_label_and_normalized_dir_match_legacy() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.ground_objects.register_data_kind(1, 3); // Money
    world.ground_objects.register_data_kind(2, 2); // Item

    let mut money_with_amount = make_payload(10, 1, 1000, 1000, 63, 0, b"Luong");
    money_with_amount.param0 = 500;
    world.ground_objects.apply_add(&money_with_amount);

    let mut money_zero = make_payload(11, 1, 1010, 1000, 64, 0, b"Luong");
    money_zero.param0 = 0;
    world.ground_objects.apply_add(&money_zero);

    let mut item_with_param = make_payload(12, 2, 1020, 1000, 65, 0, b"DropSword");
    item_with_param.param0 = 500;
    world.ground_objects.apply_add(&item_with_param);

    let obj10 = world.ground_objects.get(10).unwrap();
    assert_eq!(obj10.formatted_label(), "500Luong");
    assert_eq!(obj10.normalized_dir(), 63);

    let obj11 = world.ground_objects.get(11).unwrap();
    assert_eq!(obj11.formatted_label(), "Luong");
    assert_eq!(obj11.normalized_dir(), 0);

    let obj12 = world.ground_objects.get(12).unwrap();
    assert_eq!(obj12.formatted_label(), "DropSword");
    assert_eq!(obj12.normalized_dir(), 0);
}

#[test]
fn ground_object_apply_state_transitions_and_unknown_return_flag() {
    let raw = concat!(
        "Name\tKind\tObstacle\tLifeTime\tLayer\tHeight\tScale\tMesh\tMtl\tImage/SFX\tSound\tScript\r\n",
        "BoxA\tBox\t1\t45\t2\t10\t110\t\t\t\t\t\r\n",
        "DoorA\tDoor\t1\t60\t3\t20\t\t\t\t\t\t\r\n",
        "PropA\tProp\t0\t30\t4\t5\t95\t\t\t\t\t\r\n",
    );
    let table = ObjDataKindTable::parse(raw.as_bytes());
    let box_id = hash_bytes(b"BoxA") as i32;
    let door_id = hash_bytes(b"DoorA") as i32;
    let prop_id = hash_bytes(b"PropA") as i32;

    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.ground_objects.set_kind_table(table);

    world
        .ground_objects
        .apply_add(&make_payload(1, box_id, 1000, 1000, 0, 0, b"BoxA"));
    world
        .ground_objects
        .apply_add(&make_payload(2, door_id, 1010, 1000, 0, 0, b"DoorA"));
    world
        .ground_objects
        .apply_add(&make_payload(3, prop_id, 1020, 1000, 0, 0, b"PropA"));

    let box_obj = world.ground_objects.get(1).unwrap();
    assert_eq!(
        world.ground_objects.visual_metrics_for(box_obj),
        ObjVisualMetrics {
            obstacle: 1,
            layer: 2,
            height: 10,
            scale: 110,
        }
    );

    // Box: state 1 loads lifetime, state 0 clears lifetime_remaining.
    assert!(world.ground_objects.apply_state(&S2cObjSyncState {
        state: 1,
        obj_id: 1
    }));
    assert_eq!(world.ground_objects.get(1).unwrap().state, 1);
    assert_eq!(world.ground_objects.get(1).unwrap().lifetime_remaining, 45);
    assert!(world.ground_objects.apply_state(&S2cObjSyncState {
        state: 0,
        obj_id: 1
    }));
    assert_eq!(world.ground_objects.get(1).unwrap().state, 0);
    assert_eq!(world.ground_objects.get(1).unwrap().lifetime_remaining, 0);

    // Door: state 1/0 updates state only, leaving lifetime_remaining == 0.
    assert!(world.ground_objects.apply_state(&S2cObjSyncState {
        state: 1,
        obj_id: 2
    }));
    assert_eq!(world.ground_objects.get(2).unwrap().state, 1);
    assert_eq!(world.ground_objects.get(2).unwrap().lifetime_remaining, 0);
    assert!(world.ground_objects.apply_state(&S2cObjSyncState {
        state: 0,
        obj_id: 2
    }));
    assert_eq!(world.ground_objects.get(2).unwrap().state, 0);
    assert_eq!(world.ground_objects.get(2).unwrap().lifetime_remaining, 0);

    // Prop: state 1 loads lifetime, state 0 preserves it.
    assert!(world.ground_objects.apply_state(&S2cObjSyncState {
        state: 1,
        obj_id: 3
    }));
    assert_eq!(world.ground_objects.get(3).unwrap().state, 1);
    assert_eq!(world.ground_objects.get(3).unwrap().lifetime_remaining, 30);
    assert!(world.ground_objects.apply_state(&S2cObjSyncState {
        state: 0,
        obj_id: 3
    }));
    assert_eq!(world.ground_objects.get(3).unwrap().state, 0);
    assert_eq!(world.ground_objects.get(3).unwrap().lifetime_remaining, 30);

    // Unknown obj_id inserts (0, 0) stub and returns false.
    assert!(!world.ground_objects.apply_state(&S2cObjSyncState {
        state: 4,
        obj_id: 999,
    }));
    let stub = world.ground_objects.get(999).expect("stub inserted");
    assert_eq!(stub.data_id, 0);
    assert_eq!(stub.kind, 0);
    assert_eq!(stub.state, 4);
    assert_eq!(stub.lifetime, 0);
    assert_eq!(stub.lifetime_remaining, 0);
    assert_eq!(
        world.ground_objects.visual_metrics_for(stub),
        ObjVisualMetrics::default()
    );
}

#[test]
fn unknown_obj_sync_state_queues_request_and_sync_world_clears_it() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(1, RegionCoord::new(0, 0).region_id(), 0);
    world.ground_objects.register_data_kind(10, 2);
    let mut sync = WorldSyncHandler::new();

    // Unknown 0x2d queues C2sObjStateRequest.
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjSyncState(S2cObjSyncState {
            state: 2,
            obj_id: 0x0102_0304,
        }),
        1,
    );
    assert_eq!(
        sync.drain_obj_state_requests(),
        vec![C2sObjStateRequest {
            obj_id: 0x0102_0304
        }]
    );
    assert!(sync.drain_obj_state_requests().is_empty());

    // Known 0x2d does not queue.
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(make_payload(
            42,
            10,
            1000,
            1000,
            0,
            0,
            b"KnownItem",
        )))),
        2,
    );
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjSyncState(S2cObjSyncState {
            state: 1,
            obj_id: 42,
        }),
        3,
    );
    assert!(sync.drain_obj_state_requests().is_empty());

    // SyncWorld clears pending requests.
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjSyncState(S2cObjSyncState {
            state: 1,
            obj_id: 777,
        }),
        4,
    );
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 2,
            region_id: RegionCoord::new(1, 1).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
        5,
    );
    assert!(sync.drain_obj_state_requests().is_empty());
}

#[test]
fn kobj_add_and_remove_sync_updates_obstacle_grid_dynamic_obstacles() {
    use jx2_nav::{BarrierResult, ObstacleGrid};
    use jx2_render::map_data::ObstacleKind;

    let raw = concat!(
        "Name\tKind\tObstacle\tLifeTime\tLayer\tHeight\tScale\tMesh\tMtl\tImage/SFX\tSound\n",
        "WallBox\tBox\t1\t0\t0\t0\t100\t\t\t\t\n",
        "DropCoin\tMoney\t0\t0\t0\t0\t100\t\t\t\t\n",
    );
    let table = ObjDataKindTable::parse(raw.as_bytes());
    let wall_id = hash_bytes(b"WallBox") as i32;
    let coin_id = hash_bytes(b"DropCoin") as i32;

    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.ground_objects.set_kind_table(table);
    let mut grid = ObstacleGrid::new();
    grid.insert_raw_region(RegionCoord::new(0, 0), [[0u8; 32]; 16]);
    world.set_obstacle_grid(Some(grid));

    let mut sync = WorldSyncHandler::new();
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(make_payload(
            1, wall_id, 100, 100, 0, 0, b"WallBox",
        )))),
        1,
    );
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(make_payload(
            2,
            coin_id,
            200,
            200,
            0,
            0,
            b"DropCoin",
        )))),
        2,
    );

    let g = world
        .obstacle_grid
        .as_ref()
        .expect("obstacle grid installed");
    assert_eq!(
        g.get_barrier_at_mps(100, 100, None),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );
    assert_eq!(g.get_barrier_at_mps(200, 200, None), BarrierResult::Clear);

    // S2C 0x2e moves WallBox id=1 to (160, 160).
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjSyncData(Box::new(S2cObjSyncData(make_payload(
            1, wall_id, 160, 160, 0, 0, b"WallBox",
        )))),
        3,
    );
    let g = world
        .obstacle_grid
        .as_ref()
        .expect("obstacle grid installed");
    assert_eq!(g.get_barrier_at_mps(100, 100, None), BarrierResult::Clear);
    assert_eq!(
        g.get_barrier_at_mps(160, 160, None),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );

    // Second WallBox on same cell keeps it blocked until both are removed.
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(make_payload(
            3, wall_id, 160, 160, 0, 0, b"WallBox",
        )))),
        4,
    );
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjRemove(S2cObjRemove { obj_id: 1, pad: 0 }),
        5,
    );
    assert_eq!(
        world
            .obstacle_grid
            .as_ref()
            .unwrap()
            .get_barrier_at_mps(160, 160, None),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );
    deliver(
        &mut world,
        &mut sync,
        ServerPacket::ObjRemove(S2cObjRemove { obj_id: 3, pad: 0 }),
        6,
    );
    assert_eq!(
        world
            .obstacle_grid
            .as_ref()
            .unwrap()
            .get_barrier_at_mps(160, 160, None),
        BarrierResult::Clear
    );

    // Installing a fresh ObstacleGrid after WallBox is already present re-applies it.
    let mut world2 = WorldState::new(NpcTemplateTable::empty());
    world2
        .ground_objects
        .set_kind_table(ObjDataKindTable::parse(raw.as_bytes()));
    let mut sync2 = WorldSyncHandler::new();
    deliver(
        &mut world2,
        &mut sync2,
        ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(make_payload(
            10, wall_id, 100, 100, 0, 0, b"WallBox",
        )))),
        1,
    );
    let mut fresh_grid = ObstacleGrid::new();
    fresh_grid.insert_raw_region(RegionCoord::new(0, 0), [[0u8; 32]; 16]);
    world2.set_obstacle_grid(Some(fresh_grid));
    assert_eq!(
        world2
            .obstacle_grid
            .as_ref()
            .unwrap()
            .get_barrier_at_mps(100, 100, None),
        BarrierResult::Blocked(ObstacleKind::Normal)
    );
}
