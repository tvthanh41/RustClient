//! Help encyclopedia, trusteeship, and CD-key / active-code redemption UI state (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;

use jx2_app::{GameSessionParityExt, ParityS2cEvent};
use jx2_protocol::{C2sActCdkGetAward, C2sActiveCode};
use jx2_ui::render::PakSpriteSource;
use jx2_ui::{
    load_layout_from_pak, LayoutDoc, OpenScreen, RawValue, UiAction, WidgetFlags, WndClass,
};
use jx2_vfs::PakArchive;

use super::ui_helpers::set_text_prop;
use crate::host::ui_helpers::prepare_legacy_parity_doc;
use crate::host::world_huds::SCRIPT_INTERACTIVE_HELP;
use crate::host::{open_preferred_world_screen, ParityModuleCtx, ParityScreenModule};
use crate::minimap::set_widget_button;
use crate::script_bridge::OpenTarget;

/// Legacy `KUiHelper` (`\ui\第三版\简单帮助界面.ini`, `update_c.pak` shadowing `ui.pak`, `vt=0x0088d74c`).
pub const LEGACY_HELPER_HASH: u32 = 0xba19_49a7;
/// Legacy `KUiHelper2` (`\ui\第三版\详细帮助界面.ini`, `ui.pak`, `vt=0x0089574c`).
pub const LEGACY_HELPER2_HASH: u32 = 0xf8f5_17a8;
/// Legacy `KUiTrusteeship` (`\ui\第三版\离线托管.ini`, `ui.pak`, `vt=0x00892e04`).
pub const LEGACY_TRUSTEESHIP_HASH: u32 = 0x97e4_70c1;
/// Legacy `KUiCdkeyActivity` (`\ui\第三版\cdkey.ini`, `update_c.pak` shadowing `ui.pak`, `vt=0x008902d8`).
pub const LEGACY_CDKEY_ACTIVITY_HASH: u32 = 0x7cb7_808d;

const SCRIPT_HELP_CLOSE: &str = "__jx2_help_close()";
const SCRIPT_HELP_TAB_HELPER: &str = "__jx2_help_tab:helper";
const SCRIPT_HELP_TAB_HELPER2: &str = "__jx2_help_tab:helper2";
const SCRIPT_HELP_TAB_TRUSTEESHIP: &str = "__jx2_help_tab:trusteeship";
const SCRIPT_HELP_TAB_CDKEY: &str = "__jx2_help_tab:cdkey";
const SCRIPT_HELP_TRUSTEESHIP_TOGGLE: &str = "__jx2_help_trusteeship_toggle()";
const SCRIPT_HELP_CDKEY_REDEEM: &str = "__jx2_help_cdkey_redeem()";
const SCRIPT_HELP_CDK_AWARD: &str = "__jx2_help_cdk_award()";

fn prepare_helper_layout(doc: &LayoutDoc) -> LayoutDoc {
    let mut out = prepare_legacy_parity_doc(doc, LEGACY_HELPER_HASH);
    for sec in &mut out.sections {
        if sec.name.eq_ignore_ascii_case("Main") {
            // Shipped `简单帮助界面.ini` marks `Main` untyped with `Hide=1`; unhide as splash image.
            sec.class = WndClass::WndImage;
            sec.explicit.insert("._WndType", RawValue::text("WndImage"));
            sec.explicit.insert("Hide", RawValue::text("0"));
        } else if sec.name.eq_ignore_ascii_case("Main_01") {
            sec.class = WndClass::WndImage;
            sec.explicit.insert("._WndType", RawValue::text("WndImage"));
            sec.explicit.insert("Hide", RawValue::text("1"));
        }
    }
    out
}

fn prepare_helper2_layout(doc: &LayoutDoc) -> LayoutDoc {
    // `prepare_legacy_parity_doc` anchors unlinked sections to first section (`ImgMain`).
    let mut out = prepare_legacy_parity_doc(doc, LEGACY_HELPER2_HASH);
    for sec in &mut out.sections {
        if sec.name.eq_ignore_ascii_case("TxtTitle") {
            sec.class = WndClass::WndText;
            sec.explicit.insert("._WndType", RawValue::text("WndText"));
        } else if sec.name.eq_ignore_ascii_case("BtnClose") {
            sec.explicit
                .insert("Script", RawValue::text(SCRIPT_HELP_CLOSE));
        }
    }
    out
}

fn prepare_trusteeship_layout(doc: &LayoutDoc) -> LayoutDoc {
    let mut out = prepare_legacy_parity_doc(doc, LEGACY_TRUSTEESHIP_HASH);
    for sec in &mut out.sections {
        if sec.name.eq_ignore_ascii_case("BtnHelp") || sec.name.eq_ignore_ascii_case("BtnClose") {
            // Shipped `离线托管.ini` leaves `BtnHelp`/`BtnClose` untyped at `0x0`.
            sec.class = WndClass::WndButton;
            sec.explicit
                .insert("._WndType", RawValue::text("WndButton"));
            sec.explicit.insert("Width", RawValue::text("18"));
            sec.explicit.insert("Height", RawValue::text("18"));
            let script = if sec.name.eq_ignore_ascii_case("BtnHelp") {
                SCRIPT_HELP_TAB_HELPER2
            } else {
                SCRIPT_HELP_CLOSE
            };
            sec.explicit.insert("Script", RawValue::text(script));
        } else if sec.name.eq_ignore_ascii_case("WndTitle")
            || sec.name.eq_ignore_ascii_case("ItemDesc")
            || sec.name.eq_ignore_ascii_case("txtSomeInfo")
            || sec.name.to_ascii_lowercase().starts_with("wnddescription")
        {
            sec.class = WndClass::WndText;
            sec.explicit.insert("._WndType", RawValue::text("WndText"));
        } else if sec.name.eq_ignore_ascii_case("BtnTrusteeship") {
            sec.explicit
                .insert("Script", RawValue::text(SCRIPT_HELP_TRUSTEESHIP_TOGGLE));
        } else if sec.name.eq_ignore_ascii_case("BtnCancel") {
            sec.explicit
                .insert("Script", RawValue::text(SCRIPT_HELP_CLOSE));
        }
    }
    out
}

fn prepare_cdkey_layout(doc: &LayoutDoc) -> LayoutDoc {
    let mut out = prepare_legacy_parity_doc(doc, LEGACY_CDKEY_ACTIVITY_HASH);
    for sec in &mut out.sections {
        if sec.name.eq_ignore_ascii_case("WndBeInvite") {
            // Shipped `cdkey.ini` hides `WndBeInvite` (`Hide=1`); reveal so `[editinput]` is usable.
            sec.explicit.insert("Hide", RawValue::text("0"));
        } else if sec.name.eq_ignore_ascii_case("editinput") {
            sec.explicit.insert("Height", RawValue::text("20"));
        } else if sec.name.eq_ignore_ascii_case("closeBtn") {
            sec.explicit
                .insert("Script", RawValue::text(SCRIPT_HELP_CLOSE));
        } else if sec.name.eq_ignore_ascii_case("BtnActive") {
            sec.explicit
                .insert("Script", RawValue::text(SCRIPT_HELP_CDKEY_REDEEM));
        } else if sec.name.eq_ignore_ascii_case("btnactive0")
            || sec.name.eq_ignore_ascii_case("btnactive1")
        {
            sec.explicit
                .insert("Script", RawValue::text(SCRIPT_HELP_CDK_AWARD));
        }
    }
    out
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum HelpTab {
    #[default]
    Helper,
    Helper2,
    Trusteeship,
    CdKey,
}

impl HelpTab {
    fn from_raw_target(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "helper2" | "faq" | "equipguide" => Self::Helper2,
            "trusteeship" => Self::Trusteeship,
            "cdkey" | "activecode" => Self::CdKey,
            _ => Self::Helper,
        }
    }

    fn screen_hash(self) -> u32 {
        match self {
            Self::Helper => LEGACY_HELPER_HASH,
            Self::Helper2 => LEGACY_HELPER2_HASH,
            Self::Trusteeship => LEGACY_TRUSTEESHIP_HASH,
            Self::CdKey => LEGACY_CDKEY_ACTIVITY_HASH,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Helper => "KUiHelper / Hướng dẫn",
            Self::Helper2 => "KUiHelper2 / Hướng dẫn chi tiết",
            Self::Trusteeship => "KUiTrusteeship / Ủy thác",
            Self::CdKey => "KUiCdkeyActivity / Mã quà",
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct HelpUiState {
    pub(crate) active_tab: HelpTab,
    pub(crate) trusteeship_active: bool,
    pub(crate) cdkey_input: String,
    pub(crate) status_line: String,
}

impl HelpUiState {
    pub(crate) fn apply_open_arg(&mut self, arg: &str) {
        let trimmed = arg.trim();
        if self.active_tab == HelpTab::Trusteeship && !trimmed.is_empty() {
            self.status_line = trimmed.to_owned();
        }
    }

    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(
            hash,
            LEGACY_CDKEY_ACTIVITY_HASH
                | LEGACY_HELPER_HASH
                | LEGACY_HELPER2_HASH
                | LEGACY_TRUSTEESHIP_HASH
        )
    }

    fn close_screens(&self, shell: &mut jx2_ui::DawnUiShell) {
        let ids: Vec<_> = shell
            .screens()
            .iter()
            .filter(|s| Self::is_own_screen_hash(s.hash))
            .map(|s| s.id)
            .collect();
        for id in ids {
            let _ = shell.close(id);
        }
    }

    fn open_panel(&self, ctx: &mut ParityModuleCtx<'_>) {
        self.close_screens(ctx.shell);
        let target = self.active_tab.screen_hash();
        let Some(hash) = open_preferred_world_screen(
            ctx.shell,
            ctx.pak_source,
            ctx.audio,
            target,
            target,
            false,
        ) else {
            return;
        };
        let Some(screen) = ctx.shell.screens_mut().iter_mut().find(|s| s.hash == hash) else {
            return;
        };
        match hash {
            LEGACY_HELPER2_HASH => set_text_prop(screen, "TxtTitle", self.active_tab.label()),
            LEGACY_TRUSTEESHIP_HASH => set_text_prop(screen, "WndTitle", self.active_tab.label()),
            LEGACY_CDKEY_ACTIVITY_HASH => {
                if let Some(parent) = screen
                    .tree
                    .find("WndBeInvite")
                    .and_then(|id| screen.tree.widget_mut(id))
                {
                    parent.flags.remove(WidgetFlags::HIDDEN);
                }
                if let Some(edit_id) = screen.tree.find("editinput") {
                    if let Some(edit) = screen.tree.widget_mut(edit_id) {
                        edit.flags.remove(WidgetFlags::HIDDEN);
                        edit.flags.insert(WidgetFlags::INTERACTIVE);
                    }
                    screen.set_edit_text(edit_id, &self.cdkey_input);
                    let _ = screen.focus_edit(edit_id, ctx.now_ms);
                }
            }
            _ => {}
        }
        self.sync_status_widget(ctx.shell);
    }

    fn sync_status_widget(&self, shell: &mut jx2_ui::DawnUiShell) {
        if self.status_line.is_empty() {
            return;
        }
        if let Some(screen) = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_TRUSTEESHIP_HASH)
        {
            set_text_prop(screen, "txtSomeInfo", &self.status_line);
        }
    }

    fn read_cdkey_edit(&mut self, shell: &jx2_ui::DawnUiShell) -> String {
        if self.active_tab == HelpTab::CdKey {
            if let Some(screen) = shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_CDKEY_ACTIVITY_HASH)
            {
                if let Some(edit_id) = screen.tree.find("editinput") {
                    self.cdkey_input = screen.edit_value(edit_id).trim().to_owned();
                }
            }
        }
        self.cdkey_input.trim().to_owned()
    }
}

fn parse_help_open_target(raw: &str) -> Option<&str> {
    let trimmed = raw
        .trim()
        .trim_matches(|c| matches!(c, '"' | '\'' | '[' | ']'))
        .trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "help" | "helper" | "helper2" | "faq" | "newplayer" | "trusteeship" | "cdkey"
        | "activecode" | "equipguide" => Some(trimmed),
        _ => None,
    }
}

fn parse_open_script_target(script: &str) -> Option<&str> {
    let inner = script.trim().strip_prefix("Open(")?.strip_suffix(')')?;
    parse_help_open_target(inner)
}

impl ParityScreenModule for HelpUiState {
    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        for (hash, prepare) in [
            (
                LEGACY_HELPER_HASH,
                prepare_helper_layout as fn(&LayoutDoc) -> LayoutDoc,
            ),
            (LEGACY_HELPER2_HASH, prepare_helper2_layout),
            (LEGACY_TRUSTEESHIP_HASH, prepare_trusteeship_layout),
            (LEGACY_CDKEY_ACTIVITY_HASH, prepare_cdkey_layout),
        ] {
            if let Some(archive) = archives.iter().find(|pak| pak.contains_hash(hash)) {
                if let Ok(doc) = load_layout_from_pak(archive, hash) {
                    docs.push(prepare(&doc));
                }
            }
        }
    }

    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        _pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        let buttons: &[(&str, &str)] = match screen.hash {
            LEGACY_HELPER2_HASH => &[("BtnClose", SCRIPT_HELP_CLOSE)],
            LEGACY_TRUSTEESHIP_HASH => &[
                ("BtnClose", SCRIPT_HELP_CLOSE),
                ("BtnCancel", SCRIPT_HELP_CLOSE),
                ("BtnHelp", SCRIPT_HELP_TAB_HELPER2),
                ("BtnTrusteeship", SCRIPT_HELP_TRUSTEESHIP_TOGGLE),
            ],
            LEGACY_CDKEY_ACTIVITY_HASH => &[
                ("closeBtn", SCRIPT_HELP_CLOSE),
                ("BtnActive", SCRIPT_HELP_CDKEY_REDEEM),
                ("btnactive0", SCRIPT_HELP_CDK_AWARD),
                ("btnactive1", SCRIPT_HELP_CDK_AWARD),
            ],
            _ => return,
        };
        for &(name, script) in buttons {
            set_widget_button(screen, name, Some(script));
        }
    }

    fn handle_open_target(
        &mut self,
        target: OpenTarget,
        raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        if target != OpenTarget::Help {
            return false;
        }
        let requested = HelpTab::from_raw_target(raw_target);
        let already_open = ctx
            .shell
            .screens()
            .iter()
            .any(|s| Self::is_own_screen_hash(s.hash));
        if already_open && self.active_tab == requested {
            self.close_screens(ctx.shell);
            return true;
        }
        self.active_tab = requested;
        self.open_panel(ctx);
        true
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        match action {
            UiAction::OpenScreen(raw) => {
                if let Some(target) = parse_help_open_target(raw) {
                    let target = target.to_owned();
                    return self.handle_open_target(OpenTarget::Help, &target, ctx);
                }
                false
            }
            UiAction::TextCommitted { widget, text } => {
                let is_cdkey_edit = ctx
                    .shell
                    .screens()
                    .iter()
                    .find(|s| s.hash == LEGACY_CDKEY_ACTIVITY_HASH)
                    .and_then(|s| s.tree.find("editinput"))
                    == Some(*widget);
                if is_cdkey_edit {
                    self.cdkey_input = text.trim().to_owned();
                    return true;
                }
                false
            }
            UiAction::RunScript(token) => {
                if let Some(target) = parse_open_script_target(token) {
                    let target = target.to_owned();
                    return self.handle_open_target(OpenTarget::Help, &target, ctx);
                }
                match token.as_str() {
                    SCRIPT_INTERACTIVE_HELP => {
                        self.handle_open_target(OpenTarget::Help, "helper2", ctx)
                    }
                    SCRIPT_HELP_CLOSE => {
                        self.close_screens(ctx.shell);
                        true
                    }
                    SCRIPT_HELP_TAB_HELPER => {
                        self.active_tab = HelpTab::Helper;
                        self.open_panel(ctx);
                        true
                    }
                    SCRIPT_HELP_TAB_TRUSTEESHIP => {
                        self.active_tab = HelpTab::Trusteeship;
                        self.open_panel(ctx);
                        true
                    }
                    SCRIPT_HELP_TAB_CDKEY => {
                        self.active_tab = HelpTab::CdKey;
                        self.open_panel(ctx);
                        true
                    }
                    SCRIPT_HELP_TAB_HELPER2 => {
                        self.active_tab = HelpTab::Helper2;
                        self.open_panel(ctx);
                        true
                    }
                    SCRIPT_HELP_TRUSTEESHIP_TOGGLE => {
                        self.trusteeship_active = !self.trusteeship_active;
                        self.status_line = if self.trusteeship_active {
                            "Ủy thác rời mạng: ĐANG BẬT".into()
                        } else {
                            "Ủy thác rời mạng: ĐÃ TẮT".into()
                        };
                        self.sync_status_widget(ctx.shell);
                        true
                    }
                    SCRIPT_HELP_CDKEY_REDEEM => {
                        let code = self.read_cdkey_edit(ctx.shell);
                        if code.is_empty() {
                            return true;
                        }
                        if let Some(param) = code
                            .strip_prefix("award:")
                            .and_then(|s| s.trim().parse::<u32>().ok())
                        {
                            ctx.session
                                .send_act_cdk_get_award(C2sActCdkGetAward { param });
                        } else {
                            ctx.session.send_active_code(C2sActiveCode { code });
                        }
                        true
                    }
                    SCRIPT_HELP_CDK_AWARD => {
                        let code = self.read_cdkey_edit(ctx.shell);
                        if let Ok(param) = code.parse::<u32>() {
                            ctx.session
                                .send_act_cdk_get_award(C2sActCdkGetAward { param });
                        } else if code.is_empty() {
                            ctx.session
                                .send_act_cdk_get_award(C2sActCdkGetAward { param: 0 });
                        }
                        true
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    fn on_parity_s2c(&mut self, _event: &ParityS2cEvent, _ctx: &mut ParityModuleCtx<'_>) -> bool {
        false
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_app::GameSession;
    use jx2_protocol::ClientPacket;
    use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
    use jx2_ui::{DawnUiShell, DrawList, LayoutLoader, PointI};
    use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
    use jx2_world::WorldSimulation;

    fn load_help_docs(state: &HelpUiState) -> Option<Vec<LayoutDoc>> {
        let data = std::path::Path::new(r"D:\Games\Volam\Client-2021-Offline-Original\data");
        let paths = [data.join("update_c.pak"), data.join("ui.pak")];
        if paths.iter().any(|p| !p.is_file()) {
            eprintln!("Skipping help test because client archives are missing");
            return None;
        }
        let archives = paths.map(|path| PakArchive::open(path).expect("open help archive"));
        let mut docs = Vec::new();
        state.load_layouts(&archives, &mut docs);
        Some(docs)
    }

    fn test_session() -> GameSession {
        let client_path = std::path::Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
        let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
        for pak in ["update_c.pak"]
            .into_iter()
            .chain(jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            vfs.add_package(
                PakArchive::open(client_path.join("data").join(pak)).expect("world archive"),
            );
        }
        GameSession::new(WorldSimulation::new(std::sync::Arc::new(vfs)).expect("world simulation"))
    }

    #[test]
    fn help_handles_run_script_and_open_screen_for_help_and_trusteeship() {
        let mut state = HelpUiState::default();
        let Some(docs) = load_help_docs(&state) else {
            return;
        };
        let mut session = test_session();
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

        assert!(state.handle_ui_action(&UiAction::OpenScreen("[[trusteeship]]".into()), &mut ctx));
        assert_eq!(state.active_tab, HelpTab::Trusteeship);
        assert_eq!(ctx.shell.screens()[0].hash, LEGACY_TRUSTEESHIP_HASH);
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_HELP_TRUSTEESHIP_TOGGLE.into()),
            &mut ctx
        ));
        let screen = &ctx.shell.screens()[0];
        let info = screen
            .tree
            .widget(screen.tree.find("txtSomeInfo").unwrap())
            .unwrap();
        assert!(!state.status_line.is_empty());
        assert_eq!(
            info.props.get_text("$Text").as_deref(),
            Some(state.status_line.as_str())
        );

        assert!(state.handle_ui_action(&UiAction::RunScript("Open([[help]])".into()), &mut ctx));
        assert_eq!(state.active_tab, HelpTab::Helper);
        assert_eq!(ctx.shell.screens()[0].hash, LEGACY_HELPER_HASH);
        assert!(state.handle_ui_action(&UiAction::OpenScreen("help".into()), &mut ctx));
        assert!(ctx.shell.screens().is_empty());

        assert!(state.handle_ui_action(&UiAction::OpenScreen("helper2".into()), &mut ctx));
        assert_eq!(ctx.shell.screens()[0].hash, LEGACY_HELPER2_HASH);
        assert!(state.handle_ui_action(
            &UiAction::RunScript("Open([[trusteeship]])".into()),
            &mut ctx
        ));
        assert_eq!(state.active_tab, HelpTab::Trusteeship);
        assert_eq!(ctx.shell.screens()[0].hash, LEGACY_TRUSTEESHIP_HASH);
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_HELP_TAB_HELPER2.into()),
            &mut ctx
        ));
        assert_eq!(ctx.shell.screens()[0].hash, LEGACY_HELPER2_HASH);
    }

    #[test]
    fn help_load_layouts_registers_all_four_pak_hashes_and_omits_synthetic_overlay() {
        let state = HelpUiState::default();
        let Some(docs) = load_help_docs(&state) else {
            return;
        };
        let hashes = [0xba19_49a7, 0xf8f5_17a8, 0x97e4_70c1, 0x7cb7_808d];
        for hash in hashes {
            assert!(
                docs.iter().any(|doc| doc.hash == hash),
                "missing layout {hash:#x}"
            );
        }
        let session = test_session();
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        for hash in hashes {
            assert!(shell.open(hash));
            let screen = shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == hash)
                .unwrap();
            state.bind_widgets(screen, None);
            let widget = |name: &str| {
                screen
                    .tree
                    .find(name)
                    .and_then(|id| screen.tree.widget(id))
                    .unwrap_or_else(|| panic!("missing {name} in {hash:#x}"))
            };
            let check_script = |name: &str, script: &str| {
                assert_eq!(
                    widget(name).props.get_text("Script").as_deref(),
                    Some(script),
                    "script for {name}"
                )
            };
            match hash {
                LEGACY_HELPER_HASH => {
                    assert!(!widget("Main").flags.contains(WidgetFlags::HIDDEN));
                    assert!(widget("Main_01").flags.contains(WidgetFlags::HIDDEN));
                }
                LEGACY_HELPER2_HASH => {
                    assert!(screen.tree.find("ImgMain").is_some());
                    assert_eq!(widget("TxtTitle").class, WndClass::WndText);
                    check_script("BtnClose", SCRIPT_HELP_CLOSE);
                }
                LEGACY_TRUSTEESHIP_HASH => {
                    for name in ["BtnHelp", "BtnClose"] {
                        let rect = widget(name).absolute;
                        assert!(rect.width > 0 && rect.height > 0);
                    }
                    check_script("BtnHelp", SCRIPT_HELP_TAB_HELPER2);
                    check_script("BtnClose", SCRIPT_HELP_CLOSE);
                    check_script("BtnCancel", SCRIPT_HELP_CLOSE);
                    check_script("BtnTrusteeship", SCRIPT_HELP_TRUSTEESHIP_TOGGLE);
                    for name in ["WndTitle", "txtSomeInfo"] {
                        assert_eq!(widget(name).class, WndClass::WndText);
                    }
                }
                LEGACY_CDKEY_ACTIVITY_HASH => {
                    assert!(!widget("WndBeInvite").flags.contains(WidgetFlags::HIDDEN));
                    assert!(widget("editinput").absolute.height > 0);
                    check_script("closeBtn", SCRIPT_HELP_CLOSE);
                    check_script("BtnActive", SCRIPT_HELP_CDKEY_REDEEM);
                    check_script("btnactive0", SCRIPT_HELP_CDK_AWARD);
                    check_script("btnactive1", SCRIPT_HELP_CDK_AWARD);
                }
                _ => unreachable!(),
            }
            let mut part = DrawList::default();
            state.draw_screen_overlay(
                screen,
                &mut part,
                (800, 600),
                &session,
                PointI::new(0, 0),
                &FixedMetrics { per_char: 8 },
            );
            assert!(part.is_empty());
        }
    }

    #[test]
    fn cdkey_edit_and_redeem_sends_active_code_and_award_packets() {
        let mut state = HelpUiState::default();
        let Some(docs) = load_help_docs(&state) else {
            return;
        };
        let mut session = test_session();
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

        assert!(state.handle_ui_action(&UiAction::OpenScreen("cdkey".into()), &mut ctx));
        let screen = ctx
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_CDKEY_ACTIVITY_HASH)
            .expect("CD-key screen");
        let edit_id = screen.tree.find("editinput").expect("editinput");
        let parent_id = screen.tree.find("WndBeInvite").unwrap();
        for id in [parent_id, edit_id] {
            assert!(!screen
                .tree
                .widget(id)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN));
        }
        assert!(screen
            .tree
            .widget(edit_id)
            .unwrap()
            .flags
            .contains(WidgetFlags::INTERACTIVE));
        screen.set_edit_text(edit_id, "JX2-2026-VIP");

        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_HELP_CDKEY_REDEEM.into()),
            &mut ctx
        ));
        assert_eq!(state.cdkey_input, "JX2-2026-VIP");
        assert!(
            state.status_line.is_empty(),
            "CD-key must stay out of trusteeship"
        );
        let sent = ctx.session.drain_outbound_packets();
        assert_eq!(
            sent,
            vec![ClientPacket::ActiveCode(C2sActiveCode {
                code: "JX2-2026-VIP".into(),
            })]
        );

        let screen = ctx
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_CDKEY_ACTIVITY_HASH)
            .expect("CD-key screen");
        let edit_id = screen.tree.find("editinput").expect("editinput");
        screen.set_edit_text(edit_id, "42");
        assert!(
            state.handle_ui_action(&UiAction::RunScript(SCRIPT_HELP_CDK_AWARD.into()), &mut ctx)
        );
        assert_eq!(
            ctx.session.drain_outbound_packets(),
            vec![ClientPacket::ActCdkGetAward(C2sActCdkGetAward {
                param: 42
            })]
        );

        let screen = ctx
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_CDKEY_ACTIVITY_HASH)
            .expect("CD-key screen");
        let edit_id = screen.tree.find("editinput").expect("editinput");
        screen.set_edit_text(edit_id, "   ");
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_HELP_CDKEY_REDEEM.into()),
            &mut ctx
        ));
        assert!(state.cdkey_input.is_empty());
        assert!(ctx.session.drain_outbound_packets().is_empty());
    }
}
