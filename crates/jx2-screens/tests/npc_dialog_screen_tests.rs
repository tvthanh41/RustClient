//! `TASK-16-01-03`: Integration tests for `KUiMsgSel`, `KUiInformation2`, `KUiGetString`,
//! world NPC left-click, and `Up`/`Down`/`Enter`/`Esc` keyboard routing in `ScreenHost`.

use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_protocol::npc::{
    C2sNpcCommandSync, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sCommonInputNumber, C2sCommonInputString, C2sNotifyBig, C2sNotifyEnvelope,
    C2sPlayerSelectResult, ClientPacket, ProtocolDispatcher, S2cCommonInputPrompt,
    S2cPlayerShowChat, S2cSyncWorld, ServerPacket,
};
use jx2_render::{IsometricCamera, WorldMpsCoord};
use jx2_screens::host::{open_legacy_sprite_source, world_item_layouts, ScreenHost};
use jx2_screens::npc_dialog_panel::{
    self, LEGACY_GET_STRING_HASH, LEGACY_NPC_MSG_SEL_HASH, LEGACY_NPC_TALK_INFO_HASH,
    NPC_MSG_SEL_HASH,
};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{load_layout_from_pak, DawnUiShell, LayoutLoader, RawValue, RectI, F4_INVENTORY_HASH};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const SYSTEM_MENU_HASH: u32 = 0x4A58_3502;
const F5_SKILLS_HASH: u32 = 0x4A58_3505;
const VIEWPORT: (u32, u32) = (800, 600);
const LOCAL_PLAYER_ID: u32 = 1001;
const DIALOG_NPC_ID: u32 = 2001;
const HOSTILE_NPC_ID: u32 = 2002;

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
    {
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
    }
    Arc::new(vfs)
}

fn headless_host(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, vfs, None)
        .expect("attach_world_items should succeed");
    bind_local_player(&mut host);
    host
}

fn legacy_pak_host(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let mut docs = world_item_layouts();
    {
        let borrowed = source.borrow();
        let archives = borrowed.archives();
        let msg_sel_pak = archives
            .iter()
            .find(|p| p.contains_hash(LEGACY_NPC_MSG_SEL_HASH))
            .expect("0xd7a95ff2 must exist in PAKs");
        let msg_sel_doc =
            load_layout_from_pak(msg_sel_pak, LEGACY_NPC_MSG_SEL_HASH).expect("load 0xd7a95ff2");
        docs.push(npc_dialog_panel::prepare_legacy_msg_sel_layout(
            &msg_sel_doc,
        ));

        let prompt_pak = archives
            .iter()
            .find(|p| p.contains_hash(0x6c93_2e86))
            .expect("0x6c932e86 must exist in PAKs");
        let prompt_doc = load_layout_from_pak(prompt_pak, 0x6c93_2e86).expect("load 0x6c932e86");
        docs.push(npc_dialog_panel::prepare_legacy_npc_talk_layout(
            &prompt_doc,
        ));

        let get_str_pak = archives
            .iter()
            .find(|p| p.contains_hash(LEGACY_GET_STRING_HASH))
            .expect("0x951c85d8 must exist in PAKs");
        let get_str_doc =
            load_layout_from_pak(get_str_pak, LEGACY_GET_STRING_HASH).expect("load 0x951c85d8");
        docs.push(npc_dialog_panel::prepare_legacy_get_string_layout(
            &get_str_doc,
        ));
    }

    let mut loader = LayoutLoader::from_docs(docs);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(
        loader,
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    shell.set_sprite_dimensions(Box::new(source));

    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, vfs, None)
        .expect("attach_world_items should succeed");
    bind_local_player(&mut host);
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

fn bind_local_player(host: &mut ScreenHost) {
    bind_local_player_at(host, (0, 0));
}

fn bind_local_player_at(host: &mut ScreenHost, mps: (i32, i32)) {
    feed_s2c(
        host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_PLAYER_ID,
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
            field_1f: 0,
            life: 100,
            field_27: 0,
            mana: 0,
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
    let _ = host
        .world_session_mut()
        .expect("world session")
        .drain_outbound_packets();
}

fn spawn_dialog_npc(host: &mut ScreenHost, npc_id: u32, mps: (i32, i32)) {
    spawn_npc_with_kind(host, npc_id, 6, 1, "Village Elder", mps);
}

fn spawn_npc_with_kind(
    host: &mut ScreenHost,
    npc_id: u32,
    kind: u8,
    camp: u8,
    name: &str,
    mps: (i32, i32),
) {
    feed_s2c(
        host,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id: npc_id,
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
            name: name.to_owned(),
        })),
    );
}

fn key_down(code: KeyCode, is_repeat: bool) -> InputEvent {
    InputEvent::KeyDown { code, is_repeat }
}

fn mouse_down(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseDown {
        button: MouseButton::Left,
        logical: pos,
    }
}

fn type_text(host: &mut ScreenHost, text: &str, now_ms: &mut u32, metrics: &FixedMetrics) {
    for ch in text.chars() {
        *now_ms += 10;
        let _ = host.handle_input(&InputEvent::CharReceived(ch), *now_ms, metrics);
    }
}

#[test]
fn test_1_legacy_msg_sel_loads_main_561x194_and_renders_question_and_rows() {
    let vfs = real_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = legacy_pak_host(&vfs);

    // Verify update_c.pak override (1,414 B) over ui.pak (1,429 B) for 0xd7a95ff2.
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    let update_c = PakArchive::open(data_dir.join("update_c.pak")).expect("open update_c.pak");
    let ui_pak = PakArchive::open(data_dir.join("ui.pak")).expect("open ui.pak");
    assert_eq!(
        update_c
            .read_file_by_hash(LEGACY_NPC_MSG_SEL_HASH)
            .expect("0xd7a95ff2 in update_c.pak")
            .len(),
        1414
    );
    assert_eq!(
        ui_pak
            .read_file_by_hash(LEGACY_NPC_MSG_SEL_HASH)
            .expect("0xd7a95ff2 in ui.pak")
            .len(),
        1429
    );

    feed_s2c(
        &mut host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 1,
            color: 0x0001_0001,
            flag1: 0,
            flag2: 2,
            reserved: 0,
            msg: "Greetings, hero!|Open Shop|Leave".to_owned(),
            raw_msg_bytes: Box::default(),
        }),
    );
    host.tick(100);

    let msg_sel = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_NPC_MSG_SEL_HASH)
        .expect("KUiMsgSel 0xd7a95ff2 must be open");
    let main_rect = msg_sel.tree.widget(msg_sel.root).unwrap().absolute;
    assert_eq!(main_rect.width, 561);
    assert_eq!(main_rect.height, 194);
    assert!(!msg_sel.modal, "KUiMsgSel must mount non-exclusively");

    let list_id = npc_dialog_panel::msg_sel_list_id(msg_sel)
        .expect("0xd7a95ff2 must resolve Select_List or Select");
    if let Some(select_list_id) = msg_sel.tree.find("Select_List") {
        assert_eq!(
            list_id, select_list_id,
            "update_c.pak 0xd7a95ff2 must use [Select_List] rather than hardcoded fallback"
        );
        let list_local = msg_sel.tree.widget(list_id).unwrap().local;
        assert_ne!(
            list_local,
            RectI::new(110, 90, 400, 90),
            "[Select_List] must preserve archive geometry"
        );
    }

    let draw = host.draw_list(100, &metrics);
    assert!(
        draw.texts()
            .any(|t| t.text.as_ref().contains("Greetings, hero!")),
        "InfoText_Big must render question"
    );
    assert!(
        draw.texts().any(|t| t.text.as_ref() == "Open Shop"),
        "Select must render row 0"
    );
    assert!(
        draw.texts().any(|t| t.text.as_ref() == "Leave"),
        "Select must render row 1"
    );
}

#[test]
fn test_2_world_npc_click_and_say_row_click_or_down_enter_emit_c2s_frames() {
    let vfs = real_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = headless_host(&vfs);

    // Spawn a friendly Dialoger NPC at (0, 0) and click it via ScreenHost::handle_input.
    spawn_dialog_npc(&mut host, DIALOG_NPC_ID, (0, 0));
    let camera = IsometricCamera::new(VIEWPORT.0, VIEWPORT.1);
    let npc_screen = camera.world_to_screen(WorldMpsCoord::new(0, 0, 0));
    let click_res = host.handle_input(
        &mouse_down((npc_screen.x, npc_screen.y - 10.0)),
        10,
        &metrics,
    );
    assert!(click_res.consumed);
    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(
        outbound,
        vec![ClientPacket::NpcCommandSync(C2sNpcCommandSync::talk(
            DIALOG_NPC_ID
        ))]
    );

    // Standard Say -> click row 1 emits C2S 0x55/0x01 with select_index = 1.
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 1,
            color: 0x0042_0007,
            flag1: 0,
            flag2: 2,
            reserved: 0,
            msg: "Choose action|Buy|Sell".to_owned(),
            raw_msg_bytes: Box::default(),
        }),
    );
    host.tick(20);

    let select_rect = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == NPC_MSG_SEL_HASH)
            .expect("KUiMsgSel must be open");
        let sel_id = screen.tree.find("Select").unwrap();
        screen.tree.widget(sel_id).unwrap().absolute
    };
    let row1_click = host.handle_input(
        &mouse_down((select_rect.x as f32 + 20.0, select_rect.y as f32 + 22.0)),
        30,
        &metrics,
    );
    assert!(row1_click.consumed);
    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(
        outbound,
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Big(
            C2sNotifyBig::say_select(1, 0x0042_0007)
        ))]
    );

    // Standard Say -> Down + Enter emits C2S 0x55/0x01 with select_index = 1.
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 1,
            color: 0x0099_0001,
            flag1: 0,
            flag2: 2,
            reserved: 0,
            msg: "Again|First|Second".to_owned(),
            raw_msg_bytes: Box::default(),
        }),
    );
    host.tick(40);
    assert!(
        host.handle_input(&key_down(KeyCode::ArrowDown, false), 50, &metrics)
            .consumed
    );
    assert!(
        host.handle_input(&key_down(KeyCode::Enter, false), 60, &metrics)
            .consumed
    );
    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(
        outbound,
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Big(
            C2sNotifyBig::say_select(1, 0x0099_0001)
        ))]
    );

    // SayReplyMode::Extended -> Down + Enter emits C2S 0x65.
    host.world_session_mut().unwrap().open_extended_say_dialog(
        Some(DIALOG_NPC_ID),
        None,
        10,
        20,
        30,
        "Extended?",
        vec!["OptA".to_owned(), "OptB".to_owned()],
    );
    host.tick(70);
    assert!(
        host.handle_input(&key_down(KeyCode::ArrowDown, false), 80, &metrics)
            .consumed
    );
    assert!(
        host.handle_input(&key_down(KeyCode::Enter, false), 90, &metrics)
            .consumed
    );
    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(
        outbound,
        vec![ClientPacket::PlayerSelectResult(
            C2sPlayerSelectResult::new(1, 10, 20, 30, b"OptB\0".to_vec())
        )]
    );
}

#[test]
fn test_3_digit_keys_1_to_9_do_not_trigger_kui_msg_sel_options() {
    let vfs = real_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = headless_host(&vfs);

    feed_s2c(
        &mut host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 1,
            color: 0x0001_0001,
            flag1: 0,
            flag2: 3,
            reserved: 0,
            msg: "Select one|One|Two|Three".to_owned(),
            raw_msg_bytes: Box::default(),
        }),
    );
    host.tick(10);

    for digit in [KeyCode::Num1, KeyCode::Num2, KeyCode::Num3, KeyCode::Num9] {
        let _ = host.handle_input(&key_down(digit, false), 20, &metrics);
    }

    assert!(
        host.world_session_mut()
            .unwrap()
            .npc_dialog_view()
            .is_some(),
        "digit keys 1..=9 must NOT select or close KUiMsgSel"
    );
    assert!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "digit keys 1..=9 must emit 0 C2S packets"
    );
}

#[test]
fn test_4_esc_closes_kui_msg_sel_with_zero_packets_and_no_system_menu() {
    let vfs = real_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = headless_host(&vfs);

    feed_s2c(
        &mut host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 1,
            color: 0x0001_0001,
            flag1: 0,
            flag2: 2,
            reserved: 0,
            msg: "Close test|Yes|No".to_owned(),
            raw_msg_bytes: Box::default(),
        }),
    );
    host.tick(10);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == NPC_MSG_SEL_HASH));

    let esc_res = host.handle_input(&key_down(KeyCode::Escape, false), 20, &metrics);
    assert!(esc_res.consumed);
    assert_eq!(esc_res.opened, None);
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == SYSTEM_MENU_HASH),
        "Esc on KUiMsgSel must NOT open System Menu"
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == NPC_MSG_SEL_HASH),
        "Esc must close KUiMsgSel"
    );
    assert_eq!(host.world_session_mut().unwrap().npc_dialog_view(), None);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}

#[test]
fn test_5_kui_information2_advances_multi_page_talk_and_closes_silently() {
    let vfs = real_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = legacy_pak_host(&vfs);

    feed_s2c(
        &mut host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 0,
            color: 0,
            flag1: 0,
            flag2: 2,
            reserved: 0,
            msg: "Page One Story|Page Two Finale".to_owned(),
            raw_msg_bytes: Box::default(),
        }),
    );
    host.tick(10);

    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_NPC_TALK_INFO_HASH));
    let draw_p1 = host.draw_list(10, &metrics);
    assert!(draw_p1
        .texts()
        .any(|t| t.text.as_ref().contains("Page One Story")));

    // Click anywhere on panel -> advances to Page Two.
    let panel_rect: RectI = {
        let s = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_NPC_TALK_INFO_HASH)
            .unwrap();
        s.tree.widget(s.root).unwrap().absolute
    };
    let click_res = host.handle_input(
        &mouse_down((panel_rect.x as f32 + 20.0, panel_rect.y as f32 + 20.0)),
        20,
        &metrics,
    );
    assert!(click_res.consumed);
    let draw_p2 = host.draw_list(20, &metrics);
    assert!(draw_p2
        .texts()
        .any(|t| t.text.as_ref().contains("Page Two Finale")));

    // Enter on final page -> closes silently with 0 C2S packets.
    let enter_res = host.handle_input(&key_down(KeyCode::Enter, false), 30, &metrics);
    assert!(enter_res.consumed);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_NPC_TALK_INFO_HASH));
    assert_eq!(host.world_session_mut().unwrap().npc_dialog_view(), None);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}

#[test]
fn test_6_kui_get_string_submits_c2s_0x4c_and_c2s_0x4d() {
    let vfs = real_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = legacy_pak_host(&vfs);
    let mut now_ms = 10u32;

    // 1. String prompt -> C2S 0x4c
    feed_s2c(
        &mut host,
        &ServerPacket::CommonInputPrompt(Box::new(S2cCommonInputPrompt::new(
            0,
            0x1122_3344,
            "Enter Name",
            1,
            16,
        ))),
    );
    host.tick(now_ms);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_GET_STRING_HASH));

    type_text(&mut host, "HeroName", &mut now_ms, &metrics);
    now_ms += 10;
    let enter_res = host.handle_input(&key_down(KeyCode::Enter, false), now_ms, &metrics);
    assert!(enter_res.consumed);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_GET_STRING_HASH));
    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::CommonInputString(C2sCommonInputString::new(
            0x1122_3344,
            "HeroName"
        ))]
    );

    // 2. Number prompt -> C2S 0x4d
    now_ms += 10;
    feed_s2c(
        &mut host,
        &ServerPacket::CommonInputPrompt(Box::new(S2cCommonInputPrompt::new(
            1,
            0x5566_7788,
            "Enter Qty",
            1,
            99,
        ))),
    );
    host.tick(now_ms);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_GET_STRING_HASH));

    type_text(&mut host, "42", &mut now_ms, &metrics);
    now_ms += 10;
    let enter_res = host.handle_input(&key_down(KeyCode::Enter, false), now_ms, &metrics);
    assert!(enter_res.consumed);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_GET_STRING_HASH));
    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::CommonInputNumber(C2sCommonInputNumber {
            callback_id: 0x5566_7788,
            value: 42,
        })]
    );
}

#[test]
fn test_7_world_npc_click_at_nonzero_mps_centers_camera_and_skips_hostile_non_monster() {
    let vfs = real_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = headless_host(&vfs);

    // Move local player to realistic non-zero MPS coordinates.
    let player_mps = (16_000, 32_000);
    let npc_mps = (16_064, 32_032);
    bind_local_player_at(&mut host, player_mps);
    host.tick(10);

    // Spawn an overlapping hostile non-Monster NPC (kind = 2, RelationRaw(0x8) vs player)
    // and a friendly Dialoger NPC (kind = 6) at the same non-zero MPS coordinate.
    spawn_npc_with_kind(&mut host, HOSTILE_NPC_ID, 2, 3, "Hostile Guard", npc_mps);
    spawn_dialog_npc(&mut host, DIALOG_NPC_ID, npc_mps);

    let camera = IsometricCamera::with_focus(player_mps.0, player_mps.1, VIEWPORT.0, VIEWPORT.1);
    let npc_screen = camera.world_to_screen(WorldMpsCoord::new(npc_mps.0, npc_mps.1, 0));
    let click_res = host.handle_input(
        &mouse_down((npc_screen.x, npc_screen.y - 10.0)),
        20,
        &metrics,
    );
    assert!(click_res.consumed);
    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::NpcCommandSync(C2sNpcCommandSync::talk(
            DIALOG_NPC_ID
        ))]
    );
}

#[test]
fn test_8_non_exclusive_mounting_preserves_f4_f5_and_topmost_panel_occludes_msg_sel_click() {
    let vfs = real_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    // Position F4 so it overlaps KUiMsgSel's Select rows; WL_TOPMOST keeps KUiMsgSel above F4.
    let mut docs = world_item_layouts();
    for doc in &mut docs {
        if doc.hash == F4_INVENTORY_HASH {
            if let Some(main) = doc
                .sections
                .iter_mut()
                .find(|s| s.name.eq_ignore_ascii_case("Main"))
            {
                main.explicit.insert("Left", RawValue::text("230"));
                main.explicit.insert("Top", RawValue::text("420"));
            }
        }
    }
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items should succeed");
    bind_local_player(&mut host);

    // Open F4 and F5 first.
    let _ = host.handle_input(&key_down(KeyCode::F4, false), 10, &metrics);
    let _ = host.handle_input(&key_down(KeyCode::F5, false), 20, &metrics);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == F4_INVENTORY_HASH));
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == F5_SKILLS_HASH));

    // Mounting KUiMsgSel non-exclusively preserves both open F4 and F5 panels.
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 1,
            color: 0x0011_0022,
            flag1: 0,
            flag2: 2,
            reserved: 0,
            msg: "Keep panels open|Option A|Option B".to_owned(),
            raw_msg_bytes: Box::default(),
        }),
    );
    host.tick(30);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == F4_INVENTORY_HASH));
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == F5_SKILLS_HASH));
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == NPC_MSG_SEL_HASH));

    // Close and reopen F4: WL_TOPMOST = 2 keeps KUiMsgSel above reopened WL_NORMAL panels
    // without closing F4 or F5.
    let _ = host.handle_input(&key_down(KeyCode::F4, false), 40, &metrics);
    let _ = host.handle_input(&key_down(KeyCode::F4, false), 50, &metrics);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == F4_INVENTORY_HASH));
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == F5_SKILLS_HASH));
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == NPC_MSG_SEL_HASH));
    assert_eq!(
        host.shell().screens().last().map(|s| s.hash),
        Some(NPC_MSG_SEL_HASH),
        "WL_TOPMOST KUiMsgSel must remain topmost above reopened F4/F5"
    );

    // Modal KUiGetString (S2C 0x6c) mounts above KUiMsgSel and occludes clicks on KUiMsgSel's Select rows.
    let select_rect = {
        let msg_sel = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == NPC_MSG_SEL_HASH)
            .expect("KUiMsgSel must remain open");
        let sel_id = npc_dialog_panel::msg_sel_list_id(msg_sel).unwrap();
        msg_sel.tree.widget(sel_id).unwrap().absolute
    };
    feed_s2c(
        &mut host,
        &ServerPacket::CommonInputPrompt(Box::new(S2cCommonInputPrompt::new(
            0,
            0x2233_4455,
            "Modal Occlusion",
            1,
            16,
        ))),
    );
    host.tick(60);
    assert_eq!(
        host.shell().screens().last().map(|s| s.hash),
        Some(npc_dialog_panel::GET_STRING_HASH),
        "modal KUiGetString must mount above KUiMsgSel"
    );

    let _ = host.handle_input(
        &mouse_down((select_rect.x as f32 + 10.0, select_rect.y as f32 + 10.0)),
        70,
        &metrics,
    );
    assert!(
        host.world_session_mut()
            .unwrap()
            .npc_dialog_view()
            .is_some(),
        "modal KUiGetString above KUiMsgSel must occlude KUiMsgSel row click"
    );
    assert!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "occluded KUiMsgSel click must emit 0 C2S packets"
    );

    // Pressing Esc closes modal KUiGetString locally without closing KUiMsgSel.
    let esc_res = host.handle_input(&key_down(KeyCode::Escape, false), 80, &metrics);
    assert!(esc_res.consumed);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| npc_dialog_panel::is_get_string_hash(s.hash)));
    assert_eq!(
        host.shell().screens().last().map(|s| s.hash),
        Some(NPC_MSG_SEL_HASH),
        "closing KUiGetString via Esc must leave KUiMsgSel open and topmost"
    );
    assert!(host
        .world_session_mut()
        .unwrap()
        .npc_dialog_view()
        .is_some());
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    // Mounting KUiInformation2 (Talk) also preserves open F4/F5 panels.
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 0,
            color: 0,
            flag1: 0,
            flag2: 1,
            reserved: 0,
            msg: "Non-exclusive talk notice".to_owned(),
            raw_msg_bytes: Box::default(),
        }),
    );
    host.tick(90);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == F4_INVENTORY_HASH));
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == F5_SKILLS_HASH));
}

#[test]
fn test_9_msg_sel_arrow_up_moves_selection_before_enter() {
    let vfs = real_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = headless_host(&vfs);

    feed_s2c(
        &mut host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 1,
            color: 0x0077_0088,
            flag1: 0,
            flag2: 3,
            reserved: 0,
            msg: "Pick middle|Zero|One|Two".to_owned(),
            raw_msg_bytes: Box::default(),
        }),
    );
    host.tick(10);

    // 0 -> 1 -> 2 -> ArrowUp -> 1 -> Enter
    assert!(
        host.handle_input(&key_down(KeyCode::ArrowDown, false), 20, &metrics)
            .consumed
    );
    assert!(
        host.handle_input(&key_down(KeyCode::ArrowDown, false), 30, &metrics)
            .consumed
    );
    assert!(
        host.handle_input(&key_down(KeyCode::ArrowUp, false), 40, &metrics)
            .consumed
    );
    assert!(
        host.handle_input(&key_down(KeyCode::Enter, false), 50, &metrics)
            .consumed
    );

    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Big(
            C2sNotifyBig::say_select(1, 0x0077_0088)
        ))]
    );
}

#[test]
fn test_10_kui_get_string_ime_guard_max_len_buttons_esc_and_replacement_reset() {
    let vfs = real_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = legacy_pak_host(&vfs);
    let mut now_ms = 10u32;

    // 1. StringPrompt with max_len = 32 overrides ui.pak's hardcoded MaxLen=16.
    feed_s2c(
        &mut host,
        &ServerPacket::CommonInputPrompt(Box::new(S2cCommonInputPrompt::new(
            0,
            0xAAAA_0001,
            "Long Input",
            1,
            32,
        ))),
    );
    host.tick(now_ms);

    let twenty_chars = "ABCDEFGHIJKLMNOPQRST";
    type_text(&mut host, twenty_chars, &mut now_ms, &metrics);

    // Active IME preedit blocks both Enter and Esc from submitting or cancelling.
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::ImePreedit("ni".to_owned(), Some((2, 2))),
        now_ms,
        &metrics,
    );
    now_ms += 10;
    let _ = host.handle_input(&key_down(KeyCode::Enter, false), now_ms, &metrics);
    assert!(
        host.world_session_mut()
            .unwrap()
            .common_input_view()
            .is_some(),
        "Enter during active IME preedit must NOT submit KUiGetString"
    );
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    now_ms += 10;
    let _ = host.handle_input(&key_down(KeyCode::Escape, false), now_ms, &metrics);
    assert!(
        host.world_session_mut()
            .unwrap()
            .common_input_view()
            .is_some(),
        "Esc during active IME preedit must NOT close KUiGetString"
    );

    // Commit IME preedit, then click OkBtn to submit >16 chars.
    now_ms += 10;
    let _ = host.handle_input(&InputEvent::ImeCommit("!".to_owned()), now_ms, &metrics);
    let ok_rect = {
        let s = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_GET_STRING_HASH)
            .expect("KUiGetString must remain open");
        let id = s.tree.find("OkBtn").unwrap();
        s.tree.widget(id).unwrap().absolute
    };
    now_ms += 10;
    let ok_pos = (
        ok_rect.x as f32 + ok_rect.width as f32 * 0.5,
        ok_rect.y as f32 + ok_rect.height as f32 * 0.5,
    );
    let _ = host.handle_input(&mouse_down(ok_pos), now_ms, &metrics);
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: ok_pos,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::CommonInputString(C2sCommonInputString::new(
            0xAAAA_0001,
            "ABCDEFGHIJKLMNOPQRST!"
        ))]
    );

    // 2. Replacement S2C 0x6c while KUiGetString is already open resets & focuses edit text.
    now_ms += 10;
    feed_s2c(
        &mut host,
        &ServerPacket::CommonInputPrompt(Box::new(S2cCommonInputPrompt::new(
            0,
            0xAAAA_0002,
            "First Prompt",
            1,
            32,
        ))),
    );
    host.tick(now_ms);
    type_text(&mut host, "StaleDraft", &mut now_ms, &metrics);

    now_ms += 10;
    feed_s2c(
        &mut host,
        &ServerPacket::CommonInputPrompt(Box::new(S2cCommonInputPrompt::new(
            0,
            0xAAAA_0003,
            "Replacement Prompt",
            1,
            32,
        ))),
    );
    host.tick(now_ms);
    type_text(&mut host, "Fresh", &mut now_ms, &metrics);
    now_ms += 10;
    let _ = host.handle_input(&key_down(KeyCode::Enter, false), now_ms, &metrics);
    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::CommonInputString(C2sCommonInputString::new(
            0xAAAA_0003,
            "Fresh"
        ))]
    );

    // 3. CancelBtn click closes silently with 0 C2S packets.
    now_ms += 10;
    feed_s2c(
        &mut host,
        &ServerPacket::CommonInputPrompt(Box::new(S2cCommonInputPrompt::new(
            0,
            0xAAAA_0004,
            "Cancel Test",
            1,
            16,
        ))),
    );
    host.tick(now_ms);
    let cancel_rect = {
        let s = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_GET_STRING_HASH)
            .expect("KUiGetString must be open");
        let id = s.tree.find("CancelBtn").unwrap();
        s.tree.widget(id).unwrap().absolute
    };
    now_ms += 10;
    let cancel_pos = (
        cancel_rect.x as f32 + cancel_rect.width as f32 * 0.5,
        cancel_rect.y as f32 + cancel_rect.height as f32 * 0.5,
    );
    let _ = host.handle_input(&mouse_down(cancel_pos), now_ms, &metrics);
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: cancel_pos,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(host.world_session_mut().unwrap().common_input_view(), None);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    // 4. Esc (without active preedit) closes silently with 0 C2S packets.
    now_ms += 10;
    feed_s2c(
        &mut host,
        &ServerPacket::CommonInputPrompt(Box::new(S2cCommonInputPrompt::new(
            0,
            0xAAAA_0005,
            "Esc Test",
            1,
            16,
        ))),
    );
    host.tick(now_ms);
    now_ms += 10;
    let esc_res = host.handle_input(&key_down(KeyCode::Escape, false), now_ms, &metrics);
    assert!(esc_res.consumed);
    assert_eq!(host.world_session_mut().unwrap().common_input_view(), None);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}
