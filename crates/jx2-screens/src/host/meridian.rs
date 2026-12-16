//! Meridian cultivation UI (`KUiMeridian`) and F3 progression/pet/master-prentice routing (`FEAT-23`).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode;
use jx2_app::{GameSession, GameSessionParityExt, ParityS2cEvent};
use jx2_data::{load_tab_bytes_from_vfs, tcvn3_to_utf8, DataError};
use jx2_protocol::{C2sMasterPrentice, C2sNotify, C2sNotifyEnvelope, C2sOnNotifyString};
use jx2_ui::item_screen::{
    LEGACY_F3_FRAME_HASH, SCRIPT_F3_LEVEL_UP, SCRIPT_F3_LEVEL_UP_FAIR, SCRIPT_F3_MP_CHANGE_WORDS,
    SCRIPT_F3_MP_CREATE_TASK, SCRIPT_F3_PET_ACTION_PREFIX,
};
use jx2_ui::render::{append_solid_box, PakSpriteSource};
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RectI,
    ShellResult, UiAction, UiTextCmd, WidgetFlags,
};
use jx2_vfs::{PakArchive, VirtualFileSystem};

use crate::host::enhance::prepare_legacy_parity_doc;
use crate::host::trade::set_text_prop;
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::{set_widget_button, strip_missing_sprites};
use crate::role_select::{panel_clip_rect, prepend_panel_background};
use crate::script_bridge::OpenTarget;

pub const LEGACY_MERIDIAN_HASH: u32 = 0xe044_acb4; // \ui\第三版\经脉界面.ini
pub(crate) const MERIDIAN_PANEL_HASH: u32 = 0x4A58_3701;

const MERIDIAN_LEVEL_PATH: &str = r"\settings\player\meridian\meridian_level.txt";
const MERIDIAN_TYPE_PATH: &str = r"\settings\player\meridian\meridian_type.txt";
const MERIDIAN_NODE_PATH: &str = r"\settings\player\meridian\meridian_node.txt";
const MERIDIAN_ATTRIB_PATH: &str = r"\settings\player\meridian\meridian_attrib.txt";
const MERIDIAN_CONN_PATH: &str = r"\settings\player\meridian\meridian_connection.txt";

const SCRIPT_MERIDIAN_CLOSE: &str = "__jx2_meridian_close()";
const SCRIPT_MERIDIAN_TYPE_NEXT: &str = "__jx2_meridian_type_next()";
const SCRIPT_MERIDIAN_NODE_NEXT: &str = "__jx2_meridian_node_next()";
const SUB_LEVEL_UP: u8 = 0x06; // z_unpacked.exe 0x00734ed0 -> 0x0040b280 -> 0x0050aa60

const MERIDIAN_PANEL_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=80\nTop=40\nWidth=520\nHeight=400\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=260\nHeight=22\nFont=14\nColor=166,255,202\n$Text=MERIDIAN\n\
[BtnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=448\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[BtnTypeNext]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=360\nWidth=140\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next Meridian\n\
[BtnNodeNext]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=170\nTop=360\nWidth=140\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next Node\n";

/// Shared helper to load an AES-encrypted or plain tab-delimited `.txt` table from `vfs`,
/// treating missing files (`DataError::FileNotFound`) as an empty table for synthetic tests.
pub(crate) fn load_tab_rows(vfs: &VirtualFileSystem, path: &str) -> Vec<Vec<String>> {
    let bytes = match load_tab_bytes_from_vfs(vfs, path) {
        Ok(b) => b,
        Err(DataError::FileNotFound(_)) => return Vec::new(),
        Err(_) => return Vec::new(),
    };
    let mut rows = Vec::new();
    for raw_line in bytes.split(|&b| b == b'\n') {
        let trimmed = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
        if trimmed.is_empty() {
            continue;
        }
        let cols: Vec<String> = trimmed
            .split(|&b| b == b'\t')
            .map(|col| tcvn3_to_utf8(col.trim_ascii()).trim().to_owned())
            .collect();
        rows.push(cols);
    }
    rows
}

/// Shared overlay text draw command helper for FEAT-23 progression panels.
pub(crate) fn push_overlay_text(
    part: &mut DrawList,
    screen: &OpenScreen,
    clip: RectI,
    rect: RectI,
    text: &str,
    color: [u8; 3],
) {
    let scissor = rect.intersect(&clip);
    if scissor.is_empty() {
        return;
    }
    part.items.push(DrawItem::Text(UiTextCmd {
        widget: screen.root,
        text: Arc::from(text),
        font: 12,
        color,
        border: Some([0, 0, 0]),
        rect,
        h_align: 0,
        v_align: 1,
        multiline: false,
        row_space: 0,
        scissor,
    }));
    part.stats.texts += 1;
}

#[derive(Debug, Clone)]
pub(crate) struct MeridianLevelEntry {
    pub level: i32,
    pub name: String,
    pub max_zhen_qi: i32,
    pub add_attr_max_limit: i32,
}

#[derive(Debug, Clone)]
pub(crate) struct MeridianTypeEntry {
    pub id: i32,
    pub name: String,
    pub first_node_id: i32,
}

#[derive(Debug, Clone)]
pub(crate) struct MeridianNodeEntry {
    pub id: i32,
    pub type_id: i32,
    pub name: String,
    pub pos: (i32, i32),
    pub max_level: i32,
    pub attr_id1: i32,
}

#[derive(Debug, Clone)]
pub(crate) struct MeridianAttribEntry {
    pub attr_id: i32,
    pub attr_name: String,
    pub desc: String,
}

#[derive(Debug, Clone)]
pub(crate) struct MeridianConnectionEntry {
    pub from_node_id: i32,
    pub to_node_id: i32,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct MeridianCatalog {
    pub levels: Vec<MeridianLevelEntry>,
    pub types: Vec<MeridianTypeEntry>,
    pub nodes: Vec<MeridianNodeEntry>,
    pub attribs: BTreeMap<i32, MeridianAttribEntry>,
    pub connections: Vec<MeridianConnectionEntry>,
}

impl MeridianCatalog {
    pub fn load_from_vfs(vfs: &VirtualFileSystem) -> Self {
        let mut levels = Vec::new();
        for cols in load_tab_rows(vfs, MERIDIAN_LEVEL_PATH) {
            let Ok(level) = cols
                .first()
                .map(String::as_str)
                .unwrap_or("")
                .parse::<i32>()
            else {
                continue;
            };
            let name = cols.get(1).cloned().unwrap_or_default();
            let max_zhen_qi = cols.get(2).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
            let add_attr_max_limit = cols.get(3).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
            levels.push(MeridianLevelEntry {
                level,
                name,
                max_zhen_qi,
                add_attr_max_limit,
            });
        }

        let mut types = Vec::new();
        for cols in load_tab_rows(vfs, MERIDIAN_TYPE_PATH) {
            let Ok(id) = cols
                .first()
                .map(String::as_str)
                .unwrap_or("")
                .parse::<i32>()
            else {
                continue;
            };
            let name = cols.get(1).cloned().unwrap_or_default();
            let first_node_id = cols.get(2).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
            types.push(MeridianTypeEntry {
                id,
                name,
                first_node_id,
            });
        }

        let mut nodes = Vec::new();
        for cols in load_tab_rows(vfs, MERIDIAN_NODE_PATH) {
            let Ok(id) = cols
                .first()
                .map(String::as_str)
                .unwrap_or("")
                .parse::<i32>()
            else {
                continue;
            };
            let type_id = cols.get(1).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
            let name = cols.get(2).cloned().unwrap_or_default();
            let pos = cols
                .get(5)
                .and_then(|raw| {
                    let (x, y) = raw.split_once(';')?;
                    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
                })
                .unwrap_or((0, 0));
            let max_level = cols.get(6).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
            let attr_id1 = cols.get(8).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
            nodes.push(MeridianNodeEntry {
                id,
                type_id,
                name,
                pos,
                max_level,
                attr_id1,
            });
        }

        let mut attribs = BTreeMap::new();
        for cols in load_tab_rows(vfs, MERIDIAN_ATTRIB_PATH) {
            let Ok(attr_id) = cols
                .first()
                .map(String::as_str)
                .unwrap_or("")
                .parse::<i32>()
            else {
                continue;
            };
            let attr_name = cols.get(1).cloned().unwrap_or_default();
            let desc = cols.last().cloned().unwrap_or_default();
            attribs.insert(
                attr_id,
                MeridianAttribEntry {
                    attr_id,
                    attr_name,
                    desc,
                },
            );
        }

        let mut connections = Vec::new();
        for cols in load_tab_rows(vfs, MERIDIAN_CONN_PATH) {
            let Ok(_) = cols
                .first()
                .map(String::as_str)
                .unwrap_or("")
                .parse::<i32>()
            else {
                continue;
            };
            let Some(from_node_id) = cols.get(1).and_then(|s| s.parse::<i32>().ok()) else {
                continue;
            };
            let Some(to_node_id) = cols.get(2).and_then(|s| s.parse::<i32>().ok()) else {
                continue;
            };
            connections.push(MeridianConnectionEntry {
                from_node_id,
                to_node_id,
            });
        }

        Self {
            levels,
            types,
            nodes,
            attribs,
            connections,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct MeridianUiState {
    catalog: Option<MeridianCatalog>,
    selected_type_idx: usize,
    selected_node_idx: usize,
    meridian_level: i32,
    zhen_qi: i32,
    qi_hai: i32,
    save_blob_len: usize,
    subsystem_entries: usize,
    node_levels: BTreeMap<i32, i32>,
    pet_rename_slot: Option<usize>,
    pet_rename_buffer: String,
    last_mp_epoch: u64,
    status_banner: Option<String>,
    f3_status_banner: Option<String>,
}

impl MeridianUiState {
    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(hash, LEGACY_MERIDIAN_HASH | MERIDIAN_PANEL_HASH)
    }

    fn ensure_loaded(&mut self, vfs: Option<&Arc<VirtualFileSystem>>) {
        if self.catalog.is_none() {
            if let Some(vfs) = vfs {
                self.catalog = Some(MeridianCatalog::load_from_vfs(vfs));
            }
        }
    }

    fn close_meridian_screens(&self, shell: &mut DawnUiShell) {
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

    fn sync_from_session_state(&mut self, session: &GameSession) {
        // Sync Meridian fields from KPlayerTask/PlayerSaveBlobSync when present.
        if let Some(blob) = session.sim.world.local_save_blob(1) {
            self.save_blob_len = blob.len();
            if blob.len() >= 4 {
                self.meridian_level = i32::from(blob[0]);
            }
        }
        let quest_level = session.quest_store().task_value(2950);
        if quest_level > 0 {
            self.meridian_level = quest_level;
        }
        let quest_zq = session.quest_store().task_value(2951);
        if quest_zq > 0 {
            self.zhen_qi = quest_zq;
        }
        let quest_qh = session.quest_store().task_value(2952);
        if quest_qh > 0 {
            self.qi_hai = quest_qh;
        }
    }

    fn bind_meridian_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        for close_name in ["BtnClose", "btnClose"] {
            if screen.tree.find(close_name).is_some() {
                set_widget_button(screen, close_name, Some(SCRIPT_MERIDIAN_CLOSE));
            }
        }
        if screen.tree.find("BtnTypeNext").is_some() {
            set_widget_button(screen, "BtnTypeNext", Some(SCRIPT_MERIDIAN_TYPE_NEXT));
        }
        if screen.tree.find("BtnNodeNext").is_some() {
            set_widget_button(screen, "BtnNodeNext", Some(SCRIPT_MERIDIAN_NODE_NEXT));
        }
        if screen.tree.find("m_btnNodes").is_some() {
            set_widget_button(screen, "m_btnNodes", Some(SCRIPT_MERIDIAN_NODE_NEXT));
        }
        strip_missing_sprites(screen, |hash| {
            crate::host::sprite_exists_in_pak(pak_source, hash)
        });
    }

    fn handle_f3_pet_action(&mut self, payload: &str, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let Some((idx_str, slot_str)) = payload.split_once(':') else {
            return false;
        };
        let Ok(btn_idx) = idx_str.parse::<usize>() else {
            return false;
        };
        let slot = slot_str.parse::<usize>().ok();
        if btn_idx != 1 && slot.is_none() {
            let msg = "No companion selected".to_owned();
            self.status_banner = Some(msg.clone());
            self.f3_status_banner = Some(msg);
            return true;
        }
        match btn_idx {
            0 => {
                let slot = slot.expect("checked above");
                ctx.session
                    .send_notify_envelope(C2sNotifyEnvelope::Standard(C2sNotify::pet_dismiss(
                        slot as u32,
                    )));
                self.status_banner = Some(format!("Pet dismiss queued (slot {slot})"));
            }
            1 => {
                let msg = "Opening Pet Book (KUiPetBook)".to_owned();
                self.status_banner = Some(msg.clone());
                self.f3_status_banner = Some(msg);
                // Delegated to CollectionUiState so CollectionCatalog & Follower tab open together.
                return false;
            }
            2 => {
                let slot = slot.expect("checked above");
                ctx.session
                    .send_notify_envelope(C2sNotifyEnvelope::Standard(C2sNotify::pet_lock(
                        slot as u32,
                    )));
                self.status_banner = Some(format!("Pet lock toggle queued (slot {slot})"));
            }
            3 => {
                let slot = slot.expect("checked above");
                let current_name = ctx
                    .session
                    .pet_summary()
                    .pets
                    .into_iter()
                    .find(|p| p.slot == slot)
                    .map(|p| p.display_name())
                    .unwrap_or_default();
                self.pet_rename_slot = Some(slot);
                self.pet_rename_buffer = current_name;
                self.status_banner = Some(format!(
                    "Editing pet name (slot {slot}): type & press Enter"
                ));
            }
            4 => {
                let slot = slot.expect("checked above");
                ctx.session
                    .send_notify_envelope(C2sNotifyEnvelope::Standard(C2sNotify::pet_auxiliary(
                        slot as u32,
                    )));
                self.status_banner = Some(format!("Pet auxiliary queued (slot {slot})"));
            }
            5 => {
                let slot = slot.expect("checked above");
                ctx.session
                    .send_notify_envelope(C2sNotifyEnvelope::Standard(C2sNotify::pet_call(
                        slot as u32,
                    )));
                self.status_banner = Some(format!("Pet call queued (slot {slot})"));
            }
            6 => {
                let slot = slot.expect("checked above");
                let is_active = ctx
                    .session
                    .pet_summary()
                    .pets
                    .iter()
                    .any(|p| p.slot == slot && p.active);
                let param = if is_active { -1 } else { slot as i32 };
                ctx.session
                    .send_notify_envelope(C2sNotifyEnvelope::Standard(
                        C2sNotify::pet_summon_or_rest(param),
                    ));
                self.status_banner = Some(if is_active {
                    "Pet rest queued".to_owned()
                } else {
                    format!("Pet summon queued (slot {slot})")
                });
            }
            _ => return false,
        }
        self.f3_status_banner = self.status_banner.clone();
        true
    }
}

impl ParityScreenModule for MeridianUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(MERIDIAN_PANEL_INI, MERIDIAN_PANEL_HASH));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        if let Some(archive) = archives
            .iter()
            .find(|pak| pak.contains_hash(LEGACY_MERIDIAN_HASH))
        {
            if let Ok(doc) = jx2_ui::load_layout_from_pak(archive, LEGACY_MERIDIAN_HASH) {
                docs.push(prepare_legacy_parity_doc(&doc, LEGACY_MERIDIAN_HASH));
            }
        }
    }

    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        if Self::is_own_screen_hash(screen.hash) {
            self.bind_meridian_widgets(screen, pak_source);
        }
    }

    fn hides_party_hud(&self, screen: &OpenScreen) -> bool {
        Self::is_own_screen_hash(screen.hash)
    }

    fn handle_open_target(
        &mut self,
        target: OpenTarget,
        _raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        if target != OpenTarget::Meridian {
            return false;
        }
        self.ensure_loaded(ctx.vfs);
        self.sync_from_session_state(ctx.session);
        if ctx
            .shell
            .screens()
            .iter()
            .any(|s| Self::is_own_screen_hash(s.hash))
        {
            self.close_meridian_screens(ctx.shell);
            return true;
        }
        if let Some(open_hash) = crate::host::open_preferred_world_screen(
            ctx.shell,
            ctx.pak_source,
            ctx.audio,
            LEGACY_MERIDIAN_HASH,
            MERIDIAN_PANEL_HASH,
            false,
        ) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == open_hash)
            {
                self.bind_meridian_widgets(screen, ctx.pak_source);
            }
        }
        true
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let UiAction::RunScript(script) = action else {
            return false;
        };
        if let Some(payload) = script.strip_prefix(SCRIPT_F3_PET_ACTION_PREFIX) {
            return self.handle_f3_pet_action(payload, ctx);
        }
        match script.as_str() {
            SCRIPT_MERIDIAN_CLOSE => {
                self.close_meridian_screens(ctx.shell);
                true
            }
            SCRIPT_MERIDIAN_TYPE_NEXT => {
                self.ensure_loaded(ctx.vfs);
                if let Some(cat) = &self.catalog {
                    if !cat.types.is_empty() {
                        self.selected_type_idx = (self.selected_type_idx + 1) % cat.types.len();
                        self.selected_node_idx = 0;
                    }
                }
                true
            }
            SCRIPT_MERIDIAN_NODE_NEXT => {
                self.ensure_loaded(ctx.vfs);
                if let Some(cat) = &self.catalog {
                    let type_id = cat.types.get(self.selected_type_idx).map_or(1, |t| t.id);
                    let count = cat.nodes.iter().filter(|n| n.type_id == type_id).count();
                    if count > 0 {
                        self.selected_node_idx = (self.selected_node_idx + 1) % count;
                    }
                }
                true
            }
            SCRIPT_F3_LEVEL_UP => {
                let (level, exp) = ctx.session.local_experience().unwrap_or((0, 0));
                let next_exp = ctx.session.local_next_level_exp().unwrap_or(0);
                let msg = if level >= 99 {
                    "Max level reached".to_owned()
                } else if next_exp > 0 && exp >= next_exp as u64 {
                    ctx.session
                        .send_notify_envelope(C2sNotifyEnvelope::Standard(C2sNotify::new(
                            SUB_LEVEL_UP,
                            0,
                        )));
                    format!("Level-up requested at Lv.{level} (C2S 0x26/0x06)")
                } else {
                    format!("EXP {exp}/{next_exp} needed for level up")
                };
                self.status_banner = Some(msg.clone());
                self.f3_status_banner = Some(msg);
                true
            }
            SCRIPT_F3_LEVEL_UP_FAIR => self.handle_open_target(OpenTarget::Meridian, "Fair", ctx),
            SCRIPT_F3_MP_CREATE_TASK => {
                ctx.session
                    .send_notify_envelope(C2sNotifyEnvelope::Standard(
                        C2sNotify::master_prentice_create_task(),
                    ));
                self.status_banner =
                    Some("Master/Prentice create task sent (C2S 0x26/0x33)".to_owned());
                true
            }
            SCRIPT_F3_MP_CHANGE_WORDS => {
                let edited = ctx
                    .shell
                    .screens()
                    .iter()
                    .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
                    .and_then(|s| {
                        s.tree
                            .find("TabPage_3_EditMasterWords")
                            .and_then(|id| s.tree.widget(id))
                            .and_then(|w| w.props.get_text("$Text"))
                            .map(|t| t.into_owned())
                    })
                    .unwrap_or_default();
                let words = if edited.trim().is_empty() {
                    ctx.session
                        .master_prentice_view()
                        .map(|v| v.words)
                        .unwrap_or_default()
                } else {
                    edited
                };
                ctx.session
                    .send_master_prentice(C2sMasterPrentice::change_words(words));
                self.status_banner = Some("Master words update sent (C2S 0x57/0x06)".to_owned());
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
        let Some(slot) = self.pet_rename_slot else {
            return false;
        };
        let f3_tab2_open = ctx.shell.screens().iter().any(|s| {
            s.hash == LEGACY_F3_FRAME_HASH
                && s.tree
                    .find("TabPage_2")
                    .and_then(|id| s.tree.widget(id))
                    .is_some_and(|w| !w.flags.contains(WidgetFlags::HIDDEN))
        });
        if !f3_tab2_open {
            self.pet_rename_slot = None;
            self.pet_rename_buffer.clear();
            return false;
        }
        match event {
            InputEvent::CharReceived(ch) => {
                if !ch.is_control() && self.pet_rename_buffer.len() < 15 {
                    self.pet_rename_buffer.push(*ch);
                }
                result.consumed = true;
                result.redraw = true;
                true
            }
            InputEvent::KeyDown {
                code: KeyCode::Backspace,
                ..
            } => {
                self.pet_rename_buffer.pop();
                result.consumed = true;
                result.redraw = true;
                true
            }
            InputEvent::KeyDown {
                code: KeyCode::Enter | KeyCode::NumpadEnter,
                is_repeat: false,
            } => {
                let new_name = self.pet_rename_buffer.trim().to_owned();
                if !new_name.is_empty() {
                    ctx.session
                        .send_on_notify_string(C2sOnNotifyString::pet_rename(
                            slot as u32,
                            &new_name,
                        ));
                    self.status_banner = Some(format!("Pet rename sent: {new_name}"));
                }
                self.pet_rename_slot = None;
                self.pet_rename_buffer.clear();
                result.consumed = true;
                result.redraw = true;
                true
            }
            InputEvent::KeyDown {
                code: KeyCode::Escape,
                is_repeat: false,
            } => {
                self.pet_rename_slot = None;
                self.pet_rename_buffer.clear();
                result.consumed = true;
                result.redraw = true;
                true
            }
            _ => false,
        }
    }

    fn on_parity_s2c(&mut self, event: &ParityS2cEvent, ctx: &mut ParityModuleCtx<'_>) -> bool {
        match event {
            ParityS2cEvent::PlayerSaveBlobSync(pkt) if pkt.category == 1 => {
                let slice = pkt.active_slice();
                self.save_blob_len = slice.len();
                if let Some(&lv) = slice.first() {
                    self.meridian_level = i32::from(lv);
                }
                for (idx, &val) in slice.iter().skip(1).take(16).enumerate() {
                    if val > 0 {
                        self.node_levels.insert((idx + 1) as i32, i32::from(val));
                    }
                }
                true
            }
            ParityS2cEvent::SubsystemDataSync(pkt) if pkt.subsystem_id == 0 => {
                self.subsystem_entries = pkt.entries.len();
                for entry in &pkt.entries {
                    let node_id = i32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]);
                    let node_lv = i32::from_le_bytes([entry[4], entry[5], entry[6], entry[7]]);
                    if node_id > 0 {
                        self.node_levels.insert(node_id, node_lv);
                    }
                }
                let _ = ctx;
                true
            }
            _ => false,
        }
    }

    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        self.sync_from_session_state(ctx.session);
        if let Some(screen) = ctx
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| Self::is_own_screen_hash(s.hash))
        {
            set_text_prop(screen, "m_txtQiHai", &self.qi_hai.to_string());
            let max_zq = self
                .catalog
                .as_ref()
                .and_then(|c| c.levels.iter().find(|l| l.level == self.meridian_level))
                .map_or(0, |l| l.max_zhen_qi);
            set_text_prop(
                screen,
                "m_txtZhenQi",
                &format!("{}/{}", self.zhen_qi, max_zq),
            );
        }
        if !ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F3_FRAME_HASH)
        {
            self.f3_status_banner = None;
        }
        let mp_epoch = ctx.session.master_prentice_epoch();
        if mp_epoch != self.last_mp_epoch {
            self.last_mp_epoch = mp_epoch;
            if let Some(f3) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            {
                if let Some(words_id) = f3.tree.find("TabPage_3_EditMasterWords") {
                    if f3.edits().focused() != Some(words_id) {
                        if let Some(w) = f3.tree.widget_mut(words_id) {
                            w.props.insert("$Text", jx2_ui::RawValue::text(""));
                        }
                    }
                }
            }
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
        if screen.hash == LEGACY_F3_FRAME_HASH {
            if let Some(slot) = self.pet_rename_slot {
                if let Some((panel_rect, clip)) = panel_clip_rect(screen, viewport) {
                    let bar = RectI::new(panel_rect.x + 18, panel_rect.bottom() - 40, 260, 24);
                    append_solid_box(
                        part,
                        screen.root,
                        bar,
                        [20, 24, 34, 240],
                        [212, 184, 112, 255],
                        clip,
                    );
                    push_overlay_text(
                        part,
                        screen,
                        clip,
                        RectI::new(bar.x + 6, bar.y + 3, bar.width - 12, 18),
                        &format!("Rename pet #{slot}: {}_", self.pet_rename_buffer),
                        [255, 224, 140],
                    );
                }
            } else if let Some(msg) = &self.f3_status_banner {
                if let Some((panel_rect, clip)) = panel_clip_rect(screen, viewport) {
                    let bar_w = (panel_rect.width - 36).clamp(160, 340);
                    let bar = RectI::new(panel_rect.x + 18, panel_rect.bottom() - 36, bar_w, 22);
                    append_solid_box(
                        part,
                        screen.root,
                        bar,
                        [20, 24, 34, 232],
                        [136, 172, 152, 255],
                        clip,
                    );
                    push_overlay_text(
                        part,
                        screen,
                        clip,
                        RectI::new(bar.x + 6, bar.y + 2, bar.width - 12, 18),
                        msg,
                        [232, 240, 224],
                    );
                }
            }
            return;
        }
        if !Self::is_own_screen_hash(screen.hash) {
            return;
        }
        prepend_panel_background(
            screen,
            part,
            viewport,
            [18, 22, 32, 236],
            [116, 168, 142, 255],
        );
        let Some((panel_rect, clip)) = panel_clip_rect(screen, viewport) else {
            return;
        };
        let info_rect = RectI::new(
            panel_rect.x + 16,
            panel_rect.y + 42,
            (panel_rect.width - 32).max(160),
            124,
        );
        append_solid_box(
            part,
            screen.root,
            info_rect,
            [24, 30, 42, 220],
            [90, 128, 112, 255],
            clip,
        );
        let cat = self.catalog.as_ref();
        let active_level =
            cat.and_then(|c| c.levels.iter().find(|l| l.level == self.meridian_level));
        let level_name = active_level.map_or("Chưa khai thông", |l| l.name.as_str());
        let attr_limit = active_level.map_or(0, |l| l.add_attr_max_limit);
        let type_entry = cat.and_then(|c| c.types.get(self.selected_type_idx));
        let type_id = type_entry.map_or(1, |t| t.id);
        let type_name = type_entry.map_or("-", |t| t.name.as_str());
        let first_node = type_entry.map_or(0, |t| t.first_node_id);
        let type_nodes: Vec<_> = cat
            .map(|c| c.nodes.iter().filter(|n| n.type_id == type_id).collect())
            .unwrap_or_default();
        let active_node = type_nodes.get(self.selected_node_idx).copied();
        let node_line = match active_node {
            Some(n) => {
                let lv = self.node_levels.get(&n.id).copied().unwrap_or(0);
                let attr_desc = cat
                    .and_then(|c| c.attribs.get(&n.attr_id1))
                    .map(|a| format!("#{} {} ({})", a.attr_id, a.attr_name, a.desc))
                    .unwrap_or_else(|| "-".to_owned());
                let linked_conns = cat.map_or(0, |c| {
                    c.connections
                        .iter()
                        .filter(|conn| conn.from_node_id == n.id || conn.to_node_id == n.id)
                        .count()
                });
                format!(
                    "Node #{}: {} Lv.{}/{} ({},{}) links={} | {}",
                    n.id, n.name, lv, n.max_level, n.pos.0, n.pos.1, linked_conns, attr_desc
                )
            }
            None => "Node: (none loaded)".to_owned(),
        };
        let table_line = format!(
            "Tables: levels={} types={} nodes={} conns={} | blob={}B sub={}",
            cat.map_or(0, |c| c.levels.len()),
            cat.map_or(0, |c| c.types.len()),
            cat.map_or(0, |c| c.nodes.len()),
            cat.map_or(0, |c| c.connections.len()),
            self.save_blob_len,
            self.subsystem_entries
        );
        let lines = [
            format!(
                "Meridian Lv.{}: {level_name} (+attr {}) | QiHai={} ZhenQi={}",
                self.meridian_level, attr_limit, self.qi_hai, self.zhen_qi
            ),
            format!(
                "Channel: [{type_id}] {type_name} (first #{first_node}, {} nodes)",
                type_nodes.len()
            ),
            node_line,
            table_line,
            self.status_banner
                .clone()
                .unwrap_or_else(|| "Select channel/node to inspect meridian progress".to_owned()),
        ];
        for (idx, line) in lines.iter().enumerate() {
            push_overlay_text(
                part,
                screen,
                clip,
                RectI::new(
                    info_rect.x + 8,
                    info_rect.y + 8 + (idx as i32) * 22,
                    info_rect.width - 16,
                    18,
                ),
                line,
                if idx == 0 {
                    [166, 255, 202]
                } else {
                    [232, 238, 245]
                },
            );
        }
    }

    fn reset(&mut self) {
        self.selected_type_idx = 0;
        self.selected_node_idx = 0;
        self.meridian_level = 0;
        self.zhen_qi = 0;
        self.qi_hai = 0;
        self.save_blob_len = 0;
        self.subsystem_entries = 0;
        self.node_levels.clear();
        self.pet_rename_slot = None;
        self.pet_rename_buffer.clear();
        self.last_mp_epoch = 0;
        self.status_banner = None;
        self.f3_status_banner = None;
    }
}
