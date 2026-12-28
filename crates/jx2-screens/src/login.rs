use std::path::PathBuf;

use jx2_app::config::AppConfig;
use jx2_app::user_settings::UiCommonConfig;
use jx2_ui::layout::{RawValue, WndClass};
use jx2_ui::render::append_list_rows;
use jx2_ui::tree::{Widget, WidgetFlags};
use jx2_ui::widgets::image::image_spec;
use jx2_ui::widgets::is_interactive_class;
use jx2_ui::widgets::list::{list_spec, ListRow};
use jx2_ui::{
    parse_layout, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RectI, UiQuad, WidgetId,
};

use crate::bishop_session::{RealmCatalog, RealmEntry, RealmRegion};
use crate::role_select::{has_legacy_sprite, prepend_panel_and_edit_backgrounds};

pub const LOGIN_SCREEN_HASH: u32 = 0x4A58_3507;
pub const LEGACY_LOGIN_HASH: u32 = 0x7676_fac8;
pub const LEGACY_LOGIN_BG_HASH: u32 = 0x46ef_3b3b;
pub const LEGACY_REALM_SELECT_HASH: u32 = 0x2a89_b2eb;
/// Hash of `\ui\第三版\logo.ini` (`KUiLogo` boot splash, `update_c.pak`).
pub const LEGACY_LOGO_HASH: u32 = 0x1085_8ae1;

pub const fn is_login_hash(hash: u32) -> bool {
    hash == LOGIN_SCREEN_HASH || hash == LEGACY_LOGIN_HASH
}

pub const fn is_realm_select_hash(hash: u32) -> bool {
    hash == LEGACY_REALM_SELECT_HASH
}

/// Selects the active `Logo_BigCenter_*` section from rootless `logo.ini` and binds it as `WndImage`.
pub fn prepare_legacy_logo_layout(doc: &LayoutDoc, viewport: (i32, i32)) -> LayoutDoc {
    let target = match viewport.0 {
        1920.. => "Logo_BigCenter_1920",
        1280.. => "Logo_BigCenter_1280",
        1024.. => "Logo_BigCenter_1024",
        _ => "Logo_BigCenter_800",
    };
    let idx = doc
        .index_of(target)
        .or_else(|| doc.index_of("Logo_BigCenter_800"))
        .or_else(|| (!doc.sections.is_empty()).then_some(0));
    let Some(idx) = idx else {
        return doc.clone();
    };
    let mut section = doc.sections[idx].clone();
    section.class = WndClass::WndImage;
    section.type_declared = true;
    section.parent = None;
    section.parent_index = None;
    section.implicit_parent = false;
    section.explicit.insert("Disable", RawValue::raw(*b"0"));
    if let Some(resolved) = section.resolved.as_mut() {
        resolved.insert("Disable", RawValue::raw(*b"0"));
    }
    LayoutDoc {
        hash: doc.hash,
        sections: vec![section],
        root: Some(0),
        warnings: doc.warnings.clone(),
    }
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
pub const MAX_RECENT_REALMS: usize = 7;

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

pub const DOUBLE_CLICK_MS: u32 = 450;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RealmClickOutcome {
    None,
    Selected,
    DoubleClickedConfirm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RealmClickTarget {
    Server(usize, usize),
    NewServer(usize),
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
    selected_region: usize,
    selected_server: usize,
    server_scroll_offset: usize,
    recent_realms: Vec<(usize, usize)>,
    last_realm_click: Option<(RealmClickTarget, u32)>,
    pending: bool,
    remember_account: bool,
    saved_account: Option<String>,
    mini_keyboard: bool,
    status: String,
    config_path: Option<PathBuf>,
    ui_common_path: Option<PathBuf>,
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
            let items: Vec<String> = self
                .recent_realms
                .iter()
                .filter_map(|&(r_idx, s_idx)| {
                    self.catalog
                        .regions
                        .get(r_idx)
                        .and_then(|reg| reg.servers.get(s_idx))
                        .map(|s| s.name.clone())
                })
                .take(MAX_RECENT_REALMS)
                .collect();
            let selected = self
                .recent_realms
                .iter()
                .position(|&(r, s)| r == self.selected_region && s == self.selected_server)
                .filter(|&idx| idx < items.len());
            draw_legacy_list(screen, part, "LastSelList", &items, selected, true);
            if self.mini_keyboard {
                draw_mini_keyboard_overlay(part, viewport);
            }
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
        let regions: Vec<String> = self
            .catalog
            .regions
            .iter()
            .map(|r| r.name.clone())
            .collect();
        let region_sel = (!regions.is_empty()).then_some(self.selected_region);
        draw_legacy_list(screen, part, "RegionList", &regions, region_sel, false);

        let all_servers = self.active_servers();
        let scroll_offset =
            realm_scroll_offset(screen, self.server_scroll_offset, all_servers.len());
        let servers: Vec<String> = all_servers[scroll_offset..]
            .iter()
            .map(|r| r.name.clone())
            .collect();
        let server_sel = (!servers.is_empty() && self.selected_server >= scroll_offset)
            .then_some(self.selected_server - scroll_offset);
        draw_legacy_list(screen, part, "ServerList", &servers, server_sel, true);

        let top_servers: Vec<String> = self
            .catalog
            .top_servers
            .iter()
            .map(|t| t.entry.name.clone())
            .collect();
        let top_sel = self.catalog.top_servers.iter().position(|t| {
            t.region_index == self.selected_region && t.server_index == self.selected_server
        });
        draw_legacy_list(screen, part, "NewList", &top_servers, top_sel, false);
    }

    pub fn new(realms: Vec<RealmEntry>, config_path: Option<PathBuf>) -> Self {
        Self::with_catalog(RealmCatalog::from_flat(realms), config_path)
    }

    pub fn with_catalog(catalog: RealmCatalog, config_path: Option<PathBuf>) -> Self {
        let mut remember_account = false;
        let mut saved_account = None;
        let last_realm_id = config_path
            .as_ref()
            .filter(|p| p.exists())
            .and_then(|path| {
                let cfg = AppConfig::from_file_or_default(path);
                let remember_raw = cfg.get_extra_value("login", "remember_account");
                remember_account =
                    remember_raw.is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
                let account_val = cfg
                    .get_extra_value("login", "account")
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .map(str::to_string);
                if remember_account || (remember_raw.is_none() && account_val.is_some()) {
                    saved_account = account_val;
                    if saved_account.is_some() {
                        remember_account = true;
                    }
                }
                cfg.get_extra_value("login", "last_realm_id")
                    .map(str::to_string)
            });
        let (selected_region, selected_server) = last_realm_id
            .as_deref()
            .and_then(|last_id| {
                catalog.regions.iter().enumerate().find_map(|(r_idx, reg)| {
                    reg.servers
                        .iter()
                        .position(|s| s.id == last_id)
                        .map(|s_idx| (r_idx, s_idx))
                })
            })
            .unwrap_or_else(|| {
                catalog
                    .regions
                    .iter()
                    .position(|r| !r.servers.is_empty())
                    .map(|r_idx| (r_idx, 0))
                    .unwrap_or((0, 0))
            });
        let mut recent_realms: Vec<(usize, usize)> = Vec::with_capacity(MAX_RECENT_REALMS);
        if let Some(path) = config_path.as_ref().filter(|p| p.exists()) {
            let cfg = AppConfig::from_file_or_default(path);
            for slot in 0..MAX_RECENT_REALMS {
                let key = format!("last_sel_{slot}");
                if let Some(id) = cfg.get_extra_value("login", &key) {
                    if let Some(pos) =
                        catalog.regions.iter().enumerate().find_map(|(r_idx, reg)| {
                            reg.servers
                                .iter()
                                .position(|s| s.id == id)
                                .map(|s_idx| (r_idx, s_idx))
                        })
                    {
                        if !recent_realms.contains(&pos) {
                            recent_realms.push(pos);
                        }
                    }
                }
            }
        }
        if !recent_realms.contains(&(selected_region, selected_server))
            && catalog
                .regions
                .get(selected_region)
                .is_some_and(|r| selected_server < r.servers.len())
        {
            recent_realms.insert(0, (selected_region, selected_server));
            recent_realms.truncate(MAX_RECENT_REALMS);
        }
        Self {
            catalog,
            selected_region,
            selected_server,
            server_scroll_offset: 0,
            recent_realms,
            last_realm_click: None,
            pending: false,
            remember_account,
            saved_account,
            mini_keyboard: false,
            status: String::new(),
            config_path,
            ui_common_path: None,
        }
    }

    pub fn set_ui_common_path(&mut self, path: PathBuf) {
        self.ui_common_path = Some(path);
    }

    pub fn catalog(&self) -> &RealmCatalog {
        &self.catalog
    }

    pub fn selected_region_index(&self) -> usize {
        self.selected_region
    }

    pub fn selected_server_index(&self) -> usize {
        self.selected_server
    }

    pub fn selected_realm(&self) -> Option<&RealmEntry> {
        self.active_servers().get(self.selected_server)
    }

    fn active_region(&self) -> Option<&RealmRegion> {
        self.catalog.regions.get(self.selected_region)
    }

    fn active_servers(&self) -> &[RealmEntry] {
        self.active_region()
            .map(|r| r.servers.as_slice())
            .unwrap_or(&[])
    }

    pub fn toggle_remember(&mut self) {
        self.remember_account = !self.remember_account;
    }

    pub fn toggle_mini_keyboard(&mut self) {
        self.mini_keyboard = !self.mini_keyboard;
        if self.status == "VIRTUAL KEYBOARD NOT SUPPORTED" {
            self.status.clear();
        }
    }

    pub fn is_mini_keyboard_open(&self) -> bool {
        self.mini_keyboard
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn recent_realm_entries(&self) -> Vec<&RealmEntry> {
        self.recent_realms
            .iter()
            .filter_map(|&(r_idx, s_idx)| {
                self.catalog
                    .regions
                    .get(r_idx)
                    .and_then(|reg| reg.servers.get(s_idx))
            })
            .take(MAX_RECENT_REALMS)
            .collect()
    }

    fn record_recent_realm(&mut self, region: usize, server: usize) {
        if !self
            .catalog
            .regions
            .get(region)
            .is_some_and(|r| server < r.servers.len())
        {
            return;
        }
        self.recent_realms.retain(|&pair| pair != (region, server));
        self.recent_realms.insert(0, (region, server));
        self.recent_realms.truncate(MAX_RECENT_REALMS);
    }

    pub fn select_realm_at(
        &mut self,
        screen: &OpenScreen,
        pos: PointI,
        now_ms: u32,
    ) -> RealmClickOutcome {
        if self.pending {
            self.last_realm_click = None;
            return RealmClickOutcome::None;
        }
        match screen.hash {
            LEGACY_LOGIN_HASH => {
                self.last_realm_click = None;
                let count = self.recent_realms.len().min(MAX_RECENT_REALMS);
                if let Some(index) = hit_test_legacy_list(screen, "LastSelList", count, pos) {
                    if let Some(&(r_idx, s_idx)) = self.recent_realms.get(index) {
                        self.selected_region = r_idx;
                        self.selected_server = s_idx;
                        return RealmClickOutcome::Selected;
                    }
                }
                RealmClickOutcome::None
            }
            LEGACY_REALM_SELECT_HASH => {
                if let Some(region_idx) =
                    hit_test_legacy_list(screen, "RegionList", self.catalog.regions.len(), pos)
                {
                    self.selected_region = region_idx;
                    self.selected_server = 0;
                    self.server_scroll_offset = 0;
                    self.record_recent_realm(self.selected_region, self.selected_server);
                    self.last_realm_click = None;
                    return RealmClickOutcome::Selected;
                }
                if let Some(scroll_id) = screen.tree.find("Scroll") {
                    if let Some(scroll_w) = screen.tree.widget(scroll_id) {
                        if !is_effectively_hidden(screen, scroll_id)
                            && !scroll_w.absolute.is_empty()
                            && scroll_w.absolute.contains(pos)
                        {
                            let page_size = server_list_page_size(screen);
                            let thumb_rect = screen
                                .tree
                                .find("Scroll_Btn")
                                .and_then(|bid| screen.tree.widget(bid))
                                .map(|bw| bw.absolute);
                            if let Some(thumb) = thumb_rect.filter(|r| !r.is_empty()) {
                                if pos.y < thumb.y {
                                    self.page_realms(-1, page_size);
                                } else if pos.y >= thumb.y + thumb.height {
                                    self.page_realms(1, page_size);
                                } else if let Some(model) = screen.scrolls().model(scroll_id) {
                                    self.server_scroll_offset = model.pos.max(0) as usize;
                                }
                            } else if let Some(model) = screen.scrolls().model(scroll_id) {
                                self.server_scroll_offset = model.pos.max(0) as usize;
                            }
                            self.last_realm_click = None;
                            return RealmClickOutcome::Selected;
                        }
                    }
                }
                let servers_len = self.active_servers().len();
                let scroll_offset =
                    realm_scroll_offset(screen, self.server_scroll_offset, servers_len);
                let visible_servers = servers_len.saturating_sub(scroll_offset);
                if let Some(vis_idx) =
                    hit_test_legacy_list(screen, "ServerList", visible_servers, pos)
                {
                    let server_idx = scroll_offset + vis_idx;
                    self.server_scroll_offset = scroll_offset;
                    self.selected_server = server_idx;
                    self.record_recent_realm(self.selected_region, self.selected_server);
                    return self.record_confirmable_click(
                        RealmClickTarget::Server(self.selected_region, server_idx),
                        now_ms,
                    );
                }
                if let Some(top_idx) =
                    hit_test_legacy_list(screen, "NewList", self.catalog.top_servers.len(), pos)
                {
                    if let Some(top) = self.catalog.top_servers.get(top_idx) {
                        let valid = self
                            .catalog
                            .regions
                            .get(top.region_index)
                            .is_some_and(|r| top.server_index < r.servers.len());
                        if valid {
                            self.selected_region = top.region_index;
                            self.selected_server = top.server_index;
                            self.record_recent_realm(self.selected_region, self.selected_server);
                            return self.record_confirmable_click(
                                RealmClickTarget::NewServer(top_idx),
                                now_ms,
                            );
                        }
                    }
                }
                self.last_realm_click = None;
                RealmClickOutcome::None
            }
            _ => {
                self.last_realm_click = None;
                RealmClickOutcome::None
            }
        }
    }

    fn record_confirmable_click(
        &mut self,
        target: RealmClickTarget,
        now_ms: u32,
    ) -> RealmClickOutcome {
        if let Some((prev_target, prev_ms)) = self.last_realm_click {
            if prev_target == target && now_ms.wrapping_sub(prev_ms) <= DOUBLE_CLICK_MS {
                self.last_realm_click = None;
                return RealmClickOutcome::DoubleClickedConfirm;
            }
        }
        self.last_realm_click = Some((target, now_ms));
        RealmClickOutcome::Selected
    }

    pub fn sync_widgets(&self, screen: &mut OpenScreen) {
        let realm_name = self
            .selected_realm()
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

    pub fn prefill_and_focus(&self, screen: &mut OpenScreen, now_ms: u32) {
        let account_id = screen
            .tree
            .find("AccountEdit")
            .or_else(|| screen.tree.find("Account"));
        let password_id = screen
            .tree
            .find("PasswordEdit")
            .or_else(|| screen.tree.find("Password"));
        let Some(acc_id) = account_id else {
            return;
        };
        if let Some(saved) = self.saved_account.as_deref().filter(|s| !s.is_empty()) {
            if screen.edit_value(acc_id).is_empty() {
                screen.set_edit_text(acc_id, saved);
            }
        }
        let target = if !screen.edit_value(acc_id).is_empty() {
            password_id.unwrap_or(acc_id)
        } else {
            acc_id
        };
        let _ = screen.blur_edit();
        let _ = screen.focus_edit(target, now_ms);
    }

    pub fn sync_realm_select_widgets(&self, screen: &mut OpenScreen) {
        let region_name = self
            .active_region()
            .map(|r| r.name.as_str())
            .unwrap_or("NO REALMS");
        if let Some(id) = screen.tree.find("SelRegionText") {
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget.props.insert("$Text", RawValue::text(region_name));
            }
        }
        if let Some(scroll_id) = screen.tree.find("Scroll") {
            let total = self.active_servers().len();
            let page = server_list_page_size(screen);
            let max_offset = total.saturating_sub(page);
            let pos = self.server_scroll_offset.min(max_offset);
            screen.set_scroll_range(scroll_id, 0, total as i32, page as i32, pos as i32, None);
        }
    }

    pub fn step_realm(&mut self, delta: isize) {
        self.last_realm_click = None;
        let servers_len = self.active_servers().len();
        if !self.pending && servers_len > 0 {
            let len = servers_len as isize;
            self.selected_server = (self.selected_server as isize + delta).rem_euclid(len) as usize;
            self.record_recent_realm(self.selected_region, self.selected_server);
        }
    }

    pub fn page_realms(&mut self, page_delta: isize, page_size: usize) {
        let page = page_size.max(1);
        let step = (page as isize) * page_delta;
        self.step_realm(step);
        let max_offset = self.active_servers().len().saturating_sub(page);
        self.server_scroll_offset =
            (self.server_scroll_offset as isize + step).clamp(0, max_offset as isize) as usize;
    }

    pub fn try_submit_attempt(&mut self, screen: &mut OpenScreen) -> SubmitAttempt {
        if self.pending || self.selected_realm().is_none() {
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

        let Some(realm) = self.selected_realm().cloned() else {
            return SubmitAttempt::Ignored;
        };
        self.record_recent_realm(self.selected_region, self.selected_server);
        self.saved_account = if self.remember_account {
            Some(account.clone())
        } else {
            None
        };
        if let Some(path) = self.config_path.as_ref() {
            let mut cfg = AppConfig::from_file_or_default(path);
            cfg.set_extra_value("login", "last_realm_id", &realm.id);
            for (slot, &(r_idx, s_idx)) in self
                .recent_realms
                .iter()
                .take(MAX_RECENT_REALMS)
                .enumerate()
            {
                if let Some(entry) = self
                    .catalog
                    .regions
                    .get(r_idx)
                    .and_then(|reg| reg.servers.get(s_idx))
                {
                    cfg.set_extra_value("login", &format!("last_sel_{slot}"), &entry.id);
                }
            }
            cfg.set_extra_value(
                "login",
                "remember_account",
                if self.remember_account { "1" } else { "0" },
            );
            cfg.set_extra_value(
                "login",
                "account",
                self.saved_account.as_deref().unwrap_or(""),
            );
            let _ = cfg.save_to_file(path);
        }
        // Persist legacy [Login] recent-server slots while preserving [Options].
        // See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §4.2.
        if let Some(path) = self.ui_common_path.as_deref() {
            let mut ui_common = UiCommonConfig::load_or_default(path);
            for slot in 0..MAX_RECENT_REALMS {
                if let Some(&(r_idx, s_idx)) = self.recent_realms.get(slot) {
                    if let Some(entry) = self
                        .catalog
                        .regions
                        .get(r_idx)
                        .and_then(|reg| reg.servers.get(s_idx))
                    {
                        ui_common.set_login(&format!("LastSelRegion{slot}"), r_idx.to_string());
                        ui_common.set_login(&format!("LastSelServer{slot}"), s_idx.to_string());
                        ui_common.set_login(&format!("LastSelName{slot}"), &entry.name);
                        continue;
                    }
                }
                ui_common.set_login(&format!("LastSelRegion{slot}"), "-1");
                ui_common.set_login(&format!("LastSelServer{slot}"), "-1");
                ui_common.set_login(&format!("LastSelName{slot}"), "");
            }
            ui_common.set_login("SelServerRegion", self.selected_region.to_string());
            ui_common.set_login("LastGameServer", &realm.name);
            let _ = ui_common.save_atomic(path);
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
        self.last_realm_click = None;
        let trimmed = message.trim();
        self.status = if trimmed.is_empty() {
            String::new()
        } else if trimmed == "DISCONNECTED:" {
            "DISCONNECTED".into()
        } else {
            message.to_string()
        };
    }

    pub fn on_auth_verified(&mut self) {
        self.status = "AUTHENTICATED".into();
    }
}

pub(crate) fn server_list_page_size(screen: &OpenScreen) -> usize {
    let Some(list_id) = screen.tree.find("ServerList") else {
        return 1;
    };
    let Some(widget) = screen.tree.widget(list_id) else {
        return 1;
    };
    let Some(spec) = list_spec(widget) else {
        return 1;
    };
    let row_h = spec.row_height().max(1);
    let rows = (widget.absolute.height / row_h).max(1) as usize;
    let (num_cols, _) = grid_layout_props(widget);
    (rows * num_cols).max(1)
}

fn realm_scroll_offset(screen: &OpenScreen, fallback: usize, total: usize) -> usize {
    let raw = screen
        .tree
        .find("Scroll")
        .and_then(|id| screen.scrolls().model(id))
        .map(|m| m.pos.max(0) as usize)
        .unwrap_or(fallback);
    if total == 0 {
        0
    } else {
        raw.min(total - 1)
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

/// Shared cell rectangle calculation for both drawing and hit-testing multi-column lists.
pub fn grid_cell_rect(
    bounds: RectI,
    index: usize,
    total: usize,
    num_cols: usize,
    column_first: bool,
    row_height: i32,
) -> RectI {
    let cols = num_cols.max(1);
    let row_h = row_height.max(1);
    let col_w = (bounds.width / cols as i32).max(1);
    let (col, row) = if column_first {
        let rows_per_col = total.div_ceil(cols).max(1);
        (index / rows_per_col, index % rows_per_col)
    } else {
        (index % cols, index / cols)
    };
    RectI::new(
        bounds.x + (col as i32) * col_w,
        bounds.y + (row as i32) * row_h,
        col_w,
        row_h,
    )
}

fn grid_layout_props(widget: &Widget) -> (usize, bool) {
    let num_cols = widget
        .props
        .get_i32("NumColumn")
        .map(|v| v.max(1) as usize)
        .unwrap_or(1);
    let column_first = widget.props.get_bool("ColumnFirst").unwrap_or(false);
    (num_cols, column_first)
}

fn hit_test_legacy_list(
    screen: &OpenScreen,
    list_name: &str,
    item_count: usize,
    pos: PointI,
) -> Option<usize> {
    if item_count == 0 {
        return None;
    }
    let list_id = screen.tree.find(list_name)?;
    let widget = screen.tree.widget(list_id)?;
    if is_effectively_hidden(screen, list_id)
        || widget.absolute.is_empty()
        || !widget.absolute.contains(pos)
    {
        return None;
    }
    let spec = list_spec(widget)?;
    let rect = widget.absolute;
    let row_height = spec.row_height().max(1);
    let (num_cols, column_first) = grid_layout_props(widget);
    for index in 0..item_count {
        let cell = grid_cell_rect(rect, index, item_count, num_cols, column_first, row_height);
        if cell.x >= rect.x + rect.width || cell.y >= rect.y + rect.height {
            continue;
        }
        if cell.contains(pos) {
            return Some(index);
        }
    }
    None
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
    let row_height = spec.row_height().max(1);
    let (num_cols, column_first) = grid_layout_props(widget);
    let indent = widget.props.get_i32("ItemTextInent").unwrap_or(0).max(0);
    let mut rows = Vec::with_capacity(items.len());
    for (index, text) in items.iter().enumerate() {
        let cell = grid_cell_rect(rect, index, items.len(), num_cols, column_first, row_height);
        if cell.x >= rect.x + rect.width || cell.y >= rect.y + rect.height {
            continue;
        }
        let is_selected = selected == Some(index);
        rows.push(ListRow {
            index,
            text: text.clone(),
            rect: cell,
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
            background: if is_selected { spec.sel_item_bg } else { None },
        });
    }
    if draw_sel_ring {
        if let Some(sel_spec) = screen
            .tree
            .find("SelItemImage")
            .and_then(|id| screen.tree.widget(id))
            .and_then(image_spec)
        {
            for row in rows.iter().filter(|r| selected == Some(r.index)) {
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
    bind_legacy_widget(screen, "Scroll", WndClass::WndScrollBar, None);
    bind_legacy_widget(screen, "Scroll_Btn", WndClass::WndButton, None);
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

const MINI_KEYBOARD_ROWS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm<-X"];

fn mini_keyboard_rect(viewport: (i32, i32)) -> RectI {
    let w = 300;
    let h = 140;
    let x = (viewport.0 - w).max(0) / 2;
    let y = (viewport.1 - h - 40).max(0);
    RectI::new(x, y, w, h)
}

fn draw_mini_keyboard_overlay(part: &mut DrawList, viewport: (i32, i32)) {
    let bounds = mini_keyboard_rect(viewport);
    let root_id = WidgetId::new(0, 0);
    let scissor = RectI::new(0, 0, viewport.0.max(0), viewport.1.max(0));
    part.items.push(DrawItem::Quad(UiQuad {
        widget: root_id,
        key: jx2_ui::SpriteKey::SOLID,
        dst: bounds,
        tint: [22, 26, 36, 235],
        scissor,
        stretch: true,
        src: None,
    }));
    part.stats.quads += 1;
    let key_w = 26;
    let key_h = 26;
    let gap = 3;
    for (row_idx, row) in MINI_KEYBOARD_ROWS.iter().enumerate() {
        let y = bounds.y + 10 + (row_idx as i32) * (key_h + gap);
        for (col_idx, ch) in row.chars().enumerate() {
            let x = bounds.x + 10 + (col_idx as i32) * (key_w + gap);
            part.items.push(DrawItem::Quad(UiQuad {
                widget: root_id,
                key: jx2_ui::SpriteKey::SOLID,
                dst: RectI::new(x, y, key_w, key_h),
                tint: [58, 66, 86, 255],
                scissor,
                stretch: true,
                src: None,
            }));
            part.stats.quads += 1;
            let label = match ch {
                '<' => "BS".to_string(),
                '-' => "CLR".to_string(),
                'X' => "OK".to_string(),
                other => other.to_string(),
            };
            part.items.push(DrawItem::Text(jx2_ui::UiTextCmd {
                widget: root_id,
                rect: RectI::new(x, y + 6, key_w, key_h),
                text: label.into(),
                font: 12,
                color: [235, 240, 248],
                border: None,
                h_align: 1,
                v_align: 1,
                multiline: false,
                row_space: 0,
                scissor,
            }));
            part.stats.texts += 1;
        }
    }
}

impl LoginScreen {
    /// Handles a mouse click on the `KUiKeyboard` virtual keyboard overlay.
    /// Returns `true` if the click fell inside the keyboard panel.
    pub fn handle_mini_keyboard_click(
        &mut self,
        screen: &mut OpenScreen,
        viewport: (i32, i32),
        pos: PointI,
    ) -> bool {
        if !self.mini_keyboard {
            return false;
        }
        let bounds = mini_keyboard_rect(viewport);
        if pos.x < bounds.x
            || pos.y < bounds.y
            || pos.x >= bounds.x + bounds.width
            || pos.y >= bounds.y + bounds.height
        {
            return false;
        }
        let key_w = 26;
        let key_h = 26;
        let gap = 3;
        for (row_idx, row) in MINI_KEYBOARD_ROWS.iter().enumerate() {
            let y = bounds.y + 10 + (row_idx as i32) * (key_h + gap);
            for (col_idx, ch) in row.chars().enumerate() {
                let x = bounds.x + 10 + (col_idx as i32) * (key_w + gap);
                if pos.x >= x && pos.x < x + key_w && pos.y >= y && pos.y < y + key_h {
                    match ch {
                        'X' => self.mini_keyboard = false,
                        '<' => {
                            if let Some(id) = screen
                                .tree
                                .find("Password")
                                .or_else(|| screen.tree.find("PasswordEdit"))
                            {
                                let mut cur = screen.edit_value(id);
                                cur.pop();
                                screen.set_edit_text(id, &cur);
                            }
                        }
                        '-' => {
                            if let Some(id) = screen
                                .tree
                                .find("Password")
                                .or_else(|| screen.tree.find("PasswordEdit"))
                            {
                                screen.clear_edit(id);
                            }
                        }
                        key_char => {
                            if let Some(id) = screen
                                .tree
                                .find("Password")
                                .or_else(|| screen.tree.find("PasswordEdit"))
                            {
                                let mut cur = screen.edit_value(id);
                                cur.push(key_char);
                                screen.set_edit_text(id, &cur);
                            }
                        }
                    }
                    return true;
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bishop_session::ServerEndpoint;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::{DawnUiShell, LayoutLoader};

    #[test]
    fn mini_keyboard_overlay_updates_draw_stats_and_realm_scroll_syncs() {
        let mut part = DrawList::default();
        draw_mini_keyboard_overlay(&mut part, (800, 600));
        assert_eq!(part.stats.quads, 1 + 39);
        assert_eq!(part.stats.texts, 39);

        let servers: Vec<RealmEntry> = (0..10)
            .map(|i| RealmEntry {
                id: format!("r{i}"),
                name: format!("Realm {i}"),
                addr: ServerEndpoint::new("127.0.0.1", 5000),
            })
            .collect();
        let catalog = RealmCatalog {
            regions: vec![RealmRegion {
                index: 0,
                name: "Region 0".into(),
                servers,
            }],
            top_servers: Vec::new(),
        };
        let mut login = LoginScreen::with_catalog(catalog, None);
        let doc = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n\
              [SelRegionText]\n._WndType=WndText\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=20\n\
              [RegionList]\n._WndType=WndList\n._Parent=Main\nLeft=10\nTop=40\nWidth=150\nHeight=100\nRowHeight=20\n\
              [ServerList]\n._WndType=WndList\n._Parent=Main\nLeft=200\nTop=40\nWidth=150\nHeight=60\nRowHeight=20\n\
              [NewList]\n._WndType=WndList\n._Parent=Main\nLeft=400\nTop=40\nWidth=150\nHeight=60\nRowHeight=20\n\
              [Scroll]\n._WndType=WndScrollBar\n._Parent=Main\nLeft=355\nTop=40\nWidth=16\nHeight=60\nSlideBegin=0\nSlideEnd=60\n\
              [Scroll_Btn]\n._WndType=WndButton\n._Parent=Scroll\nLeft=0\nTop=0\nWidth=16\nHeight=12\n",
            LEGACY_REALM_SELECT_HASH,
        );
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![doc]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_REALM_SELECT_HASH));
        let screen = &mut shell.screens_mut()[0];
        bind_legacy_realm_select_widgets(screen);
        login.page_realms(1, 3);
        login.sync_realm_select_widgets(screen);
        let scroll_id = screen.tree.find("Scroll").expect("Scroll");
        assert_eq!(screen.scrolls().model(scroll_id).unwrap().pos, 3);

        let mut overlay = DrawList::default();
        login.draw_realm_select_overlay(screen, &mut overlay);
        assert!(overlay.texts().any(|t| t.text.as_ref() == "Realm 3"));
        assert!(!overlay.texts().any(|t| t.text.as_ref() == "Realm 0"));

        let clicked = login.select_realm_at(screen, PointI::new(210, 45), 100);
        assert_eq!(clicked, RealmClickOutcome::Selected);
        assert_eq!(login.selected_server_index(), 3);
    }
}
