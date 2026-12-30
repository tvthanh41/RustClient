//! Real-PAK seam tests for F4 currency rendering through ScreenHost.

use std::{path::Path, sync::Arc};

use jx2_app::input::MouseButton;
use jx2_app::{input::InputEvent, keycodes::KeyCode, GameSession};
use jx2_item::ROOM_BAG;
use jx2_protocol::npc::S2cNpcTagValueSync;
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{
    ItemGridCoord, ProtocolDispatcher, S2cItemSync, S2cSyncTaskValue, ServerPacket,
};
use jx2_screens::host::{open_legacy_sprite_source, ScreenHost};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    load_layout_from_pak, prepare_legacy_f4_layout, DawnUiShell, DrawList, LayoutLoader,
    OpenScreen, RectI, UiTextCmd, LEGACY_F4_EXT_BAG_HASH, LEGACY_F4_INVENTORY_HASH,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const CLIENT_ROOT: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const PLAYER_ID: u32 = 2001;
const NOW_MS: u32 = 100;
const METRICS: FixedMetrics = FixedMetrics { per_char: 7 };
const PREFIX_COLOR: [u8; 3] = [40, 245, 230];
const PREFIX_BORDER: Option<[u8; 3]> = Some([40, 55, 60]);

fn real_host(bag_silver: i32) -> ScreenHost {
    let root = Path::new(CLIENT_ROOT);
    let data = root.join("data");
    let mut vfs = VirtualFileSystem::new(root, FindFileMode::PakFirst);
    for name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak =
            PakArchive::open(data.join(name)).unwrap_or_else(|err| panic!("open {name}: {err}"));
        vfs.add_package(pak);
    }
    let paks = ["update_c.pak", "shiina.pak", "ui.pak"].map(|name| {
        PakArchive::open(data.join(name)).unwrap_or_else(|err| panic!("open {name}: {err}"))
    });
    let docs = [LEGACY_F4_INVENTORY_HASH, LEGACY_F4_EXT_BAG_HASH].map(|hash| {
        let pak = paks
            .iter()
            .find(|pak| pak.contains_hash(hash))
            .expect("shipped F4 layout");
        let doc = load_layout_from_pak(pak, hash).expect("parse F4 layout");
        prepare_legacy_f4_layout(&doc)
    });

    let vfs = Arc::new(vfs);
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("create world simulation");
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(Vec::from(docs)),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    shell.set_sprite_dimensions(Box::new(
        open_legacy_sprite_source(&data)
            .expect("open legacy sprite source")
            .expect("shipped sprites"),
    ));
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(GameSession::new(sim), &vfs, None)
        .expect("attach world items");
    host.set_world_vfs(vfs);
    feed_packet(
        &mut host,
        ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: PLAYER_ID,
            sex: 1,
            figure: 1,
            level: 42,
            camp: 0,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 20,
            stat_17: 20,
            stat_19: 20,
            stat_1b: 20,
            stat_1d: 20,
            field_1f: 1000,
            life: 900,
            field_27: 500,
            mana: 450,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 100,
            map_y: 100,
            state_flags: 0x0001,
            bag_silver,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Hero".to_owned(),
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

fn feed_packet(host: &mut ScreenHost, packet: ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(&packet)
        .expect("encode fixture packet");
    assert!(host.world_session_mut().unwrap().feed_network_frame(&bytes));
}

fn sync_coin(host: &mut ScreenHost) {
    feed_packet(
        host,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: PLAYER_ID,
            pairs: vec![(0x59, 0x01f4), (0x5a, 0x0002)],
        }),
    );
}

fn sync_task(host: &mut ScreenHost, task_id: u32, value: i32) {
    feed_packet(
        host,
        ServerPacket::SyncTaskValue(S2cSyncTaskValue { task_id, value }),
    );
}

fn open_primary_bag(host: &mut ScreenHost) {
    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F4,
            is_repeat: false,
        },
        NOW_MS,
        &METRICS,
    );
}

fn open_extension_bag(host: &mut ScreenHost) {
    let primary = screen(host, LEGACY_F4_INVENTORY_HASH);
    let button = primary.tree.find("BtnExBag").expect("extension bag button");
    let center = primary.tree.widget(button).unwrap().absolute.center();
    let logical = (center.x as f32, center.y as f32);
    let physical = (f64::from(center.x), f64::from(center.y));
    for (offset, event) in [
        InputEvent::MouseMove { physical, logical },
        InputEvent::MouseDown {
            button: MouseButton::Left,
            logical,
        },
        InputEvent::MouseUp {
            button: MouseButton::Left,
            logical,
        },
    ]
    .iter()
    .enumerate()
    {
        host.handle_input(event, NOW_MS + 10 * (offset as u32 + 1), &METRICS);
    }
}

fn screen(host: &ScreenHost, hash: u32) -> &OpenScreen {
    host.shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("screen {hash:#010x} must be open"))
}

fn primary_field<'a>(
    host: &ScreenHost,
    draw: &'a DrawList,
    name: &str,
    relative: RectI,
) -> &'a UiTextCmd {
    let primary = screen(host, LEGACY_F4_INVENTORY_HASH);
    let main = primary.tree.find("MainHead").expect("primary bag root");
    let origin = primary.tree.widget(main).unwrap().absolute;
    let id = primary
        .tree
        .find(name)
        .unwrap_or_else(|| panic!("missing primary field {name}"));
    let rect = RectI::new(
        origin.x + relative.x,
        origin.y + relative.y,
        relative.width,
        relative.height,
    );
    let mut texts = draw
        .texts()
        .filter(|text| text.widget == id && text.rect == rect);
    let text = texts
        .next()
        .unwrap_or_else(|| panic!("missing {name} draw command at {rect:?}"));
    assert!(
        texts.next().is_none(),
        "duplicate {name} draw command at {rect:?}"
    );
    text
}

#[test]
fn f4_coin_displays_32bit_ib_gold_coin_with_prefix_and_ini_style() {
    let mut host = real_host(0);
    sync_coin(&mut host);
    open_primary_bag(&mut host);

    let draw = host.draw_list(NOW_MS, &METRICS);
    let coin = primary_field(&host, &draw, "txtLowYinPiao", RectI::new(23, 340, 100, 12));
    assert_eq!(coin.text.as_ref(), "Tiền Xu: 131572");
    assert_eq!((coin.h_align, coin.v_align, coin.font), (0, 1, 12));
    assert_eq!((coin.color, coin.border), (PREFIX_COLOR, PREFIX_BORDER));
}

#[test]
fn f4_coin_ignores_task_14_and_bag_coin_item() {
    let mut host = real_host(0);
    sync_coin(&mut host);
    sync_task(&mut host, 14, 999);
    feed_packet(
        &mut host,
        ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            6001,
            2,
            1,
            198,
            1,
            0,
            ItemGridCoord::new(ROOM_BAG, 0, 0),
        ))),
    );
    let bag = host
        .world_session()
        .unwrap()
        .inventory()
        .unwrap()
        .room_view(ROOM_BAG)
        .unwrap();
    let placed = bag.cells[0].expect("bag coin item was placed");
    assert_eq!(
        (
            placed.item.key.genre,
            placed.item.key.detail,
            placed.item.key.particular
        ),
        (2, 1, 198)
    );
    open_primary_bag(&mut host);

    let draw = host.draw_list(NOW_MS, &METRICS);
    let coin = primary_field(&host, &draw, "txtLowYinPiao", RectI::new(23, 340, 100, 12));
    assert_eq!(coin.text.as_ref(), "Tiền Xu: 131572");
}

#[test]
fn f4_silver_row_uses_font_14_and_right_alignment() {
    let mut host = real_host(123_456);
    open_primary_bag(&mut host);

    let draw = host.draw_list(NOW_MS, &METRICS);
    for (name, left, width, value, color, h_align) in [
        ("TxtWeight", 30, 70, "0", [190, 190, 190], 0),
        ("TxtGold", 110, 34, "12", [255, 188, 0], 2),
        ("TxtSilver", 164, 20, "34", [255, 255, 255], 2),
        ("TxtCopper", 190, 24, "56", [167, 203, 140], 2),
    ] {
        let field = primary_field(&host, &draw, name, RectI::new(left, 320, width, 14));
        assert_eq!(field.text.as_ref(), value, "{name}");
        assert_eq!(
            (field.font, field.h_align, field.v_align),
            (14, h_align, 0),
            "{name}"
        );
        assert_eq!(
            (field.color, field.border),
            (color, Some([0, 0, 0])),
            "{name}"
        );
    }
}

#[test]
fn f4_jinjuan_and_yinjuan_render_tasks_3138_3139_on_primary_only() {
    let mut host = real_host(123_456);
    sync_coin(&mut host);
    sync_task(&mut host, 3138, 45);
    sync_task(&mut host, 3139, 89);
    open_primary_bag(&mut host);
    open_extension_bag(&mut host);
    let extension = screen(&host, LEGACY_F4_EXT_BAG_HASH);

    let draw = host.draw_list(NOW_MS + 30, &METRICS);
    for (name, top, value) in [
        ("txtJinJuan", 360, "Kim Phiếu 45"),
        ("txtYinJuan", 380, "Ngân Phiếu 89"),
    ] {
        let field = primary_field(&host, &draw, name, RectI::new(23, top, 200, 12));
        assert_eq!(field.text.as_ref(), value);
        assert_eq!((field.h_align, field.v_align, field.font), (0, 1, 12));
        assert_eq!((field.color, field.border), (PREFIX_COLOR, PREFIX_BORDER));
        assert_eq!(
            draw.texts()
                .filter(|text| text.text.as_ref() == value)
                .count(),
            1
        );
    }
    for name in [
        "TxtWeight",
        "TxtGold",
        "TxtSilver",
        "TxtCopper",
        "txtLowYinPiao",
        "txtJinJuan",
        "txtYinJuan",
    ] {
        if let Some(id) = extension.tree.find(name) {
            let rect = extension.tree.widget(id).unwrap().absolute;
            assert!(
                !draw
                    .texts()
                    .any(|text| text.widget == id && text.rect == rect),
                "unexpected {name} draw command on extension bag"
            );
        }
    }
}
