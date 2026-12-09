use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::GameSession;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, S2cSyncWorld, ServerPacket};
use jx2_screens::host::{open_legacy_sprite_source, world_item_layouts, ScreenHost};
use jx2_screens::npc_dialog_panel::{self, LEGACY_GET_STRING_HASH, LEGACY_NPC_MSG_SEL_HASH};
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{load_layout_from_pak, DawnUiShell, LayoutLoader};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const LOCAL_PLAYER_ID: u32 = 1001;

pub fn real_vfs() -> Arc<VirtualFileSystem> {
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

pub fn legacy_pak_host(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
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

pub fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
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

pub fn bind_local_player(host: &mut ScreenHost) {
    bind_local_player_at(host, (0, 0));
}

pub fn bind_local_player_at(host: &mut ScreenHost, mps: (i32, i32)) {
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

pub fn mouse_down(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseDown {
        button: MouseButton::Left,
        logical: pos,
    }
}
