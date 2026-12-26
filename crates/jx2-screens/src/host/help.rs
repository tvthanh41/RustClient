//! Help encyclopedia, trusteeship, and CD-key / active-code redemption UI state (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;

use jx2_app::{GameSession, GameSessionParityExt, ParityS2cEvent};
use jx2_protocol::{C2sActCdkGetAward, C2sActiveCode, S2cOpenUiSync};
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{parse_layout, DrawList, OpenScreen, PointI, UiAction, WidgetFlags};

use crate::host::meridian::push_overlay_text;
use crate::host::trade::set_text_prop;
use crate::host::world_huds::SCRIPT_INTERACTIVE_HELP;
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::set_widget_button;
use crate::role_select::prepend_panel_and_edit_backgrounds;
use crate::script_bridge::OpenTarget;

// TODO(FEAT-23-STAGE2): replace synthetic placeholder hashes with verified PAK INI hashes.
pub const LEGACY_HELPER_HASH: u32 = 0x5d92_10a1;
pub const LEGACY_HELPER2_HASH: u32 = 0x5d92_10a2;
pub const LEGACY_TRUSTEESHIP_HASH: u32 = 0x6b21_4401;
pub(crate) const HELP_PANEL_HASH: u32 = 0x4A58_3731;

const SCRIPT_HELP_CLOSE: &str = "__jx2_help_close()";
const SCRIPT_HELP_TAB_HELPER: &str = "__jx2_help_tab:helper";
const SCRIPT_HELP_TAB_TRUSTEESHIP: &str = "__jx2_help_tab:trusteeship";
const SCRIPT_HELP_TAB_CDKEY: &str = "__jx2_help_tab:cdkey";
const SCRIPT_HELP_TOPIC_PREV: &str = "__jx2_help_topic_prev()";
const SCRIPT_HELP_TOPIC_NEXT: &str = "__jx2_help_topic_next()";
const SCRIPT_HELP_TRUSTEESHIP_TOGGLE: &str = "__jx2_help_trusteeship_toggle()";
const SCRIPT_HELP_CDKEY_REDEEM: &str = "__jx2_help_cdkey_redeem()";
const SCRIPT_HELP_CDK_AWARD: &str = "__jx2_help_cdk_award()";

const HELP_TOPICS: [(&str, &str); 4] = [
    (
        "Điều khiển cơ bản",
        "Chuột trái: Di chuyển / Tấn công | Chuột phải: Kỹ năng phụ | F1: Trợ giúp",
    ),
    (
        "Giao diện nhân vật (F3 / F4 / F5)",
        "F3: Thuộc tính | F4: Hành trang | F5: Võ công & Kỹ năng sống",
    ),
    (
        "Ủy thác rời mạng (Trusteeship)",
        "Chọn chế độ ủy thác và bật để tích lũy kinh nghiệm khi rời mạng.",
    ),
    (
        "Nhập mã quà tặng (CD-Key)",
        "Nhập mã kích hoạt sự kiện và nhấn Đổi quà để nhận thưởng.",
    ),
];

const HELP_PANEL_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=150\nTop=64\nWidth=500\nHeight=380\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=280\nHeight=22\nFont=14\nColor=255,232,160\n$Text=HELP / TRUSTEESHIP / CD-KEY\n\
[BtnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=432\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[BtnHelper]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=40\nWidth=110\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Helper (F1)\n\
[BtnTrusteeship]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=134\nTop=40\nWidth=120\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Trusteeship\n\
[BtnCdKey]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=262\nTop=40\nWidth=110\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=CD-Key\n\
[EditCdKey]\n._WndType=WndEdit\n._Parent=Main\nLeft=16\nTop=116\nWidth=316\nHeight=24\nFont=12\nColor=255,255,255\nMaxLen=31\n$Text=\n\
[BtnCdkAward]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=340\nTop=116\nWidth=144\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Claim Award\n\
[BtnTopicPrev]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=338\nWidth=88\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Prev Topic\n\
[BtnTopicNext]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=112\nTop=338\nWidth=88\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next Topic\n\
[BtnTrusteeshipToggle]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=208\nTop=338\nWidth=136\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Toggle Trustee\n\
[BtnRedeem]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=352\nTop=338\nWidth=132\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Redeem Code\n";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum HelpTab {
    #[default]
    Helper,
    Trusteeship,
    CdKey,
}

impl HelpTab {
    fn from_raw_target(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "trusteeship" => Self::Trusteeship,
            "cdkey" | "activecode" => Self::CdKey,
            _ => Self::Helper,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Helper => "KUiHelper / Hướng dẫn",
            Self::Trusteeship => "KUiTrusteeship / Ủy thác",
            Self::CdKey => "KUiCdkeyActivity / Mã quà",
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct HelpUiState {
    pub(crate) active_tab: HelpTab,
    pub(crate) topic_index: usize,
    pub(crate) trusteeship_active: bool,
    pub(crate) cdkey_input: String,
    pub(crate) status_line: String,
}

impl HelpUiState {
    pub(crate) fn apply_open_arg(&mut self, arg: &str) {
        let trimmed = arg.trim();
        if let Ok(idx) = trimmed.parse::<usize>() {
            if (1..=HELP_TOPICS.len()).contains(&idx) {
                self.topic_index = idx - 1;
                return;
            }
        }
        if !trimmed.is_empty() {
            self.status_line = trimmed.to_owned();
        }
    }

    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(
            hash,
            HELP_PANEL_HASH | LEGACY_HELPER_HASH | LEGACY_HELPER2_HASH | LEGACY_TRUSTEESHIP_HASH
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
        let doc = parse_layout(HELP_PANEL_INI, HELP_PANEL_HASH);
        ctx.shell.loader_mut().upsert(doc);
        if ctx.shell.open(HELP_PANEL_HASH) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == HELP_PANEL_HASH)
            {
                set_text_prop(screen, "WndTitle", self.active_tab.label());
                set_widget_button(screen, "BtnClose", Some(SCRIPT_HELP_CLOSE));
                set_widget_button(screen, "BtnHelper", Some(SCRIPT_HELP_TAB_HELPER));
                set_widget_button(screen, "BtnTrusteeship", Some(SCRIPT_HELP_TAB_TRUSTEESHIP));
                set_widget_button(screen, "BtnCdKey", Some(SCRIPT_HELP_TAB_CDKEY));
                set_widget_button(screen, "BtnTopicPrev", Some(SCRIPT_HELP_TOPIC_PREV));
                set_widget_button(screen, "BtnTopicNext", Some(SCRIPT_HELP_TOPIC_NEXT));
                set_widget_button(
                    screen,
                    "BtnTrusteeshipToggle",
                    Some(SCRIPT_HELP_TRUSTEESHIP_TOGGLE),
                );
                set_widget_button(screen, "BtnRedeem", Some(SCRIPT_HELP_CDKEY_REDEEM));
                set_widget_button(screen, "BtnCdkAward", Some(SCRIPT_HELP_CDK_AWARD));

                let show_cdkey = self.active_tab == HelpTab::CdKey;
                if let Some(award_id) = screen.tree.find("BtnCdkAward") {
                    if let Some(w) = screen.tree.widget_mut(award_id) {
                        w.flags.set(WidgetFlags::HIDDEN, !show_cdkey);
                        w.flags.set(WidgetFlags::INTERACTIVE, show_cdkey);
                    }
                }
                if let Some(edit_id) = screen.tree.find("EditCdKey") {
                    if let Some(w) = screen.tree.widget_mut(edit_id) {
                        w.flags.set(WidgetFlags::HIDDEN, !show_cdkey);
                        w.flags.set(WidgetFlags::INTERACTIVE, show_cdkey);
                    }
                    if show_cdkey {
                        screen.set_edit_text(edit_id, &self.cdkey_input);
                        let _ = screen.focus_edit(edit_id, ctx.now_ms);
                    } else {
                        let _ = screen.blur_edit();
                    }
                }
            }
        }
    }

    fn read_cdkey_edit(&mut self, shell: &jx2_ui::DawnUiShell) -> String {
        if self.active_tab == HelpTab::CdKey {
            if let Some(screen) = shell
                .screens()
                .iter()
                .find(|s| Self::is_own_screen_hash(s.hash))
            {
                if let Some(edit_id) = screen.tree.find("EditCdKey") {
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
        "help" | "helper" | "faq" | "newplayer" | "trusteeship" | "cdkey" | "activecode"
        | "equipguide" => Some(trimmed),
        _ => None,
    }
}

fn parse_open_script_target(script: &str) -> Option<&str> {
    let inner = script.trim().strip_prefix("Open(")?.strip_suffix(')')?;
    parse_help_open_target(inner)
}

impl ParityScreenModule for HelpUiState {
    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        _pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        if !Self::is_own_screen_hash(screen.hash) {
            return;
        }
        set_widget_button(screen, "BtnClose", Some(SCRIPT_HELP_CLOSE));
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
                    .find(|s| Self::is_own_screen_hash(s.hash))
                    .and_then(|s| s.tree.find("EditCdKey"))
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
                    SCRIPT_HELP_TOPIC_PREV => {
                        self.topic_index = if self.topic_index == 0 {
                            HELP_TOPICS.len() - 1
                        } else {
                            self.topic_index - 1
                        };
                        true
                    }
                    SCRIPT_HELP_TOPIC_NEXT => {
                        self.topic_index = (self.topic_index + 1) % HELP_TOPICS.len();
                        true
                    }
                    SCRIPT_HELP_TRUSTEESHIP_TOGGLE => {
                        self.trusteeship_active = !self.trusteeship_active;
                        self.status_line = if self.trusteeship_active {
                            "Ủy thác rời mạng: ĐANG BẬT".into()
                        } else {
                            "Ủy thác rời mạng: ĐÃ TẮT".into()
                        };
                        true
                    }
                    SCRIPT_HELP_CDKEY_REDEEM => {
                        let code = self.read_cdkey_edit(ctx.shell);
                        if code.is_empty() {
                            self.status_line = "Vui lòng nhập mã CD-Key hợp lệ.".into();
                        } else if let Some(param) = code
                            .strip_prefix("award:")
                            .and_then(|s| s.trim().parse::<u32>().ok())
                        {
                            ctx.session
                                .send_act_cdk_get_award(C2sActCdkGetAward { param });
                            self.status_line = format!("Đã gửi yêu cầu nhận thưởng CDK #{param}.");
                        } else {
                            ctx.session
                                .send_active_code(C2sActiveCode { code: code.clone() });
                            self.status_line = format!("Đã gửi yêu cầu kiểm tra mã: {code}");
                        }
                        true
                    }
                    SCRIPT_HELP_CDK_AWARD => {
                        let code = self.read_cdkey_edit(ctx.shell);
                        if let Ok(param) = code.parse::<u32>() {
                            ctx.session
                                .send_act_cdk_get_award(C2sActCdkGetAward { param });
                            self.status_line = format!("Đã gửi yêu cầu nhận thưởng CDK #{param}.");
                        } else if code.is_empty() {
                            ctx.session
                                .send_act_cdk_get_award(C2sActCdkGetAward { param: 0 });
                            self.status_line =
                                "Đã gửi yêu cầu nhận thưởng CDK mặc định (#0).".into();
                        } else {
                            self.status_line =
                                "ID phần thưởng CDK phải là số nguyên không âm.".into();
                        }
                        true
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    fn on_open_ui(&mut self, event: S2cOpenUiSync, ctx: &mut ParityModuleCtx<'_>) -> bool {
        // TODO(FEAT-23-STAGE2): verify authoritative server S2cOpenUiSync ui_id for Helper/Trusteeship/CdKey (1001 is provisional).
        if event.ui_id == 1001 {
            self.active_tab = HelpTab::Helper;
            self.open_panel(ctx);
            return true;
        }
        false
    }

    fn on_parity_s2c(&mut self, _event: &ParityS2cEvent, _ctx: &mut ParityModuleCtx<'_>) -> bool {
        false
    }

    fn draw_screen_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        viewport: (i32, i32),
        _session: &GameSession,
        _last_cursor: PointI,
        _metrics: &dyn TextMetrics,
    ) {
        if !Self::is_own_screen_hash(screen.hash) {
            return;
        }
        let Some((root_rect, clip)) = prepend_panel_and_edit_backgrounds(
            screen,
            part,
            viewport,
            [20, 24, 36, 232],
            [118, 128, 152, 255],
            &["EditCdKey"],
        ) else {
            return;
        };
        match self.active_tab {
            HelpTab::Helper => {
                let (title, body) = HELP_TOPICS[self.topic_index % HELP_TOPICS.len()];
                push_overlay_text(
                    part,
                    screen,
                    clip,
                    jx2_ui::RectI::new(root_rect.x + 18, root_rect.y + 80, 464, 24),
                    &format!(
                        "Chủ đề {}/{}: {title}",
                        self.topic_index + 1,
                        HELP_TOPICS.len()
                    ),
                    [255, 224, 140],
                );
                push_overlay_text(
                    part,
                    screen,
                    clip,
                    jx2_ui::RectI::new(root_rect.x + 18, root_rect.y + 112, 464, 120),
                    body,
                    [225, 232, 244],
                );
            }
            HelpTab::Trusteeship => {
                let state = if self.trusteeship_active {
                    "BẬT"
                } else {
                    "TẮT"
                };
                push_overlay_text(
                    part,
                    screen,
                    clip,
                    jx2_ui::RectI::new(root_rect.x + 18, root_rect.y + 84, 464, 24),
                    &format!("Trạng thái ủy thác: {state}"),
                    [160, 235, 180],
                );
            }
            HelpTab::CdKey => {
                push_overlay_text(
                    part,
                    screen,
                    clip,
                    jx2_ui::RectI::new(root_rect.x + 18, root_rect.y + 84, 464, 24),
                    &format!(
                        "Mã CD-Key: {}",
                        if self.cdkey_input.is_empty() {
                            "<trống>"
                        } else {
                            &self.cdkey_input
                        }
                    ),
                    [220, 232, 248],
                );
            }
        }
        if !self.status_line.is_empty() {
            push_overlay_text(
                part,
                screen,
                clip,
                jx2_ui::RectI::new(root_rect.x + 18, root_rect.y + 296, 464, 24),
                &self.status_line,
                [255, 200, 120],
            );
        }
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_protocol::ClientPacket;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::{DawnUiShell, LayoutLoader};
    use jx2_vfs::{FindFileMode, VirtualFileSystem};
    use jx2_world::WorldSimulation;

    fn test_session() -> Option<GameSession> {
        let client_path = std::path::Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
        let vfs = std::sync::Arc::new(VirtualFileSystem::new(
            if client_path.exists() {
                client_path
            } else {
                std::path::Path::new(".")
            },
            FindFileMode::DiskFirst,
        ));
        let sim = WorldSimulation::new(vfs).ok()?;
        Some(GameSession::new(sim))
    }

    #[test]
    fn help_handles_run_script_and_open_screen_for_help_and_trusteeship() {
        let Some(mut session) = test_session() else {
            return;
        };
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(Vec::new()),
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

        let mut state = HelpUiState::default();
        assert!(state.handle_ui_action(&UiAction::OpenScreen("[[trusteeship]]".into()), &mut ctx));
        assert_eq!(state.active_tab, HelpTab::Trusteeship);
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == HELP_PANEL_HASH));

        assert!(state.handle_ui_action(&UiAction::RunScript("Open([[help]])".into()), &mut ctx));
        assert_eq!(state.active_tab, HelpTab::Helper);

        assert!(state.handle_ui_action(&UiAction::OpenScreen("help".into()), &mut ctx));
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == HELP_PANEL_HASH));

        assert!(state.handle_ui_action(
            &UiAction::RunScript("Open([[trusteeship]])".into()),
            &mut ctx
        ));
        assert_eq!(state.active_tab, HelpTab::Trusteeship);
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == HELP_PANEL_HASH));
    }

    #[test]
    fn cdkey_edit_and_redeem_sends_active_code_and_award_packets() {
        let Some(mut session) = test_session() else {
            return;
        };
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(Vec::new()),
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

        let mut state = HelpUiState::default();
        assert!(state.handle_ui_action(&UiAction::OpenScreen("cdkey".into()), &mut ctx));
        let screen = ctx
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == HELP_PANEL_HASH)
            .expect("help screen");
        let edit_id = screen.tree.find("EditCdKey").expect("EditCdKey");
        screen.set_edit_text(edit_id, "JX2-2026-VIP");

        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_HELP_CDKEY_REDEEM.into()),
            &mut ctx
        ));
        assert_eq!(state.cdkey_input, "JX2-2026-VIP");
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
            .find(|s| s.hash == HELP_PANEL_HASH)
            .expect("help screen");
        let edit_id = screen.tree.find("EditCdKey").expect("EditCdKey");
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
            .find(|s| s.hash == HELP_PANEL_HASH)
            .expect("help screen");
        let edit_id = screen.tree.find("EditCdKey").expect("EditCdKey");
        screen.set_edit_text(edit_id, "   ");
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_HELP_CDKEY_REDEEM.into()),
            &mut ctx
        ));
        assert!(state.cdkey_input.is_empty());
        assert!(ctx.session.drain_outbound_packets().is_empty());
    }
}
