use jx2_app::config::{parse_resolution, AppConfig, WindowMode, LEGACY_RESOLUTIONS, MIN_WIDTH};
use std::path::Path;

#[test]
fn test_default_config() {
    let config = AppConfig::default();
    assert_eq!(config.width, 800);
    assert_eq!(config.height, 600);
    assert_eq!(config.mode, WindowMode::Windowed);
    assert_eq!(config.paint_fps, 60);
    assert!(config.prerender_ground);
    assert!(config.dynamic_light);
    assert_eq!(config.cap_path, "screenshot");
    assert_eq!(config.represent, 3);
}

#[test]
fn test_parse_real_kingsoft_config_ini() {
    let real_path = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original\config.ini");
    if real_path.exists() {
        let config = AppConfig::from_file(real_path).expect("Failed to parse real config.ini");
        assert_eq!(config.mode, WindowMode::ExclusiveFullscreen);
        assert_eq!(config.paint_fps, 100);
        assert!(config.prerender_ground);
        assert!(config.dynamic_light);
        assert_eq!(config.cap_path, "screenshot");
        assert_eq!(config.represent, 3);

        // Check extra section [TIMEAMBIENT]
        let midnight = config.get_extra_value("timeambient", "midnight");
        assert_eq!(midnight, Some("0,120,150,180"));

        let gameserv_port = config.get_extra_value("server", "gameservport");
        assert_eq!(gameserv_port, Some("32489"));
    }
}

#[test]
fn test_parse_custom_ini_string() {
    let ini = r#"
    # Window configuration
    [Client]
    FullScreen = 0
    PaintFps = 144
    Width = 1280
    Height = 720
    PrerenderGround = false ; disable for low end
    DynamicLight = 0
    CapPath = custom_screenshots
    Represent = 3

    [CustomSection]
    CustomKey = HelloJX2
    "#;

    let config = AppConfig::parse_ini_str(ini);
    assert_eq!(config.mode, WindowMode::Windowed);
    assert_eq!(config.paint_fps, 144);
    assert_eq!(config.width, 1280);
    assert_eq!(config.height, 720);
    assert!(!config.prerender_ground);
    assert!(!config.dynamic_light);
    assert_eq!(config.cap_path, "custom_screenshots");
    assert_eq!(
        config.get_extra_value("customsection", "customkey"),
        Some("HelloJX2")
    );
}

#[test]
fn test_borderless_mode_parsing() {
    let ini = "[Client]\nFullScreen=2\n";
    let config = AppConfig::parse_ini_str(ini);
    assert_eq!(config.mode, WindowMode::Borderless);

    let ini_word = "[Client]\nFullScreen=borderless\n";
    let config_word = AppConfig::parse_ini_str(ini_word);
    assert_eq!(config_word.mode, WindowMode::Borderless);
}

#[test]
fn test_edge_cases_and_clamping() {
    // Empty text
    let empty_config = AppConfig::parse_ini_str("");
    assert_eq!(empty_config.width, 800);
    assert_eq!(empty_config.height, 600);

    // Negative and absurd numbers
    let invalid_ini = r#"
    [Client]
    Width = 100
    Height = 100000
    PaintFps = 10
    FullScreen = invalid_mode
    "#;

    let clamped = AppConfig::parse_ini_str(invalid_ini);
    // Width should be clamped to MIN_WIDTH
    assert_eq!(clamped.width, MIN_WIDTH);
    // Height should be clamped to MAX_HEIGHT
    assert_eq!(clamped.height, jx2_app::config::MAX_HEIGHT);
    // PaintFps below 15 should clamp to 15
    assert_eq!(clamped.paint_fps, 15);
    // Invalid mode defaults to Windowed
    assert_eq!(clamped.mode, WindowMode::Windowed);
}

#[test]
fn test_roundtrip_serialization() {
    let original = AppConfig {
        title: "Test".to_string(),
        width: 1024,
        height: 768,
        mode: WindowMode::Borderless,
        paint_fps: 120,
        prerender_ground: false,
        dynamic_light: true,
        cap_path: "snaps".to_string(),
        represent: 3,
        vsync: true,
        extra_sections: Default::default(),
    };

    let serialized = original.to_ini_string();
    let parsed = AppConfig::parse_ini_str(&serialized);

    assert_eq!(parsed.width, 1024);
    assert_eq!(parsed.height, 768);
    assert_eq!(parsed.mode, WindowMode::Borderless);
    assert_eq!(parsed.paint_fps, 120);
    assert!(!parsed.prerender_ground);
    assert!(parsed.dynamic_light);
    assert_eq!(parsed.cap_path, "snaps");
}

#[test]
fn parse_resolution_accepts_wxh_and_rejects_out_of_range() {
    assert_eq!(parse_resolution("1024x768"), Some((1024, 768)));
    assert_eq!(parse_resolution(" 800 X 600 "), Some((800, 600)));
    assert_eq!(parse_resolution("0x0"), None);
    assert_eq!(parse_resolution("abc"), None);
    assert_eq!(parse_resolution("99999x99999"), None);
}

#[test]
fn legacy_resolutions_match_options_ini() {
    assert_eq!(
        LEGACY_RESOLUTIONS,
        [(800, 600), (1024, 768), (1280, 960), (1920, 1080)]
    );
}

#[test]
fn config_ini_roundtrip_preserves_section_casing_order_and_unknown_client_keys() {
    let fixture = "\
[Client]
FullScreen=0
PaintFps=100
Width=1024
Height=768
PrerenderGround=1
DynamicLight=1
CapPath=screenshot
Represent=3
CanOpenUrlWhenExit=1

[Server]
gameservport=32489
ErrorReportAddress=https://example.invalid

[TimeAmbient]
midnight=0,120,150,180
noon=0,255,255,255

[Dumper]
GameName=Jx2Test

[Login]
remember_account=0
";

    let mut cfg = AppConfig::parse_ini_str(fixture);
    cfg.set_extra_value("dumper", "gamename", "Jx2Updated");
    assert_eq!(
        cfg.get_extra_value("Dumper", "GameName"),
        Some("Jx2Updated")
    );

    let serialized = cfg.to_ini_string();
    let pos = |needle: &str| {
        serialized
            .find(needle)
            .unwrap_or_else(|| panic!("missing `{needle}` in:\n{serialized}"))
    };

    let client_pos = pos("[Client]");
    let server_pos = pos("[Server]");
    let time_pos = pos("[TimeAmbient]");
    let dumper_pos = pos("[Dumper]");
    let login_pos = pos("[Login]");
    assert!(client_pos < server_pos);
    assert!(server_pos < time_pos);
    assert!(time_pos < dumper_pos);
    assert!(dumper_pos < login_pos);

    let can_open_pos = pos("CanOpenUrlWhenExit=1");
    assert!(can_open_pos > client_pos && can_open_pos < server_pos);
    assert_eq!(serialized.matches("Represent=").count(), 1);
    assert_eq!(serialized.matches("GameName=").count(), 1);
    assert!(pos("gameservport=32489") < pos("ErrorReportAddress=https://example.invalid"));
    assert!(serialized.contains("ErrorReportAddress=https://example.invalid"));
    assert!(serialized.contains("GameName=Jx2Updated"));

    let reparsed = AppConfig::parse_ini_str(&serialized);
    assert_eq!(reparsed.to_ini_string(), serialized);
    assert_eq!(
        reparsed.get_extra_value("Client", "CanOpenUrlWhenExit"),
        Some("1")
    );
}

#[test]
fn vsync_roundtrip_and_default_true() {
    assert!(AppConfig::parse_ini_str("[Client]\nWidth=1024\n").vsync);

    let cfg = AppConfig::parse_ini_str("[Client]\nVSync=0\n");
    assert!(!cfg.vsync);
    let serialized = cfg.to_ini_string();
    assert_eq!(serialized.matches("VSync=").count(), 1);
    assert!(serialized.contains("VSync=0\n"));
    let reparsed = AppConfig::parse_ini_str(&serialized);
    assert!(!reparsed.vsync);

    let cfg_on = AppConfig::parse_ini_str("[Client]\nVSync=1\n");
    assert!(cfg_on.vsync);
    assert!(cfg_on.to_ini_string().contains("VSync=1\n"));
}
