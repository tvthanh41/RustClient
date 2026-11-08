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
    if !matches!(widget.class, WndClass::Jigsaw | WndClass::Jigsaw2) {
        return None;
    }
    let raw = widget.props.get_bytes("Image")?;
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
        stretch: widget.props.get_bool("Strentch").unwrap_or(false),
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
