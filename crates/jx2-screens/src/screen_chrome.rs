use jx2_ui::render::append_solid_box;
use jx2_ui::widgets::button::{visual_state, ButtonVisual};
use jx2_ui::widgets::registry::is_button_class;
use jx2_ui::{
    DrawItem, DrawList, OpenScreen, RectI, SpriteKey, UiQuad, Widget, WidgetFlags, WidgetId,
    WndClass,
};

use crate::role_select::panel_clip_rect;

pub(crate) const PANEL_EDGE: [u8; 4] = [47, 67, 87, 255];
pub(crate) const ACCENT: [u8; 4] = [112, 225, 198, 255];
const PANEL: [u8; 4] = [16, 24, 37, 255];
const HEADER: [u8; 4] = [29, 42, 59, 255];
const FIELD: [u8; 4] = [9, 16, 27, 255];

pub(crate) fn prepend_screen_chrome(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    primary_button: &str,
) -> Option<(RectI, RectI)> {
    let (root, panel_clip) = panel_clip_rect(screen, viewport)?;
    let root_art = part.items.iter().position(|item| {
        matches!(item, DrawItem::Quad(quad) if quad.widget == screen.root && quad.key != SpriteKey::SOLID)
    });
    let mut chrome = DrawList::default();
    if root_art.is_none() {
        append_solid_box(
            &mut chrome,
            screen.root,
            root,
            PANEL,
            PANEL_EDGE,
            panel_clip,
        );
        let header = RectI::new(
            root.x + 1,
            root.y + 1,
            root.width - 2,
            (root.height - 2).min(36),
        );
        push_fill(&mut chrome, screen.root, header, HEADER, panel_clip);
        let accent = RectI::new(root.x + 1, root.y + 1, 3, header.height);
        push_fill(
            &mut chrome,
            screen.root,
            accent,
            ACCENT,
            panel_clip.intersect(&header),
        );
    }

    for widget in screen.tree.arena().iter() {
        let edit = widget.class == WndClass::WndEdit;
        if !edit && !is_button_class(&widget.class) {
            continue;
        }
        let clip = widget
            .absolute
            .intersect(&widget.clip)
            .intersect(&panel_clip);
        if clip.is_empty() || !visible(screen, widget) {
            continue;
        }
        if part
            .quads()
            .any(|quad| quad.widget == widget.id && quad.key != SpriteKey::SOLID)
        {
            continue;
        }

        let (fill, edge) = if edit {
            let focused = screen.edits().focused() == Some(widget.id);
            (FIELD, if focused { ACCENT } else { PANEL_EDGE })
        } else {
            button_colors(visual_state(widget), widget.name.as_ref() == primary_button)
        };
        append_solid_box(&mut chrome, widget.id, widget.absolute, fill, edge, clip);
    }

    let insert_at = root_art.map_or(0, |index| index + 1);
    part.items.splice(insert_at..insert_at, chrome.items);
    part.stats.quads += chrome.stats.quads;
    Some((root, panel_clip))
}

fn visible(screen: &OpenScreen, widget: &Widget) -> bool {
    std::iter::successors(Some(widget), |widget| {
        widget.parent.and_then(|id| screen.tree.widget(id))
    })
    .all(|widget| !widget.flags.contains(WidgetFlags::HIDDEN))
}

fn button_colors(state: ButtonVisual, primary: bool) -> ([u8; 4], [u8; 4]) {
    match (state, primary) {
        (ButtonVisual::Disabled, _) => ([22, 31, 44, 255], PANEL_EDGE),
        (ButtonVisual::Pressed, _) => ([27, 65, 66, 255], ACCENT),
        (ButtonVisual::Hover, true) => ([39, 104, 96, 255], ACCENT),
        (ButtonVisual::Hover, false) => ([43, 63, 83, 255], ACCENT),
        (ButtonVisual::Normal, true) => ([28, 78, 75, 255], [81, 167, 151, 255]),
        (ButtonVisual::Normal, false) => (HEADER, PANEL_EDGE),
    }
}

pub(crate) fn push_fill(
    part: &mut DrawList,
    widget: WidgetId,
    dst: RectI,
    tint: [u8; 4],
    scissor: RectI,
) {
    if dst.is_empty() || scissor.is_empty() {
        return;
    }
    part.items.push(DrawItem::Quad(UiQuad {
        widget,
        key: SpriteKey::SOLID,
        dst,
        tint,
        scissor,
        stretch: true,
        src: None,
    }));
    part.stats.quads += 1;
}
