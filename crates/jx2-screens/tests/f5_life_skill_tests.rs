use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_item::CraftCatalog;
use jx2_protocol::{ProtocolDispatcher, S2cLifeSkillSync, ServerPacket};
use jx2_screens::host::{
    compose_legacy_f5_layout_with_tabs, world_item_layouts, ScreenHost, LEGACY_F5_FRAME_HASH,
    LEGACY_F5_LIVE_SKILL_HASH,
};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{DawnUiShell, DrawList, LayoutLoader, OpenScreen, SpriteKey, WidgetId};
use jx2_vfs::{FindFileMode, PakArchive, Vfs};
use jx2_world::WorldSimulation;

const VIEWPORT: (u32, u32) = (800, 600);
const METRICS: FixedMetrics = FixedMetrics { per_char: 7 };
const LEGACY_COMPOSE_ITEM_HASH: u32 = 0x082c_4d08;
const LEGACY_NEW_GATHER_HASH: u32 = 0xd034_c259;

fn host_and_vfs() -> (ScreenHost, Arc<Vfs>) {
    let root = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    let archives: Vec<_> = ["shiina.pak", "update_c.pak", "ui.pak"]
        .map(|file| PakArchive::open(root.join("data").join(file)).unwrap())
        .into();
    let mut vfs = Vfs::new(root, FindFileMode::PakFirst);
    for file in [
        "shiina.pak",
        "update_c.pak",
        "settings_c.pak",
        "settings.pak",
        "ui.pak",
        "image.pak",
        "uimage.pak",
    ] {
        vfs.load_package(root.join("data").join(file)).unwrap();
    }
    let vfs = Arc::new(vfs);
    let pad = 0xf2ac_33c8;
    let jump = 0xedd1_0ced;
    let layouts = LayoutLoader::from_archive_hashes(
        &[
            LEGACY_F5_FRAME_HASH,
            pad,
            jump,
            LEGACY_F5_LIVE_SKILL_HASH,
            LEGACY_COMPOSE_ITEM_HASH,
            LEGACY_NEW_GATHER_HASH,
        ],
        &archives,
    )
    .unwrap();
    let mut docs = world_item_layouts();
    docs.push(compose_legacy_f5_layout_with_tabs(
        layouts.by_hash(LEGACY_F5_FRAME_HASH).unwrap(),
        layouts.by_hash(pad).unwrap(),
        layouts.by_hash(jump),
        [layouts.by_hash(LEGACY_F5_LIVE_SKILL_HASH), None, None],
    ));
    for hash in [LEGACY_COMPOSE_ITEM_HASH, LEGACY_NEW_GATHER_HASH] {
        docs.push(layouts.by_hash(hash).unwrap().clone());
    }
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let session = GameSession::new(WorldSimulation::new(Arc::clone(&vfs)).unwrap());
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_legacy_f5_assets(&archives);
    host.attach_world_items(session, &vfs, None).unwrap();
    assert_eq!(
        host.handle_input(
            &InputEvent::KeyDown {
                code: KeyCode::F5,
                is_repeat: false
            },
            10,
            &METRICS
        )
        .opened,
        Some(LEGACY_F5_FRAME_HASH)
    );
    click_f5(&mut host, "BtnInfoPad_1", 12);
    (host, vfs)
}

fn f5(host: &ScreenHost) -> &OpenScreen {
    host.shell()
        .screens()
        .iter()
        .find(|screen| screen.hash == LEGACY_F5_FRAME_HASH)
        .unwrap()
}

fn f5_widget(host: &ScreenHost, name: &str) -> WidgetId {
    f5(host)
        .tree
        .find(name)
        .unwrap_or_else(|| panic!("missing F5 widget {name}"))
}

fn click_f5(host: &mut ScreenHost, name: &str, time: u32) {
    let center = f5(host)
        .tree
        .widget(f5_widget(host, name))
        .unwrap()
        .absolute
        .center();
    let logical = (center.x as f32, center.y as f32);
    host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical,
        },
        time,
        &METRICS,
    );
    host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical,
        },
        time + 1,
        &METRICS,
    );
}

fn sync_skill(host: &mut ScreenHost, skill_type: u8, id: u8, level: u8, exp: u32) {
    let mut dispatcher = ProtocolDispatcher::new();
    let packet =
        ServerPacket::LifeSkillSync(S2cLifeSkillSync::new(skill_type, id, level, 10, exp, 1));
    let frame = dispatcher.encode_s2c(&packet).unwrap();
    assert!(host.world_session_mut().unwrap().feed_network_frame(&frame));
}

fn text<'a>(draw: &'a DrawList, host: &ScreenHost, widget: &str) -> Option<&'a str> {
    let id = f5_widget(host, widget);
    draw.texts()
        .find(|text| text.widget == id)
        .map(|text| text.text.as_ref())
}

fn assert_icon(draw: &DrawList, host: &ScreenHost, button: &str, path: &str) {
    let widget = f5_widget(host, button);
    let expected = SpriteKey::from_path_bytes(&jx2_render::encode_gbk_bytes(path), 0);
    assert_ne!(expected, SpriteKey::SOLID);
    assert!(
        draw.quads()
            .any(|quad| quad.widget == widget && quad.key == expected),
        "missing icon for {button}: {path}"
    );
}

#[test]
fn compose_skill_id_1_opens_compose_not_new_gather() {
    let (mut host, _) = host_and_vfs();
    let has_screen = |host: &ScreenHost, hash| {
        host.shell()
            .screens()
            .iter()
            .any(|screen| screen.hash == hash)
    };
    click_f5(&mut host, "TabPage_1_btnSkill4", 16);
    assert!(!has_screen(&host, LEGACY_COMPOSE_ITEM_HASH));
    assert!(!has_screen(&host, LEGACY_NEW_GATHER_HASH));

    sync_skill(&mut host, 1, 1, 1, 5);
    sync_skill(&mut host, 0, 1, 2, 10);
    click_f5(&mut host, "TabPage_1_btnBaseSkill1", 20);
    assert!(has_screen(&host, LEGACY_COMPOSE_ITEM_HASH));
    assert!(!has_screen(&host, LEGACY_NEW_GATHER_HASH));

    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        22,
        &METRICS,
    );
    assert!(!has_screen(&host, LEGACY_COMPOSE_ITEM_HASH));
    click_f5(&mut host, "TabPage_1_btnSkill2", 24);
    assert!(has_screen(&host, LEGACY_NEW_GATHER_HASH));
    assert!(!has_screen(&host, LEGACY_COMPOSE_ITEM_HASH));
}

#[test]
fn live_skill_tab_three_section_partition_and_gather_pagination() {
    let (mut host, vfs) = host_and_vfs();
    let catalog = CraftCatalog::from_vfs(&vfs).unwrap();
    let base = catalog.compose_skill(1).unwrap();
    let production = catalog.compose_skill(2).unwrap();
    assert_eq!(base.name, "Kỹ nghệ gia truyền");
    assert_eq!(base.belong, 1);
    assert_eq!(production.belong, 3);
    let compose_exp = catalog.compose_up_exp(1).unwrap();
    let gather_exp = catalog.gather_up_exp(2).unwrap();
    assert!(gather_exp > 0);
    assert_eq!(catalog.gather_up_exp(1), Some(0));

    sync_skill(&mut host, 1, 2, 1, 5);
    sync_skill(&mut host, 1, 1, 1, 6);
    for id in 1..=4 {
        let level = if id == 1 { 1 } else { 2 };
        sync_skill(&mut host, 0, id, level, 10 * u32::from(id));
    }
    let page = host.draw_list(16, &METRICS);
    let expected_base = format!("{}\n{}", base.name, base.desc);
    assert_eq!(
        text(&page, &host, "TabPage_1_txtBaseSkillDesc1"),
        Some(expected_base.as_str())
    );
    assert_icon(&page, &host, "TabPage_1_btnBaseSkill1", &base.icon);
    assert_eq!(
        text(&page, &host, "TabPage_1_txtName1"),
        Some(production.name.as_str())
    );
    assert_eq!(
        text(&page, &host, "TabPage_1_txtExp1"),
        Some(format!("5/{compose_exp}").as_str())
    );
    assert_icon(&page, &host, "TabPage_1_btnSkill1", &production.icon);
    for (slot, id) in (2..=4).zip(1..=3) {
        let gather = catalog.gather_skill(id).unwrap();
        assert_eq!(gather.belong, 2);
        assert_eq!(
            text(&page, &host, &format!("TabPage_1_txtName{slot}")),
            Some(gather.name.as_str())
        );
        let (level, exp) = if id == 1 {
            ("1/10", "10".to_owned())
        } else {
            ("2/10", format!("{}/{gather_exp}", 10 * id))
        };
        assert_eq!(
            text(&page, &host, &format!("TabPage_1_txtLevel{slot}")),
            Some(level)
        );
        assert_eq!(
            text(&page, &host, &format!("TabPage_1_txtExp{slot}")),
            Some(exp.as_str())
        );
        assert_icon(
            &page,
            &host,
            &format!("TabPage_1_btnSkill{slot}"),
            &gather.icon,
        );
    }

    let progress = f5_widget(&host, "TabPage_1_ExpProgress3");
    let bounds = f5(&host).tree.widget(progress).unwrap().absolute;
    let fill_width = (bounds.width as f32 * 20.0 / gather_exp as f32).round() as i32;
    assert!(page.quads().any(|quad| quad.widget == progress
        && quad.dst.width == fill_width
        && quad.dst.height == bounds.height));

    click_f5(&mut host, "TabPage_1_btnBack", 20);
    let page = host.draw_list(22, &METRICS);
    let gather = catalog.gather_skill(4).unwrap();
    assert_eq!(
        text(&page, &host, "TabPage_1_txtName1"),
        Some(production.name.as_str())
    );
    assert_eq!(
        text(&page, &host, "TabPage_1_txtName2"),
        Some(gather.name.as_str())
    );
    assert_icon(&page, &host, "TabPage_1_btnSkill2", &gather.icon);
    for slot in 3..=4 {
        assert_eq!(
            text(&page, &host, &format!("TabPage_1_txtName{slot}")),
            None
        );
        let frame = f5_widget(&host, &format!("TabPage_1_imgExpProgress{slot}"));
        let progress = f5_widget(&host, &format!("TabPage_1_ExpProgress{slot}"));
        assert!(!page
            .quads()
            .any(|quad| quad.widget == frame || quad.widget == progress));
    }

    click_f5(&mut host, "TabPage_1_btnForward", 24);
    let page = host.draw_list(26, &METRICS);
    assert_eq!(text(&page, &host, "TabPage_1_txtName2"), Some("Đốn cây"));
}
