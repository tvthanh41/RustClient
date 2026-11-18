use jx2_data::{Color, IniDocument, Point, Rect, DEFAULT_SECTION};
use std::fs;
use std::path::Path;

#[test]
fn test_ini_basic_parsing() {
    let content = r#"
; Tập tin cấu hình mẫu
// Một chú thích khác
[Client]
FullScreen = 0
PaintFps = 100 ; Frame rate
CapPath = screenshot // Thư mục chụp ảnh

[Audio]
MusicVolume = 80
SfxVolume = 95
Enabled = true
    "#;

    let doc = IniDocument::parse(content).expect("Phải parse thành công");

    assert_eq!(doc.get_int("Client", "FullScreen"), Some(0));
    assert_eq!(doc.get_int("Client", "PaintFps"), Some(100));
    assert_eq!(doc.get_str("Client", "CapPath", ""), "screenshot");

    assert_eq!(doc.get_int("Audio", "MusicVolume"), Some(80));
    assert_eq!(doc.get_int("Audio", "SfxVolume"), Some(95));
    assert_eq!(doc.get_bool("Audio", "Enabled"), Some(true));
}

#[test]
fn test_ini_default_main_section() {
    let content = r#"
GlobalKey1 = Value1
GlobalKey2 = 12345

[Section1]
SubKey = SubVal
    "#;

    let doc = IniDocument::parse(content).expect("Phải parse thành công");

    assert_eq!(doc.get(DEFAULT_SECTION, "GlobalKey1"), Some("Value1"));
    assert_eq!(doc.get_int(DEFAULT_SECTION, "GlobalKey2"), Some(12345));
    assert_eq!(doc.get("Section1", "SubKey"), Some("SubVal"));
}

#[test]
fn test_ini_boolean_variants() {
    let content = r#"
[Flags]
b1 = 1
b2 = 0
b3 = true
b4 = False
b5 = YES
b6 = No
b7 = on
b8 = OFF
b9 = invalid
    "#;

    let doc = IniDocument::parse(content).unwrap();

    assert_eq!(doc.get_bool("Flags", "b1"), Some(true));
    assert_eq!(doc.get_bool("Flags", "b2"), Some(false));
    assert_eq!(doc.get_bool("Flags", "b3"), Some(true));
    assert_eq!(doc.get_bool("Flags", "b4"), Some(false));
    assert_eq!(doc.get_bool("Flags", "b5"), Some(true));
    assert_eq!(doc.get_bool("Flags", "b6"), Some(false));
    assert_eq!(doc.get_bool("Flags", "b7"), Some(true));
    assert_eq!(doc.get_bool("Flags", "b8"), Some(false));
    assert_eq!(doc.get_bool("Flags", "b9"), None);
    assert!(doc.get_bool_default("Flags", "b9", true));
}

#[test]
fn test_ini_point_rect_color() {
    let content = r#"
[UI]
Origin = 150, 300
Boundary = 10, 20, 800, 600
BackgroundColor = 0, 120, 150, 180
TextColor = 255, 255, 255
HexColor = #FF55AA

[Button]
Left = 276
Top = 100
Width = 232
Height = 391
    "#;

    let doc = IniDocument::parse(content).unwrap();

    // Point
    assert_eq!(doc.get_point("UI", "Origin"), Some(Point::new(150, 300)));

    // Rect from string
    assert_eq!(
        doc.get_rect("UI", "Boundary"),
        Some(Rect::new(10, 20, 800, 600))
    );

    // Rect from DawnUI keys Left, Top, Width, Height
    assert_eq!(
        doc.get_rect_from_keys("Button"),
        Some(Rect::new(276, 100, 232, 391))
    );

    // Color Kingsoft 4 components (A, R, G, B)
    assert_eq!(
        doc.get_color("UI", "BackgroundColor"),
        Some(Color::from_rgba(120, 150, 180, 0))
    );

    // Color 3 components (R, G, B)
    assert_eq!(
        doc.get_color("UI", "TextColor"),
        Some(Color::from_rgb(255, 255, 255))
    );

    // Hex color
    assert_eq!(
        doc.get_color("UI", "HexColor"),
        Some(Color::from_rgb(255, 85, 170))
    );
}

#[test]
fn test_ini_mutation_and_order_preservation() {
    let content = r#"[First]
A=1
B=2

[Second]
C=3
D=4
"#;

    let mut doc = IniDocument::parse(content).unwrap();
    doc.set("First", "B", "20");
    doc.set("Second", "E", "5");
    doc.set_int("Third", "F", 6);

    let saved = doc.save_to_string();

    let expected =
        "[First]\r\nA=1\r\nB=20\r\n\r\n[Second]\r\nC=3\r\nD=4\r\nE=5\r\n\r\n[Third]\r\nF=6\r\n\r\n";
    assert_eq!(saved, expected);
}

#[test]
fn test_real_config_ini() {
    let path = Path::new(r"D:\Games\Volam\Dev2021\Client2008\config.ini");
    if !path.exists() {
        println!("Bỏ qua test_real_config_ini vì không tìm thấy file thực tế");
        return;
    }

    let text = fs::read_to_string(path).expect("Đọc config.ini");
    let doc = IniDocument::parse(&text).expect("Phải parse config.ini thành công");

    assert_eq!(doc.get_int("Client", "FullScreen"), Some(0));
    assert_eq!(doc.get_int("Client", "PaintFps"), Some(100));
    assert_eq!(doc.get_int("Client", "PrerenderGround"), Some(1));
    assert_eq!(doc.get_str("Client", "CapPath", ""), "screenshot");
    assert_eq!(doc.get_int("Client", "RealVersion"), Some(312));

    // Kiểm tra màu môi trường TIMEAMBIENT
    let midnight = doc
        .get_color("TIMEAMBIENT", "MIDNIGHT")
        .expect("MIDNIGHT color");
    assert_eq!(midnight, Color::from_rgba(120, 150, 180, 0));

    let noon = doc.get_color("TIMEAMBIENT", "NOON").expect("NOON color");
    assert_eq!(noon, Color::from_rgba(255, 255, 255, 0));
}

#[test]
fn test_real_package_ini() {
    let path = Path::new(r"D:\Games\Volam\Dev2021\Client2008\package.ini");
    if !path.exists() {
        println!("Bỏ qua test_real_package_ini vì không tìm thấy file thực tế");
        return;
    }

    let text = fs::read_to_string(path).expect("Đọc package.ini");
    let doc = IniDocument::parse(&text).expect("Phải parse package.ini thành công");

    assert_eq!(doc.get_str("Package", "Path", ""), r"\data");
    assert_eq!(doc.get_str("Package", "0", ""), "ui_patched.pak");
    assert_eq!(doc.get_str("Package", "1", ""), "mount_custom.pak");
    assert_eq!(doc.get_str("Package", "18", ""), "update_c2.pak");
}

#[test]
fn test_real_option_ini() {
    let path = Path::new(r"D:\Games\Volam\Dev2021\Client2008\ui\ui3\option.ini");
    if !path.exists() {
        println!("Bỏ qua test_real_option_ini vì không tìm thấy file thực tế");
        return;
    }

    let raw_bytes = fs::read(path).expect("Đọc option.ini");
    // Thử decode latin1/utf8
    let text = String::from_utf8_lossy(&raw_bytes);
    let doc = IniDocument::parse(&text).expect("Phải parse option.ini thành công");

    let main_rect = doc.get_rect_from_keys("Main").expect("Main rect");
    assert_eq!(main_rect, Rect::new(276, 100, 232, 391));
    assert_eq!(doc.get("Main", "._WndType"), Some("WndImage"));

    let txt_music_rect = doc.get_rect_from_keys("TxtMusic").expect("TxtMusic rect");
    assert_eq!(txt_music_rect, Rect::new(20, 40, 24, 12));
    assert_eq!(doc.get("TxtMusic", "Color"), Some("0,0,0"));
}
