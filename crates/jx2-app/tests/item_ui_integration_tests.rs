use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, Modifiers, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::{CombatInputRouter, GameSession, ShortcutProfile};
use jx2_item::{
    default_profile_rooms, EquipRequirements, EquipmentSlot, InventoryLocation, ItemKey, RoomSpec,
    EQUIP_SLOT_COUNT, ROOM_BAG, ROOM_EQUIP, ROOM_PEARL_BAG, ROOM_STORAGE,
};
use jx2_protocol::{ItemGridCoord, ProtocolDispatcher, S2cItemRemove, S2cItemSync, ServerPacket};
use jx2_render::IsometricCamera;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    item_screen_layouts, DawnUiShell, ItemScreenController, ItemScreenInput, LayoutLoader, PointI,
    F3_EQUIPMENT_HASH, F4_INVENTORY_HASH,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const EXTRA_BAG_ROOM: u8 = 99;
const BLOCKING_MODAL_HASH: u32 = 0x7777_0001;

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

fn sync_item(session: &mut GameSession, item_id: u32, key: ItemKey, coord: ItemGridCoord) {
    let mut pkt = S2cItemSync::new(item_id, key.genre, key.detail, key.particular, 1, 0, coord);
    pkt.max_durability = 40;
    pkt.cur_durability = 40;
    feed_s2c(session, &ServerPacket::ItemSync(Box::new(pkt)));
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

        let mut rooms = default_profile_rooms();
        rooms.push(RoomSpec {
            room: EXTRA_BAG_ROOM,
            width: 5,
            height: 12,
        });
        let slots = all_equipment_slots();
        session
            .configure_items(&vfs, &rooms, &slots)
            .expect("configure_items should succeed");

        let [f3, f4] = item_screen_layouts(&slots);
        let modal_doc = jx2_ui::parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n",
            BLOCKING_MODAL_HASH,
        );
        let loader = LayoutLoader::from_docs(vec![f3, f4, modal_doc]);
        let shell = DawnUiShell::new(loader, (1024, 768), Box::new(MemoryClipboard::default()));
        Self {
            session,
            shell,
            router: CombatInputRouter::new(ShortcutProfile::sampled_default()),
            camera: IsometricCamera::new(1024, 768),
            metrics: FixedMetrics { per_char: 7 },
            controller: ItemScreenController::new(ROOM_BAG),
        }
    }

    fn dispatch(&mut self, event: &InputEvent, cursor: PointI, now_ms: u32) -> jx2_ui::ShellResult {
        self.dispatch_with_req(event, cursor, now_ms, EquipRequirements::Met)
    }

    fn dispatch_with_req(
        &mut self,
        event: &InputEvent,
        cursor: PointI,
        now_ms: u32,
        equip_requirements: EquipRequirements,
    ) -> jx2_ui::ShellResult {
        self.controller.handle_input(
            &mut self.shell,
            &mut self.session,
            &self.router,
            &self.camera,
            &self.metrics,
            ItemScreenInput {
                event,
                modifiers: Modifiers::default(),
                cursor,
                now_ms,
                equip_requirements,
            },
        )
    }
}

fn encode_outbound(session: &mut GameSession) -> Vec<Vec<u8>> {
    let mut dispatcher = ProtocolDispatcher::new();
    session
        .drain_outbound_packets()
        .iter()
        .map(|pkt| dispatcher.encode_c2s(pkt).unwrap().to_vec())
        .collect()
}

#[test]
fn hotkeys_open_f4_and_f3_and_drag_drop_emits_c2s_move() {
    let mut h = TestHarness::new();
    let weapon = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    sync_item(
        &mut h.session,
        101,
        weapon,
        ItemGridCoord::new(ROOM_BAG, 4, 11),
    );

    let f4_res = h.dispatch(
        &InputEvent::KeyDown {
            code: KeyCode::F4,
            is_repeat: false,
        },
        PointI::new(0, 0),
        10,
    );
    assert_eq!(f4_res.opened, Some(F4_INVENTORY_HASH));
    assert!(f4_res.redraw);
    assert!(f4_res.consumed);
    assert!(h
        .shell
        .screens()
        .iter()
        .any(|s| s.hash == F4_INVENTORY_HASH));

    let f3_res = h.dispatch(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        PointI::new(0, 0),
        20,
    );
    assert_eq!(f3_res.opened, Some(F3_EQUIPMENT_HASH));
    assert!(f3_res.redraw);
    assert!(f3_res.consumed);
    assert!(h
        .shell
        .screens()
        .iter()
        .any(|s| s.hash == F3_EQUIPMENT_HASH));

    let press_res = h.dispatch(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (133.0, 343.0),
        },
        PointI::new(133, 343),
        30,
    );
    assert!(press_res.consumed);

    let release_res = h.dispatch(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (37.0, 79.0),
        },
        PointI::new(37, 79),
        40,
    );
    assert!(release_res.consumed);

    let packets = encode_outbound(&mut h.session);
    assert_eq!(packets, vec![vec![0x25, 2, 4, 11, 2, 0, 0]]);
}

#[test]
fn drop_in_gap_below_threshold_or_when_stale_emits_no_packet() {
    let mut h = TestHarness::new();
    let weapon = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    sync_item(
        &mut h.session,
        101,
        weapon,
        ItemGridCoord::new(ROOM_BAG, 4, 11),
    );
    h.shell.open(F4_INVENTORY_HASH);

    // 1. Drop in 2 px gap (58, 79) emits no packet.
    h.dispatch(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (133.0, 343.0),
        },
        PointI::new(133, 343),
        10,
    );
    h.dispatch(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (58.0, 79.0),
        },
        PointI::new(58, 79),
        20,
    );
    assert!(encode_outbound(&mut h.session).is_empty());

    // 2. Displacement below DRAG_THRESHOLD (< 4 px on both axes) emits no packet.
    h.dispatch(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (133.0, 343.0),
        },
        PointI::new(133, 343),
        30,
    );
    h.dispatch(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (135.0, 345.0),
        },
        PointI::new(135, 345),
        40,
    );
    assert!(encode_outbound(&mut h.session).is_empty());

    // 3. Stale press: item removed before release emits no packet.
    h.dispatch(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (133.0, 343.0),
        },
        PointI::new(133, 343),
        50,
    );
    feed_s2c(
        &mut h.session,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 101 }),
    );
    h.dispatch(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (37.0, 79.0),
        },
        PointI::new(37, 79),
        60,
    );
    assert!(encode_outbound(&mut h.session).is_empty());
}

#[test]
fn blocking_modal_suppresses_hover_and_drop_and_tracks_delayed_hover() {
    let mut h = TestHarness::new();
    let weapon = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    sync_item(
        &mut h.session,
        101,
        weapon,
        ItemGridCoord::new(ROOM_BAG, 4, 11),
    );
    h.shell.open(F4_INVENTORY_HASH);

    // Hover starts and triggers redraw immediately (TooltipManager::update trap check).
    let hover_start = h.dispatch(
        &InputEvent::MouseMove {
            physical: (133.0, 343.0),
            logical: (133.0, 343.0),
        },
        PointI::new(133, 343),
        100,
    );
    assert!(hover_start.redraw);
    assert_eq!(
        h.controller.hovered_item().map(|(_, loc, id)| (loc, id)),
        Some((
            InventoryLocation {
                room: ROOM_BAG,
                x: 4,
                y: 11
            },
            101
        ))
    );
    assert!(h.controller.visible_tooltip(400).is_none());
    assert!(h.controller.visible_tooltip(650).is_some());

    // Focus loss clears hover & press.
    let focus_lost = h.dispatch(
        &InputEvent::WindowFocusChanged(false),
        PointI::new(133, 343),
        700,
    );
    assert!(focus_lost.redraw);
    assert!(h.controller.hovered_item().is_none());

    // Blocking modal over F4 suppresses both hover and drop.
    assert!(h.shell.open_modal(BLOCKING_MODAL_HASH));
    let modal_hover = h.dispatch(
        &InputEvent::MouseMove {
            physical: (133.0, 343.0),
            logical: (133.0, 343.0),
        },
        PointI::new(133, 343),
        800,
    );
    assert!(modal_hover.consumed);
    assert!(h.controller.hovered_item().is_none());
    assert!(h.controller.visible_tooltip(1500).is_none());

    h.dispatch(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (133.0, 343.0),
        },
        PointI::new(133, 343),
        1600,
    );
    h.dispatch(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (37.0, 79.0),
        },
        PointI::new(37, 79),
        1610,
    );
    assert!(encode_outbound(&mut h.session).is_empty());
}

#[test]
fn select_bag_room_validates_5x12_rooms_and_clears_hover_on_page_change() {
    let mut h = TestHarness::new();
    let weapon = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    sync_item(
        &mut h.session,
        101,
        weapon,
        ItemGridCoord::new(ROOM_BAG, 4, 11),
    );
    h.shell.open(F4_INVENTORY_HASH);

    h.dispatch(
        &InputEvent::MouseMove {
            physical: (133.0, 343.0),
            logical: (133.0, 343.0),
        },
        PointI::new(133, 343),
        100,
    );
    assert!(h.controller.hovered_item().is_some());

    // Reject equip, storage (5x70), pearl bag (10x30), and unconfigured room.
    assert!(!h.controller.select_bag_room(&h.session, ROOM_EQUIP));
    assert!(!h.controller.select_bag_room(&h.session, ROOM_STORAGE));
    assert!(!h.controller.select_bag_room(&h.session, ROOM_PEARL_BAG));
    assert!(!h.controller.select_bag_room(&h.session, 250));
    assert_eq!(h.controller.primary_room(), ROOM_BAG);
    assert!(h.controller.hovered_item().is_some());

    // Accept configured 5x12 room and clear hover/press.
    assert!(h.controller.select_bag_room(&h.session, EXTRA_BAG_ROOM));
    assert_eq!(h.controller.primary_room(), EXTRA_BAG_ROOM);
    assert!(h.controller.hovered_item().is_none());
}

#[test]
fn drag_from_f4_to_f3_slot_passes_equip_requirements() {
    let mut h = TestHarness::new();
    let weapon = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    sync_item(
        &mut h.session,
        101,
        weapon,
        ItemGridCoord::new(ROOM_BAG, 0, 0),
    );
    h.shell.open(F4_INVENTORY_HASH);
    h.shell.open(F3_EQUIPMENT_HASH);

    // Unmet requirements should reject equip drop without emitting a packet.
    h.dispatch_with_req(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (37.0, 79.0),
        },
        PointI::new(37, 79),
        10,
        EquipRequirements::Unmet,
    );
    h.dispatch_with_req(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (362.0, 93.0),
        },
        PointI::new(362, 93),
        20,
        EquipRequirements::Unmet,
    );
    assert!(encode_outbound(&mut h.session).is_empty());

    // Met requirements should emit C2S move to ROOM_EQUIP (1, 0, 2).
    h.dispatch(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (37.0, 79.0),
        },
        PointI::new(37, 79),
        30,
    );
    h.dispatch(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (362.0, 93.0),
        },
        PointI::new(362, 93),
        40,
    );
    assert_eq!(
        encode_outbound(&mut h.session),
        vec![vec![0x25, 2, 0, 0, 1, 0, 2]]
    );
}
