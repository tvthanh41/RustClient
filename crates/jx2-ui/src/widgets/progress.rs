//! Progress bar widgets: `WndProcess` and `WndProcessShadowMask`.

use crate::layout::WndClass;
use crate::tree::Widget;
use crate::widgets::image::{image_spec, ImageSpec};

/// Static properties read from a `WndProcess` / `WndProcessShadowMask` widget.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressSpec {
    /// Optional fill sprite (`Image=`).
    pub image: Option<ImageSpec>,
    /// Whether to display centered label text (`ShowLabel=1`).
    pub show_label: bool,
    /// Solid fill RGBA color fallback when no sprite is present.
    pub color: [u8; 4],
    /// Text font size when `show_label` is enabled.
    pub font: u16,
    /// Text RGB color when `show_label` is enabled.
    pub text_color: [u8; 3],
    /// `true` for `WndProcessShadowMask` (draws a translucent dark mask over the unfilled remainder).
    pub shadow_mask: bool,
}

/// Runtime progress state attached to a `Behavior::Progress` widget.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressState {
    pub current: f32,
    pub max: f32,
    pub label: Option<String>,
    pub color: Option<[u8; 4]>,
}

impl Default for ProgressState {
    fn default() -> Self {
        Self {
            current: 0.0,
            max: 100.0,
            label: None,
            color: None,
        }
    }
}

impl ProgressState {
    /// Creates a new progress state from `current` and `max`.
    pub fn new(current: f32, max: f32) -> Self {
        Self {
            current,
            max: max.max(0.0),
            label: None,
            color: None,
        }
    }

    /// Clamped fill fraction in `[0.0, 1.0]`.
    pub fn ratio(&self) -> f32 {
        if !self.current.is_finite() || !self.max.is_finite() || self.max <= 0.0 {
            return 0.0;
        }
        (self.current / self.max).clamp(0.0, 1.0)
    }

    /// Sets an optional overlay label.
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Overrides the solid fill color.
    pub fn with_color(mut self, color: [u8; 4]) -> Self {
        self.color = Some(color);
        self
    }
}

/// Reads [`ProgressSpec`] if `widget` is `WndProcess` or `WndProcessShadowMask`.
pub fn progress_spec(widget: &Widget) -> Option<ProgressSpec> {
    if !matches!(
        widget.class,
        WndClass::WndProcess | WndClass::WndProcessShadowMask
    ) {
        return None;
    }
    let rgb = widget.props.get_color("Color").unwrap_or([60, 180, 75]);
    let alpha = widget
        .props
        .get_i32("Alpha")
        .map(|a| a.clamp(0, 255) as u8)
        .unwrap_or(255);
    Some(ProgressSpec {
        image: image_spec(widget),
        show_label: widget.props.get_bool("ShowLabel").unwrap_or(false),
        color: [rgb[0], rgb[1], rgb[2], alpha],
        font: widget
            .props
            .get_i32("Font")
            .map(|v| v.clamp(1, 200) as u16)
            .unwrap_or(12),
        text_color: widget
            .props
            .get_color("TextColor")
            .unwrap_or([255, 255, 255]),
        shadow_mask: matches!(widget.class, WndClass::WndProcessShadowMask),
    })
}

/// Derives fallback [`ProgressState`] from widget INI properties (`Value`/`Part`, `Max`, `$Text`).
pub fn progress_state_from_props(widget: &Widget) -> ProgressState {
    let current = widget
        .props
        .get_i32("Value")
        .or_else(|| widget.props.get_i32("Part"))
        .unwrap_or(0) as f32;
    let max = widget.props.get_i32("Max").unwrap_or(100).max(1) as f32;
    let label = widget
        .props
        .get_text("$Text")
        .map(|s| s.into_owned())
        .filter(|s| !s.trim().is_empty());
    ProgressState {
        current,
        max,
        label,
        color: None,
    }
}
