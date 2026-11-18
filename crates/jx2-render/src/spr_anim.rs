//! 2D Sprite Animation Controller, Direction Mapping, Anchor Positioning & UV Clipping.
//!
//! Reconstructs the 2D Sprite geometric placement and animation state machine from
//! `represent3.dll` (`VA 0x100154a0..0x10015920` for quad computation and partial UV clipping;
//! `VA 0x10009e8f` for interval timing).
//!
//! Supports:
//! - Multi-directional sprite frame mapping (1, 8, 16 directions, 64-step angle conversion).
//! - Anchor modes: `RefSpot`, `DirectTopLeft`, `FrameOffsetOnly`.
//! - Playback modes: `Loop`, `Once`, `PingPong` with millisecond delta accumulation.
//! - Sub-pixel partial UV clipping (`ClipRect`) with early culling.

use crate::spr::{SprFile, SprFrameHeader, SprHeader};
use std::f32::consts::PI;

/// Default game tick interval in milliseconds (18 FPS = ~55.556ms per tick).
pub const DEFAULT_TICK_MS: f32 = 1000.0 / 18.0;

/// Positioning and anchor calculation mode for 2D Sprites.
///
/// Matches flag bits `[unit + 0x1d]` in `represent3.dll` (`VA 0x100155b2..0x100156b2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpriteAnchorMode {
    /// Bit `0x01` (`RUIMAGE_RENDER_FLAG_REF_SPOT`): Position relative to sprite canvas center
    /// adjusted by frame offset:
    /// `x = pos.x - center.x * scale + offset.x * scale`
    /// `y = pos.y - center.y * scale + offset.y * scale`
    #[default]
    RefSpot,

    /// Bit `0x02`: Direct top-left alignment on screen without center or frame offsets:
    /// `x = pos.x`, `y = pos.y`
    DirectTopLeft,

    /// Default when bits `0x01` and `0x02` are both 0: Uses only frame offset:
    /// `x = pos.x + offset.x`, `y = pos.y + offset.y`
    FrameOffsetOnly,
}

/// Animation playback loop modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaybackMode {
    /// Loops continuously from frame 0 to N-1, then wraps back to 0.
    #[default]
    Loop,

    /// Plays once from frame 0 to N-1 and stays on frame N-1.
    Once,

    /// Plays forward 0..N-1, then backward N-2..1, and repeats.
    PingPong,
}

/// 2D Bounding rectangle for partial viewport clipping (`ClipRect`).
///
/// Corresponds to `[unit + 0xb0..0xbc]` in `represent3.dll` (`VA 0x100156f0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipRect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl ClipRect {
    /// Creates a new clipping rectangle with ordered bounds.
    #[inline]
    pub fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left: left.min(right),
            top: top.min(bottom),
            right: left.max(right),
            bottom: top.max(bottom),
        }
    }

    /// Checks if a 2D bounding box is completely culled by this clip rect.
    #[inline]
    pub fn is_culled(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
        let quad_left = x0.min(x1);
        let quad_right = x0.max(x1);
        let quad_top = y0.min(y1);
        let quad_bottom = y0.max(y1);

        quad_right <= self.left
            || quad_left >= self.right
            || quad_bottom <= self.top
            || quad_top >= self.bottom
    }
}

/// Calculated 2D Quad geometry ready for sprite batch rendering.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteQuad {
    /// Screen space left coordinate.
    pub x0: f32,
    /// Screen space top coordinate.
    pub y0: f32,
    /// Screen space right coordinate.
    pub x1: f32,
    /// Screen space bottom coordinate.
    pub y1: f32,
    /// Texture UV left coordinate.
    pub u0: f32,
    /// Texture UV top coordinate.
    pub v0: f32,
    /// Texture UV right coordinate.
    pub u1: f32,
    /// Texture UV bottom coordinate.
    pub v1: f32,
    /// Vertex color tint `[R, G, B, A]`.
    pub color: [f32; 4],
}

impl SpriteQuad {
    /// Quad width in screen pixels.
    #[inline]
    pub fn width(&self) -> f32 {
        self.x1 - self.x0
    }

    /// Quad height in screen pixels.
    #[inline]
    pub fn height(&self) -> f32 {
        self.y1 - self.y0
    }

    /// Returns true if the quad has zero or negative area.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.width() <= 0.0 || self.height() <= 0.0
    }
}

/// State machine for controlling 2D Sprite animation and directional frames.
#[derive(Debug, Clone)]
pub struct SpriteAnimator {
    /// Total number of frames in the sprite.
    total_frames: usize,
    /// Number of directions (at least 1).
    directions: usize,
    /// Number of frames per direction.
    frames_per_dir: usize,
    /// Sprite canvas center anchor `(center_x, center_y)`.
    sprite_center: (u16, u16),
    /// Current selected direction (`0..directions`).
    current_dir: usize,
    /// Current local animation frame step within the direction (`0..frames_per_dir`).
    local_frame: usize,
    /// Forward/backward direction flag for `PlaybackMode::PingPong`.
    ping_pong_forward: bool,
    /// Playback mode.
    playback_mode: PlaybackMode,
    /// Duration of each frame in milliseconds.
    frame_duration_ms: f32,
    /// Elapsed time accumulator in milliseconds.
    accumulator_ms: f32,
    /// Flag indicating animation has completed (for `PlaybackMode::Once`).
    is_finished: bool,
}

/// Options and parameters for computing 2D Sprite Quad geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteQuadOptions<'a> {
    /// Screen or world anchor position `(x, y)`.
    pub pos: (f32, f32),
    /// Scaling factors `(scale_x, scale_y)`.
    pub scale: (f32, f32),
    /// Positioning anchor mode.
    pub anchor: SpriteAnchorMode,
    /// Texture coordinate bounds `(u0, v0, u1, v1)`.
    pub uv: (f32, f32, f32, f32),
    /// Optional viewport clipping rectangle.
    pub clip: Option<&'a ClipRect>,
    /// Vertex color tint `[R, G, B, A]`.
    pub color: [f32; 4],
}

impl<'a> Default for SpriteQuadOptions<'a> {
    fn default() -> Self {
        Self {
            pos: (0.0, 0.0),
            scale: (1.0, 1.0),
            anchor: SpriteAnchorMode::RefSpot,
            uv: (0.0, 0.0, 1.0, 1.0),
            clip: None,
            color: [1.0, 1.0, 1.0, 1.0],
        }
    }
}

impl SpriteAnimator {
    /// Creates a new `SpriteAnimator` with raw parameters.
    pub fn new(total_frames: usize, directions: usize, interval: u16, center: (u16, u16)) -> Self {
        let directions = directions.max(1);
        let frames_per_dir = total_frames / directions;

        let frame_duration_ms = if interval == 0 {
            DEFAULT_TICK_MS
        } else {
            (interval as f32) * DEFAULT_TICK_MS
        };

        Self {
            total_frames,
            directions,
            frames_per_dir,
            sprite_center: center,
            current_dir: 0,
            local_frame: 0,
            ping_pong_forward: true,
            playback_mode: PlaybackMode::Loop,
            frame_duration_ms,
            accumulator_ms: 0.0,
            is_finished: false,
        }
    }

    /// Creates a `SpriteAnimator` initialized from a `SprHeader`.
    pub fn from_header(header: &SprHeader) -> Self {
        Self::new(
            header.frame_count as usize,
            header.directions as usize,
            header.interval,
            (header.center_x, header.center_y),
        )
    }

    /// Creates a `SpriteAnimator` initialized from an open `SprFile`.
    pub fn from_spr(spr: &SprFile) -> Self {
        Self::from_header(&spr.header)
    }

    /// Sets the discrete facing direction (`0..directions`).
    pub fn set_direction(&mut self, dir: usize) {
        if self.directions > 0 {
            self.current_dir = dir % self.directions;
        } else {
            self.current_dir = 0;
        }
    }

    /// Maps a 64-step engine direction (`0..64`) to the sprite's direction count.
    ///
    /// Rounds to the nearest centered direction sector:
    /// `dir = ((dir64 * directions + 32) / 64) % directions`.
    pub fn set_direction_from_64(&mut self, dir64: u8) {
        if self.directions <= 1 {
            self.current_dir = 0;
            return;
        }

        let dir = ((dir64 as u32 * self.directions as u32 + 32) / 64) as usize;
        self.current_dir = dir % self.directions;
    }

    /// Maps an angle in radians to the sprite's discrete directions.
    ///
    /// `0` radian points along +X (East); angles rotate counter-clockwise.
    pub fn set_direction_from_angle(&mut self, angle_radians: f32) {
        if self.directions <= 1 {
            self.current_dir = 0;
            return;
        }

        let two_pi = 2.0 * PI;
        let norm_angle = angle_radians.rem_euclid(two_pi);
        let sector_size = two_pi / (self.directions as f32);
        let dir =
            (((norm_angle + sector_size * 0.5) / sector_size).floor() as usize) % self.directions;
        self.current_dir = dir;
    }

    /// Sets the playback mode (`Loop`, `Once`, `PingPong`).
    pub fn set_playback_mode(&mut self, mode: PlaybackMode) {
        self.playback_mode = mode;
        if mode != PlaybackMode::Once {
            self.is_finished = false;
        }
    }

    /// Sets a custom frame duration in milliseconds, overriding the interval default.
    pub fn set_frame_duration_ms(&mut self, duration_ms: f32) {
        self.frame_duration_ms = duration_ms.max(1.0);
    }

    /// Resets the animation to the first frame.
    pub fn reset(&mut self) {
        self.local_frame = 0;
        self.accumulator_ms = 0.0;
        self.ping_pong_forward = true;
        self.is_finished = false;
    }

    /// Steps the animation forward by `dt_ms` milliseconds.
    pub fn tick(&mut self, dt_ms: f32) {
        if self.frames_per_dir <= 1
            || (self.playback_mode == PlaybackMode::Once && self.is_finished)
        {
            return;
        }

        self.accumulator_ms += dt_ms;

        while self.accumulator_ms >= self.frame_duration_ms {
            self.accumulator_ms -= self.frame_duration_ms;

            match self.playback_mode {
                PlaybackMode::Loop => {
                    self.local_frame = (self.local_frame + 1) % self.frames_per_dir;
                }
                PlaybackMode::Once => {
                    if self.local_frame + 1 < self.frames_per_dir {
                        self.local_frame += 1;
                    } else {
                        self.is_finished = true;
                        break;
                    }
                }
                PlaybackMode::PingPong => {
                    if self.ping_pong_forward {
                        if self.local_frame + 1 < self.frames_per_dir {
                            self.local_frame += 1;
                        } else if self.local_frame > 0 {
                            self.local_frame -= 1;
                            self.ping_pong_forward = false;
                        }
                    } else if self.local_frame > 0 {
                        self.local_frame -= 1;
                    } else if self.local_frame + 1 < self.frames_per_dir {
                        self.local_frame += 1;
                        self.ping_pong_forward = true;
                    }
                }
            }
        }
    }

    /// Returns the absolute index of the current frame in the sprite file:
    /// `frame_idx = dir * frames_per_dir + local_frame`.
    #[inline]
    pub fn current_frame_index(&self) -> usize {
        if self.total_frames == 0 {
            return 0;
        }

        let idx = self.current_dir * self.frames_per_dir + self.local_frame;
        idx.min(self.total_frames - 1)
    }

    /// Returns the local frame index within the active direction (`0..frames_per_dir`).
    #[inline]
    pub fn current_local_frame(&self) -> usize {
        self.local_frame
    }

    /// Sets the local frame index manually (clamped to `0..frames_per_dir`).
    pub fn set_local_frame(&mut self, frame: usize) {
        if self.frames_per_dir > 0 {
            self.local_frame = frame.min(self.frames_per_dir - 1);
        } else {
            self.local_frame = 0;
        }
    }

    /// Returns the currently active direction index (`0..directions`).
    #[inline]
    pub fn current_direction(&self) -> usize {
        self.current_dir
    }

    /// Total number of directions.
    #[inline]
    pub fn directions(&self) -> usize {
        self.directions
    }

    /// Number of frames per direction.
    #[inline]
    pub fn frames_per_dir(&self) -> usize {
        self.frames_per_dir
    }

    /// Returns true if a `Once` animation has reached its end frame.
    #[inline]
    pub fn is_finished(&self) -> bool {
        self.is_finished
    }

    /// Computes the positioned quad and cropped UV coordinates for the current animation frame
    /// using standard options (default UV `(0, 0, 1, 1)` and color `[1, 1, 1, 1]`).
    pub fn compute_quad(
        &self,
        frame_header: &SprFrameHeader,
        pos: (f32, f32),
        scale: (f32, f32),
        anchor: SpriteAnchorMode,
        clip: Option<&ClipRect>,
    ) -> Option<SpriteQuad> {
        self.compute_quad_ext(
            frame_header,
            &SpriteQuadOptions {
                pos,
                scale,
                anchor,
                clip,
                ..Default::default()
            },
        )
    }

    /// Computes the positioned quad with extended options including custom UV and vertex color tint.
    pub fn compute_quad_ext(
        &self,
        frame_header: &SprFrameHeader,
        options: &SpriteQuadOptions<'_>,
    ) -> Option<SpriteQuad> {
        if frame_header.width == 0 || frame_header.height == 0 {
            return None;
        }

        // 1. Calculate top-left based on anchor mode (VA 0x100155b2..0x100156b2)
        let (x_left, y_top) = match options.anchor {
            SpriteAnchorMode::RefSpot => (
                options.pos.0 - (self.sprite_center.0 as f32) * options.scale.0
                    + (frame_header.offset_x as f32) * options.scale.0,
                options.pos.1 - (self.sprite_center.1 as f32) * options.scale.1
                    + (frame_header.offset_y as f32) * options.scale.1,
            ),
            SpriteAnchorMode::DirectTopLeft => (options.pos.0, options.pos.1),
            SpriteAnchorMode::FrameOffsetOnly => (
                options.pos.0 + frame_header.offset_x as f32,
                options.pos.1 + frame_header.offset_y as f32,
            ),
        };

        let draw_w = (frame_header.width as f32) * options.scale.0;
        let draw_h = (frame_header.height as f32) * options.scale.1;

        if draw_w <= 0.0 || draw_h <= 0.0 {
            return None;
        }

        let x_right = x_left + draw_w;
        let y_bottom = y_top + draw_h;

        let (u0, v0, u1, v1) = options.uv;

        // 2. Apply Partial UV Clipping if ClipRect is provided (VA 0x100156f0)
        if let Some(c) = options.clip {
            if c.is_culled(x_left, y_top, x_right, y_bottom) {
                return None;
            }

            let cx0 = x_left.max(c.left);
            let cx1 = x_right.min(c.right);
            let cy0 = y_top.max(c.top);
            let cy1 = y_bottom.min(c.bottom);

            if cx1 <= cx0 || cy1 <= cy0 {
                return None;
            }

            let fx0 = (cx0 - x_left) / draw_w;
            let fx1 = (cx1 - x_left) / draw_w;
            let fy0 = (cy0 - y_top) / draw_h;
            let fy1 = (cy1 - y_top) / draw_h;

            let cu0 = u0 + (u1 - u0) * fx0;
            let cu1 = u0 + (u1 - u0) * fx1;
            let cv0 = v0 + (v1 - v0) * fy0;
            let cv1 = v0 + (v1 - v0) * fy1;

            Some(SpriteQuad {
                x0: cx0,
                y0: cy0,
                x1: cx1,
                y1: cy1,
                u0: cu0,
                v0: cv0,
                u1: cu1,
                v1: cv1,
                color: options.color,
            })
        } else {
            Some(SpriteQuad {
                x0: x_left,
                y0: y_top,
                x1: x_right,
                y1: y_bottom,
                u0,
                v0,
                u1,
                v1,
                color: options.color,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frame_index_calculation_1_and_8_dirs() {
        // 1. Single direction sprite (e.g. 3 frames, dir=1)
        let mut anim1 = SpriteAnimator::new(3, 1, 1, (36, 19));
        assert_eq!(anim1.directions(), 1);
        assert_eq!(anim1.frames_per_dir(), 3);
        assert_eq!(anim1.current_frame_index(), 0);

        anim1.set_direction(5); // Out of bounds -> clamps to 0
        assert_eq!(anim1.current_direction(), 0);
        assert_eq!(anim1.current_frame_index(), 0);

        anim1.tick(DEFAULT_TICK_MS);
        assert_eq!(anim1.current_local_frame(), 1);
        assert_eq!(anim1.current_frame_index(), 1);

        anim1.tick(DEFAULT_TICK_MS);
        assert_eq!(anim1.current_local_frame(), 2);
        assert_eq!(anim1.current_frame_index(), 2);

        // Loops back to 0
        anim1.tick(DEFAULT_TICK_MS);
        assert_eq!(anim1.current_local_frame(), 0);
        assert_eq!(anim1.current_frame_index(), 0);

        // 2. 8-direction sprite with 64 frames (8 frames per direction)
        let mut anim8 = SpriteAnimator::new(64, 8, 1, (32, 32));
        assert_eq!(anim8.directions(), 8);
        assert_eq!(anim8.frames_per_dir(), 8);

        // Direction 0, local frame 0 -> 0
        assert_eq!(anim8.current_frame_index(), 0);

        // Direction 3, local frame 4 -> 3 * 8 + 4 = 28
        anim8.set_direction(3);
        anim8.set_local_frame(4);
        assert_eq!(anim8.current_frame_index(), 28);

        // Direction 7, local frame 7 -> 7 * 8 + 7 = 63
        anim8.set_direction(7);
        anim8.set_local_frame(7);
        assert_eq!(anim8.current_frame_index(), 63);
    }

    #[test]
    fn test_64_direction_mapping() {
        let mut anim = SpriteAnimator::new(64, 8, 1, (0, 0));

        // Test 8 sectors across 64 steps
        anim.set_direction_from_64(0);
        assert_eq!(anim.current_direction(), 0);

        anim.set_direction_from_64(3);
        assert_eq!(anim.current_direction(), 0);

        anim.set_direction_from_64(4);
        assert_eq!(anim.current_direction(), 1);

        anim.set_direction_from_64(8);
        assert_eq!(anim.current_direction(), 1);

        anim.set_direction_from_64(12);
        assert_eq!(anim.current_direction(), 2);

        anim.set_direction_from_64(60);
        assert_eq!(anim.current_direction(), 0); // Wraps back to 0
    }

    #[test]
    fn test_angle_direction_mapping() {
        let mut anim = SpriteAnimator::new(64, 8, 1, (0, 0));

        // 0 rad -> East (dir 0)
        anim.set_direction_from_angle(0.0);
        assert_eq!(anim.current_direction(), 0);

        // PI/2 rad (90 deg) -> North (dir 2)
        anim.set_direction_from_angle(PI / 2.0);
        assert_eq!(anim.current_direction(), 2);

        // PI rad (180 deg) -> West (dir 4)
        anim.set_direction_from_angle(PI);
        assert_eq!(anim.current_direction(), 4);

        // 3*PI/2 rad (270 deg) -> South (dir 6)
        anim.set_direction_from_angle(3.0 * PI / 2.0);
        assert_eq!(anim.current_direction(), 6);
    }

    #[test]
    fn test_playback_modes_once_and_pingpong() {
        // Once mode
        let mut anim_once = SpriteAnimator::new(3, 1, 1, (0, 0));
        anim_once.set_playback_mode(PlaybackMode::Once);

        assert!(!anim_once.is_finished());
        anim_once.tick(DEFAULT_TICK_MS); // -> frame 1
        assert_eq!(anim_once.current_local_frame(), 1);
        assert!(!anim_once.is_finished());

        anim_once.tick(DEFAULT_TICK_MS); // -> frame 2 (last)
        assert_eq!(anim_once.current_local_frame(), 2);
        assert!(!anim_once.is_finished());

        anim_once.tick(DEFAULT_TICK_MS); // Finishes after last frame duration expires, stays at 2
        assert_eq!(anim_once.current_local_frame(), 2);
        assert!(anim_once.is_finished());

        // PingPong mode (3 frames: 0 -> 1 -> 2 -> 1 -> 0 -> 1)
        let mut anim_pp = SpriteAnimator::new(3, 1, 1, (0, 0));
        anim_pp.set_playback_mode(PlaybackMode::PingPong);

        assert_eq!(anim_pp.current_local_frame(), 0);
        anim_pp.tick(DEFAULT_TICK_MS);
        assert_eq!(anim_pp.current_local_frame(), 1);
        anim_pp.tick(DEFAULT_TICK_MS);
        assert_eq!(anim_pp.current_local_frame(), 2);
        anim_pp.tick(DEFAULT_TICK_MS);
        assert_eq!(anim_pp.current_local_frame(), 1);
        anim_pp.tick(DEFAULT_TICK_MS);
        assert_eq!(anim_pp.current_local_frame(), 0);
        anim_pp.tick(DEFAULT_TICK_MS);
        assert_eq!(anim_pp.current_local_frame(), 1);
    }

    #[test]
    fn test_anchor_mode_formulas_exact_match() {
        // Sprite center = (30, 40)
        let anim = SpriteAnimator::new(1, 1, 1, (30, 40));
        let frame_header = SprFrameHeader {
            width: 50,
            height: 60,
            offset_x: -5,
            offset_y: -10,
        };

        let pos = (200.0, 300.0);
        let scale = (2.0, 2.0);

        // 1. RefSpot:
        // x = 200 - 30 * 2 + (-5) * 2 = 200 - 60 - 10 = 130
        // y = 300 - 40 * 2 + (-10) * 2 = 300 - 80 - 20 = 200
        // x1 = 130 + 50 * 2 = 230
        // y1 = 200 + 60 * 2 = 320
        let quad_ref = anim
            .compute_quad(&frame_header, pos, scale, SpriteAnchorMode::RefSpot, None)
            .expect("RefSpot quad");
        assert_eq!(quad_ref.x0, 130.0);
        assert_eq!(quad_ref.y0, 200.0);
        assert_eq!(quad_ref.x1, 230.0);
        assert_eq!(quad_ref.y1, 320.0);

        // 2. DirectTopLeft:
        // x = 200, y = 300
        // x1 = 200 + 100 = 300, y1 = 300 + 120 = 420
        let quad_topleft = anim
            .compute_quad(
                &frame_header,
                pos,
                scale,
                SpriteAnchorMode::DirectTopLeft,
                None,
            )
            .expect("DirectTopLeft quad");
        assert_eq!(quad_topleft.x0, 200.0);
        assert_eq!(quad_topleft.y0, 300.0);
        assert_eq!(quad_topleft.x1, 300.0);
        assert_eq!(quad_topleft.y1, 420.0);

        // 3. FrameOffsetOnly:
        // x = 200 + (-5) = 195
        // y = 300 + (-10) = 290
        // x1 = 195 + 100 = 295, y1 = 290 + 120 = 410
        let quad_offset = anim
            .compute_quad(
                &frame_header,
                pos,
                scale,
                SpriteAnchorMode::FrameOffsetOnly,
                None,
            )
            .expect("FrameOffsetOnly quad");
        assert_eq!(quad_offset.x0, 195.0);
        assert_eq!(quad_offset.y0, 290.0);
        assert_eq!(quad_offset.x1, 295.0);
        assert_eq!(quad_offset.y1, 410.0);
    }

    #[test]
    fn test_uv_clipping_and_early_culling() {
        let anim = SpriteAnimator::new(1, 1, 1, (0, 0));
        let frame_header = SprFrameHeader {
            width: 100,
            height: 100,
            offset_x: 0,
            offset_y: 0,
        };

        let pos = (100.0, 100.0);
        let scale = (1.0, 1.0);
        // Quad bounds: [100, 100] to [200, 200]

        // 1. Completely culled to the left
        let clip_left = ClipRect::new(0.0, 0.0, 50.0, 300.0);
        assert!(anim
            .compute_quad(
                &frame_header,
                pos,
                scale,
                SpriteAnchorMode::DirectTopLeft,
                Some(&clip_left)
            )
            .is_none());

        // 2. Completely culled to the bottom
        let clip_bottom = ClipRect::new(0.0, 250.0, 300.0, 400.0);
        assert!(anim
            .compute_quad(
                &frame_header,
                pos,
                scale,
                SpriteAnchorMode::DirectTopLeft,
                Some(&clip_bottom)
            )
            .is_none());

        // 3. Partial clip: cut 25% from left and 50% from bottom
        // Clip bounds: [125, 50] to [250, 150]
        // Overlap on X: 125..200 (width = 75, fraction = 0.25..1.0)
        // Overlap on Y: 100..150 (height = 50, fraction = 0.0..0.5)
        let clip_partial = ClipRect::new(125.0, 50.0, 250.0, 150.0);
        let quad = anim
            .compute_quad(
                &frame_header,
                pos,
                scale,
                SpriteAnchorMode::DirectTopLeft,
                Some(&clip_partial),
            )
            .expect("Partial quad must not be culled");

        assert_eq!(quad.x0, 125.0);
        assert_eq!(quad.y0, 100.0);
        assert_eq!(quad.x1, 200.0);
        assert_eq!(quad.y1, 150.0);

        // UVs: initial (0, 0, 1, 1) -> cropped to (0.25, 0.0, 1.0, 0.5)
        assert!((quad.u0 - 0.25).abs() < 1e-5);
        assert!((quad.v0 - 0.0).abs() < 1e-5);
        assert!((quad.u1 - 1.0).abs() < 1e-5);
        assert!((quad.v1 - 0.5).abs() < 1e-5);
    }
}
