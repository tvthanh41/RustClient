use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::GameSession;
use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcSyncWithoutPos, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_screens::host::{startup_shell, world_item_layouts, ScreenHost};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{DawnUiShell, DrawItem, DrawList, LayoutLoader, RectI, SpriteKey, UiQuad};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcDoing, WorldMpsCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const PANEL_TINT: [u8; 4] = [21, 34, 48, 224];
const LOCAL_TINT: [u8; 4] = [124, 233, 205, 255];
const MONSTER_TINT: [u8; 4] = [247, 162, 107, 255];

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

fn world_host(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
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

fn sync_world(host: &mut ScreenHost) {
    feed_s2c(
        host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: 0x0003_0003,
            weather: 0,
            reserved: [0; 4],
        }),
    );
}

fn player_normal(host: &mut ScreenHost, player_id: u32, map_x: i32, map_y: i32, state_flags: u16) {
    feed_s2c(
        host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 40,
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
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x,
            map_y,
            state_flags,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: format!("Player{player_id}"),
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
}

fn npc_normal(host: &mut ScreenHost, id: u32, kind: u8, mps_x: u32, mps_y: u32) {
    feed_s2c(
        host,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id,
            position: PackedNpcPosition {
                mps_x,
                mps_y,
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
            name: format!("Npc{id}"),
        })),
    );
}

fn solid_quads_with_tint(list: &DrawList, tint: [u8; 4]) -> Vec<&UiQuad> {
    list.items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Quad(quad) if quad.key == SpriteKey::SOLID && quad.tint == tint => Some(quad),
            _ => None,
        })
        .collect()
}

#[test]
fn minimap_moves_with_the_confirmed_player() {
    let metrics = FixedMetrics { per_char: 7 };

    // Startup mode emits no minimap panel quad.
    let startup_host = ScreenHost::new(VIEWPORT, startup_shell(VIEWPORT));
    let startup_list = startup_host.draw_list(0, &metrics);
    assert!(solid_quads_with_tint(&startup_list, PANEL_TINT).is_empty());

    // Attached world before local login emits no minimap panel quad.
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    assert!(host.shell().screens().is_empty());
    let pre_login_list = host.draw_list(0, &metrics);
    assert!(solid_quads_with_tint(&pre_login_list, PANEL_TINT).is_empty());

    // Seed region (3, 3), local player, visible monsters, hidden monster, and unknown entity.
    // Minimap scale is 1/16 px/MPS on X and 1/32 px/MPS on Y:
    // - 2001 at (+320, -320) MPS => (+20, -10) px -> (754, 56), quad (753, 55, 3, 3)
    // - 2002 at (+800, 0) MPS    => (+50, 0) px   -> (784, 66), outside [684, 784)
    sync_world(&mut host);
    player_normal(&mut host, 1001, 1568, 3520, 0x0001);
    npc_normal(&mut host, 2001, 4, 1888, 3200);
    npc_normal(&mut host, 2002, 4, 2368, 3520);
    npc_normal(&mut host, 2003, 4, 1674, 3208);
    feed_s2c(
        &mut host,
        &ServerPacket::NpcSyncWithoutPos(S2cNpcSyncWithoutPos {
            id: 4001,
            npc_setting_idx: 0xFFFF_0001,
            mps_x: 1679,
            mps_y: 3210,
            life_percent: 100,
            duration_s: 10,
            state_raw: [0; 8],
        }),
    );

    {
        let world = &mut host.world_session_mut().unwrap().sim.world;
        for dw_id in [2003, 4001] {
            let key = world.get_by_dw_id(dw_id).expect("seeded entity");
            let entity = world.get_mut(key).unwrap();
            entity.attr_c2 |= 1;
            entity.doing = NpcDoing::Death;
        }
    }

    let expected_panel = RectI::new(684, 16, 100, 100);
    let list1 = host.draw_list(1, &metrics);
    let panels = solid_quads_with_tint(&list1, PANEL_TINT);
    assert_eq!(panels.len(), 1);
    assert_eq!(panels[0].dst, expected_panel);
    assert_eq!(panels[0].scissor, expected_panel);

    let locals = solid_quads_with_tint(&list1, LOCAL_TINT);
    assert_eq!(locals.len(), 1);
    assert_eq!(locals[0].dst, RectI::new(732, 64, 5, 5));

    let monsters = solid_quads_with_tint(&list1, MONSTER_TINT);
    assert_eq!(monsters.len(), 1);
    assert_eq!(monsters[0].dst, RectI::new(753, 55, 3, 3));

    // Move local player +160 MPS on X (+10 px) to (1728, 3520): 2001 shifts left by 10 px, 2002 enters at +40 px.
    {
        let world = &mut host.world_session_mut().unwrap().sim.world;
        let local_key = world.get_by_dw_id(1001).unwrap();
        world
            .set_entity_mps_pos(local_key, WorldMpsCoord::new_2d(1728, 3520))
            .unwrap();
    }
    let list2 = host.draw_list(2, &metrics);
    let locals2 = solid_quads_with_tint(&list2, LOCAL_TINT);
    assert_eq!(locals2.len(), 1);
    assert_eq!(locals2[0].dst, RectI::new(732, 64, 5, 5));

    let monsters2: Vec<RectI> = solid_quads_with_tint(&list2, MONSTER_TINT)
        .into_iter()
        .map(|q| q.dst)
        .collect();
    assert_eq!(monsters2.len(), 2);
    assert!(monsters2.contains(&RectI::new(743, 55, 3, 3)));
    assert!(monsters2.contains(&RectI::new(773, 65, 3, 3)));

    // Move 2002 to +784 MPS (+49 px) at (2512, 3520): center (783, 66) clips quad to (782, 65, 2, 3).
    {
        let world = &mut host.world_session_mut().unwrap().sim.world;
        let k2002 = world.get_by_dw_id(2002).unwrap();
        world
            .set_entity_mps_pos(k2002, WorldMpsCoord::new_2d(2512, 3520))
            .unwrap();
    }
    let list3 = host.draw_list(3, &metrics);
    let monsters3 = solid_quads_with_tint(&list3, MONSTER_TINT);
    assert_eq!(monsters3.len(), 2);
    let clipped = monsters3
        .iter()
        .find(|q| q.dst == RectI::new(782, 65, 2, 3))
        .expect("clipped 2002 quad");
    assert_eq!(clipped.scissor, expected_panel);

    // Passive minimap does not consume clicks when no shell windows are open.
    let down = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (734.0, 66.0),
        },
        4,
        &metrics,
    );
    assert!(!down.consumed);
    let up = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (734.0, 66.0),
        },
        5,
        &metrics,
    );
    assert!(!up.consumed);
    assert!(host.shell().screens().is_empty());
}
