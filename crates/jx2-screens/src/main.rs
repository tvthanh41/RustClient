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
use jx2_screens::host::{
    load_runtime_fonts, open_legacy_sprite_source, ScreenHost, WorldBootstrap,
};
use jx2_screens::options::LiveSettingsSink;
use jx2_text::font::FontSet;
use jx2_ui::render::{
    FontMetrics, PakSpriteSource, SpriteKey, UiRenderer, UiSpriteAtlas, DEFAULT_ATLAS_SIZE,
};
use jx2_ui::{DrawList, UiError};
use jx2_vfs::{hash_virtual_path, FindFileMode, Vfs, VfsConfig};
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

type SharedPakSource = Rc<RefCell<PakSpriteSource>>;

struct ActiveWindow {
    window: Rc<RefCell<AppWindow>>,
    context: GraphicsContext,
    atlas: UiSpriteAtlas,
    fonts: FontSet,
    renderer: UiRenderer,
    host: ScreenHost,
    sprite_source: Option<SharedPakSource>,
    active_sprite_keys: Vec<SpriteKey>,
    started_at: Instant,
    surface_size: (u32, u32),
}

#[derive(Default)]
struct ScreenApp {
    state: Option<ActiveWindow>,
    fatal_error: Option<Box<dyn Error>>,
    preview: Option<ArchivePreview>,
}

struct ArchivePreview {
    layout_hash: u32,
    archives: Vec<PathBuf>,
}

impl ArchivePreview {
    fn from_args() -> Result<Option<Self>, Box<dyn Error>> {
        let mut args = std::env::args_os().skip(1);
        let Some(flag) = args.next() else {
            return Ok(None);
        };
        let usage = "Usage: jx2-screens --preview-ui <virtual-layout-path> <highest-priority.pak> [more.pak ...]";
        if flag != "--preview-ui" {
            return Err(usage.into());
        }
        let layout = args
            .next()
            .and_then(|path| path.into_string().ok())
            .ok_or(usage)?;
        let archives: Vec<_> = args.map(PathBuf::from).collect();
        if layout.trim().is_empty() || archives.is_empty() {
            return Err(usage.into());
        }
        Ok(Some(Self {
            layout_hash: hash_virtual_path(&layout),
            archives,
        }))
    }
}

impl ScreenApp {
    fn init_window(
        event_loop: &ActiveEventLoop,
        preview: Option<&ArchivePreview>,
    ) -> Result<ActiveWindow, Box<dyn Error>> {
        let config_path = PathBuf::from("config.ini");
        let mut config = AppConfig::from_file_or_default(&config_path);
        config.title = if preview.is_some() {
            "Archive Layout Preview"
        } else {
            "Screen Workspace"
        }
        .into();
        let window = Rc::new(RefCell::new(AppWindow::create(event_loop, config.clone())?));
        let (size, raw_window) = {
            let win = window.borrow();
            (win.physical_size(), win.raw_window().clone())
        };
        let dims = (size.width.max(1), size.height.max(1));
        let (host, sprite_source, fonts) = if let Some(preview) = preview {
            let source = Rc::new(RefCell::new(PakSpriteSource::from_pak_paths(
                &preview.archives,
            )?));
            let host =
                ScreenHost::with_archived_layout(dims, Rc::clone(&source), preview.layout_hash)?;
            (host, Some(source), load_runtime_fonts(None)?)
        } else {
            let font_dir = resolve_client_data_dir();
            let pak_dir = font_dir.clone().or_else(resolve_legacy_pak_dir);
            let candidate_source = match pak_dir.as_deref() {
                Some(dir) => open_legacy_sprite_source(dir)?,
                None => None,
            };
            let (host, sprite_source) =
                Self::init_login(dims, config, config_path, &window, candidate_source)?;
            (
                host,
                sprite_source,
                load_runtime_fonts(font_dir.as_deref())?,
            )
        };
        let context = GraphicsContext::new_windowed(raw_window, RenderConfig::default())?;
        let atlas = if sprite_source.is_some() {
            UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE)
        } else {
            UiSpriteAtlas::new(64)
        };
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
            sprite_source,
            active_sprite_keys: Vec::new(),
            started_at: Instant::now(),
            surface_size: (size.width, size.height),
        })
    }

    fn init_login(
        dims: (u32, u32),
        config: AppConfig,
        config_path: PathBuf,
        window: &Rc<RefCell<AppWindow>>,
        sprite_source: Option<SharedPakSource>,
    ) -> Result<(ScreenHost, Option<SharedPakSource>), Box<dyn Error>> {
        let config_root = PathBuf::from(".");
        let addr: SocketAddr = std::env::var("BISHOP_ADDR")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 32489)));
        let realms = vec![RealmEntry {
            id: "local".to_string(),
            name: "LOCAL REALM".to_string(),
            addr,
        }];
        let (mut host, active_source) = match sprite_source {
            Some(source) => match ScreenHost::with_login_and_paks(
                dims,
                realms.clone(),
                Some(config_path.clone()),
                Rc::clone(&source),
            ) {
                Ok(host) => (host, Some(source)),
                Err(UiError::EntryNotFound { .. }) => (
                    ScreenHost::with_login(dims, realms, Some(config_path.clone()))?,
                    None,
                ),
                Err(err) => return Err(Box::new(err)),
            },
            None => (
                ScreenHost::with_login(dims, realms, Some(config_path.clone()))?,
                None,
            ),
        };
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
        let shortcut_ini_path = config_root.join("UserData").join("shortcuts.ini");
        host.set_shortcut_ini_path(shortcut_ini_path);
        let win_ref = Rc::clone(window);
        host.set_settings_sink(Box::new(LiveSettingsSink::new(
            config,
            config_path,
            audio,
            move |mode| win_ref.borrow_mut().set_fullscreen(mode),
        )));

        Ok((host, active_source))
    }
}

impl ActiveWindow {
    fn sync_sprite_atlas(&mut self, draw_list: &DrawList) -> Result<(), String> {
        let Some(source) = self.sprite_source.as_ref() else {
            return Ok(());
        };
        let keys = self.host.collect_active_sprite_keys(draw_list);
        if keys == self.active_sprite_keys {
            return Ok(());
        }
        let mut source = source.borrow_mut();
        let added = self.atlas.fill_from(&mut *source, &keys);
        if !self.atlas.overflow().is_empty() {
            // A previous screen can occupy space even after its widgets close.
            let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
            atlas.fill_from(&mut *source, &keys);
            if !atlas.overflow().is_empty() {
                return Err(format!(
                    "Active UI images exceed the {DEFAULT_ATLAS_SIZE}px sprite atlas: {:?}",
                    atlas.overflow()
                ));
            }
            self.atlas = atlas;
            self.renderer
                .update_sprite_atlas(self.context.queue(), &self.atlas);
        } else if added > 0 {
            self.renderer
                .update_sprite_atlas(self.context.queue(), &self.atlas);
        }
        self.active_sprite_keys = keys;
        Ok(())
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

fn resolve_legacy_pak_dir() -> Option<PathBuf> {
    client_data_candidates()
        .flat_map(|dir| [dir.join("data"), dir])
        .find(|dir| dir.join("shiina.pak").is_file() || dir.join("ui.pak").is_file())
}

const WORLD_PACKAGE_INI_NAMES: [&str; 3] = ["EopiVip.ini", "EoPiVIP.ini", "package.ini"];

fn resolve_world_package_ini<I: IntoIterator<Item = PathBuf>>(
    candidates: I,
) -> Option<(PathBuf, String)> {
    for candidate in candidates {
        let parent = candidate.parent().map(|parent| {
            if parent.as_os_str().is_empty() {
                PathBuf::from(".")
            } else {
                parent.to_path_buf()
            }
        });
        for root in [Some(candidate), parent].into_iter().flatten() {
            for ini_name in WORLD_PACKAGE_INI_NAMES {
                if root.join(ini_name).is_file() {
                    return Some((root, ini_name.to_string()));
                }
            }
        }
    }
    None
}

fn load_world_bootstrap() -> Option<WorldBootstrap> {
    let (root_dir, package_ini_name) = resolve_world_package_ini(client_data_candidates())?;
    let vfs = Vfs::init(VfsConfig {
        root_dir,
        package_ini_name,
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
        match Self::init_window(event_loop, self.preview.as_ref()) {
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
                if let Some(outcome) = active.host.take_last_automation_outcome() {
                    tracing::debug!(
                        used_potion = ?outcome.used_potion_item_id,
                        selected_target = ?outcome.selected_target_dw_id,
                        "automation QoL tick outcome"
                    );
                    if outcome.selected_target_dw_id.is_some() {
                        active.window.borrow().request_redraw();
                    }
                }
                let metrics = FontMetrics::new(&active.fonts);
                let draw_list = active.host.draw_list(now_ms, &metrics);
                if let Err(err) = active.sync_sprite_atlas(&draw_list) {
                    self.fatal_error = Some(err.into());
                    event_loop.exit();
                    return;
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
    let mut app = ScreenApp {
        preview: ArchivePreview::from_args()?,
        ..ScreenApp::default()
    };
    event_loop.run_app(&mut app)?;
    if let Some(err) = app.fatal_error {
        return Err(err);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TempDirGuard {
        path: PathBuf,
    }

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            static NEXT_ID: AtomicU64 = AtomicU64::new(0);
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("jx2_screens_{label}_{}_{id}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp test dir");
            Self { path }
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn resolve_world_package_ini_accepts_data_dir_parent_and_prefers_eopivip() {
        let temp_root = TempDirGuard::new("prefer_eopivip");
        let data_dir = temp_root.path.join("data");
        fs::create_dir_all(&data_dir).expect("create data dir");
        fs::write(temp_root.path.join("package.ini"), "[Package]\n").expect("write package.ini");
        fs::write(temp_root.path.join("EopiVip.ini"), "[Package]\n").expect("write EopiVip.ini");

        let resolved = resolve_world_package_ini([data_dir]);
        assert_eq!(
            resolved,
            Some((temp_root.path.clone(), "EopiVip.ini".to_string()))
        );
    }

    #[test]
    fn resolve_world_package_ini_falls_back_to_package_ini_when_eopivip_absent() {
        let temp_root = TempDirGuard::new("fallback_package_ini");
        fs::write(temp_root.path.join("package.ini"), "[Package]\n").expect("write package.ini");

        assert_eq!(
            resolve_world_package_ini([temp_root.path.clone()]),
            Some((temp_root.path.clone(), "package.ini".to_string()))
        );

        let empty_dir = TempDirGuard::new("empty_dir");
        assert_eq!(resolve_world_package_ini([empty_dir.path.clone()]), None);
    }

    #[test]
    fn load_world_bootstrap_from_real_client_mounts_shiina_and_settings_when_present() {
        let data_dir = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data");
        if !data_dir.is_dir() {
            return;
        }

        let (root_dir, package_ini_name) =
            resolve_world_package_ini([data_dir]).expect("resolve real client package ini");
        let vfs = Vfs::init(VfsConfig {
            root_dir,
            package_ini_name,
            find_mode: FindFileMode::PakFirst,
        })
        .expect("initialize VFS from real client");

        let names: Vec<String> = vfs
            .package_names()
            .into_iter()
            .map(|name| name.to_ascii_lowercase())
            .collect();
        assert!(
            names.iter().any(|name| name == "shiina.pak"),
            "expected shiina.pak in mounted packages, got {names:?}"
        );
        assert!(
            names.iter().any(|name| name == "settings.pak"),
            "expected settings.pak in mounted packages, got {names:?}"
        );
        assert!(ItemAttributeTables::from_vfs(&vfs).is_ok());
    }
}
