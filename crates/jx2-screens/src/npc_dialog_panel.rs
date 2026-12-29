use std::sync::Arc;

use jx2_app::{ActiveNpcDialogView, CommonInputView, CountDownDialogView, GameSession};
use jx2_ui::render::append_solid_box;
use jx2_ui::widgets::list::{list_spec, ListSpec};
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI,
    SpriteKey, UiTextCmd, WidgetFlags, WidgetId, WndClass,
};

use crate::host::ui_helpers::{ensure_button_idle_frame, set_text_prop, set_widget_visible};
use crate::minimap::{
    hide_widget, reparent_unlinked_to_root, set_widget_button, strip_missing_sprites,
};
use crate::role_select::{prepend_panel_and_edit_backgrounds, prepend_panel_background};

pub const NPC_MSG_SEL_HASH: u32 = 0x4A58_3528;
pub const NPC_TALK_INFO_HASH: u32 = 0x4A58_3529;
pub const GET_STRING_HASH: u32 = 0x4A58_352A;
/// Headless fallback layout hash when `ui.pak` is not loaded (unique from `equip_shop_panel::EQUIP_SHOP_PANEL_HASH`).
pub const COUNTDOWN_DIALOG_HASH: u32 = 0x4A58_352C;

pub const LEGACY_NPC_MSG_SEL_HASH: u32 = 0xd7a9_5ff2;
/// Cloned from `0x6c93_2e86` (`\ui\第三版\提示.ini`) so `LEGACY_PROMPT_HASH` stays
/// exclusively owned by F4 inventory sort confirmation.
pub const LEGACY_NPC_TALK_INFO_HASH: u32 = 0x6c93_2e88;
/// Legacy `KUiInformation2` (`\ui\第三版\提示2.ini`, `update_c.pak` shadowing `ui.pak`).
pub const LEGACY_NPC_TALK_INFO2_HASH: u32 = 0x9e4a_9744;
pub const LEGACY_GET_STRING_HASH: u32 = 0x951c_85d8;
/// Legacy `KUiCountDown` (`\ui\第三版\倒计时.ini`, `update_c.pak` shadowing `ui.pak`, `vt=0x0088c7a4`).
pub const LEGACY_COUNTDOWN_DIALOG_HASH: u32 = 0x9d31_33c1;

pub(crate) const SCRIPT_GET_STRING_OK: &str = "NpcGetStringOk()";
pub(crate) const SCRIPT_GET_STRING_CANCEL: &str = "NpcGetStringCancel()";
pub(crate) const SCRIPT_COUNTDOWN_FIRST: &str = "CountDownFirst()";
pub(crate) const SCRIPT_COUNTDOWN_CLOSE: &str = "CountDownClose()";

pub const fn is_npc_msg_sel_hash(hash: u32) -> bool {
    matches!(hash, NPC_MSG_SEL_HASH | LEGACY_NPC_MSG_SEL_HASH)
}

pub const fn is_npc_talk_info_hash(hash: u32) -> bool {
    matches!(
        hash,
        NPC_TALK_INFO_HASH | LEGACY_NPC_TALK_INFO_HASH | LEGACY_NPC_TALK_INFO2_HASH
    )
}

pub const fn is_get_string_hash(hash: u32) -> bool {
    matches!(hash, GET_STRING_HASH | LEGACY_GET_STRING_HASH)
}

pub const fn is_countdown_dialog_hash(hash: u32) -> bool {
    matches!(hash, COUNTDOWN_DIALOG_HASH | LEGACY_COUNTDOWN_DIALOG_HASH)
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

const COUNTDOWN_DIALOG_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=240\n\
Top=200\n\
Width=320\n\
Height=150\n\
\n\
[Info]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=18\n\
Top=18\n\
Width=284\n\
Height=80\n\
Font=12\n\
Color=255,255,255\n\
MultiLine=1\n\
HAlign=1\n\
VAlign=1\n\
$Text=\n\
\n\
[FirstBtn]\n\
._WndType=WndLabeledButton\n\
._Parent=Main\n\
Left=48\n\
Top=110\n\
Width=96\n\
Height=24\n\
Font=12\n\
Color=255,255,255\n\
$Label=OK\n\
\n\
[BtnClose]\n\
._WndType=WndLabeledButton\n\
._Parent=Main\n\
Left=176\n\
Top=110\n\
Width=96\n\
Height=24\n\
Font=12\n\
Color=255,255,255\n\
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

pub fn countdown_dialog_layout() -> LayoutDoc {
    parse_layout(COUNTDOWN_DIALOG_INI, COUNTDOWN_DIALOG_HASH)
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
    // Keep `提示2.ini` under its native hash; clone `提示.ini` away from `LEGACY_PROMPT_HASH`.
    if doc.hash != LEGACY_NPC_TALK_INFO2_HASH {
        doc.hash = LEGACY_NPC_TALK_INFO_HASH;
    }
    reparent_unlinked_to_root(&mut doc, "Main");
    for sec in &mut doc.sections {
        if sec.name.eq_ignore_ascii_case("Info") {
            sec.class = WndClass::WndText;
            sec.explicit.insert("._WndType", RawValue::text("WndText"));
        } else if sec.name.eq_ignore_ascii_case("NpcPic")
            || sec.name.eq_ignore_ascii_case("ImgHead")
        {
            sec.class = WndClass::WndImage;
            sec.explicit.insert("._WndType", RawValue::text("WndImage"));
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

pub fn prepare_legacy_countdown_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_COUNTDOWN_DIALOG_HASH;
    reparent_unlinked_to_root(&mut doc, "Main");
    for sec in &mut doc.sections {
        if sec.name.eq_ignore_ascii_case("Info") {
            sec.class = WndClass::WndText;
            sec.explicit.insert("._WndType", RawValue::text("WndText"));
        } else if sec.name.eq_ignore_ascii_case("FirstBtn") {
            // Shipped `\ui\第三版\倒计时.ini` omits `Script=`; inject so `DawnUiShell` dispatches on click.
            sec.explicit
                .insert("Script", RawValue::text(SCRIPT_COUNTDOWN_FIRST));
        } else if sec.name.eq_ignore_ascii_case("BtnClose") {
            sec.explicit
                .insert("Script", RawValue::text(SCRIPT_COUNTDOWN_CLOSE));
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
        for hidden in ["FirstBtn", "SecondBtn"] {
            hide_widget(screen, hidden);
        }
        for portrait in ["NpcPic", "ImgHead"] {
            if let Some(id) = screen.tree.find(portrait) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.class = WndClass::WndImage;
                    w.flags.remove(WidgetFlags::DUMMY);
                    // Clamp `ImgHead` above `Main` (`y < 0`) to remove the 5px top overlap.
                    if portrait == "ImgHead" && w.local.y < 0 && w.local.y + w.local.height > 0 {
                        w.local.height = -w.local.y;
                    }
                }
            }
            set_widget_visible(screen, portrait, false);
        }
        screen.tree.reflow();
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
    } else if is_countdown_dialog_hash(screen.hash) {
        if let Some(w) = screen.tree.widget_mut(screen.root) {
            if w.class == WndClass::WndWindow
                && w.props.get_bytes("Image").is_some_and(|b| !b.is_empty())
            {
                w.class = WndClass::WndImage;
            }
            w.flags.remove(WidgetFlags::DUMMY);
            w.flags.insert(WidgetFlags::INTERACTIVE);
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
        set_widget_button(screen, "FirstBtn", Some(SCRIPT_COUNTDOWN_FIRST));
        ensure_button_idle_frame(screen, "FirstBtn");
        set_widget_button(screen, "BtnClose", Some(SCRIPT_COUNTDOWN_CLOSE));
        ensure_button_idle_frame(screen, "BtnClose");
        for (btn, fallback) in [("FirstBtn", "OK"), ("BtnClose", "Cancel")] {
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

fn apply_npc_portrait_prop(
    screen: &mut OpenScreen,
    portrait_spr: Option<&str>,
    speaker_npc_id: Option<u32>,
    sprite_exists: &mut impl FnMut(u32) -> bool,
) {
    let speaker_text = speaker_npc_id.map_or_else(String::new, |id| id.to_string());
    let primary_slot = if screen.tree.find("NpcPic").is_some() {
        Some("NpcPic")
    } else if screen.tree.find("ImgHead").is_some() {
        Some("ImgHead")
    } else {
        None
    };
    if let Some(id) = primary_slot.and_then(|slot| screen.tree.find(slot)) {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.props.insert("SpeakerNpcId", RawValue::text(speaker_text));
        }
    }
    let show_portrait = portrait_spr
        .filter(|s| !s.trim().is_empty())
        .and_then(|path| sprite_exists(SpriteKey::from_path(path, 0).hash).then_some(path));
    if let (Some(slot), Some(path)) = (primary_slot, show_portrait) {
        if let Some(id) = screen.tree.find(slot) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.props.insert("Image", RawValue::text(path));
            }
        }
        // Keep `[NpcPic]` and `[ImgHead]` mutually exclusive so overlapping INI rects never collide.
        set_widget_visible(screen, "NpcPic", slot == "NpcPic");
        set_widget_visible(screen, "ImgHead", slot == "ImgHead");
    } else {
        set_widget_visible(screen, "NpcPic", false);
        set_widget_visible(screen, "ImgHead", false);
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
                speaker_npc_id,
                question,
                ..
            }) = dialog_view
            {
                set_text_prop(screen, "InfoText_Big", question);
                apply_npc_portrait_prop(
                    screen,
                    portrait_spr.as_deref(),
                    *speaker_npc_id,
                    &mut sprite_exists,
                );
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
    let row_h = spec.row_height().max(1);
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

const MSG_SEL_LIST_TOP_PAD: i32 = 24; // legacy 0x0070c07d: n*pitch + 14 (Select) + 10 (Select_List.Top)
const MSG_SEL_LIST_BOTTOM_PAD: i32 = 27;

#[derive(Debug, Clone, Copy)]
pub struct MsgSelRow {
    pub index: usize,
    pub rect: RectI,
}

#[derive(Debug, Clone)]
pub struct MsgSelLayout {
    pub list_id: WidgetId,
    pub prompt_lines: i32,
    pub list_rect: RectI,
    pub first_row: usize,
    pub rows: Vec<MsgSelRow>, // fully visible rows only
    pub row_heights: Vec<i32>,
}

/// Option text as drawn: server options carry a literal leading `\n` (item_test_card.lua).
pub fn msg_sel_option_text(option: &str) -> &str {
    option.trim_matches('\n')
}

fn msg_sel_option_lines(option: &str) -> i32 {
    msg_sel_option_text(option).matches('\n').count() as i32 + 1
}

fn wrapped_line_count(text: &str, font: u16, width: i32, metrics: &dyn TextMetrics) -> i32 {
    let body = text.strip_suffix('\n').unwrap_or(text); // jx2_text::layout adds no line for a trailing '\n'
    let mut lines = 0;
    for segment in body.split('\n') {
        lines += 1;
        let mut line = String::new();
        for word in segment.split_inclusive(' ') {
            let candidate = format!("{line}{word}");
            if !line.is_empty() && metrics.advance(candidate.trim_end(), font) > width {
                lines += 1;
                line = word.to_owned();
            } else {
                line = candidate;
            }
        }
    }
    lines
}

pub fn max_scroll_row(heights: &[i32], viewport_h: i32) -> usize {
    let (mut start, mut sum) = (heights.len(), 0);
    while start > 0 && sum + heights[start - 1] <= viewport_h {
        start -= 1;
        sum += heights[start];
    }
    start.min(heights.len().saturating_sub(1))
}

pub fn msg_sel_layout(
    screen: &OpenScreen,
    view: &ActiveNpcDialogView,
    metrics: &dyn TextMetrics,
) -> Option<MsgSelLayout> {
    let ActiveNpcDialogView::Say {
        question,
        options,
        scroll_row,
        ..
    } = view
    else {
        return None;
    };
    let list_id = msg_sel_list_id(screen)?;
    let list = screen.tree.widget(list_id)?;
    if list.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let (_, pitch) = select_row_height(screen, list_id);
    let main = screen.tree.widget(screen.root)?.absolute;
    let info = screen
        .tree
        .find("InfoText_Big")
        .and_then(|id| screen.tree.widget(id))
        .filter(|_| screen.tree.find("Select_List") == Some(list_id)); // synthetic fallback keeps its own rect
    let (prompt_lines, list_rect) = match info {
        Some(info) => {
            let font = info.props.get_i32("Font").unwrap_or(12).clamp(1, 200) as u16;
            let space = info.props.get_i32("RowSpacing").unwrap_or(0).max(0);
            let lines = wrapped_line_count(question, font, info.absolute.width, metrics);
            let block = lines * (i32::from(font) + space);
            let rect = RectI::new(
                list.absolute.x,
                main.y + block + MSG_SEL_LIST_TOP_PAD,
                list.absolute.width,
                (main.height - block - MSG_SEL_LIST_BOTTOM_PAD).max(0),
            );
            (lines, rect)
        }
        None => (0, list.absolute),
    };
    let row_heights: Vec<i32> = options
        .iter()
        .map(|o| msg_sel_option_lines(o) * pitch)
        .collect();
    let first_row = (*scroll_row).min(max_scroll_row(&row_heights, list_rect.height));
    let (mut rows, mut y) = (Vec::new(), 0);
    for (index, h) in row_heights.iter().enumerate().skip(first_row) {
        if y + h > list_rect.height {
            break;
        }
        rows.push(MsgSelRow {
            index,
            rect: RectI::new(list_rect.x, list_rect.y + y, list_rect.width, *h),
        });
        y += h;
    }
    Some(MsgSelLayout {
        list_id,
        prompt_lines,
        list_rect,
        first_row,
        rows,
        row_heights,
    })
}

pub fn hit_msg_sel_row(
    shell: &DawnUiShell,
    cursor: PointI,
    view: &ActiveNpcDialogView,
    metrics: &dyn TextMetrics,
) -> Option<usize> {
    let screen = topmost_screen_at(shell, cursor).filter(|s| is_npc_msg_sel_hash(s.hash))?;
    let layout = msg_sel_layout(screen, view, metrics)?;
    layout
        .rows
        .iter()
        .find(|row| row.rect.contains(cursor))
        .map(|row| row.index)
}

#[derive(Debug, Clone, Copy)]
pub enum MsgSelScroll {
    By(isize),
    Reveal(usize),
}

fn first_row_showing(heights: &[i32], index: usize, viewport_h: i32) -> usize {
    let (mut first, mut sum) = (index + 1, 0);
    while first > 0 && sum + heights[first - 1] <= viewport_h {
        first -= 1;
        sum += heights[first];
    }
    first.min(index)
}

fn msg_sel_scroll_target(
    shell: &DawnUiShell,
    view: &ActiveNpcDialogView,
    metrics: &dyn TextMetrics,
    request: MsgSelScroll,
) -> Option<usize> {
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|s| is_npc_msg_sel_hash(s.hash))?;
    let layout = msg_sel_layout(screen, view, metrics)?;
    let last = layout.row_heights.len().checked_sub(1)?;
    let viewport = layout.list_rect.height;
    let target = match request {
        MsgSelScroll::By(delta) => layout.first_row.saturating_add_signed(delta),
        MsgSelScroll::Reveal(index) => {
            let index = index.min(last);
            if index < layout.first_row {
                index
            } else if layout.rows.iter().any(|r| r.index == index) {
                layout.first_row
            } else {
                first_row_showing(&layout.row_heights, index, viewport)
            }
        }
    };
    Some(target.min(max_scroll_row(&layout.row_heights, viewport)))
}

pub fn apply_msg_sel_scroll(
    shell: &DawnUiShell,
    session: &mut GameSession,
    metrics: &dyn TextMetrics,
    request: MsgSelScroll,
) -> bool {
    let Some(view) = session.npc_dialog_view() else {
        return false;
    };
    let Some(row) = msg_sel_scroll_target(shell, &view, metrics, request) else {
        return false;
    };
    session.npc_dialog_set_scroll_row(row).is_some()
}

pub fn reveal_msg_sel_selection(
    shell: &DawnUiShell,
    session: &mut GameSession,
    metrics: &dyn TextMetrics,
) {
    if let Some(ActiveNpcDialogView::Say { selected_index, .. }) = session.npc_dialog_view() {
        let _ = apply_msg_sel_scroll(
            shell,
            session,
            metrics,
            MsgSelScroll::Reveal(selected_index),
        );
    }
}

pub fn msg_sel_contains(shell: &DawnUiShell, cursor: PointI) -> bool {
    topmost_screen_at(shell, cursor).is_some_and(|s| is_npc_msg_sel_hash(s.hash))
}

pub fn hover_msg_sel_row(
    shell: &DawnUiShell,
    session: &mut GameSession,
    cursor: PointI,
    metrics: &dyn TextMetrics,
) -> bool {
    let Some(view) = session.npc_dialog_view() else {
        return false;
    };
    let ActiveNpcDialogView::Say { selected_index, .. } = &view else {
        return false;
    };
    let selected = *selected_index;
    let Some(idx) = hit_msg_sel_row(shell, cursor, &view, metrics) else {
        return false;
    };
    idx != selected
        && session
            .npc_dialog_move_selection(idx as isize - selected as isize)
            .is_some()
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
    metrics: &dyn TextMetrics,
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
    let Some(layout) = msg_sel_layout(screen, view, metrics) else {
        return;
    };
    let (spec, _) = select_row_height(screen, layout.list_id);
    let clip = layout
        .list_rect
        .intersect(&RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1)));
    if clip.is_empty() {
        return;
    }

    for row in &layout.rows {
        let scissor = row.rect.intersect(&clip);
        if scissor.is_empty() {
            continue;
        }
        let is_selected = row.index == *selected_index;
        if is_selected {
            append_solid_box(
                part,
                layout.list_id,
                row.rect,
                [64, 96, 144, 180],
                [110, 150, 210, 255],
                scissor,
            );
        }
        part.items.push(DrawItem::Text(UiTextCmd {
            widget: layout.list_id,
            text: Arc::from(msg_sel_option_text(&options[row.index])),
            font: spec.font,
            color: if is_selected {
                spec.highlight_color.unwrap_or(spec.sel_color)
            } else {
                spec.color
            },
            border: if is_selected {
                spec.sel_border.or(spec.border)
            } else {
                spec.border
            },
            rect: row.rect,
            h_align: 0,
            v_align: 0,
            multiline: true,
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

/// Synchronizes `[NpcPic]`/`[ImgHead]` portrait sprite and speaker NPC ID on open Talk panels.
pub fn sync_talk_portrait_widget(
    shell: &mut DawnUiShell,
    portrait_spr: Option<&str>,
    speaker_npc_id: Option<u32>,
    mut sprite_exists: impl FnMut(u32) -> bool,
) {
    for screen in shell.screens_mut() {
        if is_npc_talk_info_hash(screen.hash) {
            apply_npc_portrait_prop(screen, portrait_spr, speaker_npc_id, &mut sprite_exists);
        }
    }
}

pub fn sync_countdown_dialog_widgets(
    shell: &mut DawnUiShell,
    countdown_view: Option<&CountDownDialogView>,
    remaining_ms: Option<u64>,
) {
    let Some(view) = countdown_view else {
        return;
    };
    let info_text = match remaining_ms {
        Some(ms) => {
            let secs = ms.div_ceil(1000);
            if view.question.contains("%d") {
                view.question.replacen("%d", &secs.to_string(), 1)
            } else if view.question.is_empty() {
                format!("{secs}s")
            } else {
                format!("{} ({secs}s)", view.question)
            }
        }
        None => view.question.clone(),
    };
    let first_label = view
        .options
        .first()
        .map(String::as_str)
        .filter(|s| !s.trim().is_empty());
    let close_label = view
        .options
        .get(1)
        .map(String::as_str)
        .filter(|s| !s.trim().is_empty());

    for screen in shell.screens_mut() {
        if !is_countdown_dialog_hash(screen.hash) {
            continue;
        }
        set_text_prop(screen, "Info", &info_text);
        if let Some(label) = first_label {
            if let Some(id) = screen.tree.find("FirstBtn") {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.props.insert("$Label", RawValue::text(label));
                }
            }
        }
        if let Some(label) = close_label {
            if let Some(id) = screen.tree.find("BtnClose") {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.props.insert("$Label", RawValue::text(label));
                }
            }
        }
    }
}

pub fn draw_countdown_dialog_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
) {
    prepend_panel_background(
        screen,
        part,
        viewport,
        [22, 24, 30, 224],
        [120, 108, 80, 255],
    );
}

pub fn hit_countdown_button(screen: &OpenScreen, cursor: PointI) -> Option<u8> {
    if !is_countdown_dialog_hash(screen.hash) {
        return None;
    }
    for (name, choice) in [("FirstBtn", 1u8), ("BtnClose", 0u8)] {
        if let Some(id) = screen.tree.find(name) {
            if let Some(rect) = screen.tree.widget(id).map(|w| w.absolute) {
                if rect.contains(cursor) {
                    return Some(choice);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::LayoutLoader;

    #[test]
    fn legacy_countdown_hash_matches_gbk_path() {
        let gbk_path: &[u8] = &[
            0x5c, 0x75, 0x69, 0x5c, 0xb5, 0xda, 0xc8, 0xfd, 0xb0, 0xe6, 0x5c, 0xb5, 0xb9, 0xbc,
            0xc6, 0xca, 0xb1, 0x2e, 0x69, 0x6e, 0x69,
        ];
        assert_eq!(jx2_vfs::hash_bytes(gbk_path), LEGACY_COUNTDOWN_DIALOG_HASH);
    }

    #[test]
    fn countdown_layout_binds_syncs_and_hits_buttons() {
        let doc = prepare_legacy_countdown_layout(&countdown_dialog_layout());
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![doc]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_COUNTDOWN_DIALOG_HASH));
        bind_legacy_npc_dialog_widgets(&mut shell.screens_mut()[0], |_| true);

        let view = CountDownDialogView {
            duration_or_flag: 10,
            callback_id: 99,
            question: "Confirm duel?".to_string(),
            options: vec!["Accept".to_string(), "Decline".to_string()],
        };
        sync_countdown_dialog_widgets(&mut shell, Some(&view), Some(4_200));

        let screen = &shell.screens()[0];
        let info_id = screen.tree.find("Info").expect("Info widget");
        assert_eq!(
            screen
                .tree
                .widget(info_id)
                .and_then(|w| w.props.get_text("$Text"))
                .as_deref(),
            Some("Confirm duel? (5s)")
        );
        let first_id = screen.tree.find("FirstBtn").expect("FirstBtn");
        let close_id = screen.tree.find("BtnClose").expect("BtnClose");
        assert_eq!(
            screen
                .tree
                .widget(first_id)
                .and_then(|w| w.props.get_text("$Label"))
                .as_deref(),
            Some("Accept")
        );
        assert_eq!(
            screen
                .tree
                .widget(close_id)
                .and_then(|w| w.props.get_text("$Label"))
                .as_deref(),
            Some("Decline")
        );
        let first_rect = screen.tree.widget(first_id).unwrap().absolute;
        let close_rect = screen.tree.widget(close_id).unwrap().absolute;
        assert_eq!(
            hit_countdown_button(screen, PointI::new(first_rect.x + 2, first_rect.y + 2)),
            Some(1)
        );
        assert_eq!(
            hit_countdown_button(screen, PointI::new(close_rect.x + 2, close_rect.y + 2)),
            Some(0)
        );

        let mut list = DrawList::default();
        draw_countdown_dialog_overlay(screen, &mut list, (800, 600));
        assert!(list.stats.quads > 0);

        let view_fmt = CountDownDialogView {
            duration_or_flag: 10,
            callback_id: 100,
            question: "Confirm in %d seconds".to_string(),
            options: vec!["Accept".to_string(), "Decline".to_string()],
        };
        sync_countdown_dialog_widgets(&mut shell, Some(&view_fmt), Some(4_200));
        assert_eq!(
            shell.screens()[0]
                .tree
                .widget(info_id)
                .and_then(|w| w.props.get_text("$Text"))
                .as_deref(),
            Some("Confirm in 5 seconds")
        );
    }

    #[test]
    fn talk_binds_npc_pic_and_syncs_portrait() {
        let raw = b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=400\nHeight=200\n\
            [Info]\n._WndType=WndText\n._Parent=Main\nLeft=80\nTop=16\nWidth=300\nHeight=120\n\
            [NpcPic]\n._WndType=WndWindow\n._Parent=Main\nLeft=0\nTop=-220\nWidth=220\nHeight=220\n\
            [ImgHead]\n._WndType=WndWindow\n._Parent=Main\nLeft=10\nTop=-145\nWidth=180\nHeight=150\n";
        let doc = prepare_legacy_npc_talk_layout(&parse_layout(raw, LEGACY_NPC_TALK_INFO_HASH));
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![doc]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_NPC_TALK_INFO_HASH));
        bind_legacy_npc_dialog_widgets(&mut shell.screens_mut()[0], |_| true);
        let screen = &shell.screens()[0];
        let pic_id = screen.tree.find("NpcPic").expect("NpcPic");
        let head_id = screen.tree.find("ImgHead").expect("ImgHead");
        let main_rect = screen.tree.widget(screen.root).unwrap().absolute;
        let head_w = screen.tree.widget(head_id).unwrap();
        assert_eq!(head_w.class, WndClass::WndImage);
        assert_eq!(head_w.local.height, 145);
        assert!(head_w.absolute.intersect(&main_rect).is_empty());
        assert_eq!(
            screen.tree.widget(pic_id).map(|w| w.class.clone()),
            Some(WndClass::WndImage)
        );

        sync_talk_portrait_widget(
            &mut shell,
            Some(r"\spr\Ui3\npc\hero.spr"),
            Some(2001),
            |_| true,
        );
        let screen = &shell.screens()[0];
        let pic_w = screen.tree.widget(pic_id).unwrap();
        assert!(!pic_w.flags.contains(WidgetFlags::HIDDEN));
        assert_eq!(
            pic_w.props.get_text("Image").as_deref(),
            Some(r"\spr\Ui3\npc\hero.spr")
        );
        assert_eq!(
            pic_w.props.get_text("SpeakerNpcId").as_deref(),
            Some("2001")
        );
        assert!(screen
            .tree
            .widget(head_id)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));

        sync_talk_portrait_widget(&mut shell, None, None, |_| true);
        let screen = &shell.screens()[0];
        let pic_w = screen.tree.widget(pic_id).unwrap();
        let head_w = screen.tree.widget(head_id).unwrap();
        assert!(pic_w.flags.contains(WidgetFlags::HIDDEN));
        assert!(head_w.flags.contains(WidgetFlags::HIDDEN));
        assert_eq!(pic_w.props.get_text("SpeakerNpcId").as_deref(), Some(""));
    }
}
