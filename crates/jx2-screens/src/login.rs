use std::path::PathBuf;

use jx2_app::config::AppConfig;
use jx2_ui::layout::RawValue;
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{parse_layout, DrawList, LayoutDoc, OpenScreen};

use crate::bishop_session::RealmEntry;
use crate::role_select::prepend_panel_and_edit_backgrounds;

pub const LOGIN_SCREEN_HASH: u32 = 0x4A58_3507;

pub(crate) const SCRIPT_REALM_PREV: &str = "RealmPrev()";
pub(crate) const SCRIPT_REALM_NEXT: &str = "RealmNext()";
pub(crate) const SCRIPT_LOGIN_SUBMIT: &str = "LoginSubmit()";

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

/// Realm selection and sign-in state paired with the DawnUI login screen.
pub struct LoginScreen {
    realms: Vec<RealmEntry>,
    selected: usize,
    pending: bool,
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
        prepend_panel_and_edit_backgrounds(
            screen,
            part,
            viewport,
            [20, 24, 34, 255],
            [110, 124, 150, 255],
            &["AccountEdit", "PasswordEdit"],
        );
    }

    pub fn new(realms: Vec<RealmEntry>, config_path: Option<PathBuf>) -> Self {
        let selected = config_path
            .as_ref()
            .filter(|p| p.exists())
            .and_then(|path| {
                let cfg = AppConfig::from_file_or_default(path);
                let last_id = cfg.get_extra_value("login", "last_realm_id")?;
                realms.iter().position(|r| r.id == last_id)
            })
            .unwrap_or(0);
        Self {
            realms,
            selected,
            pending: false,
            status: String::new(),
            config_path,
        }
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
        if let Some(id) = screen.tree.find("SubmitBtn") {
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget.flags.set(WidgetFlags::DISABLED, self.pending);
            }
        }
    }

    pub fn step_realm(&mut self, delta: isize) {
        if !self.pending && !self.realms.is_empty() {
            let len = self.realms.len() as isize;
            self.selected = (self.selected as isize + delta).rem_euclid(len) as usize;
        }
    }

    pub fn try_prepare_submit(
        &mut self,
        screen: &mut OpenScreen,
    ) -> Option<(RealmEntry, String, String)> {
        if self.pending || self.realms.is_empty() {
            return None;
        }

        let account_id = screen.tree.find("AccountEdit");
        let password_id = screen.tree.find("PasswordEdit");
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
            return None;
        }

        let realm = self.realms[self.selected].clone();
        if let Some(path) = self.config_path.as_ref() {
            let mut cfg = AppConfig::from_file_or_default(path);
            cfg.set_extra_value("login", "last_realm_id", &realm.id);
            let _ = cfg.save_to_file(path);
        }

        self.pending = true;
        self.status = "SIGNING IN...".into();
        Some((realm, account, password))
    }

    pub fn on_auth_failed(&mut self, message: &str) {
        self.pending = false;
        self.status = message.to_string();
    }

    pub fn on_auth_verified(&mut self) {
        self.status = "AUTHENTICATED".into();
    }
}
