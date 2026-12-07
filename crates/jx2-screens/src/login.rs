use std::path::PathBuf;

use jx2_app::config::AppConfig;
use jx2_ui::layout::{RawValue, WndClass};
use jx2_ui::render::append_list_rows;
use jx2_ui::tree::WidgetFlags;
use jx2_ui::widgets::image::image_spec;
use jx2_ui::widgets::is_interactive_class;
use jx2_ui::widgets::list::{list_spec, ListModel};
use jx2_ui::{
    parse_layout, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RectI, UiQuad, WidgetId,
};

use crate::bishop_session::{RealmCatalog, RealmEntry};
use crate::role_select::{has_legacy_sprite, prepend_panel_and_edit_backgrounds};

pub const LOGIN_SCREEN_HASH: u32 = 0x4A58_3507;
pub const LEGACY_LOGIN_HASH: u32 = 0x7676_fac8;
pub const LEGACY_LOGIN_BG_HASH: u32 = 0x46ef_3b3b;
pub const LEGACY_REALM_SELECT_HASH: u32 = 0x2a89_b2eb;

pub const fn is_login_hash(hash: u32) -> bool {
    hash == LOGIN_SCREEN_HASH || hash == LEGACY_LOGIN_HASH
}

pub const fn is_realm_select_hash(hash: u32) -> bool {
    hash == LEGACY_REALM_SELECT_HASH
}

pub(crate) const SCRIPT_REALM_PREV: &str = "RealmPrev()";
pub(crate) const SCRIPT_REALM_NEXT: &str = "RealmNext()";
pub(crate) const SCRIPT_LOGIN_SUBMIT: &str = "LoginSubmit()";
pub(crate) const SCRIPT_LOGIN_CANCEL: &str = "LoginCancel()";
pub(crate) const SCRIPT_OPEN_REALM_SELECT: &str = "OpenRealmSelect()";
pub(crate) const SCRIPT_REALM_CONFIRM: &str = "RealmConfirm()";
pub(crate) const SCRIPT_REALM_CANCEL: &str = "RealmCancel()";
pub(crate) const SCRIPT_TOGGLE_REMEMBER: &str = "ToggleRemember()";
pub(crate) const SCRIPT_TOGGLE_MINI_KEYBOARD: &str = "ToggleMiniKeyboard()";

const LOGIN_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=220\n\
Top=140\n\
Width=360\n\
Height=260\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=16\n\
Top=12\n\
Width=328\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=SIGN IN\n\
\n\
[RealmPrev]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=16\n\
Top=44\n\
Width=32\n\
Height=28\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=<\n\
Script=RealmPrev()\n\
\n\
[RealmLabel]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=56\n\
Top=48\n\
Width=248\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=\n\
\n\
[RealmNext]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=312\n\
Top=44\n\
Width=32\n\
Height=28\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=>\n\
Script=RealmNext()\n\
\n\
[AccountEdit]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=16\n\
Top=88\n\
Width=328\n\
Height=26\n\
Font=12\n\
MaxLen=32\n\
$Text=\n\
\n\
[PasswordEdit]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=16\n\
Top=128\n\
Width=328\n\
Height=26\n\
Font=12\n\
MaxLen=32\n\
Password=1\n\
$Text=\n\
\n\
[SubmitBtn]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=16\n\
Top=172\n\
Width=140\n\
Height=32\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=SIGN IN\n\
Script=LoginSubmit()\n\
\n\
[StatusText]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=16\n\
Top=218\n\
Width=328\n\
Height=24\n\
Font=12\n\
Color=255,255,255\n\
$Text=\n";

pub(crate) fn login_layout() -> LayoutDoc {
    parse_layout(LOGIN_INI, LOGIN_SCREEN_HASH)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubmitAttempt {
    Ready(RealmEntry, String, String),
    EmptyCredentials,
    Ignored,
}

/// Realm selection and sign-in state paired with the DawnUI login screen.
pub struct LoginScreen {
    catalog: RealmCatalog,
    realms: Vec<RealmEntry>,
    selected: usize,
    pending: bool,
    remember_account: bool,
    mini_keyboard: bool,
    status: String,
    config_path: Option<PathBuf>,
}

impl LoginScreen {
    pub(crate) fn draw_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        viewport: (i32, i32),
    ) {
        if is_effectively_hidden(screen, screen.root) {
            return;
        }
        if screen.hash == LEGACY_LOGIN_HASH {
            let items: Vec<String> = self.realms.iter().map(|r| r.name.clone()).collect();
            let selected = (!items.is_empty()).then_some(self.selected);
            draw_legacy_list(screen, part, "LastSelList", &items, selected, true);
            return;
        }
        if has_legacy_sprite(screen) {
            return;
        }
        prepend_panel_and_edit_backgrounds(
            screen,
            part,
            viewport,
            [20, 24, 34, 255],
            [110, 124, 150, 255],
            &["AccountEdit", "PasswordEdit"],
        );
    }

    pub(crate) fn draw_realm_select_overlay(&self, screen: &OpenScreen, part: &mut DrawList) {
        if screen.hash != LEGACY_REALM_SELECT_HASH || is_effectively_hidden(screen, screen.root) {
            return;
        }
        let regions = if self.realms.is_empty() {
            Vec::new()
        } else {
            vec!["Cụm máy chủ".to_string()]
        };
        let region_sel = (!regions.is_empty()).then_some(0);
        draw_legacy_list(screen, part, "RegionList", &regions, region_sel, false);

        let items: Vec<String> = self.realms.iter().map(|r| r.name.clone()).collect();
        let selected = (!items.is_empty()).then_some(self.selected);
        draw_legacy_list(screen, part, "ServerList", &items, selected, true);
    }

    pub fn new(realms: Vec<RealmEntry>, config_path: Option<PathBuf>) -> Self {
        Self::with_catalog(RealmCatalog::from_flat(realms), config_path)
    }

    pub fn with_catalog(catalog: RealmCatalog, config_path: Option<PathBuf>) -> Self {
        let realms = catalog.all_realms();
        let mut remember_account = false;
        let selected = config_path
            .as_ref()
            .filter(|p| p.exists())
            .and_then(|path| {
                let cfg = AppConfig::from_file_or_default(path);
                remember_account = cfg
                    .get_extra_value("login", "remember_account")
                    .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
                let last_id = cfg.get_extra_value("login", "last_realm_id")?;
                realms.iter().position(|r| r.id == last_id)
            })
            .unwrap_or(0);
        Self {
            catalog,
            realms,
            selected,
            pending: false,
            remember_account,
            mini_keyboard: false,
            status: String::new(),
            config_path,
        }
    }

    pub fn catalog(&self) -> &RealmCatalog {
        &self.catalog
    }

    pub fn toggle_remember(&mut self) {
        self.remember_account = !self.remember_account;
    }

    pub fn toggle_mini_keyboard(&mut self) {
        self.mini_keyboard = !self.mini_keyboard;
        self.status = if self.mini_keyboard {
            "VIRTUAL KEYBOARD NOT SUPPORTED".into()
        } else {
            String::new()
        };
    }

    pub fn select_realm_at(&mut self, screen: &OpenScreen, pos: PointI) -> bool {
        if self.pending || self.realms.is_empty() {
            return false;
        }
        let list_name = match screen.hash {
            LEGACY_LOGIN_HASH => "LastSelList",
            LEGACY_REALM_SELECT_HASH => "ServerList",
            _ => return false,
        };
        let Some(list_id) = screen.tree.find(list_name) else {
            return false;
        };
        let Some(widget) = screen.tree.widget(list_id) else {
            return false;
        };
        if is_effectively_hidden(screen, list_id) || !widget.absolute.contains(pos) {
            return false;
        }
        let Some(spec) = list_spec(widget) else {
            return false;
        };
        let items: Vec<String> = self.realms.iter().map(|r| r.name.clone()).collect();
        let mut model = ListModel::new(spec, items, widget.absolute.height);
        model.select(self.selected);
        for row in model.visible_rows(widget.absolute) {
            if row.rect.contains(pos) && row.index < self.realms.len() {
                self.selected = row.index;
                return true;
            }
        }
        false
    }

    pub fn sync_widgets(&self, screen: &mut OpenScreen) {
        let realm_name = self
            .realms
            .get(self.selected)
            .map(|r| r.name.as_str())
            .unwrap_or("NO REALMS");
        if let Some(id) = screen.tree.find("RealmLabel") {
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget.props.insert("$Text", RawValue::text(realm_name));
            }
        }
        if let Some(id) = screen.tree.find("StatusText") {
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget
                    .props
                    .insert("$Text", RawValue::text(self.status.as_str()));
            }
        }
        for name in ["SubmitBtn", "Login"] {
            if let Some(id) = screen.tree.find(name) {
                if let Some(widget) = screen.tree.widget_mut(id) {
                    widget.flags.set(WidgetFlags::DISABLED, self.pending);
                }
            }
        }
        if let Some(id) = screen.tree.find("Remember") {
            screen.set_button_checked(id, self.remember_account);
        }
        if let Some(id) = screen.tree.find("MiniKeyboard") {
            screen.set_button_checked(id, self.mini_keyboard);
        }
    }

    pub fn sync_realm_select_widgets(&self, screen: &mut OpenScreen) {
        let region_name = self
            .catalog
            .regions
            .first()
            .map(|r| r.name.as_str())
            .unwrap_or("NO REALMS");
        if let Some(id) = screen.tree.find("SelRegionText") {
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget.props.insert("$Text", RawValue::text(region_name));
            }
        }
    }

    pub fn step_realm(&mut self, delta: isize) {
        if !self.pending && !self.realms.is_empty() {
            let len = self.realms.len() as isize;
            self.selected = (self.selected as isize + delta).rem_euclid(len) as usize;
        }
    }

    pub fn try_submit_attempt(&mut self, screen: &mut OpenScreen) -> SubmitAttempt {
        if self.pending || self.realms.is_empty() {
            return SubmitAttempt::Ignored;
        }

        let account_id = screen
            .tree
            .find("AccountEdit")
            .or_else(|| screen.tree.find("Account"));
        let password_id = screen
            .tree
            .find("PasswordEdit")
            .or_else(|| screen.tree.find("Password"));
        let account = account_id
            .map(|id| screen.edit_value(id))
            .unwrap_or_default();
        let password = password_id
            .map(|id| screen.edit_value(id))
            .unwrap_or_default();

        if let Some(id) = password_id {
            screen.clear_edit(id);
        }

        if account.trim().is_empty() || password.is_empty() {
            self.status = "ENTER ACCOUNT AND PASSWORD".into();
            return SubmitAttempt::EmptyCredentials;
        }

        let realm = self.realms[self.selected].clone();
        if let Some(path) = self.config_path.as_ref() {
            let mut cfg = AppConfig::from_file_or_default(path);
            cfg.set_extra_value("login", "last_realm_id", &realm.id);
            cfg.set_extra_value(
                "login",
                "remember_account",
                if self.remember_account { "1" } else { "0" },
            );
            let _ = cfg.save_to_file(path);
        }

        self.pending = true;
        self.status = "SIGNING IN...".into();
        SubmitAttempt::Ready(realm, account, password)
    }

    pub fn try_prepare_submit(
        &mut self,
        screen: &mut OpenScreen,
    ) -> Option<(RealmEntry, String, String)> {
        match self.try_submit_attempt(screen) {
            SubmitAttempt::Ready(realm, account, password) => Some((realm, account, password)),
            SubmitAttempt::EmptyCredentials | SubmitAttempt::Ignored => None,
        }
    }

    pub fn on_auth_failed(&mut self, message: &str) {
        self.pending = false;
        self.status = message.to_string();
    }

    pub fn on_auth_verified(&mut self) {
        self.status = "AUTHENTICATED".into();
    }
}

fn is_effectively_hidden(screen: &OpenScreen, id: WidgetId) -> bool {
    if screen
        .tree
        .widget(screen.root)
        .is_none_or(|root| root.flags.contains(WidgetFlags::HIDDEN))
    {
        return true;
    }
    let mut cur = Some(id);
    let mut depth = 0usize;
    while let Some(wid) = cur {
        if depth > 128 {
            return true;
        }
        let Some(widget) = screen.tree.widget(wid) else {
            return true;
        };
        if widget.flags.contains(WidgetFlags::HIDDEN) {
            return true;
        }
        cur = widget.parent;
        depth += 1;
    }
    false
}

fn draw_legacy_list(
    screen: &OpenScreen,
    part: &mut DrawList,
    list_name: &str,
    items: &[String],
    selected: Option<usize>,
    draw_sel_ring: bool,
) {
    let Some(list_id) = screen.tree.find(list_name) else {
        return;
    };
    let Some(widget) = screen.tree.widget(list_id) else {
        return;
    };
    if is_effectively_hidden(screen, list_id) || widget.absolute.is_empty() {
        return;
    }
    let Some(spec) = list_spec(widget) else {
        return;
    };
    let font = spec.font;
    let rect = widget.absolute;
    let indent = widget.props.get_i32("ItemTextInent").unwrap_or(0).max(0);
    let mut model = ListModel::new(spec, items.to_vec(), rect.height);
    if let Some(sel) = selected {
        if !model.is_empty() {
            model.select(sel);
        }
    }
    let rows = model.visible_rows(rect);
    if draw_sel_ring {
        if let Some(sel_spec) = screen
            .tree
            .find("SelItemImage")
            .and_then(|id| screen.tree.widget(id))
            .and_then(image_spec)
        {
            for row in rows.iter().filter(|r| model.selected == Some(r.index)) {
                let ring_dst = RectI::new(row.rect.x, row.rect.y, row.rect.width, 25);
                part.items.push(DrawItem::Quad(UiQuad {
                    widget: list_id,
                    key: sel_spec.key,
                    dst: ring_dst,
                    tint: sel_spec.tint,
                    scissor: widget.clip,
                    stretch: sel_spec.stretch,
                    src: None,
                }));
                part.stats.quads += 1;
            }
        }
    }
    let indented_rows: Vec<_> = rows
        .into_iter()
        .map(|mut row| {
            row.rect = RectI::new(
                row.rect.x + indent,
                row.rect.y,
                (row.rect.width - indent).max(1),
                row.rect.height,
            );
            row
        })
        .collect();
    append_list_rows(part, list_id, &indented_rows, font, 0, 1, widget.clip);
}

pub(crate) const LEGACY_BG_SECTIONS: [&str; 7] = [
    "Init", "Login", "Login2", "Login3", "Login4", "Login5", "Login6",
];

pub(crate) fn hide_legacy_widget(screen: &mut OpenScreen, name: &str) {
    if let Some(id) = screen.tree.find(name) {
        if let Some(widget) = screen.tree.widget_mut(id) {
            widget.flags.set(WidgetFlags::HIDDEN, true);
            widget.flags.set(WidgetFlags::INTERACTIVE, false);
        }
    }
}

pub(crate) fn bind_legacy_widget(
    screen: &mut OpenScreen,
    name: &str,
    class: WndClass,
    script: Option<&str>,
) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    let Some(widget) = screen.tree.widget_mut(id) else {
        return;
    };
    if matches!(widget.class, WndClass::WndWindow | WndClass::WndText) {
        widget.class = class;
    }
    let interactive = is_interactive_class(&widget.class);
    widget.flags.set(WidgetFlags::INTERACTIVE, interactive);
    if let Some(script_text) = script {
        widget.props.insert("Script", RawValue::text(script_text));
    }
}

pub(crate) fn bind_legacy_login_bg_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_LOGIN_BG_HASH {
        return;
    }
    bind_legacy_widget(screen, "VersionText", WndClass::WndText, None);
    select_legacy_login_bg(screen, "Init");
}

pub(crate) fn select_legacy_login_bg(screen: &mut OpenScreen, active_section: &str) {
    if screen.hash != LEGACY_LOGIN_BG_HASH {
        return;
    }
    let target = if screen.tree.find(active_section).is_some() {
        active_section
    } else {
        "Init"
    };
    for name in LEGACY_BG_SECTIONS {
        if let Some(id) = screen.tree.find(name) {
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget.flags.set(WidgetFlags::PENETRABLE, true);
                widget
                    .flags
                    .set(WidgetFlags::HIDDEN, !name.eq_ignore_ascii_case(target));
            }
        }
    }
}

pub(crate) fn bind_legacy_login_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_LOGIN_HASH {
        return;
    }
    // `z_unpacked.exe` `KUiLogin::LoadScheme` (0x00661f13..0x0066212c) loads [Main],
    // [Remember], [MiniKeyboard] — never SRD security-detector overlays or [SelItemImage].
    for hidden_name in [
        "Main_SRD",
        "Remember_SRD",
        "MiniKeyboard_SRD",
        "btnUpdateDetector",
        "btnDetectSecurityRisk",
        "droplistDetectionFrequency",
        "droplistDetectionFrequency_Edit",
        "droplistDetectionFrequency_List",
        "SelItemImage",
    ] {
        hide_legacy_widget(screen, hidden_name);
    }
    bind_legacy_widget(screen, "Account", WndClass::WndEdit, None);
    bind_legacy_widget(screen, "Password", WndClass::WndEdit, None);
    if let Some(id) = screen.tree.find("Password") {
        if let Some(widget) = screen.tree.widget_mut(id) {
            // `0x7676fac8[Password]` declares `Type=1` (`EditType::Number`), which would
            // reject alphanumeric passwords; override to `Type=0` (`EditType::Any`) + masked.
            widget.props.insert("Password", RawValue::text("1"));
            widget.props.insert("Type", RawValue::text("0"));
        }
    }
    bind_legacy_widget(
        screen,
        "Login",
        WndClass::WndButton,
        Some(SCRIPT_LOGIN_SUBMIT),
    );
    bind_legacy_widget(
        screen,
        "Cancel",
        WndClass::WndButton,
        Some(SCRIPT_LOGIN_CANCEL),
    );
    bind_legacy_widget(
        screen,
        "Remember",
        WndClass::WndButton,
        Some(SCRIPT_TOGGLE_REMEMBER),
    );
    bind_legacy_widget(
        screen,
        "MiniKeyboard",
        WndClass::WndButton,
        Some(SCRIPT_TOGGLE_MINI_KEYBOARD),
    );
    bind_legacy_widget(
        screen,
        "btnBackSvrSel",
        WndClass::WndButton,
        Some(SCRIPT_OPEN_REALM_SELECT),
    );
    bind_legacy_widget(screen, "LastSelList", WndClass::WndList, None);
    bind_legacy_widget(
        screen,
        "txtRememberBtn",
        WndClass::WndLabeledBtn,
        Some(SCRIPT_TOGGLE_REMEMBER),
    );
    bind_legacy_widget(
        screen,
        "txtMiniKeyboardBtn",
        WndClass::WndLabeledBtn,
        Some(SCRIPT_TOGGLE_MINI_KEYBOARD),
    );
}

pub(crate) fn bind_legacy_realm_select_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_REALM_SELECT_HASH {
        return;
    }
    hide_legacy_widget(screen, "SelItemImage");
    bind_legacy_widget(screen, "SelRegionText", WndClass::WndText, None);
    for name in ["RegionList", "NewList", "ServerList"] {
        bind_legacy_widget(screen, name, WndClass::WndList, None);
    }
    bind_legacy_widget(
        screen,
        "Login",
        WndClass::WndButton,
        Some(SCRIPT_REALM_CONFIRM),
    );
    bind_legacy_widget(
        screen,
        "Cancel",
        WndClass::WndButton,
        Some(SCRIPT_REALM_CANCEL),
    );
    bind_legacy_widget(
        screen,
        "BtnNextPage",
        WndClass::WndLabeledBtn,
        Some(SCRIPT_REALM_NEXT),
    );
    bind_legacy_widget(
        screen,
        "BtnPreviousPage",
        WndClass::WndLabeledBtn,
        Some(SCRIPT_REALM_PREV),
    );
}
