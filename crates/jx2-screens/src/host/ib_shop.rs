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
}

impl Default for IbShopUiState {
    fn default() -> Self {
        Self {
            catalog: None,
            state: IbShopState::default(),
            selected_pos: 0,
            quantity: 1,
            status_banner: None,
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

    fn is_frame_hash(hash: u32) -> bool {
        matches!(
            hash,
            LEGACY_IB_FRAME_HASH | LEGACY_IB_OTHER_TYPE_HASH | IB_FRAME_PANEL_HASH
        )
    }

    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(
            hash,
            LEGACY_IB_MAIN_BUTTON_HASH
                | LEGACY_IB_NAV_HASH
                | LEGACY_IB_FRAME_HASH
                | LEGACY_IB_OTHER_TYPE_HASH
                | LEGACY_IB_PREVIEW_HASH
                | IB_FRAME_PANEL_HASH
                | IB_MAIN_BUTTON_PANEL_HASH
        )
    }

    fn reconcile_open_state(&mut self, shell: &DawnUiShell) {
        if self.state.is_open() && !shell.screens().iter().any(|s| Self::is_frame_hash(s.hash)) {
            self.state.close_local();
        }
    }

    fn close_ib_frame(&mut self, shell: &mut DawnUiShell) {
        let ids: Vec<_> = shell
            .screens()
            .iter()
            .filter(|s| Self::is_frame_hash(s.hash) || s.hash == LEGACY_IB_NAV_HASH)
            .map(|s| s.id)
            .collect();
        for id in ids {
            let _ = shell.close(id);
        }
        self.state.close_local();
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
            LEGACY_IB_OTHER_TYPE_HASH,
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
    if screen.tree.find("BtnNavigation").is_some() {
        set_widget_button(screen, "BtnNavigation", Some(SCRIPT_IB_NEXT_SORT));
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
            LEGACY_IB_PREVIEW_HASH,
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
                self.state.set_sort(next);
                if let Some(cat) = &self.catalog {
                    if let Some(&first_page) = cat.pages_for_sort(next).first() {
                        self.state.set_page(first_page);
                    }
                }
                self.selected_pos = 0;
                true
            }
            SCRIPT_IB_NEXT_ITEM => {
                self.ensure_loaded(ctx.vfs);
                self.step_selection(ctx.session, 1);
                true
            }
            _ => false,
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
}
