//! 3D model preview widget: `WndNpcView`.

use crate::layout::WndClass;
use crate::render::draw_list::ExternalTextureId;
use crate::tree::Widget;
use crate::widgets::image::{image_spec, ImageSpec};

/// Static properties read from a `WndNpcView` widget.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelViewSpec {
    /// Preview model offset (`_ModuleOffsetX`, `_ModuleOffsetY`).
    pub module_offset: (i32, i32),
    /// Preview model scale (`_ModuleScale`, default `1.0`).
    pub module_scale: f32,
    /// Optional background sprite (`Image=`).
    pub background: Option<ImageSpec>,
}

/// Runtime state attached to a `Behavior::ModelView` (`WndNpcView`) widget.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelViewState {
    /// Horizontal orbit rotation (radians).
    pub yaw: f32,
    /// Vertical tilt (radians).
    pub pitch: f32,
    /// Preview scale multiplier.
    pub scale: f32,
    /// Pixel offset.
    pub offset: (i32, i32),
    /// Optional externally rendered texture bound in `UiRenderer`.
    pub texture: Option<ExternalTextureId>,
}

impl Default for ModelViewState {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            scale: 1.0,
            offset: (0, 0),
            texture: None,
        }
    }
}

impl ModelViewState {
    /// Creates a default model-view runtime state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds an external GPU texture ID for draw emission.
    pub fn with_texture(mut self, texture: ExternalTextureId) -> Self {
        self.texture = Some(texture);
        self
    }

    /// Rotates the preview horizontally by `delta_yaw` radians.
    pub fn rotate(&mut self, delta_yaw: f32) {
        if delta_yaw.is_finite() {
            self.yaw = (self.yaw + delta_yaw).rem_euclid(std::f32::consts::TAU);
        }
    }
}

/// Reads [`ModelViewSpec`] if `widget` is `WndNpcView`.
pub fn model_view_spec(widget: &Widget) -> Option<ModelViewSpec> {
    if !matches!(widget.class, WndClass::WndNpcView) {
        return None;
    }
    let scale = widget
        .props
        .get_text("_ModuleScale")
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(1.0);
    Some(ModelViewSpec {
        module_offset: (
            widget.props.get_i32("_ModuleOffsetX").unwrap_or(0),
            widget.props.get_i32("_ModuleOffsetY").unwrap_or(0),
        ),
        module_scale: scale,
        background: image_spec(widget),
    })
}
