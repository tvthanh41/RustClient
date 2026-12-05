use std::path::Path;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cSyncWorld};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, S2cChatChannel, ServerPacket};
use jx2_render::{IsometricCamera, RegionCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    build_overhead, NpcKind, OverheadDisplayOptions, OverheadTextKind, WorldSimulation,
    DEFAULT_CHAT_BUBBLE_TICKS, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const NEARBY_CHANNEL_ID: u32 = 1;
const WORLD_CHANNEL_ID: u32 = 2;

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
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

fn feed_s2c(session: &mut GameSession, pkt: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let frame = dispatcher
        .encode_s2c(pkt)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    assert!(
        session.feed_network_frame(&frame),
        "S2C packet must apply cleanly"
    );
}

fn setup_session() -> GameSession {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);

    feed_s2c(
        &mut session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 42,
            camp: 2,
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
            field_27: 0,
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 0,
            map_y: 0,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Kiếm Khách".to_string(),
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
    let _ = session.drain_outbound_packets();

    feed_s2c(
        &mut session,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Cận".to_string(),
            channel_id: NEARBY_CHANNEL_ID,
            cost: 0,
            flag: 0,
        }),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Thế giới".to_string(),
            channel_id: WORLD_CHANNEL_ID,
            cost: 1,
            flag: 0,
        }),
    );
    session
}

fn spawn_aoi_player(session: &mut GameSession, id: u32, name: &str) {
    feed_s2c(
        session,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id,
            position: PackedNpcPosition {
                mps_x: 64,
                mps_y: 64,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: 1,
            kind: NpcKind::Player.to_raw() as u8,
            series: 0,
            equipment: NpcNormalEquipRaw::default(),
            state_flags: 0,
            state_byte: 0,
            stats_3d_41: [0; 5],
            camp: 1,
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
            name: name.to_string(),
        })),
    );
}

#[test]
fn nearby_channel_creates_overhead_chat_bubble_suppresses_nameplate_and_expires_after_90_ticks() {
    let mut session = setup_session();
    let aoi_id = 2002;
    let aoi_name = "Lệnh Hồ Xung";
    spawn_aoi_player(&mut session, aoi_id, aoi_name);
    let aoi_key = session
        .sim
        .world
        .get_by_dw_id(aoi_id)
        .expect("AOI player must exist");
    let camera = IsometricCamera::new(800, 600);

    // Non-Nearby channel must never attach an overhead chat bubble.
    feed_s2c(
        &mut session,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: aoi_name.to_string(),
            channel_id: WORLD_CHANNEL_ID,
            message: "Thông báo thế giới".to_string(),
        }),
    );
    assert!(
        session
            .sim
            .world
            .get(aoi_key)
            .expect("entity")
            .chat_bubble
            .is_none(),
        "World channel message must not attach a chat bubble"
    );

    // Nearby channel message (with an item link tag) attaches a bubble and suppresses nameplate.
    feed_s2c(
        &mut session,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: aoi_name.to_string(),
            channel_id: NEARBY_CHANNEL_ID,
            message: "Bán <item=0,0,1>[Huyền Thiết Kiếm]</item>!".to_string(),
        }),
    );
    let entity = session.sim.world.get(aoi_key).expect("entity");
    let bubble_state = entity
        .chat_bubble
        .as_ref()
        .expect("Nearby message must attach EntityChatBubble");
    assert_eq!(bubble_state.text, "Bán [Huyền Thiết Kiếm]!");
    assert_eq!(bubble_state.duration_ticks, DEFAULT_CHAT_BUBBLE_TICKS);

    // 23 chars -> wraps into 20 + 3 (2 lines): width = (20 + 6) * 12 = 312, height = 13 * 2 + 6 = 32.
    let overlay_with_hp = build_overhead(
        &session.sim.world,
        aoi_key,
        &camera,
        &session.sim.palette,
        &OverheadDisplayOptions::default(),
    )
    .expect("overlay should be present");
    let projected = overlay_with_hp
        .chat_bubble
        .as_ref()
        .expect("ChatBubbleDescriptor must be projected");
    assert_eq!(
        projected.lines,
        vec!["Bán [Huyền Thiết Kiế".to_string(), "m]!".to_string()]
    );
    assert_eq!(projected.width_px, 312);
    assert_eq!(projected.height_px, 32);
    assert!(
        overlay_with_hp.lines.is_empty(),
        "normal nameplate lines must be suppressed while chat bubble is active"
    );

    // Even with HP bars disabled, build_overhead must still return Some with the chat bubble.
    let hp_off = OverheadDisplayOptions {
        show_player_life: false,
        show_all_life: false,
        ..OverheadDisplayOptions::default()
    };
    let overlay_no_hp = build_overhead(
        &session.sim.world,
        aoi_key,
        &camera,
        &session.sim.palette,
        &hp_off,
    )
    .expect("chat bubble must keep overlay non-None even when HP bar is off");
    assert!(overlay_no_hp.health_bar.is_none());
    assert!(overlay_no_hp.lines.is_empty());
    assert!(overlay_no_hp.chat_bubble.is_some());

    // After 89 ticks, bubble is still active and nameplate stays suppressed.
    session.sim.step_ticks(DEFAULT_CHAT_BUBBLE_TICKS - 1);
    let still_active = build_overhead(
        &session.sim.world,
        aoi_key,
        &camera,
        &session.sim.palette,
        &OverheadDisplayOptions::default(),
    )
    .expect("overlay at tick 89");
    assert!(still_active.chat_bubble.is_some());
    assert!(still_active.lines.is_empty());

    // On tick 90, activate_entity_once expires the bubble and nameplate text returns.
    session.sim.step_ticks(1);
    assert!(
        session
            .sim
            .world
            .get(aoi_key)
            .expect("entity")
            .chat_bubble
            .is_none(),
        "EntityChatBubble must expire at 90 ticks"
    );
    let after_expiry = build_overhead(
        &session.sim.world,
        aoi_key,
        &camera,
        &session.sim.palette,
        &OverheadDisplayOptions::default(),
    )
    .expect("overlay after expiry");
    assert!(after_expiry.chat_bubble.is_none());
    assert_eq!(after_expiry.lines.len(), 1);
    assert_eq!(after_expiry.lines[0].kind, OverheadTextKind::PrimaryName);
    assert_eq!(after_expiry.lines[0].text, aoi_name);
}

#[test]
fn nearby_channel_receipt_attaches_bubble_on_success_and_ignores_muted_status_1() {
    let mut session = setup_session();
    let local_key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");
    let camera = IsometricCamera::new(800, 600);

    // Status == 1 (FAILED/MUTED) must NOT attach a bubble.
    feed_s2c(
        &mut session,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelReceipt {
            status: 1,
            channel_id: NEARBY_CHANNEL_ID,
            message: "Bị khóa chat".to_string(),
        }),
    );
    assert!(
        session
            .sim
            .world
            .get(local_key)
            .expect("local player")
            .chat_bubble
            .is_none(),
        "ChannelReceipt with status == 1 must not attach a chat bubble"
    );

    // Status == 0 (succeeded) on Nearby attaches bubble to local player.
    feed_s2c(
        &mut session,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelReceipt {
            status: 0,
            channel_id: NEARBY_CHANNEL_ID,
            message: "Xin chào!".to_string(),
        }),
    );
    let overlay = build_overhead(
        &session.sim.world,
        local_key,
        &camera,
        &session.sim.palette,
        &OverheadDisplayOptions::default(),
    )
    .expect("local player overlay");
    let bubble = overlay
        .chat_bubble
        .as_ref()
        .expect("local player must get chat bubble on Nearby receipt");
    assert_eq!(bubble.lines, vec!["Xin chào!".to_string()]);
    assert_eq!(bubble.width_px, (9 + 6) * 12);
    assert_eq!(bubble.height_px, 13 + 6);
    assert!(overlay.lines.is_empty());
}
