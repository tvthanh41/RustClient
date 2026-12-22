//! Cross-platform window wrapper built on top of `winit`.
//!
//! Provides window creation, DPI awareness, mode switching, and handle extraction for WGPU.

use std::sync::Arc;
use tracing::info;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Fullscreen, ImePurpose, Window, WindowAttributes, WindowId};

use crate::config::{AppConfig, WindowMode, MAX_HEIGHT, MAX_WIDTH, MIN_HEIGHT, MIN_WIDTH};
use crate::error::AppError;

/// Strong handle to an application window, suitable for sharing across graphics and input modules.
#[derive(Clone)]
pub struct AppWindow {
    inner: Arc<Window>,
    config: AppConfig,
    pending_windowed_size: Option<(u32, u32)>,
}

impl AppWindow {
    /// Builds `WindowAttributes` from an `AppConfig`.
    pub fn build_attributes(config: &AppConfig) -> WindowAttributes {
        let size = PhysicalSize::new(config.width, config.height);
        let min_size = PhysicalSize::new(MIN_WIDTH, MIN_HEIGHT);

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
                // Start borderless: no monitor handle exists before `create_window`; `create` promotes via `apply_display_settings`.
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

        let mut app_win = Self {
            inner,
            config,
            pending_windowed_size: None,
        };
        if app_win.config.mode == WindowMode::ExclusiveFullscreen {
            let (w, h) = (app_win.config.width, app_win.config.height);
            app_win.apply_display_settings(WindowMode::ExclusiveFullscreen, w, h);
        }

        Ok(app_win)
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

    /// Enables or disables OS IME composition events for this window.
    /// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §7.
    pub fn set_ime_allowed(&self, allowed: bool) {
        self.inner.set_ime_allowed(allowed);
    }

    /// Sets the OS IME purpose (`Normal` or `Password`) for the active edit field.
    pub fn set_ime_purpose(&self, purpose: ImePurpose) {
        self.inner.set_ime_purpose(purpose);
    }

    /// Positions the OS IME candidate window at the given logical area.
    pub fn set_ime_cursor_area(&self, position: LogicalPosition<f64>, size: LogicalSize<f64>) {
        self.inner.set_ime_cursor_area(position, size);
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

    /// Switches display mode and physical client size (docs/evidence/display-mode-and-resolution-settings.md §2).
    pub fn apply_display_settings(&mut self, mode: WindowMode, width: u32, height: u32) {
        let width = width.clamp(MIN_WIDTH, MAX_WIDTH);
        let height = height.clamp(MIN_HEIGHT, MAX_HEIGHT);
        self.config.mode = mode;
        self.config.width = width;
        self.config.height = height;
        match mode {
            WindowMode::Windowed => {
                if self.inner.fullscreen().is_some() {
                    self.inner.set_fullscreen(None);
                    self.pending_windowed_size = Some((width, height));
                } else {
                    self.pending_windowed_size = None;
                }
                let _ = self
                    .inner
                    .request_inner_size(PhysicalSize::new(width, height));
            }
            WindowMode::Borderless => {
                self.pending_windowed_size = None;
                self.inner
                    .set_fullscreen(Some(Fullscreen::Borderless(None)));
            }
            WindowMode::ExclusiveFullscreen => {
                self.pending_windowed_size = None;
                let target = PhysicalSize::new(width, height);
                let exclusive = self.inner.current_monitor().and_then(|m| {
                    m.video_modes()
                        .filter(|vm| vm.size() == target)
                        .max_by_key(|vm| vm.refresh_rate_millihertz())
                });
                match exclusive {
                    Some(vm) => self.inner.set_fullscreen(Some(Fullscreen::Exclusive(vm))),
                    None => {
                        tracing::warn!(width, height, "no exclusive video mode; using borderless");
                        self.inner
                            .set_fullscreen(Some(Fullscreen::Borderless(None)));
                    }
                }
            }
        }
    }

    /// Re-applies the deferred windowed size once the OS has left fullscreen.
    pub fn flush_pending_resize(&mut self) {
        if self.inner.fullscreen().is_none() {
            if let Some((w, h)) = self.pending_windowed_size.take() {
                let _ = self.inner.request_inner_size(PhysicalSize::new(w, h));
            }
        }
    }

    /// `Alt+Enter`: toggles `Windowed <-> Borderless` using the stored size; does not persist to `config.ini`.
    pub fn toggle_fullscreen(&mut self) {
        let next = match self.config.mode {
            WindowMode::Windowed => WindowMode::Borderless,
            WindowMode::Borderless | WindowMode::ExclusiveFullscreen => WindowMode::Windowed,
        };
        let (w, h) = (self.config.width, self.config.height);
        self.apply_display_settings(next, w, h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::dpi::Size;

    #[test]
    fn build_attributes_uses_physical_sizes() {
        let config = AppConfig {
            width: 1280,
            height: 720,
            ..AppConfig::default()
        };
        let attrs = AppWindow::build_attributes(&config);
        assert_eq!(
            attrs.inner_size,
            Some(Size::Physical(PhysicalSize::new(1280, 720)))
        );
        assert_eq!(
            attrs.min_inner_size,
            Some(Size::Physical(PhysicalSize::new(MIN_WIDTH, MIN_HEIGHT)))
        );
    }
}
