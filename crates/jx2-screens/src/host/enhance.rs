//! Item enhancement, stone/stuff epuration, beset, lingshi, and equip-recycle UI state (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use jx2_item::{
    EnhanceActionMode, EnhanceCatalog, EquipEnhanceKind, EquipFeedCatalog, EquipRecycleTable,
    ItemKey, ItemPermissionContext, ItemRuleTables, ROOM_BAG, ROOM_ENHANCE,
};
use jx2_protocol::{
    C2sBaGuaSuit, C2sCleanEnhance2Room, C2sItemBeset, C2sItemEnhance2, C2sLingShiCompose,
    C2sNotify, C2sNotifyBig, C2sNotifyEnvelope, C2sStoneEpurate, C2sStuffEpurate, S2cOpenUiSync,
};
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    build_item_tooltip_lines, list_spec, parse_layout, DawnUiShell, DrawItem, DrawList,
    ItemTooltipInput, LayoutDoc, ListModel, OpenScreen, PointI, RawValue, RectI, ShellResult,
    TooltipLine, UiAction, UiTextCmd, WidgetFlags, WndClass,
};
use jx2_vfs::{PakArchive, VirtualFileSystem};

use crate::host::trade::{set_text_prop, set_widget_visible};
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::{reparent_unlinked_to_root, set_widget_button, strip_missing_sprites};
use crate::script_bridge::OpenTarget;
use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::{GameSession, GameSessionParityExt};

pub const LEGACY_ENHANCE_ITEM_HASH: u32 = 0x7148_31e1; // \ui\第三版\物品强化.ini
pub const LEGACY_ENHANCE_ITEM2_HASH: u32 = 0x45e0_ac01; // \ui\第三版\物品强化2.ini
pub const LEGACY_BESET_ITEM_HASH: u32 = 0xd062_61fd; // \ui\第三版\灵石镶嵌.ini
pub const LEGACY_BAGUA_COMPOSE_ENH_HASH: u32 = 0x14f2_0c20; // \ui\第三版\八卦-合成.ini
pub const LEGACY_EQUIP_RECYCLE_HASH: u32 = 0x879f_478f; // \ui\第三版\装备拆解.ini
pub const LEGACY_EPURATE_STONE_HASH: u32 = 0x8505_556f; // \ui\第三版\玄秘提取.ini
pub const LEGACY_COMPOSE_LINGSHI_HASH: u32 = 0x5306_c99a; // \ui\第三版\灵石合成.ini
pub const LEGACY_COMMON_ENHANCE_HASH: u32 = 0xaee1_f46d; // \ui\第三版\通用强化界面.ini
pub const LEGACY_EQUIP_EVOLUTION_HASH: u32 = 0xb9cd_b1a2; // \ui\第三版\装备进化界面.ini
/// Shipped `ui.pak` layout `\ui\第三版\八卦-打散.ini` (`S2cOpenUiSync::UI_ID_BAGUA_DISPERSE` `0x09`).
pub const LEGACY_BAGUA_DISPERSE_HASH: u32 = 0x5509_f337;
/// Shipped `ui.pak` layout `\ui\第三版\LuckyEnhanceEquipment.ini` (`S2cOpenUiSync::UI_ID_LUCKY_ENHANCE` `0x0b`).
pub const LEGACY_LUCKY_ENHANCE_HASH: u32 = 0x002f_184f;
/// Shipped `ui.pak` layout `\ui\第三版\磨刀石.ini` (`S2cOpenUiSync::UI_ID_KNIFE_STONE` `0x14`).
pub const LEGACY_KNIFE_STONE_HASH: u32 = 0x6f9e_6999;

pub(crate) const ENHANCE_ITEM_PANEL_HASH: u32 = 0x4A58_3601;
pub(crate) const ENHANCE_ITEM2_PANEL_HASH: u32 = 0x4A58_3602;
pub(crate) const BESET_ITEM_PANEL_HASH: u32 = 0x4A58_3603;
pub(crate) const EQUIP_RECYCLE_PANEL_HASH: u32 = 0x4A58_3604;
pub(crate) const EPURATE_PANEL_HASH: u32 = 0x4A58_3606;
pub(crate) const COMPOSE_LINGSHI_PANEL_HASH: u32 = 0x4A58_3607;

const SCRIPT_ENH_CONFIRM: &str = "__jx2_enh_confirm()";
const SCRIPT_ENH_CANCEL: &str = "__jx2_enh_cancel()";
const SCRIPT_ENH_MODE_NEXT: &str = "__jx2_enh_mode_next()";
const SCRIPT_ENH_ITEM_NEXT: &str = "__jx2_enh_item_next()";
const SCRIPT_ENH_STONE_NEXT: &str = "__jx2_enh_stone_next()";
const SCRIPT_ENH_SOCKET_NEXT: &str = "__jx2_enh_socket_next()";

const ENHANCE_ITEM_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=210\nTop=60\nWidth=380\nHeight=320\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=260\nHeight=22\nFont=14\nColor=255,232,160\n$Text=ENHANCE ITEM\n\
[BtnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=310\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[Confirm]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=280\nWidth=104\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Enhance\n\
[Cancel]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=260\nTop=280\nWidth=104\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Cancel\n";

const ENHANCE_ITEM2_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=210\nTop=60\nWidth=380\nHeight=320\n\
[txtTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=260\nHeight=22\nFont=14\nColor=255,232,160\n$Text=ENHANCE ITEM 2\n\
[btnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=310\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[btnStart]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=280\nWidth=104\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Start\n\
[btnCancel]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=260\nTop=280\nWidth=104\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Clean\n";

const BESET_ITEM_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=210\nTop=60\nWidth=380\nHeight=320\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=260\nHeight=22\nFont=14\nColor=255,232,160\n$Text=BESET GEM / LINGSHI\n\
[BtnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=310\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[BtnStone]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=244\nWidth=104\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next Stone\n\
[BtnSocket]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=132\nTop=244\nWidth=104\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next Socket\n\
[Confirm]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=280\nWidth=104\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Beset\n\
[Cancel]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=260\nTop=280\nWidth=104\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Cancel\n";

const EQUIP_RECYCLE_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=210\nTop=60\nWidth=380\nHeight=320\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=260\nHeight=22\nFont=14\nColor=255,232,160\n$Text=EQUIP RECYCLE\n\
[BtnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=310\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[Confirm]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=280\nWidth=104\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Recycle\n\
[Cancel]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=260\nTop=280\nWidth=104\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Cancel\n";

const EPURATE_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=210\nTop=60\nWidth=380\nHeight=320\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=260\nHeight=22\nFont=14\nColor=255,232,160\n$Text=EPURATE STONE / STUFF\n\
[BtnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=310\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[BtnStone]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=244\nWidth=120\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next Material\n\
[Confirm]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=280\nWidth=104\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Epurate\n\
[Cancel]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=260\nTop=280\nWidth=104\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Cancel\n";

const COMPOSE_LINGSHI_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=210\nTop=60\nWidth=380\nHeight=320\n\
[txtTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=260\nHeight=22\nFont=14\nColor=255,232,160\n$Text=LINGSHI COMPOSE\n\
[Exit]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=310\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[Confirm]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=280\nWidth=104\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Compose\n\
[CancelCompose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=260\nTop=280\nWidth=104\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Cancel\n";

const ENHANCE_MODES: [EnhanceActionMode; 7] = [
    EnhanceActionMode::NormalEnhance,
    EnhanceActionMode::Mode1,
    EnhanceActionMode::Mode2,
    EnhanceActionMode::Mode3,
    EnhanceActionMode::Neg1,
    EnhanceActionMode::Neg3,
    EnhanceActionMode::Neg4,
];

const ENHANCE_ITEM2_TYPES: [u8; 9] = [1, 0, 0xc8, 0xc9, 0xca, 0xcb, 0xcc, 0xcd, 0xce];
const COMMON_ENHANCE_TYPES: [u32; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 0x64, 0x65];

// See docs/evidence/enhance-bagua-gem-equipfeed-parity.md for the server's type ranges.
fn is_valid_enhance_item2_type(enhance_type: u8) -> bool {
    enhance_type <= 0x7f || (0xc8..=0xce).contains(&enhance_type)
}

fn is_valid_common_enhance_type(enhance_type: u32) -> bool {
    matches!(enhance_type, 0..=0x0d | 0x64..=0x65)
}

// The server sign-extends these wire bytes. See docs/evidence/enhance-bagua-gem-equipfeed-parity.md.
fn encode_stuff_epurate([param1, param2, param3]: [i8; 3]) -> C2sStuffEpurate {
    C2sStuffEpurate {
        param1: param1 as u8,
        param2: param2 as u8,
        param3: param3 as u8,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActiveEnhanceScreen {
    EnhanceItem,
    EnhanceItem2,
    BesetItem,
    EquipRecycle,
    EpurateStone,
    EpurateStuff,
    ComposeLingShi,
    BaguaCompose,
    CommonEnhance,
    EquipEvolution,
    BaguaDisperse,
    LuckyEnhance,
    KnifeStone,
}

#[derive(Debug)]
pub(crate) struct EnhanceUiState {
    catalog: Option<EnhanceCatalog>,
    recycle_table: Option<EquipRecycleTable>,
    equip_feed_catalog: Option<EquipFeedCatalog>,
    item_rule_tables: Option<ItemRuleTables>,
    active_screen: Option<ActiveEnhanceScreen>,
    selected_item_id: Option<u32>,
    enhance_mode_idx: usize,
    enhance_item2_type: u8,
    stuff_epurate_params: [i8; 3],
    common_enhance_type: u32,
    common_enhance_param: u32,
    beset_socket: u8,
    beset_stone_id: u32,
    secondary_item_ids: [u32; 2],
    status_banner: Option<String>,
}

impl Default for EnhanceUiState {
    fn default() -> Self {
        Self {
            catalog: None,
            recycle_table: None,
            equip_feed_catalog: None,
            item_rule_tables: None,
            active_screen: None,
            selected_item_id: None,
            enhance_mode_idx: 0,
            enhance_item2_type: 1,
            stuff_epurate_params: [1, 0, 0],
            common_enhance_type: 0,
            common_enhance_param: 0,
            beset_socket: 1,
            beset_stone_id: 0,
            secondary_item_ids: [0; 2],
            status_banner: None,
        }
    }
}

impl EnhanceUiState {
    fn ensure_tables_loaded(&mut self, vfs: Option<&Arc<VirtualFileSystem>>) {
        let Some(vfs) = vfs else {
            return;
        };
        if self.catalog.is_none() {
            match EnhanceCatalog::from_vfs(vfs) {
                Ok(cat) => self.catalog = Some(cat),
                Err(err) => {
                    self.status_banner = Some(format!("Enhance config error: {err}"));
                }
            }
        }
        if self.recycle_table.is_none() {
            if let Ok(tbl) = EquipRecycleTable::from_vfs(vfs) {
                self.recycle_table = Some(tbl);
            }
        }
        if self.equip_feed_catalog.is_none() {
            if let Ok(feed) = EquipFeedCatalog::from_vfs(vfs) {
                self.equip_feed_catalog = Some(feed);
            }
        }
        if self.item_rule_tables.is_none() {
            if let Ok(rules) = ItemRuleTables::from_vfs(vfs) {
                self.item_rule_tables = Some(rules);
            }
        }
    }

    pub(crate) fn build_catalog_preview(
        &self,
        screen: ActiveEnhanceScreen,
        key: ItemKey,
        enhance_level: u8,
    ) -> String {
        let catalog = self.catalog.as_ref();
        let feed = self.equip_feed_catalog.as_ref();
        let rules = self.item_rule_tables.as_ref();
        let (genre, detail, particular) =
            (key.genre.into(), key.detail.into(), key.particular.into());
        let sample_suit = || {
            catalog
                .and_then(|catalog| {
                    let suit_id = catalog.ba_gua_suits.keys().next()?;
                    catalog.suit_name(*suit_id)
                })
                .unwrap_or("-")
        };
        match screen {
            ActiveEnhanceScreen::EnhanceItem => {
                let next = enhance_level.saturating_add(1);
                let step = EquipEnhanceKind::for_item_key(key)
                    .and_then(|kind| catalog?.enhance_step_by_kind(kind, next));
                match step {
                    Some(step) => format!(
                        "Next +{}: fee {} copper, odd {}",
                        step.level, step.need_fee_copper, step.success_odd_1
                    ),
                    None => format!("Enhance +{next}"),
                }
            }
            ActiveEnhanceScreen::EnhanceItem2 | ActiveEnhanceScreen::LuckyEnhance => format!(
                "LuckyEnhance rows: {}, weapon effects: {}",
                catalog.map_or(0, |catalog| catalog.lucky_enhance.len()),
                catalog.map_or(0, |catalog| catalog.weapon_effects.len())
            ),
            ActiveEnhanceScreen::BesetItem => format!(
                "Beset gem={}, LingShi attrs: {}, suit: {}",
                catalog
                    .and_then(|catalog| catalog.gem_by_key(key))
                    .is_some(),
                catalog.map_or(0, |catalog| catalog.lingshi_attrs.len()),
                sample_suit()
            ),
            ActiveEnhanceScreen::EquipRecycle => {
                let rows = rules.map_or(&[][..], ItemRuleTables::itemvalue);
                let value = rows.iter().find(|row| {
                    (row.genre, row.detail, row.particular) == (genre, detail, particular)
                });
                let total = rows.len();
                match value {
                    Some(row) => {
                        format!("Value: {}..{} (rules: {total})", row.value, row.value_max)
                    }
                    None => format!("Recycle rules: {total}"),
                }
            }
            ActiveEnhanceScreen::EpurateStone | ActiveEnhanceScreen::EpurateStuff => format!(
                "Epurate odds: {}, types: {}",
                catalog.map_or(0, |catalog| catalog.epurate_odds.len()),
                catalog.map_or(0, |catalog| catalog.epurate_types.len())
            ),
            ActiveEnhanceScreen::KnifeStone => {
                let row = rules.and_then(|rules| {
                    let rows = rules.item_knife_stone();
                    rows.iter()
                        .find(|row| row.enhance_level == i32::from(enhance_level))
                        .or_else(|| rows.first())
                });
                match row {
                    Some(row) => format!(
                        "KnifeStone +{} need={} fee={}",
                        row.enhance_level, row.need_item_num, row.need_money
                    ),
                    None => "KnifeStone: no rule row".to_owned(),
                }
            }
            ActiveEnhanceScreen::ComposeLingShi => format!(
                "LingShi attrs: {}, limits: {}",
                catalog.map_or(0, |catalog| catalog.lingshi_attrs.len()),
                catalog.map_or(0, |catalog| catalog.stonelim.len())
            ),
            ActiveEnhanceScreen::BaguaCompose | ActiveEnhanceScreen::BaguaDisperse => {
                let (compose_rate, depose_rate) = rules
                    .and_then(ItemRuleTables::item_setting)
                    .map_or((0, 0), |setting| {
                        (setting.bagua_compose_rate, setting.bagua_depose_rate)
                    });
                format!(
                    "Bagua suits: {} ({}), scatter: {}, rates: {compose_rate}/{depose_rate}",
                    catalog.map_or(0, |catalog| catalog.ba_gua_suits.len()),
                    sample_suit(),
                    catalog.map_or(0, |catalog| catalog.ba_gua_scatter.len())
                )
            }
            ActiveEnhanceScreen::CommonEnhance => format!(
                "CommonEnhance gems: {}, feed: {}",
                catalog.map_or(0, |catalog| catalog.common_enhance_gem.len()),
                feed.map_or(0, |feed| feed.common_enhance_ef_feed().len())
            ),
            ActiveEnhanceScreen::EquipEvolution => {
                let rows = feed.map_or(&[][..], EquipFeedCatalog::equip_evolution);
                let evolution = rows.iter().find(|row| {
                    let item = row.main_item;
                    (item.genre, item.detail, item.particular) == (genre, detail, particular)
                });
                match evolution {
                    Some(row) => format!(
                        "Evolution: {} (fee={})",
                        row.name,
                        row.need_money.unwrap_or(0)
                    ),
                    None => format!(
                        "Evolution rows: {}, grow: {}",
                        rows.len(),
                        feed.map_or(0, |feed| feed.grow().len())
                    ),
                }
            }
        }
    }

    pub(crate) fn build_selected_item_tooltip(&self, session: &GameSession) -> Vec<TooltipLine> {
        let Some(instance) = self
            .selected_item_id
            .and_then(|id| session.inventory()?.item(id))
            .map(|placed| &placed.item)
        else {
            return Vec::new();
        };
        let key = instance.key;
        let item_catalog = session.item_catalog();
        let player = session.local_equip_context();
        let skill_lookup = |skill_id| session.skill_display_name(skill_id);
        let permission_ctx = ItemPermissionContext::from_item_with_recycle_table(
            instance,
            self.recycle_table.as_ref(),
        );
        build_item_tooltip_lines(&ItemTooltipInput {
            key,
            template: item_catalog.and_then(|catalog| catalog.get(key)),
            instance: Some(instance),
            equipped: false,
            tables: None,
            item_catalog,
            book_appendices: session.book_appendix_catalog(),
            player: player.as_ref(),
            permission_ctx: Some(permission_ctx),
            skill_name: Some(&skill_lookup),
            panel_price: None,
            book_affinity_bonus: None,
            enhance_catalog: self.catalog.as_ref(),
        })
    }

    pub(crate) fn selected_mode(&self) -> EnhanceActionMode {
        ENHANCE_MODES[self.enhance_mode_idx % ENHANCE_MODES.len()]
    }

    fn preferred_hashes_for(screen: ActiveEnhanceScreen) -> (u32, u32) {
        match screen {
            ActiveEnhanceScreen::EnhanceItem => (LEGACY_ENHANCE_ITEM_HASH, ENHANCE_ITEM_PANEL_HASH),
            ActiveEnhanceScreen::EnhanceItem2 => {
                (LEGACY_ENHANCE_ITEM2_HASH, ENHANCE_ITEM2_PANEL_HASH)
            }
            ActiveEnhanceScreen::BesetItem => (LEGACY_BESET_ITEM_HASH, BESET_ITEM_PANEL_HASH),
            ActiveEnhanceScreen::EquipRecycle => {
                (LEGACY_EQUIP_RECYCLE_HASH, EQUIP_RECYCLE_PANEL_HASH)
            }
            ActiveEnhanceScreen::EpurateStone | ActiveEnhanceScreen::EpurateStuff => {
                (LEGACY_EPURATE_STONE_HASH, EPURATE_PANEL_HASH)
            }
            ActiveEnhanceScreen::ComposeLingShi => {
                (LEGACY_COMPOSE_LINGSHI_HASH, COMPOSE_LINGSHI_PANEL_HASH)
            }
            ActiveEnhanceScreen::BaguaCompose => {
                (LEGACY_BAGUA_COMPOSE_ENH_HASH, ENHANCE_ITEM_PANEL_HASH)
            }
            ActiveEnhanceScreen::CommonEnhance => {
                (LEGACY_COMMON_ENHANCE_HASH, ENHANCE_ITEM_PANEL_HASH)
            }
            ActiveEnhanceScreen::EquipEvolution => {
                (LEGACY_EQUIP_EVOLUTION_HASH, ENHANCE_ITEM_PANEL_HASH)
            }
            ActiveEnhanceScreen::BaguaDisperse => {
                (LEGACY_BAGUA_DISPERSE_HASH, ENHANCE_ITEM_PANEL_HASH)
            }
            ActiveEnhanceScreen::LuckyEnhance => {
                (LEGACY_LUCKY_ENHANCE_HASH, ENHANCE_ITEM2_PANEL_HASH)
            }
            ActiveEnhanceScreen::KnifeStone => (LEGACY_KNIFE_STONE_HASH, EPURATE_PANEL_HASH),
        }
    }

    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(
            hash,
            LEGACY_ENHANCE_ITEM_HASH
                | LEGACY_ENHANCE_ITEM2_HASH
                | LEGACY_BESET_ITEM_HASH
                | LEGACY_BAGUA_COMPOSE_ENH_HASH
                | LEGACY_EQUIP_RECYCLE_HASH
                | LEGACY_EPURATE_STONE_HASH
                | LEGACY_COMPOSE_LINGSHI_HASH
                | LEGACY_COMMON_ENHANCE_HASH
                | LEGACY_EQUIP_EVOLUTION_HASH
                | LEGACY_BAGUA_DISPERSE_HASH
                | LEGACY_LUCKY_ENHANCE_HASH
                | LEGACY_KNIFE_STONE_HASH
                | ENHANCE_ITEM_PANEL_HASH
                | ENHANCE_ITEM2_PANEL_HASH
                | BESET_ITEM_PANEL_HASH
                | EQUIP_RECYCLE_PANEL_HASH
                | EPURATE_PANEL_HASH
                | COMPOSE_LINGSHI_PANEL_HASH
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

    fn close_all_enhance_screens(&mut self, shell: &mut DawnUiShell) {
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
    }

    fn first_candidate_item_id(&self, session: &GameSession) -> Option<u32> {
        let inv = session.inventory()?;
        for room in [ROOM_ENHANCE, ROOM_BAG] {
            if let Some(view) = inv.room_view(room) {
                if let Some(placed) = view.cells.into_iter().flatten().find(|p| {
                    p.item.key.genre == 0
                        || matches!(
                            self.active_screen,
                            Some(ActiveEnhanceScreen::ComposeLingShi)
                        )
                }) {
                    return Some(placed.item.id);
                }
            }
        }
        None
    }

    fn cycle_candidate_item(&mut self, session: &GameSession) {
        let items = collect_enhance_and_bag_items(session);
        if items.is_empty() {
            self.selected_item_id = None;
            return;
        }
        let next = self
            .selected_item_id
            .and_then(|cur| items.iter().position(|(id, _)| *id == cur))
            .map_or(0, |idx| (idx + 1) % items.len());
        self.selected_item_id = Some(items[next].0);
        self.sync_slot_selections(session);
    }

    fn secondary_candidate_ids(&self, session: &GameSession, primary_id: u32) -> Vec<u32> {
        let items = collect_enhance_and_bag_items(session);
        let mut preferred = Vec::new();
        let mut fallback = Vec::new();
        for (id, key) in items {
            if id == primary_id {
                continue;
            }
            let is_gem_or_material = self
                .catalog
                .as_ref()
                .and_then(|c| c.gem_by_key(key))
                .is_some()
                || key.genre != 0;
            if is_gem_or_material {
                preferred.push(id);
            } else {
                fallback.push(id);
            }
        }
        preferred.extend(fallback);
        preferred
    }

    fn resolve_beset_stone_id(&self, session: &GameSession, primary_id: u32) -> u32 {
        let valid_selected = self.beset_stone_id != 0
            && self.beset_stone_id != primary_id
            && session
                .inventory()
                .is_some_and(|inv| inv.item(self.beset_stone_id).is_some());
        if valid_selected {
            return self.beset_stone_id;
        }
        self.secondary_candidate_ids(session, primary_id)
            .into_iter()
            .next()
            .unwrap_or(0)
    }

    fn resolve_epurate_secondary_ids(&self, session: &GameSession, primary_id: u32) -> [u32; 2] {
        let candidates = self.secondary_candidate_ids(session, primary_id);
        let inv = session.inventory();
        let is_valid = |id: u32| -> bool {
            id != 0 && id != primary_id && inv.is_some_and(|inventory| inventory.item(id).is_some())
        };
        let p2 = if is_valid(self.secondary_item_ids[0]) {
            self.secondary_item_ids[0]
        } else {
            candidates.first().copied().unwrap_or(0)
        };
        let p3 = if is_valid(self.secondary_item_ids[1]) && self.secondary_item_ids[1] != p2 {
            self.secondary_item_ids[1]
        } else {
            candidates.iter().copied().find(|&id| id != p2).unwrap_or(0)
        };
        [p2, p3]
    }

    fn sync_slot_selections(&mut self, session: &GameSession) {
        let primary = self
            .selected_item_id
            .or_else(|| self.first_candidate_item_id(session));
        let Some(primary_id) = primary else {
            self.beset_stone_id = 0;
            self.secondary_item_ids = [0; 2];
            return;
        };
        self.beset_stone_id = self.resolve_beset_stone_id(session, primary_id);
        self.secondary_item_ids = self.resolve_epurate_secondary_ids(session, primary_id);
    }

    fn cycle_secondary_material(&mut self, session: &GameSession) {
        let Some(primary_id) = self
            .selected_item_id
            .or_else(|| self.first_candidate_item_id(session))
        else {
            return;
        };
        let candidates = self.secondary_candidate_ids(session, primary_id);
        if candidates.is_empty() {
            self.beset_stone_id = 0;
            self.secondary_item_ids = [0; 2];
            return;
        }
        match self.active_screen {
            Some(ActiveEnhanceScreen::EpurateStone) => {
                let cur = self.resolve_epurate_secondary_ids(session, primary_id)[0];
                let next_idx = candidates
                    .iter()
                    .position(|&id| id == cur)
                    .map_or(0, |idx| (idx + 1) % candidates.len());
                let p2 = candidates[next_idx];
                let p3 = candidates
                    .get((next_idx + 1) % candidates.len())
                    .copied()
                    .filter(|&id| id != p2)
                    .unwrap_or(0);
                self.secondary_item_ids = [p2, p3];
            }
            _ => {
                let cur = self.resolve_beset_stone_id(session, primary_id);
                let next_idx = candidates
                    .iter()
                    .position(|&id| id == cur)
                    .map_or(0, |idx| (idx + 1) % candidates.len());
                self.beset_stone_id = candidates[next_idx];
            }
        }
    }

    fn submit_primary_action(&mut self, session: &mut GameSession) -> bool {
        let item_id = self
            .selected_item_id
            .or_else(|| self.first_candidate_item_id(session));
        match self
            .active_screen
            .unwrap_or(ActiveEnhanceScreen::EnhanceItem)
        {
            ActiveEnhanceScreen::EnhanceItem => {
                let Some(dw_id) = item_id else {
                    self.status_banner = Some("Select an item to enhance".to_owned());
                    return true;
                };
                let mode = self.selected_mode();
                let pkt = enhance_mode_notify(mode, dw_id);
                let sub = pkt.sub_opcode;
                session.send_notify_envelope(C2sNotifyEnvelope::Standard(pkt));
                self.status_banner = Some(format!(
                    "Sent enhance mode={} (0x26 sub 0x{sub:02x}) for item #{dw_id}",
                    mode.mode_code()
                ));
                true
            }
            ActiveEnhanceScreen::CommonEnhance | ActiveEnhanceScreen::EquipEvolution => {
                let enhance_type = self.common_enhance_type;
                if !is_valid_common_enhance_type(enhance_type) {
                    self.status_banner =
                        Some(format!("Invalid CommonEnhance type: 0x{enhance_type:02x}"));
                    return true;
                }
                let param = if self.common_enhance_param != 0 {
                    self.common_enhance_param
                } else {
                    item_id.unwrap_or(0)
                };
                session.send_notify_envelope(C2sNotifyEnvelope::Big(C2sNotifyBig::common_enhance(
                    enhance_type,
                    param,
                )));
                self.status_banner = Some(format!(
                    "Sent C2S 0x55/0x07 CommonEnhance type=0x{enhance_type:02x} param={param}"
                ));
                true
            }
            ActiveEnhanceScreen::EnhanceItem2 | ActiveEnhanceScreen::LuckyEnhance => {
                let enhance_type = self.enhance_item2_type;
                if !is_valid_enhance_item2_type(enhance_type) {
                    self.status_banner =
                        Some(format!("Invalid EnhanceItem2 type: 0x{enhance_type:02x}"));
                    return true;
                }
                session.send_item_enhance2(C2sItemEnhance2 {
                    param: enhance_type,
                });
                self.status_banner = Some(format!(
                    "Sent C2S 0x30 EnhanceItem2 type=0x{enhance_type:02x}"
                ));
                true
            }
            ActiveEnhanceScreen::BesetItem => {
                let Some(dw_id) = item_id else {
                    self.status_banner = Some("Select equipment to socket".to_owned());
                    return true;
                };
                let stone_id = self.resolve_beset_stone_id(session, dw_id);
                self.beset_stone_id = stone_id;
                let socket = self.beset_socket.clamp(1, 4);
                session.send_item_beset(C2sItemBeset {
                    param1: dw_id,
                    param2: stone_id,
                    param3: u32::from(socket),
                    param4: 0,
                });
                self.status_banner = Some(format!(
                    "Sent C2S 0x2c ItemBeset for #{dw_id} stone=#{stone_id} slot={socket}"
                ));
                true
            }
            ActiveEnhanceScreen::EquipRecycle => {
                let Some(dw_id) = item_id else {
                    self.status_banner = Some("Select equipment to recycle".to_owned());
                    return true;
                };
                if let (Some(tbl), Some(placed)) = (
                    self.recycle_table.as_ref(),
                    session.inventory().and_then(|inv| inv.item(dw_id)),
                ) {
                    if !tbl.can_recycle_item(&placed.item) {
                        self.status_banner = Some("Selected item cannot be recycled".to_owned());
                        return true;
                    }
                }
                session.send_notify_envelope(C2sNotifyEnvelope::Standard(
                    C2sNotify::equip_recycle(dw_id),
                ));
                self.status_banner = Some(format!("Sent C2S 0x26/0x4d EquipRecycle for #{dw_id}"));
                true
            }
            ActiveEnhanceScreen::EpurateStone | ActiveEnhanceScreen::KnifeStone => {
                let dw_id = item_id.unwrap_or(0);
                let [p2, p3] = if dw_id == 0 {
                    [0, 0]
                } else {
                    self.resolve_epurate_secondary_ids(session, dw_id)
                };
                self.secondary_item_ids = [p2, p3];
                session.send_stone_epurate(C2sStoneEpurate {
                    param1: dw_id,
                    param2: p2,
                    param3: p3,
                });
                self.status_banner = Some(format!(
                    "Sent C2S 0x32 StoneEpurate for #{dw_id} ({p2}, {p3})"
                ));
                true
            }
            ActiveEnhanceScreen::EpurateStuff => {
                let [p1, p2, p3] = self.stuff_epurate_params;
                session.send_stuff_epurate(encode_stuff_epurate(self.stuff_epurate_params));
                self.status_banner = Some(format!("Sent C2S 0x33 StuffEpurate ({p1}, {p2}, {p3})"));
                true
            }
            ActiveEnhanceScreen::ComposeLingShi => {
                let ids = collect_bagua_compose_item_ids(session, item_id);
                session.send_ling_shi_compose(C2sLingShiCompose { item_ids: ids });
                self.status_banner = Some("Sent C2S 0x50 LingShiCompose".to_owned());
                true
            }
            ActiveEnhanceScreen::BaguaCompose | ActiveEnhanceScreen::BaguaDisperse => {
                let ids = collect_bagua_compose_item_ids(session, item_id);
                session.send_ba_gua_suit(C2sBaGuaSuit::Sub2 {
                    reserved_02: 0,
                    params: [0; 4],
                    reserved_16: 0,
                    item_ids: ids,
                });
                self.status_banner = Some("Sent C2S 0x58 BaguaCompose".to_owned());
                true
            }
        }
    }

    fn submit_cancel_action(&mut self, session: &mut GameSession, shell: &mut DawnUiShell) -> bool {
        if self.active_screen == Some(ActiveEnhanceScreen::EnhanceItem2) {
            session.send_clean_enhance2_room(C2sCleanEnhance2Room {
                param1: 0,
                param2: u16::MAX,
            });
            self.status_banner = Some("Sent C2S 0x31 CleanEnhance2Room".to_owned());
        }
        self.close_all_enhance_screens(shell);
        true
    }

    fn open_enhance_screen(
        &mut self,
        screen_kind: ActiveEnhanceScreen,
        ctx: &mut ParityModuleCtx<'_>,
    ) {
        self.close_all_enhance_screens(ctx.shell);
        self.active_screen = Some(screen_kind);
        self.selected_item_id = self.first_candidate_item_id(ctx.session);
        self.sync_slot_selections(ctx.session);
        let (legacy_hash, fallback_hash) = Self::preferred_hashes_for(screen_kind);
        let opened = crate::host::open_preferred_world_screen(
            ctx.shell,
            ctx.pak_source,
            ctx.audio,
            legacy_hash,
            fallback_hash,
            false,
        );
        if let Some(open_hash) = opened {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == open_hash)
            {
                bind_common_buttons(screen, ctx.pak_source);
                let title = match screen_kind {
                    ActiveEnhanceScreen::EnhanceItem => "ENHANCE ITEM",
                    ActiveEnhanceScreen::EnhanceItem2 => "ENHANCE ITEM 2",
                    ActiveEnhanceScreen::BesetItem => "BESET GEM / LINGSHI",
                    ActiveEnhanceScreen::EquipRecycle => "EQUIP RECYCLE",
                    ActiveEnhanceScreen::EpurateStone => "EPURATE STONE",
                    ActiveEnhanceScreen::EpurateStuff => "EPURATE STUFF",
                    ActiveEnhanceScreen::ComposeLingShi => "LINGSHI COMPOSE",
                    ActiveEnhanceScreen::BaguaCompose => "BAGUA COMPOSE",
                    ActiveEnhanceScreen::CommonEnhance => "COMMON ENHANCE",
                    ActiveEnhanceScreen::EquipEvolution => "EQUIP EVOLUTION",
                    ActiveEnhanceScreen::BaguaDisperse => "BAGUA DISPERSE",
                    ActiveEnhanceScreen::LuckyEnhance => "LUCKY ENHANCE",
                    ActiveEnhanceScreen::KnifeStone => "KNIFE STONE",
                };
                set_text_prop(screen, "WndTitle", title);
                set_text_prop(screen, "txtTitle", title);
                set_text_prop(screen, "txtCaption", title);
            }
        }
        self.sync_enhance_widgets(ctx.shell, ctx.session);
    }

    fn sync_enhance_widgets(&self, shell: &mut DawnUiShell, session: &GameSession) {
        let Some(active) = self.active_screen else {
            return;
        };
        let items = collect_enhance_and_bag_items(session);
        let selected_entry = self
            .selected_item_id
            .and_then(|id| items.iter().find(|(item_id, _)| *item_id == id).copied())
            .or_else(|| items.first().copied());
        let selected_placed = self
            .selected_item_id
            .and_then(|id| session.inventory().and_then(|inv| inv.item(id)))
            .or_else(|| {
                selected_entry.and_then(|(id, _)| session.inventory().and_then(|inv| inv.item(id)))
            });
        let item_line = match selected_placed {
            Some(placed) => {
                let tpl_name = session
                    .item_catalog()
                    .and_then(|cat| cat.get(placed.item.key))
                    .map(|t| t.name())
                    .unwrap_or("Unknown");
                format!(
                    "Item #{}: {tpl_name} ({},{},{})",
                    placed.item.id,
                    placed.item.key.genre,
                    placed.item.key.detail,
                    placed.item.key.particular
                )
            }
            None => "Item: (none selected)".to_owned(),
        };
        let selected_key = selected_placed
            .map(|p| p.item.key)
            .or_else(|| selected_entry.map(|(_, key)| key));
        let selected_kind = selected_key.and_then(EquipEnhanceKind::for_item_key);
        let (step_line, cost_text) = if let (Some(cat), Some(placed), Some(_kind)) =
            (self.catalog.as_ref(), selected_placed, selected_kind)
        {
            let next_lv = placed
                .item
                .details
                .as_ref()
                .map_or(1, |d| d.fields[0x19].saturating_add(1));
            if let Some(step) = cat.enhance_step(placed.item.key, next_lv) {
                (
                    format!(
                        "+{} -> +{} | Rate {}% | Fee {} copper",
                        next_lv.saturating_sub(1),
                        step.level,
                        step.success_odd_1,
                        step.need_fee_copper
                    ),
                    format!("{} copper", step.need_fee_copper),
                )
            } else {
                ("Enhancement step unavailable".to_owned(), "0".to_owned())
            }
        } else {
            ("Enhancement step unavailable".to_owned(), "0".to_owned())
        };
        let mode_line = match self.active_screen {
            Some(ActiveEnhanceScreen::BesetItem) => format!(
                "Stone #{} | Socket #{}",
                selected_placed
                    .map(|p| self.resolve_beset_stone_id(session, p.item.id))
                    .unwrap_or(self.beset_stone_id),
                self.beset_socket.clamp(1, 4)
            ),
            Some(ActiveEnhanceScreen::EpurateStone) => {
                let [p2, p3] = selected_placed
                    .map(|p| self.resolve_epurate_secondary_ids(session, p.item.id))
                    .unwrap_or(self.secondary_item_ids);
                format!("Epurate materials: #{p2}, #{p3}")
            }
            Some(ActiveEnhanceScreen::BaguaCompose) => {
                let ids = collect_bagua_compose_item_ids(session, self.selected_item_id);
                let count = ids.iter().filter(|&&id| id != 0).count();
                format!("Bagua slots filled: {count}/10")
            }
            _ => {
                let mode = self.selected_mode();
                format!(
                    "Mode: {} (sub 0x{:02x})",
                    mode.mode_code(),
                    mode.notify_sub_opcode()
                )
            }
        };
        let banner = self.status_banner.as_deref().unwrap_or("Ready");
        let summary = format!("{item_line} | {mode_line} | {banner}");
        let (preview, split_permission) = if self.status_banner.is_none() {
            let enhance_level = selected_placed
                .and_then(|placed| placed.item.details.as_ref())
                .map_or(0, |details| details.fields[0x19]);
            let preview =
                selected_key.map(|key| self.build_catalog_preview(active, key, enhance_level));
            let split_permission = if active == ActiveEnhanceScreen::EquipRecycle {
                self.build_selected_item_tooltip(session)
                    .iter()
                    .map(TooltipLine::plain_text)
                    .find(|line| line.contains("Tách"))
            } else {
                None
            };
            (preview, split_permission)
        } else {
            (None, None)
        };
        let preview_or_step = preview.as_deref().unwrap_or(&step_line);

        let (active_legacy_hash, active_fallback_hash) = Self::preferred_hashes_for(active);
        for screen in shell
            .screens_mut()
            .iter_mut()
            .filter(|s| s.hash == active_legacy_hash || s.hash == active_fallback_hash)
        {
            match screen.hash {
                LEGACY_ENHANCE_ITEM_HASH | LEGACY_BESET_ITEM_HASH | LEGACY_EPURATE_STONE_HASH => {
                    set_text_prop(screen, "EnhanceItemName", &item_line);
                    set_text_prop(screen, "ClewTxt", &format!("{preview_or_step} | {banner}"));
                    set_text_prop(screen, "EnhanceNum", &mode_line);
                    set_text_prop(screen, "txtCostNum", &cost_text);
                    if let Some(id) = screen.tree.find("Item") {
                        screen.set_object_box_slot(id, 0);
                    }
                }
                LEGACY_ENHANCE_ITEM2_HASH | LEGACY_COMMON_ENHANCE_HASH => {
                    set_text_prop(screen, "txtItem", &item_line);
                    set_text_prop(screen, "txtInfo1", preview_or_step);
                    set_text_prop(screen, "txtTip", &format!("{mode_line} | {banner}"));
                    set_widget_visible(screen, "btnCancel", false);
                    if let Some(id) = screen.tree.find("Item") {
                        screen.set_object_box_slot(id, 0);
                    }
                }
                LEGACY_EQUIP_RECYCLE_HASH => {
                    set_text_prop(screen, "ItemName", &item_line);
                    set_text_prop(screen, "CostCoin", &cost_text);
                    if let Some(preview) = preview.as_deref() {
                        set_text_prop(screen, "WndTitle", preview);
                    }
                    if let Some(permission) = split_permission.as_deref() {
                        set_text_prop(screen, "txtMsgInfo", permission);
                    } else {
                        set_text_prop(
                            screen,
                            "txtMsgInfo",
                            &format!("{step_line} | {mode_line} | {banner}"),
                        );
                    }
                    if let Some(id) = screen.tree.find("Item") {
                        screen.set_object_box_slot(id, 0);
                    }
                }
                LEGACY_COMPOSE_LINGSHI_HASH => {
                    set_text_prop(screen, "txtProductName", &item_line);
                    let compose_line = preview.as_deref().unwrap_or(&mode_line);
                    set_text_prop(screen, "ComposeTxt", &format!("{compose_line} | {banner}"));
                    if let Some(id) = screen.tree.find("ListRecipe_List") {
                        let list_items: Vec<String> = if items.is_empty() {
                            vec![item_line.clone()]
                        } else {
                            items
                                .iter()
                                .map(|&(id, key)| {
                                    let name = session
                                        .item_catalog()
                                        .and_then(|cat| cat.get(key))
                                        .map(|t| t.name().to_owned())
                                        .filter(|n| !n.is_empty())
                                        .unwrap_or_else(|| format!("Item #{id}"));
                                    format!("{name} (#{id})")
                                })
                                .collect()
                        };
                        let model = screen.tree.widget(id).map(|w| {
                            ListModel::new(
                                list_spec(w).unwrap_or_default(),
                                list_items,
                                w.absolute.height,
                            )
                        });
                        if let Some(model) = model {
                            screen.set_list_model(id, model);
                        }
                    }
                    if let Some(id) = screen.tree.find("objProduct") {
                        screen.set_object_box_slot(id, 0);
                    }
                }
                LEGACY_EQUIP_EVOLUTION_HASH => {
                    set_text_prop(screen, "MainItemName", &item_line);
                    set_text_prop(
                        screen,
                        "TipText",
                        &format!("{preview_or_step} | {mode_line} | {banner}"),
                    );
                    if let Some(id) = screen.tree.find("MainItem") {
                        screen.set_object_box_slot(id, 0);
                    }
                }
                LEGACY_BAGUA_DISPERSE_HASH => {
                    set_text_prop(screen, "txtCaption", &item_line);
                    set_text_prop(
                        screen,
                        "txtDescription",
                        preview.as_deref().unwrap_or(&summary),
                    );
                    if let Some(id) = screen.tree.find("BaguaItemBox") {
                        screen.set_object_box_slot(id, 0);
                    }
                }
                LEGACY_LUCKY_ENHANCE_HASH => {
                    set_text_prop(screen, "EnhanceItemName", &item_line);
                    set_text_prop(screen, "ClewTxt", &format!("{preview_or_step} | {banner}"));
                    set_text_prop(screen, "EnhanceNum", &mode_line);
                    set_text_prop(screen, "CostContent1", &cost_text);
                    if let Some(id) = screen.tree.find("Item") {
                        screen.set_object_box_slot(id, 0);
                    }
                }
                LEGACY_KNIFE_STONE_HASH => {
                    set_text_prop(screen, "KnifeItemName", &item_line);
                    set_text_prop(
                        screen,
                        "FinishResultTxt",
                        &format!("{preview_or_step} | {banner}"),
                    );
                    set_text_prop(screen, "txtCostNum", &cost_text);
                    set_text_prop(screen, "ClewTxt", &mode_line);
                    if let Some(id) = screen.tree.find("Item") {
                        screen.set_object_box_slot(id, 0);
                    }
                }
                LEGACY_BAGUA_COMPOSE_ENH_HASH => {
                    set_text_prop(screen, "txtItemName", &item_line);
                    set_text_prop(
                        screen,
                        "txtDescription",
                        &format!("{preview_or_step} | {mode_line} | {banner}"),
                    );
                    set_widget_visible(screen, "BtnCancelCompose", false);
                    if let Some(id) = screen.tree.find("ObjStuff") {
                        screen.set_object_box_slot(id, 0);
                    }
                    if let Some(id) = screen.tree.find("DescriptionList") {
                        let list_items = vec![format!("{mode_line} | {banner}")];
                        let model = screen.tree.widget(id).map(|w| {
                            ListModel::new(
                                list_spec(w).unwrap_or_default(),
                                list_items,
                                w.absolute.height,
                            )
                        });
                        if let Some(model) = model {
                            screen.set_list_model(id, model);
                        }
                    }
                }
                _ => {
                    let title = preview
                        .as_ref()
                        .map(|preview| format!("{preview} | {summary}"));
                    let title = title.as_deref().unwrap_or(&summary);
                    set_text_prop(screen, "WndTitle", title);
                    set_text_prop(screen, "txtTitle", title);
                }
            }
        }
    }
}

fn enhance_mode_notify(mode: EnhanceActionMode, item_id: u32) -> C2sNotify {
    match mode {
        EnhanceActionMode::NormalEnhance => C2sNotify::enhance_normal(item_id),
        EnhanceActionMode::Mode1 => C2sNotify::enhance_mode_1(item_id),
        EnhanceActionMode::Mode2 => C2sNotify::enhance_mode_2(item_id),
        EnhanceActionMode::Mode3 => C2sNotify::enhance_mode_3(item_id),
        EnhanceActionMode::Neg1 => C2sNotify::enhance_neg_1(item_id),
        EnhanceActionMode::Neg3 => C2sNotify::enhance_neg_3(item_id),
        EnhanceActionMode::Neg4 => C2sNotify::enhance_neg_4(item_id),
    }
}

pub(crate) fn collect_enhance_and_bag_items(session: &GameSession) -> Vec<(u32, ItemKey)> {
    let Some(inv) = session.inventory() else {
        return Vec::new();
    };
    let mut items = Vec::new();
    let mut seen = Vec::new();
    for room in [ROOM_ENHANCE, ROOM_BAG] {
        if let Some(view) = inv.room_view(room) {
            for placed in view.cells.into_iter().flatten() {
                if !seen.contains(&placed.item.id) {
                    seen.push(placed.item.id);
                    items.push((placed.item.id, placed.item.key));
                }
            }
        }
    }
    items
}

pub(crate) fn collect_bagua_compose_item_ids(
    session: &GameSession,
    primary_id: Option<u32>,
) -> [u32; 10] {
    let mut ids = [0u32; 10];
    let mut idx = 0usize;
    if let Some(id) = primary_id.filter(|&id| id != 0) {
        ids[idx] = id;
        idx += 1;
    }
    for (id, _) in collect_enhance_and_bag_items(session) {
        if idx >= ids.len() {
            break;
        }
        if !ids[..idx].contains(&id) {
            ids[idx] = id;
            idx += 1;
        }
    }
    ids
}

pub(crate) fn prepare_legacy_parity_doc(archive_doc: &LayoutDoc, hash: u32) -> LayoutDoc {
    let mut doc = archive_doc.clone();
    doc.hash = hash;
    let root_name = doc
        .sections
        .first()
        .map(|s| s.name.to_string())
        .unwrap_or_else(|| "Main".to_owned());
    reparent_unlinked_to_root(&mut doc, &root_name);
    doc
}

// Retained intact for legacy overlay callers (docs/evidence/legacy-pak-ui-replacement-and-hash-recovery.md).
#[allow(dead_code)]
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
        row_space: 2,
        scissor,
    }));
    part.stats.texts += 1;
}

fn bind_widget_script(screen: &mut OpenScreen, name: &str, script: &str) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    let Some(w) = screen.tree.widget_mut(id) else {
        return;
    };
    w.props.insert("Script", RawValue::text(script));
    w.flags.insert(WidgetFlags::INTERACTIVE);
    w.flags.remove(WidgetFlags::DUMMY);
}

fn set_section_class(doc: &mut LayoutDoc, name: &str, class: WndClass) {
    if let Some(sec) = doc
        .sections
        .iter_mut()
        .find(|s| s.name.eq_ignore_ascii_case(name))
    {
        sec.class = class;
    }
}

fn hide_section(doc: &mut LayoutDoc, name: &str) {
    if let Some(sec) = doc
        .sections
        .iter_mut()
        .find(|s| s.name.eq_ignore_ascii_case(name))
    {
        sec.explicit.insert("Hide", RawValue::text("1"));
        if let Some(resolved) = sec.resolved.as_mut() {
            resolved.insert("Hide", RawValue::text("1"));
        }
    }
}

fn reparent_section(doc: &mut LayoutDoc, child: &str, parent: &str) {
    if let (Some(c_idx), Some(p_idx)) = (
        doc.sections
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(child)),
        doc.sections
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(parent)),
    ) {
        let p_name = doc.sections[p_idx].name.clone();
        let sec = &mut doc.sections[c_idx];
        sec.parent = Some(p_name.clone());
        sec.parent_index = Some(p_idx);
        sec.implicit_parent = false;
        sec.explicit
            .insert("._Parent", RawValue::text(p_name.as_ref()));
    }
}

type EnhanceWidgetGroups<'a> = (
    &'a [&'a str],
    &'a [&'a str],
    &'a [&'a str],
    &'a [&'a str],
    &'a [&'a str],
    &'a [&'a str],
    &'a [&'a str],
);

fn move_section_to_end(doc: &mut LayoutDoc, name: &str) {
    let Some(pos) = doc
        .sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(name))
    else {
        return;
    };
    let last = doc.sections.len() - 1;
    if pos == last {
        return;
    }
    let sec = doc.sections.remove(pos);
    doc.sections.push(sec);
    let old_to_new: Vec<usize> = (0..=last)
        .map(|i| match i.cmp(&pos) {
            std::cmp::Ordering::Less => i,
            std::cmp::Ordering::Equal => last,
            std::cmp::Ordering::Greater => i - 1,
        })
        .collect();
    for s in &mut doc.sections {
        s.parent_index = s.parent_index.map(|p| old_to_new[p]);
    }
    doc.root = doc.root.map(|r| old_to_new[r]);
}

fn prepare_enhance_pak_doc(archive_doc: &LayoutDoc, hash: u32) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, hash);
    if hash == LEGACY_COMPOSE_LINGSHI_HASH {
        reparent_section(&mut doc, "ListRecipe_List", "ListRecipe");
    }
    let (images, texts, boxes, matrices, lists, buttons, hidden): EnhanceWidgetGroups<'_> =
        match hash {
            LEGACY_ENHANCE_ITEM_HASH => (
                &["Main", "ImgBack", "Stuff2Background"],
                &[
                    "WndTitle",
                    "ClewTxt",
                    "EnhanceItemName",
                    "StuffName",
                    "SafeStuffName",
                    "EnhanceNum",
                    "SucessEffect",
                    "FailEffect",
                    "txtCostNum",
                    "Enhance_txt",
                    "Stuff_txt",
                    "Success_txt",
                    "Fail_txt",
                    "Cost",
                ],
                &["Item", "Stuff", "Stuff_Safe"],
                &[],
                &[],
                &["Confirm", "Cancel", "BtnHelp", "BtnClose"],
                &["CaptionString", "EnhanceClewInfo", "EnhanceEffect", "Sound"],
            ),
            LEGACY_ENHANCE_ITEM2_HASH | LEGACY_COMMON_ENHANCE_HASH => (
                &["Main"],
                &[
                    "txtTitle", "txtItem", "txtInfo1", "txtInfo2", "txtInfo3", "txtInfo4", "txtTip",
                ],
                &["Item", "Stuff_1", "Stuff_2", "Stuff_3", "Stuff_4", "Stuffs"],
                &["objAwardRoom"],
                &[],
                &["btnStart", "btnCancel", "btnQuit", "btnClose"],
                &[],
            ),
            LEGACY_BESET_ITEM_HASH => (
                &["Main"],
                &[
                    "WndTitle",
                    "ClewTxt",
                    "EnhanceItemName",
                    "StuffName",
                    "EnhanceNum",
                    "Enhance_txt",
                    "SucessEffect",
                    "FailEffect",
                    "txtCostNum",
                ],
                &["Item", "Stuff"],
                &[],
                &[],
                &["Confirm", "Cancel", "BtnClose"],
                &["EnhanceClewInfo", "EnhanceEffect", "Sound"],
            ),
            LEGACY_EQUIP_RECYCLE_HASH => (
                &["Main"],
                &[
                    "WndTitle",
                    "ItemName",
                    "CostCoin",
                    "txtEnhance",
                    "txtMsgInfo",
                ],
                &["Item", "Stuff", "FbItemObj"],
                &[],
                &[],
                &["Confirm", "Cancel", "BtnClose"],
                &["EffectPath", "Sound", "CoinCost", "MsgInfo"],
            ),
            LEGACY_EPURATE_STONE_HASH => (
                &["Main"],
                &[
                    "WndTitle",
                    "ClewTxt",
                    "EnhanceItemName",
                    "StuffName",
                    "EnhanceNum",
                    "Enhance_txt",
                    "txtCostNum",
                ],
                &["Item", "Stuff1", "Stuff2", "Stuff3"],
                &["AddOnBox"],
                &[],
                &["Confirm", "Cancel", "BtnClose"],
                &["EnhanceClewInfo", "EnhanceEffect", "Sound"],
            ),
            LEGACY_COMPOSE_LINGSHI_HASH => (
                &[],
                &[
                    "txtTitle",
                    "txtProductName",
                    "ComposeTxt",
                    "TxtPrepairNum",
                    "Gold",
                    "Silver",
                    "Coin",
                ],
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
                &[],
                &["ListRecipe_List"],
                &["Confirm", "CancelCompose", "Exit"],
                &["Sound", "ClewInfoPos"],
            ),
            LEGACY_EQUIP_EVOLUTION_HASH => (
                &["Main"],
                &[
                    "WndTitle",
                    "MainItemName",
                    "GainItemName",
                    "TipText",
                    "TxtWays",
                    "txtMoneyNum",
                ],
                &["MainItem", "GainItem"],
                &[],
                &["msgInfoList"],
                &["BtnStart", "BtnCancel", "BtnClose", "BtnSysClose"],
                &["ConfirmInfoTxt", "ErrorInfoTxt", "TitleTxt"],
            ),
            LEGACY_BAGUA_COMPOSE_ENH_HASH => (
                &[],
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
                &[],
                &["DescriptionList"],
                &[
                    "btnClose",
                    "BtnStartCompose",
                    "BtnCancelCompose",
                    "BtnExit",
                    "BtnScrollUp",
                    "BtnScrollDown",
                ],
                &["InfoMsg", "ImgStuffPath"],
            ),
            LEGACY_BAGUA_DISPERSE_HASH => (
                &[],
                &["txtCaption", "txtDescription"],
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
                &["btnClose", "BtnStartDepose", "BtnExit"],
                &[],
            ),
            LEGACY_LUCKY_ENHANCE_HASH => (
                &["Main"],
                &[
                    "WndTitle",
                    "ClewTxt",
                    "EnhanceItemName",
                    "EnhanceNum",
                    "CostContent1",
                    "CostContent2",
                ],
                &["Item", "Stuff1", "Stuff2"],
                &[],
                &[],
                &["Confirm", "Cancel", "BtnClose"],
                &[
                    "CaptionString",
                    "FailureTexts",
                    "EnhanceClewInfo",
                    "EnhanceEffect",
                    "Sound",
                ],
            ),
            LEGACY_KNIFE_STONE_HASH => (
                &["Main"],
                &[
                    "WndTitle",
                    "ClewTxt",
                    "KnifeItemName",
                    "FinishResultTxt",
                    "txtCostNum",
                    "StuffName",
                ],
                &["Item", "Stuff"],
                &[],
                &[],
                &["Confirm", "Cancel", "BtnClose"],
                &["CaptionString", "EnhanceClewInfo", "EnhanceEffect", "Sound"],
            ),
            _ => (&[], &[], &[], &[], &[], &[], &[]),
        };
    for &n in images {
        set_section_class(&mut doc, n, WndClass::WndImage);
    }
    for &n in texts {
        set_section_class(&mut doc, n, WndClass::WndText);
    }
    for &n in boxes {
        set_section_class(&mut doc, n, WndClass::WndObjectBox);
    }
    for &n in matrices {
        set_section_class(&mut doc, n, WndClass::WndObjectMatrix);
    }
    for &n in lists {
        set_section_class(&mut doc, n, WndClass::WndList);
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
    for &n in hidden {
        hide_section(&mut doc, n);
    }
    // Keep Confirm/Cancel above ClewTxt on 0xd062_61fd and EnhanceNum above AddOnBox on 0x8505_556f.
    if hash == LEGACY_BESET_ITEM_HASH {
        move_section_to_end(&mut doc, "Confirm");
        move_section_to_end(&mut doc, "Cancel");
    } else if hash == LEGACY_EPURATE_STONE_HASH {
        move_section_to_end(&mut doc, "EnhanceNum");
    }
    doc
}

fn bind_common_buttons(screen: &mut OpenScreen, pak_source: Option<&Rc<RefCell<PakSpriteSource>>>) {
    if let Some(w) = screen.tree.widget_mut(screen.root) {
        if w.class == WndClass::WndWindow
            && w.props.get_bytes("Image").is_some_and(|b| !b.is_empty())
        {
            w.class = WndClass::WndImage;
        }
        w.flags.remove(WidgetFlags::DUMMY);
    }
    for name in [
        "Confirm",
        "btnStart",
        "BtnStartCompose",
        "BtnStart",
        "BtnStartDepose",
    ] {
        if screen.tree.find(name).is_some() {
            set_widget_button(screen, name, Some(SCRIPT_ENH_CONFIRM));
        }
    }
    for name in [
        "Cancel",
        "btnCancel",
        "btnQuit",
        "BtnClose",
        "btnClose",
        "Exit",
        "CancelCompose",
        "BtnExit",
        "BtnCancel",
    ] {
        if screen.tree.find(name).is_some() {
            set_widget_button(screen, name, Some(SCRIPT_ENH_CANCEL));
        }
    }
    for name in ["Stuff", "Stuff_Safe", "Item", "Stuff_1"] {
        bind_widget_script(screen, name, SCRIPT_ENH_ITEM_NEXT);
    }
    for name in ["BtnStone", "Stone", "LingShi"] {
        if screen.tree.find(name).is_some() {
            set_widget_button(screen, name, Some(SCRIPT_ENH_STONE_NEXT));
        }
    }
    for name in ["BtnSocket", "Socket"] {
        if screen.tree.find(name).is_some() {
            set_widget_button(screen, name, Some(SCRIPT_ENH_SOCKET_NEXT));
        }
    }
    if matches!(
        screen.hash,
        LEGACY_ENHANCE_ITEM2_HASH | LEGACY_COMMON_ENHANCE_HASH
    ) {
        set_widget_visible(screen, "btnCancel", false);
    }
    if screen.hash == LEGACY_BAGUA_COMPOSE_ENH_HASH {
        set_widget_visible(screen, "BtnCancelCompose", false);
    }
    bind_widget_script(screen, "EnhanceNum", SCRIPT_ENH_MODE_NEXT);
    strip_missing_sprites(screen, |hash| {
        crate::host::sprite_exists_in_pak(pak_source, hash)
    });
}

use jx2_ui::render::PakSpriteSource;

impl ParityScreenModule for EnhanceUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(ENHANCE_ITEM_INI, ENHANCE_ITEM_PANEL_HASH));
        docs.push(parse_layout(ENHANCE_ITEM2_INI, ENHANCE_ITEM2_PANEL_HASH));
        docs.push(parse_layout(BESET_ITEM_INI, BESET_ITEM_PANEL_HASH));
        docs.push(parse_layout(EQUIP_RECYCLE_INI, EQUIP_RECYCLE_PANEL_HASH));
        docs.push(parse_layout(EPURATE_INI, EPURATE_PANEL_HASH));
        docs.push(parse_layout(
            COMPOSE_LINGSHI_INI,
            COMPOSE_LINGSHI_PANEL_HASH,
        ));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        for hash in [
            LEGACY_ENHANCE_ITEM_HASH,
            LEGACY_ENHANCE_ITEM2_HASH,
            LEGACY_BESET_ITEM_HASH,
            LEGACY_BAGUA_COMPOSE_ENH_HASH,
            LEGACY_EQUIP_RECYCLE_HASH,
            LEGACY_EPURATE_STONE_HASH,
            LEGACY_COMPOSE_LINGSHI_HASH,
            LEGACY_COMMON_ENHANCE_HASH,
            LEGACY_EQUIP_EVOLUTION_HASH,
            LEGACY_BAGUA_DISPERSE_HASH,
            LEGACY_LUCKY_ENHANCE_HASH,
            LEGACY_KNIFE_STONE_HASH,
        ] {
            if let Some(archive) = archives.iter().find(|pak| pak.contains_hash(hash)) {
                if let Ok(doc) = jx2_ui::load_layout_from_pak(archive, hash) {
                    docs.push(prepare_enhance_pak_doc(&doc, hash));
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
            bind_common_buttons(screen, pak_source);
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
        if target != OpenTarget::Enhance {
            return false;
        }
        self.reconcile_open_state(ctx.shell);
        self.ensure_tables_loaded(ctx.vfs);
        let screen_kind = match raw_target.trim().to_ascii_lowercase().as_str() {
            "enhance2" | "enhanceitem2" => ActiveEnhanceScreen::EnhanceItem2,
            "beset" => ActiveEnhanceScreen::BesetItem,
            "equiprecycle" => ActiveEnhanceScreen::EquipRecycle,
            "equrate" | "stoneepurate" => ActiveEnhanceScreen::EpurateStone,
            "stuffepurate" => ActiveEnhanceScreen::EpurateStuff,
            "lingshi" | "ling_shi" => ActiveEnhanceScreen::ComposeLingShi,
            "compose" => ActiveEnhanceScreen::BaguaCompose,
            "commonenhanceitem" => ActiveEnhanceScreen::CommonEnhance,
            "equipevolution" => ActiveEnhanceScreen::EquipEvolution,
            _ => ActiveEnhanceScreen::EnhanceItem,
        };
        if self.active_screen == Some(screen_kind) {
            self.close_all_enhance_screens(ctx.shell);
            return true;
        }
        self.open_enhance_screen(screen_kind, ctx);
        true
    }

    /// Routes authoritative `S2cOpenUiSync` IDs (`z_unpacked.exe 0x004bf7a0`, `0x00..=0x15`) owned by `EnhanceUiState`.
    /// `UI_ID_YAOSHI_COMPOSE` (`0x02`) and `UI_ID_MATERIAL_EPURATE` (`0x03`) use shipped fallbacks (`0x14f2_0c20` / `0x8505_556f`).
    fn on_open_ui(&mut self, event: S2cOpenUiSync, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let (screen_kind, preset_mode) = match event.ui_id {
            S2cOpenUiSync::UI_ID_INLAY => (ActiveEnhanceScreen::BesetItem, None),
            S2cOpenUiSync::UI_ID_YAOSHI_COMPOSE => (ActiveEnhanceScreen::BaguaCompose, None),
            S2cOpenUiSync::UI_ID_MATERIAL_EPURATE | S2cOpenUiSync::UI_ID_MYSTIC_EXTRACT => {
                (ActiveEnhanceScreen::EpurateStone, None)
            }
            S2cOpenUiSync::UI_ID_ITEM_ENHANCE_0 => (
                ActiveEnhanceScreen::EnhanceItem,
                Some(EnhanceActionMode::NormalEnhance),
            ),
            S2cOpenUiSync::UI_ID_ITEM_ENHANCE_1 => (
                ActiveEnhanceScreen::EnhanceItem,
                Some(EnhanceActionMode::Mode1),
            ),
            S2cOpenUiSync::UI_ID_ITEM_ENHANCE_2 => (
                ActiveEnhanceScreen::EnhanceItem,
                Some(EnhanceActionMode::Neg1),
            ),
            S2cOpenUiSync::UI_ID_BAGUA_DISPERSE => (ActiveEnhanceScreen::BaguaDisperse, None),
            S2cOpenUiSync::UI_ID_LUCKY_ENHANCE => (ActiveEnhanceScreen::LuckyEnhance, None),
            S2cOpenUiSync::UI_ID_ITEM_ENHANCE_3 => (
                ActiveEnhanceScreen::EnhanceItem,
                Some(EnhanceActionMode::Neg3),
            ),
            S2cOpenUiSync::UI_ID_ITEM_ENHANCE_4 => (
                ActiveEnhanceScreen::EnhanceItem,
                Some(EnhanceActionMode::Mode3),
            ),
            S2cOpenUiSync::UI_ID_KNIFE_STONE => (ActiveEnhanceScreen::KnifeStone, None),
            S2cOpenUiSync::UI_ID_ITEM_ENHANCE_5 => (
                ActiveEnhanceScreen::EnhanceItem,
                Some(EnhanceActionMode::Neg4),
            ),
            _ => return false, // `0x0c` SwordCollector owned by TASK-15-39-01.
        };
        self.reconcile_open_state(ctx.shell);
        self.ensure_tables_loaded(ctx.vfs);
        if let Some(mode) = preset_mode {
            if let Some(idx) = ENHANCE_MODES
                .iter()
                .position(|m| m.mode_code() == mode.mode_code())
            {
                self.enhance_mode_idx = idx;
            }
        }
        self.open_enhance_screen(screen_kind, ctx);
        true
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        self.reconcile_open_state(ctx.shell);
        let UiAction::RunScript(script) = action else {
            return false;
        };
        let handled = match script.as_str() {
            SCRIPT_ENH_CONFIRM => self.submit_primary_action(ctx.session),
            SCRIPT_ENH_CANCEL => self.submit_cancel_action(ctx.session, ctx.shell),
            SCRIPT_ENH_MODE_NEXT => {
                match self.active_screen {
                    Some(ActiveEnhanceScreen::EnhanceItem2 | ActiveEnhanceScreen::LuckyEnhance) => {
                        let next = ENHANCE_ITEM2_TYPES
                            .iter()
                            .position(|&value| value == self.enhance_item2_type)
                            .map_or(0, |index| (index + 1) % ENHANCE_ITEM2_TYPES.len());
                        self.enhance_item2_type = ENHANCE_ITEM2_TYPES[next];
                    }
                    Some(ActiveEnhanceScreen::EpurateStuff) => {
                        self.stuff_epurate_params[0] = match self.stuff_epurate_params[0] {
                            1 => 2,
                            2 => 3,
                            _ => 1,
                        };
                    }
                    Some(
                        ActiveEnhanceScreen::CommonEnhance | ActiveEnhanceScreen::EquipEvolution,
                    ) => {
                        let next = COMMON_ENHANCE_TYPES
                            .iter()
                            .position(|&value| value == self.common_enhance_type)
                            .map_or(0, |index| (index + 1) % COMMON_ENHANCE_TYPES.len());
                        self.common_enhance_type = COMMON_ENHANCE_TYPES[next];
                    }
                    _ => self.enhance_mode_idx = (self.enhance_mode_idx + 1) % ENHANCE_MODES.len(),
                }
                true
            }
            SCRIPT_ENH_ITEM_NEXT => {
                self.cycle_candidate_item(ctx.session);
                true
            }
            SCRIPT_ENH_STONE_NEXT => {
                if self.active_screen == Some(ActiveEnhanceScreen::EpurateStuff) {
                    self.stuff_epurate_params[2] = (self.stuff_epurate_params[2] + 1) % 4;
                } else {
                    self.cycle_secondary_material(ctx.session);
                }
                true
            }
            SCRIPT_ENH_SOCKET_NEXT => {
                match self.active_screen {
                    Some(ActiveEnhanceScreen::EpurateStuff) => {
                        self.stuff_epurate_params[1] = (self.stuff_epurate_params[1] + 1) % 4;
                    }
                    Some(
                        ActiveEnhanceScreen::CommonEnhance | ActiveEnhanceScreen::EquipEvolution,
                    ) => {
                        self.common_enhance_param = (self.common_enhance_param + 1) % 4;
                    }
                    _ => self.beset_socket = (self.beset_socket % 4) + 1,
                }
                true
            }
            _ => false,
        };
        if handled {
            self.sync_enhance_widgets(ctx.shell, ctx.session);
        }
        handled
    }

    fn on_input(
        &mut self,
        event: &InputEvent,
        ctx: &mut ParityModuleCtx<'_>,
        _result: &mut ShellResult,
    ) -> bool {
        self.reconcile_open_state(ctx.shell);
        let InputEvent::MouseUp {
            button: MouseButton::Left,
            logical,
        } = event
        else {
            return false;
        };
        let Some(active) = self.active_screen else {
            return false;
        };
        let (legacy_hash, fallback_hash) = Self::preferred_hashes_for(active);
        let pos = PointI::new(logical.0.round() as i32, logical.1.round() as i32);
        let script = {
            let Some(screen) = ctx
                .shell
                .screens()
                .iter()
                .rev()
                .find(|s| s.hash == legacy_hash || s.hash == fallback_hash)
            else {
                return false;
            };
            let Some(hit) = screen.tree.hit_test_interactive(pos) else {
                return false;
            };
            let Some(script) = screen
                .tree
                .widget(hit)
                .and_then(|w| w.props.get_text("Script").map(|s| s.into_owned()))
            else {
                return false;
            };
            script
        };
        if matches!(script.as_str(), SCRIPT_ENH_ITEM_NEXT | SCRIPT_ENH_MODE_NEXT) {
            return self.handle_ui_action(&UiAction::RunScript(script), ctx);
        }
        false
    }

    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        self.reconcile_open_state(ctx.shell);
        self.sync_enhance_widgets(ctx.shell, ctx.session);
    }

    fn reset(&mut self) {
        self.active_screen = None;
        self.selected_item_id = None;
        self.enhance_mode_idx = 0;
        self.enhance_item2_type = 1;
        self.stuff_epurate_params = [1, 0, 0];
        self.common_enhance_type = 0;
        self.common_enhance_param = 0;
        self.beset_socket = 1;
        self.beset_stone_id = 0;
        self.secondary_item_ids = [0; 2];
        self.status_banner = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_item::{default_profile_rooms, EquipmentSlot, ItemKey, EQUIP_SLOT_COUNT};
    use jx2_protocol::{
        ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cItemSync, ServerPacket,
    };
    use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
    use jx2_ui::LayoutLoader;
    use jx2_vfs::FindFileMode;
    use jx2_world::WorldSimulation;
    use std::path::PathBuf;

    fn real_test_vfs() -> Option<Arc<VirtualFileSystem>> {
        let client_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
        if !client_path.is_dir() {
            return None;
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
        Some(Arc::new(vfs))
    }

    fn test_session_with_weapon(vfs: &Arc<VirtualFileSystem>) -> GameSession {
        let sim = WorldSimulation::new(Arc::clone(vfs)).expect("sim");
        let mut session = GameSession::new(sim);
        let slots: Vec<_> = (0..EQUIP_SLOT_COUNT as u8)
            .map(EquipmentSlot::new)
            .collect();
        session
            .configure_items(vfs, &default_profile_rooms(), &slots)
            .expect("configure items");
        let pkt = ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            777,
            0,
            0,
            1,
            1,
            0,
            ItemGridCoord::new(ROOM_BAG, 0, 0),
        )));
        let mut d = ProtocolDispatcher::new();
        let bytes = d.encode_s2c(&pkt).unwrap().to_vec();
        assert!(session.feed_network_frame(&bytes));
        let _ = session.drain_outbound_packets();
        session
    }

    #[test]
    fn enhance_catalog_and_feed_rule_tables_populate_previews() {
        let Some(vfs) = real_test_vfs() else {
            return;
        };
        let mut state = EnhanceUiState::default();
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut session = test_session_with_weapon(&vfs);

        state.ensure_tables_loaded(Some(&vfs));
        assert!(state.catalog.is_some());
        assert!(state.equip_feed_catalog.is_some());
        assert!(state.item_rule_tables.is_some());
        assert!(state.recycle_table.is_some());

        let key = ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        };
        for (screen, expected) in [
            (ActiveEnhanceScreen::EnhanceItem, "Next +1:"),
            (ActiveEnhanceScreen::KnifeStone, "KnifeStone"),
            (ActiveEnhanceScreen::BaguaCompose, "Bagua suits:"),
            (ActiveEnhanceScreen::CommonEnhance, "CommonEnhance gems:"),
            (ActiveEnhanceScreen::EquipEvolution, "Evolution"),
        ] {
            let preview = state.build_catalog_preview(screen, key, 0);
            assert!(preview.contains(expected), "{screen:?}: {preview}");
        }

        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: Some(&vfs),
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };
        assert!(state.handle_open_target(OpenTarget::Enhance, "enhance", &mut ctx));
        let screen = ctx.shell.screens().last().expect("enhance screen");
        assert_eq!(screen.hash, ENHANCE_ITEM_PANEL_HASH);
        let title_id = screen.tree.find("WndTitle").expect("fallback WndTitle");
        let title = screen
            .tree
            .widget(title_id)
            .unwrap()
            .props
            .get_text("$Text");
        assert!(
            title
                .as_deref()
                .is_some_and(|title| title.contains("Next +1:")),
            "{title:?}"
        );
    }

    #[test]
    fn equip_recycle_table_wires_preview_tooltip_permissions() {
        let Some(vfs) = real_test_vfs() else {
            return;
        };
        let mut state = EnhanceUiState::default();
        let mut session = test_session_with_weapon(&vfs);
        let recyclable = ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            778,
            0,
            148,
            53,
            1,
            0,
            ItemGridCoord::new(ROOM_BAG, 1, 0),
        )));
        let mut dispatcher = ProtocolDispatcher::new();
        let bytes = dispatcher.encode_s2c(&recyclable).unwrap().to_vec();
        assert!(session.feed_network_frame(&bytes));

        let split_color = |state: &EnhanceUiState| {
            state
                .build_selected_item_tooltip(&session)
                .into_iter()
                .flat_map(|line| line.spans)
                .find(|span| span.text == "Tách")
                .map(|span| span.color)
        };
        assert!(state.recycle_table.is_none());
        state.selected_item_id = Some(778);
        assert_eq!(split_color(&state), None);

        state.ensure_tables_loaded(Some(&vfs));
        let allowed = split_color(&state).expect("split permission for recyclable item");
        state.selected_item_id = Some(777);
        let denied = split_color(&state).expect("split permission for non-recyclable item");
        assert_ne!(allowed, denied);
    }

    #[test]
    fn enhance_screens_emit_verified_c2s_packets_and_render_overlays() {
        let Some(vfs) = real_test_vfs() else {
            return;
        };
        let mut state = EnhanceUiState::default();
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut session = test_session_with_weapon(&vfs);
        let metrics = FixedMetrics { per_char: 7 };

        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: Some(&vfs),
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };

        // 1. KUiEnhanceItem: cycles mode and sends C2S 0x26 with verified sub-opcodes (never 0x1f).
        assert!(state.handle_open_target(OpenTarget::Enhance, "enhance", &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_ENH_CONFIRM.into()), &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_ENH_MODE_NEXT.into()), &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_ENH_CONFIRM.into()), &mut ctx));

        let screen = ctx.shell.screens().last().expect("enhance screen");
        assert_eq!(screen.hash, ENHANCE_ITEM_PANEL_HASH);
        let mut dl = DrawList::default();
        state.draw_screen_overlay(
            screen,
            &mut dl,
            (800, 600),
            ctx.session,
            PointI::new(0, 0),
            &metrics,
        );
        assert_eq!(dl.stats.quads, 0);
        assert_eq!(dl.stats.texts, 0);
        let title_id = screen.tree.find("WndTitle").expect("fallback WndTitle");
        let title_text = screen
            .tree
            .widget(title_id)
            .unwrap()
            .props
            .get_text("$Text")
            .unwrap_or_default();
        assert!(
            title_text.contains("Item #777") && title_text.contains("Sent enhance mode=1"),
            "fallback WndTitle must carry synced status/item text, got: {title_text:?}"
        );

        // 2. KUiEnhanceItem2: C2S 0x30 + C2S 0x31 on cancel.
        assert!(state.handle_open_target(OpenTarget::Enhance, "enhance2", &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_ENH_CONFIRM.into()), &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_ENH_CANCEL.into()), &mut ctx));

        // 3. KUiBesetItem (0x2c) and KUiEquipRecycle (blocked for non-recyclable (0,0,1), allowed for (0,148,53)).
        assert!(state.handle_open_target(OpenTarget::Enhance, "beset", &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_ENH_CONFIRM.into()), &mut ctx));
        assert!(state.handle_open_target(OpenTarget::Enhance, "equiprecycle", &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_ENH_CONFIRM.into()), &mut ctx));
        assert!(state
            .status_banner
            .as_deref()
            .is_some_and(|s| s.contains("cannot be recycled")));

        let recyclable = ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            778,
            0,
            148,
            53,
            1,
            0,
            ItemGridCoord::new(ROOM_BAG, 1, 0),
        )));
        let mut d = ProtocolDispatcher::new();
        let bytes = d.encode_s2c(&recyclable).unwrap().to_vec();
        assert!(ctx.session.feed_network_frame(&bytes));
        state.selected_item_id = Some(778);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_ENH_CONFIRM.into()), &mut ctx));

        let sent = ctx.session.drain_outbound_packets();
        assert_eq!(sent.len(), 6);
        assert_eq!(
            sent[0],
            ClientPacket::Notify(C2sNotifyEnvelope::Standard(C2sNotify::new(0x0f, 777)))
        );
        assert_eq!(
            sent[1],
            ClientPacket::Notify(C2sNotifyEnvelope::Standard(C2sNotify::new(0x2b, 777)))
        );
        assert_eq!(
            sent[2],
            ClientPacket::ItemEnhance2(C2sItemEnhance2 { param: 1 })
        );
        assert_eq!(
            sent[3],
            ClientPacket::CleanEnhance2Room(C2sCleanEnhance2Room {
                param1: 0,
                param2: u16::MAX
            })
        );
        assert!(matches!(sent[4], ClientPacket::ItemBeset(p) if p.param1 == 777));
        assert_eq!(
            sent[5],
            ClientPacket::Notify(C2sNotifyEnvelope::Standard(C2sNotify::new(0x4d, 778)))
        );
        let _ = ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        };
    }

    fn default_enhance_shell(state: &EnhanceUiState) -> DawnUiShell {
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        )
    }

    #[test]
    fn enhance_item2_validates_selected_type() {
        let Some(vfs) = real_test_vfs() else {
            return;
        };
        let mut state = EnhanceUiState::default();
        let mut shell = default_enhance_shell(&state);
        let mut session = test_session_with_weapon(&vfs);
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: Some(&vfs),
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };
        let confirm = UiAction::RunScript(SCRIPT_ENH_CONFIRM.into());
        let next_mode = UiAction::RunScript(SCRIPT_ENH_MODE_NEXT.into());

        assert!(state.handle_open_target(OpenTarget::Enhance, "enhance2", &mut ctx));
        assert!(state.handle_ui_action(&confirm, &mut ctx));
        assert!(state.handle_ui_action(&next_mode, &mut ctx));
        assert!(state.handle_ui_action(&next_mode, &mut ctx));
        assert!(state.handle_ui_action(&confirm, &mut ctx));
        state.enhance_item2_type = 0xce;
        assert!(state.handle_ui_action(&confirm, &mut ctx));
        let mut sent = ctx.session.drain_outbound_packets();

        for invalid in [0xc7, 0xcf] {
            state.enhance_item2_type = invalid;
            assert!(state.handle_ui_action(&confirm, &mut ctx));
            assert!(ctx.session.drain_outbound_packets().is_empty());
            assert!(state
                .status_banner
                .as_deref()
                .is_some_and(|status| status.contains("Invalid EnhanceItem2 type")));
        }

        state.active_screen = Some(ActiveEnhanceScreen::LuckyEnhance);
        state.enhance_item2_type = 0xc9;
        assert!(state.handle_ui_action(&confirm, &mut ctx));
        sent.extend(ctx.session.drain_outbound_packets());
        assert_eq!(
            sent,
            [1, 0xc8, 0xce, 0xc9]
                .map(|param| ClientPacket::ItemEnhance2(C2sItemEnhance2 { param }))
        );
    }

    #[test]
    fn stuff_epurate_encodes_i8_params_to_wire_u8() {
        let Some(vfs) = real_test_vfs() else {
            return;
        };
        let mut state = EnhanceUiState::default();
        let mut shell = default_enhance_shell(&state);
        let mut session = test_session_with_weapon(&vfs);
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: Some(&vfs),
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };
        let confirm = UiAction::RunScript(SCRIPT_ENH_CONFIRM.into());

        assert!(state.handle_open_target(OpenTarget::Enhance, "stuffepurate", &mut ctx));
        for script in [
            SCRIPT_ENH_MODE_NEXT,
            SCRIPT_ENH_SOCKET_NEXT,
            SCRIPT_ENH_STONE_NEXT,
        ] {
            assert!(state.handle_ui_action(&UiAction::RunScript(script.into()), &mut ctx));
        }
        assert!(state.handle_ui_action(&confirm, &mut ctx));
        state.stuff_epurate_params = [-1, -2, 3];
        assert!(state.handle_ui_action(&confirm, &mut ctx));

        assert_eq!(
            ctx.session.drain_outbound_packets(),
            [
                ClientPacket::StuffEpurate(C2sStuffEpurate {
                    param1: 2,
                    param2: 1,
                    param3: 1,
                }),
                ClientPacket::StuffEpurate(C2sStuffEpurate {
                    param1: 0xff,
                    param2: 0xfe,
                    param3: 3,
                }),
            ]
        );
    }

    #[test]
    fn common_enhance_and_equip_evolution_emit_c2s_0x55_0x07() {
        let Some(vfs) = real_test_vfs() else {
            return;
        };
        let mut state = EnhanceUiState::default();
        let mut shell = default_enhance_shell(&state);
        let mut session = test_session_with_weapon(&vfs);
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: Some(&vfs),
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };
        let confirm = UiAction::RunScript(SCRIPT_ENH_CONFIRM.into());

        assert!(state.handle_open_target(OpenTarget::Enhance, "commonenhanceitem", &mut ctx));
        assert!(state.handle_ui_action(&confirm, &mut ctx));
        state.common_enhance_type = 0x0d;
        state.common_enhance_param = 42;
        assert!(state.handle_ui_action(&confirm, &mut ctx));
        assert!(state.handle_open_target(OpenTarget::Enhance, "equipevolution", &mut ctx));
        state.common_enhance_type = 0x65;
        state.common_enhance_param = 777;
        assert!(state.handle_ui_action(&confirm, &mut ctx));
        let sent = ctx.session.drain_outbound_packets();

        for invalid in [0x0e, 0x66] {
            state.common_enhance_type = invalid;
            assert!(state.handle_ui_action(&confirm, &mut ctx));
            assert!(ctx.session.drain_outbound_packets().is_empty());
            assert!(state
                .status_banner
                .as_deref()
                .is_some_and(|status| status.contains("Invalid CommonEnhance type")));
        }

        let expected = [(0, 777), (0x0d, 42), (0x65, 777)];
        assert_eq!(sent.len(), expected.len());
        for (packet, (param1, param2)) in sent.iter().zip(expected) {
            let ClientPacket::Notify(C2sNotifyEnvelope::Big(packet)) = packet else {
                panic!("Expected a big notify packet, got {packet:?}");
            };
            assert_eq!(packet.sub_opcode, C2sNotifyBig::SUB_COMMON_ENHANCE);
            assert_eq!((packet.param1, packet.param2), (param1, param2));
            assert_eq!(*packet, C2sNotifyBig::common_enhance(param1, param2));
        }
    }

    #[test]
    fn smart_esc_reconcile_and_beset_epurate_bagua_populate_inventory_ids() {
        let Some(vfs) = real_test_vfs() else {
            return;
        };
        let mut state = EnhanceUiState::default();
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut session = test_session_with_weapon(&vfs);
        let mut d = ProtocolDispatcher::new();
        // Add two stones/materials to bag (ids 801, 802) and one item in ROOM_ENHANCE (id 803).
        for (id, genre, detail, particular, room, x) in [
            (801u32, 2u8, 1u8, 198u16, ROOM_BAG, 1u8),
            (802u32, 2u8, 1u8, 198u16, ROOM_BAG, 2u8),
            (803u32, 2u8, 1u8, 198u16, ROOM_ENHANCE, 0u8),
        ] {
            let pkt = ServerPacket::ItemSync(Box::new(S2cItemSync::new(
                id,
                genre,
                detail,
                particular,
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

        // SmartEsc closes the shell screen without calling module; reopening on first press must succeed.
        assert!(state.handle_open_target(OpenTarget::Enhance, "enhance", &mut ctx));
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| EnhanceUiState::is_own_screen_hash(s.hash)));
        assert!(ctx.shell.smart_esc().is_some());
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| EnhanceUiState::is_own_screen_hash(s.hash)));
        assert!(state.handle_open_target(OpenTarget::Enhance, "enhance", &mut ctx));
        assert!(
            ctx.shell
                .screens()
                .iter()
                .any(|s| EnhanceUiState::is_own_screen_hash(s.hash)),
            "pressing open after SmartEsc must reopen on the first press"
        );

        // BesetItem resolves stone & selectable socket from inventory/buttons rather than 0.
        assert!(state.handle_open_target(OpenTarget::Enhance, "beset", &mut ctx));
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_ENH_SOCKET_NEXT.into()),
            &mut ctx
        ));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_ENH_CONFIRM.into()), &mut ctx));

        // EpurateStone populates param2/param3 from bag/enhance materials rather than 0s.
        assert!(state.handle_open_target(OpenTarget::Enhance, "stoneepurate", &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_ENH_CONFIRM.into()), &mut ctx));

        // BaguaCompose populates item_ids from inventory items and owns 0x14f2_0c20.
        assert!(EnhanceUiState::is_own_screen_hash(
            LEGACY_BAGUA_COMPOSE_ENH_HASH
        ));
        assert!(state.handle_open_target(OpenTarget::Enhance, "compose", &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_ENH_CONFIRM.into()), &mut ctx));

        let sent = ctx.session.drain_outbound_packets();
        assert_eq!(sent.len(), 3);
        assert_eq!(
            sent[0],
            ClientPacket::ItemBeset(C2sItemBeset {
                param1: 777,
                param2: 803,
                param3: 2,
                param4: 0,
            })
        );
        assert_eq!(
            sent[1],
            ClientPacket::StoneEpurate(C2sStoneEpurate {
                param1: 777,
                param2: 803,
                param3: 801,
            })
        );
        match &sent[2] {
            ClientPacket::BaGuaSuit(pkt) => match pkt.as_ref() {
                C2sBaGuaSuit::Sub2 { item_ids, .. } => {
                    assert_eq!(item_ids[0], 777);
                    assert_eq!(item_ids[1], 803);
                    assert_eq!(item_ids[2], 801);
                    assert_eq!(item_ids[3], 802);
                }
                other => panic!("expected BaGuaSuit::Sub2, got {other:?}"),
            },
            other => panic!("expected BaGuaSuit, got {other:?}"),
        }
    }

    #[test]
    fn real_pak_enhance_screens_promote_widgets_sync_state_and_emit_zero_overlay() {
        let data_dir = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data");
        if !data_dir.is_dir() {
            return;
        }
        let mut pak_paths: Vec<PathBuf> = std::fs::read_dir(&data_dir)
            .expect("read data dir")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("pak"))
            })
            .collect();
        pak_paths.sort();
        let paks: Vec<PakArchive> = pak_paths
            .iter()
            .filter_map(|p| PakArchive::open(p).ok())
            .collect();

        let all_hashes = [
            LEGACY_ENHANCE_ITEM_HASH,
            LEGACY_ENHANCE_ITEM2_HASH,
            LEGACY_BESET_ITEM_HASH,
            LEGACY_BAGUA_COMPOSE_ENH_HASH,
            LEGACY_EQUIP_RECYCLE_HASH,
            LEGACY_EPURATE_STONE_HASH,
            LEGACY_COMPOSE_LINGSHI_HASH,
            LEGACY_COMMON_ENHANCE_HASH,
            LEGACY_EQUIP_EVOLUTION_HASH,
        ];
        for hash in all_hashes {
            assert!(
                paks.iter().any(|pak| pak.contains_hash(hash)),
                "shipped PAK must contain enhance hash {hash:#010x}"
            );
        }

        let client_path = data_dir.parent().expect("client root").to_path_buf();
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            if let Ok(archive) = PakArchive::open(pak_path) {
                vfs.add_package(archive);
            }
        }
        let vfs = Arc::new(vfs);
        let mut session = test_session_with_weapon(&vfs);
        let mut d = ProtocolDispatcher::new();
        let second_item = ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            778,
            0,
            0,
            2,
            1,
            0,
            ItemGridCoord::new(ROOM_BAG, 1, 0),
        )));
        let bytes = d.encode_s2c(&second_item).unwrap().to_vec();
        assert!(session.feed_network_frame(&bytes));
        let _ = session.drain_outbound_packets();

        let mut state = EnhanceUiState::default();
        let mut docs = Vec::new();
        state.load_layouts(&paks, &mut docs);
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let metrics = FixedMetrics { per_char: 7 };
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: Some(&vfs),
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };

        for hash in all_hashes {
            let doc = ctx
                .shell
                .loader()
                .by_hash(hash)
                .unwrap_or_else(|| panic!("PAK layout {hash:#010x} loaded into shell"));
            let root_idx = doc.root.expect("doc.root resolved");
            assert!(doc.sections.len() > 1, "{hash:#010x} has non-root widgets");
            assert_eq!(doc.sections[root_idx].parent_index, None);
        }

        let open_cases = [
            ("enhance", LEGACY_ENHANCE_ITEM_HASH),
            ("enhance2", LEGACY_ENHANCE_ITEM2_HASH),
            ("beset", LEGACY_BESET_ITEM_HASH),
            ("equiprecycle", LEGACY_EQUIP_RECYCLE_HASH),
            ("stoneepurate", LEGACY_EPURATE_STONE_HASH),
            ("lingshi", LEGACY_COMPOSE_LINGSHI_HASH),
            ("compose", LEGACY_BAGUA_COMPOSE_ENH_HASH),
            ("commonenhanceitem", LEGACY_COMMON_ENHANCE_HASH),
            ("equipevolution", LEGACY_EQUIP_EVOLUTION_HASH),
        ];

        for (target, hash) in open_cases {
            assert!(state.handle_open_target(OpenTarget::Enhance, target, &mut ctx));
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

            let class_of = |name: &str| {
                screen
                    .tree
                    .widget(
                        screen
                            .tree
                            .find(name)
                            .unwrap_or_else(|| panic!("missing {name} on {hash:#010x}")),
                    )
                    .unwrap()
                    .class
                    .clone()
            };
            let hidden_of = |name: &str| {
                screen
                    .tree
                    .widget(
                        screen
                            .tree
                            .find(name)
                            .unwrap_or_else(|| panic!("missing {name} on {hash:#010x}")),
                    )
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::HIDDEN)
            };

            match hash {
                LEGACY_ENHANCE_ITEM_HASH => {
                    for n in ["Item", "Stuff", "Stuff_Safe"] {
                        assert_eq!(class_of(n), WndClass::WndObjectBox, "{n} class");
                    }
                    assert_eq!(class_of("EnhanceNum"), WndClass::WndText);
                    assert_eq!(class_of("ClewTxt"), WndClass::WndText);
                    assert_eq!(class_of("EnhanceItemName"), WndClass::WndText);
                    assert_eq!(class_of("txtCostNum"), WndClass::WndText);
                    for cfg in ["CaptionString", "EnhanceClewInfo", "EnhanceEffect", "Sound"] {
                        assert!(
                            hidden_of(cfg),
                            "config section {cfg} must be hidden on {hash:#010x}"
                        );
                    }
                    let item_id = screen.tree.find("Item").unwrap();
                    assert_eq!(screen.tree.object_box_slot(item_id), Some(0));
                }
                LEGACY_ENHANCE_ITEM2_HASH | LEGACY_COMMON_ENHANCE_HASH => {
                    assert_eq!(class_of("Item"), WndClass::WndObjectBox);
                    let stuff_name = if hash == LEGACY_ENHANCE_ITEM2_HASH {
                        "Stuff_1"
                    } else {
                        "Stuffs"
                    };
                    assert_eq!(class_of(stuff_name), WndClass::WndObjectBox);
                    assert_eq!(class_of("objAwardRoom"), WndClass::WndObjectMatrix);
                    for n in ["txtItem", "txtInfo1", "txtTip"] {
                        assert_eq!(class_of(n), WndClass::WndText);
                    }
                    assert!(
                        hidden_of("btnCancel"),
                        "idle btnCancel must be hidden on {hash:#010x}"
                    );
                }
                LEGACY_BESET_ITEM_HASH => {
                    for n in ["Item", "Stuff"] {
                        assert_eq!(class_of(n), WndClass::WndObjectBox);
                    }
                    assert_eq!(class_of("EnhanceNum"), WndClass::WndText);
                    for cfg in ["EnhanceClewInfo", "EnhanceEffect", "Sound"] {
                        assert!(
                            hidden_of(cfg),
                            "config section {cfg} must be hidden on {hash:#010x}"
                        );
                    }
                }
                LEGACY_EQUIP_RECYCLE_HASH => {
                    for n in ["Item", "Stuff", "FbItemObj"] {
                        assert_eq!(class_of(n), WndClass::WndObjectBox);
                    }
                    for cfg in ["EffectPath", "Sound", "CoinCost", "MsgInfo"] {
                        assert!(
                            hidden_of(cfg),
                            "config section {cfg} must be hidden on {hash:#010x}"
                        );
                    }
                }
                LEGACY_EPURATE_STONE_HASH => {
                    for n in ["Item", "Stuff1", "Stuff2", "Stuff3"] {
                        assert_eq!(class_of(n), WndClass::WndObjectBox);
                    }
                    assert_eq!(class_of("AddOnBox"), WndClass::WndObjectMatrix);
                    assert_eq!(class_of("EnhanceNum"), WndClass::WndText);
                    for cfg in ["EnhanceClewInfo", "EnhanceEffect", "Sound"] {
                        assert!(
                            hidden_of(cfg),
                            "config section {cfg} must be hidden on {hash:#010x}"
                        );
                    }
                }
                LEGACY_COMPOSE_LINGSHI_HASH => {
                    let list_id = screen
                        .tree
                        .find("ListRecipe_List")
                        .expect("ListRecipe_List");
                    let container_id = screen.tree.find("ListRecipe").expect("ListRecipe");
                    let list_w = screen.tree.widget(list_id).unwrap();
                    assert_eq!(list_w.class, WndClass::WndList);
                    assert_eq!(list_w.parent, Some(container_id));
                    assert!(screen.tree.list_model(list_id).is_some());
                    assert_eq!(class_of("objProduct"), WndClass::WndObjectBox);
                    for cfg in ["Sound", "ClewInfoPos"] {
                        assert!(
                            hidden_of(cfg),
                            "config section {cfg} must be hidden on {hash:#010x}"
                        );
                    }
                    let product_id = screen.tree.find("objProduct").unwrap();
                    assert_eq!(screen.tree.object_box_slot(product_id), Some(0));
                }
                LEGACY_EQUIP_EVOLUTION_HASH => {
                    for n in ["MainItem", "GainItem"] {
                        assert_eq!(class_of(n), WndClass::WndObjectBox);
                    }
                    assert_eq!(class_of("msgInfoList"), WndClass::WndList);
                    for cfg in ["ConfirmInfoTxt", "ErrorInfoTxt", "TitleTxt"] {
                        assert!(
                            hidden_of(cfg),
                            "config section {cfg} must be hidden on {hash:#010x}"
                        );
                    }
                    let main_item_id = screen.tree.find("MainItem").unwrap();
                    assert_eq!(screen.tree.object_box_slot(main_item_id), Some(0));
                }
                LEGACY_BAGUA_COMPOSE_ENH_HASH => {
                    assert_eq!(class_of("ObjStuff"), WndClass::WndObjectBox);
                    assert_eq!(class_of("ObjAddon_0"), WndClass::WndObjectBox);
                    assert_eq!(class_of("DescriptionList"), WndClass::WndList);
                    assert!(
                        hidden_of("BtnCancelCompose"),
                        "idle BtnCancelCompose must be hidden on {hash:#010x}"
                    );
                    for cfg in ["InfoMsg", "ImgStuffPath"] {
                        assert!(
                            hidden_of(cfg),
                            "config section {cfg} must be hidden on {hash:#010x}"
                        );
                    }
                    let stuff_id = screen.tree.find("ObjStuff").unwrap();
                    assert_eq!(screen.tree.object_box_slot(stuff_id), Some(0));
                }
                _ => unreachable!(),
            }

            let real = jx2_ui::render::build_draw_list_at(&screen.tree, 0);
            assert!(
                real.texts().count() > 0,
                "real PAK screen {hash:#010x} must emit real WndText/WndList items"
            );
            let mut overlay = DrawList::default();
            state.draw_screen_overlay(
                screen,
                &mut overlay,
                (800, 600),
                ctx.session,
                PointI::default(),
                &metrics,
            );
            assert_eq!(
                overlay.quads().count(),
                0,
                "overlay quads must be 0 on {hash:#010x}"
            );
            assert_eq!(
                overlay.texts().count(),
                0,
                "overlay texts must be 0 on {hash:#010x}"
            );
        }

        // Clicking Item and EnhanceNum on 0x7148_31e1 cycles selection/mode without changing widget classes.
        assert!(state.handle_open_target(OpenTarget::Enhance, "enhance", &mut ctx));
        state.tick(&mut ctx, &metrics);
        let (item_center, num_center) = {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_ENHANCE_ITEM_HASH)
                .expect("EnhanceItem open");
            let item_w = screen
                .tree
                .widget(screen.tree.find("Item").expect("Item"))
                .unwrap();
            let num_w = screen
                .tree
                .widget(screen.tree.find("EnhanceNum").expect("EnhanceNum"))
                .unwrap();
            assert!(
                item_w.absolute.width > 0 && item_w.absolute.height > 0,
                "Item rect: {:?}",
                item_w.absolute
            );
            assert!(
                num_w.absolute.width > 0 && num_w.absolute.height > 0,
                "EnhanceNum rect: {:?}",
                num_w.absolute
            );
            (
                (
                    item_w.absolute.x as f32 + item_w.absolute.width as f32 / 2.0,
                    item_w.absolute.y as f32 + item_w.absolute.height as f32 / 2.0,
                ),
                (
                    num_w.absolute.x as f32 + num_w.absolute.width as f32 / 2.0,
                    num_w.absolute.y as f32 + num_w.absolute.height as f32 / 2.0,
                ),
            )
        };

        let before_item = state.selected_item_id;
        let before_mode = state.enhance_mode_idx;
        assert!(state.on_input(
            &InputEvent::MouseUp {
                button: MouseButton::Left,
                logical: item_center,
            },
            &mut ctx,
            &mut ShellResult::default(),
        ));
        assert_ne!(
            state.selected_item_id, before_item,
            "clicking Item must cycle selected item"
        );
        assert!(state.on_input(
            &InputEvent::MouseUp {
                button: MouseButton::Left,
                logical: num_center,
            },
            &mut ctx,
            &mut ShellResult::default(),
        ));
        assert_eq!(
            state.enhance_mode_idx,
            (before_mode + 1) % ENHANCE_MODES.len(),
            "clicking EnhanceNum must cycle enhance mode"
        );

        let screen = ctx
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_ENHANCE_ITEM_HASH)
            .expect("EnhanceItem still open");
        let item_class = &screen
            .tree
            .widget(screen.tree.find("Item").unwrap())
            .unwrap()
            .class;
        let num_class = &screen
            .tree
            .widget(screen.tree.find("EnhanceNum").unwrap())
            .unwrap()
            .class;
        assert_eq!(item_class, &WndClass::WndObjectBox);
        assert_eq!(num_class, &WndClass::WndText);
    }

    #[test]
    fn on_open_ui_routes_all_13_ids_and_ignores_0x0c() {
        let Some(vfs) = real_test_vfs() else {
            return;
        };
        let mut state = EnhanceUiState::default();
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut session = test_session_with_weapon(&vfs);
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: Some(&vfs),
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };

        let cases: [(u16, ActiveEnhanceScreen, Option<i8>); 13] = [
            (
                S2cOpenUiSync::UI_ID_INLAY,
                ActiveEnhanceScreen::BesetItem,
                None,
            ),
            (
                S2cOpenUiSync::UI_ID_YAOSHI_COMPOSE,
                ActiveEnhanceScreen::BaguaCompose,
                None,
            ),
            (
                S2cOpenUiSync::UI_ID_MATERIAL_EPURATE,
                ActiveEnhanceScreen::EpurateStone,
                None,
            ),
            (
                S2cOpenUiSync::UI_ID_ITEM_ENHANCE_0,
                ActiveEnhanceScreen::EnhanceItem,
                Some(0),
            ),
            (
                S2cOpenUiSync::UI_ID_MYSTIC_EXTRACT,
                ActiveEnhanceScreen::EpurateStone,
                None,
            ),
            (
                S2cOpenUiSync::UI_ID_ITEM_ENHANCE_1,
                ActiveEnhanceScreen::EnhanceItem,
                Some(1),
            ),
            (
                S2cOpenUiSync::UI_ID_ITEM_ENHANCE_2,
                ActiveEnhanceScreen::EnhanceItem,
                Some(-1),
            ),
            (
                S2cOpenUiSync::UI_ID_BAGUA_DISPERSE,
                ActiveEnhanceScreen::BaguaDisperse,
                None,
            ),
            (
                S2cOpenUiSync::UI_ID_LUCKY_ENHANCE,
                ActiveEnhanceScreen::LuckyEnhance,
                None,
            ),
            (
                S2cOpenUiSync::UI_ID_ITEM_ENHANCE_3,
                ActiveEnhanceScreen::EnhanceItem,
                Some(-3),
            ),
            (
                S2cOpenUiSync::UI_ID_ITEM_ENHANCE_4,
                ActiveEnhanceScreen::EnhanceItem,
                Some(3),
            ),
            (
                S2cOpenUiSync::UI_ID_KNIFE_STONE,
                ActiveEnhanceScreen::KnifeStone,
                None,
            ),
            (
                S2cOpenUiSync::UI_ID_ITEM_ENHANCE_5,
                ActiveEnhanceScreen::EnhanceItem,
                Some(-4),
            ),
        ];
        for (ui_id, expected_screen, expected_mode) in cases {
            assert!(state.on_open_ui(S2cOpenUiSync::new(ui_id, 0), &mut ctx));
            assert_eq!(state.active_screen, Some(expected_screen));
            if let Some(mode) = expected_mode {
                assert_eq!(state.selected_mode().mode_code(), mode);
            }
            let top_hash = ctx
                .shell
                .screens()
                .iter()
                .rev()
                .find(|s| EnhanceUiState::is_own_screen_hash(s.hash))
                .map(|s| s.hash);
            assert_eq!(
                top_hash,
                Some(EnhanceUiState::preferred_hashes_for(expected_screen).1)
            );
        }

        for (ui_id, title_name) in [
            (S2cOpenUiSync::UI_ID_BAGUA_DISPERSE, "WndTitle"),
            (S2cOpenUiSync::UI_ID_LUCKY_ENHANCE, "txtTitle"),
            (S2cOpenUiSync::UI_ID_KNIFE_STONE, "WndTitle"),
        ] {
            assert!(state.on_open_ui(S2cOpenUiSync::new(ui_id, 0), &mut ctx));
            let (_, fallback_hash) =
                EnhanceUiState::preferred_hashes_for(state.active_screen.unwrap());
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == fallback_hash)
                .expect("fallback screen open");
            let title_id = screen.tree.find(title_name).expect(title_name);
            let title_text = screen
                .tree
                .widget(title_id)
                .unwrap()
                .props
                .get_text("$Text")
                .unwrap_or_default();
            assert!(
                title_text.contains("Item #777"),
                "fallback {title_name} on {fallback_hash:#010x} must carry synced Item #777 text, got: {title_text:?}"
            );
        }

        let active_before = state.active_screen;
        for ui_id in [
            S2cOpenUiSync::UI_ID_SWORD_COLLECTOR,
            S2cOpenUiSync::UI_ID_SKILL,
            S2cOpenUiSync::UI_ID_NOOP_0D,
            S2cOpenUiSync::UI_ID_NOOP_11,
        ] {
            assert!(!state.on_open_ui(S2cOpenUiSync::new(ui_id, 0), &mut ctx));
            assert_eq!(state.active_screen, active_before);
        }
    }

    #[test]
    fn handle_open_target_routes_all_14_lua_targets() {
        let Some(vfs) = real_test_vfs() else {
            return;
        };
        let mut state = EnhanceUiState::default();
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut session = test_session_with_weapon(&vfs);
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: Some(&vfs),
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };

        let targets = [
            ("enhance", ActiveEnhanceScreen::EnhanceItem),
            ("itemenhance", ActiveEnhanceScreen::EnhanceItem),
            ("enhance2", ActiveEnhanceScreen::EnhanceItem2),
            ("EnhanceItem2", ActiveEnhanceScreen::EnhanceItem2),
            ("CommonEnhanceItem", ActiveEnhanceScreen::CommonEnhance),
            ("EquipEvolution", ActiveEnhanceScreen::EquipEvolution),
            ("EquipRecycle", ActiveEnhanceScreen::EquipRecycle),
            ("equrate", ActiveEnhanceScreen::EpurateStone),
            ("stoneepurate", ActiveEnhanceScreen::EpurateStone),
            ("stuffepurate", ActiveEnhanceScreen::EpurateStuff),
            ("lingshi", ActiveEnhanceScreen::ComposeLingShi),
            ("ling_shi", ActiveEnhanceScreen::ComposeLingShi),
            ("beset", ActiveEnhanceScreen::BesetItem),
            ("compose", ActiveEnhanceScreen::BaguaCompose),
        ];
        for (raw_target, expected_screen) in targets {
            state.close_all_enhance_screens(ctx.shell);
            assert!(state.handle_open_target(OpenTarget::Enhance, raw_target, &mut ctx));
            assert_eq!(state.active_screen, Some(expected_screen));
        }
    }

    #[test]
    fn pak_z_order_keeps_primary_buttons_clickable() {
        let data_dir = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data");
        if !data_dir.is_dir() {
            return;
        }
        let Some(vfs) = real_test_vfs() else {
            return;
        };
        let mut paks = Vec::new();
        for name in ["update_c.pak", "ui.pak"] {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, name);
            if let Ok(pak) = PakArchive::open(pak_path) {
                paks.push(pak);
            }
        }
        if paks.len() < 2 {
            return;
        }

        let mut state = EnhanceUiState::default();
        let mut docs = Vec::new();
        state.load_layouts(&paks, &mut docs);
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut session = test_session_with_weapon(&vfs);
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: Some(&vfs),
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };

        let open_cases: [(u16, u32, &[&str]); 3] = [
            (
                S2cOpenUiSync::UI_ID_BAGUA_DISPERSE,
                LEGACY_BAGUA_DISPERSE_HASH,
                &["BtnStartDepose", "BaguaItemBox"],
            ),
            (
                S2cOpenUiSync::UI_ID_LUCKY_ENHANCE,
                LEGACY_LUCKY_ENHANCE_HASH,
                &["Confirm", "Stuff1", "Stuff2"],
            ),
            (
                S2cOpenUiSync::UI_ID_KNIFE_STONE,
                LEGACY_KNIFE_STONE_HASH,
                &["Confirm", "KnifeItemName", "FinishResultTxt"],
            ),
        ];
        for (ui_id, expected_hash, expected_widgets) in open_cases {
            assert!(state.on_open_ui(S2cOpenUiSync::new(ui_id, 0), &mut ctx));
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == expected_hash)
                .unwrap_or_else(|| panic!("expected screen {expected_hash:#010x} open"));
            assert_eq!(screen.hash, expected_hash);
            for name in expected_widgets {
                assert!(
                    screen.tree.find(name).is_some(),
                    "expected widget {name} on {expected_hash:#010x}"
                );
            }
        }

        assert!(state.on_open_ui(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_INLAY, 0), &mut ctx));
        {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_BESET_ITEM_HASH)
                .expect("beset screen open");
            for name in ["Confirm", "Cancel"] {
                let id = screen.tree.find(name).expect(name);
                let r = screen.tree.widget(id).unwrap().absolute;
                let center = PointI::new(r.x + r.width / 2, r.y + r.height / 2);
                assert_eq!(
                    screen.tree.hit_test_interactive(center),
                    Some(id),
                    "{name} hit"
                );
            }
        }

        assert!(state.on_open_ui(
            S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_MYSTIC_EXTRACT, 0),
            &mut ctx
        ));
        {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_EPURATE_STONE_HASH)
                .expect("epurate stone screen open");
            let id = screen.tree.find("EnhanceNum").expect("EnhanceNum");
            let r = screen.tree.widget(id).unwrap().absolute;
            let center = PointI::new(r.x + r.width / 2, r.y + r.height / 2);
            assert_eq!(
                screen.tree.hit_test_interactive(center),
                Some(id),
                "EnhanceNum hit"
            );
        }

        for (raw_target, hash) in [
            ("enhance2", LEGACY_ENHANCE_ITEM2_HASH),
            ("commonenhanceitem", LEGACY_COMMON_ENHANCE_HASH),
        ] {
            state.close_all_enhance_screens(ctx.shell);
            assert!(state.handle_open_target(OpenTarget::Enhance, raw_target, &mut ctx));
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == hash)
                .unwrap_or_else(|| panic!("expected {hash:#010x} open"));
            let btn_id = screen.tree.find("btnStart").expect("btnStart");
            let root = screen.tree.widget(screen.root).unwrap().absolute;
            let btn = screen.tree.widget(btn_id).unwrap().absolute;
            let point = PointI::new(root.x + 60, btn.y + btn.height / 2);
            assert_eq!(
                screen.tree.hit_test_interactive(point),
                Some(btn_id),
                "btnStart overlap hit on {hash:#010x}"
            );
        }

        state.close_all_enhance_screens(ctx.shell);
        assert!(state.handle_open_target(OpenTarget::Enhance, "compose", &mut ctx));
        {
            let screen = ctx
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_BAGUA_COMPOSE_ENH_HASH)
                .expect("bagua compose screen open");
            let id = screen
                .tree
                .find("BtnStartCompose")
                .expect("BtnStartCompose");
            let r = screen.tree.widget(id).unwrap().absolute;
            let center = PointI::new(r.x + r.width / 2, r.y + r.height / 2);
            assert_eq!(
                screen.tree.hit_test_interactive(center),
                Some(id),
                "BtnStartCompose hit"
            );
        }
    }

    #[test]
    fn enhance_mode_notify_matches_jx2_item_sub_opcodes() {
        for mode_code in [0, 1, 2, 3, -1, -3, -4] {
            let mode = EnhanceActionMode::from_mode_code(mode_code)
                .expect("mode_code must map to EnhanceActionMode");
            let pkt = enhance_mode_notify(mode, 777);
            assert_eq!(pkt.sub_opcode, mode.notify_sub_opcode());
            assert_eq!(pkt.param, 777);
        }
    }
}
