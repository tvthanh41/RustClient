use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::{GameSession, LocalPlayerIdentity};
use jx2_protocol::npc::S2cNpcTagValueSync;
use jx2_protocol::player::{
    AntiAddictionState, C2sPlayerAddProperty, RoleSex, S2cPlayerNormalSync,
};
use jx2_protocol::{ClientPacket, ProtocolDispatcher, ServerPacket};
use jx2_screens::host::{world_item_layouts, ScreenHost};
use jx2_ui::render::UiTextCmd;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    compose_legacy_f3_layout, load_layout_from_pak, DawnUiShell, LayoutLoader,
    LEGACY_F3_EQUIP_HASH, LEGACY_F3_FRAME_HASH,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const LOCAL_PLAYER_ID: u32 = 1001;
const VIEWPORT: (u32, u32) = (800, 600);

fn real_vfs_and_legacy_f3_host() -> ScreenHost {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");

    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "required pak missing: {}",
            pak_path.display()
        );
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    let vfs = Arc::new(vfs);

    let ui_paks: Vec<PakArchive> = ["shiina.pak", "ui.pak"]
        .iter()
        .filter_map(|name| PakArchive::open(data_dir.join(name)).ok())
        .collect();
    let load_doc = |hash: u32| {
        ui_paks
            .iter()
            .find(|pak| pak.contains_hash(hash))
            .and_then(|pak| load_layout_from_pak(pak, hash).ok())
            .unwrap_or_else(|| panic!("missing legacy layout 0x{hash:08x}"))
    };
    let legacy_f3 = compose_legacy_f3_layout(
        &load_doc(LEGACY_F3_FRAME_HASH),
        &load_doc(LEGACY_F3_EQUIP_HASH),
        [None; 4],
    );

    let mut docs = world_item_layouts();
    docs.push(legacy_f3);

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items should succeed");
    host
}

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    let session = host
        .world_session_mut()
        .expect("world session must be attached");
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly"
    );
}

fn player_sync_packet(name: &str, sex: u8, level: u8, exp_low: u32) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id: LOCAL_PLAYER_ID,
        sex,
        figure: 1,
        level,
        camp: 2,
        raw_0b: 0,
        aux_0c: 0,
        exp_low,
        exp_high: 0,
        stat_15: 20,
        stat_17: 20,
        stat_19: 20,
        stat_1b: 20,
        stat_1d: 20,
        field_1f: 0,
        life: 1000,
        field_27: 1000,
        mana: 500,
        field_2f: 500,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 0,
        map_y: 0,
        state_flags: if sex == u8::from(RoleSex::Male) {
            0x0001
        } else {
            0x0000
        },
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: name.to_string(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    }))
}

fn open_legacy_f3(host: &mut ScreenHost, metrics: &FixedMetrics) {
    let res = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        100,
        metrics,
    );
    assert_eq!(res.opened, Some(LEGACY_F3_FRAME_HASH));
}

fn f3_widget_texts(host: &ScreenHost, widget_name: &str, metrics: &FixedMetrics) -> Vec<String> {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
        .expect("legacy F3 screen must be open");
    let wid = screen
        .tree
        .find(widget_name)
        .unwrap_or_else(|| panic!("legacy F3 missing widget {widget_name}"));
    let draw = host.draw_list(100, metrics);
    draw.texts()
        .filter(|cmd| cmd.widget == wid)
        .map(|cmd| cmd.text.to_string())
        .collect()
}

#[test]
fn local_player_identity_tracks_world_entity_fields() {
    let mut host = real_vfs_and_legacy_f3_host();
    assert_eq!(
        host.world_session()
            .expect("session")
            .local_player_identity(),
        None
    );

    feed_s2c(
        &mut host,
        &player_sync_packet("ThanhLong", u8::from(RoleSex::Male), 60, 12_345),
    );
    let session = host.world_session().expect("session");
    let walk_speed = u8::try_from(session.sim.world.templates.player_walk_speed).unwrap_or(u8::MAX);
    let run_speed = u8::try_from(session.sim.world.templates.player_run_speed).unwrap_or(u8::MAX);
    assert_eq!(
        session.local_player_identity(),
        Some(LocalPlayerIdentity {
            name: "ThanhLong".to_string(),
            sex: u8::from(RoleSex::Male),
            level: 60,
            move_speed: walk_speed,
        })
    );

    assert!(host
        .world_session_mut()
        .expect("session")
        .set_run_mode(true));
    assert_eq!(
        host.world_session()
            .expect("session")
            .local_player_identity()
            .expect("identity")
            .move_speed,
        run_speed
    );
}

#[test]
fn legacy_f3_renders_identity_exp_five_elements_and_zero_em_dash() {
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = real_vfs_and_legacy_f3_host();
    open_legacy_f3(&mut host, &metrics);

    let pre_sync_rows = legacy_f3_text_attrs_rows(&host, &metrics);
    for (offset, row) in pre_sync_rows[4..=18].iter().enumerate() {
        assert_eq!(
            row[1].text.as_ref(),
            "-",
            "pre-sync row {} must render '-' placeholder",
            offset + 4
        );
    }

    // Unbound player: fallback "-" for WndSubTitle, WndLabel, TxtCurLevelExp, TxtNextLevelExp; "0" for 5-elements; zero \u{2014}.
    assert_eq!(f3_widget_texts(&host, "WndSubTitle", &metrics), vec!["-"]);
    assert_eq!(f3_widget_texts(&host, "WndLabel", &metrics), vec!["-"]);
    let next_exp_unbound = f3_widget_texts(&host, "TxtNextLevelExp", &metrics);
    assert!(
        next_exp_unbound.iter().any(|t| t.ends_with(" -")),
        "TxtNextLevelExp must render ASCII '-' fallback, got {next_exp_unbound:?}"
    );
    for idx in 0..5 {
        assert_eq!(
            f3_widget_texts(&host, &format!("txtElementDefend_{idx}"), &metrics),
            vec!["0"],
            "txtElementDefend_{idx} must render '0'"
        );
        assert_eq!(
            f3_widget_texts(&host, &format!("txtElementAttack_{idx}"), &metrics),
            vec!["0"],
            "txtElementAttack_{idx} must render '0'"
        );
    }
    let unbound_draw = host.draw_list(100, &metrics);
    assert!(
        unbound_draw
            .texts()
            .all(|cmd| !cmd.text.contains('\u{2014}')),
        "unbound F3 DrawList must contain zero \\u{{2014}} characters"
    );

    // Bound Male player ("Nam").
    feed_s2c(
        &mut host,
        &player_sync_packet("ThanhLong", u8::from(RoleSex::Male), 60, 12_345),
    );
    assert_eq!(
        f3_widget_texts(&host, "WndSubTitle", &metrics),
        vec!["ThanhLong"]
    );
    assert_eq!(f3_widget_texts(&host, "WndLabel", &metrics), vec!["Nam"]);
    let male_draw = host.draw_list(100, &metrics);
    assert!(
        male_draw.texts().all(|cmd| !cmd.text.contains('\u{2014}')),
        "bound male F3 DrawList must contain zero \\u{{2014}} characters"
    );

    // Bound Female player ("Nữ") on a fresh session.
    let mut female_host = real_vfs_and_legacy_f3_host();
    open_legacy_f3(&mut female_host, &metrics);
    feed_s2c(
        &mut female_host,
        &player_sync_packet("BachLien", u8::from(RoleSex::Female), 75, 54_321),
    );
    assert_eq!(
        f3_widget_texts(&female_host, "WndSubTitle", &metrics),
        vec!["BachLien"]
    );
    assert_eq!(
        f3_widget_texts(&female_host, "WndLabel", &metrics),
        vec!["Nữ"]
    );
    let female_draw = female_host.draw_list(100, &metrics);
    assert!(
        female_draw
            .texts()
            .all(|cmd| !cmd.text.contains('\u{2014}')),
        "bound female F3 DrawList must contain zero \\u{{2014}} characters"
    );
}

fn damage_tag_sync_packet(npc_id: u32, outer: (i32, i32), inner: (i32, i32)) -> ServerPacket {
    let split = |v: i32| -> (u16, u16) {
        let bits = v as u32;
        ((bits >> 16) as u16, (bits & 0xffff) as u16)
    };
    let (omax_hi, omax_lo) = split(outer.1);
    let (omin_hi, omin_lo) = split(outer.0);
    let (imax_hi, imax_lo) = split(inner.1);
    let (imin_hi, imin_lo) = split(inner.0);
    ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id,
        pairs: vec![
            (0x24, omax_hi),
            (0x25, omax_lo),
            (0x26, omin_hi),
            (0x27, omin_lo),
            (0x28, imax_hi),
            (0x29, imax_lo),
            (0x2a, imin_hi),
            (0x2b, imin_lo),
        ],
    })
}

fn legacy_f3_text_attrs_rows(host: &ScreenHost, metrics: &FixedMetrics) -> Vec<Vec<UiTextCmd>> {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
        .expect("legacy F3 screen must be open");
    let wid = screen
        .tree
        .find("TextAttrs")
        .expect("legacy F3 must contain TextAttrs");
    let draw = host.draw_list(100, metrics);
    let mut rows: Vec<Vec<UiTextCmd>> = Vec::new();
    for cmd in draw.texts().filter(|cmd| cmd.widget == wid).cloned() {
        if let Some(last) = rows.last_mut() {
            if last[0].rect.y == cmd.rect.y {
                last.push(cmd);
                continue;
            }
        }
        rows.push(vec![cmd]);
    }
    rows
}

fn click_point(host: &mut ScreenHost, x: i32, y: i32, now_ms: u32, metrics: &FixedMetrics) {
    let logical = (x as f32, y as f32);
    let down = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical,
        },
        now_ms,
        metrics,
    );
    assert!(down.consumed, "click at ({x}, {y}) must be consumed");
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical,
        },
        now_ms + 1,
        metrics,
    );
}

#[test]
fn legacy_f3_renders_25_vietnamese_text_attrs_rows_with_exact_geometry_and_colors() {
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = real_vfs_and_legacy_f3_host();
    open_legacy_f3(&mut host, &metrics);

    let pre_sync_rows = legacy_f3_text_attrs_rows(&host, &metrics);
    for (offset, row) in pre_sync_rows[4..=18].iter().enumerate() {
        assert_eq!(
            row[1].text.as_ref(),
            "-",
            "pre-sync row {} must render '-' placeholder",
            offset + 4
        );
    }

    // Distinct wire stats [Str=11, Dex=22, Eng=33, Vit=44, Ins=55] and distinct HP/MP/damage.
    let mut sync = match player_sync_packet("ThanhLong", u8::from(RoleSex::Male), 60, 12_345) {
        ServerPacket::PlayerNormalSync(p) => p,
        _ => unreachable!(),
    };
    sync.stat_15 = 11; // Str (wire 0)
    sync.stat_17 = 22; // Dex (wire 1)
    sync.stat_19 = 33; // Eng (wire 2)
    sync.stat_1b = 44; // Vit (wire 3)
    sync.stat_1d = 55; // Ins (wire 4)
    sync.life = 820;
    sync.field_1f = 1200; // max_life
    sync.mana = 310;
    sync.field_27 = 640; // max_mana
    feed_s2c(&mut host, &ServerPacket::PlayerNormalSync(sync));
    feed_s2c(
        &mut host,
        &damage_tag_sync_packet(LOCAL_PLAYER_ID, (110, 185), (220, 340)),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![
                (0x1a, 7),
                (0x3b, 7),
                (0x87, 101),
                (0x3d, 0x0c08),
                (0x3e, 34),
                (0x3f, 45),
                (0x86, 102),
                (0x3c, 0x0900),
                (0x82, 13),
                (0x84, 14),
                (0x83, 15),
                (0x85, 16),
                (0x89, 17),
                (0x8a, 18),
                (0x42, 19),
                (0x1f, 20),
                (0x2c, 0x0e05),
            ],
        }),
    );

    let rows = legacy_f3_text_attrs_rows(&host, &metrics);
    assert_eq!(
        rows.len(),
        25,
        "legacy F3 [TextAttrs] must emit all 25 rows"
    );

    let ys: Vec<i32> = rows.iter().map(|r| r[0].rect.y).collect();
    for i in 1..19 {
        assert_eq!(ys[i] - ys[i - 1], 16, "row {i} must step by _YOffset=16");
    }
    assert_eq!(
        ys[19] - ys[18],
        16 + 5,
        "row 19 must apply _YOffset + _YOffset_Add1 (16 + 5)"
    );
    for i in 20..24 {
        assert_eq!(ys[i] - ys[i - 1], 16, "row {i} must step by _YOffset=16");
    }
    assert_eq!(
        ys[24] - ys[23],
        16 + 12,
        "row 24 must apply cumulative _YOffset + _YOffset_Add2 (16 + 12)"
    );

    // Every row has prefix (PrefixColor 79,142,101) + value on the same Y.
    for (idx, row) in rows.iter().enumerate() {
        assert_eq!(
            row.len(),
            2,
            "row {idx} must emit prefix + value text commands, got {row:?}"
        );
        assert_eq!(
            row[0].color,
            [79, 142, 101],
            "row {idx} prefix must use PrefixColor"
        );
        assert!(
            row[1].rect.x > row[0].rect.x,
            "row {idx} value must follow prefix with single-space separation"
        );
    }

    // Row 0: Sinh lực HP in red [239, 95, 95].
    assert!(
        rows[0][0].text.contains("Sinh lực"),
        "row 0 prefix must decode Vietnamese 'Sinh lực', got {:?}",
        rows[0][0].text
    );
    assert_eq!(rows[0][1].text.as_ref(), "820/1200");
    assert_eq!(rows[0][1].color, [239, 95, 95]);

    // Row 1: Nội lực MP in blue [68, 151, 232].
    assert!(
        rows[1][0].text.contains("Nội lực"),
        "row 1 prefix must decode Vietnamese 'Nội lực', got {:?}",
        rows[1][0].text
    );
    assert_eq!(rows[1][1].text.as_ref(), "310/640");
    assert_eq!(rows[1][1].color, [68, 151, 232]);

    // Row 2 (_txt3): Ngoại công = outer damage.
    assert!(rows[2][0].text.contains("Ngoại công"));
    assert_eq!(rows[2][1].text.as_ref(), "110-185");
    assert_eq!(rows[2][1].color, [205, 205, 205]);

    // Row 3 (_txt4): Nội công = inner combat damage (NOT base Energy 44!).
    assert!(rows[3][0].text.contains("Nội công"));
    assert_eq!(rows[3][1].text.as_ref(), "220-340");
    assert_eq!(rows[3][1].color, [205, 205, 205]);

    // Rows 4..=18 (_txt5.._txt19): live combat attributes after S2C 0x23 + S2C 0x34 tags.
    let combat = host
        .world_session()
        .expect("session")
        .local_combat_attributes()
        .expect("local_combat_attributes");
    assert_ne!(combat.accuracy, combat.dodge);
    assert!(combat.accuracy > 101);
    assert!(combat.dodge > 102);
    let expected_combat_rows = [
        (4, "7".to_string()),
        (5, combat.accuracy.to_string()),
        (6, "12%+34".to_string()),
        (7, "8%+45".to_string()),
        (8, combat.dodge.to_string()),
        (9, "9".to_string()),
        (10, "13".to_string()),
        (11, "14".to_string()),
        (12, "15".to_string()),
        (13, "16".to_string()),
        (14, "17".to_string()),
        (15, "18".to_string()),
        (16, "19".to_string()),
        (17, "20".to_string()),
        (18, "5/14".to_string()),
    ];
    for (row_idx, expected) in &expected_combat_rows {
        assert_eq!(
            rows[*row_idx][1].text.as_ref(),
            expected.as_str(),
            "row {row_idx} rendered value mismatch"
        );
    }
    assert!(rows[18][0].text.contains("Tốc độ di chuyển"));
    for (offset, row) in rows[4..=18].iter().enumerate() {
        assert_eq!(
            row[1].color,
            [205, 205, 205],
            "row {} must use AttributeTextClr",
            offset + 4
        );
    }

    // Rows 19..=23 (_txt20.._txt24): direct wire order [0=Str, 1=Dex, 2=Eng, 3=Vit, 4=Ins].
    assert!(rows[19][0].text.contains("Sức mạnh"));
    assert_eq!(rows[19][1].text.as_ref(), "11"); // _txt20 Sức mạnh (Str, wire 0)
    assert!(rows[20][0].text.contains("Thân pháp"));
    assert_eq!(rows[20][1].text.as_ref(), "22"); // _txt21 Thân pháp (Dex, wire 1)
    assert!(rows[21][0].text.contains("Nội công"));
    assert_eq!(rows[21][1].text.as_ref(), "33"); // _txt22 Nội công (Base Energy, wire 2)
    assert!(rows[22][0].text.contains("Gân cốt"));
    assert_eq!(rows[22][1].text.as_ref(), "44"); // _txt23 Gân cốt (Vit, wire 3)
    assert!(rows[23][0].text.contains("Linh hoạt"));
    assert_eq!(rows[23][1].text.as_ref(), "55"); // _txt24 Linh hoạt (Ins, wire 4)

    // Row 24 (_txt25): Tiềm năng in PotentialPointColor [255, 206, 0] when remain > 0.
    assert!(rows[24][0].text.contains("Tiềm năng"));
    assert_eq!(rows[24][1].text.as_ref(), "7");
    assert_eq!(rows[24][1].color, [255, 206, 0]);

    // No synthetic English labels or invisible em-dashes leak onto legacy F3.
    let draw = host.draw_list(100, &metrics);
    for cmd in draw.texts() {
        assert!(!cmd.text.contains('\u{2014}'));
        assert!(!cmd.text.starts_with("Outer damage"));
        assert!(!cmd.text.starts_with("Inner damage"));
        assert!(!cmd.text.starts_with("Remain:"));
        assert!(!cmd.text.starts_with("Str:"));
    }

    // When remain == 0, Tiềm năng uses AttributeTextClr [205, 205, 205].
    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x1a, 0)],
        }),
    );
    let zero_rows = legacy_f3_text_attrs_rows(&host, &metrics);
    assert_eq!(zero_rows[24][1].text.as_ref(), "0");
    assert_eq!(zero_rows[24][1].color, [205, 205, 205]);
}

#[test]
fn f3_stat_rows_are_wire_order_and_plus_targets_dexterity() {
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = real_vfs_and_legacy_f3_host();
    open_legacy_f3(&mut host, &metrics);

    let mut sync = match player_sync_packet("ThanhLong", u8::from(RoleSex::Male), 60, 12_345) {
        ServerPacket::PlayerNormalSync(p) => p,
        _ => unreachable!(),
    };
    sync.stat_15 = 10; // Str (wire 0)
    sync.stat_17 = 20; // Dex (wire 1)
    sync.stat_19 = 30; // Eng (wire 2)
    sync.stat_1b = 40; // Vit (wire 3)
    sync.stat_1d = 50; // Ins (wire 4)
    feed_s2c(&mut host, &ServerPacket::PlayerNormalSync(sync));
    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![
                (0x1a, 5),
                (0x34, 1609),
                (0x35, 513),
                (0x36, 425),
                (0x37, 1048),
                (0x38, 295),
            ],
        }),
    );
    let _ = host
        .world_session_mut()
        .expect("session")
        .drain_outbound_packets();

    let rows = legacy_f3_text_attrs_rows(&host, &metrics);
    assert_eq!(rows[19][1].text.as_ref(), "1609");
    assert_eq!(rows[20][1].text.as_ref(), "513");
    assert_eq!(rows[21][1].text.as_ref(), "425");
    assert_eq!(rows[22][1].text.as_ref(), "1048");
    assert_eq!(rows[23][1].text.as_ref(), "295");

    let (row1_add_pt, row1_sub_pt, ok_pt) = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .expect("legacy F3 open");
        let add_rect = f3
            .tree
            .widget(f3.tree.find("AddAttrBtns").expect("AddAttrBtns"))
            .unwrap()
            .absolute;
        let sub_rect = f3
            .tree
            .widget(f3.tree.find("DecAttrBtns").expect("DecAttrBtns"))
            .unwrap()
            .absolute;
        let ok_rect = f3
            .tree
            .widget(
                f3.tree
                    .find("BtnAttribPointModifyOK")
                    .expect("BtnAttribPointModifyOK"),
            )
            .unwrap()
            .absolute;
        let y_step = f3
            .tree
            .widget(f3.tree.find("TextAttrs").expect("TextAttrs"))
            .unwrap()
            .props
            .get_i32("_YOffset")
            .unwrap_or(16);
        let row1_y = add_rect.y + y_step + add_rect.height.max(14) / 2;
        (
            (add_rect.x + add_rect.width.max(14) / 2, row1_y),
            (sub_rect.x + sub_rect.width.max(14) / 2, row1_y),
            (ok_rect.center().x, ok_rect.center().y),
        )
    };

    // Click '+' twice on legacy row 1 (Thân pháp -> wire 1 = Dex), then '-' once -> net +1 Dex.
    click_point(&mut host, row1_add_pt.0, row1_add_pt.1, 110, &metrics);
    click_point(&mut host, row1_add_pt.0, row1_add_pt.1, 120, &metrics);
    click_point(&mut host, row1_sub_pt.0, row1_sub_pt.1, 130, &metrics);

    let draft_rows = legacy_f3_text_attrs_rows(&host, &metrics);
    assert_eq!(
        draft_rows[20][1].text.as_ref(),
        "21",
        "row 1 (Thân pháp, _txt21) must stage Dex from 20 -> 21"
    );
    assert_eq!(
        draft_rows[22][1].text.as_ref(),
        "40",
        "row 3 (Gân cốt, _txt23 / Vit wire 3) must remain untouched at 40"
    );
    assert_eq!(draft_rows[24][1].text.as_ref(), "4");

    // Confirm dispatches C2sPlayerAddProperty with add_dexterity=1 (wire 1).
    click_point(&mut host, ok_pt.0, ok_pt.1, 140, &metrics);
    let outbound = host
        .world_session_mut()
        .expect("session")
        .drain_outbound_packets();
    assert!(
        outbound.iter().any(|pkt| {
            matches!(
                pkt,
                ClientPacket::PlayerAddProperty(C2sPlayerAddProperty {
                    add_strength: 0,
                    add_dexterity: 1,
                    add_energy: 0,
                    add_vitality: 0,
                    add_insight: 0,
                })
            )
        }),
        "expected C2sPlayerAddProperty with add_dexterity=1 (wire 1), got {outbound:?}"
    );
}

#[test]
fn legacy_f3_header_widgets_do_not_overlap_tabs() {
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = real_vfs_and_legacy_f3_host();
    open_legacy_f3(&mut host, &metrics);

    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
        .expect("legacy F3 screen must be open");
    let rect_of = |name: &str| {
        let wid = screen
            .tree
            .find(name)
            .unwrap_or_else(|| panic!("legacy F3 missing widget {name}"));
        screen.tree.widget(wid).expect("widget").absolute
    };

    let head = rect_of("MainHead");
    let expected_headers = [
        ("WndTitle", (8, 8, 140, 16)),
        ("WndSubTitle", (152, 8, 132, 16)),
        ("WndLabel", (288, 8, 48, 16)),
    ];
    let headers: Vec<(&str, jx2_ui::RectI)> = expected_headers
        .iter()
        .map(|&(name, (dx, dy, w, h))| {
            let rect = rect_of(name);
            assert_eq!(
                (rect.x - head.x, rect.y - head.y, rect.width, rect.height),
                (dx, dy, w, h),
                "{name} must sit in the F3 header band relative to MainHead"
            );
            (name, rect)
        })
        .collect();

    assert!(
        headers[2].1.width >= 36,
        "WndLabel width must fit 'Nam'/'Nu' without clipping, got {}",
        headers[2].1.width
    );

    for i in 0..headers.len() {
        for j in (i + 1)..headers.len() {
            let (name_a, rect_a) = headers[i];
            let (name_b, rect_b) = headers[j];
            assert!(
                rect_a.intersect(&rect_b).is_empty(),
                "header widgets {name_a} ({rect_a:?}) and {name_b} ({rect_b:?}) must not overlap"
            );
        }
    }

    for tab_idx in 0..=4 {
        let tab_name = format!("BtnInfoPad_{tab_idx}");
        let tab_rect = rect_of(&tab_name);
        for &(name, rect) in &headers {
            assert!(
                rect.intersect(&tab_rect).is_empty(),
                "header widget {name} ({rect:?}) must not overlap {tab_name} ({tab_rect:?})"
            );
        }
    }

    // Verify U-22-26-1: header band x=8..336, y=8..24 does not collide with BtnClose or BtnHelp.
    for btn_name in ["BtnClose", "BtnHelp"] {
        let btn_rect = rect_of(btn_name);
        for &(name, rect) in &headers {
            assert!(
                rect.intersect(&btn_rect).is_empty(),
                "header widget {name} ({rect:?}) must not overlap {btn_name} ({btn_rect:?})"
            );
        }
    }
}

#[test]
fn legacy_f3_binds_elements_and_next_level_exp() {
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = real_vfs_and_legacy_f3_host();
    open_legacy_f3(&mut host, &metrics);

    feed_s2c(
        &mut host,
        &player_sync_packet("ThanhLong", u8::from(RoleSex::Male), 60, 12_345),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![
                (0x72, 11),
                (0x73, 22),
                (0x74, 33),
                (0x75, 44),
                (0x76, 55),
                (0x77, 66),
                (0x78, 77),
                (0x79, 88),
                (0x7a, 99),
                (0x7b, 100),
            ],
        }),
    );

    let expected_elements = [
        ("11", "22"),
        ("33", "44"),
        ("55", "66"),
        ("77", "88"),
        ("99", "100"),
    ];
    for (idx, (atk, def)) in expected_elements.iter().enumerate() {
        assert_eq!(
            f3_widget_texts(&host, &format!("txtElementAttack_{idx}"), &metrics),
            vec![*atk]
        );
        assert_eq!(
            f3_widget_texts(&host, &format!("txtElementDefend_{idx}"), &metrics),
            vec![*def]
        );
    }

    let next_exp = host
        .world_session()
        .expect("session")
        .local_next_level_exp()
        .expect("local_next_level_exp");
    let prefix = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .expect("legacy F3 open");
        let wid = f3.tree.find("TxtNextLevelExp").expect("TxtNextLevelExp");
        f3.tree
            .widget(wid)
            .unwrap()
            .props
            .get_text("$PrefixText")
            .filter(|p| !p.trim().is_empty())
            .map(|p| p.into_owned())
            .unwrap_or_else(|| "Next:".to_string())
    };
    let next_texts = f3_widget_texts(&host, "TxtNextLevelExp", &metrics);
    assert_eq!(next_texts.len(), 1);
    assert!(
        !next_texts[0].ends_with(" -"),
        "TxtNextLevelExp must not show '-' once synced, got {:?}",
        next_texts
    );
    assert_eq!(next_texts[0], format!("{prefix} {next_exp}"));
}

#[test]
fn six_digit_hp_is_not_clipped_by_attribute_pad() {
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = real_vfs_and_legacy_f3_host();
    open_legacy_f3(&mut host, &metrics);

    feed_s2c(
        &mut host,
        &player_sync_packet("ThanhLong", u8::from(RoleSex::Male), 60, 12_345),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x10, 5), (0x11, 0x5280), (0x12, 4), (0x13, 0xEBC3)],
        }),
    );

    let rows = legacy_f3_text_attrs_rows(&host, &metrics);
    let prefix = &rows[0][0];
    let value = &rows[0][1];
    assert!(
        prefix.text.contains("Sinh lực"),
        "expected row 0 prefix 'Sinh lực', got {:?}",
        prefix.text
    );
    assert_eq!(value.text.as_ref(), "322499/348800");
    assert!(
        prefix.scissor.width >= 180,
        "prefix scissor width must be >= 180, got {}",
        prefix.scissor.width
    );
    assert!(
        value.scissor.right() >= prefix.rect.x + 180,
        "value scissor right ({}) must reach prefix.rect.x + 180 ({})",
        value.scissor.right(),
        prefix.rect.x + 180
    );
}
