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
            target: "topscore".to_owned()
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
            target: "battlefield".to_owned()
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
