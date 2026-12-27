use std::path::Path;
use std::sync::{Arc, OnceLock};

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_item::{ItemKey, ROOM_EQUIP};
use jx2_nav::{MapRegionRect, ObstacleGrid, WorldPathGraph};
use jx2_protocol::npc::S2cSyncWorld;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNpcImmedCommandSync, C2sPkCommand, ClientPacket, ItemGridCoord, NpcCommandKind,
    ProtocolDispatcher, S2cItemSync, S2cPlayerPkSync, S2cPlayerShowChat, ServerPacket,
};
use jx2_render::{IsometricCamera, WorldMpsCoord};
use jx2_screens::host::{world_item_layouts, ScreenHost, PLAYER_SOCIAL_MENU_DRAW_TAG};
use jx2_screens::npc_dialog_panel::NPC_MSG_SEL_HASH;
use jx2_screens::script_bridge::{classify_switch_target, SwitchTarget};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, LayoutDoc, LayoutLoader, ShellResult, WidgetId,
    F3_EQUIPMENT_HASH, F4_INVENTORY_HASH,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcKind, RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton as WinitMouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (1024, 768);
const SYSTEM_MENU_HASH: u32 = 0x4A58_3502;
const F5_SKILLS_HASH: u32 = 0x4A58_3505;
const F11_QUEST_LOG_HASH: u32 = 0x4A58_350B;
const PARTY_PANEL_HASH: u32 = 0x4A58_350D;
const WORLD_MAP_WIDGET: WidgetId = WidgetId::new(u32::MAX, 2);
const CUSTOM_SCRIPT_PANEL_HASH: u32 = 0x4A58_9918;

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

fn world_host_with_extra(vfs: &Arc<VirtualFileSystem>, extra: Option<LayoutDoc>) -> ScreenHost {
    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut layouts = world_item_layouts();
    let extra_hash = extra.as_ref().map(|doc| doc.hash);
    layouts.extend(extra);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(layouts),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    if let Some(hash) = extra_hash {
        assert!(shell.open(hash));
    }
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, vfs, None)
        .expect("attach_world_items should succeed");
    host
}

fn world_host(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
    world_host_with_extra(vfs, None)
}

fn screen_hashes(host: &ScreenHost) -> Vec<u32> {
    host.shell().screens().iter().map(|s| s.hash).collect()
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

fn click_at(
    host: &mut ScreenHost,
    x: f32,
    y: f32,
    now_ms: u32,
    metrics: &FixedMetrics,
) -> ShellResult {
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            physical: (f64::from(x), f64::from(y)),
            logical: (x, y),
        },
        now_ms,
        metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (x, y),
        },
        now_ms + 1,
        metrics,
    );
    host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (x, y),
        },
        now_ms + 2,
        metrics,
    )
}

fn world_map_overlay_visible(host: &ScreenHost, now_ms: u32, metrics: &FixedMetrics) -> bool {
    host.draw_list(now_ms, metrics).items.iter().any(|item| {
        matches!(
            item,
            DrawItem::Quad(q) if q.widget == WORLD_MAP_WIDGET
        )
    })
}

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    let session = host
        .world_session_mut()
        .expect("world session must be attached");
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly"
    );
}

#[test]
fn world_hotkeys_toggle_screens_display_flags_and_respect_focused_edit() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };
    let mut now = 10u32;

    for (code, expected_hash) in [
        (KeyCode::F3, F3_EQUIPMENT_HASH),
        (KeyCode::F4, F4_INVENTORY_HASH),
        (KeyCode::F5, F5_SKILLS_HASH),
        (KeyCode::F11, F11_QUEST_LOG_HASH),
        (KeyCode::KeyP, PARTY_PANEL_HASH),
    ] {
        let open = press_key(&mut host, code, now, &metrics);
        now += 10;
        assert!(open.consumed, "{code:?} open should be consumed");
        assert_eq!(open.opened, Some(expected_hash));
        assert!(screen_hashes(&host).contains(&expected_hash));

        let close = press_key(&mut host, code, now, &metrics);
        now += 10;
        assert!(close.consumed, "{code:?} close should be consumed");
        assert_eq!(close.closed, Some(expected_hash));
        assert!(!screen_hashes(&host).contains(&expected_hash));
    }

    assert!(!world_map_overlay_visible(&host, now, &metrics));
    let tab_open = press_key(&mut host, KeyCode::Tab, now, &metrics);
    now += 10;
    assert!(tab_open.consumed);
    assert!(world_map_overlay_visible(&host, now, &metrics));

    let tab_close = press_key(&mut host, KeyCode::Tab, now, &metrics);
    now += 10;
    assert!(tab_close.consumed);
    assert!(!world_map_overlay_visible(&host, now, &metrics));

    let opts = host
        .overhead_display_options()
        .expect("world overhead options must exist");
    assert!(opts.show_player_name);
    assert!(opts.show_player_life);

    let f7 = press_key(&mut host, KeyCode::F7, now, &metrics);
    now += 10;
    assert!(f7.consumed);
    assert!(!host.overhead_display_options().unwrap().show_player_name);
    assert!(
        !host
            .world_session_mut()
            .unwrap()
            .sim
            .overhead_options
            .show_player_name
    );

    let f8 = press_key(&mut host, KeyCode::F8, now, &metrics);
    now += 10;
    assert!(f8.consumed);
    assert!(!host.overhead_display_options().unwrap().show_player_life);
    assert!(
        !host
            .world_session_mut()
            .unwrap()
            .sim
            .overhead_options
            .show_player_life
    );

    // Mutating `sim.overhead_options` directly is observed by `overhead_display_options()` and toggled by F7/F8.
    host.world_session_mut()
        .unwrap()
        .sim
        .overhead_options
        .show_player_name = true;
    assert!(host.overhead_display_options().unwrap().show_player_name);
    let f7_again = press_key(&mut host, KeyCode::F7, now, &metrics);
    now += 10;
    assert!(f7_again.consumed);
    assert!(
        !host
            .world_session_mut()
            .unwrap()
            .sim
            .overhead_options
            .show_player_name
    );
    assert!(!host.overhead_display_options().unwrap().show_player_name);

    // Focus the chat input edit via Enter (`Focus([[commandline]])`), then verify F3/P are blocked.
    let enter = press_key(&mut host, KeyCode::Enter, now, &metrics);
    now += 10;
    assert!(enter.consumed);
    assert!(host.shell().has_focused_edit());

    let blocked_f3 = press_key(&mut host, KeyCode::F3, now, &metrics);
    now += 10;
    assert_eq!(blocked_f3.opened, None);
    assert!(!screen_hashes(&host).contains(&F3_EQUIPMENT_HASH));

    let blocked_p = press_key(&mut host, KeyCode::KeyP, now, &metrics);
    assert_eq!(blocked_p.opened, None);
    assert!(!screen_hashes(&host).contains(&PARTY_PANEL_HASH));
}

#[test]
fn rebound_f10_open_system_runs_exact_smart_esc_sequence() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 40,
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
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Player1001".to_owned(),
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
    let session = host.world_session_mut().unwrap();
    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 3, 0));
    for rx in 0..=3 {
        grid.insert_raw_region(RegionCoord::new(rx, 0), [[0u8; 32]; 16]);
    }
    session.sim.world.obstacle_grid = Some(grid);
    let graph = WorldPathGraph::parse(
        "SourceMapId\tTargetMapId\tType\tSourceScriptFile\tPosition_0\n\
         100\t506\t3\t\\script\\trap\\100_506.lua\t20;10\n",
        None,
    )
    .expect("fixture world path graph");
    session.attach_world_path(graph);
    session
        .start_cross_map_auto_move_to_map(506)
        .expect("cross-map automove should start");
    assert!(session.has_active_cross_map_plan());

    // Open WorldMap overlay and F3 panel before rebinding F10 to Open([[system]]).
    let tab = press_key(&mut host, KeyCode::Tab, 10, &metrics);
    assert!(tab.consumed);
    assert!(world_map_overlay_visible(&host, 10, &metrics));

    let f3 = press_key(&mut host, KeyCode::F3, 20, &metrics);
    assert_eq!(f3.opened, Some(F3_EQUIPMENT_HASH));
    assert!(screen_hashes(&host).contains(&F3_EQUIPMENT_HASH));

    let ini = "[ScriptAuto]\nVersion=5\n0=AddCommand(\"F10\", \"\", \"Open([[system]])\")\n";
    assert!(host.apply_shortcut_ini(ini).expect("apply INI"));

    // Step 1: F10 runs SmartEsc to close top panel (F3) only.
    let step1 = press_key(&mut host, KeyCode::F10, 30, &metrics);
    assert!(step1.consumed);
    assert_eq!(step1.closed, Some(F3_EQUIPMENT_HASH));
    assert_eq!(step1.opened, None);
    assert!(!screen_hashes(&host).contains(&F3_EQUIPMENT_HASH));
    assert!(world_map_overlay_visible(&host, 30, &metrics));
    assert!(host
        .world_session_mut()
        .unwrap()
        .has_active_cross_map_plan());
    assert!(!screen_hashes(&host).contains(&SYSTEM_MENU_HASH));

    // Step 2: F10 closes WorldMap overlay only.
    let step2 = press_key(&mut host, KeyCode::F10, 40, &metrics);
    assert!(step2.consumed);
    assert_eq!(step2.opened, None);
    assert!(!world_map_overlay_visible(&host, 40, &metrics));
    assert!(host
        .world_session_mut()
        .unwrap()
        .has_active_cross_map_plan());
    assert!(!screen_hashes(&host).contains(&SYSTEM_MENU_HASH));

    // Step 3: F10 cancels active cross-map automove only.
    let step3 = press_key(&mut host, KeyCode::F10, 50, &metrics);
    assert!(step3.consumed);
    assert_eq!(step3.opened, None);
    assert!(!host
        .world_session_mut()
        .unwrap()
        .has_active_cross_map_plan());
    assert!(!screen_hashes(&host).contains(&SYSTEM_MENU_HASH));

    // Step 4: F10 opens SystemMenu modal.
    let step4 = press_key(&mut host, KeyCode::F10, 60, &metrics);
    assert!(step4.consumed);
    assert_eq!(step4.opened, Some(SYSTEM_MENU_HASH));
    assert!(host.shell().has_modal());
    assert!(screen_hashes(&host).contains(&SYSTEM_MENU_HASH));

    // While a modal is open, world hotkeys (e.g. F3 and rebound F10) must not fire.
    let blocked_f3 = press_key(&mut host, KeyCode::F3, 70, &metrics);
    assert_eq!(blocked_f3.opened, None);
    assert_eq!(blocked_f3.closed, None);
    assert!(!screen_hashes(&host).contains(&F3_EQUIPMENT_HASH));
    assert!(host.shell().has_modal());
    assert!(screen_hashes(&host).contains(&SYSTEM_MENU_HASH));

    let blocked_f10 = press_key(&mut host, KeyCode::F10, 80, &metrics);
    assert_eq!(blocked_f10.opened, None);
    assert_eq!(blocked_f10.closed, None);
    assert!(host.shell().has_modal());
    assert!(screen_hashes(&host).contains(&SYSTEM_MENU_HASH));
}

#[test]
fn widget_run_script_executes_unhandled_lua_and_preserves_builtin_tokens() {
    let vfs = item_vfs();
    // `jx2_ui::script_action::parse_script` routes bare `Open(...)` to `UiAction::OpenScreen`,
    // so `do Open([[status]]) end` exercises the `UiAction::RunScript -> ShortcutRuntime::exec_script` seam.
    let custom_doc = parse_layout(
        b"[Main]\n\
          ._WndType=WndWindow\n\
          Left=0\n\
          Top=0\n\
          Width=140\n\
          Height=126\n\
          \n\
          [BtnLuaF3]\n\
          ._WndType=WndButton\n\
          ._Parent=Main\n\
          Left=10\n\
          Top=10\n\
          Width=110\n\
          Height=24\n\
          Script=do Open([[status]]) end\n\
          \n\
          [BtnBuiltinCloseF3]\n\
          ._WndType=WndButton\n\
          ._Parent=Main\n\
          Left=10\n\
          Top=46\n\
          Width=110\n\
          Height=24\n\
          Script=ItemF3Close()\n\
          \n\
          [BtnLuaSwitch]\n\
          ._WndType=WndButton\n\
          ._Parent=Main\n\
          Left=10\n\
          Top=82\n\
          Width=110\n\
          Height=24\n\
          Script=Switch([[showplayername]])\n",
        CUSTOM_SCRIPT_PANEL_HASH,
    );
    let mut host = world_host_with_extra(&vfs, Some(custom_doc));
    let metrics = FixedMetrics { per_char: 8 };

    assert!(!screen_hashes(&host).contains(&F3_EQUIPMENT_HASH));
    assert!(host.overhead_display_options().unwrap().show_player_name);

    // Unhandled Lua script button opens F3 via ShortcutRuntime::exec_script.
    let lua_res = click_at(&mut host, 60.0, 22.0, 10, &metrics);
    assert!(lua_res.consumed);
    assert_eq!(lua_res.opened, Some(F3_EQUIPMENT_HASH));
    assert!(lua_res.scripts.is_empty());
    assert!(host.drain_scripts().is_empty());
    assert!(screen_hashes(&host).contains(&F3_EQUIPMENT_HASH));

    // Built-in internal token button still closes F3 via handle_world_ui_scripts without Lua errors.
    let builtin_res = click_at(&mut host, 60.0, 58.0, 30, &metrics);
    assert!(builtin_res.consumed);
    assert_eq!(builtin_res.closed, Some(F3_EQUIPMENT_HASH));
    assert!(builtin_res.scripts.is_empty());
    assert!(host.drain_scripts().is_empty());
    assert!(!screen_hashes(&host).contains(&F3_EQUIPMENT_HASH));

    // Second unhandled Lua script button toggles overhead display via ShortcutRuntime::exec_script.
    let switch_res = click_at(&mut host, 60.0, 94.0, 50, &metrics);
    assert!(switch_res.consumed);
    assert!(switch_res.scripts.is_empty());
    assert!(host.drain_scripts().is_empty());
    assert!(!host.overhead_display_options().unwrap().show_player_name);
}

#[test]
fn apply_and_export_shortcut_ini_round_trip_f12_rebind() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 8 };

    let mut host_a = world_host(&vfs);
    let before = press_key(&mut host_a, KeyCode::F12, 10, &metrics);
    assert!(!before.consumed);
    assert_eq!(before.opened, None);
    assert!(!screen_hashes(&host_a).contains(&F4_INVENTORY_HASH));

    let ini = "[ScriptAuto]\nVersion=5\n0=AddCommand(\"F12\", \"\", \"Open([[items]])\")\n";
    assert!(host_a.apply_shortcut_ini(ini).expect("apply INI on host_a"));

    let open_a = press_key(&mut host_a, KeyCode::F12, 20, &metrics);
    assert!(open_a.consumed);
    assert_eq!(open_a.opened, Some(F4_INVENTORY_HASH));
    assert!(screen_hashes(&host_a).contains(&F4_INVENTORY_HASH));

    let exported = host_a
        .export_shortcut_ini()
        .expect("export_shortcut_ini should return Some when world is attached");
    assert!(exported.contains("[ScriptAuto]"));
    assert!(exported.contains("Version=5"));
    assert!(exported.contains("F12"));
    assert!(exported.contains("Open([[items]])"));

    let mut host_b = world_host(&vfs);
    let before_b = press_key(&mut host_b, KeyCode::F12, 10, &metrics);
    assert!(!before_b.consumed);
    assert!(!screen_hashes(&host_b).contains(&F4_INVENTORY_HASH));

    assert!(host_b
        .apply_shortcut_ini(&exported)
        .expect("apply exported INI on host_b"));

    let open_b = press_key(&mut host_b, KeyCode::F12, 20, &metrics);
    assert!(open_b.consumed);
    assert_eq!(open_b.opened, Some(F4_INVENTORY_HASH));
    assert!(screen_hashes(&host_b).contains(&F4_INVENTORY_HASH));
}

struct TempDirGuard {
    path: std::path::PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("{prefix}_{}_{}", std::process::id(), id));
        std::fs::create_dir_all(&dir).expect("create temp test dir");
        Self { path: dir }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[test]
fn attach_world_items_loads_raw_tcvn3_shortcut_ini_path_and_preserves_other_sections_on_save() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 8 };
    let temp = TempDirGuard::new("jx2_shortcut_ini_seam");
    let ini_path = temp.path.join("UiConfig.ini");

    let initial_bytes: &[u8] = b"[Main]\nKeep=1\n\n[ScriptAuto]\nVersion=5\n0=AddCommand(\"F12\", \"\", \"Open([[items]])\")\n1=AddCommand(\"\", \"Gi\xF3p \xAE\xEC\", \"Open([[help]])\")\n\n[Player]\nRawLabel=T\xE6\xA9\n";
    std::fs::write(&ini_path, initial_bytes).expect("write temp UiConfig.ini");

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.set_shortcut_ini_path(ini_path.clone());
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items should succeed");

    let open = press_key(&mut host, KeyCode::F12, 10, &metrics);
    assert!(open.consumed);
    assert_eq!(open.opened, Some(F4_INVENTORY_HASH));
    assert!(screen_hashes(&host).contains(&F4_INVENTORY_HASH));

    assert!(host
        .save_shortcut_ini()
        .expect("save_shortcut_ini must succeed"));

    let mut tmp_os = ini_path.as_os_str().to_os_string();
    tmp_os.push(".tmp");
    assert!(
        !std::path::Path::new(&tmp_os).exists(),
        "atomic save must not leave .tmp file behind"
    );

    let saved = std::fs::read(&ini_path).expect("read saved UiConfig.ini");
    assert!(
        saved.windows(13).any(|w| w == b"[Main]\nKeep=1"),
        "non-[ScriptAuto] [Main] section must be preserved verbatim"
    );
    assert!(
        saved
            .windows(b"[Player]\nRawLabel=T\xE6\xA9".len())
            .any(|w| w == b"[Player]\nRawLabel=T\xE6\xA9"),
        "non-UTF-8 bytes in trailing [Player] section must be preserved verbatim"
    );
    assert!(
        saved
            .windows(b"Gi\xF3p \xAE\xEC".len())
            .any(|w| w == b"Gi\xF3p \xAE\xEC"),
        "raw TCVN3 bytes inside [ScriptAuto] must round-trip without UTF-8 doubling"
    );
    assert!(
        saved
            .windows(b"[ScriptAuto]".len())
            .any(|w| w == b"[ScriptAuto]")
            && saved.windows(b"F12".len()).any(|w| w == b"F12")
            && saved
                .windows(b"Open([[items]])".len())
                .any(|w| w == b"Open([[items]])")
    );
}

#[test]
fn disconnect_active_sessions_saves_only_when_existing_or_modified() {
    let vfs = item_vfs();
    let temp = TempDirGuard::new("jx2_shortcut_disconnect");
    let nested_dir = temp.path.join("UserData");
    let unmodified_path = nested_dir.join("shortcuts.ini");

    // When shortcut_ini_path points to a non-existent file and nothing was modified,
    // disconnect_active_sessions must not create an empty/default file.
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host_unmodified = ScreenHost::new(VIEWPORT, shell);
    host_unmodified.set_shortcut_ini_path(unmodified_path.clone());
    host_unmodified
        .attach_world_items(session, &vfs, None)
        .expect("attach_world_items");
    host_unmodified.disconnect_active_sessions();
    assert!(
        !unmodified_path.exists(),
        "unmodified host should not create shortcuts.ini on disconnect"
    );

    // When shortcuts are explicitly modified, disconnect_active_sessions creates parent dirs and saves.
    let sim2 = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session2 = GameSession::new(sim2);
    let shell2 = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host_modified = ScreenHost::new(VIEWPORT, shell2);
    host_modified.set_shortcut_ini_path(unmodified_path.clone());
    host_modified
        .attach_world_items(session2, &vfs, None)
        .expect("attach_world_items");
    assert!(host_modified
        .apply_shortcut_ini_bytes(
            b"[ScriptAuto]\nVersion=5\n0=AddCommand(\"F12\", \"\", \"Open([[items]])\")\n"
        )
        .expect("apply_shortcut_ini_bytes"));
    host_modified.disconnect_active_sessions();
    let saved =
        std::fs::read(&unmodified_path).expect("modified shortcuts must save on disconnect");
    assert!(saved.windows(b"F12".len()).any(|w| w == b"F12"));
}

#[test]
fn lua_open_system_dismisses_npc_dialog_and_player_menu_without_desync() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 40,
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
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Player1001".to_owned(),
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

    // Spawn a nearby remote player so Ctrl+RightClick opens `player_menu`.
    {
        let session = host.world_session_mut().expect("world session");
        let local_key = session.sim.world.local_player.expect("local player");
        let mut remote = session
            .sim
            .world
            .get(local_key)
            .expect("local entity")
            .clone();
        remote.dw_id = 2002;
        remote.kind = NpcKind::Player;
        remote.name = "RemoteHero".to_owned();
        remote.spatial.cell_x = remote.spatial.cell_x.saturating_add(2);
        session
            .sim
            .world
            .spawn_entity(remote)
            .expect("spawn remote player");
    }

    let ini = "[ScriptAuto]\nVersion=5\n0=AddCommand(\"F10\", \"\", \"Open([[system]])\")\n";
    assert!(host.apply_shortcut_ini(ini).expect("apply INI"));

    // 1. Open an NPC `Say` dialog and press F10 (`Open([[system]])`).
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 1,
            color: 0x0001_0001,
            flag1: 0,
            flag2: 2,
            reserved: 0,
            msg: "Greetings, hero!|Open Shop|Leave".to_owned(),
            raw_msg_bytes: Box::default(),
        }),
    );
    host.tick(10);
    assert!(host
        .world_session_mut()
        .unwrap()
        .npc_dialog_view()
        .is_some());
    assert!(screen_hashes(&host).contains(&NPC_MSG_SEL_HASH));

    let f10_npc = press_key(&mut host, KeyCode::F10, 20, &metrics);
    assert!(f10_npc.consumed);
    assert_eq!(f10_npc.closed, Some(NPC_MSG_SEL_HASH));
    assert_eq!(f10_npc.opened, None);
    assert!(!screen_hashes(&host).contains(&NPC_MSG_SEL_HASH));
    assert!(host
        .world_session_mut()
        .unwrap()
        .npc_dialog_view()
        .is_none());
    assert!(!screen_hashes(&host).contains(&SYSTEM_MENU_HASH));

    // A subsequent tick must not re-open the NPC dialog (no shell/session desync).
    host.tick(30);
    assert!(!screen_hashes(&host).contains(&NPC_MSG_SEL_HASH));

    // 2. Open `player_menu` via Ctrl+RightClick on the remote player, then press F10.
    let (px, py) = {
        let session = host.world_session_mut().expect("world session");
        let mut camera = IsometricCamera::new(VIEWPORT.0, VIEWPORT.1);
        let local_key = session.sim.world.local_player.expect("local player");
        let local = session.sim.world.get(local_key).expect("local entity");
        let local_pos = local.mps_pos();
        camera.look_at(local_pos.x, local_pos.y, None);
        camera.focus_z = local.map_z;
        let remote_key = session
            .sim
            .world
            .get_by_dw_id(2002)
            .expect("remote player key");
        let remote = session.sim.world.get(remote_key).expect("remote entity");
        let pos = remote.mps_pos();
        let screen = camera.world_to_screen(WorldMpsCoord::new(pos.x, pos.y, remote.map_z));
        (f64::from(screen.x), f64::from(screen.y - 20.0))
    };

    let device_id = DeviceId::dummy();
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Pressed,
        false,
        None,
        40,
        &metrics,
    );
    let _ = host.handle_window_event(
        &WindowEvent::CursorMoved {
            device_id,
            position: PhysicalPosition::new(px, py),
        },
        41,
        &metrics,
    );
    let right_click = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Pressed,
            button: WinitMouseButton::Right,
        },
        42,
        &metrics,
    );
    assert!(right_click.consumed);
    let _ = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Released,
            button: WinitMouseButton::Right,
        },
        43,
        &metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Released,
        false,
        None,
        44,
        &metrics,
    );

    let has_menu = |host: &ScreenHost, now_ms: u32| {
        host.draw_list(now_ms, &metrics)
            .texts()
            .any(|t| t.widget == PLAYER_SOCIAL_MENU_DRAW_TAG)
    };
    assert!(
        has_menu(&host, 50),
        "Ctrl+RightClick on remote player must open player_menu"
    );

    let f10_menu = press_key(&mut host, KeyCode::F10, 60, &metrics);
    assert!(f10_menu.consumed);
    assert_eq!(f10_menu.opened, None);
    assert!(
        !has_menu(&host, 60),
        "F10 Open([[system]]) must dismiss player_menu first"
    );
    assert!(!screen_hashes(&host).contains(&SYSTEM_MENU_HASH));

    // 3. Subsequent F10 opens SYSTEM_MENU_HASH once transient state is cleared.
    let f10_sys = press_key(&mut host, KeyCode::F10, 70, &metrics);
    assert!(f10_sys.consumed);
    assert_eq!(f10_sys.opened, Some(SYSTEM_MENU_HASH));
    assert!(host.shell().has_modal());
    assert!(screen_hashes(&host).contains(&SYSTEM_MENU_HASH));
}

#[test]
fn switch_sit_and_horse_reach_session() {
    assert_eq!(classify_switch_target("pk"), SwitchTarget::Pk);

    let vfs = item_vfs();
    let custom_doc = parse_layout(
        b"[Main]\n\
          ._WndType=WndWindow\n\
          Left=0\n\
          Top=0\n\
          Width=200\n\
          Height=140\n\
          \n\
          [BtnSit]\n\
          ._WndType=WndButton\n\
          ._Parent=Main\n\
          Left=10\n\
          Top=10\n\
          Width=110\n\
          Height=24\n\
          Script=Switch([[sit]])\n\
          \n\
          [BtnHorse]\n\
          ._WndType=WndButton\n\
          ._Parent=Main\n\
          Left=10\n\
          Top=46\n\
          Width=110\n\
          Height=24\n\
          Script=Switch([[horse]])\n",
        CUSTOM_SCRIPT_PANEL_HASH,
    );
    let mut host = world_host_with_extra(&vfs, Some(custom_doc));
    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 40,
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
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Player1001".to_owned(),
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
    let horse = {
        let catalog = host
            .world_session()
            .and_then(|s| s.item_catalog())
            .expect("item_catalog configured");
        (1..=100u16)
            .map(|particular| ItemKey {
                genre: 0,
                detail: 105,
                particular,
            })
            .find(|&key| catalog.get(key).is_some())
            .expect("real VFS catalog must contain a horse item (detail 105)")
    };
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9001,
            horse.genre,
            horse.detail,
            horse.particular,
            1,
            0,
            ItemGridCoord::new(ROOM_EQUIP, 0, 0xa),
        ))),
    );
    let metrics = FixedMetrics { per_char: 8 };
    let _ = host
        .world_session_mut()
        .expect("world session")
        .drain_outbound_packets();

    let sit_res = click_at(&mut host, 60.0, 22.0, 10, &metrics);
    assert!(sit_res.consumed);
    let blocked_horse_res = click_at(&mut host, 60.0, 58.0, 20, &metrics);
    assert!(blocked_horse_res.consumed);
    let stand_res = click_at(&mut host, 60.0, 22.0, 30, &metrics);
    assert!(stand_res.consumed);
    let horse_res = click_at(&mut host, 60.0, 58.0, 40, &metrics);
    assert!(horse_res.consumed);

    let outbound = host
        .world_session_mut()
        .expect("world session")
        .drain_outbound_packets();
    assert_eq!(
        outbound,
        vec![
            ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
                npc_id: 1001,
                cmd_kind: NpcCommandKind::from(2),
                param_x: 0,
                param_y: 0,
                param_z: 0,
            }),
            ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
                npc_id: 1001,
                cmd_kind: NpcCommandKind::from(1),
                param_x: 0,
                param_y: 0,
                param_z: 0,
            }),
            ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
                npc_id: 1001,
                cmd_kind: NpcCommandKind::from(5),
                param_x: 0,
                param_y: 0,
                param_z: 0,
            }),
        ]
    );
}

#[test]
fn switch_target_pk_hotkeys_and_explicit_mode_queue_c2s_pk_switch_mode() {
    let vfs = item_vfs();
    let custom_doc = parse_layout(
        b"[Main]\n\
          ._WndType=WndWindow\n\
          Left=0\n\
          Top=0\n\
          Width=200\n\
          Height=140\n\
          \n\
          [BtnPk2]\n\
          ._WndType=WndButton\n\
          ._Parent=Main\n\
          Left=10\n\
          Top=10\n\
          Width=110\n\
          Height=24\n\
          Script=Switch([[pk]], 2)\n\
          \n\
          [BtnPk0]\n\
          ._WndType=WndButton\n\
          ._Parent=Main\n\
          Left=10\n\
          Top=46\n\
          Width=110\n\
          Height=24\n\
          Script=Switch([[pk]], 0)\n\
          \n\
          [BtnPkToggle]\n\
          ._WndType=WndButton\n\
          ._Parent=Main\n\
          Left=10\n\
          Top=82\n\
          Width=110\n\
          Height=24\n\
          Script=Switch([[pk]], -1)\n",
        CUSTOM_SCRIPT_PANEL_HASH,
    );
    let mut host = world_host_with_extra(&vfs, Some(custom_doc));
    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 40,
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
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Player1001".to_owned(),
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
    assert_eq!(
        host.world_session()
            .unwrap()
            .sim
            .world
            .local_pk_state()
            .normal_pk_mode(),
        Some(0)
    );
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();

    let metrics = FixedMetrics { per_char: 8 };
    let f9 = press_key(&mut host, KeyCode::F9, 10, &metrics);
    assert!(f9.consumed);
    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    let expected_on = ClientPacket::Pk(C2sPkCommand::switch_mode(1, 0));
    assert_eq!(outbound, vec![expected_on.clone()]);
    assert_eq!(
        ProtocolDispatcher::new()
            .encode_c2s(&expected_on)
            .unwrap()
            .as_ref(),
        [0x2b, 0x06, 0x00, 0x00, 0x00, 0x00, 0x01]
    );

    feed_s2c(
        &mut host,
        &ServerPacket::PlayerPkSync(S2cPlayerPkSync::normal_mode(1, 0)),
    );
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();

    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Pressed,
        false,
        None,
        20,
        &metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::KeyH),
        ElementState::Pressed,
        false,
        None,
        21,
        &metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::KeyH),
        ElementState::Released,
        false,
        None,
        22,
        &metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Released,
        false,
        None,
        23,
        &metrics,
    );
    let ctrl_h_out = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(
        ctrl_h_out,
        vec![ClientPacket::Pk(C2sPkCommand::switch_mode(0, 0))]
    );

    let r2 = click_at(&mut host, 60.0, 22.0, 30, &metrics);
    assert!(r2.consumed);
    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::Pk(C2sPkCommand::switch_mode(2, 0))]
    );

    let r0 = click_at(&mut host, 60.0, 58.0, 40, &metrics);
    assert!(r0.consumed);
    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::Pk(C2sPkCommand::switch_mode(0, 0))]
    );

    // Local PK state is still 1 from the S2C 0x3A sub 1 above (no local mutation on send).
    let rt = click_at(&mut host, 60.0, 94.0, 50, &metrics);
    assert!(rt.consumed);
    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::Pk(C2sPkCommand::switch_mode(0, 0))]
    );
}

#[test]
fn role_ui_config_script_auto_saves_and_falls_back_to_shortcuts_ini() {
    use jx2_app::user_settings::RoleUiConfig;

    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 8 };
    let temp = TempDirGuard::new("jx2_role_ui_config");
    let ui_config_path = temp.path.join("UiConfig.ini");
    let shortcuts_path = temp.path.join("shortcuts.ini");
    let build_host = |role_path: &std::path::Path, fallback_path: &std::path::Path| {
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
        let shell = DawnUiShell::new(
            LayoutLoader::from_docs(world_item_layouts()),
            (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
            Box::new(MemoryClipboard::default()),
        );
        let mut h = ScreenHost::new(VIEWPORT, shell);
        h.set_role_ui_config_path(role_path.to_path_buf());
        h.set_shortcut_ini_path(fallback_path.to_path_buf());
        h.attach_world_items(GameSession::new(sim), &vfs, None)
            .expect("attach");
        h
    };

    // 1. Fallback path (UiConfig.ini has empty/inapplicable [ScriptAuto] -> Ok(false) -> falls back to shortcuts.ini)
    std::fs::write(
        &shortcuts_path,
        b"[ScriptAuto]\nVersion=5\n0=AddCommand(\"F12\", \"\", \"Open([[items]])\")\n",
    )
    .unwrap();
    std::fs::write(
        &ui_config_path,
        b"[Main]\nScheme=TestScheme\n\n[Player]\nShowLife=8\nShowName=16\nPK=0,0\nLeftSkillId=1886\nLeftSkillLevel=7\n\n[ScriptAuto]\nVersion=1\n\n[ShortSkill]\nShortcutSkill_0=99\n",
    )
    .unwrap();
    let mut host = build_host(&ui_config_path, &shortcuts_path);
    assert_eq!(
        press_key(&mut host, KeyCode::F12, 10, &metrics).opened,
        Some(F4_INVENTORY_HASH)
    );

    // 2. Save + preserve path
    assert!(host
        .apply_shortcut_ini(
            "[ScriptAuto]\nVersion=5\n0=AddCommand(\"F11\", \"\", \"Open([[items]])\")\n"
        )
        .unwrap());
    assert!(host.save_shortcut_ini().expect("save_shortcut_ini"));
    let saved = RoleUiConfig::load(&ui_config_path).expect("reload UiConfig.ini");
    assert_eq!(
        (saved.scheme.as_str(), saved.left_skill_id),
        ("TestScheme", 1886)
    );
    assert!(saved
        .extra_sections_raw
        .windows(b"ShortcutSkill_0=99".len())
        .any(|w| w == b"ShortcutSkill_0=99"));
    assert!(saved
        .script_auto_raw
        .windows(b"F11".len())
        .any(|w| w == b"F11"));

    // 3. Priority path (UiConfig.ini F11 overrides shortcuts.ini F12) + 4. Disconnect flush path (Step 2.6)
    let mut host2 = build_host(&ui_config_path, &shortcuts_path);
    assert_eq!(
        press_key(&mut host2, KeyCode::F11, 20, &metrics).opened,
        Some(F4_INVENTORY_HASH)
    );
    assert!(host2
        .apply_shortcut_ini(
            "[ScriptAuto]\nVersion=5\n0=AddCommand(\"F10\", \"\", \"Open([[items]])\")\n"
        )
        .unwrap());
    host2.disconnect_active_sessions();
    let flushed = RoleUiConfig::load(&ui_config_path).expect("reload after disconnect");
    assert!(flushed
        .script_auto_raw
        .windows(b"F10".len())
        .any(|w| w == b"F10"));
}

#[test]
fn open_targets_and_switch_toggle_mode_semantics_work_in_screen_host() {
    const LEGACY_CHAT_HASH: u32 = 0x181b_ce67;
    const CHAT_HASH: u32 = 0x4A58_350C;
    const STALL_MANAGE_HASH: u32 = 0x4A58_3511;

    fn run_script(host: &mut ScreenHost, script: &str, now_ms: u32) -> ShellResult {
        let ini = format!("[ScriptAuto]\nVersion=5\n0=AddCommand(\"F12\", \"\", \"{script}\")\n");
        assert!(host.apply_shortcut_ini(&ini).unwrap());
        press_key(host, KeyCode::F12, now_ms, &FixedMetrics { per_char: 8 })
    }

    fn chat_edit_state(host: &ScreenHost) -> (String, bool) {
        for screen in host.shell().screens() {
            if matches!(screen.hash, LEGACY_CHAT_HASH | CHAT_HASH) {
                if let Some(id) = screen
                    .tree
                    .find("InputEdit")
                    .or_else(|| screen.tree.find("ChatInputEdit"))
                {
                    return (screen.edit_value(id), screen.edits().focused() == Some(id));
                }
            }
        }
        (String::new(), false)
    }

    let vfs = item_vfs();

    // Open("chat") focuses chat edit.
    let mut chat_host = world_host(&vfs);
    assert!(!chat_host.shell().has_focused_edit());
    assert!(run_script(&mut chat_host, "Open([[chat]])", 10).consumed);
    let (_, focused) = chat_edit_state(&chat_host);
    assert!(focused, "Open(chat) must focus chat edit");

    // Open("gmconsole") prefills "?gm " in chat edit.
    let mut gm_host = world_host(&vfs);
    assert!(run_script(&mut gm_host, "Open([[gmconsole]])", 10).consumed);
    let (text, focused) = chat_edit_state(&gm_host);
    assert_eq!(text, "?gm ");
    assert!(focused, "Open(gmconsole) must focus chat edit");

    // Open("stall") toggles stall manage panel.
    let mut stall_host = world_host(&vfs);
    assert!(!screen_hashes(&stall_host).contains(&STALL_MANAGE_HASH));
    assert!(run_script(&mut stall_host, "Open([[stall]])", 10).consumed);
    assert!(screen_hashes(&stall_host).contains(&STALL_MANAGE_HASH));
    assert!(run_script(&mut stall_host, "Open([[stall]])", 20).consumed);
    assert!(!screen_hashes(&stall_host).contains(&STALL_MANAGE_HASH));

    // Open("trade") and Open("storage") emit gated system notices when unavailable.
    let mut gate_host = world_host(&vfs);
    assert!(run_script(&mut gate_host, "Open([[trade]])", 10).consumed);
    assert!(run_script(&mut gate_host, "Open([[storage]])", 20).consumed);
    let messages: Vec<String> = gate_host
        .world_session()
        .unwrap()
        .chat_view()
        .messages
        .into_iter()
        .map(|m| m.text)
        .collect();
    assert!(
        messages
            .iter()
            .any(|t| t.contains("Select a player to trade with.")),
        "expected trade gate system notice, got {messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|t| t.contains("Storage is only available at a storage NPC.")),
        "expected storage gate system notice, got {messages:?}"
    );

    // SwitchToggle mode semantics for overhead, host flags, and trade_auto_reject.
    let mut sw_host = world_host(&vfs);
    for (target, initial, read) in [
        ("showplayermana", true, 0usize),
        ("showplayernumber", true, 1),
        ("switch", false, 2),
        ("combat", false, 3),
        ("showplayername", true, 4),
        ("showplayerlife", true, 5),
        ("trade", false, 6),
    ] {
        let read_val = |host: &ScreenHost| -> bool {
            match read {
                0 => host.overhead_display_options().unwrap().show_player_mana,
                1 => host.overhead_display_options().unwrap().show_player_number,
                2 => host.switch_assist_enabled(),
                3 => host.combat_stance_enabled(),
                4 => host.overhead_display_options().unwrap().show_player_name,
                5 => host.overhead_display_options().unwrap().show_player_life,
                6 => host.world_session().unwrap().trade_auto_reject(),
                _ => unreachable!(),
            }
        };
        assert_eq!(read_val(&sw_host), initial, "{target} initial");

        let off_script = format!("Switch([[{target}]], 0)");
        assert!(run_script(&mut sw_host, &off_script, 100).consumed);
        assert!(!read_val(&sw_host), "{target} after mode 0");

        assert!(run_script(&mut sw_host, &off_script, 110).consumed);
        assert!(
            !read_val(&sw_host),
            "{target} stays false after repeated mode 0"
        );

        let on_script = format!("Switch([[{target}]], 1)");
        assert!(run_script(&mut sw_host, &on_script, 120).consumed);
        assert!(read_val(&sw_host), "{target} after mode 1");

        let toggle_script = format!("Switch([[{target}]])");
        assert!(run_script(&mut sw_host, &toggle_script, 130).consumed);
        assert!(
            !read_val(&sw_host),
            "{target} toggled to false after None mode"
        );

        assert!(run_script(&mut sw_host, &toggle_script, 140).consumed);
        assert!(
            read_val(&sw_host),
            "{target} toggled to true after None mode"
        );
    }

    // Switch("pk") stays owned by TASK-18-09 (explicit mode 2 must not be collapsed by next_bool).
    let mut pk_host = world_host(&vfs);
    feed_s2c(
        &mut pk_host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    let _ = pk_host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets();
    assert!(run_script(&mut pk_host, "Switch([[pk]], 2)", 200).consumed);
    let outbound = pk_host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets();
    assert_eq!(
        outbound,
        vec![ClientPacket::Pk(C2sPkCommand::switch_mode(2, 0))]
    );
}

#[test]
fn world_mouse_shortcut_dispatches_on_viewport_and_respects_hud_capture() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 8 };

    // Custom HUD window at (0,0,220,150) with a Lua `AddCommand` button (`exec_script` path)
    // and a plain `Open([[items]])` button to verify F4 visibility toggles.
    let hud_doc = parse_layout(
        b"[Main]\n\
          ._WndType=WndWindow\n\
          Left=0\n\
          Top=0\n\
          Width=220\n\
          Height=150\n\
          \n\
          [BtnBindM]\n\
          ._WndType=WndButton\n\
          ._Parent=Main\n\
          Left=10\n\
          Top=10\n\
          Width=180\n\
          Height=28\n\
          Script=AddCommand(\"MButton\", \"\", \"Open([[items]])\")\n",
        CUSTOM_SCRIPT_PANEL_HASH,
    );
    let mut host = world_host_with_extra(&vfs, Some(hud_doc));
    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(3, 3).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 0,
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
            field_27: 100,
            mana: 100,
            field_2f: 0,
            attr_11_raw: 100,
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
            name: "LocalHero".to_owned(),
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
        session.sim.world.local_skills.apply_learned_level(1, 1);
        assert!(session.select_skill(1));
        let _ = session.drain_outbound_packets();
    }
    host.tick(10);

    // Bind `MButton` via widget `exec_script` (`ScriptAction::Run`) on the HUD button.
    let bind_click = click_at(&mut host, 60.0, 24.0, 20, &metrics);
    assert!(bind_click.consumed);
    assert!(host.drain_scripts().is_empty());

    // Also exercise `apply_shortcut_ini` for `MButton`, `Shift + MButton`, `F4`, and default
    // `LButton`/`RButton` (`apply_shortcut_ini` replaces the active command table).
    assert!(host
        .apply_shortcut_ini(
            "[ScriptAuto]\nVersion=5\n0=AddCommand(\"MButton\", \"\", \"Open([[items]])\")\n1=AddCommand(\"Shift + MButton\", \"\", \"Open([[items]])\")\n2=AddCommand(\"F4\", \"\", \"Open([[items]])\")\n3=AddCommand(\"LButton\", \"\", \"Mouse_Action()\")\n4=AddCommand(\"RButton\", \"\", \"Mouse_Force1()\")\n"
        )
        .expect("apply_shortcut_ini"));

    let viewport_pt = (720.0f32, 520.0f32);
    assert!(
        !host
            .shell()
            .is_input_consumed_at(jx2_ui::PointI::from(viewport_pt)),
        "chosen viewport point must not be covered by HUD"
    );

    // 1. World-viewport middle-click triggers bound `Open([[items]])` and opens F4.
    let m_down_vp = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Middle,
            logical: viewport_pt,
        },
        50,
        &metrics,
    );
    assert!(m_down_vp.consumed);
    assert_eq!(m_down_vp.opened, Some(F4_INVENTORY_HASH));
    assert!(screen_hashes(&host).contains(&F4_INVENTORY_HASH));

    // 2. Clicking on an open HUD/panel widget does NOT trigger the mouse shortcut.
    let f4_root_rect = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == F4_INVENTORY_HASH)
            .expect("F4 open");
        let w = screen.tree.widget(screen.root).expect("F4 root widget");
        w.absolute
    };
    let hud_click_pt = (
        (f4_root_rect.x + f4_root_rect.width / 2) as f32,
        (f4_root_rect.y + f4_root_rect.height / 2) as f32,
    );
    // Close F4 via F4 hotkey, then middle-click on the persistent custom HUD window -> stays closed.
    let close_f4 = press_key(&mut host, KeyCode::F4, 60, &metrics);
    assert_eq!(close_f4.closed, Some(F4_INVENTORY_HASH));
    assert!(!screen_hashes(&host).contains(&F4_INVENTORY_HASH));

    let m_down_hud = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Middle,
            logical: (60.0, 24.0),
        },
        70,
        &metrics,
    );
    assert!(!screen_hashes(&host).contains(&F4_INVENTORY_HASH));
    assert_eq!(m_down_hud.opened, None);

    // With F4 open, middle-clicking inside F4's panel must not toggle F4 closed via shortcut.
    let reopen_f4 = press_key(&mut host, KeyCode::F4, 80, &metrics);
    assert_eq!(reopen_f4.opened, Some(F4_INVENTORY_HASH));
    let m_down_f4_panel = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Middle,
            logical: hud_click_pt,
        },
        90,
        &metrics,
    );
    assert_eq!(m_down_f4_panel.closed, None);
    assert!(screen_hashes(&host).contains(&F4_INVENTORY_HASH));
    let close_f4_again = press_key(&mut host, KeyCode::F4, 100, &metrics);
    assert_eq!(close_f4_again.closed, Some(F4_INVENTORY_HASH));

    // 3. Default `LButton` viewport click executes direct viewport action without double-firing
    // and without running `Open` from mouse shortcuts.
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: viewport_pt,
        },
        110,
        &metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: viewport_pt,
        },
        111,
        &metrics,
    );
    assert!(!screen_hashes(&host).contains(&F4_INVENTORY_HASH));
    let left_packets = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(
        left_packets.len(),
        1,
        "default LButton viewport click must emit exactly one action, got {left_packets:?}"
    );
    assert!(matches!(left_packets[0], ClientPacket::NpcCommandSync(_)));

    // 4. Default `RButton` viewport click casts right-skill once (no `Mouse_Force1` double-fire).
    let r_down_vp = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Right,
            logical: viewport_pt,
        },
        120,
        &metrics,
    );
    assert!(r_down_vp.consumed);
    assert!(!screen_hashes(&host).contains(&F4_INVENTORY_HASH));
    let right_packets = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(
        right_packets.len(),
        1,
        "default RButton viewport click must cast exactly once, got {right_packets:?}"
    );
    assert!(matches!(right_packets[0], ClientPacket::NpcCommandSync(_)));
}
