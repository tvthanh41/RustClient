use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use jx2_net::codec::framer::{encode_frame, PacketFramer};
use jx2_net::handshake::build_account_begin;
use jx2_net::FramerMode;
use jx2_protocol::{
    route_name, route_to_faction, BishopLoginRequest, BishopRoleEntry, BishopRoleList,
    BISHOP_CREATE_ROLE_RESULT_SIZE, BISHOP_LOGIN_BODY_LENGTH, BISHOP_LOGIN_PACKET_SIZE,
    BISHOP_LOGIN_SUCCESS, BISHOP_OPCODE_CREATE_ROLE, BISHOP_OPCODE_CREATE_ROLE_RESULT,
    BISHOP_OPCODE_ENTER_GAME, BISHOP_OPCODE_LOGIN, BISHOP_OPCODE_ROLE_LIST, BISHOP_ROLE_ENTRY_SIZE,
    BISHOP_ROLE_FLAG_FROZEN, BISHOP_ROLE_FLAG_PENDING_DELETE, BISHOP_ROLE_LIST_HEADER_SIZE,
    BISHOP_ROLE_NAME_SIZE, ROUTE_NAMES_VI,
};
use jx2_screens::bishop_session::{BishopEvent, BishopSession, RealmEntry, ServerEndpoint};
use jx2_screens::connect_info::{InfoStringTable, LEGACY_CONNECT_INFO_HASH};
use jx2_screens::host::{open_legacy_sprite_source, startup_fonts, ScreenHost};
use jx2_screens::login::{LEGACY_LOGIN_HASH, LEGACY_REALM_SELECT_HASH};
use jx2_screens::role_select::{format_role_timestamp, RoleSelectScreen, LEGACY_ROLE_SELECT_HASH};
use jx2_text::{AdvanceMode, AsfMeasurer, LayoutOptions, RichText, TextContext};
use jx2_ui::render::FontMetrics;
use jx2_ui::tree::WidgetFlags;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{parse_layout, DawnUiShell, LayoutLoader, ShellResult};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const SEL_PLAYER_TEST_INI: &[u8] = b"\
[SelRole]\n\
._WndType=WndWindow\n\
Left=0\n\
Top=0\n\
Width=800\n\
Height=600\n\
\n\
[Player0]\n\
._WndType=WndButton\n\
._Parent=SelRole\n\
Left=10\n\
Top=10\n\
Width=200\n\
Height=80\n\
\n\
[Player1]\n\
._WndType=WndButton\n\
._Parent=SelRole\n\
Left=10\n\
Top=100\n\
Width=200\n\
Height=80\n\
\n\
[Player2]\n\
._WndType=WndButton\n\
._Parent=SelRole\n\
Left=10\n\
Top=190\n\
Width=200\n\
Height=80\n\
\n\
[RoleIndex0]\n\
._WndType=WndLabeledBtn\n\
._Parent=SelRole\n\
Left=10\n\
Top=10\n\
Width=20\n\
Height=20\n\
$Label=1\n\
\n\
[RoleIndex1]\n\
._WndType=WndLabeledBtn\n\
._Parent=SelRole\n\
Left=10\n\
Top=100\n\
Width=20\n\
Height=20\n\
$Label=2\n\
\n\
[RoleIndex2]\n\
._WndType=WndLabeledBtn\n\
._Parent=SelRole\n\
Left=10\n\
Top=190\n\
Width=20\n\
Height=20\n\
$Label=3\n\
\n\
[Name0]\n\
._WndType=WndText\n\
._Parent=SelRole\n\
Left=40\n\
Top=10\n\
Width=140\n\
Height=20\n\
\n\
[Name1]\n\
._WndType=WndText\n\
._Parent=SelRole\n\
Left=40\n\
Top=100\n\
Width=140\n\
Height=20\n\
\n\
[Name2]\n\
._WndType=WndText\n\
._Parent=SelRole\n\
Left=40\n\
Top=190\n\
Width=140\n\
Height=20\n\
\n\
[Level0]\n\
._WndType=WndText\n\
._Parent=SelRole\n\
Left=40\n\
Top=32\n\
Width=140\n\
Height=30\n\
\n\
[Level1]\n\
._WndType=WndText\n\
._Parent=SelRole\n\
Left=40\n\
Top=122\n\
Width=140\n\
Height=30\n\
\n\
[Level2]\n\
._WndType=WndText\n\
._Parent=SelRole\n\
Left=40\n\
Top=212\n\
Width=140\n\
Height=30\n\
\n\
[LoginOrDeleteTime0]\n\
._WndType=WndText\n\
._Parent=SelRole\n\
Left=40\n\
Top=64\n\
Width=140\n\
Height=20\n\
\n\
[LoginOrDeleteTime1]\n\
._WndType=WndText\n\
._Parent=SelRole\n\
Left=40\n\
Top=154\n\
Width=140\n\
Height=20\n\
\n\
[LoginOrDeleteTime2]\n\
._WndType=WndText\n\
._Parent=SelRole\n\
Left=40\n\
Top=244\n\
Width=140\n\
Height=20\n\
\n\
[Freeze0]\n\
._WndType=WndText\n\
._Parent=SelRole\n\
Left=180\n\
Top=10\n\
Width=20\n\
Height=20\n\
\n\
[Freeze1]\n\
._WndType=WndText\n\
._Parent=SelRole\n\
Left=180\n\
Top=100\n\
Width=20\n\
Height=20\n\
\n\
[Freeze2]\n\
._WndType=WndText\n\
._Parent=SelRole\n\
Left=180\n\
Top=190\n\
Width=20\n\
Height=20\n\
\n\
[SelDeleteRoleTip]\n\
._WndType=WndText\n\
._Parent=SelRole\n\
Left=250\n\
Top=10\n\
Width=200\n\
Height=20\n\
\n\
[ImgSelected]\n\
._WndType=WndImage\n\
._Parent=SelRole\n\
Left=0\n\
Top=0\n\
Width=200\n\
Height=80\n\
\n\
[ScrollUp]\n\
._WndType=WndButton\n\
._Parent=SelRole\n\
Left=220\n\
Top=10\n\
Width=24\n\
Height=24\n\
\n\
[ScrollDown]\n\
._WndType=WndButton\n\
._Parent=SelRole\n\
Left=220\n\
Top=250\n\
Width=24\n\
Height=24\n\
\n\
[Ok]\n\
._WndType=WndButton\n\
._Parent=SelRole\n\
Left=10\n\
Top=300\n\
Width=80\n\
Height=30\n\
\n\
[New]\n\
._WndType=WndButton\n\
._Parent=SelRole\n\
Left=100\n\
Top=300\n\
Width=80\n\
Height=30\n\
\n\
[Del]\n\
._WndType=WndButton\n\
._Parent=SelRole\n\
Left=190\n\
Top=300\n\
Width=80\n\
Height=30\n";

struct RoleFixture {
    name: &'static str,
    body_type: u8,
    level: u8,
    route: u8,
    flags: u8,
    head_res: u16,
    body_res: u16,
    leg_res: u16,
    coat_head: u16,
    coat_body: u16,
    coat_leg: u16,
    weapon_res: u16,
    last_login_time: u32,
}

fn encode_role_list(fixtures: &[RoleFixture]) -> Vec<u8> {
    let mut body =
        vec![0u8; BISHOP_ROLE_LIST_HEADER_SIZE + fixtures.len() * BISHOP_ROLE_ENTRY_SIZE];
    body[0] = BISHOP_OPCODE_ROLE_LIST;
    body[0x0A] = fixtures.len() as u8;
    for (idx, f) in fixtures.iter().enumerate() {
        let base = BISHOP_ROLE_LIST_HEADER_SIZE + idx * BISHOP_ROLE_ENTRY_SIZE;
        let nb = f.name.as_bytes();
        let len = nb.len().min(BISHOP_ROLE_NAME_SIZE - 1);
        body[base..base + len].copy_from_slice(&nb[..len]);
        body[base + 0x20] = f.body_type;
        body[base + 0x21] = f.level;
        body[base + 0x22] = f.route;
        body[base + 0x23] = f.flags;
        body[base + 0x24..base + 0x26].copy_from_slice(&f.head_res.to_le_bytes());
        body[base + 0x26..base + 0x28].copy_from_slice(&f.body_res.to_le_bytes());
        body[base + 0x28..base + 0x2A].copy_from_slice(&f.leg_res.to_le_bytes());
        body[base + 0x2A..base + 0x2C].copy_from_slice(&f.coat_head.to_le_bytes());
        body[base + 0x2C..base + 0x2E].copy_from_slice(&f.coat_body.to_le_bytes());
        body[base + 0x2E..base + 0x30].copy_from_slice(&f.coat_leg.to_le_bytes());
        body[base + 0x30..base + 0x32].copy_from_slice(&f.weapon_res.to_le_bytes());
        body[base + 0x54..base + 0x58].copy_from_slice(&f.last_login_time.to_le_bytes());
    }
    body
}

fn open_sel_player_shell() -> DawnUiShell {
    let doc = parse_layout(SEL_PLAYER_TEST_INI, LEGACY_ROLE_SELECT_HASH);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_ROLE_SELECT_HASH));
    shell
}

fn widget_text(shell: &DawnUiShell, name: &str) -> String {
    let screen = &shell.screens()[0];
    let id = screen.tree.find(name).expect("widget exists");
    screen
        .tree
        .widget(id)
        .unwrap()
        .props
        .get_text("$Text")
        .unwrap_or_default()
        .into_owned()
}

fn widget_label(shell: &DawnUiShell, name: &str) -> String {
    let screen = &shell.screens()[0];
    let id = screen.tree.find(name).expect("widget exists");
    screen
        .tree
        .widget(id)
        .unwrap()
        .props
        .get_text("$Label")
        .unwrap_or_default()
        .into_owned()
}

fn widget_hidden(shell: &DawnUiShell, name: &str) -> bool {
    let screen = &shell.screens()[0];
    let id = screen.tree.find(name).expect("widget exists");
    screen
        .tree
        .widget(id)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN)
}

fn widget_disabled(shell: &DawnUiShell, name: &str) -> bool {
    let screen = &shell.screens()[0];
    let id = screen.tree.find(name).expect("widget exists");
    screen
        .tree
        .widget(id)
        .unwrap()
        .flags
        .contains(WidgetFlags::DISABLED)
}

#[test]
fn decodes_full_88_byte_role_entry_and_route_tables() {
    let body = encode_role_list(&[RoleFixture {
        name: "KiemHiep",
        body_type: 3,
        level: 75,
        route: 2,
        flags: BISHOP_ROLE_FLAG_FROZEN | BISHOP_ROLE_FLAG_PENDING_DELETE,
        head_res: 11,
        body_res: 22,
        leg_res: 33,
        coat_head: 44,
        coat_body: 55,
        coat_leg: 66,
        weapon_res: 77,
        last_login_time: 1_709_164_800,
    }]);

    let decoded = BishopRoleList::decode(&body).expect("decode role list");
    assert_eq!(decoded.roles.len(), 1);
    let r = &decoded.roles[0];
    assert_eq!(r.name_str(), Some("KiemHiep"));
    assert_eq!(r.body_type(), 3);
    assert_eq!(r.sex(), 2);
    assert_eq!(r.level(), 75);
    assert_eq!(r.route(), 2);
    assert_eq!(r.flags(), 0x05);
    assert!(r.is_frozen());
    assert!(r.is_pending_delete());
    assert_eq!(r.head_res_id(), 11);
    assert_eq!(r.body_res_id(), 22);
    assert_eq!(r.leg_res_id(), 33);
    assert_eq!(r.coat_head_res_id(), 44);
    assert_eq!(r.coat_body_res_id(), 55);
    assert_eq!(r.coat_leg_res_id(), 66);
    assert_eq!(r.weapon_res_id(), 77);
    assert_eq!(r.last_login_time(), 1_709_164_800);

    assert_eq!(ROUTE_NAMES_VI.len(), 33);
    assert_eq!(route_name(r.route()), "Thiếu Lâm Đao");
    assert_eq!(route_to_faction(r.route()), 1);
    assert_eq!(route_name(255), "Vô môn phái");
    assert_eq!(route_to_faction(255), 0);

    // Verify timestamp formatter determinism (epoch 0, regular date, leap day).
    assert_eq!(format_role_timestamp(0), "");
    assert_eq!(format_role_timestamp(1), "1970-1-1 00:00");
    assert_eq!(format_role_timestamp(1_709_164_800), "2024-2-29 00:00");
    assert_eq!(format_role_timestamp(1_735_689_540), "2024-12-31 23:59");
}

#[test]
fn populates_sel_player_cards_flags_and_auto_selects_slot_zero() {
    let body = encode_role_list(&[
        RoleFixture {
            name: "Alpha",
            body_type: 0,
            level: 99,
            route: 14, // Võ Đang Kiếm
            flags: BISHOP_ROLE_FLAG_FROZEN,
            head_res: 1,
            body_res: 2,
            leg_res: 3,
            coat_head: 0,
            coat_body: 0,
            coat_leg: 0,
            weapon_res: 0,
            last_login_time: 1_709_164_800, // 2024-2-29 00:00
        },
        RoleFixture {
            name: "Beta",
            body_type: 2,
            level: 12,
            route: 0, // Vô môn phái
            flags: BISHOP_ROLE_FLAG_PENDING_DELETE,
            head_res: 0,
            body_res: 0,
            leg_res: 0,
            coat_head: 0,
            coat_body: 0,
            coat_leg: 0,
            weapon_res: 0,
            last_login_time: 0,
        },
    ]);
    let roles = BishopRoleList::decode(&body).unwrap().roles;

    let mut shell = open_sel_player_shell();
    let mut role_select = RoleSelectScreen::new();
    role_select.set_roles(roles);
    assert_eq!(role_select.selected_name(), Some("Alpha"));
    role_select.sync_widgets(&mut shell.screens_mut()[0]);

    assert!(!widget_disabled(&shell, "Ok"));
    assert!(!widget_disabled(&shell, "New"));
    assert!(widget_hidden(&shell, "ScrollUp"));
    assert!(widget_hidden(&shell, "ScrollDown"));

    assert_eq!(widget_text(&shell, "Name0"), "Alpha");
    assert_eq!(widget_text(&shell, "Level0"), "Võ Đang Kiếm\ncấp 99");
    assert_eq!(widget_text(&shell, "LoginOrDeleteTime0"), "2024-2-29 00:00");
    assert!(!widget_hidden(&shell, "Freeze0"));
    assert!(widget_hidden(&shell, "SelDeleteRoleTip"));

    assert_eq!(widget_text(&shell, "Name1"), "Beta");
    assert_eq!(widget_text(&shell, "Level1"), "Vô môn phái\ncấp 12");
    assert_eq!(widget_text(&shell, "LoginOrDeleteTime1"), "");
    assert!(widget_hidden(&shell, "Freeze1"));

    assert!(widget_hidden(&shell, "Name2"));
    assert!(widget_hidden(&shell, "Level2"));
    assert!(widget_hidden(&shell, "LoginOrDeleteTime2"));
    assert!(widget_hidden(&shell, "Freeze2"));

    // Selecting Beta (pending delete) reveals SelDeleteRoleTip.
    assert!(role_select.select_slot(1));
    role_select.sync_widgets(&mut shell.screens_mut()[0]);
    assert!(!widget_hidden(&shell, "SelDeleteRoleTip"));

    // on_role_created copies entry_name into raw[..32] and preserves body_type; 3rd role disables New.
    role_select.set_body_type(2);
    role_select.on_role_created("Gamma");
    let created: &BishopRoleEntry = role_select.roles().last().unwrap();
    assert_eq!(created.name_str(), Some("Gamma"));
    assert_eq!(&created.raw[..5], b"Gamma");
    assert_eq!(created.raw[5], 0);
    assert_eq!(created.body_type(), 2);
    assert_eq!(created.sex(), 2);
    role_select.sync_widgets(&mut shell.screens_mut()[0]);
    assert!(widget_disabled(&shell, "New"));
}

#[test]
fn page_by_three_scroll_with_four_roles() {
    let make = |name, level, route| RoleFixture {
        name,
        body_type: 0,
        level,
        route,
        flags: 0,
        head_res: 0,
        body_res: 0,
        leg_res: 0,
        coat_head: 0,
        coat_body: 0,
        coat_leg: 0,
        weapon_res: 0,
        last_login_time: 0,
    };
    let body = encode_role_list(&[
        make("Role1", 10, 1),
        make("Role2", 20, 5),
        make("Role3", 30, 13),
        make("Role4", 40, 32),
    ]);
    let roles = BishopRoleList::decode(&body).unwrap().roles;

    let mut shell = open_sel_player_shell();
    let mut role_select = RoleSelectScreen::new();
    role_select.set_roles(roles);
    role_select.sync_widgets(&mut shell.screens_mut()[0]);

    // 4 roles -> scroll arrows visible, New disabled (>= 3).
    assert!(!widget_hidden(&shell, "ScrollUp"));
    assert!(!widget_hidden(&shell, "ScrollDown"));
    assert!(widget_disabled(&shell, "New"));
    assert_eq!(role_select.scroll_offset(), 0);
    assert_eq!(widget_text(&shell, "Name0"), "Role1");
    assert_eq!(widget_text(&shell, "Name1"), "Role2");
    assert_eq!(widget_text(&shell, "Name2"), "Role3");
    assert_eq!(widget_label(&shell, "RoleIndex0"), "1");
    assert_eq!(widget_label(&shell, "RoleIndex1"), "2");
    assert_eq!(widget_label(&shell, "RoleIndex2"), "3");

    // Scroll down 1 page -> offset jumps 0 -> 3 (showing Role4 at slot 0, hiding slots 1 & 2).
    role_select.scroll(1);
    role_select.sync_widgets(&mut shell.screens_mut()[0]);
    assert_eq!(role_select.scroll_offset(), 3);
    assert_eq!(widget_text(&shell, "Name0"), "Role4");
    assert_eq!(widget_text(&shell, "Level0"), "Kiếm Tôn\ncấp 40");
    assert_eq!(widget_label(&shell, "RoleIndex0"), "4");
    assert_eq!(widget_label(&shell, "RoleIndex1"), "5");
    assert_eq!(widget_label(&shell, "RoleIndex2"), "6");
    assert!(widget_hidden(&shell, "Name1"));
    assert!(widget_hidden(&shell, "Name2"));

    // Overscrolling clamps at offset 3; scrolling up 1 page returns to offset 0.
    role_select.scroll(5);
    assert_eq!(role_select.scroll_offset(), 3);
    role_select.scroll(-1);
    assert_eq!(role_select.scroll_offset(), 0);
}

fn build_verify_result(result_code: u32, account: &str) -> [u8; BISHOP_LOGIN_PACKET_SIZE] {
    let mut bytes = [0u8; BISHOP_LOGIN_PACKET_SIZE];
    bytes[0] = BISHOP_OPCODE_LOGIN;
    bytes[1..3].copy_from_slice(&BISHOP_LOGIN_BODY_LENGTH.to_le_bytes());
    bytes[3..7].copy_from_slice(&result_code.to_le_bytes());
    let acct_bytes = account.as_bytes();
    let len = acct_bytes.len().min(32);
    bytes[7..7 + len].copy_from_slice(&acct_bytes[..len]);
    bytes[0x6B..0x6F].copy_from_slice(&309u32.to_le_bytes());
    bytes[0x6F..0x73].copy_from_slice(&2u32.to_le_bytes());
    bytes
}

async fn read_next_c2s_frame(stream: &mut TcpStream, framer: &mut PacketFramer) -> Option<Vec<u8>> {
    let mut buf = [0u8; 1024];
    loop {
        if let Some(frame) = framer.poll_next().expect("valid frame") {
            return Some(frame.payload.to_vec());
        }
        let n = stream.read(&mut buf).await.expect("read c2s");
        if n == 0 {
            return None;
        }
        framer.feed(&buf[..n]);
    }
}

fn spawn_body_type_peer(rt: &Runtime) -> (SocketAddr, mpsc::Receiver<Vec<u8>>) {
    let (create_tx, create_rx) = mpsc::channel::<Vec<u8>>();
    let listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind listener");
    let addr = listener.local_addr().expect("listener addr");
    rt.spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("accept peer");
        let handshake = build_account_begin(0x1122_3344, 0x5566_7788);
        let hs_frame = encode_frame(FramerMode::Standard, None, &handshake).unwrap();
        stream.write_all(&hs_frame).await.unwrap();
        stream.flush().await.unwrap();

        let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
        let login_payload = read_next_c2s_frame(&mut stream, &mut framer).await.unwrap();
        let _ = BishopLoginRequest::decode(&login_payload).unwrap();

        let verify = build_verify_result(BISHOP_LOGIN_SUCCESS, "tester");
        stream
            .write_all(&encode_frame(FramerMode::Standard4, None, &verify).unwrap())
            .await
            .unwrap();

        let empty_roles = encode_role_list(&[]);
        stream
            .write_all(&encode_frame(FramerMode::Standard4, None, &empty_roles).unwrap())
            .await
            .unwrap();
        stream.flush().await.unwrap();

        while let Some(payload) = read_next_c2s_frame(&mut stream, &mut framer).await {
            if payload.first().copied() == Some(BISHOP_OPCODE_CREATE_ROLE) {
                let _ = create_tx.send(payload);
                let mut res = [0u8; BISHOP_CREATE_ROLE_RESULT_SIZE];
                res[0] = BISHOP_OPCODE_CREATE_ROLE_RESULT;
                res[0x25..0x27].copy_from_slice(&1u16.to_le_bytes());
                stream
                    .write_all(&encode_frame(FramerMode::Standard4, None, &res).unwrap())
                    .await
                    .unwrap();
                stream.flush().await.unwrap();
            }
        }
    });
    (addr, create_rx)
}

#[test]
fn create_role_wire_packet_carries_selected_body_type() {
    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let (addr, create_rx) = spawn_body_type_peer(&rt);

    let mut session = BishopSession::new().expect("bishop session");
    session.submit_login(
        ServerEndpoint::from(addr),
        "tester".into(),
        "pass123".into(),
    );

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut ready = false;
    while Instant::now() < deadline {
        for ev in session.poll() {
            if matches!(ev, BishopEvent::RoleList { .. }) {
                ready = true;
            }
        }
        if ready {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(ready, "timed out waiting for RoleList");

    let mut role_select = RoleSelectScreen::new();
    for (body_type, name) in [(1usize, "strong_m"), (3usize, "petite_f")] {
        role_select.set_body_type(body_type);
        assert_eq!(role_select.body_type(), body_type as u8);
        let valid_name = role_select.try_begin_create(name).expect("valid create");
        session
            .request_create_role(valid_name, role_select.body_type())
            .expect("send create role");

        let wire = create_rx
            .recv_timeout(Duration::from_secs(3))
            .expect("receive C2S 0x21");
        let mut expected = vec![BISHOP_OPCODE_CREATE_ROLE, body_type as u8, 0x00, 0x00];
        expected.extend_from_slice(name.as_bytes());
        expected.push(0x00);
        assert_eq!(wire, expected);

        let wait_deadline = Instant::now() + Duration::from_secs(3);
        let mut created = false;
        while Instant::now() < wait_deadline {
            for ev in session.poll() {
                if let BishopEvent::RoleCreated {
                    name: created_name, ..
                } = ev
                {
                    role_select.on_role_created(&created_name);
                    created = true;
                }
            }
            if created {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(created, "timed out waiting for RoleCreated for {name}");
    }
}

#[test]
fn frozen_role_cannot_begin_enter_while_normal_role_can() {
    let body = encode_role_list(&[
        RoleFixture {
            name: "FrozenHero",
            body_type: 0,
            level: 60,
            route: 14,
            flags: BISHOP_ROLE_FLAG_FROZEN,
            head_res: 0,
            body_res: 0,
            leg_res: 0,
            coat_head: 0,
            coat_body: 0,
            coat_leg: 0,
            weapon_res: 0,
            last_login_time: 0,
        },
        RoleFixture {
            name: "NormalHero",
            body_type: 1,
            level: 50,
            route: 2,
            flags: 0,
            head_res: 0,
            body_res: 0,
            leg_res: 0,
            coat_head: 0,
            coat_body: 0,
            coat_leg: 0,
            weapon_res: 0,
            last_login_time: 0,
        },
    ]);
    let roles = BishopRoleList::decode(&body).unwrap().roles;

    let mut role_select = RoleSelectScreen::new();
    role_select.set_roles(roles);
    assert_eq!(role_select.selected_name(), Some("FrozenHero"));
    assert_eq!(role_select.try_begin_enter(), None);
    assert!(!role_select.is_pending_enter());
    assert_eq!(role_select.status(), "ROLE IS FROZEN");

    assert!(role_select.select_slot(1));
    assert_eq!(role_select.selected_name(), Some("NormalHero"));
    assert_eq!(
        role_select.try_begin_enter(),
        Some("NormalHero".to_string())
    );
    assert!(role_select.is_pending_enter());

    assert_eq!(
        InfoStringTable::default().get(41),
        "Nhân vật này hiện đang bị đóng băng!"
    );
}

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn legacy_data_dir() -> Option<PathBuf> {
    let dir = Path::new(REAL_CLIENT_DIR).join("data");
    dir.is_dir().then_some(dir)
}

fn host_has_screen(host: &ScreenHost, hash: u32) -> bool {
    host.shell().screens().iter().any(|s| s.hash == hash)
}

fn host_is_root_hidden(host: &ScreenHost, hash: u32) -> bool {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("screen {hash:#x} not open"));
    screen
        .tree
        .widget(screen.root)
        .expect("root widget")
        .flags
        .contains(WidgetFlags::HIDDEN)
}

fn host_is_widget_hidden(host: &ScreenHost, hash: u32, widget_name: &str) -> bool {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("screen {hash:#x} not open"));
    let id = screen
        .tree
        .find(widget_name)
        .unwrap_or_else(|| panic!("widget {widget_name} missing on {hash:#x}"));
    screen
        .tree
        .widget(id)
        .expect("widget node")
        .flags
        .contains(WidgetFlags::HIDDEN)
}

fn host_click_widget(
    host: &mut ScreenHost,
    screen_hash: u32,
    widget_name: &str,
    now_ms: &mut u32,
    metrics: &FontMetrics<'_>,
) -> ShellResult {
    let rect = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == screen_hash)
            .unwrap_or_else(|| panic!("screen {screen_hash:#x} not open"));
        let id = screen
            .tree
            .find(widget_name)
            .unwrap_or_else(|| panic!("widget {widget_name} missing on {screen_hash:#x}"));
        screen
            .tree
            .widget(id)
            .unwrap_or_else(|| panic!("widget {widget_name} node missing"))
            .absolute
    };
    *now_ms = now_ms.saturating_add(16);
    let device_id = DeviceId::dummy();
    let x = rect.x as f64 + (rect.width.max(2) as f64) * 0.5;
    let y = rect.y as f64 + (rect.height.max(2) as f64) * 0.5;
    let _ = host.handle_window_event(
        &WindowEvent::CursorMoved {
            device_id,
            position: PhysicalPosition::new(x, y),
        },
        *now_ms,
        metrics,
    );
    let _ = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Pressed,
            button: MouseButton::Left,
        },
        *now_ms,
        metrics,
    );
    host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Released,
            button: MouseButton::Left,
        },
        *now_ms,
        metrics,
    )
}

fn host_type_ascii(host: &mut ScreenHost, text: &str, now_ms: &mut u32, metrics: &FontMetrics<'_>) {
    for ch in text.chars() {
        *now_ms = now_ms.saturating_add(16);
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        let key = match ch {
            'a' => PhysicalKey::Code(WinitKeyCode::KeyA),
            'c' => PhysicalKey::Code(WinitKeyCode::KeyC),
            'e' => PhysicalKey::Code(WinitKeyCode::KeyE),
            'p' => PhysicalKey::Code(WinitKeyCode::KeyP),
            'r' => PhysicalKey::Code(WinitKeyCode::KeyR),
            's' => PhysicalKey::Code(WinitKeyCode::KeyS),
            't' => PhysicalKey::Code(WinitKeyCode::KeyT),
            '1' => PhysicalKey::Code(WinitKeyCode::Digit1),
            '2' => PhysicalKey::Code(WinitKeyCode::Digit2),
            '3' => PhysicalKey::Code(WinitKeyCode::Digit3),
            _ => PhysicalKey::Unidentified(winit::keyboard::NativeKeyCode::Unidentified),
        };
        let _ = host.handle_keyboard_input(
            key,
            ElementState::Pressed,
            false,
            Some(s),
            *now_ms,
            metrics,
        );
        let _ =
            host.handle_keyboard_input(key, ElementState::Released, false, None, *now_ms, metrics);
    }
}

fn spawn_role_list_bishop(
    rt: &Runtime,
    roles_body: Vec<u8>,
) -> (SocketAddr, mpsc::Receiver<Vec<u8>>) {
    let (enter_tx, enter_rx) = mpsc::channel::<Vec<u8>>();
    let listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind listener");
    let addr = listener.local_addr().expect("listener addr");
    rt.spawn(async move {
        let Ok((mut stream, _)) = listener.accept().await else {
            return;
        };
        let handshake = build_account_begin(0x1122_3344, 0x5566_7788);
        let hs_frame = encode_frame(FramerMode::Standard, None, &handshake).unwrap();
        if stream.write_all(&hs_frame).await.is_err() {
            return;
        }
        let _ = stream.flush().await;

        let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
        let Some(login_payload) = read_next_c2s_frame(&mut stream, &mut framer).await else {
            return;
        };
        let _ = BishopLoginRequest::decode(&login_payload).expect("valid login");

        let verify = build_verify_result(BISHOP_LOGIN_SUCCESS, "tester");
        let _ = stream
            .write_all(&encode_frame(FramerMode::Standard4, None, &verify).unwrap())
            .await;

        let _ = stream
            .write_all(&encode_frame(FramerMode::Standard4, None, &roles_body).unwrap())
            .await;
        let _ = stream.flush().await;

        while let Some(payload) = read_next_c2s_frame(&mut stream, &mut framer).await {
            if payload.first().copied() == Some(BISHOP_OPCODE_ENTER_GAME) {
                let _ = enter_tx.send(payload);
            }
        }
    });
    (addr, enter_rx)
}

fn spawn_frozen_role_bishop(rt: &Runtime) -> (SocketAddr, mpsc::Receiver<Vec<u8>>) {
    let roles_body = encode_role_list(&[RoleFixture {
        name: "FrozenHero",
        body_type: 0,
        level: 60,
        route: 14,
        flags: BISHOP_ROLE_FLAG_FROZEN,
        head_res: 0,
        body_res: 0,
        leg_res: 0,
        coat_head: 0,
        coat_body: 0,
        coat_leg: 0,
        weapon_res: 0,
        last_login_time: 0,
    }]);
    spawn_role_list_bishop(rt, roles_body)
}

#[test]
fn frozen_role_enter_opens_connect_info_41_and_sends_zero_c2s_0x23() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy client data dir not found at {REAL_CLIENT_DIR}");
        return;
    };
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let expected_info_41 = InfoStringTable::from_archives(source.borrow().archives())
        .get(41)
        .to_string();
    assert!(
        !expected_info_41.is_empty() && expected_info_41 != "...",
        "InfoString[41] must resolve to a real message, got {expected_info_41:?}"
    );

    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);

    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let (bishop_addr, enter_rx) = spawn_frozen_role_bishop(&rt);
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TestRealm 1".to_string(),
        addr: ServerEndpoint::from(bishop_addr),
    }];

    let mut host = ScreenHost::with_login_and_paks((800, 600), realms, None, source)
        .expect("with_login_and_paks");
    let mut now_ms = 100u32;

    host_click_widget(
        &mut host,
        LEGACY_REALM_SELECT_HASH,
        "Login",
        &mut now_ms,
        &metrics,
    );
    host_click_widget(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Account",
        &mut now_ms,
        &metrics,
    );
    host_type_ascii(&mut host, "tester", &mut now_ms, &metrics);
    host_click_widget(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Password",
        &mut now_ms,
        &metrics,
    );
    host_type_ascii(&mut host, "pass123", &mut now_ms, &metrics);
    host_click_widget(&mut host, LEGACY_LOGIN_HASH, "Login", &mut now_ms, &metrics);

    let deadline = Instant::now() + Duration::from_secs(5);
    while !host_has_screen(&host, LEGACY_ROLE_SELECT_HASH) {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < deadline,
            "timed out waiting for KUiSelPlayer"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    let enter_res = host_click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "Ok",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(enter_res.opened, Some(LEGACY_CONNECT_INFO_HASH));
    assert!(host_has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(host_is_root_hidden(&host, LEGACY_ROLE_SELECT_HASH));
    assert!(!host_is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn"
    ));
    assert!(host_is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "CancelBtn"
    ));

    let texts: Vec<String> = host
        .draw_list(now_ms, &metrics)
        .texts()
        .map(|cmd| cmd.text.to_string())
        .collect();
    assert!(
        texts.iter().any(|t| t == &expected_info_41),
        "expected InfoString[41] ({expected_info_41:?}) in draw_list texts: {texts:?}"
    );

    assert!(
        enter_rx.recv_timeout(Duration::from_millis(150)).is_err(),
        "frozen role must not emit any C2S 0x23 frame"
    );

    let confirm_res = host_click_widget(
        &mut host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(confirm_res.closed, Some(LEGACY_CONNECT_INFO_HASH));
    assert!(!host_has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(host_has_screen(&host, LEGACY_ROLE_SELECT_HASH));
    assert!(!host_is_root_hidden(&host, LEGACY_ROLE_SELECT_HASH));

    host.disconnect_active_sessions();
}

#[test]
fn level_text_is_two_lines_above_login_time() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy client data dir not found at {REAL_CLIENT_DIR}");
        return;
    };
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);

    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");
    assert_eq!(route_name(17), "Dương Gia Thương");
    let roles_body = encode_role_list(&[
        RoleFixture {
            name: "SlotZero",
            body_type: 0,
            level: 50,
            route: 14,
            flags: 0,
            head_res: 0,
            body_res: 0,
            leg_res: 0,
            coat_head: 0,
            coat_body: 0,
            coat_leg: 0,
            weapon_res: 0,
            last_login_time: 1_709_164_800,
        },
        RoleFixture {
            name: "SlotOne",
            body_type: 0,
            level: 90,
            route: 17,
            flags: 0,
            head_res: 0,
            body_res: 0,
            leg_res: 0,
            coat_head: 0,
            coat_body: 0,
            coat_leg: 0,
            weapon_res: 0,
            last_login_time: 1_709_164_800,
        },
    ]);
    let (bishop_addr, _enter_rx) = spawn_role_list_bishop(&rt, roles_body);
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TestRealm 1".to_string(),
        addr: ServerEndpoint::from(bishop_addr),
    }];

    let mut host = ScreenHost::with_login_and_paks((800, 600), realms, None, source)
        .expect("with_login_and_paks");
    let mut now_ms = 100u32;

    host_click_widget(
        &mut host,
        LEGACY_REALM_SELECT_HASH,
        "Login",
        &mut now_ms,
        &metrics,
    );
    host_click_widget(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Account",
        &mut now_ms,
        &metrics,
    );
    host_type_ascii(&mut host, "tester", &mut now_ms, &metrics);
    host_click_widget(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Password",
        &mut now_ms,
        &metrics,
    );
    host_type_ascii(&mut host, "pass123", &mut now_ms, &metrics);
    host_click_widget(&mut host, LEGACY_LOGIN_HASH, "Login", &mut now_ms, &metrics);

    let deadline = Instant::now() + Duration::from_secs(5);
    while !host_has_screen(&host, LEGACY_ROLE_SELECT_HASH) {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < deadline,
            "timed out waiting for KUiSelPlayer"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_ROLE_SELECT_HASH)
        .expect("KUiSelPlayer screen open");
    for slot in 0..3 {
        let level_id = screen
            .tree
            .find(&format!("Level{slot}"))
            .expect("Level widget");
        let login_id = screen
            .tree
            .find(&format!("LoginOrDeleteTime{slot}"))
            .expect("LoginOrDeleteTime widget");
        let level = screen.tree.widget(level_id).expect("Level node");
        let login = screen.tree.widget(login_id).expect("Login node");
        assert_eq!(
            level.props.get_bool("MultiLine"),
            Some(false),
            "Level{slot} must disable soft word-wrap"
        );
        assert!(
            level.absolute.y + level.absolute.height <= login.absolute.y,
            "Level{slot} bottom ({}) must not extend below LoginOrDeleteTime{slot}.y ({})",
            level.absolute.y + level.absolute.height,
            login.absolute.y
        );
    }

    let level1_id = screen.tree.find("Level1").expect("Level1");
    let level1 = screen.tree.widget(level1_id).expect("Level1 node");
    let level1_text = level1
        .props
        .get_text("$Text")
        .unwrap_or_default()
        .into_owned();
    assert_eq!(level1_text, "Dương Gia Thương\ncấp 90");

    let draw_list = host.draw_list(now_ms, &metrics);
    let level1_cmd = draw_list
        .texts()
        .find(|cmd| cmd.widget == level1_id)
        .expect("Level1 draw command");
    assert!(
        !level1_cmd.multiline,
        "Level1 draw command must have MultiLine=0"
    );

    let rich = RichText::parse(&level1_text, &TextContext::default());
    let font = AsfMeasurer::new(
        fonts.by_height(level1_cmd.font).expect("Level1 font"),
        AdvanceMode::InkFit,
    );
    let laid_out = jx2_text::layout(
        &rich,
        &font,
        &LayoutOptions {
            max_width: Some(level1.absolute.width as f32),
            word_wrap: level1_cmd.multiline,
            ..LayoutOptions::default()
        },
    );
    assert_eq!(laid_out.lines.len(), 2);

    let wrapped = jx2_text::layout(
        &rich,
        &font,
        &LayoutOptions {
            max_width: Some(level1.absolute.width as f32),
            word_wrap: true,
            ..LayoutOptions::default()
        },
    );
    assert!(
        wrapped.lines.len() >= 3,
        "regression guard: soft-wrapping at width {} must overflow into 3+ lines",
        level1.absolute.width
    );

    host.disconnect_active_sessions();
}
