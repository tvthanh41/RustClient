use std::path::Path;
use std::sync::{Arc, OnceLock};

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{PacketWriter, ProtocolDispatcher, S2cSyncWorld, S2cTeamSync, ServerPacket};
use jx2_screens::host::{
    world_item_layouts, ScreenHost, LEGACY_CHAT_PANEL_HASH, LEGACY_PARTY_HUD_HASH,
    PARTY_HUD_TOOLTIP_DRAW_TAG,
};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutLoader, RectI, SpriteKey, UiQuad,
    UiTextCmd, WidgetFlags, WidgetId,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{EntityKey, NpcKind, RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use winit::event::ElementState;
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const CHAT_PANEL_HASH: u32 = 0x4A58_350C;
const CHAT_INPUT_NAME: &str = "ChatInputEdit";
const VIEWPORT: (u32, u32) = (800, 600);

const LEGACY_PARTY_HUD_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=5\n\
Top=36\n\
Width=126\n\
Height=228\n\
Penetrable=1\n\
\n\
[HeadImgPos]\n\
._Parent=Main\n\
Left=0\n\
Top=2\n\
Width=25\n\
Height=25\n\
Penetrable=1\n\
\n\
[imgRole1]\n\
._Parent=Main\n\
Left=0\n\
Top=6\n\
Width=97\n\
Height=26\n\
Penetrable=1\n\
\n\
[Name1]\n\
._Parent=Main\n\
Left=28\n\
Top=9\n\
Width=100\n\
Height=12\n\
Penetrable=1\n\
\n\
[Flag1]\n\
._Parent=Main\n\
Left=15\n\
Top=3\n\
Width=13\n\
Height=17\n\
Penetrable=1\n\
\n\
[imgRole2]\n\
._Parent=Main\n\
Left=0\n\
Top=38\n\
Width=97\n\
Height=26\n\
Penetrable=1\n\
\n\
[Name2]\n\
._Parent=Main\n\
Left=28\n\
Top=41\n\
Width=100\n\
Height=12\n\
Penetrable=1\n\
\n\
[Flag2]\n\
._Parent=Main\n\
Left=15\n\
Top=35\n\
Width=13\n\
Height=17\n\
Penetrable=1\n\
\n\
[imgRole3]\n\
._Parent=Main\n\
Left=0\n\
Top=70\n\
Width=97\n\
Height=26\n\
Penetrable=1\n\
\n\
[Name3]\n\
._Parent=Main\n\
Left=28\n\
Top=73\n\
Width=100\n\
Height=12\n\
Penetrable=1\n\
\n\
[Flag3]\n\
._Parent=Main\n\
Left=15\n\
Top=67\n\
Width=13\n\
Height=17\n\
Penetrable=1\n";

fn item_vfs() -> Arc<VirtualFileSystem> {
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

fn host_with_party_hud(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
    let mut docs = world_item_layouts();
    docs.push(parse_layout(LEGACY_PARTY_HUD_INI, LEGACY_PARTY_HUD_HASH));
    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(
        shell.open_full(LEGACY_PARTY_HUD_HASH, false, false),
        "LEGACY_PARTY_HUD_HASH 0x0fd376e4 must mount into DawnUiShell"
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, vfs, None)
        .expect("attach_world_items should succeed");
    host
}

fn encode_s2c(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher.encode_s2c(pkt).expect("encode S2C").to_vec()
}

fn bind_local_player(host: &mut ScreenHost, player_id: u32, name: &str) {
    let sync_world = encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id: 1,
        region_id: RegionCoord::new(0, 0).region_id(),
        weather: 0,
        reserved: [0; 4],
    }));
    let player_sync = encode_s2c(&ServerPacket::PlayerNormalSync(Box::new(
        S2cPlayerNormalSync {
            player_id,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 60,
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
            field_1f: 0,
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
            tong_name_id: 0,
        },
    )));
    let session = host.world_session_mut().expect("world session");
    assert!(session.feed_network_frame(&sync_world));
    assert!(session.feed_network_frame(&player_sync));
    let _ = session.drain_outbound_packets();
}

fn spawn_aoi_player(host: &mut ScreenHost, dw_id: u32, name: &str, level: u16) -> EntityKey {
    let session = host.world_session_mut().expect("world session");
    let local_key = session.sim.world.local_player.expect("local player");
    let mut entity = session
        .sim
        .world
        .get(local_key)
        .expect("local entity")
        .clone();
    entity.dw_id = dw_id;
    entity.kind = NpcKind::Player;
    entity.name = name.to_owned();
    entity.level = level;
    session
        .sim
        .world
        .spawn_entity(entity)
        .expect("spawn AOI player")
}

fn write_fixed_cstr(writer: &mut PacketWriter, s: &str, len: usize) {
    let mut buf = vec![0u8; len];
    let bytes = s.as_bytes();
    let copy_len = bytes.len().min(len.saturating_sub(1));
    buf[..copy_len].copy_from_slice(&bytes[..copy_len]);
    writer.write_bytes(&buf);
}

fn feed_party_snapshot(
    host: &mut ScreenHost,
    leader_dw_id: u32,
    members: &[(u32, bool, u8, &str)],
) {
    let mut writer = PacketWriter::new();
    writer.write_u32_le(leader_dw_id);
    writer.write_u32_le(members.len() as u32);
    writer.write_u8(0); // loot_mode
    for idx in 0..8 {
        writer.write_u32_le(members.get(idx).map_or(0, |m| m.0));
    }
    for idx in 0..8 {
        writer.write_u8(members.get(idx).map_or(0, |m| u8::from(m.1)));
    }
    for idx in 0..8 {
        writer.write_u8(u8::from(idx < members.len()));
    }
    for idx in 0..8 {
        writer.write_u8(u8::from(idx < members.len()));
    }
    for idx in 0..8 {
        writer.write_u8(members.get(idx).map_or(0, |m| m.2));
    }
    for (_, _, _, name) in members {
        write_fixed_cstr(&mut writer, name, 21);
    }
    let body = writer.into_bytes_mut().to_vec();
    let frame = encode_s2c(&ServerPacket::TeamSync(S2cTeamSync::new(5, body)));
    let session = host.world_session_mut().expect("world session");
    assert!(session.feed_network_frame(&frame));
    let _ = session.drain_outbound_packets();
}

fn feed_team_vitals(host: &mut ScreenHost, entries: &[(u32, u8, u8)]) {
    let mut payload = Vec::with_capacity(4 + entries.len() * 11);
    payload.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for &(dw_id, blood_step, mana_step) in entries {
        payload.extend_from_slice(&dw_id.to_le_bytes());
        payload.push(((blood_step & 0x0f) << 4) | (mana_step & 0x0f));
        payload.extend_from_slice(&1u16.to_le_bytes());
        payload.extend_from_slice(&100u16.to_le_bytes());
        payload.extend_from_slice(&200u16.to_le_bytes());
    }
    let frame = encode_s2c(&ServerPacket::TeamSync(S2cTeamSync::new(11, payload)));
    let session = host.world_session_mut().expect("world session");
    assert!(session.feed_network_frame(&frame));
    let _ = session.drain_outbound_packets();
}

fn solid_quads(dl: &DrawList, tint: [u8; 4]) -> Vec<&UiQuad> {
    dl.quads()
        .filter(|q| q.key == SpriteKey::SOLID && q.tint == tint)
        .collect()
}

fn texts_matching<'a>(dl: &'a DrawList, text: &str) -> Vec<&'a UiTextCmd> {
    dl.texts()
        .filter(|t| !jx2_screens::is_world_overlay_widget(t.widget) && t.text.as_ref() == text)
        .collect()
}

fn chat_edit_value(host: &ScreenHost) -> Option<String> {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == CHAT_PANEL_HASH || s.hash == LEGACY_CHAT_PANEL_HASH)?;
    let id = screen
        .tree
        .find(CHAT_INPUT_NAME)
        .or_else(|| screen.tree.find("InputEdit"))?;
    Some(screen.edit_value(id))
}

#[test]
fn party_hud_filters_self_sorts_leader_first_and_renders_vitals_and_level() {
    let vfs = item_vfs();
    let mut host = host_with_party_hud(&vfs);
    let metrics = FixedMetrics { per_char: 8 };
    bind_local_player(&mut host, 1001, "LocalSelf");

    // Solo party (local self only): 0x0fd376e4 must be hidden and emit 0 HUD texts/bars.
    feed_party_snapshot(&mut host, 1001, &[(1001, true, 2, "LocalSelf")]);
    host.tick(16);
    {
        let hud = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PARTY_HUD_HASH)
            .unwrap();
        assert!(
            hud.tree
                .widget(hud.root)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "solo party must hide KUiTeamOverview when no non-self teammates exist"
        );
        let dl = host.draw_list(16, &metrics);
        assert!(texts_matching(&dl, "LocalSelf").is_empty());
        assert!(solid_quads(&dl, [220, 44, 44, 255]).is_empty());
    }

    // Spawn AOI leader (dw_id 1003, level 75) and feed snapshot with self + member + leader.
    let _leader_key = spawn_aoi_player(&mut host, 1003, "LeaderName", 75);
    feed_party_snapshot(
        &mut host,
        1003,
        &[
            (1001, true, 2, "LocalSelf"),
            (1002, false, 8, "OfflineMate"),
            (1003, true, 14, "LeaderName"),
        ],
    );
    feed_team_vitals(&mut host, &[(1003, 10, 5), (1002, 8, 4)]);
    host.tick(32);

    let dl = host.draw_list(32, &metrics);
    let panel_clip = RectI::new(5, 36, 126, 228);

    // Local self is excluded; leader is sorted to slot 0 (y = 36 + 9 = 45), OfflineMate to slot 1 (y = 77).
    assert!(texts_matching(&dl, "LocalSelf").is_empty());
    let leader_texts = texts_matching(&dl, "LeaderName");
    assert_eq!(leader_texts.len(), 1);
    assert_eq!(leader_texts[0].rect.y, 45);
    let offline_texts = texts_matching(&dl, "OfflineMate");
    assert_eq!(offline_texts.len(), 1);
    assert_eq!(offline_texts[0].rect.y, 77);

    // Slot 0 (slot_x=5, slot_y=42): Blood 58x5 fill=38 px, Mana 58x2 fill=19 px, scissored to panel_clip.
    let blood_fills = solid_quads(&dl, [220, 44, 44, 255]);
    assert_eq!(blood_fills.len(), 1);
    assert_eq!(blood_fills[0].dst, RectI::new(32, 61, 38, 5));
    assert_eq!(blood_fills[0].scissor, panel_clip);

    let mana_fills = solid_quads(&dl, [56, 136, 240, 255]);
    assert!(
        mana_fills
            .iter()
            .any(|q| q.dst == RectI::new(32, 67, 19, 2) && q.scissor == panel_clip),
        "slot 0 Mana fill must be 19x2 scissored to panel_clip; got {mana_fills:?}"
    );

    // Offline member (slot 1, slot_y=74) uses [96, 96, 96, 255] Blood fill with step=8 -> 30 px.
    let offline_blood = solid_quads(&dl, [96, 96, 96, 255]);
    assert_eq!(offline_blood.len(), 1);
    assert_eq!(offline_blood[0].dst, RectI::new(32, 93, 30, 5));
    assert_eq!(offline_blood[0].scissor, panel_clip);

    // Level badge for AOI leader (75) at (slot_x + 16, slot_y + 18) = (21, 60) in yellow.
    let level_cmds = texts_matching(&dl, "75");
    assert_eq!(level_cmds.len(), 1);
    assert_eq!(level_cmds[0].rect.x, 21);
    assert_eq!(level_cmds[0].rect.y, 60);
    assert_eq!(level_cmds[0].color, [255, 255, 0]);
}

#[test]
fn party_hud_hover_tooltip_left_click_whisper_and_ctrl_click_select() {
    let vfs = item_vfs();
    let mut host = host_with_party_hud(&vfs);
    let metrics = FixedMetrics { per_char: 8 };
    bind_local_player(&mut host, 1001, "LocalSelf");

    let leader_key = spawn_aoi_player(&mut host, 1003, "LeaderName", 75);
    feed_party_snapshot(
        &mut host,
        1003,
        &[
            (1001, true, 2, "LocalSelf"),
            (1002, true, 8, "MemberTwo"),
            (1003, true, 14, "LeaderName"),
        ],
    );
    host.tick(16);

    // 1. Hover over slot 0 (imgRole1 at (5, 42, 97, 26)) -> [MateTips] scissored to viewport_rect.
    let slot0_pt = (25.0_f32, 54.0_f32);
    let hover_res = host.handle_input(
        &InputEvent::MouseMove {
            logical: slot0_pt,
            physical: (f64::from(slot0_pt.0), f64::from(slot0_pt.1)),
        },
        20,
        &metrics,
    );
    assert!(!hover_res.consumed);
    assert!(hover_res.redraw);

    let dl = host.draw_list(20, &metrics);
    let tip_quads: Vec<_> = dl
        .quads()
        .filter(|q| q.widget == PARTY_HUD_TOOLTIP_DRAW_TAG)
        .collect();
    assert!(!tip_quads.is_empty(), "[MateTips] tooltip must emit quads");
    assert!(
        tip_quads.iter().all(|q| q.scissor.width >= 140),
        "[MateTips] tooltip must scissor to viewport_rect, not 126px panel_clip: {tip_quads:?}"
    );
    let tip_texts: Vec<&str> = dl
        .texts()
        .filter(|t| t.widget == PARTY_HUD_TOOLTIP_DRAW_TAG)
        .map(|t| t.text.as_ref())
        .collect();
    assert!(tip_texts.contains(&"LeaderName"), "got {tip_texts:?}");
    assert!(tip_texts.contains(&"Võ Đang Đạo Gia"), "got {tip_texts:?}");
    assert!(
        tip_texts
            .iter()
            .any(|t| t.contains("75") && t.contains("Online")),
        "got {tip_texts:?}"
    );

    let outside_pt = (400.0_f32, 300.0_f32);
    let leave_res = host.handle_input(
        &InputEvent::MouseMove {
            logical: outside_pt,
            physical: (f64::from(outside_pt.0), f64::from(outside_pt.1)),
        },
        25,
        &metrics,
    );
    assert!(!leave_res.consumed);
    assert!(
        leave_res.redraw,
        "hover-exit from Party HUD must request redraw so [MateTips] clears"
    );
    let leave_dl = host.draw_list(25, &metrics);
    assert_eq!(
        leave_dl
            .quads()
            .filter(|q| q.widget == PARTY_HUD_TOOLTIP_DRAW_TAG)
            .count(),
        0
    );
    assert_eq!(
        leave_dl
            .texts()
            .filter(|t| t.widget == PARTY_HUD_TOOLTIP_DRAW_TAG)
            .count(),
        0
    );

    // 2. Plain LeftClick on slot 0 prefills "/LeaderName " in chat, consumes click, 0 outbound packets.
    let click_res = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: slot0_pt,
        },
        30,
        &metrics,
    );
    assert!(click_res.consumed);
    assert!(click_res.redraw);
    assert_eq!(chat_edit_value(&host).as_deref(), Some("/LeaderName "));
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    // Blur chat input before testing Ctrl+LeftClick.
    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        40,
        &metrics,
    );

    // 3. Ctrl+LeftClick on slot 0 selects AOI teammate in WorldState::selected_entity(), 0 outbound packets.
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Pressed,
        false,
        None,
        45,
        &metrics,
    );
    let ctrl_click = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: slot0_pt,
        },
        50,
        &metrics,
    );
    assert!(ctrl_click.consumed);
    assert!(ctrl_click.redraw);
    assert_eq!(
        host.world_session_mut()
            .unwrap()
            .sim
            .world
            .selected_entity(),
        Some(leader_key)
    );
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    // 4. Ctrl+LeftClick on slot 1 (1002 not in AOI) consumes click without clearing previous selection.
    let slot1_pt = (25.0_f32, 86.0_f32);
    let miss_click = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: slot1_pt,
        },
        60,
        &metrics,
    );
    assert!(miss_click.consumed);
    assert_eq!(
        host.world_session_mut()
            .unwrap()
            .sim
            .world
            .selected_entity(),
        Some(leader_key)
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Released,
        false,
        None,
        65,
        &metrics,
    );
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}

fn item_widget(item: &DrawItem) -> WidgetId {
    match item {
        DrawItem::Quad(q) => q.widget,
        DrawItem::Text(t) => t.widget,
    }
}

#[test]
fn party_hud_tooltip_draws_topmost_after_later_panels() {
    let vfs = item_vfs();
    let mut host = host_with_party_hud(&vfs);
    let metrics = FixedMetrics { per_char: 8 };
    bind_local_player(&mut host, 1001, "LocalSelf");

    let _leader_key = spawn_aoi_player(&mut host, 1003, "LeaderName", 75);
    feed_party_snapshot(
        &mut host,
        1003,
        &[
            (1001, true, 2, "LocalSelf"),
            (1002, true, 8, "MemberTwo"),
            (1003, true, 14, "LeaderName"),
        ],
    );
    host.tick(16);

    // Open Chat after LEGACY_PARTY_HUD_HASH so a non-modal panel appears later in shell.screens().
    let enter_res = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Enter,
            is_repeat: false,
        },
        18,
        &metrics,
    );
    assert!(enter_res.consumed);
    let chat_widget_ids: Vec<WidgetId> = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == CHAT_PANEL_HASH || s.hash == LEGACY_CHAT_PANEL_HASH)
        .expect("Chat panel must be open after LEGACY_PARTY_HUD_HASH")
        .tree
        .arena()
        .iter()
        .map(|w| w.id)
        .collect();

    let slot0_pt = (25.0_f32, 54.0_f32);
    let hover_res = host.handle_input(
        &InputEvent::MouseMove {
            logical: slot0_pt,
            physical: (f64::from(slot0_pt.0), f64::from(slot0_pt.1)),
        },
        20,
        &metrics,
    );
    assert!(hover_res.redraw);

    let dl = host.draw_list(20, &metrics);
    let max_chat_idx = dl
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| chat_widget_ids.contains(&item_widget(item)))
        .map(|(idx, _)| idx)
        .max()
        .expect("later Chat panel must emit draw items");
    let tooltip_indices: Vec<usize> = dl
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| item_widget(item) == PARTY_HUD_TOOLTIP_DRAW_TAG)
        .map(|(idx, _)| idx)
        .collect();
    assert!(
        !tooltip_indices.is_empty(),
        "PARTY_HUD_TOOLTIP_DRAW_TAG must emit draw items when hovering unobstructed slot"
    );
    assert!(
        tooltip_indices.iter().all(|&idx| idx > max_chat_idx),
        "PARTY_HUD_TOOLTIP_DRAW_TAG items ({tooltip_indices:?}) must all appear after later panel items (max_chat_idx={max_chat_idx})"
    );
}

#[test]
fn party_hud_tooltip_suppressed_when_occluded_by_overlapping_non_modal_panel() {
    const OCCLUDING_PANEL_HASH: u32 = 0x4A58_9901;
    const OCCLUDING_PANEL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=0\n\
Top=30\n\
Width=120\n\
Height=40\n";

    let vfs = item_vfs();
    let mut docs = world_item_layouts();
    docs.push(parse_layout(LEGACY_PARTY_HUD_INI, LEGACY_PARTY_HUD_HASH));
    docs.push(parse_layout(OCCLUDING_PANEL_INI, OCCLUDING_PANEL_HASH));
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open_full(LEGACY_PARTY_HUD_HASH, false, false));
    assert!(shell.open_full(OCCLUDING_PANEL_HASH, false, false));
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items should succeed");
    let metrics = FixedMetrics { per_char: 8 };
    bind_local_player(&mut host, 1001, "LocalSelf");

    let _leader_key = spawn_aoi_player(&mut host, 1003, "LeaderName", 75);
    feed_party_snapshot(
        &mut host,
        1003,
        &[
            (1001, true, 2, "LocalSelf"),
            (1002, true, 8, "MemberTwo"),
            (1003, true, 14, "LeaderName"),
        ],
    );
    host.tick(16);

    // Slot 0 (5, 42, 97, 26) is covered by OCCLUDING_PANEL_HASH (0, 30, 120, 40) -> no tooltip.
    let occluded_pt = (25.0_f32, 54.0_f32);
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: occluded_pt,
            physical: (f64::from(occluded_pt.0), f64::from(occluded_pt.1)),
        },
        20,
        &metrics,
    );
    let occluded_dl = host.draw_list(20, &metrics);
    assert_eq!(
        occluded_dl
            .items
            .iter()
            .filter(|item| item_widget(item) == PARTY_HUD_TOOLTIP_DRAW_TAG)
            .count(),
        0,
        "tooltip must not pop through an occluding non-modal panel covering slot 0"
    );

    // Slot 1 (5, 74, 97, 26) sits below y=70 -> unobstructed and shows MemberTwo tooltip.
    let clear_pt = (25.0_f32, 86.0_f32);
    let hover_clear = host.handle_input(
        &InputEvent::MouseMove {
            logical: clear_pt,
            physical: (f64::from(clear_pt.0), f64::from(clear_pt.1)),
        },
        24,
        &metrics,
    );
    assert!(hover_clear.redraw);
    let clear_dl = host.draw_list(24, &metrics);
    let tip_texts: Vec<&str> = clear_dl
        .texts()
        .filter(|t| t.widget == PARTY_HUD_TOOLTIP_DRAW_TAG)
        .map(|t| t.text.as_ref())
        .collect();
    assert!(
        tip_texts.contains(&"MemberTwo"),
        "unobstructed slot 1 must still show tooltip; got {tip_texts:?}"
    );
}
