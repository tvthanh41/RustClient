use crate::minimap::{
    hide_widget, reparent_unlinked_to_root, set_widget_button, strip_missing_sprites,
};
use jx2_ui::{parse_layout, DawnUiShell, LayoutDoc, OpenScreen, RawValue, WidgetFlags, WndClass};

use super::super::ui_helpers::{find_section_ci, set_widget_edit};
use super::{
    is_guild_panel_hash, GuildMainTab, GUILD_KICK_INPUT, GUILD_NOTICE_INPUT, GUILD_PANEL_HASH,
    GUILD_RULE_INPUT, LEGACY_GUILD_KICK_INPUT, LEGACY_GUILD_NOTICE_INPUT, LEGACY_GUILD_PANEL_HASH,
    LEGACY_GUILD_RULE_INPUT, SCRIPT_GUILD_CLOSE, SCRIPT_GUILD_TAB_0, SCRIPT_GUILD_TAB_1,
    SCRIPT_GUILD_TAB_2, SCRIPT_GUILD_TAB_3,
};
const GUILD_PANEL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=240\n\
Top=40\n\
Width=480\n\
Height=360\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=12\n\
Top=8\n\
Width=100\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=GUILD\n\
\n\
[InputKickTarget]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=84\n\
Top=157\n\
Width=274\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
MaxLen=31\n\
$Text=\n\
\n\
[InputRule]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=84\n\
Top=183\n\
Width=274\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
MaxLen=128\n\
$Text=\n\
\n\
[InputNotice]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=84\n\
Top=209\n\
Width=274\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
MaxLen=128\n\
$Text=\n";

/// Builds the layout document for the Guild overview panel (`GUILD_PANEL_HASH`).
pub(crate) fn guild_panel_layout() -> LayoutDoc {
    parse_layout(GUILD_PANEL_INI, GUILD_PANEL_HASH)
}

const LEGACY_ENABLED_EXTRA_GUILD_BUTTONS: [&str; 13] = [
    "Tab0/BtnTongAgent",
    "Tab0/BtnTongDemise",
    "Tab0/BtnTongMemberRemove",
    "Tab1/BtnTongTitle",
    "Tab1/BtnOperation",
    "Tab2/BtnUpdateLimit",
    "Tab3/BtnChangeTotem",
    "Tab3/BtnShop",
    "Tab3/btnHandinMaterial_0",
    "Tab3/btnHandinMaterial_1",
    "Tab3/btnHandinMaterial_2",
    "Tab3/btnHandinMaterial_3",
    "Tab3/btnHandinMaterial_4",
];

/// Composes `0xf428b83a` (`KUiTongManageMain`) with its 4 child tab layouts (`0x1dd8769d`, `0xc568dd1f`, `0x311672b3`, `0x8ab9408f`).
pub(crate) fn compose_legacy_guild_layout(frame: &LayoutDoc, tabs: [&LayoutDoc; 4]) -> LayoutDoc {
    let mut doc = frame.clone();
    doc.hash = LEGACY_GUILD_PANEL_HASH;
    reparent_unlinked_to_root(&mut doc, "Main");
    let Some(frame_main) = find_section_ci(&doc, "Main").or(doc.root) else {
        return doc;
    };

    for (tab_idx, tab_doc) in tabs.iter().enumerate() {
        let offset = doc.sections.len();
        let tab_main = find_section_ci(tab_doc, "Main").or(tab_doc.root);
        let prefix = format!("Tab{tab_idx}/");
        for (i, sec) in tab_doc.sections.iter().enumerate() {
            let mut cloned = sec.clone();
            cloned.name = format!("{prefix}{}", cloned.name).into();
            if Some(i) == tab_main {
                cloned.parent_index = Some(frame_main);
                cloned.implicit_parent = false;
            } else {
                cloned.parent_index = cloned
                    .parent_index
                    .or(tab_main)
                    .map(|p| offset + p)
                    .or(Some(frame_main));
                cloned.implicit_parent = false;
            }
            doc.sections.push(cloned);
        }
        if tab_idx == 0 {
            let extra = parse_layout(
                b"[Tab0/InputKickTarget]\n._WndType=WndEdit\nLeft=360\nTop=284\nWidth=140\nHeight=19\nFont=12\nColor=255,255,255\nMaxLen=31\n$Text=\n",
                0,
            );
            if let Some(mut sec) = extra.sections.into_iter().next() {
                sec.parent_index = tab_main.map(|p| offset + p).or(Some(frame_main));
                sec.implicit_parent = false;
                doc.sections.push(sec);
            }
        }
    }

    doc.root = Some(frame_main);
    for sec in &mut doc.sections {
        if sec.name.eq_ignore_ascii_case("MainTitle")
            || sec.name.eq_ignore_ascii_case("Tab1/txtTongLevelTitle")
        {
            sec.class = WndClass::WndText;
            sec.explicit.insert("._WndType", RawValue::text("WndText"));
        }
    }
    doc
}

/// Binds legacy Guild frame + tab widgets, edits, and disabled states on `0xf428b83a`.
pub(crate) fn bind_legacy_guild_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash != LEGACY_GUILD_PANEL_HASH {
        return;
    }
    for img_name in ["Main", "Tab0/Main", "Tab1/Main", "Tab2/Main", "Tab3/Main"] {
        if let Some(id) = screen.tree.find(img_name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                if w.class == WndClass::WndWindow {
                    w.class = WndClass::WndImage;
                }
                w.flags.remove(WidgetFlags::DUMMY);
            }
        }
    }
    set_widget_button(screen, "BtnClose", Some(SCRIPT_GUILD_CLOSE));
    set_widget_button(screen, "BtnHelp", None);
    for (idx, script) in [
        SCRIPT_GUILD_TAB_0,
        SCRIPT_GUILD_TAB_1,
        SCRIPT_GUILD_TAB_2,
        SCRIPT_GUILD_TAB_3,
    ]
    .into_iter()
    .enumerate()
    {
        let name = format!("BtnTongMainPad_{idx}");
        set_widget_button(screen, &name, Some(script));
        if let Some(id) = screen.tree.find(&name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.props.insert("CheckBox", RawValue::text("1"));
            }
            screen.set_button_checked(id, idx == 0);
        }
    }
    set_widget_edit(screen, LEGACY_GUILD_KICK_INPUT, "31", false, None);
    set_widget_edit(screen, LEGACY_GUILD_NOTICE_INPUT, "128", false, None);
    set_widget_edit(screen, LEGACY_GUILD_RULE_INPUT, "128", false, None);
    for btn in [
        "Tab0/BtnUpdateMsg",
        "Tab0/BtnTongKick",
        "Tab0/BtnTongExit",
        "Tab1/BtnRefresh",
        "Tab1/BtnName",
        "Tab1/BtnLevel",
        "Tab1/BtnTitle",
        "Tab1/BtnFaction",
        "Tab2/BtnUpdateMsg",
    ] {
        set_widget_button(screen, btn, None);
    }
    set_widget_button(screen, "Tab1/BtnOnLine", None);
    if let Some(id) = screen.tree.find("Tab1/BtnOnLine") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.props.insert("CheckBox", RawValue::text("1"));
        }
        screen.set_button_checked(id, false);
    }
    for btn in LEGACY_ENABLED_EXTRA_GUILD_BUTTONS {
        set_widget_button(screen, btn, None);
    }
    for idx in 0..5 {
        let name = format!("Tab3/txtTotemMaterial_{idx}");
        if let Some(id) = screen.tree.find(&name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndText;
                w.flags.insert(WidgetFlags::PENETRABLE);
                w.flags
                    .remove(WidgetFlags::INTERACTIVE | WidgetFlags::DUMMY);
                w.props.insert("$Text", RawValue::text(""));
            }
        }
    }
    for placeholder in [
        "Tab0/TxtTongMemberObj_1",
        "Tab0/TxtTongMemberObj_2",
        "Tab1/TextGXD",
        "Tab1/BtnUpdateTitleName",
    ] {
        hide_widget(screen, placeholder);
    }
    for text_name in [
        "Tab0/TxtTongMemberCount",
        "Tab1/TxtTongMemberCount",
        "Tab1/txtTongLevel",
        "Tab1/txtTongCash",
        "Tab1/txtLiveness",
    ] {
        if let Some(id) = screen.tree.find(text_name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.props.insert("$Text", RawValue::text(""));
            }
        }
    }
    strip_missing_sprites(screen, sprite_exists);
}

pub(super) fn set_widget_text_class(screen: &mut OpenScreen, name: &str, clear_text: bool) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    if let Some(w) = screen.tree.widget_mut(id) {
        w.class = WndClass::WndText;
        w.flags
            .remove(WidgetFlags::DUMMY | WidgetFlags::INTERACTIVE | WidgetFlags::DATA_SECTION);
        if clear_text {
            w.props.insert("$Text", RawValue::text(""));
        }
    }
}

/// Synchronizes visibility, focus, and draft text of the guild edit widgets and legacy tabs.
pub(crate) fn sync_guild_edit_visibility(
    shell: &mut DawnUiShell,
    in_guild: bool,
    active_tab: GuildMainTab,
) {
    let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| is_guild_panel_hash(s.hash))
    else {
        return;
    };

    if screen.hash == LEGACY_GUILD_PANEL_HASH {
        if let Some(id) = screen.tree.find("MainTitle") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.set(WidgetFlags::HIDDEN, in_guild);
            }
        }
        let clamped_tab = active_tab.as_index();
        for idx in 0..4 {
            if let Some(id) = screen.tree.find(&format!("Tab{idx}/Main")) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.flags.set(WidgetFlags::HIDDEN, idx != clamped_tab);
                }
            }
            if let Some(id) = screen.tree.find(&format!("BtnTongMainPad_{idx}")) {
                screen.set_button_checked(id, idx == clamped_tab);
            }
        }
        let edits = [
            (
                LEGACY_GUILD_KICK_INPUT,
                active_tab == GuildMainTab::Overview,
            ),
            (
                LEGACY_GUILD_NOTICE_INPUT,
                active_tab == GuildMainTab::Overview,
            ),
            (LEGACY_GUILD_RULE_INPUT, active_tab == GuildMainTab::Manage),
        ];
        for (name, tab_visible) in edits {
            let Some(id) = screen.tree.find(name) else {
                continue;
            };
            if !in_guild {
                if screen.edits().focused() == Some(id) {
                    let _ = screen.blur_edit();
                }
                screen.clear_edit(id);
            } else if !tab_visible && screen.edits().focused() == Some(id) {
                let _ = screen.blur_edit();
            }
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget
                    .flags
                    .set(WidgetFlags::HIDDEN, !in_guild || !tab_visible);
            }
        }
        for btn in [
            "Tab0/BtnTongKick",
            "Tab0/BtnUpdateMsg",
            "Tab0/BtnTongExit",
            "Tab2/BtnUpdateMsg",
        ] {
            if let Some(id) = screen.tree.find(btn) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.flags.set(WidgetFlags::DISABLED, !in_guild);
                }
            }
        }
        return;
    }

    let edits_visible =
        in_guild && matches!(active_tab, GuildMainTab::Overview | GuildMainTab::Manage);
    for name in [GUILD_KICK_INPUT, GUILD_RULE_INPUT, GUILD_NOTICE_INPUT] {
        let Some(id) = screen.tree.find(name) else {
            continue;
        };
        if !in_guild {
            if screen.edits().focused() == Some(id) {
                let _ = screen.blur_edit();
            }
            screen.clear_edit(id);
        } else if !edits_visible && screen.edits().focused() == Some(id) {
            let _ = screen.blur_edit();
        }
        if let Some(widget) = screen.tree.widget_mut(id) {
            widget.flags.set(WidgetFlags::HIDDEN, !edits_visible);
        }
    }
}

/// Synchronizes `Tab1/BtnOnLine` checked state with `GuildUiState::online_only`.
pub(crate) fn sync_legacy_online_checkbox(shell: &mut DawnUiShell, online_only: bool) {
    let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_GUILD_PANEL_HASH)
    else {
        return;
    };
    if let Some(id) = screen.tree.find("Tab1/BtnOnLine") {
        screen.set_button_checked(id, online_only);
    }
}
