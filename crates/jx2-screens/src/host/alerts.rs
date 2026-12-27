//! Countdown dialog, anti-addiction, carry/repair alerts, and follow-info HUD state (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;

use jx2_app::{GameSession, ParityS2cEvent};
use jx2_protocol::S2cServerGateMessageSync;
use jx2_text::tcvn3_to_utf8;
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{parse_layout, DrawList, OpenScreen, PointI, UiAction};

use crate::host::meridian::push_overlay_text;
use crate::host::trade::set_text_prop;
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::set_widget_button;
use crate::role_select::prepend_panel_background;
use crate::script_bridge::OpenTarget;

// TODO(FEAT-23-STAGE2): replace synthetic placeholder hashes with verified PAK INI hashes.
pub const LEGACY_CARRY_ALERT_HASH: u32 = 0x710a_3301;
pub const LEGACY_EQUIP_REPAIR_ALERT_HASH: u32 = 0x710a_3302;
pub const LEGACY_FOLLOW_INFO_HASH: u32 = 0x710a_3303;
pub const LEGACY_COUNTDOWN_HASH: u32 = 0x710a_3304;
pub(crate) const ALERTS_PANEL_HASH: u32 = 0x4A58_3732;

const SCRIPT_ALERTS_CLOSE: &str = "__jx2_alerts_close()";
const SCRIPT_ALERTS_CARRY_ACK: &str = "__jx2_alerts_carry_ack()";
const SCRIPT_ALERTS_REPAIR_ACK: &str = "__jx2_alerts_repair_ack()";
const SCRIPT_ALERTS_CANCEL_FOLLOW: &str = "__jx2_alerts_cancel_follow()";
const SCRIPT_ALERTS_COUNTDOWN_START: &str = "__jx2_alerts_countdown_start()";
const SCRIPT_ALERTS_COUNTDOWN_CHOICE_0: &str = "__jx2_alerts_countdown_choice_0()";
const SCRIPT_ALERTS_COUNTDOWN_CHOICE_1: &str = "__jx2_alerts_countdown_choice_1()";

const ALERTS_PANEL_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=180\nTop=88\nWidth=440\nHeight=320\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=280\nHeight=22\nFont=14\nColor=255,232,160\n$Text=ALERTS / FOLLOW / COUNTDOWN\n\
[BtnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=372\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[BtnChoice0]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=242\nWidth=196\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Choice 1\n\
[BtnChoice1]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=228\nTop=242\nWidth=196\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Choice 2\n\
[BtnCarryAck]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=276\nWidth=96\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Carry OK\n\
[BtnRepairAck]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=118\nTop=276\nWidth=96\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Repair OK\n\
[BtnCancelFollow]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=220\nTop=276\nWidth=104\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Stop Follow\n\
[BtnCountdown]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=330\nTop=276\nWidth=94\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Countdown\n";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum AlertKind {
    #[default]
    CarryAlert,
    EquipmentRepairAlert,
    FollowInfo,
    FollowInfoDeath,
    FollowInfoRepair,
    CountDown,
    AntiAddiction,
    Notice,
}

impl AlertKind {
    fn from_raw_target(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "countdown" => Self::CountDown,
            "antiaddiction" => Self::AntiAddiction,
            "repair" | "equiprepair" => Self::EquipmentRepairAlert,
            "follow" | "followinfo" => Self::FollowInfo,
            "followdeath" => Self::FollowInfoDeath,
            "followrepair" => Self::FollowInfoRepair,
            "notice" | "newsmessage" | "largemsg" | "sysnotice" => Self::Notice,
            _ => Self::CarryAlert,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::CarryAlert => "KUiCarryAlert / Cảnh báo quá tải",
            Self::EquipmentRepairAlert => "KUiEquipmentRepairAlert / Sửa trang bị",
            Self::FollowInfo => "KUiFollowInfo / Đang theo sau",
            Self::FollowInfoDeath => "KUiFollowInfoDeath / Hồi sinh",
            Self::FollowInfoRepair => "KUiFollowInfoRepair / Sửa đồ",
            Self::CountDown => "KUiCountDown / Đếm ngược",
            Self::AntiAddiction => "KUiAntiEnthrallment / Chống nghiện",
            Self::Notice => "KUiNotice / Thông báo máy chủ",
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct AlertsUiState {
    pub(crate) active_kind: AlertKind,
    pub(crate) carry_alert_active: bool,
    pub(crate) repair_alert_active: bool,
    pub(crate) follow_target_id: Option<u32>,
    pub(crate) follow_target_name: String,
    pub(crate) anti_addiction_kind: u32,
    pub(crate) anti_addiction_value_lo: u32,
    pub(crate) anti_addiction_value_hi: u32,
    pub(crate) message: String,
}

impl AlertsUiState {
    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(
            hash,
            ALERTS_PANEL_HASH
                | LEGACY_CARRY_ALERT_HASH
                | LEGACY_EQUIP_REPAIR_ALERT_HASH
                | LEGACY_FOLLOW_INFO_HASH
                | LEGACY_COUNTDOWN_HASH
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
        let doc = parse_layout(ALERTS_PANEL_INI, ALERTS_PANEL_HASH);
        ctx.shell.loader_mut().upsert(doc);
        if ctx.shell.open(ALERTS_PANEL_HASH) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == ALERTS_PANEL_HASH)
            {
                set_text_prop(screen, "WndTitle", self.active_kind.label());
                set_widget_button(screen, "BtnClose", Some(SCRIPT_ALERTS_CLOSE));
                set_widget_button(screen, "BtnChoice0", Some(SCRIPT_ALERTS_COUNTDOWN_CHOICE_0));
                set_widget_button(screen, "BtnChoice1", Some(SCRIPT_ALERTS_COUNTDOWN_CHOICE_1));
                set_widget_button(screen, "BtnCarryAck", Some(SCRIPT_ALERTS_CARRY_ACK));
                set_widget_button(screen, "BtnRepairAck", Some(SCRIPT_ALERTS_REPAIR_ACK));
                set_widget_button(screen, "BtnCancelFollow", Some(SCRIPT_ALERTS_CANCEL_FOLLOW));
                set_widget_button(screen, "BtnCountdown", Some(SCRIPT_ALERTS_COUNTDOWN_START));
            }
        }
    }
}

impl ParityScreenModule for AlertsUiState {
    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        _pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        if !Self::is_own_screen_hash(screen.hash) {
            return;
        }
        set_widget_button(screen, "BtnClose", Some(SCRIPT_ALERTS_CLOSE));
    }

    fn handle_open_target(
        &mut self,
        target: OpenTarget,
        raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        if target != OpenTarget::Alerts {
            return false;
        }
        let requested = AlertKind::from_raw_target(raw_target);
        let already_open = ctx
            .shell
            .screens()
            .iter()
            .any(|s| Self::is_own_screen_hash(s.hash));
        if already_open && self.active_kind == requested {
            self.close_screens(ctx.shell);
            return true;
        }
        self.active_kind = requested;
        self.open_panel(ctx);
        true
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let UiAction::RunScript(token) = action else {
            return false;
        };
        match token.as_str() {
            SCRIPT_ALERTS_CLOSE => {
                if self.active_kind == AlertKind::CountDown {
                    let _ = ctx.session.confirm_countdown_choice(0);
                }
                self.close_screens(ctx.shell);
                true
            }
            SCRIPT_ALERTS_CARRY_ACK => {
                self.carry_alert_active = false;
                self.message = "Đã xác nhận cảnh báo hành trang.".into();
                true
            }
            SCRIPT_ALERTS_REPAIR_ACK => {
                self.repair_alert_active = false;
                self.message = "Đã xác nhận cảnh báo độ bền trang bị.".into();
                true
            }
            SCRIPT_ALERTS_CANCEL_FOLLOW => {
                self.follow_target_id = None;
                self.follow_target_name.clear();
                self.message = "Đã dừng theo sau mục tiêu.".into();
                true
            }
            SCRIPT_ALERTS_COUNTDOWN_CHOICE_0 | SCRIPT_ALERTS_COUNTDOWN_CHOICE_1 => {
                let choice = if token == SCRIPT_ALERTS_COUNTDOWN_CHOICE_0 {
                    0
                } else {
                    1
                };
                if ctx.session.confirm_countdown_choice(choice) {
                    self.message = format!("Đã gửi lựa chọn đếm ngược #{choice}.");
                    self.close_screens(ctx.shell);
                } else {
                    self.message = "Không có hộp thoại đếm ngược đang hoạt động.".into();
                }
                true
            }
            SCRIPT_ALERTS_COUNTDOWN_START => {
                if ctx.session.confirm_countdown_choice(1) {
                    self.message = "Đã xác nhận lựa chọn đếm ngược.".into();
                    self.close_screens(ctx.shell);
                } else {
                    self.message = "Không có hộp thoại đếm ngược đang hoạt động.".into();
                }
                true
            }
            _ => false,
        }
    }

    fn on_parity_s2c(&mut self, event: &ParityS2cEvent, ctx: &mut ParityModuleCtx<'_>) -> bool {
        match event {
            // `z_unpacked.exe`: S2C 0x8d (`0x004ed6d0 -> 0x005a6d50`) only stores `(kind, lo, hi)` on the
            // local player; `KUiAntiEnthrallment::Breathe` (`0x00678b00`) never opens a modal dialog.
            ParityS2cEvent::AntiAddictionSync(p) => {
                self.anti_addiction_kind = p.kind;
                self.anti_addiction_value_lo = p.value_lo;
                self.anti_addiction_value_hi = p.value_hi;
                true
            }
            ParityS2cEvent::NotifyBig(p) => {
                let nul_pos = p
                    .data_16
                    .iter()
                    .position(|&b| b == 0)
                    .unwrap_or(p.data_16.len());
                let raw_text = tcvn3_to_utf8(&p.data_16[..nul_pos]);
                let trimmed = raw_text.trim();
                if ctx.session.countdown_dialog_view().is_none() {
                    self.active_kind = AlertKind::Notice;
                    self.message = if trimmed.is_empty() {
                        format!("Thông báo lớn (p1={}, p2={})", p.param1, p.param2)
                    } else {
                        format!("{trimmed} ({}/{})", p.param1, p.param2)
                    };
                }
                true
            }
            ParityS2cEvent::ServerGateMessageSync(p) => {
                if ctx.session.countdown_dialog_view().is_none() {
                    self.active_kind = AlertKind::Notice;
                    self.message = match p {
                        S2cServerGateMessageSync::Sub0 { b1, b2, w3, .. } => {
                            format!("Thông báo cổng máy chủ (sub=0, b1={b1}, b2={b2}, w3={w3})")
                        }
                        S2cServerGateMessageSync::Sub1 { value, .. } => {
                            format!("Thông báo cổng máy chủ (sub=1, value={value})")
                        }
                        S2cServerGateMessageSync::Sub2 { value, .. } => {
                            format!("Thông báo cổng máy chủ (sub=2, value={value})")
                        }
                        S2cServerGateMessageSync::Sub3 { value, .. } => {
                            format!("Thông báo cổng máy chủ (sub=3, value={value})")
                        }
                        S2cServerGateMessageSync::Unknown { sub_cmd, .. } => {
                            format!("Thông báo cổng máy chủ (sub={sub_cmd})")
                        }
                    };
                }
                true
            }
            ParityS2cEvent::UiNoticeSync(p) => {
                if ctx.session.countdown_dialog_view().is_none() {
                    let trimmed = p.text.trim();
                    self.active_kind = AlertKind::Notice;
                    self.message = if trimmed.is_empty() {
                        format!("Thông báo UI ({}/{})", p.param1, p.param2)
                    } else {
                        trimmed.to_owned()
                    };
                }
                true
            }
            _ => false,
        }
    }

    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        let is_open = ctx
            .shell
            .screens()
            .iter()
            .any(|s| Self::is_own_screen_hash(s.hash));
        if let Some(view) = ctx.session.countdown_dialog_view().cloned() {
            self.message = view.question;
            if self.active_kind != AlertKind::CountDown || !is_open {
                self.active_kind = AlertKind::CountDown;
                self.open_panel(ctx);
            }
        } else if self.active_kind == AlertKind::CountDown && is_open {
            // Silent local expiry (`0x006555c0(0)`): close panel with 0 C2S 0x53 packets.
            self.close_screens(ctx.shell);
            self.message = "Đếm ngược kết thúc.".into();
        }
    }

    fn draw_screen_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        viewport: (i32, i32),
        session: &GameSession,
        _last_cursor: PointI,
        _metrics: &dyn TextMetrics,
    ) {
        if !Self::is_own_screen_hash(screen.hash) {
            return;
        }
        let Some((root_rect, clip)) = prepend_panel_background(
            screen,
            part,
            viewport,
            [24, 20, 32, 232],
            [138, 120, 148, 255],
        ) else {
            return;
        };
        let live_countdown = session.countdown_dialog_view();
        let remaining_ms = session.countdown_dialog_remaining_ms().unwrap_or(0);
        let detail = match self.active_kind {
            AlertKind::CarryAlert => format!(
                "Cảnh báo mang vác: {}",
                if self.carry_alert_active {
                    "Quá tải"
                } else {
                    "Bình thường"
                }
            ),
            AlertKind::EquipmentRepairAlert => format!(
                "Cảnh báo sửa đồ: {}",
                if self.repair_alert_active {
                    "Cần sửa chữa"
                } else {
                    "Độ bền ổn định"
                }
            ),
            AlertKind::FollowInfo | AlertKind::FollowInfoDeath | AlertKind::FollowInfoRepair => {
                if let Some(id) = self.follow_target_id {
                    format!("Đang theo sau: {} (#{id})", self.follow_target_name)
                } else {
                    "Không theo sau ai.".into()
                }
            }
            AlertKind::CountDown => {
                if let Some(view) = live_countdown {
                    format!("Đếm ngược ({} ms): {}", remaining_ms, view.question)
                } else {
                    format!("Thời gian còn lại: {remaining_ms} ms")
                }
            }
            AlertKind::AntiAddiction => format!(
                "Sức khỏe trò chơi (kind={}, lo={}, hi={})",
                self.anti_addiction_kind,
                self.anti_addiction_value_lo,
                self.anti_addiction_value_hi
            ),
            AlertKind::Notice => "Thông báo hệ thống:".into(),
        };
        push_overlay_text(
            part,
            screen,
            clip,
            jx2_ui::RectI::new(root_rect.x + 18, root_rect.y + 72, 404, 28),
            &detail,
            [240, 232, 210],
        );
        if self.active_kind == AlertKind::CountDown {
            let options = live_countdown.map(|v| v.options.as_slice()).unwrap_or(&[]);
            for (idx, opt) in options.iter().take(3).enumerate() {
                push_overlay_text(
                    part,
                    screen,
                    clip,
                    jx2_ui::RectI::new(
                        root_rect.x + 18,
                        root_rect.y + 150 + (idx as i32) * 24,
                        404,
                        22,
                    ),
                    &format!("{}: {opt}", idx + 1),
                    [196, 224, 255],
                );
            }
        }
        if !self.message.is_empty() {
            push_overlay_text(
                part,
                screen,
                clip,
                jx2_ui::RectI::new(root_rect.x + 18, root_rect.y + 116, 404, 24),
                &self.message,
                [255, 204, 128],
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
    use jx2_protocol::C2sCountDownChoice;
    use jx2_protocol::{
        ClientPacket, ProtocolDispatcher, S2cAntiAddictionSync, S2cCountDownDialog, S2cNotifyBig,
        S2cPlayerNormalSync, S2cServerGateMessageSync, S2cSyncWorld, S2cUiNoticeSync, ServerPacket,
    };
    use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
    use jx2_ui::{DawnUiShell, LayoutLoader};
    use jx2_vfs::{FindFileMode, VirtualFileSystem};
    use jx2_world::{NpcKind, WorldSimulation};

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
        let mut session = GameSession::new(sim);
        let mut dispatcher = ProtocolDispatcher::new();
        let sync = dispatcher
            .encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
                subworld_id: 1,
                region_id: 0,
                weather: 0,
                reserved: [0; 4],
            }))
            .unwrap();
        let _ = session.feed_network_frame(&sync);
        let player = dispatcher
            .encode_s2c(&ServerPacket::PlayerNormalSync(Box::new(
                S2cPlayerNormalSync {
                    player_id: 10,
                    sex: 1,
                    figure: 0,
                    level: 1,
                    camp: 0,
                    raw_0b: 0,
                    aux_0c: 0,
                    exp_low: 0,
                    exp_high: 0,
                    stat_15: 0,
                    stat_17: 0,
                    stat_19: 0,
                    stat_1b: 0,
                    stat_1d: 0,
                    field_1f: 100,
                    life: 100,
                    field_27: 100,
                    mana: 100,
                    field_2f: 100,
                    attr_11_raw: 100,
                    field_33: 0,
                    map_x: 0,
                    map_y: 0,
                    state_flags: 0,
                    bag_silver: 0,
                    storage_silver: 0,
                    tong_name: String::new(),
                    tong_title: String::new(),
                    tong_field: 0,
                    tong_flag: 0,
                    stall_name: String::new(),
                    name: "LocalHero".into(),
                    secondary_name: String::new(),
                    feature_flags: 0,
                    anti_addiction: Default::default(),
                    stat_101: 0,
                    stat_105: 0,
                    stat_109: 0,
                    player_word_ee: 0,
                    stat_f9: 0,
                    stat_fd: 0,
                    tong_name_id: 0,
                },
            )))
            .unwrap();
        let _ = session.feed_network_frame(&player);
        let _ = session.drain_outbound_packets();
        Some(session)
    }

    #[test]
    fn alerts_handles_parity_s2c_countdown_and_selected_follow_target() {
        let Some(mut session) = test_session() else {
            return;
        };
        let local_key = session.sim.world.local_player.expect("local player");
        let mut target = session.sim.world.get(local_key).unwrap().clone();
        target.dw_id = 4242;
        target.kind = NpcKind::Player;
        target.name = "BachHiep".into();
        session.sim.world.spawn_entity(target).expect("spawn");
        assert!(session.sim.world.select_entity_by_dw_id(4242));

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

        let mut state = AlertsUiState::default();
        assert!(state.on_parity_s2c(
            &ParityS2cEvent::AntiAddictionSync(S2cAntiAddictionSync::new(0, 175, u32::MAX)),
            &mut ctx
        ));
        assert_eq!(state.anti_addiction_kind, 0);
        assert_eq!(state.anti_addiction_value_lo, 175);
        assert_eq!(state.anti_addiction_value_hi, u32::MAX);
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| AlertsUiState::is_own_screen_hash(s.hash)));

        assert!(state.on_parity_s2c(
            &ParityS2cEvent::AntiAddictionSync(S2cAntiAddictionSync::new(2, 180, 0)),
            &mut ctx
        ));
        assert_eq!(state.anti_addiction_kind, 2);
        assert_eq!(state.anti_addiction_value_lo, 180);
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| AlertsUiState::is_own_screen_hash(s.hash)));

        assert!(state.on_parity_s2c(
            &ParityS2cEvent::NotifyBig(S2cNotifyBig {
                data_16: *b"BigNotice\0\0\0\0\0\0\0",
                param1: 3,
                param2: 4,
                reserved_17: [0, 0],
            }),
            &mut ctx
        ));
        assert_eq!(state.active_kind, AlertKind::Notice);
        assert!(state.message.contains("BigNotice"));
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| AlertsUiState::is_own_screen_hash(s.hash)));

        assert!(state.on_parity_s2c(
            &ParityS2cEvent::ServerGateMessageSync(S2cServerGateMessageSync::Sub1 {
                value: 9,
                tail: Vec::new(),
            }),
            &mut ctx
        ));
        assert!(state.message.contains("value=9"));
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| AlertsUiState::is_own_screen_hash(s.hash)));

        assert!(state.on_parity_s2c(
            &ParityS2cEvent::UiNoticeSync(S2cUiNoticeSync {
                text: "Maintenance".into(),
                param1: 1,
                param2: 2,
            }),
            &mut ctx
        ));
        assert_eq!(state.message, "Maintenance");
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| AlertsUiState::is_own_screen_hash(s.hash)));

        let mut dispatcher = ProtocolDispatcher::new();
        let pkt = dispatcher
            .encode_s2c(&ServerPacket::CountDownDialog(S2cCountDownDialog::new(
                10,
                9001,
                "Confirm?",
                vec!["Yes".into(), "No".into()],
            )))
            .unwrap();
        assert!(ctx.session.feed_network_frame(&pkt));
        let metrics = FixedMetrics { per_char: 8 };
        state.tick(&mut ctx, &metrics);
        assert_eq!(state.active_kind, AlertKind::CountDown);
        assert_eq!(
            ctx.session.countdown_dialog_view().map(|v| v.callback_id),
            Some(9001)
        );

        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_ALERTS_COUNTDOWN_CHOICE_1.into()),
            &mut ctx
        ));
        assert_eq!(
            ctx.session.countdown_dialog_view().map(|v| v.callback_id),
            None
        );
        assert_eq!(
            ctx.session.drain_outbound_packets(),
            vec![ClientPacket::CountDownChoice(C2sCountDownChoice {
                choice: 1,
                param: 9001,
            })]
        );
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| AlertsUiState::is_own_screen_hash(s.hash)));

        ctx.now_ms += 200;
        state.tick(&mut ctx, &metrics);
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| AlertsUiState::is_own_screen_hash(s.hash)));
        assert!(ctx.session.drain_outbound_packets().is_empty());

        // Duplicate clicks after countdown is consumed must emit nothing.
        assert!(state.handle_ui_action(
            &UiAction::RunScript(SCRIPT_ALERTS_COUNTDOWN_CHOICE_0.into()),
            &mut ctx
        ));
        assert!(ctx.session.drain_outbound_packets().is_empty());

        // Closing a non-countdown notice emits 0 countdown packets.
        assert!(state.on_parity_s2c(
            &ParityS2cEvent::UiNoticeSync(S2cUiNoticeSync {
                text: "After countdown".into(),
                param1: 0,
                param2: 0,
            }),
            &mut ctx
        ));
        assert_eq!(state.active_kind, AlertKind::Notice);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_ALERTS_CLOSE.into()), &mut ctx));
        assert!(ctx.session.drain_outbound_packets().is_empty());

        // Routine S2C 0x8d after closing must NOT reopen the panel.
        assert!(state.on_parity_s2c(
            &ParityS2cEvent::AntiAddictionSync(S2cAntiAddictionSync::new(0, 175, u32::MAX)),
            &mut ctx
        ));
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| AlertsUiState::is_own_screen_hash(s.hash)));

        // A new callback_id opens normally and SCRIPT_ALERTS_CLOSE confirms BtnClose (0) once.
        let pkt2 = dispatcher
            .encode_s2c(&ServerPacket::CountDownDialog(S2cCountDownDialog::new(
                5,
                9002,
                "Next?",
                vec!["OK".into()],
            )))
            .unwrap();
        assert!(ctx.session.feed_network_frame(&pkt2));
        state.tick(&mut ctx, &metrics);
        assert_eq!(state.active_kind, AlertKind::CountDown);
        assert_eq!(
            ctx.session.countdown_dialog_view().map(|v| v.callback_id),
            Some(9002)
        );
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == ALERTS_PANEL_HASH));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_ALERTS_CLOSE.into()), &mut ctx));
        assert_eq!(
            ctx.session.countdown_dialog_view().map(|v| v.callback_id),
            None
        );
        assert_eq!(
            ctx.session.drain_outbound_packets(),
            vec![ClientPacket::CountDownChoice(C2sCountDownChoice {
                choice: 0,
                param: 9002,
            })]
        );
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| AlertsUiState::is_own_screen_hash(s.hash)));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_ALERTS_CLOSE.into()), &mut ctx));
        assert!(ctx.session.drain_outbound_packets().is_empty());

        // Silent expiry after 36 session ticks (2s at 18 TPS) closes the panel with 0 C2S 0x53.
        let pkt3 = dispatcher
            .encode_s2c(&ServerPacket::CountDownDialog(S2cCountDownDialog::new(
                2,
                9003,
                "Expiring?",
                vec!["OK".into()],
            )))
            .unwrap();
        assert!(ctx.session.feed_network_frame(&pkt3));
        state.tick(&mut ctx, &metrics);
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == ALERTS_PANEL_HASH));
        ctx.session.step_ticks(36);
        state.tick(&mut ctx, &metrics);
        assert_eq!(
            ctx.session.countdown_dialog_view().map(|v| v.callback_id),
            None
        );
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| AlertsUiState::is_own_screen_hash(s.hash)));
        assert_eq!(state.message, "Đếm ngược kết thúc.");
        assert!(ctx.session.drain_outbound_packets().is_empty());
    }
}
