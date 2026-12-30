use super::*;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{parse_layout, LayoutLoader};

#[test]
fn options_stage2_wiring() {
    use jx2_ui::widgets::FixedMetrics;
    use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

    let client_path = std::env::var_os("JX2_CLIENT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"));
    if !client_path.is_dir() {
        return;
    }
    let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
    let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
    for pak in ["update_c.pak"]
        .into_iter()
        .chain(jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        vfs.add_package(
            PakArchive::open(jx2_vfs::resolve_or_default_child(&data_dir, pak)).expect("pak"),
        );
    }
    let vfs = Arc::new(vfs);
    let opt_doc = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=600\nHeight=400\n\
          [BtnHideNearPlayer]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=60\nHeight=20\n\
          [BtnAllowExchange]\n._WndType=WndButton\n._Parent=Main\nLeft=80\nTop=10\nWidth=60\nHeight=20\n\
          [BtnLightSwitch]\n._WndType=WndButton\n._Parent=Main\nLeft=150\nTop=10\nWidth=60\nHeight=20\n\
          [BtnShowOutfits]\n._WndType=WndButton\n._Parent=Main\nLeft=220\nTop=10\nWidth=60\nHeight=20\n\
          [BtnShowEnhance]\n._WndType=WndButton\n._Parent=Main\nLeft=290\nTop=10\nWidth=60\nHeight=20\n\
          [BtnGameHelp]\n._WndType=WndButton\n._Parent=Main\nLeft=360\nTop=10\nWidth=60\nHeight=20\n\
          [BtnHelp]\n._WndType=WndButton\n._Parent=Main\nLeft=430\nTop=10\nWidth=60\nHeight=20\n\
          [BtnResolution]\n._WndType=WndPureTextBtn\n._Parent=Main\nLeft=10\nTop=50\nWidth=140\nHeight=24\n\
          [BtnPopMenu]\n._WndType=WndButton\n._Parent=Main\nLeft=160\nTop=50\nWidth=24\nHeight=24\n",
        LEGACY_OPTIONS_HASH,
    );
    let mut docs = world_item_layouts();
    docs.push(opt_doc);
    let help_archives: Vec<PakArchive> = ["update_c.pak", "ui.pak"]
        .into_iter()
        .map(|name| PakArchive::open(data_dir.join(name)).expect("help archive"))
        .collect();
    ParityHostStates::load_layouts(&help_archives, &mut docs);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new((800, 600), shell);
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    host.attach_world_items(GameSession::new(sim), &vfs, None)
        .expect("attach");
    host.open_options_modal(&mut ShellResult::default());
    let metrics = FixedMetrics { per_char: 8 };
    let click = |h: &mut ScreenHost, name: &str, t: u32| -> ShellResult {
        let r = h
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_OPTIONS_HASH)
            .and_then(|s| s.tree.find(name).and_then(|id| s.tree.widget(id)))
            .unwrap()
            .absolute;
        let pt = ((r.x + r.width / 2) as f32, (r.y + r.height / 2) as f32);
        let _ = h.handle_input(
            &InputEvent::MouseDown {
                button: MouseButton::Left,
                logical: pt,
            },
            t,
            &metrics,
        );
        h.handle_input(
            &InputEvent::MouseUp {
                button: MouseButton::Left,
                logical: pt,
            },
            t + 1,
            &metrics,
        )
    };
    for (i, btn) in [
        "BtnHideNearPlayer",
        "BtnAllowExchange",
        "BtnLightSwitch",
        "BtnShowOutfits",
        "BtnShowEnhance",
        "BtnGameHelp",
    ]
    .iter()
    .enumerate()
    {
        let _ = click(&mut host, btn, 10 + (i as u32) * 10);
    }
    assert_eq!(
        host.options_runtime_toggles(),
        OptionsRuntimeToggles {
            hide_near_player: true,
            allow_exchange: false,
            light_switch: false,
            show_outfits: false,
            show_enhance: false,
            game_help: false,
        }
    );
    assert!(!host.world.as_ref().unwrap().preview.show_coat);
    host.world.as_mut().unwrap().preview.show_coat = true;
    let _ = click(&mut host, "BtnHideNearPlayer", 80); // unrelated toggle must not overwrite F3 show_coat
    assert!(host.world.as_ref().unwrap().preview.show_coat);
    let _ = click(&mut host, "BtnHelp", 90);
    assert!(host
        .shell
        .screens()
        .iter()
        .any(|s| s.hash == help::LEGACY_HELPER_HASH));
    assert_eq!(host.shell.close_top(), Some(help::LEGACY_HELPER_HASH));
    let _ = click(&mut host, "BtnPopMenu", 100);
    assert!(host.options.is_resolution_dropdown_open());
    let drop_res = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (20.0, 84.0),
        },
        110,
        &metrics,
    );
    assert!(drop_res.consumed && !host.options.is_resolution_dropdown_open());
    let btn_res = host
        .shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_OPTIONS_HASH)
        .and_then(|s| {
            s.tree
                .find("BtnResolution")
                .and_then(|id| s.tree.widget(id))
        })
        .unwrap();
    assert!(btn_res
        .props
        .get_text("$Text")
        .unwrap_or_default()
        .contains("800x600"));
}

#[test]
fn chat_input_helpers_blur_edits_on_other_screens() {
    let other_hash = 0x4A58_9999;
    let other_doc = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=10\nTop=10\nWidth=200\nHeight=100\n\
          [OtherEdit]\n._WndType=WndEdit\n._Parent=Main\nLeft=10\nTop=10\nWidth=150\nHeight=20\n",
        other_hash,
    );
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![other_doc, chat::chat_panel_layout()]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(other_hash));
    assert!(shell.open(chat::CHAT_PANEL_HASH));

    let other_edit = shell
        .screens()
        .iter()
        .find(|s| s.hash == other_hash)
        .and_then(|s| s.tree.find("OtherEdit"))
        .expect("OtherEdit");

    // Focus other screen's edit, then prefill_chat_input must blur it.
    assert!(shell.screens_mut()[0].focus_edit(other_edit, 10));
    assert!(prefill_chat_input(&mut shell, None, 20, "/Alice "));
    assert_eq!(shell.screens()[0].edits().focused(), None);
    assert_eq!(
        shell
            .screens()
            .iter()
            .filter(|s| s.edits().focused().is_some())
            .count(),
        1
    );

    // Re-focus other screen's edit, then append_chat_input_link must blur it.
    assert!(shell.screens_mut()[0].focus_edit(other_edit, 30));
    assert!(append_chat_input_link(
        &mut shell,
        None,
        40,
        "<item=0,0,1>[Sword]</item>",
    ));
    assert_eq!(shell.screens()[0].edits().focused(), None);
    assert_eq!(
        shell
            .screens()
            .iter()
            .filter(|s| s.edits().focused().is_some())
            .count(),
        1
    );
}

#[test]
fn chat_fight_mode_prefix_script_dispatches_pk_packet() {
    use jx2_protocol::C2sPkCommand;
    use jx2_ui::widgets::FixedMetrics;
    use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
    use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;

    let client_path = std::env::var_os("JX2_CLIENT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"));
    if !client_path.is_dir() {
        return;
    }
    let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
    let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
        let archive = PakArchive::open(pak_path).expect("open pak");
        vfs.add_package(archive);
    }
    let vfs = Arc::new(vfs);

    let archives = ["update_c.pak", "ui.pak"]
        .into_iter()
        .filter_map(|name| PakArchive::open(data_dir.join(name)).ok())
        .collect::<Vec<_>>();
    let (legacy_docs, _) = load_legacy_world_layouts(&archives);
    let has_legacy_chat = legacy_docs
        .iter()
        .any(|d| d.hash == chat::LEGACY_CHAT_PANEL_HASH);
    let mut docs = world_item_layouts();
    docs.retain(|d| d.hash != chat::CHAT_PANEL_HASH);
    docs.extend(legacy_docs);

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(chat::LEGACY_CHAT_PANEL_HASH));
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let mut host = ScreenHost::new((800, 600), shell);
    host.attach_world_items(GameSession::new(sim), &vfs, None)
        .expect("attach_world_items");
    if let Some(screen) = host
        .shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == chat::LEGACY_CHAT_PANEL_HASH)
    {
        bind_legacy_world_screen(screen, None);
    }

    let expected_script = format!("{}4", chat::SCRIPT_CHAT_FIGHT_MODE_PREFIX);
    if has_legacy_chat {
        let screen = host
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == chat::LEGACY_CHAT_PANEL_HASH)
            .expect("legacy chat screen");
        let id = screen
            .tree
            .find("BtnFightMode_Death")
            .expect("BtnFightMode_Death widget");
        let script = screen
            .tree
            .widget(id)
            .and_then(|w| w.props.get_text("Script"))
            .map(|s| s.to_string());
        assert_eq!(script.as_deref(), Some(expected_script.as_str()));
    }

    let metrics = FixedMetrics { per_char: 8 };
    for (token, mode) in [
        (expected_script, 4u8),
        (format!("{}5", chat::SCRIPT_CHAT_FIGHT_MODE_PREFIX), 5u8),
    ] {
        let mut result = ShellResult::default();
        result.actions.push(UiAction::RunScript(token.clone()));
        result.scripts.push(token.clone());
        let mut pending_stall = false;
        let mut pending_trade = None;
        let mut pending_inspect = None;
        host.handle_world_ui_scripts(
            &mut result,
            100,
            &metrics,
            &mut pending_stall,
            &mut pending_trade,
            &mut pending_inspect,
        );

        assert!(
            result.actions.is_empty() && result.scripts.is_empty(),
            "ChatFightMode script must be consumed by handle_world_ui_scripts: {:?}",
            result
        );
        let pk_packets: Vec<ClientPacket> = host
            .world_session_mut()
            .expect("world session")
            .drain_outbound_packets()
            .into_iter()
            .filter(|pkt| matches!(pkt, ClientPacket::Pk(_)))
            .collect();
        assert_eq!(
            pk_packets,
            vec![ClientPacket::Pk(C2sPkCommand::switch_mode(mode, 0))],
            "{token} must emit C2S PK switch_mode({mode}, 0)"
        );
    }
}

#[test]
fn draw_list_emits_chat_bubble_primitives_on_nearby_message() {
    use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cSyncWorld};
    use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
    use jx2_protocol::{S2cChatChannel, ServerPacket};
    use jx2_render::RegionCoord;
    use jx2_ui::widgets::FixedMetrics;
    use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
    use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;

    let client_path = std::env::var_os("JX2_CLIENT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"));
    if !client_path.is_dir() {
        return;
    }
    let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
    let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
        let archive = PakArchive::open(pak_path).expect("open pak");
        vfs.add_package(archive);
    }
    let vfs = Arc::new(vfs);

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new((800, 600), shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");

    let mut dispatcher = ProtocolDispatcher::new();
    let mut feed = |h: &mut ScreenHost, pkt: &ServerPacket| {
        let bytes = dispatcher.encode_s2c(pkt).expect("encode").to_vec();
        assert!(h.world_session_mut().unwrap().feed_network_frame(&bytes));
    };

    feed(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 42,
            camp: 2,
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
            map_x: 0,
            map_y: 0,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Hero".to_string(),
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
    feed(
        &mut host,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id: 2002,
            position: PackedNpcPosition {
                mps_x: 32,
                mps_y: 32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: 1,
            kind: NpcKind::Player.to_raw() as u8,
            series: 0,
            equipment: NpcNormalEquipRaw::default(),
            state_flags: 0,
            state_byte: 0,
            stats_3d_41: [0; 5],
            camp: 1,
            command_params: [0; 5],
            aux_flags_57_5d: [0; 7],
            linked_npc_ids: [0; 5],
            master_id: 0,
            tong_banner_raw: 0,
            tong_name_id: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_figure: 0,
            tong_flag: 0,
            mount_aura_byte_c3: 0,
            mount_aura_flag_c4: 0,
            mount_aura_word_c5: 0,
            aux_c7: 0,
            secondary_name: String::new(),
            stall_name: String::new(),
            title: String::new(),
            name: "Lệnh Hồ Xung".to_string(),
        })),
    );
    feed(
        &mut host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Cận".to_string(),
            channel_id: 1,
            cost: 0,
            flag: 0,
        }),
    );
    feed(
        &mut host,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: "Lệnh Hồ Xung".to_string(),
            channel_id: 1,
            message: "Chào mọi người".to_string(),
        }),
    );

    let metrics = FixedMetrics { per_char: 7 };
    let list = host.draw_list(0, &metrics);
    let bubble_quads = list
        .quads()
        .filter(|q| q.widget == CHAT_BUBBLE_DRAW_TAG)
        .count();
    let bubble_texts: Vec<_> = list
        .texts()
        .filter(|t| t.widget == CHAT_BUBBLE_DRAW_TAG)
        .collect();
    assert_eq!(bubble_quads, 5, "1 backdrop + 4 border quads expected");
    assert_eq!(bubble_texts.len(), 1);
    assert_eq!(bubble_texts[0].text.as_ref(), "Chào mọi người");
    assert_eq!(bubble_texts[0].font, 12);
    assert_eq!(bubble_texts[0].color, [255, 255, 255]);
}

#[test]
fn format_cycled_whisper_input_preserves_draft_body_across_switches() {
    assert_eq!(format_cycled_whisper_input("", None, "/Alice "), "/Alice ");
    assert_eq!(
        format_cycled_whisper_input("hello party", None, "/Alice "),
        "/Alice hello party"
    );
    assert_eq!(
        format_cycled_whisper_input("/Alice ", Some("/Alice "), "/Bob "),
        "/Bob "
    );
    assert_eq!(
        format_cycled_whisper_input("/Alice hello", Some("/Alice "), "/Bob "),
        "/Bob hello"
    );
    assert_eq!(
        format_cycled_whisper_input("/Alice hello", None, "/Bob "),
        "/Bob hello"
    );
    assert_eq!(
        format_cycled_whisper_input("/Alice", None, "/Bob "),
        "/Bob "
    );
}

#[test]
fn clear_untouched_cycled_whisper_prefix_only_clears_exact_match() {
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![chat::chat_panel_layout()]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(chat::CHAT_PANEL_HASH));
    let (idx, edit_id) = find_chat_edit(&shell).expect("chat edit");

    let mut chat_ui = chat::ChatUiState {
        last_cycled_whisper_prefix: Some("/Alice ".to_string()),
        ..Default::default()
    };
    shell.screens_mut()[idx].set_edit_text(edit_id, "/Alice ");
    clear_untouched_cycled_whisper_prefix(&mut shell, &mut chat_ui);
    assert_eq!(shell.screens()[idx].edit_value(edit_id), "");
    assert_eq!(chat_ui.last_cycled_whisper_prefix, None);

    chat_ui.last_cycled_whisper_prefix = Some("/Alice ".to_string());
    shell.screens_mut()[idx].set_edit_text(edit_id, "/Alice hello");
    clear_untouched_cycled_whisper_prefix(&mut shell, &mut chat_ui);
    assert_eq!(shell.screens()[idx].edit_value(edit_id), "/Alice hello");
    assert_eq!(chat_ui.last_cycled_whisper_prefix, None);
}

#[test]
fn quickbar_sfx_gates_only_on_quick_bar_triggered() {
    assert!(should_play_quickbar_sfx(
        CombatInputOutcome::QuickBarTriggered(0)
    ));
    assert!(should_play_quickbar_sfx(
        CombatInputOutcome::QuickBarTriggered(7)
    ));
    assert!(!should_play_quickbar_sfx(CombatInputOutcome::None));
    assert!(!should_play_quickbar_sfx(
        CombatInputOutcome::SelectedSkill(1, 1)
    ));
    assert!(!should_play_quickbar_sfx(
        CombatInputOutcome::BoundShortcut {
            slot: 0,
            skill_id: 1,
        }
    ));
    assert!(!should_play_quickbar_sfx(CombatInputOutcome::Moved(true)));
    assert!(!should_play_quickbar_sfx(
        CombatInputOutcome::ScreenRequested(5)
    ));
}

#[test]
fn world_render_inputs_reflects_world_presence_and_attack_state() {
    use jx2_protocol::npc::S2cSyncWorld;
    use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
    use jx2_protocol::ServerPacket;
    use jx2_render::RegionCoord;
    use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
    use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;

    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new((800, 600), shell);
    assert!(!host.is_in_world());
    assert!(host.world_render_inputs().is_none());

    let client_path = std::env::var_os("JX2_CLIENT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"));
    if !client_path.is_dir() {
        return;
    }
    let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
    let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
        let archive = PakArchive::open(pak_path).expect("open pak");
        vfs.add_package(archive);
    }
    let vfs = Arc::new(vfs);

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let session = GameSession::new(sim);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");
    host.set_world_vfs(Arc::clone(&vfs));

    let mut dispatcher = ProtocolDispatcher::new();
    let mut feed = |h: &mut ScreenHost, pkt: &ServerPacket| {
        let bytes = dispatcher.encode_s2c(pkt).expect("encode").to_vec();
        assert!(h.world_session_mut().unwrap().feed_network_frame(&bytes));
    };
    feed(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 2001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 10,
            camp: 2,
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
            map_x: 0,
            map_y: 0,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Tester".to_string(),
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

    assert!(host.is_in_world());
    {
        let inputs = host.world_render_inputs().expect("world_render_inputs");
        assert!(inputs.vfs.is_some());
        assert!(inputs.local_pos_mps.is_some());
        assert!(!inputs.local_attacking);
        assert_eq!(inputs.camera.viewport_width, 800);
        assert_eq!(inputs.camera.viewport_height, 600);
    }

    let local_key = host
        .world_session()
        .unwrap()
        .sim
        .world
        .local_player
        .expect("local player");
    host.world_session_mut()
        .unwrap()
        .sim
        .world
        .get_mut(local_key)
        .unwrap()
        .doing = NpcDoing::Attack;
    assert!(
        host.world_render_inputs()
            .expect("world_render_inputs")
            .local_attacking
    );
}

#[test]
fn game_transport_disconnected_clears_mount_channel_and_hides_gather_progress() {
    use jx2_item::{default_profile_rooms, EquipmentSlot, ItemKey, ROOM_EQUIP};
    use jx2_protocol::item::{ItemGridCoord, S2cItemSync};
    use jx2_protocol::npc::S2cSyncWorld;
    use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
    use jx2_protocol::{ProtocolDispatcher, ServerPacket};
    use jx2_render::RegionCoord;
    use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
    use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;

    let client_path = std::env::var_os("JX2_CLIENT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"));
    if !client_path.is_dir() {
        return;
    }
    let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
    let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
        let archive = PakArchive::open(pak_path).expect("open pak");
        vfs.add_package(archive);
    }
    let vfs = Arc::new(vfs);

    let gather_ini = br"
[Main]
._WndType=WndWindow
Left=280
Top=420
Width=240
Height=40
[ProgressBar]
._Parent=Main
._WndType=WndImage
Left=10
Top=8
Width=200
Height=12
[TxtDiscrib]
._Parent=Main
._WndType=WndWindow
Left=10
Top=22
Width=200
Height=16
";
    let mut docs = world_item_layouts();
    let mut gather_doc = parse_layout(gather_ini, world_huds::LEGACY_GATHER_PROGRESS_HASH);
    world_huds::prepare_legacy_gather_progress_layout(&mut gather_doc);
    docs.push(gather_doc);

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open_full(world_huds::LEGACY_GATHER_PROGRESS_HASH, false, false));
    let gather_screen = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == world_huds::LEGACY_GATHER_PROGRESS_HASH)
        .expect("gather screen");
    world_huds::bind_legacy_gather_progress_widgets(gather_screen);

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let mut session = GameSession::new(sim);
    session
        .configure_items(&vfs, &default_profile_rooms(), &[EquipmentSlot::new(0xa)])
        .expect("configure_items");
    let mut host = ScreenHost::new((800, 600), shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");

    let mut dispatcher = ProtocolDispatcher::new();
    for pkt in [
        ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(3, 3).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
        ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 0x1001,
            sex: u8::from(RoleSex::Male),
            figure: 0,
            level: 10,
            camp: 1,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 10,
            stat_17: 10,
            stat_19: 10,
            stat_1b: 10,
            stat_1d: 10,
            field_1f: 100,
            life: 100,
            field_27: 100,
            mana: 100,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 3 * 512 + 128,
            map_y: 3 * 1024 + 128,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Tester".to_string(),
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
    ] {
        let bytes = dispatcher.encode_s2c(&pkt).expect("encode");
        assert!(host.world_session_mut().unwrap().feed_network_frame(&bytes));
    }

    let horse = {
        let catalog = host.world_session().unwrap().item_catalog().unwrap();
        (1..=100u16)
            .map(|particular| ItemKey {
                genre: 0,
                detail: 105,
                particular,
            })
            .find(|&key| catalog.get(key).is_some())
            .expect("horse item")
    };
    let item_bytes = dispatcher
        .encode_s2c(&ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9001,
            horse.genre,
            horse.detail,
            horse.particular,
            1,
            0,
            ItemGridCoord::new(ROOM_EQUIP, 0, 0xa),
        ))))
        .expect("encode item");
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&item_bytes));

    assert_eq!(host.world_session_mut().unwrap().toggle_mount(), Some(true));
    host.tick(100);
    assert!(host.world_session().unwrap().gather_progress().is_some());

    host.on_game_transport_disconnected("EOF");
    assert_eq!(host.world_session().unwrap().gather_progress(), None);
    host.tick(116);
    let gather_screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == world_huds::LEGACY_GATHER_PROGRESS_HASH)
        .expect("gather screen");
    assert!(gather_screen
        .tree
        .widget(gather_screen.root)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
}

#[test]
fn cast_rejection_surfaces_legacy_system_notice_with_cooldown() {
    use jx2_protocol::npc::{S2cNpcTagValueSync, S2cSyncWorld};
    use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
    use jx2_protocol::{ProtocolDispatcher, ServerPacket};
    use jx2_render::RegionCoord;
    use jx2_ui::widgets::FixedMetrics;
    use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
    use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;

    let client_path = std::env::var_os("JX2_CLIENT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"));
    if !client_path.is_dir() {
        return;
    }
    let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
    let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
        let archive = PakArchive::open(pak_path).expect("open pak");
        vfs.add_package(archive);
    }
    let vfs = Arc::new(vfs);

    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(Vec::new()),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new((800, 600), shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");

    let mut dispatcher = ProtocolDispatcher::new();
    for pkt in [
        ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(3, 3).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
        ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 0x1001,
            sex: u8::from(RoleSex::Male),
            figure: 0,
            level: 10,
            camp: 1,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 10,
            stat_17: 10,
            stat_19: 10,
            stat_1b: 10,
            stat_1d: 10,
            field_1f: 100,
            life: 100,
            field_27: 100,
            mana: 100,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 3 * 512 + 128,
            map_y: 3 * 1024 + 128,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Tester".to_string(),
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
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 0x1001,
            pairs: vec![(0x1e, 0x0008)],
        }),
    ] {
        let bytes = dispatcher.encode_s2c(&pkt).expect("encode");
        assert!(host.world_session_mut().unwrap().feed_network_frame(&bytes));
    }

    let session = host.world_session_mut().unwrap();
    session.sim.world.local_skills.apply_learned_level(1, 1);
    assert!(session.select_skill(1));

    let metrics = FixedMetrics { per_char: 7 };
    let right_click = InputEvent::MouseDown {
        button: MouseButton::Right,
        logical: (400.0, 300.0),
    };
    let _ = host.handle_input(&right_click, 100, &metrics);
    let msgs = host.world_session().unwrap().chat_view().messages;
    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0].text, "Không thể cưỡi ngựa khi sử dụng võ công này!");

    // Same rejection within cooldown window is deduplicated.
    let _ = host.handle_input(&right_click, 200, &metrics);
    assert_eq!(host.world_session().unwrap().chat_view().messages.len(), 1);

    // Different rejection emits immediately; same rejection emits again after cooldown.
    let session = host.world_session_mut().unwrap();
    let local_key = session.sim.world.local_player.unwrap();
    session.sim.world.get_mut(local_key).unwrap().entity_flags |= 0x8;
    let _ = host.handle_input(&right_click, 250, &metrics);
    let msgs = host.world_session().unwrap().chat_view().messages;
    assert_eq!(msgs.len(), 2);
    assert_eq!(msgs[1].text, "Võ công này không thể sử dụng tại đây!");

    let _ = host.handle_input(&right_click, 1250, &metrics);
    assert_eq!(host.world_session().unwrap().chat_view().messages.len(), 3);
}

#[test]
fn parity_fan_out_visits_all_modules_even_when_earlier_returns_true() {
    struct SpyModule {
        return_value: bool,
        calls: usize,
    }
    impl ParityScreenModule for SpyModule {
        fn on_open_ui(&mut self, _event: S2cOpenUiSync, _ctx: &mut ParityModuleCtx<'_>) -> bool {
            self.calls += 1;
            self.return_value
        }
    }

    let client_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
    if !client_path.is_dir() {
        return;
    }
    let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
    let mut vfs = VirtualFileSystem::new(&client_path, jx2_vfs::FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
        let archive = PakArchive::open(pak_path).expect("open pak");
        vfs.add_package(archive);
    }
    let vfs = Arc::new(vfs);
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let mut session = GameSession::new(sim);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(Vec::new()),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    let mut ctx = ParityModuleCtx {
        shell: &mut shell,
        session: &mut session,
        pak_source: None,
        vfs: Some(&vfs),
        audio: None,
        last_cursor: PointI::new(12, 34),
        now_ms: 99,
    };
    assert_eq!(ctx._touch_context_fields().4, PointI::new(12, 34));
    assert!(ctx._touch_context_fields().2);

    let mut spies: [SpyModule; 14] = std::array::from_fn(|idx| SpyModule {
        return_value: idx == 0,
        calls: 0,
    });
    let [s0, s1, s2, s3, s4, s5, s6, s7, s8, s9, s10, s11, s12, s13] = &mut spies;
    let arr: [&mut dyn ParityScreenModule; 14] =
        [s0, s1, s2, s3, s4, s5, s6, s7, s8, s9, s10, s11, s12, s13];
    let sync = S2cOpenUiSync::new(0x0015, 1);
    assert!(ParityHostStates::fan_out_all(arr, |m| {
        m.on_open_ui(sync, &mut ctx)
    }));
    assert!(spies.iter().all(|spy| spy.calls == 1));
}

#[test]
fn draw_login_layers_routes_role_select_img_bg_to_bg_cover_rect() {
    use jx2_protocol::bishop::{BishopRoleEntry, BISHOP_ROLE_ENTRY_SIZE};
    use jx2_ui::widgets::FixedMetrics;

    let login_bg_doc = parse_layout(
        b"[Login3]\n._WndType=WndImage\nLeft=0\nTop=0\nWidth=1024\nHeight=768\n\
          Image=\\UImage\\login3.jpg\n",
        LEGACY_LOGIN_BG_HASH,
    );
    let role_sel_doc = parse_layout(
        b"[SelRole]\n._WndType=WndWindow\nLeft=224\nTop=166\nWidth=800\nHeight=1024\n\
          Image=\\UImage\\frame.spr\n\
          [ImgBg]\n._WndType=WndImage\nLeft=0\nTop=0\nWidth=1280\nHeight=800\n\
          ImageWidth=1280\nImageHeight=800\n",
        LEGACY_ROLE_SELECT_HASH,
    );

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![login_bg_doc, role_sel_doc]),
        (1024, 768),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open_full(LEGACY_LOGIN_BG_HASH, false, false));
    assert!(shell.open_full(LEGACY_ROLE_SELECT_HASH, false, false));
    for screen in shell.screens_mut() {
        bind_legacy_screen_widgets(screen);
    }

    let mut role_select = RoleSelectScreen::new();
    let mut raw = [0u8; BISHOP_ROLE_ENTRY_SIZE];
    raw[..4].copy_from_slice(b"Hero");
    raw[0x22] = 5;
    role_select.set_roles(vec![BishopRoleEntry {
        name: *b"Hero\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
        raw,
    }]);
    let img_bg_id;
    {
        let role_screen = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_ROLE_SELECT_HASH)
            .expect("role_screen");
        role_select.sync_widgets(role_screen);
        img_bg_id = role_screen.tree.find("ImgBg").expect("ImgBg");
    }

    let mut host = ScreenHost::new((1024, 768), shell);
    let metrics = FixedMetrics { per_char: 8 };
    let (bg, fg) = host.draw_login_layers(0, &metrics);

    let bg_img_quads: Vec<_> = bg.quads().filter(|q| q.widget == img_bg_id).collect();
    assert_eq!(bg_img_quads.len(), 1);
    assert_eq!(bg_img_quads[0].dst, RectI::new(-102, 0, 1229, 768));
    assert_eq!(bg_img_quads[0].scissor, RectI::new(0, 0, 1024, 768));
    assert!(bg_img_quads[0].stretch);
    assert_eq!(fg.quads().filter(|q| q.widget == img_bg_id).count(), 0);

    {
        let role_screen = host
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_ROLE_SELECT_HASH)
            .expect("role_screen");
        if let Some(root) = role_screen.tree.widget_mut(role_screen.root) {
            root.flags.set(WidgetFlags::HIDDEN, true);
        }
    }
    let (bg_hidden, fg_hidden) = host.draw_login_layers(0, &metrics);
    assert_eq!(
        bg_hidden.quads().filter(|q| q.widget == img_bg_id).count(),
        0
    );
    assert_eq!(
        fg_hidden.quads().filter(|q| q.widget == img_bg_id).count(),
        0
    );
}

#[test]
fn login_realm_paging_and_mini_keyboard() {
    use jx2_ui::widgets::FixedMetrics;
    let addr: std::net::SocketAddr = "127.0.0.1:5622".parse().unwrap();
    let realms: Vec<RealmEntry> = (0..6)
        .map(|i| RealmEntry {
            id: format!("r{i}"),
            name: format!("Realm {i}"),
            addr: addr.into(),
        })
        .collect();
    let mut host =
        ScreenHost::with_login_catalog((800, 600), RealmCatalog::from_flat(realms), None)
            .expect("host");
    let sel_doc = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n\
          [ServerList]\n._WndType=WndList\n._Parent=Main\nLeft=10\nTop=10\nWidth=200\nHeight=60\nFont=12\n\
          [BtnNextPage]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=10\nTop=80\nWidth=80\nHeight=24\n",
        LEGACY_REALM_SELECT_HASH,
    );
    let login_doc = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n\
          [Password]\n._WndType=WndEdit\n._Parent=Main\nLeft=10\nTop=10\nWidth=160\nHeight=24\nMaxLen=32\n",
        LEGACY_LOGIN_HASH,
    );
    host.shell.loader_mut().upsert(sel_doc);
    host.shell.loader_mut().upsert(login_doc);
    assert!(host.shell.open(LEGACY_REALM_SELECT_HASH));
    let screen = host
        .shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_REALM_SELECT_HASH)
        .unwrap();
    bind_legacy_screen_widgets(screen);
    let page_size = server_list_page_size(screen);
    assert!(page_size > 1);
    let metrics = FixedMetrics { per_char: 8 };
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (50.0, 92.0),
        },
        10,
        &metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (50.0, 92.0),
        },
        11,
        &metrics,
    );
    assert_eq!(
        host.login
            .as_ref()
            .unwrap()
            .screen
            .selected_realm()
            .unwrap()
            .id,
        format!("r{page_size}")
    );
    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::ArrowDown,
            is_repeat: false,
        },
        20,
        &metrics,
    );
    assert_eq!(
        host.login
            .as_ref()
            .unwrap()
            .screen
            .selected_realm()
            .unwrap()
            .id,
        format!("r{}", (page_size + 1) % 6)
    );

    assert!(host.shell.open(LEGACY_LOGIN_HASH));
    let login_s = host
        .shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_LOGIN_HASH)
        .unwrap();
    bind_legacy_screen_widgets(login_s);
    host.login.as_mut().unwrap().screen.toggle_mini_keyboard();
    let k1 = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (270.0, 440.0),
        },
        30,
        &metrics,
    );
    assert!(k1.consumed);
    let pw = host
        .shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_LOGIN_HASH)
        .and_then(|s| s.tree.find("Password").map(|id| s.edit_value(id)))
        .unwrap();
    assert_eq!(pw, "1");
    let kx = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (531.0, 527.0),
        },
        40,
        &metrics,
    );
    assert!(kx.consumed && !host.login.as_ref().unwrap().screen.is_mini_keyboard_open());
}

#[test]
fn role_select_transfer_hover_and_create_params() {
    use jx2_protocol::bishop::{BishopRoleEntry, BISHOP_ROLE_ENTRY_SIZE};
    use jx2_ui::widgets::FixedMetrics;
    let mut host =
        ScreenHost::with_login_catalog((800, 600), RealmCatalog::default(), None).expect("host");
    let rs_doc = parse_layout(
        b"[SelRole]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n\
          [Player0]\n._WndType=WndButton\n._Parent=SelRole\nLeft=20\nTop=20\nWidth=100\nHeight=40\n\
          [ImgHover]\n._WndType=WndImage\n._Parent=SelRole\nLeft=0\nTop=0\nWidth=10\nHeight=10\n\
          [Transfer]\n._WndType=WndButton\n._Parent=SelRole\nLeft=20\nTop=80\nWidth=80\nHeight=24\n",
        LEGACY_ROLE_SELECT_HASH,
    );
    host.shell.loader_mut().upsert(rs_doc);
    assert!(host.shell.open(LEGACY_ROLE_SELECT_HASH));
    let mut raw = [0u8; BISHOP_ROLE_ENTRY_SIZE];
    raw[..4].copy_from_slice(b"Hero");
    let login = host.login.as_mut().unwrap();
    login.role_select.set_roles(vec![BishopRoleEntry {
        name: *b"Hero\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
        raw,
    }]);
    let screen = host
        .shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_ROLE_SELECT_HASH)
        .unwrap();
    bind_legacy_screen_widgets(screen);
    login.role_select.sync_widgets(screen);
    let metrics = FixedMetrics { per_char: 8 };
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            physical: (60.0, 40.0),
            logical: (60.0, 40.0),
        },
        10,
        &metrics,
    );
    let rs = host
        .shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_ROLE_SELECT_HASH)
        .unwrap();
    let p0 = rs
        .tree
        .widget(rs.tree.find("Player0").unwrap())
        .unwrap()
        .local;
    let hov = rs.tree.widget(rs.tree.find("ImgHover").unwrap()).unwrap();
    assert!(!hov.flags.contains(WidgetFlags::HIDDEN) && hov.local == p0);
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (60.0, 92.0),
        },
        20,
        &metrics,
    );
    let res = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (60.0, 92.0),
        },
        21,
        &metrics,
    );
    assert!(res.consumed && res.scripts.is_empty());
    assert_eq!(
        host.login.as_ref().unwrap().role_select.status(),
        "ROLE TRANSFER NOT AVAILABLE"
    );
}

#[test]
fn connect_info_account_action() {
    use jx2_ui::widgets::FixedMetrics;
    let mut modal = ConnectInfoModal::default();
    modal.show_account_action("locked", "https://example.invalid/unlock");
    assert_eq!(modal.active_message(), "locked");
    assert!(
        matches!(modal.stage(), ConnectInfoStage::AccountAction { url, .. } if url == "https://example.invalid/unlock")
    );

    let mut host =
        ScreenHost::with_login_catalog((800, 600), RealmCatalog::default(), None).expect("host");
    let ci_doc = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=400\nHeight=200\n\
          [ContinueBtn]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=80\nHeight=24\n\
          [BtnActive]\n._WndType=WndButton\n._Parent=Main\nLeft=100\nTop=10\nWidth=80\nHeight=24\n\
          [BtnUnlock]\n._WndType=WndButton\n._Parent=Main\nLeft=190\nTop=10\nWidth=80\nHeight=24\n\
          [WebBtn]\n._WndType=WndButton\n._Parent=Main\nLeft=280\nTop=10\nWidth=80\nHeight=24\n",
        LEGACY_CONNECT_INFO_HASH,
    );
    let login_doc = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n",
        LEGACY_LOGIN_HASH,
    );
    host.shell.loader_mut().upsert(ci_doc);
    host.shell.loader_mut().upsert(login_doc);
    let metrics = FixedMetrics { per_char: 8 };
    let click = |h: &mut ScreenHost, x: f32, t: u32| -> ShellResult {
        let _ = h.handle_input(
            &InputEvent::MouseDown {
                button: MouseButton::Left,
                logical: (x, 22.0),
            },
            t,
            &metrics,
        );
        h.handle_input(
            &InputEvent::MouseUp {
                button: MouseButton::Left,
                logical: (x, 22.0),
            },
            t + 1,
            &metrics,
        )
    };
    for code in [Some(0x0a), Some(0x0b)] {
        handle_bishop_auth_failed(&mut host.shell, host.login.as_mut().unwrap(), "lock", code);
        assert!(matches!(
            host.login.as_ref().unwrap().connect_info.stage(),
            ConnectInfoStage::AccountAction { .. }
        ));
    }
    handle_bishop_auth_failed(
        &mut host.shell,
        host.login.as_mut().unwrap(),
        "err",
        Some(0x03),
    );
    assert!(matches!(
        host.login.as_ref().unwrap().connect_info.stage(),
        ConnectInfoStage::Error { .. }
    ));

    assert!(open_connect_info_account_action(
        &mut host.shell,
        host.login.as_mut().unwrap(),
        "act",
        ""
    )
    .is_some());
    let r_cont = click(&mut host, 50.0, 10);
    assert!(r_cont.consumed && r_cont.closed == Some(LEGACY_CONNECT_INFO_HASH));
    assert!(open_connect_info_account_action(
        &mut host.shell,
        host.login.as_mut().unwrap(),
        "act",
        ""
    )
    .is_some());
    let r_empty = click(&mut host, 140.0, 20);
    assert!(r_empty.consumed && r_empty.closed == Some(LEGACY_CONNECT_INFO_HASH));
    assert!(open_connect_info_account_action(
        &mut host.shell,
        host.login.as_mut().unwrap(),
        "act",
        "https://example.invalid/unlock"
    )
    .is_some());
    for (x, t) in [(230.0, 30), (320.0, 40)] {
        let r = click(&mut host, x, t);
        assert!(r.consumed && r.closed.is_none());
        assert!(host
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_CONNECT_INFO_HASH));
    }
}

fn input_host() -> ScreenHost {
    use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
    use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;

    let mut docs = world_item_layouts();
    docs.push(parse_layout(
        b"[wndMain]\n._WndType=WndWindow\nLeft=400\nTop=160\nWidth=200\nHeight=180\n\
          [MapRect]\n._WndType=WndWindow\n._Parent=wndMain\nLeft=4\nTop=41\nWidth=180\nHeight=127\n",
        crate::world_map::LEGACY_REGIONAL_MAP_HASH,
    ));
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new((800, 600), shell);
    let client_path = std::env::var_os("JX2_CLIENT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"));
    let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
    let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
        let archive = PakArchive::open(pak_path).expect("open pak");
        vfs.add_package(archive);
    }
    let vfs = Arc::new(vfs);

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let session = GameSession::new(sim);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");
    host
}

fn input_key(host: &mut ScreenHost, code: KeyCode, now_ms: u32) -> ShellResult {
    host.handle_input(
        &InputEvent::KeyDown {
            code,
            is_repeat: false,
        },
        now_ms,
        &jx2_ui::widgets::FixedMetrics { per_char: 8 },
    )
}

#[test]
fn initial_topmost_hit_screen_hash_blocks_click_through_after_close() {
    let mut host = input_host();
    let metrics = jx2_ui::widgets::FixedMetrics { per_char: 8 };
    let sim = &mut host.world_session_mut().unwrap().sim;
    sim.world
        .recenter_region_window(jx2_render::RegionCoord::new(3, 3));
    let player = sim
        .world
        .spawn_from_setting_idx(900, (1 << 16) | 1, Some((1800, 3400)))
        .unwrap();
    assert!(sim.world.bind_local_player_counterpart(player, 900));
    assert!(host.shell.open(crate::world_map::LEGACY_REGIONAL_MAP_HASH));
    // Use a non-modal layer so the modal gate cannot mask a missing initial hit check.
    assert!(host.shell.open(F4_SORT_CONFIRM_MODAL_HASH));
    let logical = (470., 255.);
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (470., 255.),
            logical,
        },
        1,
        &metrics,
    );
    let click = InputEvent::MouseDown {
        button: MouseButton::Left,
        logical,
    };
    let world = host.world.as_mut().unwrap();
    world.map.cached_radar_meta.take();
    let _ = world.sim.session.drain_outbound_packets();
    let result = host.handle_input(&click, 2, &metrics);
    assert_eq!(result.closed, Some(F4_SORT_CONFIRM_MODAL_HASH));
    assert!(result.consumed);
    let world = host.world.as_mut().unwrap();
    assert!(!world.viewport.left_world_move_held);
    assert!(world.sim.session.drain_outbound_packets().is_empty());
    assert!(world.map.cached_radar_meta.borrow().is_none());
    // An uncovered regional map click resolves radar metadata even without a loaded map.
    host.handle_input(&click, 3, &metrics);
    assert!(host
        .world
        .as_ref()
        .unwrap()
        .map
        .cached_radar_meta
        .borrow()
        .is_some());
    assert!(close_screen_by_hash(
        &mut host.shell,
        crate::world_map::LEGACY_REGIONAL_MAP_HASH
    ));
    host.handle_input(&click, 4, &metrics);
    assert!(host.world.as_ref().unwrap().viewport.left_world_move_held);
}

#[test]
fn ime_preedit_snapshot_prevents_submit_or_close() {
    use jx2_protocol::{
        C2sCommonInputString, C2sExtendChat, ProtocolDispatcher, S2cChatChannel,
        S2cCommonInputPrompt, ServerPacket,
    };

    let mut host = input_host();
    let mut dispatcher = ProtocolDispatcher::new();
    for (index, hash) in [
        chat::CHAT_PANEL_HASH,
        item_protection::F4_LOCK_OP_EXT_MODAL_HASH,
        npc_dialog_panel::GET_STRING_HASH,
    ]
    .into_iter()
    .enumerate()
    {
        let now = 2000 + index as u32 * 10;
        let world = host.world.as_mut().unwrap();
        let edit = if hash == chat::CHAT_PANEL_HASH {
            host.game_transport = GameServerTransport::connected_for_test();
            let channel = ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
                channel_name: "Nearby".into(),
                channel_id: 1,
                cost: 0,
                flag: 0,
            });
            assert!(world
                .sim
                .session
                .feed_network_frame(&dispatcher.encode_s2c(&channel).unwrap()));
            world.social.chat_ui.push_recall("older".into());
            assert!(host.shell.open_full(hash, false, false));
            assert!(prefill_chat_input(&mut host.shell, None, now, "draft"));
            find_chat_edit(&host.shell).unwrap().1
        } else if hash == item_protection::F4_LOCK_OP_EXT_MODAL_HASH {
            assert!(item_protection::open_item_lock_op_modal(
                &mut host.shell,
                &mut world.economy.lock_op_ext_ui,
                item_protection::ItemLockOpAction::ConfirmPerItemUnlock,
                now
            ));
            item_protection::lock_op_ext_modal_edit_ids(&host.shell)[1].unwrap()
        } else {
            let prompt = ServerPacket::CommonInputPrompt(Box::new(S2cCommonInputPrompt::new(
                0,
                42,
                "Enter Name",
                1,
                16,
            )));
            assert!(world
                .sim
                .session
                .feed_network_frame(&dispatcher.encode_s2c(&prompt).unwrap()));
            assert!(host.shell.open_modal(hash));
            let id = npc_dialog_panel::get_string_edit_id(&host.shell).unwrap().1;
            assert!(host
                .shell
                .screens_mut()
                .last_mut()
                .unwrap()
                .focus_edit(id, now));
            id
        };
        let draft = if hash == item_protection::F4_LOCK_OP_EXT_MODAL_HASH {
            "123456"
        } else {
            "draft"
        };
        if hash != chat::CHAT_PANEL_HASH {
            host.shell
                .screens_mut()
                .last_mut()
                .unwrap()
                .set_edit_text(edit, draft);
        }
        let _ = world.sim.session.drain_outbound_packets();
        host.handle_input(
            &InputEvent::ImePreedit("ni".into(), Some((2, 2))),
            now + 1,
            &jx2_ui::widgets::FixedMetrics { per_char: 8 },
        );
        if hash == chat::CHAT_PANEL_HASH {
            assert!(host.shell.has_active_ime_preedit());
            input_key(&mut host, KeyCode::ArrowUp, now + 2);
            assert_eq!(
                host.shell.screens().last().unwrap().edit_value(edit),
                "draft"
            );
        }
        for (time, code) in [(now + 3, KeyCode::Enter), (now + 4, KeyCode::Escape)] {
            assert!(host.shell.has_active_ime_preedit());
            let result = input_key(&mut host, code, time);
            let session = &mut host.world.as_mut().unwrap().sim.session;
            assert!(session.drain_outbound_packets().is_empty());
            if hash == npc_dialog_panel::GET_STRING_HASH {
                assert!(session.common_input_view().is_some());
            }
            assert!(result.consumed);
            assert_eq!(result.closed, None);
            assert_eq!(result.opened, None);
            let screen = host.shell.screens().last().unwrap();
            assert_eq!(screen.hash, hash);
            assert_eq!(screen.edits().focused(), Some(edit));
            assert_eq!(screen.edit_value(edit), draft);
            assert!(!result
                .actions
                .iter()
                .any(|a| matches!(a, UiAction::TextCommitted { .. })));
        }
        assert!(!host.shell.has_active_ime_preedit());
        assert!(input_key(&mut host, KeyCode::Enter, now + 5).consumed);
        let session = &mut host.world.as_mut().unwrap().sim.session;
        let packets = session.drain_outbound_packets();
        if hash == chat::CHAT_PANEL_HASH {
            assert!(
                matches!(packets.as_slice(), [ClientPacket::ExtendChat(C2sExtendChat::ChannelSay { message, .. })] if message == "draft")
            );
            let screen = host.shell.screens().last().unwrap();
            assert_eq!(screen.edit_value(edit), "");
            assert_eq!(screen.edits().focused(), None);
            assert!(close_screen_by_hash(&mut host.shell, hash));
            host.game_transport.disconnect();
        } else if hash == item_protection::F4_LOCK_OP_EXT_MODAL_HASH {
            assert!(matches!(packets.as_slice(), [ClientPacket::ItemLockOp(_)]));
        } else {
            assert_eq!(
                packets,
                vec![ClientPacket::CommonInputString(C2sCommonInputString::new(
                    42, draft
                ))]
            );
            assert!(session.common_input_view().is_none());
        }
        assert!(!host.shell.screens().iter().any(|s| s.hash == hash));
    }
}

#[test]
fn escape_prioritizes_transient_then_shell_then_panel_below_hud_then_system() {
    let mut host = input_host();
    assert!(host.shell.open(F3_EQUIPMENT_HASH));
    assert!(host.shell.open_full(chat::CHAT_PANEL_HASH, false, false));
    assert!(host.shell.open(F4_INVENTORY_HASH));
    host.world.as_mut().unwrap().social.chat_ui.action_menu_open = true;
    let transient = input_key(&mut host, KeyCode::Escape, 1);
    assert!(transient.consumed);
    assert!(!host.world.as_ref().unwrap().social.chat_ui.action_menu_open);
    assert_eq!(transient.closed, None);
    assert_eq!(
        input_key(&mut host, KeyCode::Escape, 2).closed,
        Some(F4_INVENTORY_HASH)
    );
    assert_eq!(
        host.shell.screens().last().unwrap().hash,
        chat::CHAT_PANEL_HASH
    );
    assert_eq!(
        input_key(&mut host, KeyCode::Escape, 3).closed,
        Some(F3_EQUIPMENT_HASH)
    );
    assert_eq!(
        host.shell.screens().last().unwrap().hash,
        chat::CHAT_PANEL_HASH
    );
    assert_eq!(
        input_key(&mut host, KeyCode::Escape, 4).opened,
        Some(SYSTEM_MENU_HASH)
    );
}
