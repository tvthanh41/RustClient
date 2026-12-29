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
use jx2_protocol::{C2sNotify, C2sNotifyEnvelope};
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

pub const LEGACY_PET_COMPOSE_HASH: u32 = 0x409f_07a1; // \ui\第三版\宠物合成.ini
pub(crate) const PET_COMPOSE_PANEL_HASH: u32 = 0x4A58_3747;

const SCRIPT_PET_COMPOSE_CLOSE: &str = "__jx2_pet_compose_close()";
const SCRIPT_PET_COMPOSE_START: &str = "__jx2_pet_compose_start()";
const SCRIPT_PET_COMPOSE_CYCLE_TARGET: &str = "__jx2_pet_compose_cycle_target()";
const SCRIPT_PET_COMPOSE_HELP: &str = "__jx2_pet_compose_help()";

const PET_COMPOSE_PANEL_INI: &[u8] = b"\
[Main]\n._WndType=WndImage\nLeft=1\nTop=56\nWidth=292\nHeight=388\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=64\nTop=8\nWidth=110\nHeight=15\n$Text=Pet Compose\n\
[BtnHelp]\n._WndType=WndButton\n._Parent=Main\nLeft=247\nTop=5\nWidth=17\nHeight=17\n\
[BtnClose]\n._WndType=WndButton\n._Parent=Main\nLeft=267\nTop=5\nWidth=23\nHeight=19\n\
[btnStartCompose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=115\nTop=195\nWidth=67\nHeight=21\n$Label=Compose\n\
[btnSelStates]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=85\nTop=260\nWidth=17\nHeight=17\n\
[txtListTitle]\n._WndType=WndText\n._Parent=Main\nLeft=25\nTop=248\nWidth=270\nHeight=14\n\
[listPet]\n._WndType=WndList\n._Parent=Main\nLeft=25\nTop=278\nWidth=252\nHeight=70\n\
[txtDescribe]\n._WndType=WndText\n._Parent=Main\nLeft=25\nTop=218\nWidth=260\nHeight=30\n\
[txtNoteMsg]\n._WndType=WndText\n._Parent=Main\nLeft=25\nTop=350\nWidth=270\nHeight=14\n\
[txtNoteMsg2]\n._WndType=WndText\n._Parent=Main\nLeft=25\nTop=365\nWidth=270\nHeight=14\n";

pub fn prepare_pet_compose_pak_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, LEGACY_PET_COMPOSE_HASH);
    for sec in &mut doc.sections {
        match sec.name.as_ref() {
            "Main" => {
                sec.class = WndClass::WndImage;
                for bag in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
                    bag.insert("._WndType", RawValue::text("WndImage"));
                }
            }
            "WndTitle" => {
                sec.class = WndClass::WndText;
                for bag in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
                    bag.insert("._WndType", RawValue::text("WndText"));
                }
            }
            "listPet" => {
                sec.class = WndClass::WndList;
                for bag in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
                    bag.insert("._WndType", RawValue::text("WndList"));
                    bag.insert("Top", RawValue::text("278"));
                    bag.insert("Height", RawValue::text("70"));
                }
            }
            "_StrRes" => {
                for bag in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
                    bag.insert("Hide", RawValue::text("1"));
                }
            }
            _ => {}
        }
    }
    doc
}

#[derive(Default)]
pub(crate) struct PetComposeUiState {
    selected_slot: usize,
    target_level: u8,
    status_banner: Option<String>,
}

impl PetComposeUiState {
    fn is_pet_compose(hash: u32) -> bool {
        matches!(hash, LEGACY_PET_COMPOSE_HASH | PET_COMPOSE_PANEL_HASH)
    }
    fn close(&mut self, shell: &mut DawnUiShell) {
        for hash in [LEGACY_PET_COMPOSE_HASH, PET_COMPOSE_PANEL_HASH] {
            close_screen_by_hash(shell, hash);
        }
    }
    fn sync_pet_compose_widgets(&self, shell: &mut DawnUiShell, session: &GameSession) {
        let Some(screen) = shell
            .screens_mut()
            .iter_mut()
            .find(|s| Self::is_pet_compose(s.hash))
        else {
            return;
        };
        let roster = session.pet_summary();
        let tables = session.sim.world.progression_tables();
        let pet = roster
            .pets
            .get(self.selected_slot)
            .or_else(|| roster.pets.first());
        let target_lv = self.target_level.clamp(1, 10);
        let total_lv = (roster.pets.len() as i32 * 2).clamp(2, 20);
        let rate_bps = tables.pet_compose_rate(total_lv, target_lv).unwrap_or(0);
        let per_template_rate = pet.and_then(|p| {
            tables
                .pet_compose_rate_level(target_lv, u32::from(p.template_id))
                .map(|r| (p.template_id, r))
        });

        let rows: Vec<String> = roster
            .pets
            .iter()
            .map(|p| format!("#{} {} (tmpl={})", p.slot, p.display_name(), p.template_id))
            .collect();
        if let Some(id) = screen.tree.find("listPet") {
            screen.set_list_model(id, ListModel::new(ListSpec::default(), rows, 70));
        }

        set_text_prop(screen, "WndTitle", "Pet Compose");
        set_text_prop(
            screen,
            "txtListTitle",
            &format!("Pets ({}) | Target Lv.{target_lv}", roster.pets.len()),
        );
        let describe = match per_template_rate {
            Some((tmpl_id, tmpl_bps)) => format!(
                "Rate(total={total_lv}->Lv.{target_lv}): {:.2}% (tmpl {tmpl_id}: {:.2}%)",
                f64::from(rate_bps) / 100.0,
                f64::from(tmpl_bps) / 100.0
            ),
            None => format!(
                "Rate(total={total_lv}->Lv.{target_lv}): {:.2}%",
                f64::from(rate_bps) / 100.0
            ),
        };
        set_text_prop(screen, "txtDescribe", &describe);
        set_text_prop(
            screen,
            "txtNoteMsg",
            self.status_banner
                .as_deref()
                .unwrap_or("Select pets to compose"),
        );
        set_text_prop(screen, "txtNoteMsg2", &format!("Lingli: {}", roster.lingli));
    }
}

impl ParityScreenModule for PetComposeUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(PET_COMPOSE_PANEL_INI, PET_COMPOSE_PANEL_HASH));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        if let Some(doc) = archives
            .iter()
            .find(|pak| pak.contains_hash(LEGACY_PET_COMPOSE_HASH))
            .and_then(|pak| jx2_ui::load_layout_from_pak(pak, LEGACY_PET_COMPOSE_HASH).ok())
        {
            docs.push(prepare_pet_compose_pak_doc(&doc));
        }
    }

    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        if !Self::is_pet_compose(screen.hash) {
            return;
        }
        set_widget_button(screen, "BtnClose", Some(SCRIPT_PET_COMPOSE_CLOSE));
        set_widget_button(screen, "btnStartCompose", Some(SCRIPT_PET_COMPOSE_START));
        set_widget_button(
            screen,
            "btnSelStates",
            Some(SCRIPT_PET_COMPOSE_CYCLE_TARGET),
        );
        set_widget_button(screen, "BtnHelp", Some(SCRIPT_PET_COMPOSE_HELP));
        strip_missing_sprites(screen, |hash| sprite_exists_in_pak(pak_source, hash));
    }

    fn hides_party_hud(&self, screen: &OpenScreen) -> bool {
        Self::is_pet_compose(screen.hash)
    }

    fn handle_open_target(
        &mut self,
        target: OpenTarget,
        _raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        if target != OpenTarget::PetCompose {
            return false;
        }
        if ctx
            .shell
            .screens()
            .iter()
            .any(|s| Self::is_pet_compose(s.hash))
        {
            self.close(ctx.shell);
        } else {
            self.target_level = self.target_level.max(1);
            open_preferred_world_screen(
                ctx.shell,
                ctx.pak_source,
                ctx.audio,
                LEGACY_PET_COMPOSE_HASH,
                PET_COMPOSE_PANEL_HASH,
                false,
            );
            self.sync_pet_compose_widgets(ctx.shell, ctx.session);
        }
        true
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let UiAction::RunScript(script) = action else {
            return false;
        };
        match script.as_str() {
            SCRIPT_PET_COMPOSE_CLOSE => {
                self.close(ctx.shell);
                return true;
            }
            SCRIPT_PET_COMPOSE_CYCLE_TARGET => {
                self.target_level = (self.target_level % 10) + 1;
            }
            SCRIPT_PET_COMPOSE_START => {
                let roster = ctx.session.pet_summary();
                if let Some(pet) = roster
                    .pets
                    .get(self.selected_slot)
                    .or_else(|| roster.pets.first())
                {
                    ctx.session
                        .send_notify_envelope(C2sNotifyEnvelope::Standard(C2sNotify::pet_call(
                            pet.slot as u32,
                        )));
                    self.status_banner =
                        Some(format!("Compose request sent for slot {}", pet.slot));
                } else {
                    self.status_banner = Some("No companion selected".into());
                }
            }
            SCRIPT_PET_COMPOSE_HELP => {
                self.status_banner =
                    Some("Compose companion pets toward a target level using Lingli".into());
            }
            _ => return false,
        }
        self.sync_pet_compose_widgets(ctx.shell, ctx.session);
        true
    }

    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        if ctx
            .shell
            .screens()
            .iter()
            .any(|s| Self::is_pet_compose(s.hash))
        {
            self.sync_pet_compose_widgets(ctx.shell, ctx.session);
        }
    }

    fn reset(&mut self) {
        self.selected_slot = 0;
        self.target_level = 1;
        self.status_banner = None;
    }
}
