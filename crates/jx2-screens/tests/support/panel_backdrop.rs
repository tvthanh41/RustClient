use jx2_screens::host::ScreenHost;
use jx2_ui::tree::Widget;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{DrawItem, DrawList, SpriteKey};

pub fn assert_panel_backdrop(
    host: &ScreenHost,
    now_ms: u32,
    metrics: &dyn TextMetrics,
    hash: u32,
    title: &str,
) {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|screen| screen.hash == hash)
        .expect("panel must be open");
    let root = screen.tree.widget(screen.root).unwrap();
    let title_widget = screen
        .tree
        .find("Title")
        .or_else(|| screen.tree.find("Heading"))
        .and_then(|id| screen.tree.widget(id))
        .expect("panel title widget");
    let draw = host.draw_list(now_ms, metrics);
    let title_index = draw
        .items
        .iter()
        .position(|item| {
            matches!(item, DrawItem::Text(text)
            if text.widget == title_widget.id && text.rect == title_widget.absolute
            && text.text.as_ref() == title)
        })
        .expect("panel title must be drawn");

    assert_solid_backdrop_before(&draw, root, title_index);
}

pub fn assert_solid_backdrop_before(draw: &DrawList, widget: &Widget, next_item: usize) {
    let clip = widget.absolute.intersect(&widget.clip);
    assert!(
        draw.items[..next_item]
            .iter()
            .any(|item| matches!(item, DrawItem::Quad(quad)
            if quad.widget == widget.id && quad.key == SpriteKey::SOLID
            && quad.dst == widget.absolute && quad.scissor == clip && quad.tint[3] == 255)),
        "expected an opaque backdrop for {} before draw item {next_item}",
        widget.name,
    );
}
