use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_item::ItemKey;
use jx2_nav::{MapRegionRect, ObstacleGrid, WorldPathGraph};
use jx2_protocol::npc::S2cSyncWorld;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_screens::host::{world_item_layouts, ScreenHost, ITEM_LINK_TOOLTIP_DRAW_TAG};
use jx2_screens::script_bridge::{parse_rich_text_link_script, RichTextLinkCommand};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{parse_layout, DawnUiShell, DrawItem, LayoutDoc, LayoutLoader, ShellResult};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const VIEWPORT: (u32, u32) = (1024, 768);
const RICH_TEXT_PANEL_HASH: u32 = 0x4A58_9929;

#[test]
fn parse_rich_text_link_script_handles_open_actionpoint_item_and_rejects_malformed() {
    let cases = [
        (
            "  Open([[options]])  ",
            RichTextLinkCommand::OpenTarget("options".into()),
        ),
        (
            "ActionPoint('Zhao')",
            RichTextLinkCommand::ActionPoint {
                npc_name: "Zhao".into(),
                action: String::new(),
            },
        ),
        (
            "ActionPoint('Zhao,talk')",
            RichTextLinkCommand::ActionPoint {
                npc_name: "Zhao".into(),
                action: "talk".into(),
            },
        ),
        (
            r"ActionPoint('Zhao\'s Envoy,talk')",
            RichTextLinkCommand::ActionPoint {
                npc_name: r"Zhao\'s Envoy".into(),
                action: "talk".into(),
            },
        ),
        (
            "ActionPoint('TargetNpc,talk,200,512,512')",
            RichTextLinkCommand::ActionPoint {
                npc_name: "TargetNpc".into(),
                action: "talk,200,512,512".into(),
            },
        ),
        (
            "InspectItem(0,2,10)",
            RichTextLinkCommand::InspectItem {
                genre: 0,
                detail: 2,
                particular: 10,
            },
        ),
    ];
    for (script, expected) in cases {
        assert_eq!(
            parse_rich_text_link_script(script),
            Some(expected),
            "{script}"
        );
    }
    for script in [
        "Open([[]])",
        "Open([[ ]])",
        "Open([[options]]])",
        "Open([[options]]); Open([[map]])",
        "Open([[help]], [[Title]])",
        "ActionPoint('')",
        "ActionPoint('Zhao'); ActionPoint('Li')",
        "ActionPoint('Zhao', 'talk')",
        r"ActionPoint('Zhao\')",
        r"ActionPoint('Zhao\\'); ActionPoint('Li')",
        "ActionPoint(',talk')",
        "InspectItem(999,0,0)",
        "InspectItem(1,2,65536)",
        "InspectItem(1,2)",
        "InspectItem(1,2,3,4)",
        "Switch([[map]])",
    ] {
        assert_eq!(parse_rich_text_link_script(script), None, "{script}");
    }
}

fn item_vfs() -> Arc<VirtualFileSystem> {
    let client_dir = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    let mut vfs = VirtualFileSystem::new(client_dir, FindFileMode::PakFirst);
    for name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let path = client_dir.join("data").join(name);
        let archive = PakArchive::open(&path)
            .unwrap_or_else(|err| panic!("cannot open {}: {err}", path.display()));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn world_host_with_extra(vfs: &Arc<VirtualFileSystem>, extra: Option<LayoutDoc>) -> ScreenHost {
    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("initialize world simulation");
    let session = GameSession::new(sim);
    let extra_hash = extra.as_ref().map(|doc| doc.hash);
    let mut layouts = world_item_layouts();
    layouts.extend(extra);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(layouts),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    if let Some(hash) = extra_hash {
        assert!(shell.open(hash));
    }
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, vfs, None)
        .expect("attach world items");
    host
}

fn weapon_from_catalog(host: &mut ScreenHost) -> (ItemKey, String) {
    let catalog = host.world_session_mut().unwrap().item_catalog().unwrap();
    for detail in 0..15 {
        for particular in 1..200 {
            let key = ItemKey {
                genre: 0,
                detail,
                particular,
            };
            if let Some(template) = catalog.get(key) {
                if !template.name().is_empty() {
                    return (key, template.name().to_owned());
                }
            }
        }
    }
    panic!("no weapon in item catalog");
}

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher.encode_s2c(packet).expect("encode S2C fixture");
    assert!(host.world_session_mut().unwrap().feed_network_frame(&bytes));
}

fn set_up_cross_map_navigation(host: &mut ScreenHost) {
    feed_s2c(
        host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    let session = host.world_session_mut().unwrap();
    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 2, 2));
    for ry in 0..=2 {
        for rx in 0..=2 {
            grid.insert_raw_region(RegionCoord::new(rx, ry), [[0u8; 32]; 16]);
        }
    }
    session.sim.world.obstacle_grid = Some(grid);
    let graph = WorldPathGraph::parse(
        "SourceMapId\tTargetMapId\tType\tSourceScriptFile\tPosition_0\n\
         100\t200\t3\t\\script\\trap\\100_200.lua\t10;10\n",
        None,
    )
    .expect("parse fixture graph");
    session.attach_world_path(graph);
    feed_s2c(
        host,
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
            field_1f: 0,
            life: 100,
            field_27: 0,
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 64,
            map_y: 64,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Hero".into(),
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

fn click(host: &mut ScreenHost, y: f32, now_ms: u32, metrics: &FixedMetrics) -> ShellResult {
    let logical = (106.0, y);
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (106.0, f64::from(y)),
            logical,
        },
        now_ms,
        metrics,
    );
    let result = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical,
        },
        now_ms + 1,
        metrics,
    );
    host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical,
        },
        now_ms + 2,
        metrics,
    );
    result
}

#[test]
fn rich_text_link_clicks_dispatch_actionpoint_url_and_item() {
    let vfs = item_vfs();
    let (key, weapon_name) = weapon_from_catalog(&mut world_host_with_extra(&vfs, None));
    let layout = format!(
        "[Main]\nLeft=100\nTop=100\nWidth=200\nHeight=100\n\
         [Rich]\n._WndType=WndRichText\n._Parent=Main\nLeft=0\nTop=0\nWidth=200\nHeight=100\n\
         Font=12\nMultiLine=1\n$Text=<URL=options>Opt</URL><enter>\
         <ActionPoint=TargetNpc,talk,200,512,512>Go</ActionPoint><enter>\
         <item={},{},{}>Sword</item>\n",
        key.genre, key.detail, key.particular,
    );
    let doc = parse_layout(layout.as_bytes(), RICH_TEXT_PANEL_HASH);
    let mut host = world_host_with_extra(&vfs, Some(doc));
    let metrics = FixedMetrics { per_char: 7 };
    set_up_cross_map_navigation(&mut host);

    assert!(!host.shell().has_modal());
    let result = click(&mut host, 106.0, 10, &metrics);
    assert!(result.consumed && result.redraw);
    assert!(host.shell().has_modal(), "URL must open the options modal");
    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        20,
        &metrics,
    );
    assert!(!host.shell().has_modal());

    assert!(!host.world_session().unwrap().has_active_cross_map_plan());
    let result = click(&mut host, 118.0, 30, &metrics);
    assert!(result.consumed && result.redraw);
    let session = host.world_session().unwrap();
    assert!(session.has_active_cross_map_plan());
    assert_eq!(
        session
            .auto_move
            .cross_map_plan()
            .unwrap()
            .expected_next_map_id(),
        Some(200)
    );

    let item_tooltip_visible = |host: &ScreenHost, now_ms| {
        host.draw_list(now_ms, &metrics).items.iter().any(|item| {
            matches!(item, DrawItem::Text(line)
                if line.widget == ITEM_LINK_TOOLTIP_DRAW_TAG && line.text.as_ref() == weapon_name)
        })
    };
    assert!(!item_tooltip_visible(&host, 35));
    let result = click(&mut host, 130.0, 40, &metrics);
    assert!(result.consumed && result.redraw);
    assert!(
        item_tooltip_visible(&host, 42),
        "item link must show {weapon_name}"
    );
}
