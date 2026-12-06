use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use jx2_app::config::AppConfig;
use jx2_screens::bishop_session::RealmEntry;
use jx2_screens::install_root::{
    game_serv_port, load_login_realms, parse_connectings_ini, InstallRoot, DEFAULT_GAME_SERV_PORT,
};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(name: &str) -> Self {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "jx2_screens_install_root_{name}_{}_{seq}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn install_root_prefers_env_client_dir_over_exe_dir_and_cwd() {
    let temp = TempDirGuard::new("prefers_client_dir");
    let client_dir = temp.path().join("client");
    let data_sub = client_dir.join("Data");
    let other_data_dir = temp.path().join("other_data");
    let exe_dir = temp.path().join("exe");
    let cwd = temp.path().join("cwd");

    fs::create_dir_all(&data_sub).unwrap();
    fs::write(data_sub.join("font.pak"), b"").unwrap();
    fs::create_dir_all(&other_data_dir).unwrap();
    fs::create_dir_all(&exe_dir).unwrap();
    fs::write(exe_dir.join("package.ini"), b"[Package]\n").unwrap();
    fs::create_dir_all(&cwd).unwrap();
    fs::write(cwd.join("config.ini"), b"[Client]\n").unwrap();

    let resolved = InstallRoot::resolve(
        Some(client_dir.clone()),
        Some(other_data_dir),
        Some(exe_dir.clone()),
        cwd.clone(),
    );
    assert_eq!(resolved.root_dir(), client_dir.as_path());
    assert_eq!(resolved.data_dir(), Some(data_sub.as_path()));
    assert_eq!(resolved.font_dir(), Some(data_sub));

    // Empty and whitespace-only env strings must be ignored.
    let whitespace_ignored = InstallRoot::resolve(
        Some(PathBuf::from("   ")),
        Some(PathBuf::from("")),
        Some(exe_dir.clone()),
        cwd,
    );
    assert_eq!(whitespace_ignored.root_dir(), exe_dir.as_path());
    assert_eq!(whitespace_ignored.data_dir(), None);
}

#[test]
fn install_root_handles_data_dir_with_mixed_case_and_flat_paks() {
    let temp = TempDirGuard::new("data_dir");

    // 1) Mixed-case `Data` with parent holding `config.ini` promotes parent to root_dir.
    let root_with_marker = temp.path().join("client_a");
    let mixed_data = root_with_marker.join("Data");
    fs::create_dir_all(&mixed_data).unwrap();
    fs::write(root_with_marker.join("config.ini"), b"[Client]\n").unwrap();
    fs::write(mixed_data.join("font.pak"), b"").unwrap();

    let resolved_parent = InstallRoot::resolve(
        None,
        Some(mixed_data.clone()),
        None,
        temp.path().join("unused_cwd"),
    );
    assert_eq!(resolved_parent.root_dir(), root_with_marker.as_path());
    assert_eq!(resolved_parent.data_dir(), Some(mixed_data.as_path()));

    // 2) Relative `PathBuf::from("data")` resolves its parent against `cwd`.
    let cwd_with_marker = temp.path().join("client_cwd");
    fs::create_dir_all(&cwd_with_marker).unwrap();
    fs::write(cwd_with_marker.join("package.ini"), b"[Package]\n").unwrap();

    let resolved_rel = InstallRoot::resolve(
        None,
        Some(PathBuf::from("data")),
        None,
        cwd_with_marker.clone(),
    );
    assert_eq!(resolved_rel.root_dir(), cwd_with_marker.as_path());
    assert_eq!(resolved_rel.data_dir(), Some(Path::new("data")));

    // 3) Flat PAK directory (no parent markers) keeps dir as both root_dir and data_dir.
    let flat_paks = temp.path().join("flat_paks");
    fs::create_dir_all(&flat_paks).unwrap();
    fs::write(flat_paks.join("shiina.pak"), b"").unwrap();

    let resolved_flat = InstallRoot::resolve(None, Some(flat_paks.clone()), None, cwd_with_marker);
    assert_eq!(resolved_flat.root_dir(), flat_paks.as_path());
    assert_eq!(resolved_flat.data_dir(), Some(flat_paks.as_path()));
    assert_eq!(resolved_flat.legacy_pak_dir(), Some(flat_paks));
}

#[test]
fn install_root_uses_exe_dir_when_package_ini_or_data_present_ignoring_cwd() {
    let temp = TempDirGuard::new("exe_dir");
    let cwd = temp.path().join("cwd");
    fs::create_dir_all(cwd.join("data")).unwrap();
    fs::write(cwd.join("package.ini"), b"[Package]\n").unwrap();

    // Case A: exe_dir has EopiVip.ini
    let exe_pkg = temp.path().join("exe_pkg");
    fs::create_dir_all(&exe_pkg).unwrap();
    fs::write(exe_pkg.join("EopiVip.ini"), b"[Package]\n").unwrap();
    let resolved_pkg = InstallRoot::resolve(None, None, Some(exe_pkg.clone()), cwd.clone());
    assert_eq!(resolved_pkg.root_dir(), exe_pkg.as_path());
    assert_eq!(resolved_pkg.data_dir(), None);

    // Case B: exe_dir has only a `data/` directory
    let exe_data_only = temp.path().join("exe_data_only");
    fs::create_dir_all(exe_data_only.join("Data")).unwrap();
    let resolved_data = InstallRoot::resolve(None, None, Some(exe_data_only.clone()), cwd);
    assert_eq!(resolved_data.root_dir(), exe_data_only.as_path());
    assert_eq!(
        resolved_data.data_dir(),
        Some(exe_data_only.join("Data").as_path())
    );
}

#[test]
fn install_root_falls_back_to_cwd_when_exe_dir_has_no_client_files() {
    let temp = TempDirGuard::new("cwd_fallback");
    let exe_dir = temp.path().join("target_debug");
    let cwd = temp.path().join("game_root");
    let cwd_data = cwd.join("data");
    fs::create_dir_all(&exe_dir).unwrap();
    fs::write(exe_dir.join("unrelated.txt"), b"hello").unwrap();
    fs::create_dir_all(&cwd_data).unwrap();
    fs::write(cwd_data.join("ui.pak"), b"").unwrap();

    let resolved = InstallRoot::resolve(None, None, Some(exe_dir), cwd.clone());
    assert_eq!(resolved.root_dir(), cwd.as_path());
    assert_eq!(resolved.data_dir(), Some(cwd_data.as_path()));
    assert_eq!(resolved.legacy_pak_dir(), Some(cwd_data));
}

#[test]
fn install_root_resolves_package_ini_and_userdata_case_insensitively() {
    let temp = TempDirGuard::new("case_insensitive");
    let root = temp.path().join("client");
    let userdata = root.join("userdata");
    let logs = root.join("Logs");
    let data = root.join("Data");
    let settings = root.join("Settings");
    fs::create_dir_all(&userdata).unwrap();
    fs::create_dir_all(&logs).unwrap();
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&settings).unwrap();

    fs::write(root.join("package.ini"), b"[Package]\n").unwrap();
    fs::write(root.join("eopivip.ini"), b"[Package]\n").unwrap();
    fs::write(root.join("Config.INI"), b"[Client]\n").unwrap();
    fs::write(userdata.join("Shortcuts.INI"), b"[ScriptAuto]\n").unwrap();
    fs::write(data.join("Font.pak"), b"").unwrap();
    fs::write(data.join("Shiina.PAK"), b"").unwrap();
    fs::write(settings.join("Connectings.ini"), b"[Region_0]\n").unwrap();

    let install = InstallRoot::resolve(Some(root.clone()), None, None, temp.path().to_path_buf());
    assert_eq!(
        install.package_ini(),
        Some((root.clone(), "eopivip.ini".to_string()))
    );
    assert_eq!(install.config_ini_path(), root.join("Config.INI"));
    assert_eq!(install.user_data_dir(), userdata);
    assert_eq!(install.shortcuts_ini_path(), userdata.join("Shortcuts.INI"));
    assert_eq!(install.logs_dir(), logs);
    assert_eq!(install.font_dir(), Some(data.clone()));
    assert_eq!(install.legacy_pak_dir(), Some(data));
    assert_eq!(
        install.connectings_ini_path(),
        Some(settings.join("Connectings.ini"))
    );

    // Defaults when optional directories/files do not exist yet.
    let empty_root = temp.path().join("empty_client");
    fs::create_dir_all(&empty_root).unwrap();
    let empty_install =
        InstallRoot::resolve(Some(empty_root.clone()), None, None, empty_root.clone());
    assert_eq!(empty_install.package_ini(), None);
    assert_eq!(
        empty_install.config_ini_path(),
        empty_root.join("config.ini")
    );
    assert_eq!(empty_install.user_data_dir(), empty_root.join("UserData"));
    assert_eq!(
        empty_install.shortcuts_ini_path(),
        empty_root.join("UserData").join("shortcuts.ini")
    );
    assert_eq!(empty_install.logs_dir(), empty_root.join("logs"));
    assert_eq!(empty_install.connectings_ini_path(), None);
}

#[test]
fn parse_connectings_ini_sorts_numerically_tolerates_sparse_count_and_strips_color_tags() {
    let ini = r#"
; Leading comment
[TopServers]
Count=1
0_Title=<color=green>Ignored Top
0_Server=0,0

[Region_10]
0_Title=Region Ten
0_Address=10.10.0.1

[Region_0]
Count=99
10_Title=<color=yellow>Tenth Realm</color>
10_Address=10.0.0.10:40010
2_Title=<color=255,0,0>Second Realm
2_Address=10.0.0.2
0_Title=<color=green>Shiina Eopi</color>
0_Address=192.168.45.130
3_Title=   
3_Address=10.0.0.3
4_Title=Missing Addr
5_Title=Invalid Addr
5_Address=not-an-ip
6_Title=Keep <tag> Untouched
6_Address=10.0.0.6
"#;

    let realms = parse_connectings_ini(ini, 32489);
    let expected = vec![
        RealmEntry {
            id: "region_0_0".to_string(),
            name: "Shiina Eopi".to_string(),
            addr: "192.168.45.130:32489".parse::<SocketAddr>().unwrap(),
        },
        RealmEntry {
            id: "region_0_2".to_string(),
            name: "Second Realm".to_string(),
            addr: "10.0.0.2:32489".parse::<SocketAddr>().unwrap(),
        },
        RealmEntry {
            id: "region_0_3".to_string(),
            name: "10.0.0.3".to_string(),
            addr: "10.0.0.3:32489".parse::<SocketAddr>().unwrap(),
        },
        RealmEntry {
            id: "region_0_6".to_string(),
            name: "Keep <tag> Untouched".to_string(),
            addr: "10.0.0.6:32489".parse::<SocketAddr>().unwrap(),
        },
        RealmEntry {
            id: "region_0_10".to_string(),
            name: "Tenth Realm".to_string(),
            addr: "10.0.0.10:40010".parse::<SocketAddr>().unwrap(),
        },
        RealmEntry {
            id: "region_10_0".to_string(),
            name: "Region Ten".to_string(),
            addr: "10.10.0.1:32489".parse::<SocketAddr>().unwrap(),
        },
    ];
    assert_eq!(realms, expected);
}

#[test]
fn load_login_realms_reads_disk_connectings_honors_bishop_addr_and_localhost_fallback() {
    let temp = TempDirGuard::new("load_realms");
    let root = temp.path().join("client");
    let settings = root.join("settings");
    fs::create_dir_all(&settings).unwrap();
    fs::write(
        settings.join("connectings.ini"),
        "[Region_0]\nCount=2\n0_Title=<color=green>Primary</color>\n0_Address=192.168.45.130\n1_Title=Secondary\n1_Address=10.0.0.2\n",
    )
    .unwrap();

    let config = AppConfig::parse_ini_str("[Server]\nGameServPort=33333\n");
    assert_eq!(game_serv_port(&config), 33333);

    let install = InstallRoot::resolve(Some(root), None, None, temp.path().to_path_buf());

    // 1) Reads disk connectings.ini using configured GameServPort.
    let disk_realms = load_login_realms(&install, &config, None);
    assert_eq!(
        disk_realms,
        vec![
            RealmEntry {
                id: "region_0_0".to_string(),
                name: "Primary".to_string(),
                addr: "192.168.45.130:33333".parse().unwrap(),
            },
            RealmEntry {
                id: "region_0_1".to_string(),
                name: "Secondary".to_string(),
                addr: "10.0.0.2:33333".parse().unwrap(),
            },
        ]
    );

    // 2) Valid BISHOP_ADDR prepends `env` realm and deduplicates matching disk address.
    let env_realms = load_login_realms(&install, &config, Some(" 192.168.45.130:33333 "));
    assert_eq!(
        env_realms,
        vec![
            RealmEntry {
                id: "env".to_string(),
                name: "LOCAL REALM".to_string(),
                addr: "192.168.45.130:33333".parse().unwrap(),
            },
            RealmEntry {
                id: "region_0_1".to_string(),
                name: "Secondary".to_string(),
                addr: "10.0.0.2:33333".parse().unwrap(),
            },
        ]
    );

    // 3) Missing connectings.ini + invalid BISHOP_ADDR falls back to 127.0.0.1:DEFAULT_GAME_SERV_PORT.
    let empty_root = temp.path().join("empty");
    fs::create_dir_all(&empty_root).unwrap();
    let empty_install =
        InstallRoot::resolve(Some(empty_root), None, None, temp.path().to_path_buf());
    let default_config = AppConfig::default();
    assert_eq!(game_serv_port(&default_config), DEFAULT_GAME_SERV_PORT);
    let fallback_realms = load_login_realms(&empty_install, &default_config, Some("invalid"));
    assert_eq!(
        fallback_realms,
        vec![RealmEntry {
            id: "local".to_string(),
            name: "LOCAL REALM".to_string(),
            addr: SocketAddr::from(([127, 0, 0, 1], DEFAULT_GAME_SERV_PORT)),
        }]
    );
}
