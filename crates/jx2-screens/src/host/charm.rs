use super::{
    close_screen_by_hash, open_preferred_world_screen, sprite_exists_in_pak,
    ui_helpers::prepare_legacy_parity_doc, ui_helpers::set_text_prop, ParityModuleCtx,
    ParityScreenModule,
};
use crate::{
    minimap::{set_widget_button, strip_missing_sprites},
    script_bridge::OpenTarget,
};
use jx2_app::{GameSession, GameSessionParityExt};
use jx2_ui::{
    layout::{RawValue, WndClass},
    parse_layout,
    render::PakSpriteSource,
    widgets::{
        list::{ListModel, ListSpec},
        TextMetrics,
    },
    DawnUiShell, LayoutDoc, OpenScreen, UiAction,
};
use jx2_vfs::PakArchive;
use std::{cell::RefCell, rc::Rc};

pub const LEGACY_CHARM_FRAME_HASH: u32 = 0xddac_3226; // \ui\第三版\m魅力-框架.ini
pub const LEGACY_CHARM_MAIN_HASH: u32 = 0x9a13_82f9; // \ui\第三版\m魅力-总览.ini
pub const LEGACY_CHARM_RANK_HASH: u32 = 0x6890_f23a; // \ui\第三版\m魅力-排名.ini
pub(crate) const CHARM_FRAME_PANEL_HASH: u32 = 0x4A58_3743;
pub(crate) const CHARM_MAIN_PANEL_HASH: u32 = 0x4A58_3744;
pub(crate) const CHARM_RANK_PANEL_HASH: u32 = 0x4A58_3745;

const SCRIPT_CHARM_CLOSE: &str = "__jx2_charm_close()";
const SCRIPT_CHARM_TAB_MAIN: &str = "__jx2_charm_tab_main()";
const SCRIPT_CHARM_TAB_RANK: &str = "__jx2_charm_tab_rank()";
const SCRIPT_CHARM_SHOP: &str = "__jx2_charm_shop()";
const SCRIPT_CHARM_RANK_AWARD: &str = "__jx2_charm_rank_award()";
const SCRIPT_CHARM_RANK_DESC: &str = "__jx2_charm_rank_desc()";

const CHARM_FRAME_PANEL_INI: &[u8] = b"\
[Main]\n._WndType=WndImage\nLeft=200\nTop=60\nWidth=356\nHeight=453\n\
[btnClose]\n._WndType=WndButton\n._Parent=Main\nLeft=308\nTop=6\nWidth=24\nHeight=19\n\
[btnPageTab_0]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=34\nTop=25\nWidth=80\nHeight=25\n$Label=Main\n\
[btnPageTab_1]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=119\nTop=25\nWidth=80\nHeight=25\n$Label=Rank\n";
const CHARM_MAIN_PANEL_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=220\nTop=132\nWidth=336\nHeight=376\n\
[GeneralView_txtTotalPoint]\n._WndType=WndText\n._Parent=Main\nLeft=10\nTop=10\nWidth=200\nHeight=20\n\
[GeneralView_txtCanUsedPoint]\n._WndType=WndText\n._Parent=Main\nLeft=10\nTop=34\nWidth=200\nHeight=20\n\
[GeneralView_txtLevelTitle]\n._WndType=WndText\n._Parent=Main\nLeft=10\nTop=58\nWidth=200\nHeight=20\n\
[GeneralView_processBar_Label]\n._WndType=WndText\n._Parent=Main\nLeft=10\nTop=82\nWidth=200\nHeight=20\n\
[DetailView_txtPoint]\n._WndType=WndText\n._Parent=Main\nLeft=10\nTop=110\nWidth=260\nHeight=20\n\
[Description_richText]\n._WndType=WndRichText\n._Parent=Main\nLeft=10\nTop=138\nWidth=300\nHeight=180\n\
[Toolbar_btnShop]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=10\nTop=330\nWidth=80\nHeight=22\n$Label=Shop\n\
[Toolbar_btnRankAward]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=100\nTop=330\nWidth=90\nHeight=22\n$Label=Reward\n";
const CHARM_RANK_PANEL_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=220\nTop=132\nWidth=336\nHeight=376\n\
[RankTitle_txtTime]\n._WndType=WndText\n._Parent=Main\nLeft=10\nTop=10\nWidth=260\nHeight=20\n\
[RankList_listPlayer]\n._WndType=WndList\n._Parent=Main\nLeft=2\nTop=36\nWidth=140\nHeight=280\n\
[RankList_listRank]\n._WndType=WndList\n._Parent=Main\nLeft=146\nTop=36\nWidth=130\nHeight=280\n\
[btnDesc]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=10\nTop=330\nWidth=80\nHeight=22\n$Label=Desc\n\
[btnRankAward]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=100\nTop=330\nWidth=90\nHeight=22\n$Label=Reward\n";

pub fn prepare_charm_frame_pak_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, LEGACY_CHARM_FRAME_HASH);
    let sys_idx = doc.index_of("wndSystem");
    let tab_idx = doc.index_of("wndTabBar");
    for (name, parent) in [
        ("btnHelp", sys_idx),
        ("btnClose", sys_idx),
        ("txtTitle", sys_idx),
        ("btnPageTab_0", tab_idx),
        ("btnPageTab_1", tab_idx),
    ] {
        if let (Some(ci), Some(pi)) = (doc.index_of(name), parent) {
            doc.sections[ci].parent_index = Some(pi);
            doc.sections[ci].implicit_parent = false;
        }
    }
    if let Some(ti) = tab_idx {
        let sec = &mut doc.sections[ti];
        for bag in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
            bag.insert("LayOut_Orientation", RawValue::text("Horizontal"));
        }
    }
    doc
}

pub fn prepare_charm_main_pak_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, LEGACY_CHARM_MAIN_HASH);
    for sec in &mut doc.sections {
        if sec.name.eq_ignore_ascii_case("Main") {
            for bag in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
                for (key, value) in [
                    ("Left", "220"),
                    ("Top", "132"),
                    ("Width", "336"),
                    ("Height", "376"),
                ] {
                    bag.insert(key, RawValue::text(value));
                }
            }
        } else if sec.name.eq_ignore_ascii_case("Description_richText") {
            sec.class = WndClass::WndRichText;
            for bag in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
                bag.insert("._WndType", RawValue::text("WndRichText"));
            }
        } else if sec
            .name
            .eq_ignore_ascii_case("GeneralView_processBar_Label")
        {
            sec.class = WndClass::WndText;
            for bag in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
                bag.insert("._WndType", RawValue::text("WndText"));
            }
        }
    }
    doc
}

pub fn prepare_charm_rank_pak_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, LEGACY_CHARM_RANK_HASH);
    for sec in &mut doc.sections {
        if sec.name.eq_ignore_ascii_case("Main") {
            for bag in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
                for (key, value) in [
                    ("Left", "220"),
                    ("Top", "132"),
                    ("Width", "336"),
                    ("Height", "376"),
                ] {
                    bag.insert(key, RawValue::text(value));
                }
            }
        } else if sec.name.eq_ignore_ascii_case("RankList_listPlayer")
            || sec.name.eq_ignore_ascii_case("RankList_listRank")
        {
            let is_rank = sec.name.eq_ignore_ascii_case("RankList_listRank");
            sec.class = WndClass::WndList;
            for bag in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
                bag.insert("._WndType", RawValue::text("WndList"));
                if is_rank {
                    bag.insert("Left", RawValue::text("146"));
                    bag.insert("Width", RawValue::text("130"));
                }
            }
        } else if matches!(
            sec.name.as_ref(),
            "RankNameData" | "RankTitleData" | "Description"
        ) {
            for bag in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
                bag.insert("Hide", RawValue::text("1"));
            }
        }
    }
    doc
}

#[derive(Default)]
pub(crate) struct CharmUiState {
    active_tab: u8,
    status_banner: Option<String>,
}

impl CharmUiState {
    fn is_frame(hash: u32) -> bool {
        matches!(hash, LEGACY_CHARM_FRAME_HASH | CHARM_FRAME_PANEL_HASH)
    }
    fn is_main(hash: u32) -> bool {
        matches!(hash, LEGACY_CHARM_MAIN_HASH | CHARM_MAIN_PANEL_HASH)
    }
    fn is_rank(hash: u32) -> bool {
        matches!(hash, LEGACY_CHARM_RANK_HASH | CHARM_RANK_PANEL_HASH)
    }
    fn is_any(hash: u32) -> bool {
        Self::is_frame(hash) || Self::is_main(hash) || Self::is_rank(hash)
    }
    fn close_pages(shell: &mut DawnUiShell) {
        for hash in [
            LEGACY_CHARM_MAIN_HASH,
            CHARM_MAIN_PANEL_HASH,
            LEGACY_CHARM_RANK_HASH,
            CHARM_RANK_PANEL_HASH,
        ] {
            close_screen_by_hash(shell, hash);
        }
    }
    fn close(&mut self, shell: &mut DawnUiShell) {
        for hash in [
            LEGACY_CHARM_FRAME_HASH,
            CHARM_FRAME_PANEL_HASH,
            LEGACY_CHARM_MAIN_HASH,
            CHARM_MAIN_PANEL_HASH,
            LEGACY_CHARM_RANK_HASH,
            CHARM_RANK_PANEL_HASH,
        ] {
            close_screen_by_hash(shell, hash);
        }
        self.reset();
    }
    fn open_active_page(&mut self, ctx: &mut ParityModuleCtx<'_>) {
        Self::close_pages(ctx.shell);
        let (legacy, fallback) = if self.active_tab == 1 {
            (LEGACY_CHARM_RANK_HASH, CHARM_RANK_PANEL_HASH)
        } else {
            self.active_tab = 0;
            (LEGACY_CHARM_MAIN_HASH, CHARM_MAIN_PANEL_HASH)
        };
        open_preferred_world_screen(
            ctx.shell,
            ctx.pak_source,
            ctx.audio,
            legacy,
            fallback,
            false,
        );
    }
    fn sync_charm_widgets(&self, shell: &mut DawnUiShell, session: &GameSession) {
        let view = session.charm_view();
        let c = &view.state.categories;
        if let Some(screen) = shell
            .screens_mut()
            .iter_mut()
            .find(|s| Self::is_main(s.hash))
        {
            set_text_prop(
                screen,
                "GeneralView_txtTotalPoint",
                &view.state.total.to_string(),
            );
            set_text_prop(
                screen,
                "GeneralView_txtCanUsedPoint",
                &view.state.categories[0].to_string(),
            );
            let level_title = view
                .level_row
                .as_deref()
                .and_then(|r| r.get(1))
                .cloned()
                .unwrap_or_else(|| format!("Rank {}", view.state.rank));
            set_text_prop(screen, "GeneralView_txtLevelTitle", &level_title);
            set_text_prop(
                screen,
                "GeneralView_processBar_Label",
                &format!("{} ({} tiers)", view.state.total, view.level_table_rows),
            );
            set_text_prop(
                screen,
                "DetailView_txtPoint",
                &format!("{}/{}/{}/{}/{}", c[0], c[1], c[2], c[3], c[4]),
            );
            let desc = self.status_banner.clone().unwrap_or_else(|| {
                let rank_label = view
                    .rank_row
                    .as_deref()
                    .and_then(|r| r.get(1))
                    .cloned()
                    .unwrap_or_else(|| format!("Rank {}", view.state.rank));
                format!(
                    "Total charm {} | {} | {} tiers / {} rank rows",
                    view.state.total, rank_label, view.level_table_rows, view.rank_table_rows
                )
            });
            set_text_prop(screen, "Description_richText", &desc);
        }
        if let Some(screen) = shell
            .screens_mut()
            .iter_mut()
            .find(|s| Self::is_rank(s.hash))
        {
            set_text_prop(
                screen,
                "RankTitle_txtTime",
                &format!("Rank {} ({} rows)", view.state.rank, view.rank_table_rows),
            );
            let player_rows = vec![
                format!("Self - Charm {}", view.state.total),
                format!("Rank {}", view.state.rank),
                format!("{}/{}/{}/{}/{}", c[0], c[1], c[2], c[3], c[4]),
            ];
            let rank_rows = view
                .rank_row
                .as_ref()
                .map(|row| {
                    row.iter()
                        .filter(|cell| !cell.trim().is_empty())
                        .cloned()
                        .collect::<Vec<_>>()
                })
                .filter(|rows| !rows.is_empty())
                .unwrap_or_else(|| {
                    vec![
                        format!("#{} {}", view.state.rank, view.state.total),
                        format!("Rank table: {} rows", view.rank_table_rows),
                    ]
                });
            for (name, rows) in [
                ("RankList_listPlayer", player_rows),
                ("RankList_listRank", rank_rows),
            ] {
                if let Some(id) = screen.tree.find(name) {
                    let height = screen
                        .tree
                        .widget(id)
                        .map(|w| w.local.height.max(1))
                        .unwrap_or(200);
                    screen.set_list_model(id, ListModel::new(ListSpec::default(), rows, height));
                }
            }
        }
    }
}

impl ParityScreenModule for CharmUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(CHARM_FRAME_PANEL_INI, CHARM_FRAME_PANEL_HASH));
        docs.push(parse_layout(CHARM_MAIN_PANEL_INI, CHARM_MAIN_PANEL_HASH));
        docs.push(parse_layout(CHARM_RANK_PANEL_INI, CHARM_RANK_PANEL_HASH));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        for hash in [
            LEGACY_CHARM_FRAME_HASH,
            LEGACY_CHARM_MAIN_HASH,
            LEGACY_CHARM_RANK_HASH,
        ] {
            if let Some(doc) = archives
                .iter()
                .find(|pak| pak.contains_hash(hash))
                .and_then(|pak| jx2_ui::load_layout_from_pak(pak, hash).ok())
            {
                docs.push(if hash == LEGACY_CHARM_FRAME_HASH {
                    prepare_charm_frame_pak_doc(&doc)
                } else if hash == LEGACY_CHARM_MAIN_HASH {
                    prepare_charm_main_pak_doc(&doc)
                } else {
                    prepare_charm_rank_pak_doc(&doc)
                });
            }
        }
    }

    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        if Self::is_frame(screen.hash) {
            set_widget_button(screen, "btnClose", Some(SCRIPT_CHARM_CLOSE));
            set_widget_button(screen, "btnPageTab_0", Some(SCRIPT_CHARM_TAB_MAIN));
            set_widget_button(screen, "btnPageTab_1", Some(SCRIPT_CHARM_TAB_RANK));
        } else if Self::is_main(screen.hash) {
            set_widget_button(screen, "Toolbar_btnShop", Some(SCRIPT_CHARM_SHOP));
            set_widget_button(
                screen,
                "Toolbar_btnRankAward",
                Some(SCRIPT_CHARM_RANK_AWARD),
            );
        } else if Self::is_rank(screen.hash) {
            set_widget_button(screen, "btnRankAward", Some(SCRIPT_CHARM_RANK_AWARD));
            set_widget_button(screen, "btnDesc", Some(SCRIPT_CHARM_RANK_DESC));
        } else {
            return;
        }
        strip_missing_sprites(screen, |hash| sprite_exists_in_pak(pak_source, hash));
    }

    fn hides_party_hud(&self, screen: &OpenScreen) -> bool {
        Self::is_any(screen.hash)
    }

    fn handle_open_target(
        &mut self,
        target: OpenTarget,
        _raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        if target != OpenTarget::Charm {
            return false;
        }
        if ctx.shell.screens().iter().any(|s| Self::is_any(s.hash)) {
            self.close(ctx.shell);
        } else {
            open_preferred_world_screen(
                ctx.shell,
                ctx.pak_source,
                ctx.audio,
                LEGACY_CHARM_FRAME_HASH,
                CHARM_FRAME_PANEL_HASH,
                false,
            );
            self.open_active_page(ctx);
            self.sync_charm_widgets(ctx.shell, ctx.session);
        }
        true
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let UiAction::RunScript(script) = action else {
            return false;
        };
        match script.as_str() {
            SCRIPT_CHARM_CLOSE => {
                self.close(ctx.shell);
                return true;
            }
            SCRIPT_CHARM_TAB_MAIN => {
                self.active_tab = 0;
                self.open_active_page(ctx);
            }
            SCRIPT_CHARM_TAB_RANK => {
                self.active_tab = 1;
                self.open_active_page(ctx);
            }
            SCRIPT_CHARM_RANK_AWARD => {
                ctx.session.send_charm_action(0x59);
                self.status_banner = Some("Rank reward request sent".into());
            }
            SCRIPT_CHARM_SHOP => {
                self.status_banner = Some("Charm shop not opened by legacy script".into());
            }
            SCRIPT_CHARM_RANK_DESC => {
                self.status_banner =
                    Some("Top 3 monthly charm ranks receive Phong Hoa awards".into());
            }
            _ => return false,
        }
        self.sync_charm_widgets(ctx.shell, ctx.session);
        true
    }

    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        if ctx.shell.screens().iter().any(|s| Self::is_any(s.hash)) {
            self.sync_charm_widgets(ctx.shell, ctx.session);
        }
    }

    fn reset(&mut self) {
        self.active_tab = 0;
        self.status_banner = None;
    }
}
