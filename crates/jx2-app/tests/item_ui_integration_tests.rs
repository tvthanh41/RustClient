use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, Modifiers, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::{CombatInputRouter, GameSession, ShortcutProfile};
use jx2_item::{
    default_profile_rooms, EquipRequirements, EquipmentSlot, InventoryLocation,
    ItemAttributeTables, ItemKey, RoomSpec, EQUIP_SLOT_COUNT, ROOM_BAG, ROOM_EQUIP, ROOM_PEARL_BAG,
    ROOM_STORAGE,
};
use jx2_protocol::{ItemGridCoord, ProtocolDispatcher, S2cItemRemove, S2cItemSync, ServerPacket};
use jx2_render::IsometricCamera;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard, DEFAULT_TOOLTIP_DELAY_MS};
use jx2_ui::{
    item_screen_layouts, DawnUiShell, DrawItem, ItemScreenController, ItemScreenInput,
    LayoutLoader, PointI, RectI, SpriteKey, WidgetFlags, F3_EQUIPMENT_HASH, F4_INVENTORY_HASH,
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
    vfs: Arc<VirtualFileSystem>,
    session: GameSession,
    shell: DawnUiShell,
    router: CombatInputRouter,
    camera: IsometricCamera,
    metrics: FixedMetrics,
    controller: ItemScreenController,
}

impl TestHarness {
    fn new() -> Self {
        Self::with_slots(all_equipment_slots())
    }

    fn with_slots(slots: Vec<EquipmentSlot>) -> Self {
        let vfs = item_vfs();
        let sim = WorldSimulation::new(vfs.clone()).expect("WorldSimulation must initialize");
        let mut session = GameSession::new(sim);

        let mut rooms = default_profile_rooms();
        rooms.push(RoomSpec {
            room: EXTRA_BAG_ROOM,
            width: 5,
            height: 12,
        });
        session
            .configure_items(&vfs, &rooms, &slots)
            .expect("configure_items should succeed");

        let [f3, f4] = item_screen_layouts(&slots);
        let modal_doc = jx2_ui::parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\nImage=modal.spr\n",
            BLOCKING_MODAL_HASH,
        );
        let loader = LayoutLoader::from_docs(vec![f3, f4, modal_doc]);
        let shell = DawnUiShell::new(loader, (1024, 768), Box::new(MemoryClipboard::default()));
        Self {
            vfs,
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
                equip_requirements: Some(equip_requirements),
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

#[test]
fn inventory_hover_and_drop_use_the_rendered_cell() {
    let mut h = TestHarness::new();
    let missing_key = ItemKey {
        genre: 255,
        detail: 255,
        particular: 65535,
    };
    sync_item(
        &mut h.session,
        101,
        missing_key,
        ItemGridCoord::new(ROOM_BAG, 4, 11),
    );
    h.shell.open(F4_INVENTORY_HASH);

    let initial_draw = h
        .controller
        .draw_list(&h.shell, &h.session, None, 0, &h.metrics);
    assert!(
        initial_draw
            .quads()
            .any(|q| q.key == SpriteKey::SOLID && q.dst == RectI::new(132, 342, 22, 22)),
        "F4 must draw missing-template item 101 marker at (132, 342, 22, 22)"
    );
    assert!(
        initial_draw.texts().any(|t| t.text.contains("59")),
        "F4 must show 59 free cells"
    );

    let hover_start_ms = 100;
    let tooltip_visible_at_ms = hover_start_ms + DEFAULT_TOOLTIP_DELAY_MS;
    h.dispatch(
        &InputEvent::MouseMove {
            physical: (133.0, 343.0),
            logical: (133.0, 343.0),
        },
        PointI::new(133, 343),
        hover_start_ms,
    );

    let before_delay = h.controller.draw_list(
        &h.shell,
        &h.session,
        None,
        tooltip_visible_at_ms - 1,
        &h.metrics,
    );
    assert!(
        !before_delay
            .texts()
            .any(|t| t.text.contains("Unknown item")),
        "tooltip must remain hidden before the hover delay"
    );

    let after_delay = h.controller.draw_list(
        &h.shell,
        &h.session,
        None,
        tooltip_visible_at_ms,
        &h.metrics,
    );
    let title_cmd = after_delay
        .texts()
        .find(|t| t.text.as_ref() == "Unknown item")
        .expect("tooltip title text must be drawn once the hover delay elapses");
    // Unidentified item (bit_flags == 0) uses BAttr title colour; see docs/evidence/item-tooltip-formatting.md.
    assert_eq!(title_cmd.color, [72, 141, 255]);
    let expected_box = RectI::new(151, 361, 96, 30);
    assert_eq!(title_cmd.scissor, expected_box);
    assert!(after_delay.quads().any(|q| {
        q.key == SpriteKey::SOLID && q.dst == expected_box && q.scissor == expected_box
    }));
    let split_cmd = after_delay
        .texts()
        .find(|t| t.text.as_ref() == "Tách")
        .expect("tooltip must show that the unmatched item cannot be split");
    assert_eq!(split_cmd.color, [156, 161, 170]);
    assert_eq!(split_cmd.scissor, expected_box);

    h.dispatch(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (133.0, 343.0),
        },
        PointI::new(133, 343),
        610,
    );
    h.dispatch(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (37.0, 79.0),
        },
        PointI::new(37, 79),
        620,
    );
    assert_eq!(
        encode_outbound(&mut h.session),
        vec![vec![0x25, 2, 4, 11, 2, 0, 0]]
    );
}

#[test]
fn item_interaction_rejects_gap_and_stale_hover() {
    let mut h = TestHarness::new();
    let missing_key = ItemKey {
        genre: 255,
        detail: 255,
        particular: 65535,
    };
    sync_item(
        &mut h.session,
        101,
        missing_key,
        ItemGridCoord::new(ROOM_BAG, 4, 11),
    );
    h.shell.open(F4_INVENTORY_HASH);

    // Drop in 2 px gap at (58, 79) emits nothing.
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

    // Hover until visible, then remove ID 101 via S2C 0x32/0x01 and verify tooltip clears on draw.
    h.dispatch(
        &InputEvent::MouseMove {
            physical: (133.0, 343.0),
            logical: (133.0, 343.0),
        },
        PointI::new(133, 343),
        100,
    );
    let visible = h
        .controller
        .draw_list(&h.shell, &h.session, None, 600, &h.metrics);
    assert!(visible.texts().any(|t| t.text.as_ref() == "Unknown item"));

    feed_s2c(
        &mut h.session,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 101 }),
    );
    let after_remove = h
        .controller
        .draw_list(&h.shell, &h.session, None, 650, &h.metrics);
    assert!(
        !after_remove
            .texts()
            .any(|t| t.text.as_ref() == "Unknown item"),
        "removing hovered item must clear tooltip on next draw_list"
    );
}

#[test]
fn f3_draw_reads_confirmed_equipment() {
    let mut h = TestHarness::with_slots(vec![EquipmentSlot::new(2), EquipmentSlot::new(12)]);
    let tables = ItemAttributeTables::from_vfs(&h.vfs).expect("load ItemAttributeTables");
    let weapon = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    let mut pkt = S2cItemSync::new(
        202,
        weapon.genre,
        weapon.detail,
        weapon.particular,
        1,
        0,
        ItemGridCoord::new(ROOM_EQUIP, 0, 2),
    );
    pkt.bit_flags = 1;
    pkt.enhance = 3;
    pkt.max_durability = 40;
    pkt.cur_durability = 35;
    // Affix ID 12 at level 1 (trigger == 0 -> Active when equipped).
    pkt.magic_level[0] = 12;
    pkt.magic_value[0] = 1 << 11;
    feed_s2c(&mut h.session, &ServerPacket::ItemSync(Box::new(pkt)));
    h.shell.open(F3_EQUIPMENT_HASH);

    let list = h
        .controller
        .draw_list(&h.shell, &h.session, Some(&tables), 0, &h.metrics);
    let expected_slot2 = RectI::new(216, 78, 52, 30);
    let expected_slot12 = RectI::new(276, 78, 52, 30);
    assert!(
        list.quads()
            .any(|q| q.dst == expected_slot2 && q.key != SpriteKey::SOLID),
        "EquipSlot2 must draw item sprite marker at (216, 78, 52, 30)"
    );
    let mut empty_slot_quads = list.quads().filter(|q| q.dst == expected_slot12);
    let background = empty_slot_quads.next().expect("EquipSlot12 background");
    assert_eq!(background.key, SpriteKey::SOLID);
    assert_eq!(background.tint, [12, 16, 24, 255]);
    assert!(
        empty_slot_quads.next().is_none(),
        "empty EquipSlot12 must emit only its background at full slot size"
    );

    // Hover EquipSlot2 to verify multi-row attribute tooltip formatting with ItemAttributeTables.
    h.dispatch(
        &InputEvent::MouseMove {
            physical: (230.0, 90.0),
            logical: (230.0, 90.0),
        },
        PointI::new(230, 90),
        100,
    );
    let tip_list = h
        .controller
        .draw_list(&h.shell, &h.session, Some(&tables), 600, &h.metrics);
    let title = tip_list
        .texts()
        .find(|t| t.text.starts_with("[+3] "))
        .expect("enhanced title line must render");
    assert_eq!(title.color, [238, 224, 196]);
    assert!(tip_list.texts().any(|t| t.text.as_ref() == "Độ bền: 35/40"));
    assert!(tip_list.texts().any(|t| t.text.starts_with("Giá: ")));
    let active_affix = tip_list
        .texts()
        .find(|t| t.color == [130, 214, 165])
        .expect("equipped item must render an active affix line");
    assert!(
        !active_affix.text.is_empty() && !active_affix.text.contains("state_"),
        "active affix line should use localized template without raw state_* key: {}",
        active_affix.text
    );

    // Unequipped item with the same affix in F4 renders that affix as inactive ([156, 161, 170]).
    let mut bag_pkt = S2cItemSync::new(
        204,
        weapon.genre,
        weapon.detail,
        weapon.particular,
        1,
        0,
        ItemGridCoord::new(ROOM_BAG, 1, 0),
    );
    bag_pkt.bit_flags = 1;
    bag_pkt.max_durability = 40;
    bag_pkt.cur_durability = 35;
    bag_pkt.magic_level[0] = 12;
    bag_pkt.magic_value[0] = 1 << 11;
    feed_s2c(&mut h.session, &ServerPacket::ItemSync(Box::new(bag_pkt)));

    // Stacked consumable in F4 renders its normalized quantity label.
    let mut stack_pkt =
        S2cItemSync::new(203, 1, 255, 65535, 1, 0, ItemGridCoord::new(ROOM_BAG, 0, 0));
    stack_pkt.cur_durability = 17;
    feed_s2c(&mut h.session, &ServerPacket::ItemSync(Box::new(stack_pkt)));
    h.shell.open(F4_INVENTORY_HASH);
    h.dispatch(
        &InputEvent::MouseMove {
            physical: (65.0, 85.0),
            logical: (65.0, 85.0),
        },
        PointI::new(65, 85),
        610,
    );
    let bag_list = h
        .controller
        .draw_list(&h.shell, &h.session, Some(&tables), 1200, &h.metrics);
    assert!(
        bag_list
            .texts()
            .any(|t| t.text.as_ref() == "17" && t.rect == RectI::new(36, 78, 22, 22)),
        "F4 must draw stacked item quantity inside cell (0, 0)"
    );
    let inactive_affix = bag_list
        .texts()
        .find(|t| t.color == [156, 161, 170])
        .expect("unequipped item in F4 must render an inactive affix line");
    assert_eq!(inactive_affix.text, active_affix.text);
}

#[test]
fn item_pointer_obeys_shell_modal_order() {
    let mut h = TestHarness::new();
    let missing_key = ItemKey {
        genre: 255,
        detail: 255,
        particular: 65535,
    };
    sync_item(
        &mut h.session,
        101,
        missing_key,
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
    let before_modal = h
        .controller
        .draw_list(&h.shell, &h.session, None, 600, &h.metrics);
    assert!(before_modal
        .texts()
        .any(|t| t.text.as_ref() == "Unknown item"));

    assert!(h.shell.open_modal(BLOCKING_MODAL_HASH));
    let with_modal = h
        .controller
        .draw_list(&h.shell, &h.session, None, 600, &h.metrics);
    assert!(
        !with_modal
            .texts()
            .any(|t| t.text.as_ref() == "Unknown item"),
        "open modal must block item tooltip rendering"
    );

    let f4_marker_idx = with_modal
        .items
        .iter()
        .position(|item| {
            matches!(
                item,
                DrawItem::Quad(q) if q.key == SpriteKey::SOLID && q.dst == RectI::new(132, 342, 22, 22)
            )
        })
        .expect("F4 item marker must be present");
    let modal_key = SpriteKey::from_path("modal.spr", 0);
    let modal_idx = with_modal
        .items
        .iter()
        .position(|item| matches!(item, DrawItem::Quad(q) if q.key == modal_key))
        .expect("modal quad must be present");
    assert!(
        modal_idx > f4_marker_idx,
        "modal quad ({modal_idx}) must draw above F4 item marker ({f4_marker_idx})"
    );

    // Drop is also blocked while modal is open.
    h.dispatch(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (133.0, 343.0),
        },
        PointI::new(133, 343),
        610,
    );
    h.dispatch(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (37.0, 79.0),
        },
        PointI::new(37, 79),
        620,
    );
    assert!(encode_outbound(&mut h.session).is_empty());
}

#[test]
fn draw_list_clamps_tooltip_within_tiny_viewport() {
    let mut h = TestHarness::new();
    let tables = ItemAttributeTables::from_vfs(&h.vfs).expect("load ItemAttributeTables");
    let mut pkt = S2cItemSync::new(301, 0, 0, 1, 1, 0, ItemGridCoord::new(ROOM_BAG, 0, 0));
    pkt.bit_flags = 1;
    pkt.enhance = 3;
    pkt.max_durability = 40;
    pkt.cur_durability = 35;
    pkt.magic_level[0] = 12;
    pkt.magic_value[0] = 1 << 11;
    feed_s2c(&mut h.session, &ServerPacket::ItemSync(Box::new(pkt)));

    h.shell.open(F4_INVENTORY_HASH);
    assert!(h
        .shell
        .set_screen_position(F4_INVENTORY_HASH, PointI::new(0, 0)));
    h.shell.resize((40, 48));

    h.dispatch(
        &InputEvent::MouseMove {
            physical: (20.0, 42.0),
            logical: (20.0, 42.0),
        },
        PointI::new(20, 42),
        100,
    );
    let list = h
        .controller
        .draw_list(&h.shell, &h.session, Some(&tables), 600, &h.metrics);
    let tip_box = list
        .quads()
        .find(|q| q.key == SpriteKey::SOLID && q.tint == [18, 20, 28, 235])
        .expect("clamped tooltip box must be drawn");
    assert_eq!(tip_box.dst, RectI::new(0, 0, 40, 48));

    // Hiding ItemGrid suppresses tooltip rendering even while hover state remains.
    let f4_screen = h
        .shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == F4_INVENTORY_HASH)
        .expect("F4 open");
    let grid_id = f4_screen.tree.find("ItemGrid").expect("ItemGrid");
    f4_screen
        .tree
        .widget_mut(grid_id)
        .expect("grid widget")
        .flags
        .insert(WidgetFlags::HIDDEN);
    let hidden_list = h
        .controller
        .draw_list(&h.shell, &h.session, Some(&tables), 600, &h.metrics);
    assert!(
        !hidden_list
            .quads()
            .any(|q| q.key == SpriteKey::SOLID && q.tint == [18, 20, 28, 235]),
        "hidden ItemGrid must suppress item tooltip"
    );
}

#[test]
fn tooltip_renders_can_split_allowed_and_denied_via_session_recycle_table() {
    use jx2_item::{EquipRecycleTable, ItemInstance, RawItemDetails};

    let mut session = GameSession::new(
        WorldSimulation::new(item_vfs()).expect("WorldSimulation must initialize"),
    );
    let key = ItemKey {
        genre: 0,
        detail: 3,
        particular: 30207,
    };
    let split_color = |session: &GameSession, enhancement_level: u8| {
        let mut fields = [0; 0x51];
        fields[0x15..0x19].copy_from_slice(&1u32.to_le_bytes());
        fields[0x19] = enhancement_level;
        let instance = ItemInstance::new(
            1,
            key,
            None,
            None,
            Some(RawItemDetails {
                fields,
                custom_tail: Vec::new(),
            }),
        )
        .expect("equipment instance");
        jx2_ui::build_item_tooltip_lines_for_session(
            session,
            key,
            Some(&instance),
            false,
            None,
            None,
        )
        .into_iter()
        .flat_map(|line| line.spans)
        .find(|span| span.text == "Tách")
        .map(|span| span.color)
    };

    assert_eq!(split_color(&session, 7), None);

    let recycle_tsv = b"ID\tTips\tnG\tnD\tnP\tEnhanceType\nGroup\tTip\tG\tD\tP\tEnh\n#1\tWeapon\t0\t3\t30207\t1\n";
    let enhance_tsv = b"EnhanceType\tEnhance\tgG1\n\tLv\tG\n1\t7\t2\n";
    let table = EquipRecycleTable::from_bytes(recycle_tsv, Some(enhance_tsv))
        .expect("parse recycle and enhancement rules");
    session.configure_equip_recycle_table(table);

    assert_eq!(split_color(&session, 7), Some([220, 220, 220]));
    assert_eq!(split_color(&session, 15), Some([156, 161, 170]));
}
