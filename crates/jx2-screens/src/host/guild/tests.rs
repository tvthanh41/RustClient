use super::sub_overlay::guild_sub_overlay_box;
use super::*;
use jx2_social::{GuildActionRequest, GuildPanelView, GuildTotemView};
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{DawnUiShell, DrawList, LayoutLoader, PointI};

fn sample_member_summary() -> GuildPanelView {
    GuildPanelView::MemberSummary {
        tong_name: "TestGuild".to_owned(),
        tong_title: "Leader".to_owned(),
        tong_name_id: 0x1234,
        tong_figure: 1,
        tong_flag: 0,
        level: Some(3),
        population: Some(12),
        rank: Some(1),
        cash: Some(50000),
        personal_liveness: Some(100),
        rule_text: "Rule".to_owned(),
        notice_text: "Notice".to_owned(),
        members: Vec::new(),
        online_member_count: 1,
        recent_events: Vec::new(),
        last_notice: None,
    }
}

#[test]
fn synthetic_guild_sub_overlays_dispatch_create_appoint_salary_totem_and_safe_dismiss() {
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![guild_panel_layout()]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(GUILD_PANEL_HASH));
    let mut ui = GuildUiState::default();

    // NotInGuild: "Create" opens Create overlay and submits CreateTong.
    let not_in_guild = GuildPanelView::NotInGuild { last_notice: None };
    let screen = shell
        .screens()
        .iter()
        .find(|s| s.hash == GUILD_PANEL_HASH)
        .unwrap();
    let mut dl = DrawList::default();
    draw_guild_overlay(
        screen,
        &mut dl,
        (800, 600),
        &not_in_guild,
        &GuildTotemView::default(),
        &ui,
    );
    let create_btn = dl
        .texts()
        .find(|t| t.text.as_ref() == "Create")
        .unwrap()
        .rect
        .center();
    assert_eq!(
        handle_guild_click(&shell, &not_in_guild, create_btn, &mut ui),
        Some(GuildClickOutcome::Consumed)
    );
    assert_eq!(ui.active_overlay, GuildSubOverlay::Create);
    ui.draft_tong_name = "DragonClan".to_owned();
    let mut dl_create = DrawList::default();
    draw_guild_overlay(
        screen,
        &mut dl_create,
        (800, 600),
        &not_in_guild,
        &GuildTotemView::default(),
        &ui,
    );
    let confirm_create = dl_create
        .texts()
        .find(|t| t.text.as_ref() == "Create Tong")
        .unwrap()
        .rect
        .center();
    assert_eq!(
        handle_guild_click(&shell, &not_in_guild, confirm_create, &mut ui),
        Some(GuildClickOutcome::Action(GuildActionRequest::CreateTong {
            tong_name: "DragonClan".to_owned(),
            faction_or_title: String::new(),
            declaration: String::new(),
        }))
    );

    // MemberSummary: Dismiss gives non-destructive banner (no 0x11), Treasury disables salary locally.
    let member_view = sample_member_summary();
    let mut dl_mem = DrawList::default();
    draw_guild_overlay(
        screen,
        &mut dl_mem,
        (800, 600),
        &member_view,
        &GuildTotemView::default(),
        &ui,
    );
    let dismiss_pos = dl_mem
        .texts()
        .find(|t| t.text.as_ref() == "Dismiss")
        .unwrap()
        .rect
        .center();
    assert_eq!(
        handle_guild_click(&shell, &member_view, dismiss_pos, &mut ui),
        Some(GuildClickOutcome::Consumed)
    );
    assert!(ui.status_banner.as_deref().unwrap_or("").contains("0x11"));

    let treasury_pos = dl_mem
        .texts()
        .find(|t| t.text.as_ref() == "Treasury")
        .unwrap()
        .rect
        .center();
    assert_eq!(
        handle_guild_click(&shell, &member_view, treasury_pos, &mut ui),
        Some(GuildClickOutcome::Consumed)
    );
    assert_eq!(ui.active_overlay, GuildSubOverlay::Salary);
    let mut dl_sal = DrawList::default();
    draw_guild_overlay(
        screen,
        &mut dl_sal,
        (800, 600),
        &member_view,
        &GuildTotemView::default(),
        &ui,
    );
    let transfer_pos = dl_sal
        .texts()
        .find(|t| t.text.as_ref() == "Transfer")
        .unwrap()
        .rect
        .center();
    assert_eq!(
        handle_guild_click(&shell, &member_view, transfer_pos, &mut ui),
        Some(GuildClickOutcome::Consumed)
    );
    assert!(ui
        .status_banner
        .as_deref()
        .unwrap_or("")
        .contains("unavailable"));
}

#[test]
fn sub_overlay_blocks_click_through_shows_actual_text_and_dispatches_set_duty_agent() {
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![guild_panel_layout()]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(GUILD_PANEL_HASH));
    let mut ui = GuildUiState {
        active_overlay: GuildSubOverlay::Create,
        ..Default::default()
    };
    let not_in_guild = GuildPanelView::NotInGuild { last_notice: None };
    let screen = shell
        .screens()
        .iter()
        .find(|s| s.hash == GUILD_PANEL_HASH)
        .unwrap();
    let root_rect = screen.tree.widget(screen.root).unwrap().absolute;

    // Empty Create drafts display "(empty)" rather than fake defaults.
    let mut dl_empty = DrawList::default();
    draw_guild_overlay(
        screen,
        &mut dl_empty,
        (800, 600),
        &not_in_guild,
        &GuildTotemView::default(),
        &ui,
    );
    assert!(dl_empty
        .texts()
        .any(|t| t.text.as_ref() == "Name: (empty) | Faction: (empty)"));

    // Clicking inside overlay_clip outside any button consumes click without closing or falling through.
    let (overlay_rect, _) = guild_sub_overlay_box(root_rect, root_rect).unwrap();
    let dead_point = PointI::new(overlay_rect.x + 16, overlay_rect.y + 16);
    assert_eq!(
        handle_guild_click(&shell, &not_in_guild, dead_point, &mut ui),
        Some(GuildClickOutcome::Consumed)
    );
    assert_eq!(ui.active_overlay, GuildSubOverlay::Create);

    // Appoint overlay shows actual target/duty and wires SetDutyAgent (0x0f).
    let member_view = sample_member_summary();
    ui.active_overlay = GuildSubOverlay::Appoint;
    ui.draft_target_name = "ViceLeader".to_owned();
    ui.draft_duty = 2;
    let mut dl_appoint = DrawList::default();
    draw_guild_overlay(
        screen,
        &mut dl_appoint,
        (800, 600),
        &member_view,
        &GuildTotemView::default(),
        &ui,
    );
    assert!(dl_appoint
        .texts()
        .any(|t| t.text.as_ref() == "Target: ViceLeader | Duty: 2"));
    let set_agent_pos = dl_appoint
        .texts()
        .find(|t| t.text.as_ref() == "Set Agent")
        .expect("Set Agent button on Appoint overlay")
        .rect
        .center();
    assert_eq!(
        handle_guild_click(&shell, &member_view, set_agent_pos, &mut ui),
        Some(GuildClickOutcome::Action(
            GuildActionRequest::SetDutyAgent {
                target_name: "ViceLeader".to_owned(),
                duty: 2,
            }
        ))
    );
    assert_eq!(ui.active_overlay, GuildSubOverlay::None);
}
