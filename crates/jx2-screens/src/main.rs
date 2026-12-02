use std::cell::RefCell;
use std::error::Error;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jx2_app::config::AppConfig;
use jx2_app::window::AppWindow;
use jx2_audio::AudioEngine;
use jx2_item::ItemAttributeTables;
use jx2_render::{GraphicsContext, RenderConfig};
use jx2_screens::bishop_session::RealmEntry;
use jx2_screens::host::{load_runtime_fonts, ScreenHost, WorldBootstrap};
use jx2_screens::options::LiveSettingsSink;
use jx2_text::font::FontSet;
use jx2_ui::render::{FontMetrics, UiRenderer, UiSpriteAtlas, DEFAULT_ATLAS_SIZE};
use jx2_vfs::{FindFileMode, Vfs, VfsConfig};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 0.04,
    g: 0.07,
    b: 0.10,
    a: 1.0,
};

struct ActiveWindow {
    window: Rc<RefCell<AppWindow>>,
    context: GraphicsContext,
    atlas: UiSpriteAtlas,
    fonts: FontSet,
    renderer: UiRenderer,
    host: ScreenHost,
    started_at: Instant,
    surface_size: (u32, u32),
}

#[derive(Default)]
struct ScreenApp {
    state: Option<ActiveWindow>,
    fatal_error: Option<Box<dyn Error>>,
}

impl ScreenApp {
    fn init_window(event_loop: &ActiveEventLoop) -> Result<ActiveWindow, Box<dyn Error>> {
        let config_root = PathBuf::from(".");
        let config_path = config_root.join("config.ini");
        let mut config = AppConfig::from_file_or_default(&config_path);
        config.title = "Screen Workspace".into();

        let window = Rc::new(RefCell::new(AppWindow::create(event_loop, config.clone())?));
        let (size, raw_window) = {
            let win = window.borrow();
            (win.physical_size(), win.raw_window().clone())
        };
        let dims = (size.width.max(1), size.height.max(1));

        let addr: SocketAddr = std::env::var("BISHOP_ADDR")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 32489)));
        let realms = vec![RealmEntry {
            id: "local".to_string(),
            name: "LOCAL REALM".to_string(),
            addr,
        }];
        let ui_asset_dir = std::env::var_os("JX2_UI_ASSET_DIR").map(PathBuf::from);
        let mut host = ScreenHost::with_project_ui(
            dims,
            realms,
            Some(config_path.clone()),
            ui_asset_dir.as_deref(),
        )?;
        let world_bootstrap = load_world_bootstrap();
        let audio_vfs = world_bootstrap
            .as_ref()
            .map(|b| Arc::clone(&b.vfs))
            .unwrap_or_else(|| Arc::new(Vfs::new(&config_root, FindFileMode::DiskFirst)));
        if let Some(bootstrap) = world_bootstrap {
            host.set_world_bootstrap(bootstrap);
        }
        let audio = AudioEngine::new(Arc::clone(&audio_vfs))
            .or_else(|_| AudioEngine::mock(Arc::clone(&audio_vfs)))?
            .with_config_root(&config_root)?;
        let win_ref = Rc::clone(&window);
        host.set_settings_sink(Box::new(LiveSettingsSink::new(
            config,
            config_path,
            audio,
            move |mode| win_ref.borrow_mut().set_fullscreen(mode),
        )));

        let font_dir = resolve_client_data_dir();
        let fonts = load_runtime_fonts(font_dir.as_deref())?;
        let context = GraphicsContext::new_windowed(raw_window, RenderConfig::default())?;
        let atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
        let renderer = UiRenderer::new(
            context.device(),
            context.queue(),
            context.texture_format,
            &atlas,
            &fonts,
            dims,
        )?;
        window.borrow().request_redraw();

        Ok(ActiveWindow {
            window,
            context,
            atlas,
            fonts,
            renderer,
            host,
            started_at: Instant::now(),
            surface_size: (size.width, size.height),
        })
    }
}

fn client_data_candidates() -> impl Iterator<Item = PathBuf> {
    [
        std::env::var_os("JX2_DATA_DIR").map(PathBuf::from),
        std::env::var_os("JX2_CLIENT_DIR").map(PathBuf::from),
        Some(PathBuf::from("data")),
        Some(PathBuf::from(".")),
    ]
    .into_iter()
    .flatten()
}

fn resolve_client_data_dir() -> Option<PathBuf> {
    client_data_candidates()
        .flat_map(|dir| [dir.join("data"), dir])
        // Let the loader report inaccessible archives alongside malformed ones.
        .find(|dir| dir.join("font.pak").try_exists().unwrap_or(true))
}

fn load_world_bootstrap() -> Option<WorldBootstrap> {
    let root = client_data_candidates().find(|dir| dir.join("package.ini").is_file())?;
    let vfs = Vfs::init(VfsConfig {
        root_dir: root,
        package_ini_name: "package.ini".into(),
        find_mode: FindFileMode::PakFirst,
    })
    .ok()?;
    let vfs = Arc::new(vfs);
    let tables = ItemAttributeTables::from_vfs(&vfs).ok();
    Some(WorldBootstrap { vfs, tables })
}

fn elapsed_ms(started_at: Instant) -> u32 {
    started_at.elapsed().as_millis().min(u32::MAX as u128) as u32
}

impl ApplicationHandler for ScreenApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        match Self::init_window(event_loop) {
            Ok(active) => self.state = Some(active),
            Err(err) => {
                self.fatal_error = Some(err);
                event_loop.exit();
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(active) = self.state.as_mut() else {
            return;
        };
        if window_id != active.window.borrow().id() {
            return;
        }

        match event {
            WindowEvent::CloseRequested => {
                active.host.disconnect_active_sessions();
                event_loop.exit();
            }
            WindowEvent::Resized(new_size) => {
                active.surface_size = (new_size.width, new_size.height);
                if new_size.width == 0 || new_size.height == 0 {
                    return;
                }
                active.context.resize(new_size.width, new_size.height);
                active.renderer.set_resolution(
                    active.context.queue(),
                    new_size.width,
                    new_size.height,
                );
                let now_ms = elapsed_ms(active.started_at);
                let metrics = FontMetrics::new(&active.fonts);
                let _ = active.host.handle_window_event(&event, now_ms, &metrics);
                active.window.borrow().request_redraw();
            }
            WindowEvent::RedrawRequested => {
                if active.surface_size.0 == 0 || active.surface_size.1 == 0 {
                    return;
                }
                let now_ms = elapsed_ms(active.started_at);
                active.host.tick(now_ms);
                let metrics = FontMetrics::new(&active.fonts);
                let draw_list = active.host.draw_list(now_ms, &metrics);
                match active.host.fill_sprite_atlas(&mut active.atlas, &draw_list) {
                    Ok(true) => active
                        .renderer
                        .update_sprite_atlas(active.context.queue(), &active.atlas),
                    Ok(false) => {}
                    Err(err) => {
                        self.fatal_error = Some(err.into());
                        event_loop.exit();
                        return;
                    }
                }

                let Some(surface) = active.context.surface.as_ref() else {
                    return;
                };
                match surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(frame)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                        let view = frame
                            .texture
                            .create_view(&wgpu::TextureViewDescriptor::default());
                        let _ = active.renderer.draw(
                            active.context.device(),
                            active.context.queue(),
                            &view,
                            &draw_list,
                            &active.atlas,
                            Some(CLEAR_COLOR),
                        );
                        active.context.queue().present(frame);
                    }
                    wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                        if let Some(cfg) = &active.context.surface_config {
                            surface.configure(active.context.device(), cfg);
                        }
                    }
                    wgpu::CurrentSurfaceTexture::Timeout
                    | wgpu::CurrentSurfaceTexture::Occluded => {}
                    other => {
                        self.fatal_error =
                            Some(format!("Failed to acquire surface texture: {other:?}").into());
                        event_loop.exit();
                    }
                }
            }
            _ => {
                let now_ms = elapsed_ms(active.started_at);
                let metrics = FontMetrics::new(&active.fonts);
                let result = active.host.handle_window_event(&event, now_ms, &metrics);
                if active.host.exit_requested() {
                    event_loop.exit();
                    return;
                }
                if result.redraw || result.consumed {
                    active.window.borrow().request_redraw();
                }
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::WaitUntil(
            Instant::now() + Duration::from_millis(16),
        ));
        if let Some(active) = self.state.as_ref() {
            if active.surface_size.0 > 0 && active.surface_size.1 > 0 {
                active.window.borrow().request_redraw();
            }
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let event_loop = EventLoop::new()?;
    let mut app = ScreenApp::default();
    event_loop.run_app(&mut app)?;
    if let Some(err) = app.fatal_error {
        return Err(err);
    }
    Ok(())
}
