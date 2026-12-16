//! Collection / wardrobe UI (`KUiCollectionFrame` / `Exhibit` / `Collect`, `C2S 0x64`) (`FEAT-23`).

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::{GameSession, GameSessionParityExt, ParityS2cEvent};
use jx2_protocol::C2sCollectionOper;
use jx2_ui::item_screen::SCRIPT_F3_PET_ACTION_PREFIX;
use jx2_ui::layout::RawValue;
use jx2_ui::render::{append_solid_box, PakSpriteSource};
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawList, LayoutDoc, OpenScreen, PointI, RectI, ShellResult,
    UiAction, WidgetFlags,
};
use jx2_vfs::{PakArchive, VirtualFileSystem};

use crate::host::enhance::prepare_legacy_parity_doc;
use crate::host::meridian::{load_tab_rows, push_overlay_text};
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::{set_widget_button, strip_missing_sprites};
use crate::role_select::{panel_clip_rect, prepend_panel_background};
use crate::script_bridge::OpenTarget;

pub const LEGACY_COLLECTION_FRAME_HASH: u32 = 0xb223_21f7; // \ui\第三版\收藏系统-公用底图.ini
pub const LEGACY_COLLECTION_EXHIBIT_HASH: u32 = 0xb639_38da; // \ui\第三版\收藏系统-展示页面.ini
pub const LEGACY_COLLECTION_COLLECT_HASH: u32 = 0x2634_656e; // \ui\第三版\收藏系统-收录界面.ini
pub(crate) const COLLECTION_PANEL_HASH: u32 = 0x4A58_3704;

const COLLECT_COAT_PATH: &str = r"\settings\item\collect\coat.txt";
const COLLECT_HORSE_PATH: &str = r"\settings\item\collect\horse.txt";
const COLLECT_ORNAMENT_PATH: &str = r"\settings\item\collect\ornament.txt";
const COLLECT_COAT_ENCHANTS_PATH: &str = r"\settings\item\collect\coat_enchants.txt";
const COLLECT_COAT_ENCHANTS_CONVERT_PATH: &str =
    r"\settings\item\collect\coat_enchants_convert.txt";
const COLLECT_FOLLOWER_PATH: &str = r"\settings\item\collect\follower.txt";

const SCRIPT_COLLECT_CLOSE: &str = "__jx2_collect_close()";
const SCRIPT_COLLECT_TYPE_NEXT: &str = "__jx2_collect_type_next()";
const SCRIPT_COLLECT_PAGE_NEXT: &str = "__jx2_collect_page_next()";
const SCRIPT_COLLECT_TYPE_PREFIX: &str = "__jx2_collect_type:";
const SCRIPT_COLLECT_PAGE_PREFIX: &str = "__jx2_collect_page:";
const SCRIPT_COLLECT_ENTRY_PREV: &str = "__jx2_collect_entry_prev()";
const SCRIPT_COLLECT_ENTRY_NEXT: &str = "__jx2_collect_entry_next()";
const SCRIPT_COLLECT_CONFIRM: &str = "__jx2_collect_confirm()";

const COLLECTION_PANEL_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=140\nTop=55\nWidth=513\nHeight=450\n\
[txtTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=260\nHeight=22\nFont=14\nColor=255,255,0\n$Text=COLLECTION\n\
[btnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=444\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[btnType_0]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=368\nWidth=112\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next Type\n\
[btnPage_0]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=140\nTop=368\nWidth=112\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next Page\n\
[btnScrollDown]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=264\nTop=368\nWidth=112\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next Entry\n\
[btnConfirm]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=388\nTop=368\nWidth=112\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Collect\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CollectionType {
    Coat = 0,
    Horse = 1,
    Follower = 2,
    Ornament = 3,
}

impl CollectionType {
    fn from_index(idx: usize) -> Self {
        match idx % 4 {
            0 => Self::Coat,
            1 => Self::Horse,
            2 => Self::Follower,
            _ => Self::Ornament,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Coat => "Ngoại trang",
            Self::Horse => "Thú cưỡi",
            Self::Follower => "Thú nuôi",
            Self::Ornament => "Trang sức",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct CollectionEntry {
    pub id: u32,
    pub name: String,
    pub category: CollectionType,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct CollectionCatalog {
    pub entries: Vec<CollectionEntry>,
    pub coat_enchants_count: usize,
    pub enchant_converts_count: usize,
}

fn parse_collect_category_rows(
    vfs: &VirtualFileSystem,
    path: &str,
    category: CollectionType,
    entries: &mut Vec<CollectionEntry>,
) {
    let rows = load_tab_rows(vfs, path);
    if rows.is_empty() {
        return;
    }
    let has_header = rows[0]
        .iter()
        .any(|h| h.eq_ignore_ascii_case("ItemIndex") || h.eq_ignore_ascii_case("GroupName"))
        || rows[0]
            .first()
            .and_then(|s| s.parse::<u32>().ok())
            .is_none();
    let (id_col, name_col, start_row) = if has_header {
        let header = &rows[0];
        let id_col = header
            .iter()
            .position(|h| h.eq_ignore_ascii_case("ItemIndex"))
            .unwrap_or(0);
        let name_col = header
            .iter()
            .position(|h| h.eq_ignore_ascii_case("GroupName"))
            .unwrap_or(1);
        (id_col, name_col, 1)
    } else {
        (0, 1, 0)
    };

    let mut seen_idx_by_id: HashMap<u32, usize> = HashMap::new();
    for cols in rows.iter().skip(start_row) {
        let Some(id) = cols.get(id_col).and_then(|s| s.trim().parse::<u32>().ok()) else {
            continue;
        };
        let raw_name = cols
            .get(name_col)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty());
        if let Some(&existing_idx) = seen_idx_by_id.get(&id) {
            if let Some(name) = raw_name {
                if entries[existing_idx].name.starts_with("Entry #") {
                    entries[existing_idx].name = name.to_owned();
                }
            }
            continue;
        }
        let name = raw_name.map_or_else(|| format!("Entry #{id}"), str::to_owned);
        let idx = entries.len();
        seen_idx_by_id.insert(id, idx);
        entries.push(CollectionEntry { id, name, category });
    }
}

fn count_coat_enchant_rows(vfs: &VirtualFileSystem) -> usize {
    let rows = load_tab_rows(vfs, COLLECT_COAT_ENCHANTS_PATH);
    if rows.is_empty() {
        return 0;
    }
    let has_header = rows[0]
        .iter()
        .any(|h| h.eq_ignore_ascii_case("CollectionIndex"))
        || rows[0]
            .first()
            .and_then(|s| s.parse::<i32>().ok())
            .is_none();
    let (id_col, start_row) = if has_header {
        let id_col = rows[0]
            .iter()
            .position(|h| h.eq_ignore_ascii_case("CollectionIndex"))
            .unwrap_or(0);
        (id_col, 1)
    } else {
        (0, 0)
    };
    rows.iter()
        .skip(start_row)
        .filter(|r| r.get(id_col).and_then(|s| s.parse::<i32>().ok()).is_some())
        .count()
}

fn count_enchant_convert_rows(vfs: &VirtualFileSystem) -> usize {
    let rows = load_tab_rows(vfs, COLLECT_COAT_ENCHANTS_CONVERT_PATH);
    if rows.is_empty() {
        return 0;
    }
    let has_header = rows[0]
        .iter()
        .any(|h| h.eq_ignore_ascii_case("Part") || h.eq_ignore_ascii_case("ItemIndex"));
    let (part_col, item_col, start_row) = if has_header {
        let header = &rows[0];
        let part_col = header
            .iter()
            .position(|h| h.eq_ignore_ascii_case("Part"))
            .unwrap_or(0);
        let item_col = header
            .iter()
            .position(|h| h.eq_ignore_ascii_case("ItemIndex"))
            .or_else(|| {
                header
                    .iter()
                    .position(|h| h.eq_ignore_ascii_case("AttributeIndex"))
            })
            .unwrap_or(1);
        (part_col, item_col, 1)
    } else {
        (0, 1, 0)
    };
    rows.iter()
        .skip(start_row)
        .filter(|r| {
            let has_part = r.get(part_col).is_some_and(|s| !s.is_empty());
            let has_num = r
                .get(item_col)
                .and_then(|s| s.parse::<i32>().ok())
                .is_some();
            has_part && (has_num || r.get(part_col).is_some_and(|s| s.contains(';')))
        })
        .count()
}

impl CollectionCatalog {
    pub fn load_from_vfs(vfs: &VirtualFileSystem) -> Self {
        let mut entries = Vec::new();
        for (path, category) in [
            (COLLECT_COAT_PATH, CollectionType::Coat),
            (COLLECT_HORSE_PATH, CollectionType::Horse),
            (COLLECT_ORNAMENT_PATH, CollectionType::Ornament),
            (COLLECT_FOLLOWER_PATH, CollectionType::Follower),
        ] {
            parse_collect_category_rows(vfs, path, category, &mut entries);
        }
        let coat_enchants_count = count_coat_enchant_rows(vfs);
        let enchant_converts_count = count_enchant_convert_rows(vfs);

        Self {
            entries,
            coat_enchants_count,
            enchant_converts_count,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct CollectionUiState {
    catalog: Option<CollectionCatalog>,
    active_type_idx: usize,
    active_page_idx: u8,
    selected_entry_idx: usize,
    owned_ids: BTreeSet<u32>,
    save_blob_len: usize,
    subsystem_entries: usize,
    status_banner: Option<String>,
}

fn append_collection_subpanel(
    doc: &mut LayoutDoc,
    frame_main: usize,
    sub: &LayoutDoc,
    panel_name: &str,
    prefix: &str,
    keep_scroll_names: bool,
    hidden: bool,
) {
    let offset = doc.sections.len();
    let frame_main_name = doc.sections[frame_main].name.clone();
    let sub_main_local = sub
        .sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case("Main"))
        .or(sub.root);

    let mut renamed_names: Vec<String> = Vec::with_capacity(sub.sections.len());
    for (i, sec) in sub.sections.iter().enumerate() {
        let name = if Some(i) == sub_main_local {
            panel_name.to_owned()
        } else if keep_scroll_names
            && (sec.name.eq_ignore_ascii_case("btnScrollUp")
                || sec.name.eq_ignore_ascii_case("btnScrollDown"))
        {
            sec.name.to_string()
        } else {
            format!("{prefix}_{}", sec.name)
        };
        renamed_names.push(name);
    }

    for (i, sec) in sub.sections.iter().enumerate() {
        let mut cloned = sec.clone();
        cloned.name = renamed_names[i].clone().into();
        if Some(i) == sub_main_local {
            cloned.parent = Some(frame_main_name.clone());
            cloned.parent_index = Some(frame_main);
            cloned.implicit_parent = false;
            cloned
                .explicit
                .insert("._Parent", RawValue::text(frame_main_name.as_ref()));
            if hidden {
                cloned.explicit.insert("Hide", RawValue::text("1"));
                if let Some(resolved) = cloned.resolved.as_mut() {
                    resolved.insert("Hide", RawValue::text("1"));
                }
            }
        } else if let Some(parent_idx) = cloned.parent_index {
            let parent_name = renamed_names[parent_idx].clone();
            cloned.parent = Some(parent_name.clone().into());
            cloned.parent_index = Some(offset + parent_idx);
            cloned.implicit_parent = false;
            cloned
                .explicit
                .insert("._Parent", RawValue::text(parent_name));
        } else if let Some(sub_main) = sub_main_local {
            cloned.parent = Some(panel_name.into());
            cloned.parent_index = Some(offset + sub_main);
            cloned.implicit_parent = false;
            cloned
                .explicit
                .insert("._Parent", RawValue::text(panel_name));
        } else {
            cloned.parent = Some(frame_main_name.clone());
            cloned.parent_index = Some(frame_main);
            cloned.implicit_parent = false;
        }
        doc.sections.push(cloned);
    }
}

pub(crate) fn compose_legacy_collection_layout(
    frame: &LayoutDoc,
    exhibit: Option<&LayoutDoc>,
    collect: Option<&LayoutDoc>,
) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(frame, LEGACY_COLLECTION_FRAME_HASH);
    let Some(frame_main) = doc
        .sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case("Main"))
        .or(doc.root)
    else {
        return doc;
    };
    if let Some(exhibit_doc) = exhibit {
        append_collection_subpanel(
            &mut doc,
            frame_main,
            exhibit_doc,
            "ExhibitPanel",
            "Exhibit",
            true,
            false,
        );
    }
    if let Some(collect_doc) = collect {
        append_collection_subpanel(
            &mut doc,
            frame_main,
            collect_doc,
            "CollectPanel",
            "Collect",
            false,
            true,
        );
    }
    doc
}

impl CollectionUiState {
    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(
            hash,
            LEGACY_COLLECTION_FRAME_HASH
                | LEGACY_COLLECTION_EXHIBIT_HASH
                | LEGACY_COLLECTION_COLLECT_HASH
                | COLLECTION_PANEL_HASH
        )
    }

    fn ensure_loaded(&mut self, vfs: Option<&Arc<VirtualFileSystem>>) {
        if self.catalog.is_none() {
            if let Some(vfs) = vfs {
                self.catalog = Some(CollectionCatalog::load_from_vfs(vfs));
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

    fn entries_for_active_type(&self) -> Vec<&CollectionEntry> {
        let active_type = CollectionType::from_index(self.active_type_idx);
        let Some(cat) = &self.catalog else {
            return Vec::new();
        };
        let filtered: Vec<_> = cat
            .entries
            .iter()
            .filter(|e| e.category == active_type)
            .collect();
        if filtered.is_empty() {
            cat.entries.iter().collect()
        } else {
            filtered
        }
    }

    fn bind_collection_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        strip_missing_sprites(screen, |hash| {
            crate::host::sprite_exists_in_pak(pak_source, hash)
        });
        for close_name in ["btnClose", "BtnClose", "Close"] {
            if screen.tree.find(close_name).is_some() {
                set_widget_button(screen, close_name, Some(SCRIPT_COLLECT_CLOSE));
            }
        }
        if screen.hash == COLLECTION_PANEL_HASH {
            if screen.tree.find("btnType_0").is_some() {
                set_widget_button(screen, "btnType_0", Some(SCRIPT_COLLECT_TYPE_NEXT));
            }
            if screen.tree.find("btnPage_0").is_some() {
                set_widget_button(screen, "btnPage_0", Some(SCRIPT_COLLECT_PAGE_NEXT));
            }
        } else {
            for i in 0..4 {
                let name = format!("btnType_{i}");
                if screen.tree.find(&name).is_some() {
                    let script = format!("{SCRIPT_COLLECT_TYPE_PREFIX}{i}");
                    set_widget_button(screen, &name, Some(&script));
                }
            }
            for i in 0..4 {
                let name = format!("btnPage_{i}");
                if screen.tree.find(&name).is_some() {
                    let script = format!("{SCRIPT_COLLECT_PAGE_PREFIX}{i}");
                    set_widget_button(screen, &name, Some(&script));
                }
            }
        }
        for name in ["btnScrollUp", "Exhibit_btnScrollUp"] {
            if screen.tree.find(name).is_some() {
                set_widget_button(screen, name, Some(SCRIPT_COLLECT_ENTRY_PREV));
            }
        }
        for name in ["btnScrollDown", "Exhibit_btnScrollDown"] {
            if screen.tree.find(name).is_some() {
                set_widget_button(screen, name, Some(SCRIPT_COLLECT_ENTRY_NEXT));
            }
        }
        for name in ["btnConfirm", "Exhibit_btnConfirm", "Collect_btnConfirm"] {
            if screen.tree.find(name).is_some() {
                set_widget_button(screen, name, Some(SCRIPT_COLLECT_CONFIRM));
            }
        }
        self.sync_collection_screen_widgets(screen);
    }

    fn sync_collection_screen_widgets(&self, screen: &mut OpenScreen) {
        if screen.hash != COLLECTION_PANEL_HASH {
            for i in 0..4 {
                if let Some(id) = screen.tree.find(&format!("btnType_{i}")) {
                    screen.set_button_checked(id, i == self.active_type_idx);
                }
                if let Some(id) = screen.tree.find(&format!("btnPage_{i}")) {
                    screen.set_button_checked(id, i == usize::from(self.active_page_idx));
                }
            }
        }
        let show_collect = self.active_page_idx == 3;
        if let Some(id) = screen.tree.find("ExhibitPanel") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.set(WidgetFlags::HIDDEN, show_collect);
            }
        }
        if let Some(id) = screen.tree.find("CollectPanel") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.set(WidgetFlags::HIDDEN, !show_collect);
            }
        }
    }

    fn sync_open_screens(&self, shell: &mut DawnUiShell) {
        for screen in shell.screens_mut() {
            if Self::is_own_screen_hash(screen.hash) {
                self.sync_collection_screen_widgets(screen);
            }
        }
    }

    fn scroll_entry(&mut self, delta: isize) {
        let len = self.entries_for_active_type().len();
        if len == 0 {
            return;
        }
        if delta >= 0 {
            self.selected_entry_idx = (self.selected_entry_idx + (delta as usize)) % len;
        } else {
            let step = (-delta as usize) % len;
            self.selected_entry_idx = (self.selected_entry_idx + len - step) % len;
        }
    }

    fn submit_confirm(&mut self, session: &mut GameSession) {
        let target_id = self
            .entries_for_active_type()
            .get(self.selected_entry_idx)
            .map_or(1, |e| e.id);
        session.send_collection_oper(C2sCollectionOper {
            sub_cmd: 0,
            mode: self.active_type_idx as u8,
            target_id,
            extra_flag: self.active_page_idx,
            tail_32: [0; 32],
        });
        self.status_banner = Some(format!(
            "Sent CollectionOper target=#{target_id} mode={} (C2S 0x64)",
            self.active_type_idx
        ));
    }

    fn overlay_action_rects(
        screen: &OpenScreen,
        viewport: (i32, i32),
    ) -> Option<(RectI, RectI, RectI)> {
        if screen.tree.find("btnConfirm").is_some()
            || screen.tree.find("Exhibit_btnConfirm").is_some()
            || screen.tree.find("Collect_btnConfirm").is_some()
        {
            return None;
        }
        let (panel_rect, _clip) = panel_clip_rect(screen, viewport)?;
        let y = panel_rect.y + 286;
        let prev = RectI::new(panel_rect.x + 16, y, 96, 26);
        let next = RectI::new(panel_rect.x + 120, y, 96, 26);
        let confirm = RectI::new(panel_rect.x + 224, y, 128, 26);
        Some((prev, next, confirm))
    }
}

impl ParityScreenModule for CollectionUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(COLLECTION_PANEL_INI, COLLECTION_PANEL_HASH));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        let load_pak = |hash: u32| {
            archives
                .iter()
                .find(|pak| pak.contains_hash(hash))
                .and_then(|pak| jx2_ui::load_layout_from_pak(pak, hash).ok())
        };
        let frame = load_pak(LEGACY_COLLECTION_FRAME_HASH);
        let exhibit = load_pak(LEGACY_COLLECTION_EXHIBIT_HASH);
        let collect = load_pak(LEGACY_COLLECTION_COLLECT_HASH);
        if let Some(frame_doc) = frame.as_ref() {
            docs.push(compose_legacy_collection_layout(
                frame_doc,
                exhibit.as_ref(),
                collect.as_ref(),
            ));
        }
        if let Some(exhibit_doc) = exhibit.as_ref() {
            docs.push(prepare_legacy_parity_doc(
                exhibit_doc,
                LEGACY_COLLECTION_EXHIBIT_HASH,
            ));
        }
        if let Some(collect_doc) = collect.as_ref() {
            docs.push(prepare_legacy_parity_doc(
                collect_doc,
                LEGACY_COLLECTION_COLLECT_HASH,
            ));
        }
    }

    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        if Self::is_own_screen_hash(screen.hash) {
            self.bind_collection_widgets(screen, pak_source);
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
        if target != OpenTarget::Collection {
            return false;
        }
        self.ensure_loaded(ctx.vfs);
        let lower = raw_target.trim().to_ascii_lowercase();
        if lower == "petbook" {
            self.active_type_idx = CollectionType::Follower as usize;
        } else if lower == "seriesplate" {
            self.active_type_idx = CollectionType::Ornament as usize;
        }
        if ctx
            .shell
            .screens()
            .iter()
            .any(|s| Self::is_own_screen_hash(s.hash))
        {
            self.close_screens(ctx.shell);
            return true;
        }
        if let Some(open_hash) = crate::host::open_preferred_world_screen(
            ctx.shell,
            ctx.pak_source,
            ctx.audio,
            LEGACY_COLLECTION_FRAME_HASH,
            COLLECTION_PANEL_HASH,
            false,
        ) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == open_hash)
            {
                self.bind_collection_widgets(screen, ctx.pak_source);
            }
        }
        true
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let UiAction::RunScript(script) = action else {
            return false;
        };
        if let Some(payload) = script.strip_prefix(SCRIPT_F3_PET_ACTION_PREFIX) {
            if payload.starts_with("1:") {
                return self.handle_open_target(OpenTarget::Collection, "petbook", ctx);
            }
            return false;
        }
        if let Some(idx_str) = script.strip_prefix(SCRIPT_COLLECT_TYPE_PREFIX) {
            if let Ok(idx) = idx_str.parse::<usize>() {
                self.ensure_loaded(ctx.vfs);
                self.active_type_idx = idx % 4;
                self.selected_entry_idx = 0;
                self.sync_open_screens(ctx.shell);
                return true;
            }
        }
        if let Some(idx_str) = script.strip_prefix(SCRIPT_COLLECT_PAGE_PREFIX) {
            if let Ok(idx) = idx_str.parse::<usize>() {
                self.active_page_idx = (idx % 4) as u8;
                self.sync_open_screens(ctx.shell);
                return true;
            }
        }
        match script.as_str() {
            SCRIPT_COLLECT_CLOSE => {
                self.close_screens(ctx.shell);
                true
            }
            SCRIPT_COLLECT_TYPE_NEXT => {
                self.ensure_loaded(ctx.vfs);
                self.active_type_idx = (self.active_type_idx + 1) % 4;
                self.selected_entry_idx = 0;
                self.sync_open_screens(ctx.shell);
                true
            }
            SCRIPT_COLLECT_PAGE_NEXT => {
                self.active_page_idx = (self.active_page_idx + 1) % 4;
                self.sync_open_screens(ctx.shell);
                true
            }
            SCRIPT_COLLECT_ENTRY_PREV => {
                self.ensure_loaded(ctx.vfs);
                self.scroll_entry(-1);
                true
            }
            SCRIPT_COLLECT_ENTRY_NEXT => {
                self.ensure_loaded(ctx.vfs);
                self.scroll_entry(1);
                true
            }
            SCRIPT_COLLECT_CONFIRM => {
                self.ensure_loaded(ctx.vfs);
                self.submit_confirm(ctx.session);
                true
            }
            _ => false,
        }
    }

    fn on_input(
        &mut self,
        event: &InputEvent,
        ctx: &mut ParityModuleCtx<'_>,
        result: &mut ShellResult,
    ) -> bool {
        let viewport = ctx.shell.viewport();
        let active_screen = ctx
            .shell
            .screens()
            .iter()
            .rev()
            .find(|s| Self::is_own_screen_hash(s.hash));
        let Some(screen) = active_screen else {
            return false;
        };
        let overlay_rects = Self::overlay_action_rects(screen, viewport);
        let screen_rect = panel_clip_rect(screen, viewport).map(|(r, _)| r);

        match event {
            InputEvent::KeyDown {
                code: KeyCode::ArrowUp | KeyCode::PageUp,
                ..
            } if !ctx.shell.has_focused_edit() => {
                self.ensure_loaded(ctx.vfs);
                self.scroll_entry(-1);
                result.consumed = true;
                result.redraw = true;
                true
            }
            InputEvent::KeyDown {
                code: KeyCode::ArrowDown | KeyCode::PageDown,
                ..
            } if !ctx.shell.has_focused_edit() => {
                self.ensure_loaded(ctx.vfs);
                self.scroll_entry(1);
                result.consumed = true;
                result.redraw = true;
                true
            }
            InputEvent::KeyDown {
                code: KeyCode::Enter | KeyCode::NumpadEnter,
                is_repeat: false,
            } if !ctx.shell.has_focused_edit() => {
                self.ensure_loaded(ctx.vfs);
                self.submit_confirm(ctx.session);
                result.consumed = true;
                result.redraw = true;
                true
            }
            InputEvent::MouseWheel { delta_y, .. } => {
                if let Some(rect) = screen_rect {
                    if rect.contains(ctx.last_cursor) && *delta_y != 0.0 {
                        self.ensure_loaded(ctx.vfs);
                        self.scroll_entry(if *delta_y > 0.0 { -1 } else { 1 });
                        result.consumed = true;
                        result.redraw = true;
                        return true;
                    }
                }
                false
            }
            InputEvent::MouseDown {
                button: MouseButton::Left,
                logical,
            } => {
                let pt = PointI::new(logical.0.round() as i32, logical.1.round() as i32);
                if let Some((prev, next, confirm)) = overlay_rects {
                    if prev.contains(pt) || next.contains(pt) || confirm.contains(pt) {
                        result.consumed = true;
                        result.redraw = true;
                        return true;
                    }
                }
                false
            }
            InputEvent::MouseUp {
                button: MouseButton::Left,
                logical,
            } => {
                let pt = PointI::new(logical.0.round() as i32, logical.1.round() as i32);
                if let Some((prev, next, confirm)) = overlay_rects {
                    if prev.contains(pt) {
                        self.ensure_loaded(ctx.vfs);
                        self.scroll_entry(-1);
                        result.consumed = true;
                        result.redraw = true;
                        return true;
                    }
                    if next.contains(pt) {
                        self.ensure_loaded(ctx.vfs);
                        self.scroll_entry(1);
                        result.consumed = true;
                        result.redraw = true;
                        return true;
                    }
                    if confirm.contains(pt) {
                        self.ensure_loaded(ctx.vfs);
                        self.submit_confirm(ctx.session);
                        result.consumed = true;
                        result.redraw = true;
                        return true;
                    }
                }
                false
            }
            _ => false,
        }
    }

    fn on_parity_s2c(&mut self, event: &ParityS2cEvent, _ctx: &mut ParityModuleCtx<'_>) -> bool {
        match event {
            ParityS2cEvent::PlayerSaveBlobSync(pkt) if pkt.category == 4 || pkt.category == 5 => {
                let slice = pkt.active_slice();
                self.save_blob_len = slice.len();
                for (byte_idx, &byte) in slice.iter().enumerate() {
                    for bit in 0..8usize {
                        if (byte & (1 << bit)) != 0 {
                            self.owned_ids.insert((byte_idx * 8 + bit + 1) as u32);
                        }
                    }
                }
                true
            }
            ParityS2cEvent::SubsystemDataSync(pkt) if pkt.subsystem_id == 1 => {
                self.subsystem_entries = pkt.entries.len();
                for entry in &pkt.entries {
                    let id = u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]);
                    if id > 0 {
                        self.owned_ids.insert(id);
                    }
                }
                true
            }
            _ => false,
        }
    }

    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        if let Some(blob) = ctx
            .session
            .sim
            .world
            .local_save_blob(4)
            .or_else(|| ctx.session.sim.world.local_save_blob(5))
        {
            self.save_blob_len = blob.len();
        }
        let quest_mask = ctx.session.quest_store().task_value(2960);
        if quest_mask > 0 {
            self.owned_ids.insert(quest_mask as u32);
        }
    }

    fn draw_screen_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        viewport: (i32, i32),
        _session: &GameSession,
        _last_cursor: PointI,
        _metrics: &dyn TextMetrics,
    ) {
        if !Self::is_own_screen_hash(screen.hash) {
            return;
        }
        prepend_panel_background(
            screen,
            part,
            viewport,
            [20, 24, 34, 240],
            [136, 154, 184, 255],
        );
        let Some((panel_rect, clip)) = panel_clip_rect(screen, viewport) else {
            return;
        };
        let info_rect = RectI::new(
            panel_rect.x + 16,
            panel_rect.y + 112,
            (panel_rect.width - 32).max(160),
            164,
        );
        append_solid_box(
            part,
            screen.root,
            info_rect,
            [28, 34, 48, 220],
            [92, 108, 134, 255],
            clip,
        );

        let entries = self.entries_for_active_type();
        let active_type = CollectionType::from_index(self.active_type_idx);
        let entry_line = match entries.get(self.selected_entry_idx) {
            Some(e) => {
                let owned = if self.owned_ids.contains(&e.id) {
                    "Owned"
                } else {
                    "Unowned"
                };
                format!("Item #{}: {} [{owned}]", e.id, e.name)
            }
            None => "Item: (no entries loaded)".to_owned(),
        };
        let cat = self.catalog.as_ref();
        let header_line = format!(
            "Category: {} | Page {} | Entries {}",
            active_type.label(),
            self.active_page_idx,
            entries.len()
        );
        let tables_line = format!(
            "Tables: total={} enchants={} converts={} owned={} blob={}B sub={}",
            cat.map_or(0, |c| c.entries.len()),
            cat.map_or(0, |c| c.coat_enchants_count),
            cat.map_or(0, |c| c.enchant_converts_count),
            self.owned_ids.len(),
            self.save_blob_len,
            self.subsystem_entries
        );
        let status_line = self
            .status_banner
            .clone()
            .unwrap_or_else(|| "Select entry and Collect/Exhibit via C2S 0x64".to_owned());
        for (idx, line) in [header_line, entry_line, tables_line, status_line]
            .iter()
            .enumerate()
        {
            push_overlay_text(
                part,
                screen,
                clip,
                RectI::new(
                    info_rect.x + 8,
                    info_rect.y + 8 + (idx as i32) * 24,
                    info_rect.width - 16,
                    18,
                ),
                line,
                if idx == 0 {
                    [255, 226, 156]
                } else {
                    [232, 238, 245]
                },
            );
        }
        if let Some((prev, next, confirm)) = Self::overlay_action_rects(screen, viewport) {
            for (rect, label, border) in [
                (prev, "< Prev", [112, 132, 168, 255]),
                (next, "Next >", [112, 132, 168, 255]),
                (confirm, "Collect (0x64)", [196, 168, 96, 255]),
            ] {
                append_solid_box(part, screen.root, rect, [36, 44, 62, 235], border, clip);
                push_overlay_text(
                    part,
                    screen,
                    clip,
                    RectI::new(rect.x + 8, rect.y + 4, rect.width - 16, 18),
                    label,
                    [248, 240, 210],
                );
            }
        }
    }

    fn reset(&mut self) {
        self.active_type_idx = 0;
        self.active_page_idx = 0;
        self.selected_entry_idx = 0;
        self.owned_ids.clear();
        self.save_blob_len = 0;
        self.subsystem_entries = 0;
        self.status_banner = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_protocol::ClientPacket;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::LayoutLoader;
    use jx2_vfs::FindFileMode;
    use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
    use std::path::PathBuf;

    #[test]
    fn composed_legacy_collection_scrolls_and_switches_exhibit_collect_subpanels() {
        let client_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
        if !client_path.is_dir() {
            return;
        }
        let data_dir = client_path.join("data");
        let paks: Vec<PakArchive> = ["update_c.pak", "shiina.pak", "ui.pak"]
            .iter()
            .filter_map(|name| PakArchive::open(data_dir.join(name)).ok())
            .collect();
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let archive = PakArchive::open(data_dir.join(pak_name)).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
        let mut session = GameSession::new(sim);

        let mut state = CollectionUiState::default();
        let mut docs = Vec::new();
        state.load_layouts(&paks, &mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: Some(&vfs),
            audio: None,
            last_cursor: PointI::default(),
            now_ms: 10,
        };

        assert!(state.handle_open_target(OpenTarget::Collection, "collection", &mut ctx));
        let frame = ctx
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_COLLECTION_FRAME_HASH)
            .expect("composed collection frame open");
        assert!(frame.tree.find("ExhibitPanel").is_some());
        assert!(frame.tree.find("CollectPanel").is_some());
        assert!(frame.tree.find("btnScrollDown").is_some());
        assert!(frame.tree.find("Exhibit_btnConfirm").is_some());
        assert!(frame.tree.find("Collect_btnConfirm").is_some());

        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_COLLECT_ENTRY_NEXT.to_owned()),
            &mut ctx
        ));
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_COLLECT_CONFIRM.to_owned()),
            &mut ctx
        ));
        let pkts = ctx.session.drain_outbound_packets();
        assert!(pkts.iter().any(|p| matches!(
            p,
            ClientPacket::CollectionOper(op) if op.mode == 0 && op.target_id == 2 && op.extra_flag == 0
        )));

        assert!(state.handle_ui_action(
            &UiAction::RunScript(format!("{SCRIPT_COLLECT_PAGE_PREFIX}3")),
            &mut ctx
        ));
        let frame = ctx
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_COLLECTION_FRAME_HASH)
            .unwrap();
        assert!(frame
            .tree
            .widget(frame.tree.find("ExhibitPanel").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(!frame
            .tree
            .widget(frame.tree.find("CollectPanel").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
    }
}
