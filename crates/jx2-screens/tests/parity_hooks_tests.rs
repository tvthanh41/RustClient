use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use jx2_app::automation::MIN_POTION_COOLDOWN_MS;
use jx2_app::{
    GameSession, GameSessionParityExt, ParityS2cEvent, PendingSkillUiCommand, SystemMessageEvent,
};
use jx2_item::{default_profile_rooms, EquipmentSlot, ItemKey, ROOM_BAG};
use jx2_protocol::item::ItemGridCoord;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sActCdkGetAward, C2sActiveCode, C2sBaGuaSuit, C2sCatchLifeSkill, C2sCleanEnhance2Room,
    C2sCollectionOper, C2sComposeSilingMountBegin, C2sComposeSilingMountCancel, C2sCountDownChoice,
    C2sDisassembleLeftPearl, C2sGestConventionOperation, C2sGestConventionRankOp, C2sIdentifyItem,
    C2sIdentifyLeftPearl, C2sInteractiveApply, C2sInteractiveClean, C2sInteractiveReply,
    C2sItemBeset, C2sItemCompose, C2sItemEnhance2, C2sLingShiCompose, C2sMailOperation,
    C2sMasterPrentice, C2sNotifyEnvelope, C2sOnNotifyString, C2sPkCommand, C2sPlayerSelectResult,
    C2sQuenchLeftPearl, C2sRandomTaskCallBack, C2sStoneEpurate, C2sStuffEpurate,
    C2sSwordCollectorClean, C2sSwordCollectorUpgrade, C2sViewEquip, ClientPacket,
    ProtocolDispatcher, S2cAntiAddictionSync, S2cAttributeSetSync, S2cGTaskNotify, S2cItemSync,
    S2cNotifyBig, S2cNpcBattleStateSync, S2cOpenUiSync, S2cPlayerFactionSync,
    S2cPlayerSaveBlobSync, S2cPlayerShowChat, S2cServerGateMessageSync, S2cSubsystemDataSync,
    S2cSyncWorld, S2cSystemMessageParam, S2cTongBaseRefresh, S2cUiNoticeSync, ServerPacket,
};
use jx2_render::RegionCoord;
use jx2_screens::host::{ScreenHost, LEGACY_MINIMAP_HASH};
use jx2_screens::script_bridge::{
    classify_open_target, classify_switch_target, init_world_shortcuts,
    try_handle_slash_or_auto_command, OpenTarget, SlashCommandOutcome, SwitchTarget,
};
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::FixedMetrics;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem, MAGIC_PACK, PAK_HEADER_SIZE};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use winit::event::ElementState;
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const LOCAL_PLAYER_ID: u32 = 1001;
const VIEWPORT: (u32, u32) = (800, 600);

const TEST_MINIMAP_LAYOUT: &[u8] = b"\
[wndMain]\r\n\
._WndType=WndWindow\r\n\
Left=649\r\n\
Top=0\r\n\
Width=150\r\n\
Height=170\r\n\
\r\n\
[txtSceneName]\r\n\
._WndType=WndText\r\n\
._Parent=wndMain\r\n\
Left=35\r\n\
Top=25\r\n\
Width=110\r\n\
Height=8\r\n\
$Text=\r\n\
\r\n\
[txtScenePos]\r\n\
._WndType=WndText\r\n\
._Parent=wndMain\r\n\
Left=39\r\n\
Top=41\r\n\
Width=56\r\n\
Height=8\r\n\
$Text=\r\n\
\r\n\
[txtFlagPos]\r\n\
._WndType=WndText\r\n\
._Parent=wndMain\r\n\
Left=39\r\n\
Top=156\r\n\
Width=56\r\n\
Height=8\r\n\
$Text=\r\n\
\r\n\
[txtTime]\r\n\
._WndType=WndText\r\n\
._Parent=wndMain\r\n\
Left=132\r\n\
Top=60\r\n\
Width=12\r\n\
Height=14\r\n\
$Text=\r\n";

fn real_vfs() -> Arc<VirtualFileSystem> {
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

fn patch_archive(hash: u32, payload: &[u8]) -> PakArchive {
    let data_offset = PAK_HEADER_SIZE as u32;
    let size = payload.len() as u32;
    let mut pak = Vec::new();
    for value in [MAGIC_PACK, 1, data_offset + size, data_offset] {
        pak.extend(value.to_le_bytes());
    }
    pak.resize(PAK_HEADER_SIZE, 0);
    pak.extend(payload);
    for value in [hash, data_offset, size, size] {
        pak.extend(value.to_le_bytes());
    }
    PakArchive::from_bytes(pak).unwrap()
}

fn feed_s2c(session: &mut GameSession, packet: &ServerPacket) -> bool {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    session.feed_network_frame(&bytes)
}

fn setup_session(mana: u32, max_mana: u32) -> GameSession {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);
    let rooms = default_profile_rooms();
    let slots = vec![EquipmentSlot::new(0)];
    session
        .configure_items(&vfs, &rooms, &slots)
        .expect("configure_items should succeed");

    let region = RegionCoord::new(67, 77);
    assert!(feed_s2c(
        &mut session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 200,
            region_id: region.region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    ));
    assert!(feed_s2c(
        &mut session,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_PLAYER_ID,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 30,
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
            field_27: max_mana,
            mana,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: region.rx * 512 + 256,
            map_y: region.ry * 1024 + 512,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "ParityTester".to_owned(),
            secondary_name: String::new(),
            feature_flags: 0,
            anti_addiction: AntiAddictionState::default(),
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            player_word_ee: 0,
            stat_f9: 0,
            stat_fd: 0,
            tong_name_id: 0,
        })),
    ));
    let _ = session.drain_outbound_packets();
    session
}

fn read_minimap_time_text(host: &ScreenHost) -> String {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_MINIMAP_HASH)
        .expect("minimap open");
    let id = screen.tree.find("txtTime").expect("txtTime widget");
    screen
        .tree
        .widget(id)
        .unwrap()
        .props
        .get_text("$Text")
        .map(|s| s.into_owned())
        .unwrap_or_default()
}

#[test]
fn s2c_0x60_and_0x20_update_server_clock_and_minimap_shichen() {
    let mut session = setup_session(100, 100);
    assert_eq!(session.server_frame(), None);
    assert_eq!(session.server_tick(), None);

    assert!(feed_s2c(
        &mut session,
        &ServerPacket::SyncTime {
            client_tick: 1234,
            server_tick: 5678,
        },
    ));
    assert_eq!(session.last_sync_time_tick(), Some(1234));
    assert_eq!(session.server_tick(), Some(5678));

    assert!(feed_s2c(
        &mut session,
        &ServerPacket::SyncFrame { frame: 12_000 },
    ));
    assert_eq!(session.server_frame(), Some(12_000));

    let vfs = real_vfs();
    let source = Rc::new(RefCell::new(PakSpriteSource::from_archives(vec![(
        "override",
        patch_archive(LEGACY_MINIMAP_HASH, TEST_MINIMAP_LAYOUT),
    )])));
    let mut host = ScreenHost::with_archived_layout(VIEWPORT, source, LEGACY_MINIMAP_HASH)
        .expect("minimap layout host");
    host.set_world_vfs(Arc::clone(&vfs));
    host.attach_world_items(session, &vfs, None)
        .expect("attach world items");

    // Frame 12_000 = 120 in-game minutes = index 1 ("Sửu"), overriding sim_elapsed_ms = 0 ("Tý").
    host.tick(16);
    assert_eq!(read_minimap_time_text(&host), "Sửu");

    // Frame 36_000 = 360 in-game minutes = index 3 ("Mão").
    assert!(feed_s2c(
        host.world_session_mut().expect("session"),
        &ServerPacket::SyncFrame { frame: 36_000 },
    ));
    host.tick(32);
    assert_eq!(read_minimap_time_text(&host), "Mão");
}

#[test]
fn s2c_0x66_system_message_param_formats_and_queues_event() {
    let mut session = setup_session(100, 100);
    assert!(feed_s2c(
        &mut session,
        &ServerPacket::SystemMessageParam(S2cSystemMessageParam {
            param: 42,
            text: "<color=Green>Stage %d cleared</color>".to_owned(),
        }),
    ));
    assert!(feed_s2c(
        &mut session,
        &ServerPacket::SystemMessageParam(S2cSystemMessageParam {
            param: 7,
            text: "Plain notice".to_owned(),
        }),
    ));

    let events = session.drain_system_message_events();
    assert_eq!(
        events,
        vec![
            SystemMessageEvent {
                param: 42,
                text: "Stage 42 cleared".to_owned(),
            },
            SystemMessageEvent {
                param: 7,
                text: "Plain notice".to_owned(),
            },
        ]
    );
    assert!(session.drain_system_message_events().is_empty());

    let chat_texts: Vec<String> = session
        .chat_view()
        .messages
        .iter()
        .map(|m| m.text.clone())
        .collect();
    assert!(chat_texts.iter().any(|t| t == "Stage 42 cleared"));
    assert!(chat_texts.iter().any(|t| t == "Plain notice"));
}

#[test]
fn s2c_open_ui_sync_routes_generic_ui_id_and_preserves_skill_and_stall() {
    let mut session = setup_session(100, 100);

    let skill_open = S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_SKILL, 2);
    let custom_ui = S2cOpenUiSync::new(0x0015, 0x0003);
    assert!(feed_s2c(
        &mut session,
        &ServerPacket::OpenUiSync(skill_open)
    ));
    assert!(feed_s2c(&mut session, &ServerPacket::OpenUiSync(custom_ui)));

    assert_eq!(
        session.take_pending_skill_ui_sync(),
        Some(PendingSkillUiCommand::Open { learn_mode: true })
    );
    assert_eq!(session.drain_open_ui_events(), vec![skill_open, custom_ui]);
    assert!(session.drain_open_ui_events().is_empty());
}

#[test]
fn parity_s2c_events_route_all_stage1_opcodes_cleanly() {
    let mut session = setup_session(100, 100);

    let packets = vec![
        ServerPacket::PlayerFactionSync(S2cPlayerFactionSync::new(3)),
        ServerPacket::NpcBattleStateSync(S2cNpcBattleStateSync::new(777, 1)),
        ServerPacket::NotifyBig(S2cNotifyBig {
            data_16: [0xAB; 16],
            param1: 11,
            param2: 22,
            reserved_17: [0, 0],
        }),
        ServerPacket::AttributeSetSync(S2cAttributeSetSync::new(LOCAL_PLAYER_ID, 99, -5)),
        ServerPacket::TongBaseRefresh(S2cTongBaseRefresh),
        ServerPacket::ServerGateMessageSync(Box::new(S2cServerGateMessageSync::Sub1 {
            value: 4,
            tail: Vec::new(),
        })),
        ServerPacket::AntiAddictionSync(S2cAntiAddictionSync::new(2, 180, 0)),
        ServerPacket::PlayerSaveBlobSync(Box::new(S2cPlayerSaveBlobSync::new(1, 3, [0x5A; 1024]))),
        ServerPacket::SubsystemDataSync(Box::new(S2cSubsystemDataSync {
            subsystem_id: 6,
            entry_count: 1,
            entries: vec![[0x3C; 68]],
            tail: Vec::new(),
        })),
        ServerPacket::UiNoticeSync(S2cUiNoticeSync {
            text: "Notice banner".to_owned(),
            param1: 10,
            param2: 20,
        }),
        ServerPacket::GTaskNotify(S2cGTaskNotify {
            param_a: 2,
            param_b: 1,
            param_c: 901,
            param_d: 5,
        }),
    ];

    for pkt in &packets {
        assert!(feed_s2c(&mut session, pkt), "packet must route: {pkt:?}");
    }

    let events = session.drain_parity_s2c_events();
    assert_eq!(events.len(), 11);
    assert!(matches!(events[0], ParityS2cEvent::PlayerFactionSync(p) if p.faction == 3));
    assert!(matches!(events[1], ParityS2cEvent::NpcBattleStateSync(p) if p.npc_id == 777));
    assert!(matches!(events[2], ParityS2cEvent::NotifyBig(p) if p.param1 == 11));
    assert!(matches!(events[3], ParityS2cEvent::AttributeSetSync(p) if p.value == -5));
    assert!(matches!(events[4], ParityS2cEvent::TongBaseRefresh(_)));
    assert!(matches!(
        events[5],
        ParityS2cEvent::ServerGateMessageSync(S2cServerGateMessageSync::Sub1 { value: 4, .. })
    ));
    assert!(matches!(events[6], ParityS2cEvent::AntiAddictionSync(p) if p.value_lo == 180));
    assert!(matches!(events[7], ParityS2cEvent::PlayerSaveBlobSync(ref p) if p.data_len == 3));
    assert!(matches!(events[8], ParityS2cEvent::SubsystemDataSync(ref p) if p.subsystem_id == 6));
    assert!(matches!(events[9], ParityS2cEvent::UiNoticeSync(ref p) if p.param1 == 10));
    assert!(matches!(events[10], ParityS2cEvent::GTaskNotify(p) if p.param_c == 901));
    assert!(session.drain_parity_s2c_events().is_empty());
}

#[test]
fn game_session_parity_ext_queues_stage1_and_orphaned_c2s_packets() {
    let mut session = setup_session(100, 100);

    session.send_item_beset(C2sItemBeset {
        param1: 1,
        param2: 2,
        param3: 3,
        param4: 4,
    });
    session.send_identify_item(C2sIdentifyItem { item_id: 2 });
    session.send_item_compose(C2sItemCompose {
        param_lo: 1,
        param_hi: 2,
    });
    session.send_item_enhance2(C2sItemEnhance2 { param: 3 });
    session.send_clean_enhance2_room(C2sCleanEnhance2Room {
        param1: 1,
        param2: 2,
    });
    session.send_stone_epurate(C2sStoneEpurate {
        param1: 1,
        param2: 2,
        param3: 3,
    });
    session.send_stuff_epurate(C2sStuffEpurate {
        param1: 1,
        param2: 2,
        param3: 3,
    });
    session.send_view_equip(C2sViewEquip { target_npc_id: 888 });
    session.send_interactive_apply(C2sInteractiveApply {
        kind: 1,
        target_id: 888,
    });
    session.send_interactive_reply(C2sInteractiveReply {
        reply: 1,
        target_id: 888,
    });
    session.send_interactive_clean(C2sInteractiveClean);
    session.send_ling_shi_compose(C2sLingShiCompose { item_ids: [0; 10] });
    session.send_count_down_choice(C2sCountDownChoice {
        choice: 1,
        param: 0,
    });
    session.send_ba_gua_suit(C2sBaGuaSuit::Sub1 { padding: [0; 64] });
    session.send_sword_collector_upgrade(C2sSwordCollectorUpgrade);
    session.send_sword_collector_clean(C2sSwordCollectorClean);
    session.send_gest_convention_operation(C2sGestConventionOperation { op: 1, param: 2 });
    session.send_gest_convention_rank_op(C2sGestConventionRankOp {
        op: 1,
        param1: 2,
        param2: 3,
        param3: 4,
    });
    session.send_compose_siling_mount_begin(C2sComposeSilingMountBegin);
    session.send_compose_siling_mount_cancel(C2sComposeSilingMountCancel);
    session.send_collection_oper(C2sCollectionOper {
        sub_cmd: 0,
        mode: 1,
        target_id: 55,
        extra_flag: 0,
        tail_32: [0; 32],
    });
    session.send_mail_operation(C2sMailOperation::Action {
        sub_cmd: 4,
        target_name: "Courier".to_owned(),
        param1: 1,
        param2: 2,
    });
    session.send_identify_left_pearl(C2sIdentifyLeftPearl { item_id: 101 });
    session.send_quench_left_pearl(C2sQuenchLeftPearl { item_id: 101 });
    session.send_disassemble_left_pearl(C2sDisassembleLeftPearl {
        item_ids: vec![101, 102],
    });
    session.send_act_cdk_get_award(C2sActCdkGetAward { param: 9 });
    session.send_active_code(C2sActiveCode {
        code: "TESTCODE".to_owned(),
    });
    session.send_pk_command(C2sPkCommand::switch_mode(1, 0));
    session.send_random_task_callback(C2sRandomTaskCallBack {
        task_id: 1,
        param1: 0,
    });
    session.send_catch_life_skill(C2sCatchLifeSkill {
        op: C2sCatchLifeSkill::OP_CATCH,
        skill_id: 1,
    });
    session.send_on_notify_string(C2sOnNotifyString {
        sub_opcode: C2sOnNotifyString::SUB_PET_RENAME,
        param: 0,
        text: "ping".to_owned(),
    });
    session.send_player_select_result(C2sPlayerSelectResult {
        select_index: 1,
        param1: 0,
        param2: 0,
        param3: 0,
        payload: Vec::new(),
    });
    session.send_notify_envelope(C2sNotifyEnvelope::standard(1, 2));
    session.send_master_prentice(C2sMasterPrentice::Command { sub_cmd: 3 });

    let queued = session.drain_outbound_packets();
    assert_eq!(queued.len(), 34);
}

#[test]
fn expanded_open_and_switch_targets_cover_stage1_and_legacy_tables() {
    assert_eq!(classify_open_target("Enhance"), OpenTarget::Enhance);
    assert_eq!(classify_open_target("crafting"), OpenTarget::Crafting);
    assert_eq!(classify_open_target("ibshop"), OpenTarget::IbShop);
    assert_eq!(classify_open_target("meridian"), OpenTarget::Meridian);
    assert_eq!(classify_open_target("leftpearl"), OpenTarget::LeftPearl);
    assert_eq!(classify_open_target("paradeitem"), OpenTarget::ParadeItem);
    assert_eq!(classify_open_target("collection"), OpenTarget::Collection);
    assert_eq!(classify_open_target("friends"), OpenTarget::Friends);
    assert_eq!(
        classify_open_target("masterprentice"),
        OpenTarget::MasterPrentice
    );
    assert_eq!(classify_open_target("shitu"), OpenTarget::MasterPrentice);
    assert_eq!(classify_open_target("mail"), OpenTarget::Mail);
    assert_eq!(classify_open_target("battlefield"), OpenTarget::Battlefield);
    assert_eq!(classify_open_target("arena"), OpenTarget::Arena);
    assert_eq!(classify_open_target("bounty"), OpenTarget::Bounty);
    assert_eq!(classify_open_target("help"), OpenTarget::Help);
    assert_eq!(classify_open_target("alerts"), OpenTarget::Alerts);
    assert_eq!(classify_open_target("nonexistent"), OpenTarget::Unsupported);

    assert_eq!(classify_switch_target("pk"), SwitchTarget::Pk);
    assert_eq!(
        classify_switch_target("showplayermana"),
        SwitchTarget::ShowPlayerMana
    );
    assert_eq!(
        classify_switch_target("showplayernumber"),
        SwitchTarget::ShowPlayerNumber
    );
    assert_eq!(classify_switch_target("switch"), SwitchTarget::SwitchAssist);
    assert_eq!(classify_switch_target("combat"), SwitchTarget::Combat);
    assert_eq!(
        classify_switch_target("nonexistent"),
        SwitchTarget::Unsupported
    );
}

#[test]
fn auto_mp_command_wires_into_automation_config_and_uses_mana_potion() {
    let vfs = real_vfs();
    let mut shortcuts = init_world_shortcuts(&vfs);
    let mut session = setup_session(20, 100);

    let mp_key = (1..=300u16)
        .map(|particular| ItemKey {
            genre: 1,
            detail: 0,
            particular,
        })
        .find(|&key| {
            session
                .item_catalog()
                .expect("catalog loaded")
                .get(key)
                .is_some_and(|tpl| tpl.restores_mana())
        })
        .expect("real catalog must contain an MP potion");

    let mp_item = S2cItemSync::new(
        901,
        mp_key.genre,
        mp_key.detail,
        mp_key.particular,
        1,
        0,
        ItemGridCoord::new(ROOM_BAG, 0, 0),
    );
    assert!(feed_s2c(
        &mut session,
        &ServerPacket::ItemSync(Box::new(mp_item)),
    ));
    let _ = session.drain_outbound_packets();

    assert_eq!(
        try_handle_slash_or_auto_command("/auto mp 50", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some("Auto MP set to 50%".to_owned()),
        }
    );
    assert!(session.automation_config().enabled);
    assert_eq!(session.automation_config().mp_threshold_pct, 50);

    session.advance_clock_ms(MIN_POTION_COOLDOWN_MS);
    let sent = session.drain_outbound_packets();
    assert!(
        sent.iter()
            .any(|pkt| matches!(pkt, ClientPacket::UseItem(_))),
        "expected /auto mp 50 at 20/100 mana to queue C2sUseItem, got {sent:?}"
    );
    assert_eq!(
        session.take_automation_outcome().used_potion_item_id,
        Some(901)
    );
}

#[test]
fn open_target_table_covers_3v3_xvxrank_and_stage1_targets() {
    let parity_targets = [
        ("3v3", OpenTarget::Arena),
        ("xvxrank", OpenTarget::Arena),
        ("XvxRank", OpenTarget::Arena),
        ("equrate", OpenTarget::Enhance),
        ("CommonEnhanceItem", OpenTarget::Enhance),
        ("EnhanceItem2", OpenTarget::Enhance),
        ("EquipEvolution", OpenTarget::Enhance),
        ("EquipRecycle", OpenTarget::Enhance),
        ("BookCompose", OpenTarget::Meridian),
        ("LeftPearlBag", OpenTarget::LeftPearl),
        ("luckybox", OpenTarget::IbShop),
        ("JbzBox", OpenTarget::Storage),
        ("WLZB", OpenTarget::Battlefield),
        ("YunBiao", OpenTarget::Bounty),
        ("nvnHall", OpenTarget::Arena),
        ("nvnRoom", OpenTarget::Arena),
        ("chess", OpenTarget::Battlefield),
        ("pvp", OpenTarget::Battlefield),
        ("FightTeam", OpenTarget::Arena),
        ("newsmessage", OpenTarget::Alerts),
        ("LargeMsg", OpenTarget::Alerts),
        ("SysNotice", OpenTarget::Alerts),
        ("pop", OpenTarget::Alerts),
        ("MessageBox", OpenTarget::Alerts),
        ("DailyGuide", OpenTarget::Bounty),
        ("EquipGuide", OpenTarget::Help),
        ("MonthlyGoals", OpenTarget::Bounty),
        ("NewTaskInfo", OpenTarget::Bounty),
        ("TaskFace", OpenTarget::Bounty),
        ("TaskCancel", OpenTarget::Bounty),
        ("DiceWeave", OpenTarget::Bounty),
        ("tongcreate", OpenTarget::Friends),
        ("SeriesPlate", OpenTarget::Collection),
        ("PetBook", OpenTarget::PetBook),
        ("Charm", OpenTarget::Charm),
        ("Fair", OpenTarget::Fair),
        ("Momentum", OpenTarget::Momentum),
        ("PetCompose", OpenTarget::PetCompose),
    ];

    for (raw, expected) in parity_targets {
        let actual = classify_open_target(raw);
        assert_eq!(actual, expected, "unexpected classification for `{raw}`");
        assert_ne!(actual, OpenTarget::Unsupported);
        assert_ne!(actual, OpenTarget::NoopStub);
    }
}

#[test]
fn screen_host_drains_parity_queues_resets_on_disconnect_and_routes_hotkeys() {
    let vfs = real_vfs();
    let mut session = setup_session(100, 100);
    let custom_ui = S2cOpenUiSync::new(0x0015, 0x0002);
    assert!(feed_s2c(&mut session, &ServerPacket::OpenUiSync(custom_ui)));
    assert!(feed_s2c(
        &mut session,
        &ServerPacket::PlayerFactionSync(S2cPlayerFactionSync::new(2)),
    ));
    assert!(feed_s2c(
        &mut session,
        &ServerPacket::SystemMessageParam(S2cSystemMessageParam {
            param: 5,
            text: "Wave %d".to_owned(),
        }),
    ));

    let source = Rc::new(RefCell::new(PakSpriteSource::from_archives(vec![(
        "override",
        patch_archive(LEGACY_MINIMAP_HASH, TEST_MINIMAP_LAYOUT),
    )])));
    let mut host = ScreenHost::with_archived_layout(VIEWPORT, source, LEGACY_MINIMAP_HASH)
        .expect("minimap layout host");
    host.set_world_vfs(Arc::clone(&vfs));
    host.attach_world_items(session, &vfs, None)
        .expect("attach world items");

    // ScreenHost::tick drains all three parity queues into ParityHostStates.
    host.tick(16);
    {
        let sess = host.world_session_mut().expect("world session");
        assert!(sess.drain_open_ui_events().is_empty());
        assert!(sess.drain_parity_s2c_events().is_empty());
        assert!(sess.drain_system_message_events().is_empty());
    }

    // Queue fresh server clock & parity events, then disconnect; reset_world_on_disconnect clears them.
    {
        let sess = host.world_session_mut().expect("world session");
        assert!(feed_s2c(
            sess,
            &ServerPacket::SyncTime {
                client_tick: 111,
                server_tick: 222,
            },
        ));
        assert!(feed_s2c(sess, &ServerPacket::SyncFrame { frame: 9_000 }));
        assert!(feed_s2c(sess, &ServerPacket::OpenUiSync(custom_ui)));
        assert!(feed_s2c(
            sess,
            &ServerPacket::PlayerFactionSync(S2cPlayerFactionSync::new(4)),
        ));
        assert!(feed_s2c(
            sess,
            &ServerPacket::SystemMessageParam(S2cSystemMessageParam {
                param: 9,
                text: "Pending %d".to_owned(),
            }),
        ));
        assert_eq!(sess.server_tick(), Some(222));
        assert_eq!(sess.server_frame(), Some(9_000));
    }
    host.disconnect_active_sessions();
    {
        let sess = host.world_session_mut().expect("world session");
        assert_eq!(sess.server_tick(), None);
        assert_eq!(sess.server_frame(), None);
        assert!(sess.drain_open_ui_events().is_empty());
        assert!(sess.drain_parity_s2c_events().is_empty());
        assert!(sess.drain_system_message_events().is_empty());
    }

    // Route Open("3v3") (K), Open("XvxRank") (Ctrl+K), and Switch("pk") (F9) via ScreenHost shortcuts.
    let metrics = FixedMetrics { per_char: 7 };
    let k_res = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::KeyK),
        ElementState::Pressed,
        false,
        None,
        32,
        &metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::KeyK),
        ElementState::Released,
        false,
        None,
        40,
        &metrics,
    );
    assert!(k_res.consumed && k_res.redraw);

    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Pressed,
        false,
        None,
        48,
        &metrics,
    );
    let ctrl_k_res = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::KeyK),
        ElementState::Pressed,
        false,
        None,
        56,
        &metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::KeyK),
        ElementState::Released,
        false,
        None,
        64,
        &metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Released,
        false,
        None,
        72,
        &metrics,
    );
    assert!(ctrl_k_res.consumed && ctrl_k_res.redraw);

    let f9_res = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::F9),
        ElementState::Pressed,
        false,
        None,
        80,
        &metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::F9),
        ElementState::Released,
        false,
        None,
        88,
        &metrics,
    );
    assert!(f9_res.consumed && f9_res.redraw);
}

#[test]
fn screen_host_arena_0x68_wire_lengths_and_escape_close_via_shell() {
    use jx2_app::input::{InputEvent, MouseButton};
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::{DawnUiShell, LayoutLoader};

    let vfs = real_vfs();
    let mut session = setup_session(100, 100);
    assert!(feed_s2c(
        &mut session,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_ARENA, 0)),
    ));

    let mut layouts = jx2_screens::host::world_item_layouts();
    layouts.push(jx2_ui::parse_layout(
        b"\
[Main]\n._WndType=WndWindow\nLeft=200\nTop=60\nWidth=382\nHeight=441\nLayOut_Type=Absolute\n\
[btnPageTab_0]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=8\nTop=30\nWidth=72\nHeight=25\n$Label=Create\n\
[btnPageTab_1]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=82\nTop=30\nWidth=72\nHeight=25\n$Label=Overview\n\
[btnPageTab_2]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=156\nTop=30\nWidth=72\nHeight=25\n$Label=CreateTab\n\
[btnPageTab_3]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=230\nTop=30\nWidth=72\nHeight=25\n$Label=Join\n\
[btnPageTab_4]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=304\nTop=30\nWidth=72\nHeight=25\n$Label=Search\n\
[btnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=352\nTop=4\nWidth=24\nHeight=24\n$Label=X\n",
        0xff13_258c,
    ));
    layouts.push(jx2_ui::parse_layout(
        b"\
[Main]\n._WndType=WndWindow\nLeft=208\nTop=120\nWidth=366\nHeight=376\n",
        0xb782_b26f,
    ));
    layouts.push(jx2_ui::parse_layout(
        b"\
[Main]\n._WndType=WndWindow\nLeft=208\nTop=120\nWidth=366\nHeight=376\n\
[CreateTeam_btnCreate]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=12\nTop=12\nWidth=140\nHeight=28\n$Label=Create\n",
        0xce3e_f0fd,
    ));
    layouts.push(jx2_ui::parse_layout(
        b"\
[Main]\n._WndType=WndWindow\nLeft=208\nTop=120\nWidth=366\nHeight=376\n\
[Applicant_btnConfirm]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=12\nTop=12\nWidth=120\nHeight=26\n$Label=Confirm\n",
        0xaf27_57a2,
    ));

    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(layouts),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.set_world_vfs(Arc::clone(&vfs));
    host.attach_world_items(session, &vfs, None)
        .expect("attach world items");

    host.tick(16);
    let metrics = FixedMetrics { per_char: 7 };
    let initial_screens = host.shell().screens().len();
    assert!(initial_screens >= 1, "expected Arena screen opened on top");

    assert!(feed_s2c(
        host.world_session_mut().expect("world session"),
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(8, 0, "Open(\"fightteam\")")),
    ));
    host.tick(24);

    let click_widget = |host: &mut ScreenHost, name: &str, ts: u32| {
        let screen = host
            .shell()
            .screens()
            .iter()
            .rev()
            .find(|s| s.tree.find(name).is_some())
            .unwrap_or_else(|| panic!("screen with widget {name} open"));
        let id = screen.tree.find(name).expect("widget exists");
        let rect = screen.tree.widget(id).expect("widget").absolute;
        let pt = (
            (rect.x + rect.width / 2) as f32,
            (rect.y + rect.height / 2) as f32,
        );
        let _ = host.handle_input(
            &InputEvent::MouseDown {
                button: MouseButton::Left,
                logical: pt,
            },
            ts,
            &metrics,
        );
        let _ = host.handle_input(
            &InputEvent::MouseUp {
                button: MouseButton::Left,
                logical: pt,
            },
            ts + 4,
            &metrics,
        );
    };

    click_widget(&mut host, "btnPageTab_1", 32);
    click_widget(&mut host, "CreateTeam_btnCreate", 48);
    click_widget(&mut host, "btnPageTab_2", 64);
    click_widget(&mut host, "Applicant_btnConfirm", 80);

    let pkts = host
        .world_session_mut()
        .expect("world session")
        .drain_outbound_packets();
    let mut dispatcher = ProtocolDispatcher::new();
    let create_pkt = pkts
        .iter()
        .find(|p| matches!(p, ClientPacket::FightTeamNotify(p) if p.sub_cmd == 0x01))
        .expect("0x68/0x01 emitted from ScreenHost");
    let create_wire = dispatcher.encode_c2s(create_pkt).expect("encode 0x68/0x01");
    assert_eq!(create_wire.len(), 1 + 0x2f);
    assert_eq!(&create_wire[1..5], &0x2fu32.to_le_bytes());

    let join_pkt = pkts
        .iter()
        .find(|p| matches!(p, ClientPacket::FightTeamNotify(p) if p.sub_cmd == 0x02))
        .expect("0x68/0x02 emitted from ScreenHost");
    let join_wire = dispatcher.encode_c2s(join_pkt).expect("encode 0x68/0x02");
    assert_eq!(join_wire.len(), 1 + 0x31);
    assert_eq!(&join_wire[1..5], &0x31u32.to_le_bytes());

    let screens_before_esc = host.shell().screens().len();
    let esc_res = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::Escape),
        ElementState::Pressed,
        false,
        None,
        96,
        &metrics,
    );
    assert!(esc_res.consumed && esc_res.redraw);
    assert_eq!(host.shell().screens().len(), screens_before_esc - 1);
}

#[test]
fn open_ui_sync_authoritative_bounds_battlefield_arena_and_doscript_routing() {
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::{DawnUiShell, LayoutLoader};

    let vfs = real_vfs();
    let mut session = setup_session(100, 100);
    for ui_id in [
        0x0018,
        0x0019,
        0x001a,
        0x0016,
        S2cOpenUiSync::UI_ID_NOOP_0D,
        S2cOpenUiSync::UI_ID_NOOP_11,
    ] {
        assert!(feed_s2c(
            &mut session,
            &ServerPacket::OpenUiSync(S2cOpenUiSync::new(ui_id, 0)),
        ));
    }

    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(jx2_screens::host::world_item_layouts()),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.set_world_vfs(Arc::clone(&vfs));
    host.attach_world_items(session, &vfs, None)
        .expect("attach world items");

    host.tick(16);
    assert!(!host.shell().screens().iter().any(|s| s.hash == 0x4A58_3720));
    assert!(!host.shell().screens().iter().any(|s| s.hash == 0x4A58_3721));

    assert!(feed_s2c(
        host.world_session_mut().expect("session"),
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_BATTLEFIELD, 0)),
    ));
    host.tick(24);
    assert!(host.shell().screens().iter().any(|s| s.hash == 0x4A58_3720));

    assert!(feed_s2c(
        host.world_session_mut().expect("session"),
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_ARENA, 0)),
    ));
    host.tick(32);
    assert!(host.shell().screens().iter().any(|s| s.hash == 0x4A58_3721));

    let session2 = setup_session(100, 100);
    let shell2 = DawnUiShell::new(
        LayoutLoader::from_docs(jx2_screens::host::world_item_layouts()),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    let mut host2 = ScreenHost::new(VIEWPORT, shell2);
    host2.set_world_vfs(Arc::clone(&vfs));
    host2
        .attach_world_items(session2, &vfs, None)
        .expect("attach world items");

    assert!(!host2
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == 0x4A58_3720));
    assert!(!host2
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == 0x4A58_3721));

    assert!(feed_s2c(
        host2.world_session_mut().expect("session"),
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(8, 0, "Open(\"topscore\")")),
    ));
    assert!(feed_s2c(
        host2.world_session_mut().expect("session"),
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(8, 0, "Open(\"3v3\")")),
    ));
    host2.tick(16);
    assert!(host2
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == 0x4A58_3720));
    assert!(host2
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == 0x4A58_3721));
}

#[test]
fn script_host_window_cursor_screenshot_private_msg_and_mouse_actions_work() {
    use jx2_protocol::npc::{
        NpcCommandKind, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync,
    };
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::{DawnUiShell, LayoutLoader};

    let vfs = real_vfs();
    let session = setup_session(100, 100);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(jx2_screens::host::world_item_layouts()),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.set_world_vfs(Arc::clone(&vfs));
    host.attach_world_items(session, &vfs, None)
        .expect("attach world items");

    let metrics = FixedMetrics { per_char: 7 };
    let press_f12 = |host: &mut ScreenHost, ts: u32| {
        let res = host.handle_keyboard_input(
            PhysicalKey::Code(WinitKeyCode::F12),
            ElementState::Pressed,
            false,
            None,
            ts,
            &metrics,
        );
        let _ = host.handle_keyboard_input(
            PhysicalKey::Code(WinitKeyCode::F12),
            ElementState::Released,
            false,
            None,
            ts + 2,
            &metrics,
        );
        res
    };
    let bind_and_press = |host: &mut ScreenHost, lua: &str, ts: u32| {
        let ini = format!("[ScriptAuto]\nVersion=5\n0=AddCommand(\"F12\", \"\", \"{lua}\")\n");
        host.apply_shortcut_ini(&ini).expect("bind F12");
        let res = press_f12(host, ts);
        assert!(res.consumed, "expected F12 ({lua}) to be consumed");
    };

    bind_and_press(&mut host, "SetFullWindow(1)", 100);
    assert_eq!(host.take_pending_fullscreen(), Some(true));
    assert_eq!(host.take_pending_fullscreen(), None);

    bind_and_press(&mut host, "SwitchScreen()", 120);
    assert_eq!(host.take_pending_fullscreen(), Some(false));
    assert_eq!(host.take_pending_fullscreen(), None);

    bind_and_press(&mut host, "SwitchScreen()", 140);
    assert_eq!(host.take_pending_fullscreen(), Some(true));

    bind_and_press(&mut host, "HoldCursor()", 160);
    assert_eq!(host.take_pending_cursor_grab(), Some(true));
    assert_eq!(host.take_pending_cursor_grab(), None);

    bind_and_press(&mut host, "HoldCursor()", 180);
    assert_eq!(host.take_pending_cursor_grab(), Some(false));

    bind_and_press(&mut host, "PrintScreen()", 200);
    assert!(host.take_screenshot_request());
    assert!(!host.take_screenshot_request());

    assert!(!host.world_session().unwrap().private_msg_mode());
    bind_and_press(&mut host, "SwitchPrivateMsgMode()", 220);
    assert!(host.world_session().unwrap().private_msg_mode());
    bind_and_press(&mut host, "SwitchPrivateMsgMode()", 240);
    assert!(!host.world_session().unwrap().private_msg_mode());

    // Seed left/right skills, a hostile NPC, and a dialog NPC for MouseAction.
    {
        let sess = host.world_session_mut().unwrap();
        let local_pos = sess
            .sim
            .world
            .local_player
            .and_then(|key| sess.sim.world.get(key))
            .map(|e| e.mps_pos())
            .expect("local player exists");
        assert!(feed_s2c(
            sess,
            &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
                id: 2101,
                position: PackedNpcPosition {
                    mps_x: (local_pos.x + 32) as u32,
                    mps_y: local_pos.y as u32,
                    life_percent: 100,
                    dir: 0,
                    flag_bit30: false,
                },
                npc_setting_idx: 1,
                kind: 0,
                series: 0,
                equipment: NpcNormalEquipRaw::default(),
                state_flags: 0,
                state_byte: 0,
                stats_3d_41: [0; 5],
                camp: 2,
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
                name: "TargetMob".to_owned(),
            })),
        ));
        sess.sim.world.local_skills.apply_learned_level(1, 1);
        assert!(sess.select_left_skill(1, Some(1)));
        assert!(sess.select_right_skill(1, Some(1)));
        let world = &mut sess.sim.world;
        let _ = world.set_custom_camp_by_dw_id(LOCAL_PLAYER_ID, 111);
        let target_key = world.get_by_dw_id(2101).unwrap();
        world.get_mut(target_key).unwrap().custom_camp = Some(222);
        world.mark_counterpart_verified_absent(target_key);
        world.update_custom_camp_entry(111, 222, 8);
        assert!(world.select_entity_by_dw_id(2101));
        let _ = sess.drain_outbound_packets();
    }

    bind_and_press(&mut host, "Mouse_Force0()", 260);
    let pkts = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        pkts.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::Attack
        )),
        "Force0 must emit an attack NpcCommandSync, got {pkts:?}"
    );

    {
        let sess = host.world_session_mut().unwrap();
        sess.sim.world.cooldowns.clear();
        if let Some(local_key) = sess.sim.world.local_player {
            if let Some(ent) = sess.sim.world.get_mut(local_key) {
                ent.doing = jx2_world::NpcDoing::Stand;
            }
        }
    }
    bind_and_press(&mut host, "Mouse_Force1()", 280);
    let pkts = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        pkts.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::Attack
        )),
        "Force1 must emit an attack NpcCommandSync, got {pkts:?}"
    );

    {
        let sess = host.world_session_mut().unwrap();
        if let Some(local_key) = sess.sim.world.local_player {
            if let Some(ent) = sess.sim.world.get_mut(local_key) {
                ent.doing = jx2_world::NpcDoing::Stand;
            }
        }
    }
    bind_and_press(&mut host, "Mouse_MoveTo()", 300);
    let pkts = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        pkts.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::MoveTo
        )),
        "MoveTo command must emit a MoveTo NpcCommandSync, got {pkts:?}"
    );

    bind_and_press(&mut host, "Mouse_Say()", 320);
    let prefilled = host.shell().screens().iter().any(|s| {
        s.tree
            .find("InputEdit")
            .or_else(|| s.tree.find("ChatInputEdit"))
            .is_some_and(|id| s.edit_value(id) == "/TargetMob ")
    });
    assert!(
        prefilled,
        "Mouse_Say must prefill /TargetMob  in chat input"
    );
}

#[test]
fn screenshot_path_and_filename_follow_cap_path_contract() {
    use jx2_screens::screenshot::{format_screenshot_stamp, screenshot_dir, write_screenshot_png};
    use std::io::ErrorKind;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    assert_eq!(format_screenshot_stamp(0), "1970-01-01_00-00-00.png");
    assert_eq!(
        format_screenshot_stamp(1_709_251_199),
        "2024-02-29_23-59-59.png"
    );

    assert_eq!(
        screenshot_dir(Path::new("C:/jx2"), "screenshot\\"),
        Path::new("C:/jx2").join("screenshot")
    );
    assert_eq!(
        screenshot_dir(Path::new("C:/jx2"), ""),
        Path::new("C:/jx2").join("screenshot")
    );

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let temp_dir: PathBuf =
        std::env::temp_dir().join(format!("jx2_screenshot_test_{}_{id}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);

    let rgba = [
        255u8, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
    ];
    let path = write_screenshot_png(&temp_dir, 0, 2, 2, &rgba).expect("write screenshot png");
    let bytes = std::fs::read(&path).expect("read written png");
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

    let err =
        write_screenshot_png(&temp_dir, 0, 2, 2, &rgba[..15]).expect_err("short buffer must fail");
    assert_eq!(err.kind(), ErrorKind::InvalidInput);

    std::fs::remove_dir_all(&temp_dir).expect("clean up temp dir");
}
