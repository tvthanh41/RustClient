use std::path::Path;
use std::time::Instant;
use jx2_render::{
    GraphicsContext, MapList, RenderConfig, WorldMapScene, WorldMpsCoord,
    RegionCoord,
};
use jx2_vfs::{PakArchive, VirtualFileSystem, VfsConfig, FindFileMode};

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

    let raw_map_list = vfs.read_file(r"\maps\map_list.ini").expect("Read map_list.ini");
    let map_list = MapList::parse(&raw_map_list).expect("Parse map_list.ini");
    let bj_entry = map_list.get(200).expect("Map 200 Bianjing");

    let render_config = RenderConfig::default();
    let ctx = GraphicsContext::new_headless(1024, 768, render_config).expect("Headless ctx");
    println!("Device limits: max_texture_dimension_2d = {}", ctx.device().limits().max_texture_dimension_2d);

    let t0 = Instant::now();
    let mut scene = WorldMapScene::open_map(&vfs, bj_entry, 1024, 768, Some(&ctx), None)
        .expect("Open map 200");
    println!("open_map took: {:?}", t0.elapsed());
    println!("Atlas allocation count: {}", scene.atlas.packer().allocation_count());

    // Move to Region (92, 88) as in user screenshot
    let target_mps = WorldMpsCoord::new(46283, 89241, 0);
    scene.camera_controller.set_follow_target(target_mps);

    // Check total unique SPRs across all regions in Map 200
    let mut unique_ground_tiles = std::collections::HashSet::new();
    let mut unique_ground_objs = std::collections::HashSet::new();
    let mut unique_buildin_objs = std::collections::HashSet::new();

    let wor = scene.grid.wor().clone();
    for ry in wor.rect_top..=wor.rect_bottom {
        for rx in wor.rect_left..=wor.rect_right {
            let coord = RegionCoord::new(rx, ry);
            if let Ok(reg) = scene.grid.load_region_from_vfs(&vfs, coord) {
                for t in &reg.ground_tiles {
                    unique_ground_tiles.insert((t.spr_path_bytes.clone(), t.frame_index));
                }
                for o in &reg.ground_objects {
                    unique_ground_objs.insert((o.spr_path_bytes.clone(), o.frame_index));
                }
                for b in &reg.buildin_objects {
                    unique_buildin_objs.insert((b.spr_path_bytes.clone(), b.frame_index));
                }
            }
        }
    }
    println!(
        "Map 200 Entire World: {} unique ground tiles, {} unique ground objs, {} unique buildin objs",
        unique_ground_tiles.len(), unique_ground_objs.len(), unique_buildin_objs.len()
    );

    let mut current_mps = target_mps;
    for step in 0..20 {
        current_mps.x += 256;
        current_mps.y += 512;
        scene.camera_controller.set_follow_target(current_mps);
        let tf = Instant::now();
        let quads = scene.step_and_prepare_batches(&vfs, Some(ctx.queue()), 0.016)
            .expect("step_and_prepare_batches");
        let elapsed = tf.elapsed();
        println!(
            "Walk step {}: pos = ({}, {}), quads = {}, atlas allocs = {}, elapsed = {:?}",
            step, current_mps.x, current_mps.y, quads, scene.atlas.packer().allocation_count(), elapsed
        );
    }
    println!("--- WALKING BACK TO START ---");
    for step in 0..20 {
        current_mps.x -= 256;
        current_mps.y -= 512;
        scene.camera_controller.set_follow_target(current_mps);
        let tf = Instant::now();
        let quads = scene.step_and_prepare_batches(&vfs, Some(ctx.queue()), 0.016)
            .expect("step_and_prepare_batches");
        let elapsed = tf.elapsed();
        println!(
            "Return step {}: pos = ({}, {}), quads = {}, atlas allocs = {}, elapsed = {:?}",
            step, current_mps.x, current_mps.y, quads, scene.atlas.packer().allocation_count(), elapsed
        );
    }
}
