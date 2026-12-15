//! Nhóm control **hình ảnh**: `WndImage`, `WndImageBg`, `WndImageEffect`, `WndMovingImage`.
//!
//! Quy tắc đọc thuộc tính (đo trên `ui.pak`, RE-FINDINGS §6.5):
//! - `Image` là đường dẫn **GBK** ⇒ luôn đọc dạng byte gốc để băm đúng.
//! - Khung hình chọn theo trạng thái: `DisableFrame` → `Down` → `Over`/`OverFrame` → `Up` → `Frame`.
//! - `DisableFrame=-1` (rất phổ biến) nghĩa là "không có khung disable".
//! - `Strentch=1` ⇒ kéo ảnh theo khung widget (372/374 mẫu dùng `1`).
//! - `Penetrable=1` ⇒ không chặn chuột (chỉ `WndImageEffect` có trong dữ liệu).
//! - `WndMovingImage`/`[PetViewBgs]` dùng chuỗi `_Image00.._ImageNN` + `_ImageSpeed`
//!   (U18 — ngữ nghĩa `_ImageSpeed` là **giả thuyết**: số ms mỗi khung).

use crate::render::draw_list::SpriteKey;
use crate::tree::{Widget, WidgetFlags, WidgetState};
use crate::widgets::registry::is_button_class;

/// Thông số vẽ một ảnh tĩnh.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageSpec {
    /// Khoá sprite (băm đường dẫn GBK + chỉ số khung).
    pub key: SpriteKey,
    /// `Strentch=1` — kéo giãn theo khung.
    pub stretch: bool,
    /// Multiplicative RGBA tint (`Trans=0/1` => opaque `255`, `Trans in 2..=255` or `Alpha` => `a`).
    pub tint: [u8; 4],
    /// `Penetrable=1` — nhận click xuyên qua.
    pub penetrable: bool,
    /// `Trans != 0` — enables pixel-alpha hit-testing (`KWndImage::PtInWindow`).
    pub trans: bool,
}

/// Một khung trong chuỗi hoạt hình.
#[derive(Debug, Clone, PartialEq)]
pub struct MovingImageSpec {
    /// Các khung theo thứ tự (`_Image00..`), bỏ qua mục rỗng.
    pub frames: Vec<SpriteKey>,
    /// Thời gian mỗi khung (ms) — từ `_ImageSpeed`, mặc định 100 ms.
    pub speed_ms: u32,
    /// Lệch vẽ so với khung (`_OffsetX`/`_OffsetY`).
    pub offset: (i32, i32),
    /// Kéo giãn theo khung.
    pub stretch: bool,
}

pub fn clamp_frame(value: i32) -> u16 {
    value.clamp(0, u16::MAX as i32) as u16
}

/// Chọn chỉ số khung theo trạng thái hiện tại của widget.
pub fn frame_for_state(widget: &Widget) -> u16 {
    let class = &widget.class;
    let disabled =
        widget.flags.contains(WidgetFlags::DISABLED) || widget.state == WidgetState::Disabled;

    if is_button_class(class) {
        let checked = widget.flags.contains(crate::tree::WidgetFlags::CHECKED);
        if disabled {
            return widget
                .props
                .get_i32("DisableFrame")
                .filter(|frame| *frame >= 0)
                .map(clamp_frame)
                .or_else(|| widget.props.get_i32("Up").map(clamp_frame))
                .or_else(|| widget.props.get_i32("Frame").map(clamp_frame))
                .unwrap_or(0);
        }
        if widget.state == WidgetState::Pressed {
            // Ưu tiên `Down`, rồi `OverFrame` (đặc tả Task-10-06 §2.1).
            if let Some(frame) = widget
                .props
                .get_i32("Down")
                .or_else(|| widget.props.get_i32("OverFrame"))
            {
                return clamp_frame(frame);
            }
        }
        if widget.state == WidgetState::Hover {
            // Nút đã chọn + hover ⇒ `CheckOver` (57 mẫu) nếu có.
            let frame = if checked {
                widget
                    .props
                    .get_i32("CheckOver")
                    .filter(|frame| *frame >= 0)
                    .or_else(|| widget.props.get_i32("Over"))
                    .or_else(|| widget.props.get_i32("OverFrame"))
            } else {
                widget
                    .props
                    .get_i32("Over")
                    .or_else(|| widget.props.get_i32("OverFrame"))
            };
            if let Some(frame) = frame {
                return clamp_frame(frame);
            }
        }
        if checked && widget.props.get_bool("CheckBox").unwrap_or(false) {
            if let Some(frame) = widget
                .props
                .get_i32("Down")
                .or_else(|| widget.props.get_i32("CheckOver"))
                .filter(|frame| *frame >= 0)
            {
                return clamp_frame(frame);
            }
        }
        if let Some(frame) = widget.props.get_i32("Up") {
            return clamp_frame(frame);
        }
    }

    widget.props.get_i32("Frame").map(clamp_frame).unwrap_or(0)
}

/// Multiplicative RGBA tint matching `KWndImage::Init`/`PaintWindow` (`z_unpacked.exe` `0x00690f14..0x00690f87`):
/// `Trans=0` and `Trans=1` remain opaque `[255, 255, 255, 255]`; `Trans` in `2..=255` or explicit `Alpha` sets alpha.
/// See `docs/evidence/parity-audit-ui-screens-and-widgets.md` Addendum (2026-12-15).
pub fn tint_of(widget: &Widget) -> [u8; 4] {
    let alpha = if let Some(a) = widget.props.get_i32("Alpha") {
        a.clamp(0, 255) as u8
    } else if let Some(trans) = widget.props.get_i32("Trans") {
        if (2..=255).contains(&trans) {
            trans as u8
        } else {
            255
        }
    } else {
        255
    };
    [255, 255, 255, alpha]
}

/// Đọc cờ co giãn — `KWndImage::Init` đọc `"Stretch"` trước rồi tới `"Strentch"`
/// (`z_unpacked.exe` `VA 0x00690f70..0x00690fb0`), mặc định `false` như constructor
/// `KWndImage` (`[esi+0x18c] = 0`).
pub fn stretch_of(widget: &Widget) -> bool {
    widget
        .props
        .get_bool("Stretch")
        .or_else(|| widget.props.get_bool("Strentch"))
        .unwrap_or(false)
}

/// Thông số vẽ ảnh tĩnh, `None` nếu widget không có `Image` hoặc là lớp không vẽ ảnh.
pub fn image_spec(widget: &Widget) -> Option<ImageSpec> {
    let path = widget.image_path()?;
    if path.is_empty() {
        return None;
    }
    let frame = if matches!(widget.class, crate::layout::WndClass::WndValueImage) {
        widget
            .props
            .get_i32("Value")
            .or_else(|| widget.props.get_i32("Frame"))
            .map(clamp_frame)
            .unwrap_or(frame_for_state(widget))
    } else {
        frame_for_state(widget)
    };
    Some(ImageSpec {
        key: SpriteKey::from_path_bytes(path, frame),
        stretch: stretch_of(widget),
        tint: tint_of(widget),
        penetrable: widget.flags.contains(WidgetFlags::PENETRABLE),
        trans: widget.props.get_i32("Trans").unwrap_or(0) != 0,
    })
}

/// Thông số hoạt hình của `WndMovingImage` / section có `_ImageNN`.
///
/// Thứ tự khung theo số trong tên khoá (`_Image00`, `_Image01`, …). Mục rỗng bị bỏ
/// qua (dữ liệu thật có `_Image00=`).
pub fn moving_image_spec(widget: &Widget) -> Option<MovingImageSpec> {
    if !widget.props.has_moving_image() {
        return None;
    }
    let mut frames: Vec<(u32, SpriteKey)> = Vec::new();
    for entry in widget.props.iter() {
        let Some(index) = crate::layout::model::parse_moving_image_index(&entry.key) else {
            continue;
        };
        let bytes = entry.value.as_bytes();
        if bytes.is_empty() {
            continue;
        }
        frames.push((index, SpriteKey::from_path_bytes(bytes, 0)));
    }
    if frames.is_empty() {
        return None;
    }
    frames.sort_by_key(|(index, _)| *index);

    let speed_ms = widget
        .props
        .get_i32("_ImageSpeed")
        .filter(|speed| *speed > 0)
        .map(|speed| speed as u32)
        .unwrap_or(100);
    let offset = (
        widget.props.get_i32("_OffsetX").unwrap_or(0),
        widget.props.get_i32("_OffsetY").unwrap_or(0),
    );

    Some(MovingImageSpec {
        frames: frames.into_iter().map(|(_, key)| key).collect(),
        speed_ms,
        offset,
        stretch: stretch_of(widget),
    })
}

/// Khung hiện tại của chuỗi hoạt hình tại thời điểm `elapsed_ms`.
pub fn moving_frame_at(spec: &MovingImageSpec, elapsed_ms: u32) -> Option<SpriteKey> {
    if spec.frames.is_empty() {
        return None;
    }
    let speed = spec.speed_ms.max(1);
    let index = (elapsed_ms / speed) as usize % spec.frames.len();
    spec.frames.get(index).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::RectI;
    use crate::layout::RawValue;
    use crate::layout::{PropertyBag, WndClass};
    use crate::tree::Widget;

    fn widget(class: WndClass, pairs: &[(&str, &str)]) -> Widget {
        let mut props = PropertyBag::new();
        for (key, value) in pairs {
            props.insert(*key, RawValue::raw(value.as_bytes().to_vec()));
        }
        let mut widget = Widget::new("W", class, 0, RectI::new(0, 0, 10, 10), props);
        widget.flags = WidgetFlags::INTERACTIVE;
        widget
    }

    #[test]
    fn image_spec_requires_path() {
        assert!(image_spec(&widget(WndClass::WndImage, &[])).is_none());
        assert!(image_spec(&widget(WndClass::WndImage, &[("Image", "")])).is_none());
        let spec = image_spec(&widget(
            WndClass::WndImage,
            &[("Image", "a.spr"), ("Strentch", "1")],
        ))
        .unwrap();
        assert!(spec.stretch);
        assert_eq!(spec.tint, [255, 255, 255, 255]);
        assert!(!spec.penetrable);
    }

    #[test]
    fn image_effect_reports_penetrable() {
        let mut w = widget(WndClass::WndImageEffect, &[("Image", "fx.spr")]);
        w.flags.insert(WidgetFlags::PENETRABLE);
        assert!(image_spec(&w).unwrap().penetrable);
    }

    #[test]
    fn button_frames_follow_state_and_disable_rule() {
        let mut w = widget(
            WndClass::WndButton,
            &[
                ("Image", "b.spr"),
                ("Up", "0"),
                ("Down", "1"),
                ("Over", "2"),
                ("DisableFrame", "-1"),
            ],
        );
        assert_eq!(frame_for_state(&w), 0);
        w.state = WidgetState::Hover;
        assert_eq!(frame_for_state(&w), 2);
        w.state = WidgetState::Pressed;
        assert_eq!(frame_for_state(&w), 1);
        w.flags.insert(WidgetFlags::DISABLED);
        assert_eq!(frame_for_state(&w), 0, "DisableFrame=-1 ⇒ quay về Up");

        let mut w2 = widget(
            WndClass::WndButton,
            &[("Image", "b.spr"), ("Up", "0"), ("DisableFrame", "4")],
        );
        w2.flags.insert(WidgetFlags::DISABLED);
        assert_eq!(frame_for_state(&w2), 4);

        let mut cb = widget(
            WndClass::WndButton,
            &[
                ("Image", "cb.spr"),
                ("CheckBox", "1"),
                ("Up", "0"),
                ("Down", "1"),
            ],
        );
        assert_eq!(frame_for_state(&cb), 0);
        cb.flags.insert(WidgetFlags::CHECKED);
        assert_eq!(frame_for_state(&cb), 1);
    }

    #[test]
    fn moving_image_collects_sorted_non_empty_frames() {
        let w = widget(
            WndClass::WndMovingImage,
            &[
                ("_Image00", ""),
                ("_Image02", "c.spr"),
                ("_Image01", "b.spr"),
                ("_ImageSpeed", "5"),
                ("_OffsetX", "0"),
                ("_OffsetY", "75"),
                ("_Image10", "d.spr"),
            ],
        );
        let spec = moving_image_spec(&w).unwrap();
        assert_eq!(spec.frames.len(), 3, "_Image00 rỗng bị bỏ");
        assert_eq!(
            spec.frames,
            vec![
                SpriteKey::from_path("b.spr", 0),
                SpriteKey::from_path("c.spr", 0),
                SpriteKey::from_path("d.spr", 0),
            ]
        );
        assert_eq!(spec.speed_ms, 5);
        assert_eq!(spec.offset, (0, 75));
    }

    #[test]
    fn moving_frame_wraps_by_speed() {
        let w = widget(
            WndClass::WndMovingImage,
            &[
                ("_Image01", "a.spr"),
                ("_Image02", "b.spr"),
                ("_ImageSpeed", "10"),
            ],
        );
        let spec = moving_image_spec(&w).unwrap();
        assert_eq!(
            moving_frame_at(&spec, 0),
            Some(SpriteKey::from_path("a.spr", 0))
        );
        assert_eq!(
            moving_frame_at(&spec, 9),
            Some(SpriteKey::from_path("a.spr", 0))
        );
        assert_eq!(
            moving_frame_at(&spec, 10),
            Some(SpriteKey::from_path("b.spr", 0))
        );
        assert_eq!(
            moving_frame_at(&spec, 20),
            Some(SpriteKey::from_path("a.spr", 0))
        );
    }

    #[test]
    fn moving_image_defaults_and_empty() {
        assert!(moving_image_spec(&widget(WndClass::WndMovingImage, &[])).is_none());
        let w = widget(WndClass::WndMovingImage, &[("_Image01", "a.spr")]);
        let spec = moving_image_spec(&w).unwrap();
        assert_eq!(spec.speed_ms, 100, "mặc định 100 ms");
        assert_eq!(spec.offset, (0, 0));
    }

    #[test]
    fn moving_image_cache_tracks_insert_and_clear() {
        let mut w = widget(
            WndClass::WndImage,
            &[("Image", "static.spr"), ("_ImageSpeed", "50")],
        );
        assert!(!w.props.has_moving_image());
        assert!(moving_image_spec(&w).is_none());

        w.props
            .insert("_IMAGE02", RawValue::raw(b"frame2.spr".to_vec()));
        assert!(w.props.has_moving_image());
        let spec = moving_image_spec(&w).expect("mixed-case _IMAGE02 must activate moving spec");
        assert_eq!(spec.frames, vec![SpriteKey::from_path("frame2.spr", 0)]);
        assert_eq!(spec.speed_ms, 50);

        w.props.insert("_Image02", RawValue::raw(Vec::new()));
        assert!(!w.props.has_moving_image());
        assert!(moving_image_spec(&w).is_none());
    }
}
