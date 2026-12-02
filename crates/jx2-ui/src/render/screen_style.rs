use crate::geometry::RectI;
use crate::render::{append_solid_box, DrawItem, DrawList, SpriteKey, UiQuad};
use crate::tree::WidgetId;

pub const PANEL: [u8; 4] = [16, 24, 37, 255];
pub const PANEL_EDGE: [u8; 4] = [47, 67, 87, 255];
pub const HEADER: [u8; 4] = [29, 42, 59, 255];
pub const INSET: [u8; 4] = [9, 16, 27, 255];
pub const ACCENT: [u8; 4] = [112, 225, 198, 255];

pub fn root_art_index(draw: &DrawList, root: WidgetId) -> Option<usize> {
    draw.items.iter().position(|item| {
        matches!(item, DrawItem::Quad(quad) if quad.widget == root && quad.key != SpriteKey::SOLID)
    })
}

pub fn append_panel(part: &mut DrawList, widget: WidgetId, rect: RectI, clip: RectI) {
    append_solid_box(part, widget, rect, PANEL, PANEL_EDGE, clip);
    let header = RectI::new(
        rect.x + 1,
        rect.y + 1,
        rect.width - 2,
        (rect.height - 2).min(36),
    );
    push_fill(part, widget, header, HEADER, clip);
    let accent = RectI::new(header.x, header.y, 3, header.height);
    push_fill(part, widget, accent, ACCENT, clip.intersect(&header));
}

pub fn push_fill(part: &mut DrawList, widget: WidgetId, dst: RectI, tint: [u8; 4], scissor: RectI) {
    push_sprite(part, widget, SpriteKey::SOLID, dst, tint, scissor);
}

pub fn push_sprite(
    part: &mut DrawList,
    widget: WidgetId,
    key: SpriteKey,
    dst: RectI,
    tint: [u8; 4],
    scissor: RectI,
) {
    if dst.is_empty() || scissor.is_empty() {
        return;
    }
    part.items.push(DrawItem::Quad(UiQuad {
        widget,
        key,
        dst,
        tint,
        scissor,
        stretch: true,
        src: None,
    }));
    part.stats.quads += 1;
}
