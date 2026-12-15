//! Life-skill crafting, gather (`C2S 0x51`), BaGua suit, sword collector, and Siling mount UI state (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::input::InputEvent;
use jx2_app::{GameSession, GameSessionParityExt};
use jx2_item::CraftCatalog;
use jx2_protocol::{
    C2sBaGuaSuit, C2sCatchLifeSkill, C2sComposeSilingMountBegin, C2sComposeSilingMountCancel,
    C2sItemCompose, C2sSwordCollectorClean, C2sSwordCollectorUpgrade,
};
use jx2_ui::render::{append_solid_box, PakSpriteSource};
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawList, LayoutDoc, OpenScreen, PointI, RectI, ShellResult,
    UiAction, WidgetFlags, WndClass,
};
use jx2_vfs::{PakArchive, VirtualFileSystem};

use crate::host::enhance::{
    collect_bagua_compose_item_ids, collect_enhance_and_bag_items, prepare_legacy_parity_doc,
    push_overlay_text,
};
use crate::host::trade::set_text_prop;
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::{set_widget_button, strip_missing_sprites};
use crate::role_select::{panel_clip_rect, prepend_panel_background};
use crate::script_bridge::OpenTarget;

pub const LEGACY_COMPOSE_ITEM_HASH: u32 = 0x082c_4d08; // \ui\第三版\物品合成.ini
pub const LEGACY_COMPOSE_PROGRESS_HASH: u32 = 0x0d8e_fa20; // \ui\第三版\主界面-合成进度条.ini
pub const LEGACY_NEW_GATHER_HASH: u32 = 0xd034_c259; // \ui\第三版\快捷采集.ini
pub const LEGACY_LIFE_SKILL_ICON_HASH: u32 = 0x2af9_7e06; // \ui\第三版\生活技能.ini
pub const LEGACY_SWORD_COLLECTOR_HASH: u32 = 0xc992_b1b5; // \ui\第三版\UpgradeSwordCollectorEquipment.ini
pub const LEGACY_COMPOSE_MOUNT_HASH: u32 = 0x7f02_2fda; // \ui\第三版\ComposeMount.ini

pub(crate) const COMPOSE_ITEM_PANEL_HASH: u32 = 0x4A58_3610;
pub(crate) const NEW_GATHER_PANEL_HASH: u32 = 0x4A58_3611;
pub(crate) const COMPOSE_PROGRESS_PANEL_HASH: u32 = 0x4A58_3612;
pub(crate) const SWORD_COLLECTOR_PANEL_HASH: u32 = 0x4A58_3613;
pub(crate) const COMPOSE_MOUNT_PANEL_HASH: u32 = 0x4A58_3614;
pub(crate) const BAGUA_COMPOSE_PANEL_HASH: u32 = 0x4A58_3615;

const SCRIPT_CRAFT_CONFIRM: &str = "__jx2_craft_confirm()";
const SCRIPT_CRAFT_CANCEL: &str = "__jx2_craft_cancel()";
const SCRIPT_CRAFT_INC: &str = "__jx2_craft_inc()";
const SCRIPT_CRAFT_DEC: &str = "__jx2_craft_dec()";
const SCRIPT_CRAFT_NEXT: &str = "__jx2_craft_next()";
const SCRIPT_CRAFT_GATHER_START: &str = "__jx2_craft_gather_start()";
const SCRIPT_CRAFT_GATHER_STOP: &str = "__jx2_craft_gather_stop()";

const COMPOSE_ITEM_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=190\nTop=56\nWidth=420\nHeight=340\n\
[txtTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=280\nHeight=22\nFont=14\nColor=255,232,160\n$Text=CRAFTING / COMPOSE\n\
[Exit]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=348\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[BtnReduce]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=256\nWidth=36\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=-\n\
[BtnIncrease]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=120\nTop=256\nWidth=36\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=+\n\
[Confirm]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=296\nWidth=110\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Craft\n\
[CancelCompose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=294\nTop=296\nWidth=110\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Cancel\n";

const NEW_GATHER_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=190\nTop=56\nWidth=420\nHeight=320\n\
[txtTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=280\nHeight=22\nFont=14\nColor=255,232,160\n$Text=LIFE SKILL GATHER\n\
[Exit]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=348\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[BtnStartGather]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=276\nWidth=120\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Start Gather\n\
[BtnStopGather]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=284\nTop=276\nWidth=120\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Stop Gather\n";

const COMPOSE_PROGRESS_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=260\nTop=380\nWidth=280\nHeight=54\n\
[txtLabel]\n._WndType=WndText\n._Parent=Main\nLeft=12\nTop=8\nWidth=256\nHeight=20\nFont=12\nColor=255,255,255\n$Text=CRAFTING...\n";

const BAGUA_COMPOSE_INI: &[u8] = b"\
[main]\n._WndType=WndWindow\nLeft=190\nTop=56\nWidth=420\nHeight=320\n\
[txtCaption]\n._WndType=WndText\n._Parent=main\nLeft=16\nTop=10\nWidth=280\nHeight=22\nFont=14\nColor=255,232,160\n$Text=BAGUA COMPOSE\n\
[BtnExit]\n._WndType=WndLabeledBtn\n._Parent=main\nLeft=348\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[BtnStartCompose]\n._WndType=WndLabeledBtn\n._Parent=main\nLeft=16\nTop=276\nWidth=120\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Compose\n\
[BtnCancelCompose]\n._WndType=WndLabeledBtn\n._Parent=main\nLeft=284\nTop=276\nWidth=120\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Cancel\n";

const SWORD_COLLECTOR_INI: &[u8] = b"\
[main]\n._WndType=WndWindow\nLeft=190\nTop=56\nWidth=420\nHeight=320\n\
[txtCaption]\n._WndType=WndText\n._Parent=main\nLeft=16\nTop=10\nWidth=280\nHeight=22\nFont=14\nColor=255,232,160\n$Text=SWORD COLLECTOR\n\
[BtnExit]\n._WndType=WndLabeledBtn\n._Parent=main\nLeft=348\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[BtnStart]\n._WndType=WndLabeledBtn\n._Parent=main\nLeft=16\nTop=276\nWidth=120\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Upgrade\n";

const COMPOSE_MOUNT_INI: &[u8] = b"\
[main]\n._WndType=WndWindow\nLeft=190\nTop=56\nWidth=420\nHeight=320\n\
[txtCaption]\n._WndType=WndText\n._Parent=main\nLeft=16\nTop=10\nWidth=280\nHeight=22\nFont=14\nColor=255,232,160\n$Text=SILING MOUNT COMPOSE\n\
[BtnExit]\n._WndType=WndLabeledBtn\n._Parent=main\nLeft=348\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[BtnStart]\n._WndType=WndLabeledBtn\n._Parent=main\nLeft=16\nTop=276\nWidth=120\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Compose\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveCraftScreen {
    ComposeItem,
    NewGather,
    BaguaCompose,
    SwordCollector,
    ComposeMount,
}

#[derive(Debug)]
pub(crate) struct CraftingUiState {
    catalog: Option<CraftCatalog>,
    active_screen: Option<ActiveCraftScreen>,
    selected_recipe_id: u32,
    selected_gather_skill_id: u32,
    selected_item_id: Option<u32>,
    craft_count: u16,
    progress_ticks: u32,
    progress_total_ticks: u32,
    gathering_active: bool,
    status_banner: Option<String>,
}

impl Default for CraftingUiState {
    fn default() -> Self {
        Self {
            catalog: None,
            active_screen: None,
            selected_recipe_id: 1,
            selected_gather_skill_id: 1,
            selected_item_id: None,
            craft_count: 1,
            progress_ticks: 0,
            progress_total_ticks: 0,
            gathering_active: false,
            status_banner: None,
        }
    }
}

impl CraftingUiState {
    fn ensure_loaded(&mut self, vfs: Option<&Arc<VirtualFileSystem>>) {
        let Some(vfs) = vfs else {
            return;
        };
        if self.catalog.is_none() {
            match CraftCatalog::from_vfs(vfs) {
                Ok(cat) => {
                    if let Some(first) = cat.recipes.first() {
                        self.selected_recipe_id = first.id;
                    }
                    if let Some(&first_gather) = cat.gather_skills.keys().min() {
                        self.selected_gather_skill_id = first_gather;
                    }
                    self.catalog = Some(cat);
                }
                Err(err) => {
                    self.status_banner = Some(format!("Craft config error: {err}"));
                }
            }
        }
    }

    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(
            hash,
            LEGACY_COMPOSE_ITEM_HASH
                | LEGACY_COMPOSE_PROGRESS_HASH
                | LEGACY_NEW_GATHER_HASH
                | LEGACY_LIFE_SKILL_ICON_HASH
                | LEGACY_SWORD_COLLECTOR_HASH
                | LEGACY_COMPOSE_MOUNT_HASH
                | COMPOSE_ITEM_PANEL_HASH
                | NEW_GATHER_PANEL_HASH
                | COMPOSE_PROGRESS_PANEL_HASH
                | SWORD_COLLECTOR_PANEL_HASH
                | COMPOSE_MOUNT_PANEL_HASH
                | BAGUA_COMPOSE_PANEL_HASH
        )
    }

    fn reconcile_open_state(&mut self, shell: &DawnUiShell) {
        if let Some(active) = self.active_screen {
            let (legacy_hash, fallback_hash) = Self::preferred_hashes_for(active);
            let still_open = shell
                .screens()
                .iter()
                .any(|s| s.hash == legacy_hash || s.hash == fallback_hash);
            if !still_open {
                self.active_screen = None;
            }
        }
    }

    fn close_all_craft_screens(&mut self, shell: &mut DawnUiShell) {
        let ids: Vec<_> = shell
            .screens()
            .iter()
            .filter(|s| Self::is_own_screen_hash(s.hash))
            .map(|s| s.id)
            .collect();
        for id in ids {
            let _ = shell.close(id);
        }
        self.active_screen = None;
        self.progress_total_ticks = 0;
        self.progress_ticks = 0;
    }

    fn preferred_hashes_for(screen: ActiveCraftScreen) -> (u32, u32) {
        match screen {
            ActiveCraftScreen::ComposeItem => (LEGACY_COMPOSE_ITEM_HASH, COMPOSE_ITEM_PANEL_HASH),
            ActiveCraftScreen::NewGather => (LEGACY_NEW_GATHER_HASH, NEW_GATHER_PANEL_HASH),
            ActiveCraftScreen::BaguaCompose => (BAGUA_COMPOSE_PANEL_HASH, BAGUA_COMPOSE_PANEL_HASH),
            ActiveCraftScreen::SwordCollector => {
                (LEGACY_SWORD_COLLECTOR_HASH, SWORD_COLLECTOR_PANEL_HASH)
            }
            ActiveCraftScreen::ComposeMount => {
                (LEGACY_COMPOSE_MOUNT_HASH, COMPOSE_MOUNT_PANEL_HASH)
            }
        }
    }

    fn submit_confirm(&mut self, ctx: &mut ParityModuleCtx<'_>) -> bool {
        match self.active_screen.unwrap_or(ActiveCraftScreen::ComposeItem) {
            ActiveCraftScreen::ComposeItem => {
                let recipe_id = self.selected_recipe_id;
                let lo = u16::try_from(recipe_id).unwrap_or(u16::MAX);
                ctx.session.send_item_compose(C2sItemCompose {
                    param_lo: lo,
                    param_hi: self.craft_count,
                });
                let total_ticks = self
                    .catalog
                    .as_ref()
                    .and_then(|c| c.recipe(recipe_id))
                    .map_or(54, |r| r.make_time_ticks.max(1));
                self.progress_ticks = 0;
                self.progress_total_ticks = total_ticks;
                let _ = crate::host::open_preferred_world_screen(
                    ctx.shell,
                    ctx.pak_source,
                    ctx.audio,
                    LEGACY_COMPOSE_PROGRESS_HASH,
                    COMPOSE_PROGRESS_PANEL_HASH,
                    false,
                );
                self.status_banner = Some(format!(
                    "Crafting recipe #{recipe_id} x{}",
                    self.craft_count
                ));
                true
            }
            ActiveCraftScreen::NewGather => {
                let skill_id = self.selected_gather_skill_id;
                ctx.session
                    .send_catch_life_skill(C2sCatchLifeSkill::catch(skill_id));
                self.gathering_active = true;
                self.status_banner = Some(format!("Started gather skill #{skill_id} (C2S 0x51)"));
                true
            }
            ActiveCraftScreen::BaguaCompose => {
                let item_ids = collect_bagua_compose_item_ids(ctx.session, self.selected_item_id);
                ctx.session.send_ba_gua_suit(C2sBaGuaSuit::Sub2 {
                    reserved_02: 0,
                    params: [0; 4],
                    reserved_16: 0,
                    item_ids,
                });
                self.status_banner = Some("Sent C2S 0x58 BaguaCompose".to_owned());
                true
            }
            ActiveCraftScreen::SwordCollector => {
                ctx.session
                    .send_sword_collector_upgrade(C2sSwordCollectorUpgrade);
                self.status_banner = Some("Sent C2S 0x59 SwordCollectorUpgrade".to_owned());
                true
            }
            ActiveCraftScreen::ComposeMount => {
                ctx.session
                    .send_compose_siling_mount_begin(C2sComposeSilingMountBegin);
                self.status_banner = Some("Sent C2S 0x61 ComposeSilingMountBegin".to_owned());
                true
            }
        }
    }

    fn submit_cancel(&mut self, ctx: &mut ParityModuleCtx<'_>) -> bool {
        match self.active_screen {
            Some(ActiveCraftScreen::SwordCollector) => {
                ctx.session
                    .send_sword_collector_clean(C2sSwordCollectorClean);
            }
            Some(ActiveCraftScreen::ComposeMount) => {
                ctx.session
                    .send_compose_siling_mount_cancel(C2sComposeSilingMountCancel);
            }
            _ => {}
        }
        self.gathering_active = false;
        self.close_all_craft_screens(ctx.shell);
        true
    }
}

fn bind_craft_buttons(screen: &mut OpenScreen, pak_source: Option<&Rc<RefCell<PakSpriteSource>>>) {
    if let Some(w) = screen.tree.widget_mut(screen.root) {
        if w.class == WndClass::WndWindow
            && w.props.get_bytes("Image").is_some_and(|b| !b.is_empty())
        {
            w.class = WndClass::WndImage;
        }
        w.flags.remove(WidgetFlags::DUMMY);
    }
    for name in ["Confirm", "BtnBuildAll", "BtnStartCompose", "BtnStart"] {
        if screen.tree.find(name).is_some() {
            set_widget_button(screen, name, Some(SCRIPT_CRAFT_CONFIRM));
        }
    }
    for name in [
        "Exit",
        "CancelCompose",
        "BtnExit",
        "BtnCancelCompose",
        "btnClose",
        "BtnClose",
    ] {
        if screen.tree.find(name).is_some() {
            set_widget_button(screen, name, Some(SCRIPT_CRAFT_CANCEL));
        }
    }
    if screen.tree.find("BtnStartGather").is_some() {
        set_widget_button(screen, "BtnStartGather", Some(SCRIPT_CRAFT_GATHER_START));
    }
    if screen.tree.find("BtnStopGather").is_some() {
        set_widget_button(screen, "BtnStopGather", Some(SCRIPT_CRAFT_GATHER_STOP));
    }
    if screen.tree.find("BtnIncrease").is_some() {
        set_widget_button(screen, "BtnIncrease", Some(SCRIPT_CRAFT_INC));
    }
    if screen.tree.find("BtnReduce").is_some() {
        set_widget_button(screen, "BtnReduce", Some(SCRIPT_CRAFT_DEC));
    }
    if screen.tree.find("BtnScrollDown").is_some() {
        set_widget_button(screen, "BtnScrollDown", Some(SCRIPT_CRAFT_NEXT));
    }
    strip_missing_sprites(screen, |hash| {
        crate::host::sprite_exists_in_pak(pak_source, hash)
    });
}

impl ParityScreenModule for CraftingUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(COMPOSE_ITEM_INI, COMPOSE_ITEM_PANEL_HASH));
        docs.push(parse_layout(NEW_GATHER_INI, NEW_GATHER_PANEL_HASH));
        docs.push(parse_layout(
            COMPOSE_PROGRESS_INI,
            COMPOSE_PROGRESS_PANEL_HASH,
        ));
        docs.push(parse_layout(BAGUA_COMPOSE_INI, BAGUA_COMPOSE_PANEL_HASH));
        docs.push(parse_layout(
            SWORD_COLLECTOR_INI,
            SWORD_COLLECTOR_PANEL_HASH,
        ));
        docs.push(parse_layout(COMPOSE_MOUNT_INI, COMPOSE_MOUNT_PANEL_HASH));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        for hash in [
            LEGACY_COMPOSE_ITEM_HASH,
            LEGACY_COMPOSE_PROGRESS_HASH,
            LEGACY_NEW_GATHER_HASH,
            LEGACY_LIFE_SKILL_ICON_HASH,
            LEGACY_SWORD_COLLECTOR_HASH,
            LEGACY_COMPOSE_MOUNT_HASH,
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
            bind_craft_buttons(screen, pak_source);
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
        if target != OpenTarget::Crafting {
            return false;
        }
        self.reconcile_open_state(ctx.shell);
        self.ensure_loaded(ctx.vfs);
        let screen_kind = match raw_target.trim().to_ascii_lowercase().as_str() {
            "bagua" => ActiveCraftScreen::BaguaCompose,
            "swordcollector" => ActiveCraftScreen::SwordCollector,
            "siling" => ActiveCraftScreen::ComposeMount,
            "gather" | "newgather" => ActiveCraftScreen::NewGather,
            _ => ActiveCraftScreen::ComposeItem,
        };
        if self.active_screen == Some(screen_kind) {
            self.close_all_craft_screens(ctx.shell);
            return true;
        }
        self.close_all_craft_screens(ctx.shell);
        self.active_screen = Some(screen_kind);
        self.selected_item_id = collect_enhance_and_bag_items(ctx.session)
            .into_iter()
            .next()
            .map(|(id, _)| id);
        let (legacy_hash, fallback_hash) = Self::preferred_hashes_for(screen_kind);
        if let Some(open_hash) = crate::host::open_preferred_world_screen(
            ctx.shell,
            ctx.pak_source,
            ctx.audio,
            legacy_hash,
            fallback_hash,
            false,
        ) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == open_hash)
            {
                bind_craft_buttons(screen, ctx.pak_source);
            }
        }
        true
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        self.reconcile_open_state(ctx.shell);
        let UiAction::RunScript(script) = action else {
            return false;
        };
        match script.as_str() {
            SCRIPT_CRAFT_CONFIRM => self.submit_confirm(ctx),
            SCRIPT_CRAFT_CANCEL => self.submit_cancel(ctx),
            SCRIPT_CRAFT_GATHER_START => {
                let skill_id = self.selected_gather_skill_id;
                ctx.session
                    .send_catch_life_skill(C2sCatchLifeSkill::catch(skill_id));
                self.gathering_active = true;
                self.status_banner = Some(format!("Started gather skill #{skill_id} (C2S 0x51)"));
                true
            }
            SCRIPT_CRAFT_GATHER_STOP => {
                self.gathering_active = false;
                self.status_banner = Some("Stopped gather".to_owned());
                true
            }
            SCRIPT_CRAFT_INC => {
                self.craft_count = self.craft_count.saturating_add(1).min(999);
                true
            }
            SCRIPT_CRAFT_DEC => {
                self.craft_count = self.craft_count.saturating_sub(1).max(1);
                true
            }
            SCRIPT_CRAFT_NEXT => {
                if let Some(cat) = &self.catalog {
                    if let Some(idx) = cat
                        .recipes
                        .iter()
                        .position(|r| r.id == self.selected_recipe_id)
                    {
                        let next_idx = (idx + 1) % cat.recipes.len().max(1);
                        if let Some(next) = cat.recipes.get(next_idx) {
                            self.selected_recipe_id = next.id;
                        }
                    }
                }
                true
            }
            _ => false,
        }
    }

    fn on_input(
        &mut self,
        _event: &InputEvent,
        ctx: &mut ParityModuleCtx<'_>,
        _result: &mut ShellResult,
    ) -> bool {
        self.reconcile_open_state(ctx.shell);
        false
    }

    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        self.reconcile_open_state(ctx.shell);
        if self.progress_total_ticks > 0 {
            self.progress_ticks = self.progress_ticks.saturating_add(1);
            if self.progress_ticks >= self.progress_total_ticks {
                self.progress_total_ticks = 0;
                self.progress_ticks = 0;
                let progress_ids: Vec<_> = ctx
                    .shell
                    .screens()
                    .iter()
                    .filter(|s| {
                        matches!(
                            s.hash,
                            LEGACY_COMPOSE_PROGRESS_HASH | COMPOSE_PROGRESS_PANEL_HASH
                        )
                    })
                    .map(|s| s.id)
                    .collect();
                for id in progress_ids {
                    let _ = ctx.shell.close(id);
                }
            } else if let Some(screen) = ctx.shell.screens_mut().iter_mut().find(|s| {
                matches!(
                    s.hash,
                    LEGACY_COMPOSE_PROGRESS_HASH | COMPOSE_PROGRESS_PANEL_HASH
                )
            }) {
                let pct = (self.progress_ticks * 100) / self.progress_total_ticks.max(1);
                set_text_prop(screen, "txtLabel", &format!("CRAFTING... {pct}%"));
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
        if matches!(
            screen.hash,
            LEGACY_COMPOSE_PROGRESS_HASH | COMPOSE_PROGRESS_PANEL_HASH
        ) {
            return;
        }
        let Some((panel_rect, clip)) = panel_clip_rect(screen, viewport) else {
            return;
        };

        let info_rect = RectI::new(
            panel_rect.x + 16,
            panel_rect.y + 44,
            (panel_rect.width - 32).max(120),
            170,
        );
        append_solid_box(
            part,
            screen.root,
            info_rect,
            [28, 34, 48, 220],
            [92, 108, 134, 255],
            clip,
        );

        let header_line = match self.active_screen {
            Some(ActiveCraftScreen::NewGather) => {
                let skill_name = self
                    .catalog
                    .as_ref()
                    .and_then(|c| c.gather_skills.get(&self.selected_gather_skill_id))
                    .map(|g| g.name.as_str())
                    .unwrap_or("Gather");
                format!(
                    "Gather #{}: {} (active={})",
                    self.selected_gather_skill_id, skill_name, self.gathering_active
                )
            }
            _ => {
                let recipe_name = self
                    .catalog
                    .as_ref()
                    .and_then(|c| c.recipe(self.selected_recipe_id))
                    .map(|r| r.name.as_str())
                    .unwrap_or("Recipe");
                format!(
                    "Recipe #{}: {} x{} | Learned skills: {}",
                    self.selected_recipe_id,
                    recipe_name,
                    self.craft_count,
                    session.life_skills().len()
                )
            }
        };
        push_overlay_text(
            part,
            screen,
            clip,
            RectI::new(info_rect.x + 8, info_rect.y + 8, info_rect.width - 16, 18),
            &header_line,
            [235, 240, 250],
        );

        if let Some(msg) = &self.status_banner {
            push_overlay_text(
                part,
                screen,
                clip,
                RectI::new(info_rect.x + 8, info_rect.y + 34, info_rect.width - 16, 18),
                msg,
                [150, 240, 180],
            );
        }
    }

    fn reset(&mut self) {
        self.active_screen = None;
        self.selected_item_id = None;
        self.progress_ticks = 0;
        self.progress_total_ticks = 0;
        self.gathering_active = false;
        self.status_banner = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::enhance::LEGACY_BAGUA_COMPOSE_ENH_HASH;
    use jx2_item::{
        default_profile_rooms, EquipmentSlot, EQUIP_SLOT_COUNT, ROOM_BAG, ROOM_ENHANCE,
    };
    use jx2_protocol::{
        ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cItemSync, ServerPacket,
    };
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::LayoutLoader;
    use jx2_vfs::FindFileMode;
    use jx2_world::WorldSimulation;
    use std::path::PathBuf;

    #[test]
    fn crafting_gather_bagua_sword_and_siling_emit_expected_packets() {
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

        let mut state = CraftingUiState::default();
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("sim");
        let mut session = GameSession::new(sim);
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: Some(&vfs),
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };

        assert!(state.handle_open_target(OpenTarget::Crafting, "crafting", &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_CRAFT_INC.into()), &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_CRAFT_CONFIRM.into()), &mut ctx));

        assert!(state.handle_open_target(OpenTarget::Crafting, "gather", &mut ctx));
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_CRAFT_GATHER_START.into()),
            &mut ctx
        ));

        assert!(state.handle_open_target(OpenTarget::Crafting, "bagua", &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_CRAFT_CONFIRM.into()), &mut ctx));

        assert!(state.handle_open_target(OpenTarget::Crafting, "swordcollector", &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_CRAFT_CONFIRM.into()), &mut ctx));

        assert!(state.handle_open_target(OpenTarget::Crafting, "siling", &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_CRAFT_CONFIRM.into()), &mut ctx));

        let sent = ctx.session.drain_outbound_packets();
        assert_eq!(sent.len(), 5);
        assert_eq!(
            sent[0],
            ClientPacket::ItemCompose(C2sItemCompose {
                param_lo: 1,
                param_hi: 2
            })
        );
        assert_eq!(
            sent[1],
            ClientPacket::CatchLifeSkill(C2sCatchLifeSkill::catch(1))
        );
        assert!(matches!(sent[2], ClientPacket::BaGuaSuit(_)));
        assert_eq!(
            sent[3],
            ClientPacket::SwordCollectorUpgrade(C2sSwordCollectorUpgrade)
        );
        assert_eq!(
            sent[4],
            ClientPacket::ComposeSilingMountBegin(C2sComposeSilingMountBegin)
        );
    }

    #[test]
    fn crafting_reconciles_smart_esc_owns_distinct_hashes_and_populates_bagua_ids() {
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

        assert!(!CraftingUiState::is_own_screen_hash(
            LEGACY_BAGUA_COMPOSE_ENH_HASH
        ));

        let mut state = CraftingUiState::default();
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
        let mut d = ProtocolDispatcher::new();
        for (id, room, x) in [(501u32, ROOM_ENHANCE, 0u8), (502u32, ROOM_BAG, 0u8)] {
            let pkt = ServerPacket::ItemSync(Box::new(S2cItemSync::new(
                id,
                0,
                0,
                1,
                1,
                0,
                ItemGridCoord::new(room, x, 0),
            )));
            let bytes = d.encode_s2c(&pkt).unwrap().to_vec();
            assert!(session.feed_network_frame(&bytes));
        }
        let _ = session.drain_outbound_packets();

        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: Some(&vfs),
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };

        assert!(state.handle_open_target(OpenTarget::Crafting, "bagua", &mut ctx));
        assert!(ctx.shell.smart_esc().is_some());
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| CraftingUiState::is_own_screen_hash(s.hash)));
        assert!(state.handle_open_target(OpenTarget::Crafting, "bagua", &mut ctx));
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == BAGUA_COMPOSE_PANEL_HASH));

        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_CRAFT_CONFIRM.into()), &mut ctx));
        let sent = ctx.session.drain_outbound_packets();
        assert_eq!(sent.len(), 1);
        match &sent[0] {
            ClientPacket::BaGuaSuit(pkt) => match pkt.as_ref() {
                C2sBaGuaSuit::Sub2 { item_ids, .. } => {
                    assert_eq!(item_ids[0], 501);
                    assert_eq!(item_ids[1], 502);
                }
                other => panic!("expected BaGuaSuit::Sub2, got {other:?}"),
            },
            other => panic!("expected BaGuaSuit, got {other:?}"),
        }
    }
}
