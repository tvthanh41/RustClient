//! Countdown dialog, anti-addiction, carry/repair alerts, and follow-info HUD state (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;

use jx2_app::ParityS2cEvent;
use jx2_protocol::S2cServerGateMessageSync;
use jx2_text::tcvn3_to_utf8;
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    load_layout_from_pak, parse_layout, LayoutDoc, OpenScreen, RawValue, UiAction, WndClass,
};
use jx2_vfs::PakArchive;

use super::ui_helpers::set_text_prop;
use crate::host::ui_helpers::prepare_legacy_parity_doc;
use crate::host::{open_preferred_world_screen, ParityModuleCtx, ParityScreenModule};
use crate::minimap::set_widget_button;
use crate::npc_dialog_panel;
use crate::script_bridge::OpenTarget;

/// Legacy `KUiFollowInfo` (`\ui\第三版\提示3.ini`, `update_c.pak` shadowing `ui.pak`, `vt=0x0088c434`).
pub const LEGACY_FOLLOW_INFO_HASH: u32 = 0x9910_4a54;
/// Legacy `KUiFollowInfo2` (`\ui\第三版\提示2小.ini`, `update_c.pak` / `ui.pak`).
pub const LEGACY_FOLLOW_INFO2_HASH: u32 = 0xd89b_d846;
/// Legacy `KUiFollowInfoRepair` (`\ui\第三版\修理提示.ini`, `ui.pak`; `[common]` string table, not a UI screen).
pub const LEGACY_FOLLOW_INFO_REPAIR_HASH: u32 = 0xc772_07d1;

const SCRIPT_ALERTS_CLOSE: &str = "__jx2_alerts_close()";
const SCRIPT_ALERTS_CARRY_ACK: &str = "__jx2_alerts_carry_ack()";
const SCRIPT_ALERTS_REPAIR_ACK: &str = "__jx2_alerts_repair_ack()";
const SCRIPT_ALERTS_CANCEL_FOLLOW: &str = "__jx2_alerts_cancel_follow()";
const SCRIPT_ALERTS_COUNTDOWN_START: &str = "__jx2_alerts_countdown_start()";
const SCRIPT_ALERTS_COUNTDOWN_CHOICE_0: &str = "__jx2_alerts_countdown_choice_0()";
const SCRIPT_ALERTS_COUNTDOWN_CHOICE_1: &str = "__jx2_alerts_countdown_choice_1()";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RepairPromptStrings {
    pub(crate) notify_1: String,
    pub(crate) confirm: String,
    pub(crate) cancel: String,
}

fn parse_repair_prompt_strings(raw: &[u8]) -> Option<RepairPromptStrings> {
    let doc = parse_layout(raw, LEGACY_FOLLOW_INFO_REPAIR_HASH);
    let sec = &doc.sections[doc.index_of("common")?];
    // Shipped `\ui\第三版\修理提示.ini` spells the confirm key `Comfirm` (sic).
    let notify_1 = sec
        .get_text("Notify_1")
        .map(|s| s.trim().to_owned())
        .unwrap_or_default();
    let confirm = sec
        .get_text("Comfirm")
        .map(|s| s.trim().to_owned())
        .unwrap_or_default();
    let cancel = sec
        .get_text("Cancel")
        .map(|s| s.trim().to_owned())
        .unwrap_or_default();
    if notify_1.is_empty() && confirm.is_empty() && cancel.is_empty() {
        return None;
    }
    Some(RepairPromptStrings {
        notify_1,
        confirm,
        cancel,
    })
}

fn prepare_follow_info_layout(doc: &LayoutDoc) -> LayoutDoc {
    let mut out = prepare_legacy_parity_doc(doc, LEGACY_FOLLOW_INFO_HASH);
    for sec in &mut out.sections {
        if sec.name.eq_ignore_ascii_case("Info") {
            sec.explicit.insert("Height", RawValue::text("120"));
        } else if let Some((left, label, script)) = if sec.name.eq_ignore_ascii_case("FirstBtn") {
            Some(("156", "OK", SCRIPT_ALERTS_CANCEL_FOLLOW))
        } else if sec.name.eq_ignore_ascii_case("SecondBtn") {
            Some(("252", "Cancel", SCRIPT_ALERTS_CLOSE))
        } else if sec.name.eq_ignore_ascii_case("BtnClose") {
            Some(("420", "Close", SCRIPT_ALERTS_CLOSE))
        } else {
            None
        } {
            // Shipped `提示3.ini` leaves buttons untyped at `(0,0,56,13)` under `ImgHead`; separate into a bottom row.
            sec.class = WndClass::WndLabeledBtn;
            sec.explicit
                .insert("._WndType", RawValue::text("WndLabeledBtn"));
            sec.explicit.insert("Left", RawValue::text(left));
            sec.explicit.insert("Top", RawValue::text("140"));
            sec.explicit.insert(
                "Width",
                RawValue::text(if left == "420" { "76" } else { "84" }),
            );
            sec.explicit.insert("Height", RawValue::text("20"));
            sec.explicit.insert("Font", RawValue::text("12"));
            sec.explicit.insert("Color", RawValue::text("255,255,255"));
            sec.explicit
                .insert("OverColor", RawValue::text("255,216,128"));
            sec.explicit.insert("$Label", RawValue::text(label));
            sec.explicit.insert("Script", RawValue::text(script));
        }
    }
    out
}

fn prepare_follow_info2_layout(doc: &LayoutDoc) -> LayoutDoc {
    let mut out = prepare_legacy_parity_doc(doc, LEGACY_FOLLOW_INFO2_HASH);
    for sec in &mut out.sections {
        if sec.name.eq_ignore_ascii_case("Info") {
            sec.explicit.insert("Width", RawValue::text("142"));
        } else if sec.name.eq_ignore_ascii_case("OK") {
            // Shipped `提示2小.ini` places `OK` as `WndImage` at `(539,89)` outside `Main` (`167x27`).
            sec.class = WndClass::WndButton;
            sec.explicit
                .insert("._WndType", RawValue::text("WndButton"));
            sec.explicit.insert("Left", RawValue::text("147"));
            sec.explicit.insert("Top", RawValue::text("4"));
            sec.explicit.insert("Width", RawValue::text("16"));
            sec.explicit.insert("Height", RawValue::text("19"));
            sec.explicit
                .insert("Script", RawValue::text(SCRIPT_ALERTS_CLOSE));
        }
    }
    out
}

fn set_label_prop(screen: &mut OpenScreen, name: &str, value: &str) {
    if let Some(id) = screen.tree.find(name) {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.props.insert("$Label", RawValue::text(value));
        }
    }
}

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
        matches!(hash, LEGACY_FOLLOW_INFO_HASH | LEGACY_FOLLOW_INFO2_HASH)
    }

    fn close_countdown_screens(shell: &mut jx2_ui::DawnUiShell) {
        crate::host::close_screen_by_hash(shell, npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH);
        crate::host::close_screen_by_hash(shell, npc_dialog_panel::COUNTDOWN_DIALOG_HASH);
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

    fn info_text(&self) -> String {
        let mut detail = match self.active_kind {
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
            AlertKind::AntiAddiction => format!(
                "Sức khỏe trò chơi (kind={}, lo={}, hi={})",
                self.anti_addiction_kind,
                self.anti_addiction_value_lo,
                self.anti_addiction_value_hi
            ),
            AlertKind::CountDown | AlertKind::Notice => self.active_kind.label().to_owned(),
        };
        if !self.message.is_empty() {
            if !detail.is_empty() {
                detail.push('\n');
            }
            detail.push_str(&self.message);
        }
        detail
    }

    fn open_panel(&self, ctx: &mut ParityModuleCtx<'_>) {
        self.close_screens(ctx.shell);
        if self.active_kind == AlertKind::CountDown {
            open_preferred_world_screen(
                ctx.shell,
                ctx.pak_source,
                ctx.audio,
                npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH,
                npc_dialog_panel::COUNTDOWN_DIALOG_HASH,
                false,
            );
            return;
        }
        let (primary, fallback) = match self.active_kind {
            AlertKind::Notice | AlertKind::AntiAddiction => {
                (LEGACY_FOLLOW_INFO2_HASH, LEGACY_FOLLOW_INFO_HASH)
            }
            _ => (LEGACY_FOLLOW_INFO_HASH, LEGACY_FOLLOW_INFO2_HASH),
        };
        if let Some(open_hash) = open_preferred_world_screen(
            ctx.shell,
            ctx.pak_source,
            ctx.audio,
            primary,
            fallback,
            false,
        ) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == open_hash)
            {
                set_text_prop(screen, "Info", &self.info_text());
                if matches!(
                    self.active_kind,
                    AlertKind::FollowInfoRepair | AlertKind::EquipmentRepairAlert
                ) {
                    if let Some(strings) = ctx
                        .vfs
                        .and_then(|v| v.read_file_by_hash(LEGACY_FOLLOW_INFO_REPAIR_HASH).ok())
                        .and_then(|b| parse_repair_prompt_strings(&b))
                    {
                        if !strings.notify_1.is_empty() {
                            set_text_prop(screen, "Info", &strings.notify_1);
                        }
                        if !strings.confirm.is_empty() {
                            set_label_prop(screen, "FirstBtn", &strings.confirm);
                        }
                        if !strings.cancel.is_empty() {
                            set_label_prop(screen, "SecondBtn", &strings.cancel);
                        }
                    }
                }
                let first_script = match self.active_kind {
                    AlertKind::CarryAlert => SCRIPT_ALERTS_CARRY_ACK,
                    AlertKind::EquipmentRepairAlert | AlertKind::FollowInfoRepair => {
                        SCRIPT_ALERTS_REPAIR_ACK
                    }
                    AlertKind::FollowInfo | AlertKind::FollowInfoDeath => {
                        SCRIPT_ALERTS_CANCEL_FOLLOW
                    }
                    _ => SCRIPT_ALERTS_CLOSE,
                };
                set_widget_button(screen, "FirstBtn", Some(first_script));
                set_widget_button(screen, "SecondBtn", Some(SCRIPT_ALERTS_CLOSE));
                set_widget_button(screen, "BtnClose", Some(SCRIPT_ALERTS_CLOSE));
                set_widget_button(screen, "OK", Some(SCRIPT_ALERTS_CLOSE));
            }
        }
    }
}

impl ParityScreenModule for AlertsUiState {
    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        if let Some(pak) = archives
            .iter()
            .find(|pak| pak.contains_hash(LEGACY_FOLLOW_INFO_HASH))
        {
            if let Ok(doc) = load_layout_from_pak(pak, LEGACY_FOLLOW_INFO_HASH) {
                docs.push(prepare_follow_info_layout(&doc));
            }
        }
        if let Some(pak) = archives
            .iter()
            .find(|pak| pak.contains_hash(LEGACY_FOLLOW_INFO2_HASH))
        {
            if let Ok(doc) = load_layout_from_pak(pak, LEGACY_FOLLOW_INFO2_HASH) {
                docs.push(prepare_follow_info2_layout(&doc));
            }
        }
    }

    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        _pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        match screen.hash {
            LEGACY_FOLLOW_INFO_HASH => {
                set_widget_button(screen, "FirstBtn", Some(SCRIPT_ALERTS_CLOSE));
                set_widget_button(screen, "SecondBtn", Some(SCRIPT_ALERTS_CLOSE));
                set_widget_button(screen, "BtnClose", Some(SCRIPT_ALERTS_CLOSE));
            }
            LEGACY_FOLLOW_INFO2_HASH => {
                set_widget_button(screen, "OK", Some(SCRIPT_ALERTS_CLOSE));
            }
            _ => {}
        }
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
                    Self::close_countdown_screens(ctx.shell);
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
                    Self::close_countdown_screens(ctx.shell);
                    self.close_screens(ctx.shell);
                } else {
                    self.message = "Không có hộp thoại đếm ngược đang hoạt động.".into();
                }
                true
            }
            SCRIPT_ALERTS_COUNTDOWN_START => {
                if ctx.session.confirm_countdown_choice(1) {
                    self.message = "Đã xác nhận lựa chọn đếm ngược.".into();
                    Self::close_countdown_screens(ctx.shell);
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
            .any(|s| crate::npc_dialog_panel::is_countdown_dialog_hash(s.hash));
        if let Some(view) = ctx.session.countdown_dialog_view().cloned() {
            self.message = view.question;
            if self.active_kind != AlertKind::CountDown || !is_open {
                self.active_kind = AlertKind::CountDown;
                self.open_panel(ctx);
            }
        } else if self.active_kind == AlertKind::CountDown && is_open {
            // Silent local expiry (`0x006555c0(0)`): close panel with 0 C2S 0x53 packets.
            Self::close_countdown_screens(ctx.shell);
            self.close_screens(ctx.shell);
            self.message = "Đếm ngược kết thúc.".into();
        }
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_app::GameSession;
    use jx2_protocol::C2sCountDownChoice;
    use jx2_protocol::{
        ClientPacket, ProtocolDispatcher, S2cAntiAddictionSync, S2cCountDownDialog, S2cNotifyBig,
        S2cPlayerNormalSync, S2cServerGateMessageSync, S2cSyncWorld, S2cUiNoticeSync, ServerPacket,
    };
    use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
    use jx2_ui::{DawnUiShell, DrawList, LayoutLoader, PointI};
    use jx2_vfs::{FindFileMode, VirtualFileSystem};
    use jx2_world::{NpcKind, WorldSimulation};

    fn test_session() -> Option<GameSession> {
        let client_path = std::path::Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
        let mut vfs = VirtualFileSystem::new(
            if client_path.exists() {
                client_path
            } else {
                std::path::Path::new(".")
            },
            FindFileMode::PakFirst,
        );
        let data_dir = client_path.join("data");
        for pak_name in [
            "update_c.pak",
            "ui.pak",
            "settings_c.pak",
            "settings.pak",
            "image.pak",
        ] {
            if let Ok(archive) = PakArchive::open(data_dir.join(pak_name)) {
                vfs.add_package(archive);
            }
        }
        let vfs = std::sync::Arc::new(vfs);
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

    fn open_alert_archives(data_dir: &std::path::Path) -> Vec<PakArchive> {
        ["update_c.pak", "ui.pak"]
            .iter()
            .filter_map(|name| PakArchive::open(data_dir.join(name)).ok())
            .collect()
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

        let mut docs = vec![crate::npc_dialog_panel::countdown_dialog_layout()];
        let data_dir = std::path::Path::new(r"D:\Games\Volam\Client-2021-Offline-Original\data");
        if data_dir.exists() {
            let archives = open_alert_archives(data_dir);
            AlertsUiState::default().load_layouts(&archives, &mut docs);
        }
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

        let mut state = AlertsUiState::default();
        assert!(state.on_parity_s2c(
            &ParityS2cEvent::AntiAddictionSync(S2cAntiAddictionSync::new(0, 175, u32::MAX)),
            &mut ctx
        ));
        assert_eq!(state.anti_addiction_kind, 0);
        assert_eq!(state.anti_addiction_value_lo, 175);
        assert_eq!(state.anti_addiction_value_hi, u32::MAX);
        assert!(!ctx.shell.screens().iter().any(|s| {
            AlertsUiState::is_own_screen_hash(s.hash)
                || crate::npc_dialog_panel::is_countdown_dialog_hash(s.hash)
        }));

        assert!(state.on_parity_s2c(
            &ParityS2cEvent::AntiAddictionSync(S2cAntiAddictionSync::new(2, 180, 0)),
            &mut ctx
        ));
        assert_eq!(state.anti_addiction_kind, 2);
        assert_eq!(state.anti_addiction_value_lo, 180);
        assert!(!ctx.shell.screens().iter().any(|s| {
            AlertsUiState::is_own_screen_hash(s.hash)
                || crate::npc_dialog_panel::is_countdown_dialog_hash(s.hash)
        }));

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
        assert!(!ctx.shell.screens().iter().any(|s| {
            AlertsUiState::is_own_screen_hash(s.hash)
                || crate::npc_dialog_panel::is_countdown_dialog_hash(s.hash)
        }));

        assert!(state.on_parity_s2c(
            &ParityS2cEvent::ServerGateMessageSync(S2cServerGateMessageSync::Sub1 {
                value: 9,
                tail: Vec::new(),
            }),
            &mut ctx
        ));
        assert!(state.message.contains("value=9"));
        assert!(!ctx.shell.screens().iter().any(|s| {
            AlertsUiState::is_own_screen_hash(s.hash)
                || crate::npc_dialog_panel::is_countdown_dialog_hash(s.hash)
        }));

        assert!(state.on_parity_s2c(
            &ParityS2cEvent::UiNoticeSync(S2cUiNoticeSync {
                text: "Maintenance".into(),
                param1: 1,
                param2: 2,
            }),
            &mut ctx
        ));
        assert_eq!(state.message, "Maintenance");
        assert!(!ctx.shell.screens().iter().any(|s| {
            AlertsUiState::is_own_screen_hash(s.hash)
                || crate::npc_dialog_panel::is_countdown_dialog_hash(s.hash)
        }));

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
            .any(|s| crate::npc_dialog_panel::is_countdown_dialog_hash(s.hash)));

        ctx.now_ms += 200;
        state.tick(&mut ctx, &metrics);
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| crate::npc_dialog_panel::is_countdown_dialog_hash(s.hash)));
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
        assert!(!ctx.shell.screens().iter().any(|s| {
            AlertsUiState::is_own_screen_hash(s.hash)
                || crate::npc_dialog_panel::is_countdown_dialog_hash(s.hash)
        }));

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
            .any(|s| crate::npc_dialog_panel::is_countdown_dialog_hash(s.hash)));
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
            .any(|s| crate::npc_dialog_panel::is_countdown_dialog_hash(s.hash)));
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
            .any(|s| crate::npc_dialog_panel::is_countdown_dialog_hash(s.hash)));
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
            .any(|s| crate::npc_dialog_panel::is_countdown_dialog_hash(s.hash)));
        assert_eq!(state.message, "Đếm ngược kết thúc.");
        assert!(ctx.session.drain_outbound_packets().is_empty());
    }

    #[test]
    fn alerts_load_layouts_registers_follow_info_pak_hashes_and_omits_synthetic_overlay() {
        let data_dir = std::path::Path::new(r"D:\Games\Volam\Client-2021-Offline-Original\data");
        if !data_dir.exists() {
            return;
        }
        let archives = open_alert_archives(data_dir);
        let ui_pak = PakArchive::open(data_dir.join("ui.pak")).expect("open ui.pak");
        let state = AlertsUiState::default();
        let mut docs = Vec::new();
        state.load_layouts(&archives, &mut docs);

        assert!(docs.iter().any(|d| d.hash == LEGACY_FOLLOW_INFO_HASH));
        assert!(docs.iter().any(|d| d.hash == LEGACY_FOLLOW_INFO2_HASH));
        assert!(!docs
            .iter()
            .any(|d| d.hash == LEGACY_FOLLOW_INFO_REPAIR_HASH));

        let repair_raw = ui_pak
            .read_file_by_hash(LEGACY_FOLLOW_INFO_REPAIR_HASH)
            .expect("read 修理提示.ini from ui.pak");
        let strings = parse_repair_prompt_strings(&repair_raw).expect("parse repair strings");
        assert!(!strings.notify_1.is_empty());
        assert!(!strings.confirm.is_empty());
        assert!(!strings.cancel.is_empty());

        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_FOLLOW_INFO_HASH));
        {
            let screen = shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == LEGACY_FOLLOW_INFO_HASH)
                .expect("follow info screen");
            state.bind_widgets(screen, None);
            let main_rect = screen
                .tree
                .widget(screen.root)
                .expect("Main widget")
                .absolute;
            let rects: Vec<_> = ["FirstBtn", "SecondBtn", "BtnClose"]
                .iter()
                .map(|name| {
                    let id = screen.tree.find(name).expect(name);
                    let w = screen.tree.widget(id).expect("button widget");
                    assert!(w.props.get_text("Script").is_some(), "{name} Script prop");
                    assert!(
                        main_rect.contains_rect(&w.absolute),
                        "{name} {:?} inside Main {:?}",
                        w.absolute,
                        main_rect
                    );
                    w.absolute
                })
                .collect();
            for i in 0..rects.len() {
                for j in (i + 1)..rects.len() {
                    assert!(
                        rects[i].intersect(&rects[j]).is_empty(),
                        "button rects must not overlap: {:?} vs {:?}",
                        rects[i],
                        rects[j]
                    );
                }
            }

            let session = test_session().expect("test session");
            let metrics = FixedMetrics { per_char: 8 };
            let mut part = DrawList::default();
            state.draw_screen_overlay(
                screen,
                &mut part,
                (800, 600),
                &session,
                PointI::new(0, 0),
                &metrics,
            );
            assert!(part.is_empty(), "synthetic overlay must stay empty");
        }

        assert!(shell.open(LEGACY_FOLLOW_INFO2_HASH));
        let screen2 = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_FOLLOW_INFO2_HASH)
            .expect("follow info2 screen");
        state.bind_widgets(screen2, None);
        let main2_rect = screen2
            .tree
            .widget(screen2.root)
            .expect("Main widget")
            .absolute;
        let ok_id = screen2.tree.find("OK").expect("OK widget");
        let ok_w = screen2.tree.widget(ok_id).expect("OK widget ref");
        assert_eq!(
            ok_w.props.get_text("Script").as_deref(),
            Some(SCRIPT_ALERTS_CLOSE)
        );
        assert!(
            main2_rect.contains_rect(&ok_w.absolute),
            "OK {:?} inside Main {:?}",
            ok_w.absolute,
            main2_rect
        );
    }
}
