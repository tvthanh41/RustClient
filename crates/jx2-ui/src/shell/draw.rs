use crate::render::draw_list::{
    append_edit_overlay, append_matrix_cells, append_open_popups, append_scroll_thumb,
    append_tooltip, build_draw_list_at, DrawList,
};
use crate::tree::WidgetId;
use crate::widgets::edit::{FixedMetrics, TextMetrics};
use crate::widgets::rich_text::link_tooltip_text;
use crate::widgets::scroll::thumb_button;
use crate::widgets::tooltip::{measure_tooltip_size, place_tooltip, tip_text};

use super::{tooltip_context, DawnUiShell, OpenScreen, ScreenId, DEFAULT_CHAR_WIDTH};

impl DawnUiShell {
    /// Dựng draw list của **mọi** màn hình theo z-order (đáy → đỉnh), kèm lớp phủ ô
    /// nhập và hộp tooltip trên cùng.
    ///
    /// Dùng thước đo mặc định — xem [`Self::draw_list_with`].
    pub fn draw_list(&self, now_ms: u32) -> DrawList {
        self.draw_list_with(
            now_ms,
            &FixedMetrics {
                per_char: DEFAULT_CHAR_WIDTH,
            },
        )
    }

    /// Như [`Self::draw_list`] nhưng đo chữ cho caret/tooltip bằng `metrics`.
    ///
    /// Vẽ **mọi** màn hình theo z-order (đáy → đỉnh), mỗi màn hình kèm lưới ô, thumb
    /// cuộn và lớp phủ ô nhập của chính nó; hộp tooltip nằm trên cùng và được đo bằng
    /// `metrics` (bóc thẻ rich-text trước khi đo).
    pub fn draw_list_with(&self, now_ms: u32, metrics: &dyn TextMetrics) -> DrawList {
        self.draw_list_with_overlays(now_ms, metrics, |_, _| {})
    }

    pub fn draw_list_with_overlays(
        &self,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        mut overlay: impl FnMut(&OpenScreen, &mut DrawList),
    ) -> DrawList {
        let viewport = self.viewport_rect();
        let mut list = DrawList::default();
        for screen in &self.screens {
            let mut part = build_draw_list_at(&screen.tree, now_ms);
            for widget in screen.tree.arena().iter() {
                // Lưới ô vật phẩm: nền + viền từng ô.
                if let Some(spec) = crate::widgets::object_matrix::matrix_spec(widget) {
                    if let Some(geometry) =
                        crate::widgets::object_matrix::MatrixGeometry::new(widget.absolute, &spec)
                    {
                        let cells = crate::widgets::object_matrix::matrix_cells(&geometry);
                        append_matrix_cells(
                            &mut part,
                            widget.id,
                            &cells,
                            spec.background,
                            [16, 34, 48, 255],
                            widget.clip,
                        );
                    }
                }
            }
            // Con chạy: nút `<bar>_Btn` là widget thật trên cây (đã được
            // `ScrollInteraction::sync_tree` đặt đúng rãnh) ⇒ nó tự vẽ ở lượt duyệt cây,
            // **kể cả khi thanh không cuộn được** (RE `SetValueRange` chỉ ẩn khi phạm vi
            // rỗng). Chỉ vẽ khối `SOLID` dự phòng cho thanh **không** có nút thật.
            for widget in screen.tree.arena().iter() {
                let Some(model) = screen.scrolls.model(widget.id) else {
                    continue;
                };
                if !model.is_active() || thumb_button(&screen.tree, widget.id).is_some() {
                    continue;
                }
                append_scroll_thumb(
                    &mut part,
                    widget.id,
                    widget.absolute,
                    model.axis,
                    model.thumb_range(),
                    [220, 220, 220, 255],
                    widget.clip,
                );
            }
            // Lớp phủ ô nhập (caret + vùng chọn) của màn hình này.
            if let Some(id) = screen.edits.focused() {
                if let Some(overlay) = screen.edits.overlay(&screen.tree, now_ms, metrics) {
                    append_edit_overlay(&mut part, id, &overlay);
                }
            }
            overlay(screen, &mut part);
            append_open_popups(&screen.tree, viewport, &mut part);
            list.extend(part);
        }

        // Tooltip trên đỉnh mọi màn hình.
        if let Some((screen_id, widget_id)) = self.tooltips.visible(now_ms) {
            if let Some(screen) = self.screens.iter().find(|screen| screen.id == screen_id) {
                if let Some(widget) = screen.tree.widget(widget_id) {
                    let cursor = self.last_cursor.unwrap_or_default();
                    let ctx = tooltip_context(screen, widget_id, cursor);
                    let tip = self
                        .dynamic_tip
                        .as_ref()
                        .and_then(|resolver| resolver(screen, widget_id, ctx))
                        .filter(|text| !text.trim().is_empty())
                        .map(std::sync::Arc::<str>::from)
                        .or_else(|| tip_text(widget))
                        .or_else(|| {
                            screen
                                .hovered_rich_link()
                                .filter(|(id, _, _)| *id == widget_id)
                                .map(|(_, _, target)| {
                                    std::sync::Arc::<str>::from(link_tooltip_text(target))
                                })
                        });
                    if let Some(tip) = tip {
                        // Đo bằng **đúng** `metrics` như doc comment của hàm này cam kết,
                        // và bóc thẻ rich-text trước khi đo (B6).
                        let font = widget
                            .props
                            .get_i32("Font")
                            .map(|value| value.clamp(1, 200) as u16)
                            .unwrap_or(12);
                        let (width, height) = measure_tooltip_size(&tip, font, metrics);
                        let rect = place_tooltip(cursor, (width, height), viewport);
                        append_tooltip(&mut list, widget_id, rect, tip, font, [235, 235, 235]);
                    }
                }
            }
        }
        list
    }

    /// Widget (và màn hình chứa nó) cần hiện tooltip tại thời điểm `now_ms`.
    pub fn hovered_tip(&self, now_ms: u32) -> Option<(ScreenId, WidgetId)> {
        self.tooltips.visible(now_ms)
    }
}
