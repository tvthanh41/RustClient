use super::{
    close_screen_by_hash, open_preferred_world_screen, sprite_exists_in_pak,
    ui_helpers::prepare_legacy_parity_doc, ui_helpers::set_text_prop, ParityModuleCtx,
    ParityScreenModule,
};
use crate::{minimap::strip_missing_sprites, script_bridge::OpenTarget};
use jx2_app::ParityS2cEvent;
use jx2_ui::{
    parse_layout, render::PakSpriteSource, widgets::TextMetrics, DawnUiShell, LayoutDoc,
    OpenScreen, RawValue, WndClass,
};
use jx2_vfs::PakArchive;
use std::{cell::RefCell, rc::Rc};

pub const LEGACY_MOMENTUM_HASH: u32 = 0x4023_ae09;
pub(crate) const MOMENTUM_PANEL_HASH: u32 = 0x4A58_3740;
const MOMENTUM_PANEL_INI: &[u8] = b"[Main]
._WndType=WndWindow
Left=397
Top=527
Width=23
Height=22
[Momentum]
._WndType=WndText
._Parent=Main
Width=23
Height=22
Font=12
Color=255,216,128
";

pub fn prepare_momentum_pak_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, LEGACY_MOMENTUM_HASH);
    if let Some(sec) = doc
        .sections
        .iter_mut()
        .find(|s| s.name.eq_ignore_ascii_case("Momentum"))
    {
        sec.class = WndClass::WndText;
        for props in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
            for (key, value) in [
                ("Width", "23"),
                ("Height", "22"),
                ("Font", "12"),
                ("Color", "255,216,128"),
            ] {
                props.insert(key, RawValue::text(value));
            }
        }
    }
    doc
}

#[derive(Default)]
pub(crate) struct MomentumUiState {
    current_value: u32,
}
impl MomentumUiState {
    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(hash, LEGACY_MOMENTUM_HASH | MOMENTUM_PANEL_HASH)
    }
    fn close(shell: &mut DawnUiShell) {
        for hash in [LEGACY_MOMENTUM_HASH, MOMENTUM_PANEL_HASH] {
            close_screen_by_hash(shell, hash);
        }
    }
    fn is_open(shell: &DawnUiShell) -> bool {
        shell
            .screens()
            .iter()
            .any(|s| Self::is_own_screen_hash(s.hash))
    }
    fn sync(&self, shell: &mut DawnUiShell) {
        if let Some(screen) = shell
            .screens_mut()
            .iter_mut()
            .find(|s| Self::is_own_screen_hash(s.hash))
        {
            set_text_prop(screen, "Momentum", &self.current_value.to_string());
        }
    }
    fn open_or_sync(&mut self, value: u32, ctx: &mut ParityModuleCtx<'_>) {
        self.current_value = value;
        if value == 0 {
            Self::close(ctx.shell);
            return;
        }
        if !Self::is_open(ctx.shell) {
            open_preferred_world_screen(
                ctx.shell,
                ctx.pak_source,
                None,
                LEGACY_MOMENTUM_HASH,
                MOMENTUM_PANEL_HASH,
                false,
            );
        }
        self.sync(ctx.shell);
    }
}
impl ParityScreenModule for MomentumUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(MOMENTUM_PANEL_INI, MOMENTUM_PANEL_HASH));
    }
    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        if let Some(doc) = archives
            .iter()
            .find(|pak| pak.contains_hash(LEGACY_MOMENTUM_HASH))
            .and_then(|pak| jx2_ui::load_layout_from_pak(pak, LEGACY_MOMENTUM_HASH).ok())
        {
            docs.push(prepare_momentum_pak_doc(&doc));
        }
    }
    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        if Self::is_own_screen_hash(screen.hash) {
            strip_missing_sprites(screen, |hash| sprite_exists_in_pak(pak_source, hash));
        }
    }
    fn handle_open_target(
        &mut self,
        target: OpenTarget,
        _raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        if target != OpenTarget::Momentum {
            return false;
        }
        if Self::is_open(ctx.shell) {
            Self::close(ctx.shell);
        } else {
            self.open_or_sync(ctx.session.momentum(), ctx);
        }
        true
    }
    fn on_parity_s2c(&mut self, event: &ParityS2cEvent, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let ParityS2cEvent::MomentumChanged(value) = event else {
            return false;
        };
        self.open_or_sync(*value, ctx);
        true
    }
    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        let live = ctx.session.momentum();
        if live != self.current_value {
            self.open_or_sync(live, ctx);
        } else if live > 0 {
            self.sync(ctx.shell);
        }
    }
    fn reset(&mut self) {
        self.current_value = 0;
    }
}
