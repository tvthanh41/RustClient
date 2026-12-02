use jx2_ui::render::append_solid_box;
use jx2_ui::render::screen_style::{append_panel, root_art_index, HEADER, INSET};
use jx2_ui::widgets::button::{visual_state, ButtonVisual};
use jx2_ui::widgets::registry::is_button_class;
use jx2_ui::{DrawList, OpenScreen, RectI, SpriteKey, Widget, WidgetFlags, WndClass};

use crate::role_select::panel_clip_rect;

pub(crate) use jx2_ui::render::screen_style::{push_fill, ACCENT, PANEL_EDGE};

pub(crate) fn prepend_screen_chrome(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    primary_button: &str,
) -> Option<(RectI, RectI)> {
    let (root, panel_clip) = panel_clip_rect(screen, viewport)?;
    let root_art = root_art_index(part, screen.root);
    let mut chrome = DrawList::default();
    if root_art.is_none() {
        append_panel(&mut chrome, screen.root, root, panel_clip);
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
            (INSET, if focused { ACCENT } else { PANEL_EDGE })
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
