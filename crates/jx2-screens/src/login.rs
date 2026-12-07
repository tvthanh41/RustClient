use std::path::PathBuf;

use jx2_app::config::AppConfig;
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
    last_realm_click: Option<(RealmClickTarget, u32)>,
    pending: bool,
    remember_account: bool,
    saved_account: Option<String>,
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
            let items: Vec<String> = self
                .active_servers()
                .iter()
                .map(|r| r.name.clone())
                .collect();
            let selected = (!items.is_empty()).then_some(self.selected_server);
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
        let regions: Vec<String> = self
            .catalog
            .regions
            .iter()
            .map(|r| r.name.clone())
            .collect();
        let region_sel = (!regions.is_empty()).then_some(self.selected_region);
        draw_legacy_list(screen, part, "RegionList", &regions, region_sel, false);

        let servers: Vec<String> = self
            .active_servers()
            .iter()
            .map(|r| r.name.clone())
            .collect();
        let server_sel = (!servers.is_empty()).then_some(self.selected_server);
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
        Self {
            catalog,
            selected_region,
            selected_server,
            last_realm_click: None,
            pending: false,
            remember_account,
            saved_account,
            mini_keyboard: false,
            status: String::new(),
            config_path,
        }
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
        self.status = if self.mini_keyboard {
            "VIRTUAL KEYBOARD NOT SUPPORTED".into()
        } else {
            String::new()
        };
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
                let count = self.active_servers().len();
                if let Some(index) = hit_test_legacy_list(screen, "LastSelList", count, pos) {
                    self.selected_server = index;
                    RealmClickOutcome::Selected
                } else {
                    RealmClickOutcome::None
                }
            }
            LEGACY_REALM_SELECT_HASH => {
                if let Some(region_idx) =
                    hit_test_legacy_list(screen, "RegionList", self.catalog.regions.len(), pos)
                {
                    self.selected_region = region_idx;
                    self.selected_server = 0;
                    self.last_realm_click = None;
                    return RealmClickOutcome::Selected;
                }
                if let Some(server_idx) =
                    hit_test_legacy_list(screen, "ServerList", self.active_servers().len(), pos)
                {
                    self.selected_server = server_idx;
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
    }

    pub fn step_realm(&mut self, delta: isize) {
        self.last_realm_click = None;
        let servers_len = self.active_servers().len();
        if !self.pending && servers_len > 0 {
            let len = servers_len as isize;
            self.selected_server = (self.selected_server as isize + delta).rem_euclid(len) as usize;
        }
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
        self.saved_account = if self.remember_account {
            Some(account.clone())
        } else {
            None
        };
        if let Some(path) = self.config_path.as_ref() {
            let mut cfg = AppConfig::from_file_or_default(path);
            cfg.set_extra_value("login", "last_realm_id", &realm.id);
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
