use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_item::ROOM_BAG;
use jx2_protocol::item::{ItemGridCoord, S2cItemRemove, S2cItemSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_screens::host::{world_item_layouts, ScreenHost, LEGACY_QUICKBAR_HASH};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{parse_layout, DawnUiShell, LayoutLoader, RectI, SpriteKey};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::WorldSimulation;

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const POTION_SPR: &str = r"\spr\item\med\potion.spr";

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(1);

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn with_potion_catalog() -> Self {
        let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_quickbar_item_icons_test_{}_{}",
            std::process::id(),
            id
        ));
        let item_dir = root.join("settings").join("item");
        fs::create_dir_all(&item_dir).expect("create temp settings/item dir");

        // 19 columns (0..=18): name, genre, detail, particular, weight, price, stack_cap, ... col[18]=resource_path
        let mut row = vec![""; 19];
        row[0] = "HealthPotion";
        row[1] = "1";
        row[2] = "0";
        row[3] = "10";
        row[4] = "1";
        row[5] = "50";
        row[6] = "99";
        row[18] = POTION_SPR;
        let tsv = format!(
            "Name\tGenre\tDetail\tParticular\tWeight\tPrice\tStack\tc7\tc8\tc9\tc10\tc11\tc12\tc13\tc14\tc15\tc16\tc17\tRes\n{}\n",
            row.join("\t")
        );
        fs::write(item_dir.join("usable.txt"), tsv.as_bytes()).expect("write usable.txt");
        Self { root }
    }

    fn vfs(&self) -> Arc<VirtualFileSystem> {
        let client_path = Path::new(REAL_CLIENT_DIR);
        assert!(
            client_path.exists(),
            "real client folder missing: {REAL_CLIENT_DIR}"
        );
        let data_dir = client_path.join("data");
        let mut vfs = VirtualFileSystem::new(&self.root, FindFileMode::DiskFirst);
        for pak_name in ["settings.pak", "settings_c.pak", "ui.pak", "image.pak"] {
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
    }
}

impl Drop for TempVfsDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn make_legacy_quickbar_host(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
    let quickbar_doc = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=200\nTop=540\nWidth=400\nHeight=44\nBoxIntervalX=42\n\
          [MainBox_0]\n._WndType=WndObjectBox\n._Parent=Main\nLeft=50\nTop=4\nWidth=36\nHeight=36\n",
        LEGACY_QUICKBAR_HASH,
    );
    let mut docs = world_item_layouts();
    docs.push(quickbar_doc);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_QUICKBAR_HASH));

    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);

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

fn sync_bag_potion(host: &mut ScreenHost, item_id: u32, x: u8, y: u8, stack_count: u16) {
    let mut sync = S2cItemSync::new(
        item_id,
        1,
        0,
        10,
        1,
        0,
        ItemGridCoord {
            room: ROOM_BAG,
            x,
            y,
        },
    );
    sync.cur_durability = stack_count;
    sync.stack_count = stack_count;
    sync.max_stack_count = 99;
    feed_s2c(host, &ServerPacket::ItemSync(Box::new(sync)));
}

fn expected_slot_rect(col: i32) -> RectI {
    RectI::new(250 + col * 42, 544, 36, 36)
}

#[test]
fn quickbar_item_slot_renders_spr_icon_and_bottom_right_stack_count() {
    let dir = TempVfsDir::with_potion_catalog();
    let vfs = dir.vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = make_legacy_quickbar_host(&vfs);

    let potion_id = 7001_u32;
    sync_bag_potion(&mut host, potion_id, 0, 0, 5);
    assert!(host
        .world_session_mut()
        .unwrap()
        .assign_quickbar(0, 0, 5, 0, potion_id as i32)
        .is_some());

    let draw = host.draw_list(10, &metrics);
    let slot0 = expected_slot_rect(0);
    let expected_key = SpriteKey::from_path_bytes(POTION_SPR.as_bytes(), 0);

    assert!(
        draw.quads()
            .any(|q| q.key == expected_key && q.dst == slot0),
        "Quickbar slot 0 must emit potion .spr quad inside {slot0:?}"
    );
    assert!(
        draw.texts().any(|t| {
            t.text.as_ref() == "5"
                && t.rect == slot0
                && t.h_align == 2
                && t.v_align == 2
                && t.font == 11
                && t.color == [255, 255, 255]
                && t.border == Some([0, 0, 0])
        }),
        "Quickbar slot 0 must render stack count \"5\" bottom-right"
    );
    assert!(
        !draw
            .texts()
            .any(|t| t.text.as_ref() == "7001" && t.rect == slot0),
        "resolved potion icon must not render raw numeric item_id fallback text"
    );
}

#[test]
fn quickbar_item_quantity_one_omits_stack_count_and_consumed_item_falls_back_to_solid() {
    let dir = TempVfsDir::with_potion_catalog();
    let vfs = dir.vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = make_legacy_quickbar_host(&vfs);

    let single_potion_id = 7002_u32;
    let consumed_potion_id = 7003_u32;
    sync_bag_potion(&mut host, single_potion_id, 0, 0, 1);
    sync_bag_potion(&mut host, consumed_potion_id, 1, 0, 3);
    {
        let session = host.world_session_mut().unwrap();
        assert!(session
            .assign_quickbar(0, 1, 5, 0, single_potion_id as i32)
            .is_some());
        assert!(session
            .assign_quickbar(0, 2, 5, 0, consumed_potion_id as i32)
            .is_some());
    }

    // Consume/remove item 7003 from inventory so slot 2 now references a missing item_id.
    feed_s2c(
        &mut host,
        &ServerPacket::ItemRemove(S2cItemRemove {
            item_id: consumed_potion_id,
        }),
    );

    let draw = host.draw_list(20, &metrics);
    let slot1 = expected_slot_rect(1);
    let slot2 = expected_slot_rect(2);
    let expected_key = SpriteKey::from_path_bytes(POTION_SPR.as_bytes(), 0);

    // Slot 1: quantity == 1 renders .spr icon and omits stack count text.
    assert!(
        draw.quads()
            .any(|q| q.key == expected_key && q.dst == slot1),
        "Quickbar slot 1 must render potion .spr icon for quantity == 1"
    );
    assert!(
        !draw
            .texts()
            .any(|t| t.rect == slot1 && t.h_align == 2 && t.v_align == 2),
        "Quickbar slot 1 must omit bottom-right stack count when quantity == 1"
    );

    // Slot 2: consumed/missing item_id falls back cleanly to SpriteKey::SOLID box without panicking.
    assert!(
        !draw
            .quads()
            .any(|q| q.key == expected_key && q.dst == slot2),
        "consumed item slot must not render potion .spr icon"
    );
    assert!(
        draw.quads()
            .any(|q| q.key == SpriteKey::SOLID && q.dst == slot2),
        "consumed item slot must fall back to SpriteKey::SOLID box"
    );
    assert!(
        !draw
            .texts()
            .any(|t| t.rect == slot2 && t.h_align == 2 && t.v_align == 2),
        "consumed item slot must not render a stack count"
    );
}
