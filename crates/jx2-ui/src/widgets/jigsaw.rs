//! `Jigsaw` / `Jigsaw2` — widget "ghép mảnh": vẽ **một vùng con** của sprite.
//!
//! Dữ liệu thật (22 `Jigsaw2`): `Segment=x,y,w,h` (ví dụ `10,10,525,351`) là **rect
//! nguồn trong sprite**, `AnchorX/AnchorY` là điểm neo, `Strentch` như các lớp ảnh khác.

use std::sync::Arc;

use crate::geometry::RectI;
use crate::render::draw_list::SpriteKey;
use crate::tree::Widget;

/// Thông số widget ghép mảnh.
#[derive(Debug, Clone, PartialEq)]
pub struct JigsawSpec {
    /// Sprite nguồn.
    pub key: SpriteKey,
    /// Vùng nguồn cần vẽ (`Segment`); `None` = cả khung.
    pub segment: Option<RectI>,
    /// Điểm neo `(AnchorX, AnchorY)`.
    pub anchor: (i32, i32),
    /// Kéo giãn theo khung.
    pub stretch: bool,
    /// Đường dẫn gốc (để đối chiếu).
    pub image: Arc<str>,
}

/// Đọc `Segment="x,y,w,h"`.
pub fn parse_segment(text: &str) -> Option<RectI> {
    let mut parts = text.split(',').map(|part| part.trim().parse::<i32>());
    let x = parts.next()?.ok()?;
    let y = parts.next()?.ok()?;
    let width = parts.next()?.ok()?;
    let height = parts.next()?.ok()?;
    if width <= 0 || height <= 0 {
        return None;
    }
    Some(RectI::new(x, y, width, height))
}

/// Đọc thông số jigsaw; `None` nếu không phải `Jigsaw`/`Jigsaw2`.
pub fn jigsaw_spec(widget: &Widget) -> Option<JigsawSpec> {
    use crate::layout::WndClass;
    if !matches!(
        widget.class,
        WndClass::Jigsaw | WndClass::Jigsaw2 | WndClass::WndJigsawSingle
    ) {
        return None;
    }
    let raw = widget.image_path()?;
    if raw.is_empty() {
        return None;
    }
    let frame = widget
        .props
        .get_i32("Frame")
        .map(|value| value.clamp(0, u16::MAX as i32) as u16)
        .unwrap_or(0);
    let segment = widget
        .props
        .get_text("Segment")
        .and_then(|text| parse_segment(&text));
    Some(JigsawSpec {
        key: SpriteKey::from_path_bytes(raw, frame),
        segment,
        anchor: (
            widget.props.get_i32("AnchorX").unwrap_or(0),
            widget.props.get_i32("AnchorY").unwrap_or(0),
        ),
        stretch: crate::widgets::image::stretch_of(widget),
        image: Arc::from(String::from_utf8_lossy(raw).as_ref()),
    })
}

impl JigsawSpec {
    /// Đổi `Segment` sang UV trong khung sprite `(sprite_w, sprite_h)`.
    ///
    /// Trả `None` nếu không có `Segment` hoặc kích thước sprite không hợp lệ.
    pub fn segment_uv(&self, sprite_w: u32, sprite_h: u32) -> Option<[f32; 4]> {
        let segment = self.segment?;
        if sprite_w == 0 || sprite_h == 0 {
            return None;
        }
        let w = sprite_w as f32;
        let h = sprite_h as f32;
        Some([
            segment.x as f32 / w,
            segment.y as f32 / h,
            (segment.x + segment.width) as f32 / w,
            (segment.y + segment.height) as f32 / h,
        ])
    }

    /// Computes 9-slice `(dst, src)` quad pairs for `dst` given natural sprite `img_size = (w, h)`.
    ///
    /// Returns an empty vector when `dst` or `img_size` is degenerate or yields no 9-slice borders.
    pub fn nine_slice_quads(&self, dst: RectI, img_size: (u32, u32)) -> Vec<(RectI, RectI)> {
        let (iw, ih) = (img_size.0 as i32, img_size.1 as i32);
        if dst.width <= 0 || dst.height <= 0 || iw <= 0 || ih <= 0 {
            return Vec::new();
        }
        let (l, r_edge, t, b_edge) = match self.segment {
            Some(seg) => {
                let l = seg.x.clamp(0, iw);
                let t = seg.y.clamp(0, ih);
                let r_edge = (seg.x.saturating_add(seg.width)).clamp(l, iw);
                let b_edge = (seg.y.saturating_add(seg.height)).clamp(t, ih);
                let has_borders = l > 0 || r_edge < iw || t > 0 || b_edge < ih;
                if !has_borders || r_edge <= l || b_edge <= t {
                    return Vec::new();
                }
                (l, r_edge, t, b_edge)
            }
            None => {
                let ax = self.anchor.0.max(0);
                let ay = self.anchor.1.max(0);
                if (ax == 0 && ay == 0) || ax.saturating_mul(2) >= iw || ay.saturating_mul(2) >= ih
                {
                    return Vec::new();
                }
                (ax, iw - ax, ay, ih - ay)
            }
        };

        let cols = split_slice_axis(dst.x, dst.width, iw, l, r_edge);
        let rows = split_slice_axis(dst.y, dst.height, ih, t, b_edge);
        let mut quads = Vec::with_capacity(cols.len() * rows.len());
        for &(dy, dh, sy, sh) in &rows {
            for &(dx, dw, sx, sw) in &cols {
                quads.push((RectI::new(dx, dy, dw, dh), RectI::new(sx, sy, sw, sh)));
            }
        }
        quads
    }
}

fn split_slice_axis(
    start: i32,
    dst_len: i32,
    img_len: i32,
    left: i32,
    right_edge: i32,
) -> Vec<(i32, i32, i32, i32)> {
    let right = (img_len - right_edge).max(0);
    let center_src = (right_edge - left).max(0);
    let mut dst_left = left.max(0);
    let mut dst_right = right;
    if dst_left + dst_right > dst_len {
        let total = dst_left + dst_right;
        dst_left = (dst_left * dst_len) / total.max(1);
        dst_right = dst_len - dst_left;
    }
    let dst_center = (dst_len - dst_left - dst_right).max(0);
    let mut out = Vec::with_capacity(3);
    if dst_left > 0 && left > 0 {
        out.push((start, dst_left, 0, left));
    }
    if dst_center > 0 && center_src > 0 {
        out.push((start + dst_left, dst_center, left, center_src));
    }
    if dst_right > 0 && right > 0 {
        out.push((start + dst_left + dst_center, dst_right, right_edge, right));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{PropertyBag, RawValue, WndClass};

    fn jigsaw(pairs: &[(&str, &str)]) -> Widget {
        let mut props = PropertyBag::new();
        for (key, value) in pairs {
            props.insert(*key, RawValue::raw(value.as_bytes().to_vec()));
        }
        Widget::new("J", WndClass::Jigsaw2, 0, RectI::new(0, 0, 50, 50), props)
    }

    #[test]
    fn parses_segment() {
        assert_eq!(
            parse_segment("10,10,525,351"),
            Some(RectI::new(10, 10, 525, 351))
        );
        assert_eq!(
            parse_segment(" 0, 0, 16, 16 "),
            Some(RectI::new(0, 0, 16, 16))
        );
        assert_eq!(parse_segment("1,2,0,4"), None, "rộng 0 không hợp lệ");
        assert_eq!(parse_segment("1,2,4"), None, "thiếu phần tử");
        assert_eq!(parse_segment("a,b,c,d"), None);
    }

    #[test]
    fn spec_and_uv_from_real_shape() {
        let widget = jigsaw(&[
            ("Image", "piece.spr"),
            ("Segment", "10,10,525,351"),
            ("AnchorX", "5"),
            ("AnchorY", "7"),
            ("Strentch", "1"),
        ]);
        let spec = jigsaw_spec(&widget).unwrap();
        assert_eq!(spec.segment, Some(RectI::new(10, 10, 525, 351)));
        assert_eq!(spec.anchor, (5, 7));
        assert!(spec.stretch);

        let uv = spec.segment_uv(1000, 1000).unwrap();
        assert!((uv[0] - 0.010).abs() < 1e-6);
        assert!((uv[1] - 0.010).abs() < 1e-6);
        assert!((uv[2] - 0.535).abs() < 1e-6);
        assert!((uv[3] - 0.361).abs() < 1e-6);
        assert!(spec.segment_uv(0, 0).is_none());
    }

    #[test]
    fn missing_segment_means_full_sprite() {
        let widget = jigsaw(&[("Image", "full.spr")]);
        let spec = jigsaw_spec(&widget).unwrap();
        assert!(spec.segment.is_none());
        assert!(spec.segment_uv(100, 100).is_none());
    }
}
