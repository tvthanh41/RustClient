use super::*;

pub(crate) struct ParityModuleCtx<'a> {
    pub(crate) shell: &'a mut DawnUiShell,
    pub(crate) session: &'a mut GameSession,
    pub(crate) pak_source: Option<&'a Rc<RefCell<PakSpriteSource>>>,
    pub(crate) vfs: Option<&'a Arc<VirtualFileSystem>>,
    pub(crate) audio: Option<&'a WorldAudioDirector>,
    pub(crate) last_cursor: PointI,
    pub(crate) now_ms: u32,
}

pub(super) fn make_parity_ctx<'a>(
    shell: &'a mut DawnUiShell,
    session: &'a mut GameSession,
    pak_source: Option<&'a Rc<RefCell<PakSpriteSource>>>,
    vfs: Option<&'a Arc<VirtualFileSystem>>,
    audio: Option<&'a WorldAudioDirector>,
    last_cursor: PointI,
    now_ms: u32,
) -> ParityModuleCtx<'a> {
    ParityModuleCtx {
        shell,
        session,
        pak_source,
        vfs,
        audio,
        last_cursor,
        now_ms,
    }
}

impl ParityModuleCtx<'_> {
    pub(crate) fn _touch_context_fields(&self) -> (u32, bool, bool, bool, PointI, u32) {
        let _ = self.shell.viewport();
        (
            self.session.server_frame().unwrap_or(0),
            self.pak_source.is_some(),
            self.vfs.is_some(),
            self.audio.is_some(),
            self.last_cursor,
            self.now_ms,
        )
    }
}

pub(crate) trait ParityScreenModule {
    fn default_layouts(&self, _docs: &mut Vec<LayoutDoc>) {}

    fn load_layouts(&self, _archives: &[PakArchive], _docs: &mut Vec<LayoutDoc>) {}

    fn bind_widgets(
        &self,
        _screen: &mut OpenScreen,
        _pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
    }

    fn hides_party_hud(&self, _screen: &OpenScreen) -> bool {
        false
    }

    fn handle_open_target(
        &mut self,
        _target: OpenTarget,
        _raw_target: &str,
        _ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        false
    }

    fn handle_switch_target(
        &mut self,
        _target: SwitchTarget,
        _raw_target: &str,
        _ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        false
    }

    fn handle_script_command(
        &mut self,
        _cmd: &ScriptHostCommand,
        _ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        false
    }

    fn handle_ui_action(&mut self, _action: &UiAction, _ctx: &mut ParityModuleCtx<'_>) -> bool {
        false
    }

    fn on_input(
        &mut self,
        _event: &InputEvent,
        _ctx: &mut ParityModuleCtx<'_>,
        _result: &mut ShellResult,
    ) -> bool {
        false
    }

    fn on_open_ui(&mut self, _event: S2cOpenUiSync, _ctx: &mut ParityModuleCtx<'_>) -> bool {
        false
    }

    fn on_parity_s2c(&mut self, _event: &ParityS2cEvent, _ctx: &mut ParityModuleCtx<'_>) -> bool {
        false
    }

    fn on_system_message(
        &mut self,
        _event: &SystemMessageEvent,
        _ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        false
    }

    fn tick(&mut self, _ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {}

    fn draw_screen_overlay(
        &self,
        _screen: &OpenScreen,
        _part: &mut DrawList,
        _viewport: (i32, i32),
        _session: &GameSession,
        _last_cursor: PointI,
        _metrics: &dyn TextMetrics,
    ) {
    }

    fn draw_post_shell_overlay(
        &self,
        _shell: &DawnUiShell,
        _session: &GameSession,
        _last_cursor: PointI,
        _now_ms: u32,
        _metrics: &dyn TextMetrics,
        _list: &mut DrawList,
    ) {
    }

    fn reset(&mut self) {}
}

#[derive(Default)]
pub(crate) struct ParityHostStates {
    pub(crate) enhance: enhance::EnhanceUiState,
    pub(crate) crafting: crafting::CraftingUiState,
    pub(crate) ib_shop: ib_shop::IbShopUiState,
    pub(crate) meridian: meridian::MeridianUiState,
    pub(crate) momentum: momentum::MomentumUiState,
    pub(crate) fair: fair::FairUiState,
    pub(crate) charm: charm::CharmUiState,
    pub(crate) pet_book: pet_book::PetBookUiState,
    pub(crate) pet_compose: pet_compose::PetComposeUiState,
    pub(crate) left_pearl: left_pearl::LeftPearlUiState,
    pub(crate) parade_item: parade_item::ParadeItemUiState,
    pub(crate) collection: collection::CollectionUiState,
    pub(crate) friends: friends::FriendsUiState,
    pub(crate) mail: mail::MailUiState,
    pub(crate) battlefield: battlefield::BattlefieldUiState,
    pub(crate) arena: arena::ArenaUiState,
    pub(crate) bounty: bounty::BountyUiState,
    pub(crate) help: help::HelpUiState,
    pub(crate) pop_large_msg: pop_large_msg::PopLargeMsgUiState,
    pub(crate) alerts: alerts::AlertsUiState,
}

impl ParityHostStates {
    fn modules(&self) -> [&dyn ParityScreenModule; 20] {
        [
            &self.enhance,
            &self.crafting,
            &self.ib_shop,
            &self.meridian,
            &self.momentum,
            &self.fair,
            &self.charm,
            &self.pet_book,
            &self.pet_compose,
            &self.left_pearl,
            &self.parade_item,
            &self.collection,
            &self.friends,
            &self.mail,
            &self.battlefield,
            &self.arena,
            &self.bounty,
            &self.help,
            &self.pop_large_msg,
            &self.alerts,
        ]
    }

    fn modules_mut(&mut self) -> [&mut dyn ParityScreenModule; 20] {
        [
            &mut self.enhance,
            &mut self.crafting,
            &mut self.ib_shop,
            &mut self.meridian,
            &mut self.momentum,
            &mut self.fair,
            &mut self.charm,
            &mut self.pet_book,
            &mut self.pet_compose,
            &mut self.left_pearl,
            &mut self.parade_item,
            &mut self.collection,
            &mut self.friends,
            &mut self.mail,
            &mut self.battlefield,
            &mut self.arena,
            &mut self.bounty,
            &mut self.help,
            &mut self.pop_large_msg,
            &mut self.alerts,
        ]
    }

    pub(super) fn default_layouts(docs: &mut Vec<LayoutDoc>) {
        let states = Self::default();
        for module in states.modules() {
            module.default_layouts(docs);
        }
    }

    pub(super) fn load_layouts(archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        let states = Self::default();
        for module in states.modules() {
            module.load_layouts(archives, docs);
        }
    }

    pub(super) fn bind_widgets(
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        let states = Self::default();
        for module in states.modules() {
            module.bind_widgets(screen, pak_source);
        }
    }

    pub(super) fn hides_party_hud(&self, screen: &OpenScreen) -> bool {
        self.modules().iter().any(|m| m.hides_party_hud(screen))
    }

    pub(super) fn dispatch_open_target(
        &mut self,
        target: OpenTarget,
        raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        self.modules_mut()
            .into_iter()
            .any(|m| m.handle_open_target(target, raw_target, ctx))
    }

    pub(super) fn dispatch_switch_target(
        &mut self,
        target: SwitchTarget,
        raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        self.modules_mut()
            .into_iter()
            .any(|m| m.handle_switch_target(target, raw_target, ctx))
    }

    pub(super) fn dispatch_script_command(
        &mut self,
        cmd: &ScriptHostCommand,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        self.modules_mut()
            .into_iter()
            .any(|m| m.handle_script_command(cmd, ctx))
    }

    pub(super) fn dispatch_ui_action(
        &mut self,
        action: &UiAction,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        self.modules_mut()
            .into_iter()
            .any(|m| m.handle_ui_action(action, ctx))
    }

    pub(super) fn on_input(
        &mut self,
        event: &InputEvent,
        ctx: &mut ParityModuleCtx<'_>,
        result: &mut ShellResult,
    ) -> bool {
        self.modules_mut()
            .into_iter()
            .any(|m| m.on_input(event, ctx, result))
    }

    pub(super) fn fan_out_all<const N: usize>(
        modules: [&mut dyn ParityScreenModule; N],
        mut f: impl FnMut(&mut dyn ParityScreenModule) -> bool,
    ) -> bool {
        let mut handled = false;
        for module in modules {
            handled |= f(module);
        }
        handled
    }

    pub(super) fn on_open_ui(
        &mut self,
        event: S2cOpenUiSync,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        // Enforce legacy OpenUiSync jump table bounds (`0x00..=0x15`) and NO-OP slots (`0x0d`, `0x11`).
        // See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §3.
        if !S2cOpenUiSync::is_authoritative_ui_id(event.ui_id)
            || matches!(
                event.ui_id,
                S2cOpenUiSync::UI_ID_NOOP_0D | S2cOpenUiSync::UI_ID_NOOP_11
            )
        {
            return false;
        }
        Self::fan_out_all(self.modules_mut(), |module| module.on_open_ui(event, ctx))
    }

    pub(super) fn on_parity_s2c(
        &mut self,
        event: &ParityS2cEvent,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        Self::fan_out_all(self.modules_mut(), |module| {
            module.on_parity_s2c(event, ctx)
        })
    }

    pub(super) fn on_system_message(
        &mut self,
        event: &SystemMessageEvent,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        Self::fan_out_all(self.modules_mut(), |module| {
            module.on_system_message(event, ctx)
        })
    }

    pub(super) fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, metrics: &dyn TextMetrics) {
        let _ = ctx._touch_context_fields();
        for module in self.modules_mut() {
            module.tick(ctx, metrics);
        }
    }

    pub(super) fn draw_screen_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        viewport: (i32, i32),
        session: &GameSession,
        last_cursor: PointI,
        metrics: &dyn TextMetrics,
    ) {
        for module in self.modules() {
            module.draw_screen_overlay(screen, part, viewport, session, last_cursor, metrics);
        }
    }

    pub(super) fn draw_post_shell_overlay(
        &self,
        shell: &DawnUiShell,
        session: &GameSession,
        last_cursor: PointI,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        list: &mut DrawList,
    ) {
        for module in self.modules() {
            module.draw_post_shell_overlay(shell, session, last_cursor, now_ms, metrics, list);
        }
    }

    pub(super) fn reset(&mut self) {
        for module in self.modules_mut() {
            module.reset();
        }
    }
}
