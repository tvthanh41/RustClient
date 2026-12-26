use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_script::{ScriptHostCommand, ScriptVm, ShortcutRuntime};
use jx2_vfs::{FindFileMode, VfsConfig, VirtualFileSystem};
use mlua::Value;

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(1);

struct TempVfsDir {
    path: PathBuf,
}

impl TempVfsDir {
    fn new(label: &str) -> Self {
        let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "jx2_script_parity_test_{}_{}_{}",
            label,
            std::process::id(),
            id
        ));
        fs::create_dir_all(&dir).expect("temp test dir should be created");
        Self { path: dir }
    }

    fn write_bytes(&self, rel_path: &str, bytes: &[u8]) {
        let full_path = self.path.join(rel_path);
        if let Some(parent) = full_path.parent() {
            fs::create_dir_all(parent).expect("parent dir should be created");
        }
        fs::write(&full_path, bytes).expect("test file should be written");
    }
}

impl Drop for TempVfsDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn lua4_tag_methods_and_upvalues_execute_and_sandbox_remains_intact() {
    let vm = ScriptVm::new().expect("default VM should initialize");
    vm.exec_chunk(
        "lua4_tags_and_upvalues",
        br#"
            assert(os == nil and io == nil and package == nil and debug == nil and coroutine == nil)

            local base_methods = {
                greet = function(self) return "hi:" .. self.name end,
            }
            local t = newtag()
            local prev = settagmethod(t, "index", function(tbl, key)
                return %base_methods[key]
            end)
            assert(prev == nil)
            assert(gettagmethod(t, "index") ~= nil)

            local writes = {}
            settagmethod(t, "settable", function(tbl, k, v)
                %writes[k] = v
                rawset(tbl, k, v)
            end)

            local obj = { name = "JX2" }
            settag(obj, t)
            assert(tag(obj) == t)
            assert(obj:greet() == "hi:JX2")

            obj.level = 99
            assert(writes.level == 99 and obj.level == 99)

            local vec_tag = newtag()
            settagmethod(vec_tag, "add", function(a, b)
                return settag({ x = a.x + b.x, y = a.y + b.y }, %vec_tag)
            end)
            local v1 = settag({ x = 3, y = 4 }, vec_tag)
            local v2 = settag({ x = 7, y = 6 }, vec_tag)
            local v3 = v1 + v2
            assert(v3.x == 10 and v3.y == 10 and tag(v3) == vec_tag)

            -- Modulo operator next to upvalues and expressions must keep working.
            local divisor = 4
            local rem_fn = function(val) return val % %divisor end
            assert(rem_fn(11) == 3)
        "#,
    )
    .expect("Lua 4.0 tag methods and upvalues should execute cleanly");

    let globals = vm.lua().globals();
    for forbidden in [
        "os",
        "io",
        "package",
        "debug",
        "coroutine",
        "dofile",
        "loadfile",
    ] {
        let v: Value = globals.get(forbidden).unwrap();
        assert!(matches!(v, Value::Nil), "{forbidden} must remain nil");
    }
}

#[test]
fn runtime_replaces_10_stubs_with_state_and_emits_topscore() {
    let mut rt = ShortcutRuntime::new().expect("runtime init");
    rt.set_recent_player_name("Alice");
    rt.set_current_channel_name("World");

    let cmds = rt
        .exec_script(
            r#"
            assert(OpenWindow == nil)
            assert(PlaySound == nil)
            assert(GetRecentPlayerName() == "Alice")
            assert(GetCurrentChannelName() == "World")

            SetEmote("0", "/88", "cheers", "extra", 7)
            ShowWindow("Chat", 1)
            ShowWindow("MiniMap", 0)
            SetChatFontSize(16)
            SetChannelTextColor("World", 255, 220, 180)
            SetMeTextColor("255,255,0", "0,0,0")
            SetFriendTextColor("0,255,128", "0,0,0")
            SetStrangerTextColor("200,200,200", "0,0,0")
            ShowTopScore()
            "#,
        )
        .expect("all 10 state-backed globals should execute");

    assert_eq!(
        cmds,
        vec![ScriptHostCommand::OpenWindow {
            target: "topscore".to_owned(),
            args: Vec::new(),
        }]
    );

    let ui = rt.ui_state();
    assert_eq!(ui.recent_player_name, "Alice");
    assert_eq!(ui.current_channel_name, "World");
    assert_eq!(ui.chat_font_size, 16);
    assert_eq!(ui.window_visibility.get("Chat"), Some(&true));
    assert_eq!(ui.window_visibility.get("MiniMap"), Some(&false));
    assert_eq!(
        ui.channel_text_colors.get("World"),
        Some(&("255,220,180".to_owned(), "0,0,0".to_owned()))
    );
    assert_eq!(
        ui.me_text_color,
        Some(("255,255,0".to_owned(), "0,0,0".to_owned()))
    );
    assert_eq!(
        ui.friend_text_color,
        Some(("0,255,128".to_owned(), "0,0,0".to_owned()))
    );
    assert_eq!(
        ui.stranger_text_color,
        Some(("200,200,200".to_owned(), "0,0,0".to_owned()))
    );
    assert_eq!(ui.top_score_shown_count, 1);
    let emote = ui.emotes.get("0").expect("emote '0' recorded");
    assert_eq!(emote.command, "/88");
    assert_eq!(emote.message, "cheers");
    assert_eq!(emote.extra.as_deref(), Some("extra"));
    assert_eq!(emote.flag, 7);
}

#[test]
fn kluascript_tabfile_inifile_and_world_globals_execute_against_vfs() {
    let dir = TempVfsDir::new("kluascript_vfs");
    dir.write_bytes(
        "settings/sample.txt",
        b"Id\tName\tCost\r\n101\tSword\t500\r\n102\tShield\t350\r\n",
    );
    dir.write_bytes(
        "settings/sample.ini",
        b"[Arena]\r\nEnabled=1\r\nTitle=SongJin\r\n",
    );
    dir.write_bytes(
        "script/test_entry.lua",
        br#"
        local ok_tab = TabFile_Load("\\settings\\sample.txt")
        assert(ok_tab == 1)
        assert(TabFile_GetRowCount("\\settings\\sample.txt") == 3)
        assert(TabFile_GetColCount("\\settings\\sample.txt") == 3)
        assert(TabFile_GetData("\\settings\\sample.txt", 2, 2) == "Sword")
        assert(TabFile_GetData("\\settings\\sample.txt", 3, "Cost") == "350")
        assert(TabFile_GetData("\\settings\\sample.txt", 9, 1, "fallback") == "fallback")
        assert(TabFile_Unload("\\settings\\sample.txt") == 1)
        assert(TabFile_GetRowCount("\\settings\\sample.txt") == 0)

        local ok_ini = IniFile_Load("\\settings\\sample.ini")
        assert(ok_ini == 1)
        assert(IniFile_GetData("\\settings\\sample.ini", "Arena", "Enabled") == "1")
        assert(IniFile_GetData("\\settings\\sample.ini", "Arena", "Title") == "SongJin")
        assert(IniFile_GetData("\\settings\\sample.ini", "Arena", "Missing", "def") == "def")
        assert(IniFile_Unload("\\settings\\sample.ini") == 1)

        local x, y, map_id = GetPos()
        assert(x == 1600 and y == 3200 and map_id == 200)
        Say("Hello villager")
        Talk(2, "First page", "Second page")
        PlaySFX(13, 0, 0, 0)
        AddLocalNews("Arena round started!")
        OpenUi("battlefield")
        "#,
    );

    let vfs = Arc::new(
        VirtualFileSystem::init(VfsConfig {
            root_dir: dir.path.clone(),
            package_ini_name: "package.ini".to_owned(),
            find_mode: FindFileMode::DiskFirst,
        })
        .expect("VFS init"),
    );

    let mut rt = ShortcutRuntime::new().expect("runtime init");
    rt.bind_vfs(Arc::clone(&vfs));
    rt.set_player_pos(1600, 3200, 200);

    let cmds = rt
        .load_vfs_script(&vfs, "\\script\\test_entry.lua")
        .expect("VFS script using KLuaScript globals must succeed");

    assert_eq!(
        cmds,
        vec![ScriptHostCommand::OpenWindow {
            target: "battlefield".to_owned(),
            args: Vec::new(),
        }]
    );

    let ws = rt.world_state();
    assert_eq!(ws.say_log, vec!["Hello villager".to_owned()]);
    assert_eq!(
        ws.talk_log,
        vec![vec!["First page".to_owned(), "Second page".to_owned()]]
    );
    assert_eq!(ws.local_news, vec!["Arena round started!".to_owned()]);
    assert_eq!(ws.played_sfx.len(), 1);
    assert_eq!(ws.played_sfx[0].sfx_id, 13);
}

#[test]
fn real_client_ktabfile_and_globalfunctions_load_when_present() {
    let client_dir = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    if !client_dir.join("data").is_dir() {
        return;
    }

    let vfs = Arc::new(
        VirtualFileSystem::init(VfsConfig {
            root_dir: client_dir.to_path_buf(),
            package_ini_name: "package.ini".to_owned(),
            find_mode: FindFileMode::PakFirst,
        })
        .expect("mount real client package.ini"),
    );

    let mut rt = ShortcutRuntime::new().expect("runtime init");
    rt.bind_vfs(Arc::clone(&vfs));

    assert!(
        vfs.read_file("\\script\\class\\ktabfile.lua").is_ok(),
        "real \\script\\class\\ktabfile.lua must be readable when client data dir is present"
    );
    rt.load_vfs_script(&vfs, "\\script\\class\\ktabfile.lua")
        .expect("real \\script\\class\\ktabfile.lua must load without UnsupportedLua4Upvalue");
    assert!(
        vfs.read_file("\\script\\lib\\globalfunctions.lua").is_ok(),
        "real \\script\\lib\\globalfunctions.lua must be readable when client data dir is present"
    );
    rt.load_vfs_script(&vfs, "\\script\\lib\\globalfunctions.lua")
        .expect("real \\script\\lib\\globalfunctions.lua must load cleanly");
}

#[test]
fn tabfile_and_inifile_load_reject_path_traversal_drive_prefix_and_nul() {
    let dir = TempVfsDir::new("tab_ini_traversal");
    dir.write_bytes("escape.txt", b"Id\tSecret\r\n1\tLeaked\r\n");
    dir.write_bytes("escape.ini", b"[Sec]\r\nKey=Leaked\r\n");
    let vfs_root = dir.path.join("root");
    fs::create_dir_all(&vfs_root).expect("vfs root dir");

    let vfs = Arc::new(
        VirtualFileSystem::init(VfsConfig {
            root_dir: vfs_root,
            package_ini_name: "package.ini".to_owned(),
            find_mode: FindFileMode::DiskFirst,
        })
        .expect("VFS init"),
    );

    let mut rt = ShortcutRuntime::new().expect("runtime init");
    rt.bind_vfs(Arc::clone(&vfs));

    rt.exec_script(
        r#"
        assert(TabFile_Load("..\\escape.txt") == 0)
        assert(TabFile_Load(" .. \\escape.txt") == 0)
        assert(TabFile_Load(" /.. /escape.txt") == 0)
        assert(TabFile_Load("C:\\escape.txt") == 0)
        assert(TabFile_Load("C:escape.txt") == 0)
        assert(TabFile_Load("settings\\sub\0.txt") == 0)

        assert(IniFile_Load("..\\escape.ini") == 0)
        assert(IniFile_Load(" .. \\escape.ini") == 0)
        assert(IniFile_Load(" /.. /escape.ini") == 0)
        assert(IniFile_Load("C:\\escape.ini") == 0)
        assert(IniFile_Load("C:escape.ini") == 0)
        assert(IniFile_Load("settings\\sub\0.ini") == 0)
        "#,
    )
    .expect("unsafe TabFile_Load / IniFile_Load paths must all return 0");
}

#[test]
fn bound_vfs_include_executes_inside_exec_script_and_clears_on_unbind() {
    let dir = TempVfsDir::new("bound_vfs_include");
    dir.write_bytes("inc.lua", b"INC_VAL = 42\n");

    let vfs = Arc::new(
        VirtualFileSystem::init(VfsConfig {
            root_dir: dir.path.clone(),
            package_ini_name: "package.ini".to_owned(),
            find_mode: FindFileMode::DiskFirst,
        })
        .expect("VFS init"),
    );

    let mut rt = ShortcutRuntime::new().expect("runtime init");
    rt.bind_vfs(vfs);
    assert!(rt
        .exec_script("Include('\\\\inc.lua'); assert(INC_VAL == 42)")
        .is_ok());

    rt.unbind_vfs();
    assert!(rt.exec_script("assert(Include == nil)").is_ok());
    assert!(rt.exec_script("Include('\\\\inc.lua')").is_err());
}

#[test]
fn kluascript_20_client_closure_bindings_and_open_window_args() {
    let mut rt = ShortcutRuntime::new().expect("runtime init");
    rt.set_player_pos(1600, 3200, 200);
    {
        let mut ws = rt.world_state_mut();
        ws.subsystem_open.insert(11, true);
        ws.special_system_open.insert(1, true);
        ws.task_values.insert(701, 42);
        ws.popur_points = 500;
        ws.pending_client_number = 77;
    }

    let cmds = rt
        .exec_script(
            r#"
            Open("help", "topic", 2)

            assert(nothing() == 0)
            assert(no("ignored") == 0)

            local map_id, cx, cy = CL_GetWorldPos()
            assert(map_id == 200 and cx == 1600 and cy == 3200)
            local gx, gy, gmap = GetWorldPos()
            assert(gx == 1600 and gy == 3200 and gmap == 200)

            assert(GetBit(5, 0) == 0)
            assert(GetBit(5, 1) == 1)
            assert(GetBit(5, 2) == 0)
            assert(GetBit(5, 3) == 1)
            assert(GetBit(-2147483648, 32) == 1)
            assert(GetBit(-2147483648, 33) == 0)
            assert(GetBit(5) == 0)

            assert(SetBit(5, 0, 1) == 5)
            assert(SetBit(5, 33, 1) == 5)
            assert(SetBit(5, 2, 1) == 7)
            assert(SetBit(7, 2, 0) == 5)
            assert(SetBit(7, 2, 2) == 5)
            assert(SetBit(0, 32, 1) == -2147483648)
            assert(SetBit(-2147483648, 32, 0) == 0)

            assert(GetByte(0x12345678, 0) == 0)
            assert(GetByte(0x12345678, 1) == 0x78)
            assert(GetByte(0x12345678, 4) == 0x12)
            assert(GetByte(0x12345678, 5) == 0)
            assert(GetByte(0x12345678) == 0)

            assert(SetByte(0x12345678, 0, 0xAB) == 0x12345678)
            assert(SetByte(0x12345678, 5, 0xAB) == 0x12345678)
            assert(SetByte(0x12345678, 1, 0x1AB) == 0x123456AB)
            assert(SetByte(0x12345678, 4, 0xCD) == -852208008)

            assert(IsSubSystemOpen(11) == 1)
            assert(IsSubSystemOpen(12) == 0)
            assert(IsSubSystemOpen() == 0)
            assert(IsSpecialSystemOpen(1) == 1)
            assert(IsSpecialSystemOpen(2) == 0)
            assert(IsSpecialSystemOpen() == 0)

            assert(GetTask(701) == 42)
            assert(GetTask(999) == 0)
            assert(GetTask() == 0)
            assert(GetPopur() == 500)
            assert(AskClientForNumber("Enter amount") == 77)
            assert(ReadBook(10) == 0)
            assert(ReadBookApp(20) == 0)
            assert(ExchangePopurPoint(30) == 0)
            assert(ExchangePopurPoint(15) == 0)

            Chat("World", "hello")
            UpdateWindow("MiniMap", 0)
            UpdateWindow("TaskTrace")
            ReloadUI()
            ReloadUI()
            SendScript2VM("Ping()")
            "#,
        )
        .expect("20 KLuaScript bindings should execute cleanly");

    assert_eq!(
        cmds,
        vec![ScriptHostCommand::OpenWindow {
            target: "help".to_owned(),
            args: vec!["topic".to_owned(), "2".to_owned()],
        }]
    );

    rt.set_player_map_id(305);
    rt.exec_script(
        r#"
        local map_id, cx, cy = CL_GetWorldPos()
        assert(map_id == 305 and cx == 1600 and cy == 3200)
        local gx, gy, gmap = GetWorldPos()
        assert(gx == 1600 and gy == 3200 and gmap == 305)
        "#,
    )
    .expect("set_player_map_id must update both CL_GetWorldPos and GetWorldPos");

    let ws = rt.world_state();
    assert_eq!(ws.player_pos, (1600, 3200, 305));
    assert_eq!(ws.subsystem_open.get(&11), Some(&true));
    assert_eq!(ws.special_system_open.get(&1), Some(&true));
    assert_eq!(ws.task_values.get(&701), Some(&42));
    assert_eq!(ws.popur_points, 500);
    assert_eq!(ws.pending_client_number, 77);
    assert_eq!(ws.client_input_prompts, vec!["Enter amount".to_owned()]);
    assert_eq!(
        ws.book_reads,
        vec![("ReadBook".to_owned(), 10), ("ReadBookApp".to_owned(), 20)]
    );
    assert_eq!(ws.exchanged_popur_points, 45);
    assert_eq!(ws.chat_log, vec![("World".to_owned(), "hello".to_owned())]);
    assert_eq!(ws.window_updates.get("MiniMap"), Some(&false));
    assert_eq!(ws.window_updates.get("TaskTrace"), Some(&true));
    assert_eq!(ws.reload_ui_requests, 2);
    assert_eq!(ws.vm_script_queue, vec!["Ping()".to_owned()]);
}

#[test]
fn real_pak_client_closure_scripts_load_and_invoke_functions_when_present() {
    let client_dir = std::env::var_os("JX2_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"));
    if !client_dir.join("data").is_dir() {
        return;
    }

    let vfs = Arc::new(
        VirtualFileSystem::init(VfsConfig {
            root_dir: client_dir.clone(),
            package_ini_name: "package.ini".to_owned(),
            find_mode: FindFileMode::PakFirst,
        })
        .expect("mount real client package.ini"),
    );

    let new_rt = || {
        let mut rt = ShortcutRuntime::new().expect("runtime init");
        rt.bind_vfs(Arc::clone(&vfs));
        rt
    };

    {
        let mut rt = new_rt();
        rt.load_autoexec_from_vfs(&vfs)
            .expect("load \\Ui\\autoexec.lua");
        let esc = jx2_script::ShortcutRegistry::parse_key("Esc").unwrap();
        let space = jx2_script::ShortcutRegistry::parse_key("Space").unwrap();
        assert_eq!(
            rt.trigger_key(esc).unwrap(),
            vec![ScriptHostCommand::OpenWindow {
                target: "system".to_owned(),
                args: Vec::new(),
            }]
        );
        assert_eq!(
            rt.trigger_key(space).unwrap(),
            vec![ScriptHostCommand::PickNearest]
        );
    }

    {
        let mut rt = new_rt();
        rt.load_vfs_script(&vfs, "\\script\\class\\ktabfile.lua")
            .expect("load ktabfile.lua");
        rt.exec_script(
            "local t = tonumbertable('1,2,3', ','); assert(getn(t) == 3 and t[1] == 1 and t[3] == 3)",
        )
        .expect("invoke tonumbertable");
    }

    {
        let mut rt = new_rt();
        rt.load_vfs_script(&vfs, "\\script\\lib\\globalfunctions.lua")
            .expect("load globalfunctions.lua");
        rt.exec_script("assert(gf_MinMax(15, 0, 10) == 10 and gf_GetDistance(0, 0, 3, 4) == 5)")
            .expect("invoke gf_MinMax and gf_GetDistance");
    }

    {
        let mut rt = new_rt();
        rt.world_state_mut().popur_points = 500;
        rt.load_vfs_script(&vfs, "\\script\\global\\book_function.lua")
            .expect("load book_function.lua");
        rt.exec_script("ReadNormalBook(); AddPoint(10)")
            .expect("invoke ReadNormalBook and AddPoint");
        assert!(!rt.world_state().client_input_prompts.is_empty());
        assert_eq!(
            rt.world_state().book_reads,
            vec![("ReadBook".to_owned(), 10)]
        );
    }

    {
        let mut rt = new_rt();
        rt.load_vfs_script(&vfs, "\\script\\ui\\uimanage.lua")
            .expect("load uimanage.lua");
        rt.exec_script("local c = UiManager:GetClass('topscore'); assert(c.UIGROUP == 'topscore')")
            .expect("invoke UiManager:GetClass");
    }

    {
        let mut rt = new_rt();
        rt.set_player_pos(1600, 3200, 200);
        rt.load_vfs_script(&vfs, "\\script\\action\\location.lua")
            .expect("load location.lua");
        rt.exec_script(
            "assert(getn(keys) > 0); local loc = getLocation(keys[1]); assert(type(loc) == 'table' and type(loc[1]) == 'number')",
        )
        .expect("invoke getLocation");
    }

    {
        let mut rt = new_rt();
        rt.load_vfs_script(&vfs, "\\script\\misc\\topscore.lua")
            .expect("load topscore.lua");
        rt.exec_script(
            "local s = setTitleFormat('Name Score'); assert(strfind(s, \"OnChangeSortType('Name')\", 1, 1) ~= nil)",
        )
        .expect("invoke setTitleFormat");
    }

    let script_pak_path = client_dir.join("data").join("script.pak");
    if script_pak_path.is_file() {
        let pak = jx2_vfs::PakArchive::open(&script_pak_path).expect("open script.pak");

        {
            let bytes = pak
                .read_file("\\script\\global\\mail.lua")
                .expect("read mail.lua from script.pak");
            let mut rt = new_rt();
            rt.load_autoexec_bytes(&bytes).expect("load mail.lua");
            rt.exec_script("show_help()").expect("invoke show_help");
            assert!(!rt.world_state().talk_log.is_empty());
        }

        {
            let bytes = pak
                .read_file("\\script\\global\\collection.lua")
                .expect("read collection.lua from script.pak");
            let mut rt = new_rt();
            let err = rt.load_autoexec_bytes(&bytes).expect_err(
                "shipped collection.lua has unescaped quotes on lines 28/29/38/39/48/70 and must be rejected",
            );
            assert!(
                matches!(
                    err,
                    jx2_script::ScriptError::Lua(mlua::Error::SyntaxError { .. })
                ),
                "expected Lua syntax error for shipped collection.lua, got: {err}"
            );
            assert!(rt.world_state().say_log.is_empty());
        }

        {
            let bytes = pak
                .read_file("\\script\\system_switch_config.lua")
                .expect("read system_switch_config.lua from script.pak");
            let mut rt = new_rt();
            {
                let mut ws = rt.world_state_mut();
                ws.subsystem_open.insert(11, true);
                ws.special_system_open.insert(1, true);
            }
            rt.load_autoexec_bytes(&bytes)
                .expect("load system_switch_config.lua");
            rt.exec_script(
                "assert(Is3v3SystemOpen() == 1 and IsTongMeleeSystemOpen() == 0 and IsKsGMSystemOpen() == 1)",
            )
            .expect("invoke system switch helpers");
        }
    }
}
