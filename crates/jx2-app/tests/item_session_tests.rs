use std::path::Path;
use std::sync::Arc;

use jx2_app::{GameSession, ItemSessionSetupError};
use jx2_item::{default_profile_rooms, EquipmentSlot, ItemKey, RoomSpec, ROOM_BAG, ROOM_EQUIP};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn item_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-14-06-01: real client folder missing: {REAL_CLIENT_DIR}"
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
            "TASK-14-06-01: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-14-06-01: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

#[test]
fn configure_items_initializes_accessors_and_preserves_state_on_error() {
    let vfs = item_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);

    assert!(session.inventory().is_none());
    assert!(session.item_catalog().is_none());
    assert!(session.equipment_view().is_none());

    let rooms = default_profile_rooms();
    let slots = vec![EquipmentSlot::new(0), EquipmentSlot::new(2)];
    session
        .configure_items(&vfs, &rooms, &slots)
        .expect("configure_items should succeed with valid catalog and rooms");

    let inventory = session
        .inventory()
        .expect("inventory accessor should be populated");
    assert!(inventory.room_view(ROOM_BAG).is_some());
    assert!(inventory.room_view(ROOM_EQUIP).is_some());

    let catalog = session
        .item_catalog()
        .expect("item_catalog accessor should be populated");
    assert!(
        catalog
            .get(ItemKey {
                genre: 0,
                detail: 0,
                particular: 1,
            })
            .is_some(),
        "catalog should contain weapon entry (0, 0, 1)"
    );

    let equip_view = session
        .equipment_view()
        .expect("equipment_view accessor should be populated");
    assert!(equip_view.equipped(EquipmentSlot::new(0)).is_none());
    assert!(equip_view.equipped(EquipmentSlot::new(2)).is_none());

    let duplicate_rooms = vec![
        RoomSpec {
            room: ROOM_BAG,
            width: 5,
            height: 12,
        },
        RoomSpec {
            room: ROOM_BAG,
            width: 5,
            height: 12,
        },
    ];
    let err = session
        .configure_items(&vfs, &duplicate_rooms, &slots)
        .expect_err("duplicate room should fail");
    assert!(matches!(err, ItemSessionSetupError::Inventory(_)));

    assert!(
        session.inventory().is_some(),
        "prior inventory should be preserved on error"
    );
    assert!(
        session.item_catalog().is_some(),
        "prior item_catalog should be preserved on error"
    );
    assert!(
        session.equipment_view().is_some(),
        "prior equipment_view should be preserved on error"
    );
    assert!(
        session.inventory().unwrap().room_view(ROOM_EQUIP).is_some(),
        "prior rooms should remain intact on error"
    );
}
