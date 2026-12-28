use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_screens::host::{open_legacy_sprite_source, world_item_layouts, ScreenHost};
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{
    compose_legacy_f3_layout, load_layout_from_pak, prepare_legacy_f4_layout, DawnUiShell,
    LayoutLoader, LEGACY_F3_EQUIP_HASH, LEGACY_F3_FRAME_HASH, LEGACY_F3_TAB1_BASE_INFO_HASH,
    LEGACY_F3_TAB2_PET_HASH, LEGACY_F3_TAB3_MASTER_PRENTICE_HASH, LEGACY_F3_TAB4_MARRIAGE_HASH,
    LEGACY_F4_INVENTORY_HASH,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

pub(super) const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
pub(super) const VIEWPORT: (u32, u32) = (800, 600);

fn real_client_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    let data_dir = client_path.join("data");
    assert!(
        data_dir.exists(),
        "real client data folder missing: {}",
        data_dir.display()
    );
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn load_pak_layout(ui_paks: &[PakArchive], hash: u32) -> jx2_ui::LayoutDoc {
    ui_paks
        .iter()
        .find(|pak| pak.contains_hash(hash))
        .and_then(|pak| load_layout_from_pak(pak, hash).ok())
        .unwrap_or_else(|| panic!("missing legacy layout 0x{hash:08x}"))
}

pub(super) fn build_f3_paperdoll_host(
    strip_role_img: bool,
) -> (
    ScreenHost,
    Arc<VirtualFileSystem>,
    Rc<RefCell<PakSpriteSource>>,
) {
    let client_path = Path::new(REAL_CLIENT_DIR);
    let data_dir = client_path.join("data");
    let vfs = real_client_vfs();
    let pak_source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAK sprite source must exist");

    let ui_paks: Vec<PakArchive> = ["shiina.pak", "ui.pak"]
        .iter()
        .filter_map(|name| PakArchive::open(data_dir.join(name)).ok())
        .collect();
    let frame = load_pak_layout(&ui_paks, LEGACY_F3_FRAME_HASH);
    let mut equip = load_pak_layout(&ui_paks, LEGACY_F3_EQUIP_HASH);
    if strip_role_img {
        equip
            .sections
            .retain(|sec| !sec.name.eq_ignore_ascii_case("RoleImg"));
    }
    let tab1 = load_pak_layout(&ui_paks, LEGACY_F3_TAB1_BASE_INFO_HASH);
    let tab2 = load_pak_layout(&ui_paks, LEGACY_F3_TAB2_PET_HASH);
    let tab3 = load_pak_layout(&ui_paks, LEGACY_F3_TAB3_MASTER_PRENTICE_HASH);
    let tab4 = load_pak_layout(&ui_paks, LEGACY_F3_TAB4_MARRIAGE_HASH);
    let legacy_f3 = compose_legacy_f3_layout(
        &frame,
        &equip,
        [Some(&tab1), Some(&tab2), Some(&tab3), Some(&tab4)],
    );
    let legacy_f4 = prepare_legacy_f4_layout(&load_pak_layout(&ui_paks, LEGACY_F4_INVENTORY_HASH));

    let mut docs = world_item_layouts();
    docs.push(legacy_f3);
    docs.push(legacy_f4);

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation init");
    let session = GameSession::new(sim);
    let mut loader = LayoutLoader::from_docs(docs);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(
        loader,
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    shell.set_sprite_dimensions(Box::new(Rc::clone(&pak_source)));
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.set_world_vfs(Arc::clone(&vfs));
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");
    (host, vfs, pak_source)
}
