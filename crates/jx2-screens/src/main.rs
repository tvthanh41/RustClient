#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use jx2_app::config::{AppConfig, WindowMode};
use jx2_app::window::AppWindow;
use jx2_audio::AudioEngine;
use jx2_item::ItemAttributeTables;
use jx2_render::{GraphicsContext, RenderConfig};
use jx2_screens::diagnostics::{
    append_log_line, init_diagnostics, ActiveLog, BufferedLogWriter, LogOptions,
};
use jx2_screens::frame_pacing::FramePacer;
use jx2_screens::frame_telemetry::{
    format_window_title, FrameKind, FrameStageDurations, FrameTelemetry, WindowGraphicsInfo,
};
use jx2_screens::host::{
    load_runtime_fonts, load_runtime_fonts_from_vfs, open_legacy_sprite_source, ScreenHost,
    WorldBootstrap,
};
use jx2_screens::install_root::{load_login_catalog, InstallRoot};
use jx2_screens::options::LiveSettingsSink;
use jx2_screens::role_preview::RolePreviewRenderer;
use jx2_screens::screenshot::{screenshot_dir, write_screenshot_png};
use jx2_screens::{TerrainStreamingMode, WorldGpuRenderer};
use jx2_text::font::FontSet;
use jx2_ui::render::{
    collect_sprite_keys, DrawItem, FontMetrics, PakSpriteSource, SpriteKey, UiRenderer,
    UiSpriteAtlas, DEFAULT_ATLAS_SIZE,
};
use jx2_ui::{
    DrawList, ExternalTextureId, RectI, UiError, F3_PAPERDOLL_TEXTURE_ID, F3_PET_VIEW_TEXTURE_ID,
    IB_PREVIEW_TEXTURE_ID,
};
use jx2_vfs::{hash_virtual_path, FindFileMode, Vfs, VfsConfig};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{ImePurpose, WindowId};

const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 0.04,
    g: 0.07,
    b: 0.10,
    a: 1.0,
};

type SharedPakSource = Rc<RefCell<PakSpriteSource>>;

struct F3PaperdollTarget {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

struct ActiveWindow {
    window: Rc<RefCell<AppWindow>>,
    context: GraphicsContext,
    atlas: UiSpriteAtlas,
    fonts: FontSet,
    renderer: UiRenderer,
    world_renderer: Option<WorldGpuRenderer>,
    role_preview_renderer: Option<RolePreviewRenderer>,
    f3_paperdoll_renderer: Option<RolePreviewRenderer>,
    f3_paperdoll_target: Option<F3PaperdollTarget>,
    f3_pet_view_target: Option<F3PaperdollTarget>,
    ib_preview_target: Option<F3PaperdollTarget>,
    dynamic_view_targets: HashMap<ExternalTextureId, F3PaperdollTarget>,
    host: ScreenHost,
    sprite_source: Option<SharedPakSource>,
    synced_tree_revision: Option<u64>,
    unresolvable_sprite_keys: HashSet<SpriteKey>,
    started_at: Instant,
    frame_pacer: FramePacer,
    frame_telemetry: FrameTelemetry,
    base_title: String,
    last_window_title: String,
    log_flusher: Option<BufferedLogWriter>,
    surface_size: (u32, u32),
    modifiers: ModifiersState,
    last_ime_state: Option<(RectI, bool)>,
    cap_path: String,
    install_root_dir: PathBuf,
}

enum FrameDrawLists {
    Single(DrawList),
    LoginPreview { bg: DrawList, fg: DrawList },
}

struct ScreenApp {
    state: Option<ActiveWindow>,
    fatal_error: Option<Box<dyn Error>>,
    preview: Option<ArchivePreview>,
    display: DisplayCli,
    install_root: InstallRoot,
    log_flusher: Option<BufferedLogWriter>,
}

/// Display overrides from `--windowed` / `--resolution WxH`.
#[derive(Debug, Default, PartialEq, Eq)]
struct DisplayCli {
    windowed: bool,
    resolution: Option<(u32, u32)>,
}

struct CliOptions {
    display: DisplayCli,
    preview: Option<ArchivePreview>,
    log: LogOptions,
}

struct ArchivePreview {
    layout_hash: u32,
    archives: Vec<PathBuf>,
}

impl CliOptions {
    fn parse_from<I: IntoIterator<Item = std::ffi::OsString>>(
        args: I,
    ) -> Result<Self, Box<dyn Error>> {
        let usage = "Usage: jx2-client [--windowed] [--resolution <W>x<H>] [--log-level <directive>] [--log-file <path>] [--preview-ui <virtual-layout-path> <highest-priority.pak> [more.pak ...]]";
        let mut display = DisplayCli::default();
        let mut preview = None;
        let mut log = LogOptions::default();
        let mut args = args.into_iter();
        while let Some(flag) = args.next() {
            match flag.to_string_lossy().as_ref() {
                "--windowed" => display.windowed = true,
                "--resolution" => {
                    let raw = args.next().ok_or(usage)?;
                    display.resolution = Some(
                        jx2_app::config::parse_resolution(&raw.to_string_lossy()).ok_or(usage)?,
                    );
                }
                "--preview-ui" => {
                    let layout = args
                        .next()
                        .and_then(|path| path.into_string().ok())
                        .ok_or(usage)?;
                    let archives: Vec<_> = args.by_ref().map(PathBuf::from).collect();
                    if layout.trim().is_empty() || archives.is_empty() {
                        return Err(usage.into());
                    }
                    preview = Some(ArchivePreview {
                        layout_hash: hash_virtual_path(&layout),
                        archives,
                    });
                }
                "--log-level" => {
                    log.level = Some(
                        args.next()
                            .and_then(|v| v.into_string().ok())
                            .ok_or(usage)?,
                    );
                }
                "--log-file" => {
                    log.file = Some(PathBuf::from(args.next().ok_or(usage)?));
                }
                _ => return Err(usage.into()),
            }
        }
        Ok(Self {
            display,
            preview,
            log,
        })
    }
}

impl ScreenApp {
    fn new(
        preview: Option<ArchivePreview>,
        display: DisplayCli,
        install_root: InstallRoot,
        log_flusher: Option<BufferedLogWriter>,
    ) -> Self {
        Self {
            state: None,
            fatal_error: None,
            preview,
            display,
            install_root,
            log_flusher,
        }
    }

    fn init_window(
        event_loop: &ActiveEventLoop,
        preview: Option<&ArchivePreview>,
        display: &DisplayCli,
        install_root: &InstallRoot,
        log_flusher: Option<BufferedLogWriter>,
    ) -> Result<ActiveWindow, Box<dyn Error>> {
        let config_path = install_root.config_ini_path();
        let mut config = AppConfig::from_file_or_default(&config_path);
        if display.windowed {
            config.mode = WindowMode::Windowed;
        }
        if let Some((w, h)) = display.resolution {
            config.width = w;
            config.height = h;
        }
        if preview.is_some() {
            config.title = "Archive Layout Preview".into();
        }
        let base_title = config.title.clone();
        let paint_fps = config.paint_fps;
        let cap_path = config.cap_path.clone();
        let render_config = RenderConfig {
            prerender_ground: config.prerender_ground,
            max_batched_quad_count: RenderConfig::default().max_batched_quad_count,
            dynamic_light: config.dynamic_light,
            vsync: config.vsync,
        };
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
            let font_dir = install_root.font_dir();
            let pak_dir = resolve_legacy_sprite_dir(install_root, font_dir.as_deref());
            let candidate_source = match pak_dir.as_deref() {
                Some(dir) => open_legacy_sprite_source(dir)?,
                None => None,
            };
            let (host, sprite_source) = Self::init_login(
                dims,
                config,
                config_path,
                &window,
                candidate_source,
                install_root,
            )?;
            let runtime_fonts = load_runtime_fonts_from_vfs(
                host.world_vfs().map(Arc::as_ref),
                font_dir.as_deref(),
            )?;
            (host, sprite_source, runtime_fonts)
        };
        let context = GraphicsContext::new_windowed(raw_window, render_config)?;
        if let Some(info) = WindowGraphicsInfo::from_context(&context, paint_fps) {
            info.log_window_graphics_config();
        }
        let mut atlas = if sprite_source.is_some() {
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
        atlas.clear_dirty();
        let surface_size = (size.width, size.height);
        let world_renderer = if preview.is_some() {
            None
        } else {
            Some(
                WorldGpuRenderer::new(&context, surface_size).with_terrain_streaming_mode(
                    TerrainStreamingMode::Async {
                        upload_budget: Duration::from_millis(2),
                    },
                ),
            )
        };
        window.borrow().request_redraw();

        let now = Instant::now();
        Ok(ActiveWindow {
            window,
            context,
            atlas,
            fonts,
            renderer,
            world_renderer,
            role_preview_renderer: None,
            f3_paperdoll_renderer: None,
            f3_paperdoll_target: None,
            f3_pet_view_target: None,
            ib_preview_target: None,
            dynamic_view_targets: HashMap::new(),
            host,
            sprite_source,
            synced_tree_revision: None,
            unresolvable_sprite_keys: HashSet::new(),
            started_at: now,
            frame_pacer: FramePacer::new(paint_fps, now),
            frame_telemetry: FrameTelemetry::new(now),
            base_title: base_title.clone(),
            last_window_title: base_title,
            log_flusher,
            surface_size,
            modifiers: ModifiersState::empty(),
            last_ime_state: None,
            cap_path,
            install_root_dir: install_root.root_dir().to_path_buf(),
        })
    }

    fn init_login(
        dims: (u32, u32),
        config: AppConfig,
        config_path: PathBuf,
        window: &Rc<RefCell<AppWindow>>,
        sprite_source: Option<SharedPakSource>,
        install_root: &InstallRoot,
    ) -> Result<(ScreenHost, Option<SharedPakSource>), Box<dyn Error>> {
        let config_root = install_root.root_dir();
        let env_bishop = std::env::var("BISHOP_ADDR").ok();
        let catalog = load_login_catalog(install_root, &config, env_bishop.as_deref());
        let (mut host, active_source) = match sprite_source {
            Some(source) => match ScreenHost::with_login_catalog_and_paks(
                dims,
                catalog.clone(),
                Some(config_path.clone()),
                Rc::clone(&source),
            ) {
                Ok(mut host) => {
                    let _ = host.open_logo_splash();
                    (host, Some(source))
                }
                Err(UiError::EntryNotFound { .. }) => (
                    ScreenHost::with_login_catalog(dims, catalog, Some(config_path.clone()))?,
                    None,
                ),
                Err(err) => return Err(Box::new(err)),
            },
            None => (
                ScreenHost::with_login_catalog(dims, catalog, Some(config_path.clone()))?,
                None,
            ),
        };
        let world_bootstrap = load_world_bootstrap(install_root);
        let audio_vfs = world_bootstrap
            .as_ref()
            .map(|b| Arc::clone(&b.vfs))
            .unwrap_or_else(|| Arc::new(Vfs::new(config_root, FindFileMode::DiskFirst)));
        if let Some(bootstrap) = world_bootstrap {
            host.set_world_bootstrap(bootstrap);
        }
        let audio = Rc::new(RefCell::new(
            AudioEngine::new(Arc::clone(&audio_vfs))
                .or_else(|_| AudioEngine::mock(Arc::clone(&audio_vfs)))?
                .with_config_root(config_root)?,
        ));
        host.set_audio_engine(Rc::clone(&audio), Some(&audio_vfs));
        host.set_shortcut_ini_path(install_root.shortcuts_ini_path());
        host.set_ui_common_ini_path(install_root.ui_common_ini_path());
        let win_ref = Rc::clone(window);
        host.set_settings_sink(Box::new(LiveSettingsSink::new(
            config,
            config_path,
            Rc::clone(&audio),
            move |mode, (w, h)| {
                tracing::info!(
                    ?mode,
                    width = w,
                    height = h,
                    "options: apply display settings"
                );
                win_ref.borrow_mut().apply_display_settings(mode, w, h)
            },
        )));

        Ok((host, active_source))
    }
}

impl ActiveWindow {
    fn flush_frame_telemetry(&mut self, now: Instant) {
        if let Some(sample) = self.frame_telemetry.poll_title_fps(now) {
            let next_title = format_window_title(&self.base_title, &sample);
            if self.last_window_title != next_title {
                self.window.borrow().set_title(&next_title);
                self.last_window_title = next_title;
            }
        }
        if self.frame_telemetry.maybe_emit_summary(now) {
            if let Some(flusher) = &self.log_flusher {
                flusher.flush();
            }
        }
    }

    fn sync_sprite_atlas(&mut self, draw_lists: &[&DrawList]) -> Result<(), String> {
        let Some(source) = self.sprite_source.as_ref() else {
            return Ok(());
        };
        let mut missing = Vec::new();
        for draw_list in draw_lists {
            for item in &draw_list.items {
                if let DrawItem::Quad(quad) = item {
                    if self.atlas.entry(quad.key).is_none()
                        && !self.unresolvable_sprite_keys.contains(&quad.key)
                    {
                        missing.push(quad.key);
                    }
                }
            }
        }
        let tree_revision = self.host.shell().tree_revision();
        if self.synced_tree_revision != Some(tree_revision) {
            for screen in self.host.shell().screens() {
                for key in collect_sprite_keys(&screen.tree) {
                    if self.atlas.entry(key).is_none()
                        && !self.unresolvable_sprite_keys.contains(&key)
                    {
                        missing.push(key);
                    }
                }
            }
            self.synced_tree_revision = Some(tree_revision);
        }
        if missing.is_empty() {
            return Ok(());
        }
        let mut source = source.borrow_mut();
        let added = self.atlas.fill_from(&mut *source, &missing);
        if !self.atlas.overflow().is_empty() {
            // A previous screen can occupy space even after its widgets close.
            let mut keys = Vec::new();
            for draw_list in draw_lists {
                keys.extend(self.host.collect_active_sprite_keys(draw_list));
            }
            keys.sort_unstable();
            keys.dedup();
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
                .update_sprite_atlas(self.context.queue(), &mut self.atlas);
        } else {
            for key in missing {
                if self.atlas.entry(key).is_none() {
                    self.unresolvable_sprite_keys.insert(key);
                }
            }
            if added > 0 {
                self.renderer
                    .update_sprite_atlas(self.context.queue(), &mut self.atlas);
            }
        }
        Ok(())
    }

    fn update_f3_paperdoll(&mut self) {
        if let Some((preview_state, vfs, (w, h))) = self.host.f3_paperdoll_inputs() {
            let size = (w.max(1), h.max(1));
            let recreate = self.f3_paperdoll_target.as_ref().is_none_or(|t| {
                let extent = t.texture.size();
                extent.width != size.0 || extent.height != size.1
            });
            if recreate {
                let texture = self
                    .context
                    .device()
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some("jx2_f3_paperdoll_offscreen"),
                        size: wgpu::Extent3d {
                            width: size.0,
                            height: size.1,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                            | wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    });
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                self.renderer.set_external_texture(
                    self.context.device(),
                    F3_PAPERDOLL_TEXTURE_ID,
                    &view,
                );
                self.f3_paperdoll_target = Some(F3PaperdollTarget { texture, view });
            }
            let target = self
                .f3_paperdoll_target
                .as_ref()
                .expect("f3 paperdoll target initialized");
            let preview_renderer = self.f3_paperdoll_renderer.get_or_insert_with(|| {
                RolePreviewRenderer::with_shared_registry(
                    self.context.device(),
                    self.context.queue(),
                    wgpu::TextureFormat::Rgba8Unorm,
                    size,
                    vfs,
                    self.host.shared_npc_res(vfs),
                )
            });
            preview_renderer.render_to_view(
                self.context.device(),
                self.context.queue(),
                &target.view,
                size,
                [0.0, 0.0, size.0 as f32, size.1 as f32],
                Some(wgpu::Color::TRANSPARENT),
                vfs,
                preview_state,
            );
        } else if self.f3_paperdoll_target.take().is_some() {
            self.renderer
                .remove_external_texture(F3_PAPERDOLL_TEXTURE_ID);
        }
    }

    fn update_f3_pet_view(&mut self) {
        if let Some((preview_state, vfs, (w, h))) = self.host.f3_pet_view_inputs() {
            let size = (w.max(1), h.max(1));
            let recreate = self.f3_pet_view_target.as_ref().is_none_or(|t| {
                let extent = t.texture.size();
                extent.width != size.0 || extent.height != size.1
            });
            if recreate {
                let texture = self
                    .context
                    .device()
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some("jx2_f3_pet_view_offscreen"),
                        size: wgpu::Extent3d {
                            width: size.0,
                            height: size.1,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                            | wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    });
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                self.renderer.set_external_texture(
                    self.context.device(),
                    F3_PET_VIEW_TEXTURE_ID,
                    &view,
                );
                self.f3_pet_view_target = Some(F3PaperdollTarget { texture, view });
            }
            let target = self
                .f3_pet_view_target
                .as_ref()
                .expect("f3 pet view target initialized");
            let preview_renderer = self.f3_paperdoll_renderer.get_or_insert_with(|| {
                RolePreviewRenderer::with_shared_registry(
                    self.context.device(),
                    self.context.queue(),
                    wgpu::TextureFormat::Rgba8Unorm,
                    size,
                    vfs,
                    self.host.shared_npc_res(vfs),
                )
            });
            preview_renderer.render_to_view(
                self.context.device(),
                self.context.queue(),
                &target.view,
                size,
                [0.0, 0.0, size.0 as f32, size.1 as f32],
                Some(wgpu::Color::TRANSPARENT),
                vfs,
                preview_state,
            );
        } else if self.f3_pet_view_target.take().is_some() {
            self.renderer
                .remove_external_texture(F3_PET_VIEW_TEXTURE_ID);
        }
    }

    fn update_ib_preview(&mut self) {
        if let Some((preview_state, vfs, (w, h))) = self.host.ib_preview_inputs() {
            let size = (w.max(1), h.max(1));
            let recreate = self.ib_preview_target.as_ref().is_none_or(|t| {
                let extent = t.texture.size();
                extent.width != size.0 || extent.height != size.1
            });
            if recreate {
                let texture = self
                    .context
                    .device()
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some("jx2_ib_preview_offscreen"),
                        size: wgpu::Extent3d {
                            width: size.0,
                            height: size.1,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                            | wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    });
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                self.renderer.set_external_texture(
                    self.context.device(),
                    IB_PREVIEW_TEXTURE_ID,
                    &view,
                );
                self.ib_preview_target = Some(F3PaperdollTarget { texture, view });
            }
            let target = self
                .ib_preview_target
                .as_ref()
                .expect("ib preview target initialized");
            let preview_renderer = self.f3_paperdoll_renderer.get_or_insert_with(|| {
                RolePreviewRenderer::with_shared_registry(
                    self.context.device(),
                    self.context.queue(),
                    wgpu::TextureFormat::Rgba8Unorm,
                    size,
                    vfs,
                    self.host.shared_npc_res(vfs),
                )
            });
            preview_renderer.render_to_view(
                self.context.device(),
                self.context.queue(),
                &target.view,
                size,
                [0.0, 0.0, size.0 as f32, size.1 as f32],
                Some(wgpu::Color::TRANSPARENT),
                vfs,
                preview_state,
            );
        } else if self.ib_preview_target.take().is_some() {
            self.renderer.remove_external_texture(IB_PREVIEW_TEXTURE_ID);
        }
    }

    fn update_dynamic_3d_views(&mut self) {
        if let Some((entries, vfs)) = self.host.active_model_and_effect_views() {
            let mut live = HashSet::with_capacity(entries.len());
            for entry in entries {
                live.insert(entry.texture_id);
                let size = (entry.size.0.max(1), entry.size.1.max(1));
                let recreate = self
                    .dynamic_view_targets
                    .get(&entry.texture_id)
                    .is_none_or(|t| {
                        let extent = t.texture.size();
                        extent.width != size.0 || extent.height != size.1
                    });
                if recreate {
                    let texture = self
                        .context
                        .device()
                        .create_texture(&wgpu::TextureDescriptor {
                            label: Some("jx2_dynamic_3d_view_offscreen"),
                            size: wgpu::Extent3d {
                                width: size.0,
                                height: size.1,
                                depth_or_array_layers: 1,
                            },
                            mip_level_count: 1,
                            sample_count: 1,
                            dimension: wgpu::TextureDimension::D2,
                            format: wgpu::TextureFormat::Rgba8Unorm,
                            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                                | wgpu::TextureUsages::TEXTURE_BINDING,
                            view_formats: &[],
                        });
                    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                    self.renderer.set_external_texture(
                        self.context.device(),
                        entry.texture_id,
                        &view,
                    );
                    self.dynamic_view_targets
                        .insert(entry.texture_id, F3PaperdollTarget { texture, view });
                }
                let Some(target) = self.dynamic_view_targets.get(&entry.texture_id) else {
                    continue;
                };
                let preview_renderer = self.f3_paperdoll_renderer.get_or_insert_with(|| {
                    RolePreviewRenderer::with_shared_registry(
                        self.context.device(),
                        self.context.queue(),
                        wgpu::TextureFormat::Rgba8Unorm,
                        size,
                        vfs,
                        self.host.shared_npc_res(vfs),
                    )
                });
                preview_renderer.render_to_view(
                    self.context.device(),
                    self.context.queue(),
                    &target.view,
                    size,
                    [0.0, 0.0, size.0 as f32, size.1 as f32],
                    Some(wgpu::Color::TRANSPARENT),
                    vfs,
                    &entry.state,
                );
            }
            let stale: Vec<ExternalTextureId> = self
                .dynamic_view_targets
                .keys()
                .filter(|k| !live.contains(k))
                .copied()
                .collect();
            for tex_id in stale {
                self.dynamic_view_targets.remove(&tex_id);
                self.renderer.remove_external_texture(tex_id);
            }
        } else {
            for tex_id in self.dynamic_view_targets.drain().map(|(k, _)| k) {
                self.renderer.remove_external_texture(tex_id);
            }
        }
    }

    /// Syncs winit IME activation, purpose, and cursor area with the focused UI edit.
    /// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §7.
    fn sync_ime(&mut self) {
        let next = self.host.ime_state();
        if next == self.last_ime_state {
            return;
        }
        let win = self.window.borrow();
        match next {
            Some((rect, is_password)) => {
                win.set_ime_allowed(!is_password);
                win.set_ime_purpose(if is_password {
                    ImePurpose::Password
                } else {
                    ImePurpose::Normal
                });
                win.set_ime_cursor_area(
                    LogicalPosition::new(rect.x as f64, (rect.y + rect.height) as f64),
                    LogicalSize::new(rect.width.max(1) as f64, rect.height.max(1) as f64),
                );
            }
            None => {
                win.set_ime_allowed(false);
            }
        }
        self.last_ime_state = next;
    }
}

fn resolve_legacy_sprite_dir(
    install_root: &InstallRoot,
    font_dir: Option<&Path>,
) -> Option<PathBuf> {
    install_root
        .legacy_pak_dir()
        .or_else(|| font_dir.map(Path::to_path_buf))
}

fn load_world_bootstrap(install_root: &InstallRoot) -> Option<WorldBootstrap> {
    let (root_dir, package_ini_name) = install_root.package_ini()?;
    // See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §2.1.
    let vfs = Vfs::init(VfsConfig {
        root_dir,
        package_ini_name,
        find_mode: FindFileMode::DiskFirst,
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
        match Self::init_window(
            event_loop,
            self.preview.as_ref(),
            &self.display,
            &self.install_root,
            self.log_flusher.clone(),
        ) {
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

        if let WindowEvent::ModifiersChanged(ref modifiers) = event {
            active.modifiers = modifiers.state();
        }

        match event {
            WindowEvent::CloseRequested => {
                active.host.disconnect_active_sessions();
                event_loop.exit();
            }
            WindowEvent::KeyboardInput {
                event: ref key_ev, ..
            } if key_ev.state == ElementState::Pressed
                && !key_ev.repeat
                && active.modifiers.alt_key()
                && key_ev.physical_key == PhysicalKey::Code(KeyCode::Enter) =>
            {
                active.window.borrow_mut().toggle_fullscreen();
                active.window.borrow().request_redraw();
            }
            WindowEvent::Resized(new_size) => {
                let size_changed = active.surface_size != (new_size.width, new_size.height);
                active.surface_size = (new_size.width, new_size.height);
                if size_changed {
                    tracing::info!(
                        width = new_size.width,
                        height = new_size.height,
                        "window resized"
                    );
                }
                if new_size.width == 0 || new_size.height == 0 {
                    active.frame_telemetry.reset_frame_interval_clock();
                    return;
                }
                active.context.resize(new_size.width, new_size.height);
                active.renderer.set_resolution(
                    active.context.queue(),
                    new_size.width,
                    new_size.height,
                );
                if let Some(world_renderer) = active.world_renderer.as_mut() {
                    world_renderer.resize(active.context.device(), new_size.width, new_size.height);
                }
                if let Some(role_preview_renderer) = active.role_preview_renderer.as_mut() {
                    role_preview_renderer.resize(
                        active.context.device(),
                        new_size.width,
                        new_size.height,
                    );
                }
                let now_ms = elapsed_ms(active.started_at);
                let metrics = FontMetrics::new(&active.fonts);
                let _ = active.host.handle_window_event(&event, now_ms, &metrics);
                active.window.borrow().request_redraw();
                active.window.borrow_mut().flush_pending_resize();
            }
            WindowEvent::RedrawRequested => {
                if active.surface_size.0 == 0 || active.surface_size.1 == 0 {
                    return;
                }
                let frame_start = Instant::now();
                let now_ms = elapsed_ms(active.started_at);
                let metrics = FontMetrics::new(&active.fonts);
                let t_tick = Instant::now();
                active.host.tick_with(now_ms, &metrics);
                active.sync_ime();
                let metrics = FontMetrics::new(&active.fonts);
                if let Some(outcome) = active.host.take_last_automation_outcome() {
                    tracing::debug!(
                        used_potion = ?outcome.used_potion_item_id,
                        selected_target = ?outcome.selected_target_dw_id,
                        "automation QoL tick outcome"
                    );
                }
                let tick = t_tick.elapsed();
                let is_world =
                    active.world_renderer.is_some() && active.host.world_render_inputs().is_some();
                let is_role_preview = !is_world && active.host.role_preview_inputs().is_some();
                let (frame_lists, draw_list_dur, atlas_sync) = if is_role_preview {
                    let t_draw = Instant::now();
                    let (bg, fg) = active.host.draw_login_layers(now_ms, &metrics);
                    let draw_list_dur = t_draw.elapsed();
                    let t_atlas = Instant::now();
                    if let Err(err) = active.sync_sprite_atlas(&[&bg, &fg]) {
                        self.fatal_error = Some(err.into());
                        event_loop.exit();
                        return;
                    }
                    (
                        FrameDrawLists::LoginPreview { bg, fg },
                        draw_list_dur,
                        t_atlas.elapsed(),
                    )
                } else {
                    let t_draw = Instant::now();
                    let draw_list = active.host.draw_list(now_ms, &metrics);
                    let draw_list_dur = t_draw.elapsed();
                    let t_atlas = Instant::now();
                    if let Err(err) = active.sync_sprite_atlas(&[&draw_list]) {
                        self.fatal_error = Some(err.into());
                        event_loop.exit();
                        return;
                    }
                    (
                        FrameDrawLists::Single(draw_list),
                        draw_list_dur,
                        t_atlas.elapsed(),
                    )
                };

                let Some(surface) = active.context.surface.as_ref() else {
                    return;
                };
                let t_acquire = Instant::now();
                let acquired = surface.get_current_texture();
                let surface_acquire = t_acquire.elapsed();
                match acquired {
                    wgpu::CurrentSurfaceTexture::Success(frame)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                        let view = frame
                            .texture
                            .create_view(&wgpu::TextureViewDescriptor::default());
                        // Includes offscreen RolePreviewRenderer::render_to_view recording and internal submit when F3 is open.
                        let t_paperdoll = Instant::now();
                        active.update_f3_paperdoll();
                        active.update_f3_pet_view();
                        active.update_ib_preview();
                        active.update_dynamic_3d_views();
                        let paperdoll = t_paperdoll.elapsed();
                        let (frame_kind, world_record, ui_record, preview_render, submit) =
                            match frame_lists {
                                FrameDrawLists::LoginPreview { bg, fg } => {
                                    if let Some(world_renderer) = active.world_renderer.as_mut() {
                                        world_renderer.clear_map_cache();
                                    }
                                    // LoginPreview renderer.draw calls include command recording and internal queue.submit.
                                    let t_bg = Instant::now();
                                    let _ = active.renderer.draw(
                                        active.context.device(),
                                        active.context.queue(),
                                        &view,
                                        &bg,
                                        &active.atlas,
                                        Some(CLEAR_COLOR),
                                    );
                                    let mut ui_record = t_bg.elapsed();
                                    // RolePreviewRenderer::render_to_view includes command recording and internal queue.submit.
                                    let t_preview = Instant::now();
                                    if let Some((preview_state, vfs, viewport_rect)) =
                                        active.host.role_preview_inputs()
                                    {
                                        let preview_renderer =
                                            active.role_preview_renderer.get_or_insert_with(|| {
                                                RolePreviewRenderer::with_shared_registry(
                                                    active.context.device(),
                                                    active.context.queue(),
                                                    active.context.texture_format,
                                                    active.surface_size,
                                                    vfs,
                                                    active.host.shared_npc_res(vfs),
                                                )
                                            });
                                        preview_renderer.render_to_view(
                                            active.context.device(),
                                            active.context.queue(),
                                            &view,
                                            active.surface_size,
                                            viewport_rect,
                                            None,
                                            vfs,
                                            preview_state,
                                        );
                                    }
                                    let preview_render = t_preview.elapsed();
                                    let t_fg = Instant::now();
                                    let _ = active.renderer.draw(
                                        active.context.device(),
                                        active.context.queue(),
                                        &view,
                                        &fg,
                                        &active.atlas,
                                        None,
                                    );
                                    ui_record += t_fg.elapsed();
                                    (
                                        FrameKind::LoginPreview,
                                        Duration::ZERO,
                                        ui_record,
                                        preview_render,
                                        Duration::ZERO,
                                    )
                                }
                                FrameDrawLists::Single(draw_list) => {
                                    let mut encoder = active
                                        .context
                                        .device()
                                        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                                            label: Some("jx2_frame_encoder"),
                                        });
                                    let (world_record, ui_record) =
                                        if let (Some(world_renderer), Some(inputs)) = (
                                            active.world_renderer.as_mut(),
                                            active.host.world_render_inputs(),
                                        ) {
                                            let t_world = Instant::now();
                                            world_renderer.set_light_switch(
                                                active.host.options_runtime_toggles().light_switch,
                                            );
                                            world_renderer.record_world(
                                                &active.context,
                                                &mut encoder,
                                                &view,
                                                CLEAR_COLOR,
                                                &inputs,
                                                now_ms,
                                            );
                                            let world_record = t_world.elapsed();
                                            let t_ui = Instant::now();
                                            let _ = active.renderer.record_draw(
                                                active.context.device(),
                                                active.context.queue(),
                                                &mut encoder,
                                                &view,
                                                &draw_list,
                                                &active.atlas,
                                                None,
                                            );
                                            (world_record, t_ui.elapsed())
                                        } else {
                                            if let Some(world_renderer) =
                                                active.world_renderer.as_mut()
                                            {
                                                world_renderer.clear_map_cache();
                                            }
                                            let t_ui = Instant::now();
                                            let _ = active.renderer.record_draw(
                                                active.context.device(),
                                                active.context.queue(),
                                                &mut encoder,
                                                &view,
                                                &draw_list,
                                                &active.atlas,
                                                Some(CLEAR_COLOR),
                                            );
                                            (Duration::ZERO, t_ui.elapsed())
                                        };
                                    let t_submit = Instant::now();
                                    active.context.queue().submit(Some(encoder.finish()));
                                    let submit = t_submit.elapsed();
                                    (
                                        FrameKind::Normal,
                                        world_record,
                                        ui_record,
                                        Duration::ZERO,
                                        submit,
                                    )
                                }
                            };
                        let t_present = Instant::now();
                        if active.host.take_screenshot_request() {
                            let size = frame.texture.size();
                            let dir = screenshot_dir(&active.install_root_dir, &active.cap_path);
                            let unix_secs = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_secs();
                            match active
                                .context
                                .capture_texture_rgba(&frame.texture, size.width, size.height)
                                .and_then(|rgba| {
                                    write_screenshot_png(
                                        &dir,
                                        unix_secs,
                                        size.width,
                                        size.height,
                                        &rgba,
                                    )
                                    .map_err(|e| jx2_render::RenderError::Screenshot(e.to_string()))
                                }) {
                                Ok(path) => {
                                    tracing::info!(path = %path.display(), "saved screenshot")
                                }
                                Err(err) => tracing::warn!(%err, "screenshot capture failed"),
                            }
                        }
                        active.context.queue().present(frame);
                        let present = t_present.elapsed();
                        let now = Instant::now();
                        active.frame_telemetry.record_presented(
                            now,
                            frame_kind,
                            FrameStageDurations {
                                tick,
                                draw_list: draw_list_dur,
                                atlas_sync,
                                surface_acquire,
                                paperdoll,
                                world_record,
                                ui_record,
                                preview_render,
                                submit,
                                present,
                                total: now.saturating_duration_since(frame_start),
                            },
                        );
                        active.flush_frame_telemetry(now);
                    }
                    wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                        if let Some(cfg) = &active.context.surface_config {
                            surface.configure(active.context.device(), cfg);
                        }
                        let now = Instant::now();
                        active.frame_telemetry.record_skipped_acquisition(now);
                        active.flush_frame_telemetry(now);
                    }
                    wgpu::CurrentSurfaceTexture::Timeout
                    | wgpu::CurrentSurfaceTexture::Occluded => {
                        let now = Instant::now();
                        active.frame_telemetry.record_skipped_acquisition(now);
                        active.flush_frame_telemetry(now);
                    }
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
                if let Some(fullscreen) = active.host.take_pending_fullscreen() {
                    active.window.borrow_mut().set_fullscreen(if fullscreen {
                        WindowMode::Borderless
                    } else {
                        WindowMode::Windowed
                    });
                }
                if let Some(grab) = active.host.take_pending_cursor_grab() {
                    let mode = if grab {
                        winit::window::CursorGrabMode::Confined
                    } else {
                        winit::window::CursorGrabMode::None
                    };
                    let raw = active.window.borrow();
                    let _ = raw.raw_window().set_cursor_grab(mode).or_else(|_| {
                        if grab {
                            raw.raw_window()
                                .set_cursor_grab(winit::window::CursorGrabMode::Locked)
                        } else {
                            Ok(())
                        }
                    });
                }
                active.sync_ime();
                if active.host.exit_requested() {
                    event_loop.exit();
                    return;
                }
                active.frame_pacer.note_input_event(
                    matches!(event, WindowEvent::CursorMoved { .. }),
                    result.redraw || result.consumed,
                );
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(active) = self.state.as_mut() {
            let (should_redraw, deadline) = active.frame_pacer.poll_redraw(Instant::now());
            event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
            if should_redraw && active.surface_size.0 > 0 && active.surface_size.1 > 0 {
                active.window.borrow().request_redraw();
            }
            active.window.borrow_mut().flush_pending_resize();
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + Duration::from_millis(16),
            ));
        }
    }
}

fn log_startup(active: &ActiveLog, install_root: &InstallRoot) {
    let c = AppConfig::from_file_or_default(install_root.config_ini_path());
    let (profile, argv) = (
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        std::env::args_os().skip(1).collect::<Vec<_>>(),
    );
    append_log_line(
        &active.path,
        &format!(
            "=== jx2-client {} ({profile}) argv={argv:?} install_root={} display=[mode={:?} size={}x{} paint_fps={}] filter={} (from {}) log={} ===",
            env!("CARGO_PKG_VERSION"),
            install_root.root_dir().display(),
            c.mode,
            c.width,
            c.height,
            c.paint_fps,
            active.filter.directives,
            active.filter.source,
            active.path.display()
        ),
    );
    for w in active.warnings.iter().chain(active.filter.invalid.iter()) {
        tracing::warn!("diagnostics setup: {w}");
    }
}

fn run(
    preview: Option<ArchivePreview>,
    display: DisplayCli,
    install_root: InstallRoot,
    log_flusher: Option<BufferedLogWriter>,
) -> Result<(), Box<dyn Error>> {
    let event_loop = EventLoop::new()?;
    let mut app = ScreenApp::new(preview, display, install_root, log_flusher);
    event_loop.run_app(&mut app)?;
    if let Some(err) = app.fatal_error {
        return Err(err);
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    // Parse CLI flags before creating logs/ or opening a display event loop.
    let cli = CliOptions::parse_from(std::env::args_os().skip(1))?;
    let install_root = InstallRoot::from_process_env();
    let active_log = init_diagnostics(&cli.log, &install_root.logs_dir());
    log_startup(&active_log, &install_root);
    if let Err(err) = run(cli.preview, cli.display, install_root, active_log.flusher()) {
        tracing::error!("Fatal error: {err}");
        append_log_line(&active_log.path, &format!("FATAL: {err}"));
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
    fn install_root_package_ini_accepts_data_dir_parent_and_prefers_eopivip() {
        let temp_root = TempDirGuard::new("prefer_eopivip");
        let data_dir = temp_root.path.join("data");
        fs::create_dir_all(&data_dir).expect("create data dir");
        fs::write(temp_root.path.join("package.ini"), "[Package]\n").expect("write package.ini");
        fs::write(temp_root.path.join("EopiVip.ini"), "[Package]\n").expect("write EopiVip.ini");

        let install_root = InstallRoot::resolve(None, Some(data_dir), None, temp_root.path.clone());
        assert_eq!(
            install_root.package_ini(),
            Some((temp_root.path.clone(), "EopiVip.ini".to_string()))
        );
    }

    #[test]
    fn install_root_package_ini_falls_back_to_package_ini_when_eopivip_absent() {
        let temp_root = TempDirGuard::new("fallback_package_ini");
        fs::write(temp_root.path.join("package.ini"), "[Package]\n").expect("write package.ini");

        let install_root = InstallRoot::resolve(
            Some(temp_root.path.clone()),
            None,
            None,
            temp_root.path.clone(),
        );
        assert_eq!(
            install_root.package_ini(),
            Some((temp_root.path.clone(), "package.ini".to_string()))
        );

        let empty_dir = TempDirGuard::new("empty_dir");
        let empty_install = InstallRoot::resolve(
            Some(empty_dir.path.clone()),
            None,
            None,
            empty_dir.path.clone(),
        );
        assert_eq!(empty_install.package_ini(), None);
    }

    #[test]
    fn load_world_bootstrap_from_real_client_mounts_shiina_and_settings_when_present() {
        let client_dir = std::env::var_os("JX2_CLIENT_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"));
        if !client_dir.is_dir() {
            return;
        }

        let install_root = InstallRoot::resolve(Some(client_dir), None, None, PathBuf::from("."));
        let bootstrap = load_world_bootstrap(&install_root)
            .expect("initialize world bootstrap from real client");

        let names: Vec<String> = bootstrap
            .vfs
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
        assert!(bootstrap.tables.is_some());
    }

    fn write_minimal_pak(path: &Path, virtual_path: &str, payload: &[u8]) {
        let (hash, u_size) = (hash_virtual_path(virtual_path), payload.len() as u32);
        let data_offset = jx2_vfs::PAK_HEADER_SIZE as u32;
        let index_offset = data_offset + u_size;
        let mut buf = Vec::new();
        for w in [jx2_vfs::MAGIC_PACK, 1, index_offset, data_offset, 0] {
            buf.extend_from_slice(&w.to_le_bytes());
        }
        buf.extend_from_slice(&[0u8; 12]);
        buf.extend_from_slice(payload);
        for w in [hash, data_offset, u_size, u_size] {
            buf.extend_from_slice(&w.to_le_bytes());
        }
        fs::write(path, buf).expect("write minimal pak");
    }

    #[test]
    fn load_world_bootstrap_mounts_vfs_in_disk_first_mode() {
        let temp = TempDirGuard::new("disk_first_bootstrap");
        fs::create_dir_all(temp.path.join("data")).expect("create data dir");
        fs::create_dir_all(temp.path.join("settings")).expect("create settings dir");
        fs::write(
            temp.path.join("EopiVip.ini"),
            "[Package]\nPath=\\data\n0=ui.pak\n",
        )
        .expect("write EopiVip.ini");
        write_minimal_pak(
            &temp.path.join("data/ui.pak"),
            r"\settings\disk_override.txt",
            b"PAK",
        );
        fs::write(temp.path.join("settings/disk_override.txt"), b"DISK").expect("write disk file");

        let install_root =
            InstallRoot::resolve(Some(temp.path.clone()), None, None, temp.path.clone());
        let bootstrap = load_world_bootstrap(&install_root).expect("bootstrap");
        assert_eq!(bootstrap.vfs.find_mode(), FindFileMode::DiskFirst);
        assert_eq!(
            bootstrap
                .vfs
                .read_file("settings/disk_override.txt")
                .unwrap(),
            b"DISK"
        );
    }

    #[test]
    fn cli_parses_log_flags() {
        let args = ["--log-level", "debug", "--log-file", "x.log"]
            .into_iter()
            .map(std::ffi::OsString::from);
        let parsed = CliOptions::parse_from(args).expect("parse --log-level --log-file");
        assert_eq!(parsed.log.level.as_deref(), Some("debug"));
        assert_eq!(parsed.log.file, Some(PathBuf::from("x.log")));

        let lone = ["--log-file"].into_iter().map(std::ffi::OsString::from);
        assert!(CliOptions::parse_from(lone).is_err());
    }

    #[test]
    fn resolve_legacy_sprite_dir_prefers_data_ui_pak_over_root_font_pak() {
        let temp_root = TempDirGuard::new("prefer_data_ui_pak");
        let data_dir = temp_root.path.join("data");
        fs::create_dir_all(&data_dir).expect("create data dir");
        fs::write(temp_root.path.join("font.pak"), b"font").expect("write root font.pak");
        fs::write(data_dir.join("ui.pak"), b"ui").expect("write data/ui.pak");

        let install_root = InstallRoot::resolve(
            Some(temp_root.path.clone()),
            None,
            None,
            temp_root.path.clone(),
        );
        let font_dir = install_root.font_dir();
        assert_eq!(font_dir.as_deref(), Some(temp_root.path.as_path()));
        assert_eq!(
            resolve_legacy_sprite_dir(&install_root, font_dir.as_deref()),
            Some(temp_root.path.join("data"))
        );
    }

    #[test]
    fn cli_parses_windowed_and_resolution() {
        let args = ["--windowed", "--resolution", "1024x768"]
            .into_iter()
            .map(std::ffi::OsString::from);
        let parsed = CliOptions::parse_from(args).expect("parse --windowed --resolution");
        assert!(parsed.display.windowed);
        assert_eq!(parsed.display.resolution, Some((1024, 768)));
        assert!(parsed.preview.is_none());
    }

    #[test]
    fn cli_rejects_bad_resolution() {
        let args = ["--resolution", "0x0"]
            .into_iter()
            .map(std::ffi::OsString::from);
        assert!(CliOptions::parse_from(args).is_err());
    }

    #[test]
    fn cli_still_parses_preview_ui() {
        let args = ["--preview-ui", "\\ui\\x.ini", "a.pak"]
            .into_iter()
            .map(std::ffi::OsString::from);
        let parsed = CliOptions::parse_from(args).expect("parse --preview-ui");
        let preview = parsed.preview.expect("preview present");
        assert_eq!(preview.archives.len(), 1);
    }
}
