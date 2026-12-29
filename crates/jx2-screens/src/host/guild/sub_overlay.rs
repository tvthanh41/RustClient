use std::sync::Arc;

use jx2_social::GuildActionRequest;
use jx2_ui::render::append_solid_box;
use jx2_ui::{DrawList, OpenScreen, PointI, RectI};

use super::super::ui_helpers::{clipped_rect, push_text};
use super::{
    display_or_empty, draw_button_box, guild_kick_input_name, guild_notice_input_name,
    guild_rule_input_name, push_button, read_trimmed_edit, GuildButton, GuildButtonTarget,
    GuildClickOutcome, GuildSubOverlay, GuildUiState,
};
pub(super) fn guild_sub_overlay_box(root: RectI, panel_clip: RectI) -> Option<(RectI, RectI)> {
    let w = (root.width - 64).clamp(240, 380);
    let h = (root.height - 96).clamp(150, 200);
    let x = (root.width - w) / 2;
    let y = (root.height - h) / 2;
    let (rect, scissor) = clipped_rect(root, panel_clip, x, y, w, h);
    (!scissor.is_empty()).then_some((rect, scissor))
}

fn guild_sub_overlay_buttons(
    overlay_rect: RectI,
    overlay_clip: RectI,
    ui: &GuildUiState,
) -> Vec<GuildButton> {
    let mut buttons = Vec::new();
    match ui.active_overlay {
        GuildSubOverlay::None => {}
        GuildSubOverlay::Create => {
            create_overlay_buttons(overlay_rect, overlay_clip, &mut buttons);
        }
        GuildSubOverlay::Appoint | GuildSubOverlay::Permissions => {
            duty_overlay_buttons(overlay_rect, overlay_clip, &mut buttons);
        }
        GuildSubOverlay::Demise | GuildSubOverlay::Title => {
            confirm_close_overlay_buttons(overlay_rect, overlay_clip, &mut buttons);
        }
        GuildSubOverlay::Operation => {
            operation_overlay_buttons(overlay_rect, overlay_clip, &mut buttons);
        }
        GuildSubOverlay::Salary => {
            salary_overlay_buttons(overlay_rect, overlay_clip, ui, &mut buttons);
        }
        GuildSubOverlay::Totem => {
            totem_overlay_buttons(overlay_rect, overlay_clip, ui, &mut buttons);
        }
    }
    buttons
}

fn create_overlay_buttons(
    overlay_rect: RectI,
    overlay_clip: RectI,
    buttons: &mut Vec<GuildButton>,
) {
    let y_bot = overlay_rect.height - 32;
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (14, y_bot, 112, 22),
        "Create Tong",
        GuildButtonTarget::SubmitOverlayAction,
        true,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (overlay_rect.width - 98, y_bot, 84, 22),
        "Close",
        GuildButtonTarget::CloseOverlay,
        false,
    );
}

fn duty_overlay_buttons(overlay_rect: RectI, overlay_clip: RectI, buttons: &mut Vec<GuildButton>) {
    let y_mid = overlay_rect.height - 62;
    let y_bot = overlay_rect.height - 32;
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (14, y_mid, 72, 22),
        "Duty -",
        GuildButtonTarget::OverlayStepDuty(-1),
        false,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (92, y_mid, 72, 22),
        "Duty +",
        GuildButtonTarget::OverlayStepDuty(1),
        false,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (172, y_mid, 112, 22),
        "Remove Agent",
        GuildButtonTarget::OverlaySecondaryAction,
        false,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (14, y_bot, 112, 22),
        "Confirm",
        GuildButtonTarget::SubmitOverlayAction,
        true,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (134, y_bot, 112, 22),
        "Set Agent",
        GuildButtonTarget::OverlaySetDutyAgent,
        false,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (overlay_rect.width - 98, y_bot, 84, 22),
        "Close",
        GuildButtonTarget::CloseOverlay,
        false,
    );
}

fn confirm_close_overlay_buttons(
    overlay_rect: RectI,
    overlay_clip: RectI,
    buttons: &mut Vec<GuildButton>,
) {
    let y_bot = overlay_rect.height - 32;
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (14, y_bot, 112, 22),
        "Confirm",
        GuildButtonTarget::SubmitOverlayAction,
        true,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (overlay_rect.width - 98, y_bot, 84, 22),
        "Close",
        GuildButtonTarget::CloseOverlay,
        false,
    );
}

fn operation_overlay_buttons(
    overlay_rect: RectI,
    overlay_clip: RectI,
    buttons: &mut Vec<GuildButton>,
) {
    let y_mid = overlay_rect.height - 62;
    let y_bot = overlay_rect.height - 32;
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (14, y_mid, 108, 22),
        "Tong List",
        GuildButtonTarget::SubmitOverlayAction,
        true,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (128, y_mid, 108, 22),
        "City List",
        GuildButtonTarget::OverlaySecondaryAction,
        false,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (overlay_rect.width - 98, y_bot, 84, 22),
        "Close",
        GuildButtonTarget::CloseOverlay,
        false,
    );
}

fn salary_overlay_buttons(
    overlay_rect: RectI,
    overlay_clip: RectI,
    ui: &GuildUiState,
    buttons: &mut Vec<GuildButton>,
) {
    let y_mid = overlay_rect.height - 62;
    let y_bot = overlay_rect.height - 32;
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (14, y_mid, 96, 22),
        if ui.draft_treasury_withdraw {
            "Mode: Get"
        } else {
            "Mode: Put"
        },
        GuildButtonTarget::OverlayToggleTreasuryMode,
        true,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (116, y_mid, 72, 22),
        "-1000",
        GuildButtonTarget::OverlayStepAmount(-1000),
        false,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (194, y_mid, 72, 22),
        "+1000",
        GuildButtonTarget::OverlayStepAmount(1000),
        false,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (14, y_bot, 112, 22),
        "Transfer",
        GuildButtonTarget::SubmitOverlayAction,
        true,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (overlay_rect.width - 98, y_bot, 84, 22),
        "Close",
        GuildButtonTarget::CloseOverlay,
        false,
    );
}

fn totem_overlay_buttons(
    overlay_rect: RectI,
    overlay_clip: RectI,
    ui: &GuildUiState,
    buttons: &mut Vec<GuildButton>,
) {
    let y_mid = overlay_rect.height - 62;
    let y_bot = overlay_rect.height - 32;
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (14, y_mid, 78, 22),
        "Change",
        GuildButtonTarget::OverlaySelectTotemBtn(0),
        ui.draft_totem_btn_id == 0,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (98, y_mid, 78, 22),
        "Shop",
        GuildButtonTarget::OverlaySelectTotemBtn(1),
        ui.draft_totem_btn_id == 1,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (182, y_mid, 92, 22),
        "Hand-in 1",
        GuildButtonTarget::OverlaySelectTotemBtn(3),
        ui.draft_totem_btn_id == 3,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (14, y_bot, 108, 22),
        "Trigger Totem",
        GuildButtonTarget::SubmitOverlayAction,
        true,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (128, y_bot, 96, 22),
        "Materials",
        GuildButtonTarget::OverlaySecondaryAction,
        false,
    );
    push_button(
        buttons,
        overlay_rect,
        overlay_clip,
        (overlay_rect.width - 88, y_bot, 74, 22),
        "Close",
        GuildButtonTarget::CloseOverlay,
        false,
    );
}
fn resolve_overlay_target(screen: &OpenScreen, ui: &GuildUiState) -> String {
    let draft = ui.draft_target_name.trim();
    if !draft.is_empty() {
        draft.to_owned()
    } else {
        read_trimmed_edit(screen, guild_kick_input_name(screen.hash))
    }
}

fn resolve_overlay_tong_name(screen: &OpenScreen, ui: &GuildUiState) -> String {
    let draft = ui.draft_tong_name.trim();
    if !draft.is_empty() {
        draft.to_owned()
    } else {
        read_trimmed_edit(screen, guild_notice_input_name(screen.hash))
    }
}

fn resolve_overlay_title(screen: &OpenScreen, ui: &GuildUiState) -> String {
    let draft = ui.draft_title.trim();
    if !draft.is_empty() {
        draft.to_owned()
    } else {
        read_trimmed_edit(screen, guild_rule_input_name(screen.hash))
    }
}

pub(super) fn draw_guild_sub_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    root_rect: RectI,
    panel_clip: RectI,
    ui: &GuildUiState,
) {
    if ui.active_overlay == GuildSubOverlay::None {
        return;
    }
    let Some((overlay_rect, overlay_clip)) = guild_sub_overlay_box(root_rect, panel_clip) else {
        return;
    };
    append_solid_box(
        part,
        screen.root,
        overlay_rect,
        [24, 30, 44, 245],
        [188, 170, 96, 255],
        overlay_clip,
    );
    let (title, body) = match ui.active_overlay {
        GuildSubOverlay::None => return,
        GuildSubOverlay::Create => {
            let tong_name = resolve_overlay_tong_name(screen, ui);
            (
                "KUiTongCreateSheet — Create Guild",
                format!(
                    "Name: {} | Faction: {}",
                    display_or_empty(&tong_name),
                    display_or_empty(&ui.draft_faction_or_title),
                ),
            )
        }
        GuildSubOverlay::Appoint => {
            let target = resolve_overlay_target(screen, ui);
            (
                "KUiTongAssignBox — Appoint Duty",
                format!(
                    "Target: {} | Duty: {}",
                    display_or_empty(&target),
                    ui.draft_duty.clamp(1, 6),
                ),
            )
        }
        GuildSubOverlay::Demise => {
            let target = resolve_overlay_target(screen, ui);
            (
                "KUiTongAssignBox — Master Demise",
                format!("Target: {}", display_or_empty(&target)),
            )
        }
        GuildSubOverlay::Title => {
            let target = resolve_overlay_target(screen, ui);
            let member_title = resolve_overlay_title(screen, ui);
            (
                "KUiTongAssignTitle — Member Title",
                format!(
                    "Member: {} | Title: {}",
                    display_or_empty(&target),
                    display_or_empty(&member_title),
                ),
            )
        }
        GuildSubOverlay::Operation => (
            "KUiTongManage — Directory & City",
            "Query guild list (0x02) or city ownership list (0x19)".to_owned(),
        ),
        GuildSubOverlay::Permissions => (
            "KUiTongManagePad — Permissions",
            format!(
                "Duty: {} | RightMask: 0x{:08x}",
                ui.draft_duty.clamp(1, 6),
                ui.draft_right_mask,
            ),
        ),
        GuildSubOverlay::Salary => (
            "KUiTongSalary — Treasury Transfer",
            format!(
                "{} {} copper (cap 5,000,000)",
                if ui.draft_treasury_withdraw {
                    "Withdraw"
                } else {
                    "Deposit"
                },
                ui.draft_amount.clamp(1, 5_000_000),
            ),
        ),
        GuildSubOverlay::Totem => (
            "UiTongTotem — Totem Controls",
            format!(
                "Selected Totem BtnID: {} (0=Change, 1=Shop, 3..=7=Mat)",
                ui.draft_totem_btn_id,
            ),
        ),
    };
    let (title_rect, title_clip) = clipped_rect(
        overlay_rect,
        overlay_clip,
        12,
        10,
        overlay_rect.width - 24,
        18,
    );
    if !title_clip.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from(title),
            [255, 224, 128],
            title_rect,
            title_clip,
        );
    }
    let (body_rect, body_clip) = clipped_rect(
        overlay_rect,
        overlay_clip,
        12,
        38,
        overlay_rect.width - 24,
        36,
    );
    if !body_clip.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from(body.as_str()),
            [220, 232, 240],
            body_rect,
            body_clip,
        );
    }
    for btn in guild_sub_overlay_buttons(overlay_rect, overlay_clip, ui) {
        draw_button_box(part, screen.root, &btn);
    }
}

pub(super) fn handle_guild_sub_overlay_click(
    screen: &OpenScreen,
    root_rect: RectI,
    panel_clip: RectI,
    cursor: PointI,
    ui: &mut GuildUiState,
) -> Option<GuildClickOutcome> {
    if ui.active_overlay == GuildSubOverlay::None {
        return None;
    }
    let (overlay_rect, overlay_clip) = guild_sub_overlay_box(root_rect, panel_clip)?;
    if !overlay_clip.contains(cursor) {
        return None;
    }
    let Some(btn) = guild_sub_overlay_buttons(overlay_rect, overlay_clip, ui)
        .into_iter()
        .find(|b| b.scissor.contains(cursor))
    else {
        return Some(GuildClickOutcome::Consumed);
    };
    match btn.target {
        GuildButtonTarget::CloseOverlay => {
            ui.active_overlay = GuildSubOverlay::None;
            Some(GuildClickOutcome::Consumed)
        }
        GuildButtonTarget::OverlayStepDuty(delta) => {
            let cur = ui.draft_duty.clamp(1, 6) as i32;
            ui.draft_duty = (cur + delta).clamp(1, 6) as u32;
            Some(GuildClickOutcome::Consumed)
        }
        GuildButtonTarget::OverlayToggleTreasuryMode => {
            ui.draft_treasury_withdraw = !ui.draft_treasury_withdraw;
            Some(GuildClickOutcome::Consumed)
        }
        GuildButtonTarget::OverlayStepAmount(delta) => {
            let cur = ui.draft_amount as i64;
            ui.draft_amount = (cur + i64::from(delta)).clamp(1, 5_000_000) as u32;
            Some(GuildClickOutcome::Consumed)
        }
        GuildButtonTarget::OverlaySelectTotemBtn(id) => {
            ui.draft_totem_btn_id = id;
            Some(GuildClickOutcome::Consumed)
        }
        GuildButtonTarget::OverlaySecondaryAction => {
            let req = match ui.active_overlay {
                GuildSubOverlay::Appoint | GuildSubOverlay::Permissions => {
                    GuildActionRequest::RemoveDutyAgent
                }
                GuildSubOverlay::Operation => GuildActionRequest::QueryCityList {
                    start_index: 0,
                    count: 20,
                },
                GuildSubOverlay::Totem => GuildActionRequest::QueryTotemMaterial,
                _ => return Some(GuildClickOutcome::Consumed),
            };
            ui.active_overlay = GuildSubOverlay::None;
            Some(GuildClickOutcome::Action(req))
        }
        GuildButtonTarget::OverlaySetDutyAgent => {
            let req = match ui.active_overlay {
                GuildSubOverlay::Appoint | GuildSubOverlay::Permissions => {
                    GuildActionRequest::SetDutyAgent {
                        target_name: resolve_overlay_target(screen, ui),
                        duty: ui.draft_duty.clamp(1, 6),
                    }
                }
                _ => return Some(GuildClickOutcome::Consumed),
            };
            ui.active_overlay = GuildSubOverlay::None;
            Some(GuildClickOutcome::Action(req))
        }
        GuildButtonTarget::SubmitOverlayAction => {
            let target = resolve_overlay_target(screen, ui);
            let req = match ui.active_overlay {
                GuildSubOverlay::Create => GuildActionRequest::CreateTong {
                    tong_name: resolve_overlay_tong_name(screen, ui),
                    faction_or_title: ui.draft_faction_or_title.clone(),
                    declaration: ui.draft_declaration.clone(),
                },
                GuildSubOverlay::Appoint | GuildSubOverlay::Permissions => {
                    GuildActionRequest::AppointMember {
                        name_a: target.clone(),
                        name_b: target,
                        old_title: String::new(),
                        new_title: ui.draft_title.clone(),
                        duty: ui.draft_duty.clamp(1, 6),
                        prev_duty: 1,
                        right_mask_a: ui.draft_right_mask,
                        right_mask_b: ui.draft_right_mask,
                    }
                }
                GuildSubOverlay::Demise => GuildActionRequest::MasterDemise {
                    target_name: target,
                    param: 0,
                },
                GuildSubOverlay::Title => GuildActionRequest::ModifyMemberTitle {
                    member_name: target,
                    new_title: resolve_overlay_title(screen, ui),
                    param1: 0,
                    param2: 0,
                },
                GuildSubOverlay::Operation => GuildActionRequest::QueryTongInfoList {
                    start_index: 0,
                    count: 20,
                },
                GuildSubOverlay::Salary => {
                    ui.status_banner = Some(
                        "Guild salary UI is unavailable (missing 帮会发钱界面.ini).".to_owned(),
                    );
                    ui.active_overlay = GuildSubOverlay::None;
                    return Some(GuildClickOutcome::Consumed);
                }
                GuildSubOverlay::Totem => GuildActionRequest::TotemButtonClick {
                    btn_id: ui.draft_totem_btn_id.min(7),
                },
                GuildSubOverlay::None => return Some(GuildClickOutcome::Consumed),
            };
            ui.active_overlay = GuildSubOverlay::None;
            Some(GuildClickOutcome::Action(req))
        }
        _ => Some(GuildClickOutcome::Consumed),
    }
}
