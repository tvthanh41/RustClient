#[allow(dead_code)]
mod economy_legacy_common;

use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use economy_legacy_common::{
    click_widget, enter_legacy_economy_world, feed_world_s2c, legacy_data_dir, make_item_sync,
    press_key as press_legacy_key, wait_for_c2s, LOCAL_DW_ID, PARTNER_DW_ID,
};
use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode;
use jx2_app::{AutomationOutcome, GameSession};
use jx2_item::{ItemKey, ROOM_BAG};
use jx2_protocol::item::ItemGridCoord;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sExtendChat, C2sTeamCmd, C2sTradeCmd, ClientPacket, S2cChatChannel, S2cSyncWorld,
    S2cTeamSync, S2cTradeStartSync, ServerPacket,
};
use jx2_screens::host::{
    world_item_layouts, ScreenHost, LEGACY_CHAT_PANEL_HASH, LEGACY_PARTY_PANEL_HASH,
    LEGACY_TRADE_PANEL_HASH,
};
use jx2_social::{PartyRoleState, GM_CHANNEL_ID};
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard, TextMetrics};
use jx2_ui::{DawnUiShell, LayoutLoader, ShellResult};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcKind, RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use winit::event::ElementState;
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (1024, 768);
const CHAT_PANEL_HASH: u32 = 0x4A58_350C;
const PARTY_PANEL_HASH: u32 = 0x4A58_350D;
const TRADE_PANEL_HASH: u32 = 0x4A58_350F;
const CHAT_INPUT_NAME: &str = "ChatInputEdit";

fn item_vfs() -> Arc<VirtualFileSystem> {
    static CACHED_VFS: OnceLock<Arc<VirtualFileSystem>> = OnceLock::new();
    Arc::clone(CACHED_VFS.get_or_init(|| {
        let client_path = Path::new(REAL_CLIENT_DIR);
        assert!(
            client_path.exists(),
            "real client folder missing: {REAL_CLIENT_DIR}"
        );
        let data_dir = client_path.join("data");
        let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = data_dir.join(pak_name);
            assert!(
                pak_path.exists(),
                "required pak missing: {}",
                pak_path.display()
            );
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
        Arc::new(vfs)
    }))
}

fn world_host(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, vfs, None)
        .expect("attach_world_items should succeed");
    host
}

fn press_key(
    host: &mut ScreenHost,
    code: KeyCode,
    now_ms: u32,
    metrics: &FixedMetrics,
) -> ShellResult {
    host.handle_input(
        &InputEvent::KeyDown {
            code,
            is_repeat: false,
        },
        now_ms,
        metrics,
    )
}

fn read_modern_chat_input(host: &ScreenHost) -> String {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == CHAT_PANEL_HASH)
        .expect("modern chat panel mounted");
    let id = screen.tree.find(CHAT_INPUT_NAME).expect("ChatInputEdit");
    screen.edit_value(id)
}

fn read_legacy_chat_input(host: &ScreenHost) -> String {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
        .expect("legacy chat panel mounted");
    let id = screen.tree.find("InputEdit").expect("InputEdit");
    screen.edit_value(id)
}

fn submit_legacy_chat_enter_with_gap(
    host: &mut ScreenHost,
    text: &str,
    now_ms: &mut u32,
    metrics: &FontMetrics,
    gap_ms: u32,
) {
    *now_ms = now_ms.saturating_add(gap_ms);
    press_legacy_key(host, KeyCode::Enter, now_ms, metrics);
    assert!(
        host.shell().has_focused_edit(),
        "Enter must focus legacy chat InputEdit"
    );
    *now_ms += 10;
    let _ = host.handle_input(&InputEvent::ImeCommit(text.to_owned()), *now_ms, metrics);
    *now_ms += 16;
    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Enter,
            is_repeat: false,
        },
        *now_ms,
        metrics,
    );
    *now_ms += 16;
    let _ = host.handle_input(
        &InputEvent::KeyUp {
            code: KeyCode::Enter,
        },
        *now_ms,
        metrics,
    );
}

fn submit_legacy_chat_enter(
    host: &mut ScreenHost,
    text: &str,
    now_ms: &mut u32,
    metrics: &FontMetrics,
) {
    submit_legacy_chat_enter_with_gap(host, text, now_ms, metrics, 1_500);
}

fn submit_legacy_chat_send_button_with_gap(
    host: &mut ScreenHost,
    text: &str,
    now_ms: &mut u32,
    metrics: &FontMetrics,
    gap_ms: u32,
) {
    *now_ms = now_ms.saturating_add(gap_ms);
    press_legacy_key(host, KeyCode::Enter, now_ms, metrics);
    assert!(
        host.shell().has_focused_edit(),
        "Enter must focus legacy chat InputEdit"
    );
    *now_ms += 10;
    let _ = host.handle_input(&InputEvent::ImeCommit(text.to_owned()), *now_ms, metrics);
    host.tick(*now_ms);
    click_widget(
        host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnSendMessage",
        now_ms,
        metrics,
    );
}

fn submit_legacy_chat_send_button(
    host: &mut ScreenHost,
    text: &str,
    now_ms: &mut u32,
    metrics: &FontMetrics,
) {
    submit_legacy_chat_send_button_with_gap(host, text, now_ms, metrics, 1_500);
}

fn submit_modern_chat_enter(
    host: &mut ScreenHost,
    text: &str,
    now_ms: &mut u32,
    metrics: &FixedMetrics,
) -> ShellResult {
    *now_ms += 10;
    let focus = press_key(host, KeyCode::Enter, *now_ms, metrics);
    assert!(focus.consumed);
    assert!(host.shell().has_focused_edit());
    *now_ms += 10;
    let _ = host.handle_input(&InputEvent::ImeCommit(text.to_owned()), *now_ms, metrics);
    *now_ms += 10;
    press_key(host, KeyCode::Enter, *now_ms, metrics)
}

fn assert_no_c2s_matching(
    host: &mut ScreenHost,
    rx: &std::sync::mpsc::Receiver<ClientPacket>,
    now_ms: &mut u32,
    pred: impl Fn(&ClientPacket) -> bool,
    context: &str,
) {
    for _ in 0..5 {
        *now_ms += 16;
        host.tick(*now_ms);
        std::thread::sleep(Duration::from_millis(5));
        while let Ok(pkt) = rx.try_recv() {
            assert!(!pred(&pkt), "{context}: unexpected packet {pkt:?}");
        }
    }
}

#[test]
fn offline_slash_team_opens_party_clears_and_blurs_edit_with_zero_packets() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == PARTY_PANEL_HASH));

    let focus = press_key(&mut host, KeyCode::Enter, 10, &metrics);
    assert!(focus.consumed);
    assert!(host.shell().has_focused_edit());

    let _ = host.handle_input(&InputEvent::ImeCommit("/team".to_owned()), 20, &metrics);
    assert_eq!(read_modern_chat_input(&host), "/team");

    let submit = press_key(&mut host, KeyCode::Enter, 30, &metrics);
    assert!(submit.consumed);
    assert_eq!(submit.opened, Some(PARTY_PANEL_HASH));
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == PARTY_PANEL_HASH));
    assert!(!host.shell().has_focused_edit());
    assert_eq!(read_modern_chat_input(&host), "");

    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        !outbound
            .iter()
            .any(|pkt| matches!(pkt, ClientPacket::ExtendChat(_))),
        "local /team command must queue 0 ExtendChat packets: {outbound:?}"
    );
}

#[test]
fn connected_slash_whisper_falls_through_translate_ex_and_gm_routes_unchanged() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping connected slash/gm test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Gần".to_owned(),
            channel_id: 1,
            cost: 0,
            flag: 0,
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "GM".to_owned(),
            channel_id: GM_CHANNEL_ID,
            cost: 0,
            flag: 0,
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::ChannelCostToggle { channel_id: 1, .. })
        ))
        .is_some(),
        "NotifyChannelId for Nearby must emit ChannelCostToggle"
    );
    while h.c2s_rx.try_recv().is_ok() {}

    // Enter submit of `/Alice xin chao` falls through TranslateEx to whisper parsing.
    submit_legacy_chat_enter(&mut h.host, "/Alice xin chao", &mut h.now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::Whisper { target, message })
                if target == "Alice" && message == "xin chao"
        ))
        .is_some(),
        "Enter submit of `/Alice xin chao` must fall through to C2sExtendChat::Whisper"
    );
    assert_eq!(read_legacy_chat_input(&h.host), "");
    assert!(!h.host.shell().has_focused_edit());

    // BtnSendMessage submit also routes through `try_handle_slash_or_auto_command`.
    submit_legacy_chat_send_button(&mut h.host, "/Alice qua send", &mut h.now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::Whisper { target, message })
                if target == "Alice" && message == "qua send"
        ))
        .is_some(),
        "BtnSendMessage submit of `/Alice qua send` must emit C2sExtendChat::Whisper"
    );

    // `channels` is ordered by channel_id, so `GM_CHANNEL_ID` (0) is active first:
    // `?gm heal` on GM channel must continue to route unchanged.
    submit_legacy_chat_enter(&mut h.host, "?gm heal", &mut h.now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
                channel_id,
                message,
                ..
            }) if *channel_id == GM_CHANNEL_ID && message == "?gm heal"
        ))
        .is_some(),
        "`?gm heal` on GM channel must continue to route unchanged"
    );

    // Cycle channel from GM (0) to Nearby (1) and verify `?gm test` is rejected by FEAT-17 policy.
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnPinDao",
        &mut h.now_ms,
        &metrics,
    );
    while h.c2s_rx.try_recv().is_ok() {}
    submit_legacy_chat_enter(&mut h.host, "?gm test", &mut h.now_ms, &metrics);
    let dl_err = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        dl_err
            .texts()
            .any(|t| t.text.as_ref() == "SEND FAILED: ?GM ONLY ON GM CHANNEL"),
        "`?gm test` on Nearby must preserve FEAT-17 GM channel error banner"
    );
    assert!(
        !matches!(h.c2s_rx.try_recv(), Ok(ClientPacket::ExtendChat(_))),
        "`?gm test` on Nearby must not emit ExtendChat"
    );
}

#[test]
fn space_triggers_pick_nearest_and_queues_zero_pickup_packets() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    assert!(!host.shell().has_focused_edit());
    assert!(!host.shell().has_modal());

    let space_res = press_key(&mut host, KeyCode::Space, 10, &metrics);
    assert!(
        space_res.consumed,
        "Space in world mode must execute PickNearest via ShortcutRuntime"
    );

    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        !outbound
            .iter()
            .any(|pkt| matches!(pkt, ClientPacket::Notify(_))),
        "PickNearest must queue 0 C2S 0x26/0x03 packets while U-18-3 is gated: {outbound:?}"
    );
}

#[test]
fn auto_hp_tick_queues_use_item_and_records_outcome_mp_rejected_and_off_stops() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping automation seam test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    let potion_item_id = 7001u32;
    feed_world_s2c(
        &mut h.host,
        &make_item_sync(
            potion_item_id,
            ItemKey {
                genre: 1,
                detail: 0,
                particular: 1,
            },
            ROOM_BAG,
            0,
            0,
            100,
        ),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_DW_ID,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 42,
            camp: 1,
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
            life: 30,
            field_27: 0,
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 128,
            map_y: 128,
            state_flags: 0x0001,
            bag_silver: 100_000,
            storage_silver: 50_000,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "ThanhLong".to_owned(),
            secondary_name: String::new(),
            feature_flags: 0,
            player_word_ee: 0,
            anti_addiction: AntiAddictionState::default(),
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        })),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    while h.c2s_rx.try_recv().is_ok() {}

    // Submit `/auto hp 50` via Enter.
    submit_legacy_chat_enter(&mut h.host, "/auto hp 50", &mut h.now_ms, &metrics);
    assert_eq!(read_legacy_chat_input(&h.host), "");
    assert!(!h.host.shell().has_focused_edit());
    let dl_hp = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        dl_hp
            .texts()
            .any(|t| t.text.as_ref() == "Auto HP set to 50%"),
        "`/auto hp 50` must set status banner"
    );

    // Advance 600ms via ScreenHost::tick -> queues C2S 0x26/0x02 UseItem and stores AutomationOutcome.
    h.now_ms += 600;
    h.host.tick(h.now_ms);
    let outcome = h.host.take_last_automation_outcome();
    assert_eq!(
        outcome,
        Some(AutomationOutcome {
            used_potion_item_id: Some(potion_item_id),
            selected_target_dw_id: None,
            cast_buff_skill_id: None,
            picked_obj_id: None,
        }),
        "ScreenHost::tick(600) must capture AutomationOutcome from GameSession"
    );
    assert_eq!(
        h.host.take_last_automation_outcome(),
        None,
        "take_last_automation_outcome must clear stored outcome"
    );
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::UseItem(use_pkt)
                if use_pkt.coord == ItemGridCoord::new(ROOM_BAG, 0, 0)
        ))
        .is_some(),
        "auto HP tick must transmit ClientPacket::UseItem for bag potion"
    );

    while h.c2s_rx.try_recv().is_ok() {}

    // `/auto mp 50` configures MP threshold without emitting packets while mana is unsynced.
    submit_legacy_chat_send_button_with_gap(
        &mut h.host,
        "/auto mp 50",
        &mut h.now_ms,
        &metrics,
        10,
    );
    let dl_mp = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        dl_mp
            .texts()
            .any(|t| t.text.as_ref() == "Auto MP set to 50%"),
        "`/auto mp 50` must show Auto MP confirmation banner"
    );
    while let Ok(pkt) = h.c2s_rx.try_recv() {
        assert!(
            !matches!(pkt, ClientPacket::UseItem(_)),
            "`/auto mp 50` must queue 0 UseItem packets: {pkt:?}"
        );
    }

    // `/auto off` disables further potion packets even past cooldown.
    submit_legacy_chat_enter_with_gap(&mut h.host, "/auto off", &mut h.now_ms, &metrics, 10);
    let dl_off = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        dl_off
            .texts()
            .any(|t| t.text.as_ref() == "Auto QoL disabled"),
        "`/auto off` must set disabled banner"
    );
    while h.c2s_rx.try_recv().is_ok() {}
    for _ in 0..5 {
        h.now_ms += 600;
        h.host.tick(h.now_ms);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(h.host.take_last_automation_outcome(), None);
    while let Ok(pkt) = h.c2s_rx.try_recv() {
        assert!(
            !matches!(pkt, ClientPacket::UseItem(_)),
            "no UseItem packets may be emitted after `/auto off`: {pkt:?}"
        );
    }
}

#[test]
fn btn_send_message_executes_slash_command_through_apply_script_commands() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping BtnSendMessage slash command test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);
    while h.c2s_rx.try_recv().is_ok() {}

    assert!(
        !h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_PARTY_PANEL_HASH),
        "party panel must start closed"
    );

    submit_legacy_chat_send_button(&mut h.host, "/team", &mut h.now_ms, &metrics);
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_PARTY_PANEL_HASH),
        "BtnSendMessage submit of `/team` must dispatch OpenWindow through apply_script_commands"
    );
    assert_eq!(read_legacy_chat_input(&h.host), "");
    assert!(!h.host.shell().has_focused_edit());
    assert_no_c2s_matching(
        &mut h.host,
        &h.c2s_rx,
        &mut h.now_ms,
        |pkt| matches!(pkt, ClientPacket::ExtendChat(_)),
        "BtnSendMessage `/team` must emit 0 ExtendChat packets",
    );

    submit_legacy_chat_send_button(&mut h.host, "/dw", &mut h.now_ms, &metrics);
    assert!(
        !h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_PARTY_PANEL_HASH),
        "BtnSendMessage submit of `/dw` alias must toggle legacy party panel closed"
    );
    assert_no_c2s_matching(
        &mut h.host,
        &h.c2s_rx,
        &mut h.now_ms,
        |pkt| matches!(pkt, ClientPacket::ExtendChat(_)),
        "BtnSendMessage `/dw` must emit 0 ExtendChat packets",
    );
}

#[test]
fn connected_social_action_aliases_emit_packets_and_handle_invalid_target() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping connected social action alias test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);
    while h.c2s_rx.try_recv().is_ok() {}

    // 1. JoinTeam resolves visible player case-insensitively and emits C2S 0x2a ApplyJoin.
    submit_legacy_chat_enter(&mut h.host, "/join partnerhero", &mut h.now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
            *pkt == ClientPacket::Team(C2sTeamCmd::apply_to_team(PARTNER_DW_ID as i32))
        })
        .is_some(),
        "`/join partnerhero` must emit C2sTeamCmd::apply_to_team(PARTNER_DW_ID)"
    );

    // 2. CreateTeam submitted via BtnSendMessage emits C2S 0x2a CreateTeam.
    submit_legacy_chat_send_button(&mut h.host, "/create", &mut h.now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
            *pkt == ClientPacket::Team(C2sTeamCmd::create_team())
        })
        .is_some(),
        "BtnSendMessage `/create` must emit C2sTeamCmd::create_team()"
    );

    // 3. Become party leader via S2C TeamSync sub 2, then InviteTeam resolves visible player.
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::TeamSync(S2cTeamSync::new(2, Vec::new())),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert_eq!(
        h.host.world_session_mut().unwrap().party_view().role,
        PartyRoleState::Leader
    );
    while h.c2s_rx.try_recv().is_ok() {}

    submit_legacy_chat_enter(&mut h.host, "/invite PartnerHero", &mut h.now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
            *pkt == ClientPacket::Team(C2sTeamCmd::invite_player(PARTNER_DW_ID as i32))
        })
        .is_some(),
        "`/invite PartnerHero` must emit C2sTeamCmd::invite_player(PARTNER_DW_ID)"
    );

    // 4. Trade resolves visible player case-insensitively and emits C2S 0x34 ApplyStart.
    submit_legacy_chat_enter(&mut h.host, "/trade partnerhero", &mut h.now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::Trade(C2sTradeCmd::ApplyStart(req))
                if req.target_player_id == PARTNER_DW_ID
        ))
        .is_some(),
        "`/trade partnerhero` must emit C2sTradeApplyStart for PARTNER_DW_ID"
    );

    // 5. Missing-target InvalidTarget handling for InviteTeam and JoinTeam.
    submit_legacy_chat_enter(&mut h.host, "/team", &mut h.now_ms, &metrics);
    assert!(h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_PARTY_PANEL_HASH));
    while h.c2s_rx.try_recv().is_ok() {}

    submit_legacy_chat_enter(&mut h.host, "/invite GhostPlayer", &mut h.now_ms, &metrics);
    let dl_invite_err = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        dl_invite_err
            .texts()
            .any(|t| t.text.as_ref() == "Invalid party target"),
        "`/invite GhostPlayer` must set InvalidTarget party banner"
    );
    assert_no_c2s_matching(
        &mut h.host,
        &h.c2s_rx,
        &mut h.now_ms,
        |pkt| matches!(pkt, ClientPacket::Team(_) | ClientPacket::ExtendChat(_)),
        "`/invite GhostPlayer` must emit 0 Team/ExtendChat packets",
    );

    // Valid invite clears the party error banner.
    submit_legacy_chat_enter(&mut h.host, "/invite PartnerHero", &mut h.now_ms, &metrics);
    assert!(wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
        *pkt == ClientPacket::Team(C2sTeamCmd::invite_player(PARTNER_DW_ID as i32))
    })
    .is_some());
    assert!(
        !h.host
            .draw_list(h.now_ms, &metrics)
            .texts()
            .any(|t| t.text.as_ref() == "Invalid party target"),
        "valid `/invite PartnerHero` must clear party error banner"
    );

    submit_legacy_chat_enter(&mut h.host, "/join GhostPlayer", &mut h.now_ms, &metrics);
    let dl_join_err = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        dl_join_err
            .texts()
            .any(|t| t.text.as_ref() == "Invalid party target"),
        "`/join GhostPlayer` must set InvalidTarget party banner"
    );
    assert_no_c2s_matching(
        &mut h.host,
        &h.c2s_rx,
        &mut h.now_ms,
        |pkt| matches!(pkt, ClientPacket::Team(_) | ClientPacket::ExtendChat(_)),
        "`/join GhostPlayer` must emit 0 Team/ExtendChat packets",
    );

    // 6. Missing-target InvalidTarget handling for Trade.
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(35, PARTNER_DW_ID)),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_TRADE_PANEL_HASH));
    while h.c2s_rx.try_recv().is_ok() {}

    submit_legacy_chat_enter(&mut h.host, "/trade GhostPlayer", &mut h.now_ms, &metrics);
    let dl_trade_err = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        dl_trade_err
            .texts()
            .any(|t| t.text.as_ref() == "Invalid trade target"),
        "`/trade GhostPlayer` must set InvalidTarget trade banner"
    );
    assert_no_c2s_matching(
        &mut h.host,
        &h.c2s_rx,
        &mut h.now_ms,
        |pkt| matches!(pkt, ClientPacket::Trade(_) | ClientPacket::ExtendChat(_)),
        "`/trade GhostPlayer` must emit 0 Trade/ExtendChat packets",
    );
}

#[test]
fn offline_social_action_aliases_suppress_packets_and_set_disconnected_banners() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };
    let mut now_ms = 10u32;

    feed_world_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 200,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0u8; 4],
        }),
    );
    feed_world_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_DW_ID,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 42,
            camp: 1,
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
            field_27: 0,
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 128,
            map_y: 128,
            state_flags: 0x0001,
            bag_silver: 10_000,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "ThanhLong".to_owned(),
            secondary_name: String::new(),
            feature_flags: 0,
            player_word_ee: 0,
            anti_addiction: AntiAddictionState::default(),
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        })),
    );
    {
        let session = host.world_session_mut().unwrap();
        let local_key = session.sim.world.local_player.expect("local player");
        let mut partner = session.sim.world.get(local_key).unwrap().clone();
        partner.dw_id = PARTNER_DW_ID;
        partner.kind = NpcKind::Player;
        partner.name = "PartnerHero".to_owned();
        session
            .sim
            .world
            .spawn_entity(partner)
            .expect("spawn visible partner");
        let _ = session.drain_outbound_packets();
    }
    feed_world_s2c(
        &mut host,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(35, PARTNER_DW_ID)),
    );
    now_ms += 16;
    host.tick(now_ms);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == TRADE_PANEL_HASH));

    let open_party = submit_modern_chat_enter(&mut host, "/team", &mut now_ms, &metrics);
    assert_eq!(open_party.opened, Some(PARTY_PANEL_HASH));

    for cmd in ["/create", "/invite PartnerHero", "/join PartnerHero"] {
        let res = submit_modern_chat_enter(&mut host, cmd, &mut now_ms, &metrics);
        assert!(res.consumed, "{cmd} must be consumed");
        assert_eq!(read_modern_chat_input(&host), "");
        assert!(!host.shell().has_focused_edit());
        let dl = host.draw_list(now_ms, &metrics);
        assert!(
            dl.texts()
                .any(|t| t.text.as_ref() == "Disconnected: cannot send party command"),
            "offline `{cmd}` must set disconnected party banner"
        );
        let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
        assert!(
            outbound.is_empty(),
            "offline `{cmd}` must emit 0 packets: {outbound:?}"
        );
    }

    let trade_res =
        submit_modern_chat_enter(&mut host, "/trade PartnerHero", &mut now_ms, &metrics);
    assert!(trade_res.consumed, "`/trade PartnerHero` must be consumed");
    assert_eq!(read_modern_chat_input(&host), "");
    assert!(!host.shell().has_focused_edit());
    let dl_trade = host.draw_list(now_ms, &metrics);
    assert!(
        dl_trade
            .texts()
            .any(|t| t.text.as_ref() == "Disconnected: cannot send trade command"),
        "offline `/trade PartnerHero` must set disconnected trade banner"
    );
    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        outbound.is_empty(),
        "offline `/trade PartnerHero` must emit 0 packets: {outbound:?}"
    );
}

fn press_alt_digit(
    host: &mut ScreenHost,
    digit: WinitKeyCode,
    now_ms: &mut u32,
    metrics: &dyn TextMetrics,
) -> ShellResult {
    *now_ms += 10;
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::AltLeft),
        ElementState::Pressed,
        false,
        None,
        *now_ms,
        metrics,
    );
    *now_ms += 5;
    let res = host.handle_keyboard_input(
        PhysicalKey::Code(digit),
        ElementState::Pressed,
        false,
        None,
        *now_ms,
        metrics,
    );
    *now_ms += 5;
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(digit),
        ElementState::Released,
        false,
        None,
        *now_ms,
        metrics,
    );
    *now_ms += 5;
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::AltLeft),
        ElementState::Released,
        false,
        None,
        *now_ms,
        metrics,
    );
    res
}

#[test]
fn alt_digit_say_phrase_dispatches_registered_phrase_and_skips_empty_slot() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping SayPhrase seam test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    let ini_bytes: &[u8] = b"[ScriptAuto]\nVersion=5\n0=SetPhrase(0, \"Theo toi!\")\n1=SetPhrase(2, \"Gi\xF3p \xAE\xEC\")\n2=AddCommand(\"Alt + 1\", \"\", \"SayPhrase(0)\")\n3=AddCommand(\"Alt + 2\", \"\", \"SayPhrase(1)\")\n4=AddCommand(\"Alt + 3\", \"\", \"SayPhrase(2)\")\n";
    assert!(
        h.host
            .apply_shortcut_ini_bytes(ini_bytes)
            .expect("apply [ScriptAuto] phrases"),
        "[ScriptAuto] with SayPhrase bindings must apply"
    );

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Nearby".to_owned(),
            channel_id: 1,
            cost: 0,
            flag: 0,
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::ChannelCostToggle { channel_id: 1, .. })
        ))
        .is_some(),
        "NotifyChannelId for Nearby must emit ChannelCostToggle"
    );
    while h.c2s_rx.try_recv().is_ok() {}

    // 1. Alt + 1 dispatches registered ASCII phrase to active Nearby channel (channel_id = 1).
    let res_1 = press_alt_digit(&mut h.host, WinitKeyCode::Digit1, &mut h.now_ms, &metrics);
    assert!(res_1.consumed, "Alt + 1 must be consumed by SayPhrase(0)");
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
                channel_id: 1,
                message,
                ..
            }) if message == "Theo toi!"
        ))
        .is_some(),
        "Alt + 1 must emit C2sExtendChat::ChannelSay with `Theo toi!` on channel_id=1"
    );

    // 2. Alt + 2 targets empty slot 1 -> no-op with 0 ExtendChat packets.
    let res_2 = press_alt_digit(&mut h.host, WinitKeyCode::Digit2, &mut h.now_ms, &metrics);
    assert!(res_2.consumed, "Alt + 2 binding must still be consumed");
    assert_no_c2s_matching(
        &mut h.host,
        &h.c2s_rx,
        &mut h.now_ms,
        |pkt| matches!(pkt, ClientPacket::ExtendChat(_)),
        "Alt + 2 on empty phrase slot 1 must emit 0 ExtendChat packets",
    );

    // 3. Alt + 3 transcodes raw TCVN3 phrase bytes to UTF-8 on active channel.
    h.now_ms += 5_000;
    let res_3 = press_alt_digit(&mut h.host, WinitKeyCode::Digit3, &mut h.now_ms, &metrics);
    assert!(res_3.consumed, "Alt + 3 must be consumed by SayPhrase(2)");
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
                channel_id: 1,
                message,
                ..
            }) if message == "Giúp đỡ"
        ))
        .is_some(),
        "Alt + 3 must transcode TCVN3 phrase to UTF-8 `Giúp đỡ`"
    );
}

#[test]
fn offline_alt_digit_say_phrase_sets_disconnected_banner_and_emits_zero_packets() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };
    let mut now_ms = 10u32;

    // Open the modern chat panel (Enter opens and focuses chat input; Escape blurs it).
    let open_chat = press_key(&mut host, KeyCode::Enter, now_ms, &metrics);
    assert!(open_chat.consumed);
    assert!(host.shell().has_focused_edit());
    now_ms += 10;
    let blur_chat = press_key(&mut host, KeyCode::Escape, now_ms, &metrics);
    assert!(blur_chat.consumed);
    assert!(!host.shell().has_focused_edit());
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == CHAT_PANEL_HASH));

    let ini = "[ScriptAuto]\nVersion=5\n0=SetPhrase(0, \"Theo toi!\")\n1=AddCommand(\"Alt + 1\", \"\", \"SayPhrase(0)\")\n";
    assert!(
        host.apply_shortcut_ini(ini)
            .expect("apply [ScriptAuto] phrase"),
        "[ScriptAuto] with SayPhrase binding must apply"
    );

    let res = press_alt_digit(&mut host, WinitKeyCode::Digit1, &mut now_ms, &metrics);
    assert!(res.consumed, "Alt + 1 must be consumed");
    assert!(res.redraw, "disconnected SayPhrase must request redraw");
    let dl = host.draw_list(now_ms, &metrics);
    assert!(
        dl.texts()
            .any(|t| t.text.as_ref() == "SEND FAILED: NOT CONNECTED"),
        "offline SayPhrase must set disconnected chat status banner"
    );
    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        outbound.is_empty(),
        "offline SayPhrase must emit 0 packets: {outbound:?}"
    );
}

#[test]
fn shortcut_runtime_syncs_world_context_drains_outputs_and_resolves_say_emote() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping shortcut sync seam test: data dir not found");
        return;
    };
    let tmp_dir =
        std::env::temp_dir().join(format!("jx2_task_18_12_01_host_{}", std::process::id()));
    let settings_dir = tmp_dir.join("settings");
    std::fs::create_dir_all(&settings_dir).expect("create temp settings dir");
    std::fs::write(settings_dir.join("host_tab.txt"), "Id\tLabel\n1\tLiveTab\n")
        .expect("write host_tab.txt");
    let custom_vfs = Arc::new(VirtualFileSystem::new(&tmp_dir, FindFileMode::DiskFirst));

    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    h.host.set_world_vfs(Arc::clone(&custom_vfs));

    // Subscribe "World" channel and deliver a message to inspect DrawList color and row height.
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "World".to_owned(),
            channel_id: 2,
            cost: 0,
            flag: 0,
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    while h.c2s_rx.try_recv().is_ok() {}

    // Apply [ScriptAuto] that tests VFS TabFile_Load, Say, Talk, AddLocalNews, BanChannel,
    // SetChatFontSize, SetChannelTextColor, SetEmote, and binds Alt+1 -> SayEmote, Alt+2 -> GetPos/GetWorldPos.
    let ini = concat!(
        "[ScriptAuto]\n",
        "Version=5\n",
        "0=TabFile_Load(\"\\\\settings\\\\host_tab.txt\")\n",
        "1=Say(TabFile_GetData(\"\\\\settings\\\\host_tab.txt\", 2, \"Label\"))\n",
        "2=Say(\"hello\")\n",
        "3=Talk(1, \"page1\")\n",
        "4=AddLocalNews(\"banner\")\n",
        "5=BanChannel(\"City\")\n",
        "6=SetChatFontSize(14)\n",
        "7=SetChannelTextColor(\"World\", \"10,20,30\", \"0,0,0\")\n",
        "8=SetEmote(\"1\", \"1\", \"waves\", \"\", 0)\n",
        "9=AddCommand(\"Alt + 1\", \"\", \"SayEmote(\\\"\\\", \\\"World\\\", 1)\")\n",
        "10=AddCommand(\"Alt + 2\", \"\", \"local x,y,m = GetWorldPos(); Say(\\\"POS:\\\" .. tostring(x) .. \\\",\\\" .. tostring(y) .. \\\",\\\" .. tostring(m))\")\n",
    );
    assert!(
        h.host
            .apply_shortcut_ini(ini)
            .expect("apply [ScriptAuto] sync test"),
        "[ScriptAuto] must apply cleanly"
    );

    let (expected_x, expected_y, expected_map) = {
        let session = h.host.world_session().expect("world session");
        let map_id = session.sim.world.subworld.subworld_id as i32;
        let key = session.sim.world.local_player.expect("local player key");
        let local = session.sim.world.get(key).expect("local player");
        let pos = local.mps_pos();
        (pos.x, pos.y, map_id)
    };

    // Tick so sync_shortcut_runtime_context pushes (x, y, map_id) into ShortcutRuntime.
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let _pos_res = press_alt_digit(&mut h.host, WinitKeyCode::Digit2, &mut h.now_ms, &metrics);

    // Verify drained outputs on GameSession.
    {
        let session = h.host.world_session().expect("world session");
        let chat = session.chat_view();
        let sys_texts: Vec<&str> = chat
            .messages
            .iter()
            .filter(|m| matches!(m.source, jx2_social::ChatMessageSource::System))
            .map(|m| m.text.as_str())
            .collect();
        assert!(
            sys_texts.contains(&"LiveTab"),
            "TabFile_Load from set_world_vfs must drain LiveTab; got {sys_texts:?}"
        );
        assert!(
            sys_texts.contains(&"hello"),
            "Say(\"hello\") must drain as System message; got {sys_texts:?}"
        );
        assert!(
            sys_texts.contains(&"page1"),
            "Talk(..., \"page1\") must drain as System message; got {sys_texts:?}"
        );
        let expected_pos = format!("POS:{expected_x},{expected_y},{expected_map}");
        assert!(
            sys_texts.contains(&expected_pos.as_str()),
            "GetWorldPos() must reflect synced {expected_pos}; got {sys_texts:?}"
        );
        let news = session.news_marquee_view().expect("news marquee active");
        assert_eq!(news.text, "banner");
        assert!(
            session.banned_channels().contains(&"City".to_owned()),
            "expected City in banned_channels, got {:?}",
            session.banned_channels()
        );
    }

    // Deliver a World message and verify DrawList uses RGB [10, 20, 30] and row height 18.
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: "Hero".to_owned(),
            channel_id: 2,
            message: "styled_world_msg".to_owned(),
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    let dl = h.host.draw_list(h.now_ms, &metrics);
    let world_row = dl
        .texts()
        .find(|t| t.text.contains("styled_world_msg"))
        .expect("World chat message must be rendered in DrawList");
    assert_eq!(
        world_row.color,
        [10, 20, 30],
        "SetChannelTextColor must override World row RGB"
    );
    assert_eq!(
        world_row.rect.height, 18,
        "SetChatFontSize(14) must set chat row height to 18"
    );

    // Trigger SayEmote("", "World", 1) and verify outbound chat packet resolves to "waves".
    let emote_res = press_alt_digit(&mut h.host, WinitKeyCode::Digit1, &mut h.now_ms, &metrics);
    assert!(emote_res.consumed, "Alt + 1 must execute SayEmote binding");
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
                channel_id: 2,
                message,
                ..
            }) if message == "waves"
        ))
        .is_some(),
        "SayEmote(\"\", \"World\", 1) must emit outbound chat containing \"waves\" instead of /emote:1"
    );

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
