//! Left Pearl (`KUiLeftPearlMain` / `Bag` / `Filter`) UI state (`FEAT-23`).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::{GameSession, GameSessionParityExt, ParityS2cEvent};
use jx2_item::{ROOM_BAG, ROOM_PEARL_BAG};
use jx2_protocol::{C2sDisassembleLeftPearl, C2sIdentifyLeftPearl, C2sQuenchLeftPearl};
use jx2_ui::item_screen::SCRIPT_F3_OPEN_LEFT_PEARL;
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{parse_layout, DawnUiShell, LayoutDoc, OpenScreen, RawValue, UiAction};
use jx2_vfs::{PakArchive, VirtualFileSystem};

use crate::host::enhance::prepare_legacy_parity_doc;
use crate::host::meridian::load_tab_rows;
use crate::host::trade::set_text_prop;
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::{set_widget_button, strip_missing_sprites};
use crate::script_bridge::OpenTarget;

pub const LEGACY_LEFT_PEARL_MAIN_HASH: u32 = 0xe1bf_0ad9; // \ui\第三版\c沧海遗珠.ini
pub const LEGACY_LEFT_PEARL_BAG_HASH: u32 = 0x2b54_2c79; // \ui\第三版\c沧海遗珠背包.ini
pub const LEGACY_LEFT_PEARL_FILTER_HASH: u32 = 0x17b7_46ac; // \ui\第三版\c沧海遗珠背包筛选器.ini
pub(crate) const LEFT_PEARL_PANEL_HASH: u32 = 0x4A58_3702;

const LEFT_PEARL_TAB_PATH: &str = r"\settings\item\left_pearl.txt";
const LEFT_PEARL_SUIT_PATH: &str = r"\settings\item\left_pearl\left_pearl_suit.txt";
const LEFT_PEARL_ATTR_PATH: &str = r"\settings\item\left_pearl\left_pearl_attr.txt";
const LEFT_PEARL_QUENCH_PATH: &str = r"\settings\item\left_pearl\left_pearl_quench.txt";
const LEFT_PEARL_QUENCH_MAX_PATH: &str = r"\settings\item\left_pearl\left_pearl_quenchmaxnum.txt";
const LEFT_PEARL_DISASM_PATH: &str = r"\settings\item\left_pearl\left_pearl_disassembly.txt";
const LEFT_PEARL_WHITELIST_PATH: &str =
    r"\settings\item\left_pearl\left_pearl_disassembly_whitelist.txt";

const SCRIPT_LP_CLOSE: &str = "__jx2_lp_close()";
const SCRIPT_LP_IDENTIFY: &str = "__jx2_lp_identify()";
const SCRIPT_LP_QUENCH: &str = "__jx2_lp_quench()";
const SCRIPT_LP_DISASSEMBLE: &str = "__jx2_lp_disassemble()";
const SCRIPT_LP_NEXT_ITEM: &str = "__jx2_lp_next_item()";
const SCRIPT_LP_TOGGLE_FILTER: &str = "__jx2_lp_toggle_filter()";
const SCRIPT_LP_FILTER_RESET: &str = "__jx2_lp_filter_reset()";
const SCRIPT_LP_FILTER_LEVEL_PREFIX: &str = "__jx2_lp_filter_level:";
const SCRIPT_LP_FILTER_SUIT_PREFIX: &str = "__jx2_lp_filter_suit:";

const LEFT_PEARL_PANEL_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=140\nTop=60\nWidth=440\nHeight=340\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=260\nHeight=22\nFont=14\nColor=255,232,160\n$Text=LEFT PEARL\n\
[close]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=370\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[pearl_identify]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=252\nWidth=124\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Identify\n\
[pearl_quench]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=152\nTop=252\nWidth=124\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Quench\n\
[peral_disassembly_commit]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=288\nTop=252\nWidth=136\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Disassemble\n\
[BtnNextPearl]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=292\nWidth=140\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next Pearl\n";

#[derive(Debug, Clone)]
pub(crate) struct LeftPearlCatalog {
    pub pearl_names: BTreeMap<(u8, u8, u16), String>,
    pub suit_count: usize,
    pub attr_count: usize,
    pub quench_steps: usize,
    pub max_quench_by_level: BTreeMap<u16, u16>,
    pub disassembly_rows: usize,
    pub whitelist: BTreeSet<(u8, u8, u16)>,
}

impl LeftPearlCatalog {
    pub fn load_from_vfs(vfs: &VirtualFileSystem) -> Self {
        let mut pearl_names = BTreeMap::new();
        for cols in load_tab_rows(vfs, LEFT_PEARL_TAB_PATH) {
            let Some(genre) = cols.get(1).and_then(|s| s.parse::<u8>().ok()) else {
                continue;
            };
            let Some(detail) = cols.get(2).and_then(|s| s.parse::<u8>().ok()) else {
                continue;
            };
            let Some(particular) = cols.get(3).and_then(|s| s.parse::<u16>().ok()) else {
                continue;
            };
            let name = cols.first().cloned().unwrap_or_default();
            pearl_names.insert((genre, detail, particular), name);
        }

        let suit_count = load_tab_rows(vfs, LEFT_PEARL_SUIT_PATH)
            .into_iter()
            .filter(|r| r.first().and_then(|s| s.parse::<i32>().ok()).is_some())
            .count();
        let attr_count = load_tab_rows(vfs, LEFT_PEARL_ATTR_PATH)
            .into_iter()
            .filter(|r| r.first().and_then(|s| s.parse::<i32>().ok()).is_some())
            .count();
        let quench_steps = load_tab_rows(vfs, LEFT_PEARL_QUENCH_PATH)
            .into_iter()
            .filter(|r| r.first().and_then(|s| s.parse::<i32>().ok()).is_some())
            .count();

        let mut max_quench_by_level = BTreeMap::new();
        for cols in load_tab_rows(vfs, LEFT_PEARL_QUENCH_MAX_PATH) {
            let (Some(lv), Some(max_q)) = (
                cols.first().and_then(|s| s.parse::<u16>().ok()),
                cols.get(1).and_then(|s| s.parse::<u16>().ok()),
            ) else {
                continue;
            };
            max_quench_by_level.insert(lv, max_q);
        }

        let disassembly_rows = load_tab_rows(vfs, LEFT_PEARL_DISASM_PATH)
            .into_iter()
            .filter(|r| r.first().and_then(|s| s.parse::<i32>().ok()).is_some())
            .count();

        let mut whitelist = BTreeSet::new();
        for cols in load_tab_rows(vfs, LEFT_PEARL_WHITELIST_PATH) {
            let (Some(g), Some(d), Some(p)) = (
                cols.first().and_then(|s| s.parse::<u8>().ok()),
                cols.get(1).and_then(|s| s.parse::<u8>().ok()),
                cols.get(2).and_then(|s| s.parse::<u16>().ok()),
            ) else {
                continue;
            };
            whitelist.insert((g, d, p));
        }

        Self {
            pearl_names,
            suit_count,
            attr_count,
            quench_steps,
            max_quench_by_level,
            disassembly_rows,
            whitelist,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct LeftPearlUiState {
    catalog: Option<LeftPearlCatalog>,
    selected_item_id: Option<u32>,
    save_blob_len: usize,
    subsystem_entries: usize,
    filter_level: Option<u8>,
    filter_suit: Option<u8>,
    status_banner: Option<String>,
}

impl LeftPearlUiState {
    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(
            hash,
            LEGACY_LEFT_PEARL_MAIN_HASH
                | LEGACY_LEFT_PEARL_BAG_HASH
                | LEGACY_LEFT_PEARL_FILTER_HASH
                | LEFT_PEARL_PANEL_HASH
        )
    }

    fn ensure_loaded(&mut self, vfs: Option<&Arc<VirtualFileSystem>>) {
        if self.catalog.is_none() {
            if let Some(vfs) = vfs {
                self.catalog = Some(LeftPearlCatalog::load_from_vfs(vfs));
            }
        }
    }

    fn close_screens(&self, shell: &mut jx2_ui::DawnUiShell) {
        let ids: Vec<_> = shell
            .screens()
            .iter()
            .filter(|s| Self::is_own_screen_hash(s.hash))
            .map(|s| s.id)
            .collect();
        for id in ids {
            let _ = shell.close(id);
        }
    }

    fn candidate_item_ids(&self, session: &GameSession) -> Vec<u32> {
        let Some(inv) = session.inventory() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for room in [ROOM_PEARL_BAG, ROOM_BAG] {
            let Some(view) = inv.room_view(room) else {
                continue;
            };
            for placed in view.cells.iter().flatten() {
                let key = (
                    placed.item.key.genre,
                    placed.item.key.detail,
                    placed.item.key.particular,
                );
                let is_pearl = placed.item.key.detail == 122
                    || self.catalog.as_ref().is_some_and(|c| {
                        c.pearl_names.contains_key(&key) || c.whitelist.contains(&key)
                    })
                    || room == ROOM_PEARL_BAG;
                if is_pearl && !out.contains(&placed.item.id) {
                    out.push(placed.item.id);
                }
            }
        }
        out
    }

    fn bind_pearl_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        for close_name in ["close", "btnClose", "BtnClose"] {
            if screen.tree.find(close_name).is_some() {
                set_widget_button(screen, close_name, Some(SCRIPT_LP_CLOSE));
            }
        }
        if screen.tree.find("pearl_identify").is_some() {
            set_widget_button(screen, "pearl_identify", Some(SCRIPT_LP_IDENTIFY));
        }
        if screen.tree.find("pearl_quench").is_some() {
            set_widget_button(screen, "pearl_quench", Some(SCRIPT_LP_QUENCH));
        }
        for name in ["pearl_disassembly", "peral_disassembly_commit"] {
            if screen.tree.find(name).is_some() {
                set_widget_button(screen, name, Some(SCRIPT_LP_DISASSEMBLE));
            }
        }
        if screen.tree.find("BtnNextPearl").is_some() {
            set_widget_button(screen, "BtnNextPearl", Some(SCRIPT_LP_NEXT_ITEM));
        }
        strip_missing_sprites(screen, |hash| {
            crate::host::sprite_exists_in_pak(pak_source, hash)
        });
        match screen.hash {
            LEGACY_LEFT_PEARL_MAIN_HASH => {
                if let Some(id) = screen.tree.find("peral_describe") {
                    if let Some(w) = screen.tree.widget_mut(id) {
                        w.props.insert("ScrollOffsetX", RawValue::text("0"));
                        w.props.insert("MultiLine", RawValue::text("1"));
                    }
                }
            }
            LEGACY_LEFT_PEARL_BAG_HASH => {
                if screen.tree.find("btnFilterWnd").is_some() {
                    set_widget_button(screen, "btnFilterWnd", Some(SCRIPT_LP_TOGGLE_FILTER));
                }
            }
            LEGACY_LEFT_PEARL_FILTER_HASH => {
                if screen.tree.find("btnReset").is_some() {
                    set_widget_button(screen, "btnReset", Some(SCRIPT_LP_FILTER_RESET));
                }
                for i in 1..=8 {
                    let name = format!("btnLevel{i}");
                    if screen.tree.find(&name).is_some() {
                        let script = format!("{SCRIPT_LP_FILTER_LEVEL_PREFIX}{i}");
                        set_widget_button(screen, &name, Some(&script));
                    }
                }
                for i in 1..=20 {
                    let name = format!("btnSuit{i}");
                    if screen.tree.find(&name).is_some() {
                        let script = format!("{SCRIPT_LP_FILTER_SUIT_PREFIX}{i}");
                        set_widget_button(screen, &name, Some(&script));
                    }
                }
            }
            _ => {}
        }
        self.sync_left_pearl_widgets_for_screen(screen);
    }

    fn sync_left_pearl_widgets(&self, shell: &mut DawnUiShell) {
        for screen in shell
            .screens_mut()
            .iter_mut()
            .filter(|s| Self::is_own_screen_hash(s.hash))
        {
            self.sync_left_pearl_widgets_for_screen(screen);
        }
    }

    fn sync_left_pearl_widgets_for_screen(&self, screen: &mut OpenScreen) {
        let cat = self.catalog.as_ref();
        let max_q = cat
            .and_then(|c| c.max_quench_by_level.get(&1).copied())
            .unwrap_or(0);
        let table_line = format!(
            "Tables: pearls={} suits={} attrs={} quench={} (cap {}) disasm={} whitelist={} | blob={}B sub={}",
            cat.map_or(0, |c| c.pearl_names.len()),
            cat.map_or(0, |c| c.suit_count),
            cat.map_or(0, |c| c.attr_count),
            cat.map_or(0, |c| c.quench_steps),
            max_q,
            cat.map_or(0, |c| c.disassembly_rows),
            cat.map_or(0, |c| c.whitelist.len()),
            self.save_blob_len,
            self.subsystem_entries
        );
        let filter_line = format!(
            "Filter: level={} suit={}",
            self.filter_level
                .map_or_else(|| "all".to_owned(), |v| v.to_string()),
            self.filter_suit
                .map_or_else(|| "all".to_owned(), |v| v.to_string())
        );
        let status = self
            .status_banner
            .as_deref()
            .unwrap_or("Identify / Quench / Disassemble via C2S 0x6b..0x6d");

        match screen.hash {
            LEGACY_LEFT_PEARL_MAIN_HASH | LEFT_PEARL_PANEL_HASH => {
                set_text_prop(screen, "WndTitle", &format!("Left Pearl — {status}"));
                set_text_prop(
                    screen,
                    "peral_describe",
                    &format!("{table_line} | {filter_line} | {status}"),
                );
                let active_item = self.selected_item_id.unwrap_or(0);
                for idx in 1..=7usize {
                    if let Some(id) = screen.tree.find(&format!("item_{idx}")) {
                        screen.set_object_box_slot(id, if active_item == 0 { 0 } else { idx });
                    }
                }
                if let Some(id) = screen.tree.find("equip_item") {
                    screen.set_object_box_slot(id, active_item as usize);
                }
            }
            LEGACY_LEFT_PEARL_BAG_HASH => {
                set_text_prop(screen, "txtTitle", "Left Pearl Bag");
                set_text_prop(
                    screen,
                    "txtRoomCount",
                    &format!("{table_line} | {filter_line} | {status}"),
                );
            }
            LEGACY_LEFT_PEARL_FILTER_HASH => {
                for i in 1..=8u8 {
                    if let Some(id) = screen.tree.find(&format!("btnLevel{i}")) {
                        screen.set_button_checked(id, self.filter_level == Some(i));
                    }
                }
                for i in 1..=20u8 {
                    if let Some(id) = screen.tree.find(&format!("btnSuit{i}")) {
                        screen.set_button_checked(id, self.filter_suit == Some(i));
                    }
                }
            }
            _ => {}
        }
    }

    fn resolve_active_item(&self, session: &GameSession) -> Option<u32> {
        let candidates = self.candidate_item_ids(session);
        self.selected_item_id
            .filter(|id| candidates.contains(id))
            .or_else(|| candidates.first().copied())
    }
}

impl ParityScreenModule for LeftPearlUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(LEFT_PEARL_PANEL_INI, LEFT_PEARL_PANEL_HASH));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        for hash in [
            LEGACY_LEFT_PEARL_MAIN_HASH,
            LEGACY_LEFT_PEARL_BAG_HASH,
            LEGACY_LEFT_PEARL_FILTER_HASH,
        ] {
            if let Some(archive) = archives.iter().find(|pak| pak.contains_hash(hash)) {
                if let Ok(doc) = jx2_ui::load_layout_from_pak(archive, hash) {
                    docs.push(prepare_legacy_parity_doc(&doc, hash));
                }
            }
        }
    }

    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        if Self::is_own_screen_hash(screen.hash) {
            self.bind_pearl_widgets(screen, pak_source);
        }
    }

    fn hides_party_hud(&self, screen: &OpenScreen) -> bool {
        Self::is_own_screen_hash(screen.hash)
    }

    fn handle_open_target(
        &mut self,
        target: OpenTarget,
        raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        if target != OpenTarget::LeftPearl {
            return false;
        }
        self.ensure_loaded(ctx.vfs);
        self.selected_item_id = self.candidate_item_ids(ctx.session).first().copied();
        let target_name = raw_target.trim();
        let legacy_hash = if target_name.eq_ignore_ascii_case("leftpearlbag") {
            LEGACY_LEFT_PEARL_BAG_HASH
        } else if target_name.eq_ignore_ascii_case("leftpearlfilter") {
            LEGACY_LEFT_PEARL_FILTER_HASH
        } else {
            LEGACY_LEFT_PEARL_MAIN_HASH
        };
        let is_open = |hash: u32| ctx.shell.screens().iter().any(|s| s.hash == hash);
        let target_is_open = if is_open(legacy_hash) {
            true
        } else {
            ctx.shell.loader().by_hash(legacy_hash).is_none() && is_open(LEFT_PEARL_PANEL_HASH)
        };
        if target_is_open {
            let close_hash = if is_open(legacy_hash) {
                legacy_hash
            } else {
                LEFT_PEARL_PANEL_HASH
            };
            let ids: Vec<_> = ctx
                .shell
                .screens()
                .iter()
                .filter(|s| s.hash == close_hash)
                .map(|s| s.id)
                .collect();
            for id in ids {
                let _ = ctx.shell.close(id);
            }
            self.sync_left_pearl_widgets(ctx.shell);
            return true;
        }
        if let Some(open_hash) = crate::host::open_preferred_world_screen(
            ctx.shell,
            ctx.pak_source,
            ctx.audio,
            legacy_hash,
            LEFT_PEARL_PANEL_HASH,
            false,
        ) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == open_hash)
            {
                self.bind_pearl_widgets(screen, ctx.pak_source);
            }
        }
        self.sync_left_pearl_widgets(ctx.shell);
        true
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let UiAction::RunScript(script) = action else {
            return false;
        };
        if let Some(idx_str) = script.strip_prefix(SCRIPT_LP_FILTER_LEVEL_PREFIX) {
            if let Ok(idx) = idx_str.parse::<u8>() {
                self.filter_level = if self.filter_level == Some(idx) {
                    None
                } else {
                    Some(idx)
                };
                self.status_banner = Some(match self.filter_level {
                    Some(lv) => format!("Filter level set to {lv}"),
                    None => "Filter level cleared".to_owned(),
                });
                self.sync_left_pearl_widgets(ctx.shell);
                return true;
            }
        }
        if let Some(idx_str) = script.strip_prefix(SCRIPT_LP_FILTER_SUIT_PREFIX) {
            if let Ok(idx) = idx_str.parse::<u8>() {
                self.filter_suit = if self.filter_suit == Some(idx) {
                    None
                } else {
                    Some(idx)
                };
                self.status_banner = Some(match self.filter_suit {
                    Some(s) => format!("Filter suit set to {s}"),
                    None => "Filter suit cleared".to_owned(),
                });
                self.sync_left_pearl_widgets(ctx.shell);
                return true;
            }
        }
        let handled = match script.as_str() {
            SCRIPT_F3_OPEN_LEFT_PEARL => {
                return self.handle_open_target(OpenTarget::LeftPearl, "LeftPearl", ctx)
            }
            SCRIPT_LP_TOGGLE_FILTER => {
                let is_open = ctx
                    .shell
                    .screens()
                    .iter()
                    .any(|s| s.hash == LEGACY_LEFT_PEARL_FILTER_HASH);
                if is_open {
                    let ids: Vec<_> = ctx
                        .shell
                        .screens()
                        .iter()
                        .filter(|s| s.hash == LEGACY_LEFT_PEARL_FILTER_HASH)
                        .map(|s| s.id)
                        .collect();
                    for id in ids {
                        let _ = ctx.shell.close(id);
                    }
                } else if let Some(open_hash) = crate::host::open_preferred_world_screen(
                    ctx.shell,
                    ctx.pak_source,
                    ctx.audio,
                    LEGACY_LEFT_PEARL_FILTER_HASH,
                    LEFT_PEARL_PANEL_HASH,
                    false,
                ) {
                    if let Some(screen) = ctx
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == open_hash)
                    {
                        self.bind_pearl_widgets(screen, ctx.pak_source);
                    }
                }
                true
            }
            SCRIPT_LP_FILTER_RESET => {
                self.filter_level = None;
                self.filter_suit = None;
                self.status_banner = Some("Left Pearl filter reset".to_owned());
                true
            }
            SCRIPT_LP_CLOSE => {
                self.close_screens(ctx.shell);
                true
            }
            SCRIPT_LP_NEXT_ITEM => {
                self.ensure_loaded(ctx.vfs);
                let items = self.candidate_item_ids(ctx.session);
                if !items.is_empty() {
                    let next = self
                        .selected_item_id
                        .and_then(|cur| items.iter().position(|&id| id == cur))
                        .map_or(0, |idx| (idx + 1) % items.len());
                    self.selected_item_id = Some(items[next]);
                }
                true
            }
            SCRIPT_LP_IDENTIFY => {
                if let Some(item_id) = self.resolve_active_item(ctx.session) {
                    ctx.session
                        .send_identify_left_pearl(C2sIdentifyLeftPearl { item_id });
                    self.status_banner = Some(format!("Identify Left Pearl #{item_id} (C2S 0x6b)"));
                } else {
                    self.status_banner = Some("No Left Pearl selected".to_owned());
                }
                true
            }
            SCRIPT_LP_QUENCH => {
                if let Some(item_id) = self.resolve_active_item(ctx.session) {
                    ctx.session
                        .send_quench_left_pearl(C2sQuenchLeftPearl { item_id });
                    self.status_banner = Some(format!("Quench Left Pearl #{item_id} (C2S 0x6c)"));
                } else {
                    self.status_banner = Some("No Left Pearl selected".to_owned());
                }
                true
            }
            SCRIPT_LP_DISASSEMBLE => {
                if let Some(item_id) = self.resolve_active_item(ctx.session) {
                    ctx.session
                        .send_disassemble_left_pearl(C2sDisassembleLeftPearl {
                            item_ids: vec![item_id],
                        });
                    self.status_banner =
                        Some(format!("Disassemble Left Pearl #{item_id} (C2S 0x6d)"));
                } else {
                    self.status_banner = Some("No Left Pearl selected".to_owned());
                }
                true
            }
            _ => false,
        };
        if handled {
            self.sync_left_pearl_widgets(ctx.shell);
        }
        handled
    }

    fn on_parity_s2c(&mut self, event: &ParityS2cEvent, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let handled = match event {
            ParityS2cEvent::PlayerSaveBlobSync(pkt) if pkt.category == 2 => {
                self.save_blob_len = pkt.active_slice().len();
                true
            }
            ParityS2cEvent::SubsystemDataSync(pkt) if pkt.subsystem_id == 1 => {
                self.subsystem_entries = pkt.entries.len();
                true
            }
            _ => false,
        };
        if handled {
            self.sync_left_pearl_widgets(ctx.shell);
        }
        handled
    }

    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        if let Some(blob) = ctx.session.sim.world.local_save_blob(2) {
            self.save_blob_len = blob.len();
        }
        self.sync_left_pearl_widgets(ctx.shell);
    }

    fn reset(&mut self) {
        self.selected_item_id = None;
        self.save_blob_len = 0;
        self.subsystem_entries = 0;
        self.filter_level = None;
        self.filter_suit = None;
        self.status_banner = None;
    }
}
