use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, Modifiers};
use jx2_app::keycodes::KeyCode;
use jx2_app::{CombatInputRouter, GameSession, ShortcutProfile};
use jx2_item::{
    default_profile_rooms, EquipRequirements, EquipmentSlot, ItemKey, EQUIP_SLOT_COUNT, ROOM_BAG,
    ROOM_EQUIP,
};
use jx2_protocol::npc::S2cNpcTagValueSync;
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{
    ItemGridCoord, ProtocolDispatcher, S2cItemDurabilitySync, S2cItemMoved, S2cItemRemove,
    S2cItemSessionReset, S2cItemSync, S2cSyncWorld, ServerPacket,
};
use jx2_render::IsometricCamera;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    item_screen_layouts, DawnUiShell, ItemScreenController, ItemScreenInput, LayoutLoader, PointI,
    F3_EQUIPMENT_HASH,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const LOCAL_PLAYER_ID: u32 = 0x1001;
const WEAPON_ITEM_ID: u32 = 501;

fn item_vfs() -> Arc<VirtualFileSystem> {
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

fn all_equipment_slots() -> Vec<EquipmentSlot> {
    (0..EQUIP_SLOT_COUNT as u8)
        .map(EquipmentSlot::new)
        .collect()
}

fn feed_s2c(session: &mut GameSession, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly"
    );
}

fn local_player_sync_packet(player_id: u32) -> ServerPacket {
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
        map_x: 3 * 512 + 128,
        map_y: 3 * 1024 + 128,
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

fn damage_tag_sync_packet(npc_id: u32, outer: (i32, i32), inner: (i32, i32)) -> ServerPacket {
    let split = |v: i32| -> (u16, u16) {
        let bits = v as u32;
        ((bits >> 16) as u16, (bits & 0xffff) as u16)
    };
    let (omax_hi, omax_lo) = split(outer.1);
    let (omin_hi, omin_lo) = split(outer.0);
    let (imax_hi, imax_lo) = split(inner.1);
    let (imin_hi, imin_lo) = split(inner.0);
    ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id,
        pairs: vec![
            (0x24, omax_hi),
            (0x25, omax_lo),
            (0x26, omin_hi),
            (0x27, omin_lo),
            (0x28, imax_hi),
            (0x29, imax_lo),
            (0x2a, imin_hi),
            (0x2b, imin_lo),
        ],
    })
}

fn weapon_sync_packet(item_id: u32, coord: ItemGridCoord) -> ServerPacket {
    let key = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    let mut pkt = S2cItemSync::new(item_id, key.genre, key.detail, key.particular, 1, 0, coord);
    pkt.max_durability = 40;
    pkt.cur_durability = 40;
    ServerPacket::ItemSync(Box::new(pkt))
}

struct TestHarness {
    session: GameSession,
    shell: DawnUiShell,
    router: CombatInputRouter,
    camera: IsometricCamera,
    metrics: FixedMetrics,
    controller: ItemScreenController,
}

impl TestHarness {
    fn new() -> Self {
        let vfs = item_vfs();
        let sim = WorldSimulation::new(vfs.clone()).expect("WorldSimulation must initialize");
        let mut session = GameSession::new(sim);

        let slots = all_equipment_slots();
        let rooms = default_profile_rooms();
        session
            .configure_items(&vfs, &rooms, &slots)
            .expect("configure_items should succeed");

        feed_s2c(
            &mut session,
            &ServerPacket::SyncWorld(S2cSyncWorld {
                subworld_id: 1,
                region_id: RegionCoord::new(3, 3).region_id(),
                weather: 0,
                reserved: [0; 4],
            }),
        );
        feed_s2c(&mut session, &local_player_sync_packet(LOCAL_PLAYER_ID));

        let [f3, f4] = item_screen_layouts(&slots);
        let loader = LayoutLoader::from_docs(vec![f3, f4]);
        let shell = DawnUiShell::new(loader, (1024, 768), Box::new(MemoryClipboard::default()));

        let mut harness = Self {
            session,
            shell,
            router: CombatInputRouter::new(ShortcutProfile::sampled_default()),
            camera: IsometricCamera::new(1024, 768),
            metrics: FixedMetrics { per_char: 7 },
            controller: ItemScreenController::new(ROOM_BAG),
        };
        harness.press_key(KeyCode::F3);
        harness
    }

    fn press_key(&mut self, key: KeyCode) {
        let event = InputEvent::KeyDown {
            code: key,
            is_repeat: false,
        };
        self.controller.handle_input(
            &mut self.shell,
            &mut self.session,
            &self.router,
            &self.camera,
            &self.metrics,
            ItemScreenInput {
                event: &event,
                modifiers: Modifiers::default(),
                cursor: PointI::new(0, 0),
                now_ms: 100,
                equip_requirements: Some(EquipRequirements::Met),
            },
        );
    }

    fn f3_character_stats_lines(&self) -> Vec<String> {
        let stats_id = self
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == F3_EQUIPMENT_HASH)
            .and_then(|s| s.tree.find("CharacterStats"))
            .expect("F3 CharacterStats widget must exist when F3 is open");

        let list = self
            .controller
            .draw_list(&self.shell, &self.session, None, 100, &self.metrics);
        list.texts()
            .filter(|cmd| cmd.widget == stats_id)
            .map(|cmd| cmd.text.to_string())
            .collect()
    }
}

fn setup_with_equipped_weapon() -> TestHarness {
    let mut h = TestHarness::new();
    feed_s2c(
        &mut h.session,
        &weapon_sync_packet(WEAPON_ITEM_ID, ItemGridCoord::new(ROOM_EQUIP, 0, 2)),
    );
    feed_s2c(
        &mut h.session,
        &damage_tag_sync_packet(LOCAL_PLAYER_ID, (35, 65), (15, 25)),
    );
    assert_eq!(
        h.f3_character_stats_lines(),
        vec!["Outer damage 35-65", "Inner damage 15-25"]
    );
    h
}

#[test]
fn confirmed_equipment_updates_character_effects_once() {
    let mut h = TestHarness::new();

    feed_s2c(
        &mut h.session,
        &damage_tag_sync_packet(LOCAL_PLAYER_ID, (10, 20), (5, 10)),
    );
    assert_eq!(
        h.f3_character_stats_lines(),
        vec!["Outer damage 10-20", "Inner damage 5-10"]
    );

    feed_s2c(
        &mut h.session,
        &weapon_sync_packet(WEAPON_ITEM_ID, ItemGridCoord::new(ROOM_BAG, 0, 0)),
    );
    feed_s2c(
        &mut h.session,
        &ServerPacket::ItemMoved(S2cItemMoved::new(
            WEAPON_ITEM_ID,
            ItemGridCoord::new(ROOM_EQUIP, 0, 2),
        )),
    );
    feed_s2c(
        &mut h.session,
        &damage_tag_sync_packet(LOCAL_PLAYER_ID, (35, 65), (15, 25)),
    );
    assert_eq!(
        h.f3_character_stats_lines(),
        vec!["Outer damage 35-65", "Inner damage 15-25"]
    );

    // Replaying identical 0x31 and 0x34 keeps the exact same rows without double-adding.
    feed_s2c(
        &mut h.session,
        &weapon_sync_packet(WEAPON_ITEM_ID, ItemGridCoord::new(ROOM_EQUIP, 0, 2)),
    );
    feed_s2c(
        &mut h.session,
        &damage_tag_sync_packet(LOCAL_PLAYER_ID, (35, 65), (15, 25)),
    );
    assert_eq!(
        h.f3_character_stats_lines(),
        vec!["Outer damage 35-65", "Inner damage 15-25"]
    );
}

#[test]
fn disabled_and_unequipped_items_stop_contributing() {
    // Zero durability (0x44) + baseline 0x34.
    {
        let mut h = setup_with_equipped_weapon();
        feed_s2c(
            &mut h.session,
            &ServerPacket::ItemDurabilitySync(S2cItemDurabilitySync::new(WEAPON_ITEM_ID, 0, 40)),
        );
        feed_s2c(
            &mut h.session,
            &damage_tag_sync_packet(LOCAL_PLAYER_ID, (10, 20), (5, 10)),
        );
        assert_eq!(
            h.f3_character_stats_lines(),
            vec!["Outer damage 10-20", "Inner damage 5-10"]
        );
    }

    // Unequip (0x33/0x0b) + baseline 0x34.
    {
        let mut h = setup_with_equipped_weapon();
        feed_s2c(
            &mut h.session,
            &ServerPacket::ItemMoved(S2cItemMoved::new(
                WEAPON_ITEM_ID,
                ItemGridCoord::new(ROOM_BAG, 0, 0),
            )),
        );
        feed_s2c(
            &mut h.session,
            &damage_tag_sync_packet(LOCAL_PLAYER_ID, (10, 20), (5, 10)),
        );
        assert_eq!(
            h.f3_character_stats_lines(),
            vec!["Outer damage 10-20", "Inner damage 5-10"]
        );
    }

    // Removal (0x32/0x01) + baseline 0x34.
    {
        let mut h = setup_with_equipped_weapon();
        feed_s2c(
            &mut h.session,
            &ServerPacket::ItemRemove(S2cItemRemove {
                item_id: WEAPON_ITEM_ID,
            }),
        );
        feed_s2c(
            &mut h.session,
            &damage_tag_sync_packet(LOCAL_PLAYER_ID, (10, 20), (5, 10)),
        );
        assert_eq!(
            h.f3_character_stats_lines(),
            vec!["Outer damage 10-20", "Inner damage 5-10"]
        );
    }
}

#[test]
fn session_reset_discards_prior_character_damage() {
    let mut h = setup_with_equipped_weapon();

    feed_s2c(
        &mut h.session,
        &ServerPacket::ItemSessionReset(S2cItemSessionReset { raw_value: 0 }),
    );
    assert_eq!(
        h.f3_character_stats_lines(),
        vec!["Outer damage \u{2014}", "Inner damage \u{2014}"]
    );

    // Close F3 via Escape and open F4: verify F4 emits zero CharacterStats text commands.
    h.press_key(KeyCode::Escape);
    assert!(!h
        .shell
        .screens()
        .iter()
        .any(|s| s.hash == F3_EQUIPMENT_HASH));
    h.press_key(KeyCode::F4);
    let list = h
        .controller
        .draw_list(&h.shell, &h.session, None, 100, &h.metrics);
    assert_eq!(
        list.texts()
            .filter(
                |cmd| cmd.text.starts_with("Outer damage") || cmd.text.starts_with("Inner damage")
            )
            .count(),
        0
    );
}
