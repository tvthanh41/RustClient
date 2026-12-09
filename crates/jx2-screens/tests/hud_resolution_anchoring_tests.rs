#[allow(dead_code)]
mod economy_legacy_common;
use economy_legacy_common::{click_widget, enter_legacy_economy_world, legacy_data_dir, press_key};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_screens::host::{
    ScreenHost, LEGACY_CHAT_PANEL_HASH, LEGACY_GATHER_PROGRESS_HASH, LEGACY_INTERACTIVE_BAR_HASH,
    LEGACY_MINIMAP_HASH, LEGACY_PARTY_HUD_HASH, LEGACY_QUICKBAR_HASH, LEGACY_REGIONAL_MAP_HASH,
    LEGACY_ROLE_STATUS_HASH, LEGACY_SKILL_BAR_HASH, LEGACY_SYSTEM_STATUS_HASH,
};
use jx2_screens::options::{LEGACY_OPTIONS_HASH, LEGACY_SYSTEM_MENU_HASH};
use jx2_ui::{render::FontMetrics, RectI, LEGACY_F4_INVENTORY_HASH};
use winit::{dpi::PhysicalSize, event::WindowEvent};

const SIZES: [(i32, i32); 8] = [
    (800, 600),
    (1024, 768),
    (1280, 720),
    (1280, 800),
    (1280, 960),
    (1920, 1080),
    (2560, 1440),
    (800, 600),
];
const EXACT_SIZES: [(i32, i32); 3] = [(1024, 768), (1280, 800), (1920, 1080)];
#[derive(Clone, Copy)]
enum Anchor {
    Fixed,
    Far,
    Center,
}
type HudRow = (&'static str, u32, Anchor, Anchor, Option<[(i32, i32); 3]>);
impl Anchor {
    fn shift(self, d: i32) -> i32 {
        match self {
            Self::Fixed => 0,
            Self::Far => d,
            Self::Center => d / 2,
        }
    }
}
fn resize(h: &mut ScreenHost, ms: u32, m: &FontMetrics, (w, ht): (i32, i32)) {
    h.handle_window_event(
        &WindowEvent::Resized(PhysicalSize::new(w as u32, ht as u32)),
        ms,
        m,
    );
}
fn widget_rect(host: &ScreenHost, hash: u32, name: Option<&str>) -> RectI {
    let s = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("0x{hash:08x} not open"));
    s.tree
        .widget(name.map_or(s.root, |n| {
            s.tree.find(n).unwrap_or_else(|| panic!("{n} missing"))
        }))
        .unwrap()
        .absolute
}
fn assert_inside(label: &str, r: RectI, (w, h): (i32, i32)) {
    assert!(
        r.x >= -2 && r.y >= 0 && r.right() <= w && r.bottom() <= h,
        "{label} {r:?} outside {w}x{h}"
    );
}

#[test]
fn persistent_huds_follow_their_legacy_anchor_across_resolutions() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut world = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&world.fonts);
    press_key(&mut world.host, AppKeyCode::F4, &mut world.now_ms, &metrics);
    press_key(
        &mut world.host,
        AppKeyCode::Tab,
        &mut world.now_ms,
        &metrics,
    );
    use Anchor::{Center, Far, Fixed};
    let huds: [HudRow; 11] = [
        ("MiniMap", LEGACY_MINIMAP_HASH, Far, Fixed, None),
        ("SystemStatus", LEGACY_SYSTEM_STATUS_HASH, Far, Fixed, None),
        ("MsgCentrePad", LEGACY_CHAT_PANEL_HASH, Fixed, Far, None),
        (
            "GatherProgress",
            LEGACY_GATHER_PROGRESS_HASH,
            Center,
            Far,
            None,
        ),
        (
            "QuickBar",
            LEGACY_QUICKBAR_HASH,
            Fixed,
            Far,
            Some([(-2, 721), (-2, 753), (-2, 1033)]),
        ),
        (
            "SkillBar",
            LEGACY_SKILL_BAR_HASH,
            Fixed,
            Far,
            Some([(396, 715), (396, 747), (396, 1027)]),
        ),
        (
            "InteractiveBar",
            LEGACY_INTERACTIVE_BAR_HASH,
            Far,
            Far,
            Some([(768, 680), (1024, 756), (1664, 1036)]),
        ),
        ("RoleStatus", LEGACY_ROLE_STATUS_HASH, Fixed, Fixed, None),
        ("TeamOverview", LEGACY_PARTY_HUD_HASH, Fixed, Fixed, None),
        ("RegionalMap", LEGACY_REGIONAL_MAP_HASH, Far, Fixed, None),
        ("F4Inventory", LEGACY_F4_INVENTORY_HASH, Far, Far, None),
    ];
    let base: Vec<RectI> = huds
        .iter()
        .map(|h| widget_rect(&world.host, h.1, None))
        .collect();
    assert_eq!(((base[0].x, base[0].y), base[2].y), ((649, 0), 354));
    let tb = ["WndMain", "BtnRoleInfo", "BtnXiTong"];
    let tb_base: Vec<RectI> = tb
        .iter()
        .map(|n| widget_rect(&world.host, LEGACY_CHAT_PANEL_HASH, Some(*n)))
        .collect();
    for size in SIZES {
        resize(&mut world.host, world.now_ms, &metrics, size);
        let (dx, dy) = (size.0 - 800, size.1 - 600);
        for (h, b) in huds.iter().zip(&base) {
            let exact = EXACT_SIZES
                .iter()
                .position(|s| *s == size)
                .and_then(|i| h.4.map(|t| t[i]));
            let got = widget_rect(&world.host, h.1, None);
            assert_eq!(
                (got.x, got.y),
                exact.unwrap_or((b.x + h.2.shift(dx), b.y + h.3.shift(dy))),
                "{} at {size:?}",
                h.0
            );
            assert_inside(h.0, got, size);
        }
        for (n, b) in tb.iter().zip(&tb_base) {
            let got = widget_rect(&world.host, LEGACY_CHAT_PANEL_HASH, Some(*n));
            assert_eq!((got.x, got.y), (b.x, b.y + dy), "toolbar {n} at {size:?}");
            if *n == "WndMain" {
                assert!(
                    got.x >= 0 && got.y >= 0 && got.bottom() <= size.1,
                    "WndMain {got:?} outside vertical/left bounds of {size:?}"
                );
            } else {
                assert_inside(n, got, size);
            }
        }
    }
}

#[test]
fn centered_options_modal_stays_centered_across_resolutions() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut world = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&world.fonts);
    press_key(
        &mut world.host,
        AppKeyCode::Escape,
        &mut world.now_ms,
        &metrics,
    );
    click_widget(
        &mut world.host,
        LEGACY_SYSTEM_MENU_HASH,
        "Options",
        &mut world.now_ms,
        &metrics,
    );
    let base = widget_rect(&world.host, LEGACY_OPTIONS_HASH, None);
    assert_eq!(base, RectI::new(276, 100, 232, 391));
    for size in SIZES {
        resize(&mut world.host, world.now_ms, &metrics, size);
        let got = widget_rect(&world.host, LEGACY_OPTIONS_HASH, None);
        assert_eq!(
            (got.x, got.y),
            (base.x + (size.0 - 800) / 2, base.y + (size.1 - 600) / 2),
            "Options {got:?} at {size:?}"
        );
        assert_inside("Options", got, size);
    }
}
