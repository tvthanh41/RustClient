use std::sync::Arc;

use jx2_app::{ActiveNpcDialogView, CommonInputView};
use jx2_ui::render::append_solid_box;
use jx2_ui::widgets::list::{list_spec, ListSpec};
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI,
    SpriteKey, UiTextCmd, WidgetFlags, WidgetId, WndClass,
};

use crate::host::trade::{ensure_button_idle_frame, set_text_prop, set_widget_visible};
use crate::minimap::{
    hide_widget, reparent_unlinked_to_root, set_widget_button, strip_missing_sprites,
};
use crate::role_select::{prepend_panel_and_edit_backgrounds, prepend_panel_background};

pub const NPC_MSG_SEL_HASH: u32 = 0x4A58_3528;
pub const NPC_TALK_INFO_HASH: u32 = 0x4A58_3529;
pub const GET_STRING_HASH: u32 = 0x4A58_352A;

pub const LEGACY_NPC_MSG_SEL_HASH: u32 = 0xd7a9_5ff2;
/// Cloned from `0x6c93_2e86` (`\ui\第三版\提示.ini`) so `LEGACY_PROMPT_HASH` stays
/// exclusively owned by F4 inventory sort confirmation.
pub const LEGACY_NPC_TALK_INFO_HASH: u32 = 0x6c93_2e88;
pub const LEGACY_GET_STRING_HASH: u32 = 0x951c_85d8;

pub(crate) const SCRIPT_GET_STRING_OK: &str = "NpcGetStringOk()";
pub(crate) const SCRIPT_GET_STRING_CANCEL: &str = "NpcGetStringCancel()";

pub const fn is_npc_msg_sel_hash(hash: u32) -> bool {
    matches!(hash, NPC_MSG_SEL_HASH | LEGACY_NPC_MSG_SEL_HASH)
}

pub const fn is_npc_talk_info_hash(hash: u32) -> bool {
    matches!(hash, NPC_TALK_INFO_HASH | LEGACY_NPC_TALK_INFO_HASH)
}

pub const fn is_get_string_hash(hash: u32) -> bool {
    matches!(hash, GET_STRING_HASH | LEGACY_GET_STRING_HASH)
}

/// Keeps an open `KUiMsgSel` (`WL_TOPMOST`, non-exclusive) above normal non-modal screens like F5
/// while never jumping above an open modal screen.
pub fn ensure_msg_sel_topmost(shell: &mut DawnUiShell) {
    if shell.has_modal() {
        return;
    }
    let Some(msg_sel_hash) = shell
        .screens()
        .iter()
        .find(|s| is_npc_msg_sel_hash(s.hash))
        .map(|s| s.hash)
    else {
        return;
    };
    if shell
        .screens()
        .last()
        .is_some_and(|s| s.hash == msg_sel_hash)
    {
        return;
    }
    let _ = shell.open(msg_sel_hash);
}

const NPC_MSG_SEL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=134\n\
Top=341\n\
Width=561\n\
Height=194\n\
\n\
[NpcPic]\n\
._WndType=WndImage\n\
._Parent=Main\n\
Left=12\n\
Top=14\n\
Width=80\n\
Height=100\n\
\n\
[InfoText_Big]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=104\n\
Top=14\n\
Width=440\n\
Height=64\n\
Font=12\n\
Color=255,255,255\n\
MultiLine=1\n\
$Text=\n\
\n\
[Spliter]\n\
._WndType=WndImage\n\
._Parent=Main\n\
Left=104\n\
Top=82\n\
Width=440\n\
Height=2\n\
\n\
[Select]\n\
._WndType=WndList\n\
._Parent=Main\n\
Left=104\n\
Top=90\n\
Width=440\n\
Height=92\n\
Font=12\n\
Color=255,255,255\n\
SelColor=255,255,0\n\
RowSpace=4\n";

const NPC_TALK_INFO_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=144\n\
Top=180\n\
Width=512\n\
Height=168\n\
\n\
[Info]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=24\n\
Top=24\n\
Width=464\n\
Height=120\n\
Font=12\n\
Color=255,255,255\n\
MultiLine=1\n\
HAlign=1\n\
VAlign=1\n\
$Text=\n";

const GET_STRING_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=333\n\
Top=248\n\
Width=134\n\
Height=104\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=8\n\
Top=8\n\
Width=118\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=\n\
\n\
[StringInput]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=8\n\
Top=34\n\
Width=118\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
MaxLen=32\n\
$Text=\n\
\n\
[OkBtn]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=8\n\
Top=68\n\
Width=54\n\
Height=24\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=OK\n\
\n\
[CancelBtn]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=72\n\
Top=68\n\
Width=54\n\
Height=24\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=Cancel\n";

pub fn npc_msg_sel_layout() -> LayoutDoc {
    parse_layout(NPC_MSG_SEL_INI, NPC_MSG_SEL_HASH)
}

pub fn npc_talk_info_layout() -> LayoutDoc {
    parse_layout(NPC_TALK_INFO_INI, NPC_TALK_INFO_HASH)
}

pub fn get_string_layout() -> LayoutDoc {
    parse_layout(GET_STRING_INI, GET_STRING_HASH)
}

pub fn prepare_legacy_msg_sel_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_NPC_MSG_SEL_HASH;
    reparent_unlinked_to_root(&mut doc, "Main");
    for sec in &mut doc.sections {
        if sec.name.eq_ignore_ascii_case("InfoText_Big") {
            sec.class = WndClass::WndText;
            sec.explicit.insert("._WndType", RawValue::text("WndText"));
        } else if sec.name.eq_ignore_ascii_case("Select")
            || sec.name.eq_ignore_ascii_case("Select_List")
        {
            sec.class = WndClass::WndList;
            sec.explicit.insert("._WndType", RawValue::text("WndList"));
        }
    }
    doc
}

pub fn prepare_legacy_npc_talk_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_NPC_TALK_INFO_HASH;
    reparent_unlinked_to_root(&mut doc, "Main");
    for sec in &mut doc.sections {
        if sec.name.eq_ignore_ascii_case("Info") {
            sec.class = WndClass::WndText;
            sec.explicit.insert("._WndType", RawValue::text("WndText"));
        }
    }
    doc
}

pub fn prepare_legacy_get_string_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_GET_STRING_HASH;
    reparent_unlinked_to_root(&mut doc, "Main");
    for sec in &mut doc.sections {
        if sec.name.eq_ignore_ascii_case("Title") {
            sec.class = WndClass::WndText;
            sec.explicit.insert("._WndType", RawValue::text("WndText"));
        } else if sec.name.eq_ignore_ascii_case("StringInput") {
            sec.class = WndClass::WndEdit;
            sec.explicit.insert("._WndType", RawValue::text("WndEdit"));
        }
    }
    doc
}

pub fn bind_legacy_npc_dialog_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    if is_npc_msg_sel_hash(screen.hash) {
        if let Some(w) = screen.tree.widget_mut(screen.root) {
            if w.class == WndClass::WndWindow
                && w.props.get_bytes("Image").is_some_and(|b| !b.is_empty())
            {
                w.class = WndClass::WndImage;
            }
            w.flags.remove(WidgetFlags::DUMMY);
        }
        if let Some(id) = screen.tree.find("InfoText_Big") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndText;
                w.flags
                    .remove(WidgetFlags::HIDDEN | WidgetFlags::DUMMY | WidgetFlags::INTERACTIVE);
                w.props.insert("MultiLine", RawValue::text("1"));
            }
        }
        let select_list_has_rect = screen
            .tree
            .find("Select_List")
            .and_then(|id| screen.tree.widget(id))
            .is_some_and(|w| w.local.width > 0 && w.local.height > 0);
        if let Some(id) = screen.tree.find("Select_List") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndList;
                w.flags.insert(WidgetFlags::INTERACTIVE);
                w.flags.remove(WidgetFlags::HIDDEN | WidgetFlags::DUMMY);
            }
        }
        if let Some(id) = screen.tree.find("Select") {
            let needs_fallback_rect = !select_list_has_rect
                && screen
                    .tree
                    .widget(id)
                    .is_some_and(|w| w.local.width <= 0 || w.local.height <= 0);
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndList;
                w.flags.insert(WidgetFlags::INTERACTIVE);
                w.flags.remove(WidgetFlags::HIDDEN | WidgetFlags::DUMMY);
            }
            if needs_fallback_rect {
                screen.tree.set_local_rect(id, RectI::new(110, 90, 400, 90));
            }
        }
        if let Some(id) = screen.tree.find("NpcPic") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndImage;
                w.flags.remove(WidgetFlags::DUMMY);
            }
        }
        strip_missing_sprites(screen, sprite_exists);
    } else if is_npc_talk_info_hash(screen.hash) {
        if let Some(w) = screen.tree.widget_mut(screen.root) {
            if w.class == WndClass::WndWindow
                && w.props.get_bytes("Image").is_some_and(|b| !b.is_empty())
            {
                w.class = WndClass::WndImage;
            }
            w.flags.remove(WidgetFlags::DUMMY);
            w.flags.insert(WidgetFlags::INTERACTIVE);
        }
        for hidden in ["NpcPic", "ImgHead", "FirstBtn", "SecondBtn"] {
            hide_widget(screen, hidden);
        }
        if let Some(id) = screen.tree.find("Info") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndText;
                w.flags
                    .remove(WidgetFlags::HIDDEN | WidgetFlags::DUMMY | WidgetFlags::INTERACTIVE);
                w.props.insert("MultiLine", RawValue::text("1"));
                w.props.insert("HAlign", RawValue::text("1"));
                w.props.insert("VAlign", RawValue::text("1"));
            }
        }
        strip_missing_sprites(screen, sprite_exists);
    } else if is_get_string_hash(screen.hash) {
        if let Some(w) = screen.tree.widget_mut(screen.root) {
            if w.class == WndClass::WndWindow
                && w.props.get_bytes("Image").is_some_and(|b| !b.is_empty())
            {
                w.class = WndClass::WndImage;
            }
            w.flags.remove(WidgetFlags::DUMMY);
        }
        if let Some(id) = screen.tree.find("Title") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndText;
                w.flags
                    .remove(WidgetFlags::HIDDEN | WidgetFlags::DUMMY | WidgetFlags::INTERACTIVE);
            }
        }
        if let Some(id) = screen.tree.find("StringInput") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndEdit;
                w.flags.insert(WidgetFlags::INTERACTIVE);
                w.flags.remove(WidgetFlags::HIDDEN | WidgetFlags::DUMMY);
            }
        }
        set_widget_button(screen, "OkBtn", Some(SCRIPT_GET_STRING_OK));
        ensure_button_idle_frame(screen, "OkBtn");
        set_widget_button(screen, "CancelBtn", Some(SCRIPT_GET_STRING_CANCEL));
        ensure_button_idle_frame(screen, "CancelBtn");
        for (btn, fallback) in [("OkBtn", "OK"), ("CancelBtn", "Cancel")] {
            if let Some(id) = screen.tree.find(btn) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    let empty = w
                        .props
                        .get_text("$Label")
                        .is_none_or(|s| s.trim().is_empty());
                    if empty {
                        w.props.insert("$Label", RawValue::text(fallback));
                    }
                }
            }
        }
        strip_missing_sprites(screen, sprite_exists);
    }
}

pub fn get_string_max_len(view: &CommonInputView) -> usize {
    match view {
        CommonInputView::StringPrompt { max_len, .. } => (*max_len).clamp(1, 255),
        CommonInputView::NumberPrompt {
            min_val, max_val, ..
        } => {
            let min_digits = min_val.to_string().len();
            let max_digits = max_val.to_string().len();
            min_digits.max(max_digits).clamp(1, 11)
        }
    }
}

pub fn sync_npc_dialog_widgets(
    shell: &mut DawnUiShell,
    dialog_view: Option<&ActiveNpcDialogView>,
    input_view: Option<&CommonInputView>,
    mut sprite_exists: impl FnMut(u32) -> bool,
) {
    for screen in shell.screens_mut() {
        if is_npc_msg_sel_hash(screen.hash) {
            if let Some(ActiveNpcDialogView::Say {
                portrait_spr,
                question,
                ..
            }) = dialog_view
            {
                set_text_prop(screen, "InfoText_Big", question);
                let show_portrait = portrait_spr
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .and_then(|path| {
                        let key = SpriteKey::from_path(path, 0);
                        sprite_exists(key.hash).then_some(path)
                    });
                if let Some(path) = show_portrait {
                    if let Some(id) = screen.tree.find("NpcPic") {
                        if let Some(w) = screen.tree.widget_mut(id) {
                            w.props.insert("Image", RawValue::text(path));
                        }
                    }
                    set_widget_visible(screen, "NpcPic", true);
                } else {
                    set_widget_visible(screen, "NpcPic", false);
                }
            }
        } else if is_npc_talk_info_hash(screen.hash) {
            if let Some(ActiveNpcDialogView::Talk { pages, page_index }) = dialog_view {
                let text = pages.get(*page_index).map_or("", String::as_str);
                set_text_prop(screen, "Info", text);
            }
        } else if is_get_string_hash(screen.hash) {
            if let Some(view) = input_view {
                let title = match view {
                    CommonInputView::StringPrompt { title, .. }
                    | CommonInputView::NumberPrompt { title, .. } => title.as_str(),
                };
                set_text_prop(screen, "Title", title);
                let max_len = get_string_max_len(view);
                if let Some(id) = screen.tree.find("StringInput") {
                    if let Some(w) = screen.tree.widget_mut(id) {
                        w.props
                            .insert("MaxLen", RawValue::text(max_len.to_string()));
                    }
                }
            }
        }
    }
}

pub fn msg_sel_list_id(screen: &OpenScreen) -> Option<WidgetId> {
    if let Some(id) = screen.tree.find("Select_List") {
        if screen
            .tree
            .widget(id)
            .is_some_and(|w| w.local.width > 0 && w.local.height > 0)
        {
            return Some(id);
        }
    }
    screen.tree.find("Select")
}

fn select_row_height(screen: &OpenScreen, select_id: WidgetId) -> (ListSpec, i32) {
    let spec = screen
        .tree
        .widget(select_id)
        .and_then(list_spec)
        .unwrap_or_default();
    let row_h = spec.row_height().max(18);
    (spec, row_h)
}

fn topmost_screen_at(shell: &DawnUiShell, cursor: PointI) -> Option<&OpenScreen> {
    shell
        .screens()
        .iter()
        .rev()
        .take_while(|s| shell.accepts_input(s.id))
        .find(|s| {
            s.tree.hit_test(cursor).is_some()
                || s.tree.widget(s.root).is_some_and(|w| {
                    !w.flags.contains(WidgetFlags::HIDDEN) && w.absolute.contains(cursor)
                })
        })
}

pub fn hit_msg_sel_row(shell: &DawnUiShell, cursor: PointI, option_count: usize) -> Option<usize> {
    if option_count == 0 {
        return None;
    }
    let screen = topmost_screen_at(shell, cursor).filter(|s| is_npc_msg_sel_hash(s.hash))?;
    let select_id = msg_sel_list_id(screen)?;
    let select_widget = screen.tree.widget(select_id)?;
    if select_widget.flags.contains(WidgetFlags::HIDDEN) || !select_widget.absolute.contains(cursor)
    {
        return None;
    }
    let (_, row_h) = select_row_height(screen, select_id);
    let idx = usize::try_from((cursor.y - select_widget.absolute.y) / row_h).ok()?;
    (idx < option_count).then_some(idx)
}

pub fn hit_talk_info_panel(shell: &DawnUiShell, cursor: PointI) -> bool {
    topmost_screen_at(shell, cursor).is_some_and(|s| is_npc_talk_info_hash(s.hash))
}

pub fn get_string_edit_id(shell: &DawnUiShell) -> Option<(usize, WidgetId)> {
    shell
        .screens()
        .iter()
        .enumerate()
        .rev()
        .find_map(|(idx, screen)| {
            is_get_string_hash(screen.hash)
                .then(|| screen.tree.find("StringInput").map(|id| (idx, id)))
                .flatten()
        })
}

pub fn has_active_get_string_preedit(shell: &DawnUiShell) -> bool {
    get_string_edit_id(shell).is_some_and(|(idx, id)| {
        let edits = shell.screens()[idx].edits();
        edits.focused() == Some(id) && edits.has_active_preedit()
    })
}

pub fn draw_msg_sel_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &ActiveNpcDialogView,
) {
    prepend_panel_background(
        screen,
        part,
        viewport,
        [22, 24, 30, 224],
        [120, 108, 80, 255],
    );
    let ActiveNpcDialogView::Say {
        options,
        selected_index,
        ..
    } = view
    else {
        return;
    };
    let Some(select_id) = msg_sel_list_id(screen) else {
        return;
    };
    let Some(select_widget) = screen.tree.widget(select_id) else {
        return;
    };
    if select_widget.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let select_rect = select_widget
        .absolute
        .intersect(&select_widget.clip)
        .intersect(&viewport_rect);
    if select_rect.is_empty() {
        return;
    }

    let (spec, row_h) = select_row_height(screen, select_id);
    for (idx, option) in options.iter().enumerate() {
        let row_rect = RectI::new(
            select_rect.x,
            select_rect.y + (idx as i32) * row_h,
            select_rect.width,
            row_h,
        );
        let scissor = row_rect.intersect(&select_rect);
        if scissor.is_empty() {
            break;
        }
        let is_selected = idx == *selected_index;
        if is_selected {
            append_solid_box(
                part,
                select_id,
                row_rect,
                [64, 96, 144, 180],
                [110, 150, 210, 255],
                scissor,
            );
        }
        part.items.push(DrawItem::Text(UiTextCmd {
            widget: select_id,
            text: Arc::from(option.as_str()),
            font: spec.font,
            color: if is_selected {
                spec.sel_color
            } else {
                spec.color
            },
            border: if is_selected {
                spec.sel_border.or(spec.border)
            } else {
                spec.border
            },
            rect: row_rect,
            h_align: 0,
            v_align: 1,
            multiline: false,
            row_space: spec.row_space,
            scissor,
        }));
        part.stats.texts += 1;
    }
}

pub fn draw_talk_info_overlay(screen: &OpenScreen, part: &mut DrawList, viewport: (i32, i32)) {
    prepend_panel_background(
        screen,
        part,
        viewport,
        [22, 24, 30, 224],
        [120, 108, 80, 255],
    );
}

pub fn draw_get_string_overlay(screen: &OpenScreen, part: &mut DrawList, viewport: (i32, i32)) {
    prepend_panel_and_edit_backgrounds(
        screen,
        part,
        viewport,
        [22, 24, 30, 224],
        [120, 108, 80, 255],
        &["StringInput"],
    );
}
