//! Cross-platform WGPU Graphics Context and Render Configuration.
//!
//! Replaces Kingsoft's DirectX 9 `represent3.dll` with modern WebGPU (`wgpu`):
//! - Native DirectX 12 on Windows, Vulkan on Linux, Metal on macOS.
//! - Non-sRGB `Bgra8Unorm` / `Rgba8Unorm` pixel format preserving original DX9 color space.
//! - Windowed mode via `winit` and Headless mode for automated tests (`cargo test`).
//! - Robust `0x0` resize guards (window minimize protection) and Surface lost recovery.

use crate::error::RenderError;
use std::sync::Arc;

/// Rendering settings parsed from `config.ini` (`[Client]` section).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderConfig {
    /// Pre-render ground tiles into composite buffers (`PrerenderGround=1`).
    pub prerender_ground: bool,
    /// Maximum number of quads batched in a single draw call (`max_batched_quad_count=4096`).
    pub max_batched_quad_count: usize,
    /// Dynamic ambient lighting system enabled (`DynamicLight=1`).
    pub dynamic_light: bool,
    /// Synchronize swapchain presentation with display refresh (`VSync=1`, default `true`).
    /// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §4.4.
    pub vsync: bool,
}

impl Default for RenderConfig {
    fn default() -> Self {
        Self {
            prerender_ground: true,
            max_batched_quad_count: 4096,
            dynamic_light: true,
            vsync: true,
        }
    }
}

impl RenderConfig {
    /// Parses render configuration from `config.ini` raw byte slice.
    pub fn from_ini_bytes(bytes: &[u8]) -> Self {
        let mut prerender_ground = true;
        let mut max_batched_quad_count = 4096;
        let mut dynamic_light = true;
        let mut vsync = true;
        let mut in_client_section = false;

        for raw_line in bytes.split(|&b| b == b'\n') {
            let line = trim_bytes(raw_line);
            if line.is_empty() || line.starts_with(b";") || line.starts_with(b"//") {
                continue;
            }

            if line.starts_with(b"[") {
                if let Some(close_idx) = line.iter().position(|&b| b == b']') {
                    let sec = trim_bytes(&line[1..close_idx]);
                    in_client_section = sec.eq_ignore_ascii_case(b"Client");
                }
                continue;
            }

            if !in_client_section {
                continue;
            }

            let eq_pos = match line.iter().position(|&b| b == b'=') {
                Some(p) => p,
                None => continue,
            };

            let key = trim_bytes(&line[..eq_pos]);
            let val = trim_bytes(&line[eq_pos + 1..]);

            if key.eq_ignore_ascii_case(b"PrerenderGround") {
                if let Ok(s) = std::str::from_utf8(val) {
                    prerender_ground = s.trim() != "0";
                }
            } else if key.eq_ignore_ascii_case(b"max_batched_quad_count") {
                if let Ok(s) = std::str::from_utf8(val) {
                    if let Ok(n) = s.trim().parse::<usize>() {
                        max_batched_quad_count = n;
                    }
                }
            } else if key.eq_ignore_ascii_case(b"DynamicLight") {
                if let Ok(s) = std::str::from_utf8(val) {
                    dynamic_light = s.trim() != "0";
                }
            } else if key.eq_ignore_ascii_case(b"VSync") {
                if let Ok(s) = std::str::from_utf8(val) {
                    vsync = !matches!(
                        s.trim().to_ascii_lowercase().as_str(),
                        "0" | "false" | "no" | "off"
                    );
                }
            }
        }

        Self {
            prerender_ground,
            max_batched_quad_count,
            dynamic_light,
            vsync,
        }
    }
}

/// Central hardware graphics context managing the GPU instance, adapter, device, and presentation surface.
pub struct GraphicsContext {
    /// Hardware instance.
    pub instance: wgpu::Instance,
    /// Physical graphics adapter.
    pub adapter: wgpu::Adapter,
    /// Logical graphics device.
    pub device: wgpu::Device,
    /// GPU command queue.
    pub queue: wgpu::Queue,
    /// Presentation surface for windowed mode (None in headless mode).
    pub surface: Option<wgpu::Surface<'static>>,
    /// Active surface configuration.
    pub surface_config: Option<wgpu::SurfaceConfiguration>,
    /// Current viewport size in pixels `(width, height)`.
    pub viewport_size: (u32, u32),
    /// Framebuffer texture format (prefers `Bgra8Unorm` / `Rgba8Unorm`).
    pub texture_format: wgpu::TextureFormat,
    /// Active render settings.
    pub config: RenderConfig,
    /// Offscreen render target texture for headless mode.
    pub offscreen_target: Option<wgpu::Texture>,
    /// Offscreen texture view for headless mode.
    pub offscreen_view: Option<wgpu::TextureView>,
}

impl GraphicsContext {
    /// Initializes a windowed graphics context bound to a `winit::window::Window`.
    pub fn new_windowed(
        window: Arc<winit::window::Window>,
        config: RenderConfig,
    ) -> Result<Self, RenderError> {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let instance = wgpu::Instance::default();

        let surface = instance
            .create_surface(window)
            .map_err(|e| RenderError::SurfaceCreationFailed(e.to_string()))?;

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|e| RenderError::DeviceRequestFailed(e.to_string()))?;

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("jx2_windowed_render_device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            ..Default::default()
        }))
        .map_err(|e| RenderError::DeviceRequestFailed(e.to_string()))?;

        let surface_caps = surface.get_capabilities(&adapter);

        // Prefer non-sRGB Unorm format to preserve DX9 original linear gamma color reproduction
        let texture_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| {
                *f == wgpu::TextureFormat::Bgra8Unorm || *f == wgpu::TextureFormat::Rgba8Unorm
            })
            .unwrap_or_else(|| {
                surface_caps
                    .formats
                    .iter()
                    .copied()
                    .find(|f| !f.is_srgb())
                    .unwrap_or(surface_caps.formats[0])
            });

        let present_mode = select_present_mode(&surface_caps.present_modes, config.vsync);

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | if surface_caps.usages.contains(wgpu::TextureUsages::COPY_SRC) {
                    wgpu::TextureUsages::COPY_SRC
                } else {
                    wgpu::TextureUsages::empty()
                },
            format: texture_format,
            width,
            height,
            present_mode,
            desired_maximum_frame_latency: 2,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            color_space: Default::default(),
        };
        surface.configure(&device, &surface_config);

        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            surface: Some(surface),
            surface_config: Some(surface_config),
            viewport_size: (width, height),
            texture_format,
            config,
            offscreen_target: None,
            offscreen_view: None,
        })
    }

    /// Initializes a headless offscreen graphics context for automated testing and CI.
    pub fn new_headless(
        width: u32,
        height: u32,
        config: RenderConfig,
    ) -> Result<Self, RenderError> {
        let width = width.max(1);
        let height = height.max(1);

        // Exclude GL by default in headless mode to prevent AMD atio6axx.dll teardown crashes (see docs/evidence/wgpu-headless-teardown-amd-gl.md).
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: headless_backends(wgpu::Backends::from_env()),
            flags: wgpu::InstanceFlags::from_env_or_default(),
            backend_options: wgpu::BackendOptions::from_env_or_default(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            ..Default::default()
        }))
        .or_else(|_| {
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: None,
                force_fallback_adapter: true,
                ..Default::default()
            }))
        })
        .map_err(|e| RenderError::DeviceRequestFailed(e.to_string()))?;

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("jx2_headless_render_device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            ..Default::default()
        }))
        .map_err(|e| RenderError::DeviceRequestFailed(e.to_string()))?;

        let texture_format = wgpu::TextureFormat::Rgba8Unorm;

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("headless_render_target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: texture_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            surface: None,
            surface_config: None,
            viewport_size: (width, height),
            texture_format,
            config,
            offscreen_target: Some(texture),
            offscreen_view: Some(view),
        })
    }

    /// Handles window resizing events safely.
    ///
    /// Silently ignores `0x0` dimensions (which occurs when a window is minimized on Windows)
    /// to prevent WGPU surface validation panics.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            tracing::warn!("Ignoring 0x0 resize event (window minimized)");
            return;
        }

        self.viewport_size = (width, height);

        if let (Some(surface), Some(config)) = (&self.surface, &mut self.surface_config) {
            config.width = width;
            config.height = height;
            surface.configure(&self.device, config);
        }

        if self.surface.is_none() {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("headless_resized_target"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.texture_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            self.offscreen_view =
                Some(texture.create_view(&wgpu::TextureViewDescriptor::default()));
            self.offscreen_target = Some(texture);
        }
    }

    /// Clears the current frame with the specified background clear color.
    pub fn clear_frame(&self, clear_color: wgpu::Color) -> Result<(), RenderError> {
        if let Some(surface) = &self.surface {
            let output = match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(frame)
                | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
                wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                    if let Some(cfg) = &self.surface_config {
                        surface.configure(&self.device, cfg);
                    }
                    match surface.get_current_texture() {
                        wgpu::CurrentSurfaceTexture::Success(frame)
                        | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
                        other => {
                            return Err(RenderError::Surface(format!(
                                "Surface acquire failed after reconfigure: {:?}",
                                other
                            )))
                        }
                    }
                }
                wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                    return Ok(())
                }
                other => {
                    return Err(RenderError::Surface(format!(
                        "Failed to acquire surface texture: {:?}",
                        other
                    )))
                }
            };

            let view = output
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());

            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("clear_frame_encoder"),
                });

            {
                let _rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("clear_render_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(clear_color),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            }

            self.queue.submit(std::iter::once(encoder.finish()));
            self.queue.present(output);
            Ok(())
        } else if let Some(view) = &self.offscreen_view {
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("headless_clear_encoder"),
                });

            {
                let _rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("headless_clear_render_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(clear_color),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            }

            self.queue.submit(std::iter::once(encoder.finish()));
            Ok(())
        } else {
            Ok(())
        }
    }

    /// Returns a reference to the underlying WGPU device.
    #[inline]
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// Returns a reference to the underlying WGPU command queue.
    #[inline]
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Copies a `COPY_SRC` 8-bit RGBA/BGRA texture to tightly packed RGBA bytes.
    /// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §5.
    pub fn capture_texture_rgba(
        &self,
        texture: &wgpu::Texture,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError> {
        if width == 0 || height == 0 {
            return Err(RenderError::Screenshot("cannot capture 0x0 texture".into()));
        }
        if !texture.usage().contains(wgpu::TextureUsages::COPY_SRC) {
            return Err(RenderError::Screenshot(
                "texture lacks COPY_SRC usage".into(),
            ));
        }
        let unpadded_bpr = width * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bpr = unpadded_bpr.div_ceil(align) * align;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("jx2_screenshot_readback"),
            size: u64::from(padded_bpr) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("jx2_screenshot_copy"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bpr),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(std::iter::once(encoder.finish()));

        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| RenderError::Screenshot(format!("device poll failed: {e}")))?;
        rx.recv()
            .map_err(|e| RenderError::Screenshot(format!("map channel closed: {e}")))?
            .map_err(|e| RenderError::Screenshot(format!("buffer map failed: {e}")))?;

        let mapped = slice
            .get_mapped_range()
            .map_err(|e| RenderError::Screenshot(format!("mapped range failed: {e}")))?;
        let mut out = vec![0u8; (unpadded_bpr * height) as usize];
        for y in 0..height as usize {
            let src = y * padded_bpr as usize;
            let dst = y * unpadded_bpr as usize;
            out[dst..dst + unpadded_bpr as usize]
                .copy_from_slice(&mapped[src..src + unpadded_bpr as usize]);
        }
        drop(mapped);
        buffer.unmap();
        if matches!(
            texture.format(),
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        ) {
            for px in out.as_chunks_mut::<4>().0 {
                px.swap(0, 2);
            }
        }
        Ok(out)
    }
}

/// Selects Mailbox/AutoVsync when VSync is enabled, or Immediate/AutoNoVsync when disabled.
/// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §4.4.
#[inline]
fn select_present_mode(present_modes: &[wgpu::PresentMode], vsync: bool) -> wgpu::PresentMode {
    if vsync {
        if present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::AutoVsync
        }
    } else if present_modes.contains(&wgpu::PresentMode::Immediate) {
        wgpu::PresentMode::Immediate
    } else {
        wgpu::PresentMode::AutoNoVsync
    }
}

/// Selects headless wgpu backends, excluding GL unless `WGPU_BACKEND` overrides it.
#[inline]
fn headless_backends(env_backends: Option<wgpu::Backends>) -> wgpu::Backends {
    env_backends.unwrap_or(wgpu::Backends::PRIMARY)
}

/// Helper function to trim ASCII whitespace from byte slices.
#[inline]
fn trim_bytes(mut bytes: &[u8]) -> &[u8] {
    while let Some((&first, rest)) = bytes.split_first() {
        if first == b' ' || first == b'\t' || first == b'\r' || first == b'\n' {
            bytes = rest;
        } else {
            break;
        }
    }
    while let Some((&last, rest)) = bytes.split_last() {
        if last == b' ' || last == b'\t' || last == b'\r' || last == b'\n' {
            bytes = rest;
        } else {
            break;
        }
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_config_parse_synthetic() {
        let raw = b"[Client]\nPrerenderGround=1\nmax_batched_quad_count=4096\nDynamicLight=1\n";
        let cfg = RenderConfig::from_ini_bytes(raw);
        assert!(cfg.prerender_ground);
        assert_eq!(cfg.max_batched_quad_count, 4096);
        assert!(cfg.dynamic_light);

        let raw_false =
            b"[Client]\nPrerenderGround=0\nmax_batched_quad_count=2048\nDynamicLight=0\n";
        let cfg_false = RenderConfig::from_ini_bytes(raw_false);
        assert!(!cfg_false.prerender_ground);
        assert_eq!(cfg_false.max_batched_quad_count, 2048);
        assert!(!cfg_false.dynamic_light);
    }

    #[test]
    fn test_render_config_from_real_config_ini() {
        let path = r"D:\Games\Volam\Client-2021-Offline-Original\config.ini";
        if !std::path::Path::new(path).exists() {
            eprintln!("Bỏ qua test vì không tìm thấy: {path}");
            return;
        }

        let bytes = std::fs::read(path).expect("Đọc config.ini");
        let cfg = RenderConfig::from_ini_bytes(&bytes);
        assert!(cfg.prerender_ground);
        assert_eq!(cfg.max_batched_quad_count, 4096);
        assert!(cfg.dynamic_light);
    }

    #[test]
    fn test_headless_graphics_context_init_clear_and_resize() {
        let config = RenderConfig::default();
        let mut ctx = GraphicsContext::new_headless(800, 600, config)
            .expect("Khởi tạo headless GraphicsContext thất bại");

        assert_eq!(ctx.viewport_size, (800, 600));
        let info = ctx.adapter.get_info();
        eprintln!(
            "headless adapter: name={:?} backend={:?} device_type={:?} driver={:?} driver_info={:?}",
            info.name, info.backend, info.device_type, info.driver, info.driver_info
        );
        if std::env::var_os("WGPU_BACKEND").is_none() {
            assert_ne!(
                info.backend,
                wgpu::Backend::Gl,
                "Headless default backends must exclude GL"
            );
        }
        assert!(ctx.surface.is_none());
        assert!(ctx.offscreen_target.is_some());
        assert!(ctx.offscreen_view.is_some());

        // Test clear frame into offscreen texture
        ctx.clear_frame(wgpu::Color {
            r: 0.1,
            g: 0.2,
            b: 0.3,
            a: 1.0,
        })
        .expect("Clear frame headless thất bại");

        // Test resize 0x0 (minimize safety)
        ctx.resize(0, 0);
        assert_eq!(ctx.viewport_size, (800, 600), "0x0 resize must be ignored");

        // Test normal resize
        ctx.resize(1024, 768);
        assert_eq!(ctx.viewport_size, (1024, 768));

        // Test clear again after resize
        ctx.clear_frame(wgpu::Color::BLACK)
            .expect("Clear frame after resize thất bại");
    }

    #[test]
    fn capture_texture_rgba_reads_headless_clear_color_and_rejects_zero_size() {
        let ctx = GraphicsContext::new_headless(4, 4, RenderConfig::default())
            .expect("init headless context");
        ctx.clear_frame(wgpu::Color {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        })
        .expect("clear frame");
        let target = ctx.offscreen_target.as_ref().expect("offscreen target");
        let rgba = ctx
            .capture_texture_rgba(target, 4, 4)
            .expect("capture texture rgba");
        assert_eq!(rgba.len(), 64);
        assert_eq!(&rgba[0..4], &[255, 0, 0, 255]);
        assert!(matches!(
            ctx.capture_texture_rgba(target, 0, 4),
            Err(RenderError::Screenshot(_))
        ));
    }

    #[test]
    fn test_headless_backends_default_excludes_gl_and_respects_override() {
        let default_backends = headless_backends(None);
        assert_eq!(default_backends, wgpu::Backends::PRIMARY);
        assert!(!default_backends.contains(wgpu::Backends::GL));

        assert_eq!(
            headless_backends(Some(wgpu::Backends::GL)),
            wgpu::Backends::GL
        );
        assert_eq!(
            headless_backends(Some(wgpu::Backends::VULKAN)),
            wgpu::Backends::VULKAN
        );
    }

    #[test]
    fn test_select_present_mode_prefers_mailbox_and_falls_back_to_auto_vsync() {
        assert_eq!(
            select_present_mode(
                &[
                    wgpu::PresentMode::Fifo,
                    wgpu::PresentMode::Mailbox,
                    wgpu::PresentMode::Immediate,
                ],
                true,
            ),
            wgpu::PresentMode::Mailbox
        );
        assert_eq!(
            select_present_mode(&[wgpu::PresentMode::Mailbox], true),
            wgpu::PresentMode::Mailbox
        );
        assert_eq!(
            select_present_mode(
                &[wgpu::PresentMode::Fifo, wgpu::PresentMode::Immediate],
                true,
            ),
            wgpu::PresentMode::AutoVsync
        );
        assert_eq!(select_present_mode(&[], true), wgpu::PresentMode::AutoVsync);
    }

    #[test]
    fn select_present_mode_honors_vsync() {
        assert_eq!(
            select_present_mode(
                &[
                    wgpu::PresentMode::Fifo,
                    wgpu::PresentMode::Mailbox,
                    wgpu::PresentMode::Immediate,
                ],
                true,
            ),
            wgpu::PresentMode::Mailbox
        );
        assert_eq!(
            select_present_mode(
                &[wgpu::PresentMode::Fifo, wgpu::PresentMode::Immediate],
                true,
            ),
            wgpu::PresentMode::AutoVsync
        );
        assert_eq!(select_present_mode(&[], true), wgpu::PresentMode::AutoVsync);

        assert_eq!(
            select_present_mode(
                &[
                    wgpu::PresentMode::Fifo,
                    wgpu::PresentMode::Mailbox,
                    wgpu::PresentMode::Immediate,
                ],
                false,
            ),
            wgpu::PresentMode::Immediate
        );
        assert_eq!(
            select_present_mode(
                &[wgpu::PresentMode::Fifo, wgpu::PresentMode::Mailbox],
                false,
            ),
            wgpu::PresentMode::AutoNoVsync
        );
        assert_eq!(
            select_present_mode(&[], false),
            wgpu::PresentMode::AutoNoVsync
        );

        assert!(!RenderConfig::from_ini_bytes(b"[Client]\nVSync=0\n").vsync);
        assert!(RenderConfig::from_ini_bytes(b"[Client]\nVSync=1\n").vsync);
        assert!(RenderConfig::from_ini_bytes(b"[Client]\nWidth=1024\n").vsync);
    }
}
