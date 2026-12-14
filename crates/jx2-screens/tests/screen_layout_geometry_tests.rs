use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::GameSession;
use jx2_protocol::{ProtocolDispatcher, S2cChatChannel, ServerPacket};
use jx2_quest::MainEventDef;
use jx2_screens::host::{startup_fonts, world_item_layouts, ScreenHost};
use jx2_text::{
    layout, AdvanceMode, AsfAlphaMode, AsfMeasurer, FontSet, LayoutOptions, RichText, TextContext,
};
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard, TextMetrics};
use jx2_ui::{DawnUiShell, LayoutLoader, RectI, F3_EQUIPMENT_HASH, F4_INVENTORY_HASH};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const CLIENT_ROOT: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const SYSTEM_MENU: u32 = 0x4A58_3502;
const QUEST_LOG: u32 = 0x4A58_350B;
const CHAT: u32 = 0x4A58_350C;
const GUILD: u32 = 0x4A58_350E;
const STALL_MANAGE: u32 = 0x4A58_3511;
const STALL_BUY: u32 = 0x4A58_3512;
const STORAGE: u32 = 0x4A58_3515;
const SHOP: u32 = 0x4A58_3520;

fn world_host(panels: &[u32]) -> ScreenHost {
    let client = Path::new(CLIENT_ROOT);
    let mut vfs = VirtualFileSystem::new(client, FindFileMode::PakFirst);
    for name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        vfs.add_package(PakArchive::open(client.join("data").join(name)).unwrap());
    }
    let vfs = Arc::new(vfs);
    let world = WorldSimulation::new(Arc::clone(&vfs)).unwrap();
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open_full(CHAT, false, false));
    for &hash in panels {
        assert!(shell.open(hash), "could not open screen {hash:#x}");
    }
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(GameSession::new(world), &vfs, None)
        .unwrap();
    host
}

fn panel_rect(host: &ScreenHost, hash: u32) -> RectI {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap();
    screen.tree.widget(screen.root).unwrap().absolute
}

#[test]
fn world_panels_clear_the_800x600_hud_and_chat() {
    let mut host = world_host(&[
        F3_EQUIPMENT_HASH,
        F4_INVENTORY_HASH,
        SYSTEM_MENU,
        GUILD,
        QUEST_LOG,
        STALL_MANAGE,
        STALL_BUY,
        STORAGE,
        SHOP,
    ]);
    let chat = panel_rect(&host, CHAT);
    let party = RectI::new(16, 44, 216, 12 + 8 * 16);
    assert_eq!(
        panel_rect(&host, SYSTEM_MENU),
        RectI::new(288, 180, 224, 168)
    );
    for hash in [SYSTEM_MENU, GUILD, QUEST_LOG] {
        let rect = panel_rect(&host, hash);
        assert!(
            rect.intersect(&party).is_empty(),
            "{hash:#x} overlaps party"
        );
        assert!(rect.intersect(&chat).is_empty(), "{hash:#x} overlaps chat");
    }
    for hash in [STALL_MANAGE, STALL_BUY, STORAGE, SHOP] {
        let rect = panel_rect(&host, hash);
        assert!(
            rect.y + rect.height <= 426 && rect.intersect(&chat).is_empty(),
            "{hash:#x} overlaps chat"
        );
    }
    let f3 = panel_rect(&host, F3_EQUIPMENT_HASH);
    let f4 = panel_rect(&host, F4_INVENTORY_HASH);
    assert!(f3.intersect(&f4).is_empty());
    assert!(f3.intersect(&chat).is_empty());
    assert!(f4.intersect(&chat).is_empty());

    let session = host.world_session_mut().unwrap();
    session.quest_catalog_mut().insert_main_event(
        7,
        MainEventDef {
            title: "BIANJING INVESTIGATION REPORT".into(),
            finish_step: 3,
        },
    );
    assert!(session.feed_network_frame(&[0x50, 7, 0, 0, 0, 1, 0, 0, 0]));

    let fonts = FontSet::load_from_dir(&Path::new(CLIENT_ROOT).join("data"), AsfAlphaMode::Exact)
        .expect("client font metrics");
    let metrics = FontMetrics::new(&fonts);
    let draw = host.draw_list(0, &metrics);
    let shop = panel_rect(&host, SHOP);
    for label in ["PREV", "Page 1/1", "NEXT", "Bag: 0g 0s 0c"] {
        assert!(
            draw.texts().any(|text| text.text.as_ref() == label
                && text.rect.y >= shop.y + 250
                && text.rect.intersect(&shop) == text.rect
                && text.scissor.intersect(&text.rect) == text.rect),
            "shop label {label} must fit"
        );
    }
    let long_row = draw
        .texts()
        .find(|text| text.text.as_ref() == "BIANJING INVESTIGATION REPORT - IN PROGRESS")
        .expect("long quest row is drawn");
    assert_eq!(long_row.rect.width, 236);
    assert!(metrics.advance(&long_row.text, long_row.font) > long_row.rect.width);
    assert!(long_row.multiline);
    let text = RichText::parse(&long_row.text, &TextContext::default());
    let font = AsfMeasurer::new(fonts.by_height(long_row.font).unwrap(), AdvanceMode::InkFit);
    let wrapped = layout(
        &text,
        &font,
        &LayoutOptions {
            max_width: Some(long_row.rect.width as f32),
            word_wrap: long_row.multiline,
            ..LayoutOptions::default()
        },
    );
    assert_eq!(wrapped.lines.len(), 2);
    assert_eq!(wrapped.missing_glyphs, 0);
    assert!(wrapped.height <= long_row.scissor.height as f32);
    assert!(wrapped.width <= long_row.scissor.width as f32);
}

#[test]
fn five_chat_tabs_and_guild_chip_fit_and_the_last_tab_is_clickable() {
    let mut host = world_host(&[]);
    let session = host.world_session_mut().unwrap();
    let names = ["Nearby", "Party", "Guild", "World", "System"];
    for (index, name) in names.into_iter().enumerate() {
        let packet = ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: name.into(),
            channel_id: (index + 1) as u32,
            cost: 0,
            flag: 0,
        });
        let frame = ProtocolDispatcher::new().encode_s2c(&packet).unwrap();
        assert!(session.feed_network_frame(&frame));
    }

    let startup = startup_fonts().unwrap();
    let fallback = FontMetrics::new(&startup);
    let normal = FixedMetrics { per_char: 8 };
    for (metrics, names) in [
        (&normal as &dyn TextMetrics, names),
        (
            &fallback as &dyn TextMetrics,
            ["Ne", "Pa", "Gu", "Wo", "Sy"],
        ),
    ] {
        let chat = panel_rect(&host, CHAT);
        let draw = host.draw_list(0, metrics);
        let command = |label| {
            draw.texts()
                .find(|text| text.text.as_ref() == label && text.rect.y == chat.y + 6)
                .unwrap_or_else(|| panic!("missing tab {label}"))
        };
        let full_labels = [names[0], names[1], names[2], names[3], names[4], "[GUILD]"];
        let mut right = chat.x + 8;
        for label in full_labels {
            let text = command(label);
            assert!(text.rect.x >= right);
            assert_eq!(text.rect.intersect(&chat), text.rect);
            assert_eq!(text.scissor, text.rect);
            right = text.rect.x + text.rect.width;
        }
        for (index, selected) in [(0, "Nearby"), (4, "System")] {
            let center = command(names[index]).rect.center();
            let logical = (center.x as f32, center.y as f32);
            assert!(
                host.handle_input(
                    &InputEvent::MouseDown {
                        button: MouseButton::Left,
                        logical
                    },
                    1,
                    metrics,
                )
                .consumed
            );
            host.handle_input(
                &InputEvent::MouseUp {
                    button: MouseButton::Left,
                    logical,
                },
                2,
                metrics,
            );
            assert!(host
                .draw_list(2, metrics)
                .texts()
                .any(|text| { text.text.as_ref() == selected && text.rect.y == chat.y + 132 }));
        }
    }
}
