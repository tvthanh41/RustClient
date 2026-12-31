//! Life-skill crafting, gather (`C2S 0x51`), BaGua suit, sword collector, and Siling mount UI state (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::input::InputEvent;
use jx2_app::{GameSession, GameSessionParityExt};
use jx2_item::{BaGuaComposeArgs, CraftCatalog, ItemKey};
use jx2_protocol::{
    C2sBaGuaSuit, C2sCatchLifeSkill, C2sComposeSilingMountBegin, C2sComposeSilingMountCancel,
    C2sItemCompose, C2sNotifyEnvelope, C2sSwordCollectorClean, C2sSwordCollectorUpgrade,
    S2cOpenUiSync,
};
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    list_spec, parse_layout, DawnUiShell, LayoutDoc, ListModel, OpenScreen, RawValue, ShellResult,
    UiAction, WidgetFlags, WndClass,
};
use jx2_vfs::{PakArchive, VirtualFileSystem};

use super::ui_helpers::{
    hide_section, reparent_section, set_text_prop, set_widget_enabled, set_widget_visible,
};
use crate::host::enhance::{
    collect_bagua_compose_item_ids, collect_enhance_and_bag_items, LEGACY_BAGUA_COMPOSE_ENH_HASH,
};
use crate::host::skill_screen::LiveSkillRecipeOpen;
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::{reparent_unlinked_to_root, set_widget_button, strip_missing_sprites};
use crate::script_bridge::OpenTarget;

pub const LEGACY_COMPOSE_ITEM_HASH: u32 = 0x082c_4d08; // \ui\第三版\物品合成.ini
pub const LEGACY_NEW_GATHER_HASH: u32 = 0xd034_c259; // \ui\第三版\快捷采集.ini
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
const SCRIPT_CRAFT_SCROLL_UP: &str = "__jx2_craft_scroll_up()";
const SCRIPT_CRAFT_SCROLL_DOWN: &str = "__jx2_craft_scroll_down()";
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
    selected_compose_skill_id: u32,
    last_synced_compose_selected: Option<usize>,
    last_synced_compose_scroll: i32,
    selected_gather_skill_id: u32,
    selected_gather_recipe_index: usize,
    last_synced_gather_selected: Option<usize>,
    last_synced_gather_scroll: i32,
    selected_item_id: Option<u32>,
    craft_count: u16,
    bagua_compose_args: [u32; 4],
    progress_ticks: u32,
    progress_total_ticks: u32,
    compose_hud_active: bool,
    gathering_active: bool,
    status_banner: Option<String>,
}

impl Default for CraftingUiState {
    fn default() -> Self {
        Self {
            catalog: None,
            active_screen: None,
            selected_recipe_id: 1,
            selected_compose_skill_id: 1,
            last_synced_compose_selected: None,
            last_synced_compose_scroll: 0,
            selected_gather_skill_id: 1,
            selected_gather_recipe_index: 0,
            last_synced_gather_selected: None,
            last_synced_gather_scroll: 0,
            selected_item_id: None,
            craft_count: 1,
            bagua_compose_args: [0; 4],
            progress_ticks: 0,
            progress_total_ticks: 0,
            compose_hud_active: false,
            gathering_active: false,
            status_banner: None,
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct CraftDisplaySnapshot {
    compose_skill_name: String,
    compose_type_name: Option<String>,
    recipe_name: String,
    recipe_exp: u32,
    recipe_stamina: u32,
    skill_recipe_names: Vec<String>,
    compose_price: Option<u32>,
    compose_rate_first: Option<u32>,
    gather_skill_name: String,
    gather_desc: String,
    gather_tool_names: Vec<String>,
    matched_bag_tool: Option<String>,
    gather_map_summary: Option<String>,
    siling_has_base: bool,
    siling_chance: Option<u32>,
    siling_chance_desc: Option<String>,
    siling_silver_cost: u32,
    siling_required_materials: usize,
}

impl CraftingUiState {
    fn selected_recipe(&self) -> Option<&jx2_item::CraftRecipeDef> {
        let cat = self.catalog.as_ref()?;
        // Fall back to linear scan when unit tests construct CraftCatalog::default() without recipes_by_id.
        cat.recipe(self.selected_recipe_id)
            .or_else(|| cat.recipes.iter().find(|r| r.id == self.selected_recipe_id))
    }

    fn build_display_snapshot(&self, session: &GameSession) -> CraftDisplaySnapshot {
        let mut snap = CraftDisplaySnapshot::default();
        let Some(cat) = self.catalog.as_ref() else {
            return snap;
        };
        let bag_items = collect_enhance_and_bag_items(session);
        let selected_key = self
            .selected_item_id
            .and_then(|id| bag_items.iter().find(|(i, _)| *i == id).map(|(_, k)| *k))
            .or_else(|| bag_items.first().map(|(_, k)| *k));
        if let Some(r) = self.selected_recipe() {
            snap.recipe_name = r.name.clone();
            snap.recipe_exp = r.exp_gain;
            snap.recipe_stamina = r.stamina_cost;
            if let Some(skill) = cat.compose_skill(r.belong_skill_id) {
                snap.compose_skill_name = skill.name.clone();
                snap.compose_type_name = cat.compose_type(skill.belong).map(str::to_owned);
            }
            snap.skill_recipe_names = cat
                .recipes_for_skill(r.belong_skill_id)
                .into_iter()
                .map(|d| d.name.clone())
                .collect();
            let tier = usize::from(r.level);
            snap.compose_price = cat.compose_price_for_index(tier);
            snap.compose_rate_first = cat
                .compose_rate_row(tier)
                .and_then(|row| row.first().copied());
        } else {
            snap.compose_price = cat.compose_price_for_index(0);
            snap.compose_rate_first = cat.compose_rate_row(0).and_then(|row| row.first().copied());
        }
        if let Some(g) = cat.gather_skill(self.selected_gather_skill_id) {
            snap.gather_skill_name = g.name.clone();
            snap.gather_desc = g.desc.clone();
        }
        snap.gather_tool_names = cat
            .gather_tools_for_skill(self.selected_gather_skill_id)
            .into_iter()
            .map(|t| t.name.clone())
            .collect();
        snap.matched_bag_tool = bag_items.iter().find_map(|(_, key)| {
            cat.gather_tool_for_item(*key)
                .filter(|t| t.gather_id == self.selected_gather_skill_id)
                .map(|t| t.name.clone())
        });
        snap.gather_map_summary = cat
            .gather_map_for_map_id(session.sim.world.subworld.subworld_id)
            .map(|m| format!("Map #{} ({} tiers)", m.map_id, m.level_costs.len()));
        if let Some(key) = selected_key {
            snap.siling_has_base = cat.siling_base_item(key).is_some();
            snap.siling_chance = cat.siling_chance(key);
            snap.siling_chance_desc = snap
                .siling_chance
                .and_then(|c| cat.siling_chance_desc(c))
                .map(str::to_owned);
        }
        let mats = cat.siling_materials();
        snap.siling_silver_cost = mats
            .iter()
            .filter(|m| m.is_silver_cost())
            .map(|m| m.cost)
            .sum();
        snap.siling_required_materials = mats
            .iter()
            .filter(|m| m.need && !m.is_silver_cost())
            .count();
        snap
    }
}

impl CraftingUiState {
    pub(crate) fn compose_progress(&self) -> Option<(i32, i32, &str)> {
        if self.progress_total_ticks == 0 {
            return None;
        }
        let cur = i32::try_from(self.progress_ticks).unwrap_or(i32::MAX);
        let max = i32::try_from(self.progress_total_ticks).unwrap_or(i32::MAX);
        Some((
            cur,
            max,
            self.selected_recipe()
                .map(|r| r.name.as_str())
                .unwrap_or(""),
        ))
    }

    /// Edge-triggered progress sync so idle crafting never clobbers direct `set_compose_progress` callers.
    pub(crate) fn sync_compose_progress_snapshot(&mut self) -> Option<Option<(i32, i32, String)>> {
        let owned = self
            .compose_progress()
            .map(|(cur, max, label)| (cur, max, label.to_owned()));
        if let Some(progress) = owned {
            self.compose_hud_active = true;
            Some(Some(progress))
        } else if self.compose_hud_active {
            self.compose_hud_active = false;
            Some(None)
        } else {
            None
        }
    }

    pub(crate) fn catalog(&self) -> Option<&CraftCatalog> {
        self.catalog.as_ref()
    }

    fn ensure_loaded(&mut self, vfs: Option<&Arc<VirtualFileSystem>>) {
        if let Some(vfs) = vfs {
            self.ensure_loaded_from_vfs(vfs);
        }
    }

    pub(crate) fn ensure_loaded_from_vfs(&mut self, vfs: &jx2_vfs::Vfs) {
        if self.catalog.is_none() {
            match CraftCatalog::from_vfs(vfs) {
                Ok(cat) => {
                    if let Some(first) = cat.recipes.first() {
                        self.selected_recipe_id = first.id;
                        self.selected_compose_skill_id = first.belong_skill_id;
                    }
                    if let Some(&first_gather) = cat.gather_skills.keys().min() {
                        self.selected_gather_skill_id = first_gather;
                    }
                    self.catalog = Some(cat);
                }
                Err(err) => {
                    self.status_banner = Some(format!("Lỗi cấu hình chế tạo: {err}"));
                }
            }
        }
    }

    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(
            hash,
            LEGACY_COMPOSE_ITEM_HASH
                | LEGACY_NEW_GATHER_HASH
                | LEGACY_SWORD_COLLECTOR_HASH
                | LEGACY_COMPOSE_MOUNT_HASH
                | LEGACY_BAGUA_COMPOSE_ENH_HASH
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
                if active == ActiveCraftScreen::NewGather {
                    self.gathering_active = false;
                    self.progress_ticks = 0;
                    self.progress_total_ticks = 0;
                }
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
        self.gathering_active = false;
        self.progress_total_ticks = 0;
        self.progress_ticks = 0;
    }

    fn preferred_hashes_for(screen: ActiveCraftScreen) -> (u32, u32) {
        match screen {
            ActiveCraftScreen::ComposeItem => (LEGACY_COMPOSE_ITEM_HASH, COMPOSE_ITEM_PANEL_HASH),
            ActiveCraftScreen::NewGather => (LEGACY_NEW_GATHER_HASH, NEW_GATHER_PANEL_HASH),
            ActiveCraftScreen::BaguaCompose => {
                (LEGACY_BAGUA_COMPOSE_ENH_HASH, BAGUA_COMPOSE_PANEL_HASH)
            }
            ActiveCraftScreen::SwordCollector => {
                (LEGACY_SWORD_COLLECTOR_HASH, SWORD_COLLECTOR_PANEL_HASH)
            }
            ActiveCraftScreen::ComposeMount => {
                (LEGACY_COMPOSE_MOUNT_HASH, COMPOSE_MOUNT_PANEL_HASH)
            }
        }
    }

    /// Binds the 4×`u32` `C2sBaGuaSuit::Sub2` parameter block from UI selection or tests.
    pub(crate) fn set_bagua_compose_args(&mut self, params: [u32; 4]) {
        self.bagua_compose_args = params;
    }

    fn sync_bagua_args_from_selection(&mut self) {
        self.set_bagua_compose_args([
            self.selected_recipe_id,
            u32::from(self.craft_count),
            self.selected_item_id.unwrap_or(0),
            0,
        ]);
    }

    fn open_craft_screen(&mut self, screen_kind: ActiveCraftScreen, ctx: &mut ParityModuleCtx<'_>) {
        self.reconcile_open_state(ctx.shell);
        self.ensure_loaded(ctx.vfs);
        self.close_all_craft_screens(ctx.shell);
        self.active_screen = Some(screen_kind);
        self.selected_item_id = collect_enhance_and_bag_items(ctx.session)
            .into_iter()
            .next()
            .map(|(id, _)| id);
        if screen_kind == ActiveCraftScreen::BaguaCompose {
            self.sync_bagua_args_from_selection();
        }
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
        self.sync_craft_widgets(ctx.shell, ctx.session);
    }

    pub(crate) fn open_live_skill_recipe(
        &mut self,
        open: &LiveSkillRecipeOpen,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        let Some(skill_id) = open.skill_id.map(u32::from) else {
            return false;
        };
        self.ensure_loaded(ctx.vfs);
        // The wire type disambiguates IDs shared by both catalogs. See docs/evidence/f5-life-skill-and-new-gather-evidence.md.
        let is_gather = match open.skill_type {
            Some(0) => true,
            Some(1) => false,
            _ => self
                .catalog()
                .is_some_and(|catalog| catalog.gather_skill(skill_id).is_some()),
        };
        if is_gather {
            if self.selected_gather_skill_id != skill_id {
                self.reset_gather_selection();
            }
            self.selected_gather_skill_id = skill_id;
            self.open_craft_screen(ActiveCraftScreen::NewGather, ctx);
        } else {
            if self.selected_compose_skill_id != skill_id {
                self.reset_compose_selection();
            }
            self.selected_compose_skill_id = skill_id;
            if let Some(first_recipe_id) = self.catalog.as_ref().and_then(|catalog| {
                ctx.session
                    .life_skill_recipes()
                    .iter()
                    .filter_map(|&id| catalog.recipe(id))
                    .find(|recipe| recipe.belong_skill_id == skill_id)
                    .or_else(|| catalog.recipes_for_skill(skill_id).first().copied())
                    .map(|recipe| recipe.id)
            }) {
                self.selected_recipe_id = first_recipe_id;
            }
            self.open_craft_screen(ActiveCraftScreen::ComposeItem, ctx);
        }
        true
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
                    .selected_recipe()
                    .map_or(54, |r| r.make_time_ticks.max(1));
                self.progress_ticks = 0;
                self.progress_total_ticks = total_ticks;
                self.status_banner = Some(format!(
                    "Đang chế tạo công thức #{recipe_id} x{}",
                    self.craft_count
                ));
                true
            }
            ActiveCraftScreen::NewGather => self.start_gather(ctx),
            ActiveCraftScreen::BaguaCompose => {
                let item_ids = collect_bagua_compose_item_ids(ctx.session, self.selected_item_id);
                let args = BaGuaComposeArgs::new(self.bagua_compose_args, item_ids);
                if args.validate().is_err() {
                    self.status_banner = Some("Select Bagua compose items first".to_owned());
                    self.sync_craft_widgets(ctx.shell, ctx.session);
                    return true;
                }
                ctx.session.send_ba_gua_suit(C2sBaGuaSuit::Sub2 {
                    reserved_02: 0,
                    params: args.params,
                    reserved_16: 0,
                    item_ids: args.item_ids,
                });
                self.status_banner = Some("Sent C2S 0x58 BaguaCompose".to_owned());
                self.sync_craft_widgets(ctx.shell, ctx.session);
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
            Some(ActiveCraftScreen::NewGather) => {
                self.gathering_active = false;
                self.progress_ticks = 0;
                self.progress_total_ticks = 0;
            }
            _ => {}
        }
        self.gathering_active = false;
        self.close_all_craft_screens(ctx.shell);
        true
    }

    fn sync_craft_widgets(&mut self, shell: &mut DawnUiShell, session: &GameSession) {
        let Some(active) = self.active_screen else {
            return;
        };
        let (legacy, fallback) = Self::preferred_hashes_for(active);
        let snap = self.build_display_snapshot(session);
        let selected_item_id = self.selected_item_id;
        let selected_item_label = || -> String {
            let items = collect_enhance_and_bag_items(session);
            let found = selected_item_id
                .and_then(|id| items.iter().find(|(item_id, _)| *item_id == id))
                .or_else(|| items.first());
            match found {
                Some(&(id, key)) => session
                    .item_catalog()
                    .and_then(|catalog| catalog.get(key))
                    .map(|template| template.name().to_owned())
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| format!("#{id}")),
                None => "None".to_owned(),
            }
        };

        for screen in shell
            .screens_mut()
            .iter_mut()
            .filter(|s| s.hash == legacy || s.hash == fallback)
        {
            match active {
                ActiveCraftScreen::ComposeItem => {
                    self.sync_compose_widgets(screen, session);
                }
                ActiveCraftScreen::NewGather => {
                    self.sync_new_gather_widgets(screen, session, &snap)
                }
                ActiveCraftScreen::SwordCollector => {
                    let label = selected_item_label();
                    set_text_prop(screen, "txtEquipmentTitle", &label);
                    let cost = format!("Cost: {}", snap.compose_price.unwrap_or(0));
                    set_text_prop(
                        screen,
                        "txtCostContent",
                        self.status_banner.as_deref().unwrap_or(&cost),
                    );
                    if let Some(id) = screen.tree.find("BaguaItemBox") {
                        screen.set_object_box_slot(id, 0);
                    }
                }
                ActiveCraftScreen::ComposeMount => {
                    let banner = self.status_banner.as_deref().unwrap_or("Ready");
                    let label = selected_item_label();
                    set_widget_visible(screen, "ImgEffect", false);
                    set_text_prop(
                        screen,
                        "txtBaseItemTitle",
                        if snap.siling_has_base { &label } else { "None" },
                    );
                    set_text_prop(
                        screen,
                        "txtChanceContent",
                        &format!(
                            "{}% ({})",
                            snap.siling_chance.unwrap_or(0),
                            snap.siling_chance_desc.as_deref().unwrap_or("N/A")
                        ),
                    );
                    set_text_prop(
                        screen,
                        "txtCostContent",
                        &format!(
                            "Silver: {} | Mats: {}",
                            snap.siling_silver_cost, snap.siling_required_materials
                        ),
                    );
                    set_text_prop(screen, "txtRuleDesc", banner);
                    if let Some(id) = screen.tree.find("BaseItemBox") {
                        screen.set_object_box_slot(id, 0);
                    }
                }
                ActiveCraftScreen::BaguaCompose => {
                    let banner = self.status_banner.as_deref().unwrap_or("Ready");
                    let label = selected_item_label();
                    set_text_prop(screen, "txtItemName", &label);
                    set_text_prop(screen, "txtDescription", banner);
                    if let Some(id) = screen.tree.find("ObjStuff") {
                        screen.set_object_box_slot(id, 0);
                    }
                    set_widget_visible(screen, "ImgEffect", false);
                    set_widget_visible(screen, "BtnCancelCompose", self.progress_total_ticks > 0);
                    set_text_prop(screen, "txtLinqi", "Linqi: N/A");
                    set_text_prop(
                        screen,
                        "txtNeedMoney",
                        &format!("Need: {}", snap.compose_price.unwrap_or(0)),
                    );
                    if let Some(id) = screen.tree.find("DescriptionList") {
                        let items = vec![banner.to_owned()];
                        let model = screen.tree.widget(id).map(|w| {
                            ListModel::new(
                                list_spec(w).unwrap_or_default(),
                                items,
                                w.absolute.height,
                            )
                        });
                        if let Some(model) = model {
                            screen.set_list_model(id, model);
                        }
                    }
                }
            }
            if matches!(
                screen.hash,
                COMPOSE_ITEM_PANEL_HASH
                    | NEW_GATHER_PANEL_HASH
                    | COMPOSE_PROGRESS_PANEL_HASH
                    | SWORD_COLLECTOR_PANEL_HASH
                    | COMPOSE_MOUNT_PANEL_HASH
                    | BAGUA_COMPOSE_PANEL_HASH
            ) {
                let banner = self.status_banner.as_deref().unwrap_or("Ready");
                set_text_prop(screen, "txtTitle", banner);
                set_text_prop(screen, "txtCaption", banner);
            }
        }
        if active == ActiveCraftScreen::NewGather {
            self.sync_gather_buttons(shell);
        }
    }

    fn scroll_recipe_list(&mut self, shell: &mut DawnUiShell, delta: i32) {
        let (active, last_synced_scroll) = match self.active_screen {
            Some(ActiveCraftScreen::ComposeItem) => (
                ActiveCraftScreen::ComposeItem,
                &mut self.last_synced_compose_scroll,
            ),
            Some(ActiveCraftScreen::NewGather) => (
                ActiveCraftScreen::NewGather,
                &mut self.last_synced_gather_scroll,
            ),
            _ => return,
        };
        let (legacy, fallback) = Self::preferred_hashes_for(active);
        let Some(screen) = shell
            .screens_mut()
            .iter_mut()
            .find(|screen| screen.hash == legacy || screen.hash == fallback)
        else {
            return;
        };
        let Some(model) = screen
            .tree
            .find("ListRecipe_List")
            .and_then(|list_id| screen.tree.list_model_mut(list_id))
        else {
            return;
        };
        model.scroll.set_pos(model.scroll.pos.saturating_add(delta));
        let (max, page, pos) = (model.scroll.max, model.scroll.page, model.scroll.pos);
        if let Some(bar_id) = screen.tree.find("ListRecipe_Scroll") {
            screen.set_scroll_range(bar_id, 0, max, page, pos, None);
        }
        *last_synced_scroll = pos;
    }

    fn reset_compose_selection(&mut self) {
        self.last_synced_compose_selected = None;
        self.last_synced_compose_scroll = 0;
    }

    fn sync_compose_recipe_list(
        &mut self,
        screen: &mut OpenScreen,
        recipe_ids: &[u32],
        labels: Vec<String>,
    ) -> Option<usize> {
        let list_id = screen.tree.find("ListRecipe_List")?;
        let widget = screen.tree.widget(list_id)?;
        let bar_id = screen.tree.find("ListRecipe_Scroll");
        let bar_pos = bar_id
            .and_then(|id| screen.scrolls().model(id))
            .map(|model| model.pos);
        let existing = screen.tree.list_model(list_id);
        let selected = match existing {
            Some(model) if model.selected != self.last_synced_compose_selected => model.selected,
            _ if existing.is_none() || self.last_synced_compose_selected.is_none() => recipe_ids
                .iter()
                .position(|&id| id == self.selected_recipe_id)
                .or_else(|| (!recipe_ids.is_empty()).then_some(0)),
            _ => self.last_synced_compose_selected,
        };
        let mut model = ListModel::new(
            list_spec(widget).unwrap_or_default(),
            labels,
            widget.absolute.height,
        );
        model.selected = selected;
        model.clamp_selection();
        if let Some(index) = model.selected {
            self.selected_recipe_id = recipe_ids[index];
        }
        let pos = bar_pos
            .filter(|&pos| pos != self.last_synced_compose_scroll)
            .or_else(|| existing.map(|model| model.scroll.pos))
            .unwrap_or(0);
        model.scroll.set_pos(pos);
        let (max, page, pos) = (model.scroll.max, model.scroll.page, model.scroll.pos);
        self.last_synced_compose_selected = model.selected;
        self.last_synced_compose_scroll = pos;
        screen.set_list_model(list_id, model);
        if let Some(bar_id) = bar_id {
            screen.set_scroll_range(bar_id, 0, max, page, pos, None);
        }
        self.last_synced_compose_selected
    }

    fn sync_compose_widgets(&mut self, screen: &mut OpenScreen, session: &GameSession) {
        let (recipe_ids, labels): (Vec<_>, Vec<_>) = self
            .catalog
            .as_ref()
            .into_iter()
            .flat_map(|catalog| {
                session
                    .life_skill_recipes()
                    .iter()
                    .filter_map(|&id| catalog.recipe(id))
                    .filter(|recipe| recipe.belong_skill_id == self.selected_compose_skill_id)
                    .map(|recipe| (recipe.id, recipe.name.clone()))
            })
            .unzip();
        let selected = self.sync_compose_recipe_list(screen, &recipe_ids, labels);
        let recipe = selected.and_then(|index| self.catalog.as_ref()?.recipe(recipe_ids[index]));
        let items = session.item_catalog();
        let product_name = recipe.map_or_else(String::new, |recipe| {
            let name = items
                .and_then(|items| items.get(recipe.produce))
                .map(|item| item.name())
                .filter(|name| !name.is_empty())
                .unwrap_or(&recipe.name);
            format!("{name}[{}]", recipe.level)
        });
        let tool_name = recipe.and_then(|recipe| recipe.tool.as_ref()).map_or_else(
            || "Chưa".to_owned(),
            |tool| {
                let key = tool.key;
                items
                    .and_then(|items| items.get(key))
                    .map(|item| item.name())
                    .filter(|name| !name.is_empty())
                    .map_or_else(
                        || format!("{}/{}/{}", key.genre, key.detail, key.particular),
                        str::to_owned,
                    )
            },
        );
        let build_all_tip = if self.progress_total_ticks > 0 && self.craft_count > 1 {
            let template = screen
                .tree
                .find("buildalltip")
                .and_then(|id| screen.tree.widget(id))
                .and_then(|widget| widget.props.get_text("$BuildAllTip"));
            let secs = self
                .progress_total_ticks
                .saturating_sub(self.progress_ticks)
                / 18;
            fill_gather_template(
                template
                    .as_deref()
                    .unwrap_or("Chế tạo số lượng lớn thời gian còn [%d:%d]"),
                &[&(secs / 60).to_string(), &(secs % 60).to_string()],
            )
        } else {
            String::new()
        };
        set_text_prop(screen, "buildalltip", &build_all_tip);
        set_text_prop(screen, "txtProductName", &product_name);
        set_text_prop(
            screen,
            "prefixProductExp",
            &recipe.map_or(0, |r| r.exp_gain).to_string(),
        );
        set_text_prop(
            screen,
            "prefixConsumeStamina",
            &recipe.map_or(0, |r| r.stamina_cost).to_string(),
        );
        set_text_prop(screen, "prefixTools", &tool_name);
        set_text_prop(screen, "txtLabel_1", "0/0");
        set_text_prop(screen, "TxtPrepairNum", &self.craft_count.to_string());
        set_widget_visible(screen, "CancelCompose", self.progress_total_ticks > 0);

        bind_item_object(screen, session, "objProduct", 0, recipe.map(|r| r.produce));
        for slot in 0..4 {
            let key = recipe
                .and_then(|r| r.stuffs.get(slot))
                .map(|stuff| stuff.key);
            bind_item_object(screen, session, &format!("objStuff_{slot}"), slot, key);
        }
        for slot in 0..10 {
            bind_item_object(screen, session, &format!("objAddon_{slot}"), slot, None);
        }
    }

    fn reset_gather_selection(&mut self) {
        self.selected_gather_recipe_index = 0;
        self.last_synced_gather_selected = None;
        self.last_synced_gather_scroll = 0;
    }

    fn sync_gather_recipe_list(
        &mut self,
        screen: &mut OpenScreen,
        labels: Vec<String>,
    ) -> Option<usize> {
        let list_id = screen.tree.find("ListRecipe_List")?;
        let widget = screen.tree.widget(list_id)?;
        let bar_id = screen.tree.find("ListRecipe_Scroll");
        let bar_pos = bar_id
            .and_then(|id| screen.scrolls().model(id))
            .map(|model| model.pos);
        let existing = screen.tree.list_model(list_id);
        let mut selected = self.last_synced_gather_selected;
        if let Some(model) = existing {
            if model.selected != self.last_synced_gather_selected {
                selected = model.selected;
                if let Some(index) = selected {
                    self.selected_gather_recipe_index = index;
                }
            }
        }
        let mut model = ListModel::new(
            list_spec(widget).unwrap_or_default(),
            labels,
            widget.absolute.height,
        );
        model.selected = selected.and_then(|_| {
            let index = self
                .selected_gather_recipe_index
                .min(model.len().checked_sub(1)?);
            self.selected_gather_recipe_index = index;
            Some(index)
        });
        let pos = bar_pos
            .filter(|&pos| pos != self.last_synced_gather_scroll)
            .or_else(|| existing.map(|model| model.scroll.pos))
            .unwrap_or(0);
        model.scroll.set_pos(pos);
        let (max, page, pos) = (model.scroll.max, model.scroll.page, model.scroll.pos);
        self.last_synced_gather_selected = model.selected;
        self.last_synced_gather_scroll = pos;
        screen.set_list_model(list_id, model);
        if let Some(bar_id) = bar_id {
            screen.set_scroll_range(bar_id, 0, max, page, pos, None);
        }
        self.last_synced_gather_selected
    }

    fn sync_new_gather_widgets(
        &mut self,
        screen: &mut OpenScreen,
        session: &GameSession,
        snap: &CraftDisplaySnapshot,
    ) {
        let (recipe_ids, labels): (Vec<_>, Vec<_>) = self
            .catalog
            .as_ref()
            .into_iter()
            .flat_map(|catalog| {
                session
                    .life_skill_recipes()
                    .iter()
                    .filter_map(|&id| catalog.recipe(id))
                    .map(|recipe| (recipe.id, recipe.name.clone()))
            })
            .unzip();
        let selected = self.sync_gather_recipe_list(screen, labels);

        let skill = session.life_skills().iter().find(|entry| {
            entry.skill_type == 0 && u32::from(entry.skill_id) == self.selected_gather_skill_id
        });
        let common = screen
            .tree
            .find("CommonString")
            .and_then(|id| screen.tree.widget(id));
        let common_string = |key: &str| {
            common
                .and_then(|widget| {
                    widget
                        .props
                        .get_text(key)
                        .or_else(|| widget.props.get_text(&format!("${key}")))
                })
                .filter(|value| !value.is_empty())
                .map(|value| value.into_owned())
        };
        let mut skill_text = String::new();
        let mut exp_text = String::new();
        if let Some(entry) = skill {
            let skill_template = common_string("GatherSkillInfo");
            skill_text = fill_gather_template(
                skill_template
                    .as_deref()
                    .unwrap_or("Kỹ năng::%s đẳng cấp:%d/%d"),
                &[
                    &snap.gather_skill_name,
                    &entry.level.to_string(),
                    &entry.max_level.to_string(),
                ],
            );
            let up_exp = self
                .catalog
                .as_ref()
                .and_then(|catalog| catalog.gather_up_exp(u16::from(entry.level)))
                .unwrap_or(0);
            let exp_template = common_string("ExpInfo");
            exp_text = fill_gather_template(
                exp_template.as_deref().unwrap_or("Kinh nghiệm: %d/%d"),
                &[&entry.exp.to_string(), &up_exp.to_string()],
            );
        }
        let quest_template = common_string("QuestItemGather");
        let cannot_gather = common_string("CanNotGather");
        set_text_prop(screen, "txtSkillName", &skill_text);
        set_text_prop(screen, "txtExp", &exp_text);
        set_text_prop(screen, "txtProductName", "");
        for info in ["info_0", "info_1", "info_2", "info_3"] {
            set_text_prop(screen, info, "");
        }

        let recipe =
            selected.and_then(|index| self.catalog.as_ref()?.recipe(*recipe_ids.get(index)?));
        let item_name = |key: ItemKey| {
            session
                .item_catalog()
                .and_then(|catalog| catalog.get(key))
                .map(|template| template.name())
                .filter(|name| !name.is_empty())
        };
        bind_item_object(
            screen,
            session,
            "objProduct",
            0,
            recipe.map(|recipe| recipe.produce),
        );
        for (index, (object, info)) in [
            ("objStuff_0", "info_0"),
            ("objStuff_1", "info_1"),
            ("objStuff_2", "info_2"),
            ("objStuff_3", "info_3"),
        ]
        .into_iter()
        .enumerate()
        {
            let stuff = recipe.and_then(|recipe| recipe.stuffs.get(index));
            bind_item_object(screen, session, object, index, stuff.map(|stuff| stuff.key));
            if let Some((recipe, stuff)) = recipe.zip(stuff) {
                let key = stuff.key;
                let fallback_name = format!("{}/{}/{}", key.genre, key.detail, key.particular);
                let name = item_name(key).unwrap_or(&fallback_name);
                // TODO(FEAT-22-109B): U-22-109-2 server OperationRequest(0x80) per-map drop weights
                let status = if recipe.belong_skill_id == 50 {
                    fill_gather_template(
                        quest_template.as_deref().unwrap_or("Vật phẩm nhiệm vụ"),
                        &[name],
                    )
                } else if skill.is_none() {
                    fill_gather_template(
                        cannot_gather
                            .as_deref()
                            .unwrap_or("Không thể thu thập bằng kỹ năng %s"),
                        &[&snap.gather_skill_name],
                    )
                } else {
                    "Chưa rõ khả năng thu thập".to_owned()
                };
                set_text_prop(screen, info, &format!("{name}: {status}"));
            }
        }
        if let Some(recipe) = recipe {
            let name = item_name(recipe.produce).unwrap_or(&recipe.name);
            set_text_prop(
                screen,
                "txtProductName",
                &format!("{name}[{}]", recipe.level),
            );
        } else {
            let map = self
                .status_banner
                .as_deref()
                .or(snap.gather_map_summary.as_deref())
                .unwrap_or("");
            set_text_prop(screen, "info_0", map);
            let summary = if snap.gather_desc.is_empty() {
                snap.matched_bag_tool
                    .as_ref()
                    .or_else(|| snap.gather_tool_names.first())
                    .map_or("", String::as_str)
            } else {
                &snap.gather_desc
            };
            set_text_prop(screen, "info_1", summary);
        }
    }

    /// Mirrors the `KUiNewGather` button swap at `0x006cb4a0`.
    fn sync_gather_buttons(&self, shell: &mut DawnUiShell) {
        if let Some(screen) = shell
            .screens_mut()
            .iter_mut()
            .find(|s| matches!(s.hash, LEGACY_NEW_GATHER_HASH | NEW_GATHER_PANEL_HASH))
        {
            set_widget_visible(screen, "BtnStartGather", !self.gathering_active);
            set_widget_visible(screen, "BtnStopGather", self.gathering_active);
        }
    }

    fn start_gather(&mut self, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let skill_id = self.selected_gather_skill_id;
        // Legacy KUiNewGather::OnStart (0x006c9574): OperationRequest(0x2a, 0, 1) -> C2S 0x26/0x26 param 1, then C2S 0x51.
        ctx.session
            .send_notify_envelope(C2sNotifyEnvelope::standard(0x26, 1));
        ctx.session
            .send_catch_life_skill(C2sCatchLifeSkill::catch(skill_id));
        let total_ticks = self
            .catalog
            .as_ref()
            .and_then(|c| c.gather_skill(skill_id).map(|g| g.time_ticks))
            .filter(|&t| t > 0)
            .or_else(|| {
                self.selected_recipe()
                    .map(|r| r.make_time_ticks)
                    .filter(|&t| t > 0)
            })
            .unwrap_or(54);
        self.gathering_active = true;
        self.progress_ticks = 0;
        self.progress_total_ticks = total_ticks;
        self.status_banner = Some(format!("Started gather skill #{skill_id} (C2S 0x51)"));
        self.sync_gather_buttons(ctx.shell);
        self.sync_craft_widgets(ctx.shell, ctx.session);
        true
    }
}

fn fill_gather_template(template: &str, args: &[&str]) -> String {
    let mut result = String::new();
    let mut chars = template.chars().peekable();
    let mut args = args.iter();
    while let Some(ch) = chars.next() {
        if ch == '%' && matches!(chars.peek(), Some('s' | 'd')) {
            chars.next();
            result.push_str(args.next().copied().unwrap_or_default());
        } else {
            if ch == '%' && chars.peek() == Some(&'%') {
                chars.next();
            }
            result.push(ch);
        }
    }
    result
}

fn bind_item_object(
    screen: &mut OpenScreen,
    session: &GameSession,
    name: &str,
    slot: usize,
    key: Option<ItemKey>,
) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    if key.is_some() {
        screen.set_object_box_slot(id, slot);
    }
    let icon = key
        .and_then(|key| session.item_catalog()?.get(key)?.resource_path())
        .unwrap_or_default();
    if let Some(widget) = screen.tree.widget_mut(id) {
        widget.props.insert("Image", RawValue::raw(icon.to_vec()));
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
    if matches!(
        screen.hash,
        LEGACY_COMPOSE_ITEM_HASH | LEGACY_NEW_GATHER_HASH
    ) {
        set_widget_button(screen, "BtnScrollUp", Some(SCRIPT_CRAFT_SCROLL_UP));
        set_widget_button(screen, "BtnScrollDown", Some(SCRIPT_CRAFT_SCROLL_DOWN));
    }
    for name in ["BtnIncrease", "BtnReduce", "BtnBuildAll"] {
        if let Some(id) = screen.tree.find(name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::DISABLED);
                if w.state == jx2_ui::WidgetState::Disabled {
                    w.state = jx2_ui::WidgetState::Normal;
                }
            }
            set_widget_enabled(screen, name, true);
        }
    }
    strip_missing_sprites(screen, |hash| {
        crate::host::sprite_exists_in_pak(pak_source, hash)
    });
}

fn promote_section_class(doc: &mut LayoutDoc, name: &str, class: WndClass) {
    if let Some(sec) = doc
        .sections
        .iter_mut()
        .find(|s| s.name.eq_ignore_ascii_case(name))
    {
        sec.class = class;
    }
}

type CraftWidgetGroups<'a> = (
    &'a [&'a str],
    &'a [&'a str],
    &'a [&'a str],
    &'a [&'a str],
    &'a [&'a str],
);

fn parse_compose_item_layout(bytes: &[u8]) -> LayoutDoc {
    let mut layout = Vec::with_capacity(bytes.len());
    for line in bytes.split_inclusive(|&byte| byte == b'\n') {
        if let Some(equals) = line.iter().position(|&byte| byte == b'=') {
            let (key, value) = line.split_at(equals + 1);
            let property = key[..equals].trim_ascii();
            // The ComposeItem PAK stores these strings as TCVN3, which can also look like GBK.
            if (property.eq_ignore_ascii_case(b"$PrefixText")
                || property.eq_ignore_ascii_case(b"$BuildAllTip"))
                && std::str::from_utf8(value).is_err()
            {
                layout.extend_from_slice(key);
                layout.extend_from_slice(jx2_text::tcvn3_to_utf8(value).as_bytes());
                continue;
            }
        }
        layout.extend_from_slice(line);
    }
    parse_layout(&layout, LEGACY_COMPOSE_ITEM_HASH)
}

fn prepare_crafting_pak_doc(archive_doc: &LayoutDoc, hash: u32) -> LayoutDoc {
    let mut doc = archive_doc.clone();
    doc.hash = hash;
    let root_idx = doc.root.filter(|&i| i < doc.sections.len()).unwrap_or(0);
    if let Some(root_sec) = doc.sections.get_mut(root_idx) {
        root_sec.parent_index = None;
    }
    let root_name = doc
        .sections
        .get(root_idx)
        .map(|s| s.name.to_string())
        .unwrap_or_else(|| "Main".to_owned());
    reparent_unlinked_to_root(&mut doc, &root_name);
    if matches!(hash, LEGACY_COMPOSE_ITEM_HASH | LEGACY_NEW_GATHER_HASH) {
        reparent_section(&mut doc, "ListRecipe_List", "ListRecipe");
        reparent_section(&mut doc, "ListRecipe_Scroll", "ListRecipe");
        reparent_section(&mut doc, "ListRecipe_Scroll_Btn", "ListRecipe_Scroll");
    }
    if hash == LEGACY_NEW_GATHER_HASH {
        for section in doc.sections.iter_mut().filter(|section| {
            section.name.eq_ignore_ascii_case("BtnStartGather")
                || section.name.eq_ignore_ascii_case("BtnStopGather")
        }) {
            if section
                .props()
                .get_i32("Width")
                .is_some_and(|width| width < 108)
            {
                for (key, value) in [("Left", "112"), ("Width", "108"), ("Strentch", "1")] {
                    section.explicit.insert(key, RawValue::text(value));
                    if let Some(resolved) = section.resolved.as_mut() {
                        resolved.insert(key, RawValue::text(value));
                    }
                }
            }
        }
    }
    if hash == LEGACY_COMPOSE_ITEM_HASH {
        for name in [
            "txtLabel_1",
            "prefixProductExp",
            "prefixConsumeStamina",
            "prefixTools",
        ] {
            promote_section_class(&mut doc, name, WndClass::WndPrefixText);
        }
    }
    let (texts, boxes, lists, scrolls, buttons): CraftWidgetGroups<'_> = match hash {
        LEGACY_COMPOSE_ITEM_HASH => (
            &["txtTitle", "txtProductName", "TxtPrepairNum", "buildalltip"],
            &[
                "objProduct",
                "objStuff_0",
                "objStuff_1",
                "objStuff_2",
                "objStuff_3",
                "objAddon_0",
                "objAddon_1",
                "objAddon_2",
                "objAddon_3",
                "objAddon_4",
                "objAddon_5",
                "objAddon_6",
                "objAddon_7",
                "objAddon_8",
                "objAddon_9",
            ],
            &["ListRecipe_List"],
            &["ListRecipe_Scroll"],
            &[
                "Confirm",
                "CancelCompose",
                "BtnBuildAll",
                "BtnReduce",
                "BtnIncrease",
                "Exit",
                "BtnScrollUp",
                "BtnScrollDown",
            ],
        ),
        LEGACY_NEW_GATHER_HASH => (
            &[
                "txtTitle",
                "txtProductName",
                "txtSkillName",
                "txtExp",
                "info_0",
                "info_1",
                "info_2",
                "info_3",
            ],
            &[
                "objProduct",
                "objStuff_0",
                "objStuff_1",
                "objStuff_2",
                "objStuff_3",
            ],
            &["ListRecipe_List"],
            &["ListRecipe_Scroll"],
            &[
                "BtnStartGather",
                "BtnStopGather",
                "Exit",
                "BtnScrollUp",
                "BtnScrollDown",
            ],
        ),
        LEGACY_SWORD_COLLECTOR_HASH => (
            &[
                "txtCaption",
                "txtEquipmentTitle",
                "txtCurrentEquipmentContent",
                "txtUpgradeEquipmentContent",
                "txtCostContent",
            ],
            &[
                "BaguaItemBox",
                "ObjAddon_0",
                "ObjAddon_1",
                "ObjAddon_2",
                "ObjAddon_3",
                "ObjAddon_4",
                "ObjAddon_5",
                "ObjAddon_6",
                "ObjAddon_7",
                "ObjAddon_8",
                "ObjAddon_9",
            ],
            &[],
            &[],
            &["btnClose", "BtnStart", "BtnExit"],
        ),
        LEGACY_COMPOSE_MOUNT_HASH => (
            &[
                "txtCaption",
                "txtBaseItemTitle",
                "txtRuleDesc",
                "txtChanceContent",
                "txtCostContent",
            ],
            &[
                "BaseItemBox",
                "ObjAddon_0",
                "ObjAddon_1",
                "ObjAddon_2",
                "ObjAddon_3",
                "ObjAddon_4",
                "ObjAddon_5",
                "ObjAddon_6",
                "ObjAddon_7",
                "ObjAddon_8",
                "ObjAddon_9",
            ],
            &[],
            &[],
            &["btnClose", "BtnStart", "BtnExit"],
        ),
        LEGACY_BAGUA_COMPOSE_ENH_HASH => (
            &[
                "txtCaption",
                "txtItemName",
                "txtDescription",
                "txtLinqi",
                "txtNeedMoney",
            ],
            &[
                "ObjStuff",
                "ObjAddon_0",
                "ObjAddon_1",
                "ObjAddon_2",
                "ObjAddon_3",
                "ObjAddon_4",
                "ObjAddon_5",
                "ObjAddon_6",
                "ObjAddon_7",
            ],
            &["DescriptionList"],
            &[],
            &[
                "btnClose",
                "BtnStartCompose",
                "BtnCancelCompose",
                "BtnExit",
                "BtnScrollUp",
                "BtnScrollDown",
            ],
        ),
        _ => (&[], &[], &[], &[], &[]),
    };
    for &n in texts {
        promote_section_class(&mut doc, n, WndClass::WndText);
    }
    for &n in boxes {
        promote_section_class(&mut doc, n, WndClass::WndObjectBox);
    }
    for &n in lists {
        promote_section_class(&mut doc, n, WndClass::WndList);
    }
    for &n in scrolls {
        promote_section_class(&mut doc, n, WndClass::WndScrollBar);
    }
    for &n in buttons {
        if let Some(sec) = doc
            .sections
            .iter_mut()
            .find(|s| s.name.eq_ignore_ascii_case(n))
        {
            if sec.class == WndClass::WndWindow {
                sec.class = WndClass::WndButton;
            }
        }
    }
    for cfg in [
        "CommonString",
        "ClewInfoPos",
        "Sound",
        "SizeText",
        "InfoText",
        "InfoMsg",
        "ImgStuffPath",
    ] {
        hide_section(&mut doc, cfg);
    }
    doc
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
            LEGACY_NEW_GATHER_HASH,
            LEGACY_SWORD_COLLECTOR_HASH,
            LEGACY_COMPOSE_MOUNT_HASH,
            LEGACY_BAGUA_COMPOSE_ENH_HASH,
        ] {
            if let Some(archive) = archives.iter().find(|pak| pak.contains_hash(hash)) {
                let doc = if hash == LEGACY_COMPOSE_ITEM_HASH {
                    archive
                        .read_file_by_hash(hash)
                        .map(|bytes| parse_compose_item_layout(&bytes))
                        .ok()
                } else {
                    jx2_ui::load_layout_from_pak(archive, hash).ok()
                };
                if let Some(doc) = doc {
                    docs.push(prepare_crafting_pak_doc(&doc, hash));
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

    fn on_open_ui(&mut self, event: S2cOpenUiSync, ctx: &mut ParityModuleCtx<'_>) -> bool {
        // The legacy dispatcher falls through from offline trade to mount compose.
        let screen_kind = match event.ui_id {
            S2cOpenUiSync::UI_ID_SWORD_COLLECTOR => ActiveCraftScreen::SwordCollector,
            S2cOpenUiSync::UI_ID_OFFLINE_TRADE | S2cOpenUiSync::UI_ID_MOUNT_COMPOSE => {
                ActiveCraftScreen::ComposeMount
            }
            _ => return false,
        };
        self.open_craft_screen(screen_kind, ctx);
        true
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
        self.open_craft_screen(screen_kind, ctx);
        true
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        self.reconcile_open_state(ctx.shell);
        let UiAction::RunScript(script) = action else {
            return false;
        };
        let handled = match script.as_str() {
            SCRIPT_CRAFT_CONFIRM => self.submit_confirm(ctx),
            SCRIPT_CRAFT_CANCEL => self.submit_cancel(ctx),
            SCRIPT_CRAFT_GATHER_START => self.start_gather(ctx),
            SCRIPT_CRAFT_GATHER_STOP => {
                self.gathering_active = false;
                self.progress_ticks = 0;
                self.progress_total_ticks = 0;
                self.status_banner = Some("Stopped gather".to_owned());
                self.sync_gather_buttons(ctx.shell);
                self.sync_craft_widgets(ctx.shell, ctx.session);
                true
            }
            SCRIPT_CRAFT_INC => {
                self.craft_count = self.craft_count.saturating_add(1).min(999);
                if self.active_screen == Some(ActiveCraftScreen::BaguaCompose) {
                    self.sync_bagua_args_from_selection();
                }
                true
            }
            SCRIPT_CRAFT_DEC => {
                self.craft_count = self.craft_count.saturating_sub(1).max(1);
                if self.active_screen == Some(ActiveCraftScreen::BaguaCompose) {
                    self.sync_bagua_args_from_selection();
                }
                true
            }
            SCRIPT_CRAFT_SCROLL_UP => {
                self.scroll_recipe_list(ctx.shell, -1);
                true
            }
            SCRIPT_CRAFT_SCROLL_DOWN => {
                self.scroll_recipe_list(ctx.shell, 1);
                true
            }
            _ => false,
        };
        if handled {
            self.sync_craft_widgets(ctx.shell, ctx.session);
        }
        handled
    }

    fn on_input(
        &mut self,
        _event: &InputEvent,
        ctx: &mut ParityModuleCtx<'_>,
        _result: &mut ShellResult,
    ) -> bool {
        self.reconcile_open_state(ctx.shell);
        if matches!(
            self.active_screen,
            Some(ActiveCraftScreen::NewGather | ActiveCraftScreen::ComposeItem)
        ) {
            self.sync_craft_widgets(ctx.shell, ctx.session);
        }
        false
    }

    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        self.reconcile_open_state(ctx.shell);
        if self.progress_total_ticks > 0 {
            self.progress_ticks = self.progress_ticks.saturating_add(1);
            if self.progress_ticks >= self.progress_total_ticks {
                self.progress_total_ticks = 0;
                self.progress_ticks = 0;
                if self.gathering_active {
                    self.gathering_active = false;
                    self.status_banner = Some("Gather complete".to_owned());
                    self.sync_gather_buttons(ctx.shell);
                }
                self.sync_craft_widgets(ctx.shell, ctx.session);
            }
        }
        self.sync_craft_widgets(ctx.shell, ctx.session);
    }

    fn reset(&mut self) {
        self.reset_compose_selection();
        self.reset_gather_selection();
        self.compose_hud_active = false;
        self.active_screen = None;
        self.selected_item_id = None;
        self.bagua_compose_args = [0; 4];
        self.progress_ticks = 0;
        self.progress_total_ticks = 0;
        self.gathering_active = false;
        self.status_banner = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_item::{
        default_profile_rooms, ComposeSkillDef, CraftRecipeDef, EquipmentSlot, GatherSkillDef,
        ItemKey, EQUIP_SLOT_COUNT, ROOM_BAG, ROOM_ENHANCE,
    };
    use jx2_protocol::{
        ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cItemSync, S2cLifeSkillRecipeAdd,
        ServerPacket,
    };
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::{LayoutLoader, MouseButton, PointI, UiEvent};
    use jx2_vfs::FindFileMode;
    use jx2_world::WorldSimulation;
    use std::path::PathBuf;

    fn craft_fixture_vfs() -> Arc<VirtualFileSystem> {
        let client_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            vfs.add_package(PakArchive::open(pak_path).expect("open pak"));
        }
        Arc::new(vfs)
    }
    fn smithing_state() -> CraftingUiState {
        let mut catalog = CraftCatalog::default();
        catalog.gather_skills.insert(
            3,
            GatherSkillDef {
                id: 3,
                name: "Mining".into(),
                action: String::new(),
                item_exp: 12,
                height_change: 0,
                time_ticks: 0,
                belong: 0,
                left_stuff: String::new(),
                icon: String::new(),
                gather_list_file: String::new(),
                drop_rate_file: String::new(),
                exp_setting_file: String::new(),
                desc: "Ore".into(),
            },
        );
        catalog.compose_skills.insert(
            10,
            ComposeSkillDef {
                id: 10,
                name: "Smithing".into(),
                belong: 2,
                icon: String::new(),
                desc: String::new(),
                level_exp_file: String::new(),
                bgm_file: String::new(),
            },
        );
        catalog.recipes.push(CraftRecipeDef {
            id: 7,
            name: "Iron Blade".into(),
            belong_skill_id: 10,
            produce: ItemKey {
                genre: 0,
                detail: 0,
                particular: 0,
            },
            secondary_produce: None,
            stuffs: Vec::new(),
            tool: None,
            need_more: 0,
            level: 1,
            stamina_cost: 15,
            exp_gain: 25,
            recipe_detail: 0,
            make_time_ticks: 3,
            equip_type: 0,
            identify: false,
        });

        catalog.compose_types.insert(2, "Weapon".into());
        catalog.compose_prices = vec![100, 250];
        catalog.compose_rates = vec![vec![50], vec![75]];
        CraftingUiState {
            catalog: Some(catalog),
            selected_recipe_id: 7,
            selected_gather_skill_id: 3,
            ..Default::default()
        }
    }
    #[test]
    fn craft_catalog_snapshot_consumes_all_thirteen_accessors() {
        use jx2_item::{GatherMapEntry, GatherToolDef, SilingMountBaseItem, SilingMountMaterial};
        let vfs = craft_fixture_vfs();
        let mut session = GameSession::new(WorldSimulation::new(vfs.clone()).unwrap());
        session.sim.world.subworld.subworld_id = 100;
        let slots: Vec<_> = (0..EQUIP_SLOT_COUNT as u8)
            .map(EquipmentSlot::new)
            .collect();
        session
            .configure_items(&vfs, &default_profile_rooms(), &slots)
            .unwrap();
        let tool_key = ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        };
        let base_key = ItemKey {
            particular: 2,
            ..tool_key
        };
        let mut dispatcher = ProtocolDispatcher::new();
        for (id, key, x) in [(101, tool_key, 0), (102, base_key, 4)] {
            let packet = ServerPacket::ItemSync(Box::new(S2cItemSync::new(
                id,
                key.genre,
                key.detail,
                key.particular,
                1,
                0,
                ItemGridCoord::new(ROOM_BAG, x, 0),
            )));
            assert!(session.feed_network_frame(&dispatcher.encode_s2c(&packet).unwrap()));
        }
        let mut state = smithing_state();
        state.selected_item_id = Some(102);
        let cat = state.catalog.as_mut().unwrap();
        cat.gather_tools.push(GatherToolDef {
            item_key: tool_key,
            gather_id: 3,
            name: "Iron Pick".into(),
        });
        cat.gather_maps.push(GatherMapEntry {
            index: 1,
            map_id: 100,
            origin_x: 0,
            origin_y: 0,
            level_costs: vec![(1, 50)],
        });
        cat.siling_base_items.push(SilingMountBaseItem {
            base_key,
            check_script: String::new(),
            product_script: String::new(),
        });
        cat.siling_chances.insert(base_key, 65);
        cat.siling_chance_descs = vec![(50, "Low".into()), (80, "Medium".into())];
        let silver = SilingMountMaterial {
            material_g: -1,
            material_d: 0,
            material_p: 0,
            material_key: None,
            cost: 500,
            max_cost: 500,
            failure_lost_chance: 0,
            add_chance_per_unit: 0,
            add_chance_limit: 0,
            need: true,
        };
        cat.siling_materials = vec![
            silver,
            SilingMountMaterial {
                material_g: 0,
                material_p: 1,
                material_key: Some(tool_key),
                cost: 1,
                ..silver
            },
        ];
        assert_eq!(
            state.build_display_snapshot(&session),
            CraftDisplaySnapshot {
                compose_skill_name: "Smithing".into(),
                compose_type_name: Some("Weapon".into()),
                recipe_name: "Iron Blade".into(),
                recipe_exp: 25,
                recipe_stamina: 15,
                skill_recipe_names: vec!["Iron Blade".into()],
                compose_price: Some(250),
                compose_rate_first: Some(75),
                gather_skill_name: "Mining".into(),
                gather_desc: "Ore".into(),
                gather_tool_names: vec!["Iron Pick".into()],
                matched_bag_tool: Some("Iron Pick".into()),
                gather_map_summary: Some("Map #100 (1 tiers)".into()),
                siling_has_base: true,
                siling_chance: Some(65),
                siling_chance_desc: Some("Medium".into()),
                siling_silver_cost: 500,
                siling_required_materials: 1
            }
        );
    }
    #[test]
    fn compose_progress_tracks_active_ticks_and_clears_on_complete() {
        let mut state = smithing_state();
        let mut session = GameSession::new(WorldSimulation::new(craft_fixture_vfs()).unwrap());
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: None,
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 0,
        };
        let metrics = jx2_ui::widgets::FixedMetrics { per_char: 7 };
        state.open_craft_screen(ActiveCraftScreen::ComposeItem, &mut ctx);
        assert_eq!(state.compose_progress(), None);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_CRAFT_CONFIRM.into()), &mut ctx));
        assert_eq!(state.compose_progress(), Some((0, 3, "Iron Blade")));
        assert_eq!(
            state.sync_compose_progress_snapshot(),
            Some(Some((0, 3, "Iron Blade".into())))
        );
        state.tick(&mut ctx, &metrics);
        assert_eq!(state.compose_progress(), Some((1, 3, "Iron Blade")));
        state.tick(&mut ctx, &metrics);
        state.tick(&mut ctx, &metrics);
        assert_eq!(state.compose_progress(), None);
        assert_eq!(state.sync_compose_progress_snapshot(), Some(None));
        assert_eq!(state.sync_compose_progress_snapshot(), None);
    }
    #[test]
    fn open_live_skill_recipe_branches_gather_vs_compose_and_prunes_life_skill_icon() {
        assert!(!CraftingUiState::is_own_screen_hash(0x2af9_7e06));

        let mut session = GameSession::new(WorldSimulation::new(craft_fixture_vfs()).expect("sim"));
        let mut catalog = CraftCatalog::default();
        catalog.gather_skills.insert(
            1,
            GatherSkillDef {
                id: 1,
                name: "Gather".into(),
                action: String::new(),
                item_exp: 0,
                height_change: 0,
                time_ticks: 0,
                belong: 0,
                left_stuff: String::new(),
                icon: String::new(),
                gather_list_file: String::new(),
                drop_rate_file: String::new(),
                exp_setting_file: String::new(),
                desc: String::new(),
            },
        );
        catalog.compose_skills.insert(
            2,
            ComposeSkillDef {
                id: 2,
                name: "Compose".into(),
                belong: 0,
                icon: String::new(),
                desc: String::new(),
                level_exp_file: String::new(),
                bgm_file: String::new(),
            },
        );
        catalog.recipes.push(CraftRecipeDef {
            id: 42,
            name: "Recipe".into(),
            belong_skill_id: 2,
            produce: ItemKey {
                genre: 0,
                detail: 0,
                particular: 0,
            },
            secondary_produce: None,
            stuffs: Vec::new(),
            tool: None,
            need_more: 0,
            level: 1,
            stamina_cost: 0,
            exp_gain: 0,
            recipe_detail: 0,
            make_time_ticks: 0,
            equip_type: 0,
            identify: false,
        });
        let mut state = CraftingUiState {
            catalog: Some(catalog),
            selected_gather_skill_id: 0,
            ..CraftingUiState::default()
        };
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: None,
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 16,
        };
        let mut open = LiveSkillRecipeOpen {
            widget_name: "TabPage_1_btnSkill1".into(),
            target_screen: "crafting",
            skill_type: Some(0),
            skill_id: Some(1),
            level: Some(1),
        };

        assert!(state.open_live_skill_recipe(&open, &mut ctx));
        assert_eq!(state.active_screen, Some(ActiveCraftScreen::NewGather));
        assert_eq!(state.selected_gather_skill_id, 1);
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == NEW_GATHER_PANEL_HASH));

        open.skill_type = Some(1);
        open.skill_id = Some(2);
        assert!(state.open_live_skill_recipe(&open, &mut ctx));
        assert_eq!(state.active_screen, Some(ActiveCraftScreen::ComposeItem));
        assert_eq!(state.selected_recipe_id, 42);
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == COMPOSE_ITEM_PANEL_HASH));
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == NEW_GATHER_PANEL_HASH));
    }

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
        let slots: Vec<_> = (0..EQUIP_SLOT_COUNT as u8)
            .map(EquipmentSlot::new)
            .collect();
        session
            .configure_items(&vfs, &default_profile_rooms(), &slots)
            .expect("configure items");
        let mut d = ProtocolDispatcher::new();
        let pkt = ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            501,
            0,
            0,
            1,
            1,
            0,
            ItemGridCoord::new(ROOM_ENHANCE, 0, 0),
        )));
        assert!(session.feed_network_frame(&d.encode_s2c(&pkt).unwrap()));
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

        assert!(state.handle_open_target(OpenTarget::Crafting, "crafting", &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_CRAFT_INC.into()), &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_CRAFT_CONFIRM.into()), &mut ctx));

        assert!(state.handle_open_target(OpenTarget::Crafting, "gather", &mut ctx));
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_CRAFT_GATHER_START.into()),
            &mut ctx
        ));

        assert!(state.handle_open_target(OpenTarget::Crafting, "bagua", &mut ctx));
        state.set_bagua_compose_args([11, 22, 33, 44]);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_CRAFT_CONFIRM.into()), &mut ctx));

        assert!(state.handle_open_target(OpenTarget::Crafting, "swordcollector", &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_CRAFT_CONFIRM.into()), &mut ctx));

        assert!(state.handle_open_target(OpenTarget::Crafting, "siling", &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_CRAFT_CONFIRM.into()), &mut ctx));

        let sent = ctx.session.drain_outbound_packets();
        assert_eq!(sent.len(), 6);
        assert_eq!(
            sent[0],
            ClientPacket::ItemCompose(C2sItemCompose {
                param_lo: 1,
                param_hi: 2
            })
        );
        assert_eq!(
            sent[1],
            ClientPacket::Notify(C2sNotifyEnvelope::standard(0x26, 1))
        );
        assert_eq!(
            sent[2],
            ClientPacket::CatchLifeSkill(C2sCatchLifeSkill::catch(1))
        );
        match &sent[3] {
            ClientPacket::BaGuaSuit(pkt) => match pkt.as_ref() {
                C2sBaGuaSuit::Sub2 {
                    reserved_02,
                    params,
                    reserved_16,
                    item_ids,
                } => {
                    assert_eq!(*reserved_02, 0);
                    assert_eq!(*params, [11, 22, 33, 44]);
                    assert_eq!(*reserved_16, 0);
                    assert_eq!(item_ids[0], 501);
                }
                other => panic!("expected BaGuaSuit::Sub2, got {other:?}"),
            },
            other => panic!("expected BaGuaSuit, got {other:?}"),
        }
        assert_eq!(
            sent[4],
            ClientPacket::SwordCollectorUpgrade(C2sSwordCollectorUpgrade)
        );
        assert_eq!(
            sent[5],
            ClientPacket::ComposeSilingMountBegin(C2sComposeSilingMountBegin)
        );
    }

    #[test]
    fn bagua_compose_rejects_empty_items_and_forwards_typed_params() {
        let vfs = craft_fixture_vfs();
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
        state.set_bagua_compose_args([7, 8, 9, 10]);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_CRAFT_CONFIRM.into()), &mut ctx));
        assert!(ctx.session.drain_outbound_packets().is_empty());
        assert_eq!(
            state.status_banner.as_deref(),
            Some("Select Bagua compose items first")
        );

        let mut d = ProtocolDispatcher::new();
        let pkt = ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            501,
            0,
            0,
            1,
            1,
            0,
            ItemGridCoord::new(ROOM_ENHANCE, 0, 0),
        )));
        assert!(ctx.session.feed_network_frame(&d.encode_s2c(&pkt).unwrap()));
        let _ = ctx.session.drain_outbound_packets();

        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_CRAFT_CONFIRM.into()), &mut ctx));
        let sent = ctx.session.drain_outbound_packets();
        assert_eq!(sent.len(), 1);
        match &sent[0] {
            ClientPacket::BaGuaSuit(pkt) => match pkt.as_ref() {
                C2sBaGuaSuit::Sub2 {
                    params, item_ids, ..
                } => {
                    assert_eq!(*params, [7, 8, 9, 10]);
                    assert_eq!(item_ids[0], 501);
                }
                other => panic!("expected BaGuaSuit::Sub2, got {other:?}"),
            },
            other => panic!("expected BaGuaSuit, got {other:?}"),
        }
    }

    #[test]
    fn new_gather_lifecycle_ticks_progress_and_resets_on_stop_or_close() {
        fn gather_button_hidden(shell: &DawnUiShell, name: &str) -> bool {
            let screen = shell
                .screens()
                .iter()
                .find(|s| matches!(s.hash, LEGACY_NEW_GATHER_HASH | NEW_GATHER_PANEL_HASH))
                .expect("NewGather screen open");
            let id = screen.tree.find(name).expect("gather button");
            screen
                .tree
                .widget(id)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN)
        }

        let mut catalog = CraftCatalog::default();
        catalog.gather_skills.insert(
            3,
            GatherSkillDef {
                id: 3,
                name: String::new(),
                action: String::new(),
                item_exp: 0,
                height_change: 0,
                time_ticks: 2,
                belong: 0,
                left_stuff: String::new(),
                icon: String::new(),
                gather_list_file: String::new(),
                drop_rate_file: String::new(),
                exp_setting_file: String::new(),
                desc: String::new(),
            },
        );
        let mut state = CraftingUiState {
            catalog: Some(catalog),
            selected_gather_skill_id: 3,
            ..CraftingUiState::default()
        };
        let mut session = GameSession::new(WorldSimulation::new(craft_fixture_vfs()).expect("sim"));
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: None,
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };
        let metrics = jx2_ui::widgets::FixedMetrics { per_char: 7 };

        assert!(state.handle_open_target(OpenTarget::Crafting, "gather", &mut ctx));
        assert!(!gather_button_hidden(ctx.shell, "BtnStartGather"));
        assert!(gather_button_hidden(ctx.shell, "BtnStopGather"));

        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_CRAFT_GATHER_START.into()),
            &mut ctx
        ));
        assert!(state.gathering_active);
        assert_eq!(state.progress_total_ticks, 2);
        assert!(gather_button_hidden(ctx.shell, "BtnStartGather"));
        assert!(!gather_button_hidden(ctx.shell, "BtnStopGather"));
        assert_eq!(
            ctx.session.drain_outbound_packets(),
            vec![
                ClientPacket::Notify(C2sNotifyEnvelope::standard(0x26, 1)),
                ClientPacket::CatchLifeSkill(C2sCatchLifeSkill::catch(3)),
            ]
        );

        state.tick(&mut ctx, &metrics);
        assert_eq!(state.progress_ticks, 1);
        assert!(state.gathering_active);

        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_CRAFT_GATHER_STOP.into()),
            &mut ctx
        ));
        assert!(!state.gathering_active);
        assert_eq!(state.progress_ticks, 0);
        assert_eq!(state.progress_total_ticks, 0);
        assert!(!gather_button_hidden(ctx.shell, "BtnStartGather"));
        assert!(gather_button_hidden(ctx.shell, "BtnStopGather"));
        assert!(ctx.session.drain_outbound_packets().is_empty());

        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_CRAFT_GATHER_START.into()),
            &mut ctx
        ));
        let _ = ctx.session.drain_outbound_packets();
        state.tick(&mut ctx, &metrics);
        state.tick(&mut ctx, &metrics);
        assert!(!state.gathering_active);
        assert!(!gather_button_hidden(ctx.shell, "BtnStartGather"));

        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_CRAFT_GATHER_START.into()),
            &mut ctx
        ));
        let _ = ctx.session.drain_outbound_packets();
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_CRAFT_CANCEL.into()), &mut ctx));
        assert!(!state.gathering_active);
        assert_eq!(state.progress_total_ticks, 0);
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| matches!(s.hash, LEGACY_NEW_GATHER_HASH | NEW_GATHER_PANEL_HASH)));
        assert!(ctx.session.drain_outbound_packets().is_empty());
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

        assert!(CraftingUiState::is_own_screen_hash(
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

    #[test]
    fn crafting_real_pak_widgets_bind_live_state_without_synthetic_overlays() {
        let client_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
        let data_dir = client_path.join("data");
        if !data_dir.is_dir() {
            return;
        }
        let paks: Vec<PakArchive> = ["update_c.pak", "ui.pak", "shiina.pak"]
            .iter()
            .filter_map(|name| PakArchive::open(data_dir.join(name)).ok())
            .collect();
        for hash in [
            LEGACY_COMPOSE_ITEM_HASH,
            LEGACY_NEW_GATHER_HASH,
            LEGACY_SWORD_COLLECTOR_HASH,
            LEGACY_COMPOSE_MOUNT_HASH,
            LEGACY_BAGUA_COMPOSE_ENH_HASH,
        ] {
            assert!(
                paks.iter().any(|pak| pak.contains_hash(hash)),
                "shipped PAK must contain crafting hash {hash:#010x}"
            );
        }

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
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("sim");
        let mut session = GameSession::new(sim);
        session
            .configure_items(&vfs, &default_profile_rooms(), &[])
            .expect("configure items");

        let mut state = CraftingUiState::default();
        let mut docs = Vec::new();
        state.load_layouts(&paks, &mut docs);
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let metrics = jx2_ui::widgets::FixedMetrics { per_char: 7 };
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: Some(&vfs),
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };

        // BaguaCompose must open LEGACY_BAGUA_COMPOSE_ENH_HASH, never the synthetic fallback.
        assert!(state.handle_open_target(OpenTarget::Crafting, "bagua", &mut ctx));
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_BAGUA_COMPOSE_ENH_HASH));
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == BAGUA_COMPOSE_PANEL_HASH));

        let all_six = [
            LEGACY_COMPOSE_ITEM_HASH,
            LEGACY_NEW_GATHER_HASH,
            LEGACY_SWORD_COLLECTOR_HASH,
            LEGACY_COMPOSE_MOUNT_HASH,
            LEGACY_BAGUA_COMPOSE_ENH_HASH,
        ];
        for hash in all_six {
            let doc = ctx
                .shell
                .loader()
                .by_hash(hash)
                .unwrap_or_else(|| panic!("PAK layout {hash:#010x} loaded into shell"));
            let root_idx = doc.root.expect("doc.root resolved");
            assert!(doc.sections.len() > 1, "{hash:#010x} has non-root widgets");
            assert_eq!(doc.sections[root_idx].parent_index, None);
        }

        assert!(state.handle_open_target(OpenTarget::Crafting, "crafting", &mut ctx));
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_COMPOSE_ITEM_HASH));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_CRAFT_CONFIRM.into()), &mut ctx));
        assert!(state.compose_progress().is_some());
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == COMPOSE_PROGRESS_PANEL_HASH));
        // Return idle to ComposeItem with progress finished so CancelCompose is idle-hidden.
        state.progress_ticks = 0;
        state.progress_total_ticks = 0;
        assert!(state.compose_progress().is_none());
        state.sync_craft_widgets(ctx.shell, ctx.session);
        state.tick(&mut ctx, &metrics);

        // Verify ComposeItem before opening other screens closes it.
        {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_COMPOSE_ITEM_HASH)
                .expect("ComposeItem open");
            assert!(screen.tree.root().is_some());
            assert!(screen.tree.find("BtnReduce").is_some());
            for name in ["BtnReduce", "BtnIncrease", "BtnBuildAll"] {
                let id = screen.tree.find(name).unwrap();
                assert!(!screen
                    .tree
                    .widget(id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::DISABLED));
            }
            let cancel_id = screen.tree.find("CancelCompose").unwrap();
            assert!(screen
                .tree
                .widget(cancel_id)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN));
            let list_id = screen
                .tree
                .find("ListRecipe_List")
                .expect("ListRecipe_List");
            let container_id = screen.tree.find("ListRecipe").expect("ListRecipe");
            let list_w = screen.tree.widget(list_id).unwrap();
            assert_eq!(list_w.class, WndClass::WndList);
            assert_eq!(list_w.parent, Some(container_id));
            assert!(screen.tree.list_model(list_id).is_some());
            let product_box = screen
                .tree
                .widget(screen.tree.find("objProduct").unwrap())
                .unwrap();
            assert_eq!(product_box.class, WndClass::WndObjectBox);
            let real = jx2_ui::render::build_draw_list_at(&screen.tree, 0);
            assert!(
                real.texts().count() > 0,
                "WndText/WndList emit real text items"
            );
        }

        let screen = &ctx.shell.screens()[0];
        let list_id = screen.tree.find("ListRecipe_List").unwrap();
        let page = screen.tree.list_model(list_id).unwrap().scroll.page as usize;
        let catalog = state.catalog().unwrap();
        let skill_id = catalog
            .compose_skills
            .keys()
            .copied()
            .filter_map(|id| u8::try_from(id).ok())
            .filter(|&id| catalog.recipes_for_skill(u32::from(id)).len() > page)
            .min()
            .expect("compose skill with more than one page of recipes");
        let mut dispatcher = ProtocolDispatcher::new();
        for recipe in catalog
            .recipes_for_skill(u32::from(skill_id))
            .into_iter()
            .take(page + 1)
        {
            let packet = ServerPacket::LifeSkillRecipeAdd(S2cLifeSkillRecipeAdd::new(recipe.id));
            let bytes = dispatcher.encode_s2c(&packet).unwrap();
            assert!(ctx.session.feed_network_frame(&bytes));
        }
        let open = LiveSkillRecipeOpen {
            widget_name: "TabPage_1_btnBaseSkill1".into(),
            target_screen: "crafting",
            skill_type: Some(1),
            skill_id: Some(skill_id),
            level: Some(1),
        };
        assert!(state.open_live_skill_recipe(&open, &mut ctx));
        let screen = &ctx.shell.screens()[0];
        let list_id = screen.tree.find("ListRecipe_List").unwrap();
        let bar_id = screen.tree.find("ListRecipe_Scroll").unwrap();
        let model = screen.tree.list_model(list_id).unwrap();
        assert_eq!(model.items.len(), page + 1);
        assert_eq!(model.selected, Some(0));
        assert_eq!(model.scroll.pos, 0);

        for (name, script, expected, time) in [
            ("BtnScrollDown", SCRIPT_CRAFT_SCROLL_DOWN, 1, 101),
            ("BtnScrollUp", SCRIPT_CRAFT_SCROLL_UP, 0, 103),
        ] {
            let tree = &ctx.shell.screens()[0].tree;
            let pos = tree
                .widget(tree.find(name).unwrap())
                .unwrap()
                .absolute
                .center();
            let button = MouseButton::Left;
            ctx.shell.handle(&UiEvent::MouseDown { pos, button }, time);
            let result = ctx
                .shell
                .handle(&UiEvent::MouseUp { pos, button }, time + 1);
            let action = result
                .actions
                .iter()
                .find(|action| matches!(action, UiAction::RunScript(value) if value == script))
                .unwrap_or_else(|| panic!("{name} must emit {script}"));
            assert!(state.handle_ui_action(action, &mut ctx));
            let screen = &ctx.shell.screens()[0];
            let model = screen.tree.list_model(list_id).unwrap();
            assert_eq!(model.scroll.pos, expected);
            assert_eq!(screen.scrolls().model(bar_id).unwrap().pos, expected);

            state.tick(&mut ctx, &metrics);
            let screen = &ctx.shell.screens()[0];
            let model = screen.tree.list_model(list_id).unwrap();
            assert_eq!(model.selected, Some(0));
            assert_eq!(model.scroll.pos, expected);
            assert_eq!(screen.scrolls().model(bar_id).unwrap().pos, expected);
        }

        for (target, hash) in [
            ("gather", LEGACY_NEW_GATHER_HASH),
            ("swordcollector", LEGACY_SWORD_COLLECTOR_HASH),
            ("siling", LEGACY_COMPOSE_MOUNT_HASH),
            ("bagua", LEGACY_BAGUA_COMPOSE_ENH_HASH),
        ] {
            assert!(state.handle_open_target(OpenTarget::Crafting, target, &mut ctx));
            state.tick(&mut ctx, &metrics);
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == hash)
                .unwrap_or_else(|| panic!("screen {hash:#010x} must open via {target}"));
            let root_id = screen.tree.root().expect("valid root");
            let root_w = screen.tree.widget(root_id).unwrap();
            assert!(root_w.absolute.width > 0 && root_w.absolute.height > 0);

            for cfg in [
                "CommonString",
                "ClewInfoPos",
                "Sound",
                "SizeText",
                "InfoText",
                "InfoMsg",
                "ImgStuffPath",
            ] {
                if let Some(id) = screen.tree.find(cfg) {
                    assert!(
                        screen
                            .tree
                            .widget(id)
                            .unwrap()
                            .flags
                            .contains(WidgetFlags::HIDDEN),
                        "config section {cfg} must be hidden on {hash:#010x}"
                    );
                }
            }

            match hash {
                LEGACY_NEW_GATHER_HASH => {
                    let list_id = screen.tree.find("ListRecipe_List").unwrap();
                    let container_id = screen.tree.find("ListRecipe").unwrap();
                    assert_eq!(
                        screen.tree.widget(list_id).unwrap().parent,
                        Some(container_id)
                    );
                    assert_eq!(
                        screen.tree.widget(list_id).unwrap().class,
                        WndClass::WndList
                    );
                    assert!(screen.tree.list_model(list_id).is_some());
                    let start_id = screen.tree.find("BtnStartGather").unwrap();
                    let stop_id = screen.tree.find("BtnStopGather").unwrap();
                    assert!(!screen
                        .tree
                        .widget(start_id)
                        .unwrap()
                        .flags
                        .contains(WidgetFlags::HIDDEN));
                    assert!(screen
                        .tree
                        .widget(stop_id)
                        .unwrap()
                        .flags
                        .contains(WidgetFlags::HIDDEN));
                }
                LEGACY_SWORD_COLLECTOR_HASH => {
                    let lbl = screen.tree.find("txtEquipmentTitle").unwrap();
                    assert_eq!(screen.tree.widget(lbl).unwrap().class, WndClass::WndText);
                    assert_ne!(
                        screen
                            .tree
                            .widget(lbl)
                            .unwrap()
                            .props
                            .get_text("$Text")
                            .as_deref(),
                        Some("")
                    );
                    assert_eq!(
                        screen
                            .tree
                            .widget(screen.tree.find("BaguaItemBox").unwrap())
                            .unwrap()
                            .class,
                        WndClass::WndObjectBox
                    );
                }
                LEGACY_COMPOSE_MOUNT_HASH => {
                    let lbl = screen.tree.find("txtBaseItemTitle").unwrap();
                    assert_eq!(screen.tree.widget(lbl).unwrap().class, WndClass::WndText);
                    assert_eq!(
                        screen
                            .tree
                            .widget(screen.tree.find("BaseItemBox").unwrap())
                            .unwrap()
                            .class,
                        WndClass::WndObjectBox
                    );
                }
                LEGACY_BAGUA_COMPOSE_ENH_HASH => {
                    let item_lbl = screen.tree.find("txtItemName").unwrap();
                    assert_eq!(
                        screen.tree.widget(item_lbl).unwrap().class,
                        WndClass::WndText
                    );
                    assert_eq!(
                        screen
                            .tree
                            .widget(screen.tree.find("ObjStuff").unwrap())
                            .unwrap()
                            .class,
                        WndClass::WndObjectBox
                    );
                    let cancel_id = screen.tree.find("BtnCancelCompose").unwrap();
                    assert!(screen
                        .tree
                        .widget(cancel_id)
                        .unwrap()
                        .flags
                        .contains(WidgetFlags::HIDDEN));
                    let desc_list = screen.tree.find("DescriptionList").unwrap();
                    assert_eq!(
                        screen.tree.widget(desc_list).unwrap().class,
                        WndClass::WndList
                    );
                    assert!(screen.tree.list_model(desc_list).is_some());
                }
                _ => unreachable!(),
            }

            let shell_draw = ctx.shell.draw_list(0);
            assert!(shell_draw.texts().count() > 0);
            let real = jx2_ui::render::build_draw_list_at(&screen.tree, 0);
            assert!(
                real.texts().count() > 0,
                "{hash:#010x} emits real WndText/WndList items"
            );

            if hash == LEGACY_NEW_GATHER_HASH {
                assert!(state.handle_ui_action(
                    &UiAction::RunScript(SCRIPT_CRAFT_GATHER_START.into()),
                    &mut ctx,
                ));
                let screen = ctx
                    .shell
                    .screens()
                    .iter()
                    .find(|s| s.hash == LEGACY_NEW_GATHER_HASH)
                    .unwrap();
                let start_id = screen.tree.find("BtnStartGather").unwrap();
                let stop_id = screen.tree.find("BtnStopGather").unwrap();
                assert!(screen
                    .tree
                    .widget(start_id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::HIDDEN));
                assert!(!screen
                    .tree
                    .widget(stop_id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::HIDDEN));
            }
        }
    }
}
