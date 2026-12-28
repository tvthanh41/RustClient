#[allow(dead_code)]
mod economy_legacy_common;

use std::sync::Arc;

use economy_legacy_common::{
    click_point_no_tick, enter_legacy_economy_world, feed_world_s2c, legacy_data_dir, press_key,
};
use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_app::GameSession;
use jx2_protocol::{S2cChatChannel, ServerPacket};
use jx2_screens::host::{
    world_item_layouts, ScreenHost, LEGACY_CHAT_PANEL_HASH, LEGACY_GUILD_PANEL_HASH,
};
use jx2_screens::role_preview::{RoleResourceConfig, ROLE_BUTTON_SPRITE_HASHES};
use jx2_social::ChatTabFilter;
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{DawnUiShell, LayoutLoader, RectI, SpriteKey};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const CHAT_PANEL_HASH: u32 = 0x4A58_350C;
const LEGACY_TAB_BUTTON_SPR_HASH: u32 = 0xbd14_e7de;
const LEGACY_FILTER_TAB_START_X: i32 = 15;
const LEGACY_FILTER_TAB_START_Y: i32 = 120;
const LEGACY_FILTER_TAB_X_OFFSET: i32 = 55;
const LEGACY_FILTER_TAB_WIDTH: i32 = 52;
const LEGACY_FILTER_TAB_HEIGHT: i32 = 19;

#[test]
fn legacy_chat_hides_guild_chip_while_synthetic_chat_preserves_it() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy chat [GUILD] chip test: data dir not found");
        return;
    };
    let mut legacy = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&legacy.fonts);
    legacy.now_ms += 16;
    legacy.host.tick(legacy.now_ms);

    let legacy_dl = legacy.host.draw_list(legacy.now_ms, &metrics);
    assert!(
        !legacy_dl.texts().any(|t| t.text.as_ref() == "[GUILD]"),
        "LEGACY_CHAT_PANEL_HASH must emit 0 \"[GUILD]\" chip texts"
    );

    // Clicking the former legacy [GUILD] chip position must not open the Guild panel.
    let legacy_root = legacy
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
        .expect("LEGACY_CHAT_PANEL_HASH open")
        .tree
        .widget(
            legacy
                .host
                .shell()
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
                .unwrap()
                .root,
        )
        .unwrap()
        .absolute;
    click_point_no_tick(
        &mut legacy.host,
        legacy_root.x + 249 + 32,
        legacy_root.y + 150 + 9,
        &mut legacy.now_ms,
        &metrics,
    );
    assert!(
        !legacy
            .host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_GUILD_PANEL_HASH),
        "Clicking former legacy [GUILD] chip rect must not open LEGACY_GUILD_PANEL_HASH"
    );

    // Synthetic CHAT_PANEL_HASH still emits the "[GUILD]" chip.
    let client_dir = data_dir
        .parent()
        .expect("data_dir must have a parent client directory");
    let mut vfs = VirtualFileSystem::new(client_dir, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
    }
    let vfs = Arc::new(vfs);
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(
        shell.open_full(CHAT_PANEL_HASH, false, false),
        "Synthetic CHAT_PANEL_HASH must open"
    );
    let mut synthetic = ScreenHost::new((800, 600), shell);
    synthetic
        .attach_world_items(session, &vfs, None)
        .expect("attach_world_items should succeed");
    assert!(
        synthetic
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == CHAT_PANEL_HASH),
        "Synthetic CHAT_PANEL_HASH must be open"
    );
    let fixed_metrics = FixedMetrics { per_char: 8 };
    let synth_dl = synthetic.draw_list(16, &fixed_metrics);
    assert!(
        synth_dl.texts().any(|t| t.text.as_ref() == "[GUILD]"),
        "Synthetic CHAT_PANEL_HASH must still emit \"[GUILD]\" chip"
    );
}

#[test]
fn legacy_filter_tabs_sit_inside_chat_root_above_channel_tabs_and_switch_filter() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy chat filter-tab layout test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Nearby".to_string(),
            channel_id: 1,
            cost: 0,
            flag: 0,
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: "Townsman".to_string(),
            channel_id: 1,
            message: "nearby-layout-line".to_string(),
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::Whisper {
            sender: "Alice".to_string(),
            message: "whisper-layout-line".to_string(),
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let (root_rect, list_rect) = {
        let chat = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
            .expect("LEGACY_CHAT_PANEL_HASH open");
        let root = chat.tree.widget(chat.root).expect("chat root").absolute;
        let list = chat
            .tree
            .widget(chat.tree.find("ChatRoom_List").expect("ChatRoom_List"))
            .expect("ChatRoom_List widget")
            .absolute;
        (root, list)
    };

    let dl = h.host.draw_list(h.now_ms, &metrics);
    let channel_tab_rect = dl
        .texts()
        .find(|t| t.text.as_ref() == "Nearby")
        .expect("Nearby channel tab rendered")
        .rect;
    assert_eq!(
        channel_tab_rect.y,
        root_rect.y + 150,
        "channel_tab_rects must stay intact at root.y + 150"
    );

    for (idx, tab) in ChatTabFilter::ALL.into_iter().enumerate() {
        let expected = RectI::new(
            root_rect.x + LEGACY_FILTER_TAB_START_X + (idx as i32) * LEGACY_FILTER_TAB_X_OFFSET,
            root_rect.y + LEGACY_FILTER_TAB_START_Y,
            LEGACY_FILTER_TAB_WIDTH,
            LEGACY_FILTER_TAB_HEIGHT,
        );
        let text_cmd = dl
            .texts()
            .find(|t| t.text.as_ref() == tab.label())
            .unwrap_or_else(|| panic!("filter tab {} must be rendered", tab.label()));
        assert_eq!(
            text_cmd.rect,
            expected,
            "legacy filter tab {} must sit at (root.x + 15 + idx*55, root.y + 120, 52, 19)",
            tab.label()
        );
        assert!(
            expected.x >= root_rect.x
                && expected.right() <= root_rect.right()
                && expected.y >= root_rect.y
                && expected.bottom() <= root_rect.bottom(),
            "filter tab {} ({expected:?}) must lie strictly inside chat root ({root_rect:?})",
            tab.label()
        );
        assert!(
            expected.y >= list_rect.bottom(),
            "filter tab {} ({expected:?}) must not overlap ChatRoom_List ({list_rect:?})",
            tab.label()
        );
        assert!(
            expected.bottom() <= channel_tab_rect.y,
            "filter tab {} ({expected:?}) must sit strictly above channel_tab_rects ({channel_tab_rect:?})",
            tab.label()
        );
        let expected_frame = u16::from(tab == ChatTabFilter::All);
        assert!(
            dl.quads().any(|q| {
                q.dst == expected
                    && q.key == SpriteKey::new(LEGACY_TAB_BUTTON_SPR_HASH, expected_frame)
            }),
            "legacy filter tab {} must render with LEGACY_TAB_BUTTON_SPR_HASH frame {}",
            tab.label(),
            expected_frame
        );
    }

    // Default All tab shows both nearby and whisper messages.
    assert!(dl.texts().any(|t| t.text.contains("nearby-layout-line")));
    assert!(dl.texts().any(|t| t.text.contains("whisper-layout-line")));

    // Click the relocated Whisper ("Mật") filter tab at index 1.
    let whisper_rect = RectI::new(
        root_rect.x + LEGACY_FILTER_TAB_START_X + LEGACY_FILTER_TAB_X_OFFSET,
        root_rect.y + LEGACY_FILTER_TAB_START_Y,
        LEGACY_FILTER_TAB_WIDTH,
        LEGACY_FILTER_TAB_HEIGHT,
    );
    let click_pt = whisper_rect.center();
    click_point_no_tick(&mut h.host, click_pt.x, click_pt.y, &mut h.now_ms, &metrics);

    let dl_whisper = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        !dl_whisper
            .texts()
            .any(|t| t.text.contains("nearby-layout-line")),
        "Clicking relocated Mật filter tab must hide non-whisper messages"
    );
    assert!(
        dl_whisper
            .texts()
            .any(|t| t.text.contains("whisper-layout-line")),
        "Clicking relocated Mật filter tab must keep whisper messages"
    );
    assert!(
        dl_whisper.quads().any(|q| {
            q.dst == whisper_rect && q.key == SpriteKey::new(LEGACY_TAB_BUTTON_SPR_HASH, 1)
        }),
        "Active relocated Mật filter tab must render with frame 1"
    );
}

#[test]
fn legacy_status_banner_sits_inside_chat_room_list_without_overlapping_filter_tabs() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy chat banner layout test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Nearby".to_string(),
            channel_id: 1,
            cost: 0,
            flag: 0,
        }),
    );
    for idx in 0..6 {
        feed_world_s2c(
            &mut h.host,
            &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
                sender: "Townsman".to_string(),
                channel_id: 1,
                message: format!("banner-collision-line-{idx}"),
            }),
        );
    }
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    // Trigger an active legacy status_banner via GM-prefix validation on a non-GM channel.
    press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    h.now_ms += 10;
    let _ = h.host.handle_input(
        &InputEvent::ImeCommit("?gm test".to_string()),
        h.now_ms,
        &metrics,
    );
    h.host.tick(h.now_ms);
    press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);

    let list_rect = {
        let chat = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
            .expect("LEGACY_CHAT_PANEL_HASH open");
        chat.tree
            .widget(chat.tree.find("ChatRoom_List").expect("ChatRoom_List"))
            .expect("ChatRoom_List widget")
            .absolute
    };

    let dl = h.host.draw_list(h.now_ms, &metrics);
    let banner_rect = dl
        .texts()
        .find(|t| t.text.as_ref() == "SEND FAILED: ?GM ONLY ON GM CHANNEL")
        .expect("legacy status_banner must render")
        .rect;

    assert!(
        banner_rect.y >= list_rect.y && banner_rect.bottom() <= list_rect.bottom(),
        "legacy status_banner ({banner_rect:?}) must sit inside ChatRoom_List ({list_rect:?})"
    );
    for tab in ChatTabFilter::ALL {
        let tab_rect = dl
            .texts()
            .find(|t| t.text.as_ref() == tab.label())
            .unwrap_or_else(|| panic!("filter tab {} must render", tab.label()))
            .rect;
        assert!(
            banner_rect.intersect(&tab_rect).is_empty(),
            "legacy status_banner ({banner_rect:?}) must not overlap filter tab {} ({tab_rect:?})",
            tab.label()
        );
    }
    for msg_text in dl
        .texts()
        .filter(|t| t.text.contains("banner-collision-line-"))
    {
        assert!(
            banner_rect.intersect(&msg_text.rect).is_empty(),
            "legacy status_banner ({banner_rect:?}) must not overlap visible log row ({:?})",
            msg_text.rect
        );
    }
}

#[test]
fn role_resource_ini_parses_all_four_role_button_sprites() {
    let custom = RoleResourceConfig::parse_str(
        "[RoleButton]\nButtonName2=CustomBtn\nCustomBtn=\\UImage\\custom.spr\n",
    );
    assert_eq!(custom.role_button_sprite_path(2), r"\UImage\custom.spr");
    assert_eq!(custom.role_button_sprite_hash(0), 0xa4cb_5670);

    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping PAK role portrait assertions because Ui.pak is unavailable");
        return;
    };
    let mut vfs = VirtualFileSystem::new(
        data_dir.parent().unwrap_or(&data_dir),
        FindFileMode::PakFirst,
    );
    vfs.add_package(PakArchive::open(data_dir.join("Ui.pak")).expect("open Ui.pak"));
    let config = RoleResourceConfig::from_vfs(&vfs).expect("read role_resource.ini from Ui.pak");
    for (body_type, expected_hash) in (0..=3).zip(ROLE_BUTTON_SPRITE_HASHES) {
        assert_eq!(config.role_button_sprite_hash(body_type), expected_hash);
    }
    assert_eq!(config.role_button_sprite_hash(4), 0xa4cb_5670);
    assert_eq!(config.role_button_sprite_hash(255), 0xa4cb_5670);
}

#[test]
fn player_bar_btn_role_info_swaps_sprite_by_body_type_and_fallback() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping player-bar portrait test because Ui.pak is unavailable");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);
    let btn_id = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|screen| screen.hash == LEGACY_CHAT_PANEL_HASH)
        .expect("legacy chat panel open")
        .tree
        .find("BtnRoleInfo")
        .expect("BtnRoleInfo in composed layout");

    for (figure, sex, expected_hash) in [
        (0, 1, 0xa4cb_5670),
        (1, 1, 0x139b_4ef9),
        (2, 2, 0xd3bc_baf5),
        (3, 2, 0x06b9_a199),
        (99, 1, 0xa4cb_5670),
    ] {
        let world = &mut h.host.world_session_mut().expect("world session").sim.world;
        let key = world.local_player.expect("local player key");
        let player = world.get_mut(key).expect("local player entity");
        player.figure = figure;
        player.sex = sex;
        h.now_ms += 16;
        h.host.tick(h.now_ms);

        let draw_list = h.host.draw_list(h.now_ms, &metrics);
        let portrait = draw_list
            .quads()
            .find(|quad| quad.widget == btn_id)
            .expect("BtnRoleInfo portrait quad");
        assert_eq!(
            portrait.key.hash, expected_hash,
            "portrait for figure {figure}"
        );
        assert_eq!((portrait.dst.width, portrait.dst.height), (23, 26));
    }
}
