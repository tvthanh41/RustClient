use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_protocol::{ProtocolDispatcher, S2cLifeSkillSync, ServerPacket};
use jx2_screens::host::{
    resolve_live_skill_recipe_open, world_item_layouts, ScreenHost, F5_INFO_HASH,
    LEGACY_F5_FRAME_HASH, SCRIPT_F5_LIVE_CRAFT_BASE, SCRIPT_F5_LIVE_CRAFT_SLOTS,
};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{parse_layout, DawnUiShell, DrawItem, LayoutLoader};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, SkillTable, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const SKILL_NAME: &str = "F5 Fixture Skill";
const METRICS: FixedMetrics = FixedMetrics { per_char: 7 };

fn open_f5(layout: &[u8]) -> ScreenHost {
    let client = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    let mut vfs = VirtualFileSystem::new(client, FindFileMode::PakFirst);
    for name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let path = client.join("data").join(name);
        vfs.add_package(
            PakArchive::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
        );
    }
    let vfs = Arc::new(vfs);
    let mut sim = WorldSimulation::new(Arc::clone(&vfs)).expect("world simulation");
    sim.world.skills = SkillTable::parse(b"ID\tName\tType\n26\tF5 Fixture Skill\t1\n");
    sim.world.recenter_region_window(RegionCoord::new(3, 3));
    let player_key = sim
        .world
        .spawn_from_setting_idx(900, (1 << 16) | 1, Some((1800, 3400)))
        .expect("spawn local player entity");
    assert!(sim.world.bind_local_player_counterpart(player_key, 900));

    let mut docs = world_item_layouts();
    docs.push(parse_layout(layout, LEGACY_F5_FRAME_HASH));
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new((800, 600), shell);
    host.attach_world_items(GameSession::new(sim), &vfs, None)
        .expect("attach world items");
    let opened = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F5,
            is_repeat: false,
        },
        10,
        &METRICS,
    );
    assert_eq!(opened.opened, Some(LEGACY_F5_FRAME_HASH));
    host
}

fn click_f5_button(host: &mut ScreenHost, name: &str, now: u32) -> Option<u32> {
    let rect = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|screen| screen.hash == LEGACY_F5_FRAME_HASH)
            .expect("F5 screen is open");
        let id = screen
            .tree
            .find(name)
            .unwrap_or_else(|| panic!("missing {name}"));
        screen.tree.widget(id).unwrap().absolute
    };
    let logical = (
        (rect.x + rect.width / 2) as f32,
        (rect.y + rect.height / 2) as f32,
    );
    let down = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical,
        },
        now,
        &METRICS,
    );
    let up = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical,
        },
        now + 1,
        &METRICS,
    );
    assert!(
        down.consumed && up.consumed,
        "{name} did not handle the click"
    );
    up.opened
}

#[test]
fn bgbtn_10_and_11_open_f5_info_with_resolved_skill() {
    let mut host = open_f5(
        b"[Main]\n._WndType=WndWindow\nLeft=100\nTop=80\nWidth=300\nHeight=220\n\
          [BGBtn_10]\n._Parent=Main\nLeft=20\nTop=20\nWidth=40\nHeight=40\n\
          [BGBtn_11]\n._Parent=Main\nLeft=80\nTop=20\nWidth=40\nHeight=40\n\
          [SkillBox_10]\n._WndType=WndObjectBox\n._Parent=Main\nLeft=20\nTop=80\nWidth=40\nHeight=40\nSkillId=26\nBGBtn=BGBtn_10\n",
    );
    let info_is_open = |host: &ScreenHost| {
        host.shell()
            .screens()
            .iter()
            .any(|screen| screen.hash == F5_INFO_HASH)
    };

    assert_eq!(
        click_f5_button(&mut host, "BGBtn_10", 20),
        Some(F5_INFO_HASH)
    );
    assert!(info_is_open(&host));
    assert!(host
        .draw_list(22, &METRICS)
        .items
        .iter()
        .any(|item| matches!(item, DrawItem::Text(text) if text.text.as_ref() == SKILL_NAME)));

    let escape = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        30,
        &METRICS,
    );
    assert_eq!(escape.closed, Some(F5_INFO_HASH));
    assert!(!info_is_open(&host));

    assert_eq!(click_f5_button(&mut host, "BGBtn_11", 40), None);
    assert!(!info_is_open(&host));
}

#[test]
fn liveskill_buttons_bind_distinct_scripts_and_resolve_entries() {
    let mut host = open_f5(
        b"[Main]\n._WndType=WndWindow\nWidth=300\nHeight=220\n\
          [TabPage_1_btnBaseSkill1]\n._Parent=Main\nWidth=30\nHeight=20\n\
          [TabPage_1_btnSkill1]\n._Parent=Main\nWidth=30\nHeight=20\n\
          [TabPage_1_btnSkill2]\n._Parent=Main\nWidth=30\nHeight=20\n\
          [TabPage_1_btnSkill3]\n._Parent=Main\nWidth=30\nHeight=20\n\
          [TabPage_1_btnSkill4]\n._Parent=Main\nWidth=30\nHeight=20\n",
    );
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|screen| screen.hash == LEGACY_F5_FRAME_HASH)
        .unwrap();
    let slots = [
        "TabPage_1_btnSkill1",
        "TabPage_1_btnSkill2",
        "TabPage_1_btnSkill3",
        "TabPage_1_btnSkill4",
    ];
    let base = "TabPage_1_btnBaseSkill1";
    for (name, script) in [(base, SCRIPT_F5_LIVE_CRAFT_BASE)]
        .into_iter()
        .chain(slots.into_iter().zip(SCRIPT_F5_LIVE_CRAFT_SLOTS))
    {
        let id = screen.tree.find(name).unwrap();
        let widget = screen.tree.widget(id).unwrap();
        assert_eq!(
            widget.props.get_bytes("Script"),
            Some(script.as_bytes()),
            "{name}"
        );
    }

    let session = host.world_session_mut().unwrap();
    let entry = |session: &GameSession, page, widget| {
        let open =
            resolve_live_skill_recipe_open(session, page, widget).expect("valid recipe button");
        assert_eq!(open.target_screen, "crafting");
        (open.skill_type, open.skill_id, open.level)
    };
    let empty = (None, None, None);
    assert_eq!(entry(session, 0, base), empty);
    assert_eq!(entry(session, 0, slots[0]), empty);

    let mut dispatcher = ProtocolDispatcher::new();
    let entries = [
        (1, 1, 3),
        (1, 2, 4),
        (0, 1, 5),
        (0, 2, 6),
        (0, 3, 7),
        (0, 4, 8),
    ];
    for (skill_type, skill_id, level) in entries {
        let packet = ServerPacket::LifeSkillSync(S2cLifeSkillSync {
            skill_type,
            skill_id,
            level,
            max_level: 10,
            exp: 0,
            flag: 1,
        });
        assert!(session.feed_network_frame(&dispatcher.encode_s2c(&packet).unwrap()));
    }

    let some = |(skill_type, skill_id, level)| (Some(skill_type), Some(skill_id), Some(level));
    assert_eq!(entry(session, 0, base), some(entries[0]));
    assert_eq!(entry(session, 1, base), some(entries[0]));
    for (slot, expected) in slots.into_iter().zip(entries[1..5].iter().copied()) {
        assert_eq!(entry(session, 0, slot), some(expected), "{slot}");
    }
    assert_eq!(entry(session, 1, slots[0]), some(entries[1]));
    assert_eq!(entry(session, 1, slots[1]), some(entries[5]));
    for slot in &slots[2..] {
        assert_eq!(entry(session, 1, slot), empty, "{slot}");
    }
}
