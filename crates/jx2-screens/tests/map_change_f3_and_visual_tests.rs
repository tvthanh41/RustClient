use std::path::Path;
use std::sync::Arc;

use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode;
use jx2_app::{GameSession, TradeStage};
use jx2_item::{
    default_profile_rooms, EquipmentSlot, ItemKey, EQUIP_SLOT_COUNT, ROOM_BAG, ROOM_TRADE_PARTNER,
    ROOM_TRADE_SELF,
};
use jx2_protocol::npc::{S2cNpcTagValueSync, S2cSyncWorld};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cChatChannel, S2cItemSync,
    S2cNewTongHandler, S2cSyncTaskValue, S2cTeamSync, S2cTongBaseInfo, S2cTradeStartSync,
    ServerPacket,
};
use jx2_render::coords::RegionCoord;
use jx2_screens::host::{world_item_layouts, ScreenHost};
use jx2_social::{GuildPanelView, PartyRoleState};
use jx2_ui::render::UiTextCmd;
use jx2_ui::widgets::FixedMetrics;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{
    compose_legacy_f3_layout, load_layout_from_pak, DawnUiShell, DrawItem, LayoutLoader, SpriteKey,
    WidgetId, LEGACY_F3_EQUIP_HASH, LEGACY_F3_FRAME_HASH,
};
use jx2_vfs::{
    hash_bytes, FindFileMode, PakArchive, VirtualFileSystem, MAGIC_PACK, PAK_HEADER_SIZE,
};
use jx2_world::{PlayerVisualRequest, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const LOCAL_PLAYER_ID: u32 = 1001;
const OTHER_PLAYER_ID: u32 = 2002;
const VIEWPORT: (u32, u32) = (800, 600);
const LOCAL_MARKER_TINT: [u8; 4] = [124, 233, 205, 255];
const MINIMAP_PANEL_TINT: [u8; 4] = [21, 34, 48, 224];
const WORLD_MAP_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 2);
const WORLD_MAP_PANEL_TINT: [u8; 4] = [18, 28, 42, 236];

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
    for &(hash, offset, size) in &index_entries {
        blob.extend_from_slice(&hash.to_le_bytes());
        blob.extend_from_slice(&offset.to_le_bytes());
        blob.extend_from_slice(&size.to_le_bytes());
        blob.extend_from_slice(&size.to_le_bytes());
    }

    blob[0..4].copy_from_slice(&MAGIC_PACK.to_le_bytes());
    blob[4..8].copy_from_slice(&(index_entries.len() as u32).to_le_bytes());
    blob[8..12].copy_from_slice(&index_offset.to_le_bytes());
    blob[12..16].copy_from_slice(&data_offset.to_le_bytes());

    PakArchive::from_bytes(blob).expect("valid synthetic PAK")
}

fn build_empty_region_c_bytes() -> Vec<u8> {
    let section0 = vec![0u8; 16 * 32 * 4];
    let mut out = Vec::with_capacity(4 + 8 + section0.len());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(section0.len() as u32).to_le_bytes());
    out.extend_from_slice(&section0);
    out
}

fn synthetic_map_transition_pak() -> PakArchive {
    let map_list_ini =
        b"[List]\r\n209=map_209\r\n209_name=Map209\r\n310=map_310\r\n310_name=Map310\r\n".to_vec();
    let wor_209 = b"[MAIN]\r\nrect=5,5,15,15\r\nIsInDoor=0\r\n".to_vec();
    let wor_310 = b"[MAIN]\r\nrect=5,5,25,25\r\nIsInDoor=0\r\n".to_vec();
    build_synthetic_pak(&[
        (br"\maps\map_list.ini", map_list_ini),
        (br"\maps\map_209.wor", wor_209),
        (br"\maps\map_310.wor", wor_310),
        (
            br"\maps\map_209\v_010\010_Region_C.dat",
            build_empty_region_c_bytes(),
        ),
        (
            br"\maps\map_310\v_020\020_Region_C.dat",
            build_empty_region_c_bytes(),
        ),
    ])
}

fn build_host() -> ScreenHost {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");

    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    vfs.add_package(synthetic_map_transition_pak());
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
    let vfs = Arc::new(vfs);

    let ui_paks: Vec<PakArchive> = ["shiina.pak", "ui.pak"]
        .iter()
        .filter_map(|name| PakArchive::open(data_dir.join(name)).ok())
        .collect();
    let load_doc = |hash: u32| {
        ui_paks
            .iter()
            .find(|pak| pak.contains_hash(hash))
            .and_then(|pak| load_layout_from_pak(pak, hash).ok())
            .unwrap_or_else(|| panic!("missing legacy layout 0x{hash:08x}"))
    };
    let legacy_f3 = compose_legacy_f3_layout(
        &load_doc(LEGACY_F3_FRAME_HASH),
        &load_doc(LEGACY_F3_EQUIP_HASH),
        [None; 4],
    );

    let mut docs = world_item_layouts();
    docs.push(legacy_f3);

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);
    let slots: Vec<EquipmentSlot> = (0..EQUIP_SLOT_COUNT as u8)
        .map(EquipmentSlot::new)
        .collect();
    session
        .configure_items(&vfs, &default_profile_rooms(), &slots)
        .expect("configure_items must succeed");
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items should succeed");
    host.set_world_vfs(vfs);
    host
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
        "S2C packet must apply cleanly"
    );
}

fn sync_world_packet(subworld_id: u32, rx: i32, ry: i32) -> ServerPacket {
    ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id,
        region_id: RegionCoord::new(rx, ry).region_id(),
        weather: 0,
        reserved: [0; 4],
    })
}

fn player_sync_packet(name: &str, map_x: i32, map_y: i32) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id: LOCAL_PLAYER_ID,
        sex: u8::from(RoleSex::Male),
        figure: 1,
        level: 60,
        camp: 2,
        raw_0b: 0,
        aux_0c: 0,
        exp_low: 12_345,
        exp_high: 0,
        stat_15: 11,
        stat_17: 22,
        stat_19: 33,
        stat_1b: 44,
        stat_1d: 55,
        field_1f: 1200,
        life: 820,
        field_27: 640,
        mana: 310,
        field_2f: 500,
        attr_11_raw: 0,
        field_33: 0,
        map_x,
        map_y,
        state_flags: 0x0001,
        bag_silver: 100_000,
        storage_silver: 0,
        tong_name: "ThienDia".to_string(),
        tong_title: "BangChu".to_string(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: name.to_string(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0x1234,
    }))
}

fn login_tags_packet(npc_id: u32) -> ServerPacket {
    let split = |v: i32| -> (u16, u16) {
        let bits = v as u32;
        ((bits >> 16) as u16, (bits & 0xffff) as u16)
    };
    let (omax_hi, omax_lo) = split(185);
    let (omin_hi, omin_lo) = split(110);
    let (imax_hi, imax_lo) = split(340);
    let (imin_hi, imin_lo) = split(220);
    ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id,
        pairs: vec![
            // Equipped appearance
            (0x00, 101), // body
            (0x01, 102), // head
            (0x02, 103), // leg
            (0x03, 104), // horse
            (0x04, 105), // weapon
            // Outer / inner damage
            (0x24, omax_hi),
            (0x25, omax_lo),
            (0x26, omin_hi),
            (0x27, omin_lo),
            (0x28, imax_hi),
            (0x29, imax_lo),
            (0x2a, imin_hi),
            (0x2b, imin_lo),
            // Effective stats
            (0x34, 111),
            (0x35, 122),
            (0x36, 133),
            (0x37, 144),
            (0x38, 155),
            // Combat attributes
            (0x1a, 7),
            (0x3b, 7),
            (0x87, 101),
            (0x3d, 0x0c08),
            (0x3e, 34),
            (0x3f, 45),
            (0x86, 102),
            (0x3c, 0x0900),
            (0x82, 13),
            (0x84, 14),
            (0x83, 15),
            (0x85, 16),
            (0x1f, 17),
            (0x42, 18),
            (0x72, 19),
            (0x73, 20),
            (0x2c, 0x0e05),
        ],
    })
}

fn item_sync(item_id: u32, room: u8, x: u8, y: u8) -> ServerPacket {
    let key = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    ServerPacket::ItemSync(Box::new(S2cItemSync::new(
        item_id,
        key.genre,
        key.detail,
        key.particular,
        1,
        0,
        ItemGridCoord::new(room, x, y),
    )))
}

fn legacy_f3_text_attrs_rows(host: &ScreenHost, metrics: &FixedMetrics) -> Vec<Vec<UiTextCmd>> {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
        .expect("legacy F3 screen must be open");
    let wid = screen
        .tree
        .find("TextAttrs")
        .expect("legacy F3 must contain TextAttrs");
    let draw = host.draw_list(100, metrics);
    let mut rows: Vec<Vec<UiTextCmd>> = Vec::new();
    for cmd in draw.texts().filter(|cmd| cmd.widget == wid).cloned() {
        if let Some(last) = rows.last_mut() {
            if last[0].rect.y == cmd.rect.y {
                last.push(cmd);
                continue;
            }
        }
        rows.push(vec![cmd]);
    }
    rows
}

#[test]
fn map_change_preserves_f3_and_visual_gear_gates_detached_mps_and_clears_trade() {
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = build_host();

    let open_f3 = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        100,
        &metrics,
    );
    assert_eq!(open_f3.opened, Some(LEGACY_F3_FRAME_HASH));

    // Login: 0x22 (map 209), 0x23, 0x34 (gear + outer/inner damage + combat attrs + effective stats).
    feed_s2c(&mut host, &sync_world_packet(209, 10, 10));
    feed_s2c(
        &mut host,
        &player_sync_packet("ThanhLong", 10 * 512 + 128, 10 * 1024 + 256),
    );
    feed_s2c(&mut host, &login_tags_packet(LOCAL_PLAYER_ID));

    // Open trade and populate Room 5 / Room 6 before map transition.
    feed_s2c(&mut host, &item_sync(5001, ROOM_BAG, 0, 0));
    feed_s2c(
        &mut host,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(50, OTHER_PLAYER_ID)),
    );
    feed_s2c(&mut host, &item_sync(5002, ROOM_TRADE_SELF, 0, 0));
    feed_s2c(&mut host, &item_sync(6001, ROOM_TRADE_PARTNER, 1, 1));

    // Seed quest, chat, party, and guild state before map transition.
    feed_s2c(
        &mut host,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 0x0150,
            value: 42,
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelReceipt {
            status: 0,
            channel_id: 1,
            message: "KeepChat".to_string(),
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::TeamSync(S2cTeamSync::new(2, Vec::new())),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::NewTongHandler(S2cNewTongHandler::BaseInfo(Box::new(S2cTongBaseInfo {
            tong_name: "ThienDia".to_string(),
            duty_title: "BangChu".to_string(),
            tong_flag: 7,
            tong_figure: 0x00aa_bbcc,
            raw_metrics: [1, 10, 50, 2, 3, 9, 1000, 200],
        }))),
    );
    host.tick(100);

    let login_focus = {
        let cam = host.world_camera().expect("world camera must exist");
        (cam.focus_x, cam.focus_y)
    };
    assert_eq!(login_focus, (10 * 512 + 128, 10 * 1024 + 256));

    assert!(
        host.world_render_inputs()
            .expect("world attached")
            .local_pos_mps
            .is_some(),
        "bound player must expose local_pos_mps before map change"
    );
    {
        let session = host.world_session().expect("session");
        assert_eq!(session.trade_view().self_items.len(), 1);
        assert_eq!(session.quest_store().task_value(0x0150), 42);
        assert!(session
            .chat_view()
            .messages
            .iter()
            .any(|m| m.text == "KeepChat"));
        assert_eq!(session.party_view().role, PartyRoleState::Leader);
        assert!(matches!(
            session.guild_view(),
            GuildPanelView::MemberSummary {
                ref tong_name,
                level: Some(9),
                cash: Some(1000),
                personal_liveness: Some(200),
                ..
            } if tong_name == "ThienDia"
        ));
    }

    // Queue an outbound Trade packet alongside a non-Trade packet before 0x22.
    {
        let session = host.world_session_mut().expect("session");
        let _ = session.drain_outbound_packets();
        session
            .trade_lock()
            .expect("trade_lock must queue outbound Trade packet");
        assert!(session.request_stat_resync());
    }

    // Map transition: 0x22 x 2 (map 310), before 0x23 arrives.
    feed_s2c(&mut host, &sync_world_packet(310, 20, 20));
    feed_s2c(&mut host, &sync_world_packet(310, 20, 20));

    // (c) Detached local player must gate local_player_mps / local_player_visual_mps to None,
    // and queued outbound ClientPacket::Trade(_) packets must be purged on 0x22.
    assert!(
        host.world_render_inputs()
            .expect("world attached")
            .local_pos_mps
            .is_none(),
        "local_pos_mps must be None between 0x22 and 0x23 while region_slot is None"
    );
    {
        let drained = host
            .world_session_mut()
            .expect("session")
            .drain_outbound_packets();
        assert!(
            !drained
                .iter()
                .any(|pkt| matches!(pkt, ClientPacket::Trade(_))),
            "outbound ClientPacket::Trade(_) must be purged on 0x22"
        );
        assert!(
            !drained.is_empty(),
            "non-Trade outbound packets must remain queued across 0x22"
        );
    }

    host.tick(116);
    assert!(
        host.world_render_inputs()
            .expect("world attached")
            .local_pos_mps
            .is_none(),
        "local_pos_mps must remain None after tick before 0x23"
    );

    // Camera must focus on new-map subworld.center_region (20, 20) and NOT old-map coords.
    let detached_cam = host.world_camera().expect("world camera must exist");
    assert_eq!(
        host.world_map_runtime()
            .expect("map runtime")
            .active_map_id(),
        Some(310)
    );
    assert_eq!(detached_cam.focus_x, 20 * 512 + 256);
    assert_eq!(detached_cam.focus_y, 20 * 1024 + 512);
    assert_ne!((detached_cam.focus_x, detached_cam.focus_y), login_focus);

    // Minimap and world-map must not leak detached old-map local coordinates.
    let detached_draw = host.draw_list(116, &metrics);
    let has_solid_tint = |list: &jx2_ui::DrawList, tint: [u8; 4]| {
        list.items.iter().any(|item| {
            matches!(
                item,
                DrawItem::Quad(quad) if quad.key == SpriteKey::SOLID && quad.tint == tint
            )
        })
    };
    assert!(
        !has_solid_tint(&detached_draw, MINIMAP_PANEL_TINT),
        "minimap panel must not draw while local player is detached"
    );
    assert!(
        !has_solid_tint(&detached_draw, LOCAL_MARKER_TINT),
        "minimap local marker must not draw while local player is detached"
    );
    let open_map = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Tab,
            is_repeat: false,
        },
        117,
        &metrics,
    );
    assert!(open_map.consumed);
    let map_open_draw = host.draw_list(117, &metrics);
    assert!(
        map_open_draw.items.iter().any(|item| {
            matches!(
                item,
                DrawItem::Quad(quad)
                    if quad.key == SpriteKey::SOLID
                        && quad.widget == WORLD_MAP_DRAW_TAG
                        && quad.tint == WORLD_MAP_PANEL_TINT
            )
        }),
        "world map panel must render when opened between 0x22 and 0x23"
    );
    // wor_310 rect=5,5,25,25 covers old-map (5248, 10496), so marker absence proves region_slot gating.
    assert!(
        !has_solid_tint(&map_open_draw, LOCAL_MARKER_TINT),
        "world map must not draw stale local player marker while detached"
    );
    let close_map = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Tab,
            is_repeat: false,
        },
        118,
        &metrics,
    );
    assert!(close_map.consumed);

    // (d) Trade rooms clear on 0x22.
    {
        let session = host.world_session().expect("session");
        let trade = session.trade_view();
        assert_eq!(trade.stage, TradeStage::Idle);
        assert!(trade.self_items.is_empty());
        assert!(trade.partner_items.is_empty());
        let inv = session.inventory().expect("inventory");
        assert!(inv.item(5001).is_some(), "bag item must remain");
        assert!(inv.item(5002).is_none(), "self trade item must clear");
        assert!(inv.item(6001).is_none(), "partner trade item must clear");
        assert!(inv
            .room_view(ROOM_TRADE_SELF)
            .expect("ROOM_TRADE_SELF")
            .cells
            .iter()
            .all(Option::is_none));
        assert!(inv
            .room_view(ROOM_TRADE_PARTNER)
            .expect("ROOM_TRADE_PARTNER")
            .cells
            .iter()
            .all(Option::is_none));
    }

    // Complete map transition: 0x23 on map 310 WITHOUT re-sending 0x34.
    feed_s2c(
        &mut host,
        &player_sync_packet("ThanhLong", 20 * 512 + 200, 20 * 1024 + 300),
    );
    host.tick(132);

    assert!(
        host.world_render_inputs()
            .expect("world attached")
            .local_pos_mps
            .is_some(),
        "local_pos_mps must be Some after 0x23 re-attaches local player"
    );

    let reopen_map = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Tab,
            is_repeat: false,
        },
        133,
        &metrics,
    );
    assert!(reopen_map.consumed);
    let reattached_map_draw = host.draw_list(133, &metrics);
    assert!(
        reattached_map_draw.items.iter().any(|item| {
            matches!(
                item,
                DrawItem::Quad(quad)
                    if quad.key == SpriteKey::SOLID
                        && quad.widget == WORLD_MAP_DRAW_TAG
                        && quad.tint == LOCAL_MARKER_TINT
            )
        }),
        "world map must draw local player marker after 0x23 re-attaches"
    );
    let reclose_map = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Tab,
            is_repeat: false,
        },
        134,
        &metrics,
    );
    assert!(reclose_map.consumed);

    // (a) PlayerVisualRequest retains equipped gear (NOT Lv1 default),
    // and quest/chat/party/guild state persists across 0x22 -> 0x23.
    {
        let session = host.world_session().expect("session");
        assert_eq!(session.quest_store().task_value(0x0150), 42);
        assert!(session
            .chat_view()
            .messages
            .iter()
            .any(|m| m.text == "KeepChat"));
        assert_eq!(session.party_view().role, PartyRoleState::Leader);
        assert!(matches!(
            session.guild_view(),
            GuildPanelView::MemberSummary {
                ref tong_name,
                level: Some(9),
                cash: Some(1000),
                personal_liveness: Some(200),
                ..
            } if tong_name == "ThienDia"
        ));

        let world = &session.sim.world;
        let local_key = world.local_player.expect("local_player must remain bound");
        let local = world.get(local_key).expect("local entity must exist");
        let visual_req = PlayerVisualRequest::from_entity(local);
        assert_eq!(visual_req.equipment.ids.body, 101);
        assert_eq!(visual_req.equipment.ids.head, 102);
        assert_eq!(visual_req.equipment.ids.leg, 103);
        assert_eq!(visual_req.equipment.ids.horse, 104);
        assert_eq!(visual_req.equipment.ids.weapon, 105);
        assert_eq!(local.stat_sync.effective, [111, 122, 133, 144, 155]);
        assert_eq!(
            session
                .local_combat_attributes()
                .expect("combat attrs must remain")
                .fixed_damage,
            7
        );
    }

    // (b) F3 Ngoại công / Nội công render numeric ranges (NOT "-").
    let rows = legacy_f3_text_attrs_rows(&host, &metrics);
    assert!(rows[2][0].text.contains("Ngoại công"));
    assert_eq!(rows[2][1].text.as_ref(), "110-185");
    assert!(rows[3][0].text.contains("Nội công"));
    assert_eq!(rows[3][1].text.as_ref(), "220-340");
}
#[test]
fn kui_loading_state_advances_progress_cycles_tips_and_tracks_map_transition() {
    use jx2_screens::KUiLoadingState;

    // 1. Unit-check KUiLoadingState progress, clamping, and tip cycling.
    let mut state = KUiLoadingState {
        tips: vec!["Tip A".to_string(), "Tip B".to_string()],
        tip_interval_ms: 1000,
        processing_increase: 0.5,
        ..KUiLoadingState::default()
    };
    state.begin_map_transition(310, "Map310");
    assert!(state.active);
    assert_eq!(state.map_frame, 310);
    assert_eq!(state.processing_progress, 0.0);
    assert_eq!(state.loading_text, "Loading Map310...");
    assert_eq!(state.current_tip(), Some("Tip A"));

    state.tick(1000);
    assert!((state.processing_progress - 0.5).abs() < 1e-6);
    assert_eq!(state.current_tip(), Some("Tip B"));

    state.tick(2000);
    assert!((state.processing_progress - 1.0).abs() < 1e-6);
    assert_eq!(state.current_tip(), Some("Tip B"));

    state.complete();
    assert!(!state.active);

    // 2. Seam-check ScreenHost map transition (209 -> 310 via synthetic_map_transition_pak()).
    let mut host = build_host();
    feed_s2c(&mut host, &sync_world_packet(209, 10, 10));
    host.tick(16);

    feed_s2c(&mut host, &sync_world_packet(310, 20, 20));
    host.tick(16);

    assert_eq!(host.loading_state().map_frame, 310);
    assert!((host.loading_state().processing_progress - 1.0).abs() < 1e-6);
    assert!(!host.is_loading_screen_visible());
}
