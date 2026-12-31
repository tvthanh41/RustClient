#[allow(dead_code)]
mod economy_legacy_common;

use std::path::Path;
use std::sync::Arc;

use economy_legacy_common::{enter_legacy_economy_world, feed_world_s2c};
use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_item::CraftCatalog;
use jx2_protocol::{
    ProtocolDispatcher, S2cLifeSkillRecipeAdd, S2cLifeSkillRecipeRemove, S2cLifeSkillSync,
    ServerPacket,
};
use jx2_screens::host::{
    compose_legacy_f5_layout_with_tabs, world_item_layouts, ScreenHost, LEGACY_F5_FRAME_HASH,
    LEGACY_F5_LIVE_SKILL_HASH,
};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    DawnUiShell, DrawList, LayoutLoader, OpenScreen, PointI, SpriteKey, Widget, WidgetId, WndClass,
};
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
    click_point(host, center, time);
}

fn click_point(host: &mut ScreenHost, point: PointI, time: u32) {
    let logical = (point.x as f32, point.y as f32);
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

fn crafting_screen(host: &ScreenHost, hash: u32) -> &OpenScreen {
    host.shell()
        .screens()
        .iter()
        .find(|screen| screen.hash == hash)
        .unwrap()
}

fn crafting_widget<'a>(screen: &'a OpenScreen, name: &str) -> &'a Widget {
    screen.tree.widget(screen.tree.find(name).unwrap()).unwrap()
}

fn crafting_text(screen: &OpenScreen, name: &str) -> String {
    crafting_widget(screen, name)
        .props
        .get_text("$Text")
        .unwrap()
        .into_owned()
}

fn assert_no_gather_placeholders(screen: &OpenScreen) {
    for index in 0..4 {
        let text = crafting_text(screen, &format!("info_{index}"));
        assert!(
            !text.contains("%s") && !text.contains("%d"),
            "unexpected placeholder in {text:?}"
        );
    }
}

fn open_pak_live_skill_tab(host: &mut ScreenHost, now_ms: u32) {
    let result = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F5,
            is_repeat: false,
        },
        now_ms,
        &METRICS,
    );
    assert_eq!(result.opened, Some(LEGACY_F5_FRAME_HASH));
    click_f5(host, "BtnInfoPad_1", now_ms + 2);
}

#[test]
fn new_gather_and_compose_reparent_list_recipe_scroll() {
    let data = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original\data");
    let mut harness = enter_legacy_economy_world(data);
    let host = &mut harness.host;
    let start = harness.now_ms + 10;
    sync_skill(host, 1, 1, 1, 5);
    sync_skill(host, 0, 1, 2, 37);
    open_pak_live_skill_tab(host, start);
    for (hash, source_button) in [
        (LEGACY_COMPOSE_ITEM_HASH, "TabPage_1_btnBaseSkill1"),
        (LEGACY_NEW_GATHER_HASH, "TabPage_1_btnSkill2"),
    ] {
        click_f5(host, source_button, start + 4);
        let screen = crafting_screen(host, hash);
        let list = crafting_widget(screen, "ListRecipe");
        let track = crafting_widget(screen, "ListRecipe_Scroll");
        let thumb = crafting_widget(screen, "ListRecipe_Scroll_Btn");
        assert_eq!(track.parent, Some(list.id));
        assert_eq!(thumb.parent, Some(track.id));
        for button in ["BtnHelp", "Exit"] {
            let bounds = crafting_widget(screen, button).absolute;
            for widget in [track, thumb] {
                let overlap = widget.absolute.intersect(&bounds);
                assert!(
                    overlap.width <= 0 || overlap.height <= 0,
                    "{hash:#010x}: scrollbar overlaps {button}"
                );
            }
        }
        host.handle_input(
            &InputEvent::KeyDown {
                code: KeyCode::Escape,
                is_repeat: false,
            },
            start + 6,
            &METRICS,
        );
    }
}

#[test]
fn compose_item_selection_icons_prefix_labels_and_scroll_buttons() {
    let data = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original\data");
    let mut harness = enter_legacy_economy_world(data);
    let host = &mut harness.host;
    let catalog = CraftCatalog::from_vfs(host.world_vfs().unwrap()).unwrap();
    let recipes = catalog.recipes_for_skill(1);
    let first = recipes[0];
    let second = recipes[1];
    let start = harness.now_ms + 10;
    sync_skill(host, 1, 1, 1, 5);
    open_pak_live_skill_tab(host, start);
    click_f5(host, "TabPage_1_btnBaseSkill1", start + 4);

    let assert_prefixes = |screen: &OpenScreen, now, exp, stamina, tool: &str| {
        let draw = jx2_ui::render::build_draw_list_at(&screen.tree, now);
        for (name, expected) in [
            ("prefixProductExp", format!("Nhận điểm:{exp}")),
            ("prefixConsumeStamina", format!("Thể lực:{stamina}")),
            ("prefixTools", format!("Công cụ:{tool}")),
            ("txtLabel_1", "Vật phẩm0/0".to_owned()),
        ] {
            let widget = crafting_widget(screen, name);
            assert_eq!(widget.class, WndClass::WndPrefixText);
            let actual = draw
                .texts()
                .find(|text| text.widget == widget.id)
                .unwrap()
                .text
                .as_ref();
            assert!(
                actual == expected || (name == "txtLabel_1" && actual == "Vật phẩm 0/0"),
                "{name}: expected {expected:?}, got {actual:?}"
            );
        }
        for text in draw.texts() {
            for english in ["Exp:", "Stamina:", "Cost:", "Rate:", "Ready"] {
                assert!(
                    !text.text.contains(english),
                    "unexpected text {:?}",
                    text.text
                );
            }
        }
    };
    let screen = crafting_screen(host, LEGACY_COMPOSE_ITEM_HASH);
    let list_id = crafting_widget(screen, "ListRecipe_List").id;
    assert!(screen.tree.list_model(list_id).unwrap().is_empty());
    assert_eq!(crafting_text(screen, "txtTitle"), "Hợp thành");
    assert_eq!(crafting_text(screen, "buildalltip"), "");
    assert_eq!(crafting_text(screen, "txtProductName"), "");
    assert_prefixes(screen, start + 6, 0, 0, "Chưa");

    for recipe in [first, second] {
        feed_world_s2c(
            host,
            &ServerPacket::LifeSkillRecipeAdd(S2cLifeSkillRecipeAdd::new(recipe.id)),
        );
    }
    host.tick_with(start + 8, &METRICS);
    let screen = crafting_screen(host, LEGACY_COMPOSE_ITEM_HASH);
    let model = screen.tree.list_model(list_id).unwrap();
    assert_eq!(model.items, [first.name.as_str(), second.name.as_str()]);
    assert_eq!(model.selected, Some(0));
    let list_bounds = crafting_widget(screen, "ListRecipe_List").absolute;
    let row = model.visible_rows(list_bounds)[1].rect.center();
    let items = host.world_session().unwrap().item_catalog().unwrap();
    let product = items.get(second.produce).unwrap();
    let product_name = format!("{}[{}]", product.name(), second.level);
    let product_icon = product.resource_path().unwrap().to_vec();
    assert!(!product_icon.is_empty());
    let ingredient_icons: Vec<_> = second
        .stuffs
        .iter()
        .take(4)
        .map(|stuff| {
            items
                .get(stuff.key)
                .unwrap()
                .resource_path()
                .unwrap()
                .to_vec()
        })
        .collect();
    assert!(ingredient_icons.iter().all(|icon| !icon.is_empty()));
    let tool_name = second.tool.as_ref().map_or_else(
        || "Chưa".to_owned(),
        |tool| {
            let key = tool.key;
            items.get(key).map_or_else(
                || format!("{}/{}/{}", key.genre, key.detail, key.particular),
                |item| item.name().to_owned(),
            )
        },
    );
    let assert_second_recipe = |host: &ScreenHost, now| {
        let screen = crafting_screen(host, LEGACY_COMPOSE_ITEM_HASH);
        assert_eq!(screen.tree.list_model(list_id).unwrap().selected, Some(1));
        assert_eq!(crafting_text(screen, "txtProductName"), product_name);
        assert_prefixes(
            screen,
            now,
            second.exp_gain,
            second.stamina_cost,
            &tool_name,
        );
        assert_eq!(
            crafting_widget(screen, "objProduct")
                .props
                .get_bytes("Image"),
            Some(product_icon.as_slice())
        );
        for slot in 0..4 {
            let expected = ingredient_icons.get(slot).map_or(&[][..], Vec::as_slice);
            assert_eq!(
                crafting_widget(screen, &format!("objStuff_{slot}"))
                    .props
                    .get_bytes("Image"),
                Some(expected)
            );
        }
    };
    click_point(host, row, start + 10);
    assert_second_recipe(host, start + 12);
    host.tick_with(start + 13, &METRICS);
    assert_second_recipe(host, start + 13);

    let screen = crafting_screen(host, LEGACY_COMPOSE_ITEM_HASH);
    for (name, script) in [
        ("BtnScrollUp", "__jx2_craft_scroll_up()"),
        ("BtnScrollDown", "__jx2_craft_scroll_down()"),
    ] {
        assert_eq!(
            crafting_widget(screen, name)
                .props
                .get_text("Script")
                .as_deref(),
            Some(script)
        );
    }
}

#[test]
fn new_gather_learned_recipes_clears_placeholders_and_fits_labeled_btn() {
    let data = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original\data");
    let mut harness = enter_legacy_economy_world(data);
    let host = &mut harness.host;
    let catalog = CraftCatalog::from_vfs(host.world_vfs().unwrap()).unwrap();
    let start = harness.now_ms + 10;
    sync_skill(host, 0, 1, 2, 37);
    open_pak_live_skill_tab(host, start);
    click_f5(host, "TabPage_1_btnSkill2", start + 4);

    let screen = crafting_screen(host, LEGACY_NEW_GATHER_HASH);
    let list_id = crafting_widget(screen, "ListRecipe_List").id;
    assert!(screen.tree.list_model(list_id).unwrap().is_empty());
    assert_no_gather_placeholders(screen);
    assert_eq!(crafting_text(screen, "info_2"), "");
    assert_eq!(crafting_text(screen, "info_3"), "");
    assert!(crafting_text(screen, "txtSkillName").contains("2/10"));
    let up_exp = catalog.gather_up_exp(2).unwrap();
    assert!(crafting_text(screen, "txtExp").contains(&format!("37/{up_exp}")));

    let main = crafting_widget(screen, "Main");
    let start_button = crafting_widget(screen, "BtnStartGather");
    let stop_button = crafting_widget(screen, "BtnStopGather");
    for (button, script) in [
        (start_button, "__jx2_craft_gather_start()"),
        (stop_button, "__jx2_craft_gather_stop()"),
    ] {
        assert_eq!(button.class, WndClass::WndLabeledBtn);
        assert!(main.absolute.contains_rect(&button.absolute));
        assert_eq!(button.props.get_text("Script").as_deref(), Some(script));
    }
    let start_id = start_button.id;
    let stop_id = stop_button.id;
    let button_center = start_button.absolute.center();
    let draw = jx2_ui::render::build_draw_list_at(&screen.tree, start + 5);
    assert!(draw
        .texts()
        .any(|text| text.widget == start_id && text.text.as_ref() == "Bắt đầu thu thập"));
    click_point(host, button_center, start + 6);
    let screen = crafting_screen(host, LEGACY_NEW_GATHER_HASH);
    let draw = jx2_ui::render::build_draw_list_at(&screen.tree, start + 7);
    assert!(draw
        .texts()
        .any(|text| text.widget == stop_id && text.text.as_ref() == "Ngừng thu thập"));
    click_point(host, button_center, start + 8);

    let recipe = catalog
        .recipes
        .iter()
        .find(|recipe| !recipe.stuffs.is_empty())
        .unwrap();
    feed_world_s2c(
        host,
        &ServerPacket::LifeSkillRecipeAdd(S2cLifeSkillRecipeAdd::new(recipe.id)),
    );
    host.tick_with(start + 20, &METRICS);
    let screen = crafting_screen(host, LEGACY_NEW_GATHER_HASH);
    let list = crafting_widget(screen, "ListRecipe_List");
    let model = screen.tree.list_model(list.id).unwrap();
    assert_eq!(model.items, [recipe.name.as_str()]);
    assert_eq!(model.selected, None);
    assert_eq!(crafting_text(screen, "txtProductName"), "");
    let row_center = model.visible_rows(list.absolute)[0].rect.center();
    click_point(host, row_center, start + 21);

    let product_name = host
        .world_session()
        .unwrap()
        .item_catalog()
        .and_then(|items| items.get(recipe.produce))
        .map(|item| item.name())
        .filter(|name| !name.is_empty())
        .unwrap_or(&recipe.name);
    let screen = crafting_screen(host, LEGACY_NEW_GATHER_HASH);
    assert_eq!(screen.tree.list_model(list_id).unwrap().selected, Some(0));
    assert_eq!(
        crafting_text(screen, "txtProductName"),
        format!("{product_name}[{}]", recipe.level)
    );
    assert_eq!(
        screen
            .tree
            .object_box_slot(crafting_widget(screen, "objProduct").id),
        Some(0)
    );
    assert_eq!(
        screen
            .tree
            .object_box_slot(crafting_widget(screen, "objStuff_0").id),
        Some(0)
    );
    assert_no_gather_placeholders(screen);

    feed_world_s2c(
        host,
        &ServerPacket::LifeSkillRecipeRemove(S2cLifeSkillRecipeRemove::new(recipe.id)),
    );
    host.tick_with(start + 35, &METRICS);
    let screen = crafting_screen(host, LEGACY_NEW_GATHER_HASH);
    assert!(screen.tree.list_model(list_id).unwrap().is_empty());
    assert_eq!(crafting_text(screen, "txtProductName"), "");
    assert_eq!(
        crafting_widget(screen, "objStuff_0")
            .props
            .get_bytes("Image"),
        Some(&[][..])
    );
    assert_no_gather_placeholders(screen);
}
