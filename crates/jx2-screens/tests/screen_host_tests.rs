use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use jx2_screens::host::{
    load_runtime_fonts, startup_fonts, startup_shell, ScreenHost, STARTUP_HASH,
};
use jx2_text::{AsfAlphaMode, FontSet, TextError};
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::TextMetrics;
use jx2_vfs::{FindFileMode, VirtualFileSystem};
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};

#[test]
fn load_runtime_fonts_uses_client_pak_when_present_and_falls_back_when_missing() {
    let startup = startup_fonts().unwrap();
    let fallback_metrics = FontMetrics::new(&startup);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let temp =
        std::env::temp_dir().join(format!("jx2-screen-fonts-{}-{nonce}", std::process::id()));
    fs::create_dir(&temp).unwrap();
    let empty_dir = load_runtime_fonts(Some(&temp));
    let archive = temp.join("font.pak");
    fs::write(&archive, b"invalid archive").unwrap();
    let invalid_archive = load_runtime_fonts(Some(&temp));
    fs::remove_file(&archive).unwrap();
    fs::remove_dir(&temp).unwrap();

    for fallback in [load_runtime_fonts(None).unwrap(), empty_dir.unwrap()] {
        let metrics = FontMetrics::new(&fallback);
        assert_eq!(fallback.fonts().len(), startup.fonts().len());
        for text in ["Aa09", "[Guild]", "Tiếng Việt"] {
            assert_eq!(
                metrics.advance(text, 12),
                fallback_metrics.advance(text, 12)
            );
        }
    }
    assert!(matches!(
        invalid_archive,
        Err(TextError::AssetSource { .. })
    ));

    let data = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original\data");
    if data.is_dir() {
        let fonts = load_runtime_fonts(Some(data)).expect("client font.pak");
        let expected = FontSet::load_from_dir(data, AsfAlphaMode::Exact).unwrap();
        assert_eq!(fonts.fonts().len(), expected.fonts().len());
        let loaded = fonts.composite(12).unwrap();
        let metrics = FontMetrics::new(&fonts);
        let expected_metrics = FontMetrics::new(&expected);
        let sample = "a[] Tiếng Việt";
        for ch in sample.chars().filter(|ch| !ch.is_whitespace()) {
            assert!(loaded.glyph(ch as u32).is_some(), "missing glyph {ch:?}");
        }
        assert_eq!(
            metrics.advance(sample, 12),
            expected_metrics.advance(sample, 12)
        );
        assert_ne!(
            metrics.advance(sample, 12),
            fallback_metrics.advance(sample, 12)
        );
    }
}

fn run_startup_case(host: &mut ScreenHost, metrics: &FontMetrics<'_>) {
    host.tick(0);
    let dl = host.draw_list(0, metrics);

    let ready = dl
        .texts()
        .find(|t| t.text.as_ref() == "READY")
        .expect("READY text command must exist");
    assert_eq!((ready.rect.x, ready.rect.y), (40, 36));

    let close = dl
        .texts()
        .find(|t| t.text.as_ref() == "CLOSE")
        .expect("CLOSE text command must exist");
    assert!(close.rect.x >= 40 && close.rect.x + close.rect.width <= 40 + 128);
    assert!(close.rect.y >= 72 && close.rect.y + close.rect.height <= 72 + 32);

    let device_id = DeviceId::dummy();

    let move_miss = WindowEvent::CursorMoved {
        device_id,
        position: PhysicalPosition::new(170.0, 88.0),
    };
    let press_miss = WindowEvent::MouseInput {
        device_id,
        state: ElementState::Pressed,
        button: MouseButton::Left,
    };
    let release_miss = WindowEvent::MouseInput {
        device_id,
        state: ElementState::Released,
        button: MouseButton::Left,
    };

    let _ = host.handle_window_event(&move_miss, 0, metrics);
    let _ = host.handle_window_event(&press_miss, 0, metrics);
    let miss_res = host.handle_window_event(&release_miss, 0, metrics);
    assert_eq!(miss_res.closed, None);
    assert_eq!(
        host.shell().screens().last().map(|s| s.hash),
        Some(STARTUP_HASH)
    );
    assert!(host
        .draw_list(0, metrics)
        .texts()
        .any(|t| t.text.as_ref() == "READY"));

    let move_hit = WindowEvent::CursorMoved {
        device_id,
        position: PhysicalPosition::new(104.0, 88.0),
    };
    let press_hit = WindowEvent::MouseInput {
        device_id,
        state: ElementState::Pressed,
        button: MouseButton::Left,
    };
    let release_hit = WindowEvent::MouseInput {
        device_id,
        state: ElementState::Released,
        button: MouseButton::Left,
    };

    let _ = host.handle_window_event(&move_hit, 0, metrics);
    let press_res = host.handle_window_event(&press_hit, 0, metrics);
    assert_eq!(press_res.closed, None);
    assert_eq!(
        host.shell().screens().last().map(|s| s.hash),
        Some(STARTUP_HASH)
    );

    let release_res = host.handle_window_event(&release_hit, 0, metrics);
    assert_eq!(release_res.closed, Some(STARTUP_HASH));

    let after_close = host.draw_list(0, metrics);
    assert!(!after_close.texts().any(|t| t.text.as_ref() == "READY"));
    assert!(!after_close.texts().any(|t| t.text.as_ref() == "CLOSE"));
}

#[test]
fn startup_layout_receives_input_and_draws() {
    let fonts = startup_fonts().expect("startup_fonts must parse");
    let font = fonts.by_height(12).expect("12px font must exist");
    assert_eq!(font.line_height(), 12);
    for ch in *b"Rr0" {
        let glyph = font
            .glyph(ch as u16)
            .expect("glyph must decode")
            .expect("glyph must be present");
        assert!(
            glyph.alpha.iter().any(|&a| a != 0),
            "glyph '{}' must have nonzero alpha pixels",
            ch as char
        );
    }

    let metrics = FontMetrics::new(&fonts);

    let mut unresized = ScreenHost::new((800, 600), startup_shell((800, 600)));
    run_startup_case(&mut unresized, &metrics);

    let mut resized = ScreenHost::new((800, 600), startup_shell((800, 600)));
    let _ =
        resized.handle_window_event(&WindowEvent::Resized(PhysicalSize::new(0, 0)), 0, &metrics);
    assert_eq!(resized.shell().viewport(), (800, 600));

    let _ = resized.handle_window_event(
        &WindowEvent::Resized(PhysicalSize::new(1200, 900)),
        0,
        &metrics,
    );
    assert_eq!(resized.shell().viewport(), (1200, 900));
    run_startup_case(&mut resized, &metrics);
}

#[test]
fn screen_host_shared_npc_res_reuses_single_arc() {
    let host = ScreenHost::new((800, 600), startup_shell((800, 600)));
    let vfs = VirtualFileSystem::new(std::env::temp_dir(), FindFileMode::DiskFirst);
    let first = host.shared_npc_res(&vfs);
    let second = host.shared_npc_res(&vfs);
    assert!(Arc::ptr_eq(&first, &second));
}
