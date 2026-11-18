//! Cross-platform window wrapper built on top of `winit`.
//!
//! Provides window creation, DPI awareness, mode switching, and handle extraction for WGPU.

use std::sync::Arc;
use tracing::info;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Fullscreen, Window, WindowAttributes, WindowId};

use crate::config::{AppConfig, WindowMode, MIN_HEIGHT, MIN_WIDTH};
use crate::error::AppError;

/// Strong handle to an application window, suitable for sharing across graphics and input modules.
#[derive(Clone)]
pub struct AppWindow {
    inner: Arc<Window>,
    config: AppConfig,
}

impl AppWindow {
    /// Builds `WindowAttributes` from an `AppConfig`.
    pub fn build_attributes(config: &AppConfig) -> WindowAttributes {
        let size = LogicalSize::new(config.width as f64, config.height as f64);
        let min_size = LogicalSize::new(MIN_WIDTH as f64, MIN_HEIGHT as f64);

        let mut attrs = WindowAttributes::default()
            .with_title(&config.title)
            .with_inner_size(size)
            .with_min_inner_size(min_size)
            .with_resizable(true);

        match config.mode {
            WindowMode::Windowed => {
                attrs = attrs.with_fullscreen(None);
            }
            WindowMode::Borderless => {
                attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
            }
            WindowMode::ExclusiveFullscreen => {
                // In modern windowing, borderless full screen is preferred to avoid mode-switch crashes,
                // but we also support setting borderless monitor.
                attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
            }
        }

        attrs
    }

    /// Creates a new `AppWindow` inside an active `winit` event loop.
    pub fn create(event_loop: &ActiveEventLoop, config: AppConfig) -> Result<Self, AppError> {
        let attrs = Self::build_attributes(&config);
        let window = event_loop
            .create_window(attrs)
            .map_err(|e| AppError::Window(e.to_string()))?;

        let inner = Arc::new(window);
        let physical = inner.inner_size();
        info!(
            "Window '{}' initialized: {}x{} (Physical), scale_factor: {:.2}",
            config.title,
            physical.width,
            physical.height,
            inner.scale_factor()
        );

        Ok(Self { inner, config })
    }

    /// Gets the unique ID of the window.
    pub fn id(&self) -> WindowId {
        self.inner.id()
    }

    /// Returns a reference to the inner `winit::window::Window`.
    pub fn raw_window(&self) -> &Arc<Window> {
        &self.inner
    }

    /// Returns the current physical size (in pixels) of the client area.
    pub fn physical_size(&self) -> PhysicalSize<u32> {
        self.inner.inner_size()
    }

    /// Returns the current logical size according to the display's scale factor.
    pub fn logical_size(&self) -> LogicalSize<f64> {
        let physical = self.physical_size();
        physical.to_logical(self.scale_factor())
    }

    /// Returns the HiDPI scale factor for this window.
    pub fn scale_factor(&self) -> f64 {
        self.inner.scale_factor()
    }

    /// Sets the window title.
    pub fn set_title(&self, title: &str) {
        self.inner.set_title(title);
    }

    /// Requests a redraw of the window contents.
    pub fn request_redraw(&self) {
        self.inner.request_redraw();
    }

    /// Toggles between Windowed and Fullscreen modes.
    pub fn set_fullscreen(&mut self, mode: WindowMode) {
        match mode {
            WindowMode::Windowed => {
                self.inner.set_fullscreen(None);
            }
            WindowMode::Borderless | WindowMode::ExclusiveFullscreen => {
                self.inner
                    .set_fullscreen(Some(Fullscreen::Borderless(None)));
            }
        }
        self.config.mode = mode;
    }

    /// Access the configuration associated with this window.
    pub fn config(&self) -> &AppConfig {
        &self.config
    }
}
