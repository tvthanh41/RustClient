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
    pub mesh_file: Option<String>,
    pub mtl_file: Option<String>,
    pub ani_file: Option<String>,
    pub default_ani: Option<String>,
    pub scale: Option<f32>,
    pub rotate: Option<[f32; 3]>,
    pub translate: Option<[f32; 3]>,
    pub camera_pos: Option<[f32; 3]>,
    pub camera_look_at: Option<[f32; 3]>,
    pub roll_ani: Vec<String>,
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
    pub roll_ani_index: Option<usize>,
}

impl Default for ModelViewState {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            scale: 1.0,
            offset: (0, 0),
            texture: None,
            roll_ani_index: None,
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

/// Static properties read from a `WndEffect` (`0x761d8b`) widget.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectViewSpec {
    pub ani_path: Option<String>,
    pub ani_speed: f32,
}

/// Runtime state attached to a `Behavior::EffectView` (`WndEffect`) widget.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectViewState {
    pub texture: Option<ExternalTextureId>,
    pub scale: f32,
    pub rotation: f32,
}

impl Default for EffectViewState {
    fn default() -> Self {
        Self {
            texture: None,
            scale: 1.0,
            rotation: 0.0,
        }
    }
}

impl EffectViewState {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
    #[must_use]
    pub fn with_texture(mut self, texture: ExternalTextureId) -> Self {
        self.texture = Some(texture);
        self
    }
}

fn parse_non_empty_text(widget: &Widget, key: &str) -> Option<String> {
    widget
        .props
        .get_text(key)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
fn parse_positive_f32(widget: &Widget, key: &str) -> Option<f32> {
    widget
        .props
        .get_text(key)
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
}
fn parse_vec3_f32(widget: &Widget, key: &str) -> Option<[f32; 3]> {
    let text = widget.props.get_text(key)?;
    let mut parts = text.split(',').map(|p| p.trim().parse::<f32>().ok());
    let (x, y, z) = (parts.next()??, parts.next()??, parts.next()??);
    if parts.next().is_some() || !x.is_finite() || !y.is_finite() || !z.is_finite() {
        return None;
    }
    Some([x, y, z])
}
fn parse_roll_ani(widget: &Widget) -> Vec<String> {
    let mut entries: Vec<(u32, String)> = widget
        .props
        .iter()
        .filter_map(|e| {
            let b = e.key.as_bytes();
            if b.len() <= 8 || !b[..8].eq_ignore_ascii_case(b"rollani_") {
                return None;
            }
            let idx = e.key[8..].parse::<u32>().ok()?;
            let val = e.value.as_text().trim().to_string();
            (!val.is_empty()).then_some((idx, val))
        })
        .collect();
    entries.sort_by_key(|(idx, _)| *idx);
    entries.into_iter().map(|(_, val)| val).collect()
}

/// Reads [`ModelViewSpec`] if `widget` is `WndNpcView`, `WndModel`, or `WndModelDice`.
pub fn model_view_spec(widget: &Widget) -> Option<ModelViewSpec> {
    if !matches!(
        widget.class,
        WndClass::WndNpcView | WndClass::WndModel | WndClass::WndModelDice
    ) {
        return None;
    }
    Some(ModelViewSpec {
        module_offset: (
            widget.props.get_i32("_ModuleOffsetX").unwrap_or(0),
            widget.props.get_i32("_ModuleOffsetY").unwrap_or(0),
        ),
        module_scale: parse_positive_f32(widget, "_ModuleScale").unwrap_or(1.0),
        background: image_spec(widget),
        mesh_file: parse_non_empty_text(widget, "MeshFile"),
        mtl_file: parse_non_empty_text(widget, "MtlFile"),
        ani_file: parse_non_empty_text(widget, "AniFile"),
        default_ani: parse_non_empty_text(widget, "DefaultAni"),
        scale: parse_positive_f32(widget, "Scale"),
        rotate: parse_vec3_f32(widget, "Rotate"),
        translate: parse_vec3_f32(widget, "Translate"),
        camera_pos: parse_vec3_f32(widget, "CameraPos"),
        camera_look_at: parse_vec3_f32(widget, "CameraLookAt"),
        roll_ani: parse_roll_ani(widget),
    })
}

/// Reads [`EffectViewSpec`] if `widget` is `WndEffect`.
pub fn effect_view_spec(widget: &Widget) -> Option<EffectViewSpec> {
    if !matches!(widget.class, WndClass::WndEffect) {
        return None;
    }
    Some(EffectViewSpec {
        ani_path: parse_non_empty_text(widget, "AniPath"),
        ani_speed: parse_positive_f32(widget, "AniSpeed").unwrap_or(1.0),
    })
}
