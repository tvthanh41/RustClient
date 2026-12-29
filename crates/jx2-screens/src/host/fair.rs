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
    item_screen::SCRIPT_F3_LEVEL_UP_FAIR, parse_layout, render::PakSpriteSource,
    widgets::TextMetrics, DawnUiShell, LayoutDoc, OpenScreen, RawValue, UiAction, WndClass,
};
use jx2_vfs::PakArchive;
use std::{cell::RefCell, rc::Rc};

pub const LEGACY_FAIR_HASH: u32 = 0x8be3_5454;
pub const LEGACY_FAIR_HELP_HASH: u32 = 0x76d0_c09b;
pub(crate) const FAIR_PANEL_HASH: u32 = 0x4A58_3741;
pub(crate) const FAIR_HELP_PANEL_HASH: u32 = 0x4A58_3742;
const SCRIPT_FAIR_CLOSE: &str = "__jx2_fair_close()";
const SCRIPT_FAIR_HELP_OPEN: &str = "__jx2_fair_help_open()";
const SCRIPT_FAIR_HELP_CLOSE: &str = "__jx2_fair_help_close()";
const SCRIPT_FAIR_INFO: &str = "__jx2_fair_info()";
const SCRIPT_FAIR_UP_PREFIX: &str = "__jx2_fair_up:";
const FAIR_PANEL_INI:&[u8]=b"\
[Main]\n._WndType=WndWindow\nLeft=300\nTop=60\nWidth=350\nHeight=180\n\
[txtTitle]\n._WndType=WndText\n._Parent=Main\nLeft=10\nTop=10\nWidth=230\nHeight=20\n\
[txtLv]\n._WndType=WndText\n._Parent=Main\nLeft=10\nTop=40\nWidth=200\nHeight=18\n\
[txtLvVal]\n._WndType=WndText\n._Parent=Main\nLeft=10\nTop=70\nWidth=320\nHeight=18\n\
[btnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=270\nTop=10\nWidth=60\nHeight=22\n$Label=Close\n\
[btnHelp]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=10\nTop=120\nWidth=60\nHeight=22\n$Label=Help\n\
[btnInfo]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=90\nTop=120\nWidth=60\nHeight=22\n$Label=Info\n\
[btnUpLevel_0]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=170\nTop=120\nWidth=90\nHeight=22\n$Label=Upgrade\n";
const FAIR_HELP_PANEL_INI:&[u8]=b"\
[Main]\n._WndType=WndWindow\nLeft=10\nTop=60\nWidth=270\nHeight=100\n\
[txtInfo1]\n._WndType=WndText\n._Parent=Main\nLeft=10\nTop=10\nWidth=250\nHeight=22\n$Text=Select an attribute to upgrade.\n\
[btnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=190\nTop=60\nWidth=60\nHeight=22\n$Label=Close\n";

pub fn prepare_fair_pak_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, LEGACY_FAIR_HASH);
    for sec in &mut doc.sections {
        let size = match sec.name.as_ref() {
            "txtTitle" => ("200", "20"),
            "txtLv" => ("100", "18"),
            "txtLvVal" => ("120", "18"),
            name if name
                .strip_prefix("txtAttrValue_")
                .and_then(|s| s.parse::<usize>().ok())
                .is_some_and(|i| i < 15) =>
            {
                ("120", "18")
            }
            "SomeDefine" | "HigestTip" | "AnimationPath" => {
                for props in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
                    props.insert("Hide", RawValue::text("1"));
                }
                continue;
            }
            _ => continue,
        };
        sec.class = WndClass::WndText;
        for props in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
            props.insert("Width", RawValue::text(size.0));
            props.insert("Height", RawValue::text(size.1));
        }
    }
    doc
}

pub fn prepare_fair_help_pak_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, LEGACY_FAIR_HELP_HASH);
    for sec in &mut doc.sections {
        let height = match sec.name.as_ref() {
            "txtInfo1" => "105",
            "txtInfo2" => "65",
            "txtInfo3" => "160",
            _ => continue,
        };
        sec.class = WndClass::WndText;
        for props in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
            props.insert("Height", RawValue::text(height));
        }
    }
    doc
}

#[derive(Default)]
pub(crate) struct FairUiState {
    status_banner: Option<String>,
}
impl FairUiState {
    fn is_fair(hash: u32) -> bool {
        matches!(hash, LEGACY_FAIR_HASH | FAIR_PANEL_HASH)
    }
    fn is_help(hash: u32) -> bool {
        matches!(hash, LEGACY_FAIR_HELP_HASH | FAIR_HELP_PANEL_HASH)
    }
    fn close_help(shell: &mut DawnUiShell) {
        for hash in [LEGACY_FAIR_HELP_HASH, FAIR_HELP_PANEL_HASH] {
            close_screen_by_hash(shell, hash);
        }
    }
    fn close(&mut self, shell: &mut DawnUiShell) {
        Self::close_help(shell);
        for hash in [LEGACY_FAIR_HASH, FAIR_PANEL_HASH] {
            close_screen_by_hash(shell, hash);
        }
        self.reset();
    }
    fn sync_fair_widgets(&self, shell: &mut DawnUiShell, session: &GameSession) {
        let Some(screen) = shell
            .screens_mut()
            .iter_mut()
            .find(|s| Self::is_fair(s.hash))
        else {
            return;
        };
        let view = session.fair_view();
        let level = view.state.level;
        let star = view.state.star;
        let levels = view.level_row.as_deref().unwrap_or_default();
        let stars = view.star_row.as_deref().unwrap_or_default();
        let title = levels.get(1).map_or("Fair", String::as_str);
        set_text_prop(
            screen,
            "txtTitle",
            &format!("{title} Lv.{level} Star.{star}"),
        );
        set_text_prop(
            screen,
            "txtLv",
            &format!(
                "Lv.{level} ({}/{})",
                view.fair_table_rows, view.fair_star_table_rows
            ),
        );
        let mut value = format!("Lv.{level} Star.{star} [{}]", view.state.status);
        if let Some(banner) = &self.status_banner {
            value.push(' ');
            value.push_str(banner);
        }
        set_text_prop(screen, "txtLvVal", &value);
        for idx in 0..15 {
            let text = match (levels.get(idx + 2), stars.get(idx + 1)) {
                (Some(base), Some(extra)) => format!("{base} + {extra}"),
                (Some(value), None) | (None, Some(value)) => value.clone(),
                _ => String::new(),
            };
            set_text_prop(screen, &format!("txtAttrValue_{idx}"), &text);
        }
    }
}
impl ParityScreenModule for FairUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(FAIR_PANEL_INI, FAIR_PANEL_HASH));
        docs.push(parse_layout(FAIR_HELP_PANEL_INI, FAIR_HELP_PANEL_HASH));
    }
    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        for hash in [LEGACY_FAIR_HASH, LEGACY_FAIR_HELP_HASH] {
            if let Some(doc) = archives
                .iter()
                .find(|pak| pak.contains_hash(hash))
                .and_then(|pak| jx2_ui::load_layout_from_pak(pak, hash).ok())
            {
                docs.push(if hash == LEGACY_FAIR_HASH {
                    prepare_fair_pak_doc(&doc)
                } else {
                    prepare_fair_help_pak_doc(&doc)
                });
            }
        }
    }
    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        if Self::is_fair(screen.hash) {
            for name in ["btnClose", "BtnClose"] {
                set_widget_button(screen, name, Some(SCRIPT_FAIR_CLOSE));
            }
            set_widget_button(screen, "btnHelp", Some(SCRIPT_FAIR_HELP_OPEN));
            set_widget_button(screen, "btnInfo", Some(SCRIPT_FAIR_INFO));
            for idx in 0..10 {
                set_widget_button(
                    screen,
                    &format!("btnUpLevel_{idx}"),
                    Some(&format!("{SCRIPT_FAIR_UP_PREFIX}{idx}")),
                );
            }
        } else if Self::is_help(screen.hash) {
            for name in ["btnClose", "BtnClose", "btnHelp"] {
                set_widget_button(screen, name, Some(SCRIPT_FAIR_HELP_CLOSE));
            }
        } else {
            return;
        }
        strip_missing_sprites(screen, |hash| sprite_exists_in_pak(pak_source, hash));
    }
    fn hides_party_hud(&self, screen: &OpenScreen) -> bool {
        Self::is_fair(screen.hash) || Self::is_help(screen.hash)
    }
    fn handle_open_target(
        &mut self,
        target: OpenTarget,
        _raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        if target != OpenTarget::Fair {
            return false;
        }
        if ctx.shell.screens().iter().any(|s| Self::is_fair(s.hash)) {
            self.close(ctx.shell);
        } else {
            open_preferred_world_screen(
                ctx.shell,
                ctx.pak_source,
                ctx.audio,
                LEGACY_FAIR_HASH,
                FAIR_PANEL_HASH,
                false,
            );
            self.sync_fair_widgets(ctx.shell, ctx.session);
        }
        true
    }
    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let UiAction::RunScript(script) = action else {
            return false;
        };
        match script.as_str() {
            SCRIPT_F3_LEVEL_UP_FAIR => {
                return self.handle_open_target(OpenTarget::Fair, "Fair", ctx)
            }
            SCRIPT_FAIR_CLOSE => self.close(ctx.shell),
            SCRIPT_FAIR_HELP_CLOSE => Self::close_help(ctx.shell),
            SCRIPT_FAIR_HELP_OPEN => {
                if !ctx.shell.screens().iter().any(|s| Self::is_help(s.hash)) {
                    open_preferred_world_screen(
                        ctx.shell,
                        ctx.pak_source,
                        ctx.audio,
                        LEGACY_FAIR_HELP_HASH,
                        FAIR_HELP_PANEL_HASH,
                        false,
                    );
                }
            }
            SCRIPT_FAIR_INFO => {
                let view = ctx.session.fair_view();
                ctx.session
                    .send_fair_action(0, view.state.level.max(0) as u32);
                self.status_banner = Some("Info requested".into());
            }
            _ => {
                let Some(idx) = script
                    .strip_prefix(SCRIPT_FAIR_UP_PREFIX)
                    .and_then(|s| s.parse::<u32>().ok())
                    .filter(|&i| i < 10)
                else {
                    return false;
                };
                ctx.session.send_fair_action(1, idx);
                self.status_banner = Some(format!("Upgrade {idx} requested"));
            }
        }
        self.sync_fair_widgets(ctx.shell, ctx.session);
        true
    }
    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        self.sync_fair_widgets(ctx.shell, ctx.session);
    }
    fn reset(&mut self) {
        self.status_banner = None;
    }
}
