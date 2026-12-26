//! Imperial Bureau (IB) shop (`KUiIbFrame`), main button (`KUiIbMainButton`), and preview UI state (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::{count_bag_coins, GameSession, GameSessionParityExt, IbShopState, ParityS2cEvent};
use jx2_item::{IbShopCatalog, DEFAULT_COIN_ITEM_KEY};
use jx2_protocol::C2sNotifyEnvelope;
use jx2_ui::render::{append_solid_box, PakSpriteSource};
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawList, LayoutDoc, OpenScreen, PointI, RectI, ShellResult,
    UiAction, WidgetFlags, WndClass,
};
use jx2_vfs::{PakArchive, VirtualFileSystem};

use crate::host::enhance::{prepare_legacy_parity_doc, push_overlay_text};
use crate::host::trade::set_text_prop;
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::{set_widget_button, strip_missing_sprites};
use crate::role_select::{panel_clip_rect, prepend_panel_background};
use crate::script_bridge::OpenTarget;

pub const LEGACY_IB_MAIN_BUTTON_HASH: u32 = 0xafbd_6ec0; // \ui\第三版\IB_主界面按钮.ini
pub const LEGACY_IB_NAV_HASH: u32 = 0xe5a4_fab7; // \ui\第三版\IB_导航.ini
pub const LEGACY_IB_FRAME_HASH: u32 = 0x7049_267f; // \ui\第三版\IB_信息分页.ini
pub const LEGACY_IB_OTHER_TYPE_HASH: u32 = 0x17d5_67eb; // \ui\第三版\IB_其他类型.ini
pub const LEGACY_IB_PREVIEW_HASH: u32 = 0xe497_f5d8; // \ui\第三版\IB_试衣间.ini
pub const LEGACY_IB_SILVER_HASH: u32 = 0x8a8b_42ee; // \ui\第三版\IB_碎银.ini
pub const LEGACY_IB_RESULT_HASH: u32 = 0x0af7_e814; // \ui\第三版\IB_交易结果.ini

pub(crate) const IB_FRAME_PANEL_HASH: u32 = 0x4A58_3620;
pub(crate) const IB_MAIN_BUTTON_PANEL_HASH: u32 = 0x4A58_3621;

const SCRIPT_IB_OPEN: &str = "__jx2_ib_open()";
pub(crate) const SCRIPT_IB_LOCK_STORE: &str = "__jx2_ib_lock_store()";
const SCRIPT_IB_CLOSE: &str = "__jx2_ib_close()";
const SCRIPT_IB_CONFIRM: &str = "__jx2_ib_confirm()";
const SCRIPT_IB_PREV_PAGE: &str = "__jx2_ib_prev_page()";
const SCRIPT_IB_NEXT_PAGE: &str = "__jx2_ib_next_page()";
const SCRIPT_IB_DEC_COUNT: &str = "__jx2_ib_dec_count()";
const SCRIPT_IB_INC_COUNT: &str = "__jx2_ib_inc_count()";
const SCRIPT_IB_NEXT_SORT: &str = "__jx2_ib_next_sort()";
const SCRIPT_IB_NEXT_ITEM: &str = "__jx2_ib_next_item()";
const SCRIPT_IB_TAB_NAV: &str = "__jx2_ib_tab_nav()";
const SCRIPT_IB_TAB_SILVER: &str = "__jx2_ib_tab_silver()";
const SCRIPT_IB_TAB_CUR_PAY: &str = "__jx2_ib_tab_cur_pay()";
const SCRIPT_IB_TAB_LAST_PAY: &str = "__jx2_ib_tab_last_pay()";
const SCRIPT_IB_TAB_SORT_PREFIX: &str = "__jx2_ib_tab_sort:";
const SCRIPT_IB_PREVIEW_OPEN: &str = "__jx2_ib_preview_open()";
const SCRIPT_IB_PREVIEW_CLOSE: &str = "__jx2_ib_preview_close()";
const SCRIPT_IB_PREVIEW_LEFT: &str = "__jx2_ib_preview_left()";
const SCRIPT_IB_PREVIEW_RIGHT: &str = "__jx2_ib_preview_right()";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IbShopTab {
    #[default]
    Navigation,
    Silver,
    OtherType(u8),
    CurPay,
    LastPay,
    Result,
}

impl IbShopTab {
    pub const fn pad_hash(self) -> u32 {
        match self {
            Self::Navigation => LEGACY_IB_NAV_HASH,
            Self::Silver => LEGACY_IB_SILVER_HASH,
            Self::OtherType(_) | Self::CurPay | Self::LastPay => LEGACY_IB_OTHER_TYPE_HASH,
            Self::Result => LEGACY_IB_RESULT_HASH,
        }
    }
}

fn hide_layout_sections(doc: &mut LayoutDoc, names: &[&str]) {
    for name in names {
        if let Some(idx) = doc.index_of(name) {
            doc.sections[idx]
                .explicit
                .insert("Hide", jx2_ui::layout::RawValue::text("1"));
        }
    }
}

fn promote_text_sections(doc: &mut LayoutDoc, names: &[&str]) {
    for name in names {
        if let Some(idx) = doc.index_of(name) {
            let sec = &mut doc.sections[idx];
            sec.class = WndClass::WndText;
            sec.explicit
                .insert("._WndType", jx2_ui::layout::RawValue::text("WndText"));
        }
    }
}

pub(crate) fn prepare_ib_frame_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = archive_doc.clone();
    doc.hash = LEGACY_IB_FRAME_HASH;
    let root_name = if doc.index_of("MainHead").is_some() {
        "MainHead"
    } else {
        "Main"
    };
    crate::minimap::reparent_unlinked_to_root(&mut doc, root_name);
    hide_layout_sections(
        &mut doc,
        &[
            "MainHead_01",
            "VipLevelToExp",
            "OutputResult",
            "OperationTips",
            "BtnPadInfo",
        ],
    );
    promote_text_sections(&mut doc, &["WndTitle", "TxtVipLevel", "TxtVipExp"]);
    doc
}

pub(crate) fn prepare_ib_nav_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, LEGACY_IB_NAV_HASH);
    hide_layout_sections(&mut doc, &["ImgInterval", "Conversion"]);
    doc
}

pub(crate) fn prepare_ib_other_type_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, LEGACY_IB_OTHER_TYPE_HASH);
    hide_layout_sections(&mut doc, &["ImgTradeInterval", "CommonString"]);
    promote_text_sections(
        &mut doc,
        &[
            "ItemName",
            "NoItemMsg",
            "txtPrice",
            "BigExpMp",
            "BigJJMp",
            "txtExpMp",
            "txtJJMp",
        ],
    );
    doc
}

pub(crate) fn prepare_ib_silver_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, LEGACY_IB_SILVER_HASH);
    promote_text_sections(&mut doc, &["ItemName"]);
    doc
}

pub(crate) fn prepare_ib_result_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, LEGACY_IB_RESULT_HASH);
    if doc.index_of("OutputResult").is_none() {
        let extra = parse_layout(
            b"[OutputResult]\n._WndType=WndText\nLeft=16\nTop=16\nWidth=578\nHeight=318\nFont=12\nColor=255,255,255\nMultiLine=1\n$Text=\n",
            0,
        );
        if let Some(mut sec) = extra.sections.into_iter().next() {
            sec.parent_index = doc.root;
            sec.implicit_parent = false;
            doc.sections.push(sec);
        }
    }
    doc
}

pub fn extract_vip_level_thresholds(doc: &LayoutDoc) -> Vec<(u8, i32)> {
    let Some(vip_idx) = doc.index_of("VipLevelToExp") else {
        return Vec::new();
    };
    let sec = &doc.sections[vip_idx];
    (1u8..=10)
        .filter_map(|lvl| sec.get_i32(&format!("VIP_{lvl}")).map(|exp| (lvl, exp)))
        .collect()
}

pub(crate) fn is_ib_frame_hash(hash: u32) -> bool {
    matches!(hash, LEGACY_IB_FRAME_HASH | IB_FRAME_PANEL_HASH)
}

pub(crate) fn is_ib_child_pad_hash(hash: u32) -> bool {
    matches!(
        hash,
        LEGACY_IB_NAV_HASH
            | LEGACY_IB_OTHER_TYPE_HASH
            | LEGACY_IB_SILVER_HASH
            | LEGACY_IB_RESULT_HASH
    )
}

fn position_child_pad(shell: &mut DawnUiShell, target_hash: u32) {
    let Some((frame_x, frame_y)) = shell
        .screens()
        .iter()
        .find(|s| is_ib_frame_hash(s.hash))
        .and_then(|s| s.tree.widget(s.root).map(|w| (w.absolute.x, w.absolute.y)))
    else {
        return;
    };
    let (authored_left, authored_top) = shell
        .loader()
        .by_hash(target_hash)
        .and_then(|d| d.root.and_then(|r| d.sections.get(r)))
        .map_or((0, 0), |s| {
            (
                s.get_i32("Left").unwrap_or(0),
                s.get_i32("Top").unwrap_or(0),
            )
        });
    let target_pos = PointI::new(frame_x + authored_left, frame_y + authored_top);
    let already_positioned = shell
        .screens()
        .iter()
        .find(|s| s.hash == target_hash)
        .and_then(|s| s.tree.widget(s.root).map(|w| (w.local.x, w.local.y)))
        == Some((target_pos.x, target_pos.y));
    if !already_positioned {
        shell.set_screen_position(target_hash, target_pos);
    }
}

const IB_FRAME_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=160\nTop=48\nWidth=480\nHeight=380\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=300\nHeight=22\nFont=14\nColor=255,232,160\n$Text=IMPERIAL BUREAU SHOP\n\
[BtnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=408\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[BtnNavigation]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=42\nWidth=110\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next Category\n\
[BtnNextItem]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=136\nTop=42\nWidth=92\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next Item\n\
[BtnPreviousPage]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=338\nWidth=72\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Prev\n\
[BtnNextPage]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=96\nTop=338\nWidth=72\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next\n\
[btnDecCount]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=210\nTop=338\nWidth=36\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=-\n\
[btnInsCount]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=254\nTop=338\nWidth=36\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=+\n\
[BtnConfirm]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=354\nTop=338\nWidth=110\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Buy\n";

const IB_MAIN_BUTTON_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=720\nTop=12\nWidth=64\nHeight=32\n\
[BtnOpen]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=2\nTop=2\nWidth=60\nHeight=28\nFont=12\nColor=255,232,160\nOverColor=255,255,255\n$Label=IB\n";

#[derive(Debug)]
pub(crate) struct IbShopUiState {
    catalog: Option<IbShopCatalog>,
    state: IbShopState,
    selected_pos: u16,
    quantity: u32,
    status_banner: Option<String>,
    active_tab: IbShopTab,
    // TODO(FEAT-15-46-03): feed preview_yaw_step into RolePreviewRenderer (U-IB-2)
    preview_yaw_step: i32,
}

impl Default for IbShopUiState {
    fn default() -> Self {
        Self {
            catalog: None,
            state: IbShopState::default(),
            selected_pos: 0,
            quantity: 1,
            status_banner: None,
            active_tab: IbShopTab::default(),
            preview_yaw_step: 0,
        }
    }
}

/// Legacy `CanOpenIbShop` (`z_unpacked.exe 0x0066c0c0..0x0066c127`).
/// See `docs/evidence/ibshop-end-to-end-parity.md` §3.1.
pub(crate) fn can_open_ib_shop(shell: &DawnUiShell, session: &GameSession) -> bool {
    let blocked_by_screen = shell.screens().iter().any(|s| {
        jx2_ui::is_f4_screen_hash(s.hash)
            || crate::host::shop::is_shop_panel_hash(s.hash)
            || crate::host::storage::is_storage_panel_hash(s.hash)
            || crate::host::stall::is_stall_manage_hash(s.hash)
            || crate::host::stall::is_stall_buy_hash(s.hash)
            || matches!(
                s.hash,
                crate::host::bounty::LEGACY_DICE_HASH | crate::host::bounty::LEGACY_DICE_FRAME_HASH
            )
        // TODO(FEAT-15-44): add KUiInformation2 (提示2.ini) & Roll/Loot (滚动选择界面.ini) hashes once wired.
    });
    if blocked_by_screen {
        return false;
    }
    let blocked_by_player = session
        .sim
        .world
        .local_player
        .and_then(|key| session.sim.world.get(key))
        .is_some_and(|ent| {
            matches!(
                ent.doing,
                jx2_world::NpcDoing::Death
                    | jx2_world::NpcDoing::Corpse
                    | jx2_world::NpcDoing::Stall
            )
        });
    !blocked_by_player
}

impl IbShopUiState {
    fn ensure_loaded(&mut self, vfs: Option<&Arc<VirtualFileSystem>>) {
        let Some(vfs) = vfs else {
            return;
        };
        if self.catalog.is_none() {
            match IbShopCatalog::from_vfs(vfs) {
                Ok(cat) => self.catalog = Some(cat),
                Err(err) => {
                    self.status_banner = Some(format!("IBShop config error: {err}"));
                }
            }
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        self.state.is_open()
    }

    pub(crate) const fn active_tab(&self) -> IbShopTab {
        self.active_tab
    }

    pub(crate) const fn preview_yaw_step(&self) -> i32 {
        // TODO(FEAT-15-46-03): feed preview_yaw_step into RolePreviewRenderer (U-IB-2)
        self.preview_yaw_step
    }

    fn is_frame_hash(hash: u32) -> bool {
        is_ib_frame_hash(hash)
    }

    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(
            hash,
            LEGACY_IB_MAIN_BUTTON_HASH
                | LEGACY_IB_NAV_HASH
                | LEGACY_IB_FRAME_HASH
                | LEGACY_IB_OTHER_TYPE_HASH
                | LEGACY_IB_SILVER_HASH
                | LEGACY_IB_RESULT_HASH
                | LEGACY_IB_PREVIEW_HASH
                | IB_FRAME_PANEL_HASH
                | IB_MAIN_BUTTON_PANEL_HASH
        )
    }

    fn reconcile_open_state(&mut self, shell: &mut DawnUiShell) {
        if self.state.is_open() && !shell.screens().iter().any(|s| Self::is_frame_hash(s.hash)) {
            self.close_ib_frame(shell);
        }
    }

    pub(crate) fn close_ib_frame(&mut self, shell: &mut DawnUiShell) {
        let ids: Vec<_> = shell
            .screens()
            .iter()
            .filter(|s| {
                Self::is_frame_hash(s.hash)
                    || is_ib_child_pad_hash(s.hash)
                    || s.hash == LEGACY_IB_PREVIEW_HASH
            })
            .map(|s| s.id)
            .collect();
        for id in ids {
            let _ = shell.close(id);
        }
        self.state.close_local();
        self.active_tab = IbShopTab::default();
        self.preview_yaw_step = 0;
    }

    pub(crate) fn switch_tab(&mut self, tab: IbShopTab, ctx: &mut ParityModuleCtx<'_>) {
        let target_hash = tab.pad_hash();
        let stale_ids: Vec<_> = ctx
            .shell
            .screens()
            .iter()
            .filter(|s| is_ib_child_pad_hash(s.hash) && s.hash != target_hash)
            .map(|s| s.id)
            .collect();
        for id in stale_ids {
            let _ = ctx.shell.close(id);
        }
        if ctx.shell.open(target_hash) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == target_hash)
            {
                bind_ib_buttons(screen, ctx.pak_source);
            }
            position_child_pad(ctx.shell, target_hash);
        }
        if ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_IB_PREVIEW_HASH)
        {
            let _ = ctx.shell.open(LEGACY_IB_PREVIEW_HASH);
        }
        self.active_tab = tab;
        match tab {
            IbShopTab::Silver => {
                self.state.set_sort(0);
                ctx.session.request_ib_shop_page(0, 1);
            }
            IbShopTab::OtherType(sort) => {
                let s = sort.max(1);
                self.state.set_sort(s);
                ctx.session
                    .request_ib_shop_page(s, self.state.active_page());
            }
            _ => {}
        }
    }

    fn open_preview_shell(&mut self, ctx: &mut ParityModuleCtx<'_>) {
        self.preview_yaw_step = 0;
        if ctx.shell.open(LEGACY_IB_PREVIEW_HASH) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == LEGACY_IB_PREVIEW_HASH)
            {
                bind_ib_buttons(screen, ctx.pak_source);
            }
        }
    }

    fn close_preview_shell(&mut self, shell: &mut DawnUiShell) {
        let ids: Vec<_> = shell
            .screens()
            .iter()
            .filter(|s| s.hash == LEGACY_IB_PREVIEW_HASH)
            .map(|s| s.id)
            .collect();
        for id in ids {
            let _ = shell.close(id);
        }
        self.preview_yaw_step = 0;
    }

    fn open_ib_frame(&mut self, ctx: &mut ParityModuleCtx<'_>) {
        if !can_open_ib_shop(ctx.shell, ctx.session) {
            return;
        }
        self.ensure_loaded(ctx.vfs);
        ctx.session.open_ib_shop(0x64);
        let sort = self.state.active_sort().max(1);
        self.state.open(sort);
        if let Some(cat) = &self.catalog {
            if let Some(&first_page) = cat.pages_for_sort(sort).first() {
                self.state.set_page(first_page);
            }
        }
        self.selected_pos = 0;
        self.quantity = 1;
        if let Some(open_hash) = crate::host::open_preferred_world_screen(
            ctx.shell,
            ctx.pak_source,
            ctx.audio,
            LEGACY_IB_FRAME_HASH,
            IB_FRAME_PANEL_HASH,
            false,
        ) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == open_hash)
            {
                bind_ib_buttons(screen, ctx.pak_source);
            }
            self.switch_tab(IbShopTab::Navigation, ctx);
        }
    }

    fn step_page(&mut self, delta: i32) {
        let cur = self.state.active_page();
        let next = if let Some(cat) = &self.catalog {
            let pages = cat.pages_for_sort(self.state.active_sort());
            if pages.is_empty() {
                1
            } else if let Some(idx) = pages.iter().position(|&p| p == cur) {
                let next_idx = if delta < 0 {
                    idx.saturating_sub(1)
                } else {
                    (idx + 1).min(pages.len() - 1)
                };
                pages[next_idx]
            } else if delta < 0 {
                pages
                    .iter()
                    .copied()
                    .rfind(|&p| p < cur)
                    .unwrap_or(pages[0])
            } else {
                pages
                    .iter()
                    .copied()
                    .find(|&p| p > cur)
                    .unwrap_or(*pages.last().unwrap_or(&1))
            }
        } else if delta < 0 {
            cur.saturating_sub(1).max(1)
        } else {
            cur.saturating_add(1)
        };
        self.state.set_page(next);
        self.selected_pos = 0;
    }

    fn step_selection(&mut self, session: &GameSession, delta: i32) -> bool {
        let view = self
            .state
            .project_view(self.catalog.as_ref(), session.inventory());
        if view.page_items.is_empty() {
            self.selected_pos = 0;
            return false;
        }
        let len = view.page_items.len();
        let cur_idx = view
            .page_items
            .iter()
            .position(|item| item.pos == self.selected_pos)
            .unwrap_or(0);
        let next_idx = if delta < 0 {
            (cur_idx + len - 1) % len
        } else {
            (cur_idx + 1) % len
        };
        self.selected_pos = view.page_items[next_idx].pos;
        true
    }

    fn checkout_selected(&mut self, session: &mut GameSession) -> bool {
        let view = self
            .state
            .project_view(self.catalog.as_ref(), session.inventory());
        let sort = view.active_sort;
        let page = view.active_page;
        match self.state.checkout(
            self.catalog.as_ref(),
            session.inventory(),
            session.silver_ledger().bag_silver(),
            session.local_ib_gold_coin(),
            0,
            sort,
            page,
            self.selected_pos,
            self.quantity,
        ) {
            Ok(packets) => {
                for pkt in packets {
                    session.send_notify_envelope(C2sNotifyEnvelope::Big(pkt));
                }
                self.status_banner = Some(format!(
                    "Purchased sort={sort} page={page} pos={} x{} (C2S 0x55 sub 0x00)",
                    self.selected_pos, self.quantity
                ));
            }
            Err(err) => {
                self.status_banner = Some(format!("IBShop checkout blocked: {err}"));
            }
        }
        true
    }
}

fn ib_header_rect(panel_rect: RectI) -> RectI {
    RectI::new(
        panel_rect.x + 16,
        panel_rect.y + 72,
        (panel_rect.width - 32).max(120),
        240,
    )
}

fn ib_row_rect(panel_rect: RectI, idx: usize) -> RectI {
    let header_rect = ib_header_rect(panel_rect);
    RectI::new(
        header_rect.x + 8,
        header_rect.y + 32 + (idx as i32) * 24,
        header_rect.width - 16,
        22,
    )
}

fn bind_ib_buttons(screen: &mut OpenScreen, pak_source: Option<&Rc<RefCell<PakSpriteSource>>>) {
    if let Some(w) = screen.tree.widget_mut(screen.root) {
        if w.class == WndClass::WndWindow
            && w.props.get_bytes("Image").is_some_and(|b| !b.is_empty())
        {
            w.class = WndClass::WndImage;
        }
        w.flags.remove(WidgetFlags::DUMMY);
        if is_ib_child_pad_hash(screen.hash) {
            w.flags.insert(WidgetFlags::PENETRABLE);
        }
    }
    if screen.hash == LEGACY_IB_PREVIEW_HASH {
        if screen.tree.find("BtnClose").is_some() {
            set_widget_button(screen, "BtnClose", Some(SCRIPT_IB_PREVIEW_CLOSE));
        }
        if screen.tree.find("BtnTurnLeft").is_some() {
            set_widget_button(screen, "BtnTurnLeft", Some(SCRIPT_IB_PREVIEW_LEFT));
        }
        if screen.tree.find("BtnTurnRight").is_some() {
            set_widget_button(screen, "BtnTurnRight", Some(SCRIPT_IB_PREVIEW_RIGHT));
        }
        strip_missing_sprites(screen, |hash| {
            crate::host::sprite_exists_in_pak(pak_source, hash)
        });
        return;
    }
    if screen.tree.find("BtnOpen").is_some() {
        set_widget_button(screen, "BtnOpen", Some(SCRIPT_IB_OPEN));
    }
    if screen.tree.find("BtnLockStore").is_some() {
        set_widget_button(screen, "BtnLockStore", Some(SCRIPT_IB_LOCK_STORE));
    }
    crate::host::trade::set_widget_visible(screen, "BtnNewServ", false);
    if screen.tree.find("BtnClose").is_some() {
        set_widget_button(screen, "BtnClose", Some(SCRIPT_IB_CLOSE));
    }
    if screen.hash == LEGACY_IB_FRAME_HASH {
        if screen.tree.find("BtnNavigation").is_some() {
            set_widget_button(screen, "BtnNavigation", Some(SCRIPT_IB_TAB_NAV));
        }
        if screen.tree.find("BtnInfoPad").is_some() {
            set_widget_button(screen, "BtnInfoPad", Some(SCRIPT_IB_NEXT_SORT));
        }
        if screen.tree.find("BtnCurPay").is_some() {
            set_widget_button(screen, "BtnCurPay", Some(SCRIPT_IB_TAB_CUR_PAY));
        }
        if screen.tree.find("BtnLastPay").is_some() {
            set_widget_button(screen, "BtnLastPay", Some(SCRIPT_IB_TAB_LAST_PAY));
        }
    } else if screen.hash == LEGACY_IB_NAV_HASH {
        if screen.tree.find("BtnShop").is_some() {
            let script = format!("{SCRIPT_IB_TAB_SORT_PREFIX}1");
            set_widget_button(screen, "BtnShop", Some(&script));
        }
    } else if screen.hash == IB_FRAME_PANEL_HASH && screen.tree.find("BtnNavigation").is_some() {
        set_widget_button(screen, "BtnNavigation", Some(SCRIPT_IB_NEXT_SORT));
    } else if screen.hash == LEGACY_IB_OTHER_TYPE_HASH {
        for name in ["ItemImg", "ImgBig"] {
            if screen.tree.find(name).is_some() {
                set_widget_button(screen, name, Some(SCRIPT_IB_PREVIEW_OPEN));
            }
        }
    }
    for name in ["BtnConfirm", "imgTrade"] {
        if screen.tree.find(name).is_some() {
            set_widget_button(screen, name, Some(SCRIPT_IB_CONFIRM));
        }
    }
    if screen.tree.find("BtnPreviousPage").is_some() {
        set_widget_button(screen, "BtnPreviousPage", Some(SCRIPT_IB_PREV_PAGE));
    }
    if screen.tree.find("BtnNextPage").is_some() {
        set_widget_button(screen, "BtnNextPage", Some(SCRIPT_IB_NEXT_PAGE));
    }
    if screen.tree.find("btnDecCount").is_some() {
        set_widget_button(screen, "btnDecCount", Some(SCRIPT_IB_DEC_COUNT));
    }
    if screen.tree.find("btnInsCount").is_some() {
        set_widget_button(screen, "btnInsCount", Some(SCRIPT_IB_INC_COUNT));
    }
    if screen.tree.find("BtnNextItem").is_some() {
        set_widget_button(screen, "BtnNextItem", Some(SCRIPT_IB_NEXT_ITEM));
    }
    strip_missing_sprites(screen, |hash| {
        crate::host::sprite_exists_in_pak(pak_source, hash)
    });
}

impl ParityScreenModule for IbShopUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(IB_FRAME_INI, IB_FRAME_PANEL_HASH));
        docs.push(parse_layout(IB_MAIN_BUTTON_INI, IB_MAIN_BUTTON_PANEL_HASH));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        for hash in [
            LEGACY_IB_MAIN_BUTTON_HASH,
            LEGACY_IB_NAV_HASH,
            LEGACY_IB_FRAME_HASH,
            LEGACY_IB_OTHER_TYPE_HASH,
            LEGACY_IB_SILVER_HASH,
            LEGACY_IB_RESULT_HASH,
            LEGACY_IB_PREVIEW_HASH,
        ] {
            if let Some(archive) = archives.iter().find(|pak| pak.contains_hash(hash)) {
                if let Ok(doc) = jx2_ui::load_layout_from_pak(archive, hash) {
                    let prepared = match hash {
                        LEGACY_IB_FRAME_HASH => prepare_ib_frame_doc(&doc),
                        LEGACY_IB_NAV_HASH => prepare_ib_nav_doc(&doc),
                        LEGACY_IB_OTHER_TYPE_HASH => prepare_ib_other_type_doc(&doc),
                        LEGACY_IB_SILVER_HASH => prepare_ib_silver_doc(&doc),
                        LEGACY_IB_RESULT_HASH => prepare_ib_result_doc(&doc),
                        _ => prepare_legacy_parity_doc(&doc, hash),
                    };
                    docs.push(prepared);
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
            bind_ib_buttons(screen, pak_source);
        }
    }

    fn hides_party_hud(&self, screen: &OpenScreen) -> bool {
        Self::is_frame_hash(screen.hash)
    }

    fn handle_open_target(
        &mut self,
        target: OpenTarget,
        _raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        if target != OpenTarget::IbShop {
            return false;
        }
        self.reconcile_open_state(ctx.shell);
        if self.state.is_open() {
            self.close_ib_frame(ctx.shell);
        } else {
            self.open_ib_frame(ctx);
        }
        true
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        self.reconcile_open_state(ctx.shell);
        let UiAction::RunScript(script) = action else {
            return false;
        };
        match script.as_str() {
            SCRIPT_IB_OPEN => {
                if self.state.is_open() {
                    self.close_ib_frame(ctx.shell);
                } else {
                    self.open_ib_frame(ctx);
                }
                true
            }
            SCRIPT_IB_CLOSE => {
                self.close_ib_frame(ctx.shell);
                true
            }
            SCRIPT_IB_CONFIRM => {
                self.ensure_loaded(ctx.vfs);
                self.checkout_selected(ctx.session)
            }
            SCRIPT_IB_PREV_PAGE => {
                self.ensure_loaded(ctx.vfs);
                self.step_page(-1);
                true
            }
            SCRIPT_IB_NEXT_PAGE => {
                self.ensure_loaded(ctx.vfs);
                self.step_page(1);
                true
            }
            SCRIPT_IB_DEC_COUNT => {
                self.quantity = self.quantity.saturating_sub(1).max(1);
                true
            }
            SCRIPT_IB_INC_COUNT => {
                self.quantity = self.quantity.saturating_add(1).min(999);
                true
            }
            SCRIPT_IB_TAB_NAV => {
                self.switch_tab(IbShopTab::Navigation, ctx);
                true
            }
            SCRIPT_IB_TAB_SILVER => {
                self.switch_tab(IbShopTab::Silver, ctx);
                true
            }
            SCRIPT_IB_TAB_CUR_PAY => {
                self.switch_tab(IbShopTab::CurPay, ctx);
                true
            }
            SCRIPT_IB_TAB_LAST_PAY => {
                self.switch_tab(IbShopTab::LastPay, ctx);
                true
            }
            SCRIPT_IB_PREVIEW_OPEN => {
                self.open_preview_shell(ctx);
                true
            }
            SCRIPT_IB_PREVIEW_CLOSE => {
                self.close_preview_shell(ctx.shell);
                true
            }
            SCRIPT_IB_PREVIEW_LEFT => {
                self.preview_yaw_step = self.preview_yaw_step.wrapping_sub(1);
                true
            }
            SCRIPT_IB_PREVIEW_RIGHT => {
                self.preview_yaw_step = self.preview_yaw_step.wrapping_add(1);
                true
            }
            SCRIPT_IB_NEXT_SORT => {
                self.ensure_loaded(ctx.vfs);
                let next = if let Some(cat) = &self.catalog {
                    let cur = self.state.active_sort();
                    cat.sorts
                        .iter()
                        .find(|s| s.sort_id > cur)
                        .or_else(|| cat.sorts.first())
                        .map_or(1, |s| s.sort_id.max(1))
                } else {
                    self.state.active_sort().saturating_add(1)
                };
                if let Some(cat) = &self.catalog {
                    if let Some(&first_page) = cat.pages_for_sort(next).first() {
                        self.state.set_page(first_page);
                    }
                }
                self.selected_pos = 0;
                self.switch_tab(IbShopTab::OtherType(next), ctx);
                true
            }
            SCRIPT_IB_NEXT_ITEM => {
                self.ensure_loaded(ctx.vfs);
                self.step_selection(ctx.session, 1);
                true
            }
            other => {
                if let Some(rest) = other.strip_prefix(SCRIPT_IB_TAB_SORT_PREFIX) {
                    let sort = rest.parse::<u8>().unwrap_or(1).max(1);
                    self.ensure_loaded(ctx.vfs);
                    self.switch_tab(IbShopTab::OtherType(sort), ctx);
                    true
                } else {
                    false
                }
            }
        }
    }

    fn on_input(
        &mut self,
        event: &InputEvent,
        ctx: &mut ParityModuleCtx<'_>,
        _result: &mut ShellResult,
    ) -> bool {
        self.reconcile_open_state(ctx.shell);
        if !self.state.is_open() || ctx.shell.has_modal() || ctx.shell.has_focused_edit() {
            return false;
        }
        let Some(frame_screen) = ctx
            .shell
            .screens()
            .iter()
            .rev()
            .find(|s| Self::is_frame_hash(s.hash) && ctx.shell.accepts_input(s.id))
        else {
            return false;
        };
        match event {
            InputEvent::MouseDown {
                button: MouseButton::Left,
                logical,
            } => {
                let cursor = PointI::new(logical.0.round() as i32, logical.1.round() as i32);
                let Some((panel_rect, clip)) = panel_clip_rect(frame_screen, ctx.shell.viewport())
                else {
                    return false;
                };
                if !clip.contains(cursor) {
                    return false;
                }
                let view = self
                    .state
                    .project_view(self.catalog.as_ref(), ctx.session.inventory());
                for (idx, item) in view.page_items.iter().take(6).enumerate() {
                    let row_rect = ib_row_rect(panel_rect, idx).intersect(&clip);
                    if !row_rect.is_empty() && row_rect.contains(cursor) {
                        self.selected_pos = item.pos;
                        return true;
                    }
                }
                false
            }
            InputEvent::KeyDown {
                code: KeyCode::ArrowUp,
                is_repeat: false,
            } => self.step_selection(ctx.session, -1),
            InputEvent::KeyDown {
                code: KeyCode::ArrowDown,
                is_repeat: false,
            } => self.step_selection(ctx.session, 1),
            _ => false,
        }
    }

    fn on_parity_s2c(&mut self, event: &ParityS2cEvent, ctx: &mut ParityModuleCtx<'_>) -> bool {
        if matches!(event, ParityS2cEvent::OpenIbShop(_)) {
            if can_open_ib_shop(ctx.shell, ctx.session) {
                self.open_ib_frame(ctx);
            }
            return true;
        }
        false
    }

    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        self.reconcile_open_state(ctx.shell);
        let can_open = can_open_ib_shop(ctx.shell, ctx.session);
        if !can_open && self.state.is_open() {
            self.close_ib_frame(ctx.shell);
        }
        let secs = ctx.session.quest_store().task_value(0x339).max(0);
        let plus = ctx.session.quest_store().task_value(0x33b) != 0;
        let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
        let lock_text = if plus {
            format!("+{h:02}:{m:02}:{s:02}")
        } else {
            format!("{h:02}:{m:02}:{s:02}")
        };
        for screen in ctx.shell.screens_mut() {
            if matches!(
                screen.hash,
                LEGACY_IB_MAIN_BUTTON_HASH | IB_MAIN_BUTTON_PANEL_HASH
            ) {
                crate::host::trade::set_widget_enabled(screen, "BtnOpen", can_open);
                crate::host::trade::set_widget_visible(screen, "BtnNewServ", false);
                set_text_prop(screen, "txtLockRemainTime", &lock_text);
            }
        }
        if !self.state.is_open() {
            return;
        }
        let child_hash = self.active_tab.pad_hash();
        position_child_pad(ctx.shell, child_hash);
        if let (Some(f_idx), Some(c_idx)) = (
            ctx.shell
                .screens()
                .iter()
                .position(|s| is_ib_frame_hash(s.hash)),
            ctx.shell
                .screens()
                .iter()
                .position(|s| s.hash == child_hash),
        ) {
            if f_idx > c_idx {
                let _ = ctx.shell.open(child_hash);
            }
        }
        if let Some(preview_idx) = ctx
            .shell
            .screens()
            .iter()
            .position(|s| s.hash == LEGACY_IB_PREVIEW_HASH)
        {
            let top_ib_idx = ctx
                .shell
                .screens()
                .iter()
                .rposition(|s| is_ib_frame_hash(s.hash) || s.hash == child_hash);
            if top_ib_idx.is_some_and(|top| preview_idx < top) {
                let _ = ctx.shell.open(LEGACY_IB_PREVIEW_HASH);
            }
        }
        let view = self
            .state
            .project_view(self.catalog.as_ref(), ctx.session.inventory());
        for screen in ctx.shell.screens_mut() {
            if Self::is_frame_hash(screen.hash) {
                set_text_prop(
                    screen,
                    "txtPage",
                    &format!("Sort {} Page {}", view.active_sort, view.active_page),
                );
            }
        }
    }

    fn draw_screen_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        viewport: (i32, i32),
        session: &GameSession,
        _last_cursor: PointI,
        _metrics: &dyn TextMetrics,
    ) {
        if !Self::is_frame_hash(screen.hash) {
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

        let coin_key = self
            .catalog
            .as_ref()
            .map_or(DEFAULT_COIN_ITEM_KEY, |c| c.coin_key);
        let coins = count_bag_coins(session.inventory(), coin_key);
        let view = self
            .state
            .project_view(self.catalog.as_ref(), session.inventory());

        let header_rect = ib_header_rect(panel_rect);
        append_solid_box(
            part,
            screen.root,
            header_rect,
            [28, 34, 48, 220],
            [92, 108, 134, 255],
            clip,
        );

        push_overlay_text(
            part,
            screen,
            clip,
            RectI::new(
                header_rect.x + 8,
                header_rect.y + 8,
                header_rect.width - 16,
                18,
            ),
            &format!(
                "Xu: {coins} | Sort {} Page {} | Qty {}",
                view.active_sort, view.active_page, self.quantity
            ),
            [255, 220, 140],
        );

        for (idx, item) in view.page_items.iter().take(6).enumerate() {
            let row_rect = ib_row_rect(panel_rect, idx);
            let is_selected = item.pos == self.selected_pos;
            if is_selected {
                append_solid_box(
                    part,
                    screen.root,
                    row_rect,
                    [56, 72, 104, 210],
                    [160, 190, 235, 255],
                    clip,
                );
            }
            let marker = if is_selected { ">" } else { " " };
            push_overlay_text(
                part,
                screen,
                clip,
                RectI::new(row_rect.x + 2, row_rect.y + 2, row_rect.width - 4, 18),
                &format!(
                    "{marker} [{}] {} ({} Xu)",
                    item.pos, item.name, item.want_count
                ),
                [235, 240, 250],
            );
        }

        if let Some(msg) = &self.status_banner {
            push_overlay_text(
                part,
                screen,
                clip,
                RectI::new(
                    header_rect.x + 8,
                    header_rect.y + header_rect.height - 24,
                    header_rect.width - 16,
                    18,
                ),
                msg,
                [150, 240, 180],
            );
        }
    }

    fn reset(&mut self) {
        self.state = IbShopState::default();
        self.selected_pos = 0;
        self.quantity = 1;
        self.status_banner = None;
        self.active_tab = IbShopTab::default();
        self.preview_yaw_step = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_item::{default_profile_rooms, EquipmentSlot, EQUIP_SLOT_COUNT};
    use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
    use jx2_protocol::{
        C2sNotifyBig, ClientPacket, ProtocolDispatcher, S2cNpcTagValueSync, ServerPacket,
    };

    fn seed_ib_gold_coin(session: &mut GameSession, player_id: u32, amount: u32) {
        let mut d = ProtocolDispatcher::new();
        let sync_player = ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 45,
            camp: 1,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 0,
            stat_17: 0,
            stat_19: 0,
            stat_1b: 0,
            stat_1d: 0,
            field_1f: 0,
            life: 100,
            field_27: 0,
            mana: 100,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 3 * 512 + 128,
            map_y: 3 * 1024 + 128,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "IbTester".to_string(),
            secondary_name: String::new(),
            feature_flags: 0,
            player_word_ee: 0,
            anti_addiction: AntiAddictionState::default(),
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        }));
        let bytes = d.encode_s2c(&sync_player).unwrap().to_vec();
        assert!(session.feed_network_frame(&bytes));

        let coin_sync = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: player_id,
            pairs: vec![
                (0x59, (amount & 0xffff) as u16),
                (0x5a, (amount >> 16) as u16),
            ],
        });
        let bytes = d.encode_s2c(&coin_sync).unwrap().to_vec();
        assert!(session.feed_network_frame(&bytes));
        assert_eq!(session.local_ib_gold_coin(), amount);
        let _ = session.drain_outbound_packets();
    }
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::LayoutLoader;
    use jx2_vfs::FindFileMode;
    use jx2_world::WorldSimulation;
    use std::path::PathBuf;

    #[test]
    fn ibshop_checkout_reads_bag_coins_and_emits_c2s_0x55_sub_0x00() {
        let client_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
        if !client_path.is_dir() {
            return;
        }
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            let archive = PakArchive::open(pak_path).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);

        let mut state = IbShopUiState::default();
        let ib_tsv = b"Sort\tPage\tX\tY\tDescription\tInformation\tGiveItem1Type\tGiveItem1Genre\tGiveItem1Detail\tGiveItem1Particular\tGiveItem1Count\tWantItem1Type\tWantItem1Genre\tWantItem1Detail\tWantItem1Particular\tWantItem1Count\tTimeLimit\tDayLimit\r\n\
                       1\t1\t1\t1\tTestScroll\t50 Xu\t6\t2\t1\t50001\t1\t10\t\t\t\t50\t0\t0\r\n";
        state.catalog = Some(IbShopCatalog::from_bytes(ib_tsv, None, None, None).expect("ib cat"));

        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("sim");
        let mut session = GameSession::new(sim);
        let slots: Vec<_> = (0..EQUIP_SLOT_COUNT as u8)
            .map(EquipmentSlot::new)
            .collect();
        session
            .configure_items(&vfs, &default_profile_rooms(), &slots)
            .expect("configure items");

        seed_ib_gold_coin(&mut session, 901, 120);

        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: None,
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };

        assert!(state.handle_open_target(OpenTarget::IbShop, "ibshop", &mut ctx));
        assert_eq!(
            ctx.session.drain_outbound_packets(),
            vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(
                jx2_protocol::C2sNotify::ib_shop_request_sorts()
            ))]
        );
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_INC_COUNT.into()), &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_CONFIRM.into()), &mut ctx));

        let sent = ctx.session.drain_outbound_packets();
        assert_eq!(
            sent,
            vec![
                ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig::new(
                    0x00,
                    u32::from_le_bytes([1, 1, 0, 0]),
                    50
                ))),
                ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig::new(
                    0x00,
                    u32::from_le_bytes([1, 1, 0, 0]),
                    50
                ))),
            ]
        );

        // Next checkout (2 * 50 = 100; note client inventory still has 120 until server sync,
        // so increment qty to 3 -> 150 > 120 -> blocked with InsufficientCoins, 0 packets).
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_INC_COUNT.into()), &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_CONFIRM.into()), &mut ctx));
        assert!(ctx.session.drain_outbound_packets().is_empty());
        assert!(state
            .status_banner
            .as_deref()
            .is_some_and(|s| s.contains("insufficient bag coins")));
    }

    #[test]
    fn ibshop_clamps_pages_selects_rows_via_input_and_reopens_after_smart_esc() {
        let client_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
        if !client_path.is_dir() {
            return;
        }
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            let archive = PakArchive::open(pak_path).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);

        let mut state = IbShopUiState::default();
        let ib_tsv = b"Sort\tPage\tX\tY\tDescription\tInformation\tGiveItem1Type\tGiveItem1Genre\tGiveItem1Detail\tGiveItem1Particular\tGiveItem1Count\tWantItem1Type\tWantItem1Genre\tWantItem1Detail\tWantItem1Particular\tWantItem1Count\tTimeLimit\tDayLimit\r\n\
                       1\t1\t1\t1\tItemA\t10 Xu\t6\t2\t1\t50001\t1\t10\t\t\t\t10\t0\t0\r\n\
                       1\t1\t2\t1\tItemB\t20 Xu\t6\t2\t1\t50002\t1\t10\t\t\t\t20\t0\t0\r\n\
                       1\t1\t3\t1\tItemC\t30 Xu\t6\t2\t1\t50003\t1\t10\t\t\t\t30\t0\t0\r\n\
                       1\t3\t1\t1\tItemD\t40 Xu\t6\t2\t1\t50004\t1\t10\t\t\t\t40\t0\t0\r\n\
                       1\t3\t2\t1\tItemE\t50 Xu\t6\t2\t1\t50005\t1\t10\t\t\t\t50\t0\t0\r\n";
        state.catalog = Some(IbShopCatalog::from_bytes(ib_tsv, None, None, None).expect("ib cat"));

        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("sim");
        let mut session = GameSession::new(sim);
        let slots: Vec<_> = (0..EQUIP_SLOT_COUNT as u8)
            .map(EquipmentSlot::new)
            .collect();
        session
            .configure_items(&vfs, &default_profile_rooms(), &slots)
            .expect("configure items");

        seed_ib_gold_coin(&mut session, 902, 500);

        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: None,
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };

        assert!(state.handle_open_target(OpenTarget::IbShop, "ibshop", &mut ctx));
        assert_eq!(
            ctx.session.drain_outbound_packets(),
            vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(
                jx2_protocol::C2sNotify::ib_shop_request_sorts()
            ))]
        );

        // Stepping NEXT_PAGE skips gap (1 -> 3) and clamps at 3; PREV_PAGE steps 3 -> 1 and clamps at 1.
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_NEXT_PAGE.into()), &mut ctx));
        assert_eq!(state.state.active_page(), 3);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_NEXT_PAGE.into()), &mut ctx));
        assert_eq!(state.state.active_page(), 3);

        // Click row 1 (second item on page 3) via on_input hit-test.
        let (panel_rect, _) = {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| IbShopUiState::is_frame_hash(s.hash))
                .expect("ib frame open");
            panel_clip_rect(screen, ctx.shell.viewport()).expect("panel rect")
        };
        let row1 = ib_row_rect(panel_rect, 1);
        let mut dummy_res = ShellResult::default();
        assert!(state.on_input(
            &InputEvent::MouseDown {
                button: MouseButton::Left,
                logical: ((row1.x + 10) as f32, (row1.y + 8) as f32),
            },
            &mut ctx,
            &mut dummy_res,
        ));
        assert_eq!(state.selected_pos, 1);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_CONFIRM.into()), &mut ctx));

        // Step back to page 1, test keyboard ArrowDown & button selection -> pos 2, checkout.
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_PREV_PAGE.into()), &mut ctx));
        assert_eq!(state.state.active_page(), 1);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_PREV_PAGE.into()), &mut ctx));
        assert_eq!(state.state.active_page(), 1);
        assert!(state.on_input(
            &InputEvent::KeyDown {
                code: KeyCode::ArrowDown,
                is_repeat: false,
            },
            &mut ctx,
            &mut dummy_res,
        ));
        assert_eq!(state.selected_pos, 1);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_NEXT_ITEM.into()), &mut ctx));
        assert_eq!(state.selected_pos, 2);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_CONFIRM.into()), &mut ctx));

        let sent = ctx.session.drain_outbound_packets();
        assert_eq!(
            sent,
            vec![
                ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig::new(
                    0x00,
                    u32::from_le_bytes([1, 3, 1, 0]),
                    50
                ))),
                ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig::new(
                    0x00,
                    u32::from_le_bytes([1, 1, 2, 0]),
                    30
                ))),
            ]
        );

        // SmartEsc closes IB frame; pressing open again reopens on the first press.
        assert!(ctx.shell.smart_esc().is_some());
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| IbShopUiState::is_frame_hash(s.hash)));
        assert!(state.handle_open_target(OpenTarget::IbShop, "ibshop", &mut ctx));
        assert!(
            ctx.shell
                .screens()
                .iter()
                .any(|s| IbShopUiState::is_frame_hash(s.hash)),
            "IBShop must reopen on the first press after SmartEsc"
        );
    }

    struct ZeroTextMetrics;

    impl TextMetrics for ZeroTextMetrics {
        fn advance(&self, _text: &str, _font: u16) -> i32 {
            0
        }
    }

    #[test]
    fn ib_tick_re_raises_preview_above_reordered_child_pad() {
        let client_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
        if !client_path.is_dir() {
            return;
        }
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            let archive = PakArchive::open(pak_path).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);

        let frame_doc = parse_layout(
            b"[MainHead]\n._WndType=WndWindow\nLeft=5\nTop=55\nWidth=600\nHeight=400\n",
            LEGACY_IB_FRAME_HASH,
        );
        let nav_doc = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=177\nTop=78\nWidth=400\nHeight=300\n",
            LEGACY_IB_NAV_HASH,
        );
        let preview_doc = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=100\nTop=100\nWidth=200\nHeight=200\n",
            LEGACY_IB_PREVIEW_HASH,
        );
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![frame_doc, nav_doc, preview_doc]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("sim");
        let mut session = GameSession::new(sim);

        let mut state = IbShopUiState::default();
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: None,
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };
        state.open_ib_frame(&mut ctx);
        assert!(ctx.shell.open(LEGACY_IB_PREVIEW_HASH));
        // Arrange pre-tick order as [..., child_pad, frame, preview].
        assert!(ctx.shell.open(LEGACY_IB_FRAME_HASH));
        assert!(ctx.shell.open(LEGACY_IB_PREVIEW_HASH));

        let pos = |shell: &DawnUiShell, hash: u32| {
            shell
                .screens()
                .iter()
                .position(|s| s.hash == hash)
                .expect("screen must be open")
        };
        let pre_child = pos(ctx.shell, LEGACY_IB_NAV_HASH);
        let pre_frame = pos(ctx.shell, LEGACY_IB_FRAME_HASH);
        let pre_preview = pos(ctx.shell, LEGACY_IB_PREVIEW_HASH);
        assert!(pre_child < pre_frame && pre_frame < pre_preview);

        state.tick(&mut ctx, &ZeroTextMetrics);

        let post_frame = pos(ctx.shell, LEGACY_IB_FRAME_HASH);
        let post_child = pos(ctx.shell, LEGACY_IB_NAV_HASH);
        let post_preview = pos(ctx.shell, LEGACY_IB_PREVIEW_HASH);
        assert!(
            post_frame < post_child && post_child < post_preview,
            "expected frame < child < preview, got frame={post_frame}, child={post_child}, preview={post_preview}"
        );
    }
}
