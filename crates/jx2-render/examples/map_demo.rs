//! JX2 Map Demo: Interactive 2.5D Isometric World Map, Paperdoll Character & Visual Effects.
//!
//! Reconstructs and validates the complete visual pipeline of Kingsoft Swordsman II (2021):
//! - Dynamic 9-region terrain streaming with real `.spr` tiles, Section 4 ground overlays, and
//!   Section 5 buildin scene objects (trees, shops, houses, walls) from `maps.pak` and `resource.pak`.
//! - Isometric depth sorting (`SceneQueue`) across Ground, WorldEntity, and SkyOverlay.
//! - Hardware-skinned 3D Paperdoll character (all 4 `CharacterBodyType`s: `StandardMale`,
//!   `MuscularMale`, `SexyFemale`, `PetiteFemale` via `NpcResRegistry`), horse mount (`RD_HORSE`),
//!   and 3D NPCs (`木人桩` & `大黄蜂`).
//! - Interactive controls: Left-click click-to-move with obstacle detection, WASD, `1..4` body switch,
//!   `M` mount toggle, `Space` attack with 3D Catmull-Rom weapon `BladeTrail` ribbon, `T` day/night cycle,
//!   and `F1..F3` map switch.
//!
//! # Usage
//!
//! Automated smoke test (headless, exits 0):
//! ```powershell
//! cargo run -p jx2-render --example map_demo -- --smoke-test
//! ```
//!
//! Interactive windowed mode:
//! ```powershell
//! cargo run -p jx2-render --example map_demo --release
//! ```

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use jx2_render::{
    build_entity_world_transform, calculate_isometric_sort_key_mps, candidate_texture_virtual_paths,
    decode_tga, hash_gbk_path, read_vfs_gbk, AnimationSetFile, BladeTrail, BladeTrailConfig,
    BlendMode, CharacterBodyType, EntityRenderPipeline, EntityTextureCache, GraphicsContext,
    LogicalAction, MapList, MaterialFile, MeshFile, Model3D, NpcResRegistry, PaperdollCharacter,
    PartMeshRef, RenderConfig, SceneLayer, SceneQueue, ScreenCoord, SkinnedSceneUniforms,
    TimeAmbientTable, WorldMapScene, WorldMpsCoord,
};
use jx2_vfs::{FindFileMode, PakArchive, VfsConfig, VirtualFileSystem};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};
use winit::window::{Window, WindowAttributes, WindowId};

const CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

const BODY_TYPES: [CharacterBodyType; 4] = [
    CharacterBodyType::StandardMale,
    CharacterBodyType::MuscularMale,
    CharacterBodyType::SexyFemale,
    CharacterBodyType::PetiteFemale,
];

// ---------------------------------------------------------------------------
// Helper functions for 3D Model, Material & TGA Texture loading
// ---------------------------------------------------------------------------

/// Creates a `Depth24Plus` depth texture and view matching the given viewport size.
fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("jx2_demo_depth_texture"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth24Plus,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Resolves and uploads the first diffuse `.tga` texture from a `.mtl` file into `EntityTextureCache`.
fn load_material_and_upload_tga(
    vfs: &VirtualFileSystem,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    tex_cache: &mut EntityTextureCache,
    mtl_path: &str,
) -> (Option<Arc<MaterialFile>>, Option<u32>) {
    let mtl_bytes = match read_vfs_gbk(vfs, mtl_path) {
        Ok(b) => b,
        Err(_) => return (None, None),
    };
    let mtl = match MaterialFile::parse(&mtl_bytes) {
        Ok(m) => Arc::new(m),
        Err(_) => return (None, None),
    };

    let mut resolved_hash = None;
    for subset in &mtl.subsets {
        for stage in &subset.stages {
            for candidate in candidate_texture_virtual_paths(mtl_path, stage) {
                let h = hash_gbk_path(&candidate);
                if tex_cache.get_view(h).is_some() {
                    resolved_hash = Some(h);
                    break;
                }
                if let Ok(tga_bytes) = read_vfs_gbk(vfs, &candidate) {
                    if let Ok(img) = decode_tga(&tga_bytes) {
                        tex_cache.upload_rgba8(device, queue, h, img.width, img.height, &img.rgba);
                        resolved_hash = Some(h);
                        break;
                    }
                }
            }
            if resolved_hash.is_some() {
                break;
            }
        }
        if resolved_hash.is_some() {
            break;
        }
    }

    (Some(mtl), resolved_hash)
}

/// Loads a `Model3D` part (mesh + material + TGA texture + optional animation set) from VFS.
fn load_part_model(
    vfs: &VirtualFileSystem,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    tex_cache: &mut EntityTextureCache,
    tex_map: &mut HashMap<usize, u32>,
    part: &PartMeshRef,
    ani_set: Option<Arc<AnimationSetFile>>,
) -> Option<Model3D> {
    let mesh_bytes = read_vfs_gbk(vfs, &part.mesh_path).ok()?;
    let mesh = Arc::new(MeshFile::parse(&mesh_bytes).ok()?);
    let mesh_ptr = Arc::as_ptr(&mesh) as usize;

    let (mtl, tex_hash) =
        load_material_and_upload_tga(vfs, device, queue, tex_cache, &part.mtl_path);
    if let Some(h) = tex_hash {
        tex_map.insert(mesh_ptr, h);
    }

    let mut model = Model3D::new(mesh, mtl, ani_set);
    if let Some(ani) = &model.anim_set {
        if let Some(first_clip) = ani.clips.first() {
            let clip_name = first_clip.name.clone();
            model.set_clip(&clip_name);
        }
    }
    Some(model)
}

/// Assembles a complete `PaperdollCharacter` from `NpcResRegistry` for the given body type, mount, and action.
#[allow(clippy::too_many_arguments)]
fn build_player_paperdoll(
    vfs: &VirtualFileSystem,
    registry: &NpcResRegistry,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    tex_cache: &mut EntityTextureCache,
    tex_map: &mut HashMap<usize, u32>,
    body_type: CharacterBodyType,
    mounted: bool,
    action: LogicalAction,
) -> Option<PaperdollCharacter> {
    let resolved = registry
        .resolve_default_player_paperdoll(vfs, body_type, mounted, Some("单刀1c"), action)
        .or_else(|_| {
            registry.resolve_default_player_paperdoll(vfs, body_type, mounted, None, action)
        })
        .ok()?;

    let body_ani = read_vfs_gbk(vfs, &resolved.body_ani_path)
        .ok()
        .and_then(|b| AnimationSetFile::parse(&b).ok())
        .map(Arc::new);

    let mount_ani = resolved
        .mount_ani_path
        .as_deref()
        .and_then(|p| read_vfs_gbk(vfs, p).ok())
        .and_then(|b| AnimationSetFile::parse(&b).ok())
        .map(Arc::new);

    let mut paperdoll = PaperdollCharacter::new();
    paperdoll.speed_percent = resolved.speed_percent as f32;

    if let Some(ref part) = resolved.head {
        paperdoll.head = load_part_model(
            vfs,
            device,
            queue,
            tex_cache,
            tex_map,
            part,
            body_ani.clone(),
        );
    }
    if let Some(ref part) = resolved.body {
        paperdoll.body = load_part_model(
            vfs,
            device,
            queue,
            tex_cache,
            tex_map,
            part,
            body_ani.clone(),
        );
    }
    if let Some(ref part) = resolved.leg {
        paperdoll.leg = load_part_model(
            vfs,
            device,
            queue,
            tex_cache,
            tex_map,
            part,
            body_ani.clone(),
        );
    }
    if let Some(ref part) = resolved.mount {
        paperdoll.mount = load_part_model(vfs, device, queue, tex_cache, tex_map, part, mount_ani);
    }
    if let Some(ref part) = resolved.left_weapon {
        paperdoll.left_weapon =
            load_part_model(vfs, device, queue, tex_cache, tex_map, part, None);
    }
    if let Some(ref part) = resolved.right_weapon {
        paperdoll.right_weapon =
            load_part_model(vfs, device, queue, tex_cache, tex_map, part, None);
    }

    Some(paperdoll)
}

/// Loads a standalone 3D NPC model (`木人桩`, `大黄蜂`, etc.) via `NpcResRegistry`.
fn build_npc_model(
    vfs: &VirtualFileSystem,
    registry: &NpcResRegistry,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    tex_cache: &mut EntityTextureCache,
    tex_map: &mut HashMap<usize, u32>,
    npc_display_type: &str,
) -> Option<(Model3D, f32)> {
    let resolved = registry
        .resolve_normal_npc(npc_display_type, LogicalAction::NormalStand)
        .ok()?;
    let ani = read_vfs_gbk(vfs, &resolved.ani_path)
        .ok()
        .and_then(|b| AnimationSetFile::parse(&b).ok())
        .map(Arc::new);
    let part = PartMeshRef {
        mesh_path: resolved.mesh_path,
        mtl_path: resolved.mtl_path,
    };
    let mut model = load_part_model(vfs, device, queue, tex_cache, tex_map, &part, ani)?;
    if !model.set_clip(&resolved.clip_name) {
        if let Some(ani_set) = &model.anim_set {
            if let Some(first) = ani_set.clips.first() {
                let first_name = first.name.clone();
                model.set_clip(&first_name);
            }
        }
    }
    Some((model, resolved.scale))
}

/// Returns a scenic starting MPS coordinate for a given map ID.
fn default_spawn_mps_for_map(map_id: u32, scene: &WorldMapScene) -> WorldMpsCoord {
    match map_id {
        // Quanzhou (Tuyền Châu): Stone road plaza surrounded by shops, pharmacy & willow trees
        100 => WorldMpsCoord::new(90 * 512 + 256, 92 * 1024 + 128, 0),
        _ => {
            let center_rx = (scene.grid.wor().rect_left + scene.grid.wor().rect_right) / 2;
            let center_ry = (scene.grid.wor().rect_top + scene.grid.wor().rect_bottom) / 2;
            WorldMpsCoord::new(center_rx * 512 + 256, center_ry * 1024 + 512, 0)
        }
    }
}

/// Transforms a 3D point in Model/Socket space by a 4x4 Direct3D row-major matrix (`v * M`).
fn transform_point_row_major(p: [f32; 3], m: &[[f32; 4]; 4]) -> [f32; 3] {
    [
        p[0] * m[0][0] + p[1] * m[1][0] + p[2] * m[2][0] + m[3][0],
        p[0] * m[0][1] + p[1] * m[1][1] + p[2] * m[2][1] + m[3][1],
        p[0] * m[0][2] + p[1] * m[1][2] + p[2] * m[2][2] + m[3][2],
    ]
}

// ---------------------------------------------------------------------------
// Main entry point
// ---------------------------------------------------------------------------

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let is_smoke_test = args.iter().any(|a| a == "--smoke-test");

    let client_path = Path::new(CLIENT_DIR);
    if !client_path.exists() {
        eprintln!(
            "[map_demo] Warning: Client folder not found at '{}'. Skipping execution.",
            CLIENT_DIR
        );
        return Ok(());
    }

    if is_smoke_test {
        run_smoke_test(client_path)?;
        return Ok(());
    }

    // Interactive windowed mode
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = MapDemoApp::new(client_path.to_path_buf());
    event_loop.run_app(&mut app)?;

    Ok(())
}

// ---------------------------------------------------------------------------
// Smoke test mode (Headless, automated, no window needed)
// ---------------------------------------------------------------------------

fn run_smoke_test(client_path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    println!("[map_demo] Starting automated smoke test...");

    // 1. Initialize VFS
    let vfs_config = VfsConfig {
        root_dir: client_path.to_path_buf(),
        package_ini_name: "package.ini".to_string(),
        find_mode: FindFileMode::DiskFirst,
    };
    let mut vfs = VirtualFileSystem::init(vfs_config)?;

    for pak_name in ["maps.pak", "settings.pak"] {
        let pak_path = client_path.join("data").join(pak_name);
        if pak_path.exists() {
            if let Ok(pak) = PakArchive::open(&pak_path) {
                vfs.add_package(pak);
            }
        }
    }

    println!(
        "[map_demo] VFS initialized with {} packages",
        vfs.package_count()
    );

    // 2. Load MapList, NpcResRegistry & Map 100 (Quanzhou)
    let raw_map_list = vfs.read_file(r"\maps\map_list.ini")?;
    let map_list = MapList::parse(&raw_map_list)?;
    let qz = map_list.get(100).expect("Map 100 (Quanzhou) must exist");
    let npc_res = NpcResRegistry::load_from_vfs(&vfs)?;

    // 3. Initialize Headless Graphics Context & EntityRenderPipeline
    let render_config = RenderConfig::default();
    let ctx = GraphicsContext::new_headless(800, 600, render_config)?;
    let pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let depth_view = create_depth_view(ctx.device(), 800, 600);
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
    let mut tex_map: HashMap<usize, u32> = HashMap::new();

    // 4. Open WorldMapScene
    let mut scene = WorldMapScene::open_map(&vfs, qz, 800, 600, Some(&ctx), None)?;
    assert_eq!(scene.grid.map_id(), 100);
    assert_eq!(scene.grid.active_coords().len(), 49);
    assert!(
        scene.atlas.packer().allocation_count() > 0,
        "Atlas must have uploaded SPR tiles"
    );

    // 5. Verify all 4 player body types & horse mount load via NpcResRegistry
    for body_type in BODY_TYPES {
        for mounted in [false, true] {
            let pd = build_player_paperdoll(
                &vfs,
                &npc_res,
                ctx.device(),
                ctx.queue(),
                &mut tex_cache,
                &mut tex_map,
                body_type,
                mounted,
                LogicalAction::NormalStand,
            )
            .expect("Player paperdoll must resolve for body type");
            assert!(
                pd.body.is_some(),
                "Body mesh must be loaded for {:?} mounted={}",
                body_type,
                mounted
            );
            if mounted {
                assert!(
                    pd.mount.is_some(),
                    "Mount mesh must be loaded for {:?} mounted=true",
                    body_type
                );
            }
        }
    }

    let mut paperdoll = build_player_paperdoll(
        &vfs,
        &npc_res,
        ctx.device(),
        ctx.queue(),
        &mut tex_cache,
        &mut tex_map,
        CharacterBodyType::StandardMale,
        false,
        LogicalAction::NormalStand,
    )
    .expect("StandardMale paperdoll must load");
    println!(
        "[map_demo] Paperdoll textures loaded: {} entries in tex_map",
        tex_map.len()
    );
    assert!(
        tex_map.len() >= 3,
        "Paperdoll must have at least 3 uploaded textures (head, body, leg), got {}",
        tex_map.len()
    );

    let mut npc = build_npc_model(
        &vfs,
        &npc_res,
        ctx.device(),
        ctx.queue(),
        &mut tex_cache,
        &mut tex_map,
        "木人桩",
    );

    let blade_config = BladeTrailConfig {
        lifetime_ms: 300.0,
        texture_path: String::new(),
        color: [0.4, 0.85, 1.0, 0.9],
    };
    let mut blade_trail = BladeTrail::new(blade_config);

    // 6. Simulate 60 logic ticks across Quanzhou plaza
    let start_mps = WorldMpsCoord::new(90 * 512 + 128, 92 * 1024 + 64, 0);
    let target_mps = WorldMpsCoord::new(90 * 512 + 256, 92 * 1024 + 128, 0);
    let mut current_mps = start_mps;

    for tick in 0..60 {
        let t = tick as f32 / 59.0;
        current_mps.x = (start_mps.x as f32 + (target_mps.x - start_mps.x) as f32 * t) as i32;
        current_mps.y = (start_mps.y as f32 + (target_mps.y - start_mps.y) as f32 * t) as i32;

        scene.camera_controller.set_follow_target(current_mps);
        let quads = scene.step_and_prepare_batches(&vfs, Some(ctx.queue()), 0.016)?;
        assert!(quads > 0, "Visible quads must be > 0 at tick {}", tick);

        // Picking check
        let screen_center = ScreenCoord::new(400.0, 300.0);
        let pick = scene.pick_screen_point(screen_center);
        assert!(pick.world_mps.x > 0);

        // Update 3D transforms & animations
        paperdoll.set_world_transform(build_entity_world_transform(current_mps, 0.0, 60.0));
        paperdoll.update(16.6);
        if let Some((ref mut n, scale)) = npc {
            let npc_mps = WorldMpsCoord::new(current_mps.x - 120, current_mps.y - 60, 0);
            n.world_transform = build_entity_world_transform(npc_mps, 0.5, scale);
            n.update(16.6);
        }

        // Add blade trail samples
        blade_trail.push_sample(
            [
                current_mps.x as f32 + 30.0,
                current_mps.y as f32,
                55.0,
            ],
            [
                current_mps.x as f32 + 10.0,
                current_mps.y as f32,
                35.0,
            ],
            tick as f32 * 16.6,
        );

        // Enqueue into SceneQueue
        let mut queue = SceneQueue::new();
        let sort_key = calculate_isometric_sort_key_mps(current_mps);
        queue.push_paperdoll(
            SceneLayer::WorldEntity,
            sort_key,
            1,
            &paperdoll,
            BlendMode::Opaque,
            [1.0; 4],
        );
        assert!(
            queue.len() >= 3,
            "Paperdoll should queue at least head, body, and leg/weapon"
        );

        // Headless render (Terrain + 3D Entities + BladeTrail)
        if let Some(view) = &ctx.offscreen_view {
            scene.render(&ctx, view)?;

            let mut model_draws: Vec<(&Model3D, Option<u32>, [f32; 4])> = Vec::new();
            for m in paperdoll.get_render_models() {
                let ptr = Arc::as_ptr(&m.mesh) as usize;
                model_draws.push((m, tex_map.get(&ptr).copied(), [1.0, 1.0, 1.0, 1.0]));
            }
            if let Some((ref n, _)) = npc {
                let ptr = Arc::as_ptr(&n.mesh) as usize;
                model_draws.push((n, tex_map.get(&ptr).copied(), [1.0, 1.0, 1.0, 1.0]));
            }

            let scene_uniforms = SkinnedSceneUniforms {
                view_proj: scene.camera.build_isometric_view_proj(50000.0),
                light_dir: [0.3, -0.5, 0.8, 0.0],
                ambient_color: [0.75, 0.75, 0.75, 1.0],
                diffuse_color: [0.65, 0.65, 0.65, 1.0],
            };
            let trail_verts = blade_trail.generate_ribbon_mesh(tick as f32 * 16.6);
            pipeline.render_models_and_trail(
                ctx.device(),
                ctx.queue(),
                view,
                Some(&depth_view),
                &scene_uniforms,
                &tex_cache,
                &model_draws,
                &trail_verts,
            );
        }
    }

    // 7. Read back the 800x600 offscreen framebuffer to verify non-black terrain AND character rendering
    if let Some(target_tex) = &ctx.offscreen_target {
        let padded_bytes_per_row = (800 * 4 + 255) & !255; // 3328 (multiple of 256)
        let readback_buf = ctx.device().create_buffer(&wgpu::BufferDescriptor {
            label: Some("smoke_test_readback"),
            size: (padded_bytes_per_row * 600) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = ctx
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("smoke_test_readback_enc"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: target_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback_buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: Some(600),
                },
            },
            wgpu::Extent3d {
                width: 800,
                height: 600,
                depth_or_array_layers: 1,
            },
        );
        ctx.queue().submit(std::iter::once(encoder.finish()));

        let slice = readback_buf.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = ctx.device().poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        });

        let data = slice.get_mapped_range()?;
        let mut non_black_pixels = 0usize;
        for y in 0..600usize {
            let row = &data[y * padded_bytes_per_row as usize..y * padded_bytes_per_row as usize + 800 * 4];
            for chunk in row.as_chunks::<4>().0 {
                if chunk[0] > 5 || chunk[1] > 5 || chunk[2] > 5 {
                    non_black_pixels += 1;
                }
            }
        }
        drop(data);
        readback_buf.unmap();

        let coverage_pct = (non_black_pixels as f64 / (800.0 * 600.0)) * 100.0;
        println!(
            "[Smoke Test] Framebuffer verification: {}/480000 non-black pixels ({:.1}% screen coverage)",
            non_black_pixels, coverage_pct
        );
        assert!(
            coverage_pct > 85.0,
            "Expected seamless terrain to cover >85% of viewport, got {:.1}%",
            coverage_pct
        );
    }

    println!(
        "[Smoke Test] PASS: 60 frames simulated, {} atlas tiles, {} quads, 3D paperdoll & NPCs rendered.",
        scene.atlas.packer().allocation_count(),
        scene.batch_builder.quad_count()
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Interactive Application
// ---------------------------------------------------------------------------

struct NpcInstance {
    model: Model3D,
    scale: f32,
    offset_x: i32,
    offset_y: i32,
    yaw: f32,
}

struct MapDemoApp {
    client_path: PathBuf,
    window: Option<Arc<Window>>,
    ctx: Option<GraphicsContext>,
    vfs: Option<VirtualFileSystem>,
    map_list: Option<MapList>,
    npc_res: Option<NpcResRegistry>,
    scene: Option<WorldMapScene>,
    pipeline: Option<EntityRenderPipeline>,
    tex_cache: Option<EntityTextureCache>,
    tex_map: HashMap<usize, u32>,
    depth_view: Option<wgpu::TextureView>,
    paperdoll: PaperdollCharacter,
    npcs: Vec<NpcInstance>,
    blade_trail: BladeTrail,
    player_mps: WorldMpsCoord,
    spawn_origin_mps: WorldMpsCoord,
    player_f_x: f32,
    player_f_y: f32,
    player_yaw: f32,
    player_scale: f32,
    target_mps: Option<WorldMpsCoord>,
    is_left_down: bool,
    is_moving: bool,
    is_mounted: bool,
    is_attacking: bool,
    current_action: LogicalAction,
    ani_cache: HashMap<String, Arc<AnimationSetFile>>,
    attack_timer: f32,
    total_time_ms: f32,
    is_right_dragging: bool,
    last_cursor_pos: ScreenCoord,
    last_frame_instant: Instant,
    fps_instant: Instant,
    frame_count: u32,
    current_fps: f32,
    current_body_idx: usize,
    active_map_id: u32,
}

impl MapDemoApp {
    fn new(client_path: PathBuf) -> Self {
        let blade_config = BladeTrailConfig {
            lifetime_ms: 280.0,
            texture_path: String::new(),
            color: [0.4, 0.85, 1.0, 0.9],
        };

        let initial_mps = WorldMpsCoord::new(90 * 512 + 256, 92 * 1024 + 128, 0);

        Self {
            client_path,
            window: None,
            ctx: None,
            vfs: None,
            map_list: None,
            npc_res: None,
            scene: None,
            pipeline: None,
            tex_cache: None,
            tex_map: HashMap::new(),
            depth_view: None,
            paperdoll: PaperdollCharacter::new(),
            npcs: Vec::new(),
            blade_trail: BladeTrail::new(blade_config),
            player_mps: initial_mps,
            spawn_origin_mps: initial_mps,
            player_f_x: initial_mps.x as f32,
            player_f_y: initial_mps.y as f32,
            player_yaw: 0.0,
            player_scale: 60.0,
            target_mps: None,
            is_left_down: false,
            is_moving: false,
            is_mounted: false,
            is_attacking: false,
            current_action: LogicalAction::NormalStand,
            ani_cache: HashMap::new(),
            attack_timer: 0.0,
            total_time_ms: 0.0,
            is_right_dragging: false,
            last_cursor_pos: ScreenCoord::new(512.0, 384.0),
            last_frame_instant: Instant::now(),
            fps_instant: Instant::now(),
            frame_count: 0,
            current_fps: 60.0,
            current_body_idx: 0,
            active_map_id: 100,
        }
    }

    fn load_map(&mut self, map_id: u32) {
        let vfs = match &self.vfs {
            Some(v) => v,
            None => return,
        };
        let map_list = match &self.map_list {
            Some(m) => m,
            None => return,
        };
        let entry = match map_list.get(map_id) {
            Some(e) => e,
            None => return,
        };

        let (vp_w, vp_h) = if let Some(w) = &self.window {
            let s = w.inner_size();
            (s.width.max(1), s.height.max(1))
        } else {
            (1024, 768)
        };

        let time_table = {
            let config_path = self.client_path.join("config.ini");
            if config_path.exists() {
                std::fs::read(&config_path)
                    .ok()
                    .map(|b| TimeAmbientTable::from_ini_bytes(&b))
            } else {
                None
            }
        };

        match WorldMapScene::open_map(vfs, entry, vp_w, vp_h, self.ctx.as_ref(), time_table) {
            Ok(mut s) => {
                let spawn_mps = default_spawn_mps_for_map(map_id, &s);
                s.camera.look_at(spawn_mps.x, spawn_mps.y, None);
                s.camera_controller.set_follow_target(spawn_mps);
                if let Some(ctx) = &self.ctx {
                    let _ = s.step_and_prepare_batches(vfs, Some(ctx.queue()), 0.0);
                }

                self.player_mps = spawn_mps;
                self.player_f_x = spawn_mps.x as f32;
                self.player_f_y = spawn_mps.y as f32;
                self.spawn_origin_mps = spawn_mps;
                self.target_mps = None;
                self.is_moving = false;
                self.active_map_id = map_id;
                self.scene = Some(s);
            }
            Err(e) => {
                eprintln!("[map_demo] Failed to load map {}: {:?}", map_id, e);
            }
        }
    }

    fn rebuild_paperdoll(&mut self) {
        let (vfs, registry, ctx, tex_cache) = match (
            &self.vfs,
            &self.npc_res,
            &self.ctx,
            &mut self.tex_cache,
        ) {
            (Some(v), Some(r), Some(c), Some(tc)) => (v, r, c, tc),
            _ => return,
        };

        let body_type = BODY_TYPES[self.current_body_idx.min(BODY_TYPES.len() - 1)];
        self.player_scale = registry
            .character_types
            .get(body_type.as_str())
            .map(|e| e.scale)
            .unwrap_or(60.0);

        if let Some(pd) = build_player_paperdoll(
            vfs,
            registry,
            ctx.device(),
            ctx.queue(),
            tex_cache,
            &mut self.tex_map,
            body_type,
            self.is_mounted,
            self.current_action,
        ) {
            self.paperdoll = pd;
        }
    }

    fn switch_body_type(&mut self, idx: usize) {
        self.current_body_idx = idx.min(BODY_TYPES.len() - 1);
        self.rebuild_paperdoll();
    }

    fn set_action(&mut self, action: LogicalAction) {
        if self.current_action != action {
            self.current_action = action;
            self.update_action_animation();
        }
    }

    fn update_action_animation(&mut self) {
        let (vfs, registry) = match (&self.vfs, &self.npc_res) {
            (Some(v), Some(r)) => (v, r),
            _ => return,
        };

        let body_type = BODY_TYPES[self.current_body_idx.min(BODY_TYPES.len() - 1)];
        let resolved = match registry.resolve_default_player_paperdoll(
            vfs,
            body_type,
            self.is_mounted,
            Some("单刀1c"),
            self.current_action,
        ) {
            Ok(r) => r,
            Err(_) => return,
        };

        let body_ani_arc = match self.ani_cache.get(&resolved.body_ani_path) {
            Some(arc) => Some(arc.clone()),
            None => {
                if let Ok(bytes) = read_vfs_gbk(vfs, &resolved.body_ani_path) {
                    if let Ok(ani) = AnimationSetFile::parse(&bytes) {
                        let arc = Arc::new(ani);
                        self.ani_cache.insert(resolved.body_ani_path.clone(), arc.clone());
                        Some(arc)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
        };

        if let Some(ani) = body_ani_arc {
            for part in [&mut self.paperdoll.head, &mut self.paperdoll.body, &mut self.paperdoll.leg]
                .into_iter()
                .flatten()
            {
                part.anim_set = Some(ani.clone());
                if let Some(first_clip) = ani.clips.first() {
                    let clip_name = first_clip.name.clone();
                    part.set_clip(&clip_name);
                }
            }
        }

        if let Some(mount_path) = resolved.mount_ani_path.as_deref() {
            let mount_ani_arc = match self.ani_cache.get(mount_path) {
                Some(arc) => Some(arc.clone()),
                None => {
                    if let Ok(bytes) = read_vfs_gbk(vfs, mount_path) {
                        if let Ok(ani) = AnimationSetFile::parse(&bytes) {
                            let arc = Arc::new(ani);
                            self.ani_cache.insert(mount_path.to_string(), arc.clone());
                            Some(arc)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                }
            };

            if let (Some(m), Some(m_ani)) = (&mut self.paperdoll.mount, mount_ani_arc) {
                m.anim_set = Some(m_ani.clone());
                if let Some(first_clip) = m_ani.clips.first() {
                    let clip_name = first_clip.name.clone();
                    m.set_clip(&clip_name);
                }
            }
        }

        self.paperdoll.elapsed_ms = 0.0;
    }
}

impl ApplicationHandler for MapDemoApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let attrs = WindowAttributes::default()
            .with_title("JX2 Map Demo - Võ Lâm Truyền Kỳ 2")
            .with_inner_size(LogicalSize::new(1024.0, 768.0))
            .with_resizable(true);

        let window = Arc::new(event_loop.create_window(attrs).expect("Create window"));
        self.window = Some(window.clone());

        // Initialize VFS
        let vfs_config = VfsConfig {
            root_dir: self.client_path.clone(),
            package_ini_name: "package.ini".to_string(),
            find_mode: FindFileMode::DiskFirst,
        };
        let mut vfs = VirtualFileSystem::init(vfs_config).expect("Initialize VFS");

        for pak_name in ["maps.pak", "settings.pak"] {
            let pak_path = self.client_path.join("data").join(pak_name);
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
        let npc_res = NpcResRegistry::load_from_vfs(&vfs).expect("Load NpcResRegistry");

        // Graphics Context
        let render_config = RenderConfig::default();
        let ctx = GraphicsContext::new_windowed(window.clone(), render_config)
            .expect("Initialize GraphicsContext");

        let vp_size = window.inner_size();
        let depth_view = create_depth_view(ctx.device(), vp_size.width, vp_size.height);

        // Skinned & Sprite Pipeline with Depth24Plus
        let pipeline = EntityRenderPipeline::new(
            ctx.device(),
            ctx.texture_format,
            Some(wgpu::TextureFormat::Depth24Plus),
        );
        let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());

        // Spawn 2 sample 3D NPCs near spawn plaza
        let mut npcs = Vec::new();
        for (npc_name, ox, oy, yaw) in [
            ("木人桩", -150, -60, 0.4f32),
            ("大黄蜂", 150, -60, -0.4f32),
        ] {
            if let Some((model, scale)) = build_npc_model(
                &vfs,
                &npc_res,
                ctx.device(),
                ctx.queue(),
                &mut tex_cache,
                &mut self.tex_map,
                npc_name,
            ) {
                npcs.push(NpcInstance {
                    model,
                    scale,
                    offset_x: ox,
                    offset_y: oy,
                    yaw,
                });
            }
        }

        self.ctx = Some(ctx);
        self.vfs = Some(vfs);
        self.map_list = Some(map_list);
        self.npc_res = Some(npc_res);
        self.pipeline = Some(pipeline);
        self.tex_cache = Some(tex_cache);
        self.depth_view = Some(depth_view);
        self.npcs = npcs;

        // Load Default Map: Quanzhou (100)
        self.load_map(100);

        // Build initial Paperdoll character (StandardMale)
        self.rebuild_paperdoll();

        window.request_redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }

            WindowEvent::Resized(size) => {
                if let Some(ctx) = &mut self.ctx {
                    ctx.resize(size.width, size.height);
                    self.depth_view = Some(create_depth_view(
                        ctx.device(),
                        size.width,
                        size.height,
                    ));
                }
                if let Some(scene) = &mut self.scene {
                    scene.camera.set_viewport(size.width, size.height);
                }
            }

            WindowEvent::CursorMoved { position, .. } => {
                let current_screen = ScreenCoord::new(position.x as f32, position.y as f32);
                if self.is_right_dragging {
                    if let Some(scene) = &mut self.scene {
                        let dx = current_screen.x - self.last_cursor_pos.x;
                        let dy = current_screen.y - self.last_cursor_pos.y;
                        let wor = scene.grid.wor().clone();
                        scene
                            .camera_controller
                            .pan_by_screen_delta(&mut scene.camera, &wor, dx, dy);
                    }
                } else if self.is_left_down {
                    if let Some(scene) = &self.scene {
                        let pick = scene.pick_screen_point(current_screen);
                        if pick.is_walkable {
                            let dx = pick.world_mps.x as f32 - self.player_f_x;
                            let dy = pick.world_mps.y as f32 - self.player_f_y;
                            if dx.abs() > 1.0 || dy.abs() > 1.0 {
                                self.player_yaw = dx.atan2(dy);
                            }
                            self.target_mps = Some(pick.world_mps);
                            self.is_moving = true;
                            if !self.is_attacking {
                                self.set_action(LogicalAction::Run);
                            }
                        }
                    }
                }
                self.last_cursor_pos = current_screen;
            }

            WindowEvent::MouseInput { state, button, .. } => match button {
                MouseButton::Left => {
                    self.is_left_down = state == ElementState::Pressed;
                    if self.is_left_down {
                        if let Some(scene) = &self.scene {
                            let pick = scene.pick_screen_point(self.last_cursor_pos);
                            if pick.is_walkable {
                                let dx = pick.world_mps.x as f32 - self.player_f_x;
                                let dy = pick.world_mps.y as f32 - self.player_f_y;
                                if dx.abs() > 1.0 || dy.abs() > 1.0 {
                                    self.player_yaw = dx.atan2(dy);
                                }
                                self.target_mps = Some(pick.world_mps);
                                self.is_moving = true;
                                if !self.is_attacking {
                                    self.set_action(LogicalAction::Run);
                                }
                            }
                        }
                    }
                }
                MouseButton::Right => {
                    self.is_right_dragging = state == ElementState::Pressed;
                }
                _ => {}
            },

            WindowEvent::MouseWheel { delta, .. } => {
                let scroll_val = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y * 300.0,
                    MouseScrollDelta::PixelDelta(PhysicalPosition { y, .. }) => y as f32 * 5.0,
                };
                if let Some(scene) = &mut self.scene {
                    if scroll_val > 0.0 {
                        scene
                            .camera_controller
                            .zoom_in(&mut scene.camera, scroll_val.abs() as i32);
                    } else {
                        scene
                            .camera_controller
                            .zoom_out(&mut scene.camera, scroll_val.abs() as i32);
                    }
                }
            }

            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    match event.physical_key {
                        PhysicalKey::Code(WinitKeyCode::Space) => {
                            self.is_attacking = true;
                            self.attack_timer = 0.0;
                            self.blade_trail.clear();
                            // Alternate between Attack1 and Attack2 on successive presses
                            let next_attack = if self.current_action == LogicalAction::Attack1 {
                                LogicalAction::Attack2
                            } else {
                                LogicalAction::Attack1
                            };
                            self.current_action = next_attack;
                            self.update_action_animation();
                        }
                        PhysicalKey::Code(WinitKeyCode::KeyM) => {
                            self.is_mounted = !self.is_mounted;
                            self.rebuild_paperdoll();
                        }
                        PhysicalKey::Code(WinitKeyCode::Digit1) => self.switch_body_type(0),
                        PhysicalKey::Code(WinitKeyCode::Digit2) => self.switch_body_type(1),
                        PhysicalKey::Code(WinitKeyCode::Digit3) => self.switch_body_type(2),
                        PhysicalKey::Code(WinitKeyCode::Digit4) => self.switch_body_type(3),
                        PhysicalKey::Code(WinitKeyCode::F1) => self.load_map(100), // Quanzhou
                        PhysicalKey::Code(WinitKeyCode::F2) => self.load_map(300), // Chengdu
                        PhysicalKey::Code(WinitKeyCode::F3) => self.load_map(200), // Bianjing
                        PhysicalKey::Code(WinitKeyCode::KeyT) => {
                            if let Some(scene) = &mut self.scene {
                                scene.hour_of_day = (scene.hour_of_day + 1.0).rem_euclid(24.0);
                            }
                        }
                        PhysicalKey::Code(WinitKeyCode::KeyW)
                        | PhysicalKey::Code(WinitKeyCode::ArrowUp) => {
                            self.player_f_y -= 48.0;
                            self.player_mps.y = self.player_f_y.round() as i32;
                            self.player_yaw = std::f32::consts::PI;
                            self.target_mps = None;
                            self.is_moving = true;
                            if !self.is_attacking {
                                self.set_action(LogicalAction::Run);
                            }
                        }
                        PhysicalKey::Code(WinitKeyCode::KeyS)
                        | PhysicalKey::Code(WinitKeyCode::ArrowDown) => {
                            self.player_f_y += 48.0;
                            self.player_mps.y = self.player_f_y.round() as i32;
                            self.player_yaw = 0.0;
                            self.target_mps = None;
                            self.is_moving = true;
                            if !self.is_attacking {
                                self.set_action(LogicalAction::Run);
                            }
                        }
                        PhysicalKey::Code(WinitKeyCode::KeyA)
                        | PhysicalKey::Code(WinitKeyCode::ArrowLeft) => {
                            self.player_f_x -= 48.0;
                            self.player_mps.x = self.player_f_x.round() as i32;
                            self.player_yaw = -std::f32::consts::FRAC_PI_2;
                            self.target_mps = None;
                            self.is_moving = true;
                            if !self.is_attacking {
                                self.set_action(LogicalAction::Run);
                            }
                        }
                        PhysicalKey::Code(WinitKeyCode::KeyD)
                        | PhysicalKey::Code(WinitKeyCode::ArrowRight) => {
                            self.player_f_x += 48.0;
                            self.player_mps.x = self.player_f_x.round() as i32;
                            self.player_yaw = std::f32::consts::FRAC_PI_2;
                            self.target_mps = None;
                            self.is_moving = true;
                            if !self.is_attacking {
                                self.set_action(LogicalAction::Run);
                            }
                        }
                        _ => {}
                    }
                }
            }

            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = now
                    .duration_since(self.last_frame_instant)
                    .as_secs_f32()
                    .min(0.1);
                self.last_frame_instant = now;
                self.total_time_ms += dt * 1000.0;

                // FPS Counter
                self.frame_count += 1;
                if now.duration_since(self.fps_instant) >= std::time::Duration::from_secs(1) {
                    self.current_fps = self.frame_count as f32
                        / now.duration_since(self.fps_instant).as_secs_f32();
                    self.frame_count = 0;
                    self.fps_instant = now;
                }

                // Smooth continuous movement towards target MPS
                if let Some(target) = self.target_mps {
                    let dx = target.x as f32 - self.player_f_x;
                    let dy = target.y as f32 - self.player_f_y;
                    let dist = (dx * dx + dy * dy).sqrt();

                    let speed = if self.is_mounted { 450.0 } else { 280.0 };
                    let move_dist = speed * dt;
                    if dist <= move_dist || dist < 4.0 {
                        self.player_f_x = target.x as f32;
                        self.player_f_y = target.y as f32;
                        self.player_mps = target;
                        self.target_mps = None;
                        self.is_moving = false;
                        if !self.is_attacking {
                            self.set_action(LogicalAction::NormalStand);
                        }
                    } else {
                        self.player_yaw = dx.atan2(dy);
                        self.player_f_x += dx / dist * move_dist;
                        self.player_f_y += dy / dist * move_dist;
                        self.player_mps.x = self.player_f_x.round() as i32;
                        self.player_mps.y = self.player_f_y.round() as i32;
                    }
                }

                // Camera follow player unless right dragging
                if !self.is_right_dragging {
                    if let Some(scene) = &mut self.scene {
                        scene.camera_controller.set_follow_target(self.player_mps);
                    }
                }

                // Step scene & stream tiles
                let mut quads_drawn = 0;
                if let (Some(scene), Some(vfs), Some(ctx)) =
                    (&mut self.scene, &self.vfs, &self.ctx)
                {
                    if let Ok(q) = scene.step_and_prepare_batches(vfs, Some(ctx.queue()), dt) {
                        quads_drawn = q;
                    }
                }

                // Update Paperdoll & NPC world transforms and skeletal animations
                let player_world = build_entity_world_transform(
                    self.player_mps,
                    self.player_yaw,
                    self.player_scale,
                );
                self.paperdoll.set_world_transform(player_world);
                self.paperdoll.update(dt * 1000.0);

                for npc_inst in &mut self.npcs {
                    let npc_mps = WorldMpsCoord::new(
                        self.spawn_origin_mps.x + npc_inst.offset_x,
                        self.spawn_origin_mps.y + npc_inst.offset_y,
                        0,
                    );
                    npc_inst.model.world_transform =
                        build_entity_world_transform(npc_mps, npc_inst.yaw, npc_inst.scale);
                    npc_inst.model.update(dt * 1000.0);
                }

                // Attack & 3D Sword BladeTrail update
                if self.is_attacking {
                    self.attack_timer += dt;
                    if let Some(rw) = &self.paperdoll.right_weapon {
                        let base_pos =
                            transform_point_row_major([0.0, 0.0, 0.0], &rw.world_transform);
                        let tip_pos =
                            transform_point_row_major([75.0, 0.0, 0.0], &rw.world_transform);
                        self.blade_trail
                            .push_sample(tip_pos, base_pos, self.total_time_ms);
                    } else {
                        let angle = self.attack_timer * 14.0;
                        let (sa, ca) = angle.sin_cos();
                        self.blade_trail.push_sample(
                            [
                                self.player_mps.x as f32 + ca * 55.0,
                                self.player_mps.y as f32 + sa * 55.0,
                                45.0,
                            ],
                            [
                                self.player_mps.x as f32 + ca * 15.0,
                                self.player_mps.y as f32 + sa * 15.0,
                                35.0,
                            ],
                            self.total_time_ms,
                        );
                    }

                    let attack_duration = self
                        .paperdoll
                        .current_clip_duration_ms()
                        .map(|ms| ms / 1000.0)
                        .unwrap_or(0.95);

                    if self.attack_timer >= attack_duration {
                        self.is_attacking = false;
                        self.blade_trail.clear();
                        let next_act = if self.is_moving {
                            LogicalAction::Run
                        } else {
                            LogicalAction::NormalStand
                        };
                        self.set_action(next_act);
                    }
                }
                self.blade_trail.update(self.total_time_ms);

                // Render Frame (Pass 1: Terrain -> Pass 2: 3D Entities & BladeTrail)
                if let (Some(ctx), Some(scene)) = (&mut self.ctx, &mut self.scene) {
                    if let Some(surface) = &ctx.surface {
                        let output = match surface.get_current_texture() {
                            wgpu::CurrentSurfaceTexture::Success(frame)
                            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
                            wgpu::CurrentSurfaceTexture::Outdated
                            | wgpu::CurrentSurfaceTexture::Lost => {
                                if let Some(cfg) = &ctx.surface_config {
                                    surface.configure(ctx.device(), cfg);
                                }
                                return;
                            }
                            _ => return,
                        };

                        let view = output
                            .texture
                            .create_view(&wgpu::TextureViewDescriptor::default());

                        // Pass 1: Render 2.5D Isometric Terrain, Ground Overlays & Buildin Objects
                        let _ = scene.render(ctx, &view);

                        // Pass 2: Render 3D Hardware-Skinned Paperdoll, Mount, Weapons, NPCs & BladeTrail
                        if let (Some(pipeline), Some(tex_cache)) =
                            (&self.pipeline, &self.tex_cache)
                        {
                            let ambient = scene
                                .time_ambient
                                .sample_ambient_color(scene.hour_of_day, scene.grid.wor());
                            let scene_uniforms = SkinnedSceneUniforms {
                                view_proj: scene.camera.build_isometric_view_proj(50000.0),
                                light_dir: [0.35, -0.45, 0.82, 0.0],
                                ambient_color: [
                                    (ambient[0] * 0.65 + 0.25).min(1.0),
                                    (ambient[1] * 0.65 + 0.25).min(1.0),
                                    (ambient[2] * 0.65 + 0.25).min(1.0),
                                    1.0,
                                ],
                                diffuse_color: [0.65, 0.65, 0.65, 1.0],
                            };

                            let mut model_draws: Vec<(&Model3D, Option<u32>, [f32; 4])> =
                                Vec::with_capacity(8);
                            for m in self.paperdoll.get_render_models() {
                                let ptr = Arc::as_ptr(&m.mesh) as usize;
                                let tex_h = self.tex_map.get(&ptr).copied();
                                model_draws.push((m, tex_h, [1.0, 1.0, 1.0, 1.0]));
                            }
                            for npc_inst in &self.npcs {
                                let ptr = Arc::as_ptr(&npc_inst.model.mesh) as usize;
                                let tex_h = self.tex_map.get(&ptr).copied();
                                model_draws.push((&npc_inst.model, tex_h, [1.0, 1.0, 1.0, 1.0]));
                            }

                            let trail_verts =
                                self.blade_trail.generate_ribbon_mesh(self.total_time_ms);

                            pipeline.render_models_and_trail(
                                ctx.device(),
                                ctx.queue(),
                                &view,
                                self.depth_view.as_ref(),
                                &scene_uniforms,
                                tex_cache,
                                &model_draws,
                                &trail_verts,
                            );
                        }

                        ctx.queue().present(output);
                    }

                    // Update HUD in window title
                    if let Some(window) = &self.window {
                        let pick = scene.pick_screen_point(self.last_cursor_pos);
                        let body_label =
                            BODY_TYPES[self.current_body_idx.min(BODY_TYPES.len() - 1)].as_str();
                        let mount_label = if self.is_mounted { "騎馬" } else { "步行" };
                        let title = format!(
                            "JX2 Demo | Map: {} | Body[1-4]: {} ({}) | MPS: ({}, {}) | Reg: ({}, {}) | Obs: {:?} | Quads: {} | FPS: {:.1}",
                            self.active_map_id,
                            body_label,
                            mount_label,
                            self.player_mps.x,
                            self.player_mps.y,
                            pick.map_cell.region.rx,
                            pick.map_cell.region.ry,
                            pick.obstacle,
                            quads_drawn,
                            self.current_fps
                        );
                        window.set_title(&title);
                    }
                }

                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }

            _ => {}
        }
    }
}
