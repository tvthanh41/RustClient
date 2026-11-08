//! `WndObjectMatrix` / `WndRoomMatrix` — lưới ô chứa vật phẩm.
//!
//! Dữ liệu thật (18 `WndObjectMatrix`, 1 `WndRoomMatrix`) chỉ khai báo
//! `HUnits`, `VUnits`, `UnitBorder`, `HaveBgColor`, `Moveable` — **không** có kích
//! thước từng ô, nên kích thước ô suy ra từ khung matrix:
//!
//! ```text
//! cell_w = (width  - UnitBorder * (HUnits - 1)) / HUnits
//! cell_h = (height - UnitBorder * (VUnits - 1)) / VUnits
//! ```
//!
//! `HaveBgColor=200,200,200` (30 mẫu) hoặc `0` (không nền).

use crate::geometry::{PointI, RectI};
use crate::tree::Widget;

/// Thông số lưới ô.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixSpec {
    /// Số cột (`HUnits`).
    pub h_units: u16,
    /// Số hàng (`VUnits`).
    pub v_units: u16,
    /// Khoảng cách giữa các ô (`UnitBorder`, thường 3 hoặc 2).
    pub unit_border: i32,
    /// Màu nền ô (`HaveBgColor`); `None` nếu `0`.
    pub background: Option<[u8; 3]>,
    /// Kéo được vật phẩm (`Moveable`).
    pub moveable: bool,
    /// Ảnh khoá ô (`LockImg`, `WndRoomMatrix`).
    pub lock_image: Option<std::sync::Arc<str>>,
}

/// Đọc thông số lưới; `None` nếu không phải lớp matrix.
pub fn matrix_spec(widget: &Widget) -> Option<MatrixSpec> {
    use crate::layout::WndClass;
    if !matches!(
        widget.class,
        WndClass::WndObjectMatrix | WndClass::WndRoomMatrix
    ) {
        return None;
    }
    Some(MatrixSpec {
        h_units: widget
            .props
            .get_i32("HUnits")
            .map(|value| value.clamp(0, u16::MAX as i32) as u16)
            .unwrap_or(0),
        v_units: widget
            .props
            .get_i32("VUnits")
            .map(|value| value.clamp(0, u16::MAX as i32) as u16)
            .unwrap_or(0),
        unit_border: widget.props.get_i32("UnitBorder").unwrap_or(0).max(0),
        background: widget
            .props
            .get_color("HaveBgColor")
            .filter(|color| *color != [0, 0, 0]),
        moveable: widget.props.get_bool("Moveable").unwrap_or(false),
        lock_image: widget
            .props
            .get_text("LockImg")
            .filter(|text| !text.trim().is_empty())
            .map(|text| std::sync::Arc::from(text.as_ref())),
    })
}

/// Hình học lưới: khung + số ô + khoảng cách.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatrixGeometry {
    /// Khung tuyệt đối của matrix.
    pub rect: RectI,
    /// Số cột.
    pub h_units: u16,
    /// Số hàng.
    pub v_units: u16,
    /// Khoảng cách giữa các ô.
    pub unit_border: i32,
}

impl MatrixGeometry {
    /// Tạo hình học; trả `None` nếu số ô không hợp lệ (`HUnits`/`VUnits` = 0).
    pub fn new(rect: RectI, spec: &MatrixSpec) -> Option<Self> {
        if spec.h_units == 0 || spec.v_units == 0 || rect.width <= 0 || rect.height <= 0 {
            return None;
        }
        Some(Self {
            rect,
            h_units: spec.h_units,
            v_units: spec.v_units,
            unit_border: spec.unit_border,
        })
    }

    /// Kích thước một ô `(w, h)`.
    pub fn cell_size(&self) -> (i32, i32) {
        let gaps_x = self.unit_border * (self.h_units as i32 - 1);
        let gaps_y = self.unit_border * (self.v_units as i32 - 1);
        (
            ((self.rect.width - gaps_x) / self.h_units as i32).max(1),
            ((self.rect.height - gaps_y) / self.v_units as i32).max(1),
        )
    }

    /// Khung của ô `(col, row)`.
    pub fn slot_rect(&self, col: u16, row: u16) -> Option<RectI> {
        if col >= self.h_units || row >= self.v_units {
            return None;
        }
        let (cell_w, cell_h) = self.cell_size();
        let x = self.rect.x + col as i32 * (cell_w + self.unit_border);
        let y = self.rect.y + row as i32 * (cell_h + self.unit_border);
        Some(RectI::new(x, y, cell_w, cell_h))
    }

    /// Ô tại toạ độ màn hình (đã tính khoảng cách giữa các ô).
    pub fn slot_at(&self, point: PointI) -> Option<(u16, u16)> {
        if !self.rect.contains(point) {
            return None;
        }
        let (cell_w, cell_h) = self.cell_size();
        let stride_x = cell_w + self.unit_border;
        let stride_y = cell_h + self.unit_border;

        let dx = point.x - self.rect.x;
        let dy = point.y - self.rect.y;
        let col = (dx / stride_x) as u16;
        let row = (dy / stride_y) as u16;
        if col >= self.h_units || row >= self.v_units {
            return None;
        }
        // Điểm rơi vào khe giữa hai ô ⇒ không thuộc ô nào. Riêng ô **cuối** được nới
        // tới mép phải/dưới để phần dư do chia nguyên không tạo "khe ma".
        let in_gap_x = dx % stride_x > cell_w && col + 1 < self.h_units;
        let in_gap_y = dy % stride_y > cell_h && row + 1 < self.v_units;
        if in_gap_x || in_gap_y {
            return None;
        }
        Some((col, row))
    }

    /// Tổng số ô.
    pub fn slot_count(&self) -> usize {
        self.h_units as usize * self.v_units as usize
    }
}

/// Một ô cần vẽ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatrixCell {
    /// Cột.
    pub col: u16,
    /// Hàng.
    pub row: u16,
    /// Khung ô.
    pub rect: RectI,
}

/// Sinh danh sách ô để vẽ nền/viền.
pub fn matrix_cells(geometry: &MatrixGeometry) -> Vec<MatrixCell> {
    let mut cells = Vec::with_capacity(geometry.slot_count());
    for row in 0..geometry.v_units {
        for col in 0..geometry.h_units {
            if let Some(rect) = geometry.slot_rect(col, row) {
                cells.push(MatrixCell { col, row, rect });
            }
        }
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{PropertyBag, RawValue, WndClass};

    fn matrix(pairs: &[(&str, &str)]) -> Widget {
        let mut props = PropertyBag::new();
        for (key, value) in pairs {
            props.insert(*key, RawValue::text(value.to_string()));
        }
        let mut widget = Widget::new(
            "M",
            WndClass::WndObjectMatrix,
            0,
            RectI::new(0, 0, 100, 100),
            props,
        );
        widget.absolute = RectI::new(0, 0, 100, 100);
        widget
    }

    fn geometry(width: i32, height: i32, h: u16, v: u16, border: i32) -> MatrixGeometry {
        let spec = MatrixSpec {
            h_units: h,
            v_units: v,
            unit_border: border,
            background: None,
            moveable: true,
            lock_image: None,
        };
        MatrixGeometry::new(RectI::new(0, 0, width, height), &spec).unwrap()
    }

    /// `(W, H, HUnits, VUnits, border)` + 4 điểm thử.
    type SlotCase = (
        (i32, i32, u16, u16, i32),
        [(i32, i32, Option<(u16, u16)>); 4],
    );

    #[test]
    fn slot_at_matches_grid_math() {
        // (W, H, HUnits, VUnits, border) → ô tại các toạ độ
        let cases: [SlotCase; 5] = [
            (
                (100, 100, 10, 10, 0),
                [
                    (0, 0, Some((0, 0))),
                    (15, 25, Some((1, 2))),
                    (99, 99, Some((9, 9))),
                    (100, 0, None),
                ],
            ),
            (
                (100, 100, 2, 2, 3),
                [
                    (0, 0, Some((0, 0))),
                    (52, 0, Some((1, 0))),
                    (48, 0, Some((0, 0))),
                    (50, 50, None),
                ],
            ),
            (
                (60, 30, 3, 1, 2),
                [
                    (0, 0, Some((0, 0))),
                    (20, 0, Some((1, 0))),
                    (40, 0, Some((2, 0))),
                    (21, 5, Some((1, 0))),
                ],
            ),
            (
                (50, 50, 1, 1, 5),
                [
                    (0, 0, Some((0, 0))),
                    (49, 49, Some((0, 0))),
                    (50, 0, None),
                    (0, 50, None),
                ],
            ),
            (
                (120, 60, 6, 3, 3),
                [
                    (0, 0, Some((0, 0))),
                    (60, 30, Some((3, 1))),
                    (119, 59, Some((5, 2))),
                    (-1, 0, None),
                ],
            ),
        ];

        for ((w, h, hu, vu, border), points) in cases {
            let geo = geometry(w, h, hu, vu, border);
            for (x, y, expected) in points {
                assert_eq!(
                    geo.slot_at(PointI::new(x, y)),
                    expected,
                    "W={w} H={h} {hu}×{vu} border={border} tại ({x},{y})"
                );
            }
        }
    }

    #[test]
    fn slot_rect_round_trips_with_slot_at() {
        for (hu, vu, border) in [(4u16, 3u16, 3i32), (6, 4, 2), (1, 1, 0), (12, 7, 3)] {
            let geo = geometry(200, 150, hu, vu, border);
            for row in 0..vu {
                for col in 0..hu {
                    let rect = geo.slot_rect(col, row).unwrap();
                    let center = PointI::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
                    assert_eq!(
                        geo.slot_at(center),
                        Some((col, row)),
                        "{hu}×{vu} border={border} ô ({col},{row})"
                    );
                }
            }
        }
    }

    #[test]
    fn invalid_units_disable_geometry() {
        for (h, v) in [(0u16, 5u16), (5, 0), (0, 0)] {
            let spec = MatrixSpec {
                h_units: h,
                v_units: v,
                unit_border: 3,
                background: None,
                moveable: false,
                lock_image: None,
            };
            assert!(MatrixGeometry::new(RectI::new(0, 0, 100, 100), &spec).is_none());
        }
    }

    #[test]
    fn spec_reads_real_properties() {
        let widget = matrix(&[
            ("HUnits", "12"),
            ("VUnits", "4"),
            ("UnitBorder", "3"),
            ("HaveBgColor", "200,200,200"),
            ("Moveable", "1"),
        ]);
        let spec = matrix_spec(&widget).unwrap();
        assert_eq!(spec.h_units, 12);
        assert_eq!(spec.v_units, 4);
        assert_eq!(spec.unit_border, 3);
        assert_eq!(spec.background, Some([200, 200, 200]));
        assert!(spec.moveable);

        let no_bg = matrix(&[("HaveBgColor", "0")]);
        assert_eq!(matrix_spec(&no_bg).unwrap().background, None);
    }

    #[test]
    fn cells_cover_all_slots() {
        let geo = geometry(120, 80, 4, 2, 3);
        let cells = matrix_cells(&geo);
        assert_eq!(cells.len(), 8);
        assert_eq!(cells[0].rect, geo.slot_rect(0, 0).unwrap());
    }
}
