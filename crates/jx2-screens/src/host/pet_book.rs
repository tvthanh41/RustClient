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
use jx2_item::ItemKey;
use jx2_protocol::{C2sNotify, C2sNotifyEnvelope};
use jx2_ui::{
    layout::{RawValue, WndClass},
    parse_layout,
    render::PakSpriteSource,
    widgets::TextMetrics,
    DawnUiShell, LayoutDoc, OpenScreen, UiAction,
};
use jx2_vfs::PakArchive;
use std::{cell::RefCell, rc::Rc};

pub const LEGACY_PET_BOOK_HASH: u32 = 0xd909_3900; // \ui\第三版\宠物修书.ini
pub(crate) const PET_BOOK_PANEL_HASH: u32 = 0x4A58_3746;

const SCRIPT_PET_BOOK_CLOSE: &str = "__jx2_pet_book_close()";
const SCRIPT_PET_BOOK_START: &str = "__jx2_pet_book_start()";
const SCRIPT_PET_BOOK_HELP: &str = "__jx2_pet_book_help()";

const PET_BOOK_PANEL_INI: &[u8] = b"\
[Main]\n._WndType=WndImage\nLeft=1\nTop=56\nWidth=232\nHeight=391\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=44\nTop=8\nWidth=110\nHeight=15\n$Text=Pet Book\n\
[txtSecretname]\n._WndType=WndText\n._Parent=Main\nLeft=61\nTop=165\nWidth=120\nHeight=14\n\
[txtNeedTime]\n._WndType=WndText\n._Parent=Main\nLeft=12\nTop=250\nWidth=210\nHeight=24\n\
[txtDescribe]\n._WndType=WndText\n._Parent=Main\nLeft=12\nTop=275\nWidth=210\nHeight=66\n\
[txtOptMsg]\n._WndType=WndText\n._Parent=Main\nLeft=0\nTop=343\nWidth=230\nHeight=12\n\
[Items]\n._WndType=WndObjectBox\n._Parent=Main\nLeft=13\nTop=205\nWidth=40\nHeight=40\n\
[btnStart]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=42\nTop=361\nWidth=67\nHeight=21\n$Label=Start\n\
[btnQuit]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=118\nTop=361\nWidth=67\nHeight=21\n$Label=Quit\n\
[BtnHelp]\n._WndType=WndButton\n._Parent=Main\nLeft=187\nTop=5\nWidth=17\nHeight=17\n\
[BtnClose]\n._WndType=WndButton\n._Parent=Main\nLeft=207\nTop=5\nWidth=23\nHeight=19\n";

pub fn prepare_pet_book_pak_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, LEGACY_PET_BOOK_HASH);
    for sec in &mut doc.sections {
        let promoted = match sec.name.as_ref() {
            "Main" => Some((WndClass::WndImage, "WndImage")),
            "WndTitle" | "txtOptMsg" => Some((WndClass::WndText, "WndText")),
            "Items" => Some((WndClass::WndObjectBox, "WndObjectBox")),
            _ => None,
        };
        if let Some((class, type_name)) = promoted {
            sec.class = class;
            for bag in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
                bag.insert("._WndType", RawValue::text(type_name));
            }
        }
        let height = match sec.name.as_ref() {
            "txtNeedTime" => Some("24"),
            "txtDescribe" => Some("66"),
            _ => None,
        };
        if let Some(height) = height {
            for bag in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
                bag.insert("Height", RawValue::text(height));
            }
        }
    }
    doc
}

#[derive(Default)]
pub(crate) struct PetBookUiState {
    selected_slot: usize,
    status_banner: Option<String>,
}

impl PetBookUiState {
    fn is_pet_book(hash: u32) -> bool {
        matches!(hash, LEGACY_PET_BOOK_HASH | PET_BOOK_PANEL_HASH)
    }
    fn close(&mut self, shell: &mut DawnUiShell) {
        for hash in [LEGACY_PET_BOOK_HASH, PET_BOOK_PANEL_HASH] {
            close_screen_by_hash(shell, hash);
        }
    }
    fn sync_pet_book_widgets(&self, shell: &mut DawnUiShell, session: &GameSession) {
        let Some(screen) = shell
            .screens_mut()
            .iter_mut()
            .find(|s| Self::is_pet_book(s.hash))
        else {
            return;
        };
        let roster = session.pet_summary();
        let tables = session.sim.world.progression_tables();
        let pet = roster
            .active_pet()
            .or_else(|| roster.pets.get(self.selected_slot))
            .or_else(|| roster.pets.first());
        let speed = tables.pet_book_consume_speed(1).unwrap_or(0);
        let settings = tables.pet_settings();
        let lv2_exp = tables
            .pet_level_up(2)
            .and_then(|row| row.exp_by_sub_type.first())
            .copied()
            .unwrap_or(0);
        let feed_vitality = tables
            .pet_feed_effect(ItemKey {
                genre: 2,
                detail: 97,
                particular: 10,
            })
            .map(|row| row.vitality)
            .unwrap_or(0);

        set_text_prop(screen, "WndTitle", "Pet Book");
        let secret_name = match pet {
            Some(pet) => format!("{} (Slot {})", pet.display_name(), pet.slot),
            None => "No companion".to_owned(),
        };
        set_text_prop(screen, "txtSecretname", &secret_name);
        set_text_prop(
            screen,
            "txtNeedTime",
            &format!("Speed: {speed} | Lingli: {}", roster.lingli),
        );
        set_text_prop(
            screen,
            "txtDescribe",
            &format!(
                "ExpSpeed: {} | VitDec: {} | InnateLv: {} | Lv2Exp: {lv2_exp} | FeedVit: {feed_vitality}",
                settings.exp_increase_speed, settings.vitality_decrease_speed, roster.innate_skill_level
            ),
        );
        set_text_prop(
            screen,
            "txtOptMsg",
            self.status_banner.as_deref().unwrap_or("Ready"),
        );
    }
}

impl ParityScreenModule for PetBookUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(PET_BOOK_PANEL_INI, PET_BOOK_PANEL_HASH));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        if let Some(doc) = archives
            .iter()
            .find(|pak| pak.contains_hash(LEGACY_PET_BOOK_HASH))
            .and_then(|pak| jx2_ui::load_layout_from_pak(pak, LEGACY_PET_BOOK_HASH).ok())
        {
            docs.push(prepare_pet_book_pak_doc(&doc));
        }
    }

    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        if !Self::is_pet_book(screen.hash) {
            return;
        }
        for name in ["BtnClose", "btnQuit"] {
            set_widget_button(screen, name, Some(SCRIPT_PET_BOOK_CLOSE));
        }
        set_widget_button(screen, "btnStart", Some(SCRIPT_PET_BOOK_START));
        set_widget_button(screen, "BtnHelp", Some(SCRIPT_PET_BOOK_HELP));
        strip_missing_sprites(screen, |hash| sprite_exists_in_pak(pak_source, hash));
    }

    fn hides_party_hud(&self, screen: &OpenScreen) -> bool {
        Self::is_pet_book(screen.hash)
    }

    fn handle_open_target(
        &mut self,
        target: OpenTarget,
        _raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        if target != OpenTarget::PetBook {
            return false;
        }
        if ctx
            .shell
            .screens()
            .iter()
            .any(|s| Self::is_pet_book(s.hash))
        {
            self.close(ctx.shell);
        } else {
            open_preferred_world_screen(
                ctx.shell,
                ctx.pak_source,
                ctx.audio,
                LEGACY_PET_BOOK_HASH,
                PET_BOOK_PANEL_HASH,
                false,
            );
            self.sync_pet_book_widgets(ctx.shell, ctx.session);
        }
        true
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let UiAction::RunScript(script) = action else {
            return false;
        };
        match script.as_str() {
            SCRIPT_PET_BOOK_CLOSE => {
                self.close(ctx.shell);
                return true;
            }
            SCRIPT_PET_BOOK_HELP => {
                self.status_banner = Some(
                    "Train companion books using Lingli; higher innate skill speeds training"
                        .into(),
                );
            }
            SCRIPT_PET_BOOK_START => {
                let roster = ctx.session.pet_summary();
                let pet = roster
                    .active_pet()
                    .or_else(|| roster.pets.get(self.selected_slot))
                    .or_else(|| roster.pets.first());
                if let Some(pet) = pet {
                    ctx.session
                        .send_notify_envelope(C2sNotifyEnvelope::Standard(
                            C2sNotify::pet_auxiliary(pet.slot as u32),
                        ));
                    self.status_banner =
                        Some(format!("Book training requested for slot {}", pet.slot));
                } else {
                    self.status_banner = Some("No companion selected".into());
                }
            }
            _ => return false,
        }
        self.sync_pet_book_widgets(ctx.shell, ctx.session);
        true
    }

    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        if ctx
            .shell
            .screens()
            .iter()
            .any(|s| Self::is_pet_book(s.hash))
        {
            self.sync_pet_book_widgets(ctx.shell, ctx.session);
        }
    }

    fn reset(&mut self) {
        self.selected_slot = 0;
        self.status_banner = None;
    }
}
