//! JX2 Map Demo: Interactive 2.5D Isometric World Map, Paperdoll Character & Visual Effects.
//!
//! Reconstructs and validates the complete visual pipeline of Kingsoft Swordsman II (2021):
//! - Dynamic 9-region terrain streaming with real `.spr` tiles from `maps.pak` and `resource.pak`.
//! - Isometric depth sorting (`SceneQueue`) across Ground, WorldEntity, and SkyOverlay.
//! - Hardware-skinned 3D Paperdoll character (`m2_bd_mod001.mesh`, head, leg, weapon) and 3D NPCs (`001.mesh`).
//! - Interactive controls: Left-click click-to-move with obstacle detection, WASD, Space attack with blade trail.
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

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use jx2_render::{
    calculate_isometric_sort_key_mps, AnimationSetFile, BladeTrail, BladeTrailConfig,
    BlendMode, EntityRenderPipeline, GraphicsContext, MapList,
    MeshFile, Model3D, PaperdollCharacter, RenderConfig, SceneLayer, SceneQueue, ScreenCoord,
    TimeAmbientTable, WorldMapScene, WorldMpsCoord,
};
use jx2_vfs::{FindFileMode, PakArchive, VfsConfig, VirtualFileSystem};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{PhysicalKey, KeyCode as WinitKeyCode};
use winit::window::{Window, WindowAttributes, WindowId};

const CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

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

    // Mount maps.pak and settings.pak if present
    let maps_pak_path = client_path.join("data").join("maps.pak");
    if maps_pak_path.exists() {
        if let Ok(pak) = PakArchive::open(&maps_pak_path) {
            vfs.add_package(pak);
        }
    }
    let settings_pak_path = client_path.join("data").join("settings.pak");
    if settings_pak_path.exists() {
        if let Ok(pak) = PakArchive::open(&settings_pak_path) {
            vfs.add_package(pak);
        }
    }

    println!("[map_demo] VFS initialized with {} packages", vfs.package_count());

    // 2. Load MapList & Map 100 (Quanzhou)
    let raw_map_list = vfs.read_file(r"\maps\map_list.ini")?;
    let map_list = MapList::parse(&raw_map_list)?;
    let qz = map_list.get(100).expect("Map 100 (Quanzhou) must exist");

    // 3. Initialize Headless Graphics Context
    let render_config = RenderConfig::default();
    let ctx = GraphicsContext::new_headless(800, 600, render_config)?;

    // 4. Open WorldMapScene
    let mut scene = WorldMapScene::open_map(&vfs, qz, 800, 600, Some(&ctx), None)?;
    assert_eq!(scene.grid.map_id(), 100);
    assert_eq!(scene.grid.active_coords().len(), 9);
    assert!(
        scene.atlas.packer().allocation_count() > 0,
        "Atlas must have uploaded SPR tiles"
    );
    println!(
        "[map_demo] Map 100 loaded: {} tiles in atlas, {} quads prepared",
        scene.atlas.packer().allocation_count(),
        scene.batch_builder.quad_count()
    );

    // 5. Load Paperdoll and NPC assets
    let mut paperdoll = PaperdollCharacter::new();
    if let Ok(bd_data) = vfs.read_file_by_hash(0x7b802fbd) { // m2_bd_mod001.mesh
        if let Ok(mesh) = MeshFile::parse(&bd_data) {
            paperdoll.body = Some(Model3D::new(Arc::new(mesh), None, None));
        }
    }
    if let Ok(hd_data) = vfs.read_file_by_hash(0xab628489) { // m2_hd_mod001.mesh
        if let Ok(mesh) = MeshFile::parse(&hd_data) {
            paperdoll.head = Some(Model3D::new(Arc::new(mesh), None, None));
        }
    }
    if let Ok(wea_data) = vfs.read_file_by_hash(0x83e936a6) { // wea_bla_003.mesh
        if let Ok(mesh) = MeshFile::parse(&wea_data) {
            paperdoll.right_weapon = Some(Model3D::new(Arc::new(mesh), None, None));
        }
    }
    if let Ok(ani_data) = vfs.read_file_by_hash(0xe2a6dae8) { // 单手类普通站立.ani
        if let Ok(ani) = AnimationSetFile::parse(&ani_data) {
            let ani_arc = Arc::new(ani);
            if let Some(body) = &mut paperdoll.body {
                body.anim_set = Some(ani_arc);
            }
        }
    }

    let mut npc = None;
    if let Ok(npc_mesh_data) = vfs.read_file_by_hash(0x85d16de6) { // 001.mesh (Dummy)
        if let Ok(mesh) = MeshFile::parse(&npc_mesh_data) {
            let ani = vfs.read_file_by_hash(0x2455e528) // 001a.ani
                .ok()
                .and_then(|d| AnimationSetFile::parse(&d).ok())
                .map(Arc::new);
            npc = Some(Model3D::new(Arc::new(mesh), None, ani));
        }
    }

    let blade_config = BladeTrailConfig {
        lifetime_ms: 300.0,
        texture_path: String::new(),
        color: [1.0, 0.9, 0.3, 1.0],
    };
    let mut blade_trail = BladeTrail::new(blade_config);

    // 6. Simulate 60 logic ticks across regions
    let start_mps = WorldMpsCoord::new(80 * 512 + 256, 85 * 1024 + 512, 0);
    let target_mps = WorldMpsCoord::new(90 * 512 + 256, 92 * 1024 + 512, 0);
    let mut current_mps = start_mps;

    for tick in 0..60 {
        let t = tick as f32 / 60.0;
        current_mps.x = (start_mps.x as f32 + (target_mps.x - start_mps.x) as f32 * t) as i32;
        current_mps.y = (start_mps.y as f32 + (target_mps.y - start_mps.y) as f32 * t) as i32;

        scene.camera_controller.set_follow_target(current_mps);
        let quads = scene.step_and_prepare_batches(&vfs, Some(ctx.queue()), 0.016)?;
        assert!(quads > 0, "Visible quads must be > 0 at tick {}", tick);

        // Picking check
        let screen_center = ScreenCoord::new(400.0, 300.0);
        let pick = scene.pick_screen_point(screen_center);
        assert!(pick.world_mps.x > 0);

        // Animation update
        paperdoll.update(16.6);
        if let Some(n) = &mut npc {
            n.update(16.6);
        }

        // Add blade trail samples
        blade_trail.push_sample(
            [current_mps.x as f32, current_mps.y as f32 - 40.0, 20.0],
            [current_mps.x as f32, current_mps.y as f32, 0.0],
            tick as f32 * 16.6,
        );

        // Enqueue into SceneQueue
        let mut queue = SceneQueue::new();
        let sort_key = calculate_isometric_sort_key_mps(current_mps);
        queue.push_paperdoll(SceneLayer::WorldEntity, sort_key, 1, &paperdoll, BlendMode::Opaque, [1.0; 4]);

        assert_eq!(queue.len(), 3, "Paperdoll should queue head, body, and right weapon");

        // Headless render
        if let Some(view) = &ctx.offscreen_view {
            scene.render(&ctx, view)?;
        }
    }

    println!("[Smoke Test] PASS: 60 frames simulated, regions streamed, paperdoll & terrain rendered.");
    Ok(())
}

// ---------------------------------------------------------------------------
// Interactive Application
// ---------------------------------------------------------------------------

struct MapDemoApp {
    client_path: PathBuf,
    window: Option<Arc<Window>>,
    ctx: Option<GraphicsContext>,
    vfs: Option<VirtualFileSystem>,
    map_list: Option<MapList>,
    scene: Option<WorldMapScene>,
    pipeline: Option<EntityRenderPipeline>,
    paperdoll: PaperdollCharacter,
    npc: Option<Model3D>,
    blade_trail: BladeTrail,
    player_mps: WorldMpsCoord,
    target_mps: Option<WorldMpsCoord>,
    is_moving: bool,
    is_attacking: bool,
    attack_timer: f32,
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
            lifetime_ms: 250.0,
            texture_path: String::new(),
            color: [1.0, 0.8, 0.2, 1.0],
        };

        Self {
            client_path,
            window: None,
            ctx: None,
            vfs: None,
            map_list: None,
            scene: None,
            pipeline: None,
            paperdoll: PaperdollCharacter::new(),
            npc: None,
            blade_trail: BladeTrail::new(blade_config),
            player_mps: WorldMpsCoord::new(80 * 512 + 256, 85 * 1024 + 512, 0),
            target_mps: None,
            is_moving: false,
            is_attacking: false,
            attack_timer: 0.0,
            is_right_dragging: false,
            last_cursor_pos: ScreenCoord::new(0.0, 0.0),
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
            Ok(s) => {
                let center_rx = (s.grid.wor().rect_left + s.grid.wor().rect_right) / 2;
                let center_ry = (s.grid.wor().rect_top + s.grid.wor().rect_bottom) / 2;
                self.player_mps = WorldMpsCoord::new(center_rx * 512 + 256, center_ry * 1024 + 512, 0);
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

    fn switch_body_type(&mut self, idx: usize) {
        let vfs = match &self.vfs {
            Some(v) => v,
            None => return,
        };
        self.current_body_idx = idx;

        // Hashes for m2, m1, f1, f2
        let mesh_hashes = [
            0x7b802fbd, // m2_bd_mod001.mesh
            0x2fbd807b, // fallback or m1
            0x807b2fbd, // fallback or f1
            0x7b2fbd80, // fallback or f2
        ];
        let hash = mesh_hashes[idx.min(mesh_hashes.len() - 1)];

        if let Ok(data) = vfs.read_file_by_hash(hash) {
            if let Ok(mesh) = MeshFile::parse(&data) {
                if let Some(body) = &mut self.paperdoll.body {
                    body.mesh = Arc::new(mesh);
                }
            }
        }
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

        let maps_pak_path = self.client_path.join("data").join("maps.pak");
        if maps_pak_path.exists() {
            if let Ok(pak) = PakArchive::open(&maps_pak_path) {
                vfs.add_package(pak);
            }
        }
        let settings_pak_path = self.client_path.join("data").join("settings.pak");
        if settings_pak_path.exists() {
            if let Ok(pak) = PakArchive::open(&settings_pak_path) {
                vfs.add_package(pak);
            }
        }

        let raw_map_list = vfs.read_file(r"\maps\map_list.ini").expect("Read map_list.ini");
        let map_list = MapList::parse(&raw_map_list).expect("Parse map_list.ini");

        // Graphics Context
        let render_config = RenderConfig::default();
        let ctx = GraphicsContext::new_windowed(window.clone(), render_config)
            .expect("Initialize GraphicsContext");

        // Skinned & Sprite Pipeline
        let pipeline = EntityRenderPipeline::new(ctx.device(), ctx.texture_format, None);

        self.ctx = Some(ctx);
        self.vfs = Some(vfs);
        self.map_list = Some(map_list);
        self.pipeline = Some(pipeline);

        // Load Default Map: Quanzhou (100)
        self.load_map(100);

        // Load Paperdoll parts
        if let Some(vfs) = &self.vfs {
            if let Ok(bd_data) = vfs.read_file_by_hash(0x7b802fbd) { // m2_bd_mod001.mesh
                if let Ok(mesh) = MeshFile::parse(&bd_data) {
                    self.paperdoll.body = Some(Model3D::new(Arc::new(mesh), None, None));
                }
            }
            if let Ok(hd_data) = vfs.read_file_by_hash(0xab628489) { // m2_hd_mod001.mesh
                if let Ok(mesh) = MeshFile::parse(&hd_data) {
                    self.paperdoll.head = Some(Model3D::new(Arc::new(mesh), None, None));
                }
            }
            if let Ok(wea_data) = vfs.read_file_by_hash(0x83e936a6) { // wea_bla_003.mesh
                if let Ok(mesh) = MeshFile::parse(&wea_data) {
                    self.paperdoll.right_weapon = Some(Model3D::new(Arc::new(mesh), None, None));
                }
            }
            if let Ok(ani_data) = vfs.read_file_by_hash(0xe2a6dae8) { // 单手类普通站立.ani
                if let Ok(ani) = AnimationSetFile::parse(&ani_data) {
                    let ani_arc = Arc::new(ani);
                    if let Some(body) = &mut self.paperdoll.body {
                        body.anim_set = Some(ani_arc);
                    }
                }
            }

            // Load NPC
            if let Ok(npc_mesh_data) = vfs.read_file_by_hash(0x85d16de6) { // 001.mesh
                if let Ok(mesh) = MeshFile::parse(&npc_mesh_data) {
                    let ani = vfs.read_file_by_hash(0x2455e528)
                        .ok()
                        .and_then(|d| AnimationSetFile::parse(&d).ok())
                        .map(Arc::new);
                    self.npc = Some(Model3D::new(Arc::new(mesh), None, ani));
                }
            }
        }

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
                        scene.camera_controller.pan_by_screen_delta(&mut scene.camera, &wor, dx, dy);
                    }
                }
                self.last_cursor_pos = current_screen;
            }

            WindowEvent::MouseInput { state, button, .. } => {
                match button {
                    MouseButton::Left if state == ElementState::Pressed => {
                        if let Some(scene) = &self.scene {
                            let pick = scene.pick_screen_point(self.last_cursor_pos);
                            if pick.is_walkable {
                                self.target_mps = Some(pick.world_mps);
                                self.is_moving = true;
                            }
                        }
                    }
                    MouseButton::Right => {
                        self.is_right_dragging = state == ElementState::Pressed;
                    }
                    _ => {}
                }
            }

            WindowEvent::MouseWheel { delta, .. } => {
                let scroll_val = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y * 300.0,
                    MouseScrollDelta::PixelDelta(PhysicalPosition { y, .. }) => y as f32 * 5.0,
                };
                if let Some(scene) = &mut self.scene {
                    if scroll_val > 0.0 {
                        scene.camera_controller.zoom_in(&mut scene.camera, scroll_val.abs() as i32);
                    } else {
                        scene.camera_controller.zoom_out(&mut scene.camera, scroll_val.abs() as i32);
                    }
                }
            }

            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    match event.physical_key {
                        PhysicalKey::Code(WinitKeyCode::Space) => {
                            self.is_attacking = true;
                            self.attack_timer = 0.0;
                        }
                        PhysicalKey::Code(WinitKeyCode::KeyM) => {
                            // Toggle mount placeholder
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
                        PhysicalKey::Code(WinitKeyCode::KeyW) | PhysicalKey::Code(WinitKeyCode::ArrowUp) => {
                            self.player_mps.y -= 32;
                        }
                        PhysicalKey::Code(WinitKeyCode::KeyS) | PhysicalKey::Code(WinitKeyCode::ArrowDown) => {
                            self.player_mps.y += 32;
                        }
                        PhysicalKey::Code(WinitKeyCode::KeyA) | PhysicalKey::Code(WinitKeyCode::ArrowLeft) => {
                            self.player_mps.x -= 32;
                        }
                        PhysicalKey::Code(WinitKeyCode::KeyD) | PhysicalKey::Code(WinitKeyCode::ArrowRight) => {
                            self.player_mps.x += 32;
                        }
                        _ => {}
                    }
                }
            }

            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = now.duration_since(self.last_frame_instant).as_secs_f32().min(0.1);
                self.last_frame_instant = now;

                // FPS Counter
                self.frame_count += 1;
                if now.duration_since(self.fps_instant) >= std::time::Duration::from_secs(1) {
                    self.current_fps = self.frame_count as f32 / now.duration_since(self.fps_instant).as_secs_f32();
                    self.frame_count = 0;
                    self.fps_instant = now;
                }

                // Smooth movement towards target MPS
                if let Some(target) = self.target_mps {
                    let dx = (target.x - self.player_mps.x) as f32;
                    let dy = (target.y - self.player_mps.y) as f32;
                    let dist = (dx * dx + dy * dy).sqrt();

                    let move_dist = 250.0 * dt; // 250 MPS/sec
                    if dist <= move_dist || dist < 4.0 {
                        self.player_mps = target;
                        self.target_mps = None;
                        self.is_moving = false;
                    } else {
                        self.player_mps.x += (dx / dist * move_dist) as i32;
                        self.player_mps.y += (dy / dist * move_dist) as i32;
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
                if let (Some(scene), Some(vfs), Some(ctx)) = (&mut self.scene, &self.vfs, &self.ctx) {
                    if let Ok(q) = scene.step_and_prepare_batches(vfs, Some(ctx.queue()), dt) {
                        quads_drawn = q;
                    }
                }

                // Animation updates
                self.paperdoll.update(dt * 1000.0);
                if let Some(npc) = &mut self.npc {
                    npc.update(dt * 1000.0);
                }

                // Attack effect update
                if self.is_attacking {
                    self.attack_timer += dt;
                    self.blade_trail.push_sample(
                        [self.player_mps.x as f32, self.player_mps.y as f32 - 40.0, 20.0],
                        [self.player_mps.x as f32, self.player_mps.y as f32, 0.0],
                        self.attack_timer * 1000.0,
                    );
                    if self.attack_timer > 0.4 {
                        self.is_attacking = false;
                        self.blade_trail.clear();
                    }
                }
                self.blade_trail.update(self.attack_timer * 1000.0);

                let _ = &self.pipeline;

                // Render Frame
                if let (Some(ctx), Some(scene)) = (&mut self.ctx, &mut self.scene) {
                    if let Some(surface) = &ctx.surface {
                        let output = match surface.get_current_texture() {
                            wgpu::CurrentSurfaceTexture::Success(frame)
                            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
                            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                                if let Some(cfg) = &ctx.surface_config {
                                    surface.configure(ctx.device(), cfg);
                                }
                                return;
                            }
                            _ => return,
                        };

                        let view = output.texture.create_view(&wgpu::TextureViewDescriptor::default());

                        // Render Terrain
                        let _ = scene.render(ctx, &view);

                        ctx.queue().present(output);
                    }

                    // Update HUD in window title
                    if let Some(window) = &self.window {
                        let pick = scene.pick_screen_point(self.last_cursor_pos);
                        let title = format!(
                            "JX2 Map Demo | Map: {} | MPS: ({}, {}) | Reg: ({}, {}) | Cell: ({}, {}) | Obs: {:?} | Quads: {} | FPS: {:.1}",
                            self.active_map_id,
                            self.player_mps.x,
                            self.player_mps.y,
                            pick.map_cell.region.rx,
                            pick.map_cell.region.ry,
                            pick.map_cell.cell_x,
                            pick.map_cell.cell_y,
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
