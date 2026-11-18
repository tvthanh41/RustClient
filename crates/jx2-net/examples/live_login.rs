//! End-to-end live login scenario (FEAT-05 / TASK-05-08, BUG-05-11).
//!
//! Chạy toàn bộ luồng pre-game thật tới server, đúng như client gốc:
//!
//! 1. TCP + handshake `ACCOUNT_BEGIN` tới Bishop (`KG_BishopD`).
//! 2. `C2B_PLAYER_LOGIN_INFO` (`0x20`, 219 byte) → `S2C_VERIFY_RESULT`.
//! 3. `S2C` role list (`0x21`).
//! 4. (tuỳ chọn) `C2S` create role (`0x21`) nếu account chưa có nhân vật.
//! 5. `C2S` enter world (`0x23`) → `S2C` enter info (IP/port game server).
//! 6. Kết nối game server (`SO2GameSvrD`), login `0x21` (97 byte) và nhận packet
//!    đồng bộ thế giới đầu tiên (`0x22`).
//!
//! ## Cách chạy
//!
//! ```powershell
//! $env:BISHOP_ADDR="127.0.0.1:32489"
//! $env:BISHOP_ACCOUNT="thanh"
//! $env:BISHOP_PASSWORD="a"
//! # $env:BISHOP_ENTER_ROLE="rustabc1"   # bỏ trống: tự chọn role đầu tiên
//! # $env:BISHOP_CREATE_ROLE="newrole"   # tạo role nếu account chưa có nhân vật
//! cargo run -p jx2-net --example live_login
//! ```
//!
//! Ví dụ chỉ đọc dữ liệu server; nó không sửa DB. Việc tạo nhân vật chỉ xảy ra khi
//! `BISHOP_CREATE_ROLE` được đặt **và** account chưa có role nào.

use std::env;
use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use bytes::BytesMut;
use jx2_net::transport::{FramedReader, FramedWriter};
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BishopCreateRoleRequest, BishopCreateRoleResult, BishopEnterGameInfo, BishopEnterGameRequest,
    BishopLoginRequest, BishopRoleList, BishopVerifyResult,
};
use jx2_protocol::game_login::GameServerLoginRequest;
use tokio::net::TcpStream;

/// Số lần thử login lại khi account đang ở trạng thái "in use" (`0x50004`).
const LOGIN_ATTEMPTS: u32 = 12;
/// Khoảng chờ giữa hai lần login lại.
const LOGIN_RETRY_DELAY: Duration = Duration::from_secs(2);
/// Timeout cho mỗi lần đọc packet.
const READ_TIMEOUT: Duration = Duration::from_secs(15);

fn env_or(name: &str, default: &str) -> String {
    env::var(name).unwrap_or_else(|_| default.to_string())
}

/// Mô tả ngắn cho các mã `S2C_VERIFY_RESULT` đã quan sát.
fn describe_login_code(code: u32) -> &'static str {
    match code {
        0x50001 => "login OK",
        0x50002 => "account không tồn tại",
        0x50003 => "sai mật khẩu hoặc thông tin tài khoản",
        0x50004 => "account đang online / trạng thái không cho login",
        0x50010 => "account nằm trong black list",
        0x5000A => "bishop protocol version không khớp",
        0x50014 => "không xác định được game server version",
        0xC8 => "login OK (mã legacy)",
        _ => "không xác định",
    }
}

async fn read_packet<R>(reader: &mut FramedReader<R>, step: &str) -> Vec<u8>
where
    R: tokio::io::AsyncRead + Unpin,
{
    let frame = tokio::time::timeout(READ_TIMEOUT, reader.read_packet())
        .await
        .unwrap_or_else(|_| panic!("timeout khi chờ {step}"))
        .unwrap_or_else(|err| panic!("lỗi đọc {step}: {err}"));
    frame.to_vec()
}

#[tokio::main]
async fn main() {
    let bishop_addr_text = env_or("BISHOP_ADDR", "127.0.0.1:32489");
    let account = env_or("BISHOP_ACCOUNT", "thanh");
    let password = env_or("BISHOP_PASSWORD", "a");
    let requested_role = env::var("BISHOP_ENTER_ROLE").ok();
    let create_role = env::var("BISHOP_CREATE_ROLE").ok();

    let bishop_addr: SocketAddr = bishop_addr_text
        .parse()
        .unwrap_or_else(|_| panic!("BISHOP_ADDR không hợp lệ: {bishop_addr_text}"));

    println!("=== JX2 live login ===");
    println!("bishop   : {bishop_addr}");
    println!("account  : {account}");
    println!();

    // --- 1. Bishop handshake + login ---
    let (mut reader, mut writer, login) = bishop_login(bishop_addr, &account, &password).await;
    println!(
        "[1/6] login OK — result=0x{:X}, game_version={}, bishop_version={}",
        login.result_code, login.game_server_version, login.bishop_version
    );

    // --- 2. Role list ---
    let roles_frame = read_packet(&mut reader, "role list").await;
    let roles = BishopRoleList::decode(&roles_frame).expect("parse role list");
    let names: Vec<String> = roles
        .roles
        .iter()
        .map(|r| r.name_str().unwrap_or("<binary>").to_string())
        .collect();
    println!(
        "[2/6] role list — count={} names={names:?}",
        roles.roles.len()
    );

    // --- 3. Create role when requested and the account is empty ---
    let mut role_name = requested_role.clone().or_else(|| names.first().cloned());
    if let Some(new_role) = &create_role {
        if names.is_empty() {
            let request = BishopCreateRoleRequest::new(new_role).expect("tên role không hợp lệ");
            writer
                .write_packet(BytesMut::from(&request.encode_body()[..]))
                .await
                .expect("gửi create role");
            let result_frame = read_packet(&mut reader, "create role result").await;
            let result =
                BishopCreateRoleResult::decode(&result_frame).expect("parse create result");
            println!(
                "[3/6] create role '{new_role}' — result={} success={}",
                result.result,
                result.is_success()
            );
            if result.is_success() {
                role_name = Some(new_role.clone());
            }
        } else {
            println!(
                "[3/6] create role bỏ qua — account đã có {} nhân vật",
                names.len()
            );
        }
    } else {
        println!("[3/6] create role bỏ qua — BISHOP_CREATE_ROLE không đặt");
    }

    let role_name =
        role_name.expect("account không có nhân vật nào; đặt BISHOP_CREATE_ROLE=<tên> để tạo mới");

    // --- 4. Enter world ---
    let enter = BishopEnterGameRequest::new(&role_name).expect("tên role không hợp lệ");
    writer
        .write_packet(BytesMut::from(&enter.encode_body()[..]))
        .await
        .expect("gửi enter world");
    let info_frame = read_packet(&mut reader, "enter world info").await;
    let info = BishopEnterGameInfo::decode(&info_frame).expect("parse enter info");
    let game_addr = SocketAddr::from((Ipv4Addr::from(info.game_ip), info.game_port));
    println!(
        "[4/6] enter world — role={:?} player_index={} token=0x{:08X} mac={:02X?}",
        info.role_name_str(),
        info.player_index,
        info.token,
        info.mac
    );
    println!("      game server → {game_addr}");

    // --- 5. Connect game server ---
    let game_stream = TcpStream::connect(game_addr)
        .await
        .unwrap_or_else(|err| panic!("không kết nối được game server {game_addr}: {err}"));
    let (game_read, game_write) = game_stream.into_split();
    let mut game_reader = FramedReader::new(game_read, FramerMode::Standard, 65535);
    let game_keys = game_reader
        .read_handshake()
        .await
        .expect("handshake game server");
    game_reader.set_framer_mode(FramerMode::Standard4);
    let mut game_writer = FramedWriter::new(game_write, FramerMode::WithIdentify4);
    game_writer.enable_identify_only(game_keys.send_key);
    println!(
        "[5/6] game server handshake OK — send_key=0x{:08X}",
        game_keys.send_key
    );

    // --- 6. Game login + first world sync ---
    let game_login = GameServerLoginRequest::from_enter_info(&info);
    game_login.validate().expect("game login body không hợp lệ");
    game_writer
        .write_packet(BytesMut::from(&game_login.encode_body()[..]))
        .await
        .expect("gửi game login");

    let first = read_packet(&mut game_reader, "world sync đầu tiên").await;
    println!(
        "[6/6] world sync đầu tiên — len={} opcode=0x{:02X}",
        first.len(),
        first.first().copied().unwrap_or(0)
    );
    assert_eq!(
        first.first().copied(),
        Some(0x22),
        "opcode sync không như mong đợi"
    );

    println!();
    println!("=== HOÀN TẤT: login → role list → enter world → game server OK ===");
}

/// Thực hiện handshake + login Bishop, tự thử lại khi account đang bận.
async fn bishop_login(
    addr: SocketAddr,
    account: &str,
    password: &str,
) -> (
    FramedReader<tokio::net::tcp::OwnedReadHalf>,
    FramedWriter<tokio::net::tcp::OwnedWriteHalf>,
    BishopVerifyResult,
) {
    for attempt in 1..=LOGIN_ATTEMPTS {
        let stream = TcpStream::connect(addr)
            .await
            .unwrap_or_else(|err| panic!("không kết nối được Bishop {addr}: {err}"));
        let (read_half, write_half) = stream.into_split();

        let mut reader = FramedReader::new(read_half, FramerMode::Standard, 65535);
        let keys = reader.read_handshake().await.expect("handshake Bishop");
        reader.set_framer_mode(FramerMode::Standard4);

        let mut writer = FramedWriter::new(write_half, FramerMode::WithIdentify4);
        writer.enable_identify_only(keys.send_key);

        let request = BishopLoginRequest::new_2021(account, password).expect("dựng login packet");
        writer
            .write_packet(BytesMut::from(&request.encode()[..]))
            .await
            .expect("gửi login");

        let frame = read_packet(&mut reader, "verify result").await;
        let result = BishopVerifyResult::decode(&frame).expect("parse verify result");

        if result.is_success() {
            println!(
                "      handshake send_key=0x{:08X} recv_key=0x{:08X}",
                keys.send_key, keys.recv_key
            );
            return (reader, writer, result);
        }

        println!(
            "      login thất bại (0x{:X}: {}) — lần {attempt}/{LOGIN_ATTEMPTS}",
            result.result_code,
            describe_login_code(result.result_code)
        );
        if result.result_code != 0x50004 && result.result_code != 0x50003 {
            panic!(
                "login bị từ chối: 0x{:X} ({})",
                result.result_code,
                describe_login_code(result.result_code)
            );
        }
        drop(writer);
        drop(reader);
        tokio::time::sleep(LOGIN_RETRY_DELAY).await;
    }
    panic!("account vẫn bận sau {LOGIN_ATTEMPTS} lần thử");
}
