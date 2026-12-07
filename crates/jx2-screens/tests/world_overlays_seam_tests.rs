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
use jx2_ui::{parse_layout, DawnUiShell, DrawItem, LayoutLoader, RectI, WidgetId};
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

fn is_overhead_tag(widget: WidgetId) -> bool {
    matches!(
        widget,
        QUEST_MARKER_DRAW_TAG
            | CHAT_BUBBLE_DRAW_TAG
            | HP_BAR_DRAW_TAG
            | NAMEPLATE_DRAW_TAG
            | STALL_BANNER_DRAW_TAG
            | COMBAT_FEEDBACK_DRAW_TAG
            | GROUND_OBJECT_LABEL_DRAW_TAG
            | HOVER_SELECT_RING_DRAW_TAG
    )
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

    // HP bar emitted (border/bg + filled rect for 50% life).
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
        let widget = match item {
            DrawItem::Quad(q) => q.widget,
            DrawItem::Text(t) => t.widget,
        };
        if is_overhead_tag(widget) {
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
