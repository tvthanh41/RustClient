//! `TASK-15-44-02` (`R-13` Claim 3): Talk portrait `[NpcPic]`/`[ImgHead]` on `提示.ini` (`0x6c932e86`)
//! and `提示2.ini` (`0x9e4a9744`).

use std::path::Path;
use std::sync::Arc;

use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, S2cPlayerShowChat, S2cSyncWorld, ServerPacket};
use jx2_screens::host::{open_legacy_sprite_source, world_item_layouts, ScreenHost};
use jx2_screens::npc_dialog_panel::{self, LEGACY_NPC_TALK_INFO2_HASH, LEGACY_NPC_TALK_INFO_HASH};
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{
    load_layout_from_pak, parse_layout, DawnUiShell, LayoutLoader, WidgetFlags, WndClass,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const LOCAL_PLAYER_ID: u32 = 1001;
const DIALOG_NPC_ID: u32 = 2001;
const PROMPT_INI_HASH: u32 = 0x6c93_2e86;
const PROMPT2_INI_HASH: u32 = 0x9e4a_9744;

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    vfs.add_package(PakArchive::open(data_dir.join("update_c.pak")).expect("open update_c.pak"));
    vfs.add_package(PakArchive::open(data_dir.join("ui.pak")).expect("open ui.pak"));
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied() {
        if matches!(pak_name, "update_c.pak" | "ui.pak") {
            continue;
        }
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
    }
    Arc::new(vfs)
}

fn prompt2_pak_host(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let mut docs = world_item_layouts();
    let update_c = PakArchive::open(data_dir.join("update_c.pak")).expect("open update_c.pak");
    for hash in [PROMPT_INI_HASH, PROMPT2_INI_HASH] {
        assert_eq!(
            update_c
                .read_file_by_hash(hash)
                .expect("prompt INI readable in update_c.pak")
                .len(),
            if hash == PROMPT_INI_HASH { 1210 } else { 837 },
            "update_c.pak must provide 0x{hash:08x}"
        );
        let doc =
            load_layout_from_pak(&update_c, hash).expect("load prompt layout from update_c.pak");
        docs.push(npc_dialog_panel::prepare_legacy_npc_talk_layout(&doc));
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
            kind: 6,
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
            name: "Village Elder".to_owned(),
        })),
    );
}

fn key_down(code: KeyCode) -> InputEvent {
    InputEvent::KeyDown {
        code,
        is_repeat: false,
    }
}

#[test]
fn talk_portrait_syncs_both_prompt_inis_without_npc_pic_img_head_overlap() {
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    let update_c = PakArchive::open(data_dir.join("update_c.pak")).expect("open update_c.pak");
    assert_eq!(
        update_c
            .read_file_by_hash(PROMPT_INI_HASH)
            .expect("0x6c932e86 in update_c.pak")
            .len(),
        1210
    );
    assert_eq!(
        update_c
            .read_file_by_hash(PROMPT2_INI_HASH)
            .expect("0x9e4a9744 in update_c.pak")
            .len(),
        837
    );

    let doc1 = npc_dialog_panel::prepare_legacy_npc_talk_layout(
        &load_layout_from_pak(&update_c, PROMPT_INI_HASH).expect("load 0x6c932e86"),
    );
    let doc2 = npc_dialog_panel::prepare_legacy_npc_talk_layout(
        &load_layout_from_pak(&update_c, PROMPT2_INI_HASH).expect("load 0x9e4a9744"),
    );
    assert_eq!(doc1.hash, LEGACY_NPC_TALK_INFO_HASH);
    assert_eq!(doc2.hash, LEGACY_NPC_TALK_INFO2_HASH);

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc1, doc2]),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_NPC_TALK_INFO_HASH));
    assert!(shell.open(LEGACY_NPC_TALK_INFO2_HASH));
    for screen in shell.screens_mut() {
        npc_dialog_panel::bind_legacy_npc_dialog_widgets(screen, |_| true);
    }

    for hash in [LEGACY_NPC_TALK_INFO_HASH, LEGACY_NPC_TALK_INFO2_HASH] {
        let screen = shell
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .expect("prompt screen open");
        let main = screen.tree.widget(screen.root).expect("Main root").absolute;
        let pic = screen
            .tree
            .widget(screen.tree.find("NpcPic").expect("NpcPic"))
            .unwrap();
        let head = screen
            .tree
            .widget(screen.tree.find("ImgHead").expect("ImgHead"))
            .unwrap();
        assert_eq!(pic.class, WndClass::WndImage, "hash 0x{hash:08x}");
        assert_eq!(head.class, WndClass::WndImage, "hash 0x{hash:08x}");
        assert_eq!(head.local.height, 145, "hash 0x{hash:08x}");
        assert!(
            head.absolute.intersect(&main).is_empty(),
            "ImgHead must not overlap Main on 0x{hash:08x}: {:?} vs {main:?}",
            head.absolute
        );
    }

    npc_dialog_panel::sync_talk_portrait_widget(
        &mut shell,
        Some(r"\spr\Ui3\npc\hero.spr"),
        Some(2001),
        |_| true,
    );
    for hash in [LEGACY_NPC_TALK_INFO_HASH, LEGACY_NPC_TALK_INFO2_HASH] {
        let screen = shell.screens().iter().find(|s| s.hash == hash).unwrap();
        let pic = screen
            .tree
            .widget(screen.tree.find("NpcPic").unwrap())
            .unwrap();
        let head = screen
            .tree
            .widget(screen.tree.find("ImgHead").unwrap())
            .unwrap();
        assert!(!pic.flags.contains(WidgetFlags::HIDDEN));
        assert_eq!(
            pic.props.get_text("Image").as_deref(),
            Some(r"\spr\Ui3\npc\hero.spr")
        );
        assert_eq!(pic.props.get_text("SpeakerNpcId").as_deref(), Some("2001"));
        assert!(head.flags.contains(WidgetFlags::HIDDEN));
    }

    npc_dialog_panel::sync_talk_portrait_widget(
        &mut shell,
        Some(r"\spr\Ui3\npc\hero.spr"),
        Some(2001),
        |_| false,
    );
    for hash in [LEGACY_NPC_TALK_INFO_HASH, LEGACY_NPC_TALK_INFO2_HASH] {
        let screen = shell.screens().iter().find(|s| s.hash == hash).unwrap();
        assert!(screen
            .tree
            .widget(screen.tree.find("NpcPic").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(screen
            .tree
            .widget(screen.tree.find("ImgHead").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
    }

    let head_only_raw = b"[Main]\n._WndType=WndWindow\nLeft=100\nTop=200\nWidth=400\nHeight=160\n\
        [Info]\n._WndType=WndText\n._Parent=Main\nLeft=80\nTop=16\nWidth=300\nHeight=120\n\
        [ImgHead]\n._WndType=WndWindow\n._Parent=Main\nLeft=10\nTop=-145\nWidth=180\nHeight=150\n";
    let head_only_doc = npc_dialog_panel::prepare_legacy_npc_talk_layout(&parse_layout(
        head_only_raw,
        PROMPT2_INI_HASH,
    ));
    let mut head_only_shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![head_only_doc]),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(head_only_shell.open(LEGACY_NPC_TALK_INFO2_HASH));
    npc_dialog_panel::bind_legacy_npc_dialog_widgets(&mut head_only_shell.screens_mut()[0], |_| {
        true
    });
    npc_dialog_panel::sync_talk_portrait_widget(
        &mut head_only_shell,
        Some(r"\spr\Ui3\npc\hero.spr"),
        Some(2001),
        |_| true,
    );
    let screen = &head_only_shell.screens()[0];
    let main = screen.tree.widget(screen.root).unwrap().absolute;
    let head = screen
        .tree
        .widget(screen.tree.find("ImgHead").expect("ImgHead"))
        .unwrap();
    assert_eq!(head.class, WndClass::WndImage);
    assert_eq!(head.local.height, 145);
    assert!(!head.flags.contains(WidgetFlags::HIDDEN));
    assert_eq!(
        head.props.get_text("Image").as_deref(),
        Some(r"\spr\Ui3\npc\hero.spr")
    );
    assert_eq!(head.props.get_text("SpeakerNpcId").as_deref(), Some("2001"));
    assert!(head.absolute.intersect(&main).is_empty());
}

#[test]
fn host_s2c_talk_opens_prompt2_syncs_speaker_advances_and_closes() {
    let vfs = real_vfs();
    let metrics = jx2_ui::widgets::FixedMetrics { per_char: 7 };
    let mut host = prompt2_pak_host(&vfs);

    assert!(host
        .shell()
        .loader()
        .by_hash(LEGACY_NPC_TALK_INFO_HASH)
        .is_some());
    assert!(host
        .shell()
        .loader()
        .by_hash(LEGACY_NPC_TALK_INFO2_HASH)
        .is_some());

    spawn_dialog_npc(&mut host, DIALOG_NPC_ID, (0, 0));
    let requested = host
        .world_session_mut()
        .expect("world session")
        .request_talk_to_npc(DIALOG_NPC_ID);
    assert_eq!(requested, Ok(true));

    feed_s2c(
        &mut host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 0,
            color: 0,
            flag1: 0,
            flag2: 2,
            reserved: 0,
            msg: "Page 1|Page 2".to_owned(),
            raw_msg_bytes: Box::default(),
        }),
    );
    host.tick(16);

    {
        let session = host.world_session_mut().expect("world session");
        assert_eq!(
            session.npc_dialog_talk_speaker_npc_id(),
            Some(DIALOG_NPC_ID)
        );
        assert_eq!(session.npc_dialog_talk_portrait_spr(), None);
    }
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_NPC_TALK_INFO2_HASH)
        .expect("提示2.ini (0x9e4a9744) must be open");
    let pic_id = screen.tree.find("NpcPic").expect("NpcPic");
    let head_id = screen.tree.find("ImgHead").expect("ImgHead");
    let info_id = screen.tree.find("Info").expect("Info");
    let pic = screen.tree.widget(pic_id).unwrap();
    assert_eq!(pic.props.get_text("SpeakerNpcId").as_deref(), Some("2001"));
    assert!(pic.flags.contains(WidgetFlags::HIDDEN));
    assert!(screen
        .tree
        .widget(head_id)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
    assert_eq!(
        screen
            .tree
            .widget(info_id)
            .and_then(|w| w.props.get_text("$Text"))
            .as_deref(),
        Some("Page 1")
    );

    let enter1 = host.handle_input(&key_down(KeyCode::Enter), 30, &metrics);
    assert!(enter1.consumed);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_NPC_TALK_INFO2_HASH));
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_NPC_TALK_INFO2_HASH)
        .unwrap();
    assert_eq!(
        screen
            .tree
            .widget(info_id)
            .and_then(|w| w.props.get_text("$Text"))
            .as_deref(),
        Some("Page 2")
    );
    assert_eq!(
        screen
            .tree
            .widget(pic_id)
            .and_then(|w| w.props.get_text("SpeakerNpcId"))
            .as_deref(),
        Some("2001")
    );

    let enter2 = host.handle_input(&key_down(KeyCode::Enter), 40, &metrics);
    assert!(enter2.consumed);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_NPC_TALK_INFO2_HASH));
    assert_eq!(
        host.world_session_mut()
            .unwrap()
            .npc_dialog_talk_speaker_npc_id(),
        None
    );
}
