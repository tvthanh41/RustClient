use jx2_render::{
    GraphicsContext, MapList, RegionCoord, RenderConfig, WorldMapScene, WorldMpsCoord,
};
use jx2_vfs::{FindFileMode, PakArchive, VfsConfig, VirtualFileSystem};
use std::path::Path;

const CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

#[test]
fn test_bianjing_performance_and_atlas_capacity() {
    let client_path = Path::new(CLIENT_DIR);
    if !client_path.exists() {
        return;
    }

    let vfs_config = VfsConfig {
        root_dir: client_path.to_path_buf(),
        package_ini_name: "package.ini".to_string(),
        find_mode: FindFileMode::DiskFirst,
    };
    let mut vfs = VirtualFileSystem::init(vfs_config).expect("VFS init");
    for pak_name in ["maps.pak", "settings.pak"] {
        let pak_path = client_path.join("data").join(pak_name);
        if pak_path.exists() {
            if let Ok(pak) = PakArchive::open(&pak_path) {
                vfs.add_package(pak);
            }
        }
    }

    let raw_map_list = vfs
        .read_file(r"\maps\map_list.ini")
        .expect("Read map_list.ini");
    let map_list = MapList::parse(&raw_map_list).expect("Parse map_list.ini");
    let cd_entry = map_list.get(300).expect("Map 300 Chengdu");

    let render_config = RenderConfig::default();
    let ctx = GraphicsContext::new_headless(1024, 768, render_config).expect("Headless ctx");
    println!(
        "Device limits: max_texture_dimension_2d = {}",
        ctx.device().limits().max_texture_dimension_2d
    );

    let mut cd_scene =
        WorldMapScene::open_map(&vfs, cd_entry, 1024, 768, Some(&ctx), None).expect("Open map 300");
    // Move to Region (122, 108) as in user screenshot
    let cd_target_mps = WorldMpsCoord::new(61201, 110149, 0);
    cd_scene.camera_controller.set_follow_target(cd_target_mps);
    cd_scene
        .step_and_prepare_batches(&vfs, Some(ctx.queue()), 0.016)
        .expect("step");

    let reg_122_108 = cd_scene
        .grid
        .get_region(RegionCoord::new(122, 108))
        .expect("Reg 122, 108");
    println!(
        "Reg (122, 108) ground tiles: {}",
        reg_122_108.ground_tiles.len()
    );
    let mut heights = std::collections::HashSet::new();
    let mut widths = std::collections::HashSet::new();
    for t in &reg_122_108.ground_tiles {
        let key = jx2_render::TileAtlasKey::from_path_bytes(&t.spr_path_bytes, t.frame_index);
        if let Some(alloc) = cd_scene.atlas.packer().get(&key) {
            widths.insert(alloc.width);
            heights.insert(alloc.height);
        }
    }
    println!("Tile widths: {:?}, heights: {:?}", widths, heights);
    let _ = ctx.device().poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: None,
    });
}
