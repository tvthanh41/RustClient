use std::path::Path;
use std::sync::{Arc, OnceLock};

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::GameSession;
use jx2_protocol::npc::{
    NpcMinFlags, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcMinSync, S2cNpcNormalSync,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    ProtocolDispatcher, S2cChatChannel, S2cObjAddSync, S2cObjSyncPayload, S2cStallAdvSync,
    S2cSyncWorld, ServerPacket,
};
use jx2_render::{IsometricCamera, WorldMpsCoord};
use jx2_screens::host::{world_item_layouts, ScreenHost};
use jx2_screens::world_overlays::{
    CHAT_BUBBLE_DRAW_TAG, COMBAT_FEEDBACK_DRAW_TAG, GROUND_OBJECT_LABEL_DRAW_TAG,
    HOVER_SELECT_RING_DRAW_TAG, HP_BAR_DRAW_TAG, NAMEPLATE_DRAW_TAG, QUEST_MARKER_DRAW_TAG,
    STALL_BANNER_DRAW_TAG,
};
use jx2_screens::WorldHoverTarget;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{parse_layout, DawnUiShell, DrawItem, LayoutLoader, RectI};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    build_overhead_with_offset, NpcKind, NpcQuestMarker, RegionCoord, WorldSimulation,
    NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const LOCAL_PLAYER_ID: u32 = 1001;
const LOCAL_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const TEST_UI_HASH: u32 = 0x5A58_9005;

fn real_vfs() -> Arc<VirtualFileSystem> {
    static CACHED_VFS: OnceLock<Arc<VirtualFileSystem>> = OnceLock::new();
    Arc::clone(CACHED_VFS.get_or_init(|| {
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
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
        Arc::new(vfs)
    }))
}

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    let session = host.world_session_mut().expect("world session");
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly: {packet:?}"
    );
}

fn world_host(extra_window: Option<&[u8]>) -> ScreenHost {
    let vfs = real_vfs();
    let mut docs = world_item_layouts();
    if let Some(ini) = extra_window {
        docs.push(parse_layout(ini, TEST_UI_HASH));
    }
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    if extra_window.is_some() {
        assert!(shell.open(TEST_UI_HASH));
    }
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");

    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(3, 3).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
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
            field_27: 0,
            mana: 100,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: LOCAL_MPS.0,
            map_y: LOCAL_MPS.1,
            state_flags: 0x0001,
            bag_silver: 10_000,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "LocalHero".to_string(),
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
    host
}

#[allow(clippy::too_many_arguments)]
fn spawn_npc_or_player(
    host: &mut ScreenHost,
    id: u32,
    kind: NpcKind,
    mps: (i32, i32),
    life_percent: u8,
    name: &str,
    tong_name: &str,
    secondary_name: &str,
) {
    feed_s2c(
        host,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id,
            position: PackedNpcPosition {
                mps_x: mps.0 as u32,
                mps_y: mps.1 as u32,
                life_percent,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: 1,
            kind: kind.to_raw() as u8,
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
            tong_name: tong_name.to_string(),
            tong_title: String::new(),
            tong_figure: 0,
            tong_flag: 0,
            mount_aura_byte_c3: 0,
            mount_aura_flag_c4: 0,
            mount_aura_word_c5: 0,
            aux_c7: 0,
            secondary_name: secondary_name.to_string(),
            stall_name: String::new(),
            title: String::new(),
            name: name.to_string(),
        })),
    );
}

fn set_stall_state(host: &mut ScreenHost, id: u32, life_percent: u8, adv_title: &str) {
    feed_s2c(
        host,
        &ServerPacket::NpcMinSync(S2cNpcMinSync {
            id,
            life_percent,
            dir: 0,
            flags: NpcMinFlags {
                bit14: false,
                bit15: true,
                value3: 1,
                flag2: 2,
                camp_raw: 1,
                bit28: false,
                bit29: false,
                bit30: false,
            },
        }),
    );
    feed_s2c(
        host,
        &ServerPacket::StallAdvSync(S2cStallAdvSync::new(id, adv_title)),
    );
}

fn camera_at_local() -> IsometricCamera {
    IsometricCamera::with_focus(LOCAL_MPS.0, LOCAL_MPS.1, VIEWPORT.0, VIEWPORT.1)
}

fn left_down(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseDown {
        button: MouseButton::Left,
        logical: pos,
    }
}

fn mouse_move(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseMove {
        logical: pos,
        physical: (f64::from(pos.0), f64::from(pos.1)),
    }
}

#[test]
fn emits_hp_bar_nameplate_tong_stall_quest_chat_bubble_combat_feedback_and_hover() {
    let mut host = world_host(None);

    // 1. Stalling non-local player with 50% HP, name, tong, stall banner, and combat feedback.
    let seller_id = 2002;
    let seller_mps = (LOCAL_MPS.0 + 48, LOCAL_MPS.1);
    spawn_npc_or_player(
        &mut host,
        seller_id,
        NpcKind::Player,
        seller_mps,
        50,
        "LenhHoXung",
        "HoaSon",
        "KiemPhap",
    );
    set_stall_state(&mut host, seller_id, 50, "KiemPhap");

    // 2. Dialoger NPC with quest marker.
    let quest_npc_id = 2003;
    let quest_npc_mps = (LOCAL_MPS.0 - 64, LOCAL_MPS.1 + 16);
    spawn_npc_or_player(
        &mut host,
        quest_npc_id,
        NpcKind::Dialoger,
        quest_npc_mps,
        100,
        "SuPhu",
        "",
        "",
    );

    // 3. Nearby player with an active chat bubble.
    let speaker_id = 2004;
    let speaker_mps = (LOCAL_MPS.0, LOCAL_MPS.1 - 48);
    spawn_npc_or_player(
        &mut host,
        speaker_id,
        NpcKind::Player,
        speaker_mps,
        100,
        "NhamDoanhDoanh",
        "",
        "",
    );

    feed_s2c(
        &mut host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Cận".to_string(),
            channel_id: 1,
            cost: 0,
            flag: 0,
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: "NhamDoanhDoanh".to_string(),
            channel_id: 1,
            message: "Xin chao!".to_string(),
        }),
    );

    {
        let session = host.world_session_mut().expect("session");
        let tick = session.sim.world.current_tick;

        let seller_key = session
            .sim
            .world
            .get_by_dw_id(seller_id)
            .expect("seller entity");
        session
            .sim
            .world
            .get_mut(seller_key)
            .expect("seller mut")
            .overhead_feedback
            .push(125, 0, tick);
        session.sim.overhead_options.selected_target = Some(seller_key);

        let quest_key = session
            .sim
            .world
            .get_by_dw_id(quest_npc_id)
            .expect("quest npc");
        session
            .sim
            .world
            .get_mut(quest_key)
            .expect("quest npc mut")
            .quest_marker = Some(NpcQuestMarker::Accept);
    }

    // Advance one frame so `last_render_frame` is populated with overlays and combat_feedback.
    host.tick(100);
    let metrics = FixedMetrics { per_char: 7 };
    let list = host.draw_list(100, &metrics);

    // Selected entity ring emitted.
    let ring_quads = list
        .quads()
        .filter(|q| q.widget == HOVER_SELECT_RING_DRAW_TAG)
        .count();
    assert!(ring_quads >= 5, "selected entity must emit highlight ring");

    // HP bar emitted (borderless filled + empty remainder rects for 50% life).
    let hp_quads: Vec<_> = list
        .quads()
        .filter(|q| q.widget == HP_BAR_DRAW_TAG)
        .collect();
    assert!(
        hp_quads.iter().any(|q| q.dst.width == 25),
        "expected 50% HP bar fill quad of width 25px, got: {hp_quads:?}"
    );

    // Nameplate & Tong lines emitted.
    let name_texts: Vec<_> = list
        .texts()
        .filter(|t| t.widget == NAMEPLATE_DRAW_TAG)
        .map(|t| t.text.as_ref())
        .collect();
    assert!(
        name_texts.contains(&"LenhHoXung"),
        "expected primary name in {name_texts:?}"
    );
    assert!(
        name_texts.contains(&"HoaSon"),
        "expected tong name in {name_texts:?}"
    );

    // Stall banner box + text emitted.
    let stall_quads = list
        .quads()
        .filter(|q| q.widget == STALL_BANNER_DRAW_TAG)
        .count();
    let stall_texts: Vec<_> = list
        .texts()
        .filter(|t| t.widget == STALL_BANNER_DRAW_TAG)
        .map(|t| t.text.as_ref())
        .collect();
    assert_eq!(stall_quads, 5, "stall banner box = 1 bg + 4 border quads");
    assert_eq!(stall_texts, vec!["KiemPhap"]);

    // Quest marker emitted.
    let quest_texts: Vec<_> = list
        .texts()
        .filter(|t| t.widget == QUEST_MARKER_DRAW_TAG)
        .map(|t| t.text.as_ref())
        .collect();
    assert_eq!(quest_texts, vec!["!"]);

    // Chat bubble emitted.
    let bubble_quads = list
        .quads()
        .filter(|q| q.widget == CHAT_BUBBLE_DRAW_TAG)
        .count();
    let bubble_texts: Vec<_> = list
        .texts()
        .filter(|t| t.widget == CHAT_BUBBLE_DRAW_TAG)
        .map(|t| t.text.as_ref())
        .collect();
    assert_eq!(bubble_quads, 5);
    assert_eq!(bubble_texts, vec!["Xin chao!"]);

    // Combat feedback popup emitted.
    let feedback_texts: Vec<_> = list
        .texts()
        .filter(|t| t.widget == COMBAT_FEEDBACK_DRAW_TAG)
        .map(|t| t.text.as_ref())
        .collect();
    assert_eq!(feedback_texts, vec!["-125"]);
}

#[test]
fn drawn_stall_banner_rect_matches_stall_banner_hit_box_pixel_for_pixel() {
    let mut host = world_host(None);
    let seller_id = 3003;
    let seller_mps = (LOCAL_MPS.0 + 40, LOCAL_MPS.1 - 24);
    spawn_npc_or_player(
        &mut host,
        seller_id,
        NpcKind::Player,
        seller_mps,
        100,
        "ShopKeeper",
        "",
        "BanKiemQuy",
    );
    set_stall_state(&mut host, seller_id, 100, "BanKiemQuy");

    host.tick(100);
    let metrics = FixedMetrics { per_char: 7 };
    let list = host.draw_list(100, &metrics);

    let camera = camera_at_local();
    let session = host.world_session().expect("session");
    let seller_key = session
        .sim
        .world
        .get_by_dw_id(seller_id)
        .expect("seller key");
    let offset = session.reconciler.offset(seller_id);
    let overlay = build_overhead_with_offset(
        &session.sim.world,
        seller_key,
        &camera,
        &session.sim.palette,
        &session.sim.overhead_options,
        offset,
    )
    .expect("overlay");
    let hb = overlay.stall_banner_hit.expect("stall_banner_hit");
    let expected_rect = RectI::new(hb.left, hb.top, hb.right - hb.left, hb.bottom - hb.top);

    let banner_bg_quad = list
        .quads()
        .find(|q| q.widget == STALL_BANNER_DRAW_TAG)
        .expect("stall banner bg quad");
    let banner_text = list
        .texts()
        .find(|t| t.widget == STALL_BANNER_DRAW_TAG)
        .expect("stall banner text");

    assert_eq!(
        banner_bg_quad.dst, expected_rect,
        "drawn stall banner quad must match StallBannerHitBox pixel-for-pixel"
    );
    assert_eq!(
        banner_text.rect, expected_rect,
        "drawn stall banner text rect must match StallBannerHitBox pixel-for-pixel"
    );

    // Clicking the center of the drawn stall banner hits `pick_world_stall_banner`.
    let click_x = (banner_bg_quad.dst.x + banner_bg_quad.dst.width / 2) as f32;
    let click_y = (banner_bg_quad.dst.y + banner_bg_quad.dst.height / 2) as f32;
    let _ = host
        .world_session_mut()
        .expect("session")
        .drain_outbound_packets();
    let res = host.handle_input(&left_down((click_x, click_y)), 120, &metrics);
    assert!(
        res.consumed,
        "clicking center of drawn stall banner must be consumed by pick_world_stall_banner"
    );
}

#[test]
fn ground_object_label_emits_from_s2c_0x2c_and_highlights_on_hover() {
    let mut host = world_host(None);
    let money_obj_id = 5001;
    let item_obj_id = 5002;
    let money_mps = (LOCAL_MPS.0 + 32, LOCAL_MPS.1 + 16);
    let item_mps = (LOCAL_MPS.0 - 48, LOCAL_MPS.1 + 16);

    {
        let session = host.world_session_mut().expect("session");
        session.sim.world.ground_objects.register_data_kind(300, 3);
        session.sim.world.ground_objects.register_data_kind(200, 2);
    }

    feed_s2c(
        &mut host,
        &ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(S2cObjSyncPayload {
            obj_id: money_obj_id,
            data_id: 300,
            map_x: money_mps.0,
            map_y: money_mps.1,
            dir: 0,
            state: 0,
            param0: 0,
            param1: 0,
            color_or_flag: 0,
            sound_flag: false,
            have_name: true,
            raw_name: b"100 Luong".to_vec(),
        }))),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(S2cObjSyncPayload {
            obj_id: item_obj_id,
            data_id: 200,
            map_x: item_mps.0,
            map_y: item_mps.1,
            dir: 0,
            state: 0,
            param0: 0,
            param1: 0,
            color_or_flag: 0,
            sound_flag: false,
            have_name: true,
            raw_name: b"Huyet Hoan".to_vec(),
        }))),
    );

    host.tick(100);
    let metrics = FixedMetrics { per_char: 7 };
    let list_idle = host.draw_list(100, &metrics);

    let money_idle = list_idle
        .texts()
        .find(|t| t.widget == GROUND_OBJECT_LABEL_DRAW_TAG && t.text.as_ref() == "100 Luong")
        .expect("money label emitted");
    let item_idle = list_idle
        .texts()
        .find(|t| t.widget == GROUND_OBJECT_LABEL_DRAW_TAG && t.text.as_ref() == "Huyet Hoan")
        .expect("item label emitted");
    assert_eq!(money_idle.color, [245, 205, 80]);
    assert_eq!(item_idle.color, [255, 240, 170]);

    // Hover over the money drop via MouseMove.
    let camera = camera_at_local();
    let screen = camera.world_to_screen(WorldMpsCoord::new(money_mps.0, money_mps.1, 0));
    let _ = host.handle_input(&mouse_move((screen.x, screen.y)), 110, &metrics);
    assert_eq!(
        host.hovered_world_target(),
        Some(WorldHoverTarget::GroundObject(money_obj_id))
    );

    let list_hovered = host.draw_list(110, &metrics);
    let money_hovered = list_hovered
        .texts()
        .find(|t| t.widget == GROUND_OBJECT_LABEL_DRAW_TAG && t.text.as_ref() == "100 Luong")
        .expect("hovered money label emitted");
    assert!(
        money_hovered.color[0] >= money_idle.color[0]
            && money_hovered.color[1] > money_idle.color[1]
            && money_hovered.color[2] > money_idle.color[2],
        "hovered ground object label must brighten: idle={:?}, hovered={:?}",
        money_idle.color,
        money_hovered.color
    );
}

#[test]
fn overhead_commands_precede_2d_hud_commands_in_draw_list() {
    let extra_ui = br"
[Main]
._WndType=WndWindow
Left=20
Top=20
Width=180
Height=90

[Title]
._Parent=Main
._WndType=WndText
Left=8
Top=8
Width=140
Height=16
$Text=HUD Panel
Color=255,255,255
";
    let mut host = world_host(Some(extra_ui));
    spawn_npc_or_player(
        &mut host,
        4001,
        NpcKind::Player,
        (LOCAL_MPS.0 + 32, LOCAL_MPS.1),
        75,
        "WorldPeer",
        "VoDang",
        "",
    );
    host.tick(100);

    let metrics = FixedMetrics { per_char: 7 };
    let list = host.draw_list(100, &metrics);

    let mut max_overhead_idx: Option<usize> = None;
    let mut min_hud_idx: Option<usize> = None;
    for (idx, item) in list.items.iter().enumerate() {
        let widget = item.widget();
        if jx2_screens::is_world_overlay_widget(widget) {
            max_overhead_idx = Some(idx);
        } else if min_hud_idx.is_none() {
            min_hud_idx = Some(idx);
        }
    }

    let max_overhead = max_overhead_idx.expect("expected overhead items in draw_list");
    let min_hud = min_hud_idx.expect("expected 2D HUD items in draw_list");
    assert!(
        max_overhead < min_hud,
        "all overhead commands (last idx {max_overhead}) must precede 2D HUD commands (first idx {min_hud})"
    );
}

#[test]
fn screen_host_toggles_and_draws_gather_progress_during_mount_channel() {
    use jx2_item::{default_profile_rooms, EquipmentSlot, ItemKey, ROOM_EQUIP};
    use jx2_protocol::item::{ItemGridCoord, S2cItemSync};
    use jx2_protocol::npc::S2cNpcTagValueSync;
    use jx2_screens::host::{
        bind_legacy_gather_progress_widgets, prepare_legacy_gather_progress_layout,
        LEGACY_GATHER_PROGRESS_HASH,
    };
    use jx2_ui::{SpriteKey, WidgetFlags};

    let gather_ini = br"
[Main]
._WndType=WndWindow
Left=280
Top=420
Width=240
Height=40

[ProgressBar]
._Parent=Main
._WndType=WndImage
Left=10
Top=8
Width=200
Height=12
ShadowColor=0,0,0
ShadowColorAlpha=128

[TxtDiscrib]
._Parent=Main
._WndType=WndWindow
Left=10
Top=22
Width=200
Height=16
Font=12
Color=255,255,255
";

    let vfs = real_vfs();
    let mut docs = world_item_layouts();
    let mut gather_doc = parse_layout(gather_ini, LEGACY_GATHER_PROGRESS_HASH);
    prepare_legacy_gather_progress_layout(&mut gather_doc);
    docs.push(gather_doc);

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open_full(LEGACY_GATHER_PROGRESS_HASH, false, false));
    {
        let screen = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_GATHER_PROGRESS_HASH)
            .expect("gather progress screen");
        bind_legacy_gather_progress_widgets(screen);
    }

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let mut session = GameSession::new(sim);
    let rooms = default_profile_rooms();
    session
        .configure_items(&vfs, &rooms, &[EquipmentSlot::new(0xa)])
        .expect("configure_items");

    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");

    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(3, 3).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_PLAYER_ID,
            sex: u8::from(RoleSex::Male),
            figure: 0,
            level: 10,
            camp: 1,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 10,
            stat_17: 10,
            stat_19: 10,
            stat_1b: 10,
            stat_1d: 10,
            field_1f: 100,
            life: 100,
            field_27: 100,
            mana: 100,
            field_2f: 0,
            attr_11_raw: 0,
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
            name: "Hero".to_string(),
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

    let horse = {
        let catalog = host
            .world_session()
            .unwrap()
            .item_catalog()
            .expect("item_catalog");
        (1..=100u16)
            .map(|particular| ItemKey {
                genre: 0,
                detail: 105,
                particular,
            })
            .find(|&key| catalog.get(key).is_some())
            .expect("horse item")
    };
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9001,
            horse.genre,
            horse.detail,
            horse.particular,
            1,
            0,
            ItemGridCoord::new(ROOM_EQUIP, 0, 0xa),
        ))),
    );

    // Initially hidden.
    host.tick(100);
    let metrics = FixedMetrics { per_char: 7 };
    let hidden_list = host.draw_list(100, &metrics);
    assert!(
        !hidden_list
            .texts()
            .any(|t| t.text.as_ref().starts_with("Thú cưỡi(")),
        "KUiGatherProgress must stay hidden when mount channel is inactive"
    );

    // Start 90-tick field mount channel -> tick -> visible with "Thú cưỡi(0%)" + ProgressBar mask.
    assert_eq!(host.world_session_mut().unwrap().toggle_mount(), Some(true));
    host.tick(116);
    let gather_screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_GATHER_PROGRESS_HASH)
        .expect("gather progress screen");
    assert!(
        !gather_screen
            .tree
            .widget(gather_screen.root)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN),
        "KUiGatherProgress must unhide during active mount channel"
    );
    let bar_id = gather_screen.tree.find("ProgressBar").expect("ProgressBar");
    let txt_id = gather_screen.tree.find("TxtDiscrib").expect("TxtDiscrib");

    let active_list = host.draw_list(116, &metrics);
    assert!(
        active_list
            .texts()
            .any(|t| t.widget == txt_id && t.text.as_ref() == "Thú cưỡi(0%)"),
        "expected 'Thú cưỡi(0%)' text in draw_list"
    );
    let initial_mask = active_list
        .quads()
        .find(|q| q.widget == bar_id && q.key == SpriteKey::SOLID)
        .expect("expected initial ProgressBar mask quad in draw_list");
    assert_eq!(initial_mask.dst.width, 200);

    // Advance 45 simulated 18 TPS ticks through ScreenHost::tick -> update_simulated -> draw_list.
    let mut now_ms = 116u32;
    for _ in 0..45 {
        now_ms += 56;
        host.tick(now_ms);
    }
    let mid_list = host.draw_list(now_ms, &metrics);
    assert!(
        mid_list
            .texts()
            .any(|t| t.widget == txt_id && t.text.as_ref() == "Thú cưỡi(50%)"),
        "expected 'Thú cưỡi(50%)' text after 45 ticks"
    );
    let mid_mask = mid_list
        .quads()
        .find(|q| q.widget == bar_id && q.key == SpriteKey::SOLID)
        .expect("expected midpoint ProgressBar mask quad in draw_list");
    assert_eq!(mid_mask.dst.width, 100);

    // Advance remaining 45 ticks to complete the 90-tick mount channel and hide KUiGatherProgress.
    for _ in 0..45 {
        now_ms += 56;
        host.tick(now_ms);
    }
    assert_eq!(host.world_session().unwrap().gather_progress(), None);
    let gather_screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_GATHER_PROGRESS_HASH)
        .expect("gather progress screen");
    assert!(gather_screen
        .tree
        .widget(gather_screen.root)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
    let completed_list = host.draw_list(now_ms, &metrics);
    assert!(
        !completed_list
            .texts()
            .any(|t| t.text.as_ref().starts_with("Thú cưỡi(")),
        "expected KUiGatherProgress text gone after 90-tick completion"
    );

    // S2C 0x34 tag 0x1e clears mount channel and hides KUiGatherProgress again.
    assert_eq!(host.world_session_mut().unwrap().toggle_mount(), Some(true));
    now_ms += 16;
    host.tick(now_ms);
    assert!(host.world_session().unwrap().gather_progress().is_some());
    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x1e, 0x0009)],
        }),
    );
    now_ms += 16;
    host.tick(now_ms);
    let gather_screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_GATHER_PROGRESS_HASH)
        .expect("gather progress screen");
    assert!(gather_screen
        .tree
        .widget(gather_screen.root)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));

    // Disconnect clears active mount channel and hides KUiGatherProgress.
    assert_eq!(
        host.world_session_mut().unwrap().toggle_mount(),
        Some(false)
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(host.world_session().unwrap().gather_progress().is_some());
    host.disconnect_active_sessions();
    assert_eq!(host.world_session().unwrap().gather_progress(), None);
    now_ms += 16;
    host.tick(now_ms);
    let gather_screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_GATHER_PROGRESS_HASH)
        .expect("gather progress screen");
    assert!(gather_screen
        .tree
        .widget(gather_screen.root)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
    let disconnected_list = host.draw_list(now_ms, &metrics);
    assert!(
        !disconnected_list
            .texts()
            .any(|t| t.text.as_ref().starts_with("Thú cưỡi(")),
        "expected KUiGatherProgress hidden after disconnect"
    );
}

#[test]
fn overhead_overlays_batch_20_entities_into_minimal_scissor_source_passes() {
    let mut host = world_host(None);
    let viewport_rect = RectI::new(0, 0, VIEWPORT.0 as i32, VIEWPORT.1 as i32);

    // Spawn 20 visible entities around the local player with HP bars, nameplates, and combat feedback.
    let entity_count = 20u32;
    for i in 0..entity_count {
        let id = 6000 + i;
        let col = (i % 5) as i32 - 2;
        let row = (i / 5) as i32 - 2;
        let mps = (LOCAL_MPS.0 + col * 32, LOCAL_MPS.1 + row * 32);
        spawn_npc_or_player(
            &mut host,
            id,
            NpcKind::Player,
            mps,
            60,
            &format!("BatchHero{i}"),
            &format!("Tong{i}"),
            "",
        );
    }

    // Add 1 stalling entity and 1 entity with a chat bubble to verify clipped boxes stay tight and trailing.
    let stall_id = 6100;
    spawn_npc_or_player(
        &mut host,
        stall_id,
        NpcKind::Player,
        (LOCAL_MPS.0 + 48, LOCAL_MPS.1 + 48),
        100,
        "ClippedStall",
        "",
        "StallClip",
    );
    set_stall_state(&mut host, stall_id, 100, "StallClip");

    let speaker_id = 6101;
    spawn_npc_or_player(
        &mut host,
        speaker_id,
        NpcKind::Player,
        (LOCAL_MPS.0 - 48, LOCAL_MPS.1 - 48),
        100,
        "ClippedSpeaker",
        "",
        "",
    );
    feed_s2c(
        &mut host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Cận".to_string(),
            channel_id: 1,
            cost: 0,
            flag: 0,
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: "ClippedSpeaker".to_string(),
            channel_id: 1,
            message: "Clipped bubble text".to_string(),
        }),
    );

    // Add 5 ground object labels.
    {
        let session = host.world_session_mut().expect("session");
        session.sim.world.ground_objects.register_data_kind(300, 3);
        session.sim.world.ground_objects.register_data_kind(200, 2);
    }
    for i in 0..5u32 {
        feed_s2c(
            &mut host,
            &ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(S2cObjSyncPayload {
                obj_id: 7000 + i,
                data_id: if i % 2 == 0 { 300 } else { 200 },
                map_x: LOCAL_MPS.0 + (i as i32 - 2) * 24,
                map_y: LOCAL_MPS.1 + 24,
                dir: 0,
                state: 0,
                param0: 0,
                param1: 0,
                color_or_flag: 0,
                sound_flag: false,
                have_name: true,
                raw_name: format!("DropItem{i}").into_bytes(),
            }))),
        );
    }

    // Attach combat feedback to all 20 entities, plus a selection ring and a quest marker.
    {
        let session = host.world_session_mut().expect("session");
        let tick = session.sim.world.current_tick;
        for i in 0..entity_count {
            let key = session
                .sim
                .world
                .get_by_dw_id(6000 + i)
                .expect("batch entity");
            let entity = session.sim.world.get_mut(key).expect("batch entity mut");
            entity.life_percent = 60;
            entity.overhead_feedback.push(100 + i as i32, 0, tick);
            if i == 0 {
                entity.quest_marker = Some(NpcQuestMarker::Accept);
            }
            if i == 1 {
                session.sim.overhead_options.selected_target = Some(key);
            }
        }
    }

    host.tick(100);
    let metrics = FixedMetrics { per_char: 7 };
    let list = host.draw_list(100, &metrics);

    let overhead_items: Vec<&DrawItem> = list
        .items
        .iter()
        .filter(|item| jx2_screens::is_world_overlay_widget(item.widget()))
        .collect();
    assert!(
        !overhead_items.is_empty(),
        "expected world overhead items in draw_list"
    );

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum BatchSource {
        SpriteAtlas,
        GlyphAtlas,
        Other,
    }

    let item_key = |item: &DrawItem| -> (RectI, BatchSource) {
        match item {
            DrawItem::Quad(q) => (q.scissor, BatchSource::SpriteAtlas),
            DrawItem::Text(t) => (t.scissor, BatchSource::GlyphAtlas),
            DrawItem::ExternalQuad { scissor, .. } => (*scissor, BatchSource::Other),
            DrawItem::CooldownSweep(s) => (s.scissor, BatchSource::Other),
        }
    };

    let is_clipped_widget = |w| matches!(w, STALL_BANNER_DRAW_TAG | CHAT_BUBBLE_DRAW_TAG);

    // All unclipped items must precede any tight-scissored stall banner / chat bubble.
    let max_unclipped_idx = overhead_items
        .iter()
        .rposition(|item| !is_clipped_widget(item.widget()))
        .expect("unclipped overhead items");
    let min_clipped_idx = overhead_items
        .iter()
        .position(|item| is_clipped_widget(item.widget()))
        .expect("clipped overhead items");
    assert!(
        max_unclipped_idx < min_clipped_idx,
        "all unclipped overhead items (last idx {max_unclipped_idx}) must precede clipped banners/bubbles (first idx {min_clipped_idx})"
    );

    // Count consecutive (scissor, source) batches across all unclipped overhead items.
    let unclipped = &overhead_items[..=max_unclipped_idx];
    let mut batches: Vec<(RectI, BatchSource)> = Vec::new();
    let mut hp_quad_count = 0usize;
    let mut nameplate_text_count = 0usize;
    let mut ground_label_text_count = 0usize;
    let mut feedback_text_count = 0usize;

    for item in unclipped {
        let key = item_key(item);
        assert_eq!(
            key.0,
            viewport_rect,
            "unclipped overhead item {:?} must use shared viewport_rect scissor",
            item.widget()
        );
        if batches.last().copied() != Some(key) {
            batches.push(key);
        }
        match item {
            DrawItem::Quad(q) if q.widget == HP_BAR_DRAW_TAG => hp_quad_count += 1,
            DrawItem::Text(t) if t.widget == NAMEPLATE_DRAW_TAG => nameplate_text_count += 1,
            DrawItem::Text(t) if t.widget == GROUND_OBJECT_LABEL_DRAW_TAG => {
                ground_label_text_count += 1;
            }
            DrawItem::Text(t) if t.widget == COMBAT_FEEDBACK_DRAW_TAG => {
                feedback_text_count += 1;
            }
            _ => {}
        }
    }

    assert!(
        hp_quad_count >= entity_count as usize * 2,
        "expected HP bar quads for all 20 entities, got {hp_quad_count}"
    );
    assert!(
        nameplate_text_count >= entity_count as usize * 2,
        "expected name + tong texts for all 20 entities, got {nameplate_text_count}"
    );
    assert_eq!(
        ground_label_text_count, 5,
        "expected all 5 ground labels emitted"
    );
    assert_eq!(
        feedback_text_count, entity_count as usize,
        "expected combat feedback for all 20 entities"
    );
    assert!(
        batches.len() <= 4,
        "expected <= 4 consecutive (scissor, source) batches for unclipped overhead items, got {} ({batches:?})",
        batches.len()
    );
    assert_eq!(
        batches,
        vec![
            (viewport_rect, BatchSource::SpriteAtlas),
            (viewport_rect, BatchSource::GlyphAtlas),
        ],
        "expected Pass 1 (SpriteAtlas) followed by Pass 2 (GlyphAtlas)"
    );

    // Clipped stall banners and chat bubbles must retain per-box tight scissors.
    let clipped = &overhead_items[min_clipped_idx..];
    assert!(
        clipped
            .iter()
            .any(|item| item.widget() == STALL_BANNER_DRAW_TAG),
        "expected stall banner in clipped tail"
    );
    assert!(
        clipped
            .iter()
            .any(|item| item.widget() == CHAT_BUBBLE_DRAW_TAG),
        "expected chat bubble in clipped tail"
    );
    for item in clipped {
        let (scissor, _) = item_key(item);
        assert_ne!(
            scissor,
            viewport_rect,
            "clipped overlay {:?} must retain tight box scissor rather than viewport_rect",
            item.widget()
        );
    }
}

#[test]
fn partial_overlays_survive_zoom_and_offset() {
    use jx2_nav::{ReconcileEvent, ReconcileKind};
    use jx2_screens::world_overlays::emit_world_overhead_overlays;
    use jx2_ui::DrawList;
    use jx2_world::RenderFrame;

    let mut host = world_host(None);
    let metrics = FixedMetrics { per_char: 7 };

    // 1. Top-edge selected entity: head/nameplate is above y=0, but foot selection ring is visible inside [0, 600].
    // With default zoom=6000 (scale=10/9), center_y=300, LOOKAT_Y_OFFSET=80:
    // foot.y = 300 + ((y - (LOCAL_MPS.1 - 80)) * 0.5) * (10/9).
    // dy = -600 -> dy_cam = -520 -> foot.y = 11.1 (ring [6..16] visible!), stature_offset = 130 -> head.y = -113.9 (above y=0!).
    let top_ring_id = 3001;
    let top_ring_mps = (LOCAL_MPS.0 - 80, LOCAL_MPS.1 - 600);
    spawn_npc_or_player(
        &mut host,
        top_ring_id,
        NpcKind::Player,
        top_ring_mps,
        100,
        "TopEdgeRing",
        "",
        "",
    );

    // 2. Bottom-edge entity: foot is below y=600, but head HP bar + nameplate poke into [0, 600].
    // dy = +620 -> foot.y = 650 (below viewport at 1.0x!), stature_offset = 130 -> head.y = 537.5 (HP bar + name visible!).
    let bottom_hp_id = 3002;
    let bottom_hp_mps = (LOCAL_MPS.0 + 40, LOCAL_MPS.1 + 620);
    spawn_npc_or_player(
        &mut host,
        bottom_hp_id,
        NpcKind::Player,
        bottom_hp_mps,
        75,
        "BottomEdgeHero",
        "",
        "",
    );

    // 3. Right-edge speaker: foot.x is past x=800, but its wide chat bubble extends left into [0, 800].
    // dx = +460 -> foot.x = 400 + 460 = 860 (past right edge!), bubble half-width = 156 -> left edge 704 (visible!).
    let right_bubble_id = 3003;
    let right_bubble_mps = (LOCAL_MPS.0 + 460, LOCAL_MPS.1);
    spawn_npc_or_player(
        &mut host,
        right_bubble_id,
        NpcKind::Player,
        right_bubble_mps,
        100,
        "RightSpeaker",
        "",
        "",
    );

    // 4. Left-edge entity pulled from outside the left edge into visibility by a positive X reconciliation offset.
    // Authoritative dx = -470 -> screen.x = -70; offset +90 -> visual screen.x = +20 (nameplate visible!).
    let offset_name_id = 3004;
    let offset_name_mps = (LOCAL_MPS.0 - 470, LOCAL_MPS.1 + 40);
    spawn_npc_or_player(
        &mut host,
        offset_name_id,
        NpcKind::Dialoger,
        offset_name_mps,
        100,
        "OffsetEdgeLabel",
        "",
        "",
    );

    // 5. Far-offscreen entity (same active window, >1000px outside viewport) must be culled.
    let far_id = 3005;
    let far_mps = (4 * 512 + 480, LOCAL_MPS.1);
    spawn_npc_or_player(
        &mut host,
        far_id,
        NpcKind::Dialoger,
        far_mps,
        100,
        "FarOffscreenLabel",
        "",
        "",
    );

    feed_s2c(
        &mut host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Cận".to_string(),
            channel_id: 1,
            cost: 0,
            flag: 0,
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: "RightSpeaker".to_string(),
            channel_id: 1,
            message: "Xin chao tu mep phai man hinh!".to_string(),
        }),
    );

    {
        let session = host.world_session_mut().expect("session");
        for id in [top_ring_id, bottom_hp_id, right_bubble_id, offset_name_id] {
            let key = session.sim.world.get_by_dw_id(id).expect("entity key");
            session.sim.world.get_mut(key).unwrap().stature_offset = 130;
        }
        let top_key = session
            .sim
            .world
            .get_by_dw_id(top_ring_id)
            .expect("top ring entity");
        session.sim.overhead_options.selected_target = Some(top_key);
        session.reconciler.apply_event(ReconcileEvent {
            dw_id: offset_name_id,
            kind: ReconcileKind::SmoothDrift,
            old_mps: (offset_name_mps.0 + 90, offset_name_mps.1),
            new_mps: offset_name_mps,
        });
    }

    // Verify default zoom (1.0x) through the full `ScreenHost::tick -> collect_render_frame_into -> draw_list` path.
    host.tick(16);
    let list_1x = host.draw_list(16, &metrics);
    let frame_1x = host.last_render_frame().expect("last_render_frame");
    assert!(
        !frame_1x.overlays.iter().any(|o| o.entity_id == far_id),
        "far-offscreen entity must be culled before build_overhead_with_offset"
    );
    assert!(
        list_1x
            .quads()
            .any(|q| q.widget == HOVER_SELECT_RING_DRAW_TAG),
        "top-edge selected entity must emit foot selection ring at 1.0x zoom"
    );
    let bottom_hp_1x = frame_1x
        .overlays
        .iter()
        .find(|o| o.entity_id == bottom_hp_id)
        .and_then(|o| o.health_bar)
        .expect("bottom-edge entity must retain health_bar in frame_1x");
    assert!(
        bottom_hp_1x.screen.y > 500.0,
        "bottom-edge HP bar should project into the bottom viewport band at 1.0x zoom, got y={}",
        bottom_hp_1x.screen.y
    );
    assert!(
        list_1x.quads().any(|q| {
            q.widget == HP_BAR_DRAW_TAG
                && q.dst.y > 500
                && (q.dst.y as f32 - bottom_hp_1x.screen.y).abs() <= 20.0
        }),
        "bottom-edge entity must emit HP bar quad in its bottom-edge band at 1.0x zoom (expected near y={})",
        bottom_hp_1x.screen.y
    );
    let names_1x: Vec<&str> = list_1x
        .texts()
        .filter(|t| t.widget == NAMEPLATE_DRAW_TAG)
        .map(|t| t.text.as_ref())
        .collect();
    assert!(
        names_1x.contains(&"BottomEdgeHero"),
        "bottom-edge nameplate must survive culling at 1.0x zoom, got {names_1x:?}"
    );
    assert!(
        names_1x.contains(&"OffsetEdgeLabel"),
        "reconciliation-offset nameplate must survive culling at 1.0x zoom, got {names_1x:?}"
    );
    assert!(
        list_1x.quads().any(|q| q.widget == CHAT_BUBBLE_DRAW_TAG),
        "right-edge chat bubble must survive culling at 1.0x zoom"
    );

    // Verify zoomed-in (zoom = 8200, scale = 1.6x) with `collect_render_frame_into` reusing a `RenderFrame`
    // and checking edge overlays via `emit_world_overhead_overlays`.
    let mut cam_zoomed = camera_at_local();
    cam_zoomed.zoom = 8200; // scale = (8200 - 1000) / 4500 = 1.6
    let mut reused_frame = RenderFrame::default();
    let session = host.world_session_mut().expect("session");
    // Place bottom-edge entity so its foot is below y=600 at 1.6x zoom while its head HP bar & nameplate
    // remain inside [0, 600], and right-edge speaker so its bubble overlaps x=800 at 1.6x zoom.
    let z_bottom_mps = (LOCAL_MPS.0 + 20, LOCAL_MPS.1 + 420);
    let z_right_mps = (LOCAL_MPS.0 + 290, LOCAL_MPS.1);
    {
        let b_key = session.sim.world.get_by_dw_id(bottom_hp_id).unwrap();
        let b_ent = session.sim.world.get_mut(b_key).unwrap();
        b_ent.spatial = jx2_world::mps_to_map(jx2_render::WorldMpsCoord::new(
            z_bottom_mps.0,
            z_bottom_mps.1,
            0,
        ));
        let r_key = session.sim.world.get_by_dw_id(right_bubble_id).unwrap();
        let r_ent = session.sim.world.get_mut(r_key).unwrap();
        r_ent.spatial = jx2_world::mps_to_map(jx2_render::WorldMpsCoord::new(
            z_right_mps.0,
            z_right_mps.1,
            0,
        ));
        // Re-apply fresh reconciliation offset for left-edge entity at 1.6x zoom:
        // visual screen.x = 400 + (-270 + 30) * 1.6 = 16 (inside viewport), auth screen.x = -32.
        let o_key = session.sim.world.get_by_dw_id(offset_name_id).unwrap();
        let z_offset_mps = (LOCAL_MPS.0 - 270, LOCAL_MPS.1);
        session.sim.world.get_mut(o_key).unwrap().spatial = jx2_world::mps_to_map(
            jx2_render::WorldMpsCoord::new(z_offset_mps.0, z_offset_mps.1, 0),
        );
        session.reconciler.remove_entity(offset_name_id);
        session.reconciler.apply_event(ReconcileEvent {
            dw_id: offset_name_id,
            kind: ReconcileKind::SmoothDrift,
            old_mps: (z_offset_mps.0 + 30, z_offset_mps.1),
            new_mps: z_offset_mps,
        });
    }
    session.collect_render_frame_into(&cam_zoomed, 16.0, &mut reused_frame);

    assert!(
        !reused_frame.overlays.iter().any(|o| o.entity_id == far_id),
        "far-offscreen entity must stay culled at 1.6x zoom"
    );
    let mut zoomed_list = DrawList::default();
    emit_world_overhead_overlays(
        &mut zoomed_list,
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        &cam_zoomed,
        session,
        Some(&reused_frame),
        None,
    );
    let bottom_hp_zoomed = reused_frame
        .overlays
        .iter()
        .find(|o| o.entity_id == bottom_hp_id)
        .and_then(|o| o.health_bar)
        .expect("bottom-edge entity must retain health_bar at 1.6x zoom");
    assert!(
        bottom_hp_zoomed.screen.y > 500.0,
        "bottom-edge HP bar should project into the bottom viewport band at 1.6x zoom, got y={}",
        bottom_hp_zoomed.screen.y
    );
    assert!(
        zoomed_list.quads().any(|q| {
            q.widget == HP_BAR_DRAW_TAG
                && q.dst.y > 500
                && (q.dst.y as f32 - bottom_hp_zoomed.screen.y).abs() <= 20.0
        }),
        "bottom-edge HP bar quad must survive 1.6x zoom in its bottom-edge band (expected near y={})",
        bottom_hp_zoomed.screen.y
    );
    let zoomed_names: Vec<&str> = zoomed_list
        .texts()
        .filter(|t| t.widget == NAMEPLATE_DRAW_TAG)
        .map(|t| t.text.as_ref())
        .collect();
    assert!(
        zoomed_names.contains(&"BottomEdgeHero"),
        "bottom-edge nameplate must survive 1.6x zoom, got {zoomed_names:?}"
    );
    assert!(
        zoomed_names.contains(&"OffsetEdgeLabel"),
        "reconciliation-offset nameplate must survive 1.6x zoom, got {zoomed_names:?}"
    );
    assert!(
        zoomed_list
            .quads()
            .any(|q| q.widget == CHAT_BUBBLE_DRAW_TAG),
        "right-edge chat bubble must survive 1.6x zoom"
    );
}
